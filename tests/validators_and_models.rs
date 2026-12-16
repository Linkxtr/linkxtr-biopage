use chrono::{Duration, Utc};
use serde_json::json;

use linkxtr_biopage::prelude::*;

#[test]
fn handle_validator_normalizes_checks_format_and_blocks_reserved() {
    let reserved: Vec<String> = DEFAULT_RESERVED_HANDLES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();

    assert_eq!(
        HandleValidator::normalize("  Khaled.Sadek  "),
        "khaled.sadek"
    );
    assert_eq!(
        HandleValidator::validate("  Khaled_01  ", &reserved).unwrap(),
        "khaled_01"
    );
    assert_eq!(HandleValidator::validate("a", &reserved).unwrap(), "a");
    assert_eq!(
        HandleValidator::validate(&"a".repeat(64), &reserved)
            .unwrap()
            .len(),
        64
    );

    for bad in [
        "",
        "   ",
        "john..doe",
        ".leading",
        "trailing.",
        "-dash",
        "dash-",
        "has space",
        "bad@char",
        &"x".repeat(65),
    ] {
        assert!(
            matches!(
                HandleValidator::validate(bad, &reserved),
                Err(BioPageError::InvalidHandle(_))
            ),
            "expected invalid handle for {bad:?}"
        );
    }

    for res in DEFAULT_RESERVED_HANDLES {
        assert!(
            matches!(
                HandleValidator::validate(&res.to_uppercase(), &reserved),
                Err(BioPageError::InvalidHandle(_))
            ),
            "expected reserved handle rejection for {res}"
        );
    }
}

#[test]
fn theme_validator_enforces_strict_hex_and_allowed_keys() {
    let defaults = ThemeDefaults::default();
    let resolved = ThemeValidator::resolve_defaults(&defaults);
    assert_eq!(resolved.primary_color, "#ff5600");
    assert_eq!(resolved.mode, ThemeMode::System);

    let parsed = ThemeValidator::validate_json(
        &json!({ "primary_color": " #10B981 ", "mode": "DARK" }),
        &defaults,
    )
    .unwrap();
    assert_eq!(parsed.primary_color, "#10b981");
    assert_eq!(parsed.mode, ThemeMode::Dark);

    assert!(matches!(
        ThemeValidator::validate_json(&json!({ "primary_color": "#fff" }), &defaults),
        Err(BioPageError::InvalidTheme(_))
    ));
    assert!(matches!(
        ThemeValidator::validate_json(&json!({ "primary_color": "#12345g" }), &defaults),
        Err(BioPageError::InvalidTheme(_))
    ));
    assert!(matches!(
        ThemeValidator::validate_json(&json!({ "mode": "sepia" }), &defaults),
        Err(BioPageError::InvalidTheme(_))
    ));
    assert!(matches!(
        ThemeValidator::validate_json(&json!({ "background": "#000000" }), &defaults),
        Err(BioPageError::InvalidTheme(_))
    ));
}

#[test]
fn safe_url_validator_blocks_xss_and_validates_schemes() {
    assert!(SafeUrlValidator::is_safe_url(
        "https://example.com/path?a=1",
        &["http", "https"]
    ));
    assert!(SafeUrlValidator::is_safe_url(
        "http://localhost:8080/hi",
        &["http", "https"]
    ));
    assert!(SafeUrlValidator::is_safe_url(
        "mailto:hi@example.com?subject=Hello",
        &["mailto"]
    ));
    assert!(SafeUrlValidator::is_safe_url(
        "tel:+20 100 123 4567",
        &["tel"]
    ));
    assert!(SafeUrlValidator::is_safe_url(
        "sms:+1-555-0199?body=hi",
        &["sms"]
    ));

    for bad in [
        "",
        "   ",
        "//evil.com/steal",
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "file:///etc/passwd",
        "https://example.com/\x00bad",
        "https://example.com/\nbad",
        "https://",
        "mailto:not-an-email",
        "tel:123",
    ] {
        assert!(
            !SafeUrlValidator::is_safe_url(bad, &["http", "https", "mailto", "tel", "sms"]),
            "expected unsafe URL rejection for {bad:?}"
        );
    }
}

#[test]
fn block_validator_enforces_all_seven_block_contracts_and_schedule_windows() {
    // 1. link
    let v_link = BlockValidator::validate(
        BlockType::Link,
        Some("  Visit Docs  "),
        Some("https://docs.linkx.tr"),
        Some(&json!({ "subtitle": "  Rust SDK  " })),
        None,
        None,
    )
    .unwrap();
    assert_eq!(v_link.label.as_deref(), Some("Visit Docs"));
    assert_eq!(v_link.payload, Some(json!({ "subtitle": "Rust SDK" })));
    assert!(
        BlockValidator::validate(
            BlockType::Link,
            None,
            Some("https://a.com"),
            None,
            None,
            None
        )
        .is_err()
    );
    assert!(
        BlockValidator::validate(
            BlockType::Link,
            Some("X"),
            Some("javascript:alert(1)"),
            None,
            None,
            None
        )
        .is_err()
    );

    // 2. social (defaults label to SocialPlatform::label)
    let v_social = BlockValidator::validate(
        BlockType::Social,
        None,
        Some("https://github.com/Linkxtr"),
        Some(&json!({ "platform": "github" })),
        None,
        None,
    )
    .unwrap();
    assert_eq!(v_social.label.as_deref(), Some("GitHub"));
    assert!(
        BlockValidator::validate(
            BlockType::Social,
            None,
            Some("sms:+15550199"),
            Some(&json!({ "platform": "phone" })),
            None,
            None
        )
        .is_err()
    );

    // 3. contact
    let v_contact = BlockValidator::validate(
        BlockType::Contact,
        Some("Reach Us"),
        None,
        Some(&json!({
            "email": "team@linkx.tr",
            "phone": "+1 555 234 5678",
            "whatsapp": "https://wa.me/15552345678",
            "website": "https://linkx.tr",
            "location": "Cairo, Egypt"
        })),
        None,
        None,
    )
    .unwrap();
    assert!(v_contact.url.is_none());
    assert!(
        BlockValidator::validate(
            BlockType::Contact,
            None,
            Some("https://bad.com"),
            Some(&json!({ "email": "a@b.com" })),
            None,
            None
        )
        .is_err()
    );
    assert!(
        BlockValidator::validate(BlockType::Contact, None, None, Some(&json!({})), None, None)
            .is_err()
    );

    // 4. heading
    assert!(
        BlockValidator::validate(BlockType::Heading, Some("Projects"), None, None, None, None)
            .is_ok()
    );
    assert!(
        BlockValidator::validate(BlockType::Heading, Some(""), None, None, None, None).is_err()
    );

    // 5. text
    assert!(
        BlockValidator::validate(
            BlockType::Text,
            None,
            None,
            Some(&json!({ "body": "Hello world" })),
            None,
            None
        )
        .is_ok()
    );
    assert!(
        BlockValidator::validate(
            BlockType::Text,
            None,
            None,
            Some(&json!({ "body": "   " })),
            None,
            None
        )
        .is_err()
    );

    // 6. divider (normalizes label to None)
    let v_div =
        BlockValidator::validate(BlockType::Divider, Some("Ignored"), None, None, None, None)
            .unwrap();
    assert!(v_div.label.is_none());
    assert!(
        BlockValidator::validate(
            BlockType::Divider,
            None,
            None,
            Some(&json!({ "x": 1 })),
            None,
            None
        )
        .is_err()
    );

    // 7. qr_card
    assert!(
        BlockValidator::validate(
            BlockType::QrCard,
            None,
            None,
            Some(&json!({ "caption": "Scan", "size": 240 })),
            None,
            None
        )
        .is_ok()
    );
    assert!(
        BlockValidator::validate(
            BlockType::QrCard,
            None,
            None,
            Some(&json!({ "size": 100 })),
            None,
            None
        )
        .is_err()
    );
    assert!(
        BlockValidator::validate(
            BlockType::QrCard,
            None,
            None,
            Some(&json!({ "size": 2000 })),
            None,
            None
        )
        .is_err()
    );

    // Schedule window check: ends_at < starts_at rejected
    let now = Utc::now();
    assert!(
        BlockValidator::validate(
            BlockType::Heading,
            Some("Future"),
            None,
            None,
            Some(now + Duration::hours(2)),
            Some(now + Duration::hours(1)),
        )
        .is_err()
    );
}

#[test]
fn cached_biopage_filters_active_and_scheduled_blocks() {
    let now = Utc::now().timestamp();
    let page = CachedBioPage {
        id: 1,
        uuid: "u-1".to_owned(),
        handle: "khaled".to_owned(),
        display_name: "Khaled".to_owned(),
        bio: None,
        avatar_url: None,
        seo_title: None,
        seo_description: None,
        theme: ThemeSettings::default(),
        qr_options: None,
        status: BioPageStatus::Published,
        campaign_id: None,
        tenant_id: None,
        blocks: vec![
            CachedBioBlock {
                id: 1,
                uuid: "b1".to_owned(),
                block_type: BlockType::Heading,
                label: Some("Visible".to_owned()),
                url: None,
                link_slug: None,
                payload: None,
                sort_order: 0,
                is_active: true,
                starts_at_timestamp: Some(now - 60),
                ends_at_timestamp: Some(now + 60),
            },
            CachedBioBlock {
                id: 2,
                uuid: "b2".to_owned(),
                block_type: BlockType::Divider,
                label: None,
                url: None,
                link_slug: None,
                payload: None,
                sort_order: 1,
                is_active: false,
                starts_at_timestamp: None,
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 3,
                uuid: "b3".to_owned(),
                block_type: BlockType::Divider,
                label: None,
                url: None,
                link_slug: None,
                payload: None,
                sort_order: 2,
                is_active: true,
                starts_at_timestamp: Some(now + 120),
                ends_at_timestamp: None,
            },
            CachedBioBlock {
                id: 4,
                uuid: "b4".to_owned(),
                block_type: BlockType::Divider,
                label: None,
                url: None,
                link_slug: None,
                payload: None,
                sort_order: 3,
                is_active: true,
                starts_at_timestamp: None,
                ends_at_timestamp: Some(now - 10),
            },
        ],
        pixels: vec![],
    };

    let active = page.active_blocks(Some(now));
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].id, 1);
}
