//! طبقة `browser/` على نمط Brave: منطق المتصفح كله — صفحات
//! داخلية، بوابات قدرات، أسطح مضيف، تكامل خدماتنا، ربط
//! المكوّنات المنسوخة بخدمات البروفايل — منفصلًا عن `shell`
//! الذي بقي فيه المضيف وحده: واجهة C ABI (`ffi`) والنافذة
//! (`main`). نقل وحدات متماسكة من shell لتفكيك المونوليث
//! (حصة shell في Graphify)؛ shell يعيد تصدير كل وحدة هنا
//! بنفس اسمها فلا تتكسر المسارات القائمة.
//!
//! حدود قائمة كما هي: لا وجهات/مفاتيح Brave، الخدمات
//! الخادمية خلف بوابات صريحة، وربط Chromium عند المضيف.

#![deny(unsafe_code)]

pub mod account_state;
pub use onyx_rust_browser_ui::brave_layout;
pub mod boundary_core;
pub mod browser;
pub mod cef_ffi;
pub mod crx_install;
pub use onyx_rust_browser_ui::cname_dns;
pub use onyx_rust_browser_ui::data_stage4;
pub use onyx_rust_browser_ui::engine;
pub use onyx_rust_browser_ui::extensions_stage5;
pub use onyx_rust_browser_ui::favicon_raster;
pub mod gates;
pub mod host_gates;
pub mod host_surfaces;
pub mod integration;
pub mod link_bridges;
pub mod link_crates;
pub use onyx_rust_browser_ui::omnibox;
pub mod pages_stage45;
pub mod pages_stage6;
pub mod pages_stage7;
pub use onyx_rust_browser_ui::pdf_viewer;
pub mod profile;
pub use onyx_rust_browser_profile::profile_account;
pub use onyx_rust_browser_profile::profile_ads;
pub use onyx_rust_browser_profile::profile_ads_wave11a;
pub use onyx_rust_browser_profile::profile_browser_data;
pub use onyx_rust_browser_profile::profile_component_updater;
pub use onyx_rust_browser_profile::profile_containers;
pub use onyx_rust_browser_profile::profile_content_settings;
pub use onyx_rust_browser_profile::profile_email_aliases;
pub use onyx_rust_browser_profile::profile_extensions;
pub use onyx_rust_browser_profile::profile_history_embeddings;
pub use onyx_rust_browser_profile::profile_local_ai;
pub use onyx_rust_browser_profile::profile_media;
pub use onyx_rust_browser_profile::profile_misc_metrics;
pub use onyx_rust_browser_profile::profile_p3a;
pub use onyx_rust_browser_profile::profile_passwords;
pub use onyx_rust_browser_profile::profile_permissions;
pub use onyx_rust_browser_profile::profile_psst;
pub use onyx_rust_browser_profile::profile_remaining;
pub use onyx_rust_browser_profile::profile_search;
pub use onyx_rust_browser_profile::profile_security;
pub use onyx_rust_browser_profile::profile_serp_metrics;
pub use onyx_rust_browser_profile::profile_store;
pub use onyx_rust_browser_profile::profile_talk;
pub use onyx_rust_browser_profile::profile_ui;
pub use onyx_rust_browser_profile::profile_wave13a;
pub use onyx_rust_browser_profile::profile_wave14a;
pub use onyx_rust_browser_profile::profile_wave14d;
pub use onyx_rust_browser_profile::profile_wave7;
pub use onyx_rust_browser_profile::profile_web_discovery;
pub mod service_fields;
pub use onyx_rust_browser_ui::shields_engine;
pub use onyx_rust_browser_ui::soak_pss;
pub mod stage6;
pub mod stage6_core;
pub mod stage7_core;
pub mod start_page;
pub use onyx_rust_browser_ui::theme;
pub use onyx_rust_browser_ui::vault;
pub mod visual_parity;
pub mod wallet_signing;
pub mod wallet_stage5;

pub use boundary_core::BoundaryCore;
pub use browser::{BrowserState, HistoryEntry, Tab, TabId};
pub use host_surfaces::HostSurfaces;
pub use integration::Integration;
pub use link_bridges::LinkRuntime;
pub use link_crates::LinkedCrates;
pub use omnibox::{resolve_input, InternalPage, NavigationTarget};
