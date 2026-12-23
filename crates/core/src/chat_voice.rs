//! A Messenger tab owned by one chat window. Keep playback and drafts in the
//! same tab as the encrypted thread so audio stays in Messenger's player.
use crate::{Fb, tf};
use patois::t;
use serde_json::{Value, json};

const SCRIPT: &str = include_str!("chat_voice.js");
const ORIGIN: &str = "https://www.facebook.com";
/// Run in Messenger's call window: its first lines of text (timers left out) and whether
/// someone else can be heard, from a playing media element with a live audio track.
const CALL_STATE: &str = r#"(() => {
    const text = (document.body?.innerText || '').split('\n').map(s => s.trim())
        .filter(s => s && !/^\d{1,2}(?::\d{2}){1,2}$/.test(s)).slice(0, 3).join('. ');
    const connected = [...document.querySelectorAll('audio,video')].some(m => !m.muted
        && m.srcObject?.getAudioTracks?.().some(t => t.readyState === 'live'));
    return {connected, text};
})()"#;
/// Press the call window's own End call button; the window is closed afterwards anyway.
const HANG_UP: &str = r#"(() => {
    const END = /^(end call|leave call|hang up|raccrocher|terminer l['’]appel|quitter l['’]appel|завершить (?:звонок|вызов)|lõpeta kõne|ukončit hovor|ukončiť hovor|kết thúc cuộc gọi|(?:gesprek|oproep) beëindigen|ophangen)$/i;
    const end = [...document.querySelectorAll('button,[role=button]')]
        .find(e => END.test((e.getAttribute('aria-label') || e.innerText || '').trim()));
    end?.click();
    return {clicked: !!end};
})()"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Read(u32),
    Pulse,
    Play,
    StopPlayback,
    Start,
    Stop,
    Discard,
    Send,
    /// Start a call from the thread header; true for video.
    Call(bool),
    Answer,
    Decline,
    HangUp,
    Close,
}

pub struct Session {
    page: String,
    chat: String,
    open: bool,
    microphone: bool,
    /// The target id of Messenger's call window while a call is up.
    call: Option<String>,
    /// Permissions granted for the call, put back to "prompt" when it ends.
    call_permissions: Vec<&'static str>,
}

impl Session {
    pub fn new(id: u64, chat: String) -> Self {
        Self {
            page: format!("chat-{id}"),
            chat,
            open: false,
            microphone: false,
            call: None,
            call_permissions: Vec::new(),
        }
    }

    pub fn run(&mut self, fb: &Fb, action: Action, clip: &str) -> Result<String, String> {
        let response = match action {
            Action::Read(count) => {
                if !self.open && self.open(fb).is_err() {
                    // Name-only and legacy rows retain the ordinary read path.
                    let args = if count >= 1_000_000 {
                        crate::fb::read_all_args(&self.chat)
                    } else {
                        crate::fb::read_args(&self.chat, count)
                    };
                    return fb.run(&args.iter().map(String::as_str).collect::<Vec<_>>());
                }
                self.eval(fb, "read", json!(count), false)
            }
            Action::Pulse => self.eval(fb, "pulse", Value::Null, true).map(|mut value| {
                self.watch_call(fb, &mut value);
                value
            }),
            Action::Play => self.eval(fb, "play", json!(clip), true),
            Action::StopPlayback => self.eval(fb, "stop-playback", Value::Null, false),
            Action::Start => self.start(fb),
            Action::Stop => {
                let response = self.eval(fb, "stop", Value::Null, false);
                self.restore_mic(fb);
                response
            }
            Action::Discard => {
                let response = self.eval(fb, "discard", Value::Null, false);
                self.restore_mic(fb);
                response
            }
            Action::Send => self.eval(fb, "send", Value::Null, true),
            Action::Call(video) => self.start_call(fb, "call", video),
            Action::Answer => match self.eval(fb, "invite", Value::Null, false) {
                Ok(invite) if invite["error"].is_string() => Ok(invite),
                Ok(invite) => self.start_call(fb, "answer", invite["ringing"]["video"] == true),
                Err(error) => Err(error),
            },
            Action::Decline => self.eval(fb, "decline", Value::Null, true),
            Action::HangUp => {
                self.hang_up(fb);
                return Ok(json!({"call": "ended"}).to_string());
            }
            Action::Close => {
                self.hang_up(fb);
                self.close(fb);
                return Ok(String::new());
            }
        };
        if response.is_err() || response.as_ref().is_ok_and(|value| value["error"] == "thread") {
            self.close(fb);
        }
        response.map(|value| value.to_string())
    }

    fn open(&mut self, fb: &Fb) -> Result<(), String> {
        let resolved;
        let spec = if thread_path(&self.chat).is_some() {
            &self.chat
        } else {
            let args = crate::fb::resolve_args(&self.chat);
            resolved = fb.run(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
            resolved.trim()
        };
        let path = thread_path(spec)
            .ok_or_else(|| t("Messenger voice controls require a specific conversation."))?
            .to_owned();
        let result = (|| {
            fb.run(&["page", &self.page, "open", &format!("{ORIGIN}{path}")])?;
            fb.run(&["page", &self.page, "eval", SCRIPT])?;
            let opened = self.eval(fb, "open", json!(path), false)?;
            if let Some(error) = opened["error"].as_str() {
                return Err(message(error));
            }
            Ok(())
        })();
        self.open = result.is_ok();
        if result.is_err() {
            let _ = fb.run(&["page", &self.page, "close"]);
        }
        result
    }

    fn eval(&self, fb: &Fb, action: &str, argument: Value, gesture: bool) -> Result<Value, String> {
        let expression = format!("window.__blindfbChatVoice?.({}, {argument})", json!(action));
        let response = self.cdp(
            fb,
            "Runtime.evaluate",
            json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": true,
                "userGesture": gesture,
            }),
        )?;
        response["result"]["value"]
            .as_object()
            .map(|object| Value::Object(object.clone()))
            .ok_or_else(|| {
                t("Messenger voice controls disconnected. Refresh the chat to reconnect.")
            })
    }

    fn cdp(&self, fb: &Fb, method: &str, params: Value) -> Result<Value, String> {
        let raw = fb.run(&["page", &self.page, "cdp", method, &params.to_string()])?;
        serde_json::from_str(&raw).map_err(|_| {
            t("Messenger returned an unreadable response. Refresh the chat to reconnect.")
        })
    }

    fn start(&mut self, fb: &Fb) -> Result<Value, String> {
        let permission = self.eval(fb, "permission", Value::Null, false)?;
        if permission["error"].is_string() {
            return Ok(permission);
        }
        match permission["permission"].as_str() {
            Some("granted") => {}
            Some("prompt") => {
                self.set_mic(fb, "granted")?;
                self.microphone = true;
            }
            _ => return Ok(json!({"error": "microphone"})),
        }
        let response = self.eval(fb, "start", Value::Null, true);
        if response.is_err() || response.as_ref().is_ok_and(|value| value["error"].is_string()) {
            self.restore_mic(fb);
        }
        response
    }

    /// Start a call ("call") or answer the ringing one ("answer"), then find the call
    /// window Messenger opens from this tab. Microphone, and camera for video, are
    /// granted for the call when the browser would otherwise ask.
    fn start_call(&mut self, fb: &Fb, action: &str, video: bool) -> Result<Value, String> {
        if self.call.is_some() {
            return Ok(json!({"error": "in-call"}));
        }
        let result = (|| {
            let before = self.call_windows(fb)?;
            let names: &[&'static str] =
                if video { &["microphone", "camera"] } else { &["microphone"] };
            for &name in names {
                let permission = self.eval(fb, "permission", json!(name), false)?;
                if permission["error"].is_string() {
                    return Ok(permission);
                }
                match permission["permission"].as_str() {
                    Some("granted") => {}
                    Some("prompt") => {
                        self.set_permission(fb, name, "granted")?;
                        self.call_permissions.push(name);
                    }
                    _ => return Ok(json!({"error": format!("call-{name}")})),
                }
            }
            let response = self.eval(fb, action, json!(video), true)?;
            if response["error"].is_string() {
                return Ok(response);
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(300));
                if let Some(id) = self.call_windows(fb)?.into_iter().find(|id| !before.contains(id))
                {
                    self.call = Some(id);
                    return Ok(json!({"call": "calling"}));
                }
            }
            Ok(json!({"error": "call-window"}))
        })();
        if self.call.is_none() {
            self.restore_call_permissions(fb);
        }
        result
    }

    /// Windows this tab opened: Messenger's call window is a popup of the chat tab.
    fn call_windows(&self, fb: &Fb) -> Result<Vec<String>, String> {
        let info = self.cdp(fb, "Target.getTargetInfo", json!({}))?;
        let me = info["targetInfo"]["targetId"].as_str().unwrap_or_default().to_owned();
        let endpoint = fb.browser_endpoint()?;
        let targets = crate::browsers::cdp_call(&endpoint, "Target.getTargets", &json!({}))?;
        Ok(targets["targetInfos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["type"] == "page" && !me.is_empty() && t["openerId"] == me.as_str())
            .filter_map(|t| t["targetId"].as_str().map(str::to_owned))
            .collect())
    }

    fn call_eval(&self, fb: &Fb, id: &str, script: &str) -> Result<Value, String> {
        let (port, _) = fb.browser_endpoint()?;
        let params = json!({"expression": script, "returnByValue": true, "userGesture": true});
        let page = (port, format!("/devtools/page/{id}"));
        let response = crate::browsers::cdp_call(&page, "Runtime.evaluate", &params)?;
        Ok(response["result"]["value"].clone())
    }

    /// Add the call's state to a pulse: "calling" or "connected" with the call window's
    /// own words, or "ended" once the window is gone.
    fn watch_call(&mut self, fb: &Fb, value: &mut Value) {
        let Some(id) = self.call.clone() else { return };
        match self.call_eval(fb, &id, CALL_STATE) {
            Ok(state) => {
                value["call"] =
                    json!(if state["connected"] == true { "connected" } else { "calling" });
                value["call_text"] = state["text"].clone();
            }
            Err(_) => {
                let gone = fb
                    .browser_endpoint()
                    .and_then(|endpoint| {
                        crate::browsers::cdp_call(&endpoint, "Target.getTargets", &json!({}))
                    })
                    .is_ok_and(|targets| {
                        !targets["targetInfos"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|t| t["targetId"] == id.as_str())
                    });
                if gone {
                    self.call = None;
                    self.restore_call_permissions(fb);
                    value["call"] = json!("ended");
                }
            }
        }
    }

    fn hang_up(&mut self, fb: &Fb) {
        if let Some(id) = self.call.take() {
            if self.call_eval(fb, &id, HANG_UP).is_ok_and(|done| done["clicked"] == true) {
                std::thread::sleep(std::time::Duration::from_millis(800));
            }
            // Closing the call window ends the call even when no End call button was found.
            if let Ok(endpoint) = fb.browser_endpoint() {
                let _ = crate::browsers::cdp_call(
                    &endpoint,
                    "Target.closeTarget",
                    &json!({"targetId": id}),
                );
            }
        }
        self.restore_call_permissions(fb);
    }

    fn restore_call_permissions(&mut self, fb: &Fb) {
        for name in std::mem::take(&mut self.call_permissions) {
            let _ = self.set_permission(fb, name, "prompt");
        }
    }

    fn set_mic(&self, fb: &Fb, setting: &str) -> Result<(), String> {
        self.set_permission(fb, "microphone", setting)
    }

    fn set_permission(&self, fb: &Fb, name: &str, setting: &str) -> Result<(), String> {
        let params = json!({"permission": {"name": name}, "setting": setting, "origin": ORIGIN});
        match self.cdp(fb, "Browser.setPermission", params.clone()) {
            Ok(_) => Ok(()),
            // The tab can expire during a reconnect while our permission override is active.
            Err(error) if setting == "prompt" => {
                let endpoint = fb.browser_endpoint().map_err(|_| error)?;
                crate::browsers::cdp_call(&endpoint, "Browser.setPermission", &params)?;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn restore_mic(&mut self, fb: &Fb) {
        if self.microphone && self.set_mic(fb, "prompt").is_ok() {
            self.microphone = false;
        }
    }

    fn close(&mut self, fb: &Fb) {
        self.restore_mic(fb);
        if self.open {
            let _ = fb.run(&["page", &self.page, "close"]);
            self.open = false;
        }
    }
}

fn thread_path(target: &str) -> Option<&str> {
    let path = target.trim_end_matches('/');
    let id =
        path.strip_prefix("/messages/t/").or_else(|| path.strip_prefix("/messages/e2ee/t/"))?;
    (!id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())).then_some(path)
}

pub fn message(code: &str) -> String {
    match code {
        "thread" => t("Messenger opened a different conversation. Refresh the chat to reconnect."),
        "locked" => t(
            "Messenger is locked. Close this window and use Chat, Unlock encrypted chats, then reopen the chat.",
        ),
        "play" => t("Messenger could not play that voice message."),
        "no-recorder" => t("Messenger's voice recorder is unavailable in this conversation."),
        "recording" => t("Stop or discard the recording before using this control."),
        "microphone" => t(
            "Messenger could not start recording. Check microphone access for your browser in system settings.",
        ),
        "send" => t(
            "Messenger did not confirm the voice message. Check the conversation before retrying.",
        ),
        "no-call" => t("Messenger shows no call button in this conversation."),
        "call-window" => t(
            "Messenger did not open its call window. Try again, or use Open chat in Messenger (web).",
        ),
        "call-microphone" => t(
            "The call needs your microphone. Check microphone access for your browser in system settings.",
        ),
        "call-camera" => t(
            "A video call needs your camera. Check camera access for your browser in system settings.",
        ),
        "in-call" => t("A call is already in progress. Hang up first."),
        "no-invite" => t("No call is ringing."),
        "no-answer" => t(
            "Messenger's Answer button was not found. Use Open chat in Messenger (web) to answer.",
        ),
        _ => tf!("Messenger voice controls reported an error: {error}", error = code),
    }
}

#[cfg(test)]
mod tests {
    use super::thread_path;

    #[test]
    fn only_specific_messenger_threads_can_open_voice_controls() {
        assert_eq!(thread_path("/messages/t/123/"), Some("/messages/t/123"));
        assert_eq!(thread_path("/messages/e2ee/t/123"), Some("/messages/e2ee/t/123"));
        for target in
            ["/messages/t/", "/messages/t/123?x=1", "/messages/t/../123", "//elsewhere.test"]
        {
            assert_eq!(thread_path(target), None);
        }
    }
}
