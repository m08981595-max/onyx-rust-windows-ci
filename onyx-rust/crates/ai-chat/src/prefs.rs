// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/ai_chat/core/common/prefs.{h,cc}` — ترجمة حرفية
//! إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17 و25: تخصيصات المستخدم وذاكرته
//! ومهاراته (Skills) محلية في prefs البروفايل، بفروع الأصل
//! وترتيبه، واختبارات تعكس `prefs_unittest.cc` (44 حالة).
//! أسماء الـprefs من [`crate::pref_names`] بهويتنا، والقيم
//! الافتراضية من خطط التسجيل في [`crate::common`].
//!
//! حدود الربط (عيوب مطابقة صريحة):
//! - `PrefService` و`ScopedListPrefUpdate`/`ScopedDictPrefUpdate`
//!   ليست في اللقطة؛ [`AiChatPrefs`] مخزن القيم الخمس نفسه في
//!   الذاكرة بأنواع `base::Value`، والقراءة/الكتابة في مخزن
//!   البروفايل الفعلي عند حدّ الربط. `ClearPref` يرجع بالافتراضي
//!   المسجل (قاموس/قائمة فارغة) كما هنا.
//! - `base::DictValue` تخزينه مرتب بالمفتاح، فالقواميس هنا
//!   `BTreeMap` وترتيب تجوال المهارات بترتيب المعرّف كما الأصل.
//! - `base::Uuid::GenerateRandomV4` و`base::Time::Now` مدخلان
//!   صريحان (`id` و`now_micros`) لا توليد داخلي، حتى تبقى
//!   الوحدة نقية قابلة للاختبار؛ التوليد عند حدّ الربط.
//! - `base::TimeToValue`/`ValueToTime` (`base/json/values_util`)
//!   ليست في اللقطة؛ الوقت هنا ميكروثانية منذ Unix epoch ويُخزن
//!   `Double` بالثواني كما عقد `TimeToValue` الظاهر من استعماله،
//!   وصيغة النص في `ValueToTime` غير منفذة (تُعامل غير قابلة
//!   للتحليل = وقت فارغ 0 كما فرع الفشل في الأصل).
//! - عيبان في الأصل محفوظان ببند 19: `GetMemoriesFromPrefs`
//!   يستدعي `GetString()` بلا فحص نوع فيوقف العملية عند عنصر
//!   غير نصي (هنا `panic!` مختبر)، وتعليق `HasMemoryFromPrefs`
//!   يدّعي الرجوع بـfalse عند تعطيل الذاكرة والكود لا يفحص
//!   العلم أصلًا (نُقل الكود لا التعليق).
//! - `ListValue::EraseValue` في حذف ذاكرة: أول وقوع فقط بقدر
//!   عقدها الظاهر؛ التكرار مستحيل عبر `AddMemory` أصلًا.

use std::collections::BTreeMap;

use crate::pref_names;

/// اسم pref علم التخصيص (`kBraveAIChatUserCustomizationEnabled`).
pub const USER_CUSTOMIZATION_ENABLED_PREF: &str = pref_names::AI_CHAT_USER_CUSTOMIZATION_ENABLED;
/// اسم pref قاموس التخصيصات (`kBraveAIChatUserCustomizations`).
pub const USER_CUSTOMIZATIONS_PREF: &str = pref_names::AI_CHAT_USER_CUSTOMIZATIONS;
/// اسم pref علم الذاكرة (`kBraveAIChatUserMemoryEnabled`).
pub const USER_MEMORY_ENABLED_PREF: &str = pref_names::AI_CHAT_USER_MEMORY_ENABLED;
/// اسم pref قائمة الذكريات (`kBraveAIChatUserMemories`).
pub const USER_MEMORIES_PREF: &str = pref_names::AI_CHAT_USER_MEMORIES;
/// اسم pref قاموس المهارات (`kBraveAIChatSkills`).
pub const SKILLS_PREF: &str = pref_names::AI_CHAT_SKILLS;

/// قيمة pref بأنواع `base::Value` السبعة.
#[derive(Clone, Debug, PartialEq)]
pub enum PrefValue {
    Null,
    Bool(bool),
    Integer(i32),
    Double(f64),
    String(String),
    List(Vec<PrefValue>),
    Dict(BTreeMap<String, PrefValue>),
}

impl PrefValue {
    /// `DictValue::FindString` على قيمة قاموسية.
    fn find_string<'a>(dict: &'a BTreeMap<String, PrefValue>, key: &str) -> Option<&'a str> {
        match dict.get(key) {
            Some(PrefValue::String(value)) => Some(value),
            _ => None,
        }
    }
}

/// `mojom::Customizations` (`customization_settings.mojom`):
/// كل حقل قد يكون فارغًا إن لم يُضبط.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Customizations {
    pub name: String,
    pub job: String,
    pub tone: String,
    pub other: String,
}

/// `mojom::Skill` (`ai_chat.mojom`)، والوقتان ميكروثانية منذ
/// Unix epoch (0 = `base::Time()` الفارغ).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub id: String,
    pub shortcut: String,
    pub prompt: String,
    pub model: Option<String>,
    pub created_time_micros: i64,
    pub last_used_micros: i64,
}

/// قيم الـprefs الخمس التي تلمسها الوحدة، بافتراضيات تسجيلها
/// في `pref_names.cc`: العلمان `true` والقاموسان والقائمة فارغة.
#[derive(Clone, Debug, PartialEq)]
pub struct AiChatPrefs {
    pub user_customization_enabled: bool,
    pub user_customizations: BTreeMap<String, PrefValue>,
    pub user_memory_enabled: bool,
    pub user_memories: Vec<PrefValue>,
    pub skills: BTreeMap<String, PrefValue>,
}

impl Default for AiChatPrefs {
    fn default() -> Self {
        AiChatPrefs {
            user_customization_enabled: true,
            user_customizations: BTreeMap::new(),
            user_memory_enabled: true,
            user_memories: Vec::new(),
            skills: BTreeMap::new(),
        }
    }
}

/// `SkillDictToStruct` (`prefs.cc`): غياب `shortcut` أو `prompt`
/// النصيين = لا مهارة، و`model` اختياري، والوقتان من
/// `ValueToTime` أو فارغان عند الغياب/الفشل.
fn skill_dict_to_struct(id: &str, skill_dict: &BTreeMap<String, PrefValue>) -> Option<Skill> {
    let shortcut = PrefValue::find_string(skill_dict, "shortcut")?;
    let prompt = PrefValue::find_string(skill_dict, "prompt")?;
    let model = PrefValue::find_string(skill_dict, "model").map(str::to_string);
    Some(Skill {
        id: id.to_string(),
        shortcut: shortcut.to_string(),
        prompt: prompt.to_string(),
        model,
        created_time_micros: skill_dict
            .get("created_time")
            .and_then(value_to_time_micros)
            .unwrap_or(0),
        last_used_micros: skill_dict
            .get("last_used")
            .and_then(value_to_time_micros)
            .unwrap_or(0),
    })
}

/// `SkillStructToDict` (`prefs.cc`): `model` يُكتب فقط إن وُجد،
/// والوقتان دائمًا عبر `TimeToValue`.
fn skill_struct_to_dict(skill: &Skill) -> BTreeMap<String, PrefValue> {
    let mut skill_dict = BTreeMap::new();
    skill_dict.insert(
        "shortcut".to_string(),
        PrefValue::String(skill.shortcut.clone()),
    );
    skill_dict.insert(
        "prompt".to_string(),
        PrefValue::String(skill.prompt.clone()),
    );
    if let Some(model) = &skill.model {
        skill_dict.insert("model".to_string(), PrefValue::String(model.clone()));
    }
    skill_dict.insert(
        "created_time".to_string(),
        time_micros_to_value(skill.created_time_micros),
    );
    skill_dict.insert(
        "last_used".to_string(),
        time_micros_to_value(skill.last_used_micros),
    );
    skill_dict
}

/// `base::TimeToValue` بقدر عقدها: ثوانٍ منذ Unix epoch كـdouble.
fn time_micros_to_value(micros: i64) -> PrefValue {
    PrefValue::Double(micros as f64 / 1_000_000.0)
}

/// `base::ValueToTime` لصيغة الـdouble فقط (انظر رأس الوحدة).
fn value_to_time_micros(value: &PrefValue) -> Option<i64> {
    match value {
        PrefValue::Double(seconds) if seconds.is_finite() => {
            Some((seconds * 1_000_000.0).round() as i64)
        }
        _ => None,
    }
}

/// `IsValidAndUniqueShortcut` (`prefs.cc`): غير فارغ، وحروفه
/// ASCII أبجدية رقمية أو `_` أو `-`، ولا يكرر اختصار مهارة
/// أخرى (عدا `exclude_id` عند التحديث)؛ المدخلات غير القاموسية
/// واختصاراتها غير النصية تُتخطى.
fn is_valid_and_unique_shortcut(prefs: &AiChatPrefs, shortcut: &str, exclude_id: &str) -> bool {
    // Check format validation
    if shortcut.is_empty() {
        return false;
    }
    if !shortcut
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return false;
    }
    // Check for duplicates
    for (id, skill_value) in &prefs.skills {
        let PrefValue::Dict(skill_dict) = skill_value else {
            continue;
        };
        // Skip if this is the same ID we're updating
        if !exclude_id.is_empty() && id == exclude_id {
            continue;
        }
        if PrefValue::find_string(skill_dict, "shortcut") == Some(shortcut) {
            return false; // Duplicate found
        }
    }
    true // Valid and unique
}

impl AiChatPrefs {
    /// `GetCustomizationsFromPrefs`: كل حقل نصي أو فارغ.
    pub fn get_customizations(&self) -> Customizations {
        let get_string_or_empty = |key: &str| {
            PrefValue::find_string(&self.user_customizations, key)
                .unwrap_or("")
                .to_string()
        };
        Customizations {
            name: get_string_or_empty("name"),
            job: get_string_or_empty("job"),
            tone: get_string_or_empty("tone"),
            other: get_string_or_empty("other"),
        }
    }

    /// `SetCustomizationsToPrefs`: القاموس كله بأربعة مفاتيح.
    pub fn set_customizations(&mut self, customizations: &Customizations) {
        self.user_customizations = BTreeMap::from([
            (
                "name".to_string(),
                PrefValue::String(customizations.name.clone()),
            ),
            (
                "job".to_string(),
                PrefValue::String(customizations.job.clone()),
            ),
            (
                "tone".to_string(),
                PrefValue::String(customizations.tone.clone()),
            ),
            (
                "other".to_string(),
                PrefValue::String(customizations.other.clone()),
            ),
        ]);
    }

    /// `ResetCustomizationsPref`: `ClearPref` = الافتراضي الفارغ.
    pub fn reset_customizations(&mut self) {
        self.user_customizations.clear();
    }

    /// `GetMemoriesFromPrefs`: `GetString()` بلا فحص نوع كما
    /// الأصل، فعنصر غير نصي إيقاف موثق (رأس الوحدة).
    pub fn get_memories(&self) -> Vec<String> {
        self.user_memories
            .iter()
            .map(|memory| match memory {
                PrefValue::String(value) => value.clone(),
                _ => panic!(
                    "prefs: عنصر ذاكرة غير نصي؛ الأصل يستدعي GetString() \
                     بلا فحص فيوقف العملية"
                ),
            })
            .collect()
    }

    /// `AddMemoryToPrefs`: التكرار يُتجاهل بصمت.
    pub fn add_memory(&mut self, memory: &str) {
        for item in &self.user_memories {
            if matches!(item, PrefValue::String(value) if value == memory) {
                // Silently ignore duplicate items.
                return;
            }
        }
        self.user_memories
            .push(PrefValue::String(memory.to_string()));
    }

    /// `UpdateMemoryInPrefs`: أول مطابقة نصية تُستبدل، و`true`
    /// عند التحديث و`false` عند عدم الوجود.
    pub fn update_memory(&mut self, old_memory: &str, new_memory: &str) -> bool {
        for item in &mut self.user_memories {
            if matches!(item, PrefValue::String(value) if value == old_memory) {
                *item = PrefValue::String(new_memory.to_string());
                return true;
            }
        }
        false
    }

    /// `DeleteMemoryFromPrefs`: `EraseValue`، وعدم الوجود صامت.
    pub fn delete_memory(&mut self, memory: &str) {
        if let Some(pos) = self
            .user_memories
            .iter()
            .position(|item| matches!(item, PrefValue::String(value) if value == memory))
        {
            self.user_memories.remove(pos);
        }
    }

    /// `HasMemoryFromPrefs`: الكود لا يفحص علم التفعيل رغم
    /// تعليق الترويسة (رأس الوحدة).
    pub fn has_memory(&self, memory: &str) -> bool {
        self.user_memories
            .iter()
            .any(|item| matches!(item, PrefValue::String(value) if value == memory))
    }

    /// `DeleteAllMemoriesFromPrefs`: `ClearPref` = قائمة فارغة.
    pub fn delete_all_memories(&mut self) {
        self.user_memories.clear();
    }

    /// `GetUserMemoryDictFromPrefs`: لا شيء عند تعطيل العلمين،
    /// وحقول التخصيص غير الفارغة فقط عند تفعيله، وقائمة
    /// الذكريات منسوخة فقط إن غير فارغة وعلمها مفعّل، والقاموس
    /// الفارغ في النهاية = لا شيء.
    pub fn get_user_memory_dict(&self) -> Option<BTreeMap<String, PrefValue>> {
        if !self.user_customization_enabled && !self.user_memory_enabled {
            return None;
        }
        let mut user_memory = BTreeMap::new();
        if self.user_customization_enabled {
            // Only set values when they have actual content
            for key in ["name", "job", "tone", "other"] {
                if let Some(value) = PrefValue::find_string(&self.user_customizations, key) {
                    if !value.is_empty() {
                        user_memory.insert(key.to_string(), PrefValue::String(value.to_string()));
                    }
                }
            }
        }
        if self.user_memory_enabled && !self.user_memories.is_empty() {
            user_memory.insert(
                "memories".to_string(),
                PrefValue::List(self.user_memories.clone()),
            );
        }
        if user_memory.is_empty() {
            return None;
        }
        Some(user_memory)
    }

    /// `GetSkillsFromPrefs`: غير القاموسي والمشوّه يُتخطيان،
    /// والترتيب بترتيب المعرّف (تخزين `DictValue` المرتب).
    pub fn get_skills(&self) -> Vec<Skill> {
        let mut skills = Vec::new();
        for (id, skill_value) in &self.skills {
            let PrefValue::Dict(skill_dict) = skill_value else {
                continue;
            };
            if let Some(skill) = skill_dict_to_struct(id, skill_dict) {
                skills.push(skill);
            }
        }
        skills
    }

    /// `GetSkillFromPrefs`: غائب أو غير قاموسي أو مشوّه = لا شيء.
    pub fn get_skill(&self, id: &str) -> Option<Skill> {
        let PrefValue::Dict(skill_dict) = self.skills.get(id)? else {
            return None;
        };
        skill_dict_to_struct(id, skill_dict)
    }

    /// `AddSkillToPrefs`: prompt فارغ أو اختصار غير صالح/مكرر =
    /// لا شيء بصمت؛ وإلا مهارة بـ`id` ووقت إنشاء/استعمال واحد
    /// من حدّ الربط (UUID و`Time::Now` في الأصل). الرجوع
    /// بحدوث الإضافة معلومة إضافية عن `void` الأصلية.
    pub fn add_skill(
        &mut self,
        id: &str,
        shortcut: &str,
        prompt: &str,
        model: Option<&str>,
        now_micros: i64,
    ) -> bool {
        if prompt.is_empty() || !is_valid_and_unique_shortcut(self, shortcut, "") {
            return false;
        }
        let skill = Skill {
            id: id.to_string(),
            shortcut: shortcut.to_string(),
            prompt: prompt.to_string(),
            model: model.map(str::to_string),
            created_time_micros: now_micros,
            last_used_micros: now_micros,
        };
        self.skills.insert(
            id.to_string(),
            PrefValue::Dict(skill_struct_to_dict(&skill)),
        );
        true
    }

    /// `UpdateSkillInPrefs`: نفس بوابة الصلاحية مع استثناء
    /// الذات، وغياب المعرّف أو قاموسه = لا شيء؛ `model` الغائب
    /// يمسح المفتاح، والوقتان لا يُلمسان.
    pub fn update_skill(
        &mut self,
        id: &str,
        shortcut: &str,
        prompt: &str,
        model: Option<&str>,
    ) -> bool {
        if prompt.is_empty() || !is_valid_and_unique_shortcut(self, shortcut, id) {
            return false;
        }
        let Some(PrefValue::Dict(skill_dict)) = self.skills.get_mut(id) else {
            return false;
        };
        skill_dict.insert(
            "shortcut".to_string(),
            PrefValue::String(shortcut.to_string()),
        );
        skill_dict.insert("prompt".to_string(), PrefValue::String(prompt.to_string()));
        match model {
            Some(model) => {
                skill_dict.insert("model".to_string(), PrefValue::String(model.to_string()));
            }
            None => {
                skill_dict.remove("model");
            }
        }
        true
    }

    /// `DeleteSkillFromPrefs`: مسح المفتاح، وعدم الوجود صامت.
    pub fn delete_skill(&mut self, id: &str) {
        self.skills.remove(id);
    }

    /// `UpdateSkillLastUsedInPrefs`: غياب المعرّف أو قاموسه =
    /// لا شيء؛ وإلا `last_used` = وقت حدّ الربط (`Time::Now`).
    pub fn update_skill_last_used(&mut self, id: &str, now_micros: i64) -> bool {
        let Some(PrefValue::Dict(skill_dict)) = self.skills.get_mut(id) else {
            return false;
        };
        skill_dict.insert("last_used".to_string(), time_micros_to_value(now_micros));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customizations(name: &str, job: &str, tone: &str, other: &str) -> Customizations {
        Customizations {
            name: name.to_string(),
            job: job.to_string(),
            tone: tone.to_string(),
            other: other.to_string(),
        }
    }

    #[test]
    fn pref_names_and_defaults_match_registration() {
        assert_eq!(
            USER_CUSTOMIZATION_ENABLED_PREF,
            "onyx.ai_chat.user_customization_enabled"
        );
        assert_eq!(SKILLS_PREF, "onyx.ai_chat.smart_modes");
        let prefs = AiChatPrefs::default();
        assert!(prefs.user_customization_enabled);
        assert!(prefs.user_memory_enabled);
        assert!(prefs.user_customizations.is_empty());
        assert!(prefs.user_memories.is_empty());
        assert!(prefs.skills.is_empty());
    }

    #[test]
    fn customizations_round_trip_partial_and_reset() {
        let mut prefs = AiChatPrefs::default();
        assert_eq!(prefs.get_customizations(), Customizations::default());
        prefs.set_customizations(&customizations("Abdullah", "student", "direct", "rust"));
        assert_eq!(
            prefs.get_customizations(),
            customizations("Abdullah", "student", "direct", "rust")
        );
        // جزئي: مفاتيح غائبة أو غير نصية ترجع فارغة.
        prefs.user_customizations = BTreeMap::from([
            ("name".to_string(), PrefValue::String("A".to_string())),
            ("job".to_string(), PrefValue::Integer(3)),
        ]);
        assert_eq!(prefs.get_customizations(), customizations("A", "", "", ""));
        prefs.set_customizations(&Customizations::default());
        assert_eq!(prefs.user_customizations.len(), 4);
        prefs.reset_customizations();
        assert!(prefs.user_customizations.is_empty());
    }

    #[test]
    fn memories_crud_duplicate_and_missing() {
        let mut prefs = AiChatPrefs::default();
        assert!(prefs.get_memories().is_empty());
        prefs.add_memory("likes rust");
        prefs.add_memory("studies arabic");
        prefs.add_memory("likes rust");
        assert_eq!(prefs.get_memories(), ["likes rust", "studies arabic"]);
        assert!(prefs.has_memory("likes rust"));
        assert!(!prefs.has_memory("missing"));
        assert!(prefs.update_memory("likes rust", "loves rust"));
        assert!(!prefs.update_memory("missing", "x"));
        assert_eq!(prefs.get_memories(), ["loves rust", "studies arabic"]);
        prefs.delete_memory("missing");
        prefs.delete_memory("loves rust");
        assert_eq!(prefs.get_memories(), ["studies arabic"]);
        prefs.delete_all_memories();
        assert!(prefs.get_memories().is_empty());
    }

    #[test]
    fn has_memory_ignores_enabled_flag_like_original_code() {
        let mut prefs = AiChatPrefs::default();
        prefs.add_memory("kept");
        prefs.user_memory_enabled = false;
        // تعليق الترويسة يدّعي false والكود لا يفحص العلم.
        assert!(prefs.has_memory("kept"));
    }

    #[test]
    #[should_panic(expected = "غير نصي")]
    fn get_memories_panics_on_non_string_like_original() {
        let mut prefs = AiChatPrefs::default();
        prefs.user_memories.push(PrefValue::Integer(1));
        let _ = prefs.get_memories();
    }

    #[test]
    fn user_memory_dict_gates_and_emptiness() {
        let mut prefs = AiChatPrefs::default();
        prefs.set_customizations(&customizations("Abdullah", "", "direct", ""));
        prefs.add_memory("m1");

        prefs.user_customization_enabled = false;
        prefs.user_memory_enabled = false;
        assert_eq!(prefs.get_user_memory_dict(), None);

        prefs.user_customization_enabled = true;
        let dict = prefs.get_user_memory_dict().expect("customization only");
        assert_eq!(dict.len(), 2);
        assert_eq!(
            dict.get("name"),
            Some(&PrefValue::String("Abdullah".to_string()))
        );
        assert!(!dict.contains_key("job"));
        assert!(!dict.contains_key("memories"));

        prefs.user_customization_enabled = false;
        prefs.user_memory_enabled = true;
        let dict = prefs.get_user_memory_dict().expect("memory only");
        assert_eq!(
            dict.get("memories"),
            Some(&PrefValue::List(vec![PrefValue::String("m1".to_string())]))
        );

        prefs.user_customization_enabled = true;
        let dict = prefs.get_user_memory_dict().expect("both");
        assert_eq!(dict.len(), 3);

        // تخصيصات فارغة وذكريات فارغة: قاموس فارغ = لا شيء.
        prefs.set_customizations(&Customizations::default());
        prefs.delete_all_memories();
        assert_eq!(prefs.get_user_memory_dict(), None);
    }

    const NOW: i64 = 1_700_000_000_000_000;

    #[test]
    fn skills_add_get_update_delete() {
        let mut prefs = AiChatPrefs::default();
        assert!(prefs.get_skills().is_empty());
        assert!(prefs.add_skill(
            "id-2",
            "summarize",
            "Summarize: {input}",
            Some("local"),
            NOW
        ));
        assert!(prefs.add_skill("id-1", "translate_ar", "Translate", None, NOW + 1));
        // الترتيب بترتيب المعرّف كما تخزين DictValue المرتب.
        let skills = prefs.get_skills();
        assert_eq!(skills.len(), 2);
        assert_eq!(skills[0].id, "id-1");
        assert_eq!(skills[0].model, None);
        assert_eq!(skills[1].model.as_deref(), Some("local"));
        assert_eq!(skills[1].created_time_micros, NOW);
        assert_eq!(skills[1].last_used_micros, NOW);

        assert!(prefs.update_skill("id-2", "sum-up", "New prompt", None));
        let updated = prefs.get_skill("id-2").expect("updated");
        assert_eq!(updated.shortcut, "sum-up");
        assert_eq!(updated.model, None);
        assert_eq!(updated.created_time_micros, NOW);

        assert!(prefs.update_skill_last_used("id-2", NOW + 60_000_000));
        assert_eq!(
            prefs.get_skill("id-2").expect("used").last_used_micros,
            NOW + 60_000_000
        );
        assert!(!prefs.update_skill_last_used("missing", NOW));

        assert_eq!(prefs.get_skill("missing"), None);
        prefs.delete_skill("missing");
        prefs.delete_skill("id-1");
        assert_eq!(prefs.get_skills().len(), 1);
    }

    #[test]
    fn skills_shortcut_validation_and_duplicates() {
        let mut prefs = AiChatPrefs::default();
        for invalid in ["", "has space", "dot.name", "slash/name", "عربي", "emoji😀"] {
            assert!(
                !prefs.add_skill("x", invalid, "prompt", None, NOW),
                "{invalid}"
            );
        }
        assert!(!prefs.add_skill("x", "ok-name_1", "", None, NOW));
        assert!(prefs.get_skills().is_empty());

        assert!(prefs.add_skill("a", "taken", "p1", None, NOW));
        assert!(!prefs.add_skill("b", "taken", "p2", None, NOW));
        assert!(prefs.add_skill("b", "free", "p2", None, NOW));
        // تحديث لاختصار غيره مرفوض، ولاختصار الذات نفسه مقبول.
        assert!(!prefs.update_skill("b", "taken", "p2", None));
        assert!(!prefs.update_skill("b", "bad name", "p2", None));
        assert!(prefs.update_skill("b", "free", "p2 edited", None));
        assert!(!prefs.update_skill("missing", "other", "p", None));
        assert!(!prefs.update_skill("a", "taken", "", None));
    }

    #[test]
    fn skills_malformed_entries_are_skipped() {
        let mut prefs = AiChatPrefs::default();
        prefs.skills.insert(
            "not-dict".to_string(),
            PrefValue::String("junk".to_string()),
        );
        prefs.skills.insert(
            "no-prompt".to_string(),
            PrefValue::Dict(BTreeMap::from([(
                "shortcut".to_string(),
                PrefValue::String("s".to_string()),
            )])),
        );
        prefs.skills.insert(
            "bad-types".to_string(),
            PrefValue::Dict(BTreeMap::from([
                ("shortcut".to_string(), PrefValue::Integer(1)),
                ("prompt".to_string(), PrefValue::String("p".to_string())),
            ])),
        );
        // وقت غير قابل للتحليل يرجع فارغًا ولا يُسقط المهارة.
        prefs.skills.insert(
            "ok".to_string(),
            PrefValue::Dict(BTreeMap::from([
                ("shortcut".to_string(), PrefValue::String("ok".to_string())),
                ("prompt".to_string(), PrefValue::String("p".to_string())),
                (
                    "created_time".to_string(),
                    PrefValue::String("not-a-time".to_string()),
                ),
            ])),
        );
        let skills = prefs.get_skills();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].id, "ok");
        assert_eq!(skills[0].created_time_micros, 0);
        assert_eq!(prefs.get_skill("not-dict"), None);
        assert_eq!(prefs.get_skill("no-prompt"), None);
        // تحديث مدخل غير قاموسي لا شيء، واختصار المشوّه لا يحجز الاسم
        // إلا إن كان نصيًا (no-prompt يحجز "s" كما الأصل).
        assert!(!prefs.update_skill("not-dict", "new", "p", None));
        assert!(!prefs.add_skill("c", "s", "p", None, NOW));
    }
}
