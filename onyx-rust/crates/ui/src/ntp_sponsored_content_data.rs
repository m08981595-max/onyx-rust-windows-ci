// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! بيانات محتوى NTP المموّل (New Tab Takeover) —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/ntp_background_images/browser/sponsored_content/new_tab_takeover/ntp_sponsored_content_data.h`
//! - `components/ntp_background_images/browser/sponsored_content/new_tab_takeover/ntp_sponsored_content_data.cc`
//! - تعدادا حملة/قياس الإعلان من
//!   `components/brave_ads/core/mojom/brave_ads.mojom`
//!
//! تحليل/تصفية قاموس مكوّن محلي بحت بترتيب الأصل
//! وحراس مساره؛ جلب المكوّن/الحملات من خادم بوابته
//! خدمتنا الخاصة، لا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::DictValue` شجرة [`DictValue`] القائمة
//!   في [`crate::ntp_data`]؛ البحث بالنقطة
//!   (`FindIntByDottedPath`) مفكك هنا بنفس المعنى.
//! - `base::FilePath` مسارات نصية و`PathExists`
//!   حدّ مضيف؛ تطبيع الفواصل ورفض `:` والأبوي
//!   والمطلق والشبكي كما الأصل، و`DUMP_WILL_BE_
//!   NOTREACHED` عند ملف مفقود/creative غائب أثر
//!   حدّ لا إيقاف (الأصل يعود `false`/`nullptr`
//!   بعده في مسار التصفية/البحث).
//! - `ShouldSupportUrl` (علم `ENABLE_BRAVE_ADS`)
//!   حدّ محقون؛ بلا إعلانات يمر الرابط كما فرع
//!   الأصل بلا العلم.
//! - `Uuid::GenerateRandomV4` حدّ مضيف لمعرّف
//!   الخلفية.

use crate::ntp_browser::{
    ALT_KEY, CAMPAIGNS_KEY, CAMPAIGN_ID_KEY, CAMPAIGN_METRICS_KEY, CAMPAIGN_TYPE_KEY,
    COMPANY_NAME_KEY, CREATIVE_INSTANCE_ID_KEY, DESTINATION_URL_KEY, IMAGE_KEY, IMAGE_PATH_KEY,
    IS_BACKGROUND_KEY, IS_SPONSORED_KEY, LOGO_KEY, NEW_TAB_TAKEOVER_WALLPAPER_HOST,
    SCHEMA_VERSION_KEY, SHOULD_DISPLAY_NEW_TAB_TAKEOVER_DISCLOSURE_KEY, SPONSORED_IMAGES_PATH,
    WALLPAPER_FILE_PATH_KEY, WALLPAPER_FOCAL_POINT_X_KEY, WALLPAPER_FOCAL_POINT_Y_KEY,
    WALLPAPER_ID_KEY, WALLPAPER_METRIC_TYPE_KEY, WALLPAPER_TYPE_KEY, WALLPAPER_URL_KEY,
};
use crate::ntp_data::{DictValue, OrderedDict, CHROME_UI_SCHEME};

pub const K_STATIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE: &str = "image";
pub const K_DYNAMIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE: &str = "richMedia";

const K_EXPECTED_SCHEMA_VERSION: i32 = 2;
const K_EXPECTED_CAMPAIGN_VERSION: i32 = 1;

const K_CAMPAIGN_VERSION_KEY: &str = "version";
const K_CREATIVE_SETS_KEY: &str = "creativeSets";
const K_CREATIVE_SET_ID_KEY: &str = "creativeSetId";
const K_CREATIVES_KEY: &str = "creatives";
const K_CREATIVE_INSTANCE_ID_KEY: &str = "creativeInstanceId";
const K_CREATIVE_COMPANY_NAME_KEY: &str = "companyName";
const K_CREATIVE_ALT_KEY: &str = "alt";
const K_CREATIVE_TARGET_URL_KEY: &str = "targetUrl";
const K_WALLPAPER_KEY: &str = "wallpaper";
const K_STATIC_RELATIVE_URL_KEY: &str = "relativeUrl";
const K_STATIC_FOCAL_POINT_X_KEY: &str = "focalPoint.x";
const K_STATIC_FOCAL_POINT_Y_KEY: &str = "focalPoint.y";
const K_STATIC_BUTTON_IMAGE_RELATIVE_URL_KEY: &str = "button.image.relativeUrl";
const K_DYNAMIC_RELATIVE_URL_KEY: &str = "relativeUrl";

/// `kNTPDynamicNewTabTakeoverUrl` من ثوابت WebUI.
pub const K_NTP_DYNAMIC_NEW_TAB_TAKEOVER_URL: &str = "chrome-untrusted://new-tab-takeover/";

/// يقابل `mojom::NewTabPageAdMetricType` بقيمه.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum NewTabPageAdMetricType {
    #[default]
    Undefined = 0,
    Disabled = 1,
    Confirmation = 2,
}

/// يقابل `mojom::NewTabPageAdCampaignType` بقيمه.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum NewTabPageAdCampaignType {
    #[default]
    Undefined = 0,
    Free = 1,
    Paid = 2,
    Barter = 3,
    MakeGood = 4,
    House = 5,
    Cause = 6,
    Fixed = 7,
    Trial = 8,
    Preemptive = 9,
    Affiliate = 10,
    Survey = 11,
    Product = 12,
}

/// يقابل `Logo` بحقوله.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Logo {
    pub image_file: String,
    pub image_url: String,
    pub alt_text: String,
    pub destination_url: String,
    pub company_name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WallpaperType {
    #[default]
    StaticNewTabTakeover,
    DynamicNewTabTakeover,
}

/// يقابل `Creative` بحقوله؛ الافتراضي metric
/// `kConfirmation` كما الرأس.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creative {
    pub wallpaper_type: WallpaperType,
    pub url: String,
    pub file_path: String,
    pub focal_point: (i32, i32),
    pub creative_instance_id: String,
    pub metric_type: NewTabPageAdMetricType,
    pub logo: Logo,
}

impl Default for Creative {
    fn default() -> Self {
        Self {
            wallpaper_type: WallpaperType::default(),
            url: String::new(),
            file_path: String::new(),
            focal_point: (0, 0),
            creative_instance_id: String::new(),
            metric_type: NewTabPageAdMetricType::Confirmation,
            logo: Logo::default(),
        }
    }
}

impl Creative {
    // For unit test. (تعليق الأصل)
    pub fn for_test(
        wallpaper_type: WallpaperType,
        file_path: &str,
        point: (i32, i32),
        test_logo: Logo,
        creative_instance_id: &str,
    ) -> Self {
        Self {
            wallpaper_type,
            file_path: file_path.to_string(),
            focal_point: point,
            creative_instance_id: creative_instance_id.to_string(),
            logo: test_logo,
            ..Self::default()
        }
    }
}

/// يقابل `Campaign`؛ الافتراضي نوع `kUndefined`
/// كما الرأس.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Campaign {
    pub id: String,
    pub campaign_type: NewTabPageAdCampaignType,
    pub creatives: Vec<Creative>,
}

impl Campaign {
    pub fn is_valid(&self) -> bool {
        !self.creatives.is_empty()
    }
}

/// إسقاط `mojom::NewTabPageAdInfo` المستعمل هنا.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTabPageAdInfo {
    pub placement_id: String,
    pub creative_instance_id: String,
    pub campaign_id: String,
}

/// حدّ مضيف الملفات والروابط والUUID.
pub trait SponsoredContentBoundary {
    /// يقابل `base::PathExists`.
    fn path_exists(&self, path: &str) -> bool;
    /// يقابل `brave_ads::ShouldSupportUrl` عند تفعيل
    /// الإعلانات؛ الافتراضي تمرير كما فرع بلا علم.
    fn should_support_url(&self, _url: &str) -> bool {
        true
    }
    /// يقابل `Uuid::GenerateRandomV4().AsLowercaseString()`.
    fn generate_uuid(&mut self) -> String;
    /// يقابل `DUMP_WILL_BE_NOTREACHED` كأثر حدّ.
    fn dump_will_be_not_reached(&mut self, _reason: &str) {}
}

fn dict_get<'a>(dict: &'a [(String, DictValue)], key: &str) -> Option<&'a DictValue> {
    dict.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn find_string<'a>(dict: &'a [(String, DictValue)], key: &str) -> Option<&'a str> {
    match dict_get(dict, key) {
        Some(DictValue::String(value)) => Some(value),
        _ => None,
    }
}

fn find_int(dict: &[(String, DictValue)], key: &str) -> Option<i32> {
    match dict_get(dict, key) {
        Some(DictValue::Int(value)) => Some(*value),
        _ => None,
    }
}

fn find_dict<'a>(dict: &'a [(String, DictValue)], key: &str) -> Option<&'a [(String, DictValue)]> {
    match dict_get(dict, key) {
        Some(DictValue::Dict(value)) => Some(value),
        _ => None,
    }
}

fn find_list<'a>(dict: &'a [(String, DictValue)], key: &str) -> Option<&'a [DictValue]> {
    match dict_get(dict, key) {
        Some(DictValue::List(value)) => Some(value),
        _ => None,
    }
}

fn find_by_dotted_path<'a>(
    dict: &'a [(String, DictValue)],
    dotted_path: &str,
) -> Option<&'a DictValue> {
    let mut current = dict;
    let mut parts = dotted_path.split('.').peekable();
    while let Some(part) = parts.next() {
        let value = dict_get(current, part)?;
        if parts.peek().is_none() {
            return Some(value);
        }
        match value {
            DictValue::Dict(next) => current = next,
            _ => return None,
        }
    }
    None
}

fn find_string_by_dotted_path<'a>(
    dict: &'a [(String, DictValue)],
    dotted_path: &str,
) -> Option<&'a str> {
    match find_by_dotted_path(dict, dotted_path) {
        Some(DictValue::String(value)) => Some(value),
        _ => None,
    }
}

fn find_int_by_dotted_path(dict: &[(String, DictValue)], dotted_path: &str) -> Option<i32> {
    match find_by_dotted_path(dict, dotted_path) {
        Some(DictValue::Int(value)) => Some(*value),
        _ => None,
    }
}

// Normalizes `relative_url` to a `FilePath` and validates that it is a
// valid relative path. Returns `std::nullopt` otherwise. (تعليق الأصل)
fn maybe_normalize_relative_url(relative_url: &str) -> Option<String> {
    if relative_url.contains(':') {
        // Windows alternate data streams are not supported.
        return None;
    }
    let normalized = relative_url.replace('\\', "/");
    let references_parent = normalized.split('/').any(|component| component == "..");
    let is_absolute = normalized.starts_with('/');
    let is_network = normalized.starts_with("//");
    if references_parent || is_absolute || is_network {
        // Path traversal, absolute or network paths are not supported.
        return None;
    }
    Some(normalized)
}

fn append_path(installed_dir: &str, relative: &str) -> String {
    if installed_dir.is_empty() {
        relative.to_string()
    } else if installed_dir.ends_with('/') {
        format!("{installed_dir}{relative}")
    } else {
        format!("{installed_dir}/{relative}")
    }
}

fn wallpaper_type_to_string(wallpaper_type: WallpaperType) -> Option<&'static str> {
    match wallpaper_type {
        WallpaperType::StaticNewTabTakeover => Some(K_STATIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE),
        WallpaperType::DynamicNewTabTakeover => Some(K_DYNAMIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE),
    }
}

fn parse_campaign_type(campaign_type: &str) -> NewTabPageAdCampaignType {
    // Campaigns predating this field, or carrying a type this browser
    // version does not yet recognize, are treated as paid. (تعليق الأصل)
    match campaign_type {
        "free" => NewTabPageAdCampaignType::Free,
        "paid" => NewTabPageAdCampaignType::Paid,
        "barter" => NewTabPageAdCampaignType::Barter,
        "make_good" => NewTabPageAdCampaignType::MakeGood,
        "house" => NewTabPageAdCampaignType::House,
        "cause" => NewTabPageAdCampaignType::Cause,
        "fixed" => NewTabPageAdCampaignType::Fixed,
        "trial" => NewTabPageAdCampaignType::Trial,
        "preemptive" => NewTabPageAdCampaignType::Preemptive,
        "affiliate" => NewTabPageAdCampaignType::Affiliate,
        "survey" => NewTabPageAdCampaignType::Survey,
        "product" => NewTabPageAdCampaignType::Product,
        _ => NewTabPageAdCampaignType::Paid,
    }
}

fn maybe_parse_campaign<B: SponsoredContentBoundary>(
    boundary: &B,
    dict: &[(String, DictValue)],
    installed_dir: &str,
) -> Option<Campaign> {
    let mut campaign = Campaign::default();

    if find_int(dict, K_CAMPAIGN_VERSION_KEY) != Some(K_EXPECTED_CAMPAIGN_VERSION) {
        return None;
    }

    // Campaign ID is required.
    campaign.id = find_string(dict, CAMPAIGN_ID_KEY)?.to_string();

    campaign.campaign_type = NewTabPageAdCampaignType::Paid;
    if let Some(campaign_type) = find_string(dict, CAMPAIGN_TYPE_KEY) {
        campaign.campaign_type = parse_campaign_type(campaign_type);
    }

    let mut metric_type = NewTabPageAdMetricType::Confirmation;
    if let Some(metrics) = find_string(dict, CAMPAIGN_METRICS_KEY) {
        if metrics == "disabled" {
            metric_type = NewTabPageAdMetricType::Disabled;
        } else if metrics == "confirmation" {
            metric_type = NewTabPageAdMetricType::Confirmation;
        }
    }

    // Creative sets are required.
    let creative_sets = find_list(dict, K_CREATIVE_SETS_KEY)?;

    for creative_set_value in creative_sets {
        let DictValue::Dict(creative_set_dict) = creative_set_value else {
            // Invalid creative set.
            continue;
        };
        // Creative set ID is required.
        if find_string(creative_set_dict, K_CREATIVE_SET_ID_KEY).is_none() {
            continue;
        }
        // Creative are required.
        let Some(creatives) = find_list(creative_set_dict, K_CREATIVES_KEY) else {
            continue;
        };

        for creative_value in creatives {
            let mut creative = Creative::default();
            let DictValue::Dict(creative_dict) = creative_value else {
                // Invalid creative.
                continue;
            };
            // Creative instance ID is required.
            let Some(creative_instance_id) = find_string(creative_dict, K_CREATIVE_INSTANCE_ID_KEY)
            else {
                continue;
            };
            creative.creative_instance_id = creative_instance_id.to_string();
            // Company name is required.
            let Some(company_name) = find_string(creative_dict, K_CREATIVE_COMPANY_NAME_KEY) else {
                continue;
            };
            creative.logo.company_name = company_name.to_string();
            // Alt is required.
            let Some(alt) = find_string(creative_dict, K_CREATIVE_ALT_KEY) else {
                continue;
            };
            creative.logo.alt_text = alt.to_string();
            // Target URL is required.
            let Some(target_url) = find_string(creative_dict, K_CREATIVE_TARGET_URL_KEY) else {
                continue;
            };
            creative.logo.destination_url = target_url.to_string();
            if !boundary.should_support_url(&creative.logo.destination_url) {
                // Target URL is not supported.
                continue;
            }

            // Wallpaper is required.
            let Some(wallpaper_dict) = find_dict(creative_dict, K_WALLPAPER_KEY) else {
                continue;
            };
            // Wallpaper type is required.
            let Some(wallpaper_type) = find_string(wallpaper_dict, WALLPAPER_TYPE_KEY) else {
                continue;
            };

            if wallpaper_type == K_STATIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE {
                // Static new tab takeover.
                creative.wallpaper_type = WallpaperType::StaticNewTabTakeover;
                // Relative url is required.
                let Some(relative_url) = find_string(wallpaper_dict, K_STATIC_RELATIVE_URL_KEY)
                else {
                    continue;
                };
                let Some(relative_file_path) = maybe_normalize_relative_url(relative_url) else {
                    // Path traversal or invalid path, deny access.
                    continue;
                };
                creative.file_path = append_path(installed_dir, &relative_file_path);
                creative.url = format!(
                    "{CHROME_UI_SCHEME}://{NEW_TAB_TAKEOVER_WALLPAPER_HOST}/{relative_url}"
                );

                // Focal point (optional).
                creative.focal_point = (
                    find_int_by_dotted_path(wallpaper_dict, K_STATIC_FOCAL_POINT_X_KEY)
                        .unwrap_or(0),
                    find_int_by_dotted_path(wallpaper_dict, K_STATIC_FOCAL_POINT_Y_KEY)
                        .unwrap_or(0),
                );

                // Button. Relative url is required.
                let Some(button_image_relative_url) = find_string_by_dotted_path(
                    wallpaper_dict,
                    K_STATIC_BUTTON_IMAGE_RELATIVE_URL_KEY,
                ) else {
                    continue;
                };
                let Some(relative_button_image_path) =
                    maybe_normalize_relative_url(button_image_relative_url)
                else {
                    continue;
                };
                creative.logo.image_file = append_path(installed_dir, &relative_button_image_path);
                creative.logo.image_url = format!(
                    "{CHROME_UI_SCHEME}://{NEW_TAB_TAKEOVER_WALLPAPER_HOST}/{button_image_relative_url}"
                );
            } else if wallpaper_type == K_DYNAMIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE {
                // Dynamic new tab takeover.
                creative.wallpaper_type = WallpaperType::DynamicNewTabTakeover;
                let Some(relative_url) = find_string(wallpaper_dict, K_DYNAMIC_RELATIVE_URL_KEY)
                else {
                    continue;
                };
                let Some(relative_file_path) = maybe_normalize_relative_url(relative_url) else {
                    continue;
                };
                creative.file_path = append_path(installed_dir, &relative_file_path);
                creative.url = format!("{K_NTP_DYNAMIC_NEW_TAB_TAKEOVER_URL}{relative_url}");
            } else {
                // Unknown wallpaper type.
                continue;
            }

            creative.metric_type = metric_type;
            campaign.creatives.push(creative);
        }
    }

    if campaign.creatives.is_empty() {
        // At least one creative is required.
        return None;
    }

    Some(campaign)
}

fn creative_file_by_relative_url_exists<B: SponsoredContentBoundary>(
    boundary: &mut B,
    relative_url: &str,
    installed_dir: &str,
    installed_dir_exists: bool,
) -> bool {
    let Some(relative_file_path) = maybe_normalize_relative_url(relative_url) else {
        // Path traversal or invalid path, deny access.
        return false;
    };
    if !installed_dir_exists {
        return false;
    }
    if boundary.path_exists(&append_path(installed_dir, &relative_file_path)) {
        return true;
    }
    boundary.dump_will_be_not_reached("Creative file is missing when the component loads");
    false
}

fn creative_files_exist<B: SponsoredContentBoundary>(
    boundary: &mut B,
    creative_dict: &[(String, DictValue)],
    installed_dir: &str,
    installed_dir_exists: bool,
) -> bool {
    let Some(wallpaper) = find_dict(creative_dict, K_WALLPAPER_KEY) else {
        return true;
    };
    let Some(wallpaper_type) = find_string(wallpaper, WALLPAPER_TYPE_KEY) else {
        return true;
    };

    if wallpaper_type == K_DYNAMIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE {
        if let Some(dynamic_relative_url) = find_string(wallpaper, K_DYNAMIC_RELATIVE_URL_KEY) {
            let dynamic_relative_url = dynamic_relative_url.to_string();
            if !creative_file_by_relative_url_exists(
                boundary,
                &dynamic_relative_url,
                installed_dir,
                installed_dir_exists,
            ) {
                return false;
            }
        }
    } else if wallpaper_type == K_STATIC_NEW_TAB_TAKEOVER_WALLPAPER_TYPE {
        if let Some(static_relative_url) =
            find_string_by_dotted_path(wallpaper, K_STATIC_RELATIVE_URL_KEY)
        {
            let static_relative_url = static_relative_url.to_string();
            if !creative_file_by_relative_url_exists(
                boundary,
                &static_relative_url,
                installed_dir,
                installed_dir_exists,
            ) {
                return false;
            }
        }
        if let Some(button_image_relative_url) =
            find_string_by_dotted_path(wallpaper, K_STATIC_BUTTON_IMAGE_RELATIVE_URL_KEY)
        {
            let button_image_relative_url = button_image_relative_url.to_string();
            if !creative_file_by_relative_url_exists(
                boundary,
                &button_image_relative_url,
                installed_dir,
                installed_dir_exists,
            ) {
                return false;
            }
        }
    }

    true
}

/// يقابل `NTPSponsoredContentData`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NtpSponsoredContentData {
    pub url_prefix: String,
    pub campaigns: Vec<Campaign>,
}

impl NtpSponsoredContentData {
    pub fn new<B: SponsoredContentBoundary>(
        boundary: &B,
        dict: &[(String, DictValue)],
        installed_dir: &str,
    ) -> Self {
        let mut data = Self::default();
        if find_int(dict, SCHEMA_VERSION_KEY) != Some(K_EXPECTED_SCHEMA_VERSION) {
            return data;
        }
        data.url_prefix = format!(
            "{CHROME_UI_SCHEME}://{NEW_TAB_TAKEOVER_WALLPAPER_HOST}/{SPONSORED_IMAGES_PATH}"
        );
        if let Some(value) = find_list(dict, CAMPAIGNS_KEY) {
            let value = value.to_vec();
            data.parse_campaigns(boundary, &value, installed_dir);
        }
        data
    }

    pub fn parse_campaigns<B: SponsoredContentBoundary>(
        &mut self,
        boundary: &B,
        list: &[DictValue],
        installed_dir: &str,
    ) {
        for value in list {
            let DictValue::Dict(dict) = value else {
                // Invalid campaign.
                continue;
            };
            if let Some(campaign) = maybe_parse_campaign(boundary, dict, installed_dir) {
                self.campaigns.push(campaign);
            }
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.campaigns.is_empty()
    }

    pub fn get_creative_by_instance_id<B: SponsoredContentBoundary>(
        &self,
        boundary: &mut B,
        creative_instance_id: &str,
    ) -> Option<&Creative> {
        // O(n) is fine given the small number of campaigns and creatives.
        for campaign in &self.campaigns {
            for creative in &campaign.creatives {
                if creative.creative_instance_id == creative_instance_id {
                    return Some(creative);
                }
            }
        }
        boundary.dump_will_be_not_reached("Failed to get creative by instance id");
        None
    }

    pub fn maybe_get_background_at<B: SponsoredContentBoundary>(
        &self,
        boundary: &mut B,
        campaign_index: usize,
        creative_index: usize,
    ) -> Option<OrderedDict> {
        assert!(campaign_index < self.campaigns.len());
        assert!(creative_index < self.campaigns[campaign_index].creatives.len());

        let campaign = &self.campaigns[campaign_index];
        let creative = &campaign.creatives[creative_index];

        // Unknown wallpaper type.
        let wallpaper_type = wallpaper_type_to_string(creative.wallpaper_type)?;

        let logo = OrderedDict::new()
            .set(
                IMAGE_KEY,
                DictValue::String(creative.logo.image_url.clone()),
            )
            .set(
                IMAGE_PATH_KEY,
                DictValue::String(creative.logo.image_file.clone()),
            )
            .set(
                COMPANY_NAME_KEY,
                DictValue::String(creative.logo.company_name.clone()),
            )
            .set(ALT_KEY, DictValue::String(creative.logo.alt_text.clone()))
            .set(
                DESTINATION_URL_KEY,
                DictValue::String(creative.logo.destination_url.clone()),
            );

        Some(
            OrderedDict::new()
                .set(CAMPAIGN_ID_KEY, DictValue::String(campaign.id.clone()))
                .set(
                    CREATIVE_INSTANCE_ID_KEY,
                    DictValue::String(creative.creative_instance_id.clone()),
                )
                .set(IS_SPONSORED_KEY, DictValue::Bool(true))
                .set(IS_BACKGROUND_KEY, DictValue::Bool(false))
                .set(
                    WALLPAPER_ID_KEY,
                    DictValue::String(boundary.generate_uuid()),
                )
                .set(
                    WALLPAPER_METRIC_TYPE_KEY,
                    DictValue::Int(creative.metric_type as i32),
                )
                .set(WALLPAPER_URL_KEY, DictValue::String(creative.url.clone()))
                .set(
                    WALLPAPER_FILE_PATH_KEY,
                    DictValue::String(creative.file_path.clone()),
                )
                .set(
                    WALLPAPER_FOCAL_POINT_X_KEY,
                    DictValue::Int(creative.focal_point.0),
                )
                .set(
                    WALLPAPER_FOCAL_POINT_Y_KEY,
                    DictValue::Int(creative.focal_point.1),
                )
                .set(LOGO_KEY, DictValue::Dict(logo.entries().to_vec()))
                .set(
                    WALLPAPER_TYPE_KEY,
                    DictValue::String(wallpaper_type.to_string()),
                )
                .set(
                    SHOULD_DISPLAY_NEW_TAB_TAKEOVER_DISCLOSURE_KEY,
                    DictValue::Bool(campaign.campaign_type != NewTabPageAdCampaignType::Product),
                ),
        )
    }

    pub fn maybe_get_background<B: SponsoredContentBoundary>(
        &self,
        boundary: &mut B,
        ad: &NewTabPageAdInfo,
    ) -> Option<OrderedDict> {
        // Find campaign
        let campaign_index = self
            .campaigns
            .iter()
            .position(|campaign| campaign.id == ad.campaign_id)?;
        let creative_index = self.campaigns[campaign_index]
            .creatives
            .iter()
            .position(|creative| creative.creative_instance_id == ad.creative_instance_id)?;
        let mut dict = self.maybe_get_background_at(boundary, campaign_index, creative_index)?;
        dict.set_in_place(WALLPAPER_ID_KEY, DictValue::String(ad.placement_id.clone()));
        Some(dict)
    }
}

// Removes invalid creatives from `dict`, pruning empty creative sets and
// campaigns. Must be called on a sequence that allows blocking I/O.
// (تعليق الأصل حرفيًا)
/// يقابل `FilterCampaigns` على شجرة [`DictValue`].
pub fn filter_campaigns<B: SponsoredContentBoundary>(
    boundary: &mut B,
    dict: &mut [(String, DictValue)],
    installed_dir: &str,
) {
    let Some(list_index) = dict.iter().position(|(key, _)| key == CAMPAIGNS_KEY) else {
        return;
    };
    if !matches!(dict[list_index].1, DictValue::List(_)) {
        return;
    }

    // Checked once, since `installed_dir` cannot change mid-filter.
    let installed_dir_exists = boundary.path_exists(installed_dir);

    let DictValue::List(list) = &mut dict[list_index].1 else {
        return;
    };

    for campaign_value in list.iter_mut() {
        let DictValue::Dict(campaign_dict) = campaign_value else {
            continue;
        };
        match find_string(campaign_dict, CAMPAIGN_ID_KEY) {
            Some(campaign_id) if !campaign_id.is_empty() => {}
            _ => continue,
        }
        let Some(creative_set_index) = campaign_dict
            .iter()
            .position(|(key, _)| key == K_CREATIVE_SETS_KEY)
        else {
            continue;
        };
        if !matches!(campaign_dict[creative_set_index].1, DictValue::List(_)) {
            continue;
        }
        let DictValue::List(creative_set_list) = &mut campaign_dict[creative_set_index].1 else {
            continue;
        };

        for creative_set_value in creative_set_list.iter_mut() {
            if let DictValue::Dict(creative_set_dict) = creative_set_value {
                // FilterCreativeSet
                if let Some(creative_list_index) = creative_set_dict
                    .iter()
                    .position(|(key, _)| key == K_CREATIVES_KEY)
                {
                    if let DictValue::List(creative_list) =
                        &mut creative_set_dict[creative_list_index].1
                    {
                        let mut kept = Vec::new();
                        for creative_value in creative_list.drain(..) {
                            let keep = match &creative_value {
                                DictValue::Dict(creative_dict) => creative_files_exist(
                                    boundary,
                                    creative_dict,
                                    installed_dir,
                                    installed_dir_exists,
                                ),
                                _ => false,
                            };
                            if keep {
                                kept.push(creative_value);
                            }
                        }
                        *creative_list = kept;
                    }
                }
            }
        }

        creative_set_list.retain(|creative_set_value| match creative_set_value {
            DictValue::Dict(creative_set_dict) => {
                matches!(find_list(creative_set_dict, K_CREATIVES_KEY), Some(list) if !list.is_empty())
            }
            _ => false,
        });
    }

    list.retain(|campaign_value| match campaign_value {
        DictValue::Dict(campaign_dict) => {
            matches!(find_list(campaign_dict, K_CREATIVE_SETS_KEY), Some(list) if !list.is_empty())
        }
        _ => false,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBoundary {
        existing: Vec<String>,
        uuid_counter: u64,
        dumps: Vec<String>,
    }

    impl SponsoredContentBoundary for FakeBoundary {
        fn path_exists(&self, path: &str) -> bool {
            self.existing.iter().any(|existing| existing == path)
        }
        fn generate_uuid(&mut self) -> String {
            self.uuid_counter += 1;
            format!("uuid-{}", self.uuid_counter)
        }
        fn dump_will_be_not_reached(&mut self, reason: &str) {
            self.dumps.push(reason.to_string());
        }
    }

    fn string(value: &str) -> DictValue {
        DictValue::String(value.to_string())
    }

    fn dict(entries: Vec<(&str, DictValue)>) -> DictValue {
        DictValue::Dict(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    fn static_creative(relative_url: &str) -> DictValue {
        dict(vec![
            ("creativeInstanceId", string("creative-1")),
            ("companyName", string("Example Co")),
            ("alt", string("Example alt")),
            ("targetUrl", string("https://example.com/")),
            (
                "wallpaper",
                dict(vec![
                    ("type", string("image")),
                    ("relativeUrl", string(relative_url)),
                    (
                        "focalPoint",
                        dict(vec![("x", DictValue::Int(10)), ("y", DictValue::Int(20))]),
                    ),
                    (
                        "button",
                        dict(vec![(
                            "image",
                            dict(vec![("relativeUrl", string("logo.png"))]),
                        )]),
                    ),
                ]),
            ),
        ])
    }

    fn component_dict(relative_url: &str) -> Vec<(String, DictValue)> {
        vec![
            ("schemaVersion".to_string(), DictValue::Int(2)),
            (
                "campaigns".to_string(),
                DictValue::List(vec![dict(vec![
                    ("version", DictValue::Int(1)),
                    ("campaignId", string("campaign-1")),
                    ("type", string("house")),
                    (
                        "creativeSets",
                        DictValue::List(vec![dict(vec![
                            ("creativeSetId", string("set-1")),
                            (
                                "creatives",
                                DictValue::List(vec![static_creative(relative_url)]),
                            ),
                        ])]),
                    ),
                ])]),
            ),
        ]
    }

    #[test]
    fn parses_static_campaign_and_background() {
        let mut boundary = FakeBoundary::default();
        let data =
            NtpSponsoredContentData::new(&boundary, &component_dict("wallpaper.jpg"), "/installed");
        assert!(data.is_valid());
        assert_eq!(
            data.url_prefix,
            "chrome://branded-wallpaper/sponsored-images/"
        );
        let campaign = &data.campaigns[0];
        assert_eq!(campaign.campaign_type, NewTabPageAdCampaignType::House);
        let creative = &campaign.creatives[0];
        assert_eq!(creative.file_path, "/installed/wallpaper.jpg");
        assert_eq!(creative.focal_point, (10, 20));
        assert_eq!(creative.logo.image_file, "/installed/logo.png");

        let background = data
            .maybe_get_background_at(&mut boundary, 0, 0)
            .expect("background");
        assert_eq!(
            background.get(WALLPAPER_ID_KEY),
            Some(&DictValue::String("uuid-1".to_string()))
        );
        assert_eq!(
            background.get(SHOULD_DISPLAY_NEW_TAB_TAKEOVER_DISCLOSURE_KEY),
            Some(&DictValue::Bool(true))
        );

        let ad = NewTabPageAdInfo {
            placement_id: "placement-1".to_string(),
            creative_instance_id: "creative-1".to_string(),
            campaign_id: "campaign-1".to_string(),
        };
        let background = data.maybe_get_background(&mut boundary, &ad).expect("ad");
        assert_eq!(
            background.get(WALLPAPER_ID_KEY),
            Some(&DictValue::String("placement-1".to_string()))
        );
        assert!(data
            .get_creative_by_instance_id(&mut boundary, "creative-1")
            .is_some());
        assert!(data
            .get_creative_by_instance_id(&mut boundary, "missing")
            .is_none());
    }

    #[test]
    fn rejects_wrong_versions_and_traversal() {
        let boundary = FakeBoundary::default();
        let mut wrong_schema = component_dict("wallpaper.jpg");
        wrong_schema[0].1 = DictValue::Int(1);
        assert!(!NtpSponsoredContentData::new(&boundary, &wrong_schema, "/installed").is_valid());

        for bad in [
            "../escape.jpg",
            "/absolute.jpg",
            "C:/windows.jpg",
            "//network.jpg",
        ] {
            let data = NtpSponsoredContentData::new(&boundary, &component_dict(bad), "/installed");
            assert!(!data.is_valid(), "{bad}");
        }
    }

    #[test]
    fn unknown_campaign_type_is_paid_and_product_hides_disclosure() {
        assert_eq!(
            parse_campaign_type("something-new"),
            NewTabPageAdCampaignType::Paid
        );
        assert_eq!(
            parse_campaign_type("product"),
            NewTabPageAdCampaignType::Product
        );
    }

    #[test]
    fn filter_campaigns_prunes_missing_files() {
        let mut boundary = FakeBoundary {
            existing: vec!["/installed".to_string()],
            ..Default::default()
        };
        let mut dict = component_dict("missing.jpg");
        filter_campaigns(&mut boundary, &mut dict, "/installed");
        // الملف مفقود: تُحذف الحملة كلها بعد تقليم الفارغ.
        assert_eq!(
            dict_get(&dict, CAMPAIGNS_KEY),
            Some(&DictValue::List(Vec::new()))
        );
        assert!(!boundary.dumps.is_empty());

        let mut boundary = FakeBoundary {
            existing: vec![
                "/installed".to_string(),
                "/installed/wallpaper.jpg".to_string(),
                "/installed/logo.png".to_string(),
            ],
            ..Default::default()
        };
        let mut dict = component_dict("wallpaper.jpg");
        filter_campaigns(&mut boundary, &mut dict, "/installed");
        match dict_get(&dict, CAMPAIGNS_KEY) {
            Some(DictValue::List(list)) => assert_eq!(list.len(), 1),
            other => panic!("unexpected {other:?}"),
        }
    }
}
