//! File, Settings: the user's own OpenRouter API key and the model image
//! descriptions use. The key lives only in BlindFB's data folder on this
//! machine; nothing is sent anywhere until a photo is described.
use blindfb_core::describe;
use patois::t;
use wx_utils::show_error;
use wxdragon::prelude::*;

/// The Settings choice index for a saved model id; the first (cheapest)
/// model when the id is not one of the offered ones.
pub(crate) fn model_index(id: &str) -> usize {
    describe::MODELS
        .iter()
        .position(|(known, _)| *known == id)
        .unwrap_or(0)
}

pub(super) fn show(ui: &super::Ui) {
    let dialog = Dialog::builder(&ui.frame, &t("Settings"))
        .with_size(560, 320)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();

    let intro = StaticText::builder(&dialog)
        .with_label(&t(
            "Image descriptions are written by an AI service, OpenRouter, using your own key. BlindFB does not include a key. Get one at openrouter.ai, then paste it here. The key is stored only on this computer, and a photo is sent only when you ask to describe it.",
        ))
        .build();
    intro.wrap(510);
    root.add(&intro, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let key_label = StaticText::builder(&dialog)
        .with_label(&t("OpenRouter API &key"))
        .build();
    let key = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::Password)
        .build();
    key.set_name(&t("OpenRouter API key"));
    if let Some(saved) = describe::api_key() {
        key.set_value(&saved);
    }
    root.add(&key_label, 0, SizerFlag::All, 6);
    root.add(&key, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let model_label = StaticText::builder(&dialog)
        .with_label(&t("&Model for image descriptions"))
        .build();
    let model = Choice::builder(&dialog).build();
    model.set_name(&t("Model for image descriptions"));
    for (_, name) in describe::MODELS {
        model.append(name);
    }
    model.set_selection(model_index(&describe::model()) as u32);
    root.add(&model_label, 0, SizerFlag::All, 6);
    root.add(&model, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let note = StaticText::builder(&dialog)
        .with_label(&t(
            "Describing a photo costs a fraction of a cent with the cheapest model. Leave the key empty and save to remove a saved key.",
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

    if dialog.show_modal() == ID_OK {
        let picked = describe::MODELS[model.get_selection().unwrap_or(0) as usize].0;
        let saved =
            describe::save_api_key(&key.get_value()).and_then(|()| describe::save_model(picked));
        if let Err(error) = saved {
            show_error(&ui.frame, &error, &t("Settings"));
        } else {
            ui.status(&t("Settings saved."));
        }
    }
    dialog.destroy();
}

#[cfg(test)]
mod tests {
    #[test]
    fn model_index_falls_back_to_the_cheapest() {
        assert_eq!(super::model_index(blindfb_core::describe::DEFAULT_MODEL), 0);
        assert_eq!(super::model_index("xiaomi/mimo-v2.6-pro"), 2);
        assert_eq!(super::model_index("no/such-model"), 0);
    }
}
