// جزء من profile_wave7 — قُسّم في موجة 10 حتى لا تتجاوز عقدة الملف حد 150 حافة.
use super::*;
use onyx_rust_news::feed_sampling::{
    get_normal_in_range, pick_first_index, pick_random, pick_roulette, ArticleInfo,
};
use onyx_rust_news::peeking_card::{
    get_top_story_urls, pick_peeking_card, PeekingArticle, TopicAndArticles,
};
use onyx_rust_news::signal_calculator::{calculate_signals, SignalPublisher, Signals};
use onyx_rust_news::types::{clone_publishers, convert_to_mojom_publishers, Publishers};
use onyx_rust_rewards::contribution_util::{
    get_next_processor, get_processor, get_report_type_from_rewards_type, get_votes_from_amount,
    have_enough_funds_to_contribute, ContributionProcessor, ReportType, RewardsType,
};
use onyx_rust_rewards::database_util::{
    bind_bool, bind_double, bind_int, bind_int64, bind_null, bind_string,
    contribution_processor_from_int, contribution_step_from_int, creds_batch_status_from_int,
    creds_batch_type_from_int, generate_string_in_case, get_bool_column, get_compatible_version,
    get_current_version, get_double_column, get_int64_column, get_int_column, get_string_column,
    on_result_callback, publisher_exclude_from_int, publisher_status_from_int,
    rewards_type_from_int, sku_order_item_type_from_int, sku_order_status_from_int,
    sku_transaction_status_from_int, sku_transaction_type_from_int, ContributionStep,
    CredsBatchStatus, CredsBatchType, DbCommand, DbCommandResponse, DbCommandResponseStatus,
    DbRecord, DbValue, PublisherExclude, PublisherStatus, RewardsResult, SkuOrderItemType,
    SkuOrderStatus, SkuTransactionStatus, SkuTransactionType, BATCH_LIMIT,
};
use onyx_rust_rewards::random_util::{
    generate_pkce_code_challenge, generate_pkce_code_verifier, generate_random_hex_string,
};
use onyx_rust_rewards::time_util::{
    get_current_month, get_current_time_stamp, get_current_year, get_randomized_delay,
    get_randomized_delay_with_backoff, ActivityMonth, LocalExploded,
};

/// نتيجة فتح بروفايل Rewards: تسجيل prefs وثوابت المحرك
/// وفتح مخزن بادئات hash المحلي؛ الجلب/الدفع بلا مقابل.
#[derive(Debug, Clone, PartialEq)]

pub struct RewardsProfileOutcome {
    pub registered_prefs: usize,
    pub migration_prefs: usize,
    pub reconcile_interval_secs: u64,
    pub promotion_refresh_interval_secs: u64,
    pub pending_contribution_expiration_secs: u64,
    pub vote_price: f64,
    pub min_visit_time: i32,
    pub clear_favicon: &'static str,
    pub ignore_publisher_blob: &'static str,
    pub wallet_providers: [&'static str; 5],
    pub hash_store_open: bool,
    pub gate: Wave7Gate,
}

/// نتيجة فتح بروفايل News: تسجيل/ترحيل prefs وfeatures
/// ومفتاح المنطقة؛ جلب الخلاصات بلا مقابل عندنا.
#[derive(Debug, Clone, PartialEq)]
pub struct NewsProfileOutcome {
    pub default_enabled_locale: bool,
    pub enabled: bool,
    pub registered_pref_names: Vec<&'static str>,
    pub metrics_registrations: usize,
    pub obsolete_metrics_pref_to_clear: &'static str,
    pub region_switch: &'static str,
    pub region_override: Option<String>,
    pub migration: news_pref_names::MigrationOutcome,
    pub card_peek_feature: &'static str,
    pub card_peek_enabled_by_default: bool,
    pub sidebar_enabled_by_default: bool,
    pub new_user_opt_in_enabled_by_default: bool,
    pub sync_enabled_by_default: bool,
    pub feed_update_enabled_by_default: bool,
    pub ranking_params: Vec<(&'static str, String)>,
    pub gate: Wave7Gate,
}

/// نتيجة تحديث اشتراكات News محليًا وفروقها عن السابق.
#[derive(Debug, PartialEq, Eq)]
pub struct NewsSubscriptionsOutcome {
    pub publishers_diff: SubscriptionsDiff,
    pub channels_diff: SubscriptionsDiff,
    pub channel_locales: Vec<String>,
    pub all_channels: Vec<String>,
    pub enabled_publishers: usize,
    pub disabled_publishers: usize,
    pub direct_feed_titles: Vec<String>,
    pub gate: Wave7Gate,
}

/// نتيجة اختيار مقالات خلاصة محلية بـfeed_sampling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsFeedPickOutcome {
    pub first_index: Option<usize>,
    pub roulette_index: Option<usize>,
    pub random_pick: Option<String>,
    pub normal_block_size: i32,
    pub gate: Wave7Gate,
}

/// نتيجة اختيار بطاقة إطلالة News محليًا (موجة 10-B)؛
/// جلب المقالات/المواضيع بوابته خدمتنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewsPeekingCardOutcome {
    pub picked_index: Option<usize>,
    pub top_story_urls: usize,
    pub gate: Wave7Gate,
}

/// نتيجة حساب إشارات ترتيب News محليًا (موجة 10-B).
#[derive(Debug, Clone, PartialEq)]
pub struct NewsSignalsOutcome {
    pub signals: Signals,
    /// مفاتيح الناشرين مرتبة بعد تحويل `types` المترجم.
    pub publisher_keys_sorted: Vec<String>,
    pub gate: Wave7Gate,
}

/// نتيجة قرار مساهمة Rewards محليًا (موجة 10-B)؛ التنفيذ
/// والدفع بوابتهما خدمتنا، لا محفظة خارجية تُطلب.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RewardsContributionOutcome {
    pub report_type: ReportType,
    pub processor: ContributionProcessor,
    pub next_processor: &'static str,
    pub enough_funds: bool,
    pub adjusted_amount: f64,
    pub votes: i32,
    pub gate: Wave7Gate,
}

/// نتيجة تجهيز أمر/سجل قاعدة Rewards محليًا (موجة 10-B)؛
/// تنفيذ SQL عند المضيف، لا خادم هنا.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardsDatabaseOutcome {
    pub current_version: i32,
    pub compatible_version: i32,
    pub batch_limit: usize,
    pub bindings: usize,
    pub publisher_ids_in_case: String,
    pub first_int: i32,
    pub first_int64: i64,
    pub first_double: f64,
    pub first_bool: bool,
    pub first_string: String,
    pub publisher_status: PublisherStatus,
    pub publisher_exclude: PublisherExclude,
    pub rewards_type: RewardsType,
    pub contribution_step: ContributionStep,
    pub contribution_processor: ContributionProcessor,
    pub creds_batch_type: CredsBatchType,
    pub creds_batch_status: CredsBatchStatus,
    pub sku_order_status: SkuOrderStatus,
    pub sku_order_item_type: SkuOrderItemType,
    pub sku_transaction_status: SkuTransactionStatus,
    pub sku_transaction_type: SkuTransactionType,
    pub result: RewardsResult,
    pub gate: Wave7Gate,
}

/// نتيجة جدولة Rewards محلية (موجة 10-B): شهر/سنة/طابع
/// وتأخير عشوائي بتراجع؛ العشوائية حد مضيف.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RewardsScheduleOutcome {
    pub month: ActivityMonth,
    pub year: u32,
    pub timestamp: u64,
    pub randomized_delay_secs: u64,
    pub backoff_delay_secs: u64,
    pub gate: Wave7Gate,
}

/// نتيجة توليد PKCE محلي (موجة 10-B)؛ بايتات العشوائية
/// من حد مضيف آمن، ولا وجهة OAuth هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsPkceOutcome {
    pub random_hex: String,
    pub code_verifier: String,
    pub code_challenge: String,
    pub gate: Wave7Gate,
}

impl ProfileWave7 {
    /// حدث فتح البروفايل لRewards: تسجيل prefs المحرك
    /// وترحيلها في سجل البروفايل، ثوابت المحرك لقرارات
    /// الجدولة المحلية، وفتح مخزن بادئات hash من ملف
    /// البروفايل المحلي إن سلّمه المضيف.
    pub fn on_rewards_profile_opened(
        &mut self,
        hash_prefix_path: Option<PathBuf>,
    ) -> RewardsProfileOutcome {
        self.rewards_registry.clear();
        register_rewards_profile_prefs(&mut RecordingRewardsRegistry(&mut self.rewards_registry));
        let registered_prefs = self.rewards_registry.len();
        register_rewards_profile_prefs_for_migration(&mut RecordingRewardsRegistry(
            &mut self.rewards_registry,
        ));
        let migration_prefs = self.rewards_registry.len() - registered_prefs;
        let hash_store_open = match hash_prefix_path {
            Some(path) => {
                let mut store = HashPrefixStore::new(path);
                let open = store.open();
                self.rewards_hash_store = Some(store);
                open
            }
            None => {
                self.rewards_hash_store = None;
                false
            }
        };
        self.rewards_hash_store_open = hash_store_open;
        RewardsProfileOutcome {
            registered_prefs,
            migration_prefs,
            reconcile_interval_secs: constant::RECONCILE_INTERVAL,
            promotion_refresh_interval_secs: constant::PROMOTION_REFRESH_INTERVAL,
            pending_contribution_expiration_secs:
                constant::PENDING_CONTRIBUTION_EXPIRATION_INTERVAL,
            vote_price: constant::VOTE_PRICE,
            min_visit_time: constant::MIN_VISIT_TIME,
            clear_favicon: constant::CLEAR_FAVICON,
            ignore_publisher_blob: constant::IGNORE_PUBLISHER_BLOB,
            wallet_providers: [
                global_constant::WALLET_UPHOLD,
                global_constant::WALLET_UN_BLINDED,
                global_constant::WALLET_BITFLYER,
                global_constant::WALLET_ZEB_PAY,
                global_constant::WALLET_SOLANA,
            ],
            hash_store_open,
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    pub fn rewards_registered_prefs(&self) -> &[RewardsPrefRegistration] {
        &self.rewards_registry
    }

    /// تحديث بادئات hash من مكوّن محلي سلّمه المضيف:
    /// ترتيبها يُفحص بمكرِّر البادئات المترجم (البحث
    /// الثنائي في المخزن يفترضه)، وغير المرتب يُرفض typed
    /// ولا يُكتب. جلب القائمة خادمي بوابته خدمتنا.
    pub fn on_rewards_hash_prefixes_local_update(
        &mut self,
        prefixes: &[u8],
        prefix_size: usize,
    ) -> Wave7Gate {
        if prefix_size == 0 || !prefixes.len().is_multiple_of(prefix_size) {
            return Wave7Gate::InvalidInput;
        }
        let mut iterator = HashPrefixIterator::new(prefixes, 0, prefix_size);
        let count = prefixes.len() / prefix_size;
        for index in 0..count {
            debug_assert_eq!(iterator.prefix_size(), prefix_size);
            if index > 0 && iterator.prefix_at(index - 1) > iterator.current() {
                return Wave7Gate::InvalidInput;
            }
            if index + 1 < count {
                let next = iterator + 1;
                debug_assert!(next > iterator && next - iterator == 1);
                debug_assert_eq!(next.offset(-1), iterator.current());
                iterator.advance(1);
                debug_assert_eq!(iterator.index(), index + 1);
            }
        }
        // تجوال المكرِّر نفسه يعدّ البادئات كلها.
        debug_assert_eq!(
            HashPrefixIterator::new(prefixes, 0, prefix_size).count(),
            count
        );
        match &mut self.rewards_hash_store {
            Some(store) => {
                if store.update_prefixes(prefixes, prefix_size) {
                    // الملف كُتب؛ الفحص التالي يفتحه كسولًا
                    // كما `ContainsPrefix` في الأصل.
                    self.rewards_hash_store_open = true;
                    Wave7Gate::NeedsOwnService
                } else {
                    Wave7Gate::LocalFileUnavailable
                }
            }
            None => Wave7Gate::LocalFileUnavailable,
        }
    }

    /// فحص ناشر في مخزن البادئات المحلي عند التنقل إليه.
    /// ملف غائب/غير مفتوح = `LocalFileUnavailable` صريحة
    /// (موجة 17ب)، لا نتيجة «غير موجود» من مخزن فارغ.
    pub fn on_rewards_hash_prefix_check(&mut self, publisher_id: &str) -> (bool, Wave7Gate) {
        self.rewards_checks += 1;
        match &mut self.rewards_hash_store {
            Some(store) if self.rewards_hash_store_open => (
                store.contains_prefix(publisher_id.as_bytes()),
                Wave7Gate::NeedsOwnService,
            ),
            _ => (false, Wave7Gate::LocalFileUnavailable),
        }
    }

    /// إغلاق بروفايل Rewards عند إغلاق المضيف (موجة
    /// 17ب): مخزن البادئات يُغلق ويُنسى مساره، فإعادة
    /// الفتح تبنيه من ملف البروفايل من جديد كما خدمة
    /// الأصل التي تُهدم مع البروفايل. يرجع هل كان
    /// مفتوحًا فعلًا.
    pub fn on_rewards_profile_closed(&mut self) -> bool {
        let was_open = self.rewards_hash_store_open;
        if let Some(store) = &mut self.rewards_hash_store {
            store.close();
        }
        self.rewards_hash_store = None;
        self.rewards_hash_store_open = false;
        was_open
    }

    /// حدث فتح البروفايل لNews: تسجيل prefs وقياسها،
    /// ترحيل اشتراكات قديمة، مفتاح منطقة سطر الأوامر،
    /// وافتراضيات features/بارامترات الترتيب. جلب
    /// الناشرين/الخلاصات خادمي بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_news_profile_opened(
        &mut self,
        language: &str,
        country: &str,
        is_android: bool,
        switch_args: &[String],
        opted_in: bool,
        show_today: bool,
        disabled_by_policy_managed: bool,
        disabled_by_policy: bool,
        mut sources: news_pref_names::PrefDict,
        mut channels: news_pref_names::PrefDict,
        mut direct_feeds: news_pref_names::PrefDict,
        changed_at: &str,
    ) -> NewsProfileOutcome {
        self.news_opens += 1;
        let default_enabled_locale = is_user_in_default_enabled_locale(language, country);
        let mut registered_pref_names: Vec<&'static str> =
            news_pref_names::register_profile_prefs(default_enabled_locale)
                .into_iter()
                .map(|registration| match registration {
                    news_pref_names::PrefRegistration::Boolean { name, .. } => name,
                    news_pref_names::PrefRegistration::Dictionary { name } => name,
                })
                .collect();
        // ثوابت pref_names كلها حاضرة لقرارات السطح.
        registered_pref_names.extend([
            news_pref_names::BRAVE_NEWS_INTRO_DISMISSED,
            news_pref_names::BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE,
            news_pref_names::BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE,
            news_pref_names::BRAVE_NEWS_KEY_CHANGED_AT,
            news_pref_names::BRAVE_NEWS_SOURCES_KEY_ENABLED,
            news_pref_names::BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED,
        ]);
        let metrics_registrations = register_profile_news_metrics_prefs()
            .into_iter()
            .map(|registration| match registration {
                NewsMetricsRegistration::List { name } => name,
                NewsMetricsRegistration::Boolean { name, .. } => name,
                NewsMetricsRegistration::FeatureUsage {
                    first_session_time, ..
                } => first_session_time,
            })
            .count()
            + register_profile_news_metrics_prefs_for_migration().len();
        let migration = news_pref_names::migrate_profile_prefs(
            &mut sources,
            &mut channels,
            &mut direct_feeds,
            &news_pref_names::PrefValue::Other(changed_at.to_string()),
        );
        self.news_sources = sources;
        self.news_channels = channels;
        self.news_direct_feeds = direct_feeds;
        self.news_opted_in = opted_in;
        self.news_show_today = show_today;
        self.news_disabled_by_policy_managed = disabled_by_policy_managed;
        self.news_disabled_by_policy = disabled_by_policy;
        let switch_prefix = format!("--{BRAVE_NEWS_REGION_SWITCH}=");
        let bare_prefix = format!("{BRAVE_NEWS_REGION_SWITCH}=");
        self.news_region_override = switch_args.iter().find_map(|arg| {
            arg.strip_prefix(&switch_prefix)
                .or_else(|| arg.strip_prefix(&bare_prefix))
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        });
        let enabled = news_pref_names::is_enabled(
            disabled_by_policy_managed,
            disabled_by_policy,
            show_today,
            opted_in,
        );
        NewsProfileOutcome {
            default_enabled_locale,
            enabled,
            registered_pref_names,
            metrics_registrations,
            obsolete_metrics_pref_to_clear: obsolete_profile_news_metrics_pref_to_clear(),
            region_switch: BRAVE_NEWS_REGION_SWITCH,
            region_override: self.news_region_override.clone(),
            migration,
            card_peek_feature: news_features::BRAVE_NEWS_CARD_PEEK_FEATURE_NAME,
            card_peek_enabled_by_default:
                news_features::BRAVE_NEWS_CARD_PEEK_FEATURE_ENABLED_BY_DEFAULT,
            sidebar_enabled_by_default:
                news_features::BRAVE_NEWS_SIDEBAR_FEATURE_ENABLED_BY_DEFAULT,
            new_user_opt_in_enabled_by_default:
                news_features::BRAVE_NEWS_NEW_USER_OPT_IN_FEATURE_ENABLED_BY_DEFAULT,
            sync_enabled_by_default:
                news_features::BRAVE_SYNC_BRAVE_NEWS_FEATURE_ENABLED_BY_DEFAULT,
            feed_update_enabled_by_default:
                news_features::brave_news_feed_update_enabled_by_default(is_android),
            ranking_params: vec![
                (
                    news_features::BRAVE_NEWS_MIN_BLOCK_CARDS_PARAM,
                    news_features::BRAVE_NEWS_MIN_BLOCK_CARDS_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_MAX_BLOCK_CARDS_PARAM,
                    news_features::BRAVE_NEWS_MAX_BLOCK_CARDS_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_POP_SCORE_HALF_LIFE_PARAM,
                    news_features::BRAVE_NEWS_POP_SCORE_HALF_LIFE_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_POP_SCORE_MIN_PARAM,
                    news_features::BRAVE_NEWS_POP_SCORE_MIN_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_PARAM,
                    news_features::BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_PARAM,
                    news_features::BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_DEFAULT.to_string(),
                ),
                (
                    news_features::BRAVE_NEWS_SOURCE_VISITS_MIN_PARAM,
                    news_features::BRAVE_NEWS_SOURCE_VISITS_MIN_DEFAULT.to_string(),
                ),
            ],
            gate: if enabled {
                Wave7Gate::NeedsOwnService
            } else {
                Wave7Gate::DisabledByDecision
            },
        }
    }

    pub fn news_enabled(&self) -> bool {
        news_pref_names::is_enabled(
            self.news_disabled_by_policy_managed,
            self.news_disabled_by_policy,
            self.news_show_today,
            self.news_opted_in,
        )
    }
    pub fn news_region_override(&self) -> Option<&str> {
        self.news_region_override.as_deref()
    }
    pub fn news_subscription_dicts(
        &self,
    ) -> (
        &news_pref_names::PrefDict,
        &news_pref_names::PrefDict,
        &news_pref_names::PrefDict,
    ) {
        (
            &self.news_sources,
            &self.news_channels,
            &self.news_direct_feeds,
        )
    }

    /// حدث تحديث اشتراكات News (اشتراك/إلغاء محلي):
    /// لقطة جديدة وفروقها عن السابقة لإشعار الواجهة.
    pub fn on_news_subscriptions_updated(
        &mut self,
        snapshot: SubscriptionsSnapshot,
    ) -> NewsSubscriptionsOutcome {
        let previous = self.news_snapshot.take().unwrap_or_default();
        let outcome = NewsSubscriptionsOutcome {
            publishers_diff: snapshot.diff_publishers(&previous),
            channels_diff: snapshot.diff_channels(&previous),
            channel_locales: snapshot.get_channel_locales(),
            all_channels: snapshot.get_channels_from_all_locales(),
            enabled_publishers: snapshot.enabled_publishers().len(),
            disabled_publishers: snapshot.disabled_publishers().len(),
            direct_feed_titles: snapshot
                .direct_feeds()
                .iter()
                .map(|feed| feed.title.clone())
                .collect(),
            gate: if self.news_enabled() {
                Wave7Gate::NeedsOwnService
            } else {
                Wave7Gate::DisabledByDecision
            },
        };
        debug_assert_eq!(snapshot.channels().len(), outcome.channel_locales.len());
        self.news_snapshot = Some(snapshot);
        outcome
    }

    /// اشتراك قناة في locale من اللقطة الحالية.
    pub fn news_channel_subscribed(&self, locale: &str, channel: &str) -> bool {
        self.news_snapshot.as_ref().is_some_and(|snapshot| {
            snapshot.get_channel_subscribed(locale, channel)
                && snapshot
                    .get_channel_locales_for_channel(channel)
                    .iter()
                    .any(|candidate| candidate == locale)
        })
    }

    /// حدث بناء خلاصة تبويب جديد من مقالات محلية سلّمها
    /// المضيف: اختيار أول/عجلة/عشوائي وحجم كتلة طبيعي
    /// بـfeed_sampling؛ العشوائية قيمة حد ربط واحدة
    /// محصورة [0,1). معطلة بقرار News = لا اختيار.
    pub fn on_news_feed_pick(
        &mut self,
        articles: Vec<ArticleInfo<String>>,
        rand_value: f64,
    ) -> NewsFeedPickOutcome {
        let rand = rand_value.clamp(0.0, 0.999_999);
        if !self.news_enabled() || articles.is_empty() {
            return NewsFeedPickOutcome {
                first_index: None,
                roulette_index: None,
                random_pick: None,
                normal_block_size: news_features::BRAVE_NEWS_MIN_BLOCK_CARDS_DEFAULT,
                gate: if articles.is_empty() {
                    Wave7Gate::InvalidInput
                } else {
                    Wave7Gate::DisabledByDecision
                },
            };
        }
        let titles: Vec<String> = articles.iter().map(|(title, _)| title.clone()).collect();
        let mut rand_int = |max: usize| ((rand * (max as f64 + 1.0)) as usize).min(max);
        let random_pick = pick_random(&titles, &mut rand_int);
        let mut rand_double = || rand;
        let roulette_index = pick_roulette(&articles, &mut rand_double);
        // Box-Muller بقيمتين حتميتين داخل المجال دائمًا.
        let step = Cell::new(0usize);
        let mut normal_rand = || {
            let value = if step.get().is_multiple_of(2) {
                rand.clamp(0.01, 0.99)
            } else {
                0.5
            };
            step.set(step.get() + 1);
            value
        };
        NewsFeedPickOutcome {
            first_index: pick_first_index(&articles),
            roulette_index,
            random_pick: Some(random_pick),
            normal_block_size: get_normal_in_range(
                news_features::BRAVE_NEWS_MIN_BLOCK_CARDS_DEFAULT,
                news_features::BRAVE_NEWS_MAX_BLOCK_CARDS_DEFAULT + 1,
                &mut normal_rand,
            ),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث بطاقة إطلالة تبويب جديد من مقالات/مواضيع محلية
    /// سلّمها المضيف واشتراكات البروفايل الحالية بقرار
    /// `peeking_card` المترجم؛ معطلة بقرار News = لا اختيار.
    pub fn on_news_peeking_card(
        &mut self,
        articles: &[ArticleInfo<PeekingArticle>],
        topics: &[TopicAndArticles],
        now_unix_secs: i64,
        local_hour: u32,
        rand_value: f64,
    ) -> NewsPeekingCardOutcome {
        self.news_opens += 1;
        let top_story_urls = get_top_story_urls(topics);
        if !self.news_enabled() {
            return NewsPeekingCardOutcome {
                picked_index: None,
                top_story_urls: top_story_urls.len(),
                gate: Wave7Gate::DisabledByDecision,
            };
        }
        let subscriptions = self.news_snapshot.clone().unwrap_or_default();
        let rand = rand_value.clamp(0.0, 0.999_999);
        let mut rand_int = |max: usize| ((rand * (max as f64 + 1.0)) as usize).min(max);
        NewsPeekingCardOutcome {
            picked_index: pick_peeking_card(
                &subscriptions,
                &top_story_urls,
                articles,
                now_unix_secs,
                local_hour,
                &mut rand_int,
            ),
            top_story_urls: top_story_urls.len(),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث حساب إشارات ترتيب من ناشرين/مقالات/زيارات سجل
    /// محلية بقرار `signal_calculator` المترجم، بعد نسخ
    /// خريطة الناشرين وتحويلها مرتبة بـ`types` المترجم؛
    /// دفعا الاشتراك افتراضيا `features` المترجمة.
    pub fn on_news_signals(
        &mut self,
        locale: &str,
        article_publisher_ids: &[String],
        publishers: &Publishers<SignalPublisher>,
        channel_names: &[String],
        history_visits: &[(String, String)],
    ) -> NewsSignalsOutcome {
        self.news_opens += 1;
        let cloned = clone_publishers(publishers);
        let mojom_publishers = convert_to_mojom_publishers(&cloned);
        let publisher_keys_sorted = mojom_publishers.keys().cloned().collect();
        if !self.news_enabled() {
            return NewsSignalsOutcome {
                signals: Signals::new(),
                publisher_keys_sorted,
                gate: Wave7Gate::DisabledByDecision,
            };
        }
        let subscriptions = self.news_snapshot.clone().unwrap_or_default();
        NewsSignalsOutcome {
            signals: calculate_signals(
                locale,
                &subscriptions,
                article_publisher_ids,
                &mojom_publishers,
                channel_names,
                history_visits,
                news_features::BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_DEFAULT,
                news_features::BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_DEFAULT,
            ),
            publisher_keys_sorted,
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث قرار مساهمة (بقشيش/تلقائي) محليًا بقرار
    /// `contribution_util` المترجم: نوع تقرير ومعالج
    /// وكفاية رصيد بعد قصّ جزئي وعدد أصوات.
    pub fn on_rewards_contribution_decision(
        &mut self,
        rewards_type: RewardsType,
        wallet_type: &str,
        amount: f64,
        partial: bool,
        balance: f64,
    ) -> RewardsContributionOutcome {
        self.rewards_checks += 1;
        let mut adjusted_amount = amount;
        let enough_funds = have_enough_funds_to_contribute(&mut adjusted_amount, partial, balance);
        RewardsContributionOutcome {
            report_type: get_report_type_from_rewards_type(rewards_type),
            processor: get_processor(wallet_type),
            next_processor: get_next_processor(wallet_type),
            enough_funds,
            adjusted_amount,
            votes: get_votes_from_amount(adjusted_amount),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث تجهيز أمر قاعدة Rewards من سجل محلي: روابط
    /// بأنواع الحقول وقراءات أعمدة وتحويلات تعدادات محفوظة
    /// بقرار `database_util` المترجم. فهرس عمود يساوي حجم
    /// السجل لا يُمرَّر هنا (يرمي في الأصل)؛ القراءات من
    /// أول حقل مناسب أو افتراضي النوع.
    pub fn on_rewards_database_local(
        &mut self,
        publisher_ids: &[String],
        record: &DbRecord,
        response_status: Option<DbCommandResponseStatus>,
    ) -> RewardsDatabaseOutcome {
        self.rewards_checks += 1;
        let mut command = DbCommand::default();
        for (index, field) in record.fields.iter().enumerate() {
            let index = index as i32;
            match field {
                DbValue::IntValue(value) => bind_int(Some(&mut command), index, *value),
                DbValue::Int64Value(value) => bind_int64(Some(&mut command), index, *value),
                DbValue::DoubleValue(value) => bind_double(Some(&mut command), index, *value),
                DbValue::BoolValue(value) => bind_bool(Some(&mut command), index, *value),
                DbValue::StringValue(value) => bind_string(Some(&mut command), index, value),
                DbValue::NullValue(_) => bind_null(Some(&mut command), index),
            }
        }
        // رابط فارغ لا يفعل شيئًا كما الأصل.
        bind_int(None, 0, 0);
        let first_int = get_int_column(Some(record), 0);
        let mut result = RewardsResult::Failed;
        let response = response_status.map(|status| DbCommandResponse { status });
        on_result_callback(|value| result = value, response.as_ref());
        RewardsDatabaseOutcome {
            current_version: get_current_version(),
            compatible_version: get_compatible_version(),
            batch_limit: BATCH_LIMIT,
            bindings: command.bindings.len(),
            publisher_ids_in_case: generate_string_in_case(publisher_ids),
            first_int,
            first_int64: get_int64_column(Some(record), 1),
            first_double: get_double_column(Some(record), 2),
            first_bool: get_bool_column(Some(record), 3),
            first_string: get_string_column(Some(record), 4),
            publisher_status: publisher_status_from_int(first_int),
            publisher_exclude: publisher_exclude_from_int(first_int),
            rewards_type: rewards_type_from_int(first_int),
            contribution_step: contribution_step_from_int(first_int),
            contribution_processor: contribution_processor_from_int(first_int),
            creds_batch_type: creds_batch_type_from_int(first_int),
            creds_batch_status: creds_batch_status_from_int(first_int),
            sku_order_status: sku_order_status_from_int(first_int),
            sku_order_item_type: sku_order_item_type_from_int(first_int),
            sku_transaction_status: sku_transaction_status_from_int(first_int),
            sku_transaction_type: sku_transaction_type_from_int(first_int),
            result,
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث جدولة Rewards: شهر نشاط وسنة وطابع وتأخيران
    /// عشوائيان (عادي وبتراجع) بقرار `time_util` المترجم؛
    /// `randomized_seconds` نتيجة حد العشوائية عند المضيف.
    #[allow(clippy::too_many_arguments)]
    pub fn on_rewards_schedule(
        &mut self,
        now_local: LocalExploded,
        now_unix_seconds_f: f64,
        delay: Duration,
        max_delay: Duration,
        backoff_count: i32,
        randomized_seconds: u64,
    ) -> RewardsScheduleOutcome {
        self.rewards_checks += 1;
        let geometric = |_: f64| randomized_seconds;
        RewardsScheduleOutcome {
            month: get_current_month(now_local),
            year: get_current_year(now_local),
            timestamp: get_current_time_stamp(now_unix_seconds_f),
            randomized_delay_secs: get_randomized_delay(delay, &geometric).as_secs(),
            backoff_delay_secs: get_randomized_delay_with_backoff(
                delay,
                max_delay,
                backoff_count,
                &geometric,
            )
            .as_secs(),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث توليد محقِّق/تحدي PKCE محليًا بقرار
    /// `random_util` المترجم؛ `random_bytes` من حد مضيف
    /// آمن ولا تُحفظ ولا تُرسل هنا.
    pub fn on_rewards_pkce(&mut self, random_bytes: [u8; 32]) -> RewardsPkceOutcome {
        self.rewards_checks += 1;
        let rand_bytes = |bytes: &mut [u8]| bytes.copy_from_slice(&random_bytes);
        let code_verifier = generate_pkce_code_verifier(&rand_bytes);
        RewardsPkceOutcome {
            random_hex: generate_random_hex_string(&rand_bytes),
            code_challenge: generate_pkce_code_challenge(&code_verifier),
            code_verifier,
            gate: Wave7Gate::NeedsOwnService,
        }
    }
}

impl ProfileWave7 {
    /// حدث توليد خلاصة News (موجة 11ب): وزن واختيار
    /// بقرار `feed_generation_info` عبر مستهلك الموجة؛
    /// جلب الخلاصة خادمي بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_news_feed_generation(
        &mut self,
        subscriptions: SubscriptionsSnapshot,
        locale: &str,
        feed_items: onyx_rust_news::feed_generation_info::FeedItems,
        publishers: onyx_rust_news::feed_generation_info::FeedPublishers,
        signals: Signals,
        suggested_publisher_ids: Vec<String>,
        topics: Vec<TopicAndArticles>,
        now_unix_secs: i64,
    ) -> crate::profile_wave11b::NewsFeedGenerationOutcome {
        self.news_opens += 1;
        self.wave11b.on_news_feed_generation(
            subscriptions,
            locale,
            feed_items,
            publishers,
            signals,
            suggested_publisher_ids,
            topics,
            now_unix_secs,
        )
    }

    /// حدث مستند HTML من تنقّل (موجة 11ب): روابط
    /// خلاصاته بقرار `html_parsing` محليًا.
    pub fn on_news_html_document(
        &mut self,
        converted_html_body: Option<&str>,
        html_url: &str,
    ) -> Vec<String> {
        self.wave11b
            .on_news_html_document(converted_html_body, html_url)
    }
}
