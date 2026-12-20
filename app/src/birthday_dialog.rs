//! Birthday wish form: an editable message, prefilled with a plain
//! "Happy birthday!", sent only by its explicit Send action. The wish is
//! posted from the birthdays page's own composer, the same box the web
//! flow offers for today's birthdays (issue #95).
use blindfb_core::tf;
use patois::t;
use std::cell::RefCell;
use std::rc::Rc;
use wx_utils::show_warning;
use wxdragon::prelude::*;

/// The message to send: trimmed, non-empty, no control characters other
/// than the line breaks a multi-line wish legitimately contains.
fn wish_text(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(|c| c.is_control() && c != '\n') {
        return None;
    }
    Some(text.to_owned())
}

pub(super) fn show(ui: &super::Ui, name: &str) -> Option<String> {
    let dialog = Dialog::builder(&ui.frame, &t("Birthday wish"))
        .with_size(520, 340)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    let label = StaticText::builder(&dialog)
        .with_label(&tf!("Birthday wish for {name}", name = name))
        .build();
    let text = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::MultiLine)
        .build();
    text.set_name(&t("Birthday wish"));
    text.change_value(&t("Happy birthday!"));
    let note = StaticText::builder(&dialog)
        .with_label(&t(
            "The wish is posted on their timeline, from the birthday box on Facebook's birthdays page.",
        ))
        .build();
    note.wrap(480);
    let send = Button::builder(&dialog)
        .with_id(ID_OK)
        .with_label(&t("&Send wish"))
        .build();
    let cancel = Button::builder(&dialog)
        .with_id(ID_CANCEL)
        .with_label(&t("Cancel"))
        .build();
    send.set_default();
    root.add(&label, 0, SizerFlag::All, 6);
    root.add(&text, 1, SizerFlag::Expand | SizerFlag::All, 6);
    root.add(&note, 0, SizerFlag::Expand | SizerFlag::All, 6);
    let buttons = BoxSizer::builder(Orientation::Horizontal).build();
    buttons.add(&send, 0, SizerFlag::All, 6);
    buttons.add(&cancel, 0, SizerFlag::All, 6);
    root.add_sizer(&buttons, 0, SizerFlag::All, 6);
    dialog.set_sizer_and_fit(root, true);
    let picked = Rc::new(RefCell::new(None));
    let result = picked.clone();
    send.on_click(move |_| {
        let Some(message) = wish_text(&text.get_value()) else {
            show_warning(
                &dialog,
                t("Write a birthday wish first."),
                &t("Birthday wish"),
            );
            text.set_focus();
            return;
        };
        *result.borrow_mut() = Some(message);
        dialog.end_modal(ID_OK);
    });
    cancel.on_click(move |_| dialog.end_modal(ID_CANCEL));
    text.set_focus();
    dialog.show_modal();
    dialog.destroy();
    picked.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wish_text_trims_and_requires_content() {
        assert_eq!(wish_text("  "), None);
        assert_eq!(wish_text(""), None);
        assert_eq!(
            wish_text("  Happy birthday!  "),
            Some("Happy birthday!".to_owned())
        );
        assert_eq!(
            wish_text("Happy birthday!\nHave a great day"),
            Some("Happy birthday!\nHave a great day".to_owned())
        );
        assert_eq!(wish_text("bad\u{7}wish"), None);
    }
}
