use super::*;

impl ProfileRemaining {
    // ---- security/safebrowsing_buildflags ----

    /// تقييم بوابة SafeBrowsing: قيمة buildflags تُحسم
    /// بالدالة المترجمة ثم تُبوَّب — الافتراضي Brave
    /// محجوب ولا يُعاد كوجهة، وأي وجهة Brave مزوّدة
    /// محجوبة، والجاهزية لنقطة خدمتنا الصريحة فقط.
    pub fn evaluate_safebrowsing_gate(&mut self) -> SafeBrowsingOutcome {
        let resolved =
            safebrowsing_endpoint(self.config.safebrowsing_build_arg_override.as_deref());
        let (gate, own_endpoint_host) = if self.config.safebrowsing_build_arg_override.is_some() {
            // تجاوز بناء صريح: يُفحص كما هو، وBrave فيه
            // محجوب ولو وُجدت نقطة خدمتنا أيضًا (فشل مغلق).
            Self::classify_own_endpoint(resolved)
        } else if resolved == SAFEBROWSING_API_ENDPOINT_DEFAULT || resolved == SAFEBROWSING_ENDPOINT
        {
            // الافتراضي المترجم وجهة Brave: محجوب، وبديله
            // الوحيد نقطة خدمتنا المزوّدة صراحة.
            match self.config.own_safebrowsing_endpoint.as_deref() {
                Some(own) => Self::classify_own_endpoint(own),
                None => (SafeBrowsingGate::BlockedBraveDefault, None),
            }
        } else {
            Self::classify_own_endpoint(resolved)
        };
        self.record(RemainingEventKind::SafeBrowsingGateEvaluated { gate });
        SafeBrowsingOutcome {
            gate,
            build_arg_name: SAFEBROWSING_API_ENDPOINT_ARG,
            own_endpoint_host,
            build_flags_header: BUILD_FLAGS_HEADER,
            build_flags_target: BUILD_FLAGS_TARGET,
            safebrowsing_target: SAFEBROWSING_TARGET,
            build_gn_imports: BUILD_GN_IMPORTS,
        }
    }

    /// تصنيف نقطة مزوّدة: Brave محجوبة، وشكل مضيف صالح
    /// غير Brave جاهز كواصف خدمتنا، وغيره رفض مغلق.
    pub(crate) fn classify_own_endpoint(candidate: &str) -> (SafeBrowsingGate, Option<String>) {
        if is_brave_destination(candidate) {
            return (SafeBrowsingGate::BlockedBraveEndpoint, None);
        }
        let host = host_of(candidate).unwrap_or_else(|| {
            candidate
                .trim()
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default()
                .split(':')
                .next()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_ascii_lowercase()
        });
        // رابط غير HTTPS بنقطة خدمتنا مرفوض شكلًا.
        if candidate.contains("://") && !candidate.starts_with("https://") {
            return (SafeBrowsingGate::InvalidEndpoint, None);
        }
        if is_valid_service_host(&host) {
            (SafeBrowsingGate::ReadyForOwnService, Some(host))
        } else {
            (SafeBrowsingGate::InvalidEndpoint, None)
        }
    }

    /// تخزين حكم تهديد محلي زوّده المضيف من خدمتنا؛
    /// مضيف Brave لا يُخزَّن له حكم كوجهة خدمة.
    pub fn record_safebrowsing_verdict(
        &mut self,
        host: &str,
        verdict: SafeBrowsingVerdict,
    ) -> Result<(), ProfileRemainingError> {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if !is_valid_service_host(&host) {
            return Err(ProfileRemainingError::InvalidValue(
                "safebrowsing verdict host is invalid",
            ));
        }
        self.safebrowsing_verdicts.insert(host, verdict);
        Ok(())
    }

    /// قرار SafeBrowsing لتنقّل: حكم محلي إن وُجد، وإلا
    /// البوابة — ولا طلب شبكة من هذه الوحدة في الحالين.
    pub fn safebrowsing_navigation_decision(&mut self, host: &str) -> SafeBrowsingDecision {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if let Some(verdict) = self.safebrowsing_verdicts.get(&host) {
            return SafeBrowsingDecision::LocalVerdict(*verdict);
        }
        SafeBrowsingDecision::Gate(self.evaluate_safebrowsing_gate())
    }

    // ---- translate/google_official ----

    /// إفصاح الموافقة الذي يجب عرضه قبل أي تفعيل ترجمة.
    pub fn translate_consent_disclosure() -> &'static str {
        CONSENT_DISCLOSURE_AR
    }

    /// منح موافقة الترجمة الصريحة بعد الإفصاح؛ الإقرار
    /// بالإسناد شرط منفصل يفحصه تجهيز الطلب نفسه.
    pub fn grant_translate_consent(&mut self, attribution_acknowledged: bool) -> TranslateStatus {
        self.translate.provider = TranslateProvider::GoogleCloudBasicV2;
        self.translate.explicit_consent = true;
        self.translate.attribution_acknowledged = attribution_acknowledged;
        self.record(RemainingEventKind::TranslateConsentChanged { granted: true });
        self.translate_status()
    }

    /// سحب الموافقة: إطفاء المزود ومسح مفتاح المستخدم
    /// والطلب المُجهَّز المعلّق، فلا إرسال بعدها أصلًا.
    pub fn revoke_translate_consent(&mut self) -> TranslateStatus {
        self.translate.provider = TranslateProvider::Disabled;
        self.translate.explicit_consent = false;
        self.translate.attribution_acknowledged = false;
        self.translate.api_key = None;
        self.pending_translate_billed_chars = 0;
        self.record(RemainingEventKind::TranslateConsentChanged { granted: false });
        self.translate_status()
    }

    /// ضبط مفتاح Google الذي جلبه المستخدم من مشروعه؛
    /// بلا موافقة سابقة لا يُقبل، وشكله يفحصه نوع الجزيرة.
    pub fn set_translate_user_api_key(
        &mut self,
        raw_key: &str,
    ) -> Result<TranslateStatus, ProfileRemainingError> {
        if !self.translate.explicit_consent {
            return Err(ProfileRemainingError::InvalidValue(
                "translate consent required before storing a user key",
            ));
        }
        self.translate.api_key = Some(ApiKey::new(raw_key.to_string()).ok_or(
            ProfileRemainingError::InvalidValue("user api key shape is invalid"),
        )?);
        Ok(self.translate_status())
    }

    /// ميزانية أحرف شهرية يضبطها المستخدم؛ صفر = لا إرسال.
    pub fn set_translate_monthly_budget(&mut self, chars: u64) -> TranslateStatus {
        self.translate.monthly_char_budget = chars;
        self.translate_status()
    }

    /// حد أحرف كل طلب، مقصوصًا للموصى به رسميًا.
    pub fn set_translate_max_chars_per_request(&mut self, chars: usize) -> TranslateStatus {
        self.translate.max_chars_per_request = chars.clamp(1, RECOMMENDED_MAX_CHARS_PER_REQUEST);
        self.translate_status()
    }

    /// تجهيز طلب ترجمة رسمي أو منع مغلق من الجزيرة نفسها؛
    /// لا إرسال هنا، والوجهة تُتحقق رسمية قبل التسليم.
    pub fn prepare_translate(
        &mut self,
        text: &str,
        target_language: &str,
        source_language: Option<&str>,
    ) -> Result<PreparedTranslateOutcome, TranslateBlocked> {
        let request = self
            .translate
            .prepare_basic_v2(text, target_language, source_language)?;
        let endpoint_is_official = is_official_endpoint(request.url);
        if !endpoint_is_official {
            // لا يحدث مع ثابت الجزيرة؛ فشل مغلق لو تغيّر.
            return Err(TranslateBlocked::ProviderDisabled);
        }
        self.pending_translate_billed_chars = request.billed_chars;
        self.record(RemainingEventKind::TranslateRequestPrepared {
            billed_chars: request.billed_chars,
        });
        Ok(PreparedTranslateOutcome {
            chars_remaining_after: self
                .translate
                .monthly_char_budget
                .saturating_sub(self.translate.chars_used_this_month)
                .saturating_sub(request.billed_chars),
            request,
            endpoint_is_official,
        })
    }

    /// تأكيد المضيف تنفيذ الطلب المُجهَّز: عندها فقط
    /// يدخل عدّاد الأحرف المستهلكة هذا الشهر.
    pub fn confirm_translate_executed(&mut self) -> TranslateStatus {
        self.translate.chars_used_this_month = self
            .translate
            .chars_used_this_month
            .saturating_add(self.pending_translate_billed_chars);
        self.pending_translate_billed_chars = 0;
        self.record(RemainingEventKind::TranslateExecutionConfirmed {
            chars_used_this_month: self.translate.chars_used_this_month,
        });
        self.translate_status()
    }

    pub fn translate_status(&self) -> TranslateStatus {
        TranslateStatus {
            provider: self.translate.provider,
            explicit_consent: self.translate.explicit_consent,
            attribution_acknowledged: self.translate.attribution_acknowledged,
            has_user_api_key: self.translate.api_key.is_some(),
            endpoint: GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT,
            monthly_char_budget: self.translate.monthly_char_budget,
            chars_used_this_month: self.translate.chars_used_this_month,
            chars_remaining_this_month: self
                .translate
                .monthly_char_budget
                .saturating_sub(self.translate.chars_used_this_month),
            free_chars_per_month: FREE_CHARS_PER_MONTH,
            usd_per_million_chars: USD_PER_MILLION_CHARS,
            quota_chars_per_minute: QUOTA_CHARS_PER_MINUTE,
            recommended_max_chars_per_request: RECOMMENDED_MAX_CHARS_PER_REQUEST,
            basic_max_request_bytes: BASIC_MAX_REQUEST_BYTES,
            advanced_max_code_points_per_request: ADVANCED_MAX_CODE_POINTS_PER_REQUEST,
            estimated_monthly_cost_cents: estimated_monthly_cost_cents(
                self.translate.chars_used_this_month,
            ),
        }
    }
}
