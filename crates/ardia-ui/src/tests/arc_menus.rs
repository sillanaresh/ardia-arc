use std::collections::BTreeSet;

use ardia_state::model::TabPin;
use gpui::TestAppContext;

use super::support::Browser;
use super::theme_layout::wear;
use crate::popovers::arc_menu::{FOLDER, MORE, Order, SPACE, TAB, arrange};
use crate::popovers::context_menu::{MenuEntry, sections, titles};
use crate::popovers::menu_items;

fn keys(entries: &[MenuEntry]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in entries {
        match entry {
            MenuEntry::Item(item) => {
                assert!(item.icon.is_none() && item.symbol.is_none(), "{}", item.key);
                out.insert(item.key.to_string());
            }
            MenuEntry::Submenu(sub) => {
                assert!(!sub.children.is_empty(), "{} is empty", sub.key);
                assert!(sub.icon.is_none() && sub.symbol.is_none(), "{}", sub.key);
                out.extend(keys(&sub.children));
            }
            MenuEntry::Header(_) | MenuEntry::Separator => {}
        }
    }
    out
}

fn item_keys(entries: &[MenuEntry]) -> BTreeSet<String> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            MenuEntry::Item(item) => BTreeSet::from([item.key.to_string()]),
            MenuEntry::Submenu(sub) => item_keys(&sub.children),
            MenuEntry::Header(_) | MenuEntry::Separator => BTreeSet::new(),
        })
        .collect()
}

fn check(entries: Vec<MenuEntry>, order: Order) -> Vec<String> {
    let before = item_keys(&entries);
    let after = arrange(entries, order);
    assert_eq!(before, keys(&after), "an item was lost or added");
    let shown = titles(&after);
    assert!(
        !shown.windows(2).any(|pair| pair == ["-", "-"]),
        "two lines in a row: {shown:?}"
    );
    assert_ne!(shown.last().map(String::as_str), Some("-"));
    shown
}

#[gpui::test]
fn a_tabs_menu_follows_arc_and_keeps_everything(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.new_tab(cx, "https://second.example");
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("a window");
    let shown = check(menu_items::tab_menu(&state, window, &tab), TAB);
    assert_eq!(
        shown,
        [
            "Copy Link",
            "-",
            "Change Icon…",
            "Rename…",
            "Mute",
            "-",
            "Open in Split View",
            "Duplicate",
            "Move to",
            "Pin Tab",
            "-",
            "More",
            "-",
            "Archive Tab",
            "Archive Tabs Below",
        ]
    );
    browser.set_pin(cx, &tab, Some(TabPin::Row));
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("a window");
    let shown = check(menu_items::tab_menu(&state, window, &tab), TAB);
    assert!(shown.contains(&"Edit Pinned URL…".to_owned()));
    assert_eq!(shown.last().map(String::as_str), Some("Remove Pin"));
}

#[gpui::test]
fn the_space_and_the_empty_sidebar_share_one_menu(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("a window");
    let entries = sections(vec![
        crate::profiles::menu::profile_item_menu(&state, &window.profile_id, None),
        menu_items::sidebar_menu(&state, window),
    ]);
    let shown = check(entries, SPACE);
    assert_eq!(shown[1], "Rename Space…");
    assert_eq!(shown.last().map(String::as_str), Some("More"));
}

#[test]
fn every_order_has_one_place_for_the_rest() {
    use crate::popovers::arc_menu::{PAIR, SPLIT_BUTTON, TABS};
    for order in [TAB, FOLDER, SPACE, TABS, PAIR, SPLIT_BUTTON] {
        let all: Vec<&str> = order.iter().flat_map(|keys| keys.iter().copied()).collect();
        assert_eq!(all.iter().filter(|key| **key == MORE).count(), 1);
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
    }
}

#[gpui::test]
fn a_split_pair_has_its_own_menu_with_unique_keys(cx: &mut TestAppContext) {
    use crate::popovers::arc_menu::{Pair, SPLIT_BUTTON, ordered, pair_menu};
    let _look = wear(serde_json::json!({"layout": {"show": ["arcMenus"]}}));
    let browser = Browser::open(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://second.example");
    browser.new_tab(cx, "https://third.example");
    browser.split_tabs(
        cx,
        vec![first.clone(), second.clone()],
        ardia_state::model::Orientation::Horizontal,
    );
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("a window");
    let split = state.split_of(first.as_str()).expect("a split");
    let from_button = crate::content::toolbar_menus::split_menu(&state, &window.id, &first);
    let mut both = window.as_ref().clone();
    both.chrome.selection = split.tab_ids();
    let extras = Default::default();
    let pair = Pair {
        split: from_button.clone(),
        both: menu_items::tab_or_selection_full(&state, &both, &first, &[], &extras),
        tabs: [&first, &second]
            .map(|tab| {
                (
                    tab.to_string().into(),
                    menu_items::tab_menu(&state, window, tab),
                )
            })
            .into(),
    };
    let menu = pair_menu(split, first.as_str(), pair);
    let shown = titles(&menu);
    assert_eq!(
        shown,
        [
            "Separate All Tabs",
            "Add Tab…",
            "Convert to Vertical Split View",
            "-",
            "Tab Options",
            first.as_str(),
            second.as_str(),
            "-",
            "Duplicate 2 Tabs",
            "Move to",
            "-",
            "More",
            "-",
            "Archive Item",
            "Archive Tabs Below",
        ]
    );
    let mut seen = BTreeSet::new();
    fn unique(entries: &[MenuEntry], seen: &mut BTreeSet<String>) {
        for entry in entries {
            let key = match entry {
                MenuEntry::Item(item) => item.key.to_string(),
                MenuEntry::Submenu(sub) => {
                    unique(&sub.children, seen);
                    sub.key.to_string()
                }
                _ => continue,
            };
            assert!(
                key.ends_with(MORE) || seen.insert(key.clone()),
                "{key} twice"
            );
        }
    }
    unique(&menu, &mut seen);
    assert!(seen.contains("split:addBottom") && seen.contains("split:flip"));
    let button = ordered(from_button.clone(), SPLIT_BUTTON);
    assert_eq!(item_keys(&from_button), item_keys(&button));
    assert_eq!(
        titles(&button)[..6],
        [
            "Move Left",
            "Move Right",
            "-",
            "Add Right Split",
            "Add Left Split",
            "-",
        ]
    );
}

#[gpui::test]
fn the_plus_offers_new_things_and_makes_a_tab(cx: &mut TestAppContext) {
    let _look = wear(serde_json::json!({"layout": {"show": ["arcMenus"]}}));
    let browser = Browser::open(cx);
    super::support::setting(&browser, cx, "addressBar", "sidebar");
    let press = |cx: &mut TestAppContext, what: &'static str| {
        let at = browser.bounds(cx, what).expect(what).center();
        super::motion_check::visual(&browser, cx).simulate_click(at, gpui::Modifiers::default());
    };
    press(cx, "arc-bar-new");
    for row in ["newProfile", "newGroup", "newTabInSplit", "newTab"] {
        let id: &'static str = Box::leak(format!("new-card-{row}").into_boxed_str());
        assert!(browser.bounds(cx, id).is_some(), "{row}");
    }
    let card = browser.bounds(cx, "new-card").expect("the card");
    let plus = browser.bounds(cx, "arc-bar-new").expect("the plus");
    assert!(
        card.bottom() <= plus.top(),
        "the card sits above its button"
    );
    press(cx, "new-card-newTab");
    assert!(browser.bounds(cx, "new-card").is_none());
}
