// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.
//
// عبارة BIP39 لسلسلة المزامنة: مقابل `brave_sync::crypto`
// (`PassphraseFromBytes32` / `PassphraseToBytes32` /
// `IsPassphraseValid` في `components/brave_sync/crypto/crypto.{h,cc}`،
// brave-core commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
// الأصل يستدعي مكتبة wally (`bip39_mnemonic_from_bytes` /
// `bip39_mnemonic_to_bytes`، `nullptr` = القائمة الإنجليزية) من
// `third_party/bip39wally-core-native` الغائبة من لقطة السورس.
// هنا التنفيذ Rust نقي بصفر تبعيات وبلا unsafe، والقائمة نفسها
// ملف مدمج حرفيًا لا كلمات مخترعة ولا من الذاكرة:
//
// - `bip39_english.txt`: نسخة بايت-ببايت من `bip-0039/english.txt`
//   في مستودع bitcoin/bips الرسمي. بصمتها SHA-256:
//   `2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda`
//   (13116 بايت، 2048 كلمة). وهي بايت-مطابقة لقائمة Brave نفسها:
//   `src/data/wordlists/english.txt` في
//   brave-intl/bat-native-bip39wally-core عند commit
//   `547a7810333d821e29b8f55126aba031aa0d5fcd` المثبت في DEPS
//   الأصل له نفس Git blob SHA-1
//   (`942040ed50f7205cafc465496229128ba4f78e75`) ونفس الحجم.
// - الرخصة MIT بنص BIP-39 نفسه («License: MIT» في الترويسة و«This
//   BIP falls under the MIT License» في قسم Copyright)؛ الإشعار
//   الكامل والمؤلفون في `bip39_english_license.txt` بجانب القائمة.
// - اختبار `wordlist_integrity` يعيد حساب SHA-256 للقائمة المدمجة
//   ويقارنه بالبصمة أعلاه، فأي تعديل كلمة واحدة يكسر الاختبار.
//
// انحراف معلن واحد عن سلوك الغلاف الأصلي (قرار عند عبد الله،
// موثق في docs/TEAM16-BIP39-AR.md): الأصل يمرر مخزن 32 بايت إلى
// wally ويتجاهل `written`، فتقبل `IsPassphraseValid` عنده أيضًا
// عبارات 12–21 كلمة صالحة (ببايتات أخيرة صفرية)، وعبارات 27/30
// كلمة دون فحص checksum أصلًا، بل أي نص من 31 مقطعًا فأكثر دون
// فحص الكلمات نفسها (تجاوز سعة مخزن wally المؤقت يرجع WALLY_OK).
// عقد `crypto.h` الموثق هو «عبارة مولدة بـPassphraseFromBytes32»
// أي 24 كلمة حصرًا، وكل مستدعٍ في الأصل يمرر 24 كلمة، فهنا
// القبول 24 كلمة فقط مع فحص checksum دائمًا. لا تُنسخ الثغرة
// صامتًا باسم الحرفية؛ إن أرادها عبد الله حرفيًا تُعاد باختباراتها.
//
// SHA-256 هنا تنفيذ قياسي صغير (FIPS 180-4) بنفس نمط
// `crates/services/src/crypto.rs` و`crates/security`؛ لا يمكن
// استيراده منهما (services تعتمد sync أصلًا فالدورة ممنوعة،
// وsecurity كريت مكونات لا مكتبة بدائيات). متجهاته معروفة في
// الاختبارات، ومنها بصمة القائمة نفسها.

use std::sync::OnceLock;

/// بصمة SHA-256 للقائمة الرسمية المدمجة (انظر رأس الملف).
pub const ENGLISH_WORDLIST_SHA256: &str =
    "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda";
/// مقابل `BIP39_WORDLIST_LEN` في wally / `time_limited_words.cc`.
pub const BIP39_WORDLIST_LEN: usize = 2048;
/// كلمات عبارة 32 بايت: 256 بت إنتروبيا + 8 بت checksum = 264 =
/// 24×11. مقابل `kPassphraseWordsCount` في qr_code_validator.
pub const PASSPHRASE_WORDS_COUNT: usize = 24;

const ENGLISH_WORDLIST: &str = include_str!("bip39_english.txt");

fn words() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| ENGLISH_WORDLIST.lines().collect())
}

/// كلمة القائمة عند فهرسها (0..2048)، مقابل `bip39_get_word`
/// بالإنجليزية. خارج النطاق `None` (الأصل يرجع WALLY_EINVAL؛
/// و`time_limited_words` يلفّ بالباقي قبل الاستدعاء، فاللفّ
/// مسؤولية المستدعي كما في الأصل).
pub fn word_at(index: usize) -> Option<&'static str> {
    words().get(index).copied()
}

/// فهرس كلمة في القائمة، مقابل `wordlist_lookup_word` (بحث ثنائي
/// على قائمة مرتبة؛ الأصل يبحث ثنائيًا أيضًا متى كانت مرتبة).
/// الكلمة كما هي: لا تخفيض حالة هنا (`GetIndexByWord` في
/// time_limited_words يخفّض ASCII قبل البحث، وذاك موضعه).
pub fn index_of(word: &str) -> Option<usize> {
    words().binary_search(&word).ok()
}

/// مقابل `PassphraseFromBytes32`: 32 بايت إنتروبيا إلى عبارة
/// 24 كلمة مفصولة بمسافة واحدة. الأصل `DCHECK_EQ` على الحجم
/// و`CHECK_EQ(WALLY_OK)`؛ هنا الحجم في النوع نفسه فلا فشل ممكن
/// غير نفاد الذاكرة. لا عشوائية هنا: الإنتروبيا من المنادي.
pub fn passphrase_from_bytes32(bytes: &[u8; 32]) -> String {
    let checksum = sha256(bytes)[0];
    // 264 بت: الإنتروبيا ثم بايت الـchecksum، مجموعات 11 بت.
    let mut extended = [0u8; 33];
    extended[..32].copy_from_slice(bytes);
    extended[32] = checksum;
    let mut out = String::with_capacity(PASSPHRASE_WORDS_COUNT * 9);
    for n in 0..PASSPHRASE_WORDS_COUNT {
        if n > 0 {
            out.push(' ');
        }
        out.push_str(words()[extract_index(&extended, n)]);
    }
    out
}

/// مقابل `PassphraseToBytes32` بعقدها الموثق (عبارة مولدة من
/// 32 بايت): 24 كلمة من القائمة مفصولة بمسافة واحدة بالضبط،
/// وchecksum SHA-256 صحيح، وإلا `None` (الأصل يرجع false).
/// الفصل بمسافة واحدة فقط كما wally (`wordlist_init` يقسم على
/// ' ' وحدها): مسافة مزدوجة/طرفية أو tab تنتج مقطعًا لا يوجد
/// في القائمة فتُرفض، كما في الأصل. الانحراف المعلن عن قبول
/// الأصل لأطوال أخرى في رأس الملف.
pub fn passphrase_to_bytes32(passphrase: &str) -> Option<[u8; 32]> {
    let mut indices = [0usize; PASSPHRASE_WORDS_COUNT];
    let mut count = 0usize;
    for word in passphrase.split(' ') {
        if count >= PASSPHRASE_WORDS_COUNT {
            return None;
        }
        indices[count] = index_of(word)?;
        count += 1;
    }
    if count != PASSPHRASE_WORDS_COUNT {
        return None;
    }
    let mut extended = [0u8; 33];
    for (n, &idx) in indices.iter().enumerate() {
        store_index(&mut extended, n, idx);
    }
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&extended[..32]);
    if sha256(&bytes)[0] != extended[32] {
        return None;
    }
    Some(bytes)
}

/// مقابل `IsPassphraseValid`.
pub fn is_passphrase_valid(passphrase: &str) -> bool {
    passphrase_to_bytes32(passphrase).is_some()
}

/// مجموعة الـ11 بت رقم n من البايتات (مقابل `extract_index` في
/// mnemonic.cc عند wally).
fn extract_index(bytes: &[u8; 33], n: usize) -> usize {
    let mut value = 0usize;
    for pos in n * 11..n * 11 + 11 {
        value = (value << 1) | usize::from(bytes[pos / 8] >> (7 - pos % 8) & 1);
    }
    value
}

/// عكس `extract_index` (مقابل `store_index`؛ يفترض البايتات صفرًا).
fn store_index(bytes: &mut [u8; 33], n: usize, value: usize) {
    for i in 0..11 {
        if value >> (10 - i) & 1 == 1 {
            let pos = n * 11 + i;
            bytes[pos / 8] |= 1 << (7 - pos % 8);
        }
    }
}

/// SHA-256 قياسي (FIPS 180-4)، std فقط. للـchecksum وبصمة
/// القائمة؛ ليس واجهة تشفير عامة للكريت.
fn sha256(data: &[u8]) -> [u8; 32] {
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
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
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
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn wordlist_integrity() {
        // البصمة الرسمية للقائمة المدمجة بايت-ببايت.
        assert_eq!(
            hex(&sha256(ENGLISH_WORDLIST.as_bytes())),
            ENGLISH_WORDLIST_SHA256
        );
        assert_eq!(ENGLISH_WORDLIST.len(), 13116);
        let ws = words();
        assert_eq!(ws.len(), BIP39_WORDLIST_LEN);
        assert_eq!(ws[0], "abandon");
        assert_eq!(ws[2047], "zoo");
        // مرتبة وفريدة (شرط البحث الثنائي وخاصية BIP39)،
        // وأول 4 حروف فريدة لكل كلمة، والأطوال 3..=8.
        assert!(ws.windows(2).all(|p| p[0] < p[1]));
        let mut prefixes: Vec<&str> = ws.iter().map(|w| &w[..4.min(w.len())]).collect();
        prefixes.sort_unstable();
        assert!(prefixes.windows(2).all(|p| p[0] != p[1]));
        assert!(ws.iter().all(|w| (3..=8).contains(&w.len())));
        assert_eq!(word_at(0), Some("abandon"));
        assert_eq!(word_at(2047), Some("zoo"));
        assert_eq!(word_at(2048), None);
        assert_eq!(index_of("abandon"), Some(0));
        assert_eq!(index_of("zoo"), Some(2047));
        assert_eq!(index_of("not_bip39_word"), None);
        assert_eq!(index_of("Abandon"), None);
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn official_vectors_zero_and_ff() {
        // متجها BIP39 الرسميان لإنتروبيا 256 بت صفرية و0xff.
        let zero = [0u8; 32];
        let phrase = passphrase_from_bytes32(&zero);
        assert_eq!(phrase, format!("{}art", "abandon ".repeat(23)));
        assert_eq!(passphrase_to_bytes32(&phrase), Some(zero));
        let ff = [0xffu8; 32];
        let phrase = passphrase_from_bytes32(&ff);
        assert_eq!(phrase, format!("{}vote", "zoo ".repeat(23)));
        assert_eq!(passphrase_to_bytes32(&phrase), Some(ff));
    }

    #[test]
    fn brave_unittest_passphrase() {
        // يعكس TEST(CryptoTest, Passphrase) في crypto_unittest.cc
        // بحالاته الثابتة (العشوائية عنده يقابلها ذهاب وإياب
        // بأنماط ثابتة معلنة في الاختبار التالي، لا أسرار).
        let bip_passphrase = "magic vacuum wide review love peace century egg burden clutch heart \
             cycle annual mixed pink awesome extra client cry brisk priority maple \
             mountain jelly";
        let bip_invalid = "magic vacuum wide review love peace century egg burden clutch heart \
             cycle annual mixed pink awesome extra client cry brisk priority maple \
             mountain brave";
        let bytes = passphrase_to_bytes32(bip_passphrase).expect("valid in original");
        assert_eq!(passphrase_from_bytes32(&bytes), bip_passphrase);
        assert!(is_passphrase_valid(bip_passphrase));
        assert!(!is_passphrase_valid(""));
        assert!(!is_passphrase_valid(&format!(
            "{bip_passphrase} something wrong"
        )));
        assert!(!is_passphrase_valid(bip_invalid));
    }

    #[test]
    fn roundtrip_fixed_patterns() {
        let mut seq = [0u8; 32];
        for (i, b) in seq.iter_mut().enumerate() {
            *b = i as u8;
        }
        for bytes in [seq, [0xaau8; 32], [0x55u8; 32]] {
            let phrase = passphrase_from_bytes32(&bytes);
            assert_eq!(phrase.split(' ').count(), PASSPHRASE_WORDS_COUNT);
            assert!(is_passphrase_valid(&phrase));
            assert_eq!(passphrase_to_bytes32(&phrase), Some(bytes));
        }
        // عبارة النمط التسلسلي كما حسبها تنفيذ مستقل (hashlib).
        assert_eq!(
            passphrase_from_bytes32(&seq),
            "abandon amount liar amount expire adjust cage candy arch gather drum bullet \
             absurd math era live bid rhythm alien crouch range attend journey unaware"
        );
    }

    #[test]
    fn strict_24_words_single_space() {
        // الانحراف المعلن: عبارة 12 كلمة صالحة BIP39 (إنتروبيا
        // صفرية) يقبلها غلاف الأصل، وترفض هنا بعقد 24 كلمة.
        let twelve = format!("{}about", "abandon ".repeat(11));
        assert!(!is_passphrase_valid(&twelve));
        // 31 مقطعًا هراء يقبله غلاف الأصل (تجاوز مخزن wally)،
        // ويرفض هنا.
        assert!(!is_passphrase_valid(&"zz ".repeat(31)));
        let valid = passphrase_from_bytes32(&[0u8; 32]);
        assert!(!is_passphrase_valid(&format!(" {valid}")));
        assert!(!is_passphrase_valid(&format!("{valid} ")));
        assert!(!is_passphrase_valid(&valid.replacen(' ', "  ", 1)));
        assert!(!is_passphrase_valid(&valid.replacen(' ', "\t", 1)));
        assert!(!is_passphrase_valid(
            &valid.replacen("abandon", "Abandon", 1)
        ));
        assert!(!is_passphrase_valid(&valid.replacen("art", "zoo", 1)));
    }
}
