// SPDX-License-Identifier: AGPL-3.0-or-later
//! Design system tokens and iced 0.13 widget styles aligned with the Sylvode /
//! Ramflux "Grok Titanium" (Palette F) specification.

use iced::widget::{button, checkbox, container, overlay::menu, pick_list, text_editor, text_input};
use iced::{Border, Color, Shadow, Theme, Vector};

pub const SIDEBAR_WIDTH: f32 = 264.0;
pub const RADIUS_XS: f32 = 4.0;
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_CARD: f32 = 10.0;
pub const RADIUS_DIALOG: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn from_env() -> Self {
        if let Ok(v) = std::env::var("FLUXPEER_THEME") {
            if v.eq_ignore_ascii_case("dark") {
                return Self::Dark;
            }
            if v.eq_ignore_ascii_case("light") {
                return Self::Light;
            }
        }
        Self::System
    }

    pub fn is_dark(self) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => detect_system_dark(),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "theme_system",
            Self::Light => "theme_light",
            Self::Dark => "theme_dark",
        }
    }
}

pub fn detect_system_dark() -> bool {
    #[cfg(target_os = "macos")]
    {
        return std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("Dark"))
            .unwrap_or(false);
    }
    #[allow(unreachable_code)]
    false
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    )
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color::from_rgba(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
        a,
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub nav: Color,
    pub surface: Color,
    pub surface_white: Color,
    pub overlay: Color,
    pub input: Color,
    pub selected: Color,
    pub text: Color,
    pub secondary: Color,
    pub control: Color,
    pub primary: Color,
    pub primary_hover: Color,
    pub primary_active: Color,
    pub on_primary: Color,
    pub line_soft: Color,
    pub line: Color,
    pub line_nav: Color,
    pub overlay_border: Color,
    pub line_strong: Color,
    pub input_border: Color,
    pub focus: Color,
    pub success: Color,
    pub success_bg: Color,
    pub warning: Color,
    pub warning_bg: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub danger_bg: Color,
    pub danger_bg_hover: Color,
    pub on_danger: Color,
    pub row_hover: Color,
    pub row_active_border: Color,
    pub shadow: Color,
}

pub const LIGHT: Palette = Palette {
    bg: rgb(0xF7F8FA),
    nav: rgb(0xEFF1F5),
    surface: rgb(0xE7EAF0),
    surface_white: rgb(0xFFFFFF),
    overlay: rgb(0xFFFFFF),
    input: rgb(0xFFFFFF),
    selected: rgb(0xDFE4EC),
    text: rgb(0x0F1115),
    secondary: rgb(0x525866),
    control: rgb(0x666D7C),
    primary: rgb(0x0F1115),
    primary_hover: rgb(0x1F2430),
    primary_active: rgb(0x161920),
    on_primary: rgb(0xFFFFFF),
    line_soft: rgb(0xE6EAF1),
    line: rgb(0xD5DBE5),
    line_nav: rgb(0xD2D8E3),
    overlay_border: rgb(0xD2D8E3),
    line_strong: rgb(0xBAC2D0),
    input_border: rgb(0x7E8696),
    focus: rgb(0x0F1115),
    success: rgb(0x16794F),
    success_bg: rgb(0xE6F4EC),
    warning: rgb(0xB25E09),
    warning_bg: rgb(0xFDF2E2),
    danger: rgb(0xC62828),
    danger_hover: rgb(0xAE2020),
    danger_bg: rgb(0xFDECEC),
    danger_bg_hover: rgb(0xFADADA),
    on_danger: rgb(0xFFFFFF),
    row_hover: rgba(0x0F1115, 0.05),
    row_active_border: rgba(0x0F1115, 0.15),
    shadow: rgba(0x000000, 0.12),
};

pub const DARK: Palette = Palette {
    bg: rgb(0x0A0B0E),
    nav: rgb(0x111318),
    surface: rgb(0x181B22),
    surface_white: rgb(0x1E222B),
    overlay: rgb(0x1E222B),
    input: rgb(0x151820),
    selected: rgb(0x262B36),
    text: rgb(0xF5F7FA),
    secondary: rgb(0x98A0AE),
    control: rgb(0x8B93A3),
    primary: rgb(0xF5F7FA),
    primary_hover: rgb(0xE6EAF2),
    primary_active: rgb(0xEDF0F5),
    on_primary: rgb(0x0A0B0E),
    line_soft: rgb(0x1C2029),
    line: rgb(0x272C37),
    line_nav: rgb(0x222732),
    overlay_border: rgb(0x323846),
    line_strong: rgb(0x3E4554),
    input_border: rgb(0x626B7D),
    focus: rgb(0xF5F7FA),
    success: rgb(0x34C77B),
    success_bg: rgb(0x11261B),
    warning: rgb(0xF0A33A),
    warning_bg: rgb(0x2B2010),
    danger: rgb(0xF05252),
    danger_hover: rgb(0xDC4242),
    danger_bg: rgb(0x2E1618),
    danger_bg_hover: rgb(0x3C1D20),
    on_danger: rgb(0x0A0B0E),
    row_hover: rgba(0xF5F7FA, 0.08),
    row_active_border: rgba(0xF5F7FA, 0.22),
    shadow: rgba(0x000000, 0.48),
};

thread_local! {
    static DARK_ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn set_dark(v: bool) {
    DARK_ACTIVE.with(|d| d.set(v));
}

pub fn is_dark() -> bool {
    DARK_ACTIVE.with(|d| d.get())
}

pub fn p() -> Palette {
    if is_dark() { DARK } else { LIGHT }
}

pub fn iced_theme(dark: bool) -> Theme {
    let pal = if dark { DARK } else { LIGHT };
    Theme::custom(
        if dark { "fluxpeer-titanium-dark" } else { "fluxpeer-titanium-light" }.to_string(),
        iced::theme::Palette {
            background: pal.bg,
            text: pal.text,
            primary: pal.primary,
            success: pal.success,
            danger: pal.danger,
        },
    )
}

// ---- Container styles ----

pub fn card_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.surface_white.into()),
        border: Border { color: pal.line, width: 1.0, radius: RADIUS_CARD.into() },
        ..Default::default()
    }
}

pub fn dialog_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.overlay.into()),
        border: Border { color: pal.overlay_border, width: 1.0, radius: RADIUS_DIALOG.into() },
        shadow: Shadow { color: pal.shadow, offset: Vector::new(0.0, 8.0), blur_radius: 24.0 },
        ..Default::default()
    }
}

pub fn sidebar_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.nav.into()),
        border: Border { color: pal.line_nav, width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

pub fn tip_bar_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.surface.into()),
        border: Border { color: pal.line, width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

pub fn warn_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.warning_bg.into()),
        border: Border { color: pal.line_soft, width: 1.0, radius: RADIUS_SM.into() },
        ..Default::default()
    }
}

pub fn danger_notice_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.danger_bg.into()),
        border: Border { color: pal.line_soft, width: 1.0, radius: RADIUS_SM.into() },
        ..Default::default()
    }
}

pub fn segmented_track_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.surface.into()),
        border: Border { color: pal.line_soft, width: 1.0, radius: RADIUS_SM.into() },
        ..Default::default()
    }
}

pub fn chip_success_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.success_bg.into()),
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn chip_warning_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.warning_bg.into()),
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn chip_danger_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.danger_bg.into()),
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn chip_neutral_style(_t: &Theme) -> container::Style {
    let pal = p();
    container::Style {
        background: Some(pal.surface.into()),
        border: Border { color: pal.line_strong, width: 1.0, radius: RADIUS_MD.into() },
        ..Default::default()
    }
}

// ---- Button styles ----

pub fn primary_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let (bg, fg) = match s {
        button::Status::Hovered => (pal.primary_hover, pal.on_primary),
        button::Status::Pressed => (pal.primary_active, pal.on_primary),
        button::Status::Disabled => (pal.surface, pal.control),
        button::Status::Active => (pal.primary, pal.on_primary),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: fg,
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn secondary_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let (bg, fg, border_c) = match s {
        button::Status::Hovered | button::Status::Pressed => (pal.selected, pal.text, pal.text),
        button::Status::Disabled => (pal.surface, pal.control, pal.line),
        button::Status::Active => (pal.surface_white, pal.text, pal.line_strong),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: fg,
        border: Border { color: border_c, width: 1.0, radius: RADIUS_MD.into() },
        ..Default::default()
    }
}

pub fn quiet_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = match s {
        button::Status::Hovered | button::Status::Pressed => pal.selected,
        _ => pal.surface,
    };
    let fg = if matches!(s, button::Status::Disabled) { pal.control } else { pal.text };
    button::Style {
        background: Some(bg.into()),
        text_color: fg,
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn ghost_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = if matches!(s, button::Status::Hovered | button::Status::Pressed) {
        Some(pal.surface.into())
    } else {
        None
    };
    button::Style {
        background: bg,
        text_color: if matches!(s, button::Status::Hovered | button::Status::Pressed) {
            pal.text
        } else {
            pal.secondary
        },
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn danger_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = match s {
        button::Status::Hovered | button::Status::Pressed => pal.danger_hover,
        button::Status::Disabled => pal.surface,
        button::Status::Active => pal.danger,
    };
    let fg = if matches!(s, button::Status::Disabled) { pal.control } else { pal.on_danger };
    button::Style {
        background: Some(bg.into()),
        text_color: fg,
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn danger_quiet_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = match s {
        button::Status::Hovered | button::Status::Pressed => pal.danger_bg_hover,
        _ => pal.danger_bg,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: pal.danger,
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn segment_active_btn(_t: &Theme, _s: button::Status) -> button::Style {
    let pal = p();
    let (bg, border) = if is_dark() {
        (pal.selected, Border { color: pal.line_strong, width: 1.0, radius: RADIUS_XS.into() })
    } else {
        (pal.surface_white, Border { color: pal.line, width: 1.0, radius: RADIUS_XS.into() })
    };
    button::Style {
        background: Some(bg.into()),
        text_color: pal.text,
        border,
        ..Default::default()
    }
}

pub fn segment_inactive_btn(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = if matches!(s, button::Status::Hovered | button::Status::Pressed) {
        Some(pal.row_hover.into())
    } else {
        None
    };
    button::Style {
        background: bg,
        text_color: pal.secondary,
        border: Border { radius: RADIUS_XS.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn row_selected(_t: &Theme, _s: button::Status) -> button::Style {
    let pal = p();
    button::Style {
        background: Some(pal.selected.into()),
        text_color: pal.primary,
        border: Border { color: pal.row_active_border, width: 1.0, radius: RADIUS_MD.into() },
        ..Default::default()
    }
}

pub fn row_plain(_t: &Theme, s: button::Status) -> button::Style {
    let pal = p();
    let bg = if matches!(s, button::Status::Hovered | button::Status::Pressed) {
        Some(pal.row_hover.into())
    } else {
        None
    };
    button::Style {
        background: bg,
        text_color: pal.text,
        border: Border { radius: RADIUS_MD.into(), ..Default::default() },
        ..Default::default()
    }
}

// ---- Form control styles ----

pub fn input_style(_t: &Theme, s: text_input::Status) -> text_input::Style {
    let pal = p();
    let border = match s {
        text_input::Status::Focused => Border { color: pal.focus, width: 2.0, radius: RADIUS_MD.into() },
        text_input::Status::Hovered => Border { color: pal.secondary, width: 1.0, radius: RADIUS_MD.into() },
        _ => Border { color: pal.input_border, width: 1.0, radius: RADIUS_MD.into() },
    };
    text_input::Style {
        background: pal.input.into(),
        border,
        icon: pal.secondary,
        placeholder: pal.control,
        value: pal.text,
        selection: pal.selected,
    }
}

pub fn editor_style(_t: &Theme, s: text_editor::Status) -> text_editor::Style {
    let pal = p();
    let border = match s {
        text_editor::Status::Focused => Border { color: pal.focus, width: 2.0, radius: RADIUS_CARD.into() },
        text_editor::Status::Hovered => Border { color: pal.secondary, width: 1.0, radius: RADIUS_CARD.into() },
        _ => Border { color: pal.input_border, width: 1.0, radius: RADIUS_CARD.into() },
    };
    text_editor::Style {
        background: pal.input.into(),
        border,
        icon: pal.secondary,
        placeholder: pal.control,
        value: pal.text,
        selection: pal.selected,
    }
}

pub fn check_style(_t: &Theme, s: checkbox::Status) -> checkbox::Style {
    let pal = p();
    let checked = matches!(
        s,
        checkbox::Status::Active { is_checked: true }
            | checkbox::Status::Hovered { is_checked: true }
            | checkbox::Status::Disabled { is_checked: true }
    );
    let disabled = matches!(s, checkbox::Status::Disabled { .. });
    let hovered = matches!(s, checkbox::Status::Hovered { .. });
    let (bg, icon_color, border_color) = if disabled {
        (if checked { pal.control } else { pal.surface }, pal.on_primary, pal.line_strong)
    } else if checked {
        let fill = if hovered { pal.primary_hover } else { pal.primary };
        (fill, pal.on_primary, fill)
    } else {
        (pal.input, pal.on_primary, if hovered { pal.text } else { pal.control })
    };
    checkbox::Style {
        background: bg.into(),
        icon_color,
        border: Border { color: border_color, width: 1.0, radius: RADIUS_XS.into() },
        text_color: Some(if disabled { pal.control } else { pal.text }),
    }
}

pub fn pick_list_style(_t: &Theme, s: pick_list::Status) -> pick_list::Style {
    let pal = p();
    let (bg, border) = match s {
        pick_list::Status::Opened => (
            pal.input,
            Border { color: pal.focus, width: 2.0, radius: RADIUS_MD.into() },
        ),
        pick_list::Status::Hovered => (
            pal.surface_white,
            Border { color: pal.secondary, width: 1.0, radius: RADIUS_MD.into() },
        ),
        pick_list::Status::Active => (
            pal.input,
            Border { color: pal.input_border, width: 1.0, radius: RADIUS_MD.into() },
        ),
    };
    pick_list::Style {
        text_color: pal.text,
        placeholder_color: pal.control,
        handle_color: pal.secondary,
        background: bg.into(),
        border,
    }
}

pub fn pick_list_menu_style(_t: &Theme) -> menu::Style {
    let pal = p();
    menu::Style {
        text_color: pal.text,
        background: pal.overlay.into(),
        border: Border { color: pal.overlay_border, width: 1.0, radius: RADIUS_DIALOG.into() },
        selected_text_color: pal.primary,
        selected_background: pal.selected.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel_luminance(c: Color) -> f32 {
        fn lin(ch: f32) -> f32 {
            if ch <= 0.03928 { ch / 12.92 } else { ((ch + 0.055) / 1.055).powf(2.4) }
        }
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let la = rel_luminance(a);
        let lb = rel_luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn titanium_palettes_meet_wcag_aa_contrast() {
        for (name, pal) in [("light", LIGHT), ("dark", DARK)] {
            assert!(contrast(pal.text, pal.bg) >= 12.0, "{name}: text on bg");
            assert!(contrast(pal.text, pal.surface_white) >= 10.0, "{name}: text on card");
            assert!(contrast(pal.secondary, pal.bg) >= 4.5, "{name}: secondary on bg");
            assert!(contrast(pal.secondary, pal.surface_white) >= 4.5, "{name}: secondary on card");
            assert!(contrast(pal.on_primary, pal.primary) >= 12.0, "{name}: on_primary on primary");
            assert!(contrast(pal.success, pal.success_bg) >= 4.5, "{name}: success chip");
            assert!(contrast(pal.danger, pal.danger_bg) >= 4.5, "{name}: danger chip");
            assert!(contrast(pal.input_border, pal.input) >= 3.0, "{name}: input border >= 3:1");
        }
    }
}
