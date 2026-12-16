use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::BioPageError;

/// Supported social and communication platforms with bundled inline SVG icons (`13` variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SocialPlatform {
    /// Instagram profile.
    Instagram,
    /// TikTok profile.
    TikTok,
    /// YouTube channel.
    YouTube,
    /// X (formerly Twitter) profile.
    X,
    /// LinkedIn profile or company page.
    LinkedIn,
    /// GitHub profile or organization.
    GitHub,
    /// Facebook page or profile.
    Facebook,
    /// Snapchat profile.
    Snapchat,
    /// WhatsApp direct chat.
    WhatsApp,
    /// Telegram channel or chat.
    Telegram,
    /// Personal or company website.
    Website,
    /// Direct email (`mailto:`).
    Email,
    /// Direct phone (`tel:`).
    Phone,
}

impl SocialPlatform {
    /// All `13` supported [`SocialPlatform`] variants in canonical order.
    pub const ALL: [Self; 13] = [
        Self::Instagram,
        Self::TikTok,
        Self::YouTube,
        Self::X,
        Self::LinkedIn,
        Self::GitHub,
        Self::Facebook,
        Self::Snapchat,
        Self::WhatsApp,
        Self::Telegram,
        Self::Website,
        Self::Email,
        Self::Phone,
    ];

    /// Returns the lowercase wire/payload identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Instagram => "instagram",
            Self::TikTok => "tiktok",
            Self::YouTube => "youtube",
            Self::X => "x",
            Self::LinkedIn => "linkedin",
            Self::GitHub => "github",
            Self::Facebook => "facebook",
            Self::Snapchat => "snapchat",
            Self::WhatsApp => "whatsapp",
            Self::Telegram => "telegram",
            Self::Website => "website",
            Self::Email => "email",
            Self::Phone => "phone",
        }
    }

    /// Returns the human-readable display label for the platform.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Instagram => "Instagram",
            Self::TikTok => "TikTok",
            Self::YouTube => "YouTube",
            Self::X => "X",
            Self::LinkedIn => "LinkedIn",
            Self::GitHub => "GitHub",
            Self::Facebook => "Facebook",
            Self::Snapchat => "Snapchat",
            Self::WhatsApp => "WhatsApp",
            Self::Telegram => "Telegram",
            Self::Website => "Website",
            Self::Email => "Email",
            Self::Phone => "Phone",
        }
    }
}

impl fmt::Display for SocialPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SocialPlatform {
    type Err = BioPageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "instagram" => Ok(Self::Instagram),
            "tiktok" => Ok(Self::TikTok),
            "youtube" => Ok(Self::YouTube),
            "x" => Ok(Self::X),
            "linkedin" => Ok(Self::LinkedIn),
            "github" => Ok(Self::GitHub),
            "facebook" => Ok(Self::Facebook),
            "snapchat" => Ok(Self::Snapchat),
            "whatsapp" => Ok(Self::WhatsApp),
            "telegram" => Ok(Self::Telegram),
            "website" => Ok(Self::Website),
            "email" => Ok(Self::Email),
            "phone" => Ok(Self::Phone),
            _ => Err(BioPageError::InvalidEnum {
                kind: "SocialPlatform",
                value: value.to_owned(),
            }),
        }
    }
}
