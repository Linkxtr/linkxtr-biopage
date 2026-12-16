use serde_json::json;

use linkxtr_biopage::prelude::*;
use linkxtr_links::enums::PixelProvider;
use linkxtr_links::models::PixelPayload;

#[test]
fn url_builder_handles_prefix_modes_domain_base_url_and_qr_param() {
    let mut cfg = BiopageConfig::default();
    let builder = BioPageUrlBuilder::from_config(&cfg);
    assert_eq!(builder.route_uri(), "@{handle}");
    assert_eq!(builder.public_path(" Khaled "), "@khaled");
    assert_eq!(builder.public_url("khaled", false, None), "/@khaled");
    assert_eq!(builder.public_url("khaled", true, None), "/@khaled?src=qr");

    cfg.prefix = String::new();
    cfg.domain = Some("bio.linkx.tr/".to_owned());
    let root_builder = BioPageUrlBuilder::from_config(&cfg);
    assert_eq!(root_builder.route_uri(), "{handle}");
    assert_eq!(
        root_builder.public_url("khaled", false, None),
        "https://bio.linkx.tr/khaled"
    );
    assert_eq!(
        root_builder.public_url("khaled", true, None),
        "https://bio.linkx.tr/khaled?src=qr"
    );

    cfg.prefix = "/bio/".to_owned();
    cfg.base_url = Some("https://custom.example.com/app/".to_owned());
    let custom_builder = BioPageUrlBuilder::from_config(&cfg);
    assert_eq!(custom_builder.route_uri(), "bio/{handle}");
    assert_eq!(
        custom_builder.public_url("khaled", false, None),
        "https://custom.example.com/app/bio/khaled"
    );
    assert_eq!(
        custom_builder.public_url("khaled", true, None),
        "https://custom.example.com/app/bio/khaled?src=qr"
    );
}

#[test]
fn social_icons_and_qr_generator_produce_valid_svgs_and_data_uris() {
    let renderer = SocialIconRenderer;
    for platform in SocialPlatform::ALL {
        let svg = renderer.render(platform);
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
    }
    assert!(renderer.location_pin().contains("<circle "));

    let qr = BioPageQrGenerator::new(QrDefaults::default());
    let svg = qr
        .svg(
            "https://bio.linkx.tr/@khaled?src=qr",
            Some(&json!({ "color": "#10b981", "style": "dot", "eye_style": "rounded" })),
            Some(200),
        )
        .unwrap();
    assert!(svg.contains("<svg "));
    assert!(!svg.contains("<?xml"));

    let uri = qr
        .data_uri("https://bio.linkx.tr/@khaled?src=qr", None, None)
        .unwrap();
    assert!(uri.starts_with("data:image/svg+xml;base64,"));
}

#[test]
fn html_renderer_produces_theme_vars_blocks_og_tags_and_xss_safe_pixels() {
    let mut cfg = BiopageConfig {
        base_url: Some("https://bio.linkx.tr".to_owned()),
        ..Default::default()
    };
    cfg.pixels.allow_custom_scripts = false;

    let page = CachedBioPage {
        id: 1,
        uuid: "page-1".to_owned(),
        handle: "khaled".to_owned(),
        display_name: "Khaled <Sadek>".to_owned(),
        bio: Some("Line 1 & <script>bad</script>".to_owned()),
        avatar_url: None,
        seo_title: None,
        seo_description: None,
        theme: ThemeSettings::new("#10b981", ThemeMode::Dark).unwrap(),
        qr_options: None,
        status: BioPageStatus::Published,
        campaign_id: None,
        tenant_id: None,
        blocks: vec![
            CachedBioBlock {
                id: 1,
                uuid: "b1".to_owned(),
                block_type: BlockType::Link,
                label: Some("Docs".to_owned()),
                url: Some("https://docs.linkx.tr".to_owned()),
                link_slug: Some("bp-123".to_owned()),
                payload: Some(json!({ "subtitle": "Start here" })),
                sort_order: 0,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 2,
                uuid: "b2".to_owned(),
                block_type: BlockType::Social,
                label: Some("GitHub".to_owned()),
                url: Some("https://github.com/Linkxtr".to_owned()),
                link_slug: None,
                payload: Some(json!({ "platform": "github" })),
                sort_order: 1,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 3,
                uuid: "b3".to_owned(),
                block_type: BlockType::Contact,
                label: Some("Contact".to_owned()),
                url: None,
                link_slug: None,
                payload: Some(json!({ "email": "hi@linkx.tr", "location": "Cairo" })),
                sort_order: 2,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 4,
                uuid: "b4".to_owned(),
                block_type: BlockType::Heading,
                label: Some("Section".to_owned()),
                url: None,
                link_slug: None,
                payload: Some(json!({ "subtitle": "Sub" })),
                sort_order: 3,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 5,
                uuid: "b5".to_owned(),
                block_type: BlockType::Text,
                label: Some("Note".to_owned()),
                url: None,
                link_slug: None,
                payload: Some(json!({ "body": "Line A\nLine B <tag>" })),
                sort_order: 4,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 6,
                uuid: "b6".to_owned(),
                block_type: BlockType::Divider,
                label: None,
                url: None,
                link_slug: None,
                payload: None,
                sort_order: 5,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 7,
                uuid: "b7".to_owned(),
                block_type: BlockType::QrCard,
                label: None,
                url: None,
                link_slug: None,
                payload: Some(json!({ "caption": "Scan me", "size": 160 })),
                sort_order: 6,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
        ],
        pixels: vec![
            PixelPayload {
                provider: PixelProvider::Meta,
                pixel_id: "555666".to_owned(),
                custom_script: None,
            },
            PixelPayload {
                provider: PixelProvider::Custom,
                pixel_id: "custom".to_owned(),
                custom_script: Some("<script>window.__blocked=1;</script>".to_owned()),
            },
        ],
    };

    let vm = BioPageViewModelBuilder::from_config(&cfg)
        .build(&page, None, None, None)
        .unwrap();
    assert_eq!(vm.initials, "KH");
    let html = render_biopage_html(&vm);

    assert!(html.contains(r#"data-theme="dark""#));
    assert!(html.contains("--bp-primary: #10b981;"));
    assert!(html.contains("--bp-bg: #ffffff;"));
    assert!(html.contains("--bp-bg: #09090b;"));
    assert!(html.contains(r#"<link rel="canonical" href="https://bio.linkx.tr/@khaled">"#));
    assert!(html.contains(r#"href="/l/bp-123""#));
    assert!(html.contains("Khaled &lt;Sadek&gt;"));
    assert!(!html.contains("<script>bad</script>"));
    assert!(html.contains("Line A<br>\nLine B &lt;tag&gt;"));
    assert!(html.contains(r#"<hr class="bp-divider">"#));
    assert!(html.contains("Scan QR Code"));
    assert!(html.contains("Scan me"));
    assert!(html.contains(r#"fbq('init', "555666")"#));
    assert!(!html.contains("window.__blocked"));
}
