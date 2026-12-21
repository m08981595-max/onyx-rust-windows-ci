use super::*;

impl ProfileRemaining {
    // ---- extensions/brave_extension_manifest ----

    /// تدقيق مانيفست الإضافة المدمجة المترجم وتصنيف
    /// أذوناته؛ التدقيق وحده لا يسجّل شيئًا.
    pub fn audit_builtin_extension_manifest(&mut self) -> ExtensionManifestAudit {
        let broad_host_permissions: Vec<&'static str> = PERMISSIONS
            .iter()
            .copied()
            .filter(|permission| matches!(*permission, "<all_urls>" | "*://*/*"))
            .collect();
        let sensitive_permissions: Vec<&'static str> = PERMISSIONS
            .iter()
            .copied()
            .filter(|permission| {
                matches!(
                    *permission,
                    "cookies"
                        | "history"
                        | "management"
                        | "settingsPrivate"
                        | "webRequest"
                        | "webRequestBlocking"
                        | "contentSettings"
                )
            })
            .collect();
        let audit = ExtensionManifestAudit {
            version: VERSION,
            reference_name: NAME,
            manifest_version: MANIFEST_VERSION,
            description_key: DESCRIPTION,
            default_locale: DEFAULT_LOCALE,
            icon_sizes: ICONS.iter().map(|(size, _)| *size).collect(),
            background_scripts: MAYBE_BACKGROUND_SCRIPTS.to_vec(),
            background_persistent: MAYBE_BACKGROUND_PERSISTENT,
            content_script_matches: CONTENT_SCRIPT_MATCHES.to_vec(),
            content_script_js: CONTENT_SCRIPT_JS.to_vec(),
            content_script_run_at: CONTENT_SCRIPT_RUN_AT,
            content_script_all_frames: CONTENT_SCRIPT_ALL_FRAMES,
            permissions: PERMISSIONS.to_vec(),
            broad_host_permissions,
            sensitive_permissions,
            content_security_policy: CONTENT_SECURITY_POLICY,
            csp_allows_any_connect: CONTENT_SECURITY_POLICY.contains("connect-src *"),
            incognito: INCOGNITO,
            has_reference_key: !KEY.is_empty(),
            structure_valid: MANIFEST_VERSION == 2
                && CONTENT_SCRIPT_RUN_AT == "document_start"
                && CONTENT_SCRIPT_ALL_FRAMES
                && !MAYBE_BACKGROUND_SCRIPTS.is_empty()
                && !CONTENT_SCRIPT_JS.is_empty()
                && CONTENT_SECURITY_POLICY.contains("default-src 'self'")
                && CONTENT_SECURITY_POLICY.contains("script-src 'self'")
                && INCOGNITO == "split"
                && ICONS.iter().all(|(_, path)| path.ends_with(".png")),
        };
        self.record(RemainingEventKind::ExtensionManifestAudited {
            ready_to_register: audit.structure_valid
                && self.config.own_extension_name.is_some()
                && self.config.own_extension_public_key.is_some(),
        });
        audit
    }

    /// طلب تسجيل الإضافة المدمجة عند المضيف: بنية سليمة
    /// وهويتنا المزوّدة شرطا الجاهزية؛ اسم/مفتاح Brave
    /// المرجعيان لا يُسجَّلان أبدًا.
    pub fn register_builtin_extension(&mut self) -> ExtensionRegistrationOutcome {
        let audit = self.audit_builtin_extension_manifest();
        if !audit.structure_valid {
            return ExtensionRegistrationOutcome::InvalidManifest;
        }
        let mut reasons = Vec::new();
        match self.config.own_extension_name.as_deref() {
            None | Some("") => reasons.push("own extension name not supplied"),
            Some(name) if name == NAME => {
                reasons.push("extension name is still the Brave reference name")
            }
            Some(_) => {}
        }
        match self.config.own_extension_public_key.as_deref() {
            None | Some("") => reasons.push("own extension public key not supplied"),
            Some(key) if key == KEY => {
                reasons.push("extension key is still the Brave reference key")
            }
            Some(_) => {}
        }
        if !reasons.is_empty() {
            return ExtensionRegistrationOutcome::NeedsOwnIdentity { reasons };
        }
        ExtensionRegistrationOutcome::Ready {
            name: self.config.own_extension_name.clone().unwrap_or_default(),
            manifest_version: audit.manifest_version,
            description_key: audit.description_key,
            default_locale: audit.default_locale,
            permission_count: audit.permissions.len(),
            content_script_matches: audit.content_script_matches,
        }
    }

    // ---- shields/rules ----

    pub(crate) fn validate_owned_rule(
        rule: &OwnedContentRule,
    ) -> Result<(), ProfileRemainingError> {
        if !rule.primary.is_valid() || !rule.secondary.is_valid() {
            return Err(ProfileRemainingError::InvalidValue(
                "shields rule pattern host is invalid",
            ));
        }
        Ok(())
    }

    /// إضافة قاعدة بصمة: تُخزَّن مملوكة ويُرجع مصدرها
    /// محوّلًا وعدّادات قواعد البصمة بعدها.
    pub fn add_fingerprinting_rule(
        &mut self,
        rule: OwnedContentRule,
    ) -> Result<ShieldsRuleOutcome, ProfileRemainingError> {
        Self::validate_owned_rule(&rule)?;
        let converted_source = convert_settings_source(rule.source);
        self.fingerprinting_rules.push(rule);
        self.record(RemainingEventKind::ShieldsRuleAdded {
            kind: ShieldsRuleKind::Fingerprinting,
        });
        Ok(ShieldsRuleOutcome {
            kind: ShieldsRuleKind::Fingerprinting,
            converted_source,
            counts: self.fingerprinting_counts(),
        })
    }

    /// قاعدة بصمة ثانويّها نمط `https://balanced` الداخلي:
    /// مسح البصمة المترجم يتخطاها دائمًا، فتُبنى هنا
    /// صراحة من ثابت الجزيرة لا من نص مخترع.
    pub fn add_balanced_fingerprinting_rule(
        &mut self,
        primary: OwnedHostPattern,
        setting: ContentSetting,
        source: SettingSource,
    ) -> Result<ShieldsRuleOutcome, ProfileRemainingError> {
        let balanced_host = match BALANCED_RULE_PATTERN.host {
            HostPattern::Host(host) => OwnedHostPattern::Host(host.to_string()),
            _ => OwnedHostPattern::Wildcard,
        };
        self.add_fingerprinting_rule(OwnedContentRule {
            scheme: String::new(),
            primary,
            secondary_scheme: BALANCED_RULE_PATTERN.scheme.to_string(),
            secondary: balanced_host,
            setting,
            source,
        })
    }

    pub fn add_webcompat_rule(
        &mut self,
        rule: OwnedContentRule,
    ) -> Result<ShieldsRuleOutcome, ProfileRemainingError> {
        Self::validate_owned_rule(&rule)?;
        let converted_source = convert_settings_source(rule.source);
        self.webcompat_rules.push(rule);
        self.record(RemainingEventKind::ShieldsRuleAdded {
            kind: ShieldsRuleKind::Webcompat,
        });
        Ok(ShieldsRuleOutcome {
            kind: ShieldsRuleKind::Webcompat,
            converted_source,
            counts: self.webcompat_counts(),
        })
    }

    /// إضافة قاعدة تصفية تجميلية بقيمتها المخزنة؛ قيمة
    /// فارغة مرفوضة لأن قراءتها في الأصل غير معرّفة.
    pub fn add_cosmetic_rule(
        &mut self,
        rule: OwnedCosmeticRule,
    ) -> Result<ShieldsRuleOutcome, ProfileRemainingError> {
        if !rule.primary.is_valid() || rule.stored.is_empty() {
            return Err(ProfileRemainingError::InvalidValue(
                "cosmetic rule needs a valid host and a stored value",
            ));
        }
        self.cosmetic_rules.push(rule);
        self.record(RemainingEventKind::ShieldsRuleAdded {
            kind: ShieldsRuleKind::CosmeticFiltering,
        });
        Ok(ShieldsRuleOutcome {
            kind: ShieldsRuleKind::CosmeticFiltering,
            converted_source: convert_settings_source(SettingSource::User),
            counts: self.cosmetic_counts(),
        })
    }

    pub fn clear_shields_rules(&mut self) {
        self.fingerprinting_rules.clear();
        self.webcompat_rules.clear();
        self.cosmetic_rules.clear();
        self.record(RemainingEventKind::ShieldsRulesCleared);
    }

    pub(crate) fn fingerprinting_counts(&self) -> ShieldsSettingCounts {
        let rules: Vec<ContentSettingRule<'_>> = self
            .fingerprinting_rules
            .iter()
            .map(OwnedContentRule::as_rule)
            .collect();
        setting_count_from_rules(&rules)
    }

    pub(crate) fn webcompat_counts(&self) -> ShieldsSettingCounts {
        let rules: Vec<ContentSettingRule<'_>> = self
            .webcompat_rules
            .iter()
            .map(OwnedContentRule::as_rule)
            .collect();
        setting_count_from_rules(&rules)
    }

    pub(crate) fn cosmetic_counts(&self) -> ShieldsSettingCounts {
        let stored_refs: Vec<Vec<(&str, Option<i32>)>> = self
            .cosmetic_rules
            .iter()
            .map(|rule| {
                rule.stored
                    .iter()
                    .map(|(key, value)| (key.as_str(), *value))
                    .collect()
            })
            .collect();
        let rules: Vec<CosmeticFilteringRule<'_>> = self
            .cosmetic_rules
            .iter()
            .zip(stored_refs.iter())
            .map(|(rule, stored)| CosmeticFilteringRule {
                primary_pattern: ContentPattern {
                    scheme: &rule.scheme,
                    host: rule.primary.as_host_pattern(),
                },
                stored: Some(stored.as_slice()),
            })
            .collect();
        setting_count_from_cosmetic_filtering_rules(&rules)
    }

    /// حكم Shields على تنقّل من القواعد المخزنة: مسح
    /// البصمة وwebcompat المترجمان وعدّادات الأنواع
    /// الثلاثة، ببوابة feature الاستثناءات من التهيئة.
    pub fn evaluate_shields_navigation(
        &self,
        scheme: &str,
        host: &str,
    ) -> ShieldsNavigationOutcome {
        let url = SiteUrl::valid(scheme, host);
        let fingerprinting_rules: Vec<ContentSettingRule<'_>> = self
            .fingerprinting_rules
            .iter()
            .map(OwnedContentRule::as_rule)
            .collect();
        let webcompat_rules: Vec<ContentSettingRule<'_>> = self
            .webcompat_rules
            .iter()
            .map(OwnedContentRule::as_rule)
            .collect();
        ShieldsNavigationOutcome {
            fingerprinting: fp_content_setting_from_rules(&fingerprinting_rules, url),
            webcompat: webcompat_content_setting_from_rules(
                self.config.webcompat_exceptions_feature_enabled,
                Some(&webcompat_rules),
                url,
            ),
            fingerprinting_counts: setting_count_from_rules(&fingerprinting_rules),
            webcompat_counts: setting_count_from_rules(&webcompat_rules),
            cosmetic_counts: self.cosmetic_counts(),
        }
    }
}
