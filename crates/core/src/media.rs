//! Video playback support: a managed yt-dlp turns a Facebook video or reel URL into a stream
//! the native player can open, using the backend browser's Facebook session.
//!
//! Like the backend, yt-dlp is downloaded, checksum-verified and kept current by BlindFB, so
//! the user never installs anything.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use patois::t;

use crate::backend::{data_dir, expected_hash, get, sha256_hex};
use crate::tf;
use crate::Fb;

const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp-nightly-builds/releases/latest/download/";
/// Facebook changes its pages often and yt-dlp follows; refresh a copy older than this.
const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// mpv handles HD codecs on Windows; other system players prefer H.264 SD streams.
const FORMAT: &str = if cfg!(windows) {
    "hd/sd/best[vcodec!=none][acodec!=none]"
} else {
    "sd/hd/best[vcodec!=none][acodec!=none]"
};

/// Video volume percent 0-100 remembered between runs.
pub fn saved_volume() -> u8 {
    volume_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| parse_volume(&text))
        .unwrap_or(100)
}

/// Remember the current volume percent.
pub fn save_volume(volume: u8) -> Result<(), String> {
    let path = volume_path().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    fs::write(&path, volume.clamp(0, 100).to_string())
        .map_err(|e| tf!("could not save the setting: {error}", error = e))
}

fn volume_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("video-volume"))
}

fn parse_volume(text: &str) -> Option<u8> {
    text.trim().parse::<u16>().ok().map(|v| v.min(100) as u8)
}

/// Playback speed remembered between runs; normal speed until one is saved.
pub const DEFAULT_SPEED: f64 = 1.0;

pub fn saved_speed() -> f64 {
    speed_path()
        .map(|path| saved_speed_at(&path))
        .unwrap_or(DEFAULT_SPEED)
}

fn saved_speed_at(path: &Path) -> f64 {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| parse_speed(&text))
        .unwrap_or(DEFAULT_SPEED)
}

/// Remember the current playback speed.
pub fn save_speed(speed: f64) -> Result<(), String> {
    let path = speed_path().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    save_speed_at(&path, speed)
}

fn save_speed_at(path: &Path, speed: f64) -> Result<(), String> {
    if parse_speed(&speed.to_string()).is_none() {
        return Err(t("Invalid video playback speed"));
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    fs::write(path, speed.to_string())
        .map_err(|e| tf!("could not save the setting: {error}", error = e))
}

fn speed_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("video-speed"))
}

fn parse_speed(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|speed| speed.is_finite() && *speed > 0.0)
}

pub struct VideoStream {
    pub url: String,
    pub title: String,
}

pub fn parse_stream(output: &str) -> Result<VideoStream, String> {
    let data: serde_json::Value =
        serde_json::from_str(output).map_err(|_| t("Invalid video metadata"))?;
    let url = data["url"]
        .as_str()
        .filter(|url| {
            playable_url(true, url).is_some()
                && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        })
        .ok_or_else(|| t("Invalid video stream URL"))?;
    Ok(VideoStream {
        url: url.to_owned(),
        title: data["title"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    })
}

fn video_command(program: &Path, video: &str, cookies: Option<&Path>) -> Command {
    let mut command = Command::new(program);
    command.args([
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--socket-timeout",
        "15",
        "--retries",
        "1",
        "--extractor-retries",
        "1",
        "-f",
        FORMAT,
        "--print",
        r#"{"url":%(url)j,"title":%(title)j}"#,
    ]);
    if let Some(cookies) = cookies {
        command.arg("--cookies").arg(cookies);
    }
    command.args(["--", video]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn generic_title(title: &str) -> bool {
    title.is_empty() || title == "Facebook" || title.starts_with("Facebook video #")
}

/// The yt-dlp release asset for this OS and CPU.
fn asset_name() -> Option<&'static str> {
    if cfg!(windows) {
        Some("yt-dlp.exe")
    } else if cfg!(target_os = "macos") {
        Some("yt-dlp_macos")
    } else if cfg!(target_os = "linux") {
        match std::env::consts::ARCH {
            "x86_64" => Some("yt-dlp_linux"),
            "aarch64" => Some("yt-dlp_linux_aarch64"),
            _ => None,
        }
    } else {
        None
    }
}

/// Where the app-managed yt-dlp lives (whether or not it exists yet).
pub fn managed_ytdlp() -> Option<PathBuf> {
    data_dir().map(|dir| {
        dir.join("bin").join(if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        })
    })
}

fn fresh(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age < MAX_AGE)
}

/// Install yt-dlp if it is missing or older than a day. An old copy keeps working when the
/// refresh fails (offline, GitHub down). Blocking; call from a worker thread.
pub fn ensure() -> Result<PathBuf, String> {
    static INSTALL: Mutex<()> = Mutex::new(());
    let _install = INSTALL
        .lock()
        .map_err(|_| t("the video helper installer was interrupted"))?;
    let target = managed_ytdlp()
        .ok_or_else(|| t("could not find a place to install the video helper"))?;
    if fresh(&target) {
        return Ok(target);
    }
    match install(&target) {
        Ok(()) => Ok(target),
        Err(_) if target.is_file() => Ok(target),
        Err(error) => Err(error),
    }
}

fn install(target: &Path) -> Result<(), String> {
    let asset = asset_name().ok_or_else(|| t("no video helper is available for this platform"))?;
    let bytes = get(&format!("{RELEASES}{asset}"))?;
    let sums = String::from_utf8_lossy(&get(&format!("{RELEASES}SHA2-256SUMS"))?).into_owned();
    let expected = expected_hash(&sums, asset)
        .ok_or_else(|| t("the video helper has no checksum"))?;
    if sha256_hex(&bytes) != expected {
        return Err(t("the video helper download failed its checksum — not installing it"));
    }
    let dir = target.parent().ok_or_else(|| t("bad install path"))?;
    fs::create_dir_all(dir)
        .map_err(|e| tf!("could not create the install folder: {error}", error = e))?;
    let tmp = CookieFile::create(dir, "")?;
    fs::write(&tmp.0, &bytes)
        .map_err(|e| tf!("could not write the video helper: {error}", error = e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp.0, fs::Permissions::from_mode(0o755))
            .map_err(|e| tf!("could not make the video helper executable: {error}", error = e))?;
    }
    fs::rename(&tmp.0, target)
        .map_err(|e| tf!("could not install the video helper: {error}", error = e))
}

/// Video pages the player resolves without the Facebook session. Every one of them is a site
/// yt-dlp supports and none of them needs — or may see — the browser's Facebook cookies.
const EXTERNAL_HOSTS: [&str; 8] = [
    "youtube.com",
    "youtu.be",
    "vimeo.com",
    "dailymotion.com",
    "twitch.tv",
    "tiktok.com",
    "streamable.com",
    "rumble.com",
];

/// Whether `url` is a video page on one of those sites: a YouTube clip shared into a post,
/// for instance, which has no Facebook video page behind it.
pub fn is_external_video_url(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Ok(uri) = url.parse::<tungstenite::http::Uri>() else {
        return false;
    };
    // Plain https only: yt-dlp is given this URL, and user info in it is not a site name.
    if uri.scheme_str() != Some("https")
        || uri
            .authority()
            .is_some_and(|authority| authority.as_str().contains('@'))
    {
        return false;
    }
    let Some(host) = uri.host() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    EXTERNAL_HOSTS.iter().any(|domain| host_matches(&host, domain))
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|prefix| prefix.ends_with('.'))
}

/// Anything the player knows how to resolve.
pub fn is_playable_video_url(url: &str) -> bool {
    is_facebook_url(url) || is_external_video_url(url)
}

/// Only Facebook pages go to yt-dlp, which would otherwise fetch anything it is given.
pub fn is_facebook_url(url: &str) -> bool {
    [
        "https://www.facebook.com/",
        "https://facebook.com/",
        "https://m.facebook.com/",
        "https://web.facebook.com/",
    ]
    .iter()
    .any(|prefix| url.starts_with(prefix))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The session's Facebook cookies in the Netscape format yt-dlp reads.
fn netscape_cookies(cookies: &serde_json::Value) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for cookie in cookies.as_array().into_iter().flatten() {
        let text = |key: &str| cookie[key].as_str().unwrap_or("");
        let domain = text("domain");
        if !(domain.trim_start_matches('.') == "facebook.com" || domain.ends_with(".facebook.com"))
        {
            continue;
        }
        if [domain, text("path"), text("name"), text("value")]
            .iter()
            .any(|field| field.chars().any(char::is_control))
        {
            continue;
        }
        let expires = cookie["expires"]
            .as_f64()
            .filter(|e| *e > 0.0)
            .map_or(0, |e| e as i64);
        let flag = |on: bool| if on { "TRUE" } else { "FALSE" };
        out.push_str(
            &[
                domain,
                flag(domain.starts_with('.')),
                text("path"),
                flag(cookie["secure"].as_bool().unwrap_or(false)),
                &expires.to_string(),
                text("name"),
                text("value"),
            ]
            .join("\t"),
        );
        out.push('\n');
    }
    out
}

/// A session cookie file that is deleted as soon as yt-dlp is done with it.
struct CookieFile(PathBuf);

impl CookieFile {
    fn create(dir: &Path, contents: &str) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = dir.join(format!(
            "video-session-{}-{}.txt",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut handle = options
            .open(&path)
            .map_err(|e| tf!("could not create a private video helper file: {error}", error = e))?;
        let file = Self(path);
        handle
            .write_all(contents.as_bytes())
            .map_err(|e| tf!("could not write the video helper file: {error}", error = e))?;
        Ok(file)
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn playable_url(success: bool, stdout: &str) -> Option<&str> {
    let mut lines = stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let url = lines.next()?;
    (success
        && lines.next().is_none()
        && url.starts_with("https://")
        && !url.chars().any(|c| c.is_control() || c.is_whitespace()))
    .then_some(url)
}

/// File redirection keeps a blocked child from filling a pipe and hanging the worker.
fn run_helper(command: &mut Command, timeout: Duration) -> Result<Output, String> {
    let dir = std::env::temp_dir();
    let stdout = CookieFile::create(&dir, "")?;
    let stderr = CookieFile::create(&dir, "")?;
    let output_file = |file: &CookieFile| {
        fs::OpenOptions::new()
            .write(true)
            .open(&file.0)
            .map_err(|e| tf!("could not capture the video helper output: {error}", error = e))
    };
    command
        .stdin(Stdio::null())
        .stdout(output_file(&stdout)?)
        .stderr(output_file(&stderr)?);
    let mut child = command
        .spawn()
        .map_err(|e| tf!("could not start the video helper: {error}", error = e))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(25)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match result {
                    Err(error) => {
                        tf!("could not wait for the video helper: {error}", error = error)
                    }
                    _ => t("the video helper timed out; try the video again"),
                });
            }
        }
    };
    let read_output = |file: &CookieFile| -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        fs::File::open(&file.0)
            .and_then(|handle| handle.take(64 * 1024).read_to_end(&mut bytes))
            .map_err(|e| tf!("could not read the video helper output: {error}", error = e))?;
        Ok(bytes)
    };
    Ok(Output {
        status,
        stdout: read_output(&stdout)?,
        stderr: read_output(&stderr)?,
    })
}

/// Resolve a Facebook video or reel to JSON stream metadata, with the session of the
/// browser tab `page` (the reader's own), so it is always the browser the backend really uses.
/// Blocking.
pub fn stream_details(fb: &Fb, page: &str, video: &str) -> Result<String, String> {
    if !is_playable_video_url(video) {
        return Err(t("This video is not on Facebook or a video site BlindFB can play."));
    }
    // Another site's page is resolved by the player itself, which keeps its own yt-dlp. Nothing
    // is fetched here, so a third-party site is never handed your Facebook session.
    if !is_facebook_url(video) {
        #[cfg(target_os = "windows")]
        {
            ensure()?;
            if let Ok(uri) = video.parse::<tungstenite::http::Uri>() {
                let host = uri.host().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
                if host_matches(&host, "youtube.com") || host_matches(&host, "youtu.be") {
                    crate::mpv::ensure_deno()?;
                }
            }
            return Ok(serde_json::json!({"url": video, "title": ""}).to_string());
        }
        #[cfg(not(target_os = "windows"))]
        return Err(t(
            "Videos from other sites play in BlindFB's own player, which this build does not have."
        ));
    }
    // Only a Facebook video gets here, and only it carries the browser's session.
    let program = ensure()?;
    let file = session_cookie_file(fb, page)?;
    let mut command = video_command(&program, video, Some(&file.0));
    let output = run_helper(&mut command, Duration::from_secs(60))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        if let Ok(mut info) = parse_stream(&stdout) {
            // The signed-in reels page may omit a title that the public video page exposes.
            if generic_title(&info.title) {
                if let Ok(public) = run_helper(
                    &mut video_command(&program, video, None),
                    Duration::from_secs(15),
                ) {
                    if public.status.success() {
                        if let Ok(metadata) = parse_stream(&String::from_utf8_lossy(&public.stdout))
                        {
                            if !generic_title(&metadata.title) {
                                info.title = metadata.title;
                            }
                        }
                    }
                }
                if generic_title(&info.title) {
                    info.title.clear();
                }
            }
            return Ok(serde_json::json!({"url":info.url,"title":info.title}).to_string());
        }
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map_or_else(
            || t("no video found"),
            |line| line.trim_start_matches("ERROR: ").to_owned(),
        );
    // TRANSLATORS: {reason} is the video helper's own error, usually in English.
    Err(tf!("Facebook did not give a playable video. {reason}", reason = reason))
}

pub fn stream_url(fb: &Fb, page: &str, video: &str) -> Result<String, String> {
    Ok(parse_stream(&stream_details(fb, page, video)?)?.url)
}

/// The browser tab's Facebook session as a private yt-dlp cookie file,
/// deleted when the returned handle drops.
fn session_cookie_file(fb: &Fb, page: &str) -> Result<CookieFile, String> {
    let cookies: serde_json::Value = serde_json::from_str(&fb.run(&[
        "page",
        page,
        "cdp",
        "Network.getCookies",
        r#"{"urls":["https://www.facebook.com/"]}"#,
    ])?)
    .map_err(|_| t("could not read your Facebook session for the video helper"))?;
    let dir = data_dir().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    CookieFile::create(&dir, &netscape_cookies(&cookies["cookies"]))
}

/// Where downloaded videos and audio land: a BlindFB folder inside the
/// user's Downloads folder, so the files stay theirs even if Facebook
/// removes the post.
pub fn download_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))?;
    Some(home.join("Downloads").join("BlindFB"))
}

fn download_command(program: &Path, video: &str, cookies: Option<&Path>, dir: &Path, audio_only: bool) -> Command {
    let mut command = Command::new(program);
    command.args([
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--no-progress",
        "--socket-timeout",
        "15",
        "-f",
        // A single combined/audio-only format: no ffmpeg merge or conversion,
        // which BlindFB does not ship.
        if audio_only { "bestaudio/best" } else { FORMAT },
        "-o",
    ]);
    command.arg(dir.join("%(title).100s [%(id)s].%(ext)s"));
    command.args(["--print", "after_move:filepath"]);
    if let Some(cookies) = cookies {
        command.arg("--cookies").arg(cookies);
    }
    command.args(["--", video]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

/// The saved file's path from a download run's output: the last line
/// `--print after_move:filepath` emitted.
fn downloaded_path(output: &str) -> Option<String> {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Download a Facebook video or reel (or a supported external video) to
/// [`download_dir`], as a video file or as an audio-only file, using the
/// browser tab's session for Facebook pages. Returns the saved file's
/// path. Blocking; downloads can take minutes.
pub fn download(fb: &Fb, page: &str, video: &str, audio_only: bool) -> Result<String, String> {
    if !is_playable_video_url(video) {
        return Err(t("This video is not on Facebook or a video site BlindFB can download."));
    }
    let program = ensure()?;
    let dir = download_dir().ok_or_else(|| t("could not find your Downloads folder"))?;
    fs::create_dir_all(&dir)
        .map_err(|e| tf!("could not create the downloads folder: {error}", error = e))?;
    // Only a Facebook video carries the browser's session; other sites get none.
    let cookies = is_facebook_url(video).then(|| session_cookie_file(fb, page)).transpose()?;
    let mut command = download_command(
        &program,
        video,
        cookies.as_ref().map(|file| file.0.as_path()),
        &dir,
        audio_only,
    );
    let output = run_helper(&mut command, Duration::from_secs(30 * 60))?;
    if output.status.success() {
        if let Some(path) = downloaded_path(&String::from_utf8_lossy(&output.stdout)) {
            return Ok(path);
        }
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map_or_else(
            || t("no video found"),
            |line| line.trim_start_matches("ERROR: ").to_owned(),
        );
    Err(tf!("The download failed. {reason}", reason = reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_command_picks_format_and_prints_saved_path() {
        let dir = Path::new("/tmp/downloads");
        let args = |audio: bool| {
            download_command(Path::new("yt-dlp"), "https://www.facebook.com/watch/?v=1", None, dir, audio)
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let video = args(false);
        assert!(video.windows(2).any(|pair| pair == ["-f", FORMAT]));
        assert!(video.iter().any(|arg| arg == "after_move:filepath"));
        assert!(video.iter().any(|arg| arg.contains("BlindFB") || arg.starts_with("/tmp/downloads")));
        let audio = args(true);
        assert!(audio.windows(2).any(|pair| pair == ["-f", "bestaudio/best"]));
    }

    #[test]
    fn downloaded_path_takes_last_nonempty_line() {
        assert_eq!(
            downloaded_path("\n/some/dir/My Video [123].mp4\n"),
            Some("/some/dir/My Video [123].mp4".to_owned())
        );
        assert_eq!(downloaded_path("  \n"), None);
    }

    #[test]
    fn saved_speed_parses_only_positive_finite_rates() {
        assert_eq!(parse_speed("1.5"), Some(1.5));
        assert_eq!(parse_speed(" 1.25 "), Some(1.25));
        assert_eq!(parse_speed("1"), Some(1.0));
        assert_eq!(parse_speed("0.5"), Some(0.5));
        assert_eq!(parse_speed("0"), None);
        assert_eq!(parse_speed("-1.5"), None);
        assert_eq!(parse_speed("NaN"), None);
        assert_eq!(parse_speed("inf"), None);
        assert_eq!(parse_speed("garbage"), None);
        assert_eq!(parse_speed(""), None);
    }

    #[test]
    fn saved_speed_round_trips_through_its_file_and_defaults_when_missing() {
        let dir = std::env::temp_dir().join(format!(
            "blindfb-speed-round-trip-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("video-speed");
        // Nothing saved yet: normal speed, like a fresh install.
        assert_eq!(saved_speed_at(&path), DEFAULT_SPEED);
        save_speed_at(&path, 1.5).unwrap();
        assert_eq!(saved_speed_at(&path), 1.5);
        save_speed_at(&path, 0.75).unwrap();
        assert_eq!(saved_speed_at(&path), 0.75);
        // A corrupt file falls back to normal speed instead of failing playback.
        fs::write(&path, "garbage").unwrap();
        assert_eq!(saved_speed_at(&path), DEFAULT_SPEED);
        // Invalid rates are refused, not written over the saved value.
        fs::write(&path, "1.5").unwrap();
        assert!(save_speed_at(&path, 0.0).is_err());
        assert!(save_speed_at(&path, f64::NAN).is_err());
        assert!(save_speed_at(&path, f64::INFINITY).is_err());
        assert_eq!(saved_speed_at(&path), 1.5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_speed_lives_next_to_saved_volume() {
        let speed = speed_path().unwrap();
        let volume = volume_path().unwrap();
        assert_eq!(speed.parent(), volume.parent());
        assert_eq!(speed.file_name().unwrap(), "video-speed");
        assert_eq!(volume.file_name().unwrap(), "video-volume");
    }

    #[test]
    fn saved_volume_parses_and_clamps() {
        assert_eq!(parse_volume("70"), Some(70));
        assert_eq!(parse_volume(" 0 "), Some(0));
        assert_eq!(parse_volume("150"), Some(100));
        assert_eq!(parse_volume("garbage"), None);
        assert_eq!(parse_volume(""), None);
        assert_eq!(parse_volume("101"), Some(100));
    }

    #[test]
    fn video_metadata_keeps_the_title_and_requires_one_https_stream() {
        let info = parse_stream(
            r#"{"url":"https://video.fbcdn.net/movie.mp4","title":"Dedicated To Bart Simpson"}"#,
        )
        .unwrap();
        assert_eq!(info.title, "Dedicated To Bart Simpson");
        assert_eq!(info.url, "https://video.fbcdn.net/movie.mp4");
        assert!(parse_stream(r#"{"url":"file:///secret","title":"Title"}"#).is_err());
        assert!(parse_stream("{\"url\":\"https://video/test\\n\"}").is_err());
        assert!(parse_stream("{}\n{}").is_err());
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn a_shared_video_page_goes_to_the_player_without_the_facebook_session() {
        // A program that cannot run: the call would fail if it asked the backend for anything,
        // so this proves a third-party page is handed over untouched and cookie-less.
        let fb = Fb::with_program(PathBuf::from("fb-that-is-never-run"));
        let data = stream_details(&fb, "page", "https://www.youtube.com/watch?v=1").unwrap();
        let info = parse_stream(&data).unwrap();
        assert_eq!(info.url, "https://www.youtube.com/watch?v=1");
        assert!(info.title.is_empty());
        assert!(stream_details(&fb, "page", "https://example.org/video").is_err());
    }

    #[test]
    fn shared_video_pages_play_without_a_facebook_session() {
        for good in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://youtube.com/shorts/abc",
            "https://m.youtube.com/watch?v=1",
            "https://vimeo.com/12345",
            "https://www.twitch.tv/videos/1",
            "https://clips.twitch.tv/abc",
            "https://www.tiktok.com/@a/video/1",
        ] {
            assert!(is_external_video_url(good), "{good}");
            assert!(!is_facebook_url(good), "{good}");
            assert!(is_playable_video_url(good), "{good}");
        }
        for bad in [
            "https://youtube.com.evil/video",
            "https://notyoutube.com/watch?v=1",
            "http://www.youtube.com/watch?v=1",
            "https://user:pass@youtube.com/watch?v=1",
            "https://www.youtube.com/watch?v=1 --exec calc",
            "https://example.org/video.mp4",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!is_external_video_url(bad), "{bad}");
            assert!(!is_playable_video_url(bad), "{bad}");
        }
        // The player may still open Facebook's own videos, which carry the session.
        assert!(is_playable_video_url("https://www.facebook.com/reel/1/"));
    }

    #[test]
    fn only_facebook_pages_reach_the_helper() {
        assert!(is_facebook_url(
            "https://www.facebook.com/reel/1413444364110358/"
        ));
        assert!(is_facebook_url("https://m.facebook.com/page/videos/1/"));
        assert!(!is_facebook_url("https://www.facebook.com.evil/reel/1"));
        assert!(!is_facebook_url("file:///etc/passwd"));
        assert!(!is_facebook_url(
            "https://www.facebook.com/reel/1 --exec calc"
        ));
    }

    #[test]
    fn writes_only_facebook_cookies_in_netscape_format() {
        let cookies = serde_json::json!([
            {"domain": ".facebook.com", "path": "/", "secure": true, "expires": 1893456000.5, "name": "c_user", "value": "1"},
            {"domain": "www.facebook.com", "path": "/", "secure": false, "expires": -1, "name": "wd", "value": "800x600"},
            {"domain": ".evil.com", "path": "/", "secure": true, "expires": 1, "name": "x", "value": "y"}
        ]);
        assert_eq!(
            netscape_cookies(&cookies),
            "# Netscape HTTP Cookie File\n.facebook.com\tTRUE\t/\tTRUE\t1893456000\tc_user\t1\nwww.facebook.com\tFALSE\t/\tFALSE\t0\twd\t800x600\n"
        );
    }

    #[test]
    fn has_a_helper_for_this_platform() {
        assert!(asset_name().is_some());
        assert!(managed_ytdlp().is_some());
    }

    #[test]
    fn cookie_fields_cannot_inject_another_cookie() {
        let cookies = serde_json::json!([
            {"domain": ".facebook.com", "path": "/", "name": "bad", "value": "x\n.evil.com\tTRUE\t/\tFALSE\t0\tx\ty"},
            {"domain": ".facebook.com", "path": "/", "name": "good", "value": "ok"}
        ]);
        assert_eq!(
            netscape_cookies(&cookies),
            "# Netscape HTTP Cookie File\n.facebook.com\tTRUE\t/\tFALSE\t0\tgood\tok\n"
        );
    }

    #[test]
    fn failed_extraction_never_returns_a_partial_stream() {
        assert!(playable_url(false, "https://video.fbcdn.net/video.mp4\n").is_none());
        assert_eq!(
            playable_url(true, "https://video.fbcdn.net/video.mp4\n"),
            Some("https://video.fbcdn.net/video.mp4")
        );
        assert!(playable_url(true, "https://video.fbcdn.net/ bad\n").is_none());
        assert!(playable_url(true, "https://one/video\nhttps://two/audio\n").is_none());
    }

    #[test]
    fn session_file_is_private_and_removed_on_drop() {
        let file = CookieFile::create(&std::env::temp_dir(), "cookies").unwrap();
        let path = file.0.clone();
        assert!(fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn stops_a_video_helper_that_never_finishes() {
        #[cfg(windows)]
        let mut command = {
            let mut command = Command::new("powershell.exe");
            command.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 10",
            ]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = Command::new("sh");
            command.args(["-c", "exec sleep 10"]);
            command
        };
        let start = std::time::Instant::now();
        assert!(run_helper(&mut command, Duration::from_millis(50))
            .unwrap_err()
            .contains("timed out"));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn captures_output_without_losing_a_failed_exit_status() {
        #[cfg(windows)]
        let mut command = {
            let mut command = Command::new("cmd.exe");
            command.args([
                "/D",
                "/C",
                "echo https://video.fbcdn.net/video.mp4& exit /b 1",
            ]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = Command::new("sh");
            command.args(["-c", "echo https://video.fbcdn.net/video.mp4; exit 1"]);
            command
        };
        let output = run_helper(&mut command, Duration::from_secs(5)).unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("https://video.fbcdn.net/video.mp4")
        );
    }
}
