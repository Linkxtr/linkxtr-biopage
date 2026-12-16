use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{DEFAULT_PRIMARY_COLOR, ThemeDefaults};
use crate::enums::ThemeMode;
use crate::error::BioPageError;

static HEX_COLOR_REGEX: OnceLock<Regex> = OnceLock::new();

fn hex_color_regex() -> &'static Regex {
    HEX_COLOR_REGEX.get_or_init(|| Regex::new(r"^#[0-9a-fA-F]{6}$").expect("valid hex color regex"))
}

/// Validated minimal bio page theme (`{ primary_color, mode }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeSettings {
    /// Lowercase 6-digit hex color (`#rrggbb`).
    pub primary_color: String,
    /// Appearance mode (`light`, `dark`, or `system`).
    pub mode: ThemeMode,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            primary_color: DEFAULT_PRIMARY_COLOR.to_owned(),
            mode: ThemeMode::System,
        }
    }
}

impl ThemeSettings {
    /// Creates and validates a [`ThemeSettings`] from explicit values.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidTheme`] if `primary_color` is not `#RRGGBB`.
    pub fn new(primary_color: impl AsRef<str>, mode: ThemeMode) -> Result<Self, BioPageError> {
        let trimmed = primary_color.as_ref().trim();
        if !ThemeValidator::is_valid_hex_color(trimmed) {
            return Err(BioPageError::InvalidTheme(
                "Theme primary_color must be a valid 6-digit hex color (#RRGGBB).".to_owned(),
            ));
        }
        Ok(Self {
            primary_color: trimmed.to_ascii_lowercase(),
            mode,
        })
    }
}

/// Validates and resolves single-primary-color light/dark/system theme payloads (`SPEC.md` §6).
#[derive(Debug, Default, Clone, Copy)]
pub struct ThemeValidator;

impl ThemeValidator {
    /// Resolves validated default theme settings from `defaults`.
    #[must_use]
    pub fn resolve_defaults(defaults: &ThemeDefaults) -> ThemeSettings {
        let color = if Self::is_valid_hex_color(&defaults.primary_color) {
            defaults.primary_color.trim().to_ascii_lowercase()
        } else {
            DEFAULT_PRIMARY_COLOR.to_owned()
        };

        ThemeSettings {
            primary_color: color,
            mode: defaults.mode,
        }
    }

    /// Returns `true` if `color` is a valid 6-digit `#RRGGBB` hex color.
    #[must_use]
    pub fn is_valid_hex_color(color: &str) -> bool {
        hex_color_regex().is_match(color.trim())
    }

    /// Validates a [`ThemeSettings`] instance against strict `#RRGGBB` rules.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidTheme`] if `primary_color` is invalid.
    pub fn validate_settings(theme: &ThemeSettings) -> Result<ThemeSettings, BioPageError> {
        ThemeSettings::new(&theme.primary_color, theme.mode)
    }

    /// Strictly validates a JSON theme object (`{ primary_color?, mode? }`), rejecting unknown keys.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidTheme`] on unsupported keys or invalid field values.
    pub fn validate_json(
        theme: &Value,
        defaults: &ThemeDefaults,
    ) -> Result<ThemeSettings, BioPageError> {
        let map = theme
            .as_object()
            .ok_or_else(|| BioPageError::InvalidTheme("Theme must be a JSON object.".to_owned()))?;

        for key in map.keys() {
            if key != "primary_color" && key != "mode" {
                return Err(BioPageError::InvalidTheme(format!(
                    "Unsupported theme property: {key}"
                )));
            }
        }

        let resolved = Self::resolve_defaults(defaults);
        let primary_color = match map.get("primary_color") {
            Some(val) => {
                let raw = val.as_str().ok_or_else(|| {
                    BioPageError::InvalidTheme(
                        "Theme primary_color must be a valid 6-digit hex color (#RRGGBB)."
                            .to_owned(),
                    )
                })?;
                if !Self::is_valid_hex_color(raw) {
                    return Err(BioPageError::InvalidTheme(
                        "Theme primary_color must be a valid 6-digit hex color (#RRGGBB)."
                            .to_owned(),
                    ));
                }
                raw.trim().to_ascii_lowercase()
            }
            None => resolved.primary_color,
        };

        let mode = match map.get("mode") {
            Some(val) => {
                let raw = val.as_str().ok_or_else(|| {
                    BioPageError::InvalidTheme(
                        "Theme mode must be one of: light, dark, system.".to_owned(),
                    )
                })?;
                raw.parse::<ThemeMode>().map_err(|_| {
                    BioPageError::InvalidTheme(
                        "Theme mode must be one of: light, dark, system.".to_owned(),
                    )
                })?
            }
            None => resolved.mode,
        };

        Ok(ThemeSettings {
            primary_color,
            mode,
        })
    }
}
