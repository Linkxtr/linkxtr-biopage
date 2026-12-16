//! Strict domain validators for bio page handles, themes, safe URLs, and block payloads.

/// Bio block validation and schedule window checks.
pub mod block;
/// Handle normalization, format validation, and reserved blocklist checks.
pub mod handle;
/// Strict JSON payload validation for all 7 block types.
pub mod payload;
/// Single-primary-color neutral theme validation.
pub mod theme;
/// Safe URL scheme validation blocking XSS payloads.
pub mod url;

pub use block::{BlockValidator, ValidatedBlock};
pub use handle::HandleValidator;
pub use payload::BlockPayloadValidator;
pub use theme::{ThemeSettings, ThemeValidator};
pub use url::SafeUrlValidator;
