// جزء من profile_wave7 — قُسّم في موجة 10 حتى لا تتجاوز عقدة الملف حد 150 حافة.
use super::*;
use onyx_rust_wallet::bech32::{decode, decode_for_bitcoin, encode, encode_for_bitcoin, Encoding};
use onyx_rust_wallet::encoding_utils::{base58_decode, base58_encode_with_check, Ss58Address};
use onyx_rust_wallet::eth_address::EthAddress;
use onyx_rust_wallet::hash_utils::{get_function_hash, namehash};
use onyx_rust_wallet::hex_utils::to_hex_bytes;
use onyx_rust_wallet::string_utils::{
    base10_value_to_int256, base10_value_to_uint256, uint256_value_to_base10,
};

/// نتيجة فحص عنوان/مبلغ محفظة محلي (bech32+string_utils).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletOutcome {
    pub valid_address: bool,
    pub hrp: Option<String>,
    pub encoding: Option<Encoding>,
    pub witness: Option<u8>,
    pub payload_len: usize,
    pub reencoded: Option<String>,
    pub amount_base10: Option<String>,
    pub signed_amount_valid: bool,
    pub gate: Wave7Gate,
}

/// نتيجة فحص عنوان Ethereum محلي (eth_address):
/// صلاحية EIP-55 وchecksum وEIP-1191 بسلسلة hex؛
/// الإرسال/الرصيد خادمي بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EthWalletOutcome {
    pub valid_address: bool,
    pub checksum_address: Option<String>,
    pub eip1191_checksum_address: Option<String>,
    pub is_zero_address: bool,
    pub gate: Wave7Gate,
}

/// نتيجة فك عنوان SS58 محلي (encoding_utils): بادئة
/// ومفتاح عام وإعادة ترميز مطابقة؛ لا مفتاح خاص هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ss58WalletOutcome {
    pub prefix: Option<u16>,
    pub public_key_hex: Option<String>,
    pub reencoded: Option<String>,
    pub gate: Wave7Gate,
}

impl ProfileWave7 {
    pub fn on_wallet_address_amount(
        &mut self,
        address: &str,
        amount_decimal: &str,
        bitcoin: bool,
    ) -> WalletOutcome {
        self.wallet_checks += 1;
        let decoded = if bitcoin {
            decode_for_bitcoin(address)
        } else {
            decode(address)
        };
        let amount = base10_value_to_uint256(amount_decimal.as_bytes());
        let signed_amount_valid = base10_value_to_int256(amount_decimal.as_bytes()).is_some();
        match decoded {
            Some(result) => {
                let reencoded = if bitcoin {
                    encode_for_bitcoin(&result.data, &result.hrp, result.witness)
                } else {
                    encode(&result.data, &result.hrp, result.encoding)
                };
                WalletOutcome {
                    valid_address: reencoded.eq_ignore_ascii_case(address),
                    hrp: Some(result.hrp),
                    encoding: Some(result.encoding),
                    witness: bitcoin.then_some(result.witness),
                    payload_len: result.data.len(),
                    reencoded: Some(reencoded),
                    amount_base10: amount.map(uint256_value_to_base10),
                    signed_amount_valid,
                    gate: Wave7Gate::NeedsOwnService,
                }
            }
            None => WalletOutcome {
                valid_address: false,
                hrp: None,
                encoding: None,
                witness: None,
                payload_len: 0,
                reencoded: None,
                amount_base10: amount.map(uint256_value_to_base10),
                signed_amount_valid,
                gate: Wave7Gate::InvalidInput,
            },
        }
    }

    /// ترميز عنوان من payload محلي (إنشاء عنوان في
    /// المحفظة)؛ witness فوق 16 يُرفض typed قبل DCHECK.
    pub fn on_wallet_encode_payload(
        &mut self,
        payload: &[u8],
        hrp: &str,
        witness_version: Option<u8>,
    ) -> Option<String> {
        self.wallet_checks += 1;
        match witness_version {
            Some(witness) if witness <= 16 => {
                let encoded = encode_for_bitcoin(payload, hrp, witness);
                (!encoded.is_empty()).then_some(encoded)
            }
            Some(_) => None,
            None => {
                let encoded = encode(payload, hrp, Encoding::Bech32m);
                (!encoded.is_empty()).then_some(encoded)
            }
        }
    }

    /// حدث فحص عنوان Ethereum في صفحة محفظة/تنقل:
    /// `EthAddress` المترجم يفحص EIP-55 ويحسب
    /// checksum وEIP-1191 محليًا؛ أي معاملة خادمية
    /// بوابته خدمتنا، لا شبكة هنا.
    pub fn on_wallet_eth_address(&mut self, address: &str, chain_id_hex: &str) -> EthWalletOutcome {
        self.wallet_checks += 1;
        let parsed = EthAddress::from_0x_hex(address);
        EthWalletOutcome {
            valid_address: EthAddress::is_valid_address(address),
            checksum_address: parsed
                .map(|addr| addr.to_checksum_address(onyx_rust_wallet::Uint256::ZERO)),
            eip1191_checksum_address: EthAddress::to_eip1191_checksum_address(
                address,
                chain_id_hex,
            ),
            is_zero_address: parsed.is_some_and(|addr| addr.is_zero_address()),
            gate: if parsed.is_some() {
                Wave7Gate::NeedsOwnService
            } else {
                Wave7Gate::InvalidInput
            },
        }
    }

    /// ترميز payload محلي Base58 بمجموع تحقق
    /// (encoding_utils) لعرض عنوان/معرّف في المحفظة.
    pub fn on_wallet_base58_check_encode(&mut self, payload: &[u8]) -> String {
        self.wallet_checks += 1;
        base58_encode_with_check(payload)
    }

    /// فك Base58 محلي بطول متوقع صارم؛ فاسد أو طول
    /// مخالف يرجع `None` typed.
    pub fn on_wallet_base58_decode(&mut self, encoded: &str, expected_len: i32) -> Option<Vec<u8>> {
        self.wallet_checks += 1;
        base58_decode(encoded, expected_len, true)
    }

    /// حدث فك عنوان SS58 (Polkadot) في صفحة محفظة:
    /// بادئة ومفتاح عام وإعادة ترميز للتحقق المحلي؛
    /// الإرسال خادمي بوابته خدمتنا.
    pub fn on_wallet_ss58_address(&mut self, address: &str) -> Ss58WalletOutcome {
        self.wallet_checks += 1;
        match Ss58Address::decode(address) {
            Some(decoded) => Ss58WalletOutcome {
                prefix: Some(decoded.prefix),
                public_key_hex: Some(to_hex_bytes(&decoded.public_key)),
                reencoded: decoded.encode(),
                gate: Wave7Gate::NeedsOwnService,
            },
            None => Ss58WalletOutcome {
                prefix: None,
                public_key_hex: None,
                reencoded: None,
                gate: Wave7Gate::InvalidInput,
            },
        }
    }

    /// namehash محلي (EIP-137) لاسم ENS/Unstoppable
    /// وfunction hash لتوقيع عقد، من hash_utils
    /// المترجمة؛ الحل/الاستدعاء خادمي بوابته خدمتنا.
    pub fn on_wallet_namehash_and_function_hash(
        &mut self,
        name: &str,
        function_signature: &str,
    ) -> (String, String, Wave7Gate) {
        self.wallet_checks += 1;
        (
            to_hex_bytes(&namehash(name)),
            get_function_hash(function_signature),
            Wave7Gate::NeedsOwnService,
        )
    }
}
