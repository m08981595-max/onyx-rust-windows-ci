//! هيكل ONYX RUST الشغال — طبقة المضيف (`shell`) وحدها:
//! واجهة C ABI لمضيف CEF ([`ffi`]) ونافذة العارض المؤقت
//! (`main.rs`). منطق المتصفح كله في طبقة `browser/` على
//! نمط Brave (`onyx-rust-browser`، فوق `browser-ui` و
//! `browser-profile`) ويُعاد تصديره هنا بنفس أسماء الوحدات
//! فتبقى مسارات `onyx_rust_shell::<module>` كما هي بلا كسر.
//!
//! ما ليس هنا صراحة: ربط محرك Chromium عند مضيف CEF
//! (`cef-host/`)، والمنطق المختبر خلف حدود FFI في طبقة
//! browser. التفاصيل وحدود الإثبات في `docs/CORE-SLICE1-AR.md`.

#![deny(unsafe_code)]

pub use onyx_rust_browser::account_state;
pub use onyx_rust_browser::boundary_core;
pub use onyx_rust_browser::brave_layout;
pub use onyx_rust_browser::browser;
pub use onyx_rust_browser::cef_ffi;
pub use onyx_rust_browser::cname_dns;
pub use onyx_rust_browser::data_stage4;
pub use onyx_rust_browser::engine;
pub use onyx_rust_browser::extensions_stage5;
pub use onyx_rust_browser::favicon_raster;
/// واجهة C ABI الثابتة لمضيف CEF: رموز `onyx_*` فوق منطق
/// طبقة browser المختبر، بلا مرآة منطق ثانية هنا.
pub mod ffi;
/// ترتيب بلاطات NTP «الأكثر زيارة» فوق تاريخ محلي
/// (CORE-NTP-FRECENCY): قرار Rust مختبر يستدعيه
/// المضيف عبر FFI، لا مرآة ترتيب في C++.
pub mod frecency;
pub use onyx_rust_browser::gates;
pub use onyx_rust_browser::host_gates;
pub use onyx_rust_browser::host_surfaces;
pub use onyx_rust_browser::integration;
pub use onyx_rust_browser::link_bridges;
pub use onyx_rust_browser::link_crates;
pub use onyx_rust_browser::omnibox;
pub use onyx_rust_browser::pages_stage45;
pub use onyx_rust_browser::pages_stage6;
pub use onyx_rust_browser::pages_stage7;
pub use onyx_rust_browser::pdf_viewer;
pub use onyx_rust_browser::profile;
pub use onyx_rust_browser::profile_account;
pub use onyx_rust_browser::profile_ads;
pub use onyx_rust_browser::profile_browser_data;
pub use onyx_rust_browser::profile_component_updater;
pub use onyx_rust_browser::profile_containers;
pub use onyx_rust_browser::profile_content_settings;
pub use onyx_rust_browser::profile_email_aliases;
pub use onyx_rust_browser::profile_extensions;
pub use onyx_rust_browser::profile_history_embeddings;
pub use onyx_rust_browser::profile_local_ai;
pub use onyx_rust_browser::profile_media;
pub use onyx_rust_browser::profile_misc_metrics;
pub use onyx_rust_browser::profile_p3a;
pub use onyx_rust_browser::profile_passwords;
pub use onyx_rust_browser::profile_permissions;
pub use onyx_rust_browser::profile_psst;
pub use onyx_rust_browser::profile_remaining;
pub use onyx_rust_browser::profile_search;
pub use onyx_rust_browser::profile_security;
pub use onyx_rust_browser::profile_serp_metrics;
pub use onyx_rust_browser::profile_talk;
pub use onyx_rust_browser::profile_ui;
pub use onyx_rust_browser::profile_wave7;
pub use onyx_rust_browser::profile_web_discovery;
pub use onyx_rust_browser::service_fields;
pub use onyx_rust_browser::shields_engine;
pub use onyx_rust_browser::soak_pss;
pub use onyx_rust_browser::stage6;
pub use onyx_rust_browser::stage6_core;
pub use onyx_rust_browser::stage7_core;
pub use onyx_rust_browser::start_page;
pub use onyx_rust_browser::theme;
pub use onyx_rust_browser::vault;
pub use onyx_rust_browser::visual_parity;
pub use onyx_rust_browser::wallet_signing;
pub use onyx_rust_browser::wallet_stage5;

pub use onyx_rust_browser::{
    resolve_input, BoundaryCore, BrowserState, HistoryEntry, HostSurfaces, Integration,
    InternalPage, LinkRuntime, LinkedCrates, NavigationTarget, Tab, TabId,
};
