use super::*;
use crate::chrome::HEIGHT;
use crate::input::{Button, Cursor, Key, Modifiers, Pointer};
use crate::keys::Command;
use crate::settings::Search;
use crate::settings_page::Change;
use crate::updates::{Release, State as UpdateState, Updates};
use crate::window_buttons::WindowButton;

/// No file exists: what is typed is a site or a search.
fn no_files(_: &Path) -> bool {
    false
}

fn window(address: Option<&str>) -> Window {
    let addresses: Vec<String> = address.into_iter().map(str::to_owned).collect();
    // Its profile is kept nowhere: a test neither reads nor writes the
    // person's.
    let mut window = Window::with_files(&addresses, no_files).unwrap();
    window.start();
    drawn(&mut window);
    window
}

/// The bar drawn as a window 1200 pixels wide shows it, so that the mouse
/// finds its controls where they are drawn.
fn drawn(window: &mut Window) {
    let height = window.bar_height() as u32;
    window.draw(&mut Canvas::new(1200, height), false, 1.0);
}

fn press(window: &mut Window, button: Button, at: (f32, f32)) -> Outcome {
    let action = Pointer::Press { button, clicks: 1 };
    window.handle(Event::Pointer { action, at, modifiers: Modifiers::NONE })
}

fn click(window: &mut Window, at: (f32, f32)) -> Vec<Effect> {
    let mut effects = press(window, Button::Primary, at).effects;
    let release = Pointer::Release { button: Button::Primary };
    effects.extend(
        window.handle(Event::Pointer { action: release, at, modifiers: Modifiers::NONE }).effects,
    );
    drawn(window);
    effects
}

fn shortcut(window: &mut Window, key: Key, modifiers: Modifiers) -> Outcome {
    let outcome = window.handle(Event::Shortcut { key, modifiers });
    drawn(window);
    outcome
}

fn key(window: &mut Window, key: Key) -> Vec<Effect> {
    window.handle(Event::Key { key, modifiers: Modifiers::NONE }).effects
}

/// Where the tab `place` is on the strip: its middle, and its close
/// button.
fn tab_at(window: &Window, place: usize) -> ((f32, f32), (f32, f32)) {
    let (_, left, right) = window.chrome.tab_spans()[place];
    ((f32::midpoint(left, right) - 20.0, 20.0), (right - 16.0, 22.0))
}

#[test]
fn a_window_of_no_address_starts_on_the_start_page_the_field_ready() {
    let mut window = Window::with_files(&[], no_files).unwrap();
    let effects = window.start();
    assert_eq!(effects, [Effect::OpenApp(TabId(1)), Effect::Show(TabId(1)), Effect::FocusBar]);
    assert_eq!(window.editing().map(Field::text), Some(""));
    assert!(window.shows_app(TabId(1)) || window.starts.contains(&TabId(1)));
}

#[test]
fn a_window_on_an_address_starts_on_its_page() {
    let mut window = Window::with_files(&["bek.uz".into()], no_files).unwrap();
    let uri = "https://bek.uz".to_owned();
    let start = window.start();
    assert_eq!(
        start,
        [Effect::Open { tab: TabId(1), uri }, Effect::Show(TabId(1)), Effect::FocusPage(TabId(1))]
    );
    assert!(window.editing().is_none());
}

#[test]
fn each_address_opens_a_tab_in_order_the_first_in_front() {
    let addresses = ["a.com".to_owned(), "b.com".to_owned()];
    let mut window = Window::with_files(&addresses, no_files).unwrap();
    let effects = window.start();
    let (a, b) = ("https://a.com".to_owned(), "https://b.com".to_owned());
    let shown = [Effect::Show(TabId(1)), Effect::FocusPage(TabId(1))];
    assert_eq!(
        effects[..2],
        [Effect::Open { tab: TabId(1), uri: a }, Effect::Open { tab: TabId(2), uri: b }]
    );
    assert_eq!(effects[2..], shown);
}

#[test]
fn what_is_typed_is_loaded_on_enter_and_the_page_gets_the_keyboard() {
    let mut window = window(Some("https://example.com/"));
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    window.handle(Event::Text("bek.uz".into()));
    let uri = "https://bek.uz".to_owned();
    assert_eq!(
        key(&mut window, Key::Enter),
        [
            Effect::Load { tab: TabId(1), uri: uri.clone() },
            Effect::ClosePopup,
            Effect::FocusPage(TabId(1))
        ]
    );
    assert_eq!(window.tabs().current().address, uri);
    assert!(window.editing().is_none());
}

#[test]
fn escape_gives_up_what_was_typed() {
    let mut window = window(Some("https://example.com/"));
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    window.handle(Event::Text("typed".into()));
    assert_eq!(key(&mut window, Key::Escape), [Effect::ClosePopup, Effect::FocusPage(TabId(1))]);
    assert!(window.outline().join("\n").contains("https://example.com/"));
}

#[test]
fn ctrl_t_opens_a_tab_and_ctrl_w_closes_it_then_the_window() {
    let mut window = window(Some("https://example.com/"));
    let opened = shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let tab = TabId(2);
    assert_eq!(opened.effects, [Effect::OpenApp(tab), Effect::Show(tab), Effect::FocusBar]);
    let closed = shortcut(&mut window, Key::Character('w'), Modifiers::CONTROL).effects;
    assert_eq!(closed, [Effect::Close(tab), Effect::Show(TabId(1)), Effect::FocusPage(TabId(1))]);
    let last = shortcut(&mut window, Key::Character('w'), Modifiers::CONTROL).effects;
    assert_eq!(last, [Effect::Window(WindowButton::Close)]);
}

#[test]
fn a_shortcut_that_is_not_one_goes_on_to_the_page() {
    let mut window = window(Some("https://example.com/"));
    assert!(!shortcut(&mut window, Key::Character('c'), Modifiers::CONTROL).handled);
    let left = window.handle(Event::Key { key: Key::Left, modifiers: Modifiers::NONE });
    assert!(!left.handled, "the field is not being edited");
}

#[test]
fn tabs_are_stepped_through_and_picked_by_number() {
    let mut window = window(Some("a.com"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let next = shortcut(&mut window, Key::Tab, Modifiers::CONTROL).effects;
    assert_eq!(next, [Effect::Show(TabId(1)), Effect::FocusPage(TabId(1))]);
    assert_eq!(shortcut(&mut window, Key::Character('5'), Modifiers::CONTROL).effects, []);
    let last = shortcut(&mut window, Key::Character('9'), Modifiers::CONTROL).effects;
    assert_eq!(last[0], Effect::Show(TabId(2)));
}

#[test]
fn back_goes_only_once_the_page_says_it_can() {
    let mut window = window(Some("a.com"));
    assert_eq!(shortcut(&mut window, Key::Left, Modifiers::ALT).effects, []);
    let news = News::History { back: true, forward: false };
    window.handle(Event::Page { tab: TabId(1), news });
    let back = shortcut(&mut window, Key::Left, Modifiers::ALT).effects;
    assert_eq!(back, [Effect::Go { tab: TabId(1), way: Way::Back }]);
}

#[test]
fn a_phones_back_gives_up_the_field_then_goes_back_and_is_not_taken_at_the_start() {
    let mut window = window(Some("a.com"));
    assert!(!window.handle(Event::Back).handled, "nowhere to go back to");
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    window.handle(Event::Text("typed".into()));
    let given_up = window.handle(Event::Back);
    assert_eq!(given_up.effects, [Effect::ClosePopup, Effect::FocusPage(TabId(1))]);
    assert!(window.editing().is_none());
    let news = News::History { back: true, forward: false };
    window.handle(Event::Page { tab: TabId(1), news });
    let back = window.handle(Event::Back);
    assert!(back.handled);
    assert_eq!(back.effects, [Effect::Go { tab: TabId(1), way: Way::Back }]);
}

#[test]
fn a_phone_puts_the_app_in_front_on_its_home_screen_and_keeps_its_tab() {
    let counter = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/counter.wasm");
    let mut window = window(Some(&format!("file://{counter}")));
    window.set_phone();
    let started = std::time::Instant::now();
    while window.launcher().is_none() {
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "the app did not come");
        window.handle(Event::Tick);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let effects = window.command(Command::Desktop);
    let [Effect::AddToHome(launcher)] = &effects[..] else { panic!("{effects:?}") };
    assert_eq!((launcher.title.as_str(), launcher.letter()), ("Counter", "C".to_owned()));
    assert!(launcher.tint().starts_with('#'));
    assert_eq!(window.tabs().all().len(), 1, "its tab stays");
}

#[test]
fn a_phones_back_with_nowhere_to_go_goes_to_the_start_page_and_leaves_from_it() {
    let mut window = window(Some("a.com"));
    window.set_phone();
    let home = window.handle(Event::Back);
    assert!(home.handled);
    assert_eq!(window.tabs().current().address, address::START);
    assert!(!window.handle(Event::Back).handled, "the start page leaves");
    shortcut(&mut window, Key::Right, Modifiers::ALT);
    assert_eq!(window.tabs().current().address, "https://a.com", "Forward comes back");
}

#[test]
fn a_click_on_a_tab_shows_it_and_its_cross_closes_it() {
    let mut window = window(Some("a.com"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let (first, _) = tab_at(&window, 0);
    assert_eq!(click(&mut window, first), [Effect::Show(TabId(1)), Effect::FocusPage(TabId(1))]);
    let (_, cross) = tab_at(&window, 1);
    assert_eq!(click(&mut window, cross), [Effect::Close(TabId(2))]);
    assert_eq!(window.tabs().all().len(), 1);
}

#[test]
fn a_middle_click_on_a_tab_closes_it() {
    let mut window = window(Some("a.com"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let (second, _) = tab_at(&window, 1);
    press(&mut window, Button::Middle, second);
    let release = Pointer::Release { button: Button::Middle };
    let closed =
        window.handle(Event::Pointer { action: release, at: second, modifiers: Modifiers::NONE });
    assert_eq!(closed.effects[0], Effect::Close(TabId(2)));
}

#[test]
fn a_tab_dragged_past_another_takes_its_place() {
    let mut window = window(Some("a.com"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let ((x, y), _) = tab_at(&window, 0);
    let right = window.chrome.tab_spans()[1].2;
    press(&mut window, Button::Primary, (x, y));
    let to = (right - 10.0, y);
    window.handle(Event::Pointer { action: Pointer::Move, at: to, modifiers: Modifiers::NONE });
    let order: Vec<u64> = window.tabs().all().iter().map(|tab| tab.id.0).collect();
    assert_eq!(order, [2, 1]);
}

#[test]
fn a_press_on_the_empty_strip_is_left_to_drag_the_window() {
    let mut window = window(Some("a.com"));
    assert!(!press(&mut window, Button::Primary, (800.0, 20.0)).handled);
    assert!(press(&mut window, Button::Primary, (25.0, 62.0)).handled, "Back");
}

#[test]
fn a_click_in_the_field_selects_all_then_places_the_caret() {
    let mut window = window(Some("https://example.com/"));
    click(&mut window, (600.0, 62.0));
    assert_eq!(window.editing().map(Field::selected), Some("https://example.com/"));
    click(&mut window, (600.0, 62.0));
    let field = window.editing().unwrap();
    assert_eq!(
        (field.selected(), field.caret()),
        ("", field.text().len()),
        "past the end of the text"
    );
}

#[test]
fn copy_and_paste_go_through_the_clipboard() {
    let mut window = window(Some("https://example.com/"));
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    let copy =
        window.handle(Event::Key { key: Key::Character('c'), modifiers: Modifiers::CONTROL });
    assert_eq!(copy.effects, [Effect::Copy("https://example.com/".into())]);
    let paste =
        window.handle(Event::Key { key: Key::Character('v'), modifiers: Modifiers::CONTROL });
    assert_eq!(paste.effects, [Effect::Paste]);
    window.handle(Event::Pasted("bek.uz".into()));
    assert_eq!(window.editing().map(Field::text), Some("bek.uz"));
}

#[test]
fn what_a_page_says_shows_on_its_tab() {
    let mut window = window(Some("a.com"));
    window.handle(Event::Page { tab: TabId(1), news: News::Title("A page".into()) });
    assert!(window.outline().join("\n").contains("A page"));
}

#[test]
fn the_field_shows_a_text_cursor_and_says_when_it_changes() {
    let mut window = window(Some("a.com"));
    let over = window.handle(Event::Pointer {
        action: Pointer::Move,
        at: (600.0, 62.0),
        modifiers: Modifiers::NONE,
    });
    assert_eq!(over.effects, [Effect::Cursor(Cursor::Text)]);
    let again = window.handle(Event::Pointer {
        action: Pointer::Move,
        at: (601.0, 62.0),
        modifiers: Modifiers::NONE,
    });
    assert_eq!(again.effects, []);
}

#[test]
fn what_the_input_method_composes_takes_the_selections_place_until_typed() {
    let mut window = window(Some("https://example.com/"));
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    window.handle(Event::Preedit("o".into()));
    assert_eq!(window.editing().map(Field::text), Some(""), "the selection gone");
    assert!(window.outline().join("\n").contains('o'));
    window.handle(Event::Text("oʻ".into()));
    assert_eq!(window.editing().map(Field::text), Some("oʻ"));
    drawn(&mut window);
    assert!(window.caret_area().is_some());
}

#[test]
fn ctrl_f_finds_as_letters_are_typed_and_enter_and_escape_go_on_and_give_up() {
    let mut window = window(Some("a.com"));
    let tab = TabId(1);
    assert_eq!(
        shortcut(&mut window, Key::Character('f'), Modifiers::CONTROL).effects,
        [Effect::FocusBar]
    );
    let typed = window.handle(Event::Text("sa".into())).effects;
    assert_eq!(typed, [Effect::Find { tab, text: "sa".into() }]);
    window.handle(Event::Page { tab, news: News::Found(4) });
    assert!(window.outline().join("\n").contains("4 matches"));
    assert_eq!(key(&mut window, Key::Enter), [Effect::FindNext(tab)]);
    let back = window.handle(Event::Key { key: Key::Enter, modifiers: Modifiers::SHIFT });
    assert_eq!(back.effects, [Effect::FindPrevious(tab)]);
    assert_eq!(key(&mut window, Key::Escape), [Effect::FindDone(tab), Effect::FocusPage(tab)]);
    assert!(window.finding().is_none());
}

#[test]
fn zoom_steps_per_tab_and_shows_in_the_field() {
    let mut window = window(Some("a.com"));
    let tab = TabId(1);
    let bigger = shortcut(&mut window, Key::Character('='), Modifiers::CONTROL).effects;
    assert_eq!(bigger, [Effect::Zoom { tab, percent: 110 }]);
    assert!(window.outline().join("\n").contains("110%"));
    let reset = shortcut(&mut window, Key::Character('0'), Modifiers::CONTROL).effects;
    assert_eq!(reset, [Effect::Zoom { tab, percent: 100 }]);
}

#[test]
fn the_menu_opens_below_its_button_and_its_items_act() {
    let mut window = window(Some("a.com"));
    let opened = click(&mut window, (1175.0, 62.0));
    assert!(matches!(opened[..], [Effect::OpenPopup { size: (300.0, _), .. }]), "{opened:?}");
    let release = Pointer::Release { button: Button::Primary };
    let find = window.handle(Event::PopupPointer { action: release, at: (100.0, 181.0) });
    assert_eq!(find.effects[..2], [Effect::ClosePopup, Effect::FocusBar], "{find:?}");
    assert!(window.finding().is_some());
}

#[test]
fn a_sites_question_waits_in_a_row_until_answered() {
    let mut window = window(Some("https://meet.bek.uz/room"));
    let permission = crate::prompts::Permission::Camera;
    window.handle(Event::Page { tab: TabId(1), news: News::Asks { id: 5, permission } });
    assert!(window.outline().join("\n").contains("meet.bek.uz wants to use your camera"));
    assert!((window.bar_height() - (HEIGHT + crate::chrome::ROW)).abs() < f32::EPSILON);
    drawn(&mut window);
    assert_eq!(
        click(&mut window, (1150.0, HEIGHT + 20.0)),
        [Effect::Answer { id: 5, allow: true }]
    );
    assert!((window.bar_height() - HEIGHT).abs() < f32::EPSILON);
}

#[test]
fn a_closed_tabs_questions_are_refused() {
    let mut window = window(Some("a.com"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    let permission = crate::prompts::Permission::Location;
    window.handle(Event::Page { tab: TabId(2), news: News::Asks { id: 9, permission } });
    let closed = shortcut(&mut window, Key::Character('w'), Modifiers::CONTROL).effects;
    assert_eq!(closed[0], Effect::Answer { id: 9, allow: false });
}

#[test]
fn pages_open_tabs_after_themselves_in_front_or_behind_and_close_their_own() {
    let mut window = window(Some("a.com"));
    let created = window.handle(Event::Page { tab: TabId(1), news: News::Created }).effects;
    assert_eq!(
        created,
        [Effect::Adopt(TabId(2)), Effect::Show(TabId(2)), Effect::FocusPage(TabId(2))]
    );
    let link = News::OpenBehind("https://b.com/".into());
    let behind = window.handle(Event::Page { tab: TabId(2), news: link }).effects;
    assert_eq!(behind, [Effect::Open { tab: TabId(3), uri: "https://b.com/".into() }]);
    assert_eq!(window.tabs().current().id, TabId(2), "a link behind leaves its page in front");
    let closed = window.handle(Event::Page { tab: TabId(2), news: News::CloseRequested }).effects;
    assert_eq!(closed[0], Effect::Close(TabId(2)));
}

#[test]
fn a_download_that_starts_shows_the_list_and_a_finished_one_opens() {
    let mut window = window(Some("a.com"));
    let news = crate::downloads::News::Started("/d/a.zip".into());
    let started = window.handle(Event::Download { id: 1, news }).effects;
    assert!(matches!(started[..], [Effect::OpenPopup { .. }]), "{started:?}");
    assert!(window.popup_outline().join("\n").contains("a.zip"));
    window.handle(Event::Download { id: 1, news: crate::downloads::News::Done });
    assert!(window.popup_outline().join("\n").contains("Done"));
    let (width, height) = window.popup_size().unwrap();
    window.draw_popup(&mut Canvas::new(width as u32, height as u32), false, 1.0);
    let release = Pointer::Release { button: Button::Primary };
    let opened = window.handle(Event::PopupPointer { action: release, at: (80.0, 60.0) });
    assert_eq!(opened.effects, [Effect::ClosePopup, Effect::OpenFile("/d/a.zip".into())]);
}

#[test]
fn the_start_page_gives_way_to_a_site_typed_and_comes_back_for_a_new_tab() {
    let mut window = window(None);
    window.handle(Event::Text("bek.uz".into()));
    let uri = "https://bek.uz".to_owned();
    let effects = key(&mut window, Key::Enter);
    assert_eq!(effects[..2], [Effect::Close(TabId(1)), Effect::Open { tab: TabId(1), uri }]);
    let start = window.start_page.outline().join("\n");
    assert!(start.contains("Your apps") && start.contains("Store"), "{start}");
}

#[test]
fn an_app_not_installed_says_so_in_its_tab() {
    let window = window(Some("bek://nowhere"));
    assert!(window.shows_app(TabId(1)));
    assert_eq!(window.tabs().current().address, "bek://nowhere");
}

#[test]
fn a_sites_own_app_is_offered_and_opened_in_its_tab() {
    let mut window = window(Some("https://bek.uz/"));
    let link = Some("https://bek.uz/todo.wasm".to_owned());
    window.handle(Event::Page { tab: TabId(1), news: News::AppLink(link) });
    assert!(window.outline().join("\n").contains("Open as app"));
    drawn(&mut window);
    let opened = click(&mut window, (1080.0, 62.0));
    assert_eq!(opened[..2], [Effect::Close(TabId(1)), Effect::OpenApp(TabId(1))], "{opened:?}");
    assert_eq!(window.tabs().current().address, "https://bek.uz/todo.wasm");
    let page = News::AppLink(Some("https://bek.uz/page.html".into()));
    window.handle(Event::Page { tab: TabId(1), news: page });
    assert_eq!(window.tabs().current().app_link, None, "only an app is offered");
}

#[test]
fn what_is_typed_is_suggested_from_what_was_visited_and_chosen_with_the_arrows() {
    let mut window = window(Some("https://example.com/"));
    window.profile_mut().history.visited("https://bek.uz/apps", 1);
    shortcut(&mut window, Key::Character('l'), Modifiers::CONTROL);
    let typed = window.handle(Event::Text("bek".into())).effects;
    assert!(matches!(typed[..], [Effect::OpenPopup { grabs: false, .. }]), "{typed:?}");
    assert!(window.popup_outline().join("\n").contains("https://bek.uz/apps"));
    key(&mut window, Key::Down);
    key(&mut window, Key::Down);
    let went = key(&mut window, Key::Enter);
    assert_eq!(went[0], Effect::Load { tab: TabId(1), uri: "https://bek.uz/apps".into() });
}

#[test]
fn a_page_that_could_not_be_opened_is_not_remembered_until_it_is_loaded_again() {
    let mut window = window(Some("https://example.com/"));
    let tab = TabId(1);
    for news in [News::Loading(true), News::Failed, News::Loading(false), News::Loading(true)] {
        window.handle(Event::Page { tab, news });
    }
    for news in [News::Title("This page could not be opened".into()), News::Loading(false)] {
        window.handle(Event::Page { tab, news });
    }
    assert_eq!(window.profile().history.recent(1), Vec::<&crate::history::Visit>::new());
    let reloaded = shortcut(&mut window, Key::F5, Modifiers::NONE).effects;
    assert_eq!(reloaded, [Effect::Go { tab, way: Way::Reload }]);
    for news in [News::Loading(true), News::Title("Example".into()), News::Loading(false)] {
        window.handle(Event::Page { tab, news });
    }
    assert_eq!(window.profile().history.recent(1)[0].title, "Example");
}

#[test]
fn a_page_that_has_loaded_is_remembered_with_its_title() {
    let mut window = window(Some("https://example.com/"));
    for news in [News::Loading(true), News::Title("Example".into()), News::Loading(false)] {
        window.handle(Event::Page { tab: TabId(1), news });
    }
    let profile = window.profile();
    let recent = profile.history.recent(1);
    assert_eq!(
        (recent[0].uri.as_str(), recent[0].title.as_str()),
        ("https://example.com/", "Example")
    );
}

#[test]
fn addresses_another_program_opens_come_after_the_tabs_the_first_in_front() {
    let mut window = window(Some("https://example.com/"));
    let opened = window.handle(Event::Open(vec!["bek.uz".into(), "rust lang".into()])).effects;
    let addresses: Vec<&str> = window.tabs().all().iter().map(|tab| tab.address.as_str()).collect();
    let search = format!("{}rust+lang", Search::default().prefix());
    assert_eq!(addresses, ["https://example.com/", "https://bek.uz", search.as_str()]);
    assert_eq!(window.tabs().current().id, TabId(2));
    assert_eq!(opened[opened.len() - 2..], [Effect::Show(TabId(2)), Effect::FocusPage(TabId(2))]);
}

#[test]
fn a_newer_release_is_offered_in_the_menu_and_its_page_opens_in_a_tab() {
    let mut window = window(Some("https://example.com/"));
    let release = Release { version: "9.0.0".into(), page: "https://bek.uz/release".into() };
    window.profile_mut().updates = Updates::known(UpdateState::Available(release));
    click(&mut window, (1175.0, 62.0));
    assert!(window.popup_outline().join("\n").contains("Update to 9.0.0"));
    let opened = window.command(Command::Update);
    assert_eq!(window.tabs().current().address, "https://bek.uz/release", "{opened:?}");
    window.profile_mut().updates = Updates::known(UpdateState::UpToDate);
    assert_eq!(window.command(Command::Update), [], "none out, nothing opens");
}

/// Two windows of one profile, as the browser's are.
fn two_windows() -> (Window, Window) {
    windows_of(Profile::in_memory())
}

fn windows_of(profile: Profile) -> (Window, Window) {
    let profile: Shared = Rc::new(RefCell::new(profile));
    let mut one = Window::of(&[], no_files, Rc::clone(&profile)).unwrap();
    let mut other = Window::of(&["https://example.com/".into()], no_files, profile).unwrap();
    one.start();
    other.start();
    (one, other)
}

#[test]
fn the_settings_open_in_one_tab_and_every_window_searches_and_speaks_as_they_say() {
    let (mut one, mut other) = two_windows();
    let opened = one.command(Command::Settings);
    let tab = one.tabs().current().id;
    assert_eq!(opened[..3], [Effect::OpenApp(tab), Effect::Show(tab), Effect::FocusPage(tab)]);
    assert_eq!(one.tabs().current().address, address::SETTINGS);
    let opened = one.command(Command::Settings);
    assert_eq!(one.tabs().all().len(), 2, "the tab that shows them comes to the front: {opened:?}");
    one.change(Change::Search(Search::Yandex));
    one.change(Change::Language(Some("uz".into())));
    other.handle(Event::Tick);
    one.handle(Event::Tick);
    assert_eq!((one.language(), other.language()), (Language::Uzbek, Language::Uzbek));
    assert_eq!(one.tabs().current().title, "Sozlamalar");
    assert!(one.outline().join("\n").contains("Yangi varaq"), "{:?}", one.outline());
    shortcut(&mut other, Key::Character('l'), Modifiers::CONTROL);
    other.handle(Event::Text("rust".into()));
    let went = key(&mut other, Key::Enter);
    assert!(
        went.contains(&Effect::Load {
            tab: TabId(1),
            uri: format!("{}rust", Search::Yandex.prefix())
        }),
        "{went:?}"
    );
}

#[test]
fn a_bookmark_kept_in_one_window_is_starred_in_the_other_which_is_woken() {
    let (mut one, mut other) = two_windows();
    let shared = shortcut(&mut other, Key::Character('d'), Modifiers::CONTROL).effects;
    assert!(shared.contains(&Effect::Shared), "{shared:?}");
    assert!(one.profile().bookmarks.has("https://example.com/"));
    one.load_in(TabId(1), "https://example.com/");
    let quiet = one.handle(Event::Tick).effects;
    assert!(!quiet.contains(&Effect::Shared), "nothing changed: {quiet:?}");
}

#[test]
fn a_private_window_keeps_what_it_visits_to_itself_and_opens_with_ctrl_shift_n() {
    let mut window = window(Some("https://example.com/"));
    window.own_history = Some(History::in_memory());
    for news in [News::Loading(true), News::Loading(false)] {
        window.handle(Event::Page { tab: TabId(1), news });
    }
    assert_eq!(window.profile().history.recent(1), Vec::<&crate::history::Visit>::new());
    assert_eq!(window.own_history.as_ref().unwrap().recent(1).len(), 1);
    let opened = shortcut(&mut window, Key::Character('n'), Modifiers::CONTROL_SHIFT).effects;
    assert_eq!(opened, [Effect::NewWindow { private: true }]);
}

#[test]
fn a_window_closed_while_another_stays_forgets_its_tabs_and_the_last_keeps_them() {
    let file = std::env::temp_dir().join(format!("bek-sessions-{}.json", std::process::id()));
    let (mut one, mut other) = windows_of(Profile::keeping_sessions_in(file.clone()));
    let key = one.profile_mut().window_opened();
    one.session = Some(key);
    let key = other.profile_mut().window_opened();
    other.session = Some(key);
    one.handle(Event::Tick);
    other.handle(Event::Tick);
    assert_eq!(Session::read_all(&file).len(), 2);
    drop(other);
    assert_eq!(one.profile().sessions().len(), 1);
    drop(one);
    let kept = Session::read_all(&file);
    assert_eq!(
        kept.iter().map(|session| &session.tabs[..]).collect::<Vec<_>>(),
        [[address::START]]
    );
    let _ = std::fs::remove_file(file);
}

#[test]
fn an_app_a_page_leads_to_opens_after_it_or_in_its_place_when_it_showed_nothing() {
    let mut window = window(Some("https://bek.uz/"));
    // Nothing answers there: the app's tab says so, the test reaches no site.
    let (app, other) = ("http://127.0.0.1:9/todo.wasm", "http://127.0.0.1:9/app");
    let led = News::App { uri: app.into(), here: false };
    let opened = window.handle(Event::Page { tab: TabId(1), news: led }).effects;
    assert_eq!(
        opened,
        [Effect::OpenApp(TabId(2)), Effect::Show(TabId(2)), Effect::FocusPage(TabId(2))]
    );
    assert!(window.shows_app(TabId(2)) && !window.shows_app(TabId(1)), "the page is kept");
    assert_eq!(window.tabs().current().address, app);
    window.handle(Event::Page { tab: TabId(1), news: News::Loading(true) });
    let here = News::App { uri: other.into(), here: true };
    let replaced = window.handle(Event::Page { tab: TabId(1), news: here }).effects;
    assert_eq!(
        replaced,
        [
            Effect::Close(TabId(1)),
            Effect::OpenApp(TabId(1)),
            Effect::Show(TabId(1)),
            Effect::FocusPage(TabId(1))
        ]
    );
    let tab = window.tabs().all().iter().find(|tab| tab.id == TabId(1)).unwrap().clone();
    assert!(window.shows_app(TabId(1)) && !tab.loading && tab.address == other, "{tab:?}");
}

/// A server on this machine that answers every request with a web page.
fn serving_a_page() -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            let body = "<!doctype html><title>About app.wasm</title>";
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ =
                stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes()));
        }
    });
    format!("http://127.0.0.1:{port}")
}

#[test]
fn an_apps_address_that_answers_with_a_web_page_shows_the_page() {
    let uri = format!("{}/blob/app.wasm", serving_a_page());
    let mut window = window(Some(&uri));
    assert!(window.shows_app(TabId(1)));
    let started = std::time::Instant::now();
    let effects = loop {
        let effects = window.handle(Event::Tick).effects;
        if !effects.is_empty() {
            break effects;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "no answer came");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(
        effects,
        [
            Effect::Close(TabId(1)),
            Effect::Open { tab: TabId(1), uri: uri.clone() },
            Effect::Show(TabId(1)),
            Effect::FocusPage(TabId(1))
        ]
    );
    assert!(!window.shows_app(TabId(1)));
    assert_eq!(window.tabs().current().address, uri);
}

/// What the menu's desktop item says, when it is shown.
fn desktop_item(window: &Window) -> Option<String> {
    let outline = window.popup_outline();
    let item = outline.iter().find(|line| line.contains("div#desktop"))?;
    if item.contains("hidden") {
        return None;
    }
    let label = outline.iter().position(|line| line.contains("span#desktop-label"))?;
    // `#132 "Add to desktop"`: the text node after the label.
    let text = outline.get(label + 1)?.split_once('"')?.1;
    Some(text.trim_end_matches('"').to_owned())
}

#[test]
fn an_app_goes_on_the_desktop_from_the_menu_into_a_window_of_its_own_and_comes_off() {
    let folder = std::env::temp_dir().join(format!("bek-window-desktop-{}", std::process::id()));
    let desktop = crate::desktop::Desktop::in_folder(&folder, "/usr/bin/bek-browser");
    let counter = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/counter.wasm");
    let uri = format!("file://{counter}");
    let mut window = window(Some("https://example.com/"));
    window.profile_mut().desktop = desktop.clone();
    click(&mut window, (1175.0, 62.0));
    assert_eq!(desktop_item(&window), None, "a site is no app");
    window.handle(Event::PopupClosed);
    let open_counter = |window: &mut Window| {
        window.handle(Event::Open(vec![uri.clone()]));
        let started = std::time::Instant::now();
        while window.tabs().current().title != "Counter" {
            assert!(started.elapsed() < std::time::Duration::from_secs(120), "no counter");
            window.handle(Event::Tick);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        drawn(window);
        window.tabs().current().id
    };
    let tab = open_counter(&mut window);
    click(&mut window, (1175.0, 62.0));
    assert_eq!(desktop_item(&window).as_deref(), Some("Add to desktop"));
    let put = window.command(Command::Desktop);
    assert_eq!(put[0], Effect::LaunchApp(uri.clone()), "{put:?}");
    assert!(put.contains(&Effect::Close(tab)) && !window.shows_app(tab), "its tab gives way");
    assert!(desktop.has(&uri));
    open_counter(&mut window);
    click(&mut window, (1175.0, 62.0));
    assert_eq!(desktop_item(&window).as_deref(), Some("Remove from desktop"));
    assert_eq!(window.command(Command::Desktop), []);
    assert!(!desktop.has(&uri));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn back_leaves_an_app_for_the_page_it_was_opened_from_and_forward_comes_again() {
    let mut window = window(None);
    let tab = TabId(1);
    window.go_to(tab, "bek://nowhere");
    assert!(window.shows_app(tab));
    if let Some(shown) = window.tabs.get_mut(tab) {
        shown.title = "Nowhere".into();
    }
    let back = window.command(Command::Back);
    assert!(back.contains(&Effect::Show(tab)), "{back:?}");
    assert_eq!(window.tabs().current().address, address::START);
    assert_eq!(window.tabs().current().title, "", "the app's title gone with it");
    assert!(window.starts.contains(&tab) && !window.shows_app(tab));
    window.command(Command::Forward);
    assert_eq!(window.tabs().current().address, "bek://nowhere");
    assert!(window.shows_app(tab));
    // A site typed over the app: its page has nothing behind it, so Back
    // comes to the app, then to the start page.
    let typed = window.go_to(tab, "https://bek.uz/");
    assert_eq!(
        typed[..2],
        [Effect::Close(tab), Effect::Open { tab, uri: "https://bek.uz/".into() }]
    );
    window.command(Command::Back);
    assert_eq!(window.tabs().current().address, "bek://nowhere");
    window.command(Command::Back);
    assert_eq!(window.tabs().current().address, address::START);
    assert_eq!(window.command(Command::Back), [], "nowhere further");
}

#[test]
fn a_sites_own_history_goes_first_and_a_site_typed_over_a_site_keeps_it() {
    let mut window = window(None);
    let tab = TabId(1);
    window.go_to(tab, "https://a.com/");
    assert_eq!(
        window.go_to(tab, "https://b.com/"),
        [Effect::Load { tab, uri: "https://b.com/".into() }]
    );
    assert_eq!(window.tabs().current().earlier, [address::START], "a.com is the page's to keep");
    let history = News::History { back: true, forward: false };
    window.handle(Event::Page { tab, news: history });
    assert_eq!(window.command(Command::Back), [Effect::Go { tab, way: Way::Back }]);
    let history = News::History { back: false, forward: true };
    window.handle(Event::Page { tab, news: history });
    window.command(Command::Back);
    assert_eq!(window.tabs().current().address, address::START);
}

#[test]
fn a_tab_whose_app_plays_the_song_is_silenced_when_it_closes_and_an_end_forgets_it() {
    use crate::apps::{AudioAsk, AudioView, VideoAsk};
    let mut window = window(Some("bek://nowhere"));
    shortcut(&mut window, Key::Character('t'), Modifiers::CONTROL);
    window.media.sounding = Some(TabId(1));
    let ended = window.handle(Event::Audio(AudioView::default()));
    assert_eq!(ended.effects, []);
    assert_eq!(window.media.sounding, None, "the song ended: no app plays it");
    window.media.sounding = Some(TabId(1));
    window.handle(Event::Audio(AudioView {
        playing: Some("Music/a.mp3".into()),
        ..AudioView::default()
    }));
    assert_eq!(window.media.sounding, Some(TabId(1)));
    window.handle(Event::VideoEnded(TabId(1)));
    let shown = window.command(Command::TabAt(0));
    assert!(shown.contains(&Effect::Show(TabId(1))), "{shown:?}");
    let closed =
        window.handle(Event::Shortcut { key: Key::Character('w'), modifiers: Modifiers::CONTROL });
    assert!(
        closed.effects.contains(&Effect::Audio { tab: TabId(1), ask: AudioAsk::Stop }),
        "{closed:?}"
    );
    assert!(
        !closed
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Video { ask: VideoAsk::Stop, .. }))
    );
}
