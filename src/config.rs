//! Configuration structs matching `laravel-biopage` (`config/laravel-biopage.php`) and `SPEC.md`.

use serde::{Deserialize, Serialize};

pub use linkxtr_links::config::{
    GeoConfig, GeoDriver, PrivacyConfig, TableNames as LinksTableNames, TenancyConfig,
    TrackingConfig,
};

use crate::enums::ThemeMode;

/// Default fallback salt when neither `privacy.ip_hash_salt` nor `APP_KEY` is configured.
pub const DEFAULT_IP_HASH_SALT: &str = "laravel-biopage-default-salt";

/// Default primary brand hex color (`#ff5600`).
pub const DEFAULT_PRIMARY_COLOR: &str = "#ff5600";

/// Default reserved handles blocked from registration (`SPEC.md` §2).
pub const DEFAULT_RESERVED_HANDLES: &[&str] = &[
    "admin",
    "api",
    "login",
    "logout",
    "register",
    "dashboard",
    "up",
    "health",
    "l",
    "filament",
    "livewire",
    "storage",
    "assets",
    "favicon.ico",
    "robots.txt",
    "sitemap.xml",
];

/// Configurable database table names for bio pages, blocks, pixel pivot, and views.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiopageTableNames {
    /// Bio pages table (default: `"bio_pages"`).
    pub bio_pages: String,
    /// Bio blocks table (default: `"bio_blocks"`).
    pub bio_blocks: String,
    /// Bio page to pixel pivot table (default: `"bio_page_pixel"`).
    pub bio_page_pixel: String,
    /// Bio page view analytics table (default: `"bio_page_views"`).
    pub bio_page_views: String,
}

impl Default for BiopageTableNames {
    fn default() -> Self {
        Self {
            bio_pages: "bio_pages".to_owned(),
            bio_blocks: "bio_blocks".to_owned(),
            bio_page_pixel: "bio_page_pixel".to_owned(),
            bio_page_views: "bio_page_views".to_owned(),
        }
    }
}

/// Default single-primary-color neutral theme configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeDefaults {
    /// 6-digit lowercase hex primary accent color (default: `"#ff5600"`).
    pub primary_color: String,
    /// Color appearance mode (default: `ThemeMode::System`).
    pub mode: ThemeMode,
}

impl Default for ThemeDefaults {
    fn default() -> Self {
        Self {
            primary_color: DEFAULT_PRIMARY_COLOR.to_owned(),
            mode: ThemeMode::System,
        }
    }
}

/// Default QR code styling options passed to `linkxtr-qrcode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrDefaults {
    /// Output width/height in pixels (default: `280`).
    pub size: u32,
    /// Quiet-zone margin in modules (default: `2`).
    pub margin: u32,
    /// Error correction level (`L`, `M`, `Q`, `H`; default: `"M"`).
    pub error_correction: String,
    /// Module style (`square`, `dot`, `round`; default: `"square"`).
    pub style: String,
    /// Eye style (`square`, `circle`, `rounded`; default: `"square"`).
    pub eye_style: String,
    /// Optional hex/CSV foreground color override (default: `None`).
    pub color: Option<String>,
    /// Optional hex/CSV background color (default: `Some("#ffffff")`).
    pub background_color: Option<String>,
}

impl Default for QrDefaults {
    fn default() -> Self {
        Self {
            size: 280,
            margin: 2,
            error_correction: "M".to_owned(),
            style: "square".to_owned(),
            eye_style: "square".to_owned(),
            color: None,
            background_color: Some("#ffffff".to_owned()),
        }
    }
}

/// Retargeting pixel rendering configuration.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiopagePixelConfig {
    /// Opt-in gate required to render `PixelProvider::Custom` scripts (default: `false`).
    pub allow_custom_scripts: bool,
}

/// Cache-first handle resolution settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiopageCacheConfig {
    /// Enables cache-first handle resolution (default: `true`).
    pub enabled: bool,
    /// Optional named cache store (e.g. `"redis"` in `laravel-rust`).
    pub store: Option<String>,
    /// Prefix prepended to cached handle keys (default: `"laravel-biopage:handle:"`).
    pub prefix: String,
    /// Cache entry TTL in seconds (default: `86400`).
    pub ttl_seconds: u64,
}

impl Default for BiopageCacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            store: None,
            prefix: "laravel-biopage:handle:".to_owned(),
            ttl_seconds: 86_400,
        }
    }
}

/// Top-level configuration for `linkxtr-biopage` matching `laravel-biopage.php`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiopageConfig {
    /// Auto-register public bio page routes (default: `true`).
    pub routes_enabled: bool,
    /// URL prefix (`"@"` -> `/@{handle}`, `""` -> `/{handle}`, `"bio"` -> `/bio/{handle}`).
    pub prefix: String,
    /// Optional dedicated domain/subdomain (e.g. `"bio.example.com"`).
    pub domain: Option<String>,
    /// Optional external base URL used for canonical URLs & QR codes.
    pub base_url: Option<String>,
    /// Handles blocked from registration (checked case-insensitively).
    pub reserved_handles: Vec<String>,
    /// Automatically create & sync tracked `linkxtr-links` short links for `link` blocks (default: `true`).
    pub auto_create_short_links: bool,
    /// Multi-tenancy and polymorphic owner configuration.
    pub tenancy: TenancyConfig,
    /// Default single-primary-color neutral theme settings.
    pub theme: ThemeDefaults,
    /// Default QR styling options passed to `linkxtr-qrcode`.
    pub qr: QrDefaults,
    /// Retargeting pixel rendering settings.
    pub pixels: BiopagePixelConfig,
    /// Handle lookup cache settings.
    pub cache: BiopageCacheConfig,
    /// QR attribution query settings (`?src=qr`).
    pub tracking: TrackingConfig,
    /// Privacy-preserving monthly rotating HMAC-SHA256 IP hashing settings.
    pub privacy: PrivacyConfig,
    /// GeoIP detection driver settings.
    pub geo: GeoConfig,
    /// BioPage SQL table names.
    pub table_names: BiopageTableNames,
    /// Short-link SQL table names referenced by foreign keys & funnel analytics.
    pub links_table_names: LinksTableNames,
}

impl Default for BiopageConfig {
    fn default() -> Self {
        Self {
            routes_enabled: true,
            prefix: "@".to_owned(),
            domain: None,
            base_url: None,
            reserved_handles: DEFAULT_RESERVED_HANDLES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            auto_create_short_links: true,
            tenancy: TenancyConfig::default(),
            theme: ThemeDefaults::default(),
            qr: QrDefaults::default(),
            pixels: BiopagePixelConfig::default(),
            cache: BiopageCacheConfig::default(),
            tracking: TrackingConfig::default(),
            privacy: PrivacyConfig::default(),
            geo: GeoConfig::default(),
            table_names: BiopageTableNames::default(),
            links_table_names: LinksTableNames::default(),
        }
    }
}
