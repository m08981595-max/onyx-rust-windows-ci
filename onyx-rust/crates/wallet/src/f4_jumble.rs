// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! F4Jumble (ZIP-0316) — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_wallet/common/f4_jumble.h`
//! - `components/brave_wallet/common/f4_jumble.cc`
//!
//! باختبارات `f4_jumble_unittest.cc` منعكسة أسفل الملف
//! (متجهات librustzcash كما في الأصل: تطبيق وفك ودورة
//! كاملة وحدّا الحجم). محلي بحت: خلط بايتات عنوان
//! Zcash الموحّد فقط، لا إرسال ولا وجهة ولا مفتاح.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `Blake2bHash` من [`crate::hash_utils`] المترجم أصلًا
//!   بمخصِّصه؛ لا حدّ مضيف جديد هنا.

use crate::hash_utils::{
    blake2b_hash, blake2b_hash_array, K_BLAKE2B_MAX_LENGTH, K_BLAKE2B_PERSONALIZER_LENGTH,
};

type Blake2bPersonalBytes = [u8; K_BLAKE2B_PERSONALIZER_LENGTH];

// Sizes for Blake2b are defined here https://zips.z.cash/zip-0316#solution
const K_MIN_MESSAGE_SIZE: usize = 48;
const K_MAX_MESSAGE_SIZE: usize = 4_184_368;
const K_LEFT_SIZE: usize = 64;
const _: () = assert!(K_LEFT_SIZE <= K_BLAKE2B_MAX_LENGTH);

fn get_h_personalizer(i: u8) -> Blake2bPersonalBytes {
    [
        85, 65, 95, 70, 52, 74, 117, 109, 98, 108, 101, 95, 72, i, 0, 0,
    ]
}

fn get_g_personalizer(i: u8, j: u16) -> Blake2bPersonalBytes {
    [
        85,
        65,
        95,
        70,
        52,
        74,
        117,
        109,
        98,
        108,
        101,
        95,
        71,
        i,
        (j & 0xff) as u8,
        (j >> 8) as u8,
    ]
}

fn get_left_size(message: &[u8]) -> usize {
    K_LEFT_SIZE.min(message.len() / 2)
}

fn get_left(message: &[u8]) -> Vec<u8> {
    message[..get_left_size(message)].to_vec()
}

fn get_right(message: &[u8]) -> Vec<u8> {
    message[get_left_size(message)..].to_vec()
}

fn h_round(iter: u8, left: &[u8], right: &[u8]) -> Vec<u8> {
    let mut hash = vec![0u8; left.len()];
    blake2b_hash(&[right], &mut hash, Some(&get_h_personalizer(iter)));

    let mut result = Vec::with_capacity(left.len());
    for i in 0..left.len() {
        result.push(left[i] ^ hash[i]);
    }
    result
}

fn g_round(i: u8, left: &[u8], right: &[u8]) -> Vec<u8> {
    let blocks_count = right.len().div_ceil(K_LEFT_SIZE);
    let mut result = Vec::with_capacity(right.len());
    for j in 0..blocks_count {
        let hash =
            blake2b_hash_array::<K_LEFT_SIZE>(&[left], Some(&get_g_personalizer(i, j as u16)));
        for k in 0..hash.len() {
            if j * K_LEFT_SIZE + k < right.len() {
                result.push(right[j * K_LEFT_SIZE + k] ^ hash[k]);
            }
        }
    }
    result
}

/// يقابل `ApplyF4Jumble`.
pub fn apply_f4_jumble(message: &[u8]) -> Option<Vec<u8>> {
    if message.len() < K_MIN_MESSAGE_SIZE || message.len() > K_MAX_MESSAGE_SIZE {
        return None;
    }

    let mut left = get_left(message);
    let mut right = get_right(message);

    right = g_round(0, &left, &right);
    left = h_round(0, &left, &right);
    right = g_round(1, &left, &right);
    left = h_round(1, &left, &right);

    left.extend(right);
    Some(left)
}

/// يقابل `RevertF4Jumble`.
pub fn revert_f4_jumble(jumbled_message: &[u8]) -> Option<Vec<u8>> {
    if jumbled_message.len() < K_MIN_MESSAGE_SIZE || jumbled_message.len() > K_MAX_MESSAGE_SIZE {
        return None;
    }

    let mut left = get_left(jumbled_message);
    let mut right = get_right(jumbled_message);

    left = h_round(1, &left, &right);
    right = g_round(1, &left, &right);
    left = h_round(0, &left, &right);
    right = g_round(0, &left, &right);

    left.extend(right);
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::from_hex_unprefixed_or_prefixed;

    fn hex(s: &str) -> Vec<u8> {
        from_hex_unprefixed_or_prefixed(s).expect("test vector hex")
    }

    // https://github.com/zcash/librustzcash/blob/f4jumble-0.1.0/components/f4jumble/src/test_vectors.rs
    /// يعكس `TEST(F4JumbleUnitTest, ApplyF4Jumble)`.
    #[test]
    fn apply_f4_jumble_matches_upstream() {
        assert_eq!(apply_f4_jumble(&[]), None);

        let input = hex(
            "5d7a8f739a2d9e945b0ce152a8049e294c4d6e66b164939daffa2ef6ee692148\
             1cdd86b3cc4318d9614fc820905d042b",
        );
        let expected = hex(
            "0304d029141b995da5387c125970673504d6c764d91ea6c082123770c7139ccd\
             88ee27368cd0c0921a0444c8e5858d22",
        );
        assert_eq!(apply_f4_jumble(&input), Some(expected));

        let input = hex(
            "7e745939ffedbd12863ce71a02af117d417adb3d15cc54dcb1fce467500c6b8f\
             b86b12b56da9c382857deecc40a98d5f2935395ee4762dd21afdbb5d47fa9a6d\
             d984d567db2857b927b7fae2db587105415d4642789d38f50b8dbcc129cab3d1\
             7d19f3355bcf73cecb8cb8a5da01307152f13936a270572670dc82d39026c6cb\
             4cd4b0f7f5aa2a4f5a5341ec5dd715406f2fdd2afa733f5f641c8c21862a1baf\
             ce2609d9eecfa158cfb5cd79f88008e315dc7d8388e76c1782fd2795d18a7636\
             24",
        );
        let expected = hex(
            "1a52585e652da6ea46994954905cb79f55fca58171a4d7f773a57d23ed9ddec0\
             c745ef0f4588fa7b2b68d69cdd25e5eb0e08c20523a3957171f1730ab0636fae\
             e75da2dc9e89562f0653d4e9422179286ae8305f01371f47ab16eed692c3895c\
             e2fd655e4b19651c35d83c81894f687055b581114440646508e39a49b0d5a990\
             04560af7367cc2738344d4e797a995ed66df72228e3d3746674337104700144c\
             73b6db27d238c9e1770662feb0957d5028b5086f3839aacf275022dd7e7e983b\
             6d",
        );
        assert_eq!(apply_f4_jumble(&input), Some(expected));

        // متجه 129 بايتًا في الأصل: مدخله هو مخرج الفك أدناه.
        let input = hex(
            "25c9a138f49b1a537edcf04be34a9851a7af9db6990ed83dd64af3597c04323e\
             a51b0052ad8084a8b9da948d320dadd64f5431e61ddf658d24ae67c22c8d1309\
             131fc00fe7f235734276d38d47f1e191e00c7a1d48af046827591e9733a97fa6\
             b679f3dc601d008285edcbdae69ce8fc1be4aac00ff2711ebd931de518856878\
             f7",
        );
        let expected = hex(
            "7508a3a146714f229db91b543e240633ed57853f6451c9db6d64c6e86af1b88b\
             28704f608582c53c51ce7d5b8548827a971d2b98d41b7f6258655902440cd66e\
             e11e84dbfac7d2a43696fd0468810a3d9637c3fa58e7d2d341ef250fa09b9fb7\
             1a78a41d389370138a55ea58fcde779d714a04e0d30e61dc2d8be0da61cd6845\
             09",
        );
        assert_eq!(apply_f4_jumble(&input), Some(expected));
    }

    /// يعكس `TEST(F4JumbleUnitTest, RevertF4Jumble)`.
    #[test]
    fn revert_f4_jumble_matches_upstream() {
        assert_eq!(revert_f4_jumble(&[]), None);

        let input = hex(
            "5139912fe8b95492c12731995a0f4478dbeb81ec36653a21bc80d673f3c6a0fe\
             ef70b6c566f9d34bb726c098648382d105afb19b2b8486b73cbd47a17a0d2d1f\
             d593b14bb9826c5d114b850c6f0cf3083a6f61e38e42713a37ef7997ebd2b376\
             c8a410d797b3932e5a6e39e726b2894ce79604b4ae3c00acaea3be2c1dfe697f\
             a644755102cf9ad78794d0594585494fe38ab56fa6ef3271a68a33481015adf3\
             944c115311421a7dc3ce73ef2abf47e18a6aca7f9dd25a85ce8dbd6f1ad89c8d",
        );
        let expected = hex(
            "3476f21a482ec9378365c8f7393c94e2885315eb4671098b79535e790fe53e29\
             fef2b3766697ac32b4f473f468a008e72389fc03880d780cb07fcfaabe3f1a84\
             b27db59a4a153d882d2b2103596555ed9494c6ac893c49723833ec8926c10395\
             86a7afcf4a0d9c731e985d99589c8bb838e8aaf745533ed9e8ae3a1cd074a51a\
             20da8aba18d1dbebbc862ded42435e92476930d069896cff30eb414f727b89e0\
             01afa2fb8dc3436d75a4a6f26572504b192232ecb9f0c02411e52596bc5e9045",
        );
        assert_eq!(revert_f4_jumble(&input), Some(expected));

        let input = hex(
            "7508a3a146714f229db91b543e240633ed57853f6451c9db6d64c6e86af1b88b\
             28704f608582c53c51ce7d5b8548827a971d2b98d41b7f6258655902440cd66e\
             e11e84dbfac7d2a43696fd0468810a3d9637c3fa58e7d2d341ef250fa09b9fb7\
             1a78a41d389370138a55ea58fcde779d714a04e0d30e61dc2d8be0da61cd6845\
             09",
        );
        let expected = hex(
            "25c9a138f49b1a537edcf04be34a9851a7af9db6990ed83dd64af3597c04323e\
             a51b0052ad8084a8b9da948d320dadd64f5431e61ddf658d24ae67c22c8d1309\
             131fc00fe7f235734276d38d47f1e191e00c7a1d48af046827591e9733a97fa6\
             b679f3dc601d008285edcbdae69ce8fc1be4aac00ff2711ebd931de518856878\
             f7",
        );
        assert_eq!(revert_f4_jumble(&input), Some(expected));
    }

    /// يعكس `TEST(F4JumbleUnitTest, RoundTrip)` وحدّي
    /// الحجم في الأصل (أقل من 48 وأكبر من الحد الأقصى).
    #[test]
    // رسالة فوق الحد الأقصى (4MiB) لا تصلح مصفوفة مكدس.
    #[allow(clippy::useless_vec)]
    fn round_trip_and_size_bounds() {
        let input = hex(
            "5d7a8f739a2d9e945b0ce152a8049e294c4d6e66b164939daffa2ef6ee692148\
             1cdd86b3cc4318d9614fc820905d042b",
        );
        let jumbled = apply_f4_jumble(&input).expect("48 bytes");
        assert_eq!(revert_f4_jumble(&jumbled), Some(input));

        assert_eq!(apply_f4_jumble(&[0u8; K_MIN_MESSAGE_SIZE - 1]), None);
        assert_eq!(revert_f4_jumble(&[0u8; K_MIN_MESSAGE_SIZE - 1]), None);
        assert_eq!(apply_f4_jumble(&vec![0u8; K_MAX_MESSAGE_SIZE + 1]), None);
        assert_eq!(revert_f4_jumble(&vec![0u8; K_MAX_MESSAGE_SIZE + 1]), None);
    }
}
