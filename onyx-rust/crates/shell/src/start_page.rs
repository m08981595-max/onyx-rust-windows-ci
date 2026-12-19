//! صفحة البداية (تبويب جديد) — نسخة أخوها من الصورة
//! المعتمدة (TEAM18): خلفية جبلية غروب مولَّدة بالكود
//! (SVG طبقي، لا أصل مصوَّر منسوخ)، ساعة/تحية، بحث،
//! اختصارات YouTube/GitHub/Wikipedia/X + إضافة، إحصاء
//! سفلي، شرائح تخصيص/ساعة/اختصارات/حجب/خلفية تالية،
//! Talk، وشعار ONYX RUST. الهوية كلها لنا: لا اسم
//! متصفح/محرك آخر في الواجهة، وأيقونة التبويب هي
//! علامتنا المعتمدة (assets/onyx-rust-icon-32.png
//! مضمَّنة data URI). القياسات/الألوان مقاسة من الصورة
//! المعتمدة 1344×756 (سطح NTP ‏1344×666 بعد شريط
//! المتصفح) — التفاصيل في docs/TEAM18-MIRROR-NTP-AR.md.
//! القيم الوظيفية (ساعة/إحصاء) يمدها المستدعي؛ بلا
//! ساعة لا تُخترع ساعة وهمية بل يختفي widget الساعة.

use crate::theme;

/// اختصار في صفحة البداية وشريط الإشارات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub title: &'static str,
    pub url: &'static str,
}

/// اختصارات افتراضية عامة؛ التخصيص والتزامن لاحقًا.
pub const DEFAULT_SHORTCUTS: [Shortcut; 6] = [
    Shortcut {
        title: "Search",
        url: "onyx://search",
    },
    Shortcut {
        title: "YouTube",
        url: "https://www.youtube.com",
    },
    Shortcut {
        title: "Wikipedia",
        url: "https://ar.wikipedia.org",
    },
    Shortcut {
        title: "GitHub",
        url: "https://github.com",
    },
    Shortcut {
        title: "Settings",
        url: "onyx://settings",
    },
    Shortcut {
        title: "Bookmarks",
        url: "onyx://bookmarks",
    },
];

/// اختصارات NTP كما في الصورة المعتمدة (RTL: الأول
/// عند بداية الاتجاه/اليمين): YouTube ثم GitHub ثم
/// Wikipedia ثم X، وبلاطة «إضافة اختصار» تُلحق أخيرًا.
/// حروف فقط بلا شعارات شركات (لا أصول محمية).
pub const NTP_SHORTCUTS: [Shortcut; 4] = [
    Shortcut {
        title: "YouTube",
        url: "https://www.youtube.com",
    },
    Shortcut {
        title: "GitHub",
        url: "https://github.com",
    },
    Shortcut {
        title: "Wikipedia",
        url: "https://ar.wikipedia.org",
    },
    Shortcut {
        title: "X",
        url: "https://x.com",
    },
];

/// أيقونة التبويب: علامتنا المعتمدة 32px مضمَّنة
/// (المصدر assets/onyx-rust-icon-32.png).
pub(crate) const FAVICON_PNG_B64: &str = concat!(
    "iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAABmJLR0QA/wD/AP+gvaeTAAAIb0lEQVRYhcWXa5BcRRXHf6fv",
    "nefOTnY3S4I7wWTXgmAIUZJQ4Y0iKEQFTfEoEgELsajCKhMQglEIscoSfERBKIEPPERNEBYIL7UCpqSggABJoaiU2Wx2E0LI",
    "kmSzr8nu3L7dxw93ZjYbQr7SVT13Zu7t8z/9P/8+51z4hIcc7s8ZM475Si4MF6dT4ZxUYCY3FvImlQ5FvdYWSfIB3scpUS8I",
    "qPMmNKKZTNoNV3xcHhqzkfq+KI5fq/j4vq6u7e8e0YHp06e3G+URp/4MUFRBVZPpk2ttVQCERsBVyAUe1GMC5dRjPc155em3",
    "G3GpLCCoAIj1qvf09vYuB+KPONDe3j7HW/eCVz/Fe193ynmPOocCXhWDEhghZSAlSgpLFkch4zm5Q7nmmojv3NLEh2MGn8qB",
    "CgqIJFASmBd7enq+BlQATBWn4GK3zjo7xcYxzvtkOod3jth7rHN470AV9TF4S54IoxGNQcxZx3qWr6rwyksBI9binMNZi41j",
    "Yuew1e9RJTq31Fa6v7ZBA9B2dNtyF8ft1sZ47+szdg7nPV4V9R5RD94SeEvoKmSxtKaVM2cq3/txxOBuYd0LAZVKTKxKZC3W",
    "RlhriZ0jjuPavKq9/ZgvA4SAOB9fLWJwziU0CaiC976uAVFFxWPwmFApGM+kDJxzgufqmxwtU5U//y5g/wGPaFAPm4oBARWZ",
    "IDhb0VuA9WFzc/MJKCXnE7qrMhsHT35gUNKBJ5dS8iE0pJRTj1euWe44qqRsecXw1tuQTkEaRa3HAw4FUYLAJLYERMG5+PRC",
    "oTAlFJFpSqJ2X1N59TeQUA8YUQIFBfKBcsYs5bqbE/BKGZ57AvojCAMltIoRh/iEyWQbCgiJFgXjnMlms7NCHAUv43Efd8DX",
    "j2GVExQlY+CLn1OuX+E4uk3BQf8HwpwFMGeBxyNs3QarnzaUoxgvIR7Bq46fBBGMEZy1DWGyycM5oPWrVKlMpWDhfOWGFY5i",
    "szJaBhw0T1bOOE/Bw86dhrvXCqMWYgTvPAoYY+q2RYQgCKiJ8KAbUCxOoqOjo+5Ab28v+/v7KU07hpZ8mg1vd7NxSUBjY4G2",
    "T5WolIdpbWliZ9e7HPDCsDSQLx2P2dfN5zs+Q/e2HgYGBzHGMHv2bHbt2sXevXtr9pWmQtOi5qZmnVScpKefdrru27NXn3zy",
    "SV27Zq12Pt6pez7co+d96Vy97757NYoqeuOypTopn9KLv75Q3/3vv3XurA7d9f57uvTab+uUYlY3vLhen3/uGS025PXnP79D",
    "u7q2aPuMGfrQQw/q5s2btNRW0nwur02TmrSYz18wgYH58+ax8Y3XWbJ4SZ3+hx96kFNOWYCLYl5Yv56ly5bhFLq6thBVIrb2",
    "7GTJZZfyyJ/WcPzsk8jlclx26WXY2HHbylVk0mk2bnyd7T29LLzgqwwODta1ABDGQKp61mNnQf2E+Ht1STbzls2bNvGDG2+i",
    "87G1dG/txsYR1ikb33iLX/9qNStXrWTu3JMZGi6jIqTCgNbJLbzzzj+ZctRRFAoFBgYGJmgsUUbVoZdffoWOjhmsW9fJo2v/",
    "wFNPPc78eXPZsGEDziWpeVv3Ns5feCHNLc3EkcWpECNs7enlQLnM+7s+qIKH3HP3nbS0tLDom5fw+0f+yOOPraFUajuYdKRQ",
    "aFoUhjzhncdaizGG1tbJZDIZoihiz959xNaSzWZx3hNVKohAGATkczmGR0ZQIAhC8vkcQ8MjCBAEiVBHRsr1DFssNlKpRERR",
    "RCqdhtguTBgYzz845+jr+5AdO95j9+4+XByzYMECLl98OT9ZdRuBEW5YtpR8Lst1111LLpvmqiu/xZVXLGb+3HkIcPbZZ3HX",
    "nauZedzMOjjA0NAwlUplAgNhDV+BxgxMbVCmFJVMHnwa3tyS5xsXXUip1MYDDz5AOlBOPPEELjj3Cwz37yUXeBrSIcfOnIUA",
    "/3gJisUizzz7PG+8+SbHTVemFRUdgw8GhF1DwlB0SAiCgCe898TWHpT5xpMGeBqyWUqtjVx80m6mNithKkQ1xgFiDN4YEMu9",
    "nSl2lPOMjo19xNZBRklXQxDWQESk3mvpITUhRBE3yg8vGuGihQ41oKEjTEOmAKQc3sCzjxr2DCtjlVE+BrpaESaEQBNYkeqt",
    "8ZytqgSimGr/d//TwsPPhYyV4bPT4I47YzJZ0AD+3mm4+TcBY06RasU71InDORWGoXgjgq/RXe0FVBUjQlhdZlTp7ktasWIG",
    "LrnEMenoxMirfzH86JcBB6LkXBvxeB3P/YdnQ3EiGoZh2K9eERLPq4QkXKgiJlFqCggFUgHM+zTMPyfZ4mt/M9z0U8MBB2IA",
    "X2PySODJDe+DfmOt/RcQJYsEJKnZ9ZKZVFwwEASQT8OSKxzFJmXzBsOK2w0jkRB7SLaRNK96JPCkQ/BB4HvM4ODgfkT+OvGB",
    "mgao1nKoOLBe6ZisnHSa5z+vGm77mWHfqDAaw6iDyIGrtj0fD57YFZGNIyMjewxAGAa3GiE+uEhUacCrVPtCSInw3as8vf8z",
    "fP/WgO0DhshCRcF6iBViX2XsCKPK7i+qxEJfX987CiuMkQmNQ80PxGCMcOI0Q3u7cv3KgB37oexgTAWrYFWIVXAIqod94aqH",
    "1Zigc2BgYB0kLzgAjI6OvprL5QLg7NrDqokwjShpA4tOU367JmT7PiWKIa6+dDhvcCQOeP9R+mt5JnHArD9woHw5YJNgHTKa",
    "mpou9N7fhTIDTdrwFJ7QeAoBqIFAwQRKxiSCjRWiWKgoRHESDuvBUQ1hcqwGROT2crm8moOidHiuIGhtLp6fNnpm6ONS2igp",
    "48NAKeQymi8YNdMKyNRMsr7fYvtGTWXQEg1HRBUljpzxkUMjld0VF2waHBl5Hhj5GLxPbvwfgcKoSeAN7GAAAAAASUVORK5C",
    "YII="
);

/// ظهور widgets صفحة البداية (تخصيص: ساعة/اختصارات/
/// إحصاء/تخصيص تُطفأ وتُشعل؛ Talk بقرار
/// `brave.new_tab_page.show_together` عند المستدعي).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtpWidgets {
    pub clock: bool,
    pub shortcuts: bool,
    pub stats: bool,
    pub customize: bool,
    pub talk: bool,
}

impl Default for NtpWidgets {
    fn default() -> Self {
        Self {
            clock: true,
            shortcuts: true,
            stats: true,
            customize: true,
            talk: true,
        }
    }
}

/// بيانات عرض NTP يمدها المضيف/الهيكل بقيم حقيقية.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NtpView<'a> {
    /// مثل `05:16`؛ فارغة = لا widget ساعة (لا وهم).
    pub clock: &'a str,
    /// `ص` أو `م`.
    pub period: &'a str,
    pub greeting: &'a str,
    /// (إعلان/متعقّب محجوب، في هذه الجلسة، ثوانٍ موفرة)
    pub stats: (u64, u64, u64),
    pub widgets: NtpWidgets,
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// خلفية جبلية غروب مولَّدة بالكود (SVG طبقي مكافئ
/// للصورة المعتمدة، لا نسخ لأصلها): سماء متدرجة، توهج
/// أفق، قمم ضبابية بعيدة، سلسلة يمين صخرية بلمسات
/// ثلج، وتلال أمامية داكنة. ألوان مقاسة من الصورة:
/// سماء عليا #23242c، توهج #e8a558/#c49665، أمامي
/// يقارب #171310.
pub(crate) const BACKGROUND_SVG: &str = r##"<svg class="bg" viewBox="0 0 1344 756" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
<defs>
<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="#1d1e26"/><stop offset=".30" stop-color="#3c302c"/>
<stop offset=".52" stop-color="#a06a3c"/><stop offset=".62" stop-color="#e8a558"/>
<stop offset=".72" stop-color="#8a5c38"/><stop offset="1" stop-color="#2a2019"/>
</linearGradient>
<radialGradient id="glow" cx=".20" cy=".52" r=".42">
<stop offset="0" stop-color="#ffd9a0" stop-opacity=".75"/>
<stop offset=".45" stop-color="#e8a558" stop-opacity=".4"/>
<stop offset="1" stop-color="#e8a558" stop-opacity="0"/>
</radialGradient>
<linearGradient id="haze" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="#f2c184" stop-opacity="0"/>
<stop offset=".55" stop-color="#f2c184" stop-opacity=".30"/>
<stop offset="1" stop-color="#f2c184" stop-opacity="0"/>
</linearGradient>
<filter id="grain"><feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/></filter>
</defs>
<rect width="1344" height="756" fill="url(#sky)"/>
<g fill="#ffffff"><circle cx="180" cy="60" r="1.3" opacity=".5"/><circle cx="420" cy="38" r="1" opacity=".4"/><circle cx="760" cy="52" r="1.2" opacity=".45"/><circle cx="1030" cy="34" r="1" opacity=".4"/><circle cx="1240" cy="74" r="1.3" opacity=".5"/><circle cx="590" cy="86" r=".9" opacity=".35"/><circle cx="910" cy="96" r=".9" opacity=".3"/></g>
<rect width="1344" height="756" fill="url(#glow)"/>
<path fill="#a67c52" opacity="0.5" d="M0 396 L18 398 L36 415 L54 414 L72 414 L90 418 L108 405 L126 406 L144 411 L162 423 L180 406 L198 399 L216 382 L234 395 L252 402 L270 384 L288 403 L306 422 L324 428 L342 430 L360 416 L378 397 L396 398 L414 380 L432 368 L450 358 L468 354 L486 354 L504 354 L522 368 L540 368 L558 374 L576 374 L594 381 L612 379 L630 370 L648 390 L666 410 L684 423 L702 430 L720 423 L738 412 L756 403 L774 386 L792 397 L810 393 L828 407 L846 402 L864 420 L882 430 L900 410 L918 398 L936 415 L954 414 L972 430 L990 426 L1008 409 L1026 414 L1044 425 L1062 416 L1080 399 L1098 393 L1116 411 L1134 422 L1152 406 L1170 396 L1188 380 L1206 363 L1224 374 L1242 362 L1260 364 L1278 362 L1296 354 L1314 363 L1332 354 L1344 360 L1344 756 L0 756 Z"/><path fill="#8a6242" opacity="0.11" d="M0 396 L18 398 L9 456 Z"/><path fill="#8a6242" opacity="0.17" d="M18 398 L36 415 L27 461 Z"/><path fill="#8a6242" opacity="0.13" d="M36 415 L54 414 L45 478 Z"/><path fill="#8a6242" opacity="0.25" d="M54 414 L72 414 L63 478 Z"/><path fill="#c99a68" opacity="0.16" d="M72 414 L90 418 L81 477 Z"/><path fill="#8a6242" opacity="0.25" d="M90 418 L108 405 L99 458 Z"/><path fill="#8a6242" opacity="0.28" d="M108 405 L126 406 L117 463 Z"/><path fill="#c99a68" opacity="0.20" d="M126 406 L144 411 L135 476 Z"/><path fill="#c99a68" opacity="0.27" d="M144 411 L162 423 L153 475 Z"/><path fill="#8a6242" opacity="0.27" d="M162 423 L180 406 L171 464 Z"/><path fill="#8a6242" opacity="0.26" d="M180 406 L198 399 L189 455 Z"/><path fill="#8a6242" opacity="0.23" d="M198 399 L216 382 L207 442 Z"/><path fill="#c99a68" opacity="0.17" d="M216 382 L234 395 L225 435 Z"/><path fill="#8a6242" opacity="0.13" d="M234 395 L252 402 L243 453 Z"/><path fill="#8a6242" opacity="0.18" d="M252 402 L270 384 L261 469 Z"/><path fill="#c99a68" opacity="0.17" d="M270 384 L288 403 L279 449 Z"/><path fill="#c99a68" opacity="0.17" d="M288 403 L306 422 L297 465 Z"/><path fill="#c99a68" opacity="0.15" d="M306 422 L324 428 L315 465 Z"/><path fill="#c99a68" opacity="0.15" d="M324 428 L342 430 L333 481 Z"/><path fill="#8a6242" opacity="0.18" d="M342 430 L360 416 L351 467 Z"/><path fill="#c99a68" opacity="0.14" d="M360 416 L378 397 L369 455 Z"/><path fill="#c99a68" opacity="0.12" d="M378 397 L396 398 L387 452 Z"/><path fill="#8a6242" opacity="0.23" d="M396 398 L414 380 L405 464 Z"/><path fill="#8a6242" opacity="0.13" d="M414 380 L432 368 L423 443 Z"/><path fill="#c99a68" opacity="0.24" d="M432 368 L450 358 L441 431 Z"/><path fill="#c99a68" opacity="0.24" d="M450 358 L468 354 L459 399 Z"/><path fill="#c99a68" opacity="0.15" d="M468 354 L486 354 L477 394 Z"/><path fill="#8a6242" opacity="0.16" d="M486 354 L504 354 L495 391 Z"/><path fill="#c99a68" opacity="0.14" d="M504 354 L522 368 L513 438 Z"/><path fill="#8a6242" opacity="0.27" d="M522 368 L540 368 L531 423 Z"/><path fill="#8a6242" opacity="0.19" d="M540 368 L558 374 L549 417 Z"/><path fill="#8a6242" opacity="0.19" d="M558 374 L576 374 L567 420 Z"/><path fill="#c99a68" opacity="0.13" d="M576 374 L594 381 L585 426 Z"/><path fill="#c99a68" opacity="0.27" d="M594 381 L612 379 L603 436 Z"/><path fill="#c99a68" opacity="0.16" d="M612 379 L630 370 L621 429 Z"/><path fill="#8a6242" opacity="0.12" d="M630 370 L648 390 L639 443 Z"/><path fill="#8a6242" opacity="0.20" d="M648 390 L666 410 L657 479 Z"/><path fill="#8a6242" opacity="0.25" d="M666 410 L684 423 L675 491 Z"/><path fill="#c99a68" opacity="0.23" d="M684 423 L702 430 L693 469 Z"/><path fill="#c99a68" opacity="0.22" d="M702 430 L720 423 L711 483 Z"/><path fill="#8a6242" opacity="0.21" d="M720 423 L738 412 L729 459 Z"/><path fill="#8a6242" opacity="0.23" d="M738 412 L756 403 L747 480 Z"/><path fill="#c99a68" opacity="0.23" d="M756 403 L774 386 L765 440 Z"/><path fill="#8a6242" opacity="0.13" d="M774 386 L792 397 L783 451 Z"/><path fill="#8a6242" opacity="0.25" d="M792 397 L810 393 L801 452 Z"/><path fill="#c99a68" opacity="0.21" d="M810 393 L828 407 L819 457 Z"/><path fill="#c99a68" opacity="0.23" d="M828 407 L846 402 L837 467 Z"/><path fill="#c99a68" opacity="0.26" d="M846 402 L864 420 L855 459 Z"/><path fill="#8a6242" opacity="0.20" d="M864 420 L882 430 L873 496 Z"/><path fill="#c99a68" opacity="0.11" d="M882 430 L900 410 L891 488 Z"/><path fill="#8a6242" opacity="0.22" d="M900 410 L918 398 L909 462 Z"/><path fill="#8a6242" opacity="0.18" d="M918 398 L936 415 L927 472 Z"/><path fill="#c99a68" opacity="0.19" d="M936 415 L954 414 L945 473 Z"/><path fill="#c99a68" opacity="0.11" d="M954 414 L972 430 L963 498 Z"/><path fill="#c99a68" opacity="0.28" d="M972 430 L990 426 L981 488 Z"/><path fill="#c99a68" opacity="0.19" d="M990 426 L1008 409 L999 478 Z"/><path fill="#8a6242" opacity="0.16" d="M1008 409 L1026 414 L1017 473 Z"/><path fill="#c99a68" opacity="0.10" d="M1026 414 L1044 425 L1035 460 Z"/><path fill="#8a6242" opacity="0.18" d="M1044 425 L1062 416 L1053 480 Z"/><path fill="#8a6242" opacity="0.18" d="M1062 416 L1080 399 L1071 456 Z"/><path fill="#8a6242" opacity="0.23" d="M1080 399 L1098 393 L1089 468 Z"/><path fill="#8a6242" opacity="0.15" d="M1098 393 L1116 411 L1107 450 Z"/><path fill="#c99a68" opacity="0.22" d="M1116 411 L1134 422 L1125 463 Z"/><path fill="#c99a68" opacity="0.27" d="M1134 422 L1152 406 L1143 462 Z"/><path fill="#8a6242" opacity="0.24" d="M1152 406 L1170 396 L1161 450 Z"/><path fill="#8a6242" opacity="0.21" d="M1170 396 L1188 380 L1179 461 Z"/><path fill="#c99a68" opacity="0.14" d="M1188 380 L1206 363 L1197 439 Z"/><path fill="#8a6242" opacity="0.26" d="M1206 363 L1224 374 L1215 414 Z"/><path fill="#8a6242" opacity="0.13" d="M1224 374 L1242 362 L1233 409 Z"/><path fill="#c99a68" opacity="0.11" d="M1242 362 L1260 364 L1251 412 Z"/><path fill="#8a6242" opacity="0.24" d="M1260 364 L1278 362 L1269 420 Z"/><path fill="#c99a68" opacity="0.13" d="M1278 362 L1296 354 L1287 406 Z"/><path fill="#c99a68" opacity="0.16" d="M1296 354 L1314 363 L1305 418 Z"/><path fill="#8a6242" opacity="0.28" d="M1314 363 L1332 354 L1323 429 Z"/><path fill="#c99a68" opacity="0.22" d="M1332 354 L1344 360 L1338 401 Z"/><path fill="#7d5a3c" opacity="0.72" d="M0 460 L18 480 L36 480 L54 458 L72 463 L90 459 L108 460 L126 441 L144 425 L162 422 L180 408 L198 405 L216 381 L234 381 L252 392 L270 388 L288 388 L306 400 L324 393 L342 381 L360 396 L378 400 L396 408 L414 415 L432 439 L450 432 L468 446 L486 439 L504 442 L522 451 L540 441 L558 420 L576 418 L594 430 L612 434 L630 432 L648 439 L666 422 L684 406 L702 397 L720 413 L738 397 L756 381 L774 381 L792 381 L810 381 L828 385 L846 401 L864 392 L882 386 L900 381 L918 381 L936 395 L954 398 L972 385 L990 381 L1008 396 L1026 406 L1044 423 L1062 410 L1080 412 L1098 434 L1116 439 L1134 462 L1152 445 L1170 469 L1188 446 L1206 442 L1224 417 L1242 433 L1260 443 L1278 468 L1296 480 L1314 480 L1332 480 L1344 480 L1344 756 L0 756 Z"/><path fill="#5f4230" opacity="0.19" d="M0 460 L18 480 L9 556 Z"/><path fill="#5f4230" opacity="0.16" d="M18 480 L36 480 L27 533 Z"/><path fill="#5f4230" opacity="0.16" d="M36 480 L54 458 L45 566 Z"/><path fill="#5f4230" opacity="0.17" d="M54 458 L72 463 L63 531 Z"/><path fill="#a67c52" opacity="0.27" d="M72 463 L90 459 L81 525 Z"/><path fill="#5f4230" opacity="0.18" d="M90 459 L108 460 L99 539 Z"/><path fill="#a67c52" opacity="0.13" d="M108 460 L126 441 L117 511 Z"/><path fill="#a67c52" opacity="0.12" d="M126 441 L144 425 L135 529 Z"/><path fill="#5f4230" opacity="0.26" d="M144 425 L162 422 L153 486 Z"/><path fill="#5f4230" opacity="0.18" d="M162 422 L180 408 L171 491 Z"/><path fill="#a67c52" opacity="0.18" d="M180 408 L198 405 L189 486 Z"/><path fill="#5f4230" opacity="0.26" d="M198 405 L216 381 L207 457 Z"/><path fill="#5f4230" opacity="0.25" d="M216 381 L234 381 L225 445 Z"/><path fill="#5f4230" opacity="0.13" d="M234 381 L252 392 L243 466 Z"/><path fill="#a67c52" opacity="0.26" d="M252 392 L270 388 L261 477 Z"/><path fill="#a67c52" opacity="0.17" d="M270 388 L288 388 L279 447 Z"/><path fill="#5f4230" opacity="0.14" d="M288 388 L306 400 L297 484 Z"/><path fill="#a67c52" opacity="0.19" d="M306 400 L324 393 L315 470 Z"/><path fill="#5f4230" opacity="0.24" d="M324 393 L342 381 L333 461 Z"/><path fill="#5f4230" opacity="0.24" d="M342 381 L360 396 L351 458 Z"/><path fill="#a67c52" opacity="0.12" d="M360 396 L378 400 L369 478 Z"/><path fill="#5f4230" opacity="0.17" d="M378 400 L396 408 L387 474 Z"/><path fill="#a67c52" opacity="0.24" d="M396 408 L414 415 L405 503 Z"/><path fill="#5f4230" opacity="0.28" d="M414 415 L432 439 L423 503 Z"/><path fill="#5f4230" opacity="0.27" d="M432 439 L450 432 L441 519 Z"/><path fill="#5f4230" opacity="0.17" d="M450 432 L468 446 L459 513 Z"/><path fill="#a67c52" opacity="0.21" d="M468 446 L486 439 L477 518 Z"/><path fill="#a67c52" opacity="0.15" d="M486 439 L504 442 L495 496 Z"/><path fill="#5f4230" opacity="0.11" d="M504 442 L522 451 L513 503 Z"/><path fill="#a67c52" opacity="0.21" d="M522 451 L540 441 L531 537 Z"/><path fill="#5f4230" opacity="0.11" d="M540 441 L558 420 L549 526 Z"/><path fill="#a67c52" opacity="0.28" d="M558 420 L576 418 L567 478 Z"/><path fill="#5f4230" opacity="0.24" d="M576 418 L594 430 L585 509 Z"/><path fill="#a67c52" opacity="0.17" d="M594 430 L612 434 L603 487 Z"/><path fill="#a67c52" opacity="0.11" d="M612 434 L630 432 L621 513 Z"/><path fill="#5f4230" opacity="0.18" d="M630 432 L648 439 L639 527 Z"/><path fill="#a67c52" opacity="0.21" d="M648 439 L666 422 L657 516 Z"/><path fill="#5f4230" opacity="0.27" d="M666 422 L684 406 L675 509 Z"/><path fill="#5f4230" opacity="0.19" d="M684 406 L702 397 L693 468 Z"/><path fill="#a67c52" opacity="0.26" d="M702 397 L720 413 L711 494 Z"/><path fill="#5f4230" opacity="0.12" d="M720 413 L738 397 L729 479 Z"/><path fill="#5f4230" opacity="0.25" d="M738 397 L756 381 L747 470 Z"/><path fill="#5f4230" opacity="0.18" d="M756 381 L774 381 L765 465 Z"/><path fill="#a67c52" opacity="0.18" d="M774 381 L792 381 L783 467 Z"/><path fill="#a67c52" opacity="0.17" d="M792 381 L810 381 L801 455 Z"/><path fill="#5f4230" opacity="0.27" d="M810 381 L828 385 L819 446 Z"/><path fill="#a67c52" opacity="0.19" d="M828 385 L846 401 L837 474 Z"/><path fill="#5f4230" opacity="0.11" d="M846 401 L864 392 L855 467 Z"/><path fill="#a67c52" opacity="0.21" d="M864 392 L882 386 L873 471 Z"/><path fill="#a67c52" opacity="0.18" d="M882 386 L900 381 L891 460 Z"/><path fill="#5f4230" opacity="0.18" d="M900 381 L918 381 L909 437 Z"/><path fill="#5f4230" opacity="0.15" d="M918 381 L936 395 L927 468 Z"/><path fill="#5f4230" opacity="0.25" d="M936 395 L954 398 L945 482 Z"/><path fill="#a67c52" opacity="0.15" d="M954 398 L972 385 L963 484 Z"/><path fill="#a67c52" opacity="0.20" d="M972 385 L990 381 L981 464 Z"/><path fill="#5f4230" opacity="0.23" d="M990 381 L1008 396 L999 447 Z"/><path fill="#a67c52" opacity="0.23" d="M1008 396 L1026 406 L1017 474 Z"/><path fill="#5f4230" opacity="0.24" d="M1026 406 L1044 423 L1035 510 Z"/><path fill="#a67c52" opacity="0.14" d="M1044 423 L1062 410 L1053 503 Z"/><path fill="#5f4230" opacity="0.16" d="M1062 410 L1080 412 L1071 477 Z"/><path fill="#a67c52" opacity="0.19" d="M1080 412 L1098 434 L1089 511 Z"/><path fill="#5f4230" opacity="0.22" d="M1098 434 L1116 439 L1107 495 Z"/><path fill="#5f4230" opacity="0.23" d="M1116 439 L1134 462 L1125 514 Z"/><path fill="#a67c52" opacity="0.17" d="M1134 462 L1152 445 L1143 531 Z"/><path fill="#5f4230" opacity="0.22" d="M1152 445 L1170 469 L1161 531 Z"/><path fill="#a67c52" opacity="0.17" d="M1170 469 L1188 446 L1179 553 Z"/><path fill="#5f4230" opacity="0.19" d="M1188 446 L1206 442 L1197 493 Z"/><path fill="#5f4230" opacity="0.22" d="M1206 442 L1224 417 L1215 506 Z"/><path fill="#a67c52" opacity="0.22" d="M1224 417 L1242 433 L1233 489 Z"/><path fill="#a67c52" opacity="0.13" d="M1242 433 L1260 443 L1251 496 Z"/><path fill="#5f4230" opacity="0.26" d="M1260 443 L1278 468 L1269 553 Z"/><path fill="#5f4230" opacity="0.21" d="M1278 468 L1296 480 L1287 533 Z"/><path fill="#a67c52" opacity="0.24" d="M1296 480 L1314 480 L1305 531 Z"/><path fill="#a67c52" opacity="0.24" d="M1314 480 L1332 480 L1323 548 Z"/><path fill="#a67c52" opacity="0.16" d="M1332 480 L1344 480 L1338 527 Z"/><path fill="#4c382a" d="M820 470 L920 356 L1006 296 L1078 330 L1150 306 L1236 362 L1344 330 L1344 756 L820 756 Z"/><path fill="#7d5a3c" opacity="0.20" d="M820 470 L920 356 L870 555 Z"/><path fill="#33261b" opacity="0.12" d="M920 356 L1006 296 L963 493 Z"/><path fill="#7d5a3c" opacity="0.24" d="M1006 296 L1078 330 L1042 445 Z"/><path fill="#7d5a3c" opacity="0.28" d="M1078 330 L1150 306 L1114 417 Z"/><path fill="#6d4e36" opacity="0.15" d="M1150 306 L1236 362 L1193 461 Z"/><path fill="#6d4e36" opacity="0.23" d="M1236 362 L1344 330 L1290 510 Z"/><path fill="#e9e2d6" opacity=".45" d="M986 318 L1006 296 L1026 318 L1008 330 L994 326 Z M1136 322 L1150 306 L1168 326 L1148 336 Z"/><rect y="392" width="1344" height="110" fill="url(#haze)"/><path fill="#573f2d" opacity="0.92" d="M0 498 L18 471 L36 479 L54 502 L72 525 L90 526 L108 535 L126 526 L144 528 L162 501 L180 513 L198 520 L216 505 L234 497 L252 513 L270 509 L288 540 L306 540 L324 540 L342 513 L360 484 L378 469 L396 460 L414 474 L432 496 L450 500 L468 510 L486 515 L504 483 L522 485 L540 465 L558 460 L576 426 L594 437 L612 465 L630 435 L648 441 L666 411 L684 411 L702 411 L720 436 L738 451 L756 478 L774 459 L792 474 L810 487 L828 488 L846 516 L864 525 L882 510 L900 525 L918 524 L936 504 L954 512 L972 481 L990 478 L1008 482 L1026 448 L1044 458 L1062 430 L1080 440 L1098 430 L1116 411 L1134 445 L1152 416 L1170 411 L1188 412 L1206 411 L1224 413 L1242 412 L1260 417 L1278 420 L1296 411 L1314 411 L1332 424 L1344 420 L1344 756 L0 756 Z"/><path fill="#3e2d21" opacity="0.22" d="M0 498 L18 471 L9 558 Z"/><path fill="#7d5a3c" opacity="0.11" d="M18 471 L36 479 L27 576 Z"/><path fill="#3e2d21" opacity="0.20" d="M36 479 L54 502 L45 579 Z"/><path fill="#7d5a3c" opacity="0.26" d="M54 502 L72 525 L63 620 Z"/><path fill="#7d5a3c" opacity="0.19" d="M72 525 L90 526 L81 631 Z"/><path fill="#3e2d21" opacity="0.11" d="M90 526 L108 535 L99 632 Z"/><path fill="#3e2d21" opacity="0.27" d="M108 535 L126 526 L117 594 Z"/><path fill="#7d5a3c" opacity="0.25" d="M126 526 L144 528 L135 607 Z"/><path fill="#7d5a3c" opacity="0.26" d="M144 528 L162 501 L153 602 Z"/><path fill="#7d5a3c" opacity="0.13" d="M162 501 L180 513 L171 594 Z"/><path fill="#3e2d21" opacity="0.13" d="M180 513 L198 520 L189 600 Z"/><path fill="#7d5a3c" opacity="0.14" d="M198 520 L216 505 L207 596 Z"/><path fill="#3e2d21" opacity="0.24" d="M216 505 L234 497 L225 586 Z"/><path fill="#3e2d21" opacity="0.28" d="M234 497 L252 513 L243 597 Z"/><path fill="#3e2d21" opacity="0.24" d="M252 513 L270 509 L261 574 Z"/><path fill="#3e2d21" opacity="0.17" d="M270 509 L288 540 L279 644 Z"/><path fill="#3e2d21" opacity="0.23" d="M288 540 L306 540 L297 645 Z"/><path fill="#7d5a3c" opacity="0.13" d="M306 540 L324 540 L315 650 Z"/><path fill="#3e2d21" opacity="0.14" d="M324 540 L342 513 L333 610 Z"/><path fill="#3e2d21" opacity="0.21" d="M342 513 L360 484 L351 598 Z"/><path fill="#3e2d21" opacity="0.27" d="M360 484 L378 469 L369 559 Z"/><path fill="#7d5a3c" opacity="0.22" d="M378 469 L396 460 L387 529 Z"/><path fill="#3e2d21" opacity="0.27" d="M396 460 L414 474 L405 555 Z"/><path fill="#3e2d21" opacity="0.26" d="M414 474 L432 496 L423 551 Z"/><path fill="#3e2d21" opacity="0.10" d="M432 496 L450 500 L441 599 Z"/><path fill="#3e2d21" opacity="0.16" d="M450 500 L468 510 L459 611 Z"/><path fill="#7d5a3c" opacity="0.27" d="M468 510 L486 515 L477 590 Z"/><path fill="#7d5a3c" opacity="0.21" d="M486 515 L504 483 L495 597 Z"/><path fill="#7d5a3c" opacity="0.22" d="M504 483 L522 485 L513 571 Z"/><path fill="#7d5a3c" opacity="0.23" d="M522 485 L540 465 L531 548 Z"/><path fill="#3e2d21" opacity="0.16" d="M540 465 L558 460 L549 574 Z"/><path fill="#3e2d21" opacity="0.10" d="M558 460 L576 426 L567 564 Z"/><path fill="#7d5a3c" opacity="0.14" d="M576 426 L594 437 L585 545 Z"/><path fill="#3e2d21" opacity="0.16" d="M594 437 L612 465 L603 536 Z"/><path fill="#3e2d21" opacity="0.11" d="M612 465 L630 435 L621 530 Z"/><path fill="#7d5a3c" opacity="0.23" d="M630 435 L648 441 L639 542 Z"/><path fill="#7d5a3c" opacity="0.12" d="M648 441 L666 411 L657 538 Z"/><path fill="#7d5a3c" opacity="0.13" d="M666 411 L684 411 L675 499 Z"/><path fill="#7d5a3c" opacity="0.15" d="M684 411 L702 411 L693 483 Z"/><path fill="#3e2d21" opacity="0.12" d="M702 411 L720 436 L711 497 Z"/><path fill="#7d5a3c" opacity="0.15" d="M720 436 L738 451 L729 555 Z"/><path fill="#7d5a3c" opacity="0.11" d="M738 451 L756 478 L747 573 Z"/><path fill="#7d5a3c" opacity="0.11" d="M756 478 L774 459 L765 559 Z"/><path fill="#3e2d21" opacity="0.17" d="M774 459 L792 474 L783 533 Z"/><path fill="#7d5a3c" opacity="0.11" d="M792 474 L810 487 L801 548 Z"/><path fill="#3e2d21" opacity="0.27" d="M810 487 L828 488 L819 584 Z"/><path fill="#7d5a3c" opacity="0.19" d="M828 488 L846 516 L837 582 Z"/><path fill="#3e2d21" opacity="0.22" d="M846 516 L864 525 L855 622 Z"/><path fill="#3e2d21" opacity="0.17" d="M864 525 L882 510 L873 611 Z"/><path fill="#7d5a3c" opacity="0.18" d="M882 510 L900 525 L891 634 Z"/><path fill="#7d5a3c" opacity="0.11" d="M900 525 L918 524 L909 631 Z"/><path fill="#7d5a3c" opacity="0.22" d="M918 524 L936 504 L927 597 Z"/><path fill="#7d5a3c" opacity="0.22" d="M936 504 L954 512 L945 576 Z"/><path fill="#7d5a3c" opacity="0.28" d="M954 512 L972 481 L963 605 Z"/><path fill="#7d5a3c" opacity="0.25" d="M972 481 L990 478 L981 537 Z"/><path fill="#3e2d21" opacity="0.12" d="M990 478 L1008 482 L999 545 Z"/><path fill="#7d5a3c" opacity="0.27" d="M1008 482 L1026 448 L1017 561 Z"/><path fill="#7d5a3c" opacity="0.13" d="M1026 448 L1044 458 L1035 564 Z"/><path fill="#3e2d21" opacity="0.27" d="M1044 458 L1062 430 L1053 565 Z"/><path fill="#3e2d21" opacity="0.20" d="M1062 430 L1080 440 L1071 532 Z"/><path fill="#7d5a3c" opacity="0.19" d="M1080 440 L1098 430 L1089 546 Z"/><path fill="#3e2d21" opacity="0.17" d="M1098 430 L1116 411 L1107 519 Z"/><path fill="#7d5a3c" opacity="0.20" d="M1116 411 L1134 445 L1125 550 Z"/><path fill="#7d5a3c" opacity="0.11" d="M1134 445 L1152 416 L1143 524 Z"/><path fill="#7d5a3c" opacity="0.23" d="M1152 416 L1170 411 L1161 523 Z"/><path fill="#3e2d21" opacity="0.13" d="M1170 411 L1188 412 L1179 480 Z"/><path fill="#7d5a3c" opacity="0.17" d="M1188 412 L1206 411 L1197 493 Z"/><path fill="#7d5a3c" opacity="0.11" d="M1206 411 L1224 413 L1215 482 Z"/><path fill="#7d5a3c" opacity="0.20" d="M1224 413 L1242 412 L1233 508 Z"/><path fill="#3e2d21" opacity="0.21" d="M1242 412 L1260 417 L1251 479 Z"/><path fill="#7d5a3c" opacity="0.17" d="M1260 417 L1278 420 L1269 489 Z"/><path fill="#7d5a3c" opacity="0.24" d="M1278 420 L1296 411 L1287 518 Z"/><path fill="#3e2d21" opacity="0.27" d="M1296 411 L1314 411 L1305 521 Z"/><path fill="#3e2d21" opacity="0.18" d="M1314 411 L1332 424 L1323 499 Z"/><path fill="#3e2d21" opacity="0.27" d="M1332 424 L1344 420 L1338 520 Z"/><rect y="440" width="1344" height="110" fill="url(#haze)"/><path fill="#3a2c21" opacity="1" d="M0 537 L18 537 L36 516 L54 536 L72 520 L90 523 L108 548 L126 542 L144 570 L162 584 L180 587 L198 595 L216 600 L234 592 L252 600 L270 594 L288 600 L306 600 L324 572 L342 557 L360 556 L378 575 L396 555 L414 562 L432 554 L450 572 L468 597 L486 600 L504 582 L522 597 L540 594 L558 600 L576 598 L594 600 L612 600 L630 600 L648 600 L666 600 L684 600 L702 580 L720 600 L738 598 L756 569 L774 565 L792 560 L810 542 L828 569 L846 546 L864 570 L882 573 L900 554 L918 546 L936 543 L954 520 L972 535 L990 545 L1008 574 L1026 593 L1044 600 L1062 600 L1080 600 L1098 600 L1116 600 L1134 600 L1152 600 L1170 600 L1188 600 L1206 600 L1224 572 L1242 567 L1260 542 L1278 547 L1296 552 L1314 556 L1332 577 L1344 561 L1344 756 L0 756 Z"/><path fill="#573f2d" opacity="0.15" d="M0 537 L18 537 L9 600 Z"/><path fill="#573f2d" opacity="0.15" d="M18 537 L36 516 L27 645 Z"/><path fill="#573f2d" opacity="0.12" d="M36 516 L54 536 L45 624 Z"/><path fill="#281d15" opacity="0.14" d="M54 536 L72 520 L63 644 Z"/><path fill="#573f2d" opacity="0.24" d="M72 520 L90 523 L81 638 Z"/><path fill="#281d15" opacity="0.27" d="M90 523 L108 548 L99 633 Z"/><path fill="#281d15" opacity="0.27" d="M108 548 L126 542 L117 620 Z"/><path fill="#281d15" opacity="0.24" d="M126 542 L144 570 L135 662 Z"/><path fill="#281d15" opacity="0.20" d="M144 570 L162 584 L153 653 Z"/><path fill="#573f2d" opacity="0.28" d="M162 584 L180 587 L171 676 Z"/><path fill="#573f2d" opacity="0.23" d="M180 587 L198 595 L189 684 Z"/><path fill="#281d15" opacity="0.14" d="M198 595 L216 600 L207 678 Z"/><path fill="#281d15" opacity="0.23" d="M216 600 L234 592 L225 694 Z"/><path fill="#573f2d" opacity="0.15" d="M234 592 L252 600 L243 719 Z"/><path fill="#573f2d" opacity="0.10" d="M252 600 L270 594 L261 678 Z"/><path fill="#281d15" opacity="0.13" d="M270 594 L288 600 L279 685 Z"/><path fill="#573f2d" opacity="0.20" d="M288 600 L306 600 L297 671 Z"/><path fill="#281d15" opacity="0.24" d="M306 600 L324 572 L315 661 Z"/><path fill="#281d15" opacity="0.11" d="M324 572 L342 557 L333 633 Z"/><path fill="#281d15" opacity="0.25" d="M342 557 L360 556 L351 668 Z"/><path fill="#281d15" opacity="0.13" d="M360 556 L378 575 L369 639 Z"/><path fill="#573f2d" opacity="0.17" d="M378 575 L396 555 L387 638 Z"/><path fill="#573f2d" opacity="0.14" d="M396 555 L414 562 L405 636 Z"/><path fill="#573f2d" opacity="0.22" d="M414 562 L432 554 L423 628 Z"/><path fill="#281d15" opacity="0.16" d="M432 554 L450 572 L441 685 Z"/><path fill="#573f2d" opacity="0.17" d="M450 572 L468 597 L459 668 Z"/><path fill="#573f2d" opacity="0.23" d="M468 597 L486 600 L477 720 Z"/><path fill="#281d15" opacity="0.27" d="M486 600 L504 582 L495 686 Z"/><path fill="#573f2d" opacity="0.19" d="M504 582 L522 597 L513 711 Z"/><path fill="#573f2d" opacity="0.18" d="M522 597 L540 594 L531 662 Z"/><path fill="#573f2d" opacity="0.11" d="M540 594 L558 600 L549 696 Z"/><path fill="#281d15" opacity="0.13" d="M558 600 L576 598 L567 697 Z"/><path fill="#573f2d" opacity="0.24" d="M576 598 L594 600 L585 715 Z"/><path fill="#573f2d" opacity="0.27" d="M594 600 L612 600 L603 702 Z"/><path fill="#281d15" opacity="0.27" d="M612 600 L630 600 L621 689 Z"/><path fill="#573f2d" opacity="0.20" d="M630 600 L648 600 L639 662 Z"/><path fill="#281d15" opacity="0.21" d="M648 600 L666 600 L657 669 Z"/><path fill="#281d15" opacity="0.16" d="M666 600 L684 600 L675 682 Z"/><path fill="#281d15" opacity="0.13" d="M684 600 L702 580 L693 669 Z"/><path fill="#281d15" opacity="0.22" d="M702 580 L720 600 L711 678 Z"/><path fill="#573f2d" opacity="0.23" d="M720 600 L738 598 L729 720 Z"/><path fill="#281d15" opacity="0.11" d="M738 598 L756 569 L747 699 Z"/><path fill="#281d15" opacity="0.13" d="M756 569 L774 565 L765 634 Z"/><path fill="#573f2d" opacity="0.10" d="M774 565 L792 560 L783 676 Z"/><path fill="#281d15" opacity="0.22" d="M792 560 L810 542 L801 655 Z"/><path fill="#573f2d" opacity="0.16" d="M810 542 L828 569 L819 637 Z"/><path fill="#281d15" opacity="0.16" d="M828 569 L846 546 L837 632 Z"/><path fill="#573f2d" opacity="0.12" d="M846 546 L864 570 L855 639 Z"/><path fill="#281d15" opacity="0.18" d="M864 570 L882 573 L873 642 Z"/><path fill="#281d15" opacity="0.25" d="M882 573 L900 554 L891 652 Z"/><path fill="#573f2d" opacity="0.18" d="M900 554 L918 546 L909 629 Z"/><path fill="#281d15" opacity="0.26" d="M918 546 L936 543 L927 651 Z"/><path fill="#573f2d" opacity="0.14" d="M936 543 L954 520 L945 647 Z"/><path fill="#573f2d" opacity="0.20" d="M954 520 L972 535 L963 635 Z"/><path fill="#281d15" opacity="0.25" d="M972 535 L990 545 L981 610 Z"/><path fill="#573f2d" opacity="0.23" d="M990 545 L1008 574 L999 647 Z"/><path fill="#281d15" opacity="0.16" d="M1008 574 L1026 593 L1017 681 Z"/><path fill="#573f2d" opacity="0.27" d="M1026 593 L1044 600 L1035 703 Z"/><path fill="#573f2d" opacity="0.24" d="M1044 600 L1062 600 L1053 700 Z"/><path fill="#573f2d" opacity="0.16" d="M1062 600 L1080 600 L1071 678 Z"/><path fill="#281d15" opacity="0.21" d="M1080 600 L1098 600 L1089 707 Z"/><path fill="#573f2d" opacity="0.18" d="M1098 600 L1116 600 L1107 701 Z"/><path fill="#281d15" opacity="0.18" d="M1116 600 L1134 600 L1125 683 Z"/><path fill="#573f2d" opacity="0.16" d="M1134 600 L1152 600 L1143 670 Z"/><path fill="#573f2d" opacity="0.26" d="M1152 600 L1170 600 L1161 706 Z"/><path fill="#281d15" opacity="0.11" d="M1170 600 L1188 600 L1179 719 Z"/><path fill="#281d15" opacity="0.22" d="M1188 600 L1206 600 L1197 674 Z"/><path fill="#281d15" opacity="0.23" d="M1206 600 L1224 572 L1215 684 Z"/><path fill="#573f2d" opacity="0.17" d="M1224 572 L1242 567 L1233 673 Z"/><path fill="#281d15" opacity="0.21" d="M1242 567 L1260 542 L1251 655 Z"/><path fill="#281d15" opacity="0.17" d="M1260 542 L1278 547 L1269 631 Z"/><path fill="#281d15" opacity="0.11" d="M1278 547 L1296 552 L1287 671 Z"/><path fill="#573f2d" opacity="0.13" d="M1296 552 L1314 556 L1305 670 Z"/><path fill="#573f2d" opacity="0.26" d="M1314 556 L1332 577 L1323 646 Z"/><path fill="#281d15" opacity="0.25" d="M1332 577 L1344 561 L1338 669 Z"/><path fill="#241b14" opacity="1" d="M0 606 L18 620 L36 644 L54 640 L72 663 L90 659 L108 666 L126 670 L144 654 L162 630 L180 613 L198 589 L216 586 L234 571 L252 571 L270 571 L288 571 L306 591 L324 571 L342 579 L360 600 L378 612 L396 594 L414 576 L432 571 L450 571 L468 595 L486 609 L504 625 L522 633 L540 658 L558 652 L576 628 L594 621 L612 618 L630 634 L648 608 L666 626 L684 619 L702 594 L720 599 L738 619 L756 624 L774 637 L792 633 L810 628 L828 603 L846 623 L864 627 L882 608 L900 591 L918 593 L936 603 L954 627 L972 623 L990 626 L1008 636 L1026 613 L1044 637 L1062 631 L1080 656 L1098 670 L1116 670 L1134 651 L1152 649 L1170 648 L1188 638 L1206 637 L1224 627 L1242 632 L1260 643 L1278 652 L1296 668 L1314 670 L1332 662 L1344 670 L1344 756 L0 756 Z"/><path fill="#17110c" opacity="0.27" d="M0 606 L18 620 L9 675 Z"/><path fill="#17110c" opacity="0.22" d="M18 620 L36 644 L27 710 Z"/><path fill="#17110c" opacity="0.19" d="M36 644 L54 640 L45 719 Z"/><path fill="#17110c" opacity="0.14" d="M54 640 L72 663 L63 726 Z"/><path fill="#17110c" opacity="0.21" d="M72 663 L90 659 L81 736 Z"/><path fill="#3a2c21" opacity="0.20" d="M90 659 L108 666 L99 744 Z"/><path fill="#3a2c21" opacity="0.17" d="M108 666 L126 670 L117 774 Z"/><path fill="#3a2c21" opacity="0.28" d="M126 670 L144 654 L135 736 Z"/><path fill="#17110c" opacity="0.25" d="M144 654 L162 630 L153 722 Z"/><path fill="#17110c" opacity="0.22" d="M162 630 L180 613 L171 726 Z"/><path fill="#3a2c21" opacity="0.14" d="M180 613 L198 589 L189 683 Z"/><path fill="#17110c" opacity="0.13" d="M198 589 L216 586 L207 675 Z"/><path fill="#17110c" opacity="0.15" d="M216 586 L234 571 L225 665 Z"/><path fill="#3a2c21" opacity="0.11" d="M234 571 L252 571 L243 673 Z"/><path fill="#17110c" opacity="0.22" d="M252 571 L270 571 L261 628 Z"/><path fill="#17110c" opacity="0.16" d="M270 571 L288 571 L279 681 Z"/><path fill="#17110c" opacity="0.15" d="M288 571 L306 591 L297 692 Z"/><path fill="#3a2c21" opacity="0.11" d="M306 591 L324 571 L315 660 Z"/><path fill="#3a2c21" opacity="0.10" d="M324 571 L342 579 L333 681 Z"/><path fill="#17110c" opacity="0.10" d="M342 579 L360 600 L351 664 Z"/><path fill="#17110c" opacity="0.15" d="M360 600 L378 612 L369 721 Z"/><path fill="#3a2c21" opacity="0.27" d="M378 612 L396 594 L387 689 Z"/><path fill="#17110c" opacity="0.18" d="M396 594 L414 576 L405 655 Z"/><path fill="#3a2c21" opacity="0.20" d="M414 576 L432 571 L423 663 Z"/><path fill="#3a2c21" opacity="0.23" d="M432 571 L450 571 L441 654 Z"/><path fill="#3a2c21" opacity="0.14" d="M450 571 L468 595 L459 666 Z"/><path fill="#17110c" opacity="0.10" d="M468 595 L486 609 L477 702 Z"/><path fill="#17110c" opacity="0.16" d="M486 609 L504 625 L495 706 Z"/><path fill="#3a2c21" opacity="0.20" d="M504 625 L522 633 L513 727 Z"/><path fill="#3a2c21" opacity="0.15" d="M522 633 L540 658 L531 748 Z"/><path fill="#3a2c21" opacity="0.17" d="M540 658 L558 652 L549 742 Z"/><path fill="#3a2c21" opacity="0.18" d="M558 652 L576 628 L567 722 Z"/><path fill="#17110c" opacity="0.26" d="M576 628 L594 621 L585 702 Z"/><path fill="#17110c" opacity="0.24" d="M594 621 L612 618 L603 712 Z"/><path fill="#3a2c21" opacity="0.16" d="M612 618 L630 634 L621 714 Z"/><path fill="#17110c" opacity="0.26" d="M630 634 L648 608 L639 736 Z"/><path fill="#17110c" opacity="0.21" d="M648 608 L666 626 L657 721 Z"/><path fill="#3a2c21" opacity="0.18" d="M666 626 L684 619 L675 691 Z"/><path fill="#3a2c21" opacity="0.22" d="M684 619 L702 594 L693 729 Z"/><path fill="#17110c" opacity="0.24" d="M702 594 L720 599 L711 665 Z"/><path fill="#17110c" opacity="0.11" d="M720 599 L738 619 L729 710 Z"/><path fill="#17110c" opacity="0.26" d="M738 619 L756 624 L747 719 Z"/><path fill="#3a2c21" opacity="0.19" d="M756 624 L774 637 L765 701 Z"/><path fill="#17110c" opacity="0.14" d="M774 637 L792 633 L783 704 Z"/><path fill="#17110c" opacity="0.15" d="M792 633 L810 628 L801 742 Z"/><path fill="#3a2c21" opacity="0.21" d="M810 628 L828 603 L819 713 Z"/><path fill="#3a2c21" opacity="0.17" d="M828 603 L846 623 L837 729 Z"/><path fill="#17110c" opacity="0.18" d="M846 623 L864 627 L855 726 Z"/><path fill="#17110c" opacity="0.24" d="M864 627 L882 608 L873 727 Z"/><path fill="#3a2c21" opacity="0.26" d="M882 608 L900 591 L891 681 Z"/><path fill="#17110c" opacity="0.24" d="M900 591 L918 593 L909 701 Z"/><path fill="#3a2c21" opacity="0.20" d="M918 593 L936 603 L927 688 Z"/><path fill="#3a2c21" opacity="0.19" d="M936 603 L954 627 L945 737 Z"/><path fill="#3a2c21" opacity="0.12" d="M954 627 L972 623 L963 703 Z"/><path fill="#3a2c21" opacity="0.12" d="M972 623 L990 626 L981 717 Z"/><path fill="#17110c" opacity="0.18" d="M990 626 L1008 636 L999 726 Z"/><path fill="#17110c" opacity="0.11" d="M1008 636 L1026 613 L1017 736 Z"/><path fill="#3a2c21" opacity="0.15" d="M1026 613 L1044 637 L1035 729 Z"/><path fill="#3a2c21" opacity="0.15" d="M1044 637 L1062 631 L1053 739 Z"/><path fill="#3a2c21" opacity="0.27" d="M1062 631 L1080 656 L1071 765 Z"/><path fill="#3a2c21" opacity="0.20" d="M1080 656 L1098 670 L1089 753 Z"/><path fill="#17110c" opacity="0.22" d="M1098 670 L1116 670 L1107 771 Z"/><path fill="#3a2c21" opacity="0.26" d="M1116 670 L1134 651 L1125 728 Z"/><path fill="#3a2c21" opacity="0.25" d="M1134 651 L1152 649 L1143 732 Z"/><path fill="#17110c" opacity="0.16" d="M1152 649 L1170 648 L1161 724 Z"/><path fill="#17110c" opacity="0.26" d="M1170 648 L1188 638 L1179 750 Z"/><path fill="#3a2c21" opacity="0.25" d="M1188 638 L1206 637 L1197 693 Z"/><path fill="#3a2c21" opacity="0.15" d="M1206 637 L1224 627 L1215 710 Z"/><path fill="#3a2c21" opacity="0.20" d="M1224 627 L1242 632 L1233 690 Z"/><path fill="#17110c" opacity="0.17" d="M1242 632 L1260 643 L1251 721 Z"/><path fill="#17110c" opacity="0.26" d="M1260 643 L1278 652 L1269 748 Z"/><path fill="#3a2c21" opacity="0.26" d="M1278 652 L1296 668 L1287 770 Z"/><path fill="#3a2c21" opacity="0.17" d="M1296 668 L1314 670 L1305 737 Z"/><path fill="#3a2c21" opacity="0.15" d="M1314 670 L1332 662 L1323 765 Z"/><path fill="#17110c" opacity="0.21" d="M1332 662 L1344 670 L1338 772 Z"/><path fill="#16110d" opacity="1" d="M0 696 L18 709 L36 694 L54 690 L72 673 L90 679 L108 667 L126 661 L144 672 L162 656 L180 656 L198 656 L216 668 L234 667 L252 671 L270 686 L288 676 L306 674 L324 662 L342 672 L360 656 L378 666 L396 660 L414 663 L432 656 L450 672 L468 665 L486 664 L504 680 L522 683 L540 677 L558 667 L576 682 L594 689 L612 694 L630 696 L648 711 L666 698 L684 693 L702 704 L720 710 L738 714 L756 720 L774 719 L792 721 L810 719 L828 725 L846 717 L864 708 L882 701 L900 689 L918 693 L936 696 L954 680 L972 671 L990 685 L1008 677 L1026 683 L1044 680 L1062 668 L1080 685 L1098 689 L1116 680 L1134 683 L1152 676 L1170 686 L1188 669 L1206 667 L1224 672 L1242 680 L1260 666 L1278 656 L1296 656 L1314 660 L1332 658 L1344 656 L1344 756 L0 756 Z"/><path fill="#0e0b08" opacity="0.19" d="M0 696 L18 709 L9 762 Z"/><path fill="#241b14" opacity="0.13" d="M18 709 L36 694 L27 769 Z"/><path fill="#0e0b08" opacity="0.11" d="M36 694 L54 690 L45 764 Z"/><path fill="#0e0b08" opacity="0.19" d="M54 690 L72 673 L63 748 Z"/><path fill="#241b14" opacity="0.27" d="M72 673 L90 679 L81 748 Z"/><path fill="#0e0b08" opacity="0.24" d="M90 679 L108 667 L99 723 Z"/><path fill="#241b14" opacity="0.18" d="M108 667 L126 661 L117 722 Z"/><path fill="#0e0b08" opacity="0.18" d="M126 661 L144 672 L135 716 Z"/><path fill="#241b14" opacity="0.10" d="M144 672 L162 656 L153 717 Z"/><path fill="#241b14" opacity="0.12" d="M162 656 L180 656 L171 727 Z"/><path fill="#0e0b08" opacity="0.17" d="M180 656 L198 656 L189 729 Z"/><path fill="#0e0b08" opacity="0.11" d="M198 656 L216 668 L207 724 Z"/><path fill="#0e0b08" opacity="0.23" d="M216 668 L234 667 L225 709 Z"/><path fill="#241b14" opacity="0.11" d="M234 667 L252 671 L243 717 Z"/><path fill="#0e0b08" opacity="0.25" d="M252 671 L270 686 L261 747 Z"/><path fill="#241b14" opacity="0.14" d="M270 686 L288 676 L279 762 Z"/><path fill="#241b14" opacity="0.15" d="M288 676 L306 674 L297 727 Z"/><path fill="#241b14" opacity="0.25" d="M306 674 L324 662 L315 727 Z"/><path fill="#0e0b08" opacity="0.27" d="M324 662 L342 672 L333 743 Z"/><path fill="#0e0b08" opacity="0.15" d="M342 672 L360 656 L351 751 Z"/><path fill="#0e0b08" opacity="0.15" d="M360 656 L378 666 L369 740 Z"/><path fill="#0e0b08" opacity="0.17" d="M378 666 L396 660 L387 740 Z"/><path fill="#0e0b08" opacity="0.21" d="M396 660 L414 663 L405 723 Z"/><path fill="#0e0b08" opacity="0.24" d="M414 663 L432 656 L423 708 Z"/><path fill="#0e0b08" opacity="0.10" d="M432 656 L450 672 L441 741 Z"/><path fill="#0e0b08" opacity="0.13" d="M450 672 L468 665 L459 745 Z"/><path fill="#241b14" opacity="0.10" d="M468 665 L486 664 L477 713 Z"/><path fill="#241b14" opacity="0.25" d="M486 664 L504 680 L495 750 Z"/><path fill="#0e0b08" opacity="0.12" d="M504 680 L522 683 L513 738 Z"/><path fill="#0e0b08" opacity="0.28" d="M522 683 L540 677 L531 755 Z"/><path fill="#0e0b08" opacity="0.13" d="M540 677 L558 667 L549 736 Z"/><path fill="#241b14" opacity="0.17" d="M558 667 L576 682 L567 754 Z"/><path fill="#241b14" opacity="0.28" d="M576 682 L594 689 L585 752 Z"/><path fill="#0e0b08" opacity="0.16" d="M594 689 L612 694 L603 751 Z"/><path fill="#241b14" opacity="0.19" d="M612 694 L630 696 L621 759 Z"/><path fill="#0e0b08" opacity="0.18" d="M630 696 L648 711 L639 764 Z"/><path fill="#0e0b08" opacity="0.11" d="M648 711 L666 698 L657 777 Z"/><path fill="#241b14" opacity="0.12" d="M666 698 L684 693 L675 746 Z"/><path fill="#241b14" opacity="0.14" d="M684 693 L702 704 L693 767 Z"/><path fill="#241b14" opacity="0.25" d="M702 704 L720 710 L711 769 Z"/><path fill="#241b14" opacity="0.17" d="M720 710 L738 714 L729 759 Z"/><path fill="#241b14" opacity="0.16" d="M738 714 L756 720 L747 760 Z"/><path fill="#241b14" opacity="0.26" d="M756 720 L774 719 L765 795 Z"/><path fill="#241b14" opacity="0.14" d="M774 719 L792 721 L783 792 Z"/><path fill="#241b14" opacity="0.21" d="M792 721 L810 719 L801 766 Z"/><path fill="#0e0b08" opacity="0.11" d="M810 719 L828 725 L819 770 Z"/><path fill="#241b14" opacity="0.27" d="M828 725 L846 717 L837 794 Z"/><path fill="#241b14" opacity="0.26" d="M846 717 L864 708 L855 776 Z"/><path fill="#0e0b08" opacity="0.10" d="M864 708 L882 701 L873 752 Z"/><path fill="#0e0b08" opacity="0.19" d="M882 701 L900 689 L891 743 Z"/><path fill="#241b14" opacity="0.15" d="M900 689 L918 693 L909 750 Z"/><path fill="#0e0b08" opacity="0.27" d="M918 693 L936 696 L927 768 Z"/><path fill="#0e0b08" opacity="0.21" d="M936 696 L954 680 L945 758 Z"/><path fill="#241b14" opacity="0.27" d="M954 680 L972 671 L963 751 Z"/><path fill="#0e0b08" opacity="0.21" d="M972 671 L990 685 L981 765 Z"/><path fill="#241b14" opacity="0.15" d="M990 685 L1008 677 L999 754 Z"/><path fill="#241b14" opacity="0.17" d="M1008 677 L1026 683 L1017 762 Z"/><path fill="#241b14" opacity="0.21" d="M1026 683 L1044 680 L1035 749 Z"/><path fill="#0e0b08" opacity="0.11" d="M1044 680 L1062 668 L1053 722 Z"/><path fill="#241b14" opacity="0.16" d="M1062 668 L1080 685 L1071 752 Z"/><path fill="#0e0b08" opacity="0.26" d="M1080 685 L1098 689 L1089 751 Z"/><path fill="#0e0b08" opacity="0.25" d="M1098 689 L1116 680 L1107 729 Z"/><path fill="#0e0b08" opacity="0.18" d="M1116 680 L1134 683 L1125 760 Z"/><path fill="#241b14" opacity="0.28" d="M1134 683 L1152 676 L1143 726 Z"/><path fill="#241b14" opacity="0.16" d="M1152 676 L1170 686 L1161 731 Z"/><path fill="#0e0b08" opacity="0.21" d="M1170 686 L1188 669 L1179 741 Z"/><path fill="#0e0b08" opacity="0.25" d="M1188 669 L1206 667 L1197 710 Z"/><path fill="#0e0b08" opacity="0.17" d="M1206 667 L1224 672 L1215 744 Z"/><path fill="#0e0b08" opacity="0.22" d="M1224 672 L1242 680 L1233 748 Z"/><path fill="#241b14" opacity="0.19" d="M1242 680 L1260 666 L1251 733 Z"/><path fill="#241b14" opacity="0.13" d="M1260 666 L1278 656 L1269 718 Z"/><path fill="#241b14" opacity="0.24" d="M1278 656 L1296 656 L1287 716 Z"/><path fill="#0e0b08" opacity="0.23" d="M1296 656 L1314 660 L1305 722 Z"/><path fill="#241b14" opacity="0.20" d="M1314 660 L1332 658 L1323 700 Z"/><path fill="#241b14" opacity="0.13" d="M1332 658 L1344 656 L1338 712 Z"/><path fill="#0c0906" opacity=".55" d="M663 638 L666 625 L669 638 Z"/><path fill="#0c0906" opacity=".55" d="M1333 612 L1336 604 L1339 612 Z"/><path fill="#0c0906" opacity=".55" d="M1097 624 L1100 612 L1103 624 Z"/><path fill="#0c0906" opacity=".55" d="M1193 614 L1196 599 L1199 614 Z"/><path fill="#0c0906" opacity=".55" d="M439 609 L442 601 L445 609 Z"/><path fill="#0c0906" opacity=".55" d="M888 707 L891 699 L894 707 Z"/><path fill="#0c0906" opacity=".55" d="M492 623 L495 608 L498 623 Z"/><path fill="#0c0906" opacity=".55" d="M869 615 L872 599 L875 615 Z"/><path fill="#0c0906" opacity=".55" d="M253 657 L256 641 L259 657 Z"/><path fill="#0c0906" opacity=".55" d="M126 747 L129 731 L132 747 Z"/><path fill="#0c0906" opacity=".55" d="M812 612 L815 602 L818 612 Z"/><path fill="#0c0906" opacity=".55" d="M95 742 L98 733 L101 742 Z"/><path fill="#0c0906" opacity=".55" d="M593 707 L596 698 L599 707 Z"/><path fill="#0c0906" opacity=".55" d="M1107 630 L1110 614 L1113 630 Z"/><path fill="#0c0906" opacity=".55" d="M631 743 L634 734 L637 743 Z"/><path fill="#0c0906" opacity=".55" d="M211 748 L214 732 L217 748 Z"/><path fill="#0c0906" opacity=".55" d="M1308 648 L1311 636 L1314 648 Z"/><path fill="#0c0906" opacity=".55" d="M199 740 L202 732 L205 740 Z"/><path fill="#0c0906" opacity=".55" d="M1155 615 L1158 599 L1161 615 Z"/><path fill="#0c0906" opacity=".55" d="M421 727 L424 712 L427 727 Z"/><path fill="#0c0906" opacity=".55" d="M875 680 L878 666 L881 680 Z"/><path fill="#0c0906" opacity=".55" d="M1199 716 L1202 704 L1205 716 Z"/><path fill="#0c0906" opacity=".55" d="M613 663 L616 654 L619 663 Z"/><path fill="#0c0906" opacity=".55" d="M499 620 L502 604 L505 620 Z"/><path fill="#0c0906" opacity=".55" d="M614 734 L617 720 L620 734 Z"/><path fill="#0c0906" opacity=".55" d="M703 714 L706 703 L709 714 Z"/><path fill="#0c0906" opacity=".55" d="M1247 618 L1250 610 L1253 618 Z"/><path fill="#0c0906" opacity=".55" d="M1048 707 L1051 698 L1054 707 Z"/><path fill="#0c0906" opacity=".55" d="M700 638 L703 624 L706 638 Z"/><path fill="#0c0906" opacity=".55" d="M863 610 L866 602 L869 610 Z"/><path fill="#0c0906" opacity=".55" d="M1142 746 L1145 734 L1148 746 Z"/><path fill="#0c0906" opacity=".55" d="M696 689 L699 673 L702 689 Z"/><path fill="#0c0906" opacity=".55" d="M1017 748 L1020 734 L1023 748 Z"/><path fill="#0c0906" opacity=".55" d="M140 623 L143 612 L146 623 Z"/><path fill="#0c0906" opacity=".55" d="M970 616 L973 609 L976 616 Z"/><path fill="#0c0906" opacity=".55" d="M634 747 L637 733 L640 747 Z"/><path fill="#0c0906" opacity=".55" d="M582 698 L585 686 L588 698 Z"/><path fill="#0c0906" opacity=".55" d="M46 718 L49 706 L52 718 Z"/><path fill="#0c0906" opacity=".55" d="M344 629 L347 615 L350 629 Z"/><path fill="#0c0906" opacity=".55" d="M120 655 L123 644 L126 655 Z"/><path fill="#0c0906" opacity=".55" d="M264 663 L267 650 L270 663 Z"/><path fill="#0c0906" opacity=".55" d="M800 727 L803 719 L806 727 Z"/><path fill="#0c0906" opacity=".55" d="M340 714 L343 701 L346 714 Z"/><path fill="#0c0906" opacity=".55" d="M1125 671 L1128 662 L1131 671 Z"/><path fill="#0c0906" opacity=".55" d="M881 740 L884 729 L887 740 Z"/><path fill="#0c0906" opacity=".55" d="M850 691 L853 678 L856 691 Z"/><path fill="#0c0906" opacity=".55" d="M472 638 L475 630 L478 638 Z"/><path fill="#0c0906" opacity=".55" d="M360 638 L363 628 L366 638 Z"/><path fill="#0c0906" opacity=".55" d="M477 603 L480 589 L483 603 Z"/><path fill="#0c0906" opacity=".55" d="M1206 646 L1209 635 L1212 646 Z"/><path fill="#0c0906" opacity=".55" d="M577 601 L580 592 L583 601 Z"/><path fill="#0c0906" opacity=".55" d="M858 736 L861 724 L864 736 Z"/><path fill="#0c0906" opacity=".55" d="M1248 744 L1251 732 L1254 744 Z"/><path fill="#0c0906" opacity=".55" d="M257 731 L260 715 L263 731 Z"/><path fill="#0c0906" opacity=".55" d="M1341 613 L1344 599 L1347 613 Z"/><path fill="#0c0906" opacity=".55" d="M1145 700 L1148 687 L1151 700 Z"/><path fill="#0c0906" opacity=".55" d="M817 700 L820 692 L823 700 Z"/><path fill="#0c0906" opacity=".55" d="M986 702 L989 695 L992 702 Z"/><path fill="#0c0906" opacity=".55" d="M390 617 L393 607 L396 617 Z"/><path fill="#0c0906" opacity=".55" d="M902 641 L905 633 L908 641 Z"/><path fill="#0c0906" opacity=".55" d="M696 613 L699 605 L702 613 Z"/><path fill="#0c0906" opacity=".55" d="M0 745 L3 736 L6 745 Z"/><path fill="#0c0906" opacity=".55" d="M1098 625 L1101 613 L1104 625 Z"/><path fill="#0c0906" opacity=".55" d="M1256 606 L1259 598 L1262 606 Z"/><path fill="#0c0906" opacity=".55" d="M425 696 L428 687 L431 696 Z"/><path fill="#0c0906" opacity=".55" d="M1299 664 L1302 652 L1305 664 Z"/><path fill="#0c0906" opacity=".55" d="M1233 693 L1236 679 L1239 693 Z"/><path fill="#0c0906" opacity=".55" d="M251 629 L254 615 L257 629 Z"/><path fill="#0c0906" opacity=".55" d="M954 722 L957 708 L960 722 Z"/><path fill="#0c0906" opacity=".55" d="M638 621 L641 612 L644 621 Z"/><path fill="#0c0906" opacity=".55" d="M209 687 L212 676 L215 687 Z"/><path fill="#0c0906" opacity=".55" d="M980 641 L983 626 L986 641 Z"/><path fill="#0c0906" opacity=".55" d="M47 652 L50 637 L53 652 Z"/><path fill="#0c0906" opacity=".55" d="M740 637 L743 622 L746 637 Z"/><path fill="#0c0906" opacity=".55" d="M55 735 L58 724 L61 735 Z"/><path fill="#0c0906" opacity=".55" d="M1316 623 L1319 612 L1322 623 Z"/><path fill="#0c0906" opacity=".55" d="M1061 693 L1064 684 L1067 693 Z"/><path fill="#0c0906" opacity=".55" d="M728 657 L731 642 L734 657 Z"/><path fill="#0c0906" opacity=".55" d="M1109 728 L1112 716 L1115 728 Z"/><path fill="#0c0906" opacity=".55" d="M1303 657 L1306 641 L1309 657 Z"/><path fill="#0c0906" opacity=".55" d="M399 661 L402 648 L405 661 Z"/><path fill="#0c0906" opacity=".55" d="M464 651 L467 636 L470 651 Z"/><path fill="#0c0906" opacity=".55" d="M1009 691 L1012 684 L1015 691 Z"/><path fill="#0c0906" opacity=".55" d="M57 671 L60 657 L63 671 Z"/><path fill="#0c0906" opacity=".55" d="M530 649 L533 633 L536 649 Z"/><path fill="#0c0906" opacity=".55" d="M705 714 L708 702 L711 714 Z"/><path fill="#0c0906" opacity=".55" d="M746 620 L749 610 L752 620 Z"/><path fill="#0c0906" opacity=".55" d="M209 658 L212 644 L215 658 Z"/><path fill="#0c0906" opacity=".55" d="M402 686 L405 676 L408 686 Z"/><path fill="#0c0906" opacity=".55" d="M988 600 L991 586 L994 600 Z"/><path fill="#0c0906" opacity=".55" d="M1337 688 L1340 680 L1343 688 Z"/><path fill="#0c0906" opacity=".55" d="M245 699 L248 689 L251 699 Z"/><path fill="#0c0906" opacity=".55" d="M979 645 L982 632 L985 645 Z"/><path fill="#0c0906" opacity=".55" d="M1302 685 L1305 677 L1308 685 Z"/><path fill="#0c0906" opacity=".55" d="M810 718 L813 705 L816 718 Z"/><path fill="#0c0906" opacity=".55" d="M173 640 L176 631 L179 640 Z"/><path fill="#0c0906" opacity=".55" d="M260 607 L263 598 L266 607 Z"/><path fill="#0c0906" opacity=".55" d="M1209 719 L1212 710 L1215 719 Z"/><path fill="#0c0906" opacity=".55" d="M1252 721 L1255 709 L1258 721 Z"/><path fill="#0c0906" opacity=".55" d="M319 740 L322 725 L325 740 Z"/><path fill="#0c0906" opacity=".55" d="M268 605 L271 598 L274 605 Z"/><path fill="#0c0906" opacity=".55" d="M1330 626 L1333 611 L1336 626 Z"/><path fill="#0c0906" opacity=".55" d="M285 711 L288 701 L291 711 Z"/><path fill="#0c0906" opacity=".55" d="M432 607 L435 596 L438 607 Z"/><path fill="#0c0906" opacity=".55" d="M435 674 L438 659 L441 674 Z"/><path fill="#0c0906" opacity=".55" d="M492 683 L495 672 L498 683 Z"/><path fill="#0c0906" opacity=".55" d="M1114 707 L1117 698 L1120 707 Z"/><path fill="#0c0906" opacity=".55" d="M124 690 L127 676 L130 690 Z"/><path fill="#0c0906" opacity=".55" d="M1194 732 L1197 719 L1200 732 Z"/><path fill="#0c0906" opacity=".55" d="M1027 633 L1030 618 L1033 633 Z"/><path fill="#0c0906" opacity=".55" d="M310 734 L313 719 L316 734 Z"/><path fill="#0c0906" opacity=".55" d="M38 712 L41 703 L44 712 Z"/><path fill="#0c0906" opacity=".55" d="M1246 601 L1249 592 L1252 601 Z"/><path fill="#0c0906" opacity=".55" d="M352 636 L355 622 L358 636 Z"/><path fill="#0c0906" opacity=".55" d="M1267 630 L1270 615 L1273 630 Z"/><path fill="#0c0906" opacity=".55" d="M126 683 L129 668 L132 683 Z"/><path fill="#0c0906" opacity=".55" d="M1086 742 L1089 728 L1092 742 Z"/><path fill="#0c0906" opacity=".55" d="M217 743 L220 736 L223 743 Z"/><path fill="#0c0906" opacity=".55" d="M508 648 L511 637 L514 648 Z"/><path fill="#0c0906" opacity=".55" d="M86 625 L89 610 L92 625 Z"/><path fill="#0c0906" opacity=".55" d="M926 743 L929 736 L932 743 Z"/><path fill="#0c0906" opacity=".55" d="M129 713 L132 701 L135 713 Z"/><path fill="#0c0906" opacity=".55" d="M1254 729 L1257 713 L1260 729 Z"/><path fill="#0c0906" opacity=".55" d="M1048 651 L1051 640 L1054 651 Z"/><path fill="#0c0906" opacity=".55" d="M926 730 L929 715 L932 730 Z"/><path fill="#0c0906" opacity=".55" d="M979 729 L982 719 L985 729 Z"/><path fill="#0c0906" opacity=".55" d="M1071 666 L1074 651 L1077 666 Z"/><path fill="#0c0906" opacity=".55" d="M414 714 L417 705 L420 714 Z"/><path fill="#0c0906" opacity=".55" d="M853 631 L856 618 L859 631 Z"/><path fill="#0c0906" opacity=".55" d="M905 680 L908 672 L911 680 Z"/><path fill="#0c0906" opacity=".55" d="M492 709 L495 701 L498 709 Z"/><path fill="#0c0906" opacity=".55" d="M435 677 L438 669 L441 677 Z"/><path fill="#0c0906" opacity=".55" d="M316 693 L319 684 L322 693 Z"/><path fill="#0c0906" opacity=".55" d="M518 635 L521 621 L524 635 Z"/><path fill="#0c0906" opacity=".55" d="M449 624 L452 611 L455 624 Z"/><path fill="#0c0906" opacity=".55" d="M997 641 L1000 631 L1003 641 Z"/><path fill="#0c0906" opacity=".55" d="M330 710 L333 695 L336 710 Z"/><path fill="#0c0906" opacity=".55" d="M827 686 L830 673 L833 686 Z"/><path fill="#0c0906" opacity=".55" d="M400 691 L403 679 L406 691 Z"/><path fill="#0c0906" opacity=".55" d="M188 693 L191 686 L194 693 Z"/><path fill="#0c0906" opacity=".55" d="M692 741 L695 727 L698 741 Z"/><path fill="#0c0906" opacity=".55" d="M902 604 L905 591 L908 604 Z"/><path fill="#0c0906" opacity=".55" d="M678 732 L681 716 L684 732 Z"/><path fill="#0c0906" opacity=".55" d="M605 731 L608 723 L611 731 Z"/><path fill="#0c0906" opacity=".55" d="M231 658 L234 650 L237 658 Z"/><path fill="#0c0906" opacity=".55" d="M172 667 L175 656 L178 667 Z"/><path fill="#0c0906" opacity=".55" d="M81 646 L84 635 L87 646 Z"/><path fill="#0c0906" opacity=".55" d="M265 708 L268 697 L271 708 Z"/><path fill="#0c0906" opacity=".55" d="M831 638 L834 623 L837 638 Z"/><path fill="#0c0906" opacity=".55" d="M1054 746 L1057 732 L1060 746 Z"/><path fill="#0c0906" opacity=".55" d="M669 622 L672 611 L675 622 Z"/><path fill="#0c0906" opacity=".55" d="M117 646 L120 633 L123 646 Z"/><path fill="#0c0906" opacity=".55" d="M148 668 L151 661 L154 668 Z"/><path fill="#0c0906" opacity=".55" d="M1299 622 L1302 611 L1305 622 Z"/><path fill="#0c0906" opacity=".55" d="M171 656 L174 648 L177 656 Z"/><path fill="#0c0906" opacity=".55" d="M541 631 L544 617 L547 631 Z"/><path fill="#0c0906" opacity=".55" d="M23 686 L26 671 L29 686 Z"/><path fill="#0c0906" opacity=".55" d="M855 668 L858 652 L861 668 Z"/><path fill="#0c0906" opacity=".55" d="M264 611 L267 596 L270 611 Z"/><path fill="#0c0906" opacity=".55" d="M488 628 L491 619 L494 628 Z"/><path fill="#0c0906" opacity=".55" d="M536 612 L539 603 L542 612 Z"/><path fill="#0c0906" opacity=".55" d="M413 679 L416 668 L419 679 Z"/><path fill="#0c0906" opacity=".55" d="M1087 652 L1090 641 L1093 652 Z"/><path fill="#0c0906" opacity=".55" d="M912 728 L915 719 L918 728 Z"/><path fill="#0c0906" opacity=".55" d="M554 688 L557 681 L560 688 Z"/><path fill="#0c0906" opacity=".55" d="M512 609 L515 602 L518 609 Z"/><path fill="#0c0906" opacity=".55" d="M37 729 L40 714 L43 729 Z"/><path fill="#0c0906" opacity=".55" d="M388 731 L391 717 L394 731 Z"/><path fill="#0c0906" opacity=".55" d="M503 714 L506 706 L509 714 Z"/><path fill="#0c0906" opacity=".55" d="M1331 710 L1334 696 L1337 710 Z"/><path fill="#0c0906" opacity=".55" d="M1118 700 L1121 685 L1124 700 Z"/><path fill="#0c0906" opacity=".55" d="M630 655 L633 645 L636 655 Z"/><path fill="#0c0906" opacity=".55" d="M701 650 L704 641 L707 650 Z"/><path fill="#0c0906" opacity=".55" d="M828 688 L831 681 L834 688 Z"/><path fill="#0c0906" opacity=".55" d="M265 603 L268 595 L271 603 Z"/><path fill="#0c0906" opacity=".55" d="M1280 665 L1283 652 L1286 665 Z"/><path fill="#0c0906" opacity=".55" d="M334 614 L337 606 L340 614 Z"/><path fill="#0c0906" opacity=".55" d="M780 729 L783 718 L786 729 Z"/><path fill="#0c0906" opacity=".55" d="M1226 662 L1229 651 L1232 662 Z"/><path fill="#0c0906" opacity=".55" d="M92 717 L95 708 L98 717 Z"/><path fill="#0c0906" opacity=".55" d="M322 668 L325 654 L328 668 Z"/><path fill="#0c0906" opacity=".55" d="M7 667 L10 655 L13 667 Z"/><path fill="#0c0906" opacity=".55" d="M673 740 L676 728 L679 740 Z"/><path fill="#0c0906" opacity=".55" d="M500 608 L503 597 L506 608 Z"/><path fill="#0c0906" opacity=".55" d="M446 691 L449 682 L452 691 Z"/><path fill="#0c0906" opacity=".55" d="M2 685 L5 672 L8 685 Z"/><path fill="#0c0906" opacity=".55" d="M171 721 L174 710 L177 721 Z"/><path fill="#0c0906" opacity=".55" d="M1029 651 L1032 641 L1035 651 Z"/><path fill="#0c0906" opacity=".55" d="M1033 601 L1036 593 L1039 601 Z"/><path fill="#0c0906" opacity=".55" d="M541 622 L544 613 L547 622 Z"/><path fill="#0c0906" opacity=".55" d="M818 610 L821 597 L824 610 Z"/><path fill="#0c0906" opacity=".55" d="M46 676 L49 665 L52 676 Z"/><path fill="#0c0906" opacity=".55" d="M1289 659 L1292 651 L1295 659 Z"/><path fill="#0c0906" opacity=".55" d="M1199 735 L1202 726 L1205 735 Z"/><path fill="#0c0906" opacity=".55" d="M1221 699 L1224 687 L1227 699 Z"/><path fill="#0c0906" opacity=".55" d="M1012 638 L1015 627 L1018 638 Z"/><path fill="#0c0906" opacity=".55" d="M1267 637 L1270 630 L1273 637 Z"/><path fill="#0c0906" opacity=".55" d="M1050 709 L1053 694 L1056 709 Z"/><path fill="#0c0906" opacity=".55" d="M285 734 L288 719 L291 734 Z"/><path fill="#0c0906" opacity=".55" d="M1164 604 L1167 588 L1170 604 Z"/><path fill="#0c0906" opacity=".55" d="M1316 658 L1319 650 L1322 658 Z"/><path fill="#0c0906" opacity=".55" d="M63 610 L66 601 L69 610 Z"/><path fill="#0c0906" opacity=".55" d="M1304 692 L1307 684 L1310 692 Z"/><path fill="#0c0906" opacity=".55" d="M771 715 L774 700 L777 715 Z"/><path fill="#0c0906" opacity=".55" d="M103 604 L106 589 L109 604 Z"/><path fill="#0c0906" opacity=".55" d="M500 725 L503 714 L506 725 Z"/><path fill="#0c0906" opacity=".55" d="M6 716 L9 708 L12 716 Z"/><path fill="#0c0906" opacity=".55" d="M1030 737 L1033 729 L1036 737 Z"/><path fill="#0c0906" opacity=".55" d="M1077 616 L1080 602 L1083 616 Z"/><path fill="#0c0906" opacity=".55" d="M516 619 L519 608 L522 619 Z"/><path fill="#0c0906" opacity=".55" d="M480 652 L483 642 L486 652 Z"/><path fill="#0c0906" opacity=".55" d="M1331 717 L1334 703 L1337 717 Z"/><path fill="#0c0906" opacity=".55" d="M783 619 L786 605 L789 619 Z"/><path fill="#0c0906" opacity=".55" d="M588 611 L591 595 L594 611 Z"/><path fill="#0c0906" opacity=".55" d="M1295 650 L1298 642 L1301 650 Z"/><path fill="#0c0906" opacity=".55" d="M1228 637 L1231 625 L1234 637 Z"/><path fill="#0c0906" opacity=".55" d="M520 677 L523 661 L526 677 Z"/><path fill="#0c0906" opacity=".55" d="M1162 634 L1165 627 L1168 634 Z"/><path fill="#0c0906" opacity=".55" d="M987 615 L990 601 L993 615 Z"/><path fill="#0c0906" opacity=".55" d="M550 625 L553 615 L556 625 Z"/><path fill="#0c0906" opacity=".55" d="M1002 674 L1005 659 L1008 674 Z"/><path fill="#0c0906" opacity=".55" d="M584 718 L587 704 L590 718 Z"/><path fill="#0c0906" opacity=".55" d="M955 630 L958 615 L961 630 Z"/><path fill="#0c0906" opacity=".55" d="M408 679 L411 671 L414 679 Z"/><path fill="#0c0906" opacity=".55" d="M968 604 L971 593 L974 604 Z"/><path fill="#0c0906" opacity=".55" d="M939 619 L942 604 L945 619 Z"/><path fill="#0c0906" opacity=".55" d="M920 668 L923 655 L926 668 Z"/><path fill="#0c0906" opacity=".55" d="M429 653 L432 645 L435 653 Z"/><path fill="#0c0906" opacity=".55" d="M1190 623 L1193 614 L1196 623 Z"/><path fill="#0c0906" opacity=".55" d="M1073 667 L1076 655 L1079 667 Z"/><path fill="#0c0906" opacity=".55" d="M271 730 L274 719 L277 730 Z"/><path fill="#0c0906" opacity=".55" d="M230 693 L233 683 L236 693 Z"/><path fill="#0c0906" opacity=".55" d="M1019 724 L1022 711 L1025 724 Z"/><path fill="#0c0906" opacity=".55" d="M50 640 L53 633 L56 640 Z"/><path fill="#0c0906" opacity=".55" d="M1006 715 L1009 702 L1012 715 Z"/><path fill="#0c0906" opacity=".55" d="M618 636 L621 623 L624 636 Z"/><path fill="#0c0906" opacity=".55" d="M704 696 L707 684 L710 696 Z"/><path fill="#0c0906" opacity=".55" d="M247 684 L250 677 L253 684 Z"/><path fill="#0c0906" opacity=".55" d="M664 686 L667 673 L670 686 Z"/><path fill="#0c0906" opacity=".55" d="M245 650 L248 643 L251 650 Z"/><path fill="#0c0906" opacity=".55" d="M593 664 L596 652 L599 664 Z"/><path fill="#0c0906" opacity=".55" d="M133 700 L136 687 L139 700 Z"/><path fill="#0c0906" opacity=".55" d="M1206 619 L1209 607 L1212 619 Z"/><path fill="#0c0906" opacity=".55" d="M876 670 L879 663 L882 670 Z"/><path fill="#0c0906" opacity=".55" d="M574 626 L577 619 L580 626 Z"/><path fill="#0c0906" opacity=".55" d="M584 638 L587 628 L590 638 Z"/><path fill="#0c0906" opacity=".55" d="M544 711 L547 696 L550 711 Z"/><path fill="#0c0906" opacity=".55" d="M646 648 L649 636 L652 648 Z"/><path fill="#0c0906" opacity=".55" d="M876 607 L879 594 L882 607 Z"/><path fill="#0c0906" opacity=".55" d="M1134 740 L1137 730 L1140 740 Z"/><path fill="#0c0906" opacity=".55" d="M165 612 L168 599 L171 612 Z"/><path fill="#0c0906" opacity=".55" d="M923 635 L926 624 L929 635 Z"/><path fill="#0c0906" opacity=".55" d="M994 612 L997 597 L1000 612 Z"/><path fill="#0c0906" opacity=".55" d="M260 643 L263 629 L266 643 Z"/><path fill="#0c0906" opacity=".55" d="M849 687 L852 676 L855 687 Z"/><path fill="#0c0906" opacity=".55" d="M609 665 L612 654 L615 665 Z"/><path fill="#0c0906" opacity=".55" d="M831 661 L834 650 L837 661 Z"/><path fill="#0c0906" opacity=".55" d="M989 742 L992 729 L995 742 Z"/><path fill="#0c0906" opacity=".55" d="M245 642 L248 633 L251 642 Z"/><path fill="#0c0906" opacity=".55" d="M153 653 L156 638 L159 653 Z"/>
<radialGradient id="vig" cx=".5" cy=".42" r=".85"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".42"/></radialGradient><rect width="1344" height="756" fill="url(#vig)"/><rect width="1344" height="756" filter="url(#grain)" opacity=".06"/>
</svg>"##;

/// شعار ONYX RUST (ONYX أبيض + RUST على حبة ذهبية +
/// معيّن) — مصدر واحد لصفحات البداية وكلمات المرور.
pub(crate) fn brand_html() -> &'static str {
    "<div class=\"brand\"><span dir=\"ltr\">ONYX<span class=\"rust\">RUST</span><span class=\"diamond\">◆</span></span></div>"
}

/// HTML صفحة البداية بلا بيانات حية: widgets ظاهرة
/// وإحصاء صفر حقيقي وساعة مخفية حتى يمدها المضيف.
#[must_use]
pub fn render_start_page_html(shortcuts: &[Shortcut]) -> String {
    render_start_page_html_with(shortcuts, &NtpView::default())
}

/// HTML كاملة بذاتها (بلا سكربت/رابط/صورة خارجية؛
/// الخلفية SVG مولَّدة والأيقونة مضمَّنة). الاتجاه RTL
/// بخصائص منطقية: الشعار والإحصاء وTalk عند بداية
/// الاتجاه، وشرائح التخصيص عند نهايته، وتتكدس الزوايا
/// تحت 900px بدل التصادم.
#[must_use]
pub fn render_start_page_html_with(shortcuts: &[Shortcut], view: &NtpView<'_>) -> String {
    let mut tiles = String::new();
    if view.widgets.shortcuts {
        for shortcut in shortcuts {
            tiles.push_str(&format!(
                "<a class=\"tile\" href=\"{}\"><span class=\"icon\">{}</span>\
                 <span class=\"tile-title\">{}</span></a>",
                escape_html(shortcut.url),
                escape_html(&shortcut.title.chars().take(1).collect::<String>()),
                escape_html(shortcut.title),
            ));
        }
        tiles.push_str(
            "<a class=\"tile\" href=\"onyx://customize-shortcuts\">\
             <span class=\"icon\">+</span>\
             <span class=\"tile-title\">إضافة اختصار</span></a>",
        );
    }
    let clock = if view.widgets.clock && !view.clock.is_empty() {
        format!(
            "<section class=\"clock\" aria-label=\"الساعة\">\
             <div class=\"time\"><span class=\"digits\" dir=\"ltr\">{}</span>\
             <span class=\"period\">{}</span></div>\
             <div class=\"greeting\">{}</div><div class=\"rule\"></div></section>",
            escape_html(view.clock),
            escape_html(view.period),
            escape_html(view.greeting),
        )
    } else {
        String::new()
    };
    let (blocked, session, seconds) = view.stats;
    let stats = if view.widgets.stats {
        format!(
            "<section class=\"widget stats\" aria-label=\"إحصاء الحجب\">\
             <svg class=\"shield\" width=\"22\" height=\"22\" viewBox=\"0 0 24 24\" fill=\"none\" aria-hidden=\"true\"><path d=\"M12 3 L19 5.5 V11 C19 16 16 19.4 12 21 C8 19.4 5 16 5 11 V5.5 Z\" stroke=\"#ffcc00\" stroke-width=\"1.8\" stroke-linejoin=\"round\"/><path d=\"M8.8 11.6 L11 13.8 L15.4 9.4\" stroke=\"#ffcc00\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>\
             <div><strong>{blocked}</strong><span>إعلان/متعقّب محجوب</span></div>\
             <div><strong>{session}</strong><span>في هذه الجلسة</span></div>\
             <div><strong dir=\"ltr\">{seconds}s</strong>\
             <span>وقت محفوظ تقريبي</span></div></section>"
        )
    } else {
        String::new()
    };
    // ترتيب RTL كما في الصورة (الأول عند اليمين بين
    // الشرائح): خلفية تالية، إحصاء الحجب، الاختصارات،
    // الساعة، تخصيص.
    let customize = if view.widgets.customize {
        "<nav class=\"widget chips\" aria-label=\"تخصيص صفحة البداية\">\
         <a href=\"onyx://customize-background\">خلفية تالية</a>\
         <a href=\"onyx://customize-stats\"><i></i>إحصاء الحجب</a>\
         <a href=\"onyx://customize-shortcuts\"><i></i>الاختصارات</a>\
         <a href=\"onyx://customize-clock\"><i></i>الساعة</a>\
         <a href=\"onyx://customize\">تخصيص <b>✦</b></a></nav>"
            .to_owned()
    } else {
        String::new()
    };
    let talk = if view.widgets.talk {
        "<nav class=\"widget talk\" aria-label=\"مكالمات ONYX\">\
         <a href=\"onyx://services?service=talk\" aria-label=\"بدء مكالمة\">مكالمات <span dir=\"ltr\">Talk</span></a></nav>"
            .to_owned()
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name} — تبويب جديد</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #ffffff;
         font-family: system-ui, 'Noto Sans Arabic', sans-serif;
         background: #2a2019;
         display: flex; flex-direction: column; align-items: center;
         padding: 56px 24px 120px; position: relative; overflow-x: hidden; }}
  .bg {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1; }}
  .brand {{ position: absolute; top: 18px; inset-inline-start: 26px;
            font-weight: 800; letter-spacing: 3px; font-size: 16px;
            text-shadow: 0 1px 8px rgba(0,0,0,.55); }}
  .brand .diamond {{ color: {gold}; margin-inline-start: 7px; font-size: 12px; }}
  .brand .rust {{ background: {gold}; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  .clock {{ text-align: center; margin-top: 2vh; text-shadow: 0 2px 14px rgba(0,0,0,.45); }}
  .time {{ display: flex; direction: ltr; align-items: flex-end; justify-content: center; gap: 8px; }}
  .digits {{ font-size: 74px; font-weight: 300; line-height: 1; letter-spacing: 1px; }}
  .period {{ font-size: 24px; color: {gold}; font-weight: 700; line-height: 1.15; }}
  .greeting {{ font-size: 17px; margin-top: 12px; }}
  .rule {{ width: 34px; height: 2px; background: {gold};
           margin: 10px auto 0; border-radius: 2px; }}
  form {{ width: min(568px, 100%); margin-top: 32px; }}
  .search {{ display: flex; align-items: center; gap: 10px;
             height: 52px; padding: 0 20px;
             background: rgba(30,25,21,.78); border: 1px solid rgba(255,204,0,.45);
             border-radius: 26px; backdrop-filter: blur(6px);
             box-shadow: 0 8px 30px rgba(0,0,0,.35); }}
  .search:focus-within {{ border-color: {gold};
             box-shadow: 0 0 0 1px rgba(255,204,0,.55), 0 8px 30px rgba(0,0,0,.35); }}
  .search .lens {{ color: #d8cfc4; flex: none; }}
  input {{ flex: 1; min-width: 0; background: transparent; color: #ffffff;
           border: 0; outline: none; font-size: 15px; font-family: inherit; }}
  input::placeholder {{ color: #cfc6ba; }}
  .tiles {{ margin-top: 36px; display: flex; flex-wrap: wrap;
            justify-content: center; gap: 12px; max-width: 760px; }}
  .tile {{ width: 72px; color: #ffffff; text-decoration: none;
           display: flex; flex-direction: column; align-items: center;
           gap: 9px; font-size: 13px; text-shadow: 0 1px 6px rgba(0,0,0,.6); }}
  .tile .icon {{ width: 58px; height: 58px; display: grid;
           place-items: center; font-size: 25px; font-weight: 700;
           color: #f5c542; background: rgba(30,24,18,.80);
           border: 1px solid rgba(255,204,0,.30); border-radius: 15px;
           backdrop-filter: blur(6px); box-shadow: 0 6px 20px rgba(0,0,0,.35); }}
  .tile:hover .icon {{ border-color: {gold}; }}
  .tile-title {{ max-width: 84px; white-space: nowrap;
           overflow: hidden; text-overflow: ellipsis; }}
  .widget {{ position: absolute; bottom: 24px; }}
  .stats {{ inset-inline-start: 24px; width: min(505px, calc(100vw - 48px));
           display: flex; align-items: center; padding: 12px 18px;
           background: rgba(26,20,16,.78); border: 1px solid rgba(255,204,0,.28);
           border-radius: 15px; backdrop-filter: blur(8px);
           box-shadow: 0 8px 30px rgba(0,0,0,.35); }}
  .stats .shield {{ flex: none; margin-inline-end: 6px; }}
  .stats div {{ flex: 1; text-align: center; padding: 0 12px; }}
  .stats div + div {{ border-inline-start: 1px solid rgba(255,255,255,.16); }}
  .stats strong {{ display: block; font-size: 23px; line-height: 1.15; }}
  .stats span {{ color: #e3d9cc; font-size: 12px; white-space: nowrap; }}
  .chips {{ inset-inline-end: 24px; display: flex; flex-wrap: wrap;
           justify-content: flex-end; gap: 8px; max-width: 52vw; }}
  .chips a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 8px 15px; border: 1px solid rgba(255,255,255,.22);
           border-radius: 999px; background: rgba(20,17,14,.72);
           backdrop-filter: blur(8px); display: inline-flex;
           align-items: center; gap: 7px; }}
  .chips a:hover {{ border-color: {gold}; }}
  .chips i {{ width: 6px; height: 6px; border-radius: 50%;
           background: {gold}; flex: none; }}
  .chips b {{ color: {gold}; font-weight: 400; }}
  .talk {{ inset-inline-start: 24px; bottom: 104px; }}
  .talk a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 8px 16px; border: 1px solid rgba(255,255,255,.22);
           border-radius: 999px; background: rgba(20,17,14,.72);
           backdrop-filter: blur(8px); display: inline-block; }}
  .talk a:hover {{ border-color: {gold}; }}
  @media (max-width: 899px) {{
    body {{ padding-bottom: 40px; }}
    .widget {{ position: static; margin-top: 26px; }}
    .chips {{ justify-content: center; max-width: 100%; }}
    .stats {{ width: 100%; }}
  }}
</style>
</head>
<body>
  {bg}
  {brand}
  {clock}
  <form action="onyx://search" method="get" role="search">
    <div class="search"><svg class="lens" width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5 L21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
    <input name="q" type="search" placeholder="ابحث أو اكتب عنوان URL" autofocus
           aria-label="ابحث أو اكتب عنوان URL"></div>
  </form>
  <nav class="tiles" aria-label="اختصارات">{tiles}</nav>
  {stats}
  {talk}
  {customize}
</body>
</html>
"#,
        name = theme::PRODUCT_NAME,
        gold = theme::ACCENT.css(),
        favicon = FAVICON_PNG_B64,
        bg = BACKGROUND_SVG,
        brand = brand_html(),
        clock = clock,
        tiles = tiles,
        stats = stats,
        talk = talk,
        customize = customize,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_page_mirrors_approved_image_own_identity() {
        let html = render_start_page_html(&NTP_SHORTCUTS);
        // هوية ONYX RUST وحدها: لا متصفح/محرك آخر.
        assert!(html.contains("ONYX") && html.contains("RUST"));
        for foreign in ["Chrome", "Brave", "Google", "chrome://"] {
            assert!(!html.contains(foreign), "{foreign}");
        }
        // أيقونة التبويب علامتنا المعتمدة مضمَّنة.
        assert!(html.contains("rel=\"icon\""));
        assert!(html.contains("data:image/png;base64,iVBOR"));
        // خلفية جبلية غروب مولَّدة، لا صورة خارجية/سكربت.
        assert!(html.contains("class=\"bg\""));
        assert!(html.contains("#e8a558"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("http://"));
        // قياسات الصورة: بحث 568×52 وبلاطة أيقونة 58.
        assert!(html.contains("min(568px, 100%)"));
        assert!(html.contains("height: 52px"));
        assert!(html.contains("width: 58px; height: 58px"));
        // اختصارات الصورة + إضافة، وwidgets كلها.
        for title in ["YouTube", "GitHub", "Wikipedia", "إضافة اختصار"] {
            assert!(html.contains(title), "{title}");
        }
        for label in [
            "تخصيص",
            "الساعة",
            "الاختصارات",
            "إحصاء الحجب",
            "خلفية تالية",
            "مكالمات",
            "Talk",
        ] {
            assert!(html.contains(label), "{label}");
        }
        // ساعة بلا بيانات غائبة (لا وهم).
        assert!(!html.contains("class=\"clock\""));
        // لا ادعاء سرعة/خفة قبل قياس.
        assert!(!html.contains("أسرع") && !html.contains("أخف"));
    }

    #[test]
    fn widgets_toggle_and_clock_from_host() {
        let view = NtpView {
            clock: "05:16",
            period: "م",
            greeting: "نهارك سعيد",
            stats: (0, 0, 0),
            widgets: NtpWidgets::default(),
        };
        let html = render_start_page_html_with(&NTP_SHORTCUTS, &view);
        assert!(html.contains("05:16") && html.contains("نهارك سعيد"));
        assert!(html.contains("<strong>0</strong>"));
        assert!(html.contains("0s"));
        let off = NtpView {
            widgets: NtpWidgets {
                clock: false,
                shortcuts: false,
                stats: false,
                customize: false,
                talk: false,
            },
            ..view
        };
        let html = render_start_page_html_with(&NTP_SHORTCUTS, &off);
        assert!(!html.contains("class=\"clock\""));
        assert!(!html.contains("إحصاء الحجب"));
        assert!(!html.contains("إضافة اختصار"));
        assert!(!html.contains("مكالمات"));
        assert!(html.contains("inset-inline-start"));
        assert!(html.contains("@media (max-width: 899px)"));
    }

    #[test]
    fn shortcut_text_is_escaped() {
        let evil = [Shortcut {
            title: "<b>&\"x\"",
            url: "https://example.com/?a=1&b=2",
        }];
        let html = render_start_page_html(&evil);
        assert!(!html.contains("<b>&\"x\""));
        assert!(html.contains("&lt;b&gt;&amp;&quot;x&quot;"));
        assert!(html.contains("a=1&amp;b=2"));
    }
}
