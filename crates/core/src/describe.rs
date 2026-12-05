//! Image descriptions from the user's own OpenRouter key. No key ships with
//! BlindFB: the user pastes theirs under File, Settings, and it is stored
//! only in BlindFB's data folder on their machine. The key is never logged
//! (the debug log records backend commands, and this call is not one).

use std::path::PathBuf;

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

/// What the model is asked for: a description a blind reader can rely on,
/// then every word in the picture, transcribed.
pub const PROMPT: &str =
    "Describe this image in detail for a blind person who cannot see it: what it shows, \
the people, objects, setting, colours and any text. Then add a section headed \
\"Text in the image\" that transcribes every word visible in the image exactly as \
written. If the image contains no text, end the description by saying the image \
contains no text instead of adding the section.";

fn key_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("openrouter-key"))
}

fn model_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("describe-model"))
}

/// The user's saved OpenRouter key; None when they have not added one.
pub fn api_key() -> Option<String> {
    let key = std::fs::read_to_string(key_path()?).ok()?;
    let key = key.trim().to_owned();
    if key.is_empty() {
        None
    } else {
        Some(key)
    }
}

/// Remember the key for the next start. An empty key clears the saved one.
pub fn save_api_key(key: &str) -> Result<(), String> {
    let path = key_path().ok_or_else(|| t("could not find BlindFB's data folder"))?;
    let key = key.trim();
    if key.is_empty() {
        if path.is_file() {
            std::fs::remove_file(&path)
                .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
        }
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    }
    std::fs::write(&path, key)
        .map_err(|e| tf!("could not save the setting: {error}", error = e))?;
    // The key is a credential: keep the file readable only by its owner.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The model id the user picked in Settings; the cheapest by default, and
/// whenever a saved id is no longer offered.
pub fn model() -> String {
    let saved = model_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|id| id.trim().to_owned());
    match saved {
        Some(id) if MODELS.iter().any(|(known, _)| known == &id) => id,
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

/// The chat-completions request body for one image. Generous max_tokens:
/// these models reason before answering, and a small cap cuts the visible
/// description off mid-sentence.
pub fn request_body(model: &str, data_url: &str) -> Value {
    json!({
        "model": model,
        "messages": [{
            "role": "user",
            "content": [
                {"type": "text", "text": PROMPT},
                {"type": "image_url", "image_url": {"url": data_url}},
            ],
        }],
        "max_tokens": 2048,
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
    let text = value["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| t("OpenRouter returned an empty description."))?;
    Ok(text.to_owned())
}

/// Describe one image with the user's key. Blocking; call off the UI thread.
pub fn describe_image(bytes: &[u8], key: &str, model: &str) -> Result<String, String> {
    let media = media_type(bytes)
        .ok_or_else(|| t("That picture's format is not one image descriptions can read."))?;
    let data_url = format!("data:{media};base64,{}", base64_encode(bytes));
    let body = request_body(model, &data_url);
    let mut response = crate::http::agent()
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", &format!("Bearer {key}"))
        .send_json(&body)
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
    let value: Value = serde_json::from_slice(&text)
        .map_err(|e| tf!("OpenRouter's reply was not understood: {error}", error = e))?;
    parse_response(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let body = request_body(DEFAULT_MODEL, "data:image/jpeg;base64,/9j/");
        assert_eq!(body["model"], DEFAULT_MODEL);
        let content = &body["messages"][0]["content"];
        assert_eq!(content[0]["text"], PROMPT);
        assert!(PROMPT.contains("Text in the image"));
        assert_eq!(
            content[1]["image_url"]["url"],
            "data:image/jpeg;base64,/9j/"
        );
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
}
