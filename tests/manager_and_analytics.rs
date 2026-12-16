use std::sync::Arc;

use chrono::{TimeZone, Utc};
use http::{HeaderMap, HeaderValue};
use serde_json::json;

use linkxtr_biopage::prelude::*;
use linkxtr_links::config::LinksConfig;
use linkxtr_links::engine::ClickContext;
use linkxtr_links::enums::PixelProvider;
use linkxtr_links::manager::LinkManager;
use linkxtr_links::models::{NewLinkCampaign, NewLinkPixel};

#[test]
fn manager_full_lifecycle_short_link_sync_cache_invalidation_and_analytics() {
    let store = Arc::new(InMemoryBioPageStore::new());
    let link_mgr = Arc::new(LinkManager::from_config(
        LinksConfig::default(),
        store.clone(),
    ));
    let mut cfg = BiopageConfig {
        base_url: Some("https://bio.linkx.tr".to_owned()),
        ..Default::default()
    };
    cfg.privacy.ip_hash_salt = Some("test-salt".to_owned());
    let mgr = BioPageManager::from_config(cfg, store, Arc::clone(&link_mgr));

    let campaign = link_mgr
        .create_campaign(NewLinkCampaign::new("Launch", "launch-2026"))
        .unwrap();
    let meta = link_mgr
        .create_pixel(NewLinkPixel::new("Meta", PixelProvider::Meta, "777888"))
        .unwrap();
    let ga4 = link_mgr
        .create_pixel(NewLinkPixel::new("GA4", PixelProvider::Ga4, "G-XYZ123"))
        .unwrap();

    let mut new_page = NewBioPage::new("Khaled", "Khaled Sadek");
    new_page.campaign_id = Some(campaign.id);
    new_page.bio = Some("Open source creator".to_owned());
    new_page.theme = Some(ThemeSettings::new("#10b981", ThemeMode::Dark).unwrap());
    let page = mgr.create(new_page, &[meta.id]).unwrap();
    assert_eq!(page.handle, "khaled");

    // Duplicate handle rejected
    assert!(matches!(
        mgr.create(NewBioPage::new("KHALED", "Dup"), &[]),
        Err(BioPageError::DuplicateHandle(_))
    ));

    // Add link block -> auto-creates bp-{ulid} short link
    let mut b_link = NewBioBlock::link("Launch Offer", "https://example.com/offer");
    b_link.payload = Some(json!({ "subtitle": "Early access" }));
    let b_link = mgr.add_block(page.id, b_link).unwrap();
    let linked_id = b_link.link_id.expect("expected auto-created short link");
    let linked = link_mgr
        .find_by_slug(
            &mgr.resolution()
                .resolve_by_handle("khaled", None)
                .unwrap()
                .blocks[0]
                .link_slug
                .clone()
                .unwrap(),
            None,
        )
        .unwrap()
        .unwrap();
    assert_eq!(linked.id, linked_id);
    assert_eq!(linked.campaign_id, Some(campaign.id));

    // Update block -> syncs destination_url and title to short link & invalidates cache
    let updated_block = mgr
        .update_block(
            b_link.id,
            BioBlockUpdate {
                label: Some(Some("Updated Offer".to_owned())),
                url: Some(Some("https://example.com/v2".to_owned())),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated_block.label.as_deref(), Some("Updated Offer"));
    let updated_link = link_mgr.find_by_slug(&linked.slug, None).unwrap().unwrap();
    assert_eq!(updated_link.destination_url, "https://example.com/v2");
    assert_eq!(updated_link.title.as_deref(), Some("Updated Offer"));

    // Add other block types and reorder
    let b_heading = mgr
        .add_block(page.id, NewBioBlock::heading("About"))
        .unwrap();
    let b_divider = mgr.add_block(page.id, NewBioBlock::divider()).unwrap();
    let reordered = mgr
        .reorder_blocks(page.id, &[b_heading.id, b_link.id, b_divider.id])
        .unwrap();
    assert_eq!(reordered[0].id, b_heading.id);
    assert_eq!(reordered[1].id, b_link.id);
    assert_eq!(reordered[2].id, b_divider.id);

    // Sync pixels -> updates bio page & linked short link
    mgr.sync_pixels(page.id, &[meta.id, ga4.id]).unwrap();
    let pixels_html = mgr.render_pixels(page.id, None).unwrap();
    assert!(pixels_html.contains("777888"));
    assert!(pixels_html.contains("G-XYZ123"));

    // Draft -> 404, Archived -> 410, Published -> 200
    mgr.draft(page.id).unwrap();
    assert!(matches!(
        mgr.resolution().resolve_published_by_handle("khaled", None),
        Err(BioPageError::NotFound(_))
    ));
    mgr.archive(page.id).unwrap();
    assert!(matches!(
        mgr.resolution().resolve_published_by_handle("khaled", None),
        Err(BioPageError::Archived(_))
    ));
    mgr.publish(page.id).unwrap();

    // Render and ingest 2 views (1 QR human from EG, 1 desktop direct bot from US)
    let ts1 = Utc.with_ymd_and_hms(2026, 12, 15, 10, 0, 0).unwrap();
    let mut headers1 = HeaderMap::new();
    headers1.insert("cf-ipcountry", HeaderValue::from_static("EG"));
    let ctx1 = ViewContext {
        ip_address: Some("203.0.113.10".to_owned()),
        headers: headers1.clone(),
        user_agent: Some(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile/15E148".to_owned(),
        ),
        referrer: Some("https://x.com/khaled".to_owned()),
        query_string: Some("src=qr".to_owned()),
        app_url: None,
        timestamp: Some(ts1),
    };
    let (outcome, pending1) = mgr.resolve_and_render("Khaled", None, &ctx1).unwrap();
    assert!(outcome.html.contains("Updated Offer"));
    assert!(outcome.html.contains(&linked.slug));
    let view1 = mgr.resolution().ingest_view(&pending1).unwrap();
    assert!(view1.is_qr_scan);
    assert_eq!(view1.country_code.as_deref(), Some("EG"));
    assert_eq!(view1.referrer_domain.as_deref(), Some("x.com"));
    assert_eq!(view1.ip_hash.len(), 64);

    let ts2 = Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap();
    let mut headers2 = HeaderMap::new();
    headers2.insert("cf-ipcountry", HeaderValue::from_static("US"));
    let ctx2 = ViewContext {
        ip_address: Some("198.51.100.7".to_owned()),
        headers: headers2,
        user_agent: Some("Twitterbot/1.0".to_owned()),
        referrer: None,
        query_string: None,
        app_url: None,
        timestamp: Some(ts2),
    };
    let (_, pending2) = mgr.resolve_and_render("khaled", None, &ctx2).unwrap();
    mgr.resolution().ingest_view(&pending2).unwrap();

    // Record 1 short-link click on the auto-created link
    let (_, click) = link_mgr
        .resolve(
            &linked.slug,
            None,
            &ClickContext {
                ip_address: Some("203.0.113.10".to_owned()),
                headers: headers1,
                query_string: Some("src=qr".to_owned()),
                timestamp: Some(ts1),
                ..Default::default()
            },
        )
        .unwrap();
    link_mgr
        .redirection()
        .ingest_click(&click.unwrap())
        .unwrap();

    // Verify all 7 analytics methods
    let latest = mgr.find_by_handle("khaled", None).unwrap().unwrap();
    let summary = mgr.analytics().summary(&latest, None, None, None).unwrap();
    assert_eq!(summary.total_views, 2);
    assert_eq!(summary.unique_visitors, 2);
    assert_eq!(summary.qr_scans, 1);
    assert_eq!(summary.human_views, 1);
    assert_eq!(summary.bot_views, 1);
    assert_eq!(summary.total_block_clicks, 1);
    assert_eq!(summary.click_through_rate, 50.0);

    let daily = mgr
        .analytics()
        .views_per_day(&latest, None, None, None)
        .unwrap();
    assert_eq!(daily.len(), 2);
    assert_eq!(daily[0].date, "2026-12-15");
    assert_eq!(daily[1].date, "2026-12-16");

    let countries = mgr
        .analytics()
        .views_by_country(&latest, None, None, None)
        .unwrap();
    assert_eq!(countries.len(), 2);

    let devices = mgr
        .analytics()
        .views_by_device(&latest, None, None, None)
        .unwrap();
    assert_eq!(devices.len(), 2);

    let referrers = mgr
        .analytics()
        .top_referrers(&latest, None, None, None, Some(10))
        .unwrap();
    assert_eq!(referrers.len(), 2);
    assert!(referrers.iter().any(|r| r.referrer_domain == "DIRECT"));
    assert!(referrers.iter().any(|r| r.referrer_domain == "x.com"));

    let breakdown = mgr
        .analytics()
        .block_click_breakdown(&latest, None, None, None)
        .unwrap();
    assert_eq!(breakdown.len(), 1);
    assert_eq!(breakdown[0].total_clicks, 1);
    assert_eq!(breakdown[0].ctr_percentage, 50.0);

    let matrix = mgr
        .analytics()
        .country_by_block_matrix(&latest, None, None, None)
        .unwrap();
    assert_eq!(matrix.len(), 1);
    assert_eq!(matrix[0].country_code, "EG");
    assert_eq!(matrix[0].total_clicks, 1);

    // Handle rename invalidates old cache key
    mgr.update(
        page.id,
        BioPageUpdate {
            handle: Some("khaled-new".to_owned()),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert!(matches!(
        mgr.resolution().resolve_by_handle("khaled", None),
        Err(BioPageError::NotFound(_))
    ));
    assert!(
        mgr.resolution()
            .resolve_by_handle("khaled-new", None)
            .is_ok()
    );

    // QR generation works cleanly
    let qr_svg = mgr.qr_code_svg(&latest).unwrap();
    assert!(qr_svg.contains("<svg "));
    let qr_uri = mgr.qr_code_data_uri(&latest).unwrap();
    assert!(qr_uri.starts_with("data:image/svg+xml;base64,"));
}
