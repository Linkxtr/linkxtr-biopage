use std::fmt::Write as _;

use linkxtr_links::pixel::html_escape;

use crate::render::{BioPageViewModel, PresentedBlock};

const BIOPAGE_STYLES: &str = r#":root {
            --bp-primary: __BP_PRIMARY__;
            --bp-bg: #ffffff;
            --bp-surface: #f4f4f5;
            --bp-surface-hover: #e4e4e7;
            --bp-border: #e4e4e7;
            --bp-text: #09090b;
            --bp-muted: #52525b;
            --bp-on-primary: #ffffff;
        }
        [data-theme="dark"] {
            --bp-bg: #09090b;
            --bp-surface: #18181b;
            --bp-surface-hover: #27272a;
            --bp-border: #27272a;
            --bp-text: #fafafa;
            --bp-muted: #a1a1aa;
        }
        @media (prefers-color-scheme: dark) {
            [data-theme="system"] {
                --bp-bg: #09090b;
                --bp-surface: #18181b;
                --bp-surface-hover: #27272a;
                --bp-border: #27272a;
                --bp-text: #fafafa;
                --bp-muted: #a1a1aa;
            }
        }
        * { box-sizing: border-box; }
        body {
            margin: 0;
            min-height: 100vh;
            background: var(--bp-bg);
            color: var(--bp-text);
            font-family: ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
            line-height: 1.5;
            -webkit-font-smoothing: antialiased;
        }
        .bp-wrap { max-width: 520px; margin: 0 auto; padding: 3rem 1.25rem 4rem; }
        .bp-header { text-align: center; margin-bottom: 2rem; }
        .bp-avatar {
            width: 88px; height: 88px; border-radius: 9999px; object-fit: cover;
            border: 2px solid var(--bp-primary); display: inline-flex; align-items: center;
            justify-content: center; margin-bottom: 1rem; font-weight: 700; font-size: 1.5rem;
            background: var(--bp-primary); color: var(--bp-on-primary);
        }
        .bp-name { margin: 0; font-size: 1.5rem; font-weight: 700; letter-spacing: -0.02em; }
        .bp-handle { margin: 0.25rem 0 0; font-size: 0.9375rem; color: var(--bp-muted); }
        .bp-bio { margin: 0.875rem auto 0; max-width: 42ch; font-size: 0.95rem; color: var(--bp-muted); }
        .bp-blocks { display: flex; flex-direction: column; gap: 0.875rem; }
        .bp-link-btn {
            display: block; width: 100%; padding: 0.95rem 1.25rem; text-align: center;
            text-decoration: none; color: var(--bp-text); background: var(--bp-surface);
            border: 1px solid var(--bp-border); border-radius: 0.875rem; font-weight: 600;
            transition: transform 150ms ease, border-color 150ms ease, background-color 150ms ease;
        }
        .bp-link-btn:hover, .bp-link-btn:focus-visible {
            background: var(--bp-surface-hover); border-color: var(--bp-primary);
            outline: 2px solid transparent; transform: translateY(-1px);
        }
        .bp-link-btn:focus-visible { box-shadow: 0 0 0 2px var(--bp-primary); }
        .bp-link-sub { display: block; margin-top: 0.2rem; font-size: 0.8125rem; font-weight: 400; color: var(--bp-muted); }
        .bp-social-chip {
            display: flex; align-items: center; justify-content: center; gap: 0.6rem;
            padding: 0.8rem 1.1rem; border-radius: 0.875rem; text-decoration: none;
            color: var(--bp-text); background: var(--bp-surface); border: 1px solid var(--bp-border);
            font-weight: 500;
        }
        .bp-social-chip:hover { border-color: var(--bp-primary); background: var(--bp-surface-hover); }
        .bp-card {
            background: var(--bp-surface); border: 1px solid var(--bp-border);
            border-radius: 0.875rem; padding: 1rem 1.125rem;
        }
        .bp-card-title { margin: 0 0 0.65rem; font-size: 0.875rem; font-weight: 600; color: var(--bp-muted); text-transform: uppercase; letter-spacing: 0.04em; }
        .bp-contact-list { display: flex; flex-direction: column; gap: 0.5rem; }
        .bp-contact-item {
            display: flex; align-items: center; gap: 0.65rem; color: var(--bp-text);
            text-decoration: none; font-size: 0.9375rem; padding: 0.35rem 0;
        }
        a.bp-contact-item:hover { color: var(--bp-primary); }
        .bp-heading { margin: 0.75rem 0 0.1rem; font-size: 0.95rem; font-weight: 700; color: var(--bp-text); }
        .bp-heading-sub { margin: 0; font-size: 0.875rem; color: var(--bp-muted); }
        .bp-text-body { margin: 0; font-size: 0.9375rem; color: var(--bp-text); }
        .bp-divider { border: 0; border-top: 1px solid var(--bp-border); margin: 0.5rem 0; width: 100%; }
        .bp-qr-card { text-align: center; }
        .bp-qr-box { display: inline-block; padding: 0.75rem; background: #ffffff; border-radius: 0.75rem; border: 1px solid var(--bp-border); }
        .bp-qr-box svg { display: block; max-width: 100%; height: auto; }
        .bp-qr-caption { margin: 0.65rem 0 0; font-size: 0.85rem; color: var(--bp-muted); }"#;

/// Renders a complete HTML document matching `laravel-biopage/resources/views/show.blade.php`.
#[must_use]
pub fn render_biopage_html(vm: &BioPageViewModel) -> String {
    let mut out = String::with_capacity(8192);
    write_head(&mut out, vm);
    write_header(&mut out, vm);
    out.push_str("\n        <section class=\"bp-blocks\" aria-label=\"Links\">");
    for block in &vm.blocks {
        write_block(&mut out, block);
    }
    out.push_str("\n        </section>\n    </main>\n</body>\n</html>");
    out
}

fn write_head(out: &mut String, vm: &BioPageViewModel) {
    let title = html_escape(&vm.seo_title);
    let canonical = html_escape(&vm.canonical_url);
    let css = BIOPAGE_STYLES.replace("__BP_PRIMARY__", &html_escape(&vm.primary_color));

    let _ = write!(
        out,
        "<!DOCTYPE html>\n<html lang=\"en\" data-theme=\"{}\">\n<head>\n    <meta charset=\"UTF-8\">\n    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n    <title>{title}</title>",
        vm.theme_mode.as_str()
    );
    if !vm.seo_description.is_empty() {
        let desc = html_escape(&vm.seo_description);
        let _ = write!(out, "\n    <meta name=\"description\" content=\"{desc}\">");
    }
    let _ = write!(
        out,
        "\n    <meta property=\"og:title\" content=\"{title}\">"
    );
    if !vm.seo_description.is_empty() {
        let desc = html_escape(&vm.seo_description);
        let _ = write!(
            out,
            "\n    <meta property=\"og:description\" content=\"{desc}\">"
        );
    }
    let _ = write!(
        out,
        "\n    <meta property=\"og:url\" content=\"{canonical}\">\n    <link rel=\"canonical\" href=\"{canonical}\">\n    <style>\n        {css}\n    </style>"
    );
    if !vm.pixels_html.is_empty() {
        let _ = write!(out, "\n    {}", vm.pixels_html);
    }
    out.push_str("\n</head>\n<body>\n    <main class=\"bp-wrap\">");
}

fn write_header(out: &mut String, vm: &BioPageViewModel) {
    out.push_str("\n        <header class=\"bp-header\">");
    let display_name = html_escape(&vm.display_name);
    if let Some(avatar) = vm.avatar_url.as_deref().filter(|s| !s.is_empty()) {
        let _ = write!(
            out,
            "\n            <img class=\"bp-avatar\" src=\"{}\" alt=\"{display_name}\">",
            html_escape(avatar)
        );
    } else {
        let _ = write!(
            out,
            "\n            <div class=\"bp-avatar\" aria-hidden=\"true\">{}</div>",
            html_escape(&vm.initials)
        );
    }
    let _ = write!(
        out,
        "\n            <h1 class=\"bp-name\">{display_name}</h1>\n            <p class=\"bp-handle\">@{}</p>",
        html_escape(&vm.handle)
    );
    if let Some(bio) = vm.bio.as_deref().filter(|s| !s.is_empty()) {
        let _ = write!(
            out,
            "\n            <p class=\"bp-bio\">{}</p>",
            html_escape(bio)
        );
    }
    out.push_str("\n        </header>");
}

fn write_block(out: &mut String, block: &PresentedBlock) {
    match block {
        PresentedBlock::Link {
            label,
            href,
            subtitle,
        } => {
            let _ = write!(
                out,
                "\n            <a class=\"bp-link-btn\" href=\"{}\" rel=\"noopener noreferrer\"><span>{}</span>",
                html_escape(href),
                html_escape(label)
            );
            if let Some(sub) = subtitle {
                let _ = write!(
                    out,
                    "<span class=\"bp-link-sub\">{}</span>",
                    html_escape(sub)
                );
            }
            out.push_str("</a>");
        }
        PresentedBlock::Social {
            label,
            href,
            icon_svg,
            ..
        } => {
            let escaped = html_escape(label);
            let _ = write!(
                out,
                "\n            <a class=\"bp-social-chip\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\" aria-label=\"{escaped}\">{icon_svg}<span>{escaped}</span></a>",
                html_escape(href)
            );
        }
        PresentedBlock::Contact { label, items } => {
            write_contact_block(out, label.as_deref(), items)
        }
        PresentedBlock::Heading { label, subtitle } => {
            let _ = write!(
                out,
                "\n            <div><h2 class=\"bp-heading\">{}</h2>",
                html_escape(label)
            );
            if let Some(sub) = subtitle {
                let _ = write!(out, "<p class=\"bp-heading-sub\">{}</p>", html_escape(sub));
            }
            out.push_str("</div>");
        }
        PresentedBlock::Text { label, body } => {
            out.push_str("\n            <div class=\"bp-card\">");
            if let Some(title) = label {
                let _ = write!(out, "<p class=\"bp-card-title\">{}</p>", html_escape(title));
            }
            let _ = write!(
                out,
                "<p class=\"bp-text-body\">{}</p></div>",
                nl2br_escaped(body)
            );
        }
        PresentedBlock::Divider => out.push_str("\n            <hr class=\"bp-divider\">"),
        PresentedBlock::QrCard {
            label,
            caption,
            qr_svg,
            ..
        } => {
            let _ = write!(
                out,
                "\n            <div class=\"bp-card bp-qr-card\"><p class=\"bp-card-title\">{}</p><div class=\"bp-qr-box\">{qr_svg}</div>",
                html_escape(label)
            );
            if let Some(cap) = caption {
                let _ = write!(out, "<p class=\"bp-qr-caption\">{}</p>", html_escape(cap));
            }
            out.push_str("</div>");
        }
    }
}

fn write_contact_block(
    out: &mut String,
    label: Option<&str>,
    items: &[crate::render::ContactItem],
) {
    out.push_str("\n            <div class=\"bp-card\">");
    if let Some(title) = label {
        let _ = write!(out, "<p class=\"bp-card-title\">{}</p>", html_escape(title));
    }
    out.push_str("<div class=\"bp-contact-list\">");
    for item in items {
        let display = html_escape(&item.display);
        if let Some(href) = item.href.as_deref() {
            let _ = write!(
                out,
                "<a class=\"bp-contact-item\" href=\"{}\" rel=\"noopener noreferrer\">{}<span>{display}</span></a>",
                html_escape(href),
                item.icon_svg
            );
        } else {
            let _ = write!(
                out,
                "<div class=\"bp-contact-item\">{}<span>{display}</span></div>",
                item.icon_svg
            );
        }
    }
    out.push_str("</div></div>");
}

fn nl2br_escaped(value: &str) -> String {
    let escaped = html_escape(value);
    escaped
        .replace("\r\n", "<br>\n")
        .replace(['\r', '\n'], "<br>\n")
}
