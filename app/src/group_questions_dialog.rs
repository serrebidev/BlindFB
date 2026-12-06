//! A group's membership questions as one form: choice questions are picked
//! from the options Facebook itself offers, never typed from a guess, and
//! every question must be answered before anything is submitted.
use blindfb_core::fb::GroupQuestions;
use blindfb_core::tf;
use patois::t;
use std::cell::RefCell;
use std::rc::Rc;
use wx_utils::show_warning;
use wxdragon::prelude::*;

enum Answer {
    Text(TextCtrl),
    Choice(Choice),
}

impl Answer {
    fn set_focus(&self) {
        match self {
            Answer::Text(c) => c.set_focus(),
            Answer::Choice(c) => c.set_focus(),
        }
    }
}

pub(super) fn show(ui: &super::Ui, form: &GroupQuestions) -> Option<Vec<String>> {
    let dialog = Dialog::builder(&ui.frame, &t("Membership questions"))
        .with_size(740, 650)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    if form.dropped > 0 {
        // The group asked more questions than could be read. Say so before
        // the user answers, not after a submission Facebook rejects.
        let total = form.questions.len() + form.dropped;
        let warning = StaticText::builder(&dialog)
            .with_label(&tf!(
                "Facebook lists {total} questions for this group, but BlindFB could only read \
                 {shown} of them. You can answer those, but your join request may stay incomplete.",
                total = total,
                shown = form.questions.len()
            ))
            .build();
        warning.wrap(700);
        root.add(&warning, 0, SizerFlag::Expand | SizerFlag::All, 6);
    }
    // ScrolledWindow's default style omits the flag that lets Tab reach its children.
    let scroll = ScrolledWindow::builder(&dialog)
        .with_style(
            ScrolledWindowStyle::VScroll
                | ScrolledWindowStyle::from_bits_retain(PanelStyle::TabTraversal.bits()),
        )
        .build();
    scroll.set_scroll_rate(0, 12);
    let fields = BoxSizer::builder(Orientation::Vertical).build();
    let mut controls = Vec::new();
    // the labels behind each Choice control, by control index (None for a
    // text question): the backend matches answers against the option
    // labels, so the submit path sends the label itself, never typed text
    let mut choice_labels: Vec<Option<Vec<String>>> = Vec::new();
    for (index, question) in form.questions.iter().enumerate() {
        let prompt = if question.prompt.trim().is_empty() {
            tf!("Question {n}", n = index + 1)
        } else {
            question.prompt.clone()
        };
        let label = StaticText::builder(&scroll).with_label(&prompt).build();
        fields.add(&label, 0, SizerFlag::All, 6);
        let control = if question.choices.is_empty() {
            let text = TextCtrl::builder(&scroll).build();
            text.set_name(&prompt);
            fields.add(&text, 0, SizerFlag::Expand | SizerFlag::All, 6);
            choice_labels.push(None);
            Answer::Text(text)
        } else {
            let choice = Choice::builder(&scroll).build();
            choice.set_name(&prompt);
            choice.append(&t("Choose an answer"));
            for option in &question.choices {
                choice.append(option);
            }
            choice.set_selection(0);
            fields.add(&choice, 0, SizerFlag::Expand | SizerFlag::All, 6);
            choice_labels.push(Some(question.choices.clone()));
            Answer::Choice(choice)
        };
        controls.push(control);
    }
    scroll.set_sizer(fields, true);
    root.add(&scroll, 1, SizerFlag::Expand | SizerFlag::All, 6);
    let note = StaticText::builder(&dialog)
        .with_label(&t("Submit sends these answers to the group admins."))
        .build();
    root.add(&note, 0, SizerFlag::Expand | SizerFlag::All, 6);
    let submit = Button::builder(&dialog)
        .with_id(ID_OK)
        .with_label(&t("&Submit answers"))
        .build();
    let cancel = Button::builder(&dialog)
        .with_id(ID_CANCEL)
        .with_label(&t("Cancel"))
        .build();
    let buttons = BoxSizer::builder(Orientation::Horizontal).build();
    buttons.add(&submit, 0, SizerFlag::All, 6);
    buttons.add(&cancel, 0, SizerFlag::All, 6);
    root.add_sizer(&buttons, 0, SizerFlag::All, 6);
    dialog.set_sizer(root, true);
    if let Some(first) = controls.first() {
        first.set_focus();
    }
    let answers = Rc::new(RefCell::new(None));
    let result = answers.clone();
    submit.on_click(move |_| {
        let mut values = Vec::new();
        for (index, control) in controls.iter().enumerate() {
            let value = match control {
                Answer::Text(c) if !c.get_value().trim().is_empty() => c.get_value(),
                Answer::Choice(c) if c.get_selection().is_some_and(|i| i > 0) => {
                    let picked = (c.get_selection().unwrap() - 1) as usize;
                    choice_labels[index]
                        .as_ref()
                        .and_then(|labels| labels.get(picked))
                        .cloned()
                        .unwrap_or_default()
                }
                _ => {
                    show_warning(
                        &dialog,
                        t("Answer every question before submitting."),
                        &t("Membership questions"),
                    );
                    control.set_focus();
                    return;
                }
            };
            values.push(value);
        }
        *result.borrow_mut() = Some(values);
        dialog.end_modal(ID_OK);
    });
    cancel.on_click(move |_| dialog.end_modal(ID_CANCEL));
    dialog.show_modal();
    dialog.destroy();
    answers.take()
}
