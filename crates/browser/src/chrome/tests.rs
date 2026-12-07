use super::*;
use crate::field::Field;
use crate::tabs::Tabs;

/// The bar drawn `width` wide, as a window shows it.
fn drawn(chrome: &mut Chrome, fonts: &mut Fonts, width: u32) {
    let mut canvas = Canvas::new(width, HEIGHT as u32);
    chrome.draw(&mut canvas, fonts, false);
}

fn three_tabs() -> Tabs {
    let mut tabs = Tabs::new("https://example.com/");
    tabs.open("about:blank");
    tabs.open("file:///tmp/a.html");
    tabs.get_mut(TabId(1)).unwrap().title = "Example Domain".into();
    tabs
}

#[test]
fn the_bar_shows_its_tabs_in_order_and_their_titles() {
    let mut chrome = Chrome::new().unwrap();
    let tabs = three_tabs();
    chrome.show_tabs(tabs.all(), tabs.current().id).unwrap();
    let outline = chrome.outline().join("\n");
    let first = outline.find("Example Domain").unwrap();
    let last = outline.find("file:///tmp/a.html").unwrap();
    assert!(first < last, "{outline}");
}

#[test]
fn a_click_finds_the_control_under_it() {
    let (mut chrome, mut fonts) = (Chrome::new().unwrap(), Fonts::new());
    let tabs = three_tabs();
    chrome.show_tabs(tabs.all(), tabs.current().id).unwrap();
    drawn(&mut chrome, &mut fonts, 1200);
    let spans = chrome.tab_spans();
    assert_eq!(spans.len(), 3);
    assert!(
        spans.iter().all(|(_, left, right)| right - left > 200.0),
        "room for titles: {spans:?}"
    );
    let (id, left, right) = spans[1];
    assert_eq!(chrome.control_at(&mut fonts, (left + 30.0, 20.0)), Some(Control::Tab(id)));
    assert_eq!(chrome.control_at(&mut fonts, (right - 16.0, 22.0)), Some(Control::CloseTab(id)));
    assert_eq!(chrome.control_at(&mut fonts, (25.0, 62.0)), Some(Control::Back));
    assert_eq!(chrome.control_at(&mut fonts, (600.0, 62.0)), Some(Control::Address));
    assert_eq!(
        chrome.control_at(&mut fonts, (1180.0, 20.0)),
        Some(Control::Window(WindowButton::Close))
    );
    assert_eq!(chrome.control_at(&mut fonts, (900.0, 20.0)), None, "the grip drags the window");
}

#[test]
fn reload_is_stop_while_the_page_loads() {
    let (mut chrome, mut fonts) = (Chrome::new().unwrap(), Fonts::new());
    chrome.show_navigation(false, false, true).unwrap();
    drawn(&mut chrome, &mut fonts, 1000);
    assert_eq!(chrome.control_at(&mut fonts, (97.0, 62.0)), Some(Control::Stop));
}

#[test]
fn the_window_buttons_go_where_the_layout_says() {
    let (mut chrome, mut fonts) = (Chrome::new().unwrap(), Fonts::new());
    chrome.show_window_buttons(&WindowButtons::parse("close:"));
    drawn(&mut chrome, &mut fonts, 1000);
    assert_eq!(
        chrome.control_at(&mut fonts, (20.0, 20.0)),
        Some(Control::Window(WindowButton::Close))
    );
    assert_eq!(chrome.control_at(&mut fonts, (980.0, 20.0)), None);
}

#[test]
fn a_click_in_the_field_lands_between_the_nearest_letters() {
    let (mut chrome, mut fonts) = (Chrome::new().unwrap(), Fonts::new());
    let mut field = Field::default();
    field.set("bek.uz");
    chrome.show_address(AddressView::Editing(&field, "")).unwrap();
    drawn(&mut chrome, &mut fonts, 1000);
    let start = page::on_screen(&chrome.document, chrome.parts.run, chrome.viewport).unwrap().x;
    assert_eq!(chrome.caret_at(&mut fonts, field.text(), start - 20.0), 0);
    assert_eq!(chrome.caret_at(&mut fonts, field.text(), start + 500.0), 6);
    let style = TextStyle::new(14.0, FontWeight::Regular, Color::BLACK);
    let dot = start + fonts.width("bek", style) + 1.0;
    assert_eq!(chrome.caret_at(&mut fonts, field.text(), dot), 3);
}

#[test]
fn a_long_address_moves_along_to_keep_the_caret_in_view() {
    let (mut chrome, mut fonts) = (Chrome::new().unwrap(), Fonts::new());
    let mut field = Field::default();
    field.set(&format!("https://bek.uz/{}", "a".repeat(300)));
    chrome.show_address(AddressView::Editing(&field, "")).unwrap();
    drawn(&mut chrome, &mut fonts, 800);
    assert!(chrome.offset > 0.0, "the end of the text is in view");
    field.place(0, false);
    chrome.show_address(AddressView::Editing(&field, "")).unwrap();
    drawn(&mut chrome, &mut fonts, 800);
    assert!(chrome.offset < 1.0, "and its start, once the caret is there: {}", chrome.offset);
}
