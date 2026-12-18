use std::sync::Arc;

use ardia_engine::{
    BrowserEngine, ContextMenuItem, ContextMenuTarget, EngineBackend, EngineError, EngineTabId,
    GlobalCommand,
};
use ardia_state::omnibox::engines::engine_by_id;
use ardia_state::tabs::Tab;
use ardia_state::{Action, BrowserState, BrowserStore, NewTab, TabId};
use ardia_ui::UiHost;
use serde_json::Value;

use crate::coordinator::AppCoordinator;

pub const SEARCH_ITEM: &str = "search";
pub const OPEN_LINKS_ITEM: &str = "openSelectionLinks";
pub const MOST_LINKS: usize = 20;
const PLUGIN_MENU: &str = "ardia.pluginPageMenu";
const CHROME_SEARCH: &str = "search";
pub use ardia_webkit::context_menu::selection_label;

fn closes_unopened(link: &str, open: char, close: char) -> bool {
    link.matches(close).count() > link.matches(open).count()
}

fn trimmed_link(mut link: &str) -> &str {
    while let Some(last) = link.chars().last() {
        let trailing = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '*' | '"' | '\'' => true,
            ')' => closes_unopened(link, '(', ')'),
            ']' => closes_unopened(link, '[', ']'),
            '}' => closes_unopened(link, '{', '}'),
            _ => false,
        };
        if !trailing {
            break;
        }
        link = &link[..link.len() - last.len_utf8()];
    }
    link
}

pub fn links_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '`' | '|')) {
        let lower = word.to_ascii_lowercase();
        let Some(start) = lower.find("https://").or_else(|| lower.find("http://")) else {
            continue;
        };
        let link = trimmed_link(&word[start..]);
        if ardia_state::omnibox::url::host_of(link).contains('.')
            && !out.iter().any(|seen| seen == link)
        {
            out.push(link.to_owned());
        }
    }
    out
}

pub fn selection_items(state: &BrowserState, target: &ContextMenuTarget) -> Vec<ContextMenuItem> {
    match target {
        ContextMenuTarget::Selection(text) if !text.trim().is_empty() => {
            let mut items = vec![ContextMenuItem {
                id: SEARCH_ITEM.to_owned(),
                title: format!(
                    "Search {} for “{}”",
                    state.default_search_engine().name,
                    selection_label(text)
                ),
                replaces: Some(CHROME_SEARCH.to_owned()),
            }];
            let links = links_in(text).len().min(MOST_LINKS);
            if links > 1 {
                items.push(ContextMenuItem {
                    id: OPEN_LINKS_ITEM.to_owned(),
                    title: format!("Open {links} Links"),
                    replaces: None,
                });
            }
            items
        }
        _ => Vec::new(),
    }
}

pub fn open_links(store: &BrowserStore, from: &Tab, text: &str) -> Vec<TabId> {
    let mut opened = Vec::new();
    let mut after = from.id.clone();
    for url in links_in(text).into_iter().take(MOST_LINKS) {
        let outcome = store.dispatch(Action::NewTab {
            window: from.window_id.clone(),
            tab: NewTab {
                url: Some(url),
                profile: Some(from.profile_id.clone()),
                opener: Some(from.id.clone()),
                after: Some(after.clone()),
                background: true,
                ..NewTab::default()
            },
        });
        match outcome.map(|outcome| outcome.tab) {
            Ok(Some(tab)) => {
                after = tab.clone();
                opened.push(tab);
            }
            Ok(None) => {}
            Err(problem) => {
                log::warn!("a link from the selection didn't open: {problem}");
                break;
            }
        }
    }
    opened
}

fn flag(modifiers: &Value, key: &str) -> bool {
    modifiers.get(key).and_then(Value::as_bool).unwrap_or(false)
}

impl AppCoordinator {
    pub(crate) fn apply_selection_search(&self, state: &BrowserState, engine: &dyn BrowserEngine) {
        if engine.backend() != EngineBackend::Linux {
            return;
        }
        let settings = &state.settings;
        let last = {
            let mut bridge = self.bridge.lock();
            if bridge
                .search_settings_sent
                .as_ref()
                .is_some_and(|last| Arc::ptr_eq(last, settings))
            {
                return;
            }
            bridge.search_settings_sent.replace(settings.clone())
        };
        if last.is_some_and(|last| {
            last.search_engine == settings.search_engine
                && last.custom_search_url == settings.custom_search_url
                && last.custom_search_engines == settings.custom_search_engines
                && last.extension_search_engines == settings.extension_search_engines
        }) {
            return;
        }
        let provider = engine_by_id(&state.search_engines(), &settings.search_engine);
        if let Err(error) = engine.global(GlobalCommand::SetDefaultSearchEngine {
            name: provider.name,
            keyword: provider.keyword,
            url: provider.url,
        }) {
            log::debug!("Could not set the page menu search engine: {error}");
            if !matches!(
                error,
                EngineError::Unsupported(_) | EngineError::Service { .. }
            ) {
                self.bridge.lock().search_settings_sent = None;
            }
        }
    }

    pub fn context_menu_items_for(
        &self,
        tab: EngineTabId,
        target: &ContextMenuTarget,
    ) -> Vec<ContextMenuItem> {
        match target {
            ContextMenuTarget::Page(_) => self.page_menu_items(tab),
            ContextMenuTarget::Selection(_) => selection_items(&self.store().snapshot(), target),
        }
    }

    fn page_menu_items(&self, tab: EngineTabId) -> Vec<ContextMenuItem> {
        let Some(tab) = self.state_tab(tab) else {
            return Vec::new();
        };
        let mut items: Vec<_> = self
            .translate_page_menu_item(&tab)
            .map(|(id, title)| ContextMenuItem {
                id: id.to_owned(),
                title,
                replaces: None,
            })
            .into_iter()
            .collect();
        let state = self.store().snapshot();
        if let Some(window) = state
            .tab(tab.as_str())
            .and_then(|tab| state.windows.get(&tab.window_id))
            && window.kind != ardia_state::windows::WindowKind::LittleArdia
            && ardia_ui::chrome_slots::shown_for(
                ardia_ui::chrome_slots::SlotId::MenusPage,
                window.id.as_str(),
                Some(tab.as_str()),
            )
        {
            items.push(ContextMenuItem {
                id: PLUGIN_MENU.into(),
                title: "Plugin actions…".into(),
                replaces: None,
            });
        }
        items
    }

    pub(crate) fn context_menu_command(
        &self,
        tab: EngineTabId,
        item: &str,
        text: &str,
        modifiers: &Value,
    ) {
        if item == PLUGIN_MENU {
            if let Some(tab) = self.state_tab(tab) {
                self.effect(crate::coordinator::ShellEffect::PluginPageMenu(tab));
            }
            return;
        }
        if let Some(state_tab) = self.state_tab(tab)
            && let Some(me) = self.weak().upgrade()
            && me.translate_page_menu_command(state_tab, item)
        {
            return;
        }
        if item == OPEN_LINKS_ITEM {
            let from = self
                .state_tab(tab)
                .and_then(|id| self.store().read(|state| state.tab(id.as_str()).cloned()));
            if let Some(from) = from {
                open_links(self.store(), &from, text);
            }
            return;
        }
        if item != SEARCH_ITEM {
            return;
        }
        let query = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if query.is_empty() {
            return;
        }
        let Some(tab) = self.state_tab(tab) else {
            return;
        };
        let Some(window) = self.window_of(&tab) else {
            return;
        };
        let url = self
            .store()
            .snapshot()
            .default_search_engine()
            .search_url(&query);
        let mode = ardia_ui::site::selection_open_mode(
            flag(modifiers, "metaKey"),
            flag(modifiers, "shiftKey"),
            flag(modifiers, "altKey"),
        );
        ardia_telemetry::counts::count("context_menu_selection_searches");
        if let Some(me) = self.weak().upgrade() {
            let host: Arc<dyn UiHost> = me;
            ardia_ui::pages::bookmarks::open::open_url(&host, &window, &url, mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_state::ids::IdGen;
    use ardia_state::windows::WindowKind;
    use ardia_webkit::context_menu::LABEL_LIMIT;

    #[test]
    fn links_come_out_of_plain_text_markdown_and_parentheses() {
        let text = "See https://a.example/one, then (https://b.example/two). \
            [docs](https://c.example/x) and https://en.wikipedia.org/wiki/Rust_(programming_language) \
            again https://a.example/one and http://d.example?q=1! not ftp://e.example or https://localhost";
        assert_eq!(
            links_in(text),
            [
                "https://a.example/one",
                "https://b.example/two",
                "https://c.example/x",
                "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                "http://d.example?q=1",
            ]
        );
        assert!(links_in("no links here").is_empty());
    }

    #[test]
    fn two_or_more_links_offer_to_open_them_capped_at_twenty() {
        let state = BrowserState::default();
        let one = selection_items(
            &state,
            &ContextMenuTarget::Selection("read https://a.example/".into()),
        );
        assert!(one.iter().all(|item| item.id != OPEN_LINKS_ITEM));
        let two = selection_items(
            &state,
            &ContextMenuTarget::Selection("https://a.example/ https://b.example/".into()),
        );
        assert_eq!(
            two.iter()
                .find(|item| item.id == OPEN_LINKS_ITEM)
                .map(|item| item.title.as_str()),
            Some("Open 2 Links")
        );
        let many: String = (0..30)
            .map(|i| format!("https://site{i}.example/ "))
            .collect();
        let capped = selection_items(&state, &ContextMenuTarget::Selection(many));
        assert!(capped.iter().any(|item| item.title == "Open 20 Links"));
    }

    #[test]
    fn the_links_open_in_order_behind_the_page_they_came_from() {
        let store = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("l"));
        store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .expect("a window");
        let window = store
            .read(|s| s.window_order.first().cloned())
            .expect("a window");
        let from = store
            .dispatch(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: Some("https://notes.example/".to_owned()),
                    ..NewTab::default()
                },
            })
            .expect("a tab")
            .tab
            .expect("a new tab");
        let tab = store
            .read(|s| s.tab(from.as_str()).cloned())
            .expect("the tab");
        let opened = open_links(
            &store,
            &tab,
            "https://one.example/ https://two.example/ https://three.example/",
        );
        assert_eq!(opened.len(), 3);
        let (order, active) = store.read(|s| {
            let window = s.windows.get(&window).expect("the window");
            (window.tab_ids.clone(), window.active_tab().cloned())
        });
        let at = order.iter().position(|id| *id == from).expect("the page");
        assert_eq!(order[at + 1..at + 4], opened[..]);
        assert_eq!(active, Some(from), "the page stays in front");
        let urls: Vec<String> = store.read(|s| {
            opened
                .iter()
                .filter_map(|id| s.tab(id.as_str()).map(|t| t.url.clone()))
                .collect()
        });
        assert_eq!(
            urls,
            [
                "https://one.example/",
                "https://two.example/",
                "https://three.example/"
            ]
        );
    }

    #[test]
    fn a_long_selection_is_cut_at_a_word_like_the_old_label() {
        assert_eq!(selection_label("  hello\n  world "), "hello world");
        let long = "the quick brown fox jumps over the lazy dog and keeps running far away";
        let label = selection_label(long);
        assert_eq!(label, "the quick brown fox jumps over the lazy dog and…");
        assert!(label.ends_with('…'));
        assert!(label.chars().count() <= LABEL_LIMIT + 1);
        assert!(!label.trim_end_matches('…').ends_with(' '));
        let unbroken = "a".repeat(80);
        assert_eq!(selection_label(&unbroken).chars().count(), LABEL_LIMIT + 1);
    }
}
