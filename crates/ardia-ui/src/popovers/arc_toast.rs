use ardia_state::windows::Toast;
use gpui::{
    FontWeight, IntoElement, ParentElement, SharedString, Styled, div, linear_color_stop,
    linear_gradient, prelude::*,
};

use crate::content::web_slot::{PageHoleShell, page_hole_shell};
use crate::msg::Msg;
use crate::popovers::toast::COPIED_ICON;
use crate::primitives::controls::{IconButton, shadow};
use crate::primitives::icons::Icon;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};

pub const PART: &str = "arcToast";
pub const RIGHT: f32 = 8.0;
pub const TOP: f32 = 8.5;
pub const HEIGHT: f32 = 47.0;
pub const RADIUS: f32 = 12.0;
pub const HAIRLINE: f32 = 0.5;
pub const PAD_LEFT: f32 = 12.5;
pub const PAD_RIGHT: f32 = 11.25;
pub const GAP: f32 = 11.0;
pub const FONT: f32 = 14.0;
pub const BORDER_INK: f32 = 0.35;
pub const TINT_MIX: f32 = 0.3;
pub const TOP_SATURATION: f32 = 0.206;
pub const TOP_VALUE: f32 = 0.933;
pub const BOTTOM_SATURATION: f32 = 0.255;
pub const BOTTOM_VALUE: f32 = 0.906;
pub const SHADOW_INK: f32 = 0.18;
pub const SHADOW_Y: f32 = 4.0;
pub const SHADOW_BLUR: f32 = 16.0;
pub const BUTTON_WIDTH: f32 = 30.5;
pub const BUTTON_HEIGHT: f32 = 27.0;
pub const BUTTON_RADIUS: f32 = 4.5;
pub const BUTTON_FILL: f32 = 0.52;
pub const BUTTON_BORDER_INK: f32 = 0.25;
pub const GLYPH: f32 = 14.0;
pub const LIFETIME_MS: i64 = 5_000;
pub const ARRIVE_MS: f32 = 600.0;
pub const FADE_IN_MS: f32 = 70.0;
pub const START_SCALE: f32 = 0.1;
pub const DAMPING: f32 = 0.69;
pub const FREQUENCY: f32 = 16.0;
pub const ANCHOR_ABOVE: f32 = 11.5;
pub const LEAVE_MS: f32 = 100.0;
pub const LEAVE_SHRINK: f32 = 0.45;

pub fn on() -> bool {
    ardia_theme::theme_look::shows(PART)
}

pub fn styled(toast: &Toast) -> bool {
    on() && toast.icon.as_deref() == Some(COPIED_ICON)
        && toast.action.is_none()
        && !toast.message.contains('\n')
}

pub fn stack_top(layout: &ChromeLayout, page: Rect, widest: f32) -> f32 {
    crate::window::caption_buttons::page_top_clear_of_corner(
        layout,
        page.right() - RIGHT - widest,
        widest,
        page.y,
    ) + TOP
}

pub fn arrive_scale(age_ms: f32) -> f32 {
    if age_ms >= ARRIVE_MS {
        return 1.0;
    }
    let t = age_ms.max(0.0) / 1000.0;
    let damped = (1.0 - DAMPING * DAMPING).sqrt();
    let turn = FREQUENCY * damped * t;
    let envelope = (-DAMPING * FREQUENCY * t).exp();
    1.0 - (1.0 - START_SCALE) * envelope * (turn.cos() + DAMPING / damped * turn.sin())
}

pub fn arrive_opacity(age_ms: f32) -> f32 {
    (age_ms / FADE_IN_MS).clamp(0.0, 1.0)
}

pub fn leave(since_ms: f32) -> (f32, f32) {
    let t = (since_ms / LEAVE_MS).clamp(0.0, 1.0);
    (1.0 - t.powi(4), 1.0 - LEAVE_SHRINK * t)
}

pub fn anchored_dy(scale: f32) -> f32 {
    -(1.0 - scale) * (HEIGHT / 2.0 + ANCHOR_ABOVE)
}

fn share_button(c: &Chrome) -> impl IntoElement {
    let black = gpui::black();
    let emit = c.emit.clone();
    div()
        .flex_none()
        .w(px(BUTTON_WIDTH))
        .h(px(BUTTON_HEIGHT))
        .rounded(px(BUTTON_RADIUS))
        .bg(gpui::white().opacity(BUTTON_FILL))
        .border(px(HAIRLINE))
        .border_color(black.opacity(BUTTON_BORDER_INK))
        .flex()
        .items_center()
        .justify_center()
        .child(
            IconButton::new("arc-toast-share", Icon::Share, c.p)
                .square(BUTTON_HEIGHT, BUTTON_RADIUS)
                .glyph(GLYPH)
                .color(black)
                .tooltip("Share…", c.p)
                .on_click(move |_, window, cx| {
                    emit.send(
                        Msg::command(ardia_state::commands::Command::Share.id()),
                        window,
                        cx,
                    )
                }),
        )
}

pub fn pill(c: &Chrome, toast: &Toast) -> PageHoleShell<gpui::Div> {
    let black = gpui::black();
    let tints = &c.look.theme.window_tint;
    let fill = |saturation, value| {
        crate::sidebar::group_list::folder_icon::arc_blend_tint(tints, TINT_MIX, saturation, value)
            .map_or(c.p.toast_fill, hsla)
    };
    page_hole_shell(
        div()
            .debug_selector(|| "arc-toast".into())
            .relative()
            .flex_none()
            .h(px(HEIGHT))
            .rounded(px(RADIUS))
            .border(px(HAIRLINE))
            .border_color(black.opacity(BORDER_INK))
            .bg(linear_gradient(
                180.,
                linear_color_stop(fill(TOP_SATURATION, TOP_VALUE), 0.),
                linear_color_stop(fill(BOTTOM_SATURATION, BOTTOM_VALUE), 1.),
            ))
            .shadow(vec![shadow(
                black.opacity(SHADOW_INK),
                SHADOW_Y,
                SHADOW_BLUR,
            )])
            .pl(px(PAD_LEFT))
            .pr(px(PAD_RIGHT))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(GAP))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(px(FONT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(black)
                    .child(SharedString::from(toast.message.clone())),
            )
            .child(share_button(c)),
        RADIUS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toast_grows_from_a_tenth_overshoots_like_arc_and_rests() {
        assert!((arrive_scale(0.0) - START_SCALE).abs() < 1e-5);
        let peak = (0..600)
            .map(|ms| arrive_scale(ms as f32))
            .fold(0.0_f32, f32::max);
        assert!((1.04..1.05).contains(&peak), "Arc peaks near 104%: {peak}");
        let at_peak = (0..600)
            .find(|ms| (arrive_scale(*ms as f32) - peak).abs() < 1e-6)
            .unwrap();
        assert!((250..300).contains(&at_peak), "{at_peak}");
        assert!((arrive_scale(ARRIVE_MS - 1.0) - 1.0).abs() < 0.003);
        assert_eq!(arrive_scale(ARRIVE_MS), 1.0);
    }

    #[test]
    fn the_toast_shrinks_toward_the_top_edge_as_it_leaves() {
        assert_eq!(leave(0.0), (1.0, 1.0));
        let (opacity, scale) = leave(LEAVE_MS);
        assert_eq!(opacity, 0.0);
        assert!((scale - (1.0 - LEAVE_SHRINK)).abs() < 1e-6);
        assert_eq!(anchored_dy(1.0), 0.0);
        let small = anchored_dy(START_SCALE);
        let centre = TOP + HEIGHT / 2.0 + small;
        assert!((-1.0..2.0).contains(&centre), "{centre}");
    }

    #[test]
    fn the_pill_measures_arcs_195_point_toast() {
        let chrome = 2.0 * HAIRLINE + PAD_LEFT + GAP + BUTTON_WIDTH + PAD_RIGHT;
        assert_eq!(chrome, 66.25);
        assert_eq!(HEIGHT - 2.0 * HAIRLINE - BUTTON_HEIGHT, 19.0);
    }
}
