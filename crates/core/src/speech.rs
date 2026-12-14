//! Preferences shared by all spoken alerts.
use std::fs;
use std::process::Command;

use crate::backend::data_dir;
use patois::t;

const FILE: &str = "speech-settings.txt";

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
    #[cfg(windows)]
    let output = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8;
            Add-Type -AssemblyName System.Speech;
            $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer;
            $synth.GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }";
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    };
    #[cfg(target_os = "macos")]
    let output = Command::new("say").args(["-v", "?"]).output();
    #[cfg(all(unix, not(target_os = "macos")))]
    let output = Command::new("spd-say")
        .env("LC_ALL", "C")
        .arg("-L")
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        return Vec::new();
    };
    #[cfg(windows)]
    let names = text.lines().map(str::trim);
    #[cfg(target_os = "macos")]
    let names = text.lines().filter_map(say_name);
    #[cfg(all(unix, not(target_os = "macos")))]
    let names = text.lines().skip(1).filter_map(spd_name);
    names
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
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
        script.push_str(&format!(
            "try {{ $synth.SelectVoice('{voice}') }} catch {{}};"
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
    fn default_speech_uses_plain_text() {
        let script = windows_script(false, &SpeechSettings::default());
        assert!(!script.contains("SelectVoice"));
        assert!(!script.contains("prosody"));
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
        assert!(script.contains("$synth.Rate = 4; $synth.Volume = 60;"));
        assert!(script.contains("pitch='+2st'"));
        assert!(script.contains("AppendText($env:BLINDFB_ALERT)"));
        settings.pitch = -3;
        assert!(windows_script(false, &settings).contains("pitch='-3st'"));
    }
}
