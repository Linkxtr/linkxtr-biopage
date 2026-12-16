//! View-model construction, inline SVG social icons, QR generation, and HTML page rendering.

/// HTML document renderer matching `show.blade.php`.
pub mod html;
/// Bundled inline SVG social and contact icons.
pub mod icons;
/// Branded QR code SVG and Data URI generator via `linkxtr-qrcode`.
pub mod qr;
/// View-model preparation for public bio page rendering.
pub mod view_model;

pub use html::render_biopage_html;
pub use icons::SocialIconRenderer;
pub use qr::BioPageQrGenerator;
pub use view_model::{BioPageViewModel, BioPageViewModelBuilder, ContactItem, PresentedBlock};
