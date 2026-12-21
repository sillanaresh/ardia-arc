use ardia_state::model::Orientation;
use ardia_state::{Action, TabId};
use gpui::{Modifiers, TestAppContext};

use super::motion_check::{visual, with_view};
use super::support::{Browser, SteppedClock, send_and_park, setting};
use super::theme_layout::wear;
use crate::content::toolbar::arc_pane::{ROOMY_WIDTH, ROW, parts};
use crate::msg::Msg;
use crate::site::SiteMsg;
use crate::site::model::{PageSelection, SelectionRect};

fn selector(prefix: &str, tab: &TabId) -> &'static str {
    Box::leak(format!("{prefix}:{tab}").into_boxed_str())
}

fn split(cx: &mut TestAppContext, orientation: Orientation) -> (Browser, TabId, TabId) {
    let browser = Browser::open_with(cx, |host| host.enable_page_slots());
    setting(&browser, cx, "addressBar", "sidebar");
    let first = browser.active();
    let second = browser.new_tab(cx, "https://second.example");
    browser.split_tabs(cx, vec![first.clone(), second.clone()], orientation);
    browser.activate_tab(cx, &first);
    browser.settle_split_motion(cx);
    (browser, first, second)
}

#[gpui::test]
fn each_pane_wears_its_own_bar_only_while_split(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _look = wear(serde_json::json!({"layout": {"show": ["arcSplit", "arcFieldButtons"]}}));
    let (browser, first, second) = split(cx, Orientation::Horizontal);
    let in_field = ["field-copy", "field-site-trailing"];
    for button in in_field {
        assert!(
            browser.bounds(cx, button).is_none(),
            "{button} sits in the pane during a split"
        );
    }
    for tab in [&first, &second] {
        let bar = browser
            .bounds(cx, selector("arc-pane", tab))
            .expect("a bar on every pane");
        assert_eq!(f32::from(bar.size.height), ROW.height);
        let pane = browser.bounds(cx, selector("pane", tab)).expect("a pane");
        assert_eq!(bar.bottom(), pane.top(), "the page starts under its bar");
        assert_eq!(bar.left(), pane.left());
        assert_eq!(bar.size.width, pane.size.width);
        assert!(
            browser
                .bounds(cx, selector("arc-pane-close", tab))
                .is_some()
        );
        assert!(
            browser
                .bounds(cx, selector("pane-handle-close", tab))
                .is_none()
        );
    }
    assert!(
        browser
            .bounds(cx, selector("arc-pane-split", &first))
            .is_some()
    );
    assert!(
        browser
            .bounds(cx, selector("arc-pane-split", &second))
            .is_none(),
        "only the pane in use offers the split menu"
    );
    assert!(browser.bounds(cx, "arc-pane-site").is_some());
    browser.act(
        cx,
        Action::RemoveFromSplit {
            tab: second.clone(),
        },
    );
    browser.settle_split_motion(cx);
    assert!(browser.bounds(cx, selector("arc-pane", &first)).is_none());
    for button in in_field {
        assert!(browser.bounds(cx, button).is_some(), "{button} comes back");
    }
    with_view(&browser, cx, |view, _, _| {
        assert_eq!(view.layout.expect("a layout").toolbar, 0.0);
    });
}

#[gpui::test]
fn stacked_panes_each_wear_a_bar(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _look = wear(serde_json::json!({"layout": {"show": ["arcSplit"]}}));
    let (browser, first, second) = split(cx, Orientation::Vertical);
    for tab in [&first, &second] {
        let bar = browser
            .bounds(cx, selector("arc-pane", tab))
            .expect("a bar on every pane");
        assert_eq!(f32::from(bar.size.height), ROW.height);
    }
}

#[gpui::test]
fn a_press_on_the_other_panes_address_moves_there(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _look = wear(serde_json::json!({"layout": {"show": ["arcSplit"]}}));
    let (browser, _, second) = split(cx, Orientation::Horizontal);
    let at = browser
        .bounds(cx, selector("arc-pane-address", &second))
        .expect("the other pane's address")
        .center();
    visual(&browser, cx).simulate_click(at, Modifiers::default());
    assert_eq!(browser.active(), second);
}

#[gpui::test]
fn without_the_switch_a_split_keeps_ardias_handles(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, first, _) = split(cx, Orientation::Horizontal);
    assert!(browser.bounds(cx, selector("arc-pane", &first)).is_none());
}

#[test]
fn a_narrow_pane_keeps_back_the_address_site_controls_and_close() {
    let narrow = parts(ROOMY_WIDTH - 1.0, true);
    assert!(!narrow.forward && !narrow.reload && !narrow.split_menu);
    assert!(narrow.site_controls);
    let resting = parts(ROOMY_WIDTH, false);
    assert!(resting.forward);
    assert!(!resting.reload && !resting.site_controls && !resting.split_menu);
}

#[gpui::test]
fn site_controls_open_under_their_button_in_the_pane(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _look = wear(serde_json::json!({"layout": {"show": ["arcSplit"]}}));
    let (browser, first, second) = split(cx, Orientation::Horizontal);
    setting(&browser, cx, "interfaceStyle", "classic");
    check_site_controls(&browser, cx, &first);
    browser.activate_tab(cx, &second);
    browser.settle_split_motion(cx);
    check_site_controls(&browser, cx, &second);
}

fn check_site_controls(browser: &Browser, cx: &mut TestAppContext, tab: &TabId) {
    let button = browser.bounds(cx, "arc-pane-site").expect("the button");
    visual(browser, cx).simulate_click(button.center(), Modifiers::default());
    let panel = browser.bounds(cx, "site-controls").expect("the panel");
    let pane = browser.bounds(cx, selector("pane", tab)).expect("a pane");
    assert!(
        panel.left() < button.center().x && button.center().x < panel.right(),
        "{panel:?} is away from {button:?} in {pane:?}"
    );
    assert!(panel.right() <= pane.right());
}

#[gpui::test]
fn the_selection_bubble_stays_over_the_pane_with_the_text(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _look = wear(serde_json::json!({"layout": {"show": ["arcSplit"]}}));
    let (browser, _, second) = split(cx, Orientation::Horizontal);
    browser.activate_tab(cx, &second);
    browser.settle_split_motion(cx);
    browser.host.set_page_selection(
        second.clone(),
        Some(PageSelection {
            text: "rust gpui".into(),
            rect: SelectionRect {
                x: 200.0,
                y: 200.0,
                width: 80.0,
                height: 16.0,
            },
        }),
    );
    send_and_park(&browser, cx, Msg::Site(SiteMsg::SelectionChanged));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    browser.redraw(cx);
    let bubble = browser.bounds(cx, "selection-bar").expect("the bubble");
    let pane = browser
        .bounds(cx, selector("pane", &second))
        .expect("a pane");
    assert!(bubble.left() >= pane.left() && bubble.right() <= pane.right());
}
