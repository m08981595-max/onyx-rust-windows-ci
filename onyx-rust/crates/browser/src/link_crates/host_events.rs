//! جسر أحداث مضيف CEF الحقيقية إلى LinkedCrates
//! وحفظ قرص خدمات البروفايل (wave9): وحدة منفصلة عن
//! link_crates حتى لا تتجاوز عقدتها حد 150 حافة.

use super::*;
use crate::profile_store::{OwnedProfileServices, ProfilePersistence, ProfileStoreLoadOutcome};
use crate::profile_ui::ProfileUiOutcome;
use onyx_rust_ads::environment::RewardsEnvironment as AdsRewardsEnvironment;
use onyx_rust_rewards::rewards_flags::{
    CommandLineBoundary, Environment as RewardsFlagEnvironment, RewardsFlags,
};

/// حد سطر أوامر العملية الحقيقي لتحليل
/// `--rewards=...` بالمترجم `RewardsFlags` (موجة
/// 15ج): صيغة Chromium `--name=value` أو `--name`
/// وحده بقيمة فارغة، وما عداها ليس مفتاحًا.
struct ProcessCommandLine {
    args: Vec<String>,
}

impl ProcessCommandLine {
    fn from_process() -> Self {
        Self {
            args: std::env::args_os()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        }
    }
}

impl CommandLineBoundary for ProcessCommandLine {
    fn has_switch(&self, name: &str) -> bool {
        let bare = format!("--{name}");
        let prefix = format!("--{name}=");
        self.args
            .iter()
            .any(|arg| arg == &bare || arg.starts_with(&prefix))
    }
    fn get_switch_value_ascii(&self, name: &str) -> String {
        let prefix = format!("--{name}=");
        self.args
            .iter()
            .rev()
            .find_map(|arg| arg.strip_prefix(&prefix))
            .unwrap_or_default()
            .to_string()
    }
}

impl LinkedCrates {
    // ---- wave9-C: جسر أحداث مضيف CEF الحقيقية ----
    /// حدث مضيف حي واحد من `stage7_*.cc` عبر FFI
    /// (`onyx_linked_crates_event` في shell): الحقول
    /// TSV بحسب الحدث، والخرج أزواج `key/value` فيها
    /// دائمًا `action` و`gate`، ولا رابط/مسار بروفايل
    /// في الخرج أبدًا (المضيف يسجّل الملخص وحده).
    /// حدث مجهول أو حقول ناقصة = فشل مغلق معلن، لا
    /// استدعاء خدمة بمدخلات مخترعة.
    ///
    /// الأحداث وحقولها:
    /// - `profile-opened`: private, lang, now_unix,
    ///   now_micros, profile_dir — خدمات إقلاع البروفايل كلها مرة
    ///   واحدة؛ إعادة النداء `already-opened` بلا إعادة.
    /// - `window-created`: private, tab_count.
    /// - `new-tab`: private, tab_count, is_newtab_page,
    ///   suspended.
    /// - `tab-activated`: private, index, tab_count.
    /// - `navigation`: private, browser_id, url — تنقّل
    ///   رئيسي مكتمل التحميل (LoadEnded عند المضيف).
    /// - `tab-closed`: private, tab_count.
    /// - `window-closed`: private, windows_open, tab_count.
    /// - `shutdown`: private.

    fn owned_services(&mut self) -> OwnedProfileServices<'_> {
        OwnedProfileServices {
            ads: &mut self.profile_ads,
            browser_data: &mut self.profile_browser_data,
            content_settings: &mut self.profile_content_settings,
            extensions: &mut self.profile_extensions,
            permissions: &mut self.profile_permissions,
            search: &mut self.profile_search,
            talk: &mut self.profile_talk,
            remaining: &mut self.profile_remaining,
            wave7: &mut self.profile_wave7,
            wave13a: &mut self.profile_wave13a,
            wave14a: &mut self.profile_wave14a,
            wave14d: &mut self.profile_wave14d,
        }
    }

    /// ربط Wallet/Ads/Rewards عند فتح البروفايل
    /// (موجة 15ج): locale المضيف يُحلَّل بالمترجم
    /// `ParseLocaleSubtags` (لغة/دولة بلا fallback
    /// بلد مخترع)، وأعلام `--rewards=` تُحلَّل من
    /// سطر أوامر العملية الحقيقي، ثم قرارا Ads
    /// (staging/دعم المنطقة OFAC) وRewards (البيئة/
    /// المنطقة غير المدعومة) يُحفظان في خدمتي
    /// البروفايل ويُحفظان على القرص معهما. لا وجهة
    /// Brave في أي فرع؛ الخادمي NeedsOwnService.
    fn on_war_profile_opened(
        &mut self,
        locale: &str,
    ) -> (
        crate::profile_ads::AdsEnvironmentOutcome,
        crate::profile_wave7::RewardsEnvironmentOutcome,
    ) {
        let parsed = onyx_rust_l10n::parse_locale_subtags(locale);
        let flags = RewardsFlags::for_current_process(&ProcessCommandLine::from_process());
        let ads_environment = flags.environment.map(|env| match env {
            RewardsFlagEnvironment::Development => AdsRewardsEnvironment::Development,
            RewardsFlagEnvironment::Staging => AdsRewardsEnvironment::Staging,
            RewardsFlagEnvironment::Production => AdsRewardsEnvironment::Production,
        });
        let ads = self.profile_ads.on_locale_environment(
            &parsed.language,
            &parsed.country,
            ads_environment,
            ads_platform(),
            // بناء رسمي = بلا debug_assertions عندنا؛
            // حد معلن لا قيمة Brave مخترعة.
            !cfg!(debug_assertions),
            false,
        );
        let rewards = self
            .profile_wave7
            .on_rewards_environment(flags, &parsed.country);
        (ads, rewards)
    }

    /// إغلاق دورة حياة Wallet/Ads/Rewards عند آخر
    /// نافذة/خروج المضيف (موجة 17ب): Ads تستقبل
    /// `ProfileClosed` المترجم، ومخزن بادئات Rewards
    /// يُغلق، وتهيئة Rewards تُوقَف إن كانت جاهزة.
    /// المحفظة لا تُلمس هنا: مفاتيحها وخزنتها عند
    /// سطح التوقيع الموثوق وحده، ولا كلمة مرور ولا
    /// عنوان في جسر المضيف. يرجع صفوف حالة صريحة،
    /// والإغلاق المكرر `already-closed`/`not-ready`
    /// لا نجاح مكرر مدّعى.
    fn close_war_profile(&mut self) -> Vec<(&'static str, String)> {
        use crate::profile_ads::{ProfileAdsError, ProfileAdsEvent, ProfileAdsOutcome};
        let ads = match self
            .profile_ads
            .handle_event(ProfileAdsEvent::ProfileClosed)
        {
            Ok(ProfileAdsOutcome::Closed) => "closed",
            Ok(_) => "unexpected-outcome",
            Err(ProfileAdsError::ProfileClosed) => "already-closed",
            Err(_) => "error",
        };
        let hash_store = if self.profile_wave7.on_rewards_profile_closed() {
            "closed"
        } else {
            "was-not-open"
        };
        let initialization = match self.profile_wave14a.on_rewards_shutdown_if_ready() {
            Some(true) => "shutdown",
            Some(false) => "shutdown-failed",
            None => "not-ready",
        };
        vec![
            ("ads_profile_closed", ads.to_string()),
            ("rewards_hash_store_closed", hash_store.to_string()),
            (
                "rewards_initialization_shutdown",
                initialization.to_string(),
            ),
        ]
    }

    /// فتح حفظ القرص واستعادة الخدمات قبل أحداث
    /// الإقلاع؛ يرجع (حالة التحميل، أقسام مطبقة).
    fn open_persistence(&mut self, profile_dir: &str) -> (String, usize) {
        if profile_dir.is_empty() {
            return ("no-profile-dir".to_string(), 0);
        }
        let (persistence, tl_report) = ProfilePersistence::open(std::path::Path::new(profile_dir));
        let load = match persistence.load_outcome() {
            ProfileStoreLoadOutcome::Missing => "missing",
            ProfileStoreLoadOutcome::Loaded { .. } => "loaded",
            ProfileStoreLoadOutcome::Corrupt { .. } => "corrupt-quarantined",
            ProfileStoreLoadOutcome::UnsupportedVersion { .. } => "unsupported-version",
            ProfileStoreLoadOutcome::Unreadable { .. } => "unreadable",
        }
        .to_string();
        let owned_report = {
            let mut owned = self.owned_services();
            persistence.restore_owned(&mut owned)
        };
        let applied = tl_report.applied.len() + owned_report.applied.len();
        self.persistence = Some(persistence);
        (load, applied)
    }

    /// حفظ فوري لكل الخدمات؛ خطأ صريح في النص لا صمت.
    fn save_persistence(&mut self) -> String {
        let Some(mut persistence) = self.persistence.take() else {
            return "not-open".to_string();
        };
        let result = {
            let owned = self.owned_services();
            persistence.save_with_owned(&owned)
        };
        let out = match result {
            Ok(report) => format!("saved:{}:{}", report.sections, report.bytes),
            Err(e) => format!("error:{e}"),
        };
        self.persistence = Some(persistence);
        out
    }

    ///
    /// نافذة خاصة داخل عملية عادية: عدّادات ومقياس
    /// نافذة P3A بسمتها فقط؛ خدمات البروفايل العادية
    /// لا تستقبل تنقّلها/تبويباتها (لا حالة خاصة منفصلة
    /// في هذه النسخة العالمية الواحدة، فالتلويث ممنوع
    /// صراحة بدل ادعاء عزل غير موجود). إقلاع عملية
    /// خاصة وحدها يمر بـ`profile-opened` كاملًا لأنها
    /// بروفايل العملية الوحيد، ويُعزل عند إغلاقها
    /// بـ`onyx_link_reset_transient_state` كما كان.
    pub fn on_host_event(&mut self, event: &str, fields: &[&str]) -> Vec<(&'static str, String)> {
        fn rows(
            action: &'static str,
            gate: &'static str,
            extra: Vec<(&'static str, String)>,
        ) -> Vec<(&'static str, String)> {
            let mut out = vec![("action", action.to_string()), ("gate", gate.to_string())];
            out.extend(extra);
            out
        }
        let get = |i: usize| fields.get(i).copied().unwrap_or("");
        let flag = |i: usize| get(i) == "1";
        let num = |i: usize| get(i).parse::<i64>().unwrap_or(0);
        match event {
            "profile-opened" => {
                if fields.len() < 4 {
                    return rows("error", "invalid-fields", vec![]);
                }
                if self.host_profile_opened {
                    return rows(
                        "already-opened",
                        "local",
                        vec![("private", flag(0).to_string())],
                    );
                }
                let private = flag(0);
                let lang = get(1).to_string();
                let now_unix = num(2).max(0);
                let now_micros = num(3);
                self.host_profile_opened = true;
                self.host_profile_private = private;
                self.host_profile_ui_closed = false;
                // wave9: استعادة حالة الخدمات من القرص
                // قبل أحداث الإقلاع؛ الخاصة لا تُحفظ.
                let (persistence_load, persistence_applied) = if private {
                    ("private-not-persisted".to_string(), 0)
                } else {
                    self.open_persistence(get(4))
                };
                self.on_p3a_startup();
                let (init, extensions, local_data_started) = self.on_profile_created();
                let launch = self.on_browser_launch(env!("CARGO_PKG_VERSION"), false, now_unix);
                let account = self.on_account_startup(None, None);
                let psst = self.on_psst_profile_created();
                let security = self.on_security_profile_created();
                let local_ai = self.on_local_ai_startup();
                let (ads, audit, safebrowsing) = self.on_wave6_profile_opened(now_unix as u64);
                // موجة 18ب: إعدادات Ads التي تكتبها صفحة
                // الإعدادات في ملف البروفايل هي مصدر حالة
                // خدمة البروفايل الواحد عند الفتح (بعد
                // استعادة الحفظ وحدث الفتح، قبل أي أهلية):
                // كانت الخدمة تعيش بحالة ثانية منفصلة
                // افتراضي مموّلتها مطفأ خلاف تسجيل الأصل
                // وبطاقة الإعدادات معًا، فتغيير المستخدم
                // لا يصل الأهلية أبدًا. سقف البطاقة فوق
                // السقف المحلي يُقصّ معلنًا في الخرج لا
                // صامتًا؛ الخاصة/بلا مجلد لا تُقرأ إعدادات
                // بروفايل عادي.
                let (ads_settings_applied, ads_settings_cap_clamped) =
                    if private || get(4).is_empty() {
                        (
                            if private {
                                "private-not-applied"
                            } else {
                                "no-profile-dir"
                            }
                            .to_string(),
                            false,
                        )
                    } else {
                        let card = crate::pages_stage7::ads_from_dir(std::path::Path::new(get(4)));
                        let effective = card.effective_hourly_cap();
                        let clamped = effective
                            > i64::from(crate::profile_ads::MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR);
                        let maximum_per_hour = effective.clamp(
                            1,
                            i64::from(crate::profile_ads::MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR),
                        ) as u32;
                        let settings = crate::profile_ads::RegisteredAdsSettings {
                            rewards_opted_in: card.opted_in,
                            notifications_enabled: card.notifications_enabled,
                            sponsored_enabled: card.sponsored_enabled,
                            maximum_per_hour,
                            subdivision_allowed: card.allow_subdivision_targeting,
                            user_selected_subdivision: (card.subdivision_code != "AUTO")
                                .then(|| card.subdivision_code.clone()),
                            show_onboarding_notification: card.show_onboarding_notification,
                            show_search_result_info_bar: card.show_search_result_ad_clicked_infobar,
                        };
                        match self.profile_ads.apply_registered_settings(&settings) {
                            Ok(()) => ("applied".to_string(), clamped),
                            Err(e) => (format!("error:{e:?}"), clamped),
                        }
                    };
                // موجة 15ج: locale المضيف يحمل الدولة
                // إن وُجدت في صيغته (ar-EG)؛ تحليلها
                // بالمترجم، وغيابها يبقى مجهولًا فارغًا.
                let locale_country = onyx_rust_l10n::parse_locale_subtags(&lang).country;
                let (ads_env, rewards_env) = self.on_war_profile_opened(&lang);
                // موجة 17ب: مخزن بادئات ناشري Rewards
                // من ملف البروفايل نفسه كما الأصل
                // (`RewardsCreators.db` بجانب بيانات
                // البروفايل)؛ كان المسار يصل فارغًا
                // دائمًا ففحص التنقّل لا يفتح ملفًا
                // أبدًا. الخاصة بلا ملف بروفايل عادي.
                let hash_prefix_path = if private || get(4).is_empty() {
                    None
                } else {
                    Some(std::path::Path::new(get(4)).join("RewardsCreators.db"))
                };
                let (rewards, news, ai) = self.on_profile_opened_wave7(Wave7ProfileOpenInput {
                    hash_prefix_path,
                    language: lang,
                    country: locale_country,
                    now_micros,
                    ..Default::default()
                });
                rows(
                    "profile-opened",
                    "local",
                    vec![
                        ("private", private.to_string()),
                        ("profile_init_steps", init.steps.len().to_string()),
                        (
                            "default_search_version",
                            init.default_search_version.to_string(),
                        ),
                        ("extension_steps", extensions.steps.len().to_string()),
                        ("local_data_started", local_data_started.to_string()),
                        ("updater_status", format!("{:?}", launch.status)),
                        ("account_enabled", account.account_enabled.to_string()),
                        (
                            "account_enabled_for_profile",
                            account.account_enabled_for_profile.to_string(),
                        ),
                        (
                            "psst_component_registered",
                            psst.component_registered.to_string(),
                        ),
                        ("psst_user_enabled", psst.user_enabled.to_string()),
                        (
                            "security_init_interval_ms",
                            security.init_interval_ms.to_string(),
                        ),
                        ("local_ai_gate", format!("{:?}", local_ai.gate)),
                        ("ads_profile_opened", ads.is_ok().to_string()),
                        ("ads_settings_applied", ads_settings_applied),
                        (
                            "ads_settings_cap_clamped",
                            ads_settings_cap_clamped.to_string(),
                        ),
                        (
                            "ads_rewards_opted_in",
                            self.profile_ads.snapshot().rewards_opted_in.to_string(),
                        ),
                        (
                            "ads_sponsored_enabled",
                            self.profile_ads.snapshot().sponsored_enabled.to_string(),
                        ),
                        (
                            "extension_manifest_version",
                            audit.manifest_version.to_string(),
                        ),
                        ("safebrowsing_gate", format!("{:?}", safebrowsing.gate)),
                        (
                            "rewards_registered_prefs",
                            rewards.registered_prefs.to_string(),
                        ),
                        ("news_enabled", news.enabled.to_string()),
                        ("ai_chat_gate", format!("{:?}", ai.gate)),
                        ("ads_language", ads_env.language_code.clone()),
                        ("ads_country", ads_env.country_code.clone()),
                        (
                            "ads_staging_environment",
                            ads_env.staging_environment.to_string(),
                        ),
                        (
                            "ads_supported_region",
                            ads_env
                                .supported_region
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "unknown".to_string()),
                        ),
                        (
                            "rewards_environment",
                            rewards_env
                                .environment
                                .map(|env| format!("{env:?}"))
                                .unwrap_or_else(|| "unset".to_string()),
                        ),
                        (
                            "rewards_unsupported_region",
                            rewards_env
                                .unsupported_region
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "unknown".to_string()),
                        ),
                        ("rewards_debug", rewards_env.debug.to_string()),
                        (
                            "rewards_hash_store_open",
                            rewards.hash_store_open.to_string(),
                        ),
                        ("persistence_load", persistence_load),
                        ("persistence_applied", persistence_applied.to_string()),
                    ],
                )
            }
            "window-created" => {
                if fields.len() < 2 {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                let tab_count = num(1).clamp(0, i32::MAX as i64) as i32;
                self.host_windows_open += 1;
                // لا نافذة Tor عند المضيف بعد؛ false صريحة
                // لا ادعاء وضع غير موجود.
                self.on_p3a_window_created(private, false);
                let (misc, p3a) = if private {
                    (-1, -1)
                } else {
                    self.on_usage_metric(tab_count)
                };
                rows(
                    "window-created",
                    "local",
                    vec![
                        ("private", private.to_string()),
                        ("windows_open", self.host_windows_open.to_string()),
                        ("misc_bucket", misc.to_string()),
                        ("p3a_bucket", p3a.to_string()),
                    ],
                )
            }
            "new-tab" => {
                if fields.len() < 4 {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                self.host_tabs_opened += 1;
                if private {
                    return rows(
                        "new-tab",
                        "private-counted-only",
                        vec![("tabs_opened", self.host_tabs_opened.to_string())],
                    );
                }
                // مصدر الفتح (قائمة تطبيق/زر/اختصار) غير
                // معروف عند OpenTab؛ false = لا ادعاء قائمة.
                self.on_new_tab_metric(false);
                let wave6 = if flag(2) {
                    match self.on_wave6_new_tab_opened() {
                        Ok(ProfileUiOutcome::NewTabOpened { views, .. }) => views.to_string(),
                        Ok(_) => "other".to_string(),
                        Err(e) => format!("error:{e:?}"),
                    }
                } else {
                    "not-newtab-page".to_string()
                };
                rows(
                    "new-tab",
                    "local",
                    vec![
                        ("tabs_opened", self.host_tabs_opened.to_string()),
                        ("tab_count", num(1).to_string()),
                        ("suspended", flag(3).to_string()),
                        ("ntp_views_wave6", wave6),
                    ],
                )
            }
            "tab-activated" => {
                if fields.len() < 3 {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                self.host_tab_activations += 1;
                let (misc, p3a) = if private {
                    (-1, -1)
                } else {
                    self.on_usage_metric(num(2).clamp(0, i32::MAX as i64) as i32)
                };
                rows(
                    "tab-activated",
                    if private {
                        "private-counted-only"
                    } else {
                        "local"
                    },
                    vec![
                        ("index", num(1).to_string()),
                        ("activations", self.host_tab_activations.to_string()),
                        ("misc_bucket", misc.to_string()),
                        ("p3a_bucket", p3a.to_string()),
                    ],
                )
            }
            "navigation" => {
                if fields.len() < 3 || get(2).is_empty() {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                let browser_id = num(1);
                let url = get(2);
                self.host_navigations += 1;
                if private {
                    return rows(
                        "navigation",
                        "private-counted-only",
                        vec![("navigations", self.host_navigations.to_string())],
                    );
                }
                let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
                let host = rest
                    .split(['/', '?', '#'])
                    .next()
                    .unwrap_or("")
                    .rsplit('@')
                    .next()
                    .unwrap_or("");
                let origin = if scheme.is_empty() || host.is_empty() {
                    String::new()
                } else {
                    format!("{scheme}://{host}")
                };
                let content = self.on_content_settings_navigation(browser_id.max(0) as u64, url);
                let psst = self.on_psst_navigation(i32::try_from(browser_id).ok(), url);
                let security = self.on_security_navigation(url);
                let (serp, shields) = self.on_wave6_navigation(url, scheme, host);
                let (perm_a, perm_b) = self.on_permissions_navigation(&origin);
                let speedreader = self.on_speedreader_navigation(url);
                let (hash_found, hash_gate) = self.on_rewards_hash_prefix_navigation(host);
                // موجة 15ج: أهلية إشعار Ads وحكم منطقة
                // Rewards من الحالة المربوطة عند فتح
                // البروفايل، على كل تنقّل حقيقي؛ لا
                // إعلان يُعرض ولا مساهمة تُرسل (لا مقابل
                // خادمي)، والقرار المحلي وحده يُسجَّل.
                let now_unix_secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                let ads_eligibility = self.profile_ads.notification_eligibility(now_unix_secs);
                let (_, rewards_country, rewards_unsupported) =
                    self.profile_wave7.rewards_environment_state();
                let rewards_country = rewards_country.to_string();
                let rewards_check = self.profile_wave7.on_rewards_check(host, &rewards_country);
                rows(
                    "navigation",
                    "local",
                    vec![
                        ("navigations", self.host_navigations.to_string()),
                        ("shields_down", content.shields_down.to_string()),
                        ("reduce_language", content.reduce_language.to_string()),
                        ("psst_active", psst.active.to_string()),
                        (
                            "psst_matched_rule",
                            psst.matched_rule.map(|r| r.name).unwrap_or_default(),
                        ),
                        ("security_verdict", format!("{:?}", security.verdict)),
                        (
                            "security_local_attempts",
                            security.local_lookup_attempts.to_string(),
                        ),
                        ("serp_gate", format!("{:?}", serp.gate)),
                        ("serp_recorded", serp.recorded.to_string()),
                        (
                            "shields_fingerprinting",
                            format!("{:?}", shields.fingerprinting),
                        ),
                        ("shields_webcompat", format!("{:?}", shields.webcompat)),
                        ("permission_setting_a", format!("{:?}", perm_a.setting)),
                        ("permission_setting_b", format!("{:?}", perm_b.setting)),
                        (
                            "speedreader_distillable",
                            speedreader.distillable.to_string(),
                        ),
                        ("rewards_hash_found", hash_found.to_string()),
                        ("rewards_hash_gate", format!("{hash_gate:?}")),
                        (
                            "ads_notification_eligibility",
                            format!("{ads_eligibility:?}"),
                        ),
                        (
                            "rewards_unsupported_region",
                            rewards_unsupported
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "unknown".to_string()),
                        ),
                        (
                            "rewards_auto_contribute_supported",
                            rewards_check.auto_contribute_supported.to_string(),
                        ),
                        (
                            "rewards_media_platform",
                            rewards_check.media_platform.unwrap_or_default(),
                        ),
                    ],
                )
            }
            "tab-closed" => {
                if fields.len() < 2 {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                self.host_tabs_closed += 1;
                let (misc, p3a) = if private {
                    (-1, -1)
                } else {
                    self.on_usage_metric(num(1).clamp(0, i32::MAX as i64) as i32)
                };
                rows(
                    "tab-closed",
                    if private {
                        "private-counted-only"
                    } else {
                        "local"
                    },
                    vec![
                        ("tabs_closed", self.host_tabs_closed.to_string()),
                        ("tab_count", num(1).to_string()),
                        ("misc_bucket", misc.to_string()),
                        ("p3a_bucket", p3a.to_string()),
                    ],
                )
            }
            "window-closed" => {
                if fields.len() < 3 {
                    return rows("error", "invalid-fields", vec![]);
                }
                let private = flag(0);
                let windows_open = num(1).max(0);
                self.host_windows_open = windows_open;
                let mut profile_ui = "not-last-window".to_string();
                if windows_open == 0 && !self.host_profile_ui_closed {
                    profile_ui = match self.on_wave6_profile_closed() {
                        Ok(_) => "closed".to_string(),
                        Err(e) => format!("error:{e:?}"),
                    };
                    self.host_profile_ui_closed = true;
                }
                let war_close = if windows_open == 0 {
                    self.close_war_profile()
                } else {
                    Vec::new()
                };
                let persistence_save = if windows_open == 0 {
                    self.save_persistence()
                } else {
                    "not-last-window".to_string()
                };
                let mut extra = vec![
                    ("private", private.to_string()),
                    ("windows_open", windows_open.to_string()),
                    ("tab_count", num(2).to_string()),
                    ("profile_ui", profile_ui),
                    ("persistence_save", persistence_save),
                ];
                extra.extend(war_close);
                rows("window-closed", "local", extra)
            }
            "shutdown" => {
                if fields.is_empty() {
                    return rows("error", "invalid-fields", vec![]);
                }
                let mut profile_ui = "already-closed".to_string();
                if !self.host_profile_ui_closed {
                    profile_ui = match self.on_wave6_profile_closed() {
                        Ok(_) => "closed".to_string(),
                        Err(e) => format!("error:{e:?}"),
                    };
                    self.host_profile_ui_closed = true;
                }
                let war_close = self.close_war_profile();
                let persistence_save = self.save_persistence();
                let (misc, p3a) = self.recorded_metric_buckets();
                let mut extra = vec![
                    ("private", flag(0).to_string()),
                    ("profile_was_opened", self.host_profile_opened.to_string()),
                    ("windows_open", self.host_windows_open.to_string()),
                    ("tabs_opened", self.host_tabs_opened.to_string()),
                    ("tabs_closed", self.host_tabs_closed.to_string()),
                    ("tab_activations", self.host_tab_activations.to_string()),
                    ("navigations", self.host_navigations.to_string()),
                    ("misc_buckets", misc.len().to_string()),
                    ("p3a_buckets", p3a.len().to_string()),
                    ("profile_ui", profile_ui),
                    ("persistence_save", persistence_save),
                ];
                extra.extend(war_close);
                let out = rows("shutdown", "local", extra);
                // خروج العملية: إقلاع لاحق في العملية
                // نفسها (اختبار/إعادة) يفتح البروفايل من
                // جديد بدل already-opened كاذبة.
                self.host_profile_opened = false;
                self.host_windows_open = 0;
                out
            }
            _ => rows("error", "unknown-event", vec![]),
        }
    }

    /// عدّادات أحداث المضيف الحية (نوافذ مفتوحة،
    /// تبويبات فُتحت/أُغلقت، تفعيلات، تنقّلات) كما
    /// وصلت عبر [`Self::on_host_event`] وحده.
    pub fn host_event_counters(&self) -> (i64, u64, u64, u64, u64) {
        (
            self.host_windows_open,
            self.host_tabs_opened,
            self.host_tabs_closed,
            self.host_tab_activations,
            self.host_navigations,
        )
    }
}
