//! ProfileHistoryEmbeddings — طبقة البروفايل التي تملك
//! مكوّن history_embeddings وتغذّيه بأحداث حقيقية (بيانات
//! مضمّن، مقاطع زيارة، بحث، تضمين استعلام محسوب، حذف
//! سجل). قبل هذه الموجة كانت جزر
//! `history_embeddings_service` و`sql_database` مترجمة بلا
//! مستدعٍ تشغيلي في shell (خريطة Graphify 2026-12-21)؛
//! وجزيرة `fake_history_embeddings_search` جزيرة اختبار في
//! الأصل، فتُستعمل هنا في اختبارات هذا الملف فقط
//! (`#[cfg(test)]`) ولا تدخل بناء الإنتاج إطلاقًا.
//!
//! حدود صريحة (local-only): لا شبكة ولا وجهات Brave ولا
//! مفاتيح في هذا الملف. نموذج التضمين نفسه غير موجود هنا:
//! المضيف يبلّغ [`EmbedderMetadata`] وتضمينات المقاطع
//! وتضمين الاستعلام المحسوبة عنده، وبدونها ترجع البوابات
//! typed صريحة ([`HistoryEmbeddingsGate::NeedsEmbedder`])
//! بلا نتائج مخترعة. تنفيذ SQLite على القرص غير موجود
//! أيضًا (عيب HEMB-03 في المكوّن): عبارات SQL المترجمة
//! تُبنى وتُخطَّط وتُرجع للمضيف في النتائج typed
//! (`planned_*_statements`) ولا تُنفَّذ على ملف؛ التخزين
//! الفعلي هنا ذاكري (`VectorDatabaseInMemory` المترجمة +
//! مرآة صفوف) لجلسة البروفايل فقط، والحفظ الدائم حدّ عند
//! الأب. لا CEF ولا HistoryService ولا OSCrypt: حضور خدمة
//! السجل علم يبلّغه المضيف، وتشفير المقاطع غير مدّعى.
//! عينات المقاييس (ترشيح الاستعلام وتهيئة القاعدة) محلية
//! في الذاكرة بأسماء histograms الأصل، بلا رفع UMA.
//!
//! الخدمة مثبّتة على خيط إنشائها كما `sequence_checker_`
//! في الأصل (`SqlDatabaseState` يفحص خيط المنشئ في debug)؛
//! الـ`thread_local` أسفل يضمن ذلك لمسار المضيف.

use std::cell::RefCell;
use std::collections::BTreeMap;

use onyx_rust_history_embeddings::chromium_types::{
    EmbedderMetadata, Embedding, Fingerprint32, Time, UrlId, VisitId,
};
use onyx_rust_history_embeddings::history_embeddings_features::{
    get_feature_parameters, FeatureParameters, HISTORY_EMBEDDINGS_ENABLED_BY_DEFAULT,
    HISTORY_EMBEDDINGS_FEATURE_NAME,
};
use onyx_rust_history_embeddings::history_embeddings_search::{
    count_words, ScoredUrlRow, SearchResult,
};
use onyx_rust_history_embeddings::history_embeddings_service::{
    advance_session_token, assign_passage_word_counts, check_history_service_present,
    check_query_embeddings_size, expand_scored_urls, filter_scored_url_rows, get_score_threshold,
    handle_history_deletions_decision, merge_computed_embeddings, prepare_rebuild_passages,
    query_embedding_result_ignored, query_is_filtered, search_params_from_feature_parameters,
    HistoryDeletionsDecision, QueryFiltered, SearchCompletionMetrics, Token, VisitMetadata,
    PAGE_EMBEDDINGS_DEFAULT_PRIORITY, PAGE_EMBEDDINGS_USAGE_MODE, QUERY_FILTERED_HISTOGRAM,
};
use onyx_rust_history_embeddings::sql_database::{
    assemble_passages_without_embeddings_row, assemble_time_range_row, assemble_url_data,
    build_embeddings_value, classify_iterator_row, delete_all_data_result,
    delete_with_forced_init_decision, init_delete_embeddings_decision, init_schema_statements,
    insert_or_replace_passages_decision, stored_passages_ascii_counts, InitStatus,
    RowDataIteratorStats, SqlDatabaseState, CURRENT_DATABASE_VERSION, EMBEDDINGS_DATA_VERSION,
    HISTORY_EMBEDDINGS_NAME, KEY_EMBEDDINGS_DATA_VERSION, KEY_MODEL_VERSION,
    LOWEST_SUPPORTED_DATABASE_VERSION, SQL_DELETE_FROM_EMBEDDINGS,
    SQL_DELETE_FROM_EMBEDDINGS_BY_URL, SQL_DELETE_FROM_EMBEDDINGS_BY_VISIT,
    SQL_DELETE_FROM_PASSAGES, SQL_DELETE_FROM_PASSAGES_BY_URL, SQL_DELETE_FROM_PASSAGES_BY_VISIT,
    SQL_INSERT_OR_REPLACE_EMBEDDINGS, SQL_INSERT_OR_REPLACE_PASSAGES, SQL_SELECT_EMBEDDINGS,
    SQL_SELECT_PASSAGES, SQL_SELECT_PASSAGES_WITHOUT_EMBEDDINGS,
};
use onyx_rust_history_embeddings::vector_database::{
    PassageEmbedding, SearchParams, UrlData, VectorDatabase, VectorDatabaseInMemory,
};

/// بصمة محلية لترشيح الاستعلام: خوارزمية farmhash غير
/// موجودة في اللقطة (عيب HEMB-05) فلا تُخترع؛ مجموعة
/// كلمات الإيقاف في الإنتاج فارغة كما الأصل، فلا تعتمد
/// نتيجة `query_is_filtered` على قيمة البصمة إطلاقًا
/// (تُحسب ولا توجد في مجموعة فارغة). إن وصلت كلمات
/// إيقاف حقيقية يومًا وجب farmhash الحقيقية أولًا.
struct LocalFingerprint;
impl Fingerprint32 for LocalFingerprint {
    fn fingerprint32(&self, _s: &str) -> u32 {
        0
    }
}

/// إعداد خدمة تضمينات سجل البروفايل كما يبلّغه المضيف.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileHistoryEmbeddingsConfig {
    /// تفعيل الـfeature؛ الافتراضي قرار الأصل
    /// (`FEATURE_DISABLED_BY_DEFAULT`)، والتفعيل قرار
    /// مضيف/مستخدم صريح لا افتراض منا.
    pub enabled: bool,
    /// مجلد تخزين البروفايل الذي ستعيش فيه قاعدة
    /// `HistoryEmbeddings` عند ربط SQLite؛ هنا يُحفظ
    /// في حالة القاعدة المترجمة فقط ولا يُفتح ملف.
    pub storage_dir: String,
    /// حضور خدمة سجل حقيقية عند المضيف (منشئ الخدمة
    /// في الأصل يشترطها بـCHECK)؛ غيابها بوابة صريحة.
    pub history_service_present: bool,
    /// بارامترات الـfeature؛ الافتراضي الحالة العامة
    /// المترجمة (`get_feature_parameters`) حتى يتطابق
    /// حدّ كلمات المقطع الذي تقرأه `find_nearest`
    /// المترجمة من الحالة نفسها.
    pub feature_parameters: FeatureParameters,
    /// بذرة معرف جلسة البحث المحلية؛ عشوائية
    /// `base::Token` حدّ Chromium غير موجود، فالمعرف
    /// هنا حتمي محلي من هذه البذرة + تسلسل الخدمة،
    /// ولا يُدّعى تنسيق Token النصي في الأصل.
    pub session_seed: u64,
}

impl Default for ProfileHistoryEmbeddingsConfig {
    fn default() -> Self {
        Self {
            enabled: HISTORY_EMBEDDINGS_ENABLED_BY_DEFAULT,
            storage_dir: String::new(),
            history_service_present: false,
            feature_parameters: get_feature_parameters(),
            session_seed: 0,
        }
    }
}

/// بوابة صريحة تمنع فعلًا أو تفسّر نتيجته؛ لا نجاح كاذب.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryEmbeddingsGate {
    /// الفعل تمّ فعلًا في الحالة المحلية.
    Applied,
    /// الـfeature معطّلة بإعداد البروفايل.
    FeatureDisabled,
    /// الخدمة أُغلقت (`shutdown`) فلا أحداث بعدها.
    Shutdown,
    /// لا خدمة سجل عند المضيف؛ منشئ الأصل يوقف هنا.
    HistoryServiceAbsent,
    /// لا بيانات مضمّن بعد؛ النموذج عند المضيف لا هنا.
    NeedsEmbedder,
    /// بيانات المضمّن ضُبطت قبلًا؛ الأصل يوقف عند
    /// النداء الثاني (`SetEmbedderMetadata`).
    EmbedderMetadataAlreadySet,
    /// تهيئة القاعدة القرارية فشلت سابقًا؛ لا فرض حذف
    /// فوق حالة فشل كما عقد `LazyInit` في الأصل.
    DatabaseInitFailed,
    /// الاستعلام أقصر من حدّ كلمات البحث في البارامترات.
    QueryTooShort,
    /// الاستعلام رُشّح بقرار الخدمة المترجم (غير ASCII).
    QueryFiltered,
    /// لا بحث معلّق بهذا المعرف، أو نتيجة تضمين تجاهلها
    /// قرار الخدمة (مهمة أحدث/فشل حساب).
    StaleOrFailedQueryEmbedding,
    /// عدد تضمينات الاستعلام ليس واحدًا (CHECK الأصل).
    QueryEmbeddingCountMismatch,
    /// أبعاد تضمين لا تطابق أبعاد المضمّن المعلنة.
    EmbeddingDimensionMismatch,
    /// عدد المقاطع لا يساوي عدد تضميناتها (CHECK الأصل).
    PassageEmbeddingCountMismatch,
    /// لا صف مخزّن بهذا المعرف.
    UnknownUrlId,
}

/// نتيجة ضبط بيانات المضمّن وتهيئة القاعدة القرارية.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbedderMetadataOutcome {
    pub gate: HistoryEmbeddingsGate,
    /// هل نجحت التهيئة الكسولة قراريًا (لا ملف فُتح).
    pub database_initialized: bool,
    /// عبارات مخطط الإنشاء بترتيب الأصل، مخططة لا منفذة.
    pub planned_schema_statements: Vec<&'static str>,
    /// قرار حذف التضمينات عند التهيئة (يحذف؟ يكتب
    /// إصدار بيانات التضمينات؟) كما `InitInternal`.
    pub delete_embeddings_decision: Option<(bool, bool)>,
    /// أبعاد التضمين المعلنة بعد الضبط.
    pub embedding_dimensions: usize,
}

/// نتيجة تخزين مقاطع زيارة (أو دمج تضميناتها المحسوبة).
#[derive(Clone, Debug, PartialEq)]
pub struct StorePassagesOutcome {
    pub gate: HistoryEmbeddingsGate,
    pub url_id: UrlId,
    pub passages_stored: usize,
    pub embeddings_stored: usize,
    /// مقاطع بلا تضمين تحتاج حسابًا عند مضمّن المضيف
    /// (إعادة بناء)؛ فارغة إن اكتملت التضمينات أو
    /// عطّلت البارامترات إعادة البناء.
    pub rebuild_passages: Vec<String>,
    /// عبارتا الإدراج المخططتان بترتيب الأصل، بلا تنفيذ.
    pub planned_insert_statements: Vec<&'static str>,
    /// عدّا مقاطع ASCII/غير ASCII ونسبتها لمقاييس الأصل.
    pub ascii_counts: (usize, usize, usize),
    /// حجم blob التضمينات المسلسل محليًا (proto) إن
    /// اكتملت؛ صفر إن نقصت تضمينات.
    pub embeddings_blob_bytes: usize,
}

/// نتيجة بدء بحث: يحتاج تضمين استعلام من مضمّن المضيف.
#[derive(Clone, Debug, PartialEq)]
pub struct BeginSearchOutcome {
    pub gate: HistoryEmbeddingsGate,
    /// معرف مهمة تضمين الاستعلام المعلّقة؛ صفر بلا مهمة.
    pub job_id: u64,
    /// معرف جلسة البحث المحلي (بذرة + تسلسل الخدمة).
    pub session_token: Token,
    /// حالة ترشيح الاستعلام المسجلة محليًا.
    pub query_filtered: QueryFiltered,
    /// الاستعلام بعد تعديل البارامترات (محو غير ASCII).
    pub modified_query: String,
    /// مصطلحات البحث المستخرجة بقرار الخدمة المترجم.
    pub query_terms: Vec<String>,
    /// عتبة النتيجة المستعملة عند الإكمال.
    pub score_threshold: f32,
}

/// صف نتيجة بحث typed كما يراه المضيف/الواجهة.
#[derive(Clone, Debug, PartialEq)]
pub struct HistorySearchRow {
    pub url_id: UrlId,
    pub visit_id: VisitId,
    pub url: String,
    pub title: String,
    pub last_visit: Time,
    pub score: f32,
    pub word_match_score: f32,
    /// أفضل مقطع بحسب نتائج المقاطع؛ فارغ بلا مقاطع.
    pub best_passage: String,
    /// هل كفت نتيجة التضمين وحدها بلا تعزيز كلمات.
    pub embedding_score_sufficient: bool,
}

/// نتيجة إكمال بحث بتضمين استعلام محسوب عند المضيف.
#[derive(Debug)]
pub struct HistorySearchOutcome {
    pub gate: HistoryEmbeddingsGate,
    pub job_id: u64,
    /// نتيجة البحث المترجمة كاملة (صفوفها بعد الترشيح).
    pub result: SearchResult,
    pub rows: Vec<HistorySearchRow>,
    /// عدّادات إكمال البحث القرارية في الأصل.
    pub metrics: SearchCompletionMetrics,
    pub searched_url_count: usize,
    pub searched_embedding_count: usize,
    pub skipped_nonascii_passage_count: usize,
    pub modified_nonascii_passage_count: usize,
    pub completed: bool,
}

/// نتيجة حذف سجل (كلّه أو بمعرفات) في الحالة المحلية.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryDeletionsOutcome {
    pub gate: HistoryEmbeddingsGate,
    pub deleted_all: bool,
    pub deleted_url_ids: Vec<UrlId>,
    pub deleted_visit_ids: Vec<VisitId>,
    /// صفوف ذاكرية حُذفت فعلًا من مرآة البروفايل.
    pub rows_removed: usize,
    /// عبارات الحذف المخططة بترتيب الأصل، بلا تنفيذ.
    pub planned_delete_statements: Vec<&'static str>,
    /// هل فُرضت تهيئة للحذف ثم أُغلقت القاعدة بعدها
    /// كما عقد `DeleteData*` في الأصل.
    pub forced_init_then_closed: bool,
}

/// حدث بروفايل يغذّي الخدمة؛ كل حدث بنتيجته typed.
#[derive(Debug)]
pub enum ProfileHistoryEmbeddingsEvent {
    EmbedderMetadataProvided {
        metadata: EmbedderMetadata,
        /// إصدار النموذج المخزن في meta table كما
        /// يقرأه المضيف عند ربط SQLite؛ هنا مدخل قرار.
        stored_model_version: i32,
        stored_embeddings_data_version: i32,
    },
    VisitPassagesStored {
        visit: VisitMetadata,
        url: String,
        title: String,
        passages: Vec<String>,
        /// تضمين لكل مقطع أو غائب لإعادة البناء،
        /// محسوبة عند مضمّن المضيف لا هنا.
        embeddings: Vec<Option<Embedding>>,
    },
    PassagesEmbeddingsComputed {
        url_id: UrlId,
        /// تضمين لكل مقطع غائب بترتيبه، من المضيف.
        embeddings: Vec<Embedding>,
    },
    SearchRequested {
        query: String,
        count: usize,
        time_range_start: Option<Time>,
        url_id_filter: Vec<UrlId>,
        /// جلسة بحث سابق للاستمرارية إن وجدت.
        previous_session: Option<Token>,
    },
    QueryEmbeddingComputed {
        job_id: u64,
        succeeded: bool,
        embeddings: Vec<Embedding>,
    },
    HistoryDeleted {
        for_all_history: bool,
        deleted_url_ids: Vec<UrlId>,
        deleted_visit_ids: Vec<VisitId>,
    },
    Shutdown,
}

/// نتيجة حدث واحد؛ البحث بمرحلتيه نتيجتان مميزتان.
#[derive(Debug)]
pub enum ProfileHistoryEmbeddingsOutcome {
    EmbedderMetadata(EmbedderMetadataOutcome),
    StorePassages(StorePassagesOutcome),
    BeginSearch(BeginSearchOutcome),
    Search(HistorySearchOutcome),
    Deletions(HistoryDeletionsOutcome),
    Shutdown { gate: HistoryEmbeddingsGate },
}

/// لقطة حالة الخدمة كما يقرأها المضيف/التقارير.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileHistoryEmbeddingsSnapshot {
    pub feature_name: &'static str,
    pub enabled: bool,
    pub shutdown: bool,
    pub history_service_present: bool,
    pub database_name: &'static str,
    pub database_version: i32,
    pub lowest_supported_database_version: i32,
    pub embeddings_data_version: i32,
    pub model_version_key: &'static str,
    pub embeddings_data_version_key: &'static str,
    pub storage_dir: String,
    pub database_init_status: Option<InitStatus>,
    pub has_encryptor: bool,
    pub embedder_model_version: Option<i64>,
    pub embedding_dimensions: usize,
    pub stored_url_count: usize,
    pub stored_passage_count: usize,
    pub stored_embedding_count: usize,
    pub urls_without_embeddings: usize,
    pub pending_job_id: Option<u64>,
    pub query_filtered_histogram: &'static str,
    pub query_filtered_samples: Vec<QueryFiltered>,
    pub database_initialized_samples: Vec<bool>,
    pub last_completion_metrics: Option<SearchCompletionMetrics>,
    pub page_embeddings_priority: &'static str,
    pub page_embeddings_usage_mode: &'static str,
}

/// صف زيارة محفوظ في مرآة البروفايل لتوسيع النتائج.
#[derive(Clone, Debug)]
struct StoredVisit {
    url: String,
    title: String,
    last_visit: Time,
    data: UrlData,
}

/// بحث معلّق بانتظار تضمين الاستعلام من المضيف.
#[derive(Debug)]
struct PendingSearch {
    job_id: u64,
    query: String,
    count: usize,
    time_range_start: Option<Time>,
    search_params: SearchParams,
    session_token: Token,
    score_threshold: f32,
}

/// خدمة تضمينات سجل البروفايل: تملك حالة القاعدة
/// القرارية وقاعدة المتجهات الذاكرية وقرارات الخدمة
/// المترجمة، وتستقبل أحداث المضيف.
pub struct ProfileHistoryEmbeddings {
    config: ProfileHistoryEmbeddingsConfig,
    sql: SqlDatabaseState,
    vectors: VectorDatabaseInMemory,
    stored: BTreeMap<UrlId, StoredVisit>,
    pending: Option<PendingSearch>,
    next_job_id: u64,
    session_sequence: u64,
    query_filtered_samples: Vec<QueryFiltered>,
    database_initialized_samples: Vec<bool>,
    last_completion_metrics: Option<SearchCompletionMetrics>,
    shutdown: bool,
}

impl std::fmt::Debug for ProfileHistoryEmbeddings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileHistoryEmbeddings")
            .field("enabled", &self.config.enabled)
            .field("stored_urls", &self.stored.len())
            .field("pending_job", &self.pending.as_ref().map(|p| p.job_id))
            .field("shutdown", &self.shutdown)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileHistoryEmbeddings {
    fn default() -> Self {
        Self::new(ProfileHistoryEmbeddingsConfig::default())
    }
}

impl ProfileHistoryEmbeddings {
    pub fn new(config: ProfileHistoryEmbeddingsConfig) -> Self {
        let sql = SqlDatabaseState::new(
            config.storage_dir.clone(),
            config.feature_parameters.erase_non_ascii_characters,
            config.feature_parameters.delete_embeddings,
        );
        Self {
            config,
            sql,
            vectors: VectorDatabaseInMemory::new(),
            stored: BTreeMap::new(),
            pending: None,
            next_job_id: 1,
            session_sequence: 0,
            query_filtered_samples: Vec::new(),
            database_initialized_samples: Vec::new(),
            last_completion_metrics: None,
            shutdown: false,
        }
    }

    /// بوابة مشتركة قبل أي حدث تشغيلي.
    fn gate(&self) -> Option<HistoryEmbeddingsGate> {
        if self.shutdown {
            return Some(HistoryEmbeddingsGate::Shutdown);
        }
        if !self.config.enabled {
            return Some(HistoryEmbeddingsGate::FeatureDisabled);
        }
        if !self.config.history_service_present {
            return Some(HistoryEmbeddingsGate::HistoryServiceAbsent);
        }
        // فحص منشئ الخدمة في الأصل (CHECK) بعد ثبوت
        // الحضور؛ غيابه بوابة أعلاه لا إيقاف.
        check_history_service_present(true);
        None
    }

    /// إعادة بناء قاعدة المتجهات الذاكرية من المرآة بعد
    /// استبدال/حذف/تفريغ تضمينات؛ `add_url_data`
    /// المترجمة تشترط تطابق المقاطع والتضمينات وأبعادًا
    /// موحدة، وكلاهما محروس عند الإدخال.
    fn rebuild_vectors(&mut self) {
        let mut vectors = VectorDatabaseInMemory::new();
        for visit in self.stored.values() {
            vectors.add_url_data(visit.data.clone());
        }
        self.vectors = vectors;
    }

    /// حدث بيانات مضمّن من المضيف: ضبطها في حالة
    /// القاعدة ثم تهيئة كسولة قرارية بقرار حذف
    /// التضمينات وعبارات المخطط المخططة.
    pub fn on_embedder_metadata(
        &mut self,
        metadata: EmbedderMetadata,
        stored_model_version: i32,
        stored_embeddings_data_version: i32,
    ) -> EmbedderMetadataOutcome {
        let mut outcome = EmbedderMetadataOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            database_initialized: false,
            planned_schema_statements: Vec::new(),
            delete_embeddings_decision: None,
            embedding_dimensions: self.sql.get_embedding_dimensions(),
        };
        if let Some(gate) = self.gate() {
            outcome.gate = gate;
            return outcome;
        }
        if self.sql.embedder_metadata.is_some() {
            outcome.gate = HistoryEmbeddingsGate::EmbedderMetadataAlreadySet;
            return outcome;
        }
        self.sql.set_embedder_metadata(metadata);
        let delete_flag = self.sql.delete_embeddings;
        let erase_non_ascii = self.sql.erase_non_ascii_characters;
        let decision = init_delete_embeddings_decision(
            true,
            stored_model_version,
            metadata.model_version,
            delete_flag,
            erase_non_ascii,
            stored_embeddings_data_version,
        );
        outcome.delete_embeddings_decision = decision;
        outcome.planned_schema_statements = init_schema_statements().to_vec();
        let mut samples = Vec::new();
        outcome.database_initialized = self.sql.lazy_init(
            false,
            |_state, _force| InitStatus::InitOk,
            |initialized| samples.push(initialized),
        );
        self.database_initialized_samples.extend(samples);
        outcome.embedding_dimensions = self.sql.get_embedding_dimensions();
        // قرار الحذف عند تغيّر النموذج/الإصدار: تفريغ
        // التضمينات ذاكريًا وإبقاء المقاطع لإعادة
        // البناء، كما جدول embeddings وحده في الأصل.
        if decision.is_some_and(|(delete, _)| delete) {
            for visit in self.stored.values_mut() {
                let count = visit.data.passages.passages_size();
                visit.data.passage_embeddings = vec![None; count];
            }
            self.rebuild_vectors();
        }
        outcome
    }

    /// حدث مقاطع زيارة من المضيف مع تضميناتها المحسوبة
    /// عنده (أو غائبة لإعادة البناء).
    pub fn on_visit_passages(
        &mut self,
        visit: VisitMetadata,
        url: String,
        title: String,
        passages: Vec<String>,
        embeddings: Vec<Option<Embedding>>,
    ) -> StorePassagesOutcome {
        let mut outcome = StorePassagesOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            url_id: visit.url_id,
            passages_stored: 0,
            embeddings_stored: 0,
            rebuild_passages: Vec::new(),
            planned_insert_statements: Vec::new(),
            ascii_counts: (0, 0, 0),
            embeddings_blob_bytes: 0,
        };
        if let Some(gate) = self.gate() {
            outcome.gate = gate;
            return outcome;
        }
        if self.sql.embedder_metadata.is_none() {
            outcome.gate = HistoryEmbeddingsGate::NeedsEmbedder;
            return outcome;
        }
        if passages.len() != embeddings.len() {
            outcome.gate = HistoryEmbeddingsGate::PassageEmbeddingCountMismatch;
            return outcome;
        }
        let dimensions = self.sql.get_embedding_dimensions();
        if embeddings
            .iter()
            .flatten()
            .any(|embedding| embedding.get_data().len() != dimensions)
        {
            outcome.gate = HistoryEmbeddingsGate::EmbeddingDimensionMismatch;
            return outcome;
        }
        let mut data = UrlData::new(visit.url_id, visit.visit_id, visit.visit_time);
        for passage in &passages {
            data.passages.add_passages(passage.clone());
        }
        data.passage_embeddings = embeddings
            .into_iter()
            .map(|embedding| {
                embedding.map(|embedding| PassageEmbedding {
                    embedding,
                    word_count: 0,
                })
            })
            .collect();
        // عدّ كلمات المقاطع بقرار الخدمة المترجم (CHECK
        // التطابق محروس أعلاه) ثم فحص إضافة القاعدة.
        assign_passage_word_counts(&mut data);
        self.sql.check_add_url_data(&data);
        outcome.ascii_counts = stored_passages_ascii_counts(&data.passages);
        let passages_blob = data.passages.serialize_as_string();
        let (insert_passages, _) =
            insert_or_replace_passages_decision(passages_blob.is_empty(), &data.passages, true);
        if insert_passages {
            outcome
                .planned_insert_statements
                .push(SQL_INSERT_OR_REPLACE_PASSAGES);
        }
        // blob التضمينات يبنى بقرار القاعدة المترجم إن
        // اكتملت كلها؛ غياب أيٍّ يعني إعادة بناء لا إدراج.
        let all_present = !data.passage_embeddings.is_empty()
            && data.passage_embeddings.iter().all(Option::is_some);
        if all_present {
            if let Some(value) = build_embeddings_value(&data, dimensions) {
                outcome.embeddings_blob_bytes = value.serialize_as_string().len();
                outcome
                    .planned_insert_statements
                    .push(SQL_INSERT_OR_REPLACE_EMBEDDINGS);
            }
        } else if self.config.feature_parameters.rebuild_embeddings {
            outcome.rebuild_passages = if data
                .passage_embeddings
                .iter()
                .all(|embedding| embedding.is_none())
            {
                // تجهيز إعادة البناء المترجم يصفّر أماكن
                // التضمينات، فلا يصلح إلا لغيابها كلها.
                prepare_rebuild_passages(&self.config.feature_parameters, &mut data)
            } else {
                data.passages
                    .passages
                    .iter()
                    .zip(data.passage_embeddings.iter())
                    .filter(|(_, embedding)| embedding.is_none())
                    .map(|(passage, _)| passage.clone())
                    .collect()
            };
        }
        outcome.passages_stored = data.passages.passages_size();
        outcome.embeddings_stored = data
            .passage_embeddings
            .iter()
            .filter(|embedding| embedding.is_some())
            .count();
        self.stored.insert(
            visit.url_id,
            StoredVisit {
                url,
                title,
                last_visit: visit.visit_time,
                data,
            },
        );
        self.rebuild_vectors();
        outcome
    }

    /// حدث تضمينات مقاطع محسوبة عند المضيف لصف مخزّن:
    /// دمجها في الأماكن الغائبة بقرار الخدمة المترجم.
    pub fn on_passages_embeddings_computed(
        &mut self,
        url_id: UrlId,
        embeddings: Vec<Embedding>,
    ) -> StorePassagesOutcome {
        let mut outcome = StorePassagesOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            url_id,
            passages_stored: 0,
            embeddings_stored: 0,
            rebuild_passages: Vec::new(),
            planned_insert_statements: Vec::new(),
            ascii_counts: (0, 0, 0),
            embeddings_blob_bytes: 0,
        };
        if let Some(gate) = self.gate() {
            outcome.gate = gate;
            return outcome;
        }
        if self.sql.embedder_metadata.is_none() {
            outcome.gate = HistoryEmbeddingsGate::NeedsEmbedder;
            return outcome;
        }
        let dimensions = self.sql.get_embedding_dimensions();
        if embeddings
            .iter()
            .any(|embedding| embedding.get_data().len() != dimensions)
        {
            outcome.gate = HistoryEmbeddingsGate::EmbeddingDimensionMismatch;
            return outcome;
        }
        let Some(visit) = self.stored.get_mut(&url_id) else {
            outcome.gate = HistoryEmbeddingsGate::UnknownUrlId;
            return outcome;
        };
        let absent = visit
            .data
            .passage_embeddings
            .iter()
            .filter(|embedding| embedding.is_none())
            .count();
        if embeddings.len() != absent {
            outcome.gate = HistoryEmbeddingsGate::PassageEmbeddingCountMismatch;
            return outcome;
        }
        // الدمج المترجم يوقف عند نقص التضمينات عن
        // الغائبة؛ العدد محروس أعلاه فلا إيقاف.
        merge_computed_embeddings(&mut visit.data, embeddings);
        assign_passage_word_counts(&mut visit.data);
        outcome.passages_stored = visit.data.passages.passages_size();
        outcome.embeddings_stored = visit
            .data
            .passage_embeddings
            .iter()
            .filter(|embedding| embedding.is_some())
            .count();
        outcome.ascii_counts = stored_passages_ascii_counts(&visit.data.passages);
        if let Some(value) = build_embeddings_value(&visit.data, dimensions) {
            outcome.embeddings_blob_bytes = value.serialize_as_string().len();
            outcome
                .planned_insert_statements
                .push(SQL_INSERT_OR_REPLACE_EMBEDDINGS);
        }
        self.rebuild_vectors();
        outcome
    }

    /// بدء بحث: قرارات الخدمة المترجمة (جلسة وبارامترات
    /// وترشيح وعتبة) ثم انتظار تضمين الاستعلام.
    pub fn begin_search(
        &mut self,
        query: String,
        count: usize,
        time_range_start: Option<Time>,
        url_id_filter: Vec<UrlId>,
        previous_session: Option<Token>,
    ) -> BeginSearchOutcome {
        let parameters = self.config.feature_parameters;
        let mut outcome = BeginSearchOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            job_id: 0,
            session_token: Token::default(),
            query_filtered: QueryFiltered::NotFiltered,
            modified_query: query.clone(),
            query_terms: Vec::new(),
            score_threshold: get_score_threshold(&parameters, self.sql.embedder_metadata.as_ref()),
        };
        if let Some(gate) = self.gate() {
            outcome.gate = gate;
            return outcome;
        }
        if self.sql.embedder_metadata.is_none() {
            outcome.gate = HistoryEmbeddingsGate::NeedsEmbedder;
            return outcome;
        }
        if count_words(&query) < parameters.search_query_minimum_word_count.max(0) as usize {
            outcome.gate = HistoryEmbeddingsGate::QueryTooShort;
            return outcome;
        }
        self.session_sequence = self.session_sequence.wrapping_add(1);
        let random_token = Token::new(self.config.session_seed, self.session_sequence << 16);
        let session_token =
            advance_session_token(random_token, previous_session.is_some(), previous_session);
        outcome.session_token = session_token;
        let (mut search_params, modified_query) =
            search_params_from_feature_parameters(&parameters, &query, url_id_filter);
        outcome.modified_query = modified_query;
        let (filtered, query_filtered) =
            query_is_filtered(&LocalFingerprint, &parameters, &query, &mut search_params);
        outcome.query_filtered = query_filtered;
        self.query_filtered_samples.push(query_filtered);
        if filtered {
            outcome.gate = HistoryEmbeddingsGate::QueryFiltered;
            return outcome;
        }
        outcome.query_terms = search_params.query_terms.clone();
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.wrapping_add(1).max(1);
        outcome.job_id = job_id;
        self.pending = Some(PendingSearch {
            job_id,
            query,
            count,
            time_range_start,
            search_params,
            session_token,
            score_threshold: outcome.score_threshold,
        });
        outcome
    }

    /// إكمال البحث المعلّق بتضمين استعلام من المضيف:
    /// قرار التجاهل المترجم، بحث أقرب المتجهات الذاكري،
    /// توسيع الصفوف، وترشيح الإكمال بعتبتي الأصل.
    pub fn on_query_embedding_computed(
        &mut self,
        job_id: u64,
        succeeded: bool,
        embeddings: Vec<Embedding>,
    ) -> HistorySearchOutcome {
        let mut outcome = HistorySearchOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            job_id,
            result: SearchResult::default(),
            rows: Vec::new(),
            metrics: SearchCompletionMetrics::default(),
            searched_url_count: 0,
            searched_embedding_count: 0,
            skipped_nonascii_passage_count: 0,
            modified_nonascii_passage_count: 0,
            completed: false,
        };
        if let Some(gate) = self.gate() {
            outcome.gate = gate;
            return outcome;
        }
        let current_job_id = self.pending.as_ref().map(|pending| pending.job_id);
        if query_embedding_result_ignored(current_job_id, job_id, succeeded) {
            outcome.gate = HistoryEmbeddingsGate::StaleOrFailedQueryEmbedding;
            return outcome;
        }
        if embeddings.len() != 1 {
            outcome.gate = HistoryEmbeddingsGate::QueryEmbeddingCountMismatch;
            return outcome;
        }
        // CHECK حجم تضمينات الاستعلام في الأصل؛ العدد
        // محروس أعلاه فلا إيقاف.
        check_query_embeddings_size(embeddings.len());
        let Some(query_embedding) = embeddings.into_iter().next() else {
            outcome.gate = HistoryEmbeddingsGate::QueryEmbeddingCountMismatch;
            return outcome;
        };
        if query_embedding.get_data().len() != self.sql.get_embedding_dimensions() {
            outcome.gate = HistoryEmbeddingsGate::EmbeddingDimensionMismatch;
            return outcome;
        }
        let Some(pending) = self.pending.take() else {
            outcome.gate = HistoryEmbeddingsGate::StaleOrFailedQueryEmbedding;
            return outcome;
        };
        let info = self.vectors.find_nearest(
            pending.time_range_start,
            pending.count,
            &pending.search_params,
            &query_embedding,
            &mut || false,
        );
        outcome.searched_url_count = info.searched_url_count;
        outcome.searched_embedding_count = info.searched_embedding_count;
        outcome.skipped_nonascii_passage_count = info.skipped_nonascii_passage_count;
        outcome.modified_nonascii_passage_count = info.modified_nonascii_passage_count;
        outcome.completed = info.completed;
        // توسيع النتائج من مرآة البروفايل؛ غياب صف
        // نتيجة يوقف في قرار التوسيع المترجم كما
        // `.value()` في الأصل، والمرآة هي مصدر البحث
        // نفسه فلا غياب في الاستعمال الصحيح.
        let stored = &self.stored;
        let rows = expand_scored_urls(
            info.scored_urls,
            info.word_match_scored_urls,
            |scored_url| {
                stored.get(&scored_url.url_id).map(|visit| {
                    let mut row = ScoredUrlRow::new(scored_url);
                    row.row.set_id(scored_url.url_id);
                    row.row.set_url(visit.url.clone());
                    row.row.set_title(visit.title.clone());
                    row.row.set_last_visit(visit.last_visit);
                    row.url_data = visit.data.clone();
                    row.scores = visit
                        .data
                        .passage_embeddings
                        .iter()
                        .map(|embedding| {
                            embedding
                                .as_ref()
                                .map(|embedding| query_embedding.score_with(&embedding.embedding))
                                .unwrap_or(0.0)
                        })
                        .collect();
                    row
                })
            },
        );
        let word_match_threshold = self
            .config
            .feature_parameters
            .search_word_match_score_threshold as f32;
        let (filtered_rows, metrics, sufficient) = filter_scored_url_rows(
            rows,
            pending.count,
            pending.score_threshold,
            word_match_threshold,
        );
        outcome.metrics = metrics;
        self.last_completion_metrics = Some(metrics);
        outcome.rows = filtered_rows
            .iter()
            .zip(sufficient.iter())
            .map(|(row, sufficient)| HistorySearchRow {
                url_id: row.scored_url.url_id,
                visit_id: row.scored_url.visit_id,
                url: row.row.url().to_string(),
                title: row.row.title().to_string(),
                last_visit: row.row.last_visit(),
                score: row.scored_url.score,
                word_match_score: row.scored_url.word_match_score,
                best_passage: if row.url_data.passages.passages_size() == 0 {
                    String::new()
                } else {
                    row.get_best_passage()
                },
                embedding_score_sufficient: *sufficient,
            })
            .collect();
        outcome.result = SearchResult {
            // تنسيق محلي صريح لا تنسيق base::Token.
            session_id: format!(
                "{:016x}{:016x}",
                pending.session_token.high, pending.session_token.low
            ),
            query: pending.query,
            time_range_start: pending.time_range_start,
            count: pending.count,
            search_params: pending.search_params,
            scored_url_rows: filtered_rows,
        };
        outcome
    }

    /// راحة للمضيف الذي حسب تضمين الاستعلام قبلًا:
    /// بدء + إكمال في نداء واحد، بنفس البوابات.
    pub fn search_with_query_embedding(
        &mut self,
        query: String,
        count: usize,
        time_range_start: Option<Time>,
        url_id_filter: Vec<UrlId>,
        previous_session: Option<Token>,
        query_embedding: Embedding,
    ) -> HistorySearchOutcome {
        let begun = self.begin_search(
            query,
            count,
            time_range_start,
            url_id_filter,
            previous_session,
        );
        if begun.gate != HistoryEmbeddingsGate::Applied {
            return HistorySearchOutcome {
                gate: begun.gate,
                job_id: begun.job_id,
                result: SearchResult::default(),
                rows: Vec::new(),
                metrics: SearchCompletionMetrics::default(),
                searched_url_count: 0,
                searched_embedding_count: 0,
                skipped_nonascii_passage_count: 0,
                modified_nonascii_passage_count: 0,
                completed: false,
            };
        }
        self.on_query_embedding_computed(begun.job_id, true, vec![query_embedding])
    }

    /// حدث حذف سجل: قرار الخدمة المترجم، فرض تهيئة
    /// للحذف عند الحاجة، حذف ذاكري فعلي، وعبارات مخططة.
    pub fn on_history_deletions(
        &mut self,
        for_all_history: bool,
        deleted_url_ids: Vec<UrlId>,
        deleted_visit_ids: Vec<VisitId>,
    ) -> HistoryDeletionsOutcome {
        let mut outcome = HistoryDeletionsOutcome {
            gate: HistoryEmbeddingsGate::Applied,
            deleted_all: false,
            deleted_url_ids: Vec::new(),
            deleted_visit_ids: Vec::new(),
            rows_removed: 0,
            planned_delete_statements: Vec::new(),
            forced_init_then_closed: false,
        };
        if self.shutdown {
            outcome.gate = HistoryEmbeddingsGate::Shutdown;
            return outcome;
        }
        // الحذف يعمل ولو الـfeature معطّلة كما فرض
        // التهيئة في الأصل؛ خدمة السجل وحدها شرط المضيف.
        if !self.config.history_service_present {
            outcome.gate = HistoryEmbeddingsGate::HistoryServiceAbsent;
            return outcome;
        }
        if self.sql.db_init_status == Some(InitStatus::InitFailure) {
            outcome.gate = HistoryEmbeddingsGate::DatabaseInitFailed;
            return outcome;
        }
        let mut samples = Vec::new();
        let forced = {
            let sql = &mut self.sql;
            delete_with_forced_init_decision(|force| {
                sql.lazy_init(
                    force,
                    |_state, _force| InitStatus::InitOk,
                    |initialized| samples.push(initialized),
                )
            })
        };
        self.database_initialized_samples.extend(samples);
        let Some(must_close) = forced else {
            outcome.gate = HistoryEmbeddingsGate::DatabaseInitFailed;
            return outcome;
        };
        outcome.forced_init_then_closed = must_close;
        match handle_history_deletions_decision(for_all_history, deleted_url_ids, deleted_visit_ids)
        {
            HistoryDeletionsDecision::DeleteAllData => {
                outcome.deleted_all = true;
                let mut planned: Vec<&'static str> = Vec::new();
                // قرار نتيجة الحذف الكلي المترجم بترتيب
                // عبارتيه؛ التنفيذ هنا ذاكري والعبارات
                // مخططة لربط SQLite لاحقًا.
                let _planned_success = delete_all_data_result(true, true, |statement| {
                    // توقيع القرار `FnMut(&str)`؛ نعيد ربط
                    // العبارة بثابتها المترجم نفسه.
                    planned.push(match statement {
                        SQL_DELETE_FROM_PASSAGES => SQL_DELETE_FROM_PASSAGES,
                        _ => SQL_DELETE_FROM_EMBEDDINGS,
                    });
                    true
                });
                outcome.planned_delete_statements = planned;
                outcome.rows_removed = self.stored.len();
                self.stored.clear();
            }
            HistoryDeletionsDecision::DeleteByIds { url_ids, visit_ids } => {
                for url_id in &url_ids {
                    outcome
                        .planned_delete_statements
                        .push(SQL_DELETE_FROM_PASSAGES_BY_URL);
                    outcome
                        .planned_delete_statements
                        .push(SQL_DELETE_FROM_EMBEDDINGS_BY_URL);
                    if self.stored.remove(url_id).is_some() {
                        outcome.rows_removed += 1;
                    }
                }
                for visit_id in &visit_ids {
                    outcome
                        .planned_delete_statements
                        .push(SQL_DELETE_FROM_PASSAGES_BY_VISIT);
                    outcome
                        .planned_delete_statements
                        .push(SQL_DELETE_FROM_EMBEDDINGS_BY_VISIT);
                    let before = self.stored.len();
                    self.stored
                        .retain(|_, visit| visit.data.visit_id != *visit_id);
                    outcome.rows_removed += before - self.stored.len();
                }
                outcome.deleted_url_ids = url_ids;
                outcome.deleted_visit_ids = visit_ids;
            }
        }
        self.rebuild_vectors();
        if must_close {
            self.sql.close();
        }
        outcome
    }

    /// بيانات URL مخزّنة عبر تجميع القاعدة المترجم
    /// (مقاطع + blob تضمينات مسلسل محليًا)؛ عبارتا
    /// الاختيار المخططتان ترجعان معها للمضيف.
    pub fn stored_url_data(&self, url_id: UrlId) -> Option<(UrlData, Vec<&'static str>)> {
        let visit = self.stored.get(&url_id)?;
        // build_embeddings_value يوقف عند تضمين غائب،
        // فلا يُنادى إلا باكتمالها؛ وإلا blob غائب كما
        // فشل قراءة التضمينات في الأصل.
        let embeddings_blob = if !visit.data.passage_embeddings.is_empty()
            && visit.data.passage_embeddings.iter().all(Option::is_some)
        {
            build_embeddings_value(&visit.data, self.sql.get_embedding_dimensions())
                .map(|value| value.serialize_as_string())
        } else {
            None
        };
        let data = assemble_url_data(
            url_id,
            visit.data.visit_id,
            visit.data.visit_time,
            Some(visit.data.passages.clone()),
            embeddings_blob.as_deref(),
        )?;
        Some((data, vec![SQL_SELECT_PASSAGES, SQL_SELECT_EMBEDDINGS]))
    }

    /// صفوف مقاطع بلا تضمينات كاملة لإعادة البناء،
    /// بتجميع القاعدة المترجم وعبارته المخططة.
    pub fn passages_without_embeddings(&self) -> (Vec<UrlData>, &'static str) {
        let rows = self
            .stored
            .values()
            .filter(|visit| visit.data.passage_embeddings.iter().any(Option::is_none))
            .filter_map(|visit| {
                assemble_passages_without_embeddings_row(
                    visit.data.url_id,
                    visit.data.visit_id,
                    visit.data.visit_time,
                    Some(visit.data.passages.clone()),
                )
            })
            .collect();
        (rows, SQL_SELECT_PASSAGES_WITHOUT_EMBEDDINGS)
    }

    /// مسح مكرر صفوف القاعدة على المرآة: بناء SQL
    /// المكرر المترجم وتصنيف كل صف بقراره وإحصاءاته.
    /// يرجع SQL المخطط وعدد بارامتراته والصفوف المعطاة
    /// وإحصاءات التخطي.
    pub fn scan_stored_rows(
        &mut self,
        time_range_start: Option<Time>,
        url_id_filter: &[UrlId],
    ) -> (String, usize, Vec<UrlData>, RowDataIteratorStats) {
        let (sql, param_count) = self
            .sql
            .begin_row_data_iterator(time_range_start, url_id_filter);
        self.sql.check_iteration_statement();
        let dimensions = self.sql.get_embedding_dimensions();
        let mut stats = RowDataIteratorStats::default();
        let mut rows = Vec::new();
        for visit in self.stored.values() {
            if time_range_start.is_some_and(|start| visit.data.visit_time < start) {
                continue;
            }
            if !url_id_filter.is_empty() && !url_id_filter.contains(&visit.data.url_id) {
                continue;
            }
            let embeddings_blob = if visit.data.passage_embeddings.iter().all(Option::is_some)
                && !visit.data.passage_embeddings.is_empty()
            {
                build_embeddings_value(&visit.data, dimensions)
                    .map(|value| value.serialize_as_string())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            if let Some(data) = classify_iterator_row(
                &mut stats,
                visit.data.url_id,
                visit.data.visit_id,
                visit.data.visit_time,
                Some(visit.data.passages.clone()),
                &embeddings_blob,
            ) {
                // تجميع صف النطاق الزمني المترجم على
                // الصف المصنّف نفسه تأكيدًا لشكله.
                rows.push(assemble_time_range_row(
                    data.url_id,
                    data.visit_id,
                    data.visit_time,
                    Some(data.passages.clone()),
                    &embeddings_blob,
                ));
            }
        }
        self.sql.end_row_data_iterator();
        (sql, param_count, rows, stats)
    }

    /// إغلاق الخدمة: إلغاء المعلّق وإغلاق حالة القاعدة.
    pub fn shutdown(&mut self) -> HistoryEmbeddingsGate {
        if self.shutdown {
            return HistoryEmbeddingsGate::Shutdown;
        }
        self.pending = None;
        self.sql.close();
        self.shutdown = true;
        HistoryEmbeddingsGate::Applied
    }

    /// توزيع حدث بروفايل على مساره typed.
    pub fn on_event(
        &mut self,
        event: ProfileHistoryEmbeddingsEvent,
    ) -> ProfileHistoryEmbeddingsOutcome {
        match event {
            ProfileHistoryEmbeddingsEvent::EmbedderMetadataProvided {
                metadata,
                stored_model_version,
                stored_embeddings_data_version,
            } => ProfileHistoryEmbeddingsOutcome::EmbedderMetadata(self.on_embedder_metadata(
                metadata,
                stored_model_version,
                stored_embeddings_data_version,
            )),
            ProfileHistoryEmbeddingsEvent::VisitPassagesStored {
                visit,
                url,
                title,
                passages,
                embeddings,
            } => ProfileHistoryEmbeddingsOutcome::StorePassages(
                self.on_visit_passages(visit, url, title, passages, embeddings),
            ),
            ProfileHistoryEmbeddingsEvent::PassagesEmbeddingsComputed { url_id, embeddings } => {
                ProfileHistoryEmbeddingsOutcome::StorePassages(
                    self.on_passages_embeddings_computed(url_id, embeddings),
                )
            }
            ProfileHistoryEmbeddingsEvent::SearchRequested {
                query,
                count,
                time_range_start,
                url_id_filter,
                previous_session,
            } => ProfileHistoryEmbeddingsOutcome::BeginSearch(self.begin_search(
                query,
                count,
                time_range_start,
                url_id_filter,
                previous_session,
            )),
            ProfileHistoryEmbeddingsEvent::QueryEmbeddingComputed {
                job_id,
                succeeded,
                embeddings,
            } => ProfileHistoryEmbeddingsOutcome::Search(
                self.on_query_embedding_computed(job_id, succeeded, embeddings),
            ),
            ProfileHistoryEmbeddingsEvent::HistoryDeleted {
                for_all_history,
                deleted_url_ids,
                deleted_visit_ids,
            } => ProfileHistoryEmbeddingsOutcome::Deletions(self.on_history_deletions(
                for_all_history,
                deleted_url_ids,
                deleted_visit_ids,
            )),
            ProfileHistoryEmbeddingsEvent::Shutdown => ProfileHistoryEmbeddingsOutcome::Shutdown {
                gate: self.shutdown(),
            },
        }
    }

    pub fn snapshot(&self) -> ProfileHistoryEmbeddingsSnapshot {
        ProfileHistoryEmbeddingsSnapshot {
            feature_name: HISTORY_EMBEDDINGS_FEATURE_NAME,
            enabled: self.config.enabled,
            shutdown: self.shutdown,
            history_service_present: self.config.history_service_present,
            database_name: HISTORY_EMBEDDINGS_NAME,
            database_version: CURRENT_DATABASE_VERSION,
            lowest_supported_database_version: LOWEST_SUPPORTED_DATABASE_VERSION,
            embeddings_data_version: EMBEDDINGS_DATA_VERSION,
            model_version_key: KEY_MODEL_VERSION,
            embeddings_data_version_key: KEY_EMBEDDINGS_DATA_VERSION,
            storage_dir: self.sql.storage_dir.clone(),
            database_init_status: self.sql.db_init_status,
            has_encryptor: self.sql.has_encryptor,
            embedder_model_version: self.sql.embedder_metadata.map(|m| m.model_version),
            embedding_dimensions: self.sql.get_embedding_dimensions(),
            stored_url_count: self.stored.len(),
            stored_passage_count: self
                .stored
                .values()
                .map(|visit| visit.data.passages.passages_size())
                .sum(),
            stored_embedding_count: self
                .stored
                .values()
                .flat_map(|visit| visit.data.passage_embeddings.iter())
                .filter(|embedding| embedding.is_some())
                .count(),
            urls_without_embeddings: self.passages_without_embeddings().0.len(),
            pending_job_id: self.pending.as_ref().map(|pending| pending.job_id),
            query_filtered_histogram: QUERY_FILTERED_HISTOGRAM,
            query_filtered_samples: self.query_filtered_samples.clone(),
            database_initialized_samples: self.database_initialized_samples.clone(),
            last_completion_metrics: self.last_completion_metrics,
            page_embeddings_priority: PAGE_EMBEDDINGS_DEFAULT_PRIORITY,
            page_embeddings_usage_mode: PAGE_EMBEDDINGS_USAGE_MODE,
        }
    }
}

thread_local! {
    /// خدمة تضمينات سجل البروفايل على خيط الواجهة
    /// (حالة القاعدة تفحص خيط منشئها كما sequence
    /// الأصل، فلا تعيش في حالة عامة متنقلة).
    static SERVICE: RefCell<ProfileHistoryEmbeddings> =
        RefCell::new(ProfileHistoryEmbeddings::default());
}

/// ضبط خدمة البروفايل الخيطية بإعداد المضيف (تفعيل
/// الـfeature وحضور خدمة السجل ومجلد التخزين)؛
/// الافتراضي معطّل بلا خدمة سجل فلا يعمل وحده.
/// يستبدل الخدمة كلها فلا يبقى حالة من إعداد سابق.
pub fn configure(config: ProfileHistoryEmbeddingsConfig) {
    SERVICE.with(|service| {
        *service.borrow_mut() = ProfileHistoryEmbeddings::new(config);
    });
}

/// تشغيل دالة على خدمة البروفايل الخيطية.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileHistoryEmbeddings) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// حدث بروفايل إلى الخدمة الخيطية.
pub fn on_event(event: ProfileHistoryEmbeddingsEvent) -> ProfileHistoryEmbeddingsOutcome {
    with_service(|service| service.on_event(event))
}

/// لقطة الخدمة الخيطية الحالية.
pub fn snapshot() -> ProfileHistoryEmbeddingsSnapshot {
    with_service(|service| service.snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;
    // جزيرة الاختبار في الأصل: تُستعمل هنا فقط، ولا
    // يصلها بناء الإنتاج (لا استيراد خارج هذا النطاق).
    use onyx_rust_history_embeddings::fake_history_embeddings_search::FakeHistoryEmbeddingsSearch;
    use onyx_rust_history_embeddings::history_embeddings_search::HistoryEmbeddingsSearch;

    fn enabled_service() -> ProfileHistoryEmbeddings {
        // عتبة صريحة حتى لا تعتمد النتائج على بيانات
        // نموذج وصفية (find_nearest تقرأ حدّ كلمات
        // المقطع من الحالة العامة المترجمة، افتراضيها 5).
        let parameters = FeatureParameters {
            search_score_threshold: 0.5,
            search_word_match_score_threshold: 0.2,
            ..FeatureParameters::default()
        };
        let mut service = ProfileHistoryEmbeddings::new(ProfileHistoryEmbeddingsConfig {
            enabled: true,
            storage_dir: "/profile".to_string(),
            history_service_present: true,
            feature_parameters: parameters,
            session_seed: 7,
        });
        let outcome = service.on_embedder_metadata(EmbedderMetadata::new(1, 3, 512), 1, 1);
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::Applied);
        assert!(outcome.database_initialized);
        assert_eq!(outcome.planned_schema_statements.len(), 4);
        assert_eq!(outcome.delete_embeddings_decision, Some((false, false)));
        assert_eq!(outcome.embedding_dimensions, 3);
        service
    }

    fn store_visit(service: &mut ProfileHistoryEmbeddings, url_id: UrlId, embedding: Vec<f32>) {
        let outcome = service.on_visit_passages(
            VisitMetadata {
                url_id,
                visit_id: url_id * 10,
                visit_time: Time::from_micros(1_000_000),
            },
            format!("https://example.com/{url_id}"),
            format!("title {url_id}"),
            vec!["rust browser history search passage".to_string()],
            vec![Some(Embedding::new(embedding))],
        );
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::Applied);
        assert_eq!(outcome.passages_stored, 1);
        assert_eq!(outcome.embeddings_stored, 1);
        assert!(outcome.rebuild_passages.is_empty());
        assert_eq!(outcome.planned_insert_statements.len(), 2);
        assert!(outcome.embeddings_blob_bytes > 0);
    }

    #[test]
    fn disabled_and_absent_history_are_explicit_gates() {
        let mut service = ProfileHistoryEmbeddings::default();
        let outcome = service.on_embedder_metadata(EmbedderMetadata::new(1, 3, 512), 1, 1);
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::FeatureDisabled);
        let snapshot = service.snapshot();
        assert_eq!(snapshot.feature_name, "HistoryEmbeddings");
        assert!(!snapshot.enabled);
        assert_eq!(snapshot.database_name, "HistoryEmbeddings");
        assert_eq!(snapshot.stored_url_count, 0);
    }

    #[test]
    fn store_search_and_filter_through_translated_service() {
        let mut service = enabled_service();
        store_visit(&mut service, 1, vec![1.0, 0.0, 0.0]);
        store_visit(&mut service, 2, vec![0.0, 1.0, 0.0]);
        // بحث بمرحلتيه كما حدثا المضيف.
        let begun = service.begin_search("rust browser".to_string(), 10, None, Vec::new(), None);
        assert_eq!(begun.gate, HistoryEmbeddingsGate::Applied);
        assert_eq!(begun.query_filtered, QueryFiltered::NotFiltered);
        assert_eq!(begun.query_terms, vec!["rust", "browser"]);
        assert_eq!(begun.score_threshold, 0.5);
        let outcome = service.on_query_embedding_computed(
            begun.job_id,
            true,
            vec![Embedding::new(vec![1.0, 0.0, 0.0])],
        );
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::Applied);
        assert!(outcome.completed);
        assert_eq!(outcome.searched_url_count, 2);
        assert_eq!(outcome.rows.len(), 1);
        assert_eq!(outcome.rows[0].url_id, 1);
        assert_eq!(outcome.rows[0].url, "https://example.com/1");
        assert!(outcome.rows[0].score > 0.5);
        assert!(outcome.rows[0].embedding_score_sufficient);
        assert_eq!(
            outcome.rows[0].best_passage,
            "rust browser history search passage"
        );
        assert_eq!(outcome.metrics.num_urls_matched, 1);
        assert_eq!(outcome.result.scored_url_rows.len(), 1);
        assert!(!outcome.result.session_id.is_empty());
        let snapshot = service.snapshot();
        assert_eq!(snapshot.stored_url_count, 2);
        assert_eq!(snapshot.stored_embedding_count, 2);
        assert_eq!(snapshot.database_initialized_samples, vec![true]);
        assert_eq!(
            snapshot.query_filtered_samples,
            vec![QueryFiltered::NotFiltered]
        );
    }

    #[test]
    fn query_gates_filter_short_non_ascii_and_stale_jobs() {
        let mut service = enabled_service();
        let short = service.begin_search("rust".to_string(), 10, None, Vec::new(), None);
        assert_eq!(short.gate, HistoryEmbeddingsGate::QueryTooShort);
        let filtered = service.begin_search("بحث تاريخ".to_string(), 10, None, Vec::new(), None);
        assert_eq!(filtered.gate, HistoryEmbeddingsGate::QueryFiltered);
        assert_eq!(filtered.query_filtered, QueryFiltered::FilteredNotAscii);
        let begun = service.begin_search("rust browser".to_string(), 10, None, Vec::new(), None);
        // مهمة غريبة وفشل حساب كلاهما تجاهل مترجم.
        let stale = service.on_query_embedding_computed(
            begun.job_id + 99,
            true,
            vec![Embedding::new(vec![1.0, 0.0, 0.0])],
        );
        assert_eq!(
            stale.gate,
            HistoryEmbeddingsGate::StaleOrFailedQueryEmbedding
        );
        let failed = service.on_query_embedding_computed(begun.job_id, false, Vec::new());
        assert_eq!(
            failed.gate,
            HistoryEmbeddingsGate::StaleOrFailedQueryEmbedding
        );
        // المعلّق باقٍ بعد التجاهلين ويكمل بعدّ خاطئ
        // كبوابة لا إيقاف CHECK.
        let wrong_count = service.on_query_embedding_computed(
            begun.job_id,
            true,
            vec![
                Embedding::new(vec![1.0, 0.0, 0.0]),
                Embedding::new(vec![0.0, 1.0, 0.0]),
            ],
        );
        assert_eq!(
            wrong_count.gate,
            HistoryEmbeddingsGate::QueryEmbeddingCountMismatch
        );
    }

    #[test]
    fn rebuild_flow_and_sql_database_reads() {
        let mut service = enabled_service();
        let outcome = service.on_visit_passages(
            VisitMetadata {
                url_id: 3,
                visit_id: 30,
                visit_time: Time::from_micros(2_000_000),
            },
            "https://example.com/3".to_string(),
            "title 3".to_string(),
            vec!["passage without embedding yet here".to_string()],
            vec![None],
        );
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::Applied);
        assert_eq!(outcome.embeddings_stored, 0);
        assert_eq!(outcome.rebuild_passages.len(), 1);
        let (without, statement) = service.passages_without_embeddings();
        assert_eq!(without.len(), 1);
        assert!(statement.contains("NOT IN"));
        // أبعاد خاطئة بوابة لا إيقاف بناء blob.
        let bad = service.on_passages_embeddings_computed(3, vec![Embedding::new(vec![1.0])]);
        assert_eq!(bad.gate, HistoryEmbeddingsGate::EmbeddingDimensionMismatch);
        let merged =
            service.on_passages_embeddings_computed(3, vec![Embedding::new(vec![1.0, 0.0, 0.0])]);
        assert_eq!(merged.gate, HistoryEmbeddingsGate::Applied);
        assert_eq!(merged.embeddings_stored, 1);
        let (data, statements) = service.stored_url_data(3).expect("stored row");
        assert_eq!(data.passage_embeddings.len(), 1);
        assert_eq!(statements.len(), 2);
        let (sql, param_count, rows, stats) =
            service.scan_stored_rows(Some(Time::from_micros(0)), &[3]);
        assert!(sql.contains("WHERE TRUE"));
        assert_eq!(param_count, 2);
        assert_eq!(rows.len(), 1);
        assert_eq!(stats.yielded, 1);
        assert_eq!(stats.skipped_mismatches, 0);
    }

    #[test]
    fn deletions_by_id_and_all_with_planned_statements() {
        let mut service = enabled_service();
        store_visit(&mut service, 1, vec![1.0, 0.0, 0.0]);
        store_visit(&mut service, 2, vec![0.0, 1.0, 0.0]);
        let by_id = service.on_history_deletions(false, vec![1], vec![20]);
        assert_eq!(by_id.gate, HistoryEmbeddingsGate::Applied);
        assert_eq!(by_id.rows_removed, 2);
        assert_eq!(by_id.planned_delete_statements.len(), 4);
        assert!(!by_id.forced_init_then_closed);
        assert_eq!(service.snapshot().stored_url_count, 0);
        store_visit(&mut service, 4, vec![1.0, 0.0, 0.0]);
        let all = service.on_history_deletions(true, Vec::new(), Vec::new());
        assert!(all.deleted_all);
        assert_eq!(all.rows_removed, 1);
        assert_eq!(
            all.planned_delete_statements,
            vec!["DELETE FROM passages;", "DELETE FROM embeddings;"]
        );
    }

    #[test]
    fn forced_init_deletion_without_embedder_then_close() {
        // حذف قبل أي بيانات مضمّن: فرض تهيئة ثم إغلاق
        // كما عقد الأصل، ولو الـfeature معطّلة.
        let mut service = ProfileHistoryEmbeddings::new(ProfileHistoryEmbeddingsConfig {
            enabled: false,
            storage_dir: "/profile".to_string(),
            history_service_present: true,
            ..ProfileHistoryEmbeddingsConfig::default()
        });
        let outcome = service.on_history_deletions(true, Vec::new(), Vec::new());
        assert_eq!(outcome.gate, HistoryEmbeddingsGate::Applied);
        assert!(outcome.forced_init_then_closed);
        assert_eq!(service.snapshot().database_init_status, None);
    }

    #[test]
    fn model_version_change_decides_delete_embeddings() {
        let parameters = FeatureParameters {
            search_score_threshold: 0.5,
            ..FeatureParameters::default()
        };
        let mut service = ProfileHistoryEmbeddings::new(ProfileHistoryEmbeddingsConfig {
            enabled: true,
            storage_dir: "/profile".to_string(),
            history_service_present: true,
            feature_parameters: parameters,
            session_seed: 0,
        });
        // إصدار مخزن أقدم من إصدار المضمّن: قرار حذف.
        let outcome = service.on_embedder_metadata(EmbedderMetadata::new(2, 3, 512), 1, 1);
        assert_eq!(outcome.delete_embeddings_decision, Some((true, false)));
        store_visit(&mut service, 1, vec![1.0, 0.0, 0.0]);
        // ضبط ثانٍ بوابة لا إيقاف SetEmbedderMetadata.
        let again = service.on_embedder_metadata(EmbedderMetadata::new(2, 3, 512), 2, 1);
        assert_eq!(
            again.gate,
            HistoryEmbeddingsGate::EmbedderMetadataAlreadySet
        );
    }

    #[test]
    fn fake_search_is_test_only_and_matches_row_shape() {
        // الوهمي المترجم يغذّي صفوفًا مضبوطة لاختبارات
        // الأدوات؛ هنا يتحقق شكل صفه قصاد صف خدمتنا
        // وترشيح الإكمال المترجم عليه.
        let now = Time::from_micros(2_000_000);
        let row = FakeHistoryEmbeddingsSearch::make_row(
            7,
            "https://example.com/7".to_string(),
            "title 7".to_string(),
            now,
            0.9,
            now,
        );
        let mut fake = FakeHistoryEmbeddingsSearch::new();
        assert!(fake.is_alive());
        fake.set_scored_rows(vec![row]);
        let mut received: Vec<SearchResult> = Vec::new();
        let stub = fake.search(
            None,
            "rust browser".to_string(),
            None,
            5,
            vec![7],
            &mut |result: SearchResult| received.push(result),
        );
        assert!(stub.session_id.is_empty());
        assert_eq!(fake.last_query(), "rust browser");
        assert_eq!(fake.last_count(), 5);
        assert_eq!(fake.last_url_id_filter(), &[7]);
        assert_eq!(received.len(), 1);
        let (kept, metrics, _) =
            filter_scored_url_rows(received[0].scored_url_rows.clone(), 5, 0.5, 0.2);
        assert_eq!(kept.len(), 1);
        assert_eq!(metrics.num_urls_matched, 1);
        fake.invalidate_weak_ptrs();
        assert!(!fake.is_alive());
    }

    #[test]
    fn event_dispatch_and_shutdown_gate() {
        let mut service = enabled_service();
        let outcome = service.on_event(ProfileHistoryEmbeddingsEvent::Shutdown);
        assert!(matches!(
            outcome,
            ProfileHistoryEmbeddingsOutcome::Shutdown {
                gate: HistoryEmbeddingsGate::Applied
            }
        ));
        let begun = service.begin_search("rust browser".to_string(), 10, None, Vec::new(), None);
        assert_eq!(begun.gate, HistoryEmbeddingsGate::Shutdown);
    }
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileHistoryEmbeddings;

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileHistoryEmbeddings {
    const SECTION: &'static str = "history_embeddings";

    fn export_persisted_state(&self) -> serde_json::Value {
        // صفوف الزيارات المخزنة (رابط/عنوان/مقاطع/
        // تضمينات) وبيانات المضمّن الوصفية وحالة تهيئة
        // القاعدة وعدّادات/عينات المقاييس. بيانات
        // بروفايل حساسة (سجل تصفح) في ملف 0600.
        // البحث المعلّق وبذرة الجلسة وإعدادات المضيف
        // وحالة الإغلاق ذاكرية؛ لا SQLite ولا نموذج
        // تضمين يُدّعى هنا.
        serde_json::json!({
            "visits": self.stored.values().take(1000).map(|visit| {
                serde_json::json!({
                    "url_id": visit.data.url_id,
                    "visit_id": visit.data.visit_id,
                    "visit_time_micros": visit.data.visit_time.micros(),
                    "last_visit_micros": visit.last_visit.micros(),
                    "url": visit.url,
                    "title": visit.title,
                    "passages": visit.data.passages.passages.iter()
                        .take(200).collect::<Vec<_>>(),
                    "embeddings": visit.data.passage_embeddings.iter()
                        .take(200).map(|embedding| {
                            embedding.as_ref().map(|embedding| {
                                serde_json::json!({
                                    "word_count": embedding.word_count,
                                    "data": embedding.embedding.get_data()
                                        .iter().take(4096).collect::<Vec<_>>(),
                                })
                            })
                        }).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "embedder_metadata": self.sql.embedder_metadata.as_ref().map(|meta| {
                serde_json::json!({
                    "model_version": meta.model_version,
                    "output_size": meta.output_size,
                    "input_window_size": meta.input_window_size,
                    "search_score_threshold": meta.search_score_threshold,
                })
            }),
            "db_init_status": self.sql.db_init_status.map(|status| match status {
                InitStatus::InitOk => "ok",
                InitStatus::InitFailure => "failure",
            }),
            "has_encryptor": self.sql.has_encryptor,
            "next_job_id": self.next_job_id,
            "session_sequence": self.session_sequence,
            "query_filtered_samples": self.query_filtered_samples.iter()
                .take(4096).map(|sample| *sample as i32).collect::<Vec<_>>(),
            "database_initialized_samples":
                self.database_initialized_samples.iter()
                    .take(4096).collect::<Vec<_>>(),
            "last_completion_metrics": self.last_completion_metrics.as_ref()
                .map(|metrics| serde_json::json!({
                    "num_urls_discarded_for_low_score":
                        metrics.num_urls_discarded_for_low_score,
                    "num_urls_added_by_word_match":
                        metrics.num_urls_added_by_word_match,
                    "num_urls_kept_by_word_match":
                        metrics.num_urls_kept_by_word_match,
                    "num_urls_matched": metrics.num_urls_matched,
                })),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{
            state_array, state_bool, state_f64, state_i64, state_str, state_u64,
        };
        let mut applied = 0;
        if let Some(visits) = state_array(state, "visits") {
            let mut stored = BTreeMap::new();
            let mut vectors = VectorDatabaseInMemory::new();
            let mut vector_dim: Option<usize> = None;
            let mut vectors_started = false;
            for visit in visits.iter().take(1000) {
                let (Some(url_id), Some(url)) =
                    (state_i64(visit, "url_id"), state_str(visit, "url"))
                else {
                    continue;
                };
                if url.len() > 8192 {
                    continue;
                }
                let passages: Vec<String> = state_array(visit, "passages")
                    .map(|items| {
                        items
                            .iter()
                            .take(200)
                            .filter_map(serde_json::Value::as_str)
                            .filter(|text| text.len() <= 65_536)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let embeddings: Vec<Option<PassageEmbedding>> = state_array(visit, "embeddings")
                    .map(|items| {
                        items
                            .iter()
                            .take(200)
                            .map(|item| {
                                if item.is_null() {
                                    return None;
                                }
                                let data: Vec<f32> = item
                                    .get("data")
                                    .and_then(serde_json::Value::as_array)
                                    .map(|values| {
                                        values
                                            .iter()
                                            .take(4096)
                                            .filter_map(serde_json::Value::as_f64)
                                            .filter(|v| v.is_finite())
                                            .map(|v| v as f32)
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                if data.is_empty() {
                                    return None;
                                }
                                Some(PassageEmbedding::new(
                                    Embedding::new(data),
                                    item.get("word_count")
                                        .and_then(serde_json::Value::as_u64)
                                        .and_then(|v| usize::try_from(v).ok())
                                        .unwrap_or(0),
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if passages.len() != embeddings.len() {
                    continue;
                }
                let mut data = UrlData::new(
                    url_id,
                    state_i64(visit, "visit_id").unwrap_or(0),
                    Time::from_micros(state_i64(visit, "visit_time_micros").unwrap_or(0)),
                );
                data.passages.passages = passages;
                data.passage_embeddings = embeddings;
                // قاعدة المتجهات تؤكد تساوي الأبعاد بـ
                // assert؛ لا نغذّيها ما قد يوقف العملية
                // من ملف مُلاعب به، والصف يبقى في المرآة.
                let dims: Vec<usize> = data
                    .passage_embeddings
                    .iter()
                    .flatten()
                    .map(|embedding| embedding.embedding.get_data().len())
                    .collect();
                let first_present = data
                    .passage_embeddings
                    .first()
                    .is_some_and(|embedding| embedding.is_some());
                let uniform = dims.iter().all(|dim| Some(*dim) == dims.first().copied());
                let compatible = uniform
                    && match (vectors_started, vector_dim, dims.first()) {
                        (false, _, _) => true,
                        (true, Some(expected), Some(dim)) => first_present && *dim == expected,
                        (true, Some(_), None) => true,
                        (true, None, Some(_)) => false,
                        (true, None, None) => true,
                    };
                if compatible {
                    if !vectors_started {
                        vector_dim = dims.first().copied();
                        vectors_started = true;
                    }
                    vectors.add_url_data(data.clone());
                }
                stored.insert(
                    url_id,
                    StoredVisit {
                        url: url.to_string(),
                        title: state_str(visit, "title").unwrap_or_default().to_string(),
                        last_visit: Time::from_micros(
                            state_i64(visit, "last_visit_micros").unwrap_or(0),
                        ),
                        data,
                    },
                );
            }
            applied += stored.len();
            self.stored = stored;
            self.vectors = vectors;
        }
        if let Some(meta) = state.get("embedder_metadata") {
            self.sql.embedder_metadata = if meta.is_null() {
                None
            } else {
                match (
                    state_i64(meta, "model_version"),
                    state_u64(meta, "output_size").and_then(|v| usize::try_from(v).ok()),
                    state_u64(meta, "input_window_size").and_then(|v| u32::try_from(v).ok()),
                ) {
                    (Some(model_version), Some(output_size), Some(input_window_size)) => {
                        Some(EmbedderMetadata {
                            model_version,
                            output_size,
                            input_window_size,
                            search_score_threshold: state_f64(meta, "search_score_threshold"),
                        })
                    }
                    _ => None,
                }
            };
            applied += 1;
        }
        if let Some(status) = state.get("db_init_status") {
            self.sql.db_init_status = match status.as_str() {
                Some("ok") => Some(InitStatus::InitOk),
                Some("failure") => Some(InitStatus::InitFailure),
                _ => None,
            };
            applied += 1;
        }
        if let Some(has_encryptor) = state_bool(state, "has_encryptor") {
            self.sql.has_encryptor = has_encryptor;
            applied += 1;
        }
        if let Some(next) = state_u64(state, "next_job_id") {
            self.next_job_id = next.max(1);
            applied += 1;
        }
        if let Some(sequence) = state_u64(state, "session_sequence") {
            self.session_sequence = sequence;
            applied += 1;
        }
        if let Some(samples) = state_array(state, "query_filtered_samples") {
            self.query_filtered_samples = samples
                .iter()
                .take(4096)
                .filter_map(serde_json::Value::as_i64)
                .filter_map(|value| match value {
                    0 => Some(QueryFiltered::NotFiltered),
                    1 => Some(QueryFiltered::FilteredNotAscii),
                    2 => Some(QueryFiltered::FilteredPhraseMatch),
                    3 => Some(QueryFiltered::FilteredTermMatch),
                    4 => Some(QueryFiltered::FilteredOneWordHashMatch),
                    5 => Some(QueryFiltered::FilteredTwoWordHashMatch),
                    _ => None,
                })
                .collect();
            applied += 1;
        }
        if let Some(samples) = state_array(state, "database_initialized_samples") {
            self.database_initialized_samples = samples
                .iter()
                .take(4096)
                .filter_map(serde_json::Value::as_bool)
                .collect();
            applied += 1;
        }
        if let Some(metrics) = state.get("last_completion_metrics") {
            let field = |key: &str| {
                state_u64(metrics, key)
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(0)
            };
            self.last_completion_metrics = if metrics.is_null() {
                None
            } else {
                Some(SearchCompletionMetrics {
                    num_urls_discarded_for_low_score: field("num_urls_discarded_for_low_score"),
                    num_urls_added_by_word_match: field("num_urls_added_by_word_match"),
                    num_urls_kept_by_word_match: field("num_urls_kept_by_word_match"),
                    num_urls_matched: field("num_urls_matched"),
                })
            };
            applied += 1;
        }
        applied
    }
}
