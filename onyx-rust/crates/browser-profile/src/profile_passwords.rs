//! ProfilePasswords — طبقة بروفايل المتصفح لكلمات
//! المرور: تملك وحدات `onyx-rust-passwords-core`
//! المترجمة التي كانت جزرًا بلا مستدعٍ تشغيلي
//! (خريطة Graphify 2026-12-21) وتغذّيها بأحداث
//! متصفح حقيقية: إنشاء بروفايل، حفظ كلمة مرور من
//! نموذج دخول، حذفها، إضافة استثناء «لا تحفظ أبدًا»،
//! تنقّل يطلب مرشّحي ملء، واستيراد CSV من Safari،
//! وإغلاق البروفايل. كل جزيرة مستعملة في مسار حدث:
//! - `callback_delayer`: `TimedCallbackDelayer`
//!   يؤجّل إشعار تحديث القائمة بعد الحفظ/الحذف.
//! - `csv_safari_password_parser_impl`:
//!   `CsvSafariPasswordParserImpl::parse_csv` هو
//!   محلّل استيراد Safari الفعلي هنا.
//! - `password_list_observer`: الخدمة نفسها تنفّذ
//!   `PasswordListObserver` (تسجّل آخر عددين أُعلنا)
//!   وتُعلم مراقبين مسجلين عند كل تغيّر.
//! - `saved_password_entry`: `SavedPasswordEntry`
//!   هو نوع التخزين الداخلي للمدخلات المحفوظة.
//!
//! حدود صريحة لا تُخفى:
//! - **لا كشف لكلمات المرور**: لا نتيجة ولا ملخص
//!   ولا `Debug` في هذا الملف يحمل كلمة مرور؛
//!   الملخصات تحمل الرابط والأصل واسم المستخدم
//!   و`has_password` فقط، و`Debug` الخدمة محرَّر
//!   يدويًا. كلمة المرور تدخل من حدث الحفظ أو
//!   الاستيراد وتبقى داخل `SavedPasswordEntry`
//!   الخاص، ولا تخرج إلا أن يقرأها مضيف الملء
//!   التلقائي لاحقًا عبر حدّ يملكه هو (غير موجود
//!   هنا بعد، فلا ادعاء ملء فعلي).
//! - **Android حدّ صريح**: `CallbackDelayer` و
//!   `PasswordListObserver` و`SavedPasswordEntry`
//!   أصلها واجهات إعدادات Android (Java/JNI،
//!   PWD-16). هنا الـ`Handler` قائمة محلية يضخّها
//!   المضيف بـ[`ProfilePasswords::pump_delayed_callbacks`]
//!   بدل `android.os.Handler.postDelayed`، ولا
//!   ادعاء واجهة Android أو JNI.
//! - التخزين ذاكري لجلسة البروفايل فقط: لا قرص
//!   ولا تشفير ولا مزامنة هنا؛ الحفظ الدائم المشفّر
//!   عند مخزن بروفايل المضيف، ومسح الذاكرة عند
//!   الإغلاق إسقاط للمدخلات لا تصفير مضمون
//!   لبايتات `String` (عيب باقٍ صريح).
//! - محلّل حقول CSV وبناء `GURL` وأدوات نصوص
//!   `base` حدود Chromium في الأصل؛ التنفيذات
//!   المحلية أسفل الملف حقيقية بقدر ما يستعمله
//!   المحلّل المترجم (حقول مقتبسة، تحقق مخطط/
//!   مضيف، قصّ/خفض ASCII) ولا تُدّعى مطابقة
//!   Chromium الكاملة.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use onyx_rust_passwords_core::callback_delayer::{CallbackDelayer, Handler, TimedCallbackDelayer};
use onyx_rust_passwords_core::csv_safari_password::{
    CsvFieldParser, CsvFieldParserError, CsvFieldParserFactory, CsvSafariPasswordStatus, Gurl,
    GurlFactory,
};
use onyx_rust_passwords_core::csv_safari_password_parser_impl::{
    CsvSafariPasswordParser, CsvSafariPasswordParserImpl, MojomCsvSafariPasswordSequence,
};
use onyx_rust_passwords_core::csv_safari_password_sequence::BaseStringUtil;
use onyx_rust_passwords_core::password_list_observer::PasswordListObserver;
use onyx_rust_passwords_core::saved_password_entry::SavedPasswordEntry;

/// مدخلات حد الربط لخدمة كلمات مرور البروفايل.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfilePasswordsConfig {
    /// تأخير `TimedCallbackDelayer` بالمللي ثانية
    /// لإشعار تحديث القائمة؛ سالبٌ مرفوض عند
    /// الإنشاء بدل الاعتماد على `debug_assert`
    /// الأصل وحده.
    pub callback_delay_millis: i64,
    /// بروفايل off-the-record: لا تُحفظ مدخلات ولا
    /// يُستورد شيء، كما لا تُنشأ خدمة كلمات مرور
    /// له في الأصل.
    pub off_the_record: bool,
}

/// خطأ إنشاء الخدمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilePasswordsError {
    /// `callback_delay_millis` سالب؛ الأصل يؤكّد
    /// `delayMillis >= 0`.
    NegativeCallbackDelay,
}

/// ملخص مدخل محفوظ لعرض الإعدادات ومرشّحي الملء:
/// بلا كلمة مرور أبدًا (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPasswordSummary {
    pub url: String,
    pub origin_url: String,
    pub username: String,
    /// وجود كلمة مرور فقط، لا قيمتها ولا طولها.
    pub has_password: bool,
}

impl From<&SavedPasswordEntry> for SavedPasswordSummary {
    fn from(entry: &SavedPasswordEntry) -> Self {
        Self {
            url: entry.get_url().to_string(),
            origin_url: entry.get_origin_url().to_string(),
            username: entry.get_user_name().to_string(),
            has_password: !entry.get_password().is_empty(),
        }
    }
}

/// نتيجة حدث حفظ كلمة مرور من نموذج دخول.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordSaveOutcome {
    /// مدخل جديد أُضيف.
    Added,
    /// مدخل قائم بنفس الأصل واسم المستخدم حُدّث.
    Updated,
    /// بروفايل off-the-record: لم يُحفظ شيء.
    OffTheRecordRefused,
    /// أصل أو اسم مستخدم فارغ: لم يُحفظ شيء.
    InvalidEntry,
}

/// نتيجة استيراد CSV من Safari؛ أعداد فقط، بلا أي
/// محتوى صفوف أو كلمات مرور.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafariImportOutcome {
    Imported {
        added: usize,
        updated: usize,
        /// صفوف حالة تحليلها ليست `Ok` أو رابطها
        /// غير صالح أو اسم مستخدمها/كلمتها فارغ.
        skipped_invalid: usize,
    },
    /// فشل إنشاء التسلسل في المحلّل المترجم
    /// (نتيجة `null` في الأصل): لم يُستورد شيء.
    ParseFailed,
    /// بروفايل off-the-record: لم يُستورد شيء.
    OffTheRecordRefused,
}

/// قائمة الـ`Handler` المحلية: حدّ Android الصريح
/// (رأس الملف). كل عنصر (التأخير المطلوب، الرد).
type DelayedQueue = Rc<RefCell<VecDeque<(i64, Box<dyn FnOnce()>)>>>;

struct LocalHandler {
    queue: DelayedQueue,
}

impl Handler for LocalHandler {
    fn post_delayed(&self, callback: Box<dyn FnOnce()>, delay_millis: i64) {
        self.queue.borrow_mut().push_back((delay_millis, callback));
    }
}

/// محلّل حقول CSV محلي بحدّ `CSVFieldParser`:
/// فواصل، وحقول مقتبسة بعلامتي اقتباس (المزدوجة
/// الداخلية تبقى كما هي لأن `convert_utf8` في
/// الوحدة المترجمة هي من يفكّها)، وخطأ صياغة عند
/// اقتباس غير مغلق.
struct LocalCsvFieldParser {
    fields: VecDeque<Option<Result<String, CsvFieldParserError>>>,
}

impl LocalCsvFieldParser {
    fn parse_row(row: &str) -> VecDeque<Option<Result<String, CsvFieldParserError>>> {
        let mut fields = VecDeque::new();
        let chars: Vec<char> = row.chars().collect();
        let mut i = 0usize;
        loop {
            let mut field = String::new();
            if i < chars.len() && chars[i] == '"' {
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '"' {
                        if i + 1 < chars.len() && chars[i + 1] == '"' {
                            // تبقى مزدوجة؛ فكّها في
                            // convert_utf8 المترجمة.
                            field.push('"');
                            field.push('"');
                            i += 2;
                        } else {
                            closed = true;
                            i += 1;
                            break;
                        }
                    } else {
                        field.push(chars[i]);
                        i += 1;
                    }
                }
                if !closed {
                    fields.push_back(Some(Err(CsvFieldParserError)));
                    return fields;
                }
                // ما بعد الاقتباس الختامي حتى الفاصلة
                // يُلحق كما هو (تسامح CSV الشائع).
                while i < chars.len() && chars[i] != ',' {
                    field.push(chars[i]);
                    i += 1;
                }
            } else {
                while i < chars.len() && chars[i] != ',' {
                    field.push(chars[i]);
                    i += 1;
                }
            }
            fields.push_back(Some(Ok(field)));
            if i >= chars.len() {
                break;
            }
            i += 1; // الفاصلة
            if i >= chars.len() {
                fields.push_back(Some(Ok(String::new())));
                break;
            }
        }
        fields
    }
}

impl CsvFieldParser for LocalCsvFieldParser {
    fn next_field(&mut self) -> Option<Result<String, CsvFieldParserError>> {
        self.fields.pop_front().flatten()
    }
}

struct LocalCsvFieldParserFactory;

impl CsvFieldParserFactory for LocalCsvFieldParserFactory {
    fn csv_field_parser(&self, row: &str) -> Box<dyn CsvFieldParser> {
        Box::new(LocalCsvFieldParser {
            fields: LocalCsvFieldParser::parse_row(row),
        })
    }
}

/// بناء `GURL` محلي بحدّه: صالح متى وُجد مخطط
/// ومضيف غير فارغ بعد `://`؛ لا تقنين Chromium.
struct LocalGurlFactory;

impl GurlFactory for LocalGurlFactory {
    fn gurl(&self, field: &str) -> Gurl {
        let valid = match field.split_once("://") {
            Some((scheme, rest)) => {
                !scheme.is_empty()
                    && scheme
                        .bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic())
                    && scheme
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
                    && !rest.split(['/', '?', '#']).next().unwrap_or("").is_empty()
            }
            None => false,
        };
        Gurl::from_boundary(field.to_string(), valid)
    }
}

/// أدوات نصوص `base` محلية بحدّها (ASCII فقط كما
/// أسماء الأصل).
struct LocalBaseStringUtil;

impl BaseStringUtil for LocalBaseStringUtil {
    fn trim_whitespace_ascii(&self, input: &str) -> String {
        input
            .trim_matches(|c: char| c.is_ascii_whitespace())
            .to_string()
    }
    fn to_lower_ascii(&self, input: &str) -> String {
        input.to_ascii_lowercase()
    }
    fn trim_string_leading(&self, input: &str, chars: &str) -> String {
        input
            .trim_start_matches(|c: char| chars.contains(c))
            .to_string()
    }
}

/// أصل `scheme://host[:port]` من رابط، أو الرابط
/// نفسه إن لم يكن فيه `://`.
fn origin_of(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            format!("{scheme}://{authority}")
        }
        None => url.to_string(),
    }
}

/// خدمة كلمات مرور بروفايل واحد: تملك المدخلات
/// والاستثناءات والمراقبين والمؤجّل، وتستقبل
/// أحداث المتصفح. `Debug` محرَّر: أعداد فقط.
pub struct ProfilePasswords {
    config: ProfilePasswordsConfig,
    entries: Vec<SavedPasswordEntry>,
    /// أصول «لا تحفظ أبدًا» بترتيب إضافتها.
    exceptions: Vec<String>,
    observers: Vec<(usize, Rc<dyn PasswordListObserver>)>,
    next_observer_id: usize,
    delayer: TimedCallbackDelayer,
    delayed_queue: DelayedQueue,
    /// آخر عددين أعلنتهما الخدمة لنفسها عبر تنفيذها
    /// `PasswordListObserver` (خلايا لأن الواجهة
    /// `&self` كما Java).
    last_announced_password_count: Cell<Option<i32>>,
    last_announced_exception_count: Cell<Option<i32>>,
    /// كم إشعار تحديث مؤجّل نُفّذ فعلًا عند الضخّ.
    delayed_refreshes_run: Rc<Cell<usize>>,
}

impl std::fmt::Debug for ProfilePasswords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // أعداد وحالة فقط؛ لا مدخلات ولا كلمات مرور.
        f.debug_struct("ProfilePasswords")
            .field("off_the_record", &self.config.off_the_record)
            .field("entries", &self.entries.len())
            .field("exceptions", &self.exceptions.len())
            .field("observers", &self.observers.len())
            .field("pending_delayed", &self.delayed_queue.borrow().len())
            .finish()
    }
}

impl PasswordListObserver for ProfilePasswords {
    fn password_list_available(&self, count: i32) {
        self.last_announced_password_count.set(Some(count));
    }
    fn password_exception_list_available(&self, count: i32) {
        self.last_announced_exception_count.set(Some(count));
    }
}

impl ProfilePasswords {
    pub fn new(config: ProfilePasswordsConfig) -> Result<Self, ProfilePasswordsError> {
        if config.callback_delay_millis < 0 {
            return Err(ProfilePasswordsError::NegativeCallbackDelay);
        }
        let delayed_queue: DelayedQueue = Rc::new(RefCell::new(VecDeque::new()));
        let delayer = TimedCallbackDelayer::new(
            Box::new(LocalHandler {
                queue: Rc::clone(&delayed_queue),
            }),
            config.callback_delay_millis,
        );
        Ok(Self {
            config,
            entries: Vec::new(),
            exceptions: Vec::new(),
            observers: Vec::new(),
            next_observer_id: 0,
            delayer,
            delayed_queue,
            last_announced_password_count: Cell::new(None),
            last_announced_exception_count: Cell::new(None),
            delayed_refreshes_run: Rc::new(Cell::new(0)),
        })
    }

    /// حدث إنشاء البروفايل: إعلان العددين الحاليين
    /// للمراقبين كما تفتح إعدادات كلمات المرور.
    pub fn on_profile_created(&mut self) {
        self.announce_counts();
    }

    /// حدث إغلاق البروفايل: إسقاط المدخلات
    /// والاستثناءات والمراقبين والردود المؤجلة.
    /// لا تصفير بايتات مضمون (رأس الملف).
    pub fn on_profile_shutdown(&mut self) {
        self.entries.clear();
        self.exceptions.clear();
        self.observers.clear();
        self.delayed_queue.borrow_mut().clear();
        self.last_announced_password_count.set(None);
        self.last_announced_exception_count.set(None);
    }

    /// تسجيل مراقب قائمة (سطح إعدادات مثلًا)؛
    /// يُعلم فورًا بالعددين الحاليين. يرجع معرّفًا
    /// للإلغاء.
    pub fn add_observer(&mut self, observer: Rc<dyn PasswordListObserver>) -> usize {
        let id = self.next_observer_id;
        self.next_observer_id += 1;
        observer.password_list_available(self.password_count_i32());
        observer.password_exception_list_available(self.exception_count_i32());
        self.observers.push((id, observer));
        id
    }

    pub fn remove_observer(&mut self, id: usize) -> bool {
        let before = self.observers.len();
        self.observers.retain(|(observer_id, _)| *observer_id != id);
        self.observers.len() != before
    }

    /// حدث حفظ من نموذج دخول وافق عليه المستخدم.
    /// كلمة المرور تدخل التخزين الخاص ولا تظهر في
    /// النتيجة ولا تُسجَّل.
    pub fn on_password_saved(
        &mut self,
        url: &str,
        origin_url: &str,
        username: &str,
        password: &str,
    ) -> PasswordSaveOutcome {
        if self.config.off_the_record {
            return PasswordSaveOutcome::OffTheRecordRefused;
        }
        if origin_url.is_empty() || username.is_empty() {
            return PasswordSaveOutcome::InvalidEntry;
        }
        let entry = SavedPasswordEntry::new(
            url.to_string(),
            origin_url.to_string(),
            username.to_string(),
            password.to_string(),
        );
        let outcome = self.upsert(entry);
        self.announce_counts();
        self.schedule_delayed_refresh();
        outcome
    }

    /// حدث حذف مدخل من الإعدادات.
    pub fn on_password_deleted(&mut self, origin_url: &str, username: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| {
            !(entry.get_origin_url() == origin_url && entry.get_user_name() == username)
        });
        let removed = self.entries.len() != before;
        if removed {
            self.announce_counts();
            self.schedule_delayed_refresh();
        }
        removed
    }

    /// حدث «لا تحفظ أبدًا لهذا الأصل».
    pub fn on_exception_added(&mut self, origin_url: &str) -> bool {
        if self.config.off_the_record
            || origin_url.is_empty()
            || self.exceptions.iter().any(|e| e == origin_url)
        {
            return false;
        }
        self.exceptions.push(origin_url.to_string());
        self.announce_counts();
        true
    }

    pub fn on_exception_removed(&mut self, origin_url: &str) -> bool {
        let before = self.exceptions.len();
        self.exceptions.retain(|e| e != origin_url);
        let removed = self.exceptions.len() != before;
        if removed {
            self.announce_counts();
        }
        removed
    }

    /// هل الأصل في قائمة الاستثناءات؟ يقرأه حدث
    /// عرض حفظ كلمة مرور قبل السؤال.
    pub fn is_exception(&self, origin_url: &str) -> bool {
        self.exceptions.iter().any(|e| e == origin_url)
    }

    /// حدث تنقّل/تركيز نموذج دخول: مرشّحو الملء
    /// لهذا الأصل كملخصات بلا كلمات مرور. الملء
    /// الفعلي عند مضيفه (رأس الملف).
    pub fn on_login_form_for_origin(&self, origin_url: &str) -> Vec<SavedPasswordSummary> {
        self.entries
            .iter()
            .filter(|entry| entry.get_origin_url() == origin_url)
            .map(SavedPasswordSummary::from)
            .collect()
    }

    /// كل الملخصات بترتيب الحفظ، لعرض الإعدادات.
    pub fn summaries(&self) -> Vec<SavedPasswordSummary> {
        self.entries
            .iter()
            .map(SavedPasswordSummary::from)
            .collect()
    }

    pub fn password_count(&self) -> usize {
        self.entries.len()
    }

    pub fn exception_count(&self) -> usize {
        self.exceptions.len()
    }

    /// آخر عددين أُعلنا عبر `PasswordListObserver`.
    pub fn last_announced_counts(&self) -> (Option<i32>, Option<i32>) {
        (
            self.last_announced_password_count.get(),
            self.last_announced_exception_count.get(),
        )
    }

    /// استيراد CSV من Safari عبر المحلّل المترجم
    /// نفسه؛ الصفوف الصالحة تصبح مدخلات محفوظة،
    /// والنتيجة أعداد فقط.
    pub fn import_safari_csv(&mut self, raw_csv: &str) -> SafariImportOutcome {
        if self.config.off_the_record {
            return SafariImportOutcome::OffTheRecordRefused;
        }
        let parser_factory = LocalCsvFieldParserFactory;
        let gurl_factory = LocalGurlFactory;
        let string_util = LocalBaseStringUtil;
        let parser = CsvSafariPasswordParserImpl::new(&parser_factory, &gurl_factory, &string_util);
        let received: Rc<RefCell<Option<Option<MojomCsvSafariPasswordSequence>>>> =
            Rc::new(RefCell::new(None));
        let received_clone = Rc::clone(&received);
        parser.parse_csv(
            raw_csv,
            Box::new(move |result| {
                *received_clone.borrow_mut() = Some(result);
            }),
        );
        let sequence = match received.borrow_mut().take() {
            Some(Some(sequence)) => sequence,
            // null في الأصل أو رد لم يصل: لا استيراد.
            _ => return SafariImportOutcome::ParseFailed,
        };
        let (mut added, mut updated, mut skipped_invalid) = (0usize, 0usize, 0usize);
        for password in &sequence.csv_passwords {
            let url = match password.get_url() {
                Ok(gurl) if gurl.is_valid() => gurl.spec().to_string(),
                _ => {
                    skipped_invalid += 1;
                    continue;
                }
            };
            if password.get_parse_status() != CsvSafariPasswordStatus::Ok
                || password.get_username().is_empty()
                || password.get_password().is_empty()
            {
                skipped_invalid += 1;
                continue;
            }
            let entry = SavedPasswordEntry::new(
                url.clone(),
                origin_of(&url),
                password.get_username().to_string(),
                password.get_password().to_string(),
            );
            match self.upsert(entry) {
                PasswordSaveOutcome::Added => added += 1,
                PasswordSaveOutcome::Updated => updated += 1,
                _ => skipped_invalid += 1,
            }
        }
        if added + updated > 0 {
            self.announce_counts();
            self.schedule_delayed_refresh();
        }
        SafariImportOutcome::Imported {
            added,
            updated,
            skipped_invalid,
        }
    }

    /// تأجيل رد عبر `TimedCallbackDelayer` المترجم؛
    /// يبقى في القائمة المحلية حتى يضخّها المضيف
    /// (حدّ Android، رأس الملف).
    pub fn delay_callback(&self, callback: Box<dyn FnOnce()>) {
        self.delayer.delay(callback);
    }

    pub fn pending_delayed_count(&self) -> usize {
        self.delayed_queue.borrow().len()
    }

    /// التأخيرات المطلوبة للردود المعلّقة بترتيبها،
    /// للتحقق أن التأخير الثابت وصل كما هو.
    pub fn pending_delayed_millis(&self) -> Vec<i64> {
        self.delayed_queue
            .borrow()
            .iter()
            .map(|(delay, _)| *delay)
            .collect()
    }

    /// ضخّ الردود المؤجلة بترتيبها (مقابل تنفيذ
    /// `Handler` لها بعد تأخيرها؛ توقيت الانتظار
    /// نفسه عند مؤقّت المضيف). يرجع كم ردًّا نُفّذ.
    pub fn pump_delayed_callbacks(&mut self) -> usize {
        let mut ran = 0usize;
        loop {
            let next = self.delayed_queue.borrow_mut().pop_front();
            match next {
                Some((_, callback)) => {
                    callback();
                    ran += 1;
                }
                None => break,
            }
        }
        ran
    }

    /// كم إشعار تحديث قائمة مؤجّل نُفّذ فعلًا.
    pub fn delayed_refreshes_run(&self) -> usize {
        self.delayed_refreshes_run.get()
    }

    fn upsert(&mut self, entry: SavedPasswordEntry) -> PasswordSaveOutcome {
        if let Some(existing) = self.entries.iter_mut().find(|existing| {
            existing.get_origin_url() == entry.get_origin_url()
                && existing.get_user_name() == entry.get_user_name()
        }) {
            *existing = entry;
            PasswordSaveOutcome::Updated
        } else {
            self.entries.push(entry);
            PasswordSaveOutcome::Added
        }
    }

    fn password_count_i32(&self) -> i32 {
        i32::try_from(self.entries.len()).unwrap_or(i32::MAX)
    }

    fn exception_count_i32(&self) -> i32 {
        i32::try_from(self.exceptions.len()).unwrap_or(i32::MAX)
    }

    fn announce_counts(&self) {
        let passwords = self.password_count_i32();
        let exceptions = self.exception_count_i32();
        // الخدمة نفسها مراقب أولًا، ثم المسجلون.
        self.password_list_available(passwords);
        self.password_exception_list_available(exceptions);
        for (_, observer) in &self.observers {
            observer.password_list_available(passwords);
            observer.password_exception_list_available(exceptions);
        }
    }

    fn schedule_delayed_refresh(&self) {
        let counter = Rc::clone(&self.delayed_refreshes_run);
        self.delayer.delay(Box::new(move || {
            counter.set(counter.get() + 1);
        }));
    }
}

impl Default for ProfilePasswords {
    fn default() -> Self {
        Self::new(ProfilePasswordsConfig::default())
            .expect("default profile passwords config is valid")
    }
}

thread_local! {
    /// خدمة بروفايل على خيط الواجهة: حدودها المترجمة `Rc`
    /// فلا تدخل حالة `Send` العامة في `LinkedCrates`.
    static SERVICE: RefCell<ProfilePasswords> = RefCell::new(ProfilePasswords::default());
}

/// وصول خدمة خيط الواجهة من `LinkedCrates`/المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfilePasswords) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfilePasswords;

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfilePasswords {
    const SECTION: &'static str = "passwords";

    fn export_persisted_state(&self) -> serde_json::Value {
        // حدّ أمني صريح: مدخلات كلمات المرور (أسماء
        // مستخدمين وكلمات مرور) لا تُصدَّر أبدًا وتبقى
        // ذاكرية حتى مخزن مشفّر خاص. الدائم هنا فقط
        // أصول «لا تحفظ أبدًا» وعدّاد الإشعارات المؤجلة.
        // بروفايل off-the-record لا يحفظ شيئًا.
        if self.config.off_the_record {
            return serde_json::json!({ "off_the_record": true });
        }
        serde_json::json!({
            "never_save_origins": self.exceptions,
            "delayed_refreshes_run": self.delayed_refreshes_run.get(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_string_list, state_u64};
        if self.config.off_the_record {
            return 0;
        }
        let mut applied = 0;
        if let Some(origins) = state_string_list(state, "never_save_origins", 10_000) {
            let mut deduped: Vec<String> = Vec::new();
            for origin in origins {
                if origin.len() <= 2048 && !deduped.contains(&origin) {
                    deduped.push(origin);
                }
            }
            applied += deduped.len();
            self.exceptions = deduped;
        }
        if let Some(count) = state_u64(state, "delayed_refreshes_run") {
            self.delayed_refreshes_run
                .set(usize::try_from(count).unwrap_or(usize::MAX));
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingObserver {
        passwords: Cell<Option<i32>>,
        exceptions: Cell<Option<i32>>,
    }

    impl PasswordListObserver for RecordingObserver {
        fn password_list_available(&self, count: i32) {
            self.passwords.set(Some(count));
        }
        fn password_exception_list_available(&self, count: i32) {
            self.exceptions.set(Some(count));
        }
    }

    fn service() -> ProfilePasswords {
        ProfilePasswords::new(ProfilePasswordsConfig {
            callback_delay_millis: 250,
            off_the_record: false,
        })
        .expect("config")
    }

    #[test]
    fn negative_delay_rejected() {
        let result = ProfilePasswords::new(ProfilePasswordsConfig {
            callback_delay_millis: -1,
            off_the_record: false,
        });
        assert_eq!(
            result.err(),
            Some(ProfilePasswordsError::NegativeCallbackDelay)
        );
    }

    #[test]
    fn save_announces_counts_and_summary_hides_password() {
        let mut service = service();
        let observer = Rc::new(RecordingObserver {
            passwords: Cell::new(None),
            exceptions: Cell::new(None),
        });
        service.add_observer(Rc::clone(&observer) as Rc<dyn PasswordListObserver>);
        assert_eq!(observer.passwords.get(), Some(0));

        let outcome = service.on_password_saved(
            "https://example.com/login",
            "https://example.com",
            "user",
            "s3cret-value",
        );
        assert_eq!(outcome, PasswordSaveOutcome::Added);
        assert_eq!(observer.passwords.get(), Some(1));
        assert_eq!(service.last_announced_counts(), (Some(1), Some(0)));

        let summaries = service.summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].username, "user");
        assert!(summaries[0].has_password);
        // لا كلمة مرور في الملخص ولا في Debug الخدمة.
        assert!(!format!("{summaries:?}").contains("s3cret-value"));
        assert!(!format!("{service:?}").contains("s3cret-value"));

        // نفس الأصل والمستخدم: تحديث لا إضافة.
        assert_eq!(
            service.on_password_saved(
                "https://example.com/login",
                "https://example.com",
                "user",
                "other-value",
            ),
            PasswordSaveOutcome::Updated
        );
        assert_eq!(service.password_count(), 1);
        assert!(!format!("{:?}", service.summaries()).contains("other-value"));
    }

    #[test]
    fn delayed_refresh_waits_for_pump_with_fixed_delay() {
        let mut service = service();
        service.on_password_saved("https://a.example/", "https://a.example", "u", "p");
        assert_eq!(service.pending_delayed_millis(), vec![250]);
        assert_eq!(service.delayed_refreshes_run(), 0);
        assert_eq!(service.pump_delayed_callbacks(), 1);
        assert_eq!(service.delayed_refreshes_run(), 1);
        assert_eq!(service.pending_delayed_count(), 0);
    }

    #[test]
    fn exceptions_and_delete_announce() {
        let mut service = service();
        service.on_profile_created();
        assert_eq!(service.last_announced_counts(), (Some(0), Some(0)));
        assert!(service.on_exception_added("https://never.example"));
        assert!(!service.on_exception_added("https://never.example"));
        assert!(service.is_exception("https://never.example"));
        assert_eq!(service.last_announced_counts(), (Some(0), Some(1)));

        service.on_password_saved("https://a.example/", "https://a.example", "u", "p");
        assert_eq!(
            service.on_login_form_for_origin("https://a.example").len(),
            1
        );
        assert!(service
            .on_login_form_for_origin("https://b.example")
            .is_empty());
        assert!(service.on_password_deleted("https://a.example", "u"));
        assert!(!service.on_password_deleted("https://a.example", "u"));
        assert_eq!(service.last_announced_counts(), (Some(0), Some(1)));
        assert!(service.on_exception_removed("https://never.example"));
        assert_eq!(service.exception_count(), 0);
    }

    #[test]
    fn safari_import_collects_valid_rows_only() {
        let mut service = service();
        let csv = "Title,URL,Username,Password,Notes\n\
                   Example,https://example.com/login,user1,pw-one,note\n\
                   Bad,not-a-url,user2,pw-two,\n\
                   Empty,https://empty.example/,user3,,\n\
                   Quoted,\"https://quoted.example/login\",\"us\"\"er\",pw-three,";
        let outcome = service.import_safari_csv(csv);
        assert_eq!(
            outcome,
            SafariImportOutcome::Imported {
                added: 2,
                updated: 0,
                skipped_invalid: 2,
            }
        );
        assert_eq!(service.password_count(), 2);
        let summaries = service.summaries();
        assert_eq!(summaries[0].origin_url, "https://example.com");
        // الاقتباس المزدوج فُكّ في اسم المستخدم.
        assert_eq!(summaries[1].username, "us\"er");
        assert!(!format!("{summaries:?}").contains("pw-one"));
        assert!(!format!("{service:?}").contains("pw-three"));
        assert_eq!(service.last_announced_counts(), (Some(2), Some(0)));

        // إعادة الاستيراد: تحديث لا تكرار.
        assert_eq!(
            service.import_safari_csv(csv),
            SafariImportOutcome::Imported {
                added: 0,
                updated: 2,
                skipped_invalid: 2,
            }
        );
        assert_eq!(service.password_count(), 2);
    }

    #[test]
    fn safari_import_parse_failure_imports_nothing() {
        let mut service = service();
        assert_eq!(
            service.import_safari_csv(""),
            SafariImportOutcome::ParseFailed
        );
        // بلا أعمدة مطلوبة: فشل إنشاء التسلسل.
        assert_eq!(
            service.import_safari_csv("a,b,c\n1,2,3"),
            SafariImportOutcome::ParseFailed
        );
        assert_eq!(service.password_count(), 0);
    }

    #[test]
    fn off_the_record_refuses_save_and_import() {
        let mut service = ProfilePasswords::new(ProfilePasswordsConfig {
            callback_delay_millis: 0,
            off_the_record: true,
        })
        .expect("config");
        assert_eq!(
            service.on_password_saved("https://a.example/", "https://a.example", "u", "p"),
            PasswordSaveOutcome::OffTheRecordRefused
        );
        assert_eq!(
            service.import_safari_csv("URL,Username,Password\nhttps://a.example/,u,p"),
            SafariImportOutcome::OffTheRecordRefused
        );
        assert!(!service.on_exception_added("https://a.example"));
        assert_eq!(service.password_count(), 0);
    }

    #[test]
    fn shutdown_clears_state_and_observers() {
        let mut service = service();
        let observer = Rc::new(RecordingObserver {
            passwords: Cell::new(None),
            exceptions: Cell::new(None),
        });
        let id = service.add_observer(Rc::clone(&observer) as Rc<dyn PasswordListObserver>);
        service.on_password_saved("https://a.example/", "https://a.example", "u", "p");
        service.on_profile_shutdown();
        assert_eq!(service.password_count(), 0);
        assert_eq!(service.pending_delayed_count(), 0);
        assert_eq!(service.last_announced_counts(), (None, None));
        assert!(!service.remove_observer(id));
    }
}
