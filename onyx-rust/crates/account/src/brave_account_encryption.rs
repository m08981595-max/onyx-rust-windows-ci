// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! تشفير بيانات الحساب عبر مشفّر نظام التشغيل —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_account/brave_account_encryption.h`
//! - `components/brave_account/brave_account_encryption.cc`
//!
//! محلي بحت: نص مشفر Base64 يمر عبر prefs/JSON كما
//! الأصل؛ لا وجهة ولا مفتاح هنا، والمشفّر نفسه عند
//! المضيف.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `os_crypt_async::Encryptor` حدّ مضيف
//!   ([`AccountEncryptor`])؛ فشله يعيد سلسلة فارغة
//!   كما الأصل، والمدخل الفارغ فارغ بلا استدعاء.
//! - callbacks اختبار OSCrypt العالمية في الأصل
//!   (`SetOSCryptCallbacksForTesting` مع
//!   `CHECK_IS_TEST`) مدخلان صريحان اختياريان هنا
//!   بدل حالة عالمية، بنفس الأولوية على المشفّر.
//! - `base::Base64Encode/Decode` قياسيان مكتوبان
//!   هنا؛ فك Base64 الفاسد يعيد فارغًا كما الأصل.

/// حدّ مضيف مشفّر نظام التشغيل.
pub trait AccountEncryptor {
    /// يقابل `Encryptor::EncryptString`.
    fn encrypt_string(&self, plain_text: &str) -> Option<Vec<u8>>;
    /// يقابل `Encryptor::DecryptString`.
    fn decrypt_string(&self, encrypted: &[u8]) -> Option<String>;
}

pub type OsCryptCallback = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

// Encrypts/decrypts Brave Account data via `os_crypt_async::Encryptor`, with
// base64-encoded ciphertext so values can safely round-trip through
// prefs/JSON. (تعليق الأصل حرفيًا)
/// يقابل `BraveAccountEncryption`.
pub struct BraveAccountEncryption<E: AccountEncryptor> {
    encryptor: E,
    encrypt_callback_for_testing: Option<OsCryptCallback>,
    decrypt_callback_for_testing: Option<OsCryptCallback>,
}

impl<E: AccountEncryptor> BraveAccountEncryption<E> {
    pub fn new(encryptor: E) -> Self {
        Self {
            encryptor,
            encrypt_callback_for_testing: None,
            decrypt_callback_for_testing: None,
        }
    }

    /// يقابل `SetOSCryptCallbacksForTesting` كمدخل
    /// صريح (انظر رأس الوحدة).
    pub fn set_os_crypt_callbacks_for_testing(
        &mut self,
        encrypt_callback: Option<OsCryptCallback>,
        decrypt_callback: Option<OsCryptCallback>,
    ) {
        self.encrypt_callback_for_testing = encrypt_callback;
        self.decrypt_callback_for_testing = decrypt_callback;
    }

    pub fn encrypt(&self, plain_text: &str) -> String {
        if plain_text.is_empty() {
            return String::new();
        }
        let encrypted = if let Some(callback) = &self.encrypt_callback_for_testing {
            match callback(plain_text) {
                Some(encrypted) => encrypted.into_bytes(),
                None => return String::new(),
            }
        } else {
            match self.encryptor.encrypt_string(plain_text) {
                Some(encrypted) => encrypted,
                None => return String::new(),
            }
        };
        base64_encode(&encrypted)
    }

    pub fn decrypt(&self, base64: &str) -> String {
        if base64.is_empty() {
            return String::new();
        }
        let Some(encrypted) = base64_decode(base64) else {
            return String::new();
        };
        if let Some(callback) = &self.decrypt_callback_for_testing {
            // callback الأصل يأخذ النص المشفر سلسلة.
            let encrypted_string = String::from_utf8_lossy(&encrypted).into_owned();
            return callback(&encrypted_string).unwrap_or_default();
        }
        self.encryptor
            .decrypt_string(&encrypted)
            .unwrap_or_default()
    }
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// يقابل `base::Base64Encode` القياسي بحشو `=`.
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(BASE64_ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64_ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64_ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// يقابل `base::Base64Decode`: رفض الحروف خارج
/// الأبجدية والحشو الفاسد.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let value = |byte: u8| -> Option<u32> {
        BASE64_ALPHABET
            .iter()
            .position(|&c| c == byte)
            .map(|pos| pos as u32)
    };
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (index, chunk) in bytes.chunks(4).enumerate() {
        let is_last = (index + 1) * 4 == bytes.len();
        let padding = chunk.iter().filter(|&&b| b == b'=').count();
        if padding > 0 && (!is_last || padding > 2) {
            return None;
        }
        if padding == 1 && chunk[3] != b'=' {
            return None;
        }
        if padding == 2 && (chunk[2] != b'=' || chunk[3] != b'=') {
            return None;
        }
        let v0 = value(chunk[0])?;
        let v1 = value(chunk[1])?;
        let v2 = if padding == 2 { 0 } else { value(chunk[2])? };
        let v3 = if padding >= 1 { 0 } else { value(chunk[3])? };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push((triple >> 16) as u8);
        if padding < 2 {
            out.push((triple >> 8) as u8);
        }
        if padding < 1 {
            out.push(triple as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ReverseEncryptor {
        fail: bool,
    }

    impl AccountEncryptor for ReverseEncryptor {
        fn encrypt_string(&self, plain_text: &str) -> Option<Vec<u8>> {
            if self.fail {
                None
            } else {
                Some(plain_text.bytes().rev().collect())
            }
        }
        fn decrypt_string(&self, encrypted: &[u8]) -> Option<String> {
            if self.fail {
                None
            } else {
                String::from_utf8(encrypted.iter().rev().copied().collect()).ok()
            }
        }
    }

    #[test]
    fn base64_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_decode("Zm9vYmFy"), Some(b"foobar".to_vec()));
        assert_eq!(base64_decode("Zg=="), Some(b"f".to_vec()));
        assert_eq!(base64_decode("Zm8="), Some(b"fo".to_vec()));
        assert_eq!(base64_decode("!!!"), None);
        assert_eq!(base64_decode("Zg"), None);
        assert_eq!(base64_decode("Z==g"), None);
    }

    #[test]
    fn encrypt_decrypt_round_trip_and_empty() {
        let encryption = BraveAccountEncryption::new(ReverseEncryptor { fail: false });
        assert_eq!(encryption.encrypt(""), "");
        assert_eq!(encryption.decrypt(""), "");
        let encrypted = encryption.encrypt("token");
        assert_ne!(encrypted, "token");
        assert_eq!(encryption.decrypt(&encrypted), "token");
        assert_eq!(encryption.decrypt("not-base64!"), "");
    }

    #[test]
    fn failures_return_empty_and_testing_callbacks_win() {
        let mut encryption = BraveAccountEncryption::new(ReverseEncryptor { fail: true });
        assert_eq!(encryption.encrypt("token"), "");
        assert_eq!(encryption.decrypt("dG9rZW4="), "");

        encryption.set_os_crypt_callbacks_for_testing(
            Some(Box::new(|plain| Some(format!("enc:{plain}")))),
            Some(Box::new(|encrypted| {
                encrypted.strip_prefix("enc:").map(str::to_string)
            })),
        );
        let encrypted = encryption.encrypt("token");
        assert_eq!(encryption.decrypt(&encrypted), "token");
    }
}
