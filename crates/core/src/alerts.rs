//! Voice and sound alerts for new notifications and unread chats. Both start
//! off; each is remembered across restarts. Spoken text never reaches the log.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

use patois::t;

use crate::backend::data_dir;
use crate::fb::{chat_preview_status, parse_notifications, parse_records};
use crate::{ntf, speech, tf};

/// Speech and sound are one at a time, so two alerts never talk over each other.
static PLAYING: Mutex<()> = Mutex::new(());
/// Each alert stays short: the next one may be waiting behind it.
const MOST_CHARS: usize = 200;
const MOST_ITEMS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Voice,
    Sound,
    /// A list finished loading, spoken (issue #17).
    ListVoice,
    /// A list finished loading, chimed (issue #17).
    ListSound,
    /// A post and its comments finished loading in the reader, spoken (#40).
    PostVoice,
    /// A post and its comments finished loading in the reader, chimed (#40).
    PostSound,
    /// The chats list finished loading, spoken (#43). Separate from the
    /// list alerts: Chats is prefetched and cached, so the foreground load
    /// those announce usually never happens for it.
    ChatVoice,
    /// The chats list finished loading, chimed (#43).
    ChatSound,
    /// The notifications list finished loading, spoken (#46). Separate
    /// from the list alerts for the same reason as the chat ones:
    /// Notifications is prefetched and cached.
    NotifVoice,
    /// The notifications list finished loading, chimed (#46).
    NotifSound,
}

fn marker_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Voice => "alerts-voice-on",
        Kind::Sound => "alerts-sound-on",
        Kind::ListVoice => "alerts-list-voice-on",
        Kind::ListSound => "alerts-list-sound-on",
        Kind::PostVoice => "alerts-post-voice-on",
        Kind::PostSound => "alerts-post-sound-on",
        Kind::ChatVoice => "alerts-chat-voice-on",
        Kind::ChatSound => "alerts-chat-sound-on",
        Kind::NotifVoice => "alerts-notif-voice-on",
        Kind::NotifSound => "alerts-notif-sound-on",
    }
}

fn marker(kind: Kind) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(marker_name(kind)))
}

pub fn enabled(kind: Kind) -> bool {
    marker(kind).is_some_and(|path| path.is_file())
}

pub fn any_enabled() -> bool {
    enabled(Kind::Voice) || enabled(Kind::Sound)
}

pub fn any_list_enabled() -> bool {
    enabled(Kind::ListVoice) || enabled(Kind::ListSound)
}

pub fn any_post_enabled() -> bool {
    enabled(Kind::PostVoice) || enabled(Kind::PostSound)
}

pub fn any_chat_enabled() -> bool {
    enabled(Kind::ChatVoice) || enabled(Kind::ChatSound)
}

pub fn any_notif_enabled() -> bool {
    enabled(Kind::NotifVoice) || enabled(Kind::NotifSound)
}

/// The words for a post whose comments just finished loading in the reader:
/// the post itself and the comments are two facts Michal asked to hear
/// (#40), and an incomplete load says so instead of sounding finished.
pub fn post_loaded(comments: usize, incomplete: bool) -> String {
    let loaded = ntf!("{n} comment loaded.", "{n} comments loaded.", comments);
    if incomplete {
        format!(
            "{} {} {}",
            t("Post loaded."),
            loaded,
            t("Facebook did not load every comment.")
        )
    } else {
        format!("{} {}", t("Post loaded."), loaded)
    }
}

/// The words for a list that just finished loading: its name and how much
/// arrived, so nobody has to poll the status bar to know it is ready (#17).
pub fn loaded(title: &str, total: usize, added: usize, append: bool) -> String {
    if append {
        // Two whole sentences, each with its own count.
        let fresh = ntf!(
            "{view}: {n} new item loaded.",
            "{view}: {n} new items loaded.",
            added,
            view = title
        );
        let all = ntf!("{n} item total.", "{n} items total.", total);
        format!("{fresh} {all}")
    } else if total == 0 {
        tf!("{view}: no items to show.", view = title)
    } else {
        ntf!("{view} loaded. {n} item.", "{view} loaded. {n} items.", total, view = title)
    }
}

pub fn set_enabled(kind: Kind, on: bool) -> Result<(), String> {
    let path = marker(kind).ok_or_else(|| t("could not find BlindFB's data folder"))?;
    if on {
        let dir = path.parent().ok_or_else(|| t("could not find BlindFB's data folder"))?;
        std::fs::create_dir_all(dir)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
        std::fs::write(&path, "")
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    } else if path.is_file() {
        std::fs::remove_file(&path)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    Ok(())
}

/// What has already been seen from one source. The first reading only takes
/// note of what is there, so turning alerts on never reads out a backlog.
#[derive(Default)]
pub struct Watch {
    seen: HashSet<String>,
    ready: bool,
}

impl Watch {
    /// Takes `(identity, text)` pairs; returns the text of the ones not seen before.
    pub fn check(&mut self, items: Vec<(String, String)>) -> Vec<String> {
        let first = !std::mem::replace(&mut self.ready, true);
        let fresh: Vec<String> = items
            .into_iter()
            .filter(|(key, _)| self.seen.insert(key.clone()))
            .map(|(_, text)| text)
            .collect();
        if first { Vec::new() } else { fresh }
    }
}

/// Unread notifications. The time is left out of the identity: "2m" becomes "3m".
pub fn notifications(output: &str) -> Result<Vec<(String, String)>, String> {
    Ok(parse_notifications(output)?
        .iter()
        .filter(|record| record.field(1) == "!")
        .map(|record| {
            (format!("{}\t{}", record.field(3), record.field(2)), record.field(2).to_owned())
        })
        .collect())
}

/// Unread chats. Their identity holds the last message, so another message alerts again.
pub fn chats(output: &str) -> Vec<(String, String)> {
    parse_records(output)
        .iter()
        .filter(|record| record.fields.len() >= 5 && record.field(1).contains('!'))
        .map(|record| {
            let (text, _) = chat_preview_status(record);
            let chat = record.refr().unwrap_or_else(|| record.field(3));
            (format!("{chat}\t{text}"), format!("{}: {text}", record.field(3)))
        })
        .collect()
}

/// The words to say for some new items. The fixed start also means the text
/// can never be taken for a command-line option by a speech program.
pub fn spoken(new: &[String]) -> String {
    let shown: Vec<String> =
        new.iter().take(MOST_ITEMS).map(|text| text.chars().take(MOST_CHARS).collect()).collect();
    let more = new.len().saturating_sub(MOST_ITEMS);
    // The "Facebook: " start stays untranslated: whatever the language, the
    // text never starts with "-".
    let words = format!("Facebook: {}.", shown.join(". "));
    if more > 0 {
        format!("{words} {}", ntf!("And {n} more.", "And {n} more.", more))
    } else {
        words
    }
}

/// Play the sound and say the words, on their own thread. A system without the
/// tools stays silent: an alert must never get in the way of using the app.
pub fn play(sound: bool, voice: Option<String>) {
    std::thread::spawn(move || {
        let _turn = PLAYING.lock();
        run(sound, voice.as_deref());
    });
}

#[cfg(windows)]
fn run(sound: bool, voice: Option<&str>) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let settings = speech::load();
    let hosts = speech::sapi_hosts();
    // Speak through the host whose SAPI view holds the configured voice,
    // so a 32-bit voice is spoken by the 32-bit host (issue #93).
    // Finding it starts PowerShell, so a sound on its own does not wait for that.
    let host = match voice {
        Some(_) => speech::sapi_host_for_voice(&settings.voice),
        None => hosts[0].clone(),
    };
    // The script's exit code: the missing-voice code, another code, or
    // None when the host could not be run at all.
    let speak = |host: &PathBuf, sound: bool| -> Option<i32> {
        let script = speech::windows_script(sound, &settings);
        Command::new(host)
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .env("BLINDFB_ALERT", voice.unwrap_or(""))
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .ok()
            .and_then(|status| status.code())
    };
    if speak(&host, sound) == Some(speech::VOICE_MISSING_EXIT_CODE) {
        // The voice is not in the chosen host's view after all (it was
        // removed, or the views changed since the check): try the other
        // view once, without replaying the sound, and record it in the
        // debug log when no view has the voice, rather than silently
        // speaking with the system default.
        let heard = hosts
            .iter()
            .filter(|other| *other != &host)
            .any(|other| speak(other, false) != Some(speech::VOICE_MISSING_EXIT_CODE));
        if !heard {
            crate::debug::note_failure(&format!(
                "the configured speech voice {} is not installed in either Windows SAPI view",
                settings.voice
            ));
        }
    }
}

#[cfg(target_os = "macos")]
fn run(sound: bool, voice: Option<&str>) {
    if sound {
        let _ = Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").status();
    }
    if let Some(text) = voice {
        let settings = speech::load();
        // say has no volume or pitch flags.
        let mut say = Command::new("say");
        if !settings.voice.is_empty() {
            say.arg("-v").arg(settings.voice);
        }
        let _ = say
            .arg("-r")
            .arg(speech::rate_to_wpm(settings.rate).to_string())
            .arg(text)
            .status();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn run(sound: bool, voice: Option<&str>) {
    if sound {
        let _ = Command::new("canberra-gtk-play").args(["-i", "message-new-instant"]).status();
    }
    if let Some(text) = voice {
        let settings = speech::load();
        // Leave voice selection to Speech Dispatcher.
        let _ = Command::new("spd-say")
            .arg("-r")
            .arg(speech::spd_rate(settings.rate).to_string())
            .arg("-p")
            .arg(speech::spd_pitch(settings.pitch).to_string())
            .arg("-i")
            .arg(speech::spd_volume(settings.volume).to_string())
            .args(["-w", text])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<(String, String)> {
        names.iter().map(|name| ((*name).to_owned(), format!("text {name}"))).collect()
    }

    #[test]
    fn first_reading_is_a_baseline_and_only_new_items_alert() {
        let mut watch = Watch::default();
        assert!(watch.check(items(&["a", "b"])).is_empty());
        assert!(watch.check(items(&["a", "b"])).is_empty());
        assert_eq!(watch.check(items(&["c", "a"])), ["text c"]);
        assert!(watch.check(items(&["c"])).is_empty());
    }

    #[test]
    fn an_empty_first_reading_still_counts_as_the_baseline() {
        let mut watch = Watch::default();
        assert!(watch.check(Vec::new()).is_empty());
        assert_eq!(watch.check(items(&["a"])), ["text a"]);
    }

    #[test]
    fn only_unread_notifications_count_and_time_is_not_identity() {
        let raw = |time: &str| {
            format!(
                r#"{{"rows":[["{time}","!","Ann commented",{{"v":"/a/posts/1"}}],["1h","","Old news",{{"v":"/a/posts/2"}}]]}}"#
            )
        };
        let found = notifications(&raw("2m")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, "Ann commented");
        assert_eq!(found, notifications(&raw("3m")).unwrap());
    }

    #[test]
    fn a_notification_the_backend_could_not_read_is_an_error_not_an_alert() {
        assert!(notifications(r#"{"err":"logged out"}"#).is_err());
    }

    #[test]
    fn only_unread_chats_count_and_a_new_message_alerts_again() {
        let old = "c1\t!\t1m\tBob\thi there\nc2\t\t1h\tSue\tseen already\n";
        let new = "c1\t!\tnow\tBob\tare you there\n";
        let mut watch = Watch::default();
        assert_eq!(chats(old).len(), 1);
        assert_eq!(chats(old)[0].1, "Bob: hi there");
        assert!(watch.check(chats(old)).is_empty());
        assert_eq!(watch.check(chats(new)), ["Bob: are you there"]);
    }

    #[test]
    fn activity_changes_are_silent_and_same_named_chats_are_distinct() {
        let mut watch = Watch::default();
        watch.check(chats("c1\t!\t1m\tSam\thi\tActive now"));
        assert!(watch.check(chats("c1\t!\t2m\tSam\thi\tActive 1m ago")).is_empty());
        assert_eq!(watch.check(chats("c2\t!\t2m\tSam\thi\tActive now")), ["Sam: hi"]);
    }

    #[test]
    fn group_chat_flags_still_count_as_unread() {
        assert_eq!(chats("c1\t!g\t1m\tTeam\thello\n").len(), 1);
    }

    #[test]
    fn a_loaded_list_is_named_with_its_size() {
        assert_eq!(loaded("News feed", 25, 25, false), "News feed loaded. 25 items.");
        assert_eq!(loaded("Chats", 1, 1, false), "Chats loaded. 1 item.");
        assert_eq!(loaded("Friends", 0, 0, false), "Friends: no items to show.");
        assert_eq!(
            loaded("News feed", 30, 5, true),
            "News feed: 5 new items loaded. 30 items total."
        );
        assert_eq!(
            loaded("Chats", 11, 1, true),
            "Chats: 1 new item loaded. 11 items total."
        );
    }

    #[test]
    fn every_alert_kind_has_its_own_marker_file() {
        let kinds = [
            Kind::Voice,
            Kind::Sound,
            Kind::ListVoice,
            Kind::ListSound,
            Kind::PostVoice,
            Kind::PostSound,
            Kind::ChatVoice,
            Kind::ChatSound,
            Kind::NotifVoice,
            Kind::NotifSound,
        ];
        let names: HashSet<&str> = kinds.iter().map(|kind| marker_name(*kind)).collect();
        assert_eq!(names.len(), kinds.len());
        assert_eq!(marker_name(Kind::ChatVoice), "alerts-chat-voice-on");
        assert_eq!(marker_name(Kind::ChatSound), "alerts-chat-sound-on");
        assert_eq!(marker_name(Kind::NotifVoice), "alerts-notif-voice-on");
        assert_eq!(marker_name(Kind::NotifSound), "alerts-notif-sound-on");
    }

    #[test]
    fn a_loaded_post_is_announced_with_its_comment_count() {
        assert_eq!(post_loaded(94, false), "Post loaded. 94 comments loaded.");
        assert_eq!(post_loaded(1, false), "Post loaded. 1 comment loaded.");
        assert_eq!(post_loaded(0, false), "Post loaded. 0 comments loaded.");
        assert_eq!(
            post_loaded(11, true),
            "Post loaded. 11 comments loaded. Facebook did not load every comment."
        );
    }

    #[test]
    fn spoken_text_is_short_and_counts_the_rest() {
        assert_eq!(spoken(&["one".to_owned()]), "Facebook: one.");
        let many: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(spoken(&many), "Facebook: a. b. c. And 2 more.");
        let long = spoken(&["x".repeat(500)]);
        assert!(long.chars().count() < 220);
    }
}
