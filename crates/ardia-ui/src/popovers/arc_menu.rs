use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};

pub const PART: &str = "arcMenus";
pub const MORE: &str = "more";

pub type Order = &'static [&'static [&'static str]];

pub const TAB: Order = &[
    &["copy", "copyMd"],
    &["icon", "rename", "mute", "editPin"],
    &["split", "unsplit", "duplicate", "moveTo", "pinRow"],
    &[MORE],
    &[
        "pin",
        "unpinMember",
        "unloadTopApp",
        "close",
        "closeBelow",
        "closeSplit",
    ],
];

pub const TABS: Order = &[
    &["copy", "copyMd"],
    &["duplicate", "moveTo", "newGroup", "pinRows"],
    &[MORE],
    &["unpin", "close"],
];

pub const FOLDER: Order = &[
    &["newTab", "nest", "copy", "copyMd"],
    &["icon", "rename", "color"],
    &["duplicate", "moveTo"],
    &[MORE],
    &["ungroup", "close"],
];

pub const SPACE: Order = &[
    &["profile-icon", "profile-rename", "profile-color"],
    &["newGroup", "newLiveFolder"],
    &["profile-settings"],
    &[MORE],
];

pub fn enabled() -> bool {
    ardia_theme::theme_look::shows(PART)
}

pub fn arranged(entries: Vec<MenuEntry>, order: Order) -> Vec<MenuEntry> {
    if enabled() {
        arrange(entries, order)
    } else {
        entries
    }
}

fn key_of(entry: &MenuEntry) -> Option<&str> {
    match entry {
        MenuEntry::Item(item) => Some(&item.key),
        MenuEntry::Submenu(sub) => Some(&sub.key),
        MenuEntry::Header(_) | MenuEntry::Separator => None,
    }
}

fn take(entries: &mut Vec<MenuEntry>, key: &str) -> Option<MenuEntry> {
    if let Some(at) = entries.iter().position(|entry| key_of(entry) == Some(key)) {
        return Some(entries.remove(at));
    }
    entries.iter_mut().find_map(|entry| match entry {
        MenuEntry::Submenu(sub) => take(&mut sub.children, key),
        _ => None,
    })
}

fn tidied(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut groups = vec![Vec::new()];
    for entry in entries {
        match entry {
            MenuEntry::Separator => groups.push(Vec::new()),
            MenuEntry::Submenu(mut sub) => {
                sub.children = tidied(sub.children);
                if !sub.children.is_empty() {
                    groups
                        .last_mut()
                        .expect("a group")
                        .push(MenuEntry::Submenu(sub));
                }
            }
            other => groups.last_mut().expect("a group").push(other),
        }
    }
    sections(groups)
}

fn plain_item(mut item: MenuItem) -> MenuItem {
    item.icon = None;
    item.symbol = None;
    item.alternate = item.alternate.map(|other| Box::new(plain_item(*other)));
    item
}

fn plain(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Item(item) => MenuEntry::Item(plain_item(item)),
            MenuEntry::Submenu(mut sub) => {
                sub.icon = None;
                sub.symbol = None;
                sub.children = plain(sub.children);
                MenuEntry::Submenu(sub)
            }
            other => other,
        })
        .collect()
}

pub fn arrange(mut entries: Vec<MenuEntry>, order: Order) -> Vec<MenuEntry> {
    let mut groups: Vec<Vec<MenuEntry>> = order
        .iter()
        .map(|keys| {
            keys.iter()
                .filter(|key| **key != MORE)
                .filter_map(|key| take(&mut entries, key))
                .collect()
        })
        .collect();
    let rest = tidied(entries);
    let more = if rest.len() == 1 {
        rest
    } else if rest.is_empty() {
        Vec::new()
    } else {
        vec![MenuEntry::submenu(MORE, "More", None, rest)]
    };
    let at = order
        .iter()
        .position(|keys| keys.contains(&MORE))
        .unwrap_or(groups.len());
    if at < groups.len() {
        groups[at].extend(more);
    } else {
        groups.push(more);
    }
    plain(sections(groups))
}
