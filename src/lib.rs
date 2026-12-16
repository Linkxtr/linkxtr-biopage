//! # linkxtr-biopage
//!
//! Headless branded Link-in-Bio pages with tracked short links (`linkxtr-links`), branded QR
//! codes (`linkxtr-qrcode`), retargeting pixels, and portable funnel analytics for Rust and
//! **Laravel for Rust** (`laravel-rust`), implementing full `SPEC.md` behavioral parity with
//! `linkxtr/laravel-biopage`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod analytics;
#[cfg(feature = "axum")]
pub mod axum_adapter;
pub mod cache;
pub mod config;
pub mod engine;
pub mod enums;
pub mod error;
#[cfg(feature = "laravel")]
pub mod laravel;
pub mod manager;
pub mod models;
pub mod prelude;
pub mod render;
pub mod store;
pub mod synchronizer;
pub mod url_builder;
pub mod validators;
