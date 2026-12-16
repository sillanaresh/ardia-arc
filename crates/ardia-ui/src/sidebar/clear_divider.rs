use crate::primitives::a11y::Accessible;
use crate::scale::px;
use gpui::{
    AnyElement, FontWeight, Hsla, IntoElement, MouseButton, ParentElement, Styled, div, prelude::*,
};

use crate::msg::{MenuTarget, Msg};
use crate::primitives::controls::tooltip;
use crate::primitives::icons::{Icon, icon};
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
pub const PADDING: f32 = ardia_theme::layout::sidebar::ROW_CONTENT_LEFT;
pub fn label_size() -> f32 {
    crate::primitives::tokens::type_size::tiny()
}
pub const ACTION_GAP: f32 = 8.0;
pub const ICON_GAP: f32 = 4.0;
pub const FOLD_TITLES: (&str, &str) = ("Collapse Pinned Tabs", "Expand Pinned Tabs");

pub fn pinned_collapsed(c: &Chrome, profile: &ardia_state::ProfileId) -> bool {
    c.state
        .profiles
        .get(profile)
        .and_then(|profile| profile.pinned_collapsed)
        .unwrap_or(false)
}

#[derive(Clone, Copy)]
struct Inks {
    rest: Hsla,
    hover: Hsla,
    pressed: Hsla,
}

pub const ARC_LABEL_INK: f32 = 0.35;

fn inks(c: &Chrome) -> Inks {
    Inks {
        rest: if c.p.dark {
            c.p.text_tertiary
        } else {
            gpui::black().opacity(ARC_LABEL_INK)
        },
        hover: c.p.text,
        pressed: c.p.text_secondary,
    }
}

fn clear_button(c: &Chrome, glyph_shown: bool) -> AnyElement {
    let id = "clear-unpinned";
    let title = "Clear";
    let label = "Clear unpinned tabs";
    let ink = inks(c);
    let height = c.look.text_size.clear_divider_height();
    div()
        .id(id)
        .a11y_button(label)
        .debug_selector(move || id.into())
        .group(id)
        .flex_none()
        .h(px(height))
        .pl(px(ACTION_GAP))
        .flex()
        .items_center()
        .text_size(px(c.points(label_size())))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink.rest)
        .cursor_pointer()
        .hover(move |style| style.text_color(ink.hover))
        .active(move |style| style.text_color(ink.pressed))
        .tooltip(tooltip(label.into(), c.p))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(c.emit.click(Msg::ClearUnpinned))
        .child(
            reveal_when(div().flex_none(), glyph_shown).child(hover_glyph(
                Icon::ArrowDown,
                9.,
                (8., 11.),
                ink.rest,
                ink.hover,
                id,
            )),
        )
        .child(title)
        .into_any_element()
}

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
    glyph: Icon,
    size: f32,
    frame: (f32, f32),
    rest: Hsla,
    hover: Hsla,
    group: &'static str,
) -> AnyElement {
    div()
        .flex_none()
        .w(px(frame.0))
        .h(px(frame.1))
        .mr(px(ICON_GAP))
        .relative()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .group_hover(group, |style| style.opacity(0.))
                .child(icon(glyph, size, rest)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
                .child(icon(glyph, size, hover)),
        )
        .into_any_element()
}

fn fold_button(c: &Chrome, collapsed: bool) -> AnyElement {
    let ink = inks(c);
    let height = c.look.text_size.clear_divider_height();
    let label = if collapsed {
        FOLD_TITLES.1
    } else {
        FOLD_TITLES.0
    };
    div()
        .id("pinned-fold")
        .a11y_button(label)
        .aria_expanded(!collapsed)
        .debug_selector(|| "pinned-fold".into())
        .group("pinned-fold")
        .flex_none()
        .h(px(height))
        .pr(px(ACTION_GAP))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(c.points(label_size())))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink.rest)
        .hover(move |style| style.text_color(ink.hover))
        .active(move |style| style.text_color(ink.pressed))
        .tooltip(tooltip(label.into(), c.p))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(c.emit.click(Msg::command("togglePinnedFold")))
        .child(hover_glyph(
            if collapsed {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            },
            8.,
            (10., 10.),
            ink.rest,
            ink.hover,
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

fn broom_glyph(rest: Hsla, hover: Hsla, group: &'static str) -> AnyElement {
    let side = crate::sidebar::tidy_tabs::BROOM_SIZE;
    let layer = |color: Hsla| {
        crate::primitives::symbol_glyphs::tinted_png_mask(
            crate::sidebar::tidy_tabs::broom_png(),
            side,
            color,
        )
    };
    div()
        .flex_none()
        .size(px(side))
        .mr(px(ICON_GAP))
        .relative()
        .child(
            div()
                .absolute()
                .inset_0()
                .group_hover(group, |style| style.opacity(0.))
                .child(layer(rest)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
                .child(layer(hover)),
        )
        .into_any_element()
}

fn tidy_button(c: &Chrome) -> AnyElement {
    let ink = inks(c);
    let height = c.look.text_size.clear_divider_height();
    let id = "tidy-tabs";
    div()
        .id(id)
        .a11y_button("Tidy Tabs")
        .debug_selector(move || id.into())
        .group(id)
        .flex_none()
        .h(px(height))
        .pl(px(ACTION_GAP))
        .flex()
        .items_center()
        .text_size(px(c.points(label_size())))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink.rest)
        .cursor_pointer()
        .hover(move |style| style.text_color(ink.hover))
        .active(move |style| style.text_color(ink.pressed))
        .tooltip(tooltip("Tidy Tabs".into(), c.p))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(
            c.emit
                .click(Msg::command(crate::sidebar::tidy_tabs::TIDY_COMMAND)),
        )
        .child(broom_glyph(ink.rest, ink.hover, id))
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
    let clear = c.state.settings.show_clear_button && clearable > 0;
    let tidy = offers_tidy(c);
    let pinned =
        !c.sections.pinned.is_empty() || crate::sidebar::live_folders::has_folders(c, profile);
    let collapsed = pinned && pinned_collapsed(c, profile);
    let emit = c.emit.clone();
    let key = c.window.id.as_str().to_owned();
    let redraw = crate::window::panes::redraw_part();
    let hovered = crate::sidebar::row_look::is_hovered(&key, DIVIDER_GROUP);
    let arrow_shown = (hovered || sidebar_hovered(&key))
        && !(crate::primitives::fade_label::arc_rows() && active_is_unpinned(c));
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
        .child(div().flex_1().h(px(LINE)).bg(line_color(c)))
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
