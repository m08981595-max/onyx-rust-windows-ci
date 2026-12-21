//! Farbling البصمة — مقابلنا المحلي (موجة 14د).
//!
//! الفجوة التي يسدّها: مستوى farbling كان يُحسَب
//! (`get_farbling_level` في `site` و`SiteShields::
//! farbling_level`) ويُعرَض في اللوحة، لكن لا شيء كان
//! يُحقَن في الصفحة أصلًا — بصمة Standard عندنا كانت
//! اسمًا بلا أثر. هنا خطة farbling حتمية لكل أصل
//! وحقن JS يطبّقها قبل سكربتات الصفحة.
//!
//! حدود الأمانة مقابل Brave: في brave-core الـfarbling
//! داخل طبقة Chromium/renderer (غير موجودة في اللقطة
//! إلا `farbling_prng.h` وهو alias لـ
//! `absl::random_internal::randen_engine<uint64_t>` و
//! `FarblingLevel`/`FarblingToken` في الـmojom). فهذا
//! ليس ترجمة حرفية لRenderer Brave ولا يدّعيها: هو
//! مقابلنا المحلي بنفس المستويات الثلاثة المترجمة
//! (`Off`/`Balanced`/`Maximum`) ونفس فكرة البذرة
//! الحتمية لكل أصل من token، منفَّذًا بحقن JS عند حدّ
//! المضيف الذي نملكه. البذرة: نفس الأصل + نفس الـtoken
//! = نفس التشويش (فلا يتغيّر بين قراءات الصفحة الواحدة
//! فينكشف)، وأصل آخر أو token آخر = تشويش مختلف (فلا
//! يصلح معرّفًا عبر المواقع). الـtoken الافتراضي صفر
//! عند غياب token جلسة من المضيف — حدّ موثق: التشويش
//! حينها ثابت عبر الجلسات لهذا الأصل، والمضيف يمرّر
//! token جلسته عبر `farbling_js_with_token` ليقطع ذلك.
//!
//! ما يفعله كل مستوى عندنا:
//! - `Off`: لا حقن إطلاقًا (سلسلة فارغة).
//! - `Balanced` (Standard في اللوحة): تشويش ±1 حتمي
//!   متناثر على قراءة Canvas (`getImageData`)، ضجيج
//!   صوتي ضئيل حتمي على `AnalyserNode`
//!   (`getFloatFrequencyData`)، وإخفاء بائع/عارض WebGL
//!   غير المقنّع (`UNMASKED_VENDOR/RENDERER_WEBGL`)
//!   خلف قيم عامة.
//! - `Maximum` (Strict): ما سبق + تثبيت
//!   `navigator.hardwareConcurrency` و`deviceMemory`
//!   على قيم شائعة، وتشويش `toDataURL` نفسه (نسخة
//!   مشوّشة لا الأصل)، وإخفاء امتداد
//!   `WEBGL_debug_renderer_info` من `getExtension`.
//!
//! كل قطعة JS داخل try/catch وحدها: فشل قطعة لا يكسر
//! الصفحة ولا بقية القطع. العلامة
//! `window.__onyx_farbling` تحمل المستوى للفحص.

use crate::{FarblingLevel, FarblingToken};

/// بذرة farbling لأصل: FNV-1a على المضيف بحروف صغيرة
/// ثم خلط splitmix64 مع مكوّنَي الـtoken. حتمية تمامًا:
/// لا ساعة ولا عشوائية نظام هنا (العشوائية مسؤولية
/// المضيف في توليد الـtoken، كما في الأصل).
pub fn farbling_seed(origin_host: &str, token: FarblingToken) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in origin_host.bytes() {
        hash ^= u64::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut state = hash ^ token.0[0].wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ token.0[1];
    // splitmix64 finalizer: توزيع البتات قبل الاستعمال بذرةً.
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    state ^ (state >> 31)
}

/// خطة farbling محسومة لأصل واحد: كل ما يحتاجه الحقن
/// والمضيف للعرض/الفحص، بلا JS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FarblingPlan {
    pub level: FarblingLevel,
    pub seed: u64,
    /// إزاحة قناة لون قصوى (±) في تشويش Canvas.
    pub canvas_channel_delta: i32,
    /// سعة ضجيج الصوت القصوى (dB) في قراءة المحلّل.
    pub audio_noise_amplitude: f32,
    pub mask_webgl_renderer: bool,
    pub hide_webgl_debug_extension: bool,
    pub farble_canvas_data_url: bool,
    /// قيمة مثبّتة عند Maximum فقط.
    pub hardware_concurrency: Option<u32>,
    /// قيمة مثبّتة عند Maximum فقط (GB كما `deviceMemory`).
    pub device_memory_gb: Option<u32>,
}

/// حسم خطة أصل من مستواه المترجم وtoken الجلسة.
pub fn farbling_plan(
    level: FarblingLevel,
    origin_host: &str,
    token: FarblingToken,
) -> FarblingPlan {
    let seed = farbling_seed(origin_host, token);
    match level {
        FarblingLevel::Off => FarblingPlan {
            level,
            seed,
            canvas_channel_delta: 0,
            audio_noise_amplitude: 0.0,
            mask_webgl_renderer: false,
            hide_webgl_debug_extension: false,
            farble_canvas_data_url: false,
            hardware_concurrency: None,
            device_memory_gb: None,
        },
        FarblingLevel::Balanced => FarblingPlan {
            level,
            seed,
            canvas_channel_delta: 1,
            audio_noise_amplitude: 0.0001,
            mask_webgl_renderer: true,
            hide_webgl_debug_extension: false,
            farble_canvas_data_url: false,
            hardware_concurrency: None,
            device_memory_gb: None,
        },
        FarblingLevel::Maximum => FarblingPlan {
            level,
            seed,
            canvas_channel_delta: 1,
            audio_noise_amplitude: 0.0001,
            mask_webgl_renderer: true,
            hide_webgl_debug_extension: true,
            farble_canvas_data_url: true,
            hardware_concurrency: Some(4),
            device_memory_gb: Some(8),
        },
    }
}

/// JS حقن farbling بخطة محسومة. `Off` = سلسلة فارغة
/// (لا علامة ولا أثر في الصفحة).
pub fn farbling_js(plan: &FarblingPlan) -> String {
    if plan.level == FarblingLevel::Off {
        return String::new();
    }
    let level_name = match plan.level {
        FarblingLevel::Balanced => "balanced",
        FarblingLevel::Maximum => "maximum",
        FarblingLevel::Off => unreachable!("Off returned above"),
    };
    // البذرة تُمرَّر 32 بت للـJS (mulberry32)؛ النصف
    // الآخر يحرّك تتابع الضجيج الصوتي حتى لا يتطابق
    // نمطا Canvas والصوت من بذرة واحدة ظاهرة.
    let seed_js = (plan.seed & 0xffff_ffff) as u32;
    let audio_seed_js = (plan.seed >> 32) as u32;
    let mut js = format!(
        "window.__onyx_farbling=\"{level_name}\";\
         var __onyxFarbSeed={seed_js};\
         function __onyxFarbRand(a){{a|=0;a=a+0x6D2B79F5|0;var t=Math.imul(a^a>>>15,1|a);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296;}}\n"
    );
    // Canvas: تشويش ±1 متناثر حتمي على getImageData.
    // الفهرس وحده يقرر: نفس البكسل نفس الإزاحة في كل
    // قراءة، فقراءتان متتاليتان متطابقتان كما الأصل
    // غير المشوّش ظاهريًا.
    js += "try{var __onyxOrigGetImageData=CanvasRenderingContext2D.prototype.getImageData;\
           CanvasRenderingContext2D.prototype.getImageData=function(x,y,w,h){var img=__onyxOrigGetImageData.call(this,x,y,w,h);\
           try{var d=img.data;for(var i=0;i<d.length;i+=4){var r=__onyxFarbRand(__onyxFarbSeed+i);\
           if(r<0.01){d[i]=Math.max(0,Math.min(255,d[i]+(r<0.005?-1:1)));}\
           var g=__onyxFarbRand(__onyxFarbSeed+i+1);if(g<0.01){d[i+1]=Math.max(0,Math.min(255,d[i+1]+(g<0.005?-1:1)));}\
           var b=__onyxFarbRand(__onyxFarbSeed+i+2);if(b<0.01){d[i+2]=Math.max(0,Math.min(255,d[i+2]+(b<0.005?-1:1)));}}}catch(e){}return img;};}catch(e){}\n";
    // صوت: ضجيج ضئيل حتمي على قراءة المحلّل.
    js += &format!(
        "try{{var __onyxAudioSeed={audio_seed_js};\
         var __onyxOrigFreq=AnalyserNode.prototype.getFloatFrequencyData;\
         AnalyserNode.prototype.getFloatFrequencyData=function(arr){{__onyxOrigFreq.call(this,arr);\
         try{{for(var i=0;i<arr.length;i++){{if(isFinite(arr[i])){{arr[i]+=(__onyxFarbRand(__onyxAudioSeed+i)-0.5)*{amp};}}}}}}catch(e){{}}}};}}catch(e){{}}\n",
        amp = plan.audio_noise_amplitude * 2.0
    );
    if plan.mask_webgl_renderer {
        // 37445/37446 = UNMASKED_VENDOR/RENDERER_WEBGL.
        js += "try{[WebGLRenderingContext,window.WebGL2RenderingContext].forEach(function(C){if(!C)return;\
               var orig=C.prototype.getParameter;C.prototype.getParameter=function(p){\
               if(p===37445)return 'WebKit';if(p===37446)return 'WebKit WebGL';return orig.call(this,p);};});}catch(e){}\n";
    }
    if plan.hide_webgl_debug_extension {
        js += "try{[WebGLRenderingContext,window.WebGL2RenderingContext].forEach(function(C){if(!C)return;\
               var orig=C.prototype.getExtension;C.prototype.getExtension=function(name){\
               if(name==='WEBGL_debug_renderer_info')return null;return orig.call(this,name);};});}catch(e){}\n";
    }
    if plan.farble_canvas_data_url {
        // Maximum: toDataURL من نسخة مشوّشة عبر
        // getImageData المشوّش أعلاه، لا من الأصل.
        js += "try{var __onyxOrigToDataURL=HTMLCanvasElement.prototype.toDataURL;\
               HTMLCanvasElement.prototype.toDataURL=function(){try{var c=document.createElement('canvas');\
               c.width=this.width;c.height=this.height;var ctx=c.getContext('2d');\
               ctx.drawImage(this,0,0);var img=ctx.getImageData(0,0,c.width,c.height);ctx.putImageData(img,0,0);\
               return __onyxOrigToDataURL.apply(c,arguments);}catch(e){return __onyxOrigToDataURL.apply(this,arguments);}};}catch(e){}\n";
    }
    if let Some(cores) = plan.hardware_concurrency {
        js += &format!(
            "try{{Object.defineProperty(navigator,'hardwareConcurrency',{{value:{cores}}});}}catch(e){{}}\n"
        );
    }
    if let Some(memory) = plan.device_memory_gb {
        js += &format!(
            "try{{Object.defineProperty(navigator,'deviceMemory',{{value:{memory}}});}}catch(e){{}}\n"
        );
    }
    js
}

/// حقن farbling لمستوى وأصل وtoken جلسة في خطوة واحدة
/// (مستدعي المضيف/التنقّل).
pub fn farbling_js_with_token(
    level: FarblingLevel,
    origin_host: &str,
    token: FarblingToken,
) -> String {
    farbling_js(&farbling_plan(level, origin_host, token))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: FarblingToken = FarblingToken([0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210]);

    #[test]
    fn seed_is_deterministic_per_origin_and_token() {
        assert_eq!(
            farbling_seed("example.com", TOKEN),
            farbling_seed("EXAMPLE.com", TOKEN),
            "حروف المضيف الكبيرة لا تغيّر البذرة"
        );
        assert_ne!(
            farbling_seed("example.com", TOKEN),
            farbling_seed("other.example", TOKEN),
            "أصل آخر = تشويش آخر فلا معرّف عبر المواقع"
        );
        assert_ne!(
            farbling_seed("example.com", TOKEN),
            farbling_seed("example.com", FarblingToken([0, 0])),
            "token جلسة آخر = تشويش آخر"
        );
    }

    #[test]
    fn off_plan_and_js_are_empty() {
        let plan = farbling_plan(FarblingLevel::Off, "example.com", TOKEN);
        assert_eq!(plan.canvas_channel_delta, 0);
        assert!(!plan.mask_webgl_renderer);
        assert_eq!(farbling_js(&plan), "");
        assert_eq!(
            farbling_js_with_token(FarblingLevel::Off, "example.com", TOKEN),
            ""
        );
    }

    #[test]
    fn balanced_js_farbles_canvas_audio_webgl_only() {
        let js = farbling_js_with_token(FarblingLevel::Balanced, "example.com", TOKEN);
        assert!(js.contains("__onyx_farbling=\"balanced\""), "{js}");
        assert!(js.contains("getImageData"), "{js}");
        assert!(js.contains("getFloatFrequencyData"), "{js}");
        assert!(js.contains("37446"), "{js}");
        // Balanced لا يثبّت عتادًا ولا يخفي الامتداد.
        assert!(!js.contains("hardwareConcurrency"), "{js}");
        assert!(!js.contains("WEBGL_debug_renderer_info"), "{js}");
        assert!(!js.contains("toDataURL"), "{js}");
    }

    #[test]
    fn maximum_js_is_balanced_superset() {
        let balanced = farbling_js_with_token(FarblingLevel::Balanced, "example.com", TOKEN);
        let maximum = farbling_js_with_token(FarblingLevel::Maximum, "example.com", TOKEN);
        assert!(maximum.contains("__onyx_farbling=\"maximum\""), "{maximum}");
        for needle in [
            "getImageData",
            "getFloatFrequencyData",
            "37446",
            "WEBGL_debug_renderer_info",
            "toDataURL",
            "hardwareConcurrency",
            "deviceMemory",
        ] {
            assert!(maximum.contains(needle), "maximum missing {needle}");
        }
        assert!(maximum.len() > balanced.len());
        let plan = farbling_plan(FarblingLevel::Maximum, "example.com", TOKEN);
        assert_eq!(plan.hardware_concurrency, Some(4));
        assert_eq!(plan.device_memory_gb, Some(8));
    }

    #[test]
    fn js_seed_differs_across_origins() {
        let a = farbling_js_with_token(FarblingLevel::Balanced, "a.example", TOKEN);
        let b = farbling_js_with_token(FarblingLevel::Balanced, "b.example", TOKEN);
        assert_ne!(a, b);
        // نفس الأصل والtoken: حقن متطابق حرفيًا.
        assert_eq!(
            a,
            farbling_js_with_token(FarblingLevel::Balanced, "a.example", TOKEN)
        );
    }
}
