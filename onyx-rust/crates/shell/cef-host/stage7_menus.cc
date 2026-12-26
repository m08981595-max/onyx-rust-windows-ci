// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: قائمة داكنة/أوامر/اقتراحات عنوان/لوحة مفاتيح/اختصارات

#include "stage7_window.h"

#include "ext_popup_size.h"


// TEAM12 VIS: تحويل نموذج القائمة القائم (أوامر/
// حالات/فرعيات/اختصارات) إلى صفوف overlay داكنة.
// النموذج مصدر الحقيقة الوحيد فلا قائمة ثانية تنحرف.
// TEAM13: الاختصار وحالة التمكين منفصلان عن التسمية.
std::vector<MenuController::DarkMenuEntry> MenuController::ConvertMenu(
    CefRefPtr<CefMenuModel> model) {
  std::vector<DarkMenuEntry> out;
  if (!model) return out;
  for (size_t i = 0; i < model->GetCount(); ++i) {
    DarkMenuEntry e;
    auto type = model->GetTypeAt(i);
    e.command = model->GetCommandIdAt(i);
    e.label = model->GetLabelAt(i).ToString();
    // TEAM13: تسميات CEF الافتراضية تحمل & اختصار
    // لوحة مفاتيح (&Back)؛ تُنزع فلا تظهر للمستخدم.
    {
      std::string clean;
      for (size_t k = 0; k < e.label.size(); ++k) {
        if (e.label[k] == '&' && k + 1 < e.label.size() &&
            e.label[k + 1] != '&')
          continue;
        clean += e.label[k];
        if (e.label[k] == '&') ++k;  // && -> &
      }
      e.label = clean;
    }
    e.separator = type == MENUITEMTYPE_SEPARATOR;
    e.checkable = type == MENUITEMTYPE_CHECK || type == MENUITEMTYPE_RADIO;
    e.checked = e.checkable && model->IsCheckedAt(i);
    e.enabled = e.separator || model->IsEnabledAt(i);
    int key = 0;
    bool shift = false, ctrl = false, alt = false;
    if (!e.separator &&
        model->GetAcceleratorAt(i, key, shift, ctrl, alt) && key > 0) {
      std::string acc;
      if (ctrl) acc += "Ctrl+";
      if (shift) acc += "Shift+";
      if (alt) acc += "Alt+";
      acc += static_cast<char>(key);
      e.accel = acc;
    }
    if (type == MENUITEMTYPE_SUBMENU) {
      auto sub_model = model->GetSubMenuAt(i);
      e.submenu = static_cast<int>(menu_subs_.size());
      menu_subs_.push_back({});
      menu_sub_titles_.push_back(e.label);
      auto converted = ConvertMenu(sub_model);
      menu_subs_[static_cast<size_t>(e.submenu)] = converted;
    }
    out.push_back(e);
  }
  return out;
}
void MenuController::HideDarkMenu() {
  if (menu_overlay_) {
    menu_overlay_->Destroy();
    menu_overlay_ = nullptr;
  }
  if (menu_scrim_overlay_) {
    menu_scrim_overlay_->Destroy();
    menu_scrim_overlay_ = nullptr;
    menu_scrim_view_ = nullptr;
  }
  // TEAM13: إخفاء قائمة سياق بلا اختيار يلغي
  // callback عند CEF مرة واحدة، فلا يبقى معلّقًا
  // ولا يُنفَّذ أمر لم يختره المستخدم.
  if (ctx_menu_callback_) {
    auto cb = ctx_menu_callback_;
    ctx_menu_callback_ = nullptr;
    cb->Cancel();
    Log("CONTEXT_MENU", "canceled=1");
  }
  menu_kind_.clear();
}
void MenuController::DismissDarkMenu(const std::string& reason) {
  if (!menu_overlay_) return;
  // TEAM14: الإغلاق مؤجل لدورة UI التالية؛ تدمير طبقة
  // النقر الخارجي داخل معالج ضغطها نفسه انهار حيًا
  // (segfault عند إعادة فتح قائمة السياق بعد نقر خارجي).
  int generation = menu_generation_;
  CefPostTask(TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ShellWindow> self, int generation,
                     std::string reason) {
                    if (!self->menus().menu_overlay_ ||
                        self->menus().menu_generation_ != generation)
                      return;
                    std::string kind = self->menus().menu_kind_;
                    self->menus().HideDarkMenu();  // يلغي callback مرة واحدة
                    Log("DARK_MENU",
                        "kind=" + kind + " dismissed=" + reason);
                    self->chrome().RefreshChrome();
                  },
                  CefRefPtr<ShellWindow>(host_), generation, reason));
}
void MenuController::ShowDarkMenu(CefRefPtr<CefMenuModel> model,
                               bool align_right, const std::string& kind) {
  // نقرة ثانية على الزر نفسه تغلق القائمة.
  if (menu_overlay_ && menu_kind_ == kind) {
    HideDarkMenu();
    Log("DARK_MENU", "kind=" + kind + " hidden=1");
    return;
  }
  HideDarkMenu();  // يلغي سياقًا معلّقًا إن وُجد
  host_->chrome().HideSuggestions();
  menu_subs_.clear();
  menu_sub_titles_.clear();
  menu_root_ = ConvertMenu(model);
  if (kind == "extensions") {
    // PINP-06: صفوف الإضافات بفهرسها لترسم باسم/pin/⋮.
    for (auto& e : menu_root_)
      if (e.command >= 7301 &&
          e.command < 7301 + static_cast<int>(ext_menu_exts_.size()))
        e.ext_index = e.command - 7301;
  }
  menu_align_right_ = align_right;
  menu_kind_ = kind;
  menu_win_w_ = host_->window_ ? host_->window_->GetBounds().width : 0;
  // TEAM18-MENU: القائمة الرئيسية بطاقة عائمة كما
  // الصورة 1344×756 — يسارًا في RTL بهامش 10 وتحت
  // الكروم (41+49) بهامش 12 فتبدأ عند y=102، ومرآتها
  // يمينًا في LTR. قوائم التبويب تبقى عند شريطها.
  CefRect wb = host_->window_ ? host_->window_->GetBounds() : CefRect(0,0,g_opt.width,g_opt.height);
  // EXT-002.1.1: قائمة puzzle عرضها 300 (هدف
  // 280–320) في LTR وRTL معًا، ملتصقة بزرها
  // وتحت التولبار فلا تغطيه؛ غيرها كما كان.
  bool ext_menu = kind == "extensions" || kind == "ext-context" ||
                  kind == "ext-remove" || kind == "ext-notice";
  // PINPR-06: سياق/تأكيد إزالة/إشعار بعرض 440 فلا
  // تُقص نصوصها الكاملة؛ puzzle تبقى 300 كما كانت.
  int ext_w = kind == "extensions" ? 300 : 440;
  menu_width_ = ext_menu ? ext_w : 0;
  int menu_w = ext_menu ? ext_w : (host_->chrome().Rtl() ? 501 : 390);
  if (ext_menu && ext_menu_anchor_x_ >= 0)
    menu_anchor_x_ = align_right ? ext_menu_anchor_x_ - menu_w
                                 : ext_menu_anchor_x_;
  else
    menu_anchor_x_ = align_right ? wb.width - menu_w - 8 : 8;
  menu_anchor_x_ =
      std::max(8, std::min(menu_anchor_x_, wb.width - menu_w - 8));
  // تحت كروم الويب المقاس (137) لقائمة التطبيق،
  // وتحت شريط التبويبات المقاس (66) لقائمة التبويبات فوق
  // التولبار كما الأصل. puzzle تحت زرها/التولبار.
  menu_anchor_y_ = ext_menu
      ? std::max(layout::kChromeUiHeight + 6,
                 ext_menu_anchor_y_ >= 0 ? ext_menu_anchor_y_ + 6 : 0)
      : (kind == "app" ? layout::kChromeUiHeight
                       : layout::kChromeTabStripHeight);
  menu_avail_h_ =
      std::max(200, wb.height - menu_anchor_y_ - 8);
  RenderDarkMenu(menu_root_, "");
}

// TEAM13: قائمة سياق الويب داكنة عند نقطة النقر.
// إحداثيات params بإحداثيات عرض المتصفح؛ تُحوَّل
// لإحداثيات النافذة عبر العرض نفسه
// (ConvertPointToWindow) فلا تخمين لارتفاع الكروم.
// الموضع النهائي بمنطق Rust (menu_anchor): RTL
// تنفتح يسارًا، انقلاب فوق النقر، حبس داخل النافذة.
void MenuController::ShowContextMenu(
    CefRefPtr<CefMenuModel> model, int browser_id, int view_x, int view_y,
    CefRefPtr<CefRunContextMenuCallback> callback) {
  CefPoint point(view_x, view_y);
  for (auto& tab : host_->tabs().tabs_) {
    if (tab.browser_id == browser_id && tab.view) {
      tab.view->ConvertPointToWindow(point);
      break;
    }
  }
  int click_x = point.x;
  int click_y = point.y;
  HideDarkMenu();  // سياق سابق يُلغى قبل الجديد
  host_->chrome().HideSuggestions();
  menu_subs_.clear();
  menu_sub_titles_.clear();
  menu_root_ = ConvertMenu(model);
  menu_kind_ = "context";
  menu_width_ = 0;
  menu_align_right_ = false;  // مرساة نقطة النقر ثابتة
  menu_win_w_ = host_->window_ ? host_->window_->GetBounds().width : 0;
  ctx_menu_callback_ = callback;
  const int kWidth = 320;  // brave_layout MENU_WIDTH
  int rows = 0, seps = 0;
  for (auto& e : menu_root_) (e.separator ? seps : rows)++;
  // TEAM13: المتاح أكبر جهة حول النقر (تحته/فوقه)
  // فتبقى القائمة مثبتة عند النقر وتنكمش صفوفها،
  // بدل ملء النافذة وتغطية الشريط كما أول لقطة.
  int avail = std::max({200, g_opt.height - 8 - click_y, click_y - 8});
  int row_h = onyx_menu_row_height(rows, seps, avail, 14);
  // TEAM14: مرساة على ارتفاع العرض الممرَّر لا المحتوى
  // الكامل، فلا تنقلب القائمة بلا حاجة عند الفائض.
  int height = std::min(14 + rows * row_h + seps * 9, avail);
  int x = 8, y = 8;
  onyx_menu_anchor(g_opt.width, g_opt.height, kWidth, height, click_x,
                   click_y, host_->chrome().Rtl() ? 1 : 0, &x, &y);
  menu_anchor_x_ = x;
  menu_anchor_y_ = y;
  menu_avail_h_ = avail;
  Log("CONTEXT_MENU", "rows=" + std::to_string(rows) +
                          " seps=" + std::to_string(seps) +
                          " click=" + std::to_string(click_x) + "," +
                          std::to_string(click_y) +
                          " anchor=" + std::to_string(x) + "," +
                          std::to_string(y) +
                          " rtl=" + (host_->chrome().Rtl() ? "1" : "0"));
  RenderDarkMenu(menu_root_, "");
}
void MenuController::RenderDarkMenu(const std::vector<DarkMenuEntry>& entries,
                                 const std::string& title) {
  if (!host_->window_) return;
  // TEAM18-MENU: بطاقة القائمة كما الصورة المعتمدة
  // 1344×756 مقاسة بالبكسل: عرض 324 (x=10..334)،
  // زوايا 12، سطح بني داكن شبه شفاف تظهر الخلفية
  // خلفه، حد دافئ خافت، نص كريمي واختصار/أيقونة
  // كريمي خافت — لا خط ذهبي علوي ولا لوح أسود ملتصق.
  const int kWidth =
      menu_width_ > 0 ? menu_width_ : (host_->chrome().Rtl() ? 501 : 390);
  const int kRadius = 8;
  // TEAM18-MENU حكم بصري: ألفا 242 لا 224 حتى لا
  // تنفذ شرائح NTP من صف خروج، وسطح أفتح قليلًا
  // نحو وسيط الصورة (35,32,27) فوق خلفية داكنة.
  // Fix D: ألوان القائمة من لوحة المظهر الموحدة؛
  // الفاتح حرفيًا كما كان والداكن مقابله.
  const auto& mp = AppearancePalette();
  const cef_color_t kMenuBg = AppearanceColor(mp.popup_bg);
  const cef_color_t kClear = CefColorSetARGB(0, 0, 0, 0);
  const cef_color_t kMenuText = AppearanceColor(mp.popup_text);
  const cef_color_t kMenuMuted = AppearanceColor(mp.popup_muted);
  const cef_color_t kMenuIcon = AppearanceColor(mp.popup_muted);
  const cef_color_t kMenuDisabled = AppearanceColor(mp.popup_muted);
  const cef_color_t kMenuSep = AppearanceColor(mp.popup_border);
  const cef_color_t kMenuBorder = AppearanceColor(mp.popup_border);
  int rows = 0, seps = 0;
  for (auto& e : entries) (e.separator ? seps : rows)++;
  if (!title.empty()) rows++;  // صف رجوع
  // صف 36 كما النموذج؛ عند ضيق النافذة ينكمش بمنطق
  // Rust حتى يظهر كل أمر (لا قصّ) ويُسجَّل.
  int avail = menu_avail_h_ > 0 ? menu_avail_h_
                                : std::max(200, g_opt.height - 92);
  int row_h = onyx_menu_row_height(rows, seps, avail, 2 * kRadius);
  int height = 2 * kRadius + rows * row_h + seps * 9;
  auto panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(kWidth, height, kClear));
  panel->SetBackgroundColor(kClear);
  CefBoxLayoutSettings settings;
  settings.horizontal = false;
  settings.inside_border_horizontal_spacing = 0;
  settings.inside_border_vertical_spacing = 0;
  settings.between_child_spacing = 0;
  panel->SetToBoxLayout(settings);
  // شريطا زاوية علوي/سفلي: صورة قوس AA خارجها شفاف
  // تمامًا فتظهر خلفية NTP، وعلى القوس حد 1px وداخله
  // سطح البطاقة؛ الوسط حد علوي/سفلي 1px فوق السطح.
  auto corner_img = [&](bool left, bool top) {
    const int n = kRadius;
    std::vector<uint8_t> px(n * n * 4, 0);
    for (int y = 0; y < n; ++y)
      for (int x = 0; x < n; ++x) {
        float acc[4] = {0, 0, 0, 0};
        const int kSub = 4;
        for (int sy = 0; sy < kSub; ++sy)
          for (int sx = 0; sx < kSub; ++sx) {
            float qx = x + (sx + 0.5f) / kSub;
            float qy = y + (sy + 0.5f) / kSub;
            float cx = left ? n : 0, cy = top ? n : 0;
            float d = std::sqrt((qx - cx) * (qx - cx) +
                                (qy - cy) * (qy - cy));
            if (d > n) continue;  // خارج القوس: شفاف
            cef_color_t c = d > n - 1 ? kMenuBorder : kMenuBg;
            acc[0] += CefColorGetR(c); acc[1] += CefColorGetG(c);
            acc[2] += CefColorGetB(c); acc[3] += CefColorGetA(c);
          }
        uint8_t* o = &px[(y * n + x) * 4];
        for (int i = 0; i < 4; ++i)
          o[i] = static_cast<uint8_t>(acc[i] / (kSub * kSub) + 0.5f);
      }
    auto img = CefImage::CreateImage();
    img->AddBitmap(1.0f, n, n, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
    return img;
  };
  auto add_band = [&](bool top) {
    auto band = CefPanel::CreatePanel(
        new SizedPanelDelegate(kWidth, kRadius, kClear));
    band->SetBackgroundColor(kClear);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    auto bl = band->SetToBoxLayout(hs);
    auto corner = [&](bool left) {
      auto b = CefLabelButton::CreateLabelButton(host_, "");
      // PINPR-05: زاوية بطاقة القائمة بمعرّفها المنفصل
      // 400003 لا معرّف scrim الفقاعة 400001؛ نقرها
      // جزء من القائمة فلا يغلق فقاعة ولا قائمة.
      b->SetID(400003);
      b->SetInkDropEnabled(false);
      // خلفية زر CEF من الثيم لا الشفاف: الشفاف رسم
      // مربعات سوداء صريحة في اللقطة؛ لون سطح القائمة
      // يذيب الزاوية في البطاقة ويبقى قوس الحد مرئيًا
      // (حد CEF Views المعلن، لا زجاج شفاف حقيقي).
      b->SetBackgroundColor(kMenuBg);
      b->SetMinimumSize(CefSize(kRadius, kRadius));
      b->SetMaximumSize(CefSize(kRadius, kRadius));
      auto img = corner_img(left, top);
      b->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      b->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      b->SetImage(CEF_BUTTON_STATE_PRESSED, img);
      return b;
    };
    auto mid = CefPanel::CreatePanel(new SizedPanelDelegate(
        kWidth - 2 * kRadius, kRadius, kClear));
    mid->SetBackgroundColor(kClear);
    CefBoxLayoutSettings vs;
    vs.horizontal = false;
    mid->SetToBoxLayout(vs);
    auto edge = CefPanel::CreatePanel(new SizedPanelDelegate(
        kWidth - 2 * kRadius, 1, kMenuBorder));
    edge->SetBackgroundColor(kMenuBorder);
    auto fill = CefPanel::CreatePanel(new SizedPanelDelegate(
        kWidth - 2 * kRadius, kRadius - 1, kMenuBg));
    fill->SetBackgroundColor(kMenuBg);
    if (top) { mid->AddChildView(edge); mid->AddChildView(fill); }
    else { mid->AddChildView(fill); mid->AddChildView(edge); }
    band->AddChildView(corner(true));
    band->AddChildView(mid);
    band->AddChildView(corner(false));
    if (bl) bl->SetFlexForView(mid, 1);
    panel->AddChildView(band);
  };
  add_band(true);
  // TEAM13 صف قائمة: حشو بداية 16 كما Brave، تسمية
  // مرنة عند بداية الاتجاه، واختصار/سهم عند نهاية
  // الاتجاه بلون ثانوي. السهم في RTL يشير يسارًا
  // (‹ عند الحافة اليسرى) وفي LTR يمينًا؛ كان ملصقًا
  // بالتسمية وباتجاه خاطئ في لقطة TEAM12. كل جزء
  // زر بنفس المعرف فالنقر في أي مكان بالصف يعمل،
  // والمعطّل رمادي ولا يستجيب.
  // TEAM17: أيقونة بداية كل صف كما قائمة Brave
  // (Leo icons لكل عنصر) بهويتنا: خانة 28 وأيقونة 18
  // عند بداية الاتجاه، وخانة فارغة بنفس العرض لما لا
  // أيقونة له حتى تصطف التسميات. الخريطة بأوامر
  // قائمتنا وفرعياتها وأوامر سياق CEF المعروفة.
  int menu_icons = 0;
  menu_zoom_pct_btn_ = nullptr;  // FIX-C تحديث في المكان
  menu_sidebar_btns_.clear();
  auto menu_icon = [](int command, int /*submenu*/) -> int {
    // معرف الفرعية في command نفسه (GetCommandIdAt)؛
    // submenu فهرس داخلي لا معرف نموذج.
    switch (command) {
      case 900: return icon::kZoomIn;      // تكبير
      case 901: return icon::kTools;       // أدوات أخرى
      case 902: return icon::kHelp;        // مساعدة
      case 904: return icon::kPrinter;     // طباعة وPDF
      case 906: return icon::kBookmark;    // الإشارات المرجعية والقوائم
      case 908: return icon::kKey;         // كلمات المرور والملء التلقائي
      case 909: return icon::kHistory;     // السجل
      case 910: return icon::kPuzzle;      // الإضافات
      case 911: return icon::kFind;        // بحث وتعديل
      case 912: return icon::kDownload;    // حفظ ومشاركة
      case kMenuTorWindow: return icon::kShield;
      case kMenuSidebarRow: return icon::kSidebarBars;
      case kMenuZoomRow: return icon::kZoomIn;
      case kMenuNewTab: case kMenuNewWindow: return icon::kPlus;
      case kMenuPrivate: return icon::kShield;
      case kMenuBookmarks: return icon::kBookmark;
      case kMenuHistory: return icon::kHistory;
      case kMenuDownloads: return icon::kDownload;
      case kMenuSettings: return icon::kGear;  // ترس كما الصورة لا شمس
      case kMenuFind: return icon::kFind;
      case kMenuExit: return icon::kExit;
      case kMenuPasswords: return icon::kKey;
      case kMenuPermissions: return icon::kShield;
      case kMenuClearData: return icon::kClose;
      case kMenuExtensions: return icon::kPuzzle;
      case kMenuWallet: return icon::kWallet;
      case kMenuImport: return icon::kDownload;
      case kMenuUpdate: return icon::kSync;
      case kMenuPrint: case kMenuSavePdf: case kMenuPdfPreview:
        return icon::kPrinter;
      case kMenuReader: return icon::kReader;
      case kMenuTranslatePage: return icon::kTranslate;
      case kMenuNews: case kMenuNewsDiscover: return icon::kNews;
      case kMenuPlaylist: case kMenuPlaylistAdd: return icon::kPlaylist;
      case kMenuLeo: case kMenuLeoContext: return icon::kLeo;
      case kMenuSync: return icon::kSync;
      case kMenuVerticalTabs: return icon::kVerticalTabs;
      case kMenuSidebar: return icon::kSidebarBars;
      case kMenuBookmarksBarAlways: return icon::kBookmark;
      case kMenuAbout: case kMenuVersion: return icon::kOnyx;
      case kMenuShortcuts: return icon::kSettings;
      // أوامر سياق CEF الافتراضية المعروفة.
      case 100: return icon::kBack;
      case 101: return icon::kForward;
      case 102: return icon::kReload;
      default: return -1;
    }
  };
  auto add_row = [&](int id, const std::string& label,
                     const std::string& end_text, bool enabled,
                     bool back_arrow, int icon_kind = -1) {
    auto row = CefPanel::CreatePanel(
        new SizedPanelDelegate(kWidth, row_h, kMenuBg));
    row->SetBackgroundColor(kMenuBg);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.between_child_spacing = 0;
    auto row_layout = row->SetToBoxLayout(hs);
    auto mk_btn = [&](const std::string& text, int w, cef_color_t fg,
                      bool align_start) {
      auto btn = CefLabelButton::CreateLabelButton(host_, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      btn->SetBackgroundColor(kClear);
      btn->SetEnabledTextColors(fg);
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, kMenuDisabled);
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(w, row_h));
      btn->SetMaximumSize(CefSize(w, row_h));
      btn->SetFontList("sans-serif, 15px");  // مقاس نص الصورة
      bool right = host_->chrome().Rtl() == align_start;
      btn->SetHorizontalAlignment(right ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                        : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(label);
      return btn;
    };
    auto pad = [&](int w, cef_color_t c = CefColorSetARGB(0, 0, 0, 0)) {
      auto sp = CefPanel::CreatePanel(
          new SizedPanelDelegate(w, row_h, c));
      sp->SetBackgroundColor(c);
      return CefRefPtr<CefView>(sp);
    };
    std::vector<CefRefPtr<CefView>> parts;
    // ترتيب منطقي: [حشو][أيقونة/سهم رجوع][حشو][تسمية]
    // [اختصار/سهم فرعية][حشو نهاية]؛ ينعكس في RTL
    // فالأيقونة عند بداية الاتجاه (يمينًا عربيًا).
    // حد جانبي 1px ثم حشو 13 كما الصورة.
    parts.push_back(pad(1, kMenuBorder));
    parts.push_back(pad(13));
    CefRefPtr<CefLabelButton> label_btn;
    if (back_arrow) {
      // رجوع: السهم عند بداية الاتجاه ويشير عكس
      // اتجاه القراءة (RTL: يمينًا ›، LTR: يسارًا ‹).
      parts.push_back(mk_btn(host_->chrome().Rtl() ? "›" : "‹", 28, kMenuMuted, true));
    } else if (icon_kind >= 0) {
      menu_icons++;
      auto ic_btn = CefLabelButton::CreateLabelButton(host_, "");
      ic_btn->SetID(id);
      ic_btn->SetInkDropEnabled(false);
      ic_btn->SetBackgroundColor(kClear);
      ic_btn->SetEnabled(enabled);
      ic_btn->SetMinimumSize(CefSize(28, row_h));
      ic_btn->SetMaximumSize(CefSize(28, row_h));
      ic_btn->SetAccessibleName(label);
      auto img = icon::Make(static_cast<icon::Kind>(icon_kind), 18,
                            enabled ? kMenuIcon : kMenuDisabled);
      ic_btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      ic_btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      ic_btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
      parts.push_back(ic_btn);
    } else {
      parts.push_back(pad(28));
    }
    parts.push_back(pad(8));
    label_btn = mk_btn(label, 40, enabled ? kMenuText : kMenuDisabled, true);
    parts.push_back(label_btn);
    if (!end_text.empty()) {
      int w = std::clamp(10 + 8 * static_cast<int>(end_text.size()), 24, 195);
      parts.push_back(mk_btn(end_text, w, kMenuMuted, false));
    }
    parts.push_back(pad(13));
    parts.push_back(pad(1, kMenuBorder));
    if (host_->chrome().Rtl()) std::reverse(parts.begin(), parts.end());
    for (auto& v : parts) row->AddChildView(v);
    if (row_layout) row_layout->SetFlexForView(label_btn, 1);
    panel->AddChildView(row);
  };

  // WAVE11-UI: صفا Brave المدمجان — الشريط الجانبي
  // [تشغيل|إخفاء تلقائي|إيقاف] والتكبير [− % + ⛶]
  // أزرار حقيقية داخل الصف لا قائمة فرعية.
  auto add_control_row = [&](const std::string& label, int icon_kind,
      const std::vector<std::tuple<std::string,int,int,bool>>& controls) {
    auto row = CefPanel::CreatePanel(
        new SizedPanelDelegate(kWidth, row_h, kMenuBg));
    row->SetBackgroundColor(kMenuBg);
    CefBoxLayoutSettings hs; hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0; hs.between_child_spacing = 0;
    auto row_layout = row->SetToBoxLayout(hs);
    auto pad = [&](int w, cef_color_t c = CefColorSetARGB(0,0,0,0)) {
      auto sp = CefPanel::CreatePanel(new SizedPanelDelegate(w, row_h, c));
      sp->SetBackgroundColor(c); return CefRefPtr<CefView>(sp);
    };
    auto mk = [&](const std::string& text, int w, int id, bool selected,
                  bool align_start) {
      auto btn = CefLabelButton::CreateLabelButton(host_, text);
      btn->SetID(id); btn->SetInkDropEnabled(false);
      // المحدد: نص أزرق على فاتح — الأبيض على أزرق
      // اختفى في لقطة WAVE11 (خلفية الزر لا تُرسم).
      btn->SetBackgroundColor(selected
          ? CefColorSetARGB(255, 232, 240, 254) : kMenuBg);
      btn->SetEnabledTextColors(selected
          ? CefColorSetARGB(255, 26, 115, 232) : kMenuText);
      if (selected)
        btn->SetTextColor(CEF_BUTTON_STATE_NORMAL,
                          CefColorSetARGB(255, 26, 115, 232));
      btn->SetMinimumSize(CefSize(w, row_h));
      btn->SetMaximumSize(CefSize(w, row_h));
      btn->SetFontList("sans-serif, 14px");
      btn->SetHorizontalAlignment(
          !align_start ? CEF_HORIZONTAL_ALIGNMENT_CENTER
          : host_->chrome().Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                  : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(text.empty() ? label : text);
      return btn;
    };
    std::vector<CefRefPtr<CefView>> parts;
    parts.push_back(pad(1, kMenuBorder));
    parts.push_back(pad(13));
    auto ic_btn = CefLabelButton::CreateLabelButton(host_, "");
    ic_btn->SetID(400002); ic_btn->SetInkDropEnabled(false);
    ic_btn->SetBackgroundColor(kClear);
    ic_btn->SetMinimumSize(CefSize(28, row_h));
    ic_btn->SetMaximumSize(CefSize(28, row_h));
    ic_btn->SetAccessibleName(label);
    auto img = icon::Make(static_cast<icon::Kind>(icon_kind), 18, kMenuIcon);
    ic_btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    ic_btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    ic_btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
    parts.push_back(ic_btn);
    parts.push_back(pad(8));
    auto label_btn = mk(label, 40, 400002, false, true);
    parts.push_back(label_btn);
    for (auto& c : controls) {
      auto btn = mk(std::get<0>(c), std::get<1>(c),
                    100000 + std::get<2>(c), std::get<3>(c), false);
      // FIX-C: احتفظ بزر % وأزرار ثلاثي الشريط لتحديث
      // القائمة المفتوحة في مكانها بلا إغلاق/إعادة رسم.
      if (std::get<2>(c) == kMenuZoomReset) menu_zoom_pct_btn_ = btn;
      if (std::get<2>(c) >= kMenuSidebarOn &&
          std::get<2>(c) <= kMenuSidebarOff)
        menu_sidebar_btns_.push_back(btn);
      parts.push_back(btn);
    }
    parts.push_back(pad(13));
    parts.push_back(pad(1, kMenuBorder));
    if (host_->chrome().Rtl()) std::reverse(parts.begin(), parts.end());
    for (auto& v : parts) row->AddChildView(v);
    if (row_layout) row_layout->SetFlexForView(label_btn, 1);
    panel->AddChildView(row);
  };
  // PINP-06: صف إضافة puzzle كما الأصل بثلاثة أزرار
  // حقيقية: الاسم يفتح popup/الفعل، وزر pin منفصل
  // يبدّل التثبيت، و⋮ يفتح قائمة السياق. المعطّلة
  // اسمها رمادي لا يفتح، وpin/⋮ يعملان.
  auto add_ext_row = [&](const DarkMenuEntry& e) {
    bool ar = host_->chrome().Rtl();
    const auto& ext = ext_menu_exts_[static_cast<size_t>(e.ext_index)];
    auto row = CefPanel::CreatePanel(
        new SizedPanelDelegate(kWidth, row_h, kMenuBg));
    row->SetBackgroundColor(kMenuBg);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.between_child_spacing = 0;
    auto row_layout = row->SetToBoxLayout(hs);
    auto pad = [&](int w, cef_color_t c = CefColorSetARGB(0, 0, 0, 0)) {
      auto sp = CefPanel::CreatePanel(new SizedPanelDelegate(w, row_h, c));
      sp->SetBackgroundColor(c);
      return CefRefPtr<CefView>(sp);
    };
    auto mk = [&](const std::string& text, int w, int id, bool enabled,
                  bool align_start) {
      auto btn = CefLabelButton::CreateLabelButton(host_, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      btn->SetBackgroundColor(kClear);
      btn->SetEnabledTextColors(enabled ? kMenuText : kMenuDisabled);
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, kMenuDisabled);
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(w, row_h));
      btn->SetMaximumSize(CefSize(w, row_h));
      btn->SetFontList("sans-serif, 15px");
      bool right = host_->chrome().Rtl() == align_start;
      btn->SetHorizontalAlignment(right ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                        : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetAccessibleName(text);
      return btn;
    };
    std::vector<CefRefPtr<CefView>> parts;
    parts.push_back(pad(1, kMenuBorder));
    parts.push_back(pad(13));
    auto ic_btn = CefLabelButton::CreateLabelButton(host_, "");
    ic_btn->SetID(100000 + e.command);
    ic_btn->SetInkDropEnabled(false);
    ic_btn->SetBackgroundColor(kClear);
    // PINPR-04: معطّلة رمادية لكن قابلة للنقر لتصل
    // حارس OpenExtAction فيعلن مرئيًا، لا صمت ولا
    // فقاعة محظورة؛ pin/⋮ يعملان كما كانا.
    ic_btn->SetEnabled(true);
    ic_btn->SetMinimumSize(CefSize(28, row_h));
    ic_btn->SetMaximumSize(CefSize(28, row_h));
    ic_btn->SetAccessibleName(e.label);
    auto img = icon::Make(icon::kPuzzle, 18,
                          e.enabled ? kMenuIcon : kMenuDisabled);
    ic_btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    ic_btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    ic_btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
    parts.push_back(ic_btn);
    parts.push_back(pad(8));
    auto name_btn = mk(e.label, 40, 100000 + e.command, true, true);
    if (!e.enabled) {
      name_btn->SetEnabledTextColors(kMenuDisabled);
      name_btn->SetTextColor(CEF_BUTTON_STATE_NORMAL, kMenuDisabled);
      name_btn->SetTextColor(CEF_BUTTON_STATE_HOVERED, kMenuDisabled);
      name_btn->SetTextColor(CEF_BUTTON_STATE_PRESSED, kMenuDisabled);
    }
    parts.push_back(name_btn);
    std::string pin_text = ext.pinned ? (ar ? "فك" : "Unpin")
                                      : (ar ? "تثبيت" : "Pin");
    auto pin_btn = mk(pin_text, ar ? 52 : 56,
                      100000 + 7201 + e.ext_index, true, false);
    pin_btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    parts.push_back(pin_btn);
    auto ctx_btn = mk("⋮", 30, 100000 + 7401 + e.ext_index, true, false);
    ctx_btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    parts.push_back(ctx_btn);
    parts.push_back(pad(13));
    parts.push_back(pad(1, kMenuBorder));
    if (host_->chrome().Rtl()) std::reverse(parts.begin(), parts.end());
    for (auto& v : parts) row->AddChildView(v);
    if (row_layout) row_layout->SetFlexForView(name_btn, 1);
    panel->AddChildView(row);
  };
  if (!title.empty()) add_row(300000, title, "", true, true);
  for (auto& e : entries) {
    if (e.separator) {
      auto sep = CefPanel::CreatePanel(
          new SizedPanelDelegate(kWidth, 9, kMenuBg));
      sep->SetBackgroundColor(kMenuBg);
      CefBoxLayoutSettings vs;
      vs.horizontal = false;
      sep->SetToBoxLayout(vs);
      auto pad1 = CefPanel::CreatePanel(
          new SizedPanelDelegate(kWidth, 4, kMenuBg));
      pad1->SetBackgroundColor(kMenuBg);
      auto line = CefPanel::CreatePanel(
          new SizedPanelDelegate(kWidth, 1, kMenuSep));
      line->SetBackgroundColor(kMenuSep);
      auto pad2 = CefPanel::CreatePanel(
          new SizedPanelDelegate(kWidth, 4, kMenuBg));
      pad2->SetBackgroundColor(kMenuBg);
      sep->AddChildView(pad1);
      sep->AddChildView(line);
      sep->AddChildView(pad2);
      panel->AddChildView(sep);
      continue;
    }
    if (e.ext_index >= 0 &&
        e.ext_index < static_cast<int>(ext_menu_exts_.size())) {
      add_ext_row(e);
      continue;
    }
    if (e.command == kMenuSidebarRow) {
      bool ar = host_->chrome().Rtl();
      // WAVE15-UI: الوضع الحي من المتحكم لا سطر بروفايل
      // قديم (كان يخالف الحالة بعد تبديل من الإعدادات).
      std::string mode = host_->strip().SidebarMode();
      add_control_row(e.label, icon::kSidebarBars, {
          {ar ? "تشغيل" : "On", ar ? 58 : 42, kMenuSidebarOn, mode == "on"},
          {ar ? "إخفاء تلقائي" : "Autohide", ar ? 98 : 78,
           kMenuSidebarAutohide, mode == "autohide"},
          {ar ? "إيقاف" : "Off", ar ? 50 : 42, kMenuSidebarOff, mode == "off"}});
      continue;
    }
    if (e.command == kMenuZoomRow) {
      Tab* tab = host_->tabs().ActiveTab();
      double zoom = tab ? tab->zoom : 0.0;
      int pct = static_cast<int>(std::lround(100.0 * std::pow(1.2, zoom)));
      add_control_row(e.label, icon::kZoomIn, {
          {"−", 34, kMenuZoomOut, false},
          {std::to_string(pct) + "%", 52, kMenuZoomReset, false},
          {"+", 34, kMenuZoomIn, false},
          {"⛶", 40, kMenuFullscreen, false}});
      continue;
    }
    std::string label = e.label;
    if (e.checkable && e.checked) label = "✓ " + label;
    std::string end_text = e.accel;
    if (e.command == kMenuClearData)
      end_text = host_->chrome().Rtl() ? "Ctrl+Shift+مفتاح Del (حذف)"
                                       : "Ctrl+Shift+Del";
    if (e.submenu >= 0) end_text = host_->chrome().Rtl() ? "‹" : "›";
    int id = e.submenu >= 0 ? 200000 + e.submenu : 100000 + e.command;
    add_row(id, label, end_text, e.enabled, false,
            menu_icon(e.command, e.submenu));
  }
  add_band(false);
  Log("TEAM18_MENU",
      "kind=" + menu_kind_ + " width=" + std::to_string(kWidth) +
          " radius=" + std::to_string(kRadius) +
          " x=" + std::to_string(menu_anchor_x_) +
          " y=" + std::to_string(menu_anchor_y_));
  Log("TEAM17_MENU_ICONS",
      "kind=" + menu_kind_ + " icons=" + std::to_string(menu_icons) +
          " rows=" + std::to_string(rows));
  menu_generation_++;
  // TEAM14: طبقة نقر خارجي بملء النافذة تحت القائمة
  // (تُنشأ مرة وتبقى عبر القوائم الفرعية؛ القائمة
  // الجديدة تُضاف بعدها فتبقى فوقها). زر شفاف بصورة
  // شفافة كاملة فلا يرسم سطحًا فوق الصفحة.
  // PINPR-05: حدود النافذة الحية لا أبعاد g_opt
  // الأولية؛ تكبير قبل الفتح أو والقائمة مفتوحة
  // (OnWindowBoundsChanged) يغطي المنطقة الجديدة
  // فيبتلع نقرها ويغلق ولا يصل لما تحتها.
  CefRect live_wb = host_->window_->GetBounds();
  if (!menu_scrim_overlay_) {
    auto scrim = CefLabelButton::CreateLabelButton(host_, "");
    scrim->SetID(400000);
    // TEAM16-RECORDING: بلا ink-drop/hover paint؛
    // زر بملء النافذة أي رسم حالة له يسودّها كلها.
    scrim->SetInkDropEnabled(false);
    scrim->SetBackgroundColor(CefColorSetARGB(0, 0, 0, 0));
    scrim->SetMinimumSize(CefSize(live_wb.width, live_wb.height));
    scrim->SetMaximumSize(CefSize(live_wb.width, live_wb.height));
    scrim->SetAccessibleName(host_->chrome().Rtl() ? "إغلاق القائمة" : "Close menu");
    {
      std::vector<uint8_t> px(4, 0);
      auto img = CefImage::CreateImage();
      img->AddBitmap(1.0f, 1, 1, CEF_COLOR_TYPE_RGBA_8888,
                     CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
      scrim->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      scrim->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      scrim->SetImage(CEF_BUTTON_STATE_PRESSED, img);
    }
    menu_scrim_view_ = scrim;
    menu_scrim_overlay_ =
        host_->window_->AddOverlayView(scrim, CEF_DOCKING_MODE_CUSTOM, false);
    if (menu_scrim_overlay_) {
      menu_scrim_overlay_->SetBounds(
          CefRect(0, 0, live_wb.width, live_wb.height));
      menu_scrim_overlay_->SetVisible(true);
    }
  }
  ResizeDarkMenuScrim(live_wb.width, live_wb.height);
  // TEAM14: تمرير حقيقي عند الفائض: صفوف تنكمش بمنطق
  // Rust حتى 24 كما قبل، وما زاد عن المتاح يُمرَّر
  // بـCefScrollView (عجلة/شريط) بدل قصّ عند حافة
  // النافذة. بلا فائض لا شريط تمرير.
  int view_h = std::min(height, std::max(120, avail));
  bool scroll = height > view_h;
  CefRefPtr<CefView> menu_view = panel;
  if (scroll) {
    auto scroll_view = CefScrollView::CreateScrollView(
        new SizedPanelDelegate(kWidth, view_h, kMenuBg));
    scroll_view->SetBackgroundColor(kMenuBg);
    panel->SetBounds(CefRect(0, 0, kWidth, height));
    scroll_view->SetContentView(panel);
    menu_view = scroll_view;
  }
  if (menu_overlay_) {
    menu_overlay_->Destroy();
    menu_overlay_ = nullptr;
  }
  menu_overlay_ =
      host_->window_->AddOverlayView(menu_view, CEF_DOCKING_MODE_CUSTOM, false);
  if (menu_overlay_) {
    // قائمة فرعية أطول من جذرها لا تُقصّ عند القاع.
    int y = std::min(menu_anchor_y_,
                     std::max(8, live_wb.height - 8 - view_h));
    menu_overlay_->SetBounds(CefRect(menu_anchor_x_, y, kWidth, view_h));
    menu_overlay_->SetVisible(true);
    panel->SetBackgroundColor(kClear);
  }
  Log("DARK_MENU", "kind=" + menu_kind_ +
                       " rows=" + std::to_string(rows) +
                       " seps=" + std::to_string(seps) +
                       " row_h=" + std::to_string(row_h) +
                       " height=" + std::to_string(view_h) +
                       " content_h=" + std::to_string(height) +
                       " scroll=" + (scroll ? "1" : "0") +
                       " width=" + std::to_string(kWidth) +
                       " x=" + std::to_string(menu_anchor_x_) +
                       " y=" + std::to_string(menu_anchor_y_) +
                       " sub=" + (title.empty() ? "0" : "1"));
}
// EXT-002.1 + PINP-06: أوامر قائمة puzzle/سياقها.
// 7200 إدارة، 7201+i تبديل pin، 7301+i فتح popup/فعل
// الإضافة i (نقر اسمها كما الأصل، غير المثبّتة أيضًا)،
// 7401+i قائمة سياقها، و7600..7606 أفعال السياق
// (7604/7605 تأكيد إزالة قديم لم يعد يُعرض: تأكيد
// الإزالة حوار Chromium الأصلي نفسه).
constexpr int kExtMenuManage = 7200;
constexpr int kExtMenuPinBase = 7201;
constexpr int kExtMenuOpenBase = 7301;
constexpr int kExtMenuCtxBase = 7401;
constexpr int kExtCtxOpen = 7600;
constexpr int kExtCtxPin = 7601;
constexpr int kExtCtxManage = 7602;
constexpr int kExtCtxRemove = 7603;
constexpr int kExtCtxRemoveConfirm = 7604;
constexpr int kExtCtxRemoveCancel = 7605;
constexpr int kExtCtxToggle = 7606;
// PINPRR-03: نص معلومات طويل (اسم إضافة) يُلفّ على
// صفوف كاملة بلا قصّ بعرض 440: كلمات حتى 40 محرفًا
// للصف، وكلمة أطول تُكسر عند حد محرف UTF-8 لا بايت.
// كل صف معطّل بمعرّف معلومات وحيد 7610+ فلا فعل له.
static std::vector<std::string> WrapMenuInfoText(
    const std::string& text) {
  const size_t kMaxCp = 40;
  auto cp_len = [](const std::string& t) {
    size_t n = 0;
    for (unsigned char c : t)
      if ((c & 0xC0) != 0x80) ++n;
    return n;
  };
  std::vector<std::string> words;
  size_t start = 0;
  while (start <= text.size()) {
    size_t sp = text.find(' ', start);
    std::string word = text.substr(
        start, sp == std::string::npos ? std::string::npos : sp - start);
    while (cp_len(word) > kMaxCp) {
      size_t bytes = 0, cp = 0;
      while (bytes < word.size() && cp < kMaxCp) {
        ++bytes;
        while (bytes < word.size() &&
               (static_cast<unsigned char>(word[bytes]) & 0xC0) == 0x80)
          ++bytes;
        ++cp;
      }
      words.push_back(word.substr(0, bytes));
      word = word.substr(bytes);
    }
    if (!word.empty()) words.push_back(word);
    if (sp == std::string::npos) break;
    start = sp + 1;
  }
  std::vector<std::string> lines;
  std::string line;
  for (auto& word : words) {
    if (!line.empty() && cp_len(line) + 1 + cp_len(word) > kMaxCp) {
      lines.push_back(line);
      line = word;
    } else {
      if (!line.empty()) line += ' ';
      line += word;
    }
  }
  if (!line.empty() || lines.empty()) lines.push_back(line);
  return lines;
}
static void AddWrappedInfo(CefRefPtr<CefMenuModel> model,
                           const std::string& text, int* next_id) {
  for (auto& line : WrapMenuInfoText(text)) {
    model->AddItem(*next_id, line);
    model->SetEnabled(*next_id, false);
    ++(*next_id);
  }
}
void MenuController::ShowExtNotice(
    const onyx_ext::NativeExtension& e, const std::string& kind,
    int anchor_x, int anchor_y) {
  // PINPR-04/06: إعلان مرئي بنص كامل في قائمة إشعار
  // ملتصقة بالأيقونة، لا سجل وحده ولا فقاعة خطأ.
  ext_menu_anchor_x_ = anchor_x;
  ext_menu_anchor_y_ = anchor_y;
  bool ar = host_->chrome().Rtl();
  auto model = CefMenuModel::CreateMenuModel(host_);
  // PINPRR-03: الاسم الطويل ملفوف كاملًا بلا قصّ.
  // PINPRRRRR-02: غياب الاسم (فارغ أو المعرّف نفسه)
  // يُعرض معرّفًا معلن السبب لا معرّفًا خامًا وحده.
  int info_id = 7610;
  std::string title = e.name;
  if (title.empty() || title == e.id)
    title = ar ? "إضافة " + e.id + " (الاسم غير متاح)"
               : "Extension " + e.id + " (name unavailable)";
  AddWrappedInfo(model, title, &info_id);
  // PINPRRRR-03: رفض تبديل pin إعلان مرئي بنتيجته
  // الفعلية في كل أسطح التبديل، لا نجاح كاذب ولا
  // إسقاط في السجل وحده.
  std::string message;
  if (kind == "disabled") {
    message = ar ? "الإضافة معطّلة" : "Extension is disabled";
  } else if (kind == "pin-ineligible") {
    message = ar ? "لن تُثبّت في شريط الأدوات: تسجيلها غير مؤهل "
                   "للتثبيت؛ لم تُكتب نية"
                 : "Not pinned to toolbar: its registration is "
                   "ineligible; no intent was written";
  } else if (kind == "pin-unreadable") {
    message = ar ? "لن يتغيّر تثبيتها: تعذّرت قراءة سجل "
                   "الإضافات؛ لم تُكتب نية"
                 : "Pin unchanged: extension registry is "
                   "unreadable; no intent was written";
  } else if (kind == "pin-write-failed") {
    message = ar ? "لن يتغيّر تثبيتها: تعذّرت كتابة نية التثبيت"
                 : "Pin unchanged: could not write the pin intent";
  } else if (kind == "immediate-disabled") {
    // IMMR-04: كود صفحة مفتوحة قد يستمر حتى إعادة
    // تحميل/تنقل؛ لا ادعاء توقف خلال ثوانٍ.
    message = ar ? "عُطّلت فورًا؛ لا تعمل في صفحات جديدة، "
                   "وكود صفحة مفتوحة قد يستمر حتى إعادة "
                   "تحميلها أو التنقل منها"
                 : "Disabled now; it does not run on new "
                   "pages, and code in an open page may "
                   "continue until reload or navigation";
  } else if (kind == "immediate-enabled") {
    message = ar ? "فُعّلت فورًا" : "Enabled now";
  } else if (kind == "immediate-removed") {
    message = ar ? "أُزيلت فورًا من السجل والقرص؛ كود "
                   "صفحة مفتوحة قد يستمر حتى إعادة "
                   "تحميلها أو التنقل منها"
                 : "Removed now from registry and disk; "
                   "code in an open page may continue "
                   "until reload or navigation";
  } else if (kind == "immediate-cancelled") {
    message = ar ? "أُلغيت الإزالة؛ لم يتغير شيء"
                 : "Removal cancelled; nothing changed";
  } else if (kind.rfind("immediate-failed", 0) == 0) {
    message = ar ? "تعذّر تطبيق الفعل فورًا؛ لم يُكتب طابور"
                 : "Could not apply now; no queue was written";
  } else {
    message = ar ? "بلا نافذة منبثقة (فعل النقر غير متاح محليًا)"
                 : "No popup (action click unavailable locally)";
  }
  AddWrappedInfo(model, message, &info_id);
  Log("EXT_ACTION_NOTICE",
      "kind=" + kind + " id=" + e.id + " visible=1");
  ShowDarkMenu(model, !ar, "ext-notice");
}
// CORE-EXT-IMMEDIATE-ACTIONS: نتيجة فعل فوري على
// أسطح النافذة: تسجيل Rust (طبقة جلسة + مسح طابور
// قديم + إشعار تبويب)، إغلاق popup معطلة/مزالة
// فورًا، تحديث كروم/أيقونات، إعادة تحميل تبويب
// الإضافات إن كان نشطًا فتظهر الحالة والإشعار،
// وإشعار قائمة مرئي لفعل سياق/puzzle.
void ShellWindow::OnImmediateExtDone(
    const std::string& action, const std::string& id, bool ok,
    const std::string& detail, const std::string& surface,
    int anchor_x, int anchor_y, const std::string& name) {
  if (private_window_) return;
  static thread_local char buf[512];
  int n = onyx_ext_immediate_result(
      g_profile_dir.c_str(), action.c_str(), id.c_str(),
      ok ? 1 : 0, detail.c_str(), buf, sizeof(buf));
  Log("EXT_IMMEDIATE_RESULT",
      "surface=" + surface + " action=" + action + " id=" + id +
          " ok=" + (ok ? "1" : "0") + " detail=" + detail +
          " " + (n > 0 ? std::string(buf, n) : "result-failed"));
  if (ok && action != "enable" && menus().ExtPopupOpen() &&
      menus().ext_popup_url_.find(id) != std::string::npos)
    menus().DismissExtPopup("immediate-" + action);
  chrome().last_chrome_state_js_.clear();
  chrome().PushChromeState();
  chrome().RefreshChrome();
  Tab* tab = tabs().ActiveTab();
  if (tab && tab->url == "onyx://extensions")
    chrome().NavigateActive("onyx://extensions");
  if (surface == "context") {
    onyx_ext::NativeExtension ext;
    ext.id = id;
    ext.name = name;
    for (auto& e : onyx_ext::Installed(g_profile_dir))
      if (e.id == id && !e.name.empty()) ext = e;
    std::string kind =
        !ok ? (detail == "cancelled" ? "immediate-cancelled"
                                     : "immediate-failed")
            : action == "disable" ? "immediate-disabled"
            : action == "enable"  ? "immediate-enabled"
                                  : "immediate-removed";
    menus().ShowExtNotice(ext, kind, anchor_x, anchor_y);
  }
}
void MenuController::OpenExtAction(const onyx_ext::NativeExtension& e,
                                   int anchor_x, int anchor_y) {
  if (host_->private_window_) return;
  // PINPR-04: حارس enabled هنا وفي زر الشريط معًا؛
  // أيقونة مثبّتة معطّلة لا تفتح فقاعة محظورة
  // ERR_BLOCKED_BY_CLIENT بل إعلانًا مرئيًا معلنًا،
  // متسقًا مع اسم puzzle المعطّل وعنصر سياق Open.
  if (!e.enabled) {
    Log("EXT_ACTION_DISABLED", "id=" + e.id + " popup=0");
    ShowExtNotice(e, "disabled", anchor_x, anchor_y);
    return;
  }
  if (!e.popup.empty()) {
    host_->ShowExtensions("chrome-extension://" + e.id + "/" + e.popup,
                          anchor_x, anchor_y);
    return;
  }
  // PINP-06 + PINPR-06: بلا popup الأصل يطلق
  // action.onClicked؛ إطلاقه غير متاح محليًا في CEF
  // Alloy (لا جسر API إضافات لشريطنا) فلا مدير صامت
  // يخالف الأصل، بل إعلان مرئي للمستخدم لا سجل فقط،
  // وباقٍ مرقم في الوثيقة.
  Log("EXT_ACTION_NO_POPUP",
      "id=" + e.id + " onclicked=unavailable-local manager=0");
  ShowExtNotice(e, "no-popup", anchor_x, anchor_y);
}
void MenuController::ShowExtensionsMenu(int anchor_x, int anchor_y) {
  ext_menu_anchor_x_ = anchor_x;
  ext_menu_anchor_y_ = anchor_y;
  bool ar = host_->chrome().Rtl();
  auto model = CefMenuModel::CreateMenuModel(host_);
  ext_menu_ids_.clear();
  ext_menu_exts_ = onyx_ext::Installed(g_profile_dir);
  for (size_t i = 0; i < ext_menu_exts_.size(); ++i) {
    const auto& e = ext_menu_exts_[i];
    ext_menu_ids_.push_back(e.id);
    // الاسم وحده حتى لا يُقصّ داخل عرض 300؛ حالة pin
    // على زر pin المنفصل في الصف لا علامة صح على الاسم.
    int id = kExtMenuOpenBase + static_cast<int>(i);
    model->AddItem(id, e.name);
    model->SetEnabled(id, e.enabled);
  }
  if (!ext_menu_ids_.empty()) model->AddSeparator();
  model->AddItem(kExtMenuManage,
                 ar ? "إدارة الإضافات" : "Manage extensions");
  Log("EXT_MENU", "items=" + std::to_string(ext_menu_ids_.size()) +
                      " anchor=" + std::to_string(anchor_x) + "," +
                      std::to_string(anchor_y) + " rtl=" +
                      (ar ? "1" : "0"));
  ShowDarkMenu(model, !ar, "extensions");
}
void MenuController::ShowExtContextMenu(const std::string& id,
                                        int anchor_x, int anchor_y) {
  if (host_->private_window_) return;
  ext_menu_anchor_x_ = anchor_x;
  ext_menu_anchor_y_ = anchor_y;
  bool ar = host_->chrome().Rtl();
  onyx_ext::NativeExtension ext;
  bool found = false;
  for (auto& e : onyx_ext::Installed(g_profile_dir))
    if (e.id == id) {
      ext = e;
      found = true;
    }
  if (!found) {
    // لا قائمة ولا أمر سياقي معلّق على معرّف قديم.
    ext_ctx_id_.clear();
    ext_ctx_name_.clear();
    Log("EXT_CONTEXT_MENU", "id=" + id + " found=0");
    return;
  }
  // PINPRRRRR-02: الاسم يُحفظ مع المعرّف عند الفتح؛
  // أمر pin لاحق قد يرفض لغير مؤهل أخرجه التعارض
  // من Installed فلا اسم عند إعادة الاستعلام.
  ext_ctx_id_ = id;
  ext_ctx_name_ = ext.name;
  auto model = CefMenuModel::CreateMenuModel(host_);
  if (!ext.popup.empty()) {
    // PINPR-04: معطّلة عنصر Open معطّل بسبب صريح في
    // تسميته، متسقًا مع إعلان أيقونة الشريط/puzzle.
    model->AddItem(kExtCtxOpen,
                   ext.enabled
                       ? (ar ? "فتح النافذة المنبثقة" : "Open popup")
                       : (ar ? "فتح النافذة المنبثقة — الإضافة معطّلة"
                             : "Open popup — extension disabled"));
    model->SetEnabled(kExtCtxOpen, ext.enabled);
  } else {
    // معلن لا صامت: لا popup ولا إطلاق onClicked محليًا.
    model->AddItem(kExtCtxOpen,
                   ar ? "بلا نافذة منبثقة (فعل النقر غير متاح محليًا)"
                      : "No popup (action click unavailable locally)");
    model->SetEnabled(kExtCtxOpen, false);
  }
  model->AddItem(kExtCtxPin,
                 ext.pinned ? (ar ? "فك التثبيت من الشريط"
                                  : "Unpin from toolbar")
                            : (ar ? "تثبيت في الشريط" : "Pin to toolbar"));
  model->AddItem(kExtCtxManage,
                 ar ? "إدارة الإضافة" : "Manage extension");
  // CORE-EXT-IMMEDIATE-ACTIONS: تبديل فوري من
  // السياق/puzzle بدلالات تبديل المدير نفسها.
  model->AddItem(kExtCtxToggle,
                 ext.enabled ? (ar ? "تعطيل الإضافة"
                                   : "Disable extension")
                             : (ar ? "تفعيل الإضافة"
                                   : "Enable extension"));
  model->AddSeparator();
  model->AddItem(kExtCtxRemove,
                 ar ? "إزالة من ONYX RUST…" : "Remove from ONYX RUST…");
  Log("EXT_CONTEXT_MENU",
      "id=" + id + " pinned=" + (ext.pinned ? "1" : "0") +
          " popup=" + (ext.popup.empty() ? "0" : "1") +
          " enabled=" + (ext.enabled ? "1" : "0") +
          " items=open,pin,manage,toggle,remove");
  ShowDarkMenu(model, !ar, "ext-context");
}
// CORE-EXT-PIN-POPUP: فقاعة popup حقيقية overlay داخل
// النافذة الرئيسية بمحتوى الإضافة نفسه، لا نافذة مدير.
// طبقة نقر خارجي شفافة تحتها تبتلع النقرة وتغلق كما
// قائمة TEAM14، وEscape من داخلها/الكروم/الصفحة،
// وإلغاء تفعيل النافذة وتبديل التبويب يغلقانها كما
// فقاعة Brave. CORE-EXT-POPUP-ADAPTIVE: الحجم يتكيف
// مع محتوى popup المقاس حيًا ضمن حدّي الأصل
// 25x25..800x600 والنافذة الحية (ext_popup_size.h)؛
// قبل أول قياس الافتراضي القائم 360x540.
bool MenuController::ExtPopupOpen() const {
  return ext_popup_overlay_ != nullptr && !ext_popup_url_.empty();
}
void MenuController::DismissExtPopup(const std::string& reason) {
  if (!ExtPopupOpen()) return;
  int generation = ++ext_popup_generation_;
  // تأجيل التدمير لدورة UI التالية كما قائمة TEAM14:
  // تدمير طبقة النقر داخل معالج ضغطها انهار حيًا قبلًا.
  CefPostTask(TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ShellWindow> self, int generation,
                     std::string reason) {
                    auto& menus = self->menus();
                    if (!menus.ExtPopupOpen() ||
                        menus.ext_popup_generation_ != generation)
                      return;
                    // إخفاء لا تدمير: إعادة إضافة BrowserView
                    // نفسه للوحة جديدة بعد تدمير overlay
                    // تركته أبيض فارغًا عند إعادة الفتح
                    // (مقاس حيًا بلقطة)؛ اللوحة تبقى وتُخفى
                    // والمحتوى يفرغ فلا سكربت يعمل مخفيًا.
                    menus.ext_popup_overlay_->SetVisible(false);
                    if (menus.ext_popup_scrim_overlay_)
                      menus.ext_popup_scrim_overlay_->SetVisible(false);
                    if (menus.ext_popup_view_ &&
                        menus.ext_popup_view_->GetBrowser() &&
                        menus.ext_popup_view_->GetBrowser()
                            ->GetMainFrame())
                      menus.ext_popup_view_->GetBrowser()
                          ->GetMainFrame()
                          ->LoadURL("about:blank");
                    menus.ext_popup_url_.clear();
                    menus.ext_popup_content_w_ = 0;
                    menus.ext_popup_content_h_ = 0;
                    Log("EXT_POPUP", "dismissed=" + reason);
                    self->chrome().RefreshChrome();
                  },
                  CefRefPtr<ShellWindow>(host_), generation, reason));
}
void MenuController::ResizeDarkMenuScrim(int width, int height) {
  if (!menu_scrim_overlay_ || width <= 0 || height <= 0) return;
  // PINPR-05: حدّا حجم الزر وحدود الطبقة معًا بأبعاد
  // النافذة الحية عند الفتح وكل تغيير حجم والقائمة
  // مفتوحة، كفقاعة PINP-05.
  if (menu_scrim_view_) {
    menu_scrim_view_->SetMinimumSize(CefSize(width, height));
    menu_scrim_view_->SetMaximumSize(CefSize(width, height));
  }
  menu_scrim_overlay_->SetBounds(CefRect(0, 0, width, height));
  if (menu_overlay_)
    Log("DARK_MENU_SCRIM", "resized=" + std::to_string(width) + "x" +
                               std::to_string(height));
}
void MenuController::RepositionDarkMenu(int width, int height) {
  if (!menu_overlay_ || width <= 0 || height <= 0) return;
  // PINPRR-04: قائمة محاذاة يمين (LTR إضافات/تطبيق)
  // مرساها عند حافة تتحرك مع العرض فتتحرك بفرقه
  // كفقاعة PINPR-07، ومحاذاة يسار (RTL) ثابتة عند
  // حافتها؛ الحبس داخل النافذة الجديدة في الحالتين،
  // وscrim يتبع وحده كما PINPR-05 بلا مساس.
  if (menu_align_right_ && menu_win_w_ > 0)
    menu_anchor_x_ += width - menu_win_w_;
  menu_win_w_ = width;
  CefRect bounds = menu_overlay_->GetBounds();
  int x = std::max(8, std::min(menu_anchor_x_,
                               std::max(8, width - bounds.width - 8)));
  int y = std::max(8, std::min(menu_anchor_y_,
                               std::max(8, height - bounds.height - 8)));
  menu_anchor_x_ = x;
  menu_overlay_->SetBounds(CefRect(x, y, bounds.width, bounds.height));
  Log("DARK_MENU", "kind=" + menu_kind_ + " repositioned x=" +
                       std::to_string(x) + " y=" + std::to_string(y));
}
void MenuController::ResizeExtPopupScrim(int width, int height) {
  if (!ext_popup_scrim_overlay_ || width <= 0 || height <= 0) return;
  // PINP-05: حدّا حجم الزر وحدود الطبقة معًا بأبعاد
  // النافذة الحية؛ تثبيتهما عند أول فتح كان يترك
  // منطقة النافذة الجديدة بلا ابتلاع نقر خارجي.
  if (ext_popup_scrim_view_) {
    ext_popup_scrim_view_->SetMinimumSize(CefSize(width, height));
    ext_popup_scrim_view_->SetMaximumSize(CefSize(width, height));
  }
  ext_popup_scrim_overlay_->SetBounds(CefRect(0, 0, width, height));
  if (ExtPopupOpen())
    Log("EXT_POPUP_SCRIM", "resized=" + std::to_string(width) + "x" +
                               std::to_string(height));
}
// حدود فقاعة ملتصقة بمرساة أيقونتها داخل النافذة
// الحية؛ الفتح وإعادة التموضع عند تغيير الحجم
// (PINPR-07) وتكيّف المحتوى بحساب واحد نقي
// (ext_popup_size.h) فلا يتباعدان. content 0 قبل
// أول قياس فيعطي الافتراضي القائم 360x540 محبوسًا
// بالنافذة كما قبل (عدا أرضية 200/160 القديمة التي
// كانت تمنع تقلص الصغير؛ صارت حدّ الأصل الأدنى).
static CefRect ExtPopupBounds(const CefRect& wb, int anchor_x,
                              int anchor_y, bool rtl,
                              int content_w, int content_h) {
  auto b = onyx_ext_popup::PopupBounds(
      wb.width, wb.height, anchor_x, anchor_y, rtl,
      layout::kChromeUiHeight, content_w, content_h);
  return CefRect(b.x, b.y, b.width, b.height);
}
void MenuController::RepositionExtPopup(int width, int height) {
  if (!ExtPopupOpen() || !ext_popup_overlay_ || width <= 0 ||
      height <= 0)
    return;
  // PINPR-07: أيقونة الشريط عند نهاية الاتجاه؛ في LTR
  // تتحرك مع عرض النافذة فتتحرك المرساة بفرقه، وفي
  // RTL عند الحافة اليسرى فمرساتها ثابتة. الفقاعة
  // تُعاد ملتصقة بها ومحبوسة داخل النافذة الجديدة.
  if (!host_->chrome().Rtl() && ext_popup_anchor_x_ >= 0 &&
      ext_popup_win_w_ > 0)
    ext_popup_anchor_x_ += width - ext_popup_win_w_;
  ext_popup_win_w_ = width;
  CefRect bounds = ExtPopupBounds(CefRect(0, 0, width, height),
                                  ext_popup_anchor_x_,
                                  ext_popup_anchor_y_,
                                  host_->chrome().Rtl(),
                                  ext_popup_content_w_,
                                  ext_popup_content_h_);
  ext_popup_overlay_->SetBounds(bounds);
  Log("EXT_POPUP", "repositioned bounds=" +
                       std::to_string(bounds.x) + "," +
                       std::to_string(bounds.y) + "," +
                       std::to_string(bounds.width) + "x" +
                       std::to_string(bounds.height));
}
void MenuController::ApplyExtPopupContentSize(
    const std::string& url, int content_w, int content_h,
    int scroll_w, int scroll_h, int client_w, int client_h) {
  // بوابة: فقاعة مفتوحة بعينها في نافذة عادية،
  // وقياس موجب؛ غير ذلك بلا أثر ولا سجل إغراق.
  if (host_->private_window_ || !ExtPopupOpen() ||
      !ext_popup_overlay_ || !host_->window_ ||
      url != ext_popup_url_ || content_w <= 0 || content_h <= 0)
    return;
  int clamped_w = onyx_ext_popup::ClampContentWidth(content_w);
  int clamped_h = onyx_ext_popup::ClampContentHeight(content_h);
  if (clamped_w == ext_popup_content_w_ &&
      clamped_h == ext_popup_content_h_)
    return;
  ext_popup_content_w_ = clamped_w;
  ext_popup_content_h_ = clamped_h;
  CefRect wb = host_->window_->GetBounds();
  CefRect bounds = ExtPopupBounds(wb, ext_popup_anchor_x_,
                                  ext_popup_anchor_y_,
                                  host_->chrome().Rtl(),
                                  clamped_w, clamped_h);
  ext_popup_overlay_->SetBounds(bounds);
  // سجل واحد لكل تحجيم فعلي: المحتوى الخام
  // والمحبوس والحدود والتمرير/المنفذ وقت القياس،
  // فيُثبت أن تجاوز السقف تمرير لا قصّ صامت وأن
  // الصغير تقلص فعلًا.
  Log("EXT_POPUP",
      "resized content=" + std::to_string(content_w) + "x" +
          std::to_string(content_h) + " clamped=" +
          std::to_string(clamped_w) + "x" +
          std::to_string(clamped_h) + " bounds=" +
          std::to_string(bounds.x) + "," +
          std::to_string(bounds.y) + "," +
          std::to_string(bounds.width) + "x" +
          std::to_string(bounds.height) + " scroll=" +
          std::to_string(scroll_w) + "x" +
          std::to_string(scroll_h) + " client=" +
          std::to_string(client_w) + "x" +
          std::to_string(client_h));
}
void MenuController::ShowExtPopup(const std::string& url, int anchor_x,
                                  int anchor_y) {
  if (host_->private_window_ || !host_->window_) return;
  if (ExtPopupOpen() && ext_popup_url_ == url) {
    DismissExtPopup("toggle");
    return;
  }
  HideDarkMenu();
  // قياس جديد لكل فتح: لا يرث popup حجم سابقه،
  // والابتدائي 360x540 حتى يصل قياسه الحقيقي.
  ext_popup_content_w_ = 0;
  ext_popup_content_h_ = 0;
  CefRect wb = host_->window_->GetBounds();
  CefRect bounds = ExtPopupBounds(wb, anchor_x, anchor_y,
                                  host_->chrome().Rtl(), 0, 0);
  int x = bounds.x, y = bounds.y, w = bounds.width, h = bounds.height;
  ext_popup_anchor_x_ = anchor_x;
  ext_popup_anchor_y_ = anchor_y;
  ext_popup_win_w_ = wb.width;
  if (!ext_popup_scrim_overlay_) {
    auto scrim = CefLabelButton::CreateLabelButton(host_, "");
    scrim->SetID(400001);
    scrim->SetInkDropEnabled(false);
    scrim->SetBackgroundColor(CefColorSetARGB(0, 0, 0, 0));
    scrim->SetMinimumSize(CefSize(wb.width, wb.height));
    scrim->SetMaximumSize(CefSize(wb.width, wb.height));
    scrim->SetAccessibleName(host_->chrome().Rtl() ? "إغلاق نافذة الإضافة"
                                                   : "Close extension popup");
    std::vector<uint8_t> px(4, 0);
    auto img = CefImage::CreateImage();
    img->AddBitmap(1.0f, 1, 1, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
    scrim->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    scrim->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    scrim->SetImage(CEF_BUTTON_STATE_PRESSED, img);
    ext_popup_scrim_view_ = scrim;
    ext_popup_scrim_overlay_ = host_->window_->AddOverlayView(
        scrim, CEF_DOCKING_MODE_CUSTOM, false);
    if (ext_popup_scrim_overlay_) {
      ext_popup_scrim_overlay_->SetBounds(
          CefRect(0, 0, wb.width, wb.height));
      ext_popup_scrim_overlay_->SetVisible(true);
    }
  }
  // PINP-05: أبعاد حية عند كل فتح ولو وُجدت الطبقة.
  ResizeExtPopupScrim(wb.width, wb.height);
  if (!ext_popup_view_) {
    auto client = new onyx_ext::ExtClient();
    ShellWindow* host = host_;
    client->on_escape = [host]() {
      host->menus().DismissExtPopup("escape");
    };
    client->on_popup_size = [host](const std::string& url, int cw,
                                   int ch, int sw, int sh, int vw,
                                   int vh) {
      host->menus().ApplyExtPopupContentSize(url, cw, ch, sw, sh,
                                             vw, vh);
    };
    CefBrowserSettings bs;
    bs.background_color = CefColorSetARGB(255, 255, 255, 255);
    auto extra = CefDictionaryValue::Create();
    extra->SetString("onyx_browser_kind", "extensions");
    ext_popup_view_ = CefBrowserView::CreateBrowserView(
        client, url, bs, extra, host_->RequestContext(), host_);
  } else if (ext_popup_view_->GetBrowser() &&
             ext_popup_view_->GetBrowser()->GetMainFrame()) {
    ext_popup_view_->GetBrowser()->GetMainFrame()->LoadURL(url);
  }
  if (!ext_popup_overlay_) {
    auto panel = CefPanel::CreatePanel(
        new SizedPanelDelegate(w, h, CefColorSetARGB(255, 255, 255, 255)));
    panel->SetBackgroundColor(CefColorSetARGB(255, 255, 255, 255));
    CefBoxLayoutSettings ls;
    ls.horizontal = false;
    ls.inside_border_horizontal_spacing = 0;
    ls.inside_border_vertical_spacing = 0;
    auto layout = panel->SetToBoxLayout(ls);
    panel->AddChildView(ext_popup_view_);
    layout->SetFlexForView(ext_popup_view_, 1);
    ext_popup_overlay_ = host_->window_->AddOverlayView(
        panel, CEF_DOCKING_MODE_CUSTOM, false);
  }
  if (ext_popup_scrim_overlay_)
    ext_popup_scrim_overlay_->SetVisible(true);
  if (ext_popup_overlay_) {
    ext_popup_overlay_->SetBounds(CefRect(x, y, w, h));
    ext_popup_overlay_->SetVisible(true);
  }
  ext_popup_url_ = url;
  ++ext_popup_generation_;
  Log("EXT_POPUP", "show url=" + url + " bounds=" + std::to_string(x) +
                       "," + std::to_string(y) + "," +
                       std::to_string(w) + "x" + std::to_string(h));
  ext_popup_view_->RequestFocus();
}
void MenuController::OnMenuButtonPressed(
    CefRefPtr<CefMenuButton> button, const CefPoint& point,
    CefRefPtr<CefMenuButtonPressedLock>) {
  if (button == host_->chrome().tab_search_btn_) {
    host_->tabs().menu_tab_index_ = host_->tabs().active_;
    ShowTabMenu(button, point);
    return;
  }
  // WAVE11-UI: قائمة ≡ بعناصر وترتيب ونصوص Brave
  // 1.101.67 حرفيًا (لقطتا brave-en/ar-02-menu):
  // لا «منتجات ONYX» ولا عمودية/أسطح مضيف في الجذر؛
  // Leo/Wallet مباشرة، شريط جانبي ثلاثي مدمج،
  // تكبير مدمج، و«إنهاء» لا «خروج».
  bool ar = host_->chrome().Rtl();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  auto model = CefMenuModel::CreateMenuModel(host_);
  model->AddItem(kMenuNewTab, t("علامة تبويب جديدة", "New tab"));
  model->AddItem(kMenuNewWindow, t("نافذة جديدة", "New window"));
  model->AddItem(kMenuPrivate,
                 t("نافذة جديدة للتصفح المتخفي", "New private window"));
  // FIX-A: Tor الحقيقي غير متاح (لا عميل Tor ولا
  // وكيل SOCKS لكل نافذة) فلا ادعاء نافذة Tor:
  // عنصر معطّل بتسمية صادقة، وحالة Tor من «المزيد
  // من الأدوات». فتح خاصة عادية وتسميتها Tor ممنوع.
  model->AddItem(kMenuTorWindow,
                 t("نافذة Tor — غير متاحة بعد",
                   "Tor window — not available yet"));
  model->SetEnabled(kMenuTorWindow, false);
  model->AddSeparator();
  model->AddItem(kMenuLeo, t("مساعد ONYX (واجهة فقط)",
                             "ONYX Assistant (interface only)"));
  model->AddItem(kMenuWallet, t("المحفظة", "Wallet"));
  model->AddSeparator();
  model->AddItem(kMenuSidebarRow, t("الشريط الجانبي", "Sidebar"));
  auto passwords = model->AddSubMenu(
      908, t("كلمات المرور وميزة \"الملء التلقائي\"",
             "Passwords and autofill"));
  passwords->AddItem(kMenuPasswords,
                     t("مدير كلمات المرور", "Password manager"));
  passwords->AddItem(kMenuImport,
                     t("استيراد الإشارات المرجعية والإعدادات",
                       "Import bookmarks and settings"));
  auto history = model->AddSubMenu(909, t("السجل", "History"));
  history->AddItem(kMenuHistory, t("السجل", "History"));
  if (!host_->tabs().closed_tabs_.empty()) {
    history->AddSeparator();
    size_t shown = 0;
    for (size_t i = host_->tabs().closed_tabs_.size();
         i-- > 0 && shown < 10; ++i, ++shown) {
      std::string label = host_->tabs().closed_tabs_[i].title.empty()
                              ? host_->tabs().closed_tabs_[i].url
                              : host_->tabs().closed_tabs_[i].title;
      if (label.size() > 48) label = label.substr(0, 48);
      history->AddItem(kMenuRecentlyClosedBase + static_cast<int>(i), label);
    }
  }
  auto bookmarks = model->AddSubMenu(
      906, t("الإشارات المرجعية والقوائم", "Bookmarks and lists"));
  bookmarks->AddItem(kMenuBookmarks,
                     t("مدير الإشارات المرجعية", "Bookmark manager"));
  bookmarks->AddItem(9, t("وضع إشارة مرجعية على علامة التبويب هذه",
                          "Bookmark this tab"));
  bookmarks->AddItem(kMenuPlaylist, t("قائمة التشغيل", "Playlist"));
  bookmarks->AddCheckItem(kMenuBookmarksBarAlways,
                          t("إظهار شريط الإشارات المرجعية دائمًا",
                            "Always show bookmarks bar"));
  bookmarks->SetChecked(kMenuBookmarksBarAlways,
                        g_profile.bookmarks_bar_always);
  model->AddItem(kMenuDownloads, t("التنزيلات", "Downloads"));
  auto extensions = model->AddSubMenu(910, t("الإضافات", "Extensions"));
  extensions->AddItem(kMenuExtensions,
                      t("إدارة الإضافات", "Manage extensions"));
  model->AddItem(kMenuClearData,
                 t("حذف بيانات التصفّح...", "Delete browsing data..."));
  model->AddSeparator();
  model->AddItem(kMenuZoomRow, t("تكبير/تصغير", "Zoom"));
  model->AddSeparator();
  model->AddItem(kMenuPrint, t("طباعة...", "Print..."));
  auto find_edit = model->AddSubMenu(911, t("بحث وتعديل", "Find and edit"));
  find_edit->AddItem(kMenuFind, t("بحث في الصفحة", "Find in page"));
  find_edit->AddItem(kMenuReader,
                     t("وضع القراءة Speedreader", "Speedreader"));
  find_edit->AddItem(kMenuTranslatePage,
                     t("ترجمة هذه الصفحة", "Translate this page"));
  auto save_share = model->AddSubMenu(912, t("حفظ ومشاركة", "Save and share"));
  save_share->AddItem(kMenuSavePage,
                      t("حفظ الصفحة HTML", "Save page as HTML"));
  save_share->AddItem(kMenuSavePdf, t("حفظ كـPDF", "Save as PDF"));
  save_share->AddItem(kMenuPdfPreview, t("معاينة PDF", "PDF preview"));
  auto tools = model->AddSubMenu(901, t("المزيد من الأدوات", "More tools"));
  tools->AddItem(kMenuPlaylistAdd,
                 t("إضافة وسائط الصفحة إلى قائمة التشغيل",
                   "Add page media to Playlist"));
  tools->AddItem(kMenuLeoContext,
                 t("مساعد ONYX: استعمال هذه الصفحة سياقًا",
                   "ONYX Assistant: use this page as context"));
  tools->AddItem(kMenuTorVpnRewards,
                 t("حالة Tor / Rewards", "Tor / Rewards status"));
  tools->AddSeparator();
  tools->AddItem(kMenuPermissions, t("أذونات المواقع", "Site permissions"));
  tools->AddItem(kMenuSuspendInactive,
                 t("تعليق التبويبات الخاملة", "Suspend inactive tabs"));
  tools->AddItem(kMenuReliability,
                 t("الاعتمادية والذاكرة", "Reliability & memory"));
  tools->AddItem(kMenuImport,
                 t("استيراد من متصفح آخر", "Import from another browser"));
  tools->AddItem(kMenuUpdate, t("التحديث", "Update"));
  tools->AddItem(kMenuAccessibility,
                 t("تسهيل الاستخدام والوسائط", "Accessibility & media"));
  tools->AddItem(kMenuHostSurfaces, t("أسطح المضيف", "Host surfaces"));
  tools->AddSeparator();
  tools->AddItem(kMenuViewSource, t("مصدر الصفحة", "View page source"));
  tools->AddItem(kMenuDevTools, t("أدوات المطور", "Developer tools"));
  model->AddSeparator();
  auto help = model->AddSubMenu(902, t("مساعدة", "Help"));
  help->AddItem(kMenuAbout, t("لمحة عن ONYX RUST", "About ONYX RUST"));
  help->AddItem(kMenuVersion, t("الإصدار والمحرك", "Version & engine"));
  help->AddItem(kMenuShortcuts,
                t("اختصارات لوحة المفاتيح", "Keyboard shortcuts"));
  model->AddItem(kMenuSettings, t("الإعدادات", "Settings"));
  model->AddItem(kMenuExit, t("إنهاء", "Exit"));
  model->SetAccelerator(kMenuNewTab, 'T', false, true, false);
  model->SetAccelerator(kMenuNewWindow, 'N', false, true, false);
  model->SetAccelerator(kMenuPrivate, 'N', true, true, false);
  model->SetAccelerator(kMenuDownloads, 'J', false, true, false);
  model->SetAccelerator(kMenuPrint, 'P', false, true, false);
  find_edit->SetAccelerator(kMenuFind, 'F', false, true, false);
  bookmarks->SetAccelerator(9, 'D', false, true, false);
  {
    int needs_scroll = 0;
    int content = static_cast<int>(model->GetCount()) * 28;
    int fit = onyx_menu_fit(g_opt.height, 76, content, 8, &needs_scroll);
    Log("MENU_FIT", "content=" + std::to_string(content) +
                        " fit=" + std::to_string(fit) +
                        " scroll=" + std::to_string(needs_scroll));
  }
  (void)point;
  ShowDarkMenu(model, !ar, "app");
}

// قائمة بحث التبويبات وسياق التبويب النشط بترتيب Brave/Chromium
// (brave_tab_menu_model.cc): جديد يمينه، إعادة تحميل، تكرار،
// كتم، تثبيت، تجميع، نقل، إغلاق...
void MenuController::ShowTabMenu(CefRefPtr<CefMenuButton> button,
                              const CefPoint& point) {
  bool ar = host_->chrome().Rtl();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  // TEAM28: menu_tab_index_ يضبطه المستدعي (dropdown =
  // النشط، سياق تبويب = ذلك التبويب) فلا يُصفَّر هنا.
  if (host_->tabs().menu_tab_index_ >= host_->tabs().tabs_.size()) host_->tabs().menu_tab_index_ = host_->tabs().active_;
  auto model = CefMenuModel::CreateMenuModel(host_);
  for (size_t i = 0; i < host_->tabs().tabs_.size() && i < 30; ++i) {
    std::string label = host_->tabs().tabs_[i].title;
    if (label == "New Tab" && ar) label = "تبويب جديد";
    if (host_->tabs().tabs_[i].pinned) label = std::string(t("[مثبت] ", "[Pinned] ")) + label;
    if (label.size() > 48) label = label.substr(0, 48);
    model->AddCheckItem(kTabMenuActivateBase + static_cast<int>(i), label);
    model->SetChecked(kTabMenuActivateBase + static_cast<int>(i), i == host_->tabs().active_);
  }
  model->AddSeparator();
  model->AddItem(kTabMenuNewRight, t("تبويب جديد بجانبه", "New tab to the right"));
  model->AddItem(kTabMenuReload, t("إعادة تحميل", "Reload"));
  model->AddItem(kTabMenuDuplicate, t("تكرار التبويب", "Duplicate tab"));
  Tab* tab = host_->tabs().ActiveTab();
  model->AddCheckItem(kTabMenuMute, t("كتم صوت التبويب", "Mute tab"));
  model->SetChecked(kTabMenuMute, tab && tab->muted);
  model->AddItem(kTabMenuPin,
                 tab && tab->pinned ? t("فك تثبيت التبويب", "Unpin tab")
                                    : t("تثبيت التبويب", "Pin tab"));
  if (tab && tab->group_id > 0) {
    model->AddItem(kTabMenuGroupEdit,
                   t("تحرير المجموعة (اسم ولون)", "Edit group (name & color)"));
    model->AddItem(kTabMenuGroupCollapse,
                   host_->tabs().collapsed_groups_.count(tab->group_id)
                       ? t("توسيع المجموعة", "Expand group")
                       : t("طي المجموعة", "Collapse group"));
    model->AddItem(kTabMenuUngroup, t("إخراج من المجموعة", "Remove from group"));
    model->AddItem(kTabMenuGroupClose, t("إغلاق المجموعة", "Close group"));
  } else {
    model->AddItem(kTabMenuGroupNew, t("إضافة إلى مجموعة جديدة",
                                       "Add tab to new group"));
    std::set<int> seen;
    for (auto& tb : host_->tabs().tabs_) {
      if (tb.group_id > 0 && !seen.count(tb.group_id)) {
        seen.insert(tb.group_id);
        model->AddItem(kTabMenuGroupJoinBase + tb.group_id,
                       std::string(t("إضافة إلى مجموعة ", "Add to group ")) +
                           tb.group_name);
      }
    }
  }
  model->AddSeparator();
  model->AddItem(kTabMenuMoveBack,
                 t("نقل للخلف", "Move tab back"));

  model->AddItem(kTabMenuMoveForward,
                 t("نقل للأمام", "Move tab forward"));
  // بديل سحب بالماوس موثق: CEF Views بلا أحداث ماوس،
  // فالنقل لموضع محدد من قائمة (إضافة للسحب بحالات
  // الأزرار ولوحة المفاتيح Ctrl+Shift+PageUp/PageDown).
  if (host_->tabs().tabs_.size() > 1) {
    auto move_to = model->AddSubMenu(903, t("نقل إلى موضع", "Move to position"));
    for (size_t i = 0; i < host_->tabs().tabs_.size() && i < 30; ++i) {
      move_to->AddCheckItem(kTabMenuMoveToBase + static_cast<int>(i),
                            std::to_string(i + 1));
      move_to->SetChecked(kTabMenuMoveToBase + static_cast<int>(i),
                          i == host_->tabs().menu_tab_index_);
    }
  }

  model->AddItem(kMenuReopenClosed,
                 t("استعادة تبويب مغلق", "Reopen closed tab"));

  model->AddItem(kTabMenuBookmarkAll, t("إضافة إشارة لكل التبويبات",
                                        "Bookmark all tabs"));
  model->AddSeparator();
  model->AddCheckItem(kMenuVerticalTabs, t("إظهار التبويبات العمودية",
                                           "Show vertical tabs"));
  model->SetChecked(kMenuVerticalTabs, host_->strip().vertical_tabs_);
  model->AddSeparator();
  model->AddItem(kTabMenuClose, t("إغلاق التبويب", "Close tab"));

  model->AddItem(kTabMenuCloseOthers, t("إغلاق التبويبات الأخرى",
                                        "Close other tabs"));
  model->AddItem(kTabMenuCloseRight,
                 ar ? "إغلاق التبويبات بعد هذا" : "Close tabs to the right");
  model->AddItem(kTabMenuCloseDuplicates,
                 t("إغلاق التبويبات المكررة", "Close duplicate tabs"));
  model->SetAccelerator(kTabMenuClose, 'W', false, true, false);
  model->SetAccelerator(kMenuReopenClosed, 'T', true, true, false);
  (void)point;
  ShowDarkMenu(model, ar, "tab");
}
void MenuController::ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                                 cef_event_flags_t) {
  if (command_id == kExtMenuManage) {
    host_->ShowExtensions("chrome://extensions/");
    return;
  }
  if (command_id >= kExtMenuPinBase &&
      command_id < kExtMenuPinBase +
                       static_cast<int>(ext_menu_ids_.size())) {
    if (host_->private_window_) return;
    size_t pin_index =
        static_cast<size_t>(command_id - kExtMenuPinBase);
    onyx_ext::PinToggleDecision decision = onyx_ext::TogglePinned(
        g_profile_dir, ext_menu_ids_[pin_index]);
    host_->chrome().last_chrome_state_js_.clear();
    host_->chrome().PushChromeState();
    if (decision != onyx_ext::PinToggleDecision::kPin &&
        decision != onyx_ext::PinToggleDecision::kUnpin &&
        pin_index < ext_menu_exts_.size()) {
      ShowExtNotice(
          ext_menu_exts_[pin_index],
          decision == onyx_ext::PinToggleDecision::kRefusedIneligible
              ? "pin-ineligible"
              : decision ==
                        onyx_ext::PinToggleDecision::kRefusedWriteFailed
                    ? "pin-write-failed"
                    : "pin-unreadable",
          ext_menu_anchor_x_, ext_menu_anchor_y_);
    }
    return;
  }
  // PINP-06: نقر اسم الإضافة في puzzle يفتح popupها
  // ولو غير مثبّتة، و⋮ يفتح قائمة سياقها.
  if (command_id >= kExtMenuOpenBase &&
      command_id < kExtMenuOpenBase +
                       static_cast<int>(ext_menu_exts_.size())) {
    OpenExtAction(ext_menu_exts_[command_id - kExtMenuOpenBase],
                  ext_menu_anchor_x_, ext_menu_anchor_y_);
    host_->chrome().RefreshChrome();
    return;
  }
  if (command_id >= kExtMenuCtxBase &&
      command_id < kExtMenuCtxBase +
                       static_cast<int>(ext_menu_exts_.size())) {
    ShowExtContextMenu(ext_menu_exts_[command_id - kExtMenuCtxBase].id,
                       ext_menu_anchor_x_, ext_menu_anchor_y_);
    return;
  }
  if (command_id >= kExtCtxOpen && command_id <= kExtCtxToggle) {
    if (host_->private_window_ || ext_ctx_id_.empty()) return;
    bool ar = host_->chrome().Rtl();
    if (command_id == kExtCtxOpen) {
      for (auto& e : onyx_ext::Installed(g_profile_dir))
        if (e.id == ext_ctx_id_)
          OpenExtAction(e, ext_menu_anchor_x_, ext_menu_anchor_y_);
    } else if (command_id == kExtCtxPin) {
      onyx_ext::PinToggleDecision decision =
          onyx_ext::TogglePinned(g_profile_dir, ext_ctx_id_);
      host_->chrome().last_chrome_state_js_.clear();
      host_->chrome().PushChromeState();
      if (decision != onyx_ext::PinToggleDecision::kPin &&
          decision != onyx_ext::PinToggleDecision::kUnpin) {
        onyx_ext::NativeExtension ext;
        ext.id = ext_ctx_id_;
        // PINPRRRRR-02: اسم فتح السياق أولًا، واسم
        // Installed الحالي يغلبه إن بقيت مسجلة؛
        // المعرّف وحده آخر ملاذ معلن السبب في
        // ShowExtNotice لا عنوانًا خامًا.
        ext.name = ext_ctx_name_.empty() ? ext_ctx_id_
                                         : ext_ctx_name_;
        for (auto& e : onyx_ext::Installed(g_profile_dir))
          if (e.id == ext_ctx_id_ && !e.name.empty()) ext = e;
        ShowExtNotice(
            ext,
            decision == onyx_ext::PinToggleDecision::kRefusedIneligible
                ? "pin-ineligible"
                : decision ==
                          onyx_ext::PinToggleDecision::kRefusedWriteFailed
                      ? "pin-write-failed"
                      : "pin-unreadable",
            ext_menu_anchor_x_, ext_menu_anchor_y_);
        return;
      }
    } else if (command_id == kExtCtxManage) {
      host_->ShowExtensions("chrome://extensions/?id=" + ext_ctx_id_);
    } else if (command_id == kExtCtxToggle ||
               command_id == kExtCtxRemove) {
      // CORE-EXT-IMMEDIATE-ACTIONS: تبديل/إزالة
      // فورية من السياق/puzzle. التحقق Rust أولًا
      // (رفضه إشعار مرئي بلا فعل)، والإزالة تأكيدها
      // حوار Chromium الأصلي الذي يظهره المحرك،
      // لا قائمة تأكيد ثانية ولا طابور.
      std::string name = ext_ctx_name_;
      bool enabled = true;
      for (auto& e : onyx_ext::Installed(g_profile_dir))
        if (e.id == ext_ctx_id_) {
          if (!e.name.empty()) name = e.name;
          enabled = e.enabled;
        }
      std::string action = command_id == kExtCtxRemove
                               ? "remove"
                               : (enabled ? "disable" : "enable");
      static thread_local char buf[512];
      int n = onyx_ext_validate_action(
          g_profile_dir.c_str(), action.c_str(),
          ext_ctx_id_.c_str(), buf, sizeof(buf));
      std::string verdict =
          n > 0 ? std::string(buf, n) : "ok=0 reason=ffi-failed";
      Log("EXT_CONTEXT_IMMEDIATE",
          "action=" + action + " id=" + ext_ctx_id_ + " " +
              verdict);
      if (verdict.rfind("ok=1", 0) != 0) {
        onyx_ext::NativeExtension ext;
        ext.id = ext_ctx_id_;
        ext.name = name.empty() ? ext_ctx_id_ : name;
        ShowExtNotice(ext, "immediate-failed",
                      ext_menu_anchor_x_, ext_menu_anchor_y_);
        return;
      }
      ShellWindow* host = host_;
      std::string id = ext_ctx_id_;
      int anchor_x = ext_menu_anchor_x_;
      int anchor_y = ext_menu_anchor_y_;
      onyx_ext::ImmediateExtAction(
          action, id,
          [host, action, id, anchor_x, anchor_y, name](
              bool ok, const std::string& detail) {
            host->OnImmediateExtDone(action, id, ok, detail,
                                     "context", anchor_x,
                                     anchor_y, name);
          });
    }
    host_->chrome().RefreshChrome();
    return;
  }
  switch (command_id) {
    case kMenuNewTab: host_->tabs().OpenTab("onyx://newtab"); break;
    case kMenuPrivate: {
      auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
      priv->Create();
      Log("PRIVATE_WINDOW", "opened");
      break;
    }
    case kMenuBookmarks: host_->chrome().NavigateActive("onyx://bookmarks"); break;
    case 9: host_->history().AddBookmarkForActive(); break;
    case kMenuHistory: host_->chrome().NavigateActive("onyx://history"); break;
    case kMenuDownloads: host_->chrome().NavigateActive("onyx://downloads"); break;
    case kMenuPasswords: host_->chrome().NavigateActive("onyx://passwords"); break;
    case kMenuPermissions: host_->chrome().NavigateActive("onyx://permissions"); break;
    case kMenuClearData: host_->chrome().NavigateActive("onyx://clear-data"); break;
    case kMenuExtensions: host_->chrome().NavigateActive("onyx://extensions"); break;
    case kMenuWallet: host_->chrome().NavigateActive("onyx://wallet"); break;
    case kMenuHostSurfaces: host_->chrome().NavigateActive("onyx://host-surfaces"); break;
    case kMenuPdfPreview: {
      Tab* tab = host_->tabs().ActiveTab();
      if (tab) host_->page().ShowPdfPreview(tab->url);
      break;
    }
    case kMenuSettings: host_->chrome().NavigateActive("onyx://settings"); break;
    case kMenuPrint: host_->page().PrintActive(false); break;
    case kMenuSavePdf: host_->page().PrintActive(true); break;
    case kMenuSuspendInactive: host_->lifecycle().SuspendInactive(true); break;
    case kMenuReliability: host_->chrome().NavigateActive("onyx://reliability"); break;
    case kMenuImport: host_->chrome().NavigateActive("onyx://import"); break;
    case kMenuUpdate: host_->chrome().NavigateActive("onyx://update"); break;
    case kMenuAccessibility: host_->chrome().NavigateActive("onyx://accessibility"); break;
    case kMenuReader: host_->fetch().ExtractActivePage("reader", "reader"); break;
    case kMenuTranslatePage:
      host_->fetch().ExtractActivePage("translate-page", "translate");
      break;
    case kMenuNews: host_->chrome().NavigateActive("onyx://news"); break;
    case kMenuNewsDiscover: host_->fetch().ExtractActivePage("news-discover", "news"); break;
    case kMenuPlaylistAdd:
      host_->fetch().ExtractActivePage("playlist-detect", "playlist");
      break;
    case kMenuPlaylist: host_->chrome().NavigateActive("onyx://playlist"); break;
    case kMenuLeoContext: host_->fetch().ExtractActivePage("leo-context", "leo"); break;
    case kMenuLeo: host_->chrome().NavigateActive("onyx://leo"); break;
    case kMenuSync: host_->chrome().NavigateActive("onyx://sync"); break;
    case kMenuTorVpnRewards: host_->chrome().NavigateActive("onyx://tor"); break;
    case kMenuFind: host_->page().ShowFindBar(); break;
    case kMenuExit: host_->CloseWindow(); break;
    case kMenuNewWindow: {
      auto* win = new ShellWindow(host_->private_window_,
                                  {{"onyx://newtab", "", false, false}});
      win->Create();
      Log("NEW_WINDOW", "opened");
      break;
    }
    case kMenuZoomIn: HandleShortcutKey(187, true, false); break;
    case kMenuZoomOut: HandleShortcutKey(189, true, false); break;
    case kMenuZoomReset: HandleShortcutKey('0', true, false); break;
    case kMenuAbout: host_->chrome().NavigateActive("onyx://version"); break;
    case kMenuVersion: host_->chrome().NavigateActive("onyx://version"); break;
    case kMenuShortcuts: host_->chrome().NavigateActive("onyx://shortcuts"); break;
    case kMenuBookmarksBarAlways:
      host_->page().ApplySetting("bookmarks_bar_always",
                   g_profile.bookmarks_bar_always ? "false" : "true");
      break;
    case kMenuDevTools: host_->page().OpenDevTools(); break;
    case kMenuSavePage: host_->page().SavePageHtml(); break;
    case kMenuViewSource: {
      Tab* tab = host_->tabs().ActiveTab();
      if (tab && tab->url.rfind("http", 0) == 0)
        host_->tabs().OpenTab("view-source:" + tab->url);
      break;
    }
    case kMenuCloseWindow: host_->CloseWindow(); break;
    case kMenuVerticalTabs: host_->strip().ToggleVerticalTabs(); break;
    case kMenuSidebar: host_->strip().ToggleSidebar(); break;
    case kMenuTorWindow:
      // FIX-A: معطّل في القائمة؛ أي وصول هنا (اختصار
      // قديم/أمر مباشر) يفتح صفحة حالة Tor الصادقة
      // في التبويب الحالي فقط — لا نافذة خاصة متنكرة
      // باسم Tor أبدًا.
      host_->chrome().NavigateActive("onyx://tor");
      Log("TOR_UNAVAILABLE", "status-page");
      break;
    case kMenuSidebarOn: case kMenuSidebarAutohide: case kMenuSidebarOff: {
      // WAVE15-UI: ثلاثي Brave فعليًا عبر SetSidebarMode
      // (قبل: Autohide يُحفظ ويبقى الشريط ظاهرًا دائمًا).
      const char* mode = command_id == kMenuSidebarOn ? "on"
                         : command_id == kMenuSidebarAutohide ? "autohide"
                                                              : "off";
      host_->strip().SetSidebarMode(mode, !host_->private_window_);
      break;
    }
    case kMenuFullscreen:
      if (host_->window_)
        host_->window_->SetFullscreen(!host_->window_->IsFullscreen());
      break;
    case kMenuReopenClosed: HandleAccelerator(kAccelReopen); break;
    case kTabMenuNewRight: {
      host_->tabs().OpenTab("onyx://newtab");
      if (host_->tabs().tabs_.size() > host_->tabs().menu_tab_index_ + 2)
        host_->tabs().MoveTab(host_->tabs().tabs_.size() - 1, host_->tabs().menu_tab_index_ + 1);
      break;
    }
    case kTabMenuReload:
      if (auto b = host_->tabs().ActiveBrowser()) b->Reload();
      break;
    case kTabMenuDuplicate: host_->tabs().DuplicateTab(host_->tabs().menu_tab_index_); break;
    case kTabMenuPin: host_->tabs().TogglePin(host_->tabs().menu_tab_index_); break;
    case kTabMenuMute: {
      if (host_->tabs().menu_tab_index_ < host_->tabs().tabs_.size()) {
        Tab& tb = host_->tabs().tabs_[host_->tabs().menu_tab_index_];
        tb.muted = !tb.muted;
        if (tb.view && tb.view->GetBrowser())
          tb.view->GetBrowser()->GetHost()->SetAudioMuted(tb.muted);
        Log("TAB_MUTE", tb.muted ? "muted" : "unmuted");
        host_->strip().RebuildTabStrip();
        host_->session().SaveSession();
      }
      break;
    }
    case kTabMenuGroupNew: host_->tabs().GroupTabNew(host_->tabs().menu_tab_index_); break;
    case kTabMenuUngroup: host_->tabs().UngroupTab(host_->tabs().menu_tab_index_); break;
    case kTabMenuMoveBack:
      if (host_->tabs().menu_tab_index_ > 0) host_->tabs().MoveTab(host_->tabs().menu_tab_index_, host_->tabs().menu_tab_index_ - 1);
      break;
    case kTabMenuMoveForward:
      if (host_->tabs().menu_tab_index_ + 1 < host_->tabs().tabs_.size())
        host_->tabs().MoveTab(host_->tabs().menu_tab_index_, host_->tabs().menu_tab_index_ + 1);
      break;
    case kTabMenuClose: host_->tabs().CloseTab(host_->tabs().menu_tab_index_); break;
    case kTabMenuCloseDuplicates: host_->tabs().CloseDuplicates(host_->tabs().menu_tab_index_); break;
    case kTabMenuGroupEdit:
      if (host_->tabs().menu_tab_index_ < host_->tabs().tabs_.size())
        ShowGroupEditor(host_->tabs().tabs_[host_->tabs().menu_tab_index_].group_id);
      break;
    case kTabMenuGroupCollapse:
      if (host_->tabs().menu_tab_index_ < host_->tabs().tabs_.size()) {
        int gid = host_->tabs().tabs_[host_->tabs().menu_tab_index_].group_id;
        if (host_->tabs().collapsed_groups_.count(gid)) host_->tabs().collapsed_groups_.erase(gid);
        else host_->tabs().collapsed_groups_.insert(gid);
        host_->strip().RebuildTabStrip();
      }
      break;
    case kTabMenuGroupClose:
      if (host_->tabs().menu_tab_index_ < host_->tabs().tabs_.size())
        host_->tabs().CloseGroup(host_->tabs().tabs_[host_->tabs().menu_tab_index_].group_id);
      break;
    case kTabMenuCloseOthers: host_->tabs().CloseOthers(host_->tabs().menu_tab_index_); break;
    case kTabMenuCloseRight: host_->tabs().CloseRight(host_->tabs().menu_tab_index_); break;
    case kTabMenuBookmarkAll: {
      if (!host_->private_window_) {
        for (auto& tb : host_->tabs().tabs_) {
          if (tb.url.rfind("http", 0) != 0) continue;
          bool dup = false;
          for (auto& sc : g_profile.shortcuts) dup = dup || sc.second == tb.url;
          if (!dup) g_profile.shortcuts.push_back({tb.title, tb.url});
        }
        SaveProfileNow();
        host_->strip().bookmarks_built_count_ = static_cast<size_t>(-1);
        Log("BOOKMARK_ALL_TABS", std::to_string(g_profile.shortcuts.size()));
      }
      break;
    }
    default:
      if (command_id >= kMenuRecentlyClosedBase &&
          command_id < kMenuRecentlyClosedBase + 100) {
        host_->tabs().ReopenClosedAt(
            static_cast<size_t>(command_id - kMenuRecentlyClosedBase));
      } else if (command_id >= kTabMenuMoveToBase &&
          command_id < kTabMenuMoveToBase + 100) {
        host_->tabs().MoveTab(host_->tabs().menu_tab_index_,
                static_cast<size_t>(command_id - kTabMenuMoveToBase));
      } else if (command_id >= kTabMenuActivateBase &&
                 command_id < kTabMenuActivateBase + 100) {
        host_->tabs().ActivateTab(static_cast<size_t>(command_id - kTabMenuActivateBase));
      } else if (command_id >= kTabMenuGroupJoinBase &&
                 command_id < kTabMenuGroupJoinBase + 800) {
        host_->tabs().JoinGroup(host_->tabs().menu_tab_index_, command_id - kTabMenuGroupJoinBase);
      }
      break;
  }
}
void ChromeController::HideSuggestions() {
  suggestions_.clear();
  suggestion_sel_ = -1;
  if (suggest_overlay_) suggest_overlay_->SetVisible(false);
}
void MenuController::ShowGroupEditor(int group_id) {
  std::string name;
  int color_index = -1;
  for (auto& tab : host_->tabs().tabs_) {
    if (tab.group_id == group_id) {
      name = tab.group_name;
      color_index = tab.group_color;
      break;
    }
  }
  if (name.empty()) return;
  if (color_index < 0) color_index = (group_id - 1) % 8;
  auto* popup = new GroupEditorPopup(
      name, color_index, host_->tabs().collapsed_groups_.count(group_id) > 0,
      [this, group_id](std::string action, std::string new_name, int color) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self, int gid,
                                   std::string act, std::string nm, int col) {
                                  if (self->closing_) return;  // H1
                                  if (act == "save") {
                                    self->tabs().RenameGroup(gid, nm, col);
                                  } else if (act == "collapse") {
                                    if (self->tabs().collapsed_groups_.count(gid))
                                      self->tabs().collapsed_groups_.erase(gid);
                                    else
                                      self->tabs().collapsed_groups_.insert(gid);
                                    self->strip().RebuildTabStrip();
                                  } else if (act == "ungroup") {
                                    for (size_t i = 0; i < self->tabs().tabs_.size(); ++i)
                                      if (self->tabs().tabs_[i].group_id == gid)
                                        self->tabs().UngroupTab(i);
                                  } else if (act == "close") {
                                    self->tabs().CloseGroup(gid);
                                  }
                                },
                                CefRefPtr<ShellWindow>(host_), group_id,
                                action, new_name, color));
      });
  CefWindow::CreateTopLevelWindow(popup);
}
void MenuController::ShowSiteInfo() {
  Tab* tab = host_->tabs().ActiveTab();
  if (!tab || tab->url.rfind("http", 0) != 0) {
    Log("SITE_INFO_INTERNAL",
        tab ? SafeUrlForLog(tab->url) : "");  // WSJR-06
    return;
  }
  std::string host = onyx::HostOf(tab->url);
  bool secure = tab->url.rfind("https://", 0) == 0;
  std::string origin = (secure ? "https://" : "http://") + host;
  // قرارات أذونات هذا الأصل من ملف بيانات النافذة.
  const char* kKeys[] = {"camera", "microphone", "location",
                         "notifications", "clipboard", "midi",
                         "protected_media"};
  std::map<std::string, std::string> decisions;
  {
    std::ifstream in(host_->DataDir() + "/permissions.txt");
    std::string line;
    while (std::getline(in, line)) {
      std::vector<std::string> f;
      size_t start = 0;
      while (true) {
        size_t tabpos = line.find('\t', start);
        f.push_back(line.substr(start, tabpos == std::string::npos
                                           ? std::string::npos
                                           : tabpos - start));
        if (tabpos == std::string::npos) break;
        start = tabpos + 1;
      }
      if (f.size() == 3 && f[0] == origin) decisions[f[1]] = f[2];
    }
  }
  std::vector<std::pair<std::string, std::string>> perms;
  for (auto* key : kKeys)
    perms.push_back({key, decisions.count(key) ? decisions[key] : "ask"});
  auto* popup = new SiteInfoPopup(
      origin, secure,
      host_->fetch().SiteBlockedCount(host), perms,
      [this, origin](std::string action) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self,
                                   std::string org, std::string act) {
                                  if (self->closing_) return;  // H1
                                  if (act.rfind("perm:", 0) == 0) {
                                    std::string key = act.substr(5);
                                    // تدوير سؤال→سماح→حظر→سؤال من
                                    // القرار الحالي في الملف.
                                    std::string current = "ask";
                                    std::ifstream in(self->DataDir() +
                                                     "/permissions.txt");
                                    std::string line;
                                    while (std::getline(in, line)) {
                                      if (line.rfind(org + "\t" + key + "\t", 0) == 0)
                                        current = line.substr(org.size() +
                                                              key.size() + 2);
                                    }
                                    std::string next =
                                        current == "ask" ? "allow"
                                        : current == "allow" ? "block"
                                                             : "ask";
                                    Stage45Action(
                                        "permissions",
                                        "action=set&origin=" + UrlEncode(org) +
                                            "&perm=" + key +
                                            "&decision=" + next,
                                        self->DataDir());
                                    SyncPermissionContentSettings(
                                        self->RequestContext(),
                                        self->DataDir());
                                    Log("SITE_PERMISSION_SET",
                                        org + " " + key + "=" + next);
                                  } else if (act == "clear-cookies") {
                                    if (auto mgr = self->RequestContext()
                                                       ->GetCookieManager(nullptr))
                                      mgr->DeleteCookies(org, "", nullptr);
                                    Log("SITE_COOKIES_CLEARED", org);
                                  } else if (act == "all-permissions") {
                                    self->chrome().NavigateActive("onyx://permissions");
                                  }
                                },
                                CefRefPtr<ShellWindow>(host_), origin,
                                action));
      });
  CefWindow::CreateTopLevelWindow(popup);
}
namespace {
class SavePageVisitor : public CefStringVisitor {
 public:
  SavePageVisitor(std::string dir, std::string title)
      : dir_(std::move(dir)), title_(std::move(title)) {}
  void Visit(const CefString& string) override {
    std::string html = string.ToString();
    std::string name = title_;
    for (auto& c : name)
      if (c == '/' || c == '\\' || c == ':' || c == '\t' || c == '\n' ||
          static_cast<unsigned char>(c) < 0x20)
        c = '_';
    if (name.empty()) name = "page";
    if (name.size() > 60) name.resize(60);
    std::error_code ec;
    std::filesystem::create_directories(dir_, ec);
    std::string path = dir_ + "/" + name + ".html";
    for (int n = 1; std::filesystem::exists(path); ++n)
      path = dir_ + "/" + name + " (" + std::to_string(n) + ").html";
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    out << html;
    Log("PAGE_SAVED", "bytes=" + std::to_string(html.size()));  // WSJR-06: لا مسار
  }

 private:
  std::string dir_, title_;
  IMPLEMENT_REFCOUNTING(SavePageVisitor);
};
}  // namespace
void PageController::SavePageHtml() {
  auto browser = host_->tabs().ActiveBrowser();
  Tab* tab = host_->tabs().ActiveTab();
  if (!browser || !tab) return;
  std::string dir = host_->private_window_
                        ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                          : "/tmp") +
                              "/Downloads"
                        : host_->DataDir() + "/downloads";
  browser->GetMainFrame()->GetSource(new SavePageVisitor(dir, tab->title));
}
void PageController::OpenDevTools() {
  auto browser = host_->tabs().ActiveBrowser();
  if (!browser) return;
  CefWindowInfo window_info;
  CefBrowserSettings settings;
  browser->GetHost()->ShowDevTools(window_info, nullptr, settings,
                                   CefPoint());
  Log("DEVTOOLS_OPENED", "");
}
void PageController::CopyTextViaPage(const std::string& text) {
  auto browser = host_->tabs().ActiveBrowser();
  if (!browser) return;
  std::string escaped;
  for (char c : text) {
    if (c == '\\') escaped += "\\\\";
    else if (c == '"') escaped += "\\\"";
    else if (c == '\n') escaped += "\\n";
    else if (c == '\r') escaped += "\\r";
    else escaped += c;
  }
  std::string js =
      "(function(){var t=\"" + escaped + "\";"
      "function fallback(){var ta=document.createElement('textarea');"
      "ta.value=t;ta.style.position='fixed';ta.style.opacity='0';"
      "document.body.appendChild(ta);ta.select();"
      "try{document.execCommand('copy')}catch(e){}ta.remove()}"
      "if(navigator.clipboard&&navigator.clipboard.writeText)"
      "{navigator.clipboard.writeText(t).catch(fallback)}else{fallback()}"
      "})()";
  browser->GetMainFrame()->ExecuteJavaScript(
      js, browser->GetMainFrame()->GetURL(), 0);
  Log("COPY_TEXT", "len=" + std::to_string(text.size()));
}
void ChromeController::ShowSuggestions() {
  if (!host_->window_ || !omnibox_) return;
  std::string query = omnibox_->GetText().ToString();
  Tab* tab = host_->tabs().ActiveTab();
  if (query.empty() || (tab && query == DisplayUrl(*tab))) {
    HideSuggestions();
    return;
  }
  std::string history_tsv, bookmarks_tsv;
  if (!host_->private_window_) {
    for (auto& hp : host_->history().history_pairs_) {
      std::string title = hp.second;
      for (auto& c : title) if (c == char(9) || c == char(10)) c = ' ';
      history_tsv += hp.first + char(9) + title + char(10);
    }
    for (auto& sc : g_profile.shortcuts) {
      std::string title = sc.first;
      for (auto& c : title) if (c == char(9) || c == char(10)) c = ' ';
      bookmarks_tsv += title + char(9) + sc.second + char(10);
    }
  }
  // تبويبات هذه النافذة فقط (خاصة لا ترى تبويبات العادية
  // ولا سجلها/إشاراتها): اقتراح "التبديل إلى تبويب".
  std::string tabs_tsv;
  for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
    if (i == host_->tabs().active_) continue;
    std::string title = host_->tabs().tabs_[i].title, url = host_->tabs().tabs_[i].url;
    for (auto& c : title) if (c == char(9) || c == char(10)) c = ' ';
    for (auto& c : url) if (c == char(9) || c == char(10)) c = ' ';
    tabs_tsv += title + char(9) + url + char(9) + std::to_string(i) +
                char(10);
  }
  char buf[16384];
  // TEAM9/VIS-12: خاصة تنادي مدخل الخاصة البنيوي
  // (لا سجل/إشارات في توقيعه)، لا العامة بقيم فارغة.
  int n = host_->private_window_
              ? onyx_omnibox_suggestions_private(query.c_str(),
                                                 tabs_tsv.c_str(), buf,
                                                 sizeof(buf))
              : onyx_omnibox_suggestions2(query.c_str(), history_tsv.c_str(),
                                          bookmarks_tsv.c_str(),
                                          tabs_tsv.c_str(), buf,
                                          sizeof(buf));
  suggestions_.clear();
  if (n > 0) {
    std::string text(buf, n);
    size_t start = 0;
    while (start < text.size()) {
      size_t nl = text.find(char(10), start);
      std::string line = text.substr(
          start, nl == std::string::npos ? std::string::npos : nl - start);
      start = nl == std::string::npos ? text.size() : nl + 1;
      size_t t1 = line.find(char(9));
      size_t t2 = t1 == std::string::npos ? t1 : line.find(char(9), t1 + 1);
      size_t t3 = t2 == std::string::npos ? t2 : line.find(char(9), t2 + 1);
      if (t2 == std::string::npos) continue;
      int tab_index = -1;
      if (t3 != std::string::npos)
        tab_index = std::atoi(line.substr(t3 + 1).c_str());
      suggestions_.push_back(
          {line.substr(0, t1), line.substr(t1 + 1, t2 - t1 - 1),
           line.substr(t2 + 1, t3 == std::string::npos
                                   ? std::string::npos
                                   : t3 - t2 - 1),
           tab_index});
    }
  }
  if (suggestions_.empty()) {
    HideSuggestions();
    return;
  }
  if (suggestion_sel_ >= static_cast<int>(suggestions_.size()))
    suggestion_sel_ = static_cast<int>(suggestions_.size()) - 1;
  int height = static_cast<int>(suggestions_.size()) * 38 + 16;
  {
    // TEAM9/VIS-05: لوحة الاقتراحات لا تتجاوز النافذة؛
    // الفائض صفوف أقل معلنة بسجل لا قص صامت.
    int needs_scroll = 0;
    int fit = onyx_menu_fit(g_opt.height, layout::kChromeUiHeight + 6, height, 8, &needs_scroll);
    if (needs_scroll && fit < height) {
      size_t rows = static_cast<size_t>(std::max(1, (fit - 12) / 38));
      if (rows < suggestions_.size()) {
        Log("SUGGESTIONS_FIT",
            "rows=" + std::to_string(rows) + "/" +
                std::to_string(suggestions_.size()));
        suggestions_.resize(rows);
        height = static_cast<int>(rows) * 38 + 16;
      }
    }
  }
  // TEAM10: عرض الاقتراحات = عرض شريط العنوان الفعلي
  // كما Brave، لا 640 ثابتة تنفصل عنه.
  // TEAM28: عرض/موضع الحبة من صفحة الكروم نفسها
  // (يصل مع طلب الاقتراح) لا من حقل أصلي مخفي.
  int panel_w = std::clamp(chrome_pill_w_ > 0 ? chrome_pill_w_ : 680,
                           320, std::max(320, g_opt.width - 16));
  auto panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(panel_w, height, AppearanceColor(AppearancePalette().surface)));
  panel->SetBackgroundColor(AppearanceColor(AppearancePalette().surface));
  CefBoxLayoutSettings settings;
  settings.horizontal = false;
  settings.inside_border_horizontal_spacing = 6;
  settings.inside_border_vertical_spacing = 6;
  settings.between_child_spacing = 0;
  panel->SetToBoxLayout(settings);
  // TEAM11: خط ذهبي علوي يربط اللوحة بهوية ONYX.
  auto gold_bar = CefPanel::CreatePanel(
      new SizedPanelDelegate(panel_w - 12, 2, AppearanceColor(AppearancePalette().accent)));
  gold_bar->SetBackgroundColor(AppearanceColor(AppearancePalette().accent));
  panel->AddChildView(gold_bar);
  for (size_t i = 0; i < suggestions_.size(); ++i) {
    auto& sug = suggestions_[i];
    icon::Kind ic = icon::kSearch;
    if (sug.kind == "history") ic = icon::kHistory;
    else if (sug.kind == "bookmark") ic = icon::kStarFilled;
    else if (sug.kind == "internal") ic = icon::kSettings;
    else if (sug.kind == "typed") ic = icon::kGlobe;
    else if (sug.kind == "tab") ic = icon::kGroup;
    std::string label = sug.title;
    if (sug.kind == "tab")
      label = std::string(Rtl() ? "التبديل إلى تبويب: " : "Switch to tab: ") +
              sug.title;
    if (sug.kind != "typed" && sug.kind != "search" && sug.url != sug.title)
      label += "  —  " + sug.url;
    if (label.size() > 84) label = label.substr(0, 84);
    bool sel = static_cast<int>(i) == suggestion_sel_;
    auto row = MakeIconButton(ic, kBtnSuggestionBase + static_cast<int>(i),
                              label, color::kWhite, panel_w - 12,
                              38, 18, label);
    row->SetHorizontalAlignment(Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                      : CEF_HORIZONTAL_ALIGNMENT_LEFT);
    row->SetFontList("sans-serif, 13px");
    if (sel) {
      auto row_panel = CefPanel::CreatePanel(
          new SizedPanelDelegate(panel_w - 12, 38, AppearanceColor(AppearancePalette().hover)));
      row_panel->SetBackgroundColor(AppearanceColor(AppearancePalette().hover));
      host_->strip().pill_bgs_.push_back({row_panel, AppearanceColor(AppearancePalette().hover)});
      row_panel->SetToFillLayout();
      {
        auto bg = CefLabelButton::CreateLabelButton(host_, "");
        bg->SetID(kBtnSuggestionBase + static_cast<int>(i));
        bg->SetMinimumSize(CefSize(panel_w - 12, 38));
        bg->SetMaximumSize(CefSize(panel_w - 12, 38));
        auto img = icon::Pill(panel_w - 12, 38, AppearanceColor(AppearancePalette().hover), 8);
        bg->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        bg->SetImage(CEF_BUTTON_STATE_HOVERED, img);
        row_panel->AddChildView(bg);
      }
      row_panel->AddChildView(row);
      panel->AddChildView(row_panel);
    } else {
      panel->AddChildView(row);
    }
  }
  if (suggest_overlay_) {
    suggest_overlay_->Destroy();
    suggest_overlay_ = nullptr;
  }
  suggest_overlay_ =
      host_->window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, false);
  if (suggest_overlay_) {
    // تحت شريط العنوان مباشرة؛ في RTL يبدأ من اليمين.
    int x = chrome_pill_x_;
    int w = panel_w;
    x = std::clamp(x, 8, std::max(8, g_opt.width - w - 8));
    suggest_overlay_->SetBounds(
        CefRect(x, layout::kChromeUiHeight + 6, w, height));
    suggest_overlay_->SetVisible(true);
    panel->SetBackgroundColor(AppearanceColor(AppearancePalette().surface));
  }
  // VIS-12: العدد وحالة خاصة فقط (لا نص استعلام) حتى
  // يُختبر تشغيلًا أن خاصة بلا سجل/إشارات.
  Log("OMNIBOX_SUGGESTIONS",
      "count=" + std::to_string(suggestions_.size()) +
          " private=" + (host_->private_window_ ? "1" : "0"));
}
void ChromeController::ChooseSuggestion(size_t index) {
  if (index >= suggestions_.size()) return;
  auto sug = suggestions_[index];
  HideSuggestions();
  if (sug.kind == "tab" && sug.tab_index >= 0 &&
      static_cast<size_t>(sug.tab_index) < host_->tabs().tabs_.size()) {
    host_->tabs().ActivateTab(static_cast<size_t>(sug.tab_index));
    Log("OMNIBOX_SWITCH_TAB", std::to_string(sug.tab_index));
    return;
  }
  NavigateActive(sug.url);
  if (auto browser = host_->tabs().ActiveBrowser()) browser->GetHost()->SetFocus(true);
}
void ChromeController::OnAfterUserAction(CefRefPtr<CefTextfield> field) {
  if (field == omnibox_) {
    suggestion_sel_ = -1;
    ShowSuggestions();
  } else if (host_->page().find_field_ && field == host_->page().find_field_) {
    host_->page().RunFind(true, false);  // بحث تزايدي كما الأصل
  }
}
bool ChromeController::OnKeyEvent(CefRefPtr<CefTextfield> field,
                             const CefKeyEvent& event) {
  // TEAM16-RECORDING: Enter قد يصل CHAR وحده في
  // Views؛ RAW/KEYDOWN وحدهما كانا يفوّتانه حيًا.
  if (event.type == KEYEVENT_CHAR) {
    if (event.character == u'\r' || event.character == u'\n' ||
        event.windows_key_code == 13)
      return HandleTextfieldKey(field, 13, event.modifiers);
    return false;
  }
  if (event.type != KEYEVENT_RAWKEYDOWN && event.type != KEYEVENT_KEYDOWN)
    return false;
  return HandleTextfieldKey(field, event.windows_key_code,
                            event.modifiers);
}
bool ChromeController::OnKeyboardEvent(CefRefPtr<CefTextfield> field,
                                  const CefKeyboardInputEvent& event) {
  if (event.type == CEF_KEY_EVENT_CHAR) {
    if (event.text[0] == u'\r' || event.text[0] == u'\n' ||
        event.windows_key_code == 13)
      return HandleTextfieldKey(field, 13, event.modifiers);
    return false;
  }
  if (event.type != CEF_KEY_EVENT_RAWKEYDOWN &&
      event.type != CEF_KEY_EVENT_KEYDOWN)
    return false;
  int vk = event.windows_key_code;
  // نص الحدث نفسه حسم أخير لـEnter إن غاب vk.
  if (vk == 0 && (event.text[0] == u'\r' || event.text[0] == u'\n'))
    vk = 13;
  return HandleTextfieldKey(field, vk, event.modifiers);
}
bool ChromeController::HandleTextfieldKey(CefRefPtr<CefTextfield> field, int vk,
                                     uint32_t modifiers) {
  // TEAM16-RECORDING: مفاتيح X11 keysym إن وصلت
  // مكان vk على Linux تُطبَّع لقيم Windows نفسها.
  if (vk == 65293 || vk == 65421) vk = 13;       // Return / KP_Enter
  else if (vk == 65307) vk = 27;                 // Escape
  else if (vk == 65364) vk = 40;                 // Down
  else if (vk == 65362) vk = 38;                 // Up
  bool is_find = host_->page().find_field_ && field == host_->page().find_field_;
  bool handled_key = vk == 27 || (field == omnibox_ &&
                                  (vk == 13 || vk == 40 || vk == 38)) ||
                     (is_find && vk == 13);
  if (!handled_key) return false;
  double now_ms = ElapsedMs();
  bool repeat = (modifiers & EVENTFLAG_IS_REPEAT) != 0;
  double dedupe_ms = vk == 13 && !is_find ? 500 : 120;
  if (vk == last_textfield_vk_ && is_find == last_textfield_find_ &&
      now_ms - last_textfield_key_ms_ < dedupe_ms &&
      (vk == 13 || !repeat))
    return true;  // نفس الضغطة وصلت مرتين؛ لا تنفيذ ثانٍ
  last_textfield_vk_ = vk;
  last_textfield_key_ms_ = now_ms;
  last_textfield_find_ = is_find;
  if (vk == 27 && host_->menus().MenuOpen()) {  // TEAM14
    host_->menus().DismissDarkMenu("escape");
    return true;
  }
  if (vk == 27 && host_->menus().ExtPopupOpen()) {
    host_->menus().DismissExtPopup("escape");
    return true;
  }
  if (field == omnibox_) {
    if (vk == 40 || vk == 38) {  // Down / Up بين الاقتراحات
      if (suggestions_.empty()) ShowSuggestions();
      if (!suggestions_.empty()) {
        int count = static_cast<int>(suggestions_.size());
        suggestion_sel_ = vk == 40
                              ? (suggestion_sel_ + 1) % count
                              : (suggestion_sel_ - 1 + count) % count;
        ShowSuggestions();
        omnibox_->SetText(suggestions_[suggestion_sel_].url);
      }
      return true;
    }
    if (vk == 27) {  // Esc
      HideSuggestions();
      if (Tab* tab = host_->tabs().ActiveTab()) omnibox_->SetText(DisplayUrl(*tab));
      return true;
    }
    if (vk != 13) return false;  // Enter
    std::string input = omnibox_->GetText().ToString();
    Log("OMNIBOX_ENTER", SafeUrlForLog(ResolveInput(input)));
    HideSuggestions();
    NavigateActive(input);
    if (auto browser = host_->tabs().ActiveBrowser()) browser->GetHost()->SetFocus(true);
    return true;
  }
  if (is_find) {
    if (vk == 27) {
      host_->page().CloseFindBar();
      return true;
    }
    if (vk != 13) return false;
    bool shift = (modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
    host_->page().RunFind(!shift, true);
    return true;
  }
  return false;
}
void MenuController::ShowShieldsPanel() {
  if (!host_->window_) return;
  if (shields_popup_) {
    shields_popup_->Close();
    shields_popup_ = nullptr;
    return;
  }
  Tab* tab = host_->tabs().ActiveTab();
  std::string host = tab ? onyx::HostOf(tab->url) : "";
  shields_popup_ = new ShieldsPopup(
      host.empty() ? (tab ? tab->url : "") : host,
      host_->fetch().SiteBlockedCount(host),
      host_->fetch().SiteShieldsFor(host),
      host_->fetch().ShieldsPanelTsv(host),
      [this](int action) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self, int a) {
                                  self->fetch().HandleShieldsAction(a);
                                },
                                CefRefPtr<ShellWindow>(host_), action));
      },
      [this, host]() { return host_->fetch().ShieldsPanelTsv(host); });
  CefWindow::CreateTopLevelWindow(shields_popup_);
  Log("SHIELDS_PANEL", "blocked=" + std::to_string(host_->fetch().blocked_here_));
}
void MenuController::ShowPermissionPrompt(
    const std::string& origin, uint32_t bits,
    CefRefPtr<CefPermissionPromptCallback> callback) {
  auto* popup = new PermissionPopup(origin, bits, callback, host_->DataDir());
  CefWindow::CreateTopLevelWindow(popup);
}
void PageController::ShowFindBar() {
  if (!host_->window_) return;
  auto panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(420, 48, AppearanceColor(AppearancePalette().surface)));
  panel->SetBackgroundColor(AppearanceColor(AppearancePalette().surface));
  CefBoxLayoutSettings settings;
  settings.horizontal = true;
  settings.inside_border_horizontal_spacing = 8;
  settings.inside_border_vertical_spacing = 8;
  panel->SetToBoxLayout(settings);
  find_field_ = CefTextfield::CreateTextfield(host_);
  find_field_->SetPlaceholderText(host_->chrome().Rtl() ? "بحث في الصفحة" : "Find in page");
  find_field_->SetAccessibleName(host_->chrome().Rtl() ? "بحث في الصفحة" : "Find in page");
  find_field_->SetBackgroundColor(AppearanceColor(AppearancePalette().bg));
  auto find_prev = host_->chrome().MakeIconButton(host_->chrome().Rtl() ? icon::kChevronRight : icon::kChevronLeft,
                                  kBtnFindPrev, host_->chrome().Rtl() ? "السابق" : "Previous",
                                  color::kWhite, 30, 32, 16);
  auto find_next = host_->chrome().MakeIconButton(host_->chrome().Rtl() ? icon::kChevronLeft : icon::kChevronRight,
                                  kBtnFindNext, host_->chrome().Rtl() ? "التالي" : "Next",
                                  color::kWhite, 30, 32, 16);
  auto find_close = host_->chrome().MakeIconButton(icon::kClose, kBtnFindClose,
                                   host_->chrome().Rtl() ? "إغلاق البحث" : "Close find bar",
                                   color::kWhite, 30, 32, 16);
  // TEAM14-INTEGRATION: عدّاد «نشط/عدد» من
  // CefFindHandler عبر Rust، بجانب الحقل كما الأصل.
  find_count_ = host_->chrome().MakeButton("0/0", 0, 56, AppearanceColor(AppearancePalette().surface), AppearanceColor(AppearancePalette().muted));
  find_count_->SetAccessibleName(host_->chrome().Rtl() ? "عدد نتائج البحث"
                                       : "Find result count");
  std::vector<CefRefPtr<CefView>> find_views = {find_field_, find_count_,
                                                find_prev, find_next,
                                                find_close};
  if (host_->chrome().Rtl()) std::reverse(find_views.begin(), find_views.end());
  for (auto& v : find_views) panel->AddChildView(v);
  if (auto layout_ptr = panel->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout())
      box->SetFlexForView(find_field_, 1);
  }
  find_overlay_ =
      host_->window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, true);
  if (find_overlay_) {
    find_overlay_->SetBounds(CefRect(host_->chrome().Rtl() ? 20 : g_opt.width - 440, 84, 420, 48));
    find_overlay_->SetVisible(true);
    panel->SetBackgroundColor(AppearanceColor(AppearancePalette().surface));
  }
  find_field_->RequestFocus();
  Log("FIND_BAR", "shown");
}
bool MenuController::HandleAccelerator(int command_id) {
  switch (command_id) {
    case kAccelNewTab: host_->tabs().OpenTab("onyx://newtab"); return true;
    case kAccelCloseTab: host_->tabs().CloseTab(host_->tabs().active_); return true;
    case kAccelOmnibox:
      if (host_->chrome().chrome_view_ && host_->chrome().chrome_view_->GetBrowser()) {
        host_->chrome().chrome_view_->RequestFocus();
        host_->chrome().chrome_view_->GetBrowser()->GetMainFrame()->ExecuteJavaScript(
            "window.__onyxFocusUrl&&__onyxFocusUrl()",
            host_->chrome().chrome_view_->GetBrowser()->GetMainFrame()->GetURL(), 0);
      } else if (host_->chrome().omnibox_) {
        host_->chrome().omnibox_->RequestFocus();
        host_->chrome().omnibox_->SelectAll(false);
      }
      return true;
    case kAccelReload:
      if (auto b = host_->tabs().ActiveBrowser()) b->Reload();
      return true;
    case kAccelFind: host_->page().ShowFindBar(); return true;
    case kAccelPrint: host_->page().PrintActive(false); return true;
    case kAccelReopen:
      if (!host_->tabs().closed_tabs_.empty()) host_->tabs().ReopenClosedAt(host_->tabs().closed_tabs_.size() - 1);
      return true;
  }
  return false;
}
bool MenuController::HandleShortcutKey(int vk, bool ctrl, bool shift) {
  if (host_->closing_ || !ctrl) return false;  // H1
  switch (vk) {
    case 'T': return HandleAccelerator(shift ? kAccelReopen : kAccelNewTab);
    case 'W':
      if (shift) { host_->CloseWindow(); return true; }
      return HandleAccelerator(kAccelCloseTab);
    case 'H': host_->chrome().NavigateActive("onyx://history"); return true;
    case 'J': host_->chrome().NavigateActive("onyx://downloads"); return true;
    case 'O':
      if (shift) { host_->chrome().NavigateActive("onyx://bookmarks"); return true; }
      return false;
    case 'B':
      if (shift) {
        host_->page().ApplySetting("bookmarks_bar_always",
                     g_profile.bookmarks_bar_always ? "false" : "true");
        return true;
      }
      return false;
    case 'I':
      if (shift) { host_->page().OpenDevTools(); return true; }
      return false;
    case 'U': {
      Tab* t = host_->tabs().ActiveTab();
      if (t && t->url.rfind("http", 0) == 0) host_->tabs().OpenTab("view-source:" + t->url);
      return true;
    }
    case 'S': host_->page().SavePageHtml(); return true;
    case 'L': return HandleAccelerator(kAccelOmnibox);
    case 'R': return HandleAccelerator(kAccelReload);
    case 'F': return HandleAccelerator(kAccelFind);
    case 'P': return HandleAccelerator(kAccelPrint);
    case 'D': host_->history().AddBookmarkForActive(); return true;
    case 'N': {
      if (shift) {
        auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
        priv->Create();
        Log("PRIVATE_WINDOW", "opened");
      } else {
        auto* win = new ShellWindow(host_->private_window_,
                                    {{"onyx://newtab", "", false, false}});
        win->Create();
        Log("NEW_WINDOW", "opened");
      }
      return true;
    }
    case 33:  // PageUp: تبويب سابق، ومع Shift نقل للخلف
      if (shift) {
        if (host_->tabs().active_ > 0) host_->tabs().MoveTab(host_->tabs().active_, host_->tabs().active_ - 1);
      } else if (!host_->tabs().tabs_.empty()) {
        host_->tabs().ActivateTab((host_->tabs().active_ + host_->tabs().tabs_.size() - 1) % host_->tabs().tabs_.size());
      }
      return true;
    case 34:  // PageDown: تبويب تالٍ، ومع Shift نقل للأمام
      if (shift) {
        if (host_->tabs().active_ + 1 < host_->tabs().tabs_.size()) host_->tabs().MoveTab(host_->tabs().active_, host_->tabs().active_ + 1);
      } else if (!host_->tabs().tabs_.empty()) {
        host_->tabs().ActivateTab((host_->tabs().active_ + 1) % host_->tabs().tabs_.size());
      }
      return true;
    case 9:  // Tab
      if (!host_->tabs().tabs_.empty()) {
        size_t next = shift ? (host_->tabs().active_ + host_->tabs().tabs_.size() - 1) % host_->tabs().tabs_.size()
                            : (host_->tabs().active_ + 1) % host_->tabs().tabs_.size();
        host_->tabs().ActivateTab(next);
      }
      return true;
    case 187: case 107: {  // + zoom in
      Tab* t = host_->tabs().ActiveTab();
      if (t && host_->tabs().ActiveBrowser()) {
        t->zoom = std::min(3.0, t->zoom + 0.5);
        host_->tabs().ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    case 189: case 109: {  // - zoom out
      Tab* t = host_->tabs().ActiveTab();
      if (t && host_->tabs().ActiveBrowser()) {
        t->zoom = std::max(-3.0, t->zoom - 0.5);
        host_->tabs().ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    default:
      if (vk >= '1' && vk <= '9' && !shift) {
        size_t idx = vk == '9' ? host_->tabs().tabs_.size() - 1
                               : static_cast<size_t>(vk - '1');
        if (idx < host_->tabs().tabs_.size()) host_->tabs().ActivateTab(idx);
        return true;
      }
      return false;
    case '0': {
      Tab* t = host_->tabs().ActiveTab();
      if (t && host_->tabs().ActiveBrowser()) {
        t->zoom = 0.0;
        host_->tabs().ActiveBrowser()->GetHost()->SetZoomLevel(0.0);
      }
      return true;
    }
  }
  return false;
}
