// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: شريط تبويبات + كروم HTML العلوي وأزراره

#include "stage7_window.h"


// TEAM9/VIS-02: سحب تبويب بماوس X11 حقيقي. CEF Views
// لا يعطي أحداث ماوس للعروض، فالموضع وحالة الزر من
// XQueryPointer (dlopen بلا ربط بناء)، والعتبة
// والهبوط والترتيب والمثبتة في Rust DragSession.
namespace {
struct X11Pointer {
  void* lib = nullptr;
  void* display = nullptr;
  void* (*open_display)(const char*) = nullptr;
  unsigned long (*default_root)(void*) = nullptr;
  int (*query_pointer)(void*, unsigned long, unsigned long*,
                       unsigned long*, int*, int*, int*, int*,
                       unsigned int*) = nullptr;
  bool Init() {
    if (display) return true;
    lib = dlopen("libX11.so.6", RTLD_LAZY);
    if (!lib) return false;
    open_display = reinterpret_cast<decltype(open_display)>(
        dlsym(lib, "XOpenDisplay"));
    default_root = reinterpret_cast<decltype(default_root)>(
        dlsym(lib, "XDefaultRootWindow"));
    query_pointer = reinterpret_cast<decltype(query_pointer)>(
        dlsym(lib, "XQueryPointer"));
    if (!open_display || !default_root || !query_pointer) return false;
    display = open_display(nullptr);
    return display != nullptr;
  }
  bool Query(int* x, int* y, unsigned int* mask) {
#ifdef _WIN32
    POINT pt{};
    if (!GetCursorPos(&pt)) return false;
    *x = pt.x;
    *y = pt.y;
    *mask = (GetAsyncKeyState(VK_LBUTTON) & 0x8000) ? 0x100u : 0u;
    return true;
#else
    if (!Init()) return false;
    unsigned long root = 0, child = 0;
    int rx = 0, ry = 0, wx = 0, wy = 0;
    unsigned int m = 0;
    if (!query_pointer(display, default_root(display), &root, &child,
                       &rx, &ry, &wx, &wy, &m))
      return false;
    *x = rx;
    *y = ry;
    *mask = m;
    return true;
#endif
  }
};
X11Pointer& Pointer() {
  static X11Pointer pointer;
  return pointer;
}
}  // namespace
void TabController::StartTabDragPoll() {
  if (drag_polling_ || host_->closing_ || !host_->window_) return;  // H1
  drag_polling_ = true;
  // H4: استطلاع خامل أهدأ (75ms) وسريع أثناء الضغط/
  // السحب (16ms) بدل 30ms دائمة تحرق CPU وتمنع الخمول.
  int delay_ms = (drag_button_down_ || drag_from_ >= 0) ? 16 : 75;
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](CefRefPtr<ShellWindow> self) { self->tabs().PollTabDrag(); },
          CefRefPtr<ShellWindow>(host_)),
      delay_ms);
}
void TabController::PollTabDrag() {
  drag_polling_ = false;
  if (host_->closing_ || !host_->window_) return;  // H1: لا إعادة جدولة بعد الإغلاق
  host_->strip().LayoutSidebarPanel();  // FIX-C نسبة عند تكبير/ملء
  int px = 0, py = 0;
  unsigned int mask = 0;
  if (Pointer().Query(&px, &py, &mask)) {
    // WAVE15-UI: نفس استطلاع المؤشر القائم يحرك إخفاء
    // السكة التلقائي، بلا مؤقّت جديد ولا أحداث ماوس CEF.
    host_->strip().PollSidebarAutohide(px, py);
    bool down = (mask & 0x100) != 0;  // Button1Mask
    CefRect wb = host_->window_->GetBoundsInScreen();
    int rel_x = px - wb.x;
    int rel_y = py - wb.y;
    if (down && !drag_button_down_) {
      // ضغطة جديدة: داخل حبة تبويب أفقية؟
      for (auto& [index, pill] : tab_pills_) {
        if (!pill) continue;
        CefRect b = pill->GetBoundsInScreen();
        if (px >= b.x && px < b.x + b.width && py >= b.y &&
            py < b.y + b.height && !host_->strip().vertical_tabs_) {
          drag_from_ = static_cast<int>(index);
          drag_active_ = false;
          onyx_tab_drag_press(drag_from_, rel_x);
          Log("TAB_DRAG_PRESS",
              "from=" + std::to_string(drag_from_) +
                  " x=" + std::to_string(rel_x));
          break;
        }
      }
    } else if (down && drag_from_ >= 0) {
      std::string centers;
      // مراكز بترتيب العرض: ترتيب tab_pills_ كما
      // أُضيفت (منطقي)، وفي RTL العرض معكوس فتُعكس.
      std::vector<std::pair<size_t, CefRect>> bounds;
      for (auto& [index, pill] : tab_pills_)
        if (pill) bounds.push_back({index, pill->GetBoundsInScreen()});
      if (host_->chrome().Rtl()) std::reverse(bounds.begin(), bounds.end());
      for (size_t i = 0; i < bounds.size(); ++i) {
        if (i) centers += ",";
        centers += std::to_string(bounds[i].second.x - wb.x +
                                  bounds[i].second.width / 2);
      }
      int insert = drag_from_;
      int dragging = onyx_tab_drag_move(rel_x, centers.c_str(),
                                        host_->chrome().Rtl() ? 1 : 0, &insert);
      if (dragging && !drag_active_) {
        drag_active_ = true;
        Log("TAB_DRAG_START", "from=" + std::to_string(drag_from_));
      }
      if (dragging)
        Log("TAB_DRAG_MOVE", "insert=" + std::to_string(insert));
    } else if (!down && drag_button_down_ && drag_from_ >= 0) {
      std::string order;
      for (size_t i = 0; i < tabs_.size(); ++i) {
        if (i) order += ",";
        order += std::to_string(i);
      }
      char out[512];
      int n = onyx_tab_drag_release(
          order.c_str(), static_cast<int>(PinnedCount()), out, sizeof(out));
      std::string new_order = n > 0 ? std::string(out, n) : "";
      if (!new_order.empty()) {
        // ترتيب جديد لفهارس قديمة: طبّقه بنقلات متتابعة
        // عبر MoveTab القائمة (تحفظ الجلسة والشريط).
        std::vector<size_t> target;
        size_t start = 0;
        while (start <= new_order.size()) {
          size_t comma = new_order.find(',', start);
          target.push_back(static_cast<size_t>(std::atoi(
              new_order
                  .substr(start, comma == std::string::npos
                                     ? std::string::npos
                                     : comma - start)
                  .c_str())));
          if (comma == std::string::npos) break;
          start = comma + 1;
        }
        // عنصر واحد انتقل: موضعه الجديد في الترتيب.
        for (size_t i = 0; i < target.size(); ++i) {
          if (target[i] == static_cast<size_t>(drag_from_) &&
              i != static_cast<size_t>(drag_from_)) {
            MoveTab(static_cast<size_t>(drag_from_), i);
            Log("TAB_DRAG_DROP",
                "from=" + std::to_string(drag_from_) +
                    " to=" + std::to_string(i));
            break;
          }
        }
      } else {
        Log("TAB_DRAG_CLICK", "from=" + std::to_string(drag_from_));
      }
      drag_from_ = -1;
      drag_active_ = false;
    }
    drag_button_down_ = down;
    (void)rel_y;
  }
  StartTabDragPoll();
}
void TabStripController::RebuildTabStrip() {
  if (host_->closing_) return;  // H1: لا إعادة بناء لشريط نافذة تُغلق
  pill_bgs_.clear();
  pill_hover_panels_.clear();
  pill_hover_btns_.clear();
  pill_corner_btns_.clear();
  pill_btn_images_.clear();
  pill_wing_segments_.clear();  // TEAM21
  host_->tabs().tab_pills_.clear();
  if (vertical_tabs_ && vtab_panel_) {
    vtab_panel_->RemoveAllChildViews();
    // رأس اللوحة: بحث تبويبات + جديد، كما Brave vertical.
    // TEAM11: ‏200 لا 212؛ الحبة كانت تتجاوز حافة اللوحة
    // في RTL وتقصّ أيقونة التبويب (لقطة بعد أولى).
    int vwidth = vertical_collapsed_ ? 40 : 200;
    auto head = CefPanel::CreatePanel(
        new SizedPanelDelegate(vwidth, 32, color::kBlack));
    head->SetBackgroundColor(color::kBlack);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.between_child_spacing = 4;
    auto head_layout = head->SetToBoxLayout(hs);
    host_->chrome().tab_search_btn_ = CefMenuButton::CreateMenuButton(host_, "");
  host_->chrome().tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
    host_->chrome().tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
    host_->chrome().tab_search_btn_->SetAccessibleName(host_->chrome().Rtl() ? "بحث في التبويبات وقائمة التبويب"
                                             : "Search tabs and tab menu");
    host_->chrome().tab_search_btn_->SetBackgroundColor(color::kBlack);
    host_->chrome().tab_search_btn_->SetMinimumSize(CefSize(32, 32));
    host_->chrome().tab_search_btn_->SetMaximumSize(CefSize(32, 32));
    {
      auto img = icon::Make(icon::kChevronDown, 18, color::kWhite);
      host_->chrome().tab_search_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      host_->chrome().tab_search_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    }
    auto collapse_btn = host_->chrome().MakeIconButton(
        vertical_collapsed_ ? icon::kChevronRight : icon::kChevronLeft,
        kBtnVerticalCollapse,
        host_->chrome().Rtl() ? "طي/توسيع التبويبات العمودية" : "Collapse/expand vertical tabs",
        color::kMuted, 32, 32, 16);
    collapse_btn->SetBackgroundColor(color::kBlack);
    if (vertical_collapsed_) {
      head->AddChildView(collapse_btn);
    } else {
      auto brand = host_->chrome().MakeButton("ONYX RUST", 0, 120, color::kBlack, color::kWhite);
      brand->SetEnabled(false);
      brand->SetTextColor(CEF_BUTTON_STATE_DISABLED, color::kWhite);
      brand->SetHorizontalAlignment(host_->chrome().Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                          : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      if (host_->chrome().Rtl()) {
        head->AddChildView(collapse_btn);
        head->AddChildView(brand);
        head->AddChildView(host_->chrome().tab_search_btn_);
      } else {
        head->AddChildView(host_->chrome().tab_search_btn_);
        head->AddChildView(brand);
        head->AddChildView(collapse_btn);
      }
      head_layout->SetFlexForView(brand, 1);
    }
    vtab_panel_->AddChildView(head);
    int last_group = 0;
    for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
      if (host_->tabs().tabs_[i].group_id > 0 && host_->tabs().tabs_[i].group_id != last_group) {
        last_group = host_->tabs().tabs_[i].group_id;
        vtab_panel_->AddChildView(
            MakeGroupChip(i, vwidth, 32, vertical_collapsed_));
      }
      if (host_->tabs().tabs_[i].group_id == 0) last_group = 0;
      if (host_->tabs().tabs_[i].group_id > 0 &&
          host_->tabs().collapsed_groups_.count(host_->tabs().tabs_[i].group_id) && i != host_->tabs().active_)
        continue;
      vtab_panel_->AddChildView(MakeTabPill(i, vwidth, true));
    }
    auto plus = host_->chrome().MakeIconButton(icon::kPlus, kBtnNewTab,
                               host_->chrome().Rtl() ? "تبويب جديد" : "New tab", color::kAccent,
                               vwidth, 32, 18,
                               vertical_collapsed_
                                   ? ""
                                   : (host_->chrome().Rtl() ? "تبويب جديد" : "New tab"));
    plus->SetBackgroundColor(color::kBlack);
    // TEAM11: محاذاة بداية الاتجاه كانت تقصّ أيقونة +
    // عند حافة اللوحة في RTL؛ التوسيط يبقيها كاملة.
    plus->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    vtab_panel_->AddChildView(plus);
    if (host_->window_) host_->window_->Layout();
    // CEF يعيد ضبط خلفية العرض عند تغير الثيم؛ أعد تطبيقها بعد
    // الإضافة للشجرة حتى تُرسم الحبة فعلًا.
    vtab_panel_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
    for (auto& pb : pill_bgs_) pb.first->SetBackgroundColor(pb.second);
    return;
  }
  if (!tab_strip_) return;
  tab_strip_->RemoveAllChildViews();
  bool rtl = host_->chrome().Rtl();
  // TEAM11: احتياطي 300 (brave_layout.rs) حتى لا يُقصّ
  // زر بحث التبويبات عند حافة RTL.
  int available = std::max(200, g_opt.width - 380); // TEAM26
  size_t pinned = host_->tabs().PinnedCount();
  size_t normal = host_->tabs().tabs_.size() - pinned;
  int width = layout::kTabMaxWidth;
  if (normal > 0) {
    int used_pinned = static_cast<int>(pinned) * (layout::kPinnedTabWidth + 4);
    std::set<int> groups;
    for (auto& t : host_->tabs().tabs_)
      if (t.group_id > 0) groups.insert(t.group_id);
    int chips = static_cast<int>(groups.size()) * (152 + layout::kTabGap);
    int each = (available - used_pinned - chips -
                layout::kTabGap * static_cast<int>(normal)) /
               static_cast<int>(normal);
    // TEAM20: تبويب المعتمدة ~200 (MIRROR_TAB_WIDTH)
    // لا 240؛ الحد الأقصى للمرآة هنا.
    width = std::clamp(each, layout::kTabMinWidth,
                       layout::kTabMaxWidth);
  }
  std::vector<CefRefPtr<CefView>> views;
  // زر بحث التبويبات في بداية الشريط كما Brave combo button.
  host_->chrome().tab_search_btn_ = CefMenuButton::CreateMenuButton(host_, "");
  host_->chrome().tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  host_->chrome().tab_search_btn_->SetAccessibleName(rtl ? "بحث في التبويبات وقائمة التبويب"
                                         : "Search tabs and tab menu");
  host_->chrome().tab_search_btn_->SetBackgroundColor(color::kStrip);
  namespace design = onyx::soft_chrome;
  host_->chrome().tab_search_btn_->SetMinimumSize(
      CefSize(design::kDropdownWidth, design::kDropdownHeight));
  host_->chrome().tab_search_btn_->SetMaximumSize(
      CefSize(design::kDropdownWidth, design::kDropdownHeight));
  {
    // صندوق dropdown الكود 32×56 مدوّر خافت، شيفرون 20.
    const cef_color_t box =
        CefColorSetARGB(255, 0x7d, 0x62, 0x2c);
    const cef_color_t bg =
        CefColorSetARGB(255, 0x2a, 0x21, 0x11);
    auto img = icon::MakeRect(
        icon::kChevronDown, design::kDropdownWidth,
        design::kDropdownHeight, 20, color::kCream, bg, 0, box);
    auto img_hover = icon::MakeRect(
        icon::kChevronDown, design::kDropdownWidth,
        design::kDropdownHeight, 20, color::kCream, bg,
        color::kStripHover, box);
    host_->chrome().tab_search_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    host_->chrome().tab_search_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    host_->chrome().tab_search_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }
  // TEAM11: حارس حافة بداية الاتجاه؛ زر البحث كان يُقصّ
  // عند حافة RTL رغم الحشو (تجاوز تخطيط CEF مقاس باللقطة).
  auto edge_guard = CefPanel::CreatePanel(
      new SizedPanelDelegate(26, 1, color::kStrip));
  edge_guard->SetBackgroundColor(color::kStrip);
  views.push_back(edge_guard);
  {
    // توسيط صندوق dropdown رأسيًا في الشريط.
    auto wrap = CefPanel::CreatePanel(new SizedPanelDelegate(
        design::kDropdownWidth, design::kStripHeight, color::kStrip));
    wrap->SetBackgroundColor(color::kStrip);
    CefBoxLayoutSettings ws;
    ws.horizontal = false;
    ws.inside_border_vertical_spacing =
        (design::kStripHeight - design::kDropdownHeight) / 2 - 2;
    wrap->SetToBoxLayout(ws);
    wrap->AddChildView(host_->chrome().tab_search_btn_);
    views.push_back(wrap);
  }
  int last_group = 0;
  for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
    if (host_->tabs().tabs_[i].group_id > 0 && host_->tabs().tabs_[i].group_id != last_group) {
      last_group = host_->tabs().tabs_[i].group_id;
      views.push_back(MakeGroupChip(i, 190, design::kTabHeight, false));
    }
    if (host_->tabs().tabs_[i].group_id == 0) last_group = 0;
    if (host_->tabs().tabs_[i].group_id > 0 && host_->tabs().collapsed_groups_.count(host_->tabs().tabs_[i].group_id) &&
        i != host_->tabs().active_)
      continue;
    views.push_back(MakeTabPill(
        i, host_->tabs().tabs_[i].pinned ? layout::kPinnedTabWidth : width, false));
  }
  {
    auto plus = host_->chrome().MakeChromeIconButton(
        icon::kPlus, kBtnNewTab, rtl ? "تبويب جديد" : "New tab",
        color::kCream, design::kPlusWidth, design::kStripHeight, 30,
        color::kStrip, color::kStripHover);
    views.push_back(plus);
  }
  auto spacer = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, color::kStrip));
  spacer->SetBackgroundColor(color::kStrip);
  views.push_back(spacer);
  // أزرار النافذة في نهاية الشريط (يسارًا في RTL)؛
  // TEAM18 عرضها 46 كما الصورة وارتفاعها 36.
  const bool maximized = host_->window_ && host_->window_->IsMaximized();
  for (auto [ic, id, ar, en] :
       {std::tuple{icon::kMinimize, kBtnMin, "تصغير", "Minimize"},
        std::tuple{maximized ? icon::kRestore : icon::kMaximize, kBtnMax,
                   maximized ? "استعادة" : "تكبير",
                   maximized ? "Restore" : "Maximize"},
        std::tuple{icon::kClose, kBtnCloseWin, "إغلاق", "Close"}}) {
    // TEAM23: أزرار نافذة راقية 46×36 برمز 16 رفيع،
    // hover مستطيل كامل وإغلاق أحمر Windows عند المرور.
    auto wb = host_->chrome().MakeChromeIconButton(
        ic, id, rtl ? ar : en, color::kCream,
        design::kWindowButtonWidth, design::kStripHeight, 24,
        color::kStrip,
        id == kBtnCloseWin ? CefColorSetARGB(255, 0xc4, 0x2b, 0x1c)
                           : color::kStripHover);
    views.push_back(wb);
  }
  if (rtl) std::reverse(views.begin(), views.end());
  for (auto& v : views) tab_strip_->AddChildView(v);
  if (auto layout_ptr = tab_strip_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
  if (host_->window_) host_->window_->Layout();
  tab_strip_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  for (auto& pb : pill_bgs_) pb.first->SetBackgroundColor(pb.second);
}



// TEAM28: كروم الويب — كود عبد الله نفسه مضمّنًا.
// الجسر أدناه يُحقن وقت التحميل فقط: يربط أزرار/
// تبويبات/عنوان الكود بالمضيف بلا تغيير حرف من
// ملفه. تكييفات معلنة وحدها: تمدد فوق 1344 (max-width
// القالب)، حقل عنوان بنفس class/style، قصّ عنوان
// التبويب الطويل، مناطق سحب النافذة.
static std::string ChromeJsonEscape(const std::string& in) {
  std::string out;
  for (char c : in) {
    switch (c) {
      case '"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (static_cast<unsigned char>(c) < 0x20) {
          char b[8];
          std::snprintf(b, sizeof(b), "\\u%04x", c);
          out += b;
        } else out += c;
    }
  }
  return out;
}
static bool ChromeJsonString(const std::string& json, const char* key,
                             std::string* out) {
  std::string pat = std::string("\"") + key + "\":\"";
  size_t pos = json.find(pat);
  if (pos == std::string::npos) return false;
  pos += pat.size();
  std::string val;
  while (pos < json.size()) {
    char c = json[pos++];
    if (c == '"') { *out = val; return true; }
    if (c == '\\' && pos < json.size()) {
      char e = json[pos++];
      if (e == 'n') val += '\n';
      else if (e == 'r') val += '\r';
      else if (e == 't') val += '\t';
      else if (e == 'u' && pos + 4 <= json.size()) {
        unsigned cp = std::stoul(json.substr(pos, 4), nullptr, 16);
        pos += 4;
        if (cp >= 0xD800 && cp <= 0xDBFF && pos + 6 <= json.size() &&
            json[pos] == '\\' && json[pos + 1] == 'u') {
          unsigned lo = std::stoul(json.substr(pos + 2, 4), nullptr, 16);
          if (lo >= 0xDC00 && lo <= 0xDFFF) {
            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
            pos += 6;
          }
        }
        if (cp < 0x80) val += static_cast<char>(cp);
        else if (cp < 0x800) {
          val += static_cast<char>(0xC0 | (cp >> 6));
          val += static_cast<char>(0x80 | (cp & 0x3F));
        } else if (cp < 0x10000) {
          val += static_cast<char>(0xE0 | (cp >> 12));
          val += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
          val += static_cast<char>(0x80 | (cp & 0x3F));
        } else {
          val += static_cast<char>(0xF0 | (cp >> 18));
          val += static_cast<char>(0x80 | ((cp >> 12) & 0x3F));
          val += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
          val += static_cast<char>(0x80 | (cp & 0x3F));
        }
      } else val += e;
    } else val += c;
  }
  return false;
}
static int ChromeJsonInt(const std::string& json, const char* key,
                         int fallback) {
  std::string pat = std::string("\"") + key + "\":";
  size_t pos = json.find(pat);
  if (pos == std::string::npos) return fallback;
  return std::atoi(json.c_str() + pos + pat.size());
}
void ChromeController::BuildChromeUi(CefRefPtr<CefPanel> main_column) {
  CefMessageRouterConfig config;
  chrome_router_ = CefMessageRouterBrowserSide::Create(config);
  chrome_query_handler_.on_query =
      [this](CefRefPtr<CefBrowser> b, const std::string& j) {
        return HandleChromeQuery(b, j);
      };
  chrome_router_->AddHandler(&chrome_query_handler_, false);
  chrome_client_ = new ChromeUiClient();
  chrome_client_->router = chrome_router_;
  chrome_client_->on_loaded = [this]() { ChromeLoaded(); };
  chrome_client_->on_drag_regions =
      [this](const std::vector<CefDraggableRegion>& r) {
        SetChromeDragRegions(r);
      };
  CefBrowserSettings settings;
  settings.background_color = AppearanceColor(AppearancePalette().strip);
  chrome_view_ = CefBrowserView::CreateBrowserView(
      chrome_client_, DataUrl(onyx::chrome_ui::kHtml), settings,
      host_->BrowserExtraInfo("chrome"), host_->request_context_,
      new ChromeUiDelegate());
  // الحجم 137 (190×0.72) من مفوّض العرض.
  chrome_view_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  // ارتفاع 137 مضمون بلوحة حاوية (مفوّض حجم العرض
  // وحده أعطى ارتفاع صفر حيًا فملأ المحتوى النافذة).
  chrome_delegate_ = new SizedPanelDelegate(
      0, layout::kChromeUiHeight, AppearanceColor(AppearancePalette().strip));
  auto chrome_panel = CefPanel::CreatePanel(chrome_delegate_);
  chrome_panel_ = chrome_panel;
  chrome_panel->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  // تخطيط أفقي بحد أدنى للمحور العرضي 137 كما شريط
  // التبويبات تمامًا: FillLayout حسب المفضل من عرض
  // المتصفح (صفر) فانهار الارتفاع حيًا.
  CefBoxLayoutSettings chrome_settings;
  chrome_settings.horizontal = true;
  chrome_settings.inside_border_horizontal_spacing = 0;
  chrome_settings.inside_border_vertical_spacing = 0;
  chrome_settings.between_child_spacing = 0;
  chrome_settings.minimum_cross_axis_size = layout::kChromeUiHeight;
  chrome_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
  auto chrome_layout = chrome_panel->SetToBoxLayout(chrome_settings);
  chrome_panel->AddChildView(chrome_view_);
  if (chrome_layout) chrome_layout->SetFlexForView(chrome_view_, 1);
  main_column->AddChildView(chrome_panel);
  if (chrome_view_->GetBrowser())
    chrome_browser_id_ = chrome_view_->GetBrowser()->GetIdentifier();
  chrome_client_->chrome_browser_id = chrome_browser_id_;
  Log("CHROME_UI", "embedded=onyx-browser-ui.html height=" +
                       std::to_string(layout::kChromeUiHeight) +
                       " scale=0.72 tab_max=230 browser=" +
                       std::to_string(chrome_browser_id_));
}
void ChromeController::SetChromeHeight(int height) {
  if (chrome_delegate_) chrome_delegate_->SetHeight(height);
  if (chrome_panel_) {
    CefBoxLayoutSettings cs;
    cs.horizontal = true;
    cs.inside_border_horizontal_spacing = 0;
    cs.inside_border_vertical_spacing = 0;
    cs.between_child_spacing = 0;
    cs.minimum_cross_axis_size = height;
    cs.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
    auto layout = chrome_panel_->SetToBoxLayout(cs);
    if (layout && chrome_view_) layout->SetFlexForView(chrome_view_, 1);
    chrome_panel_->InvalidateLayout();
    chrome_panel_->Layout();
  }
  if (host_->window_) host_->window_->Layout();
}
void DownloadsController::HideDownloadsPanel() {
  if (dl_popup_) {
    auto popup = dl_popup_;
    dl_popup_ = nullptr;
    dl_popup_browser_id_ = 0;
    dl_panel_open_ = false;
    if (host_->chrome().chrome_client_) host_->chrome().chrome_client_->SetAuxBrowserId(0);
    popup->Close();
    Log("DOWNLOAD_PANEL", "closed");
  }
}
std::string DownloadsController::DownloadsJson(int* active_out) {
  std::ifstream din(host_->DataDir() + "/downloads.txt");
  std::string line;
  std::vector<std::string> rows;
  while (std::getline(din, line))
    if (!line.empty()) rows.push_back(line);
  int active = 0;
  size_t shown = 0;
  std::string json = "[";
  for (size_t ri = rows.size(); ri-- > 0 && shown < 6;) {
    std::vector<std::string> f;
    size_t st = 0;
    while (true) {
      size_t t = rows[ri].find('\t', st);
      if (t == std::string::npos) { f.push_back(rows[ri].substr(st)); break; }
      f.push_back(rows[ri].substr(st, t - st));
      st = t + 1;
    }
    if (f.size() < 7) continue;
    if (shown++) json += ",";
    if (f[6] == "in_progress") ++active;
    json += "{\"id\":" + f[0] + ",\"name\":\"" + ChromeJsonEscape(f[3]) +
            "\",\"recv\":" + f[4] + ",\"total\":" + f[5] +
            ",\"state\":\"" + f[6] + "\"}";
  }
  json += "]";
  if (active_out) *active_out = active;
  return json;
}
void DownloadsController::RefreshDownloadsPanel() {
  if (!dl_popup_) return;
  int active = 0;
  std::string json = DownloadsJson(&active);
  if (json == last_dl_json_) return;
  last_dl_json_ = json;
  dl_popup_->UpdateDownloads(json, active);
  Log("DOWNLOAD_PANEL_REFRESH", "active=" + std::to_string(active));
}
void DownloadsController::ShowDownloadsPanel() {
  if (dl_popup_) { HideDownloadsPanel(); return; }
  bool en = !g_profile.Ar();
  int active = 0;
  std::string rows_json = DownloadsJson(&active);
  last_dl_json_ = rows_json;
  std::string html =
      "<!doctype html><!--ONYX_DL_PANEL--><html lang=\"" + std::string(en ? "en" : "ar") +
      "\" dir=\"" + (en ? "ltr" : "rtl") + "\"><head><meta charset=\"utf-8\"><style>"
      "body{margin:0;background:linear-gradient(180deg,#17171b,#101013);color:#e8ddc4;"
      "font-family:sans-serif;font-size:14px;border:1px solid rgba(199,178,128,.45);"
      "border-radius:14px;padding:14px 16px;box-sizing:border-box;height:100vh;overflow-y:auto}"
      ".hd{display:flex;justify-content:space-between;align-items:center;margin-bottom:8px}"
      ".hd b{color:#f2e1b8;font-size:15px}.act{color:#ab9876;font-size:12px}"
      "#x{background:none;border:1px solid rgba(199,178,128,.45);color:#f2e1b8;"
      "border-radius:8px;width:28px;height:28px;font-size:15px;cursor:pointer;line-height:1}"
      ".it{padding:9px 0;border-top:1px solid rgba(199,178,128,.18)}"
      ".row{display:flex;justify-content:space-between;gap:10px}"
      ".nm{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.pc{color:#c7b280}"
      ".bar{height:5px;border-radius:3px;background:rgba(199,178,128,.15);margin:7px 0}"
      ".bar div{height:5px;border-radius:3px;background:#c7b280}"
      ".btns{display:flex;gap:7px;flex-wrap:wrap}"
      ".btns button{background:#1c1a19;color:#f2e1b8;border:1px solid rgba(199,178,128,.45);"
      "border-radius:8px;padding:4px 12px;font-size:13px;cursor:pointer}"
      ".empty{color:#ab9876}</style></head><body>"
      "<div class=\"hd\"><b>" + (en ? "Downloads" : "التنزيلات") +
      "</b><span class=\"act\" id=\"act\"></span><button id=\"x\" title=\"" +
      (en ? "Close" : "إغلاق") + "\">×</button></div><div id=\"items\"></div>"
      "<script>var send=function(o){if(window.cefQuery)cefQuery({request:JSON.stringify(o),onSuccess:function(){},onFailure:function(){}});};"
      "var until=Date.now()+6000;var L=" +
      std::string(en ? "{active:'active',empty:'No downloads yet',pause:'Pause',cancel:'Cancel',open:'Open',reveal:'Folder',resume:'Resume'}"
                     : "{active:'نشط',empty:'لا تنزيلات بعد',pause:'إيقاف',cancel:'إلغاء',open:'فتح',reveal:'المجلد',resume:'استئناف'}") +
      ";function render(rows,active){document.getElementById('act').textContent=active+' '+L.active;"
      "var box=document.getElementById('items');box.innerHTML='';"
      "if(!rows.length){var e=document.createElement('div');e.className='empty';e.textContent=L.empty;box.appendChild(e);return;}"
      "rows.forEach(function(d){var pc=d.total>0?Math.min(100,Math.floor(d.recv*100/d.total)):0;"
      "var it=document.createElement('div');it.className='it';"
      "var row=document.createElement('div');row.className='row';"
      "var nm=document.createElement('span');nm.className='nm';nm.textContent=d.name;"
      "var pct=document.createElement('span');pct.className='pc';pct.textContent=pc+'%';row.append(nm,pct);"
      "var bar=document.createElement('div');bar.className='bar';var fill=document.createElement('div');fill.style.width=pc+'%';bar.appendChild(fill);"
      "var btns=document.createElement('div');btns.className='btns';"
      "var ops=d.state==='in_progress'?['pause','cancel']:d.state==='complete'?['open','reveal']:['resume','cancel'];"
      "ops.forEach(function(op){var b=document.createElement('button');b.textContent=L[op];"
      "b.onclick=function(){until=Date.now()+6000;send({a:'dl-control',op:op,i:d.id});};btns.appendChild(b);});"
      "it.append(row,bar,btns);box.appendChild(it);});}"
      "window.__onyxDlUpdate=function(rows,active){if(active>0)until=Date.now()+6000;render(rows,active);};"
      "render(" + rows_json + "," + std::to_string(active) + ");"
      "setInterval(function(){if(Date.now()>until)send({a:'dl-close'});},500);"
      "document.getElementById('x').onclick=function(){send({a:'dl-close'});};"
      "</script></body></html>";
  html = ThemedInternalHtml(html);  // Fix D: لا داكن/ذهبي منفصل
  CefRect wb = host_->window_ ? host_->window_->GetBounds() : CefRect(0, 0, g_opt.width, g_opt.height);
  int pw = 310, ph = 270;
  int px = en ? wb.x + wb.width - 510 : wb.x + 274;
  if (wb.width != 1280) {
    px = en ? wb.x + wb.width - static_cast<int>(510.0 * wb.width / 1280)
            : wb.x + static_cast<int>(274.0 * wb.width / 1280);
  }
  int py = wb.y + static_cast<int>(190 * host_->chrome().chrome_scale_milli_ / 1000.0 + 0.5) + 6;
  dl_popup_ = new DownloadsPopup(
      html, host_->chrome().chrome_client_, host_->request_context_, CefRect(px, py, pw, ph),
      host_->BrowserExtraInfo("chrome-aux"),
      [this]() {
        if (dl_popup_) { dl_popup_ = nullptr; dl_popup_browser_id_ = 0; dl_panel_open_ = false; }
        if (host_->chrome().chrome_client_) host_->chrome().chrome_client_->SetAuxBrowserId(0);
      },
      [this](int id) {
        dl_popup_browser_id_ = id;
        if (host_->chrome().chrome_client_) host_->chrome().chrome_client_->SetAuxBrowserId(id);
      });
  dl_panel_open_ = true;
  CefWindow::CreateTopLevelWindow(dl_popup_);
  Log("DOWNLOAD_PANEL", "open overlay");
}
void ChromeController::ChromeLoaded() {
  if (!chrome_view_ || !chrome_view_->GetBrowser()) return;
  chrome_browser_id_ = chrome_view_->GetBrowser()->GetIdentifier();
  if (chrome_client_) chrome_client_->chrome_browser_id = chrome_browser_id_;
  static const char* kBridge = R"ONYXJS(
(function(){
 if(window.__onyxChrome)return; window.__onyxChrome=1;
 var send=function(o){if(window.cefQuery)cefQuery({request:JSON.stringify(o),onSuccess:function(){},onFailure:function(){}});};
 var st=document.createElement('style');
 st.textContent='html{zoom:1}html,body{overflow:hidden}'+
  '.browser{width:100%;max-width:none;margin:0!important}'+
  '.tabbar,.toolbar{direction:ltr}'+
  '.tabs{justify-content:flex-start}'+
  '.tab,.tab:nth-child(1),.tab:nth-child(2),.tab:nth-child(3){flex:0 1 320px!important;max-width:320px;min-width:72px}'+
  '.tab .label{overflow:hidden;text-overflow:ellipsis}'+
  'input.url{background:none;border:0;outline:none;font:inherit;min-width:0}'+
  '.tabbar{-webkit-app-region:drag}'+
  '.tabbar button,.tab,.tabs-menu,.gchip{-webkit-app-region:no-drag}'+
  // TEAM29: زر تقدم بأسلوب كود عبد الله نفسه (نفس
  // .tb.right، سهم معكوس، خافت .5 كالرجوع حتى يفعَّل).
  // ملف عبد الله لا يُمس؛ الزر حقن جسر معلن كغيره.
  '.tb.back.on,.tb.fwd.on{opacity:1}.tb.fwd{opacity:.5}'+
  '.tb:disabled{cursor:default}.tb{flex:none}.omnibox{min-width:0}'+
  // هدف نقر × أوسع (32) والأيقونة 22 كما الكود.
  '.tab .close{width:32px;height:32px;padding:5px}'+
  '.tab .ico{display:grid;place-items:center}'+'.tab .ico img{width:22px;height:22px;display:block}'+
  '.gchip{flex:none;align-self:center;height:40px;padding:0 18px;border-radius:12px;display:flex;align-items:center;font-size:20px;font-weight:600;cursor:pointer;white-space:nowrap}'+
  // MTRR-03: سقف Brave الافتراضي على سطح HTML نفسه
  // (kLocationBarMaxWidth=1080، wide=false)؛ فئة
  // wide من مفتاح المظهر تزيل السقف وحده.
  '.omnibox{flex:1 1 auto;max-width:1080px}'+
  '.browser.wide .omnibox{max-width:none}'+
  // English: whole chrome mirrors LTR; window controls move to
  // the right with close outermost (min/max/close), tabs start
  // left, toolbar nav left and actions right.
  '.browser.ltr .tabbar{flex-direction:row-reverse;padding:6px 0 0 34px}'+
  '.browser.ltr .wc{flex-direction:row-reverse;padding-left:0;padding-right:18px}'+
  '.browser.ltr .tabs{direction:ltr;margin-right:0;margin-left:20px}'+
  '.browser.ltr .tab{direction:ltr}'+
  '.browser.ltr .tab.active .label{transform:none}'+
  '.browser.ltr .toolbar{flex-direction:row-reverse}'+
  // ONYX CODE identity: deep charcoal base, warm glow, antique
  // gold only in borders/active/icons. No brown wash.
  'html,body{background:#050505}'+
  '.browser:not(.classic){--cream:#e6dcc4;--cream-dim:#ab9876;--gold:#c7b280;--tabbar-1:#1a1816;--tabbar-2:#111010}'+
  '.browser:not(.classic) .tabbar{background:radial-gradient(520px 120px at 70% 0%,rgba(199,178,128,.08),transparent 70%),linear-gradient(180deg,#1a1816,#111010)}'+
  '.browser:not(.classic) .tabbar::before{background:linear-gradient(90deg,transparent,rgba(199,178,128,.5),transparent);height:1px}'+
  '.browser:not(.classic) .toolbar{background:radial-gradient(620px 140px at 85% 0%,rgba(199,178,128,.07),transparent 70%),linear-gradient(180deg,#171513,#0d0c0b);box-shadow:inset 0 1px 0 rgba(199,178,128,.12),inset 0 -1px 0 rgba(0,0,0,.6)}'+
  '.browser:not(.classic) .tab{color:#ab9876;background:none}'+
  '.browser:not(.classic) .tab.active{color:#f2e1b8;background:linear-gradient(180deg,#24211c,#1a1816);box-shadow:inset 0 0 0 1px rgba(199,178,128,.5),0 -4px 18px rgba(199,178,128,.10);text-shadow:none}'+
  '.browser:not(.classic) .tab.active .ico{color:#c7b280}'+
  '.browser:not(.classic) .omnibox{background:#0a0a09;box-shadow:inset 0 0 0 1px rgba(199,178,128,.4),0 4px 18px rgba(0,0,0,.45)}'+
  '.browser:not(.classic) .tag{background:#151312;box-shadow:inset 0 0 0 1px rgba(199,178,128,.4)}'+
  '.browser:not(.classic) .tabs-menu{background:#151312;border-color:rgba(199,178,128,.35)}'+
  '.browser{max-width:none;background:#dee1e6;color:#202124;font-family:Roboto,Arial,sans-serif}'+
  '.tabbar{height:40px;padding:0 0 0 8px;background:#dee1e6}.tabbar::before{display:none}'+
  '.wc{flex:0 0 138px;padding:0}.wc button{width:46px;height:40px;color:#5f6368;margin:0!important}.wc button svg{width:16px;height:16px}'+
  '.tabs{height:40px;gap:4px;margin:0}.tab{height:36px;align-self:flex-end;padding:0 12px;border-radius:8px 8px 0 0;font-size:13px;color:#3c4043;background:transparent;flex:0 1 240px!important;max-width:240px}.tab:nth-child(1),.tab:nth-child(2),.tab:nth-child(3){flex:0 1 240px!important;max-width:240px}'+
  '.tab.active{background:#fff;color:#202124;box-shadow:none;text-shadow:none}.tab .ico{width:16px;height:16px;color:#5f6368;filter:none}.tab .ico img{width:16px;height:16px}.tab .label{text-align:start;transform:none!important}.tab .close{width:20px;height:20px;padding:2px}'+
  '.tabs-menu{width:28px;height:28px;border:0;background:transparent;color:#5f6368}.tabs-menu svg{width:16px;height:16px}'+
  '.toolbar{height:40px;padding:0 8px;background:#fff;box-shadow:inset 0 -1px 0 #dadce0}'+
  '.tb{width:32px;height:32px;color:#5f6368;border-radius:50%}.tb:hover{background:#f1f3f4}.tb svg{width:20px;height:20px}.tb .badge{display:none}'+
  '.tb.profile,.tb[aria-label="القارئ"],.tb[aria-label="الإضافات"],.tag{display:none!important}'+
  '.omnibox{height:34px;margin:0 8px;padding:0 12px;border-radius:17px;background:#f1f3f4;box-shadow:none}'+
  '.omnibox .ob{width:28px;height:28px;color:#5f6368}.omnibox .ob svg{width:18px;height:18px}.omnibox .url{font-size:14px;color:#202124;margin-left:8px}'+
  '.browser.ltr .tabbar{flex-direction:row;padding:0 0 0 8px}.browser.ltr .wc{flex-direction:row;padding:0}.browser.ltr .tabs{margin:0}.browser.ltr .toolbar{flex-direction:row}'+
  '.browser:not(.ltr) .tabbar{flex-direction:row;padding:0 0 0 8px}.browser:not(.ltr) .toolbar{flex-direction:row}'+'.tabbar{background:#dee1e6!important}.toolbar{background:#fff!important}.tab{color:#3c4043!important;background:transparent!important}.tab.active{background:#fff!important;color:#202124!important;box-shadow:none!important}.omnibox{background:#f1f3f4!important;box-shadow:none!important}.tb,.wc button{color:#5f6368!important}'+
  // WAVE12-CHROME: اتجاه Brave الحقيقي. ترتيب DOM منطقي
  // واحد (بداية→نهاية) يُعاد بناؤه أسفل، والاتجاه وحده
  // يعكسه: EN تنقّل يسارًا وقائمة ≡ يمينًا، AR مرآته.
  // لا هوية منفصلة: لا ذهبي/بني/ماسة/برق في الكروم.
  '.browser .tabbar,.browser .toolbar{direction:ltr;flex-direction:row}'+
  '.browser:not(.ltr) .tabbar,.browser:not(.ltr) .toolbar{direction:rtl}'+
  '.browser .tabs,.browser .tab,.browser .wc,.browser .omnibox{direction:inherit}'+
  '.tabbar{padding:0;padding-inline-start:8px}'+
  '.tabbar .plus{flex:none;width:32px;height:40px;align-self:center;color:#5f6368;border-radius:50%}.tabbar .plus:hover{background:#c9ccd1}.tabbar .plus svg{width:18px;height:18px}'+
  '.tabbar .spacer{flex:1 1 auto}.tabs-menu{align-self:center;margin-inline:4px;border-radius:50%}.tabs-menu:hover{background:#c9ccd1}'+
  '.wc{flex:0 0 138px}.wc button:hover{background:#c9ccd1}.wc button[aria-label="إغلاق"]:hover{background:#c42b1c;color:#fff}'+
  '.toolbar{padding:0 6px}'+
  '.tb[aria-label="الشريط الجانبي"]{display:none!important}'+
  // توسيط الحبة المسقوفة داخل مساحتها كما هامش
  // CalcLocationBarMargin في Brave (تقريب موثق؛
  // لا مطابقة بكسل Brave بلا مقارنة جنب-بجنب).
  '.omni-wrap{flex:1 1 auto;min-width:0;display:flex;align-items:center;justify-content:center}'+
  '.omnibox{flex:1 1 auto;width:100%;margin:0;padding:0 8px}'+
  '.tb.bookmark{margin-inline-end:2px}'+
  '.omnibox .url{margin:0 6px;text-align:start}'+
  '.omnibox .url::placeholder{color:#5f6368;opacity:1}'+
  '.browser:not(.ltr) .tb.back svg,.browser:not(.ltr) .tb.fwd svg,'+
  '.browser:not(.ltr) .tb[aria-label="إعادة تحميل"] svg,'+
  '.browser:not(.ltr) .tb.leo svg{transform:scaleX(-1)}'+
  '.tb.back,.tb.fwd{opacity:.45}.tb.back.on,.tb.fwd.on{opacity:1}'+
  '.tb.leo{color:#5f6368}.omnibox .ob.rewards{color:#d94f30}'+
  '.browser .tabs{flex:none;width:max-content;max-width:calc(100% - 230px)}.browser .tab{width:240px}'+
  '.browser .tabs-menu{width:28px;height:28px;background:transparent!important;border:0!important;color:#5f6368;align-self:center}'+
  '.tab.active .close{opacity:1}'+
  '@media(min-width:1400px){.omni-wrap{margin-inline-end:106px}}'+
  // Fix D: كروم داكن من لوحة المظهر الموحدة حين
  // الوضع الفعلي داكن فقط؛ الفاتح حرفيًا كما كان.
  // آخر قواعد في الورقة فتغلب !important الفاتحة.
  '.browser.dark{background:#202124!important;color:#e8eaed!important}'+
  '.browser.dark .tabbar{background:#202124!important}'+
  '.browser.dark .toolbar{background:#35363a!important;box-shadow:inset 0 -1px 0 #3c4043!important}'+
  '.browser.dark .tab{color:#9aa0a6!important;background:transparent!important}'+
  '.browser.dark .tab.active{background:#35363a!important;color:#e8eaed!important}'+
  '.browser.dark .tab .ico,.browser.dark .tabs-menu{color:#9aa0a6!important}'+
  '.browser.dark .omnibox{background:#202124!important}'+
  '.browser.dark .omnibox .url{color:#e8eaed!important}'+
  '.browser.dark .omnibox .url::placeholder{color:#9aa0a6!important}'+
  '.browser.dark .tb,.browser.dark .wc button,.browser.dark .tabbar .plus{color:#9aa0a6!important}'+
  '.browser.dark .tb:hover,.browser.dark .wc button:hover,.browser.dark .tabbar .plus:hover,.browser.dark .tabs-menu:hover{background:#3c4043!important}'+
  '.browser.dark .wc button[aria-label="إغلاق"]:hover{background:#c42b1c!important;color:#fff!important}';
 document.head.appendChild(st);
 var urlEl=document.querySelector('.omnibox .url');
 var input=document.createElement('input');
 input.className='url'; input.value=urlEl.textContent;
 input.spellcheck=false; input.setAttribute('aria-label','العنوان');
 urlEl.replaceWith(input);
 var editing=false,sugT=null;
 input.addEventListener('focus',function(){editing=true;input.select();});
 input.addEventListener('blur',function(){editing=false;
   if(sugT)clearTimeout(sugT);
   send({a:'suggest-hide'});
   if(window.__onyxUrl!=null)input.value=window.__onyxUrl;});
 // TEAM29: اقتراحات مؤجلة 120ms؛ كانت تُرسل مع كل حرف
 // فتُعيد بناء طبقة الاقتراحات 20 مرة لعنوان واحد.
 input.addEventListener('input',function(){
   if(sugT)clearTimeout(sugT);
   sugT=setTimeout(function(){
     var r=document.querySelector('.omnibox').getBoundingClientRect();
     send({a:'suggest',q:input.value,x:Math.round(r.x),
           w:Math.round(r.width)});},120);});
 input.addEventListener('keydown',function(e){
   if(e.key==='Enter'){if(sugT)clearTimeout(sugT);
     send({a:'navigate',q:input.value});input.blur();}
   else if(e.key==='Escape'){input.value=window.__onyxUrl||'';input.blur();}
   else if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();
     send({a:'suggest-nav',d:e.key==='ArrowDown'?1:-1});}});
 window.__onyxFocusUrl=function(){input.focus();};
 var map={'إغلاق':'close-win','تكبير':'max','تصغير':'min',
  'تبويب جديد':'new-tab','كل التبويبات':'tab-menu','القائمة':'menu',
  'الحساب':'profile','سريع':'leo','المحفظة':'wallet','القارئ':'reader',
  'الإضافات':'extensions','الحماية':'shields',
  'إضافة للمفضلة':'star','الأمان':'site-info','الرئيسية':'home',
  'إعادة تحميل':'reload','رجوع':'back','الشريط الجانبي':'sidebar'};
 document.querySelectorAll('button').forEach(function(b){
   var act=map[b.getAttribute('aria-label')]; if(!act)return;
   b.addEventListener('click',function(e){
     send({a:act,x:Math.round(e.clientX),y:Math.round(e.clientY)});});
 });
 // TEAM29: زر تقدم بعد الرجوع مباشرة (الرجوع يبقى جنب
 // إعادة التحميل كما طلب عبد الله) بنفس class/مقاس/وزن
 // خط أيقونة الرجوع وسهمه معكوسًا. كود عبد الله بلا
 // زر تقدم وAlt+Right كان ميتًا وتركيز الكروم عنده
 // (مقاس TEAM29 خط أساس) فالزر نفسه هو الإصلاح.
 var backBtn=document.querySelector('.tb.back');
 var fwdBtn=document.createElement('button');
 fwdBtn.className='tb right fwd';
 fwdBtn.setAttribute('aria-label','تقدم');
 fwdBtn.innerHTML='<svg class="i" viewBox="0 0 24 24">'+
   '<path d="M9.5 5l7 7-7 7"/></svg>';
 fwdBtn.addEventListener('click',function(e){
   send({a:'forward',x:Math.round(e.clientX),
         y:Math.round(e.clientY)});});
 if(backBtn)backBtn.after(fwdBtn);
 // WAVE12-CHROME: ترتيب DOM منطقي بداية→نهاية كما Brave،
 // والاتجاه (CSS أعلاه) يعكسه عربيًا. EN: رجوع تقدم تحديث
 // [إشارة] عنوان(معلومات..حماية مكافآت) محفظة Leo ≡.
 // التبويبات: تبويبات + فاصل ⌄ تصغير تكبير إغلاق.
 var byLabel=function(root,l){
   return root.querySelector('[aria-label="'+l+'"]');};
 var svg=function(inner){
   return '<svg class="i" viewBox="0 0 24 24">'+inner+'</svg>';};
 var toolbarEl=document.querySelector('.toolbar');
 var menuBtn=byLabel(toolbarEl,'القائمة');
 menuBtn.innerHTML=svg('<path d="M4 7h16M4 12h16M4 17h16" '+
   'stroke-width="2.6"/>');
 var leoBtn=byLabel(toolbarEl,'سريع');
 leoBtn.classList.add('leo'); leoBtn.classList.remove('bolt');
 leoBtn.innerHTML=svg('<path d="M11 3.5c.7 4.6 2.9 6.8 7.5 7.5'+
   '-4.6.7-6.8 2.9-7.5 7.5-.7-4.6-2.9-6.8-7.5-7.5'+
   '4.6-.7 6.8-2.9 7.5-7.5z"/><path d="M18.6 15.8v4.4'+
   'M16.4 18h4.4"/>');
 if(backBtn)backBtn.innerHTML=svg('<path d="M14.5 5l-7 7 7 7"/>');
 var reloadBtn=byLabel(toolbarEl,'إعادة تحميل');
 var walletBtn=byLabel(toolbarEl,'المحفظة');
 var shieldsBtn=byLabel(toolbarEl,'الحماية');
 shieldsBtn.className='ob';
 // WAVE13-UI: رأس أسد مرسوم بمساراتنا (لبدة مسننة
 // ووجه مقصوص وعينان/أنف) بدل الدرع، كما موضع
 // أيقونة حماية Brave لا نسخ أصل علامتها حرفيًا.
 shieldsBtn.innerHTML=svg('<path fill="currentColor" '+
   'stroke="none" fill-rule="evenodd" d="M12 2l2.3 2.7'+
   ' 2.8-1.2.6 3 2.8-.2-.8 3 2.4 1.4-2 2 1.4 2.8'+
   '-2.8.4.4 3-2.8-1-.8 3-2.6-1.9-.9 2.8-.9-2.8'+
   '-2.6 1.9-.8-3-2.8 1 .4-3-2.8-.4 1.4-2.8-2-2'+
   ' 2.4-1.4-.8-3 2.8.2.6-3 2.8 1.2zM12 7.4c2.9 0 '+
   '4.6 2.1 4.6 4.9 0 3.5-2.1 6.3-4.6 6.3s-4.6-2.8'+
   '-4.6-6.3c0-2.8 1.7-4.9 4.6-4.9z"/>'+
   '<circle cx="10.2" cy="12.1" r=".95" '+
   'fill="currentColor" stroke="none"/>'+
   '<circle cx="13.8" cy="12.1" r=".95" '+
   'fill="currentColor" stroke="none"/>'+
   '<path d="M10.9 14.7h2.2L12 16.2z" '+
   'fill="currentColor" stroke="none"/>');
 var omniEl=document.querySelector('.omnibox');
 var starBtn=byLabel(omniEl,'إضافة للمفضلة');
 starBtn.className='tb bookmark';
 starBtn.innerHTML=svg('<path d="M7 4h10v16l-5-4-5 4z"/>');
 var siteBtn=byLabel(omniEl,'الأمان');
 var rewardsBtn=document.createElement('button');
 rewardsBtn.className='ob rewards';
 rewardsBtn.setAttribute('aria-label','المكافآت');
 rewardsBtn.innerHTML=svg('<path d="M12 4.5L20 19H4z"/>');
 rewardsBtn.addEventListener('click',function(e){
   send({a:'rewards',x:Math.round(e.clientX),
         y:Math.round(e.clientY)});});
 omniEl.append(siteBtn,input,shieldsBtn,rewardsBtn,
               omniEl.querySelector('.tag'));
 var omniWrap=document.createElement('div');
 omniWrap.className='omni-wrap';
 omniWrap.append(starBtn,omniEl);
 toolbarEl.append(backBtn,fwdBtn,reloadBtn,
   byLabel(toolbarEl,'الرئيسية'),omniWrap,walletBtn,leoBtn,menuBtn);
 var tabbarEl=document.querySelector('.tabbar');
 var tabsBox=tabbarEl.querySelector('.tabs');
 var wcEl=tabbarEl.querySelector('.wc');
 var plusBtn=byLabel(wcEl,'تبويب جديد');
 var spacerEl=document.createElement('div');
 spacerEl.className='spacer';
 wcEl.append(byLabel(wcEl,'تصغير'),byLabel(wcEl,'تكبير'),
             byLabel(wcEl,'إغلاق'));
 tabbarEl.append(tabsBox,plusBtn,spacerEl,
                 tabbarEl.querySelector('.tabs-menu'),wcEl);
 // TEAM29: Alt+سهم داخل صفحة الكروم نفسها (تركيزها
 // بعد نقر أي زر)؛ محتوى الصفحة يعالجه المضيف.
 document.addEventListener('keydown',function(e){
   if(!e.altKey)return;
   if(e.key==='ArrowLeft'){e.preventDefault();send({a:'back'});}
   else if(e.key==='ArrowRight'){e.preventDefault();
     send({a:'forward'});}});
 var tabsEl=document.querySelector('.tabs');
 function wireTabs(){
   tabsEl.querySelectorAll('.tab').forEach(function(t){
     var i=parseInt(t.dataset.i,10);
     t.onclick=function(e){if(e.target.closest('.close'))return;
       send({a:'tab',i:i});};
     var c=t.querySelector('.close');
     if(c)c.onclick=function(e){e.stopPropagation();
       send({a:'tab-close',i:i});};
     t.oncontextmenu=function(e){e.preventDefault();
       send({a:'tab-context',i:i,x:Math.round(e.clientX),
             y:Math.round(e.clientY)});};
     t.onpointerdown=function(e){
       if(e.target.closest('.close'))return;
       window.__onyxDrag={from:i,x:e.clientX,y:e.clientY};};
     t.onpointerup=function(e){
       var d=window.__onyxDrag; window.__onyxDrag=null;
       if(!d||Math.abs(e.clientX-d.x)<30)return;
       var el=document.elementFromPoint(e.clientX,e.clientY);
       var tgt=el&&el.closest?el.closest('.tab'):null;
       if(tgt){var to=parseInt(tgt.dataset.i,10);
         if(!isNaN(to)&&to!==d.from)
           send({a:'tab-move',from:d.from,to:to});}};
     t.draggable=true;
     t.ondragstart=function(e){
       e.dataTransfer.setData('text/plain',String(i));
       e.dataTransfer.effectAllowed='move';};
     t.ondragover=function(e){e.preventDefault();
       e.dataTransfer.dropEffect='move';};
     t.ondrop=function(e){e.preventDefault();
       var from=parseInt(e.dataTransfer.getData('text/plain'),10);
       if(!isNaN(from)&&from!==i)send({a:'tab-move',from:from,to:i});};
   });
   tabsEl.querySelectorAll('.gchip').forEach(function(c){
     c.onclick=function(){send({a:'group',i:parseInt(c.dataset.g,10)});};
   });
 }
 wireTabs();
 window.__onyxState=function(s){
   window.__onyxUrl=s.url;
   var ltr=s.lang==='en';
   document.documentElement.lang=ltr?'en':'ar';
   document.documentElement.dir=ltr?'ltr':'rtl';
   var br=document.querySelector('.browser');
   br.classList.toggle('ltr',ltr);
   br.classList.toggle('dark',s.appearance==='dark');
   br.classList.toggle('wide',!!s.wide);
   var homeBtn=byLabel(toolbarEl,'الرئيسية');
   if(homeBtn)homeBtn.style.display=s.home===false?'none':'';
   document.documentElement.style.zoom=1;
   if(!editing)input.value=s.url;
   // WAVE12-CHROME: NTP عنوان فارغ + placeholder كما Brave،
   // بمحاذاة بداية الاتجاه؛ URL فعلي يبقى LTR دائمًا.
   input.placeholder=s.placeholder||'';
   input.style.direction=(!s.url&&!ltr)?'rtl':'ltr';
   input.setAttribute('aria-label',ltr?'Address':'العنوان');
   siteBtn.innerHTML=s.url
     ? svg('<path d="M5 8h9M18 8h1M5 16h3M12 16h7"/>'+
           '<circle cx="16" cy="8" r="2.2"/>'+
           '<circle cx="10" cy="16" r="2.2"/>')
     : svg('<circle cx="11" cy="11" r="6.5"/>'+
           '<path d="M16 16l4.5 4.5"/>');
   var titles=ltr
     ? {'القائمة':'Main menu','سريع':'ONYX Assistant','المحفظة':'Wallet',
        'الحماية':'Shields','إضافة للمفضلة':'Bookmark this tab',
        'الأمان':'Site information','إعادة تحميل':'Reload',
        'رجوع':'Back','تقدم':'Forward','تبويب جديد':'New tab',
        'كل التبويبات':'Search tabs','تصغير':'Minimize',
        'تكبير':'Maximize','إغلاق':'Close','المكافآت':'Rewards'}
     : {'القائمة':'القائمة الرئيسية','سريع':'ONYX Assistant',
        'المحفظة':'المحفظة','الحماية':'الحماية',
        'إضافة للمفضلة':'إضافة إشارة مرجعية',
        'الأمان':'معلومات الموقع','إعادة تحميل':'إعادة تحميل',
        'رجوع':'رجوع','تقدم':'تقدم','تبويب جديد':'تبويب جديد',
        'كل التبويبات':'بحث في التبويبات','تصغير':'تصغير',
        'تكبير':'تكبير','إغلاق':'إغلاق','المكافآت':'المكافآت'};
   document.querySelectorAll('button[aria-label]').forEach(
     function(b){var t=titles[b.getAttribute('aria-label')];
       if(t)b.title=t;});
   // VIS2FR-01/02: إعادة بناء عند تغير البنية/المجموعة/
   // favicon؛ الرقاقة والأيقونة الحقيقية في الكروم الظاهر.
   // S900CR-06/16: توقيع بمحتوى favicon (بصمة لا طول
   // فقط) واسم/لون/نص المجموعة، فلا تبقى أيقونة أو
   // رقاقة قديمة عند تغير أي منها بنفس الطول.
   function favHash(f){if(!f)return '0';var h=5381;
     for(var k=0;k<f.length;k++)h=((h<<5)+h+f.charCodeAt(k))>>>0;
     return h.toString(36)+'.'+f.length;}
   var sig=s.tabs.map(function(t){
     return (t.gid||0)+':'+favHash(t.fav)+':'+
       (t.collapsed?1:0)+':'+(t.gname||'')+':'+
       (t.gcolor||'')+':'+(t.gblack?1:0);}).join(',');
   if(sig!==window.__onyxSig){
     window.__onyxSig=sig;
     var html='',lastG=0;
     s.tabs.forEach(function(t,i){
       if(t.gid&&t.gid!==lastG){
         html+='<div class="gchip" data-g="'+t.gid+'"></div>';
       }
       lastG=t.gid||0;
       if(t.gid&&t.collapsed&&!t.active)return;
       html+='<div class="tab'+(t.active?' active':'')+
        '" data-i="'+i+'" style="flex:0 1 240px">'+
        '<span class="ico"></span>'+
        '<span class="label"></span>'+
        '<span class="close"><svg class="i"><use href="#x"/></svg></span></div>';
     });
     tabsEl.innerHTML=html;
     // S900CR-06: كل رقاقة ظاهرة (حتى لمجموعة غير
     // متصلة التبويبات) تحمل اسم/لون مجموعتها.
     var chips=tabsEl.querySelectorAll('.gchip'),ci=0,lastC=0;
     s.tabs.forEach(function(t){
       if(t.gid&&t.gid!==lastC){
         var c=chips[ci++]; if(c){
         c.style.background=t.gcolor||'#5f6368';
         c.style.color=t.gblack?'#000':'#fff';
         c.textContent=(t.gname||'')+(t.collapsed?'  ›':'  ⌄');}}
       lastC=t.gid||0;});
     wireTabs();
   }
   var cur=tabsEl.querySelectorAll('.tab');
   cur.forEach(function(el){
     var i=parseInt(el.dataset.i,10),t=s.tabs[i]; if(!t)return;
     el.classList.toggle('active',!!t.active);
     var l=el.querySelector('.label');
     if(l&&l.textContent!==t.title)l.textContent=t.title;
     el.title=t.title;
     var ico=el.querySelector('.ico');
     var key=t.fav?('f'+favHash(t.fav)):'globe';
     if(ico&&ico.dataset.k!==key){
       ico.dataset.k=key;
       if(t.fav){var im=document.createElement('img');
         im.width=16;im.height=16;im.alt='';im.src=t.fav;
         ico.replaceChildren(im);}
       else ico.innerHTML=svg('<circle cx="12" cy="12" r="8.5"/>'+
         '<path d="M3.5 12h17M12 3.5c2.6 2.4 3.9 5.2 3.9 8.5'+
         'S14.6 18.1 12 20.5c-2.6-2.4-3.9-5.2-3.9-8.5'+
         'S9.4 5.9 12 3.5z"/>');
     }});
   var back=document.querySelector('.tb.back');
   if(back){back.classList.toggle('on',!!s.canBack);
     back.disabled=!s.canBack;}
   if(fwdBtn){fwdBtn.classList.toggle('on',!!s.canForward);
     fwdBtn.disabled=!s.canForward;}
   var star=document.querySelector('.tb.bookmark');
   if(star){star.style.color=s.bookmarked?'#1a73e8':'';
     var ssvg=star.querySelector('svg');
     if(ssvg)ssvg.style.fill=s.bookmarked?'currentColor':'none';}
   var tag=document.querySelector('.tag');
   if(tag)tag.style.visibility=s.internal?'visible':'hidden';
   var ub=document.getElementById('onyx-update-banner');
   if(s.upd&&!window.__onyxUpdDismissed){
     if(!ub){ub=document.createElement('div');
       ub.id='onyx-update-banner';
       ub.style.cssText='position:fixed;bottom:6px;inset-inline-start:10px;z-index:99;border-radius:12px;padding:8px 14px;font-size:14px;display:flex;gap:12px;align-items:center;box-shadow:0 4px 18px rgba(0,0,0,.25);'+(s.appearance==='dark'?'background:#292a2d;color:#e8eaed;border:1px solid #3c4043':'background:#fff;color:#202124;border:1px solid #dadce0');
       document.body.appendChild(ub);}
     ub.innerHTML='';
     var tx=document.createElement('span');
     tx.textContent=(ltr?'ONYX RUST update available ':'يتوفر تحديث ONYX RUST ')+s.upd;
     var go=document.createElement('button');
     go.textContent=ltr?'Update now':'حدّث الآن';
     go.style.cssText='background:#1a73e8;color:#fff;border:0;border-radius:9px;padding:5px 14px;font-size:14px;font-weight:600;cursor:pointer';
     go.onclick=function(){send({a:'update-now'});};
     var later=document.createElement('button');
     later.textContent=ltr?'Later':'لاحقًا';
     later.style.cssText='background:none;color:#1a73e8;border:1px solid #dadce0;border-radius:9px;padding:5px 12px;font-size:14px;cursor:pointer';
     later.onclick=function(){window.__onyxUpdDismissed=1;ub.remove();};
     ub.append(tx,go,later);
   } else if(ub)ub.remove();
   // Downloads: fixed toolbar icon with gold progress ring +
   // count; panel auto-hides after 6s or outside click.
   var dlBtn=document.getElementById('onyx-dl-btn');
   if(!dlBtn){
     dlBtn=document.createElement('button');
     dlBtn.id='onyx-dl-btn';dlBtn.className='tb';
     dlBtn.setAttribute('aria-label','التنزيلات');
     dlBtn.innerHTML='<svg class="i" viewBox="0 0 24 24"><path d="M12 4v11m-5-4.5L12 15l5-4.5M5 19.5h14"/></svg><span class="badge" id="onyx-dl-badge" style="display:none"></span>';
     // WAVE12-CHROME: التنزيلات في مجموعة النهاية قبل
     // المحفظة كما Brave، وتختفي بلا تنزيلات أصلًا.
     toolbarEl.insertBefore(dlBtn,walletBtn);
     dlBtn.onclick=function(e){e.stopPropagation();
       send({a:'dl-panel',x:1});
     };
   }
   var dl=s.dl||[];
   dlBtn.style.display=dl.length?'':'none';
   var active=dl.filter(function(d){return d.state==='in_progress';});
   var badge=document.getElementById('onyx-dl-badge');
   if(badge){badge.style.display=active.length?'':'none';
     badge.textContent=active.length;}
   var pct=0;
   if(active.length&&active[0].total>0)
     pct=Math.min(100,Math.round(active[0].recv*100/active[0].total));
   dlBtn.style.borderRadius='50%';
   dlBtn.style.background=active.length?
     'conic-gradient(#5f6368 '+pct+'%,rgba(95,99,104,.15) '+pct+'%)':'';
   dlBtn.style.boxShadow=active.length?'inset 0 0 0 3px #fff':'';
   if(active.length&&!window.__onyxDlSeen){
     window.__onyxDlSeen=active[0].id;
     window.__onyxDlOpen=true;
     send({a:'dl-panel',x:1});
   }
   if(!active.length)window.__onyxDlSeen=0;
   // EXT-002 + PINP-06: زر لغز الإضافات + أيقونات
   // المثبتة pin قبل المحفظة كما Brave؛ نقر يفتح
   // popup، ويمين يفتح قائمة سياق الإضافة (لا فك
   // فوري)، واللغز يفتح قائمة الإضافات.
   var extWrap=document.getElementById('onyx-ext-wrap');
   if(!extWrap){
     extWrap=document.createElement('span');
     extWrap.id='onyx-ext-wrap';
     extWrap.style.cssText='display:flex;align-items:center;gap:2px;flex:0 0 auto';
     toolbarEl.insertBefore(extWrap,walletBtn);
   }
   var ext=s.ext||[];
   var sig=ext.map(function(e){return e.id+(e.pinned?'*':'')+(e.enabled?'':'!');}).join(',');
   if(extWrap.dataset.sig!==sig){
     extWrap.dataset.sig=sig;
     extWrap.innerHTML='';
     ext.filter(function(e){return e.pinned;}).forEach(function(e){
       var b=document.createElement('button');
       b.className='tb';
       // PINPR-04: معطّلة رمادية معلنة في العنوان،
       // ونقرها يصل حارس المضيف فيعلن مرئيًا بلا
       // فقاعة محظورة؛ يمينها قائمة سياق كالعادة.
       b.title=e.enabled?e.name:(e.name+(ltr?' (disabled)':' (معطّلة)'));
       b.setAttribute('aria-label',b.title);
       if(!e.enabled){b.style.opacity='0.45';b.style.filter='grayscale(1)';
         b.setAttribute('aria-disabled','true');}
       b.innerHTML=e.icon?'<img src="'+e.icon+'" style="width:20px;height:20px">':'🧩';
       b.onclick=function(ev){ev.stopPropagation();
         var r=b.getBoundingClientRect();
         send({a:'ext-popup',q:e.id,
               x:Math.round(ltr?r.right:r.left),
               y:Math.round(r.bottom)});};
       b.oncontextmenu=function(ev){ev.preventDefault();
         var r=b.getBoundingClientRect();
         send({a:'ext-context',q:e.id,
               x:Math.round(ltr?r.right:r.left),
               y:Math.round(r.bottom)});};
       extWrap.appendChild(b);
     });
     var pz=document.createElement('button');
     pz.className='tb';pz.id='onyx-puzzle';
     pz.style.cssText='display:flex!important;align-items:center;justify-content:center';
     pz.title=ltr?'Extensions':'الإضافات';
     pz.setAttribute('aria-label',ltr?'Extensions':'الإضافات');
     pz.innerHTML='<svg class="i" viewBox="0 0 24 24"><path d="M10 3a2 2 0 1 1 4 0v2h7v7h-2a2 2 0 1 0 0 4h2v5h-7v-2a2 2 0 1 0-4 0v2H3v-7h2a2 2 0 1 0 0-4H3V5h7z"/></svg>';
     pz.onclick=function(ev){ev.stopPropagation();
       var r=pz.getBoundingClientRect();
       send({a:'ext-menu',x:Math.round(ltr?r.right:r.left),
             y:Math.round(r.bottom)});};
     extWrap.appendChild(pz);
   }
 };
 var _br=document.querySelector('.browser').getBoundingClientRect();
 var _tab=document.querySelector('.tab').getBoundingClientRect();
 var _wc=document.querySelector('.wc').getBoundingClientRect();
 send({a:'ready',w:window.innerWidth,x:Math.round(document.querySelector('.tb').getBoundingClientRect().width),
   q:'browser='+Math.round(_br.x)+','+Math.round(_br.width)+' tab='+Math.round(_tab.x)+','+Math.round(_tab.width)+' wc='+Math.round(_wc.x)+','+Math.round(_wc.width)});
})();
)ONYXJS";
  auto frame = chrome_view_->GetBrowser()->GetMainFrame();
  frame->ExecuteJavaScript(kBridge, frame->GetURL(), 0);
  chrome_ready_ = true;
  last_chrome_state_js_.clear();  // جسر جديد: ادفع الحالة كاملة
  // VIS2FR-02: دفعات مؤجلة حتى لا تضيع حالة مجموعة/
  // favicon أُنشئت قبل جاهزية الجسر.
  for (int delay : {400, 1200, 2500})
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              if (!self->closing_) self->chrome().PushChromeState();
            },
            CefRefPtr<ShellWindow>(host_)),
        delay);
  Log("STARTUP", "chrome-bridge-ready");
  Log("CHROME_UI", "bridge=injected browser=" +
                       std::to_string(chrome_browser_id_));
  PushChromeState();
}
bool ChromeController::HandleChromeQuery(CefRefPtr<CefBrowser> browser,
                                    const std::string& json) {
  // حارس: متصفح الكروم وحده؛ أي صفحة ويب مرفوضة.
  std::string action;
  if (!ChromeJsonString(json, "a", &action)) return false;
  bool from_popup = browser && host_->downloads().dl_popup_browser_id_ != 0 &&
                    browser->GetIdentifier() == host_->downloads().dl_popup_browser_id_;
  if (!browser ||
      (browser->GetIdentifier() != chrome_browser_id_ &&
       !(from_popup && (action == "dl-control" || action == "dl-close"))))
    return false;
  int x = ChromeJsonInt(json, "x", 0);
  int y = ChromeJsonInt(json, "y", 0);
  int i = ChromeJsonInt(json, "i", -1);
  Log("CHROME_UI_ACTION", "a=" + action);
  auto press = [this](CefRefPtr<CefLabelButton> btn) {
    if (btn) OnButtonPressed(btn);
  };
  if (action == "ready") {
    std::string rects;
    ChromeJsonString(json, "q", &rects);
    Log("CHROME_UI", "viewport=" +
                         std::to_string(ChromeJsonInt(json, "w", 0)) +
                         " tb=" + std::to_string(x) + " " + rects);
    chrome_ready_ = true;
    last_chrome_state_js_.clear();
    PushChromeState();
  } else if (action == "close-win") host_->CloseWindow();
  else if (action == "min") { if (host_->window_) host_->window_->Minimize(); }
  else if (action == "max") {
    if (host_->window_) {
      if (host_->window_->IsMaximized()) host_->window_->Restore();
      else host_->window_->Maximize();
    }
  } else if (action == "dl-panel") {
    if (x != 0) host_->downloads().ShowDownloadsPanel(); else host_->downloads().HideDownloadsPanel();
  } else if (action == "dl-close") {
    host_->downloads().HideDownloadsPanel();
  } else if (action == "dl-control") {
    std::string op;
    ChromeJsonString(json, "op", &op);
    host_->downloads().DownloadControl({{"action", op},
                     {"id", std::to_string(i)},
                     {"confirm", "1"}});
    PushChromeState();
    host_->downloads().RefreshDownloadsPanel();
  } else if (action == "update-now") StartUpdateCheck(true, 0);
  else if (action == "new-tab") host_->tabs().OpenTab("onyx://newtab");
  else if (action == "tab" && i >= 0) host_->tabs().ActivateTab(static_cast<size_t>(i));
  else if (action == "tab-close" && i >= 0)
    host_->tabs().CloseTab(static_cast<size_t>(i));
  else if (action == "tab-move") {
    int from = ChromeJsonInt(json, "from", -1);
    int to = ChromeJsonInt(json, "to", -1);
    if (from >= 0 && to >= 0)
      host_->tabs().MoveTab(static_cast<size_t>(from), static_cast<size_t>(to));
  } else if (action == "tab-context" && i >= 0) {
    host_->tabs().menu_tab_index_ = static_cast<size_t>(i);
    host_->menus().ShowTabMenu(tab_search_btn_, CefPoint(x, y));
  } else if (action == "group" && i > 0) {
    if (host_->tabs().collapsed_groups_.count(i)) host_->tabs().collapsed_groups_.erase(i);
    else host_->tabs().collapsed_groups_.insert(i);
    Log("TAB_GROUP_TOGGLED", "group=" + std::to_string(i));
    host_->strip().RebuildTabStrip();
  } else if (action == "tab-menu") {
    host_->tabs().menu_tab_index_ = host_->tabs().active_;
    host_->menus().ShowTabMenu(tab_search_btn_, CefPoint(x, y));
  } else if (action == "menu") {
    host_->menus().OnMenuButtonPressed(menu_btn_, CefPoint(x, y), nullptr);
  } else if (action == "back") press(back_btn_);
  else if (action == "forward") press(forward_btn_);
  else if (action == "reload") {
    if (auto b = host_->tabs().ActiveBrowser()) b->Reload();
  } else if (action == "home") press(home_btn_);
  else if (action == "star") press(star_btn_);
  else if (action == "shields") press(shields_btn_);
  else if (action == "site-info") press(site_info_btn_);
  else if (action == "extensions") press(extensions_btn_);
  else if (action == "ext-manager") {
    if (!host_->private_window_) host_->ShowExtensions("chrome://extensions/");
  } else if (action == "ext-menu") {
    if (!host_->private_window_)
      host_->menus().ShowExtensionsMenu(x, y);
  } else if (action == "ext-popup" || action == "ext-context") {
    std::string id;
    ChromeJsonString(json, "q", &id);
    if (!host_->private_window_ && id.size() == 32) {
      if (action == "ext-context") {
        // PINP-06: يمين الأيقونة قائمة سياق حقيقية.
        host_->menus().ShowExtContextMenu(id, x, y);
      } else {
        for (auto& e : onyx_ext::Installed(g_profile_dir))
          if (e.id == id) host_->menus().OpenExtAction(e, x, y);
      }
    }
    last_chrome_state_js_.clear();
    PushChromeState();
  }
  else if (action == "profile") press(profile_btn_);
  else if (action == "leo") press(leo_btn_);
  else if (action == "wallet") press(wallet_btn_);
  else if (action == "rewards") NavigateActive("onyx://rewards");
  else if (action == "reader") host_->fetch().ExtractActivePage("reader", "reader");
  else if (action == "sidebar")
    host_->strip().SetSidebar(!host_->strip().sidebar_on_, true);
  else if (action == "navigate") {
    std::string q;
    if (ChromeJsonString(json, "q", &q) && !q.empty()) {
      HideSuggestions();
      if (suggestion_sel_ >= 0 &&
          suggestion_sel_ < static_cast<int>(suggestions_.size())) {
        ChooseSuggestion(static_cast<size_t>(suggestion_sel_));
      } else {
        NavigateActive(q);
        if (auto b = host_->tabs().ActiveBrowser()) b->GetHost()->SetFocus(true);
      }
      suggestion_sel_ = -1;
    }
  } else if (action == "suggest") {
    std::string q;
    ChromeJsonString(json, "q", &q);
    chrome_pill_x_ = ChromeJsonInt(json, "x", 8);
    chrome_pill_w_ = ChromeJsonInt(json, "w", 0);
    if (omnibox_) omnibox_->SetText(q);
    suggestion_sel_ = -1;
    ShowSuggestions();
  } else if (action == "suggest-nav") {
    int d = ChromeJsonInt(json, "d", 1);
    if (!suggestions_.empty()) {
      suggestion_sel_ += d;
      if (suggestion_sel_ < 0)
        suggestion_sel_ = static_cast<int>(suggestions_.size()) - 1;
      if (suggestion_sel_ >= static_cast<int>(suggestions_.size()))
        suggestion_sel_ = 0;
      ShowSuggestions();
    }
  } else if (action == "suggest-hide") {
    // مهلة حتى تصل نقرة صف اقتراح قبل الإخفاء.
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              if (!self->closing_) self->chrome().HideSuggestions();
            },
            CefRefPtr<ShellWindow>(host_)),
        200);
  } else {
    return false;
  }
  RefreshChrome();
  return true;
}
void ChromeController::PushChromeState() {
  if (!chrome_ready_ || !chrome_view_ || !chrome_view_->GetBrowser())
    return;
  // CORE-EXT-PIN-POPUP: حسم نيات pin في تفضيل Chromium
  // الحي/الملف وتغيير أصلي غلبها، قبل بناء حالة الشريط
  // فتعكس الأيقونات الحقيقة لا نية قديمة. خاصة لا تمس
  // بروفايل العادية أبدًا.
  if (!host_->private_window_ &&
      onyx_ext::SyncPinPending(
          g_profile_dir,
          chrome_view_->GetBrowser()->GetHost()
              ->GetRequestContext()))
    last_chrome_state_js_.clear();
  Tab* tab = host_->tabs().ActiveTab();
  // WAVE12-CHROME: NTP بلا عنوان ظاهر كما Brave؛
  // placeholder باسم محرك البحث المختار بلغة الواجهة.
  bool newtab = tab && tab->url == "onyx://newtab";
  std::string url = newtab ? "" : (tab ? DisplayUrl(*tab) : "");
  std::string engine = g_profile.search_engine == "google" ? "Google"
      : g_profile.search_engine == "bing" ? "Bing" : "DuckDuckGo";
  std::string placeholder = Rtl()
      ? "البحث في " + engine + " أو كتابة عنوان URL"
      : "Search " + engine + " or type a URL";
  bool internal = tab && tab->url.rfind("onyx://", 0) == 0;
  auto browser = host_->tabs().ActiveBrowser();
  // TEAM29: حالة الرجوع/التقدم من شريحة المتصفح الحي
  // ومن مرآة سجل المضيف معًا (كأزرار المضيف الأصلية
  // في RefreshChrome)؛ شريحة المتصفح وحدها كانت تُخفت
  // الرجوع وهدف رجوع مضيف قائم (مستعاد/معلَّق).
  auto nav_target_exists = [&](bool back) {
    if (!tab || tab->nav.index < 0) return false;
    int step = back ? -1 : 1;
    for (int k = tab->nav.index + step; k >= 0 &&
         k < static_cast<int>(tab->nav.entries.size()); k += step)
      if (!tab->nav.entries[k].post) return true;
    return false;
  };
  bool can_back = (browser && browser->CanGoBack()) ||
                  nav_target_exists(true);
  bool can_forward = (browser && browser->CanGoForward()) ||
                     nav_target_exists(false);
  bool bookmarked = false;
  if (tab)
    for (auto& sc : g_profile.shortcuts)
      bookmarked = bookmarked || sc.second == tab->url;
  std::string js = "window.__onyxState&&__onyxState({\"url\":\"" +
                   ChromeJsonEscape(url) + "\",\"internal\":" +
                   (internal ? "true" : "false") + ",\"canBack\":" +
                   (can_back ? "true" : "false") +
                   ",\"canForward\":" +
                   (can_forward ? "true" : "false") +
                   ",\"bookmarked\":" +
                   (bookmarked ? "true" : "false") + ",\"upd\":\"" +
                   [&] {
                     std::lock_guard<std::mutex> lk(g_update_mu);
                     return g_update_available_version;
                   }() +
                   "\",\"scale\":" +
                   std::to_string(chrome_scale_milli_) +
                   // Fix D: الكروم يأخذ الفعلي من المحلل
                   // الواحد لا theme القديم وحده.
                   ",\"appearance\":\"" +
                   std::string(AppearanceDark() ? "dark" : "light") +
                   "\",\"home\":" +
                   (g_profile.show_home_button ? "true" : "false") +
                   ",\"wide\":" +
                   (g_profile.location_bar_is_wide ? "true" : "false") +
                   ",\"lang\":\"" + g_profile.lang +
                   "\",\"placeholder\":\"" +
                   ChromeJsonEscape(placeholder) +
                   "\",\"tabs\":[";
  for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
    std::string title = host_->tabs().tabs_[i].title;
    if (title == "New Tab" && Rtl()) title = "تبويب جديد";
    if (title.empty()) title = host_->tabs().tabs_[i].url;
    if (i) js += ",";
    bool gblack = true;
    cef_color_t gc = host_->tabs().tabs_[i].group_id > 0
        ? GroupChipColor(host_->tabs().tabs_[i].group_id, &gblack,
                         host_->tabs().tabs_[i].group_color)
        : 0;
    char ghex[8] = "#5f6368";
    if (gc)
      std::snprintf(ghex, sizeof(ghex), "#%02x%02x%02x",
                    CefColorGetR(gc), CefColorGetG(gc),
                    CefColorGetB(gc));
    js += "{\"title\":\"" + ChromeJsonEscape(title) +
          "\",\"active\":" + (i == host_->tabs().active_ ? "true" : "false") +
          ",\"fav\":\"" + host_->tabs().tabs_[i].favicon_data +
          "\",\"gid\":" + std::to_string(host_->tabs().tabs_[i].group_id) +
          ",\"gname\":\"" + ChromeJsonEscape(host_->tabs().tabs_[i].group_name) +
          "\",\"gcolor\":\"" + ghex +
          "\",\"gblack\":" + (gblack ? "true" : "false") +
          ",\"collapsed\":" +
          (host_->tabs().collapsed_groups_.count(host_->tabs().tabs_[i].group_id) ? "true"
                                                      : "false") +
          "}";
  }
  js += "],\"dl\":[";
  {
    std::ifstream din(host_->DataDir() + "/downloads.txt");
    std::string line;
    std::vector<std::string> rows;
    while (std::getline(din, line))
      if (!line.empty()) rows.push_back(line);
    size_t shown = 0;
    for (size_t ri = rows.size(); ri-- > 0 && shown < 6;) {
      std::vector<std::string> f;
      size_t st = 0;
      while (true) {
        size_t t = rows[ri].find('\t', st);
        if (t == std::string::npos) { f.push_back(rows[ri].substr(st)); break; }
        f.push_back(rows[ri].substr(st, t - st));
        st = t + 1;
      }
      if (f.size() < 7) continue;
      if (shown++) js += ",";
      js += "{\"id\":" + f[0] + ",\"name\":\"" +
            ChromeJsonEscape(f[3]) + "\",\"recv\":" + f[4] +
            ",\"total\":" + f[5] + ",\"state\":\"" + f[6] + "\"}";
    }
  }
  // EXT-002: إضافات أصلية مثبتة لشريط الأدوات
  // (مثبتة pin تظهر؛ الكل في قائمة اللغز/المدير).
  js += "],\"ext\":[";
  if (!host_->private_window_) {
    bool first = true;
    for (auto& e : onyx_ext::Installed(g_profile_dir)) {
      if (!first) js += ",";
      first = false;
      js += "{\"id\":\"" + e.id + "\",\"name\":\"" +
            ChromeJsonEscape(e.name) + "\",\"pinned\":" +
            (e.pinned ? "true" : "false") + ",\"enabled\":" +
            (e.enabled ? "true" : "false") + ",\"icon\":\"" +
            onyx_ext::IconDataUri(e.icon_path) + "\"}";
    }
  }
  js += "]})";
  if (js == last_chrome_state_js_) return;
  last_chrome_state_js_ = js;
  auto frame = chrome_view_->GetBrowser()->GetMainFrame();
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}
void ChromeController::SetChromeDragRegions(
    const std::vector<CefDraggableRegion>& regions) {
  if (!host_->window_ || !chrome_view_) return;
  CefPoint origin(0, 0);
  chrome_view_->ConvertPointToWindow(origin);
  std::vector<CefDraggableRegion> shifted = regions;
  for (auto& r : shifted) {
    r.bounds.x += origin.x;
    r.bounds.y += origin.y;
  }
  host_->window_->SetDraggableRegions(shifted);
  Log("CHROME_UI", "drag_regions=" + std::to_string(shifted.size()));
}
void ChromeController::RefreshChrome() {
  if (host_->closing_) return;  // H1
  PushChromeState();  // TEAM28: مزامنة كروم الويب
  // CLOSE-02: إعادة تطبيق ثيم الأزرار بعد الإظهار؛
  // التطبيق عند الإنشاء وحده تركه أبيض في اللقطات.
  if (host_->window_) {
    // TEAM10: تشخيص ألوان الثيم الفعلية مرة واحدة؛
    // إعادة الضبط بعد الإظهار كانت تبيّض الأزرار.
    static bool probed = false;
    if (!probed && host_->strip().tab_strip_) {
      probed = true;
      auto hex = [](cef_color_t c) {
        char b[16];
        std::snprintf(b, sizeof(b), "%08x", static_cast<unsigned>(c));
        return std::string(b);
      };
      Log("THEME_PROBE",
          "btn=" + hex(host_->strip().tab_strip_->GetThemeColor(CEF_ColorButtonBackground)) +
              " menu=" + hex(host_->strip().tab_strip_->GetThemeColor(CEF_ColorMenuBackground)) +
              " primary=" +
              hex(host_->strip().tab_strip_->GetThemeColor(CEF_ColorPrimaryBackground)) +
              " sys=" + hex(host_->strip().tab_strip_->GetThemeColor(CEF_ColorSysSurface)) +
              " strip_bg=" + hex(host_->strip().tab_strip_->GetBackgroundColor()));
    }
  }
  if (toolbar_) toolbar_->SetBackgroundColor(AppearanceColor(AppearancePalette().toolbar));
  if (host_->strip().bookmarks_bar_) host_->strip().bookmarks_bar_->SetBackgroundColor(AppearanceColor(AppearancePalette().bookmarks_bg));
  if (host_->strip().tab_strip_) host_->strip().tab_strip_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  if (host_->strip().sidebar_rail_) host_->strip().sidebar_rail_->SetBackgroundColor(AppearanceColor(AppearancePalette().sidebar_bg));
  if (host_->strip().vtab_panel_) host_->strip().vtab_panel_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
  for (auto& pb : host_->strip().pill_bgs_) pb.first->SetBackgroundColor(pb.second);
  Tab* tab = host_->tabs().ActiveTab();
  if (!tab || !omnibox_) return;
  // TEAM18: شريحة ONYX RUST للصفحات الداخلية، وقفل/
  // معلومات الموقع للويب — كما شريحة Chrome في الصورة
  // بهويتنا لا بهويته.
  {
    bool internal = tab->url.rfind("onyx://", 0) == 0;
    if (identity_chip_) identity_chip_->SetVisible(internal);
    if (site_info_btn_) site_info_btn_->SetVisible(!internal);
    if (home_btn_) home_btn_->SetVisible(g_profile.show_home_button);
  }
  if (omnibox_->GetText().ToString() != DisplayUrl(*tab) &&
      !omnibox_->HasFocus()) {
    omnibox_->SetText(DisplayUrl(*tab));
  }
  auto browser = host_->tabs().ActiveBrowser();
  // TABSTATE: الزر يعمل أيضًا بسجل مستعاد خارج شريحة
  // المتصفح الحي (رجوع/تقدم مضيف)، متخطيًا إدخالات POST.
  auto nav_target_exists = [&](bool back) {
    if (tab->nav.index < 0) return false;
    int step = back ? -1 : 1;
    for (int k = tab->nav.index + step; k >= 0 &&
         k < static_cast<int>(tab->nav.entries.size()); k += step)
      if (!tab->nav.entries[k].post) return true;
    return false;
  };
  if (back_btn_)
    back_btn_->SetEnabled((browser && browser->CanGoBack()) ||
                          nav_target_exists(true));
  if (forward_btn_) {
    bool can_forward = (browser && browser->CanGoForward()) ||
                       nav_target_exists(false);
    forward_btn_->SetEnabled(can_forward);
    // TEAM26 قص المرجع: لا سهم تقدم حين لا تقدم.
    forward_btn_->SetVisible(can_forward);
  }
  // H4: أيقونتا القفل/النجمة كانتا تُرسمان من جديد مع
  // كل RefreshChrome؛ تُرسمان عند تغيّر حالتهما فقط
  // (آمن/مفضلة/اتجاه لغة الاسم الميسّر).
  {
    bool secure = tab->url.rfind("https://", 0) == 0;
    bool marked = false;
    for (auto& sc : g_profile.shortcuts)
      marked = marked || sc.second == tab->url;
    int icon_state = (secure ? 1 : 0) | (marked ? 2 : 0) | (Rtl() ? 4 : 0);
    if (icon_state != chrome_icon_state_) {
      chrome_icon_state_ = icon_state;
      namespace design = onyx::soft_chrome;
      if (site_info_btn_) {
        auto img = icon::MakeRect(
            secure ? icon::kLock : icon::kGlobe,
            design::kLocationButtonWidth, design::kLocationRowHeight,
            design::kLocationGlyph, color::kCream, color::kPill);
        auto img_hover = icon::MakeRect(
            secure ? icon::kLock : icon::kGlobe,
            design::kLocationButtonWidth, design::kLocationRowHeight,
            design::kLocationGlyph, color::kCream, color::kPill,
            color::kChromeHover);
        site_info_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        site_info_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
        site_info_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
        site_info_btn_->SetAccessibleName(
            Rtl() ? (secure ? "معلومات الموقع: اتصال آمن"
                            : "معلومات الموقع")
                  : (secure ? "Site information: secure connection"
                            : "Site information"));
      }
      if (star_btn_) {
        auto img = icon::MakeRect(
            marked ? icon::kStarFilled : icon::kStar,
            design::kLocationButtonWidth, design::kLocationRowHeight,
            design::kLocationGlyph,
            marked ? color::kAccent : color::kCream, color::kPill);
        auto img_hover = icon::MakeRect(
            marked ? icon::kStarFilled : icon::kStar,
            design::kLocationButtonWidth, design::kLocationRowHeight,
            design::kLocationGlyph,
            marked ? color::kAccent : color::kCream, color::kPill,
            color::kChromeHover);
        star_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        star_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
        star_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
      }
    }
  }
  if (shields_btn_) {
    std::string count =
        std::to_string(host_->fetch().SiteBlockedCount(onyx::HostOf(tab->url)));
    if (shields_count_text_ != count) {
      shields_count_text_ = count;
      namespace design = onyx::soft_chrome;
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
      shields_btn_->SetAccessibleName(
          (Rtl() ? "الحماية، محجوب: " : "Shields, blocked: ") +
          count);
      shields_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      shields_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
      shields_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
    }
  }
  host_->strip().RebuildBookmarksBar();
  if (host_->strip().bookmarks_bar_) {
    host_->strip().bookmarks_bar_->SetVisible(
        g_profile.bookmarks_bar_always ||
        (g_profile.bookmarks_bar && tab->url == "onyx://newtab"));
  }
  if (host_->window_) host_->window_->Layout();
  // آخر خطوة: خلفيات الحبوب بعد أي Layout/تغير ثيم.
  for (auto& pb : host_->strip().pill_bgs_) pb.first->SetBackgroundColor(pb.second);
  // H4/H1: مهمة ألوان واحدة معلّقة فقط (كانت مهمة لكل
  // RefreshChrome) ولا لمس لعروض نافذة تُغلق.
  if (!host_->strip().pill_color_task_pending_ && !host_->closing_) {
    host_->strip().pill_color_task_pending_ = true;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              self->strip().pill_color_task_pending_ = false;
              if (self->closing_) return;
              for (auto& pb : self->strip().pill_bgs_)
                pb.first->SetBackgroundColor(pb.second);
              if (self->strip().tab_strip_)
                self->strip().tab_strip_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
              if (self->strip().vtab_panel_)
                self->strip().vtab_panel_->SetBackgroundColor(AppearanceColor(AppearancePalette().strip));
            },
            CefRefPtr<ShellWindow>(host_)),
        400);
  }
}
void ChromeController::NavigateActive(const std::string& input) {
  Tab* tab = host_->tabs().ActiveTab();
  if (!tab) return;
  std::string url = ResolveInput(input);
  Log("NAVIGATE", SafeUrlForLog(url));
  // WSJR-04: mailto/tel/sms معالج خارجي عند
  // Brave؛ لا معالج عندنا بعد فيُعلن غيابه بسجل
  // مخطط فقط ويفتح blank، بدل تنقّل https مخادع
  // أو بحث بالعنوان أو إطلاق تطبيق صامت.
  for (const char* scheme : {"mailto:", "tel:", "sms:"}) {
    if (url.rfind(scheme, 0) == 0) {
      Log("EXTERNAL_HANDLER_UNAVAILABLE",
          std::string("scheme=") + scheme);
      if (omnibox_) omnibox_->SetText("about:blank");
      host_->tabs().LoadIntoTab(*tab, "about:blank");
      return;
    }
  }
  // EXT-TITLE: حسم تعارض EXT-002/VIS2FR-09 بدليل
  // الأصل: brave://extensions صفحة تبويب (رابط إعدادات
  // Brave يفتح chrome://extensions بـ_self في
  // brave_default_extensions_page.ts) بعنوان
  // Extensions/الإضافات، فonyx://extensions تتنقّل
  // في التبويب نفسه لصفحتنا الحقيقية ولا تفتح نافذة
  // منفصلة. المدير الأصلي Chrome style (EXT-002،
  // التثبيت المباشر بزر «Add to ONYX RUST» يعمل هناك
  // فقط لأن تبويب Alloy لا يثبّت) يبقى سطحًا بمدخل
  // صريح داخل صفحة التبويب (action=native-manager)
  // ومن قائمة puzzle؛ والمتجر وحده يفتح فيه مباشرة
  // أدناه. الخاصة بلا مدير أصلي كBrave، وصفحة
  // التبويب فيها للعرض فقط.
  if (url == "chrome://extensions" || url == "chrome://extensions/" ||
      url == "brave://extensions" || url == "brave://extensions/") {
    if (omnibox_) omnibox_->SetText("onyx://extensions");
    host_->tabs().LoadIntoTab(*tab, "onyx://extensions");
    return;
  }
  if (!host_->private_window_ &&
      url == "onyx://extensions?action=native-manager") {
    host_->ShowExtensions("chrome://extensions/");
    return;
  }
  // CORE-WEBSTORE-RELABEL-SHELL + WSRR-09: نطاق
  // المتجر نفسه الذي تعيد إعادة التسمية تسمية
  // أزراره (نطاقا manifest مكوّن Brave) بقرار Rust
  // وحده (onyx_is_webstore_url، مصدر crates/browser)
  // لا مرآة بادئات C++ تتباعد: مخادع مثل
  // chromewebstore.google.com.evil.example وuserinfo
  // لا يفتح المدير، والأشكال الشرعية (عارٍ/استعلام/
  // منفذ/نقطة أخيرة/حالة أحرف) تفتحه ويُطبَّع
  // رابطها عند التحميل فيسري الحقن.
  if (!host_->private_window_ && onyx_is_webstore_url(url.c_str())) {
    host_->ShowExtensions(url);
    return;
  }
  if (url.rfind("onyx://", 0) == 0) {
    // S7-03: رابط فعل داخلي مكتوب يدويًا قد يحمل سرًا في
    // query؛ يُنزع من شريط العنوان فورًا حتى وهو مركز
    // (RefreshChrome لا يلمس الشريط المركز) وقبل أي تحميل.
    if (omnibox_) omnibox_->SetText(SafeInternalTabUrl(url));
    host_->tabs().LoadIntoTab(*tab, url);
    return;
  }
  // TABSTATE: قياس تمرير الصفحة المغادَرة قبل التنقّل؛
  // الرد يحفظه في إدخالها ولو وصل بعد بدء التحميل.
  if (tab->url.rfind("http", 0) == 0) host_->lifecycle().RequestTabState(*tab, true);
  tab->last_active_s = NowS();  // H3: بدء التنقّل نشاط
  tab->url = url;
  tab->has_pending_scroll = false;  // TABSTATE
  tab->scroll_x = 0;
  tab->scroll_y = 0;
  if (auto browser = host_->tabs().ActiveBrowser())
    browser->GetMainFrame()->LoadURL(url);
  RefreshChrome();
  host_->session().SaveSession();
}
void ChromeController::OnButtonPressed(CefRefPtr<CefButton> button) {
  int id = button->GetID();
  auto browser = host_->tabs().ActiveBrowser();
  // TEAM14: نقرة خارج القائمة على طبقة الالتقاط تغلقها
  // وتبتلع النقرة؛ أي زر كروم آخر يغلقها ثم ينفذ فعله.
  if (id == 400000) {
    host_->menus().DismissDarkMenu("outside");
    return;
  }
  if (id == 400001) {
    host_->menus().DismissExtPopup("outside");
    return;
  }
  // PINPR-05: زاوية بطاقة القائمة (400003) جزء منها؛
  // نقرها لا يغلق قائمة ولا فقاعة.
  if (id == 400003) return;
  if (host_->menus().menu_overlay_ && !(id >= 100000 && id < 400000))
    host_->menus().DismissDarkMenu("chrome");
  // TEAM12: صفوف القائمة الداكنة أولًا (معرفاتها فوق
  // كل النطاقات القائمة فلا تلتبس بمجموعة/اختصار).
  // TEAM16-RECORDING: صف قائمة داكنة لا يُنفَّذ
  // داخل ضغطة زره نفسه؛ كان RenderDarkMenu/
  // HideDarkMenu يدمّر overlay الحاوي للزر المضغوط
  // أثناء حدثه فينهار المضيف SIGSEGV وتسودّ
  // النافذة (مقاس: «منتجات ONYX» وصف إعدادات
  // كلاهما rc=-11 بعد DARK_MENU/NAVIGATE). التنفيذ
  // في مهمة UI التالية بعد اكتمال حدث الضغطة،
  // بحارس جيل القائمة فلا يعمل صف قائمة استُبدلت.
  if (id == 300000 || (id >= 100000 && id < 300000)) {
    int generation = host_->menus().menu_generation_;
    CefPostTask(TID_UI,
                base::BindOnce(
                    [](CefRefPtr<ShellWindow> self, int row_id,
                       int generation) {
                      self->menus().HandleDarkMenuRow(row_id, generation);
                    },
                    CefRefPtr<ShellWindow>(host_), id, generation));
    return;
  }
  // TEAM16-RECORDING: الإشارات قبل المجموعات وبنطاق
  // محدود؛ كان فحص id>=kBtnGroupBase أولًا فيبتلع
  // 5000+i ويطوي مجموعة وهمية بدل فتح الإشارة.
  if (id >= kBtnBookmarkBase && id < kBtnBookmarkBase + kBtnBookmarkMax) {
    size_t i = static_cast<size_t>(id - kBtnBookmarkBase);
    Log("BOOKMARK_BAR_CLICK", "index=" + std::to_string(i));
    if (i < g_profile.shortcuts.size())
      NavigateActive(g_profile.shortcuts[i].second);
  } else if (id == kBtnNewTab || id == kBtnVerticalCollapse ||
             (id >= kBtnTabBase && id < kBtnBookmarkBase)) {
    // TEAM17-TAB-SIDEBAR: تبديل/إغلاق/مجموعة/جديد/
    // طي عمودي كلها تعيد بناء شريط التبويبات
    // (ActivateTab/CloseTab/OpenTab/RebuildTabStrip)
    // فتدمّر حبة الزر المضغوط داخل حدث ضغطته نفسه؛
    // CEF Views يكمل إرسال الحدث لعرض ميت فينهار
    // المضيف SIGSEGV متقطعًا (مُعاد إنتاجه حيًا تحت
    // تسجيل/حمل: TAB_DRAG_PRESS from=0 ثم rc=-11
    // عند الإفلات، نفس نمط قائمة TEAM16). التنفيذ
    // في مهمة UI التالية بعد اكتمال الحدث؛ النطاقات
    // 100..4999 هي أزرار الشريط كلها (تبويب/إغلاق/
    // مجموعة) بلا تداخل مع إشارات 5000+.
    Log("CHROME_BUTTON_DEFERRED", "id=" + std::to_string(id));
    CefPostTask(TID_UI,
                base::BindOnce(
                    [](CefRefPtr<ShellWindow> self, int btn_id) {
                      self->chrome().HandleDeferredChromeButton(btn_id);
                    },
                    CefRefPtr<ShellWindow>(host_), id));
    return;
  } else if (id >= kBtnSuggestionBase && id < kBtnSuggestionBase + 8) {
    ChooseSuggestion(static_cast<size_t>(id - kBtnSuggestionBase));
  } else if (id == kBtnSidebarBase + 7) {
    // FIX-C: Talk من السكة يفتح اللوحة الجانبية لا
    // صفحة كاملة (كـLeo/Wallet أدناه).
    host_->strip().ToggleSidebarPanel("talk");
  } else if (id >= kBtnSidebarBase && id < kBtnSidebarBase + 8) {
    // WAVE12-CHROME: فهارس السكة بترتيب Brave؛ Talk
    // فهرس 7 جديد، والباقي بفهارسه القديمة نفسها.
    static const char* kPages[] = {"onyx://bookmarks", "onyx://extensions",
                                   "onyx://playlist",  "onyx://history",
                                   "onyx://downloads", "onyx://reader",
                                   "onyx://settings", "onyx://talk"};
    NavigateActive(kPages[id - kBtnSidebarBase]);
  } else {
    switch (id) {
      case kBtnBack: host_->lifecycle().BackForward(true); break;
      case kBtnForward: host_->lifecycle().BackForward(false); break;
      case kBtnReload: if (browser) browser->Reload(); break;
      case kBtnHome:
        NavigateActive(onyx::HomeButtonUrl(g_profile,
                                           host_->private_window_));
        break;
      case kBtnShields: host_->menus().ShowShieldsPanel(); break;
      // TEAM17: درع داخل حبة العنوان يفتح اللوحة نفسها،
      // وإضافات/بروفايل/إضافة جانبي لصفحاتها الحقيقية
      // (بروفايل = إعدادات الحساب/المظهر عندنا معلنًا،
      // وإضافة جانبي = مدير الإشارات حيث تُدار المواقع).
      case kBtnShieldsIn: host_->menus().ShowShieldsPanel(); break;
      case kBtnExtensions:
        if (!host_->private_window_) host_->ShowExtensions("chrome://extensions/");
        break;
      // WAVE14-UI: Apps يفتح صفحة التطبيقات الحقيقية
      // onyx://apps (موجة 13 كانت تفتح extensions
      // لعدم وجود صفحة Apps بعد).
      case kBtnApps:
        Log("APPS_BAR_CLICK", "apps");
        NavigateActive("onyx://apps");
        break;
      case kBtnProfile: NavigateActive("onyx://settings"); break;
      case kBtnSidebarAdd: NavigateActive("onyx://bookmarks"); break;
      case kBtnStar: host_->history().AddBookmarkForActive(); break;
      case kBtnWallet: host_->strip().ToggleSidebarPanel("wallet"); break;
      case kBtnLeo: host_->strip().ToggleSidebarPanel("leo"); break;
      case kBtnVerticalToggle: host_->strip().ToggleVerticalTabs(); break;
      // kBtnVerticalCollapse/kBtnNewTab مؤجلان أعلاه
      // (HandleDeferredChromeButton) لا هنا.
      case kBtnSiteInfo: host_->menus().ShowSiteInfo(); break;
      case kBtnSidebarToggle: host_->strip().ToggleSidebar(); break;
      case kBtnSidebarPanelClose: host_->strip().HideSidebarPanel(); break;
      case kBtnMin: if (host_->window_) host_->window_->Minimize(); break;
      case kBtnMax:
        if (host_->window_) {
          if (host_->window_->IsMaximized()) host_->window_->Restore();
          else host_->window_->Maximize();
        }
        break;
      case kBtnCloseWin: host_->CloseWindow(); break;
      case kBtnFindPrev: host_->page().RunFind(false, true); break;
      case kBtnFindNext: host_->page().RunFind(true, true); break;
      case kBtnFindClose: host_->page().CloseFindBar(); break;
    }
  }
  RefreshChrome();
}
void ChromeController::HandleDeferredChromeButton(int id) {
  if (host_->closing_) return;  // H1: لا تنفيذ لنافذة تُغلق
  if (id == kBtnNewTab) {
    host_->tabs().OpenTab("onyx://newtab");
  } else if (id == kBtnVerticalCollapse) {
    host_->strip().ToggleVerticalCollapsed();
  } else if (id >= kBtnGroupBase && id < kBtnBookmarkBase) {
    int gid = id - kBtnGroupBase;
    if (host_->tabs().collapsed_groups_.count(gid)) host_->tabs().collapsed_groups_.erase(gid);
    else host_->tabs().collapsed_groups_.insert(gid);
    Log("TAB_GROUP_TOGGLED", "group=" + std::to_string(gid));
    host_->strip().RebuildTabStrip();
  } else if (id >= kBtnTabCloseBase && id < kBtnGroupBase) {
    host_->tabs().CloseTab(static_cast<size_t>(id - kBtnTabCloseBase));
  } else if (id >= kBtnTabBase && id < kBtnTabCloseBase) {
    size_t index = static_cast<size_t>(id - kBtnTabBase);
    // الفهرس قد يبطل بين الضغطة والمهمة إن تغيرت
    // التبويبات؛ ActivateTab نفسها تحرس الحدود.
    Log("TAB_SWITCH", "index=" + std::to_string(index) + " deferred=1");
    host_->tabs().ActivateTab(index);
  }
  RefreshChrome();
}
void MenuController::HandleDarkMenuRow(int id, int generation) {
  if (host_->closing_ || !menu_overlay_ || generation != menu_generation_)
    return;
  Log("DARK_MENU_ROW", "id=" + std::to_string(id));
  if (id == 300000) {  // رجوع من قائمة فرعية
    RenderDarkMenu(menu_root_, "");
    host_->chrome().RefreshChrome();
    return;
  }
  if (id >= 200000 && id < 300000) {
    size_t sub = static_cast<size_t>(id - 200000);
    if (sub < menu_subs_.size())
      RenderDarkMenu(menu_subs_[sub], menu_sub_titles_[sub]);
    host_->chrome().RefreshChrome();
    return;
  }
  if (id >= 100000 && id < 200000) {
    int command = id - 100000;
    // TEAM13: اختيار من قائمة السياق يعود عبر callback
    // CEF مرة واحدة (أمر افتراضي ينفذه المحرك، وأمر
    // ONYX يصل OnContextMenuCommand)؛ لا ExecuteCommand
    // هنا حتى لا ينفَّذ الأمر مرتين أو بلا params.
    if (menu_kind_ == "context" && ctx_menu_callback_) {
      auto cb = ctx_menu_callback_;
      ctx_menu_callback_ = nullptr;
      if (menu_overlay_) {
        menu_overlay_->Destroy();
        menu_overlay_ = nullptr;
      }
      if (menu_scrim_overlay_) {
        menu_scrim_overlay_->Destroy();
        menu_scrim_overlay_ = nullptr;
        menu_scrim_view_ = nullptr;
      }
      menu_kind_.clear();
      Log("CONTEXT_MENU", "command=" + std::to_string(command));
      cb->Continue(command, static_cast<cef_event_flags_t>(0));
      host_->chrome().RefreshChrome();
      return;
    }
    // FIX-C: صفّا التحكم المدمجان كما Brave لا
    // يغلقان القائمة: التكبير +/−/% يأخذ النقرة
    // وينتظر حتى ينتهي المستخدم (كان يغلق فيضطر
    // لإعادة فتح القائمة لكل خطوة)، وثلاثي الشريط
    // الجانبي كذلك. التحديث في المكان: نسبة % ولون
    // المحدد، بلا إعادة رسم تفقد موضع التمرير.
    // ملء الشاشة وبقية الأوامر تغلق كما كانت.
    const bool keep_open =
        command == kMenuZoomIn || command == kMenuZoomOut ||
        command == kMenuZoomReset || command == kMenuSidebarOn ||
        command == kMenuSidebarAutohide || command == kMenuSidebarOff;
    if (!keep_open) HideDarkMenu();
    ExecuteCommand(nullptr, command, static_cast<cef_event_flags_t>(0));
    if (keep_open) {
      Tab* tab = host_->tabs().ActiveTab();
      double zoom = tab ? tab->zoom : 0.0;
      int pct = static_cast<int>(std::lround(100.0 * std::pow(1.2, zoom)));
      if (menu_zoom_pct_btn_)
        menu_zoom_pct_btn_->SetText(std::to_string(pct) + "%");
      std::string mode = host_->strip().SidebarMode();
      const char* modes[] = {"on", "autohide", "off"};
      for (size_t k = 0; k < menu_sidebar_btns_.size() && k < 3; ++k) {
        bool selected = mode == modes[k];
        auto& btn = menu_sidebar_btns_[k];
        if (!btn) continue;
        btn->SetBackgroundColor(selected
            ? CefColorSetARGB(255, 232, 240, 254)
            : CefColorSetARGB(255, 255, 255, 255));
        btn->SetEnabledTextColors(selected
            ? CefColorSetARGB(255, 26, 115, 232)
            : CefColorSetARGB(255, 32, 33, 36));
        btn->SetTextColor(CEF_BUTTON_STATE_NORMAL, selected
            ? CefColorSetARGB(255, 26, 115, 232)
            : CefColorSetARGB(255, 32, 33, 36));
      }
      Log("DARK_MENU_KEEP_OPEN",
          "command=" + std::to_string(command) +
              " zoom_pct=" + std::to_string(pct) +
              " sidebar=" + mode + " open=1");
    }
    host_->chrome().RefreshChrome();
    return;
  }
  host_->chrome().RefreshChrome();
}
void ChromeController::OnButtonStateChanged(CefRefPtr<CefButton> button) {
  // TEAM9/VIS-01 + TEAM13: hover حبة غير نشطة بأسلوب
  // Rust الكامل (style2) على الحبة كلها: لوحاتها
  // وفواصلها وأزرارها، لا زر العنوان وحده كما قبل
  // فكانت بقية الحبة بلون آخر. النشط ثابت. الفاصل
  // يختفي عند hover كما يقول النموذج (separator).
  int id = button->GetID();
  if (id < kBtnTabBase || id >= kBtnTabCloseBase) return;
  size_t index = static_cast<size_t>(id - kBtnTabBase);
  if (index >= host_->tabs().tabs_.size() || index == host_->tabs().active_) return;
  bool hovered = button->GetState() == CEF_BUTTON_STATE_HOVERED;
  unsigned char rgb[10] = {0, 0, 0, 0, 0, 0, 0, 0, 0, 0};
  onyx_tab_pill_style2(0, hovered ? 1 : 0, rgb);
  cef_color_t bg = host_->strip().vertical_tabs_
      ? CefColorSetARGB(255, rgb[0], rgb[1], rgb[2])
      : (hovered ? color::kStripHover : color::kStrip);
  cef_color_t fg = host_->strip().vertical_tabs_
      ? CefColorSetARGB(255, rgb[3], rgb[4], rgb[5])
      : color::kCream;
  for (auto& panel : host_->strip().pill_hover_panels_[index])
    if (panel) panel->SetBackgroundColor(bg);
  for (auto& btn : host_->strip().pill_hover_btns_[index]) {
    if (!btn) continue;
    btn->SetBackgroundColor(bg);
    btn->SetEnabledTextColors(fg);
  }
  // TEAM20: صور الأزرار كاملة الخلفية تتبع hover الحبة.
  for (auto& bi : host_->strip().pill_btn_images_[index]) {
    if (!bi.btn) continue;
    auto img = hovered ? bi.hover : bi.normal;
    bi.btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    bi.btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    bi.btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
  }
  // TEAM21: قطع الجناحين تتبع hover الحبة (شكل عائم
  // مدوّر لغير النشط) فلا تبقى بلون الشريط وحده.
  for (auto& seg : host_->strip().pill_wing_segments_[index]) {
    if (std::get<0>(seg))
      std::get<0>(seg)->SetBackgroundColor(
          hovered ? std::get<2>(seg) : std::get<1>(seg));
  }
  // TEAM18: زوايا مدوّرة بلون hover نفسه وخارجها لون
  // الشريط (حد غير النشط هو لون الحبة أصلًا).
  for (auto& corner : host_->strip().pill_corner_btns_[index]) {
    if (!corner.btn) continue;
    auto img = icon::PillCornerR(
        corner.left, corner.top, layout::kMirrorTabRadius,
        host_->strip().vertical_tabs_ ? 4 : 13,
        host_->strip().vertical_tabs_ ? 24 : onyx::soft_chrome::kTabRowHeight, bg,
        bg, color::kStrip);
    corner.btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    corner.btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    corner.btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
  }
}
