use crate::color::RgbaColor;
use crate::profile_theme::WindowTreatment;
use crate::theme_look::{PLAIN_PANELS, shows};

fn page_base(dark: bool) -> RgbaColor {
    if dark {
        RgbaColor::rgb8(36, 36, 36)
    } else {
        RgbaColor::WHITE
    }
}

impl WindowTreatment {
    pub fn page_background(&self) -> RgbaColor {
        self.content_fill
            .over(self.composite(0.5, 0.5, page_base(self.dark)))
            .opaque()
    }

    pub fn for_panels(&self) -> WindowTreatment {
        if !shows(PLAIN_PANELS) {
            return self.clone();
        }
        WindowTreatment {
            base_tint: crate::theme_file::base_roles(self.dark).panel.opaque(),
            gradient: None,
            gradient_opacity: 0.0,
            custom: None,
            ..self.clone()
        }
    }

    pub fn is_plain(&self) -> bool {
        self.base_tint.a >= 1.0 && self.gradient.is_none() && self.custom.is_none()
    }

    pub(crate) fn with_plain_pages(mut self) -> Self {
        if shows(PLAIN_PANELS) {
            self.content_fill = self.content_fill.over(page_base(self.dark)).opaque();
        }
        self
    }
}
