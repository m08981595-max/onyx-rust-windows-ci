// TEAM28: كود عبد الله نفسه حرفيًا (onyx-browser-ui.html)
// مضمّن كما هو بلا تعديل حرف واحد؛ الجسر JS يُحقن
// وقت التحميل من المضيف ولا يغيّر هذا النص.
// المصدر: ~/workspace/user/files/onyx-browser-ui.html
// sha256=33fd5522585a660710574cbe6e9d48b001c1a39f0386fffd6870bfa4e51ca055 bytes=12286
// إعادة التوليد: python3 gen-chrome-ui.py <المسار>
#pragma once
namespace onyx::chrome_ui {
inline const char kHtml[] = R"ONYXHTML(<!DOCTYPE html>
<html lang="ar">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Onyx Rust – Browser Chrome</title>
<style>
  :root{
    --cream:#efe4c4;
    --cream-dim:#b9a97f;
    --gold:#f5c23d;
    --tabbar-1:#2e2412;
    --tabbar-2:#241b0d;
    --font:"Segoe UI","Noto Sans Arabic","Tajawal",Tahoma,Arial,sans-serif;
  }
  *{box-sizing:border-box;margin:0;padding:0}
  html,body{background:#141109}
  body{font-family:var(--font);padding-top:0}

  .browser{
    position:relative;width:100%;max-width:1344px;margin:0 auto;
    color:var(--cream);user-select:none;-webkit-user-select:none;overflow:hidden;
  }

  /* ───────── Icons ───────── */
  .i{width:100%;height:100%;fill:none;stroke:currentColor;stroke-width:2.2;
     stroke-linecap:round;stroke-linejoin:round;display:block}
  button{font:inherit;color:inherit;background:none;border:0;cursor:pointer;
         display:grid;place-items:center;outline:none}

  /* ───────── Tab bar ───────── */
  .tabbar{
    position:relative;height:92px;padding:6px 34px 0 0;display:flex;align-items:stretch;
    background:
      radial-gradient(190px 70px at 47.5% 58%, rgba(214,160,52,.16), transparent 72%),
      radial-gradient(190px 70px at 69.5% 58%, rgba(214,160,52,.16), transparent 72%),
      linear-gradient(180deg,var(--tabbar-1) 0%,var(--tabbar-2) 100%);
  }
  .tabbar::before{              /* thin gold strip on very top */
    content:"";position:absolute;left:0;right:0;top:0;height:6px;
    background:linear-gradient(90deg,#8f7b4c 0%,#d8c79c 28%,#cbb887 60%,#a69160 100%);
  }

  /* window controls */
  .wc{flex:0 0 400px;display:flex;align-items:center;padding-left:18px}
  .wc button{width:44px;height:44px;color:#eadfbd}
  .wc button svg{width:24px;height:24px;stroke-width:2.4}
  .wc button + button{margin-left:28px}
  .wc .plus{margin-left:39px !important}
  .wc .plus svg{width:30px;height:30px;stroke-width:2.6}

  /* tabs (RTL) */
  .tabs{flex:1;direction:rtl;display:flex;gap:10px;height:74px;align-self:flex-end;margin-right:20px}
  .tab{
    position:relative;display:flex;align-items:center;direction:rtl;
    padding:0 16px;border-radius:22px 22px 0 0;white-space:nowrap;
    font-size:25px;font-weight:500;color:#e2c98a;
    background:radial-gradient(70px 40px at calc(100% - 28px) 50%, rgba(214,160,52,.14), transparent 100%);
  }
  .tab:nth-child(1){flex:298 1 0}
  .tab:nth-child(2){flex:275 1 0}
  .tab:nth-child(3){flex:265 1 0;color:#bda878}
  .tab .ico{flex:none;width:26px;height:26px;color:var(--gold);
            filter:drop-shadow(0 0 6px rgba(245,194,61,.65))}
  .tab .label{flex:1;text-align:center}
  .tab .close{flex:none;width:22px;height:22px;color:#b3a47c;opacity:.95}
  .tab .close svg{stroke-width:2.2}
  .tab:nth-child(3) .close{color:#a09270}
  .tab:nth-child(2)::after{     /* separator */
    content:"";position:absolute;left:0;top:20px;bottom:18px;width:1px;
    background:rgba(205,175,105,.38);
  }

  .tab.active{
    color:#fff3d4;text-shadow:0 1px 2px rgba(0,0,0,.25);
    background:linear-gradient(180deg,#c5a76c 0%,#b3965d 45%,#9d8449 100%);
    box-shadow:0 -2px 16px rgba(224,180,90,.20), inset 0 1px 0 rgba(255,241,205,.38);
  }
  .tab.active .ico{color:#efe7d3;filter:none}
  .tab.active .label{transform:translateX(-14px)}
  .tab.active .close{opacity:0;color:#4a3b1c}
  .tab.active:hover .close{opacity:1}

  .tabs-menu{
    flex:none;align-self:center;width:32px;height:56px;border-radius:10px;
    border:1.5px solid rgba(125,98,44,.55);background:#2a2111;color:#efe4c4;margin-top:-4px;
  }
  .tabs-menu svg{width:20px;height:20px;stroke-width:2.6}

  /* ───────── Toolbar ───────── */
  .toolbar{
    position:relative;height:98px;display:flex;align-items:center;padding:0 8px 0 3px;
    background:
      radial-gradient(520px 120px at 22% 0%, rgba(255,232,165,.10), transparent 70%),
      radial-gradient(520px 120px at 85% 0%, rgba(255,232,165,.14), transparent 70%),
      linear-gradient(90deg,#6c5931 0%,#7c683b 45%,#8d7843 100%);
    box-shadow:inset 0 1px 0 rgba(255,232,170,.20), inset 0 -1px 0 rgba(0,0,0,.18);
  }
  .tb{position:relative;width:55px;height:55px;color:var(--cream)}
  .tb svg{width:34px;height:34px}
  .tb.bolt{color:var(--gold)}
  .tb.bolt svg{fill:currentColor;stroke:#f9d56b;stroke-width:1}
  .tb.profile svg{width:36px;height:36px}
  .tb .badge{
    position:absolute;right:4px;bottom:6px;min-width:26px;height:21px;padding:0 6px;
    border-radius:7px;background:#4b3f23;color:var(--cream);font-size:13px;line-height:21px;
    text-align:center;font-weight:600;box-shadow:0 1px 3px rgba(0,0,0,.35);
  }
  .tb.right{width:56px}
  .tb.back{opacity:.5}

  /* address pill */
  .omnibox{
    flex:1;height:70px;margin:0 22px 0 17px;border-radius:35px;display:flex;align-items:center;
    padding:0 12px 0 30px;direction:ltr;
    background:linear-gradient(180deg,#3b301a 0%,#4a3e23 100%);
    box-shadow:inset 0 3px 8px rgba(0,0,0,.45), inset 0 0 0 1px rgba(0,0,0,.15), 0 1px 0 rgba(255,236,180,.12);
  }
  .omnibox .ob{width:34px;height:34px;color:var(--cream)}
  .omnibox .ob svg{width:30px;height:30px;stroke-width:2}
  .omnibox .ob + .ob{margin-left:16px}
  .omnibox .url{
    flex:1;margin-left:16px;font-size:22px;letter-spacing:.2px;color:#ebdfbd;
    white-space:nowrap;overflow:hidden;text-overflow:ellipsis;
  }
  .tag{
    flex:none;height:52px;padding:0 16px 0 18px;border-radius:26px;display:flex;align-items:center;gap:10px;
    font-size:19px;font-weight:500;letter-spacing:.6px;color:#f1e6c6;
    background:linear-gradient(180deg,#6f5d35 0%,#5f5030 100%);
    box-shadow:inset 0 1px 0 rgba(255,238,190,.18), 0 2px 6px rgba(0,0,0,.28);
  }
  .tag svg{width:24px;height:24px;color:var(--gold);filter:drop-shadow(0 0 4px rgba(245,194,61,.55))}
</style>
</head>
<body>

<!-- ───────── SVG sprite ───────── -->
<svg width="0" height="0" style="position:absolute" aria-hidden="true">
  <symbol id="x" viewBox="0 0 24 24"><path d="M4.5 4.5l15 15M19.5 4.5l-15 15"/></symbol>
  <symbol id="max" viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="2.5"/></symbol>
  <symbol id="min" viewBox="0 0 24 24"><path d="M3.5 12h17"/></symbol>
  <symbol id="plus" viewBox="0 0 24 24"><path d="M12 3.5v17M3.5 12h17"/></symbol>
  <symbol id="chev" viewBox="0 0 24 24"><path d="M5.5 9l6.5 6.5L18.5 9"/></symbol>
  <symbol id="diamond" viewBox="0 0 24 24">
    <path d="M12 2.2L21.8 12 12 21.8 2.2 12z" stroke-width="2"/>
    <path d="M12 7.6L16.4 12 12 16.4 7.6 12z" fill="currentColor" stroke="none"/>
  </symbol>
  <symbol id="dots" viewBox="0 0 24 24">
    <circle cx="12" cy="4.5" r="2" fill="currentColor" stroke="none"/>
    <circle cx="12" cy="12" r="2" fill="currentColor" stroke="none"/>
    <circle cx="12" cy="19.5" r="2" fill="currentColor" stroke="none"/>
  </symbol>
  <symbol id="profile" viewBox="0 0 24 24">
    <circle cx="12" cy="12" r="10.5" fill="currentColor" stroke="none"/>
    <circle cx="12" cy="9.4" r="3.3" fill="#4a3c1d" stroke="none"/>
    <path d="M5.9 18.2c1-3.1 3.5-4.5 6.1-4.5s5.1 1.4 6.1 4.5c-1.7 1.7-3.8 2.7-6.1 2.7s-4.4-1-6.1-2.7z" fill="#4a3c1d" stroke="none"/>
  </symbol>
  <symbol id="bolt" viewBox="0 0 24 24"><path d="M13.5 1.8L4.2 13.6h6.2l-1.6 8.6 9.2-12.1h-6.1z"/></symbol>
  <symbol id="wallet" viewBox="0 0 24 24">
    <path d="M4.5 6.5h15a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2z"/>
    <path d="M2.5 9.5c0-2 1.5-3 3.2-3.4L16 4.2"/>
    <rect x="15" y="11.5" width="6.5" height="4" rx="1.4"/>
  </symbol>
  <symbol id="reader" viewBox="0 0 24 24">
    <rect x="3" y="3.5" width="18" height="17" rx="3"/>
    <path d="M9 3.5v17M12.5 8.5h5M12.5 12h5M12.5 15.5h5"/>
  </symbol>
  <symbol id="puzzle" viewBox="0 0 24 24">
    <path d="M20.5 11H19V7c0-1.1-.9-2-2-2h-4V3.5C13 2.12 11.88 1 10.5 1S8 2.12 8 3.5V5H4c-1.1 0-1.99.9-1.99 2v3.8H3.5c1.49 0 2.7 1.21 2.7 2.7s-1.21 2.7-2.7 2.7H2V20c0 1.1.9 2 2 2h3.8v-1.5c0-1.49 1.21-2.7 2.7-2.7 1.49 0 2.7 1.21 2.7 2.7V22H17c1.1 0 2-.9 2-2v-4h1.5c1.38 0 2.5-1.12 2.5-2.5S21.88 11 20.5 11z" stroke-width="1.9"/>
  </symbol>
  <symbol id="shield" viewBox="0 0 24 24">
    <path d="M12 2.5l8 3v6c0 5-3.3 8.8-8 10.3-4.7-1.5-8-5.300-8-10.300v-6z"/>
    <path d="M8.3 12.2l2.6 2.6 4.8-5.2"/>
  </symbol>
  <symbol id="star" viewBox="0 0 24 24">
    <path d="M12 3l2.7 5.7 6.1.8-4.5 4.3 1.1 6.1L12 16.9 6.6 19.9l1.1-6.1-4.5-4.3 6.1-.8z"/>
  </symbol>
  <symbol id="home" viewBox="0 0 24 24">
    <path d="M3 11.2L12 3l9 8.2"/>
    <path d="M5.2 9.8V20a1 1 0 0 0 1 1H9.5v-6.5h5V21h3.3a1 1 0 0 0 1-1V9.8"/>
  </symbol>
  <symbol id="reload" viewBox="0 0 24 24">
    <path d="M20.2 12.2a8.2 8.2 0 1 1-2.6-6"/>
    <path d="M20.5 3.8v5.2h-5.2"/>
  </symbol>
  <symbol id="back" viewBox="0 0 24 24"><path d="M20.5 12h-16M10.5 5.5L4 12l6.500 6.500"/></symbol>
  <symbol id="sidebar" viewBox="0 0 24 24">
    <rect x="3" y="4" width="18" height="16" rx="3"/>
    <rect x="14.200" y="7" width="4.300" height="10" rx="1.200" fill="currentColor" stroke="none"/>
  </symbol>
</svg>

<div class="browser">

  <!-- ═════════ TAB BAR ═════════ -->
  <div class="tabbar">

    <div class="wc">
      <button aria-label="إغلاق"><svg class="i"><use href="#x"/></svg></button>
      <button aria-label="تكبير"><svg class="i"><use href="#max"/></svg></button>
      <button aria-label="تصغير"><svg class="i"><use href="#min"/></svg></button>
      <button class="plus" aria-label="تبويب جديد"><svg class="i"><use href="#plus"/></svg></button>
    </div>

    <div class="tabs">
      <div class="tab active">
        <span class="ico"><svg class="i"><use href="#diamond"/></svg></span>
        <span class="label">تبويب جديد</span>
        <span class="close"><svg class="i"><use href="#x"/></svg></span>
      </div>
      <div class="tab">
        <span class="ico"><svg class="i"><use href="#diamond"/></svg></span>
        <span class="label">تبويب جديد</span>
        <span class="close"><svg class="i"><use href="#x"/></svg></span>
      </div>
      <div class="tab">
        <span class="ico"><svg class="i"><use href="#diamond"/></svg></span>
        <span class="label">تبويب جديد</span>
        <span class="close"><svg class="i"><use href="#x"/></svg></span>
      </div>
    </div>

    <button class="tabs-menu" aria-label="كل التبويبات"><svg class="i"><use href="#chev"/></svg></button>
  </div>

  <!-- ═════════ TOOLBAR ═════════ -->
  <div class="toolbar">
    <button class="tb" aria-label="القائمة"><svg class="i"><use href="#dots"/></svg></button>
    <button class="tb profile" aria-label="الحساب"><svg class="i"><use href="#profile"/></svg></button>
    <button class="tb bolt" aria-label="سريع"><svg class="i"><use href="#bolt"/></svg></button>
    <button class="tb" aria-label="المحفظة"><svg class="i"><use href="#wallet"/></svg></button>
    <button class="tb" aria-label="القارئ"><svg class="i"><use href="#reader"/></svg></button>
    <button class="tb" aria-label="الإضافات"><svg class="i"><use href="#puzzle"/></svg><span class="badge">0</span></button>
    <button class="tb" aria-label="الحماية"><svg class="i"><use href="#shield"/></svg></button>

    <div class="omnibox">
      <button class="ob" aria-label="إضافة للمفضلة"><svg class="i"><use href="#star"/></svg></button>
      <button class="ob" aria-label="الأمان"><svg class="i"><use href="#shield"/></svg></button>
      <span class="url">onyx://newtab</span>
      <span class="tag">ONYX RUST <svg class="i"><use href="#diamond"/></svg></span>
    </div>

    <button class="tb right" aria-label="الرئيسية"><svg class="i"><use href="#home"/></svg></button>
    <button class="tb right" aria-label="إعادة تحميل"><svg class="i"><use href="#reload"/></svg></button>
    <button class="tb right back" aria-label="رجوع"><svg class="i"><use href="#back"/></svg></button>
    <button class="tb right" aria-label="الشريط الجانبي"><svg class="i"><use href="#sidebar"/></svg></button>
  </div>

</div>
</body>
</html>
)ONYXHTML";
}  // namespace onyx::chrome_ui
