use ardia_ui::icon_picker::symbols::SymbolWeight;
use ardia_ui::primitives::symbol_glyphs::{
    SymbolMask, SymbolRaster, ink_offset, set_symbol_renderer,
};

const TOOL: &str = "ARDIA_SHOT_SYMBOL_TOOL";

pub(super) fn use_the_system_symbols_when_a_tool_is_given() {
    if std::env::var_os(TOOL).is_some() {
        set_symbol_renderer(drawn_by_the_tool);
    }
}

fn appkit_weight(weight: SymbolWeight) -> f64 {
    match weight {
        SymbolWeight::Regular => 0.0,
        SymbolWeight::Medium => 0.23,
        SymbolWeight::Semibold => 0.3,
        SymbolWeight::Bold => 0.4,
    }
}

fn drawn_by_the_tool(raster: &SymbolRaster<'_>, fit: f32) -> Option<SymbolMask> {
    let tool = std::env::var_os(TOOL)?;
    let output = std::process::Command::new(tool)
        .arg(raster.name)
        .arg(raster.point_size.to_string())
        .arg(appkit_weight(raster.weight).to_string())
        .arg(raster.scale.to_string())
        .arg(fit.to_string())
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let bytes = output.stdout;
    let word = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    let real = |at: usize| -> Option<f32> {
        Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?) as f32)
    };
    let (wide, high) = (word(0)?, word(4)?);
    let (width, height) = (real(8)?, real(16)?);
    let alpha = bytes.get(24..)?.to_vec();
    (alpha.len() == wide * high).then(|| SymbolMask {
        pixels_wide: wide as u32,
        pixels_high: high as u32,
        ink_offset: ink_offset(&alpha, wide, high, raster.scale, width, height),
        alpha,
        width,
        height,
    })
}
