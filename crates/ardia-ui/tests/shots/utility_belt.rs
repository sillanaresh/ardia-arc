use std::time::Duration;

use super::*;
use ardia_ui::window::utility_belt::{PART, RING, STEP};
use gpui::{ScrollDelta, ScrollEvent};

const WIDTH: f32 = 1280.0;

fn on_the_wheel(centre: f32, slot: f32) -> Point<Pixels> {
    let angle = (slot * STEP).to_radians();
    Point {
        x: Pixels::from(WIDTH - RING * angle.cos()),
        y: Pixels::from(centre + RING * angle.sin()),
    }
}

fn glide(shot: &mut Shot) {
    shot.cx.advance_clock(Duration::from_millis(400));
    shot.settle();
}

fn shoot(appearance: &str, name: &str) {
    let mut shot = Shot::open(|host, window| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("appearance", appearance)
                .set("addressBar", "sidebar")
                .set("pageFrame", 0),
            from_sync: false,
        });
        if appearance == "light" {
            sidebar::arc_space(host);
        }
        sidebar::arc_tabs(host, window);
    });
    shot.cx
        .update_window(shot.handle, |_, window, _| {
            window.resize(gpui::size(Pixels::from(WIDTH), Pixels::from(720.0)))
        })
        .expect("the window resizes");
    shot.settle();
    offer_the_highlight(&mut shot);
    shot.film_frame(name, 4, 1280, 720);
    shot.pointer(Point {
        x: Pixels::from(900.0),
        y: Pixels::from(360.0),
    });
    shot.pointer(Point {
        x: Pixels::from(WIDTH - 1.0),
        y: Pixels::from(360.0),
    });
    glide(&mut shot);
    shot.film_frame(name, 0, 1280, 720);
    shot.pointer(on_the_wheel(360.0, -2.0));
    glide(&mut shot);
    shot.film_frame(name, 1, 1280, 720);
    let beside = on_the_wheel(360.0, 0.0);
    shot.pointer(beside);
    for _ in 0..4 {
        scroll(
            &mut shot,
            beside,
            ScrollDelta::Lines(gpui::point(0.0, -1.0)),
        );
        glide(&mut shot);
    }
    shot.film_frame(name, 2, 1280, 720);
    input::click(&mut shot, beside, 1);
    glide(&mut shot);
    shot.film_frame(name, 3, 1280, 720);
}

fn offer_the_highlight(shot: &mut Shot) {
    let tab = shot
        .host
        .store()
        .snapshot()
        .active_tab(shot.window.as_str())
        .map(|tab| tab.id.clone())
        .expect("the open tab");
    shot.host.offer_highlight(tab.clone(), true);
    shot.host.set_page_selection(
        tab,
        Some(ardia_ui::site::model::PageSelection {
            text: "a few words".into(),
            rect: ardia_ui::site::model::SelectionRect {
                x: 300.0,
                y: 200.0,
                width: 90.0,
                height: 18.0,
            },
        }),
    );
    shot.host
        .signal()
        .emit(ardia_ui::host_data::HostTopics::SITE);
    glide(shot);
}

fn scroll(shot: &mut Shot, at: Point<Pixels>, delta: ScrollDelta) {
    shot.cx
        .update_window(shot.handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: at,
                    delta,
                    ..ScrollEvent::default()
                }),
                cx,
            );
        })
        .expect("the window is open");
}

pub(super) fn shoot_the_utility_belt() {
    let mut parsed = ardia_theme::theme_file::parse_theme_file("arc.json", sidebar::ARC_THEME);
    parsed
        .look
        .get_or_insert_with(Default::default)
        .shown
        .push(PART.to_owned());
    ardia_theme::theme_file::set_base_theme(parsed.roles.clone());
    ardia_theme::theme_look::set_active_look(parsed.look);
    shoot("light", "belt-light");
    ardia_theme::theme_file::set_base_theme(None);
    shoot("dark", "belt-dark");
    ardia_theme::theme_look::set_active_look(None);
}
