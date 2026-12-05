//! File, Settings: the user's own OpenRouter API key, the model image
//! descriptions use, and whether post lists describe their photos on
//! their own. The key lives only in BlindFB's data folder on this
//! machine; nothing is sent anywhere until a photo is described.
use blindfb_core::describe;
use patois::t;
use wx_utils::show_error;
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

pub(super) fn show(ui: &super::Ui) {
    // Every model OpenRouter offers, newest first (the free router
    // pinned to the front); the built-in few when the list cannot be
    // fetched. The saved model keeps a row even if it left the list.
    let saved_model = describe::model();
    let choices = describe::choices_with_saved(describe::model_choices(), &saved_model);
    let dialog = Dialog::builder(&ui.frame, &t("Settings"))
        .with_size(560, 380)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();

    let intro = StaticText::builder(&dialog)
        .with_label(&t(
            "Image descriptions are written by an AI service, OpenRouter, using your own key. BlindFB does not include a key. Get one at openrouter.ai, then paste it here. The key is stored only on this computer. A photo is sent when you describe it from the photo viewer, and — while the setting below is on — automatically for photos in post lists, so their rows read with a description.",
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
    for choice in &choices {
        model.append(&choice_label(choice));
    }
    let selected = choices
        .iter()
        .position(|choice| choice.id == saved_model)
        .unwrap_or(0);
    model.set_selection(selected as u32);
    root.add(&model_label, 0, SizerFlag::All, 6);
    root.add(&model, 0, SizerFlag::Expand | SizerFlag::All, 6);

    let auto = CheckBox::builder(&dialog)
        .with_label(&t("&Automatically describe images in post lists"))
        .build();
    auto.set_name(&t("Automatically describe images in post lists"));
    auto.set_value(describe::auto_describe_lists());
    root.add(&auto, 0, SizerFlag::All, 6);

    let note = StaticText::builder(&dialog)
        .with_label(&t(
            "Describing a photo costs a fraction of a cent with the cheapest model, and each photo is described only once — results are kept on this computer. Models marked (text only) cannot describe images. Leave the key empty and save to remove a saved key.",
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
        let picked = choices[model.get_selection().unwrap_or(0) as usize].id.clone();
        let saved = describe::save_api_key(&key.get_value())
            .and_then(|()| describe::save_model(&picked))
            .and_then(|()| describe::save_auto_describe_lists(auto.get_value()));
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
    use blindfb_core::describe::ModelChoice;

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
}
