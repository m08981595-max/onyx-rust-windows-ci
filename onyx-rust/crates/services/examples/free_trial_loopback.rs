//! تجربة خدمات مجانية محلية فقط (TEAM16): لا حساب مزود، لا
//! دفع، لا بيانات حقيقية، لا أسرار، لا نشر. يثبت أن بوابات
//! الشحن المعلنة تعمل قبل أي وجهة منشورة: الافتراضي مغلق،
//! والتفعيل بلا وجهة `NotConfigured`، وبلا موافقة
//! `NeedsConsent`، والوجهة البعيدة المهيأة وحدها
//! `ReadyConfiguredUnverified` (لا تُستدعى هنا أبدًا)،
//! وloopback وحده يصل خادمًا اختباريًا على 127.0.0.1
//! بجسم وهمي ثابت. Leo يبقى معطّلًا بقرار SPEC بند 37-ب
//! (واجهة فقط، بلا ادعاء خدمة)، وVPN محذوف أصلًا (بند 38)
//! فليس في `ServiceId`.
//!
//! التشغيل:
//! `cargo run --offline -p onyx-rust-services --example free_trial_loopback`

use onyx_rust_services::loopback::{LoopbackServer, LoopbackTransport};
use onyx_rust_services::{Gate, Registry, Request, Response, ServiceId, Transport, TransportError};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const SYNTHETIC: &[u8] = b"onyx-free-trial-synthetic-v1";

fn main() {
    // 1) حالة الشحن الافتراضية: كل خدمة مغلقة بلا وجهة.
    let shipped = Registry::new();
    for (id, gate) in shipped.status_table() {
        assert_eq!(gate, Gate::DisabledByDecision, "{}", id.key());
        println!("shipped-default {} {:?}", id.key(), gate);
    }

    // 2) تفعيل بلا وجهة منشورة = NotConfigured صريح، لا نجاح كاذب.
    let mut unconfigured = Registry::new();
    for id in ServiceId::ALL {
        if id == ServiceId::Leo {
            continue; // معطّل بقرار، لا يُفعَّل حتى للتجربة.
        }
        let gate = unconfigured.configure(id, None, true, true).unwrap();
        assert_eq!(gate, Gate::NotConfigured, "{}", id.key());
        println!("enabled-no-endpoint {} {:?}", id.key(), gate);
    }
    assert_eq!(unconfigured.gate(ServiceId::Leo), Gate::DisabledByDecision);
    println!("leo-by-decision assistant {:?}", Gate::DisabledByDecision);

    // 3) وجهة بعيدة صالحة الشكل: تُصنَّف غير متحقق منها ولا
    //    تُستدعى في هذه التجربة (لا شبكة خارجية أصلًا).
    let mut remote = Registry::new();
    let gate = remote
        .configure(
            ServiceId::Sync,
            Some("https://sync.example.invalid"),
            true,
            true,
        )
        .unwrap();
    assert_eq!(gate, Gate::ReadyConfiguredUnverified);
    println!("remote-configured-not-called sync {:?}", gate);

    // 4) loopback حقيقي على مقبس 127.0.0.1 بمنفذ حر، جسم وهمي.
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_in = Arc::clone(&hits);
    let server = LoopbackServer::spawn(move |request: &Request| {
        hits_in.fetch_add(1, Ordering::SeqCst);
        assert_eq!(request.body, SYNTHETIC);
        Response {
            status: 200,
            body: format!("echo:{}", request.service.key()).into_bytes(),
        }
    })
    .expect("loopback bind");
    assert!(server.addr().ip().is_loopback());
    println!("loopback-origin {}", server.origin());

    let mut reg = Registry::new();
    let mut transport = LoopbackTransport::default();

    // بلا موافقة: البوابة تمنع قبل المقبس، والخادم لا يرى شيئًا.
    reg.configure(ServiceId::Sync, Some(&server.origin()), true, false)
        .unwrap();
    assert_eq!(
        reg.call(
            &mut transport,
            ServiceId::Sync,
            "POST",
            "v1/free-trial-probe",
            SYNTHETIC.to_vec()
        ),
        Err(TransportError::Gated(Gate::NeedsConsent))
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    println!("loopback-no-consent sync gated NeedsConsent hits=0");

    // كل خدمة (عدا Leo المعطّل بقرار) تصل loopback بموافقة صريحة.
    let mut probed = 0usize;
    for id in ServiceId::ALL {
        if id == ServiceId::Leo {
            continue;
        }
        let gate = reg
            .configure(id, Some(&server.origin()), true, true)
            .unwrap();
        assert_eq!(gate, Gate::ReadyLocal, "{}", id.key());
        let response = reg
            .call(
                &mut transport,
                id,
                "POST",
                "v1/free-trial-probe",
                SYNTHETIC.to_vec(),
            )
            .unwrap();
        assert_eq!(response.status, 200, "{}", id.key());
        assert_eq!(response.body, format!("echo:{}", id.key()).into_bytes());
        probed += 1;
        println!("loopback-ok {} ReadyLocal status=200", id.key());
    }
    assert_eq!(hits.load(Ordering::SeqCst), probed);

    // النقل المحلي يرفض أي وجهة غير loopback قبل أي مقبس.
    assert_eq!(
        transport.send(&Request {
            service: ServiceId::Sync,
            method: "POST",
            url: "http://192.0.2.1:9000/v1/free-trial-probe".into(),
            body: SYNTHETIC.to_vec(),
        }),
        Err(TransportError::InvalidRequest)
    );
    println!("non-loopback-refused InvalidRequest");

    server.shutdown();
    println!(
        "FREE-TRIAL-LOOPBACK-OK probed={probed} leo=disabled-by-decision vpn=absent external-calls=0"
    );
}
