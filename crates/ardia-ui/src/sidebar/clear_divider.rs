use crate::scale::px;
use gpui::{
    AnyElement, FontWeight, Hsla, IntoElement, MouseButton, ParentElement, Styled, div, prelude::*,
};

use crate::icon_picker::symbols::SymbolWeight;
use crate::look::Palette;
use crate::msg::{MenuTarget, Msg};
use crate::primitives::controls::{PushButton, QuietLinkSize, tooltip};
use crate::primitives::fade_label::arc_rows;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::icon_size;
use crate::window::chrome::Chrome;

pub const DIVIDER_GROUP: &str = "clear-divider";

crate::window::forget::window_state! {
    static SIDEBAR_HOVERED: std::collections::HashSet<String>;
}

pub fn set_sidebar_hovered(
    window_key: &str,
    hovered: bool,
    redraw: crate::window::panes::Redraw,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let changed = SIDEBAR_HOVERED.with_borrow_mut(|set| {
        if hovered {
            set.insert(window_key.to_owned())
        } else {
            set.remove(window_key)
        }
    });
    if changed {
        redraw.run(window, cx);
    }
}

fn sidebar_hovered(window_key: &str) -> bool {
    SIDEBAR_HOVERED.with_borrow(|set| set.contains(window_key))
}

pub fn sidebar_pointed(c: &Chrome) -> bool {
    c.layout.peek.is_some()
        || sidebar_hovered(c.window.id.as_str())
        || crate::window::hover_hold::address_field_buttons_held(c)
}

pub const PADDING: f32 = ardia_theme::layout::sidebar::ROW_CONTENT_LEFT;
pub const ACTION_GAP: f32 = ardia_theme::tokens::space::M;
pub const FOLD_TITLES: (&str, &str) = ("Collapse Pinned Tabs", "Expand Pinned Tabs");
pub const FOLD_GLYPH_FRAME: f32 = icon_size::S;

pub fn pinned_collapsed(c: &Chrome, profile: &ardia_state::ProfileId) -> bool {
    c.state
        .profiles
        .get(profile)
        .and_then(|profile| profile.pinned_collapsed)
        .unwrap_or(false)
}

pub const ARC_LABEL_INK: f32 = 0.35;

fn label_palette(c: &Chrome) -> Palette {
    let mut p = *c.p;
    if !p.dark {
        p.text_tertiary = gpui::black().opacity(ARC_LABEL_INK);
    }
    p
}

fn divider_action(
    c: &Chrome,
    id: &'static str,
    label: &'static str,
    msg: Msg,
) -> gpui::Stateful<gpui::Div> {
    let size = QuietLinkSize::scaled(c.look.text_size.clear_divider_height(), |points| {
        c.points(points)
    });
    PushButton::quiet_link(id, label, size, &label_palette(c), c.emit.click(msg))
        .font_weight(FontWeight::SEMIBOLD)
        .debug_selector(move || id.into())
        .flex_none()
        .tooltip(tooltip(label.into(), c.p))
}

fn clear_button(c: &Chrome, glyph_shown: bool) -> AnyElement {
    let id = "clear-unpinned";
    divider_action(c, id, "Clear unpinned tabs", Msg::ClearUnpinned)
        .pl(px(ACTION_GAP))
        .when(arc_rows(), |button| {
            button
                .font_weight(FontWeight::BOLD)
                .relative()
                .top(px(-ARC_CLEAR_SHIFT.1))
                .left(px(ARC_CLEAR_SHIFT.0))
        })
        .child(
            reveal_when(div().flex_none(), glyph_shown)
                .when(glyph_shown && arc_rows(), |slot| {
                    slot.ml(px(-ARC_ARROW_TUCK.0)).mr(px(-ARC_ARROW_TUCK.1))
                })
                .child(clear_arrow(c, id)),
        )
        .child("Clear")
        .into_any_element()
}

fn clear_arrow(c: &Chrome, group: &'static str) -> AnyElement {
    let (size, weight) = if arc_rows() {
        (icon_size::S, SymbolWeight::Bold)
    } else {
        (icon_size::XS, SymbolWeight::Regular)
    };
    weighted_hover_glyph(c, Icon::ArrowDown, size, weight, (8., 11.), group)
}

pub const ARC_CLEAR_SHIFT: (f32, f32) = (0.5, 1.0);
pub const ARC_LINE_RISE: f32 = 0.5;
pub const ARC_ARROW_TUCK: (f32, f32) = (3.0, 1.0);
pub const LINE: f32 = 0.5;
pub const LINE_GAP: f32 = 12.0;
pub const ARC_LINE_OPACITY: f32 = 0.18;

fn line_color(c: &Chrome) -> Hsla {
    if c.p.dark {
        c.p.divider
    } else {
        gpui::black().opacity(ARC_LINE_OPACITY)
    }
}

pub fn reveal_when(slot: gpui::Div, shown: bool) -> gpui::Div {
    slot.when(!shown, |slot| slot.w(px(0.)).overflow_hidden().opacity(0.))
}

pub fn hover_glyph(
    c: &Chrome,
    glyph: Icon,
    size: f32,
    frame: (f32, f32),
    group: &'static str,
) -> AnyElement {
    weighted_hover_glyph(c, glyph, size, SymbolWeight::Regular, frame, group)
}

fn weighted_hover_glyph(
    c: &Chrome,
    glyph: Icon,
    size: f32,
    weight: SymbolWeight,
    frame: (f32, f32),
    group: &'static str,
) -> AnyElement {
    PushButton::quiet_link_glyph(group, frame, &label_palette(c), |ink| {
        icon(glyph, size, ink).weight(weight).into_any_element()
    })
    .into_any_element()
}

fn fold_button(c: &Chrome, collapsed: bool) -> AnyElement {
    let label = if collapsed {
        FOLD_TITLES.1
    } else {
        FOLD_TITLES.0
    };
    divider_action(c, "pinned-fold", label, Msg::command("togglePinnedFold"))
        .aria_expanded(!collapsed)
        .observe_control_click(crate::press_telemetry::dead_click::PINNED_FOLD)
        .pr(px(ACTION_GAP))
        .child(hover_glyph(
            c,
            if collapsed {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            },
            icon_size::XXS,
            (FOLD_GLYPH_FRAME, FOLD_GLYPH_FRAME),
            "pinned-fold",
        ))
        .child(crate::i18n::t("Pinned"))
        .into_any_element()
}

pub const ACTIONS_DIVIDER_LENGTH: f32 = 9.0;
pub const ACTIONS_DIVIDER_WIDTH: f32 = 1.0;

pub fn offers_tidy(c: &Chrome) -> bool {
    crate::sidebar::tidy_tabs::offers_tidy(c.state, c.window.id.as_str(), &c.window.profile_id)
}

fn broom_glyph(c: &Chrome, group: &'static str) -> AnyElement {
    let side = crate::sidebar::tidy_tabs::BROOM_SIZE;
    PushButton::quiet_link_glyph(group, (side, side), &label_palette(c), |ink| {
        crate::primitives::symbol_glyphs::tinted_png_mask(
            crate::sidebar::tidy_tabs::broom_png(),
            side,
            ink,
        )
        .into_any_element()
    })
    .into_any_element()
}

fn tidy_button(c: &Chrome) -> AnyElement {
    let id = "tidy-tabs";
    divider_action(
        c,
        id,
        "Tidy Tabs",
        Msg::command(crate::sidebar::tidy_tabs::TIDY_COMMAND),
    )
    .pl(px(ACTION_GAP))
    .child(broom_glyph(c, id))
    .child(crate::i18n::t("Tidy"))
    .into_any_element()
}

fn actions_divider(c: &Chrome) -> AnyElement {
    div()
        .flex_none()
        .ml(px(ACTION_GAP))
        .w(px(ACTIONS_DIVIDER_WIDTH))
        .h(px(ACTIONS_DIVIDER_LENGTH))
        .bg(c.p.divider)
        .into_any_element()
}

pub fn active_is_unpinned(c: &Chrome) -> bool {
    c.active.is_some_and(|active| {
        c.sections
            .unpinned
            .iter()
            .any(|entry| entry.tab_ids().contains(&active.id))
    })
}

pub fn clear_divider(c: &Chrome, profile: &ardia_state::ProfileId, clearable: usize) -> AnyElement {
    let height = c.look.text_size.clear_divider_height();
    let clear =
        c.state.settings.show_clear_button && clearable > 0 && (!arc_rows() || sidebar_pointed(c));
    let tidy = offers_tidy(c);
    let pinned =
        !c.sections.pinned.is_empty() || crate::sidebar::live_folders::has_folders(c, profile);
    let collapsed = pinned && pinned_collapsed(c, profile);
    let emit = c.emit.clone();
    let key = c.window.id.as_str().to_owned();
    let redraw = crate::window::panes::redraw_part();
    let hovered = crate::sidebar::row_look::is_hovered(&key, DIVIDER_GROUP);
    let arrow_shown = (hovered || sidebar_hovered(&key)) && !(arc_rows() && active_is_unpinned(c));
    div()
        .id("clear-divider")
        .on_hover(move |hovered, window, cx| {
            crate::sidebar::row_look::set_hovered(&key, DIVIDER_GROUP, *hovered, redraw, window, cx)
        })
        .debug_selector(|| "clear-divider".into())
        .group(DIVIDER_GROUP)
        .flex_none()
        .h(px(height))
        .px(px(PADDING))
        .flex()
        .items_center()
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            emit.send(
                Msg::Menu(Some((MenuTarget::NewTab, event.position))),
                window,
                cx,
            );
        })
        .when(pinned, |this| {
            this.child(
                div()
                    .flex_none()
                    .when(!collapsed, |slot| reveal_when(slot, hovered))
                    .child(fold_button(c, collapsed)),
            )
        })
        .child(
            div()
                .flex_1()
                .h(px(LINE))
                .bg(line_color(c))
                .when(arc_rows(), |line| line.relative().top(px(-ARC_LINE_RISE))),
        )
        .when(tidy, |this| {
            this.child(
                reveal_when(div().flex_none(), hovered)
                    .flex()
                    .items_center()
                    .child(tidy_button(c))
                    .when(clear, |this| this.child(actions_divider(c))),
            )
        })
        .when(clear, |this| {
            this.child(
                div()
                    .flex_none()
                    .pl(px(LINE_GAP - ACTION_GAP))
                    .child(clear_button(c, arrow_shown)),
            )
        })
        .into_any_element()
}
