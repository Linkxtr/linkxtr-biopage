use std::sync::OnceLock;

use regex::Regex;

use crate::error::BioPageError;

static HANDLE_REGEX: OnceLock<Regex> = OnceLock::new();

fn handle_regex() -> &'static Regex {
    HANDLE_REGEX.get_or_init(|| {
        Regex::new(r"^[a-z0-9](?:[a-z0-9._-]{0,62}[a-z0-9])?$").expect("valid handle regex")
    })
}

/// Normalizes and validates bio page handles against format and reserved blocklist rules (`SPEC.md` §2).
#[derive(Debug, Default, Clone, Copy)]
pub struct HandleValidator;

impl HandleValidator {
    /// Normalizes a raw handle into canonical lowercase trimmed form.
    #[must_use]
    pub fn normalize(handle: &str) -> String {
        handle.trim().to_ascii_lowercase()
    }

    /// Returns `true` when a normalized handle matches length (`1..=64`), character, and dot rules.
    #[must_use]
    pub fn is_valid_format(normalized_handle: &str) -> bool {
        if normalized_handle.is_empty() || normalized_handle.len() > 64 {
            return false;
        }
        if normalized_handle.contains("..") {
            return false;
        }
        handle_regex().is_match(normalized_handle)
    }

    /// Checks case-insensitively whether `handle` matches any entry in `reserved_handles`.
    #[must_use]
    pub fn is_reserved(handle: &str, reserved_handles: &[String]) -> bool {
        let normalized = Self::normalize(handle);
        reserved_handles
            .iter()
            .any(|item| Self::normalize(item) == normalized)
    }

    /// Normalizes, validates, and returns a canonical handle or [`BioPageError::InvalidHandle`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidHandle`] if format validation fails or the handle is reserved.
    pub fn validate(handle: &str, reserved_handles: &[String]) -> Result<String, BioPageError> {
        let normalized = Self::normalize(handle);
        if !Self::is_valid_format(&normalized) {
            return Err(BioPageError::InvalidHandle(format!(
                "Invalid bio page handle format: {handle}"
            )));
        }
        if Self::is_reserved(&normalized, reserved_handles) {
            return Err(BioPageError::InvalidHandle(format!(
                "Bio page handle is reserved: {normalized}"
            )));
        }
        Ok(normalized)
    }
}
