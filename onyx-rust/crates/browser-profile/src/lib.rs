//! طبقة browser/profile: خدمات بروفايل على نمط `browser/<feature>`
//! في Brave، منفصلة عن shell (تفكيك المونوليث، موجة Graphify 7).
//! shell يستدعيها عبر أحداث LinkedCrates؛ لا وجهات Brave،
//! والخدمات الخادمية محجوبة NeedsOwnService داخل كل خدمة.

pub mod profile_account;
pub mod profile_ads;
pub mod profile_ads_wave11a;
pub mod profile_browser_data;
pub mod profile_component_updater;
pub mod profile_containers;
pub mod profile_content_settings;
pub mod profile_email_aliases;
pub mod profile_extensions;
pub mod profile_history_embeddings;
pub mod profile_local_ai;
pub mod profile_media;
pub mod profile_misc_metrics;
pub mod profile_p3a;
pub mod profile_passwords;
pub mod profile_permissions;
pub mod profile_psst;
pub mod profile_remaining;
pub mod profile_search;
pub mod profile_security;
pub mod profile_serp_metrics;
pub mod profile_talk;
pub mod profile_ui;
pub mod profile_wave11b;
pub mod profile_wave13a;
pub mod profile_wave14a;
pub mod profile_wave14d;
pub mod profile_wave7;
pub mod profile_web_discovery;

pub mod profile_store;
