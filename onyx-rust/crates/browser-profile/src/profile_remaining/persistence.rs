//! حفظ دائم لخدمة الجزر الباقية (موجة Graphify 9-B):
//! prefs عبر تصدير/استيراد الخدمة نفسيهما (الحساسة
//! محجوبة أصلًا)، عناصر Playlist، قواعد Shields
//! المملوكة، أحكام SafeBrowsing المحلية، وإعدادات
//! ترجمة بلا مفتاح API للمستخدم (سرّ ذاكري حتى مخزن
//! مشفّر). الأحداث حالة جلسة.

use super::*;
use crate::profile_store::{state_array, state_bool, state_object, state_str, state_u64};

fn remaining_pref_to_json(value: &RemainingPrefValue) -> serde_json::Value {
    match value {
        RemainingPrefValue::Null => serde_json::Value::Null,
        RemainingPrefValue::Bool(value) => serde_json::Value::Bool(*value),
        RemainingPrefValue::Int(value) => serde_json::Value::from(*value),
        RemainingPrefValue::String(value) => serde_json::Value::String(value.clone()),
        // قائمة نصوص موسومة حتى لا تختلط بقائمة عامة.
        RemainingPrefValue::StringList(values) => {
            serde_json::json!({ "$string_list": values })
        }
        RemainingPrefValue::Dict(pairs) => serde_json::json!({
            "$pairs": pairs.iter()
                .map(|(key, value)| {
                    serde_json::json!([key, remaining_pref_to_json(value)])
                })
                .collect::<Vec<_>>()
        }),
    }
}

fn remaining_pref_from_json(value: &serde_json::Value) -> Option<RemainingPrefValue> {
    match value {
        serde_json::Value::Null => Some(RemainingPrefValue::Null),
        serde_json::Value::Bool(value) => Some(RemainingPrefValue::Bool(*value)),
        serde_json::Value::String(value) if value.len() <= 65_536 => {
            Some(RemainingPrefValue::String(value.clone()))
        }
        serde_json::Value::Number(number) => number.as_i64().map(RemainingPrefValue::Int),
        serde_json::Value::Object(map) => {
            if let Some(values) = map.get("$string_list").and_then(|v| v.as_array()) {
                return Some(RemainingPrefValue::StringList(
                    values
                        .iter()
                        .take(100_000)
                        .filter_map(|value| value.as_str().map(str::to_string))
                        .collect(),
                ));
            }
            let pairs = map.get("$pairs")?.as_array()?;
            let mut converted = Vec::new();
            for pair in pairs.iter().take(100_000) {
                let pair = pair.as_array()?;
                converted.push((
                    pair.first()?.as_str()?.to_string(),
                    remaining_pref_from_json(pair.get(1)?)?,
                ));
            }
            Some(RemainingPrefValue::Dict(converted))
        }
        _ => None,
    }
}

fn host_pattern_to_json(pattern: &OwnedHostPattern) -> serde_json::Value {
    match pattern {
        OwnedHostPattern::Wildcard => serde_json::json!({ "kind": "wildcard" }),
        OwnedHostPattern::Host(host) => {
            serde_json::json!({ "kind": "host", "host": host })
        }
        OwnedHostPattern::DomainAndSubdomains(domain) => {
            serde_json::json!({ "kind": "domain_and_subdomains", "host": domain })
        }
    }
}

fn host_pattern_from_json(value: &serde_json::Value) -> Option<OwnedHostPattern> {
    let pattern = match value.get("kind")?.as_str()? {
        "wildcard" => OwnedHostPattern::Wildcard,
        "host" => OwnedHostPattern::Host(value.get("host")?.as_str()?.to_string()),
        "domain_and_subdomains" => {
            OwnedHostPattern::DomainAndSubdomains(value.get("host")?.as_str()?.to_string())
        }
        _ => return None,
    };
    pattern.is_valid().then_some(pattern)
}

fn content_rule_to_json(rule: &OwnedContentRule) -> serde_json::Value {
    serde_json::json!({
        "scheme": rule.scheme,
        "primary": host_pattern_to_json(&rule.primary),
        "secondary_scheme": rule.secondary_scheme,
        "secondary": host_pattern_to_json(&rule.secondary),
        "setting": match rule.setting {
            ContentSetting::Default => "default",
            ContentSetting::Allow => "allow",
            ContentSetting::Block => "block",
            ContentSetting::Ask => "ask",
        },
        "source": match rule.source {
            SettingSource::User => "user",
            SettingSource::Extension => "extension",
            SettingSource::Policy => "policy",
            SettingSource::Supervised => "supervised",
            SettingSource::InstalledWebApp => "installed_web_app",
            SettingSource::None => "none",
            SettingSource::AllowList => "allow_list",
            SettingSource::RemoteList => "remote_list",
            SettingSource::OsJavascriptOptimizer => "os_javascript_optimizer",
            SettingSource::Test => "test",
        },
    })
}

fn content_rule_from_json(value: &serde_json::Value) -> Option<OwnedContentRule> {
    Some(OwnedContentRule {
        scheme: value.get("scheme")?.as_str()?.to_string(),
        primary: host_pattern_from_json(value.get("primary")?)?,
        secondary_scheme: value.get("secondary_scheme")?.as_str()?.to_string(),
        secondary: host_pattern_from_json(value.get("secondary")?)?,
        setting: match value.get("setting")?.as_str()? {
            "default" => ContentSetting::Default,
            "allow" => ContentSetting::Allow,
            "block" => ContentSetting::Block,
            "ask" => ContentSetting::Ask,
            _ => return None,
        },
        source: match value.get("source")?.as_str()? {
            "user" => SettingSource::User,
            "extension" => SettingSource::Extension,
            "policy" => SettingSource::Policy,
            "supervised" => SettingSource::Supervised,
            "installed_web_app" => SettingSource::InstalledWebApp,
            "none" => SettingSource::None,
            "allow_list" => SettingSource::AllowList,
            "remote_list" => SettingSource::RemoteList,
            "os_javascript_optimizer" => SettingSource::OsJavascriptOptimizer,
            "test" => SettingSource::Test,
            _ => return None,
        },
    })
}

impl crate::profile_store::PersistedProfileService for ProfileRemaining {
    const SECTION: &'static str = "remaining";

    fn export_persisted_state(&self) -> serde_json::Value {
        serde_json::json!({
            "prefs": self.export_prefs().iter()
                .map(|(name, value)| (name.clone(), remaining_pref_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "playlist_items": self.playlist_items.iter().map(|item| {
                serde_json::json!({
                    "id": item.id, "title": item.title, "url": item.url,
                })
            }).collect::<Vec<_>>(),
            "fingerprinting_rules": self.fingerprinting_rules.iter()
                .map(content_rule_to_json).collect::<Vec<_>>(),
            "webcompat_rules": self.webcompat_rules.iter()
                .map(content_rule_to_json).collect::<Vec<_>>(),
            "cosmetic_rules": self.cosmetic_rules.iter().map(|rule| {
                serde_json::json!({
                    "scheme": rule.scheme,
                    "primary": host_pattern_to_json(&rule.primary),
                    "stored": rule.stored,
                })
            }).collect::<Vec<_>>(),
            "safebrowsing_verdicts": self.safebrowsing_verdicts.iter()
                .map(|(url, verdict)| {
                    (
                        url.clone(),
                        serde_json::Value::String(match verdict {
                            SafeBrowsingVerdict::Safe => "safe",
                            SafeBrowsingVerdict::Dangerous => "dangerous",
                            SafeBrowsingVerdict::Unknown => "unknown",
                        }.to_string()),
                    )
                })
                .collect::<serde_json::Map<_, _>>(),
            // ترجمة: موافقة وإقرار وسقف واستهلاك ومزوّد؛
            // مفتاح API للمستخدم لا يُحفظ أبدًا.
            "translate": {
                "provider": match self.translate.provider {
                    TranslateProvider::Disabled => "disabled",
                    TranslateProvider::OnyxOwnService => "onyx_own_service",
                    TranslateProvider::GoogleCloudBasicV2 => "google_cloud_basic_v2",
                    TranslateProvider::GoogleCloudAdvancedV3 => "google_cloud_advanced_v3",
                },
                "explicit_consent": self.translate.explicit_consent,
                "attribution_acknowledged": self.translate.attribution_acknowledged,
                "monthly_char_budget": self.translate.monthly_char_budget,
                "chars_used_this_month": self.translate.chars_used_this_month,
            },
            "pending_translate_billed_chars": self.pending_translate_billed_chars,
            "current_version": self.current_version,
            "last_update_sequence": self.last_update_sequence,
            "pending_update": self.pending_update.as_ref().map(|(version, sequence)| {
                serde_json::json!({ "version": version, "sequence": sequence })
            }),
            "next_event_sequence": self.next_event_sequence,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        let mut applied = 0;
        if let Some(prefs) = state_object(state, "prefs") {
            let values: BTreeMap<String, RemainingPrefValue> = prefs
                .iter()
                .take(4096)
                .filter_map(|(name, value)| {
                    remaining_pref_from_json(value).map(|value| (name.clone(), value))
                })
                .collect();
            let total = values.len();
            // import_prefs يرفض الحساسة/المجهولة ويسمّيها.
            let rejected = self.import_prefs(values);
            applied += total - rejected.len();
        }
        if let Some(items) = state_array(state, "playlist_items") {
            self.playlist_items = items
                .iter()
                .take(100_000)
                .filter_map(|item| {
                    Some(PlaylistItem {
                        id: item.get("id")?.as_str()?.to_string(),
                        title: item.get("title")?.as_str()?.to_string(),
                        url: item.get("url")?.as_str()?.to_string(),
                    })
                })
                .collect();
            applied += 1;
        }
        for (key, slot) in [
            ("fingerprinting_rules", &mut self.fingerprinting_rules),
            ("webcompat_rules", &mut self.webcompat_rules),
        ] {
            if let Some(rules) = state_array(state, key) {
                *slot = rules
                    .iter()
                    .take(100_000)
                    .filter_map(content_rule_from_json)
                    .collect();
                applied += 1;
            }
        }
        if let Some(rules) = state_array(state, "cosmetic_rules") {
            self.cosmetic_rules = rules
                .iter()
                .take(100_000)
                .filter_map(|rule| {
                    Some(OwnedCosmeticRule {
                        scheme: rule.get("scheme")?.as_str()?.to_string(),
                        primary: host_pattern_from_json(rule.get("primary")?)?,
                        stored: rule
                            .get("stored")?
                            .as_array()?
                            .iter()
                            .take(100_000)
                            .filter_map(|pair| {
                                let pair = pair.as_array()?;
                                Some((
                                    pair.first()?.as_str()?.to_string(),
                                    pair.get(1).and_then(|value| {
                                        value.as_i64().and_then(|value| i32::try_from(value).ok())
                                    }),
                                ))
                            })
                            .collect(),
                    })
                })
                .collect();
            applied += 1;
        }
        if let Some(verdicts) = state_object(state, "safebrowsing_verdicts") {
            self.safebrowsing_verdicts = verdicts
                .iter()
                .take(100_000)
                .filter_map(|(url, verdict)| {
                    let verdict = match verdict.as_str()? {
                        "safe" => SafeBrowsingVerdict::Safe,
                        "dangerous" => SafeBrowsingVerdict::Dangerous,
                        "unknown" => SafeBrowsingVerdict::Unknown,
                        _ => return None,
                    };
                    Some((url.clone(), verdict))
                })
                .collect();
            applied += 1;
        }
        if let Some(translate) = state.get("translate") {
            if let Some(provider) = state_str(translate, "provider") {
                self.translate.provider = match provider {
                    "onyx_own_service" => TranslateProvider::OnyxOwnService,
                    "google_cloud_basic_v2" => TranslateProvider::GoogleCloudBasicV2,
                    "google_cloud_advanced_v3" => TranslateProvider::GoogleCloudAdvancedV3,
                    _ => TranslateProvider::Disabled,
                };
                applied += 1;
            }
            if let Some(value) = state_bool(translate, "explicit_consent") {
                self.translate.explicit_consent = value;
                applied += 1;
            }
            if let Some(value) = state_bool(translate, "attribution_acknowledged") {
                self.translate.attribution_acknowledged = value;
                applied += 1;
            }
            if let Some(value) = state_u64(translate, "monthly_char_budget") {
                self.translate.monthly_char_budget = value;
                applied += 1;
            }
            if let Some(value) = state_u64(translate, "chars_used_this_month") {
                self.translate.chars_used_this_month = value;
                applied += 1;
            }
            // api_key يبقى كما هو في الذاكرة (None عند
            // بدء جديد) ولا يُقرأ من ملف أبدًا.
        }
        if let Some(value) = state_u64(state, "pending_translate_billed_chars") {
            self.pending_translate_billed_chars = value;
            applied += 1;
        }
        if let Some(version) = state_str(state, "current_version") {
            if version.len() <= 256 {
                self.current_version = version.to_string();
                applied += 1;
            }
        }
        if let Some(value) = state_u64(state, "last_update_sequence") {
            self.last_update_sequence = value;
            applied += 1;
        }
        if let Some(pending) = state.get("pending_update") {
            self.pending_update = match (
                pending.get("version").and_then(|v| v.as_str()),
                pending.get("sequence").and_then(|v| v.as_u64()),
            ) {
                (Some(version), Some(sequence)) => Some((version.to_string(), sequence)),
                _ => None,
            };
            applied += 1;
        }
        if let Some(value) = state_u64(state, "next_event_sequence") {
            self.next_event_sequence = value.max(1);
            applied += 1;
        }
        applied
    }
}
