use ardia_state::auto_reload::Plan;
use ardia_state::store::now_ms;
use ardia_ui::{HostCommand, UiHost};

use crate::coordinator::AppCoordinator;
use crate::timekeeper::{Job, wait_after};

pub fn job(coordinator: &AppCoordinator) -> Job {
    let me = coordinator.weak();
    let mut plan = Plan::default();
    Box::new(move || {
        let coordinator = me.upgrade()?;
        let now = now_ms();
        let (turn, idle) = coordinator.store().read(|state| {
            (
                plan.turn(state, now),
                state.settings.auto_reload_tabs.is_empty(),
            )
        });
        if !turn.reload.is_empty() {
            let tabs = turn.reload;
            coordinator.post(move |me| {
                for tab in tabs {
                    me.send(HostCommand::Reload(tab, false));
                }
            });
        }
        (!idle).then(|| wait_after(turn.next, now))
    })
}
