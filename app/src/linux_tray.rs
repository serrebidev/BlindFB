//! The Linux tray icon as a StatusNotifierItem.
//!
//! wx's TaskBarIcon on Linux is a GtkStatusIcon: an XEmbed plug in the
//! notification area. Panels expose that plug to assistive technology
//! as a nameless icon with no action, so a screen-reader user can focus
//! it but cannot press Enter on it or open its context menu from the
//! keyboard; apps that work there (Telegram, Discord) register a
//! StatusNotifierItem, which the panel shows as a named button whose
//! click action sends Activate. This module registers the same
//! protocol through ksni and reports every request over a channel; the
//! UI timer drains it and does the window work on the UI thread. When
//! no StatusNotifier host is running, `spawn` returns None and the wx
//! icon stays the tray.

use std::sync::mpsc::{Receiver, Sender};

/// What the tray asked for, drained by the UI timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    Toggle,
    Exit,
}

struct Inner {
    toggle_label: String,
    exit_label: String,
    commands: Sender<TrayCommand>,
}

fn pixmap() -> Vec<ksni::Icon> {
    // The same plain blue square the wx tray draws, as ARGB.
    let mut data = Vec::with_capacity(32 * 32 * 4);
    for _ in 0..32 * 32 {
        data.extend_from_slice(&[255, 30, 100, 200]);
    }
    vec![ksni::Icon {
        width: 32,
        height: 32,
        data,
    }]
}

impl ksni::Tray for Inner {
    fn id(&self) -> String {
        "blindfb".into()
    }

    fn title(&self) -> String {
        "BlindFB".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        pixmap()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: String::new(),
            icon_pixmap: pixmap(),
            title: "BlindFB".into(),
            description: "BlindFB".into(),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        let _ = self.commands.send(TrayCommand::Toggle);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        let _ = self.commands.send(TrayCommand::Toggle);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: self.toggle_label.clone(),
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    let _ = tray.commands.send(TrayCommand::Toggle);
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: self.exit_label.clone(),
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    let _ = tray.commands.send(TrayCommand::Exit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// The live tray: dropping the handle alone does not remove the icon,
/// so `shutdown` is called on exit.
pub struct LinuxTray {
    handle: ksni::blocking::Handle<Inner>,
    pub commands: Receiver<TrayCommand>,
}

impl LinuxTray {
    pub fn shutdown(&self) {
        let _ = self.handle.shutdown();
    }
}

/// Registers the StatusNotifierItem; None when the desktop has no SNI
/// host, leaving the wx tray icon as the fallback.
pub fn spawn(toggle_label: String, exit_label: String) -> Option<LinuxTray> {
    use ksni::blocking::TrayMethods as _;
    let (sender, receiver) = std::sync::mpsc::channel();
    let tray = Inner {
        toggle_label,
        exit_label,
        commands: sender,
    };
    let handle = tray.spawn().ok()?;
    Some(LinuxTray {
        handle,
        commands: receiver,
    })
}
