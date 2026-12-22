// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: قائمة داكنة/أوامر/اقتراحات عنوان/لوحة مفاتيح/اختصارات

#include "stage7_window.h"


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
  menu_align_right_ = align_right;
  menu_kind_ = kind;
  // TEAM18-MENU: القائمة الرئيسية بطاقة عائمة كما
  // الصورة 1344×756 — يسارًا في RTL بهامش 10 وتحت
  // الكروم (41+49) بهامش 12 فتبدأ عند y=102، ومرآتها
  // يمينًا في LTR. قوائم التبويب تبقى عند شريطها.
  CefRect wb = host_->window_ ? host_->window_->GetBounds() : CefRect(0,0,g_opt.width,g_opt.height);
  // EXT-002.1.1: قائمة puzzle عرضها 300 (هدف
  // 280–320) في LTR وRTL معًا، ملتصقة بزرها
  // وتحت التولبار فلا تغطيه؛ غيرها كما كان.
  bool ext_menu = kind == "extensions";
  menu_width_ = ext_menu ? 300 : 0;
  int menu_w = ext_menu ? 300 : (host_->chrome().Rtl() ? 501 : 390);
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
      b->SetID(400001);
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
  if (!menu_scrim_overlay_) {
    auto scrim = CefLabelButton::CreateLabelButton(host_, "");
    scrim->SetID(400000);
    // TEAM16-RECORDING: بلا ink-drop/hover paint؛
    // زر بملء النافذة أي رسم حالة له يسودّها كلها.
    scrim->SetInkDropEnabled(false);
    scrim->SetBackgroundColor(CefColorSetARGB(0, 0, 0, 0));
    scrim->SetMinimumSize(CefSize(g_opt.width, g_opt.height));
    scrim->SetMaximumSize(CefSize(g_opt.width, g_opt.height));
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
    menu_scrim_overlay_ =
        host_->window_->AddOverlayView(scrim, CEF_DOCKING_MODE_CUSTOM, false);
    if (menu_scrim_overlay_) {
      menu_scrim_overlay_->SetBounds(
          CefRect(0, 0, g_opt.width, g_opt.height));
      menu_scrim_overlay_->SetVisible(true);
    }
  }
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
                     std::max(8, g_opt.height - 8 - view_h));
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
// EXT-002.1: أوامر قائمة puzzle. 7200 إدارة،
// 7201+i تبديل pin للإضافة i في ext_menu_ids_.
constexpr int kExtMenuManage = 7200;
constexpr int kExtMenuPinBase = 7201;
void MenuController::ShowExtensionsMenu(int anchor_x, int anchor_y) {
  ext_menu_anchor_x_ = anchor_x;
  ext_menu_anchor_y_ = anchor_y;
  bool ar = host_->chrome().Rtl();
  auto model = CefMenuModel::CreateMenuModel(host_);
  ext_menu_ids_.clear();
  for (auto& e : onyx_ext::Installed(g_profile_dir)) {
    int id = kExtMenuPinBase + static_cast<int>(ext_menu_ids_.size());
    ext_menu_ids_.push_back(e.id);
    // علامة الصح = مثبّتة في الشريط؛ الاسم وحده
    // حتى لا يُقصّ داخل عرض 300.
    model->AddCheckItem(id, e.name);
    model->SetChecked(id, e.pinned);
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
    onyx_ext::TogglePinned(
        g_profile_dir, ext_menu_ids_[command_id - kExtMenuPinBase]);
    host_->chrome().last_chrome_state_js_.clear();
    host_->chrome().PushChromeState();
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
    Log("SITE_INFO_INTERNAL", tab ? tab->url : "");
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
    Log("PAGE_SAVED", path + " bytes=" + std::to_string(html.size()));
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
