//! Preferences shared by all spoken alerts.
use std::fs;
#[cfg(any(windows, test))]
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::backend::data_dir;
use patois::t;

const FILE: &str = "speech-settings.txt";

/// The exit code the Windows speech script ends with when the configured
/// voice is not installed in that PowerShell host's SAPI view, so the
/// caller can retry through the other Windows view (issue #93) instead
/// of the alert silently being spoken by the system default voice.
pub const VOICE_MISSING_EXIT_CODE: i32 = 3;

#[derive(Debug, PartialEq, Eq)]
pub struct SpeechSettings {
    pub voice: String,
    pub rate: i32,
    pub volume: i32,
    pub pitch: i32,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        Self {
            voice: String::new(),
            rate: 0,
            volume: 100,
            pitch: 0,
        }
    }
}

fn parse_settings(text: &str) -> SpeechSettings {
    let mut settings = SpeechSettings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "voice" if !value.chars().any(char::is_control) => settings.voice = value.to_owned(),
            "rate" => settings.rate = value.parse().unwrap_or(0).clamp(-10, 10),
            "volume" => settings.volume = value.parse().unwrap_or(100).clamp(0, 100),
            "pitch" => settings.pitch = value.parse().unwrap_or(0).clamp(-10, 10),
            _ => {}
        }
    }
    settings
}

fn format_settings(settings: &SpeechSettings) -> String {
    format!(
        "voice={}\nrate={}\nvolume={}\npitch={}\n",
        settings.voice.replace(char::is_control, ""),
        settings.rate.clamp(-10, 10),
        settings.volume.clamp(0, 100),
        settings.pitch.clamp(-10, 10)
    )
}

pub fn load() -> SpeechSettings {
    data_dir()
        .and_then(|dir| fs::read_to_string(dir.join(FILE)).ok())
        .map(|text| parse_settings(&text))
        .unwrap_or_default()
}

pub fn save(settings: &SpeechSettings) -> Result<(), String> {
    let dir = data_dir().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(dir.join(FILE), format_settings(settings)))
        .map_err(|e| crate::tf!("could not save the setting: {error}", error = e))
}

pub fn rate_to_wpm(rate: i32) -> i32 {
    (175 + i64::from(rate) * 15).clamp(50, 400) as i32
}

pub fn spd_rate(rate: i32) -> i32 {
    rate * 10
}

pub fn spd_pitch(pitch: i32) -> i32 {
    pitch * 10
}

pub fn spd_volume(volume: i32) -> i32 {
    volume * 2 - 100
}

/// A missing speech tool should never prevent opening Settings.
pub fn voices() -> Vec<String> {
    platform_voices()
}

#[cfg(windows)]
fn platform_voices() -> Vec<String> {
    // A process only sees the SAPI5 voices registered in its own
    // architecture's registry view: a 64-bit BlindFB enumerating through
    // its own PowerShell never lists 32-bit voices such as GVZ Gül
    // (issue #93). Ask every SAPI host and merge, keeping both
    // architectures' voices.
    let mut merged = Vec::new();
    for host in sapi_hosts() {
        merged = merge_voice_names(merged, enumerate_sapi(&host));
    }
    merged
}

#[cfg(target_os = "macos")]
fn platform_voices() -> Vec<String> {
    let Ok(output) = Command::new("say").args(["-v", "?"]).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(say_name)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_voices() -> Vec<String> {
    let Ok(output) = Command::new("spd-say")
        .env("LC_ALL", "C")
        .arg("-L")
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        return Vec::new();
    };
    text.lines()
        .skip(1)
        .filter_map(spd_name)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Append one SAPI view's voice names to the merged list, in order and
/// without duplicates: a voice registered in both views is one voice.
#[cfg(any(windows, test))]
fn merge_voice_names(mut merged: Vec<String>, view: Vec<String>) -> Vec<String> {
    for name in view {
        if !merged.contains(&name) {
            merged.push(name);
        }
    }
    merged
}

/// The index of the SAPI view that should speak with `voice`: the first
/// view containing it, or the process's own view (0) when no view does,
/// so the missing voice is reported from the default host instead of
/// being chased into a view that also lacks it.
#[cfg(any(windows, test))]
fn host_for_voice(voice: &str, views: &[Vec<String>]) -> usize {
    if !voice.is_empty() {
        for (index, names) in views.iter().enumerate() {
            if names.iter().any(|name| name == voice) {
                return index;
            }
        }
    }
    0
}

#[cfg(any(windows, test))]
fn view_powershell_path(windir: &Path, view: &str) -> PathBuf {
    windir
        .join(view)
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// The other architecture's PowerShell: SysWOW64 for a 64-bit process,
/// Sysnative for a 32-bit one.
#[cfg(any(windows, test))]
fn other_view_powershell(windir: &Path) -> PathBuf {
    #[cfg(target_pointer_width = "64")]
    {
        view_powershell_path(windir, "SysWOW64")
    }
    #[cfg(target_pointer_width = "32")]
    {
        view_powershell_path(windir, "Sysnative")
    }
}

/// The PowerShell hosts whose SAPI views this process can use: its own
/// architecture's host first, then the other Windows view's host when it
/// exists (issue #93).
#[cfg(windows)]
pub fn sapi_hosts() -> Vec<PathBuf> {
    let mut hosts = vec![PathBuf::from("powershell.exe")];
    if let Some(windir) = std::env::var_os("WINDIR") {
        let other = other_view_powershell(&PathBuf::from(windir));
        if other.is_file() {
            hosts.push(other);
        }
    }
    hosts
}

#[cfg(windows)]
const ENUMERATE_SCRIPT: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8;
    Add-Type -AssemblyName System.Speech;
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer;
    $synth.GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }";

/// The voices one PowerShell host's SAPI view can see.
#[cfg(windows)]
fn enumerate_sapi(host: &Path) -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(output) = Command::new(host)
        .args(["-NoProfile", "-NonInteractive", "-Command", ENUMERATE_SCRIPT])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The SAPI host that should speak with `voice`: the first host whose
/// view contains it, so a 32-bit voice is spoken by the 32-bit host and
/// a 64-bit voice by the 64-bit host (issue #93). The process's own host
/// when no voice is configured or no view contains it; the speech script
/// then reports the voice missing instead of silently using the default.
#[cfg(windows)]
pub fn sapi_host_for_voice(voice: &str) -> PathBuf {
    let hosts = sapi_hosts();
    if voice.is_empty() || hosts.len() == 1 {
        return hosts[0].clone();
    }
    let views: Vec<Vec<String>> = hosts.iter().map(|host| enumerate_sapi(host)).collect();
    hosts[host_for_voice(voice, &views)].clone()
}

// Voice names can contain spaces. Strip the trailing locale and sample.
#[cfg(any(target_os = "macos", test))]
fn say_name(line: &str) -> Option<&str> {
    let columns = line.split_once('#')?.0.trim();
    Some(columns.rsplit_once(char::is_whitespace)?.0.trim())
}

// spd-say -L prints NAME LANGUAGE VARIANT.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn spd_name(line: &str) -> Option<&str> {
    let columns = line.trim().rsplit_once(char::is_whitespace)?.0.trim_end();
    Some(columns.rsplit_once(char::is_whitespace)?.0.trim_end())
}

/// The alert travels in the environment, never as PowerShell or SSML.
pub fn windows_script(sound: bool, settings: &SpeechSettings) -> String {
    let mut script = String::new();
    if sound {
        script.push_str(
            r#"(New-Object Media.SoundPlayer "$env:windir\Media\Windows Notify Messaging.wav").PlaySync();"#,
        );
    }
    // Sound-only alerts leave BLINDFB_ALERT empty.
    script.push_str(
        "if ($env:BLINDFB_ALERT) {
            Add-Type -AssemblyName System.Speech;
            $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer;",
    );
    if !settings.voice.is_empty() {
        // PowerShell also recognizes curly quotes as string delimiters.
        let voice = settings.voice.replace(['\'', '‘', '’', '‚', '‛'], "''");
        // A voice this host's SAPI view does not contain (a 32-bit voice
        // asked of the 64-bit host, issue #93) must not silently fall
        // back to the system default: end with the missing-voice code so
        // the caller can retry through the other Windows view.
        script.push_str(&format!(
            "try {{ $synth.SelectVoice('{voice}') }} catch {{ exit {VOICE_MISSING_EXIT_CODE} }};"
        ));
    }
    script.push_str(&format!(
        "$synth.Rate = {}; $synth.Volume = {};",
        settings.rate, settings.volume
    ));
    if settings.pitch == 0 {
        script.push_str("$synth.Speak($env:BLINDFB_ALERT)");
    } else {
        script.push_str(&format!(
            r#"$prompt = New-Object System.Speech.Synthesis.PromptBuilder;
$prompt.AppendSsmlMarkup("<prosody pitch='{:+}st'>");
$prompt.AppendText($env:BLINDFB_ALERT);
$prompt.AppendSsmlMarkup("</prosody>");
$synth.Speak($prompt)"#,
            settings.pitch
        ));
    }
    script.push('}');
    script
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let settings = SpeechSettings {
            voice: "A Voice = English".into(),
            rate: -4,
            volume: 73,
            pitch: 3,
        };
        assert_eq!(parse_settings(&format_settings(&settings)), settings);
    }

    #[test]
    fn clamp_on_read_and_write() {
        let settings = SpeechSettings {
            rate: 11,
            volume: -1,
            pitch: -12,
            ..Default::default()
        };
        assert_eq!(
            format_settings(&settings),
            "voice=\nrate=10\nvolume=0\npitch=-10\n"
        );
        assert_eq!(
            parse_settings("rate=-20\nvolume=101\npitch=22"),
            SpeechSettings {
                rate: -10,
                volume: 100,
                pitch: 10,
                ..Default::default()
            }
        );
    }

    #[test]
    fn corrupt_settings_fall_back_to_defaults() {
        assert_eq!(
            parse_settings("junk\nvoice=bad\0name\nrate=fast\nvolume=\npitch=?"),
            SpeechSettings::default()
        );
    }

    #[test]
    fn platform_ranges() {
        assert_eq!([-10, 0, 10, 20].map(rate_to_wpm), [50, 175, 325, 400]);
        assert_eq!([-10, 0, 10].map(spd_rate), [-100, 0, 100]);
        assert_eq!([-10, 0, 10].map(spd_pitch), [-100, 0, 100]);
        assert_eq!([0, 50, 100].map(spd_volume), [-100, 0, 100]);
    }

    #[test]
    fn voice_names_keep_spaces() {
        assert_eq!(
            say_name("Eddy (English)    en_US   # Hello"),
            Some("Eddy (English)")
        );
        assert_eq!(
            spd_name("  English US     en-US    none"),
            Some("English US")
        );
    }

    #[test]
    fn merged_voice_lists_keep_both_views_without_duplicates() {
        let native = vec!["Anna Ziro".to_owned(), "David".to_owned()];
        let wow64 = vec!["David".to_owned(), "GVZ Gül".to_owned()];
        assert_eq!(
            merge_voice_names(native, wow64),
            ["Anna Ziro", "David", "GVZ Gül"]
        );
        assert!(merge_voice_names(Vec::new(), Vec::new()).is_empty());
        assert_eq!(merge_voice_names(Vec::new(), vec!["A".to_owned()]), ["A"]);
    }

    #[test]
    fn voice_host_is_the_view_that_has_the_voice() {
        let views = vec![
            vec!["Anna Ziro".to_owned()],
            vec!["GVZ Gül".to_owned(), "Anna Ziro".to_owned()],
        ];
        assert_eq!(host_for_voice("GVZ Gül", &views), 1);
        assert_eq!(host_for_voice("Anna Ziro", &views), 0);
        assert_eq!(host_for_voice("Not Installed", &views), 0);
        assert_eq!(host_for_voice("", &views), 0);
    }

    #[test]
    fn other_view_powershell_lives_under_the_windows_folder() {
        let path = view_powershell_path(Path::new("C:\\Windows"), "SysWOW64");
        let parts: Vec<String> = path
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        assert_eq!(parts.last().map(String::as_str), Some("powershell.exe"));
        assert!(parts.iter().any(|part| part == "SysWOW64"));
        assert!(parts.iter().any(|part| part == "WindowsPowerShell"));
        let other = other_view_powershell(Path::new("C:\\Windows"));
        assert_eq!(
            other.file_name().and_then(|name| name.to_str()),
            Some("powershell.exe")
        );
    }

    #[test]
    fn default_speech_uses_plain_text() {
        let script = windows_script(false, &SpeechSettings::default());
        assert!(!script.contains("SelectVoice"));
        assert!(!script.contains("prosody"));
        assert!(!script.contains("exit"));
        assert!(script.contains("$synth.Speak($env:BLINDFB_ALERT)"));
    }

    #[test]
    fn custom_voice_and_pitch() {
        let mut settings = SpeechSettings {
            voice: "O'Brien".into(),
            rate: 4,
            volume: 60,
            pitch: 2,
        };
        let script = windows_script(true, &settings);
        assert!(script.contains("PlaySync()"));
        assert!(script.contains("SelectVoice('O''Brien')"));
        // A voice missing from this host's view exits with the
        // missing-voice code instead of silently using the default.
        assert!(script.contains(&format!("catch {{ exit {VOICE_MISSING_EXIT_CODE} }}")));
        assert!(script.contains("$synth.Rate = 4; $synth.Volume = 60;"));
        assert!(script.contains("pitch='+2st'"));
        assert!(script.contains("AppendText($env:BLINDFB_ALERT)"));
        settings.pitch = -3;
        assert!(windows_script(false, &settings).contains("pitch='-3st'"));
    }
}
