use serde_json::Value;

use linkxtr_qrcode::colors::Rgb;
use linkxtr_qrcode::enums::{ErrorCorrectionLevel, EyeStyle, Format, Style};
use linkxtr_qrcode::generator::QrCode;
use linkxtr_qrcode::result::QrCodeResult;

use crate::config::QrDefaults;
use crate::error::BioPageError;

/// Generates branded scannable QR codes for bio pages using `linkxtr-qrcode`.
#[derive(Debug, Clone)]
pub struct BioPageQrGenerator {
    defaults: QrDefaults,
}

impl BioPageQrGenerator {
    /// Creates a [`BioPageQrGenerator`] seeded with [`QrDefaults`].
    #[must_use]
    pub const fn new(defaults: QrDefaults) -> Self {
        Self { defaults }
    }

    /// Generates an inline-ready SVG QR code for `url`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::QrGeneration`] if QR encoding or color/style parsing fails.
    pub fn svg(
        &self,
        url: &str,
        qr_options: Option<&Value>,
        override_size: Option<u32>,
    ) -> Result<String, BioPageError> {
        Ok(self.generate(url, qr_options, override_size)?.to_html())
    }

    /// Generates a Base64 SVG `data:image/svg+xml;base64,...` URI for `url`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::QrGeneration`] if QR encoding or color/style parsing fails.
    pub fn data_uri(
        &self,
        url: &str,
        qr_options: Option<&Value>,
        override_size: Option<u32>,
    ) -> Result<String, BioPageError> {
        Ok(self.generate(url, qr_options, override_size)?.to_data_uri())
    }

    fn generate(
        &self,
        url: &str,
        qr_options: Option<&Value>,
        override_size: Option<u32>,
    ) -> Result<QrCodeResult, BioPageError> {
        let overrides = qr_options.and_then(Value::as_object);

        let size = override_size.unwrap_or_else(|| {
            overrides
                .and_then(|m| m.get("size"))
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(self.defaults.size)
        });
        let margin = overrides
            .and_then(|m| m.get("margin"))
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(self.defaults.margin);

        let mut builder = QrCode::with_format(Format::Svg).margin(margin);
        if size > 0 {
            builder = builder.size(size);
        }

        let ec = str_option(overrides, "error_correction")
            .unwrap_or(self.defaults.error_correction.as_str());
        builder = builder.error_correction(parse_ec_level(ec));

        let style = str_option(overrides, "style").unwrap_or(self.defaults.style.as_str());
        if let Ok(parsed_style) = style.parse::<Style>() {
            builder = builder.style(parsed_style, None);
        }

        let eye_style =
            str_option(overrides, "eye_style").unwrap_or(self.defaults.eye_style.as_str());
        if let Ok(parsed_eye) = eye_style.parse::<EyeStyle>() {
            builder = builder.eye(parsed_eye);
        }

        let fg = str_option(overrides, "color").or(self.defaults.color.as_deref());
        if let Some(color_str) = fg {
            let rgb = Rgb::parse(color_str)?;
            builder = builder.color(rgb);
        }

        let bg =
            str_option(overrides, "background_color").or(self.defaults.background_color.as_deref());
        if let Some(bg_str) = bg {
            let rgb = Rgb::parse(bg_str)?;
            builder = builder.background_color(rgb);
        }

        Ok(builder.generate(url)?)
    }
}

fn str_option<'a>(map: Option<&'a serde_json::Map<String, Value>>, key: &str) -> Option<&'a str> {
    map.and_then(|m| m.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn parse_ec_level(raw: &str) -> ErrorCorrectionLevel {
    match raw.trim().to_ascii_uppercase().as_str() {
        "L" | "LOW" => ErrorCorrectionLevel::Low,
        "Q" | "QUARTILE" => ErrorCorrectionLevel::Quartile,
        "H" | "HIGH" => ErrorCorrectionLevel::High,
        _ => ErrorCorrectionLevel::Medium,
    }
}
