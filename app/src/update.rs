//! In-app updates: ship-shape against this repository's Forgejo Releases, verified with
//! minisign. The GitHub mirror (serrebidev/BlindFB, synced from Forgejo) is the backup source
//! when Forgejo is down or a download from it fails.
//!
//! The public key below is the one `cargo xtask minisign-key` made; its secret half signs
//! every release asset and lives in the `MINISIGN_KEY` secret, never in git.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ship_shape::ui::{self, CheckTrigger};
use ship_shape::{InstallKind, UpdateChannel, UpdaterConfig};
use wxdragon::prelude::{MessageDialog, MessageDialogStyle, WxWidget};

/// The second line of `assets/minisign.pub`, read in by build.rs.
const PUBLIC_KEY: &str = env!("BLINDFB_MINISIGN_PUBLIC_KEY");

/// Whether Nix installed this copy (Sona Linux, NixOS). Its folder is read-only, so
/// updates come from the system and never from here.
fn installed_by_nix() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.starts_with("/nix/store"))
}

pub fn check(parent: &dyn WxWidget, trigger: CheckTrigger) {
    if installed_by_nix() {
        if matches!(trigger, CheckTrigger::Manual) {
            MessageDialog::builder(
                parent,
                &patois::t("This copy is updated by your system's software manager, so it cannot update itself."),
                "BlindFB",
            )
            .with_style(MessageDialogStyle::OK | MessageDialogStyle::IconInformation)
            .build()
            .show_modal();
        }
        return;
    }
    let config = UpdaterConfig::new(
        "serrebi/BlindFB",
        "BlindFB",
        "BlindFB",
        PUBLIC_KEY,
        env!("CARGO_PKG_VERSION"),
    )
    .with_commit(env!("BLINDFB_COMMIT_HASH"))
    .with_install_kind(InstallKind::Portable)
    .with_api_base_url("https://git.serrebiradio.com/api/v1")
    .with_fallback("https://api.github.com", "serrebidev/BlindFB");
    // macOS publishes one disk image per architecture, so the name carries the suffix there.
    #[cfg(target_os = "macos")]
    let config = config.with_asset_suffix(if cfg!(target_arch = "aarch64") {
        "-arm64"
    } else {
        "-x64"
    });
    ui::run_update_check(Arc::new(config), parent, UpdateChannel::Stable, trigger);
}

/// How often the automatic startup check may run: at most once a day, so
/// restarting BlindFB never turns into update nagging (issue #86).
const AUTO_CHECK_INTERVAL: u64 = 24 * 60 * 60;

/// When the last automatic check ran, kept beside the other small settings
/// files in BlindFB's data folder.
fn auto_check_stamp() -> Option<PathBuf> {
    blindfb_core::backend::data_dir().map(|dir| dir.join("last-update-check"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// An automatic check is due when none has run yet, or the last one is at
/// least a day old. A stamp in the future (the clock moved back) is due too:
/// waiting for its date could put checks off for years.
fn auto_check_due(last: Option<u64>, now: u64) -> bool {
    match last {
        None => true,
        Some(last) => now < last || now >= last.saturating_add(AUTO_CHECK_INTERVAL),
    }
}

/// The startup check (issue #86): like `check` from the menu, but silent
/// unless an update is actually available, and throttled to once a day.
/// The stamp is written before checking, so a failed or offline check still
/// counts and the next start does not retry right away.
pub fn check_automatically(parent: &dyn WxWidget) {
    let stamp = auto_check_stamp();
    let last = stamp
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| text.trim().parse::<u64>().ok());
    let now = now_unix();
    if !auto_check_due(last, now) {
        return;
    }
    if let Some(path) = &stamp {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, now.to_string());
    }
    check(parent, CheckTrigger::Automatic);
}

/// Texts that ship-shape (the update dialogs) and wx-utils (Yes/No/Cancel) translate
/// through BlindFB's catalog. Never called: it only lists them for `cargo xtask i18n`,
/// which reads `t!` calls. `%s` is filled in by ship-shape after translation.
#[allow(dead_code)]
fn library_messages() -> Vec<String> {
    use patois::t;
    vec![
        t("Update to %s"),
        t("A new version of %s is available. Here's what's new:"),
        t("&Yes"),
        t("&No"),
        t("Cancel"),
        t("No release notes provided."),
        t("%s Update"),
        t("Downloading update..."),
        t("Preparing update..."),
        t("Error"),
        t("Update Ready"),
        t("No updates available."),
        t("No updates available. Latest version: %s"),
        t("Info"),
        t("Security verification failed. The update might have been tampered with: %s"),
        t("Security Error"),
        t("The update server returned HTTP error %s."),
        t("Could not reach the update server: %s"),
        t("Update cancelled."),
        t("Current version is not a valid semver."),
        t("Latest release tag is not a valid semver."),
        t("Latest release does not include downloadable assets."),
        t("Update is available but no matching download asset or signature was found."),
        t("Failed to parse release JSON"),
        t("Invalid public key"),
        t("Invalid signature"),
        t("Failed to read signature"),
        t("Signature verification failed"),
        t("Failed to create private download directory"),
        t("Failed to create file"),
        t("Failed to write file"),
        t("Failed to read file for verification"),
        t("Failed to rename verified file"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_key_is_a_minisign_public_key() {
        assert!(PUBLIC_KEY.starts_with("RW"), "got {PUBLIC_KEY:?}");
    }

    #[test]
    fn an_automatic_check_is_due_when_none_has_run() {
        assert!(auto_check_due(None, 1_000_000));
    }

    #[test]
    fn an_automatic_check_waits_a_day_between_runs() {
        let now = 10_000_000;
        assert!(!auto_check_due(Some(now), now));
        assert!(!auto_check_due(Some(now - AUTO_CHECK_INTERVAL + 1), now));
        assert!(auto_check_due(Some(now - AUTO_CHECK_INTERVAL), now));
        assert!(auto_check_due(Some(now - AUTO_CHECK_INTERVAL * 30), now));
    }

    #[test]
    fn a_stamp_in_the_future_is_due() {
        assert!(auto_check_due(Some(2_000_000), 1_000_000));
    }
}
