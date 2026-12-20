pub mod tools;

use std::time::{Duration, Instant};

use ardia_state::commands::Command;
use gpui::{
    AnyElement, Context, DispatchPhase, FontWeight, InteractiveElement, IntoElement,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, ParentElement, SharedString, Styled, Task,
    Window, canvas, deferred, div, linear_color_stop, linear_gradient,
};

use crate::content::web_slot::page_hole_shell;
use crate::icon_picker::symbols::SymbolWeight;
use crate::msg::{Emit, Msg};
use crate::popovers::context_menu::{MenuEntry, show_native};
use crate::primitives::controls::{PushButton, shadow};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::sidebar::motion_clock;
use crate::window::browser_window::BrowserWindowView;
use crate::window::chrome::Chrome;
use crate::window::layout::ChromeLayout;
use crate::window::motion::{Curve, Motion};

use tools::{Run, Tool};

pub const PART: &str = "utilityBelt";
pub const OUTER: f32 = 160.0;
pub const RING: f32 = 126.0;
pub const HUB: f32 = 92.0;
pub const BUTTON: f32 = 44.0;
pub const GLYPH: f32 = 19.0;
pub const ALFRED_GLYPH: f32 = 27.0;
pub const STEP: f32 = 25.0;
pub const SHOWN: f32 = 3.9;
pub const LAST_ANGLE: f32 = 75.0;
pub const GONE_ANGLE: f32 = 95.0;
pub const MARGIN: f32 = 12.0;
pub const STILL: f32 = 30.0;
pub const SLACK: f32 = 28.0;
pub const HUB_TEXT_WIDTH: f32 = 82.0;
pub const THIN_EDGE: f32 = 3.0;
pub const WIDE_EDGE: f32 = 12.0;
pub const ROLL_STEPS: f32 = 2.5;

const DWELL: Duration = Duration::from_millis(180);
const LINGER: Duration = Duration::from_millis(250);
const ROLL_IN: Duration = Duration::from_millis(300);
const ROLL_OUT: Duration = Duration::from_millis(160);
const GLIDE: Duration = Duration::from_millis(130);
const NOTCH: Duration = Duration::from_millis(170);
const SCROLL_REST: Duration = Duration::from_millis(110);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BeltMsg {
    Pointer { x: f32, y: f32, pressed: bool },
    Left,
    Scrolled { steps: f32, smooth: bool },
    Press(Option<i64>),
}

pub struct UtilityBelt {
    open: Motion,
    turn: Motion,
    chosen: Motion,
    centre: f32,
    edge: f32,
    at_edge: bool,
    pointer: (f32, f32),
    arm: Option<Task<()>>,
    leave: Option<Task<()>>,
    rest: Option<Task<()>>,
}

impl Default for UtilityBelt {
    fn default() -> Self {
        UtilityBelt {
            open: Motion::rest(0.0),
            turn: Motion::rest(0.0),
            chosen: Motion::rest(0.0),
            centre: 0.0,
            edge: 0.0,
            at_edge: false,
            pointer: (0.0, 0.0),
            arm: None,
            leave: None,
            rest: None,
        }
    }
}

pub fn on() -> bool {
    ardia_theme::theme_look::shows(PART)
}

pub fn centre_for(y: f32, height: f32) -> f32 {
    let room = OUTER + MARGIN;
    if height < 2.0 * room {
        height / 2.0
    } else {
        y.clamp(room, height - room)
    }
}

pub fn slot_toward(turn: f32, dx: f32, dy: f32) -> i64 {
    if dx.hypot(dy) < STILL {
        return turn.round() as i64;
    }
    let angle = dy.atan2(-dx).to_degrees().clamp(-LAST_ANGLE, LAST_ANGLE);
    (turn + angle / STEP).round() as i64
}

pub fn visible(angle: f32) -> f32 {
    ((GONE_ANGLE - angle.abs()) / (GONE_ANGLE - LAST_ANGLE)).clamp(0.0, 1.0)
}

fn on_ring(angle: f32) -> (f32, f32) {
    let angle = angle.to_radians();
    (OUTER - RING * angle.cos(), OUTER + RING * angle.sin())
}

impl UtilityBelt {
    pub fn is_open(&self) -> bool {
        self.open.target() > 0.5
    }

    pub fn running(&self, now: Instant) -> bool {
        self.open.running(now) || self.turn.running(now) || self.chosen.running(now)
    }

    pub fn chosen_slot(&self) -> i64 {
        self.chosen.target() as i64
    }

    fn choose(&mut self, width: f32, still: bool, now: Instant) -> bool {
        let (x, y) = self.pointer;
        let slot = slot_toward(self.turn.target(), x - width, y - self.centre);
        if slot == self.chosen_slot() {
            return false;
        }
        self.chosen.go(
            slot as f32,
            if still { Duration::ZERO } else { GLIDE },
            Curve::EaseOut,
            now,
        );
        true
    }
}

fn window_points(window: &Window) -> (f32, f32) {
    crate::scale::logical_size(window.viewport_size())
}

impl BrowserWindowView {
    pub(crate) fn belt_message(
        &mut self,
        msg: BeltMsg,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match msg {
            BeltMsg::Pointer { x, y, pressed } => self.belt_pointer(x, y, pressed, window, cx),
            BeltMsg::Left => {
                self.belt.at_edge = false;
                self.belt.arm = None;
                self.belt_let_go(window, cx);
            }
            BeltMsg::Scrolled { steps, smooth } => self.belt_scrolled(steps, smooth, window, cx),
            BeltMsg::Press(slot) => self.belt_press(slot, window, cx),
        }
    }

    fn belt_allowed(&self, cx: &Context<Self>) -> bool {
        let id = self.window_id.as_str();
        on() && self.app_in_front()
            && !self.panel.is_open()
            && self.ui.menu.is_none()
            && self.state.fullscreen_tab(id).is_none()
            && !cx.has_active_drag()
    }

    fn belt_pointer(
        &mut self,
        x: f32,
        y: f32,
        pressed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (width, _) = window_points(window);
        let was = std::mem::replace(&mut self.belt.at_edge, x >= width - self.belt.edge);
        self.belt.pointer = (x, y);
        if !self.belt.is_open() {
            if pressed || !self.belt.at_edge {
                self.belt.arm = None;
            } else if !was && self.belt_allowed(cx) {
                self.belt.arm = Some(cx.spawn_in(window, async move |view, cx| {
                    cx.background_executor().timer(DWELL).await;
                    let _ = view.update_in(cx, |view, window, cx| view.belt_open(window, cx));
                }));
            }
            return;
        }
        if (x - width).hypot(y - self.belt.centre) > OUTER + SLACK {
            self.belt_let_go(window, cx);
            return;
        }
        self.belt.leave = None;
        let still = cx.reduce_motion();
        if self.belt.choose(width, still, motion_clock::now()) {
            cx.notify();
        }
    }

    fn belt_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.belt.arm = None;
        if !self.belt.at_edge || !self.belt_allowed(cx) {
            return;
        }
        let (_, height) = window_points(window);
        let pointer = crate::scale::logical_point(window.mouse_position());
        let now = motion_clock::now();
        self.belt.pointer = pointer;
        self.belt.centre = centre_for(pointer.1, height);
        self.belt.turn.snap(0.0);
        self.belt.chosen.snap(0.0);
        if cx.reduce_motion() {
            self.belt.open.snap(1.0);
        } else {
            self.belt.open.go(1.0, ROLL_IN, Curve::EaseOut, now);
        }
        cx.notify();
    }

    pub(crate) fn belt_close(&mut self, cx: &mut Context<Self>) -> bool {
        self.belt.arm = None;
        self.belt.leave = None;
        if !self.belt.is_open() {
            return false;
        }
        if cx.reduce_motion() {
            self.belt.open.snap(0.0);
        } else {
            self.belt
                .open
                .go(0.0, ROLL_OUT, Curve::EaseInQuad, motion_clock::now());
        }
        cx.notify();
        true
    }

    fn belt_let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.belt.is_open() || self.belt.leave.is_some() {
            return;
        }
        self.belt.leave = Some(cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(LINGER).await;
            let _ = view.update(cx, |view, cx| view.belt_close(cx));
        }));
    }

    fn belt_scrolled(
        &mut self,
        steps: f32,
        smooth: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.belt.is_open() {
            return;
        }
        let now = motion_clock::now();
        let still = cx.reduce_motion();
        if smooth {
            let turned = self.belt.turn.value(now) + steps;
            self.belt.turn.snap(turned);
            self.belt.rest = Some(cx.spawn_in(window, async move |view, cx| {
                cx.background_executor().timer(SCROLL_REST).await;
                let _ = view.update_in(cx, |view, window, cx| {
                    let now = motion_clock::now();
                    let notch = view.belt.turn.target().round();
                    view.belt.turn.go(notch, NOTCH, Curve::EaseOut, now);
                    view.belt.choose(window_points(window).0, still, now);
                    cx.notify();
                });
            }));
        } else {
            let notch = self.belt.turn.target().round() + steps.signum();
            let time = if still { Duration::ZERO } else { NOTCH };
            self.belt.turn.go(notch, time, Curve::EaseOut, now);
        }
        let (width, _) = window_points(window);
        self.belt.choose(width, still, now);
        cx.notify();
    }

    fn belt_press(&mut self, slot: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.belt.is_open() {
            return;
        }
        let tool = Tool::at(slot.unwrap_or(self.belt.chosen_slot()));
        let page = self.active_tab();
        if !tool.ready(&self.state, page.as_deref()) {
            return;
        }
        self.belt_close(cx);
        match tool.run {
            Run::Command(command) => self.run_command(command.id(), window, cx),
            Run::Alfred(command) if tools::alfred_on(command, cx) => {
                self.run_command(&tools::alfred_action(command), window, cx);
            }
            Run::Alfred(_) => self.run_command(Command::ManagePlugins.id(), window, cx),
            Run::Menu(entry) => {
                if let Some(MenuEntry::Submenu(menu)) =
                    page.and_then(|tab| entry(&self.state, &tab))
                {
                    show_native(&self.host, &self.emit, None, &menu.children, window, cx);
                }
            }
        }
    }

    pub(crate) fn sync_belt(
        &mut self,
        layout: &ChromeLayout,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !on() || layout.trailing {
            return None;
        }
        self.belt.edge = layout.frame.inset.clamp(THIN_EDGE, WIDE_EDGE);
        if self.belt.is_open() && !self.app_in_front() {
            self.belt_close(cx);
        }
        Some(edge_listener(
            &self.emit,
            self.belt.is_open(),
            self.belt.at_edge,
            layout.width - self.belt.edge,
        ))
    }

    pub(crate) fn belt_layer(&self, c: &Chrome, cx: &Context<Self>) -> Option<AnyElement> {
        let now = motion_clock::now();
        let open = self.belt.open.value(now);
        (open > 0.0).then(|| {
            let page = self.active_tab();
            let ready = |tool: &Tool| tool.ready(c.state, page.as_deref());
            let chosen = Tool::at(self.belt.chosen_slot());
            let note = chosen.note(c.state, cx);
            wheel(c, &self.belt, open, now, &ready, chosen, note)
        })
    }
}

fn edge_listener(emit: &Emit, open: bool, at_edge: bool, edge: f32) -> AnyElement {
    let emit = emit.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let reported = std::rc::Rc::new(std::cell::Cell::new(at_edge));
            let (moved, last) = (emit.clone(), reported.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let (x, y) = crate::scale::logical_point(event.position);
                let over = x >= edge;
                if phase == DispatchPhase::Capture && (open || over != last.replace(over)) {
                    let pressed = event.pressed_button.is_some();
                    moved.send(Msg::Belt(BeltMsg::Pointer { x, y, pressed }), window, cx);
                }
            });
            let (pressed, last) = (emit.clone(), reported.clone());
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && !open && last.get() {
                    pressed.send(Msg::Belt(BeltMsg::Left), window, cx);
                }
            });
            let left = emit.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && (open || reported.replace(false)) {
                    left.send(Msg::Belt(BeltMsg::Left), window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

fn tint(c: &Chrome, saturation: f32, value: f32) -> Option<gpui::Hsla> {
    crate::sidebar::group_list::folder_icon::arc_blend_tint(
        &c.look.theme.window_tint,
        crate::popovers::arc_toast::TINT_MIX,
        saturation,
        value,
    )
    .map(hsla)
}

fn round(side: f32, x: f32, y: f32) -> gpui::Div {
    div()
        .absolute()
        .left(px(x - side / 2.0))
        .top(px(y - side / 2.0))
        .size(px(side))
        .rounded(px(side / 2.0))
}

fn wheel(
    c: &Chrome,
    belt: &UtilityBelt,
    open: f32,
    now: Instant,
    ready: &dyn Fn(&Tool) -> bool,
    chosen: &Tool,
    note: Option<String>,
) -> AnyElement {
    let dark = c.p.surface_dark;
    let ink = c.p.text_tab;
    let black = gpui::black();
    let shade = |light: (f32, f32), night: (f32, f32)| {
        let (saturation, value) = if dark { night } else { light };
        tint(c, saturation, value).unwrap_or(c.p.popover_fill)
    };
    let turn = belt.turn.value(now) - (1.0 - open) * ROLL_STEPS;
    let slots = (turn - SHOWN).ceil() as i64..=(turn + SHOWN).floor() as i64;
    let angle_of = |slot: f32| (slot - turn) * STEP;
    let dots = slots.clone().map(|slot| {
        let angle = angle_of(slot as f32 + 0.5);
        let (x, y) = on_ring(angle);
        round(3.0, x, y).bg(ink.opacity(0.2 * visible(angle)))
    });
    let (glow_x, glow_y) = on_ring(angle_of(belt.chosen.value(now)));
    let glow = round(BUTTON, glow_x, glow_y)
        .debug_selector(|| "utility-belt-chosen".into())
        .bg(c.p.tab_selected)
        .shadow(vec![shadow(black.opacity(0.14), 1.0, 5.0)]);
    let tools = slots.map(|slot| {
        let tool = Tool::at(slot);
        let angle = angle_of(slot as f32);
        let (x, y) = on_ring(angle);
        let shown = visible(angle);
        let strength = if ready(tool) { 1.0 } else { 0.32 };
        let glyph = if tool.icon == Icon::Alfred {
            ALFRED_GLYPH
        } else {
            GLYPH
        };
        let emit = c.emit.clone();
        PushButton::surface(
            ("utility-belt-tool", slot.rem_euclid(1 << 20) as usize),
            tool.label(),
            move |_, window, cx| {
                cx.stop_propagation();
                emit.send(Msg::Belt(BeltMsg::Press(Some(slot))), window, cx);
            },
        )
        .absolute()
        .left(px(x - BUTTON / 2.0))
        .top(px(y - BUTTON / 2.0))
        .size(px(BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .child(
            icon(
                tool.icon,
                glyph * (0.8 + 0.2 * shown),
                ink.opacity(strength * shown),
            )
            .weight(SymbolWeight::Medium)
            .centres_ink(),
        )
    });
    let strength = if ready(chosen) { 1.0 } else { 0.45 };
    let words = div()
        .absolute()
        .left(px(OUTER - HUB_TEXT_WIDTH - 2.0))
        .top(px(OUTER - HUB))
        .w(px(HUB_TEXT_WIDTH))
        .h(px(2.0 * HUB))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_color(ink.opacity(strength))
        .children(chosen.title.map(|line| {
            div()
                .whitespace_nowrap()
                .text_size(px(14.0))
                .line_height(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(line))
        }))
        .children(note.map(|note| {
            div()
                .mt(px(5.0))
                .whitespace_nowrap()
                .text_size(px(11.5))
                .line_height(px(14.0))
                .text_color(ink.opacity(0.55))
                .child(SharedString::from(note))
        }));
    let press = c.emit.clone();
    let scroll = c.emit.clone();
    let disc = PushButton::surface("utility-belt", chosen.label(), move |_, window, cx| {
        press.send(Msg::Belt(BeltMsg::Press(None)), window, cx);
    })
    .debug_selector(|| "utility-belt".into())
    .occlude()
    .on_scroll(move |event, window, cx| {
        cx.stop_propagation();
        let (steps, smooth) = match event.delta {
            gpui::ScrollDelta::Pixels(delta) => (
                -crate::scale::points(delta.y) / (RING * STEP.to_radians()),
                true,
            ),
            gpui::ScrollDelta::Lines(lines) => (-lines.y, false),
        };
        if steps != 0.0 {
            scroll.send(Msg::Belt(BeltMsg::Scrolled { steps, smooth }), window, cx);
        }
    })
    .absolute()
    .left(px(c.layout.width - OUTER + (1.0 - open) * (OUTER + MARGIN)))
    .top(px(belt.centre - OUTER))
    .size(px(2.0 * OUTER))
    .rounded(px(OUTER))
    .border(px(0.5))
    .border_color(black.opacity(if dark { 0.6 } else { 0.22 }))
    .bg(linear_gradient(
        180.0,
        linear_color_stop(shade((0.17, 0.95), (0.32, 0.27)), 0.0),
        linear_color_stop(shade((0.25, 0.91), (0.38, 0.2)), 1.0),
    ))
    .shadow(vec![
        shadow(black.opacity(0.2), 6.0, 28.0),
        shadow(black.opacity(0.1), 1.0, 4.0),
    ])
    .child(
        round(2.0 * HUB, OUTER, OUTER)
            .border(px(0.5))
            .border_color(ink.opacity(0.1))
            .bg(shade((0.07, 0.985), (0.3, 0.32))),
    )
    .children(dots)
    .child(glow)
    .children(tools)
    .child(words);
    deferred(page_hole_shell(disc, OUTER))
        .with_priority(2)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_picks_the_tool_in_its_direction() {
        assert_eq!(slot_toward(0.0, -2.0, 4.0), 0);
        assert_eq!(slot_toward(0.0, -100.0, 0.0), 0);
        assert_eq!(slot_toward(0.0, -90.0, 45.0), 1);
        assert_eq!(slot_toward(0.0, -30.0, -110.0), -3);
        assert_eq!(slot_toward(0.0, 0.0, 120.0), 3);
        assert_eq!(slot_toward(14.4, -2.0, 0.0), 14);
        assert_eq!(slot_toward(14.0, -90.0, -45.0), 13);
    }

    #[test]
    fn the_wheel_never_ends_and_stays_inside_the_window() {
        let count = tools::TOOLS.len() as i64;
        assert!(count as f32 > 2.0 * SHOWN, "a tool would show twice");
        assert_eq!(Tool::at(0).icon, Icon::Alfred);
        assert_eq!(Tool::at(-1).title, Tool::at(count - 1).title);
        assert_eq!(Tool::at(5 * count + 1).title, Tool::at(1).title);
        assert_eq!(centre_for(5.0, 900.0), OUTER + MARGIN);
        assert_eq!(centre_for(450.0, 900.0), 450.0);
        assert_eq!(centre_for(899.0, 900.0), 900.0 - OUTER - MARGIN);
        assert_eq!(centre_for(10.0, 300.0), 150.0);
    }
}
