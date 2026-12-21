use std::sync::Arc;

use ardia_state::Action;
use ardia_state::actions::ProfilePatch;
use ardia_state::settings::SettingsPatch;
use gpui::WindowAppearance;

use super::theme_layout::wear;
use crate::UiHost as _;
use crate::look::{Look, Palette, note_liquid_glass_available};

const SPACES: [[f64; 3]; 2] = [[1.0, 0.45, 0.68], [0.2, 0.8, 0.45]];

fn in_space([r, g, b]: [f64; 3], glass: bool, appearance: WindowAppearance) -> Look {
    let host = crate::mock::MockUiHost::fresh();
    let window = host
        .open_window(ardia_state::windows::WindowKind::Main, None)
        .expect("a window");
    host.dispatch(Action::UpdateSettings {
        patch: SettingsPatch::new()
            .set("interfaceStyle", if glass { "glass" } else { "classic" })
            .set("glassTintWithTheme", true)
            .set("glassTintAmount", 1.0),
        from_sync: false,
    });
    let color = serde_json::json!({"a": 1, "r": r, "g": g, "b": b});
    let theme: ardia_theme::ProfileTheme = serde_json::from_value(serde_json::json!({
        "intensity": 1, "translucency": 0, "mode": "auto",
        "stops": [{"color": color, "x": 0.3, "y": 0.3}, {"color": color, "x": 0.7, "y": 0.7}]
    }))
    .expect("a theme");
    for profile in host.store().snapshot().profile_order.iter() {
        host.dispatch(Action::UpdateProfile {
            profile: profile.clone(),
            patch: ProfilePatch {
                theme: Some(Some(Arc::new(theme.clone()))),
                ..Default::default()
            },
        });
    }
    note_liquid_glass_available(glass);
    Look::new(&host.store().snapshot(), window.as_str(), appearance)
}

const THE_SPACES_OWN: [&str; 4] = [
    "Palette { page_css",
    "profile_name:",
    "pinned_selected_fill:",
    "tab_selected:",
];

fn differing(one: &Palette, other: &Palette) -> Vec<String> {
    let [one, other] = [one, other].map(|p| {
        format!("{p:?}")
            .split("}, ")
            .map(str::to_owned)
            .collect::<Vec<_>>()
    });
    one.into_iter()
        .zip(other)
        .filter(|(a, b)| a != b)
        .map(|(a, b)| format!("{a} / {b}"))
        .filter(|pair| !THE_SPACES_OWN.iter().any(|own| pair.starts_with(own)))
        .collect()
}

#[test]
fn a_space_colours_the_sidebar_and_leaves_every_panel_and_button_alone() {
    let _look = wear(serde_json::json!({"layout": {"show": ["plainPanels"]}}));
    for appearance in [WindowAppearance::Light, WindowAppearance::Dark] {
        for glass in [false, true] {
            let [pink, green] = SPACES.map(|space| in_space(space, glass, appearance));
            assert_ne!(pink.treatment, green.treatment);
            assert_eq!(pink.panels, green.panels);
            let tinted = differing(&pink.p, &green.p);
            assert!(
                tinted.is_empty(),
                "glass {glass}, {appearance:?}: {tinted:#?}"
            );
            assert!(pink.p.theme_backdrop.is_none(), "a plain panel has no blur");
            for fill in [pink.p.theme_panel, pink.p.glass_panel_tint, pink.p.card] {
                assert!(fill.s < 0.01, "{fill:?}");
            }
            assert_eq!(pink.p.theme_panel, pink.p.panel);
            assert!(pink.p.card.a > 0.99);
        }
    }
    note_liquid_glass_available(false);
}

#[test]
fn a_theme_without_plain_panels_keeps_the_spaces_colour_on_them() {
    let [pink, green] = SPACES.map(|space| in_space(space, false, WindowAppearance::Light));
    assert_ne!(pink.p.theme_panel, green.p.theme_panel);
    assert!(pink.p.theme_backdrop.is_some());
}
