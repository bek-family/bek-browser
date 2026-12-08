//! The page shown in place of one that could not be opened: what went
//! wrong, in the browser's own words and look (`ui/error.html`), its
//! address and the reason written as text, never as markup.

use crate::language::Language;

const TEMPLATE: &str = include_str!("../ui/error.html");

/// Why a page could not be opened, as its title says.
pub(crate) const TITLE: &str = "This page could not be opened";
/// The title when the site's certificate is not trusted.
pub(crate) const UNTRUSTED: &str = "This site may not be the one it says";
/// Why, when the site's certificate is not trusted.
pub(crate) const UNTRUSTED_WHY: &str =
    "Its certificate is not trusted, so what you send it could be read or changed on the way.";

/// The page for `address`, which failed for `reason`, in `language`.
#[must_use]
pub fn failed(address: &str, reason: &str, language: Language) -> String {
    page(language.text(TITLE), reason, (address, language))
}

/// The page for `address`, whose certificate is not trusted, in
/// `language`.
#[must_use]
pub fn untrusted(address: &str, language: Language) -> String {
    page(language.text(UNTRUSTED), language.text(UNTRUSTED_WHY), (address, language))
}

fn page(title: &str, message: &str, (address, language): (&str, Language)) -> String {
    TEMPLATE
        .replace("{{lang}}", language.code())
        .replace("{{title}}", &escaped(title))
        .replace("{{message}}", &escaped(message))
        .replace("{{address}}", &escaped(address))
}

/// `text` as HTML's text: its markup characters written as references.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_and_the_reason_are_text_not_markup() {
        let page =
            failed("https://a.uz/<script>", "Could not resolve \"a.uz\" & more", Language::English);
        assert!(page.contains("https://a.uz/&lt;script&gt;"));
        assert!(page.contains("Could not resolve &quot;a.uz&quot; &amp; more"));
        assert!(!page.contains("<script>"));
        assert!(page.contains(TITLE));
    }

    #[test]
    fn an_untrusted_site_says_why() {
        assert!(untrusted("https://self-signed.uz/", Language::English).contains(UNTRUSTED_WHY));
        let uz = untrusted("https://self-signed.uz/", Language::Uzbek);
        assert!(uz.contains("lang=\"uz\"") && uz.contains(Language::Uzbek.text(UNTRUSTED)));
    }
}
