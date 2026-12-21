use super::*;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn wave7_news_value_to_json(value: &news_pref_names::PrefValue) -> serde_json::Value {
    match value {
        news_pref_names::PrefValue::Bool(v) => {
            serde_json::json!({ "kind": "bool", "value": v })
        }
        news_pref_names::PrefValue::Dict(dict) => serde_json::json!({
            "kind": "dict",
            "value": dict.iter()
                .map(|(key, item)| (key.clone(), wave7_news_value_to_json(item)))
                .collect::<serde_json::Map<_, _>>(),
        }),
        news_pref_names::PrefValue::Other(text) => {
            serde_json::json!({ "kind": "other", "value": text })
        }
    }
}

fn wave7_news_value_from_json(
    value: &serde_json::Value,
    depth: usize,
) -> Option<news_pref_names::PrefValue> {
    if depth > 32 {
        return None;
    }
    match value.get("kind").and_then(serde_json::Value::as_str)? {
        "bool" => value
            .get("value")
            .and_then(serde_json::Value::as_bool)
            .map(news_pref_names::PrefValue::Bool),
        "other" => value
            .get("value")
            .and_then(serde_json::Value::as_str)
            .filter(|text| text.len() <= 65_536)
            .map(|text| news_pref_names::PrefValue::Other(text.to_string())),
        "dict" => {
            let map = value.get("value").and_then(serde_json::Value::as_object)?;
            Some(news_pref_names::PrefValue::Dict(
                map.iter()
                    .take(4096)
                    .filter_map(|(key, item)| {
                        wave7_news_value_from_json(item, depth + 1)
                            .map(|converted| (key.clone(), converted))
                    })
                    .collect(),
            ))
        }
        _ => None,
    }
}

fn wave7_news_dict_to_json(dict: &news_pref_names::PrefDict) -> serde_json::Value {
    serde_json::Value::Object(
        dict.iter()
            .take(4096)
            .map(|(key, value)| (key.clone(), wave7_news_value_to_json(value)))
            .collect(),
    )
}

fn wave7_news_dict_from_json(value: &serde_json::Value) -> Option<news_pref_names::PrefDict> {
    let map = value.as_object()?;
    Some(
        map.iter()
            .take(4096)
            .filter_map(|(key, item)| {
                wave7_news_value_from_json(item, 0).map(|converted| (key.clone(), converted))
            })
            .collect(),
    )
}

fn wave7_ai_value_to_json(value: &onyx_rust_ai_chat::prefs::PrefValue) -> serde_json::Value {
    use onyx_rust_ai_chat::prefs::PrefValue as AiValue;
    match value {
        AiValue::Null => serde_json::Value::Null,
        AiValue::Bool(v) => serde_json::json!(v),
        AiValue::Integer(v) => serde_json::json!(v),
        AiValue::Double(v) if v.is_finite() => serde_json::json!(v),
        AiValue::Double(_) => serde_json::Value::Null,
        AiValue::String(v) => serde_json::json!(v),
        AiValue::List(items) => {
            serde_json::Value::Array(items.iter().map(wave7_ai_value_to_json).collect())
        }
        AiValue::Dict(dict) => serde_json::Value::Object(
            dict.iter()
                .map(|(key, item)| (key.clone(), wave7_ai_value_to_json(item)))
                .collect(),
        ),
    }
}

fn wave7_ai_value_from_json(
    value: &serde_json::Value,
    depth: usize,
) -> Option<onyx_rust_ai_chat::prefs::PrefValue> {
    use onyx_rust_ai_chat::prefs::PrefValue as AiValue;
    if depth > 32 {
        return None;
    }
    Some(match value {
        serde_json::Value::Null => AiValue::Null,
        serde_json::Value::Bool(v) => AiValue::Bool(*v),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64().and_then(|v| i32::try_from(v).ok()) {
                AiValue::Integer(int)
            } else if let Some(double) = number.as_f64().filter(|v| v.is_finite()) {
                AiValue::Double(double)
            } else {
                return None;
            }
        }
        serde_json::Value::String(v) => {
            if v.len() > 65_536 {
                return None;
            }
            AiValue::String(v.clone())
        }
        serde_json::Value::Array(items) => AiValue::List(
            items
                .iter()
                .take(4096)
                .filter_map(|item| wave7_ai_value_from_json(item, depth + 1))
                .collect(),
        ),
        serde_json::Value::Object(map) => AiValue::Dict(
            map.iter()
                .take(4096)
                .filter_map(|(key, item)| {
                    wave7_ai_value_from_json(item, depth + 1)
                        .map(|converted| (key.clone(), converted))
                })
                .collect(),
        ),
    })
}

/// موجة 17ب: كاش بارامترات Rewards بصيغة تخزين الأصل
/// (`brave.rewards.parameters` قاموس prefs عند Brave)
/// كان يعيش في الذاكرة فقط فيضيع كل إقلاع؛ هنا يُحفظ
/// في قسم wave7 المحلي ويُستعاد بتحقق نوع/حجم، والجلب
/// نفسه يبقى NeedsOwnService بلا وجهة Brave.
fn wave7_rewards_value_to_json(
    value: &onyx_rust_rewards::rewards_parameters_provider::Value,
) -> serde_json::Value {
    use onyx_rust_rewards::rewards_parameters_provider::Value as RewardsValue;
    match value {
        RewardsValue::Null => serde_json::Value::Null,
        RewardsValue::Bool(v) => serde_json::json!(v),
        RewardsValue::Int(v) => serde_json::json!(v),
        RewardsValue::Double(v) if v.is_finite() => serde_json::json!(v),
        RewardsValue::Double(_) => serde_json::Value::Null,
        RewardsValue::String(v) => serde_json::json!(v),
        RewardsValue::List(items) => {
            serde_json::Value::Array(items.iter().map(wave7_rewards_value_to_json).collect())
        }
        RewardsValue::Dict(dict) => wave7_rewards_dict_to_json(dict),
    }
}

fn wave7_rewards_dict_to_json(
    dict: &onyx_rust_rewards::rewards_parameters_provider::DictValue,
) -> serde_json::Value {
    serde_json::Value::Object(
        dict.0
            .iter()
            .take(4096)
            .map(|(key, value)| (key.clone(), wave7_rewards_value_to_json(value)))
            .collect(),
    )
}

fn wave7_rewards_value_from_json(
    value: &serde_json::Value,
    depth: usize,
) -> Option<onyx_rust_rewards::rewards_parameters_provider::Value> {
    use onyx_rust_rewards::rewards_parameters_provider::Value as RewardsValue;
    if depth > 32 {
        return None;
    }
    Some(match value {
        serde_json::Value::Null => RewardsValue::Null,
        serde_json::Value::Bool(v) => RewardsValue::Bool(*v),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64().and_then(|v| i32::try_from(v).ok()) {
                RewardsValue::Int(int)
            } else if let Some(double) = number.as_f64().filter(|v| v.is_finite()) {
                RewardsValue::Double(double)
            } else {
                return None;
            }
        }
        serde_json::Value::String(v) => {
            if v.len() > 65_536 {
                return None;
            }
            RewardsValue::String(v.clone())
        }
        serde_json::Value::Array(items) => RewardsValue::List(
            items
                .iter()
                .take(4096)
                .filter_map(|item| wave7_rewards_value_from_json(item, depth + 1))
                .collect(),
        ),
        serde_json::Value::Object(_) => {
            RewardsValue::Dict(wave7_rewards_dict_from_json(value, depth + 1)?)
        }
    })
}

fn wave7_rewards_dict_from_json(
    value: &serde_json::Value,
    depth: usize,
) -> Option<onyx_rust_rewards::rewards_parameters_provider::DictValue> {
    let map = value.as_object()?;
    Some(onyx_rust_rewards::rewards_parameters_provider::DictValue(
        map.iter()
            .take(4096)
            .filter_map(|(key, item)| {
                wave7_rewards_value_from_json(item, depth).map(|converted| (key.clone(), converted))
            })
            .collect(),
    ))
}

/// مفاتيح سجل أحداث Rewards المعروفة من الوحدة المترجمة؛
/// غريب من القرص يُسقط ولا يُزرع.
fn wave7_rewards_event_log_key(name: &str) -> Option<&'static str> {
    use onyx_rust_rewards::event_log::*;
    Some(match name {
        K_AC_ADDED_TO_QUEUE => K_AC_ADDED_TO_QUEUE,
        K_DATABASE_MIGRATED => K_DATABASE_MIGRATED,
        K_DEVICE_LIMIT_REACHED => K_DEVICE_LIMIT_REACHED,
        K_FLAGGED_WALLET => K_FLAGGED_WALLET,
        K_KYC_REQUIRED => K_KYC_REQUIRED,
        K_MISMATCHED_COUNTRIES => K_MISMATCHED_COUNTRIES,
        K_MISMATCHED_PROVIDER_ACCOUNTS => K_MISMATCHED_PROVIDER_ACCOUNTS,
        K_PROMOTION_VBAT_DRAINED => K_PROMOTION_VBAT_DRAINED,
        K_PROVIDER_UNAVAILABLE => K_PROVIDER_UNAVAILABLE,
        K_RECURRING_TIP_ADDED => K_RECURRING_TIP_ADDED,
        K_RECURRING_TIP_REMOVED => K_RECURRING_TIP_REMOVED,
        K_REGION_NOT_SUPPORTED => K_REGION_NOT_SUPPORTED,
        K_REQUEST_SIGNATURE_VERIFICATION_FAILURE => K_REQUEST_SIGNATURE_VERIFICATION_FAILURE,
        K_TRANSACTION_VERIFICATION_FAILURE => K_TRANSACTION_VERIFICATION_FAILURE,
        K_WALLET_CONNECTED => K_WALLET_CONNECTED,
        K_WALLET_CORRUPTED => K_WALLET_CORRUPTED,
        K_WALLET_DISCONNECTED => K_WALLET_DISCONNECTED,
        K_WALLET_STATUS_CHANGE => K_WALLET_STATUS_CHANGE,
        K_WALLET_VERIFIED => K_WALLET_VERIFIED,
        _ => return None,
    })
}

fn wave7_rewards_notification_key(name: &str) -> Option<&'static str> {
    use onyx_rust_rewards::notification_keys::*;
    Some(match name {
        K_WALLET_DISCONNECTED => K_WALLET_DISCONNECTED,
        K_SELF_CUSTODY_AVAILABLE => K_SELF_CUSTODY_AVAILABLE,
        _ => return None,
    })
}

impl crate::profile_store::PersistedProfileService for ProfileWave7 {
    const SECTION: &'static str = "wave7";

    fn export_persisted_state(&self) -> serde_json::Value {
        // عدّادات الاستعمال وحالة Brave News (اشتراك/
        // سياسة/منطقة/لقطة اشتراكات وقواميس prefs
        // الثلاثة) وprefs AI Chat (تخصيصات/ذكريات/
        // مهارات). حالة Speedreader للصفحة الحالية
        // جلسة، وسجل تسجيلات Rewards مشتق عند الإنشاء،
        // ومخزن بادئات Rewards ملفي أصلًا بمساره الخاص
        // فلا يُكرَّر هنا.
        serde_json::json!({
            "counters": {
                "cosmetic_navigations": self.cosmetic_navigations,
                "news_opens": self.news_opens,
                "rewards_checks": self.rewards_checks,
                "wallet_checks": self.wallet_checks,
                "ai_youtube_navigations": self.ai_youtube_navigations,
            },
            "news": {
                "opted_in": self.news_opted_in,
                "show_today": self.news_show_today,
                "disabled_by_policy_managed": self.news_disabled_by_policy_managed,
                "disabled_by_policy": self.news_disabled_by_policy,
                "region_override": self.news_region_override,
                "snapshot": self.news_snapshot.as_ref().map(|snapshot| {
                    serde_json::json!({
                        "enabled_publishers":
                            snapshot.enabled_publishers().iter().collect::<Vec<_>>(),
                        "disabled_publishers":
                            snapshot.disabled_publishers().iter().collect::<Vec<_>>(),
                        "direct_feeds": snapshot.direct_feeds().iter().take(1024)
                            .map(|feed| serde_json::json!({
                                "id": feed.id, "url": feed.url, "title": feed.title,
                            })).collect::<Vec<_>>(),
                        "channels": snapshot.channels(),
                    })
                }),
                "sources": wave7_news_dict_to_json(&self.news_sources),
                "channels": wave7_news_dict_to_json(&self.news_channels),
                "direct_feeds": wave7_news_dict_to_json(&self.news_direct_feeds),
            },
            "rewards_environment": {
                "environment": self.rewards_flags.environment.map(|env| env as i32),
                "debug": self.rewards_flags.debug,
                "persist_logs": self.rewards_flags.persist_logs,
                "reconcile_interval": self.rewards_flags.reconcile_interval,
                "retry_interval": self.rewards_flags.retry_interval,
                "check_linkage_interval":
                    self.rewards_flags.check_linkage_interval,
                "country_code": self.rewards_country,
            },
            "rewards_wave11a": {
                "parameters_dict": self.wave11a.rewards_parameters_dict
                    .as_ref().map(wave7_rewards_dict_to_json),
                "event_log": self.wave11a.rewards_event_log,
                "notifications": self.wave11a.rewards_notifications,
            },
            "ai_chat_prefs": {
                "user_customization_enabled":
                    self.ai_chat_prefs.user_customization_enabled,
                "user_customizations": self.ai_chat_prefs.user_customizations.iter()
                    .map(|(key, value)| (key.clone(), wave7_ai_value_to_json(value)))
                    .collect::<serde_json::Map<_, _>>(),
                "user_memory_enabled": self.ai_chat_prefs.user_memory_enabled,
                "user_memories": self.ai_chat_prefs.user_memories.iter().take(4096)
                    .map(wave7_ai_value_to_json).collect::<Vec<_>>(),
                "skills": self.ai_chat_prefs.skills.iter()
                    .map(|(key, value)| (key.clone(), wave7_ai_value_to_json(value)))
                    .collect::<serde_json::Map<_, _>>(),
            },
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{
            state_array, state_bool, state_object, state_str, state_string_list, state_u64,
        };
        let mut applied = 0;
        if let Some(counters) = state.get("counters") {
            for (key, field) in [
                ("cosmetic_navigations", &mut self.cosmetic_navigations),
                ("news_opens", &mut self.news_opens),
                ("rewards_checks", &mut self.rewards_checks),
                ("wallet_checks", &mut self.wallet_checks),
                ("ai_youtube_navigations", &mut self.ai_youtube_navigations),
            ] {
                if let Some(count) = state_u64(counters, key) {
                    *field = count;
                    applied += 1;
                }
            }
        }
        if let Some(news) = state.get("news") {
            for (key, field) in [
                ("opted_in", &mut self.news_opted_in),
                ("show_today", &mut self.news_show_today),
                (
                    "disabled_by_policy_managed",
                    &mut self.news_disabled_by_policy_managed,
                ),
                ("disabled_by_policy", &mut self.news_disabled_by_policy),
            ] {
                if let Some(value) = state_bool(news, key) {
                    *field = value;
                    applied += 1;
                }
            }
            if let Some(region) = news.get("region_override") {
                self.news_region_override = region
                    .as_str()
                    .filter(|text| text.len() <= 64)
                    .map(str::to_string);
                applied += 1;
            }
            if let Some(snapshot) = news.get("snapshot") {
                self.news_snapshot = if snapshot.is_null() {
                    None
                } else {
                    let enabled = state_string_list(snapshot, "enabled_publishers", 8192)
                        .unwrap_or_default()
                        .into_iter()
                        .collect();
                    let disabled = state_string_list(snapshot, "disabled_publishers", 8192)
                        .unwrap_or_default()
                        .into_iter()
                        .collect();
                    let feeds = state_array(snapshot, "direct_feeds")
                        .map(|items| {
                            items
                                .iter()
                                .take(1024)
                                .filter_map(|item| {
                                    Some(onyx_rust_news::subscriptions_snapshot::DirectFeed {
                                        id: state_str(item, "id")?.to_string(),
                                        url: state_str(item, "url")?.to_string(),
                                        title: state_str(item, "title")
                                            .unwrap_or_default()
                                            .to_string(),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let channels = state_object(snapshot, "channels")
                        .map(|map| {
                            map.iter()
                                .take(1024)
                                .filter_map(|(locale, locales)| {
                                    let list = locales.as_array()?;
                                    Some((
                                        locale.clone(),
                                        list.iter()
                                            .take(1024)
                                            .filter_map(serde_json::Value::as_str)
                                            .map(str::to_string)
                                            .collect::<Vec<_>>(),
                                    ))
                                })
                                .collect::<std::collections::BTreeMap<_, _>>()
                        })
                        .unwrap_or_default();
                    Some(SubscriptionsSnapshot::new(
                        enabled, disabled, feeds, channels,
                    ))
                };
                applied += 1;
            }
            for (key, field) in [
                ("sources", &mut self.news_sources),
                ("channels", &mut self.news_channels),
                ("direct_feeds", &mut self.news_direct_feeds),
            ] {
                if let Some(dict) = news.get(key).and_then(wave7_news_dict_from_json) {
                    *field = dict;
                    applied += 1;
                }
            }
        }
        if let Some(env) = state.get("rewards_environment") {
            // الأعلام تُستعاد بقيمها المحفوظة، وحكم
            // المنطقة يُعاد حسابه من OFAC لا يُزرع.
            let flags = onyx_rust_rewards::rewards_flags::RewardsFlags {
                environment: env
                    .get("environment")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| match value {
                        0 => Some(onyx_rust_rewards::rewards_flags::Environment::Development),
                        1 => Some(onyx_rust_rewards::rewards_flags::Environment::Staging),
                        2 => Some(onyx_rust_rewards::rewards_flags::Environment::Production),
                        _ => None,
                    }),
                debug: state_bool(env, "debug").unwrap_or(false),
                persist_logs: state_bool(env, "persist_logs").unwrap_or(false),
                reconcile_interval: env
                    .get("reconcile_interval")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .filter(|value| *value > 0),
                retry_interval: env
                    .get("retry_interval")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .filter(|value| *value > 0),
                check_linkage_interval: env
                    .get("check_linkage_interval")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .filter(|value| *value > 0),
            };
            let country = state_str(env, "country_code")
                .filter(|text| text.len() <= 3)
                .unwrap_or_default()
                .to_string();
            self.on_rewards_environment(flags, &country);
            applied += 1;
        }
        if let Some(wave11a) = state.get("rewards_wave11a") {
            // كاش البارامترات وسجل/إشعارات المفاتيح
            // (موجة 17ب): القاموس يتحقق نوعًا/حجمًا،
            // والمفاتيح الغريبة تُسقط، والقوائم بسقفها.
            if let Some(dict) = wave11a.get("parameters_dict") {
                self.wave11a.rewards_parameters_dict = if dict.is_null() {
                    None
                } else {
                    wave7_rewards_dict_from_json(dict, 0)
                };
                applied += 1;
            }
            for (key, slot, known) in [
                (
                    "event_log",
                    &mut self.wave11a.rewards_event_log,
                    wave7_rewards_event_log_key as fn(&str) -> Option<&'static str>,
                ),
                (
                    "notifications",
                    &mut self.wave11a.rewards_notifications,
                    wave7_rewards_notification_key as fn(&str) -> Option<&'static str>,
                ),
            ] {
                if let Some(names) = state_string_list(
                    wave11a,
                    key,
                    crate::profile_wave7::wave11a::REWARDS_KEY_LIST_CAP,
                ) {
                    *slot = names.iter().filter_map(|name| known(name)).collect();
                    applied += 1;
                }
            }
        }
        if let Some(prefs) = state.get("ai_chat_prefs") {
            if let Some(value) = state_bool(prefs, "user_customization_enabled") {
                self.ai_chat_prefs.user_customization_enabled = value;
                applied += 1;
            }
            if let Some(value) = state_bool(prefs, "user_memory_enabled") {
                self.ai_chat_prefs.user_memory_enabled = value;
                applied += 1;
            }
            for (key, field) in [
                (
                    "user_customizations",
                    &mut self.ai_chat_prefs.user_customizations,
                ),
                ("skills", &mut self.ai_chat_prefs.skills),
            ] {
                if let Some(map) = state_object(prefs, key) {
                    *field = map
                        .iter()
                        .take(4096)
                        .filter_map(|(name, item)| {
                            wave7_ai_value_from_json(item, 0)
                                .map(|converted| (name.clone(), converted))
                        })
                        .collect();
                    applied += 1;
                }
            }
            if let Some(memories) = state_array(prefs, "user_memories") {
                self.ai_chat_prefs.user_memories = memories
                    .iter()
                    .take(4096)
                    .filter_map(|item| wave7_ai_value_from_json(item, 0))
                    .collect();
                applied += 1;
            }
        }
        applied
    }
}
