//! Domain enums matching the shared Linkxtr BioPage `SPEC.md` behavioral specification.

mod social;

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::BioPageError;

pub use social::SocialPlatform;

/// Publication lifecycle status of a bio page (`published`, `draft`, or `archived`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BioPageStatus {
    /// Bio page is publicly accessible (default).
    #[default]
    Published,
    /// Bio page is hidden and resolves to HTTP `404`.
    Draft,
    /// Bio page is retired and resolves to HTTP `410`.
    Archived,
}

impl BioPageStatus {
    /// Returns the lowercase wire/database string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::Draft => "draft",
            Self::Archived => "archived",
        }
    }
}

impl fmt::Display for BioPageStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BioPageStatus {
    type Err = BioPageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "published" => Ok(Self::Published),
            "draft" => Ok(Self::Draft),
            "archived" => Ok(Self::Archived),
            _ => Err(BioPageError::InvalidEnum {
                kind: "BioPageStatus",
                value: value.to_owned(),
            }),
        }
    }
}

/// Appearance mode for a bio page's neutral theme (`light`, `dark`, or `system`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Light surface palette.
    Light,
    /// Dark surface palette.
    Dark,
    /// Follows visitor `prefers-color-scheme` (default).
    #[default]
    System,
}

impl ThemeMode {
    /// Returns the lowercase wire/CSS `data-theme` attribute string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }
}

impl fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ThemeMode {
    type Err = BioPageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            "system" => Ok(Self::System),
            _ => Err(BioPageError::InvalidEnum {
                kind: "ThemeMode",
                value: value.to_owned(),
            }),
        }
    }
}

/// Supported bio block types (`link`, `social`, `contact`, `heading`, `text`, `divider`, `qr_card`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockType {
    /// Primary clickable link button (auto-tracks via `linkxtr-links` when `http`/`https`).
    Link,
    /// Social platform chip with bundled inline SVG icon.
    Social,
    /// Structured contact card (`email`, `phone`, `whatsapp`, `website`, `location`).
    Contact,
    /// Section heading with optional subtitle.
    Heading,
    /// Rich multi-line text card.
    Text,
    /// Visual horizontal separator.
    Divider,
    /// Scannable QR card linking back to the page with `?src=qr`.
    QrCard,
}

impl BlockType {
    /// Returns the lowercase snake_case wire/database string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Social => "social",
            Self::Contact => "contact",
            Self::Heading => "heading",
            Self::Text => "text",
            Self::Divider => "divider",
            Self::QrCard => "qr_card",
        }
    }
}

impl fmt::Display for BlockType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BlockType {
    type Err = BioPageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "link" => Ok(Self::Link),
            "social" => Ok(Self::Social),
            "contact" => Ok(Self::Contact),
            "heading" => Ok(Self::Heading),
            "text" => Ok(Self::Text),
            "divider" => Ok(Self::Divider),
            "qr_card" => Ok(Self::QrCard),
            _ => Err(BioPageError::InvalidEnum {
                kind: "BlockType",
                value: value.to_owned(),
            }),
        }
    }
}
