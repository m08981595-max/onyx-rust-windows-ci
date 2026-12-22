// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: نوافذ منبثقة (Shields/مجموعة/موقع/إذن/محفظة)
#pragma once

#include "stage7_host.h"
#include "stage7_icon.h"


// لوحة بحجم مفضل ثابت (شريط تبويبات/أدوات/إشارات).
class SizedPanelDelegate : public CefPanelDelegate {
 public:
  SizedPanelDelegate(int w, int h, cef_color_t bg = 0, bool has_bg = false)
      : w_(w), h_(h), bg_(bg), has_bg_(has_bg || bg != 0) {}
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(w_, h_);
  }
  void SetWidth(int w) { w_ = w; }
  void SetHeight(int h) { h_ = h; }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    // TEAM17-TAB-SIDEBAR: حد أدنى عبر المفوّض لا
    // يُحترم للوحة ذات BoxLayout (مقاس حيًا:
    // sidebar pref=28 min=0 رغم مفوّض 36/36، لأن
    // تخطيطها يحسب المفضل من أطفالها 28)؛ العرض
    // المضمون يأتي من minimum_cross_axis_size في
    // تخطيط السكة نفسه، والأقصى أدناه سقف فعلي.
    return CefSize(0, h_);
  }
  // HARD-02/MTR-02: العرض المفضل حد أقصى أيضًا وإلا
  // تمددت حاوية العنوان فوق عرضها المحسوب (1080 سقف
  // Brave الافتراضي) مع الفواصل المرنة. صفر = بلا حد.
  CefSize GetMaximumSize(CefRefPtr<CefView>) override {
    return CefSize(w_ > 0 ? w_ : 100000, h_ > 0 ? h_ : 100000);
  }
  // CEF يعيد ضبط خلفية العرض عند تغير الثيم؛ المفوّض يعيد
  // تطبيق لوننا هنا فتُرسم حبة التبويب واللوحات فعلًا.
  void OnThemeChanged(CefRefPtr<CefView> view) override {
    if (has_bg_) view->SetBackgroundColor(bg_);
  }

 private:
  int w_, h_;
  cef_color_t bg_;
  bool has_bg_;
  IMPLEMENT_REFCOUNTING(SizedPanelDelegate);
};

// TEAM21: بلاطة هندسة ناعمة (طرف حبة 18x36/جناح
// تبويب 20x36) أعمدةَ لوحات كاملة الحواف من
// chrome_soft_geometry.h؛ صورة زر CEF تُعرض بإزاحة
// 6px أفقيًا (مقاس بلقطة قبل) فتنضغط الهندسة وتظهر
// حواف الثيم الوسيطة، واللوحة ترسم لونها كاملًا.
// الأعمدة المتطابقة المتجاورة تُدمج عرضًا واحدًا.
// segments تعيد كل قطعة بلونيها العادي وhover حتى
// يبدّل hover الحبة الجناحين مع بقيتها.
struct SoftTile {
  CefRefPtr<CefPanel> panel;
  std::vector<std::tuple<CefRefPtr<CefPanel>, cef_color_t, cef_color_t>>
      segments;
};
inline SoftTile MakeSoftTile(
    const std::vector<onyx::soft_chrome::Column>& columns, int height) {
  namespace soft = onyx::soft_chrome;
  SoftTile tile;
  int total_w = static_cast<int>(columns.size());
  tile.panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(total_w, height, color::kStrip));
  tile.panel->SetBackgroundColor(color::kStrip);
  CefBoxLayoutSettings hs;
  hs.horizontal = true;
  hs.inside_border_horizontal_spacing = 0;
  hs.inside_border_vertical_spacing = 0;
  hs.between_child_spacing = 0;
  tile.panel->SetToBoxLayout(hs);
  for (size_t i = 0; i < columns.size();) {
    size_t j = i + 1;
    while (j < columns.size() && columns[j] == columns[i]) ++j;
    int col_w = static_cast<int>(j - i);
    auto column = CefPanel::CreatePanel(
        new SizedPanelDelegate(col_w, height, color::kStrip));
    column->SetBackgroundColor(color::kStrip);
    CefBoxLayoutSettings vs;
    vs.horizontal = false;
    vs.inside_border_horizontal_spacing = 0;
    vs.inside_border_vertical_spacing = 0;
    vs.between_child_spacing = 0;
    column->SetToBoxLayout(vs);
    for (const soft::Segment& seg : columns[i]) {
      cef_color_t normal = color::FromRgb(seg.color);
      cef_color_t hover = color::FromRgb(seg.hover_color);
      auto piece = CefPanel::CreatePanel(
          new SizedPanelDelegate(col_w, seg.height, normal));
      piece->SetBackgroundColor(normal);
      column->AddChildView(piece);
      tile.segments.push_back({piece, normal, hover});
    }
    tile.panel->AddChildView(column);
    i = j;
  }
  return tile;
}


// نافذة Shields المنبثقة: Overlay في CEF Views خلفيته شفافة فوق
// الصفحة (أظهرته اللقطة)، فنافذة صغيرة معتمة أقرب للوحة Brave.
// TEAM18-SHIELDS: شكلها من الصورة المعتمدة
// (image-26ffef27.png ‏1344×756) مقاسًا بالبكسل:
// لوحة يسار RTL ‏x=12/y=87 عرض 380 وارتفاع 569،
// موقع/عداد ذهبيان، شرح، مفتاح Shields، عنوان
// متقدم، صفوف اختيار/مفاتيح بفواصل بعرض اللوحة،
// بصمة/إعادة ضبط، حد CNAME وذيل فارغ. زجاج الصورة
// الشفاف وزواياها المدوّرة لا يرسمهما إطار نافذة
// CEF المنفصلة (زوايا قائمة وأساس صلب) — فرق معلن
// في docs/TEAM18-MIRROR-SHIELDS-AR.md، لا ادعاء توأم.
// TEAM17 (نطاق الأسطح): الثيم الكامل ApplyOnyxTheme معرّف لاحقًا
// عند النافذة الرئيسية؛ إعلان مسبق هنا ونداؤه قبل Show — بدونه
// كانت أزرار اللوحة بيضاء (لقطة قبل) لأن لونين فقط لا يغلبان
// ثيم Views الفاتح، وSetBackgroundColor وحده لا يرسم الزر.

class ShieldsPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  // موجة 15ب: panel_tsv بيانات لوحة Rust/خاصة
  // (عدّادات أقسام + تفاصيل) لعرض التفاصيل الحقيقية
  // بدل عدد وحيد؛ الشكل الافتراضي 569 كما الصورة.
  ShieldsPopup(std::string site, int blocked, onyx::SiteShields site_settings,
               std::string panel_tsv,
               std::function<void(int)> on_action,
               std::function<std::string()> refresh_tsv = nullptr)
      : site_(std::move(site)), blocked_(blocked), settings_(site_settings),
        panel_tsv_(std::move(panel_tsv)),
        on_action_(std::move(on_action)),
        refresh_tsv_(std::move(refresh_tsv)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    int x = g_profile.Ar() ? 12 : g_opt.width - 392;
    return CefRect(x, layout::kChromeUiHeight + 6, 380,
                   std::min(569, std::max(200, g_opt.height - layout::kChromeUiHeight - 16)));
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle(g_profile.Ar() ? "الحماية" : "Shields");
    ApplyOnyxTheme(window);
    // TEAM17: صفوف اللوحة بطاقات سطح فوق خلفية أغمق،
    // لا أشرطة سوداء على سطح (لقطة أولى بعد الثيم).
    // خلفية زر CEF من ثيم النافذة لا SetBackgroundColor
    // (لقطة أولى: كل صف رسم #463a20 لون التولبار من
    // PrimaryBackground)؛ كل حاويات سطح اللوحة بلونها.
    for (int id : {CEF_ColorSysSurface, CEF_ColorSysBase,
                   CEF_ColorButtonBackground,
                   CEF_ColorButtonBackgroundTonal,
                   CEF_ColorButtonBackgroundProminent,
                   CEF_ColorMenuButtonBackground,
                   CEF_ColorPrimaryBackground, CEF_ColorMenuBackground,
                   CEF_ColorBubbleBackground, CEF_ColorDialogBackground,
                   CEF_ColorSysSurfaceVariant, CEF_ColorSysSurface1,
                   CEF_ColorSysSurface2, CEF_ColorSysSurfaceContainer,
                   CEF_ColorSysBaseContainer,
                   CEF_ColorSysNeutralContainer,
                   CEF_ColorSysTonalContainer}) {
      window->SetThemeColor(id, AppearanceColor(AppearancePalette().popup_bg));
    }
    window->SetThemeColor(CEF_ColorButtonBackgroundPressed,
                          AppearanceColor(AppearancePalette().popup_border));
    window->SetThemeColor(CEF_ColorAppMenuRowBackgroundHovered,
                          AppearanceColor(AppearancePalette().popup_border));
    // خلفية النافذة لون الحد: حشو 1px حول الصفوف
    // يرسم إطار اللوحة الدافئ كما حد الصورة.
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_border));
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 1;
    settings.inside_border_vertical_spacing = 1;
    settings.between_child_spacing = 0;
    window->SetToBoxLayout(settings);
    Build();
    window->Show();
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_border));
  }
  // قوائم اختيار موسعة داخل اللوحة (Brave advanced controls:
  // قيم منسدلة لا تدوير أعمى). أكواد الفعل للمضيف:
  // 1 تبديل Shields، 5 تجميلية، 6 إعادة ضبط، 7 حجب سكربتات،
  // 20+v إعلانات، 30+v كوكيز، 40+v HTTPS،
  // 50/51/52 بصمة قياسية/صارمة(Maximum)/سماح (موجة 18أ).
  void Build() {
    if (!window_) return;
    window_->RemoveAllChildViews();
    bool ar = g_profile.Ar();
    auto t = [&](const char* a, const char* e) { return std::string(ar ? a : e); };
    // صف بعرض اللوحة الداخلي (378 بعد حد 1px) وفاصل
    // 1px تحته كما فواصل الصورة؛ الارتفاع المعلن
    // يشمل فاصل الصف حتى تجمع الصفوف 569 بالحرف.
    auto separator = [&]() {
      auto line = CefPanel::CreatePanel(
          new SizedPanelDelegate(378, 1, AppearanceColor(AppearancePalette().popup_border)));
      line->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_border));
      window_->AddChildView(line);
    };
    auto add = [&](const std::string& text, cef_color_t fg, int id,
                   bool enabled, int height, double font,
                   icon::Kind ic = icon::kShield, bool with_icon = false,
                   int icon_size = 20) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      btn->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      // TEAM17: لون الصف نفسه (ذهبي/باهت) لا أبيض دائمًا،
      // وصفوف العرض المعطلة بنفس لونها لا رمادي 90 يبتلعها.
      btn->SetEnabledTextColors(fg);
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, fg);
      btn->SetEnabled(enabled);
      btn->SetHorizontalAlignment(ar ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                     : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(text);
      btn->SetMinimumSize(CefSize(378, height));
      btn->SetMaximumSize(CefSize(378, height));
      btn->SetFontList("sans-serif, " + std::to_string(static_cast<int>(font)) + "px");
      if (with_icon) {
        // مفتاح الصورة أبيض صريح ولو نص الصف كريمي.
        cef_color_t icon_fg =
            (ic == icon::kToggleOn || ic == icon::kToggleOff)
                ? AppearanceColor(AppearancePalette().accent)
                : fg;
        auto img = icon::Make(ic, icon_size, icon_fg);
        btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
        btn->SetImage(CEF_BUTTON_STATE_DISABLED, img);
      }
      window_->AddChildView(btn);
      return btn;
    };
    // موجة 17أ (إنهاء): التحليل قبل الترويسة حتى
    // يظهر blocked_ المحدَّث من counters في نفس
    // إعادة البناء لا التي بعدها.
    // موجة 15ب: تحليل بيانات اللوحة (عدّادات/تفاصيل).
    long long panel_counters[5] = {0, 0, 0, 0, 0};
    struct PanelEntry {
      int kind;
      long long count;
      std::string label;
    };
    std::vector<PanelEntry> panel_entries;
    {
      std::istringstream lines(panel_tsv_);
      std::string line;
      while (std::getline(lines, line)) {
        std::vector<std::string> f;
        for (size_t pos = 0;;) {
          size_t tab = line.find('\t', pos);
          f.push_back(line.substr(
              pos, tab == std::string::npos ? std::string::npos : tab - pos));
          if (tab == std::string::npos) break;
          pos = tab + 1;
        }
        if (f.size() >= 7 && f[0] == "counters") {
          for (int i = 0; i < 5; ++i)
            panel_counters[i] = std::atoll(f[1 + i].c_str());
          blocked_ = static_cast<int>(std::atoll(f[6].c_str()));
        } else if (f.size() >= 3) {
          panel_entries.push_back(PanelEntry{std::atoi(f[0].c_str()),
                                             std::atoll(f[1].c_str()), f[2]});
        }
      }
    }
    Log("SHIELDS_PANEL_DATA",
        "site=" + site_ + " ads=" + std::to_string(panel_counters[0]) +
            " scripts=" + std::to_string(panel_counters[1]) +
            " fingerprinting=" + std::to_string(panel_counters[2]) +
            " cookies=" + std::to_string(panel_counters[3]) +
            " https=" + std::to_string(panel_counters[4]) +
            " entries=" + std::to_string(panel_entries.size()) +
            " details=" + (details_mode_ ? "1" : "0"));
    // ارتفاعات الصفوف من فواصل الصورة (ناقص فاصل
    // 1px تحت كل صف عدا الذيل): موقع 36، عداد 50،
    // شرح 28، مفتاح 50، متقدم 31، متقدمة 44×5،
    // بصمة 38، إعادة ضبط 42، حد CNAME ‏26، ذيل 48.
    add(site_.substr(0, 38), AppearanceColor(AppearancePalette().popup_text), 0, false, 35, 16,
        icon::kShield, true, 24);
    separator();
    add(std::to_string(blocked_), CefColorSetARGB(255, 0xfb, 0x54, 0x2b), 0, false, 49, 38);
    separator();
    add(t("إعلان ومتعقب محجوب على هذا الموقع",
          "Ads & trackers blocked on this site"),
        AppearanceColor(AppearancePalette().popup_muted), 0, false, 27, 13);
    separator();
    auto toggle = add(t("الحماية لهذا الموقع", "Shields for this site"),
                      AppearanceColor(AppearancePalette().popup_text), 1, true, 49, 15,
                      settings_.enabled ? icon::kToggleOn : icon::kToggleOff,
                      true, 36);
    toggle->SetAccessibleName(
        t("الحماية لهذا الموقع: ", "Shields for this site: ") +
        (settings_.enabled ? t("مفعّلة", "On") : t("موقوفة", "Off")));
    separator();
    if (details_mode_) {
      // عرض تفاصيل كما أقسام لوحة Brave: عدّاد كل قسم
      // وقائمة الموارد/الكوكيز المحجوبة، بنفس ارتفاع
      // اللوحة 569 (يحل محل قسم المتقدمة لا يطيلها).
      add(t("تفاصيل الحجب على هذا الموقع", "Blocked details on this site"),
          AppearanceColor(AppearancePalette().popup_muted), 0, false, 30, 13);
      separator();
      const char* kind_ar[5] = {"إعلانات ومتعقبات", "سكربتات",
                                "محاولات بصمة", "كوكيز",
                                "ترقيات HTTPS"};
      const char* kind_en[5] = {"Ads & trackers", "Scripts",
                                "Fingerprinting", "Cookies",
                                "HTTPS upgrades"};
      for (int i = 0; i < 5; ++i) {
        add(std::string(ar ? kind_ar[i] : kind_en[i]) + ":  " +
                std::to_string(panel_counters[i]),
            AppearanceColor(AppearancePalette().popup_text), 0, false, 32, 14);
        separator();
      }
      size_t shown = std::min<size_t>(panel_entries.size(), 5);
      bool more = panel_entries.size() > 5;
      if (more) shown = 4;
      int used = 35 + 49 + 27 + 49 + 30 + 5 * 32 + 41;
      int seps = 4 + 1 + 5;
      for (size_t i = 0; i < shown; ++i) {
        std::string label = panel_entries[i].label;
        if (ar && label.rfind("fingerprint:", 0) == 0) {
          std::string surface = label.substr(12);
          const std::pair<const char*, const char*> kSurfaces[] = {
              {"canvas", "الرسم"}, {"audio", "الصوت"},
              {"webgl-renderer", "عارض WebGL"},
              {"webgl-debug-extension", "امتداد تصحيح WebGL"},
              {"canvas-data-url", "رابط بيانات الرسم"}};
          for (auto& [key, value] : kSurfaces)
            if (surface == key) surface = value;
          label = "بصمة: " + surface;
        }
        if (label.size() > 54) {
          label = label.substr(0, 54);
          while (!label.empty() &&
                 (static_cast<unsigned char>(label.back()) & 0xC0) == 0x80)
            label.pop_back();
          if (!label.empty() &&
              static_cast<unsigned char>(label.back()) >= 0xC0)
            label.pop_back();
          label += "…";
        }
        if (panel_entries[i].count > 1)
          label += " ×" + std::to_string(panel_entries[i].count);
        add(label, AppearanceColor(AppearancePalette().popup_muted), 0, false, 27, 12);
        separator();
        used += 27;
        seps += 1;
      }
      if (more) {
        add(t("والمزيد في سجل اللوحة: ", "More in panel log: ") +
                std::to_string(panel_entries.size() - shown),
            AppearanceColor(AppearancePalette().popup_muted), 0, false, 27, 12);
        separator();
        used += 27;
        seps += 1;
      }
      if (panel_entries.empty()) {
        add(t("لا موارد محجوبة بعد على هذه الصفحة",
              "Nothing blocked on this page yet"),
            AppearanceColor(AppearancePalette().popup_muted), 0, false, 27, 12);
        separator();
        used += 27;
        seps += 1;
      }
      add(t("عودة للإعدادات", "Back to settings"), AppearanceColor(AppearancePalette().popup_text), 9,
          true, 41, 14);
      int tail_h = std::max(0, 567 - used - seps);
      auto tail = CefPanel::CreatePanel(
          new SizedPanelDelegate(378, tail_h, AppearanceColor(AppearancePalette().popup_bg)));
      tail->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      window_->AddChildView(tail);
      window_->SetSize(CefSize(380, 569));
      window_->Layout();
      window_->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_border));
      Log("TEAM18_SHIELDS",
          "x=" + std::to_string(g_profile.Ar() ? 12 : g_opt.width - 392) +
              " y=87 width=380 height=569 site=" + site_ +
              " blocked=" + std::to_string(blocked_) +
              " enabled=" + std::to_string(settings_.enabled ? 1 : 0) +
              " rows=14 seps=13 toggle=34x13 identity=ONYX-RUST");
      return;
    }
    add(t("الإعدادات المتقدمة", "Advanced settings"), AppearanceColor(AppearancePalette().popup_muted), 0,
        false, 30, 13);
    separator();
    auto choice_row = [&](int row, const std::string& label,
                          const char* values[3], int current, int code_base,
                          int row_height = 43) {
      add(label + ":  " + values[current] +
              (expanded_ == row ? "  ⌄" : "  ›"),
          AppearanceColor(AppearancePalette().popup_text), row, true, row_height, 14);
      separator();
      if (expanded_ == row) {
        for (int v = 0; v < 3; ++v) {
          add(std::string(v == current ? "● " : "○ ") + values[v],
              v == current ? AppearanceColor(AppearancePalette().accent) : AppearanceColor(AppearancePalette().popup_muted),
              code_base + v, true, 32, 13);
          separator();
        }
      }
    };
    const char* ads_en[] = {"Aggressive", "Standard", "Allow"};
    const char* ads_ar[] = {"صارم", "قياسي", "سماح"};
    choice_row(2, t("حجب الإعلانات/المتعقبات", "Trackers & ads blocking"),
               ar ? ads_ar : ads_en, settings_.ads, 20);
    const char* cookies_en[] = {"Cross-site blocked", "Blocked", "Allow"};
    const char* cookies_ar[] = {"حجب عبر المواقع", "حجب", "سماح"};
    choice_row(3, t("حجب الكوكيز", "Block cookies"),
               ar ? cookies_ar : cookies_en, settings_.cookies, 30);
    const char* https_en[] = {"Strict", "Standard", "Disabled"};
    const char* https_ar[] = {"صارمة", "قياسية", "معطلة"};
    choice_row(4, t("ترقية الاتصالات إلى HTTPS", "Upgrade connections to HTTPS"),
               ar ? https_ar : https_en, settings_.https, 40);
    add(t("الفلاتر التجميلية:  ", "Cosmetic filters:  ") +
            (settings_.cosmetic != 0 ? t("مفعلة", "On") : t("موقوفة", "Off")),
        AppearanceColor(AppearancePalette().popup_text), 5, true, 43, 14,
        settings_.cosmetic != 0 ? icon::kToggleOn : icon::kToggleOff, true,
        36);
    separator();
    add(t("حجب السكربتات:  ", "Block scripts:  ") +
            (settings_.scripts_blocked ? t("مفعّل", "On") : t("موقوف", "Off")),
        AppearanceColor(AppearancePalette().popup_text), 7, true, 43, 14,
        settings_.scripts_blocked ? icon::kToggleOn : icon::kToggleOff,
        true, 36);
    separator();
    // موجة 18أ: صف البصمة كان عرضًا فقط (id=0 معطّل)
    // فـStrict/Maximum وAllow غير قابلين للوصول من
    // الواجهة أصلًا رغم farbling والمُبلِّغ والحفظ
    // الموجودين — توصيل بنفس نمط choice_row القائم:
    // صف 10، أكواد 50 قياسية(Default=3) و51 صارمة
    // (Block=1=Maximum) و52 سماح(Allow=0)، بارتفاع
    // الصف الأصلي 37 حتى يبقى مجموع اللوحة 569.
    {
      const char* fp_en[] = {"Standard", "Strict", "Allow"};
      const char* fp_ar[] = {"قياسية", "صارمة", "سماح"};
      int fp_current = settings_.fingerprint == 1 ? 1
                       : settings_.fingerprint == 0 ? 2 : 0;
      choice_row(10, t("حماية البصمة", "Fingerprinting"),
                 ar ? fp_ar : fp_en, fp_current, 50, 37);
    }
    add(t("إعادة ضبط إعدادات الموقع", "Reset site settings"),
        AppearanceColor(AppearancePalette().popup_text), 6, true, 41, 14);
    separator();
    // حد صريح بلا ادعاء: فك تمويه CNAME حي بانتظار
    // محدود (TEAM9)؛ أول طلب طرف ثالث مموّه قد يمر.
    add(t("حد حالي: فك تمويه CNAME حي بانتظار محدود",
          "Current limit: live CNAME uncloaking, bounded wait"),
        AppearanceColor(AppearancePalette().popup_muted), 0, false, 25, 12);
    separator();
    // موجة 15ب: ذيل الصورة الفارغ (46) صار صف ملخص
    // عدّادات الأقسام يفتح عرض التفاصيل، بنفس ارتفاع
    // اللوحة الافتراضي 569 ومقاس الصورة.
    add(t("إعلانات ", "Ads ") + std::to_string(panel_counters[0]) +
            t(" · سكربتات ", " · Scripts ") +
            std::to_string(panel_counters[1]) +
            t(" · كوكيز ", " · Cookies ") +
            std::to_string(panel_counters[3]) + " · HTTPS " +
            std::to_string(panel_counters[4]) +
            t("  تفاصيل ›", "  Details ›"),
        AppearanceColor(AppearancePalette().popup_muted), 8, true, 46, 12);
    // 569 كما الصورة؛ توسيع اختيار يضيف 3 صفوف
    // (32+فاصل)×3 أسفل صفها بلا قصّ بقية اللوحة.
    int height = 569 + (expanded_ ? 99 : 0);
    window_->SetSize(CefSize(380, height));
    window_->Layout();
    window_->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_border));
    Log("TEAM18_SHIELDS",
        "x=" + std::to_string(g_profile.Ar() ? 12 : g_opt.width - 392) +
            " y=87 width=380 height=" + std::to_string(height) +
            " site=" + site_ + " blocked=" + std::to_string(blocked_) +
            " enabled=" + std::to_string(settings_.enabled ? 1 : 0) +
            " rows=14 seps=13 toggle=34x13 identity=ONYX-RUST");
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 2 || id == 3 || id == 4 || id == 8 || id == 9 ||
        id == 10) {
      // موجة 16: إعادة البناء مؤجلة لمهمة UI تالية.
      // Build() تنادي RemoveAllChildViews فتدمّر الزر
      // المضغوط نفسه أثناء توزيع نقرته؛ CEF Views
      // يلمس الزر بعد رجوع المعالج (إطلاق/تركيز) فيموت
      // SIGSEGV بعد سجل TEAM18 (مُعاد إنتاجه حيًا
      // موجة 15ب و16: details=1 ثم موت قبل اللقطة).
      // التأجيل ينهي التوزيع أولًا ثم يعيد البناء.
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShieldsPopup> self, int bid) {
                                if (self->destroyed_ || !self->window_)
                                  return;
                                if (bid == 8 || bid == 9) {
                                  // موجة 15ب: فتح/إغلاق عرض
                                  // تفاصيل اللوحة داخليًا.
                                  self->details_mode_ = bid == 8;
                                  self->expanded_ = 0;
                                } else {
                                  self->expanded_ =
                                      self->expanded_ == bid ? 0 : bid;
                                }
                                // موجة 17: TSV لقطة عند الفتح؛
                                // قرارات بعد الفتح (بصمة
                                // farbling) لا تظهر في
                                // التفاصيل بلا تحديث.
                                if (self->refresh_tsv_)
                                  self->panel_tsv_ =
                                      self->refresh_tsv_();
                                self->Build();
                              },
                              CefRefPtr<ShieldsPopup>(this), id));
      return;
    }
    if (id != 0 && on_action_) on_action_(id);
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    // مهمة إعادة بناء مؤجلة بعد إغلاق اللوحة لا
    // تلمس نافذة ميتة.
    destroyed_ = true;
    window_ = nullptr;
  }

 private:
  std::string site_;
  int blocked_;
  onyx::SiteShields settings_;
  std::string panel_tsv_;
  std::function<void(int)> on_action_;
  std::function<std::string()> refresh_tsv_;
  CefRefPtr<CefWindow> window_;
  int expanded_ = 0;
  bool details_mode_ = false;
  bool destroyed_ = false;
  IMPLEMENT_REFCOUNTING(ShieldsPopup);
};

// محرر مجموعة تبويبات (Brave tab group editor: اسم + لون من
// اللوحة الثمانية + طي/فك/إغلاق المجموعة).
class GroupEditorPopup : public CefWindowDelegate,
                         public CefButtonDelegate,
                         public CefTextfieldDelegate {
 public:
  // on_action(action, name, color): save|collapse|ungroup|close
  GroupEditorPopup(std::string name, int color_index, bool collapsed,
                   std::function<void(std::string, std::string, int)> on_action)
      : name_(std::move(name)),
        color_(color_index),
        collapsed_(collapsed),
        on_action_(std::move(on_action)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(g_opt.width / 2 - 180, 110, 360, 380);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    bool ar = g_profile.Ar();
    auto t = [&](const char* a, const char* e) { return std::string(ar ? a : e); };
    window->SetTitle(t("تحرير المجموعة", "Edit group"));
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
    window->SetThemeColor(CEF_ColorSysSurface, AppearanceColor(AppearancePalette().popup_bg));
    window->SetThemeColor(CEF_ColorButtonBackground, AppearanceColor(AppearancePalette().popup_bg));
    window->SetThemeColor(CEF_ColorTextfieldBackground, AppearanceColor(AppearancePalette().popup_hover));
    window->SetThemeColor(CEF_ColorTextfieldForeground, AppearanceColor(AppearancePalette().popup_text));
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 18;
    settings.inside_border_vertical_spacing = 14;
    settings.between_child_spacing = 6;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, cef_color_t fg, int id,
                   int height = 38) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      btn->SetEnabledTextColors(fg);  // TEAM11: لون الصف فعلًا
      btn->SetHorizontalAlignment(ar ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                     : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(text);
      btn->SetMinimumSize(CefSize(320, height));
      btn->SetMaximumSize(CefSize(320, height));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
      return btn;
    };
    add(t("اسم المجموعة ولونها", "Group name and color"), AppearanceColor(AppearancePalette().popup_muted), 0,
        26);
    name_field_ = CefTextfield::CreateTextfield(this);
    name_field_->SetText(name_);
    name_field_->SetPlaceholderText(t("اسم المجموعة", "Group name"));
    name_field_->SetAccessibleName(t("اسم المجموعة", "Group name"));
    name_field_->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_hover));
    name_field_->SetSize(CefSize(320, 40));
    name_field_->SetFontList("sans-serif, 14px");
    window->AddChildView(name_field_);
    // صف ألوان: رقاقة ملونة لكل فهرس لوحة.
    auto row = CefPanel::CreatePanel(new SizedPanelDelegate(320, 40, AppearanceColor(AppearancePalette().popup_bg)));
    row->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
    CefBoxLayoutSettings rs;
    rs.horizontal = true;
    rs.between_child_spacing = 4;
    row->SetToBoxLayout(rs);
    const char* names_ar[] = {"رمادي", "أزرق", "أحمر", "أصفر",
                              "أخضر", "وردي", "بنفسجي", "سماوي"};
    const char* names_en[] = {"Grey", "Blue", "Red", "Yellow",
                              "Green", "Pink", "Purple", "Cyan"};
    for (int i = 0; i < 8; ++i) {
      unsigned char rgb[3] = {255, 255, 255};
      onyx_group_color_index(i, rgb);
      cef_color_t c = CefColorSetARGB(255, rgb[0], rgb[1], rgb[2]);
      auto btn = CefLabelButton::CreateLabelButton(
          this, i == color_ ? "✓" : "");
      btn->SetID(10 + i);
      btn->SetBackgroundColor(c);
      btn->SetEnabledTextColors(color::kBlack);
      btn->SetAccessibleName(ar ? names_ar[i] : names_en[i]);
      btn->SetMinimumSize(CefSize(36, 36));
      btn->SetMaximumSize(CefSize(36, 36));
      auto img = icon::Pill(36, 36, c, 10);
      btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      color_btns_.push_back(btn);
    }
    // TEAM11: صف الألوان يبدأ من بداية الاتجاه (يمينًا RTL).
    if (ar) {
      for (auto it = color_btns_.rbegin(); it != color_btns_.rend(); ++it)
        row->AddChildView(*it);
    } else {
      for (auto& b : color_btns_) row->AddChildView(b);
    }
    window->AddChildView(row);
    // TEAM11: حفظ هو الفعل الرئيسي: ذهبي الهوية بنص أسود.
    auto save = add(t("حفظ", "Save"), color::kWhite, 1);
    save->SetBackgroundColor(AppearanceColor(AppearancePalette().accent));
    save->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    add(collapsed_ ? t("توسيع المجموعة", "Expand group")
                   : t("طي المجموعة", "Collapse group"),
        AppearanceColor(AppearancePalette().popup_text), 3);
    add(t("إخراج التبويبات من المجموعة", "Ungroup tabs"), AppearanceColor(AppearancePalette().popup_muted), 4);
    add(t("إغلاق المجموعة", "Close group"), AppearanceColor(AppearancePalette().popup_muted), 5);
    add(t("إلغاء", "Cancel"), AppearanceColor(AppearancePalette().popup_muted), 2);
    window->Show();
    name_field_->RequestFocus();
    name_field_->SelectAll(false);
    Log("GROUP_EDITOR_SHOWN", name_);
  }
  bool OnKeyEvent(CefRefPtr<CefTextfield>, const CefKeyEvent& event) override {
    if ((event.type == KEYEVENT_RAWKEYDOWN || event.type == KEYEVENT_KEYDOWN) &&
        (event.windows_key_code == 13 || event.windows_key_code == 65293 ||
         event.windows_key_code == 65421)) {
      Finish("save");
      return true;
    }
    return false;
  }
  // TEAM16-RECORDING: مسار CEF 158 الجديد كما شريط
  // العنوان؛ true هنا يمنع تجربة القديم لنفس الحدث.
  bool OnKeyboardEvent(CefRefPtr<CefTextfield>,
                       const CefKeyboardInputEvent& event) override {
    if ((event.type == CEF_KEY_EVENT_RAWKEYDOWN ||
         event.type == CEF_KEY_EVENT_KEYDOWN ||
         event.type == CEF_KEY_EVENT_CHAR) &&
        (event.windows_key_code == 13 ||
         event.windows_key_code == 65293 ||
         event.windows_key_code == 65421 ||
         event.text[0] == u'\r' || event.text[0] == u'\n')) {
      Finish("save");
      return true;
    }
    return false;
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id >= 10 && id < 18) {
      color_ = id - 10;
      for (size_t i = 0; i < color_btns_.size(); ++i)
        color_btns_[i]->SetText(static_cast<int>(i) == color_ ? "✓" : "");
      return;
    }
    switch (id) {
      case 1: Finish("save"); break;
      case 3: Finish("collapse"); break;
      case 4: Finish("ungroup"); break;
      case 5: Finish("close"); break;
      case 2: Finish("cancel"); break;
      default: break;
    }
  }
  // موجة 17أ: لا Build/RemoveAll هنا (ألوان SetText
  // فقط)، لكن Finish/Close كانا متزامنين داخل توزيع
  // النقرة/Enter فيُغلقان النافذة ويدمّران الزر/الحقل
  // المضغوط أثناء حدثه — نفس عائلة انهيار Shields
  // موجة 16. القرار يُلتقط عند الضغطة ويُسلَّم في
  // مهمة UI تالية؛ الإغلاق وحده محروس بـdestroyed_
  // فلا يضيع قرار إن ماتت النافذة قبل المهمة.
  void Finish(const std::string& action) {
    if (finished_) return;
    finished_ = true;
    std::string name = name_field_ ? name_field_->GetText().ToString() : name_;
    int color = color_;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<GroupEditorPopup> self,
                               std::string act, std::string nm, int col) {
                              Log("POPUP_ACTION_DEFERRED",
                                  "groupeditor action=" + act);
                              if (act != "cancel" && self->on_action_)
                                self->on_action_(act, nm, col);
                              if (!self->destroyed_ && self->window_)
                                self->window_->Close();
                            },
                            CefRefPtr<GroupEditorPopup>(this), action,
                            name, color));
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    destroyed_ = true;
    window_ = nullptr;
  }

 private:
  std::string name_;
  int color_;
  bool collapsed_;
  bool finished_ = false;
  bool destroyed_ = false;
  std::function<void(std::string, std::string, int)> on_action_;
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefTextfield> name_field_;
  std::vector<CefRefPtr<CefLabelButton>> color_btns_;
  IMPLEMENT_REFCOUNTING(GroupEditorPopup);
};

// لوحة معلومات الموقع (زر القفل): اتصال وأذونات الموقع
// ومسح كوكيزه، كما Brave/Chromium site info.
class SiteInfoPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  // perms: (key, decision ask|allow|block) بترتيب العرض.
  SiteInfoPopup(std::string origin, bool secure, int blocked,
                std::vector<std::pair<std::string, std::string>> perms,
                std::function<void(std::string)> on_action)
      : origin_(std::move(origin)),
        secure_(secure),
        blocked_(blocked),
        perms_(std::move(perms)),
        on_action_(std::move(on_action)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    int x = g_profile.Ar() ? g_opt.width - 372 : 12;
    // موجة 17أ (إنهاء، لقطة after2): الصيغة القديمة
    // 150+perms*40+120 قصّت زر Close أسفل النافذة؛
    // الصفوف (4+perms+3)*38 وفواصل 4 وحواف 28.
    int rows = 7 + static_cast<int>(perms_.size());
    int h = 28 + rows * 38 + (rows - 1) * 4;
    return CefRect(x, layout::kChromeUiHeight + 6, 360,
                   std::min(h, std::max(200, g_opt.height - layout::kChromeUiHeight - 16)));
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    bool ar = g_profile.Ar();
    auto t = [&](const char* a, const char* e) { return std::string(ar ? a : e); };
    window->SetTitle(t("معلومات الموقع", "Site information"));
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
    window->SetThemeColor(CEF_ColorSysSurface, AppearanceColor(AppearancePalette().popup_bg));
    window->SetThemeColor(CEF_ColorButtonBackground, AppearanceColor(AppearancePalette().popup_bg));
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 18;
    settings.inside_border_vertical_spacing = 14;
    settings.between_child_spacing = 4;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, cef_color_t fg, int id,
                   bool enabled, icon::Kind ic = icon::kGlobe,
                   bool with_icon = false) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      btn->SetEnabledTextColors(AppearanceColor(AppearancePalette().popup_text));  // WAVE13-UI فاتح
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED,
                        CefColorSetARGB(255, 90, 90, 90));
      btn->SetEnabled(enabled);
      btn->SetHorizontalAlignment(ar ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                     : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(text);
      btn->SetMinimumSize(CefSize(320, 38));
      btn->SetMaximumSize(CefSize(320, 38));
      btn->SetFontList("sans-serif, 13px");
      if (with_icon) {
        auto img = icon::Make(ic, 18, fg);
        btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        btn->SetImage(CEF_BUTTON_STATE_DISABLED, img);
      }
      window->AddChildView(btn);
      return btn;
    };
    add(origin_.substr(0, 42), AppearanceColor(AppearancePalette().popup_text), 0, false,
        secure_ ? icon::kLock : icon::kGlobe, true);
    add(secure_ ? t("الاتصال آمن (HTTPS)", "Connection is secure (HTTPS)")
                : t("الاتصال غير آمن", "Connection is not secure"),
        secure_ ? AppearanceColor(AppearancePalette().popup_text) : AppearanceColor(AppearancePalette().popup_muted), 0, false);
    add(t("محجوب بالحماية على هذا الموقع: ", "Blocked by Shields here: ") +
            std::to_string(blocked_),
        AppearanceColor(AppearancePalette().popup_muted), 0, false, icon::kShield, true);
    add(t("أذونات الموقع (اضغط للتبديل)", "Site permissions (tap to change)"),
        AppearanceColor(AppearancePalette().popup_muted), 0, false);
    const std::map<std::string, std::pair<const char*, const char*>> kLabels = {
        {"camera", {"الكاميرا", "Camera"}},
        {"microphone", {"الميكروفون", "Microphone"}},
        {"location", {"الموقع", "Location"}},
        {"notifications", {"الإشعارات", "Notifications"}},
        {"clipboard", {"الحافظة", "Clipboard"}},
        {"midi", {"MIDI", "MIDI"}},
        {"protected_media", {"الوسائط المحمية", "Protected media"}},
    };
    for (size_t i = 0; i < perms_.size(); ++i) {
      auto it = kLabels.find(perms_[i].first);
      std::string label = it == kLabels.end()
                              ? perms_[i].first
                              : t(it->second.first, it->second.second);
      std::string decision =
          perms_[i].second == "allow"
              ? t("سماح", "Allow")
              : perms_[i].second == "block" ? t("حظر", "Block")
                                             : t("سؤال", "Ask");
      add(label + ":  " + decision + "  ›", AppearanceColor(AppearancePalette().popup_text),
          100 + static_cast<int>(i), true);
    }
    add(t("مسح كوكيز هذا الموقع", "Clear this site's cookies"),
        AppearanceColor(AppearancePalette().popup_text), 1, true);
    add(t("كل أذونات المواقع", "All site permissions"), AppearanceColor(AppearancePalette().popup_muted), 2,
        true);
    add(t("إغلاق", "Close"), AppearanceColor(AppearancePalette().popup_muted), 3, true);
    window->Show();
    Log("SITE_INFO_SHOWN", origin_);
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 0 || finished_) return;
    std::string action;
    if (id >= 100 && id < 100 + static_cast<int>(perms_.size()))
      action = "perm:" + perms_[id - 100].first;
    else if (id == 1) action = "clear-cookies";
    else if (id == 2) action = "all-permissions";
    // موجة 17أ: لا إعادة بناء هنا؛ الإغلاق المتزامن
    // داخل النقرة وحده كان يدمّر الزر المضغوط أثناء
    // توزيعه. القرار والإغلاق في مهمة UI تالية،
    // والإغلاق محروس بـdestroyed_ (القرار لا يضيع).
    finished_ = true;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<SiteInfoPopup> self,
                               std::string act) {
                              Log("POPUP_ACTION_DEFERRED",
                                  "siteinfo action=" +
                                      (act.empty() ? "close" : act));
                              if (!act.empty() && self->on_action_)
                                self->on_action_(act);
                              if (!self->destroyed_ && self->window_)
                                self->window_->Close();
                            },
                            CefRefPtr<SiteInfoPopup>(this), action));
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    destroyed_ = true;
    window_ = nullptr;
  }

 private:
  std::string origin_;
  bool secure_;
  int blocked_;
  bool finished_ = false;
  bool destroyed_ = false;
  std::vector<std::pair<std::string, std::string>> perms_;
  std::function<void(std::string)> on_action_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(SiteInfoPopup);
};


// نافذة سؤال إذن موقع: سماح/حظر مع حفظ، أو رفض مرة.
class PermissionPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  PermissionPopup(std::string origin, uint32_t bits,
                  CefRefPtr<CefPermissionPromptCallback> callback,
                  std::string dir)
      : origin_(std::move(origin)), bits_(bits), callback_(callback),
        dir_(std::move(dir)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(g_opt.width / 2 - 220, 120, 440, 348);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("Permission");
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 16;
    settings.inside_border_vertical_spacing = 12;
    settings.between_child_spacing = 8;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, int id, bool enabled) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      btn->SetEnabledTextColors(AppearanceColor(AppearancePalette().popup_text));  // WAVE13-UI فاتح
      btn->SetHorizontalAlignment(
          g_profile.Ar() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                         : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(408, 36));
      btn->SetMaximumSize(CefSize(408, 36));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
    };
    bool ar = g_profile.Ar();
    char names[512];
    int nn = onyx_permission_names(static_cast<int>(bits_), ar ? 1 : 0, names, sizeof(names));
    std::string perm_names = nn > 0 ? std::string(names, nn) : "";
    add((ar ? "طلب إذن من: " : "Permission request from: ") + origin_, 0,
        false);
    add((ar ? "الإذن المطلوب: " : "Requested: ") + perm_names, 0, false);
    add(ar ? "سماح وحفظ لهذا الموقع" : "Allow and remember", 1, true);
    // TEAM9: عمر إذن صريح — سماح حتى إغلاق الصفحة.
    add(ar ? "سماح حتى إغلاق الصفحة" : "Allow until page closes", 4, true);
    add(ar ? "حظر وحفظ لهذا الموقع" : "Block and remember", 2, true);
    add(ar ? "رفض هذه المرة" : "Deny once", 3, true);
    window->Show();
    Log("PERMISSION_PROMPT_SHOWN", origin_);
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 0 || answered_) return;
    // موجة 17أ: لا إعادة بناء هنا؛ الحفظ وContinue
    // والإغلاق كانوا متزامنين داخل النقرة فيدمّر
    // الإغلاق الزر المضغوط أثناء توزيعه. الجواب
    // يُعلَّم عند الضغطة (فلا رفض إغلاق يسبقه) ويُنفَّذ
    // كله في مهمة UI تالية؛ الإغلاق محروس بـdestroyed_.
    answered_ = true;
    Log("PERMISSION_PROMPT_ANSWER", std::to_string(id));
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<PermissionPopup> self, int bid) {
                              Log("POPUP_ACTION_DEFERRED",
                                  "permission id=" + std::to_string(bid));
                              const std::pair<uint32_t, const char*>
                                  kPerms[] = {
                                      {1u << 2, "camera"},
                                      {1u << 4, "clipboard"},
                                      {1u << 8, "location"},
                                      {1u << 12, "microphone"},
                                      {1u << 13, "midi"},
                                      {1u << 15, "notifications"},
                                      {1u << 18, "protected_media"}};
                              if (bid == 1 || bid == 2) {
                                for (auto& [bit, key] : kPerms) {
                                  if (self->bits_ & bit) {
                                    Stage45Action(
                                        "permissions",
                                        "action=set&origin=" +
                                            UrlEncode(self->origin_) +
                                            "&perm=" + key +
                                            "&decision=" +
                                            (bid == 1 ? "allow" : "block"),
                                        self->dir_);
                                  }
                                }
                              }
                              // TEAM9: عمر المنح (حفظ=3، مرة=0).
                              if (bid == 1 || bid == 4) {
                                for (auto& [bit, key] : kPerms)
                                  if (self->bits_ & bit)
                                    HostSurfaceEvent(
                                        "permission-grant",
                                        self->origin_ + "\t" + key +
                                            "\t" +
                                            (bid == 1 ? "3" : "0"));
                              }
                              auto callback = self->callback_;
                              self->callback_ = nullptr;
                              if (callback)
                                callback->Continue(
                                    bid == 1 || bid == 4
                                        ? CEF_PERMISSION_RESULT_ACCEPT
                                        : CEF_PERMISSION_RESULT_DENY);
                              if (!self->destroyed_ && self->window_)
                                self->window_->Close();
                            },
                            CefRefPtr<PermissionPopup>(this), id));
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    destroyed_ = true;
    window_ = nullptr;
    // إغلاق بلا جواب = رفض، لا callback معلق (S45-08).
    // جواب مُعلَّم مهمته المؤجلة تملك callback فلا
    // يُصفَّر هنا وإلا ضاع Continue بينهما.
    if (!answered_ && callback_) {
      callback_->Continue(CEF_PERMISSION_RESULT_DENY);
      Log("PERMISSION_PROMPT_CLOSED_DENY", origin_);
      callback_ = nullptr;
    }
  }

 private:
  std::string origin_;
  uint32_t bits_;
  bool answered_ = false;
  bool destroyed_ = false;
  std::string dir_;
  CefRefPtr<CefPermissionPromptCallback> callback_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(PermissionPopup);
};


// TEAM11: نافذة موافقة أصل محفظة ONYX RUST Wallet.
// الأصل من إطار المتصفح عند المضيف لا من نص صفحة،
// وكلمة مرور فتح المحفظة اختيارية هنا (مقفلة) وتُمرر
// لRust مرة واحدة ولا تُسجَّل. إغلاق بلا جواب = رفض.
class WalletPopup : public CefWindowDelegate,
                    public CefButtonDelegate,
                    public CefTextfieldDelegate {
 public:
  WalletPopup(std::string origin,
              std::function<void(std::string, std::string)> on_decision,
              std::string summary = "", bool is_sign = false)
      : origin_(std::move(origin)),
        on_decision_(std::move(on_decision)),
        summary_(std::move(summary)),
        is_sign_(is_sign) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    // WAVE14-UI: ارتفاع على قدر الصفوف (6×36+فراغات
    // وحدود=280) لا 380 تترك فراغًا أبيض أسفل القرار.
    if (!is_sign_) return CefRect(g_opt.width / 2 - 220, 110, 440, 304);
    // TEAM13: صفوف ملخص 24px حتى 14 سطرًا؛ الارتفاع
    // محسوب من الصفوف نفسها (280+32/سطر) فلا قصّ
    // صامت لملخص توقيع طويل كما سقف 8 أسطر السابق.
    int lines = static_cast<int>(SummaryLines().size());
    int height = std::min(740, 280 + lines * 32);
    int y = height <= 680 ? 60 : 30;
    return CefRect(g_opt.width / 2 - 260, y, 520, height);
  }
  // أسطر ملخص التوقيع ملفوفة لعرض النافذة؛ الملخص
  // نفسه من Rust ولا يدخل سجلًا.
  std::vector<std::string> SummaryLines() const {
    // لفّ عند 64 نقطة ترميز بحدود UTF-8 (substr بايتات
    // كان يشق عربيًا)، وسقف 14 سطرًا بسطر اقتطاع
    // صريح بدل حذف صامت (TEAM13).
    const size_t kMaxLines = 14;
    std::vector<std::string> lines;
    size_t pos = 0;
    bool truncated = false;
    while (pos <= summary_.size()) {
      size_t nl = summary_.find('\n', pos);
      std::string line = summary_.substr(
          pos, nl == std::string::npos ? std::string::npos : nl - pos);
      while (true) {
        size_t bytes = 0;
        size_t chars = 0;
        while (bytes < line.size() && chars < 64) {
          unsigned char c = static_cast<unsigned char>(line[bytes]);
          size_t step = c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
          if (bytes + step > line.size()) step = 1;
          bytes += step;
          chars++;
        }
        if (lines.size() >= kMaxLines) {
          truncated = true;
          break;
        }
        lines.push_back(line.substr(0, bytes));
        if (bytes >= line.size()) break;
        line = line.substr(bytes);
      }
      if (truncated || nl == std::string::npos) break;
      pos = nl + 1;
      if (pos > summary_.size()) break;
    }
    if (truncated && !lines.empty())
      lines.back() = "[summary display truncated]";
    return lines;
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("ONYX RUST Wallet");
    // WAVE14-UI: ثيم فاتح كباقي المنبثقات (حد موجة 13
    // المعلن: WalletPopup لم يُلمس). قبلها: سطح داكن
    // kSurface ونص أبيض فوق أزرار بيضاء من ثيم Views
    // فأزرار القرار مختفية وفراغات سوداء (لقطة قبل).
    // ApplyOnyxTheme قبل الإظهار كما Shields، وصفوف
    // بيضاء بنص #202124 كما Permission، والموافقة
    // بنص لهجة زرقاء مرئي على الأبيض.
    ApplyOnyxTheme(window);
    window->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 16;
    settings.inside_border_vertical_spacing = 12;
    settings.between_child_spacing = 8;
    window->SetToBoxLayout(settings);
    bool ar = g_profile.Ar();
    auto add = [&](const std::string& text, int id, bool enabled,
                   int height = 36, int font_px = 14) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      // الموافقة (id=1) بنص لهجة زرقاء: خلفية زر CEF
      // من ثيم النافذة لا SetBackgroundColor (درس
      // Shields) فزر مملوء بنص أبيض ظهر أبيض على أبيض
      // في لقطة بعد الأولى. الرفض ثانوي، وصفوف العرض
      // المعطلة بنفس لونها لا رمادي يبتلعها.
      cef_color_t fg = id == 1   ? AppearanceColor(AppearancePalette().accent)
                       : id == 3 ? AppearanceColor(AppearancePalette().popup_muted)
                                 : AppearanceColor(AppearancePalette().popup_text);
      btn->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_bg));
      btn->SetHorizontalAlignment(ar ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                     : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetEnabledTextColors(fg);
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, fg);
      btn->SetEnabled(enabled);
      int btn_width = is_sign_ ? 488 : 408;
      btn->SetMinimumSize(CefSize(btn_width, height));
      btn->SetMaximumSize(CefSize(btn_width, height));
      btn->SetFontList("sans-serif, " + std::to_string(font_px) + "px");
      window->AddChildView(btn);
      return btn;
    };
    add(is_sign_
            ? (ar ? "ONYX RUST Wallet — طلب توقيع"
                  : "ONYX RUST Wallet — signing request")
            : (ar ? "ONYX RUST Wallet — طلب اتصال"
                  : "ONYX RUST Wallet — connect request"),
        0, false);
    add(origin_, 0, false);
    if (is_sign_) {
      for (const auto& line : SummaryLines()) add(line, 0, false, 24, 12);
      add(ar ? "راجع الملخص: الموافقة توقّع/ترسل كما هو معروض."
             : "Review: approving signs/sends exactly as shown.",
          0, false);
    } else {
      add(ar ? "الموقع يطلب رؤية حسابك. لا توقيع ولا معاملة بهذه الموافقة."
             : "This site asks to see your account. No signing or transaction.",
          0, false);
    }
    password_ = CefTextfield::CreateTextfield(this);
    password_->SetPlaceholderText(
        ar ? "كلمة مرور المحفظة (إن كانت مقفلة)"
           : "Wallet password (if locked)");
    password_->SetPasswordInput(true);
    password_->SetBackgroundColor(AppearanceColor(AppearancePalette().popup_hover));
    // TEAM11-VIS: CefTextfield بلا SetMinimum/MaximumSize؛
    // SetSize كما محرر المجموعة (كان يكسر بناء المضيف).
    password_->SetSize(CefSize(is_sign_ ? 488 : 408, 36));
    window->AddChildView(password_);
    if (is_sign_) {
      add(ar ? "موافقة وتوقيع" : "Approve and sign", 1, true);
    } else {
      add(ar ? "موافقة وتذكّر هذا الموقع" : "Approve and remember this site",
          1, true);
      add(ar ? "موافقة مرة واحدة" : "Approve once", 2, true);
    }
    add(ar ? "رفض" : "Reject", 3, true);
    window->Show();
    if (password_) password_->RequestFocus();
    Log(is_sign_ ? "WALLET_SIGN_PROMPT_SHOWN" : "WALLET_PROMPT_SHOWN",
        origin_);
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 0 || answered_) return;
    answered_ = true;
    std::string decision =
        is_sign_ ? (id == 1 ? "approve" : "reject")
                 : (id == 1   ? "approve-remember"
                    : id == 2 ? "approve-once"
                              : "reject");
    std::string password =
        password_ ? password_->GetText().ToString() : "";
    if (password_) password_->SetText("");
    Log("WALLET_PROMPT_ANSWER", decision + " " + origin_);
    // موجة 17أ: لا إعادة بناء هنا؛ تسليم القرار
    // والإغلاق كانا متزامنين داخل النقرة. يُسلَّم
    // القرار في مهمة UI تالية (كلمة المرور تُملى
    // أصفارًا بعد التسليم كما كانت) والإغلاق محروس
    // بـdestroyed_ فلا يضيع قرار ولا يُلمس ميت.
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<WalletPopup> self,
                               std::string dec, std::string pw) {
                              Log("POPUP_ACTION_DEFERRED",
                                  "wallet decision=" + dec);
                              if (self->on_decision_)
                                self->on_decision_(dec, pw);
                              std::fill(pw.begin(), pw.end(), '\0');
                              if (!self->destroyed_ && self->window_)
                                self->window_->Close();
                            },
                            CefRefPtr<WalletPopup>(this), decision,
                            password));
    std::fill(password.begin(), password.end(), '\0');
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    destroyed_ = true;
    window_ = nullptr;
    if (!answered_ && on_decision_) {
      answered_ = true;
      Log("WALLET_PROMPT_CLOSED_REJECT", origin_);
      on_decision_("reject", "");
    }
  }

 private:
  std::string origin_;
  std::function<void(std::string, std::string)> on_decision_;
  std::string summary_;
  bool is_sign_ = false;
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefTextfield> password_;
  bool answered_ = false;
  bool destroyed_ = false;
  IMPLEMENT_REFCOUNTING(WalletPopup);
};
