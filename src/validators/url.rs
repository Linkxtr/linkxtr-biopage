use std::sync::OnceLock;

use regex::Regex;
use url::Url;

static PHONE_REGEX: OnceLock<Regex> = OnceLock::new();

fn phone_regex() -> &'static Regex {
    PHONE_REGEX.get_or_init(|| Regex::new(r"^[+0-9().\s-]+$").expect("valid phone regex"))
}

/// Validates URLs and communication targets to block XSS schemes (`javascript:`, `data:`, etc.).
#[derive(Debug, Default, Clone, Copy)]
pub struct SafeUrlValidator;

impl SafeUrlValidator {
    /// Returns `true` when `raw_url` uses an allowed scheme and passes structural validation.
    #[must_use]
    pub fn is_safe_url(raw_url: &str, allowed_schemes: &[&str]) -> bool {
        if raw_url.bytes().any(|b| b <= 0x1F || b == 0x7F) {
            return false;
        }

        let trimmed = raw_url.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            return false;
        }

        let Some(scheme) = Self::extract_scheme(trimmed) else {
            return false;
        };
        if !allowed_schemes.contains(&scheme.as_str()) {
            return false;
        }

        match scheme.as_str() {
            "http" | "https" => Self::is_valid_http_url(trimmed),
            "mailto" => Self::is_valid_mailto(trimmed),
            "tel" | "sms" => Self::is_valid_phone_uri(trimmed, &scheme),
            _ => false,
        }
    }

    /// Extracts the lowercase URL scheme if valid, or `None` when missing/relative.
    #[must_use]
    pub fn extract_scheme(raw_url: &str) -> Option<String> {
        let trimmed = raw_url.trim();
        if trimmed.starts_with("//") {
            return None;
        }
        Url::parse(trimmed)
            .ok()
            .map(|parsed| parsed.scheme().to_ascii_lowercase())
    }

    /// Validates an email address target (matching `mailto:` and contact payload rules).
    #[must_use]
    pub fn is_valid_email(email: &str) -> bool {
        let trimmed = email.trim();
        if trimmed.is_empty()
            || trimmed.len() > 254
            || trimmed.bytes().any(|b| b <= 0x20 || b == 0x7F)
        {
            return false;
        }

        let Some((local, domain)) = trimmed.split_once('@') else {
            return false;
        };
        if local.is_empty()
            || local.len() > 64
            || domain.contains('@')
            || local.starts_with('.')
            || local.ends_with('.')
            || local.contains("..")
        {
            return false;
        }

        Self::is_valid_email_domain(domain)
    }

    /// Validates a standalone phone number string (`^[+0-9().\s-]+$` with `5..=20` digits).
    #[must_use]
    pub fn is_valid_phone_number(phone: &str) -> bool {
        if !phone_regex().is_match(phone) {
            return false;
        }
        let digit_count = phone.bytes().filter(u8::is_ascii_digit).count();
        (5..=20).contains(&digit_count)
    }

    fn is_valid_http_url(trimmed: &str) -> bool {
        let Ok(parsed) = Url::parse(trimmed) else {
            return false;
        };
        matches!(parsed.scheme(), "http" | "https")
            && parsed.host_str().is_some_and(|host| !host.is_empty())
    }

    fn is_valid_mailto(trimmed: &str) -> bool {
        let after_scheme = &trimmed["mailto:".len()..];
        let email = after_scheme.split('?').next().unwrap_or("");
        Self::is_valid_email(email)
    }

    fn is_valid_phone_uri(trimmed: &str, scheme: &str) -> bool {
        let after_scheme = &trimmed[scheme.len() + 1..];
        let phone = after_scheme.split('?').next().unwrap_or("");
        Self::is_valid_phone_number(phone)
    }

    fn is_valid_email_domain(domain: &str) -> bool {
        if domain.is_empty() || domain.len() > 255 || !domain.contains('.') {
            return false;
        }
        let labels: Vec<&str> = domain.split('.').collect();
        let valid_labels = labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
        let valid_tld = labels
            .last()
            .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()));
        valid_labels && valid_tld
    }
}
