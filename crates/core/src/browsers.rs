//! Sign-in browsers: import the user's existing Facebook session from the
//! browser they actually use, not just Chrome.
//!
//! How each family works:
//! - Chromium (Chrome, Chromium, Brave, Edge): every Chromium browser can
//!   expose the same remote-debugging endpoint `fb` already uses for Chrome
//!   (a `DevToolsActivePort` file in its user-data dir, gated by the user's
//!   "Allow remote debugging" consent). On macOS, BlindFB connects to the
//!   selected browser's endpoint directly. This is also how Brave, Edge and
//!   channel builds are imported elsewhere when cookie-file import is unavailable.
//!   If necessary, BlindFB enables the setting in `Local State` and starts
//!   that browser to expose its endpoint.
//! - Firefox: no debugging-endpoint import exists, so BlindFB reads the
//!   Facebook cookies out of the Firefox profile's `cookies.sqlite`
//!   (values are stored in clear text) and sets them in the backend's own
//!   browser over CDP (`Storage.setCookies`, the same call fb's importer
//!   makes), first through fb's page escape hatch, then directly against
//!   the backend browser's endpoint.
//!
//! Missing browsers are installable: [`install`] downloads the vendor's
//! official installer (Windows, macOS). That also covers the backend's own
//! hard requirement — fb cannot run at all without a Chrome/Chromium.
//!
//! Windows first imports Chromium cookies with rookie-cookies. Current
//! Edge and Brave encrypt those cookies app-bound (v20), which only the
//! browser itself can decrypt, so a failed file import falls back to the
//! debugging-consent flow described above. When Chrome/Chromium is absent,
//! BlindFB can run another installed Chromium browser in its own profile.
//! Firefox cookies are now sent directly over CDP, never on a command line.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use patois::t;

use crate::fb::Fb;
use crate::tf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    Chrome,
    Chromium,
    Brave,
    Edge,
    Firefox,
}

impl BrowserKind {
    pub fn name(self) -> &'static str {
        match self {
            BrowserKind::Chrome => "Google Chrome",
            BrowserKind::Chromium => "Chromium",
            BrowserKind::Brave => "Brave",
            BrowserKind::Edge => "Microsoft Edge",
            BrowserKind::Firefox => "Firefox",
        }
    }

    pub fn is_chromium(self) -> bool {
        !matches!(self, BrowserKind::Firefox)
    }

    /// The browser's own inspect page, for ticking "Allow remote debugging".
    fn inspect_url(self) -> &'static str {
        match self {
            BrowserKind::Brave => "brave://inspect/#remote-debugging",
            BrowserKind::Edge => "edge://inspect/#remote-debugging",
            _ => "chrome://inspect/#remote-debugging",
        }
    }
}

/// A browser found on this machine.
#[derive(Debug, Clone)]
pub struct Browser {
    pub kind: BrowserKind,
    /// Channel label for non-stable builds ("Brave Nightly",
    /// "Google Chrome Beta"); empty for the stable channel. Channel
    /// builds keep their own user-data dir, so each is its own entry.
    pub label: &'static str,
    /// User-data dir (Chromium kinds) or the profile root (Firefox).
    pub data_dir: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub is_default: bool,
}

impl Browser {
    pub fn name(&self) -> &'static str {
        if self.label.is_empty() {
            self.kind.name()
        } else {
            self.label
        }
    }

    /// Whether fb can run its own dedicated profile with this executable.
    fn is_native_engine(&self) -> bool {
        self.label.is_empty() && matches!(self.kind, BrowserKind::Chrome | BrowserKind::Chromium)
    }

    /// The macOS picker always imports the exact browser it was given.
    pub fn uses_fb_login(&self) -> bool {
        !cfg!(target_os = "macos") && self.is_native_engine()
    }
}

/// Browser data access denied by macOS, or the operation's usual error.
#[derive(Debug)]
pub enum BrowserDataError {
    AccessDenied {
        browser: &'static str,
        operation: &'static str,
        reason: String,
    },
    Other(String),
}

impl std::fmt::Display for BrowserDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AccessDenied { browser, .. } => f.write_str(&tf!(
                "macOS is blocking access to {browser}’s browser data. Open System Settings, go to Privacy & Security, then Full Disk Access, and enable BlindFB. Quit and reopen BlindFB, then try signing in again.",
                browser = browser
            )),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl From<BrowserDataError> for String {
    fn from(error: BrowserDataError) -> Self {
        if let BrowserDataError::AccessDenied {
            browser,
            operation,
            reason,
        } = &error
        {
            crate::debug::note_failure(&format!(
                "macOS browser data access denied for {browser} ({operation}): {reason}"
            ));
        }
        error.to_string()
    }
}

fn access_denied(
    browser: &'static str,
    operation: &'static str,
    error: impl std::fmt::Display,
) -> BrowserDataError {
    BrowserDataError::AccessDenied {
        browser,
        operation,
        reason: error.to_string(),
    }
}

fn is_macos_permission_denial(error: &io::Error) -> bool {
    cfg!(target_os = "macos") && error.kind() == io::ErrorKind::PermissionDenied
}

fn browser_io_error(
    browser: &'static str,
    operation: &'static str,
    error: io::Error,
    message: impl FnOnce(io::Error) -> String,
) -> BrowserDataError {
    if is_macos_permission_denial(&error) {
        access_denied(browser, operation, error)
    } else {
        BrowserDataError::Other(message(error))
    }
}

fn optional_browser_io<T>(
    browser: &'static str,
    operation: &'static str,
    result: io::Result<T>,
) -> Result<Option<T>, BrowserDataError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if is_macos_permission_denial(&error) => {
            Err(access_denied(browser, operation, error))
        }
        Err(_) => Ok(None),
    }
}

fn home() -> PathBuf {
    std::env::var("HOME").map_or_else(|_| PathBuf::from("."), PathBuf::from)
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var(var)
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Locate an executable on PATH (a tiny `which`, so core stays dep-light).
fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Candidate locations for one browser kind on this OS:
/// (user-data dir, Firefox profile root, executable paths in order).
struct Spec {
    kind: BrowserKind,
    label: &'static str,
    data_dir: Option<PathBuf>,
    exe_candidates: Vec<PathBuf>,
    exe_names: Vec<&'static str>,
}

fn specs() -> Vec<Spec> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        let la = env_path("LOCALAPPDATA").unwrap_or_default();
        let ad = env_path("APPDATA").unwrap_or_default();
        let pf = env_path("ProgramFiles").unwrap_or_default();
        let pf86 = env_path("ProgramFiles(x86)").unwrap_or_default();
        out.push(Spec {
            kind: BrowserKind::Chrome,
            label: "",
            data_dir: Some(la.join("Google/Chrome/User Data")),
            exe_candidates: vec![
                pf.join("Google/Chrome/Application/chrome.exe"),
                pf86.join("Google/Chrome/Application/chrome.exe"),
                la.join("Google/Chrome/Application/chrome.exe"),
            ],
            exe_names: vec!["chrome.exe"],
        });
        for (label, folder) in [
            ("Google Chrome Beta", "Chrome Beta"),
            ("Google Chrome Dev", "Chrome Dev"),
            ("Google Chrome Canary", "Chrome SxS"),
        ] {
            out.push(Spec {
                kind: BrowserKind::Chrome,
                label,
                data_dir: Some(la.join(format!("Google/{folder}/User Data"))),
                exe_candidates: vec![
                    pf.join(format!("Google/{folder}/Application/chrome.exe")),
                    pf86.join(format!("Google/{folder}/Application/chrome.exe")),
                    la.join(format!("Google/{folder}/Application/chrome.exe")),
                ],
                exe_names: vec!["chrome.exe"],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Brave,
            label: "",
            data_dir: Some(la.join("BraveSoftware/Brave-Browser/User Data")),
            exe_candidates: vec![
                la.join("BraveSoftware/Brave-Browser/Application/brave.exe"),
                pf.join("BraveSoftware/Brave-Browser/Application/brave.exe"),
                pf86.join("BraveSoftware/Brave-Browser/Application/brave.exe"),
            ],
            exe_names: vec!["brave.exe"],
        });
        for (label, folder) in [
            ("Brave Beta", "Brave-Browser-Beta"),
            ("Brave Nightly", "Brave-Browser-Nightly"),
        ] {
            out.push(Spec {
                kind: BrowserKind::Brave,
                label,
                data_dir: Some(la.join(format!("BraveSoftware/{folder}/User Data"))),
                exe_candidates: vec![
                    la.join(format!("BraveSoftware/{folder}/Application/brave.exe")),
                    pf.join(format!("BraveSoftware/{folder}/Application/brave.exe")),
                    pf86.join(format!("BraveSoftware/{folder}/Application/brave.exe")),
                ],
                exe_names: vec!["brave.exe"],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Edge,
            label: "",
            data_dir: Some(la.join("Microsoft/Edge/User Data")),
            exe_candidates: vec![
                pf86.join("Microsoft/Edge/Application/msedge.exe"),
                pf.join("Microsoft/Edge/Application/msedge.exe"),
            ],
            exe_names: vec!["msedge.exe"],
        });
        for (label, folder) in [
            ("Microsoft Edge Beta", "Edge Beta"),
            ("Microsoft Edge Dev", "Edge Dev"),
        ] {
            out.push(Spec {
                kind: BrowserKind::Edge,
                label,
                data_dir: Some(la.join(format!("Microsoft/{folder}/User Data"))),
                exe_candidates: vec![
                    pf86.join(format!("Microsoft/{folder}/Application/msedge.exe")),
                    pf.join(format!("Microsoft/{folder}/Application/msedge.exe")),
                ],
                exe_names: vec!["msedge.exe"],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Firefox,
            label: "",
            data_dir: Some(ad.join("Mozilla/Firefox")),
            exe_candidates: vec![
                pf.join("Mozilla Firefox/firefox.exe"),
                pf86.join("Mozilla Firefox/firefox.exe"),
            ],
            exe_names: vec!["firefox.exe"],
        });
    }
    #[cfg(target_os = "macos")]
    {
        let support = home().join("Library/Application Support");
        let app = |name: &str, bin: &str| -> Vec<PathBuf> {
            vec![
                PathBuf::from(format!("/Applications/{name}.app/Contents/MacOS/{bin}")),
                home().join(format!("Applications/{name}.app/Contents/MacOS/{bin}")),
            ]
        };
        out.push(Spec {
            kind: BrowserKind::Chrome,
            label: "",
            data_dir: Some(support.join("Google/Chrome")),
            exe_candidates: app("Google Chrome", "Google Chrome"),
            exe_names: vec![],
        });
        for (label, folder) in [
            ("Google Chrome Beta", "Google/Chrome Beta"),
            ("Google Chrome Canary", "Google/Chrome Canary"),
        ] {
            out.push(Spec {
                kind: BrowserKind::Chrome,
                label,
                data_dir: Some(support.join(folder)),
                exe_candidates: app(label, label),
                exe_names: vec![],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Brave,
            label: "",
            data_dir: Some(support.join("BraveSoftware/Brave-Browser")),
            exe_candidates: app("Brave Browser", "Brave Browser"),
            exe_names: vec![],
        });
        for (label, folder, app_name) in [
            (
                "Brave Beta",
                "BraveSoftware/Brave-Browser-Beta",
                "Brave Browser Beta",
            ),
            (
                "Brave Nightly",
                "BraveSoftware/Brave-Browser-Nightly",
                "Brave Browser Nightly",
            ),
        ] {
            out.push(Spec {
                kind: BrowserKind::Brave,
                label,
                data_dir: Some(support.join(folder)),
                exe_candidates: app(app_name, app_name),
                exe_names: vec![],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Edge,
            label: "",
            data_dir: Some(support.join("Microsoft Edge")),
            exe_candidates: app("Microsoft Edge", "Microsoft Edge"),
            exe_names: vec![],
        });
        for label in ["Microsoft Edge Beta", "Microsoft Edge Dev"] {
            out.push(Spec {
                kind: BrowserKind::Edge,
                label,
                data_dir: Some(support.join(label)),
                exe_candidates: app(label, label),
                exe_names: vec![],
            });
        }
        out.push(Spec {
            kind: BrowserKind::Chromium,
            label: "",
            data_dir: Some(support.join("Chromium")),
            exe_candidates: app("Chromium", "Chromium"),
            exe_names: vec![],
        });
        out.push(Spec {
            kind: BrowserKind::Firefox,
            label: "",
            data_dir: Some(support.join("Firefox")),
            exe_candidates: app("Firefox", "Firefox"),
            exe_names: vec![],
        });
    }
    #[cfg(target_os = "linux")]
    {
        let config = env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"));
        let push =
            |out: &mut Vec<Spec>, kind, label, dirs: Vec<PathBuf>, names: Vec<&'static str>| {
                out.push(Spec {
                    kind,
                    label,
                    data_dir: dirs.into_iter().next(),
                    exe_candidates: vec![],
                    exe_names: names,
                });
            };
        push(
            &mut out,
            BrowserKind::Chrome,
            "",
            vec![config.join("google-chrome")],
            vec!["google-chrome", "google-chrome-stable"],
        );
        push(
            &mut out,
            BrowserKind::Chrome,
            "Google Chrome Beta",
            vec![config.join("google-chrome-beta")],
            vec!["google-chrome-beta"],
        );
        push(
            &mut out,
            BrowserKind::Chrome,
            "Google Chrome Dev",
            vec![config.join("google-chrome-unstable")],
            vec!["google-chrome-unstable"],
        );
        push(
            &mut out,
            BrowserKind::Brave,
            "",
            vec![config.join("BraveSoftware/Brave-Browser")],
            vec!["brave", "brave-browser"],
        );
        push(
            &mut out,
            BrowserKind::Brave,
            "Brave Beta",
            vec![config.join("BraveSoftware/Brave-Browser-Beta")],
            vec!["brave-browser-beta"],
        );
        push(
            &mut out,
            BrowserKind::Brave,
            "Brave Nightly",
            vec![config.join("BraveSoftware/Brave-Browser-Nightly")],
            vec!["brave-browser-nightly"],
        );
        push(
            &mut out,
            BrowserKind::Edge,
            "",
            vec![config.join("microsoft-edge")],
            vec!["microsoft-edge", "microsoft-edge-stable"],
        );
        push(
            &mut out,
            BrowserKind::Edge,
            "Microsoft Edge Beta",
            vec![config.join("microsoft-edge-beta")],
            vec!["microsoft-edge-beta"],
        );
        push(
            &mut out,
            BrowserKind::Edge,
            "Microsoft Edge Dev",
            vec![config.join("microsoft-edge-dev")],
            vec!["microsoft-edge-dev"],
        );
        push(
            &mut out,
            BrowserKind::Chromium,
            "",
            vec![config.join("chromium")],
            vec!["chromium", "chromium-browser"],
        );
        out.push(Spec {
            kind: BrowserKind::Firefox,
            label: "",
            data_dir: Some(home().join(".mozilla/firefox")),
            exe_candidates: vec![],
            exe_names: vec!["firefox", "firefox-esr"],
        });
    }
    out
}

/// Every browser installed on this machine, default browser flagged.
pub fn detect_browsers() -> Vec<Browser> {
    installed_browsers(specs(), default_browser_kind())
}

fn installed_browsers(specs: Vec<Spec>, default: Option<BrowserKind>) -> Vec<Browser> {
    // The default is known only to family level, so the flag goes to the
    // first entry of that family (stable sorts before its channels).
    let mut default_claimed = false;
    let mut found = Vec::new();
    for spec in specs {
        let exe = spec
            .exe_candidates
            .iter()
            .find(|p| p.is_file())
            .cloned()
            .or_else(|| spec.exe_names.iter().find_map(|name| on_path(name)));
        // On macOS, even metadata may be denied. Probe profile data only
        // after the user has selected an installed browser.
        #[cfg(target_os = "macos")]
        let data_dir = spec.data_dir;
        #[cfg(not(target_os = "macos"))]
        let data_dir = spec.data_dir.filter(|dir| {
            if spec.kind == BrowserKind::Firefox {
                dir.is_dir()
            } else {
                dir.join("Local State").is_file()
            }
        });
        if exe.is_some() {
            let is_default = !default_claimed && default == Some(spec.kind);
            default_claimed |= is_default;
            found.push(Browser {
                is_default,
                kind: spec.kind,
                label: spec.label,
                data_dir,
                exe,
            });
        }
    }
    found
}

pub(crate) fn fallback_engine(browsers: &[Browser]) -> Option<Browser> {
    if browsers
        .iter()
        .any(|b| b.is_native_engine() && b.exe.is_some())
    {
        return None;
    }
    browsers
        .iter()
        .filter(|b| b.kind.is_chromium() && b.exe.is_some())
        .min_by_key(|b| !b.is_default)
        .cloned()
}

/// Map a Windows https-handler ProgId to a browser kind.
#[cfg(any(windows, test))]
fn kind_from_progid(progid: &str) -> Option<BrowserKind> {
    let p = progid.trim();
    if p.starts_with("Brave") {
        Some(BrowserKind::Brave)
    } else if p.starts_with("MSEdge") {
        Some(BrowserKind::Edge)
    } else if p.starts_with("Firefox") {
        Some(BrowserKind::Firefox)
    } else if p.starts_with("Chromium") {
        Some(BrowserKind::Chromium)
    } else if p.starts_with("Chrome") {
        Some(BrowserKind::Chrome)
    } else {
        None
    }
}

/// Map a desktop-file id or bundle id fragment to a browser kind. Checks run
/// most specific first ("microsoft-edge" before "chrome", etc.).
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn kind_from_hint(hint: &str) -> Option<BrowserKind> {
    let h = hint.to_lowercase();
    if h.contains("brave") {
        Some(BrowserKind::Brave)
    } else if h.contains("edge") {
        Some(BrowserKind::Edge)
    } else if h.contains("firefox") {
        Some(BrowserKind::Firefox)
    } else if h.contains("chromium") {
        Some(BrowserKind::Chromium)
    } else if h.contains("chrome") {
        Some(BrowserKind::Chrome)
    } else {
        None
    }
}

/// The operating system's default browser, when we can tell.
pub fn default_browser_kind() -> Option<BrowserKind> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        let output = Command::new("reg")
            // A console steals focus and makes NVDA repeat the focused row.
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
                "/v",
                "ProgId",
            ])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let progid = text.lines().find_map(|line| {
            let mut parts = line.split("REG_SZ");
            parts.next()?;
            parts.next().map(str::trim)
        })?;
        return kind_from_progid(progid);
    }
    #[cfg(target_os = "macos")]
    {
        let plist = home().join(
            "Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist",
        );
        let output = Command::new("plutil")
            .args(["-convert", "xml1", "-o", "-", plist.to_str()?])
            .output()
            .ok()?;
        let xml = String::from_utf8_lossy(&output.stdout);
        // Find the handler dict for the https scheme and read the bundle id
        // following its LSHandlerRoleAll key.
        for dict in xml.split("<dict>") {
            if dict.contains("LSHandlerURLScheme") && dict.contains("<string>https</string>") {
                if let Some(pos) = dict.find("LSHandlerRoleAll") {
                    let rest = &dict[pos..];
                    if let Some(start) = rest.find("<string>") {
                        let after = &rest[start + "<string>".len()..];
                        if let Some(end) = after.find("</string>") {
                            return kind_from_hint(&after[..end]);
                        }
                    }
                }
            }
        }
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        let output = Command::new("xdg-settings")
            .args(["get", "default-web-browser"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        return kind_from_hint(text.trim());
    }
    #[allow(unreachable_code)]
    None
}

/// Parse a `DevToolsActivePort` file: port on line 1, ws path on line 2.
/// This is the file every Chromium browser writes while its remote
/// debugging endpoint is live.
pub fn parse_active_port(text: &str) -> Option<(u16, String)> {
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next().unwrap_or("").trim().to_owned();
    Some((port, path))
}

pub fn devtools_endpoint(data_dir: &Path) -> Option<(u16, String)> {
    let text = std::fs::read_to_string(data_dir.join("DevToolsActivePort")).ok()?;
    parse_active_port(&text)
}

/// Whether a browser is running on this user-data dir. On Windows Chromium
/// holds `lockfile` open exclusively; elsewhere `SingletonLock` links to
/// "host-pid" and outlives a crash, so the pid must still be alive.
fn profile_in_use(_browser: &Browser, dir: &Path) -> Result<bool, BrowserDataError> {
    #[cfg(windows)]
    {
        let lock = dir.join("lockfile");
        Ok(lock.exists() && std::fs::OpenOptions::new().write(true).open(&lock).is_err())
    }
    #[cfg(unix)]
    {
        let Some(target) = optional_browser_io(
            _browser.name(),
            "read SingletonLock",
            std::fs::read_link(dir.join("SingletonLock")),
        )?
        else {
            return Ok(false);
        };
        let target = target.to_string_lossy();
        let pid = target.rsplit('-').next().unwrap_or_default();
        Ok(pid.parse::<u32>().is_err()
            || Command::new("kill")
                .args(["-0", pid])
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success()))
    }
}

fn browser_devtools_endpoint(
    browser: &Browser,
    dir: &Path,
) -> Result<Option<(u16, String)>, BrowserDataError> {
    Ok(optional_browser_io(
        browser.name(),
        "read DevToolsActivePort",
        std::fs::read_to_string(dir.join("DevToolsActivePort")),
    )?
    .as_deref()
    .and_then(parse_active_port))
}

/// Chromium leaves the endpoint file behind when it stops. Reuse only a
/// socket that still answers.
fn live_endpoint(browser: &Browser, dir: &Path) -> Result<Option<(u16, String)>, BrowserDataError> {
    Ok(
        browser_devtools_endpoint(browser, dir)?.filter(|(port, _)| {
            let addr = (std::net::Ipv4Addr::LOCALHOST, *port).into();
            std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
        }),
    )
}

/// A Chromium browser that is open without a debugging endpoint cannot hand
/// over its session: it ignores chrome:// addresses on its command line
/// (Chrome 158 opens a New Tab instead of the inspect page, so the user never
/// sees the "Allow remote debugging" checkbox), and it rewrites `Local State`
/// from memory, dropping the remote-debugging switch. It has to be closed
/// first; the import then starts it again with the switch on.
pub fn must_close_first(browser: &Browser) -> Result<bool, BrowserDataError> {
    let Some(dir) = browser
        .data_dir
        .as_deref()
        .filter(|_| browser.kind.is_chromium())
    else {
        return Ok(false);
    };
    Ok(profile_in_use(browser, dir)? && live_endpoint(browser, dir)?.is_none())
}

/// Wait up to three minutes for the user to close a browser that
/// [`must_close_first`].
pub fn wait_until_closed(browser: &Browser) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(180);
    while must_close_first(browser)? {
        if Instant::now() > deadline {
            return Err(tf!(
                "{browser} is still open. Close every {browser} window, including one left running in the notification area, then sign in again.",
                browser = browser.name()
            ));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

/// Set `devtools.remote_debugging.user-enabled` in the selected browser's
/// `Local State`, backing the file up first. Takes effect at next start.
fn enable_remote_debugging(
    browser: &Browser,
    data_dir: &Path,
    read: impl FnOnce(&Path) -> io::Result<String>,
) -> Result<(), BrowserDataError> {
    let path = data_dir.join("Local State");
    let browser = browser.name();
    let text = read(&path).map_err(|error| {
        browser_io_error(browser, "read Local State", error, |error| {
            tf!(
                "cannot read {path}: {error}",
                path = path.display(),
                error = error
            )
        })
    })?;
    let mut root: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| BrowserDataError::Other(error.to_string()))?;
    root["devtools"]["remote_debugging"]["user-enabled"] = serde_json::Value::Bool(true);
    std::fs::write(data_dir.join("Local State.blindfb-backup"), &text).map_err(|error| {
        browser_io_error(browser, "back up Local State", error, |error| {
            tf!("cannot back up Local State: {error}", error = error)
        })
    })?;
    let tmp = data_dir.join("Local State.blindfb-tmp");
    let updated =
        serde_json::to_string(&root).map_err(|error| BrowserDataError::Other(error.to_string()))?;
    let write = std::fs::write(&tmp, updated).and_then(|()| std::fs::rename(&tmp, &path));
    write.map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        browser_io_error(browser, "update Local State", error, |error| {
            tf!("cannot update Local State: {error}", error = error)
        })
    })
}

fn launch_url(browser: &Browser, url: &str) -> Result<(), String> {
    let exe = browser
        .exe
        .clone()
        .ok_or_else(|| tf!("{browser} is not installed", browser = browser.name()))?;
    Command::new(&exe)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| tf!("cannot start {browser}: {error}", browser = browser.name(), error = e))
}

/// Wait for a freshly launched browser's endpoint. The DevToolsActivePort
/// file can appear before the socket accepts connections, and can name an
/// instance that has already exited, so only an endpoint whose socket
/// answers counts — the same liveness check [`live_endpoint`] applies.
fn wait_endpoint(
    browser: &Browser,
    data_dir: &Path,
    secs: u64,
) -> Result<Option<(u16, String)>, BrowserDataError> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if let Some(endpoint) = live_endpoint(browser, data_dir)? {
            return Ok(Some(endpoint));
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    Ok(None)
}

pub fn signed_in(status: &str) -> bool {
    status.contains("logged in") && !status.contains("not logged in")
}

fn status(fb: &Fb) -> Result<String, String> {
    fb.run(&["status"])
}

/// Import the Facebook session from the selected Chromium browser.
pub fn import_chromium(fb: &Fb, browser: &Browser) -> Result<String, String> {
    #[cfg(windows)]
    {
        // Windows first tries a cookie-file import, but current Edge and
        // Brave encrypt their cookies app-bound (v20), which only the
        // browser itself can decrypt. Fall back only while reading cookies,
        // before asking Facebook to accept a session in BlindFB's profile.
        match read_chromium_cookies(browser) {
            Ok(cookies) => import_cookies(fb, &cookies),
            Err(cookie_error) => import_chromium_debugging(fb, browser)
                .map_err(|error| combined_import_error(browser.name(), &cookie_error, &error)),
        }
    }
    #[cfg(not(windows))]
    import_chromium_debugging(fb, browser)
}

/// User-facing summary of a cookie-extraction failure. An App-Bound
/// validation failure (HRESULT 0x8004A007, Chromium's kValidationDidNotPass)
/// gets a plain explanation instead of the raw COM diagnostics: the browser
/// sealed its sign-in cookies for a different installation of itself — the
/// profile was carried over from another install or machine — so no
/// importer can read them; the browser itself discards such cookies too.
/// Signing in again writes fresh cookies for the current installation.
/// Only the Windows cookie-file import builds this message; the unit test
/// uses it on every platform.
#[cfg(any(windows, test))]
fn cookie_error_summary(code: &str, message: &str) -> String {
    if code == "source_inspection_failed" {
        t("the cookie database could not be read; close this browser normally and retry")
    } else if message.contains("0x8004a007") || message.contains("0x8004A007") {
        t("the saved Facebook sign-in was encrypted for a different installation of this browser, so it cannot be imported")
    } else {
        tf!(
            "cookie extraction failed ({code}): {error}",
            code = code,
            error = message
        )
    }
}

/// Why both Chromium imports failed, keeping each cause so the user (and a
/// bug report) can tell a locked or app-bound cookie store apart from a
/// browser that never offered its debugging endpoint. Only the Windows
/// cookie-file fallback builds this message; the unit test uses it on
/// every platform.
#[cfg(any(windows, test))]
fn combined_import_error(browser: &str, cookie_error: &str, debugging_error: &str) -> String {
    tf!(
        "Could not import {browser} from its cookie file: {cookie_error} \
         Importing through the browser also failed: {debugging_error}",
        browser = browser,
        cookie_error = cookie_error,
        debugging_error = debugging_error
    )
}

fn import_chromium_debugging(fb: &Fb, browser: &Browser) -> Result<String, String> {
    let kind = browser.kind;
    let has_profile = |dir: &Path| {
        optional_browser_io(
            browser.name(),
            "inspect Local State",
            std::fs::metadata(dir.join("Local State")),
        )
        .map(|metadata| metadata.is_some_and(|metadata| metadata.is_file()))
    };
    let data_dir = match browser.data_dir.as_deref() {
        Some(dir) if !cfg!(target_os = "macos") || has_profile(dir)? => dir,
        _ => {
            return Err(tf!(
            "{browser} has not run yet — open it once, sign in to Facebook there, then try again",
            browser = browser.name()
        ))
        }
    };
    // Wait until the browser closes or starts offering a live endpoint.
    // Editing Local State while it runs would be lost on exit.
    wait_until_closed(browser)?;
    let (endpoint, launched) = if let Some(endpoint) = live_endpoint(browser, data_dir)? {
        (Some(endpoint), false)
    } else {
        enable_remote_debugging(browser, data_dir, |path| std::fs::read_to_string(path))?;
        let _ = optional_browser_io(
            browser.name(),
            "remove stale DevToolsActivePort",
            std::fs::remove_file(data_dir.join("DevToolsActivePort")),
        )?;
        launch_url(browser, "about:blank")?;
        (wait_endpoint(browser, data_dir, 40)?, true)
    };
    let endpoint = endpoint.ok_or_else(|| {
        tf!(
            // TRANSLATORS: {page} is the browser's inspect page address; "Allow remote debugging
            // for this browser instance" is the browser's own checkbox, in its own language.
            "{browser} did not offer a debugging endpoint — in {page}, tick \"Allow remote debugging for this browser instance\", then try again",
            browser = browser.name(),
            page = kind.inspect_url()
        )
    })?;
    if cfg!(target_os = "macos") && browser.is_native_engine() {
        // Keep the backend's multi-profile session handling for stable Chrome
        // and Chromium. An explicit endpoint bypasses its browser discovery.
        let (port, path) = &endpoint;
        let source = format!("ws://127.0.0.1:{port}{path}");
        let mut args = vec!["login", "--from", &source];
        if launched {
            args.push("--close-source");
        }
        return import_native(fb, &args);
    }
    let cookies = match read_cookies_from_endpoint(&endpoint) {
        Ok(cookies) => cookies,
        Err(error) => {
            // The endpoint was live when checked, but the browser may still
            // have been starting (socket accepting, handler not ready) or may
            // have exited in between — a close-then-relaunch races exactly
            // that transition. Re-resolve once and retry; a second failure
            // reports the original error.
            std::thread::sleep(Duration::from_secs(1));
            let recovered = match live_endpoint(browser, data_dir)? {
                Some(endpoint) => Some(endpoint),
                None => wait_endpoint(browser, data_dir, 10)?,
            };
            match recovered {
                Some(retry_endpoint) => {
                    read_cookies_from_endpoint(&retry_endpoint).map_err(|_| error)?
                }
                None => return Err(error),
            }
        }
    };
    import_cookies(fb, &cookies)
}

/// The live Facebook cookies in a `Storage.getCookies` result, in the
/// shape the cookie import consumes. A CDP session cookie (expires -1)
/// becomes expiry 0, which the import treats as non-expiring.
fn facebook_cookies(result: &serde_json::Value) -> Vec<FfCookie> {
    result["cookies"]
        .as_array()
        .map(|cookies| {
            cookies
                .iter()
                .map(|c| FfCookie {
                    name: c["name"].as_str().unwrap_or_default().to_owned(),
                    value: c["value"].as_str().unwrap_or_default().to_owned(),
                    host: c["domain"].as_str().unwrap_or_default().to_owned(),
                    path: c["path"].as_str().unwrap_or("/").to_owned(),
                    expiry: c["expires"]
                        .as_f64()
                        .filter(|expires| *expires > 0.0)
                        .map_or(0, |expires| expires as i64),
                    secure: c["secure"].as_bool().unwrap_or(false),
                    http_only: c["httpOnly"].as_bool().unwrap_or(false),
                })
                .filter(valid_facebook_cookie)
                .collect()
        })
        .unwrap_or_default()
}

/// Read cookies through the source browser, which decrypts them itself.
fn read_cookies_from_endpoint(endpoint: &(u16, String)) -> Result<Vec<FfCookie>, String> {
    let result = cdp_call(endpoint, "Storage.getCookies", &serde_json::json!({}))?;
    Ok(facebook_cookies(&result))
}

#[cfg(windows)]
fn read_chromium_cookies(browser: &Browser) -> Result<Vec<FfCookie>, String> {
    let root = browser
        .data_dir
        .as_ref()
        .ok_or_else(|| t("this browser has no profile yet; sign in to Facebook there first"))?;
    let mut profiles = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join("Local State")) {
        if let Ok(state) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(last) = state["profile"]["last_used"].as_str() {
                if Path::new(last).components().count() == 1
                    && !last.contains(['/', '\\'])
                    && last != ".."
                {
                    profiles.push(root.join(last));
                }
            }
        }
    }
    profiles.push(root.join("Default"));
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut others: Vec<_> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with("Profile "))
            .map(|e| e.path())
            .collect();
        others.sort();
        profiles.extend(others);
    }
    let mut tried = Vec::new();
    let mut last_error = t("no signed-in Facebook profile found");
    for profile in profiles {
        if tried.contains(&profile) {
            continue;
        }
        tried.push(profile.clone());
        let database = [profile.join("Network/Cookies"), profile.join("Cookies")]
            .into_iter()
            .find(|p| p.is_file());
        let Some(database) = database else { continue };
        let request = rookie_cookies::direct_path::PathExtractRequest::windows_local_state(
            database,
            root.join("Local State"),
        )
        .domains(Some(vec![
            "facebook.com".to_owned(),
            "messenger.com".to_owned(),
        ]))
        .timeout(Duration::from_secs(30));
        match rookie_cookies::direct_path::extract_from_path(request) {
            Ok(cookies) => {
                let cookies: Vec<_> = cookies
                    .into_iter()
                    .map(|c| FfCookie {
                        name: c.name,
                        value: c.value,
                        host: c.domain,
                        path: c.path,
                        expiry: c.expires.map_or(0, |e| e.min(i64::MAX as u64) as i64),
                        secure: c.secure,
                        http_only: c.http_only,
                    })
                    .filter(valid_facebook_cookie)
                    .collect();
                if has_facebook_session(&cookies) {
                    return Ok(cookies);
                }
            }
            Err(error) => {
                last_error = cookie_error_summary(error.code(), &error.to_string());
            }
        }
    }
    Err(tf!(
        "Could not import {browser}: {error}. Sign in to Facebook there, or choose a new browser window.",
        browser = browser.name(),
        error = last_error
    ))
}

fn valid_facebook_cookie(cookie: &FfCookie) -> bool {
    let host = cookie.host.trim_start_matches('.');
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    // Same host set as the backend importer (session.rs `is_fb_cookie`):
    // facebook.com and messenger.com, plus real subdomains of either —
    // never a look-alike host that merely ends with one of those names.
    (host == "facebook.com"
        || host.ends_with(".facebook.com")
        || host == "messenger.com"
        || host.ends_with(".messenger.com"))
        && (cookie.expiry == 0 || cookie.expiry > now)
}

fn has_facebook_session(cookies: &[FfCookie]) -> bool {
    ["c_user", "xs"].iter().all(|name| {
        cookies
            .iter()
            .any(|c| c.name == *name && !c.value.is_empty() && valid_facebook_cookie(c))
    })
}

fn import_cookies(fb: &Fb, cookies: &[FfCookie]) -> Result<String, String> {
    if !has_facebook_session(cookies) || cookies.iter().any(|c| !valid_facebook_cookie(c)) {
        return Err(t("The selected profile has no valid Facebook session. Sign in to Facebook in that browser first."));
    }
    status(fb)?;
    let endpoint = fb.browser_endpoint()?;
    // Restart the daemon after import so account-specific caches cannot survive a switch.
    fb.run(&["stop"])?;
    let params: serde_json::Value =
        serde_json::from_str(&cookies_param_json(cookies)).map_err(|e| e.to_string())?;
    with_cookie_rollback(
        &endpoint,
        || {
            cdp_call(&endpoint, "Storage.clearCookies", &serde_json::json!({}))?;
            cdp_call(&endpoint, "Storage.setCookies", &params)?;
            verify_import(fb)
        },
        || fb.run(&["stop"]),
    )
}

/// Import with the backend's native Chromium profile selection and consent flow.
pub fn import_native(fb: &Fb, args: &[&str]) -> Result<String, String> {
    status(fb)?;
    let endpoint = fb.browser_endpoint()?;
    with_cookie_rollback(
        &endpoint,
        || {
            fb.run(args)?;
            verify_import(fb)
        },
        || fb.run(&["stop"]),
    )
}

fn with_cookie_rollback(
    endpoint: &(u16, String),
    import: impl FnOnce() -> Result<String, String>,
    stop: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    let previous = cookie_snapshot(endpoint)?;
    let error = match import() {
        Ok(status) => return Ok(status),
        Err(error) => error,
    };
    // Verification can leave account-specific caches for the rejected session.
    let stopped = stop();
    let restored = restore_cookies(endpoint, &previous);
    if let Err(restore_error) = restored.and(stopped) {
        return Err(tf!(
            "{error}\nCould not restore the previous browser session: {restore_error}",
            error = error,
            restore_error = restore_error
        ));
    }
    Err(error)
}

fn cookie_snapshot(endpoint: &(u16, String)) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::{Value, json};

    let result = cdp_call(endpoint, "Storage.getCookies", &json!({}))?;
    let snapshot_error = || t("The backend browser could not back up its stored cookies.");
    let cookies = result["cookies"].as_array().ok_or_else(snapshot_error)?;
    cookies
        .iter()
        .map(|cookie| {
            if cookie["partitionKeyOpaque"] == true
                || ["name", "value", "domain", "path"].iter().any(|key| !cookie[*key].is_string())
            {
                return Err(snapshot_error());
            }
            // CookieParam preserves cookie attributes and omits fields reported only by getCookies.
            let mut params = serde_json::Map::new();
            for key in [
                "name",
                "value",
                "domain",
                "path",
                "secure",
                "httpOnly",
                "sameSite",
                "priority",
                "sourceScheme",
                "sourcePort",
                "partitionKey",
                "sameParty",
            ] {
                if let Some(value) = cookie.get(key) {
                    params.insert(key.to_owned(), value.clone());
                }
            }
            if cookie["expires"].as_f64().is_some_and(|expires| expires >= 0.0) {
                params.insert("expires".to_owned(), cookie["expires"].clone());
            }
            Ok(Value::Object(params))
        })
        .collect()
}

/// The identity of a cookie for restore verification: (name, domain, path,
/// value) only. Chromium normalises the other attributes when cookies are
/// set (e.g. it rounds `expires`), so comparing the full cookie JSON can
/// report a restore that actually worked as failed.
fn cookie_identity(cookie: &serde_json::Value) -> (String, String, String, String) {
    let field = |key: &str| cookie[key].as_str().unwrap_or_default().to_owned();
    (
        field("name"),
        field("domain"),
        field("path"),
        field("value"),
    )
}

/// Whether two cookie sets hold the same cookies, by [`cookie_identity`]
/// (order-insensitive, duplicates counted).
fn cookie_sets_match<'a>(
    previous: impl Iterator<Item = &'a serde_json::Value>,
    current: &[serde_json::Value],
) -> bool {
    let mut previous: Vec<_> = previous.map(cookie_identity).collect();
    let mut current: Vec<_> = current.iter().map(cookie_identity).collect();
    previous.sort();
    current.sort();
    previous == current
}

fn restore_cookies(endpoint: &(u16, String), previous: &[serde_json::Value]) -> Result<(), String> {
    use serde_json::json;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64());
    let previous: Vec<_> = previous
        .iter()
        .filter(|cookie| cookie["expires"].as_f64().is_none_or(|expiry| expiry > now))
        .collect();
    let matches_previous =
        |current: &[serde_json::Value]| cookie_sets_match(previous.iter().copied(), current);
    // A native login can fail before it changes any cookies.
    if cookie_snapshot(endpoint).is_ok_and(|current| matches_previous(&current)) {
        return Ok(());
    }
    cdp_call(endpoint, "Storage.clearCookies", &json!({}))?;
    if !previous.is_empty() {
        cdp_call(endpoint, "Storage.setCookies", &json!({"cookies": previous}))?;
    }
    if matches_previous(&cookie_snapshot(endpoint)?) {
        Ok(())
    } else {
        Err(t("The backend browser did not restore its stored cookies."))
    }
}

/// Check the imported session. The backend's status only checks for a login
/// cookie, so use its profile request to catch Facebook sending us back to
/// sign-in or a checkpoint.
pub fn verify_import(fb: &Fb) -> Result<String, String> {
    let current = status(fb)?;
    if signed_in(&current) {
        // Only an explicit authentication error counts. A profile layout
        // that won't scrape must not fail sign-in (issue #28).
        match fb.run(&["profile", "me"]) {
            Err(error) if import_session_rejected(&error) => (),
            _ => return Ok(current),
        }
    }
    Err(t("Facebook did not accept the imported session. Choose a new browser window to sign in directly."))
}

fn import_session_rejected(error: &str) -> bool {
    error.contains("not logged in to Facebook:") || error.contains("the Facebook session expired:")
}

// ---------------------------------------------------------------- Firefox

/// One cookie row from Firefox's `moz_cookies`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfCookie {
    pub name: String,
    pub value: String,
    pub host: String,
    pub path: String,
    pub expiry: i64,
    pub secure: bool,
    pub http_only: bool,
}

/// Registered profiles, with Firefox's install defaults first.
fn firefox_profiles(root: &Path) -> Result<Vec<PathBuf>, BrowserDataError> {
    const FIREFOX: &str = "Firefox";
    let resolve = |raw: &str| -> Option<PathBuf> {
        let rel = raw.trim().replace('\\', "/");
        if rel.is_empty() {
            return None;
        }
        let candidate = if Path::new(&rel).is_absolute() {
            PathBuf::from(&rel)
        } else {
            root.join(&rel)
        };
        // Keep a potentially protected path in search order. The cookie
        // read reports access denied if the search needs that profile.
        let path = match candidate.canonicalize() {
            Ok(path) => path,
            Err(error) if is_macos_permission_denial(&error) => return Some(candidate),
            Err(_) => return None,
        };
        match path.metadata() {
            Ok(metadata) if metadata.is_dir() => Some(path),
            Err(error) if is_macos_permission_denial(&error) => Some(path),
            _ => None,
        }
    };
    let mut profiles = Vec::new();
    if let Some(text) = optional_browser_io(
        FIREFOX,
        "read installs.ini",
        std::fs::read_to_string(root.join("installs.ini")),
    )? {
        profiles.extend(
            text.lines()
                .filter_map(|line| resolve(line.trim().strip_prefix("Default=")?)),
        );
    }
    if let Some(text) = optional_browser_io(
        FIREFOX,
        "read profiles.ini",
        std::fs::read_to_string(root.join("profiles.ini")),
    )? {
        let mut others = Vec::new();
        for section in text.split("\n[") {
            let value = |key| {
                section
                    .lines()
                    .find_map(|line| line.trim().strip_prefix(key))
            };
            if let Some(path) = value("Path=").and_then(resolve) {
                if value("Default=") == Some("1") {
                    profiles.push(path);
                } else {
                    others.push(path);
                }
            } else if section.trim_start_matches('[').starts_with("Install") {
                profiles.extend(value("Default=").and_then(resolve));
            }
        }
        profiles.extend(others);
    }
    if profiles.is_empty() {
        // Preserve the fallback for installations without registered profiles.
        for entry in optional_browser_io(FIREFOX, "list Firefox profiles", std::fs::read_dir(root))?
            .into_iter()
            .flatten()
        {
            let Some(entry) = optional_browser_io(FIREFOX, "read profile directory entry", entry)?
            else {
                continue;
            };
            let path = entry.path();
            match path.join("cookies.sqlite").metadata() {
                Ok(metadata) if metadata.is_file() => profiles.push(path),
                Err(error) if is_macos_permission_denial(&error) => profiles.push(path),
                _ => {}
            }
        }
        profiles.sort();
    }
    let mut seen = std::collections::HashSet::new();
    profiles.retain(|path| seen.insert(path.clone()));
    Ok(profiles)
}

/// Read a consistent Facebook cookie snapshot through SQLite, including Firefox's WAL.
pub fn extract_firefox_cookies(profile: &Path) -> Result<Vec<FfCookie>, String> {
    Ok(read_firefox_profile(profile)?)
}

fn read_firefox_profile(profile: &Path) -> Result<Vec<FfCookie>, BrowserDataError> {
    let source = profile.join("cookies.sqlite");
    if !optional_browser_io("Firefox", "inspect cookies.sqlite", source.metadata())?
        .is_some_and(|metadata| metadata.is_file())
    {
        return Err(BrowserDataError::Other(t(
            "this Firefox profile has no cookie database — sign in to Facebook in Firefox first",
        )));
    }
    read_cookie_db(&source)
}

fn firefox_db_error(
    db: &Path,
    operation: &'static str,
    error: rusqlite::Error,
    message: impl FnOnce(rusqlite::Error) -> String,
) -> BrowserDataError {
    if cfg!(target_os = "macos") {
        use rusqlite::ErrorCode;
        match error.sqlite_error_code() {
            Some(ErrorCode::PermissionDenied) => return access_denied("Firefox", operation, error),
            Some(ErrorCode::CannotOpen | ErrorCode::SystemIoFailure | ErrorCode::ReadOnly) => {
                // SQLite may return a generic error without the underlying errno.
                // Check for a definite OS denial on the database or its WAL files.
                for path in [
                    db.to_path_buf(),
                    db.with_file_name("cookies.sqlite-wal"),
                    db.with_file_name("cookies.sqlite-shm"),
                ] {
                    if let Err(error) = std::fs::File::open(path) {
                        if is_macos_permission_denial(&error) {
                            return access_denied("Firefox", operation, error);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    BrowserDataError::Other(message(error))
}

fn read_cookie_db(db: &Path) -> Result<Vec<FfCookie>, BrowserDataError> {
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| {
                firefox_db_error(db, "open cookies.sqlite", error, |error| {
                    tf!(
                        "cannot open the Firefox cookie database: {error}",
                        error = error
                    )
                })
            })?;
    let mut stmt = conn
        .prepare(
            "SELECT name, value, host, path, expiry, isSecure, isHttpOnly, originAttributes \
             FROM moz_cookies WHERE host LIKE '%facebook.com' OR host LIKE '%messenger.com'",
        )
        .map_err(|error| {
            firefox_db_error(db, "query cookies.sqlite", error, |error| {
                tf!(
                    "cannot query the Firefox cookie database: {error}",
                    error = error
                )
            })
        })?;
    let read_error = |error| {
        firefox_db_error(db, "read cookies.sqlite", error, |error| {
            tf!("cannot read the Firefox cookies: {error}", error = error)
        })
    };
    let rows = stmt
        .query_map([], |row| {
            Ok((
                FfCookie {
                    name: row.get(0)?,
                    value: row.get(1)?,
                    host: row.get(2)?,
                    path: row.get(3)?,
                    expiry: row.get(4)?,
                    secure: row.get::<_, i64>(5)? != 0,
                    http_only: row.get::<_, i64>(6)? != 0,
                },
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(read_error)?;
    let mut groups: Vec<(String, Vec<FfCookie>)> = Vec::new();
    for row in rows {
        let (cookie, attributes) = row.map_err(read_error)?;
        if !valid_facebook_cookie(&cookie) {
            continue;
        }
        match groups.iter_mut().find(|(key, _)| *key == attributes) {
            Some((_, list)) => list.push(cookie),
            None => groups.push((attributes, vec![cookie])),
        }
    }
    // Firefox containers keep separate cookie sets per originAttributes;
    // the signed-in session is the set holding both c_user and xs.
    let has = |list: &[FfCookie], name: &str| list.iter().any(|c| c.name == name);
    let pick = groups
        .iter()
        .find(|(attributes, list)| attributes.is_empty() && has(list, "c_user") && has(list, "xs"))
        .or_else(|| {
            groups
                .iter()
                .find(|(_, list)| has(list, "c_user") && has(list, "xs"))
        })
        .or_else(|| groups.iter().find(|(_, list)| has(list, "c_user")));
    match pick {
        Some((_, list)) => Ok(list.clone()),
        None => Err(BrowserDataError::Other(t(
            "Firefox is not signed in to Facebook — sign in there first, then try again",
        ))),
    }
}

/// The `Storage.setCookies` params JSON for a set of Firefox cookies —
/// the same shape fb's own importer sends.
pub fn cookies_param_json(cookies: &[FfCookie]) -> String {
    let list: Vec<serde_json::Value> = cookies
        .iter()
        .map(|c| {
            let mut object = serde_json::json!({
                "name": c.name,
                "value": c.value,
                "domain": c.host,
                "path": c.path,
                "secure": c.secure,
                "httpOnly": c.http_only,
            });
            if c.expiry > 0 {
                object["expires"] = serde_json::json!(c.expiry as f64);
            }
            object
        })
        .collect();
    serde_json::json!({ "cookies": list }).to_string()
}

/// The backend browser's own debugging endpoint (its profile dir holds a
/// DevToolsActivePort file while the daemon runs).
pub fn fb_browser_endpoint() -> Option<(u16, String)> {
    let profile = if let Some(dir) = env_path("FB_PROFILE") {
        dir
    } else if cfg!(windows) {
        env_path("LOCALAPPDATA")?.join("fb/chrome")
    } else {
        home().join(".cache/fb/chrome")
    };
    // Chromium leaves DevToolsActivePort behind after a crash, so the file
    // alone does not mean a browser is there: only an endpoint whose socket
    // still answers counts (the same liveness rule `live_endpoint` and
    // `engine::endpoint` apply). A stale file reads as "not running", so
    // callers fail with that plain error instead of a snapshot attempt
    // against a dead port.
    devtools_endpoint(&profile).filter(|endpoint| endpoint_is_live(endpoint))
}

/// Whether anything is listening on a debugging endpoint's port.
fn endpoint_is_live(endpoint: &(u16, String)) -> bool {
    let addr = (std::net::Ipv4Addr::LOCALHOST, endpoint.0).into();
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Overall deadline for one CDP call, across every message it reads: a
/// browser can stream events forever without ever answering our request,
/// so a per-message read timeout alone does not bound the call.
const CDP_CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Read messages via `next` (given the time left, returning `Ok(None)` for
/// a message that is not our response) until our response arrives or the
/// whole call's deadline passes.
fn await_cdp_response(
    timeout: Duration,
    method: &str,
    mut next: impl FnMut(Duration) -> Result<Option<serde_json::Value>, String>,
) -> Result<serde_json::Value, String> {
    let deadline = Instant::now() + timeout;
    loop {
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            return Err(tf!(
                "the backend browser did not answer {method} within {seconds} seconds",
                method = method,
                seconds = timeout.as_secs()
            ));
        };
        if let Some(value) = next(remaining)? {
            return Ok(value);
        }
    }
}

/// Send one CDP command to a browser endpoint and return its `result`.
pub(crate) fn cdp_call(
    endpoint: &(u16, String),
    method: &str,
    params: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (port, path) = endpoint;
    let url = format!("ws://127.0.0.1:{port}{path}");
    let (mut socket, _) = tungstenite::connect(url.as_str())
        .map_err(|e| tf!("cannot reach the backend browser: {error}", error = e))?;
    if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    }
    let request = serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
    socket
        .send(tungstenite::Message::Text(request.into()))
        .map_err(|e| tf!("cannot talk to the backend browser: {error}", error = e))?;
    let value = await_cdp_response(CDP_CALL_TIMEOUT, method, |wait| {
        // Never let one read block past the time left in the whole call.
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
            let _ = stream.set_read_timeout(Some(wait.min(Duration::from_secs(20))));
        }
        let message = socket
            .read()
            .map_err(|e| tf!("the backend browser did not answer: {error}", error = e))?;
        let tungstenite::Message::Text(text) = message else {
            return Ok(None);
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return Ok(None);
        };
        Ok((value["id"].as_i64() == Some(1)).then_some(value))
    })?;
    {
        if let Some(error) = value.get("error") {
            let error = if matches!(method, "Storage.getCookies" | "Storage.setCookies") {
                // Protocol errors can include fields from the cookie command.
                error["code"].as_i64().map_or_else(|| "unknown".to_owned(), |code| code.to_string())
            } else {
                error.to_string()
            };
            return Err(tf!(
                "the backend browser refused {method}: {error}",
                method = method,
                error = error
            ));
        }
        return Ok(value["result"].clone());
    }
}

/// Import the Facebook session from Firefox: extract its cookies, set
/// them in the backend's browser, and verify with `fb status`.
pub fn import_firefox(fb: &Fb, firefox: &Browser) -> Result<String, String> {
    let root =
        match firefox.data_dir.as_deref() {
            Some(root)
                if !cfg!(target_os = "macos")
                    || optional_browser_io(
                        firefox.name(),
                        "inspect Firefox profile root",
                        root.metadata(),
                    )?
                    .is_some_and(|metadata| metadata.is_dir()) =>
            {
                root
            }
            _ => return Err(t(
                "Firefox has not run yet — open it once, sign in to Facebook there, then try again",
            )),
        };
    let cookies = firefox_session_cookies(root)?;
    import_cookies(fb, &cookies)
}

fn firefox_session_cookies(root: &Path) -> Result<Vec<FfCookie>, String> {
    let mut profiles = firefox_profiles(root)?.into_iter();
    let preferred = profiles
        .next()
        .ok_or_else(|| t("no Firefox profile found — sign in to Facebook in Firefox first"))?;
    let preferred = read_firefox_profile(&preferred);
    if preferred
        .as_ref()
        .is_ok_and(|cookies| has_facebook_session(cookies))
    {
        return Ok(preferred?);
    }

    let mut session = None;
    let mut access_error = None;
    for profile in profiles {
        match read_firefox_profile(&profile) {
            Ok(cookies) if has_facebook_session(&cookies) => {
                if session.is_some() {
                    return Err(t("Several Firefox profiles are signed in to Facebook. Choose a new browser window to sign in directly."));
                }
                session = Some(cookies);
            }
            Err(error @ BrowserDataError::AccessDenied { .. }) => {
                access_error.get_or_insert(error);
            }
            _ => {}
        }
    }
    if let Some(cookies) = session {
        return Ok(cookies);
    }
    if let Some(error) = access_error {
        return Err(error.into());
    }
    Ok(preferred?)
}

// ---------------------------------------------------------------- install

/// Download a file with the shared HTTP agent (OS cert store, like the
/// backend installer).
#[cfg(any(windows, target_os = "macos"))]
fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut response = crate::http::agent()
        .get(url)
        .call()
        .map_err(|e| tf!("download of {url} failed: {error}", url = url, error = e))?;
    crate::http::download_body(response.body_mut())
        .map_err(|e| tf!("download of {url} failed: {error}", url = url, error = e))
}

#[cfg(windows)]
fn winget_available() -> bool {
    on_path("winget.exe").is_some() || on_path("winget").is_some()
}

#[cfg(windows)]
fn winget_install(id: &str) -> Result<String, String> {
    let status = Command::new("winget")
        .args([
            "install",
            "--exact",
            "--id",
            id,
            "--accept-source-agreements",
            "--accept-package-agreements",
        ])
        .status()
        .map_err(|e| tf!("cannot run winget: {error}", error = e))?;
    if status.success() {
        Ok(tf!("installed via winget ({id})", id = id))
    } else {
        Err(tf!(
            "winget could not install {id} (it may have asked for administrator approval)",
            id = id
        ))
    }
}

#[cfg(windows)]
fn installer_command(path: &Path) -> Command {
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("msi"))
    {
        let mut command = Command::new("msiexec.exe");
        command.arg("/i").arg(path);
        command
    } else {
        Command::new(path)
    }
}

#[cfg(windows)]
fn download_and_run(url: &str, file_name: &str) -> Result<String, String> {
    let bytes = download(url)?;
    let path = std::env::temp_dir().join(file_name);
    std::fs::write(&path, &bytes)
        .map_err(|e| tf!("cannot save the installer: {error}", error = e))?;
    installer_command(&path)
        .stdin(Stdio::null())
        .spawn()
        .map(|_| t("installer downloaded and started — follow its prompts, then try again"))
        .map_err(|e| tf!("cannot start the installer: {error}", error = e))
}

#[cfg(target_os = "macos")]
fn install_from_dmg(kind: BrowserKind, url: &str, app_name: &str) -> Result<String, String> {
    let bytes = download(url)?;
    let dmg = std::env::temp_dir().join(format!("blindfb-{}.dmg", kind.name()));
    std::fs::write(&dmg, &bytes).map_err(|e| tf!("cannot save the installer: {error}", error = e))?;
    let mount = std::env::temp_dir().join(format!("blindfb-mount-{}", kind.name()));
    let _ = std::fs::create_dir_all(&mount);
    let attached = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mount)
        .arg(&dmg)
        .status()
        .map_err(|e| tf!("cannot open the installer image: {error}", error = e))?;
    if !attached.success() {
        return Err(t("the installer image did not open"));
    }
    let apps = home().join("Applications");
    let _ = std::fs::create_dir_all(&apps);
    let copied = Command::new("cp")
        .arg("-R")
        .arg(mount.join(app_name))
        .arg(&apps)
        .status();
    let _ = Command::new("hdiutil")
        .args(["detach", "-quiet"])
        .arg(&mount)
        .status();
    match copied {
        Ok(status) if status.success() => Ok(tf!(
            "{browser} installed to your Applications folder",
            browser = kind.name()
        )),
        _ => Err(tf!(
            "could not copy {browser} into your Applications folder",
            browser = kind.name()
        )),
    }
}

/// Install a missing browser from the vendor's official channel.
/// Windows prefers winget (built into Windows 10/11) and falls back to
/// downloading the vendor installer; macOS installs the vendor disk image
/// into the per-user Applications folder (no administrator password);
/// Linux package installs need the administrator, so the exact command is
/// reported instead.
pub fn install(kind: BrowserKind) -> Result<String, String> {
    #[cfg(windows)]
    {
        let (winget_id, url, file) = match kind {
            BrowserKind::Chrome => (
                "Google.Chrome",
                "https://dl.google.com/dl/chrome/install/googlechromestandaloneenterprise64.msi",
                "google-chrome.msi",
            ),
            BrowserKind::Brave => (
                "Brave.Brave",
                "https://laptop-updates.brave.com/latest/winx64",
                "brave-setup.exe",
            ),
            BrowserKind::Edge => (
                "Microsoft.Edge",
                "https://go.microsoft.com/fwlink/?linkid=2109047",
                "microsoft-edge.msi",
            ),
            BrowserKind::Firefox => (
                "Mozilla.Firefox",
                "https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=en-US",
                "firefox-setup.exe",
            ),
            BrowserKind::Chromium => {
                return Err(t(
                    "Chromium has no official Windows installer — install Google Chrome instead"
                ))
            }
        };
        if winget_available() {
            return winget_install(winget_id);
        }
        return download_and_run(url, file);
    }
    #[cfg(target_os = "macos")]
    {
        let (url, app) = match kind {
            BrowserKind::Chrome => (
                "https://dl.google.com/chrome/mac/universal/stable/GGRO/googlechrome.dmg",
                "Google Chrome.app",
            ),
            BrowserKind::Brave => (
                "https://laptop-updates.brave.com/latest/osx",
                "Brave Browser.app",
            ),
            BrowserKind::Edge => (
                "https://go.microsoft.com/fwlink/?linkid=2069148",
                "Microsoft Edge.app",
            ),
            BrowserKind::Firefox => (
                "https://download.mozilla.org/?product=firefox-latest-ssl&os=osx&lang=en-US",
                "Firefox.app",
            ),
            BrowserKind::Chromium => {
                return Err(t(
                    "Chromium has no official macOS installer — install Google Chrome instead"
                ))
            }
        };
        return install_from_dmg(kind, url, app);
    }
    #[cfg(target_os = "linux")]
    {
        let package = match kind {
            BrowserKind::Chrome => tf!(
                "{package} (from Google's download page)",
                package = "google-chrome-stable"
            ),
            BrowserKind::Chromium => "chromium".to_owned(),
            BrowserKind::Brave => {
                tf!("{package} (from Brave's download page)", package = "brave-browser")
            }
            BrowserKind::Edge => tf!(
                "{package} (from Microsoft's download page)",
                package = "microsoft-edge-stable"
            ),
            BrowserKind::Firefox => "firefox".to_owned(),
        };
        return Err(tf!(
            "installing a browser on Linux needs the administrator — run your package manager to install {package}, then try again",
            package = package
        ));
    }
    #[allow(unreachable_code)]
    Err(t("browser installs are not supported on this system"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_rejection_is_distinct_from_a_profile_read_failure() {
        assert!(import_session_rejected(
            "fb: not logged in to Facebook: run `fb login`"
        ));
        assert!(import_session_rejected(
            "fb: the Facebook session expired: run `fb login` to renew it"
        ));
        assert!(!import_session_rejected("profile not found / not accessible"));
        assert!(!import_session_rejected("chrome connection closed"));
    }

    #[cfg(windows)]
    #[test]
    fn msi_installers_use_windows_installer() {
        let path = Path::new("C:/temporary folder/google-chrome.msi");
        let command = installer_command(path);
        assert_eq!(command.get_program(), "msiexec.exe");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, [std::ffi::OsStr::new("/i"), path.as_os_str()]);
        let exe = Path::new("C:/temporary folder/firefox-setup.exe");
        assert_eq!(installer_command(exe).get_program(), exe.as_os_str());
    }

    #[test]
    fn session_requires_live_facebook_authentication_cookies() {
        let user = FfCookie {
            name: "c_user".to_owned(),
            value: "account".to_owned(),
            host: ".facebook.com".to_owned(),
            path: "/".to_owned(),
            expiry: 0,
            secure: true,
            http_only: true,
        };
        let mut xs = FfCookie {
            name: "xs".to_owned(),
            ..user.clone()
        };
        assert!(has_facebook_session(&[user.clone(), xs.clone()]));
        assert!(!has_facebook_session(std::slice::from_ref(&user)));
        xs.host = ".notfacebook.com".to_owned();
        assert!(!has_facebook_session(&[user.clone(), xs.clone()]));
        xs.host = ".www.facebook.com".to_owned();
        xs.expiry = 1;
        assert!(!has_facebook_session(&[user.clone(), xs.clone()]));
        xs.expiry = 0;
        xs.value.clear();
        assert!(!has_facebook_session(&[user, xs]));
    }

    #[test]
    fn messenger_cookies_are_kept_and_lookalikes_are_not() {
        // F12: the backend importer keeps messenger.com cookies; the core
        // used to drop them in valid_facebook_cookie.
        let cookie = |host: &str| FfCookie {
            name: "datr".to_owned(),
            value: "value".to_owned(),
            host: host.to_owned(),
            path: "/".to_owned(),
            expiry: 0,
            secure: true,
            http_only: true,
        };
        for host in [
            "messenger.com",
            ".messenger.com",
            "www.messenger.com",
            ".www.messenger.com",
            "facebook.com",
            ".facebook.com",
        ] {
            assert!(valid_facebook_cookie(&cookie(host)), "{host}");
        }
        for host in [
            "notmessenger.com",
            "messenger.com.evil.example",
            "notfacebook.com",
            "facebook.com.evil.example",
        ] {
            assert!(!valid_facebook_cookie(&cookie(host)), "{host}");
        }
        let mut expired = cookie("messenger.com");
        expired.expiry = 1;
        assert!(!valid_facebook_cookie(&expired));
    }

    #[test]
    fn restore_comparison_ignores_normalised_attributes() {
        // F12: Chromium rounds expires (and may adjust other attributes)
        // when cookies are set; only (name, domain, path, value) count.
        let previous = vec![
            serde_json::json!({"name": "c_user", "value": "42", "domain": ".facebook.com", "path": "/", "expires": 1893456000.0, "secure": true}),
            serde_json::json!({"name": "xs", "value": "abc", "domain": ".facebook.com", "path": "/", "expires": 1893456000.0}),
        ];
        let normalised = vec![
            serde_json::json!({"name": "xs", "value": "abc", "domain": ".facebook.com", "path": "/", "expires": 1893456001.0, "httpOnly": true}),
            serde_json::json!({"name": "c_user", "value": "42", "domain": ".facebook.com", "path": "/", "expires": 1893455999.6, "sameSite": "Lax"}),
        ];
        assert!(cookie_sets_match(previous.iter(), &normalised));
        // A changed value, a changed path, or a missing cookie still fails.
        let mut changed = normalised.clone();
        changed[0]["value"] = serde_json::json!("different");
        assert!(!cookie_sets_match(previous.iter(), &changed));
        let mut moved = normalised.clone();
        moved[0]["path"] = serde_json::json!("/other");
        assert!(!cookie_sets_match(previous.iter(), &moved));
        assert!(!cookie_sets_match(previous.iter(), &normalised[..1]));
        assert!(!cookie_sets_match(previous[..1].iter(), &normalised));
    }

    #[test]
    fn cdp_response_waits_past_unrelated_messages() {
        let mut messages = vec![
            Ok(None),
            Ok(None),
            Ok(Some(serde_json::json!({"id": 1, "result": {}}))),
        ]
        .into_iter();
        let value = await_cdp_response(Duration::from_secs(5), "Storage.getCookies", |_| {
            messages.next().unwrap()
        })
        .unwrap();
        assert_eq!(value["id"], 1);
    }

    #[test]
    fn cdp_response_has_an_overall_deadline() {
        // F12: a browser streaming events forever without answering must
        // not keep the call looping past its deadline.
        let started = Instant::now();
        let error = await_cdp_response(Duration::from_millis(30), "Storage.getCookies", |_| {
            Ok(None)
        })
        .unwrap_err();
        assert!(error.contains("did not answer"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn endpoint_liveness_needs_a_listening_socket() {
        // F12: a stale DevToolsActivePort port has nothing listening.
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let live = (listener.local_addr().unwrap().port(), String::new());
        assert!(endpoint_is_live(&live));
        drop(listener);
        assert!(!endpoint_is_live(&live));
    }

    #[test]
    fn backend_engine_supports_channels_and_requires_an_executable() {
        let mut brave = Browser {
            kind: BrowserKind::Brave,
            label: "Brave Nightly",
            data_dir: Some(PathBuf::from("everyday-profile")),
            exe: Some(PathBuf::from("brave.exe")),
            is_default: true,
        };
        assert_eq!(fallback_engine(&[brave.clone()]).unwrap().exe, brave.exe);
        brave.exe = None;
        assert!(fallback_engine(&[brave]).is_none());
    }

    #[test]
    fn backend_engine_prefers_default_chromium_but_keeps_native_chrome() {
        let edge = Browser {
            kind: BrowserKind::Edge,
            label: "",
            data_dir: None,
            exe: Some(PathBuf::from("edge")),
            is_default: false,
        };
        let brave = Browser {
            kind: BrowserKind::Brave,
            label: "Brave Nightly",
            data_dir: None,
            exe: Some(PathBuf::from("brave")),
            is_default: true,
        };
        assert_eq!(
            fallback_engine(&[edge.clone(), brave.clone()])
                .unwrap()
                .kind,
            BrowserKind::Brave
        );
        let firefox = Browser {
            kind: BrowserKind::Firefox,
            ..brave.clone()
        };
        assert!(fallback_engine(&[firefox]).is_none());
        let chrome = Browser {
            kind: BrowserKind::Chrome,
            label: "",
            ..edge.clone()
        };
        assert!(fallback_engine(&[brave, edge, chrome]).is_none());
    }

    #[test]
    fn channel_browsers_have_specs() {
        // Brandon runs Brave Nightly: every platform's spec table must
        // carry the Brave channel builds, or sign-in cannot find them.
        let labels: Vec<&str> = specs().iter().map(|spec| spec.label).collect();
        assert!(labels.contains(&"Brave Beta"), "labels: {labels:?}");
        assert!(labels.contains(&"Brave Nightly"), "labels: {labels:?}");
        assert!(labels.contains(&"Google Chrome Beta"), "labels: {labels:?}");
        assert!(
            labels.contains(&"Microsoft Edge Beta"),
            "labels: {labels:?}"
        );
    }

    #[test]
    fn browser_names_and_login_routes() {
        let browser = |kind, label| Browser {
            kind,
            label,
            data_dir: None,
            exe: None,
            is_default: false,
        };
        assert_eq!(browser(BrowserKind::Brave, "").name(), "Brave");
        assert_eq!(
            browser(BrowserKind::Brave, "Brave Nightly").name(),
            "Brave Nightly"
        );
        for kind in [BrowserKind::Chrome, BrowserKind::Chromium] {
            let browser = browser(kind, "");
            assert!(browser.is_native_engine());
            assert_eq!(browser.uses_fb_login(), !cfg!(target_os = "macos"));
        }
        assert!(!browser(BrowserKind::Chrome, "Google Chrome Beta").uses_fb_login());
        assert!(!browser(BrowserKind::Brave, "Brave Nightly").uses_fb_login());
        assert!(!browser(BrowserKind::Firefox, "").uses_fb_login());
    }

    #[cfg(windows)]
    #[test]
    fn open_chromium_profile_must_be_closed_before_import() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("blindfb-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let browser = Browser {
            kind: BrowserKind::Chrome,
            label: "",
            data_dir: Some(dir.clone()),
            exe: None,
            is_default: false,
        };
        // closed (no lockfile, or a leftover one nobody holds)
        assert!(!must_close_first(&browser).unwrap());
        std::fs::write(dir.join("lockfile"), "").unwrap();
        assert!(!must_close_first(&browser).unwrap());
        // running: Chromium holds lockfile exclusively
        let held = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(dir.join("lockfile"))
            .unwrap();
        assert!(must_close_first(&browser).unwrap());
        drop(held);
        assert!(!must_close_first(&browser).unwrap());
        wait_until_closed(&browser).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn windows_chromium_debugging_import_is_available() {
        // Edge and Brave encrypt their cookies app-bound (v20) on Windows,
        // so the debugging-endpoint import must exist there too, not only
        // on other platforms where it was the sole path.
        assert_eq!(
            BrowserKind::Edge.inspect_url(),
            "edge://inspect/#remote-debugging"
        );
        assert_eq!(
            BrowserKind::Brave.inspect_url(),
            "brave://inspect/#remote-debugging"
        );
        let combined = combined_import_error(
            "Microsoft Edge",
            "cookie extraction failed",
            "no debugging endpoint",
        );
        assert!(combined.contains("Microsoft Edge"), "{combined}");
        assert!(combined.contains("cookie extraction failed"), "{combined}");
        assert!(combined.contains("no debugging endpoint"), "{combined}");
    }

    #[test]
    fn cdp_cookies_keep_only_live_facebook_session() {
        // Storage.getCookies on the source browser: the signed-in session
        // (including a session cookie with expires -1), an expired cookie,
        // and another site's cookie. Only live Facebook cookies transfer.
        let result = serde_json::json!({"cookies": [
            {"name": "c_user", "value": "acct", "domain": ".facebook.com",
             "path": "/", "expires": 1999999999.0, "secure": true, "httpOnly": false},
            {"name": "xs", "value": "secret", "domain": ".facebook.com",
             "path": "/", "expires": -1.0, "secure": true, "httpOnly": true},
            {"name": "fr", "value": "old", "domain": ".facebook.com",
             "path": "/", "expires": 1.0, "secure": true, "httpOnly": false},
            {"name": "id", "value": "x", "domain": ".example.com",
             "path": "/", "expires": 1999999999.0, "secure": false, "httpOnly": false}
        ]});
        let cookies = facebook_cookies(&result);
        assert_eq!(cookies.len(), 2, "{cookies:?}");
        assert!(has_facebook_session(&cookies));
        let xs = cookies.iter().find(|c| c.name == "xs").unwrap();
        assert_eq!(xs.expiry, 0);
        assert!(xs.http_only);
    }

    #[test]
    fn rejected_import_restores_browser_cookies() {
        use serde_json::json;
        use std::net::{Ipv4Addr, TcpListener};
        use tungstenite::Message;

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let endpoint = (listener.local_addr().unwrap().port(), "/".to_owned());
        let original = json!([
            {"name":"xs", "value":"old", "domain":".facebook.com", "path":"/", "secure":true,
             "httpOnly":true, "sameSite":"Lax", "priority":"High", "sourceScheme":"Secure",
             "sourcePort":443, "expires":-1.0, "session":true, "size":5},
            {"name":"prefs", "value":"kept", "domain":"example.com", "path":"/settings",
             "secure":true, "httpOnly":false, "priority":"Medium", "sourceScheme":"Secure",
             "sourcePort":443, "expires":1999999999.5, "session":false, "size":9}
        ]);
        let mut cookies = original.clone();
        let browser = std::thread::spawn(move || {
            loop {
                let mut socket = tungstenite::accept(listener.accept().unwrap().0).unwrap();
                let request: serde_json::Value =
                    serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
                let action = request["method"].as_str().unwrap();
                let result = match action {
                    "Storage.getCookies" | "Test.finish" => json!({"cookies": cookies}),
                    "Storage.clearCookies" => {
                        cookies = json!([]);
                        json!({})
                    }
                    "Storage.setCookies" => {
                        cookies = request["params"]["cookies"].clone();
                        for cookie in cookies.as_array_mut().unwrap() {
                            assert!(cookie.get("size").is_none());
                            assert!(cookie.get("session").is_none());
                            cookie["session"] = json!(cookie.get("expires").is_none());
                            if cookie["session"] == true {
                                cookie["expires"] = json!(-1.0);
                            }
                            cookie["size"] = json!(
                                cookie["name"].as_str().unwrap().len()
                                    + cookie["value"].as_str().unwrap().len()
                            );
                        }
                        json!({})
                    }
                    _ => panic!("Unexpected CDP method {action}"),
                };
                socket
                    .send(Message::Text(json!({"id": 1, "result":result}).to_string().into()))
                    .unwrap();
                if action == "Test.finish" {
                    break;
                }
            }
        });

        let mut reset_daemon = false;
        let import = with_cookie_rollback(
            &endpoint,
            || {
                cdp_call(&endpoint, "Storage.clearCookies", &json!({}))?;
                cdp_call(
                    &endpoint,
                    "Storage.setCookies",
                    &json!({"cookies":[
                        {"name":"xs", "value":"rejected", "domain":".facebook.com", "path":"/"}
                    ]}),
                )?;
                Err("Facebook rejected the session".to_owned())
            },
            || {
                reset_daemon = true;
                Ok(String::new())
            },
        );
        let result = cdp_call(&endpoint, "Test.finish", &json!({})).unwrap();
        browser.join().unwrap();
        assert_eq!(import.unwrap_err(), "Facebook rejected the session");
        assert_eq!(result["cookies"], original);
        assert!(reset_daemon);
    }

    #[test]
    fn active_port_parses() {
        assert_eq!(
            parse_active_port("9222\n/devtools/browser/abc\n"),
            Some((9222, "/devtools/browser/abc".to_owned()))
        );
        assert_eq!(parse_active_port("9222\n"), Some((9222, String::new())));
        assert_eq!(parse_active_port("nope\n"), None);
        assert_eq!(parse_active_port(""), None);
    }

    #[test]
    fn cookie_error_summary_explains_app_bound_validation_failure() {
        // Brandon's Brave report, 2026-12-05: the v20 key was sealed for a
        // previous installation, so Chromium's elevator refused it with
        // kValidationDidNotPass. The summary must say that plainly instead
        // of echoing the COM diagnostics.
        let summary = cookie_error_summary(
            "source_extraction_failed",
            "App-Bound v20 decryption failed: IElevator.DecryptData returned \
             failure (0x07), hr=0x8004a007, comErr=0xcb",
        );
        assert!(summary.contains("different installation"), "{summary}");
        assert!(!summary.contains("0x8004a007"), "{summary}");
        let unreadable = cookie_error_summary("source_inspection_failed", "locked");
        assert!(unreadable.contains("could not be read"), "{unreadable}");
        let other = cookie_error_summary("source_extraction_failed", "boom");
        assert!(other.contains("source_extraction_failed"), "{other}");
        assert!(other.contains("boom"), "{other}");
    }

    #[test]
    fn wait_endpoint_requires_a_live_socket() {
        let dir = std::env::temp_dir().join(format!("blindfb-endpoint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let browser = Browser {
            kind: BrowserKind::Brave,
            label: "",
            data_dir: Some(dir.clone()),
            exe: None,
            is_default: false,
        };
        // A port nothing listens on: the file alone must not be enough.
        let dead = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let dead_port = dead.local_addr().unwrap().port();
        drop(dead);
        std::fs::write(
            dir.join("DevToolsActivePort"),
            format!("{dead_port}\n/devtools/browser/dead\n"),
        )
        .unwrap();
        assert_eq!(wait_endpoint(&browser, &dir, 1).unwrap(), None);
        // A listening socket: the endpoint is returned.
        let live = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let live_port = live.local_addr().unwrap().port();
        std::fs::write(
            dir.join("DevToolsActivePort"),
            format!("{live_port}\n/devtools/browser/live\n"),
        )
        .unwrap();
        assert_eq!(
            wait_endpoint(&browser, &dir, 5).unwrap(),
            Some((live_port, "/devtools/browser/live".to_owned()))
        );
        drop(live);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn progids_map() {
        assert_eq!(kind_from_progid("ChromeHTML"), Some(BrowserKind::Chrome));
        assert_eq!(kind_from_progid("BraveHTML"), Some(BrowserKind::Brave));
        assert_eq!(kind_from_progid("MSEdgeHTM"), Some(BrowserKind::Edge));
        assert_eq!(
            kind_from_progid("FirefoxURL-308046B0AF4A39CB"),
            Some(BrowserKind::Firefox)
        );
        assert_eq!(kind_from_progid("AppXsomething"), None);
    }

    #[test]
    fn hints_map() {
        assert_eq!(
            kind_from_hint("brave-browser.desktop"),
            Some(BrowserKind::Brave)
        );
        assert_eq!(
            kind_from_hint("microsoft-edge.desktop"),
            Some(BrowserKind::Edge)
        );
        assert_eq!(
            kind_from_hint("com.microsoft.edgemac"),
            Some(BrowserKind::Edge)
        );
        assert_eq!(
            kind_from_hint("org.mozilla.firefox"),
            Some(BrowserKind::Firefox)
        );
        assert_eq!(
            kind_from_hint("google-chrome.desktop"),
            Some(BrowserKind::Chrome)
        );
        assert_eq!(
            kind_from_hint("chromium.desktop"),
            Some(BrowserKind::Chromium)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn local_state_eperm_has_full_disk_access_instructions() {
        let dir = Path::new("/unused/Brave Nightly");
        let browser = Browser {
            kind: BrowserKind::Brave,
            label: "Brave Nightly",
            data_dir: Some(dir.to_owned()),
            exe: None,
            is_default: false,
        };
        let error = enable_remote_debugging(&browser, dir, |path| {
            assert_eq!(path, dir.join("Local State"));
            Err(std::io::Error::from_raw_os_error(1))
        })
        .unwrap_err();
        assert!(matches!(
            error,
            BrowserDataError::AccessDenied {
                browser: "Brave Nightly",
                ..
            }
        ));
        assert_eq!(
            error.to_string(),
            "macOS is blocking access to Brave Nightly’s browser data. Open System Settings, go to Privacy & Security, then Full Disk Access, and enable BlindFB. Quit and reopen BlindFB, then try signing in again."
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn selecting_a_browser_skips_an_unreadable_unselected_profile() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!("blindfb-selected-{}", std::process::id()));
        let denied = root.join("Chrome");
        let selected = root.join("Brave");
        std::fs::create_dir_all(&denied).unwrap();
        std::fs::create_dir_all(&selected).unwrap();
        std::fs::write(denied.join("Local State"), "{}").unwrap();
        std::fs::write(selected.join("Local State"), "{}").unwrap();
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();

        let exe = root.join("browser");
        std::fs::write(&exe, "").unwrap();
        let spec = |kind, dir: &Path| Spec {
            kind,
            label: "",
            data_dir: Some(dir.to_owned()),
            exe_candidates: vec![exe.clone()],
            exe_names: vec![],
        };
        let installed = installed_browsers(
            vec![
                spec(BrowserKind::Chrome, &denied),
                spec(BrowserKind::Brave, &selected),
            ],
            Some(BrowserKind::Chrome),
        );
        let unselected = installed.iter().find(|browser| browser.is_default).unwrap();
        let chosen = installed
            .iter()
            .find(|browser| browser.kind == BrowserKind::Brave)
            .unwrap();
        let result = enable_remote_debugging(chosen, chosen.data_dir.as_deref().unwrap(), |path| {
            if path.starts_with(&denied) {
                return Err(io::Error::from_raw_os_error(1));
            }
            std::fs::read_to_string(path)
        });
        let unselected_dir = unselected.data_dir.as_deref();
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o700)).unwrap();
        let state: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(selected.join("Local State")).unwrap())
                .unwrap();
        let unselected_state = std::fs::read_to_string(denied.join("Local State")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(unselected_dir, Some(denied.as_path()));
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(state["devtools"]["remote_debugging"]["user-enabled"], true);
        assert_eq!(unselected_state, "{}");
    }

    #[test]
    fn local_state_non_permission_io_error_keeps_its_message() {
        let dir = Path::new("/unused/Chromium");
        let browser = Browser {
            kind: BrowserKind::Chromium,
            label: "",
            data_dir: Some(dir.to_owned()),
            exe: None,
            is_default: false,
        };
        let error = enable_remote_debugging(&browser, dir, |_| {
            Err(io::Error::other("fixture I/O error"))
        })
        .unwrap_err();
        assert!(matches!(error, BrowserDataError::Other(_)));
        assert!(error.to_string().contains("fixture I/O error"));
        assert!(error.to_string().contains("cannot read "));
    }

    #[test]
    fn local_state_flip_preserves_other_keys() {
        let dir = std::env::temp_dir().join(format!("blindfb-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("Local State"),
            r#"{"devtools":{"other":1},"profile":{"last_used":"Default"}}"#,
        )
        .unwrap();
        let browser = Browser {
            kind: BrowserKind::Chrome,
            label: "",
            data_dir: Some(dir.clone()),
            exe: None,
            is_default: false,
        };
        enable_remote_debugging(&browser, &dir, |path| std::fs::read_to_string(path)).unwrap();
        let after: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("Local State")).unwrap())
                .unwrap();
        assert_eq!(after["devtools"]["remote_debugging"]["user-enabled"], true);
        assert_eq!(after["devtools"]["other"], 1);
        assert_eq!(after["profile"]["last_used"], "Default");
        assert!(dir.join("Local State.blindfb-backup").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn firefox_profile_from_profiles_ini() {
        let root = std::env::temp_dir().join(format!("blindfb-ff-{}", std::process::id()));
        let profile = root.join("abcd.default-release");
        let _ = std::fs::create_dir_all(&profile);
        std::fs::write(
            root.join("profiles.ini"),
            "[Profile0]\nName=default-release\nIsRelative=1\nPath=abcd.default-release\nDefault=1\n",
        )
        .unwrap();
        assert_eq!(
            firefox_profiles(&root).unwrap(),
            [profile.canonicalize().unwrap()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn firefox_profile_uses_default_in_last_section() {
        let root = std::env::temp_dir().join(format!("blindfb-ff-last-{}", std::process::id()));
        let old = root.join("old.default");
        let selected = root.join("selected.default-release");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&selected).unwrap();
        std::fs::write(root.join("profiles.ini"),
            "[Profile0]\nPath=old.default\n\n[Profile1]\nPath=selected.default-release\nDefault=1\n").unwrap();
        assert_eq!(
            firefox_profiles(&root).unwrap(),
            [
                selected.canonicalize().unwrap(),
                old.canonicalize().unwrap()
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn firefox_uses_the_only_session_when_first_install_profile_is_empty() {
        let root = std::env::temp_dir().join(format!("blindfb-ff-session-{}", std::process::id()));
        let unused = root.join("unused");
        let signed_in = root.join("signed-in");
        let other = root.join("other");
        for path in [&unused, &signed_in, &other] {
            std::fs::create_dir_all(path).unwrap();
        }
        std::fs::write(root.join("installs.ini"), "[old]\nDefault=unused\n").unwrap();
        std::fs::write(
            root.join("profiles.ini"),
            "[Profile0]\nPath=signed-in\n[InstallCurrent]\nDefault=signed-in\n[Profile1]\nPath=other\n",
        )
        .unwrap();
        let set_session = |profile: &Path| {
            let conn = rusqlite::Connection::open(profile.join("cookies.sqlite")).unwrap();
            conn.execute_batch("CREATE TABLE moz_cookies (originAttributes TEXT NOT NULL DEFAULT '',
                name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER);
                INSERT INTO moz_cookies VALUES ('','c_user','account','.facebook.com','/',0,1,1),
                    ('','xs','session','.facebook.com','/',0,1,1);").unwrap();
        };
        set_session(&signed_in);
        assert!(has_facebook_session(&firefox_session_cookies(&root).unwrap()));
        set_session(&other);
        assert!(firefox_session_cookies(&root).unwrap_err().contains("Several Firefox profiles"));
        set_session(&unused);
        assert!(has_facebook_session(
            &firefox_session_cookies(&root).unwrap()
        ));

        #[cfg(target_os = "macos")]
        {
            use std::io::Write;
            use std::os::unix::fs::PermissionsExt;

            let blocked = root.join("blocked");
            std::fs::create_dir_all(blocked.join("other-profile")).unwrap();
            let mut profiles = std::fs::OpenOptions::new()
                .append(true)
                .open(root.join("profiles.ini"))
                .unwrap();
            writeln!(profiles, "[Profile2]\nPath=blocked/other-profile").unwrap();
            std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o000)).unwrap();
            let result = firefox_session_cookies(&root);
            std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o700)).unwrap();
            assert!(has_facebook_session(&result.unwrap()));
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn firefox_cookie_database_permission_error_names_firefox() {
        use std::os::unix::fs::PermissionsExt;

        let profile =
            std::env::temp_dir().join(format!("blindfb-ff-denied-{}", std::process::id()));
        std::fs::create_dir_all(&profile).unwrap();
        let db = profile.join("cookies.sqlite");
        rusqlite::Connection::open(&db).unwrap();
        std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o000)).unwrap();
        let result = read_firefox_profile(&profile);
        std::fs::remove_dir_all(profile).unwrap();

        let error = result.unwrap_err();
        assert!(matches!(
            error,
            BrowserDataError::AccessDenied {
                browser: "Firefox",
                ..
            }
        ));
        assert!(error
            .to_string()
            .contains("Full Disk Access, and enable BlindFB"));
    }

    #[test]
    fn firefox_cookies_round_trip() {
        let dir = std::env::temp_dir().join(format!("blindfb-ffdb-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = dir.join("cookies.sqlite");
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch(
                "CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT NOT NULL DEFAULT '', \
                 name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER);",
            )
            .unwrap();
            let insert = "INSERT INTO moz_cookies (originAttributes, name, value, host, path, expiry, isSecure, isHttpOnly) \
                            VALUES (?1, ?2, ?3, ?4, '/', 1893456000, 1, 1)";
            conn.execute(
                insert,
                rusqlite::params!["", "c_user", "12345", ".facebook.com"],
            )
            .unwrap();
            conn.execute(
                insert,
                rusqlite::params!["", "xs", "secret", ".facebook.com"],
            )
            .unwrap();
            conn.execute(insert, rusqlite::params!["", "fr", "x", ".example.com"])
                .unwrap();
            conn.execute(
                insert,
                rusqlite::params!["", "fake", "x", ".notfacebook.com"],
            )
            .unwrap();
        }
        let cookies = extract_firefox_cookies(&dir).unwrap();
        assert_eq!(cookies.len(), 2);
        assert!(cookies
            .iter()
            .any(|c| c.name == "c_user" && c.value == "12345"));
        let json = cookies_param_json(&cookies);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["cookies"].as_array().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn firefox_cookies_read_committed_wal_while_browser_is_running() {
        let dir = std::env::temp_dir().join(format!("blindfb-ffwal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = rusqlite::Connection::open(dir.join("cookies.sqlite")).unwrap();
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
            CREATE TABLE moz_cookies (originAttributes TEXT NOT NULL DEFAULT '',
                name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER);
            INSERT INTO moz_cookies VALUES ('','c_user','account','.facebook.com','/',0,1,1);
            INSERT INTO moz_cookies VALUES ('','xs','committed','.facebook.com','/',0,1,1);
            BEGIN IMMEDIATE;
            UPDATE moz_cookies SET value='uncommitted' WHERE name='xs';").unwrap();
        let cookies = extract_firefox_cookies(&dir).unwrap();
        assert!(cookies
            .iter()
            .any(|cookie| cookie.name == "xs" && cookie.value == "committed"));
        conn.execute_batch("ROLLBACK;").unwrap();
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
