//! موجة 11أ: توصيل إنتاجي لوحدات ads الجديدة
//! (split_vector_util/calendar_util/http_status_code_util/
//! subdivision_util/string_strip_util/time_constraint_util/
//! account_util) عبر خدمة إعلانات البروفايل. قرارات
//! محلية فقط؛ الإيداع/الكتالوج/العرض أفعال خادمية
//! بوابتها NeedsOwnService، بلا وجهات/مفاتيح Brave ولا
//! كشف تقسيم تلقائي.

use crate::profile_ads::ProfileAds;
use onyx_rust_ads::account_util::{is_allowed_to_deposit, AccountUtilBoundary};
use onyx_rust_ads::ad_info::AdType;
use onyx_rust_ads::calendar_util::days_in_month;
use onyx_rust_ads::confirmation_type::ConfirmationType;
use onyx_rust_ads::http_status_code_util::{
    http_status_code_class, http_status_code_to_string, is_successful_http_status_code,
    HttpStatusCodeClassType,
};
use onyx_rust_ads::notification_ad_value_util::Value as NotificationAdValue;
use onyx_rust_ads::split_vector_util::split_vector;
use onyx_rust_ads::string_strip_util::{
    strip_non_alpha_characters, strip_non_alpha_numeric_characters,
};
use onyx_rust_ads::subdivision_util::{get_subdivision_code, get_subdivision_country_code};
use onyx_rust_ads::time_constraint_util::does_history_respect_rolling_time_constraint;

/// بوابة وحدات ads موجة 11أ في خدمة البروفايل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsWave11aGate {
    /// القرار المحلي جاهز والفعل الخادمي بلا مقابل
    /// عندنا بعد؛ لا وجهة Brave تُطلب.
    NeedsOwnService,
    /// قرار `account_util` المترجم: لا إيداع لهذا
    /// التأكيد عند غير مستخدم مكافآتنا.
    DepositNotAllowed,
    /// مدخل خارج نطاق الأصل يُرفض typed قبل
    /// `CHECK`/`NOTREACHED` الأصل.
    InvalidInput,
    ProfileClosed,
}

/// نتيجة أهلية إيداع تأكيد محلية (account_util).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdsDepositOutcome {
    pub allowed: bool,
    pub gate: AdsWave11aGate,
}

/// نتيجة تصنيف رد خدمة مقابلنا (http_status_code_util):
/// تصنيف وتقليص محليان لرد وصل، لا طلب يصدر هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsHttpStatusOutcome {
    pub class: HttpStatusCodeClassType,
    pub successful: bool,
    pub minimized: Option<String>,
    pub gate: AdsWave11aGate,
}

/// نتيجة تفكيك كود تقسيم (subdivision_util) ومطابقته
/// بجدول المدعوم المترجم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsSubdivisionPartsOutcome {
    pub country_code: Option<String>,
    pub subdivision_code: Option<String>,
    pub supported_name: Option<&'static str>,
    pub gate: AdsWave11aGate,
}

/// حدّ إعدادات `account_util` من حالة البروفايل ومدخلات
/// المضيف: `IsNewTabPageAdsEnabled` في الأصل خلفية
/// تبويب جديد ظاهرة ومموّل مفعّل، والانضمام للمكافآت
/// وحالة مقياس الإبداعي يسلّمهما المضيف محليًا.
struct ProfileAccountBoundary {
    should_report_metric: bool,
    joined_rewards: bool,
    new_tab_page_ads_enabled: bool,
}

impl AccountUtilBoundary for ProfileAccountBoundary {
    fn should_report_metric(&self, _creative_instance_id: &str) -> bool {
        self.should_report_metric
    }
    fn user_has_joined_rewards(&self) -> bool {
        self.joined_rewards
    }
    fn is_new_tab_page_ads_enabled(&self) -> bool {
        self.new_tab_page_ads_enabled
    }
}

impl ProfileAds {
    /// أهلية إيداع تأكيد إعلان بقرار account_util
    /// المترجم؛ النوع غير المعرف يُرفض typed قبل
    /// `NOTREACHED` الأصل، والإيداع نفسه خادمي.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ads_deposit_eligibility(
        &self,
        creative_instance_id: &str,
        ad_type: AdType,
        confirmation_type: ConfirmationType,
        joined_rewards: bool,
        new_tab_background_shown: bool,
        should_report_metric: bool,
    ) -> AdsDepositOutcome {
        if self.wave11a_is_closed() {
            return AdsDepositOutcome {
                allowed: false,
                gate: AdsWave11aGate::ProfileClosed,
            };
        }
        if ad_type == AdType::Undefined && !joined_rewards {
            return AdsDepositOutcome {
                allowed: false,
                gate: AdsWave11aGate::InvalidInput,
            };
        }
        let boundary = ProfileAccountBoundary {
            should_report_metric,
            joined_rewards,
            new_tab_page_ads_enabled: new_tab_background_shown && self.snapshot().sponsored_enabled,
        };
        let allowed =
            is_allowed_to_deposit(&boundary, creative_instance_id, ad_type, confirmation_type);
        AdsDepositOutcome {
            allowed,
            gate: if allowed {
                AdsWave11aGate::NeedsOwnService
            } else {
                AdsWave11aGate::DepositNotAllowed
            },
        }
    }

    /// قيد متدحرج على سجل إشعارات البروفايل المحلي
    /// (time_constraint_util): هل يحترم السجل نافذة
    /// وسقفًا قبل عرض آخر؛ العرض نفسه خادمي.
    pub fn on_ads_rolling_cap(
        &self,
        now_unix_secs: u64,
        window_secs: u64,
        cap: usize,
    ) -> (bool, AdsWave11aGate) {
        if self.wave11a_is_closed() {
            return (false, AdsWave11aGate::ProfileClosed);
        }
        let history_micros: Vec<i64> = self
            .wave11a_served_history_secs()
            .iter()
            .map(|&secs| {
                i64::try_from(secs)
                    .unwrap_or(i64::MAX)
                    .saturating_mul(1_000_000)
            })
            .collect();
        let respects = does_history_respect_rolling_time_constraint(
            &history_micros,
            i64::try_from(window_secs)
                .unwrap_or(i64::MAX)
                .saturating_mul(1_000_000),
            cap,
            i64::try_from(now_unix_secs)
                .unwrap_or(i64::MAX)
                .saturating_mul(1_000_000),
        );
        (
            respects,
            if respects {
                AdsWave11aGate::NeedsOwnService
            } else {
                AdsWave11aGate::DepositNotAllowed
            },
        )
    }

    /// تصنيف كود حالة رد وصل من خدمتنا المقابلة
    /// وتقليصه للسجل المحلي (http_status_code_util).
    pub fn on_ads_service_response_status(&self, http_status_code: i32) -> AdsHttpStatusOutcome {
        AdsHttpStatusOutcome {
            class: http_status_code_class(http_status_code),
            successful: is_successful_http_status_code(http_status_code),
            minimized: http_status_code_to_string(http_status_code),
            gate: if self.wave11a_is_closed() {
                AdsWave11aGate::ProfileClosed
            } else {
                AdsWave11aGate::NeedsOwnService
            },
        }
    }

    /// تفكيك كود تقسيم اختاره المستخدم ومطابقته بجدول
    /// المدعوم (subdivision_util)؛ لا كشف تلقائي.
    pub fn on_ads_subdivision_parts(&self, subdivision: &str) -> AdsSubdivisionPartsOutcome {
        let country_code = get_subdivision_country_code(subdivision);
        let subdivision_code = get_subdivision_code(subdivision);
        // أكواد الجدول المدعوم كاملة بصيغة ISO 3166-2
        // (`US-CA`)، فالمطابقة على المدخل نفسه بعد تفكيكه.
        let supported_name = match &country_code {
            Some(country) if subdivision_code.is_some() => self
                .supported_subdivisions_for(country)
                .into_iter()
                .find(|(supported_code, _)| *supported_code == subdivision)
                .map(|(_, name)| name),
            _ => None,
        };
        AdsSubdivisionPartsOutcome {
            gate: if supported_name.is_some() {
                AdsWave11aGate::NeedsOwnService
            } else {
                AdsWave11aGate::InvalidInput
            },
            country_code,
            subdivision_code,
            supported_name,
        }
    }

    /// تنقية نص صفحة للاستهداف المحلي
    /// (string_strip_util)؛ النص المنقّى لا يغادر
    /// البروفايل هنا.
    pub fn on_ads_page_text_stripped(&self, text: &str, alpha_only: bool) -> String {
        if alpha_only {
            strip_non_alpha_characters(text)
        } else {
            strip_non_alpha_numeric_characters(text)
        }
    }

    /// أيام شهر لسقف شهري محلي (calendar_util)؛ شهر
    /// خارج 1..=12 يُرفض typed قبل `CHECK` الأصل.
    pub fn on_ads_month_days(&self, year: i32, month: i32) -> Option<i32> {
        (1..=12)
            .contains(&month)
            .then(|| days_in_month(year, month))
    }

    /// تقسيم مرشحي إشعار محفوظين محليًا إلى دفعات
    /// (split_vector_util) لمعالجة محلية متدرجة؛ حجم
    /// غير موجب يُرفض typed قبل `CHECK` الأصل.
    pub fn on_ads_pending_chunks(
        &self,
        chunk_size: i32,
    ) -> Result<Vec<Vec<NotificationAdValue>>, AdsWave11aGate> {
        if self.wave11a_is_closed() {
            return Err(AdsWave11aGate::ProfileClosed);
        }
        if chunk_size <= 0 {
            return Err(AdsWave11aGate::InvalidInput);
        }
        Ok(split_vector(
            &self.export_pending_notification_ads(),
            chunk_size,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_ads::{ProfileAdsEvent, ProfileAdsOutcome};

    fn opened_service() -> ProfileAds {
        let mut service = ProfileAds::default();
        assert!(matches!(
            service.handle_event(ProfileAdsEvent::ProfileOpened {
                now_unix_secs: 1_000
            }),
            Ok(ProfileAdsOutcome::Opened { .. })
        ));
        service
    }

    #[test]
    fn deposit_eligibility_events() {
        let service = opened_service();
        // غير منضم: إشعاري ممنوع، بحث تحويل مسموح محليًا.
        let denied = service.on_ads_deposit_eligibility(
            "creative",
            AdType::NotificationAd,
            ConfirmationType::Clicked,
            false,
            true,
            true,
        );
        assert!(!denied.allowed);
        assert_eq!(denied.gate, AdsWave11aGate::DepositNotAllowed);
        let allowed = service.on_ads_deposit_eligibility(
            "creative",
            AdType::SearchResultAd,
            ConfirmationType::Conversion,
            false,
            true,
            true,
        );
        assert!(allowed.allowed);
        assert_eq!(allowed.gate, AdsWave11aGate::NeedsOwnService);
        // غير معرف بلا انضمام: رفض typed لا NOTREACHED.
        assert_eq!(
            service
                .on_ads_deposit_eligibility(
                    "creative",
                    AdType::Undefined,
                    ConfirmationType::Clicked,
                    false,
                    true,
                    true,
                )
                .gate,
            AdsWave11aGate::InvalidInput
        );
        // منضم: مسموح حتى غير المعرف كما الأصل.
        assert!(
            service
                .on_ads_deposit_eligibility(
                    "creative",
                    AdType::Undefined,
                    ConfirmationType::Clicked,
                    true,
                    false,
                    true,
                )
                .allowed
        );
    }

    #[test]
    fn rolling_cap_status_subdivision_text_calendar_chunks() {
        let service = opened_service();
        // سجل فارغ يحترم أي سقف موجب، وصفر بلا قيد.
        assert_eq!(
            service.on_ads_rolling_cap(2_000, 3_600, 1),
            (true, AdsWave11aGate::NeedsOwnService)
        );
        assert!(service.on_ads_rolling_cap(2_000, 3_600, 0).0);

        let status = service.on_ads_service_response_status(429);
        assert_eq!(status.class, HttpStatusCodeClassType::ClientError);
        assert!(!status.successful);
        assert_eq!(status.minimized.as_deref(), Some("429"));
        assert_eq!(
            service
                .on_ads_service_response_status(418)
                .minimized
                .as_deref(),
            Some("4xx")
        );

        let parts = service.on_ads_subdivision_parts("US-CA");
        assert_eq!(parts.country_code.as_deref(), Some("US"));
        assert_eq!(parts.subdivision_code.as_deref(), Some("CA"));
        assert!(parts.supported_name.is_some());
        assert_eq!(
            service.on_ads_subdivision_parts("XX-YY").gate,
            AdsWave11aGate::InvalidInput
        );

        assert_eq!(
            service.on_ads_page_text_stripped("hello, x123x world!", true),
            "hello world"
        );
        assert_eq!(
            service.on_ads_page_text_stripped("hello, x123x world!", false),
            "hello x123x world"
        );

        assert_eq!(service.on_ads_month_days(2024, 2), Some(29));
        assert_eq!(service.on_ads_month_days(2024, 13), None);

        assert_eq!(service.on_ads_pending_chunks(2), Ok(Vec::new()));
        assert_eq!(
            service.on_ads_pending_chunks(0),
            Err(AdsWave11aGate::InvalidInput)
        );
    }
}
