//! Category windows (issue #36): the group and profile category tabs
//! Facebook shows on mobile — Featured, Videos, Files, Events and About
//! for a group; Photos, Albums and Reels for a profile — as BlindFB
//! dialogs in the group window's shape (labelled lists, a status line,
//! manual "Load more" rows). The profile picker also ties the existing
//! Posts / About / Friends views together in one list.
//! Post rows (Featured, Videos, Files) carry the group window's post
//! actions — open, react, comment, share — on their context menu
//! (issue #37: reactions were unreachable from a category).
use super::group_dialog::row_key;
use super::post_dialog::Over;
use super::{load_view, open_url, Job, Tag, Task, Ui, View, REACTIONS};
use blindfb_core::fb::{
    feed_record_key,
    group_about_args, group_events_args, group_files_args, group_videos_args, parse_feed,
    parse_records, posts_args, profile_albums_args, profile_photos_args, profile_reels_args,
    Record,
};
use blindfb_core::tf;
use patois::t;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use wxdragon::keycode::{WXK_NUMPAD_ENTER, WXK_RETURN};
use wxdragon::prelude::*;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

const ID_CAT_OPEN: i32 = 12410;
const ID_CAT_COMMENT: i32 = 12411;
const ID_CAT_SHARE: i32 = 12412;
const ID_CAT_REACT: i32 = 12420; // + index into REACTIONS

const FIRST: u32 = 50;
const CAP: u32 = 200;

/// Builds a section's backend arguments from its spec (a group URL or a
/// profile ref) and the page size wanted.
type ArgsFn = fn(&str, u32) -> Vec<String>;

fn featured_args(spec: &str, n: u32) -> Vec<String> {
    posts_args(
        &format!("{}/announcements", spec.trim_end_matches('/')),
        n,
        true,
    )
}

fn about_args(spec: &str, _n: u32) -> Vec<String> {
    group_about_args(spec)
}

fn photos_of_args(spec: &str, n: u32) -> Vec<String> {
    profile_photos_args(spec, n, false)
}

fn photos_by_args(spec: &str, n: u32) -> Vec<String> {
    profile_photos_args(spec, n, true)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Post rows: Enter opens the reader, like the group window's posts.
    Posts,
    /// Link rows whose URL is a post or photo page: Enter opens the reader.
    Read,
    /// Link rows the reader cannot read (events): Enter opens the browser.
    Browser,
    /// Text rows (About sections): nothing to open.
    Info,
}

struct Section {
    label: String,
    list_name: String,
    more_label: String,
    kind: Kind,
    args: ArgsFn,
}

#[derive(Default)]
struct SectionData {
    records: Vec<Record>,
    want: u32,
    loading: bool,
    count: Option<usize>,
}

struct CatState {
    spec: String,
    sections: Vec<Section>,
    data: Vec<SectionData>,
}

#[derive(Clone)]
pub(super) struct CategoriesWindow {
    session: u64,
    dialog: Dialog,
    lists: Vec<ListBox>,
    status: TextCtrl,
    state: Arc<Mutex<CatState>>,
    /// The section whose context menu is open; menu commands arrive on
    /// the dialog, not the list, so the section travels separately.
    menu_section: Arc<Mutex<usize>>,
}

impl CategoriesWindow {
    pub(super) fn dialog(&self) -> Dialog {
        self.dialog
    }

    fn note(&self, text: &str) {
        if self.status.get_value() != text {
            self.status.change_value(text);
        }
    }

    fn rows(&self, section: usize) -> usize {
        self.state.lock().unwrap().data[section].records.len()
    }

    fn on_more_row(&self, section: usize) -> bool {
        let list = &self.lists[section];
        list.get_selection()
            .is_some_and(|i| i as usize == self.rows(section))
            && list.get_count() as usize > self.rows(section)
    }

    fn show_more(&self, section: usize, show: bool) {
        let rows = self.rows(section);
        let list = &self.lists[section];
        if list.get_count() as usize > rows {
            if list.get_selection().is_some_and(|i| i as usize == rows) && rows > 0 {
                list.set_selection(rows as u32 - 1, true);
            }
            list.delete(rows as u32);
        }
        if show {
            list.append(&self.state.lock().unwrap().sections[section].more_label.clone());
        }
    }

    fn load_more(&self, ui: &Ui, section: usize) {
        let job = {
            let mut state = self.state.lock().unwrap();
            let data = &mut state.data[section];
            if data.loading {
                None
            } else {
                data.loading = true;
                // At the cap the row is only there because the last request failed.
                data.want = (data.want * 2).min(CAP);
                let want = data.want;
                let args_fn = state.sections[section].args;
                let spec = state.spec.clone();
                Some(Job {
                    task: Task::Fb(args_fn(&spec, want), None),
                    tag: Tag::Category {
                        session: self.session,
                        section,
                    },
                })
            }
        };
        let Some(job) = job else {
            self.note(&t("Items are already loading…"));
            return;
        };
        self.show_more(section, false);
        ui.send(job);
    }

    fn selected(&self, section: usize) -> Option<Record> {
        let index = self.lists[section].get_selection()? as usize;
        self.state.lock().unwrap().data[section]
            .records
            .get(index)
            .cloned()
    }

    fn activate(&self, ui: &Ui, section: usize) {
        if self.on_more_row(section) {
            self.load_more(ui, section);
            return;
        }
        let Some(record) = self.selected(section) else {
            return;
        };
        let kind = self.state.lock().unwrap().sections[section].kind;
        match kind {
            Kind::Info => {}
            Kind::Browser => {
                let url = record.field(1).trim().to_owned();
                if url.is_empty() || url == "-" {
                    self.note(&t("This row has no link to open."));
                } else {
                    open_url(&url);
                }
            }
            Kind::Read | Kind::Posts => self.open_post(ui, &self.dialog, section, Over::Read),
        }
    }

    /// Opens the reader over this window on the selected post row, doing
    /// `what` first (read, react, comment, share) — the same actions the
    /// group window's post menu offers (issue #37).
    fn open_post(&self, ui: &Ui, dialog: &Dialog, section: usize, what: Over) {
        let Some(record) = self.selected(section) else {
            return;
        };
        let kind = self.state.lock().unwrap().sections[section].kind;
        let reading = matches!(what, Over::Read);
        match kind {
            Kind::Read => {
                let url = record.field(1).trim().to_owned();
                if url.is_empty() || url == "-" {
                    self.note(&t("This row has no link to open."));
                } else if super::post_dialog::open_over(ui, &url, what) {
                    self.lists[section].set_focus();
                } else {
                    dialog.end_modal(ID_OK);
                }
            }
            Kind::Posts => {
                let spec = self.state.lock().unwrap().spec.clone();
                let Some(target) =
                    super::post_target(&View::PostsOf(spec), &record).map(str::to_owned)
                else {
                    self.note(&t("This post row has no link, so it cannot be opened."));
                    return;
                };
                match blindfb_core::posts::reader_url(&target) {
                    Some(url) => {
                        if super::post_dialog::open_over(ui, &url, what) {
                            self.lists[section].set_focus();
                        } else {
                            dialog.end_modal(ID_OK);
                        }
                    }
                    None if reading => {
                        if wx_utils::confirm(
                            dialog,
                            t("BlindFB cannot read this kind of item yet (for example a photo album). Open it in your web browser?"),
                            &t("Open post"),
                        ) {
                            open_url(&blindfb_core::fb::web_url(&target));
                        }
                    }
                    None => {
                        self.note(&t(
                            "BlindFB cannot open this kind of item in the reader, so it cannot be reacted to, commented on or shared here.",
                        ));
                    }
                }
            }
            Kind::Browser | Kind::Info => {}
        }
    }

    /// A post context-menu command on the section whose menu is open.
    fn post_action(&self, ui: &Ui, dialog: &Dialog, id: i32) {
        let section = *self.menu_section.lock().unwrap();
        match id {
            ID_CAT_OPEN => self.open_post(ui, dialog, section, Over::Read),
            ID_CAT_SHARE => self.open_post(ui, dialog, section, Over::Share),
            ID_CAT_COMMENT => self.open_post(ui, dialog, section, Over::Comment),
            _ if (ID_CAT_REACT..ID_CAT_REACT + REACTIONS.len() as i32).contains(&id) => {
                let index = (id - ID_CAT_REACT) as usize;
                if let Some(reaction) = REACTIONS.get(index) {
                    self.open_post(ui, dialog, section, Over::React(reaction));
                }
            }
            _ => {}
        }
    }
}

/// A reaction confirmed elsewhere (the reader over this window, or the
/// main list): update the open category window's copy of the post to
/// match, so reopening a React menu shows the new check state
/// (issue #80).
pub(super) fn reaction_changed(ui: &Ui, post: &str, reaction: Option<&str>) {
    let window = ui.categories_window.lock().unwrap().clone();
    let Some(window) = window else {
        return;
    };
    {
        let mut state = window.state.lock().unwrap();
        let view = View::PostsOf(state.spec.clone());
        for data in &mut state.data {
            for record in &mut data.records {
                if super::post_target(&view, record).is_some_and(|target| {
                    target == post
                        || blindfb_core::fb::web_url(target) == blindfb_core::fb::web_url(post)
                }) {
                    record.reaction = reaction.map(str::to_owned);
                }
            }
        }
    }
}

fn record_label(record: &Record) -> String {
    let info = record.field(2);
    if info.is_empty() {
        record.field(0).to_owned()
    } else {
        format!("{} — {}", record.field(0), info)
    }
}

fn refresh_note(window: &CategoriesWindow) {
    let state = window.state.lock().unwrap();
    let parts: Vec<String> = state
        .sections
        .iter()
        .zip(state.data.iter())
        .map(|(section, data)| match data.count {
            Some(n) if data.loading => tf!("{label}: {n} so far", label = section.label, n = n),
            Some(n) => tf!("{label}: {n}", label = section.label, n = n),
            None => tf!("{label}: loading", label = section.label),
        })
        .collect();
    window.note(&parts.join(". "));
}

/// The group's category tabs, in Facebook's order after Discussion,
/// Members and Photos (which the group window itself shows). False when the reader
/// opened from it left for another view, so the group window closes too.
pub(super) fn open_group_categories(ui: &Ui, name: &str, url: &str) -> bool {
    let sections = vec![
        Section {
            label: t("Featured"),
            list_name: t("Featured posts in this group. Enter opens the selected post. Applications or Shift+F10 for post actions, including react"),
            more_label: t("Load more posts"),
            kind: Kind::Posts,
            args: featured_args,
        },
        Section {
            label: t("Videos"),
            list_name: t("Videos in this group. Enter opens the selected video. Applications or Shift+F10 for post actions, including react"),
            more_label: t("Load more videos"),
            kind: Kind::Read,
            args: group_videos_args,
        },
        Section {
            label: t("Files"),
            list_name: t(
                "Files in this group. Enter opens the post that shared the selected file. Applications or Shift+F10 for post actions, including react",
            ),
            more_label: t("Load more files"),
            kind: Kind::Read,
            args: group_files_args,
        },
        Section {
            label: t("Events"),
            list_name: t("Events in this group. Enter opens the selected event in your web browser"),
            more_label: t("Load more events"),
            kind: Kind::Browser,
            args: group_events_args,
        },
        Section {
            label: t("About"),
            list_name: t("About this group, one row per section"),
            more_label: t("Load more"),
            kind: Kind::Info,
            args: about_args,
        },
    ];
    open_categories(
        ui,
        &tf!("Categories for {name}", name = name),
        url.to_owned(),
        sections,
    )
}

fn open_categories(ui: &Ui, title: &str, spec: String, sections: Vec<Section>) -> bool {
    if ui.categories_window.lock().unwrap().is_some() {
        ui.status(&t("A categories window is already open. Close it to open another."));
        return true;
    }
    let session = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    let dialog = Dialog::builder(&ui.frame, title)
        .with_size(900, 700)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    let mut lists = Vec::new();
    for section in &sections {
        let label = StaticText::builder(&dialog).with_label(&section.label).build();
        let list = ListBox::builder(&dialog).build();
        list.set_name(&section.list_name);
        root.add(&label, 0, SizerFlag::All, 4);
        root.add(&list, 2, SizerFlag::Expand | SizerFlag::All, 4);
        lists.push(list);
    }
    let status_label = StaticText::builder(&dialog).with_label(&t("Status")).build();
    let status = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::ReadOnly)
        .build();
    status.set_name(&t("Status"));
    status.enable_focus_from_keyboard();
    status.change_value(&t("Loading…"));
    let close = Button::builder(&dialog)
        .with_id(ID_CANCEL)
        .with_label(&t("C&lose"))
        .build();
    root.add(&status_label, 0, SizerFlag::All, 4);
    root.add(&status, 0, SizerFlag::Expand | SizerFlag::All, 4);
    root.add(&close, 0, SizerFlag::All, 4);
    dialog.set_sizer(root, true);

    let data = sections
        .iter()
        .map(|_| SectionData {
            want: FIRST,
            loading: true,
            ..Default::default()
        })
        .collect();
    let window = CategoriesWindow {
        session,
        dialog,
        lists: lists.clone(),
        status,
        state: Arc::new(Mutex::new(CatState {
            spec: spec.clone(),
            sections,
            data,
        })),
        menu_section: Arc::new(Mutex::new(0)),
    };
    *ui.categories_window.lock().unwrap() = Some(window.clone());

    for (section, list) in lists.iter().enumerate() {
        let args = {
            let state = window.state.lock().unwrap();
            (state.sections[section].args)(&state.spec, FIRST)
        };
        ui.send(Job {
            task: Task::Fb(args, None),
            tag: Tag::Category { session, section },
        });
        let (w, u) = (window.clone(), ui.clone());
        list.on_item_double_clicked(move |_| w.activate(&u, section));
        super::type_ahead::attach(list, |_| {});
        // Post rows carry the group window's post menu (issue #37):
        // open, share, comment and the React submenu.
        let kind = window.state.lock().unwrap().sections[section].kind;
        if matches!(kind, Kind::Posts | Kind::Read) {
            let w = window.clone();
            let list = lists[section];
            list.bind_internal(EventType::CONTEXT_MENU, move |event| {
                event.skip(false);
                let Some(record) = w.selected(section) else {
                    return;
                };
                *w.menu_section.lock().unwrap() = section;
                let mut menu = Menu::builder()
                    .append_item(ID_CAT_OPEN, &t("&Open post and comments"), "")
                    .append_item(ID_CAT_SHARE, &t("S&hare…"), "")
                    .append_item(ID_CAT_COMMENT, &t("&Comment…"), "")
                    .build();
                let current = record.reaction.as_deref();
                let react = Menu::builder().build();
                for (i, reaction) in REACTIONS.iter().enumerate() {
                    let label = super::reaction_label(reaction);
                    react.append(ID_CAT_REACT + i as i32, &label, "", ItemKind::Check);
                    react.check_item(
                        ID_CAT_REACT + i as i32,
                        *reaction != "none" && current == Some(*reaction),
                    );
                }
                menu.append_submenu(react, &super::react_submenu_title(current), "");
                w.lists[section].popup_menu(&mut menu, None);
            });
        }
    }
    let (w, u) = (window.clone(), ui.clone());
    dialog.on_char_hook(move |event| {
        if let WindowEventData::Keyboard(key) = &event {
            if matches!(key.get_key_code(), Some(WXK_RETURN | WXK_NUMPAD_ENTER)) {
                if let Some(section) = w.lists.iter().position(|list| list.has_focus()) {
                    event.skip(false);
                    w.activate(&u, section);
                    return;
                }
            }
        }
        event.skip(true);
    });
    let (w, u) = (window.clone(), ui.clone());
    let d = dialog;
    dialog.bind_internal(EventType::MENU, move |event| {
        let id = event.get_id();
        if id == ID_CAT_OPEN
            || id == ID_CAT_COMMENT
            || id == ID_CAT_SHARE
            || (ID_CAT_REACT..ID_CAT_REACT + REACTIONS.len() as i32).contains(&id)
        {
            event.skip(false);
            w.post_action(&u, &d, id);
        } else {
            event.skip(true);
        }
    });

    let d = dialog;
    close.on_click(move |_| d.end_modal(ID_CANCEL));
    let d = dialog;
    dialog.bind_internal(EventType::CLOSE_WINDOW, move |event| {
        event.skip(false);
        d.end_modal(ID_CANCEL);
    });

    if let Some(first) = lists.first() {
        first.set_focus();
    }
    let left = dialog.show_modal() == ID_OK;
    ui.categories_window.lock().unwrap().take();
    dialog.destroy();
    if left {
        ui.items.set_focus();
    }
    !left
}

fn fill_category(window: &CategoriesWindow, section: usize, raw: &str) {
    let kind = window.state.lock().unwrap().sections[section].kind;
    let records = if kind == Kind::Posts {
        parse_feed(raw)
    } else {
        parse_records(raw)
    };
    let label_of = |record: &Record| {
        if kind == Kind::Posts {
            super::display_for(&View::Feed, record)
        } else {
            record_label(record)
        }
    };
    let first = window.state.lock().unwrap().data[section].records.is_empty();
    if first {
        window.lists[section].clear();
        for record in &records {
            window.lists[section].append(&label_of(record));
        }
        if !records.is_empty() {
            window.lists[section].set_selection(0, true);
        }
        let mut state = window.state.lock().unwrap();
        state.data[section].count = Some(records.len());
        state.data[section].records = records;
    } else {
        window.show_more(section, false);
        // A post by itself, not by its whole row: its age and counts change between reads.
        let key = |record: &Record| match kind {
            Kind::Posts => feed_record_key(record),
            _ => row_key(record),
        };
        let known: std::collections::HashSet<String> =
            window.state.lock().unwrap().data[section].records.iter().map(key).collect();
        let mut fresh = Vec::new();
        for record in records {
            if !known.contains(&key(&record)) {
                window.lists[section].append(&label_of(&record));
                fresh.push(record);
            }
        }
        let mut state = window.state.lock().unwrap();
        state.data[section].records.extend(fresh);
        state.data[section].count = Some(state.data[section].records.len());
    }
    refresh_note(window);
}

pub(super) fn deliver_category(ui: &Ui, session: u64, section: usize, result: Result<String, String>) {
    let window = ui.categories_window.lock().unwrap().clone();
    let Some(window) = window.filter(|w| w.session == session) else {
        return;
    };
    if section >= window.state.lock().unwrap().sections.len() {
        return;
    }
    match result {
        Ok(raw) => {
            let kind = window.state.lock().unwrap().sections[section].kind;
            let returned = if kind == Kind::Posts {
                parse_feed(&raw).len()
            } else {
                parse_records(&raw).len()
            };
            fill_category(&window, section, &raw);
            let want = window.state.lock().unwrap().data[section].want;
            window.state.lock().unwrap().data[section].loading = false;
            window.show_more(section, returned >= want as usize && want < CAP);
            refresh_note(&window);
        }
        Err(e) => {
            window.state.lock().unwrap().data[section].loading = false;
            window.show_more(section, true);
            let label = window.state.lock().unwrap().sections[section].label.clone();
            window.note(&tf!("{label} could not load: {error}", label = label, error = e));
        }
    }
}

// ---- The profile Categories picker ----

enum CatAction {
    /// An existing main-window view (Posts / About / Friends).
    View(View),
    /// A media list loaded into the picker's results list.
    Load { args: ArgsFn },
}

struct ProfileCatState {
    who: String,
    actions: Vec<CatAction>,
    records: Vec<Record>,
    want: u32,
    loading: bool,
    current: Option<usize>,
    pending: Option<View>,
}

#[derive(Clone)]
pub(super) struct ProfileCategoriesWindow {
    session: u64,
    dialog: Dialog,
    results: ListBox,
    status: TextCtrl,
    state: Arc<Mutex<ProfileCatState>>,
}

impl ProfileCategoriesWindow {
    pub(super) fn dialog(&self) -> Dialog {
        self.dialog
    }

    fn note(&self, text: &str) {
        if self.status.get_value() != text {
            self.status.change_value(text);
        }
    }

    fn show_more(&self, show: bool) {
        let rows = self.state.lock().unwrap().records.len();
        if self.results.get_count() as usize > rows {
            if self.results.get_selection().is_some_and(|i| i as usize == rows) && rows > 0 {
                self.results.set_selection(rows as u32 - 1, true);
            }
            self.results.delete(rows as u32);
        }
        if show {
            self.results.append(&t("Load more"));
        }
    }

    fn on_more_row(&self) -> bool {
        let rows = self.state.lock().unwrap().records.len();
        self.results.get_count() as usize > rows
            && self.results.get_selection().is_some_and(|i| i as usize == rows)
    }

    fn load(&self, ui: &Ui, action: usize, more: bool) {
        let job = {
            let mut state = self.state.lock().unwrap();
            if state.loading {
                None
            } else if more {
                state.loading = true;
                state.want = (state.want * 2).min(CAP);
                let want = state.want;
                match &state.actions[action] {
                    CatAction::Load { args, .. } => Some(Job {
                        task: Task::Fb(args(&state.who.clone(), want), None),
                        tag: Tag::ProfileCategory(self.session),
                    }),
                    CatAction::View(_) => None,
                }
            } else {
                state.loading = true;
                state.current = Some(action);
                state.want = FIRST;
                state.records = Vec::new();
                match &state.actions[action] {
                    CatAction::Load { args, .. } => Some(Job {
                        task: Task::Fb(args(&state.who.clone(), FIRST), None),
                        tag: Tag::ProfileCategory(self.session),
                    }),
                    CatAction::View(_) => None,
                }
            }
        };
        let Some(job) = job else {
            self.note(&t("Items are already loading…"));
            return;
        };
        if more {
            self.show_more(false);
        } else {
            self.results.clear();
            self.note(&t("Loading…"));
        }
        ui.send(job);
    }

    fn activate_category(&self, ui: &Ui, index: usize) {
        {
            let mut state = self.state.lock().unwrap();
            match state.actions.get(index) {
                Some(CatAction::View(view)) => state.pending = Some(view.clone()),
                Some(CatAction::Load { .. }) => {
                    drop(state);
                    self.load(ui, index, false);
                    return;
                }
                None => return,
            }
        }
        self.dialog.end_modal(ID_OK);
    }

    fn activate_result(&self, ui: &Ui) {
        if self.on_more_row() {
            let current = self.state.lock().unwrap().current;
            if let Some(action) = current {
                self.load(ui, action, true);
            }
            return;
        }
        let Some(index) = self.results.get_selection().map(|i| i as usize) else {
            return;
        };
        let record = self.state.lock().unwrap().records.get(index).cloned();
        let Some(record) = record else {
            return;
        };
        let url = record.field(1).trim().to_owned();
        if url.is_empty() || url == "-" {
            self.note(&t("This row has no link to open."));
        } else if super::post_dialog::open_over(ui, &url, Over::Read) {
            self.results.set_focus();
        } else {
            self.dialog.end_modal(ID_OK);
        }
    }
}

/// The Categories picker for the profile in `who`: Posts, About and
/// Friends open their existing views; Photos (of you / your photos),
/// Albums and Reels load into the results list.
pub(super) fn open_profile_categories(ui: &Ui, who: &str) {
    if ui.profile_categories_window.lock().unwrap().is_some() {
        ui.status(&t("A categories window is already open. Close it to open another."));
        return;
    }
    let session = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    let dialog = Dialog::builder(&ui.frame, &tf!("Categories for {who}", who = who))
        .with_size(900, 700)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    let cats_label = StaticText::builder(&dialog).with_label(&t("Cate&gories")).build();
    let cats = ListBox::builder(&dialog).build();
    cats.set_name(&t(
        "Categories for this profile. Enter on Posts, About or Friends opens that view; Enter on Photos, Albums or Reels loads the list below",
    ));
    let labels = [
        t("Posts"),
        t("About"),
        t("Friends"),
        t("Photos of you"),
        t("Your photos"),
        t("Albums"),
        t("Reels"),
    ];
    for label in &labels {
        cats.append(label);
    }
    cats.set_selection(0, true);
    let results_label = StaticText::builder(&dialog).with_label(&t("&Results")).build();
    let results = ListBox::builder(&dialog).build();
    results.set_name(&t("Results for the chosen category. Enter opens the selected item"));
    let status_label = StaticText::builder(&dialog).with_label(&t("Status")).build();
    let status = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::ReadOnly)
        .build();
    status.set_name(&t("Status"));
    status.enable_focus_from_keyboard();
    status.change_value(&t("Choose a category."));
    let close = Button::builder(&dialog)
        .with_id(ID_CANCEL)
        .with_label(&t("C&lose"))
        .build();
    root.add(&cats_label, 0, SizerFlag::All, 4);
    root.add(&cats, 1, SizerFlag::Expand | SizerFlag::All, 4);
    root.add(&results_label, 0, SizerFlag::All, 4);
    root.add(&results, 2, SizerFlag::Expand | SizerFlag::All, 4);
    root.add(&status_label, 0, SizerFlag::All, 4);
    root.add(&status, 0, SizerFlag::Expand | SizerFlag::All, 4);
    root.add(&close, 0, SizerFlag::All, 4);
    dialog.set_sizer(root, true);

    let actions = vec![
        CatAction::View(View::PostsOf(who.to_owned())),
        CatAction::View(View::ProfileOf(who.to_owned())),
        CatAction::View(View::FriendsOf(who.to_owned())),
        CatAction::Load { args: photos_of_args },
        CatAction::Load { args: photos_by_args },
        CatAction::Load { args: profile_albums_args },
        CatAction::Load { args: profile_reels_args },
    ];
    let window = ProfileCategoriesWindow {
        session,
        dialog,
        results,
        status,
        state: Arc::new(Mutex::new(ProfileCatState {
            who: who.to_owned(),
            actions,
            records: Vec::new(),
            want: FIRST,
            loading: false,
            current: None,
            pending: None,
        })),
    };
    *ui.profile_categories_window.lock().unwrap() = Some(window.clone());

    let (w, u) = (window.clone(), ui.clone());
    cats.on_item_double_clicked(move |_| {
        if let Some(index) = cats.get_selection() {
            w.activate_category(&u, index as usize);
        }
    });
    let (w, u) = (window.clone(), ui.clone());
    results.on_item_double_clicked(move |_| w.activate_result(&u));
    let (w, u) = (window.clone(), ui.clone());
    dialog.on_char_hook(move |event| {
        if let WindowEventData::Keyboard(key) = &event {
            if matches!(key.get_key_code(), Some(WXK_RETURN | WXK_NUMPAD_ENTER)) {
                if cats.has_focus() {
                    event.skip(false);
                    if let Some(index) = cats.get_selection() {
                        w.activate_category(&u, index as usize);
                    }
                    return;
                }
                if results.has_focus() {
                    event.skip(false);
                    w.activate_result(&u);
                    return;
                }
            }
        }
        event.skip(true);
    });
    super::type_ahead::attach(&cats, |_| {});
    super::type_ahead::attach(&results, |_| {});

    let d = dialog;
    close.on_click(move |_| d.end_modal(ID_CANCEL));
    let d = dialog;
    dialog.bind_internal(EventType::CLOSE_WINDOW, move |event| {
        event.skip(false);
        d.end_modal(ID_CANCEL);
    });

    cats.set_focus();
    dialog.show_modal();
    ui.profile_categories_window.lock().unwrap().take();
    let pending = window.state.lock().unwrap().pending.take();
    dialog.destroy();
    if let Some(view) = pending {
        load_view(ui, view);
    }
    ui.items.set_focus();
}

pub(super) fn deliver_profile_category(ui: &Ui, session: u64, result: Result<String, String>) {
    let window = ui.profile_categories_window.lock().unwrap().clone();
    let Some(window) = window.filter(|w| w.session == session) else {
        return;
    };
    match result {
        Ok(raw) => {
            let records = parse_records(&raw);
            let returned = records.len();
            let first = window.state.lock().unwrap().records.is_empty();
            if first {
                window.results.clear();
                for record in &records {
                    window.results.append(&record_label(record));
                }
                if !records.is_empty() {
                    window.results.set_selection(0, true);
                }
                window.state.lock().unwrap().records = records;
            } else {
                window.show_more(false);
                let known: std::collections::HashSet<String> = window
                    .state
                    .lock()
                    .unwrap()
                    .records
                    .iter()
                    .map(row_key)
                    .collect();
                let mut fresh = Vec::new();
                for record in records {
                    if !known.contains(&row_key(&record)) {
                        window.results.append(&record_label(&record));
                        fresh.push(record);
                    }
                }
                window.state.lock().unwrap().records.extend(fresh);
            }
            let total = window.state.lock().unwrap().records.len();
            let want = window.state.lock().unwrap().want;
            window.state.lock().unwrap().loading = false;
            window.show_more(returned >= want as usize && want < CAP);
            window.note(&tf!("{n} items", n = total));
        }
        Err(e) => {
            window.state.lock().unwrap().loading = false;
            window.show_more(true);
            window.note(&tf!("This category could not load: {error}", error = e));
        }
    }
}
