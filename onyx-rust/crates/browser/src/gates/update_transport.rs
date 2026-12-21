use super::*;

// ---------- 5/6) جلب موقّع بالبصمة: قوائم/مكوّنات/PSST ----------

/// نوع تحديث يُجلب من مقابلنا وحده.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    ExtensionBlocklist,
    Component,
    PsstComponent,
}

impl UpdateKind {
    pub fn label(self) -> &'static str {
        match self {
            UpdateKind::ExtensionBlocklist => "extension-blocklist",
            UpdateKind::Component => "component",
            UpdateKind::PsstComponent => "psst-component",
        }
    }
    pub(crate) fn max_payload_bytes(self) -> usize {
        match self {
            UpdateKind::ExtensionBlocklist => 1024 * 1024,
            UpdateKind::PsstComponent => 8 * 1024 * 1024,
            UpdateKind::Component => 64 * 1024 * 1024,
        }
    }
    pub(crate) fn sidecar_name(self) -> &'static str {
        match self {
            UpdateKind::ExtensionBlocklist => "extension-blocklist.version",
            UpdateKind::Component => "component.version",
            UpdateKind::PsstComponent => "psst-component.version",
        }
    }
}

/// تحقق وجهة تحديث: محلي فقط (SPEC بند 40، ينسخ
/// وجهة مقابلنا الخارجية في بند 25): loopback وحده
/// (http/https) لمرآة/ملف محلي، وأي وجهة خارجية —
/// Cloudflare أو GitHub Releases أو غيرهما — مرفوضة
/// بالبوابة قبل أي نقل ولو هُيئت ووافق المستخدم.
/// بلا بيانات اعتماد/جزء، ولا وجهات
/// Brave/Google/Chromium إطلاقًا حتى لو مرّرها إعداد
/// فاسد. يشمل هذا مصدر قائمة التهديد أيضًا لأنه يمرّ
/// من هنا: حكم التهديد محلي فقط.
pub fn validate_update_endpoint(url: &str) -> Result<(), &'static str> {
    if url.len() > 2048
        || url.contains('#')
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return Err("update-endpoint-invalid");
    }
    let (scheme, rest) = url.split_once("://").ok_or("update-endpoint-invalid")?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split('/').next().unwrap_or("");
    if authority.contains('@') || authority.is_empty() {
        return Err("update-endpoint-invalid");
    }
    // host_of_url يرفض المنفذ الفاسد والمضيف المئوي
    // الترميز وIPv6 غير المقوّس (مراجعة TEAM10).
    let host = host_of_url(url).ok_or("update-endpoint-invalid")?;
    let forbidden = [
        "brave.com",
        "brave.software",
        "google.com",
        "googleapis.com",
        "chromium.org",
        "gvt1.com",
        "gvt2.com",
    ];
    if forbidden
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
    {
        return Err("update-endpoint-forbidden-destination");
    }
    let loopback = host == "localhost"
        || host == "::1"
        || host
            .parse::<std::net::Ipv4Addr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false);
    match scheme.as_str() {
        // بند 40 محلي فقط: الخارجي مرفوض ولو https.
        "https" | "http" if loopback => Ok(()),
        "https" => Err("update-endpoint-external-disabled-local-only"),
        _ => Err("update-endpoint-not-secure"),
    }
}

/// مانيفست تحديث مقابلنا. الحمولة تُطلب بمسار
/// نسبي من مجلد المانيفست وحده؛ بصمتها وحجمها
/// وإصدارها وطزاجتها شروط تثبيت لا زينة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    pub kind: UpdateKind,
    pub version: String,
    pub issued_unix: i64,
    pub expires_unix: i64,
    pub payload_path: String,
    pub payload_sha256: String,
    pub payload_size: usize,
    /// اسم مكوّن عام عند `Component` وحده.
    pub component_name: Option<String>,
}

impl UpdateManifest {
    pub fn parse(text: &str, expected: UpdateKind) -> Result<Self, &'static str> {
        if text.len() > 64 * 1024 {
            return Err("update-manifest-oversize");
        }
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|_| "update-manifest-invalid-json")?;
        let get_str = |key: &str| value.get(key).and_then(|v| v.as_str());
        let kind = match get_str("kind") {
            Some("extension-blocklist") => UpdateKind::ExtensionBlocklist,
            Some("component") => UpdateKind::Component,
            Some("psst-component") => UpdateKind::PsstComponent,
            _ => return Err("update-manifest-kind-invalid"),
        };
        if kind != expected {
            return Err("update-manifest-kind-mismatch");
        }
        let version = get_str("version").unwrap_or("").to_string();
        if parse_version(&version).is_none() {
            return Err("update-manifest-version-invalid");
        }
        let issued_unix = value
            .get("issued_unix")
            .and_then(|v| v.as_i64())
            .ok_or("update-manifest-issued-invalid")?;
        let expires_unix = value
            .get("expires_unix")
            .and_then(|v| v.as_i64())
            .ok_or("update-manifest-expires-invalid")?;
        if expires_unix <= issued_unix {
            return Err("update-manifest-window-invalid");
        }
        let payload_path = get_str("payload_path").unwrap_or("").to_string();
        if payload_path.is_empty()
            || payload_path.len() > 256
            || payload_path.starts_with('/')
            || payload_path.contains("://")
            || payload_path.contains(['\\', ':', '%', '?', '#'])
            || payload_path
                .split('/')
                .any(|p| p == ".." || p == "." || p.is_empty())
        {
            return Err("update-manifest-payload-path-invalid");
        }
        let payload_sha256 = get_str("payload_sha256").unwrap_or("").to_ascii_lowercase();
        if !is_sha256_hex(&payload_sha256) {
            return Err("update-manifest-sha256-invalid");
        }
        let payload_size = value
            .get("payload_size")
            .and_then(|v| v.as_u64())
            .ok_or("update-manifest-size-invalid")? as usize;
        if payload_size == 0 || payload_size > kind.max_payload_bytes() {
            return Err("update-manifest-size-out-of-range");
        }
        let component_name = match kind {
            UpdateKind::Component => {
                let name = get_str("component_name").unwrap_or("").to_string();
                if name.is_empty()
                    || name.len() > 64
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err("update-manifest-component-name-invalid");
                }
                Some(name)
            }
            _ => None,
        };
        Ok(UpdateManifest {
            kind,
            version,
            issued_unix,
            expires_unix,
            payload_path,
            payload_sha256,
            payload_size,
            component_name,
        })
    }
}

/// نقل جلب محقون: الشبكة الحقيقية عند مضيف/خدمة
/// مقابلنا، وهنا العقد وحده ومرآة مجلد محلي عاملة.
/// لا نقل افتراضي مخترع: غيابه بوابة صريحة.
pub trait UpdateTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str>;
}

/// مرآة محلية: مسار الرابط تحت جذر مجلد، بهروب
/// روابط محصور. للاختبار/مرآة جهاز محلي حقيقية،
/// لا ادعاء خدمة منشورة.
pub struct LocalDirTransport {
    pub root: PathBuf,
}

impl UpdateTransport for LocalDirTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
        let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
        let path_part = rest.split_once('/').map(|(_, p)| p).unwrap_or("");
        if path_part.split('/').any(|p| p == "..") {
            return Err("update-fetch-path-escape");
        }
        let candidate = self.root.join(path_part);
        let (Ok(real), Ok(root_real)) = (
            std::fs::canonicalize(&candidate),
            std::fs::canonicalize(&self.root),
        ) else {
            return Err("update-fetch-not-found");
        };
        if !real.starts_with(&root_real) {
            return Err("update-fetch-path-escape");
        }
        // قراءة محدودة/ملف عادي (TEAM12): مرآة فيها
        // ملف عملاق لا تُقرأ كاملة قبل رفض الحجم.
        match read_regular_file_bounded(&real, max_bytes as u64) {
            Some(bytes) => Ok(bytes),
            None => {
                if std::fs::metadata(&real)
                    .map(|m| m.is_file() && m.len() > max_bytes as u64)
                    .unwrap_or(false)
                {
                    Err("update-fetch-oversize")
                } else {
                    Err("update-fetch-unreadable")
                }
            }
        }
    }
}

/// هل الوجهة HTTP على loopback وحده (النقل الشبكي
/// الوحيد المنفذ محليًا الآن)؟ تحقق الوجهة الكامل
/// أولًا فلا وجهة Brave/Google ولا http بعيد.
pub fn is_loopback_http_endpoint(url: &str) -> bool {
    if validate_update_endpoint(url).is_err() {
        return false;
    }
    let Some((scheme, _)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    // validate يرفض http لغير loopback أصلًا؛ هذا
    // تأكيد ثانٍ صريح على المضيف المحلَّل نصيًا.
    match host_of_url(url) {
        Some(host) => {
            host == "localhost"
                || host == "::1"
                || host
                    .parse::<std::net::Ipv4Addr>()
                    .map(|ip| ip.is_loopback())
                    .unwrap_or(false)
        }
        None => false,
    }
}

/// نقل تحديث شبكي حقيقي بمقبس TCP لكن **loopback
/// وحده** (TEAM12): لمرآة/خدمة محلية على الجهاز
/// نفسه واختبار خط الجلب كاملًا على سلك فعلي.
/// HTTPS لخدمة مقابلنا المنشورة ما زال غائبًا
/// (`update-transport-https-not-implemented`) فلا
/// ادعاء مصدر سحابي. فشل مغلق صارم:
/// - حل الاسم يجب أن يعطي عناوين loopback كلها
///   (لا DNS rebinding لعنوان خارجي)، والاتصال
///   بالعنوان المحلَّل مباشرة.
/// - لا إعادة توجيه (غير 200 رفض)، لا chunked،
///   لا ترميز محتوى، `Content-Length` واحد إلزامي
///   ضمن السقف قبل قراءة الجسم، وترويسات بسقف.
/// - مهلات اتصال/قراءة/كتابة، ومسار بلا ترميز
///   مئوي هارب (`%2e/%2f/%5c/%00`).
#[derive(Debug, Clone, Copy)]
pub struct LoopbackHttpTransport {
    pub connect_timeout: std::time::Duration,
    pub io_timeout: std::time::Duration,
}

impl Default for LoopbackHttpTransport {
    fn default() -> Self {
        LoopbackHttpTransport {
            connect_timeout: std::time::Duration::from_secs(5),
            io_timeout: std::time::Duration::from_secs(10),
        }
    }
}

pub(crate) const UPDATE_HTTP_HEADER_MAX_BYTES: usize = 16 * 1024;

impl UpdateTransport for LoopbackHttpTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
        use std::io::{Read as _, Write as _};
        validate_update_endpoint(url)?;
        let (scheme, rest) = url.split_once("://").ok_or("update-endpoint-invalid")?;
        if scheme.eq_ignore_ascii_case("https") {
            return Err("update-transport-https-not-implemented");
        }
        if !is_loopback_http_endpoint(url) {
            return Err("update-transport-loopback-only");
        }
        let (authority, path) = match rest.split_once('/') {
            Some((authority, tail)) => (authority, format!("/{tail}")),
            None => (rest, "/".to_string()),
        };
        if authority.is_empty()
            || path.contains(['\\', '#'])
            || path.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err("update-endpoint-invalid");
        }
        // ترميز مئوي: صالح الشكل وحده، ولا هروب
        // نقطة/شرطة/صفر يبدّل المسار عند الخادم.
        let path_bytes = path.as_bytes();
        let mut i = 0;
        while i < path_bytes.len() {
            if path_bytes[i] == b'%' {
                let hex = path.get(i + 1..i + 3).ok_or("update-endpoint-invalid")?;
                let value = u8::from_str_radix(hex, 16).map_err(|_| "update-endpoint-invalid")?;
                if matches!(value, 0x00 | b'.' | b'/' | b'\\') {
                    return Err("update-endpoint-invalid");
                }
                i += 3;
            } else {
                i += 1;
            }
        }
        let host = host_of_url(url).ok_or("update-endpoint-invalid")?;
        let port: u16 = {
            // منفذ صريح من authority (IPv6 بأقواس).
            let tail = if let Some(inner) = authority.strip_prefix('[') {
                inner.split_once(']').map(|(_, t)| t).unwrap_or("")
            } else {
                authority
                    .rsplit_once(':')
                    .map(|(_, p)| p)
                    .map(|p| {
                        // لا منفذ إن كان ما بعد النقطتين
                        // جزءًا من مضيف بلا منفذ أصلًا:
                        // host_of_url تحقق من الشكل.
                        if authority.matches(':').count() == 1 {
                            p
                        } else {
                            ""
                        }
                    })
                    .unwrap_or("")
            };
            let tail = tail.strip_prefix(':').unwrap_or(tail);
            if tail.is_empty() {
                80
            } else {
                tail.parse::<u16>().map_err(|_| "update-endpoint-invalid")?
            }
        };
        // حلّ محصور: كل العناوين loopback وإلا رفض،
        // فاسم محلي مُعاد ربطه لخارج الجهاز لا يمر.
        let addrs: Vec<std::net::SocketAddr> = (host.as_str(), port)
            .to_socket_addrs_wrap()
            .ok_or("update-fetch-connect-failed")?;
        if addrs.is_empty() || !addrs.iter().all(|a| a.ip().is_loopback()) {
            return Err("update-transport-loopback-only");
        }
        let mut stream = None;
        for addr in &addrs {
            if let Ok(s) = std::net::TcpStream::connect_timeout(addr, self.connect_timeout) {
                stream = Some(s);
                break;
            }
        }
        let mut stream = stream.ok_or("update-fetch-connect-failed")?;
        stream
            .set_read_timeout(Some(self.io_timeout))
            .map_err(|_| "update-fetch-connect-failed")?;
        stream
            .set_write_timeout(Some(self.io_timeout))
            .map_err(|_| "update-fetch-connect-failed")?;
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {authority}\r\n\
             User-Agent: ONYX-RUST-update/1\r\nAccept: */*\r\n\
             Connection: close\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|_| "update-fetch-io-failed")?;
        // ترويسات بسقف، بايتًا حتى نهاية CRLFCRLF.
        let mut raw = Vec::with_capacity(4096);
        let mut byte = [0u8; 1];
        let header_end = loop {
            if raw.len() > UPDATE_HTTP_HEADER_MAX_BYTES {
                return Err("update-fetch-headers-oversize");
            }
            let n = stream
                .read(&mut byte)
                .map_err(|_| "update-fetch-io-failed")?;
            if n == 0 {
                return Err("update-fetch-io-failed");
            }
            raw.push(byte[0]);
            if raw.ends_with(b"\r\n\r\n") {
                break raw.len();
            }
        };
        let header_text =
            std::str::from_utf8(&raw[..header_end]).map_err(|_| "update-fetch-http-invalid")?;
        let mut lines = header_text.lines();
        let status_line = lines.next().ok_or("update-fetch-http-invalid")?;
        let mut status_parts = status_line.split_whitespace();
        let version = status_parts.next().unwrap_or("");
        let status: u32 = status_parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("update-fetch-http-invalid")?;
        if version != "HTTP/1.1" && version != "HTTP/1.0" {
            return Err("update-fetch-http-invalid");
        }
        if status != 200 {
            // تحويل أو خطأ: لا اتباع، لا جسم يُقرأ.
            return Err("update-fetch-http-status");
        }
        let mut content_length: Option<usize> = None;
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (name, value) = line.split_once(':').ok_or("update-fetch-http-invalid")?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            match name.as_str() {
                "content-length" => {
                    let parsed: usize = value.parse().map_err(|_| "update-fetch-http-invalid")?;
                    if content_length.is_some_and(|prev| prev != parsed) {
                        return Err("update-fetch-http-invalid");
                    }
                    content_length = Some(parsed);
                }
                "transfer-encoding" => return Err("update-fetch-chunked-unsupported"),
                "content-encoding" if !value.eq_ignore_ascii_case("identity") => {
                    return Err("update-fetch-encoding-unsupported")
                }
                "location" => return Err("update-fetch-redirect-rejected"),
                _ => {}
            }
        }
        let content_length = content_length.ok_or("update-fetch-http-invalid")?;
        if content_length > max_bytes {
            return Err("update-fetch-oversize");
        }
        let mut body = vec![0u8; content_length];
        stream
            .read_exact(&mut body)
            .map_err(|_| "update-fetch-io-failed")?;
        // بايتات زائدة بعد الجسم المعلن: رد ملتبس يرفض.
        let mut extra = [0u8; 1];
        match stream.read(&mut extra) {
            Ok(0) => Ok(body),
            Ok(_) => Err("update-fetch-http-invalid"),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(body),
            Err(_) => Err("update-fetch-io-failed"),
        }
    }
}

/// غلاف صغير لحل الأسماء حتى يبقى خطأ الحل سببًا
/// ثابتًا واحدًا عند المنادي.
pub(crate) trait ToSocketAddrsWrap {
    fn to_socket_addrs_wrap(&self) -> Option<Vec<std::net::SocketAddr>>;
}

impl ToSocketAddrsWrap for (&str, u16) {
    fn to_socket_addrs_wrap(&self) -> Option<Vec<std::net::SocketAddr>> {
        use std::net::ToSocketAddrs as _;
        self.to_socket_addrs().ok().map(|it| it.collect())
    }
}
