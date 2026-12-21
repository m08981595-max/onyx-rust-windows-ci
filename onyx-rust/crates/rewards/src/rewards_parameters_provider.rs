// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! بارامترات Rewards المخزنة محليًا — ترجمة حرفية
//! للجزء النقي من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_rewards/core/engine/parameters/rewards_parameters_provider.h`
//! و`rewards_parameters_provider.cc`، مع بنيتي
//! `RewardsParameters` و`Regions` من `core/mojom/rewards.mojom`
//! ودالة `ValueToWalletProviderRegions` التي يستدعيها
//! المزوّد من `engine/endpoints/brave/get_parameters.cc`
//! (رابط/طريقة الـendpoint لم يُترجما قصدًا: لا وجهة
//! Brave عندنا، والجلب بوابته خدمتنا المقابلة
//! NeedsOwnService عند المستدعي). اختبار
//! `rewards_parameters_provider_unittest.cc` حالة
//! `DictToParameters` منعكسة ببياناتها أسفل الملف؛
//! حالات الجلب/الكاش الشبكية لا تُدّعى هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::DictValue`/`base::Value` (Chromium) حدّ
//!   [`Value`]/[`DictValue`] هنا بأنواعهما الظاهرة من
//!   استعمال الأصل: `FindDouble` يقبل `int` محوَّلًا
//!   كما Chromium، و`is_double` في القوائم صارم النوع،
//!   ومسار منقط `tip.choices` يبني قاموسًا متداخلًا.
//! - `base::ValueToTime`/`TimeToValue`: سلسلة ميكروثواني
//!   منذ حقبة Windows كما صيغة تخزين الأصل، والقيمة
//!   هنا `i64` بتلك الوحدة نفسها.
//! - المؤقّت/الجلب/الـprefs في بقية المزوّد لم تُترجم؛
//!   ثوابت الفواصل الثلاثة منقولة لقرار جدولة المضيف.

use std::collections::BTreeMap;
use std::time::Duration;

/// يقابل `kRefreshInterval` في الأصل: 3 ساعات.
pub const K_REFRESH_INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);
/// يقابل `kErrorRetryInterval`: 30 ثانية.
pub const K_ERROR_RETRY_INTERVAL: Duration = Duration::from_secs(30);
/// يقابل `kRandomDelay`: 10 دقائق.
pub const K_RANDOM_DELAY: Duration = Duration::from_secs(10 * 60);

// مفاتيح التخزين في الأصل حرفيًا.
const K_RATE_KEY: &str = "rate";
const K_TIP_CHOICES_PATH: &str = "tip.choices";
const K_TIP_MONTHLY_CHOICES_PATH: &str = "tip.monthly_choices";
const K_PAYOUT_STATUS_KEY: &str = "payout_status";
const K_WALLET_PROVIDER_REGIONS_KEY: &str = "wallet_provider_regions";
const K_VBAT_DEADLINE_KEY: &str = "vbat_deadline";
const K_VBAT_EXPIRED_KEY: &str = "vbat_expired";
const K_TOS_VERSION: &str = "tos_version";

/// حدّ `base::Value` بأنواعه المستعملة في هذا المنطق.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    List(Vec<Value>),
    Dict(DictValue),
}

/// حدّ `base::DictValue`: أزواج مفتاح/قيمة بترتيب
/// الإدخال؛ البحث بالأول المطابق.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue(pub Vec<(String, Value)>);

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    /// يقابل `DictValue::Find`.
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// يقابل `DictValue::Set`: استبدال أو إضافة.
    pub fn set(&mut self, key: &str, value: Value) {
        if let Some(slot) = self.0.iter_mut().find(|(name, _)| name == key) {
            slot.1 = value;
        } else {
            self.0.push((key.to_string(), value));
        }
    }

    /// يقابل `FindDouble`: double أو int محوَّل.
    pub fn find_double(&self, key: &str) -> Option<f64> {
        match self.find(key) {
            Some(Value::Double(value)) => Some(*value),
            Some(Value::Int(value)) => Some(f64::from(*value)),
            _ => None,
        }
    }

    /// يقابل `FindBool`.
    pub fn find_bool(&self, key: &str) -> Option<bool> {
        match self.find(key) {
            Some(Value::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    /// يقابل `FindInt`.
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.find(key) {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        }
    }

    /// يقابل `FindDict`.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.find(key) {
            Some(Value::Dict(dict)) => Some(dict),
            _ => None,
        }
    }

    /// يقابل `FindListByDottedPath` لمسار منقط واحد
    /// المستوى كما استعمال الأصل (`tip.choices`).
    pub fn find_list_by_dotted_path(&self, path: &str) -> Option<&Vec<Value>> {
        let (head, tail) = path.split_once('.')?;
        match self.find_dict(head)?.find(tail) {
            Some(Value::List(list)) => Some(list),
            _ => None,
        }
    }

    /// يقابل `SetByDottedPath` لمسار منقط واحد المستوى.
    pub fn set_by_dotted_path(&mut self, path: &str, value: Value) {
        let Some((head, tail)) = path.split_once('.') else {
            self.set(path, value);
            return;
        };
        if !matches!(self.find(head), Some(Value::Dict(_))) {
            self.set(head, Value::Dict(DictValue::new()));
        }
        if let Some(Value::Dict(dict)) = self
            .0
            .iter_mut()
            .find(|(name, _)| name == head)
            .map(|(_, value)| value)
        {
            dict.set(tail, value);
        }
    }
}

/// يقابل `mojom::Regions`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Regions {
    pub allow: Vec<String>,
    pub block: Vec<String>,
}

/// يقابل `mojom::RewardsParameters` بافتراضيات الـmojom
/// (`tos_version = 0` وبقية الحقول صفرية/فارغة).
/// `vbat_deadline` ميكروثواني منذ حقبة Windows كما
/// `mojo_base.mojom.Time` في تخزين الأصل.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RewardsParameters {
    pub rate: f64,
    pub tip_choices: Vec<f64>,
    pub monthly_tip_choices: Vec<f64>,
    pub payout_status: BTreeMap<String, String>,
    pub wallet_provider_regions: BTreeMap<String, Regions>,
    pub vbat_deadline: i64,
    pub vbat_expired: bool,
    pub tos_version: i32,
}

/// يقابل `endpoints::GetParameters::ValueToWalletProviderRegions`
/// بمنطقه حرفيًا، بلا رابط الـendpoint.
pub fn value_to_wallet_provider_regions(value: &Value) -> Option<BTreeMap<String, Regions>> {
    let Value::Dict(dict) = value else {
        return None;
    };

    fn get_list(name: &str, dict: &DictValue) -> Vec<String> {
        let mut countries = Vec::new();
        if let Some(Value::List(list)) = dict.find(name) {
            for country in list {
                if let Value::String(country) = country {
                    countries.push(country.clone());
                }
            }
        }
        countries
    }

    let mut regions_map = BTreeMap::new();
    for (wallet_provider, regions_value) in &dict.0 {
        if let Value::Dict(regions) = regions_value {
            regions_map.insert(
                wallet_provider.clone(),
                Regions {
                    allow: get_list("allow", regions),
                    block: get_list("block", regions),
                },
            );
        }
    }
    Some(regions_map)
}

/// يقابل `RewardsParametersProvider::DictToParameters`
/// بترتيب قراءته وفروعه: بلا `rate` لا بيانات صالحة،
/// وبقية الحقول أفضل جهد بافتراضياتها.
pub fn dict_to_parameters(dict: &DictValue) -> Option<RewardsParameters> {
    // If the "rate" key does not exist, then assume that we don't yet have
    // valid data in the cache. For other fields, perform a best-effort read and
    // fallback to default field data if not available.
    let mut parameters = RewardsParameters {
        rate: dict.find_double(K_RATE_KEY)?,
        ..Default::default()
    };

    if let Some(list) = dict.find_list_by_dotted_path(K_TIP_CHOICES_PATH) {
        for list_value in list {
            if let Value::Double(value) = list_value {
                parameters.tip_choices.push(*value);
            }
        }
    }

    if let Some(list) = dict.find_list_by_dotted_path(K_TIP_MONTHLY_CHOICES_PATH) {
        for list_value in list {
            if let Value::Double(value) = list_value {
                parameters.monthly_tip_choices.push(*value);
            }
        }
    }

    if let Some(payout_status) = dict.find_dict(K_PAYOUT_STATUS_KEY) {
        for (key, item_value) in &payout_status.0 {
            if let Value::String(value) = item_value {
                parameters.payout_status.insert(key.clone(), value.clone());
            }
        }
    }

    if let Some(regions_value) = dict.find(K_WALLET_PROVIDER_REGIONS_KEY) {
        if let Some(regions) = value_to_wallet_provider_regions(regions_value) {
            parameters.wallet_provider_regions = regions;
        }
    }

    if let Some(deadline_value) = dict.find(K_VBAT_DEADLINE_KEY) {
        if let Some(time) = value_to_time(deadline_value) {
            parameters.vbat_deadline = time;
        }
    }

    if let Some(vbat_expired) = dict.find_bool(K_VBAT_EXPIRED_KEY) {
        parameters.vbat_expired = vbat_expired;
    }

    if let Some(tos_version) = dict.find_int(K_TOS_VERSION) {
        parameters.tos_version = tos_version;
    }

    Some(parameters)
}

/// يقابل `base::ValueToTime`: سلسلة ميكروثواني منذ
/// حقبة Windows فقط.
fn value_to_time(value: &Value) -> Option<i64> {
    match value {
        Value::String(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

/// يقابل `base::TimeToValue`.
fn time_to_value(time_micros_since_windows_epoch: i64) -> Value {
    Value::String(time_micros_since_windows_epoch.to_string())
}

fn vector_to_list<T: Clone>(values: &[T], wrap: impl Fn(T) -> Value) -> Value {
    Value::List(values.iter().cloned().map(wrap).collect())
}

/// يقابل بناء القاموس في `StoreParameters` بترتيب
/// كتابته، بلا كتابة prefs (قرار مضيف محلي).
pub fn parameters_to_dict(parameters: &RewardsParameters) -> DictValue {
    let mut dict = DictValue::new();

    dict.set(K_RATE_KEY, Value::Double(parameters.rate));
    dict.set_by_dotted_path(
        K_TIP_CHOICES_PATH,
        vector_to_list(&parameters.tip_choices, Value::Double),
    );
    dict.set_by_dotted_path(
        K_TIP_MONTHLY_CHOICES_PATH,
        vector_to_list(&parameters.monthly_tip_choices, Value::Double),
    );
    dict.set(
        K_PAYOUT_STATUS_KEY,
        Value::Dict(DictValue(
            parameters
                .payout_status
                .iter()
                .map(|(key, value)| (key.clone(), Value::String(value.clone())))
                .collect(),
        )),
    );

    let mut wallet_provider_regions_dict = DictValue::new();
    for (wallet_provider, regions) in &parameters.wallet_provider_regions {
        let mut regions_dict = DictValue::new();
        regions_dict.set("allow", vector_to_list(&regions.allow, Value::String));
        regions_dict.set("block", vector_to_list(&regions.block, Value::String));
        wallet_provider_regions_dict.set(wallet_provider, Value::Dict(regions_dict));
    }

    dict.set(
        K_WALLET_PROVIDER_REGIONS_KEY,
        Value::Dict(wallet_provider_regions_dict),
    );
    dict.set(K_VBAT_DEADLINE_KEY, time_to_value(parameters.vbat_deadline));
    dict.set(K_VBAT_EXPIRED_KEY, Value::Bool(parameters.vbat_expired));
    dict.set(K_TOS_VERSION, Value::Int(parameters.tos_version));

    dict
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_list(values: &[&str]) -> Value {
        Value::List(
            values
                .iter()
                .map(|value| Value::String((*value).to_string()))
                .collect(),
        )
    }

    fn regions(allow: &[&str], block: &[&str]) -> Value {
        let mut dict = DictValue::new();
        dict.set("allow", string_list(allow));
        dict.set("block", string_list(block));
        Value::Dict(dict)
    }

    /// `kCachedParametersJSON` في اختبار الأصل مبنيًا
    /// بقيم حدّنا نفسها وبياناته حرفيًا.
    fn cached_parameters_dict() -> DictValue {
        let mut payout_status = DictValue::new();
        for provider in ["bitflyer", "solana", "unverified", "uphold"] {
            payout_status.set(provider, Value::String("processing".to_string()));
        }
        payout_status.set("zebpay", Value::String(String::new()));

        let mut wallet_provider_regions = DictValue::new();
        wallet_provider_regions.set("bitflyer", regions(&["JP"], &[]));
        wallet_provider_regions.set("solana", regions(&[], &["KP", "ES"]));
        wallet_provider_regions.set("uphold", regions(&["GB", "US"], &[]));
        wallet_provider_regions.set("zebpay", regions(&["IN"], &[]));

        let mut dict = DictValue::new();
        dict.set(K_PAYOUT_STATUS_KEY, Value::Dict(payout_status));
        dict.set(K_RATE_KEY, Value::Double(0.25));
        dict.set_by_dotted_path(
            K_TIP_CHOICES_PATH,
            Value::List(vec![
                Value::Double(1.25),
                Value::Double(5.0),
                Value::Double(10.5),
            ]),
        );
        dict.set_by_dotted_path(
            K_TIP_MONTHLY_CHOICES_PATH,
            Value::List(vec![
                Value::Double(1.25),
                Value::Double(5.0),
                Value::Double(10.5),
            ]),
        );
        dict.set(K_TOS_VERSION, Value::Int(1));
        dict.set(
            K_VBAT_DEADLINE_KEY,
            Value::String("13343184000000000".to_string()),
        );
        dict.set(K_VBAT_EXPIRED_KEY, Value::Bool(true));
        dict.set(
            K_WALLET_PROVIDER_REGIONS_KEY,
            Value::Dict(wallet_provider_regions),
        );
        dict
    }

    /// يعكس `TEST_F(RewardsParametersProviderTest, DictToParameters)`.
    /// موعد الأصل `2023-10-31 00:00:00` UTC هو قيمة
    /// الميكروثواني المخزنة نفسها.
    #[test]
    fn dict_to_parameters_matches_upstream() {
        assert!(dict_to_parameters(&DictValue::new()).is_none());

        let params = dict_to_parameters(&cached_parameters_dict()).expect("params");
        assert_eq!(params.payout_status["uphold"], "processing");
        assert_eq!(params.rate, 0.25);
        assert_eq!(params.tip_choices, vec![1.25, 5.0, 10.5]);
        assert_eq!(params.monthly_tip_choices, vec![1.25, 5.0, 10.5]);
        assert_eq!(params.tos_version, 1);
        assert_eq!(params.vbat_deadline, 13_343_184_000_000_000);
        assert!(params.vbat_expired);
        assert_eq!(
            params.wallet_provider_regions["uphold"].allow,
            vec!["GB".to_string(), "US".to_string()]
        );
    }

    /// أفضل جهد بلا حقول اختيارية، و`rate` صحيح النوع
    /// يتحول كما `FindDouble`، وعناصر قائمة غير double
    /// تُتخطى كما `is_double` الصارم.
    #[test]
    fn dict_to_parameters_best_effort() {
        let mut dict = DictValue::new();
        dict.set(K_RATE_KEY, Value::Int(1));
        dict.set_by_dotted_path(
            K_TIP_CHOICES_PATH,
            Value::List(vec![Value::Int(5), Value::Double(2.5)]),
        );
        let params = dict_to_parameters(&dict).expect("params");
        assert_eq!(params.rate, 1.0);
        assert_eq!(params.tip_choices, vec![2.5]);
        assert!(params.monthly_tip_choices.is_empty());
        assert!(params.payout_status.is_empty());
        assert_eq!(params.tos_version, 0);
        assert!(!params.vbat_expired);
    }

    /// دورة تخزين/قراءة ببناء `StoreParameters` نفسه.
    #[test]
    fn parameters_dict_round_trip() {
        let params = dict_to_parameters(&cached_parameters_dict()).expect("params");
        let stored = parameters_to_dict(&params);
        assert_eq!(dict_to_parameters(&stored), Some(params));
    }
}
