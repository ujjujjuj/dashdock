//! Display orientation — apps always render portrait 176×220; rotation is applied at blit.

use super::commands::{TFT_HEIGHT, TFT_WIDTH};

/// How the panel is mounted. UI always draws in [`Rotation::Portrait`] coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rotation {
    /// Connector at bottom (default reference mounting).
    #[default]
    Portrait,
    /// Connector at top — 180° from reference.
    Portrait180,
    /// Connector on the left, 90° CW from reference.
    Landscape,
    /// Connector on the right, 90° CCW from reference.
    Landscape180,
}

impl Rotation {
    pub fn parse(name: &str) -> Self {
        match name {
            "portrait_180" | "portrait180" => Self::Portrait180,
            "landscape" | "landscape_90" => Self::Landscape,
            "landscape_180" | "landscape_270" => Self::Landscape180,
            _ => Self::Portrait,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Portrait180 => "portrait_180",
            Self::Landscape => "landscape",
            Self::Landscape180 => "landscape_180",
        }
    }

    /// ILI9225 entry mode (matches esp-tft-dma presets).
    pub fn entry_mode(self) -> u16 {
        match self {
            Self::Portrait => 0x1030,
            Self::Portrait180 => 0x1000,
            Self::Landscape => 0x1028,
            Self::Landscape180 => 0x1018,
        }
    }

    pub fn needs_transform(self) -> bool {
        !matches!(self, Self::Portrait | Self::Portrait180)
    }

    pub fn blit_width(self) -> u16 {
        match self {
            Self::Portrait | Self::Portrait180 => TFT_WIDTH,
            Self::Landscape | Self::Landscape180 => TFT_HEIGHT,
        }
    }

    pub fn blit_height(self) -> u16 {
        match self {
            Self::Portrait | Self::Portrait180 => TFT_HEIGHT,
            Self::Landscape | Self::Landscape180 => TFT_WIDTH,
        }
    }
}
