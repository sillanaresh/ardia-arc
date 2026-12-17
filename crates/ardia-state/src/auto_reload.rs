use std::collections::HashMap;

use indexmap::IndexMap;

use crate::model::Millis;
use crate::settings::SettingsPatch;
use crate::state::BrowserState;
use crate::tabs::Tab;
use crate::{Action, TabId};

pub const KEY: &str = "autoReloadTabs";
pub const MAX_TABS: usize = 200;
pub const LONGEST_MINUTES: f64 = 24.0 * 60.0;
pub const CHOICES: [(u32, &str); 5] = [
    (1, "Every Minute"),
    (5, "Every 5 Minutes"),
    (15, "Every 15 Minutes"),
    (30, "Every 30 Minutes"),
    (60, "Every Hour"),
];
const MINUTE: Millis = 60_000;

pub fn valid(tabs: &IndexMap<String, f64>) -> bool {
    tabs.len() <= MAX_TABS
        && tabs
            .values()
            .all(|minutes| minutes.is_finite() && (1.0..=LONGEST_MINUTES).contains(minutes))
}

pub fn can_auto_reload(tab: &Tab) -> bool {
    let lower = tab.url.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub fn minutes(state: &BrowserState, tab: &TabId) -> Option<u32> {
    state
        .settings
        .auto_reload_tabs
        .get(tab.as_str())
        .map(|minutes| minutes.round() as u32)
}

pub fn every(state: &BrowserState, tab: &TabId) -> Option<Millis> {
    minutes(state, tab).map(|minutes| Millis::from(minutes) * MINUTE)
}

pub fn set_minutes(state: &BrowserState, tab: &TabId, minutes: Option<u32>) -> Action {
    let mut kept: IndexMap<String, f64> = state
        .settings
        .auto_reload_tabs
        .iter()
        .filter(|(id, _)| state.tab(id).is_some())
        .map(|(id, every)| (id.clone(), *every))
        .collect();
    match minutes {
        Some(minutes) => {
            kept.insert(tab.as_str().to_owned(), f64::from(minutes));
        }
        None => {
            kept.shift_remove(tab.as_str());
        }
    }
    Action::UpdateSettings {
        patch: SettingsPatch::new().set(KEY, kept),
        from_sync: false,
    }
}

pub fn line(state: &BrowserState, tab: &TabId) -> Option<String> {
    let minutes = minutes(state, tab)?;
    Some(match minutes {
        1 => "Reloads every minute".to_owned(),
        60 => "Reloads every hour".to_owned(),
        n => format!("Reloads every {n} minutes"),
    })
}

fn reloadable(tab: &Tab) -> bool {
    can_auto_reload(tab)
        && !tab.live.discarded
        && !tab.live.loading
        && tab.live.engine_tab_id.is_some()
}

#[derive(Debug, Default)]
pub struct Plan {
    last: HashMap<TabId, Millis>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Turn {
    pub reload: Vec<TabId>,
    pub next: Option<Millis>,
}

impl Plan {
    pub fn turn(&mut self, state: &BrowserState, now: Millis) -> Turn {
        let mut turn = Turn::default();
        let watched: Vec<(TabId, Millis)> = state
            .settings
            .auto_reload_tabs
            .keys()
            .filter_map(|id| state.tab(id))
            .filter_map(|tab| every(state, &tab.id).map(|every| (tab.id.clone(), every)))
            .collect();
        self.last
            .retain(|id, _| watched.iter().any(|(watched, _)| watched == id));
        for (id, every) in watched {
            let since = *self.last.entry(id.clone()).or_insert(now);
            let due = since + every;
            let at = if due > now {
                due
            } else if state.tab(id.as_str()).is_some_and(|tab| reloadable(tab)) {
                turn.reload.push(id.clone());
                self.last.insert(id, now);
                now + every
            } else {
                now + MINUTE
            };
            turn.next = Some(turn.next.map_or(at, |next: Millis| next.min(at)));
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewTab;
    use crate::ids::IdGen;
    use crate::store::BrowserStore;
    use crate::windows::WindowKind;

    fn world(urls: &[&str]) -> (BrowserStore, Vec<TabId>) {
        let store = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("r"));
        store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .expect("a window");
        let window = store
            .read(|state| state.windows.keys().next().cloned())
            .expect("a window");
        let tabs = urls
            .iter()
            .map(|url| {
                store
                    .dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab {
                            url: Some((*url).to_owned()),
                            ..NewTab::default()
                        },
                    })
                    .expect("a tab")
                    .tab
                    .expect("a new tab")
            })
            .collect();
        (store, tabs)
    }

    fn running(store: &BrowserStore, tab: &TabId) {
        store
            .dispatch(Action::UpdatePage {
                tab: tab.clone(),
                update: crate::actions::PageUpdate {
                    engine_tab_id: Some(Some(format!("engine-{tab}"))),
                    loading: Some(false),
                    ..Default::default()
                },
            })
            .expect("the page runs");
    }

    #[test]
    fn a_tab_set_to_reload_every_five_minutes_reloads_on_time() {
        let (store, tabs) = world(&["https://status.example/", "https://news.example/"]);
        running(&store, &tabs[0]);
        running(&store, &tabs[1]);
        store
            .dispatch(store.read(|state| set_minutes(state, &tabs[0], Some(5))))
            .expect("the choice saves");
        assert_eq!(store.read(|state| minutes(state, &tabs[0])), Some(5));
        assert_eq!(store.read(|state| minutes(state, &tabs[1])), None);
        assert_eq!(
            store.read(|state| line(state, &tabs[0])).as_deref(),
            Some("Reloads every 5 minutes")
        );
        let mut plan = Plan::default();
        let start = 1_000_000;
        let first = store.read(|state| plan.turn(state, start));
        assert!(
            first.reload.is_empty(),
            "the first look only starts the clock"
        );
        assert_eq!(first.next, Some(start + 5 * MINUTE));
        let early = store.read(|state| plan.turn(state, start + 5 * MINUTE - 1));
        assert!(early.reload.is_empty());
        let due = store.read(|state| plan.turn(state, start + 5 * MINUTE));
        assert_eq!(due.reload, vec![tabs[0].clone()]);
        assert_eq!(due.next, Some(start + 10 * MINUTE));
        store
            .dispatch(store.read(|state| set_minutes(state, &tabs[0], None)))
            .expect("the choice clears");
        let off = store.read(|state| plan.turn(state, start + 20 * MINUTE));
        assert_eq!(off, Turn::default());
    }

    #[test]
    fn sleeping_and_closed_tabs_wait_and_drop_out() {
        let (store, tabs) = world(&["https://a.example/", "https://b.example/"]);
        for tab in &tabs {
            store
                .dispatch(store.read(|state| set_minutes(state, tab, Some(1))))
                .expect("the choice saves");
        }
        running(&store, &tabs[1]);
        let mut plan = Plan::default();
        store.read(|state| plan.turn(state, 0));
        let turn = store.read(|state| plan.turn(state, MINUTE));
        assert_eq!(
            turn.reload,
            vec![tabs[1].clone()],
            "a tab with no page waits"
        );
        store
            .dispatch(Action::CloseTabs {
                tabs: vec![tabs[0].clone()],
                last_closes_window: false,
            })
            .expect("the tab closes");
        store
            .dispatch(store.read(|state| set_minutes(state, &tabs[1], Some(15))))
            .expect("the choice saves");
        let saved: Vec<String> =
            store.read(|state| state.settings.auto_reload_tabs.keys().cloned().collect());
        assert_eq!(saved, vec![tabs[1].as_str().to_owned()]);
    }

    #[test]
    fn the_saved_map_takes_only_sensible_minutes() {
        let ok = IndexMap::from([("t".to_owned(), 5.0)]);
        assert!(valid(&ok));
        assert!(!valid(&IndexMap::from([("t".to_owned(), 0.0)])));
        assert!(!valid(&IndexMap::from([("t".to_owned(), f64::NAN)])));
        assert!(!valid(&IndexMap::from([("t".to_owned(), 2000.0)])));
    }
}
