use ardia_state::ProfileId;
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, FontWeight, Hsla, IntoElement, MouseButton, ParentElement, SharedString, Styled,
    div, prelude::*,
};

use crate::icon_picker::symbols::{SymbolWeight, icon_symbol, symbol};
use crate::msg::{MenuTarget, Msg};
use crate::primitives::a11y::Accessible;
use crate::primitives::controls::IconButton;
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::sidebar::clear_divider::{FOLD_TITLES, pinned_collapsed};
use crate::sidebar::row_look;
use crate::window::chrome::Chrome;
use ardia_state::commands::Command;

pub const TOP: f32 = 2.0;
pub const LABEL_SIZE: f32 = 13.0;
pub const ICON_SIZE: f32 = 13.0;
pub const LIGHT_INK: f32 = 0.57;
pub const LIGHT_GLYPH_INK: f32 = 0.6;
pub const HOVER_GROUP: &str = "space-row";
pub const FOLD_GLYPH: f32 = 12.0;
pub const FOLD_WEIGHT: SymbolWeight = SymbolWeight::Bold;
pub const MENU_GLYPH: f32 = 13.0;
pub const MENU_WEIGHT: SymbolWeight = SymbolWeight::Semibold;
pub const MENU_LABEL: &str = "Space Options";

pub fn shown(c: &Chrome) -> bool {
    c.layout.sidebar_field
        && ardia_theme::theme_look::shows("spaceName")
        && !c.state.minimalism_in(c.window.id.as_str())
}

pub fn fold_icon(collapsed: bool) -> Icon {
    if collapsed {
        Icon::ChevronRight
    } else {
        Icon::ChevronDown
    }
}

pub fn fold_title(collapsed: bool) -> &'static str {
    if collapsed {
        FOLD_TITLES.1
    } else {
        FOLD_TITLES.0
    }
}

fn ink_at(c: &Chrome, light: f32) -> Hsla {
    if c.p.dark {
        c.p.text_secondary
    } else {
        gpui::black().opacity(light)
    }
}

fn mark(c: &Chrome, chosen: Option<&str>, ink: Hsla) -> AnyElement {
    match (icon_symbol(chosen), chosen) {
        (Some(name), _) => symbol(
            c.host.as_ref(),
            name,
            ICON_SIZE,
            sidebar::ROW_FAVICON,
            SymbolWeight::Semibold,
            ink,
        ),
        (None, Some(text)) => div()
            .text_size(px(ICON_SIZE))
            .child(SharedString::from(text.to_owned()))
            .into_any_element(),
        (None, None) => icon(Icon::Planet, sidebar::ROW_FAVICON, ink).into_any_element(),
    }
}

fn glyph_slot(
    c: &Chrome,
    chosen: Option<&str>,
    collapsed: bool,
    ink: Hsla,
    glyph_ink: Hsla,
) -> AnyElement {
    div()
        .flex_none()
        .relative()
        .size(px(sidebar::ROW_FAVICON))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .group_hover(HOVER_GROUP, |style| style.opacity(0.))
                .child(mark(c, chosen, ink)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity(0.)
                .group_hover(HOVER_GROUP, |style| style.opacity(1.))
                .child(
                    icon(fold_icon(collapsed), FOLD_GLYPH, glyph_ink)
                        .weight(FOLD_WEIGHT)
                        .centres_ink(),
                ),
        )
        .into_any_element()
}

fn menu_button(c: &Chrome, profile: &ProfileId, ink: Hsla) -> AnyElement {
    let emit = c.emit.clone();
    let profile = profile.clone();
    div()
        .flex_none()
        .opacity(0.)
        .group_hover(HOVER_GROUP, |style| style.opacity(1.))
        .child(
            IconButton::new("space-row-menu", Icon::Ellipsis, c.p)
                .selector("space-row-menu")
                .glyph(MENU_GLYPH)
                .weight(MENU_WEIGHT)
                .square(row_look::close_box(), row_look::close_radius())
                .centres_ink()
                .color(ink)
                .fills(c.p.toolbar_hover, c.p.toolbar_pressed)
                .label(MENU_LABEL)
                .on_click(move |event, window, cx| {
                    emit.send(
                        Msg::Menu(Some((
                            MenuTarget::ProfileItem(profile.clone()),
                            event.position(),
                        ))),
                        window,
                        cx,
                    );
                }),
        )
        .into_any_element()
}

pub fn space_row(c: &Chrome, profile: &ProfileId) -> Option<AnyElement> {
    if !shown(c) {
        return None;
    }
    let space = c.state.profiles.get(profile)?;
    let ink = ink_at(c, LIGHT_INK);
    let glyph_ink = ink_at(c, LIGHT_GLYPH_INK);
    let collapsed = pinned_collapsed(c, profile);
    let fill = row_look::row_fill(c, false, false);
    let emit = c.emit.clone();
    let menu_profile = profile.clone();
    Some(
        div()
            .id("space-row")
            .debug_selector(|| "space-row".into())
            .a11y_button(fold_title(collapsed))
            .aria_expanded(!collapsed)
            .group(HOVER_GROUP)
            .flex_none()
            .mt(px(TOP))
            .mb(px(sidebar::row_gap()))
            .h(px(sidebar::row_height()))
            .pl(px(sidebar::ROW_CONTENT_LEFT))
            .pr(px(sidebar::ROW_TRAILING))
            .flex()
            .items_center()
            .gap(px(crate::sidebar::tab_row::TITLE_GAP))
            .rounded(px(row_look::chrome_radius()))
            .when_some(fill.hover, |this, hover| {
                this.hover(move |style| style.bg(hover))
            })
            .when_some(fill.pressed, |this, pressed| {
                this.active(move |style| style.bg(pressed))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                emit.send(
                    Msg::Menu(Some((
                        MenuTarget::ProfileItem(menu_profile.clone()),
                        event.position,
                    ))),
                    window,
                    cx,
                );
            })
            .on_click(c.emit.click(Msg::command(Command::TogglePinnedFold.id())))
            .child(glyph_slot(
                c,
                space.icon.as_deref(),
                collapsed,
                ink,
                glyph_ink,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(c.points(LABEL_SIZE)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(SharedString::from(space.name.clone())),
            )
            .child(menu_button(c, profile, glyph_ink))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_space_row_chevron_points_the_way_the_pinned_tabs_will_go() {
        assert_eq!(fold_icon(false), Icon::ChevronDown);
        assert_eq!(fold_icon(true), Icon::ChevronRight);
        assert_eq!(fold_title(false), "Collapse Pinned Tabs");
        assert_eq!(fold_title(true), "Expand Pinned Tabs");
    }
}
