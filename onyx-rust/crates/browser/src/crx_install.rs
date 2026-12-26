//! تثبيت إضافات Chrome Web Store كما Brave: المتجر نفسه
//! متجر Google الرسمي (لا متجر خاص ولا وهمي عندنا)،
//! والحزمة CRX3 تُنزَّل من نقطة تحديث Google الرسمية
//! ثم تُفك وتُثبّت محليًا بعد عرض أذونات manifest
//! وموافقة صريحة.
//!
//! حدود صادقة بعد CORE-EXT-REGISTRY-UNIFY: سجل واحد
//! هو سجل Chromium نفسه. (1) المدير الأصلي Chrome
//! style (EXT-002، ملك shell) يفتح المتجر ويثبّت
//! مباشرة بخدمة إضافات Chromium في
//! `Default/Extensions`، وإعادة تسمية زر المتجر
//! مربوطة فيه وفي تبويب المتجر والخاصة والإطارات
//! الفرعية ذات نطاق المتجر (WSRR-01/02؛ عالم رئيسي لا
//! معزول لحد CEF الموثق في
//! CORE-WEBSTORE-RELABEL-FIX-AR.md)، والمثبتة تظهر في
//! صفحة التبويب بحالتها. (2) هذه الوحدة مسار يدوي
//! داخل crates/browser: رابط/معرّف الإضافة ← تنزيل
//! CRX من Google ← فك وتسجيل مؤقت في
//! `extensions.txt` يعمل content scripts فقط حتى
//! يُرحَّل إلى سجل Chromium عند إعادة التشغيل
//! (extensions_stage5::apply_startup). Brave يعيد
//! تسمية زر المتجر لهويته (`webstore.ts`: Add to
//! Chrome ← Add to Brave بنصوص 68 لغة وfallback)؛
//! نظيرنا بهويتنا ONYX RUST بالنصوص نفسها من مرجع
//! Brave ([`webstore_relabel_js`])، ولا اسم Brave
//! هويةً في الناتج. التحقق: معرّف CRX3 الموقّع في
//! الترويسة يطابق المعرّف المطلوب إن وُجد؛ لا تحقق
//! توقيع RSA كامل بعد، فلا ادعاء أن الحزمة موقعة
//! تحققنا منها تشفيريًا.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const CHROME_WEB_STORE_URL: &str = "https://chromewebstore.google.com/";

/// فك ترميز `%XX` في مضيف كما محلل Chromium،
/// مقيدًا بناتج حروف مضيف ASCII آمنة وحدها
/// (WSIR-03)؛ غيره `None` فيُرفض لا يُخمَّن.
pub fn decode_host_percent(host: &str) -> Option<String> {
    let bytes = host.as_bytes();
    let mut out = String::with_capacity(host.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = if bytes[i] == b'%' {
            let hex = host.get(i + 1..i + 3)?;
            let v = u8::from_str_radix(hex, 16).ok()?;
            i += 3;
            v
        } else {
            i += 1;
            bytes[i - 1]
        };
        if !(b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')) {
            return None;
        }
        out.push(b as char);
    }
    (!out.is_empty()).then_some(out)
}

/// هل الرابط صفحة Chrome Web Store التي يعيد Brave
/// تسمية أزرارها؟ نطاقا manifest مكوّن Brave
/// (`components/brave_extension/.../manifest.json`):
/// `https://chromewebstore.google.com/*` والقديم
/// `https://chrome.google.com/webstore/*` فقط؛ لا
/// http ولا نطاق فرعي مخادع ولا مسار آخر على
/// chrome.google.com.
///
/// حواف WSRR-09: أشكال شرعية يقبلها محلل الروابط في
/// Chromium قبل التحميل تُقبل هنا أيضًا حتى لا يفلت
/// زر متجر حقيقي: مضيف عارٍ بلا `/`، وعارٍ مع
/// `?query`/`#fragment`، ومنفذ رقمي صريح (نمط مطابقة
/// manifest بلا منفذ يطابق أي منفذ في Chromium)،
/// ونقطة أخيرة في المضيف، وحالة أحرف المخطط/المضيف
/// (تُطبَّع صغيرة في Chromium؛ المسار حساس للحالة
/// كما الأصل). WSFR-07: شرطة عكسية بعد السلطة
/// (مسار/استعلام/جزء) لا ترفض الكل كما قبل — محلل
/// Chromium للمخططات الخاصة يعاملها فاصل مسار،
/// فتُطبَّع `/` في المسار وحده قبل فحص `/webstore`
/// وتبقى بلا أثر في الاستعلام/الجزء؛ ومخطط بلا
/// `://` بصيغة `https:host/...` يقبله محلل
/// Chromium للمخطط الخاص فيُقبل هنا بالمضيف نفسه
/// وحده. WSGR-04: شرطة عكسية بعد المضيف مباشرة
/// (`https://host\detail`) و`https:\\host` فاصل
/// مسار/سلطة عند Chromium للمخطط الخاص فتُقبل
/// وتُطبَّع، و`host\@evil` مساره `/@evil` على مضيف
/// المتجر نفسه بعد التطبيع لا userinfo. ويُرفض:
/// userinfo (`@` قبل أول فاصل مسار — حيلة مخادع)،
/// وشرطة عكسية في المخطط، ومسافات/تحكم، ومسار
/// `/webstore` يهرب بمقطع نقطة (`..`/`.` وصيغ
/// `%2e` المكافئة عند تطبيع Chromium: `.%2e` و
/// `%2e.` و`%2e%2e` و`%2e` وحده)، ومضيف مفكوكه
/// خارج حروف ASCII الآمنة. WSIR-03: ترميز % في
/// المضيف يُفك كما Chromium (فالمتجر المرمّز متجر)،
/// والمنفذ الفارغ بلا منفذ، ومنفذ 0 صالح عنده
/// ويطابقه نمط manifest بلا منفذ.
/// باقٍ معلن أوسع من حرفية manifest: منفذ غير
/// قياسي ونقطة أخيرة وعارٍ/استعلام — كلها أشكال
/// يطبعها Chromium أو يطابقها نمط manifest بلا
/// منفذ؛ اعتراض المدير نفسه سطحنا لا سطح الأصل.
pub fn is_webstore_url(url: &str) -> bool {
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("https") || scheme.contains('\\') {
        return false;
    }
    // `https://host` أو `https:\\host` أو `https:host`
    // (مخطط خاص في Chromium: الشرطة العكسية فاصل
    // كالشرطة)؛ شرطة واحدة بعد النقطتين صيغة ملتبسة
    // تُرفض لا تُخمَّن (WSGR-04).
    let rest = match rest
        .strip_prefix("//")
        .or_else(|| rest.strip_prefix("\\\\"))
    {
        Some(r) => r,
        None if !rest.starts_with(['/', '\\', '?', '#']) && !rest.is_empty() => rest,
        None => return false,
    };
    // السلطة حتى أول فاصل مسار (/ أو \ عند Chromium
    // للمخطط الخاص) أو ? أو #؛ شرطة عكسية بعد المضيف
    // مباشرة بداية مسار لا جزء سلطة (WSGR-04)، وفي
    // المسار/الاستعلام/الجزء لا ترفض الكل (WSFR-07).
    let auth_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    let tail = &rest[auth_end..];
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    // مضيف[:منفذ رقمي]؛ لا IPv6 ولا منفذ غير رقمي.
    // WSIR-03: منفذ فارغ عند Chromium بلا منفذ،
    // ومنفذ 0 رابط صالح عنده ونمط manifest بلا منفذ
    // يطابق أي منفذ، فلا يُرفضان هنا.
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port {
        if !p.is_empty()
            && (!p.bytes().all(|b| b.is_ascii_digit())
                || p.parse::<u32>().map_or(true, |v| v > 65535))
        {
            return false;
        }
    }
    // WSIR-03: مضيف بترميز % يفكّه محلل Chromium
    // قبل التحميل (chromewebstore%2egoogle.com هو
    // نطاق المتجر نفسه عنده) فيُفك هنا بالمقارنة
    // نفسها؛ المفكوك مقيد بحروف مضيف ASCII
    // (حرف/رقم/نقطة/شرطة/شرطة سفلية) فلا يمر
    // %2f أو %40 أو تحكم مخادعًا.
    let Some(host_decoded) = decode_host_percent(host) else {
        return false;
    };
    let host = host_decoded.strip_suffix('.').unwrap_or(&host_decoded);
    // شرطة عكسية في المسار فاصل عند Chromium للمخطط
    // الخاص (`/webstore\detail` مسار متجر فعلي)،
    // فتُطبَّع قبل الفحص؛ في الاستعلام/الجزء بلا أثر.
    let path_owned = tail
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .replace('\\', "/");
    let path = path_owned.as_str();
    if host.eq_ignore_ascii_case("chromewebstore.google.com") {
        // أي مسار على نطاق المتجر (أو عارٍ/استعلام وحده).
        return path.is_empty() || path.starts_with('/');
    }
    if host.eq_ignore_ascii_case("chrome.google.com") {
        // /webstore وحده أو تحته، بلا هروب مقطع نقطة
        // يخرج منه قبل تطبيع Chromium (إدخال خام من
        // شريط العنوان). WSGR-04: مقطع النقطة عند
        // تطبيع Chromium يشمل صيغ %2e (`%2e%2e` و
        // `.%2e` و`%2e.` و`%2e`) لا `..`/`.` وحدهما؛
        // فك %2e وحده (لا %252e المزدوج ولا %2f) قبل
        // المقارنة حتى لا يُعترض للمدير رابط يطبّعه
        // Chromium خارج المتجر.
        if path != "/webstore" && !path.starts_with("/webstore/") {
            return false;
        }
        return !path.split('/').any(|seg| {
            let decoded = seg.replace("%2e", ".").replace("%2E", ".");
            decoded == ".." || decoded == "."
        });
    }
    false
}

/// نصوص زر المتجر من مرجع Brave حرفيًا: كل `_locales`
/// في `components/brave_extension/extension/
/// brave_extension/_locales/*/messages.json` (68
/// لغة): (اللغة، addToChrome، addToBrave،
/// removeFromChrome، removeFromBrave). لا ترجمة
/// مخترعة: المصدر نص Google كما في ملف Brave،
/// والهدف نص Brave نفسه بهوية ONYX RUST عند التوليد
/// ([`webstore_relabel_target`]). شذوذ مصدر موثق:
/// cs/sk/sl هدف الإزالة في ملف Brave بلا كلمة Brave
/// أصلًا («…Chromu/Chroma» — عيب ملف لغة الأصل)،
/// وpt_BR هدف الإزالة فيه Brave مرتين، وam هدف
/// الإزالة كيانات HTML حرفية؛ تُعامل كلها بقاعدة
/// الهوية نفسها بلا إعادة صياغة.
pub const WEBSTORE_LOCALES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "af",
        "Add to Chrome",
        "Voeg by Brave",
        "Remove from Chrome",
        "Verwyder van Brave",
    ),
    (
        "am",
        "Add to Chrome",
        "ወደ Brave ያክሉ",
        "Remove from Chrome",
        "&#4776;Brave &#4768;&#4661;&#4808;&#4877;&#4853;",
    ),
    (
        "ar",
        "‏إضافة إلى Chrome",
        "‏إضافة إلى Brave",
        "‏الإزالة من Chrome",
        "‏إزالة من Brave",
    ),
    (
        "az",
        "Add to Chrome",
        "Brave-ə əlavə et",
        "Remove from Chrome",
        "Brave-dən çıxar",
    ),
    (
        "bg",
        "Добавяне",
        "Добавяне към Brave",
        "Премахване от Chrome",
        "Премахване от Brave",
    ),
    (
        "bn",
        "Chrome এ জুড়ুন",
        "Brave-এ জুড়ুন",
        "Chrome থেকে সরান",
        "Brave থেকে সরান",
    ),
    (
        "bs",
        "Add to Chrome",
        "Dodajte u Brave",
        "Remove from Chrome",
        "Ukloni iz programa Brave",
    ),
    (
        "ca",
        "Afegeix a Chrome",
        "Afegeix a Brave",
        "Suprimeix de Chrome",
        "Suprimeix de Brave",
    ),
    (
        "cs",
        "Přidat do Chromu",
        "Přidat do prohlížeče Brave",
        "Odstranit z Chromu",
        "Odstranit z Chromu",
    ),
    (
        "da",
        "Føj til Chrome",
        "Føj til Brave",
        "Fjern fra Chrome",
        "Fjern fra Brave",
    ),
    (
        "de",
        "Hinzufügen zu Chrome",
        "Zu Brave hinzufügen",
        "Aus Chrome entfernen",
        "Aus Brave entfernen",
    ),
    (
        "el",
        "ΠΡΟΣΘΗΚH",
        "Προσθήκη στο Brave",
        "Κατάργηση από το Chrome",
        "Κατάργηση από το Brave",
    ),
    (
        "en_GB",
        "Add to Chrome",
        "Add to Brave",
        "Remove from Chrome",
        "Remove from Brave",
    ),
    (
        "en_US",
        "Add to Chrome",
        "Add to Brave",
        "Remove from Chrome",
        "Remove from Brave",
    ),
    (
        "es",
        "Añadir a Chrome",
        "Añadir a Brave",
        "Desinstalar",
        "Desinstalar de Brave",
    ),
    (
        "es_419",
        "Agregar a Chrome",
        "Agregar a Brave",
        "Eliminar de Chrome",
        "Eliminar de Brave",
    ),
    (
        "et",
        "Lisa Chrome'i",
        "Brave'i lisamine",
        "Chrome'ist eemaldamine",
        "Eemalda Brave'ist",
    ),
    (
        "fa",
        "‏افزودن به Chrome",
        "‏افزودن به Brave",
        "‏حذف از Chrome",
        "‏حذف از Brave",
    ),
    (
        "fi",
        "Lisää Chromeen",
        "Lisää Braveiin",
        "Poista Chromesta",
        "Poista Bravesta",
    ),
    (
        "fil",
        "Idagdag sa Chrome",
        "Idagdag sa Brave",
        "Alisin sa Chrome",
        "Alisin sa Brave",
    ),
    (
        "fr",
        "Ajouter à Chrome",
        "Ajouter à Brave",
        "Supprimer de Chrome",
        "Supprimer de Brave",
    ),
    (
        "gu",
        "Chrome માં ઉમેરો",
        "Brave માં ઉમેરો",
        "Chrome માંથી દૂર કરો",
        "Brave માંથી દૂર કરો",
    ),
    (
        "he",
        "‏הוספה ל-Chrome",
        "‏הוסף ל-‏Brave‏",
        "‏הסרה מ-Chrome",
        "‏הסר מ-Brave",
    ),
    (
        "hi",
        "Chrome में जोड़ें",
        "Brave में जोड़ें",
        "Chrome से हटाएं",
        "Brave से हटाएँ",
    ),
    (
        "hr",
        "Dodaj u Chrome",
        "Dodajte u Brave",
        "Ukloni iz programa Chrome",
        "Ukloni iz programa Brave",
    ),
    (
        "hu",
        "Hozzáadás",
        "Hozzáadás a Brave-hez",
        "Eltávolítás a Chrome-ból",
        "Eltávolítás a Brave-ból",
    ),
    (
        "id",
        "Tambahkan ke Chrome",
        "Tambahkan ke Brave",
        "Hapus dari Chrome",
        "Hapus dari Brave",
    ),
    (
        "it",
        "Aggiungi",
        "Aggiungi a Brave",
        "Rimuovi da Google Chrome",
        "Rimuovi da Brave",
    ),
    (
        "ja",
        "Chrome に追加",
        "Brave に追加",
        "Chrome から削除します",
        "Brave から削除",
    ),
    (
        "ka",
        "Add to Chrome",
        "Brave-ში დამატება",
        "Remove from Chrome",
        "Brave-დან წაშლა",
    ),
    (
        "kk",
        "Add to Chrome",
        "Brave-ға қосу",
        "Remove from Chrome",
        "Brave-дан жою",
    ),
    (
        "km",
        "Add to Chrome",
        "បន្ថែមទៅ Brave",
        "Remove from Chrome",
        "ដកចេញពី Brave",
    ),
    (
        "kn",
        "Add to Chrome",
        "Brave ಗೆ ಸೇರಿಸಿ",
        "Remove from Chrome",
        "Brave ನಿಂದ ತೆಗೆದುಹಾಕು",
    ),
    (
        "ko",
        "Chrome에 추가",
        "Brave에 추가",
        "Chrome에서 삭제",
        "Brave에서 제거",
    ),
    (
        "lo",
        "Add to Chrome",
        "ເພີ່ມໃສ່ Brave",
        "Remove from Chrome",
        "ປິດອອກຈາກ Brave",
    ),
    (
        "lt",
        "Pridėt į „Chrome“",
        "Pridėti prie „Brave“",
        "Pašalinti iš „Chrome“",
        "Pašalinti iš „Brave“",
    ),
    (
        "lv",
        "Pievienot Chrome",
        "Pievienot pārlūkam Brave",
        "Noņemt no pārlūka Chrome",
        "Noņemt no pārlūka Brave",
    ),
    (
        "mk",
        "Add to Chrome",
        "Додај во Brave",
        "Remove from Chrome",
        "Отстрани од Brave",
    ),
    (
        "ml",
        "Chrome-ലേക്ക് ചേർക്കുക",
        "Brave-ലേക്ക് ചേർക്കൂ",
        "Chrome-ൽ നിന്ന് നീക്കംചെയ്യുക",
        "Brave-ൽ നിന്ന് നീക്കം ചെയ്യുക",
    ),
    (
        "mn",
        "Add to Chrome",
        "Brave-д нэмэх",
        "Remove from Chrome",
        "Brave-с устгах",
    ),
    (
        "mr",
        "Chrome मध्ये जोडा",
        "Brave वर जोडा",
        "Chrome मधून काढून टाका",
        "Brave मधून काढा",
    ),
    (
        "ms",
        "Tambahkan pada Chrome",
        "Tambah ke Brave",
        "Alih Keluar dari Chrome",
        "Alih keluar daripada Brave",
    ),
    (
        "my",
        "Add to Chrome",
        "Brave တွင်ထည့်ရန်",
        "Remove from Chrome",
        "Brave မှဖယ်ရှားရန်",
    ),
    (
        "nl",
        "Toevoegen aan Chrome",
        "Toevoegen aan Brave",
        "Verwijderen uit Chrome",
        "Verwijderen uit Brave",
    ),
    (
        "no",
        "Legg til i Chrome",
        "Legg til i Brave",
        "Fjern fra Chrome",
        "Fjern fra Brave",
    ),
    (
        "pl",
        "Dodaj do Chrome",
        "Dodaj do Brave",
        "Usuń z Chrome",
        "Usuń z Brave",
    ),
    (
        "pt_BR",
        "Usar no Chrome",
        "Adicionar ao Brave",
        "Remover do Google Chrome",
        "Remover do Brave Software Brave",
    ),
    (
        "pt_PT",
        "Instalar",
        "Adicionar ao Brave",
        "Remover do Chrome",
        "Remover do Brave",
    ),
    (
        "ro",
        "Adaugă în Chrome",
        "Adăugați la Brave",
        "Eliminați din Chrome",
        "Eliminați din Brave",
    ),
    (
        "ru",
        "Установить",
        "Добавить в Brave",
        "Удалить из Chrome",
        "Удалить из Brave",
    ),
    (
        "si",
        "Add to Chrome",
        "Brave වෙත එක් කරන්න",
        "Remove from Chrome",
        "Brave වෙතින් ඉවත් කරන්න",
    ),
    (
        "sk",
        "Pridať do Chromu",
        "Pridať do prehliadača Brave",
        "Odstrániť z prehliadača Chrome",
        "Odstrániť z Chromu",
    ),
    (
        "sl",
        "Dodaj v Chrome",
        "Dodaj v Brave",
        "Odstrani iz Chroma",
        "Odstrani iz Chroma",
    ),
    (
        "sq",
        "Add to Chrome",
        "Shto te Brave",
        "Remove from Chrome",
        "Hiq nga Brave",
    ),
    (
        "sr",
        "Add to Chrome",
        "Add to Brave",
        "Remove from Chrome",
        "Remove from Brave",
    ),
    (
        "sr_Latn",
        "Add to Chrome",
        "Dodaj u Brave",
        "Remove from Chrome",
        "Ukloni iz Brave-a",
    ),
    (
        "sv",
        "Lägg till",
        "Lägg till i Brave",
        "Ta bort från Chrome",
        "Ta bort från Brave",
    ),
    (
        "sw",
        "Add to Chrome",
        "Ongeza kwenye Brave",
        "Remove from Chrome",
        "Ondoa kwenye Brave",
    ),
    (
        "ta",
        "Chrome இல் சேர்",
        "Brave இல் சேர்",
        "Chrome இலிருந்து அகற்று",
        "Brave இலிருந்து அகற்று",
    ),
    (
        "te",
        "Chromeకి జోడించండి",
        "Braveకు జోడించండి",
        "Chrome నుండి తీసివేయండి",
        "Brave నుండి తీసివేయండి",
    ),
    (
        "th",
        "เพิ่มใน Chrome",
        "เพิ่มลงใน Brave",
        "นำออกจาก Chrome",
        "ลบจาก Brave",
    ),
    (
        "tr",
        "Chrome'a ekle",
        "Brave'a ekle",
        "Chrome'dan kaldır",
        "Brave'dan kaldır",
    ),
    (
        "uk",
        "Додати в Chrome",
        "Додати в Brave",
        "Видалити з Chrome",
        "Видалити з Brave",
    ),
    (
        "ur",
        "Add to Chrome",
        "Add to Brave",
        "Remove from Chrome",
        "Remove from Brave",
    ),
    (
        "uz",
        "Add to Chrome",
        "Brave'ga qoʻshish",
        "Remove from Chrome",
        "Brave'dan olib tashlash",
    ),
    (
        "vi",
        "Thêm vào Chrome",
        "Thêm vào Brave",
        "Xóa khỏi Chrome",
        "Xóa khỏi Brave",
    ),
    (
        "zh_CN",
        "添加至 Chrome",
        "添加到 Brave",
        "从 Chrome 中删除",
        "从Brave中移除",
    ),
    (
        "zh_TW",
        "加到 Chrome",
        "新增至 Brave",
        "從 Chrome 中移除",
        "從 Brave 中移除",
    ),
];

/// هدف إعادة التسمية بهويتنا من نصي الأصل، بقاعدة
/// `webstore.ts` نفسها: إن غاب نص الهدف
/// (`getLocale('addToBrave')` فارغ في الأصل) فالبديل
/// `text.replace('Chrome', 'Brave')`؛ عندنا الهوية
/// ONYX RUST في الحالين. وإن بقي في الهدف شكل مصرّف
/// لاسم Chrome بلا كلمة Brave (عيب cs/sk/sl أعلاه)
/// يُستبدل شكل الاسم وحده بهويتنا — استبدال هوية لا
/// ترجمة مخترعة، وترتيب الكلمات من المصدر كما هو.
pub fn webstore_relabel_target(source: &str, brave_target: &str) -> String {
    if brave_target.is_empty() {
        return source.replacen("Chrome", "ONYX RUST", 1);
    }
    brave_target
        .replace("Brave", "ONYX RUST")
        .replace("Chromu", "ONYX RUST")
        .replace("Chroma", "ONYX RUST")
}

/// كل أزواج إعادة التسمية بلا إسقاط (WSFR-01):
/// (اللغة، نص المصدر، الهدف بهويتنا) لكل لغة من
/// الـ68 في الاتجاهين = 136 زوجًا. قبل هذا الإصلاح
/// كانت الخريطة مصدرًا←هدفًا واحدًا فحسم تعارض
/// «Add/Remove to/from Chrome» (مصدر إنجليزي في 21
/// لغة) بـen_US وأسقط 17 هدفًا مترجمًا في كل اتجاه
/// من خريطة JS (بقيت في الجدول وحده)؛ وعبارة
/// «الأوسع لا الأضيق» لم تكن دقيقة. الآن كل هدف
/// مترجم موجود في الخريطة وقابل للوصول بحسم
/// اللغة ([`webstore_relabel_lookup`]).
pub fn webstore_relabel_pairs() -> Vec<(&'static str, &'static str, String)> {
    let mut pairs = Vec::with_capacity(WEBSTORE_LOCALES.len() * 2);
    for (loc, add_src, add_dst, rm_src, rm_dst) in WEBSTORE_LOCALES {
        pairs.push((*loc, *add_src, webstore_relabel_target(add_src, add_dst)));
        pairs.push((*loc, *rm_src, webstore_relabel_target(rm_src, rm_dst)));
    }
    pairs
}

/// مرشحات لغة من تلميح (`af`، `pt-BR`، `zh-Hans-CN`،
/// `es-419`…) بصيغة أكواد `_locales` (`pt_BR`…):
/// الصيغة الكاملة المطبعة ثم اللغة الأساسية، مع
/// مقابلات Chromium المعروفة (tl→fil، nb/nn→no،
/// iw→he، Hans→zh_CN، Hant→zh_TW، en→en_US و
/// pt→pt_BR وes→es وsr→sr عند غياب المنطقة).
/// مرآة منطق JS المولّد حرفيًا في الترتيب.
fn webstore_locale_candidates(hint: &str) -> Vec<String> {
    let parts: Vec<&str> = hint.split(['-', '_']).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let lang = parts[0].to_ascii_lowercase();
    let lang = match lang.as_str() {
        "tl" => "fil".to_string(),
        "nb" | "nn" => "no".to_string(),
        "iw" => "he".to_string(),
        other => other.to_string(),
    };
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: String| {
        if !out.contains(&v) {
            out.push(v);
        }
    };
    if lang == "zh" {
        if parts.iter().any(|p| p.eq_ignore_ascii_case("hant")) {
            push("zh_TW".to_string());
        } else if parts.iter().any(|p| p.eq_ignore_ascii_case("hans")) {
            push("zh_CN".to_string());
        }
    }
    if parts.len() > 1 {
        let second = parts[1];
        let norm_second = if second.len() == 4 {
            // كتابة (Latn): أول حرف كبير والباقي صغير.
            let mut c = second.to_ascii_lowercase();
            c.replace_range(..1, &second[..1].to_ascii_uppercase());
            c
        } else {
            second.to_ascii_uppercase()
        };
        push(format!("{lang}_{norm_second}"));
    }
    push(lang.clone());
    match lang.as_str() {
        "en" => push("en_US".to_string()),
        "pt" => push("pt_BR".to_string()),
        _ => {}
    }
    out
}

/// حسم هدف زر من نصه وتلميح لغة (WSFR-01)، بترتيب
/// معلن: (1) زوج لغة التلميح نفسها إن طابق المصدر
/// — به يصل كل هدف مترجم من الـ17+17 المتعارضة
/// حين تعلن الصفحة لغتها؛ (2) مصدر فريد الهدف في
/// كل اللغات (نص فرنسي/عربي مثلًا)؛ (3) en_US
/// (default_locale الأصل) للمصدر الإنجليزي
/// المتعارض بلا تلميح أو بتلميح لا يطابق. لا هدف
/// يُسقط من الخريطة، لكن بلا إشارة لغة لا يمكن
/// معرفة أي ترجمة قصدها الزر الإنجليزي النص —
/// هذا حد الحسم لا إسقاط. انحراف معلن عن الأصل في
/// الاتجاهين: الأصل يختار بلغة واجهة المتصفح
/// وحدها (`chrome.i18n`) فلا يعيد تسمية زر بلغة
/// أخرى؛ عندنا إشارة لغة الصفحة أولًا ثم نص الزر
/// نفسه، فقد نعيد تسمية ما لا يفعله الأصل (متجر
/// فرنسي بواجهة إنجليزية) وقد نختار هدف لغة
/// الصفحة حيث يختار الأصل هدف لغة الواجهة. ليست
/// «الأوسع لا الأضيق»؛ هي مطابقة نص+لغة صفحة.
pub fn webstore_relabel_lookup(lang_hint: Option<&str>, text: &str) -> Option<String> {
    let pairs = webstore_relabel_pairs();
    if let Some(hint) = lang_hint {
        for cand in webstore_locale_candidates(hint) {
            for (loc, src, dst) in &pairs {
                if *loc == cand && *src == text {
                    return Some(dst.clone());
                }
            }
        }
    }
    let mut unique: Option<&String> = None;
    for (_, src, dst) in &pairs {
        if *src == text {
            match unique {
                None => unique = Some(dst),
                Some(prev) if prev != dst => {
                    unique = None;
                    break;
                }
                _ => {}
            }
        }
    }
    if let Some(dst) = unique {
        return Some(dst.clone());
    }
    pairs
        .iter()
        .find(|(loc, src, _)| *loc == "en_US" && *src == text)
        .map(|(_, _, dst)| dst.clone())
}

/// JS إعادة تسمية زرّي المتجر لهويتنا، على نمط
/// `webstore.ts` في brave-core في المحددات
/// والمراقبة والمطابقة الكاملة، وبنصوص لغاته الـ68
/// كلها بلا إسقاط (WSFR-01: ثلاثيات لغة/مصدر/هدف
/// 136، والحسم بلغة الصفحة المعلنة
/// `document.documentElement.lang` ثم لغة المتصفح
/// ثم المصدر الفريد ثم en_US — انظر
/// [`webstore_relabel_lookup`] لحدود الانحراف عن
/// اختيار الأصل بلغة الواجهة). fallback الأصل
/// (`getLocale(...) || text.replace(...)`) يعيش في
/// التوليد وحده ([`webstore_relabel_target`]:
/// هدف فارغ يُملأ قبل وصوله JS)، وفرع JS الميت
/// `dst || ...` حُذف بصدق (WSFR-08) فلا ادعاء
/// مسار حي لا يمر به أي هدف حالي.
///
/// تحصين العالم الرئيسي (WSFR-05/WSGR-03): الحقن
/// لا يعتمد على الحارس إطلاقًا — لا قراءة له ولا
/// عودة مبكرة بسببه، فزرع أي قيمة قبل الحقن
/// (true بنفس صفات حارسنا، أو false، أو accessor
/// غير قابل للتهيئة) لا يمنع المراقب، وعبث
/// `Object.getOwnPropertyDescriptor` لا يقتل
/// السكربت (قبض واصف textContent محصور بـtry
/// وبديله الخاصية المباشرة). تعريف الحارس محاولة
/// بصمة فقط داخل try؛ فشله لا يوقف شيئًا. ثمن
/// التصميم: كل حقنة تركّب مراقبًا (عارض + بدء/
/// نهاية تحميل المدير) فازدواج المراقبين محدود
/// بعدد حقنات المضيف للمستند نفسه، وإعادة
/// التسمية idempotent فلا يكسر النص ولا حلقة
/// (لا كتابة إلا عند اختلاف النص). والـintrinsics
/// التي يستعملها relabel تُقبض عند الحقن — العارض
/// يحقن عند إنشاء السياق قبل سكربتات الصفحة —
/// فعبث الصفحة بالـprototypes بعدها لا يوقفها.
/// WSHR-02: كل قبض وكل استعمال داخل try، والمراقب
/// يُركَّب قبل أول relabel ودائمًا ولو رمت: كسر
/// querySelectorAll أو navigator.language أو
/// documentElement.lang قبل أول حقن (مسار مدير
/// متأخر إن فات العارض) لا يقتل السكربت بعد اليوم.
/// بدائل آمنة مقبوضة: مشي DOM يدوي (childNodes/
/// tagName/className/getAttribute) ثم
/// getElementsByTagName عند رمي/فراغ querySelectorAll،
/// وتلميح لغة محمي لكل مصدر وحده، وواصف textContent
/// مُتحقق منه بعنصر اختبار وبقراءة بعد الكتابة
/// (واصف مزوّر لا يبقي النص)، وتصويت setInterval
/// مقيد (240×500ms) عند كسر MutationObserver.
/// WSIR-01: لا اعتماد على Array.prototype.push ولا
/// Symbol.iterator (لا for-of ولا spread ولا تفكيك)
/// ولا Function.prototype.call ولا نماذج String:
/// حلقات فهرسية وإضافة بفهرس الطول ونداء مقبوضات
/// عبر Reflect.apply المقبوض ثم إسناد منهجي مؤقت
/// ثم مباشر، ومعالجة نص يدوية ASCII؛ فكسر أي منها
/// وحده قبل أول حقن لا يقتل إعادة التسمية ولا الزر
/// المتأخر (مجس Node عدائي بنفس realm وحي CEF).
/// WSIR-02: نتائج querySelectorAll تُصفّى
/// بالمطابقة أو نص مصدر معروف على div/span،
/// فقائمة قمامة غير فارغة لا تمنع البدائل.
/// WSJR-01: قمامة تحمل div نصه معروف خارج زر
/// كانت تمر التصفية فتحجب المشي، والمشي نفسه
/// كان يعيد تسمية div وصف ليس زرًا. الآن كل
/// المسارات (querySelectorAll والمشي
/// وgetElementsByTagName) تُدمج دائمًا بلا حجب،
/// وكل نتيجة تُصفّى لعنصر زر حقيقي: مطابقة
/// محدد الأصل حرفيًا (div بفئة الملصق، أو span
/// داخل button بـjsname)، وبديل النص المعروف
/// محصور في div ورقي داخل button (أو span داخل
/// button) أو عند ثبوت كسر آلية class/jsname
/// بمجس عنصر اختبار — فوصف معروف النص خارج زر
/// لا يُلمس ما دامت الآلية سليمة. WSJR-02: حد
/// التصويت عدّاد داخلي يوقف النداء نفسه بعد
/// 240 ولو كُسر clearInterval، لا مسح مؤقت وحده.
/// WSKR-01: مطابقة المحدد حرفية الأصل: فئة div
/// مفصولة بأي مسافة بيضاء HTML (تاب/سطر جديد/
/// إرجاع/تغذية نموذج) تطابق، وspan[jsname]
/// سليل button لأي عمق (`button span` لا ابن
/// مباشر) يطابق، وrole=button لا يكفي للspan
/// كما الأصل. WSKR-02: حكم صحة class/jsname
/// يُعاد مجسه عند كل relabel (تخزين داخل المرور
/// وحده) فكسر الآلية بعد أول مجس سليم يُكتشف
/// في المرور التالي لا يبقى مخزنًا للأبد.
/// الباقي حد عالم رئيسي معلن بدقة: كسر كل مسارات
/// الوصول لDOM معًا قبل أول حقن (querySelectorAll
/// والمشي وgetElementsByTagName) أو كسر
/// MutationObserver وsetInterval معًا فلا زر متأخر،
/// أو كسر Reflect.apply والإسناد المنهجي وكل نداء
/// مقبوض معًا، أو استبدال Document/Element/Node
/// نفسها بما لا يحمل النماذج، وبصمة الحارس
/// المرئية، وملك الصفحة لDOMها (حذف الزر/قتال
/// النص/إخفاؤه) — العالم المعزول في الأصل لا يعرف
/// شيئًا من هذا، وCEF 158 بلا API عالم معزول في
/// هيدرزنا.
pub fn webstore_relabel_js() -> &'static str {
    static JS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    JS.get_or_init(|| {
        let mut map = String::new();
        for (loc, src, dst) in webstore_relabel_pairs() {
            map.push_str(&format!(
                "    [{}, {}, {}],\n",
                js_str(loc),
                js_str(src),
                js_str(&dst)
            ));
        }
        format!(
            r#"
(() => {{
  const cap = (f) => {{ try {{ return f(); }} catch (e) {{ return null; }} }};
  // WSGR-03: لا اعتماد على الحارس: زرع true بنفس
  // صفاته قبل الحقن لا يمنع المراقب. التعريف محاولة
  // بصمة فقط داخل قبض محمي؛ فشله لا يوقف شيئًا.
  cap(() => Object.defineProperty(window, '__onyxWebstoreRelabel', {{
    value: true, writable: false, configurable: false
  }}));
  const pairs = [
{map}  ];
  // WSIR-01: لا اعتماد على دفع المصفوفات ولا على
  // مكررها ولا على نداء الدالة عبر النموذج الأولي:
  // كسر أي منها قبل أول حقن كان يقتل إعادة التسمية
  // والزر المتأخر ولو رُكّب المراقب. الحلقات فهرسية،
  // والإضافة بفهرس الطول، ونداء المقبوضات عبر
  // Reflect.apply المقبوض ثم إسناد منهجي مؤقت على
  // الهدف ثم نداء مباشر، وكلها داخل محاولات. معالجة
  // النصوص يدوية ASCII فلا اعتماد على نماذج السلسلة.
  const reflectApply = cap(() => Reflect.apply);
  const queryAll = cap(() => Document.prototype.querySelectorAll);
  const getByTag = cap(() => Document.prototype.getElementsByTagName);
  const createEl = cap(() => Document.prototype.createElement);
  const getAttr = cap(() => Element.prototype.getAttribute);
  const hasAttr = cap(() => Element.prototype.hasAttribute);
  const setAttr = cap(() => Element.prototype.setAttribute);
  const Observer = cap(() => MutationObserver);
  const setInt = cap(() => setInterval);
  const clearInt = cap(() => clearInterval);
  let textDesc = cap(() => Object.getOwnPropertyDescriptor(
    Node.prototype, 'textContent'));
  const invoke = (fn, thisArg, arg, hasArg) => {{
    try {{
      if (reflectApply) {{
        return [true, hasArg
          ? reflectApply(fn, thisArg, [arg])
          : reflectApply(fn, thisArg, [])];
      }}
    }} catch (e) {{}}
    try {{
      if (thisArg && (typeof thisArg === 'object'
          || typeof thisArg === 'function')) {{
        thisArg.__onyxInvoke = fn;
        try {{
          const v = hasArg
            ? thisArg.__onyxInvoke(arg)
            : thisArg.__onyxInvoke();
          try {{ delete thisArg.__onyxInvoke; }} catch (e) {{}}
          return [true, v];
        }} catch (e) {{
          try {{ delete thisArg.__onyxInvoke; }} catch (e2) {{}}
        }}
      }}
    }} catch (e) {{}}
    try {{
      return [true, hasArg ? fn(arg) : fn()];
    }} catch (e) {{ return [false, null]; }}
  }};
  const getText = (el) => {{
    try {{
      if (textDesc && textDesc.get) {{
        const r = invoke(textDesc.get, el, null, false);
        if (r[0] && typeof r[1] === 'string') return r[1];
      }}
    }} catch (e) {{}}
    try {{ return el.textContent || ''; }} catch (e) {{ return ''; }}
  }};
  const setText = (el, v) => {{
    try {{
      if (textDesc && textDesc.set) {{
        const r = invoke(textDesc.set, el, v, true);
        if (r[0] && getText(el) === v) return;
      }}
    }} catch (e) {{}}
    try {{ el.textContent = v; }} catch (e) {{}}
  }};
  // واصف مزوّر من getOwnPropertyDescriptor معبث به:
  // يُتحقق بعنصر اختبار، والفاشل يُرمى للمباشرة.
  if (textDesc && createEl) {{
    const okDesc = cap(() => {{
      const made = invoke(createEl, document, 'span', true);
      if (!made[0] || !made[1]) return false;
      const el = made[1];
      el.textContent = 'x';
      if (!textDesc.get || getText(el) !== 'x') return false;
      if (!textDesc.set) return false;
      setText(el, 'y');
      return el.textContent === 'y';
    }});
    if (!okDesc) textDesc = null;
  }}
  const UPPER = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const LOWER = 'abcdefghijklmnopqrstuvwxyz';
  const mapAscii = (s, from, to) => {{
    let out = '';
    for (let i = 0; i < s.length; i++) {{
      let ch = s[i];
      for (let j = 0; j < from.length; j++) {{
        if (ch === from[j]) {{ ch = to[j]; break; }}
      }}
      out += ch;
    }}
    return out;
  }};
  const lowerAscii = (s) => mapAscii(s, UPPER, LOWER);
  const upperAscii = (s) => mapAscii(s, LOWER, UPPER);
  const candidates = (hint) => {{
    if (!hint || typeof hint !== 'string') return [];
    const parts = [];
    let cur = '';
    for (let i = 0; i < hint.length; i++) {{
      const ch = hint[i];
      if (ch === '-' || ch === '_') {{
        if (cur) parts[parts.length] = cur;
        cur = '';
      }} else cur += ch;
    }}
    if (cur) parts[parts.length] = cur;
    if (!parts.length) return [];
    let lang = lowerAscii(parts[0]);
    if (lang === 'tl') lang = 'fil';
    else if (lang === 'nb' || lang === 'nn') lang = 'no';
    else if (lang === 'iw') lang = 'he';
    const out = [];
    const add = (v) => {{
      for (let i = 0; i < out.length; i++) if (out[i] === v) return;
      out[out.length] = v;
    }};
    if (lang === 'zh') {{
      let hant = false;
      let hans = false;
      for (let i = 0; i < parts.length; i++) {{
        const lower = lowerAscii(parts[i]);
        if (lower === 'hant') hant = true;
        if (lower === 'hans') hans = true;
      }}
      if (hant) add('zh_TW');
      else if (hans) add('zh_CN');
    }}
    if (parts.length > 1) {{
      const second = parts[1];
      let norm = '';
      if (second.length === 4) {{
        norm = upperAscii(second[0]);
        for (let i = 1; i < second.length; i++) {{
          norm += lowerAscii(second[i]);
        }}
      }} else norm = upperAscii(second);
      if (norm) add(lang + '_' + norm);
    }}
    add(lang);
    if (lang === 'en') add('en_US');
    else if (lang === 'pt') add('pt_BR');
    return out;
  }};
  const lookup = (text) => {{
    // كل تلميح محمي وحده: getter رامٍ في
    // documentElement.lang أو navigator.language
    // لا يقتل البحث ولا السكربت (WSHR-02).
    const hints = [
      cap(() => document.documentElement.lang),
      cap(() => navigator.language),
    ];
    for (let h = 0; h < hints.length; h++) {{
      const cands = candidates(hints[h]);
      for (let c = 0; c < cands.length; c++) {{
        for (let i = 0; i < pairs.length; i++) {{
          if (pairs[i][0] === cands[c] && pairs[i][1] === text) {{
            return pairs[i][2];
          }}
        }}
      }}
    }}
    let unique = null;
    for (let i = 0; i < pairs.length; i++) {{
      if (pairs[i][1] === text) {{
        if (unique === null) unique = pairs[i][2];
        else if (unique !== pairs[i][2]) {{ unique = null; break; }}
      }}
    }}
    if (unique !== null) return unique;
    for (let i = 0; i < pairs.length; i++) {{
      if (pairs[i][0] === 'en_US' && pairs[i][1] === text) {{
        return pairs[i][2];
      }}
    }}
    return null;
  }};
  const knownText = (text) => {{
    if (!text) return false;
    for (let i = 0; i < pairs.length; i++) {{
      if (pairs[i][1] === text) return true;
    }}
    return false;
  }};
  const attrValue = (el, name) => {{
    try {{
      if (getAttr) {{
        const r = invoke(getAttr, el, name, true);
        if (r[0] && typeof r[1] === 'string') return r[1];
        if (r[0] && r[1] === null) return null;
      }}
    }} catch (e) {{}}
    try {{
      const v = el.getAttribute(name);
      if (typeof v === 'string') return v;
    }} catch (e) {{}}
    try {{
      const attrs = el.attributes;
      if (attrs && typeof attrs.length === 'number') {{
        for (let i = 0; i < attrs.length && i < 256; i++) {{
          if (attrs[i] && attrs[i].name === name) {{
            return attrs[i].value;
          }}
        }}
      }}
    }} catch (e) {{}}
    return null;
  }};
  const hasJsname = (el) => {{
    try {{
      if (hasAttr) {{
        const r = invoke(hasAttr, el, 'jsname', true);
        if (r[0] && r[1] === true) return true;
      }}
    }} catch (e) {{}}
    return attrValue(el, 'jsname') !== null;
  }};
  const tagOf = (el) => {{
    try {{
      const tag = el.tagName || el.nodeName;
      if (typeof tag === 'string') return upperAscii(tag);
    }} catch (e) {{}}
    return '';
  }};
  // WSJR-01: بديل النص المعروف لا يُفتح إلا لعنصر
  // زر حقيقي أو عند ثبوت كسر آلية الفئة/jsname
  // بمجس عنصر اختبار؛ فوصف معروف النص خارج زر
  // لا يُعاد تسميته ما دامت الآلية سليمة، وقمامة
  // querySelectorAll به لا تحجب المشي (دمج أدناه).
  // WSKR-02: حكم الصحة لا يُخزَّن عبر relabel:
  // يُصفَّر عند كل relabel فيُعاد مجسه، فكسر
  // الآلية بعد أول مجس سليم يُكتشف في المرور
  // التالي؛ التخزين داخل المرور الواحد وحده
  // يحد الكلفة بعنصر اختبار واحد لكل آلية/مرور.
  let classHealth = null;
  const classMechanismHealthy = () => {{
    if (classHealth !== null) return classHealth;
    classHealth = false;
    try {{
      if (createEl) {{
        const made = invoke(createEl, document, 'div', true);
        if (made[0] && made[1]) {{
          const el = made[1];
          try {{ el.className = 'webstore-test-button-label'; }}
          catch (e) {{}}
          let cls = '';
          try {{
            if (typeof el.className === 'string') cls = el.className;
          }} catch (e) {{}}
          classHealth = cls === 'webstore-test-button-label'
            || attrValue(el, 'class')
              === 'webstore-test-button-label';
        }}
      }}
    }} catch (e) {{ classHealth = false; }}
    return classHealth;
  }};
  let jsnameHealth = null;
  const jsnameMechanismHealthy = () => {{
    if (jsnameHealth !== null) return jsnameHealth;
    jsnameHealth = false;
    try {{
      if (createEl && setAttr) {{
        const made = invoke(createEl, document, 'span', true);
        if (made[0] && made[1]) {{
          const el = made[1];
          // setAttribute بوسيطين: إسناد منهجي مؤقت
          // أو مباشر، لا Reflect بوسيط واحد.
          let set = false;
          try {{
            el.__onyxSetAttr = setAttr;
            el.__onyxSetAttr('jsname', 'onyx-probe');
            try {{ delete el.__onyxSetAttr; }} catch (e) {{}}
            set = true;
          }} catch (e) {{
            try {{ delete el.__onyxSetAttr; }} catch (e2) {{}}
          }}
          if (!set) {{
            try {{ setAttr('jsname', 'onyx-probe'); }}
            catch (e) {{}}
          }}
          jsnameHealth = hasJsname(el);
        }}
      }}
    }} catch (e) {{ jsnameHealth = false; }}
    return jsnameHealth;
  }};
  // WSKRR-03: محدد الأصل `button span` سليل بلا
  // حد عمق، فالصعود هنا بلا حد عمق فعلي (كان
  // يقف عند 12 سلفًا فعمق 12+ div يبقى Chrome).
  // DOM الحقيقي لا دوري؛ كشف الدورة بقائمة
  // أسلاف مرئية ينهي سلسلة parent مزورة دائرية
  // بلا حلقة لا نهائية، وrole=button وحده لا
  // يكفي للspan (roleOk=false) كما الأصل.
  const inButton = (el, roleOk) => {{
    let node = null;
    try {{ node = el.parentNode || el.parentElement; }}
    catch (e) {{}}
    const seen = [];
    while (node) {{
      for (let i = 0; i < seen.length; i++) {{
        if (seen[i] === node) return false;
      }}
      seen[seen.length] = node;
      if (tagOf(node) === 'BUTTON') return true;
      if (roleOk) {{
        try {{
          if (attrValue(node, 'role') === 'button') return true;
        }} catch (e) {{}}
      }}
      try {{ node = node.parentNode || node.parentElement; }}
      catch (e) {{ return false; }}
    }}
    return false;
  }};
  // WSKR-01: قائمة class تفصلها أي مسافة بيضاء
  // HTML (مسافة/تاب/سطر جديد/إرجاع/تغذية نموذج)
  // كما محدد الأصل، لا مسافة وحدها؛ مسح يدوي
  // فلا اعتماد على نماذج String.
  const hasClassToken = (cls, token) => {{
    let cur = '';
    for (let i = 0; i <= cls.length; i++) {{
      const ch = i < cls.length ? cls[i] : ' ';
      if (ch === ' ' || ch === '\t' || ch === '\n'
          || ch === '\r' || ch === '\f') {{
        if (cur === token) return true;
        cur = '';
      }} else cur += ch;
    }}
    return false;
  }};
  const matches = (el) => {{
    try {{
      if (!el || typeof el !== 'object') return false;
      const tag = tagOf(el);
      if (tag === 'DIV') {{
        let cls = '';
        try {{
          if (typeof el.className === 'string') cls = el.className;
        }} catch (e) {{}}
        if (!cls) cls = attrValue(el, 'class') || '';
        if (hasClassToken(cls,
            'webstore-test-button-label')) return true;
        // WSJR-01 بديل أخير محصور: div ورقي نصه
        // مصدر معروف حرفيًا وداخل زر فعلي، أو آلية
        // الفئة مثبتة الكسر بمجس الاختبار فلا سبيل
        // لتمييز الملصق من الوصف إلا بالنص.
        const kids = cap(() => el.childNodes);
        const leaf = !kids || typeof kids.length !== 'number'
          || kids.length <= 1;
        return leaf && knownText(getText(el))
          && (inButton(el, true) || !classMechanismHealthy());
      }}
      if (tag === 'SPAN') {{
        // WSKR-01: محدد الأصل `button span[jsname]`
        // سليل لا ابن مباشر: span داخل div داخل
        // button يطابق؛ role=button لا يكفي هنا
        // كما الأصل حرفيًا.
        if (!inButton(el, false)) return false;
        if (hasJsname(el)) return getText(el) !== '';
        // WSJR-01: span داخل زر بلا jsname لا يُلمس
        // ما دامت آلية jsname سليمة (محدد الأصل)؛
        // البديل عند كسرها وحدها وبنص معروف حرفيًا.
        return knownText(getText(el))
          && !jsnameMechanismHealthy();
      }}
    }} catch (e) {{}}
    return false;
  }};
  // WSJR-01: نتائج كل مسار غير موثوقة وحدها:
  // تُصفّى لعناصر زر حقيقية بمطابقة matches،
  // وتُدمج المسارات كلها دائمًا فلا تحجب قمامة
  // querySelectorAll (ولو حملت نصًا معروفًا أو
  // زرًا واحدًا من اثنين) بديل المشي أبدًا.
  const collectInto = (out, list) => {{
    try {{
      if (!list || typeof list.length !== 'number'
          || !(list.length >= 0)) return;
      const n = list.length > 8000 ? 8000 : list.length;
      for (let i = 0; i < n; i++) {{
        const el = list[i];
        try {{
          if (!matches(el)) continue;
          let dup = false;
          for (let j = 0; j < out.length; j++) {{
            if (out[j] === el) {{ dup = true; break; }}
          }}
          if (!dup) out[out.length] = el;
        }} catch (e) {{}}
      }}
    }} catch (e) {{}}
  }};
  const walkInto = (out) => {{
    const root = cap(() => document.documentElement)
      || cap(() => document.body);
    if (!root) return;
    const stack = [root];
    let seen = 0;
    while (stack.length && seen < 8000) {{
      const el = stack[stack.length - 1];
      stack.length = stack.length - 1;
      seen++;
      try {{
        if (matches(el)) {{
          let dup = false;
          for (let j = 0; j < out.length; j++) {{
            if (out[j] === el) {{ dup = true; break; }}
          }}
          if (!dup) out[out.length] = el;
        }}
        const kids = el.childNodes;
        if (kids && typeof kids.length === 'number') {{
          for (let i = kids.length - 1; i >= 0; i--) {{
            if (kids[i]) stack[stack.length] = kids[i];
          }}
        }}
      }} catch (e) {{}}
    }}
  }};
  const relabel = () => {{
    try {{
      // WSKR-02: إعادة مجس صحة class/jsname في
      // كل مرور (انظر تعليق classHealth أعلاه).
      classHealth = null;
      jsnameHealth = null;
      const els = [];
      try {{
        if (queryAll) {{
          const r = invoke(queryAll, document,
            'div.webstore-test-button-label,'
            + 'button span[jsname]:not(:empty)', true);
          if (r[0]) collectInto(els, r[1]);
        }}
      }} catch (e) {{}}
      try {{ walkInto(els); }} catch (e) {{}}
      try {{
        if (getByTag) {{
          const tags = ['span', 'div'];
          for (let t = 0; t < tags.length; t++) {{
            const r = invoke(getByTag, document, tags[t], true);
            if (r[0]) collectInto(els, r[1]);
          }}
        }}
      }} catch (e) {{}}
      for (let i = 0; i < els.length; i++) {{
        try {{
          const text = getText(els[i]) || '';
          const dst = lookup(text);
          if (dst && dst !== text) setText(els[i], dst);
        }} catch (e) {{}}
      }}
    }} catch (e) {{}}
  }};
  // المراقب أولًا ودائمًا: relabel رامية لا تمنعه،
  // وكسر MutationObserver يحوّل لتصويت مقيد.
  let observed = false;
  try {{
    if (Observer) {{
      const observer = new Observer(relabel);
      try {{
        observer.observe(document, {{
          attributes: true, childList: true, subtree: true
        }});
      }} catch (e) {{
        observer.observe(document.documentElement, {{
          attributes: true, childList: true, subtree: true
        }});
      }}
      observed = true;
    }}
  }} catch (e) {{ observed = false; }}
  if (!observed) {{
    try {{
      if (setInt) {{
        let polls = 0;
        const id = setInt(() => {{
          // WSJR-02: الحد عدّاد داخلي يوقف النداء
          // نفسه؛ كسر clearInterval (رمي/لا عمل)
          // لا يجعل التصويت بلا حد بعد اليوم.
          polls++;
          if (polls > 240) return;
          relabel();
          if (polls >= 240 && clearInt) {{
            try {{ clearInt(id); }} catch (e) {{}}
          }}
        }}, 500);
      }}
    }} catch (e) {{}}
  }}
  try {{ relabel(); }} catch (e) {{}}
}})();
"#
        )
    })
}

/// سلسلة JS آمنة: JSON escaping يكفي لسلاسل نصية
/// (اقتباس/شرطة عكسية/تحكم)، والنصوص غير ASCII
/// تبقى UTF-8 كما في ملفات اللغة.
fn js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// معرّف إضافة صالح: 32 حرفًا a-p كما Chromium.
pub fn is_extension_id(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| ('a'..='p').contains(&c))
}

/// استخراج معرّف الإضافة من رابط متجر Google أو معرّف
/// عارٍ. يقبل chromewebstore.google.com/detail/.../<id>
/// وchrome.google.com/webstore/detail/.../<id>.
pub fn parse_store_id(input: &str) -> Option<String> {
    let t = input.trim();
    if is_extension_id(t) {
        return Some(t.to_string());
    }
    // آخر مقطع مسار قبل ? أو # هو المعرّف في روابط المتجر.
    let path = t.split(['?', '#']).next().unwrap_or("");
    let last = path.rsplit('/').next().unwrap_or("");
    if is_extension_id(last)
        && (t.contains("chromewebstore.google.com") || t.contains("chrome.google.com/webstore"))
    {
        return Some(last.to_string());
    }
    None
}

/// رابط تنزيل CRX الرسمي من Google لهذا المعرّف (نفس
/// نقطة update2 التي تستعملها متصفحات Chromium).
pub fn crx_download_url(id: &str) -> String {
    format!(
        "https://clients2.google.com/service/update2/crx?response=redirect\
         &prodversion=131.0.0.0&acceptformat=crx2,crx3\
         &x=id%3D{id}%26installsource%3Dondemand%26uc"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrxPackage {
    /// معرّف من ترويسة CRX3 الموقعة (crx_id) إن وُجد.
    pub signed_id: Option<String>,
    /// إزاحة بداية ZIP داخل الملف.
    pub zip_offset: usize,
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v: u64 = 0;
    let mut shift = 0;
    loop {
        let b = *buf.get(*pos)?;
        *pos += 1;
        v |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

/// حقول protobuf مضمّنة (wire type 2) برقم حقل معين.
fn proto_fields(buf: &[u8], want: u64) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some(tag) = read_varint(buf, &mut pos) else {
            break;
        };
        let (field, wire) = (tag >> 3, tag & 7);
        match wire {
            0 => {
                if read_varint(buf, &mut pos).is_none() {
                    break;
                }
            }
            2 => {
                let Some(len) = read_varint(buf, &mut pos) else {
                    break;
                };
                let len = len as usize;
                let Some(end) = pos.checked_add(len).filter(|e| *e <= buf.len()) else {
                    break;
                };
                if field == want {
                    out.push(&buf[pos..end]);
                }
                pos = end;
            }
            5 => pos += 4,
            1 => pos += 8,
            _ => break,
        }
        if pos > buf.len() {
            break;
        }
    }
    out
}

/// تحليل ترويسة CRX2/CRX3 أو ZIP عارٍ.
pub fn parse_crx(bytes: &[u8]) -> Result<CrxPackage, String> {
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(CrxPackage {
            signed_id: None,
            zip_offset: 0,
        });
    }
    if !bytes.starts_with(b"Cr24") || bytes.len() < 12 {
        return Err("ليس ملف CRX ولا ZIP صالحًا".into());
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    match version {
        2 => {
            // pubkey len + signature len ثم ZIP.
            if bytes.len() < 16 {
                return Err("ترويسة CRX2 مقطوعة".into());
            }
            let pk = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
            let sig = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let off = 16usize
                .checked_add(pk)
                .and_then(|o| o.checked_add(sig))
                .filter(|o| *o <= bytes.len())
                .ok_or("ترويسة CRX2 تالفة")?;
            Ok(CrxPackage {
                signed_id: None,
                zip_offset: off,
            })
        }
        3 => {
            let hlen = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
            let end = 12usize
                .checked_add(hlen)
                .filter(|e| *e <= bytes.len())
                .ok_or("ترويسة CRX3 تالفة")?;
            let header = &bytes[12..end];
            // CrxFileHeader.signed_header_data = حقل 10000؛
            // SignedData.crx_id = حقل 1 (16 بايت -> a-p).
            let signed_id = proto_fields(header, 10000)
                .first()
                .and_then(|sd| proto_fields(sd, 1).into_iter().next())
                .filter(|id| id.len() == 16)
                .map(|id| {
                    id.iter()
                        .flat_map(|b| [b'a' + (b >> 4), b'a' + (b & 0xf)])
                        .map(|c| c as char)
                        .collect::<String>()
                });
            Ok(CrxPackage {
                signed_id,
                zip_offset: end,
            })
        }
        v => Err(format!("إصدار CRX غير مدعوم: {v}")),
    }
}

#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub compressed_size: usize,
    pub uncompressed_size: usize,
    pub local_offset: usize,
}

const MAX_ENTRIES: usize = 10_000;
const MAX_TOTAL_UNCOMPRESSED: usize = 512 * 1024 * 1024;
const MAX_ENTRY_UNCOMPRESSED: usize = 256 * 1024 * 1024;

/// قراءة الدليل المركزي ZIP (بلا ZIP64؛ حزم المتجر
/// المعتادة دونه، والرفض صريح إن ظهر).
pub fn zip_entries(zip: &[u8]) -> Result<Vec<ZipEntry>, String> {
    // EOCD: آخر 64KiB بحثًا عن توقيع PK\x05\x06.
    let start = zip.len().saturating_sub(65_557);
    let mut eocd = None;
    for i in (start..zip.len().saturating_sub(21)).rev() {
        if &zip[i..i + 4] == b"PK\x05\x06" {
            eocd = Some(i);
            break;
        }
    }
    let eocd = eocd.ok_or("ZIP بلا دليل مركزي")?;
    let count = u16::from_le_bytes(zip[eocd + 10..eocd + 12].try_into().unwrap()) as usize;
    if count > MAX_ENTRIES {
        return Err("حزمة بعدد ملفات مفرط".into());
    }
    let cd_size = u32::from_le_bytes(zip[eocd + 12..eocd + 16].try_into().unwrap()) as usize;
    let cd_off = u32::from_le_bytes(zip[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    if cd_off.checked_add(cd_size).is_none_or(|e| e > zip.len()) {
        return Err("دليل ZIP المركزي خارج الملف".into());
    }
    let mut entries = Vec::new();
    let mut pos = cd_off;
    let mut total = 0usize;
    for _ in 0..count {
        if pos + 46 > zip.len() || &zip[pos..pos + 4] != b"PK\x01\x02" {
            return Err("دليل ZIP المركزي تالف".into());
        }
        let method = u16::from_le_bytes(zip[pos + 10..pos + 12].try_into().unwrap());
        let csize = u32::from_le_bytes(zip[pos + 20..pos + 24].try_into().unwrap()) as usize;
        let usize_ = u32::from_le_bytes(zip[pos + 24..pos + 28].try_into().unwrap()) as usize;
        let nlen = u16::from_le_bytes(zip[pos + 28..pos + 30].try_into().unwrap()) as usize;
        let elen = u16::from_le_bytes(zip[pos + 30..pos + 32].try_into().unwrap()) as usize;
        let clen = u16::from_le_bytes(zip[pos + 32..pos + 34].try_into().unwrap()) as usize;
        let loff = u32::from_le_bytes(zip[pos + 42..pos + 46].try_into().unwrap()) as usize;
        if usize_ > MAX_ENTRY_UNCOMPRESSED {
            return Err("ملف داخل الحزمة أكبر من الحد".into());
        }
        total = total.checked_add(usize_).ok_or("حجم حزمة مفرط")?;
        if total > MAX_TOTAL_UNCOMPRESSED {
            return Err("حزمة أكبر من الحد بعد الفك".into());
        }
        let name = String::from_utf8_lossy(&zip[pos + 46..pos + 46 + nlen]).into_owned();
        entries.push(ZipEntry {
            name,
            method,
            compressed_size: csize,
            uncompressed_size: usize_,
            local_offset: loff,
        });
        pos += 46 + nlen + elen + clen;
    }
    Ok(entries)
}

/// فك مدخل واحد (stored أو deflate) مع تحقق الحجم.
pub fn zip_read(zip: &[u8], e: &ZipEntry) -> Result<Vec<u8>, String> {
    let p = e.local_offset;
    if p + 30 > zip.len() || &zip[p..p + 4] != b"PK\x03\x04" {
        return Err(format!("مدخل ZIP تالف: {}", e.name));
    }
    let nlen = u16::from_le_bytes(zip[p + 26..p + 28].try_into().unwrap()) as usize;
    let elen = u16::from_le_bytes(zip[p + 28..p + 30].try_into().unwrap()) as usize;
    let data_start = p + 30 + nlen + elen;
    let data_end = data_start
        .checked_add(e.compressed_size)
        .filter(|end| *end <= zip.len())
        .ok_or("بيانات ZIP مقطوعة")?;
    let raw = &zip[data_start..data_end];
    let out = match e.method {
        0 => raw.to_vec(),
        8 => {
            let mut dec = flate2::read::DeflateDecoder::new(raw);
            let mut buf = Vec::with_capacity(e.uncompressed_size);
            dec.by_ref()
                .take((e.uncompressed_size + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(|err| format!("فك {} فشل: {err}", e.name))?;
            buf
        }
        m => return Err(format!("طريقة ضغط ZIP غير مدعومة: {m}")),
    };
    if out.len() != e.uncompressed_size {
        return Err(format!("حجم {} بعد الفك لا يطابق الدليل", e.name));
    }
    Ok(out)
}

/// مسار آمن داخل مجلد التثبيت: لا مطلق ولا `..` ولا
/// محرك أقراص ولا روابط رمزية تُنشأ من الحزمة.
fn safe_join(base: &Path, name: &str) -> Option<PathBuf> {
    let rel = Path::new(name);
    let mut out = base.to_path_buf();
    for c in rel.components() {
        match c {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out == base {
        return None;
    }
    Some(out)
}

/// فك الحزمة كلها إلى مجلد هدف جديد (يُرفض وجوده).
pub fn extract_zip(zip: &[u8], entries: &[ZipEntry], dest: &Path) -> Result<(), String> {
    if dest.exists() {
        return Err("مجلد التثبيت موجود أصلًا".into());
    }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let result = (|| {
        for e in entries {
            if e.name.ends_with('/') {
                continue;
            }
            let target = safe_join(dest, &e.name)
                .ok_or_else(|| format!("مسار خطر داخل الحزمة: {}", e.name))?;
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
            }
            let data = zip_read(zip, e)?;
            std::fs::write(&target, data).map_err(|err| err.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn store_id_and_download_url() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm"; // uBlock Origin
        assert_eq!(parse_store_id(id).as_deref(), Some(id));
        assert_eq!(
            parse_store_id(&format!(
                "https://chromewebstore.google.com/detail/ublock-origin/{id}?hl=ar"
            ))
            .as_deref(),
            Some(id)
        );
        assert_eq!(
            parse_store_id(&format!("https://chrome.google.com/webstore/detail/x/{id}")).as_deref(),
            Some(id)
        );
        assert_eq!(parse_store_id("https://evil.example/detail/x/abc"), None);
        assert_eq!(parse_store_id("not-an-id"), None);
        let url = crx_download_url(id);
        assert!(url.starts_with("https://clients2.google.com/service/update2/crx?"));
        assert!(url.contains(&format!("id%3D{id}")));
    }

    /// بناء ZIP stored بسيط للاختبار.
    pub(crate) fn make_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let offset = zip.len() as u32;
            zip.extend_from_slice(b"PK\x03\x04");
            zip.extend_from_slice(&20u16.to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes()); // flags
            zip.extend_from_slice(&0u16.to_le_bytes()); // stored
            zip.extend_from_slice(&0u16.to_le_bytes()); // time
            zip.extend_from_slice(&0u16.to_le_bytes()); // date
            zip.extend_from_slice(&0u32.to_le_bytes()); // crc (لا نتحققه)
            zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(name.as_bytes());
            zip.extend_from_slice(data);

            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra
            central.extend_from_slice(&0u16.to_le_bytes()); // comment
            central.extend_from_slice(&0u16.to_le_bytes()); // disk
            central.extend_from_slice(&0u16.to_le_bytes()); // int attr
            central.extend_from_slice(&0u32.to_le_bytes()); // ext attr
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_off = zip.len() as u32;
        let cd_size = central.len() as u32;
        zip.extend_from_slice(&central);
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&(files.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(files.len() as u16).to_le_bytes());
        zip.extend_from_slice(&cd_size.to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip
    }

    #[test]
    fn crx3_header_signed_id_and_zip_extract() {
        let zip = make_zip(&[
            (
                "manifest.json",
                br#"{"manifest_version":3,"name":"T","version":"1"}"#,
            ),
            ("js/c.js", b"1;"),
        ]);
        // SignedData{crx_id: 16 بايت} داخل حقل 10000.
        let crx_id: Vec<u8> = (0u8..16).collect();
        let mut signed = vec![0x0a, 16];
        signed.extend_from_slice(&crx_id);
        let mut header = Vec::new();
        // tag 10000 wire2: varint (10000<<3|2)=80002
        let mut tag = 80002u64;
        loop {
            let b = (tag & 0x7f) as u8;
            tag >>= 7;
            if tag == 0 {
                header.push(b);
                break;
            }
            header.push(b | 0x80);
        }
        header.push(signed.len() as u8);
        header.extend_from_slice(&signed);
        let mut crx = Vec::new();
        crx.extend_from_slice(b"Cr24");
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(&zip);

        let pkg = parse_crx(&crx).unwrap();
        assert_eq!(
            pkg.signed_id.as_deref(),
            Some("aaabacadaeafagahaiajakalamanaoap")
        );
        let entries = zip_entries(&crx[pkg.zip_offset..]).unwrap();
        assert_eq!(entries.len(), 2);
        let manifest = entries.iter().find(|e| e.name == "manifest.json").unwrap();
        assert!(
            String::from_utf8(zip_read(&crx[pkg.zip_offset..], manifest).unwrap())
                .unwrap()
                .contains("\"name\":\"T\"")
        );

        let dest = std::env::temp_dir().join(format!("onyx-crx-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);
        extract_zip(&crx[pkg.zip_offset..], &entries, &dest).unwrap();
        assert!(dest.join("manifest.json").exists());
        assert!(dest.join("js/c.js").exists());
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn proto_fields_elided_lifetime_paths() {
        // حقول مختلطة: varint (wire 0) يُتخطى، وحقلان
        // مضمّنان (wire 2) برقمين مختلفين، وحقل 32-bit
        // (wire 5) و64-bit (wire 1) يُتخطيان، فيرجع
        // المطلوب وحده بترتيب ظهوره.
        let buf: &[u8] = &[
            0x08, 0x96, 0x01, // حقل 1 varint = 150
            0x12, 0x03, b'a', b'b', b'c', // حقل 2: "abc"
            0x1d, 1, 2, 3, 4, // حقل 3 wire 5
            0x21, 1, 2, 3, 4, 5, 6, 7, 8, // حقل 4 wire 1
            0x12, 0x02, b'x', b'y', // حقل 2: "xy"
        ];
        assert_eq!(proto_fields(buf, 2), vec![&b"abc"[..], &b"xy"[..]]);
        assert!(proto_fields(buf, 7).is_empty());
        // طول مضمّن يتجاوز الباقي: توقف بلا ذعر ولا
        // حقل جزئي (تحقق أمني على ترويسة CRX3).
        assert!(proto_fields(&[0x0a, 0x10, 1, 2], 1).is_empty());
        // wire type غير معروف يوقف المسح عند ما قبله.
        assert_eq!(
            proto_fields(&[0x0a, 0x01, b'z', 0x0f, 0x0a, 0x01, b'q'], 1),
            vec![&b"z"[..]]
        );
        assert!(proto_fields(&[], 1).is_empty());
    }

    #[test]
    fn zip_central_directory_bounds_is_none_or_paths() {
        // EOCD وحده (22 بايت) بدليل مركزي فارغ ينتهي
        // عند نهاية الملف بالضبط: مقبول، صفر مداخل.
        let mut eocd = Vec::new();
        eocd.extend_from_slice(b"PK\x05\x06");
        eocd.extend_from_slice(&0u16.to_le_bytes()); // قرص
        eocd.extend_from_slice(&0u16.to_le_bytes()); // قرص الدليل
        eocd.extend_from_slice(&0u16.to_le_bytes()); // مداخل القرص
        eocd.extend_from_slice(&0u16.to_le_bytes()); // المداخل كلها
        eocd.extend_from_slice(&22u32.to_le_bytes()); // حجم الدليل
        eocd.extend_from_slice(&0u32.to_le_bytes()); // إزاحة الدليل
        eocd.extend_from_slice(&0u16.to_le_bytes()); // تعليق
        assert_eq!(eocd.len(), 22);
        assert!(zip_entries(&eocd).unwrap().is_empty());
        // بايت واحد بعد النهاية: رفض (فرع is_none_or
        // بقيمة Some أكبر من طول الملف).
        let mut over = eocd.clone();
        over[12..16].copy_from_slice(&23u32.to_le_bytes());
        assert!(zip_entries(&over).is_err());
        // إزاحة وحجم بأقصى u32: المجموع لا يفيض usize
        // هنا لكنه خارج الملف قطعًا فيُرفض، ولو فاض
        // على منصة أضيق ففرع None في is_none_or يرفض
        // أيضًا — لا قبول عند أي فيض.
        let mut huge = eocd;
        huge[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(zip_entries(&huge).is_err());
    }

    #[test]
    fn webstore_relabel_onyx_identity_and_url_scope() {
        assert!(is_webstore_url(
            "https://chromewebstore.google.com/detail/x/cjpalhdlnbpafiamejdnhcphjbkeiagm"
        ));
        assert!(is_webstore_url(
            "https://chrome.google.com/webstore/detail/x/abc"
        ));
        // خارج نطاق manifest الأصل: لا إعادة تسمية.
        for url in [
            "http://chromewebstore.google.com/detail/x/abc",
            "https://chromewebstore.google.com.evil.example/detail/x/abc",
            "https://evilchromewebstore.google.com/detail/x/abc",
            "https://chrome.google.com/other/detail/x/abc",
            "https://chrome.google.com/webstorex/detail/x/abc",
            "https://example.com/webstore/",
            "chrome://extensions/",
            "onyx://extensions",
            "",
        ] {
            assert!(!is_webstore_url(url), "{url}");
        }
        // محددات ومراقبة الأصل، وهويتنا وحدها هدفًا:
        // لا «Add to Brave» ولا استبدال جزئي.
        let js = webstore_relabel_js();
        for needle in [
            "div.webstore-test-button-label",
            "button span[jsname]:not(:empty)",
            "MutationObserver",
            "attributes: true, childList: true, subtree: true",
            r#"["en_US", "Add to Chrome", "Add to ONYX RUST"]"#,
            r#"["en_US", "Remove from Chrome", "Remove from ONYX RUST"]"#,
            "__onyxWebstoreRelabel",
            "writable: false, configurable: false",
            // WSHR-02: قبض محمي وبدائل ومراقب قبل أول
            // relabel وتصويت مقيد عند كسر المراقب.
            "const cap = (f)",
            "cap(() => Document.prototype.querySelectorAll)",
            "cap(() => navigator.language)",
            "cap(() => document.documentElement.lang)",
            "const walkInto = (out)",
            "if (polls > 240) return;",
            "try { relabel(); } catch (e) {}",
        ] {
            assert!(js.contains(needle), "{needle}");
        }
        assert!(
            js.find("new Observer(relabel)").unwrap() < js.find("try { relabel(); }").unwrap(),
            "observer installed before first relabel"
        );
        // WSIR-01/02: لا اعتماد على push/iterator/call
        // ولا نماذج String، وتصفية قمامة qSA موجودة.
        for banned in [
            ".push(",
            ".call(",
            ".pop(",
            "for (const",
            "String.prototype",
            "Symbol.iterator",
        ] {
            assert!(!js.contains(banned), "banned intrinsic {banned}");
        }
        for needle in [
            "cap(() => Reflect.apply)",
            "const collectInto = (out, list)",
            "classMechanismHealthy",
            "jsnameMechanismHealthy",
            // WSKR-01/02: فصل فئات بمسافات HTML،
            // سليل button، وإعادة مجس الصحة كل مرور.
            "const hasClassToken = (cls, token)",
            "inButton(el, false)",
            "classHealth = null;",
            "jsnameHealth = null;",
            "walkInto(els)",
            "knownText(getText(el))",
            "stack.length = stack.length - 1",
        ] {
            assert!(js.contains(needle), "{needle}");
        }
        assert!(!js.contains("Brave"));
    }

    #[test]
    fn webstore_url_domain_edges_wsrr09() {
        // أشكال شرعية (WSRR-09): عارٍ، عارٍ باستعلام/
        // جزء، منفذ صريح، نقطة أخيرة، حالة أحرف
        // مخطط/مضيف — كلها متجر حقيقي بعد تطبيع
        // Chromium، فلا يفلت زرها من إعادة التسمية
        // ولا من اعتراض المدير (المصدر نفسه).
        for url in [
            "https://chromewebstore.google.com",
            "https://chromewebstore.google.com?hl=ar",
            "https://chromewebstore.google.com#top",
            "https://chromewebstore.google.com:443/detail/x/abc",
            "https://chromewebstore.google.com:8443/detail/x/abc",
            "https://chromewebstore.google.com./detail/x/abc",
            "HTTPS://CHROMEWEBSTORE.GOOGLE.COM/detail/x/abc",
            "https://chrome.google.com/webstore",
            "https://chrome.google.com/webstore?hl=ar",
            "https://chrome.google.com:443/webstore/detail/x/abc",
            "https://chrome.google.com./webstore/detail/x/abc",
            // WSFR-07: شرطة عكسية في الاستعلام/الجزء/
            // المسار بعد السلطة لا ترفض الكل، ومخطط
            // خاص بلا :// بالمضيف نفسه.
            "https://chromewebstore.google.com/detail/x/abc?next=\\evil",
            "https://chromewebstore.google.com/detail/x/abc#\\frag",
            "https://chrome.google.com/webstore\\detail/x/abc",
            "https:chromewebstore.google.com/detail/x/abc",
            "https:chrome.google.com/webstore/detail/x/abc",
            // WSGR-04: شرطة عكسية بعد المضيف مباشرة
            // فاصل مسار عند Chromium، وhttps:\\host
            // سلطة بشرطتين عكسيتين، وhost\@evil مساره
            // /@evil على مضيف المتجر نفسه لا userinfo.
            "https://chromewebstore.google.com\\detail/x/abc",
            "https://chrome.google.com\\webstore/detail/x/abc",
            "https:\\\\chromewebstore.google.com/detail/x/abc",
            "https:\\\\chrome.google.com\\webstore\\detail/x/abc",
            "https://chromewebstore.google.com\\@evil.example/",
            // %252e مزدوج الترميز لا يفكه تطبيع
            // Chromium مقطع نقطة، و%2f ليس فاصلًا.
            "https://chrome.google.com/webstore/%252e%252e/other",
            "https://chrome.google.com/webstore/detail%2fx/abc",
            // WSIR-03: منفذ فارغ/0 ومضيف % كما Chromium.
            "https://chromewebstore.google.com:/detail/x/abc",
            "https://chromewebstore.google.com:0/detail/x/abc",
            "https://%63hromewebstore.google.com/detail/x/abc",
            "https://chromewebstore%2egoogle.com/detail/x/abc",
            "https://chrome%2egoogle.com/webstore/detail/x/abc",
            "https:chromewebstore%2egoogle.com:/detail/x/abc",
        ] {
            assert!(is_webstore_url(url), "{url}");
        }
        // مخادع/هارب: userinfo، شرطة عكسية، منفذ فاسد،
        // مسار حساس للحالة، هروب ..، ترميز مضيف.
        for url in [
            "https://chromewebstore.google.com@evil.example/",
            "https://evil.example@chromewebstore.google.com/",
            "https://chromewebstore.google.com:99999/detail/x/abc",
            "https://chromewebstore.google.com:443x/detail/x/abc",
            "https://chrome.google.com/Webstore/detail/x/abc",
            "https://chrome.google.com/webstore/../other",
            "https://chrome.google.com/webstore/./detail/x/abc",
            // WSIR-03: فك % لا يفتح مخادعًا: فاصل أو
            // userinfo أو تحكم مرمّز يُرفض، ومفكوك
            // لغير المتجر يُرفض.
            "https://chromewebstore%2fgoogle.com/detail/x/abc",
            "https://chromewebstore%40evil.example/detail/x/abc",
            "https://chromewebstore%00.google.com/detail/x/abc",
            "https://chromewebstore%2egoogle.com.evil.example/",
            "https://%63hromewebstore.google.com@evil.example/",
            "https://chromewebstore.google.com.evil.example:443/",
            " https://chromewebstore.google.com/",
            // WSFR-07 حدود باقية: مخطط بشرطة واحدة،
            // وبلا مضيف بعد النقطتين.
            "https:/chromewebstore.google.com/detail/x/abc",
            "https:evil.example/detail/x/abc",
            "https:",
            "https://chrome.google.com/webstore\\..\\other",
            // WSGR-04: هروب %2e من /webstore/ بكل
            // صيغه يطبّعه Chromium خارج المتجر فلا
            // يُعترض للمدير ولا يُحقن.
            "https://chrome.google.com/webstore/%2e%2e/other",
            "https://chrome.google.com/webstore/%2E%2E/other",
            "https://chrome.google.com/webstore/.%2e/other",
            "https://chrome.google.com/webstore/%2e./other",
            "https://chrome.google.com/webstore/%2e/other",
            "https://chrome.google.com/webstore/detail/%2e%2e/%2e%2e/other",
            "https://chrome.google.com/webstore\\%2e%2e\\other",
            "https://chrome.google.com\\webstore\\%2e%2e\\other",
        ] {
            assert!(!is_webstore_url(url), "{url}");
        }
    }

    #[test]
    fn webstore_locales_all_68_from_brave_reference_wsrr01() {
        // 68 لغة كما _locales في مرجع Brave، منها ar،
        // وكل نصوصها الأربعة غير فارغة في المصدر.
        assert_eq!(WEBSTORE_LOCALES.len(), 68);
        let mut codes: Vec<&str> = WEBSTORE_LOCALES.iter().map(|l| l.0).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 68);
        for (loc, add_src, add_dst, rm_src, rm_dst) in WEBSTORE_LOCALES {
            assert!(
                !add_src.is_empty()
                    && !add_dst.is_empty()
                    && !rm_src.is_empty()
                    && !rm_dst.is_empty(),
                "{loc}"
            );
            // الهدف بهويتنا دائمًا ولا يبقى فيه Brave
            // ولا شكل Chrome المصرّف (cs/sk/sl).
            for (src, dst) in [(add_src, add_dst), (rm_src, rm_dst)] {
                let target = webstore_relabel_target(src, dst);
                assert!(target.contains("ONYX RUST"), "{loc} {target}");
                assert!(!target.contains("Brave"), "{loc} {target}");
                assert!(!target.contains("Chromu"), "{loc} {target}");
                assert!(!target.contains("Chroma"), "{loc} {target}");
            }
        }
        // WSFR-01 شاملًا لا عينة: الخريطة 136 ثلاثية
        // (68 لغة × اتجاهين) بلا إسقاط أي هدف مترجم،
        // وكل ثلاثية في JS المولّد حرفيًا، وحسم كل
        // لغة بتلميحها يعيد هدفها هي في الاتجاهين
        // (68/68) — بما فيها الـ17+17 المتعارضة
        // المصدر الإنجليزي التي أسقطها حسم en_US قبلًا.
        let pairs = webstore_relabel_pairs();
        assert_eq!(pairs.len(), 136);
        let js = webstore_relabel_js();
        for (loc, src, dst) in &pairs {
            let triple = format!("[{}, {}, {}]", js_str(loc), js_str(src), js_str(dst));
            assert!(js.contains(&triple), "{loc} {triple}");
            assert_eq!(
                webstore_relabel_lookup(Some(loc), src).as_deref(),
                Some(dst.as_str()),
                "{loc} {src}"
            );
        }
        // عينات حاسمة بعينها: عربي RLM وفرنسي وشذوذ cs.
        for needle in [
            "[\"ar\", \"\u{200f}إضافة إلى Chrome\", \"\u{200f}إضافة إلى ONYX RUST\"]",
            "[\"ar\", \"\u{200f}الإزالة من Chrome\", \"\u{200f}إزالة من ONYX RUST\"]",
            r#"["fr", "Ajouter à Chrome", "Ajouter à ONYX RUST"]"#,
            r#"["cs", "Odstranit z Chromu", "Odstranit z ONYX RUST"]"#,
            // هدف كان ساقطًا من الخريطة قبل WSFR-01:
            r#"["af", "Add to Chrome", "Voeg by ONYX RUST"]"#,
            r#"["af", "Remove from Chrome", "Verwyder van ONYX RUST"]"#,
        ] {
            assert!(js.contains(needle), "{needle}");
        }
        // اتجاهات التعارض: مصدر إنجليزي واحد، أهداف
        // بحسب تلميح اللغة؛ وبلا تلميح أو بتلميح لا
        // يطابق أي زوج يبقى en_US (default_locale).
        assert_eq!(
            webstore_relabel_lookup(Some("af"), "Add to Chrome").as_deref(),
            Some("Voeg by ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(Some("af-ZA"), "Remove from Chrome").as_deref(),
            Some("Verwyder van ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(Some("en-GB"), "Add to Chrome").as_deref(),
            Some("Add to ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(Some("pt-BR"), "Remover do Google Chrome").as_deref(),
            Some("Remover do ONYX RUST Software ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(None, "Add to Chrome").as_deref(),
            Some("Add to ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(Some("xx-YY"), "Remove from Chrome").as_deref(),
            Some("Remove from ONYX RUST")
        );
        // مصدر فريد الهدف يصل بلا تلميح وبتلميح أجنبي
        // (متجر فرنسي بواجهة إنجليزية — انحراف معلن
        // أوسع من الأصل في هذا الاتجاه وحده).
        assert_eq!(
            webstore_relabel_lookup(None, "Ajouter à Chrome").as_deref(),
            Some("Ajouter à ONYX RUST")
        );
        assert_eq!(
            webstore_relabel_lookup(Some("en-US"), "Ajouter à Chrome").as_deref(),
            Some("Ajouter à ONYX RUST")
        );
        // لا مطابقة جزئية ولا نص غريب.
        assert_eq!(
            webstore_relabel_lookup(Some("af"), "Add to Chromebooks"),
            None
        );
        assert_eq!(webstore_relabel_lookup(None, "Install"), None);
        // عدد أزواج المصدر المتعارض في الخريطة كما
        // المرجع: 21 لغة مصدرها إنجليزي في كل اتجاه.
        assert_eq!(
            pairs
                .iter()
                .filter(|(_, src, _)| *src == "Add to Chrome")
                .count(),
            21
        );
        assert_eq!(
            pairs
                .iter()
                .filter(|(_, src, _)| *src == "Remove from Chrome")
                .count(),
            21
        );
    }

    #[test]
    fn webstore_relabel_fallback_when_target_missing_wsrr01() {
        // fallback كما webstore.ts يعيش في التوليد:
        // هدف فارغ ← استبدال Chrome في نص المصدر
        // نفسه بهويتنا، قبل وصول أي زوج إلى JS.
        assert_eq!(
            webstore_relabel_target("Add to Chrome", ""),
            "Add to ONYX RUST"
        );
        assert_eq!(
            webstore_relabel_target("Remove from Chrome", ""),
            "Remove from ONYX RUST"
        );
        // هدف حاضر: نصه هو، هوية مستبدلة فقط.
        assert_eq!(
            webstore_relabel_target("Ajouter à Chrome", "Ajouter à Brave"),
            "Ajouter à ONYX RUST"
        );
        // WSFR-08: فرع JS الميت حُذف بصدق — لا ادعاء
        // مسار حي لا يمر به هدف؛ وكل هدف مولّد غير
        // فارغ فعلًا فلا حاجة لفرع ثانٍ.
        let js = webstore_relabel_js();
        assert!(!js.contains("dst ||"));
        assert!(webstore_relabel_pairs()
            .iter()
            .all(|(_, _, dst)| !dst.is_empty()));
        // تحصين WSGR-03 في نص السكربت: قبض intrinsics
        // ولا اعتماد على الحارس إطلاقًا — لا قراءة له
        // ولا عودة مبكرة بسببه، فزرع true بنفس صفاته
        // قبل الحقن لا يمنع المراقب (يُثبت حيًا بمجس
        // Node على JS المشحون نفسه في المجس j).
        for needle in [
            "Document.prototype.querySelectorAll",
            "Node.prototype, 'textContent'",
            "const Observer = cap(() => MutationObserver)",
        ] {
            assert!(js.contains(needle), "{needle}");
        }
        assert!(
            !js.contains("desc.value === true"),
            "guard early-return must stay removed (WSGR-03)"
        );
        assert!(
            !js.contains("getOwnPropertyDescriptor(\n    window"),
            "guard must not be read at all (WSGR-03)"
        );
    }

    #[test]
    fn zip_traversal_rejected() {
        let zip = make_zip(&[("../evil.txt", b"x")]);
        let entries = zip_entries(&zip).unwrap();
        let dest = std::env::temp_dir().join(format!("onyx-crx-evil-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);
        assert!(extract_zip(&zip, &entries, &dest).is_err());
        assert!(!dest.exists());
    }
}
