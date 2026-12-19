//! TEAM15-SHELL: حقول/بوابات خدمات TEAM14 موصلة
//! ببروفايل shell الحي (`stage7.txt`)، بنمط
//! `leo_from_dir`/`ads_from_dir` القائم: كل سطح
//! يبني نموذج الخدمة من القرص ويستدعي دوال
//! `crates/services` نفسها، لا منطق موازيًا في
//! الصفحة. لا تعديل في `crates/services` هنا.
//!
//! المفاتيح وافتراضياتها كما الأصل حيث وجدت:
//! - بحث: `brave.enable_search_suggestions_by_default`
//!   (local state، مسجل false، ويُضبط عند أول تشغيل
//!   فقط بحسب البلد) و`search.suggest_enabled`
//!   (بروفايل، مسجل false؛ غياب قيمة المستخدم يعني
//!   الافتراضي الذي يرفعه علم أول تشغيل لبلد مستهدف،
//!   وقيمة صريحة `0`/`1` اختيار مستخدم يعلو عليه).
//! - ترجمة: ميزة `BraveEnableAutoTranslate` معطلة
//!   افتراضيًا؛ تجاوزها هنا مفتاح
//!   `feature.BraveEnableAutoTranslate` بسطح flags
//!   حتى يصل `FeatureList` المضيف، واختيارا المستخدم
//!   `translate_auto_translate` و
//!   `translate_lang_pref_<lang>` محفوظان ويعملان
//!   عند تفعيل الميزة وحده كما `ShouldAutoTranslate`.
//! - حساب: ميزتا `BraveAccount`/`EmailAliases`
//!   معطلتان افتراضيًا (تجاوز flags بالمفتاحين
//!   `feature.*`) وإعداد `brave.email_aliases.enabled`
//!   مسجل true؛ البوابتان من `AccountService` نفسه.
//! - Talk: `brave.new_tab_page.show_together` مسجل
//!   true و`brave.talk.disabled_by_policy` مسجل
//!   false (سياسة مدارة: تُقرأ ولا تُضبط من صفحة
//!   إعدادات)؛ الإظهار من
//!   `TalkService::surface_visible_for_profile`.
//!
//! نموذجا الحساب/Talk هنا للبوابة والعرض وحدهما:
//! يُبنيان بإنتروبيا نظام عشوائية ويُرمىان فورًا،
//! ولا يُستعملان لتسجيل/دخول/إنشاء غرفة ولا يبقى
//! منهما مفتاح خادم مستعمل؛ التهيئة الحية بلا
//! إنتروبيا مضيف وخدمة مقابلنا تبقى عائق
//! `PageModel` كما هي.

use std::path::Path;

use onyx_rust_services::account::AccountService;
use onyx_rust_services::search::SearchService;
use onyx_rust_services::talk::TalkService;
use onyx_rust_services::translate::{LangPref, TranslateService};

use crate::stage7_core::{esc_field, unesc_field};

pub const SEARCH_SUGGESTIONS_BY_DEFAULT_KEY: &str = "brave.enable_search_suggestions_by_default";
pub const SEARCH_SUGGEST_ENABLED_KEY: &str = "search.suggest_enabled";
pub const AUTO_TRANSLATE_FEATURE_KEY: &str = "feature.BraveEnableAutoTranslate";
pub const TRANSLATE_AUTO_KEY: &str = "translate_auto_translate";
pub const ACCOUNT_FEATURE_KEY: &str = "feature.BraveAccount";
pub const EMAIL_ALIASES_FEATURE_KEY: &str = "feature.EmailAliases";
pub const EMAIL_ALIASES_ENABLED_KEY: &str = "brave.email_aliases.enabled";
pub const TALK_SHOW_ON_NEW_TAB_KEY: &str = "brave.new_tab_page.show_together";
pub const TALK_DISABLED_BY_POLICY_KEY: &str = "brave.talk.disabled_by_policy";

/// قراءة مفتاح `stage7.txt` بصيغة صفحات مرحلة 7
/// نفسها؛ غياب المفتاح فارغ صراحة.
pub fn config_get(dir: &Path, key: &str) -> String {
    let text = std::fs::read_to_string(dir.join("stage7.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return unesc_field(v);
            }
        }
    }
    String::new()
}

/// هل المفتاح حاضر أصلًا (ولو بقيمة `0`)؟ يفرق
/// «لم يُهيأ أول تشغيل بعد» عن «هُيئ وجوابه لا».
pub fn config_has(dir: &Path, key: &str) -> bool {
    let text = std::fs::read_to_string(dir.join("stage7.txt")).unwrap_or_default();
    text.lines()
        .any(|line| line.split_once('=').is_some_and(|(k, _)| k == key))
}

/// كتابة مفتاح واحد ذريًا مع حفظ بقية الأسطر،
/// كصفحات مرحلة 7 حرفيًا.
pub fn config_set(dir: &Path, key: &str, value: &str) {
    let text = std::fs::read_to_string(dir.join("stage7.txt")).unwrap_or_default();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with(&format!("{key}=")))
        .map(str::to_string)
        .collect();
    lines.push(format!("{key}={}", esc_field(value)));
    let _ = crate::stage6_core::write_atomic(
        &dir.join("stage7.txt"),
        &format!("{}\n", lines.join("\n")),
    );
}

/// قيمة منطقية محفوظة: `"1"` وحدها نعم، وغيابها
/// الافتراضي المعلن للمسجل في الأصل.
fn config_bool(dir: &Path, key: &str, default: bool) -> bool {
    match config_get(dir, key).as_str() {
        "1" => true,
        "0" => false,
        _ => default,
    }
}

/// نموذج بحث محملًا بحقلي TEAM14 من البروفايل:
/// علم أول تشغيل يرفع الافتراضي أولًا
/// (`update_default_search_suggestions_prefs`)،
/// ثم اختيار المستخدم الصريح إن وجد يعلو عليه.
pub fn search_from_dir(dir: &Path) -> SearchService {
    let mut search = SearchService::new();
    search.enable_search_suggestions_by_default =
        config_bool(dir, SEARCH_SUGGESTIONS_BY_DEFAULT_KEY, false);
    search.update_default_search_suggestions_prefs();
    match config_get(dir, SEARCH_SUGGEST_ENABLED_KEY).as_str() {
        "1" => search.suggestions_enabled = true,
        "0" => search.suggestions_enabled = false,
        _ => {}
    }
    search
}

/// هل هُيئت اقتراحات أول تشغيل لهذا البروفايل؟
pub fn search_first_run_prepared(dir: &Path) -> bool {
    config_has(dir, SEARCH_SUGGESTIONS_BY_DEFAULT_KEY)
}

/// نتيجة تهيئة أول تشغيل واحدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFirstRunOutcome {
    /// هُيئ الآن؛ قيمة علم الافتراضي بعد البلد.
    Prepared { suggestions_by_default: bool },
    /// هُيئ سابقًا: `PrepareSearchSuggestionsConfig`
    /// بغير أول تشغيل لا يمس شيئًا.
    AlreadyPrepared,
    /// رمز بلد ليس حرفين لاتينيين؛ لا كتابة.
    InvalidCountry,
}

/// تهيئة اقتراحات البحث عند أول تشغيل ببلد
/// المضيف/المستخدم الصريح: دالتا الخدمة حرفيًا،
/// وحفظ علم local state وحده (اختيار مستخدم صريح
/// قائم لا يُمس). إعادة النداء لا تعيد التهيئة.
pub fn prepare_search_first_run(dir: &Path, country_code: &str) -> SearchFirstRunOutcome {
    let country = country_code.trim().to_ascii_uppercase();
    if country.len() != 2 || !country.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return SearchFirstRunOutcome::InvalidCountry;
    }
    if search_first_run_prepared(dir) {
        let mut search = search_from_dir(dir);
        search.prepare_search_suggestions_config(false, &country);
        return SearchFirstRunOutcome::AlreadyPrepared;
    }
    let mut search = SearchService::new();
    search.prepare_search_suggestions_config(true, &country);
    search.update_default_search_suggestions_prefs();
    config_set(
        dir,
        SEARCH_SUGGESTIONS_BY_DEFAULT_KEY,
        if search.enable_search_suggestions_by_default {
            "1"
        } else {
            "0"
        },
    );
    SearchFirstRunOutcome::Prepared {
        suggestions_by_default: search.enable_search_suggestions_by_default,
    }
}

/// نموذج ترجمة محملًا بميزة التلقائي واختياري
/// المستخدم من البروفايل؛ البوابة في الخدمة نفسها.
pub fn translate_from_dir(dir: &Path) -> TranslateService {
    let mut translate = TranslateService::new();
    translate.features.enable_auto_translate = config_bool(dir, AUTO_TRANSLATE_FEATURE_KEY, false);
    translate.auto_translate = config_bool(dir, TRANSLATE_AUTO_KEY, false);
    for (code, _) in onyx_rust_services::translate::LANGUAGES {
        let pref = match config_get(dir, &translate_lang_pref_key(code)).as_str() {
            "always" => LangPref::Always,
            "never" => LangPref::Never,
            _ => LangPref::Ask,
        };
        translate.set_pref(code, pref);
    }
    translate
}

pub fn translate_lang_pref_key(lang: &str) -> String {
    format!("translate_lang_pref_{lang}")
}

fn gate_entropy() -> Vec<u8> {
    // إنتروبيا نظام لنموذج بوابة يُرمى فورًا ولا
    // يُستعمل مفتاحه لأي توكن/غرفة؛ فشلها يبقي
    // النموذج للبوابة وحدها (انظر رأس الملف).
    crate::vault::random_bytes(32).unwrap_or_default()
}

/// نموذج حساب للبوابة وحده بحقول TEAM14 الثلاثة.
pub fn account_gate_from_dir(dir: &Path) -> AccountService {
    let mut account = AccountService::new(&gate_entropy());
    account.feature_enabled = config_bool(dir, ACCOUNT_FEATURE_KEY, false);
    account.email_aliases_feature_enabled = config_bool(dir, EMAIL_ALIASES_FEATURE_KEY, false);
    account.email_aliases_enabled_pref = config_bool(dir, EMAIL_ALIASES_ENABLED_KEY, true);
    account
}

/// نموذج Talk للعرض/البوابة وحده بحقلي TEAM14.
pub fn talk_from_dir(dir: &Path) -> TalkService {
    let mut talk = TalkService::new(&gate_entropy());
    talk.show_on_new_tab_page = config_bool(dir, TALK_SHOW_ON_NEW_TAB_KEY, true);
    talk.disabled_by_policy = config_bool(dir, TALK_DISABLED_BY_POLICY_KEY, false);
    talk
}

/// إظهار ودجت Talk على NTP لهذا البروفايل بقرار
/// الخدمة؛ `build_enabled` سطح بناء المضيف
/// (مفعّل في بناء shell الحالي كما `LinkRuntime`).
pub fn talk_widget_visible_for_dir(dir: &Path) -> bool {
    talk_from_dir(dir).surface_visible_for_profile(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-service-fields-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn team15_search_first_run_country_and_explicit_choice() {
        let dir = tmpdir("search-first-run");
        // بلا تهيئة: افتراضي الأصل مطفأ.
        let search = search_from_dir(&dir);
        assert!(!search.enable_search_suggestions_by_default);
        assert!(!search.suggestions_enabled);
        assert!(!search_first_run_prepared(&dir));
        // بلد فاسد لا يكتب ولا يهيئ.
        assert_eq!(
            prepare_search_first_run(&dir, "DEU"),
            SearchFirstRunOutcome::InvalidCountry
        );
        assert!(!search_first_run_prepared(&dir));
        // بلد مستهدف عند أول تشغيل يرفع الافتراضي.
        assert_eq!(
            prepare_search_first_run(&dir, "de"),
            SearchFirstRunOutcome::Prepared {
                suggestions_by_default: true
            }
        );
        assert!(search_from_dir(&dir).suggestions_enabled);
        // إعادة تهيئة ببلد آخر لا تمس العلم.
        assert_eq!(
            prepare_search_first_run(&dir, "EG"),
            SearchFirstRunOutcome::AlreadyPrepared
        );
        assert!(search_from_dir(&dir).enable_search_suggestions_by_default);
        // اختيار مستخدم صريح يعلو على الافتراضي.
        config_set(&dir, SEARCH_SUGGEST_ENABLED_KEY, "0");
        let search = search_from_dir(&dir);
        assert!(search.enable_search_suggestions_by_default);
        assert!(!search.suggestions_enabled);
        let _ = std::fs::remove_dir_all(&dir);

        // بلد غير مستهدف: علم محفوظ 0 واقتراحات مطفأة،
        // والحضور نفسه علامة أن أول تشغيل هُيئ.
        let dir = tmpdir("search-first-run-eg");
        assert_eq!(
            prepare_search_first_run(&dir, "EG"),
            SearchFirstRunOutcome::Prepared {
                suggestions_by_default: false
            }
        );
        assert!(search_first_run_prepared(&dir));
        assert!(!search_from_dir(&dir).suggestions_enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team15_translate_account_talk_fields_from_profile() {
        let dir = tmpdir("fields");
        // افتراضيات الأصل: تلقائي محجوب بالميزة ولو
        // «دائمًا»، حساب مطفأ، Talk ظاهر بلا سياسة.
        config_set(&dir, TRANSLATE_AUTO_KEY, "1");
        config_set(&dir, &translate_lang_pref_key("en"), "always");
        let translate = translate_from_dir(&dir);
        assert!(!translate.features.enable_auto_translate);
        assert!(translate.auto_translate);
        assert!(!translate.should_auto("en", "ar"));
        assert!(!translate.should_show_always_translate_shortcut(true));
        config_set(&dir, AUTO_TRANSLATE_FEATURE_KEY, "1");
        let translate = translate_from_dir(&dir);
        assert!(translate.should_auto("en", "ar"));
        assert!(translate.should_show_always_translate_shortcut(true));
        assert!(!translate.should_show_always_translate_shortcut(false));

        let account = account_gate_from_dir(&dir);
        assert!(!account.feature_enabled);
        assert!(!account.email_aliases_feature_enabled);
        assert!(account.email_aliases_enabled_pref);
        assert!(!account.is_enabled() && !account.is_enabled_for_profile());
        // تابعة مفعلة تفتح العملية، وإطفاء إعداد
        // البروفايل يفرق جواب البروفايل وحده.
        config_set(&dir, EMAIL_ALIASES_FEATURE_KEY, "1");
        config_set(&dir, EMAIL_ALIASES_ENABLED_KEY, "0");
        let account = account_gate_from_dir(&dir);
        assert!(account.is_enabled() && !account.is_enabled_for_profile());
        config_set(&dir, ACCOUNT_FEATURE_KEY, "1");
        let account = account_gate_from_dir(&dir);
        assert!(account.is_enabled() && account.is_enabled_for_profile());

        assert!(talk_widget_visible_for_dir(&dir));
        config_set(&dir, TALK_SHOW_ON_NEW_TAB_KEY, "0");
        assert!(!talk_widget_visible_for_dir(&dir));
        config_set(&dir, TALK_SHOW_ON_NEW_TAB_KEY, "1");
        config_set(&dir, TALK_DISABLED_BY_POLICY_KEY, "1");
        let talk = talk_from_dir(&dir);
        assert!(talk.show_on_new_tab_page && talk.disabled_by_policy);
        assert!(!talk.surface_visible_for_profile(true));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
