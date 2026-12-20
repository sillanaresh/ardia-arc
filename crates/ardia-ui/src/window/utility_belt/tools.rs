use ardia_state::BrowserState;
use ardia_state::commands::Command;
use ardia_state::tabs::Tab;
use gpui::App;

use crate::keybindings::plugins::{PluginKeymapRegistry, sequence_label};
use crate::plugins::commands::PluginCommandRegistry;
use crate::popovers::auto_reload_menu::auto_reload_entry;
use crate::popovers::context_menu::MenuEntry;
use crate::popovers::snooze_menu::snooze_entry;
use crate::popovers::watch_menu::watch_entry;
use crate::primitives::icons::Icon;

pub const ALFRED: &str = "plugin:alfred";
pub const TURNED_OFF: &str = "Turn on";

#[derive(Clone, Copy)]
pub enum Run {
    Command(Command),
    Alfred(&'static str),
    Menu(fn(&BrowserState, &Tab) -> Option<MenuEntry>),
}

#[derive(Clone, Copy)]
pub struct Tool {
    pub icon: Icon,
    pub title: [&'static str; 2],
    pub run: Run,
}

const fn tool(icon: Icon, title: [&'static str; 2], run: Run) -> Tool {
    Tool { icon, title, run }
}

pub const TOOLS: [Tool; 12] = [
    tool(
        Icon::Alfred,
        ["Ask", "Alfred"],
        Run::Alfred("alfred.toggle"),
    ),
    tool(
        Icon::Bookmark,
        ["Forgotten", "Links"],
        Run::Alfred("alfred.links"),
    ),
    tool(
        Icon::DocText,
        ["Copy as", "Markdown"],
        Run::Command(Command::CopyPageAsMarkdown),
    ),
    tool(
        Icon::CameraViewfinder,
        ["Capture", "Page"],
        Run::Command(Command::Capture),
    ),
    tool(
        Icon::QrCode,
        ["Show", "QR Code"],
        Run::Command(Command::ShowQrCode),
    ),
    tool(
        Icon::Reader,
        ["Reader", "View"],
        Run::Command(Command::ToggleReader),
    ),
    tool(
        Icon::ListBullet,
        ["Copy Tab", "Links"],
        Run::Command(Command::CopyOpenTabLinks),
    ),
    tool(
        Icon::Speaker,
        ["Playing", "Tab"],
        Run::Command(Command::GoToPlayingTab),
    ),
    tool(
        Icon::Reload,
        ["Auto", "Reload"],
        Run::Menu(auto_reload_entry),
    ),
    tool(Icon::Eye, ["Watch for", "Changes"], Run::Menu(watch_entry)),
    tool(
        Icon::MoonZzz,
        ["Snooze", "Tab"],
        Run::Menu(|state, tab| snooze_entry(state, &[tab])),
    ),
    tool(
        Icon::Highlighter,
        ["Highlight", "Text"],
        Run::Command(Command::HighlightSelection),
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

    pub fn label(&self) -> String {
        self.title.join(" ")
    }

    pub fn ready(&self, state: &BrowserState, page: Option<&Tab>) -> bool {
        let page = page.filter(|tab| tab.url.starts_with("http"));
        match self.run {
            Run::Alfred(_) | Run::Command(Command::CopyOpenTabLinks) => true,
            Run::Command(Command::GoToPlayingTab) => {
                ardia_state::mute::playing_tab(state, page.map(|tab| &tab.id)).is_some()
            }
            Run::Command(_) => page.is_some(),
            Run::Menu(entry) => page.and_then(|tab| entry(state, tab)).is_some(),
        }
    }

    pub fn note(&self, state: &BrowserState, cx: &App) -> Option<String> {
        match self.run {
            Run::Command(command) => crate::keybindings::hint(state, command.id()),
            Run::Alfred(command) if !alfred_on(command, cx) => Some(TURNED_OFF.to_owned()),
            Run::Alfred(command) => cx
                .try_global::<PluginKeymapRegistry>()
                .and_then(|keys| keys.keys_of(ALFRED, command))
                .map(sequence_label),
            Run::Menu(_) => None,
        }
    }
}
