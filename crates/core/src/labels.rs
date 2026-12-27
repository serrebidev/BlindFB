//! Facebook's own words that the Rust side reads in backend output, per language.
//! The page-side table is `post_scripts/labels.js`; French values come from
//! `docs/fr-labels.md`. Facebook writes the apostrophe as ’ (U+2019).

/// A Turkish profile tooltip sometimes shares the same text node as the name.
pub fn without_verified_tip(name: &str) -> &str {
    const TIP: &str = "Doğrulanmış rozetine sahip hesapların kimliği doğrulanmıştır.";
    match name.split_once(TIP) {
        Some(("", _)) => "",
        Some((prefix, _)) if prefix.ends_with(' ') => prefix.trim_end_matches(" / ").trim_end(),
        _ => name,
    }
}

/// Turkish Facebook includes both a short timestamp and its long form in
/// the author. Match the pair, since "2d" alone can also mean two days.
pub fn turkish_time<'a>(header: &'a str, short: &str) -> Option<&'a str> {
    let short = short.trim_end_matches(',');
    let (count, unit) = [("s", "saat"), ("d", "dakika"), ("g", "gün")]
        .iter().find_map(|(suffix, unit)| short.strip_suffix(suffix).map(|n| (n, unit)))?;
    count.parse::<u32>().ok()?;
    let full = format!("{count} {unit} önce");
    let singular = (count == "1").then(|| format!("bir {unit} önce"));
    header.split(" / ").find(|part| {
        let value = part.trim_end_matches(',');
        let value = value.strip_prefix("yaklaşık ").or_else(|| value.strip_prefix("Yaklaşık ")).unwrap_or(value);
        value == full || singular.as_ref().is_some_and(|one| value.eq_ignore_ascii_case(one))
    })
}

/// Facebook sometimes fills the timestamp slot with scrambled link text.
/// Only inspect that slot, never a message, profile name or actual link.
pub fn scrambled_feed_time(time: &str) -> bool {
    // Video timestamps can carry a watch token with no domain separator.
    if let Some(token) = time.strip_prefix("watch") {
        if token.chars().count() >= 24 && token.starts_with(char::is_uppercase)
            && token.chars().all(char::is_alphanumeric)
            && token.bytes().any(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    let Some((prefix, tail)) = time.split_once(".com") else { return false };
    prefix.len() >= 4 && prefix.bytes().all(|c| c.is_ascii_alphanumeric())
        && (time.bytes().any(|c| c.is_ascii_digit())
            || (prefix.bytes().any(|c| c.is_ascii_uppercase())
                && prefix.bytes().any(|c| c.is_ascii_lowercase())))
        && tail.starts_with(char::is_uppercase)
        && tail.chars().take(12).count() == 12
}

pub fn turkish_date(part: &str) -> bool {
    let Some((date, clock)) = part.split_once(", ") else { return false };
    let Some((h, m)) = clock.split_once(':') else { return false };
    let fields: Vec<_> = date.split_whitespace().collect();
    matches!(fields.as_slice(), [day, "Ocak" | "Şubat" | "Mart" | "Nisan" | "Mayıs" |
        "Haziran" | "Temmuz" | "Ağustos" | "Eylül" | "Ekim" | "Kasım" | "Aralık", year,
        "Pazartesi" | "Salı" | "Çarşamba" | "Perşembe" | "Cuma" | "Cumartesi" | "Pazar"]
        if day.parse::<u8>().is_ok() && year.parse::<u16>().is_ok()
        && h.parse::<u8>().is_ok() && m.parse::<u8>().is_ok())
}

/// Facebook may place a "View post" action between two date fields. A separate backend timestamp can be in another time zone.
/// Require a matching pair before replacing that timestamp.
pub fn turkish_header_date(header: &str) -> Option<(&str, &str)> {
    let mut parts = header.split(" / ").filter(|part| !feed_noise(part));
    let mut previous = parts.next()?;
    let mut found = None;
    for part in parts {
        if turkish_date(part) {
            let (date, clock) = part.split_once(", ")?;
            let mut words = date.split_whitespace();
            let short = format!("{} {}", words.next()?, words.next()?);
            let candidate = previous.trim_end_matches(',');
            if candidate == short || candidate == format!("{short}, {clock}") {
                if found.is_some() {
                    return None;
                }
                found = Some((previous, part));
            }
        }
        previous = part;
    }
    found
}

/// Badge and status parts of a feed author line that are not a name.
pub const FEED_NOISE: &[&str] = &[
    "Online status indicator",
    "Çevrimiçi durum göstergesi",
    "Active",
    "Verified account",
    "Doğrulanmış Hesap",
    "Senin için öneriliyor",
    "Gönderiyi gör",
    "Takip Et",
    "Suggested for you",
    "Shared with Public",
    "Follow",
    "View more comments",
    "Indicateur de statut en ligne",
    "En ligne",
    "Compte vérifié",
    "Suggestions pour vous",
    "Partagé avec Public",
    "Partagé avec : Public",
    "Suivre",
    "Voir plus de commentaires",
];

/// Words that join two names in one author line ("A follows B", "A est avec B").
pub const AUTHOR_JOINERS: &[&str] = &[
    "and", "follows", "is with", "is in", "is at", "et", "suit", "est avec", "est à",
];

/// The truncation marker Facebook appends to long feed text.
pub const SEE_MORE_SUFFIXES: &[&str] = &["… See more", "… En voir plus", "… Voir plus", "… Daha fazlasını gör"];

/// A notification about several reels at once ("X posted 3 new reels"); French supposed.
pub const MANY_REELS: &[&str] = &[" new reels", " nouveaux reels", " nouvelles vidéos reels"];

/// The verb between the author and the rest of a reel notification.
pub const POSTED: &[&str] = &[" posted ", " a publié "];

/// The link to a reel's owner ("View owner profile", "Voir profil du propriétaire").
pub const OWNER_PROFILE: &[&str] = &["owner profile", "profil du propriétaire"];

/// An author part that is only one of Facebook's own badge words.
/// Case does not matter: French writes "Indicateur de statut En ligne".
pub fn feed_noise(part: &str) -> bool {
    let part = part.to_lowercase();
    FEED_NOISE.iter().any(|noise| noise.to_lowercase() == part) || part.starts_with("vous suivez ")
}

/// The Follow link Facebook glues to a page name ("Oh My Mag · Suivre").
pub const FOLLOW_SUFFIXES: &[&str] = &[" · Follow", " · Suivre", " · Takip Et"];

/// An author part without a trailing " · Follow" / " · Suivre".
pub fn without_follow(part: &str) -> &str {
    FOLLOW_SUFFIXES
        .iter()
        .find_map(|suffix| part.strip_suffix(suffix))
        .unwrap_or(part)
        .trim()
}

/// Feed text without Facebook's "… See more" marker, in any language.
pub fn without_see_more(text: &str) -> &str {
    SEE_MORE_SUFFIXES
        .iter()
        .find_map(|suffix| text.strip_suffix(suffix))
        .unwrap_or(text)
}

/// The author of a reel notification: the text before "posted".
pub fn reel_notification_author(text: &str) -> &str {
    POSTED
        .iter()
        .filter_map(|verb| text.split_once(verb).map(|(author, _)| author))
        .min_by_key(|author| author.len())
        .unwrap_or(text)
}

/// Whether a notification announces several reels at once.
pub fn many_reels(text: &str) -> bool {
    let text = text.to_lowercase();
    MANY_REELS.iter().any(|words| text.contains(words))
}

/// Whether a link label names the reel's owner profile.
pub fn owner_profile(label: &str) -> bool {
    let label = label.to_lowercase();
    OWNER_PROFILE.iter().any(|words| label.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_feed_badges_are_noise() {
        assert!(feed_noise("Compte vérifié"));
        assert!(feed_noise("Suivre"));
        assert!(feed_noise("Vous suivez JECK"));
        assert!(feed_noise("Indicateur de statut En ligne"));
        assert!(!feed_noise("Oh My Mag"));
    }

    #[test]
    fn see_more_markers_are_removed_in_each_language() {
        assert_eq!(
            without_see_more("On a un problème… En voir plus"),
            "On a un problème"
        );
        assert_eq!(without_see_more("Text… See more"), "Text");
        assert_eq!(without_see_more("No marker"), "No marker");
    }

    #[test]
    fn reel_notifications_read_in_french() {
        assert!(many_reels("JECK a publié 3 nouveaux reels."));
        assert!(many_reels("Ann posted 3 new reels."));
        assert_eq!(
            reel_notification_author("JECK a publié 3 nouveaux reels."),
            "JECK"
        );
        assert_eq!(reel_notification_author("Ann posted 3 new reels."), "Ann");
        assert!(owner_profile("JECK, voir le profil du propriétaire"));
        assert!(owner_profile("Voir profil du propriétaire"));
        assert!(owner_profile("View owner profile"));
    }
}
