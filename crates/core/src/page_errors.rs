//! Errors thrown by BlindFB's page scripts (`post_scripts/reader.js`, `reels.js`), in the
//! user's language. The backend relays them as `js: Error: <message>` followed by a stack
//! trace; the scripts stay in English and the message is translated here.

use crate::tf;
use patois::t;

/// A page error as the user should read it: the message alone, translated when known.
/// Anything else passes through unchanged.
pub fn page_error(raw: &str) -> String {
    // The fb command line prints its errors as "error: <message>".
    let raw = raw.strip_prefix("error: ").unwrap_or(raw);
    // Translate only the CLI's sign-in diagnostic at display time. Backend
    // status checks still need the original English response.
    let diagnostic = raw.strip_prefix("fb: ").unwrap_or(raw).trim_end();
    if diagnostic == "timed out waiting for the Allow click in Chrome"
        || (diagnostic.starts_with("Chrome is asking to allow remote debugging:")
            && diagnostic.ends_with("error: timed out waiting for the Allow click in Chrome"))
    {
        return t("Chrome did not receive permission in time to import your Facebook session. Close the Chrome window opened by BlindFB. To retry, choose Backend → Sign in. You can sign in directly in a new browser window.").to_string();
    }
    // Chrome may print an import prompt before the final CLI error.
    // Match only known sign-in failures below, keeping other output intact.
    let diagnostic = if diagnostic.starts_with("Chrome is asking to allow remote debugging:") {
        diagnostic.rsplit_once("error: ").map_or(diagnostic, |(_, cause)| cause)
    } else {
        diagnostic
    };
    if diagnostic.starts_with("the Facebook session expired: run `fb login`") {
        return t("Your Facebook session has expired. Use Backend → Sign in to sign in again.").to_string();
    }
    if diagnostic.starts_with("not logged in to Facebook: run `fb login`") {
        return t("Signed out. Use Backend → Sign in when ready.").to_string();
    }
    let Some(rest) = raw.strip_prefix("js: ") else {
        return raw.to_owned();
    };
    let first = rest.lines().next().unwrap_or(rest).trim();
    script_message(first.strip_prefix("Error: ").unwrap_or(first))
}

/// A message a page script returned as data instead of throwing it, in the user's language.
pub fn script_message(message: &str) -> String {
    if let Some(question) = message.strip_prefix("Check your answer for: ") {
        return tf!("Check your answer for: {question}", question = question);
    }
    if let Some(label) = message
        .strip_prefix("Facebook no longer shows \"")
        .and_then(|rest| rest.strip_suffix("\" here. Open it again."))
    {
        return tf!("Facebook no longer shows \"{label}\" here. Open it again.", label = label);
    }
    translated(message).unwrap_or_else(|| message.to_owned())
}

fn translated(message: &str) -> Option<String> {
    Some(match message {
        "Facebook does not offer identity switching on this post." => t("Facebook does not offer identity switching on this post."),
        "Facebook offers a comment identity choice here, but BlindFB could not find it. Please send a debug report." => t("Facebook offers a comment identity choice here, but BlindFB could not find it. Please send a debug report."),
        "This group allows anonymous comments, but Facebook's website does not offer your account a choice on this post. Facebook's phone app may still offer it." => t("This group allows anonymous comments, but Facebook's website does not offer your account a choice on this post. Facebook's phone app may still offer it."),
        "Ambiguous comment permalink; refresh the post." => t("Ambiguous comment permalink; refresh the post."),
        "Duplicate comment identity; refresh the post." => t("Duplicate comment identity; refresh the post."),
        "Facebook did not confirm the Like. Refresh to check." => t("Facebook did not confirm the Like. Refresh to check."),
        "Facebook did not confirm the reaction. Refresh to check." => t("Facebook did not confirm the reaction. Refresh to check."),
        "Facebook did not confirm the share. Check your profile before trying again; do not share again automatically." => t("Facebook did not confirm the share. Check your profile before trying again; do not share again automatically."),
        "Facebook did not open its share dialog. Nothing was shared." => t("Facebook did not open its share dialog. Nothing was shared."),
        "Facebook did not show its reactions. Nothing was changed." => t("Facebook did not show its reactions. Nothing was changed."),
        "Facebook has not expanded all text. Refresh the reader to retry." => t("Facebook has not expanded all text. Refresh the reader to retry."),
        "Facebook has not expanded the reel caption. Refresh the reader to retry." => t("Facebook has not expanded the reel caption. Refresh the reader to retry."),
        "Facebook has not expanded the reel caption. Refresh to retry." => t("Facebook has not expanded the reel caption. Refresh to retry."),
        "More than one post dialog is open." => t("More than one post dialog is open."),
        "More than one post is visible. Open the individual post permalink." => t("More than one post is visible. Open the individual post permalink."),
        "No unique comment box on this post. Nothing was sent." => t("No unique comment box on this post. Nothing was sent."),
        "No unique editor inside the selected comment thread. Nothing was sent." => t("No unique editor inside the selected comment thread. Nothing was sent."),
        "Post changed or reader expired. Refresh or reopen the post." => t("Post changed or reader expired. Refresh or reopen the post."),
        "Selected comment changed or disappeared. Refresh and select it again." => t("Selected comment changed or disappeared. Refresh and select it again."),
        "Selected comment is ambiguous or stale." => t("Selected comment is ambiguous or stale."),
        "Submission was not confirmed in the selected thread. Refresh before trying again; do not resend automatically." => t("Submission was not confirmed in the selected thread. Refresh before trying again; do not resend automatically."),
        "The Facebook editor already contains a draft. Nothing was overwritten." => t("The Facebook editor already contains a draft. Nothing was overwritten."),
        "The Share now button is missing. Nothing was shared." => t("The Share now button is missing. Nothing was shared."),
        "The comment editor has no reliable accessible name. Nothing was sent." => t("The comment editor has no reliable accessible name. Nothing was sent."),
        "The comment editor is ambiguous. Nothing was sent." => t("The comment editor is ambiguous. Nothing was sent."),
        "The post could not be read." => t("The post could not be read."),
        "The reel could not be read." => t("The reel could not be read."),
        "The reel's comments could not be opened." => t("The reel's comments could not be opened."),
        "The selected comment editor changed. Nothing was sent." => t("The selected comment editor changed. Nothing was sent."),
        "The selected comment has no unique Like button. Nothing was changed." => t("The selected comment has no unique Like button. Nothing was changed."),
        "The selected comment has no unique Reply action. Nothing was sent." => t("The selected comment has no unique Reply action. Nothing was sent."),
        "The share dialog closed. Nothing was shared." => t("The share dialog closed. Nothing was shared."),
        "The share dialog has no unique text box. Nothing was shared." => t("The share dialog has no unique text box. Nothing was shared."),
        "The share text box already contains text. Nothing was shared." => t("The share text box already contains text. Nothing was shared."),
        "The share text box is ambiguous. Nothing was shared." => t("The share text box is ambiguous. Nothing was shared."),
        "The share text did not match. Nothing was shared." => t("The share text did not match. Nothing was shared."),
        "The video comments could not be opened." => t("The video comments could not be opened."),
        "There is no pending submission." => t("There is no pending submission."),
        "This post has no unique Share button. Nothing was shared." => t("This post has no unique Share button. Nothing was shared."),
        "This reel has no Like button. Nothing was changed." => t("This reel has no Like button. Nothing was changed."),
        "This reel has no unique Comment button." => t("This reel has no unique Comment button."),
        "This reel has no unique React button. Nothing was changed." => t("This reel has no unique React button. Nothing was changed."),
        "All reels from this notification are already listed." => t("All reels from this notification are already listed."),
        "This reels list expired. Refresh it to continue." => t("This reels list expired. Refresh it to continue."),
        "Unknown reaction. Nothing was changed." => t("Unknown reaction. Nothing was changed."),
        "Facebook has disabled this identity action." => t("Facebook has disabled this identity action."),
        "Finish or cancel the Facebook identity dialog before sending your comment." => t("Finish or cancel the Facebook identity dialog before sending your comment."),
        "Your commenting identity changed. Refresh and choose who to comment as before sending." => t("Your commenting identity changed. Refresh and choose who to comment as before sending."),
        "Your commenting identity changed. Nothing was sent. Refresh before trying again." => t("Your commenting identity changed. Nothing was sent. Refresh before trying again."),
        "Facebook opened more than one identity panel. Close them and try again." => t("Facebook opened more than one identity panel. Close them and try again."),
        "Facebook requested an unsupported identity field. Nothing was submitted." => t("Facebook requested an unsupported identity field. Nothing was submitted."),
        "Facebook did not identify its identity choices." => t("Facebook did not identify its identity choices."),
        "Facebook did not clearly label its identity form. Nothing was submitted." => t("Facebook did not clearly label its identity form. Nothing was submitted."),
        "Facebook opened an unsupported identity form. Nothing was submitted." => t("Facebook opened an unsupported identity form. Nothing was submitted."),
        "Facebook exposed too many identity actions. Nothing was submitted." => t("Facebook exposed too many identity actions. Nothing was submitted."),
        "Facebook exposed ambiguous identity actions. Nothing was submitted." => t("Facebook exposed ambiguous identity actions. Nothing was submitted."),
        "The Facebook identity panel changed or expired. Open Comment as again." => t("The Facebook identity panel changed or expired. Open Comment as again."),
        "The Facebook identity panel changed. Open Comment as again." => t("The Facebook identity panel changed. Open Comment as again."),
        "Finish or cancel the open identity panel first." => t("Finish or cancel the open identity panel first."),
        "Facebook does not offer an available identity selector on this post." => t("Facebook does not offer an available identity selector on this post."),
        "Facebook did not open the identity selector. Your comment was not sent." => t("Facebook did not open the identity selector. Your comment was not sent."),
        "Complete the identity form before continuing." => t("Complete the identity form before continuing."),
        "Facebook has disabled an identity field. Nothing was submitted." => t("Facebook has disabled an identity field. Nothing was submitted."),
        "Facebook requested an unsupported nickname editor. Nothing was submitted." => t("Facebook requested an unsupported nickname editor. Nothing was submitted."),
        "This identity action is unavailable. Nothing was submitted." => t("This identity action is unavailable. Nothing was submitted."),
        "Facebook has not enabled this action. Check the form and try again." => t("Facebook has not enabled this action. Check the form and try again."),
        "Facebook did not confirm the selected commenting identity. Refresh before sending a comment." => t("Facebook did not confirm the selected commenting identity. Refresh before sending a comment."),
        "Facebook has not completed this identity action. Check the information below." => t("Facebook has not completed this identity action. Check the information below."),
        "Close the Facebook identity menu before continuing." => t("Close the Facebook identity menu before continuing."),
        "Facebook did not expose a unique Close action. Close its identity dialog before continuing." => t("Facebook did not expose a unique Close action. Close its identity dialog before continuing."),
        "Facebook has not closed its identity dialog. No comment was sent." => t("Facebook has not closed its identity dialog. No comment was sent."),
        "Facebook did not label a participation question. Open the group on Facebook to answer it." => t("Facebook did not label a participation question. Open the group on Facebook to answer it."),
        "Facebook did not identify a question’s choices." => t("Facebook did not identify a question’s choices."),
        "Facebook’s answer choices are ambiguous." => t("Facebook’s answer choices are ambiguous."),
        "Facebook did not expose its participation questions." => t("Facebook did not expose its participation questions."),
        "The participation questions changed. Refresh before trying again." => t("The participation questions changed. Refresh before trying again."),
        "Answer every participation question." => t("Answer every participation question."),
        "Facebook has not enabled Submit. Check your answers and agreement to the group rules." => t("Facebook has not enabled Submit. Check your answers and agreement to the group rules."),
        "Facebook did not confirm your answers. Check the group before submitting again." => t("Facebook did not confirm your answers. Check the group before submitting again."),
        "Close the participation review on Facebook before trying again." => t("Close the participation review on Facebook before trying again."),
        "Facebook offers no translation for this post or its comments." => t("Facebook offers no translation for this post or its comments."),
        "The post links could not be read." => t("The post links could not be read."),
        "The story could not be read." => t("The story could not be read."),
        "This page shows nothing to manage. You may not be an admin here, or Facebook did not load it." => t("This page shows nothing to manage. You may not be an admin here, or Facebook did not load it."),
        "There is no text field here to type into." => t("There is no text field here to type into."),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message a page script can throw or return has an entry here, so none is
    /// left in English for a user of another language.
    #[test]
    fn every_page_script_message_is_known() {
        let scripts = [
            include_str!("post_scripts/reader.js"),
            include_str!("post_scripts/identities.js"),
            include_str!("post_scripts/questions.js"),
            include_str!("reels.js"),
        ];
        let mut checked = 0;
        for script in scripts {
            for rest in script.split("Error('").skip(1) {
                let end = rest
                    .char_indices()
                    .find(|(i, c)| *c == '\'' && !rest[..*i].ends_with('\\'))
                    .map_or(rest.len(), |(i, _)| i);
                let message = rest[..end].replace("\\'", "'");
                if message != "Check your answer for: " {
                    assert!(translated(&message).is_some(), "{message}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 60, "only {checked} messages found");
        assert_eq!(script_message("Check your answer for: Why?"), "Check your answer for: Why?");
        assert_eq!(
            script_message("Facebook no longer shows \"Remove\" here. Open it again."),
            "Facebook no longer shows \"Remove\" here. Open it again."
        );
    }

    #[test]
    fn chrome_prompt_before_sign_in_error() {
        let prompt = r#"fb: Chrome is asking to allow remote debugging: click "Allow" (needed once, to copy your Facebook login)"#;
        let cause = "error: not logged in to Facebook: run `fb login` (it reuses the session of your normal Chrome; one Allow click)";
        for separator in ["\n", "\r\n", " "] {
            let raw = format!("{prompt}{separator}{cause}");
            assert_eq!(page_error(&raw), "Signed out. Use Backend → Sign in when ready.");
        }
        let expired = "error: the Facebook session expired: run `fb login` to renew it";
        assert_eq!(page_error(&format!("{prompt}\n{expired}")), page_error(expired));
        let other = format!("{prompt}\nerror: unrelated failure");
        assert_eq!(page_error(&other), other);
        assert_eq!(page_error(prompt), prompt);
    }

    #[test]
    fn sign_in_diagnostics_do_not_replace_unrelated_errors() {
        let timeout = "fb: Chrome is asking to allow remote debugging: click \"Allow\" (needed once, to copy your Facebook login) fb: I started Chrome to read the session and it is still open; close it normally error: timed out waiting for the Allow click in Chrome";
        assert_eq!(page_error(timeout), "Chrome did not receive permission in time to import your Facebook session. Close the Chrome window opened by BlindFB. To retry, choose Backend → Sign in. You can sign in directly in a new browser window.");
        assert_eq!(page_error("error: timed out waiting for the Allow click in Chrome"), page_error(timeout));
        assert_eq!(page_error("fb: the Facebook session expired: run `fb login` to renew it"), "Your Facebook session has expired. Use Backend → Sign in to sign in again.");
        assert_eq!(page_error("fb: not logged in to Facebook: run `fb login`"), "Signed out. Use Backend → Sign in when ready.");
        assert_eq!(page_error("fb: other error"), "fb: other error");
    }

    #[test]
    fn the_stack_trace_is_dropped_and_other_errors_pass_through() {
        assert_eq!(
            page_error("js: Error: The reel could not be read.\n    at Object.initialize (<anonymous>:431:26)"),
            "The reel could not be read."
        );
        assert_eq!(page_error("js: TypeError: x is null\n    at y"), "TypeError: x is null");
        assert_eq!(
            page_error("error: not logged in to Facebook: run `fb login` (it reuses the session of your normal Chrome; one Allow click)"),
            "Signed out. Use Backend → Sign in when ready."
        );
        assert_eq!(page_error("not logged in"), "not logged in");
        assert_eq!(
            page_error("error: js: Error: The post could not be read.\n    at x"),
            "The post could not be read."
        );
    }
}
