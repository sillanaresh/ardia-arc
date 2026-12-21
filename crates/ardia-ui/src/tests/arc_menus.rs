use std::collections::BTreeSet;

use ardia_state::model::TabPin;
use gpui::TestAppContext;

use super::support::Browser;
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
            "Mute Tab",
            "-",
            "Open in Split View",
            "Duplicate",
            "Move to",
            "Pin Tab",
            "-",
            "More",
            "-",
            "Close Tab",
            "Close Tabs Below",
        ]
    );
    browser.set_pin(cx, &tab, Some(TabPin::Row));
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("a window");
    let shown = check(menu_items::tab_menu(&state, window, &tab), TAB);
    assert!(shown.contains(&"Edit Pinned URL…".to_owned()));
    assert_eq!(shown.last().map(String::as_str), Some("Unpin"));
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
    assert_eq!(shown[1], "Rename…");
    assert_eq!(shown.last().map(String::as_str), Some("More"));
}

#[test]
fn every_order_has_one_place_for_the_rest() {
    for order in [TAB, FOLDER, SPACE, crate::popovers::arc_menu::TABS] {
        let all: Vec<&str> = order.iter().flat_map(|keys| keys.iter().copied()).collect();
        assert_eq!(all.iter().filter(|key| **key == MORE).count(), 1);
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
    }
}
