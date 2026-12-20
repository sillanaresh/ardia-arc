use ardia_state::commands::Command;
use ardia_state::tabs::Tab;
use ardia_state::{BrowserState, auto_reload, page_watch, snooze};
use gpui::App;

use crate::keybindings::plugins::{PluginKeymapRegistry, sequence_hint};
use crate::plugins::commands::PluginCommandRegistry;
use crate::popovers::auto_reload_menu::auto_reload_entry;
use crate::popovers::context_menu::MenuEntry;
use crate::popovers::snooze_menu::snooze_entry;
use crate::popovers::watch_menu::watch_entry;
use crate::primitives::icons::Icon;

pub const ALFRED: &str = "plugin:alfred";
pub const TURNED_OFF: &str = "Turn on";
pub const NEEDS_A_PAGE: &str = "Needs a web page";
pub const NOTHING_PLAYS: &str = "Nothing is playing";
pub const SELECT_FIRST: &str = "Select text first";

#[derive(Clone, Copy)]
pub enum Run {
    Command(Command),
    Alfred(&'static str),
    Menu {
        fits: fn(&BrowserState, &Tab) -> bool,
        entry: fn(&BrowserState, &Tab) -> Option<MenuEntry>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Alfred,
    Tool(i64),
}

#[derive(Clone, Copy)]
pub struct Tool {
    pub icon: Icon,
    pub title: &'static str,
    pub run: Run,
}

const fn tool(icon: Icon, title: &'static str, run: Run) -> Tool {
    Tool { icon, title, run }
}

pub const ASK_ALFRED: Tool = tool(
    Icon::AlfredBadge,
    "Ask Alfred",
    Run::Alfred("alfred.toggle"),
);

pub const TOOLS: [Tool; 11] = [
    tool(
        Icon::Highlighter,
        "Highlight Text",
        Run::Command(Command::HighlightSelection),
    ),
    tool(
        Icon::Bookmark,
        "Forgotten Links",
        Run::Alfred("alfred.links"),
    ),
    tool(
        Icon::DocText,
        "Copy as Markdown",
        Run::Command(Command::CopyPageAsMarkdown),
    ),
    tool(
        Icon::CameraViewfinder,
        "Capture Page",
        Run::Command(Command::Capture),
    ),
    tool(
        Icon::QrCode,
        "Show QR Code",
        Run::Command(Command::ShowQrCode),
    ),
    tool(
        Icon::Book,
        "Reader View",
        Run::Command(Command::ToggleReader),
    ),
    tool(
        Icon::Link,
        "Copy Tab Links",
        Run::Command(Command::CopyOpenTabLinks),
    ),
    tool(
        Icon::Speaker,
        "Playing Tab",
        Run::Command(Command::GoToPlayingTab),
    ),
    tool(
        Icon::Reload,
        "Auto Reload",
        Run::Menu {
            fits: |_, tab| auto_reload::can_auto_reload(tab),
            entry: auto_reload_entry,
        },
    ),
    tool(
        Icon::Eye,
        "Watch for Changes",
        Run::Menu {
            fits: |_, tab| page_watch::can_watch(tab),
            entry: watch_entry,
        },
    ),
    tool(
        Icon::MoonZzz,
        "Snooze Tab",
        Run::Menu {
            fits: snooze::can_snooze,
            entry: |state, tab| snooze_entry(state, &[tab]),
        },
    ),
];

pub fn alfred_action(command: &str) -> String {
    format!("{ALFRED}/{command}")
}

pub fn alfred_on(command: &str, cx: &App) -> bool {
    cx.try_global::<PluginCommandRegistry>()
        .is_some_and(|registry| registry.find_action(&alfred_action(command)).is_some())
}

impl Tool {
    pub fn at(slot: i64) -> &'static Tool {
        &TOOLS[slot.rem_euclid(TOOLS.len() as i64) as usize]
    }

    pub fn of(pick: Pick) -> &'static Tool {
        match pick {
            Pick::Alfred => &ASK_ALFRED,
            Pick::Tool(slot) => Tool::at(slot),
        }
    }

    pub fn label(&self) -> &'static str {
        self.title
    }

    pub fn ready(&self, state: &BrowserState, page: Option<&Tab>) -> bool {
        let page = page.filter(|tab| tab.url.starts_with("http"));
        match self.run {
            Run::Alfred(_) | Run::Command(Command::CopyOpenTabLinks) => true,
            Run::Command(Command::GoToPlayingTab) => {
                ardia_state::mute::playing_tab(state, page.map(|tab| &tab.id)).is_some()
            }
            Run::Command(_) => page.is_some(),
            Run::Menu { fits, .. } => page.is_some_and(|tab| fits(state, tab)),
        }
    }

    pub fn note(&self, state: &BrowserState, ready: bool, cx: &App) -> Option<String> {
        match self.run {
            Run::Command(Command::GoToPlayingTab) if !ready => Some(NOTHING_PLAYS.to_owned()),
            _ if !ready => Some(NEEDS_A_PAGE.to_owned()),
            Run::Command(Command::HighlightSelection) => Some(SELECT_FIRST.to_owned()),
            Run::Command(command) => crate::keybindings::hint(state, command.id()),
            Run::Alfred(command) if !alfred_on(command, cx) => Some(TURNED_OFF.to_owned()),
            Run::Alfred(command) => cx
                .try_global::<PluginKeymapRegistry>()
                .and_then(|keys| keys.keys_of(ALFRED, command))
                .map(sequence_hint),
            Run::Menu { .. } => None,
        }
    }
}
