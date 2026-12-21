//! مستهلك وحدة `account_states` داخل `ProfileAccount`:
//! قرار تفويض طرق المصادقة حسب الحالة المحلية وطابور
//! مستقبِلات التهيئة وسجل الطلبات الجارية. تنفيذ أي
//! تدفق خادمي بوابته خدمتنا؛ لا وجهة هنا.

use onyx_rust_account::account_states::{
    authentication_decision, AccountStateKind, AuthenticationDecision, AuthenticationMethod,
    InFlightRequests, InitializingState,
};

use super::Wave11bGate;

/// نتيجة حدث طريقة مصادقة من واجهة الحساب.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountMethodOutcome {
    pub state: AccountStateKind,
    pub decision: AuthenticationDecision,
    pub gate: Wave11bGate,
}

/// مستهلك وحدة account الجديدة داخل `ProfileAccount`.
#[derive(Debug)]
pub struct Wave11bAccount {
    initializing: InitializingState<String>,
    initialized: bool,
    in_flight: InFlightRequests,
    pub method_decisions: u64,
}

impl Default for Wave11bAccount {
    fn default() -> Self {
        Self::new()
    }
}

impl Wave11bAccount {
    /// يبدأ مهيّأً كما خدمة حساب أكملت تهيئتها؛
    /// `queue_receiver` يعيدها لوضع التهيئة حتى
    /// `finish_initialization`.
    pub fn new() -> Self {
        Self {
            initializing: InitializingState::new(),
            initialized: true,
            in_flight: InFlightRequests::new(),
            method_decisions: 0,
        }
    }

    /// مستقبِل واجهة وصل قبل اكتمال التهيئة: يُركن في
    /// الطابور كما `InitializingState` في الأصل.
    pub fn queue_receiver(&mut self, receiver: &str) -> usize {
        self.initialized = false;
        self.initializing.add_receiver(receiver.to_string());
        self.initializing.pending_count()
    }

    /// اكتمال التهيئة: أخذ المستقبِلات المركونة
    /// لتركيبها عند المضيف.
    pub fn finish_initialization(&mut self) -> Vec<String> {
        self.initialized = true;
        self.initializing.take_receivers()
    }

    /// حدث طريقة مصادقة من الواجهة: قرار تفويضها في
    /// الحالة المحلية الحالية بقرار الوحدة؛ التنفيذ
    /// الخادمي بوابته خدمتنا.
    pub fn on_authentication_method(
        &mut self,
        logged_in_locally: bool,
        method: AuthenticationMethod,
    ) -> AccountMethodOutcome {
        self.method_decisions += 1;
        let state = if !self.initialized {
            AccountStateKind::Initializing
        } else if logged_in_locally {
            AccountStateKind::LoggedIn
        } else {
            AccountStateKind::LoggedOut
        };
        AccountMethodOutcome {
            state,
            decision: authentication_decision(state, method),
            gate: Wave11bGate::NeedsOwnService,
        }
    }

    /// ركن طلب تدفق جارٍ محليًا حتى رده.
    pub fn park_in_flight(&mut self, request_id: u64) -> usize {
        self.in_flight.park(request_id);
        self.in_flight.len()
    }

    /// رد طلب جارٍ: إزالة خانته.
    pub fn complete_in_flight(&mut self, request_id: u64) -> bool {
        self.in_flight.remove(request_id)
    }

    /// تدمير حالة/تدفق: إلغاء طلباته الجارية وإعادة
    /// معرّفاتها للمضيف.
    pub fn cancel_in_flight_on_destroy(&mut self) -> Vec<u64> {
        self.in_flight.cancel_all_on_destroy()
    }
}
