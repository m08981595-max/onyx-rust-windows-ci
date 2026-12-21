use super::*;

impl ProfileRemaining {
    // ---- updater/releases ----

    /// واصف مصدر التحديث: أساس GitHub Releases إن زُوّد
    /// مالك/مستودع ويجتاز فحص HTTPS وليس وجهة Brave.
    pub fn updater_descriptor(&self) -> UpdaterDescriptor {
        let base_url = self
            .config
            .updater_github_owner_repo
            .as_ref()
            .and_then(|(owner, repo)| github_releases_base(owner, repo).ok())
            .filter(|url| validate_https_url(url).is_ok() && !is_brave_destination(url));
        UpdaterDescriptor {
            product: PRODUCT,
            manifest_schema: MANIFEST_SCHEMA,
            manifest_name: MANIFEST_NAME,
            signature_name: SIGNATURE_NAME,
            max_manifest_bytes: MAX_MANIFEST_BYTES,
            max_signature_bytes: MAX_SIGNATURE_BYTES,
            channel: self.config.updater_channel.clone(),
            platform: self.config.updater_platform.clone(),
            arch: self.config.updater_arch.clone(),
            current_version: self.current_version.clone(),
            last_sequence: self.last_update_sequence,
            base_url,
        }
    }

    /// فحص بصمة حزمة ضد مانيفستها: حجم ثم SHA-256.
    pub fn verify_artifact_bytes(
        artifact: &Artifact,
        bytes: &[u8],
    ) -> Result<(), UpdateCheckError> {
        if bytes.len() as u64 != artifact.size {
            return Err(UpdateCheckError::SizeMismatch {
                expected: artifact.size,
                actual: bytes.len() as u64,
            });
        }
        if sha256_hex(bytes) != artifact.sha256_hex {
            return Err(UpdateCheckError::HashMismatch);
        }
        Ok(())
    }

    /// فحص مانيفست تحديث من بايتات يزوّدها المضيف (محلية
    /// أو مجلوبة عنده): حدود حجم، توقيع Ed25519 بالمفتاح
    /// المثبّت، قناة، انتهاء، تسلسل ضد إعادة التشغيل،
    /// حداثة إصدار، حزمة المنصة، وبصمتها إن زُوّدت
    /// بايتاتها. لا شبكة ولا تثبيت هنا.
    pub fn check_update_manifest(
        &mut self,
        manifest_bytes: &[u8],
        signature_hex: &[u8],
        artifact_bytes: Option<&[u8]>,
        now_unix: u64,
    ) -> Result<UpdateCheckOutcome, UpdateCheckError> {
        if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(ReleaseError::BadManifest("manifest too large".to_string()).into());
        }
        if signature_hex.len() as u64 > MAX_SIGNATURE_BYTES {
            return Err(ReleaseError::BadSignature.into());
        }
        let manifest = verify_and_parse_manifest(
            manifest_bytes,
            signature_hex,
            &self.config.updater_public_key,
        )?;
        if manifest.channel != self.config.updater_channel {
            return Err(UpdateCheckError::ChannelMismatch {
                offered: manifest.channel.clone(),
                expected: self.config.updater_channel.clone(),
            });
        }
        if manifest.expires_at <= now_unix {
            return Err(UpdateCheckError::Expired {
                expires_at: manifest.expires_at,
                now_unix,
            });
        }
        let current = Version::parse(&self.current_version)
            .map_err(|_| UpdateCheckError::InvalidCurrentVersion(self.current_version.clone()))?;
        if manifest.sequence <= self.last_update_sequence {
            if manifest.sequence == self.last_update_sequence && manifest.version == current {
                return Ok(UpdateCheckOutcome::UpToDate {
                    current: self.current_version.clone(),
                });
            }
            return Err(UpdateCheckError::Replay {
                sequence: manifest.sequence,
                last_seen: self.last_update_sequence,
            });
        }
        if manifest.version <= current {
            return Err(UpdateCheckError::NotNewer {
                offered: manifest.version.to_string(),
                current: self.current_version.clone(),
            });
        }
        let artifact = manifest
            .artifacts
            .iter()
            .find(|artifact| {
                artifact.platform == self.config.updater_platform
                    && artifact.arch == self.config.updater_arch
            })
            .cloned()
            .ok_or_else(|| UpdateCheckError::NoArtifact {
                platform: self.config.updater_platform.clone(),
                arch: self.config.updater_arch.clone(),
            })?;
        if artifact.size > self.config.max_artifact_bytes {
            return Err(UpdateCheckError::ArtifactTooLarge {
                size: artifact.size,
                max: self.config.max_artifact_bytes,
            });
        }
        let version = manifest.version.to_string();
        let outcome = match artifact_bytes {
            Some(bytes) => {
                Self::verify_artifact_bytes(&artifact, bytes)?;
                self.pending_update = Some((version.clone(), manifest.sequence));
                UpdateCheckOutcome::VerifiedReadyToInstall { manifest, artifact }
            }
            None => UpdateCheckOutcome::AvailableNeedsArtifact { manifest, artifact },
        };
        self.record(RemainingEventKind::UpdateManifestChecked {
            version,
            verified: matches!(outcome, UpdateCheckOutcome::VerifiedReadyToInstall { .. }),
        });
        Ok(outcome)
    }

    /// تأكيد المضيف تثبيت التحديث المتحقق منه: عندها فقط
    /// يتقدم الإصدار الحالي والتسلسل المقبول.
    pub fn confirm_update_installed(&mut self) -> Option<String> {
        let (version, sequence) = self.pending_update.take()?;
        self.current_version = version.clone();
        self.last_update_sequence = sequence;
        self.record(RemainingEventKind::UpdateInstallConfirmed {
            version: version.clone(),
        });
        Some(version)
    }
}
