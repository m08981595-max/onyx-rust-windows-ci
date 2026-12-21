// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مفتاح وسائط واستخراج نص — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_rewards/core/engine/publisher/media/helper.h`
//! و`helper.cc`. لا اختبار أصلي مباشر لهذه الوحدة في
//! اللقطة؛ اختبارات أسفل الملف من عندنا على منطق
//! الأصل بفروعه. محلي بحت: مفتاح ناشر وسائط واستخراج
//! من نص وصل محليًا، لا وجهة ولا طلب هنا. ثوابت
//! `static_values.h` (وفيها وجهة oembed خارجية) لم
//! تُترجم قصدًا — لا وجهات عندنا، والفاصل `_` حرفي في
//! تنفيذ الأصل نفسه.
//!
//! ## حدود الربط
//! - نصوص الأصل بايتات `std::string` و`find`/`substr`
//!   بايتية؛ هنا بحث بايتي على `&str` وإرجاع شريحة
//!   منه، فحدود غير صالحة UTF-8 لا توجد في مدخلنا.

/// يقابل `GetMediaKey`: `type_mediaId`، وفارغ إن فرغ
/// أيٌّ منهما.
pub fn get_media_key(media_id: &str, media_type: &str) -> String {
    if media_id.is_empty() || media_type.is_empty() {
        return String::new();
    }

    format!("{media_type}_{media_id}")
}

/// يقابل `ExtractData` بفروعه حرفيًا، بما فيها فرع
/// `match_until` الفارغ الذي يأخذ حتى النهاية.
pub fn extract_data<'a>(data: &'a str, match_after: &str, match_until: &str) -> &'a str {
    let match_after_size = match_after.len();
    let data_size = data.len();

    if data_size < match_after_size {
        return "";
    }

    if let Some(found) = data.find(match_after) {
        let start_pos = found + match_after_size;
        let end_pos = data[start_pos..]
            .find(match_until)
            .map(|offset| start_pos + offset);
        if end_pos != Some(start_pos) {
            if let Some(end_pos) = end_pos {
                if end_pos > start_pos {
                    return &data[start_pos..end_pos];
                } else {
                    // فرع الأصل `substr(start_pos, endPos)`؛
                    // لا يُبلغ لأن endPos >= startPos دائمًا
                    // هنا، ويبقى بمعناه الحرفي احتياطًا.
                    return &data[start_pos..start_pos + end_pos.min(data_size - start_pos)];
                }
            } else {
                return &data[start_pos..];
            }
        } else if match_until.is_empty() {
            return &data[start_pos..];
        }
    }

    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_key_branches() {
        assert_eq!(get_media_key("chan123", "youtube"), "youtube_chan123");
        assert_eq!(get_media_key("", "youtube"), "");
        assert_eq!(get_media_key("chan123", ""), "");
        assert_eq!(get_media_key("", ""), "");
    }

    #[test]
    fn extract_data_branches() {
        // بين علامتين.
        assert_eq!(
            extract_data("a\"id\":\"xyz\",\"b\":1", "\"id\":\"", "\""),
            "xyz"
        );
        // لا علامة نهاية: حتى آخر النص.
        assert_eq!(extract_data("key=value", "key=", ";"), "value");
        // match_until فارغ: حتى آخر النص.
        assert_eq!(extract_data("key=value", "key=", ""), "value");
        // لا علامة بداية.
        assert_eq!(extract_data("key=value", "other=", ";"), "");
        // البيانات أقصر من علامة البداية.
        assert_eq!(extract_data("ke", "key=", ";"), "");
        // نهاية فورية بعد البداية: فارغ.
        assert_eq!(extract_data("key=;x", "key=", ";"), "");
        // أول وقوع لعلامة البداية يحسم.
        assert_eq!(extract_data("k=1;k=2;", "k=", ";"), "1");
    }
}
