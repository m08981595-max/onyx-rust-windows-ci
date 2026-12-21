// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/ntp_background_images/browser/sponsored_content/
//! ntp_sponsored_content_source_util.{h,cc}` — ترجمة حرفية إلى
//! Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. حارس مسار طلب المحتوى المموّل:
//! الطلب محصور في مجلد إبداع الحملة أو أبنائه منعًا لتجاوز
//! المسار (path traversal)، بفروع الأصل وترتيبه، واختبارات
//! تعكس `ntp_sponsored_content_source_util_unittest.cc` السبع.
//!
//! حدود الربط (عيوب مطابقة صريحة):
//! - `base::FilePath` ليست في اللقطة؛ المسارات هنا سلاسل UTF-8
//!   بفاصل `/` (POSIX) بمكوّنات حرفية: `ReferencesParent` أي
//!   مكوّن `..`، و`DirName`/`BaseName`/`IsParent` بمقارنة
//!   مكوّنات. فاصل ويندوز `\` وترميز المسار الأصلي و`Normalize
//!   PathSeparators` على ويندوز غير مترجمة. مسار طلب مطلق لا
//!   يُعدّ داخل اسم مجلد إبداع نسبي أبدًا (رفض آمن؛ حالة لا
//!   تغطيها اختبارات الأصل).
//! - `Campaign`/`Creative` الكاملان (`new_tab_takeover/
//!   ntp_sponsored_content_data.h`) لم يُترجما بعد؛ هنا الحقل
//!   الوحيد الذي تستهلكه هذه الوحدة (`Creative::file_path`)
//!   باسمين مسبوقين حتى لا يُدّعى غير ذلك، وبقية بيانات
//!   الحملات ومواقعها ومصادرها عيب مطابقة قائم في رأس المكتبة.
//! - `ReadFileToString`: غياب الملف في الأصل
//!   `DUMP_WILL_BE_NOTREACHED` إيقاف فوري (هنا `panic!` مختبر
//!   ببند 19)، وفشل القراءة `None`؛ والمحتوى غير UTF-8 يرجع
//!   `None` هنا بينما `std::string` الأصلية تحمل بايتات خام.
//! - محلي فقط: لا وجهة شبكة هنا؛ الملفات من مكوّن مثبّت على
//!   الجهاز، ومصدر المكوّن نفسه خارج هذه الوحدة.

use std::path::Path;

/// الحقل المستهلك من `Creative` في هذه الوحدة فقط (رأس الوحدة).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SponsoredCreative {
    pub file_path: String,
}

/// الحقل المستهلك من `Campaign` في هذه الوحدة فقط (رأس الوحدة).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SponsoredCampaign {
    pub creatives: Vec<SponsoredCreative>,
}

/// مكوّنات مسار POSIX الحرفية بلا فواصل فارغة، وعلم الإطلاق.
fn components(path: &str) -> (bool, Vec<&str>) {
    (
        path.starts_with('/'),
        path.split('/').filter(|part| !part.is_empty()).collect(),
    )
}

/// `base::FilePath::ReferencesParent`: أي مكوّن `..`.
fn references_parent(path: &str) -> bool {
    components(path).1.contains(&"..")
}

/// `base::FilePath::DirName` بقدر ما تحتاجه الوحدة: بلا مجلد
/// أب = `.`، وجذر المطلق = `/`.
fn dir_name(path: &str) -> String {
    let (absolute, parts) = components(path);
    if parts.len() <= 1 {
        return if absolute {
            "/".to_string()
        } else {
            ".".to_string()
        };
    }
    let joined = parts[..parts.len() - 1].join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// `base::FilePath::BaseName`: آخر مكوّن، والفارغ فارغ،
/// والجذر `/`.
fn base_name(path: &str) -> String {
    let (absolute, parts) = components(path);
    match parts.last() {
        Some(part) => part.to_string(),
        None if absolute => "/".to_string(),
        None => String::new(),
    }
}

/// `IsPathWithinParentDir` (`ntp_sponsored_content_source_util.cc`):
/// مجلد الطلب هو مجلد الإبداع الأب نفسه أو مجلد فرعي منه،
/// بمقارنة مكوّنات وبنفس الإطلاق.
fn is_path_within_parent_dir(parent_creative_dir: &str, request_dir: &str) -> bool {
    if parent_creative_dir == request_dir {
        return true;
    }
    let (parent_absolute, parent_parts) = components(parent_creative_dir);
    let (request_absolute, request_parts) = components(request_dir);
    parent_absolute == request_absolute
        && request_parts.len() > parent_parts.len()
        && request_parts[..parent_parts.len()] == parent_parts[..]
}

/// `MaybeGetChildCreativeSubdirectories`: مكوّنات مجلد الطلب
/// بعد بادئة مجلد الإبداع الأب؛ الفشل (تجاوز) = `None` ويكمل
/// المستدعي بلا إلحاق كما الأصل حرفيًا.
fn maybe_get_child_creative_subdirectories(
    parent_creative_dir: &str,
    request_dir: &str,
) -> Option<Vec<String>> {
    let (parent_absolute, parent_parts) = components(parent_creative_dir);
    let (request_absolute, request_parts) = components(request_dir);
    if parent_absolute != request_absolute
        || request_parts.len() < parent_parts.len()
        || request_parts[..parent_parts.len()] != parent_parts[..]
    {
        // Path traversal, deny access. (تعليق الأصل؛ والمستدعي
        // مع ذلك يكمل بلا مجلدات فرعية كما في كوده)
        return None;
    }
    Some(
        request_parts[parent_parts.len()..]
            .iter()
            .map(|part| part.to_string())
            .collect(),
    )
}

/// `base::FilePath::Append` بفاصل `/`: إلحاق بمجلد `.` يعطي
/// المكوّن وحده، وبجذر `/` يعطي مسارًا مطلقًا.
fn append_path(base: &str, part: &str) -> String {
    if base.is_empty() || base == "." {
        part.to_string()
    } else if base.ends_with('/') {
        format!("{base}{part}")
    } else {
        format!("{base}/{part}")
    }
}

/// `ReadFileToString(const base::FilePath&)`:
/// غياب الملف إيقاف الأصل الفوري، وفشل القراءة `None`.
pub fn read_file_to_string(path: &Path) -> Option<String> {
    if !path.exists() {
        // SCOPED_CRASH_KEY_STRING64("Issue55874", ...) ثم
        // DUMP_WILL_BE_NOTREACHED() في الأصل.
        panic!(
            "ntp_sponsored_content_source_util: ملف مفقود {}؛ \
             الأصل DUMP_WILL_BE_NOTREACHED",
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
    }
    std::fs::read_to_string(path).ok()
}

/// `MaybeGetFilePathForRequestPath` (`ntp_sponsored_content_
/// source_util.cc`): حصر طلب الملف في مجلد إبداع إحدى الحملات
/// أو أبنائه. طلب يشير للأب (`..`) مرفوض فورًا، ومسار إبداع
/// يشير للأب إيقاف `CHECK` كما الأصل، ولا مطابقة = `None`.
pub fn maybe_get_file_path_for_request_path(
    request_path: &str,
    campaigns: &[SponsoredCampaign],
) -> Option<String> {
    if references_parent(request_path) {
        // Path traversal, deny access.
        return None;
    }

    let request_dir = dir_name(request_path);
    let request_file = base_name(request_path);

    for campaign in campaigns {
        for creative in &campaign.creatives {
            assert!(
                !references_parent(&creative.file_path),
                "ntp_sponsored_content_source_util: CHECK(!creative.file_path.ReferencesParent())"
            );

            let mut creative_dir = dir_name(&creative.file_path);
            let parent_creative_dir = base_name(&creative_dir);

            if !is_path_within_parent_dir(&parent_creative_dir, &request_dir) {
                continue;
            }

            if let Some(child_creative_subdirectories) =
                maybe_get_child_creative_subdirectories(&parent_creative_dir, &request_dir)
            {
                for subdirectory in &child_creative_subdirectories {
                    creative_dir = append_path(&creative_dir, subdirectory);
                }
            }

            creative_dir = append_path(&creative_dir, &request_file);

            // NormalizePathSeparators على POSIX بلا تغيير.
            return Some(creative_dir);
        }
    }

    // Path traversal, deny access.
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATIVE_FILE_PATH: &str = "path/to/creative/index.html";

    fn campaigns() -> Vec<SponsoredCampaign> {
        vec![SponsoredCampaign {
            creatives: vec![SponsoredCreative {
                file_path: CREATIVE_FILE_PATH.to_string(),
            }],
        }]
    }

    // حالات NTPSponsoredSourceUtilTest السبع حرفيًا.
    #[test]
    fn get_file_path_when_request_references_creative_directory() {
        assert_eq!(
            maybe_get_file_path_for_request_path("creative/styles.css", &campaigns()).as_deref(),
            Some("path/to/creative/styles.css")
        );
        assert_eq!(
            maybe_get_file_path_for_request_path("creative/スタイル.css", &campaigns()).as_deref(),
            Some("path/to/creative/スタイル.css")
        );
    }

    #[test]
    fn get_file_path_when_request_references_child_creative_directory() {
        assert_eq!(
            maybe_get_file_path_for_request_path("creative/subdirectory/image.png", &campaigns())
                .as_deref(),
            Some("path/to/creative/subdirectory/image.png")
        );
        assert_eq!(
            maybe_get_file_path_for_request_path(
                "creative/multiple/subdirectories/image.png",
                &campaigns()
            )
            .as_deref(),
            Some("path/to/creative/multiple/subdirectories/image.png")
        );
    }

    #[test]
    fn no_file_path_for_another_creative_directory() {
        assert_eq!(
            maybe_get_file_path_for_request_path(
                "path/to/another_creative/styles.css",
                &campaigns()
            ),
            None
        );
    }

    #[test]
    fn no_file_path_for_creative_directory_without_file() {
        assert_eq!(
            maybe_get_file_path_for_request_path("path/to/creative/", &campaigns()),
            None
        );
        assert_eq!(
            maybe_get_file_path_for_request_path("path/to/creative", &campaigns()),
            None
        );
    }

    #[test]
    fn no_file_path_for_parent_directory_references() {
        for request in [
            "../path/to/creative/styles.css",
            "./path/to/creative/styles.css",
            " /path/to/creative/styles.css",
            "\n/path/to/creative/styles.css",
            "\r/path/to/creative/styles.css",
            "\t/path/to/creative/styles.css",
            "creative/../styles.css",
            "creative/sub/../../etc/passwd",
        ] {
            assert_eq!(
                maybe_get_file_path_for_request_path(request, &campaigns()),
                None,
                "{request:?}"
            );
        }
    }

    #[test]
    fn no_file_path_for_malformed_or_empty_request() {
        assert_eq!(
            maybe_get_file_path_for_request_path("::malformed_path_to_nowhere::", &campaigns()),
            None
        );
        assert_eq!(maybe_get_file_path_for_request_path("", &campaigns()), None);
        assert_eq!(
            maybe_get_file_path_for_request_path("creative/styles.css", &[]),
            None
        );
    }

    #[test]
    fn absolute_creative_dir_is_preserved_and_first_match_wins() {
        let campaigns = vec![
            SponsoredCampaign {
                creatives: vec![SponsoredCreative {
                    file_path: "/installed/dir/other/index.html".to_string(),
                }],
            },
            SponsoredCampaign {
                creatives: vec![SponsoredCreative {
                    file_path: "/installed/dir/creative/index.html".to_string(),
                }],
            },
        ];
        assert_eq!(
            maybe_get_file_path_for_request_path("creative/app.js", &campaigns).as_deref(),
            Some("/installed/dir/creative/app.js")
        );
        // طلب مطلق لا يدخل اسم مجلد نسبيًا (رفض آمن موثق).
        assert_eq!(
            maybe_get_file_path_for_request_path("/creative/app.js", &campaigns),
            None
        );
    }

    #[test]
    #[should_panic(expected = "ReferencesParent")]
    fn creative_path_referencing_parent_panics_like_check() {
        let campaigns = vec![SponsoredCampaign {
            creatives: vec![SponsoredCreative {
                file_path: "path/../creative/index.html".to_string(),
            }],
        }];
        let _ = maybe_get_file_path_for_request_path("creative/styles.css", &campaigns);
    }

    #[test]
    fn read_file_to_string_round_trip_and_directory() {
        let dir = std::env::temp_dir().join(format!(
            "onyx-ntp-sponsored-util-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("index.html");
        std::fs::write(&file, "<html>local</html>").expect("write");
        assert_eq!(
            read_file_to_string(&file).as_deref(),
            Some("<html>local</html>")
        );
        // مجلد موجود لكن قراءته كملف تفشل: None كما الأصل.
        assert_eq!(read_file_to_string(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[should_panic(expected = "DUMP_WILL_BE_NOTREACHED")]
    fn read_file_to_string_missing_file_panics_like_original() {
        let missing = std::env::temp_dir().join("onyx-ntp-sponsored-util-missing-xyz.html");
        let _ = std::fs::remove_file(&missing);
        let _ = read_file_to_string(&missing);
    }
}
