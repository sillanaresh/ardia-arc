use ardia_state::splits::SplitView;
use gpui::SharedString;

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

pub const SPLIT_BUTTON: Order = &[
    &["moveLeft", "moveRight", "moveUp", "moveDown"],
    &["addRight", "addLeft"],
    &["remove", "convert"],
    &[MORE],
    &["close", "closeSplit"],
];

pub const PAIR: Order = &[
    &["split:separate", "split:addRight", "split:convert"],
    &["duplicate", "moveTo"],
    &[MORE],
    &["split:closeSplit", "closeBelow"],
];

const TITLES: &[(&str, &str)] = &[
    ("Mute Tab", "Mute"),
    ("Unmute Tab", "Unmute"),
    ("Unpin", "Remove Pin"),
    ("Close Tab", "Archive Tab"),
    ("Close Tabs Below", "Archive Tabs Below"),
    ("Remove from Split View", "Separate Tab from Split"),
    ("Move Pane Left", "Move Left"),
    ("Move Pane Right", "Move Right"),
    ("Move Pane Up", "Move Up"),
    ("Move Pane Down", "Move Down"),
    ("New Group", "New Folder"),
    ("New Live Folder", "Live Folders"),
    ("New Nested Group", "New Nested Folder"),
    ("New Tab in Group", "New Tab in Folder"),
    ("Duplicate Group", "Duplicate"),
    ("Pin Group", "Pin"),
    ("Unpin Group", "Remove Pin"),
];

const SPACE_TITLES: &[(&str, &str)] = &[
    ("profile-icon", "Change Space Icon…"),
    ("profile-rename", "Rename Space…"),
    ("profile-color", "Edit Theme Color"),
    ("profile-settings", "Manage Space…"),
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

pub fn take(entries: &mut Vec<MenuEntry>, key: &str) -> Option<MenuEntry> {
    if let Some(at) = entries.iter().position(|entry| key_of(entry) == Some(key)) {
        return Some(entries.remove(at));
    }
    entries.iter_mut().find_map(|entry| match entry {
        MenuEntry::Submenu(sub) => take(&mut sub.children, key),
        _ => None,
    })
}

fn worded(key: &str, title: SharedString) -> SharedString {
    let by_key = SPACE_TITLES.iter().find(|(known, _)| *known == key);
    let by_title = TITLES.iter().find(|(known, _)| *known == title.as_ref());
    by_key.or(by_title).map_or(title, |(_, arc)| (*arc).into())
}

fn reworded(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Item(mut item) if !item.verbatim => {
                item.title = worded(&item.key, item.title);
                MenuEntry::Item(item)
            }
            MenuEntry::Submenu(mut sub) => {
                if !sub.verbatim {
                    sub.title = worded(&sub.key, sub.title);
                }
                sub.children = reworded(sub.children);
                MenuEntry::Submenu(sub)
            }
            other => other,
        })
        .collect()
}

fn keyed(entries: Vec<MenuEntry>, prefix: &str) -> Vec<MenuEntry> {
    let name = |key: &SharedString| SharedString::from(format!("{prefix}{key}"));
    entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Item(mut item) => {
                item.key = name(&item.key);
                if let Some(other) = item.alternate.as_mut() {
                    other.key = name(&other.key);
                }
                MenuEntry::Item(item)
            }
            MenuEntry::Submenu(mut sub) => {
                sub.key = name(&sub.key);
                sub.children = keyed(sub.children, prefix);
                MenuEntry::Submenu(sub)
            }
            other => other,
        })
        .collect()
}

pub struct Pair {
    pub split: Vec<MenuEntry>,
    pub both: Vec<MenuEntry>,
    pub tabs: Vec<(SharedString, Vec<MenuEntry>)>,
}

fn with_separate(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    entries
        .into_iter()
        .flat_map(|entry| match entry {
            MenuEntry::Item(mut item) if item.key == "remove" => {
                let separate = item.alternate.take().map(|other| MenuEntry::Item(*other));
                [Some(MenuEntry::Item(item)), separate]
            }
            other => [Some(other), None],
        })
        .flatten()
        .collect()
}

pub fn pair_menu(split: &SplitView, tab: &str, pair: Pair) -> Vec<MenuEntry> {
    let own = split.tab_ids().iter().position(|id| id.as_str() == tab);
    let mut tabs = pair.tabs;
    let below = own
        .and_then(|at| tabs.get_mut(at))
        .and_then(|(_, menu)| take(menu, "closeBelow"));
    let mut both = pair.both;
    let _ = take(&mut both, "close");
    let mut entries = keyed(with_separate(pair.split), "split:");
    entries.push(MenuEntry::Separator);
    entries.extend(both);
    entries.extend(below);
    let mut out = arrange(entries, PAIR);
    let options = std::iter::once(MenuEntry::Separator)
        .chain([MenuEntry::Header("Tab Options".into())])
        .chain(tabs.into_iter().enumerate().map(|(at, (title, menu))| {
            let menu = keyed(arrange(menu, TAB), &format!("pair{at}:"));
            MenuEntry::submenu(format!("pair:{at}"), title, None, menu).verbatim()
        }));
    let at = out
        .iter()
        .position(|entry| matches!(entry, MenuEntry::Separator))
        .unwrap_or(out.len());
    out.splice(at..at, options);
    rename(&mut out, "split:addRight", "Add Tab…");
    rename(&mut out, "split:closeSplit", "Archive Item");
    out
}

fn rename(entries: &mut [MenuEntry], key: &str, title: &'static str) {
    for entry in entries {
        if let MenuEntry::Item(item) = entry
            && item.key == key
        {
            item.title = title.into();
        }
    }
}

fn tidied(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut groups = vec![Vec::new()];
    for entry in entries {
        match entry {
            MenuEntry::Separator => groups.push(Vec::new()),
            MenuEntry::Submenu(mut sub) => {
                sub.children = tidied(sub.children);
                if sub.key.ends_with("arrange") {
                    groups.push(sub.children);
                    groups.push(Vec::new());
                } else if !sub.children.is_empty() {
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

pub fn arrange(entries: Vec<MenuEntry>, order: Order) -> Vec<MenuEntry> {
    plain(ordered(entries, order))
}

pub fn ordered(entries: Vec<MenuEntry>, order: Order) -> Vec<MenuEntry> {
    let mut entries = reworded(entries);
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
    sections(groups)
}
