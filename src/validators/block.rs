use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::enums::{BlockType, SocialPlatform};
use crate::error::BioPageError;
use crate::validators::{BlockPayloadValidator, SafeUrlValidator};

/// Normalized bio block attributes produced by [`BlockValidator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBlock {
    /// Validated block type.
    pub block_type: BlockType,
    /// Normalized label (trimmed, `None` for `Divider`, defaulted for `Social`).
    pub label: Option<String>,
    /// Validated safe URL (required for `Link`/`Social`, `None` otherwise).
    pub url: Option<String>,
    /// Validated normalized JSON payload.
    pub payload: Option<Value>,
}

/// Validates bio block attributes, URL safety, scheduling windows, and payloads (`SPEC.md` §5).
#[derive(Debug, Default, Clone, Copy)]
pub struct BlockValidator;

impl BlockValidator {
    /// Validates and normalizes block attributes before persistence.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidBlock`] if label, URL, payload, or schedule window rules fail.
    pub fn validate(
        block_type: BlockType,
        raw_label: Option<&str>,
        raw_url: Option<&str>,
        raw_payload: Option<&Value>,
        starts_at: Option<DateTime<Utc>>,
        ends_at: Option<DateTime<Utc>>,
    ) -> Result<ValidatedBlock, BioPageError> {
        let payload = BlockPayloadValidator::validate(block_type, raw_payload)?;
        let label = Self::validate_label(block_type, raw_label, payload.as_ref())?;
        let url = Self::validate_url(block_type, raw_url)?;
        Self::validate_schedule_window(starts_at, ends_at)?;

        Ok(ValidatedBlock {
            block_type,
            label,
            url,
            payload,
        })
    }

    fn validate_label(
        block_type: BlockType,
        raw_label: Option<&str>,
        payload: Option<&Value>,
    ) -> Result<Option<String>, BioPageError> {
        if block_type == BlockType::Divider {
            return Ok(None);
        }

        let mut label = raw_label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        if label.is_none()
            && block_type == BlockType::Social
            && let Some(raw_platform) = payload
                .and_then(|v| v.get("platform"))
                .and_then(Value::as_str)
            && let Ok(platform) = raw_platform.parse::<SocialPlatform>()
        {
            label = Some(platform.label().to_owned());
        }

        if matches!(block_type, BlockType::Link | BlockType::Heading) && label.is_none() {
            return Err(BioPageError::InvalidBlock(format!(
                "Block type '{}' requires a non-empty label.",
                block_type.as_str()
            )));
        }

        if let Some(ref text) = label
            && text.chars().count() > 255
        {
            return Err(BioPageError::InvalidBlock(
                "Block label cannot exceed 255 characters.".to_owned(),
            ));
        }

        Ok(label)
    }

    fn validate_url(
        block_type: BlockType,
        raw_url: Option<&str>,
    ) -> Result<Option<String>, BioPageError> {
        let requires_url = matches!(block_type, BlockType::Link | BlockType::Social);
        if !requires_url {
            if raw_url.is_some_and(|u| !u.is_empty()) {
                return Err(BioPageError::InvalidBlock(format!(
                    "Block type '{}' cannot specify a URL.",
                    block_type.as_str()
                )));
            }
            return Ok(None);
        }

        let raw = raw_url.ok_or_else(|| {
            BioPageError::InvalidBlock(format!(
                "Block type '{}' requires a valid URL.",
                block_type.as_str()
            ))
        })?;

        let allowed: &[&str] = if block_type == BlockType::Link {
            &["http", "https", "mailto", "tel", "sms"]
        } else {
            &["http", "https", "mailto", "tel"]
        };

        let trimmed = raw.trim();
        if !SafeUrlValidator::is_safe_url(trimmed, allowed) {
            return Err(BioPageError::InvalidBlock(
                "Block URL must use a safe allowed scheme.".to_owned(),
            ));
        }

        Ok(Some(trimmed.to_owned()))
    }

    fn validate_schedule_window(
        starts_at: Option<DateTime<Utc>>,
        ends_at: Option<DateTime<Utc>>,
    ) -> Result<(), BioPageError> {
        if let (Some(start), Some(end)) = (starts_at, ends_at)
            && end < start
        {
            return Err(BioPageError::InvalidBlock(
                "Block ends_at cannot be earlier than starts_at.".to_owned(),
            ));
        }
        Ok(())
    }
}
