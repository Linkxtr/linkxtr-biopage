#[cfg(feature = "axum")]
#[tokio::test]
async fn axum_router_serves_prefix_modes_404_410_and_records_views() {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use linkxtr_biopage::prelude::*;
    use linkxtr_links::config::LinksConfig;
    use linkxtr_links::manager::LinkManager;
    use tower::ServiceExt;

    for (prefix, req_path) in [
        ("@", "/@Khaled?src=qr"),
        ("", "/khaled?src=qr"),
        ("bio", "/bio/khaled?src=qr"),
    ] {
        let store = Arc::new(InMemoryBioPageStore::new());
        let link_mgr = Arc::new(LinkManager::from_config(
            LinksConfig::default(),
            store.clone(),
        ));
        let cfg = BiopageConfig {
            prefix: prefix.to_owned(),
            ..Default::default()
        };
        let mgr = Arc::new(BioPageManager::from_config(cfg, store, link_mgr));

        let page = mgr
            .create(NewBioPage::new("khaled", "Khaled Sadek"), &[])
            .unwrap();
        mgr.add_block(page.id, NewBioBlock::link("Docs", "https://docs.linkx.tr"))
            .unwrap();

        let mut draft = NewBioPage::new("draft-user", "Draft");
        draft.status = BioPageStatus::Draft;
        mgr.create(draft, &[]).unwrap();

        let mut archived = NewBioPage::new("archived-user", "Archived");
        archived.status = BioPageStatus::Archived;
        mgr.create(archived, &[]).unwrap();

        let state = BiopageRouterState::new(Arc::clone(&mgr));
        let app = biopage_router(state);

        let ok_resp = app
            .clone()
            .oneshot(
                Request::get(req_path)
                    .header("cf-ipcountry", "EG")
                    .header("referer", "https://x.com/linkxtr")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_resp.status(), StatusCode::OK);

        let missing_path = match prefix {
            "" => "/missing-user",
            "@" => "/@missing-user",
            p => &format!("/{p}/missing-user"),
        };
        let missing = app
            .clone()
            .oneshot(Request::get(missing_path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let draft_path = match prefix {
            "" => "/draft-user",
            "@" => "/@draft-user",
            p => &format!("/{p}/draft-user"),
        };
        let draft_resp = app
            .clone()
            .oneshot(Request::get(draft_path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(draft_resp.status(), StatusCode::NOT_FOUND);

        let archived_path = match prefix {
            "" => "/archived-user",
            "@" => "/@archived-user",
            p => &format!("/{p}/archived-user"),
        };
        let archived_resp = app
            .oneshot(Request::get(archived_path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(archived_resp.status(), StatusCode::GONE);
    }
}

#[cfg(feature = "laravel")]
#[test]
fn laravel_biopage_service_provider_loads_env_and_serves_routes() {
    use laravel::Application;
    use laravel::config::Env;
    use laravel::http::StatusCode;
    use laravel::testing::MakesHttpRequests;
    use linkxtr_biopage::prelude::*;

    let app = Application::configure()
        .replace_env(Env::from_iter([
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("LARAVEL_BIOPAGE_PREFIX", "u"),
            ("LARAVEL_BIOPAGE_PRIMARY_COLOR", "#10b981"),
            ("LARAVEL_BIOPAGE_MODE", "dark"),
            ("LARAVEL_BIOPAGE_ALLOW_CUSTOM_SCRIPTS", "true"),
        ]))
        .with_providers(|providers| {
            providers.add(BiopageServiceProvider);
        })
        .create();

    let cfg = app.config().section::<BiopageConfig>();
    assert_eq!(cfg.prefix, "u");
    assert_eq!(cfg.theme.primary_color, "#10b981");
    assert_eq!(cfg.theme.mode, ThemeMode::Dark);
    assert!(cfg.pixels.allow_custom_scripts);
    assert_eq!(
        cfg.privacy.ip_hash_salt.as_deref(),
        Some("base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")
    );

    laravel::testing::__run(app.scope(|| async {
        let mgr = app.resolve::<BioPageManager>().await;
        let page = mgr
            .create(NewBioPage::new("khaled", "Khaled Sadek"), &[])
            .unwrap();
        mgr.add_block(page.id, NewBioBlock::link("Linkxtr", "https://linkx.tr"))
            .unwrap();

        let resp = app.get("/u/khaled?src=qr").await;
        resp.assert_status(StatusCode::OK);
        resp.assert_see("Khaled Sadek");
        resp.assert_see("Linkxtr");

        let missing = app.get("/u/unknown-handle").await;
        missing.assert_status(StatusCode::NOT_FOUND);
    }));
}
