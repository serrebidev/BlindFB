//! Facebook's "Someone's trying to log in. Let us know if it's you."
//! notification. Its page (`/afad/?approval_id=…`) shows the device, place
//! and time with two answers; BlindFB reads it in its own tab and presses the
//! answer the user picks.

use crate::Fb;
use patois::t;

/// The backend tab the request stays open in between reading and answering.
pub const PAGE: &str = "login";

const SCRIPT: &str = include_str!("login_approval.js");

/// A notification target that is a login request.
pub fn is_request(target: &str) -> bool {
    target.starts_with("/afad/")
        || target.contains("facebook.com/afad/")
        || target.contains("notif_t=approve_from_another_device")
}

/// What the request page says, and Facebook's own answer labels
/// (empty once the request has expired or was answered).
#[derive(Debug, PartialEq)]
pub struct Request {
    pub text: String,
    pub choices: Vec<String>,
    pub answered: bool,
}

fn script(choice: Option<&str>) -> String {
    let choice = serde_json::to_string(&choice).unwrap_or_else(|_| "null".to_owned());
    format!("{}({choice})", SCRIPT.trim_end())
}

/// Open the request in its tab and read it. Returns the raw page answer for [`parse`].
pub fn read(fb: &Fb, target: &str) -> Result<String, String> {
    let url = if target.starts_with('/') {
        format!("https://www.facebook.com{target}")
    } else {
        target.to_owned()
    };
    fb.run(&["page", PAGE, "open", &url])?;
    fb.run(&["page", PAGE, "eval", &script(None)])
}

/// Press the answer labelled `choice` on the open request, then close its tab.
pub fn answer(fb: &Fb, choice: &str) -> Result<String, String> {
    let result = fb.run(&["page", PAGE, "eval", &script(Some(choice))]);
    let _ = fb.run(&["page", PAGE, "close"]);
    result
}

/// True when an answer label reads as denying the login: it says
/// "not me" or uses the word "No" (case-insensitive). Facebook returns the
/// answers in DOM order with no semantics, so the deny answer must be
/// recognised by its wording, never by its position.
pub fn is_deny_choice(label: &str) -> bool {
    let lower = label.to_lowercase();
    if lower.contains("not me") {
        return true;
    }
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word == "no")
}

/// Index of the answer to pre-select in the approval dialog: the deny
/// answer ([`is_deny_choice`]), so a blind user who just presses Enter
/// sends the safe answer even if Facebook reorders the buttons or adds
/// another one. Falls back to the last choice only when no choice reads
/// as a denial. `None` when there are no choices.
pub fn default_choice_index(choices: &[String]) -> Option<usize> {
    if choices.is_empty() {
        return None;
    }
    choices
        .iter()
        .position(|choice| is_deny_choice(choice))
        .or(Some(choices.len() - 1))
}

pub fn parse(output: &str) -> Result<Request, String> {
    let value: serde_json::Value = serde_json::from_str(output.trim())
        .map_err(|_| t("Facebook's login request page could not be read."))?;
    if value.get("err").is_some() {
        return Err(t(
            "The answer button is gone from Facebook's login request. Open the notification again.",
        ));
    }
    let strings = |key: &str| -> Vec<String> {
        value[key]
            .as_array()
            .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default()
    };
    Ok(Request {
        text: strings("lines").join("\n"),
        choices: strings("choices"),
        answered: value["answered"].as_bool().unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_login_requests() {
        assert!(is_request("/afad/?approval_id=1&notif_t=approve_from_another_device&ref=notif"));
        assert!(is_request("https://www.facebook.com/afad/?approval_id=1"));
        assert!(!is_request("/groups/x/?multi_permalinks=1&notif_t=group_activity"));
    }

    #[test]
    fn reads_the_request_and_its_answers() {
        let raw = r#"{"lines":["Brandon, is this you trying to log in?","Login attempt from Windows","Maple Ridge, BC, Canada"],"choices":["Yes, it’s me","No, it’s not me"]}"#;
        let request = parse(raw).unwrap();
        assert_eq!(request.choices, ["Yes, it’s me", "No, it’s not me"]);
        assert!(request.text.contains("Maple Ridge"));
        assert!(!request.answered);
        assert!(parse(r#"{"err":"answer not found"}"#).is_err());
        assert!(parse("not json").is_err());
    }

    #[test]
    fn deny_choice_is_recognised_by_wording_not_position() {
        assert!(is_deny_choice("No, it’s not me"));
        assert!(is_deny_choice("No, it's not me"));
        assert!(is_deny_choice("no"));
        assert!(is_deny_choice("This was not me"));
        assert!(!is_deny_choice("Yes, it’s me"));
        assert!(!is_deny_choice("Yes, it's me"));
        assert!(!is_deny_choice("Report"));
    }

    #[test]
    fn default_choice_is_the_deny_answer_wherever_it_sits() {
        let choices = |labels: &[&str]| labels.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // The usual order: deny happens to be last.
        assert_eq!(
            default_choice_index(&choices(&["Yes, it’s me", "No, it’s not me"])),
            Some(1)
        );
        // Reordered: the old "pick the last" rule would pre-select "Yes".
        assert_eq!(
            default_choice_index(&choices(&["No, it’s not me", "Yes, it’s me"])),
            Some(0)
        );
        // An extra button after the deny answer: the old rule would
        // pre-select that button instead.
        assert_eq!(
            default_choice_index(&choices(&["Yes, it’s me", "No, it’s not me", "Report"])),
            Some(1)
        );
        // Case does not matter.
        assert_eq!(
            default_choice_index(&choices(&["YES, IT'S ME", "NO, IT'S NOT ME"])),
            Some(1)
        );
    }

    #[test]
    fn default_choice_falls_back_to_last_only_without_a_deny_answer() {
        let choices = vec!["Yes, it’s me".to_string(), "Report".to_string()];
        assert_eq!(default_choice_index(&choices), Some(1));
        assert_eq!(default_choice_index(&[]), None);
    }

    #[test]
    fn script_passes_the_answer_as_a_json_string() {
        assert!(script(None).ends_with("})(null)"));
        assert!(script(Some("It's \"me\"")).ends_with(r#"})("It's \"me\"")"#));
    }
}
