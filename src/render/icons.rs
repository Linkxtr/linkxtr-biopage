use crate::enums::SocialPlatform;

/// Renders crisp inline SVG icons for all `13` [`SocialPlatform`] variants and contact pins.
#[derive(Debug, Default, Clone, Copy)]
pub struct SocialIconRenderer;

impl SocialIconRenderer {
    /// Renders an inline `<svg>` icon for `platform`.
    #[must_use]
    pub fn render(&self, platform: SocialPlatform) -> String {
        let inner = match platform {
            SocialPlatform::Instagram => {
                r#"<rect x="2" y="2" width="20" height="20" rx="5"/><circle cx="12" cy="12" r="4"/><circle cx="17.5" cy="6.5" r="1" fill="currentColor"/>"#
            }
            SocialPlatform::TikTok => r#"<path d="M9 12a4 4 0 1 0 4 4V4a5 5 0 0 0 5 5"/>"#,
            SocialPlatform::YouTube => {
                r#"<rect x="2" y="5" width="20" height="14" rx="4"/><polygon points="10,9 16,12 10,15" fill="currentColor"/>"#
            }
            SocialPlatform::X => r#"<path d="M4 4l16 16M20 4L4 20"/>"#,
            SocialPlatform::LinkedIn => {
                r#"<rect x="2" y="2" width="20" height="20" rx="3"/><path d="M7 10v7M7 7v.01M11 17v-7M11 13a3 3 0 0 1 6 0v4"/>"#
            }
            SocialPlatform::GitHub => {
                r#"<path d="M9 19c-4.3 1.4-4.3-2.5-6-3m12 5v-3.5c0-1 .1-1.4-.5-2 2.8-.3 5.5-1.4 5.5-6a4.6 4.6 0 0 0-1.3-3.2 4.2 4.2 0 0 0-.1-3.2s-1.1-.3-3.5 1.3a12.3 12.3 0 0 0-6.2 0C6.5 2.8 5.4 3.1 5.4 3.1a4.2 4.2 0 0 0-.1 3.2A4.6 4.6 0 0 0 4 9.5c0 4.6 2.7 5.7 5.5 6-.6.6-.6 1.2-.5 2V21"/>"#
            }
            SocialPlatform::Facebook => {
                r#"<path d="M18 2h-3a5 5 0 0 0-5 5v3H7v4h3v8h4v-8h3l1-4h-4V7a1 1 0 0 1 1-1h3z"/>"#
            }
            SocialPlatform::Snapchat => {
                r#"<path d="M12 3c-2.8 0-5 2.1-5 5.2v2.1c-.8.2-1.5.5-1.5 1.1 0 .5.6.8 1.2 1-.4 1.6-1.6 2.8-3.2 3.3.3.7 1.3 1.1 2.5 1.2.4.7 1 1.1 1.8 1.1.8 0 1.4-.3 2.2-.3s1.4.3 2.2.3c.8 0 1.4-.4 1.8-1.1 1.2-.1 2.2-.5 2.5-1.2-1.6-.5-2.8-1.7-3.2-3.3.6-.2 1.2-.5 1.2-1 0-.6-.7-.9-1.5-1.1V8.2C17 5.1 14.8 3 12 3z"/>"#
            }
            SocialPlatform::WhatsApp => {
                r#"<path d="M21 11.5a8.5 8.5 0 0 1-12.5 7.5L3 21l2-5.2A8.5 8.5 0 1 1 21 11.5z"/><path d="M9.5 9.5c.3 2.1 2.4 4.2 4.5 4.5"/>"#
            }
            SocialPlatform::Telegram => {
                r#"<path d="M21 4L3 11l6 2 2 6 3-4 4 3 3-14z"/><path d="M9 13l8-5"/>"#
            }
            SocialPlatform::Website => {
                r#"<circle cx="12" cy="12" r="9"/><path d="M3.6 9h16.8M3.6 15h16.8M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#
            }
            SocialPlatform::Email => {
                r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M2 6l10 7 10-7"/>"#
            }
            SocialPlatform::Phone => {
                r#"<path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72c.13.96.36 1.9.7 2.81a2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45c.91.34 1.85.57 2.81.7A2 2 0 0 1 22 16.92z"/>"#
            }
        };

        wrap_svg(inner)
    }

    /// Renders a location pin icon for contact address items.
    #[must_use]
    pub fn location_pin(&self) -> String {
        wrap_svg(
            r#"<path d="M12 21s-6-5.3-6-10a6 6 0 1 1 12 0c0 4.7-6 10-6 10z"/><circle cx="12" cy="11" r="2"/>"#,
        )
    }
}

fn wrap_svg(inner: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{inner}</svg>"#
    )
}
