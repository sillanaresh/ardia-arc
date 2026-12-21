use std::sync::Arc;

use ardia_state::model::EffectiveLayout;
use ardia_state::tabs::Tab;
use ardia_state::windows::Popover;
use ardia_state::{BrowserState, WindowId};
use ardia_theme::layout::toolbar;
use gpui::{AnyElement, MouseButton, SharedString, div, prelude::*};

use super::pane::{PaneControlLook, pane_controls};
use super::{
    Band, Bar, DIVIDER, FieldButtons, PaneBadges, PaneBar, PaneOverflow, PaneRow, ToolbarInk,
    band_corners, ink_from, insecure, page_button, page_host_label, popover_is, send_all,
};
use crate::content::nav_buttons::{
    History, HistoryButton, NavPlace, ReloadButton, back_msgs, history_of,
};
use crate::msg::Msg;
use crate::primitives::controls::IconButton;
use crate::primitives::icons::Icon;
use crate::scale::px;
use crate::sidebar::header::window_menu;
use crate::window::chrome::Chrome;
use crate::window::layout::ChromeLayout;
use crate::window::page_overlays::HistoryDirection;

pub const PART: &str = "arcSplit";
pub const ROW: toolbar::ToolbarRow = toolbar::ToolbarRow {
    height: 32.0,
    center: 16.0,
    button: 26.0,
    field_button: 24.0,
    ..toolbar::COMPACT
};
pub const FRAME: f32 = 10.0;
pub const NAV_FIRST: f32 = 21.0;
pub const NAV_STEP: f32 = 37.0;
pub const CONTROLS_RIGHT: f32 = 8.0;
pub const CONTROLS_GAP: f32 = 6.0;
pub const ROOMY_WIDTH: f32 = 360.0;
const FULL_SIDE: f32 = 112.0;
const TIGHT_SIDE: f32 = 74.0;
const LINK_ROOM: f32 = 22.0;
const LINK_LEFT: f32 = -21.5;
const ADDRESS_PADDING: f32 = 6.0;
const SITE_GLYPH: f32 = 16.0;
const SITE_GAP: f32 = 4.0;
pub const SPLIT_GLYPH: f32 = 14.0;
pub const HANDLE: (f32, f32) = (2.0, 24.0);
pub const HANDLE_REST: f32 = 0.2;
pub const HANDLE_HOVER: f32 = 0.5;
const SHADOW: (f32, f32) = (0.28, 3.0);
const EMPTY_FILL: f32 = 0.07;

pub fn enabled() -> bool {
    ardia_theme::theme_look::shows(PART)
}

pub fn wanted(state: &BrowserState, window: &WindowId) -> bool {
    enabled()
        && state.effective_layout(window.as_str()) == EffectiveLayout::ArcSidebar
        && state
            .active_tab(window.as_str())
            .is_some_and(|tab| state.split_of(tab.id.as_str()).is_some())
}

pub fn empty_fill(c: &Chrome) -> gpui::Hsla {
    c.p.card.blend(c.p.text.opacity(EMPTY_FILL))
}

pub fn framed(state: &BrowserState, window: &WindowId) -> bool {
    wanted(state, window)
        || (enabled()
            && state.effective_layout(window.as_str()) == EffectiveLayout::ArcSidebar
            && state.sidebar_shown(window.as_str()))
}

pub fn page_shadow(c: &Chrome) -> Vec<gpui::BoxShadow> {
    if enabled()
        && c.layout.layout == EffectiveLayout::ArcSidebar
        && c.layout.frame.radius > 0.0
        && !c.layout.page_full_screen
    {
        vec![crate::primitives::controls::shadow(
            gpui::black().opacity(SHADOW.0),
            0.0,
            SHADOW.1,
        )]
    } else {
        Vec::new()
    }
}

fn toned(ink: ToolbarInk) -> ToolbarInk {
    let light = ink.text.l > 0.5;
    let (base, text, icon) = if light {
        (gpui::white(), 0.75, 0.67)
    } else {
        (gpui::black(), 0.6, 0.55)
    };
    ToolbarInk {
        secondary: base.opacity(text),
        icon: base.opacity(icon),
        icon_disabled: base.opacity(0.25),
        ..ink
    }
}

pub fn shown(layout: &ChromeLayout) -> bool {
    layout.layout == EffectiveLayout::ArcSidebar && layout.toolbar_row > 0.0 && !layout.custom_bar
}

pub fn row(state: &BrowserState, layout: &ChromeLayout) -> &'static toolbar::ToolbarRow {
    if shown(layout) {
        &ROW
    } else {
        toolbar::row(state.settings.compact_toolbar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub sidebar: bool,
    pub forward: bool,
    pub reload: bool,
    pub site_controls: bool,
    pub split_menu: bool,
    pub side: f32,
}

pub fn parts(width: f32, focused: bool, sidebar_hidden: bool) -> Parts {
    let roomy = width >= ROOMY_WIDTH;
    let sidebar = sidebar_hidden && width >= ROOMY_WIDTH + 2.0 * NAV_STEP;
    Parts {
        sidebar,
        forward: roomy,
        reload: roomy && focused,
        site_controls: focused,
        split_menu: roomy && focused,
        side: match (roomy, sidebar) {
            (_, true) => FULL_SIDE + NAV_STEP,
            (true, false) => FULL_SIDE,
            (false, false) => TIGHT_SIDE,
        },
    }
}

impl Parts {
    fn nav_center(self, slot: usize) -> f32 {
        NAV_FIRST + NAV_STEP * (slot + usize::from(self.sidebar)) as f32
    }
}

fn sidebar_button(c: &Chrome, ink: ToolbarInk) -> AnyElement {
    let tip = crate::content::find_bar::with_shortcut(
        "Show Tabs",
        crate::keybindings::hint(c.state, "toggleSidebar"),
    );
    div()
        .absolute()
        .left(px(NAV_FIRST - ROW.button / 2.0))
        .top(px(ROW.center - ROW.button / 2.0))
        .on_mouse_down(MouseButton::Right, window_menu::control_press)
        .child(
            IconButton::new(
                "arc-pane-sidebar",
                super::tabs_toggle_icon(c.state, c.window.id.as_str()),
                c.p,
            )
            .selector("arc-pane-sidebar")
            .square(ROW.button, ROW.button_radius)
            .glyph(toolbar::GLYPH)
            .color(ink.icon)
            .fills(ink.hover, ink.pressed)
            .observed_control(crate::press_telemetry::dead_click::SIDEBAR_TOGGLE)
            .tooltip(tip, c.p)
            .on_click(c.emit.click(Msg::command("toggleSidebar"))),
        )
        .into_any_element()
}

fn navigation(c: &Chrome, tab: &Arc<Tab>, ink: ToolbarInk, parts: Parts) -> Vec<AnyElement> {
    let focused = c.is_active(&tab.id);
    let focus = (!focused).then(|| {
        Msg::Store(ardia_state::Action::ActivateTab {
            tab: tab.id.clone(),
        })
    });
    let history = if ardia_state::tabs::is_new_tab_url(&tab.url) {
        History::default()
    } else {
        history_of(c.state, tab, c.host.as_ref())
    };
    let back = back_msgs(c.state, tab, c.host.back_to_new_tab(&tab.id));
    let mut out = Vec::new();
    for (id, direction, center, command) in [
        (
            "arc-pane-back",
            HistoryDirection::Back,
            parts.nav_center(0),
            "back",
        ),
        (
            "arc-pane-forward",
            HistoryDirection::Forward,
            parts.nav_center(1),
            "forward",
        ),
    ] {
        if direction == HistoryDirection::Forward && !parts.forward {
            continue;
        }
        out.push(
            HistoryButton {
                id,
                direction,
                tab: Arc::clone(tab),
                history,
                place: NavPlace::centered(center, &ROW),
                ink,
                hint: crate::keybindings::hint(c.state, command),
                p: *c.p,
                emit: c.emit.clone(),
                host: Arc::clone(c.host),
                back: back.clone(),
                focus: focus.clone(),
            }
            .into_any_element(),
        );
    }
    if parts.reload {
        out.push(
            ReloadButton {
                id: "arc-pane-reload",
                tab: Some(Arc::clone(tab)),
                loading: tab.live.loading,
                place: NavPlace::centered(parts.nav_center(2), &ROW),
                ink,
                hint: crate::keybindings::hint(c.state, "reload"),
                p: *c.p,
                emit: c.emit.clone(),
                window: c.window.id.clone(),
                focus,
            }
            .into_any_element(),
        );
    }
    out
}

fn address(bar: &Bar, tab: &Tab, side: f32) -> AnyElement {
    let c = bar.c;
    let empty = ardia_state::tabs::is_new_tab_url(&tab.url);
    let label: SharedString = if empty {
        SharedString::new_static(crate::omnibox::view::arc::PLACEHOLDER)
    } else {
        page_host_label(&tab.url).into()
    };
    let focus = (!c.is_active(&tab.id)).then(|| {
        Msg::Store(ardia_state::Action::ActivateTab {
            tab: tab.id.clone(),
        })
    });
    let open = focus.into_iter().chain([Msg::OPEN_COMMAND_BAR]).collect();
    let selector = tab.id.clone();
    div()
        .absolute()
        .left(px(side + LINK_ROOM))
        .right(px(side + LINK_ROOM))
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .relative()
                .min_w_0()
                .h(px(ROW.field_button))
                .flex()
                .items_center()
                .when(!empty, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(LINK_LEFT))
                            .child(page_button(bar, tab)),
                    )
                })
                .child(
                    crate::primitives::tokens::typography::TextRole::BodyEmphasis
                        .apply(div())
                        .id(SharedString::from(format!("arc-pane-address:{selector}")))
                        .debug_selector(move || format!("arc-pane-address:{selector}"))
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .px(px(ADDRESS_PADDING))
                        .rounded(px(ROW.field_button_radius))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(bar.ink.secondary)
                        .hover(|style| style.bg(bar.ink.hover))
                        .cursor_pointer()
                        .on_click(send_all(c.emit, open))
                        .child(div().min_w_0().truncate().child(label)),
                ),
        )
        .into_any_element()
}

fn site_controls(c: &Chrome, tab: &Tab, ink: ToolbarInk) -> AnyElement {
    let warning = insecure(tab);
    let (glyph, tip) = if warning {
        (Icon::LockWarning, "Connection is not secure")
    } else {
        (Icon::SlidersSquare, "Site Controls")
    };
    div()
        .flex_none()
        .relative()
        .mr(px(SITE_GAP))
        .child(crate::window::hover_hold::site_button_probe(
            c.window.id.as_str().to_owned(),
            false,
        ))
        .child(
            IconButton::new("arc-pane-site", glyph, c.p)
                .selector("arc-pane-site")
                .square(ROW.button, ROW.button_radius)
                .glyph(SITE_GLYPH)
                .color(if popover_is(c, &Popover::SiteControls) {
                    ink.text
                } else {
                    ink.icon
                })
                .fills(ink.hover, ink.pressed)
                .tooltip(tip, c.p)
                .on_click(c.emit.click(Msg::TogglePopover(Popover::SiteControls))),
        )
        .into_any_element()
}

fn trailing(c: &Chrome, tab: &Tab, ink: ToolbarInk, parts: Parts) -> AnyElement {
    let controls: Vec<AnyElement> = pane_controls(
        c,
        tab,
        PaneControlLook {
            ink,
            square: ROW.button,
            radius: ROW.button_radius,
            ids: ["arc-pane-split", "arc-pane-close"],
            source: crate::content::pane_drag::PaneDragSource::Toolbar,
            overflow: PaneOverflow {
                buttons: Some(FieldButtons::default()),
                ..PaneOverflow::default()
            },
            badges: PaneBadges::default(),
        },
    )
    .collect();
    let hidden = if parts.split_menu {
        0
    } else {
        controls.len().saturating_sub(1)
    };
    div()
        .id("arc-pane-controls")
        .on_mouse_down(MouseButton::Right, window_menu::control_press)
        .absolute()
        .right(px(CONTROLS_RIGHT))
        .top(px(ROW.center - ROW.button / 2.0))
        .flex()
        .items_center()
        .gap(px(CONTROLS_GAP))
        .when(parts.site_controls, |this| {
            this.child(site_controls(c, tab, ink))
        })
        .children(controls.into_iter().skip(hidden))
        .into_any_element()
}

pub(super) fn bar(c: &Chrome, pane: &PaneBar) -> AnyElement {
    let ink = ink_from(c, pane.tab.map(|tab| tab.as_ref()), true);
    let empty = pane
        .tab
        .is_some_and(|tab| ardia_state::tabs::is_new_tab_url(&tab.url));
    let ink = ToolbarInk {
        fill: if empty { Some(empty_fill(c)) } else { ink.fill },
        ..toned(ink)
    };
    let bar = Bar {
        c,
        ink,
        row: &ROW,
        pressed: None,
    };
    let sidebar_hidden = pane.row == PaneRow::Leading
        && c.state.auto_hides_tabs(c.window.id.as_str())
        && c.state.settings.show_sidebar_button;
    let parts = parts(pane.width, pane.focused && !empty, sidebar_hidden);
    let key = pane
        .tab
        .map_or_else(|| c.window.id.to_string(), |tab| tab.id.to_string());
    let (top_left, top_right) = band_corners(c.layout.frame.radius);
    window_menu::toolbar(pane.row != PaneRow::Lower, None)
        .id(SharedString::from(format!("arc-pane:{key}")))
        .debug_selector(move || format!("arc-pane:{key}"))
        .on_scroll(crate::window::page_overlays::tab_swipe_handler(
            c.emit,
            c.state.settings.swipe_between_tabs,
            crate::window::page_overlays::SwipeSurface::Toolbar,
        ))
        .absolute()
        .left(px(pane.left))
        .top_0()
        .w(px(pane.width))
        .h(px(ROW.height))
        .child(Band {
            key: SharedString::from(format!(
                "arc-pane-band:{}",
                pane.tab.map_or("", |tab| tab.id.as_str())
            )),
            color: ink.fill,
            top_left,
            top_right,
        })
        .when(parts.sidebar, |this| this.child(sidebar_button(c, ink)))
        .when_some(pane.tab, |this, tab| {
            this.children(navigation(c, tab, ink, parts))
                .child(address(&bar, tab, parts.side))
                .child(trailing(c, tab, ink, parts))
        })
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(DIVIDER))
                .bg(ink.divider),
        )
        .into_any_element()
}
