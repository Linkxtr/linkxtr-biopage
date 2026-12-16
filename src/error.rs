//! Structured error types for bio page validation, resolution, storage, caching, and rendering.

use thiserror::Error;

/// Errors returned by bio page operations, validation, resolution, storage, and rendering.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum BioPageError {
    /// No active (non-deleted) published bio page matched the requested handle.
    #[error("Bio page not found for handle: {0}")]
    NotFound(String),

    /// The bio page is archived and returns HTTP `410 Gone`.
    #[error("Bio page is archived for handle: {0}")]
    Archived(String),

    /// A bio page handle failed format validation or matched a reserved handle.
    #[error("Invalid bio page handle: {0}")]
    InvalidHandle(String),

    /// A bio page with the same normalized handle already exists.
    #[error("Bio page handle already exists: {0}")]
    DuplicateHandle(String),

    /// A theme payload contained unsupported properties, invalid hex color, or invalid mode.
    #[error("Invalid bio page theme: {0}")]
    InvalidTheme(String),

    /// A bio block failed type, label, URL, payload, or schedule validation.
    #[error("Invalid bio block: {0}")]
    InvalidBlock(String),

    /// A bio page attribute (such as `avatar_url` or `status`) failed validation.
    #[error("Invalid bio page attribute: {0}")]
    InvalidBioPage(String),

    /// A URL failed safe-scheme or format validation.
    #[error("Invalid safe URL: {0}")]
    InvalidUrl(String),

    /// An enum string could not be parsed into a valid domain variant.
    #[error("Invalid {kind} value `{value}`")]
    InvalidEnum {
        /// Name of the enum type.
        kind: &'static str,
        /// Unrecognized raw value.
        value: String,
    },

    /// An underlying `linkxtr-links` operation failed.
    #[error(transparent)]
    LinkIntegration(#[from] linkxtr_links::error::LinkError),

    /// QR code generation via `linkxtr-qrcode` failed.
    #[error("QR code generation error: {0}")]
    QrGeneration(#[from] linkxtr_qrcode::error::QrCodeError),

    /// A persistence backend operation failed.
    #[error("Bio page storage error: {0}")]
    Storage(String),

    /// A cache backend operation failed.
    #[error("Bio page cache error: {0}")]
    Cache(String),

    /// Invalid or missing configuration value.
    #[error("Bio page configuration error: {0}")]
    Config(String),
}

impl BioPageError {
    /// Maps this domain error to its corresponding HTTP status code per `SPEC.md`.
    #[must_use]
    pub const fn http_status(&self) -> u16 {
        match self {
            Self::NotFound(_) => 404,
            Self::Archived(_) => 410,
            Self::InvalidHandle(_)
            | Self::DuplicateHandle(_)
            | Self::InvalidTheme(_)
            | Self::InvalidBlock(_)
            | Self::InvalidBioPage(_)
            | Self::InvalidUrl(_)
            | Self::InvalidEnum { .. } => 422,
            Self::LinkIntegration(err) => err.http_status(),
            Self::QrGeneration(_) | Self::Storage(_) | Self::Cache(_) | Self::Config(_) => 500,
        }
    }
}
