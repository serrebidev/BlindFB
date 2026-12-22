//! Manage a group or a Page through Facebook's own admin screens: member
//! roles (make or remove admins and moderators, remove, mute or block
//! members), member requests, pending posts, reported content, rules,
//! settings, and the people with access to a Page. BlindFB reads the screen
//! in its own backend tab and presses the user's picks there one step at a
//! time, so the page stays live between steps and every label is Facebook's
//! own, in any language.

use crate::post_menu::Choice;
use crate::{Fb, tf};
use patois::t;

/// The backend tab a manage session stays open in.
pub const PAGE: &str = "manage";

const SCRIPT: &str = include_str!("manage.js");

/// Reads the Page id behind a Page profile; Business Suite names Pages by it.
const PAGE_ID: &str = r#"(()=>{const m=/"delegate_page_id":"(\d+)"/.exec(document.documentElement.innerHTML);return m?m[1]:''})()"#;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Press(String),
    /// Press the first control whose label holds this whole word or name.
    Find(String),
    Type {
        text: String,
        field: String,
    },
    Scroll,
}

/// What a manage job does in the backend tab.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Open an admin screen and read it.
    Open(String),
    /// Open a group's member list and that member's own actions menu.
    Member { group: String, name: String },
    /// Open the people with access to the Page at this profile address.
    PageAccess(String),
    /// Apply steps to the screen already open.
    Apply(Vec<Step>),
}

fn script(steps: &[Step]) -> String {
    let steps: Vec<serde_json::Value> = steps
        .iter()
        .map(|step| match step {
            Step::Press(label) => serde_json::json!(["press", label]),
            Step::Find(text) => serde_json::json!(["find", text]),
            Step::Type { text, field } => serde_json::json!(["type", text, field]),
            Step::Scroll => serde_json::json!(["scroll"]),
        })
        .collect();
    format!("{}({})", SCRIPT.trim_end(), serde_json::Value::Array(steps))
}

fn open(fb: &Fb, url: &str, steps: &[Step]) -> Result<String, String> {
    fb.run(&["page", PAGE, "open", url])?;
    fb.run(&["page", PAGE, "eval", &script(steps)])
}

/// A group's member list address.
pub fn members_url(group: &str) -> String {
    format!("{}/members/", crate::fb::web_url(group).trim_end_matches('/'))
}

/// Run a request; the answer is the raw page reply for [`parse`].
pub fn run(fb: &Fb, request: &Request) -> Result<String, String> {
    match request {
        Request::Open(url) => open(fb, url, &[]),
        Request::Member { group, name } => {
            open(fb, &members_url(group), &[Step::Find(name.clone())])
        }
        Request::PageAccess(page) => {
            fb.run(&["page", PAGE, "open", &crate::fb::web_url(page)])?;
            let id = fb.run(&["page", PAGE, "eval", PAGE_ID])?;
            let id = id.trim();
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                return Err(t(
                    "Facebook shows no Page ID here, so the Page's access settings cannot open. You may not manage this Page.",
                ));
            }
            open(fb, &format!("https://www.facebook.com/latest/settings/?asset_id={id}"), &[])
        }
        Request::Apply(steps) => fb.run(&["page", PAGE, "eval", &script(steps)]),
    }
}

/// Close the manage tab.
pub fn close_args() -> Vec<String> {
    vec!["page".to_owned(), PAGE.to_owned(), "close".to_owned()]
}

/// What the admin screen shows now.
#[derive(Debug, Default, PartialEq)]
pub struct Screen {
    /// The last press closed the menu or dialog it was made in: that finished it.
    pub done: bool,
    /// The label pressed last.
    pub last: String,
    /// A menu or dialog is open over the page.
    pub layer: bool,
    pub title: String,
    pub text: Vec<String>,
    pub choices: Vec<Choice>,
    /// Text fields, by label (empty when Facebook gives none).
    pub fields: Vec<String>,
    /// The screen's own sections: (label, address).
    pub links: Vec<(String, String)>,
    pub notes: Vec<String>,
}

pub fn parse(output: &str) -> Result<Screen, String> {
    let value: serde_json::Value = serde_json::from_str(output.trim())
        .map_err(|_| t("Facebook's admin screen could not be read."))?;
    if let Some(error) = value["err"].as_str() {
        return Err(crate::page_errors::script_message(error));
    }
    let strings = |key: &str| -> Vec<String> {
        value[key]
            .as_array()
            .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default()
    };
    let pairs = |key: &str| -> Vec<Vec<serde_json::Value>> {
        value[key]
            .as_array()
            .map(|items| items.iter().filter_map(|v| v.as_array().cloned()).collect())
            .unwrap_or_default()
    };
    let text = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_str()).unwrap_or("").to_owned();
    Ok(Screen {
        done: value["done"].as_bool().unwrap_or(false),
        last: text(value.get("last")),
        layer: value["kind"].as_str().is_some_and(|kind| kind != "main"),
        title: text(value.get("title")),
        text: strings("text"),
        choices: pairs("options")
            .into_iter()
            .map(|o| Choice {
                label: text(o.first()),
                detail: text(o.get(1)),
                on: o.get(2).and_then(|v| v.as_bool()).unwrap_or(false),
            })
            .filter(|choice| !choice.label.is_empty())
            .collect(),
        fields: strings("fields"),
        links: pairs("links")
            .into_iter()
            .map(|l| (text(l.first()), text(l.get(1))))
            .filter(|(label, url)| !label.is_empty() && url.starts_with("https://"))
            .collect(),
        notes: strings("notes"),
    })
}

/// What picking one entry of the list does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Press(String),
    /// Ask for text, then type it into this field.
    Type(String),
    Scroll,
    Open(String),
}

/// The list the user picks from, with what each entry does: the screen's
/// controls, its text fields, then on the page itself "Show more" and its
/// sections.
pub fn picks(screen: &Screen) -> Vec<(String, Pick)> {
    let mut out: Vec<(String, Pick)> = screen
        .choices
        .iter()
        .map(|choice| {
            let mut label = choice.label.clone();
            if choice.on {
                label = tf!("{choice} (on)", choice = label);
            }
            if !choice.detail.is_empty() {
                label = format!("{label}: {}", choice.detail);
            }
            (label, Pick::Press(choice.label.clone()))
        })
        .collect();
    for field in &screen.fields {
        let label = if field.is_empty() {
            t("Type text…")
        } else {
            // TRANSLATORS: {field} is the label of a text field on Facebook's admin screen.
            tf!("Type in {field}…", field = field)
        };
        out.push((label, Pick::Type(field.clone())));
    }
    if !screen.layer {
        out.push((t("Show more (scroll down)"), Pick::Scroll));
        for (label, url) in &screen.links {
            // TRANSLATORS: {section} is one of the group's or Page's own admin sections, such as Pending posts.
            out.push((tf!("Go to {section}", section = label), Pick::Open(url.clone())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_reach_the_page_as_json() {
        let s = script(&[
            Step::Press("Remove as admin".into()),
            Step::Find("Ann \"Jo\"".into()),
            Step::Type { text: "New name".into(), field: "Name".into() },
            Step::Scroll,
        ]);
        assert!(s.ends_with(
            r#"})([["press","Remove as admin"],["find","Ann \"Jo\""],["type","New name","Name"],["scroll"]])"#
        ));
        assert!(script(&[]).ends_with("})([])"));
    }

    #[test]
    fn member_list_address_comes_from_the_group() {
        assert_eq!(
            members_url("https://www.facebook.com/groups/1145636231548353/"),
            "https://www.facebook.com/groups/1145636231548353/members/"
        );
        assert_eq!(members_url("/groups/9"), "https://www.facebook.com/groups/9/members/");
    }

    #[test]
    fn reads_a_member_menu() {
        let raw = r#"{"done":false,"last":"Member actions for Ann","kind":"menu","title":"Group member actions","text":[],"options":[["Remove as admin","",false],["Remove member","",false]],"fields":[],"links":[],"notes":[]}"#;
        let screen = parse(raw).unwrap();
        assert!(screen.layer);
        assert_eq!(screen.title, "Group member actions");
        let picks = picks(&screen);
        assert_eq!(picks.len(), 2, "a menu offers only its own items");
        assert_eq!(picks[0].1, Pick::Press("Remove as admin".into()));
    }

    #[test]
    fn a_page_lists_controls_fields_and_sections() {
        let raw = r#"{"done":true,"last":"Confirm","kind":"main","title":"Serrebiradio","text":["Members"],"options":[["Approve — Ann","",false],["Post approval","Off",true]],"fields":["Search"],"links":[["Pending posts","https://www.facebook.com/groups/1/pending_posts/"],["bad","javascript:alert(1)"]],"notes":["Ann was removed"]}"#;
        let screen = parse(raw).unwrap();
        assert!(screen.done && !screen.layer);
        assert_eq!(screen.notes, ["Ann was removed"]);
        let picks = picks(&screen);
        assert_eq!(picks[0].1, Pick::Press("Approve — Ann".into()));
        assert!(picks[1].0.starts_with("Post approval"));
        assert!(picks[1].0.ends_with(": Off"));
        assert_eq!(picks[2].1, Pick::Type("Search".into()));
        assert_eq!(picks[3].1, Pick::Scroll);
        assert_eq!(
            picks[4].1,
            Pick::Open("https://www.facebook.com/groups/1/pending_posts/".into())
        );
        assert_eq!(picks.len(), 5, "only https sections are offered");
    }

    #[test]
    fn errors_and_garbage_are_errors() {
        assert_eq!(parse(r#"{"err":"gone"}"#).unwrap_err(), "gone");
        assert!(parse("not json").is_err());
    }
}
