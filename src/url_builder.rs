//! Public route URI, relative path, and canonical external URL resolution (`SPEC.md` §3).

use std::fmt::Write as _;

use crate::config::BiopageConfig;
use crate::validators::HandleValidator;

/// Resolves route patterns, relative paths, and canonical external URLs for bio pages.
#[derive(Debug, Clone)]
pub struct BioPageUrlBuilder {
    prefix: String,
    domain: Option<String>,
    base_url: Option<String>,
    qr_query_param: String,
    qr_query_value: String,
}

impl BioPageUrlBuilder {
    /// Creates a [`BioPageUrlBuilder`] from [`BiopageConfig`].
    #[must_use]
    pub fn from_config(config: &BiopageConfig) -> Self {
        let param = config.tracking.qr_query_param.trim();
        let value = config.tracking.qr_query_value.trim();

        Self {
            prefix: config.prefix.trim_matches('/').to_owned(),
            domain: config.domain.clone(),
            base_url: config.base_url.clone(),
            qr_query_param: if param.is_empty() {
                "src".to_owned()
            } else {
                param.to_owned()
            },
            qr_query_value: if value.is_empty() {
                "qr".to_owned()
            } else {
                value.to_owned()
            },
        }
    }

    /// Returns the route URI pattern (`@{handle}`, `{handle}`, or `{prefix}/{handle}`).
    #[must_use]
    pub fn route_uri(&self) -> String {
        match self.prefix.as_str() {
            "" => "{handle}".to_owned(),
            "@" => "@{handle}".to_owned(),
            custom => format!("{custom}/{{handle}}"),
        }
    }

    /// Returns the leading-slash router path (`/@{handle}`, `/{handle}`, or `/{prefix}/{handle}`).
    #[must_use]
    pub fn route_path(&self) -> String {
        format!("/{}", self.route_uri())
    }

    /// Returns the relative public URL path without leading slash (`@handle`, `handle`, or `prefix/handle`).
    #[must_use]
    pub fn public_path(&self, handle: &str) -> String {
        let normalized = HandleValidator::normalize(handle);
        match self.prefix.as_str() {
            "" => normalized,
            "@" => format!("@{normalized}"),
            custom => format!("{custom}/{normalized}"),
        }
    }

    /// Builds the full canonical public URL honoring `base_url`, `domain`, `prefix`, and `?src=qr`.
    #[must_use]
    pub fn public_url(&self, handle: &str, qr: bool, app_url: Option<&str>) -> String {
        let path = self.public_path(handle);
        let base = self.resolve_root(app_url);
        let url = match base {
            Some(root) => format!("{root}/{path}"),
            None => format!("/{path}"),
        };

        if !qr {
            return url;
        }

        let sep = if url.contains('?') { '&' } else { '?' };
        let key = raw_url_encode(&self.qr_query_param);
        let val = raw_url_encode(&self.qr_query_value);
        format!("{url}{sep}{key}={val}")
    }

    fn resolve_root(&self, app_url: Option<&str>) -> Option<String> {
        if let Some(base_url) = self
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(base_url.trim_end_matches('/').to_owned());
        }

        if let Some(domain) = self
            .domain
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let clean = domain.trim_end_matches('/');
            if clean.starts_with("http://") || clean.starts_with("https://") {
                return Some(clean.to_owned());
            }
            return Some(format!("https://{clean}"));
        }

        app_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|root| root.trim_end_matches('/').to_owned())
    }
}

fn raw_url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
