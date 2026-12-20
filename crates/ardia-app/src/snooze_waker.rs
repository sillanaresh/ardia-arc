use std::sync::Arc;

use ardia_state::BrowserStore;
use ardia_state::model::Millis;
use ardia_state::snooze;

use crate::timekeeper::{Job, wait_after};

pub fn job(store: &Arc<BrowserStore>, clock: Box<dyn Fn() -> Millis + Send + Sync>) -> Job {
    let store = Arc::downgrade(store);
    Box::new(move || {
        let store = store.upgrade()?;
        for action in store.read(|state| snooze::wake_due(state, clock())) {
            if let Err(problem) = store.dispatch(action) {
                log::warn!("a snoozed tab couldn't come back: {problem}");
            }
        }
        store
            .read(snooze::next_wake)
            .map(|next| wait_after(Some(next), clock()))
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use ardia_state::ids::IdGen;
    use ardia_state::snooze::SnoozedTab;
    use ardia_state::windows::WindowKind;
    use ardia_state::{Action, BrowserState, NewTab};

    use super::*;

    const HOUR: Millis = 60 * 60 * 1000;

    #[test]
    fn a_tab_snoozed_while_nothing_was_timed_still_comes_back() {
        let store = Arc::new(BrowserStore::in_memory(
            BrowserState::default(),
            IdGen::with_launch("w"),
        ));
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
        store
            .dispatch(Action::NewTab {
                window,
                tab: NewTab {
                    url: Some("https://front.example/".to_owned()),
                    ..NewTab::default()
                },
            })
            .expect("a tab");
        let idle = job(&store, Box::new(|| 2 * HOUR))();
        assert_eq!(idle, None, "nothing is snoozed, so nothing is timed");
        let bell = Arc::new(crate::timekeeper::Bell::default());
        let jobs = vec![job(&store, Box::new(|| 2 * HOUR))];
        let _timekeeper =
            crate::timekeeper::start_with(&store, bell, jobs).expect("the timekeeper starts");
        store
            .dispatch(Action::UpdateSettings {
                patch: ardia_state::settings::SettingsPatch::new().set(
                    snooze::KEY,
                    vec![SnoozedTab {
                        url: "https://later.example/".to_owned(),
                        title: "Later".to_owned(),
                        wake_at: 2 * HOUR,
                        profile_id: None,
                    }],
                ),
                from_sync: false,
            })
            .expect("the snooze saves");
        let deadline = Instant::now() + Duration::from_secs(10);
        let back = || {
            store.read(|s| {
                s.settings.snoozed_tabs.is_empty()
                    && s.tabs.values().any(|t| t.url == "https://later.example/")
            })
        };
        while !back() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(back(), "the snoozed tab is open again");
    }
}
