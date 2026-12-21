// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! تحديث حالات الناشرين المنتهية — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/engine/publisher/publisher_status_helper.h`
//! - `components/brave_rewards/core/engine/publisher/publisher_status_helper.cc`
//!
//! قرار محلي بحت: أيّ الحالات منتهية وتحتاج تحديثًا
//! وترتيب معالجتها؛ جلب معلومات الناشر من قاعدة/
//! خادم حدّ مضيف بوابته خدمتنا الخاصة، لا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - سلسلة callbacks غير المتزامنة في الأصل
//!   (`CreatorPrefixStoreContains` ثم
//!   `GetServerPublisherInfo` لكل منتهٍ) حدود مضيف
//!   متزامنة هنا بنفس الترتيب والقرارات: بحث بادئة
//!   أولًا، وغيابها يتخطى للمنتهي التالي، وحضورها
//!   يقرأ الحالة ويحدّث الخريطة.
//! - `ShouldFetchServerPublisherInfo` قرار ناشر
//!   المحرك حدّ مضيف بحقليه المستعملين
//!   (status/updated_at).
//! - خريطة الأصل `std::map` مرتبة بالمفتاح وتكرار
//!   المعرّف آخر قيمة تفوز؛ محفوظ بـ`BTreeMap`،
//!   والتحديث الراجع يكتب status فقط في القائمة.

use std::collections::BTreeMap;

use crate::database_util::PublisherStatus;

/// إسقاط `mojom::PublisherInfo` المستعمل هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublisherInfo {
    pub id: String,
    pub status: PublisherStatus,
    pub status_updated_at: u64,
}

#[derive(Debug, Clone, Copy)]
struct PublisherStatusData {
    status: PublisherStatus,
    updated_at: u64,
}

type PublisherStatusMap = BTreeMap<String, PublisherStatusData>;

/// حدّ مضيف المحرك.
pub trait PublisherStatusBoundary {
    /// يقابل `publisher()->ShouldFetchServerPublisherInfo`.
    fn should_fetch_server_publisher_info(&self, status: PublisherStatus, updated_at: u64) -> bool;
    /// يقابل `client()->CreatorPrefixStoreContains`.
    fn creator_prefix_store_contains(&mut self, publisher_key: &str) -> bool;
    /// يقابل `publisher()->GetServerPublisherInfo`
    /// بحقل status المستعمل.
    fn get_server_publisher_status(&mut self, publisher_key: &str) -> PublisherStatus;
}

// Refreshes the publisher status for each entry in the specified list
// (تعليق الأصل حرفيًا)
/// يقابل `RefreshPublisherStatus`.
pub fn refresh_publisher_status<B: PublisherStatusBoundary>(
    boundary: &mut B,
    mut info_list: Vec<PublisherInfo>,
) -> Vec<PublisherInfo> {
    let mut map = PublisherStatusMap::new();
    for info in &info_list {
        map.insert(
            info.id.clone(),
            PublisherStatusData {
                status: info.status,
                updated_at: info.status_updated_at,
            },
        );
    }

    let map = refresh_publisher_status_map(boundary, map);

    for info in &mut info_list {
        info.status = map[&info.id].status;
    }
    info_list
}

fn refresh_publisher_status_map<B: PublisherStatusBoundary>(
    boundary: &mut B,
    mut map: PublisherStatusMap,
) -> PublisherStatusMap {
    // RefreshNext: Find the first map element that has an expired status,
    // process it, and continue looking for expired entries.
    let keys: Vec<String> = map.keys().cloned().collect();
    for key in keys {
        let data = map[&key];
        if !boundary.should_fetch_server_publisher_info(data.status, data.updated_at) {
            continue;
        }
        // Look for publisher key in hash index. If the publisher key does
        // not exist in the hash index look for next expired entry.
        if !boundary.creator_prefix_store_contains(&key) {
            continue;
        }
        // Fetch current publisher info. Update status map and continue
        // looking for expired entries.
        let status = boundary.get_server_publisher_status(&key);
        if let Some(entry) = map.get_mut(&key) {
            entry.status = status;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeBoundary {
        expired_before: u64,
        in_prefix_store: Vec<String>,
        server_status: PublisherStatus,
        fetched: Vec<String>,
    }

    impl PublisherStatusBoundary for FakeBoundary {
        fn should_fetch_server_publisher_info(
            &self,
            _status: PublisherStatus,
            updated_at: u64,
        ) -> bool {
            updated_at < self.expired_before
        }
        fn creator_prefix_store_contains(&mut self, publisher_key: &str) -> bool {
            self.in_prefix_store.iter().any(|key| key == publisher_key)
        }
        fn get_server_publisher_status(&mut self, publisher_key: &str) -> PublisherStatus {
            self.fetched.push(publisher_key.to_string());
            self.server_status
        }
    }

    fn info(id: &str, updated_at: u64) -> PublisherInfo {
        PublisherInfo {
            id: id.to_string(),
            status: PublisherStatus::NotVerified,
            status_updated_at: updated_at,
        }
    }

    #[test]
    fn refreshes_only_expired_in_prefix_store() {
        let mut boundary = FakeBoundary {
            expired_before: 100,
            in_prefix_store: vec!["b.example".to_string()],
            server_status: PublisherStatus::Web3Enabled,
            fetched: Vec::new(),
        };
        let list = vec![
            info("a.example", 50),  // منتهٍ لكن خارج فهرس البادئات
            info("b.example", 50),  // منتهٍ وداخله: يُحدَّث
            info("c.example", 150), // غير منتهٍ
        ];
        let refreshed = refresh_publisher_status(&mut boundary, list);
        assert_eq!(refreshed[0].status, PublisherStatus::NotVerified);
        assert_eq!(refreshed[1].status, PublisherStatus::Web3Enabled);
        assert_eq!(refreshed[2].status, PublisherStatus::NotVerified);
        assert_eq!(boundary.fetched, vec!["b.example".to_string()]);
        // status_updated_at لا يُمس كما الأصل.
        assert_eq!(refreshed[1].status_updated_at, 50);
    }

    #[test]
    fn duplicate_ids_last_wins_and_all_updated() {
        let mut boundary = FakeBoundary {
            expired_before: 100,
            in_prefix_store: vec!["dup.example".to_string()],
            server_status: PublisherStatus::UpholdVerified,
            fetched: Vec::new(),
        };
        // آخر قيمة updated_at=150 غير منتهية فلا جلب.
        let list = vec![info("dup.example", 50), info("dup.example", 150)];
        let refreshed = refresh_publisher_status(&mut boundary, list);
        assert!(boundary.fetched.is_empty());
        assert_eq!(refreshed[0].status, PublisherStatus::NotVerified);
    }
}
