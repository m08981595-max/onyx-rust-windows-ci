use super::*;

impl ProfileRemaining {
    // ---- tor/pref_names ----

    /// ترحيل prefs Tor المهجورة: مسح ما تسميه خطة
    /// الترحيل المترجمة، وإرجاع ما مُسح فعلًا.
    pub fn migrate_obsolete_tor_prefs(&mut self) -> Vec<&'static str> {
        let mut cleared = Vec::new();
        for name in MIGRATE_OBSOLETE_PROFILE_PREFS_CLEAR {
            if self.prefs.remove(*name).is_some() {
                cleared.push(*name);
            }
        }
        self.record(RemainingEventKind::TorObsoletePrefsMigrated {
            cleared: cleared.clone(),
        });
        cleared
    }

    pub fn set_tor_disabled(&mut self, disabled: bool) -> TorStatus {
        self.set_pref(TOR_DISABLED, RemainingPrefValue::Bool(disabled));
        self.record(RemainingEventKind::TorPrefChanged { name: TOR_DISABLED });
        self.tor_status()
    }

    pub fn set_auto_onion_redirect(&mut self, enabled: bool) -> TorStatus {
        self.set_pref(AUTO_ONION_REDIRECT, RemainingPrefValue::Bool(enabled));
        self.record(RemainingEventKind::TorPrefChanged {
            name: AUTO_ONION_REDIRECT,
        });
        self.tor_status()
    }

    /// إعداد جسور Tor كقاموس pref كما سجّله الأصل؛ مفاتيح
    /// فارغة مرفوضة، ولا طلب جسور من هنا.
    pub fn set_tor_bridges_config(
        &mut self,
        entries: Vec<(String, RemainingPrefValue)>,
    ) -> Result<TorStatus, ProfileRemainingError> {
        if entries.iter().any(|(key, _)| key.trim().is_empty()) {
            return Err(ProfileRemainingError::InvalidValue("empty bridge key"));
        }
        self.set_pref(BRIDGES_CONFIG, RemainingPrefValue::Dict(entries));
        self.record(RemainingEventKind::TorPrefChanged {
            name: BRIDGES_CONFIG,
        });
        Ok(self.tor_status())
    }

    pub fn mark_builtin_bridges_requested(&mut self, at_unix: i64) -> TorStatus {
        self.set_pref(
            BUILTIN_BRIDGES_REQUEST_TIME,
            RemainingPrefValue::Int(at_unix),
        );
        self.record(RemainingEventKind::TorPrefChanged {
            name: BUILTIN_BRIDGES_REQUEST_TIME,
        });
        self.tor_status()
    }

    /// بروكسي Tor SOCKS خاص: عنوان IP صالح ومنفذ غير صفري
    /// معًا، أو فارغ/صفر معًا للعملية المضمّنة؛ نصف إعداد
    /// مرفوض حتى لا تُوجَّه نافذة Tor لوجهة ناقصة.
    pub fn set_tor_custom_proxy(
        &mut self,
        address: &str,
        port: u16,
    ) -> Result<TorStatus, ProfileRemainingError> {
        let address = address.trim();
        if address.is_empty() && port == 0 {
            self.set_pref(
                CUSTOM_PROXY_ADDRESS,
                RemainingPrefValue::String(String::new()),
            );
            self.set_pref(CUSTOM_PROXY_PORT, RemainingPrefValue::Int(0));
        } else {
            if address.parse::<IpAddr>().is_err() || port == 0 {
                return Err(ProfileRemainingError::InvalidValue(
                    "custom tor proxy needs an IP address and a port",
                ));
            }
            self.set_pref(
                CUSTOM_PROXY_ADDRESS,
                RemainingPrefValue::String(address.to_string()),
            );
            self.set_pref(CUSTOM_PROXY_PORT, RemainingPrefValue::Int(i64::from(port)));
        }
        self.record(RemainingEventKind::TorPrefChanged {
            name: CUSTOM_PROXY_ADDRESS,
        });
        Ok(self.tor_status())
    }

    pub fn tor_status(&self) -> TorStatus {
        let address = self
            .prefs
            .get(CUSTOM_PROXY_ADDRESS)
            .and_then(RemainingPrefValue::as_str)
            .unwrap_or_default();
        let port = self
            .prefs
            .get(CUSTOM_PROXY_PORT)
            .and_then(RemainingPrefValue::as_int)
            .unwrap_or(0);
        let proxy_mode = if address.is_empty() || port <= 0 {
            TorProxyMode::EmbeddedTor
        } else {
            TorProxyMode::CustomProxy {
                address: address.to_string(),
                port: port as u16,
            }
        };
        TorStatus {
            tor_disabled: self.pref_bool(TOR_DISABLED),
            auto_onion_redirect: self.pref_bool(AUTO_ONION_REDIRECT),
            proxy_mode,
            bridges_configured: matches!(
                self.prefs.get(BRIDGES_CONFIG),
                Some(RemainingPrefValue::Dict(entries)) if !entries.is_empty()
            ),
            builtin_bridges_request_time: self
                .prefs
                .get(BUILTIN_BRIDGES_REQUEST_TIME)
                .and_then(RemainingPrefValue::as_int),
            profile_id: TOR_PROFILE_ID,
            profile_dir: TOR_PROFILE_DIR,
        }
    }

    /// قرار تنقّل مضيف: onion مع التوجيه التلقائي يفتح
    /// نافذة Tor ببروفايلها المسمّى في الجزيرة.
    pub fn onion_navigation_decision(&self, host: &str) -> OnionNavigationOutcome {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if !host.ends_with(".onion") {
            return OnionNavigationOutcome::StayInCurrentWindow;
        }
        if self.pref_bool(TOR_DISABLED) {
            return OnionNavigationOutcome::BlockedTorDisabled;
        }
        if self.pref_bool(AUTO_ONION_REDIRECT) {
            OnionNavigationOutcome::OpenInTorWindow {
                profile_id: TOR_PROFILE_ID,
                profile_dir: TOR_PROFILE_DIR,
            }
        } else {
            OnionNavigationOutcome::NeedsExplicitTorWindow
        }
    }

    // ---- playlist/buildflags ----

    /// حالة Playlist: التجاوز إن حضر يسبق الاشتقاق كما
    /// `declare_args`، والافتراضيان معروضان للتشخيص.
    pub fn playlist_status(&self) -> PlaylistStatus {
        let default_enabled = enable_playlist(self.config.is_brave_origin_branded);
        let enabled = enable_playlist_arg(
            self.config.playlist_override,
            self.config.is_brave_origin_branded,
        );
        PlaylistStatus {
            enabled,
            webui_enabled: enable_playlist_webui_arg(
                self.config.playlist_webui_override,
                enabled,
                self.config.toolkit_views,
            ),
            default_enabled,
            default_webui_enabled: enable_playlist_webui(
                default_enabled,
                self.config.toolkit_views,
            ),
            item_count: self.playlist_items.len(),
        }
    }

    /// إضافة عنصر Playlist محلي؛ معطلة بأعلام البناء =
    /// رفض مسمّى، والمعرّف المكرر مرفوض لا يُستبدل صامتًا.
    pub fn add_playlist_item(
        &mut self,
        item: PlaylistItem,
    ) -> Result<PlaylistStatus, ProfileRemainingError> {
        if !self.playlist_status().enabled {
            return Err(ProfileRemainingError::PlaylistDisabled);
        }
        if item.id.trim().is_empty() || item.url.trim().is_empty() {
            return Err(ProfileRemainingError::InvalidValue(
                "playlist item needs id and url",
            ));
        }
        if self
            .playlist_items
            .iter()
            .any(|existing| existing.id == item.id)
        {
            return Err(ProfileRemainingError::DuplicatePlaylistItem(item.id));
        }
        self.record(RemainingEventKind::PlaylistItemAdded {
            id: item.id.clone(),
        });
        self.playlist_items.push(item);
        Ok(self.playlist_status())
    }

    pub fn remove_playlist_item(
        &mut self,
        id: &str,
    ) -> Result<PlaylistStatus, ProfileRemainingError> {
        let Some(position) = self.playlist_items.iter().position(|item| item.id == id) else {
            return Err(ProfileRemainingError::PlaylistItemNotFound(id.to_string()));
        };
        self.playlist_items.remove(position);
        self.record(RemainingEventKind::PlaylistItemRemoved { id: id.to_string() });
        Ok(self.playlist_status())
    }

    pub fn playlist_items(&self) -> &[PlaylistItem] {
        &self.playlist_items
    }

    /// فتح صفحة Playlist: بوابة الواجهة من أعلام البناء،
    /// والعناصر المحلية هي ما تعرضه الصفحة.
    pub fn open_playlist_page(&self) -> Result<&[PlaylistItem], ProfileRemainingError> {
        let status = self.playlist_status();
        if !status.enabled {
            return Err(ProfileRemainingError::PlaylistDisabled);
        }
        if !status.webui_enabled {
            return Err(ProfileRemainingError::PlaylistWebUiDisabled);
        }
        Ok(&self.playlist_items)
    }
}
