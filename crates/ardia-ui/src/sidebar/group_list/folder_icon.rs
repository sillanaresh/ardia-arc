use ardia_state::groups::{GroupColor, TabGroup};
use ardia_theme::RgbaColor;
use ardia_theme::layout::sidebar;
use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled};

use super::{folder_art, group_tint, has_own_icon};
use crate::primitives::favicon::{favicon_of, render_favicon};
use crate::sidebar::tab_row::row_id;
use crate::window::chrome::Chrome;

pub(crate) fn folder_or_icon(
    c: &Chrome,
    id: &str,
    icon: Option<&str>,
    color: Option<GroupColor>,
    open: bool,
) -> AnyElement {
    folder_or_icon_ajar(c, id, icon, color, open, false)
}

pub(crate) fn folder_or_icon_ajar(
    c: &Chrome,
    id: &str,
    icon: Option<&str>,
    color: Option<GroupColor>,
    open: bool,
    ajar: bool,
) -> AnyElement {
    let side = c.look.icon_points(sidebar::ROW_FAVICON);
    if let Some(icon) = icon.filter(|i| has_own_icon(Some(i))) {
        let favicon = c.resolve_favicon(favicon_of("", None, Some(icon), ""), &c.window.profile_id);
        return render_favicon(&favicon, side, c.p);
    }
    sidebar_folder_ajar(
        row_id("group-folder", id),
        c.look,
        c.state.settings.folder_style,
        color,
        open,
        ajar,
    )
}

pub(crate) fn sidebar_folder(
    id: gpui::ElementId,
    look: &crate::look::Look,
    style: ardia_state::settings::FolderStyle,
    color: Option<GroupColor>,
    open: bool,
) -> AnyElement {
    sidebar_folder_ajar(id, look, style, color, open, false)
}

fn sidebar_folder_ajar(
    id: gpui::ElementId,
    look: &crate::look::Look,
    style: ardia_state::settings::FolderStyle,
    color: Option<GroupColor>,
    open: bool,
    ajar: bool,
) -> AnyElement {
    let theme = &look.theme;
    let profile_tint = theme.power_up_hue();
    let arc = (super::arc_folders() && !look.dark && color.is_none())
        .then(|| arc_palette(&theme.window_tint))
        .flatten();
    let side = look.icon_points(sidebar::ROW_FAVICON);
    if let Some(palette) = arc {
        return gpui::div()
            .flex_none()
            .size(crate::scale::px(side))
            .flex()
            .items_center()
            .justify_center()
            .child(
                folder_art(id, open, look.icon_points(super::ARC_FOLDER_ART), palette)
                    .outline(super::ARC_FOLDER_OUTLINE)
                    .ajar(ajar),
            )
            .into_any_element();
    }
    let palette = folder_art::cached_palette(
        group_tint(color),
        look.dark,
        profile_tint,
        style,
        &theme.window_tint,
    );
    folder_art(id, open, side, palette)
        .ajar(ajar)
        .into_any_element()
}

pub(super) fn ghost_folder_art(
    c: &Chrome,
    group: &TabGroup,
) -> Option<crate::sidebar::drag::GhostArt> {
    if group.icon.as_deref().is_some_and(|i| has_own_icon(Some(i))) {
        return None;
    }
    let theme = &c.look.theme;
    let profile_tint = theme.power_up_hue();
    Some(crate::sidebar::drag::GhostArt::Folder {
        id: SharedString::from(format!("ghost-folder:{}", group.id)),
        side: c.look.icon_points(sidebar::ROW_FAVICON),
        palette: folder_art::cached_palette(
            group_tint(group.color),
            c.look.dark,
            profile_tint,
            c.state.settings.folder_style,
            &theme.window_tint,
        ),
    })
}

const ARC_STROKE_SATURATION: f32 = 0.89;
const ARC_FACE_SATURATION: f32 = 0.082;
const ARC_FLAP_MIX: f32 = 0.545;
const GREY_SPREAD: f32 = 0.01;

fn hue_and_saturation(color: RgbaColor) -> Option<(f32, f32)> {
    let high = color.r.max(color.g).max(color.b);
    let low = color.r.min(color.g).min(color.b);
    let spread = high - low;
    if spread < GREY_SPREAD || high <= 0.0 {
        return None;
    }
    let sector = if high == color.r {
        ((color.g - color.b) / spread).rem_euclid(6.0)
    } else if high == color.g {
        (color.b - color.r) / spread + 2.0
    } else {
        (color.r - color.g) / spread + 4.0
    };
    Some((sector * 60.0, spread / high))
}

fn from_hsv(hue: f32, saturation: f32, value: f32) -> RgbaColor {
    let chroma = value * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let floor = value - chroma;
    RgbaColor {
        r: r + floor,
        g: g + floor,
        b: b + floor,
        a: 1.0,
    }
}

fn mixed(from: RgbaColor, to: RgbaColor, amount: f32) -> RgbaColor {
    let lerp = |a: f32, b: f32| a + (b - a) * amount;
    RgbaColor {
        r: lerp(from.r, to.r),
        g: lerp(from.g, to.g),
        b: lerp(from.b, to.b),
        a: 1.0,
    }
}

fn strongest_hue(tints: &[RgbaColor]) -> Option<f32> {
    tints
        .iter()
        .filter_map(|tint| hue_and_saturation(*tint))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(hue, _)| hue)
}

pub(crate) fn arc_space_tint(tints: &[RgbaColor], saturation: f32) -> Option<RgbaColor> {
    strongest_hue(tints).map(|hue| from_hsv(hue, saturation, 1.0))
}

pub(crate) fn arc_blend_tint(
    tints: &[RgbaColor],
    toward_weaker: f32,
    saturation: f32,
    value: f32,
) -> Option<RgbaColor> {
    let mut ranked: Vec<_> = tints
        .iter()
        .map(|tint| (*tint, hue_and_saturation(*tint).map_or(0.0, |(_, s)| s)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let strong = ranked.first()?.0;
    let blend = ranked
        .get(1)
        .map_or(strong, |(weak, _)| mixed(strong, *weak, toward_weaker));
    hue_and_saturation(blend)
        .or_else(|| hue_and_saturation(strong))
        .map(|(hue, _)| from_hsv(hue, saturation, value))
}

pub(crate) fn arc_palette(tints: &[RgbaColor]) -> Option<folder_art::FolderPalette> {
    let hue = strongest_hue(tints)?;
    let stroke = from_hsv(hue, ARC_STROKE_SATURATION, 1.0);
    let face = from_hsv(hue, ARC_FACE_SATURATION, 1.0);
    let flap = mixed(face, stroke, ARC_FLAP_MIX);
    Some(folder_art::FolderPalette {
        stroke,
        face,
        inside_top: flap,
        inside_bottom: flap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte(value: f32) -> u8 {
        (value * 255.0).round() as u8
    }

    #[test]
    fn an_arc_folder_takes_the_gradients_hue_at_full_strength() {
        let lilac = RgbaColor {
            r: 223.0 / 255.0,
            g: 222.0 / 255.0,
            b: 252.0 / 255.0,
            a: 1.0,
        };
        let blush = RgbaColor {
            r: 253.0 / 255.0,
            g: 236.0 / 255.0,
            b: 237.0 / 255.0,
            a: 1.0,
        };
        let palette = arc_palette(&[blush, lilac]).expect("a tinted palette");
        let rgb = |c: RgbaColor| (byte(c.r), byte(c.g), byte(c.b));
        let (r, g, b) = rgb(palette.stroke);
        assert_eq!(b, 255);
        assert!(r < 45 && g < 40, "{:?}", rgb(palette.stroke));
        let (fr, _, fb) = rgb(palette.face);
        assert!(fr > 230 && fb == 255, "{:?}", rgb(palette.face));
        assert_eq!(palette.inside_top, palette.inside_bottom);
        let grey = RgbaColor {
            r: 0.5,
            g: 0.5,
            b: 0.5,
            a: 1.0,
        };
        assert!(arc_palette(&[grey]).is_none());
    }
}
