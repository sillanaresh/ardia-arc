use crate::ids::ProfileId;
use crate::model::Millis;
use crate::settings::SettingsPatch;
use crate::state::BrowserState;
use crate::tabs::Tab;
use crate::windows::WindowKind;
use crate::{Action, NewTab, WindowId};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "snoozedTabs";
pub const MAX_SNOOZED: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnoozedTab {
    pub url: String,
    #[serde(default)]
    pub title: String,
    pub wake_at: Millis,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<ProfileId>,
}

pub fn valid(list: &[SnoozedTab]) -> bool {
    list.len() <= MAX_SNOOZED && list.iter().all(|s| web_page(&s.url) && s.wake_at > 0)
}

fn web_page(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub fn can_snooze(state: &BrowserState, tab: &Tab) -> bool {
    web_page(&tab.url)
        && !tab.is_incognito()
        && tab.pin.is_none()
        && !state.in_pinned_container(tab.id.as_str())
}

pub fn snooze(state: &BrowserState, tabs: &[&Tab], wake_at: Millis) -> Vec<Action> {
    let chosen: Vec<&&Tab> = tabs.iter().filter(|t| can_snooze(state, t)).collect();
    if chosen.is_empty() {
        return Vec::new();
    }
    let mut list = state.settings.snoozed_tabs.clone();
    list.extend(chosen.iter().map(|tab| SnoozedTab {
        url: tab.url.clone(),
        title: tab.title.clone(),
        wake_at,
        profile_id: Some(tab.profile_id.clone()),
    }));
    let over = list.len().saturating_sub(MAX_SNOOZED);
    list.drain(..over);
    vec![
        Action::UpdateSettings {
            patch: SettingsPatch::new().set(KEY, list),
            from_sync: false,
        },
        Action::CloseTabs {
            tabs: chosen.iter().map(|t| t.id.clone()).collect(),
            last_closes_window: false,
        },
    ]
}

pub fn next_wake(state: &BrowserState) -> Option<Millis> {
    state.settings.snoozed_tabs.iter().map(|s| s.wake_at).min()
}

pub fn waking_window(state: &BrowserState) -> Option<WindowId> {
    let main = |id: &&WindowId| {
        state
            .windows
            .get(*id)
            .is_some_and(|w| w.kind == WindowKind::Main)
    };
    state
        .focus_order
        .iter()
        .find(main)
        .or_else(|| state.window_order.iter().find(main))
        .cloned()
}

fn already_open(state: &BrowserState, entry: &SnoozedTab) -> bool {
    state.tabs.values().any(|t| {
        t.url == entry.url
            && entry
                .profile_id
                .as_ref()
                .is_none_or(|profile| *profile == t.profile_id)
    })
}

pub fn wake_where(
    state: &BrowserState,
    background: bool,
    pick: impl Fn(usize, &SnoozedTab) -> bool,
) -> Vec<Action> {
    let Some(window) = waking_window(state) else {
        return Vec::new();
    };
    let list = &state.settings.snoozed_tabs;
    let woken: Vec<usize> = (0..list.len()).filter(|&i| pick(i, &list[i])).collect();
    if woken.is_empty() {
        return Vec::new();
    }
    let mut actions: Vec<Action> = woken
        .iter()
        .map(|&i| &list[i])
        .filter(|entry| !already_open(state, entry))
        .map(|entry| Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(entry.url.clone()),
                profile: entry.profile_id.clone(),
                background,
                ..NewTab::default()
            },
        })
        .collect();
    let kept: Vec<SnoozedTab> = list
        .iter()
        .enumerate()
        .filter(|(i, _)| !woken.contains(i))
        .map(|(_, entry)| entry.clone())
        .collect();
    actions.insert(
        0,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set(KEY, kept),
            from_sync: false,
        },
    );
    actions
}

pub fn wake_due(state: &BrowserState, now: Millis) -> Vec<Action> {
    wake_where(state, true, |_, entry| entry.wake_at <= now)
}

pub fn wake_now(state: &BrowserState, index: usize) -> Vec<Action> {
    wake_where(state, false, |i, _| i == index)
}

pub fn wake_all(state: &BrowserState) -> Vec<Action> {
    wake_where(state, true, |_, _| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TabId;
    use crate::ids::IdGen;
    use crate::model::TabPin;
    use crate::store::BrowserStore;

    const HOUR: Millis = 60 * 60 * 1000;

    fn world(urls: &[&str]) -> (BrowserStore, WindowId, Vec<TabId>) {
        let store = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("z"));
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
        (store, window, tabs)
    }

    fn run(store: &BrowserStore, actions: Vec<Action>) {
        for action in actions {
            store.dispatch(action).expect("the action applies");
        }
    }

    fn snooze_tab(store: &BrowserStore, tab: &TabId, wake_at: Millis) {
        let actions = store.read(|state| {
            let tab = state.tab(tab.as_str()).expect("the tab").clone();
            snooze(state, &[tab.as_ref()], wake_at)
        });
        assert!(!actions.is_empty(), "the tab can be snoozed");
        run(store, actions);
    }

    fn open_urls(store: &BrowserStore) -> Vec<String> {
        store.read(|state| state.tabs.values().map(|t| t.url.clone()).collect())
    }

    #[test]
    fn a_snoozed_tab_closes_and_comes_back_when_due() {
        let (store, _, tabs) = world(&["https://news.example/", "https://read.example/later"]);
        snooze_tab(&store, &tabs[1], 5 * HOUR);
        assert!(!open_urls(&store).contains(&"https://read.example/later".to_owned()));
        let saved = store.read(|state| state.settings.snoozed_tabs.clone());
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].url, "https://read.example/later");
        assert_eq!(store.read(next_wake), Some(5 * HOUR));
        assert!(store.read(|state| wake_due(state, 4 * HOUR)).is_empty());
        run(&store, store.read(|state| wake_due(state, 5 * HOUR)));
        assert!(open_urls(&store).contains(&"https://read.example/later".to_owned()));
        assert!(store.read(|state| state.settings.snoozed_tabs.is_empty()));
        assert_eq!(store.read(next_wake), None);
    }

    #[test]
    fn waking_only_takes_the_due_tabs_and_skips_pages_already_open() {
        let (store, window, tabs) = world(&[
            "https://a.example/",
            "https://b.example/",
            "https://c.example/",
        ]);
        snooze_tab(&store, &tabs[0], HOUR);
        snooze_tab(&store, &tabs[1], 3 * HOUR);
        snooze_tab(&store, &tabs[2], 2 * HOUR);
        assert_eq!(store.read(next_wake), Some(HOUR));
        run(
            &store,
            vec![Action::NewTab {
                window,
                tab: NewTab {
                    url: Some("https://c.example/".to_owned()),
                    ..NewTab::default()
                },
            }],
        );
        let before = store.read(|state| state.tabs.len());
        run(&store, store.read(|state| wake_due(state, 2 * HOUR)));
        assert_eq!(store.read(|state| state.tabs.len()), before + 1);
        let left: Vec<String> = store.read(|state| {
            state
                .settings
                .snoozed_tabs
                .iter()
                .map(|s| s.url.clone())
                .collect()
        });
        assert_eq!(left, vec!["https://b.example/".to_owned()]);
        run(&store, store.read(|state| wake_now(state, 0)));
        assert!(open_urls(&store).contains(&"https://b.example/".to_owned()));
        assert!(store.read(|state| state.settings.snoozed_tabs.is_empty()));
    }

    fn snoozable(store: &BrowserStore, tab: &TabId) -> bool {
        store.read(|state| {
            let tab = state.tab(tab.as_str()).expect("the tab").clone();
            !snooze(state, &[tab.as_ref()], HOUR).is_empty()
        })
    }

    #[test]
    fn pinned_incognito_and_non_web_tabs_stay_open() {
        let (store, _, tabs) = world(&["ardia://settings", "https://pinned.example/"]);
        run(
            &store,
            vec![Action::PinTabs {
                tabs: vec![tabs[1].clone()],
                pin: Some(TabPin::Row),
            }],
        );
        assert!(!snoozable(&store, &tabs[0]));
        assert!(!snoozable(&store, &tabs[1]));
        let private = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("q"));
        run(
            &private,
            vec![Action::OpenWindow {
                kind: WindowKind::Incognito,
                profile: None,
                url: Some("https://secret.example/".to_owned()),
                frame: None,
            }],
        );
        let secret: Vec<TabId> = private.read(|state| state.tabs.keys().cloned().collect());
        assert!(!secret.is_empty());
        assert!(secret.iter().all(|tab| !snoozable(&private, tab)));
    }

    #[test]
    fn nothing_wakes_without_a_main_window() {
        let store = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("n"));
        run(
            &store,
            vec![Action::UpdateSettings {
                patch: SettingsPatch::new().set(
                    KEY,
                    vec![SnoozedTab {
                        url: "https://later.example/".to_owned(),
                        title: String::new(),
                        wake_at: HOUR,
                        profile_id: None,
                    }],
                ),
                from_sync: false,
            }],
        );
        assert!(store.read(|state| wake_due(state, 2 * HOUR)).is_empty());
        assert_eq!(store.read(|state| state.settings.snoozed_tabs.len()), 1);
    }

    #[test]
    fn the_saved_list_turns_down_bad_entries() {
        let good = SnoozedTab {
            url: "https://ok.example/".to_owned(),
            title: String::new(),
            wake_at: HOUR,
            profile_id: None,
        };
        assert!(valid(std::slice::from_ref(&good)));
        assert!(!valid(&[SnoozedTab {
            url: "javascript:alert(1)".to_owned(),
            ..good.clone()
        }]));
        assert!(!valid(&[SnoozedTab {
            wake_at: 0,
            ..good.clone()
        }]));
        assert!(!valid(&vec![good; MAX_SNOOZED + 1]));
    }
}
