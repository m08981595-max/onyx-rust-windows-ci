//! Search — مقابلنا الخاص: محركنا في موضع محرك الأصل
//! بنفس اختيار المحركات وقواعد الخاص/Tor، وخدمة نتائج
//! على وجهتنا عند تهيئتها (مزود مرخص خلفها قرار
//! عبد الله وميزانيته). محليًا: فهرس مقلوب حقيقي فوق
//! وثائق يزودها المنادي — لا استعلام يغادر بلا وجهة
//! وموافقة. واصف DuckDuckGo من كريت search الحالي
//! كخيار مستخدم.
//!
//! انحراف معلن عن Brave (قرار عبد الله 2026-12-19،
//! SPEC بند 39): لا اقتراحات بحث إطلاقًا — لا خدمة
//! اقتراحات ولا خوادم/وجهات خارجية لها ولا قالب رابط
//! اقتراحات في واصف أي محرك. البحث نفسه لا يخرج إلا
//! بعد Enter إلى المحرك المختار؛ الكتابة قبل Enter
//! صفر طلبات بحث/اقتراحات.

use onyx_rust_search::brave_prepopulated_engines;

use crate::{bounded_text, valid_web_url, Endpoint, Gate, ServiceConfig, ServiceId};

/// حدود فهرس/سجل/استعلام محلية.
pub const MAX_INDEX_DOCS: usize = 10_000;
pub const MAX_QUERY_CHARS: usize = 512;
pub const MAX_LOCAL_RESULTS: usize = 50;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDescriptor {
    pub name: String,
    pub keyword: String,
    pub search_url_template: String,
    pub is_ours: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchOutcome {
    Local(Vec<SearchResult>),
    RemoteRequest {
        url: String,
    },
    Gated(Gate),
    /// استعلام صارم مرفوض قبل أي إرسال بحث.
    StrictQueryRejected,
}

pub struct SearchService {
    pub config: ServiceConfig,
    index: BTreeMap<String, Vec<usize>>,
    docs: Vec<(String, String, String)>, // title,url,text
    backup_used_today: u32,
    backup_day: i64,
    pub backup_daily_limit: u32,
}

impl Default for SearchService {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchService {
    pub fn new() -> Self {
        Self {
            config: ServiceConfig::default(),
            index: BTreeMap::new(),
            docs: Vec::new(),
            backup_used_today: 0,
            backup_day: i64::MIN,
            backup_daily_limit: 20,
        }
    }

    /// واصف محركنا من وجهتنا المهيأة؛ بلا وجهة لا واصف
    /// مخترع (يبقى خيار الطرف الثالث من الكريت الحالي).
    pub fn our_engine(&self) -> Option<EngineDescriptor> {
        // محلي فقط (بند 40): وجهة خارجية لا تصنع محركًا.
        let ep = self.config.endpoint.as_ref().filter(|ep| ep.is_local())?;
        Some(EngineDescriptor {
            name: "ONYX Search".into(),
            keyword: "onyx".into(),
            search_url_template: ep.url("search?q={searchTerms}"),
            is_ours: true,
        })
    }

    pub fn third_party_default() -> EngineDescriptor {
        let e = brave_prepopulated_engines::duckduckgo(false);
        EngineDescriptor {
            name: e.name,
            keyword: e.keyword,
            search_url_template: e.search_url.unwrap_or_default(),
            is_ours: false,
        }
    }

    /// فحص استعلام صارم قبل إرسال البحث: لا روابط ولا
    /// بريد ولا أرقام طويلة تغادر تلقائيًا.
    pub fn strict_query_ok(query: &str) -> bool {
        let q = query.trim();
        !q.is_empty()
            && bounded_text(q, MAX_QUERY_CHARS, false)
            && !q.contains("://")
            && !q.contains('@')
            && !q.to_ascii_lowercase().starts_with("www.")
            // أرقام بأي كتابة (عربية مشرقية إلخ) لا ASCII فقط:
            // رقم هاتف/بطاقة لا يغادر تلقائيًا بأي صورة.
            && q.chars().filter(|c| c.is_numeric()).count() < 7
    }

    pub fn index_document(&mut self, title: &str, url: &str, text: &str) -> bool {
        if self.docs.len() >= MAX_INDEX_DOCS
            || !valid_web_url(url)
            || !bounded_text(title, 512, false)
            || !bounded_text(text, 65_536, true)
            || self.docs.iter().any(|(_, u, _)| u == url)
        {
            return false;
        }
        let id = self.docs.len();
        for term in tokenize(&format!("{title} {text}")) {
            let entry = self.index.entry(term).or_default();
            if entry.last() != Some(&id) {
                entry.push(id);
            }
        }
        self.docs.push((title.into(), url.into(), text.into()));
        true
    }

    /// بحث: وجهة مهيأة وموافق ← طلب لخدمتنا؛ غير ذلك
    /// فهرس محلي؛ وفارغ محلي بلا وجهة = بوابة صريحة.
    pub fn search(&mut self, query: &str, private_window: bool) -> SearchOutcome {
        // النافذة الخاصة أشد لا أخف: كان الفحص الصارم
        // يُتخطى فيها فيغادر استعلام حساس لخادمنا. الآن
        // الاستعلام غير الصارم لا يُرسل تلقائيًا أبدًا،
        // وفي الخاصة لا يُرسل أي استعلام لخادمنا أصلًا
        // (المحلي فقط) حتى لا يرتبط بحث خاص بحساب/جلسة.
        if !bounded_text(query.trim(), MAX_QUERY_CHARS, false) || query.trim().is_empty() {
            return SearchOutcome::StrictQueryRejected;
        }
        if !private_window
            && !Self::strict_query_ok(query)
            && self.config.may_call_server(ServiceId::Search)
        {
            return SearchOutcome::StrictQueryRejected;
        }
        if !private_window && self.config.may_call_server(ServiceId::Search) {
            let ep: &Endpoint = self.config.endpoint.as_ref().unwrap();
            return SearchOutcome::RemoteRequest {
                url: ep.url(&format!("search?q={}", url_encode(query))),
            };
        }
        // مصطلحات مكررة في الاستعلام لا تضخّم الدرجة.
        let mut terms = tokenize(query);
        terms.sort();
        terms.dedup();
        let mut scores: BTreeMap<usize, u32> = BTreeMap::new();
        for term in &terms {
            if let Some(ids) = self.index.get(term) {
                for id in ids {
                    *scores.entry(*id).or_default() += 1;
                }
            }
        }
        if scores.is_empty() {
            return SearchOutcome::Gated(self.config.gate(ServiceId::Search));
        }
        let mut results: Vec<SearchResult> = scores
            .into_iter()
            .map(|(id, score)| {
                let (title, url, text) = &self.docs[id];
                SearchResult {
                    title: title.clone(),
                    url: url.clone(),
                    snippet: text.chars().take(160).collect(),
                    score,
                }
            })
            .collect();
        results.sort_by_key(|a| std::cmp::Reverse(a.score));
        results.truncate(MAX_LOCAL_RESULTS);
        SearchOutcome::Local(results)
    }

    /// نتائج احتياطية بحد يومي كما شكل الأصل. اليوم
    /// (أيام منذ الحقبة) من المنادي: كان العداد لا يتصفر
    /// أبدًا فالحد «اليومي» يصبح حدًا أبديًا بعد أول يوم.
    pub fn backup_results_allowed(&mut self, today: i64) -> bool {
        if today != self.backup_day {
            self.backup_day = today;
            self.backup_used_today = 0;
        }
        if self.backup_used_today >= self.backup_daily_limit {
            return false;
        }
        self.backup_used_today += 1;
        true
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() > 1)
        .map(|t| t.to_string())
        .collect()
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_index_and_gate() {
        let mut s = SearchService::new();
        s.index_document(
            "ONYX browser",
            "https://example.com/onyx",
            "fast private browser",
        );
        s.index_document("Cooking", "https://example.com/food", "recipes and kitchen");
        match s.search("private browser", false) {
            SearchOutcome::Local(r) => {
                assert_eq!(r[0].title, "ONYX browser");
                assert_eq!(r[0].score, 2);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(s.search("zzzqqq", false), SearchOutcome::Gated(_)));
        assert!(s.our_engine().is_none());
        assert!(!SearchService::third_party_default().is_ours);
    }

    #[test]
    fn configured_own_engine_and_backup_limit() {
        let mut s = SearchService::new();
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:8443").unwrap()),
            enabled: true,
            consent: true,
        };
        let engine = s.our_engine().unwrap();
        assert!(engine.is_ours && engine.search_url_template.contains("localhost:8443"));
        match s.search("hello world", false) {
            SearchOutcome::RemoteRequest { url } => {
                assert_eq!(url, "http://localhost:8443/search?q=hello+world")
            }
            other => panic!("{other:?}"),
        }
        s.backup_daily_limit = 1;
        assert!(s.backup_results_allowed(20_000));
        assert!(!s.backup_results_allowed(20_000));
        // يوم جديد يصفّر العداد.
        assert!(s.backup_results_allowed(20_001));
    }
    #[test]
    fn private_window_never_sends_and_sensitive_query_rejected() {
        let mut s = SearchService::new();
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:8443").unwrap()),
            enabled: true,
            consent: true,
        };
        s.index_document("ONYX", "https://example.com/onyx", "private browser");
        // خاصة: محلي فقط ولو الخادم مهيأ وموافق عليه.
        assert!(matches!(
            s.search("private browser", true),
            SearchOutcome::Local(_)
        ));
        // استعلام حساس لا يُرسل تلقائيًا في العادية أيضًا.
        assert_eq!(
            s.search("user@example.com", false),
            SearchOutcome::StrictQueryRejected
        );
        assert_eq!(
            s.search("٠١٢٣٤٥٦٧٨٩٠", false),
            SearchOutcome::StrictQueryRejected
        );
        // وثيقة برابط سكربت أو مكررة لا تدخل الفهرس.
        assert!(!s.index_document("x", "javascript:alert(1)", "private"));
        assert!(!s.index_document("dup", "https://example.com/onyx", "private"));
    }

    #[test]
    fn no_search_suggestions_service_or_endpoint() {
        // انحراف معلن (SPEC بند 39): لا قالب اقتراحات في
        // واصف محركنا ولا محرك الطرف الثالث، فلا وجهة
        // اقتراحات يمكن أن يخرج لها طلب قبل Enter أصلًا.
        // غياب الحقل نفسه من EngineDescriptor يثبته
        // المترجم؛ هنا نثبت أن قالب البحث وحده هو
        // الخارج وأن لا مسار suggest في أي قالب.
        let mut s = SearchService::new();
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:8443").unwrap()),
            enabled: true,
            consent: true,
        };
        for engine in [
            s.our_engine().unwrap(),
            SearchService::third_party_default(),
        ] {
            assert!(
                !engine
                    .search_url_template
                    .to_ascii_lowercase()
                    .contains("suggest"),
                "{}",
                engine.search_url_template
            );
            assert!(!engine.keyword.to_ascii_lowercase().contains("suggest"));
        }
        // وجهة خارجية لا محرك ولا طلب (محلي فقط، بند 40).
        let mut external = SearchService::new();
        external.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("https://search.example.com").unwrap()),
            enabled: true,
            consent: true,
        };
        assert!(external.our_engine().is_none());
        assert!(matches!(
            external.search("hello", false),
            SearchOutcome::Gated(Gate::DisabledByDecision)
        ));
        // بلا وجهة مهيأة لا محرك لنا ولا طلب: بحث فارغ
        // الفهرس بوابة صريحة لا RemoteRequest.
        let mut bare = SearchService::new();
        assert!(bare.our_engine().is_none());
        assert!(matches!(
            bare.search("hello", false),
            SearchOutcome::Gated(_)
        ));
    }
}
