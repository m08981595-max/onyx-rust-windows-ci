//! أحداث ads/ai-chat في موجة 13أ عبر خدمة البروفايل.

use std::time::Duration;

use onyx_rust_ads::brave_ads_mojom_db::{
    DbActionInfo, DbActionType, DbBindColumnType, DbColumnValueUnion, DbRowInfo, DbTransactionInfo,
};
use onyx_rust_ads::database_column_util::{
    bind_column, bind_column_bool, bind_column_double, bind_column_int, bind_column_int64,
    bind_column_string, build_bind_column_placeholders, column_bool, column_double, column_int,
    column_int64, column_string, create_row, SqlStatementBoundary,
};
use onyx_rust_ads::database_table_util::{
    copy_table_columns_same, create_table_index, delete_table, drop_table, drop_table_index,
    rename_table,
};
use onyx_rust_ads::database_transaction_util::{
    execute, is_transaction_successful, raze, run_transaction,
    run_transaction_for_success_or_failure, vacuum, RunTransactionBoundary,
};
use onyx_rust_ads::random_util::rand_time_delta_with_jitter;
use onyx_rust_ads::string_conversions_util::bool_to_string;
use onyx_rust_ai_chat::browser_constants::{
    capability_string, get_action_menu_list, server_hint_capabilities, ActionMenuStrings,
    K_CLAUDE_HAIKU_MODEL_NAME, K_CLAUDE_SONNET_MODEL_NAME,
    K_MAX_CONTEXT_CHARS_FOR_TITLE_GENERATION, K_MAX_PASSAGE_BYTES_PER_TAB_LIST,
    K_MAX_STREAMED_RESPONSE_BYTES, K_MAX_TITLE_LENGTH, K_TAB_LIST_CHUNK_SIZE,
};
use onyx_rust_ai_chat::browser_types::{
    ActionType, ConversationCapability, PremiumStatus, SearchQuerySummary, Tab,
};
use onyx_rust_ai_chat::browser_utils::{
    get_action_type_question, has_user_opted_in, is_ai_chat_enabled_with_policy,
    is_brave_search_tool, is_premium_status, parse_rewrite_received_data, set_user_opted_in,
};
use onyx_rust_ai_chat::common::{AiChatFeatures, Platform};

use super::{ProfileWave13a, Wave13aGate};

/// نتيجة بناء معاملة قاعدة بيانات Ads محليًا؛
/// تنفيذها عند مدير قاعدة البيانات خادمي/مضيف
/// بوابته NeedsOwnService هنا (لا قاعدة تُفتح في
/// البروفايل)، ونصوص SQL كما قوالب الأصل.
#[derive(Debug, Clone, PartialEq)]
pub struct AdsDatabaseOutcome {
    pub action_sqls: Vec<String>,
    pub should_raze: bool,
    pub should_vacuum: bool,
    pub placeholders: String,
    pub bound_columns: usize,
    pub row_summary: String,
    pub jittered_delay_secs: f64,
    pub enabled_text: String,
    pub gate: Wave13aGate,
}

/// نتيجة حدث مساعد محلي: قرار تفعيل/سياسة وموافقة
/// وسؤال إجراء وقائمة وقدرات؛ النموذج/البحث
/// الخادمي بوابته NeedsOwnService، بلا وجهة Brave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatWave13aOutcome {
    pub enabled: bool,
    pub opted_in: bool,
    pub premium: bool,
    pub server_search_tool: bool,
    pub question: Option<&'static str>,
    pub rewrite_suggestion: Option<String>,
    pub action_groups: usize,
    pub action_entries: usize,
    pub capability_strings: Vec<&'static str>,
    pub server_hint_count: usize,
    pub max_streamed_response_bytes: usize,
    pub tab_chunk_size: usize,
    pub max_passage_bytes_per_tab_list: usize,
    pub title_limits: (u32, u32),
    pub model_names: (&'static str, &'static str),
    pub gate: Wave13aGate,
}

/// حد تنفيذ معاملة عند البروفايل: لا مدير قاعدة
/// بيانات مقابل بعد، فالنتيجة غائبة والبوابة صريحة.
struct NoDatabaseManager;

impl RunTransactionBoundary for NoDatabaseManager {
    fn run_transaction(
        &mut self,
        _transaction: DbTransactionInfo,
    ) -> Option<onyx_rust_ads::brave_ads_mojom_db::DbTransactionResultInfo> {
        None
    }
}

/// بيان SQL محلي مسجِّل لربط الأعمدة وقراءتها كما
/// حد `sql::Statement` عند المضيف.
#[derive(Default)]
struct LocalStatement {
    bound: Vec<String>,
    row: DbRowInfo,
}

impl SqlStatementBoundary for LocalStatement {
    fn bind_int(&mut self, index: i32, value: i32) {
        self.bound.push(format!("int:{index}={value}"));
    }
    fn bind_int64(&mut self, index: i32, value: i64) {
        self.bound.push(format!("int64:{index}={value}"));
    }
    fn bind_double(&mut self, index: i32, value: f64) {
        self.bound.push(format!("double:{index}={value}"));
    }
    fn bind_bool(&mut self, index: i32, value: bool) {
        self.bound.push(format!("bool:{index}={value}"));
    }
    fn bind_string(&mut self, index: i32, value: &str) {
        self.bound.push(format!("string:{index}={value}"));
    }
    fn bind_time(&mut self, index: i32, value: onyx_rust_ads::brave_ads_mojom_db::DbTime) {
        self.bound
            .push(format!("time:{index}={}", value.internal_value));
    }
    fn bind_time_delta(
        &mut self,
        index: i32,
        value: onyx_rust_ads::brave_ads_mojom_db::DbTimeDelta,
    ) {
        self.bound
            .push(format!("timedelta:{index}={}", value.microseconds));
    }
    fn column_int(&self, column: i32) -> i32 {
        column_int(&self.row, column as usize)
    }
    fn column_int64(&self, column: i32) -> i64 {
        column_int64(&self.row, column as usize)
    }
    fn column_double(&self, column: i32) -> f64 {
        column_double(&self.row, column as usize)
    }
    fn column_bool(&self, column: i32) -> bool {
        column_bool(&self.row, column as usize)
    }
    fn column_string(&self, column: i32) -> String {
        column_string(&self.row, column as usize)
    }
    fn column_time(&self, column: i32) -> onyx_rust_ads::brave_ads_mojom_db::DbTime {
        onyx_rust_ads::database_column_util::column_time(&self.row, column as usize)
    }
    fn column_time_delta(&self, column: i32) -> onyx_rust_ads::brave_ads_mojom_db::DbTimeDelta {
        onyx_rust_ads::database_column_util::column_time_delta(&self.row, column as usize)
    }
}

impl ProfileWave13a {
    /// حدث قاعدة بيانات Ads: بناء معاملة (مسح/فهرس/
    /// إدخال بربط/نسخ/إعادة تسمية/حذف/إسقاط/تفريغ)
    /// وربط أعمدة وقراءة صف واهتزاز مؤقت محليًا؛
    /// التنفيذ عند مدير القاعدة بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ads_database_event(
        &mut self,
        table_name: &str,
        columns: &[String],
        row_values: &[DbColumnValueUnion],
        timer_delay_secs: u64,
        rand_double: f64,
        ads_enabled: bool,
    ) -> AdsDatabaseOutcome {
        self.ads_events += 1;

        let mut transaction = DbTransactionInfo::default();
        raze(&mut transaction);
        create_table_index(&mut transaction, table_name, columns);
        execute(
            &mut transaction,
            &format!(
                "INSERT INTO {table_name} VALUES {}",
                build_bind_column_placeholders(columns.len(), 1)
            ),
        );
        copy_table_columns_same(
            &mut transaction,
            table_name,
            &format!("{table_name}_copy"),
            columns,
            false,
        );
        rename_table(
            &mut transaction,
            &format!("{table_name}_copy"),
            &format!("{table_name}_v2"),
        );
        delete_table(&mut transaction, &format!("{table_name}_v2"));
        drop_table_index(
            &mut transaction,
            &format!("{table_name}_{}_index", columns.join("_")),
        );
        drop_table(&mut transaction, &format!("{table_name}_v2"));
        vacuum(&mut transaction);

        // ربط قيم الصف على فعل إدخال ثم ربطها ببيان
        // محلي وقراءتها صفًا كما حد المضيف.
        let mut action = DbActionInfo {
            action_type: DbActionType::ExecuteWithBindings,
            ..Default::default()
        };
        for (index, value) in row_values.iter().enumerate() {
            let index = index as i32;
            match value {
                DbColumnValueUnion::IntValue(v) => bind_column_int(&mut action, index, *v),
                DbColumnValueUnion::Int64Value(v) => bind_column_int64(&mut action, index, *v),
                DbColumnValueUnion::DoubleValue(v) => bind_column_double(&mut action, index, *v),
                DbColumnValueUnion::BoolValue(v) => bind_column_bool(&mut action, index, *v),
                DbColumnValueUnion::StringValue(v) => bind_column_string(&mut action, index, v),
                DbColumnValueUnion::TimeValue(v) => {
                    onyx_rust_ads::database_column_util::bind_column_time(&mut action, index, *v)
                }
                DbColumnValueUnion::TimeDeltaValue(v) => {
                    onyx_rust_ads::database_column_util::bind_column_time_delta(
                        &mut action,
                        index,
                        *v,
                    )
                }
            }
        }
        let mut statement = LocalStatement {
            bound: Vec::new(),
            row: DbRowInfo {
                column_values_union: row_values.to_vec(),
            },
        };
        for column in &action.bind_columns {
            bind_column(&mut statement, column);
        }
        let bind_types: Vec<DbBindColumnType> = row_values
            .iter()
            .map(|value| match value {
                DbColumnValueUnion::IntValue(_) => DbBindColumnType::Int,
                DbColumnValueUnion::Int64Value(_) => DbBindColumnType::Int64,
                DbColumnValueUnion::DoubleValue(_) => DbBindColumnType::Double,
                DbColumnValueUnion::BoolValue(_) => DbBindColumnType::Bool,
                DbColumnValueUnion::StringValue(_) => DbBindColumnType::String,
                DbColumnValueUnion::TimeValue(_) => DbBindColumnType::Time,
                DbColumnValueUnion::TimeDeltaValue(_) => DbBindColumnType::TimeDelta,
            })
            .collect();
        let row = create_row(&statement, &bind_types);
        let row_summary = format!(
            "bound={} row_columns={}",
            statement.bound.len(),
            row.column_values_union.len()
        );

        let action_sqls = transaction
            .actions
            .iter()
            .filter_map(|action| action.sql.clone())
            .collect();
        let should_raze = transaction.should_raze;
        let should_vacuum = transaction.should_vacuum;

        // التنفيذ بلا مدير مقابل: نتيجة غائبة ونجاح
        // كاذب لا يُدّعى، والبوابة صريحة.
        let mut boundary = NoDatabaseManager;
        let result = run_transaction(&mut boundary, transaction.clone());
        debug_assert!(!is_transaction_successful(result.as_ref()));
        debug_assert!(!run_transaction_for_success_or_failure(
            &mut boundary,
            transaction,
        ));

        let mut rand = || rand_double;
        let jittered =
            rand_time_delta_with_jitter(Duration::from_secs(timer_delay_secs), &mut rand, None);

        AdsDatabaseOutcome {
            action_sqls,
            should_raze,
            should_vacuum,
            placeholders: build_bind_column_placeholders(columns.len(), 2),
            bound_columns: action.bind_columns.len(),
            row_summary,
            jittered_delay_secs: jittered.as_secs_f64(),
            enabled_text: bool_to_string(ads_enabled),
            gate: Wave13aGate::NeedsOwnService,
        }
    }

    /// حدث مساعد: قرار تفعيل وموافقة مستخدم وإجراء
    /// سياق وقدرات محادثة محليًا؛ توليد النموذج
    /// والبحث الخادمي بوابتهما خدمتنا الخاصة.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ai_chat_event(
        &mut self,
        action_type: ActionType,
        premium_status: PremiumStatus,
        tool_name: &str,
        opt_in: Option<bool>,
        now_unix_secs: i64,
        rewrite_completion: Option<&str>,
        menu_strings: &ActionMenuStrings,
        tabs: &[Tab],
        search_summary: &SearchQuerySummary,
    ) -> AiChatWave13aOutcome {
        self.ai_chat_events += 1;

        let features = AiChatFeatures::defaults(Platform::Other, false);
        let enabled = is_ai_chat_enabled_with_policy(features, &self.ai_chat_prefs);
        if let Some(opted_in) = opt_in {
            set_user_opted_in(&mut self.ai_chat_prefs, opted_in, now_unix_secs);
        }
        let opted_in = has_user_opted_in(&self.ai_chat_prefs);

        // سؤال الإجراء معروف الخريطة فقط؛ غيره لا
        // سؤال له في الأصل (CHECK) فيُبوَّب مدخلًا.
        let question = match action_type {
            ActionType::Unspecified
            | ActionType::Response
            | ActionType::Query
            | ActionType::ConversationStarter
            | ActionType::Suggestion => None,
            known => Some(get_action_type_question(known)),
        };

        let menu = get_action_menu_list(menu_strings);
        let action_entries = menu.iter().map(|group| group.entries.len()).sum();
        let capability_strings = [
            ConversationCapability::ContentAgent,
            ConversationCapability::DeepResearch,
            ConversationCapability::MathMl,
            ConversationCapability::Workspaces,
        ]
        .into_iter()
        .filter_map(capability_string)
        .collect();

        // تبويبات/ملخص بحث مدخلات سياق محلية؛ عدّها
        // يثبت مرورها بالقرار بلا إرسال خادمي.
        let _context_tabs = tabs.len();
        let _context_summary_chars = search_summary.summary.chars().count();

        AiChatWave13aOutcome {
            enabled,
            opted_in,
            premium: is_premium_status(premium_status),
            server_search_tool: is_brave_search_tool(tool_name),
            question,
            rewrite_suggestion: rewrite_completion
                .and_then(|completion| parse_rewrite_received_data(true, completion)),
            action_groups: menu.len(),
            action_entries,
            capability_strings,
            server_hint_count: server_hint_capabilities().len(),
            max_streamed_response_bytes: K_MAX_STREAMED_RESPONSE_BYTES,
            tab_chunk_size: K_TAB_LIST_CHUNK_SIZE,
            max_passage_bytes_per_tab_list: K_MAX_PASSAGE_BYTES_PER_TAB_LIST,
            title_limits: (K_MAX_CONTEXT_CHARS_FOR_TITLE_GENERATION, K_MAX_TITLE_LENGTH),
            model_names: (K_CLAUDE_HAIKU_MODEL_NAME, K_CLAUDE_SONNET_MODEL_NAME),
            gate: if enabled {
                Wave13aGate::NeedsOwnService
            } else {
                Wave13aGate::DisabledByDecision
            },
        }
    }
}
