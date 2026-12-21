// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/ai_chat/core/common/yt_util.{h,cc}` — ترجمة حرفية
//! إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. اختيار مسار ترجمة يوتيوب وتحليل نص
//! التفريغ، بفروع الأصل وترتيبه، واختبارات تعكس
//! `yt_util_unittest.cc` الأربعة عشر كلها.
//!
//! حدود الربط (عيوب مطابقة صريحة):
//! - `base::JSONReader::ReadAndReturnValueWithError(JSON_PARSE_RFC)`
//!   ليست في اللقطة؛ المحلّل أدناه إعادة تنفيذ صارمة من عقد RFC
//!   الظاهر (لا تعليقات ولا فواصل زائدة)، بحدّ عمق تعشيش 512
//!   حمايةً للمكدس لا يقابله رقم معلن في الأصل، ويرفض الـsurrogate
//!   المنفرد في `\u`؛ ما خرج عن حالات الاختبار غير مُتحقق حرفيًا
//!   قصاد محلّل Chromium. المفاتيح المكررة: الأخير يفوز كما
//!   `base::DictValue::Set`.
//! - `services/data_decoder` (تحليل XML) ليست هنا؛ مدخل
//!   [`parse_youtube_transcript_xml`] شجرة [`XmlNode`] كما يعيدها
//!   `ParseXml` (اسم عنصر وأبناء ونص)، ومنطق التجميع وحده مترجم.
//!   تعليق الترويسة في الأصل يدّعي صيغتي `<transcript>` و
//!   `<timedtext>`، والكود نفسه يعالج `timedtext` فقط؛ نُقل
//!   الكود لا التعليق.
//! - عيب في الأصل محفوظ ببند 19: في قائمة مسارات متعددة يفكّ
//!   `ChooseCaptionTrackUrl` مؤشر `GetIfDict()` بلا فحص داخل
//!   `find_if`، فعنصر غير قاموسي يصله الفحص يوقف العملية؛ هنا
//!   `panic!` موثق ومختبر، لا تخطٍّ هادئ. العنصر الوحيد غير
//!   القاموسي آمن في الأصل (`if (!track)`) ويرجع `None` هنا.
//! - مضيفا يوتيوب ثابتا الأصل كما هما: هما مضيفا صفحة المستخدم
//!   التي يلخّصها المساعد، لا وجهة Brave؛ لا طلب شبكة هنا أصلًا
//!   (الاختيار والتجميع محليان، والجلب عند حدّ الربط).

/// `kYouTubeHosts` (`yt_util.h`): مجموعة ثابتة مرتبة.
pub const YOUTUBE_HOSTS: [&str; 2] = ["m.youtube.com", "www.youtube.com"];

/// عضوية `kYouTubeHosts` (`base::fixed_flat_set::contains`):
/// مطابقة حرفية كاملة، بلا تطبيع حالة أو منفذ.
pub fn is_youtube_host(host: &str) -> bool {
    YOUTUBE_HOSTS.contains(&host)
}

/// عنصر واحد من قائمة `captionTracks` كما يراه الأصل عبر
/// `base::Value::GetIfDict` و`DictValue::FindString`: قاموس
/// بحقوله الثلاثة المستعملة (قيمة غير نصية أو غائبة = `None`
/// كما `FindString`)، أو غير قاموس.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionTrack<'a> {
    Dict {
        kind: Option<&'a str>,
        language_code: Option<&'a str>,
        base_url: Option<&'a str>,
    },
    NonDict,
}

/// `ChooseCaptionTrackUrl(const base::ListValue&)` (`yt_util.cc`):
/// مسار وحيد يُؤخذ كما هو؛ وعند التعدد يُفضَّل الإنجليزي غير
/// المولّد آليًا (`kind != "asr"`)، ثم أي إنجليزي، ثم الأول.
/// غياب `baseUrl` في المختار = `None` بلا رجوع لغيره.
pub fn choose_caption_track_url<'a>(caption_tracks: &[CaptionTrack<'a>]) -> Option<&'a str> {
    if caption_tracks.is_empty() {
        return None;
    }
    let track = if caption_tracks.len() == 1 {
        // When only single track, use that
        match caption_tracks[0] {
            CaptionTrack::Dict { .. } => caption_tracks[0],
            CaptionTrack::NonDict => return None,
        }
    } else {
        // When multiple tracks, favor english (due to ai_chat models),
        // then first english auto-generated track, then settle for
        // anything. TODO(petemill): Consider preferring user's
        // language. (تعليق الأصل)
        let mut chosen = caption_tracks.iter().find(|track| {
            let (kind, language_code) = dict_fields(track);
            if kind == Some("asr") {
                return false;
            }
            language_code == Some("en")
        });
        if chosen.is_none() {
            chosen = caption_tracks
                .iter()
                .find(|track| dict_fields(track).1 == Some("en"));
        }
        match chosen {
            Some(track) => *track,
            None => caption_tracks[0],
        }
    };
    match track {
        CaptionTrack::Dict { base_url, .. } => base_url,
        CaptionTrack::NonDict => None,
    }
}

/// فكّ حقلي الفحص في `find_if` الأصلي، بإيقافه نفسه عند عنصر
/// غير قاموسي (انظر حدّ الربط في رأس الوحدة).
fn dict_fields<'a>(track: &CaptionTrack<'a>) -> (Option<&'a str>, Option<&'a str>) {
    match track {
        CaptionTrack::Dict {
            kind,
            language_code,
            ..
        } => (*kind, *language_code),
        CaptionTrack::NonDict => panic!(
            "yt_util: عنصر captionTracks غير قاموسي في قائمة متعددة؛ \
             الأصل يفكّ GetIfDict() الفارغ داخل find_if فيوقف العملية"
        ),
    }
}

/// `ParseAndChooseCaptionTrackUrl(std::string_view)` (`yt_util.cc`):
/// جسم فارغ أو JSON غير صالح أو جذر غير قاموس أو غياب
/// `captions.playerCaptionsTracklistRenderer.captionTracks`
/// كلها `None`، وإلا اختيار [`choose_caption_track_url`].
pub fn parse_and_choose_caption_track_url(body: &str) -> Option<String> {
    if body.is_empty() {
        return None;
    }
    let root = json::parse(body)?;
    let tracks =
        root.find_by_dotted_path("captions.playerCaptionsTracklistRenderer.captionTracks")?;
    let json::Value::List(items) = tracks else {
        return None;
    };
    let caption_tracks: Vec<CaptionTrack<'_>> = items
        .iter()
        .map(|item| match item {
            json::Value::Dict(_) => CaptionTrack::Dict {
                kind: item.find_string("kind"),
                language_code: item.find_string("languageCode"),
                base_url: item.find_string("baseUrl"),
            },
            _ => CaptionTrack::NonDict,
        })
        .collect();
    choose_caption_track_url(&caption_tracks).map(str::to_string)
}

/// عقدة XML كما يعيدها `data_decoder::ParseXml` في `base::Value`:
/// اسم العنصر وأبناؤه ونصّه المباشر إن وُجد. بنّاءا [`XmlNode::element`]
/// و[`XmlNode::text_element`] لحدّ الربط والاختبارات.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlNode {
    pub name: String,
    pub children: Vec<XmlNode>,
    pub text: Option<String>,
}

impl XmlNode {
    pub fn element(name: &str, children: Vec<XmlNode>) -> Self {
        XmlNode {
            name: name.to_string(),
            children,
            text: None,
        }
    }

    pub fn text_element(name: &str, text: &str) -> Self {
        XmlNode {
            name: name.to_string(),
            children: Vec::new(),
            text: Some(text.to_string()),
        }
    }
}

/// `ParseYoutubeTranscriptXml(const base::Value&)` (`yt_util.cc`):
/// جذر `timedtext` فقط؛ أبناء `body` من نوع `p` بالترتيب، وكل
/// `p` أبناؤه كلهم `s` (وغير فارغ) يُجمع نص أبنائه متصلًا،
/// وإلا يُؤخذ نصّه المباشر؛ والفاصل بين المقاطع مسافة واحدة
/// تسبق كل مقطع بعد أول نص غير فارغ، بمواضع إضافتها في الأصل
/// حرفيًا (فرع `s` يضيفها قبل فحص أي نص، وفرع النص المباشر
/// يضيفها فقط إن وُجد نص).
pub fn parse_youtube_transcript_xml(root: &XmlNode) -> String {
    let mut transcript_text = String::new();
    if root.name != "timedtext" {
        return transcript_text;
    }
    for child in &root.children {
        if child.name != "body" {
            continue;
        }
        for p in &child.children {
            if p.name != "p" {
                continue;
            }
            let all_s = p.children.iter().all(|s| s.name == "s");
            if all_s && !p.children.is_empty() {
                if !transcript_text.is_empty() {
                    transcript_text.push(' ');
                }
                // All children are <s>
                for s in &p.children {
                    if let Some(s_text) = &s.text {
                        transcript_text.push_str(s_text);
                    }
                }
            } else {
                // Not all children are <s>, so treat as direct text
                if let Some(p_text) = &p.text {
                    if !transcript_text.is_empty() {
                        transcript_text.push(' ');
                    }
                    transcript_text.push_str(p_text);
                }
            }
        }
    }
    transcript_text
}

/// محلّل JSON صارم (RFC) بالقدر الذي يحتاجه
/// `ParseAndChooseCaptionTrackUrl`: قيم كاملة الصلاحية، وحقول
/// القاموس بمفاتيح مكررة أخيرها يفوز.
mod json {
    #[derive(Clone, Debug, PartialEq)]
    pub enum Value {
        Null,
        Bool(bool),
        Number,
        String(String),
        List(Vec<Value>),
        Dict(Vec<(String, Value)>),
    }

    impl Value {
        /// `DictValue::FindString`: نصي فقط، وغير القاموس `None`.
        pub fn find_string(&self, key: &str) -> Option<&str> {
            let Value::Dict(entries) = self else {
                return None;
            };
            entries.iter().find_map(|(k, v)| match v {
                Value::String(s) if k == key => Some(s.as_str()),
                _ => None,
            })
        }

        /// `DictValue::FindListByDottedPath` بقدر المسار المستعمل:
        /// كل مقطع قاموس، والأخير قائمة.
        pub fn find_by_dotted_path(&self, path: &str) -> Option<&Value> {
            let mut current = self;
            for segment in path.split('.') {
                let Value::Dict(entries) = current else {
                    return None;
                };
                current = entries
                    .iter()
                    .find_map(|(k, v)| if k == segment { Some(v) } else { None })?;
            }
            match current {
                Value::List(_) => Some(current),
                _ => None,
            }
        }
    }

    const MAX_DEPTH: usize = 512;

    pub fn parse(body: &str) -> Option<Value> {
        let mut parser = Parser {
            bytes: body.as_bytes(),
            pos: 0,
        };
        let value = parser.value(0)?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return None;
        }
        Some(value)
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }

    impl Parser<'_> {
        fn skip_ws(&mut self) {
            while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.pos += 1;
            }
        }

        fn peek(&mut self) -> Option<u8> {
            self.skip_ws();
            self.bytes.get(self.pos).copied()
        }

        fn value(&mut self, depth: usize) -> Option<Value> {
            if depth > MAX_DEPTH {
                return None;
            }
            match self.peek()? {
                b'{' => self.dict(depth),
                b'[' => self.list(depth),
                b'"' => self.string().map(Value::String),
                b't' => self.literal("true", Value::Bool(true)),
                b'f' => self.literal("false", Value::Bool(false)),
                b'n' => self.literal("null", Value::Null),
                b'-' | b'0'..=b'9' => self.number(),
                _ => None,
            }
        }

        fn literal(&mut self, text: &str, value: Value) -> Option<Value> {
            if self.bytes[self.pos..].starts_with(text.as_bytes()) {
                self.pos += text.len();
                Some(value)
            } else {
                None
            }
        }

        fn number(&mut self) -> Option<Value> {
            if self.bytes.get(self.pos) == Some(&b'-') {
                self.pos += 1;
            }
            match self.bytes.get(self.pos) {
                Some(b'0') => self.pos += 1,
                Some(b'1'..=b'9') => {
                    while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                        self.pos += 1;
                    }
                }
                _ => return None,
            }
            if self.bytes.get(self.pos) == Some(&b'.') {
                self.pos += 1;
                if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    return None;
                }
                while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
                self.pos += 1;
                if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                    self.pos += 1;
                }
                if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    return None;
                }
                while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            Some(Value::Number)
        }

        fn string(&mut self) -> Option<String> {
            // المدخل عند علامة الاقتباس الافتتاحية.
            self.pos += 1;
            let mut out = String::new();
            loop {
                let byte = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match byte {
                    b'"' => return Some(out),
                    b'\\' => {
                        let esc = *self.bytes.get(self.pos)?;
                        self.pos += 1;
                        match esc {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'b' => out.push('\u{0008}'),
                            b'f' => out.push('\u{000c}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => out.push(self.unicode_escape()?),
                            _ => return None,
                        }
                    }
                    0x00..=0x1f => return None,
                    _ => {
                        // بايتات UTF-8 متعددة: انسخ الحرف كاملًا.
                        let start = self.pos - 1;
                        let rest = std::str::from_utf8(&self.bytes[start..]).ok()?;
                        let ch = rest.chars().next()?;
                        out.push(ch);
                        self.pos = start + ch.len_utf8();
                    }
                }
            }
        }

        fn hex4(&mut self) -> Option<u32> {
            let mut value = 0u32;
            for _ in 0..4 {
                let digit = (*self.bytes.get(self.pos)? as char).to_digit(16)?;
                value = value * 16 + digit;
                self.pos += 1;
            }
            Some(value)
        }

        fn unicode_escape(&mut self) -> Option<char> {
            let first = self.hex4()?;
            if (0xd800..0xdc00).contains(&first) {
                // surrogate عالٍ: لا بد من زوج منخفض يليه.
                if self.bytes.get(self.pos) != Some(&b'\\')
                    || self.bytes.get(self.pos + 1) != Some(&b'u')
                {
                    return None;
                }
                self.pos += 2;
                let second = self.hex4()?;
                if !(0xdc00..0xe000).contains(&second) {
                    return None;
                }
                let code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                char::from_u32(code)
            } else if (0xdc00..0xe000).contains(&first) {
                None
            } else {
                char::from_u32(first)
            }
        }

        fn list(&mut self, depth: usize) -> Option<Value> {
            self.pos += 1; // [
            let mut items = Vec::new();
            if self.peek()? == b']' {
                self.pos += 1;
                return Some(Value::List(items));
            }
            loop {
                items.push(self.value(depth + 1)?);
                match self.peek()? {
                    b',' => self.pos += 1,
                    b']' => {
                        self.pos += 1;
                        return Some(Value::List(items));
                    }
                    _ => return None,
                }
            }
        }

        fn dict(&mut self, depth: usize) -> Option<Value> {
            self.pos += 1; // {
            let mut entries: Vec<(String, Value)> = Vec::new();
            if self.peek()? == b'}' {
                self.pos += 1;
                return Some(Value::Dict(entries));
            }
            loop {
                if self.peek()? != b'"' {
                    return None;
                }
                let key = self.string()?;
                if self.peek()? != b':' {
                    return None;
                }
                self.pos += 1;
                let value = self.value(depth + 1)?;
                match entries.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1 = value,
                    None => entries.push((key, value)),
                }
                match self.peek()? {
                    b',' => self.pos += 1,
                    b'}' => {
                        self.pos += 1;
                        return Some(Value::Dict(entries));
                    }
                    _ => return None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track<'a>(kind: &'a str, lang: &'a str, url: &'a str) -> CaptionTrack<'a> {
        CaptionTrack::Dict {
            kind: Some(kind),
            language_code: Some(lang),
            base_url: Some(url),
        }
    }

    #[test]
    fn youtube_hosts_are_the_two_original_hosts() {
        assert_eq!(YOUTUBE_HOSTS, ["m.youtube.com", "www.youtube.com"]);
        assert!(is_youtube_host("www.youtube.com"));
        assert!(is_youtube_host("m.youtube.com"));
        assert!(!is_youtube_host("youtube.com"));
        assert!(!is_youtube_host("WWW.YOUTUBE.COM"));
        assert!(!is_youtube_host("www.youtube.com:443"));
    }

    // حالات YTCaptionTrackTest الأربع الأولى حرفيًا.
    #[test]
    fn chooses_en_caption_track_url() {
        let tracks = [
            track("captions", "de", "http://example.com/caption_de.vtt"),
            track("captions", "en", "http://example.com/caption_en.vtt"),
            track("captions", "es", "http://example.com/caption_es.vtt"),
        ];
        assert_eq!(
            choose_caption_track_url(&tracks),
            Some("http://example.com/caption_en.vtt")
        );
    }

    #[test]
    fn prefers_non_asr() {
        let tracks = [
            track("captions", "de", "http://example.com/caption_de.vtt"),
            track("asr", "en", "http://example.com/caption_en_asr.vtt"),
            track("captions", "en", "http://example.com/caption_en.vtt"),
            track("captions", "es", "http://example.com/caption_es.vtt"),
        ];
        assert_eq!(
            choose_caption_track_url(&tracks),
            Some("http://example.com/caption_en.vtt")
        );
    }

    #[test]
    fn prefers_en_if_asr() {
        let tracks = [
            track("captions", "de", "http://example.com/caption_de.vtt"),
            track("asr", "en", "http://example.com/caption_en_asr.vtt"),
            track("captions", "es", "http://example.com/caption_es.vtt"),
        ];
        assert_eq!(
            choose_caption_track_url(&tracks),
            Some("http://example.com/caption_en_asr.vtt")
        );
    }

    #[test]
    fn fallback_to_first() {
        let tracks = [
            track("captions", "de", "http://example.com/caption_de.vtt"),
            track("captions", "ja", "http://example.com/caption_ja.vtt"),
            track("captions", "es", "http://example.com/caption_es.vtt"),
        ];
        assert_eq!(
            choose_caption_track_url(&tracks),
            Some("http://example.com/caption_de.vtt")
        );
    }

    #[test]
    fn empty_and_single_track_edges() {
        assert_eq!(choose_caption_track_url(&[]), None);
        // وحيد غير قاموسي: فرع if (!track) الآمن في الأصل.
        assert_eq!(choose_caption_track_url(&[CaptionTrack::NonDict]), None);
        // وحيد بلا baseUrl، ومتعدد مختاره بلا baseUrl: لا رجوع لغيره.
        let no_url = CaptionTrack::Dict {
            kind: Some("captions"),
            language_code: Some("en"),
            base_url: None,
        };
        assert_eq!(choose_caption_track_url(&[no_url]), None);
        assert_eq!(
            choose_caption_track_url(&[no_url, track("captions", "de", "de-url")]),
            None
        );
        // kind غائب لا يُعامل asr، وlanguageCode غائب لا يطابق en.
        let bare_en = CaptionTrack::Dict {
            kind: None,
            language_code: Some("en"),
            base_url: Some("en-url"),
        };
        assert_eq!(
            choose_caption_track_url(&[track("captions", "de", "de-url"), bare_en]),
            Some("en-url")
        );
    }

    #[test]
    #[should_panic(expected = "غير قاموسي")]
    fn non_dict_in_multi_track_list_panics_like_original() {
        let tracks = [CaptionTrack::NonDict, track("captions", "en", "en-url")];
        let _ = choose_caption_track_url(&tracks);
    }

    #[test]
    fn match_before_non_dict_never_reaches_it() {
        // find_if يقف عند أول مطابق، فلا يصل للعنصر غير القاموسي.
        let tracks = [track("captions", "en", "en-url"), CaptionTrack::NonDict];
        assert_eq!(choose_caption_track_url(&tracks), Some("en-url"));
    }

    // حالات ParseAndGetTrackUrl الست حرفيًا.
    #[test]
    fn parse_and_get_track_url_rejections() {
        assert_eq!(
            parse_and_choose_caption_track_url("\u{89}PNG\r\n\u{1a}\n"),
            None
        );
        assert_eq!(parse_and_choose_caption_track_url("[]"), None);
        assert_eq!(parse_and_choose_caption_track_url("{"), None);
        assert_eq!(
            parse_and_choose_caption_track_url(r#"{"captions": []}"#),
            None
        );
        assert_eq!(
            parse_and_choose_caption_track_url(
                r#"[{"kind":"captions","languageCode":"de","baseUrl":"http://example.com/caption_de.vtt"}]"#
            ),
            None
        );
        assert_eq!(parse_and_choose_caption_track_url(""), None);
        // جذر نصي يرفضه الأصل صراحة، وبقايا بعد الجذر ترفضها RFC.
        assert_eq!(parse_and_choose_caption_track_url(r#""text""#), None);
        assert_eq!(parse_and_choose_caption_track_url("{} {}"), None);
        // captionTracks غير قائمة.
        assert_eq!(
            parse_and_choose_caption_track_url(
                r#"{"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":{}}}}"#
            ),
            None
        );
    }

    #[test]
    fn parse_and_get_track_url_valid_yt_json() {
        let body = r#"{
            "captions": {
              "playerCaptionsTracklistRenderer": {
                "captionTracks": [
                  { "baseUrl": "https://www.example.com/caption1" }
                ]
              }
            }
          }"#;
        assert_eq!(
            parse_and_choose_caption_track_url(body).as_deref(),
            Some("https://www.example.com/caption1")
        );
    }

    #[test]
    fn parse_escapes_and_duplicate_keys_last_wins() {
        let body = r#"{"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[
            {"kind":"captions","languageCode":"en","baseUrl":"first","baseUrl":"https://example.com/a\u0026b\ud83d\ude00"}
        ]}}}"#;
        assert_eq!(
            parse_and_choose_caption_track_url(body).as_deref(),
            Some("https://example.com/a&b\u{1f600}")
        );
        // surrogate منفرد وفاصلة زائدة: رفض RFC.
        assert_eq!(
            parse_and_choose_caption_track_url(r#"{"a":"\ud83d"}"#),
            None
        );
        assert_eq!(parse_and_choose_caption_track_url(r#"{"a":1,}"#), None);
    }

    fn timedtext(body_children: Vec<XmlNode>) -> XmlNode {
        XmlNode::element("timedtext", vec![XmlNode::element("body", body_children)])
    }

    fn p_with_s(parts: &[&str]) -> XmlNode {
        XmlNode::element(
            "p",
            parts
                .iter()
                .map(|text| XmlNode::text_element("s", text))
                .collect(),
        )
    }

    // حالات YTTranscriptTest الأربع حرفيًا.
    #[test]
    fn parse_timedtext_format_with_s() {
        let root = timedtext(vec![
            p_with_s(&["First", " part", " of", " text."]),
            p_with_s(&["Second", " part", " of", " text."]),
        ]);
        assert_eq!(
            parse_youtube_transcript_xml(&root),
            "First part of text. Second part of text."
        );
    }

    #[test]
    fn parse_timedtext_format_direct_text() {
        let root = timedtext(vec![
            XmlNode::text_element("p", "First line of text."),
            XmlNode::text_element("p", "Second line of text."),
            XmlNode::text_element("p", "Third line of text."),
        ]);
        assert_eq!(
            parse_youtube_transcript_xml(&root),
            "First line of text. Second line of text. Third line of text."
        );
    }

    #[test]
    fn parse_empty_and_invalid_format() {
        assert_eq!(parse_youtube_transcript_xml(&timedtext(vec![])), "");
        let invalid = XmlNode::element("invalid", vec![XmlNode::text_element("text", "Some text")]);
        assert_eq!(parse_youtube_transcript_xml(&invalid), "");
        // صيغة <transcript> التي يدّعيها تعليق الترويسة لا يعالجها الكود.
        let transcript =
            XmlNode::element("transcript", vec![XmlNode::text_element("text", "hello")]);
        assert_eq!(parse_youtube_transcript_xml(&transcript), "");
    }

    #[test]
    fn transcript_mixed_and_empty_segments_keep_original_spacing() {
        // p مختلط الأبناء يقع في فرع النص المباشر، وp بلا نص يُتخطى
        // بلا فاصل، وp أبناؤه s بلا نص يضيف فاصل الأصل قبل الفحص.
        let mixed = XmlNode {
            name: "p".to_string(),
            children: vec![XmlNode::text_element("s", "ignored")],
            text: Some("direct".to_string()),
        };
        // mixed أبناؤه كلهم s فعلًا فيدخل فرع s؛ ابن غير s يقلبه مباشرًا.
        let mixed = XmlNode {
            children: vec![
                XmlNode::text_element("s", "ignored"),
                XmlNode::text_element("w", "x"),
            ],
            ..mixed
        };
        let empty_p = XmlNode::element("p", vec![]);
        let s_without_text = XmlNode::element(
            "p",
            vec![XmlNode {
                name: "s".to_string(),
                children: vec![],
                text: None,
            }],
        );
        let root = timedtext(vec![
            XmlNode::text_element("p", "one"),
            empty_p,
            mixed,
            s_without_text,
        ]);
        assert_eq!(parse_youtube_transcript_xml(&root), "one direct ");
    }
}
