//! Image descriptions from the user's own OpenRouter key. No key ships with
//! BlindFB: the user pastes theirs under File, Settings, and it is stored
//! only in BlindFB's data folder on their machine. The key is never logged
//! (the debug log records backend commands, and this call is not one).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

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
        _ => ("en", "English"),
    }
}

fn description_prompt(language: &str) -> String {
    format!("{PROMPT} Write the description, section headings, and unreadable markers in {language}. Keep the image's actual text verbatim in its original language.")
}

/// A description's cache identity beyond the photo itself: a short
/// hash of the model that produced it and the exact prompt it was
/// given (which carries the language). Switching models in Settings —
/// or a prompt improvement shipping in an update — therefore misses
/// every old entry instead of silently reusing another model's words
/// forever; the orphaned files are swept by the cache prune.
fn cache_tag(model: &str, language: &str) -> String {
    let (_, language_name) = description_language(language);
    let prompt = description_prompt(language_name);
    format!("{:08x}", (fnv1a(&format!("{model}\n{prompt}")) >> 32) as u32)
}

fn description_cache_key(key: &str, language: &str, model: &str) -> String {
    let tag = cache_tag(model, language);
    // Existing descriptions were requested in English.
    if language == "en" {
        format!("{key}-m{tag}")
    } else {
        format!("{key}-{language}-m{tag}")
    }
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

/// An error that will keep failing until the user changes something:
/// OpenRouter refused the key (401/403) or the account is out of
/// credit (402). Rate limits and network failures are transient and
/// deliberately not in this class — they clear on their own.
fn failure_is_terminal(error: &str) -> bool {
    error == t("OpenRouter rejected the API key. Check the key under File, Settings.")
        || error == t("OpenRouter says this account is out of credit.")
}

/// The session's latched terminal describe failure, keyed by a hash of
/// the key and model it happened under: while it stands, no further
/// paid describe calls are attempted for that key+model (automatic
/// paths re-queue the same posts on every refresh, and each attempt
/// would be another paid call answered with the same refusal).
/// Changing the key or the model in Settings — or restarting the
/// app — clears it. `notice_pending` is set once per latch so the app
/// can tell the user exactly once.
struct DescribeFailure {
    id: u64,
    reason: String,
    notice_pending: bool,
}

static DESCRIBE_FAILURE: Mutex<Option<DescribeFailure>> = Mutex::new(None);

fn failure_id(key: &str, model: &str) -> u64 {
    fnv1a(&format!("{key}\n{model}"))
}

fn lock_failure() -> std::sync::MutexGuard<'static, Option<DescribeFailure>> {
    DESCRIBE_FAILURE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The reason describing is latched off for this key+model, if it is.
pub fn blocked_reason(key: &str, model: &str) -> Option<String> {
    lock_failure()
        .as_ref()
        .filter(|failure| failure.id == failure_id(key, model))
        .map(|failure| failure.reason.clone())
}

fn note_describe_failure(key: &str, model: &str, error: &str) {
    if !failure_is_terminal(error) {
        return;
    }
    let id = failure_id(key, model);
    let mut slot = lock_failure();
    if slot.as_ref().is_some_and(|failure| failure.id == id) {
        return;
    }
    *slot = Some(DescribeFailure {
        id,
        reason: error.to_owned(),
        notice_pending: true,
    });
}

/// Take the latched failure's reason for a one-time user notice;
/// later calls return None until a different key+model fails.
pub fn take_failure_notice() -> Option<String> {
    let mut slot = lock_failure();
    let failure = slot.as_mut()?;
    if !failure.notice_pending {
        return None;
    }
    failure.notice_pending = false;
    Some(failure.reason.clone())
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
    // A caller with a bare ref (no scheme/host) gets it back unchanged
    // rather than a panic inside a worker.
    let Some((_, rest)) = url.split_once("://") else { return url };
    let Some((_, rest)) = rest.split_once('/') else { return url };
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

/// A cached description older than this is treated as absent (and
/// the file removed): photos do not change, but a bad early result —
/// or a model era the tag no longer distinguishes — must not stick
/// literally forever.
const CACHE_MAX_AGE: Duration = Duration::from_secs(90 * 24 * 60 * 60);

/// The on-disk cache holds at most this many files; storing past the
/// limit sweeps unreachable pre-model-tag files and then evicts the
/// least recently written entries.
const MAX_CACHE_FILES: usize = 5_000;

fn cache_entry_fresh(modified: SystemTime, now: SystemTime) -> bool {
    now.duration_since(modified).map_or(true, |age| age <= CACHE_MAX_AGE)
}

/// A description paid for earlier, from the on-disk cache; results are
/// kept across sessions so an image is never described twice.
pub fn cached_description(key: &str) -> Option<String> {
    let (language, _) = description_language(&patois::locale());
    read_description(&cache_dir()?, &description_cache_key(key, language, &model()))
}

fn read_description(dir: &Path, key: &str) -> Option<String> {
    let path = dir.join(format!("{key}.txt"));
    let modified = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok()?;
    if !cache_entry_fresh(modified, SystemTime::now()) {
        let _ = std::fs::remove_file(&path);
        return None;
    }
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

/// Write a cache file whole or not at all (temp file + rename, the
/// pattern the key writer above uses): a crash mid-write must not
/// leave a truncated file that later reads back as a description.
fn write_cache_file(dir: &Path, name: &str, bytes: &[u8]) {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let temp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&temp, bytes).is_ok() && std::fs::rename(&temp, dir.join(name)).is_ok() {
        return;
    }
    let _ = std::fs::remove_file(&temp);
}

/// Bound the cache dir: delete description files left by the
/// pre-model-tag naming (unreachable under the current key), then, if
/// the dir still holds more than `max_files`, evict the least
/// recently written files until it fits.
fn prune_cache_dir(dir: &Path, max_files: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
        if name.ends_with(".txt") && !name.contains("-m") {
            // Written before cache keys carried the model tag.
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((modified, path));
    }
    if files.len() <= max_files {
        return;
    }
    files.sort_by_key(|(modified, _)| *modified);
    let excess = files.len() - max_files;
    for (_, path) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

fn store_description(key: &str, text: &str) {
    let Some(dir) = cache_dir() else { return };
    store_description_in(&dir, key, text);
}

fn store_description_in(dir: &Path, key: &str, text: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    write_cache_file(dir, &format!("{key}.txt"), text.as_bytes());
    prune_cache_dir(dir, MAX_CACHE_FILES);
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
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            write_cache_file(dir, name, &bytes);
        }
    }
    Some(photos)
}

fn store_post_photos(post_url: &str, urls: &[String]) {
    let Some(dir) = cache_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(text) = serde_json::to_string(urls) {
        let path = post_cache_path(&dir, &post_cache_key(post_url));
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            write_cache_file(&dir, name, text.as_bytes());
        }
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
    let id = description_cache_key(&image_key(photo_url), language, model);
    // A manual request can overlap the list worker for the same photo.
    // A poisoned gate (a describer thread panicked holding it) must not
    // kill every later describe in this bucket: take the guard anyway.
    static PHOTO_GATES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
    let _permit = PHOTO_GATES[fnv1a(&id) as usize % PHOTO_GATES.len()]
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(text) = cache_dir().and_then(|dir| read_description(&dir, &id)) {
        return Ok(text);
    }
    if let Some(reason) = blocked_reason(key, model) {
        return Err(reason);
    }
    let text = match describe_image(&bytes()?, key, model) {
        Ok(text) => text,
        Err(error) => {
            note_describe_failure(key, model, &error);
            return Err(error);
        }
    };
    store_description(&id, &text);
    Ok(text)
}

/// A complete cached result, including a post known to have no photo.
pub fn cached_post_description(target: &str) -> Option<Option<String>> {
    let dir = cache_dir()?;
    let (language, _) = description_language(&patois::locale());
    cached_post_description_in(&dir, target, language, &model())
}

fn cached_post_description_in(dir: &Path, target: &str, language: &str, model: &str) -> Option<Option<String>> {
    let url = crate::fb::web_url(target);
    if post_cache_key(&url).starts_with("video:") {
        return Some(None);
    }
    let photos = if crate::posts::is_photo_url(&url) {
        vec![url]
    } else {
        read_post_photos(dir, &url)?
    };
    let descriptions = photos.iter()
        .map(|photo| read_description(dir, &description_cache_key(&image_key(photo), language, model)))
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
    let photos = if crate::posts::is_photo_url(&target) {
        vec![target.clone()]
    } else {
        // Two views can discover the same post at once. Poison-proof,
        // like the photo gates: a panicked holder must not wedge the bucket.
        static POST_GATES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
        let _permit = POST_GATES[fnv1a(&post_cache_key(&target)) as usize % POST_GATES.len()]
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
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
        let en_file = format!("{}.txt", description_cache_key("photo-987", "en", DEFAULT_MODEL));
        let fr_file = format!("{}.txt", description_cache_key("photo-987", "fr", DEFAULT_MODEL));
        std::fs::write(dir.join(&en_file), "A blue boat.").unwrap();
        assert_eq!(cached_post_description_in(&dir, original, "en", DEFAULT_MODEL), Some(Some("A blue boat.".to_owned())));
        std::fs::remove_file(legacy).unwrap();
        assert_eq!(cached_post_description_in(&dir, alias, "en", DEFAULT_MODEL), Some(Some("A blue boat.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, "/photo.php?fbid=987", "en", DEFAULT_MODEL), Some(Some("A blue boat.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, original, "fr", DEFAULT_MODEL), None);
        std::fs::write(dir.join(&fr_file), "Un bateau bleu.").unwrap();
        assert_eq!(cached_post_description_in(&dir, original, "fr", DEFAULT_MODEL), Some(Some("Un bateau bleu.".to_owned())));
        assert_eq!(cached_post_description_in(&dir, "/alice/posts/999", "en", DEFAULT_MODEL), None);
        assert_eq!(cached_post_description_in(&dir, "/watch/?v=987", "en", DEFAULT_MODEL), Some(None));
        // Another model's descriptions are a different cache entirely.
        assert_eq!(cached_post_description_in(&dir, original, "en", "other/model"), None);
        std::fs::remove_file(post_cache_path(&dir, &post_cache_key(original))).unwrap();
        std::fs::remove_file(dir.join(&en_file)).unwrap();
        std::fs::remove_file(dir.join(&fr_file)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn cache_keys_change_with_the_model() {
        let base = description_cache_key("photo-1", "en", "a/model");
        assert_eq!(base, description_cache_key("photo-1", "en", "a/model"));
        assert_ne!(base, description_cache_key("photo-1", "en", "b/model"));
        assert_ne!(base, description_cache_key("photo-1", "fr", "a/model"));
        assert_ne!(base, description_cache_key("photo-2", "en", "a/model"));
        assert!(base.contains("-m"));
    }

    #[test]
    fn expired_cache_entries_are_missed_and_removed() {
        let dir = std::env::temp_dir().join(format!("blindfb-cache-expiry-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("photo-1-m00000001.txt");
        std::fs::write(&path, "A boat.").unwrap();
        assert_eq!(read_description(&dir, "photo-1-m00000001").as_deref(), Some("A boat."));
        let old = SystemTime::now() - (CACHE_MAX_AGE + Duration::from_secs(60));
        std::fs::File::open(&path).unwrap().set_modified(old).unwrap();
        assert_eq!(read_description(&dir, "photo-1-m00000001"), None);
        assert!(!path.exists());
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn the_prune_sweeps_legacy_files_and_evicts_the_oldest() {
        let dir = std::env::temp_dir().join(format!("blindfb-cache-prune-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let write_at = |name: &str, age_secs: u64| {
            let path = dir.join(name);
            std::fs::write(&path, "x").unwrap();
            std::fs::File::open(&path)
                .unwrap()
                .set_modified(now - Duration::from_secs(age_secs))
                .unwrap();
        };
        write_at("photo-1-m00000001.txt", 10);
        write_at("photo-2-m00000002.txt", 20);
        write_at("photo-3-m00000003.txt", 30);
        write_at("photo-4.txt", 5);
        prune_cache_dir(&dir, 2);
        assert!(dir.join("photo-1-m00000001.txt").exists());
        assert!(dir.join("photo-2-m00000002.txt").exists());
        assert!(!dir.join("photo-3-m00000003.txt").exists());
        assert!(!dir.join("photo-4.txt").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_auth_and_credit_failures_are_terminal() {
        assert!(failure_is_terminal(&t("OpenRouter rejected the API key. Check the key under File, Settings.")));
        assert!(failure_is_terminal(&t("OpenRouter says this account is out of credit.")));
        assert!(!failure_is_terminal(&t("OpenRouter is limiting requests right now; wait a moment and try again.")));
        assert!(!failure_is_terminal("could not reach OpenRouter: timed out"));
    }

    #[test]
    fn a_terminal_failure_latches_for_its_key_and_model_only() {
        let (key, model) = ("sk-or-v1-latch-test", "latch/model");
        assert_eq!(blocked_reason(key, model), None);
        note_describe_failure(key, model, "could not reach OpenRouter: timed out");
        assert_eq!(blocked_reason(key, model), None);
        let credit = t("OpenRouter says this account is out of credit.");
        note_describe_failure(key, model, &credit);
        assert_eq!(blocked_reason(key, model).as_deref(), Some(credit.as_str()));
        assert_eq!(blocked_reason("sk-or-v1-other", model), None);
        assert_eq!(blocked_reason(key, "other/model"), None);
        // The user is told once, not on every refresh.
        assert_eq!(take_failure_notice().as_deref(), Some(credit.as_str()));
        assert_eq!(take_failure_notice(), None);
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
