use gpui_kit::{hsla, Hsla, Window, WindowAppearance};

#[derive(Clone, Copy)]
pub struct AppPalette {
    pub is_dark: bool,
    pub sidebar_bg: Hsla,
    pub sidebar_border: Hsla,
    pub content_bg: Hsla,
    pub toolbar_bg: Hsla,
    pub hairline: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub placeholder_bg: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub accent_bg: Hsla,
    pub accent_bg_hover: Hsla,
    pub hover_bg: Hsla,
    pub badge_bg: Hsla,
    pub segmented_bg: Hsla,
    pub segmented_active_bg: Hsla,
    pub about_bg: Hsla,
}

impl AppPalette {
    pub fn from_window(window: &Window) -> Self {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn light() -> Self {
        let sidebar_alpha = if cfg!(target_os = "macos") { 0.46 } else { 1.0 };
        let surface_alpha = if cfg!(target_os = "macos") { 0.96 } else { 1.0 };
        Self {
            is_dark: false,
            sidebar_bg: hsla(220.0 / 360.0, 0.16, 0.96, sidebar_alpha),
            sidebar_border: hsla(220.0 / 360.0, 0.14, 0.85, 0.65),
            content_bg: hsla(0.0, 0.0, 0.99, 1.0),
            toolbar_bg: hsla(0.0, 0.0, 1.0, surface_alpha),
            hairline: hsla(220.0 / 360.0, 0.14, 0.90, 0.95),
            card_bg: hsla(0.0, 0.0, 1.0, 1.0),
            card_border: hsla(220.0 / 360.0, 0.14, 0.88, 0.95),
            placeholder_bg: hsla(220.0 / 360.0, 0.14, 0.93, 1.0),
            text_primary: hsla(222.0 / 360.0, 0.35, 0.14, 1.0),
            text_secondary: hsla(220.0 / 360.0, 0.14, 0.34, 1.0),
            text_muted: hsla(220.0 / 360.0, 0.10, 0.48, 1.0),
            accent: hsla(211.0 / 360.0, 0.95, 0.52, 1.0),
            accent_text: hsla(211.0 / 360.0, 0.92, 0.42, 1.0),
            accent_bg: hsla(211.0 / 360.0, 0.95, 0.52, 0.13),
            accent_bg_hover: hsla(211.0 / 360.0, 0.95, 0.52, 0.17),
            hover_bg: hsla(220.0 / 360.0, 0.15, 0.0, 0.05),
            badge_bg: hsla(220.0 / 360.0, 0.16, 0.94, 1.0),
            segmented_bg: hsla(220.0 / 360.0, 0.16, 0.93, 1.0),
            segmented_active_bg: hsla(0.0, 0.0, 1.0, 1.0),
            about_bg: hsla(0.0, 0.0, 0.98, surface_alpha),
        }
    }

    pub fn dark() -> Self {
        let sidebar_alpha = if cfg!(target_os = "macos") { 0.50 } else { 1.0 };
        let surface_alpha = if cfg!(target_os = "macos") { 0.96 } else { 1.0 };
        Self {
            is_dark: true,
            sidebar_bg: hsla(222.0 / 360.0, 0.14, 0.13, sidebar_alpha),
            sidebar_border: hsla(220.0 / 360.0, 0.12, 0.24, 0.65),
            content_bg: hsla(222.0 / 360.0, 0.14, 0.11, 1.0),
            toolbar_bg: hsla(222.0 / 360.0, 0.14, 0.13, surface_alpha),
            hairline: hsla(220.0 / 360.0, 0.12, 0.20, 0.95),
            card_bg: hsla(222.0 / 360.0, 0.14, 0.15, 1.0),
            card_border: hsla(220.0 / 360.0, 0.12, 0.24, 0.95),
            placeholder_bg: hsla(222.0 / 360.0, 0.14, 0.17, 1.0),
            text_primary: hsla(210.0 / 360.0, 0.20, 0.94, 1.0),
            text_secondary: hsla(215.0 / 360.0, 0.14, 0.76, 1.0),
            text_muted: hsla(215.0 / 360.0, 0.10, 0.58, 1.0),
            accent: hsla(211.0 / 360.0, 0.95, 0.58, 1.0),
            accent_text: hsla(211.0 / 360.0, 0.95, 0.68, 1.0),
            accent_bg: hsla(211.0 / 360.0, 0.95, 0.58, 0.20),
            accent_bg_hover: hsla(211.0 / 360.0, 0.95, 0.58, 0.26),
            hover_bg: hsla(0.0, 0.0, 1.0, 0.07),
            badge_bg: hsla(222.0 / 360.0, 0.14, 0.20, 1.0),
            segmented_bg: hsla(222.0 / 360.0, 0.14, 0.18, 1.0),
            segmented_active_bg: hsla(222.0 / 360.0, 0.14, 0.26, 1.0),
            about_bg: hsla(222.0 / 360.0, 0.14, 0.14, surface_alpha),
        }
    }
}
