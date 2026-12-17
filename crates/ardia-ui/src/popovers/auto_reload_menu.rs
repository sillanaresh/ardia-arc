use ardia_state::BrowserState;
use ardia_state::auto_reload::{self, CHOICES};
use ardia_state::tabs::Tab;

use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::icons::Icon;

pub const TITLE: &str = "Auto Reload";
pub const OFF: &str = "Off";

pub fn auto_reload_entry(state: &BrowserState, tab: &Tab) -> Option<MenuEntry> {
    if !auto_reload::can_auto_reload(tab) || tab.is_incognito() {
        return None;
    }
    let current = auto_reload::minutes(state, &tab.id);
    let off = vec![
        MenuItem::new("autoReloadOff", OFF)
            .checked(current.is_none())
            .msg(Msg::Store(auto_reload::set_minutes(state, &tab.id, None)))
            .entry(),
    ];
    let every = CHOICES
        .iter()
        .map(|(minutes, title)| {
            MenuItem::new(format!("autoReload:{minutes}"), *title)
                .checked(current == Some(*minutes))
                .msg(Msg::Store(auto_reload::set_minutes(
                    state,
                    &tab.id,
                    Some(*minutes),
                )))
                .entry()
        })
        .collect();
    Some(MenuEntry::submenu(
        "autoReload",
        TITLE,
        Some(Icon::Reload),
        sections(vec![off, every]),
    ))
}
