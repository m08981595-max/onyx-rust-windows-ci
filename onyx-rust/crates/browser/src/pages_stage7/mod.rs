//! صفحات مرحلة 7 الداخلية وأفعالها — المنطق في Rust
//! (`stage7_core`) والمضيف يعرض HTML ويمرر الأفعال عبر
//! FFI، وكلها خلف حارس S23-01 (لا وصول من محتوى ويب).
//! استخراج الصفحة الحالية (قراءة/وسائط/نص) يطلبه المستخدم
//! من قائمة المضيف فقط، ونتيجة الاستخراج لا تُقبل إلا
//! لطلب معلّق بمعرّف متصفحه. جلب RSS/خدمة الترجمة/المساعد
//! ينفذه المضيف عبر شبكة Chromium ‏(CefURLRequest) بمواصفة
//! من Rust، لخدمة/مصدر يختاره المستخدم فقط. الأسرار
//! (مفاتيح خدمة، كلمة سر مزامنة) لا تُسجَّل ولا تُعاد
//! عرضها؛ المفتاح يُكتب فقط (write-only) في ملف بروفايل.
//! نماذج الأسرار `method=post` (C6-FIX-S67/REVSEC-01/
//! LINK-08، بنمط مرحلتي 4/5): ضبط الترجمة والمساعد
//! (`key`) وتصدير/استيراد Sync (`passphrase`) في جسم
//! الطلب لا في query الرابط، فلا تدخل شريط العنوان ولا
//! سجل التنقل ولا الجلسة. قناة query (`handle_action`)
//! ترفض أفعال الأسرار وأي بارامتر سر رفضًا مغلقًا؛
//! التنفيذ عبر `handle_action_body` فقط. عقد المضيف/FFI
//! اللازم لربط الجسم موثق بدقة في
//! `docs/TEAM6-FIX-S67-AR.md`؛ حتى يُربط ترفض أفعال
//! الأسرار ولا تتسرب عبر GET.

use std::path::Path;
use std::sync::Mutex;

use crate::account_state::AccountStatePrefs;
use crate::data_stage4::BookmarkStore;
use crate::pages_stage45::{parse_query, url_decode, url_encode};
use crate::stage7_core::{
    assistant_feature_enabled_by_default, assistant_history_enabled_by_default,
    auto_translate_enabled_by_default, build_chat_request, build_sync_payload,
    build_translate_fetch_spec, chunk_text, detect_language, detect_media, discovered_url_allowed,
    esc_field, export_sync_bundle, extract_article, glossary_translate, html_to_text,
    http_url_is_well_formed, import_sync_bundle, local_tor_listening, merge_translate_chunks,
    normalize_http_url_scheme, parse_chat_response, parse_feed, parse_sync_payload,
    parse_translate_response, percent_decode_bounded, sanitize_page_url, strip_secret_query_params,
    sync_bundle_needs_upgrade, translate_job_fingerprint, unesc_field, url_looks_readable_hint,
    validate_service_endpoint, validate_sync_qr_data, Article, ArticleBlock, BlockKind, NewsFeed,
    NewsItem, PlaylistItem, DEFAULT_PLAYLIST_ID, READER_PREF_COLUMN_WIDTH, READER_PREF_FONT_SIZE,
    READER_PREF_THEME,
};

// تقسيم وحدات فرعية (خفض عقدة الملف في Graphify): المسارات العامة كما هي عبر إعادة التصدير.
mod common;
pub(crate) use common::*;
mod render;
pub use render::*;
mod services_cards;
pub(crate) use services_cards::*;
mod settings_cards;
pub(crate) use settings_cards::*;
mod actions;
pub(crate) use actions::*;
mod pages;
pub(crate) use pages::*;
mod translate_sync_guard;
pub(crate) use translate_sync_guard::*;
mod handle_action;
pub use handle_action::*;
mod sync_merge;
pub(crate) use sync_merge::*;
mod fetch_ingest;
pub use fetch_ingest::*;
#[cfg(test)]
mod tests;
