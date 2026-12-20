//! A separate Chromium profile for backends that cannot launch the installed browser.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use patois::t;

use crate::browsers::{cdp_call, devtools_endpoint, Browser};
use crate::tf;

fn profile() -> Result<PathBuf, String> {
    crate::backend::data_dir()
        .map(|dir| dir.join("browser"))
        .ok_or_else(|| t("cannot find BlindFB's browser data folder"))
}

pub(crate) fn endpoint() -> Option<(u16, String)> {
    let endpoint = devtools_endpoint(&profile().ok()?)?;
    if endpoint.0 == 0 || !endpoint.1.starts_with("/devtools/browser/") {
        return None;
    }
    cdp_call(&endpoint, "Browser.getVersion", &serde_json::json!({})).ok()?;
    Some(endpoint)
}

/// Chromium arguments for the non-visible (background) browser only. The background browser
/// must stay out of screen readers. `--disable-renderer-accessibility` alone does not do
/// that: it only freezes the accessibility mode the browser starts in, while Chromium still
/// activates accessibility from the platform side when a screen reader uses the Windows UI
/// Automation APIs, headless or not, and background page rescans are then announced.
/// `--disable-platform-accessibility-integration` is the switch that refuses that platform
/// activation. Scraping is CDP DOM/Runtime based and does not need the tree. The visible
/// sign-in window stays accessible for screen-reader users.
fn background_args(visible: bool) -> Vec<&'static str> {
    if visible {
        Vec::new()
    } else {
        vec![
            "--headless=new",
            "--disable-renderer-accessibility",
            "--disable-platform-accessibility-integration",
        ]
    }
}

/// Reuse the dedicated browser, or launch one and report that the daemon must reconnect.
pub(crate) fn ensure(browser: &Browser, visible: bool) -> Result<((u16, String), bool), String> {
    if let Some(endpoint) = endpoint() {
        return Ok((endpoint, false));
    }
    let profile = profile()?;
    std::fs::create_dir_all(&profile)
        .map_err(|e| tf!("cannot create the browser profile: {error}", error = e))?;
    let active_port = profile.join("DevToolsActivePort");
    match std::fs::remove_file(active_port) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(tf!("cannot clear the stopped browser endpoint: {error}", error = e)),
    }
    let exe = browser
        .exe
        .as_ref()
        .ok_or_else(|| t("the selected browser is not installed"))?;
    let mut command = Command::new(exe);
    command
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--remote-debugging-port=0",
            "--remote-debugging-address=127.0.0.1",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-mode",
        ]);
    for arg in background_args(visible) {
        command.arg(arg);
    }
    if !visible {
        // Linux: Chromium joins the accessibility bus when the session runs a screen reader,
        // and the screen reader then reads the hidden pages. Only an explicit 0 keeps it off.
        command.env("ACCESSIBILITY_ENABLED", "0");
    }
    command
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // No console; visible browser windows still work.
    }
    let mut child = command
        .spawn()
        .map_err(|e| tf!("cannot start {browser}: {error}", browser = browser.name(), error = e))?;
    let deadline = Instant::now() + Duration::from_secs(40);
    while Instant::now() < deadline {
        if let Some(endpoint) = endpoint() {
            // Reap the launcher after the browser exits without blocking the worker.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok((endpoint, true));
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Err(tf!(
                "{browser} exited before its browser connection was ready: {status}",
                browser = browser.name(),
                status = status
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(tf!(
        "{browser} did not start its dedicated BlindFB browser within 40 seconds",
        browser = browser.name()
    ))
}

pub(crate) fn close() -> Result<(), String> {
    let Some(endpoint) = endpoint() else {
        return Ok(());
    };
    // Browser.close may close the socket before returning its response.
    let _ = cdp_call(&endpoint, "Browser.close", &serde_json::json!({}));
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if self::endpoint().is_none() {
            // Chromium releases its profile lock shortly after closing its debugging socket.
            std::thread::sleep(Duration::from_millis(500));
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(t("BlindFB's dedicated browser did not close; close its window and retry sign-in"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_browser_disables_renderer_accessibility_but_visible_one_does_not() {
        assert_eq!(
            background_args(false),
            vec![
                "--headless=new",
                "--disable-renderer-accessibility",
                "--disable-platform-accessibility-integration",
            ]
        );
        assert!(background_args(true).is_empty());
    }
}
