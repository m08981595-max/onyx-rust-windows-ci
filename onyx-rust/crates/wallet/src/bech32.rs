// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bech32/Bech32m — ترجمة إلى Rust من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_wallet/common/bech32.h`
//! - `components/brave_wallet/common/bech32.cc`
//! - اختباراتها: `components/brave_wallet/common/bech32_unittest.cc`
//!   (متجهات BIP-173 وBIP-350 كما هي).
//!
//! محلي بحت: ترميز/فك عناوين فقط، بلا أي وجهة شبكية.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - الأصل يفوّض الترميز وفك Bitcoin إلى bitcoin-core
//!   (`third_party/bitcoin-core/src/src/bech32.h` و
//!   `ConvertBits` في `strencodings.h`) والفك العام إلى
//!   crate ‏`bech32` عبر `common/lib.rs`؛ لا شيء منها في
//!   متناول هذا الـcrate بلا تبعيات، فأُعيد تنفيذ خوارزمية
//!   BIP-173/BIP-350 نفسها هنا (polymod وchecksum و
//!   convert-bits بحشو/بلا حشو صارم) وتُثبت بمتجهات
//!   اختبار الأصل نفسها. سلوكيات خارج المتجهات (hrp غير
//!   صالح عند الترميز يخرج سلسلة فارغة كما bitcoin-core،
//!   وطول فك Bitcoin ‏8..=90 كما BIP-173 والعام حدّ hrp ‏83
//!   بلا حد كلي كما crate الأصل (موجة 13أ، عناوين
//!   Cardano)، وhrp يرجع بأحرف صغيرة)
//!   من عقد تلك المكتبات الظاهر، لا مُتحقق منها باختبار
//!   أصلي لكل حالة.
//! - `DCHECK_LE(witness_version, 16)` في الأصل انهيار
//!   debug فقط؛ يقابله `debug_assert!` هنا (بند 19).

/// يقابل `brave_wallet::bech32::Encoding`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    /// `kBech32`
    Bech32,
    /// `kBech32m`
    Bech32m,
}

/// يقابل `brave_wallet::bech32::DecodeResult`.
/// `witness` افتراضيه 0 كما في الأصل، ويُملأ في فك Bitcoin فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeResult {
    pub encoding: Encoding,
    pub hrp: String,
    pub data: Vec<u8>,
    pub witness: u8,
}

const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32_CONST: u32 = 1;
const BECH32M_CONST: u32 = 0x2bc8_30a3;

fn polymod(values: &[u8]) -> u32 {
    const GEN: [u32; 5] = [
        0x3b6a_57b2,
        0x2650_8e6d,
        0x1ea1_19fa,
        0x3d42_33dd,
        0x2a14_62b3,
    ];
    let mut chk: u32 = 1;
    for &value in values {
        let top = chk >> 25;
        chk = ((chk & 0x1ff_ffff) << 5) ^ u32::from(value);
        for (i, gen) in GEN.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                chk ^= gen;
            }
        }
    }
    chk
}

fn hrp_expand(hrp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(hrp.len() * 2 + 1);
    out.extend(hrp.iter().map(|c| c >> 5));
    out.push(0);
    out.extend(hrp.iter().map(|c| c & 31));
    out
}

fn create_checksum(hrp: &[u8], data: &[u8], encoding: Encoding) -> [u8; 6] {
    let constant = match encoding {
        Encoding::Bech32 => BECH32_CONST,
        Encoding::Bech32m => BECH32M_CONST,
    };
    let mut values = hrp_expand(hrp);
    values.extend_from_slice(data);
    values.extend_from_slice(&[0; 6]);
    let polymod = polymod(&values) ^ constant;
    let mut checksum = [0u8; 6];
    for (i, slot) in checksum.iter_mut().enumerate() {
        *slot = ((polymod >> (5 * (5 - i))) & 31) as u8;
    }
    checksum
}

/// يقابل `ConvertBits<FROM, TO, PAD>` من bitcoin-core:
/// `None` عند حشو غير صارم (بتات متبقية زائدة أو غير صفرية)
/// في وضع `pad = false`.
fn convert_bits(data: &[u8], from: u32, to: u32, pad: bool) -> Option<Vec<u8>> {
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let max_value: u32 = (1 << to) - 1;
    let mut out = Vec::with_capacity(data.len() * from as usize / to as usize + 1);
    for &value in data {
        if u32::from(value) >> from != 0 {
            return None;
        }
        acc = (acc << from) | u32::from(value);
        bits += from;
        while bits >= to {
            bits -= to;
            out.push(((acc >> bits) & max_value) as u8);
        }
    }
    if pad {
        if bits > 0 {
            out.push(((acc << (to - bits)) & max_value) as u8);
        }
    } else if bits >= from || ((acc << (to - bits)) & max_value) != 0 {
        return None;
    }
    Some(out)
}

fn encode_internal(
    encoding: Encoding,
    payload: &[u8],
    hrp: &str,
    witness_version: Option<u8>,
) -> String {
    // عقد bitcoin-core `bech32::Encode`: hrp فارغ/أطول من 83
    // أو فيه محرف خارج 33..=126 يخرج سلسلة فارغة.
    if hrp.is_empty() || hrp.len() > 83 || !hrp.bytes().all(|c| (33..=126).contains(&c)) {
        return String::new();
    }
    let hrp_lower = hrp.to_ascii_lowercase();
    let mut input: Vec<u8> = Vec::with_capacity(payload.len() * 8 / 5 + 1);
    if let Some(witness) = witness_version {
        input.push(witness);
    }
    // 8->5 بحشو لا يفشل أبدًا على بايتات.
    input.extend(convert_bits(payload, 8, 5, true).expect("8-to-5 padded conversion"));
    let checksum = create_checksum(hrp_lower.as_bytes(), &input, encoding);
    let mut out = String::with_capacity(hrp_lower.len() + 1 + input.len() + 6);
    out.push_str(&hrp_lower);
    out.push('1');
    for value in input.iter().chain(checksum.iter()) {
        out.push(CHARSET[usize::from(*value)] as char);
    }
    out
}

/// يقابل `Encode(payload, hrp, encoding)`.
pub fn encode(payload: &[u8], hrp: &str, encoding: Encoding) -> String {
    encode_internal(encoding, payload, hrp, None)
}

/// يقابل `EncodeForBitcoin(payload, hrp, witness_version)`:
/// witness صفر Bech32 وغيره Bech32m.
pub fn encode_for_bitcoin(payload: &[u8], hrp: &str, witness_version: u8) -> String {
    debug_assert!(witness_version <= 16, "DCHECK_LE(witness_version, 16)");
    let encoding = if witness_version == 0 {
        Encoding::Bech32
    } else {
        Encoding::Bech32m
    };
    encode_internal(encoding, payload, hrp, Some(witness_version))
}

/// فك مشترك: يرجع (الترميز، hrp صغير الأحرف، قيم 5 بت بلا checksum).
/// حد الطول الكلي 90 لBitcoin فقط (`bitcoin-core`)؛ الفك
/// العام عبر crate ‏`bech32` في الأصل حدّه طول hrp ‏83
/// كحد أقصى ولا حد كليًا (عناوين Cardano Shelly تتجاوز
/// 90 حرفًا وتُفك في اختبار الأصل) — موجة 13أ.
fn decode_common(payload: &str, bitcoin: bool) -> Option<(Encoding, String, Vec<u8>)> {
    let bytes = payload.as_bytes();
    if bytes.len() < 8 || (bitcoin && bytes.len() > 90) || !bytes.is_ascii() {
        return None;
    }
    let has_lower = bytes.iter().any(|c| c.is_ascii_lowercase());
    let has_upper = bytes.iter().any(|c| c.is_ascii_uppercase());
    if has_lower && has_upper {
        return None;
    }
    let lower: Vec<u8> = bytes.iter().map(|c| c.to_ascii_lowercase()).collect();
    let separator = lower.iter().rposition(|&c| c == b'1')?;
    if separator == 0 || separator > 83 || separator + 7 > lower.len() {
        return None;
    }
    let hrp = &lower[..separator];
    if !hrp.iter().all(|c| (33..=126).contains(c)) {
        return None;
    }
    let mut data: Vec<u8> = Vec::with_capacity(lower.len() - separator - 1);
    for &c in &lower[separator + 1..] {
        data.push(CHARSET.iter().position(|&x| x == c)? as u8);
    }
    let mut values = hrp_expand(hrp);
    values.extend_from_slice(&data);
    let encoding = match polymod(&values) {
        BECH32_CONST => Encoding::Bech32,
        BECH32M_CONST => Encoding::Bech32m,
        _ => return None,
    };
    data.truncate(data.len() - 6);
    Some((
        encoding,
        String::from_utf8(hrp.to_vec()).expect("hrp is ASCII"),
        data,
    ))
}

/// يقابل `Decode(payload)`؛ الأصل يرفض غير ASCII أولًا
/// (`base::IsStringASCII`) ثم يحوّل 5->8 بلا حشو صارم
/// (`FromBase32`).
pub fn decode(payload: &str) -> Option<DecodeResult> {
    if !payload.is_ascii() {
        return None;
    }
    let (encoding, hrp, data5) = decode_common(payload, false)?;
    Some(DecodeResult {
        encoding,
        hrp,
        data: convert_bits(&data5, 5, 8, false)?,
        witness: 0,
    })
}

/// يقابل `DecodeForBitcoin(payload)`: أول قيمة 5 بت هي
/// witness، والباقي يحوّل 5->8 بلا حشو (`ConvertBits<5,8,false>`).
pub fn decode_for_bitcoin(payload: &str) -> Option<DecodeResult> {
    let (encoding, hrp, data5) = decode_common(payload, true)?;
    let (witness, rest) = data5.split_first()?;
    Some(DecodeResult {
        encoding,
        hrp,
        data: convert_bits(rest, 5, 8, false)?,
        witness: *witness,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_lower(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    // متجهات bech32_unittest.cc نفسها (BIP-173).
    #[test]
    fn test_vectors_bip173() {
        for address in [
            "A12UEL5L",
            "a12uel5l",
            "an83characterlonghumanreadablepartthatcontainsthenumber1andtheexcludedc\
             haractersbio1tt5tgs",
            "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw",
            "11qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\
             qqqqqqqqqqqqqc8247j",
            "split1checkupstagehandshakeupstreamerranterredcaperred2y9e3w",
            "?1ezyfcl",
        ] {
            assert!(decode(address).is_some(), "{address}");
        }
        for address in [
            "\u{20}1nwldj5",
            "\u{7f}1axkwrx",
            "\u{80}1eym55h",
            "an84characterslonghumanreadablepartthatcontainsthenumber1andtheexcludedc\
             haractersbio1569pvx",
            "pzry9x0s0muk",
            "1pzry9x0s0muk",
            "x1b4n0q5v",
            "li1dgmt3",
            "de1lg7wt",
            "A1G7SGD8",
            "10a06t8",
            "1qzzfhee",
        ] {
            assert!(decode(address).is_none(), "{address:?}");
        }
        segwit_conversion_cases();
    }

    // متجهات bech32_unittest.cc نفسها (BIP-350).
    #[test]
    fn test_vectors_bip350() {
        for address in [
            "A1LQFN3A",
            "a1lqfn3a",
            "an83characterlonghumanreadablepartthatcontainsthetheexcludedcharactersbi\
             oandnumber11sg7hg6",
            "abcdef1l7aum6echk45nj3s0wdvt2fg8x9yrzpqzd3ryx",
            "split1checkupstagehandshakeupstreamerranterredcaperredlc445v",
            "?1v759aa",
        ] {
            assert!(decode(address).is_some(), "{address}");
        }
        for address in [
            "\u{20}1xj0phk",
            "\u{7f}1g6xzxy",
            "\u{80}1vctc34",
            "an84characterslonghumanreadablepartthatcontainsthetheexcludedcharactersb\
             ioandnumber11d6pts4",
            "qyrz8wqd2c9m",
            "1qyrz8wqd2c9m",
            "y1b0jsk6g",
            "lt1igcx5c0",
            "in1muywd",
            "mm1crxm3i",
            "au1s5cgom",
            "M1VUXWEZ",
            "16plkw9",
            "1p2gdwpf",
        ] {
            assert!(decode(address).is_none(), "{address:?}");
        }
        segwit_conversion_cases();
    }

    fn segwit_conversion_cases() {
        for (address, script_pub_key_hex) in [
            (
                "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
                "0014751e76e8199196d454941c45d1b3a323f1433bd6",
            ),
            (
                "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
                "00201863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262",
            ),
            (
                "bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7k\
                 t5nd6y",
                "5128751e76e8199196d454941c45d1b3a323f1433bd6751e76e8199196d454941c45d1b3\
                 a323f1433bd6",
            ),
            ("bc1sw50qgdz25j", "6002751e"),
            (
                "bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs",
                "5210751e76e8199196d454941c45d1b3a323",
            ),
            (
                "tb1qqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesrxh6hy",
                "0020000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
            ),
            (
                "tb1pqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesf3hn0c",
                "5120000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
            ),
            (
                "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
                "512079be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
            ),
        ] {
            let decoded = decode_for_bitcoin(address).expect(address);
            assert_eq!(
                hex_lower(&decoded.data),
                &script_pub_key_hex[4..],
                "{address}"
            );
            assert_eq!(
                encode_for_bitcoin(&decoded.data, &decoded.hrp, decoded.witness),
                address
            );
        }
    }

    #[test]
    fn encode_decode() {
        let payload = [0u8, 1, 2, 3];
        let encoded = encode(&payload, "hrp", Encoding::Bech32);
        assert_eq!(encoded, "hrp1qqqsyqclh5s2z");
        let decoded = decode(&encoded).unwrap();
        assert_eq!(decoded.hrp, "hrp");
        assert_eq!(decoded.encoding, Encoding::Bech32);
        assert_eq!(decoded.data, payload);
        assert_eq!(decoded.witness, 0);

        let encoded = encode(&payload, "hrp", Encoding::Bech32m);
        assert_eq!(encoded, "hrp1qqqsyqc2tyu0q");
        let decoded = decode(&encoded).unwrap();
        assert_eq!(decoded.hrp, "hrp");
        assert_eq!(decoded.encoding, Encoding::Bech32m);
        assert_eq!(decoded.data, payload);
        assert_eq!(decoded.witness, 0);
    }

    #[test]
    fn encode_decode_for_bitcoin() {
        let payload = [0u8, 1, 2, 3];
        let encoded = encode_for_bitcoin(&payload, "hrp", 0);
        assert_eq!(encoded, "hrp1qqqqsyqc4clnsl");
        let decoded = decode_for_bitcoin(&encoded).unwrap();
        assert_eq!(decoded.hrp, "hrp");
        assert_eq!(decoded.encoding, Encoding::Bech32);
        assert_eq!(decoded.data, payload);
        assert_eq!(decoded.witness, 0);

        let encoded = encode_for_bitcoin(&payload, "hrp", 7);
        assert_eq!(encoded, "hrp18qqqsyqcpt0nyz");
        let decoded = decode_for_bitcoin(&encoded).unwrap();
        assert_eq!(decoded.hrp, "hrp");
        assert_eq!(decoded.encoding, Encoding::Bech32m);
        assert_eq!(decoded.data, payload);
        assert_eq!(decoded.witness, 7);
    }
}
