use super::*;

pub(super) fn film_rapid_closes_landing_on_the_next_row() {
    let mut tabs: Vec<TabId> = Vec::new();
    let mut shot = Shot::open(|host, window| tabs = titled_tabs(host, window, 4));
    let mut rows: Vec<(f32, TabId)> = tabs
        .iter()
        .map(|tab| {
            let row = bounds_of(&mut shot, &format!("tab-row:{}", tab.as_str()));
            (f32::from(row.top()), tab.clone())
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = rows[0].1.clone();
    let second = rows[1].1.clone();
    let name = "rapid-close-rename";
    let row = bounds_of(&mut shot, &format!("tab-row:{}", first.as_str()));
    shot.pointer(row.center());
    let close = bounds_of(&mut shot, "row-close");
    shot.film_frame(name, 0, 560, 360);
    click(&mut shot, close.center(), 1);
    shot.settle();
    shot.film_frame(name, 1, 560, 360);
    let beside = Point::new(close.left() - gpui::px(3.), close.center().y);
    click(&mut shot, beside, 2);
    shot.settle();
    shot.film_frame(name, 2, 560, 360);
    let renaming = shot
        .cx
        .update_window(shot.handle, |_, window, _| {
            window.debug_bounds("rename-input").is_some()
        })
        .expect("the window is open");
    let state = shot.host.store().snapshot();
    eprintln!(
        "{name}: closed {} renaming {renaming} second active {}",
        state.tab(first.as_str()).is_none(),
        state
            .window(shot.window.as_str())
            .and_then(|w| w.active_tab().cloned())
            .is_some_and(|active| active == second)
    );
}

pub(super) fn shoot_the_sidebar_edge_double_clicked_under_a_theme_width() {
    let mut problems = Vec::new();
    let look = ardia_theme::theme_look::parse_look(
        "wide.json",
        serde_json::json!({"metrics": {"sidebarWidth": 236}})
            .as_object()
            .expect("an object"),
        &mut problems,
    );
    assert!(problems.is_empty(), "{problems:?}");
    ardia_theme::theme_look::set_active_look(look);
    let mut shot = Shot::open(|host, window| {
        titled_tabs(host, window, 5);
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new().set("sidebarWidth", 320.0),
            from_sync: false,
        });
    });
    let name = "sidebar-theme-width-reset";
    shot.film_frame(name, 0, 560, 360);
    let edge = bounds_of(&mut shot, "sidebar-resize").center();
    for click_count in 1..=2 {
        mouse(
            &mut shot,
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: edge,
                modifiers: Modifiers::none(),
                click_count,
                first_mouse: false,
            }),
        );
        mouse(
            &mut shot,
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: edge,
                modifiers: Modifiers::none(),
                click_count,
            }),
        );
    }
    shot.settle();
    shot.film_frame(name, 1, 560, 360);
    eprintln!(
        "{name}: sidebarWidth {}",
        shot.host.store().snapshot().settings.sidebar_width
    );
    ardia_theme::theme_look::set_active_look(None);
}

pub(super) fn shoot_the_selected_row_resting_and_lifted_in_dark_green() {
    let mut tabs: Vec<TabId> = Vec::new();
    let mut shot = Shot::open(|host, window| {
        tabs = titled_tabs(host, window, 7);
        let profile = host
            .store()
            .snapshot()
            .window(window.as_str())
            .map(|w| w.profile_id.clone())
            .expect("the window's profile");
        host.dispatch(Action::UpdateProfile {
            profile,
            patch: ardia_state::ProfilePatch {
                color: Some(ardia_theme::ProfileColor::Green),
                ..Default::default()
            },
        });
    });
    shot.act(Action::ActivateTab {
        tab: tabs[3].clone(),
    });
    shot.film_frame("selected-row-dark-green", 0, 200, 420);
    let from = row_centre(&mut shot, tabs[3].as_str());
    let steps = vec![
        Step::Down(from),
        Step::Move(nudge(from, 0.0, 4.0)),
        Step::Move(nudge(from, 0.0, 8.0)),
        Step::Move(nudge(from, 0.0, 12.0)),
        Step::Wait(24),
    ];
    drive(&mut shot, "lifted-row-dark-green", steps, 200, 420);
    mouse(
        &mut shot,
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: nudge(from, 0.0, 12.0),
            modifiers: Modifiers::none(),
            click_count: 1,
        }),
    );
}

fn grainy_space(host: &MockUiHost, dark: bool) {
    let mode = if dark { "dark" } else { "light" };
    host.dispatch(Action::UpdateSettings {
        patch: SettingsPatch::new()
            .set("appearance", mode)
            .set("spacesFollowAppearance", false),
        from_sync: false,
    });
    let theme: Arc<ardia_theme::ProfileTheme> = Arc::new(
        serde_json::from_value(serde_json::json!({
            "angle": 135, "grain": 1, "intensity": 1, "mode": mode, "texture": "grain", "translucency": 0,
            "stops": [
                {"color": {"a": 1, "r": 0.48, "g": 0.25, "b": 0.86}, "x": 0.2, "y": 0.2},
                {"color": {"a": 1, "r": 0.96, "g": 0.55, "b": 0.24}, "x": 0.8, "y": 0.8}
            ]
        }))
        .expect("a profile theme"),
    );
    let profiles: Vec<_> = host.store().snapshot().profile_order.to_vec();
    for profile in profiles {
        host.dispatch(Action::UpdateProfile {
            profile,
            patch: ardia_state::ProfilePatch {
                theme: Some(Some(Arc::clone(&theme))),
                ..Default::default()
            },
        });
    }
}

pub(super) fn shoot_the_sidebar_grain_without_native_materials() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut shot = Shot::open(|host, window| {
            grainy_space(host, dark);
            titled_tabs(host, window, 5);
        });
        shot.film_frame(&format!("docked-sidebar-grain-{mode}"), 0, 360, 460);
        let window = shot.window.clone();
        shot.act(Action::ToggleSidebar { window });
        shot.pointer(Point {
            x: Pixels::from(300.0),
            y: Pixels::from(300.0),
        });
        shot.pointer(Point {
            x: Pixels::from(1.0),
            y: Pixels::from(300.0),
        });
        shot.settle();
        shot.film_frame(&format!("peek-sidebar-grain-{mode}"), 0, 360, 460);
    }
}

pub(super) fn shoot_the_sidebar_media_card() {
    for dark in [false, true] {
        for muted in [false, true] {
            let mode = if dark { "dark" } else { "light" };
            let state = if muted { "muted" } else { "playing" };
            let mut shot = Shot::open(|host, window| {
                host.dispatch(Action::UpdateSettings {
                    patch: SettingsPatch::new().set("appearance", mode),
                    from_sync: false,
                });
                let first = host
                    .store()
                    .snapshot()
                    .active_tab(window.as_str())
                    .map(|t| t.id.clone())
                    .expect("the first tab");
                let tab = host
                    .store()
                    .dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab {
                            url: Some("https://music.example/album".into()),
                            ..NewTab::default()
                        },
                    })
                    .expect("a new tab")
                    .tab
                    .expect("its id");
                let report = ardia_ui::media::session::NowPlaying::sanitized(&serde_json::json!({
                    "title": "Northern Lights",
                    "artist": "The Quiet Hours",
                    "playbackState": "playing",
                    "position": 72.0,
                    "duration": 241.0,
                    "playbackRate": 1.0,
                    "timestamp": ardia_ui::media::mini_player::now_ms(),
                    "actions": ["play", "pause", "nexttrack", "previoustrack"],
                    "controllable": true,
                    "volume": 0.6,
                }));
                host.set_now_playing(&tab, report, ardia_ui::media::mini_player::now_ms());
                if muted {
                    host.dispatch(Action::SetMuted { tab, muted: true });
                }
                host.dispatch(Action::ActivateTab { tab: first });
            });
            shot.settle();
            let card = bounds_of(&mut shot, "sidebar-player");
            shot.pointer(card.center());
            save_around(
                &mut shot,
                &format!("sidebar-media-card-{mode}-{state}"),
                &["sidebar-player-group"],
            );
        }
    }
}

struct HiddenFieldLook;

impl HiddenFieldLook {
    fn wear() -> Self {
        let doc = serde_json::json!({"layout": {"hide": ["addressField"]}});
        let mut problems = Vec::new();
        let look = ardia_theme::theme_look::parse_look(
            "hidden-field.json",
            doc.as_object().expect("an object"),
            &mut problems,
        );
        assert!(problems.is_empty(), "{problems:?}");
        ardia_theme::theme_look::set_thread_look(
            ardia_theme::theme_look::ThreadLook::from_override(look),
        );
        HiddenFieldLook
    }
}

impl Drop for HiddenFieldLook {
    fn drop(&mut self) {
        ardia_theme::theme_look::set_thread_look(ardia_theme::theme_look::ThreadLook::Inherit);
    }
}

pub(super) fn film_the_selected_row_pill_through_a_held_space_swipe() {
    let mut selected = None;
    let mut shot = Shot::open(|host, window| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("addressBar", "sidebar")
                .set("appearance", "dark"),
            from_sync: false,
        });
        let open = |url: &str| {
            host.store()
                .dispatch(Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: Some(url.into()),
                        ..NewTab::default()
                    },
                })
                .expect("a new tab")
                .tab
                .expect("a tab")
        };
        for url in [
            "https://mail.test/",
            "https://x.test/",
            "https://music.test/",
        ] {
            host.dispatch(Action::SetPin {
                tab: open(url),
                pin: Some(ardia_state::model::TabPin::TILE),
            });
        }
        let video = open("https://video.test/");
        host.dispatch(Action::SetPin {
            tab: video.clone(),
            pin: Some(ardia_state::model::TabPin::Row),
        });
        let home = host
            .store()
            .snapshot()
            .window(window.as_str())
            .expect("the window")
            .profile_id
            .clone();
        host.dispatch(Action::UpdateProfile {
            profile: home.clone(),
            patch: ardia_state::ProfilePatch {
                pinned_collapsed: Some(true),
                ..ardia_state::ProfilePatch::default()
            },
        });
        host.dispatch(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        });
        host.dispatch(Action::SwitchProfile {
            window: window.clone(),
            profile: home,
        });
        host.dispatch(Action::ActivateTab { tab: video.clone() });
        selected = Some(video);
    });
    let selected = selected.expect("the selected tab");
    let at = Point {
        x: Pixels::from(110.0),
        y: Pixels::from(300.0),
    };
    let swipe = |dx: f32, phase| {
        PlatformInput::Scroll(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(Point {
                x: Pixels::from(dx),
                y: Pixels::from(0.0),
            }),
            gesture_phase: phase,
            ..Default::default()
        })
    };
    let frame = std::time::Duration::from_micros(16_667);
    ardia_ui::sidebar::motion_clock::step_by_hand();
    mouse(&mut shot, swipe(0.0, gpui::ScrollPhase::Began));
    for n in 0..36 {
        if n < 6 {
            mouse(&mut shot, swipe(-12.0, gpui::ScrollPhase::Changed));
        }
        shot.host.dispatch(Action::UpdatePage {
            tab: selected.clone(),
            update: ardia_state::actions::PageUpdate {
                title: Some(format!("({n}) Video")),
                ..Default::default()
            },
        });
        ardia_ui::sidebar::motion_clock::advance(frame);
        shot.film_frame("selected-pill-swipe", n, 300, 260);
    }
    ardia_ui::sidebar::motion_clock::run_freely();
}

pub(super) fn shoot_a_scrolled_arc_sidebar_with_its_field_hidden() {
    for (name, minimalism) in [
        ("arc-scrolled-minimalism", true),
        ("arc-scrolled-theme-hidden-field", false),
    ] {
        let _look = (!minimalism).then(HiddenFieldLook::wear);
        let mut shot = Shot::open(|host, window| {
            titled_tabs(host, window, 40);
            let patch = if minimalism {
                SettingsPatch::new().set("minimalismMode", true)
            } else {
                SettingsPatch::new().set("addressBar", "sidebar")
            };
            host.dispatch(Action::UpdateSettings {
                patch,
                from_sync: false,
            });
        });
        shot.cx
            .update_window(shot.handle, |_, window, cx| {
                window.dispatch_event(
                    PlatformInput::Scroll(gpui::ScrollEvent {
                        position: Point {
                            x: Pixels::from(110.0),
                            y: Pixels::from(400.0),
                        },
                        delta: gpui::ScrollDelta::Pixels(Point {
                            x: Pixels::from(0.0),
                            y: Pixels::from(-240.0),
                        }),
                        ..Default::default()
                    }),
                    cx,
                );
            })
            .expect("the window is open");
        shot.settle();
        shot.film_frame(name, 0, 300, 200);
    }
}

pub(super) fn shoot_the_sidebar_field_revealing_a_path() {
    for appearance in ["light", "dark"] {
        let mut shot = Shot::open(|host, _| {
            host.dispatch(Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("addressBar", "sidebar")
                    .set("appearance", appearance),
                from_sync: false,
            });
        });
        let field = bounds_of(&mut shot, "arc-address");
        shot.pointer(field.center());
        bounds_of(&mut shot, "url-trail-shown");
        let bottom = f32::from(field.bottom()) + 8.0;
        shot.film_frame(
            &format!("sidebar-field-path-{appearance}"),
            0,
            300,
            bottom as u32,
        );
    }
}

pub(super) const ARC_THEME: &str = r##"{
  "light": {
    "textTab": "#0C0A3C",
    "tabSelectedText": "#0C0A3C",
    "tabSelected": "#F3F3F5",
    "tabHover": "rgba(0,0,0,0.05)",
    "pinnedRestingStroke": "rgba(0,0,0,0)",
    "tabSelectedBorder": ["rgba(255,255,255,0)", "rgba(0,0,0,0)"],
    "tabSelectedShadow": "rgba(0,0,0,0.22)",
    "tabSelectedShadowRadius": 1,
    "icon": "rgba(0,0,0,0.64)",
    "iconDisabled": "rgba(0,0,0,0.27)"
  },
  "metrics": { "rowHeight": 36, "rowGap": 5, "sidebarWidth": 228 },
  "layout": { "show": ["spaceName", "arcFolders", "arcCommandBar", "arcFieldButtons", "arcRows", "arcToolbar", "arcToast", "plainPanels", "arcSplit", "arcMenus"] }
}"##;

fn arc_tab(host: &MockUiHost, window: &WindowId, url: &str, title: &str) -> TabId {
    let tab = host
        .store()
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                ..NewTab::default()
            },
        })
        .expect("a new tab")
        .tab
        .expect("a tab id");
    host.dispatch(Action::UpdatePage {
        tab: tab.clone(),
        update: ardia_state::actions::PageUpdate {
            title: Some(title.into()),
            ..Default::default()
        },
    });
    tab
}

pub(super) fn arc_tabs(host: &MockUiHost, window: &WindowId) -> (TabId, TabId) {
    let gmail = arc_tab(host, window, "https://mail.google.com/", "Gmail");
    let models = arc_tab(
        host,
        window,
        "https://models.example/",
        "Compare AI Models: Pricing and Benchmarks",
    );
    let notes = arc_tab(host, window, "https://notes.example/", "Notes");
    arc_tab(host, window, "https://timeout.example/", "Timeout");
    let google = arc_tab(host, window, "https://www.google.com/", "Google");
    host.dispatch(Action::PinTabs {
        tabs: vec![gmail.clone(), models],
        pin: Some(ardia_state::model::TabPin::Row),
    });
    host.dispatch(Action::GroupTabs {
        tabs: vec![notes.clone()],
        name: "random".into(),
        pinned: true,
    });
    let group = host
        .store()
        .snapshot()
        .group_of(notes.as_str())
        .map(|g| g.id.clone());
    if let Some(group) = group {
        host.dispatch(Action::UpdateGroup {
            group,
            patch: ardia_state::actions::GroupPatch {
                collapsed: Some(true),
                ..Default::default()
            },
        });
    }
    host.dispatch(Action::ActivateTab {
        tab: google.clone(),
    });
    (gmail, google)
}

pub(super) fn arc_space(host: &MockUiHost) {
    let theme: Arc<ardia_theme::ProfileTheme> = Arc::new(
        serde_json::from_value(serde_json::json!({
            "angle": 132, "grain": 0, "intensity": 1, "mode": "light", "texture": "grain", "translucency": 0,
            "stops": [
                {"color": {"a": 1, "r": 0.8741, "g": 0.8721, "b": 0.9871}, "x": 0.35, "y": 0.3},
                {"color": {"a": 1, "r": 0.993, "g": 0.9253, "b": 0.9313}, "x": 0.65, "y": 0.7}
            ]
        }))
        .expect("a profile theme"),
    );
    let profiles: Vec<_> = host.store().snapshot().profile_order.to_vec();
    for profile in profiles {
        host.dispatch(Action::UpdateProfile {
            profile,
            patch: ardia_state::ProfilePatch {
                name: Some("Space 1".into()),
                color: Some(ardia_theme::ProfileColor::Purple),
                theme: Some(Some(Arc::clone(&theme))),
                ..Default::default()
            },
        });
    }
}

fn rest(shot: &mut Shot) {
    for _ in 0..40 {
        ardia_ui::sidebar::motion_clock::advance(FRAME);
        shot.settle();
    }
}

pub(super) fn shoot_the_arc_peek() {
    let parsed = ardia_theme::theme_file::parse_theme_file("arc.json", ARC_THEME);
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    ardia_theme::theme_file::set_base_theme(parsed.roles.clone());
    ardia_theme::theme_look::set_active_look(parsed.look);
    let mut tabs = None;
    let mut shot = Shot::open(|host, window| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("appearance", "light")
                .set("spacesFollowAppearance", false)
                .set("addressBar", "sidebar")
                .set("pageFrame", 0)
                .set("sidebarWidth", 228)
                .set("showTabMenuButton", false)
                .set("newTabButtonPosition", "top")
                .set("showTabHoverMenu", false)
                .set(
                    "commandBarStart",
                    serde_json::json!({ "openTabs": { "limit": 5 } }),
                ),
            from_sync: false,
        });
        arc_space(host);
        tabs = Some(arc_tabs(host, window));
    });
    let (gmail, google) = tabs.expect("the tabs open");
    shot.cx
        .update_window(shot.handle, |_, window, _| window.toggle_fullscreen())
        .expect("the window goes full screen");
    shot.settle();
    shot.settle();
    shot.film_frame("arc-docked", 0, 360, 600);
    let space = bounds_of(&mut shot, "space-row");
    hover_and_rest(&mut shot, space.center());
    shot.film_frame("arc-space-hover", 0, 360, 600);
    shot.act(Action::ActivateTab { tab: gmail });
    shot.settle();
    shot.film_frame("arc-pinned-active", 0, 360, 600);
    shot.act(Action::ActivateTab { tab: google });
    let window = shot.window.clone();
    shot.act(Action::ToggleSidebar { window });
    shot.pointer(Point {
        x: Pixels::from(600.0),
        y: Pixels::from(300.0),
    });
    shot.pointer(Point {
        x: Pixels::from(1.0),
        y: Pixels::from(300.0),
    });
    shot.cx
        .advance_clock(ardia_ui::sidebar::edge_peek::ARC_EDGE_DWELL);
    shot.settle();
    shot.settle();
    shot.film_frame("arc-peek", 0, 360, 2000);
    hover_and_rest(
        &mut shot,
        Point {
            x: Pixels::from(120.0),
            y: Pixels::from(335.0),
        },
    );
    shot.film_frame("arc-hover", 0, 360, 2000);
    shot.cx
        .update_window(shot.handle, |_, window, _| {
            window.resize(gpui::size(Pixels::from(1512.0), Pixels::from(949.0)))
        })
        .expect("the window resizes");
    shot.pointer(Point {
        x: Pixels::from(900.0),
        y: Pixels::from(700.0),
    });
    shot.settle();
    shot.act(Action::SetCommandBar {
        window: shot.window.clone(),
        state: ardia_state::windows::CommandBarState {
            open: true,
            initial_text: String::new(),
            new_tab: Some(ardia_state::windows::NewTabTarget::List),
            placement: ardia_state::windows::CommandBarPlacementState::Centred,
        },
    });
    for _ in 0..40 {
        ardia_ui::sidebar::motion_clock::advance(FRAME);
        shot.settle();
    }
    shot.film_frame("arc-command", 0, 1512, 949);
    let closed = ardia_state::windows::CommandBarState {
        open: false,
        initial_text: String::new(),
        new_tab: None,
        placement: ardia_state::windows::CommandBarPlacementState::Field,
    };
    shot.act(Action::SetCommandBar {
        window: shot.window.clone(),
        state: closed.clone(),
    });
    shot.act(Action::ToggleSidebar {
        window: shot.window.clone(),
    });
    shot.settle();
    let profile = shot.host.store().snapshot().profile_order[0].clone();
    for (url, title, visits) in [
        ("https://x.com/", "Twitter", 4),
        ("https://workspace.google.com/", "WorkSpace", 3),
        ("https://www.youtube.com/", "YouTube", 2),
        ("https://github.com/", "GitHub", 1),
    ] {
        for _ in 0..visits {
            shot.act(Action::RecordVisit {
                profile: profile.clone(),
                url: url.into(),
                title: title.into(),
                favicon: None,
            });
        }
    }
    shot.act(Action::SetCommandBar {
        window: shot.window.clone(),
        state: ardia_state::windows::CommandBarState {
            open: true,
            initial_text: "https://www.google.com/".into(),
            ..closed
        },
    });
    for _ in 0..40 {
        ardia_ui::sidebar::motion_clock::advance(FRAME);
        shot.settle();
    }
    shot.film_frame("arc-dropdown", 0, 900, 600);
    shot.act(Action::SetCommandBar {
        window: shot.window.clone(),
        state: ardia_state::windows::CommandBarState::default(),
    });
    shot.act(Action::PushToast {
        window: shot.window.clone(),
        toast: ardia_ui::popovers::toast::copied(
            "Copied Current URL",
            ardia_ui::sidebar::motion_clock::now_ms(),
        ),
    });
    for n in 0..48 {
        ardia_ui::sidebar::motion_clock::advance(FRAME);
        shot.settle();
        if n % 4 == 3 {
            shot.film_frame("arc-toast", n / 4, 1512, 120);
        }
    }
    shot.act(Action::SetPopover {
        window: shot.window.clone(),
        popover: Some(ardia_state::windows::Popover::Custom(
            ardia_ui::site::render::QR_CODE_POPOVER.to_owned(),
        )),
    });
    for _ in 0..40 {
        ardia_ui::sidebar::motion_clock::advance(FRAME);
        shot.settle();
    }
    shot.film_frame("arc-qr", 0, 900, 700);
    shot.act(Action::SetPopover {
        window: shot.window.clone(),
        popover: None,
    });
    let (left, right) = {
        let state = shot.host.store().snapshot();
        let on = |url: &str| {
            state
                .tabs
                .values()
                .find(|tab| tab.url == url)
                .map(|tab| tab.id.clone())
                .expect("the tab is open")
        };
        (
            on("https://www.google.com/"),
            on("https://timeout.example/"),
        )
    };
    shot.act(Action::UpdatePage {
        tab: right.clone(),
        update: ardia_state::actions::PageUpdate {
            theme_color: Some(Some(ardia_theme::color::RgbaColor::hex(0x255897))),
            ..Default::default()
        },
    });
    shot.act(Action::SplitTabs {
        tabs: vec![left.clone(), right],
        orientation: ardia_state::model::Orientation::Horizontal,
    });
    rest(&mut shot);
    shot.film_frame("arc-split", 0, 1512, 949);
    let chip = bounds_of(&mut shot, &format!("split-pane:{left}"));
    hover_and_rest(&mut shot, chip.center());
    shot.film_frame("arc-split-hover", 0, 720, 949);
    let plus = bounds_of(&mut shot, "arc-bar-new").center();
    click(&mut shot, plus, 1);
    rest(&mut shot);
    shot.film_frame("arc-plus-card", 0, 360, 949);
    press_key(&mut shot, "escape");
    rest(&mut shot);
    let split = shot
        .host
        .store()
        .snapshot()
        .split_of(left.as_str())
        .map(|split| split.id.clone())
        .expect("the split is open");
    shot.act(Action::FlipSplit { split });
    rest(&mut shot);
    shot.film_frame("arc-split-stacked", 0, 1512, 949);
    shot.act(Action::ToggleSidebar {
        window: shot.window.clone(),
    });
    rest(&mut shot);
    shot.film_frame("arc-split-alone", 0, 1512, 949);
    let split = shot
        .host
        .store()
        .snapshot()
        .split_of(left.as_str())
        .map(|split| split.id.clone())
        .expect("the split is open");
    shot.act(Action::Unsplit { split });
    shot.act(Action::ToggleSidebar {
        window: shot.window.clone(),
    });
    shot.act(Action::OpenSplitPane {
        window: shot.window.clone(),
        side: ardia_state::splits::SplitSide::Right,
        url: None,
    });
    rest(&mut shot);
    shot.film_frame("arc-split-add", 0, 1512, 949);
    ardia_theme::theme_file::set_base_theme(None);
    ardia_theme::theme_look::set_active_look(None);
}
