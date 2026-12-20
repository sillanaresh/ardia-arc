pub mod tools;

use std::time::{Duration, Instant};

use ardia_state::commands::Command;
use gpui::{
    AnyElement, Context, DispatchPhase, FontWeight, InteractiveElement, IntoElement,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, canvas, deferred, div,
};

use crate::content::web_slot::page_hole_shell;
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

use tools::{Pick, Run, Tool};

pub const PART: &str = "utilityBelt";
pub const OUTER: f32 = 148.0;
pub const BAND: f32 = 54.0;
pub const RING: f32 = OUTER - BAND / 2.0;
pub const BUTTON: f32 = 44.0;
pub const GLYPH: f32 = 20.0;
pub const ALFRED: f32 = 62.0;
pub const ALFRED_IN: f32 = 41.0;
pub const ALFRED_REACH: f32 = 48.0;
pub const ALFRED_GLYPH: f32 = 42.0;
pub const TAG: f32 = 36.0;
pub const TAG_ACROSS: f32 = 158.0;
pub const TAG_DOWN: f32 = 172.0;
pub const STEP: f32 = 25.0;
pub const SHOWN: f32 = 3.9;
pub const LAST_ANGLE: f32 = 75.0;
pub const GONE_ANGLE: f32 = 95.0;
pub const MARGIN: f32 = 44.0;
pub const SLACK: f32 = 38.0;
pub const THIN_EDGE: f32 = 3.0;
pub const WIDE_EDGE: f32 = 12.0;
pub const ROLL_STEPS: f32 = 2.2;
pub const HINT: f32 = 44.0;
pub const HINT_WIDTH: f32 = 3.0;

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
    OnTag(bool),
    Scrolled { steps: f32, smooth: bool },
    Press(Option<Pick>),
}

pub struct UtilityBelt {
    open: Motion,
    turn: Motion,
    chosen: Motion,
    alfred: Motion,
    centre: f32,
    edge: f32,
    at_edge: bool,
    on_tag: bool,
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
            alfred: Motion::rest(1.0),
            centre: 0.0,
            edge: 0.0,
            at_edge: false,
            on_tag: false,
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

pub fn pick_toward(turn: f32, dx: f32, dy: f32) -> Pick {
    if (dx + ALFRED_IN).hypot(dy) < ALFRED_REACH || dx > -WIDE_EDGE && dy.abs() < ALFRED {
        return Pick::Alfred;
    }
    let angle = dy.atan2(-dx).to_degrees().clamp(-LAST_ANGLE, LAST_ANGLE);
    Pick::Tool((turn + angle / STEP).round() as i64)
}

pub fn visible(angle: f32) -> f32 {
    ((GONE_ANGLE - angle.abs()) / (GONE_ANGLE - LAST_ANGLE)).clamp(0.0, 1.0)
}

fn around(angle: f32, across: f32, down: f32) -> (f32, f32) {
    let angle = angle.to_radians();
    (-across * angle.cos(), down * angle.sin())
}

impl UtilityBelt {
    pub fn is_open(&self) -> bool {
        self.open.target() > 0.5
    }

    pub fn running(&self, now: Instant) -> bool {
        [&self.open, &self.turn, &self.chosen, &self.alfred]
            .iter()
            .any(|motion| motion.running(now))
    }

    pub fn picked(&self) -> Pick {
        if self.alfred.target() > 0.5 {
            Pick::Alfred
        } else {
            Pick::Tool(self.chosen.target() as i64)
        }
    }

    fn choose(&mut self, width: f32, still: bool, now: Instant) -> bool {
        let (x, y) = self.pointer;
        let pick = pick_toward(self.turn.target(), x - width, y - self.centre);
        let was = self.picked();
        if pick == was || self.on_tag {
            return false;
        }
        let time = if still { Duration::ZERO } else { GLIDE };
        match (was, pick) {
            (_, Pick::Alfred) => self.alfred.go(1.0, time, Curve::EaseOut, now),
            (Pick::Alfred, Pick::Tool(slot)) => {
                self.chosen.snap(slot as f32);
                self.alfred.go(0.0, time, Curve::EaseOut, now);
            }
            (Pick::Tool(_), Pick::Tool(slot)) => {
                self.chosen.go(slot as f32, time, Curve::EaseOut, now);
            }
        }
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
            BeltMsg::OnTag(over) => self.belt.on_tag = over,
            BeltMsg::Scrolled { steps, smooth } => self.belt_scrolled(steps, smooth, window, cx),
            BeltMsg::Press(pick) => self.belt_press(pick, window, cx),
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
        if !self.belt.on_tag && (x - width).hypot(y - self.belt.centre) > OUTER + SLACK {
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
        self.belt.alfred.snap(1.0);
        self.belt.on_tag = false;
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

    fn belt_press(&mut self, pick: Option<Pick>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.belt.is_open() {
            return;
        }
        let tool = Tool::of(pick.unwrap_or(self.belt.picked()));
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
        let open = self.belt.open.value(motion_clock::now());
        if open > 0.0 {
            let page = self.active_tab();
            let ready = |tool: &Tool| tool.ready(c.state, page.as_deref());
            let chosen = Tool::of(self.belt.picked());
            let note = chosen.note(c.state, ready(chosen), cx);
            return Some(wheel(c, &self.belt, open, &ready, note));
        }
        let gap = c.layout.frame.inset;
        (on() && !c.layout.trailing && gap >= 2.0 * HINT_WIDTH).then(|| hint(c, gap))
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

fn round(side: f32, (x, y): (f32, f32)) -> gpui::Div {
    div()
        .absolute()
        .left(px(x - side / 2.0))
        .top(px(y - side / 2.0))
        .size(px(side))
        .rounded(px(side / 2.0))
}

fn hint(c: &Chrome, gap: f32) -> AnyElement {
    div()
        .absolute()
        .right(px((gap - HINT_WIDTH) / 2.0))
        .top(px((c.layout.height - HINT) / 2.0))
        .w(px(HINT_WIDTH))
        .h(px(HINT))
        .rounded(px(HINT_WIDTH / 2.0))
        .bg(c.p.text_tab.opacity(0.22))
        .into_any_element()
}

fn wheel(
    c: &Chrome,
    belt: &UtilityBelt,
    open: f32,
    ready: &dyn Fn(&Tool) -> bool,
    note: Option<String>,
) -> AnyElement {
    let now = motion_clock::now();
    let dark = c.p.surface_dark;
    let shade = |light: (f32, f32), night: (f32, f32)| {
        let (saturation, value) = if dark { night } else { light };
        tint(c, saturation, value).unwrap_or(c.p.popover_fill)
    };
    let ink = if dark {
        shade((0.0, 1.0), (0.05, 0.97))
    } else {
        c.p.text_tab
    };
    let paper = shade((0.0, 1.0), (0.4, 0.17));
    let line = ink.opacity(if dark { 0.14 } else { 0.12 });
    let glow = if dark {
        gpui::black().opacity(0.5)
    } else {
        shade((0.6, 0.55), (0.6, 0.55)).opacity(0.24)
    };
    let alfred = belt.alfred.value(now);
    let picked = belt.picked();
    let chosen = Tool::of(picked);
    let turn = belt.turn.value(now) - (1.0 - open) * ROLL_STEPS;
    let slots = (turn - SHOWN).ceil() as i64..=(turn + SHOWN).floor() as i64;
    let angle_of = |slot: f32| (slot - turn) * STEP;
    let spot = belt.chosen.value(now);
    let filled = |tool: &Tool| if ready(tool) { 1.0 } else { 0.35 };
    let here = angle_of(spot);
    let mark = round(BUTTON, around(here, RING, RING))
        .debug_selector(|| "utility-belt-chosen".into())
        .bg(ink.opacity((1.0 - alfred) * visible(here) * filled(Tool::at(spot.round() as i64))));
    let tools = slots.map(|slot| {
        let tool = Tool::at(slot);
        let angle = angle_of(slot as f32);
        let strength = visible(angle) * if ready(tool) { 1.0 } else { 0.35 };
        let cover = (1.0 - (slot as f32 - spot).abs()).max(0.0) * (1.0 - alfred);
        let color = ink.blend(paper.opacity(cover)).opacity(strength.max(cover));
        button(c, Pick::Tool(slot), BUTTON, around(angle, RING, RING))
            .child(icon(tool.icon, GLYPH, color).centres_ink())
    });
    let press = |id: &'static str| {
        let emit = c.emit.clone();
        PushButton::surface(id, chosen.label(), move |_, window, cx| {
            emit.send(Msg::Belt(BeltMsg::Press(None)), window, cx);
        })
        .absolute()
        .occlude()
    };
    let scroll = c.emit.clone();
    let disc = press("utility-belt")
        .debug_selector(|| "utility-belt".into())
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
        .left(px(-OUTER))
        .top(px(-OUTER))
        .size(px(2.0 * OUTER))
        .rounded(px(OUTER))
        .bg(shade((0.03, 1.0), (0.25, 0.16)).opacity(0.9))
        .shadow(vec![shadow(glow, 10.0, 34.0)]);
    let band = round(2.0 * OUTER, (0.0, 0.0))
        .border(px(BAND))
        .border_color(shade((0.065, 0.99), (0.27, 0.31)));
    let rims = [OUTER, OUTER - BAND].map(|radius| {
        round(2.0 * radius, (0.0, 0.0))
            .border(px(0.75))
            .border_color(line)
    });
    let butler = button(c, Pick::Alfred, ALFRED, (-ALFRED_IN, 0.0))
        .rounded(px(ALFRED / 2.0))
        .bg(shade((0.0, 1.0), (0.24, 0.42)).blend(ink.opacity(alfred)))
        .shadow(vec![shadow(glow, 4.0, 16.0), shadow(line, 0.0, 1.0)])
        .child(icon(
            Icon::AlfredBadge,
            ALFRED_GLYPH,
            ink.blend(paper.opacity(alfred)),
        ));
    let beside = match picked {
        Pick::Alfred => 0.0,
        Pick::Tool(_) => here,
    };
    let (tag_x, tag_y) = around(beside, TAG_ACROSS, TAG_DOWN);
    let hover = c.emit.clone();
    let tag = press("utility-belt-tag")
        .debug_selector(|| "utility-belt-tag".into())
        .on_hover(move |over, window, cx| {
            hover.send(Msg::Belt(BeltMsg::OnTag(*over)), window, cx);
        })
        .right(px(-tag_x))
        .top(px(tag_y - TAG / 2.0))
        .h(px(TAG))
        .rounded(px(TAG / 2.0))
        .pl(px(15.0))
        .pr(px(14.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .whitespace_nowrap()
        .opacity(open)
        .bg(ink)
        .text_color(paper)
        .text_size(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .shadow(vec![shadow(glow, 6.0, 20.0)])
        .child(SharedString::from(chosen.title))
        .children(note.map(|note| {
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(paper.opacity(0.66))
                .child(SharedString::from(note))
        }));
    let body = div()
        .absolute()
        .left(px(c.layout.width + (1.0 - open) * (OUTER + MARGIN)))
        .top(px(belt.centre))
        .size_0()
        .child(page_hole_shell(disc, OUTER))
        .child(band)
        .children(rims)
        .child(mark)
        .children(tools)
        .child(butler)
        .child(page_hole_shell(tag, TAG / 2.0));
    deferred(body).with_priority(2).into_any_element()
}

fn button(c: &Chrome, pick: Pick, side: f32, (x, y): (f32, f32)) -> gpui::Stateful<gpui::Div> {
    let emit = c.emit.clone();
    let id = match pick {
        Pick::Alfred => 0,
        Pick::Tool(slot) => 1 + slot.rem_euclid(1 << 20) as usize,
    };
    PushButton::surface(
        ("utility-belt-tool", id),
        Tool::of(pick).label(),
        move |_, window, cx| {
            cx.stop_propagation();
            emit.send(Msg::Belt(BeltMsg::Press(Some(pick))), window, cx);
        },
    )
    .absolute()
    .left(px(x - side / 2.0))
    .top(px(y - side / 2.0))
    .size(px(side))
    .flex()
    .items_center()
    .justify_center()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_picks_alfred_in_the_middle_and_tools_around() {
        let toward = |turn, angle: f32| {
            let (x, y) = around(angle, RING, RING);
            pick_toward(turn, x, y)
        };
        assert_eq!(pick_toward(0.0, -2.0, 4.0), Pick::Alfred);
        assert_eq!(pick_toward(14.0, -ALFRED_IN, 20.0), Pick::Alfred);
        assert_eq!(toward(0.0, 0.0), Pick::Tool(0));
        assert_eq!(toward(0.0, 26.0), Pick::Tool(1));
        assert_eq!(toward(0.0, -74.0), Pick::Tool(-3));
        assert_eq!(pick_toward(0.0, 0.0, 120.0), Pick::Tool(3));
        assert_eq!(toward(14.4, 0.0), Pick::Tool(14));
        assert_eq!(toward(14.0, -25.0), Pick::Tool(13));
    }

    #[test]
    fn the_wheel_never_ends_and_stays_inside_the_window() {
        let count = tools::TOOLS.len() as i64;
        assert!(count as f32 > 2.0 * SHOWN, "a tool would show twice");
        assert_eq!(Tool::at(-1).title, Tool::at(count - 1).title);
        assert_eq!(Tool::at(5 * count + 1).title, Tool::at(1).title);
        assert_eq!(centre_for(5.0, 900.0), OUTER + MARGIN);
        assert_eq!(centre_for(450.0, 900.0), 450.0);
        assert_eq!(centre_for(899.0, 900.0), 900.0 - OUTER - MARGIN);
        assert_eq!(centre_for(10.0, 300.0), 150.0);
    }
}
