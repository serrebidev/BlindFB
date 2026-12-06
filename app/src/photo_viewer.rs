//! A Facebook photo alone on the screen, at full size: what Be My Eyes, the
//! screen reader's own picture description or its OCR need to see. Nothing
//! loads until asked, so reading posts stays as fast as before. The arrow
//! keys walk the other photos of the same post or album.

use super::{Done, Job, Tag, Task, Ui, show_error};
use blindfb_core::describe;
use blindfb_core::posts::photo_id;
use blindfb_core::tf;
use patois::t;
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use wx_utils::{show_info, show_warning};
use wxdragon::keycode::{WXK_ESCAPE, WXK_LEFT, WXK_PAGEDOWN, WXK_PAGEUP, WXK_RIGHT};
use wxdragon::prelude::*;

/// The viewer on screen: where the arrows move from, and the window a new photo replaces.
struct Open {
    id: u64,
    frame: Frame,
    /// The photo page now showing.
    url: String,
    /// The downloaded photo on disk: what Ctrl+D describes.
    path: String,
    /// The photo first opened, to tell when the walk has gone all the way round.
    start: String,
    title: String,
    loading: bool,
    describing: bool,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    // GUI thread only: every caller is a wx event or the results timer.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Fetch the full-size picture behind a Facebook photo link; [`show`] opens it.
pub(super) fn request(ui: &Ui, url: &str) {
    let message = t("Opening the photo…");
    match ui.post_reader.borrow().as_ref() {
        Some(reader) => reader.message(ui, &message),
        None => ui.status(&message),
    }
    send(ui, &blindfb_core::fb::web_url(url), 0);
}

fn send(ui: &Ui, url: &str, step: i32) {
    let _ = ui
        .jobs
        .send(Job { task: Task::Photo { url: url.to_owned(), step }, tag: Tag::Photo(step) });
}

/// Move the open viewer to the next (1) or previous (-1) photo.
fn step(ui: &Ui, step: i32) {
    let url = OPEN.with(|open| {
        let mut open = open.borrow_mut();
        let open = open.as_mut().filter(|open| !open.loading)?;
        open.loading = true;
        open.frame.set_title(&if step > 0 {
            t("Loading the next photo…")
        } else {
            t("Loading the previous photo…")
        });
        Some(open.url.clone())
    });
    if let Some(url) = url {
        send(ui, &url, step);
    }
}

/// The downloaded photo, full screen over `modal` (the window the user is in).
/// A photo the arrows asked for replaces the one showing.
pub(super) fn show(ui: &Ui, modal: Option<Dialog>, step: i32, result: Result<String, String>) {
    // Only a step reuses the walk: a photo opened afresh starts its own.
    let previous = OPEN.with(|open| open.borrow_mut().take());
    if step != 0 && previous.is_none() {
        // The viewer was closed while the next photo loaded.
        return;
    }
    let opened = result.and_then(|raw| {
        let value: serde_json::Value =
            serde_json::from_str(&raw).map_err(|error| error.to_string())?;
        let path = value["path"].as_str().unwrap_or_default().to_owned();
        let url = value["url"].as_str().unwrap_or_default().to_owned();
        let alt = value["alt"].as_str().unwrap_or_default().trim().to_owned();
        // No decode on this UI thread (audit H4): the photo worker already
        // decoded and downscaled a raw-RGBA display copy; reading it back
        // and building the bitmap is a memory copy. `path` still names the
        // original download, which Ctrl+S saves and Ctrl+D describes.
        let display = blindfb_core::photo_display::DisplayPhoto {
            rgba_path: value["display_path"].as_str().unwrap_or_default().into(),
            width: u32::try_from(value["width"].as_u64().unwrap_or_default())
                .unwrap_or_default(),
            height: u32::try_from(value["height"].as_u64().unwrap_or_default())
                .unwrap_or_default(),
        };
        if display.width == 0 || display.height == 0 {
            return Err(t("The photo could not be opened."));
        }
        let raw = blindfb_core::photo_display::read_rgba(&display)?;
        let bitmap = Bitmap::from_rgba(&raw, display.width, display.height)
            .ok_or_else(|| t("The photo could not be opened."))?;
        Ok((path, url, alt, bitmap))
    });
    let (path, url, alt, bitmap) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            ui.status(&t("Error"));
            match previous {
                // A failed step leaves the photo that was showing, and says why over it.
                Some(mut open) if step != 0 => {
                    open.loading = false;
                    open.frame.set_title(&open.title);
                    show_error(&open.frame, &error, &t("View photo"));
                    let frame = open.frame;
                    OPEN.with(|slot| *slot.borrow_mut() = Some(open));
                    frame.set_focus();
                }
                previous => {
                    OPEN.with(|slot| *slot.borrow_mut() = previous);
                    let parent: &dyn WxWidget = match &modal {
                        Some(dialog) => dialog,
                        None => &ui.frame,
                    };
                    show_error(parent, &error, &t("View photo"));
                }
            }
            return;
        }
    };
    ui.status(&t("Done"));
    let saved_path = path.clone();
    let start = match &previous {
        Some(open) if step != 0 => open.start.clone(),
        _ => photo_id(&url).to_owned(),
    };
    let description =
        if alt.is_empty() { t("Photo") } else { tf!("Photo: {description}", description = alt) };
    let mut title = tf!(
        "{description}. Right and Left arrows: next and previous photo. Escape closes, Ctrl+C copies the photo, Ctrl+S saves it, Ctrl+D describes the photo.",
        description = description
    );
    if step != 0 && photo_id(&url) == start {
        title = tf!("Back at the first photo you opened. {title}", title = title);
    }
    let frame = match &modal {
        Some(dialog) => Frame::builder().with_parent(dialog),
        None => Frame::builder().with_parent(&ui.frame),
    }
    .with_title(&title)
    .build();
    frame.set_background_color(wxdragon::color::colours::BLACK);
    let picture =
        wxdragon::widgets::GenericStaticBitmap::new_with_bitmap(&frame, ID_ANY as Id, &bitmap);
    picture.set_scale_mode(ScaleMode::AspectFit);
    picture.set_name(&description);
    let sizer = BoxSizer::builder(Orientation::Vertical).build();
    sizer.add(&picture, 1, SizerFlag::Expand, 0);
    frame.set_sizer(sizer, true);
    let u = ui.clone();
    frame.on_char_hook(move |event| {
        let WindowEventData::Keyboard(key) = &event else {
            event.skip(true);
            return;
        };
        let code = key.get_key_code();
        if code == Some(WXK_ESCAPE) {
            event.skip(false);
            frame.close(true);
        } else if matches!(code, Some(WXK_RIGHT | WXK_PAGEDOWN)) {
            event.skip(false);
            self::step(&u, 1);
        } else if matches!(code, Some(WXK_LEFT | WXK_PAGEUP)) {
            event.skip(false);
            self::step(&u, -1);
        } else if key.control_down() && code == Some('C' as i32) {
            event.skip(false);
            let clipboard = Clipboard::get();
            let copied = clipboard.open() && {
                let copied = clipboard.set_data(&mut BitmapDataObject::new(&bitmap));
                clipboard.flush();
                clipboard.close();
                copied
            };
            if copied {
                show_info(&frame, t("Photo copied."), &t("View photo"));
            } else {
                show_error(&frame, t("Could not copy to the clipboard."), &t("View photo"));
            }
        } else if key.control_down() && code == Some('S' as i32) {
            event.skip(false);
            save(&frame, &path);
        } else if key.control_down() && code == Some('D' as i32) {
            event.skip(false);
            self::describe(&u);
        } else {
            event.skip(true);
        }
    });
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    frame.on_close(move |event| {
        // Escape or Alt+F4: forget this window, unless a newer photo already replaced it.
        OPEN.with(|open| {
            let mut open = open.borrow_mut();
            if open.as_ref().is_some_and(|open| open.id == id) {
                *open = None;
            }
        });
        event.skip(true);
    });
    frame.show(true);
    frame.show_full_screen(true);
    frame.raise();
    frame.set_focus();
    OPEN.with(|open| {
        *open.borrow_mut() = Some(Open {
            id,
            frame,
            url,
            path: saved_path,
            start,
            title,
            loading: false,
            describing: false,
        });
    });
    // Close the old window after the new one has the screen, so focus never drops to the reader.
    if let Some(old) = previous {
        old.frame.close(true);
    }
}

fn save(frame: &Frame, path: &str) {
    let (filename, wildcard) = if Path::new(path).extension().is_some_and(|ext| ext == "png") {
        ("photo.png", format!("{} (*.png)|*.png", t("Photo")))
    } else {
        // TRANSLATORS: a file-type filter; translate "JPEG pictures" only, keep "(*.jpg)|*.jpg".
        ("photo.jpg", t("JPEG pictures (*.jpg)|*.jpg"))
    };
    let dialog = FileDialog::builder(frame)
        .with_message(&t("Save photo"))
        .with_default_file(filename)
        .with_wildcard(&wildcard)
        .with_style(FileDialogStyle::Save | FileDialogStyle::OverwritePrompt)
        .build();
    if dialog.show_modal() != ID_OK {
        return;
    }
    if let Some(target) = dialog.get_path() {
        if let Err(error) = std::fs::copy(path, &target) {
            show_error(
                frame,
                tf!("The photo could not be saved: {error}", error = error),
                &t("Save photo"),
            );
        }
    }
}

/// Ctrl+D: describe the photo on screen with the user's own OpenRouter key.
/// Without a key the answer is where to add one, not an error dump.
fn describe(ui: &Ui) {
    let job = OPEN.with(|open| {
        let mut open = open.borrow_mut();
        let open = open.as_mut().filter(|open| !open.loading && !open.describing)?;
        open.describing = true;
        open.frame.set_title(&t("Describing the photo…"));
        Some((open.id, open.frame, open.url.clone(), open.path.clone()))
    });
    let Some((id, frame, url, path)) = job else { return };
    if let Some(text) = describe::cached_description(&describe::image_key(&url)) {
        show_description(ui, id, Ok(text));
        return;
    }
    let Some(key) = describe::api_key() else {
        OPEN.with(|open| {
            if let Some(open) = open.borrow_mut().as_mut() {
                open.describing = false;
                open.frame.set_title(&open.title);
            }
        });
        show_warning(
            &frame,
            t("To describe a photo, first add your OpenRouter API key under File, Settings."),
            &t("Describe photo"),
        );
        frame.set_focus();
        return;
    };
    let model = describe::model();
    let done_tx = ui.done_tx.clone();
    std::thread::spawn(move || {
        let result = describe::describe_photo_file(&url, Path::new(&path), &key, &model);
        let _ = done_tx.send(Done { tag: Tag::DescribeImage(id), result });
    });
}

/// The finished description, in a dialog over the photo it describes, so it
/// can be read and copied. Focus lands in the text; closing returns focus
/// to the photo.
pub(super) fn show_description(ui: &Ui, id: u64, result: Result<String, String>) {
    let Some(frame) = OPEN.with(|open| {
        let mut open = open.borrow_mut();
        let open = open.as_mut().filter(|open| open.id == id)?;
        open.describing = false;
        open.frame.set_title(&open.title);
        Some(open.frame)
    }) else {
        return;
    };
    let text = match result {
        Ok(text) => text,
        Err(error) => {
            ui.status(&t("Error"));
            show_error(&frame, &error, &t("Describe photo"));
            frame.set_focus();
            return;
        }
    };
    ui.status(&t("Done"));
    show_description_text(&frame, &text);
    frame.set_focus();
}

pub(super) fn show_description_text(parent: &dyn WxWidget, text: &str) {
    let dialog = Dialog::builder(parent, &t("Image description"))
        .with_size(640, 480)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .build();
    dialog.set_escape_id(ID_CANCEL);
    let root = BoxSizer::builder(Orientation::Vertical).build();
    let body = TextCtrl::builder(&dialog)
        .with_style(TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly)
        .build();
    body.set_name(&t("Image description"));
    body.set_value(text);
    body.set_insertion_point(0);
    root.add(&body, 1, SizerFlag::Expand | SizerFlag::All, 6);
    let close = Button::builder(&dialog).with_id(ID_CANCEL).with_label(&t("Close")).build();
    close.set_default();
    root.add(&close, 0, SizerFlag::AlignRight | SizerFlag::All, 6);
    dialog.set_sizer_and_fit(root, true);
    dialog.centre();
    body.set_focus();
    dialog.show_modal();
    dialog.destroy();
}
