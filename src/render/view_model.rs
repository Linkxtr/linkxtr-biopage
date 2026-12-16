use serde_json::Value;

use linkxtr_links::manager::LinkManager;
use linkxtr_links::pixel::PixelScriptRenderer;

use crate::config::BiopageConfig;
use crate::enums::{BlockType, SocialPlatform, ThemeMode};
use crate::error::BioPageError;
use crate::models::{CachedBioBlock, CachedBioPage};
use crate::render::{BioPageQrGenerator, SocialIconRenderer};
use crate::url_builder::BioPageUrlBuilder;

/// Sanitized, theme-resolved view model ready for HTML rendering (`SPEC.md` §6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BioPageViewModel {
    /// Cached bio page header details.
    pub handle: String,
    /// Public display name.
    pub display_name: String,
    /// Optional bio text.
    pub bio: Option<String>,
    /// Optional validated avatar URL.
    pub avatar_url: Option<String>,
    /// Avatar fallback initials (up to 2 uppercase characters).
    pub initials: String,
    /// Resolved 6-digit hex primary color (`#rrggbb`).
    pub primary_color: String,
    /// Resolved theme appearance mode.
    pub theme_mode: ThemeMode,
    /// Resolved `<title>` / `og:title`.
    pub seo_title: String,
    /// Resolved meta description / `og:description` (may be empty).
    pub seo_description: String,
    /// Canonical public URL.
    pub canonical_url: String,
    /// Rendered XSS-safe retargeting pixel snippets.
    pub pixels_html: String,
    /// Active, ordered blocks prepared for template rendering.
    pub blocks: Vec<PresentedBlock>,
}

/// Rendered contact entry inside a `Contact` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactItem {
    /// Kind identifier (`email`, `phone`, `whatsapp`, `website`, `location`).
    pub kind: &'static str,
    /// Human-readable label.
    pub label: &'static str,
    /// Display text.
    pub display: String,
    /// Optional target URI (`None` for `location`).
    pub href: Option<String>,
    /// Inline SVG icon markup.
    pub icon_svg: String,
}

/// Pre-processed block variant consumed by [`crate::render::render_biopage_html`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentedBlock {
    /// Primary clickable link button.
    Link {
        /// Button title.
        label: String,
        /// Short-link URL or fallback raw URL.
        href: String,
        /// Optional subtitle.
        subtitle: Option<String>,
    },
    /// Social platform chip with inline SVG icon.
    Social {
        /// Chip label.
        label: String,
        /// Target URL.
        href: String,
        /// Platform identifier.
        platform: SocialPlatform,
        /// Inline SVG icon markup.
        icon_svg: String,
    },
    /// Structured contact card.
    Contact {
        /// Optional card header.
        label: Option<String>,
        /// Ordered contact items.
        items: Vec<ContactItem>,
    },
    /// Section heading.
    Heading {
        /// Heading text.
        label: String,
        /// Optional subtitle.
        subtitle: Option<String>,
    },
    /// Rich text card.
    Text {
        /// Optional card header.
        label: Option<String>,
        /// Plain text body (escaped & `nl2br`-formatted on render).
        body: String,
    },
    /// Horizontal divider.
    Divider,
    /// Scannable QR card.
    QrCard {
        /// Card header (defaults to `"Scan QR Code"`).
        label: String,
        /// Optional caption below QR SVG.
        caption: Option<String>,
        /// Inline SVG markup.
        qr_svg: String,
        /// Canonical QR URL (`?src=qr`).
        qr_url: String,
    },
}

/// Prepares sanitized [`BioPageViewModel`] structures for [`crate::render::render_biopage_html`].
#[derive(Debug, Clone)]
pub struct BioPageViewModelBuilder {
    config: BiopageConfig,
    icon_renderer: SocialIconRenderer,
    qr_generator: BioPageQrGenerator,
    url_builder: BioPageUrlBuilder,
    pixel_renderer: PixelScriptRenderer,
}

impl BioPageViewModelBuilder {
    /// Creates a [`BioPageViewModelBuilder`] from [`BiopageConfig`].
    #[must_use]
    pub fn from_config(config: &BiopageConfig) -> Self {
        Self {
            config: config.clone(),
            icon_renderer: SocialIconRenderer,
            qr_generator: BioPageQrGenerator::new(config.qr.clone()),
            url_builder: BioPageUrlBuilder::from_config(config),
            pixel_renderer: PixelScriptRenderer,
        }
    }

    /// Builds the full [`BioPageViewModel`] for a published [`CachedBioPage`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::QrGeneration`] if a `qr_card` block fails QR code rendering.
    pub fn build(
        &self,
        page: &CachedBioPage,
        link_manager: Option<&LinkManager>,
        now_unix: Option<i64>,
        app_url: Option<&str>,
    ) -> Result<BioPageViewModel, BioPageError> {
        let mut blocks = Vec::new();
        for block in page.active_blocks(now_unix) {
            blocks.push(self.present_block(page, block, link_manager, app_url)?);
        }

        let seo_title = page
            .seo_title
            .clone()
            .unwrap_or_else(|| format!("{} (@{})", page.display_name, page.handle));
        let seo_description = page
            .seo_description
            .clone()
            .or_else(|| page.bio.clone())
            .unwrap_or_default();

        Ok(BioPageViewModel {
            handle: page.handle.clone(),
            display_name: page.display_name.clone(),
            bio: page.bio.clone(),
            avatar_url: page.avatar_url.clone(),
            initials: build_initials(&page.display_name, &page.handle),
            primary_color: page.theme.primary_color.clone(),
            theme_mode: page.theme.mode,
            seo_title,
            seo_description,
            canonical_url: self.url_builder.public_url(&page.handle, false, app_url),
            pixels_html: self
                .pixel_renderer
                .render_all(&page.pixels, self.config.pixels.allow_custom_scripts),
            blocks,
        })
    }

    fn present_block(
        &self,
        page: &CachedBioPage,
        block: &CachedBioBlock,
        link_manager: Option<&LinkManager>,
        app_url: Option<&str>,
    ) -> Result<PresentedBlock, BioPageError> {
        match block.block_type {
            BlockType::Link => Ok(self.present_link_block(block, link_manager)),
            BlockType::Social => Ok(self.present_social_block(block)),
            BlockType::Contact => Ok(PresentedBlock::Contact {
                label: block.label.clone(),
                items: self.build_contact_items(block.payload.as_ref()),
            }),
            BlockType::Heading => Ok(PresentedBlock::Heading {
                label: block.label.clone().unwrap_or_default(),
                subtitle: json_str(block.payload.as_ref(), "subtitle"),
            }),
            BlockType::Text => Ok(PresentedBlock::Text {
                label: block.label.clone(),
                body: json_str(block.payload.as_ref(), "body").unwrap_or_default(),
            }),
            BlockType::Divider => Ok(PresentedBlock::Divider),
            BlockType::QrCard => self.present_qr_card_block(page, block, app_url),
        }
    }

    fn present_link_block(
        &self,
        block: &CachedBioBlock,
        link_manager: Option<&LinkManager>,
    ) -> PresentedBlock {
        let href = match (&block.link_slug, link_manager) {
            (Some(slug), Some(mgr)) => mgr.short_url(slug),
            (Some(slug), None) => format!("/l/{slug}"),
            (None, _) => block.url.clone().unwrap_or_else(|| "#".to_owned()),
        };

        PresentedBlock::Link {
            label: block.label.clone().unwrap_or_default(),
            href,
            subtitle: json_str(block.payload.as_ref(), "subtitle"),
        }
    }

    fn present_social_block(&self, block: &CachedBioBlock) -> PresentedBlock {
        let platform = json_str(block.payload.as_ref(), "platform")
            .and_then(|s| s.parse::<SocialPlatform>().ok())
            .unwrap_or(SocialPlatform::Website);

        PresentedBlock::Social {
            label: block
                .label
                .clone()
                .unwrap_or_else(|| platform.label().to_owned()),
            href: block.url.clone().unwrap_or_else(|| "#".to_owned()),
            platform,
            icon_svg: self.icon_renderer.render(platform),
        }
    }

    fn present_qr_card_block(
        &self,
        page: &CachedBioPage,
        block: &CachedBioBlock,
        app_url: Option<&str>,
    ) -> Result<PresentedBlock, BioPageError> {
        let override_size = block
            .payload
            .as_ref()
            .and_then(|v| v.get("size"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        let qr_url = self.url_builder.public_url(&page.handle, true, app_url);
        let qr_svg = self
            .qr_generator
            .svg(&qr_url, page.qr_options.as_ref(), override_size)?;

        Ok(PresentedBlock::QrCard {
            label: block
                .label
                .clone()
                .unwrap_or_else(|| "Scan QR Code".to_owned()),
            caption: json_str(block.payload.as_ref(), "caption"),
            qr_svg,
            qr_url,
        })
    }

    fn build_contact_items(&self, payload: Option<&Value>) -> Vec<ContactItem> {
        let mut items = Vec::new();
        if let Some(email) = json_str(payload, "email") {
            items.push(ContactItem {
                kind: "email",
                label: "Email",
                href: Some(format!("mailto:{email}")),
                display: email,
                icon_svg: self.icon_renderer.render(SocialPlatform::Email),
            });
        }
        if let Some(phone) = json_str(payload, "phone") {
            let digits: String = phone.chars().filter(|c| !c.is_whitespace()).collect();
            items.push(ContactItem {
                kind: "phone",
                label: "Phone",
                href: Some(format!("tel:{digits}")),
                display: phone,
                icon_svg: self.icon_renderer.render(SocialPlatform::Phone),
            });
        }
        if let Some(wa) = json_str(payload, "whatsapp") {
            let href = if wa.starts_with("https://") {
                wa.clone()
            } else {
                let digits: String = wa.chars().filter(char::is_ascii_digit).collect();
                format!("https://wa.me/{digits}")
            };
            items.push(ContactItem {
                kind: "whatsapp",
                label: "WhatsApp",
                href: Some(href),
                display: wa,
                icon_svg: self.icon_renderer.render(SocialPlatform::WhatsApp),
            });
        }
        if let Some(site) = json_str(payload, "website") {
            items.push(ContactItem {
                kind: "website",
                label: "Website",
                href: Some(site.clone()),
                display: site,
                icon_svg: self.icon_renderer.render(SocialPlatform::Website),
            });
        }
        if let Some(location) = json_str(payload, "location") {
            items.push(ContactItem {
                kind: "location",
                label: "Location",
                href: None,
                display: location,
                icon_svg: self.icon_renderer.location_pin(),
            });
        }
        items
    }
}

fn json_str(payload: Option<&Value>, key: &str) -> Option<String> {
    payload
        .and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn build_initials(display_name: &str, handle: &str) -> String {
    let trimmed = display_name.trim();
    let source = if trimmed.is_empty() { handle } else { trimmed };
    source.chars().take(2).collect::<String>().to_uppercase()
}
