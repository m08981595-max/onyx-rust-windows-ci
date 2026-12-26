// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: إنشاء نافذة/فتح وإغلاق وتفعيل تبويبات

#include "stage7_window.h"

void ShellWindow::OnWindowCreated(CefRefPtr<CefWindow> window) {
  Log("STARTUP", "window-created");
  window_ = window;
  ++g_windows_open;
  // wave9-C: إنشاء نافذة فعلي (عادية/خاصة) يصل
  // LinkedCrates: مقياس P3A بسمتها وعدّاد النوافذ.
  LinkedCratesEvent(
      "window-created",
      std::string(private_window_ ? "1" : "0") + "\t" +
          std::to_string(initial_urls_.size()));
  window->SetTitle(private_window_ ? "ONYX RUST — Private" : "ONYX RUST");
  window->SetBackgroundColor(AppearanceColor(AppearancePalette().bg));
  ApplyOnyxTheme(window);
  // Fix D: وضع المظهر الموحد لسياق الطلب (system/light/
  // dark كما Brave) بدل DARK القسري الذي كان يفرض
  // prefers-color-scheme داكنًا على الويب ويخالف
  // الكروم الفاتح. الداكن الفعلي وحده داكن للويب.
  ApplyAppearanceToContext(RequestContext());

  // هيكل الكروم: [تبويبات عمودية][عمود رئيسي][شريط جانبي]
  // ومرآته كاملة في RTL (بداية الاتجاه يمينًا كما Brave/Chromium).
  bool rtl = chrome().Rtl();
  CefBoxLayoutSettings root_settings;
  root_settings.horizontal = true;
  auto root_layout = window->SetToBoxLayout(root_settings);

  strip().vertical_collapsed_ = g_profile.vertical_collapsed;
  strip().vtab_delegate_ = new SizedPanelDelegate(
      strip().vertical_collapsed_ ? 56 : layout::kVerticalTabsWidth, 0,
      AppearanceColor(AppearancePalette().strip));
  strip().vtab_panel_ = CefPanel::CreatePanel(strip().vtab_delegate_);
  strip().vtab_panel_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  {
    CefBoxLayoutSettings vs;
    vs.horizontal = false;
    vs.inside_border_horizontal_spacing = 4;
    vs.inside_border_vertical_spacing = 4;
    vs.between_child_spacing = 4;
    strip().vtab_panel_->SetToBoxLayout(vs);
  }
  strip().vtab_panel_->SetVisible(false);

  // TEAM18-SIDEBAR: سكة الصورة 42 + حد أيمن 1 يسارًا
  // تحت التولبار مباشرة (لا بكامل ارتفاع النافذة كما
  // قبل): تُبنى هنا وتُضاف لصف المحتوى أسفل التولبار.
  // عرض 42 مضمون بـminimum_cross_axis_size في تخطيطها
  // (درس TEAM17: مفوّض الحجم وحده لا يُحترم)، وزر 32
  // متمركز بهامش 5/5، وهامش رأسي 8 وتباعد 8 فمراكز
  // الأيقونات كل 40 وأولها/آخرها 24 من الطرفين.
  strip().sidebar_rail_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      layout::kSidebarWidth, 0, AppearanceColor(AppearancePalette().sidebar_bg)));
  strip().sidebar_rail_->SetBackgroundColor(AppearanceColor(AppearancePalette().sidebar_bg));
  {
    CefBoxLayoutSettings ss;
    ss.horizontal = false;
    ss.inside_border_horizontal_spacing = 0;  // TEAM19: زر 42 كامل
    ss.inside_border_vertical_spacing = 0;
    ss.between_child_spacing = 0;  // فواصل صريحة 8 في RebuildSidebar
    ss.minimum_cross_axis_size = layout::kSidebarWidth;
    ss.cross_axis_alignment = CEF_AXIS_ALIGNMENT_CENTER;
    strip().sidebar_rail_->SetToBoxLayout(ss);
  }
  strip().sidebar_wrap_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      layout::kSidebarWidth + layout::kSidebarEdge, 0, AppearanceColor(AppearancePalette().sidebar_bg)));
  strip().sidebar_wrap_->SetBackgroundColor(AppearanceColor(AppearancePalette().sidebar_bg));
  {
    CefBoxLayoutSettings ws;
    ws.horizontal = true;
    ws.inside_border_horizontal_spacing = 0;
    ws.inside_border_vertical_spacing = 0;
    ws.between_child_spacing = 0;
    ws.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
    auto wrap_layout = strip().sidebar_wrap_->SetToBoxLayout(ws);
    // حد أيمن 1px: زر لا لوحة (لوحة 1px انضغطت لصفر
    // وخلفيتها لا تُرسم) بصورة عمود بلون الحد.
    auto edge = CefLabelButton::CreateLabelButton(this, "");
    strip().sidebar_edge_ = edge;  // WAVE13-UI: لتبديل الاتجاه حيًا
    edge->SetID(kBtnSidebarToggle);
    edge->SetMinimumSize(CefSize(layout::kSidebarEdge, 0));
    edge->SetMaximumSize(CefSize(layout::kSidebarEdge, 100000));
    edge->SetBackgroundColor(AppearanceColor(AppearancePalette().sidebar_sep));
    edge->SetAccessibleName(rtl ? "الشريط الجانبي" : "Sidebar");
    // WAVE12-CHROME: السكة في نهاية الاتجاه كما Brave
    // (يمينًا EN، يسارًا AR) والحد على جهة المحتوى.
    if (rtl) {
      strip().sidebar_wrap_->AddChildView(strip().sidebar_rail_);
      strip().sidebar_wrap_->AddChildView(edge);
    } else {
      strip().sidebar_wrap_->AddChildView(edge);
      strip().sidebar_wrap_->AddChildView(strip().sidebar_rail_);
    }
    if (wrap_layout) {
      wrap_layout->SetFlexForView(strip().sidebar_rail_, 0);
      wrap_layout->SetFlexForView(edge, 0);
    }
  }
  strip().sidebar_wrap_->SetVisible(false);

  auto main_column =
      CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, AppearanceColor(AppearancePalette().bg)));
  main_column->SetBackgroundColor(AppearanceColor(AppearancePalette().bg));
  CefBoxLayoutSettings main_settings;
  main_settings.horizontal = false;
  auto main_layout = main_column->SetToBoxLayout(main_settings);

  // ترتيب العرض من اليسار لليمين؛ العمودية يمينًا في
  // RTL ويسارًا في LTR. السكة ليست هنا: TEAM18 داخل
  // صف المحتوى يسارًا تحت التولبار كما الصورة دائمًا.
  if (rtl) {
    window->AddChildView(main_column);
    window->AddChildView(strip().vtab_panel_);
  } else {
    window->AddChildView(strip().vtab_panel_);
    window->AddChildView(main_column);
  }
  root_layout->SetFlexForView(main_column, 1);
  root_layout->SetFlexForView(strip().vtab_panel_, 0);

  // TEAM28: الكروم العلوي الظاهر هو كود عبد الله نفسه
  // (onyx-browser-ui.html) كصفحة ويب مربوطة بجسر، لا
  // رسم CEF تقريبي. الشريط/التولبار الأصليان أدناه
  // يُبنيان بلا إضافة للنافذة: كائناتهما تخدم القوائم
  // والمنبثقات والاقتراحات والعمودية فقط، ولا يرسمان
  // بكسلًا واحدًا. حذفهما فيزيائيًا بعد حكم عبد الله
  // على التضمين حتى لا تنكسر وظائف قبل إثبات البديل.
  chrome().BuildChromeUi(main_column);

  // TEAM28: شريط كود عبد الله: خط ذهبي علوي 6px
  // بتدرجه، شريط 86، تبويب 74 بقاع ملتصق بالتولبار.
  namespace design = onyx::soft_chrome;
  auto make_light_line = [&]() {
    const cef_color_t edge = color::FromRgb(design::kLightEdge);
    const cef_color_t mid = color::FromRgb(design::kLightMid);
    const cef_color_t core = color::FromRgb(design::kLightCore);
    auto line = CefPanel::CreatePanel(new SizedPanelDelegate(
        0, design::kLightLineHeight, mid));
    line->SetBackgroundColor(mid);
    CefBoxLayoutSettings ls;
    ls.horizontal = true;
    ls.inside_border_horizontal_spacing = 0;
    ls.inside_border_vertical_spacing = 0;
    ls.between_child_spacing = 0;
    auto ll = line->SetToBoxLayout(ls);
    auto piece = [&](int w, cef_color_t c) {
      auto pc = CefPanel::CreatePanel(
          new SizedPanelDelegate(w, design::kLightLineHeight, c));
      pc->SetBackgroundColor(c);
      line->AddChildView(pc);
      return pc;
    };
    auto left = piece(0, edge);
    auto left_mid = piece(0, core);
    piece(220, mid);
    auto right_mid = piece(0, mid);
    auto right = piece(0, edge);
    if (ll) {
      ll->SetFlexForView(left, 2);
      ll->SetFlexForView(left_mid, 3);
      ll->SetFlexForView(right_mid, 3);
      ll->SetFlexForView(right, 2);
    }
    return line;
  };
  (void)make_light_line;  // TEAM28: لا يُعرض؛ الكروم ويب
  strip().tab_strip_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kTabStripHeight, AppearanceColor(AppearancePalette().strip)));
  strip().tab_strip_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  CefBoxLayoutSettings strip_settings;
  strip_settings.horizontal = true;
  strip_settings.inside_border_horizontal_spacing =
      design::kStripPad;
  strip_settings.inside_border_vertical_spacing = 0;
  strip_settings.between_child_spacing = layout::kTabGap;
  strip_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_START;
  // TEAM18: ارتفاع الشريط 41 مضمون من تخطيطه (مفوّض
  // الحجم وحده أعطى 36 حيًا فبدأت السكة عند y=72).
  strip_settings.minimum_cross_axis_size = layout::kTabStripHeight;
  strip().tab_strip_->SetToBoxLayout(strip_settings);
  // TEAM28: لا AddChildView — شريط التبويبات الظاهر
  // في صفحة الكروم؛ هذا هيكل منطق/عمودية فقط.

  // تولبار الكود 98 بتدرج أفقي، أزرار 55 أيقونتها
  // 34، حبة 70. ترتيب Brave ومرآته في RTL.
  chrome().toolbar_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kToolbarHeight, AppearanceColor(AppearancePalette().toolbar)));
  chrome().toolbar_->SetBackgroundColor(AppearanceColor(AppearancePalette().toolbar));
  CefBoxLayoutSettings bar_settings;
  bar_settings.horizontal = true;
  bar_settings.inside_border_horizontal_spacing =
      design::kToolbarPad;
  bar_settings.inside_border_vertical_spacing =
      (design::kToolbarHeight - design::kLocationHeight) / 2;
  bar_settings.between_child_spacing = 0;
  bar_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_CENTER;
  bar_settings.minimum_cross_axis_size = layout::kToolbarHeight;
  auto bar_layout = chrome().toolbar_->SetToBoxLayout(bar_settings);

  // TEAM18: أزرار تنقّل الصورة 32 بأيقونة 18 كريمية
  // على خلفية التولبار، مراكزها كل 36.
  auto mirror_btn = [&](icon::Kind ic, int id, const std::string& name,
                        cef_color_t fg, double at = 0.15) {
    // خلفية الزر لون التدرج الأفقي عند موضعه.
    return chrome().MakeChromeIconButton(
        ic, id, name, fg, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::FromRgb(design::ToolbarColorAt(at)));
  };
  chrome().vertical_btn_ = mirror_btn(icon::kVerticalTabs, kBtnVerticalToggle,
                             rtl ? "الشريط الجانبي" : "Sidebar",
                             color::kCream, 0.97);
  // TEAM26 قص المرجع: سهم الرجوع لليسار كما الصورة.
  chrome().back_btn_ = mirror_btn(icon::kBack, kBtnBack,
                         rtl ? "رجوع" : "Back", color::kCreamDisabled, 0.93);
  chrome().forward_btn_ = mirror_btn(icon::kForward, kBtnForward,
                            rtl ? "تقدم" : "Forward", color::kCream, 0.93);
  auto reload_btn = mirror_btn(icon::kReload, kBtnReload,
                               rtl ? "إعادة تحميل" : "Reload", color::kCream, 0.89);
  chrome().home_btn_ = mirror_btn(icon::kHome, kBtnHome, rtl ? "البداية" : "Home",
                         color::kCream, 0.85);

  // TEAM18: قفل/معلومات موقع داخل حبة العنوان عند
  // بداية الاتجاه للويب، وشريحة هوية ONYX RUST
  // للصفحات الداخلية مكان شريحة Chrome في الصورة.
  chrome().site_info_btn_ = chrome().MakeChromeIconButton(
      icon::kGlobe, kBtnSiteInfo,
      rtl ? "معلومات الموقع" : "Site information", color::kCream,
      design::kLocationButtonWidth, design::kLocationRowHeight,
      design::kLocationGlyph, color::kPill, color::kChromeHover);
  chrome().omnibox_ = CefTextfield::CreateTextfield(this);
  chrome().omnibox_->SetPlaceholderText(rtl ? "ابحث أو اكتب عنوانًا"
                                   : "Search or type a URL");
  chrome().omnibox_->SetAccessibleName(rtl ? "شريط العنوان والبحث"
                                  : "Address and search bar");
  chrome().omnibox_->SetBackgroundColor(color::kPill);
  // VIS-10/MTR-02: أقصى عرض شريط عنوان Brave ‏1080
  // افتراضيًا (kLocationBarMaxWidth في brave_toolbar_view.cc
  // ما لم يفعّل المستخدم wide) عبر GetMaximumSize.
  window->SetThemeColor(CEF_ColorTextfieldBackground, color::kPill);
  // TEAM18: الحقل الممتلئ/المرور كانا رماديين
  // افتراضيين (#757575 باللقطة) لا لون الحبة.
  window->SetThemeColor(CEF_ColorTextfieldFilledBackground, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldHover, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldBackgroundDisabled, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldForeground, color::kCream);
  window->SetThemeColor(CEF_ColorTextfieldForegroundPlaceholder,
                        color::kCreamMuted);
  window->SetThemeColor(CEF_ColorTextfieldSelectionBackground, color::kWhite);
  window->SetThemeColor(CEF_ColorTextfieldSelectionForeground, color::kBlack);
  chrome().omnibox_->SetFontList("sans-serif, 22px");
  {
    int margin = 0;
    chrome().omnibox_width_ = std::clamp(
        onyx_location_bar_layout(
            g_opt.width, g_opt.width - design::kToolbarReserve, 240,
                                 &margin),
        240,
        g_profile.location_bar_is_wide
            ? g_opt.width - design::kToolbarReserve
            : 1080);
    Log("LOCATION_BAR_LAYOUT",
        "width=" + std::to_string(chrome().omnibox_width_) +
            " margin=" + std::to_string(margin));
  }
  chrome().omnibox_delegate_ = new SizedPanelDelegate(
      chrome().omnibox_width_, layout::kLocationBarHeight, color::kPill);
  chrome().omnibox_panel_ = CefPanel::CreatePanel(chrome().omnibox_delegate_);
  chrome().omnibox_panel_->SetBackgroundColor(color::kPill);
  // TEAM18: حبة عنوان الصورة: ارتفاع 36 نصف قطرها 18،
  // غائرة أغمق من التولبار بحد خافت، شريحة هوية
  // ONYX RUST/قفل عند بداية الاتجاه ودرع+نجمة عند
  // نهايته داخلها.
  // TEAM21 (Sol): تقسيم أفقي لا شرائط رأسية: طرفان
  // 18x36 نصفا دائرة كاملان + وسط مرن بارتفاع 36
  // وصف محتوى 24 متمركز؛ العرض والحد والهوية كما هي.
  {
    namespace soft = onyx::soft_chrome;
    const int omni_center_w =
        std::max(1, chrome().omnibox_width_ - 2 * soft::kLocationCapWidth);
    // المحتوى داخل الوسط كما شجرة Sol؛ تجربة طبقة
    // محتوى شفافة فوق السطح لإبقاء المراكز فشلت
    // مقاسًا: اللوحة بلا خلفية ترسم لون الثيم الوسيط
    // فوق الطرفين (MAE تولبار 9.39 مقابل 9.19).
    CefBoxLayoutSettings vs;
    vs.horizontal = true;
    vs.inside_border_horizontal_spacing = 0;
    vs.inside_border_vertical_spacing = 0;
    vs.between_child_spacing = 0;
    auto omni_layout = chrome().omnibox_panel_->SetToBoxLayout(vs);
    auto row = CefPanel::CreatePanel(
        new SizedPanelDelegate(omni_center_w,
                               design::kLocationRowHeight, color::kPill));
    row->SetBackgroundColor(color::kPill);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.between_child_spacing = 0;
    auto row_layout = row->SetToBoxLayout(hs);
    auto pad = [&](int w) {
      auto sp = CefPanel::CreatePanel(new SizedPanelDelegate(
          w, design::kLocationRowHeight, color::kPill));
      sp->SetBackgroundColor(color::kPill);
      return CefRefPtr<CefView>(sp);
    };
    // TEAM18: شريحة هوية مدوّرة 104×24 بلون التولبار:
    // معيّننا الذهبي + «ONYX RUST» كريمي مكان شريحة
    // Chrome في الصورة؛ زواياها قوس AA وخارجها الحبة.
    {
      // TEAM22: شريحة هوية حبة ممتلئة واحدة مرسومة
      // (معيّن ذهبي + ONYX RUST) بلون التولبار داخل
      // الحبة الغائرة كما شريحة Chrome في المرجع
      // بهويتنا؛ لا صناديق ثيم ولا شرائط.
      chrome().identity_chip_ = CefLabelButton::CreateLabelButton(this, "");
      chrome().identity_chip_->SetID(kBtnSiteInfo);
      chrome().identity_chip_->SetInsets(CefInsets(0, 0, 0, 0));
      chrome().identity_chip_->SetBackgroundColor(color::kPill);
      chrome().identity_chip_->SetMinimumSize(
          CefSize(design::kChipWidth, design::kChipHeight));
      chrome().identity_chip_->SetMaximumSize(
          CefSize(design::kChipWidth, design::kChipHeight));
      chrome().identity_chip_->SetAccessibleName("ONYX RUST");
      auto chip_img = icon::MakeTextImage(
          "ONYX RUST", design::kChipWidth, design::kChipHeight,
          color::kCream, color::kPill, rtl, design::kChipPx,
          icon::kOnyx, color::kAccent, design::kChipHeight / 2,
          color::kChip);
      chrome().identity_chip_->SetImage(CEF_BUTTON_STATE_NORMAL, chip_img);
      chrome().identity_chip_->SetImage(CEF_BUTTON_STATE_HOVERED, chip_img);
      chrome().identity_chip_->SetImage(CEF_BUTTON_STATE_PRESSED, chip_img);
    }
    // TEAM20: درع/نجمة داخل الحبة كريميان كما المعتمدة
    // (نجمتها كريمية) لا ذهبيين، وبلا صندوق ثيم.
    auto shields_in = chrome().MakeChromeIconButton(
        icon::kShield, kBtnShieldsIn,
        rtl ? "الحماية" : "Shields", color::kCream,
        design::kLocationButtonWidth, design::kLocationRowHeight,
        design::kLocationGlyph, color::kPill, color::kChromeHover);
    chrome().star_btn_ = chrome().MakeChromeIconButton(
        icon::kStar, kBtnStar,
        rtl ? "إضافة إشارة" : "Bookmark this tab", color::kCream,
        design::kLocationButtonWidth, design::kLocationRowHeight,
        design::kLocationGlyph, color::kPill, color::kChromeHover);
    // ترتيب منطقي: [حشو][شريحة/قفل][نص][درع][نجمة]
    // [حشو] داخل الوسط؛ ينعكس في RTL فالشريحة يمينًا
    // والدرع/النجمة يسارًا. الطرفان فيزيائيان متناظران.
    std::vector<CefRefPtr<CefView>> parts = {
        pad(8), chrome().identity_chip_, chrome().site_info_btn_, chrome().omnibox_,
        shields_in, chrome().star_btn_, pad(8)};
    if (rtl) std::reverse(parts.begin(), parts.end());
    for (auto& v : parts) row->AddChildView(v);
    if (row_layout) row_layout->SetFlexForView(chrome().omnibox_, 1);
    // وسط الحبة: حد علوي 1 + حشو 5 + صف 24 + حشو 5 +
    // حد سفلي 1، يتصل حدّاه بحد الطرفين القوسي.
    auto center = CefPanel::CreatePanel(new SizedPanelDelegate(
        omni_center_w, soft::kLocationHeight, color::kPill));
    center->SetBackgroundColor(color::kPill);
    CefBoxLayoutSettings cvs;
    cvs.horizontal = false;
    cvs.inside_border_horizontal_spacing = 0;
    cvs.inside_border_vertical_spacing = 0;
    cvs.between_child_spacing = 0;
    center->SetToBoxLayout(cvs);
    auto center_piece = [&](int h, cef_color_t c) {
      auto piece = CefPanel::CreatePanel(
          new SizedPanelDelegate(omni_center_w, h, c));
      piece->SetBackgroundColor(c);
      return piece;
    };
    // غور الحبة: ظل داخلي علوي وتدرجها الرأسي.
    const int pill_pad =
        (design::kLocationHeight - design::kLocationRowHeight) / 2;
    center->AddChildView(center_piece(2, color::kPillShadow));
    center->AddChildView(center_piece(pill_pad - 2, color::kPill));
    center->AddChildView(row);
    center->AddChildView(center_piece(pill_pad - 1, color::kPill));
    center->AddChildView(center_piece(1, color::kPillLight));
    auto cap = [&](int x_offset) {
      auto columns = soft::TileColumns(
          soft::kLocationCapWidth, soft::kLocationHeight,
          [&](double x, double y) {
            auto c = soft::PillSurfaceColor(x + x_offset, y,
                                            chrome().omnibox_width_);
            return std::pair{c, c};
          });
      return MakeSoftTile(columns, soft::kLocationHeight).panel;
    };
    chrome().omnibox_panel_->AddChildView(cap(0));
    chrome().omnibox_panel_->AddChildView(center);
    chrome().omnibox_panel_->AddChildView(
        cap(chrome().omnibox_width_ - soft::kLocationCapWidth));
    if (omni_layout) omni_layout->SetFlexForView(center, 1);
    Log("TEAM28_UI_CLEAN",
        "strip=92 tab=74 radius=22 toolbar=98 pill=70 "
        "chip=164x52 buttons=55 glyph=34 stroke=2.2 "
        "source=abdullah-code");
  }
  // TEAM11: فاصلان متساويان حول العنوان فيتوسّط بهامش
  // Brave النسبي؛ فاصل واحد كان يرمي كل الفراغ جهة
  // واحدة ويزحم الجهة الأخرى (لقطات TEAM10).
  auto bar_spacer_a = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, AppearanceColor(AppearancePalette().toolbar)));
  bar_spacer_a->SetBackgroundColor(AppearanceColor(AppearancePalette().toolbar));
  auto bar_spacer_b = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, AppearanceColor(AppearancePalette().toolbar)));
  bar_spacer_b->SetBackgroundColor(AppearanceColor(AppearancePalette().toolbar));

  // TEAM17: عدّاد Shields الخارجي كما الهدف (درع+
  // عدد) ثم التلات زراير الجانبية: إضافات (puzzle)،
  // لوحة جانبية (أعمدة)، بروفايل (دائرة ذهبية) قبل
  // القائمة؛ محفظة/Leo بين اللوحة والبروفايل بترتيب
  // Brave (جانبي ثم محفظة ثم Leo ثم قائمة). كلها
  // 28×28 بأيقونة 20 (layout_constants).
  // TEAM18: عنقود يمين الصورة (مرآته يسارًا في RTL):
  // أزرار 32 بأيقونة 18 كريمية مراكزها كل 36؛ خدماتنا
  // بهويتنا (Shields/إضافات/جانبي/محفظة/Leo/بروفايل).
  // TEAM22: درع+عدّاد صورة مرسومة بخلفية التولبار؛
  // زر النص+الأيقونة كان خانة ثيم مستطيلة.
  chrome().shields_btn_ = chrome().MakeButton("", kBtnShields,
                            design::kToolbarButtonWidth, AppearanceColor(AppearancePalette().toolbar),
                            color::kCream);
  chrome().shields_btn_->SetMinimumSize(CefSize(
      design::kToolbarButtonWidth, design::kToolbarButtonHeight));
  chrome().shields_btn_->SetMaximumSize(CefSize(
      design::kToolbarButtonWidth, design::kToolbarButtonHeight));
  chrome().shields_btn_->SetAccessibleName(rtl ? "الحماية" : "Shields");
  {
    // TEAM26 قص المرجع: درع صِرف بلا عدّاد (العدّاد
    // على الإضافات)، وعدد الحجب في الاسم الميسّر.
    const cef_color_t bg =
        color::FromRgb(design::ToolbarColorAt(0.27));
    auto img = icon::MakeRect(
        icon::kShield, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg);
    auto img_hover = icon::MakeRect(
        icon::kShield, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg, color::kChromeHover);
    chrome().shields_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    chrome().shields_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    chrome().shields_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }
  chrome().extensions_btn_ = mirror_btn(icon::kPuzzle, kBtnExtensions,
                               rtl ? "الإضافات" : "Extensions",
                               color::kCream, 0.23);
  {
    // TEAM26: شارة 0 أسفل الإضافات كما قص المرجع.
    const cef_color_t bg =
        color::FromRgb(design::ToolbarColorAt(0.23));
    auto img = icon::MakeTextImage(
        "0", design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, color::kCream, bg, rtl, 13,
        icon::kPuzzle, color::kCream);
    auto img_hover = icon::MakeTextImage(
        "0", design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, color::kCream, bg, rtl, 13,
        icon::kPuzzle, color::kCream, 0, 0, color::kChromeHover);
    chrome().extensions_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    chrome().extensions_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    chrome().extensions_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }
  auto sidebar_btn = mirror_btn(icon::kSidebarBars, kBtnSidebarToggle,
                                rtl ? "القارئ" : "Reader",
                                color::kCream, 0.19);
  chrome().wallet_btn_ = mirror_btn(icon::kWallet, kBtnWallet,
                           rtl ? "المحفظة" : "Wallet", color::kCream, 0.15);
  chrome().leo_btn_ = mirror_btn(icon::kLeo, kBtnLeo, rtl ? "مساعد ONYX" : "ONYX assistant", color::kAccent, 0.11);
  chrome().profile_btn_ = mirror_btn(icon::kProfile, kBtnProfile,
                            rtl ? "البروفايل" : "Profile", color::kCream, 0.06);
  chrome().menu_btn_ = CefMenuButton::CreateMenuButton(this, "");
  chrome().menu_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  chrome().menu_btn_->SetAccessibleName(rtl ? "القائمة الرئيسية" : "Main menu");
  chrome().menu_btn_->SetBackgroundColor(AppearanceColor(AppearancePalette().toolbar));
  chrome().menu_btn_->SetEnabledTextColors(color::kCream);
  chrome().menu_btn_->SetMinimumSize(CefSize(design::kToolbarButtonWidth,
                                    design::kToolbarButtonHeight));
  chrome().menu_btn_->SetMaximumSize(CefSize(design::kToolbarButtonWidth,
                                    design::kToolbarButtonHeight));
  {
    // TEAM20: قائمة ⋮ عمودية كما المعتمدة، كاملة الخلفية.
    const cef_color_t bg =
        color::FromRgb(design::ToolbarColorAt(0.02));
    auto img = icon::MakeRect(
        icon::kMenu, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg);
    auto img_hover = icon::MakeRect(
        icon::kMenu, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg, color::kChromeHover);
    chrome().menu_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    chrome().menu_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    chrome().menu_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }

  std::vector<CefRefPtr<CefView>> bar_views = {
      chrome().vertical_btn_, chrome().back_btn_, chrome().forward_btn_, reload_btn, chrome().home_btn_,
      bar_spacer_a, chrome().omnibox_panel_, bar_spacer_b, chrome().shields_btn_,
      chrome().extensions_btn_, sidebar_btn, chrome().wallet_btn_, chrome().leo_btn_, chrome().profile_btn_,
      chrome().menu_btn_};
  if (rtl) std::reverse(bar_views.begin(), bar_views.end());
  for (auto& v : bar_views) chrome().toolbar_->AddChildView(v);
  bar_layout->SetFlexForView(bar_spacer_a, 1);
  bar_layout->SetFlexForView(bar_spacer_b, 1);
  // TEAM28: لا AddChildView — التولبار الظاهر في
  // صفحة الكروم؛ هذا هيكل منطق/منبثقات فقط.
  chrome().ApplyToolbarCluster(g_opt.width);

  // شريط الإشارات (يظهر على صفحة البداية افتراضيًا كمنطق النواة).
  strip().bookmarks_bar_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      0, layout::kBookmarksBarHeight, AppearanceColor(AppearancePalette().bookmarks_bg)));
  strip().bookmarks_bar_->SetBackgroundColor(AppearanceColor(AppearancePalette().bookmarks_bg));
  CefBoxLayoutSettings bm_settings;
  bm_settings.horizontal = true;
  bm_settings.inside_border_horizontal_spacing = 8;
  bm_settings.inside_border_vertical_spacing = 0;
  bm_settings.between_child_spacing = 4;
  bm_settings.minimum_cross_axis_size = layout::kBookmarksBarHeight;
  strip().bookmarks_bar_->SetToBoxLayout(bm_settings);
  strip().RebuildBookmarksBar();
  strip().RebuildSidebar();

  // منطقة الصفحة: عروض المتصفح مكدسة، النشط فقط ظاهر.
  content_ = CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, AppearanceColor(AppearancePalette().bg)));
  content_->SetBackgroundColor(AppearanceColor(AppearancePalette().bg));
  content_->SetToFillLayout();
  // EXT-002: Chrome view يُنشأ كسولًا عند أول إظهار
  // (إنشاؤه قبل إظهار النافذة لا ينشئ متصفحًا أبدًا،
  // مثبت InstaBox2).
  // WAVE12-CHROME: شريط الإشارات بعرض النافذة تحت
  // التولبار كما Brave، والسكة أسفله في نهاية الاتجاه
  // (يمينًا EN، يسارًا AR) لا يسارًا دائمًا.
  main_column->AddChildView(strip().bookmarks_bar_);
  auto content_row =
      CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, AppearanceColor(AppearancePalette().bg)));
  strip().content_row_ = content_row;  // WAVE13-UI
  content_row->SetBackgroundColor(AppearanceColor(AppearancePalette().bg));
  CefBoxLayoutSettings cr_settings;
  cr_settings.horizontal = true;
  cr_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
  auto cr_layout = content_row->SetToBoxLayout(cr_settings);
  strip().BuildSidebarPanel();  // FIX-C لوحة Leo/Talk/Wallet
  if (rtl) {
    content_row->AddChildView(strip().sidebar_wrap_);
    content_row->AddChildView(strip().sidebar_panel_);
    content_row->AddChildView(content_);
  } else {
    content_row->AddChildView(content_);
    content_row->AddChildView(strip().sidebar_panel_);
    content_row->AddChildView(strip().sidebar_wrap_);
  }
  if (cr_layout) {
    cr_layout->SetFlexForView(strip().sidebar_wrap_, 0);
    cr_layout->SetFlexForView(strip().sidebar_panel_, 0);
    cr_layout->SetFlexForView(content_, 1);
  }
  main_column->AddChildView(content_row);
  main_layout->SetFlexForView(content_row, 1);

  // اختصارات لوحة المفاتيح على مستوى النافذة.
  window->SetAccelerator(kAccelNewTab, 'T', false, true, false, true);
  window->SetAccelerator(kAccelCloseTab, 'W', false, true, false, true);
  window->SetAccelerator(kAccelOmnibox, 'L', false, true, false, true);
  window->SetAccelerator(kAccelReload, 'R', false, true, false, true);
  window->SetAccelerator(kAccelFind, 'F', false, true, false, true);
  window->SetAccelerator(kAccelReopen, 'T', true, true, false, true);
  window->SetAccelerator(kAccelPrint, 'P', false, true, false, true);

  history().LoadHistory();
  // تفضيلات كروم محفوظة تُستعاد عند الإقلاع كما Brave.
  if (g_profile.vertical_tabs) {
    strip().vertical_tabs_ = true;
    strip().vtab_panel_->SetVisible(true);
    strip().tab_strip_->SetVisible(false);
  }
  {
    // WAVE15-UI: استعادة الوضع الثلاثي عند الإقلاع (قبل:
    // sidebar_on وحده فتظهر autohide دائمًا بعد إعادة
    // التشغيل). سطر الوضع يغلب، وغيابه يرجع للمفتاح.
    // CUSR-01/02: حقل صريح بهجرة LoadProfile وافتراضي
    // Brave stable off للطازج.
    strip().SetSidebarMode(g_profile.sidebar_mode, false);
  }
  if (initial_urls_.empty()) initial_urls_.push_back({"onyx://newtab", "", false, false});
  // النافذة تظهر بأول تبويب فورًا وبقية التبويبات بعدها، حتى لا
  // يحبس إنشاء متصفحات كثيرة أول رسم (قياس 10 تبويبات أظهر ذلك).
  tabs().OpenTab(initial_urls_[0].url, false, initial_urls_[0].pinned,
          initial_urls_[0].suspended, initial_urls_[0].title,
          initial_urls_[0].group_id, initial_urls_[0].group_name,
          initial_urls_[0].muted, initial_urls_[0].group_color,
          initial_urls_[0].nav);
  tabs().ActivateTab(0);
  window->ThemeChanged();
  const bool visible_before_show = window->IsVisible();
  window->Show();
  bool visible_after_show = window->IsVisible();
#ifdef _WIN32
  // REL-008: على Windows CEF Alloy قد يبقى HWND بلا
  // WS_VISIBLE رغم Show() عند الإطلاق العادي (مقاس على
  // جهاز عبد الله: visible=false وstyle بلا 0x10000000).
  // الإظهار الأصلي احتياط مشروط بعدم الظهور فقط، حتى
  // لا يتغير سلوك نافذة ظاهرة أو Linux.
  if (!visible_after_show) {
    if (HWND hwnd = static_cast<HWND>(window->GetWindowHandle())) {
      ShowWindow(hwnd, SW_SHOWNORMAL);
      SetForegroundWindow(hwnd);
      visible_after_show = IsWindowVisible(hwnd) != FALSE;
      if (visible_after_show) {
        // REL-008.1: النافذة أُنشئت مخفية، فأول إطار
        // BrowserView (كروم/محتوى) قد لا يُبطل رسمه
        // بالإظهار الأصلي وحده؛ bookmarks الأصلية
        // ترسم وحدها. تغيير حدود فعلي + رجوع يجبر
        // CEF على layout/resize/paint بلا تغيير حجم
        // نهائي، ثم إبطال صريح للعروض الثلاثة.
        const CefRect bounds = window->GetBounds();
        window->SetBounds(
            CefRect(bounds.x, bounds.y, bounds.width + 1, bounds.height));
        window->Layout();
        window->SetBounds(bounds);
        window->InvalidateLayout();
        window->Layout();
        if (chrome().chrome_view_) {
          chrome().chrome_view_->InvalidateLayout();
          if (auto browser = chrome().chrome_view_->GetBrowser()) {
            browser->GetHost()->WasResized();
            browser->GetHost()->Invalidate(PET_VIEW);
          }
        }
        if (content_) content_->InvalidateLayout();
        for (auto& tab : tabs().tabs_) {
          if (!tab.view || !tab.view->IsVisible()) continue;
          tab.view->InvalidateLayout();
          if (auto browser = tab.view->GetBrowser()) {
            browser->GetHost()->WasResized();
            browser->GetHost()->Invalidate(PET_VIEW);
          }
        }
        const CefRect after = window->GetBounds();
        Log("WINDOW_FIRST_RENDER_INVALIDATED",
            "bounds=" + std::to_string(after.x) + "," +
                std::to_string(after.y) + "," +
                std::to_string(after.width) + "x" +
                std::to_string(after.height));
      }
    }
  }
#endif
  Log("WINDOW_VISIBILITY",
      std::string("before=") + (visible_before_show ? "1" : "0") +
          " after=" + (visible_after_show ? "1" : "0"));
  if (visible_after_show) window->Activate();
  if (initial_urls_.size() > 1) {
    tabs().pending_deferred_tabs_.assign(initial_urls_.begin() + 1,
                                  initial_urls_.end());
    // SOAK-04: فتح كل التبويبات المؤجلة في مهمة UI واحدة
    // حبس خيط الواجهة دقائق تحت الحمل (أول نبض صفحة بعد
    // 222 ثانية في ثبات 24 تبويبًا، وتعليق لم يبدأ في
    // دورات 16 تبويبًا). الفتح على دفعات صغيرة بمهمات
    // مؤجلة يترك الواجهة تتنفس بين تبويب وآخر.
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->tabs().OpenDeferredTabs(); },
            CefRefPtr<ShellWindow>(this)),
        50);
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce([](CefRefPtr<ShellWindow> self) {
        self->lifecycle().CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(this)),
      1000);
  Log("WINDOW_SHOWN", "tabs=" + std::to_string(tabs().tabs_.size()) +
                          (private_window_ ? " private" : ""));
  // TEAM9: نبضة أسطح المضيف واستطلاع سحب الماوس.
  page().HostSurfaceTick();
  tabs().StartTabDragPoll();
  if (g_opt.activate_after_seconds > 0 && g_opt.activate_index >= 0) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, int idx) {
              if (self->closing_) return;  // H1
              Log("ACTIVATE_TAB_TEST", std::to_string(idx));
              self->tabs().ActivateTab(static_cast<size_t>(idx));
            },
            CefRefPtr<ShellWindow>(this), g_opt.activate_index),
        g_opt.activate_after_seconds * 1000);
  }
  if (g_opt.navigate_after_seconds > 0 && !g_opt.navigate_after_url.empty()) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::string url) {
              if (self->closing_) return;  // H1
              Log("NAVIGATE_AFTER_TEST", SafeUrlForLog(url));  // WSJR-06
              // S7-03: حاكِ كتابة يدوية في شريط العنوان
              // (نص + تركيز) ثم Enter عبر NavigateActive،
              // حتى يثبت الاختبار نزع السر من الشريط نفسه.
              if (self->chrome().omnibox_) {
                self->chrome().omnibox_->RequestFocus();
                self->chrome().omnibox_->SetText(url);
              }
              self->chrome().NavigateActive(url);
              if (auto browser = self->tabs().ActiveBrowser())
                browser->GetHost()->SetFocus(true);
            },
            CefRefPtr<ShellWindow>(this), g_opt.navigate_after_url),
        g_opt.navigate_after_seconds * 1000);
  }
  if (g_opt.extract_after_seconds > 0 && !g_opt.extract_kind.empty()) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::string kind,
               std::string page) {
              if (!self->closing_)  // H1
                self->fetch().ExtractActivePage(kind, page);
            },
            CefRefPtr<ShellWindow>(this), g_opt.extract_kind,
            g_opt.extract_page),
        g_opt.extract_after_seconds * 1000);
  }
  if (g_opt.hold_seconds > 0) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->CloseWindow(); },
            CefRefPtr<ShellWindow>(this)),
        g_opt.hold_seconds * 1000);
  }
  for (const auto& scheduled : g_opt.actions_after) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::string action,
               std::string arg) {
              if (!self->closing_) self->session().RunTestAction(action, arg);  // H1
            },
            CefRefPtr<ShellWindow>(this), std::get<1>(scheduled),
            std::get<2>(scheduled)),
        std::get<0>(scheduled) * 1000);
  }
}
bool ShellWindow::CanClose(CefRefPtr<CefWindow>) {
  // TABR-09/SUSP-06: إغلاق من مدير النوافذ لا يتجاوز
  // حفظ الجلسة النهائي؛ نبدأ CloseWindow (حفظ+تدمير
  // متصفحات) ونرفض الإغلاق الفوري، وCloseWindow نفسه
  // يغلق بعد الحفظ فيمر من هنا بـclose_final_.
  if (close_final_) return true;
  if (!closing_) {
    Log("WINDOW_CLOSE_VIA_WM", "deferring-to-save-session");
    CloseWindow();
  }
  return close_final_;
}
void ShellWindow::OnWindowDestroyed(CefRefPtr<CefWindow>) {
  onyx_ext::ClearImmediateWindowHandler(this);
  // TABR-09/SUSP-07: هدم بلا CloseWindow (مسار نظام/
  // انهيار واجهة) لا يفقد الجلسة صامتًا؛ حفظ أخير
  // بالمرآة الموجودة، وخاصة لا تحفظ أبدًا.
  if (!session().session_saved_final_ && !private_window_ && !tabs().tabs_.empty()) {
    session().SaveSession(true);
    session().session_saved_final_ = true;
    Log("SESSION_SAVED_ON_DESTROY", "tabs=" +
        std::to_string(tabs().tabs_.size()));
  }
  closing_ = true;  // SOAK-04: لا مهام مؤجلة تفتح/تعلّق بعد التدمير
  // H1: نافذة مدمرة لا تُستطلع ولا تُلمس بعدها أبدًا؛
  // في عملية بنافذتين كان PollTabDrag يستدعي
  // GetBoundsInScreen على نافذة ميتة 33 مرة/ثانية طوال
  // حياة العملية (فئة SIGSEGV خروج -11 + حرق CPU).
  window_ = nullptr;
  tabs().drag_polling_ = false;
  tabs().drag_button_down_ = false;
  tabs().drag_active_ = false;
  tabs().drag_from_ = -1;
  strip().pill_bgs_.clear();
  strip().pill_hover_panels_.clear();
  strip().pill_hover_btns_.clear();
  strip().pill_corner_btns_.clear();
  strip().pill_btn_images_.clear();
  strip().pill_wing_segments_.clear();  // TEAM21
  tabs().tab_pills_.clear();
  chrome().coalesce_strip_ = chrome().coalesce_chrome_ = chrome().coalesce_session_ = false;
  // wave9-C: إغلاق نافذة فعلي قبل عزل حالة الخاصة
  // أدناه؛ آخر نافذة تغلق خدمة واجهة البروفايل.
  LinkedCratesEvent(
      "window-closed",
      std::string(private_window_ ? "1" : "0") + "\t" +
          std::to_string(g_windows_open > 0 ? g_windows_open - 1 : 0) +
          "\t" + std::to_string(tabs().tabs_.size()));
  if (private_window_ && !private_dir_.empty()) {
    bool removed = RemovePrivateTree(private_dir_);
    Log("PRIVATE_DIR_REMOVED", removed ? "ok=1" : "ok=0");
    private_dir_.clear();
    // TF-08: عزل حالة التكامل العابرة فلا تحكم حالة
    // الخاصة بروفايلًا لاحقًا في العملية نفسها.
    onyx_link_reset_transient_state();
    Log("LINK_TRANSIENT_STATE_RESET", "private-window-closed");
  }
  --g_windows_open;
  Log("WINDOW_DESTROYED", "open=" + std::to_string(g_windows_open));
  // EXT-TITLE: آخر نافذة رئيسية تغلق نافذة
  // الإضافات الأصلية المخفية تدميرًا حقيقيًا،
  // وحلقة الرسائل تنتهي عند تدميرها؛ بلا ذلك
  // يعلّق CefShutdown على متصفحها الحي.
  if (g_windows_open <= 0 &&
      !onyx_ext::CloseExtWindowForShutdown())
    CefQuitMessageLoop();
}
void ShellWindow::CloseWindow() {
  closing_ = true;  // SOAK-04: أوقف الفتح المتدرج قبل حفظ الجلسة
  // H4: عدّادات محجوب/ترقية مجمّعة تُكتب قبل الإغلاق
  // فلا تضيع بانتظار دفعة التجميع المحروسة بالإغلاق.
  if (chrome().profile_counters_dirty_) {
    chrome().profile_counters_dirty_ = false;
    if (!private_window_) SaveProfileNow();
  }
  Log("COALESCED_UI", "requests=" + std::to_string(chrome().coalesced_requests_) +
                          " flushes=" + std::to_string(chrome().coalesced_flushes_));
  // TABSTATE: لقطة أخيرة لكل تبويب حي قبل الحفظ.
  for (auto& tab : tabs().tabs_) lifecycle().CaptureNavState(tab, true);
  // TABR-04: حفظ قبل وصول اللقطات يفقد أحدث سجل/POST؛
  // انتظرها بمحاولات محدودة (10×300ms) ثم احفظ
  // بالمرآة الموجودة معلنًا بدل حبس الإغلاق.
  bool nav_pending = false;
  for (auto& tab : tabs().tabs_)
    nav_pending = nav_pending || tab.nav_snapshot_pending_gen != 0;
  if (nav_pending && session().close_nav_attempts_ < 10 && !close_final_) {
    ++session().close_nav_attempts_;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          self->CloseWindow();
        }, CefRefPtr<ShellWindow>(this)),
        300);
    return;
  }
  if (nav_pending)
    Log("SESSION_SAVE_NAV_PENDING", "attempts=" +
        std::to_string(session().close_nav_attempts_));
  session().SaveSession(true);  // إغلاق نظيف: لا تقرير عطل عند الإقلاع التالي
  session().session_saved_final_ = true;
  close_final_ = true;
  RemovePlayerFile(DataDir());  // S7-01: لا ملف مشغل يبقى في البروفايل
  for (auto& tab : tabs().tabs_) tabs().DestroyTabBrowser(tab);  // HARD-01
  if (window_) window_->Close();
}
std::string ChromeController::DisplayUrl(const Tab& tab) {
  if (tab.url == "onyx://leo") return "onyx://assistant";
  return tab.url.rfind("onyx://", 0) == 0 ? SafeInternalTabUrl(tab.url)
                                         : tab.url;
}


// TF-02: تسجيل مشاهدة NTP عبر LinkRuntime — مسار واحد
// لفتح تبويب جديد (OpenTab: زر/قائمة/اختصار/إقلاع) وللتنقّل
// إلى onyx://newtab داخل تبويب قائم (LoadIntoTab)، فلا
// يتجاوز فتحٌ فعلي العدّادَ وتدوير الخلفية. خاصة لا تكتب
// عدّادات العادية. يُستدعى قبل StartPageHtml حتى تُعرض
// الخلفية الجديدة نفسها.
void RegisterNewTabView(bool private_window) {
  if (private_window) return;
  long long views = g_profile.ntp_views;
  int bg = onyx_link_new_tab(
      g_profile.ntp_views, g_profile.background_index,
      static_cast<long long>(
          std::chrono::duration_cast<std::chrono::microseconds>(
              std::chrono::system_clock::now().time_since_epoch())
              .count()),
      &views);
  g_profile.ntp_views = views;
  g_profile.background_index = bg;
  SaveProfileNow();
}
void TabController::LoadIntoTab(Tab& tab, const std::string& url_in) {
  // CORE-CUSTOMIZE-NEXT: shows=homepage كما
  // NewTabShowsNavigationThrottle: تنقل NTP عادي صافٍ
  // يحوَّل للرئيسية المخصصة؛ query فعل/تحرير/ضبط لا
  // يحوَّل حتى لا تنكسر أفعال التخصيص، وخاصة لا ترث.
  std::string url = url_in;
  if (url == "onyx://newtab") {
    std::string home = onyx::NewTabHomepageUrl(
        g_profile, host_->private_window_);
    if (!home.empty()) {
      Log("NTP_HOMEPAGE_REDIRECT", SafeUrlForLog(home));
      url = home;
    }
  }
  tab.has_pending_scroll = false;  // TABSTATE: تنقّل جديد يلغي الاستعادة
  // S7-03: query الفعل (قد تحمل سرًا) لا تبقى في عنوان
  // التبويب ولا الجلسة ولا شريط العنوان.
  tab.url = url.rfind("onyx://", 0) == 0 ? SafeInternalTabUrl(url) : url;
  if (url.rfind("onyx://playlist?play=", 0) == 0) {
    tab.player_clicks = 0;
    tab.last_player_click_s = -1e9;
  }
  std::string load = url;
  if (url == "onyx://newtab" || url.rfind("onyx://newtab?", 0) == 0) {
    tab.title = InternalTabTitle("newtab");  // VIS2FR-09
    auto params = onyx::QueryParams(url);
    int edit_index = params.count("edit") ? std::atoi(params["edit"].c_str())
                                          : -2;
    if (params.count("action")) {
      if (host_->private_window_)
        Log("PRIVATE_SETTING_BLOCKED", "newtab-action");
      else
        host_->page().HandleNewTabAction(params);
    } else if (edit_index == -2) {
      RegisterNewTabView(host_->private_window_);  // TF-02
    }
    load = DataUrl(StartPageHtml(g_blocked_total, edit_index, host_->private_window_));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    std::string prev_title = tab.title;
    tab.title = InternalTabTitle(page);
    // MTR-05: فعل مكتوب/متنقّل إليه على customize/settings
    // (bg-next/تراجع حجب) يُنفذ كروابط الصفحة؛ روابط الصفحة
    // نفسها تمر HandleInternalUrl أولًا فلا ازدواج.
    if ((page == "customize" || page == "settings") &&
        url.find("action=") != std::string::npos) {
      auto params = onyx::QueryParams(url);
      if (host_->private_window_)
        Log("PRIVATE_SETTING_BLOCKED", page + "-action");
      else if (host_->page().HandleNewTabAction(params))
        SaveProfileNow();
    }
    if (IsHostPage(page)) {
      load = DataUrl(HostPageHtml(page, host_->private_window_));
    } else if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      // فعل من شريط العنوان/رابط ابتدائي (فعل مستخدم) يُنفذ
      // هنا؛ روابط الصفحات الداخلية تمر OnBeforeBrowse أولًا
      // فلا ازدواج. روابط الويب محظورة أصلًا (S23-01).
      if (query.find("action=") != std::string::npos) {
        auto params = onyx::QueryParams(url);
        // S6-09: أفعال reliability من شريط العنوان/رابط
        // ابتدائي تعمل كروابط الصفحة نفسها (HandleInternalUrl).
        // اسم PDF من عنوان الصفحة المطبوعة لا من reliability.
        if (page == "reliability" && params["action"] == "print-pdf") {
          tab.title = prev_title;
          host_->page().PrintActive(true);
          tab.title = page;
        }
        if (page == "reliability" &&
            params["action"] == "suspend-inactive")
          host_->lifecycle().SuspendInactive(true);
        if (page == "downloads") host_->downloads().DownloadControl(params);
        std::string aq = host_->private_window_ ? query + "&private=1" : query;
        Stage45Action(page, aq, host_->DataDir());
        if (IsStage7Page(page))
          host_->fetch().StartStage7Fetch(page, aq, tab.browser_id);
        if (page == "clear-data") ClearHostData(params, host_->RequestContext());
        if (page == "permissions")
          SyncPermissionContentSettings(host_->RequestContext(), host_->DataDir());
      }
      // FIX-A: onyx://search?q= بحث صريح يذهب لمحرك
      // البحث المختار مباشرة (عادية وخاصة)، لا صفحة
      // بحث داخلية غريبة ولا خدمة بحث تعترضه. بلا
      // محرك مختار يبقى على صفحة البحث الداخلية
      // بملاحظة الاختيار. Talk/حساب قرار صفحة علوي
      // تلقائي مسجل ببوابته كما كان.
      bool cef_remote_search = false;
      if (page == "search" && query.find("action=") == std::string::npos) {
        auto params = onyx::QueryParams(url);
        if (params.count("q") && !params["q"].empty()) {
          std::string engine_url = ChosenSearchUrl(params["q"]);
          if (!engine_url.empty()) {
            load = engine_url;
            tab.url = load;
            tab.title = "search";
            cef_remote_search = true;
            Log("SEARCH_CHOSEN_ENGINE", g_profile.search_engine);
          }
        }
      } else if (page == "talk") {
        CefServiceEvent("talk-decide",
                        host_->DataDir() + "\t" +
                            (host_->private_window_ ? "1" : "0") +
                            "\t0\tsurface");
      } else if (page == "account") {
        CefServiceEvent("account-decide",
                        host_->DataDir() + "\t" +
                            (host_->private_window_ ? "1" : "0") +
                            "\t1\tpage");
      }
      if (!cef_remote_search) {
        std::string render_query = host_->private_window_
                                       ? (query.empty() ? "private=1"
                                                        : query + "&private=1")
                                       : query;
        load = InternalLoadUrl(page, query, host_->DataDir(),
                               Stage45PageHtml(page, render_query, host_->DataDir()));
      }
    } else {
      // إعدادات مكتوبة في شريط العنوان مع set=: تُطبق هنا
      // (روابط الصفحة نفسها تمر HandleInternalUrl أولًا).
      auto params = onyx::QueryParams(url);
      if (page == "settings" && params.count("set")) {
        if (host_->private_window_) {
          Log("PRIVATE_SETTING_BLOCKED", params["set"]);
        } else {
          size_t colon = params["set"].find(':');
          host_->page().ApplySetting(params["set"].substr(0, colon),
                       colon == std::string::npos
                           ? ""
                           : params["set"].substr(colon + 1));
        }
      }
      // MTR-03: قسم/تمرير صريحان في الرابط يحدّثان حالة
      // التبويب؛ غيابهما يبقي آخر قسم (حفظ ضابط يعيد
      // التحميل بلا query فلا يقفز لـ«الخطوات الأولى»).
      if (page == "settings" && params.count("sec")) {
        tab.settings_section =
            NormalizeSettingsSection(params["sec"]);
        tab.settings_scroll =
            NormalizeSettingsScroll(params.count("scroll")
                                        ? params["scroll"]
                                        : "");
      }
      Log("SETTINGS_RENDER",
          "sec=" + tab.settings_section +
              " scroll=" + std::to_string(tab.settings_scroll));
      load = DataUrl(InternalPageHtml(
          "Settings", host_->history().history_,
          host_->strip().bookmarks_bar_on_, tab.settings_section,
          tab.settings_scroll, host_->private_window_));
    }
  }
  if (tab.view && tab.view->GetBrowser()) {
    tab.view->GetBrowser()->GetMainFrame()->LoadURL(load);
  }
  // VIS2FR-09: عنوان داخلي حي قابل للفحص لكل slug.
  if (tab.url.rfind("onyx://", 0) == 0)
    Log("INTERNAL_TAB_TITLE",
        "page=" + tab.url.substr(7) + " title=" + tab.title);
  host_->chrome().RefreshChrome();
  host_->session().SaveSession();
}
std::string TabController::LoadUrlFor(const std::string& url,
                                      const std::string& settings_section,
                                      int settings_scroll) {
  if (url == "onyx://newtab") return DataUrl(StartPageHtml(g_blocked_total, -2, host_->private_window_));
  if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(
        7, url.find('?') == std::string::npos ? std::string::npos
                                              : url.find('?') - 7);
    if (IsHostPage(page)) return DataUrl(HostPageHtml(page, host_->private_window_));
    if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      std::string render_query = host_->private_window_
                                     ? (query.empty() ? "private=1"
                                                      : query + "&private=1")
                                     : query;
      return InternalLoadUrl(page, query, host_->DataDir(),
                             Stage45PageHtml(page, render_query, host_->DataDir()));
    }
    return DataUrl(InternalPageHtml(
        "Settings", host_->history().history_,
        host_->strip().bookmarks_bar_on_, settings_section,
        settings_scroll, host_->private_window_));
  }
  return url;
}
void TabController::OpenTab(const std::string& url_in, bool activate,
                          bool pinned, bool suspended,
                          const std::string& title_in, int group_id,
                          const std::string& group_name, bool muted,
                          int group_color, const TabNavState& nav_in) {
  std::string url = url_in;
  if (url == "onyx://newtab") {
    std::string home = onyx::NewTabHomepageUrl(
        g_profile, host_->private_window_);
    if (!home.empty()) {
      Log("NTP_HOMEPAGE_REDIRECT", SafeUrlForLog(home));
      url = home;
    }
  }
  if (url.rfind("onyx://", 0) == 0 && url.find('?') != std::string::npos) {
    // أفعال داخلية في رابط ابتدائي تُطبق قبل العرض
    auto params = onyx::QueryParams(url);
    if (params.count("set") && host_->private_window_) {
      Log("PRIVATE_SETTING_BLOCKED", params["set"]);
    } else if (params.count("set")) {
      size_t colon = params["set"].find(':');
      host_->page().ApplySetting(params["set"].substr(0, colon),
                   colon == std::string::npos
                       ? ""
                       : params["set"].substr(colon + 1));
    }
    if (params.count("action") && !host_->private_window_ &&
        url.rfind("onyx://newtab?", 0) == 0) {
      host_->page().HandleNewTabAction(params);
    }
    {
      std::string pg = url.substr(7, url.find('?') - 7);
      if (IsInternalPage(pg) && params.count("action")) {
        if (pg == "reliability" && params["action"] == "print-pdf")
          host_->lifecycle().pending_initial_print_ = true;
        if (pg == "reliability" &&
            params["action"] == "suspend-inactive")
          host_->lifecycle().pending_initial_suspend_ = true;
        if (pg == "downloads") host_->downloads().DownloadControl(params);
        Stage45Action(pg, url.substr(url.find('?') + 1) +
                              (host_->private_window_ ? "&private=1" : ""),
                      host_->DataDir());
        if (pg == "clear-data") ClearHostData(params, host_->RequestContext());
        if (pg == "permissions")
          SyncPermissionContentSettings(host_->RequestContext(), host_->DataDir());
      }
    }
    // query العرض (بحث/إظهار) تبقى للعرض؛ query الفعل
    // نُفذت أعلاه ولا تبقى في عنوان التبويب.
    if (!params.count("action")) {
      // احتفظ بالرابط كاملًا للعرض أدناه
    } else {
      url = url.substr(0, url.find('?'));
    }
  }
  Tab tab;
  tab.url = url;
  tab.pinned = pinned;
  tab.group_id = pinned ? 0 : group_id;
  tab.group_name = group_name;
  tab.group_color = group_color;
  tab.muted = muted;
  if (group_id >= next_group_id_) next_group_id_ = group_id + 1;
  tab.suspended = suspended && url.rfind("onyx://", 0) != 0;
  tab.last_active_s = NowS();
  if (!title_in.empty()) tab.title = title_in;
  CefBrowserSettings settings;
  settings.background_color = AppearanceColor(AppearancePalette().bg);
  std::string load = url;
  if (url == "onyx://newtab" || url.rfind("onyx://newtab?", 0) == 0) {
    auto params = onyx::QueryParams(url);
    int edit_index = params.count("edit") ? std::atoi(params["edit"].c_str())
                                          : -2;
    // TF-02: فتح فعلي (زر/قائمة/اختصار/إقلاع) يسجّل
    // المشاهدة كالتنقّل تمامًا؛ فعل query أو تحرير
    // اختصارات لا يعدّ مشاهدة (مرآة LoadIntoTab).
    if (edit_index == -2 &&
        !onyx::QueryParams(url_in).count("action"))
      RegisterNewTabView(host_->private_window_);
    load = DataUrl(StartPageHtml(g_blocked_total, edit_index, host_->private_window_));
    tab.url = "onyx://newtab";
    tab.title = InternalTabTitle("newtab");  // VIS2FR-09
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = InternalTabTitle(page);
    if (IsHostPage(page)) {
      load = DataUrl(HostPageHtml(page, host_->private_window_));
      tab.url = SafeInternalTabUrl(url);
    } else if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      // FIX-A: رابط ابتدائي onyx://search?q= كما
      // LoadIntoTab حرفيًا: محرك البحث المختار مباشرة.
      bool cef_remote_search = false;
      if (page == "search" &&
          query.find("action=") == std::string::npos) {
        auto params = onyx::QueryParams(url);
        if (params.count("q") && !params["q"].empty()) {
          std::string engine_url = ChosenSearchUrl(params["q"]);
          if (!engine_url.empty()) {
            load = engine_url;
            tab.url = load;
            cef_remote_search = true;
            Log("SEARCH_CHOSEN_ENGINE", g_profile.search_engine);
          }
        }
      } else if (page == "talk") {
        CefServiceEvent("talk-decide",
                        host_->DataDir() + "\t" +
                            (host_->private_window_ ? "1" : "0") +
                            "\t0\tsurface");
      } else if (page == "account") {
        CefServiceEvent("account-decide",
                        host_->DataDir() + "\t" +
                            (host_->private_window_ ? "1" : "0") +
                            "\t1\tpage");
      }
      if (!cef_remote_search) {
        std::string render_query = host_->private_window_
                                       ? (query.empty() ? "private=1"
                                                        : query + "&private=1")
                                       : query;
        load = InternalLoadUrl(page, query, host_->DataDir(),
                               Stage45PageHtml(page, render_query, host_->DataDir()));
        tab.url = SafeInternalTabUrl(url);
      }
    } else {
      // MTR-03: رابط ابتدائي بقسم صريح يفتح عليه.
      {
        auto params = onyx::QueryParams(url);
        if (params.count("sec")) {
          tab.settings_section =
              NormalizeSettingsSection(params["sec"]);
          tab.settings_scroll = NormalizeSettingsScroll(
              params.count("scroll") ? params["scroll"] : "");
        }
      }
      Log("SETTINGS_RENDER",
          "sec=" + tab.settings_section +
              " scroll=" + std::to_string(tab.settings_scroll));
      load = DataUrl(InternalPageHtml(
          "Settings", host_->history().history_,
          host_->strip().bookmarks_bar_on_, tab.settings_section,
          tab.settings_scroll, host_->private_window_));
    }
  }
  if (tab.url.rfind("onyx://", 0) == 0)
    tab.url = SafeInternalTabUrl(tab.url);
  // TABSTATE: سجل مستعاد لا يُقبل إلا إن طابق إدخاله
  // الحالي رابط التبويب فعلًا؛ غير ذلك يُسقط كله ويبقى
  // سلوك الرابط وحده كما كان (لا سجل مخترع).
  if (nav_in.index >= 0 &&
      nav_in.index < static_cast<int>(nav_in.entries.size()) &&
      nav_in.entries[nav_in.index].url == tab.url &&
      !nav_in.entries[nav_in.index].post) {
    tab.nav = nav_in;
    tab.nav.base = tab.nav.index;
    tab.nav.slice_len = 1;
    tab.scroll_x = tab.nav.entries[tab.nav.index].scroll_x;
    tab.scroll_y = tab.nav.entries[tab.nav.index].scroll_y;
    if (!tab.suspended) ArmPendingScroll(tab);
    Log("TABSTATE_RESTORED",
        "entries=" + std::to_string(tab.nav.entries.size()) +
            " index=" + std::to_string(tab.nav.index) +
            " scroll_y=" + std::to_string(static_cast<long long>(tab.scroll_y)) +
            (tab.suspended ? " suspended=1" : "") +
            (host_->private_window_ ? " private=1" : ""));
  }
  if (!tab.suspended) {
    tab.view = CefBrowserView::CreateBrowserView(
        host_->client_, load, settings, host_->PrivateExtraInfo(), host_->request_context_, host_);
    tab.view->SetVisible(false);
    host_->content_->AddChildView(tab.view);
    if (tab.view->GetBrowser())
      tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
  }
  if (tab.url.rfind("onyx://", 0) == 0)
    Log("INTERNAL_TAB_TITLE",
        "page=" + tab.url.substr(7) + " title=" + tab.title);
  tabs_.push_back(tab);
  size_t index = tabs_.size() - 1;
  Log(tab.suspended ? "TAB_OPENED_SUSPENDED" : "TAB_OPENED",
      SafeUrlForLog(url) + " count=" + std::to_string(tabs_.size()));
  // wave9-C: تبويب جديد فعلي (كل مسارات OpenTab:
  // زر/قائمة/اختصار/استعادة/رابط) يصل LinkedCrates؛
  // علم صفحة التبويب الجديد وحده يدوّر عدّاد NTP
  // wave6، والرابط نفسه لا يمر.
  LinkedCratesEvent(
      "new-tab",
      std::string(host_->private_window_ ? "1" : "0") + "\t" +
          std::to_string(tabs_.size()) + "\t" +
          (tabs_[index].url == "onyx://newtab" ? "1" : "0") + "\t" +
          (tabs_[index].suspended ? "1" : "0"));
  if (activate) ActivateTab(index);
  if (host_->lifecycle().pending_initial_print_) {
    host_->lifecycle().pending_initial_print_ = false;
    host_->page().PrintActive(true);
  }
  if (host_->lifecycle().pending_initial_suspend_) {
    host_->lifecycle().pending_initial_suspend_ = false;
    host_->lifecycle().SuspendInactive(true);
  }
  if (activate) {
    host_->strip().RebuildTabStrip();
    host_->chrome().RefreshChrome();
    host_->session().SaveSession();
  } else {
    // H4: فتح خلفي/مؤجل (24 تبويبًا عند الإقلاع) كان
    // إعادة بناء شريط + كروم + حفظ جلسة لكل تبويب.
    host_->chrome().RequestCoalescedUi(true, true, true);
  }
  // فعل مرحلة 7 في رابط ابتدائي: ابدأ الجلب بعد وجود التبويب.
  if (url_in.rfind("onyx://", 0) == 0 &&
      url_in.find("action=") != std::string::npos) {
    std::string pg = url_in.substr(7, url_in.find('?') - 7);
    if (IsStage7Page(pg))
      host_->fetch().StartStage7Fetch(pg, url_in.substr(url_in.find('?') + 1) +
                               (host_->private_window_ ? "&private=1" : ""),
                       tabs_[index].browser_id);
  }
}
void TabController::OpenDeferredTabs() {
  // SOAK-04: تبويب واحد كل مهمة مؤجلة (150ms) بدل عاصفة
  // إنشاء متصفحات متزامنة تحبس UI وقياسات التعليق.
  // لا فتح بعد بدء الإغلاق: مهمة مؤجلة متأخرة تحت الحمل
  // كانت تفتح تبويبات في نافذة تُغلق فتسقط العملية
  // (SIGSEGV في دورات فتح/إغلاق)؛ الباقي محفوظ في الجلسة.
  if (host_->closing_) return;
  if (!pending_deferred_tabs_.empty()) {
    InitialTab t = pending_deferred_tabs_.front();
    pending_deferred_tabs_.erase(pending_deferred_tabs_.begin());
    OpenTab(t.url, false, t.pinned, t.suspended, t.title, t.group_id,
            t.group_name, t.muted, t.group_color, t.nav);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->tabs().OpenDeferredTabs(); },
            CefRefPtr<ShellWindow>(host_)),
        150);
    return;
  }
  size_t act =
      g_initial_active > 0 ? static_cast<size_t>(g_initial_active) : 0;
  if (act >= tabs_.size()) act = 0;
  // لا خطف تركيز إن بدّل المستخدم تبويبه أثناء الفتح المتدرج.
  if (act != 0 || active_ == 0) ActivateTab(act);
  Log("TABS_OPENED_DEFERRED", "done");
}

// H4: تجميع أحداث الواجهة/الحفظ عالية التكرار. أول طلب
// يجدول دفعة بعد 250ms؛ طلبات لاحقة داخل النافذة ترفع
// الأعلام فقط. الشريط/الكروم لا يتأخران أكثر من 250ms،
// وحفظ الجلسة النهائي عند الإغلاق فوري في CloseWindow،
// فلا تضيع حالة بانتظار الدفعة.
void ChromeController::RequestCoalescedUi(bool strip, bool chrome,
                                     bool session,
                                     bool profile_counters) {
  if (host_->closing_) return;  // H1
  coalesce_strip_ = coalesce_strip_ || strip;
  coalesce_chrome_ = coalesce_chrome_ || chrome;
  coalesce_session_ = coalesce_session_ || session;
  profile_counters_dirty_ = profile_counters_dirty_ || profile_counters;
  ++coalesced_requests_;
  if (coalesce_flush_pending_) return;
  coalesce_flush_pending_ = true;
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](CefRefPtr<ShellWindow> self) { self->chrome().FlushCoalescedUi(); },
          CefRefPtr<ShellWindow>(host_)),
      250);
}
void ChromeController::FlushCoalescedUi() {
  coalesce_flush_pending_ = false;
  bool strip = coalesce_strip_;
  bool chrome = coalesce_chrome_;
  bool session = coalesce_session_;
  coalesce_strip_ = coalesce_chrome_ = coalesce_session_ = false;
  if (host_->closing_) return;  // H1: CloseWindow حفظ النهائي أصلًا
  ++coalesced_flushes_;
  if (strip) host_->strip().RebuildTabStrip();
  if (chrome) RefreshChrome();
  if (session) host_->session().SaveSession();
  if (profile_counters_dirty_) {
    profile_counters_dirty_ = false;
    if (!host_->private_window_) SaveProfileNow();
  }
}
void TabController::CloseTab(size_t index) {
  if (index >= tabs_.size()) return;
  // TEAM9: أذونات PageClose لأصل التبويب المغلق تموت.
  if (tabs_[index].url.rfind("http", 0) == 0)
    HostSurfaceEvent("page-close", OriginOf(tabs_[index].url));
  if (tabs_[index].url.rfind("data:", 0) != 0)
    closed_tabs_.push_back(
        {tabs_[index].url, tabs_[index].title, tabs_[index].nav});
  if (closed_tabs_.size() > 25)
    closed_tabs_.erase(closed_tabs_.begin(),
                       closed_tabs_.begin() +
                           static_cast<long>(closed_tabs_.size() - 25));
  Tab tab = tabs_[index];
  tabs_.erase(tabs_.begin() + static_cast<long>(index));
  if (index < active_ && active_ > 0) --active_;
  // HARD-01: نفس عيب التعليق كان يبقي متصفح كل تبويب
  // مغلق حيًا حتى هدم النافذة.
  DestroyTabBrowser(tab);
  Log("TAB_CLOSED", "count=" + std::to_string(tabs_.size()));
  // wave9-C: إغلاق تبويب فعلي بعدد ما تبقى.
  LinkedCratesEvent("tab-closed",
                    std::string(host_->private_window_ ? "1" : "0") +
                        "\t" + std::to_string(tabs_.size()));
  if (tabs_.empty()) {
    OpenTab("onyx://newtab", true);
    return;
  }
  if (active_ >= tabs_.size()) active_ = tabs_.size() - 1;
  ActivateTab(active_);
  host_->strip().RebuildTabStrip();
}
void TabController::ActivateTab(size_t index) {
  if (index >= tabs_.size()) return;
  bool activation_changed = active_ != index;
  if (activation_changed) host_->menus().DismissExtPopup("tab-switch");
  if (active_ < tabs_.size() && active_ != index) {
    tabs_[active_].last_active_s = NowS();
    // TABSTATE: قياس تمرير/صوت/نموذج المغادَر فورًا حتى
    // لا يعتمد تعليقه على قياس قديم من زمن نشاطه.
    if (tabs_[active_].url.rfind("http", 0) == 0)
      host_->lifecycle().RequestTabState(tabs_[active_], true);
  }
  active_ = index;
  tabs_[index].last_active_s = NowS();
  if (tabs_[index].suspended) host_->lifecycle().ResumeTab(index);
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].view) tabs_[i].view->SetVisible(i == active_);
  }
  if (host_->ext_view_) host_->ext_view_->SetVisible(false);
  host_->strip().RebuildTabStrip();
  host_->chrome().RefreshChrome();
  if (host_->window_) host_->window_->Layout();
  // wave9-C: تفعيل تبويب مختلف فعلًا (لا إعادة تفعيل
  // النشط نفسه من إعادة بناء الواجهة) يصل LinkedCrates.
  if (activation_changed)
    LinkedCratesEvent(
        "tab-activated",
        std::string(host_->private_window_ ? "1" : "0") + "\t" +
            std::to_string(index) + "\t" +
            std::to_string(tabs_.size()));
}

// HARD-01 (جذر تعليق لا يحرر عملية العرض): CloseBrowser
// وحده لا يدمر متصفحًا مضمّنًا في CefBrowserView داخل
// نافذة متعددة التبويبات؛ DoClose الافتراضي يرجع false
// فيرسل CEF إشعار إغلاق للنافذة العليا ويبقى المتصفح
// (وعملية عرضه وذاكرته) حيًا حتى هدم النافذة — مقاس
// بمجس: BROWSER_CLOSED للمعلَّقة عند تدمير النافذة فقط،
// وعدد العمليات/PSS ثابتان. الإتمام الصحيح حسب ترويسة
// cef_life_span_handler.h: DoClose يهدم تسلسل العرض
// ويرجع true. لا إزالة عرض قبل الإغلاق هنا: الإزالة
// أولًا كانت تخفي العرض فقط وتبقي المتصفح.
void TabController::DestroyTabBrowser(Tab& tab) {
  if (!tab.view) return;
  CefRefPtr<CefBrowserView> view = tab.view;
  tab.view = nullptr;
  tab.browser_id = 0;
  // يُحفظ المرجع حتى DoClose/OnBeforeClose حتى لو وصل
  // الإغلاق غير متزامن، فلا يصطدم باستئناف/إغلاق آخر.
  closing_views_.push_back(view);
  view->SetVisible(false);
  if (view->GetBrowser()) {
    view->GetBrowser()->GetHost()->CloseBrowser(true);
  } else {
    // بلا متصفح أصلًا: اهدم العرض ونظّف مرجعه فورًا.
    if (host_->content_) host_->content_->RemoveChildView(view);
    closing_views_.erase(
        std::remove(closing_views_.begin(), closing_views_.end(), view),
        closing_views_.end());
    Log("BROWSER_DOCLOSE", "id=0 no-browser=1");
  }
}
bool TabLifecycleController::BrowserDoClose(CefRefPtr<CefBrowser> browser) {
  int id = browser ? browser->GetIdentifier() : 0;
  for (size_t i = 0; i < host_->tabs().closing_views_.size(); ++i) {
    CefRefPtr<CefBrowserView> view = host_->tabs().closing_views_[i];
    CefRefPtr<CefBrowser> view_browser = view->GetBrowser();
    if (id != 0 && view_browser &&
        view_browser->GetIdentifier() == id) {
      if (host_->content_) host_->content_->RemoveChildView(view);
      host_->tabs().closing_views_.erase(host_->tabs().closing_views_.begin() +
                           static_cast<long>(i));
      Log("BROWSER_DOCLOSE",
          "id=" + std::to_string(id) +
              " closing_views=" + std::to_string(host_->tabs().closing_views_.size()));
      return true;
    }
  }
  // متصفح تبويب لم يمر بـDestroyTabBrowser (إغلاق النافذة
  // يغلق كل التبويبات): اهدم عرضه هنا أيضًا.
  for (auto& tab : host_->tabs().tabs_) {
    if (tab.view && tab.view->GetBrowser() &&
        tab.view->GetBrowser()->GetIdentifier() == id) {
      CefRefPtr<CefBrowserView> view = tab.view;
      tab.view = nullptr;
      tab.browser_id = 0;
      if (host_->content_) host_->content_->RemoveChildView(view);
      Log("BROWSER_DOCLOSE", "id=" + std::to_string(id) + " tab=1");
      return true;
    }
  }
  // منبثقة/DevTools ليست تبويبًا عندنا: سلوك CEF
  // الافتراضي (إشعار إغلاق لنافذتها هي) بلا تدخل.
  Log("BROWSER_DOCLOSE", "id=" + std::to_string(id) + " external=1");
  return false;
}
