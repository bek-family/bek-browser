use super::*;

/// Every page of the browser's own, and the words its code writes.
const PAGES: [&str; 20] = [
    include_str!("../../ui/app-status.html"),
    include_str!("../../ui/chrome.html"),
    include_str!("../../ui/download.html"),
    include_str!("../../ui/downloads.html"),
    include_str!("../../ui/error.html"),
    include_str!("../../ui/listing.html"),
    include_str!("../../ui/menu.html"),
    include_str!("../../ui/need.html"),
    include_str!("../../ui/settings.html"),
    include_str!("../../ui/site.html"),
    include_str!("../../ui/start.html"),
    include_str!("../../ui/suggestion.html"),
    include_str!("../../ui/suggestions.html"),
    include_str!("../../ui/tab.html"),
    include_str!("../../ui/tile.html"),
    crate::error_page::TITLE,
    crate::error_page::UNTRUSTED,
    crate::error_page::UNTRUSTED_WHY,
    crate::apps::NOT_INSTALLED,
    crate::app_window::NOT_AN_APP,
];

/// What is shown as it is in every language: keys, names, numbers.
const KEPT: [&str; 14] = [
    "Ctrl+T",
    "Ctrl+N",
    "Ctrl+Shift+N",
    "Ctrl+F",
    "Ctrl+P",
    "Ctrl+J",
    "F12",
    "DuckDuckGo",
    "Google",
    "Bing",
    "Yandex",
    "English",
    "bek-browser",
    "bek",
];

/// Whether `text` is words: letters outside its `{blanks}`.
fn has_words(text: &str) -> bool {
    let mut depth = 0;
    text.chars().any(|c| {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        depth == 0 && c.is_alphabetic()
    })
}

fn every_word() -> Vec<&'static str> {
    let mut all: Vec<&str> = PAGES.iter().flat_map(|page| words(page)).collect();
    all.extend(crate::apps::FIELD_MENU.iter().map(|(_, words)| *words));
    all.retain(|text| has_words(text) && !KEPT.contains(text) && !is_language_name(text));
    all.sort_unstable();
    all.dedup();
    all
}

/// The languages' own names, each written in itself.
fn is_language_name(text: &str) -> bool {
    ["Oʻzbekcha", "Русский"].contains(&text)
}

/// The `{blanks}` of `text`, in order.
fn blanks(text: &str) -> Vec<&str> {
    text.match_indices('{')
        .filter_map(|(at, _)| Some(&text[at..=at + text[at..].find('}')?]))
        .collect()
}

#[test]
fn every_word_of_every_page_has_its_translation_and_no_translation_is_left_over() {
    let all = every_word();
    for language in [Language::Uzbek, Language::Russian] {
        let table = language.table().unwrap();
        let missing: Vec<&&str> = all.iter().filter(|text| !table.contains_key(*text)).collect();
        assert_eq!(missing, Vec::<&&str>::new(), "{language:?} lacks these");
        let unused: Vec<&&str> = table.keys().filter(|text| !all.contains(text)).collect();
        assert_eq!(unused, Vec::<&&str>::new(), "{language:?} has these no page says");
        for (english, translated) in table {
            let (mut want, mut have) = (blanks(english), blanks(translated));
            want.sort_unstable();
            have.sort_unstable();
            assert_eq!(want, have, "{language:?}: {translated}");
            assert!(!translated.contains(['<', '&', '"']), "{language:?}: {translated} is markup");
        }
    }
}

#[test]
fn a_page_is_translated_its_icons_style_and_spaces_kept() {
    let markup = "<div title=\"Menu\" data-title=\"Menu\">\n  <x-icon>close</x-icon> Close \
                  <input placeholder=\"Search or type an address\"><b>Unknown</b></div>";
    let uz = Language::Uzbek.markup(markup);
    assert_eq!(
        uz,
        "<div title=\"Menyu\" data-title=\"Menu\">\n  <x-icon>close</x-icon> Yopish \
         <input placeholder=\"Qidiring yoki manzil yozing\"><b>Unknown</b></div>"
    );
    assert!(matches!(Language::English.markup(markup), Cow::Borrowed(_)));
    assert_eq!(Language::Russian.text("New tab"), "Новая вкладка");
    assert_eq!(Language::of("ru-RU"), Language::Russian);
    assert_eq!(Language::of("de"), Language::English);
}
