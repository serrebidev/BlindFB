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
    save.on_click(move |_| {
        let picked = choices[model.get_selection().unwrap_or(0) as usize].id.clone();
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
    if dialog.show_modal() == ID_OK {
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
