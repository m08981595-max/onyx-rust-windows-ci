//! موجة 11أ: توصيل إنتاجي لوحدات wallet/rewards الجديدة
//! (brave_wallet_constants/solana_address/fil_address و
//! prefix_util/media_helper/event_log/notification_keys/
//! rewards_parameters_provider) عبر خدمة بروفايل wave7.
//! قرارات محلية فقط؛ أي فعل خادمي (رصيد/إرسال/جلب
//! بارامترات/ربط محفظة خارجية) بوابته NeedsOwnService،
//! بلا وجهات/مفاتيح Brave.

use super::{ProfileWave7, Wave7Gate};
use onyx_rust_rewards::event_log::{
    get_event_log_key_for_linking_result, ConnectExternalWalletResult, K_RECURRING_TIP_ADDED,
    K_RECURRING_TIP_REMOVED,
};
use onyx_rust_rewards::media_helper::{extract_data, get_media_key};
use onyx_rust_rewards::notification_keys::{K_SELF_CUSTODY_AVAILABLE, K_WALLET_DISCONNECTED};
use onyx_rust_rewards::prefix_util::{
    get_hash_prefix_in_hex, get_hash_prefix_raw, K_MAX_PREFIX_SIZE, K_MIN_PREFIX_SIZE,
};
use onyx_rust_rewards::rewards_parameters_provider::{
    dict_to_parameters, parameters_to_dict, DictValue, RewardsParameters, K_ERROR_RETRY_INTERVAL,
    K_RANDOM_DELAY, K_REFRESH_INTERVAL,
};
use onyx_rust_wallet::brave_wallet_constants::{
    K_SOLANA_HASH_SIZE, K_SOLANA_KEYPAIR_SIZE, K_SOLANA_MAX_TX_SIZE, K_SOLANA_PRIKEY_SIZE,
    K_SOLANA_PUBKEY_SIZE, K_SOLANA_SIGNATURE_SIZE, K_SR25519_PKCS8_SIZE, K_SR25519_PUBLIC_KEY_SIZE,
    K_SR25519_SECRET_KEY_SIZE, K_SR25519_SEED_SIZE, K_SR25519_SIGNATURE_SIZE,
};
use onyx_rust_wallet::eth_address::EthAddress;
use onyx_rust_wallet::fil_address::{FilAddress, FilecoinAddressProtocol};
use onyx_rust_wallet::hex_utils::to_hex_bytes;
use onyx_rust_wallet::solana_address::SolanaAddress;

/// حالة موجة 11أ داخل خدمة wave7: كاش بارامترات Rewards
/// المحلي بصيغة تخزين الأصل، وسجل أحداث/إشعارات محلي
/// بمفاتيح الوحدات المترجمة؛ لا أسرار ولا وجهات.
#[derive(Default)]
pub struct Wave11aState {
    pub(crate) rewards_parameters_dict: Option<DictValue>,
    pub(crate) rewards_event_log: Vec<&'static str>,
    pub(crate) rewards_notifications: Vec<&'static str>,
}

/// سقف قوائم مفاتيح Rewards المحلية (سجل/إشعارات):
/// الأقدم يسقط أولًا حتى لا تنمو ذاكرة/قرص البروفايل
/// بلا حد؛ مفاتيح فقط، لا محتوى ولا أسرار.
pub(crate) const REWARDS_KEY_LIST_CAP: usize = 4096;

pub(crate) fn push_rewards_key(list: &mut Vec<&'static str>, key: &'static str) {
    if list.len() >= REWARDS_KEY_LIST_CAP {
        list.drain(..list.len() + 1 - REWARDS_KEY_LIST_CAP);
    }
    list.push(key);
}

/// نتيجة فحص عنوان Solana محلي (solana_address +
/// brave_wallet_constants): إعادة ترميز ومفتاح عام
/// وأحجام الثوابت؛ الرصيد/الإرسال خادمي بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolanaWalletOutcome {
    pub valid_address: bool,
    pub reencoded: Option<String>,
    pub is_zero_address: bool,
    pub public_key_hex: Option<String>,
    /// أحجام الثوابت الأحد عشر بترتيب هيدر الأصل.
    pub constant_sizes: [usize; 11],
    pub gate: Wave7Gate,
}

/// نتيجة فحص عنوان Filecoin محلي (fil_address):
/// بروتوكول وشبكة وإعادة ترميز وبايتات/CBOR؛ الإرسال
/// خادمي بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilWalletOutcome {
    pub valid_address: bool,
    pub protocol: Option<FilecoinAddressProtocol>,
    pub network: Option<String>,
    pub is_main_net: bool,
    pub reencoded: Option<String>,
    pub bytes_hex: Option<String>,
    pub cbor_bytes_hex: Option<String>,
    pub gate: Wave7Gate,
}

/// نتيجة بادئة hash ناشر محلية (prefix_util).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsPrefixOutcome {
    pub raw_len: usize,
    pub hex: Option<String>,
    pub min_prefix_size: usize,
    pub max_prefix_size: usize,
    pub gate: Wave7Gate,
}

/// نتيجة بارامترات Rewards من الكاش المحلي
/// (rewards_parameters_provider): قراءة/تخزين محليان،
/// والجلب من خادمنا المقابل غير قائم بعد.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardsParametersOutcome {
    pub parameters: Option<RewardsParameters>,
    pub cached_locally: bool,
    pub refresh_interval_secs: u64,
    pub error_retry_interval_secs: u64,
    pub random_delay_secs: u64,
    pub gate: Wave7Gate,
}

impl ProfileWave7 {
    /// حدث فحص عنوان Solana في صفحة محفظة/تنقل.
    pub fn on_wallet_solana_address(&mut self, address: &str) -> SolanaWalletOutcome {
        self.wallet_checks += 1;
        let constant_sizes = [
            K_SOLANA_KEYPAIR_SIZE,
            K_SOLANA_SIGNATURE_SIZE,
            K_SOLANA_PRIKEY_SIZE,
            K_SOLANA_PUBKEY_SIZE,
            K_SOLANA_HASH_SIZE,
            K_SOLANA_MAX_TX_SIZE,
            K_SR25519_SEED_SIZE,
            K_SR25519_SECRET_KEY_SIZE,
            K_SR25519_PUBLIC_KEY_SIZE,
            K_SR25519_SIGNATURE_SIZE,
            K_SR25519_PKCS8_SIZE,
        ];
        match SolanaAddress::from_base58(address) {
            Some(parsed) => SolanaWalletOutcome {
                valid_address: parsed.to_base58() == address,
                reencoded: Some(parsed.to_base58()),
                is_zero_address: parsed == SolanaAddress::zero_address(),
                public_key_hex: Some(to_hex_bytes(parsed.bytes())),
                constant_sizes,
                gate: Wave7Gate::NeedsOwnService,
            },
            None => SolanaWalletOutcome {
                valid_address: false,
                reencoded: None,
                is_zero_address: false,
                public_key_hex: None,
                constant_sizes,
                gate: Wave7Gate::InvalidInput,
            },
        }
    }

    /// ترميز مفتاح عام Solana من بايتات محلية؛ حجم غير
    /// 32 يُرفض typed كما `FromBytes` الأصل.
    pub fn on_wallet_solana_payload(&mut self, payload: &[u8]) -> Option<String> {
        self.wallet_checks += 1;
        SolanaAddress::from_bytes(payload).map(|address| address.to_base58())
    }

    /// حدث فحص عنوان Filecoin في صفحة محفظة/تنقل.
    pub fn on_wallet_fil_address(&mut self, address: &str) -> FilWalletOutcome {
        self.wallet_checks += 1;
        let parsed = FilAddress::from_address(address);
        if parsed.is_empty() {
            return FilWalletOutcome {
                valid_address: false,
                protocol: None,
                network: None,
                is_main_net: false,
                reencoded: None,
                bytes_hex: None,
                cbor_bytes_hex: None,
                gate: Wave7Gate::InvalidInput,
            };
        }
        FilWalletOutcome {
            valid_address: FilAddress::is_valid_address(address),
            protocol: Some(parsed.protocol()),
            network: Some(parsed.network().to_string()),
            is_main_net: parsed.is_main_net(),
            reencoded: Some(parsed.encode_as_string()),
            bytes_hex: Some(to_hex_bytes(&parsed.get_bytes())),
            cbor_bytes_hex: Some(to_hex_bytes(&parsed.get_bytes_for_cbor())),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// تحويل عنوان Ethereum محلي إلى Filecoin مفوَّض
    /// f410/t410 (fil_address) لعرضه في المحفظة.
    pub fn on_wallet_fil_from_eth(
        &mut self,
        eth_address: &str,
        is_mainnet: bool,
    ) -> Option<String> {
        self.wallet_checks += 1;
        let parsed = EthAddress::from_0x_hex(eth_address)?;
        let fil = FilAddress::from_fevm_address(is_mainnet, &parsed);
        (!fil.is_empty()).then(|| fil.encode_as_string())
    }

    /// بادئة hash لمفتاح ناشر لمقارنتها بقائمة محلية؛
    /// حجم خارج حدّي الأصل أو مفتاح فارغ يُرفض typed
    /// قبل `DCHECK` الأصل.
    pub fn on_rewards_publisher_prefix(
        &mut self,
        publisher_key: &str,
        prefix_size: usize,
    ) -> RewardsPrefixOutcome {
        self.rewards_checks += 1;
        if publisher_key.is_empty() || prefix_size == 0 || prefix_size > K_MAX_PREFIX_SIZE {
            return RewardsPrefixOutcome {
                raw_len: 0,
                hex: None,
                min_prefix_size: K_MIN_PREFIX_SIZE,
                max_prefix_size: K_MAX_PREFIX_SIZE,
                gate: Wave7Gate::InvalidInput,
            };
        }
        RewardsPrefixOutcome {
            raw_len: get_hash_prefix_raw(publisher_key, prefix_size).len(),
            hex: Some(get_hash_prefix_in_hex(publisher_key, prefix_size)),
            min_prefix_size: K_MIN_PREFIX_SIZE,
            max_prefix_size: K_MAX_PREFIX_SIZE,
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// مفتاح ناشر وسائط واستخراج معرّفه من نص صفحة وصل
    /// محليًا (media_helper)؛ لا طلب oembed ولا وجهة.
    pub fn on_rewards_media_key(
        &mut self,
        media_id: &str,
        media_type: &str,
        page_text: &str,
        match_after: &str,
        match_until: &str,
    ) -> (String, String, Wave7Gate) {
        self.rewards_checks += 1;
        (
            get_media_key(media_id, media_type),
            extract_data(page_text, match_after, match_until).to_string(),
            Wave7Gate::NeedsOwnService,
        )
    }

    /// نتيجة ربط محفظة خارجية وصلت من حدّ خدمتنا
    /// المقابلة: مفتاح حدثها المحلي يُسجَّل (event_log)؛
    /// الربط نفسه لا يحدث هنا ولا عند Brave.
    pub fn on_rewards_linking_result(
        &mut self,
        result: ConnectExternalWalletResult,
    ) -> (&'static str, usize, Wave7Gate) {
        self.rewards_checks += 1;
        let key = get_event_log_key_for_linking_result(result);
        if !key.is_empty() {
            push_rewards_key(&mut self.wave11a.rewards_event_log, key);
        }
        (
            key,
            self.wave11a.rewards_event_log.len(),
            Wave7Gate::NeedsOwnService,
        )
    }

    /// حدث إكرامية متكررة محلي بمفتاحي event_log.
    pub fn on_rewards_recurring_tip_event(&mut self, added: bool) -> (&'static str, usize) {
        self.rewards_checks += 1;
        let key = if added {
            K_RECURRING_TIP_ADDED
        } else {
            K_RECURRING_TIP_REMOVED
        };
        push_rewards_key(&mut self.wave11a.rewards_event_log, key);
        (key, self.wave11a.rewards_event_log.len())
    }

    /// إشعارات محفظة محلية بمفاتيح notification_keys
    /// بحسب حالة سلّمها المضيف؛ العرض قراره.
    pub fn on_rewards_wallet_notifications(
        &mut self,
        wallet_disconnected: bool,
        self_custody_available: bool,
    ) -> Vec<&'static str> {
        self.rewards_checks += 1;
        let mut queued = Vec::new();
        if wallet_disconnected {
            queued.push(K_WALLET_DISCONNECTED);
        }
        if self_custody_available {
            queued.push(K_SELF_CUSTODY_AVAILABLE);
        }
        for key in &queued {
            push_rewards_key(&mut self.wave11a.rewards_notifications, key);
        }
        queued
    }

    /// قراءة بارامترات Rewards من كاش محلي بصيغة تخزين
    /// الأصل، أو تخزين قاموس وصل من حدّ خدمتنا ثم
    /// قراءته؛ الجلب نفسه NeedsOwnService.
    pub fn on_rewards_parameters_cached(
        &mut self,
        dict: Option<DictValue>,
    ) -> RewardsParametersOutcome {
        self.rewards_checks += 1;
        if let Some(dict) = dict {
            self.wave11a.rewards_parameters_dict = Some(dict);
        }
        let parameters = self
            .wave11a
            .rewards_parameters_dict
            .as_ref()
            .and_then(dict_to_parameters);
        RewardsParametersOutcome {
            cached_locally: parameters.is_some(),
            parameters,
            refresh_interval_secs: K_REFRESH_INTERVAL.as_secs(),
            error_retry_interval_secs: K_ERROR_RETRY_INTERVAL.as_secs(),
            random_delay_secs: K_RANDOM_DELAY.as_secs(),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// تخزين بارامترات وصلت من خدمتنا المقابلة بصيغة
    /// `StoreParameters` المحلية وإعادة قراءتها للتحقق.
    pub fn on_rewards_parameters_store(
        &mut self,
        parameters: &RewardsParameters,
    ) -> RewardsParametersOutcome {
        self.on_rewards_parameters_cached(Some(parameters_to_dict(parameters)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallet_solana_and_fil_events() {
        let mut service = ProfileWave7::default();
        let solana =
            service.on_wallet_solana_address("3Lu176FQzbQJCc8iL9PnmALbpMPhZeknoturApnXRDJw");
        assert!(solana.valid_address);
        assert_eq!(solana.gate, Wave7Gate::NeedsOwnService);
        assert_eq!(solana.constant_sizes[5], 1232);
        assert!(!service.on_wallet_solana_address("123").valid_address);
        assert_eq!(
            service.on_wallet_solana_payload(&[0; 32]).as_deref(),
            Some("11111111111111111111111111111111")
        );
        assert_eq!(service.on_wallet_solana_payload(&[0; 31]), None);

        let fil = service.on_wallet_fil_address("f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y");
        assert!(fil.valid_address);
        assert_eq!(fil.protocol, Some(FilecoinAddressProtocol::Delegated));
        assert!(fil.is_main_net);
        assert_eq!(
            fil.cbor_bytes_hex.as_deref(),
            Some("0x040a8c60a3a9530ddd22f44c0b9c219e55e693335b51")
        );
        assert!(!service.on_wallet_fil_address("nope").valid_address);
        assert_eq!(
            service
                .on_wallet_fil_from_eth("0x8C60a3A9530dDD22F44C0B9c219E55E693335b51", true)
                .as_deref(),
            Some("f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y")
        );
    }

    #[test]
    fn rewards_prefix_media_events_and_parameters() {
        let mut service = ProfileWave7::default();
        let prefix = service.on_rewards_publisher_prefix("abc", 4);
        assert_eq!(prefix.hex.as_deref(), Some("BA7816BF"));
        assert_eq!(prefix.raw_len, 4);
        assert_eq!(
            service.on_rewards_publisher_prefix("", 4).gate,
            Wave7Gate::InvalidInput
        );
        assert_eq!(
            service.on_rewards_publisher_prefix("abc", 33).gate,
            Wave7Gate::InvalidInput
        );

        let (key, extracted, gate) = service.on_rewards_media_key(
            "chan123",
            "youtube",
            "\"channelId\":\"chan123\"",
            "\"channelId\":\"",
            "\"",
        );
        assert_eq!(key, "youtube_chan123");
        assert_eq!(extracted, "chan123");
        assert_eq!(gate, Wave7Gate::NeedsOwnService);

        let (key, log_len, _) =
            service.on_rewards_linking_result(ConnectExternalWalletResult::KycRequired);
        assert_eq!(key, "kyc_required");
        assert_eq!(log_len, 1);
        let (key, log_len, _) =
            service.on_rewards_linking_result(ConnectExternalWalletResult::Success);
        assert_eq!(key, "");
        assert_eq!(log_len, 1);
        assert_eq!(
            service.on_rewards_recurring_tip_event(true),
            ("recurring_tip_added", 2)
        );
        assert_eq!(
            service.on_rewards_wallet_notifications(true, true),
            vec!["wallet_disconnected", "self_custody_available"]
        );
        assert!(service
            .on_rewards_wallet_notifications(false, false)
            .is_empty());

        let empty = service.on_rewards_parameters_cached(None);
        assert!(empty.parameters.is_none());
        assert!(!empty.cached_locally);
        assert_eq!(empty.refresh_interval_secs, 3 * 60 * 60);
        assert_eq!(empty.gate, Wave7Gate::NeedsOwnService);

        let stored = service.on_rewards_parameters_store(&RewardsParameters {
            rate: 0.25,
            tos_version: 1,
            ..Default::default()
        });
        assert!(stored.cached_locally);
        assert_eq!(stored.parameters.expect("params").rate, 0.25);
        let reread = service.on_rewards_parameters_cached(None);
        assert_eq!(reread.parameters.expect("params").tos_version, 1);
    }
}
