// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مخزن بادئات hash — ترجمة إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/engine/hash_prefix_store.h`
//! - `components/brave_rewards/core/engine/hash_prefix_store.cc`
//! - اختباراتها: `hash_prefix_store_unittest.cc` (انظر أدناه).
//!
//! تخزين واسترجاع قائمة بادئات مرتبة في ملف محلي بصيغة
//! الأصل نفسها: إصدار u32 وحجم بادئة u32 وعدد u64
//! (little-endian) ثم البادئات. محلي بحت: ملف على القرص
//! وSHA-256 محلي، بلا أي وجهة شبكية؛ من يجلب القائمة
//! أصلًا خارج هذه الوحدة كما في الأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::MemoryMappedFile` في الأصل يقابله هنا قراءة
//!   الملف كله في الذاكرة (`std::fs::read`)؛ الصيغة
//!   والتحقق والبحث كما الأصل، وبصمة الذاكرة أكبر.
//! - `crypto::hash::Sha256` (Chromium) أُعيد تنفيذها هنا
//!   بلا تبعيات وتُثبت بمتجهات SHA-256 القياسية في
//!   الاختبارات.
//! - واجهة mojom (`mojom::HashPrefixStore` وcallbacks)
//!   و`SEQUENCE_CHECKER` عند حد الربط؛ الدوال المتزامنة
//!   الأصلية هي المترجمة.
//! - كتابة الأصل أربع كتابات متتابعة قد تترك ملفًا جزئيًا
//!   عند فشل وسطي؛ هنا كتابة واحدة للبايتات نفسها.

use std::path::PathBuf;

use crate::hash_prefix_iterator::HashPrefixIterator;

const FILE_VERSION: u32 = 1;
const MIN_PREFIX_SIZE: u32 = 4;
const MAX_PREFIX_SIZE: u32 = 32;

fn is_valid_prefix_size(prefix_size: usize) -> bool {
    prefix_size >= MIN_PREFIX_SIZE as usize && prefix_size <= MAX_PREFIX_SIZE as usize
}

fn get_prefix_count(byte_length: usize, prefix_size: usize) -> Option<usize> {
    if prefix_size == 0 || !byte_length.is_multiple_of(prefix_size) {
        return None;
    }
    Some(byte_length / prefix_size)
}

struct FileParts {
    version: u32,
    prefix_size: u32,
    prefix_count: u64,
    prefixes: Vec<u8>,
}

fn is_valid_file(parts: &FileParts) -> bool {
    if parts.version != FILE_VERSION || !is_valid_prefix_size(parts.prefix_size as usize) {
        return false;
    }
    match get_prefix_count(parts.prefixes.len(), parts.prefix_size as usize) {
        Some(count) => count as u64 == parts.prefix_count,
        None => false,
    }
}

fn parse_file(bytes: &[u8]) -> Option<FileParts> {
    if bytes.len() < 16 {
        return None;
    }
    let parts = FileParts {
        version: u32::from_le_bytes(bytes[0..4].try_into().ok()?),
        prefix_size: u32::from_le_bytes(bytes[4..8].try_into().ok()?),
        prefix_count: u64::from_le_bytes(bytes[8..16].try_into().ok()?),
        prefixes: bytes[16..].to_vec(),
    };
    if is_valid_file(&parts) {
        Some(parts)
    } else {
        None
    }
}

/// SHA-256 قياسية (FIPS 180-4) بلا تبعيات؛ تقابل
/// `crypto::hash::Sha256` في الأصل.
pub(crate) fn sha256(input: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut message = input.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().expect("4 bytes"));
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// يقابل `brave_rewards::internal::HashPrefixStore`.
/// العمليات تحجب الخيط الحالي على IO كما في تعليق الأصل.
pub struct HashPrefixStore {
    file_path: PathBuf,
    prefixes: Vec<u8>,
    prefix_size: usize,
    open_called: bool,
    opened: bool,
}

impl HashPrefixStore {
    /// يقابل المنشئ `(path)`.
    pub fn new(path: PathBuf) -> Self {
        Self {
            file_path: path,
            prefixes: Vec::new(),
            prefix_size: 0,
            open_called: false,
            opened: false,
        }
    }

    /// يقابل `Open()`: يفتح إن لم يكن مفتوحًا.
    pub fn open(&mut self) -> bool {
        if self.opened {
            return true;
        }
        self.open_called = true;
        let Ok(bytes) = std::fs::read(&self.file_path) else {
            return false;
        };
        let Some(parts) = parse_file(&bytes) else {
            return false;
        };
        self.prefixes = parts.prefixes;
        self.prefix_size = parts.prefix_size as usize;
        self.opened = true;
        true
    }

    /// يقابل `Close()`.
    pub fn close(&mut self) {
        self.prefixes = Vec::new();
        self.prefix_size = 0;
        self.open_called = false;
        self.opened = false;
    }

    /// يقابل `UpdatePrefixes(prefixes, prefix_size)`:
    /// يغلق أولًا كما الأصل، ثم يتحقق ويكتب الملف.
    pub fn update_prefixes(&mut self, prefixes: &[u8], prefix_size: usize) -> bool {
        self.close();
        if !is_valid_prefix_size(prefix_size) {
            return false;
        }
        let Some(prefix_count) = get_prefix_count(prefixes.len(), prefix_size) else {
            return false;
        };
        let mut bytes = Vec::with_capacity(16 + prefixes.len());
        bytes.extend_from_slice(&FILE_VERSION.to_le_bytes());
        bytes.extend_from_slice(&(prefix_size as u32).to_le_bytes());
        bytes.extend_from_slice(&(prefix_count as u64).to_le_bytes());
        bytes.extend_from_slice(prefixes);
        std::fs::write(&self.file_path, bytes).is_ok()
    }

    /// يقابل `ContainsPrefix(value)`: يفتح عند أول استعمال،
    /// ويبحث ثنائيًا عن أول `prefix_size` بايت من SHA-256.
    pub fn contains_prefix(&mut self, value: &[u8]) -> bool {
        if !self.open_called {
            self.open();
        }
        if self.prefix_size == 0 {
            return false;
        }
        let hash = sha256(value);
        let needle = &hash[..self.prefix_size];
        let prefix_count = self.prefixes.len() / self.prefix_size;
        let (mut lo, mut hi) = (0usize, prefix_count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let current = HashPrefixIterator::new(&self.prefixes, mid, self.prefix_size).current();
            match current.cmp(needle) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return true,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // حالات hash_prefix_store_unittest.cc نفسها بأسمائها وبياناتها.
    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "onyx-rewards-hash-prefix-{}-{name}",
            std::process::id()
        ))
    }

    fn make_file_header(version: u32, prefix_size: u32, prefix_count: u64) -> [u8; 16] {
        let mut header = [0u8; 16];
        header[0..4].copy_from_slice(&version.to_le_bytes());
        header[4..8].copy_from_slice(&prefix_size.to_le_bytes());
        header[8..16].copy_from_slice(&prefix_count.to_le_bytes());
        header
    }

    fn make_prefix_string(prefix_size: usize, values: &[&str]) -> Vec<u8> {
        let mut hash_values: Vec<Vec<u8>> = values
            .iter()
            .map(|value| sha256(value.as_bytes())[..prefix_size].to_vec())
            .collect();
        hash_values.sort();
        hash_values.concat()
    }

    #[test]
    fn sha256_standard_vectors() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn file_does_not_exist() {
        let path = temp_path("missing");
        let _ = std::fs::remove_file(&path);
        let mut store = HashPrefixStore::new(path);
        assert!(!store.open());
        assert!(!store.contains_prefix(b"test-value"));
    }

    #[test]
    fn empty_file() {
        let path = temp_path("empty");
        std::fs::write(&path, b"").unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        assert!(!store.contains_prefix(b"test-value"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_file_header() {
        let path = temp_path("bad-header");
        std::fs::write(&path, b"--------").unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        assert!(!store.contains_prefix(b"test-value"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_file_version() {
        let path = temp_path("bad-version");
        std::fs::write(&path, make_file_header(2, 4, 0)).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_prefix_size() {
        let path = temp_path("bad-size");
        std::fs::write(&path, make_file_header(1, 1024, 0)).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_prefix_count() {
        let path = temp_path("bad-count");
        let mut content = make_file_header(1, 4, 1).to_vec();
        content.extend(b"?");
        std::fs::write(&path, content).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrong_prefix_count() {
        let path = temp_path("wrong-count");
        let mut content = make_file_header(1, 4, 0).to_vec();
        content.extend(b"????");
        std::fs::write(&path, content).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_data_length() {
        let path = temp_path("bad-length");
        let mut content = make_file_header(1, 4, 0).to_vec();
        content.extend(b"?");
        std::fs::write(&path, content).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(!store.open());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zero_prefixes() {
        let path = temp_path("zero");
        std::fs::write(&path, make_file_header(1, 4, 0)).unwrap();
        let mut store = HashPrefixStore::new(path.clone());
        assert!(store.open());
        assert!(!store.contains_prefix(b"test-value"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn with_prefixes() {
        let path = temp_path("with-prefixes");
        let _ = std::fs::remove_file(&path);
        let mut store = HashPrefixStore::new(path.clone());
        let prefix_size = 4;
        let data = make_prefix_string(
            prefix_size,
            &[
                "test-value-1",
                "test-value-2",
                "test-value-3",
                "test-value-4",
                "test-value-5",
                "test-value-6",
                "test-value-7",
                "test-value-8",
                "test-value-9",
            ],
        );
        assert!(store.update_prefixes(&data, prefix_size));
        assert!(store.contains_prefix(b"test-value-4"));
        assert!(store.contains_prefix(b"test-value-1"));
        assert!(store.contains_prefix(b"test-value-9"));
        assert!(!store.contains_prefix(b"test-value-0"));

        let data = make_prefix_string(prefix_size, &["test-value-10"]);
        assert!(store.update_prefixes(&data, prefix_size));
        assert!(store.contains_prefix(b"test-value-10"));
        assert!(!store.contains_prefix(b"test-value-1"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn update_empty() {
        let path = temp_path("update-empty");
        let _ = std::fs::remove_file(&path);
        let mut store = HashPrefixStore::new(path.clone());
        let prefix_size = 8;
        assert!(store.update_prefixes(b"", prefix_size));
        assert!(!store.contains_prefix(b"test-value-1"));

        let data = make_prefix_string(prefix_size, &["test-value-1"]);
        assert!(store.update_prefixes(&data, prefix_size));
        assert!(store.contains_prefix(b"test-value-1"));
        let _ = std::fs::remove_file(&path);
    }
}
