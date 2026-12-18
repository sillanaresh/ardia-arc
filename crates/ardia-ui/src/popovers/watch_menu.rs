use ardia_state::BrowserState;
use ardia_state::page_watch::{self, CHOICES};
use ardia_state::tabs::Tab;

use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::icons::Icon;

pub const TITLE: &str = "Watch for Changes";
pub const OFF: &str = "Off";

pub fn watch_entry(state: &BrowserState, tab: &Tab) -> Option<MenuEntry> {
    if !page_watch::can_watch(tab) {
        return None;
    }
    let current = page_watch::minutes(state, &tab.id);
    let off = vec![
        MenuItem::new("watchOff", OFF)
            .checked(current.is_none())
            .msg(Msg::Store(page_watch::set_minutes(state, &tab.id, None)))
            .entry(),
    ];
    let every = CHOICES
        .iter()
        .map(|(minutes, title)| {
            MenuItem::new(format!("watch:{minutes}"), *title)
                .checked(current == Some(*minutes))
                .msg(Msg::Store(page_watch::set_minutes(
                    state,
                    &tab.id,
                    Some(*minutes),
                )))
                .entry()
        })
        .collect();
    Some(MenuEntry::submenu(
        "watch",
        TITLE,
        Some(Icon::Eye),
        sections(vec![off, every]),
    ))
}
