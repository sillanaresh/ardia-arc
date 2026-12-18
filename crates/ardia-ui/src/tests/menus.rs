use ardia_state::model::TabPin;
use ardia_state::settings::BookmarksBar;
use ardia_state::{Action, GroupId, TabId};
use gpui::{TestAppContext, point, px};

use super::support::{Browser, remove_default_containers, window_of};
use crate::icon_picker::symbols::{assert_draws_own_bundled_glyph, fallback_icon};
use crate::msg::{MenuTarget, Msg};
use crate::popovers::context_menu::{MenuEntry, find, titles};
use crate::popovers::menu_items::{
    GROUP_SYMBOLS, SIDEBAR_SYMBOLS, group_menu, multi_tab_menu, profile_menu, sidebar_menu,
    tab_or_selection, with_symbols,
};
use crate::primitives::icons::Icon;

fn tab_titles(browser: &Browser, tab: &TabId) -> Vec<String> {
    let state = browser.state();
    titles(&tab_or_selection(&state, &window_of(browser, &state), tab))
}

fn submenu_titles(entries: &[MenuEntry], path: &[&str]) -> Vec<String> {
    match find(entries, path) {
        Some(MenuEntry::Submenu(sub)) => titles(&sub.children),
        other => panic!("{path:?} is not a submenu: {other:?}"),
    }
}

#[gpui::test]
fn the_tab_menu_matches_the_old_sections(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let tab = browser.active();
    assert_eq!(
        tab_titles(&browser, &tab),
        [
            "Copy Link",
            "Duplicate",
            "QR Code…",
            "Open in Split View",
            "Mute Tab",
            "Mute Site",
            "-",
            "Pin Tab",
            "Move to",
            "Bookmark Tab…",
            "-",
            "Customize",
            "Snooze",
            "Auto Reload",
            "Watch for Changes",
            "Sleep Other Tabs",
            "-",
            "Close Tab",
            "Close Tabs",
        ]
    );
    match find(
        &tab_or_selection(
            &browser.state(),
            &window_of(&browser, &browser.state()),
            &tab,
        ),
        &["Sleep Other Tabs"],
    ) {
        Some(MenuEntry::Item(item)) => assert!(!item.enabled),
        other => panic!("sleep others: {other:?}"),
    }
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &tab);
    assert_eq!(
        submenu_titles(&entries, &["Move to"]),
        ["Top Apps", "-", "New Group", "-", "Profile", "Window"]
    );
    let customize: &[&str] = if cfg!(target_os = "macos") {
        &["Rename…", "Change Icon…", "-", "Open in WebKit"]
    } else {
        &["Rename…", "Change Icon…"]
    };
    assert_eq!(submenu_titles(&entries, &["Customize"]), customize);
    assert_eq!(
        submenu_titles(&entries, &["Close Tabs"]),
        ["Close Other Tabs", "Close Tabs Below", "Close Tabs Above"]
    );
    match find(&entries, &["Close Tabs", "Close Other Tabs"]) {
        Some(MenuEntry::Item(item)) => assert!(!item.enabled),
        other => panic!("close others: {other:?}"),
    }
}

#[gpui::test]
fn a_top_app_offers_its_pinned_section_and_no_split(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.set_pin(cx, &tab, Some(TabPin::TILE));
    let list = tab_titles(&browser, &tab);
    assert!(list.contains(&"Unpin from Top Apps".to_owned()));
    assert!(!list.contains(&"Open in Split View".to_owned()));
    assert!(!list.contains(&"Sleep Other Tabs".to_owned()));
    assert!(!list.contains(&"Close Tab".to_owned()));
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &tab);
    let moves = submenu_titles(&entries, &["Move to"]);
    assert!(moves[0].starts_with("Pinned in "), "{moves:?}");
}

#[gpui::test]
fn a_pinned_tabs_customize_menu_offers_reopen_at_pinned_url_and_toggles_its_own_choice(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.set_pin(cx, &tab, Some(TabPin::TILE));
    let reopen = |browser: &Browser| {
        let state = browser.state();
        let entries = tab_or_selection(&state, &window_of(browser, &state), &tab);
        match find(&entries, &["Customize", "Reopen at Pinned URL"]) {
            Some(MenuEntry::Item(item)) => item.clone(),
            other => panic!("reopen item: {other:?}"),
        }
    };
    let item = reopen(&browser);
    assert!(item.checked, "on by default, from the setting");
    let Some(Msg::Store(toggle)) = item.msgs.first().cloned() else {
        panic!("the item toggles through the store: {:?}", item.msgs);
    };
    assert_eq!(toggle, Action::ToggleReopenAtPinnedUrl { tab: tab.clone() });
    browser.act(cx, toggle.clone());
    assert!(!reopen(&browser).checked, "the tab's own choice wins");
    browser.act(cx, toggle);
    assert!(
        reopen(&browser).checked,
        "a choice made from a stale menu still flips what is there now"
    );
}

#[gpui::test]
fn a_selection_gets_the_multi_tab_menu(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://example.org/b");
    browser.new_tab(cx, "https://example.net/c");
    browser.select_tabs(cx, vec![first.clone(), second.clone()]);
    assert_eq!(
        tab_titles(&browser, &second),
        [
            "Copy 2 Links",
            "Duplicate 2 Tabs",
            "-",
            "Pin 2 Tabs",
            "New Group with 2 Tabs",
            "Move to",
            "-",
            "Snooze",
            "Sleep Selected Tabs",
            "Sleep Other Tabs",
            "-",
            "Close 2 Tabs",
            "Close Other Tabs",
        ]
    );
    let state = browser.state();
    let entries = multi_tab_menu(&state, &window_of(&browser, &state), &[first, second]);
    match find(&entries, &["Copy 2 Links"]) {
        Some(MenuEntry::Item(item)) => {
            let alternate = item.alternate.as_ref().expect("markdown alternate");
            assert_eq!(&*alternate.title, "Copy 2 Links as Markdown");
            match &alternate.msgs[0] {
                Msg::Copy(text) => assert!(text.starts_with("- ["), "{text}"),
                other => panic!("{other:?}"),
            }
        }
        other => panic!("{other:?}"),
    }
}

#[gpui::test]
fn the_group_menu_matches_the_old_sections(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.create_group(cx, vec![tab.clone()], "Work");
    let state = browser.state();
    let group: GroupId = state.group_of(tab.as_str()).expect("grouped").id.clone();
    let entries = group_menu(&state, &window_of(&browser, &state), &group, false);
    assert_eq!(
        titles(&entries),
        [
            "New Tab in Group",
            "Rename…",
            "Copy All Links",
            "Duplicate Group",
            "-",
            "Pin Group",
            "Move to",
            "Customize",
            "Sort Tabs",
            "-",
            "Sleep Tabs",
            "Ungroup",
            "Close Group",
        ]
    );
    assert_eq!(
        submenu_titles(&entries, &["Customize"]),
        ["Add Icon…", "Color", "-", "New Nested Group"]
    );
    assert_eq!(
        submenu_titles(&entries, &["Customize", "Color"])[..4],
        ["None", "Neutral", "Match Site Color", "-"]
    );
}

#[gpui::test]
fn match_site_color_picks_the_group_colour_nearest_its_page(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.create_group(cx, vec![tab.clone()], "Work");
    let state = browser.state();
    let group: GroupId = state.group_of(tab.as_str()).expect("grouped").id.clone();
    let matched = |state: &ardia_state::BrowserState| {
        let entries = group_menu(state, &window_of(&browser, state), &group, false);
        let Some(crate::popovers::context_menu::MenuEntry::Submenu(customize)) =
            crate::popovers::context_menu::find(&entries, &["Customize"])
        else {
            panic!("no Customize menu");
        };
        let Some(crate::popovers::context_menu::MenuEntry::Item(item)) =
            crate::popovers::context_menu::find(
                &customize.children,
                &["Color", "Match Site Color"],
            )
        else {
            panic!("no Match Site Color item");
        };
        item.clone()
    };
    assert!(!matched(&state).enabled, "no site colour yet");
    browser.act(
        cx,
        Action::UpdatePage {
            tab,
            update: ardia_state::actions::PageUpdate {
                theme_color: Some(Some(ardia_theme::color::RgbaColor::hex(0x1DA1F2))),
                ..Default::default()
            },
        },
    );
    let item = matched(&browser.state());
    assert!(item.enabled);
    assert!(item.msgs.iter().any(|msg| matches!(
        msg,
        crate::msg::Msg::Store(Action::UpdateGroup { patch, .. })
            if patch.color == Some(Some(ardia_state::groups::GroupColor::Blue))
    )));
    use crate::popovers::menu_items::nearest_group_color;
    use ardia_state::groups::GroupColor;
    use ardia_theme::color::RgbaColor;
    assert_eq!(
        nearest_group_color(RgbaColor::hex(0xFF0000)),
        Some(GroupColor::Red)
    );
    assert_eq!(
        nearest_group_color(RgbaColor::hex(0x808080)),
        None,
        "grey has no hue"
    );
    assert_eq!(
        nearest_group_color(RgbaColor::hex(0x050505)),
        None,
        "too dark"
    );
}

#[gpui::test]
fn the_sidebar_and_profile_menus_match_the_old_ones(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let state = browser.state();
    let window = window_of(&browser, &state);
    let sidebar = sidebar_menu(&state, &window);
    assert_eq!(
        titles(&sidebar),
        [
            "New Tab",
            "New Tab in Split View",
            "Reopen Closed Tab",
            "-",
            "New Group",
            "New Live Folder",
            "Sort Tabs",
            "Copy Links of Open Tabs",
            "-",
            "Browser Layout",
            "-",
            "Close Duplicate Tabs",
            "Close All Tabs",
        ]
    );
    let layout = submenu_titles(&sidebar, &["Browser Layout"]);
    assert_eq!(
        layout[..3],
        ["Sidebar on Left", "Sidebar on Right", "Top Tab Bar"]
    );
    assert!(layout.contains(&"Minimalism Mode".to_owned()));
    assert_eq!(
        submenu_titles(&sidebar, &["New Live Folder"]),
        ["Pull Requests", "Documents"]
    );
    let profiles = titles(&profile_menu(&state, &window));
    assert_eq!(
        profiles[profiles.len() - 3..],
        ["-", "New Profile…", "Manage Profiles…"]
    );
}

#[gpui::test]
fn the_incognito_sidebar_menu_has_no_live_folder(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, ardia_state::windows::WindowKind::Incognito, |_| {});
    let state = browser.state();
    let window = window_of(&browser, &state);
    let sidebar = sidebar_menu(&state, &window);
    assert!(!titles(&sidebar).contains(&"New Live Folder".to_owned()));
}

#[gpui::test]
fn clicking_a_menu_item_runs_it_and_closes_the_menu(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    let before = browser.tab_count();
    browser.update(cx, |view, window, cx| {
        view.handle(
            Msg::Menu(Some((
                MenuTarget::Tab(tab.clone()),
                point(px(60.), px(80.)),
            ))),
            window,
            cx,
        )
    });
    browser.redraw(cx);
    assert!(browser.bounds(cx, "context-menu").is_some());
    browser.click(cx, "menu-duplicate");
    assert_eq!(browser.tab_count(), before + 1);
    assert!(browser.bounds(cx, "context-menu").is_none());
}

#[gpui::test]
fn commands_follow_the_old_handlers(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://example.org/b");
    let run = |cx: &mut TestAppContext, id: &'static str| {
        browser.update(cx, |view, window, cx| view.run_command(id, window, cx));
        cx.run_until_parked();
    };
    run(cx, "toggleBookmarksBar");
    assert_eq!(browser.state().settings.bookmarks_bar, BookmarksBar::Always);
    run(cx, "setBookmarksBar:never");
    assert_eq!(browser.state().settings.bookmarks_bar, BookmarksBar::Never);
    run(cx, "toggleMinimalism");
    assert!(browser.state().settings.minimalism_mode);
    let compact = browser.state().settings.compact_toolbar;
    run(cx, "toggleCompactToolbar");
    assert_eq!(browser.state().settings.compact_toolbar, compact);
    run(cx, "toggleMinimalism");
    let count = browser.tab_count();
    run(cx, "cleanUpTabs");
    assert_eq!(browser.tab_count(), count);
    browser.select_tabs(cx, vec![first.clone(), second.clone()]);
    run(cx, "closeTab");
    let state = browser.state();
    assert!(state.tab(first.as_str()).is_none() && state.tab(second.as_str()).is_none());
    assert!(
        state
            .window(browser.window.as_str())
            .is_none_or(|w| w.chrome.selection.is_empty())
    );
}

#[gpui::test]
fn prompt_buttons_send_the_answers_the_host_understands(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.act(
        cx,
        Action::SetPrompts {
            tab: tab.clone(),
            prompts: vec![ardia_state::tabs::SitePrompt::Autofill {
                kind: ardia_state::tabs::AutofillKind::Address,
            }],
        },
    );
    browser.redraw(cx);
    browser.click(cx, "autofill-fill");
    assert!(browser.host.calls().iter().any(|call| matches!(
        call,
        crate::mock::HostCall::Autofill {
            action: ardia_engine::AutofillPromptAction::Accept,
            ..
        }
    )));
    browser.act(
        cx,
        Action::SetPrompts {
            tab,
            prompts: vec![ardia_state::tabs::SitePrompt::SavePassword {
                origin: "https://login.example".into(),
                username: "ada".into(),
            }],
        },
    );
    browser.redraw(cx);
    browser.click(cx, "password-not-now");
    assert!(browser.host.calls().iter().any(|call| matches!(
        call,
        crate::mock::HostCall::Password {
            action: ardia_engine::PasswordPromptAction::Dismiss,
            ..
        }
    )));
}

#[gpui::test]
fn site_controls_show_more_in_a_native_menu(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.update(cx, |view, window, cx| {
        view.handle(
            Msg::TogglePopover(ardia_state::windows::Popover::SiteControls),
            window,
            cx,
        )
    });
    browser.redraw(cx);
    assert!(browser.bounds(cx, "site-share").is_some());
    assert!(browser.bounds(cx, "site-blocker").is_some());
    let more = browser.pick_from_menu(cx, "site-more", None);
    assert!(more.iter().any(|item| item.title == "Site Settings…"));
    assert!(
        browser.bounds(cx, "site-controls").is_some(),
        "the panel stays open under the menu"
    );
}

#[gpui::test]
fn the_group_move_menu_keeps_the_group_together(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.create_group(cx, vec![tab.clone()], "Work");
    let state = browser.state();
    let group: GroupId = state.group_of(tab.as_str()).expect("grouped").id.clone();
    let entries = group_menu(&state, &window_of(&browser, &state), &group, false);
    assert_eq!(
        submenu_titles(&entries, &["Move to"]),
        ["Profile", "Window", "Bookmarks Bar"]
    );
    match find(&entries, &["Move to", "Window", "New Window"]) {
        Some(MenuEntry::Item(item)) => assert_eq!(
            item.msgs,
            [Msg::MoveGroupToWindow {
                group: group.clone(),
                window: None
            }]
        ),
        other => panic!("{other:?}"),
    }
    match find(&entries, &["Move to", "Bookmarks Bar"]) {
        Some(MenuEntry::Item(item)) => {
            assert_eq!(item.msgs, [Msg::GroupToBookmarksBar(group)])
        }
        other => panic!("{other:?}"),
    }
}

#[gpui::test]
fn the_group_profile_menu_moves_the_whole_group(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.create_profile(cx, "Work", None);
    browser.create_group(cx, vec![tab.clone()], "Shared");
    let state = browser.state();
    let group: GroupId = state.group_of(tab.as_str()).expect("grouped").id.clone();
    let work = state.profile_order[1].clone();
    let entries = group_menu(&state, &window_of(&browser, &state), &group, false);
    for id in state.profile_order.iter() {
        let profile = state.profile(id.as_str()).unwrap();
        let Some(MenuEntry::Item(item)) = find(&entries, &["Move to", "Profile", &profile.name])
        else {
            panic!("missing profile {id}")
        };
        let accent = ardia_theme::profile_accent(profile.look());
        assert_eq!(
            item.swatch,
            Some(crate::primitives::theme_bridge::hsla(accent))
        );
    }
    match find(&entries, &["Move to", "Profile", "Work"]) {
        Some(MenuEntry::Item(item)) => assert_eq!(
            item.msgs,
            [Msg::Store(Action::MoveGroupToProfile {
                group,
                profile: work,
                background: false,
                place: None,
            })]
        ),
        other => panic!("{other:?}"),
    }
}

#[gpui::test]
fn an_open_reload_menu_follows_the_content_blocker(cx: &mut TestAppContext) {
    use crate::site::model::{BlockerStats, ContentBlockerView};
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.update(cx, |view, window, cx| {
        view.handle(
            Msg::Menu(Some((
                MenuTarget::Reload(tab.clone()),
                point(px(60.), px(80.)),
            ))),
            window,
            cx,
        )
    });
    browser.redraw(cx);
    assert!(browser.bounds(cx, "menu-blocking").is_some());
    browser.host.set_content_blocker(Some(ContentBlockerView {
        enabled: true,
        stats: BlockerStats {
            ready: true,
            enabled: true,
            ..BlockerStats::default()
        },
        ..ContentBlockerView::default()
    }));
    browser.redraw(cx);
    browser.click(cx, "menu-blocking");
    assert!(
        browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, crate::mock::HostCall::SiteAnswer(..))),
        "the item turned on once the blocker became ready"
    );
}

#[gpui::test]
fn move_to_pinned_on_a_top_apps_tile_unpins_it(cx: &mut gpui::TestAppContext) {
    let browser = super::support::Browser::open(cx);
    let tab = browser.active();
    browser.act(
        cx,
        ardia_state::Action::SetPin {
            tab: tab.clone(),
            pin: Some(ardia_state::model::TabPin::TILE),
        },
    );
    browser.keys(cx, "alt-shift-cmd-d");
    assert_eq!(
        browser
            .state()
            .tab(tab.as_str())
            .and_then(|t| t.pin.clone()),
        None,
        "a tile is unpinned, not made a row"
    );
    browser.keys(cx, "alt-shift-cmd-d");
    assert!(
        browser
            .state()
            .tab(tab.as_str())
            .and_then(|t| t.pin.clone())
            .is_some_and(|pin| !pin.is_tile())
    );
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn holding_option_in_the_profiles_menu_opens_a_profile_in_a_new_window(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.create_profile(cx, "Work", Some(ardia_theme::ProfileColor::Green));
    let state = browser.state();
    let window = window_of(&browser, &state);
    let menu = profile_menu(&state, &window);
    let alternates: Vec<(String, Option<String>, Option<String>)> = state
        .profile_order
        .iter()
        .map(|id| {
            let name = state
                .profile(id.as_str())
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let Some(MenuEntry::Item(item)) = find(&menu, &[name.as_str()]) else {
                panic!("no item for {name}");
            };
            let alternate = item.alternate.as_deref().expect("an Option alternate");
            let runs = alternate.msgs.iter().find_map(|msg| match msg {
                Msg::Command(id) => Some(id.to_string()),
                _ => None,
            });
            (
                alternate.title.to_string(),
                alternate.shortcut.clone(),
                runs,
            )
        })
        .collect();
    let ids: Vec<String> = state
        .profile_order
        .iter()
        .map(|id| id.to_string())
        .collect();
    assert_eq!(
        alternates,
        [
            (
                "Personal \u{2197}".to_owned(),
                Some("⌃⌥1".to_owned()),
                Some(format!("newWindow:{}", ids[0])),
            ),
            (
                "Work \u{2197}".to_owned(),
                Some("⌃⌥2".to_owned()),
                Some(format!("newWindow:{}", ids[1])),
            ),
        ]
    );
    let little = crate::popovers::menu_items::profile_switch_items(&state, &window, false);
    assert!(
        little
            .iter()
            .all(|entry| matches!(entry, MenuEntry::Item(item) if item.alternate.is_none())),
        "Little Lucius's profile menu has no new-window alternates, as before"
    );
}

#[gpui::test]
fn sleep_other_and_selected_tabs_target_live_background_tabs(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let active = browser.active();
    let other_a = browser.new_tab(cx, "https://example.org/a");
    let other_b = browser.new_tab(cx, "https://example.net/b");
    let pinned = browser.new_tab(cx, "https://example.com/pin");
    browser.set_pin(cx, &pinned, Some(TabPin::Row));
    browser.activate_tab(cx, &active);
    for (idx, tab) in [&active, &other_a, &other_b, &pinned].iter().enumerate() {
        browser.update_page(
            cx,
            tab,
            ardia_state::PageUpdate {
                engine_tab_id: Some(Some(format!("engine-{idx}"))),
                ..Default::default()
            },
        );
    }

    let sleep_targets = |entries: &[MenuEntry], title: &str| -> (bool, Vec<TabId>, bool) {
        let Some(MenuEntry::Item(item)) = find(entries, &[title]) else {
            panic!("{title} missing");
        };
        let targets = item
            .msgs
            .iter()
            .find_map(|msg| match msg {
                Msg::SleepFromMenu(tabs) => Some(tabs.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let clears = item.msgs.iter().any(|msg| {
            matches!(
                msg,
                Msg::Store(Action::SelectTabs { tabs, .. }) if tabs.is_empty()
            )
        });
        (item.enabled, targets, clears)
    };

    let state = browser.state();
    let window = window_of(&browser, &state);
    let single = tab_or_selection(&state, &window, &active);
    let (enabled, targets, _) = sleep_targets(&single, "Sleep Other Tabs");
    assert!(enabled);
    assert_eq!(targets, vec![other_a.clone(), other_b.clone()]);

    let selected = vec![active.clone(), other_a.clone(), pinned.clone()];
    let multi = multi_tab_menu(&state, &window, &selected);
    let (sel_enabled, sel_targets, sel_clears) = sleep_targets(&multi, "Sleep Selected Tabs");
    assert!(sel_enabled);
    assert!(sel_clears);
    assert_eq!(sel_targets, vec![other_a.clone(), pinned.clone()]);

    let (other_enabled, other_targets, other_clears) = sleep_targets(&multi, "Sleep Other Tabs");
    assert!(other_enabled);
    assert!(other_clears);
    assert_eq!(other_targets, vec![other_b.clone()]);

    browser.sleep_tabs(cx, vec![other_a, other_b, pinned]);
    let state = browser.state();
    let window = window_of(&browser, &state);
    assert!(
        !sleep_targets(
            &tab_or_selection(&state, &window, &active),
            "Sleep Other Tabs"
        )
        .0
    );
    let multi = multi_tab_menu(&state, &window, &selected);
    assert!(!sleep_targets(&multi, "Sleep Selected Tabs").0);
    assert!(!sleep_targets(&multi, "Sleep Other Tabs").0);
}

#[gpui::test]
fn close_tabs_from_a_site_closes_that_sites_open_tabs_and_keeps_its_pins(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let first = browser.new_tab(cx, "https://www.github.com/a");
    let second = browser.new_tab(cx, "https://github.com/b");
    let other = browser.new_tab(cx, "https://news.ycombinator.com/");
    let pinned = browser.new_tab(cx, "https://github.com/pinned");
    browser.act(
        cx,
        Action::SetPin {
            tab: pinned.clone(),
            pin: Some(TabPin::Row),
        },
    );
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &first);
    let closing = submenu_titles(&entries, &["Close Tabs"]);
    assert_eq!(
        closing.last().map(String::as_str),
        Some("Close Tabs from github.com")
    );
    let Some(MenuEntry::Item(item)) = find(&entries, &["Close Tabs", "Close Tabs from github.com"])
    else {
        panic!("no same-site item in {closing:?}");
    };
    let Some(Msg::Store(close)) = item.msgs.first().cloned() else {
        panic!("the item closes through the store: {:?}", item.msgs);
    };
    let lone = tab_or_selection(&state, &window_of(&browser, &state), &other);
    assert!(
        !submenu_titles(&lone, &["Close Tabs"])
            .iter()
            .any(|title| title.starts_with("Close Tabs from")),
        "a site with one open tab offers nothing extra"
    );
    browser.act(cx, close);
    let state = browser.state();
    assert!(state.tab(first.as_str()).is_none());
    assert!(state.tab(second.as_str()).is_none());
    assert!(state.tab(other.as_str()).is_some());
    assert!(state.tab(pinned.as_str()).is_some());
}

#[gpui::test]
fn mute_other_tabs_silences_every_other_tab_playing_sound(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let here = browser.active();
    let music = browser.new_tab(cx, "https://music.example/");
    let video = browser.new_tab(cx, "https://video.example/");
    let quiet = browser.new_tab(cx, "https://quiet.example/");
    let offered = |browser: &Browser| {
        tab_titles(browser, &here)
            .iter()
            .any(|title| title == "Mute Other Tabs")
    };
    assert!(!offered(&browser), "nothing else is playing");
    for tab in [&here, &music, &video] {
        super::tab_speaker::audible(&browser, cx, tab);
    }
    assert!(offered(&browser));
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &here);
    let Some(MenuEntry::Item(item)) = find(&entries, &["Mute Other Tabs"]) else {
        panic!("no Mute Other Tabs item");
    };
    let Some(Msg::Stores(actions)) = item.msgs.first().cloned() else {
        panic!("the item mutes through the store: {:?}", item.msgs);
    };
    for action in actions {
        browser.act(cx, action);
    }
    let state = browser.state();
    let muted = |tab: &TabId| state.tab(tab.as_str()).is_some_and(|t| t.muted);
    assert!(muted(&music) && muted(&video));
    assert!(!muted(&here) && !muted(&quiet));
    assert!(!offered(&browser), "once they are muted the item goes away");
}

#[gpui::test]
fn the_qr_code_item_opens_the_page_code_for_its_own_tab(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://ardia.dev/");
    browser.act(cx, Action::ActivateTab { tab: first });
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &second);
    let Some(MenuEntry::Item(item)) = find(&entries, &["QR Code…"]) else {
        panic!("no QR Code item");
    };
    for msg in item.msgs.clone() {
        super::support::send_msg(&browser, cx, msg);
    }
    let state = browser.state();
    let window = window_of(&browser, &state);
    assert_eq!(window.active_tab(), Some(&second));
    assert_eq!(
        window.chrome.popover,
        Some(ardia_state::windows::Popover::Custom(
            crate::site::render::QR_CODE_POPOVER.to_owned()
        ))
    );
    let blank = browser.new_tab(cx, "ardia://settings");
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &blank);
    assert!(find(&entries, &["QR Code…"]).is_none());
}

#[gpui::test]
fn holding_option_turns_duplicate_into_an_incognito_copy(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.new_tab(cx, "https://ardia.dev/docs");
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &tab);
    let Some(MenuEntry::Item(item)) = find(&entries, &["Duplicate"]) else {
        panic!("no Duplicate item");
    };
    let alternate = item.alternate.as_deref().expect("an option-key alternate");
    assert_eq!(alternate.title.as_ref(), "Duplicate in Incognito Window");
    let Some(Msg::Store(open)) = alternate.msgs.first().cloned() else {
        panic!("the copy opens through the store: {:?}", alternate.msgs);
    };
    let windows = browser.state().windows.len();
    browser.act(cx, open);
    let state = browser.state();
    assert_eq!(state.windows.len(), windows + 1);
    let copy = state
        .windows
        .values()
        .find(|window| window.kind == ardia_state::windows::WindowKind::Incognito)
        .expect("an incognito window opened");
    let shown = copy
        .active_tab()
        .and_then(|id| state.tab(id.as_str()))
        .map(|tab| tab.url.clone());
    assert_eq!(shown.as_deref(), Some("https://ardia.dev/docs"));
}

#[gpui::test]
fn copy_links_of_open_tabs_copies_every_unpinned_tab_once(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let first = browser.active();
    browser.new_tab(cx, "https://ardia.dev/one");
    let pinned = browser.new_tab(cx, "https://ardia.dev/pinned");
    browser.act(
        cx,
        Action::SetPin {
            tab: pinned,
            pin: Some(TabPin::Row),
        },
    );
    super::support::send_msg(&browser, cx, Msg::command("copyOpenTabLinks"));
    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("links were copied");
    let state = browser.state();
    let url = |tab: &TabId| state.tab(tab.as_str()).map(|t| t.url.clone()).unwrap();
    let lines: Vec<&str> = copied.lines().collect();
    assert!(lines.contains(&url(&first).as_str()), "{copied}");
    assert!(lines.contains(&"https://ardia.dev/one"), "{copied}");
    assert!(!copied.contains("pinned"), "{copied}");
    assert_eq!(lines.len(), 2, "{copied}");
    super::support::send_msg(&browser, cx, Msg::command("copyOpenTabLinksAsMarkdown"));
    let markdown = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("markdown was copied");
    assert!(
        markdown.lines().all(|line| line.starts_with("- [")),
        "{markdown}"
    );
}

#[gpui::test]
fn tabs_left_alone_for_a_week_are_offered_for_closing(cx: &mut TestAppContext) {
    use crate::popovers::menu_items::{STALE_AFTER_MS, stale_tabs};
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let first = browser.active();
    let old = browser.new_tab(cx, "https://ardia.dev/old");
    let pinned = browser.new_tab(cx, "https://ardia.dev/pinned");
    browser.act(
        cx,
        Action::SetPin {
            tab: pinned.clone(),
            pin: Some(TabPin::Row),
        },
    );
    browser.act(cx, Action::ActivateTab { tab: first.clone() });
    let state = browser.state();
    let window = window_of(&browser, &state);
    let seen = state
        .tab(old.as_str())
        .map(|tab| tab.last_active_at)
        .expect("the tab has been seen");
    assert!(!stale_tabs(&state, &window, seen + STALE_AFTER_MS - 1).contains(&old));
    assert!(stale_tabs(&state, &window, seen + STALE_AFTER_MS).contains(&old));
    let much_later = stale_tabs(&state, &window, seen + 10 * STALE_AFTER_MS);
    assert!(
        !much_later.contains(&first),
        "the tab in front is never stale"
    );
    assert!(!much_later.contains(&pinned), "pinned tabs stay");
}

#[gpui::test]
fn snoozing_a_tab_closes_it_until_the_sidebar_menu_brings_it_back(cx: &mut TestAppContext) {
    use crate::popovers::snooze_menu::{snooze_entry_at, snoozed_entry_at};
    use chrono::TimeZone;
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let later = browser.new_tab(cx, "https://ardia.dev/later");
    let morning = chrono::FixedOffset::east_opt(0)
        .and_then(|zone| zone.with_ymd_and_hms(2026, 12, 16, 9, 30, 0).single())
        .expect("a Wednesday morning");
    let state = browser.state();
    let tab = state.tab(later.as_str()).expect("the tab").clone();
    let snooze = snooze_entry_at(&state, &[tab.as_ref()], &morning).expect("a Snooze menu");
    let snooze = vec![snooze];
    assert_eq!(
        submenu_titles(&snooze, &["Snooze"]),
        [
            "In 3 Hours",
            "This Evening at 6 PM",
            "Tomorrow at 8 AM",
            "Saturday at 8 AM",
            "Next Monday at 8 AM"
        ]
    );
    let Some(MenuEntry::Item(tomorrow)) = find(&snooze, &["Snooze", "Tomorrow at 8 AM"]) else {
        panic!("no Tomorrow item");
    };
    for msg in tomorrow.msgs.clone() {
        super::support::send_msg(&browser, cx, msg);
    }
    let state = browser.state();
    assert!(state.tab(later.as_str()).is_none(), "the tab closed");
    assert_eq!(state.settings.snoozed_tabs.len(), 1);
    let window = window_of(&browser, &state);
    assert!(titles(&sidebar_menu(&state, &window)).contains(&"Snoozed Tabs".to_owned()));
    let snoozed = vec![snoozed_entry_at(&state, &morning).expect("a Snoozed Tabs menu")];
    let rows = submenu_titles(&snoozed, &["Snoozed Tabs"]);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[0].ends_with(" · Tomorrow 8 AM"), "{rows:?}");
    assert_eq!(rows[1..], ["-", "Open All Now"]);
    let Some(MenuEntry::Item(row)) = find(&snoozed, &["Snoozed Tabs", rows[0].as_str()]) else {
        panic!("no snoozed row");
    };
    for msg in row.msgs.clone() {
        super::support::send_msg(&browser, cx, msg);
    }
    let state = browser.state();
    assert!(state.settings.snoozed_tabs.is_empty());
    assert!(
        state
            .tabs
            .values()
            .any(|tab| tab.url == "https://ardia.dev/later")
    );
    assert!(!titles(&sidebar_menu(&state, &window)).contains(&"Snoozed Tabs".to_owned()));
}

#[gpui::test]
fn auto_reload_saves_the_chosen_interval_and_shows_it_on_the_hover_card(cx: &mut TestAppContext) {
    use crate::popovers::auto_reload_menu::TITLE;
    use crate::sidebar::hover_card::caption_line;
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let status = browser.new_tab(cx, "https://status.example/");
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &status);
    assert_eq!(
        submenu_titles(&entries, &[TITLE]),
        [
            "Off",
            "-",
            "Every Minute",
            "Every 5 Minutes",
            "Every 15 Minutes",
            "Every 30 Minutes",
            "Every Hour"
        ]
    );
    let Some(MenuEntry::Item(five)) = find(&entries, &[TITLE, "Every 5 Minutes"]) else {
        panic!("no five minute choice");
    };
    for msg in five.msgs.clone() {
        super::support::send_msg(&browser, cx, msg);
    }
    let state = browser.state();
    assert_eq!(ardia_state::auto_reload::minutes(&state, &status), Some(5));
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &status);
    match find(&entries, &[TITLE, "Every 5 Minutes"]) {
        Some(MenuEntry::Item(item)) => assert!(item.checked),
        other => panic!("{other:?}"),
    }
    match find(&entries, &[TITLE, "Off"]) {
        Some(MenuEntry::Item(item)) => assert!(!item.checked),
        other => panic!("{other:?}"),
    }
    let tab = state.tab(status.as_str()).expect("the tab").clone();
    assert_eq!(
        caption_line(&state, &tab, true, tab.last_active_at).as_deref(),
        Some("Reloads every 5 minutes")
    );
    let Some(MenuEntry::Item(off)) = find(&entries, &[TITLE, "Off"]) else {
        panic!("no Off choice");
    };
    for msg in off.msgs.clone() {
        super::support::send_msg(&browser, cx, msg);
    }
    assert_eq!(
        ardia_state::auto_reload::minutes(&browser.state(), &status),
        None
    );
    let settings_page = browser.new_tab(cx, "ardia://settings");
    let state = browser.state();
    let entries = tab_or_selection(&state, &window_of(&browser, &state), &settings_page);
    assert!(find(&entries, &[TITLE]).is_none());
}

#[gpui::test]
fn go_to_tab_playing_sound_jumps_to_the_tab_making_noise(cx: &mut TestAppContext) {
    use crate::window::commands::NO_PLAYING_TAB;
    let browser = Browser::open(cx);
    remove_default_containers(&browser, cx);
    let music = browser.new_tab(cx, "https://music.example/");
    let reading = browser.new_tab(cx, "https://reading.example/");
    let run = |cx: &mut TestAppContext| {
        browser
            .handle
            .update(cx, |view, window, cx| {
                view.handle(Msg::command("goToPlayingTab"), window, cx);
            })
            .expect("the command runs");
        cx.run_until_parked();
    };
    run(cx);
    assert_eq!(browser.active(), reading, "nothing plays, so nothing moves");
    let state = browser.state();
    let window = window_of(&browser, &state);
    assert!(
        window
            .chrome
            .toasts
            .iter()
            .any(|toast| toast.message == NO_PLAYING_TAB)
    );
    browser.act(
        cx,
        Action::UpdatePage {
            tab: music.clone(),
            update: ardia_state::actions::PageUpdate {
                audible: Some(true),
                ..Default::default()
            },
        },
    );
    run(cx);
    assert_eq!(browser.active(), music);
}

fn drawn_and_named_glyphs(
    entries: &[MenuEntry],
    out: &mut Vec<(String, Option<Icon>, Option<Icon>)>,
) {
    for entry in entries {
        match entry {
            MenuEntry::Item(item) => {
                if let Some(symbol) = &item.symbol {
                    out.push((symbol.to_string(), item.icon, fallback_icon(symbol)));
                }
            }
            MenuEntry::Submenu(sub) => {
                if let Some(symbol) = &sub.symbol {
                    out.push((symbol.to_string(), sub.icon, fallback_icon(symbol)));
                }
                drawn_and_named_glyphs(&sub.children, out);
            }
            _ => {}
        }
    }
}

#[test]
fn new_tab_and_new_group_symbols_draw_their_own_bundled_glyph() {
    for name in ["plus.app", "folder.badge.plus"] {
        assert!(SIDEBAR_SYMBOLS.iter().any(|(_, symbol)| *symbol == name));
        assert_draws_own_bundled_glyph(name);
    }
}

#[gpui::test]
fn off_macos_menu_rows_draw_the_bundled_glyph_their_symbol_names(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://example.org/b");
    browser.create_group(cx, vec![first.clone()], "Work");
    let state = browser.state();
    let window = window_of(&browser, &state);
    let group: GroupId = state.group_of(first.as_str()).expect("grouped").id.clone();
    let mut rows = Vec::new();
    drawn_and_named_glyphs(
        &with_symbols(sidebar_menu(&state, &window), SIDEBAR_SYMBOLS),
        &mut rows,
    );
    drawn_and_named_glyphs(
        &with_symbols(group_menu(&state, &window, &group, false), GROUP_SYMBOLS),
        &mut rows,
    );
    drawn_and_named_glyphs(&tab_or_selection(&state, &window, &first), &mut rows);
    drawn_and_named_glyphs(&tab_or_selection(&state, &window, &second), &mut rows);
    browser.select_tabs(cx, vec![first, second.clone()]);
    let state = browser.state();
    drawn_and_named_glyphs(
        &tab_or_selection(&state, &window_of(&browser, &state), &second),
        &mut rows,
    );
    for symbol in ["plus.app", "folder.badge.plus"] {
        assert!(
            rows.iter().any(|(name, _, _)| name == symbol),
            "no menu row names {symbol}"
        );
    }
    let mismatched: Vec<_> = rows
        .into_iter()
        .filter(|(_, drawn, named)| named.is_some() && drawn != named)
        .collect();
    assert!(mismatched.is_empty(), "{mismatched:?}");
}

#[gpui::test]
fn show_profiles_menu_opens_under_the_profile_button(cx: &mut TestAppContext) {
    for (side, layout) in [("left", "sidebar"), ("right", "sidebar"), ("left", "top")] {
        let browser = Browser::open_with(cx, |host| {
            crate::UiHost::dispatch(
                host,
                Action::CreateProfile {
                    name: "Markets".into(),
                    color: None,
                    icon: None,
                },
            );
        });
        browser.patch(
            cx,
            ardia_state::settings::SettingsPatch::new()
                .set("sidebarSide", side)
                .set("tabLayout", layout),
        );
        browser.redraw(cx);
        let button = browser.drawn(cx, "profile-indicator");
        browser.run(cx, "openProfileMenu");
        browser.redraw(cx);
        let menu = browser.drawn(cx, "context-menu");
        let case = format!("{side} sidebar, {layout} tabs");
        assert!(
            menu.top() >= button.bottom() && menu.top() <= button.bottom() + px(8.),
            "{case}: the menu {menu:?} hangs just below the profile button {button:?}"
        );
        assert!(
            menu.left() < button.right() && menu.right() > button.left(),
            "{case}: the menu {menu:?} sits under the profile button {button:?}"
        );
    }
}
