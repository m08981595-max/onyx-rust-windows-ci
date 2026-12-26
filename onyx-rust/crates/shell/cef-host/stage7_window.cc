// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: أزرار/حبة تبويب/شريط جانبي/إعدادات/عمليات تبويبات

#include "stage7_window.h"

CefRefPtr<CefLabelButton> ChromeController::MakeIconButton(
    icon::Kind ic, int id, const std::string& name, cef_color_t fg, int width,
    int height, int icon_size, const std::string& text) {
  auto btn = CefLabelButton::CreateLabelButton(host_, text);
  btn->SetID(id);
  btn->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  btn->SetBackgroundColor(color::kBg);
  btn->SetEnabledTextColors(fg);
  btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, color::kDisabled);
  btn->SetMinimumSize(CefSize(width, height));
  btn->SetMaximumSize(CefSize(width, height));
  btn->SetFontList("sans-serif, 13px");
  btn->SetAccessibleName(name);
  auto img = icon::Make(ic, icon_size, fg);
  btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
  btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
  btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
  btn->SetImage(CEF_BUTTON_STATE_DISABLED,
                icon::Make(ic, icon_size, color::kDisabled));
  return btn;
}
CefRefPtr<CefLabelButton> ChromeController::MakeChromeIconButton(
    icon::Kind ic, int id, const std::string& name, cef_color_t fg, int width,
    int height, int glyph, cef_color_t bg, cef_color_t hover_fill,
    cef_color_t outline, cef_color_t grad_bottom) {
  auto btn = CefLabelButton::CreateLabelButton(host_, "");
  btn->SetID(id);
  btn->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  btn->SetBackgroundColor(bg);
  int iw = width;
  int ih = height;
  btn->SetEnabledTextColors(fg);
  btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, color::kCreamDisabled);
  btn->SetMinimumSize(CefSize(width, height));
  btn->SetMaximumSize(CefSize(width, height));
  btn->SetAccessibleName(name);
  btn->SetImage(CEF_BUTTON_STATE_NORMAL,
                icon::MakeRect(ic, iw, ih, glyph, fg, bg, 0, outline, grad_bottom));
  btn->SetImage(CEF_BUTTON_STATE_HOVERED,
                icon::MakeRect(ic, iw, ih, glyph, fg, bg, hover_fill,
                               outline, grad_bottom));
  btn->SetImage(CEF_BUTTON_STATE_PRESSED,
                icon::MakeRect(ic, iw, ih, glyph, fg, bg, hover_fill,
                               outline, grad_bottom));
  btn->SetImage(CEF_BUTTON_STATE_DISABLED,
                icon::MakeRect(ic, iw, ih, glyph, color::kCreamDisabled, bg,
                               0, outline, grad_bottom));
  return btn;
}
size_t TabController::PinnedCount() const {
  size_t n = 0;
  while (n < tabs_.size() && tabs_[n].pinned) ++n;
  return n;
}

// حبة تبويب كما Brave: لوحة عائمة (نشط أبيض بهويتنا ونص أسود،
// غير نشط سطح داكن ونص ثانوي)، أيقونة موقع 16، عنوان، إغلاق.
// المثبت أيقونة فقط بعرض 40 ودبوس بدل الإغلاق.
CefRefPtr<CefPanel> TabStripController::MakeTabPill(size_t index, int width,
                                             bool vertical) {
  bool active = index == host_->tabs().active_;
  Tab& tab = host_->tabs().tabs_[index];
  // TEAM18: تبويب الصورة 36 بهامش علوي 5 في شريط 41
  // ويندمج النشط في التولبار؛ العمودي يبقى 32 Brave.
  int pill_h = vertical ? 32 : layout::kTabHeight;
  // TEAM21 (Sol): تبويب أفقي بعرض كافٍ يُبنى أفقيًا
  // جناحين 20x36 + وسط، ويلتصق قاعه بالتولبار
  // (هامش علوي 5 داخل لوحة بارتفاع الشريط 41) بدل
  // شرائط رأسية 6+24+6 كانت تترك شق شريط أسفله
  // (مقاس بلقطة قبل: قاع النشط عند y=36 لا 41).
  // العمودي والمثبت/الضيق (<80) يبقيان البنية القديمة.
  const bool soft_wings = !vertical && width >= 80;
  // TEAM28: صف المحتوى ولونه من نظام التصميم
  // الواحد؛ لون الصف هو ActiveTabColor عند ارتفاعه
  // نفسه الذي تأخذ منه الجناحان والوسط والفواصل،
  // فسطح النشط واحد متصل بلا فواصل ولا مربع.
  namespace design = onyx::soft_chrome;
  const int row_h = vertical ? 24 : design::kTabRowHeight;
  const int row_y = vertical ? 0 : (design::kTabHeight - row_h) / 2;
  const int center_w =
      soft_wings ? width - 2 * design::kTabWingWidth : width;
  const int pill_total_h =
      soft_wings ? layout::kTabStripHeight : pill_h;
  // أسلوب Rust للسلوك (فاصل/حد عمودي)؛ ألوان
  // الكروم الأفقي من نظام التصميم وحده.
  unsigned char pill_rgb[10] = {255, 255, 255, 0, 0, 0, 0, 0, 0, 0};
  int pill_radius = onyx_tab_pill_style2(active ? 1 : 0, 0, pill_rgb);
  (void)pill_radius;
  cef_color_t pill_bg = soft_wings
      ? color::kStrip
      : CefColorSetARGB(255, pill_rgb[0], pill_rgb[1], pill_rgb[2]);
  cef_color_t pill_fg = soft_wings
      ? color::FromRgb(active ? design::kTabTextActive
                              : design::kTabTextInactive)
      : CefColorSetARGB(255, pill_rgb[3], pill_rgb[4], pill_rgb[5]);
  cef_color_t pill_border =
      active ? CefColorSetARGB(255, pill_rgb[6], pill_rgb[7], pill_rgb[8])
             : pill_bg;
  const bool next_to_active =
      (index + 1 == host_->tabs().active_) || (index > 0 && index - 1 == host_->tabs().active_);
  cef_color_t pill_sep = (!active && pill_rgb[9] && !next_to_active)
                             ? color::FromRgb(design::kSeparator)
                             : pill_bg;
  const cef_color_t row_bg =
      (active && soft_wings)
          ? color::FromRgb(design::ActiveTabColor(row_y))
          : pill_bg;
  const cef_color_t row_grad =
      (active && soft_wings)
          ? color::FromRgb(design::ActiveTabColor(row_y + row_h))
          : 0;
  auto pill = CefPanel::CreatePanel(new SizedPanelDelegate(
      width, pill_total_h, pill_bg));
  pill->SetBackgroundColor(pill_bg);
  CefBoxLayoutSettings vs;
  vs.horizontal = false;
  vs.inside_border_horizontal_spacing = 0;
  vs.inside_border_vertical_spacing = 0;
  vs.between_child_spacing = 0;
  pill->SetToBoxLayout(vs);
  auto row = CefPanel::CreatePanel(new SizedPanelDelegate(
      center_w, row_h, row_bg));
  row->SetBackgroundColor(row_bg);
  CefBoxLayoutSettings ps;
  ps.horizontal = true;
  // TEAM12: بلا حشو/تباعد layout حتى يلتصق حد الحبة
  // بالحافة؛ المسافات الداخلية فواصل صريحة أدناه.
  ps.inside_border_horizontal_spacing = 0;
  ps.between_child_spacing = 0;
  auto layout_ptr = row->SetToBoxLayout(ps);
  // CLOSE-02: أزرار نص CEF Views ترسم بيضاء مهما ضُبطت
  // خلفيتها/ثيمها (ثلاث محاولات بلقطات)؛ النص أسود/
  // داكن عليها بتباين مقاس بدل أبيض باهت على أبيض.
  // الشريط الفاتح ضد شريط الأدوات الداكن فرق بصري
  // جزئي معلن حتى Chromium Views/WebView2.
  cef_color_t fg = pill_fg;
  if (tab.suspended && !active)
    fg = CefColorSetARGB(255, 110, 110, 110);

  // أيقونة الموقع: favicon حقيقي إن وصل، وإلا بلاطة حرف
  // أو أيقونة صفحة داخلية.
  auto fav = CefLabelButton::CreateLabelButton(host_, "");
  fav->SetID(kBtnTabBase + static_cast<int>(index));
  fav->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  fav->SetBackgroundColor(row_bg);
  fav->SetMinimumSize(CefSize(vertical ? 20 : 40, row_h));
  fav->SetMaximumSize(CefSize(vertical ? 20 : 40, row_h));
  fav->SetAccessibleName((host_->chrome().Rtl() ? "أيقونة تبويب: " : "Tab icon: ") +
                         tab.title);
  CefRefPtr<CefImage> fav_img = tab.favicon_image;
  std::string host = onyx::HostOf(tab.url);
  if (!fav_img && tab.url.rfind("onyx://", 0) == 0) {
    icon::Kind ic = icon::kGlobe;
    if (tab.url.find("settings") != std::string::npos) ic = icon::kSettings;
    // TEAM17: تبويب جديد معيّن ONYX كما الهدف، لا «+»
    // يبدو زرًا داخل كل تبويب (PAR1-19).
    else if (tab.url.find("newtab") != std::string::npos) ic = icon::kOnyx;
    else if (tab.url.find("history") != std::string::npos) ic = icon::kHistory;
    else if (tab.url.find("bookmarks") != std::string::npos) ic = icon::kBookmark;
    else if (tab.url.find("downloads") != std::string::npos) ic = icon::kDownload;
    else if (tab.url.find("wallet") != std::string::npos) ic = icon::kWallet;
    else if (tab.url.find("leo") != std::string::npos) ic = icon::kLeo;
    else if (tab.url.find("news") != std::string::npos) ic = icon::kNews;
    else if (tab.url.find("playlist") != std::string::npos) ic = icon::kPlaylist;
    // TEAM20: معيّن النشط كريمي وغير النشط ذهبي كما
    // المعتمدة (أيقونة النشط فيها فاتحة).
    fav_img = icon::Make(
        ic, layout::kTabIcon,
        ic == icon::kOnyx ? (active ? color::kCream : color::kAccent) : fg);
  } else if (!fav_img && !host.empty() &&
             ((host[0] >= 'a' && host[0] <= 'z') ||
              (host[0] >= 'A' && host[0] <= 'Z') ||
              (host[0] >= '0' && host[0] <= '9'))) {
    std::string h = host.rfind("www.", 0) == 0 ? host.substr(4) : host;
    fav_img = icon::SiteTile(h.empty() ? '?' : h[0], layout::kTabIcon, active);
  } else if (!fav_img) {
    fav_img = icon::Make(icon::kGlobe, layout::kTabIcon, fg);
  }
  // TEAM20: خلفية زر الأيقونة مرسومة في صورته كاملة
  // الحجم فلا مستطيل ثيم حولها؛ hover الحبة يبدّلها.
  const cef_color_t hover_bg = active ? row_bg : color::kStripHover;
  auto fav_normal = icon::CompositeOnBg(fav_img, vertical ? 20 : 40, row_h, row_bg, 0, row_grad);
  auto fav_hover = icon::CompositeOnBg(fav_img, vertical ? 20 : 40, row_h, hover_bg);
  fav->SetImage(CEF_BUTTON_STATE_NORMAL, fav_normal);
  fav->SetImage(CEF_BUTTON_STATE_HOVERED, fav_hover);
  fav->SetImage(CEF_BUTTON_STATE_PRESSED, fav_hover);
  if (!active) pill_btn_images_[index].push_back({fav, fav_normal, fav_hover});

  std::string title = tab.title;
  if (title == "New Tab" && host_->chrome().Rtl()) title = "تبويب جديد";
  if (tab.audible && !tab.muted) title += " ♪";
  // CLOSE-02: شفاف يرسم أبيض في CEF Views؛ خلفية داكنة
  // معتمة متسقة مع الشريط ونص فاتح عالي التباين.
  // TEAM20 mix: زر العنوان بعرض نصه فقط (خلفية الثيم
  // الوسيطة حول النص وحده) وفاصل مرن بلون الحبة يملأ
  // الباقي، فلا مستطيل بعرض التبويب ولا نص مختفٍ خلف
  // صورة (مقاس: النص+صورة كاملة = لا نص بأي محاذاة).
  int title_w = 24;
  for (size_t i = 0; i < title.size();) {
    unsigned char c = static_cast<unsigned char>(title[i]);
    title_w += c < 0x80 ? (vertical ? 7 : 12) : (vertical ? 9 : 16);
    i += c < 0x80 ? 1 : (c >= 0xf0 ? 4 : (c >= 0xe0 ? 3 : 2));
  }
  title_w = std::clamp(title_w, 56, std::max(56, center_w - 92));
  // TEAM22: العنوان صورة نص مشكّلة بخلفية السطح نفسه؛
  // زر النص كان مستطيل الثيم الوسيط الأكبر عيبًا.
  auto btn = host_->chrome().MakeButton("", kBtnTabBase + static_cast<int>(index),
                        title_w, row_bg, fg);
  {
    auto title_normal = icon::MakeTextImage(
        title, title_w, row_h, fg, row_bg, host_->chrome().Rtl(),
        vertical ? 13 : design::kTabTitlePx,
        -1, 0, 0, 0, 0, false, row_grad);
    auto title_hover = icon::MakeTextImage(
        title, title_w, row_h, fg, active ? row_bg : hover_bg, host_->chrome().Rtl(),
        vertical ? 13 : design::kTabTitlePx);
    btn->SetImage(CEF_BUTTON_STATE_NORMAL, title_normal);
    btn->SetImage(CEF_BUTTON_STATE_HOVERED, title_hover);
    btn->SetImage(CEF_BUTTON_STATE_PRESSED, title_hover);
    if (!active)
      pill_btn_images_[index].push_back({btn, title_normal, title_hover});
  }
  btn->SetMinimumSize(CefSize(title_w, row_h));
  btn->SetMaximumSize(CefSize(title_w, row_h));
  btn->SetHorizontalAlignment(host_->chrome().Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                    : CEF_HORIZONTAL_ALIGNMENT_LEFT);
  btn->SetAccessibleName(
      tab.suspended
          ? (host_->chrome().Rtl() ? "تبويب معلَّق (إغلاق عرض بلا وعد تحرير ذاكرة)، فعّله للاستئناف: " + tab.title
                   : "Suspended tab (view closed, no memory-freeing promise), activate to resume: " + tab.title)
          : tab.title);
  host_->tabs().tabs_[index].button = btn;

  CefRefPtr<CefLabelButton> close;
  {
    // TEAM20: إغلاق بصورة كاملة الخلفية ودائرة hover
    // مدوّرة حول × كما Chrome، لا مستطيل ثيم.
    icon::Kind close_ic = (tab.pinned && !vertical) ? icon::kPin : icon::kClose;
    int close_id = (tab.pinned && !vertical)
                       ? kBtnTabBase + static_cast<int>(index)
                       : kBtnTabCloseBase + static_cast<int>(index);
    int close_w = vertical ? 22 : 42;
    const char* close_name =
        (tab.pinned && !vertical)
            ? (host_->chrome().Rtl() ? "تبويب مثبت" : "Pinned tab")
            : (host_->chrome().Rtl() ? "إغلاق التبويب" : "Close tab");
    close = host_->chrome().MakeChromeIconButton(close_ic, close_id, close_name, fg, close_w,
                                 row_h, vertical ? 14 : 22, row_bg,
                                 color::kChromeHover, 0, row_grad);
    if (!active) {
      auto close_normal = icon::MakeRect(close_ic, close_w, row_h,
                                         vertical ? 14 : 22, fg, row_bg);
      auto close_hover = icon::MakeRect(close_ic, close_w, row_h,
                                        vertical ? 14 : 22, fg, hover_bg,
                                        color::kChromeHover);
      pill_btn_images_[index].push_back({close, close_normal, close_hover});
    }
  }
  host_->tabs().tabs_[index].close_button = close;

  // لوحة تدرج واحدة لكل فراغات الصف: خطوات 1px من
  // ActiveTabColor عند ارتفاع الصف نفسه، فلا لون
  // وسيط ولا حلقة ناقصة تترك قطعة مربعة.
  auto grad_panel = [&](int w) {
    auto sp = CefPanel::CreatePanel(
        new SizedPanelDelegate(w, row_h, row_bg));
    sp->SetBackgroundColor(row_bg);
    if (row_grad) {
      CefBoxLayoutSettings svs;
      svs.horizontal = false;
      svs.inside_border_vertical_spacing = 0;
      svs.between_child_spacing = 0;
      sp->SetToBoxLayout(svs);
      for (int i = 0; i < row_h; ++i) {
        cef_color_t cc = color::FromRgb(
            design::ActiveTabColor(row_y + i + 0.5));
        auto pc = CefPanel::CreatePanel(
            new SizedPanelDelegate(w, 1, cc));
        pc->SetBackgroundColor(cc);
        pill_bgs_.push_back({pc, cc});
        sp->AddChildView(pc);
      }
    }
    pill_bgs_.push_back({sp, row_bg});
    pill_hover_panels_[index].push_back(sp);
    return sp;
  };
  auto flex_spacer = grad_panel(0);
  auto flex_spacer2 = grad_panel(0);
  std::vector<CefRefPtr<CefView>> parts;
  if (vertical && vertical_collapsed_) {
    parts = {fav};
  } else if (tab.pinned && !vertical) {
    parts = {fav, close};
  } else if (active && soft_wings) {
    // المرجع بلا × في النشط: فراغ بعرضها يحفظ
    // الهندسة، والإغلاق بالسياق/الوسط/المفاتيح.
    parts = {fav, flex_spacer2, btn, flex_spacer, grad_panel(42)};
  } else {
    parts = {fav, flex_spacer2, btn, flex_spacer, close};
  }
  auto spacer = [&](int w) {
    return CefRefPtr<CefView>(grad_panel(w));
  };
  std::vector<CefRefPtr<CefView>> spaced;
  spaced.push_back(spacer(tab.pinned && !vertical ? 6 : 12));
  for (size_t i = 0; i < parts.size(); ++i) {
    if (i) spaced.push_back(spacer(6));
    spaced.push_back(parts[i]);
  }
  spaced.push_back(spacer(6));
  parts = spaced;
  if (host_->chrome().Rtl()) std::reverse(parts.begin(), parts.end());
  // جانبا الحد الكامل: بداية ذهبية للنشط، ونهاية
  // ذهبية/فاصل لغيره (في RTL تنعكس الجهتان بصريًا).
  // TEAM20 mix: حد النشط الناعم أفتح درجة (تحديد حبة
  // Brave) وقاعه يذوب في التولبار (تلامس الصورة).
  // TEAM21 (Sol): مع الجناحين يُزال الحد الجانبي
  // #55482c نهائيًا؛ الاتصال بالسطح لا التحديد،
  // والجناح نفسه يرسم القوس والـflare.
  const cef_color_t active_edge =
      (active && soft_wings) ? row_bg
      : active               ? color::kChromeHover
                             : pill_border;
  CefRefPtr<CefPanel> side_start, side_end;
  if (active && soft_wings) {
    side_start = grad_panel(1);
    side_end = grad_panel(1);
  } else {
    side_start = CefPanel::CreatePanel(
        new SizedPanelDelegate(1, row_h, active_edge));
    side_start->SetBackgroundColor(active_edge);
    side_end = CefPanel::CreatePanel(new SizedPanelDelegate(
        1, row_h, active ? active_edge : row_bg));
    side_end->SetBackgroundColor(active ? active_edge : row_bg);
  }
  if (!active) {
    // TEAM20: فاصل المعتمدة قصير متمركز (~18 من 24)
    // لا خط بكامل ارتفاع الصف.
    CefBoxLayoutSettings sep_vs;
    sep_vs.horizontal = false;
    sep_vs.inside_border_horizontal_spacing = 0;
    sep_vs.inside_border_vertical_spacing = 0;
    sep_vs.between_child_spacing = 0;
    side_end->SetToBoxLayout(sep_vs);
    auto sep_piece = [&](int h, cef_color_t c, bool hover_track) {
      auto piece = CefPanel::CreatePanel(new SizedPanelDelegate(1, h, c));
      piece->SetBackgroundColor(c);
      pill_bgs_.push_back({piece, c});
      if (hover_track) pill_hover_panels_[index].push_back(piece);
      side_end->AddChildView(piece);
    };
    sep_piece((row_h - 27) / 2, row_bg, true);
    sep_piece(27, pill_sep, false);
    sep_piece(row_h - 27 - (row_h - 27) / 2, row_bg, true);
  }
  row->AddChildView(side_start);
  for (auto& v : parts) row->AddChildView(v);
  row->AddChildView(side_end);
  pill_bgs_.push_back({side_start, active_edge});
  pill_bgs_.push_back({side_end, active ? active_edge : pill_bg});
  if ((!tab.pinned || vertical) && !(vertical && vertical_collapsed_)) {
    layout_ptr->SetFlexForView(flex_spacer, 1);
    layout_ptr->SetFlexForView(flex_spacer2, 1);
  }
  // TEAM18: شريطا حد بزوايا قوس AA نصف قطرها 12 كما
  // الصورة؛ البنية 6 + صف 24 + 6 = 36 (عمودي 4+24+4).
  // خارج القوس لون الشريط، والنشط بلا إطار مرئي لأن
  // حدّه لون التولبار المندمج فيه.
  const int band_h = (pill_h - row_h) / 2;
  auto band = [&](bool top) {
    auto b = CefPanel::CreatePanel(
        new SizedPanelDelegate(width, band_h, pill_bg));
    b->SetBackgroundColor(pill_bg);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.between_child_spacing = 0;
    auto bl = b->SetToBoxLayout(hs);
    // TEAM14: زاوية مدوّرة بقوس AA (icon::PillCorner)
    // بدل الشطف؛ زر بمعرف التبويب نفسه فالنقر عليها
    // يفعّل التبويب وhoverها يلوّن الحبة كلها.
    auto corner = [&](bool left) {
      auto c = CefLabelButton::CreateLabelButton(host_, "");
      c->SetID(kBtnTabBase + static_cast<int>(index));
      c->SetBackgroundColor(color::kStrip);
      c->SetMinimumSize(CefSize(layout::kMirrorTabRadius, band_h));
      c->SetMaximumSize(CefSize(layout::kMirrorTabRadius, band_h));
      // TEAM20: قاع النشط يندمج في التولبار بلا شق
      // مدوّر (في المعتمدة جوانبه تتسع نحو التولبار)؛
      // القوس العلوي وحده مدوّر.
      auto img = (!top && active && !vertical)
                     ? icon::Rect(layout::kMirrorTabRadius, band_h, pill_bg)
                     : icon::PillCornerR(left, top, layout::kMirrorTabRadius,
                                         band_h, row_h, pill_bg, pill_border,
                                         color::kStrip);
      c->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      c->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      c->SetImage(CEF_BUTTON_STATE_PRESSED, img);
      c->SetAccessibleName(tab.title);
      pill_corner_btns_[index].push_back({c, left, top});
      return CefRefPtr<CefView>(c);
    };
    auto line = CefPanel::CreatePanel(new SizedPanelDelegate(
        std::max(1, width - 2 * layout::kMirrorTabRadius), band_h, pill_bg));
    line->SetBackgroundColor(pill_bg);
    CefBoxLayoutSettings lvs;
    lvs.horizontal = false;
    line->SetToBoxLayout(lvs);
    auto edge = CefPanel::CreatePanel(new SizedPanelDelegate(
        std::max(1, width - 2 * layout::kMirrorTabRadius), 1, pill_border));
    edge->SetBackgroundColor(pill_border);
    auto fill = CefPanel::CreatePanel(new SizedPanelDelegate(
        std::max(1, width - 2 * layout::kMirrorTabRadius), band_h - 1,
        pill_bg));
    fill->SetBackgroundColor(pill_bg);
    if (top) {
      line->AddChildView(edge);
      line->AddChildView(fill);
    } else {
      line->AddChildView(fill);
      line->AddChildView(edge);
    }
    pill_bgs_.push_back({b, pill_bg});
    pill_bgs_.push_back({line, pill_bg});
    pill_bgs_.push_back({edge, pill_border});
    pill_bgs_.push_back({fill, pill_bg});
    pill_hover_panels_[index].push_back(b);
    pill_hover_panels_[index].push_back(line);
    pill_hover_panels_[index].push_back(fill);
    b->AddChildView(corner(true));
    b->AddChildView(line);
    b->AddChildView(corner(false));
    if (bl) bl->SetFlexForView(line, 1);
    return b;
  };
  if (soft_wings) {
    // [هامش علوي][جناح | وسط | جناح] بقاع ملتصق
    // بالتولبار؛ الوسط تدرج الدالة الواحدة نفسه.
    namespace soft = onyx::soft_chrome;
    auto top_spacer = CefPanel::CreatePanel(new SizedPanelDelegate(
        width, layout::kTabStripHeight - layout::kTabHeight,
        color::kStrip));
    top_spacer->SetBackgroundColor(color::kStrip);
    pill_bgs_.push_back({top_spacer, color::kStrip});
    auto body = CefPanel::CreatePanel(
        new SizedPanelDelegate(width, layout::kTabHeight, row_bg));
    body->SetBackgroundColor(row_bg);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.inside_border_vertical_spacing = 0;
    hs.between_child_spacing = 0;
    auto body_layout = body->SetToBoxLayout(hs);
    auto wing = [&](int x_offset) {
      auto columns = soft::TileColumns(
          soft::kTabWingWidth, soft::kTabHeight,
          [&](double x, double y) {
            return std::pair{
                soft::TabColor(x + x_offset, y, width, active, false),
                soft::TabColor(x + x_offset, y, width, active, true)};
          });
      SoftTile tile = MakeSoftTile(columns, soft::kTabHeight);
      for (auto& seg : tile.segments) {
        pill_bgs_.push_back({std::get<0>(seg), std::get<1>(seg)});
        pill_wing_segments_[index].push_back(seg);
      }
      return tile.panel;
    };
    auto center = CefPanel::CreatePanel(
        new SizedPanelDelegate(center_w, layout::kTabHeight, row_bg));
    center->SetBackgroundColor(row_bg);
    CefBoxLayoutSettings cvs;
    cvs.horizontal = false;
    cvs.inside_border_horizontal_spacing = 0;
    cvs.inside_border_vertical_spacing = 0;
    cvs.between_child_spacing = 0;
    center->SetToBoxLayout(cvs);
    auto grad_band = [&](int y0, int h) {
      for (int i = 0; i < h; ++i) {
        cef_color_t cc = active
            ? color::FromRgb(design::ActiveTabColor(y0 + i + 0.5))
            : color::kStrip;
        auto pc = CefPanel::CreatePanel(
            new SizedPanelDelegate(center_w, 1, cc));
        pc->SetBackgroundColor(cc);
        pill_bgs_.push_back({pc, cc});
        center->AddChildView(pc);
      }
    };
    const int band = row_y;
    grad_band(0, band);
    center->AddChildView(row);
    grad_band(band + row_h, layout::kTabHeight - band - row_h);
    pill_bgs_.push_back({body, row_bg});
    pill_bgs_.push_back({center, row_bg});
    pill_hover_panels_[index].push_back(body);
    pill_hover_panels_[index].push_back(center);
    body->AddChildView(wing(0));
    body->AddChildView(center);
    body->AddChildView(wing(width - soft::kTabWingWidth));
    if (body_layout) body_layout->SetFlexForView(center, 1);
    pill->AddChildView(top_spacer);
    pill->AddChildView(body);
  } else {
    pill->AddChildView(band(true));
    pill->AddChildView(row);
    pill->AddChildView(band(false));
  }
  host_->tabs().tab_pills_.push_back({index, pill});
  pill_bgs_.push_back({pill, pill_bg});
  pill_bgs_.push_back({row, row_bg});
  // TEAM13: أجزاء hover الحبة كلها مسجلة بفهرسها.
  pill_hover_panels_[index].push_back(pill);
  pill_hover_panels_[index].push_back(row);
  pill_hover_btns_[index] = {fav, btn, close};
  (void)pill_radius;
  {
    static bool pill_logged = false;
    if (!pill_logged) {
      pill_logged = true;
      Log("TAB_PILL",
          "team28=1 wings=32x72 flare=14 radius=18 "
          "active_close=hidden surface=one-gradient");
    }
  }
  return pill;
}
void TabStripController::RebuildBookmarksBar() {
  if (!bookmarks_bar_) return;
  // بصمة محتوى لا عدد فقط: تحرير عنوان بنفس العدد يظهر.
  // WAVE13-UI: الاتجاه في البصمة فتبديل اللغة حيًا
  // يعيد ترتيب الشريط وزر Apps لبداية الاتجاه الجديد.
  size_t sig = g_profile.shortcuts.size() +
               (host_->chrome().Rtl() ? 1000003 : 0);
  for (auto& sc : g_profile.shortcuts) {
    for (char c : sc.first + sc.second)
      sig = sig * 131 + static_cast<unsigned char>(c);
  }
  if (bookmarks_built_count_ == sig) return;
  bookmarks_built_count_ = sig;
  bookmarks_bar_->RemoveAllChildViews();
  std::vector<CefRefPtr<CefView>> views;
  {
    // WAVE13-UI: زر Apps شبكة 2×2 في بداية الاتجاه
    // قبل الإشارات كما Brave (يمينًا عربيًا بعد العكس
    // أدناه، يسارًا إنجليزيًا)؛ صورة كاملة الخلفية
    // بيضاء كأزرار الإشارات فلا رقاقة ثيم.
    auto apps = host_->chrome().MakeIconButton(
        icon::kApps, kBtnApps,
        host_->chrome().Rtl() ? "التطبيقات" : "Apps",
        AppearanceColor(AppearancePalette().sidebar_icon), 32, 32, 18);
    const cef_color_t hover = CefColorSetARGB(255, 0xf1, 0xf3, 0xf4);
    auto img = icon::MakeRect(icon::kApps, 32, 32, 18,
                              AppearanceColor(AppearancePalette().sidebar_icon),
                              AppearanceColor(AppearancePalette().bookmarks_bg));
    auto img_hover = icon::MakeRect(icon::kApps, 32, 32, 18,
                                    AppearanceColor(AppearancePalette().sidebar_icon), hover);
    apps->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    apps->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    apps->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
    apps->SetBackgroundColor(AppearanceColor(AppearancePalette().bookmarks_bg));
    views.push_back(apps);
  }
  for (size_t i = 0; i < g_profile.shortcuts.size() && i < 12; ++i) {
    // TEAM11: عرض على قدر العنوان لا 110 ثابتة تترك
    // فجوات/تزحم، وبلاطة حرف الموقع بدل أيقونة كرة
    // عامة (Brave: favicon+عنوان؛ الحرف بديل معلن).
    int w = std::clamp(
        52 + 8 * static_cast<int>(g_profile.shortcuts[i].first.size()),
        72, 170);
    // WAVE12-CHROME: صورة نص كاملة الخلفية بيضاء؛ زر
    // CEF النصي كان يرسم رقاقة ثيم بنية فوق الخلفية.
    auto b = host_->chrome().MakeIconButton(icon::kGlobe,
                            kBtnBookmarkBase + static_cast<int>(i),
                            g_profile.shortcuts[i].first,
                            AppearanceColor(AppearancePalette().bookmarks_text), w, 32, 16);
    const cef_color_t hover = CefColorSetARGB(255, 0xf1, 0xf3, 0xf4);
    auto img = icon::MakeTextImage(
        g_profile.shortcuts[i].first, w, 32, AppearanceColor(AppearancePalette().bookmarks_text),
        AppearanceColor(AppearancePalette().bookmarks_bg), host_->chrome().Rtl(), 13, icon::kGlobe,
        AppearanceColor(AppearancePalette().sidebar_icon));
    auto img_hover = icon::MakeTextImage(
        g_profile.shortcuts[i].first, w, 32, AppearanceColor(AppearancePalette().bookmarks_text), hover,
        host_->chrome().Rtl(), 13, icon::kGlobe, AppearanceColor(AppearancePalette().sidebar_icon));
    b->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    b->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    b->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
    b->SetBackgroundColor(AppearanceColor(AppearancePalette().bookmarks_bg));
    b->SetHorizontalAlignment(host_->chrome().Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                    : CEF_HORIZONTAL_ALIGNMENT_LEFT);
    views.push_back(b);
  }
  // TEAM11: فاصل مرن في نهاية الاتجاه فيبدأ الشريط من
  // بداية الاتجاه (يمينًا في RTL) لا ملتصقًا باليسار.
  auto spacer = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, AppearanceColor(AppearancePalette().bookmarks_bg)));
  spacer->SetBackgroundColor(AppearanceColor(AppearancePalette().bookmarks_bg));
  views.push_back(spacer);
  if (host_->chrome().Rtl()) std::reverse(views.begin(), views.end());
  for (auto& v : views) bookmarks_bar_->AddChildView(v);
  if (auto layout_ptr = bookmarks_bar_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
}

// WAVE13-UI: تبديل اللغة حيًا داخل الجلسة: السكة
// تنتقل لنهاية الاتجاه الجديد (يسارًا عربيًا، يمينًا
// إنجليزيًا) وحدّها لجهة المحتوى، وشريط الإشارات
// وزر Apps يعاد ترتيبهما، والسكة والتبويبات يعاد
// بناؤهما بأسماء اللغة الجديدة — بلا إعادة تشغيل.
// قبلها كان هيكل النافذة يبقى باتجاه لغة الإقلاع
// (لقطة langswitch قبل: سكة يمينًا بعد التبديل لعربي).
void TabStripController::RelayoutDirection() {
  bool rtl = host_->chrome().Rtl();
  if (sidebar_wrap_ && sidebar_rail_ && sidebar_edge_) {
    sidebar_wrap_->RemoveAllChildViews();
    if (rtl) {
      sidebar_wrap_->AddChildView(sidebar_rail_);
      sidebar_wrap_->AddChildView(sidebar_edge_);
    } else {
      sidebar_wrap_->AddChildView(sidebar_edge_);
      sidebar_wrap_->AddChildView(sidebar_rail_);
    }
    if (auto layout_ptr = sidebar_wrap_->GetLayout()) {
      if (auto box = layout_ptr->AsBoxLayout()) {
        box->SetFlexForView(sidebar_rail_, 0);
        box->SetFlexForView(sidebar_edge_, 0);
      }
    }
    sidebar_edge_->SetAccessibleName(rtl ? "الشريط الجانبي" : "Sidebar");
  }
  if (content_row_ && sidebar_wrap_ && host_->content_) {
    content_row_->RemoveAllChildViews();
    // FIX-C: اللوحة ملاصقة للسكة من جهة المحتوى.
    if (rtl) {
      content_row_->AddChildView(sidebar_wrap_);
      if (sidebar_panel_) content_row_->AddChildView(sidebar_panel_);
      content_row_->AddChildView(host_->content_);
    } else {
      content_row_->AddChildView(host_->content_);
      if (sidebar_panel_) content_row_->AddChildView(sidebar_panel_);
      content_row_->AddChildView(sidebar_wrap_);
    }
    if (auto layout_ptr = content_row_->GetLayout()) {
      if (auto box = layout_ptr->AsBoxLayout()) {
        box->SetFlexForView(sidebar_wrap_, 0);
        if (sidebar_panel_) box->SetFlexForView(sidebar_panel_, 0);
        box->SetFlexForView(host_->content_, 1);
      }
    }
  }
  RebuildBookmarksBar();
  RebuildSidebar();
  RebuildTabStrip();
  if (host_->window_) host_->window_->Layout();
  Log("LANGUAGE_RELAYOUT", rtl ? "rtl sidebar=left" : "ltr sidebar=right");
}

// TEAM17: إظهار/إخفاء أزرار التولبار الاختيارية
// ببتات Rust (brave_layout::toolbar_cluster) حتى لا
// يُقصّ العنوان/القائمة في RTL الضيّق؛ الأساسي
// (رجوع/تقدم/تحديث/عنوان/عدّاد/جانبي/قائمة) لا يختفي.
void ChromeController::ApplyToolbarCluster(int window_width) {
  int cluster = onyx_toolbar_cluster(window_width);
  if (cluster == toolbar_cluster_) return;
  toolbar_cluster_ = cluster;
  auto show = [](CefRefPtr<CefLabelButton> btn, int bit, int mask) {
    if (btn) btn->SetVisible((mask & bit) != 0);
  };
  show(vertical_btn_, 1, cluster);
  show(home_btn_, 2, cluster);
  show(wallet_btn_, 4, cluster);
  show(leo_btn_, 8, cluster);
  show(extensions_btn_, 16, cluster);
  show(profile_btn_, 32, cluster);
  Log("TEAM17_TOOLBAR",
      "width=" + std::to_string(window_width) +
          " cluster=" + std::to_string(cluster) +
          " compact=" + (cluster == 0 ? "1" : "0"));
  if (toolbar_) toolbar_->Layout();
}
void TabStripController::RebuildSidebar() {
  if (!sidebar_rail_) return;
  sidebar_rail_->RemoveAllChildViews();
  // WAVE12-CHROME: سكة Brave كما مرجع 1.101.67: بيضاء،
  // أيقونات رمادية، فوق Leo/Talk/Wallet/Bookmarks/
  // Reading list/+، وتحت ترس الإعدادات وحده. موضعها
  // نهاية الاتجاه من هيكل النافذة (stage7_tabs.cc).
  struct Item { icon::Kind ic; int id; const char* ar; const char* en; };
  static const Item kItems[] = {
      {icon::kLeo, kBtnLeo, "مساعد ONYX (واجهة فقط)",
       "ONYX Assistant (interface only)"},
      {icon::kTalk, kBtnSidebarBase + 7, "المكالمات", "Brave Talk"},
      {icon::kWallet, kBtnWallet, "المحفظة", "Wallet"},
      {icon::kBookmark, kBtnSidebarBase + 0, "الإشارات", "Bookmarks"},
      {icon::kReader, kBtnSidebarBase + 5, "قائمة القراءة", "Reading list"},
      {icon::kPlus, kBtnSidebarAdd, "إضافة موقع للشريط الجانبي",
       "Add site to sidebar"},
  };
  const cef_color_t hover = CefColorSetARGB(255, 0xf1, 0xf3, 0xf4);
  auto gap = [&](int h) {
    auto panel = CefPanel::CreatePanel(
        new SizedPanelDelegate(layout::kSidebarWidth, h, AppearanceColor(AppearancePalette().sidebar_bg)));
    panel->SetBackgroundColor(AppearanceColor(AppearancePalette().sidebar_bg));
    sidebar_rail_->AddChildView(panel);
    return panel;
  };
  auto add_item = [&](const Item& item) {
    auto btn = host_->chrome().MakeChromeIconButton(
        item.ic, item.id, host_->chrome().Rtl() ? item.ar : item.en,
        AppearanceColor(AppearancePalette().sidebar_icon), layout::kSidebarButton,
        layout::kSidebarButton, layout::kSidebarIcon, AppearanceColor(AppearancePalette().sidebar_bg),
        hover);
    sidebar_rail_->AddChildView(btn);
  };
  gap(layout::kSidebarGap);
  for (const auto& item : kItems) {
    add_item(item);
    gap(layout::kSidebarGap);
  }
  auto spacer = gap(1);
  if (auto layout_ptr = sidebar_rail_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
  add_item({icon::kGear, kBtnSidebarBase + 6, "الإعدادات", "Settings"});
  gap(layout::kSidebarGap);
  static bool logged = false;
  if (!logged) {
    logged = true;
    Log("WAVE12_CHROME",
        std::string("sidebar=brave side=") +
            (host_->chrome().Rtl() ? "left" : "right") +
            " top=leo,talk,wallet,bookmarks,reading,add"
            " bottom=settings menu=hamburger");
  }
}

// FIX-C: لوحة جانبية كما Brave: Leo/Talk/Wallet تفتح
// لوحة بجوار السكة بعرض نسبي (onyx_sidebar_panel_
// width: ~27% محبوس 300..480، ≈360 عند 1344) لا
// صفحة كاملة ضخمة تهدر النافذة. العنوان + إغلاق في
// رأس 40 كما لوحة Brave، والمحتوى نفس صفحة onyx://
// الداخلية بمحتواها الحقيقي (أفعالها تمر
// HandleInternalUrl بمعرف متصفح اللوحة).
void TabStripController::BuildSidebarPanel() {
  if (sidebar_panel_) return;
  const cef_color_t bg = AppearanceColor(AppearancePalette().sidebar_bg);
  int width = onyx_sidebar_panel_width(g_opt.width);
  sidebar_panel_delegate_ = new SizedPanelDelegate(width, 0, bg);
  sidebar_panel_ = CefPanel::CreatePanel(sidebar_panel_delegate_);
  sidebar_panel_->SetBackgroundColor(bg);
  CefBoxLayoutSettings vs;
  vs.horizontal = false;
  vs.inside_border_horizontal_spacing = 0;
  vs.inside_border_vertical_spacing = 0;
  vs.between_child_spacing = 0;
  // العرض المضمون من تخطيط اللوحة نفسه (درس TEAM17:
  // مفوّض الحجم وحده لا يُحترم مع BoxLayout).
  vs.minimum_cross_axis_size = width;
  vs.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
  sidebar_panel_->SetToBoxLayout(vs);
  auto header = CefPanel::CreatePanel(
      new SizedPanelDelegate(width, layout::kSidebarPanelHeader, bg));
  header->SetBackgroundColor(bg);
  CefBoxLayoutSettings hs;
  hs.horizontal = true;
  hs.inside_border_horizontal_spacing = 8;
  hs.inside_border_vertical_spacing = 4;
  hs.between_child_spacing = 4;
  hs.cross_axis_alignment = CEF_AXIS_ALIGNMENT_CENTER;
  auto header_layout = header->SetToBoxLayout(hs);
  sidebar_panel_title_ = CefLabelButton::CreateLabelButton(host_, "");
  sidebar_panel_title_->SetID(kBtnSidebarPanelClose);
  sidebar_panel_title_->SetInkDropEnabled(false);
  sidebar_panel_title_->SetBackgroundColor(bg);
  sidebar_panel_title_->SetEnabledTextColors(color::kPopupText);
  sidebar_panel_title_->SetFontList("sans-serif, 15px");
  sidebar_panel_title_->SetMinimumSize(
      CefSize(40, layout::kSidebarPanelHeader - 8));
  sidebar_panel_title_->SetHorizontalAlignment(
      host_->chrome().Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                            : CEF_HORIZONTAL_ALIGNMENT_LEFT);
  auto close_btn = host_->chrome().MakeChromeIconButton(
      icon::kClose, kBtnSidebarPanelClose,
      host_->chrome().Rtl() ? "إغلاق اللوحة" : "Close panel",
      AppearanceColor(AppearancePalette().sidebar_icon), 28, 28, 16, bg,
      CefColorSetARGB(255, 0xf1, 0xf3, 0xf4));
  if (host_->chrome().Rtl()) {
    header->AddChildView(close_btn);
    header->AddChildView(sidebar_panel_title_);
  } else {
    header->AddChildView(sidebar_panel_title_);
    header->AddChildView(close_btn);
  }
  if (header_layout) header_layout->SetFlexForView(sidebar_panel_title_, 1);
  sidebar_panel_->AddChildView(header);
  sidebar_panel_->SetVisible(false);
}
void TabStripController::LayoutSidebarPanel() {
  if (!sidebar_panel_ || !sidebar_panel_->IsVisible() || !host_->window_)
    return;
  int window_width = host_->window_->GetBounds().width;
  int width = onyx_sidebar_panel_width(window_width);
  if (sidebar_panel_->GetBounds().width == width) return;
  // FIX-C متجاوب: تكبير/ملء شاشة يعيد نسبة اللوحة
  // فورًا (استطلاع 75ms القائم) لا عرض نافذة صغيرة.
  if (sidebar_panel_delegate_) sidebar_panel_delegate_->SetWidth(width);
  CefBoxLayoutSettings vs;
  vs.horizontal = false;
  vs.minimum_cross_axis_size = width;
  vs.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
  auto box = sidebar_panel_->SetToBoxLayout(vs);
  if (box && sidebar_panel_view_) box->SetFlexForView(sidebar_panel_view_, 1);
  host_->window_->Layout();
  auto after = sidebar_panel_->GetBounds();
  Log("SIDEBAR_PANEL",
      "page=" + sidebar_panel_page_ +
          " window=" + std::to_string(window_width) +
          " width=" + std::to_string(after.width) +
          " x=" + std::to_string(after.x));
}
bool TabStripController::SidebarPanelBrowser(int browser_id) const {
  return browser_id != 0 && browser_id == sidebar_panel_browser_id_;
}
void TabStripController::ShowSidebarPanel(const std::string& page) {
  BuildSidebarPanel();
  if (!sidebar_panel_) return;
  bool same = sidebar_panel_page_ == page && sidebar_panel_view_;
  sidebar_panel_page_ = page;
  std::string url = "onyx://" + page;
  if (sidebar_panel_title_)
    sidebar_panel_title_->SetText(InternalTabTitle(page));
  if (!sidebar_panel_view_) {
    CefBrowserSettings settings;
    settings.background_color =
        AppearanceColor(AppearancePalette().sidebar_bg);
    sidebar_panel_view_ = CefBrowserView::CreateBrowserView(
        host_->client_, host_->tabs().LoadUrlFor(url), settings,
        host_->PrivateExtraInfo(), host_->request_context_, host_);
    sidebar_panel_->AddChildView(sidebar_panel_view_);
    if (auto layout_ptr = sidebar_panel_->GetLayout())
      if (auto box = layout_ptr->AsBoxLayout())
        box->SetFlexForView(sidebar_panel_view_, 1);
    if (sidebar_panel_view_->GetBrowser())
      sidebar_panel_browser_id_ =
          sidebar_panel_view_->GetBrowser()->GetIdentifier();
  } else if (!same) {
    if (auto browser = sidebar_panel_view_->GetBrowser())
      browser->GetMainFrame()->LoadURL(host_->tabs().LoadUrlFor(url));
  }
  sidebar_panel_->SetVisible(true);
  LayoutSidebarPanel();
  if (host_->window_) host_->window_->Layout();
  auto bounds = sidebar_panel_->GetBounds();
  int window_width =
      host_->window_ ? host_->window_->GetBounds().width : g_opt.width;
  Log("SIDEBAR_PANEL",
      "page=" + page + " open=1 window=" + std::to_string(window_width) +
          " width=" + std::to_string(bounds.width) +
          " x=" + std::to_string(bounds.x) +
          " rail=" + std::to_string(layout::kSidebarWidth));
}
void TabStripController::HideSidebarPanel() {
  if (!sidebar_panel_ || !sidebar_panel_->IsVisible()) return;
  sidebar_panel_->SetVisible(false);
  if (host_->window_) host_->window_->Layout();
  Log("SIDEBAR_PANEL", "page=" + sidebar_panel_page_ + " open=0");
}
void TabStripController::ToggleSidebarPanel(const std::string& page) {
  if (sidebar_panel_ && sidebar_panel_->IsVisible() &&
      sidebar_panel_page_ == page)
    HideSidebarPanel();
  else
    ShowSidebarPanel(page);
}

void TabStripController::SetVerticalTabs(bool on, bool persist) {
  vertical_tabs_ = on;
  if (vtab_panel_) vtab_panel_->SetVisible(vertical_tabs_);
  if (tab_strip_) tab_strip_->SetVisible(!vertical_tabs_);
  Log("VERTICAL_TABS", vertical_tabs_ ? "on" : "off");
  if (persist && host_->private_window_)
    HostSurfaceEvent("private-pref",
                     g_profile_dir +
                         "\tbrave.tabs.vertical_tabs_enabled\t" +
                         (on ? "true" : "false"));
  if (persist && !host_->private_window_) {
    g_profile.vertical_tabs = on;
    SaveProfileNow();
  }
  RebuildTabStrip();
  if (host_->window_) host_->window_->Layout();
}
void TabStripController::ToggleVerticalTabs(bool persist) {
  SetVerticalTabs(!vertical_tabs_, persist);
}
void TabStripController::ToggleVerticalCollapsed(bool persist) {
  vertical_collapsed_ = !vertical_collapsed_;
  int width = vertical_collapsed_ ? 56 : layout::kVerticalTabsWidth;
  if (vtab_delegate_) vtab_delegate_->SetWidth(width);
  if (vtab_panel_) vtab_panel_->SetSize(CefSize(width, g_opt.height));
  Log("VERTICAL_COLLAPSED", vertical_collapsed_ ? "on" : "off");
  if (persist && host_->private_window_)
    HostSurfaceEvent("private-pref",
                     g_profile_dir +
                         "\tbrave.tabs.vertical_tabs_collapsed\t" +
                         (vertical_collapsed_ ? "true" : "false"));
  if (persist && !host_->private_window_) {
    g_profile.vertical_collapsed = vertical_collapsed_;
    SaveProfileNow();
  }
  RebuildTabStrip();
  if (host_->window_) host_->window_->Layout();
}
// WAVE15-UI: الوضع الثلاثي فعليًا. on ظاهرة دائمًا، off
// مخفية، autohide مخفية حتى حافة جهتها (PollSidebarAutohide
// من استطلاع المؤشر القائم كل 75ms خاملًا). الظهور/الاختفاء
// بإعادة تدفق صف المحتوى لا تراكب فوقه (حد CEF Views معلن).
void TabStripController::SetSidebarMode(const std::string& mode,
                                        bool persist) {
  sidebar_mode_ =
      (mode == "autohide" || mode == "off") ? mode : "on";
  sidebar_on_ = sidebar_mode_ != "off";
  autohide_visible_ = false;
  autohide_outside_polls_ = 0;
  if (sidebar_wrap_)
    sidebar_wrap_->SetVisible(sidebar_mode_ == "on");
  Log("SIDEBAR_MODE", sidebar_mode_);
  Log("SIDEBAR", sidebar_on_ ? "on" : "off");
  if (host_->private_window_) {
    // قيم Brave: 1 دائمًا، 2 أبدًا، 3 إخفاء تلقائي.
    HostSurfaceEvent(
        "private-pref",
        g_profile_dir + "\tbrave.sidebar.sidebar_show_option\t" +
            (sidebar_mode_ == "on"
                 ? "1"
                 : sidebar_mode_ == "autohide" ? "3" : "2"));
  }
  if (persist && !host_->private_window_) {
    // CUSR-01: حقل بروفايل صريح لا سطر unknown يدهسه
    // دمج القرص في الانتقال الثاني.
    g_profile.sidebar_on = sidebar_on_;
    g_profile.sidebar_mode = sidebar_mode_;
    SaveProfileNow();
  }
  if (host_->window_) host_->window_->Layout();
  if (sidebar_wrap_) {
    auto b = sidebar_wrap_->GetBounds();
    auto pref = sidebar_wrap_->GetPreferredSize();
    Log("TEAM17_SIDEBAR_BOUNDS",
        "x=" + std::to_string(b.x) + " width=" + std::to_string(b.width) +
            " pref=" + std::to_string(pref.width));
  }
}
void TabStripController::PollSidebarAutohide(int pointer_x,
                                             int pointer_y) {
  if (sidebar_mode_ != "autohide" || !sidebar_wrap_ ||
      !host_->window_ || host_->closing_)
    return;
  CefRect wb = host_->window_->GetBoundsInScreen();
  bool rtl = host_->chrome().Rtl();
  // منطقة المحتوى أسفل الكروم العلوي؛ الحافة جهة السكة:
  // يسارًا عربيًا ويمينًا إنجليزيًا (نهاية الاتجاه).
  bool in_content_y = pointer_y >= wb.y + 100 &&
                      pointer_y < wb.y + wb.height;
  bool at_edge = in_content_y &&
                 (rtl ? pointer_x <= wb.x + 5
                      : pointer_x >= wb.x + wb.width - 6);
  if (!autohide_visible_) {
    if (!at_edge) return;
    autohide_visible_ = true;
    autohide_outside_polls_ = 0;
    sidebar_wrap_->SetVisible(true);
    host_->window_->Layout();
    Log("SIDEBAR_AUTOHIDE", "shown edge=" +
                                std::string(rtl ? "left" : "right"));
    return;
  }
  CefRect b = sidebar_wrap_->GetBoundsInScreen();
  bool inside = pointer_x >= b.x - 8 &&
                pointer_x < b.x + b.width + 8 &&
                pointer_y >= b.y - 8 &&
                pointer_y < b.y + b.height + 8;
  if (inside || at_edge) {
    autohide_outside_polls_ = 0;
    return;
  }
  // مهلة قصيرة (~300ms عند استطلاع 75ms) حتى لا تومض
  // عند عبور حدها لحظة.
  if (++autohide_outside_polls_ < 4) return;
  autohide_visible_ = false;
  autohide_outside_polls_ = 0;
  sidebar_wrap_->SetVisible(false);
  host_->window_->Layout();
  Log("SIDEBAR_AUTOHIDE", "hidden");
}
void TabStripController::SetSidebar(bool on, bool persist) {
  // مفتاح ثنائي قديم (إعدادات/اختصار): تشغيله لا يلغي
  // autohide القائم، وإيقافه وضع off صريح.
  if (on && sidebar_mode_ == "autohide") {
    SetSidebarMode("autohide", persist);
    return;
  }
  SetSidebarMode(on ? "on" : "off", persist);
}
void TabStripController::ToggleSidebar(bool persist) {
  SetSidebarMode(sidebar_on_ ? "off" : "on", persist);
}

// إعداد واحد من صفحة الإعدادات/رابط ابتدائي: يطبق فورًا
// على الكروم ويحفظ في البروفايل (خاصة لا تكتب أبدًا؛
// الحارس في المستدعين).
void PageController::ApplySetting(const std::string& key,
                               const std::string& val) {
  bool on = val == "true";
  // CORE-CUSTOMIZE: قيمة منطقية فاسدة تُرفض صراحة؛
  // قبلها كان أي شيء غير "true" يعني إيقافًا صامتًا.
  static const char* kBoolKeys[] = {
      "bookmarks_bar", "bookmarks_bar_always", "show_shields_stats",
      "show_clock", "show_shortcuts", "show_rewards",
      "show_background_image", "show_search_box", "hide_all_widgets",
      "shields_enabled_default", "gpc_enabled", "ask_download_path",
      "vertical_tabs", "vertical_collapsed", "sidebar_on",
      "location_bar_is_wide", "show_home_button",
      "homepage_is_newtabpage"};
  for (auto* k : kBoolKeys) {
    if (key == k && val != "true" && val != "false") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
  }
  // TEAM9: كتابة pref من خاصة تمر بسطح الثبات:
  // الثابت بقائمة الكريت يُكتب في العادية فعلًا،
  // وغيره قيمة جلسة تموت بإغلاق الخاصة.
  if (host_->private_window_) {
    std::string pref = key;
    if (key == "vertical_tabs") pref = "brave.tabs.vertical_tabs_enabled";
    else if (key == "vertical_collapsed")
      pref = "brave.tabs.vertical_tabs_collapsed";
    HostSurfaceEvent("private-pref",
                     g_profile_dir + "\t" + pref + "\t" + val);
  }
  if (key == "bookmarks_bar") g_profile.bookmarks_bar = on;
  else if (key == "bookmarks_bar_always") g_profile.bookmarks_bar_always = on;
  else if (key == "show_shields_stats") g_profile.show_stats = on;
  else if (key == "show_clock") g_profile.show_clock = on;
  else if (key == "show_rewards") g_profile.show_rewards = on;
  else if (key == "show_background_image")
    g_profile.show_background_image = on;
  else if (key == "show_search_box") g_profile.show_search_box = on;
  else if (key == "hide_all_widgets") g_profile.hide_all_widgets = on;
  else if (key == "clock_format") {
    // CUSR-09 مواءمة Brave: HandleSaveNewTabPagePref
    // يقبل أي سلسلة لclockFormat ويحفظها، وبادئة h
    // تُنزع عند القراءة؛ العرض يعامل غير 12/24
    // افتراضيًا. رفضنا السابق كان أشد من الأصل. حد
    // طول/تحكم وحده حماية صيغة ملفنا النصي.
    std::string f = val;
    if (!f.empty() && f[0] == 'h') f = f.substr(1);
    if (f.size() > 16 ||
        f.find_first_of("\t\n\r") != std::string::npos) {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.clock_format = f;
  } else if (key == "background_color") {
    if (!onyx::IsValidBackgroundColor(val)) {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.background_color = val;
    // نوع Brave الثلاثي: لون مختار=color، وعينة
    // الصورة الفارغة=brave (المخصصة تبقى مخزنة).
    g_profile.background_type = val.empty() ? "brave" : "color";
  } else if (key == "location_bar_is_wide") {
    // MTRR-03: قيمة فاسدة مرفوضة أعلاه بقائمة
    // kBoolKeys؛ الحفظ أسفل (خاصة لا تكتب) ودفع
    // الحالة للكروم يزيل/يعيد سقف 1080 فورًا.
    g_profile.location_bar_is_wide = on;
  } else if (key == "show_shortcuts") g_profile.show_shortcuts = on;
  else if (key == "show_home_button") {
    g_profile.show_home_button = on;
    if (!host_->private_window_) SaveProfileNow();
    Log("SETTING_SET", key + "=" + val);
    host_->chrome().RefreshChrome();
    if (host_->window_) host_->window_->Layout();
    return;
  } else if (key == "homepage_is_newtabpage")
    g_profile.homepage_is_newtabpage = on;
  else if (key == "homepage_url") {
    // فارغ = مسح الرئيسة (رجوع للوحة/NTP)؛ غيره يطبَّع
    // أو يُرفض صراحة والبروفايل لا يتغير.
    std::string u = val.empty() ? "" : onyx::NormalizeHomepageUrl(val);
    if (!val.empty() && u.empty()) {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.homepage_url = u;
    if (!u.empty()) g_profile.homepage_is_newtabpage = false;
    if (!host_->private_window_) SaveProfileNow();
    Log("SETTING_SET", key + "=" + onyx::HostOf(u));
    host_->chrome().RefreshChrome();
    return;
  }
  else if (key == "shortcuts_mode") {
    // CORE-NTP-FRECENCY: وضعا Brave فقط؛ الفاسد مرفوض
    // صراحة والبروفايل لا يتغير.
    if (val != "favorites" && val != "frecency") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.shortcuts_mode = val;
  }
  else if (key == "shields_enabled_default") g_profile.shields_default = on;
  else if (key == "gpc_enabled") g_profile.gpc = on;
  else if (key == "ask_download_path") g_profile.ask_download_path = on;
  else if (key == "pdf_open_behavior") {
    if (host_->private_window_ || (val != "open" && val != "download")) {
      Log("PDF_SETTING_REJECTED", host_->private_window_ ? "private" : val);
      return;
    }
    std::string line = "onyx.gates.pdf_open_behavior=" + val;
    bool replaced = false;
    for (auto& u : g_profile.unknown_lines)
      if (u.rfind("onyx.gates.pdf_open_behavior=", 0) == 0) {
        u = line;
        replaced = true;
      }
    if (!replaced) g_profile.unknown_lines.push_back(line);
    SaveProfileNow();
    ApplyPdfPreference(CefRequestContext::GetGlobalContext(),
                       g_profile_dir, "settings");
    Log("SETTING_SET", key + "=" + val);
    host_->chrome().RefreshChrome();
    return;
  }
  else if (key == "appearance_mode" || key == "theme") {
    // Fix D: وضع موحد system/light/dark؛ theme القديم
    // (onyx/classic) يهاجر إليه فلا يبقى مساران.
    std::string mode = val;
    if (key == "theme" && val == "onyx") mode = "dark";
    else if (key == "theme" && val == "classic") mode = "light";
    if (mode == "system" || mode == "light" || mode == "dark") {
      g_profile.appearance_mode = mode;
      g_profile.unknown_lines.erase(
          std::remove_if(g_profile.unknown_lines.begin(),
                         g_profile.unknown_lines.end(),
                         [](const std::string& u) {
                           return u.rfind("theme=", 0) == 0;
                         }),
          g_profile.unknown_lines.end());
      if (!host_->private_window_) SaveProfileNow();
      // تطبيق حي: CEF scheme للويب، ثيم النافذة/
      // المنبثقات، كروم HTML، وإعادة تحميل الداخلية.
      ApplyAppearanceToContext(host_->RequestContext());
      if (host_->window_) {
        host_->window_->SetBackgroundColor(
            AppearanceColor(AppearancePalette().bg));
        ApplyOnyxTheme(host_->window_);
        host_->window_->ThemeChanged();
      }
      host_->chrome().RefreshChrome();
      for (auto& t : host_->tabs().tabs_)
        if (t.url.rfind("onyx://", 0) == 0 && t.view &&
            t.view->GetBrowser())
          t.view->GetBrowser()->GetMainFrame()->LoadURL(
              host_->tabs().LoadUrlFor(t.url, t.settings_section,
                                       t.settings_scroll));
      Log("SETTING_SET", "appearance_mode=" + mode);
      return;
    }
    Log("SETTING_REJECTED", key + "=" + val);
    return;
  }
  else if (key == "profile_name" || key == "profile_color" ||
           key == "profile_avatar") {
    // WAVE11-UI: بروفايل Get started (اسم/لون/أفاتار)
    // يُحفظ في أسطر البروفايل؛ خاصة لا تكتب.
    std::string v = val;
    if (key != "profile_name") {
      bool digits = !v.empty() && v.size() <= 2 &&
                    v.find_first_not_of("0123456789") ==
                        std::string::npos;
      int n = digits ? std::atoi(v.c_str()) : -1;
      if (n < 0 || n > 13) { Log("PROFILE_SET_REJECTED", key); return; }
      v = std::to_string(n);
    } else {
      if (v.empty() || v.size() > 60 ||
          v.find_first_of("\n\r\t") != std::string::npos) {
        Log("PROFILE_SET_REJECTED", key);
        return;
      }
    }
    std::string line = key + "=" + v;
    bool replaced = false;
    for (auto& u : g_profile.unknown_lines)
      if (u.rfind(key + "=", 0) == 0) { u = line; replaced = true; }
    if (!replaced) g_profile.unknown_lines.push_back(line);
    if (!host_->private_window_) SaveProfileNow();
    Log("SETTING_SET", key + "=" + v);
    return;
  } else if (key == "reset_settings") {
    // WAVE11-UI: إعادة ضبط إعدادات الواجهة للافتراضي
    // فقط؛ لا حذف إشارات/سجل/كلمات مرور.
    g_profile.bookmarks_bar = false;
    g_profile.bookmarks_bar_always = false;
    g_profile.vertical_tabs = false;
    g_profile.vertical_collapsed = false;
    g_profile.sidebar_on = false;  // CUSR-02: افتراضي Brave stable kShowNever
    g_profile.sidebar_mode = "off";
    g_profile.show_shortcuts = false;  // Brave طازج: لا بلاطات
    g_profile.location_bar_is_wide = false;  // MTRR-03: افتراضي Brave
    g_profile.shortcuts_mode = "frecency";  // طازج Brave: الأكثر زيارة
    g_profile.show_stats = true;
    // CORE-CUSTOMIZE: افتراضات NTP Brave كما التسجيل.
    g_profile.show_clock = false;
    g_profile.clock_format.clear();
    g_profile.show_rewards = true;
    g_profile.show_background_image = true;
    g_profile.show_search_box = true;
    g_profile.hide_all_widgets = false;
    g_profile.background_color.clear();
    // إعادة الضبط للافتراضي عرضًا؛ ملف المخصصة يبقى
    // مخزنًا لإعادة اختياره، وحذفه فعل إزالة صريح.
    g_profile.background_type = "brave";
    g_profile.custom_background_random = false;
    g_profile.ntp_shows = "dashboard";
    g_profile.homepage_url.clear();
    g_profile.homepage_is_newtabpage = true;
    g_profile.show_home_button = false;
    g_profile.startup = "restore";
    g_profile.suspend_idle_minutes = 0;
    g_profile.ask_download_path = false;
    if (!host_->private_window_) SaveProfileNow();
    // CUSR-02: إعادة الضبط لافتراضي Brave stable off.
    host_->strip().SetSidebarMode("off", !host_->private_window_);
    host_->strip().SetVerticalTabs(false, false);
    Log("SETTINGS_RESET", "ui-defaults");
    host_->chrome().RefreshChrome();
    return;
  } else if (key == "ntp_shows") {
    // CORE-CUSTOMIZE-NEXT: الثلاثة كما
    // NewTabPageShowsOptions؛ homepage بلا رئيسة مخصصة
    // تسقط للوحة عند التنقل كما GetNewTabPageURL.
    if (val != "dashboard" && val != "homepage" &&
        val != "blankpage") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.ntp_shows = val;
    // سطر قديم في unknown لا يبعث قيمة سابقة عند الحفظ.
    g_profile.unknown_lines.erase(
        std::remove_if(g_profile.unknown_lines.begin(),
                       g_profile.unknown_lines.end(),
                       [](const std::string& u) {
                         return u.rfind("ntp_shows=", 0) == 0;
                       }),
        g_profile.unknown_lines.end());
    if (!host_->private_window_) SaveProfileNow();
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "spellcheck" || key == "translate_offer") {
    // WAVE11-UI: مفاتيح اللغات تُحفظ فعلًا لا عرضًا.
    if (val != "true" && val != "false") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    std::string line = key + "=" + val;
    bool replaced = false;
    for (auto& u : g_profile.unknown_lines)
      if (u.rfind(key + "=", 0) == 0) { u = line; replaced = true; }
    if (!replaced) g_profile.unknown_lines.push_back(line);
    if (!host_->private_window_) SaveProfileNow();
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "default_browser") {
    // WAVE15-UI: تعيين فعلي لا سجل فقط (قبل: سجل طلب وحده).
    // Linux: ملف .desktop للمستخدم + xdg-settings/xdg-mime
    // ثم تحقق بالقراءة؛ Windows: صفحة إعدادات النظام لأن
    // UserChoice محمي بتجزئة ولا يُكتب صامتًا (كما Chromium).
    // الخاصة محجوبة في المستدعين قبل الوصول هنا.
    std::string detail;
    bool ok = MakeDefaultBrowser(&detail);
    Log("DEFAULT_BROWSER", std::string(ok ? "set " : "failed ") + detail);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "sidebar_mode") {
    if (val != "on" && val != "autohide" && val != "off") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    host_->strip().SetSidebarMode(val, !host_->private_window_);
    Log("SETTING_SET", key + "=" + val);
    return;
  }
  else if (key == "search_engine" && (val == "duckduckgo" || val == "google" || val == "bing")) { g_profile.search_engine = val; Log("SEARCH_ENGINE_CHOSEN", val); }
  else if (key == "language") {
    if (val == "ar" || val == "en") {
      g_profile.lang = val;
      if (!host_->private_window_) SaveProfileNow();
      Log("LANGUAGE_SET",
          "lang=" + val + " dir=" + (val == "ar" ? "rtl" : "ltr"));
      // WAVE14-UI: عناوين التبويبات الداخلية تتبدل مع
      // اللغة حيًا بلا إعادة فتح (بقايا موجة 13): مصدر
      // العنوان InternalTabTitle عند الفتح/التنقل وحده،
      // وOnTitleChange يتجاهل onyx://، فإعادة تحميل
      // الصفحة أدناه لا تحدّث tab.title. نعيد حسابه لكل
      // تبويب داخلي قبل إعادة بناء الشريط في
      // RelayoutDirection فيظهر باللغة الجديدة فورًا.
      int retitled = 0;
      for (auto& t : host_->tabs().tabs_) {
        if (t.url.rfind("onyx://", 0) != 0) continue;
        std::string page = t.url.substr(
            7, t.url.find('?') == std::string::npos
                   ? std::string::npos
                   : t.url.find('?') - 7);
        std::string title = InternalTabTitle(page);
        if (t.title != title) {
          t.title = title;
          retitled++;
        }
      }
      Log("LANGUAGE_TAB_TITLES",
          "lang=" + val + " retitled=" + std::to_string(retitled));
      // Flip the whole UI now: native rail/bookmarks/tab
      // strip relayout, chrome via state push, internal
      // pages by reloading them in the new direction.
      host_->strip().RelayoutDirection();
      host_->chrome().RefreshChrome();
      for (auto& t : host_->tabs().tabs_) {
        if (t.url.rfind("onyx://", 0) == 0 && t.view &&
            t.view->GetBrowser()) {
          std::string page = t.url.substr(
              7, t.url.find('?') == std::string::npos
                     ? std::string::npos
                     : t.url.find('?') - 7);
          std::string load =
              page == "newtab"
                  ? DataUrl(StartPageHtml(g_blocked_total, -2,
                                          host_->private_window_))
                  : host_->tabs().LoadUrlFor(t.url, t.settings_section,
                                             t.settings_scroll);
          t.view->GetBrowser()->GetMainFrame()->LoadURL(load);
        }
      }
      Log("SETTING_SET", key + "=" + val);
      return;
    }
  } else if (key == "startup") {
    if (val != "ntp" && val != "restore" && val != "specific") {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    g_profile.startup = val;
  } else if (key == "suspend_idle_minutes") {
    bool digits = !val.empty() && val.size() <= 4 &&
                  val.find_first_not_of("0123456789") ==
                      std::string::npos;
    if (!digits) {
      Log("SETTING_REJECTED", key + "=" + val);
      return;
    }
    int m = std::atoi(val.c_str());
    g_profile.suspend_idle_minutes = std::clamp(m, 0, 1440);
  } else if (key == "vertical_tabs") {
    if (!host_->private_window_) {
      g_profile.vertical_tabs = on;
      SaveProfileNow();
    }
    host_->strip().SetVerticalTabs(on, false);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "vertical_collapsed") {
    if (host_->strip().vertical_collapsed_ != on) host_->strip().ToggleVerticalCollapsed(!host_->private_window_);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "sidebar_on") {
    // WAVE15-UI: الحفظ داخل SetSidebarMode (sidebar_on +
    // sidebar_mode معًا) حتى لا يبقى سطر وضع قديم يبعث
    // السكة عند الإقلاع بعد إيقافها من هنا.
    host_->strip().SetSidebar(on, !host_->private_window_);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else {
    Log("SETTING_UNKNOWN", key);
    return;
  }
  Log("SETTING_SET", key + "=" + val);
  if (!host_->private_window_) SaveProfileNow();
  host_->chrome().RefreshChrome();
}

std::string g_last_blocked_shortcut;
std::string g_custom_background_notice;
NtpUndoNotice g_ntp_undo;
// CORE-CUSTOMIZE-BACKGROUND: منتقي ملف أصلي كما
// SelectFileDialog عند Brave (jpg/jpeg/png/gif فقط في
// المرشح، والتحقق الحقيقي بالمحتوى في النواة لا
// بالامتداد). الرد يحمل النافذة مرجعيًا فلا مؤشر
// معلّق، والإلغاء/الرفض لا يمس البروفايل.
class CustomBackgroundDialogCallback
    : public CefRunFileDialogCallback {
 public:
  explicit CustomBackgroundDialogCallback(
      CefRefPtr<ShellWindow> host)
      : host_(host) {}
  void OnFileDialogDismissed(
      const std::vector<CefString>& selected_file_paths) override {
    Log("NTP_CUSTOM_BACKGROUND_DIALOG",
        "dismissed=" + std::to_string(selected_file_paths.size()));
    std::vector<std::string> paths;
    for (const auto& path : selected_file_paths)
      paths.push_back(path.ToString());
    host_->page().OnCustomBackgroundChosen(paths);
  }

 private:
  CefRefPtr<ShellWindow> host_;
  IMPLEMENT_REFCOUNTING(CustomBackgroundDialogCallback);
};
void PageController::OnCustomBackgroundChosen(
    const std::vector<std::string>& paths) {
  if (host_->closing_ || host_->private_window_) return;
  if (paths.empty()) {
    Log("NTP_CUSTOM_BACKGROUND_CANCELLED", "dialog");
    return;
  }
  // كما MultiFilesSelected/OnSavedCustomImage عند
  // Brave: إضافة حتى حد 48 والمضافة الأخيرة مختارة؛
  // علم العشوائي لا يُطفأ بالإضافة (سلوك الأصل)،
  // وفاسد/ضخم في الدفعة يُرفض وحده معلنًا ولا يمنع
  // الصالح ولا يمس القائمة القائمة.
  int added = 0;
  std::string first_reason;
  for (const std::string& path : paths) {
    onyx::CustomBackgroundInfo info;
    std::string reason;
    if (!onyx::AddCustomBackgroundToList(
            g_profile_dir, path, g_profile.custom_backgrounds, &info,
            &reason)) {
      if (first_reason.empty()) first_reason = reason;
      Log("NTP_CUSTOM_BACKGROUND_REJECTED", "reason=" + reason);
      continue;
    }
    g_profile.custom_backgrounds.push_back(info.stored_name);
    g_profile.custom_background = info.stored_name;
    ++added;
    Log("NTP_CUSTOM_BACKGROUND_ADDED",
        "name=" + info.stored_name + " format=" + info.format +
            " width=" + std::to_string(info.width) + " height=" +
            std::to_string(info.height) + " list=" +
            std::to_string(g_profile.custom_backgrounds.size()));
  }
  if (added > 0) {
    g_profile.background_type = "custom_image";
    g_profile.background_color.clear();
    SaveProfileNow();
    Log("NTP_CUSTOM_BACKGROUND_SET",
        "added=" + std::to_string(added) + " list=" +
            std::to_string(g_profile.custom_backgrounds.size()) +
            " random=" +
            (g_profile.custom_background_random ? "1" : "0"));
  }
  g_custom_background_notice = first_reason;
  // حدّث سطح التخصيص/المظهر/NTP الظاهر فورًا بنتيجته.
  if (Tab* tab = host_->tabs().ActiveTab())
    if (tab->url.rfind("onyx://customize", 0) == 0 ||
        tab->url.rfind("onyx://settings", 0) == 0 ||
        tab->url == "onyx://newtab")
      host_->tabs().LoadIntoTab(*tab, tab->url);
  host_->chrome().RefreshChrome();
}
// MTRR-04: مهلة إشعار Brave حرفيًا (notification.tsx
// setTimeout 3000ms ثم showTilesRemovedNotice(false)).
static void ArmNtpUndo(const std::string& kind,
                       const std::string& url,
                       const std::string& title, int index) {
  g_ntp_undo.kind = kind;
  g_ntp_undo.url = url;
  g_ntp_undo.title = title;
  g_ntp_undo.index = index;
  g_ntp_undo.expires_s = NowS() + 3.0;
  Log("NTP_UNDO_NOTICE_ARMED", "kind=" + kind);
}

// أفعال بلاطات NTP: إضافة/تحرير/حذف/نقل بالسحب وتبديلات.
// true إن عولج فعل (حتى لو رُفضت قيمه). خاصة محظورة من
// المستدعين (لا كتابة في بروفايل العادية).
bool PageController::HandleNewTabAction(
    const std::map<std::string, std::string>& params) {
  auto it = params.find("action");
  if (it == params.end()) return false;
  const std::string& action = it->second;
  auto get = [&](const char* k) {
    auto i = params.find(k);
    return i == params.end() ? std::string() : i->second;
  };
  auto valid_url = [](const std::string& u) {
    return u.rfind("https://", 0) == 0 || u.rfind("http://", 0) == 0;
  };
  if (action == "bg-next") {
    g_profile.background_index = (g_profile.background_index + 1) % 4;
  } else if (action == "bg-choose") {
    // CORE-CUSTOMIZE-BACKGROUND: منتقي محلي فقط؛ لا
    // URL ولا جلب شبكي (بند 40-د). خاصة محظورة في
    // المستدعين، وحارس إضافي هنا قبل أي حوار.
    Tab* tab = host_->tabs().ActiveTab();
    CefRefPtr<CefBrowser> browser =
        tab && tab->view ? tab->view->GetBrowser() : nullptr;
    if (host_->private_window_ || !browser) {
      Log("NTP_CUSTOM_BACKGROUND_REJECTED", "reason=no-browser");
      return true;
    }
    // تأجيل الفتح لبعد إعادة تحميل الصفحة التي يسببها
    // معالج الرابط؛ تنقّل أثناء حوار معلّق يلغي الاختيار
    // في CEF (dismissed=0 مثبت حيًا قبل التأجيل).
    CefRefPtr<ShellWindow> self(host_);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> host,
               CefRefPtr<CefBrowser> browser) {
              if (host->closing_ || host->private_window_ || !browser)
                return;
              std::vector<CefString> filters = {"image/*"};
              browser->GetHost()->RunFileDialog(
                  FILE_DIALOG_OPEN_MULTIPLE,
                  g_profile.Ar() ? "اختر صور خلفية"
                                 : "Choose background images",
                  "", filters,
                  new CustomBackgroundDialogCallback(host));
              Log("NTP_CUSTOM_BACKGROUND_DIALOG", "open");
            },
            self, browser),
        900);
    return true;  // الحفظ عند رد الحوار لا هنا
  } else if (action == "bg-use-custom" ||
             action == "bg-use-random") {
    // كما UseCustomImageBackground: قيمة = مختارة بلا
    // عشوائي، فارغة/عشوائي صريح = random عند كل NTP.
    std::string name = get("name");
    if (g_profile.custom_backgrounds.empty()) {
      g_custom_background_notice = "missing";
      Log("NTP_CUSTOM_BACKGROUND_REJECTED", "reason=missing");
    } else if (action == "bg-use-random") {
      g_profile.background_type = "custom_image";
      g_profile.custom_background_random = true;
      g_profile.background_color.clear();
      g_custom_background_notice.clear();
      Log("NTP_CUSTOM_BACKGROUND_RANDOM",
          "list=" +
              std::to_string(g_profile.custom_backgrounds.size()));
    } else {
      if (name.empty()) name = g_profile.custom_background;
      if (std::find(g_profile.custom_backgrounds.begin(),
                    g_profile.custom_backgrounds.end(),
                    name) == g_profile.custom_backgrounds.end())
        name = g_profile.custom_backgrounds.front();
      std::string bytes, reason;
      onyx::CustomBackgroundInfo info;
      if (!onyx::ReadCustomBackground(g_profile_dir, name, &bytes,
                                      &info, &reason)) {
        g_custom_background_notice = reason;
        Log("NTP_CUSTOM_BACKGROUND_REJECTED", "reason=" + reason);
      } else {
        g_profile.custom_background = name;
        g_profile.background_type = "custom_image";
        g_profile.custom_background_random = false;
        g_profile.background_color.clear();
        g_custom_background_notice.clear();
        Log("NTP_CUSTOM_BACKGROUND_SET",
            "name=" + name + " format=" + info.format);
      }
    }
  } else if (action == "bg-use-default") {
    g_profile.background_type = "brave";
    g_profile.background_color.clear();
    g_custom_background_notice.clear();
    Log("NTP_CUSTOM_BACKGROUND_DEFAULT", "selected");
  } else if (action == "bg-remove-custom-item") {
    // كما OnRemoveCustomImageBackground: حذف ملف
    // وعنصر، والمختارة المحذوفة ترجع لأول باقية،
    // والفراغ يرجع brave؛ علم العشوائي يبقى مع بقاء
    // القائمة ويُطفأ عند الفراغ (انحراف معلن عن
    // random=true لBrave الافتراضية).
    std::string name = get("name");
    auto it = std::find(g_profile.custom_backgrounds.begin(),
                        g_profile.custom_backgrounds.end(), name);
    if (it == g_profile.custom_backgrounds.end()) {
      Log("NTP_CUSTOM_BACKGROUND_REJECTED", "reason=bad-name");
    } else {
      onyx::RemoveCustomBackgroundItem(g_profile_dir, name);
      g_profile.custom_backgrounds.erase(it);
      if (g_profile.custom_backgrounds.empty()) {
        g_profile.custom_background.clear();
        g_profile.custom_background_random = false;
        if (g_profile.background_type == "custom_image")
          g_profile.background_type = "brave";
      } else if (g_profile.custom_background == name) {
        g_profile.custom_background =
            g_profile.custom_backgrounds.front();
      }
      g_custom_background_notice.clear();
      Log("NTP_CUSTOM_BACKGROUND_REMOVED",
          "name=" + name + " list=" +
              std::to_string(g_profile.custom_backgrounds.size()));
    }
  } else if (action == "bg-clear-customs" ||
             action == "bg-remove-custom") {
    // إفراغ القائمة كلها؛ bg-remove-custom اسم قديم
    // لمرحلة الصورة الواحدة يبقى مرادف إفراغ معلنًا.
    onyx::RemoveCustomBackground(g_profile_dir);
    g_profile.custom_backgrounds.clear();
    g_profile.custom_background.clear();
    g_profile.custom_background_random = false;
    if (g_profile.background_type == "custom_image")
      g_profile.background_type = "brave";
    g_custom_background_notice.clear();
    Log("NTP_CUSTOM_BACKGROUND_REMOVED", "file+profile list=0");
  } else if (action == "toggle-stats") {
    g_profile.show_stats = !g_profile.show_stats;
  } else if (action == "toggle-shortcuts") {
    g_profile.show_shortcuts = !g_profile.show_shortcuts;
  } else if (action == "toggle-clock") {
    g_profile.show_clock = !g_profile.show_clock;
  } else if (action == "tile-add" || action == "tile-edit") {
    std::string title = get("title");
    std::string url = get("url");
    if (title.size() > 60) title.resize(60);
    bool dup = false;
    int idx = std::atoi(get("i").c_str());
    for (size_t i = 0; i < g_profile.shortcuts.size(); ++i)
      if (g_profile.shortcuts[i].second == url &&
          !(action == "tile-edit" && static_cast<int>(i) == idx))
        dup = true;
    if (!title.empty() && valid_url(url) && !dup) {
      if (action == "tile-add") {
        g_profile.shortcuts.push_back({title, url});
      } else if (idx >= 0 &&
                 idx < static_cast<int>(g_profile.shortcuts.size())) {
        g_profile.shortcuts[idx] = {title, url};
      }
      // إضافة/تحرير يدوي في وضع الأكثر زيارة يقلب
      // للمفضلة كما HandleAddNewTopSite في الأصل.
      if (g_profile.shortcuts_mode == "frecency")
        g_profile.shortcuts_mode = "favorites";
      Log("NTP_TILE_SAVED", action);
    } else {
      Log("NTP_TILE_REJECTED", action);
    }
  } else if (action == "tile-block") {
    // CORE-NTP-FRECENCY: حذف بلاطة الأكثر زيارة حجب
    // موقعها (AddOrRemoveBlockedUrl) لا حذف تاريخ ولا
    // مساس بالمفضلة اليدوية. رابط فاسد/userinfo مرفوض.
    std::string url = get("url");
    std::string authority;
    size_t scheme_end = url.find("://");
    if (scheme_end != std::string::npos) {
      size_t end = url.find_first_of("/?#", scheme_end + 3);
      authority = url.substr(scheme_end + 3,
                             end == std::string::npos
                                 ? std::string::npos
                                 : end - scheme_end - 3);
    }
    bool ok = valid_url(url) && !authority.empty() &&
              authority.find('@') == std::string::npos &&
              url.find_first_of(" \t\n\r\"<>") == std::string::npos;
    if (ok) {
      bool dup = false;
      for (auto& b : g_profile.blocked_shortcuts) dup = dup || b == url;
      if (!dup) g_profile.blocked_shortcuts.push_back(url);
      g_last_blocked_shortcut = url;  // MTR-05: هدف التراجع الواحد
      ArmNtpUndo("blocked", url, "", -1);  // MTRR-04
      Log("NTP_TILE_BLOCKED", SafeUrlForLog(url));
    } else {
      Log("NTP_TILE_BLOCK_REJECTED", SafeUrlForLog(url));
    }
  } else if (action == "tile-undo-block") {
    // MTR-05: فك آخر محظور وحده كما
    // HandleUndoMostVisitedTileAction في Brave
    // (AddOrRemoveBlockedUrl(last,false))؛ بقية الحجب
    // والتاريخ والمفضلة لا تُلمس. بلا آخر: رفض صريح.
    auto itb = std::find(g_profile.blocked_shortcuts.begin(),
                         g_profile.blocked_shortcuts.end(),
                         g_last_blocked_shortcut);
    if (!g_last_blocked_shortcut.empty() &&
        itb != g_profile.blocked_shortcuts.end()) {
      g_profile.blocked_shortcuts.erase(itb);
      Log("NTP_TILE_BLOCK_UNDONE",
          SafeUrlForLog(g_last_blocked_shortcut));
      g_last_blocked_shortcut.clear();
      if (g_ntp_undo.kind == "blocked") g_ntp_undo = NtpUndoNotice();
    } else {
      Log("NTP_TILE_BLOCK_UNDO_REJECTED", "none");
    }
  } else if (action == "tile-restore-blocked") {
    // استعادة افتراضي الأكثر زيارة: مسح الحجب وحده
    // (ClearBlockedUrls في الأصل)؛ المفضلة لا تُلمس.
    g_profile.blocked_shortcuts.clear();
    g_last_blocked_shortcut.clear();
    if (g_ntp_undo.kind == "blocked") g_ntp_undo = NtpUndoNotice();
    Log("NTP_TILES_RESTORED", "blocked-cleared");
  } else if (action == "tile-remove") {
    int idx = std::atoi(get("i").c_str());
    if (g_profile.shortcuts_mode != "frecency" && idx >= 0 &&
        idx < static_cast<int>(g_profile.shortcuts.size())) {
      // MTRR-04: حذف مفضلة يُحفظ لتراجع واحد يعيدها
      // بموضعها كما UndoCustomLinkAction في Brave.
      ArmNtpUndo("favorite", g_profile.shortcuts[idx].second,
                 g_profile.shortcuts[idx].first, idx);
      g_profile.shortcuts.erase(g_profile.shortcuts.begin() + idx);
      Log("NTP_TILE_REMOVED", std::to_string(idx));
    }
  } else if (action == "tile-undo") {
    // MTRR-04: تراجع إشعار NTP: آخر حذف واحد فقط،
    // وداخل مهلة 3ث فقط؛ منتهٍ/غائب رفض صريح بلا
    // أثر (إغلاق Brave التلقائي يلغي الإشعار لا
    // يمد التراجع).
    if (g_ntp_undo.kind.empty() || NowS() >= g_ntp_undo.expires_s) {
      Log("NTP_TILE_UNDO_REJECTED",
          g_ntp_undo.kind.empty() ? "none" : "expired");
      g_ntp_undo = NtpUndoNotice();
    } else if (g_ntp_undo.kind == "blocked") {
      auto itb = std::find(g_profile.blocked_shortcuts.begin(),
                           g_profile.blocked_shortcuts.end(),
                           g_ntp_undo.url);
      if (itb != g_profile.blocked_shortcuts.end())
        g_profile.blocked_shortcuts.erase(itb);
      if (g_last_blocked_shortcut == g_ntp_undo.url)
        g_last_blocked_shortcut.clear();
      Log("NTP_TILE_BLOCK_UNDONE", SafeUrlForLog(g_ntp_undo.url));
      g_ntp_undo = NtpUndoNotice();
    } else if (g_ntp_undo.kind == "favorite") {
      bool dup = false;
      for (auto& sc : g_profile.shortcuts)
        dup = dup || sc.second == g_ntp_undo.url;
      if (!dup) {
        int idx = std::clamp(
            g_ntp_undo.index, 0,
            static_cast<int>(g_profile.shortcuts.size()));
        g_profile.shortcuts.insert(g_profile.shortcuts.begin() + idx,
                                   {g_ntp_undo.title, g_ntp_undo.url});
      }
      Log("NTP_TILE_REMOVE_UNDONE", SafeUrlForLog(g_ntp_undo.url));
      g_ntp_undo = NtpUndoNotice();
    }
  } else if (action == "tile-undo-dismiss") {
    // إغلاق الإشعار كما onHideSiteRemovalNotification.
    Log("NTP_UNDO_NOTICE_DISMISSED",
        g_ntp_undo.kind.empty() ? "none" : g_ntp_undo.kind);
    g_ntp_undo = NtpUndoNotice();
  } else if (action == "tile-move") {
    int from = std::atoi(get("from").c_str());
    int to = std::atoi(get("to").c_str());
    int n = static_cast<int>(g_profile.shortcuts.size());
    if (g_profile.shortcuts_mode != "frecency" && from >= 0 && from < n &&
        to >= 0 && to < n && from != to) {
      auto item = g_profile.shortcuts[from];
      g_profile.shortcuts.erase(g_profile.shortcuts.begin() + from);
      g_profile.shortcuts.insert(g_profile.shortcuts.begin() + to, item);
      Log("NTP_TILE_MOVED",
          std::to_string(from) + "->" + std::to_string(to));
    }
  } else {
    return false;
  }
  if (!host_->private_window_) SaveProfileNow();
  host_->strip().bookmarks_built_count_ = static_cast<size_t>(-1);
  host_->strip().RebuildBookmarksBar();
  return true;
}
void TabController::CloseDuplicates(size_t keep_index) {
  if (keep_index >= tabs_.size()) return;
  std::string url = tabs_[keep_index].url;
  int closed = 0;
  for (size_t i = tabs_.size(); i-- > 0;) {
    if (i != keep_index && !tabs_[i].pinned && tabs_[i].url == url) {
      CloseTab(i);
      ++closed;
    }
  }
  Log("TABS_CLOSE_DUPLICATES", "closed=" + std::to_string(closed));
}
void TabController::CloseGroup(int group_id) {
  int closed = 0;
  for (size_t i = tabs_.size(); i-- > 0;) {
    if (tabs_[i].group_id == group_id && !tabs_[i].pinned) {
      CloseTab(i);
      ++closed;
    }
  }
  collapsed_groups_.erase(group_id);
  Log("TAB_GROUP_CLOSED",
      "group=" + std::to_string(group_id) +
          " closed=" + std::to_string(closed));
}
void TabController::RenameGroup(int group_id, const std::string& name,
                              int color_index) {
  std::string clean = name;
  for (auto& c : clean)
    if (c == '\t' || c == '\n') c = ' ';
  if (clean.size() > 40) clean.resize(40);
  for (auto& tab : tabs_) {
    if (tab.group_id == group_id) {
      if (!clean.empty()) tab.group_name = clean;
      if (color_index >= 0) tab.group_color = color_index % 8;
    }
  }
  Log("TAB_GROUP_EDITED", "group=" + std::to_string(group_id) +
                              " color=" + std::to_string(color_index));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::ReopenClosedAt(size_t index) {
  if (index >= closed_tabs_.size()) return;
  ClosedTab closed = closed_tabs_[index];
  closed_tabs_.erase(closed_tabs_.begin() + static_cast<long>(index));
  Log("TAB_REOPENED", SafeUrlForLog(closed.url));
  OpenTab(closed.url, true, false, false, closed.title, 0, "", false, -1,
          closed.nav);
}

// إعادة ترتيب باحترام منطقة المثبتة (مرآة visual_parity.rs).
void TabController::MoveTab(size_t from, size_t to) {
  if (from >= tabs_.size() || to >= tabs_.size() || from == to) return;
  size_t pinned = PinnedCount();
  size_t lo = from < pinned ? 0 : pinned;
  size_t hi = from < pinned ? pinned - 1 : tabs_.size() - 1;
  to = std::clamp(to, lo, hi);
  if (from == to) return;
  Tab tab = tabs_[from];
  tabs_.erase(tabs_.begin() + static_cast<long>(from));
  tabs_.insert(tabs_.begin() + static_cast<long>(to), tab);
  if (active_ == from) active_ = to;
  else if (from < active_ && to >= active_) --active_;
  else if (from > active_ && to <= active_) ++active_;
  Log("TAB_MOVED", "from=" + std::to_string(from) + " to=" + std::to_string(to));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::TogglePin(size_t index) {
  if (index >= tabs_.size()) return;
  bool pinning = !tabs_[index].pinned;
  tabs_[index].pinned = pinning;
  if (pinning) {
    tabs_[index].group_id = 0;
    tabs_[index].group_name.clear();
  }
  size_t dest = pinning ? PinnedCount() - 1 : PinnedCount();
  // النقل بعد قلب العلم: أعد الترتيب يدويًا بلا قيد المنطقة.
  Tab tab = tabs_[index];
  tabs_.erase(tabs_.begin() + static_cast<long>(index));
  if (dest > tabs_.size()) dest = tabs_.size();
  tabs_.insert(tabs_.begin() + static_cast<long>(dest), tab);
  if (active_ == index) active_ = dest;
  else if (index < active_ && dest >= active_) --active_;
  else if (index > active_ && dest <= active_) ++active_;
  Log(pinning ? "TAB_PINNED" : "TAB_UNPINNED",
      "index=" + std::to_string(dest));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::GroupTabNew(size_t index) {
  if (index >= tabs_.size() || tabs_[index].pinned) return;
  int gid = next_group_id_++;
  tabs_[index].group_id = gid;
  tabs_[index].group_name =
      (host_->chrome().Rtl() ? "مجموعة " : "Group ") + std::to_string(gid);
  Log("TAB_GROUPED", "index=" + std::to_string(index) +
                         " group=" + std::to_string(gid));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::UngroupTab(size_t index) {
  if (index >= tabs_.size()) return;
  tabs_[index].group_id = 0;
  tabs_[index].group_name.clear();
  Log("TAB_UNGROUPED", "index=" + std::to_string(index));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::JoinGroup(size_t index, int group_id) {
  if (index >= tabs_.size() || tabs_[index].pinned) return;
  std::string name;
  size_t anchor = tabs_.size();
  for (size_t i = 0; i < tabs_.size(); ++i)
    if (tabs_[i].group_id == group_id) {
      name = tabs_[i].group_name;
      anchor = i;
    }
  if (anchor == tabs_.size()) return;
  tabs_[index].group_id = group_id;
  tabs_[index].group_name = name;
  // التجميع متجاور كما Brave: انقل بجانب آخر عضو.
  if (index != anchor && index != anchor + 1)
    MoveTab(index, index < anchor ? anchor : anchor + 1);
  Log("TAB_GROUP_JOINED", "index=" + std::to_string(index) +
                              " group=" + std::to_string(group_id));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}
void TabController::DuplicateTab(size_t index) {
  if (index >= tabs_.size()) return;
  std::string url = tabs_[index].url;
  host_->lifecycle().CaptureNavState(tabs_[index], true);  // TABSTATE: نسخة بسجلها كـBrave
  // TABR-04: نسخة بسجل بائت إن لم تصل اللقطة؛ انتظرها
  // حتى 3 ثوانٍ مربوطًا بمعرّف المتصفح لا الفهرس
  // (الفهارس تتحرك)، وبعدها انسخ بالمرآة الموجودة
  // معلنًا بدل انتظار أبدي لفعل مستخدم.
  if (tabs_[index].nav_snapshot_pending_gen != 0 &&
      tabs_[index].browser_id != 0) {
    double now = NowS();
    if (tabs_[index].duplicate_wait_until_s <= 0)
      tabs_[index].duplicate_wait_until_s = now + 3.0;
    if (now < tabs_[index].duplicate_wait_until_s) {
      int bid = tabs_[index].browser_id;
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self, int bid) {
                if (self->closing_) return;
                int k = self->tabs().TabIndexForBrowser(bid);
                if (k >= 0) self->tabs().DuplicateTab(k);
              },
              CefRefPtr<ShellWindow>(host_), bid),
          300);
      return;
    }
    Log("TAB_DUPLICATE_NAV_STALE", SafeUrlForLog(url));
    tabs_[index].nav_snapshot_pending_gen = 0;
  }
  tabs_[index].duplicate_wait_until_s = 0;
  OpenTab(url, true, false, false, tabs_[index].title,
          tabs_[index].group_id, tabs_[index].group_name, tabs_[index].muted,
          tabs_[index].group_color, tabs_[index].nav);
  // OpenTab يضيف في النهاية؛ انقله بعد الأصل.
  if (tabs_.size() > index + 2) MoveTab(tabs_.size() - 1, index + 1);
  Log("TAB_DUPLICATED", SafeUrlForLog(url));
}
void TabController::CloseOthers(size_t index) {
  for (size_t i = tabs_.size(); i-- > 0;) {
    if (i != index && !tabs_[i].pinned) CloseTab(i);
  }
  Log("TABS_CLOSE_OTHERS", "count=" + std::to_string(tabs_.size()));
}
void TabController::CloseRight(size_t index) {
  for (size_t i = tabs_.size(); i-- > index + 1;) {
    if (!tabs_[i].pinned) CloseTab(i);
  }
  Log("TABS_CLOSE_RIGHT", "count=" + std::to_string(tabs_.size()));
}
