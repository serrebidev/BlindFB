//! Isolated Facebook post readers and verified, thread-scoped comments.

use crate::{tf, Fb};
use patois::t;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub author: String,
    /// The commenter's profile path (/vanity or /profile.php?id=), when the
    /// comment linked one: enough to open the profile or send a friend request.
    pub author_ref: Option<String>,
    pub time: String,
    pub text: String,
    pub parent_id: Option<String>,
    /// For a reply: the person it answers, from the mention Facebook starts it with.
    /// A reply to a reply joins the thread of the first comment, so the parent's
    /// author is not always who it answers.
    pub reply_to: Option<String>,
    pub url: Option<String>,
    /// Browsable links inside the comment's own text (real targets, unwrapped
    /// from Facebook's redirect), for the reader's links list.
    pub links: Vec<Link>,
    /// Your reaction to this comment ("like", "love", ..., "none"); None when unknown.
    pub reaction: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    pub url: String,
    /// A post header name's profile path (/vanity or /profile.php?id=): the
    /// reader opens it in BlindFB instead of the browser.
    pub profile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostDetail {
    pub url: String,
    pub author: String,
    pub time: String,
    pub text: String,
    pub comments: Vec<Comment>,
    /// Facebook left load-more buttons unanswered: `comments` is what did load.
    pub comments_incomplete: bool,
    /// Links in the message and pages outside Facebook, for the browser.
    pub links: Vec<Link>,
    /// The Facebook URL of the post's video or reel, for the player.
    pub video: Option<String>,
    pub reaction: Option<String>,
    pub comment_identity: Option<CommentIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentIdentity {
    pub label: String,
    pub can_change: bool,
    pub reason: String,
}

/// Keep article links first and the current Facebook post available at the end.
pub fn ordered_links(mut links: Vec<Link>, post: &str) -> Vec<Link> {
    let current = facebook_link_key(post);
    links.retain(|link| facebook_link_key(&link.url).is_none_or(|key| Some(key) != current));
    links.sort_by_key(|link| facebook_link_key(&link.url).is_some());
    links.push(Link {
        label: t("Full post on Facebook"),
        url: post.to_owned(),
        profile: None,
    });
    links
}

fn facebook_link_key(url: &str) -> Option<String> {
    let uri = url
        .split('#')
        .next()?
        .parse::<tungstenite::http::Uri>()
        .ok()?;
    let host = uri.host()?.to_ascii_lowercase();
    if host != "facebook.com" && !host.ends_with(".facebook.com") {
        return None;
    }
    let mut parameters = uri
        .query()
        .unwrap_or("")
        .split('&')
        .filter(|part| {
            matches!(
                part.split('=').next().unwrap_or(""),
                "id" | "story_fbid"
                    | "fbid"
                    | "v"
                    | "set"
                    | "multi_permalinks"
                    | "comment_id"
                    | "reply_comment_id"
            )
        })
        .collect::<Vec<_>>();
    parameters.sort_unstable();
    Some(format!(
        "{}?{}",
        uri.path().trim_end_matches('/'),
        parameters.join("&")
    ))
}

fn string(value: &Value, field: &str) -> Result<String, String> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| tf!("Invalid post detail: {field} must be text", field = field))
}

fn optional_string(value: &Value, field: &str) -> Result<Option<String>, String> {
    match &value[field] {
        Value::Null => Ok(None),
        Value::String(text) if !text.is_empty() => Ok(Some(text.clone())),
        _ => Err(tf!("Invalid post detail: {field}", field = field)),
    }
}

/// The `links` rows of a post detail or of one comment: only web pages leave
/// for the browser; anything else stays out of the list.
fn parse_links(value: &Value) -> Vec<Link> {
    value["links"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let label = string(row, "label").ok()?;
                    let profile = optional_string(row, "profile").ok()?;
                    Some(Link {
                        label: match profile {
                            Some(_) => tf!("Profile of {who}", who = label),
                            None if row["originalAuthor"].as_str() == Some(label.as_str()) =>
                                tf!("Original post by {author}", author = label),
                            None => label,
                        },
                        url: string(row, "url").ok()?,
                        profile,
                    })
                })
                .filter(|link| {
                    (link.url.starts_with("https://") || link.url.starts_with("http://"))
                        && !link
                            .url
                            .chars()
                            .any(|c| c.is_whitespace() || c.is_control())
                })
                .collect()
        })
        .unwrap_or_default()
}

// Facebook and BlindFB can use different languages. In particular, "h"
// means hours on English pages but weeks on Turkish ones.
pub(crate) fn display_time(raw: String, page: &str, ui: &str) -> String {
    if ui.split(['-', '_']).next() != Some("tr") {
        return raw;
    }
    let value = raw.trim();
    let Some(end) = value.find(|c: char| !c.is_ascii_digit()) else { return raw };
    let (count, suffix) = value.split_at(end);
    if count.is_empty() || count.len() > 4 {
        return raw;
    }
    let unit = match (page.split(['-', '_']).next(), suffix.trim()) {
        (Some("tr"), "sn") | (Some("en"), "s") => "saniye",
        (Some("tr"), "d" | "dk") | (Some("en"), "m" | "min") => "dakika",
        (Some("tr"), "s" | "sa") | (Some("en"), "h" | "hr") => "saat",
        (Some("tr"), "g") | (Some("en"), "d") => "gün",
        (Some("tr"), "h" | "hf") | (Some("en"), "w") => "hafta",
        (Some("tr"), "ay") | (Some("en"), "mo") => "ay",
        (Some("tr"), "y" | "yıl") | (Some("en"), "y") => "yıl",
        _ => return raw,
    };
    format!("{count} {unit} önce")
}

pub fn parse_detail(output: &str) -> Result<PostDetail, String> {
    let value: Value = serde_json::from_str(output)
        .map_err(|_| t("The post reader returned invalid JSON"))?;
    let url = string(&value, "url")?;
    validate_target(&url)?;
    let rows = value["comments"]
        .as_array()
        .ok_or_else(|| t("Invalid post detail: comments must be a list"))?;
    let page = value["pageLanguage"].as_str().unwrap_or_default();
    let ui = patois::locale();
    let mut comments = Vec::with_capacity(rows.len());
    let mut ids = HashSet::new();
    for row in rows {
        let id = string(row, "id")?;
        if id.is_empty() || !ids.insert(id.clone()) {
            return Err(t("Invalid post detail: empty or duplicate comment identity"));
        }
        // A reel's comments can carry only their author's profile link (with a comment_id),
        // which leads to the profile, not the comment: drop it instead of failing the post.
        let url = optional_string(row, "url")?.filter(|url| validate_target(url).is_ok());
        comments.push(Comment {
            id,
            author: string(row, "author")?,
            author_ref: optional_string(row, "author_ref")?,
            time: display_time(string(row, "time")?, page, &ui),
            text: string(row, "text")?,
            parent_id: optional_string(row, "parent_id")?,
            reply_to: optional_string(row, "reply_to")?,
            url,
            links: parse_links(row),
            reaction: crate::fb::own_reaction(row["reaction_label"].as_str().unwrap_or(""), None)
                .map(str::to_owned),
        });
    }
    let by_id: HashMap<_, _> = comments
        .iter()
        .map(|comment| (comment.id.as_str(), comment))
        .collect();
    let mut validated = HashSet::new();
    for comment in &comments {
        let mut seen = HashSet::new();
        let mut current = comment;
        while let Some(parent) = &current.parent_id {
            if validated.contains(current.id.as_str()) {
                break;
            }
            if !seen.insert(current.id.as_str()) {
                return Err(t("Invalid post detail: cyclic comment thread"));
            }
            current = by_id
                .get(parent.as_str())
                .ok_or_else(|| t("Invalid post detail: missing parent comment"))?;
        }
        validated.extend(seen);
    }
    let links = parse_links(&value);
    // The player hands this to yt-dlp, so it must be a Facebook video or a site the player knows.
    let video = optional_string(&value, "video")?
        .filter(|video| crate::media::is_playable_video_url(video));
    let links = ordered_links(links, &url);
    let mut author = crate::labels::without_verified_tip(&string(&value, "author")?).to_owned();
    let mut text = string(&value, "text")?;
    if let Some(heading) = share_heading(&value) {
        author = heading;
        if let (Some(caption), Some(original)) = (
            value["share"]["caption"].as_str(), value["share"]["original"].as_str(),
        ) {
            if !caption.trim().is_empty() && !original.trim().is_empty() {
                text = tf!("Share caption: {caption}\n\nOriginal post: {original}", caption = caption, original = original);
            }
        }
    }
    Ok(PostDetail {
        url,
        author,
        time: display_time(string(&value, "time")?, page, &ui),
        text,
        comments,
        comments_incomplete: value["comments_incomplete"].as_bool().unwrap_or(false),
        links,
        video,
        comment_identity: match value.get("comment_identity") {
            None | Some(Value::Null) => None,
            Some(identity) => Some(CommentIdentity {
                label: identity_text(&identity["label"], 4096, true)?,
                can_change: identity["can_change"].as_bool()
                    .ok_or_else(|| t("Invalid comment identity"))?,
                reason: identity_text(&identity["reason"], 4096, false)?,
            }),
        },
        reaction: crate::fb::own_reaction(
            value["reaction_label"].as_str().unwrap_or(""),
            value["reaction_pressed"].as_bool(),
        ).map(str::to_owned),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkRoute {
    Photo,
    Reader(String),
    Browser,
}

/// A directly selected photo takes precedence over its enclosing post.
pub fn link_route(url: &str) -> LinkRoute {
    if is_photo_url(url) {
        LinkRoute::Photo
    } else if let Some(target) = reader_url(url) {
        LinkRoute::Reader(target)
    } else {
        LinkRoute::Browser
    }
}

/// The URL the reader opens for a list row's target, if the reader can read it.
/// A photo shared inside a post (`set=pcb.<id>` or `set=gm.<id>`) opens that post.
pub fn reader_url(target: &str) -> Option<String> {
    let url = crate::fb::web_url(target);
    let url = group_notification_post(&url).unwrap_or(url);
    let parent = url
        .split_once('?')
        .filter(|(path, _)| {
            matches!(
                path.trim_end_matches('/').rsplit('/').next(),
                Some("photo" | "photo.php")
            )
        })
        .and_then(|(_, query)| {
            query.split('&').find_map(|p| {
                p.strip_prefix("set=pcb.")
                    .or_else(|| p.strip_prefix("set=gm."))
            })
        });
    let url = match parent {
        Some(id) => format!("https://www.facebook.com/{id}"),
        None => url,
    };
    validate_target(&url).ok().map(|_| url)
}

/// The group home address of a post URL, e.g.
/// `https://www.facebook.com/groups/123/posts/999` → `https://www.facebook.com/groups/123`.
/// `None` for non-group posts and non-Facebook targets. The backend reads a
/// group's posts through `posts <group url>` (fb.rs), so this is all the
/// Group's posts action needs.
pub fn group_url(url: &str) -> Option<String> {
    let url = url.trim();
    // Feed rows carry absolute Facebook URLs; a bare path is also a
    // Facebook target. Refs (`p3k9a`) and other hosts are not groups.
    let uri = url.parse::<tungstenite::http::Uri>().ok()?;
    if let Some(host) = uri.host() {
        let host = host.to_ascii_lowercase();
        if host != "facebook.com" && !host.ends_with(".facebook.com") {
            return None;
        }
    } else if !uri.path().starts_with('/') {
        return None;
    }
    let mut parts = uri.path().split('/').filter(|part| !part.is_empty());
    if parts.next()? != "groups" {
        return None;
    }
    let group = parts.next()?;
    if group.is_empty() || group == "?" {
        return None;
    }
    Some(format!("https://www.facebook.com/groups/{group}"))
}

/// A notification about several posts at once ("Ann shared 9 posts", "Group has 5 new
/// posts"): whose posts list shows them. Facebook links only one of them.
#[derive(Debug, PartialEq, Eq)]
pub enum NotificationPosts {
    /// A profile path for the posts view (/vanity or /profile.php?id=).
    Person(String),
    /// A group URL for the group posts view.
    Group(String),
}

/// Read from the link, not the words, so every language works: a group link names each
/// post in `multi_permalinks`; a person's batch is `close_friend_activity` with a count of
/// two or more in the text (a single shared post has no number).
pub fn notification_posts(text: &str, target: &str) -> Option<NotificationPosts> {
    let uri = target.trim().parse::<tungstenite::http::Uri>().ok()?;
    let query: Vec<&str> = uri.query().unwrap_or("").split('&').collect();
    let param = |key: &str| query.iter().find_map(|part| part.strip_prefix(key));
    if let Some(ids) = param("multi_permalinks=") {
        let ids = ids.replace("%2C", ",").replace("%2c", ",");
        let many = ids.split(',').filter(|id| !id.is_empty()).count() > 1;
        return many.then(|| group_url(target)).flatten().map(NotificationPosts::Group);
    }
    let count = text
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|digits| digits.parse::<u32>().ok())
        .any(|n| n > 1);
    if param("notif_t=") != Some("close_friend_activity") || !count {
        return None;
    }
    let mut parts = uri.path().split('/').filter(|part| !part.is_empty());
    match (parts.next()?, parts.next()) {
        ("permalink.php" | "story.php", _) => param("id=")
            .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
            .map(|id| NotificationPosts::Person(format!("/profile.php?id={id}"))),
        (vanity, Some("posts" | "videos")) if vanity != "groups" => {
            Some(NotificationPosts::Person(format!("/{vanity}")))
        }
        _ => None,
    }
}

fn group_notification_post(url: &str) -> Option<String> {
    let uri = url.parse::<tungstenite::http::Uri>().ok()?;
    if !matches!(
        uri.host()?,
        "www.facebook.com" | "facebook.com" | "m.facebook.com"
    ) {
        return None;
    }
    let parts: Vec<_> = uri
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let ["groups", group] = parts.as_slice() else {
        return None;
    };
    let query: Vec<_> = uri.query()?.split('&').collect();
    let raw = query
        .iter()
        .find_map(|part| part.strip_prefix("post_id="))
        .or_else(|| {
            query
                .iter()
                .find_map(|part| part.strip_prefix("multi_permalinks="))
        })?;
    let ids = raw.replace("%2C", ",").replace("%2c", ",");
    let id = ids.split(',').next()?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut address = format!("https://www.facebook.com/groups/{group}/posts/{id}");
    let comments: Vec<_> = query
        .into_iter()
        .filter(|part| {
            ["comment_id=", "reply_comment_id="].iter().any(|key| {
                part.strip_prefix(key).is_some_and(|value| {
                    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
                })
            })
        })
        .collect();
    if !comments.is_empty() {
        address.push('?');
        address.push_str(&comments.join("&"));
    }
    Some(address)
}

pub fn validate_target(target: &str) -> Result<(), String> {
    let rest = [
        "https://www.facebook.com/",
        "https://facebook.com/",
        "https://m.facebook.com/",
    ]
    .iter()
    .find_map(|prefix| target.strip_prefix(prefix));
    if let Some(rest) = rest.filter(|_| {
        !target
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    }) {
        let path = rest.split(['?', '#']).next().unwrap_or("");
        let segments: Vec<_> = path.split('/').filter(|p| !p.is_empty()).collect();
        // A story viewer link: /stories/<owner id> or /stories/<owner id>/<story id>
        // (issue #89). The owner id is numeric; a story id may be opaque.
        let story_path = matches!(segments.as_slice(), ["stories", owner] | ["stories", owner, _]
            if !owner.is_empty() && owner.bytes().all(|b| b.is_ascii_digit()));
        let post_path = story_path
            || matches!(segments.as_slice(), [_, "posts", id] | ["groups", _, "posts", id] | ["groups", _, "permalink", id] | ["reel", id] | ["videos", id] | [_, "videos", id] if !id.is_empty())
            // A bare post id; Facebook redirects it to the post.
            || matches!(segments.as_slice(), [id] if id.bytes().all(|b| b.is_ascii_digit()));
        let query_post = matches!(path, "permalink.php" | "story.php")
            && rest.split('?').nth(1).is_some_and(|q| {
                q.split('&').any(|p| {
                    ["story_fbid=", "fbid="]
                        .iter()
                        .any(|key| p.strip_prefix(key).is_some_and(|v| !v.is_empty()))
                })
            });
        let watch = matches!(path.trim_end_matches('/'), "watch" | "watch/live")
            && rest.split('?').nth(1).is_some_and(|query| {
                query.split('&').any(|pair| {
                    pair.strip_prefix("v=")
                        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
                })
            });
        let photo = matches!(path.trim_end_matches('/'), "photo" | "photo.php")
            && rest.split('?').nth(1).is_some_and(|query| {
                query.split('&').any(|pair| {
                    pair.strip_prefix("fbid=")
                        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
                })
            });
        if post_path || query_post || watch || photo {
            return Ok(());
        }
    }
    Err(t(
        "This item has no supported Facebook post URL. Refresh the list and open the post again."
    ))
}

/// A Facebook photo page (`/photo/?fbid=<id>`): the photo viewer can show its picture.
pub fn is_photo_url(url: &str) -> bool {
    validate_target(url).is_ok()
        && matches!(
            url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').rsplit('/').next(),
            Some("photo" | "photo.php")
        )
}

/// A Facebook story viewer link (`/stories/<owner id>[/<story id>]`, issue #89):
/// the reader opens it like a post, and a photo story's picture goes to the viewer.
pub fn is_story_url(url: &str) -> bool {
    if validate_target(url).is_err() {
        return false;
    }
    let path = url.split(['?', '#']).next().unwrap_or("");
    // Skip scheme and host segments ("https:", host) when present.
    let segments: Vec<_> = path.split('/').filter(|part| !part.is_empty()).collect();
    let tail: Vec<_> = segments
        .iter()
        .skip_while(|part| !matches!(**part, "stories"))
        .collect();
    matches!(tail.as_slice(), [_, owner] | [_, owner, _]
        if owner.bytes().all(|b| b.is_ascii_digit()))
}

const PHOTO_PARENT_SCRIPT: &str = include_str!("post_scripts/photo_parent.js");


fn parse_photo_parent(raw: &str) -> Option<String> {
    let parent = serde_json::from_str::<Option<String>>(raw).ok()??;
    let parent = crate::fb::web_url(&parent);
    if is_photo_url(&parent) {
        return None;
    }
    reader_url(&parent)
}

/// Read the link Facebook exposes from a photo to its post.
pub(crate) fn photo_parent(fb: &Fb, target: &str) -> Option<String> {
    let url = crate::fb::web_url(target);
    if !is_photo_url(&url) {
        return None;
    }
    parse_photo_parent(&fb.run(&["eval", &url, PHOTO_PARENT_SCRIPT]).ok()?)
}

/// The photo page's own picture (the largest loaded image, Facebook's media image
/// first), after `STEP` presses of the page's next (1) or previous (-1) photo button.
/// Those buttons are found by shape, any language: full-height strips beside the photo.
const PHOTO_SCRIPT: &str = r#"(async(step)=>{const sleep=t=>new Promise(r=>setTimeout(r,t));const pick=()=>[...document.querySelectorAll('img')].filter(img=>img.naturalWidth>=200&&img.complete&&img.getBoundingClientRect().width>0).sort((a,b)=>(b.dataset.visualcompletion==='media-vc-image')-(a.dataset.visualcompletion==='media-vc-image')||b.naturalWidth*b.naturalHeight-a.naturalWidth*a.naturalHeight)[0];let found;for(let i=0;i<60&&!(found=pick());i++)await sleep(250);if(!found)return JSON.stringify({});if(step){const box=found.getBoundingClientRect(),middle=box.left+box.width/2;const button=[...document.querySelectorAll('[role=main] [role=button]')].find(b=>{const r=b.getBoundingClientRect();return r.height>300&&r.width<200&&(step>0?r.left>middle:r.right<middle);});if(!button)return JSON.stringify({alone:true});const before=found.src;button.click();for(let i=0;i<60;i++){await sleep(250);const now=pick();if(now&&now.src!==before){found=now;break;}}if(found.src===before)return JSON.stringify({});}return JSON.stringify({src:found.currentSrc||found.src,alt:found.alt||'',url:location.href});})(STEP)"#;

/// The photo id in a photo page link (`fbid=`), empty when it has none.
pub fn photo_id(url: &str) -> &str {
    url.split(['?', '&', '#']).find_map(|part| part.strip_prefix("fbid=")).unwrap_or_default()
}

/// Download the full-size copy of a photo, for the viewer: a feed or post shows
/// only a small preview (about 470 pixels wide), the photo page the original.
/// `step` 1 or -1 moves to the next or previous photo of the same post or album
/// first (Facebook goes round: after the last comes the first).
/// Returns JSON `{"path": <saved file>, "alt": <Facebook's description>, "url": <photo page>}`.
pub fn photo(fb: &Fb, url: &str, step: i32) -> Result<String, String> {
    // A photo story (issue #89) shows its picture on the story page itself;
    // there is no album to step through, so arrows report the only photo.
    if is_story_url(url) && step != 0 {
        return Err(t("This is the only photo here."));
    }
    if !is_photo_url(url) && !is_story_url(url) {
        return Err(t("This link is not a Facebook photo."));
    }
    let script = PHOTO_SCRIPT.replace("STEP", &step.signum().to_string());
    let found: Value =
        serde_json::from_str(fb.run(&["eval", url, &script])?.trim()).unwrap_or(Value::Null);
    if found["alone"] == true {
        return Err(t("This is the only photo here."));
    }
    let src = found["src"]
        .as_str()
        .filter(|src| photo_source(src))
        .ok_or_else(|| t("Facebook did not show this photo. It may have been removed."))?;
    // The page's own address names the photo now showing; keep the old one if it is odd.
    let page = found["url"]
        .as_str()
        .filter(|page| is_photo_url(page) || is_story_url(page))
        .unwrap_or(url);
    let mut response = crate::http::agent()
        .get(src)
        .call()
        .map_err(|e| tf!("The photo could not be downloaded: {error}", error = e))?;
    let bytes = crate::http::download_body(response.body_mut())
        .map_err(|e| tf!("The photo could not be downloaded: {error}", error = e))?;
    // Named by photo, so a viewer still open saves its own picture.
    let path = photo_path(page, &bytes);
    std::fs::write(&path, bytes)
        .map_err(|e| tf!("The photo could not be saved: {error}", error = e))?;
    Ok(json!({"path": path, "alt": found["alt"].as_str().unwrap_or(""), "url": page}).to_string())
}

fn photo_path(page: &str, bytes: &[u8]) -> std::path::PathBuf {
    let extension = if crate::describe::media_type(bytes) == Some("image/png") { "png" } else { "jpg" };
    let id = photo_id(page);
    let id = if id.is_empty() {
        page.split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("story")
    } else {
        id
    };
    std::env::temp_dir().join(format!("blindfb-photo-{id}.{extension}"))
}

/// Only Facebook's image servers: the page could name any address.
pub(crate) fn photo_source(src: &str) -> bool {
    src.parse::<tungstenite::http::Uri>().is_ok_and(|uri| {
        uri.scheme_str() == Some("https")
            && uri.host().is_some_and(|host| host.ends_with(".fbcdn.net"))
    })
}

/// The post each reader page holds, so a page the backend lost can be reopened.
fn opened() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static OPENED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::OnceLock::new();
    OPENED.get_or_init(Default::default)
}

/// The backend restarted or reconnected (its page is gone), or the tab left the post.
fn page_lost(raw: &str) -> bool {
    raw.contains("page expired") || raw.contains("Post changed or reader expired")
}

const READER_SCRIPT: &str = concat!(
    include_str!("post_scripts/labels.js"),
    include_str!("post_scripts/questions.js"),
    include_str!("post_scripts/identities.js"),
    include_str!("post_scripts/reader.js")
);

fn initialize_script(target: &str) -> String {
    format!(
        "{READER_SCRIPT};window.__blindfbPost.initialize({}, 30)",
        json!(target)
    )
}

/// Read visible post links in a standalone read-only tab without opening the comments.
pub fn read_links(fb: &Fb, url: &str) -> Result<String, String> {
    read_links_with_preview(fb, url, false)
}

pub fn read_links_with_preview(fb: &Fb, url: &str, preview: bool) -> Result<String, String> {
    validate_target(url)?;
    static NEXT_PAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT_PAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let page = format!("blindfb-links-{}-{id}", std::process::id());
    let result = fb.run(&["page", &page, "open", url]).and_then(|_| {
        eval(fb, &page, &format!("{READER_SCRIPT};window.__blindfbPost.readLinks({preview})"))
    });
    // Also after a failed open: the name still holds one of the backend's few page slots.
    let _ = fb.run(&["page", &page, "close"]);
    result
}

// Inflect only for the Turkish catalog. Matching profiles, never matching
// display names, determine whether someone shared their own post.
fn turkish_owner(name: &str) -> String {
    let lower = name.replace('İ', "i").replace('I', "ı").to_lowercase();
    let vowel = lower.chars().rev().find(|c| "aeıioöuü".contains(*c));
    let suffix = match vowel {
        Some('a' | 'ı') => "ın",
        Some('o' | 'u') => "un",
        Some('ö' | 'ü') => "ün",
        _ => "in",
    };
    let buffer = if lower.ends_with(|c: char| "aeıioöuü".contains(c)) { "n" } else { "" };
    format!("{name}’{buffer}{suffix}")
}

fn share_heading(value: &Value) -> Option<String> {
    let share = &value["share"];
    let sharer = crate::labels::without_verified_tip(share["sharer"].as_str()?).trim();
    let source = crate::labels::without_verified_tip(share["source"].as_str()?).trim();
    if sharer.is_empty() || source.is_empty() { return None; }
    let same = share["same"].as_bool()?;
    let source = if !same && patois::locale().split(['-', '_']).next() == Some("tr") {
        turkish_owner(source)
    } else {
        source.to_owned()
    };
    Some(match (share["kind"].as_str()?, same) {
        ("post", false) => tf!("{sharer} shared a post by {source}.", sharer = sharer, source = source),
        ("post", true) => tf!("{sharer} shared their own post.", sharer = sharer),
        ("photo", false) => tf!("{sharer} shared a photo by {source}.", sharer = sharer, source = source),
        ("photo", true) => tf!("{sharer} shared their own photo.", sharer = sharer),
        ("video", false) => tf!("{sharer} shared a video by {source}.", sharer = sharer, source = source),
        ("video", true) => tf!("{sharer} shared their own video.", sharer = sharer),
        ("reel", false) => tf!("{sharer} shared a reel by {source}.", sharer = sharer, source = source),
        ("reel", true) => tf!("{sharer} shared their own reel.", sharer = sharer),
        _ => return None,
    })
}

pub struct PostLinks {
    pub preview: Option<String>,
    pub links: Vec<Link>,
    pub heading: Option<String>,
}

pub fn parse_post_links(output: &str) -> Option<PostLinks> {
    let value: Value = serde_json::from_str(output).ok()?;
    value["links"].as_array()?;
    Some(PostLinks {
        preview: value["preview"].as_str().map(str::to_owned),
        links: parse_links(&value),
        heading: share_heading(&value),
    })
}

/// One page script, without retrying actions that may already have changed Facebook.
fn eval(fb: &Fb, page: &str, script: &str) -> Result<String, String> {
    fb.run(&["page", page, "eval", script])
        .map_err(|e| crate::page_errors::page_error(&e))
}

/// Reopen a lost page only for reading or preparing an editor, before anything is typed.
fn recover_eval(fb: &Fb, page: &str, script: &str) -> Result<String, String> {
    match fb.run(&["page", page, "eval", script]) {
        Err(raw) if page_lost(&raw) => {
            let target = opened().lock().unwrap().get(page).cloned();
            let Some(target) = target else {
                return Err(crate::page_errors::page_error(&raw));
            };
            fb.run(&["page", page, "open", &target])?;
            fb.run(&["page", page, "eval", &initialize_script(&target)])
                .map_err(|e| crate::page_errors::page_error(&e))?;
            fb.run(&["page", page, "eval", script])
        }
        result => result,
    }
    .map_err(|e| crate::page_errors::page_error(&e))
}

pub fn load(fb: &Fb, page: &str, target: &str) -> Result<String, String> {
    validate_target(target)?;
    let result = open_and_read(fb, page, target);
    if result.is_err() {
        let _ = close(fb, page);
    }
    result
}

fn open_and_read(fb: &Fb, page: &str, target: &str) -> Result<String, String> {
    fb.run(&["page", page, "open", target])?;
    let mut target = target.to_owned();
    if target.split('?').next().is_some_and(|path| {
        matches!(
            path.trim_end_matches('/').rsplit('/').next(),
            Some("photo" | "photo.php")
        )
    }) {
        if let Some(parent) = parse_photo_parent(&eval(fb, page, PHOTO_PARENT_SCRIPT)?) {
            fb.run(&["page", page, "open", &parent])?;
            target = parent;
        }
    }
    // Before the first script: a page lost during load reopens this post, not the last one.
    opened().lock().unwrap().insert(page.to_owned(), target.clone());
    let script = initialize_script(&target);
    recover_eval(fb, page, &script).and_then(|output| {
        let detail = parse_detail(&output)?;
        if detail.text.trim().is_empty()
            && detail
                .video
                .as_ref()
                .is_some_and(|video| video.contains("/reel/"))
        {
            if let Ok(info) = crate::media::stream_details(fb, page, &target)
                .and_then(|data| crate::media::parse_stream(&data))
            {
                if !info.title.is_empty() {
                    return eval(
                        fb,
                        page,
                        &format!("window.__blindfbPost.setTitle({})", json!(info.title)),
                    );
                }
            }
        }
        Ok(output)
    })
}

/// Press Facebook's own translation on the post and its comments, or back to the
/// originals when nothing is left to translate; read-only for Facebook.
pub fn translate(fb: &Fb, page: &str) -> Result<String, String> {
    let output = recover_eval(fb, page, "window.__blindfbPost.translate()")?;
    parse_detail(&output)?;
    Ok(output)
}

pub fn refresh(fb: &Fb, page: &str) -> Result<String, String> {
    let output = recover_eval(fb, page, "window.__blindfbPost.read()")?;
    parse_detail(&output)?;
    Ok(output)
}

pub fn load_more(fb: &Fb, page: &str) -> Result<String, String> {
    let output = recover_eval(fb, page, "window.__blindfbPost.loadMore()")?;
    parse_detail(&output)?;
    Ok(output)
}

pub fn send_comment(
    fb: &Fb,
    page: &str,
    parent: Option<&str>,
    text: &str,
    expected_identity: Option<&str>,
) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err(t("Enter a comment before sending"));
    }
    // Every stage revalidates the same DOM editor and thread; no retry after Enter.
    let prepared = recover_eval(
        fb,
        page,
        &format!(
            "window.__blindfbPost.prepare({},{},{})",
            json!(parent),
            json!(text),
            json!(expected_identity)
        ),
    )?;
    let typed: String = serde_json::from_str(&prepared)
        .map_err(|_| t("Could not identify the selected comment editor"))?;
    // Types at the caret: `page fill` would replace the name Facebook prefills in a reply.
    let typed = json!({ "text": typed }).to_string();
    fb.run(&["page", page, "cdp", "Input.insertText", &typed])?;
    eval(fb, page, "window.__blindfbPost.check()")?;
    fb.run(&["page", page, "key", "Enter"])
        .map_err(|_| {
            t("Submission could not be confirmed. Refresh before trying again; do not resend automatically.")
        })?;
    let output = eval(fb, page, "window.__blindfbPost.confirm()").map_err(|error| {
        tf!(
            "Submission could not be confirmed. Refresh before trying again; do not resend automatically. {error}",
            error = error
        )
    })?;
    if parse_participation(&output)?.is_none() {
        parse_detail(&output)?;
    }
    Ok(output)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticipationField {
    pub kind: String,
    pub prompt: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participation {
    pub token: String,
    pub text: String,
    pub fields: Vec<ParticipationField>,
    pub answers: Vec<Value>,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityOption {
    pub key: String,
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityPanel {
    pub token: String,
    pub text: String,
    pub options: Vec<IdentityOption>,
    pub fields: Vec<ParticipationField>,
    pub answers: Vec<Value>,
    pub error: String,
}

fn identity_text(value: &Value, max: usize, required: bool) -> Result<String, String> {
    value.as_str()
        .filter(|s| s.chars().count() <= max && (!required || !s.trim().is_empty())
            && !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
        .map(str::to_owned).ok_or_else(|| t("Invalid comment identity"))
}

pub fn parse_identity(output: &str) -> Result<Option<IdentityPanel>, String> {
    let value: Value = serde_json::from_str(output)
        .map_err(|_| t("The post reader returned invalid JSON"))?;
    let Some(panel) = value.get("identity") else { return Ok(None) };
    let invalid = || t("Invalid comment identity");
    let rows = |field: &str, max| panel[field].as_array()
        .filter(|rows| rows.len() <= max).ok_or_else(invalid);
    let mut options = Vec::new();
    let mut keys = HashSet::new();
    let mut labels = HashSet::new();
    let mut selected = false;
    for row in rows("options", 30)? {
        let key = identity_text(&row["key"], 256, true)?;
        let label = identity_text(&row["label"], 4096, true)?;
        let enabled = row["enabled"].as_bool().ok_or_else(invalid)?;
        let active = row["selected"].as_bool().ok_or_else(invalid)?;
        if !keys.insert(key.clone()) || !labels.insert(label.clone()) || (selected && active) {
            return Err(invalid());
        }
        selected |= active;
        options.push(IdentityOption { key, label, enabled, selected: active });
    }
    let mut fields = Vec::new();
    for row in rows("fields", 30)? {
        let kind = string(row, "kind")?;
        if !matches!(kind.as_str(), "text" | "choice" | "check") { return Err(invalid()); }
        let prompt = identity_text(&row["prompt"], 4096, true)?;
        let choices = row["choices"].as_array().filter(|c| c.len() <= 100)
            .ok_or_else(invalid)?.iter().map(|v| {
                identity_text(v, 4096, true)
            }).collect::<Result<Vec<_>, _>>()?;
        let unique: HashSet<_> = choices.iter().collect();
        if unique.len() != choices.len() || (kind == "choice") == choices.is_empty() {
            return Err(invalid());
        }
        fields.push(ParticipationField { kind, prompt, choices });
    }
    let answers = match panel.get("answers") {
        None => Vec::new(),
        Some(Value::Array(values)) if values.is_empty() || values.len() == fields.len() => values.clone(),
        _ => return Err(invalid()),
    };
    for (answer, field) in answers.iter().zip(&fields) {
        let valid = answer.is_null() || match field.kind.as_str() {
            "text" => answer.as_str().is_some_and(|s| s.chars().count() <= 10_000
                && !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))),
            "choice" => answer.as_u64().is_some_and(|i| i < field.choices.len() as u64),
            "check" => answer.is_boolean(),
            _ => false,
        };
        if !valid { return Err(invalid()); }
    }
    let error = match panel.get("error") {
        None => String::new(),
        Some(_) => crate::page_errors::script_message(&identity_text(&panel["error"], 100_000, false)?),
    };
    Ok(Some(IdentityPanel { token: identity_text(&panel["token"], 256, true)?,
        text: identity_text(&panel["text"], 100_000, false)?, options, fields, answers, error }))
}

fn validate_identity_result(output: String) -> Result<String, String> {
    if parse_identity(&output)?.is_none() { parse_detail(&output)?; }
    Ok(output)
}

/// Identity mutations are evaluated once, never retried on a lost page.
pub fn identity_open(fb: &Fb, page: &str, parent: Option<&str>) -> Result<String, String> {
    validate_identity_result(eval(fb, page,
        &format!("window.__blindfbPost.identityOpen({})", json!(parent)))?)
}

pub fn identity_act(fb: &Fb, page: &str, token: &str, choice: Option<&str>, answers: Option<&Value>) -> Result<String, String> {
    validate_identity_result(eval(fb, page, &format!("window.__blindfbPost.identityAct({},{},{})",
        json!(token), json!(choice), json!(answers)))?)
}

pub fn identity_cancel(fb: &Fb, page: &str, token: &str) -> Result<String, String> {
    validate_identity_result(eval(fb, page,
        &format!("window.__blindfbPost.identityCancel({})", json!(token)))?)
}

pub fn parse_participation(output: &str) -> Result<Option<Participation>, String> {
    let value: Value = serde_json::from_str(output)
        .map_err(|_| t("The post reader returned invalid JSON"))?;
    let Some(form) = value.get("participation") else { return Ok(None) };
    let rows = form["fields"].as_array()
        .filter(|rows| !rows.is_empty() && rows.len() <= 30)
        .ok_or_else(|| t("Invalid participation questions"))?;
    let mut fields = Vec::new();
    for row in rows {
        let kind = string(row, "kind")?;
        let prompt = string(row, "prompt")?;
        if prompt.trim().is_empty() || !matches!(kind.as_str(), "text" | "choice" | "check") {
            return Err(t("Invalid participation question"));
        }
        let choices: Vec<String> = row["choices"].as_array()
            .ok_or_else(|| t("Invalid participation choices"))?
            .iter().map(|v| v.as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned)
                .ok_or_else(|| t("Invalid participation choice"))).collect::<Result<_, _>>()?;
        if kind == "choice" && choices.is_empty() {
            return Err(t("Invalid participation choices"));
        }
        fields.push(ParticipationField { kind, prompt, choices });
    }
    let token = string(form, "token")?;
    if token.is_empty() { return Err(t("Invalid participation questions")); }
    let answers = form["answers"].as_array().filter(|a| a.len() == fields.len())
        .cloned().unwrap_or_default();
    let error = crate::page_errors::script_message(form["error"].as_str().unwrap_or_default());
    Ok(Some(Participation { token, text: string(form, "text")?, fields, answers, error }))
}

/// Submit answers once, or close the review. Never resends the pending comment.
pub fn participation(fb: &Fb, page: &str, token: &str, answers: Option<&Value>) -> Result<String, String> {
    let script = match answers {
        Some(answers) => format!("window.__blindfbQuestions.submit({},{answers})", json!(token)),
        None => format!("window.__blindfbQuestions.cancel({})", json!(token)),
    };
    eval(fb, page, &script)
}

/// Like (`liked`) or remove your reaction on one exact comment; returns a fresh detail JSON.
/// The script presses nothing when the comment is already in that state, so a page the
/// backend lost (after any failed script) is reopened instead of failing.
pub fn like_comment(fb: &Fb, page: &str, id: &str, liked: bool) -> Result<String, String> {
    let want = if liked { "like" } else { "none" };
    let output = recover_eval(
        fb,
        page,
        &format!("window.__blindfbPost.like({},{})", json!(id), json!(want)),
    )?;
    parse_detail(&output)?;
    Ok(output)
}

/// Set the open reel's reaction idempotently, reopening a lost reader page if needed.
pub fn reel_react(fb: &Fb, page: &str, reaction: &str) -> Result<String, String> {
    let output = recover_eval(
        fb,
        page,
        &format!("window.__blindfbPost.reelReact({})", json!(reaction)),
    )?;
    parse_detail(&output)?;
    Ok(output)
}

/// Open Facebook's share dialog for the post and return the audience it will use.
/// Nothing is shared until `share_now`.
pub fn share_open(fb: &Fb, page: &str) -> Result<String, String> {
    // Facebook ignores script clicks on Share inside a post dialog: click it through the
    // browser when the page can name it, else let the script press it.
    let target = recover_eval(fb, page, "window.__blindfbPost.shareTarget()")?;
    let clicked = match serde_json::from_str::<Option<String>>(&target) {
        Ok(Some(reference)) => fb.run(&["page", page, "click", &reference]).is_ok(),
        _ => false,
    };
    let output = eval(
        fb,
        page,
        &format!("window.__blindfbPost.shareOpen({clicked})"),
    )?;
    let value: Value = serde_json::from_str(&output)
        .map_err(|_| t("Could not read Facebook's share audience. Nothing was shared."))?;
    value["audience"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| t("Could not read Facebook's share audience. Nothing was shared."))
}

/// Share the post to the feed, with optional text, from the dialog `share_open` opened.
pub fn share_now(fb: &Fb, page: &str, text: &str) -> Result<String, String> {
    let result = (|| {
        if !text.trim().is_empty() {
            let prepared = eval(
                fb,
                page,
                &format!("window.__blindfbPost.shareFill({})", json!(text)),
            )?;
            let reference: String = serde_json::from_str(&prepared).map_err(|_| {
                t("Could not identify the share text box. Nothing was shared.")
            })?;
            fb.run(&["page", page, "fill", &reference, text])?;
        }
        eval(fb, page, "window.__blindfbPost.shareNow()")
    })();
    if result.is_err() {
        let _ = share_cancel(fb, page);
    }
    result
}

pub fn share_cancel(fb: &Fb, page: &str) -> Result<String, String> {
    eval(fb, page, "window.__blindfbPost.shareClose()")
}

pub fn close(fb: &Fb, page: &str) -> Result<String, String> {
    opened().lock().unwrap().remove(page);
    closed_page(fb.run(&["page", page, "close"]))
}

/// A reader that failed to open has already lost its page: closing it again is no error.
fn closed_page(result: Result<String, String>) -> Result<String, String> {
    match result {
        Err(error) if error.contains("nothing to close") => Ok(String::new()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn verified_share_headings_and_captions() {
        assert_eq!(super::turkish_owner("Örnek Derneği"), "Örnek Derneği’nin");
        assert_eq!(super::turkish_owner("Oğuz"), "Oğuz’un");
        assert_eq!(super::turkish_owner("Işık"), "Işık’ın");
        assert_eq!(super::turkish_owner("Gül"), "Gül’ün");
        let mut record = serde_json::json!({"url":"https://www.facebook.com/ada/posts/1",
            "author":"Ada / Deniz","time":"now","text":"Original","comments":[],"links":[]});
        assert!(super::share_heading(&record).is_none());
        let plain = super::parse_detail(&record.to_string()).unwrap();
        assert_eq!(plain.author, "Ada / Deniz");
        for kind in ["post", "photo", "video", "reel"] {
            record["share"] = serde_json::json!({"kind":kind,"same":false,"sharer":"Ada",
                "source":"Deniz","caption":"Note","original":"Original"});
            let detail = super::parse_detail(&record.to_string()).unwrap();
            assert_eq!(detail.author, format!("Ada shared a {kind} by Deniz."));
            assert_eq!(detail.text, "Share caption: Note\n\nOriginal post: Original");
            assert_eq!(super::parse_post_links(&record.to_string()).unwrap().heading, Some(detail.author));
            record["share"]["same"] = true.into();
            assert_eq!(super::share_heading(&record).unwrap(), format!("Ada shared their own {kind}."));
        }
    }

    #[test]
    fn times_follow_the_page_language_only_in_turkish_ui() {
        for (raw, page, expected) in [
            ("17h", "tr-TR", "17 hafta önce"), ("17h", "en", "17 saat önce"),
            ("49d", "tr", "49 dakika önce"), ("2d", "en-US", "2 gün önce"),
            ("2s", "tr", "2 saat önce"), ("2s", "en", "2 saniye önce"),
            ("17h", "", "17h"), ("1y", "tr", "1 yıl önce"), ("3:15", "tr", "3:15"),
            ("17h", "fr", "17h"), ("2 saat önce", "tr", "2 saat önce"),
        ] {
            assert_eq!(super::display_time(raw.into(), page, "tr_TR"), expected);
            assert_eq!(super::display_time(raw.into(), page, "en"), raw);
        }
    }

    #[test]
    fn links_open_in_the_viewer_reader_or_browser() {
        assert_eq!(
            link_route("https://www.facebook.com/photo/?fbid=1&set=pcb.22"),
            LinkRoute::Photo
        );
        for url in [
            "https://www.facebook.com/alice/posts/123",
            "https://www.facebook.com/groups/7/posts/123",
            "https://www.facebook.com/reel/123",
            // Story posts open in the reader, not the browser (issue #89).
            "https://www.facebook.com/stories/10156970495512889/?source=notification&notif_t=direct_message_story_posted",
            "https://www.facebook.com/stories/10156970495512889/1234567890/",
        ] {
            assert_eq!(link_route(url), LinkRoute::Reader(url.to_owned()));
        }
        for url in [
            "https://example.com/alice/posts/123",
            "https://www.facebook.com/groups/7/",
            "https://www.facebook.com/alice",
            "https://www.facebook.com/stories/",
            "https://www.facebook.com/stories/create/",
        ] {
            assert_eq!(link_route(url), LinkRoute::Browser);
        }
    }

    #[test]
    fn closing_a_page_already_gone_is_not_an_error() {
        let gone = Err("error: page expired or unknown; nothing to close".to_owned());
        assert_eq!(super::closed_page(gone), Ok(String::new()));
        let failed = Err("error: browser is gone".to_owned());
        assert_eq!(super::closed_page(failed.clone()), failed);
    }

    #[test]
    fn identity_panels_validate_options_fields_and_answers() {
        let panel = json!({"identity":{"token":"panel-1","text":"Comment identity","options":[
            {"key":"main","label":"Main profile","selected":true,"enabled":true},
            {"key":"save","label":"Save nickname","selected":false,"enabled":true}],
            "fields":[{"kind":"text","prompt":"Nickname","choices":[]},
                {"kind":"choice","prompt":"Badge","choices":["Blue","Green"]},
                {"kind":"check","prompt":"Agree","choices":[]}],
            "answers":["Bird",1,false],"error":""}});
        let parsed = parse_identity(&panel.to_string()).unwrap().unwrap();
        assert_eq!(parsed.options[0].key, "main");
        assert_eq!(parsed.fields[0].prompt, "Nickname");
        assert_eq!(parsed.answers, vec![json!("Bird"), json!(1), json!(false)]);
        assert!(parse_identity(r#"{"comments":[]}"#).unwrap().is_none());
        for (pointer, bad) in [
            ("/identity/token", json!("")),
            ("/identity/options/1/key", json!("main")),
            ("/identity/options/1/label", json!("Main profile")),
            ("/identity/options/1/selected", json!(true)),
            ("/identity/options/0/enabled", json!("yes")),
            ("/identity/fields/0/kind", json!("password")),
            ("/identity/fields/1/choices", json!(["Blue", "Blue"])),
            ("/identity/answers", json!(["Bird",2,false])),
            ("/identity/answers", json!(["Bird",-1,false])),
            ("/identity/answers", json!(["Bird",0.5,false])),
            ("/identity/answers", json!(["Bird",1,"yes"])),
            ("/identity/answers", json!(["Bird"])),
            ("/identity/answers", json!(["x".repeat(10_001),1,false])),
            ("/identity/error", json!(false)),
            ("/identity/token", json!("x".repeat(257))),
            ("/identity/options/0/label", json!("Main\u{0}profile")),
            ("/identity/options", json!(vec![json!({}); 31])),
            ("/identity/fields", json!(vec![json!({}); 31])),
            ("/identity/fields/1/choices", json!(vec!["Blue"; 101])),
        ] {
            let mut invalid = panel.clone();
            *invalid.pointer_mut(pointer).unwrap() = bad;
            assert!(parse_identity(&invalid.to_string()).is_err(), "{pointer}");
        }
        let mut unanswered = panel.clone();
        unanswered["identity"]["answers"] = json!([null, null, null]);
        assert!(parse_identity(&unanswered.to_string()).is_ok());
        let mut locked = panel;
        locked["identity"]["options"] = json!([]);
        locked["identity"]["fields"] = json!([]);
        locked["identity"]["answers"] = json!([]);
        assert!(parse_identity(&locked.to_string()).is_ok());
    }

    #[test]
    fn comment_identity_metadata_is_optional_and_strict() {
        let mut value = json!({"url":"https://www.facebook.com/groups/1/posts/2",
            "author":"A","time":"","text":"Body","comments":[]});
        assert!(parse_detail(&value.to_string()).unwrap().comment_identity.is_none());
        value["comment_identity"] = json!({"label":"Anonymous member","can_change":false,"reason":"Locked for this post"});
        let identity = parse_detail(&value.to_string()).unwrap().comment_identity.unwrap();
        assert_eq!(identity.label, "Anonymous member");
        assert!(!identity.can_change);
        assert_eq!(identity.reason, "Locked for this post");
        for bad in [json!({"label":"","can_change":true,"reason":""}),
            json!({"label":"Main","can_change":"yes","reason":""}),
            json!({"label":"Main","can_change":true,"reason":false})] {
            value["comment_identity"] = bad;
            assert!(parse_detail(&value.to_string()).is_err());
        }
    }

    #[test]
    fn a_partly_loaded_thread_is_flagged_not_fatal() {
        let mut value = json!({"url":"https://www.facebook.com/a/posts/1","author":"A","time":"","text":"Body","comments":[]});
        assert!(!parse_detail(&value.to_string()).unwrap().comments_incomplete);
        value["comments_incomplete"] = true.into();
        assert!(parse_detail(&value.to_string()).unwrap().comments_incomplete);
    }

    #[test]
    fn post_detail_keeps_the_accounts_reaction_when_exposed() {
        let mut value = serde_json::json!({"url":"https://www.facebook.com/a/posts/1","author":"A","time":"1h","text":"Body","comments":[]});
        assert_eq!(parse_detail(&value.to_string()).unwrap().reaction, None);
        value["reaction_label"] = "Remove Wow from A's post".into();
        value["reaction_pressed"] = true.into();
        assert_eq!(parse_detail(&value.to_string()).unwrap().reaction.as_deref(), Some("wow"));
    }

    #[test]
    fn participation_is_distinct_from_a_confirmed_comment() {
        let form = parse_participation(r#"{"participation":{"token":"1","text":"Group rules","fields":[{"kind":"choice","prompt":"Live in Hope?","choices":["yes","no"]},{"kind":"text","prompt":"About Hope?","choices":[]},{"kind":"check","prompt":"Agree to rules","choices":[]}]}}"#).unwrap().unwrap();
        assert_eq!(form.fields[0].choices, ["yes", "no"]);
        assert_eq!(form.fields[1].kind, "text");
        assert_eq!(form.fields[2].kind, "check");
        assert!(parse_participation(r#"{"comments":[]}"#).unwrap().is_none());
        for raw in [
            r#"{"participation":{"token":"1","text":"","fields":[]}}"#,
            r#"{"participation":{"token":"1","text":"","fields":[{"kind":"choice","prompt":"Q","choices":[]}]}}"#,
            r#"{"participation":{"token":"1","text":"","fields":[{"kind":"unknown","prompt":"Q","choices":[]}]}}"#,
        ] {
            assert!(parse_participation(raw).is_err());
        }
    }

    #[test]
    fn only_lost_pages_allow_preparation_recovery() {
        assert!(page_lost("page expired or unknown"));
        assert!(page_lost("Post changed or reader expired. Refresh or reopen the post."));
        assert!(!page_lost("Submission was not confirmed in the selected thread."));
        assert!(!page_lost("The Facebook editor already contains a draft."));
    }

    #[test]
    fn a_comment_link_to_a_profile_is_dropped_not_fatal() {
        let detail = parse_detail(r#"{"url":"https://www.facebook.com/reel/1/","author":"A","time":"","text":"Reel","comments":[{"id":"c1","author":"B","time":"7 h","text":"Hi","parent_id":null,"url":"https://www.facebook.com/someone?comment_id=Y29t&__tn__=R"}]}"#).unwrap();
        assert_eq!(detail.comments.len(), 1);
        assert_eq!(detail.comments[0].url, None);
    }

    #[test]
    fn comment_links_parse_and_bad_rows_are_dropped() {
        let detail = parse_detail(r#"{"url":"https://www.facebook.com/a/posts/1","author":"A","time":"","text":"Post","comments":[{"id":"c1","author":"B","time":"7 h","text":"see this","parent_id":null,"url":null,"links":[{"label":"Example","url":"https://example.com/story"},{"label":"Bad","url":"javascript:alert(1)"},{"label":"Worse","url":"https://exa mple.com"}]},{"id":"c2","author":"C","time":"8 h","text":"no links field","parent_id":null,"url":null}]}"#).unwrap();
        assert_eq!(
            detail.comments[0].links,
            [Link {
                label: "Example".to_owned(),
                url: "https://example.com/story".to_owned(),
                profile: None,
            }]
        );
        assert!(detail.comments[1].links.is_empty());
    }

    #[test]
    fn header_profile_links_are_named_and_keep_their_path() {
        // A group post sharing a page's post: the reader can open the page.
        let detail = parse_detail(r#"{"url":"https://www.facebook.com/groups/1/posts/2","author":"A","time":"","text":"Post","comments":[],"links":[{"label":"The Sibling Groupchat","url":"https://www.facebook.com/profile.php?id=615","profile":"/profile.php?id=615"}]}"#).unwrap();
        let link = &detail.links[0];
        assert_eq!(link.label, "Profile of The Sibling Groupchat");
        assert_eq!(link.profile.as_deref(), Some("/profile.php?id=615"));
    }

    use super::*;

    #[test]
    fn downloaded_photos_keep_the_format_of_their_bytes() {
        let page = "https://www.facebook.com/photo/?fbid=42";
        assert_eq!(
            photo_path(page, b"\x89PNG\r\n\x1a\n").file_name().unwrap(),
            "blindfb-photo-42.png"
        );
        assert_eq!(
            photo_path(page, b"\xff\xd8\xff").file_name().unwrap(),
            "blindfb-photo-42.jpg"
        );
    }

    #[test]
    fn only_facebook_photo_pages_and_image_servers_reach_the_photo_viewer() {
        assert!(is_photo_url("https://www.facebook.com/photo/?fbid=1183312084342526&set=pcb.9"));
        assert!(is_photo_url("https://www.facebook.com/photo.php?fbid=12"));
        assert!(!is_photo_url("https://www.facebook.com/photo/?fbid="));
        assert!(!is_photo_url("https://www.facebook.com/a/posts/1"));
        assert!(!is_photo_url("https://example.org/photo/?fbid=1"));
        assert!(photo_source("https://scontent-sea1-1.xx.fbcdn.net/v/t39/1_n.jpg?stp=dst-jpg_tt6"));
        assert!(!photo_source("http://scontent.xx.fbcdn.net/1.jpg"));
        assert!(!photo_source("https://fbcdn.net.example.org/1.jpg"));
        assert!(!photo_source("data:image/png;base64,AAAA"));
        assert_eq!(photo_id("https://www.facebook.com/photo/?fbid=12&set=pcb.9"), "12");
        assert_eq!(photo_id("https://www.facebook.com/photo.php?set=a.1&fbid=7"), "7");
        assert_eq!(photo_id("https://www.facebook.com/a/posts/1"), "");
        assert!(PHOTO_SCRIPT.ends_with("(STEP)"), "the step goes in as the script's argument");
    }

    #[test]
    fn links_put_external_pages_first_and_the_current_post_last() {
        let post = "https://www.facebook.com/a/posts/1";
        let data = json!({"url":post,"author":"A","time":"","text":"","comments":[],"links":[
            {"label":"Shared post","url":"https://www.facebook.com/b/posts/2"},
            {"label":"Current post duplicate","url":format!("{post}/")},
            {"label":"Article","url":"https://example.org/story"},
            {"label":"Another article","url":"https://facebook.com.example.org/story"}
        ]});
        let links = parse_detail(&data.to_string()).unwrap().links;
        assert_eq!(
            links
                .iter()
                .map(|link| link.label.as_str())
                .collect::<Vec<_>>(),
            [
                "Article",
                "Another article",
                "Shared post",
                "Full post on Facebook"
            ]
        );
        assert_eq!(links.last().unwrap().url, post);
    }

    #[test]
    fn current_post_aliases_are_removed_but_comment_and_other_post_links_remain() {
        let post = "https://www.facebook.com/a/posts/1";
        let urls = [
            "https://m.facebook.com/a/posts/1?ref=share#fragment",
            "https://www.facebook.com/a/posts/1?__cft__[0]=tracking&fbclid=tracking",
            "https://www.facebook.com/a/posts/1?comment_id=3",
            "https://www.facebook.com/a/posts/2",
        ];
        let links = urls
            .iter()
            .map(|url| Link {
                label: (*url).to_owned(),
                url: (*url).to_owned(),
                profile: None,
            })
            .collect();
        let ordered = ordered_links(links, post);
        assert_eq!(
            ordered
                .iter()
                .map(|link| link.url.as_str())
                .collect::<Vec<_>>(),
            [urls[2], urls[3], post]
        );
        let post = "https://www.facebook.com/permalink.php?story_fbid=1&id=2";
        let links = vec![Link {
            label: "Other post".into(),
            url: "https://www.facebook.com/permalink.php?story_fbid=3&id=2".into(),
            profile: None,
        }];
        assert_eq!(ordered_links(links, post).len(), 2);
    }

    #[test]
    fn detail_exposes_web_links_and_only_playable_video() {
        let mut data = json!({"url":"https://www.facebook.com/a/posts/1","author":"A","time":"","text":"","comments":[],
            "links":[{"label":"Article","url":"https://example.org/story"},{"label":"Unsafe","url":"file:///secret"}],
            "video":"https://www.facebook.com/reel/123/"});
        let detail = parse_detail(&data.to_string()).unwrap();
        assert_eq!(
            detail.links[0],
            Link {
                label: "Article".to_owned(),
                url: "https://example.org/story".to_owned(),
                profile: None,
            }
        );
        assert_eq!(
            detail.links.last().unwrap().url,
            "https://www.facebook.com/a/posts/1"
        );
        assert_eq!(
            detail.video.as_deref(),
            Some("https://www.facebook.com/reel/123/")
        );
        // A YouTube clip shared into a post plays too, without the Facebook session.
        data["video"] = "https://www.youtube.com/watch?v=1".into();
        assert_eq!(
            parse_detail(&data.to_string()).unwrap().video.as_deref(),
            Some("https://www.youtube.com/watch?v=1")
        );
        for bad in [
            "https://example.org/video",
            "https://youtube.com.evil/watch?v=1",
            "file:///etc/passwd",
        ] {
            data["video"] = bad.into();
            assert!(
                parse_detail(&data.to_string()).unwrap().video.is_none(),
                "{bad}"
            );
        }
    }

    #[test]
    fn validates_post_targets_before_browser_access() {
        for bad in [
            "1h",
            "p123",
            "https://facebook.com.evil/posts/1",
            "https://www.facebook.com/",
            "https://www.facebook.com/messages/t/1",
            "https://user@www.facebook.com/a/posts/1",
            "https://www.facebook.com/reel/",
            "https://www.facebook.com/photo/?fbid=not-a-number",
            "https://www.facebook.com/stories/alice/",
            "https://www.facebook.com/stories/123/456/789",
            "https://www.facebook.com/afad/?approval_id=1",
        ] {
            assert!(validate_target(bad).is_err(), "{bad}");
        }
        for good in [
            "https://www.facebook.com/alice/posts/123",
            "https://www.facebook.com/groups/7/posts/8",
            "https://www.facebook.com/permalink.php?story_fbid=1&id=2",
            "https://www.facebook.com/2284937812074776",
            "https://www.facebook.com/reel/1413444364110358/",
            "https://www.facebook.com/somepage/videos/123/",
            "https://www.facebook.com/videos/123/",
            "https://www.facebook.com/watch/?v=123",
            "https://www.facebook.com/photo/?fbid=1&set=a.5",
            "https://www.facebook.com/photo.php?fbid=1",
            "https://www.facebook.com/stories/10156970495512889/",
            "https://www.facebook.com/stories/10156970495512889/987654321/?source=notification",
        ] {
            assert!(validate_target(good).is_ok(), "{good}");
        }
        assert_eq!(
            reader_url("/photo/?fbid=1&set=pcb.22").as_deref(),
            Some("https://www.facebook.com/22")
        );
        assert_eq!(
            reader_url("/photo/?fbid=1&set=gm.33&idorvanity=4").as_deref(),
            Some("https://www.facebook.com/33")
        );
        assert_eq!(
            reader_url("/photo/?fbid=1&set=a.5").as_deref(),
            Some("https://www.facebook.com/photo/?fbid=1&set=a.5")
        );
        assert_eq!(
            reader_url("/photo.php?fbid=1&set=pcb.22").as_deref(),
            Some("https://www.facebook.com/22")
        );
        assert_eq!(reader_url("/2284937812074776/x"), None);
        assert_eq!(
            reader_url("/stories/10156970495512889/?source=notification").as_deref(),
            Some("https://www.facebook.com/stories/10156970495512889/?source=notification")
        );
        assert!(super::is_story_url("https://www.facebook.com/stories/123/456"));
        assert!(!super::is_story_url("https://www.facebook.com/alice/posts/123"));
        assert!(reader_url("/alice/posts/pfbid0x").is_some());
        // Group window rows (`posts <group>`) carry relative links.
        assert_eq!(
            reader_url("/groups/aiofanclub/posts/4662680307309535/").as_deref(),
            Some("https://www.facebook.com/groups/aiofanclub/posts/4662680307309535/")
        );
    }

    #[test]
    fn group_url_only_comes_from_group_posts() {
        assert_eq!(
            group_url("https://www.facebook.com/groups/123/posts/999"),
            Some("https://www.facebook.com/groups/123".to_owned())
        );
        assert_eq!(
            group_url("https://www.facebook.com/groups/vanity/permalink/55?x=1"),
            Some("https://www.facebook.com/groups/vanity".to_owned())
        );
        assert_eq!(
            group_url("/groups/7/?post_id=8"),
            Some("https://www.facebook.com/groups/7".to_owned()),
        );
        assert_eq!(group_url("https://www.facebook.com/jdoe/posts/1"), None);
        assert_eq!(group_url("https://example.com/groups/7"), None);
        assert_eq!(group_url("p3k9a"), None);
        assert_eq!(group_url(""), None);
    }

    #[test]
    fn group_notifications_resolve_posts_and_keep_comment_identity() {
        assert_eq!(
            reader_url("/groups/7/?post_id=8&comment_id=9&reply_comment_id=10&notif_id=11")
                .as_deref(),
            Some("https://www.facebook.com/groups/7/posts/8?comment_id=9&reply_comment_id=10")
        );
        assert_eq!(
            reader_url("/groups/aisaas/?multi_permalinks=12%2C13&notif_t=group_highlights")
                .as_deref(),
            Some("https://www.facebook.com/groups/aisaas/posts/12")
        );
        assert!(reader_url("/groups/7/?post_id=invalid").is_none());
    }

    #[test]
    fn several_posts_notifications_open_the_posts_list() {
        // Live 2026-11-12: Facebook links only the first of the batch.
        assert_eq!(
            notification_posts(
                "Maria Saieva shared 9 posts.",
                "/maria.s.kovacs.3/posts/pfbid0sy?notif_id=1&notif_t=close_friend_activity&ref=notif"
            ),
            Some(NotificationPosts::Person("/maria.s.kovacs.3".to_owned()))
        );
        assert_eq!(
            notification_posts(
                "Ann shared 3 posts.",
                "/permalink.php?story_fbid=pfbid02&id=61573851815718&notif_t=close_friend_activity"
            ),
            Some(NotificationPosts::Person("/profile.php?id=61573851815718".to_owned()))
        );
        assert_eq!(
            notification_posts(
                "Disabled People who want Equality has 5 new posts.",
                "/groups/466408572614151/?multi_permalinks=11%2C12%2C13&notif_t=group_activity"
            ),
            Some(NotificationPosts::Group(
                "https://www.facebook.com/groups/466408572614151".to_owned()
            ))
        );
        // One post, or no count: the reader opens it as before.
        for (text, target) in [
            ("Group has a new post.", "/groups/7/?multi_permalinks=12&notif_t=group_activity"),
            ("Maria shared a post.", "/m/posts/1?notif_t=close_friend_activity"),
            ("Maria shared 1 post.", "/m/posts/1?notif_t=close_friend_activity"),
            ("Bob commented 3 times.", "/b/posts/1?notif_t=feedback_reaction_generic"),
        ] {
            assert_eq!(notification_posts(text, target), None, "{text}");
        }
    }

    #[test]
    fn validates_long_threads_and_shared_ancestors() {
        let comments: Vec<_> = (0..1000)
            .map(|i| {
                serde_json::json!({
                    "id": i.to_string(), "author": "A", "time": "now", "text": "reply",
                    "parent_id": (i > 0).then(|| (i - 1).to_string()), "url": null
                })
            })
            .collect();
        let mut data = serde_json::json!({
            "url": "https://www.facebook.com/a/posts/1", "author": "A",
            "time": "now", "text": "post", "comments": comments
        });
        assert_eq!(
            parse_detail(&data.to_string()).unwrap().comments.len(),
            1000
        );
        data["comments"][0]["parent_id"] = "999".into();
        assert!(parse_detail(&data.to_string())
            .unwrap_err()
            .contains("cyclic"));
        data["comments"][0]["parent_id"] = "missing".into();
        assert!(parse_detail(&data.to_string())
            .unwrap_err()
            .contains("missing parent"));
    }

    #[test]
    fn preserves_full_text_and_thread_identity() {
        let text = "long comment ".repeat(100);
        let data = serde_json::json!({"url":"https://www.facebook.com/a/posts/1","author":"A","time":"now","text":text,"comments":[
            {"id":"1","author":"B","time":"now","text":text,"parent_id":null,"url":null},
            {"id":"2","author":"C","time":"now","text":"reply","parent_id":"1","url":null}
        ]});
        let detail = parse_detail(&data.to_string()).unwrap();
        assert_eq!(detail.text, text);
        assert_eq!(detail.comments[0].text, text);
        assert_eq!(detail.comments[1].parent_id.as_deref(), Some("1"));
        let mut bad = data.clone();
        bad["comments"][1]["id"] = "1".into();
        assert!(parse_detail(&bad.to_string()).is_err());
        bad = data.clone();
        bad["comments"][1]["parent_id"] = "missing".into();
        assert!(parse_detail(&bad.to_string()).is_err());
        bad = data;
        bad["comments"][0]["parent_id"] = "2".into();
        assert!(parse_detail(&bad.to_string()).is_err());
        assert!(parse_detail("{}").is_err());
    }
}
