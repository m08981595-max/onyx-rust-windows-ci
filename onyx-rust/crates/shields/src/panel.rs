//! سجل لوحة Shields لتبويب واحد (موجة 14د).
//!
//! الفجوة التي يسدّها: عدّادات اللوحة عندنا كانت ثلاثة
//! أعداد يمرّرها المنادي (`BlockCounters`)، والمضيف
//! كان يمرّر `default()` — أي أصفارًا دائمًا — وبلا أي
//! قائمة موارد محجوبة كما تفاصيل لوحة Brave
//! (`ads_blocked_details`/`scripts_blocked_details`/
//! `fingerprinting_details`/`resource_list_view` في
//! `resources/panel_new`). هنا سجل تبويب حقيقي:
//! كل قرار حجب/تجريد/ترقية يُسجَّل، والعدّادات تُشتق
//! منه، والقوائم التفصيلية منه، ويُصفَّر عند تنقّل
//! رئيسي جديد كما عدّادات التبويب في الأصل.
//!
//! حدود: السجل نموذج بيانات اللوحة فقط؛ رسم اللوحة
//! نفسه عند مالك الواجهة. الإدخالات مدمجة بالتكرار
//! (نفس النوع والرابط = إدخال واحد بعدّاد) ومحدودة
//! السقف حتى لا تنمو ذاكرة تبويب طويل العمر بلا حد؛
//! العدّادات الكلية لا تتأثر بالسقف.

/// نوع مورد/قرار في تفاصيل اللوحة، بأقسام لوحة Brave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockedKind {
    /// إعلان/متعقّب محجوب شبكيًا.
    AdsTracker,
    /// سكربت محجوب (قاعدة أو NoScript).
    Script,
    /// محاولة بصمة عولجت بـfarbling/حجب.
    Fingerprinting,
    /// كوكي جُرّدت من طلب أو أُسقِطت من ردّ.
    Cookie,
    /// ترقية HTTP إلى HTTPS.
    HttpsUpgrade,
}

impl BlockedKind {
    pub const ALL: [Self; 5] = [
        Self::AdsTracker,
        Self::Script,
        Self::Fingerprinting,
        Self::Cookie,
        Self::HttpsUpgrade,
    ];

    /// رمز ثابت لحدّ FFI/TSV مع مضيف CEF (موجة 15ب):
    /// 0 إعلانات، 1 سكربتات، 2 بصمة، 3 كوكيز، 4 HTTPS.
    pub const fn code(self) -> i32 {
        match self {
            Self::AdsTracker => 0,
            Self::Script => 1,
            Self::Fingerprinting => 2,
            Self::Cookie => 3,
            Self::HttpsUpgrade => 4,
        }
    }

    /// عكس [`BlockedKind::code`]؛ رمز مجهول = إعلانات
    /// (المسار القديم `onyx_note_blocked` بلا نوع).
    pub const fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Script,
            2 => Self::Fingerprinting,
            3 => Self::Cookie,
            4 => Self::HttpsUpgrade,
            _ => Self::AdsTracker,
        }
    }
}

/// إدخال تفصيلي واحد في قائمة اللوحة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedResource {
    pub kind: BlockedKind,
    /// رابط المورد كما حُجب (أو اسم الكوكي لقراراتها).
    pub url: String,
    /// كم مرة تكرر هذا الإدخال في الصفحة الحالية.
    pub count: u64,
}

/// عدّادات اللوحة المشتقة من السجل.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PanelCounters {
    pub ads_trackers: u64,
    pub scripts: u64,
    pub fingerprinting: u64,
    pub cookies: u64,
    pub https_upgrades: u64,
}

impl PanelCounters {
    pub const fn total(self) -> u64 {
        self.ads_trackers + self.scripts + self.fingerprinting + self.cookies + self.https_upgrades
    }

    pub const fn of(self, kind: BlockedKind) -> u64 {
        match kind {
            BlockedKind::AdsTracker => self.ads_trackers,
            BlockedKind::Script => self.scripts,
            BlockedKind::Fingerprinting => self.fingerprinting,
            BlockedKind::Cookie => self.cookies,
            BlockedKind::HttpsUpgrade => self.https_upgrades,
        }
    }
}

/// سقف الإدخالات التفصيلية المحفوظة لصفحة واحدة.
pub const MAX_PANEL_ENTRIES: usize = 128;

/// سجل Shields لتبويب: عدّادات + تفاصيل الصفحة الحالية.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShieldsTabLog {
    counters: PanelCounters,
    entries: Vec<BlockedResource>,
    /// إدخالات لم تُحفَظ لبلوغ السقف (العدّادات شملتها).
    pub dropped_entries: u64,
}

impl ShieldsTabLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// تسجيل قرار واحد: العدّاد دائمًا، والتفصيل مدمج
    /// بالتكرار أو مضاف حتى السقف.
    pub fn record(&mut self, kind: BlockedKind, url: &str) {
        match kind {
            BlockedKind::AdsTracker => self.counters.ads_trackers += 1,
            BlockedKind::Script => self.counters.scripts += 1,
            BlockedKind::Fingerprinting => self.counters.fingerprinting += 1,
            BlockedKind::Cookie => self.counters.cookies += 1,
            BlockedKind::HttpsUpgrade => self.counters.https_upgrades += 1,
        }
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.kind == kind && entry.url == url)
        {
            entry.count += 1;
            return;
        }
        if self.entries.len() >= MAX_PANEL_ENTRIES {
            self.dropped_entries += 1;
            return;
        }
        self.entries.push(BlockedResource {
            kind,
            url: url.to_string(),
            count: 1,
        });
    }

    /// تنقّل رئيسي جديد: عدّادات وتفاصيل الصفحة السابقة
    /// لا تسرّب للصفحة التالية.
    pub fn reset_for_navigation(&mut self) {
        self.counters = PanelCounters::default();
        self.entries.clear();
        self.dropped_entries = 0;
    }

    pub const fn counters(&self) -> PanelCounters {
        self.counters
    }

    pub fn entries(&self) -> &[BlockedResource] {
        &self.entries
    }

    /// تفاصيل قسم واحد من اللوحة بترتيب أول حجب.
    pub fn entries_of(&self, kind: BlockedKind) -> Vec<&BlockedResource> {
        self.entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .collect()
    }

    /// تسلسل اللوحة لحدّ FFI مع مضيف CEF (موجة 15ب):
    /// سطر عدّادات
    /// `counters\tads\tscripts\tfingerprinting\tcookies\thttps\ttotal`
    /// ثم سطر لكل إدخال `kind_code\tcount\turl`. فواصل
    /// TSV داخل الرابط/الاسم تُستبدل بمسافة فلا ينكسر
    /// التحليل عند المضيف (روابط الشبكة مُرمّزة أصلًا).
    pub fn to_tsv(&self) -> String {
        let c = self.counters;
        let mut out = format!(
            "counters\t{}\t{}\t{}\t{}\t{}\t{}\n",
            c.ads_trackers,
            c.scripts,
            c.fingerprinting,
            c.cookies,
            c.https_upgrades,
            c.total()
        );
        for entry in &self.entries {
            out.push_str(&format!(
                "{}\t{}\t{}\n",
                entry.kind.code(),
                entry.count,
                entry.url.replace(['\t', '\n', '\r'], " ")
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_derive_from_recorded_decisions() {
        let mut log = ShieldsTabLog::new();
        log.record(BlockedKind::AdsTracker, "https://ads.example/a.js");
        log.record(BlockedKind::AdsTracker, "https://tracker.example/p.gif");
        log.record(BlockedKind::Script, "https://cdn.example/x.js");
        log.record(BlockedKind::Cookie, "tracker_id");
        log.record(BlockedKind::HttpsUpgrade, "http://site.example/");
        let counters = log.counters();
        assert_eq!(counters.ads_trackers, 2);
        assert_eq!(counters.scripts, 1);
        assert_eq!(counters.cookies, 1);
        assert_eq!(counters.https_upgrades, 1);
        assert_eq!(counters.total(), 5);
        assert_eq!(counters.of(BlockedKind::Fingerprinting), 0);
    }

    #[test]
    fn duplicate_resources_merge_with_count() {
        let mut log = ShieldsTabLog::new();
        for _ in 0..3 {
            log.record(BlockedKind::AdsTracker, "https://ads.example/a.js");
        }
        // نفس الرابط بنوع آخر إدخال مستقل.
        log.record(BlockedKind::Script, "https://ads.example/a.js");
        assert_eq!(log.entries().len(), 2);
        assert_eq!(log.entries_of(BlockedKind::AdsTracker)[0].count, 3);
        assert_eq!(log.counters().ads_trackers, 3);
    }

    #[test]
    fn entry_cap_keeps_counters_exact() {
        let mut log = ShieldsTabLog::new();
        for i in 0..(MAX_PANEL_ENTRIES + 10) {
            log.record(
                BlockedKind::AdsTracker,
                &format!("https://ads{i}.example/x.js"),
            );
        }
        assert_eq!(log.entries().len(), MAX_PANEL_ENTRIES);
        assert_eq!(log.dropped_entries, 10);
        assert_eq!(log.counters().ads_trackers, (MAX_PANEL_ENTRIES + 10) as u64);
        // تكرار إدخال محفوظ بعد السقف ما زال يندمج.
        log.record(BlockedKind::AdsTracker, "https://ads0.example/x.js");
        assert_eq!(log.entries_of(BlockedKind::AdsTracker)[0].count, 2);
        assert_eq!(log.dropped_entries, 10);
    }

    #[test]
    fn wave15b_tsv_counters_entries_and_kind_codes() {
        // موجة 15ب: تسلسل اللوحة للمضيف — عدّادات مشتقة
        // وإدخالات برموز نوع ثابتة، وفواصل داخل الرابط
        // لا تكسر TSV.
        let mut log = ShieldsTabLog::new();
        log.record(BlockedKind::AdsTracker, "https://ads.example/a.js");
        log.record(BlockedKind::Script, "https://cdn.example/x.js");
        log.record(BlockedKind::Cookie, "tracker_id");
        log.record(BlockedKind::Cookie, "tracker_id");
        log.record(BlockedKind::HttpsUpgrade, "http://site.example/");
        let tsv = log.to_tsv();
        let lines: Vec<&str> = tsv.lines().collect();
        assert_eq!(lines[0], "counters\t1\t1\t0\t2\t1\t5");
        assert_eq!(lines[1], "0\t1\thttps://ads.example/a.js");
        assert_eq!(lines[2], "1\t1\thttps://cdn.example/x.js");
        assert_eq!(lines[3], "3\t2\ttracker_id");
        assert_eq!(lines[4], "4\t1\thttp://site.example/");
        for kind in BlockedKind::ALL {
            assert_eq!(BlockedKind::from_code(kind.code()), kind);
        }
        assert_eq!(BlockedKind::from_code(99), BlockedKind::AdsTracker);
        let mut dirty = ShieldsTabLog::new();
        dirty.record(BlockedKind::AdsTracker, "https://a.example/\t\nx");
        assert_eq!(dirty.to_tsv().lines().count(), 2);
    }

    #[test]
    fn navigation_reset_clears_page_state() {
        let mut log = ShieldsTabLog::new();
        log.record(BlockedKind::Cookie, "id");
        log.reset_for_navigation();
        assert_eq!(log.counters(), PanelCounters::default());
        assert!(log.entries().is_empty());
        assert_eq!(log.dropped_entries, 0);
    }
}
