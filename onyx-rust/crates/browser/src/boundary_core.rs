//! نواة حدود المحرك (`BoundaryCore`): منطق قرار Shields/CNAME
//! والعدّادات، منقول من `shell/src/ffi.rs` إلى طبقة browser
//! حتى يستعمله `link_crates` بلا دورة اعتماد على shell؛
//! واجهة C ABI تبقى في shell وتعيد تصدير هذا النوع.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use onyx_rust_shields::panel::{BlockedKind, ShieldsTabLog};
use onyx_rust_shields::AdBlockMode;

use crate::cname_dns::SystemCnameResolver;
use crate::engine::{EngineBoundary, EngineRequest, EngineTabId, RequestDecision};
use crate::shields_engine::{FilterEngine, ResourceType, ShieldsDecision};

/// نواة الحدود: محرك فلاتر + عدّادات لكل موقع بلا عدّ مسبق
/// مزدوج (نفس الرابط على نفس الموقع خلال ثانيتين = مرة،
/// إصلاح R-04) + حالة تبويبات مرآة لمعرّفات المضيف.
pub struct BoundaryCore {
    /// محرك خلف `Arc`: قرار الطلب (ومعه انتظار CNAME
    /// حتى 200ms) يعمل على لقطة خارج قفل CORE العالمي،
    /// فلا طلب مموّه واحد يجمّد طلبات كل التبويبات
    /// وعدّادات اللوحة خلفه. القفل للعدّادات ومزامنة
    /// الفلاتر وحدها، ولحظيًا.
    engine: Arc<FilterEngine>,
    /// حلّال CNAME الحي المحلي لمسار طلبات stage7
    /// (`cname_dns`): كاش غير حاجب، استعلام DNS سلكي
    /// للنظام في الخلفية، فشل مفتوح دائمًا.
    cname_resolver: SystemCnameResolver,
    custom_filters: String,
    site_counts: HashMap<String, u64>,
    /// سجلات لوحة Shields لكل موقع (موجة 15ب): عدّادات
    /// وتفاصيل `crates/shields::panel` كانت نموذجًا بلا
    /// مستدعٍ في المضيف؛ هنا تُغذّى من نفس مسار
    /// `note_blocked` الذي يغذّي عدّاد الشريط، فلا
    /// مصدرا حقيقة. المفتاح مضيف الموقع كما العدّادات
    /// القائمة (حدّ باقٍ: لا سجل لكل تبويب على حدة بعد).
    panel_logs: HashMap<String, ShieldsTabLog>,
    recent_blocks: HashMap<(String, String), Instant>,
    tabs: Vec<EngineTabId>,
    next_tab: u64,
    injected: Vec<String>,
}

impl Default for BoundaryCore {
    fn default() -> Self {
        BoundaryCore {
            engine: Arc::new(FilterEngine::bundled()),
            cname_resolver: SystemCnameResolver::from_system(),
            custom_filters: String::new(),
            site_counts: HashMap::new(),
            panel_logs: HashMap::new(),
            recent_blocks: HashMap::new(),
            tabs: Vec::new(),
            next_tab: 0,
            injected: Vec::new(),
        }
    }
}

impl BoundaryCore {
    pub fn set_custom_filters(&mut self, text: &str) {
        if text != self.custom_filters {
            self.custom_filters = text.to_string();
            self.engine = Arc::new(FilterEngine::bundled_with_custom(text));
        }
    }
    /// لقطة قرار: مزامنة فلاتر المستخدم (إعادة بناء عند
    /// تغيّرها فقط) ثم استنساخ `Arc` المحرك وحلّال
    /// CNAME الرخيص؛ القرار نفسه خارج القفل عند المنادي
    /// عبر [`BoundaryCore::decide_snapshot`].
    pub fn shields_snapshot(
        &mut self,
        custom_filters: &str,
    ) -> (Arc<FilterEngine>, SystemCnameResolver) {
        self.set_custom_filters(custom_filters);
        (Arc::clone(&self.engine), self.cname_resolver.clone())
    }
    /// قرار كامل على لقطة محرك بلا أي قفل (انظر
    /// [`BoundaryCore::shields_snapshot`]).
    pub fn decide_snapshot(
        engine: &FilterEngine,
        cname_resolver: &SystemCnameResolver,
        request: &EngineRequest,
        method: &str,
        use_cname: bool,
    ) -> ShieldsDecision {
        if request.is_navigation {
            return ShieldsDecision::Continue;
        }
        let rtype = match request.resource_type.as_str() {
            "script" => ResourceType::Script,
            "image" => ResourceType::Image,
            "stylesheet" => ResourceType::Stylesheet,
            "xmlhttprequest" => ResourceType::XmlHttpRequest,
            "subdocument" => ResourceType::SubDocument,
            "document" => ResourceType::Document,
            "font" => ResourceType::Font,
            "media" => ResourceType::Media,
            // TEAM12: $ping/$object/$websocket كانت تسقط
            // Other فلا تطابق قواعدها أبدًا في المضيف.
            "ping" | "beacon" => ResourceType::Ping,
            "object" => ResourceType::Object,
            "websocket" => ResourceType::WebSocket,
            _ => ResourceType::Other,
        };
        let mode = match request.ads_mode {
            0 => AdBlockMode::Aggressive,
            2 => AdBlockMode::Allow,
            _ => AdBlockMode::Standard,
        };
        if use_cname
            && mode != AdBlockMode::Allow
            && crate::shields_engine::host_of(&request.url)
                != crate::shields_engine::host_of(&request.first_party_url)
        {
            engine.decide_full_with_cname(
                &request.url,
                &request.first_party_url,
                rtype,
                mode,
                method,
                cname_resolver,
            )
        } else {
            engine.decide_full(&request.url, &request.first_party_url, rtype, mode, method)
        }
    }
    /// كـ[`BoundaryCore::decide_snapshot`] بالقرار الثنائي
    /// القديم: redirect/المجهول حجب، وإعادة الكتابة مرور
    /// بلا تغيير (مضيف قديم لا يطبقها).
    pub fn decide_binary_snapshot(
        engine: &FilterEngine,
        cname_resolver: &SystemCnameResolver,
        request: &EngineRequest,
        use_cname: bool,
    ) -> RequestDecision {
        match Self::decide_snapshot(engine, cname_resolver, request, "GET", use_cname) {
            ShieldsDecision::Block
            | ShieldsDecision::BlockUnknownRedirect(_)
            | ShieldsDecision::Redirect(_) => RequestDecision::Block,
            ShieldsDecision::Continue | ShieldsDecision::Rewrite(_) => RequestDecision::Continue,
        }
    }
    /// تسجيل حجب؛ يعيد عدّاد الموقع، أو -1 إن كان عدًّا
    /// مسبقًا مكررًا لنفس الرابط خلال نافذة الإلغاء.
    /// النوع الافتراضي إعلان/متعقّب (المسار القديم).
    pub fn note_blocked(&mut self, site_host: &str, url: &str) -> i64 {
        self.note_blocked_kind(site_host, url, BlockedKind::AdsTracker)
    }
    /// كـ[`BoundaryCore::note_blocked`] بنوع لوحة صريح
    /// (موجة 15ب): القرار نفسه يُسجَّل في سجل لوحة
    /// الموقع بعدّاده وقسمه التفصيلي، وعدّاد الموقع
    /// الكلي (شارة الشريط) يشمل كل الأنواع كما لوحة
    /// Brave. إلغاء التكرار بمفتاح (موقع، نوع، رابط)
    /// فحجب سكربت وكوكي بنفس الاسم لا يبتلع أحدهما الآخر.
    pub fn note_blocked_kind(&mut self, site_host: &str, url: &str, kind: BlockedKind) -> i64 {
        let host = site_host.to_lowercase();
        let key = (host.clone(), format!("{}\n{url}", kind.code()));
        let now = Instant::now();
        if let Some(t) = self.recent_blocks.get(&key) {
            if now.duration_since(*t) < Duration::from_secs(2) {
                return -1;
            }
        }
        // حد نمو الخرائط طوال الجلسة (S23-04).
        if self.recent_blocks.len() > 4096 {
            self.recent_blocks.clear();
        }
        if self.site_counts.len() > 1024 {
            self.site_counts.clear();
            self.panel_logs.clear();
        }
        self.recent_blocks.insert(key, now);
        self.panel_logs
            .entry(host.clone())
            .or_default()
            .record(kind, url);
        let count = self.site_counts.entry(host).or_insert(0);
        *count += 1;
        *count as i64
    }
    /// تصفير عدّاد موقع عند تنقّل رئيسي جديد (S23-04:
    /// العدّاد لتحميل واحد كما لوحة Brave لا تراكمي جلسة).
    /// سجل اللوحة يُصفَّر معه فلا تتسرّب تفاصيل صفحة
    /// سابقة (موجة 15ب).
    pub fn reset_site_count(&mut self, site_host: &str) {
        let host = site_host.to_lowercase();
        self.site_counts.remove(&host);
        self.panel_logs.remove(&host);
        self.recent_blocks.retain(|(h, _), _| h != &host);
    }
    pub fn site_blocked_count(&self, site_host: &str) -> u64 {
        self.site_counts
            .get(&site_host.to_lowercase())
            .copied()
            .unwrap_or(0)
    }
    /// بيانات لوحة Shields لموقع بصيغة TSV حدّ FFI
    /// (`ShieldsTabLog::to_tsv`)؛ موقع بلا قرارات بعد =
    /// سطر عدّادات صفرية وحده، لا فراغ يفسّره المضيف.
    pub fn panel_tsv(&self, site_host: &str) -> String {
        match self.panel_logs.get(&site_host.to_lowercase()) {
            Some(log) => log.to_tsv(),
            None => ShieldsTabLog::new().to_tsv(),
        }
    }
    pub fn injection_js(&self, host: &str, gpc: bool, cosmetic: bool) -> String {
        self.engine.injection_js(host, gpc, cosmetic)
    }
}

impl BoundaryCore {
    /// قرار طلب مع فك CNAME حي لمسار stage7 وحده حتى لا
    /// يتغير سلوك مضيفي المراحل الأقدم صامتًا. بوابات
    /// عدم الاستعلام: تنقّل رئيسي، وضع Allow، مضيف
    /// الطلب هو مضيف الصفحة نفسه (أصول الموقع نفسه لا
    /// تُستعلم؛ النطاق الفرعي المموّه يُستعلم وهو مقصد
    /// الفكّ)، وحسم مباشر داخل المحرك قبل أي استعلام.
    /// الحلّال بانتظار محدود: غياب الكاش ينتظر امتلاءه
    /// ضمن حدّ زمني قصير، فأول طلب لمضيف مموّه يُحسم
    /// بقرار الكنسي نفسه (حجبًا إن طابق قاعدة) لا يمر
    /// صامتًا — سلوك فريق adblock المطلوب (TEAM9).
    pub fn decide_request_with_cname(&mut self, request: &EngineRequest) -> RequestDecision {
        self.decide_request_inner(request, true)
    }

    fn decide_request_inner(
        &mut self,
        request: &EngineRequest,
        use_cname: bool,
    ) -> RequestDecision {
        Self::decide_binary_snapshot(&self.engine, &self.cname_resolver, request, use_cname)
    }

    /// قرار كامل للمضيف الحي (TEAM10): redirect يُخدم
    /// محليًا وremoveparam يعيد كتابة الرابط، مع CNAME
    /// حي وطريقة HTTP حقيقية لقواعد `$method=`.
    pub fn decide_request_full(
        &mut self,
        request: &EngineRequest,
        method: &str,
        use_cname: bool,
    ) -> ShieldsDecision {
        Self::decide_snapshot(
            &self.engine,
            &self.cname_resolver,
            request,
            method,
            use_cname,
        )
    }
}

impl EngineBoundary for BoundaryCore {
    type Error = String;
    fn create_tab(&mut self, _url: &str) -> Result<EngineTabId, String> {
        self.next_tab += 1;
        let id = EngineTabId(self.next_tab);
        self.tabs.push(id);
        Ok(id)
    }
    fn close_tab(&mut self, tab: EngineTabId) -> Result<(), String> {
        self.tabs.retain(|t| *t != tab);
        Ok(())
    }
    fn navigate(&mut self, _tab: EngineTabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn go_back(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn go_forward(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn reload(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn inject_early_script(&mut self, script: &str) -> Result<(), String> {
        self.injected.push(script.to_string());
        Ok(())
    }
    fn decide_request(&mut self, request: &EngineRequest) -> RequestDecision {
        self.decide_request_inner(request, false)
    }
    fn suspend_tab(&mut self, _tab: EngineTabId) -> Result<bool, String> {
        Ok(false)
    }
    fn resume_tab(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
}

impl BoundaryCore {
    /// نواة بحلّال CNAME محقون (اختبارات المضيف/FFI).
    pub fn with_cname_resolver(cname_resolver: SystemCnameResolver) -> Self {
        BoundaryCore {
            cname_resolver,
            ..BoundaryCore::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shields_snapshot_decides_outside_lock_and_is_isolated() {
        // لقطة Arc: قرار بلا قفل CORE، وتغيّر فلاتر
        // لاحق لا يبدّل محرك لقطة قائمة (طلب جارٍ يكمل
        // بقواعد بدئه)، واللقطة الجديدة ترى القواعد.
        let mut core = BoundaryCore::default();
        let req = EngineRequest {
            tab: EngineTabId(0),
            url: "https://custom-tracker.example/x.js".into(),
            first_party_url: "https://news.example/".into(),
            resource_type: "script".into(),
            is_navigation: false,
            ads_mode: 1,
        };
        let (engine, resolver) = core.shields_snapshot("");
        assert_eq!(
            BoundaryCore::decide_binary_snapshot(&engine, &resolver, &req, false),
            RequestDecision::Continue
        );
        let (engine2, resolver2) = core.shields_snapshot("||custom-tracker.example^\n");
        assert_eq!(
            BoundaryCore::decide_binary_snapshot(&engine2, &resolver2, &req, false),
            RequestDecision::Block
        );
        // اللقطة الأولى معزولة عن إعادة البناء.
        assert_eq!(
            BoundaryCore::decide_binary_snapshot(&engine, &resolver, &req, false),
            RequestDecision::Continue
        );
        // Allow على اللقطة نفسها مرور دائمًا.
        let allow = EngineRequest {
            ads_mode: 2,
            ..req.clone()
        };
        assert_eq!(
            BoundaryCore::decide_binary_snapshot(&engine2, &resolver2, &allow, false),
            RequestDecision::Continue
        );
    }

    #[test]
    fn wave15b_panel_log_fed_by_note_blocked_kinds() {
        // موجة 15ب: سجل اللوحة يُغذّى من مسار العدّ نفسه
        // بأنواعه، والكلي يساوي مجموع الأقسام، والتكرار
        // داخل النافذة لا يُعدّ، والتصفير يمسح التفاصيل.
        let mut core = BoundaryCore::default();
        assert_eq!(
            core.panel_tsv("site.example"),
            "counters\t0\t0\t0\t0\t0\t0\n"
        );
        assert_eq!(
            core.note_blocked("site.example", "https://ads.example/a.js"),
            1
        );
        assert_eq!(
            core.note_blocked_kind(
                "site.example",
                "https://cdn.example/x.js",
                BlockedKind::Script
            ),
            2
        );
        assert_eq!(
            core.note_blocked_kind("site.example", "tracker_id", BlockedKind::Cookie),
            3
        );
        // تكرار نفس (نوع، رابط) داخل ثانيتين: لا عدّ ثانٍ.
        assert_eq!(
            core.note_blocked_kind("site.example", "tracker_id", BlockedKind::Cookie),
            -1
        );
        // نفس الاسم بنوع آخر قرار مستقل لا يبتلعه الإلغاء.
        assert_eq!(
            core.note_blocked_kind("SITE.example", "tracker_id", BlockedKind::HttpsUpgrade),
            4
        );
        assert_eq!(core.site_blocked_count("site.example"), 4);
        let tsv = core.panel_tsv("site.example");
        let lines: Vec<&str> = tsv.lines().collect();
        assert_eq!(lines[0], "counters\t1\t1\t0\t1\t1\t4");
        assert_eq!(lines.len(), 5, "{tsv}");
        assert!(lines.contains(&"3\t1\ttracker_id"), "{tsv}");
        // موقع آخر لا يرى تفاصيل هذا الموقع.
        assert_eq!(
            core.panel_tsv("other.example"),
            "counters\t0\t0\t0\t0\t0\t0\n"
        );
        core.reset_site_count("site.example");
        assert_eq!(core.site_blocked_count("site.example"), 0);
        assert_eq!(
            core.panel_tsv("site.example"),
            "counters\t0\t0\t0\t0\t0\t0\n"
        );
    }
}
