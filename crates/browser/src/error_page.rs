//! The page shown in place of one that could not be opened: what went
//! wrong, in the browser's own words and look (`ui/error.html`), its
//! address and the reason written as text, never as markup.

const TEMPLATE: &str = include_str!("../ui/error.html");

/// Why a page could not be opened, as its title says.
const TITLE: &str = "This page could not be opened";
/// The title when the site's certificate is not trusted.
const UNTRUSTED: &str = "This site may not be the one it says";
/// Why, when the site's certificate is not trusted.
const UNTRUSTED_WHY: &str =
    "Its certificate is not trusted, so what you send it could be read or changed on the way.";

/// The page for `address`, which failed for `reason`.
#[must_use]
pub fn failed(address: &str, reason: &str) -> String {
    page(TITLE, reason, address)
}

/// The page for `address`, whose certificate is not trusted.
#[must_use]
pub fn untrusted(address: &str) -> String {
    page(UNTRUSTED, UNTRUSTED_WHY, address)
}

fn page(title: &str, message: &str, address: &str) -> String {
    TEMPLATE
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
        let page = failed("https://a.uz/<script>", "Could not resolve \"a.uz\" & more");
        assert!(page.contains("https://a.uz/&lt;script&gt;"));
        assert!(page.contains("Could not resolve &quot;a.uz&quot; &amp; more"));
        assert!(!page.contains("<script>"));
        assert!(page.contains(TITLE));
    }

    #[test]
    fn an_untrusted_site_says_why() {
        assert!(untrusted("https://self-signed.uz/").contains(UNTRUSTED_WHY));
    }
}
