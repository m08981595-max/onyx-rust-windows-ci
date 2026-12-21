//! ProfileSearch — خدمة بحث بروفايل واحد عندنا: تصل
//! جزر `brave_search_pref_names` و`google_official`
//! و`omnibox_buildflags` من `crates/search` بحالة بروفايل
//! وأحداث ونتائج typed، على نمط بقية `profile_*`.
//!
//! حدود صريحة: الافتراضي بحثنا المحلي (لا وجهة Brave ولا
//! Google افتراضيًا)؛ Google تنقّلًا باختيار المستخدم
//! الصريح بعد إفصاح الموافقة أو بكلمته `:g` لهذا البحث
//! بعينه فقط، وبرمجيًا عبر Custom Search الرسمي لعميل
//! حالي مُقِرّ وبمفتاحه هو وسقف يومي، كما قررت جزيرة
//! `google_official`. لا اقتراحات أثناء الكتابة إطلاقًا
//! (`GOOGLE_SUGGESTIONS_URL` ثابت `None`) مهما كان علم
//! فحص الاستعلام الصارم لمنصة البناء، ولا كشط نتائج ولا
//! مفاتيح Brave/Chromium. نصوص الاستعلام لا تُحفظ في
//! الحالة ولا في سجل الأحداث؛ عدّادات فقط.

use onyx_rust_search::brave_search_pref_names::{
    k_fetch_from_native, K_BACKUP_RESULTS_DAILY_REQUEST_COUNT,
    K_BACKUP_RESULTS_DAILY_REQUEST_WINDOW_START, K_BACKUP_RESULTS_FAILED_QUERY_COUNT,
    K_BACKUP_RESULTS_FAILURES_STORAGE, K_BACKUP_RESULTS_LAST_QUERY_TIME,
    K_BACKUP_RESULTS_LAST_REPORT_TIME, K_BACKUP_RESULTS_LAST_VIEW_HEIGHT,
    K_BACKUP_RESULTS_LAST_VIEW_WIDTH, K_BACKUP_RESULTS_LAST_WINDOW_HEIGHT,
    K_BACKUP_RESULTS_LAST_WINDOW_WIDTH, K_BACKUP_RESULTS_LAST_WINDOW_X,
    K_BACKUP_RESULTS_LAST_WINDOW_Y, K_BACKUP_RESULTS_TOTAL_QUERY_COUNT, K_DAILY_ASKED,
    K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN, K_NEW_TAB_V1_SOURCE_SUFFIX, K_TOTAL_ASKED,
};
use onyx_rust_search::google_official::{
    estimated_daily_cost_cents, google_navigation_url, is_official_custom_search_endpoint,
    DefaultSearchChoice, GoogleCustomSearchConfig, PreparedCustomSearchRequest, SearchApiKey,
    SearchBlocked, CONSENT_DISCLOSURE_AR, CUSTOM_SEARCH_DISCONTINUATION_DATE,
    CUSTOM_SEARCH_FREE_QUERIES_PER_DAY, CUSTOM_SEARCH_MAX_QUERIES_PER_DAY,
    CUSTOM_SEARCH_MAX_RESULTS_PER_QUERY, CUSTOM_SEARCH_MAX_RESULTS_PER_REQUEST,
    CUSTOM_SEARCH_USD_PER_1000_QUERIES, GOOGLE_CUSTOM_SEARCH_ENDPOINT, GOOGLE_SEARCH_KEYWORD,
    GOOGLE_SEARCH_NAVIGATION_TEMPLATE, GOOGLE_SUGGESTIONS_URL,
};
use onyx_rust_search::omnibox_buildflags::{
    enable_strict_query_check_for_search_suggestions, Platform,
};

/// مدخلات حد الربط عند إنشاء خدمة بحث البروفايل: منصة
/// البناء كما يعرفها المضيف (لعلم فحص الاستعلام الصارم
/// وشرط Android في أسماء الـprefs)، بلا قيم مخترعة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileSearchConfig {
    pub platform: Platform,
    pub is_android: bool,
    /// هل فُعّل مصدر بحث NTP ‏`newtab_v1` عند أول تشغيل
    /// (`K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN`).
    pub new_tab_v1_source_enabled_at_first_run: bool,
}

impl Default for ProfileSearchConfig {
    fn default() -> Self {
        Self {
            platform: Platform::Linux,
            is_android: false,
            new_tab_v1_source_enabled_at_first_run: false,
        }
    }
}

/// قيمة pref بحث محلية typed في لقطة التسجيل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchPrefValue {
    Bool(bool),
    Int(i64),
    Text(String),
    /// ثابت غير موجود على هذه المنصة في الأصل
    /// (`kFetchFromNative` خارج Android).
    AbsentOnPlatform,
}

/// سطر واحد في لقطة prefs البحث بالاسم الحرفي من الجزيرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPrefEntry {
    pub name: &'static str,
    pub value: SearchPrefValue,
}

/// هندسة نافذة/عرض النتائج الاحتياطية كما تحملها prefs
/// الجزيرة؛ حالة محلية فقط، لا طلب نتائج احتياطية عندنا
/// (خدمتها خادمية بلا مقابل بعد).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BackupResultsGeometry {
    pub last_view_width: i64,
    pub last_view_height: i64,
    pub last_window_x: i64,
    pub last_window_y: i64,
    pub last_window_width: i64,
    pub last_window_height: i64,
}

/// حدث بروفايل تستقبله الخدمة. لا حدث يحمل نص استعلام
/// ليُحفظ؛ البحث نفسه نداء مباشر بنتيجة typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileSearchEvent {
    /// جعل Google الافتراضي باختيار صريح؛ يتطلب إقرار
    /// قراءة إفصاح الموافقة (`CONSENT_DISCLOSURE_AR`).
    ChooseGoogleAsDefault { disclosure_acknowledged: bool },
    /// العودة للافتراضي المحلي وسحب موافقة Google
    /// البرمجية ومسح مفتاح المستخدم من الحالة.
    RevokeGoogleConsent,
    /// ضبط لاحقة مصدر `newtab_v1` (`"b"` أو `"c"` كما
    /// في تعليق الأصل).
    SetNewTabV1SourceSuffix { suffix: String },
    /// تسجيل بحث سُئل في يوم `day` (رقم يوم من المضيف)؛
    /// عدّادان فقط بلا نص.
    RecordSearchAsked { day: u64 },
    /// تحديث هندسة نافذة النتائج الاحتياطية محليًا.
    UpdateBackupResultsGeometry { geometry: BackupResultsGeometry },
    /// نتيجة محاولة نتائج احتياطية محلية العدّ فقط؛
    /// لا جلب فعلي هنا.
    RecordBackupResultsAttempt {
        day: u64,
        succeeded: bool,
        at_unix_secs: u64,
    },
    /// إغلاق البروفايل؛ بعده تُرفض الأحداث والبحث.
    ProfileClosed,
}

/// أخطاء الخدمة typed — فشل مغلق بلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileSearchError {
    /// اختيار Google افتراضيًا قبل إقرار الإفصاح.
    ConsentDisclosureNotAcknowledged,
    /// لاحقة مصدر غير `"b"`/`"c"`.
    InvalidNewTabV1SourceSuffix,
    /// هندسة بأبعاد غير موجبة.
    InvalidBackupResultsGeometry,
    /// مفتاح API بصيغة مرفوضة من جزيرة Google الرسمي.
    InvalidApiKey,
    /// سقف يومي فوق الحد المطلق الرسمي.
    InvalidDailyBudget,
    /// منع من بوابات جزيرة Google الرسمي كما هو.
    GoogleBlocked(SearchBlocked),
    /// البروفايل مغلق.
    ProfileClosed,
}

impl From<SearchBlocked> for ProfileSearchError {
    fn from(blocked: SearchBlocked) -> Self {
        ProfileSearchError::GoogleBlocked(blocked)
    }
}

/// نتيجة حدث ناجح typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileSearchOutcome {
    GoogleChosenAsDefault,
    GoogleConsentRevoked,
    NewTabV1SourceSuffixChanged {
        suffix: String,
    },
    SearchAskedRecorded {
        daily_asked: u64,
        total_asked: u64,
    },
    BackupResultsGeometryUpdated,
    BackupResultsAttemptRecorded {
        daily_request_count: u64,
        total_query_count: u64,
        failed_query_count: u64,
    },
    Closed,
}

/// وجهة بحث تنقّلي محسومة: محلي عندنا افتراضيًا، أو
/// Google باختيار/كلمة صريحة. الاستعلام يمر في النتيجة
/// للمضيف فقط ولا يُحفظ في الحالة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchNavigation {
    /// بحثنا المحلي؛ المضيف يعرضه في صفحة داخلية.
    Local { query: String },
    /// رابط تنقّل Google كما بنته الجزيرة الرسمية.
    Google { url: String, via_keyword: bool },
}

/// قرار اقتراحات الكتابة: لا اقتراحات أبدًا، مع علم فحص
/// الاستعلام الصارم لمنصة البناء كما هو للشفافية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuggestionsDecision {
    /// دائمًا `None` من ثابت الجزيرة.
    pub suggestions_url: Option<&'static str>,
    pub strict_query_check_enabled: bool,
}

/// حدود Custom Search الرسمية كما في الجزيرة، للعرض في
/// الإعدادات قبل أي موافقة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomSearchLimits {
    pub endpoint: &'static str,
    pub endpoint_is_official: bool,
    pub free_queries_per_day: u64,
    pub usd_per_1000_queries: u64,
    pub max_queries_per_day: u64,
    pub max_results_per_request: u32,
    pub max_results_per_query: u32,
    pub discontinuation_date: &'static str,
}

/// لقطة حالة الخدمة كما يقرأها المضيف/الإعدادات، بلا
/// مفتاح API وبلا نصوص استعلام.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSearchSnapshot {
    pub default_choice: DefaultSearchChoice,
    pub google_keyword: &'static str,
    pub google_navigation_template: &'static str,
    pub suggestions: SuggestionsDecision,
    pub daily_asked: u64,
    pub total_asked: u64,
    pub new_tab_v1_source_enabled_at_first_run: bool,
    pub new_tab_v1_source_suffix: String,
    pub custom_search_consent: bool,
    pub custom_search_attested_existing_customer: bool,
    pub custom_search_has_user_key: bool,
    pub custom_search_daily_budget: u64,
    pub custom_search_queries_used_today: u64,
    pub custom_search_estimated_cost_cents_today: u64,
}

/// خدمة بحث بروفايل واحد: حالة محلية وأحداث ونتائج
/// typed، وGoogle ببوابات الجزيرة الرسمية فقط.
#[derive(Debug)]
pub struct ProfileSearch {
    config: ProfileSearchConfig,
    closed: bool,
    default_choice: DefaultSearchChoice,
    custom_search: GoogleCustomSearchConfig,
    custom_search_day: Option<u64>,
    daily_asked: u64,
    total_asked: u64,
    asked_day: Option<u64>,
    new_tab_v1_source_suffix: String,
    backup_geometry: BackupResultsGeometry,
    backup_daily_request_count: u64,
    backup_daily_window_start_day: Option<u64>,
    backup_total_query_count: u64,
    backup_failed_query_count: u64,
    backup_last_report_time: u64,
    backup_last_query_time: u64,
    backup_failures_storage: String,
    events: Vec<ProfileSearchEvent>,
}

impl Default for ProfileSearch {
    fn default() -> Self {
        Self::new(ProfileSearchConfig::default())
    }
}

impl ProfileSearch {
    pub fn new(config: ProfileSearchConfig) -> Self {
        Self {
            config,
            closed: false,
            // الافتراضي ليس Google أبدًا بلا اختيار صريح.
            default_choice: DefaultSearchChoice::default(),
            custom_search: GoogleCustomSearchConfig::default(),
            custom_search_day: None,
            daily_asked: 0,
            total_asked: 0,
            asked_day: None,
            new_tab_v1_source_suffix: if config.new_tab_v1_source_enabled_at_first_run {
                "c".to_string()
            } else {
                "b".to_string()
            },
            backup_geometry: BackupResultsGeometry::default(),
            backup_daily_request_count: 0,
            backup_daily_window_start_day: None,
            backup_total_query_count: 0,
            backup_failed_query_count: 0,
            backup_last_report_time: 0,
            backup_last_query_time: 0,
            backup_failures_storage: String::new(),
            events: Vec::new(),
        }
    }

    /// إفصاح الموافقة الحرفي من الجزيرة، يُعرض قبل جعل
    /// Google افتراضيًا أو تفعيل أي مسار برمجي.
    pub fn consent_disclosure() -> &'static str {
        CONSENT_DISCLOSURE_AR
    }

    pub fn custom_search_limits() -> CustomSearchLimits {
        CustomSearchLimits {
            endpoint: GOOGLE_CUSTOM_SEARCH_ENDPOINT,
            endpoint_is_official: is_official_custom_search_endpoint(GOOGLE_CUSTOM_SEARCH_ENDPOINT),
            free_queries_per_day: CUSTOM_SEARCH_FREE_QUERIES_PER_DAY,
            usd_per_1000_queries: CUSTOM_SEARCH_USD_PER_1000_QUERIES,
            max_queries_per_day: CUSTOM_SEARCH_MAX_QUERIES_PER_DAY,
            max_results_per_request: CUSTOM_SEARCH_MAX_RESULTS_PER_REQUEST,
            max_results_per_query: CUSTOM_SEARCH_MAX_RESULTS_PER_QUERY,
            discontinuation_date: CUSTOM_SEARCH_DISCONTINUATION_DATE,
        }
    }

    /// لا اقتراحات أثناء الكتابة على أي منصة؛ علم الفحص
    /// الصارم يُقرأ من جزيرة buildflags للشفافية فقط.
    pub fn suggestions_decision(&self) -> SuggestionsDecision {
        SuggestionsDecision {
            suggestions_url: GOOGLE_SUGGESTIONS_URL,
            strict_query_check_enabled: enable_strict_query_check_for_search_suggestions(
                self.config.platform,
            ),
        }
    }

    pub fn snapshot(&self) -> ProfileSearchSnapshot {
        ProfileSearchSnapshot {
            default_choice: self.default_choice,
            google_keyword: GOOGLE_SEARCH_KEYWORD,
            google_navigation_template: GOOGLE_SEARCH_NAVIGATION_TEMPLATE,
            suggestions: self.suggestions_decision(),
            daily_asked: self.daily_asked,
            total_asked: self.total_asked,
            new_tab_v1_source_enabled_at_first_run: self
                .config
                .new_tab_v1_source_enabled_at_first_run,
            new_tab_v1_source_suffix: self.new_tab_v1_source_suffix.clone(),
            custom_search_consent: self.custom_search.explicit_consent,
            custom_search_attested_existing_customer: self.custom_search.attested_existing_customer,
            custom_search_has_user_key: self.custom_search.api_key.is_some(),
            custom_search_daily_budget: self.custom_search.daily_query_budget,
            custom_search_queries_used_today: self.custom_search.queries_used_today,
            custom_search_estimated_cost_cents_today: estimated_daily_cost_cents(
                self.custom_search.queries_used_today,
            ),
        }
    }

    /// لقطة prefs البحث بأسماء الجزيرة الحرفية وترتيبها؛
    /// `kFetchFromNative` غائب خارج Android كما الأصل.
    pub fn pref_entries(&self) -> Vec<SearchPrefEntry> {
        let geometry = self.backup_geometry;
        let mut entries = vec![
            SearchPrefEntry {
                name: K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN,
                value: SearchPrefValue::Bool(self.config.new_tab_v1_source_enabled_at_first_run),
            },
            SearchPrefEntry {
                name: K_NEW_TAB_V1_SOURCE_SUFFIX,
                value: SearchPrefValue::Text(self.new_tab_v1_source_suffix.clone()),
            },
            SearchPrefEntry {
                name: K_DAILY_ASKED,
                value: SearchPrefValue::Int(self.daily_asked as i64),
            },
            SearchPrefEntry {
                name: K_TOTAL_ASKED,
                value: SearchPrefValue::Int(self.total_asked as i64),
            },
        ];
        match k_fetch_from_native(self.config.is_android) {
            Some(name) => entries.push(SearchPrefEntry {
                name,
                value: SearchPrefValue::Bool(false),
            }),
            None => entries.push(SearchPrefEntry {
                // الاسم معروف للتوثيق لكن الثابت غائب على
                // هذه المنصة في الأصل؛ لا يُسجَّل pref.
                name: "brave.brave_search.fetch_se_from_native",
                value: SearchPrefValue::AbsentOnPlatform,
            }),
        }
        entries.extend([
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_DAILY_REQUEST_COUNT,
                value: SearchPrefValue::Int(self.backup_daily_request_count as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_DAILY_REQUEST_WINDOW_START,
                value: SearchPrefValue::Int(self.backup_daily_window_start_day.unwrap_or(0) as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_VIEW_WIDTH,
                value: SearchPrefValue::Int(geometry.last_view_width),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_VIEW_HEIGHT,
                value: SearchPrefValue::Int(geometry.last_view_height),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_WINDOW_X,
                value: SearchPrefValue::Int(geometry.last_window_x),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_WINDOW_Y,
                value: SearchPrefValue::Int(geometry.last_window_y),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_WINDOW_WIDTH,
                value: SearchPrefValue::Int(geometry.last_window_width),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_WINDOW_HEIGHT,
                value: SearchPrefValue::Int(geometry.last_window_height),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_TOTAL_QUERY_COUNT,
                value: SearchPrefValue::Int(self.backup_total_query_count as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_FAILED_QUERY_COUNT,
                value: SearchPrefValue::Int(self.backup_failed_query_count as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_REPORT_TIME,
                value: SearchPrefValue::Int(self.backup_last_report_time as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_LAST_QUERY_TIME,
                value: SearchPrefValue::Int(self.backup_last_query_time as i64),
            },
            SearchPrefEntry {
                name: K_BACKUP_RESULTS_FAILURES_STORAGE,
                value: SearchPrefValue::Text(self.backup_failures_storage.clone()),
            },
        ]);
        entries
    }

    /// حسم وجهة بحث من شريط العنوان: كلمة `:g` في أول
    /// الإدخال اختيار صريح لهذا البحث، وGoogle افتراضي
    /// باختيار سابق، وغير ذلك بحث محلي. اختيار بدائل
    /// Google غير النتائجية يفشل مغلقًا من الجزيرة.
    pub fn resolve_navigation(&self, input: &str) -> Result<SearchNavigation, ProfileSearchError> {
        if self.closed {
            return Err(ProfileSearchError::ProfileClosed);
        }
        let trimmed = input.trim();
        let (used_keyword, query) = match trimmed.strip_prefix(GOOGLE_SEARCH_KEYWORD) {
            Some(rest) if rest.starts_with(char::is_whitespace) => (true, rest.trim()),
            _ => (false, trimmed),
        };
        if query.is_empty() {
            return Err(SearchBlocked::EmptyQuery.into());
        }
        match self.default_choice {
            DefaultSearchChoice::GoogleByExplicitUserChoice => Ok(SearchNavigation::Google {
                url: google_navigation_url(self.default_choice, used_keyword, query)?,
                via_keyword: used_keyword,
            }),
            DefaultSearchChoice::GoogleAgentOrGroundingNotAResultsEngine => {
                // تمرير القرار للجزيرة ليفشل مغلقًا بسببها.
                let _ = google_navigation_url(self.default_choice, used_keyword, query)?;
                unreachable!("google_official rejects non-results engines")
            }
            DefaultSearchChoice::OnyxOrBraveSearch if used_keyword => {
                Ok(SearchNavigation::Google {
                    url: google_navigation_url(self.default_choice, true, query)?,
                    via_keyword: true,
                })
            }
            DefaultSearchChoice::OnyxOrBraveSearch => Ok(SearchNavigation::Local {
                query: query.to_string(),
            }),
        }
    }

    /// إعداد Custom Search الرسمي بمفتاح المستخدم نفسه؛
    /// بلا موافقة وإقرار عميل حالي يبقى مغلقًا عند
    /// التنفيذ من بوابات الجزيرة، والمفتاح لا يُعرض.
    pub fn configure_custom_search(
        &mut self,
        explicit_consent: bool,
        attested_existing_customer: bool,
        api_key: Option<&str>,
        search_engine_id_cx: Option<String>,
        daily_query_budget: u64,
    ) -> Result<(), ProfileSearchError> {
        if self.closed {
            return Err(ProfileSearchError::ProfileClosed);
        }
        if daily_query_budget > CUSTOM_SEARCH_MAX_QUERIES_PER_DAY {
            return Err(ProfileSearchError::InvalidDailyBudget);
        }
        let api_key = match api_key {
            Some(raw) => {
                Some(SearchApiKey::new(raw.to_string()).ok_or(ProfileSearchError::InvalidApiKey)?)
            }
            None => None,
        };
        self.custom_search.explicit_consent = explicit_consent;
        self.custom_search.attested_existing_customer = attested_existing_customer;
        self.custom_search.api_key = api_key;
        self.custom_search.search_engine_id_cx = search_engine_id_cx;
        self.custom_search.daily_query_budget = daily_query_budget;
        Ok(())
    }

    /// تنفيذ بحث برمجي عبر ناقل محقون بعد كل بوابات
    /// الجزيرة؛ عند المنع لا يُستدعى الناقل، وعند النجاح
    /// يُعدّ الاستعلام في سقف اليوم (`day` من المضيف).
    pub fn execute_custom_search<T>(
        &mut self,
        day: u64,
        query: &str,
        num: u32,
        start: u32,
        transport: impl FnOnce(&PreparedCustomSearchRequest) -> T,
    ) -> Result<T, ProfileSearchError> {
        if self.closed {
            return Err(ProfileSearchError::ProfileClosed);
        }
        if self.custom_search_day != Some(day) {
            self.custom_search_day = Some(day);
            self.custom_search.queries_used_today = 0;
        }
        let result = self.custom_search.execute(query, num, start, transport)?;
        self.custom_search.queries_used_today += 1;
        Ok(result)
    }

    /// أحداث ناجحة منذ آخر سحب، بلا نصوص استعلام فيها.
    pub fn drain_events(&mut self) -> Vec<ProfileSearchEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_event(
        &mut self,
        event: ProfileSearchEvent,
    ) -> Result<ProfileSearchOutcome, ProfileSearchError> {
        if self.closed {
            return Err(ProfileSearchError::ProfileClosed);
        }
        let outcome = match &event {
            ProfileSearchEvent::ChooseGoogleAsDefault {
                disclosure_acknowledged,
            } => {
                if !disclosure_acknowledged {
                    return Err(ProfileSearchError::ConsentDisclosureNotAcknowledged);
                }
                self.default_choice = DefaultSearchChoice::GoogleByExplicitUserChoice;
                ProfileSearchOutcome::GoogleChosenAsDefault
            }
            ProfileSearchEvent::RevokeGoogleConsent => {
                self.default_choice = DefaultSearchChoice::default();
                self.custom_search.explicit_consent = false;
                self.custom_search.api_key = None;
                ProfileSearchOutcome::GoogleConsentRevoked
            }
            ProfileSearchEvent::SetNewTabV1SourceSuffix { suffix } => {
                if suffix != "b" && suffix != "c" {
                    return Err(ProfileSearchError::InvalidNewTabV1SourceSuffix);
                }
                self.new_tab_v1_source_suffix = suffix.clone();
                ProfileSearchOutcome::NewTabV1SourceSuffixChanged {
                    suffix: suffix.clone(),
                }
            }
            ProfileSearchEvent::RecordSearchAsked { day } => {
                if self.asked_day != Some(*day) {
                    self.asked_day = Some(*day);
                    self.daily_asked = 0;
                }
                self.daily_asked += 1;
                self.total_asked += 1;
                ProfileSearchOutcome::SearchAskedRecorded {
                    daily_asked: self.daily_asked,
                    total_asked: self.total_asked,
                }
            }
            ProfileSearchEvent::UpdateBackupResultsGeometry { geometry } => {
                if geometry.last_view_width < 0
                    || geometry.last_view_height < 0
                    || geometry.last_window_width < 0
                    || geometry.last_window_height < 0
                {
                    return Err(ProfileSearchError::InvalidBackupResultsGeometry);
                }
                self.backup_geometry = *geometry;
                ProfileSearchOutcome::BackupResultsGeometryUpdated
            }
            ProfileSearchEvent::RecordBackupResultsAttempt {
                day,
                succeeded,
                at_unix_secs,
            } => {
                if self.backup_daily_window_start_day != Some(*day) {
                    self.backup_daily_window_start_day = Some(*day);
                    self.backup_daily_request_count = 0;
                }
                self.backup_daily_request_count += 1;
                self.backup_total_query_count += 1;
                if !succeeded {
                    self.backup_failed_query_count += 1;
                }
                self.backup_last_query_time = *at_unix_secs;
                self.backup_last_report_time = *at_unix_secs;
                ProfileSearchOutcome::BackupResultsAttemptRecorded {
                    daily_request_count: self.backup_daily_request_count,
                    total_query_count: self.backup_total_query_count,
                    failed_query_count: self.backup_failed_query_count,
                }
            }
            ProfileSearchEvent::ProfileClosed => {
                self.closed = true;
                ProfileSearchOutcome::Closed
            }
        };
        self.events.push(event);
        Ok(outcome)
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileSearch {
    const SECTION: &'static str = "search";

    fn export_persisted_state(&self) -> serde_json::Value {
        // اختيار المحرك والموافقات والعدّادات والهندسة؛
        // مفتاح API للمستخدم ومعرّف محركه (cx) سرّان
        // لا يُحفظان على القرص أبدًا (ذاكريان حتى مخزن
        // مشفّر)، ونصوص الاستعلام لا تُحفظ أصلًا.
        serde_json::json!({
            "default_choice": match self.default_choice {
                DefaultSearchChoice::OnyxOrBraveSearch => "local",
                DefaultSearchChoice::GoogleByExplicitUserChoice => "google",
                DefaultSearchChoice::GoogleAgentOrGroundingNotAResultsEngine => "google_agent",
            },
            "custom_search_consent": self.custom_search.explicit_consent,
            "custom_search_attested_existing_customer":
                self.custom_search.attested_existing_customer,
            "custom_search_daily_budget": self.custom_search.daily_query_budget,
            "custom_search_queries_used_today": self.custom_search.queries_used_today,
            "custom_search_day": self.custom_search_day,
            "daily_asked": self.daily_asked,
            "total_asked": self.total_asked,
            "asked_day": self.asked_day,
            "new_tab_v1_source_suffix": self.new_tab_v1_source_suffix,
            "backup_geometry": {
                "last_view_width": self.backup_geometry.last_view_width,
                "last_view_height": self.backup_geometry.last_view_height,
                "last_window_x": self.backup_geometry.last_window_x,
                "last_window_y": self.backup_geometry.last_window_y,
                "last_window_width": self.backup_geometry.last_window_width,
                "last_window_height": self.backup_geometry.last_window_height,
            },
            "backup_daily_request_count": self.backup_daily_request_count,
            "backup_daily_window_start_day": self.backup_daily_window_start_day,
            "backup_total_query_count": self.backup_total_query_count,
            "backup_failed_query_count": self.backup_failed_query_count,
            "backup_last_report_time": self.backup_last_report_time,
            "backup_last_query_time": self.backup_last_query_time,
            "backup_failures_storage": self.backup_failures_storage,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_i64, state_object, state_str, state_u64};
        let mut applied = 0;
        if let Some(choice) = state_str(state, "default_choice") {
            self.default_choice = match choice {
                "google" => DefaultSearchChoice::GoogleByExplicitUserChoice,
                "google_agent" => DefaultSearchChoice::GoogleAgentOrGroundingNotAResultsEngine,
                _ => DefaultSearchChoice::OnyxOrBraveSearch,
            };
            applied += 1;
        }
        if let Some(value) = state_bool(state, "custom_search_consent") {
            self.custom_search.explicit_consent = value;
            applied += 1;
        }
        if let Some(value) = state_bool(state, "custom_search_attested_existing_customer") {
            self.custom_search.attested_existing_customer = value;
            applied += 1;
        }
        if let Some(value) = state_u64(state, "custom_search_daily_budget") {
            self.custom_search.daily_query_budget = value;
            applied += 1;
        }
        if let Some(value) = state_u64(state, "custom_search_queries_used_today") {
            self.custom_search.queries_used_today = value;
            applied += 1;
        }
        if state.get("custom_search_day").is_some() {
            self.custom_search_day = state_u64(state, "custom_search_day");
            applied += 1;
        }
        if let Some(value) = state_u64(state, "daily_asked") {
            self.daily_asked = value;
            applied += 1;
        }
        if let Some(value) = state_u64(state, "total_asked") {
            self.total_asked = value;
            applied += 1;
        }
        if state.get("asked_day").is_some() {
            self.asked_day = state_u64(state, "asked_day");
            applied += 1;
        }
        if let Some(suffix) = state_str(state, "new_tab_v1_source_suffix") {
            // نفس قاعدة الحدث: "b" أو "c" فقط.
            if suffix == "b" || suffix == "c" {
                self.new_tab_v1_source_suffix = suffix.to_string();
                applied += 1;
            }
        }
        if let Some(geometry) = state_object(state, "backup_geometry") {
            let geometry = serde_json::Value::Object(geometry.clone());
            let read = |key: &str| state_i64(&geometry, key).unwrap_or(0);
            self.backup_geometry = BackupResultsGeometry {
                last_view_width: read("last_view_width"),
                last_view_height: read("last_view_height"),
                last_window_x: read("last_window_x"),
                last_window_y: read("last_window_y"),
                last_window_width: read("last_window_width"),
                last_window_height: read("last_window_height"),
            };
            applied += 1;
        }
        for (key, slot) in [
            (
                "backup_daily_request_count",
                &mut self.backup_daily_request_count,
            ),
            (
                "backup_total_query_count",
                &mut self.backup_total_query_count,
            ),
            (
                "backup_failed_query_count",
                &mut self.backup_failed_query_count,
            ),
            ("backup_last_report_time", &mut self.backup_last_report_time),
            ("backup_last_query_time", &mut self.backup_last_query_time),
        ] {
            if let Some(value) = state_u64(state, key) {
                *slot = value;
                applied += 1;
            }
        }
        if state.get("backup_daily_window_start_day").is_some() {
            self.backup_daily_window_start_day = state_u64(state, "backup_daily_window_start_day");
            applied += 1;
        }
        if let Some(storage) = state_str(state, "backup_failures_storage") {
            if storage.len() <= 65_536 {
                self.backup_failures_storage = storage.to_string();
                applied += 1;
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn default_is_local_and_suggestions_never_exist() {
        let service = ProfileSearch::default();
        assert_eq!(
            service.snapshot().default_choice,
            DefaultSearchChoice::OnyxOrBraveSearch
        );
        assert_eq!(
            service.resolve_navigation("rust browser").unwrap(),
            SearchNavigation::Local {
                query: "rust browser".into()
            }
        );
        let suggestions = service.suggestions_decision();
        assert_eq!(suggestions.suggestions_url, None);
        // Linux منصة فحص صارم في الأصل، ومع ذلك لا اقتراحات.
        assert!(suggestions.strict_query_check_enabled);
        let other = ProfileSearch::new(ProfileSearchConfig {
            platform: Platform::Other,
            ..Default::default()
        });
        assert!(!other.suggestions_decision().strict_query_check_enabled);
        assert_eq!(other.suggestions_decision().suggestions_url, None);
    }

    #[test]
    fn google_only_by_keyword_or_acknowledged_choice() {
        let mut service = ProfileSearch::default();
        assert_eq!(
            service.resolve_navigation(":g a b&c").unwrap(),
            SearchNavigation::Google {
                url: "https://www.google.com/search?q=a%20b%26c".into(),
                via_keyword: true,
            }
        );
        assert_eq!(
            service.handle_event(ProfileSearchEvent::ChooseGoogleAsDefault {
                disclosure_acknowledged: false,
            }),
            Err(ProfileSearchError::ConsentDisclosureNotAcknowledged)
        );
        assert!(!ProfileSearch::consent_disclosure().is_empty());
        service
            .handle_event(ProfileSearchEvent::ChooseGoogleAsDefault {
                disclosure_acknowledged: true,
            })
            .unwrap();
        assert_eq!(
            service.resolve_navigation("rust").unwrap(),
            SearchNavigation::Google {
                url: "https://www.google.com/search?q=rust".into(),
                via_keyword: false,
            }
        );
        service
            .handle_event(ProfileSearchEvent::RevokeGoogleConsent)
            .unwrap();
        assert!(matches!(
            service.resolve_navigation("rust").unwrap(),
            SearchNavigation::Local { .. }
        ));
    }

    #[test]
    fn custom_search_gates_and_daily_counting() {
        let mut service = ProfileSearch::default();
        let calls = Cell::new(0);
        assert_eq!(
            service.execute_custom_search(1, "rust", 10, 1, |_| { calls.set(calls.get() + 1) }),
            Err(ProfileSearchError::GoogleBlocked(
                SearchBlocked::NoExplicitConsent
            ))
        );
        assert_eq!(calls.get(), 0);

        assert_eq!(
            service.configure_custom_search(true, true, Some("bad key"), None, 100),
            Err(ProfileSearchError::InvalidApiKey)
        );
        assert_eq!(
            service.configure_custom_search(
                true,
                true,
                Some("user-own-test-key"),
                Some("user-cx-id".into()),
                CUSTOM_SEARCH_MAX_QUERIES_PER_DAY + 1,
            ),
            Err(ProfileSearchError::InvalidDailyBudget)
        );
        service
            .configure_custom_search(
                true,
                true,
                Some("user-own-test-key"),
                Some("user-cx-id".into()),
                CUSTOM_SEARCH_FREE_QUERIES_PER_DAY,
            )
            .unwrap();
        let url = service
            .execute_custom_search(1, "a b", 10, 1, |request| request.url.clone())
            .unwrap();
        assert!(url.starts_with(GOOGLE_CUSTOM_SEARCH_ENDPOINT));
        assert!(!url.contains("user-own-test-key"));
        assert_eq!(service.snapshot().custom_search_queries_used_today, 1);
        // يوم جديد يصفّر عدّاد السقف.
        service
            .execute_custom_search(2, "rust", 10, 1, |_| ())
            .unwrap();
        assert_eq!(service.snapshot().custom_search_queries_used_today, 1);
        let limits = ProfileSearch::custom_search_limits();
        assert!(limits.endpoint_is_official);
        assert_eq!(limits.discontinuation_date, "2027-01-01");
    }

    #[test]
    fn pref_entries_and_counters_roll_over_by_day() {
        let mut service = ProfileSearch::default();
        service
            .handle_event(ProfileSearchEvent::RecordSearchAsked { day: 10 })
            .unwrap();
        let outcome = service
            .handle_event(ProfileSearchEvent::RecordSearchAsked { day: 11 })
            .unwrap();
        assert_eq!(
            outcome,
            ProfileSearchOutcome::SearchAskedRecorded {
                daily_asked: 1,
                total_asked: 2,
            }
        );
        let entries = service.pref_entries();
        assert_eq!(entries.len(), 18);
        assert_eq!(entries[0].name, "brave.brave_search.new_tab_v1_first_run");
        // خارج Android ثابت fetch غائب كما الأصل.
        assert_eq!(entries[4].value, SearchPrefValue::AbsentOnPlatform);
        let android = ProfileSearch::new(ProfileSearchConfig {
            is_android: true,
            ..Default::default()
        });
        assert_eq!(
            android.pref_entries()[4].value,
            SearchPrefValue::Bool(false)
        );
        assert_eq!(
            service
                .handle_event(ProfileSearchEvent::SetNewTabV1SourceSuffix { suffix: "x".into() }),
            Err(ProfileSearchError::InvalidNewTabV1SourceSuffix)
        );
    }

    #[test]
    fn backup_geometry_validation_and_attempt_counters() {
        let mut service = ProfileSearch::default();
        assert_eq!(
            service.handle_event(ProfileSearchEvent::UpdateBackupResultsGeometry {
                geometry: BackupResultsGeometry {
                    last_view_width: -1,
                    ..Default::default()
                },
            }),
            Err(ProfileSearchError::InvalidBackupResultsGeometry)
        );
        let outcome = service
            .handle_event(ProfileSearchEvent::RecordBackupResultsAttempt {
                day: 3,
                succeeded: false,
                at_unix_secs: 500,
            })
            .unwrap();
        assert_eq!(
            outcome,
            ProfileSearchOutcome::BackupResultsAttemptRecorded {
                daily_request_count: 1,
                total_query_count: 1,
                failed_query_count: 1,
            }
        );
    }

    #[test]
    fn closed_profile_rejects_search_and_events() {
        let mut service = ProfileSearch::default();
        service
            .handle_event(ProfileSearchEvent::ProfileClosed)
            .unwrap();
        assert_eq!(
            service.resolve_navigation("rust"),
            Err(ProfileSearchError::ProfileClosed)
        );
        assert_eq!(
            service.handle_event(ProfileSearchEvent::RecordSearchAsked { day: 1 }),
            Err(ProfileSearchError::ProfileClosed)
        );
    }
}
