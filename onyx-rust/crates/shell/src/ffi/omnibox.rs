use std::ffi::{c_char, c_int};

use crate::omnibox::resolve_input;
use crate::profile::SearchEngine;

use super::common::{cstr, write_out};
use super::permissions::percent_encode;

/// WSIR-03/04 + WSHR-03: تطبيع شريط العنوان عند حد
/// FFI الحي وحده، لأن `resolve_input` نفسه في
/// crates/browser-ui خارج ملكية هذا الإصلاح (موثق).
/// صيغ مخطط خاص شرعية عند محلل Chromium (WHATWG:
/// الشرطة العكسية فاصل كالشرطة، والسلطة تلي المخطط
/// ولو بلا `//`) تُطبَّع `scheme://authority/path`.
/// حواف Chromium: مضيف بترميز `%` يُفك كما يفكّه
/// المحلل (`chromewebstore%2egoogle.com` نطاق
/// المتجر نفسه) مقيدًا بحروف مضيف ASCII آمنة،
/// وشرطة سفلية في المضيف مقبولة عنده، ومنفذ فارغ
/// بلا منفذ، ومنفذ 0 رابط صالح يبقى كما هو.
/// userinfo يبقى كصيغة `://` القائمة وقرار المتجر
/// يرفضه فلا مدير بمخادع `@`.
///
/// WSIR-04 مخططات شرعية كانت تتحول استعلام بحث
/// خارجي (قدرة مكسورة وخصوصية: مسار file ومحتوى
/// data في الاستعلام): `file:` و`data:` و`blob:` و
/// `chrome:`/`brave:` و`view-source:` و`about:`
/// تُفتح داخليًا كما Brave/Chromium ولا تُرسل بحثًا.
/// `javascript:` لا يُنفَّذ ولا يُرسل بحثًا: يرجع
/// `about:blank` (انحراف آمن معلن عن تنفيذ
/// bookmarklet المكتوب في الأصل). WSJR-03: صيغه
/// المهربة بتاب/سطر جديد/تحكم C0 داخل المخطط أو
/// قبله (يجرّدها محلل Chromium فينفذها الأصل)
/// تُرفض ل`about:blank` كذلك بلا بحث وبلا تسجيل
/// محتوى. WSJR-04: `file://localhost/…` يصير
/// `file:///…` كما Chromium، وذيل
/// `chrome://settings/privacy` يبقى قسمًا
/// (`onyx://settings?sec=privacy`)، و
/// `view-source:` لأي داخلي (chrome/brave/about
/// ولو صار onyx) يُرفض فلا `view-source:onyx:`،
/// و`blob:null/…` شرعي، و`about:config` لإعداداتنا،
/// و`mailto:`/`tel:`/`sms:` تمر للمضيف الذي يعلن
/// غياب معالج خارجي بدل تنقّل https مخادع.
/// `onyx://` لا
/// يمر هنا أصلًا فيبقى حسمه القائم وبوابة S23-01
/// في المضيف تمنع الويب منه، والخاصة بلا مدير
/// أصلي في NavigateActive كما كانت.
fn decode_host(host: &str) -> Option<String> {
    onyx_rust_browser::crx_install::decode_host_percent(host)
}

fn valid_host_labels(host: &str) -> bool {
    let bare = host.strip_suffix('.').unwrap_or(host);
    !bare.is_empty()
        && !bare.starts_with(['.', '-'])
        && !bare.ends_with('-')
        && !bare.contains("..")
        && bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
}

/// سلطة http/https مطبعة: (userinfo, host, port).
fn normalize_authority(authority: &str) -> Option<(String, String, Option<String>)> {
    if authority.is_empty() {
        return None;
    }
    let host_port = authority.rsplit('@').next()?;
    let userinfo = authority[..authority.len() - host_port.len()].to_string();
    if let Some(inside) = host_port.strip_prefix('[') {
        let (inside, after) = inside.split_once(']')?;
        if inside.is_empty()
            || !inside.contains(':')
            || !inside
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return None;
        }
        let port = match after {
            "" | ":" => None,
            _ => {
                let p = after.strip_prefix(':')?;
                valid_port(p)?;
                Some(p.to_string())
            }
        };
        let host = host_port[..host_port.len() - after.len()].to_string();
        return Some((userinfo, host, port));
    }
    let (host_raw, port) = match host_port.split_once(':') {
        Some((h, "")) => (h, None),
        Some((h, p)) => {
            valid_port(p)?;
            (h, Some(p.to_string()))
        }
        None => (host_port, None),
    };
    let host = decode_host(host_raw)?;
    if !valid_host_labels(&host) {
        return None;
    }
    Some((userinfo, host, port))
}

fn valid_port(port: &str) -> Option<()> {
    (!port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u32>().is_ok_and(|v| v <= 65535))
    .then_some(())
}

fn normalize_special_scheme_input(input: &str) -> Option<String> {
    let text = input.trim();
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme_raw, rest) = text.split_once(':')?;
    let scheme = if scheme_raw.eq_ignore_ascii_case("https") {
        "https"
    } else if scheme_raw.eq_ignore_ascii_case("http") {
        "http"
    } else {
        return None;
    };
    let rest = rest.trim_start_matches(['/', '\\']);
    if rest.is_empty() {
        return None;
    }
    let auth_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    let tail = &rest[auth_end..];
    let (userinfo, host, port) = normalize_authority(authority)?;
    // شرطة عكسية في المسار فاصل عند Chromium للمخطط
    // الخاص فتُطبَّع؛ في الاستعلام/الجزء تبقى حرفية.
    let (path, suffix) = match tail.find(['?', '#']) {
        Some(i) => (&tail[..i], &tail[i..]),
        None => (tail, ""),
    };
    let path = path.replace('\\', "/");
    let port_suffix = port.map_or(String::new(), |p| format!(":{p}"));
    let out = format!("{scheme}://{userinfo}{host}{port_suffix}{path}{suffix}");
    // قانونية أصلًا بلا تغيير: لا نلمسها.
    (out != text).then_some(out)
}

/// مضيف عارٍ بحواف WSIR-03 وحدها (%/شرطة سفلية/
/// منفذ فارغ) كان يموت بحثًا؛ العادي يحسمه
/// resolve_input فلا يُلمس هنا.
fn normalize_bare_host_edge(input: &str) -> Option<String> {
    let text = input.trim();
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let auth_end = text.find(['/', '?', '#']).unwrap_or(text.len());
    let authority = &text[..auth_end];
    let tail = &text[auth_end..];
    if !(authority.contains('%') || authority.contains('_') || authority.ends_with(':')) {
        return None;
    }
    if authority.contains('@') {
        return None;
    }
    let (_userinfo, host, port) = normalize_authority(authority)?;
    let bare = host.strip_suffix('.').unwrap_or(&host);
    let labels: Vec<&str> = bare.split('.').collect();
    let convincing = bare.eq_ignore_ascii_case("localhost")
        || (labels.len() >= 2
            && labels.iter().all(|l| {
                !l.is_empty()
                    && !l.starts_with('-')
                    && !l.ends_with('-')
                    && l.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            })
            && labels[labels.len() - 1].len() >= 2
            && labels[labels.len() - 1]
                .chars()
                .all(|c| c.is_ascii_alphabetic()));
    if !convincing {
        return None;
    }
    let scheme = if bare.eq_ignore_ascii_case("localhost") {
        "http"
    } else {
        "https"
    };
    let port_suffix = port.map_or(String::new(), |p| format!(":{p}"));
    Some(format!("{scheme}://{host}{port_suffix}{tail}"))
}

/// WSJR-03: كشف javascript/vbscript مهربة بتحكم:
/// محلل Chromium (WHATWG) يجرّد التاب والسطر
/// الجديد من الرابط كله ويجرّد C0/مسافة بادئة،
/// فينفذ `java<TAB>script:` و`\x01javascript:`
/// bookmarklet. نرفض أوسع قليلًا بأمان: أي مدخل
/// يصير بعد حذف كل C0/DEL مخططه javascript أو
/// vbscript (ولو داخل view-source:) يرجع
/// about:blank، فلا تنفيذ ولا بحث خارجي بمحتوى
/// السكربت ولا تسجيل له. مسافة داخلية لا تُحذف
/// فبحث «java script: …» يبقى بحثًا كما الأصل.
fn smuggled_script_scheme(input: &str) -> bool {
    let stripped: String = input
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim_start()
        .to_ascii_lowercase();
    let inner = stripped
        .strip_prefix("view-source:")
        .map(str::trim_start)
        .unwrap_or(&stripped);
    inner.starts_with("javascript:") || inner.starts_with("vbscript:")
}

/// WSJR-03/04: تطبيع WHATWG قبل حسم المخطط: تاب/
/// سطر جديد/إرجاع تُحذف من الرابط كله وC0/مسافة
/// بادئة تُجرّد، كما محلل Chromium. يُستعمل فقط
/// إن صار الناتج مخططًا شرعيًا معروفًا، فبحث
/// عادي بتاب لا يتغير حسمه.
fn whatwg_cleaned_scheme_input(input: &str) -> Option<String> {
    let cleaned: String = input
        .trim_start_matches(|c: char| c.is_control() || c == ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    if cleaned == input {
        return None;
    }
    let (scheme, _) = cleaned.split_once(':')?;
    let known = [
        "http",
        "https",
        "file",
        "data",
        "blob",
        "chrome",
        "brave",
        "about",
        "view-source",
        "javascript",
        "vbscript",
        "mailto",
        "tel",
        "sms",
    ];
    known
        .iter()
        .any(|k| scheme.eq_ignore_ascii_case(k))
        .then_some(cleaned)
}

/// WSJR-04: ذيل chrome://settings يبقى: أول مقطع
/// مسار قسم إعدادات عندنا (`?sec=` يقرأه المضيف
/// ويطبّعه لقائمته)، وأعمق منه يبقى `sub=` معلنًا
/// (لا صفحة فرعية عندنا بعد، قسم وحده يُعرض)،
/// واستعلام أصلي يبقى عدا sec مكرر. WSKR-04:
/// مقطع مشفر % شرعي يُفك كما محلل Chromium
/// (`%70rivacy` قسم privacy لا ذيل ضائع)، وفاسد
/// الترميز أو خارج حروف القسم يرجع `None`
/// فيُرفض لabout:blank لا بحثًا ولا قسمًا مخمنًا.
fn settings_tail_url(tail: &str) -> Option<String> {
    let (path, query) = match tail.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (tail, None),
    };
    let path = path.split('#').next().unwrap_or("");
    let mut segments = path.split('/').filter(|seg| !seg.is_empty());
    let mut params: Vec<String> = Vec::new();
    if let Some(section) = segments.next() {
        let section = decode_host(section)?.to_ascii_lowercase();
        if !section
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return None;
        }
        params.push(format!("sec={section}"));
        let mut deeper: Vec<String> = Vec::new();
        for seg in segments {
            let seg = decode_host(seg)?.to_ascii_lowercase();
            if !seg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                return None;
            }
            deeper.push(seg);
        }
        if !deeper.is_empty() {
            params.push(format!("sub={}", deeper.join("/")));
        }
    }
    if let Some(query) = query {
        for pair in query.split('&') {
            if !pair.is_empty() && !pair.starts_with("sec=") {
                params.push(pair.to_string());
            }
        }
    }
    Some(if params.is_empty() {
        "onyx://settings".to_string()
    } else {
        format!("onyx://settings?{}", params.join("&"))
    })
}

/// WSIR-04: مخططات شرعية تُفتح داخليًا لا بحثًا.
/// `None` يعني الحسم القائم (بحث/داخلي onyx).
fn resolve_legitimate_scheme(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    // WSJR-03: مهربة بتحكم تُرفض قبل أي حسم آخر.
    if smuggled_script_scheme(text) {
        return Some("about:blank".to_string());
    }
    if text.chars().any(|c| c.is_control()) {
        // صيغة شرعية بتاب/سطر جديد يجرّدها Chromium
        // تُحسم بعد تجريدها؛ تحكم آخر بلا مخطط
        // شرعي يبقى للحسم القائم.
        let cleaned = whatwg_cleaned_scheme_input(text)?;
        return resolve_legitimate_scheme(&cleaned);
    }
    let (scheme_raw, rest) = text.split_once(':')?;
    if scheme_raw.is_empty()
        || !scheme_raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        || !scheme_raw
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
    {
        return None;
    }
    let scheme = scheme_raw.to_ascii_lowercase();
    match scheme.as_str() {
        // لا تنفيذ ولا بحث خارجي بمحتوى السكربت.
        "javascript" | "vbscript" => Some("about:blank".to_string()),
        "about" => {
            let page = rest
                .trim_start_matches('/')
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match page.as_str() {
                "blank" => Some("about:blank".to_string()),
                "version" => Some("chrome://version/".to_string()),
                "extensions" => Some("chrome://extensions/".to_string()),
                // WSJR-04: about:config عند Chromium
                // إعدادات؛ وabout:srcdoc وثيقة إطار
                // داخلية لا صفحة مكتوبة فblank معلن،
                // ومجهول about كذلك (الأصل صفحة خطأ؛
                // حد معلن في وثيقة WSJR).
                "settings" | "config" => {
                    let trimmed = rest.trim_start_matches('/');
                    let tail = trimmed.get(page.len()..).unwrap_or("");
                    // WSKR-04: ذيل فاسد % يُرفض لblank.
                    Some(settings_tail_url(tail).unwrap_or_else(|| "about:blank".to_string()))
                }
                _ => Some("about:blank".to_string()),
            }
        }
        "file" => {
            // file:///path وfile:/path وfile:path كما
            // Chromium (مخطط خاص، شرطة عكسية فاصل،
            // مسافة تُرمَّز %20 لا بحثًا بمسار محلي).
            let rest = rest.replace(' ', "%20");
            let slashed = rest.replace('\\', "/");
            if let Some(after) = slashed.strip_prefix("//") {
                let (authority, tail) = match after.find('/') {
                    Some(i) => (&after[..i], &after[i..]),
                    None => (after, "/"),
                };
                if authority.is_empty() {
                    let path = tail.trim_start_matches('/');
                    return Some(format!("file:///{path}"));
                }
                // منفذ في سلطة file غير شرعي عند
                // Chromium؛ يُرفض لblank لا بحثًا
                // يسرّب المسار.
                if authority.contains(':') || authority.contains('@') {
                    return Some("about:blank".to_string());
                }
                // WSKR-04: مضيف file فاسد الترميز
                // (%zz) يُرفض لblank؛ سقوطه للحسم
                // القائم كان يرسل مساره بحثًا خارجيًا.
                let Some(host) = decode_host(authority) else {
                    return Some("about:blank".to_string());
                };
                if !valid_host_labels(&host) {
                    return Some("about:blank".to_string());
                }
                // WSJR-04: localhost مضيف فارغ عند
                // Chromium فالمسار وحده يبقى.
                if host.eq_ignore_ascii_case("localhost") {
                    return Some(format!("file://{tail}"));
                }
                return Some(format!("file://{host}{tail}"));
            }
            let path = slashed.trim_start_matches('/');
            if path.is_empty() {
                return Some("file:///".to_string());
            }
            Some(format!("file:///{path}"))
        }
        "data" => {
            // data:[mediatype][;base64],data كما هو؛
            // بلا فاصلة ليس رابط data شرعيًا فيُرفض
            // لblank (WSJR-04: لا بحث بمحتواه).
            // PDF data يغلقه قرار المضيف القائم قبل
            // التنقل (TEAM14) فلا يُفتح من هنا.
            if !rest.contains(',') {
                return Some("about:blank".to_string());
            }
            Some(format!("data:{rest}"))
        }
        "blob" => {
            // blob:<origin>/<uuid>؛ الأصل http/https/
            // file أو null (أصل معتم شرعي عند
            // Chromium، WSJR-04) حصرًا، والتحميل
            // نفسه يقرره Chromium كما Brave. غيره
            // يُرفض لblank لا بحثًا.
            let inner = rest.trim();
            let lower = inner.to_ascii_lowercase();
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("file://")
                || lower.starts_with("null/")
            {
                Some(format!("blob:{inner}"))
            } else {
                Some("about:blank".to_string())
            }
        }
        "mailto" | "tel" | "sms" => {
            // WSJR-04: معالج خارجي عند Brave؛ يمر
            // للمضيف بمخططه وحده فيعلن غياب المعالج
            // عندنا ويسجل المخطط/الحجم فقط، بدل
            // تنقّل https بمستخدم مخادع أو بحث
            // بالعنوان. فارغ/مسافة يُرفض لblank.
            let inner = rest.trim();
            if inner.is_empty() || inner.chars().any(|c| c.is_whitespace()) {
                Some("about:blank".to_string())
            } else {
                Some(format!("{scheme}:{inner}"))
            }
        }
        "chrome" | "brave" => {
            // صفحات Chromium الداخلية كما Brave:
            // extensions/settings تصل أسطحنا في
            // NavigateActive، وبقية chrome:// تصل
            // المحرك نفسه. لا onyx هنا فلا باب S23.
            let page = rest.trim_start_matches(['/', '\\']);
            if page.is_empty() || page.chars().any(|c| c.is_whitespace()) {
                return Some("about:blank".to_string());
            }
            let (name, tail) = match page.find(['/', '?', '#']) {
                Some(i) => (&page[..i], &page[i..]),
                None => (page, "/"),
            };
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                return Some("about:blank".to_string());
            }
            let name = name.to_ascii_lowercase();
            match name.as_str() {
                // WSJR-04: ذيل القسم يبقى لا يضيع.
                "settings" => {
                    Some(settings_tail_url(tail).unwrap_or_else(|| "about:blank".to_string()))
                }
                "extensions" => Some(format!("chrome://extensions{tail}")),
                _ => Some(format!("chrome://{name}{tail}")),
            }
        }
        "view-source" => {
            // مصدر رابط شرعي وحده؛ لا javascript ولا
            // onyx (داخلي S23) ولا view-source متداخل
            // ولا blob. WSJR-05: أي داخلي يصير onyx
            // أو chrome أو about بعد الحسم يُرفض
            // أيًا كان مصدره (chrome/brave/about
            // settings) فلا view-source:onyx: أبدًا.
            let inner = rest.trim();
            let lower = inner.to_ascii_lowercase();
            if lower.starts_with("javascript:")
                || lower.starts_with("vbscript:")
                || lower.starts_with("onyx:")
                || lower.starts_with("view-source:")
                || lower.starts_with("blob:")
                || lower.starts_with("chrome:")
                || lower.starts_with("brave:")
                || lower.starts_with("about:")
            {
                return Some("about:blank".to_string());
            }
            if let Some(normalized) = normalize_special_scheme_input(inner) {
                return Some(format!("view-source:{normalized}"));
            }
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("file:")
                || lower.starts_with("data:")
            {
                let resolved =
                    resolve_legitimate_scheme(inner).unwrap_or_else(|| inner.to_string());
                if resolved.starts_with("onyx:")
                    || resolved.starts_with("chrome:")
                    || resolved.starts_with("about:")
                {
                    return Some("about:blank".to_string());
                }
                return Some(format!("view-source:{resolved}"));
            }
            None
        }
        _ => None,
    }
}

/// تفسير شريط العنوان بمنطق omnibox.rs المختبر (إصلاح R-05)
/// مع محرك بحث البروفايل.
#[no_mangle]
pub unsafe extern "C" fn onyx_resolve_input(
    input: *const c_char,
    search_engine: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let input = unsafe { cstr(input) };
    let engine = SearchEngine::from_id(&unsafe { cstr(search_engine) });
    // WSIR-03/04: مخطط شرعي أولًا، ثم تطبيع صيغ
    // المخطط الخاص وحواف المضيف العاري، ثم الحسم
    // القائم (أعلاه).
    if let Some(url) = resolve_legitimate_scheme(&input) {
        return unsafe { write_out(&url, out, cap) };
    }
    // WSJR-03: صيغة http/https بتاب/سطر جديد
    // يجرّدها Chromium تُطبَّع قبل الحسم القائم،
    // وjavascript مهربة حُسمت أعلاه لabout:blank.
    let cleaned = whatwg_cleaned_scheme_input(&input);
    let effective = cleaned.as_deref().unwrap_or(&input);
    if let Some(url) = resolve_legitimate_scheme(effective) {
        return unsafe { write_out(&url, out, cap) };
    }
    let normalized =
        normalize_special_scheme_input(effective).or_else(|| normalize_bare_host_edge(effective));
    let target = resolve_input(normalized.as_deref().unwrap_or(effective));
    let url = match &target {
        crate::omnibox::NavigationTarget::Search { query, .. } => {
            engine.search_url(&percent_encode(query))
        }
        other => other.display_url().to_string(),
    };
    unsafe { write_out(&url, out, cap) }
}

/// اقتراحات شريط العنوان من منطق `visual_parity` المختبر.
/// المدخلات: المكتوب، سجل `url\ttitle` بسطر لكل زيارة (الأقدم
/// أولًا)، إشارات `title\turl`. المخرجات أسطر `kind\ttitle\turl`
/// ‏(kind: typed/history/bookmark/internal/search). لا شبكة هنا
/// إطلاقًا: لا اقتراحات بحث ولا خدمة/خوادم خارجية لها
/// (انحراف معلن، SPEC بند 39)، فالكتابة قبل Enter صفر
/// طلبات، والبحث بعد Enter للمحرك المختار فقط.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            history_tsv,
            bookmarks_tsv,
            std::ptr::null(),
            out,
            cap,
        )
    }
}

/// كالسابق مع تبويبات مفتوحة `title\turl\tindex` بسطر لكل
/// تبويب؛ المخرجات `kind\ttitle\turl\ttab_index`.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions2(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let query = unsafe { cstr(query) };
    let parse = |text: String| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let (a, b) = line.split_once('\t')?;
                Some((a.to_string(), b.to_string()))
            })
            .collect()
    };
    let history = parse(unsafe { cstr(history_tsv) });
    let bookmarks = parse(unsafe { cstr(bookmarks_tsv) });
    let internal: Vec<(String, String)> = [
        ("Settings الإعدادات", "onyx://settings"),
        ("History السجل", "onyx://history"),
        ("Bookmarks الإشارات", "onyx://bookmarks"),
        ("Downloads التنزيلات", "onyx://downloads"),
        ("Passwords كلمات المرور", "onyx://passwords"),
        ("Extensions الإضافات", "onyx://extensions"),
        ("Wallet المحفظة", "onyx://wallet"),
        ("News الأخبار", "onyx://news"),
        ("Playlist قائمة التشغيل", "onyx://playlist"),
        ("ONYX Assistant مساعد ONYX", "onyx://leo"),
        ("Sync المزامنة", "onyx://sync"),
        ("Version الإصدار", "onyx://version"),
        (
            "Keyboard shortcuts اختصارات لوحة المفاتيح",
            "onyx://shortcuts",
        ),
        ("Permissions أذونات المواقع", "onyx://permissions"),
        ("Services خدمات ONYX", "onyx://services"),
        ("Clear data مسح بيانات التصفح", "onyx://clear-data"),
        ("Host surfaces أسطح المضيف", "onyx://host-surfaces"),
    ]
    .iter()
    .map(|(t, u)| (t.to_string(), u.to_string()))
    .collect();
    let open_tabs: Vec<(String, String, i32)> = if open_tabs_tsv.is_null() {
        Vec::new()
    } else {
        unsafe { cstr(open_tabs_tsv) }
            .lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let title = f.next()?.to_string();
                let url = f.next()?.to_string();
                let index: i32 = f.next()?.parse().ok()?;
                Some((title, url, index))
            })
            .collect()
    };
    // TEAM9/VIS-12: خاصة بنيويًا بلا سجل/إشارات:
    // history_tsv فارغ sentinel من مدخل الخاصة
    // وحده (انظر onyx_omnibox_suggestions_private)
    // فيُستدعى منطق الخاصة الذي لا يستقبلهما أصلًا.
    let suggestions = if history_tsv.is_null() {
        crate::visual_parity::omnibox_suggestions_private(&query, &internal, &open_tabs)
    } else {
        crate::visual_parity::omnibox_suggestions_with_tabs(
            &query, &history, &bookmarks, &internal, &open_tabs,
        )
    };
    let mut text = String::new();
    for s in suggestions {
        let kind = match s.kind {
            crate::visual_parity::SuggestionKind::Typed => "typed",
            crate::visual_parity::SuggestionKind::History => "history",
            crate::visual_parity::SuggestionKind::Bookmark => "bookmark",
            crate::visual_parity::SuggestionKind::Internal => "internal",
            crate::visual_parity::SuggestionKind::Search => "search",
            crate::visual_parity::SuggestionKind::OpenTab => "tab",
        };
        let clean = |v: &str| v.replace(['\t', '\n'], " ");
        text.push_str(&format!(
            "{kind}\t{}\t{}\t{}\n",
            clean(&s.title),
            clean(&s.url),
            s.tab_index
        ));
    }
    unsafe { write_out(&text, out, cap) }
}

/// اقتراحات نافذة خاصة (VIS-12): لا معامل سجل ولا
/// إشارات في التوقيع نفسه، فلا تسرب بقراءة كود؛
/// تبويبات النافذة نفسها وصفحات داخلية وبحث فقط.
/// المضيف الخاص ينادي هذه لا العامة.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions_private(
    query: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            std::ptr::null(),
            std::ptr::null(),
            open_tabs_tsv,
            out,
            cap,
        )
    }
}

// ---------- مرحلتا 4 و5: صفحات وأفعال وأذونات وإضافات ----------
