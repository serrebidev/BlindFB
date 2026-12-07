//! File, Settings: the user's own OpenRouter API key, the model image
//! descriptions use, and whether post lists describe their photos on
//! their own. The model catalog request does not send the saved key.
use blindfb_core::describe;
use patois::t;
use std::{cell::RefCell, rc::Rc, sync::mpsc};
use wx_utils::{confirm, show_error};
use wxdragon::prelude::*;

/// The picker label for one model: its name, marked when it cannot
/// take image input — picking one of those can only fail at describe
/// time, so the mark belongs where the choice is made.
fn choice_label(choice: &describe::ModelChoice) -> String {
    if choice.vision {
        choice.name.clone()
    } else {
        blindfb_core::tf!("{name} (text only)", name = choice.name)
    }
}

/// Whether saving this pick needs the text-only confirmation: a model
/// without image input can only fail at describe time, so Save asks
/// once, at the moment of choice, instead of accepting it silently.
fn needs_text_only_confirm(choice: &describe::ModelChoice) -> bool {
    !choice.vision
}

fn load_models(
    fetch: impl FnOnce() -> Option<Vec<describe::ModelChoice>> + Send + 'static,
) -> mpsc::Receiver<Vec<describe::ModelChoice>> {
    let (sender, results) = mpsc::channel();
    std::thread::spawn(move || {
        if let Some(choices) = fetch() {
            let _ = sender.send(choices);
        }
    });
    results
}

fn set_models(model: Choice, choices: &[describe::ModelChoice], selected: &str) {
    model.freeze();
    model.clear();
    for choice in choices {
        model.append(&choice_label(choice));
    }
    if let Some(index) = choices.iter().position(|choice| choice.id == selected) {
        model.set_selection(index as u32);
    }
    model.thaw();
}

pub(super) fn show(ui: &super::Ui) {
    let saved_model = describe::model();
    let choices = Rc::new(RefCell::new(describe::choices_with_saved(
        describe::builtin_choices(),
        &saved_model,
    )));
    let dialog = Dialog::builder(&ui.frame, &t("Settings"))
        .with_size(560, 380)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();

    let intro = StaticText::builder(&dialog)
        .with_label(&t(
            "Get an API key at openrouter.ai. BlindFB stores the key on this computer. OpenRouter receives photos you ask BlindFB to describe and photos from post lists when automatic descriptions are enabled.",
        ))
        .build();
    intro.wrap(510);
    root.add(&intro, 0, SizerFlag::Expand | SizerFlag::All, 6);
    let media_note = StaticText::builder(&dialog)
        .with_label(&t("Photos you select for a new media post are also sent to OpenRouter to suggest editable alternative text."))
        .build();
    media_note.wrap(510);
    root.add(&media_note, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let had_key = describe::api_key().is_some();
    let key_name = if had_key {
        t("OpenRouter API &key (a key is saved)")
    } else {
        t("OpenRouter API &key")
    };
    let key_label = StaticText::builder(&dialog).with_label(&key_name).build();
    let key = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::Password)
        .build();
    key.set_name(&key_name.replace('&', ""));
    root.add(&key_label, 0, SizerFlag::All, 6);
    root.add(&key, 0, SizerFlag::Expand | SizerFlag::All, 6);
    let remove_key = CheckBox::builder(&dialog)
        .with_label(&t("Remove saved OpenRouter key"))
        .build();
    remove_key.set_name(&t("Remove saved OpenRouter key"));
    root.add(&remove_key, 0, SizerFlag::All, 6);

    let model_label = StaticText::builder(&dialog)
        .with_label(&t("&Model for image descriptions"))
        .build();
    let model = Choice::builder(&dialog).build();
    model.set_name(&t("Model for image descriptions"));
    set_models(model, &choices.borrow(), &saved_model);
    root.add(&model_label, 0, SizerFlag::All, 6);
    root.add(&model, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let status_name = t("OpenRouter model list");
    let status_label = StaticText::builder(&dialog).with_label(&status_name).build();
    let status = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::ReadOnly)
        .with_value(&t("Loading OpenRouter models…"))
        .build();
    status.set_name(&status_name);
    status.enable_focus_from_keyboard();
    root.add(&status_label, 0, SizerFlag::All, 6);
    root.add(&status, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let auto = CheckBox::builder(&dialog)
        .with_label(&t("&Automatically describe images in post lists and the reader"))
        .build();
    auto.set_name(&t("Automatically describe images in post lists and the reader"));
    let automatic_before = describe::auto_describe_lists();
    auto.set_value(automatic_before);
    root.add(&auto, 0, SizerFlag::All, 6);

    let note = StaticText::builder(&dialog)
        .with_label(&t(
            "OpenRouter may charge for descriptions. BlindFB saves descriptions of Facebook photos for reuse. Models marked (text only) cannot describe images. Leave the key field blank to keep the saved key.",
        ))
        .build();
    note.wrap(510);
    root.add(&note, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let save = Button::builder(&dialog)
        .with_id(ID_OK)
        .with_label(&t("&Save"))
        .build();
    let cancel = Button::builder(&dialog)
        .with_id(ID_CANCEL)
        .with_label(&t("Cancel"))
        .build();
    save.set_default();
    let buttons = BoxSizer::builder(Orientation::Horizontal).build();
    buttons.add(&save, 0, SizerFlag::All, 6);
    buttons.add(&cancel, 0, SizerFlag::All, 6);
    root.add_sizer(&buttons, 0, SizerFlag::AlignRight | SizerFlag::All, 6);
    dialog.set_sizer_and_fit(root, true);
    dialog.centre();
    key.set_focus();

    remove_key.on_toggled(move |_| key.enable(!remove_key.get_value()));
    let save_choices = choices.clone();
    save.on_click(move |_| {
        let picked_choice =
            save_choices.borrow()[model.get_selection().unwrap_or(0) as usize].clone();
        // Confirm before anything is written: declining keeps the
        // dialog open with every setting untouched.
        if needs_text_only_confirm(&picked_choice)
            && !confirm(
                &dialog,
                t("This model cannot describe images. Save anyway?"),
                &t("Settings"),
            )
        {
            return;
        }
        let picked = picked_choice.id;
        let input = key.get_value();
        let saved = describe::save_api_key((!remove_key.get_value()).then_some(input.as_str()))
            .and_then(|()| describe::save_model(&picked))
            .and_then(|()| describe::save_auto_describe_lists(auto.get_value()));
        if let Err(error) = saved {
            show_error(&dialog, &error, &t("Settings"));
            if key.is_enabled() {
                key.set_focus();
            }
        } else {
            dialog.end_modal(ID_OK);
        }
    });
    let timer = Rc::new(Timer::new(&dialog));
    let timer_ref = Rc::downgrade(&timer);
    let results = load_models(describe::fetch_model_choices);
    let tick = timer.on_tick(move |_| {
        match results.try_recv() {
            Ok(fetched) => {
                let mut choices = choices.borrow_mut();
                let selected = choices[model.get_selection().unwrap_or(0) as usize].id.clone();
                *choices = describe::choices_with_saved(fetched, &selected);
                set_models(model, &choices, &selected);
                status.change_value(&t("OpenRouter models loaded."));
            }
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => status.change_value(&t(
                "Could not load OpenRouter models. Built-in choices are available.",
            )),
        }
        if let Some(timer) = timer_ref.upgrade() {
            timer.stop();
        }
    });
    timer.start(120, false);
    let result = dialog.show_modal();
    timer.stop();
    dialog.unbind(tick);
    drop(timer);
    if result == ID_OK {
        ui.status(&t("Settings saved."));
        let view = ui.state.borrow().records_view.clone();
        if (!automatic_before || !had_key)
            && auto.get_value()
            && describe::api_key().is_some()
            && super::describes_post_list(&view)
        {
            super::refresh(ui);
        }
    }
    dialog.destroy();
}

#[cfg(test)]
mod tests {
    use blindfb_core::describe::ModelChoice;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn model_loading_does_not_wait_for_openrouter() {
        let (release_fetch, wait_for_release) = mpsc::channel();
        let (send_receiver, receive_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let models = super::load_models(move || {
                wait_for_release.recv().ok()?;
                Some(vec![ModelChoice {
                    id: "example/vision".into(),
                    name: "Vision".into(),
                    vision: true,
                }])
            });
            send_receiver.send(models).unwrap();
        });
        let models = receive_receiver.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(models.try_recv(), Err(mpsc::TryRecvError::Empty));
        release_fetch.send(()).unwrap();
        assert_eq!(models.recv_timeout(Duration::from_secs(2)).unwrap()[0].id, "example/vision");
    }

    #[test]
    fn only_models_without_image_input_are_marked() {
        let vision = ModelChoice {
            id: "a/vision".to_owned(),
            name: "Vision".to_owned(),
            vision: true,
        };
        let text = ModelChoice {
            id: "a/text".to_owned(),
            name: "Text".to_owned(),
            vision: false,
        };
        assert_eq!(super::choice_label(&vision), "Vision");
        assert_eq!(super::choice_label(&text), "Text (text only)");
    }

    #[test]
    fn saving_a_text_only_model_needs_confirmation() {
        let vision = ModelChoice {
            id: "a/vision".to_owned(),
            name: "Vision".to_owned(),
            vision: true,
        };
        let text = ModelChoice {
            id: "a/text".to_owned(),
            name: "Text".to_owned(),
            vision: false,
        };
        assert!(!super::needs_text_only_confirm(&vision));
        assert!(super::needs_text_only_confirm(&text));
    }
}
