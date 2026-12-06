//! Facebook's own "Actions for this post" menu, through the backend's
//! `fb post-menu`: Interested / Not interested (feed posts only), Save,
//! Snooze, Hide, Report and whatever those open next. Each step presses one
//! more of Facebook's own labels, so any language works.

/// Arguments for `fb post-menu`: open the post's menu, then press `path` in order.
pub fn args(post: &str, path: &[String]) -> Vec<String> {
    let mut args = vec!["post-menu".to_owned(), post.to_owned()];
    for label in path {
        args.push("--press".to_owned());
        args.push(label.clone());
    }
    args
}

/// Use the parent's menu when Facebook can only show an attachment's own controls.
/// The returned target stays fixed while the user walks that menu.
pub fn open(fb: &crate::Fb, post: &str, path: &[String]) -> Result<(String, String), String> {
    menu_with_parent(
        post,
        path,
        |target| {
            let args = args(target, path);
            fb.run(&args.iter().map(String::as_str).collect::<Vec<_>>())
        },
        || crate::posts::photo_parent(fb, post),
    )
}

fn menu_with_parent(
    post: &str,
    path: &[String],
    mut request: impl FnMut(&str) -> Result<String, String>,
    parent: impl FnOnce() -> Option<String>,
) -> Result<(String, String), String> {
    let original = request(post);
    if path.is_empty()
        && crate::posts::is_photo_url(&crate::fb::web_url(post))
        && !original.as_ref().is_ok_and(|output| parse(output).feed_card)
    {
        if let Some(parent) = parent() {
            if let Ok(output) = request(&parent) {
                if !parse(&output).choices.is_empty() {
                    return Ok((parent, output));
                }
            }
        }
    }
    original.map(|output| (post.to_owned(), output))
}

#[derive(Debug, Default, PartialEq)]
pub struct Choice {
    pub label: String,
    pub detail: String,
    pub on: bool,
}

/// What shows after the last press.
#[derive(Debug, Default, PartialEq)]
pub struct Step {
    /// Worked on the post's feed card, where Interested / Not interested live.
    pub feed_card: bool,
    /// Nothing is left open: the last press finished the action.
    pub done: bool,
    pub title: String,
    pub text: Vec<String>,
    pub choices: Vec<Choice>,
    /// Facebook's own confirmations ("Post hidden").
    pub notes: Vec<String>,
}

pub fn parse(output: &str) -> Step {
    let mut step = Step::default();
    for line in output.lines() {
        let mut fields = line.split('\t');
        let field = |value: Option<&str>| value.unwrap_or("").trim().to_owned();
        match fields.next() {
            Some("from") => step.feed_card = fields.next() == Some("feed"),
            Some("done") => step.done = true,
            Some("title") => step.title = field(fields.next()),
            Some("text") => step.text.push(field(fields.next())),
            Some("note") => step.notes.push(field(fields.next())),
            Some("option") => step.choices.push(Choice {
                label: field(fields.next()),
                detail: field(fields.next()),
                on: fields.next() == Some("on"),
            }),
            _ => {}
        }
    }
    step.text.retain(|line| !line.is_empty());
    step.notes.retain(|line| !line.is_empty());
    step.choices.retain(|choice| !choice.label.is_empty());
    step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_menu_falls_back_to_its_parent_only_before_a_choice_is_made() {
        let photo = "/photo/?fbid=12&set=pcb.34";
        let parent = "https://www.facebook.com/permalink.php?story_fbid=34&id=56";
        let photo_menu = "from\tpost\noption\tDownload\t\t\n";
        let parent_menu = "from\tpost\noption\tSnooze Example for 30 days\t\t\n";
        let mut requested = Vec::new();
        let result = menu_with_parent(
            photo,
            &[],
            |target| {
                requested.push(target.to_owned());
                Ok(if target == photo { photo_menu } else { parent_menu }.to_owned())
            },
            || Some(parent.to_owned()),
        ).unwrap();
        assert_eq!(requested, [photo, parent]);
        assert_eq!(result, (parent.to_owned(), parent_menu.to_owned()));
        let feed = "from\tfeed\noption\tNot interested\t\t\n";
        assert_eq!(menu_with_parent(photo, &[], |_| Ok(feed.to_owned()), || panic!("already on feed")).unwrap().0, photo);
        assert_eq!(menu_with_parent(photo, &["Save post".to_owned()], |_| Ok(photo_menu.to_owned()), || panic!("must not replay presses")).unwrap().0, photo);
        assert_eq!(menu_with_parent(photo, &[], |_| Ok(photo_menu.to_owned()), || None).unwrap().0, photo);
    }

    #[test]
    fn args_press_each_label_in_order() {
        let path = ["More options".to_owned(), "Snooze Ann for 30 days".to_owned()];
        assert_eq!(
            args("/ann/posts/1", &path),
            [
                "post-menu",
                "/ann/posts/1",
                "--press",
                "More options",
                "--press",
                "Snooze Ann for 30 days"
            ]
        );
    }

    #[test]
    fn reads_a_menu_step() {
        let raw = "from\tfeed\ntitle\tFeed story\noption\tInterested\tMore like this\t\noption\tNot interested\t\t\noption\tTurn on notifications\t\ton\n";
        let step = parse(raw);
        assert!(step.feed_card && !step.done);
        assert_eq!(step.title, "Feed story");
        assert_eq!(step.choices.len(), 3);
        assert_eq!(step.choices[0].detail, "More like this");
        assert!(step.choices[2].on);
    }

    #[test]
    fn reads_a_finished_step_from_the_post_page() {
        let raw = "feedcard\tcard 3 removed\nfrom\tpost\ndone\nnote\tPost hidden\n";
        let step = parse(raw);
        assert!(step.done && !step.feed_card);
        assert_eq!(step.notes, ["Post hidden"]);
    }
}
