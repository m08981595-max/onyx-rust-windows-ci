// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! الخدمات التابعة لحساب Brave — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات: `components/brave_account/brave_account_dependent_services.h`
//! و`.cc` وواجهات `components/brave_account/mojom/dependent_services.mojom`،
//! باختبار الأصل
//! `brave_account_dependent_services_unittest.cc`
//! منعكسًا بحالاته الست أسفل الملف. سجل محلي بحت:
//! لا وجهة شبكية ولا خدمة Sync ولا غيرها تُشغَّل هنا؛
//! `Service` قيم تعداد mojom كما هي، والتسجيل إعلان
//! محلي أن خدمة تستعمل الحساب.
//!
//! تعليق الأصل: يتتبع أي الخدمات تستعمل Brave Account
//! حاليًا حتى تعرضها واجهة الحساب. الحساب نفسه لا يعرف
//! شيئًا عن الخدمات: كل خدمة تسجل عبر
//! `DependentServiceRegistrar` أثناء استعمالها الحساب،
//! وتمسك `DependentServiceRegistration` طوال ذلك؛
//! إغلاقه يلغي التسجيل. خدمة تعمل بالحساب أو بدونه
//! تسجل عند بدء الاستعمال وتغلق عند التوقف، وغيرها
//! يغلق في `Shutdown()`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `BindInterface` بنسختيه و`KeyedService` و
//!   `mojo::ReceiverSet`/`RemoteSet` عند حد ربط
//!   Chromium/Mojo: لا أنابيب IPC هنا. مقابل
//!   `ReceiverSet<DependentServiceRegistration, Service>`
//!   قائمة تسجيلات بمعرّفات، ومقابل إغلاق الـremote
//!   ومعالج انقطاعه إسقاط [`DependentServiceRegistration`]
//!   أو [`DependentServiceRegistration::close`]، وكلاهما
//!   يلغي ويُعلم المراقبين كما معالج الأصل — حتى لو
//!   بقيت الخدمة مدرجة بتسجيل آخر، كما اختبار الأصل.
//! - `CHECK_DEREF(observers_.Get(observer_id))` عند
//!   إضافة مراقب: المراقب هنا `Arc<Mutex<dyn ...>>` (Send حتى يعيش في حالة المتصفح العامة)
//!   موجود بالبناء فلا فرع إيقاف مخترع (بند 20).
//! - `base::MakeFlatSet` في `GetServices`: مجموعة
//!   مرتبة بلا تكرار؛ مقابلها فرز بقيمة `Service`
//!   العددية وإزالة التكرار، فترتيب الإخراج ترتيب
//!   التعداد كما اختبار الأصل.

use std::sync::{Arc, Mutex, Weak};

use crate::brave_account_mojom::Service;

/// يقابل واجهة `DependentServicesObserver` في
/// `dependent_services.mojom`: تنفذها واجهة الحساب
/// لإبقاء قائمتها محدثة، وتُعلم فورًا عند الإضافة
/// بالخدمات المستعملة للحساب حاليًا وكلما تغيرت
/// المجموعة بعدها.
pub trait DependentServicesObserver: Send {
    /// يقابل `OnDependentServicesChanged(array<Service>)`.
    fn on_dependent_services_changed(&mut self, services: &[Service]);
}

struct Inner {
    registrations: Vec<(u64, Service)>,
    observers: Vec<Arc<Mutex<dyn DependentServicesObserver>>>,
    next_registration_id: u64,
}

impl Inner {
    /// يقابل `GetServices()`: `MakeFlatSet` على سياقات
    /// التسجيلات كلها.
    fn get_services(&self) -> Vec<Service> {
        let mut services: Vec<Service> = self
            .registrations
            .iter()
            .map(|(_, service)| *service)
            .collect();
        services.sort_by_key(|service| *service as i32);
        services.dedup();
        services
    }

    fn observers_snapshot(&self) -> Vec<Arc<Mutex<dyn DependentServicesObserver>>> {
        self.observers.clone()
    }
}

/// يقابل `NotifyObservers()`: إعلام كل مراقب بالمجموعة
/// الحالية نفسها. تُجمع القائمة والمراقبون قبل النداء
/// حتى لا يُمسك قرض السجل أثناء رد المراقب.
fn notify_observers(inner: &Arc<Mutex<Inner>>) {
    let (services, observers) = {
        let borrowed = inner.lock().unwrap();
        (borrowed.get_services(), borrowed.observers_snapshot())
    };
    for observer in observers {
        observer
            .lock()
            .unwrap()
            .on_dependent_services_changed(&services);
    }
}

/// يقابل `BraveAccountDependentServices`. نقاط دخوله
/// العامة في الأصل نسختا `BindInterface` فقط؛ هنا
/// واجهتا mojom نفسهما مباشرة: [`Self::add_observer`]
/// لواجهة الحساب و[`Self::register`] لكود المتصفح،
/// وربط Mojo عند حد الربط (انظر رأس الوحدة).
#[derive(Clone)]
pub struct BraveAccountDependentServices {
    inner: Arc<Mutex<Inner>>,
}

impl Default for BraveAccountDependentServices {
    fn default() -> Self {
        Self::new()
    }
}

impl BraveAccountDependentServices {
    /// يقابل المنشئ: معالج انقطاع التسجيلات في الأصل
    /// هو `NotifyObservers`، ومقابله إسقاط مقبض
    /// التسجيل هنا.
    pub fn new() -> Self {
        BraveAccountDependentServices {
            inner: Arc::new(Mutex::new(Inner {
                registrations: Vec::new(),
                observers: Vec::new(),
                next_registration_id: 0,
            })),
        }
    }

    /// يقابل `DependentServices::AddObserver`: إضافة
    /// المراقب ثم إعلامه فورًا بالخدمات الحالية كما
    /// الأصل.
    pub fn add_observer(&self, observer: Arc<Mutex<dyn DependentServicesObserver>>) {
        let services = {
            let mut inner = self.inner.lock().unwrap();
            inner.observers.push(Arc::clone(&observer));
            inner.get_services()
        };
        observer
            .lock()
            .unwrap()
            .on_dependent_services_changed(&services);
    }

    /// يقابل `DependentServiceRegistrar::Register`:
    /// تسجيل الخدمة وإعلام المراقبين، والمقبض الراجع
    /// يمسكه المسجِّل طوال استعماله الحساب؛ إغلاقه
    /// يلغي التسجيل.
    pub fn register(&self, service: Service) -> DependentServiceRegistration {
        let id = {
            let mut inner = self.inner.lock().unwrap();
            let id = inner.next_registration_id;
            inner.next_registration_id += 1;
            inner.registrations.push((id, service));
            id
        };
        notify_observers(&self.inner);
        DependentServiceRegistration {
            inner: Arc::downgrade(&self.inner),
            id,
            service,
        }
    }

    /// يقابل `GetServices()` الخاص في الأصل؛ معروض هنا
    /// لأن واجهة الحساب في هذا الكريت تقرأ القائمة
    /// مباشرة بلا أنبوب Mojo، وقيمته هي نفسها ما يصل
    /// المراقبين.
    pub fn get_services(&self) -> Vec<Service> {
        self.inner.lock().unwrap().get_services()
    }
}

/// يقابل `DependentServiceRegistration`: يمسكه خدمة
/// تابعة طوال استعمالها الحساب، وإغلاقه (إسقاطه هنا)
/// يلغي تسجيلها ويُعلم المراقبين كما معالج انقطاع
/// الأصل.
pub struct DependentServiceRegistration {
    inner: Weak<Mutex<Inner>>,
    id: u64,
    service: Service,
}

impl DependentServiceRegistration {
    /// الخدمة المسجلة بهذا المقبض.
    pub fn service(&self) -> Service {
        self.service
    }

    /// إغلاق التسجيل صراحة كما إغلاق remote الأصل.
    pub fn close(self) {}
}

impl Drop for DependentServiceRegistration {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            inner
                .lock()
                .unwrap()
                .registrations
                .retain(|(id, _)| *id != self.id);
            notify_observers(&inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// مراقب مسجل يقابل `MockBraveAccountDependentServicesObserver`.
    #[derive(Default)]
    struct RecordingObserver {
        calls: Vec<Vec<Service>>,
    }

    impl DependentServicesObserver for RecordingObserver {
        fn on_dependent_services_changed(&mut self, services: &[Service]) {
            self.calls.push(services.to_vec());
        }
    }

    fn recording() -> Arc<Mutex<RecordingObserver>> {
        Arc::new(Mutex::new(RecordingObserver::default()))
    }

    /// يعكس حالات
    /// `BraveAccountDependentServicesNewObserverTest`
    /// الأربع: مراقب جديد يُعلم بالمسجل حاليًا مرتبًا
    /// وبلا تكرار.
    #[test]
    fn new_observer_notified_of_registered_services() {
        for (registered, expected) in [
            (vec![], vec![]),
            (vec![Service::KEmailAliases], vec![Service::KEmailAliases]),
            (
                vec![Service::KSync, Service::KEmailAliases],
                vec![Service::KEmailAliases, Service::KSync],
            ),
            (
                vec![Service::KEmailAliases, Service::KEmailAliases],
                vec![Service::KEmailAliases],
            ),
        ] {
            let dependent_services = BraveAccountDependentServices::new();
            let _registrations: Vec<_> = registered
                .iter()
                .map(|service| dependent_services.register(*service))
                .collect();
            let observer = recording();
            dependent_services.add_observer(observer.clone());
            assert_eq!(observer.lock().unwrap().calls, vec![expected]);
        }
    }

    /// يعكس `NotifiesObserverOfChanges`: تسجيلان ثم
    /// إغلاق الأول، والإعلامات بالتسلسل كما الأصل.
    #[test]
    fn notifies_observer_of_changes() {
        let dependent_services = BraveAccountDependentServices::new();
        let observer = recording();
        dependent_services.add_observer(observer.clone());
        let email_aliases_registration = dependent_services.register(Service::KEmailAliases);
        let _sync_registration = dependent_services.register(Service::KSync);
        drop(email_aliases_registration);
        assert_eq!(
            observer.lock().unwrap().calls,
            vec![
                vec![],
                vec![Service::KEmailAliases],
                vec![Service::KEmailAliases, Service::KSync],
                vec![Service::KSync],
            ]
        );
    }

    /// يعكس `ListsServiceOnceWhileAnyOfItsRegistrationsIsOpen`:
    /// خدمة واحدة بتسجيلين تدرج مرة، وكل إغلاق يُعلم
    /// حتى لو لم تتغير المجموعة.
    #[test]
    fn lists_service_once_while_any_registration_open() {
        let dependent_services = BraveAccountDependentServices::new();
        let observer = recording();
        dependent_services.add_observer(observer.clone());
        let registration1 = dependent_services.register(Service::KEmailAliases);
        let registration2 = dependent_services.register(Service::KEmailAliases);
        drop(registration1);
        drop(registration2);
        assert_eq!(
            observer.lock().unwrap().calls,
            vec![
                vec![],
                vec![Service::KEmailAliases],
                vec![Service::KEmailAliases],
                vec![Service::KEmailAliases],
                vec![],
            ]
        );
        assert!(dependent_services.get_services().is_empty());
    }
}
