//! Image descriptions from the user's own OpenRouter key. No key ships with
//! BlindFB: the user pastes theirs under File, Settings, and it is stored
//! only in BlindFB's data folder on their machine. The key is never logged
//! (the debug log records backend commands, and this call is not one).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use patois::t;
use serde_json::{json, Value};

use crate::backend::data_dir;
use crate::tf;

/// The models offered in Settings, cheapest first. All take image input on
/// OpenRouter (checked against its live model list, 2026-12-05): DeepSeek
/// V4.1 Flash (the dated build is the cheapest vision model there, about
/// US$0.0005 per described photo), then Xiaomi's MiMo-V2.6-Pro.
pub const MODELS: [(&str, &str); 3] = [
    (
        "deepseek/deepseek-v4.1-flash-1017",
        "DeepSeek V4.1 Flash (cheapest)",
    ),
    ("deepseek/deepseek-v4.1-flash", "DeepSeek V4.1 Flash"),
    ("xiaomi/mimo-v2.6-pro", "Xiaomi MiMo-V2.6-Pro"),
];

pub const DEFAULT_MODEL: &str = MODELS[0].0;

/// Lead with what a blind reader needs to understand the post.
pub const PROMPT: &str =
    "Describe this social media image for a blind reader. Start with one short sentence \
saying what kind of image it is and what matters most, such as the point of a meme, \
what a screenshot shows, or the main subject and action of a photo. If it contains text, \
follow that sentence immediately with a section headed \"Visible text\". Transcribe all \
legible text exactly in reading order, preserving the original language, and mark unreadable \
parts as unreadable. Then give useful visual context, such as who is doing what, expressions, \
relationships, layout, or details that explain the text or joke. Keep decorative details brief. \
If there is no text, skip the transcript. Avoid guessing names, identities, or details.";

fn description_language(locale: &str) -> (&'static str, &'static str) {
    match locale.split(['_', '-']).next() {
        Some("fr") => ("fr", "French"),
        Some("ru") => ("ru", "Russian"),
        Some("et") => ("et", "Estonian"),
        Some("nl") => ("nl", "Dutch"),
        Some("tr") => ("tr", "Turkish"),
        _ => ("en", "English"),
    }
}

fn description_prompt(language: &str) -> String {
    format!("{PROMPT} Write the description, section headings, and unreadable markers in {language}. Keep the image's actual text verbatim in its original language.")
}

fn description_cache_key(key: &str, language: &str) -> String {
    // Existing descriptions were requested in English.
    if language == "en" { key.to_owned() } else { format!("{key}-{language}") }
}

fn key_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("openrouter-key"))
}

fn model_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("describe-model"))
}

/// The user's saved OpenRouter key; None when they have not added one.
pub fn api_key() -> Option<String> {
    read_api_key(&key_path()?)
}

fn read_api_key(path: &Path) -> Option<String> {
    let key = std::fs::read_to_string(path).ok()?;
    let key = key.trim();
    valid_api_key(key).then(|| key.to_owned())
}

fn valid_api_key(key: &str) -> bool {
    key.strip_prefix("sk-or-v1-")
        .is_some_and(|token| token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Remember a replacement for the next start. Blank keeps the saved key. None removes it.
pub fn save_api_key(key: Option<&str>) -> Result<(), String> {
    let path = key_path().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    save_api_key_at(&path, key)
}

fn save_api_key_at(path: &Path, key: Option<&str>) -> Result<(), String> {
    let Some(key) = key.map(str::trim) else {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(tf!("could not save the setting: {error}", error = e)),
        };
    };
    if key.is_empty() {
        return Ok(());
    }
    if !valid_api_key(key) {
        return Err(t("Enter the complete OpenRouter API key."));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    // Finish writing the replacement before touching the existing credential.
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)
        .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    let result = file.write_all(key.as_bytes()).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result.map_err(|e| tf!("could not save the setting: {error}", error = e))
}

/// The model id the user picked in Settings; the cheapest by default.
/// The Settings picker lists every model OpenRouter offers, so any
/// saved id is honoured as written, not only the built-in few.
pub fn model() -> String {
    let saved = model_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|id| id.trim().to_owned());
    match saved {
        Some(id) if !id.is_empty() => id,
        _ => DEFAULT_MODEL.to_owned(),
    }
}

pub fn save_model(id: &str) -> Result<(), String> {
    let path = model_path().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    std::fs::write(&path, id).map_err(|e| tf!("could not save the setting: {error}", error = e))
}

/// One entry of the Settings model picker: a model OpenRouter offers.
/// `vision` says the model accepts image input; the picker marks the
/// ones that do not, since a description request to those can only fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub id: String,
    pub name: String,
    pub vision: bool,
}

/// OpenRouter's free router: routes each request to a free model. It
/// accepts image input (checked against the live model list,
/// 2026-12-05), and Brandon asked for it by name, so the picker pins
/// it first instead of burying it among hundreds of models.
pub const FREE_ROUTER: &str = "openrouter/free";

/// The built-in vision models, available while the live list is loading or offline.
pub fn builtin_choices() -> Vec<ModelChoice> {
    MODELS
        .iter()
        .map(|(id, name)| ModelChoice {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            vision: true,
        })
        .collect()
}

/// The model list out of OpenRouter's `/models` reply: every model,
/// newest first (its `created` timestamp), the free router pinned to
/// the front. A model takes images when its architecture's input
/// modalities include "image".
pub fn parse_models(value: &Value) -> Vec<ModelChoice> {
    let mut rows: Vec<(i64, ModelChoice)> = value["data"]
        .as_array()
        .map(|data| {
            data.iter()
                .filter_map(|row| {
                    let id = row["id"].as_str().filter(|id| !id.is_empty())?;
                    let name = row["name"].as_str().unwrap_or(id);
                    let vision = row["architecture"]["input_modalities"]
                        .as_array()
                        .is_some_and(|inputs| inputs.iter().any(|input| input == "image"));
                    Some((
                        row["created"].as_i64().unwrap_or(0),
                        ModelChoice {
                            id: id.to_owned(),
                            name: name.to_owned(),
                            vision,
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    rows.sort_by_key(|(created, _)| std::cmp::Reverse(*created));
    let mut choices: Vec<ModelChoice> = rows.into_iter().map(|(_, choice)| choice).collect();
    if let Some(free) = choices
        .iter()
        .position(|choice| choice.id == FREE_ROUTER)
        .filter(|index| *index > 0)
    {
        let router = choices.remove(free);
        choices.insert(0, router);
    }
    choices
}

/// Fetch the current OpenRouter model list. Call this on a worker thread.
pub fn fetch_model_choices() -> Option<Vec<ModelChoice>> {
    let mut response = crate::http::agent()
        .get("https://openrouter.ai/api/v1/models")
        .config()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .call()
        .ok()?;
    let body = crate::http::download_body(response.body_mut()).ok()?;
    let value = serde_json::from_slice(&body).ok()?;
    let choices = parse_models(&value);
    (!choices.is_empty()).then_some(choices)
}

/// The picker list with the saved model guaranteed present: a model
/// OpenRouter no longer lists (or one picked while the live list was
/// unreachable) keeps its own row at the front rather than the pick
/// silently changing under the user.
pub fn choices_with_saved(mut choices: Vec<ModelChoice>, saved: &str) -> Vec<ModelChoice> {
    if !saved.is_empty() && !choices.iter().any(|choice| choice.id == saved) {
        choices.insert(
            0,
            ModelChoice {
                id: saved.to_owned(),
                name: saved.to_owned(),
                vision: true,
            },
        );
    }
    choices
}

/// Whether post lists describe their photos on their own. On unless
/// the user turned it off in Settings; it only ever takes effect when
/// a key is saved.
pub fn auto_describe_lists() -> bool {
    let path = match data_dir() {
        Some(dir) => dir.join("describe-auto"),
        None => return true,
    };
    std::fs::read_to_string(path)
        .map(|value| value.trim() != "0")
        .unwrap_or(true)
}

pub fn save_auto_describe_lists(on: bool) -> Result<(), String> {
    let path = data_dir()
        .map(|dir| dir.join("describe-auto"))
        .ok_or_else(|| t("could not find BlindFB's data folder"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    std::fs::write(&path, if on { "1" } else { "0" })
        .map_err(|e| tf!("could not save the setting: {error}", error = e))
}

/// The image format from its first bytes; the formats Facebook photos and
/// screenshots come in.
pub fn media_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if bytes.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

/// Standard base64, no line breaks (what a data URL carries).
pub fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from_be_bytes([0, b[0], b[1], b[2]]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Leave the output budget for the description instead of model reasoning.
fn request_body(model: &str, data_url: &str, prompt: &str) -> Value {
    json!({
        "model": model,
        "messages": [{
            "role": "user",
            "content": [
                {"type": "text", "text": prompt},
                {"type": "image_url", "image_url": {"url": data_url}},
            ],
        }],
        "reasoning": {"enabled": false},
        "max_tokens": 4096,
    })
}

/// The description out of a chat-completions reply, or the service's own
/// error words when it sent an error instead.
pub fn parse_response(value: &Value) -> Result<String, String> {
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(tf!("OpenRouter said: {message}", message = message));
    }
    let text = description_text(value)
        .ok_or_else(|| t("OpenRouter returned an empty description."))?;
    Ok(text.to_owned())
}

fn description_text(value: &Value) -> Option<&str> {
    value["choices"][0]["message"]["content"].as_str().map(str::trim).filter(|text| !text.is_empty())
}

/// Describe one image with the user's key. Blocking; call off the UI thread.
pub fn describe_image(bytes: &[u8], key: &str, model: &str) -> Result<String, String> {
    let (_, language) = description_language(&patois::locale());
    describe_with_prompt(bytes, key, model, &description_prompt(language))
}

/// Draft alternative text for a photo the user is about to post.
pub fn draft_alt_text(bytes: &[u8], key: &str, model: &str) -> Result<String, String> {
    describe_with_prompt(
        bytes,
        key,
        model,
        "Write concise alternative text for a blind reader. Lead with the image's purpose or \
main subject and action. Quote important visible text near the start, then add visual details \
needed to understand it. Avoid guessing details. Return only the alternative text in plain text.",
    )
}

fn describe_with_prompt(bytes: &[u8], key: &str, model: &str, prompt: &str) -> Result<String, String> {
    let media = media_type(bytes)
        .ok_or_else(|| t("That picture's format is not one image descriptions can read."))?;
    let data_url = format!("data:{media};base64,{}", base64_encode(bytes));
    let mut body = request_body(model, &data_url, prompt);
    let value = request_description(&body, key)?;
    if value.get("error").is_none() && description_text(&value).is_none() {
        // Some providers still spend the whole budget on reasoning.
        body["max_tokens"] = json!(8192);
        return parse_response(&request_description(&body, key)?);
    }
    parse_response(&value)
}

fn request_description(body: &Value, key: &str) -> Result<Value, String> {
    let mut response = crate::http::agent()
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", &format!("Bearer {key}"))
        .config()
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .send_json(body)
        .map_err(|e| match e {
            ureq::Error::StatusCode(401 | 403) => {
                t("OpenRouter rejected the API key. Check the key under File, Settings.")
            }
            ureq::Error::StatusCode(402) => t("OpenRouter says this account is out of credit."),
            ureq::Error::StatusCode(429) => {
                t("OpenRouter is limiting requests right now; wait a moment and try again.")
            }
            other => tf!("could not reach OpenRouter: {error}", error = other),
        })?;
    let text = crate::http::download_body(response.body_mut())
        .map_err(|e| tf!("could not read OpenRouter's reply: {error}", error = e))?;
    serde_json::from_slice(&text)
        .map_err(|e| tf!("OpenRouter's reply was not understood: {error}", error = e))
}

/// FNV-1a, a small stable hash: cache file names must not change
/// between runs, which the standard library's hasher does not promise.
fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn cache_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("describe-cache"))
}

/// A photo's cache identity: its Facebook photo id when the page URL
/// carries one, else a hash of the URL itself. The same photo reached
/// from two different posts shares one description.
pub fn image_key(photo_url: &str) -> String {
    let id = crate::posts::photo_id(photo_url);
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("url-{:016x}", fnv1a(photo_url))
    } else {
        format!("photo-{id}")
    }
}

/// The same Facebook story can have profile, group, and query-string permalinks.
pub fn post_cache_key(target: &str) -> String {
    let url = crate::fb::web_url(target);
    if crate::posts::validate_target(&url).is_err() {
        return url;
    }
    let (_, rest) = url.split_once("://").unwrap();
    let (_, rest) = rest.split_once('/').unwrap();
    let rest = rest.split('#').next().unwrap_or(rest);
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    let parameter = |keys: &[&str]| {
        query.split('&').filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| keys.contains(key)).map(|(_, value)| value)
    };
    let (kind, id) = match parts.as_slice() {
        ["photo" | "photo.php"] => ("photo", parameter(&["fbid"])),
        ["watch"] | ["watch", "live"] => ("video", parameter(&["v"])),
        ["reel" | "videos", id] | [_, "videos", id] => ("video", Some(*id)),
        [_, "posts", id] | ["groups", _, "posts" | "permalink", id] => ("post", Some(*id)),
        ["story.php" | "permalink.php"] => ("post", parameter(&["story_fbid"]).or_else(|| parameter(&["fbid"]))),
        [id] => ("post", Some(*id)),
        _ => return url,
    };
    match id.filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric())) {
        Some(id) => format!("{kind}:{id}"),
        None => url,
    }
}

/// A description paid for earlier, from the on-disk cache; results are
/// kept across sessions so an image is never described twice.
pub fn cached_description(key: &str) -> Option<String> {
    let (language, _) = description_language(&patois::locale());
    read_description(&cache_dir()?, &description_cache_key(key, language))
}

fn read_description(dir: &Path, key: &str) -> Option<String> {
    let path = dir.join(format!("{key}.txt"));
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(prioritize_cached_text(text))
    }
}

fn prioritize_cached_text(text: &str) -> String {
    // Older descriptions asked for this heading at the end. Reuse the paid transcript.
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let heading = line.trim_matches(|c: char| c.is_whitespace() || matches!(c, '#' | '*' | ':'));
        if offset > 0 && heading.eq_ignore_ascii_case("Text in the image")
            && !text[offset + line.len()..].trim().is_empty()
        {
            return format!("{}\n\n{}", text[offset..].trim(), text[..offset].trim());
        }
        offset += line.len();
    }
    text.to_owned()
}

fn store_description(key: &str, text: &str) {
    let Some(dir) = cache_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::write(dir.join(format!("{key}.txt")), text);
}

/// The photo page URLs a post was already found to carry, so showing
/// its list again does not reopen the post just to learn them again.
pub fn cached_post_photos(post_url: &str) -> Option<Vec<String>> {
    read_post_photos(&cache_dir()?, post_url)
}

fn post_cache_path(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("post-{:016x}.json", fnv1a(key)))
}

fn read_post_photos(dir: &Path, target: &str) -> Option<Vec<String>> {
    let key = post_cache_key(target);
    let path = post_cache_path(dir, &key);
    let read = |path: &Path| serde_json::from_slice::<Vec<String>>(&std::fs::read(path).ok()?).ok();
    if let Some(photos) = read(&path) {
        return Some(photos);
    }
    // Keep descriptions paid for before the shared story cache was introduced.
    let legacy = post_cache_path(dir, &crate::fb::web_url(target));
    let photos = read(&legacy)?;
    if let Ok(bytes) = serde_json::to_vec(&photos) {
        let _ = std::fs::write(path, bytes);
    }
    Some(photos)
}

fn store_post_photos(post_url: &str, urls: &[String]) {
    let Some(dir) = cache_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(text) = serde_json::to_string(urls) {
        let _ = std::fs::write(
            post_cache_path(&dir, &post_cache_key(post_url)),
            text,
        );
    }
}

/// At most this many photos of one post are described for its list
/// row: a post's first photos carry what it is about, and an album of
/// forty should not queue forty paid calls behind one list.
pub const MAX_POST_PHOTOS: usize = 4;

/// A post's photo page URLs, read by opening the post on the
/// backend's own tab and reading only attachment links. Blocking.
fn post_photo_urls(fb: &crate::Fb, post_url: &str) -> Result<Vec<String>, String> {
    crate::posts::validate_target(post_url)?;
    let raw = fb.run(&["eval", post_url, include_str!("post_scripts/photo-links.js")])?;
    let mut urls: Vec<String> = serde_json::from_str(&raw)
        .map_err(|_| t("Facebook did not show this photo."))?;
    urls.retain(|url| crate::posts::is_photo_url(url));
    urls.truncate(MAX_POST_PHOTOS);
    Ok(urls)
}

/// One photo's description: the cached one when this photo was
/// described before, else download it (through the photo page, like
/// the viewer), describe it, and cache the result. Blocking.
pub fn describe_photo(
    fb: &crate::Fb,
    photo_url: &str,
    key: &str,
    model: &str,
) -> Result<String, String> {
    describe_cached_photo(photo_url, key, model, || {
        let found: Value =
            serde_json::from_str(&crate::posts::photo(fb, photo_url, 0)?).unwrap_or(Value::Null);
        let path = found["path"]
            .as_str()
            .ok_or_else(|| t("Facebook did not show this photo."))?;
        read_photo(Path::new(path))
    })
}

pub fn describe_photo_file(photo_url: &str, path: &Path, key: &str, model: &str) -> Result<String, String> {
    describe_cached_photo(photo_url, key, model, || read_photo(path))
}

fn read_photo(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| tf!("could not read the photo: {error}", error = e))
}

fn describe_cached_photo(
    photo_url: &str,
    key: &str,
    model: &str,
    bytes: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<String, String> {
    let (language, _) = description_language(&patois::locale());
    let id = description_cache_key(&image_key(photo_url), language);
    // A manual request can overlap the list worker for the same photo.
    static PHOTO_GATES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
    let _permit = PHOTO_GATES[fnv1a(&id) as usize % PHOTO_GATES.len()].lock().unwrap();
    if let Some(text) = cache_dir().and_then(|dir| read_description(&dir, &id)) {
        return Ok(text);
    }
    let text = describe_image(&bytes()?, key, model)?;
    store_description(&id, &text);
    Ok(text)
}

/// A complete cached result, including a post known to have no photo.
pub fn cached_post_description(target: &str) -> Option<Option<String>> {
    let dir = cache_dir()?;
    let (language, _) = description_language(&patois::locale());
    cached_post_description_in(&dir, target, language)
}

fn cached_post_description_in(dir: &Path, target: &str, language: &str) -> Option<Option<String>> {
    let url = crate::fb::web_url(target);
    let key = post_cache_key(&url);
    if key.starts_with("video:") {
        // Its cover frame, once looked for: an empty list when it had none.
        if read_post_photos(dir, &url)?.is_empty() {
            return Some(None);
        }
        let text = read_description(dir, &description_cache_key(&image_key(&key), language))?;
        return Some(Some(video_cover_text(&text)));
    }
    let photos = if crate::posts::is_photo_url(&url) {
        vec![url]
    } else {
        read_post_photos(dir, &url)?
    };
    let descriptions = photos.iter()
        .map(|photo| read_description(dir, &description_cache_key(&image_key(photo), language)))
        .collect::<Option<Vec<_>>>()?;
    Some(combine_descriptions(&descriptions))
}

/// Several photos' descriptions as one row text: a single photo reads
/// bare; several are numbered in order.
pub fn combine_descriptions(texts: &[String]) -> Option<String> {
    match texts {
        [] => None,
        [one] => Some(one.clone()),
        many => Some(
            many.iter()
                .enumerate()
                .map(|(index, text)| {
                    tf!("Photo {n}: {text}", n = index + 1, text = text)
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
    }
}

/// The combined description for a list row's target: a photo page
/// describes itself; a post describes each of its photos (up to
/// MAX_POST_PHOTOS). `Ok(None)` when the post carries no photo. A
/// photo that fails is skipped; the error is returned only when every
/// photo failed, and list callers keep even that silent. Blocking;
/// call off the UI thread.
pub fn describe_post(
    fb: &crate::Fb,
    target: &str,
    key: &str,
    model: &str,
) -> Result<Option<String>, String> {
    let target = crate::fb::web_url(target);
    if let Some(description) = cached_post_description(&target) {
        return Ok(description);
    }
    if post_cache_key(&target).starts_with("video:") {
        return describe_video_cover(fb, &target, key, model);
    }
    let photos = if crate::posts::is_photo_url(&target) {
        vec![target.clone()]
    } else {
        // Two views can discover the same post at once.
        static POST_GATES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
        let _permit = POST_GATES[fnv1a(&post_cache_key(&target)) as usize % POST_GATES.len()].lock().unwrap();
        match cached_post_photos(&target) {
            Some(urls) => urls,
            None => {
                let urls = post_photo_urls(fb, &target)?;
                store_post_photos(&target, &urls);
                urls
            }
        }
    };
    let mut texts = Vec::new();
    let mut first_error: Option<String> = None;
    for url in &photos {
        match describe_photo(fb, url, key, model) {
            Ok(text) => texts.push(text),
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    if texts.is_empty() {
        if let Some(error) = first_error {
            return Err(error);
        }
        return Ok(None);
    }
    Ok(combine_descriptions(&texts))
}

fn video_cover_text(text: &str) -> String {
    tf!("Video cover: {text}", text = text)
}

/// A reel or video has no photos, but its cover frame shows what it is about.
/// `Ok(None)` when Facebook shows no cover; that is remembered.
fn describe_video_cover(fb: &crate::Fb, target: &str, key: &str, model: &str) -> Result<Option<String>, String> {
    let video = post_cache_key(target);
    let mut no_cover = false;
    let described = describe_cached_photo(&video, key, model, || {
        let raw = fb.run(&["eval", target, include_str!("post_scripts/video-cover.js")])?;
        let poster = serde_json::from_str::<Option<String>>(raw.trim()).ok().flatten();
        let Some(poster) = poster.filter(|poster| crate::posts::photo_source(poster)) else {
            no_cover = true;
            return Err(t("This post has no photo to describe."));
        };
        let mut response = crate::http::agent()
            .get(&poster)
            .call()
            .map_err(|e| tf!("The photo could not be downloaded: {error}", error = e))?;
        crate::http::download_body(response.body_mut())
            .map_err(|e| tf!("The photo could not be downloaded: {error}", error = e))
    });
    match described {
        Ok(text) => {
            store_post_photos(target, &[video]);
            Ok(Some(video_cover_text(&text)))
        }
        Err(_) if no_cover => {
            store_post_photos(target, &[]);
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_shares_its_attachment_cache_across_facebook_links() {
        let profile = "/alice/posts/123?fbclid=ignored";
        assert_eq!(post_cache_key(profile), post_cache_key("https://m.facebook.com/story.php?story_fbid=123&id=7"));
        assert_eq!(post_cache_key(profile), post_cache_key("/groups/42/permalink/123/"));
        assert_eq!(post_cache_key(profile), post_cache_key("/123"));
        assert_ne!(post_cache_key(profile), post_cache_key("/photo/?fbid=123"));
        assert_ne!(post_cache_key(profile), post_cache_key("/reel/123"));
        assert_ne!(post_cache_key("/alice/posts/pfbidAb"), post_cache_key("/alice/posts/pfbidab"));
    }

    #[test]
    fn an_existing_description_reuses_legacy_attachments_from_another_view() {
        let dir = std::env::temp_dir().join(format!("blindfb-post-cache-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let original = "https://www.facebook.com/alice/posts/123?fbclid=example";
        let alias = "/story.php?story_fbid=123&id=7";
        let legacy = post_cache_path(&dir, original);
        std::fs::write(&legacy, r#"["https://www.facebook.com/photo/?fbid=987"]"#).unwrap();
        std::fs::write(dir.join("photo-987.txt"), "A blue boat.").unwrap();
        assert_eq!(cached_post_description_in(&dir, original, "en"), Some(Some("A blue boat.".to_owned())));
        std::fs::remove_file(legacy).unwrap();
        assert_eq!(cached_post_description_in(&dir, alias, "en"), Some(Some("A blue boat.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, "/photo.php?fbid=987", "en"), Some(Some("A blue boat.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, original, "fr"), None);
        std::fs::write(dir.join("photo-987-fr.txt"), "Un bateau bleu.").unwrap();
        assert_eq!(cached_post_description_in(&dir, original, "fr"), Some(Some("Un bateau bleu.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, "/alice/posts/999", "en"), None);
        // A video: unknown until its cover is looked for, then the cover's description.
        assert_eq!(cached_post_description_in(&dir, "/watch/?v=987", "en"), None);
        let video = post_cache_path(&dir, "video:987");
        std::fs::write(&video, "[]").unwrap();
        assert_eq!(cached_post_description_in(&dir, "/reel/987/", "en"), Some(None));
        std::fs::write(&video, r#"["video:987"]"#).unwrap();
        assert_eq!(cached_post_description_in(&dir, "/reel/987", "en"), None);
        let cover = dir.join(format!("{}.txt", image_key("video:987")));
        std::fs::write(&cover, "A man on a bike.").unwrap();
        assert_eq!(cached_post_description_in(&dir, "/watch/?v=987", "en"), Some(Some("Video cover: A man on a bike.".to_owned())));
        std::fs::remove_file(video).unwrap();
        std::fs::remove_file(cover).unwrap();
        std::fs::remove_file(post_cache_path(&dir, &post_cache_key(original))).unwrap();
        std::fs::remove_file(dir.join("photo-987.txt")).unwrap();
        std::fs::remove_file(dir.join("photo-987-fr.txt")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_truncated_openrouter_key_cannot_replace_a_saved_key() {
        let path = std::env::temp_dir().join(format!("blindfb-key-test-{}", std::process::id()));
        let fixture = format!("sk-or-v1-{}", "a".repeat(64));
        std::fs::write(&path, "x").unwrap();
        assert_eq!(read_api_key(&path), None);
        save_api_key_at(&path, Some(&format!(" {fixture}\n"))).unwrap();
        assert!(save_api_key_at(&path, Some("x")).is_err());
        assert!(save_api_key_at(&path, Some("sk-or-v1-1234")).is_err());
        save_api_key_at(&path, Some(" ")).unwrap();
        assert_eq!(read_api_key(&path).as_deref(), Some(fixture.as_str()));
        save_api_key_at(&path, None).unwrap();
        assert_eq!(read_api_key(&path), None);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(&[0xFF, 0xD8, 0xFF, 0xE0]), "/9j/4A==");
    }

    #[test]
    fn media_types_come_from_the_bytes() {
        assert_eq!(media_type(&[0xFF, 0xD8, 0xFF, 0xE0, 0]), Some("image/jpeg"));
        assert_eq!(media_type(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(media_type(b"GIF89a"), Some("image/gif"));
        assert_eq!(media_type(b"RIFF\x00\x00\x00\x00WEBP"), Some("image/webp"));
        assert_eq!(media_type(b"BMxxxx"), Some("image/bmp"));
        assert_eq!(media_type(b"plain text"), None);
        assert_eq!(media_type(&[]), None);
    }

    #[test]
    fn request_body_asks_for_description_and_transcription() {
        let (_, language) = description_language("ru_RU");
        let prompt = description_prompt(language);
        let body = request_body(DEFAULT_MODEL, "data:image/jpeg;base64,/9j/", &prompt);
        assert_eq!(body["model"], DEFAULT_MODEL);
        assert_eq!(body["reasoning"]["enabled"], false);
        let content = &body["messages"][0]["content"];
        assert!(content[0]["text"].as_str().unwrap().contains("in Russian."));
        assert!(content[0]["text"].as_str().unwrap().contains("verbatim in its original language"));
        assert!(PROMPT.contains("follow that sentence immediately with a section headed \"Visible text\""));
        assert_eq!(
            content[1]["image_url"]["url"],
            "data:image/jpeg;base64,/9j/"
        );
    }

    #[test]
    fn cached_transcripts_move_forward_without_another_request() {
        let description = "A notice in a window.\r\n\r\n## **Text in the image:**\r\nClosed Mondays";
        assert_eq!(
            prioritize_cached_text(description),
            "## **Text in the image:**\r\nClosed Mondays\n\nA notice in a window."
        );
        let current = "A notice about the hours.\n\nVisible text\nClosed Mondays";
        assert_eq!(prioritize_cached_text(current), current);
        let no_text = "A boat on a lake. There is no text in the image.";
        assert_eq!(prioritize_cached_text(no_text), no_text);
    }

    #[test]
    fn responses_parse_and_errors_surface() {
        let ok = json!({"choices": [{"message": {"content": "  A cat on a mat.  "}}]});
        assert_eq!(parse_response(&ok).unwrap(), "A cat on a mat.");
        let err = json!({"error": {"message": "Invalid API key"}});
        assert_eq!(
            parse_response(&err).unwrap_err(),
            "OpenRouter said: Invalid API key"
        );
        assert!(parse_response(&json!({"choices": []})).is_err());
    }

    #[test]
    fn the_default_model_is_the_cheapest_offered() {
        assert_eq!(MODELS[0].0, DEFAULT_MODEL);
        assert!(MODELS.iter().all(|(id, _)| !id.is_empty()));
    }

    #[test]
    fn the_live_model_list_sorts_newest_first_and_pins_the_free_router() {
        let value = json!({"data": [
            {"id": "old/text", "name": "Old Text", "created": 100,
             "architecture": {"input_modalities": ["text"]}},
            {"id": FREE_ROUTER, "name": "Free Models Router", "created": 50,
             "architecture": {"input_modalities": ["text", "image"]}},
            {"id": "new/vision", "name": "New Vision", "created": 300,
             "architecture": {"input_modalities": ["text", "image"]}},
            {"id": "mid/text", "name": "Mid Text", "created": 200,
             "architecture": {"input_modalities": ["text"]}},
        ]});
        let choices = parse_models(&value);
        let ids: Vec<&str> = choices.iter().map(|choice| choice.id.as_str()).collect();
        assert_eq!(ids, [FREE_ROUTER, "new/vision", "mid/text", "old/text"]);
        assert!(choices[0].vision);
        assert!(choices[1].vision);
        assert!(!choices[2].vision);
        assert_eq!(choices[1].name, "New Vision");
        assert!(parse_models(&json!({})).is_empty());
        assert!(parse_models(&json!({"data": []})).is_empty());
    }

    #[test]
    fn a_saved_model_missing_from_the_list_keeps_its_own_row() {
        let choices = choices_with_saved(builtin_choices(), "gone/model");
        assert_eq!(choices[0].id, "gone/model");
        assert_eq!(choices.len(), MODELS.len() + 1);
        let choices = choices_with_saved(builtin_choices(), DEFAULT_MODEL);
        assert_eq!(choices.len(), MODELS.len());
        assert_eq!(choices_with_saved(builtin_choices(), "").len(), MODELS.len());
    }

    #[test]
    fn image_keys_use_the_photo_id_and_stay_stable() {
        assert_eq!(
            image_key("https://www.facebook.com/photo/?fbid=123&set=pcb.9"),
            "photo-123"
        );
        let a = image_key("https://www.facebook.com/photo.php?x=1");
        let b = image_key("https://www.facebook.com/photo.php?x=1");
        assert_eq!(a, b);
        assert!(a.starts_with("url-"));
        assert_ne!(a, image_key("https://www.facebook.com/photo.php?x=2"));
        assert_eq!(fnv1a("same"), fnv1a("same"));
        assert_ne!(fnv1a("one"), fnv1a("two"));
    }

    #[test]
    fn descriptions_combine_numbered_only_when_several() {
        assert_eq!(combine_descriptions(&[]), None);
        assert_eq!(
            combine_descriptions(&["A cat.".to_owned()]),
            Some("A cat.".to_owned())
        );
        assert_eq!(
            combine_descriptions(&["A cat.".to_owned(), "A dog.".to_owned()]),
            Some("Photo 1: A cat. Photo 2: A dog.".to_owned())
        );
    }
}
