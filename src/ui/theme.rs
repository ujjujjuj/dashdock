//! Design tokens — semantic colors and layout for 176×220 dashboards.
//!
//! Six built-in themes; **Hearth** is the default (warm, low-contrast, 24/7 friendly).

use crate::drivers::ili9225::commands::rgb565;

use super::color::parse_hex;

/// Semantic color palette for one visual theme.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub bg: u16,
    pub surface: u16,
    pub surface_raised: u16,
    pub border: u16,
    pub border_subtle: u16,
    pub text_primary: u16,
    pub text_secondary: u16,
    pub text_muted: u16,
    pub accent: u16,
    pub accent_dim: u16,
    pub success: u16,
    pub warning: u16,
    pub danger: u16,
}

impl Theme {
    /// Hearth — warm, low-contrast. Kindle / desk clock / hi-fi. Default.
    pub const HEARTH: Self = Self {
        bg: rgb565(34, 32, 29),
        surface: rgb565(45, 42, 39),
        surface_raised: rgb565(53, 50, 46),
        border: rgb565(58, 53, 48),
        border_subtle: rgb565(51, 47, 43),
        text_primary: rgb565(236, 231, 223),
        text_secondary: rgb565(170, 164, 155),
        text_muted: rgb565(138, 132, 122),
        accent: rgb565(122, 162, 247),
        accent_dim: rgb565(94, 130, 200),
        success: rgb565(143, 191, 135),
        warning: rgb565(216, 166, 87),
        danger: rgb565(209, 105, 105),
    };

    /// Slate — neutral professional. VS Code / GitHub.
    pub const SLATE: Self = Self {
        bg: rgb565(32, 33, 36),
        surface: rgb565(42, 45, 47),
        surface_raised: rgb565(50, 54, 57),
        border: rgb565(60, 64, 67),
        border_subtle: rgb565(50, 53, 56),
        text_primary: rgb565(232, 234, 237),
        text_secondary: rgb565(176, 179, 184),
        text_muted: rgb565(128, 134, 139),
        accent: rgb565(138, 180, 248),
        accent_dim: rgb565(106, 148, 208),
        success: rgb565(129, 201, 149),
        warning: rgb565(253, 214, 99),
        danger: rgb565(242, 139, 130),
    };

    /// Paper — warm cream e-reader / notebook.
    pub const PAPER: Self = Self {
        bg: rgb565(242, 238, 223),
        surface: rgb565(255, 255, 255),
        surface_raised: rgb565(250, 248, 242),
        border: rgb565(221, 216, 200),
        border_subtle: rgb565(232, 228, 214),
        text_primary: rgb565(45, 45, 45),
        text_secondary: rgb565(102, 102, 102),
        text_muted: rgb565(136, 136, 136),
        accent: rgb565(92, 122, 234),
        accent_dim: rgb565(74, 98, 192),
        success: rgb565(107, 155, 107),
        warning: rgb565(201, 160, 80),
        danger: rgb565(192, 96, 96),
    };

    /// Forest — nature-inspired, relaxing.
    pub const FOREST: Self = Self {
        bg: rgb565(30, 37, 32),
        surface: rgb565(40, 49, 41),
        surface_raised: rgb565(48, 58, 49),
        border: rgb565(53, 64, 53),
        border_subtle: rgb565(46, 56, 47),
        text_primary: rgb565(229, 232, 224),
        text_secondary: rgb565(181, 186, 176),
        text_muted: rgb565(122, 130, 120),
        accent: rgb565(143, 175, 124),
        accent_dim: rgb565(111, 143, 92),
        success: rgb565(143, 175, 124),
        warning: rgb565(196, 154, 90),
        danger: rgb565(184, 107, 107),
    };

    /// Midnight — futuristic, single bright accent.
    pub const MIDNIGHT: Self = Self {
        bg: rgb565(21, 23, 26),
        surface: rgb565(32, 36, 42),
        surface_raised: rgb565(40, 46, 54),
        border: rgb565(42, 48, 56),
        border_subtle: rgb565(35, 40, 48),
        text_primary: rgb565(240, 243, 245),
        text_secondary: rgb565(168, 176, 184),
        text_muted: rgb565(110, 118, 128),
        accent: rgb565(88, 183, 255),
        accent_dim: rgb565(58, 143, 204),
        success: rgb565(78, 194, 141),
        warning: rgb565(232, 184, 74),
        danger: rgb565(224, 96, 96),
    };

    /// Neon — high-contrast cyber (not for 24/7 use).
    pub const NEON: Self = Self {
        bg: rgb565(17, 17, 17),
        surface: rgb565(26, 26, 26),
        surface_raised: rgb565(34, 34, 34),
        border: rgb565(51, 51, 51),
        border_subtle: rgb565(40, 40, 40),
        text_primary: rgb565(255, 255, 255),
        text_secondary: rgb565(204, 204, 204),
        text_muted: rgb565(136, 136, 136),
        accent: rgb565(0, 229, 255),
        accent_dim: rgb565(187, 134, 252),
        success: rgb565(57, 255, 20),
        warning: rgb565(255, 214, 0),
        danger: rgb565(255, 68, 68),
    };

    pub const DEFAULT: Self = Self::HEARTH;

    pub fn by_name(name: &str) -> Self {
        match name {
            "hearth" | "" => Self::HEARTH,
            "slate" | "dark" => Self::SLATE,
            "paper" | "pastel" => Self::PAPER,
            "forest" => Self::FOREST,
            "midnight" => Self::MIDNIGHT,
            "neon" => Self::NEON,
            _ => Self::HEARTH,
        }
    }

    pub fn resolve(&self, token: &str) -> Option<u16> {
        if token.starts_with('#') {
            return parse_hex(token);
        }
        match token {
            "bg" => Some(self.bg),
            "surface" => Some(self.surface),
            "surface_raised" => Some(self.surface_raised),
            "border" => Some(self.border),
            "border_subtle" => Some(self.border_subtle),
            "text_primary" => Some(self.text_primary),
            "text_secondary" => Some(self.text_secondary),
            "text_muted" => Some(self.text_muted),
            "accent" => Some(self.accent),
            "accent_dim" => Some(self.accent_dim),
            "success" => Some(self.success),
            "warning" => Some(self.warning),
            "danger" => Some(self.danger),
            _ => None,
        }
    }
}

/// Layout constants for 176×220 portrait panels.
pub mod layout {
    pub const WIDTH: i32 = 176;
    pub const HEIGHT: i32 = 220;
    pub const MARGIN_H: i32 = 12;
    pub const MARGIN_V: i32 = 10;
    pub const GAP: i32 = 8;
    pub const HEADER_H: i32 = 36;
    pub const ACCENT_BAR_H: u32 = 2;
    pub const PROGRESS_H: u32 = 4;
    pub const CONTENT_W: u32 = (WIDTH - MARGIN_H * 2) as u32;
}
