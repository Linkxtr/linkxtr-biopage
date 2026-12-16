use serde_json::{Map, Value, json};

use crate::enums::{BlockType, SocialPlatform};
use crate::error::BioPageError;
use crate::validators::SafeUrlValidator;

/// Validates and normalizes block-type-specific JSON payloads (`SPEC.md` §5.2).
#[derive(Debug, Default, Clone, Copy)]
pub struct BlockPayloadValidator;

impl BlockPayloadValidator {
    /// Validates and normalizes `payload` for `block_type`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::InvalidBlock`] if required fields are missing, unknown keys are
    /// present, or field values violate the block contract.
    pub fn validate(
        block_type: BlockType,
        payload: Option<&Value>,
    ) -> Result<Option<Value>, BioPageError> {
        match block_type {
            BlockType::Link | BlockType::Heading => Self::validate_optional_subtitle(payload),
            BlockType::Social => Self::validate_social(payload),
            BlockType::Contact => Self::validate_contact(payload),
            BlockType::Text => Self::validate_text(payload),
            BlockType::Divider => Self::validate_empty(payload),
            BlockType::QrCard => Self::validate_qr_card(payload),
        }
    }

    fn validate_optional_subtitle(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        let Some(raw) = payload else {
            return Ok(None);
        };
        if raw.is_null() {
            return Ok(None);
        }
        let map = Self::assert_object_keys(raw, &["subtitle"])?;
        if map.is_empty() {
            return Ok(None);
        }
        let sub = Self::require_non_empty_str(
            map.get("subtitle"),
            "Optional subtitle must be a non-empty string.",
        )?;
        Ok(Some(json!({ "subtitle": sub })))
    }

    fn validate_social(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        let raw = payload.ok_or_else(|| {
            BioPageError::InvalidBlock(
                "Social block requires a valid SocialPlatform in payload.platform.".to_owned(),
            )
        })?;
        let map = Self::assert_object_keys(raw, &["platform"])?;
        let raw_platform = Self::require_non_empty_str(
            map.get("platform"),
            "Social block requires a valid SocialPlatform in payload.platform.",
        )?;
        let platform = raw_platform.parse::<SocialPlatform>().map_err(|_| {
            BioPageError::InvalidBlock(
                "Social block requires a valid SocialPlatform in payload.platform.".to_owned(),
            )
        })?;
        Ok(Some(json!({ "platform": platform.as_str() })))
    }

    fn validate_contact(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        const ALLOWED: [&str; 5] = ["email", "phone", "whatsapp", "website", "location"];
        let raw = payload.ok_or_else(|| {
            BioPageError::InvalidBlock(
                "Contact block payload must specify at least one contact field.".to_owned(),
            )
        })?;
        let map = Self::assert_object_keys(raw, &ALLOWED)?;
        let mut normalized = Map::new();

        for field in ALLOWED {
            let Some(val) = map.get(field) else {
                continue;
            };
            if val.is_null() {
                continue;
            }
            let trimmed = Self::require_non_empty_str(
                Some(val),
                &format!("Contact payload field '{field}' must be a non-empty string."),
            )?;
            Self::assert_valid_contact_field(field, &trimmed)?;
            normalized.insert(field.to_owned(), Value::String(trimmed));
        }

        if normalized.is_empty() {
            return Err(BioPageError::InvalidBlock(
                "Contact block payload must specify at least one contact field.".to_owned(),
            ));
        }
        Ok(Some(Value::Object(normalized)))
    }

    fn validate_text(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        let raw = payload.ok_or_else(|| {
            BioPageError::InvalidBlock(
                "Text block requires a non-empty string in payload.body.".to_owned(),
            )
        })?;
        let map = Self::assert_object_keys(raw, &["body"])?;
        let body = Self::require_non_empty_str(
            map.get("body"),
            "Text block requires a non-empty string in payload.body.",
        )?;
        Ok(Some(json!({ "body": body })))
    }

    fn validate_empty(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        match payload {
            None => Ok(None),
            Some(Value::Null) => Ok(None),
            Some(Value::Object(map)) if map.is_empty() => Ok(None),
            Some(Value::Array(arr)) if arr.is_empty() => Ok(None),
            Some(_) => Err(BioPageError::InvalidBlock(
                "Divider block cannot contain payload data.".to_owned(),
            )),
        }
    }

    fn validate_qr_card(payload: Option<&Value>) -> Result<Option<Value>, BioPageError> {
        let Some(raw) = payload else {
            return Ok(None);
        };
        if raw.is_null() {
            return Ok(None);
        }
        let map = Self::assert_object_keys(raw, &["caption", "size"])?;
        let mut normalized = Map::new();

        if let Some(caption) = map.get("caption").filter(|v| !v.is_null()) {
            let trimmed = Self::require_non_empty_str(
                Some(caption),
                "QR card caption must be a non-empty string.",
            )?;
            normalized.insert("caption".to_owned(), Value::String(trimmed));
        }

        if let Some(size_val) = map.get("size").filter(|v| !v.is_null()) {
            let size = size_val.as_i64().ok_or_else(|| {
                BioPageError::InvalidBlock(
                    "QR card size must be an integer between 120 and 1024.".to_owned(),
                )
            })?;
            if !(120..=1024).contains(&size) {
                return Err(BioPageError::InvalidBlock(
                    "QR card size must be an integer between 120 and 1024.".to_owned(),
                ));
            }
            normalized.insert("size".to_owned(), Value::Number(size.into()));
        }

        if normalized.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Value::Object(normalized)))
        }
    }

    fn assert_object_keys<'a>(
        raw: &'a Value,
        allowed: &[&str],
    ) -> Result<&'a Map<String, Value>, BioPageError> {
        let map = raw.as_object().ok_or_else(|| {
            BioPageError::InvalidBlock("Block payload must be a JSON object.".to_owned())
        })?;
        for key in map.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(BioPageError::InvalidBlock(format!(
                    "Unsupported payload key: {key}"
                )));
            }
        }
        Ok(map)
    }

    fn require_non_empty_str(value: Option<&Value>, msg: &str) -> Result<String, BioPageError> {
        let raw = value
            .and_then(Value::as_str)
            .ok_or_else(|| BioPageError::InvalidBlock(msg.to_owned()))?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BioPageError::InvalidBlock(msg.to_owned()));
        }
        Ok(trimmed.to_owned())
    }

    fn assert_valid_contact_field(field: &str, value: &str) -> Result<(), BioPageError> {
        let valid = match field {
            "email" => SafeUrlValidator::is_valid_email(value),
            "phone" => SafeUrlValidator::is_valid_phone_number(value),
            "whatsapp" => {
                SafeUrlValidator::is_valid_phone_number(value)
                    || SafeUrlValidator::is_safe_url(value, &["https"])
            }
            "website" => SafeUrlValidator::is_safe_url(value, &["http", "https"]),
            "location" => value.chars().count() <= 255,
            _ => false,
        };
        if !valid {
            return Err(BioPageError::InvalidBlock(format!(
                "Invalid contact value for '{field}'."
            )));
        }
        Ok(())
    }
}
