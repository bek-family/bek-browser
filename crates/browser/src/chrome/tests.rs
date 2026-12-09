use super::*;
use crate::field::Field;
use crate::prompts::{Permission, Question};
use crate::tabs::Tabs;

/// The bar drawn `width` wide, as a window shows it.
fn drawn(chrome: &mut Chrome, fonts: &mut Fonts, width: u32) {
    let mut canvas = Canvas::new(width, chrome.height() as u32);
    chrome.draw(&mut canvas, fonts, false, 1.0);
}

fn three_tabs() -> Tabs {
    let mut tabs = Tabs::new("https://example.com/");
    tabs.open("about:blank");
    tabs.open("file:///tmp/a.html");
    tabs.get_mut(TabId(1)).unwrap().title = "Example Domain".into();
    tabs
}

/// What the bar shows for `tabs` at rest.
fn at_rest(tabs: &Tabs) -> Shown<'_> {
    Shown {
        tabs: tabs.all(),
        current: tabs.current(),
        address: field_view::Shown::Resting(&tabs.current().address),
        finding: None,
        prompt: None,
        downloads: false,
        open: None,
        bookmarked: false,
        frame: Frame::default(),
        ways: tabs.current().history,
    }
}

#[test]
fn the_bar_shows_its_tabs_in_order_and_their_titles() {
    let mut chrome = Chrome::new(Language::English).unwrap();
    let tabs = three_tabs();
    chrome.show(&at_rest(&tabs)).unwrap();
    let outline = chrome.outline().join("\n");
    let first = outline.find("Example Domain").unwrap();
    let last = outline.find("file:///tmp/a.html").unwrap();
    assert!(first < last, "{outline}");
    assert!(outline.contains("New tab"), "a blank tab is a new tab: {outline}");
}

#[test]
fn a_click_finds_the_control_under_it() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let tabs = three_tabs();
    chrome.show(&at_rest(&tabs)).unwrap();
    drawn(&mut chrome, &mut fonts, 1200);
    let spans = chrome.tab_spans();
    assert_eq!(spans.len(), 3);
    assert!(spans.iter().all(|(_, l, r)| r - l > 200.0), "room for titles: {spans:?}");
    let (id, left, right) = spans[1];
    assert_eq!(chrome.control_at(&mut fonts, (left + 30.0, 20.0)), Some(Control::Tab(id)));
    assert_eq!(chrome.control_at(&mut fonts, (right - 16.0, 22.0)), Some(Control::CloseTab(id)));
    assert_eq!(chrome.control_at(&mut fonts, (25.0, 62.0)), Some(Control::Back));
    assert_eq!(chrome.control_at(&mut fonts, (600.0, 62.0)), Some(Control::Address));
    assert_eq!(chrome.control_at(&mut fonts, (1175.0, 62.0)), Some(Control::Menu));
    let close = chrome.control_at(&mut fonts, (1180.0, 20.0));
    assert_eq!(close, Some(Control::Window(WindowButton::Close)));
    assert_eq!(chrome.control_at(&mut fonts, (900.0, 20.0)), None, "the grip drags the window");
}

#[test]
fn reload_is_stop_while_the_page_loads_and_a_zoom_shows() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let mut tabs = Tabs::new("https://bek.uz/");
    let tab = tabs.get_mut(TabId(1)).unwrap();
    (tab.loading, tab.progress, tab.zoom) = (true, 40, 125);
    chrome.show(&at_rest(&tabs)).unwrap();
    drawn(&mut chrome, &mut fonts, 1000);
    assert_eq!(chrome.control_at(&mut fonts, (97.0, 62.0)), Some(Control::Stop));
    assert!(chrome.outline().join("\n").contains("125%"));
}

#[test]
fn the_window_buttons_go_where_the_layout_says() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    chrome.show_window_buttons(&WindowButtons::parse("close:"));
    drawn(&mut chrome, &mut fonts, 1000);
    let close = chrome.control_at(&mut fonts, (20.0, 20.0));
    assert_eq!(close, Some(Control::Window(WindowButton::Close)));
    assert_eq!(chrome.control_at(&mut fonts, (980.0, 20.0)), None);
}

#[test]
fn a_click_in_the_field_lands_between_the_nearest_letters() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let tabs = Tabs::new("https://bek.uz/");
    let mut field = Field::default();
    field.set("bek.uz");
    let shown = Shown { address: field_view::Shown::Editing(&field, ""), ..at_rest(&tabs) };
    chrome.show(&shown).unwrap();
    drawn(&mut chrome, &mut fonts, 1000);
    let start = chrome.caret_area().unwrap().x;
    assert_eq!(chrome.address_caret_at(&mut fonts, field.text(), 0.0), 0);
    assert_eq!(chrome.address_caret_at(&mut fonts, field.text(), start + 500.0), 6);
    let style = render::TextStyle::new(14.0, render::FontWeight::Regular, render::Color::BLACK);
    let text_start = start - fonts.width("bek.uz", style);
    let dot = text_start + fonts.width("bek", style) + 1.0;
    assert_eq!(chrome.address_caret_at(&mut fonts, field.text(), dot), 3);
}

#[test]
fn a_long_address_moves_along_to_keep_the_caret_in_view() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let tabs = Tabs::new("https://bek.uz/");
    let mut field = Field::default();
    field.set(&format!("https://bek.uz/{}", "a".repeat(300)));
    let shown = Shown { address: field_view::Shown::Editing(&field, ""), ..at_rest(&tabs) };
    chrome.show(&shown).unwrap();
    drawn(&mut chrome, &mut fonts, 800);
    assert!(chrome.address_offset() > 0.0, "the end of the text is in view");
    field.place(0, false);
    let shown = Shown { address: field_view::Shown::Editing(&field, ""), ..at_rest(&tabs) };
    chrome.show(&shown).unwrap();
    drawn(&mut chrome, &mut fonts, 800);
    assert!(chrome.address_offset() < 1.0, "and its start: {}", chrome.address_offset());
}

#[test]
fn the_find_row_and_a_question_each_add_a_row_below_the_toolbar() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let tabs = Tabs::new("https://meet.bek.uz/");
    let mut field = Field::default();
    field.set("salom");
    let finding = Finding { line: field_view::Shown::Editing(&field, ""), matches: Some(3) };
    let question = Question::Permission(Permission::Camera);
    let prompt = Prompt { id: 7, tab: TabId(1), host: "meet.bek.uz".into(), question };
    let shown = Shown { finding: Some(finding), prompt: Some(&prompt), ..at_rest(&tabs) };
    chrome.show(&shown).unwrap();
    assert!((chrome.height() - (HEIGHT + 2.0 * ROW)).abs() < f32::EPSILON);
    drawn(&mut chrome, &mut fonts, 1000);
    let outline = chrome.outline().join("\n");
    assert!(outline.contains("3 matches"), "{outline}");
    assert!(outline.contains("meet.bek.uz wants to use your camera"), "{outline}");
    assert_eq!(chrome.control_at(&mut fonts, (150.0, HEIGHT + 20.0)), Some(Control::FindField));
    assert_eq!(chrome.control_at(&mut fonts, (975.0, HEIGHT + 20.0)), Some(Control::FindClose));
    let allow = chrome.control_at(&mut fonts, (955.0, HEIGHT + ROW + 20.0));
    assert_eq!(allow, Some(Control::Allow));
    chrome.show(&at_rest(&tabs)).unwrap();
    assert!((chrome.height() - HEIGHT).abs() < f32::EPSILON, "both rows gone");
}

#[test]
fn a_site_icon_takes_the_globes_place() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let mut tabs = Tabs::new("https://bek.uz/");
    let tab = tabs.get_mut(TabId(1)).unwrap();
    tab.icon = Some(crate::tabs::Picture { width: 2, height: 2, rgba: vec![255; 16] });
    tab.icon_serial = 1;
    chrome.show(&at_rest(&tabs)).unwrap();
    drawn(&mut chrome, &mut fonts, 800);
    let outline = chrome.outline().join("\n");
    assert!(outline.contains("img"), "{outline}");
}

#[test]
fn a_certificate_opened_anyway_shows_a_warning_not_a_lock() {
    let mut chrome = Chrome::new(Language::English).unwrap();
    let mut tabs = Tabs::new("https://self-signed.uz/");
    chrome.show(&at_rest(&tabs)).unwrap();
    assert!(chrome.outline().join("\n").contains("\"lock\""));
    tabs.get_mut(TabId(1)).unwrap().trusted = false;
    chrome.show(&at_rest(&tabs)).unwrap();
    let outline = chrome.outline().join("\n");
    assert!(outline.contains("\"warning\"") && !outline.contains("\"lock\""), "{outline}");
}

#[test]
fn a_bar_drawn_at_twice_its_scale_finds_its_controls_at_the_same_places() {
    let (mut chrome, mut fonts) = (Chrome::new(Language::English).unwrap(), Fonts::new());
    let tabs = three_tabs();
    chrome.show(&at_rest(&tabs)).unwrap();
    let mut canvas = Canvas::new(2400, (HEIGHT * 2.0) as u32);
    chrome.draw(&mut canvas, &mut fonts, false, 2.0);
    assert_eq!(chrome.control_at(&mut fonts, (25.0, 62.0)), Some(Control::Back));
    assert_eq!(chrome.control_at(&mut fonts, (600.0, 62.0)), Some(Control::Address));
    let (_, left, right) = chrome.tab_spans()[0];
    assert!(right - left > 200.0 && right < 600.0, "in the window's pixels: {left}..{right}");
}
