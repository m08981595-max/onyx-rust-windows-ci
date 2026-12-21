// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات قرار المساهمة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/engine/contribution/contribution_util.{h,cc}`
//! - تعدادات `RewardsType`/`ReportType`/`ContributionProcessor`
//!   من `components/brave_rewards/core/mojom/rewards.mojom`
//!   بقيمها كما هي (فيها فجوات وقيم مهجورة محفوظة)
//! - اختباره `contribution_util_unittest.cc` (حالاته الأربع
//!   منعكسة أسفل الملف بنفس البيانات والترتيب).
//!
//! قرار محلي خالص: نوع تقرير ومعالج تالٍ وكفاية رصيد
//! وعدد أصوات. لا دفع ولا محفظة خارجية ولا وجهة هنا؛
//! أسماء المعالجين معرّفات بيانات محلية من
//! `engine_constants` المترجمة، والتنفيذ الخادمي بلا
//! مقابل عندنا بعد.
//!
//! ## حدود الربط وأمانة سلوكية
//! - `GetProcessor` لا يعرف ZebPay/Solana في الأصل فيرجع
//!   `NONE` لهما ولأي مجهول — محفوظ كما هو، و
//!   `GetNextProcessor` سلسلته blinded→uphold→bitflyer→""
//!   والمجهول يرجع blinded.
//! - `HaveEnoughFundsToContribute` جزئيًا يقصّ المبلغ إلى
//!   الرصيد عند التجاوز ويعدّ صفر الرصيد وحده فشلًا
//!   (رصيد سالب جزئيًا «ينجح» ويقصّ إليه كما الأصل)؛
//!   وكليًا المقارنة `amount > balance` وحدها.
//! - `GetVotesFromAmount`: `floor(amount / 0.25)` ثم تحويل
//!   ضمني إلى `int32_t` في الأصل (فيضه سلوك غير معرّف
//!   هناك؛ هنا `as` يُشبِع — عيب حدّي مسجل).
//! - `DCHECK(amount)` و`DCHECK_GT(kVotePrice, 0)` لا
//!   مقابل لهما: المرجع غير فارغ بنيويًا وثابت السعر
//!   المترجم موجب.

use crate::engine_constants::{constant, global_constant};

/// مقابل `mojom::RewardsType` بقيم الـmojom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum RewardsType {
    AutoContribute = 2,
    OneTimeTip = 8,
    RecurringTip = 16,
    Transfer = 17,
    Payment = 18,
}

/// مقابل `mojom::ReportType` بقيم الـmojom وفجواتها.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ReportType {
    GrantUgp = 0,
    AutoContribution = 1,
    GrantAd = 3,
    TipRecurring = 4,
    Tip = 5,
}

/// مقابل `mojom::ContributionProcessor` بقيم الـmojom،
/// ومنها المهجورة `GEMINI_DEPRECATED = 5`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContributionProcessor {
    None = 0,
    BraveTokens = 1,
    Uphold = 2,
    Bitflyer = 4,
    GeminiDeprecated = 5,
}

/// مقابل `GetReportTypeFromRewardsType`: تلقائي وبقشيش
/// متكرر صراحة، وكل ما عداهما بقشيش.
pub fn get_report_type_from_rewards_type(rewards_type: RewardsType) -> ReportType {
    match rewards_type {
        RewardsType::AutoContribute => ReportType::AutoContribution,
        RewardsType::RecurringTip => ReportType::TipRecurring,
        _ => ReportType::Tip,
    }
}

/// مقابل `GetProcessor`.
pub fn get_processor(wallet_type: &str) -> ContributionProcessor {
    if wallet_type == global_constant::WALLET_UN_BLINDED {
        return ContributionProcessor::BraveTokens;
    }
    if wallet_type == global_constant::WALLET_UPHOLD {
        return ContributionProcessor::Uphold;
    }
    if wallet_type == global_constant::WALLET_BITFLYER {
        return ContributionProcessor::Bitflyer;
    }
    ContributionProcessor::None
}

/// مقابل `GetNextProcessor`.
pub fn get_next_processor(current_processor: &str) -> &'static str {
    if current_processor == global_constant::WALLET_UN_BLINDED {
        return global_constant::WALLET_UPHOLD;
    }
    if current_processor == global_constant::WALLET_UPHOLD {
        return global_constant::WALLET_BITFLYER;
    }
    if current_processor == global_constant::WALLET_BITFLYER {
        return "";
    }
    global_constant::WALLET_UN_BLINDED
}

/// مقابل `HaveEnoughFundsToContribute`: جزئيًا يقصّ
/// `amount` إلى الرصيد عند التجاوز.
// بنية الأصل حرفيًا؛ `<=` تختلف عند NaN.
#[allow(clippy::needless_bool)]
pub fn have_enough_funds_to_contribute(amount: &mut f64, partial: bool, balance: f64) -> bool {
    if partial {
        if balance == 0.0 {
            return false;
        }
        if *amount > balance {
            *amount = balance;
        }
        return true;
    }
    if *amount > balance {
        return false;
    }
    true
}

/// مقابل `GetVotesFromAmount`.
pub fn get_votes_from_amount(amount: f64) -> i32 {
    (amount / constant::VOTE_PRICE).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    // مرآة contribution_util_unittest.cc بحالاته الأربع
    // وبياناته وترتيبه.
    #[test]
    fn contribution_util_matches_original_cases() {
        assert_eq!(
            get_report_type_from_rewards_type(RewardsType::AutoContribute),
            ReportType::AutoContribution
        );
        assert_eq!(
            get_report_type_from_rewards_type(RewardsType::OneTimeTip),
            ReportType::Tip
        );
        assert_eq!(
            get_report_type_from_rewards_type(RewardsType::RecurringTip),
            ReportType::TipRecurring
        );

        assert_eq!(
            get_processor(global_constant::WALLET_UN_BLINDED),
            ContributionProcessor::BraveTokens
        );
        assert_eq!(
            get_processor(global_constant::WALLET_UPHOLD),
            ContributionProcessor::Uphold
        );
        assert_eq!(
            get_processor(global_constant::WALLET_BITFLYER),
            ContributionProcessor::Bitflyer
        );
        assert_eq!(get_processor("random-data"), ContributionProcessor::None);

        assert_eq!(
            get_next_processor(global_constant::WALLET_UN_BLINDED),
            global_constant::WALLET_UPHOLD
        );
        assert_eq!(
            get_next_processor(global_constant::WALLET_UPHOLD),
            global_constant::WALLET_BITFLYER
        );
        assert_eq!(get_next_processor(global_constant::WALLET_BITFLYER), "");
        assert_eq!(
            get_next_processor("random-data"),
            global_constant::WALLET_UN_BLINDED
        );

        let mut amount = 20.0;
        let mut balance = 0.0;
        assert!(!have_enough_funds_to_contribute(&mut amount, true, balance));
        balance = 10.0;
        assert!(have_enough_funds_to_contribute(&mut amount, true, balance));
        assert_eq!(amount, 10.0);
        amount = 20.0;
        assert!(!have_enough_funds_to_contribute(
            &mut amount,
            false,
            balance
        ));
        amount = 5.0;
        assert!(have_enough_funds_to_contribute(&mut amount, false, balance));
    }

    #[test]
    fn mojom_values_and_votes_match_original() {
        assert_eq!(RewardsType::AutoContribute as i32, 2);
        assert_eq!(RewardsType::OneTimeTip as i32, 8);
        assert_eq!(RewardsType::RecurringTip as i32, 16);
        assert_eq!(RewardsType::Transfer as i32, 17);
        assert_eq!(RewardsType::Payment as i32, 18);
        assert_eq!(ReportType::GrantUgp as i32, 0);
        assert_eq!(ReportType::GrantAd as i32, 3);
        assert_eq!(ContributionProcessor::GeminiDeprecated as i32, 5);
        // تحويلات/مدفوعات تقع في فرع البقشيش الافتراضي.
        assert_eq!(
            get_report_type_from_rewards_type(RewardsType::Transfer),
            ReportType::Tip
        );
        assert_eq!(
            get_report_type_from_rewards_type(RewardsType::Payment),
            ReportType::Tip
        );
        // ZebPay/Solana مجهولان لهذه الوحدة في الأصل.
        assert_eq!(
            get_processor(global_constant::WALLET_ZEB_PAY),
            ContributionProcessor::None
        );
        assert_eq!(
            get_processor(global_constant::WALLET_SOLANA),
            ContributionProcessor::None
        );
        assert_eq!(get_votes_from_amount(0.0), 0);
        assert_eq!(get_votes_from_amount(0.24), 0);
        assert_eq!(get_votes_from_amount(0.25), 1);
        assert_eq!(get_votes_from_amount(1.0), 4);
        assert_eq!(get_votes_from_amount(-0.1), -1);
    }
}
