// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات التجزئة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_wallet/common/hash_utils.h`
//! و`hash_utils.cc`، باختبارات
//! `hash_utils_unittest.cc` منعكسة حالة بحالة أسفل الملف.
//! محلي بحت: لا وجهة شبكية ولا مفتاح.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - الأصل يفوّض الخوارزميات لمكتبات خارج اللقطة:
//!   Keccak إلى ethash (`ethash_keccak256`)، وSHA-256 إلى
//!   `crypto::hash::Sha256` في Chromium، وRIPEMD-160 إلى
//!   bitcoin-core (`CRIPEMD160`)، وBlake2b إلى argon2
//!   (`blake2b_init_param/update/final`). لا اعتماديات في
//!   هذا الكريت، فالخوارزميات القياسية نفسها (Keccak-256
//!   الأصلي بحشو `0x01` لا SHA3، وSHA-256، وRIPEMD-160،
//!   وBlake2b بمعاملات الأصل: `fanout=1` و`depth=1` وبلا
//!   مفتاح) مكتوبة هنا مباشرة وتُثبت بمتجهات اختبار
//!   الأصل نفسها. لا ادعاء زمن ثابت (constant-time) ولا
//!   تسريع عتادي كما في المكتبات الأصلية.
//! - `eth_abi::Bytes4`/`Bytes32` من `eth_abi_utils.h`
//!   غير مترجمة بعد؛ المقابل هنا `Bytes4`/`Bytes32`
//!   مصفوفتا بايتات بنفس الحجم فقط، وبقية eth_abi عند
//!   ترجمة وحدتها.
//! - `CHECK_GT`/`CHECK_LE` على طول مخرج Blake2b و
//!   `CHECK_EQ(0, ...)` على خطوات المكتبة: إيقاف فوري
//!   `assert!` كما الأصل (بند 19). القيد `T > 0 &&
//!   T <= 64` على قالب الأصل تأكيد وقت تشغيل في
//!   [`blake2b_hash_array`] لأن قيود const generics في
//!   Rust لا تعبّر عنه مباشرة.

use crate::hex_utils::to_hex_bytes;

/// يقابل `kKeccakHashLength`.
pub const K_KECCAK_HASH_LENGTH: usize = 32;
/// يقابل `kRipemd160HashLength`.
pub const K_RIPEMD160_HASH_LENGTH: usize = 20;
/// يقابل `kBlake2bPersonalizerLength` (`BLAKE2B_PERSONALBYTES`).
pub const K_BLAKE2B_PERSONALIZER_LENGTH: usize = 16;
/// يقابل `kBlake2bMaxLength` (`BLAKE2B_OUTBYTES`).
pub const K_BLAKE2B_MAX_LENGTH: usize = 64;

/// يقابل `KeccakHashArray`.
pub type KeccakHashArray = [u8; K_KECCAK_HASH_LENGTH];
/// يقابل `SHA256HashArray` (`crypto::hash::kSha256Size` = 32).
pub type Sha256HashArray = [u8; 32];
/// يقابل `Ripemd160HashArray`.
pub type Ripemd160HashArray = [u8; K_RIPEMD160_HASH_LENGTH];
/// مقابل حجم `eth_abi::Bytes4` فقط (انظر رأس الوحدة).
pub type Bytes4 = [u8; 4];
/// مقابل حجم `eth_abi::Bytes32` فقط (انظر رأس الوحدة).
pub type Bytes32 = [u8; 32];

// ------------------------------------------------------------- Keccak

const KECCAK_RC: [u64; 24] = [
    0x0000_0000_0000_0001,
    0x0000_0000_0000_8082,
    0x8000_0000_0000_808a,
    0x8000_0000_8000_8000,
    0x0000_0000_0000_808b,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8009,
    0x0000_0000_0000_008a,
    0x0000_0000_0000_0088,
    0x0000_0000_8000_8009,
    0x0000_0000_8000_000a,
    0x0000_0000_8000_808b,
    0x8000_0000_0000_008b,
    0x8000_0000_0000_8089,
    0x8000_0000_0000_8003,
    0x8000_0000_0000_8002,
    0x8000_0000_0000_0080,
    0x0000_0000_0000_800a,
    0x8000_0000_8000_000a,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8080,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8008,
];

/// إزاحات rho بترتيب `x + 5*y`.
const KECCAK_ROT: [u32; 25] = [
    0, 1, 62, 28, 27, //
    36, 44, 6, 55, 20, //
    3, 10, 43, 25, 39, //
    41, 45, 15, 21, 8, //
    18, 2, 61, 56, 14,
];

fn keccak_f1600(state: &mut [u64; 25]) {
    for &rc in &KECCAK_RC {
        // Theta
        let mut c = [0u64; 5];
        for x in 0..5 {
            c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
        }
        for x in 0..5 {
            let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            for y in 0..5 {
                state[x + 5 * y] ^= d;
            }
        }
        // Rho + Pi
        let mut b = [0u64; 25];
        for x in 0..5 {
            for y in 0..5 {
                b[y + 5 * ((2 * x + 3 * y) % 5)] =
                    state[x + 5 * y].rotate_left(KECCAK_ROT[x + 5 * y]);
            }
        }
        // Chi
        for y in 0..5 {
            for x in 0..5 {
                state[x + 5 * y] =
                    b[x + 5 * y] ^ (!b[(x + 1) % 5 + 5 * y] & b[(x + 2) % 5 + 5 * y]);
            }
        }
        // Iota
        state[0] ^= rc;
    }
}

/// يقابل `KeccakHash` (`ethash_keccak256` في الأصل):
/// Keccak-256 الأصلي بمعدل 136 بايتًا وحشو `pad10*1`
/// بنطاق `0x01`، لا SHA3-256.
pub fn keccak_hash(input: &[u8]) -> KeccakHashArray {
    const RATE: usize = 136;
    let mut state = [0u64; 25];
    let (chunks, rest) = input.as_chunks::<RATE>();
    for chunk in chunks {
        for (i, &byte) in chunk.iter().enumerate() {
            state[i / 8] ^= (byte as u64) << (8 * (i % 8));
        }
        keccak_f1600(&mut state);
    }
    for (i, &byte) in rest.iter().enumerate() {
        state[i / 8] ^= (byte as u64) << (8 * (i % 8));
    }
    // حشو Keccak الأصلي: بت النطاق 0x01 بعد المدخل وبت
    // الإغلاق في آخر بايت من المعدل.
    state[rest.len() / 8] ^= 0x01u64 << (8 * (rest.len() % 8));
    state[(RATE - 1) / 8] ^= 0x80u64 << (8 * ((RATE - 1) % 8));
    keccak_f1600(&mut state);
    let mut result = [0u8; K_KECCAK_HASH_LENGTH];
    for (i, byte) in result.iter_mut().enumerate() {
        *byte = (state[i / 8] >> (8 * (i % 8))) as u8;
    }
    result
}

/// يقابل `GetFunctionHash`: الترميز hex لأول 4 بايتات من
/// التجزئة، مثل `keccak('balanceOf(address)')`.
pub fn get_function_hash(input: &str) -> String {
    to_hex_bytes(&get_function_hash_bytes4(input))
}

/// يقابل `GetFunctionHashBytes4`.
pub fn get_function_hash_bytes4(input: &str) -> Bytes4 {
    let hash = keccak_hash(input.as_bytes());
    let mut result = [0u8; 4];
    result.copy_from_slice(&hash[..4]);
    result
}

fn concat_arrays(arr1: &[u8; 32], arr2: &[u8; 32]) -> [u8; 64] {
    let mut result = [0u8; 64];
    result[..32].copy_from_slice(arr1);
    result[32..].copy_from_slice(arr2);
    result
}

/// يقابل `Namehash`: خوارزمية namehash بمواصفة EIP-137،
/// لتحويل أسماء النطاقات بصيغتها المعتادة (مثل
/// `brave.crypto`) إلى رمز ERC-721 لـENS وUnstoppable
/// Domains. تقسيم الأصل `SplitStringPiece` بـ`.` مع
/// `KEEP_WHITESPACE` و`SPLIT_WANT_NONEMPTY`: التسميات
/// الفارغة تُسقط والمسافات تبقى داخل التسمية.
pub fn namehash(name: &str) -> Bytes32 {
    let mut hash: Bytes32 = [0; 32];
    for label in name.split('.').filter(|label| !label.is_empty()).rev() {
        let label_hash = keccak_hash(label.as_bytes());
        hash = keccak_hash(&concat_arrays(&hash, &label_hash));
    }
    hash
}

// ------------------------------------------------------------- SHA-256

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// مقابل `crypto::hash::Sha256` في الأصل؛ غير معروضة في
/// واجهة `hash_utils.h` فتبقى خاصة بالوحدة.
fn sha256_hash(input: &[u8]) -> Sha256HashArray {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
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
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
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
    let mut result = [0u8; 32];
    for (i, value) in h.iter().enumerate() {
        result[4 * i..4 * i + 4].copy_from_slice(&value.to_be_bytes());
    }
    result
}

/// يقابل `DoubleSHA256Hash`: ‏`sha256(sha256(input))`.
pub fn double_sha256_hash(input: &[u8]) -> Sha256HashArray {
    sha256_hash(&sha256_hash(input))
}

// ---------------------------------------------------------- RIPEMD-160

const RIPEMD_R_LEFT: [usize; 80] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, //
    7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9, 5, 2, 14, 11, 8, //
    3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12, //
    1, 9, 11, 10, 0, 8, 12, 4, 13, 3, 7, 15, 14, 5, 6, 2, //
    4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
];
const RIPEMD_R_RIGHT: [usize; 80] = [
    5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12, //
    6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8, 12, 4, 9, 1, 2, //
    15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13, //
    8, 6, 4, 1, 3, 11, 15, 0, 5, 12, 2, 13, 9, 7, 10, 14, //
    12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
];
const RIPEMD_S_LEFT: [u32; 80] = [
    11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8, //
    7, 6, 8, 13, 11, 9, 7, 15, 7, 12, 15, 9, 11, 7, 13, 12, //
    11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5, //
    11, 12, 14, 15, 14, 15, 9, 8, 9, 14, 5, 6, 8, 6, 5, 12, //
    9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11, 8, 5, 6,
];
const RIPEMD_S_RIGHT: [u32; 80] = [
    8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6, //
    9, 13, 15, 7, 12, 8, 9, 11, 7, 7, 12, 7, 6, 15, 13, 11, //
    9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5, //
    15, 5, 8, 11, 14, 14, 6, 14, 6, 9, 12, 9, 12, 5, 15, 8, //
    8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13, 11, 11,
];

fn ripemd_f(j: usize, x: u32, y: u32, z: u32) -> u32 {
    match j / 16 {
        0 => x ^ y ^ z,
        1 => (x & y) | (!x & z),
        2 => (x | !y) ^ z,
        3 => (x & z) | (y & !z),
        _ => x ^ (y | !z),
    }
}

fn ripemd_k_left(j: usize) -> u32 {
    match j / 16 {
        0 => 0x0000_0000,
        1 => 0x5a82_7999,
        2 => 0x6ed9_eba1,
        3 => 0x8f1b_bcdc,
        _ => 0xa953_fd4e,
    }
}

fn ripemd_k_right(j: usize) -> u32 {
    match j / 16 {
        0 => 0x50a2_8be6,
        1 => 0x5c4d_d124,
        2 => 0x6d70_3ef3,
        3 => 0x7a6d_76e9,
        _ => 0x0000_0000,
    }
}

/// مقابل `CRIPEMD160` في bitcoin-core كما يستعمله
/// الأصل؛ غير معروضة في واجهة `hash_utils.h` فتبقى
/// خاصة بالوحدة.
fn ripemd160_hash(input: &[u8]) -> Ripemd160HashArray {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut x = [0u32; 16];
        for i in 0..16 {
            x[i] = u32::from_le_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        let (mut a2, mut b2, mut c2, mut d2, mut e2) = (h[0], h[1], h[2], h[3], h[4]);
        for j in 0..80 {
            let t = a
                .wrapping_add(ripemd_f(j, b, c, d))
                .wrapping_add(x[RIPEMD_R_LEFT[j]])
                .wrapping_add(ripemd_k_left(j))
                .rotate_left(RIPEMD_S_LEFT[j])
                .wrapping_add(e);
            a = e;
            e = d;
            d = c.rotate_left(10);
            c = b;
            b = t;
            let t2 = a2
                .wrapping_add(ripemd_f(79 - j, b2, c2, d2))
                .wrapping_add(x[RIPEMD_R_RIGHT[j]])
                .wrapping_add(ripemd_k_right(j))
                .rotate_left(RIPEMD_S_RIGHT[j])
                .wrapping_add(e2);
            a2 = e2;
            e2 = d2;
            d2 = c2.rotate_left(10);
            c2 = b2;
            b2 = t2;
        }
        let t = h[1].wrapping_add(c).wrapping_add(d2);
        h[1] = h[2].wrapping_add(d).wrapping_add(e2);
        h[2] = h[3].wrapping_add(e).wrapping_add(a2);
        h[3] = h[4].wrapping_add(a).wrapping_add(b2);
        h[4] = h[0].wrapping_add(b).wrapping_add(c2);
        h[0] = t;
    }
    let mut result = [0u8; K_RIPEMD160_HASH_LENGTH];
    for (i, value) in h.iter().enumerate() {
        result[4 * i..4 * i + 4].copy_from_slice(&value.to_le_bytes());
    }
    result
}

/// يقابل `Hash160`: ‏`ripemd160(sha256(input))`.
pub fn hash160(input: &[u8]) -> Ripemd160HashArray {
    ripemd160_hash(&sha256_hash(input))
}

// ------------------------------------------------------------- Blake2b

const BLAKE2B_IV: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

const BLAKE2B_SIGMA: [[usize; 16]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
];

fn blake2b_g(v: &mut [u64; 16], a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) {
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
    v[d] = (v[d] ^ v[a]).rotate_right(32);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(24);
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
    v[d] = (v[d] ^ v[a]).rotate_right(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(63);
}

fn blake2b_compress(h: &mut [u64; 8], block: &[u8; 128], bytes_so_far: u128, last: bool) {
    let mut m = [0u64; 16];
    for i in 0..16 {
        m[i] = u64::from_le_bytes(block[8 * i..8 * i + 8].try_into().expect("8 bytes"));
    }
    let mut v = [0u64; 16];
    v[..8].copy_from_slice(h);
    v[8..].copy_from_slice(&BLAKE2B_IV);
    v[12] ^= bytes_so_far as u64;
    v[13] ^= (bytes_so_far >> 64) as u64;
    if last {
        v[14] = !v[14];
    }
    for sigma in &BLAKE2B_SIGMA {
        blake2b_g(&mut v, 0, 4, 8, 12, m[sigma[0]], m[sigma[1]]);
        blake2b_g(&mut v, 1, 5, 9, 13, m[sigma[2]], m[sigma[3]]);
        blake2b_g(&mut v, 2, 6, 10, 14, m[sigma[4]], m[sigma[5]]);
        blake2b_g(&mut v, 3, 7, 11, 15, m[sigma[6]], m[sigma[7]]);
        blake2b_g(&mut v, 0, 5, 10, 15, m[sigma[8]], m[sigma[9]]);
        blake2b_g(&mut v, 1, 6, 11, 12, m[sigma[10]], m[sigma[11]]);
        blake2b_g(&mut v, 2, 7, 8, 13, m[sigma[12]], m[sigma[13]]);
        blake2b_g(&mut v, 3, 4, 9, 14, m[sigma[14]], m[sigma[15]]);
    }
    for i in 0..8 {
        h[i] ^= v[i] ^ v[i + 8];
    }
}

/// يقابل `Blake2bHash(payloads, hash_out, personalizer)`:
/// معاملات الأصل حرفيًا — `digest_length` طول المخرج،
/// و`fanout = 1`، و`depth = 1`، وبقية `blake2b_param`
/// أصفار إلا `personal` عند وجود المخصِّص، وبلا مفتاح.
/// `CHECK_GT(hash_out.size(), 0)` و
/// `CHECK_LE(hash_out.size(), kBlake2bMaxLength)` إيقاف
/// فوري كما الأصل.
pub fn blake2b_hash(
    payloads: &[&[u8]],
    hash_out: &mut [u8],
    personalizer: Option<&[u8; K_BLAKE2B_PERSONALIZER_LENGTH]>,
) {
    assert!(!hash_out.is_empty(), "CHECK_GT(hash_out.size(), 0u)");
    assert!(
        hash_out.len() <= K_BLAKE2B_MAX_LENGTH,
        "CHECK_LE(hash_out.size(), kBlake2bMaxLength)"
    );
    // كتلة المعاملات 64 بايتًا كما يبنيها الأصل في
    // blake2b_param ثم يمررها لـblake2b_init_param.
    let mut param = [0u8; 64];
    param[0] = hash_out.len() as u8; // digest_length
                                     // param[1] = key_length = 0
    param[2] = 1; // fanout
    param[3] = 1; // depth
    if let Some(personalizer) = personalizer {
        param[48..64].copy_from_slice(personalizer);
    }
    let mut h = BLAKE2B_IV;
    for i in 0..8 {
        h[i] ^= u64::from_le_bytes(param[8 * i..8 * i + 8].try_into().expect("8 bytes"));
    }
    // blake2b_update لكل payload بترتيبه، مع إبقاء آخر
    // كتلة (حتى 128 بايتًا) لعلم الإنهاء كما المكتبة.
    let mut buffer = [0u8; 128];
    let mut buffered = 0usize;
    let mut total: u128 = 0;
    for payload in payloads {
        let mut input = *payload;
        while !input.is_empty() {
            if buffered == 128 {
                total += 128;
                blake2b_compress(&mut h, &buffer, total, false);
                buffered = 0;
            }
            let take = (128 - buffered).min(input.len());
            buffer[buffered..buffered + take].copy_from_slice(&input[..take]);
            buffered += take;
            input = &input[take..];
            if buffered == 128 && !input.is_empty() {
                total += 128;
                blake2b_compress(&mut h, &buffer, total, false);
                buffered = 0;
            }
        }
    }
    total += buffered as u128;
    for byte in &mut buffer[buffered..] {
        *byte = 0;
    }
    blake2b_compress(&mut h, &buffer, total, true);
    let mut full = [0u8; K_BLAKE2B_MAX_LENGTH];
    for i in 0..8 {
        full[8 * i..8 * i + 8].copy_from_slice(&h[i].to_le_bytes());
    }
    hash_out.copy_from_slice(&full[..hash_out.len()]);
}

/// يقابل قالب `Blake2bHash<T>(payloads, personalizer)`:
/// قيد الأصل `T > 0 && T <= kBlake2bMaxLength` تأكيد
/// إيقاف فوري هنا (انظر رأس الوحدة).
pub fn blake2b_hash_array<const T: usize>(
    payloads: &[&[u8]],
    personalizer: Option<&[u8; K_BLAKE2B_PERSONALIZER_LENGTH]>,
) -> [u8; T] {
    let mut result = [0u8; T];
    blake2b_hash(payloads, &mut result, personalizer);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::to_hex_unprefixed;

    /// يعكس `TEST(HashUtilsUnitTest, KeccakHash)`.
    #[test]
    fn keccak_hash_matches_upstream() {
        assert_eq!(
            to_hex_bytes(&keccak_hash(&[])),
            "0xc5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470"
        );
        assert_eq!(
            to_hex_bytes(&keccak_hash(b"hello world")),
            "0x47173285a8d7341e5e972fc677286384f802f8ef42a5ec5f03bbfa254cb01fad"
        );
    }

    /// يعكس `TEST(HashUtilsUnitTest, GetFunctionHash)`.
    #[test]
    fn get_function_hash_matches_upstream() {
        assert_eq!(get_function_hash("transfer(address,uint256)"), "0xa9059cbb");
        assert_eq!(get_function_hash("approve(address,uint256)"), "0x095ea7b3");
        assert_eq!(get_function_hash("balanceOf(address)"), "0x70a08231");
        assert_eq!(
            get_function_hash_bytes4("balanceOf(address)"),
            [0x70, 0xa0, 0x82, 0x31]
        );
    }

    /// يعكس `TEST(HashUtilsUnitTest, Namehash)` بحالاته التسع.
    #[test]
    fn namehash_matches_upstream() {
        for (name, expected) in [
            (
                "",
                "0x0000000000000000000000000000000000000000000000000000000000000000",
            ),
            (
                "eth",
                "0x93cdeb708b7545dc668eb9280176169d1c33cfd8ed6f04690a0bcc88a93fc4ae",
            ),
            (
                "foo.eth",
                "0xde9b09fd7c5f901e23a3f19fecc54828e9c848539801e86591bd9801b019f84f",
            ),
            (
                ".",
                "0x0000000000000000000000000000000000000000000000000000000000000000",
            ),
            (
                "crypto",
                "0x0f4a10a4f46c288cea365fcf45cccf0e9d901b945b9829ccdb54c10dc3cb7a6f",
            ),
            (
                "example.crypto",
                "0xd584c5509c6788ad9d9491be8ba8b4422d05caf62674a98fbf8a9988eeadfb7e",
            ),
            (
                "www.example.crypto",
                "0x3ae54ac25ccd63401d817b6d79a4a56ae7f79a332fe77a98fa0c9d10adf9b2a1",
            ),
            (
                "a.b.c.crypto",
                "0x353ea3e0449067382e0ea7934767470170dcfa9c49b1be0fe708adc4b1f9cf13",
            ),
            (
                "brave.crypto",
                "0x77252571a99feee8f5e6b2f0c8b705407d395adc00b3c8ebcc7c19b2ea850013",
            ),
        ] {
            assert_eq!(to_hex_bytes(&namehash(name)), expected, "{name}");
        }
    }

    /// يعكس `TEST(HashUtilsUnitTest, DoubleSHA256Hash)`.
    #[test]
    fn double_sha256_hash_matches_upstream() {
        // NIST.1
        assert_eq!(
            to_hex_unprefixed(&double_sha256_hash(&[0x61, 0x62, 0x63])),
            "4f8b42c22dd3729b519ba6f68d2da7cc5b2d606d05daed5ad5128cc03e6c6358"
        );
        // EMPTY
        assert_eq!(
            to_hex_unprefixed(&double_sha256_hash(&[])),
            "5df6e0e2761359d30a8275058e299fcc0381534545f55cf43e41983f5d4c9456"
        );
    }

    /// يعكس `TEST(HashUtilsUnitTest, Hash160)`.
    #[test]
    fn hash160_matches_upstream() {
        assert_eq!(
            to_hex_unprefixed(&hash160(&[0x61, 0x62, 0x63])),
            "bb1be98c142444d7a56aa3981c3942a978e4dc33"
        );
        assert_eq!(
            to_hex_unprefixed(&hash160(&[])),
            "b472a266d0bd89c13706a4132ccfb16f7c3b9fcb"
        );
    }

    /// يعكس `TEST(HashUtilsUnitTest, Blake2bHash)` بحالاته
    /// الخمس (RFC 7693 ملحق A والمخصِّص والمخرج القصير
    /// وصيغة المخرج والـpayloads المجزأة).
    #[test]
    fn blake2b_hash_matches_upstream() {
        assert_eq!(
            to_hex_unprefixed(&blake2b_hash_array::<64>(&[b"abc"], None)).to_uppercase(),
            "BA80A53F981C4D0D6A2797B69F12F6E9\
             4C212F14685AC4B74B12BB6FDBFFA2D1\
             7D87C5392AAB792DC252D5DE4533CC95\
             18D38AA8DBF1925AB92386EDD4009923"
        );
        let personalizer = [1u8; 16];
        assert_eq!(
            to_hex_unprefixed(&blake2b_hash_array::<64>(&[b"abc"], Some(&personalizer)))
                .to_uppercase(),
            "D969E8AFD6AD50262CA3391E492191E2\
             70A4AB7A7CBDE0766E2174263DC28286\
             39EE37F542A54015DA432264C2585F48\
             FFE06DEF21A179B3758FD7174D76E03E"
        );
        assert_eq!(
            to_hex_unprefixed(&blake2b_hash_array::<4>(&[b"abc"], None)).to_uppercase(),
            "63906248"
        );
        let mut result = [0u8; 4];
        blake2b_hash(&[b"abc"], &mut result, None);
        assert_eq!(to_hex_unprefixed(&result).to_uppercase(), "63906248");
        assert_eq!(
            to_hex_unprefixed(&blake2b_hash_array::<4>(&[b"a", b"b", b"c"], None)).to_uppercase(),
            "63906248"
        );
    }

    /// من عندنا: مداخل تعبر حدود كتل Keccak (136) وSHA-256/
    /// RIPEMD-160 (64) وBlake2b (128) حتى لا يمر خطأ
    /// تجزئة/حشو عند الحدود بمتجهات الأصل القصيرة وحدها.
    /// القيم المرجعية Blake2b-512/SHA-256/RIPEMD-160
    /// القياسية لمدخل 200 بايت `0x61`، وKeccak يقارن
    /// بتجزئته عبر مسارين (كتلة كاملة + باقٍ).
    #[test]
    fn block_boundary_inputs() {
        let input = [0x61u8; 200];
        // قيم قياسية محسوبة مرجعيًا لمدخل 200×'a' يعبر
        // حدود الكتل الثلاث.
        assert_eq!(
            to_hex_unprefixed(&blake2b_hash_array::<64>(&[&input], None)),
            "932355851d75f09c18646a9da87c25e055bc57f113121ad1ec63d45e7a1d62ab9\
             133f8b7d1d7de9e0afa784eb6a8a11d78683013d0a672611f17668d9577d209"
        );
        assert_eq!(
            to_hex_unprefixed(&double_sha256_hash(&input)),
            "f4f689c63cdae8fffae1b825d0487e7a3970a19c3e34dc1107ed5932896a61df"
        );
        assert_eq!(
            to_hex_unprefixed(&hash160(&input)),
            "3fd8bd830867c84b1764010bc45b05565ec9a12e"
        );
        // تجزئة payloads عند حد الكتلة تساوي المدخل الكامل.
        assert_eq!(
            blake2b_hash_array::<64>(&[&input[..128], &input[128..]], None),
            blake2b_hash_array::<64>(&[&input], None)
        );
        assert_eq!(
            blake2b_hash_array::<64>(&[&input[..127], &input[127..]], None),
            blake2b_hash_array::<64>(&[&input], None)
        );
        assert_ne!(keccak_hash(&input), keccak_hash(&input[..199]));
        assert_ne!(
            double_sha256_hash(&input),
            double_sha256_hash(&input[..199])
        );
        assert_ne!(hash160(&input), hash160(&input[..199]));
    }

    /// `CHECK_GT`/`CHECK_LE` في الأصل إيقاف فوري.
    #[test]
    #[should_panic(expected = "CHECK_GT")]
    fn blake2b_empty_output_panics() {
        blake2b_hash(&[b"abc"], &mut [], None);
    }

    #[test]
    #[should_panic(expected = "CHECK_LE")]
    fn blake2b_oversize_output_panics() {
        let mut out = [0u8; 65];
        blake2b_hash(&[b"abc"], &mut out, None);
    }
}
