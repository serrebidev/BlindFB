//! Edit the post text and each photo's alternative text before choosing an audience.
use blindfb_core::{describe, tf};
use patois::t;
use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
use wxdragon::prelude::*;

#[derive(Default)]
struct PhotoDraft {
    text: String,
    edited: bool,
    status: String,
}

impl PhotoDraft {
    fn finish(&mut self, result: Result<String, String>) {
        match result {
            Ok(text) if !self.edited => {
                self.text = text;
                self.status = t("Suggested alternative text is ready.");
            }
            Ok(_) => self.status = t("Your alternative text was kept."),
            Err(error) => self.status = error,
        }
    }
}

pub(super) fn show(ui: &super::Ui, images: &[String]) -> Option<(String, Vec<String>)> {
    let dialog = Dialog::builder(&ui.frame, &t("New post with media"))
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    let status_label = t("Post text");
    let label = StaticText::builder(&dialog).with_label(&status_label).build();
    let text = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::MultiLine)
        .with_size(Size::new(520, 110))
        .build();
    text.set_name(&status_label);
    root.add(&label, 0, SizerFlag::All, 6);
    root.add(&text, 1, SizerFlag::Expand | SizerFlag::All, 6);

    let drafts = Rc::new(RefCell::new(Vec::new()));
    let timer = Timer::new(&dialog);
    let cancelled = Arc::new(AtomicBool::new(false));
    if !images.is_empty() {
        let key = describe::api_key();
        let initial_status = if key.is_some() {
            t("OpenRouter is drafting alternative text for the selected photos.")
        } else {
            t("Add your OpenRouter API key in Settings for automatic suggestions.")
        };
        drafts.borrow_mut().extend(
            images
                .iter()
                .map(|_| PhotoDraft { status: initial_status.clone(), ..PhotoDraft::default() }),
        );
        let photo_name = t("Photo for alternative text");
        let label = StaticText::builder(&dialog).with_label(&photo_name).build();
        let photo = Choice::builder(&dialog).build();
        photo.set_name(&photo_name);
        for path in images {
            photo
                .append(Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path));
        }
        photo.set_selection(0);
        root.add(&label, 0, SizerFlag::All, 6);
        root.add(&photo, 0, SizerFlag::Expand | SizerFlag::All, 6);

        let alt_name = t("Photo alternative text");
        let label = StaticText::builder(&dialog).with_label(&alt_name).build();
        let alt = TextCtrl::builder(&dialog)
            .with_style(TextCtrlStyle::MultiLine)
            .with_size(Size::new(520, 100))
            .build();
        alt.set_name(&alt_name);
        root.add(&label, 0, SizerFlag::All, 6);
        root.add(&alt, 1, SizerFlag::Expand | SizerFlag::All, 6);

        let progress_name = t("Alternative text status");
        let label = StaticText::builder(&dialog).with_label(&progress_name).build();
        let progress = TextCtrl::builder(&dialog)
            .with_style(TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly)
            .with_value(&initial_status)
            .with_size(Size::new(520, 55))
            .build();
        progress.set_name(&progress_name);
        root.add(&label, 0, SizerFlag::All, 6);
        root.add(&progress, 0, SizerFlag::Expand | SizerFlag::All, 6);

        let state = drafts.clone();
        alt.on_text_changed(move |_| {
            if let Some(index) = photo.get_selection() {
                let mut state = state.borrow_mut();
                let draft = &mut state[index as usize];
                draft.text = alt.get_value();
                draft.edited = true;
            }
        });
        let state = drafts.clone();
        photo.on_selection_changed(move |_| {
            if let Some(index) = photo.get_selection() {
                let state = state.borrow();
                let draft = &state[index as usize];
                alt.change_value(&draft.text);
                progress.change_value(&draft.status);
            }
        });
        if let Some(key) = key {
            let files = images.to_vec();
            let model = describe::model();
            let (results, incoming) = mpsc::channel();
            let stop = cancelled.clone();
            thread::spawn(move || {
                for (index, path) in files.iter().enumerate() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let result = std::fs::read(path)
                        .map_err(|error| tf!("could not read the photo: {error}", error = error))
                        .and_then(|bytes| describe::draft_alt_text(&bytes, &key, &model));
                    if results.send((index, result)).is_err() {
                        break;
                    }
                }
            });
            let state = drafts.clone();
            timer.on_tick(move |_| {
                for (index, result) in incoming.try_iter() {
                    let mut state = state.borrow_mut();
                    let draft = &mut state[index];
                    draft.finish(result);
                    if photo.get_selection() == Some(index as u32) {
                        if !draft.edited {
                            alt.change_value(&draft.text);
                        }
                        progress.change_value(&draft.status);
                    }
                }
            });
            timer.start(120, false);
        }
    }

    let next = Button::builder(&dialog).with_id(ID_OK).with_label(&t("&Continue")).build();
    let cancel = Button::builder(&dialog).with_id(ID_CANCEL).with_label(&t("Cancel")).build();
    next.set_default();
    let buttons = BoxSizer::builder(Orientation::Horizontal).build();
    buttons.add(&next, 0, SizerFlag::All, 6);
    buttons.add(&cancel, 0, SizerFlag::All, 6);
    root.add_sizer(&buttons, 0, SizerFlag::AlignRight | SizerFlag::All, 6);
    dialog.set_sizer_and_fit(root, true);
    dialog.centre();
    text.set_focus();
    let result = (dialog.show_modal() == ID_OK).then(|| {
        let alts = drafts.borrow().iter().map(|draft| draft.text.trim().to_owned()).collect();
        (text.get_value(), alts)
    });
    cancelled.store(true, Ordering::Relaxed);
    timer.stop();
    drop(timer);
    dialog.destroy();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestion_fills_an_untouched_field_but_respects_an_intentionally_cleared_field() {
        let mut draft = PhotoDraft::default();
        draft.finish(Ok("A blue circle.".to_owned()));
        assert_eq!(draft.text, "A blue circle.");
        draft.text.clear();
        draft.edited = true;
        draft.finish(Ok("Another result.".to_owned()));
        assert!(draft.text.is_empty());
    }
}
