//! The `fb` CLI driver.
//!
//! Command surface (from `fb help`): feed, posts, view, profile, friends,
//! search, notifs, chats, read, send, unsend, unlock, post, comment, react,
//! delete, batch, login, status, stop, quit. Voice/video calls are not part
//! of the CLI and therefore not part of BlindFB.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use patois::t;

use crate::tf;

/// One line of `fb` output: the tab-separated fields plus the raw line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub fields: Vec<String>,
    pub raw: String,
    /// A feed post author's profile path (/vanity or /profile.php?id=),
    /// carried on the `au` line the backend prints before the post line.
    /// The author name alone cannot resolve a group post's author: the
    /// group name is merged into it.
    pub author_ref: Option<String>,
    /// The account's own reaction, when Facebook exposed it; never a reaction count.
    pub reaction: Option<String>,
    /// Browsable links carried on `cl` lines after a comment row (the real
    /// targets inside the comment's text), for the details pane's link list.
    pub links: Vec<crate::posts::Link>,
    /// The AI description of the post's photos, written by the app's
    /// background describer when the user has it on; the list label
    /// appends it to the row. Parsers leave it empty.
    pub description: Option<String>,
}

/// Read only the action part of Facebook's label, never reaction words in an author's name.
pub fn own_reaction(label: &str, pressed: Option<bool>) -> Option<&'static str> {
    let label = label.replace('’', "'").to_lowercase();
    if label.starts_with("react with like to ")
        || label.starts_with("réagir avec j'aime à ")
        || label.starts_with("поставить нравится ")
        || (label.starts_with("reageeri kasutaja ") && label.ends_with(" postitusele reaktsiooniga meeldib"))
    {
        return Some("none");
    }
    // Turkish names the reaction first and puts the removal verb last:
    // "Beğen ifadesini <author> gönderisinden kaldır" (remove the Like
    // expression from <author>'s post). The reaction name is the part
    // before "ifadesi"; an author's name after it can never match.
    if let Some(body) = label.strip_suffix(" kaldır") {
        let raw = body.split(" ifadesi").next().unwrap_or(body).trim();
        // Rust lowercases Turkish İ to i + combining dot; normalize it back.
        let name_tr = raw.replace("i\u{307}", "i");
        return match name_tr.as_str() {
            "beğen" => Some("like"),
            "muhteşem" => Some("love"),
            "önemse" => Some("care"),
            "haha" => Some("haha"),
            "inanılmaz" => Some("wow"),
            "üzgün" => Some("sad"),
            "kızgın" => Some("angry"),
            _ => None,
        };
    }
    let mut name = label.split(',').next()?.trim();
    let mut selected = pressed == Some(true);
    for prefix in ["remove ", "retirer ", "supprimer ", "annuler ", "удалить ", "eemalda "] {
        if let Some(rest) = name.strip_prefix(prefix) {
            selected = true;
            name = rest;
            break;
        }
    }
    for separator in [" from ", " de la publication de ", " de la publication d'", " из публикации", " kasutaja "] {
        if let Some((action, _)) = name.split_once(separator) { name = action; }
    }
    // A liked Russian comment: Удалить реакцию "Нравится".
    if selected {
        name = name.strip_prefix("реакцию ").unwrap_or(name).trim_matches(['"', '«', '»']);
    }
    let kind = match name {
        "like" | "liked" | "j'aime" | "thích" | "нравится" | "meeldib" => "like",
        "love" | "j'adore" | "yêu thích" | "супер" | "armastan" => "love",
        "care" | "solidaire" | "thương thương" | "мы вместе" | "hoolin" => "care",
        "haha" | "ха-ха" | "hahaa!" => "haha",
        "wow" | "wouah" | "ух ты!" | "ohhoo!" => "wow",
        "sad" | "triste" | "buồn" | "сочувствую" | "kurb" => "sad",
        "angry" | "en colère" | "grrr" | "phẫn nộ" | "возмутительно" | "vihane" => "angry",
        _ => return None,
    };
    Some(if pressed == Some(false) || (kind == "like" && !selected && name != "liked") { "none" } else { kind })
}

pub fn reaction_button_label(reaction: Option<&str>) -> String {
    let name = match reaction {
        Some("like") => return t("Liked"),
        Some("love") => t("Love"),
        Some("care") => t("Care"),
        Some("haha") => t("Haha"),
        Some("wow") => t("Wow"),
        Some("sad") => t("Sad"),
        Some("angry") => t("Angry"),
        _ => return t("React"),
    };
    tf!("React: {reaction}", reaction = name)
}

impl Record {
    pub fn field(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", String::as_str)
    }

    /// The short ref (`p3k9a`, `c8x2f`, `u1abc`) a record is addressed by, if
    /// it has one. Some feed lines carry `-` instead of a ref; those are
    /// display-only rows (ads and suggestions without a permalink yet).
    pub fn refr(&self) -> Option<&str> {
        let first = self.field(0).trim();
        if first.is_empty() || first == "-" {
            None
        } else {
            Some(first)
        }
    }
}

/// Split `fb` output into records, one per non-empty line.
pub fn parse_records(output: &str) -> Vec<Record> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| Record {
            fields: line.split('\t').map(str::to_owned).collect(),
            raw: line.to_owned(),
            author_ref: None,
            reaction: None,
            links: Vec::new(),
            description: None,
        })
        .collect()
}

/// A chat record's preview and activity status. Backend .97 appends the
/// status (Facebook's own text: "Active now", "Active 5m ago") as a sixth
/// field; older backends end at the preview and the status reads empty.
pub fn chat_preview_status(record: &Record) -> (String, &str) {
    if record.fields.len() >= 6 {
        (
            record.fields[4..record.fields.len() - 1].join(" "),
            record.field(record.fields.len() - 1),
        )
    } else {
        (record.field(4).to_owned(), "")
    }
}

/// Messenger rows keep the stable message ID in field 1 and the readable line in field 0.
pub fn parse_chat_records(output: &str) -> Vec<Record> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (id, text) = line
                .strip_prefix("id\t")
                .and_then(|row| row.split_once('\t'))
                .unwrap_or(("", line));
            Record {
                fields: vec![text.to_owned(), id.to_owned()],
                raw: text.to_owned(),
                author_ref: None,
                reaction: None,
                links: Vec::new(),
                description: None,
            }
        })
        .collect()
}

/// Feed rows (`ref, author, time, counts, text…`) without Facebook's badge
/// text in the author, posts repeated by the feed scroller, or text the
/// page rendered twice back to back.
pub fn parse_feed(output: &str) -> Vec<Record> {
    let squash = |s: &str| s.split_whitespace().collect::<String>();
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    // An `au` line directly before a post line carries that post author's
    // profile path; it is not a row of its own.
    let mut pending_ref: Option<String> = None;
    let mut pending_reaction = None;
    for mut record in parse_records(output) {
        if record.field(0) == "au" {
            pending_ref = Some(record.field(1).to_owned()).filter(|r| !r.is_empty());
            continue;
        }
        if record.field(0) == "ru" {
            let pressed = record.field(2).parse::<bool>().ok();
            pending_reaction = own_reaction(record.field(1), pressed).map(str::to_owned);
            continue;
        }
        record.author_ref = pending_ref.take();
        record.reaction = pending_reaction.take();
        if record.fields.len() >= 5 {
            let mut text = record.fields[4..].join(" ");
            // Text repeated back to back: keep the first half. Only for text long enough to be
            // Facebook's own repeat; "haha" and "bye bye" are what the person wrote.
            let flat = squash(&text);
            let half = flat.len() / 2;
            if half > 10 && flat.is_char_boundary(half) && flat[..half] == flat[half..] {
                let mut kept = 0;
                let cut = text
                    .char_indices()
                    .find(|(_, c)| {
                        if !c.is_whitespace() {
                            kept += c.len_utf8();
                        }
                        kept > half
                    })
                    .map_or(text.len(), |(i, _)| i);
                text = text[..cut].trim_end().to_owned();
            }
            // The backend marks a sponsored post's author " [ad]". The ad's
            // time slot holds only Facebook's "Ad" label, not a time.
            let sponsored = match record.fields[1].strip_suffix(" [ad]") {
                Some(name) => {
                    record.fields[1] = name.to_owned();
                    record.fields[2].clear();
                    true
                }
                None => false,
            };
            let mut author = String::new();
            let mut joined = true;
            let mut parts: Vec<&str> = Vec::new();
            // Facebook renders an author as its parts plus the assembled name
            // ("Yury. Ai / and / Grok by SpaceXAI / Yury. Ai and Grok by
            // SpaceXAI"). The assembled name repeats the parts, so a part
            // contained in a longer one is that same author, not a second one.
            let header = record.field(1);
            let has_status = header.split(" / ").any(|part| part == "Çevrimiçi durum göstergesi");
            let invalid_time = crate::labels::scrambled_feed_time(record.field(2));
            // The backend clock can be a separate localized label (e.g. "Dün, 18:38").
            // Match the header's abbreviation and relative phrase independently.
            let (short, long_time) = if let Some(full) = crate::labels::turkish_time(header, record.field(2)) {
                (record.field(2), Some(full))
            } else {
                let mut pairs = header.split(" / ").filter_map(|part| {
                    crate::labels::turkish_time(header, part).map(|full| (part, Some(full)))
                });
                match (pairs.next(), pairs.next()) {
                    (Some(pair), None) => pair,
                    _ => ("", None),
                }
            };
            // Recover an unambiguous date even if the backend time is corrupted.
            // For healthy short timestamps keep relative minute/hour precision.
            let prefer_date = invalid_time
                || long_time.is_some_and(|time| time.trim_end_matches(',').ends_with(" gün önce"));
            let stamp = if !prefer_date {
                None
            } else if crate::labels::turkish_date(record.field(2)) {
                Some(record.field(2))
            } else {
                let mut dates = header.split(" / ").filter(|part| crate::labels::turkish_date(part));
                dates.next().filter(|_| dates.next().is_none())
            };
            let date_pair = crate::labels::turkish_header_date(header);
            let candidates: Vec<&str> = record.fields[1]
                .split(" / ")
                .filter(|part| Some(*part) != stamp)
                .filter(|part| !date_pair.is_some_and(|(brief, full)| *part == brief || *part == full))
                .map(crate::labels::without_verified_tip)
                .filter(|part| long_time.is_none() || (Some(*part) != long_time
                    && part.trim_end_matches(',') != short.trim_end_matches(',')
                    && !crate::labels::turkish_date(part)))
                .map(crate::labels::without_follow)
                .filter(|part| !part.is_empty())
                .collect();
            for part in candidates.iter().copied() {
                let spelled_out = candidates
                    .iter()
                    .any(|other| other.len() > part.len() && contains_words(other, part));
                let noise = part.is_empty()
                    || (has_status && part == "Aktif")
                    || crate::labels::feed_noise(part)
                    || part.bytes().all(|b| b.is_ascii_digit())
                    || (part.len() > 30 && text.contains(part))
                    || spelled_out
                    || parts.contains(&part);
                if noise {
                    continue;
                }
                parts.push(part);
                if crate::labels::AUTHOR_JOINERS.contains(&part) {
                    author.push(' ');
                    author.push_str(part);
                    joined = true;
                } else {
                    author.push_str(if author.is_empty() {
                        ""
                    } else if joined {
                        " "
                    } else {
                        " / "
                    });
                    author.push_str(part);
                    joined = false;
                }
            }
            if author.contains("ve ile birlikte") {
                author = turkish_companions(author);
            }
            if sponsored {
                // After the name, so the poster stays the first " / " part.
                author.push_str(" / ");
                author.push_str(&t("Sponsored"));
            }
            if let Some(time) = stamp.or(long_time).or_else(|| date_pair.map(|(_, date)| date)) {
                record.fields[2] = time.trim_end_matches(',').to_owned();
            } else if invalid_time {
                record.fields[2].clear();
            }
            record.fields.truncate(4);
            record.fields[1] = author;
            record.fields.push(text);
            record.raw = record.fields.join("\t");
        }
        let key = feed_record_key(&record);
        if seen.insert(key) {
            rows.push(record);
        }
    }
    rows
}

// Facebook exposes the linked count separately from the sentence containing it.
// Only repair one unambiguous pair. Never infer a count from the post body.
fn turkish_companions(author: String) -> String {
    let mut parts: Vec<_> = author.split(" / ").collect();
    let mut counts = parts.iter().enumerate().filter_map(|(i, part)| {
        let n = part.strip_suffix(" diğer kişi")?;
        (n.bytes().all(|b| b.is_ascii_digit()) && n.parse::<u32>().is_ok_and(|v| v > 0))
            .then_some((i, n))
    });
    let Some((index, n)) = counts.next() else { return author };
    if counts.next().is_some() || author.matches(" ve ile birlikte").count() != 1 {
        return author;
    }
    let Some(at) = parts.iter().position(|part| {
        part.trim_end_matches('.').ends_with(" ve ile birlikte")
    }) else { return author };
    let joined = parts[at].replace(" ve ile birlikte", &format!(" ve {n} kişiyle birlikte"));
    parts[at] = &joined;
    parts.remove(index);
    parts.join(" / ")
}

/// Whether `text` holds `part` as whole words: "Andrew" does not hold "and".
fn contains_words(text: &str, part: &str) -> bool {
    text.match_indices(part).any(|(at, _)| {
        !text[..at].ends_with(char::is_alphanumeric)
            && !text[at + part.len()..].starts_with(char::is_alphanumeric)
    })
}

/// Stable identity for a normalized feed row, including alternate photo links.
pub fn feed_record_key(record: &Record) -> String {
    let target = crate::describe::post_cache_key(record.field(0));
    if target.starts_with("post:") || target.starts_with("video:") {
        return target;
    }
    // Alternate photo links can belong to the same post.
    let text = crate::labels::without_see_more(record.field(4))
        .split_whitespace()
        .collect::<String>();
    if text.is_empty() {
        record.raw.clone()
    } else {
        format!("{}\t{text}", record.field(1))
    }
}

/// Keep notification post URLs instead of replacing them with daemon-local references.
pub fn parse_notifications(output: &str) -> Result<Vec<Record>, String> {
    let value: serde_json::Value = serde_json::from_str(output).map_err(|_| {
        t("The backend returned unreadable notifications. Refresh to retry.")
    })?;
    if let Some(error) = value["err"].as_str() {
        return Err(error.to_owned());
    }
    let rows = value["rows"]
        .as_array()
        .ok_or_else(|| t("The backend returned no notification list"))?;
    // One odd row must not empty the whole view: a notification without a
    // target still has text worth reading, and a row whose shape this build
    // does not know is skipped. Only a payload with nothing readable at all
    // is an error.
    let records: Vec<Record> = rows
        .iter()
        .filter_map(|row| {
            let cells = row
                .as_array()
                .filter(|cells| matches!(cells.len(), 4 | 5))?;
            let text: Option<Vec<String>> = cells[..3]
                .iter()
                .map(|cell| cell.as_str().map(str::to_owned))
                .collect();
            let mut fields = text?;
            // A notification with no Facebook target keeps an empty fourth
            // field, which the list marks "(no link)" instead of dying.
            fields.push(cells[3]["v"].as_str().unwrap_or("").to_owned());
            let metadata = cells.get(4).filter(|value| value.is_object());
            if let Some(metadata) = metadata {
                fields.push(metadata.to_string());
            }
            Some(Record {
                raw: fields.join("\t"),
                fields,
                author_ref: None,
                reaction: None,
                links: Vec::new(),
                description: None,
            })
        })
        .collect();
    if records.is_empty() && !rows.is_empty() {
        return Err(t("The backend returned no readable notifications. Refresh to retry."));
    }
    Ok(records)
}


fn notification_path(target: &str) -> &str {
    let target = target.trim().split(['?', '#']).next().unwrap_or_default();
    let Some((scheme, rest)) = target.split_once("://") else { return target };
    let Some((host, _)) = rest.split_once('/') else { return target };
    if matches!(scheme, "https" | "http")
        && matches!(host, "facebook.com" | "www.facebook.com" | "m.facebook.com" | "web.facebook.com")
    {
        &rest[host.len()..]
    } else {
        target
    }
}

/// True for the notifications list's own "See all notifications" end row.
/// Its target is the notifications page itself, not a post, so opening it
/// must grow the list in place (issue #90) instead of routing to the web
/// browser. The row is recognised by its label, or by a bare
/// notifications-page target (no query naming a specific notification),
/// which covers other interface languages.
pub fn is_see_all_notifications(text: &str, target: &str) -> bool {
    let text = text.trim().trim_end_matches(['.', '\u{2026}']).trim();
    if text.eq_ignore_ascii_case("see all notifications") {
        return true;
    }
    // A query names a specific notification, never the bare page.
    if target.contains('?') {
        return false;
    }
    let path = notification_path(target);
    path == "/notifications" || path == "/notifications/"
}

/// A birthday notification: its target is the birthdays page
/// (facebook.com/events/birthdays), the page every birthday
/// notification links to. Unlike the see-all row a query is expected
/// here — it carries the notification's own id — so only the path is
/// compared. The body text is not consulted: it arrives in the
/// account's language, the path does not change.
pub fn is_birthday_notification(target: &str) -> bool {
    let path = notification_path(target);
    path == "/events/birthdays" || path == "/events/birthdays/"
}

pub fn recent_feed_args(count: u32) -> Vec<String> {
    vec![
        "posts".into(),
        "https://www.facebook.com/?filter=all&sk=h_chr".into(),
        "-n".into(),
        count.to_string(),
        "--full".into(),
        "--reaction-state".into(),
        "--urls".into(),
    ]
}

/// Locates and runs the `fb` binary.
#[derive(Debug, Clone)]
pub struct Fb {
    program: PathBuf,
    engine: Option<crate::browsers::Browser>,
}

impl Fb {
    /// Resolution order: `$BLINDFB_FB`, `fb` on `PATH`, `~/.local/bin/fb`,
    /// and next to the BlindFB executable (the installers drop it there).
    pub fn discover() -> Option<Self> {
        if let Ok(path) = std::env::var("BLINDFB_FB") {
            let candidate = PathBuf::from(path);
            if candidate.is_file() {
                return Some(Self::with_program(candidate));
            }
        }
        if let Some(candidate) = crate::backend::managed_bin() {
            if candidate.is_file() {
                return Some(Self::with_program(candidate));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for name in ["fb", "fb.exe"] {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(Self::with_program(candidate));
                    }
                }
            }
        }
        if let Ok(found) = which("fb") {
            return Some(Self::with_program(found));
        }
        if let Some(home) = std::env::var_os("HOME") {
            let candidate = PathBuf::from(home).join(".local").join("bin").join("fb");
            if candidate.is_file() {
                return Some(Self::with_program(candidate));
            }
        }
        None
    }

    pub fn with_program(program: PathBuf) -> Self {
        let engine = if std::env::var_os("FB_CDP").is_some() {
            None
        } else {
            crate::browsers::fallback_engine(&crate::browsers::detect_browsers())
        };
        Self { program, engine }
    }

    pub fn program(&self) -> &PathBuf {
        &self.program
    }

    pub(crate) fn browser_endpoint(&self) -> Result<(u16, String), String> {
        if std::env::var_os("FB_CDP").is_some() {
            return Err(t("Cookie import is unavailable with a custom FB_CDP browser. Sign in directly in that browser instead."));
        }
        if self.engine.is_some() {
            crate::engine::endpoint()
        } else {
            crate::browsers::fb_browser_endpoint()
        }
        .ok_or_else(|| t("the backend browser is not running"))
    }

    /// Run `fb` with `args` and return stdout. On non-zero exit the error is
    /// the CLI's own stderr/stdout text (its messages are short and meant to
    /// be relayed, e.g. "not logged in").
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let started = std::time::Instant::now();
        let result = self.run_unlogged(args);
        let result = if args.first() == Some(&"read")
            && args.last() == Some(&"--ids")
            && result.as_ref().is_err_and(|error| error.contains("unknown option --ids ("))
        {
            // Older custom backends can still read chats. Their rows cannot be quoted by ID.
            self.run_unlogged(&args[..args.len() - 1])
        } else {
            result
        };
        crate::debug::record(args, started, &result);
        result
    }

    /// The browser the backend drives, for the debug report.
    pub fn browser_description(&self) -> String {
        match &self.engine {
            Some(browser) => format!("{browser:?}"),
            None => "the backend's own choice".to_owned(),
        }
    }

    fn run_unlogged(&self, args: &[&str]) -> Result<String, String> {
        if let ["page", page, "eval", script] = args {
            if script.len() > MAX_DIRECT_EVAL {
                let batch = page_eval_batch(page, script)?;
                return page_eval_batch_result(self.run_stdin_unlogged(&["batch", "-"], &batch));
            }
        }
        if self.engine.is_some() && args == ["login", "--visible"] {
            return self.login_visible();
        }
        let output = self
            .command(args)?
            .args(args)
            .output()
            .map_err(|e| {
                tf!(
                    "could not run {program}: {error}",
                    program = self.program.display(),
                    error = e
                )
            })?;
        let result = collect(output);
        if self.engine.is_some() && args == ["quit"] {
            crate::engine::close()?;
        }
        result
    }

    fn command(&self, args: &[&str]) -> Result<Command, String> {
        let mut command = Command::new(&self.program);
        // macOS sign-in imports only the profile the user picked in BlindFB.
        #[cfg(target_os = "macos")]
        command.env("FB_NO_AUTO_IMPORT", "1");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        if let Some(browser) = &self.engine {
            if !matches!(
                args.first(),
                Some(&"stop" | &"quit" | &"help" | &"--version")
            ) {
                let ((port, path), started) = crate::engine::ensure(browser, false)?;
                if started {
                    self.run(&["stop"])?;
                }
                command.env("FB_CDP", format!("ws://127.0.0.1:{port}{path}"));
            }
        }
        Ok(command)
    }

    fn login_visible(&self) -> Result<String, String> {
        let browser = self
            .engine
            .as_ref()
            .ok_or_else(|| t("no dedicated browser selected"))?;
        self.run(&["stop"])?;
        crate::engine::close()?;
        let (endpoint, _) = crate::engine::ensure(browser, true)?;
        let result = self.wait_for_login(&endpoint);
        self.run(&["stop"])?;
        crate::engine::close()?;
        result?;
        // Keep the saved session, then return to a browser window the user cannot close accidentally.
        self.run(&["status"])
    }

    fn wait_for_login(&self, endpoint: &(u16, String)) -> Result<(), String> {
        use crate::browsers::cdp_call;
        // Revoked cookies must not satisfy status before the user signs in again.
        cdp_call(endpoint, "Storage.clearCookies", &serde_json::json!({}))?;
        let target = cdp_call(
            endpoint,
            "Target.createTarget",
            &serde_json::json!({"url": "https://www.facebook.com/"}),
        )?;
        cdp_call(
            endpoint,
            "Target.activateTarget",
            &serde_json::json!({"targetId": target["targetId"]}),
        )?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(900);
        let mut last_error = String::new();
        let mut restarted = false;
        while std::time::Instant::now() < deadline {
            if crate::engine::endpoint().is_none() {
                return Err(t("Sign-in was cancelled: the browser window was closed"));
            }
            let status = self.run(&["status"])?;
            if crate::browsers::signed_in(&status) {
                match self.run(&["profile", "me"]) {
                    Ok(_) => return Ok(()),
                    Err(error) => {
                        last_error = error;
                        if restarted {
                            // Facebook accepted the session — status says
                            // signed in even after a daemon restart — and
                            // only the profile warm-up will not read (a
                            // layout the scrape cannot parse, issue #28).
                            // Do not loop for 15 minutes over a warm-up.
                            return Ok(());
                        }
                        restarted = true;
                        // A checkpoint can leave the daemon's expired-session flag set until restart.
                        self.run(&["stop"])?;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        Err(tf!(
            // TRANSLATORS: "Backend → Sign in" is a menu path; {error} is the backend's last error.
            "Sign-in did not finish within 15 minutes. Use Backend → Sign in to retry. {error}",
            error = last_error
        ))
    }

    /// Run `fb` feeding `input` on stdin (used for `unlock -`, so a Messenger
    /// PIN never appears in a process list).
    pub fn run_stdin(&self, args: &[&str], input: &str) -> Result<String, String> {
        let started = std::time::Instant::now();
        let result = self.run_stdin_unlogged(args, input);
        crate::debug::record(args, started, &result);
        result
    }

    fn run_stdin_unlogged(&self, args: &[&str], input: &str) -> Result<String, String> {
        let mut child = self
            .command(args)?
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                tf!(
                    "could not run {program}: {error}",
                    program = self.program.display(),
                    error = e
                )
            })?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
        let output = child
            .wait_with_output()
            .map_err(|e| {
                tf!(
                    "could not run {program}: {error}",
                    program = self.program.display(),
                    error = e
                )
            })?;
        collect(output)
    }
}

/// Longest page script still passed to `fb` as one argument. Windows caps
/// the whole command line at 32,767 characters; longer scripts go through stdin.
const MAX_DIRECT_EVAL: usize = 16_000;

fn page_eval_batch(page: &str, script: &str) -> Result<String, String> {
    if page.is_empty()
        || page.len() > 32
        || !page.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(t("Invalid backend page name."));
    }
    // A batch splits stdin into lines, then uses shell-style quoting on each line.
    let script = serde_json::to_string(script).expect("a string can always be encoded as JSON");
    Ok(format!("page '{page}' eval 'eval({})'", script.replace('\'', "'\\''")))
}

fn page_eval_batch_result(result: Result<String, String>) -> Result<String, String> {
    // Batch echoes the whole command in its first line. Never return or log it.
    let (output, success) = match result {
        Ok(output) => (output, true),
        Err(error) if error.starts_with("## 1 ") => (error, false),
        Err(error) => return Err(error),
    };
    let Some((_, body)) = output.strip_prefix("## 1 ").and_then(|text| text.split_once('\n')) else {
        return Err(t("The backend returned an invalid reply."));
    };
    if success {
        Ok(body.to_owned())
    } else {
        Err(body.strip_prefix("! error: ").unwrap_or(body).to_owned())
    }
}

fn collect(output: std::process::Output) -> Result<String, String> {
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(if message.is_empty() {
            tf!("fb exited with {status}", status = output.status)
        } else {
            message.to_owned()
        })
    }
}

fn which(name: &str) -> Result<PathBuf, ()> {
    let path_var = std::env::var_os("PATH").ok_or(())?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
        let candidate = dir.join(format!("{name}.exe"));
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(())
}

// --- Command builders: one per `fb` subcommand BlindFB exposes. ---

pub fn feed_args(count: u32, refresh: bool, full: bool, urls: bool) -> Vec<String> {
    let mut args = vec!["feed".to_owned(), "-n".to_owned(), count.to_string(), "--reaction-state".to_owned()];
    if refresh {
        args.push("--refresh".to_owned());
    }
    if full {
        args.push("--full".to_owned());
    }
    if urls {
        args.push("--urls".to_owned());
    }
    args
}

pub fn posts_args(who: &str, count: u32, urls: bool) -> Vec<String> {
    let mut args = vec![
        "posts".to_owned(),
        who.to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--full".to_owned(),
        "--reaction-state".to_owned(),
    ];
    if urls {
        args.push("--urls".to_owned());
    }
    args
}

pub fn saved_args(count: u32) -> Vec<String> {
    vec![
        "saved".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--full".to_owned(),
        "--reaction-state".to_owned(),
        // Rows must carry their post URLs like feed rows do: with a short
        // daemon ref in field 0, `describe_key` finds no web address and
        // photo description silently skips the whole Saved view.
        "--urls".to_owned(),
    ]
}

pub fn view_args(post: &str, comments: u32) -> Vec<String> {
    vec![
        "view".to_owned(),
        post.to_owned(),
        "-n".to_owned(),
        comments.to_string(),
    ]
}

pub fn members_args(group: &str, count: u32, urls: bool) -> Vec<String> {
    let mut args = vec![
        "members".to_owned(),
        group.to_owned(),
        "-n".to_owned(),
        count.to_string(),
    ];
    if urls {
        args.push("--urls".to_owned());
    }
    args
}

pub fn friend_add_args(who: &str) -> Vec<String> {
    vec!["friend-add".to_owned(), who.to_owned()]
}

/// Remove a friend; `who` is a ref or address, never a plain name.
pub fn unfriend_args(who: &str) -> Vec<String> {
    vec!["unfriend".to_owned(), who.to_owned()]
}

/// Follow a profile's public posts without a friend request; `undo` unfollows.
pub fn follow_args(who: &str, undo: bool) -> Vec<String> {
    let mut args = vec!["follow".to_owned(), who.to_owned()];
    if undo {
        args.push("--undo".to_owned());
    }
    args
}

pub fn profile_args(who: &str) -> Vec<String> {
    vec!["profile".to_owned(), who.to_owned()]
}

pub fn friends_args(who: Option<&str>, count: u32) -> Vec<String> {
    let mut args = vec!["friends".to_owned()];
    if let Some(who) = who {
        args.push(who.to_owned());
    }
    args.push("-n".to_owned());
    args.push(count.to_string());
    args
}

pub fn search_args(query: &str, kind: Option<&str>, count: u32) -> Vec<String> {
    let mut args = vec!["search".to_owned()];
    if let Some(kind) = kind {
        args.push("--type".to_owned());
        args.push(kind.to_owned());
    }
    args.push("-n".to_owned());
    args.push(count.to_string());
    // After `--`: words such as "-5 degrees" are not options.
    args.extend(["--".to_owned(), query.to_owned()]);
    args
}

pub fn notifs_args(count: u32) -> Vec<String> {
    vec![
        "eval".to_owned(),
        "https://www.facebook.com/notifications/".to_owned(),
        format!("{};window.__fb.notifs({count}).then(out=>JSON.stringify({{...out,rows:out.rows.map(row=>{{if(!window.__blindfbLabels.manyReels.test(row[2]))return row;const metadata=window.__blindfbReels.notificationNow(new URL(row[3].v,window.location.origin).href);return metadata?[...row,metadata]:row}})}}))", concat!(include_str!("post_scripts/labels.js"), include_str!("reels.js"))),
    ]
}

/// Shared by list workers for one backend session. Only a language code
/// and expiry are retained, never a chat row or the backend response.
#[derive(Default)]
pub struct ChatLanguage(std::sync::Mutex<Option<(std::time::Instant, &'static str)>>);

impl ChatLanguage {
    pub fn localize(&self, fb: &Fb, rows: String) -> String {
        self.localize_with(rows, &patois::locale(), std::time::Instant::now, || {
            fb.run(&["eval", "https://www.facebook.com/", "document.documentElement.lang"]).ok()
        })
    }

    fn localize_with(
        &self,
        rows: String,
        ui: &str,
        now: impl Fn() -> std::time::Instant,
        fetch: impl FnOnce() -> Option<String>,
    ) -> String {
        // Do not load a page for dates, absolute times or an empty inbox.
        if ui.split(['-', '_']).next() != Some("tr") || !rows.lines().any(|line| {
            let mut parts = line.splitn(4, '\t');
            let Some(time) = parts.nth(2) else { return false };
            parts.next().is_some() && ["tr", "en"].iter().any(|page| {
                crate::posts::display_time(time.to_owned(), page, ui) != time
            })
        }) {
            return rows;
        }

        // Serialize only language discovery so simultaneous views issue one probe.
        let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let page = match *cache {
            Some((until, code)) if now() < until => code,
            _ => {
                let lang = fetch().unwrap_or_default();
                let code = match lang.trim().trim_matches('"').split(['-', '_']).next() {
                    Some("tr") => "tr",
                    Some("en") => "en",
                    _ => "",
                };
                let seconds = if code.is_empty() { 15 } else { 300 };
                *cache = Some((now() + std::time::Duration::from_secs(seconds), code));
                code
            }
        };
        drop(cache);
        if page.is_empty() { rows } else { chat_times(&rows, page, ui) }
    }
}

#[test]
fn chat_language_reuses_only_the_current_session_and_expires() {
    let cache = ChatLanguage::default();
    let start = std::time::Instant::now();
    let row = "c1\te\t17h\tAda\t17h";
    let calls = std::cell::Cell::new(0);
    let run = |cache: &ChatLanguage, seconds, code: &str| {
        cache.localize_with(row.into(), "tr", || start + std::time::Duration::from_secs(seconds), || {
            calls.set(calls.get() + 1);
            Some(code.into())
        })
    };
    for i in 0..10 {
        assert!(run(&cache, i, "\"tr-TR\"\n").contains("17 hafta önce"));
    }
    assert_eq!(calls.get(), 1);
    assert!(run(&cache, 300, "en_US").contains("17 saat önce"));
    assert_eq!(calls.get(), 2);
    assert_eq!(run(&ChatLanguage::default(), 301, ""), row);
    assert_eq!(calls.get(), 3);
}

#[test]
fn chat_language_skips_unneeded_queries_and_retries_failures() {
    let cache = ChatLanguage::default();
    let start = std::time::Instant::now();
    for (row, ui) in [("c\te\t12:34\tAda\t17h", "tr"), ("", "tr"), ("c\te\t1h\tAda", "en")] {
        assert_eq!(cache.localize_with(row.into(), ui, || start, || panic!()), row);
    }
    let row = "c\te\t1h\tAda";
    assert_eq!(cache.localize_with(row.into(), "tr", || start, || None), row);
    assert_eq!(cache.localize_with(row.into(), "tr", || start, || panic!()), row);
    let later = || start + std::time::Duration::from_secs(15);
    assert!(cache.localize_with(row.into(), "tr", later, || Some("tr".into())).contains("1 hafta önce"));
}

fn chat_times(rows: &str, page: &str, ui: &str) -> String {
    rows.split_inclusive('\n').map(|line| {
        let mut fields = line.splitn(4, '\t');
        let (Some(id), Some(flags), Some(time), Some(rest)) =
            (fields.next(), fields.next(), fields.next(), fields.next()) else {
            return line.to_owned();
        };
        let time = crate::posts::display_time(time.to_owned(), page, ui);
        format!("{id}\t{flags}\t{time}\t{rest}")
    }).collect()
}

#[test]
fn chat_times_preserve_messages_and_unknown_languages() {
    let row = "c1\te\t17h\tAda\t17h\t\r\nshort\n";
    assert_eq!(chat_times(row, "tr-TR", "tr"), "c1\te\t17 hafta önce\tAda\t17h\t\r\nshort\n");
    assert_eq!(chat_times(row, "en", "tr"), "c1\te\t17 saat önce\tAda\t17h\t\r\nshort\n");
    assert_eq!(chat_times(row, "", "tr"), row);
    assert_eq!(chat_times(row, "tr", "en"), row);
}

pub fn chats_args(count: u32, unread_only: bool) -> Vec<String> {
    let mut args = vec!["chats".to_owned(), "-n".to_owned(), count.to_string()];
    if unread_only {
        args.push("--unread".to_owned());
    }
    args
}

/// The members of a group chat, from its details panel.
pub fn chatmembers_args(chat: &str) -> Vec<String> {
    vec!["chatmembers".to_owned(), chat.to_owned()]
}

/// Delete one chat permanently from the inbox list.
pub fn deletechat_args(chat: &str) -> Vec<String> {
    vec!["deletechat".to_owned(), chat.to_owned()]
}

/// Archive one chat: the backend moves it from the inbox to the archived view.
pub fn archive_args(chat: &str) -> Vec<String> {
    vec!["archive".to_owned(), chat.to_owned()]
}

/// The active contacts view: the inbox chats Facebook shows an activity
/// status for ("Active now", "Active 5m ago"), newest first.
pub fn active_chats_args(count: u32) -> Vec<String> {
    vec![
        "chats".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--active".to_owned(),
    ]
}

/// The archived chats view: same list shape as the inbox, another page.
/// `fb pokes -n N`: who poked you, plus suggested pokes.
pub fn pokes_args(count: u32) -> Vec<String> {
    vec!["pokes".to_owned(), "-n".to_owned(), count.to_string()]
}

/// `fb poke <who>`: poke a person back (or poke a suggested friend).
/// The app passes the profile URL when the row has one, else the name.
pub fn poke_args(who: &str) -> Vec<String> {
    vec!["poke".to_owned(), "--".to_owned(), who.to_owned()]
}

/// `fb birthdays -n N`: today's and upcoming birthdays.
pub fn birthdays_args(count: u32) -> Vec<String> {
    vec!["birthdays".to_owned(), "-n".to_owned(), count.to_string()]
}

/// `fb birthday-wish <who> <message>`: post a birthday wish from the
/// birthdays page. The app passes the profile URL when the row has
/// one, else the name; the message travels as one argument, like a
/// comment's text.
pub fn birthday_wish_args(who: &str, message: &str) -> Vec<String> {
    vec!["birthday-wish".to_owned(), "--".to_owned(), who.to_owned(), message.to_owned()]
}

pub fn archived_chats_args(count: u32) -> Vec<String> {
    vec![
        "chats".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--archived".to_owned(),
    ]
}

pub fn read_args(chat: &str, count: u32) -> Vec<String> {
    vec![
        "read".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--ids".to_owned(),
        "--".to_owned(),
        chat.to_owned(),
    ]
}

/// The whole history of a chat, oldest first: the backend scrolls to the
/// start of the conversation and ends with a `# all` / `# more` marker.
pub fn read_all_args(chat: &str) -> Vec<String> {
    vec!["read".to_owned(), "--all".to_owned(), "--ids".to_owned(), "--".to_owned(), chat.to_owned()]
}

pub fn send_args(chat: &str, text: &str, files: &[String]) -> Vec<String> {
    let mut args = vec!["send".to_owned()];
    args.extend(files.iter().map(|file| format!("--file={file}")));
    // Message text can look like a CLI flag, including --dry.
    args.extend(["--".to_owned(), chat.to_owned(), text.to_owned()]);
    args
}

pub fn msg_react_args(
    chat: &str,
    reaction: &str,
    match_text: Option<&str>,
    nth: usize,
) -> Vec<String> {
    let mut args = vec!["msgreact".to_owned()];
    if let Some(text) = match_text {
        args.push(format!("--match={text}"));
    }
    // --nth counts matches from the newest (0 = the newest): how a
    // caller showing a list names an older duplicate exactly.
    if nth > 0 {
        args.push("--nth".to_owned());
        args.push(nth.to_string());
    }
    args.extend(["--".to_owned(), chat.to_owned(), reaction.to_owned()]);
    args
}

pub fn reply_args(
    chat: &str,
    text: &str,
    files: &[String],
    message_id: &str,
) -> Vec<String> {
    let mut args = vec!["reply".to_owned(), format!("--message-id={message_id}")];
    args.extend(files.iter().map(|file| format!("--file={file}")));
    args.extend(["--".to_owned(), chat.to_owned()]);
    if !text.is_empty() {
        args.push(text.to_owned());
    }
    args
}

pub fn unsend_args(chat: &str, match_text: Option<&str>) -> Vec<String> {
    let mut args = vec!["unsend".to_owned()];
    if let Some(text) = match_text {
        args.push(format!("--match={text}"));
    }
    args.extend(["--".to_owned(), chat.to_owned()]);
    args
}

pub fn post_args(
    text: &str,
    audience: Option<&str>,
    images: &[String],
    videos: &[String],
) -> Vec<String> {
    let mut args = vec!["post".to_owned()];
    for image in images {
        args.push("--img".to_owned());
        args.push(image.clone());
    }
    for video in videos {
        args.push("--video".to_owned());
        args.push(video.clone());
    }
    if let Some(audience) = audience {
        args.push("--to".to_owned());
        args.push(audience.to_owned());
    }
    // The text goes last, after `--`: a post that says "--dry" is not an option.
    args.extend(["--".to_owned(), text.to_owned()]);
    args
}

pub fn group_post_args(
    text: &str,
    group: &str,
    images: &[String],
    videos: &[String],
    anonymous: bool,
) -> Vec<String> {
    let mut options = vec!["--group".to_owned(), group.to_owned()];
    if anonymous {
        options.push("--anonymous".to_owned());
    }
    with_options(post_args(text, None, images, videos), options)
}

/// Adds options to a built command: right after its name, before the `--` that ends them.
fn with_options(mut args: Vec<String>, options: impl IntoIterator<Item = String>) -> Vec<String> {
    args.splice(1..1, options);
    args
}

/// The backend expects one value per photo, preserving skipped photos as empty entries.
pub fn with_image_alt_text(args: Vec<String>, alts: &[String]) -> Vec<String> {
    if alts.iter().all(|alt| alt.is_empty()) {
        return args;
    }
    with_options(args, alts.iter().map(|alt| format!("--image-alt={alt}")))
}

/// Why an anonymous group post stopped before Post was pressed, in the user's language.
pub fn anonymous_post_error(error: &str) -> Option<String> {
    if error.contains("does not offer anonymous posts") {
        Some(t("This group does not offer anonymous posts. Nothing was posted."))
    } else if error.contains("did not turn on anonymous posting")
        || error.contains("anonymous posting is no longer on")
    {
        Some(t("Facebook did not turn on anonymous posting. Nothing was posted."))
    } else {
        None
    }
}

pub fn group_post_done_message(output: &str, group: &str) -> String {
    if output.trim_start().starts_with("pending") {
        tf!("Facebook accepted your post for {group}. It may still be publishing or waiting for admin approval. Check the group before posting it again.", group = group)
    } else {
        tf!("Your post is published in {group}.", group = group)
    }
}

pub fn group_post_unconfirmed_message(error: &str, group: &str) -> Option<String> {
    post_unconfirmed_message(error).map(|_| tf!(
        "Facebook may have published your post, but BlindFB could not confirm it. Check {group} before posting it again.", group = group))
}

/// What to tell the user after `post` printed `output`.
pub fn post_done_message(output: &str) -> String {
    if output.trim_start().starts_with("pending") {
        // TRANSLATORS: "My posts" is a view name in BlindFB.
        t("Facebook accepted your post and is still publishing it. It should appear in My posts \
            soon. You do not need to post it again.")
    } else {
        t("Your post is published.")
    }
}

/// What to tell the user when `post` failed. Some failures come after Post was pressed, when
/// the post may exist; `None` means the backend's own error says it best.
pub fn post_unconfirmed_message(error: &str) -> Option<String> {
    (error.contains("post may have been published") || error.contains("timed out after"))
        .then(|| {
            // TRANSLATORS: "My posts" is a view name in BlindFB.
            t("Facebook may have published your post, but BlindFB could not confirm it. Check My \
                posts before posting it again.")
        })
}

pub fn group_join_args(group: &str) -> Vec<String> {
    vec!["group-join".to_owned(), group.to_owned()]
}

pub fn group_apply_args(group: &str, answers: &[String]) -> Vec<String> {
    let mut args = vec!["group-apply".to_owned(), group.to_owned(), "--".to_owned()];
    args.extend(answers.iter().cloned());
    args
}

pub fn group_leave_args(group: &str) -> Vec<String> {
    vec!["group-leave".to_owned(), group.to_owned()]
}

pub fn group_create_args(name: &str, privacy: &str, hidden: bool) -> Vec<String> {
    let mut args = vec!["group-create".to_owned(), "--privacy".to_owned(), privacy.to_owned()];
    if hidden { args.push("--hidden".to_owned()); }
    args.extend(["--".to_owned(), name.to_owned()]);
    args
}

pub fn parse_created_group(output: &str) -> Result<String, String> {
    let group = output.trim().strip_prefix("created\t").and_then(|url| {
        let group = crate::posts::group_url(url)?;
        (url.trim_end_matches('/') == group).then_some(group)
    });
    group.ok_or_else(|| t("Facebook did not confirm that the group was created. Check your groups before trying again."))
}

pub fn group_photos_args(group: &str, n: u32) -> Vec<String> {
    vec!["group-photos".to_owned(), group.to_owned(), "-n".to_owned(), n.to_string()]
}

/// A group's Videos tab (issue #36): title, video URL, uploader rows.
pub fn group_videos_args(group: &str, n: u32) -> Vec<String> {
    vec!["group-videos".to_owned(), group.to_owned(), "-n".to_owned(), n.to_string()]
}

/// A group's Files tab (issue #36): name, sharing-post URL, info rows.
pub fn group_files_args(group: &str, n: u32) -> Vec<String> {
    vec!["group-files".to_owned(), group.to_owned(), "-n".to_owned(), n.to_string()]
}

/// A group's Events tab (issue #36): title, event URL, date/creator rows.
pub fn group_events_args(group: &str, n: u32) -> Vec<String> {
    vec!["group-events".to_owned(), group.to_owned(), "-n".to_owned(), n.to_string()]
}

/// A group's About tab (issue #36): section, blank, section-text rows.
pub fn group_about_args(group: &str) -> Vec<String> {
    vec!["group-about".to_owned(), group.to_owned()]
}

/// A profile's Photos tab (issue #36); `by` reads their own uploads
/// ("Your photos") instead of "Photos of you".
pub fn profile_photos_args(who: &str, n: u32, by: bool) -> Vec<String> {
    let mut args = vec!["profile-photos".to_owned(), who.to_owned(), "-n".to_owned(), n.to_string()];
    if by {
        args.push("--by".to_owned());
    }
    args
}

/// A profile's Albums tab (issue #36): name, album URL, count rows.
pub fn profile_albums_args(who: &str, n: u32) -> Vec<String> {
    vec!["profile-albums".to_owned(), who.to_owned(), "-n".to_owned(), n.to_string()]
}

/// A profile's Reels tab (issue #36): name, reel URL, view-count rows.
pub fn profile_reels_args(who: &str, n: u32) -> Vec<String> {
    vec!["profile-reels".to_owned(), who.to_owned(), "-n".to_owned(), n.to_string()]
}

pub fn group_invite_args(group: &str, names: &[String]) -> Vec<String> {
    let mut args = vec!["group-invite".to_owned(), group.to_owned(), "--".to_owned()];
    args.extend(names.iter().cloned());
    args
}

/// The invite receipt: `invited<TAB>n`. Anything else is an error from the
/// backend, kept verbatim so the caller can explain what did not happen.
pub fn parse_invited(output: &str) -> Result<usize, String> {
    let text = output.trim();
    if let Some(n) = text.strip_prefix("invited\t") {
        if let Ok(count) = n.parse::<usize>() {
            return Ok(count);
        }
    }
    Err(t("Facebook did not confirm that the invitations were sent."))
}

/// One Marketplace listing. `files` are the photo/video paths (the backend
/// requires 1–10); price "0" lists the item as free.
pub fn sell_args(
    title: &str,
    price: &str,
    condition: Option<&str>,
    category: Option<&str>,
    description: Option<&str>,
    images: &[String],
    videos: &[String],
) -> Vec<String> {
    let mut args = vec![
        "sell".to_owned(),
        "--price".to_owned(),
        price.to_owned(),
    ];
    if let Some(condition) = condition {
        args.push("--condition".to_owned());
        args.push(condition.to_owned());
    }
    if let Some(category) = category {
        args.push(format!("--category={category}"));
    }
    if let Some(description) = description {
        args.push(format!("--desc={description}"));
    }
    for image in images {
        args.push("--img".to_owned());
        args.push(image.clone());
    }
    for video in videos {
        args.push("--video".to_owned());
        args.push(video.clone());
    }
    args.extend(["--".to_owned(), title.to_owned()]);
    args
}

pub fn listing_message_args(listing: &str, text: &str) -> Vec<String> {
    vec![
        "listing-message".to_owned(),
        listing.to_owned(),
        "--".to_owned(),
        text.to_owned(),
    ]
}

pub fn comment_args(post: &str, text: &str) -> Vec<String> {
    vec!["comment".to_owned(), post.to_owned(), "--".to_owned(), text.to_owned()]
}

pub fn react_args(post: &str, reaction: &str) -> Vec<String> {
    vec!["react".to_owned(), post.to_owned(), reaction.to_owned()]
}

pub fn unsave_args(post: &str) -> Vec<String> {
    vec!["unsave".to_owned(), post.to_owned()]
}

pub fn delete_args(post: &str) -> Vec<String> {
    vec!["delete".to_owned(), post.to_owned()]
}

// --- Web link-outs -------------------------------------------------------
// Features the CLI cannot do (voice/video calls, adding/removing friends,
// posting into a group) live on the web. These helpers turn the URLs and
// paths `fb` reports into browser links for exactly those places.

/// Make a full https://www.facebook.com URL from a path or URL `fb` printed.
pub fn web_url(path_or_url: &str) -> String {
    if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
        path_or_url.to_owned()
    } else if let Some(rest) = path_or_url.strip_prefix('/') {
        format!("https://www.facebook.com/{rest}")
    } else {
        format!("https://www.facebook.com/{path_or_url}")
    }
}

/// A real web link for copying or sharing; daemon references are not URLs.
pub fn link_url(target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty()
        || target.starts_with("//")
        || target.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let url = if target.starts_with('/') {
        web_url(target)
    } else {
        target.to_owned()
    };
    let uri = url
        .split('#')
        .next()?
        .parse::<tungstenite::http::Uri>()
        .ok()?;
    (matches!(uri.scheme_str(), Some("http" | "https")) && uri.host().is_some()).then_some(url)
}

/// Facebook's browser share composer, with the entire original URL encoded as one parameter.
pub fn facebook_share_url(target: &str) -> Option<String> {
    let url = link_url(target)?;
    let mut encoded = String::new();
    for byte in url.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            write!(encoded, "%{byte:02X}").expect("write to string");
        }
    }
    Some(format!(
        "https://www.facebook.com/sharer/sharer.php?u={encoded}"
    ))
}

/// First path segments of Facebook pages that name no person.
const NOT_A_PERSON: &[&str] = &[
    "events", "groups", "hashtag", "marketplace", "media", "messages", "pages", "people",
    "permalink.php", "photo", "photo.php", "photos", "profile.php", "reel", "reels", "share",
    "stories", "story.php", "video.php", "videos", "watch",
];

fn profile_id(query: &str) -> Option<&str> {
    let id = query.split('&').find_map(|pair| pair.strip_prefix("id="))?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// The profile URL of a post's author, derived from the post URL that
/// `feed --urls` / `posts --urls` print. Group posts return None (their
/// first path segment is the group, not the author).
pub fn profile_url_from_post_url(post_url: &str) -> Option<String> {
    let url = web_url(post_url);
    let rest = url.strip_prefix("https://www.facebook.com/")?;
    let rest = rest.split('#').next()?;
    if let Some(("permalink.php" | "story.php" | "profile.php", query)) = rest.split_once('?') {
        return profile_id(query).map(|id| format!("https://www.facebook.com/profile.php?id={id}"));
    }
    let vanity = rest.split(['/', '?']).next()?;
    if vanity.is_empty() || vanity == "-" || NOT_A_PERSON.contains(&vanity) {
        return None;
    }
    Some(format!("https://www.facebook.com/{vanity}"))
}

/// The Messenger thread path (/messages/t/<id or vanity>) for the person
/// behind a profile URL or path — the one person-to-thread resolver every
/// "message this person" action uses (issue #76). A profile spec itself is
/// not a chat spec: the backend rejects it, and a display name can resolve
/// to the wrong person. A numeric id hides behind /profile.php?id=, behind
/// /people/<name>/<id>, and behind a group member's
/// /groups/<group>/user/<id> path; a vanity profile's first segment is the
/// person. Anything else (group and post paths, the inbox itself) is not
/// a person and returns None.
pub fn thread_path_from_profile_url(profile_url: &str) -> Option<String> {
    let url = web_url(profile_url.trim());
    let rest = url.strip_prefix("https://www.facebook.com/")?.split('#').next()?;
    if let Some(query) = rest.strip_prefix("profile.php?") {
        return profile_id(query).map(|id| format!("/messages/t/{id}"));
    }
    let path = rest.split(['?', '#']).next()?;
    let mut segments = path.split('/').filter(|segment| !segment.is_empty());
    match segments.next()? {
        "people" => {
            // /people/<name>/<id>: the name is decoration, the id the person.
            let _name = segments.next()?;
            let id = segments.next()?;
            id.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| format!("/messages/t/{id}"))
        }
        "groups" => {
            // /groups/<group>/user/<id>: the thread belongs to the member.
            let _group = segments.next()?;
            if segments.next()? != "user" {
                return None;
            }
            let id = segments.next()?;
            id.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| format!("/messages/t/{id}"))
        }
        other if other == "-" || NOT_A_PERSON.contains(&other) => None,
        vanity => Some(format!("/messages/t/{vanity}")),
    }
}

/// The Messenger web thread URL for a 1:1 chat with the person behind a
/// profile URL. Voice and video calls live on that page.
pub fn thread_url_from_profile_url(profile_url: &str) -> Option<String> {
    thread_path_from_profile_url(profile_url).map(|path| web_url(&path))
}

/// `fb resolve <chat>`: ask the backend which thread a chat spec — a
/// daemon ref, or a name when the row has no ref — actually is. It prints
/// the thread's path. The same resolution the voice controls use.
/// Unlike the other commands, `resolve` takes exactly one word and refuses a `--` before it.
pub fn resolve_args(chat: &str) -> Vec<String> {
    vec!["resolve".to_owned(), chat.to_owned()]
}

/// The Messenger web URL for a chat spec that already names a thread:
/// a `/messages/t/<id>` or `/messages/e2ee/t/<id>` path, or a full URL
/// with one of those paths. The e2ee form is preserved as-is — those
/// threads only exist under it. Anything else (a ref, a name, a profile
/// URL) is not a thread address and returns None; resolve it instead.
pub fn messenger_thread_url(spec: &str) -> Option<String> {
    let url = web_url(spec.trim());
    let path = url.strip_prefix("https://www.facebook.com")?.split(['?', '#']).next()?;
    let path = path.trim_end_matches('/');
    let id = path
        .strip_prefix("/messages/t/")
        .or_else(|| path.strip_prefix("/messages/e2ee/t/"))?;
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(format!("https://www.facebook.com{path}"))
}

// --- Groups ---------------------------------------------------------------
// The backend's `groups` command (since 0.1.5-blindfb.6) reads the
// joined-groups list page itself, scrolling until it stops growing, so the
// records are exactly the groups the user belongs to: fields [name, group
// URL, privacy/size info], parsed by parse_records like every other list.
// Group posts then load through the ordinary `posts <group url>` command,
// and every post action works.

pub fn groups_args(count: u32) -> Vec<String> {
    vec![
        "groups".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--urls".to_owned(),
    ]
}

pub fn marketplace_args(count: u32) -> Vec<String> {
    vec!["marketplace".to_owned(), "-n".to_owned(), count.to_string()]
}

// --- Hub lists (backend .40) ------------------------------------------------
// Events, pages and places are browsable hub lists like groups: rows are
// [name, URL (with --urls), info], parsed by parse_records like the rest.

pub fn events_args(count: u32) -> Vec<String> {
    vec![
        "events".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--urls".to_owned(),
    ]
}

pub fn pages_args(count: u32) -> Vec<String> {
    vec![
        "pages".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--urls".to_owned(),
    ]
}

pub fn places_args(count: u32) -> Vec<String> {
    vec![
        "places".to_owned(),
        "-n".to_owned(),
        count.to_string(),
        "--urls".to_owned(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsave_args_name_the_post() {
        assert_eq!(unsave_args("/a/posts/1"), ["unsave", "/a/posts/1"]);
    }

    #[test]
    fn saved_args_carry_post_urls_for_describing() {
        assert_eq!(
            saved_args(50),
            ["saved", "-n", "50", "--full", "--reaction-state", "--urls"]
        );
    }

    #[test]
    fn poke_args_match_the_backend_commands() {
        assert_eq!(pokes_args(50), ["pokes", "-n", "50"]);
        assert_eq!(
            poke_args("https://www.facebook.com/danielle.foulds/"),
            ["poke", "--", "https://www.facebook.com/danielle.foulds/"]
        );
        assert_eq!(poke_args("Wendy Bracey"), ["poke", "--", "Wendy Bracey"]);
    }

    #[test]
    fn birthday_args_match_the_backend_commands() {
        assert_eq!(birthdays_args(50), ["birthdays", "-n", "50"]);
        assert_eq!(
            birthday_wish_args("https://www.facebook.com/danielle.foulds/", "Happy birthday!"),
            ["birthday-wish", "--", "https://www.facebook.com/danielle.foulds/", "Happy birthday!"]
        );
        assert_eq!(
            birthday_wish_args("Wendy Bracey", "Many happy returns"),
            ["birthday-wish", "--", "Wendy Bracey", "Many happy returns"]
        );
    }

    #[test]
    fn category_args_match_the_backend_commands() {
        assert_eq!(group_videos_args("g", 50), vec!["group-videos", "g", "-n", "50"]);
        assert_eq!(group_files_args("g", 50), vec!["group-files", "g", "-n", "50"]);
        assert_eq!(group_events_args("g", 50), vec!["group-events", "g", "-n", "50"]);
        assert_eq!(group_about_args("g"), vec!["group-about", "g"]);
        assert_eq!(profile_photos_args("w", 50, false), vec!["profile-photos", "w", "-n", "50"]);
        assert_eq!(
            profile_photos_args("w", 50, true),
            vec!["profile-photos", "w", "-n", "50", "--by"]
        );
        assert_eq!(profile_albums_args("w", 50), vec!["profile-albums", "w", "-n", "50"]);
        assert_eq!(profile_reels_args("w", 50), vec!["profile-reels", "w", "-n", "50"]);
    }

    #[test]
    fn copyable_links_require_a_real_web_target() {
        assert_eq!(
            link_url("/marketplace/item/123/?ref=share").as_deref(),
            Some("https://www.facebook.com/marketplace/item/123/?ref=share")
        );
        assert_eq!(
            link_url("https://example.com/post?a=1&b=2#part").as_deref(),
            Some("https://example.com/post?a=1&b=2#part")
        );
        for target in [
            "",
            "-",
            "p1234",
            "javascript:alert(1)",
            "//evil.example",
            "https://",
            "https://example.com/ bad",
        ] {
            assert!(link_url(target).is_none(), "{target}");
        }
        assert_eq!(facebook_share_url("/marketplace/item/123/?a=1&b=2").as_deref(), Some("https://www.facebook.com/sharer/sharer.php?u=https%3A%2F%2Fwww.facebook.com%2Fmarketplace%2Fitem%2F123%2F%3Fa%3D1%26b%3D2"));
        assert!(facebook_share_url("p1234").is_none());
    }

    #[test]
    fn read_all_args_ask_for_the_whole_history() {
        assert_eq!(
            read_all_args("/messages/t/42"),
            ["read", "--all", "--ids", "--", "/messages/t/42"]
        );
    }

    #[test]
    fn archived_chats_args_open_the_archived_view() {
        assert_eq!(
            archived_chats_args(50),
            ["chats", "-n", "50", "--archived"]
        );
    }

    #[test]
    fn active_chats_args_filter_to_statused_chats() {
        assert_eq!(
            active_chats_args(50),
            ["chats", "-n", "50", "--active"]
        );
    }

    #[test]
    fn archive_args_name_the_archive_command() {
        assert_eq!(archive_args("c1234"), ["archive", "c1234"]);
    }

    #[test]
    fn chatmembers_args_name_the_chatmembers_command() {
        assert_eq!(chatmembers_args("c1234"), ["chatmembers", "c1234"]);
    }

    #[test]
    fn deletechat_args_name_the_deletechat_command() {
        assert_eq!(deletechat_args("c1234"), ["deletechat", "c1234"]);
    }

    #[test]
    fn message_action_args_target_the_matched_message() {
        assert_eq!(
            msg_react_args("/messages/t/42", "love", Some("see you"), 0),
            ["msgreact", "--match=see you", "--", "/messages/t/42", "love"]
        );
        assert_eq!(
            msg_react_args("/messages/t/42", "like", None, 0),
            ["msgreact", "--", "/messages/t/42", "like"]
        );
        // An older duplicate is named by its distance from the newest match.
        assert_eq!(
            msg_react_args("/messages/t/42", "wow", Some("ok"), 2),
            [
                "msgreact",
                "--match=ok",
                "--nth",
                "2",
                "--",
                "/messages/t/42",
                "wow"
            ]
        );
        assert_eq!(
            reply_args(
                "/messages/t/42",
                "on my way",
                &["a.png".to_owned()],
                "m_123"
            ),
            [
                "reply",
                "--message-id=m_123",
                "--file=a.png",
                "--",
                "/messages/t/42",
                "on my way"
            ]
        );
        assert_eq!(
            reply_args("/messages/t/42", "", &[], "m_123"),
            ["reply", "--message-id=m_123", "--", "/messages/t/42"]
        );
    }

    #[test]
    fn messenger_args_preserve_option_like_text() {
        let chat = "--weekend";
        let files = ["--photo.png".to_owned()];
        assert_eq!(
            send_args(chat, "--dry", &files),
            ["send", "--file=--photo.png", "--", chat, "--dry"]
        );
        assert_eq!(
            reply_args(chat, "-n", &files, "m_123"),
            ["reply", "--message-id=m_123", "--file=--photo.png", "--", chat, "-n"]
        );
        assert_eq!(
            msg_react_args(chat, "love", Some("--dry"), 0),
            ["msgreact", "--match=--dry", "--", chat, "love"]
        );
        assert_eq!(
            unsend_args(chat, Some("--dry")),
            ["unsend", "--match=--dry", "--", chat]
        );
        assert_eq!(unsend_args("/messages/t/42", None), ["unsend", "--", "/messages/t/42"]);
    }

    #[test]
    fn notifications_preserve_post_urls_in_the_fourth_field() {
        let raw = r#"{"rows":[["1h","!","Someone commented",{"r":"p","v":"https://www.facebook.com/permalink.php?story_fbid=123&id=456"}]]}"#;
        let records = parse_notifications(raw).unwrap();
        assert_eq!(records[0].field(0), "1h");
        assert_eq!(
            records[0].field(3),
            "https://www.facebook.com/permalink.php?story_fbid=123&id=456"
        );
        assert!(parse_notifications(r#"{"err":"notifications unavailable"}"#).is_err());
        assert!(parse_notifications(r#"{"rows":[["1h","!","body"]]}"#).is_err());
    }

    #[test]
    fn see_all_notifications_row_is_recognised() {
        assert!(is_see_all_notifications(
            "See all notifications",
            "https://www.facebook.com/notifications/"
        ));
        assert!(is_see_all_notifications("see all notifications", "/anything"));
        // Localised label, bare notifications-page target.
        assert!(is_see_all_notifications(
            "Tout afficher",
            "https://www.facebook.com/notifications/"
        ));
        assert!(is_see_all_notifications("Whatever", "/notifications"));
        // A real notification is not the end row: its target names a post
        // or carries a notification id.
        assert!(!is_see_all_notifications(
            "Someone commented",
            "https://www.facebook.com/permalink.php?story_fbid=123&id=456"
        ));
        assert!(!is_see_all_notifications(
            "Someone commented",
            "https://www.facebook.com/notifications/?notif_id=7"
        ));
        assert!(!is_see_all_notifications("Someone commented", ""));
    }

    #[test]
    fn birthday_notifications_are_recognised_by_their_target() {
        // The shape a birthday notification arrives in: the birthdays
        // page with the notification's own id in the query.
        assert!(is_birthday_notification(
            "https://www.facebook.com/events/birthdays/?notif_id=123&notif_t=birthday"
        ));
        assert!(is_birthday_notification("https://www.facebook.com/events/birthdays/"));
        assert!(is_birthday_notification("/events/birthdays"));
        assert!(is_birthday_notification("https://facebook.com/events/birthdays?notif_id=1"));
        assert!(is_see_all_notifications("Tout afficher", "https://web.facebook.com/notifications/"));
        assert!(!is_birthday_notification("https://facebook.com.example/events/birthdays"));
        assert!(is_birthday_notification("https://m.facebook.com/events/birthdays/?notif_id=1"));
        // Other targets are not birthdays: a single event, the events
        // hub, a profile, a post.
        assert!(!is_birthday_notification("https://www.facebook.com/events/4507193409549479/"));
        assert!(!is_birthday_notification("https://www.facebook.com/events/"));
        assert!(!is_birthday_notification("https://www.facebook.com/danielle.foulds/"));
        assert!(!is_birthday_notification(
            "https://www.facebook.com/permalink.php?story_fbid=123&id=456"
        ));
        assert!(!is_birthday_notification(""));
    }

    #[test]
    fn one_odd_notification_does_not_empty_the_list() {
        // A row with no target keeps its text; the list marks it "(no link)".
        let raw = r#"{"rows":[["1h","!","Liked your photo",{}],["2h","-","You approved a login",{"r":"p","v":"/x"}]]}"#;
        let records = parse_notifications(raw).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].field(2), "Liked your photo");
        assert_eq!(records[0].field(3), "");
        assert_eq!(records[1].field(3), "/x");
        // A shape this build does not know is skipped, not fatal.
        let raw = r#"{"rows":[["1h","!","Fine",{"v":"/a"}],["short"],5]}"#;
        let records = parse_notifications(raw).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].field(2), "Fine");
    }

    #[test]
    fn feeds_requests_full_chronological_facebook_view() {
        assert_eq!(
            recent_feed_args(20),
            [
                "posts",
                "https://www.facebook.com/?filter=all&sk=h_chr",
                "-n",
                "20",
                "--full",
                "--reaction-state",
                "--urls"
            ]
        );
        assert!(notifs_args(20)
            .iter()
            .any(|script| script.contains("window.__fb.notifs(20)")
                && script.contains("notificationNow")));
    }
    #[test]
    fn turkish_tagged_people_belong_with_the_name() {
        assert_eq!(parse_feed("-\tAktif\t\t0/0/0\tMetin")[0].field(1), "Aktif");
        let body = "Aktif / 2 diğer kişi / Çevrimiçi durum göstergesi";
        let raw = format!("au\t/example\n/p/posts/1\tÇevrimiçi durum göstergesi / Aktif / 2 diğer kişi / Dernek, Ada ve ile birlikte.\t\t1/0/0\t{body}");
        let rows = parse_feed(&raw);
        assert_eq!(rows[0].field(1), "Dernek, Ada ve 2 kişiyle birlikte.");
        assert_eq!(rows[0].field(4), body);
        assert_eq!(rows[0].author_ref.as_deref(), Some("/example"));
        assert_eq!(turkish_companions("Ada, Can ve ile birlikte / 1 diğer kişi".into()),
            "Ada, Can ve 1 kişiyle birlikte");
        for name in ["Ada, Can ve ile birlikte", "Aktif Yaşam / 2 diğer kişi",
            "1 diğer kişi / 3 diğer kişi / Ada, Can ve ile birlikte"] {
            assert_eq!(turkish_companions(name.into()), name);
        }
    }

    #[test]
    fn turkish_header_keeps_the_name_and_expands_only_matching_times() {
        let rows = parse_feed("-\tDoğrulanmış Hesap / 2s, / 2 saat önce / gönderiyi gör / 27 Aralık 2026 Pazar, 10:07 / Örnek Doğrulanmış rozetine sahip hesapların kimliği doğrulanmıştır. Bilgi.\t2s\t0/1/2\tYanıtla\n-\tDeniz\t2d\t0/0/0\tMetin");
        assert_eq!(rows[0].field(1), "Örnek");
        assert_eq!(rows[0].field(2), "2 saat önce");
        assert_eq!(rows[0].field(4), "Yanıtla");
        assert_eq!(rows[1].field(2), "2d");
        let empty = parse_feed("-\tAda / 49d, / 49 dakika önce / 27 Aralık 2026 Pazar, 12:12\t\t0/0/0\tMetin");
        assert_eq!(empty[0].field(1), "Ada");
        assert_eq!(empty[0].field(2), "49 dakika önce");
        let separate = parse_feed("-\tAda / Doğrulanmış rozetine sahip hesapların kimliği doğrulanmıştır. Bilgi.\t1s\t0/0/0\tYazı");
        assert_eq!(separate[0].field(1), "Ada");
    }

    #[test]
    fn french_feed_rows_drop_french_badges() {
        // Rows as the backend printed them on a French Facebook account.
        let out = [
            "/Ohmymag/posts/1\tOh My Mag / Compte vérifié / Suivre / Oh My Mag · Suivre\til y a 10 heures\t0/738/34\tVous le préférez ?",
            "-\tAnne / suit / Radio FG\t\t0/0/0\tOn a un problème… En voir plus",
            "-\tAnne / suit / Radio FG\t\t0/0/0\tOn a un problème… En voir plus",
        ]
        .join("\n");
        let rows = parse_feed(&out);
        let summary: Vec<(&str, &str)> = rows.iter().map(|r| (r.field(1), r.field(4))).collect();
        assert_eq!(
            summary,
            [
                ("Oh My Mag", "Vous le préférez ?"),
                ("Anne suit Radio FG", "On a un problème… En voir plus"),
            ]
        );
    }


    #[test]
    fn feed_rows_drop_badges_repeats_and_doubled_text() {
        let out = [
            "-\tOnline status indicator / Active / Kawaling Pinoy / Verified account / Suggested for you\t\t9/1/1\tSkip takeout!",
            "-\tSteve Barclay / Shared with Public / Will David Eby go down as our FAFO premier? / 18 / View more comments / Steve Barclay\t3d\t1/0/0\tWill David Eby go down as our FAFO premier?",
            "-\tJohanne Foulds / follows / Scotiabank\t\t0/0/0\tSaving? … See more",
            "-\tAI group / Abdul\t\t0/0/0\tWhat fails? Let it.What fails? Let it.",
            "-\tC\t\t1/2/0\tI feel bad. Crying helps.",
            "-\tC\t\t1/2/0\tI feel bad.Crying helps.",
            "-\tOnline status indicator / Active / Kawaling Pinoy / Verified account / Suggested for you\t\t9/1/1\tSkip takeout!",
            "/photo/?fbid=1&set=a.9\tJeremy Smith\t\t0/0/0\tNormal people rearrange eggs",
            "/photo/?fbid=2&set=a.9\tJeremy Smith\t\t0/0/0\tNormal people rearrange eggs",
            "-\tEvan / is in / Vancouver\t\t0/0/0\tRadio Free Roscoe",
            "-\tYury. Ai / and / Grok by SpaceXAI / Yury. Ai and Grok by SpaceXAI\t\t38/0/0\tBots all the way down",
        ]
        .join("\n");
        let rows = parse_feed(&out);
        let summary: Vec<(&str, &str)> = rows.iter().map(|r| (r.field(1), r.field(4))).collect();
        assert_eq!(
            summary,
            [
                ("Kawaling Pinoy", "Skip takeout!"),
                (
                    "Steve Barclay",
                    "Will David Eby go down as our FAFO premier?"
                ),
                ("Johanne Foulds follows Scotiabank", "Saving? … See more"),
                ("AI group / Abdul", "What fails? Let it."),
                ("C", "I feel bad. Crying helps."),
                ("Jeremy Smith", "Normal people rearrange eggs"),
                ("Evan is in Vancouver", "Radio Free Roscoe"),
                ("Yury. Ai and Grok by SpaceXAI", "Bots all the way down"),
            ]
        );
    }

    #[test]
    fn feed_keeps_names_and_short_text_that_only_look_repeated() {
        let rows = parse_feed(concat!(
            "-\tAndrew / and / Sandra\t\t0/0/0\thaha\n",
            "-\tSam / and / Samantha\t\t0/0/0\tbye bye"
        ));
        assert_eq!(rows[0].field(1), "Andrew and Sandra");
        assert_eq!(rows[0].field(4), "haha");
        assert_eq!(rows[1].field(1), "Sam and Samantha");
        assert_eq!(rows[1].field(4), "bye bye");
    }

    #[test]
    fn text_that_looks_like_an_option_stays_text() {
        let dry = "--dry";
        for args in [
            post_args(dry, None, &[], &[]),
            group_post_args(dry, "/groups/1", &[], &[], true),
            with_image_alt_text(post_args(dry, None, &["a.jpg".to_owned()], &[]), &["x".to_owned()]),
            comment_args("p3k9a", dry),
            birthday_wish_args("Ann", dry),
            listing_message_args("m1", dry),
            group_apply_args("u1", &[dry.to_owned()]),
            group_invite_args("u1", &[dry.to_owned()]),
            sell_args(dry, "0", None, Some(dry), Some(dry), &[], &[]),
            search_args(dry, Some("posts"), 5),
        ] {
            let end = args.iter().position(|arg| arg == "--").expect("an end of options");
            assert!(!args[..end].iter().any(|arg| arg == dry), "{args:?}");
            assert_eq!(args.last().map(String::as_str), Some(dry), "{args:?}");
        }
    }

    #[test]
    fn feed_au_line_gives_the_post_its_author_ref() {
        // A group post: the author name carries the group name, so only the
        // `au` profile path identifies the poster (issues #12 and #13).
        let out = "au\t/profile.php?id=456\nhttps://www.facebook.com/groups/123/posts/999\tMichal Suchy / Odyssey Group\t2h\t1/2/3\tHello group\np3k9a\tAlice\t5 min\t6/2/1\tHello world\n";
        let rows = parse_feed(out);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].author_ref.as_deref(), Some("/profile.php?id=456"));
        assert_eq!(rows[0].field(1), "Michal Suchy / Odyssey Group");
        assert_eq!(rows[0].field(4), "Hello group");
        assert_eq!(rows[1].author_ref, None);
    }

    #[test]
    fn feed_uses_the_same_post_id_across_permalink_formats() {
        let rows = parse_feed(concat!(
            "/alice/posts/123\tAlice\tnow\t0/0/0\tThe caption\n",
            "https://www.facebook.com/permalink.php?story_fbid=123&id=42\tAlice\tlater\t2/0/0\tThe edited caption\n",
            "/alice/posts/456\tAlice\tnow\t0/0/0\tThe caption"
        ));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].field(0), "/alice/posts/456");
    }

    #[test]
    fn feed_marks_sponsored_posts_after_the_author() {
        let rows = parse_feed("-\tXalaria [ad]\tAd\t0/0/0\tA text adventure\n");
        assert_eq!(rows[0].field(1), "Xalaria / Sponsored");
        assert_eq!(rows[0].field(2), "");
    }

    #[test]
    fn parses_feed_lines_and_refs() {
        let out = "p3k9a\tAlice\t5 min\t6/2/1\tHello world\n-\tAd Page\t\t1/0/0\tBuy things\n\n";
        let records = parse_records(out);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].refr(), Some("p3k9a"));
        assert_eq!(records[0].field(1), "Alice");
        assert_eq!(records[1].refr(), None);
    }

    #[test]
    fn builds_send_with_files() {
        let args = send_args("Weekend plans", "on my way", &["a.pdf".to_owned()]);
        assert_eq!(
            args,
            ["send", "--file=a.pdf", "--", "Weekend plans", "on my way"]
        );
    }

    #[test]
    fn builds_feed_refresh_full() {
        let args = feed_args(30, true, true, true);
        assert_eq!(args, ["feed", "-n", "30", "--reaction-state", "--refresh", "--full", "--urls"]);
    }

    #[test]
    fn profile_and_thread_urls() {
        assert_eq!(
            profile_url_from_post_url("https://www.facebook.com/jane.doe/posts/123").as_deref(),
            Some("https://www.facebook.com/jane.doe")
        );
        assert_eq!(
            profile_url_from_post_url("/permalink.php?story_fbid=9&id=42").as_deref(),
            Some("https://www.facebook.com/profile.php?id=42")
        );
        for not_a_person in [
            "/groups/777/posts/1", "/photo/?fbid=1&set=a.9", "/reel/12", "/watch/?v=1", "/watch?v=1",
            "/permalink.php", "-", "/profile.php?id=", "/profile.php?id=bad",
        ] {
            assert_eq!(profile_url_from_post_url(not_a_person), None, "{not_a_person}");
            assert_eq!(thread_path_from_profile_url(not_a_person), None, "{not_a_person}");
        }
        assert_eq!(
            profile_url_from_post_url("/story.php?story_fbid=9&id=42").as_deref(),
            Some("https://www.facebook.com/profile.php?id=42")
        );
        assert_eq!(
            profile_url_from_post_url("/jane.doe?story_fbid=9#c").as_deref(),
            Some("https://www.facebook.com/jane.doe")
        );
        assert_eq!(
            thread_path_from_profile_url("/jane.doe?comment_id=9").as_deref(),
            Some("/messages/t/jane.doe")
        );
        assert_eq!(
            thread_url_from_profile_url("https://www.facebook.com/jane.doe").as_deref(),
            Some("https://www.facebook.com/messages/t/jane.doe")
        );
        assert_eq!(
            thread_url_from_profile_url("https://www.facebook.com/profile.php?id=42").as_deref(),
            Some("https://www.facebook.com/messages/t/42")
        );
        assert_eq!(
            thread_url_from_profile_url("https://www.facebook.com/people/Jane-Doe/100012345").as_deref(),
            Some("https://www.facebook.com/messages/t/100012345")
        );
        assert_eq!(
            thread_url_from_profile_url("https://www.facebook.com/groups/777/user/42/").as_deref(),
            Some("https://www.facebook.com/messages/t/42")
        );
        assert_eq!(thread_url_from_profile_url("https://www.facebook.com/groups/777/posts/1"), None);
        assert_eq!(thread_url_from_profile_url("https://www.facebook.com/people/Jane-Doe"), None);
        assert_eq!(
            thread_path_from_profile_url("/profile.php?id=42").as_deref(),
            Some("/messages/t/42")
        );
        assert_eq!(
            thread_path_from_profile_url("/groups/777/user/42/").as_deref(),
            Some("/messages/t/42")
        );
    }

    #[test]
    fn messenger_thread_urls_keep_the_thread_the_spec_names() {
        assert_eq!(thread_path_from_profile_url("/profile.php?id=42#about").as_deref(), Some("/messages/t/42"));
        assert_eq!(messenger_thread_url("/messages/t/42/?ref=chat#last").as_deref(),
            Some("https://www.facebook.com/messages/t/42"));
        assert_eq!(
            messenger_thread_url("/messages/t/123").as_deref(),
            Some("https://www.facebook.com/messages/t/123")
        );
        assert_eq!(
            messenger_thread_url("/messages/e2ee/t/123").as_deref(),
            Some("https://www.facebook.com/messages/e2ee/t/123")
        );
        assert_eq!(
            messenger_thread_url("https://www.facebook.com/messages/e2ee/t/123/").as_deref(),
            Some("https://www.facebook.com/messages/e2ee/t/123")
        );
        // Refs, names and profile URLs are not thread addresses: they go
        // through `fb resolve`, never through a name-based guess.
        assert_eq!(messenger_thread_url("c123"), None);
        assert_eq!(messenger_thread_url("Jane Doe"), None);
        assert_eq!(messenger_thread_url("https://www.facebook.com/jane.doe"), None);
        assert_eq!(messenger_thread_url("/messages/t/"), None);
        assert_eq!(messenger_thread_url("/messages/t/12a3"), None);
        assert_eq!(resolve_args("c123"), ["resolve", "c123"]);
        assert_eq!(read_args("-n", 50), ["read", "-n", "50", "--ids", "--", "-n"]);
    }

    #[test]
    fn long_eval_batch_keeps_errors_free_of_the_echoed_script() {
        let batch = page_eval_batch("reader", "const note = 'private';\n42").unwrap();
        assert!(!batch.contains('\n'));
        assert!(batch.starts_with("page 'reader' eval "));
        assert_eq!(
            page_eval_batch_result(Ok(format!("## 1 {batch}\n42\n"))).unwrap(),
            "42\n"
        );
        assert_eq!(
            page_eval_batch_result(Err(format!("## 1 {batch}\n! error: page expired"))).unwrap_err(),
            "page expired"
        );
        assert!(!page_eval_batch_result(Err(format!("## 1 {batch}"))).unwrap_err().contains("private"));
    }

    #[test]
    fn long_eval_rejects_batch_command_separators_in_page_names() {
        assert!(page_eval_batch("reader-1", "42").is_ok());
        assert!(page_eval_batch("reader\nother", "42").is_err());
    }

    #[test]
    fn shipped_post_reader_script_uses_a_single_batch_line() {
        let script = format!(
            "{};window.__blindfbPost.initialize({})",
            concat!(
                include_str!("post_scripts/labels.js"),
                include_str!("post_scripts/questions.js"),
                include_str!("post_scripts/identities.js"),
                include_str!("post_scripts/reader.js")
            ),
            serde_json::json!("https://www.facebook.com/a/posts/1")
        );
        assert!(script.len() > MAX_DIRECT_EVAL, "reader script is {} bytes", script.len());
        let command = page_eval_batch("reader", &script).unwrap();
        assert_eq!(command.lines().count(), 1);
    }

    #[test]
    fn groups_command_args() {
        assert_eq!(groups_args(120), ["groups", "-n", "120", "--urls"]);
    }

    #[test]
    fn hub_list_command_args() {
        assert_eq!(events_args(50), ["events", "-n", "50", "--urls"]);
        assert_eq!(pages_args(50), ["pages", "-n", "50", "--urls"]);
        assert_eq!(places_args(50), ["places", "-n", "50", "--urls"]);
    }

    #[test]
    fn group_join_apply_leave_args() {
        assert_eq!(group_join_args("u1abc"), ["group-join", "u1abc"]);
        assert_eq!(group_leave_args("u1abc"), ["group-leave", "u1abc"]);
        assert_eq!(
            group_apply_args("u1abc", &["because chairs".to_owned(), "Yes".to_owned()]),
            ["group-apply", "u1abc", "--", "because chairs", "Yes"]
        );
    }

    #[test]
    fn post_messages_tell_published_pending_and_unconfirmed_apart() {
        assert_eq!(post_done_message("posted\tp1\t/a/posts/1\n"), "Your post is published.");
        for output in ["pending\n", "pending\tp1\t/7/posts/1\n"] {
            assert!(post_done_message(output).contains("still publishing"));
        }
        for error in [
            "error: post may have been published, but no verified receipt: x; inspect `fb posts me` before retrying",
            "error: timed out after 210s",
        ] {
            assert!(post_unconfirmed_message(error).unwrap().contains("Check My posts"));
        }
        assert_eq!(post_unconfirmed_message("Post button not found; nothing was posted"), None);
    }

    #[test]
    fn follow_args_preserve_profile_and_direction() {
        assert_eq!(unfriend_args("u1abc"), ["unfriend", "u1abc"]);
        let profile = "https://www.facebook.com/profile.php?id=123";
        assert_eq!(follow_args(profile, false), ["follow", profile]);
        assert_eq!(follow_args(profile, true), ["follow", profile, "--undo"]);
    }

    #[test]
    fn estonian_reactions_ignore_author_names() {
        assert_eq!(own_reaction("Meeldib", None), Some("none"));
        assert_eq!(own_reaction("Meeldib", Some(true)), Some("like"));
        assert_eq!(own_reaction("Eemalda Meeldib", None), Some("like"));
        assert_eq!(own_reaction("Reageeri kasutaja Eemalda Armastan postitusele reaktsiooniga Meeldib", None), Some("none"));
        assert_eq!(own_reaction("Eemalda Meeldib kasutaja Armastan postitusest", None), Some("like"));
        for (name, kind) in [("Armastan", "love"), ("Hoolin", "care"), ("Hahaa!", "haha"), ("Ohhoo!", "wow"), ("Kurb", "sad"), ("Vihane", "angry")] {
            assert_eq!(own_reaction(&format!("Eemalda {name}"), None), Some(kind));
        }
    }

    #[test]
    fn turkish_reactions_put_the_removal_verb_last() {
        // Exact label reported in #94 (author redacted): the Like had landed.
        assert_eq!(own_reaction("Beğen ifadesini Ayşe Yılmaz gönderisinden kaldır", None), Some("like"));
        assert_eq!(own_reaction("Muhteşem ifadesini Ayşe Yılmaz gönderisinden kaldır", None), Some("love"));
        assert_eq!(own_reaction("İnanılmaz ifadesini Ayşe Yılmaz gönderisinden kaldır", None), Some("wow"));
        // An author named like a reaction changes nothing.
        assert_eq!(own_reaction("Beğen ifadesini Muhteşem gönderisinden kaldır", None), Some("like"));
    }

    #[test]
    fn own_reaction_labels_ignore_authors_and_keep_selected_state() {
        assert_eq!(own_reaction("React with Like to Love's post", None), Some("none"));
        assert_eq!(own_reaction("Remove Like from Love's post", None), Some("like"));
        assert_eq!(own_reaction("Remove Love from Author's post", None), Some("love"));
        assert_eq!(own_reaction("J’aime, 28 réactions", Some(true)), Some("like"));
        assert_eq!(own_reaction("J’aime, 28 réactions", Some(false)), Some("none"));
        for kind in ["care", "haha", "wow", "sad", "angry"] {
            assert_eq!(own_reaction(&format!("Remove {kind}"), None), Some(kind));
        }
        assert_eq!(own_reaction("Unrecognized label", None), None);
        // Russian labels seen live 2026-11-14.
        assert_eq!(own_reaction("Поставить Нравится публикации Иван Иванов", None), Some("none"));
        assert_eq!(own_reaction("Удалить Нравится из публикации Иван Иванов", None), Some("like"));
        assert_eq!(own_reaction("Удалить Ух ты! из публикации Иван Иванов", None), Some("wow"));
        assert_eq!(own_reaction("Удалить Мы вместе из публикации Иван Иванов", None), Some("care"));
        // A comment's Like button (live 2026-11-15, Facebook's CometUFIReactionLink).
        assert_eq!(own_reaction("Like", None), Some("none"));
        assert_eq!(own_reaction("Нравится", None), Some("none"));
        assert_eq!(own_reaction("Remove Like", None), Some("like"));
        assert_eq!(own_reaction("Удалить реакцию \"Нравится\"", None), Some("like"));
        assert_eq!(own_reaction("Удалить реакцию «Супер»", None), Some("love"));
        assert_eq!(reaction_button_label(Some("like")), "Liked");
        assert_eq!(reaction_button_label(Some("love")), "React: Love");
        assert_eq!(reaction_button_label(Some("none")), "React");
        assert_eq!(reaction_button_label(None), "React");
        let rows = parse_feed("au\t/author\nru\tRemove Love\ttrue\n/p/posts/1\tAuthor\t1h\t1/0/0\tBody\n/p/posts/2\tOther\t2h\t0/0/0\tText");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].reaction.as_deref(), Some("love"));
        assert_eq!(rows[0].author_ref.as_deref(), Some("/author"));
        assert_eq!(rows[1].reaction, None);
    }

    #[test]
    fn post_args_carry_photos_and_videos() {
        let args = post_args(
            "hello",
            Some("friends"),
            &["a.jpg".to_owned()],
            &["b.mp4".to_owned()],
        );
        assert_eq!(
            args,
            ["post", "--img", "a.jpg", "--video", "b.mp4", "--to", "friends", "--", "hello"]
        );
        assert_eq!(
            with_image_alt_text(args, &["A cat".to_owned()]),
            ["post", "--image-alt=A cat", "--img", "a.jpg", "--video", "b.mp4", "--to", "friends",
                "--", "hello"]
        );
    }

    #[test]
    fn group_post_args_keep_destination_separate_from_profile_audience() {
        assert_eq!(group_post_args("hello", "https://www.facebook.com/groups/123",
            &["a.jpg".into()], &["b.mp4".into()], false),
            ["post", "--group", "https://www.facebook.com/groups/123",
                "--img", "a.jpg", "--video", "b.mp4", "--", "hello"]);
    }

    #[test]
    fn anonymous_group_posts_ask_the_backend_and_explain_a_refusal() {
        assert_eq!(group_post_args("hello", "/groups/123", &[], &[], true),
            ["post", "--group", "/groups/123", "--anonymous", "--", "hello"]);
        for error in [
            "error: this group does not offer anonymous posts; nothing was posted",
            "error: Facebook did not turn on anonymous posting; nothing was posted",
            "error: anonymous posting is no longer on; nothing was posted",
        ] {
            assert!(anonymous_post_error(error).is_some_and(|text| text.contains("Nothing was posted")), "{error}");
        }
        assert_eq!(anonymous_post_error("error: composer did not open"), None);
    }

    #[test]
    fn group_post_outcomes_name_the_group_and_warn_against_duplicate_posts() {
        assert_eq!(group_post_done_message("posted\tp1\t/groups/123/posts/4", "My group"),
            "Your post is published in My group.");
        let pending = group_post_done_message("pending", "My group");
        assert!(pending.contains("My group"));
        assert!(pending.contains("approval"));
        assert!(!pending.contains("My posts"));
        for error in ["post may have been published", "timed out after 150s"] {
            let warning = group_post_unconfirmed_message(error, "My group").unwrap();
            assert!(warning.contains("Check My group"));
            assert!(!warning.contains("My posts"));
        }
        assert_eq!(group_post_unconfirmed_message("no composer; nothing was posted", "My group"), None);
    }

    #[test]
    fn group_creation_args_keep_privacy_and_visibility_explicit() {
        assert_eq!(group_create_args("New group", "private", true),
            ["group-create", "--privacy", "private", "--hidden", "--", "New group"]);
        assert_eq!(group_create_args("Public group", "public", false),
            ["group-create", "--privacy", "public", "--", "Public group"]);
        assert_eq!(group_create_args("--My group", "private", false).last().unwrap(), "--My group");
    }

    #[test]
    fn group_creation_requires_a_single_confirmed_group_home_url() {
        assert_eq!(parse_created_group("created\thttps://www.facebook.com/groups/123/\n").unwrap(),
            "https://www.facebook.com/groups/123");
        for output in ["", "pending", "created\thttps://example.com/groups/123",
            "created\thttps://www.facebook.com/groups/123/posts/4",
            "created\thttps://www.facebook.com/groups/123?extra=1",
            "created\thttps://www.facebook.com/groups/123\ncreated\thttps://www.facebook.com/groups/456"] {
            let error = parse_created_group(output).unwrap_err();
            assert!(error.contains("Check your groups"));
        }
    }

    #[test]
    fn invite_args_and_receipt_stay_exact() {
        let names = ["Alice Friend".to_owned(), "Bob Friend".to_owned()];
        assert_eq!(group_invite_args("https://www.facebook.com/groups/123", &names),
            ["group-invite", "https://www.facebook.com/groups/123", "--", "Alice Friend", "Bob Friend"]);
        assert_eq!(parse_invited("invited\t2\n").unwrap(), 2);
        assert_eq!(parse_invited("invited\t1").unwrap(), 1);
        for output in ["", "invited", "invited\t", "invited\ttwo", "invited\t-1",
            "selected\t2", "dry: friends selected, not invited\t2"] {
            assert!(parse_invited(output).is_err(), "{output:?}");
        }
    }

    #[test]
    fn sell_and_listing_message_args() {
        let args = sell_args(
            "Wooden chair",
            "40",
            Some("good"),
            Some("Furniture"),
            Some("Solid oak"),
            &["chair.jpg".to_owned()],
            &["tour.mp4".to_owned()],
        );
        assert_eq!(
            args,
            [
                "sell",
                "--price",
                "40",
                "--condition",
                "good",
                "--category=Furniture",
                "--desc=Solid oak",
                "--img",
                "chair.jpg",
                "--video",
                "tour.mp4",
                "--",
                "Wooden chair"
            ]
        );
        assert_eq!(
            listing_message_args("https://www.facebook.com/marketplace/item/5/", "Hi"),
            [
                "listing-message",
                "https://www.facebook.com/marketplace/item/5/",
                "--",
                "Hi"
            ]
        );
    }
}
