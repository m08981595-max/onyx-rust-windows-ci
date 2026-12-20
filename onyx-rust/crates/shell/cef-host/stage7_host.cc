// ONYX RUST — مضيف مرحلة 7 فوق 6 و4 و5 و2 و3: قدرات متبقية
// (قراءة/ترجمة/أخبار/Playlist/Leo/مزامنة محلية) فوق CEF Alloy.
// مضيف مرحلة 6: تعليق تبويبات فعلي
// واسترداد جلسة/PDF/طباعة/وسائط/RTL فوق CEF Alloy (Linux إثباتًا).
// مرحلتا 4 و5 فوق 2 و3: تنزيلات/إشارات/سجل/خزنة/أذونات/مسح/إضافات/محفظة فوق CEF Alloy (Linux إثباتًا).
//
// القرار الملزم (SPEC-AR.md بندا 22 و23، CORE-BUILD-PLAN-AR.md مرحلة 1):
// متصفح شغال فوق Chromium، نفس Brave شكلًا واستعمالًا بأكواد أقل،
// WebView2 أولًا على ويندوز وCEF بديل خلف حدود المحرك وإثبات Linux.
// هذا الملف هو تنفيذ CEF خلف الحدود: نافذة Views أصلية (تبويبات،
// شريط عنوان، أزرار، قائمة، صفحة بداية) وكل تبويب CefBrowserView
// يعرض صفحة حقيقية. منطق الحالة النقي في مكتبة Rust
// (crates/shell/src/browser.rs وomnibox.rs وbrave_layout.rs)؛
// الأبعاد هنا مرآة brave_layout.rs المأخوذة من سورس Brave
// (layout_constants.cc)، والهوية أسود/أبيض (theme.rs).
//
// التكافؤ البصري والاستعمالي (docs/CORE-VISUAL-PARITY-AR.md):
// أيقونات حقيقية مرسومة بالكود بهويتنا (لا أصول Brave)، تبويب
// نشط حبة عائمة، تثبيت/تجميع/إعادة ترتيب، اقتراحات عنوان،
// قائمة تطبيق وسياق بشكل Brave، NTP/إعدادات/Shields أقرب،
// كروم RTL مرآة كاملة، تبويبات عمودية وشريط جانبي. حدود CEF
// Views: لا أحداث ماوس للعروض فلا سحب بالفأرة (إعادة الترتيب
// بقائمة/لوحة مفاتيح) — عيب مرقم، ولا ادعاء توأم هنا.

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <tuple>
#include <ctime>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <string>
#include <functional>
#include <map>
#include <mutex>
#include <thread>
#include <set>
#include <vector>
#include <cerrno>
#include <fcntl.h>
#include <csignal>
#include <sys/stat.h>
#ifdef _WIN32
#include "win_compat.h"  // Windows CEF: نفس المضيف، توافق Win32 فقط
#else
#include <dirent.h>
#include <unistd.h>
#include <dlfcn.h>
#include <pango/pangocairo.h>  // TEAM22: تشكيل عربي لعنوان التبويب
#endif
#include "sandbox_gate.h"
#include "chrome_soft_geometry.h"  // TEAM21: طرفا الحبة وجناحا النشط
#include "ntp_background.h"  // TEAM19: خلفية NTP + زجاج السكة
#include "stage23_core.h"
// حدود المحرك Rust فعليًا (R-01): قرار/حقن/عدّاد/عنوان من
// crates/shell/src/ffi.rs خلف EngineBoundary.
extern "C" {
int onyx_shields_decide(const char*, const char*, const char*, int, const char*);
// فك إخفاء CNAME حي محلي في مسار طلبات stage7 وحده
// (كاش غير حاجب في Rust؛ فشل DNS مفتوح).
int onyx_shields_decide_cname(const char*, const char*, const char*, int,
                              const char*);
// TEAM10: قرار كامل redirect/removeparam/CNAME/طريقة.
int onyx_shields_decide_full(const char*, const char*, const char*, int,
                             const char*, const char*, int, char*, int,
                             int*, char*, int, char*, int);
int onyx_injection_js(const char*, int, int, const char*, char*, int);
// TEAM7-INTEGRATION (TEAM7-HOST-01/SVC-HOST-01): LinkRuntime
// + OwnServices بمستدعين حيين من هذا المضيف.
// TEAM8-TF456: خرج ديناميكي يملكه Rust (TF-05/TF-06):
// لا بفر ثابت يفشل صامتًا ولا حجم مشتق من الداخل؛
// الفشل مؤشر فارغ وحالة صريحة، والتحرير بنفس الطول.
char* onyx_link_navigation_alloc(const char*, const char*, const char*, int,
                                 int, int, const char*, long long*, char*,
                                 int, int*);
char* onyx_link_history_prune_alloc(const char*, long long, int, long long*,
                                    long long*, int*);
void onyx_link_free(char*, long long);
int onyx_link_new_tab(long long, int, long long, long long*);
int onyx_link_download_complete(const char*, long long, const char*,
                                const char*, const char*);
int onyx_link_services_rows(const char*, char*, int);
// TEAM16: قرارات بحث/Talk/حساب من نماذج/بوابات Rust
// الحالية (cef_ffi.rs) + ودجت Talk. لا اقتراحات بحث
// ولا تهيئة أول تشغيل لها (SPEC بند 39).
int onyx_cef_service_event(const char*, const char*, char*, int);
int onyx_talk_ntp_visible(const char*);
// TF-08: عزل حالة التكامل العابرة عند إغلاق خاصة.
void onyx_link_reset_transient_state();
long long onyx_note_blocked(const char*, const char*);
long long onyx_site_blocked_count(const char*);
void onyx_reset_site_count(const char*);
int onyx_strip_cookie(const char*, const char*, int);
int onyx_https_upgrade(const char*, int, char*, int);
int onyx_resolve_input(const char*, const char*, char*, int);
int onyx_omnibox_suggestions(const char*, const char*, const char*, char*, int);
int onyx_omnibox_suggestions2(const char*, const char*, const char*, const char*, char*, int);
int onyx_stage45_page(const char*, const char*, const char*, char*, int);
int onyx_stage45_action(const char*, const char*, const char*, char*, int);
int onyx_stage45_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_stage6_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_stage7_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_gpc_effective(int, int);
int onyx_permission_decide(const char*, const char*, int);
int onyx_extension_scripts(const char*, const char*, char*, int);
int onyx_extension_scripts_frame(const char*, const char*, int, char*, int);
int onyx_safe_download_name(const char*, const char*, const char*, char*, int);
void onyx_release_download_name(const char*, const char*);
int onyx_is_dangerous_file(const char*);
int onyx_permission_names(int, char*, int);
int onyx_stage6_page(const char*, const char*, const char*, char*, int);
int onyx_stage6_action(const char*, const char*, const char*, char*, int);
int onyx_tab_should_suspend(long long, int, int, int, long long);
int onyx_stage7_page(const char*, const char*, const char*, char*, int);
int onyx_stage7_action(const char*, const char*, const char*, char*, int);
int onyx_stage7_fetch_spec(const char*, const char*, const char*, char*, int);
int onyx_stage7_ingest(const char*, const char*, const char*, const char*, int,
                       char*, int);
int onyx_favicon_choose(const char*, const char*, char*, int);
int onyx_favicon_cache_name(const char*, char*, int);
int onyx_favicon_normalize(const char*, const unsigned char*, int, unsigned char*,
                           int);
int onyx_group_color(int, unsigned char*);
int onyx_group_color_index(int, unsigned char*);
// TEAM9: أسطح المضيف التسعة + VIS حية من Rust.
int onyx_host_surface_event(const char*, const char*, char*, int);
// TEAM11: محفظة EIP-1193/6963 حية + حدود بوابات.
// خرج JS مخصص يحرر بـonyx_link_free بنفس الطول،
// وmeta TSV في بفر المضيف. كلمة المرور لا تُسجَّل.
char* onyx_wallet_provider_js(const char*, const char*, int, int, long long*,
                              char*, int, int*);
char* onyx_wallet_request(const char*, const char*, long long, long long,
                          const char*, int, long long*, char*, int, int*);
char* onyx_wallet_resolve(const char*, long long, const char*, const char*,
                          long long*, char*, int, int*);
// TEAM12: توقيع/RPC بقناة native منسوبة للإطار +
// حقن إطار فرعي نفس الأصل (قاعدة Brave). الملخص
// ونقطة RPC في meta مرمزين ولا يُسجَّلان أبدًا.
char* onyx_wallet_provider_js2(const char*, const char*, int, const char*,
                               int, int, long long*, char*, int, int*);
char* onyx_wallet_request2(const char*, const char*, long long, const char*,
                           long long, const char*, const char*, int, int,
                           long long*, char*, int, int*);
char* onyx_wallet_sign_resolve(const char*, long long, const char*,
                               const char*, long long*, char*, int, int*);
char* onyx_wallet_rpc_result(const char*, long long, long long, const char*,
                             int, long long*, char*, int, int*);
int onyx_gate_boundary(const char*, const char*, char*, int);
int onyx_omnibox_suggestions_private(const char*, const char*, char*, int);
int onyx_tab_pill_style(int, int, unsigned char*);
// TEAM12 تكامل: أسلوب حبة كامل (حد ذهبي/فاصل)،
// سلوك PDF الثنائي، وإذن محدّث مكوّنات DRM.
int onyx_tab_pill_style2(int, int, unsigned char*);
int onyx_pdf_open_behavior(const char*);
// TEAM14-INTEGRATION (TEAM14-PDF §5): قرار PDF النقي
// في Rust يصل المضيف الرئيسي أخيرًا — حسم MIME/
// تصرف، بوابة فعل/طباعة (DRM بلا ترخيص وجاهزية
// العارض)، عقد مفاتيح الإقلاع، وحالة بحث لكل
// متصفح بعدّاد CefFindHandler. أكواد ثابتة في
// ffi.rs: 0 فتح/مسموح، 1 تنزيل، 2 مخطط محظور،
// 3 ليست PDF، 4 DRM، 5 عارض غير جاهز، -1 فاسد.
int onyx_pdf_decide_response(const char*, const char*, const char*,
                             const char*);
int onyx_pdf_decide_action(int, const char*, int);
int onyx_pdf_print_gate(const char*, int, int);
int onyx_pdf_url_for_page(const char*, int, char*, int);
int onyx_pdf_host_switches_ok(const char*);
int onyx_pdf_find_begin(int, const char*);
int onyx_pdf_find_result(int, int, int);
int onyx_pdf_find_step(int, int);
void onyx_pdf_find_close(int);
int onyx_drm_component_update_may_run(const char*);
void onyx_tab_drag_press(int, int);
int onyx_tab_drag_move(int, const char*, int, int*);
int onyx_tab_drag_release(const char*, int, char*, int);
void onyx_tab_drag_cancel();
int onyx_menu_fit(int, int, int, int, int*);
// TEAM13 VIS: موضع قائمة السياق الداكنة عند النقر
// (RTL/LTR/انقلاب/حبس) وارتفاع صفها عند الضيق،
// بمنطق visual_parity المختبر لا مرآة عند المضيف.
void onyx_menu_anchor(int, int, int, int, int, int, int, int*, int*);
int onyx_menu_row_height(int, int, int, int);
int onyx_location_bar_layout(int, int, int, int*);
// TEAM17 UI-CHROME: عنقود تولبار متجاوب بمنطق
// brave_layout::toolbar_cluster (بتات أزرار اختيارية).
int onyx_toolbar_cluster(int);
int onyx_group_chip_layout(int, int, int*);
int onyx_favicon_cache_fresh(long long, long long);
}


#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_color_ids.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_context_menu_handler.h"
#include "include/cef_image.h"
#include "include/cef_display_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_download_item.h"
#include "include/cef_find_handler.h"
#include "include/cef_print_handler.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_cookie.h"
#include "include/cef_load_handler.h"
#include "include/cef_permission_handler.h"
#include "include/cef_process_message.h"
#include "include/cef_menu_model.h"
#include "include/cef_navigation_entry.h"
#include "include/cef_menu_model_delegate.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_handler.h"
#include "include/cef_devtools_message_observer.h"
#include "include/cef_parser.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_resource_handler.h"
#include "include/cef_response.h"
#include "include/cef_task.h"
#include "include/cef_urlrequest.h"
#include "include/cef_cookie.h"
#include "include/cef_version_info.h"
#ifdef _WIN32
#include "include/cef_sandbox_win.h"  // bootstrap + sandbox_info
#endif
#include "include/cef_v8.h"
#include "include/views/cef_box_layout.h"
#include "include/views/cef_browser_view.h"
#include "include/views/cef_browser_view_delegate.h"
#include "include/views/cef_fill_layout.h"
#include "include/views/cef_button_delegate.h"
#include "include/views/cef_label_button.h"
#include "include/views/cef_menu_button.h"
#include "include/views/cef_menu_button_delegate.h"
#include "include/views/cef_overlay_controller.h"
#include "include/views/cef_panel.h"
#include "include/views/cef_panel_delegate.h"
#include "include/views/cef_scroll_view.h"
#include "include/views/cef_textfield.h"
#include "include/views/cef_textfield_delegate.h"
#include "include/views/cef_window.h"
#include "include/views/cef_window_delegate.h"
#include "include/wrapper/cef_closure_task.h"
#include "include/wrapper/cef_helpers.h"
#include "include/wrapper/cef_message_router.h"
#include "include/cef_context_menu_handler.h"
#include "include/cef_drag_handler.h"
#include "include/cef_life_span_handler.h"
// TEAM28: كود عبد الله نفسه (onyx-browser-ui.html)
// مضمّن حرفيًا؛ الكروم العلوي صفحة ويب منه لا رسم
// تقريبي فوق طبقات TEAM18-27.
#include "chrome_ui_html.h"
#include "onyx_updater.h"

// TEAM28: كل نسب الكروم العلوي من نظام التصميم
// الواحد في chrome_soft_geometry.h (مقاس من مرجعي
// عبد الله عند عرض 1344)؛ هنا اشتقاق فقط بلا أرقام
// مكررة. ما ليس كرومًا علويًا (سكة/عمودية) يبقى.
namespace layout {
namespace design = onyx::soft_chrome;
constexpr int kTabHeight = design::kTabHeight;
constexpr int kTabStripHeight = design::kStripHeight;
constexpr int kTabGap = 2;
constexpr int kToolbarHeight = design::kToolbarHeight;
constexpr int kLocationBarHeight = design::kLocationHeight;
constexpr int kToolbarButton = design::kToolbarButtonWidth;
constexpr int kMirrorTabRadius = design::kTabRadius;
constexpr int kBookmarksBarHeight = 32;
constexpr int kTabMaxWidth = design::kTabMaxWidth;
constexpr int kTabMinWidth = design::kTabMinWidth;
constexpr int kPinnedTabWidth = 40;
constexpr int kVerticalTabsWidth = 220;
constexpr int kSidebarWidth = 42;
constexpr int kSidebarEdge = 1;
constexpr int kSidebarButton = 32;
// مقياس كروم عبد الله: كوده عند 1344 بارتفاع 190 وثلاثة
// تبويبات ~298؛ بلا مقياس صار التبويب الوحيد ~800 والشريط
// ربع نافذة 800 (لقطة جهاز عبد الله). 72% يحفظ الهوية
// والنسب: ارتفاع 137، تبويب أقصاه 320 قبل المقياس=230 فعليًا.
constexpr int kChromeUiHeight = 80;  // Brave: tab strip 40 + toolbar 40
constexpr int kChromeTabStripHeight = 40;  // Brave layout constant
constexpr int kSidebarIcon = 20;
constexpr int kToolbarIcon = 20;
constexpr int kTabIcon = design::kTabIcon;
}  // namespace layout

namespace color {
constexpr cef_color_t kBlack = CefColorSetARGB(255, 0, 0, 0);
constexpr cef_color_t kWhite = CefColorSetARGB(255, 255, 255, 255);
constexpr cef_color_t kBg = CefColorSetARGB(255, 10, 10, 10);
constexpr cef_color_t kSurface = CefColorSetARGB(255, 26, 26, 26);
constexpr cef_color_t kSurfaceHover = CefColorSetARGB(255, 42, 42, 42);
constexpr cef_color_t kBorder = CefColorSetARGB(255, 64, 64, 64);
constexpr cef_color_t kMuted = CefColorSetARGB(255, 168, 168, 168);
constexpr cef_color_t kDisabled = CefColorSetARGB(255, 96, 96, 96);
constexpr cef_color_t kTabInactive = CefColorSetARGB(255, 30, 30, 30);
constexpr cef_color_t kAccent = CefColorSetARGB(255, 232, 185, 60);
constexpr cef_color_t kTabActive = CefColorSetARGB(255, 242, 242, 242);
// TEAM28: ألوان الكروم العلوي مشتقة من نظام
// التصميم الواحد؛ لا لون مكرر هنا.
constexpr cef_color_t FromRgb(onyx::soft_chrome::Rgb c) {
  return CefColorSetARGB(255, c.r, c.g, c.b);
}
constexpr cef_color_t kStrip = FromRgb(onyx::soft_chrome::kStrip);
constexpr cef_color_t kToolbar = FromRgb(onyx::soft_chrome::kToolbar);
constexpr cef_color_t kChip = FromRgb(onyx::soft_chrome::kChip);
constexpr cef_color_t kPill = FromRgb(onyx::soft_chrome::kPill);
constexpr cef_color_t kPillShadow =
    FromRgb(onyx::soft_chrome::kPillShadow);
constexpr cef_color_t kPillLight =
    FromRgb(onyx::soft_chrome::kPillLight);
constexpr cef_color_t kChromeHover =
    FromRgb(onyx::soft_chrome::kChromeHover);
constexpr cef_color_t kStripHover =
    FromRgb(onyx::soft_chrome::kStripHover);
constexpr cef_color_t kCreamDisabled =
    FromRgb(onyx::soft_chrome::kCreamDisabled);
constexpr cef_color_t kButtonBg =
    FromRgb(onyx::soft_chrome::kButtonBg);
constexpr cef_color_t kCream = FromRgb(onyx::soft_chrome::kCream);
constexpr cef_color_t kCreamMuted =
    FromRgb(onyx::soft_chrome::kCreamMuted);
// TEAM18-SIDEBAR: سكة الصورة شبه شفافة فوق الخلفية
// (أعلى ~#2e261b وأسفل ~#211d14)؛ صلب وسطي قريب،
// أيقونات كريمية ~#ded7c6 وفاصل/حد بني خافت.
constexpr cef_color_t kSidebarBg = CefColorSetARGB(255, 0x28, 0x21, 0x18);
constexpr cef_color_t kSidebarIcon = CefColorSetARGB(255, 0xde, 0xd7, 0xc6);
constexpr cef_color_t kSidebarSep = CefColorSetARGB(255, 0x57, 0x4a, 0x36);
constexpr cef_color_t kSidebarEdge = CefColorSetARGB(255, 0x4c, 0x41, 0x30);
// TEAM18-SHIELDS: لوحة Shields الصورة المعتمدة
// (مرآة theme.rs SHIELDS_*): زجاج داكن دافئ فوق
// صورة، أساسه الصلب عينة أعلاه #26231e، حد وفواصل
// دافئة خافتة، نص كريمي وثانويه، وعداد/موقع ذهبي.
constexpr cef_color_t kShieldsBg = CefColorSetARGB(255, 0x33, 0x2b, 0x22);  // TEAM19 نحو متوسط المعتمدة
constexpr cef_color_t kShieldsBorder = CefColorSetARGB(255, 0x5a, 0x50, 0x42);
constexpr cef_color_t kShieldsSep = CefColorSetARGB(255, 0x4d, 0x42, 0x34);
constexpr cef_color_t kShieldsText = CefColorSetARGB(255, 0xf2, 0xea, 0xd8);
}  // namespace color


// أيقونات ONYX RUST الأصلية، مرسومة بالكود بمساراتنا
// نحن فقط — لا أصول ولا هوية أي منتج آخر.
namespace icon {
enum Kind {
  kBack, kForward, kReload, kHome, kShield, kStar, kStarFilled,
  kMenu, kPlus, kClose, kMinimize, kMaximize, kSidebar,
  kVerticalTabs, kWallet, kLeo, kBookmark, kHistory, kDownload,
  kNews, kPlaylist, kSettings, kLock, kSearch, kPin, kGlobe,
  kReader, kTranslate, kSync, kChevronDown, kChevronRight,
  kChevronLeft, kToggleOn, kToggleOff, kMute, kGroup, kFind,
  // TEAM17: التلات زراير الجانبية (إضافات/جانبي/بروفايل)
  // ومعيّن ONYX لأيقونة تبويب جديد كما الهدف المعتمد.
  kPuzzle, kProfile, kOnyx, kSidebarBars,
  // TEAM18-MENU: أيقونات صفوف القائمة كما الصورة
  // المعتمدة (خروج/مساعدة/طباعة/تكبير/مفاتيح/أدوات).
  kExit, kHelp, kPrinter, kZoomIn, kKey, kTools,
  // TEAM18-SIDEBAR: صفحات متراكبة/تنزيل بصينية/ترس
  // كما أيقونات سكة الصورة المعتمدة حرفيًا.
  kPages, kTrayDownload, kGear,
  // TEAM20: قائمة ⋮ عمودية كما المعتمدة لا ☰.
  kMenuDots, kRestore,
};
struct Canvas {
  int n;                 // الحجم بالبكسل (مربع)
  int w, h;              // TEAM20: أبعاد فعلية لصور أزرار مستطيلة
  std::vector<uint8_t> px;  // RGBA مستقيم الألفا
  // TEAM24: قناع تغطية واحد لكل لون؛ التغطية تُؤخذ
  // بالأعظم لا بالتراكم، فلا تتضاعف ألفا المقاطع
  // المتقاطعة ولا تظهر هالة منغوشة حول الأيقونة.
  std::vector<float> cov;
  uint8_t cov_r = 0, cov_g = 0, cov_b = 0;
  bool cov_active = false;
  void FlushCoverage() {
    if (!cov_active) return;
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float a = cov[y * w + x];
        if (a > 0) Blend(x, y, cov_r, cov_g, cov_b, a);
      }
    std::fill(cov.begin(), cov.end(), 0.0f);
    cov_active = false;
  }
  void Cover(int x, int y, uint8_t r, uint8_t g, uint8_t b, float a) {
    if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
    if (cov.size() != static_cast<size_t>(w) * h)
      cov.assign(static_cast<size_t>(w) * h, 0.0f);
    if (cov_active && (r != cov_r || g != cov_g || b != cov_b))
      FlushCoverage();
    cov_r = r; cov_g = g; cov_b = b; cov_active = true;
    float& slot = cov[y * w + x];
    slot = std::max(slot, std::min(1.0f, a));
  }
  explicit Canvas(int size)
      : n(size), w(size), h(size), px(size * size * 4, 0) {}
  Canvas(int width, int height)
      : n(std::max(width, height)), w(width), h(height),
        px(width * height * 4, 0) {}
  void Blend(int x, int y, uint8_t r, uint8_t g, uint8_t b, float a) {
    if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
    a = std::min(1.0f, a);
    uint8_t* p = &px[(y * w + x) * 4];
    float old_a = p[3] / 255.0f;
    float out_a = a + old_a * (1 - a);
    if (out_a <= 0) return;
    for (int i = 0; i < 3; ++i) {
      float src = i == 0 ? r : (i == 1 ? g : b);
      p[i] = static_cast<uint8_t>((src * a + p[i] * old_a * (1 - a)) / out_a);
    }
    p[3] = static_cast<uint8_t>(out_a * 255);
  }
};
// إحداثيات التصميم على شبكة 24×24 كما أيقونات شريط الأدوات.
struct Pen {
  Canvas& c;
  uint8_t r, g, b;
  // TEAM18-SIDEBAR: رسم أيقونة 24 متمركزة داخل صورة
  // زر 32 بخلفية السكة، فلا مربع ثيم فاتح حولها.
  float glyph_n = 0, ox = 0, oy = 0;
  float scale() const { return (glyph_n > 0 ? glyph_n : c.n) / 24.0f; }
  static float SegDist(float px, float py, float x1, float y1, float x2,
                       float y2) {
    float dx = x2 - x1, dy = y2 - y1;
    float len2 = dx * dx + dy * dy;
    float t = len2 == 0 ? 0 : std::clamp(((px - x1) * dx + (py - y1) * dy) / len2,
                                         0.0f, 1.0f);
    float ex = x1 + t * dx - px, ey = y1 + t * dy - py;
    return std::sqrt(ex * ex + ey * ey);
  }
  void Stroke(float x1, float y1, float x2, float y2, float w = 2.0f) {
    float s = scale();
    int lo_x = static_cast<int>(ox + std::min(x1, x2) * s - w * s - 1);
    int hi_x = static_cast<int>(ox + std::max(x1, x2) * s + w * s + 1);
    int lo_y = static_cast<int>(oy + std::min(y1, y2) * s - w * s - 1);
    int hi_y = static_cast<int>(oy + std::max(y1, y2) * s + w * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float d = SegDist((x + 0.5f - ox) / s, (y + 0.5f - oy) / s, x1, y1, x2, y2);
        BlendAA(x, y, w / 2 - d);
      }
  }
  void BlendAA(int x, int y, float dist_inside) {
    // TEAM24: تغطية تحليلية حادة في قناع الأعظم؛
    // منحنى ألفا أشد قليلًا من الخطي فلا حواف ضبابية.
    // TEAM27: تغطية خطية حادة بميل أشد — لا هالة منغوشة.
    float a = std::clamp(dist_inside * scale() * 1.7f + 0.5f, 0.0f, 1.0f);
    c.Cover(x, y, r, g, b, a);
  }

  // TEAM23: مسارات خطية ناعمة بمفاصل دائرية (Stroke
  // نفسه دائري الطرف بالمسافة)، وأقواس/بيزيه معيّنة
  // بكثافة عالية فلا زوايا مضلعة ولا glyphs بدائية.
  void Path(const std::vector<std::pair<float, float>>& pts, float w = 1.8f,
            bool close = false) {
    if (pts.size() < 2) return;
    for (size_t i = 0; i + 1 < pts.size(); ++i)
      Stroke(pts[i].first, pts[i].second, pts[i + 1].first,
             pts[i + 1].second, w);
    if (close)
      Stroke(pts.back().first, pts.back().second, pts[0].first,
             pts[0].second, w);
  }
  void Arc(float cx, float cy, float rad, float a0, float a1,
           float w = 1.8f) {
    std::vector<std::pair<float, float>> pts;
    int steps = std::max(12, static_cast<int>(std::fabs(a1 - a0) * 28));
    for (int i = 0; i <= steps; ++i) {
      float a = a0 + (a1 - a0) * i / steps;
      pts.push_back({cx + rad * std::cos(a), cy + rad * std::sin(a)});
    }
    Path(pts, w);
  }
  void Ellipse(float cx, float cy, float rx, float ry, float w = 1.6f) {
    std::vector<std::pair<float, float>> pts;
    for (int i = 0; i <= 72; ++i) {
      float a = i * 6.2831853f / 72;
      pts.push_back({cx + rx * std::cos(a), cy + ry * std::sin(a)});
    }
    Path(pts, w);
  }
  void Cubic(float x0, float y0, float x1, float y1, float x2, float y2,
             float x3, float y3, float w = 1.8f) {
    std::vector<std::pair<float, float>> pts;
    for (int i = 0; i <= 40; ++i) {
      float t = i / 40.0f, u = 1 - t;
      pts.push_back({u*u*u*x0 + 3*u*u*t*x1 + 3*u*t*t*x2 + t*t*t*x3,
                     u*u*u*y0 + 3*u*u*t*y1 + 3*u*t*t*y2 + t*t*t*y3});
    }
    Path(pts, w);
  }
  void Ring(float cx, float cy, float rad, float w = 2.0f,
            float a0 = -1e9f, float a1 = 1e9f) {
    float s = scale();
    int lo_x = static_cast<int>(ox + (cx - rad - w) * s - 1);
    int hi_x = static_cast<int>(ox + (cx + rad + w) * s + 1);
    int lo_y = static_cast<int>(oy + (cy - rad - w) * s - 1);
    int hi_y = static_cast<int>(oy + (cy + rad + w) * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float px = (x + 0.5f - ox) / s - cx, py = (y + 0.5f - oy) / s - cy;
        float ang = std::atan2(py, px);
        if (ang < a0 || ang > a1) continue;
        float d = std::fabs(std::sqrt(px * px + py * py) - rad);
        BlendAA(x, y, w / 2 - d);
      }
  }
  void Disc(float cx, float cy, float rad) {
    float s = scale();
    int lo_x = static_cast<int>(ox + (cx - rad) * s - 1);
    int hi_x = static_cast<int>(ox + (cx + rad) * s + 1);
    int lo_y = static_cast<int>(oy + (cy - rad) * s - 1);
    int hi_y = static_cast<int>(oy + (cy + rad) * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float px = (x + 0.5f - ox) / s - cx, py = (y + 0.5f - oy) / s - cy;
        BlendAA(x, y, rad - std::sqrt(px * px + py * py));
      }
  }
  void Poly(const std::vector<std::pair<float, float>>& pts, bool fill,
            float w = 2.0f) {
    if (!fill) {
      for (size_t i = 0; i < pts.size(); ++i) {
        auto a = pts[i], b2 = pts[(i + 1) % pts.size()];
        Stroke(a.first, a.second, b2.first, b2.second, w);
      }
      return;
    }
    float s = scale();
    for (int y = 0; y < c.h; ++y)
      for (int x = 0; x < c.w; ++x) {
        float px = (x + 0.5f - ox) / s, py = (y + 0.5f - oy) / s;
        bool inside = false;
        float edge = 1e9f;
        for (size_t i = 0, j = pts.size() - 1; i < pts.size(); j = i++) {
          auto [xi, yi] = pts[i];
          auto [xj, yj] = pts[j];
          edge = std::min(edge, SegDist(px, py, xi, yi, xj, yj));
          if ((yi > py) != (yj > py) &&
              px < (xj - xi) * (py - yi) / (yj - yi) + xi)
            inside = !inside;
        }
        // TEAM24: تعبئة بمسافة موقعة — حواف ممتلئة
        // ناعمة التغطية لا درجات سلم ثنائية.
        BlendAA(x, y, inside ? edge : -edge);
      }
  }
  void RoundRect(float x0, float y0, float x1, float y1, float rad, bool fill,
                 float w = 1.8f) {
    // TEAM23: مسافة موقعة صحيحة لمستطيل مدوّر؛ الحد
    // منتظم السمك حول الزوايا والجوانب معًا.
    float s = scale();
    float cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
    float hx = (x1 - x0) / 2, hy = (y1 - y0) / 2;
    for (int y = 0; y < c.h; ++y)
      for (int x = 0; x < c.w; ++x) {
        float px = (x + 0.5f - ox) / s, py = (y + 0.5f - oy) / s;
        float qx = std::fabs(px - cx) - (hx - rad);
        float qy = std::fabs(py - cy) - (hy - rad);
        float ax = std::max(qx, 0.0f), ay = std::max(qy, 0.0f);
        float d = std::sqrt(ax * ax + ay * ay) +
                  std::min(std::max(qx, qy), 0.0f) - rad;
        BlendAA(x, y, fill ? -d : w / 2 - std::fabs(d));
      }
  }
};

// TEAM19: زجاج السكة — عيّنة ثنائية الخطية من شريط
// الصورة اليسرى المموّه المغطى بزجاج داكن دافئ
// (ntp_background.h من assets/make-ntp-background.py).
// y0/rail_h موضع الشريحة داخل السكة، وx_off إزاحتها
// الأفقية داخل 42px، فتتصل الصورة تحت السكة بلا قطع
// كما شفافية الصورة المعتمدة (لا لون صلب #282118).
inline void FillSidebarGlass(std::vector<uint8_t>& px, int w, int h,
                             int y0, int rail_h, int x_off) {
  for (int y = 0; y < h; ++y) {
    float fy = rail_h > 1
                   ? static_cast<float>(y0 + y) / (rail_h - 1) *
                         (kSidebarGlassH - 1)
                   : 0.0f;
    int sy = std::clamp(static_cast<int>(fy), 0, kSidebarGlassH - 2);
    float ty = std::clamp(fy - sy, 0.0f, 1.0f);
    for (int x = 0; x < w; ++x) {
      int sx = std::clamp(x_off + x, 0, kSidebarGlassW - 2);
      float tx = 0.0f;
      const uint8_t* a =
          &kSidebarGlassRgb[(sy * kSidebarGlassW + sx) * 3];
      const uint8_t* b =
          &kSidebarGlassRgb[((sy + 1) * kSidebarGlassW + sx) * 3];
      uint8_t* out = &px[(y * w + x) * 4];
      for (int c = 0; c < 3; ++c)
        out[c] = static_cast<uint8_t>(a[c] * (1 - ty) + b[c] * ty +
                                      tx * 0);
      out[3] = 255;
    }
  }
}
inline CefRefPtr<CefImage> SidebarGlassImage(int w, int h, int y0,
                                             int rail_h, int x_off,
                                             bool sep_line = false) {
  std::vector<uint8_t> px(w * h * 4, 0);
  FillSidebarGlass(px, w, h, y0, rail_h, x_off);
  if (sep_line) {
    // فاصل الصورة: خط 26x1 متمركز بلون بني خافت.
    int x0 = (w - 26) / 2;
    for (int x = x0; x < x0 + 26 && x < w; ++x) {
      uint8_t* out = &px[x * 4];
      out[0] = 0x8a; out[1] = 0x76; out[2] = 0x55; out[3] = 255;
    }
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}

inline void DrawGlyph(Canvas& canvas, Pen& pen, Kind kind);
inline CefRefPtr<CefImage> Make(Kind kind, int size, cef_color_t color,
                                cef_color_t bg = 0, int glyph = 0,
                                int glass_y = -1, int rail_h = 0,
                                bool hover = false) {
  static std::map<std::tuple<int, int, uint32_t, int, int, int>,
                  CefRefPtr<CefImage>>
      cache;
  auto key = std::make_tuple(
      static_cast<int>(kind), size,
      static_cast<uint32_t>(color) ^ (static_cast<uint32_t>(bg) << 1) ^
          static_cast<uint32_t>(glyph << 24),
      glass_y, rail_h, hover ? 1 : 0);
  if (auto it = cache.find(key); it != cache.end()) return it->second;
  Canvas canvas(size);
  if (glass_y >= 0) {
    // زر سكة بعرضها كاملًا (42) وارتفاعه size: الصورة
    // مربعة الحاوية لكن الرسم يملأ صفوفها كلها زجاجًا،
    // والرمز متمركز عبر glyph/off أدناه.
    FillSidebarGlass(canvas.px, size, size, glass_y, rail_h, 0);
    if (hover) {
      // مرور الصورة: مربع مدوّر أفتح قليلًا حول الرمز.
      for (int y = 2; y < size - 2; ++y)
        for (int x = 5; x < size - 5; ++x) {
          uint8_t* out = &canvas.px[(y * size + x) * 4];
          for (int c = 0; c < 3; ++c)
            out[c] = static_cast<uint8_t>(out[c] + (255 - out[c]) * 0.10f);
        }
    }
  } else if (bg) {
    for (int i = 0; i < size * size; ++i) {
      canvas.px[i * 4] = static_cast<uint8_t>(CefColorGetR(bg));
      canvas.px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(bg));
      canvas.px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(bg));
      canvas.px[i * 4 + 3] = 255;
    }
  }
  float glyph_px = glyph > 0 ? static_cast<float>(glyph)
                             : static_cast<float>(size);
  float off = (size - glyph_px) / 2;
  Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(color)),
          static_cast<uint8_t>(CefColorGetG(color)),
          static_cast<uint8_t>(CefColorGetB(color)), glyph_px, off, off};
  DrawGlyph(canvas, pen, kind);
  canvas.FlushCoverage();  // TEAM24
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, size, size, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  cache[key] = image;
  return image;
}

// TEAM20: رسم الرمز وحده على Pen مهيأة (موضع/مقياس/لون)
// حتى تشاركه Make المربعة وMakeRect المستطيلة أدناه.
inline void DrawGlyph(Canvas& canvas, Pen& pen, Kind kind) {
  // مسارات أيقونات كود عبد الله (onyx-browser-ui)
  // منقولة لشبكة 24 عندنا، وزن واحد ونهايات مدوّرة
  // (مسافة مقطعية دائرية الطرف)، تغطية أعظم.
  const float pi = 3.14159265f;
  const float w = onyx::soft_chrome::kIconStroke;
  switch (kind) {
    case kBack:
      pen.Path({{20.5f,12},{4.5f,12}},w);
      pen.Path({{10.5f,5.5f},{4,12},{10.5f,18.5f}},w); break;
    case kForward:
      pen.Path({{3.5f,12},{19.5f,12}},w);
      pen.Path({{13.5f,5.5f},{20,12},{13.5f,18.5f}},w); break;
    case kChevronDown:
      pen.Path({{5.5f, 9}, {12, 15.5f}, {18.5f, 9}}, 2.6f); break;
    case kChevronRight:
      pen.Path({{9.2f, 6.2f}, {14.8f, 12}, {9.2f, 17.8f}}, w); break;
    case kChevronLeft:
      pen.Path({{14.8f, 6.2f}, {9.2f, 12}, {14.8f, 17.8f}}, w); break;
    case kReload: {
      pen.Arc(12, 12.2f, 8.2f, -0.72f, -6.55f, w);
      pen.Path({{20.5f, 3.8f}, {20.5f, 9.0f}, {15.3f, 9.0f}}, w);
      break;
    }
    case kHome: {
      pen.Path({{3,11.2f},{12,3},{21,11.2f}},w);
      pen.Path({{5.2f,9.8f},{5.2f,20},{9.5f,20},{9.5f,14.5f},
                {14.5f,14.5f},{14.5f,20},{18.8f,20},{18.8f,9.8f}},w);
      break;
    }
    case kShield: {
      pen.Path({{12,2.5f},{20,5.5f},{20,11.5f}},w);
      pen.Cubic(20,11.5f,20,16.5f,16.7f,20.3f,12,21.8f,w);
      pen.Cubic(12,21.8f,7.3f,20.3f,4,16.5f,4,11.5f,w);
      pen.Path({{4,11.5f},{4,5.5f},{12,2.5f}},w);
      pen.Path({{8.3f,12.2f},{10.9f,14.8f},{15.7f,9.6f}},w);
      break;
    }
    case kStar: case kStarFilled: {
      std::vector<std::pair<float, float>> pts = {
          {12,3},{14.7f,8.7f},{20.8f,9.5f},{16.3f,13.8f},
          {17.4f,19.9f},{12,16.9f},{6.6f,19.9f},{7.7f,13.8f},
          {3.2f,9.5f},{9.3f,8.7f}};
      if (kind == kStarFilled) pen.Poly(pts, true);
      pen.Path(pts, 2.0f, true);
      break;
    }
    case kMenu:
      pen.Path({{5, 7}, {19, 7}}, w); pen.Path({{5, 12}, {19, 12}}, w);
      pen.Path({{5, 17}, {19, 17}}, w); break;
    case kPlus:
      pen.Path({{12, 3.5f}, {12, 20.5f}}, 2.6f);
      pen.Path({{3.5f, 12}, {20.5f, 12}}, 2.6f); break;
    case kClose:
      pen.Path({{4.5f,4.5f},{19.5f,19.5f}},2.4f);
      pen.Path({{19.5f,4.5f},{4.5f,19.5f}},2.4f); break;
    case kMinimize:
      pen.Path({{3.5f,12.0f},{20.5f,12.0f}},2.4f); break;
    case kMaximize:
      pen.RoundRect(4.0f,4.0f,20.0f,20.0f,2.5f,false,2.4f); break;
    case kRestore:
      pen.Path({{9.6f,6.8f},{17.2f,6.8f},{17.2f,14.4f}},1.8f);
      pen.RoundRect(6.8f,9.6f,14.4f,17.2f,1.0f,false,1.8f); break;
    case kSidebar: case kVerticalTabs: {
      pen.RoundRect(3.0f, 4.0f, 21.0f, 20.0f, 3.0f, false, w);
      pen.RoundRect(14.2f, 7.0f, 18.5f, 17.0f, 1.2f, true);
      break;
    }
    case kWallet:
      pen.RoundRect(2.5f, 6.5f, 21.5f, 19.5f, 2.0f, false, w);
      pen.Cubic(2.5f,9.5f,2.5f,7.5f,4.0f,6.5f,5.7f,6.1f,w);
      pen.Path({{5.7f,6.1f},{16,4.2f}},w);
      pen.RoundRect(15.0f, 11.5f, 21.5f, 15.5f, 1.4f, false, w);
      break;
    case kLeo: {
      std::vector<std::pair<float, float>> bolt = {
          {13.5f, 1.8f}, {4.2f, 13.6f}, {10.4f, 13.6f},
          {8.8f, 22.2f}, {18.0f, 10.1f}, {11.9f, 10.1f}};
      pen.Poly(bolt, true);
      pen.Path(bolt, 1.0f, true);
      break;
    }
    case kBookmark:
      pen.Path({{7.2f, 4.2f}, {16.8f, 4.2f}, {16.8f, 19.8f},
                {12, 15.6f}, {7.2f, 19.8f}}, w, true);
      break;
    case kHistory:
      pen.Arc(12.4f, 12.6f, 7.3f, -2.25f, 2.15f, w);
      pen.Path({{5.2f, 4.8f}, {5.0f, 10.2f}, {10.2f, 8.2f}}, w);
      pen.Path({{12.4f, 8.8f}, {12.4f, 12.6f}, {15.3f, 14.4f}}, 1.7f);
      break;
    case kDownload:
      pen.Path({{12, 4.2f}, {12, 15.2f}}, w);
      pen.Path({{7.4f, 10.8f}, {12, 15.6f}, {16.6f, 10.8f}}, w);
      pen.Path({{5.2f, 19.6f}, {18.8f, 19.6f}}, w);
      break;
    case kNews:
      pen.RoundRect(4.2f, 5.0f, 16.8f, 19.0f, 2.4f, false, w);
      pen.Path({{16.8f, 9.2f}, {19.8f, 9.2f}, {19.8f, 17.2f}}, 1.6f);
      pen.Arc(18.3f, 17.2f, 1.5f, 0, pi, 1.6f);
      pen.Path({{7.2f, 9.0f}, {13.8f, 9.0f}}, 1.6f);
      pen.Path({{7.2f, 12.4f}, {13.8f, 12.4f}}, 1.6f);
      pen.Path({{7.2f, 15.8f}, {11.2f, 15.8f}}, 1.6f); break;
    case kPlaylist:
      pen.Path({{5, 7}, {14.8f, 7}}, w);
      pen.Path({{5, 12}, {14.8f, 12}}, w);
      pen.Path({{5, 17}, {10.8f, 17}}, w);
      pen.Path({{16.2f, 14.2f}, {16.2f, 20.2f}, {21.2f, 17.2f}}, 1.7f, true);
      break;
    case kSettings: case kGear: {
      pen.Ring(12, 12, 3.15f, 1.7f);
      pen.Ring(12, 12, 6.15f, 1.6f);
      for (int i = 0; i < 8; ++i) {
        float a = i * pi / 4;
        pen.Path({{12 + 6.0f * std::cos(a), 12 + 6.0f * std::sin(a)},
                  {12 + 8.35f * std::cos(a), 12 + 8.35f * std::sin(a)}},
                 2.0f);
      }
      break;
    }
    case kLock: {
      pen.Arc(12,11.2f,4.4f,pi,2*pi,1.7f);
      pen.Path({{7.6f,11.2f},{7.6f,12.6f}},w);
      pen.Path({{16.4f,11.2f},{16.4f,12.6f}},w);
      pen.RoundRect(5.6f,11.2f,18.4f,20.4f,2.4f,false,w);
      pen.Disc(12,15.2f,1.3f);
      pen.Path({{12,16.0f},{12,17.6f}},1.7f);
      break;
    }
    case kSearch: case kFind:
      pen.Ring(10.6f, 10.6f, 6.1f, w);
      pen.Path({{15.2f, 15.2f}, {19.9f, 19.9f}}, 2.1f); break;
    case kPin:
      pen.Path({{9.2f, 4.2f}, {14.8f, 4.2f}, {14.0f, 10.8f},
                {16.9f, 13.8f}, {7.1f, 13.8f}, {10.0f, 10.8f}}, w, true);
      pen.Path({{12, 13.8f}, {12, 20.4f}}, 1.7f); break;
    case kGlobe:
      pen.Ring(12, 12, 8.35f, w);
      pen.Ellipse(12, 12, 3.9f, 8.35f, 1.45f);
      pen.Path({{3.9f, 9.2f}, {20.1f, 9.2f}}, 1.35f);
      pen.Path({{3.9f, 14.8f}, {20.1f, 14.8f}}, 1.35f); break;
    case kReader:
      pen.Cubic(12, 6.2f, 9.5f, 4.9f, 7.2f, 4.6f, 5.0f, 4.9f, w);
      pen.Cubic(5.0f, 4.9f, 5.0f, 10, 5.0f, 15, 5.0f, 19.1f, w);
      pen.Cubic(5.0f, 19.1f, 7.4f, 18.8f, 9.8f, 19.3f, 12, 20.4f, w);
      pen.Cubic(12, 20.4f, 14.2f, 19.3f, 16.6f, 18.8f, 19.0f, 19.1f, w);
      pen.Cubic(19.0f, 19.1f, 19.0f, 15, 19.0f, 10, 19.0f, 4.9f, w);
      pen.Cubic(19.0f, 4.9f, 16.8f, 4.6f, 14.5f, 4.9f, 12, 6.2f, w);
      pen.Path({{12, 6.2f}, {12, 20.4f}}, 1.5f); break;
    case kTranslate:
      pen.Ring(12, 12, 8.35f, w);
      pen.Path({{7.6f, 9.2f}, {16.4f, 9.2f}}, 1.6f);
      pen.Path({{12, 7.2f}, {12, 11.0f}}, 1.6f);
      pen.Path({{9.0f, 16.8f}, {12.4f, 11.6f}, {15.6f, 16.8f}}, 1.6f);
      break;
    case kSync:
      pen.Arc(12, 12, 7.1f, -0.45f, 2.35f, w);
      pen.Arc(12, 12, 7.1f, pi - 0.45f, pi + 2.35f, w);
      pen.Path({{15.2f, 4.7f}, {18.9f, 6.9f}, {18.4f, 11.2f}}, w);
      pen.Path({{8.8f, 19.3f}, {5.1f, 17.1f}, {5.6f, 12.8f}}, w);
      break;
    case kToggleOn: case kToggleOff: {
      pen.RoundRect(1, 8, 23, 16, 4, kind == kToggleOn, 1.6f);
      if (kind == kToggleOff) {
        Pen knob{canvas, 0xf2, 0xe7, 0xcb};
        knob.glyph_n = pen.glyph_n; knob.ox = pen.ox; knob.oy = pen.oy;
        knob.Disc(5.2f, 12, 2.9f);
      } else {
        Pen knob{canvas, 0, 0, 0};
        knob.glyph_n = pen.glyph_n; knob.ox = pen.ox; knob.oy = pen.oy;
        knob.Disc(18.8f, 12, 2.9f);
      }
      break;
    }
    case kMute: {
      std::vector<std::pair<float, float>> spk = {
          {5.0f, 10.0f}, {8.8f, 10.0f}, {14.0f, 6.2f},
          {14.0f, 17.8f}, {8.8f, 14.0f}, {5.0f, 14.0f}};
      pen.Poly(spk, true); pen.Path(spk, 1.4f, true);
      pen.Path({{16.6f, 9.6f}, {20.8f, 14.4f}}, 1.7f);
      pen.Path({{20.8f, 9.6f}, {16.6f, 14.4f}}, 1.7f); break;
    }
    case kGroup:
      pen.RoundRect(4.2f, 7.2f, 19.8f, 16.8f, 4.8f, false, w);
      pen.Disc(8.6f, 12, 1.5f);
      pen.Path({{12.2f, 12}, {16.8f, 12}}, 1.7f); break;
    case kPuzzle: {
      // مسار بازل الكود: نتوء أعلى/أسفل وتجويف
      // أيمن/أيسر، بوزن 1.9 كما الكود.
      const float pw = 1.9f;
      pen.Path({{20.5f,11},{19,11},{19,7},{17,5},{13,5}},pw);
      pen.Arc(10.5f,5,2.5f,0,-pi,pw);
      pen.Path({{8,5},{4,5},{2,7},{2,10.8f},{3.5f,10.8f}},pw);
      pen.Arc(3.5f,13.5f,2.7f,-pi/2,pi/2,pw);
      pen.Path({{3.5f,16.2f},{2,16.2f},{2,20},{4,22},{7.8f,22}},pw);
      pen.Arc(10.5f,22,2.7f,pi,0,pw);
      pen.Path({{13.2f,22},{17,22},{19,20},{19,16},{20.5f,16}},pw);
      pen.Arc(20.5f,13.5f,2.5f,pi/2,-pi/2,pw);
      break;
    }
    case kProfile: {
      // قرص كريمي ممتلئ ورأس/كتفان داكنان كما الكود.
      pen.Disc(12, 12, 10.5f);
      canvas.FlushCoverage();
      Pen dark{canvas, 0x4a, 0x3c, 0x1d};
      dark.glyph_n = pen.glyph_n; dark.ox = pen.ox; dark.oy = pen.oy;
      dark.Disc(12, 9.4f, 3.3f);
      std::vector<std::pair<float, float>> shoulders;
      for (int i = 0; i <= 20; ++i) {
        float a = pi + i * pi / 20;
        shoulders.push_back({12 + 6.1f * std::cos(a),
                             20.9f + 7.2f * std::sin(a)});
      }
      shoulders.push_back({18.1f, 18.2f});
      shoulders.push_back({5.9f, 18.2f});
      dark.Poly(shoulders, true);
      break;
    }
    case kOnyx: {
      std::vector<std::pair<float, float>> outer = {
          {12, 2.2f}, {21.8f, 12}, {12, 21.8f}, {2.2f, 12}};
      std::vector<std::pair<float, float>> inner = {
          {12, 7.6f}, {16.4f, 12}, {12, 16.4f}, {7.6f, 12}};
      pen.Path(outer, 2.0f, true);
      pen.Poly(inner, true);
      break;
    }
    case kSidebarBars:
      // قارئ الكود: مستطيل وفاصل وثلاثة خطوط.
      pen.RoundRect(3.0f, 3.5f, 21.0f, 20.5f, 3.0f, false, w);
      pen.Path({{9, 3.5f}, {9, 20.5f}}, w);
      pen.Path({{12.5f, 8.5f}, {17.5f, 8.5f}}, w);
      pen.Path({{12.5f, 12}, {17.5f, 12}}, w);
      pen.Path({{12.5f, 15.5f}, {17.5f, 15.5f}}, w);
      break;
    case kExit:
      pen.Path({{14.2f, 4.4f}, {6.2f, 4.4f}, {6.2f, 19.6f},
                {14.2f, 19.6f}}, w);
      pen.Path({{10.2f, 12}, {19.8f, 12}}, w);
      pen.Path({{16.2f, 8.4f}, {19.8f, 12}, {16.2f, 15.6f}}, w); break;
    case kHelp:
      pen.Ring(12, 12, 8.35f, w);
      pen.Arc(12, 10.1f, 3.15f, -2.9f, 0.85f, 1.75f);
      pen.Path({{14.7f, 12.3f}, {12, 14.7f}}, 1.75f);
      pen.Disc(12, 17.5f, 1.15f); break;
    case kPrinter:
      pen.Path({{7.2f, 9.0f}, {7.2f, 4.6f}, {16.8f, 4.6f},
                {16.8f, 9.0f}}, 1.7f);
      pen.RoundRect(4.2f, 9.0f, 19.8f, 16.4f, 2.2f, false, w);
      pen.Path({{7.6f, 14.0f}, {7.6f, 19.8f}, {16.4f, 19.8f},
                {16.4f, 14.0f}}, 1.7f); break;
    case kZoomIn:
      pen.Ring(10.6f, 10.6f, 6.1f, w);
      pen.Path({{15.2f, 15.2f}, {19.9f, 19.9f}}, 2.1f);
      pen.Path({{10.6f, 7.9f}, {10.6f, 13.3f}}, 1.65f);
      pen.Path({{7.9f, 10.6f}, {13.3f, 10.6f}}, 1.65f); break;
    case kKey:
      pen.Ring(8.2f, 12, 4.1f, 1.75f);
      pen.Ring(15.8f, 12, 4.1f, 1.75f);
      pen.Disc(8.2f, 12, 1.05f); pen.Disc(15.8f, 12, 1.05f); break;
    case kPages:
      pen.RoundRect(8.6f, 4.6f, 19.4f, 17.4f, 2.6f, false, w);
      pen.Path({{5.6f, 8.2f}, {5.6f, 17.4f}}, 1.7f);
      pen.Arc(7.6f, 17.4f, 2.0f, pi / 2, pi, 1.7f);
      pen.Path({{7.6f, 19.4f}, {15.6f, 19.4f}}, 1.7f); break;
    case kTrayDownload:
      pen.Path({{12, 4.2f}, {12, 14.6f}}, w);
      pen.Path({{7.6f, 10.6f}, {12, 15.0f}, {16.4f, 10.6f}}, w);
      pen.Path({{5.0f, 16.4f}, {5.0f, 19.8f}, {19.0f, 19.8f},
                {19.0f, 16.4f}}, w); break;
    case kTools:
      pen.Ring(12, 12, 3.5f, 1.75f);
      for (int i = 0; i < 8; ++i) {
        float a = i * pi / 4 + pi / 8;
        pen.Path({{12 + 5.7f * std::cos(a), 12 + 5.7f * std::sin(a)},
                  {12 + 8.3f * std::cos(a), 12 + 8.3f * std::sin(a)}},
                 1.85f);
      }
      break;
    case kMenuDots:
      pen.Disc(12, 4.5f, 2.0f); pen.Disc(12, 12, 2.0f);
      pen.Disc(12, 19.5f, 2.0f); break;
  }
}

// TEAM20: صورة زر كروم كاملة الحجم (w×h): خلفية الزر
// مرسومة فيها لأن أزرار CEF ترسم لون ثيم التولبار فوق
// SetBackgroundColor (مقاس باللقطة: تبويبات غير نشطة
// وأزرار نافذة/نجمة ظهرت مستطيلات #463a20 على شريط/
// حبة أغمق). hover: مستطيل مدوّر أفتح داخل الحواف
// (inset/radius) كما نعومة Chrome؛ outline: إطار مدوّر
// خافت (زر بحث التبويبات في المعتمدة).
// TEAM26: تعبئة متدرجة رأسيًا (قاع اختياري) حتى يتصل
// صف التبويب النشط بجناحيه بلا إطار داخلي مستطيل.
inline void FillBg(Canvas& canvas, int w, int h, cef_color_t bg,
                   cef_color_t grad_bottom = 0) {
  for (int y = 0; y < h; ++y) {
    float t = grad_bottom && h > 1 ? float(y) / (h - 1) : 0.0f;
    auto ch = [&](int i) {
      float a = i == 0 ? CefColorGetR(bg) : i == 1 ? CefColorGetG(bg)
                                                   : CefColorGetB(bg);
      float b = !grad_bottom ? a
                : i == 0     ? CefColorGetR(grad_bottom)
                : i == 1     ? CefColorGetG(grad_bottom)
                             : CefColorGetB(grad_bottom);
      return static_cast<uint8_t>(a + (b - a) * t + 0.5f);
    };
    for (int x = 0; x < w; ++x) {
      uint8_t* out = &canvas.px[(y * w + x) * 4];
      out[0] = ch(0); out[1] = ch(1); out[2] = ch(2); out[3] = 255;
    }
  }
}
inline CefRefPtr<CefImage> MakeRect(Kind kind, int w, int h, int glyph,
                                    cef_color_t fg, cef_color_t bg,
                                    cef_color_t hover_fill = 0,
                                    cef_color_t outline = 0,
                                    cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  auto rounded = [&](cef_color_t c, float inset, float radius,
                     bool border_only) {
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, inset + radius, w - inset - radius);
        float qy = std::clamp(y + 0.5f, inset + radius, h - inset - radius);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        float a = std::clamp(radius - d + 0.5f, 0.0f, 1.0f);
        if (border_only)
          a *= std::clamp(d - (radius - 1.2f) + 0.5f, 0.0f, 1.0f);
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(c)),
                     static_cast<uint8_t>(CefColorGetG(c)),
                     static_cast<uint8_t>(CefColorGetB(c)), a);
      }
  };
  if (hover_fill && w >= 50) { // TEAM26 قرص ناعم إلا أزرار النافذة
    // TEAM23: hover أزرار النافذة مستطيل كامل كما Windows.
    for (int i = 0; i < w * h; ++i) {
      canvas.px[i * 4] = static_cast<uint8_t>(CefColorGetR(hover_fill));
      canvas.px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(hover_fill));
      canvas.px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(hover_fill));
      canvas.px[i * 4 + 3] = 255;
    }
  } else if (hover_fill) rounded(hover_fill, 1.0f, std::min(w, h) / 2.0f - 1.0f, false);  // TEAM21 قرص hover
  if (outline) rounded(outline, 1.0f, 10.0f, true);
  float off_x = (w - glyph) / 2.0f, off_y = (h - glyph) / 2.0f;
  Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(fg)),
          static_cast<uint8_t>(CefColorGetG(fg)),
          static_cast<uint8_t>(CefColorGetB(fg)),
          static_cast<float>(glyph), off_x, off_y};
  DrawGlyph(canvas, pen, kind);
  canvas.FlushCoverage();  // TEAM24
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// TEAM20: تركيب صورة قائمة (favicon حقيقي/بلاطة حرف)
// متمركزة فوق خلفية زر كاملة الحجم، بنفس سبب MakeRect.
inline CefRefPtr<CefImage> CompositeOnBg(CefRefPtr<CefImage> glyph_img,
                                         int w, int h, cef_color_t bg,
                                         cef_color_t hover_fill = 0,
                                         cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  if (hover_fill) {
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, 10.0f, w - 10.0f);
        float qy = std::clamp(y + 0.5f, 10.0f, h - 10.0f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(hover_fill)),
                     static_cast<uint8_t>(CefColorGetG(hover_fill)),
                     static_cast<uint8_t>(CefColorGetB(hover_fill)),
                     std::clamp(8.0f - d + 0.5f, 0.0f, 1.0f));
      }
  }
  int pw = 0, ph = 0;
  if (glyph_img) {
    auto bmp = glyph_img->GetAsBitmap(1.0f, CEF_COLOR_TYPE_RGBA_8888,
                                      CEF_ALPHA_TYPE_POSTMULTIPLIED, pw, ph);
    if (bmp && pw > 0 && ph > 0) {
      std::vector<uint8_t> raw(static_cast<size_t>(pw) * ph * 4);
      bmp->GetData(raw.data(), raw.size(), 0);
      // VIS2: favicon 32px داخل زر 20x24 كان يُقصّ شريطًا
      // عموديًا؛ تصغير فقط عند تجاوز الحاوية مع حفظ النسبة.
      int dw = pw, dh = ph;
      if (pw > w - 4 || ph > h - 4) {
        float scale = std::min((w - 4) / static_cast<float>(pw),
                               (h - 4) / static_cast<float>(ph));
        dw = std::max(1, static_cast<int>(pw * scale));
        dh = std::max(1, static_cast<int>(ph * scale));
      }
      int ox = (w - dw) / 2, oy = (h - dh) / 2;
      for (int y = 0; y < dh; ++y)
        for (int x = 0; x < dw; ++x) {
          int sx = x * pw / dw, sy = y * ph / dh;
          const uint8_t* p = &raw[(sy * pw + sx) * 4];
          canvas.Blend(ox + x, oy + y, p[0], p[1], p[2], p[3] / 255.0f);
        }
    }
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// خلفية حبة مستطيلة مدوّرة تُرسم صورةً: خلفية CefPanel
// المتداخلة لا تُرسم في CEF Views (أثبتته اللقطات)، فالحبة
// صورة خلف صف الأزرار بتخطيط Fill.
// TEAM18-SIDEBAR: مستطيل صلب (فاصل/حد 1px)؛ Pill
// بنصف قطر صفر شفاف تقريبًا فلا يصلح خطًا.
inline CefRefPtr<CefImage> Rect(int width, int height, cef_color_t color) {
  std::vector<uint8_t> px(width * height * 4, 0);
  for (int i = 0; i < width * height; ++i) {
    px[i * 4] = static_cast<uint8_t>(CefColorGetR(color));
    px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(color));
    px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(color));
    px[i * 4 + 3] = 255;
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, width, height, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}
inline CefRefPtr<CefImage> Pill(int width, int height, cef_color_t color,
                                int radius = 8) {
  static std::map<std::tuple<int, int, uint32_t, int>, CefRefPtr<CefImage>>
      cache;
  auto key = std::make_tuple(width, height, static_cast<uint32_t>(color),
                             radius);
  if (auto it = cache.find(key); it != cache.end()) return it->second;
  std::vector<uint8_t> px(width * height * 4, 0);
  uint8_t r = CefColorGetR(color), g = CefColorGetG(color),
          b = CefColorGetB(color);
  for (int y = 0; y < height; ++y)
    for (int x = 0; x < width; ++x) {
      float qx = std::clamp(static_cast<float>(x), static_cast<float>(radius),
                            static_cast<float>(width - radius - 1));
      float qy = std::clamp(static_cast<float>(y), static_cast<float>(radius),
                            static_cast<float>(height - radius - 1));
      float d = std::sqrt((x - qx) * (x - qx) + (y - qy) * (y - qy));
      float a = std::clamp(radius - d + 0.5f, 0.0f, 1.0f);
      uint8_t* p = &px[(y * width + x) * 4];
      p[0] = r; p[1] = g; p[2] = b;
      p[3] = static_cast<uint8_t>(a * 255);
    }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, width, height, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  cache[key] = image;
  return image;
}

// زاوية حبة مدوّرة بقوس AA (تبويب عمودي/ضيق
// ورقاقة مجموعة): مركز القوس عند (radius,radius)
// لأعلى-يسار الحبة، ويُزاح لأسفل بمقدار ارتفاع
// الصف الأوسط. الحد 1px على القوس.
inline CefRefPtr<CefImage> PillCornerR(bool left, bool top, int radius,
                                       int band_h, int mid_h,
                                       cef_color_t inside,
                                       cef_color_t border,
                                       cef_color_t outside) {
  const int w = radius, h = band_h;
  const float cx = left ? static_cast<float>(radius) : 0.0f;
  const float cy = top ? static_cast<float>(radius)
                       : static_cast<float>(radius - band_h - mid_h);
  std::vector<uint8_t> px(w * h * 4, 0);
  auto chan = [](cef_color_t c, int i) -> float {
    return i == 0 ? CefColorGetR(c) : i == 1 ? CefColorGetG(c)
                                            : CefColorGetB(c);
  };
  for (int y = 0; y < h; ++y)
    for (int x = 0; x < w; ++x) {
      float acc[3] = {0, 0, 0};
      const int kSub = 4;
      for (int sy = 0; sy < kSub; ++sy)
        for (int sx = 0; sx < kSub; ++sx) {
          float qx = x + (sx + 0.5f) / kSub;
          float qy = y + (sy + 0.5f) / kSub;
          float d = std::sqrt((qx - cx) * (qx - cx) +
                              (qy - cy) * (qy - cy));
          cef_color_t c = d > radius ? outside
                          : d > radius - 1 ? border
                                           : inside;
          for (int i = 0; i < 3; ++i) acc[i] += chan(c, i);
        }
      uint8_t* out = &px[(y * w + x) * 4];
      for (int i = 0; i < 3; ++i)
        out[i] = static_cast<uint8_t>(acc[i] / (kSub * kSub) + 0.5f);
      out[3] = 255;
    }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}

// بلاطة موقع للتبويب: مربع مدوّر بحرف الموقع (بديل favicon
// حتى يصل favicon الحقيقي من المحرك — عيب مرقم).
inline CefRefPtr<CefImage> SiteTile(char letter, int size, bool active) {
  Canvas canvas(size);
  Pen bg{canvas, static_cast<uint8_t>(active ? 0 : 255),
         static_cast<uint8_t>(active ? 0 : 255),
         static_cast<uint8_t>(active ? 0 : 255)};
  bg.RoundRect(2, 2, 22, 22, 5, true);
  // خط 5×7 مصغر للحروف اللاتينية والأرقام.
  static const std::map<char, std::vector<const char*>> kFont = {
      {'A', {"01110","10001","10001","11111","10001","10001","10001"}},
      {'B', {"11110","10001","10001","11110","10001","10001","11110"}},
      {'C', {"01110","10001","10000","10000","10000","10001","01110"}},
      {'D', {"11100","10010","10001","10001","10001","10010","11100"}},
      {'E', {"11111","10000","10000","11110","10000","10000","11111"}},
      {'F', {"11111","10000","10000","11110","10000","10000","10000"}},
      {'G', {"01110","10001","10000","10111","10001","10001","01111"}},
      {'H', {"10001","10001","10001","11111","10001","10001","10001"}},
      {'I', {"01110","00100","00100","00100","00100","00100","01110"}},
      {'J', {"00111","00010","00010","00010","00010","10010","01100"}},
      {'K', {"10001","10010","10100","11000","10100","10010","10001"}},
      {'L', {"10000","10000","10000","10000","10000","10000","11111"}},
      {'M', {"10001","11011","10101","10101","10001","10001","10001"}},
      {'N', {"10001","11001","10101","10011","10001","10001","10001"}},
      {'O', {"01110","10001","10001","10001","10001","10001","01110"}},
      {'P', {"11110","10001","10001","11110","10000","10000","10000"}},
      {'Q', {"01110","10001","10001","10001","10101","10010","01101"}},
      {'R', {"11110","10001","10001","11110","10100","10010","10001"}},
      {'S', {"01111","10000","10000","01110","00001","00001","11110"}},
      {'T', {"11111","00100","00100","00100","00100","00100","00100"}},
      {'U', {"10001","10001","10001","10001","10001","10001","01110"}},
      {'V', {"10001","10001","10001","10001","10001","01010","00100"}},
      {'W', {"10001","10001","10001","10101","10101","10101","01010"}},
      {'X', {"10001","01010","00100","00100","00100","01010","10001"}},
      {'Y', {"10001","01010","00100","00100","00100","00100","00100"}},
      {'Z', {"11111","00001","00010","00100","01000","10000","11111"}},
      {'0', {"01110","10001","10011","10101","11001","10001","01110"}},
      {'1', {"00100","01100","00100","00100","00100","00100","01110"}},
      {'2', {"01110","10001","00001","00110","01000","10000","11111"}},
      {'3', {"11111","00010","00100","00010","00001","10001","01110"}},
      {'4', {"00010","00110","01010","10010","11111","00010","00010"}},
      {'5', {"11111","10000","11110","00001","00001","10001","01110"}},
      {'6', {"00110","01000","10000","11110","10001","10001","01110"}},
      {'7', {"11111","00001","00010","00100","01000","01000","01000"}},
      {'8', {"01110","10001","10001","01110","10001","10001","01110"}},
      {'9', {"01110","10001","10001","01111","00001","00010","01100"}},
  };
  char up = letter >= 'a' && letter <= 'z' ? letter - 32 : letter;
  auto it = kFont.find(up);
  if (it != kFont.end()) {
    Pen fg{canvas, static_cast<uint8_t>(active ? 255 : 0),
           static_cast<uint8_t>(active ? 255 : 0),
           static_cast<uint8_t>(active ? 255 : 0)};
    float cell = 13.0f / 7;
    for (int row = 0; row < 7; ++row)
      for (int col = 0; col < 5; ++col)
        if (it->second[row][col] == '1')
          fg.RoundRect(6.5f + col * cell, 5.5f + row * cell,
                       6.5f + (col + 1) * cell, 5.5f + (row + 1) * cell,
                       0.4f, true);
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, size, size, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// TEAM22: نص مرسوم داخل صورة زر كاملة الخلفية بتشكيل
// Pango (عربي صحيح الاتجاه/الاتصال) بدل زر نص CEF الذي
// يرسم مستطيل ثيم وسيطًا حول العنوان. الخلفية لون السطح
// نفسه (نشط=تولبار، غير نشط=شريط) فلا مستطيل أصلًا.
inline CefRefPtr<CefImage> MakeTextImage(const std::string& text, int w,
                                         int h, cef_color_t fg,
                                         cef_color_t bg, bool align_right,
                                         int font_px = 13,
                                         int glyph_kind = -1,
                                         cef_color_t glyph_fg = 0,
                                         int pill_radius = 0,
                                         cef_color_t pill_fill = 0,
                                         cef_color_t hover_fill = 0,
                                         bool center = false,
                                         cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  if (pill_radius > 0) {
    // TEAM26 ظل سفلي ناعم تحت الشريحة البارزة.
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, static_cast<float>(pill_radius),
                              w - pill_radius - 0.5f);
        float qy = std::clamp(y - 1.5f, static_cast<float>(pill_radius),
                              h - pill_radius - 0.5f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y - 1.5f - qy) * (y - 1.5f - qy));
        canvas.Blend(x, y, 0x24, 0x1a, 0x0c,
                     0.55f * std::clamp(pill_radius - d + 0.5f, 0.0f, 1.0f));
      }
    // حبة ممتلئة: خارجها bg وداخلها pill_fill بقوس AA.
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, static_cast<float>(pill_radius),
                              w - pill_radius - 0.5f);
        float qy = std::clamp(y + 0.5f, static_cast<float>(pill_radius),
                              h - pill_radius - 0.5f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(pill_fill)),
                     static_cast<uint8_t>(CefColorGetG(pill_fill)),
                     static_cast<uint8_t>(CefColorGetB(pill_fill)),
                     std::clamp(pill_radius - d + 0.5f, 0.0f, 1.0f));
      }
  }
  if (hover_fill) {
    // TEAM23: قرص hover ناعم خلف الرمز/النص.
    float rad = std::min(w, h) / 2.0f - 1.0f;
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, rad + 1, w - rad - 1);
        float qy = std::clamp(y + 0.5f, rad + 1, h - rad - 1);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(hover_fill)),
                     static_cast<uint8_t>(CefColorGetG(hover_fill)),
                     static_cast<uint8_t>(CefColorGetB(hover_fill)),
                     std::clamp(rad - d + 0.5f, 0.0f, 1.0f));
      }
  }
  int text_x0 = 2;
  // شارة عدّاد (رقم واحد مع رمز): قرص صغير أسفل
  // الرمز كما مرجع الإضافات، لا نص بجانبه يختفي.
  const bool badge = glyph_kind >= 0 && text.size() == 1 &&
                     text[0] >= '0' && text[0] <= '9' &&
                     pill_radius == 0;
  if (glyph_kind >= 0) {
    // رمز الشريحة أصغر من رمز الشارة كما المرجع.
    float gs = pill_radius > 0 ? 24.0f
               : badge         ? 40.0f
                               : h * 0.72f;
    Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(glyph_fg)),
            static_cast<uint8_t>(CefColorGetG(glyph_fg)),
            static_cast<uint8_t>(CefColorGetB(glyph_fg)), gs,
            align_right ? w - gs - 8.0f : 6.0f, (h - gs) / 2.0f};
    DrawGlyph(canvas, pen, static_cast<Kind>(glyph_kind));
    canvas.FlushCoverage();  // TEAM24
    text_x0 = align_right ? 2 : static_cast<int>(gs) + 10;
    if (badge) {
      Pen box{canvas, 0x4b, 0x3f, 0x23};
      box.glyph_n = 24.0f;
      box.ox = w - 30.0f;
      box.oy = h / 2.0f + 1.0f;
      box.RoundRect(0, 0, 26, 21, 7, true);
      canvas.FlushCoverage();
    }
  }
#ifdef _WIN32
  // Windows: رسم نص GDI على DIB بنفس Canvas (تشكيل عربي من
  // نظام Windows نفسه؛ Segoe UI كما خط واجهة عبد الله).
  {
    int avail = badge ? 26
                : w - text_x0 - (glyph_kind >= 0 && align_right
                                     ? static_cast<int>(h * 0.72f) + 10
                                     : 2);
    avail = std::max(8, avail);
    int u16len = MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1,
                                     nullptr, 0);
    std::wstring wtext(u16len > 0 ? u16len : 1, L'\0');
    if (u16len > 0)
      MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1, wtext.data(),
                          u16len);
    if (!wtext.empty() && wtext.back() == L'\0') wtext.pop_back();
    BITMAPINFO bmi{};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;  // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    void* bits = nullptr;
    HDC dc = CreateCompatibleDC(nullptr);
    HBITMAP dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &bits,
                                   nullptr, 0);
    if (dc && dib && bits) {
      HGDIOBJ old_bmp = SelectObject(dc, dib);
      auto* px = static_cast<uint8_t*>(bits);
      for (int i = 0; i < w * h; ++i) {  // RGBA -> BGRA لـGDI
        px[i * 4] = canvas.px[i * 4 + 2];
        px[i * 4 + 1] = canvas.px[i * 4 + 1];
        px[i * 4 + 2] = canvas.px[i * 4];
        px[i * 4 + 3] = canvas.px[i * 4 + 3];
      }
      HFONT font = CreateFontW(
          -static_cast<int>(font_px), 0, 0, 0, FW_NORMAL, FALSE, FALSE,
          FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
          CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
          DEFAULT_PITCH | FF_DONTCARE, L"Segoe UI");
      HGDIOBJ old_font = SelectObject(dc, font);
      SetBkMode(dc, TRANSPARENT);
      SetTextColor(dc, RGB(CefColorGetR(fg), CefColorGetG(fg),
                           CefColorGetB(fg)));
      RECT rect;
      if (badge) {
        rect = {w - 30, h / 2 + 1, w - 4, h / 2 + 22};
      } else {
        rect = {text_x0, 0, text_x0 + avail, h};
      }
      UINT fmt = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS |
                 ((center || badge) ? DT_CENTER
                  : align_right     ? DT_RIGHT
                                    : DT_LEFT);
      DrawTextW(dc, wtext.c_str(), -1, &rect, fmt);
      GdiFlush();
      for (int i = 0; i < w * h; ++i) {  // BGRA -> RGBA، ألفا الأصل
        canvas.px[i * 4] = px[i * 4 + 2];
        canvas.px[i * 4 + 1] = px[i * 4 + 1];
        canvas.px[i * 4 + 2] = px[i * 4];
      }
      SelectObject(dc, old_font);
      DeleteObject(font);
      SelectObject(dc, old_bmp);
    }
    if (dib) DeleteObject(dib);
    if (dc) DeleteDC(dc);
  }
#else
  cairo_surface_t* surf = cairo_image_surface_create_for_data(
      canvas.px.data(), CAIRO_FORMAT_ARGB32, w, h, w * 4);
  cairo_t* cr = cairo_create(surf);
  // Canvas RGBA مستقيم؛ Cairo ARGB32 على little-endian
  // BGRA في الذاكرة: نبدّل R/B قبل الرسم وبعده.
  for (int i = 0; i < w * h; ++i) std::swap(canvas.px[i * 4], canvas.px[i * 4 + 2]);
  PangoLayout* layout = pango_cairo_create_layout(cr);
  PangoFontDescription* desc = pango_font_description_from_string("Sans");
  pango_font_description_set_absolute_size(desc, font_px * PANGO_SCALE);
  pango_layout_set_font_description(layout, desc);
  pango_layout_set_text(layout, text.c_str(), -1);
  int avail = badge ? 26
              : w - text_x0 - (glyph_kind >= 0 && align_right
                                   ? static_cast<int>(h * 0.72f) + 10
                                   : 2);
  pango_layout_set_width(layout, std::max(8, avail) * PANGO_SCALE);
  pango_layout_set_ellipsize(layout, PANGO_ELLIPSIZE_END);
  pango_layout_set_alignment(
      layout, (center || badge) ? PANGO_ALIGN_CENTER
              : align_right     ? PANGO_ALIGN_RIGHT
                                : PANGO_ALIGN_LEFT);
  int tw = 0, th = 0;
  pango_layout_get_pixel_size(layout, &tw, &th);
  cairo_set_source_rgb(cr, CefColorGetR(fg) / 255.0, CefColorGetG(fg) / 255.0,
                       CefColorGetB(fg) / 255.0);
  if (badge)
    cairo_move_to(cr, w - 30.0, h / 2.0 + 1.0 + (21 - th) / 2.0);
  else
    cairo_move_to(cr, text_x0, (h - th) / 2.0);
  pango_cairo_show_layout(cr, layout);
  cairo_surface_flush(surf);
  for (int i = 0; i < w * h; ++i) std::swap(canvas.px[i * 4], canvas.px[i * 4 + 2]);
  g_object_unref(layout);
  pango_font_description_free(desc);
  cairo_destroy(cr);
  cairo_surface_destroy(surf);
#endif
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}
}  // namespace icon

static std::chrono::steady_clock::time_point g_t0;
static double ElapsedMs() {
  return std::chrono::duration<double, std::milli>(
             std::chrono::steady_clock::now() - g_t0)
      .count();
}
static void Log(const char* tag, const std::string& msg) {
  std::printf("[%9.1f ms] %s %s\n", ElapsedMs(), tag, msg.c_str());
  std::fflush(stdout);
}
// S7-03/S7-04: لا أسرار ولا HTML داخلي في السجل أبدًا:
// data: بلا جسم، وquery/fragment وuserinfo تُنزع من كل رابط.
static std::string StripQuery(const std::string& url) {
  size_t cut = url.find_first_of("?#");
  return cut == std::string::npos ? url : url.substr(0, cut);
}
// TABR-01: اعتماد مضمّن (userinfo) لا يُحفظ على القرص
// أبدًا — جلسة/تاريخ/إشارات/سجل تنقل/تنزيلات. كان
// يُنزع من إدخالات السجل وحدها ويبقى حرفيًا في سطر
// التبويب بـsession.txt والتاريخ (مراجعة TABSTATE).
// النزع لأي مخطط بسلطة (://) و@ قبل أول / أو ? أو #.
static std::string StripUserinfo(const std::string& url) {
  size_t scheme = url.find("://");
  if (scheme == std::string::npos) return url;
  size_t auth = scheme + 3;
  size_t end = url.find_first_of("/?#", auth);
  size_t at = end == std::string::npos
                  ? url.rfind('@')
                  : (end > auth ? url.rfind('@', end - 1)
                                : std::string::npos);
  if (at != std::string::npos && at >= auth)
    return url.substr(0, auth) + url.substr(at + 1);
  return url;
}
// MERGE-04: استعلام بحث ONYX المحلي يظهر في شريط العنوان
// وتبويبه كـBrave، وحده دون أي بارامتر آخر؛ بقية query
// الأفعال الداخلية تُنزع كما هي (S7-03 أسرار).
static std::string SafeInternalTabUrl(const std::string& url) {
  const std::string prefix = "onyx://search?";
  if (url.rfind(prefix, 0) == 0) {
    std::string query = url.substr(prefix.size());
    size_t pos = 0;
    while (pos <= query.size()) {
      size_t amp = query.find('&', pos);
      std::string pair = query.substr(
          pos, amp == std::string::npos ? std::string::npos : amp - pos);
      if (pair.rfind("q=", 0) == 0)
        return "onyx://search?" + pair;
      if (amp == std::string::npos) break;
      pos = amp + 1;
    }
  }
  return StripQuery(url);
}
static std::string SafeUrlForLog(const std::string& url) {
  if (url.rfind("data:", 0) == 0)
    return "data:(internal " + std::to_string(url.size()) + " bytes)";
  if (url.rfind("file://", 0) == 0 &&
      url.find("/playlist-player-") != std::string::npos)
    return "onyx://playlist(player)";
  std::string cut = StripQuery(url);
  size_t scheme = cut.find("://");
  if (scheme != std::string::npos) {
    size_t auth = scheme + 3;
    size_t slash = cut.find('/', auth);
    size_t at = slash == std::string::npos
                    ? cut.rfind('@')
                    : (slash > auth ? cut.rfind('@', slash - 1)
                                    : std::string::npos);
    if (at != std::string::npos && at >= auth)
      cut = cut.substr(0, auth) + "***" + cut.substr(at);
  }
  return cut;
}

// C6-PRIV (REV3-01): mkdtemp وحده يرفض الموجود/المزروع ويعطي
// 0700؛ نتحقق صراحة (مجلد حقيقي لا رابط، مالكه نحن، 0700
// بالضبط) وإلا فشل مغلق: لا fallback لبروفايل العادية أبدًا.
// جذر مجلدات خاصة: /tmp افتراضيًا. ONYX_PRIVATE_TMP_ROOT
// يعزل تشغيلات اختبار متوازية (تنظيف البقايا عالمي في
// الجذر الواحد فكان إقلاع فريق آخر يمسح بقايا مجس HARD-06
// قبل فحصها). لا يُقبل إلا مطلقًا موجودًا مملوكًا لنا
// 0700 وليس رابطًا؛ غير ذلك /tmp كما كان.
static std::string PrivateTmpRoot() {
#ifdef _WIN32
  if (const char* env = std::getenv("ONYX_PRIVATE_TMP_ROOT");
      env && *env) {
    std::error_code ec;
    std::string root = onyx_win::NormalizeSlashes(env);
    if (std::filesystem::is_directory(root, ec) &&
        !std::filesystem::is_symlink(root, ec))
      return root;
    Log("PRIVATE_TMP_ROOT_REJECTED", "invalid-root-fallback-temp");
  }
  return onyx_win::TempRoot();
#else
  const char* env = std::getenv("ONYX_PRIVATE_TMP_ROOT");
  if (env && env[0] == '/') {
    struct stat st {};
    if (lstat(env, &st) == 0 && S_ISDIR(st.st_mode) &&
        st.st_uid == geteuid() && (st.st_mode & 0777) == 0700)
      return env;
    Log("PRIVATE_TMP_ROOT_REJECTED", "invalid-root-fallback-tmp");
  }
  return "/tmp";
#endif
}
static std::string PrivateTemplate(const char* leaf) {
  return PrivateTmpRoot() + "/" + leaf;
}
static bool MakePrivateTempDir(const std::string& tmpl_literal,
                               std::string* out) {
  out->clear();
  std::string tmpl = tmpl_literal;
  errno = 0;
  char* made = mkdtemp(tmpl.data());
  if (!made) {
    int e = errno;
    Log("PRIVATE_DIR_FAILED", std::string("mkdtemp: ") + std::strerror(e));
    return false;
  }
  struct stat st {};
#ifdef _WIN32
  // ACL مجلد %TEMP% للمستخدم يحكم؛ لا بتات 0700 على Windows.
  bool ok = lstat(made, &st) == 0 && S_ISDIR(st.st_mode) &&
            !std::filesystem::is_symlink(made);
#else
  bool ok = chmod(made, 0700) == 0 && lstat(made, &st) == 0 &&
            S_ISDIR(st.st_mode) && st.st_uid == geteuid() &&
            (st.st_mode & 0777) == 0700;
#endif
  if (!ok) {
    int e = errno;
    Log("PRIVATE_DIR_FAILED",
        std::string("verify0700: ") + std::strerror(e));
    rmdir(made);  // فارغ أُنشئ للتو؛ rmdir لا يمسح هدف رابط
    return false;
  }
  *out = made;
  return true;
}
// حذف شجرة خاصة بلا اتباع روابط أبدًا: كل خطوة openat/unlinkat
// نسبة لمجلد مفتوح O_NOFOLLOW، والرابط يُحذف نفسه لا هدفه،
// ولو بُدّل مجلد برابط بين الفحص والفتح يُحذف الرابط وحده.
#ifndef _WIN32
static bool RemoveTreeContents(int dir_fd, int depth) {
  if (depth > 64) return false;
  bool ok = true;
  for (int pass = 0; pass < 4; ++pass) {
    int dup_fd = dup(dir_fd);
    if (dup_fd < 0) return false;
    DIR* dir = fdopendir(dup_fd);
    if (!dir) {
      close(dup_fd);
      return false;
    }
    std::vector<std::string> names;
    while (auto* ent = readdir(dir)) {
      std::string name = ent->d_name;
      if (name != "." && name != "..") names.push_back(name);
    }
    closedir(dir);
    if (names.empty()) return ok;
    bool progress = false;
    for (const std::string& name : names) {
      struct stat st {};
      if (fstatat(dir_fd, name.c_str(), &st, AT_SYMLINK_NOFOLLOW) != 0) {
        if (errno == ENOENT) progress = true;
        else ok = false;
        continue;
      }
      if (S_ISDIR(st.st_mode)) {
        int child = openat(dir_fd, name.c_str(),
                           O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (child >= 0) {
          if (!RemoveTreeContents(child, depth + 1)) ok = false;
          close(child);
          if (unlinkat(dir_fd, name.c_str(), AT_REMOVEDIR) == 0 ||
              errno == ENOENT)
            progress = true;
          else
            ok = false;
        } else if (errno == ELOOP || errno == ENOTDIR) {
          if (unlinkat(dir_fd, name.c_str(), 0) == 0 || errno == ENOENT)
            progress = true;
          else
            ok = false;
        } else {
          ok = false;
        }
      } else if (unlinkat(dir_fd, name.c_str(), 0) == 0 ||
                 errno == ENOENT) {
        progress = true;
      } else {
        ok = false;
      }
    }
    if (!progress) return false;
  }
  return false;
}
#endif  // !_WIN32
static bool RemovePrivateTree(const std::string& path) {
  std::string prefix = PrivateTmpRoot() + "/onyx-private-";
#ifdef _WIN32
  // حذف شجرة خاصة بلا اتباع روابط: رفض رابط الجذر نفسه،
  // وfilesystem::remove_all لا يتبع روابط المجلدات الداخلية
  // إلى أهدافها (يحذف الرابط). البادئة كما Linux بالضبط.
  if (path.rfind(prefix, 0) != 0 ||
      path.find('/', prefix.size()) != std::string::npos) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "unexpected-path");
    return false;
  }
  std::error_code ec;
  if (!std::filesystem::exists(path, ec)) return true;
  if (std::filesystem::is_symlink(path, ec) ||
      !std::filesystem::is_directory(path, ec)) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "not-owned-dir");
    return false;
  }
  std::filesystem::remove_all(path, ec);
  bool ok = !ec && !std::filesystem::exists(path, ec);
  if (!ok) Log("PRIVATE_DIR_REMOVE_FAILED", "contents-or-race");
  return ok;
#else
  bool known = path.rfind(prefix, 0) == 0;
  if (!known ||
      path.find('/', prefix.size()) != std::string::npos) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "unexpected-path");
    return false;
  }
  int fd = open(path.c_str(), O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
  if (fd < 0) return errno == ENOENT;
  struct stat st {};
  bool ok = fstat(fd, &st) == 0 && S_ISDIR(st.st_mode) &&
            st.st_uid == geteuid();
  if (!ok) {
    close(fd);
    Log("PRIVATE_DIR_REMOVE_REJECTED", "not-owned-dir");
    return false;
  }
  ok = RemoveTreeContents(fd, 0);
  struct stat lst {};
  if (ok && (lstat(path.c_str(), &lst) != 0 || lst.st_ino != st.st_ino ||
             lst.st_dev != st.st_dev || !S_ISDIR(lst.st_mode)))
    ok = false;
  close(fd);
  if (ok && rmdir(path.c_str()) != 0 && errno != ENOENT) ok = false;
  if (!ok) Log("PRIVATE_DIR_REMOVE_FAILED", "contents-or-race");
  return ok;
#endif
}
// HARD-06/CLOSE-09: مجلدات خاصة تحمل هوية مالكها
// (pid + زمن بدء العملية من /proc/<pid>/stat حقل 22)؛
// إعادة استعمال pid لعملية أخرى لا تُبقي البقايا،
// وowner.pid مزروع برقم حي بلا زمن بدء مطابق لا يمنع
// التنظيف بعد سقف عمر ساعة. بلا pid تُمحى بعد 10 دقائق.
static long long ProcessStartTime(long long pid) {
#ifdef _WIN32
  HANDLE proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE,
                            static_cast<DWORD>(pid));
  if (!proc) return -1;
  FILETIME created{}, exited{}, kernel{}, user{};
  bool ok = GetProcessTimes(proc, &created, &exited, &kernel, &user);
  CloseHandle(proc);
  if (!ok) return -1;
  return (static_cast<long long>(created.dwHighDateTime) << 32) |
         created.dwLowDateTime;
#else
  std::ifstream in("/proc/" + std::to_string(pid) + "/stat");
  std::string stat;
  if (!std::getline(in, stat)) return -1;
  size_t close_paren = stat.rfind(')');
  if (close_paren == std::string::npos) return -1;
  std::istringstream rest(stat.substr(close_paren + 2));
  std::string field;
  // الحقول بعد comm تبدأ من 3؛ زمن البدء حقل 22 أي
  // العنصر 20 في الباقي.
  for (int i = 0; i < 20; ++i) {
    if (!(rest >> field)) return -1;
  }
  try {
    return std::stoll(field);
  } catch (...) {
    return -1;
  }
#endif
}
static void WritePrivateOwnerPid(const std::string& dir) {
  if (dir.empty()) return;
  int fd = open((dir + "/owner.pid").c_str(),
                O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
  if (fd < 0) return;
  std::string owner =
      std::to_string(static_cast<long long>(getpid())) + " " +
      std::to_string(ProcessStartTime(getpid()));
  long long written = write(fd, owner.data(), owner.size());
  (void)written;
  close(fd);
}
static void CleanupPrivateLeftovers() {
  std::error_code ec;
  int removed = 0;
  std::string prefix = PrivateTmpRoot() + "/onyx-private-";
  for (auto& entry :
       std::filesystem::directory_iterator(PrivateTmpRoot(), ec)) {
    std::string path = entry.path().string();
    if (path.rfind(prefix, 0) != 0) continue;
    if (!entry.is_directory(ec) || entry.is_symlink(ec)) continue;
    bool alive = false;
    {
      std::ifstream in(path + "/owner.pid");
      long long pid = 0;
      long long start = -1;
      auto mtime = entry.last_write_time(ec);
      auto age = std::filesystem::file_time_type::clock::now() - mtime;
      if (in >> pid && pid > 0) {
        bool pid_alive =
            kill(pid, 0) == 0 || errno == EPERM;
        if (in >> start && start > 0) {
          alive = pid_alive && ProcessStartTime(pid) == start;
        } else {
          // صيغة قديمة برقم فقط: سقف عمر ساعة مهما كان.
          alive = pid_alive && !ec && age < std::chrono::minutes(60);
        }
      } else {
        alive = !ec && age < std::chrono::minutes(10);
      }
    }
    if (!alive && RemovePrivateTree(path)) ++removed;
  }
  if (removed > 0)
    Log("PRIVATE_LEFT_OVERS_REMOVED", std::to_string(removed));
}
// كتابة ملف جلسة 0600 منذ الإنشاء باسم مؤقت فريد (mkstemp،
// لا اتباع رابط مزروع) ثم rename يستبدل الرابط نفسه لا هدفه.
static bool WriteFile0600Atomic(const std::string& path,
                                const std::string& content) {
  std::string parent =
      std::filesystem::path(path).parent_path().string();
  if (parent.empty()) parent = ".";
  std::error_code ec;
  std::filesystem::create_directories(parent, ec);
  std::string tmpl = parent + "/.onyx-session-XXXXXX";
  int fd = mkstemp(tmpl.data());
  if (fd < 0) return false;
  bool ok = fchmod(fd, 0600) == 0;
  size_t off = 0;
  while (ok && off < content.size()) {
    long long n = write(fd, content.data() + off, content.size() - off);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) ok = false;
    else off += static_cast<size_t>(n);
  }
  if (close(fd) != 0) ok = false;
  if (ok && rename(tmpl.c_str(), path.c_str()) != 0) ok = false;
  if (!ok) unlink(tmpl.c_str());
  return ok;
}
static bool AppendFile0600(const std::string& path,
                           const std::string& content) {
  int fd = open(path.c_str(),
                O_WRONLY | O_CREAT | O_APPEND | O_NOFOLLOW | O_CLOEXEC,
                0600);
  if (fd < 0) return false;
  bool ok = fchmod(fd, 0600) == 0;
  size_t off = 0;
  while (ok && off < content.size()) {
    long long n = write(fd, content.data() + off, content.size() - off);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) ok = false;
    else off += static_cast<size_t>(n);
  }
  if (close(fd) != 0) ok = false;
  return ok;
}

// خيارات تشغيل للفحص واللقطات والقياس (لا واجهة مستخدم).
struct Options {
  int width = 1280;
  int height = 800;
  int tabs = 1;
  std::string url;             // عنوان التبويب النشط الابتدائي
  std::string state = "ntp";   // ntp|page|tabs|menu|shields|find
  int hold_seconds = 0;        // إغلاق تلقائي بعدها (قياس/لقطة)
  std::string session_file;    // حفظ/استعادة جلسة
  bool restore = false;
  bool private_window = false;
  std::string profile_dir;
  std::string lang;
  long long suspend_idle_override = 0;  // عتبة اختبار صريحة فقط
  std::string pdf_out;                  // حفظ PDF بعد أول تحميل (اختبار)
  std::string url_template;             // {i} لتبويبات قياس متماثلة
  bool no_restore = false;
  int activate_after_seconds = 0;
  int activate_index = -1;
  int navigate_after_seconds = 0;  // اختبار: sec|url
  std::string navigate_after_url;
  int extract_after_seconds = 0;  // اختبار: sec|kind|page
  std::string extract_kind;
  std::string extract_page;
  // اختبار حالة تبويب: --actions-after=sec|action|arg قابلة
  // للتكرار (navigate/activate/back/forward/scroll/
  // extract-scroll/suspend-inactive). لا واجهة مستخدم.
  std::vector<std::tuple<int, std::string, std::string>> actions_after;
  bool check_update_now = false;
  bool apply_update_now = false;
  std::string update_manifest_url;
  std::string current_version_override;
};
static Options g_opt;
static int g_blocked_total = 0;
// TEAM14-INTEGRATION: كود عقد مفاتيح إقلاع PDF من
// Rust (0 سليم)؛ غير الصفر يفشل الإقلاع مغلقًا في
// OnContextInitialized بدل عارض ميت صامت.
static int g_pdf_switches_code = 0;
static int g_windows_open = 0;
static onyx::Profile g_profile;
static std::string g_profile_dir;
// Self-update state (Windows/GitHub Releases): startup check only
// notifies via banner; install starts from banner or explicit flag.
static std::mutex g_update_mu;
static std::string g_update_available_version;
static bool g_update_busy = false;
static void WriteUpdateStatus(const std::string& state,
                              const std::string& detail) {
  if (g_profile_dir.empty()) return;
  std::ofstream out(g_profile_dir + "/update-status.txt",
                    std::ios::trunc);
  out << "state=" << state << "\n" << detail << "\n";
}
static void StartUpdateCheck(bool apply, int delay_seconds);
// مجلد نافذة الخاصة الأولى يُنشأ في main قبل CEF حتى يكون
// فشله خروجًا صريحًا لا نافذة على بروفايل العادية (C6-PRIV).
static std::string g_initial_private_dir;
static void SaveProfileNow() {
  if (g_profile_dir.empty()) return;
  // TEAM9: كتابات prefs من Rust (Widevine/ثابت الخاص)
  // في profile.txt بعد تحميل المضيف لا يدهسها حفظه:
  // أسطر مجهولة على القرص تُدمج قبل الحفظ.
  {
    std::ifstream in(g_profile_dir + "/profile.txt");
    std::string line;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      std::string key = line.substr(0, line.find('='));
      bool known = false;
      for (auto& u : g_profile.unknown_lines)
        if (u.substr(0, u.find('=')) == key) {
          u = line;  // قيمة القرص أحدث (كتابة Rust)
          known = true;
        }
      // مفاتيح المضيف المعروفة تُكتب من حالته هو؛
      // المجهول وحده يُدمج إن لم يكن عندنا.
      static const char* kKnown[] = {
          "version", "language", "search_engine", "bookmarks_bar",
          "show_shields_stats", "show_clock", "background_index",
          "ntp_views", "ads_blocked", "trackers_blocked",
          "https_upgrades", "bandwidth_saved_bytes", "download_dir",
          "shields_enabled_default", "gpc_enabled",
          "brave.history.retention_days", "history_retention_days",
          "startup", "bookmarks_bar_always", "vertical_tabs",
          "vertical_collapsed", "sidebar_on", "ask_download_path",
          "show_shortcuts", "suspend_idle_minutes", "shortcut", "site"};
      for (auto* k : kKnown)
        if (key == k) known = true;
      if (!known) g_profile.unknown_lines.push_back(line);
    }
  }
  onyx::SaveProfile(g_profile_dir, g_profile);
}
// فلاتر مستخدم مجلد بعينه (TF-04): خاصة تقرأ
// filters.txt بروفايلها المؤقت لا العادية، فيتطابق
// حجب الطلبات مع حقن العارض. كاش لكل مسار بمفتاح
// (mtime+حجم): لا قراءة قرص مع كل طلب (S23-08).
static std::string CustomFiltersTextFor(const std::string& dir) {
  static std::map<std::string, std::pair<std::string, std::string>> cache;
  std::string path = dir + "/filters.txt";
  std::error_code ec;
  auto mtime = std::filesystem::last_write_time(path, ec);
  auto size = std::filesystem::file_size(path, ec);
  std::string key = ec ? "none"
                       : std::to_string(mtime.time_since_epoch().count()) +
                             ":" + std::to_string(size);
  auto it = cache.find(path);
  if (it != cache.end() && it->second.first == key) return it->second.second;
  std::ifstream in(path);
  std::string text = in ? std::string((std::istreambuf_iterator<char>(in)),
                                      std::istreambuf_iterator<char>())
                        : "";
  // سقف كاش: مسارات بروفايلات خاصة ميتة لا تتراكم.
  if (cache.size() > 8) cache.clear();
  cache[path] = {key, text};
  return text;
}

// TEAM15-HOST/TEAM16: رمز قرار عامل مشترك
// (websocket وfetch/XHR).
// طلبات العامل المشترك كلها (XHR/fetch/ws) تتجاوز
// معالجي موارد CEF عميلًا وسياقًا (مقاس حيًا:
// fetch محجوب القاعدة وصل الخادم بلا BLOCKED،
// ونقطة قرار XHR وصلته برمزها)، فلا قناة شبكية
// للمضيف منه. القناة الحقيقية الباقية Broadcast-
// Channel نفس الأصل بين حارس سكربت العامل
// المسبوق وحارس عارض الصفحة المنشئة: الحارس
// المسبوق يطلب القرار، وحارس الصفحة يرد بقرار
// Rust المتزامن نفسه (onyx_shields_decide_full
// نوع websocket) فيُعدّ ويُسجَّل كحجب صفحة.
// اسم القناة والرسائل برمز عشوائي 128 بت لكل
// مجلد بروفايل/خاصة في العملية، يُكتب ملفًا 0600
// في المجلد قبل أي صفحة فيقرأه حارس العارض عند
// حقنه ويضمّنه سبق العامل؛ كود الموقع لا يعرفه
// فلا يزوّر ردًا ولا يفتح oracle. لا صفحة مستمعة
// (أُغلقت/عُطّلت Shields بعد بدء العامل) مهلة
// الحارس فشل مغلق معلن.
static std::string EnsureWsDecideToken(const std::string& dir) {
  static std::mutex mutex;
  static std::map<std::string, std::string> tokens;
  std::lock_guard<std::mutex> lock(mutex);
  auto it = tokens.find(dir);
  if (it != tokens.end()) return it->second;
  static std::atomic<unsigned long long> counter{0};
  unsigned long long seed =
      std::chrono::steady_clock::now().time_since_epoch().count() ^
      (static_cast<unsigned long long>(getpid()) << 32) ^
      (++counter * 0x9e3779b97f4a7c15ULL);
  char hex[40];
  std::snprintf(hex, sizeof(hex), "%016llx%016llx",
                static_cast<unsigned long long>(seed),
                static_cast<unsigned long long>(
                    seed * 0xbf58476d1ce4e5b9ULL));
  std::string token(hex);
  std::string path = dir + "/ws-decide-token.txt";
  {
    std::ofstream out(path, std::ios::trunc);
    out << token << "\n";
  }
  std::error_code ec;
  std::filesystem::permissions(
      path,
      std::filesystem::perms::owner_read |
          std::filesystem::perms::owner_write,
      std::filesystem::perm_options::replace, ec);
  tokens[dir] = token;
  return token;
}
static std::string ReadWsDecideToken(const std::string& dir) {
  std::ifstream in(dir + "/ws-decide-token.txt");
  std::string token;
  if (in) std::getline(in, token);
  if (token.size() != 32 ||
      token.find_first_not_of("0123456789abcdef") !=
          std::string::npos)
    return "";
  return token;
}
// حارس عامل مشترك المسبوق لسكربته (TEAM15 websocket،
// TEAM16 fetch/XHR): قرار غير متزامن عبر
// BroadcastChannel لحارس عارض الصفحة المنشئة، والقرار
// نفسه من Rust (onyx_shields_decide_full بنوع
// xmlhttprequest كما kXhr عند Brave لطلبات fetch/XHR
// من أي سياق، وطريقة الطلب الحقيقية) ببروفايل نافذة
// الصفحة ومجلد خاصتها وفلاترها. المحجوب fetch يرفض
// TypeError وXHR خطأ status=0/readyState=4 بلا وصول
// للخادم، وredirect يُخدم جسمه المحلي، وremoveparam
// يعيد كتابة الرابط، والشرعي يمر بالأصلي حرفيًا.
// لا قناة/لا مستمع/مهلة 15ث = فشل مغلق. XHR متزامن
// لا قناة قرار متزامنة له فيفشل مغلقًا NetworkError
// (كان ممر هرب مقاسًا في TEAM15). غير http/https
// (data:/blob:) خارج adblock فيمر أصليًا.
static std::string SharedWorkerGuardPrelude(const std::string& token) {
  std::string js = R"JS(;/*onyx-shared-worker-guard*/(function(){try{
if(self.__onyxSharedGuard)return;
Object.defineProperty(self,'__onyxSharedGuard',{value:1});
var TOKEN='__TOKEN__';
var bc=null;try{bc=new BroadcastChannel('onyx-ws-decide-'+TOKEN);}catch(e){}
var pending={},seq=0;
if(bc)bc.onmessage=function(e){
  var d=e.data;if(!d||d.t!==TOKEN||!d.id)return;
  var f=pending[d.id];if(f){delete pending[d.id];f(d);}
};
function requestDecide(url,type,method,cb){
  var id='s'+(++seq)+'-'+Math.floor(Math.random()*1e15).toString(36)+
         Math.floor(Math.random()*1e15).toString(36);
  var timer=setTimeout(function(){
    if(pending[id]){delete pending[id];cb({blocked:1});}
  },15000);
  pending[id]=function(d){clearTimeout(timer);cb(d||{blocked:1});};
  try{
    if(!bc)throw new Error('no-channel');
    bc.postMessage({t:TOKEN,id:id,url:url,type:type,method:method});
  }catch(e){
    if(pending[id]){delete pending[id];clearTimeout(timer);
      cb({blocked:1});}
  }
}
var NativeWS=self.WebSocket;
if(NativeWS){
function Guarded(url,protocols){
  var abs=null;
  try{abs=new URL(String(url),location.href).href;}catch(e){}
  if(!abs||!/^wss?:/i.test(abs)){
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  var me=this;
  this.url=abs;this.readyState=0;this.extensions='';
  this.protocol='';this.binaryType='blob';
  this._queue=[];this._queuedBytes=0;
  this._real=null;this._closePending=null;this._decided=false;
  requestDecide(abs,'websocket','GET',function(d){
    if(me._decided)return;me._decided=true;
    if(d.blocked||me._closePending){me._fail();return;}
    var real;
    try{
      real=protocols===undefined?new NativeWS(url)
                                :new NativeWS(url,protocols);
    }catch(e){me._fail();return;}
    me._real=real;me.url=real.url;
    try{real.binaryType=me.binaryType;}catch(e){}
    real.onopen=function(){
      me.readyState=1;me.protocol=real.protocol;
      me.extensions=real.extensions;
      var q=me._queue;me._queue=[];me._queuedBytes=0;
      for(var i=0;i<q.length;i++){try{real.send(q[i]);}catch(e){}}
      me._fire(new Event('open'));
    };
    real.onmessage=function(e){
      var ev;
      try{ev=new MessageEvent('message',{data:e.data,
        origin:e.origin,lastEventId:e.lastEventId});}
      catch(err){ev=e;}
      me._fire(ev);
    };
    real.onerror=function(){me._fire(new Event('error'));};
    real.onclose=function(e){
      me.readyState=3;
      var ev;
      try{ev=new CloseEvent('close',{code:e.code,
        reason:e.reason,wasClean:e.wasClean});}
      catch(err){ev=e;}
      me._fire(ev);
    };
  });
}
Guarded.prototype=Object.create(EventTarget.prototype);
Guarded.prototype.constructor=Guarded;
Guarded.prototype._fail=function(){
  if(this.readyState===3)return;
  this.readyState=3;this._queue=[];this._queuedBytes=0;
  this._fire(new Event('error'));
  var ev;
  try{ev=new CloseEvent('close',{code:1006,wasClean:false});}
  catch(e){ev=new Event('close');}
  this._fire(ev);
};
Guarded.prototype._fire=function(ev){
  var h=this['on'+ev.type];
  if(typeof h==='function'){try{h.call(this,ev);}catch(e){}}
  try{this.dispatchEvent(ev);}catch(e){}
};
Guarded.prototype.send=function(data){
  if(this.readyState===1&&this._real){this._real.send(data);return;}
  if(this.readyState===0){
    this._queue.push(data);
    this._queuedBytes+=typeof data==='string'?data.length:
      (data&&data.byteLength)||(data&&data.size)||0;
    return;
  }
  throw new DOMException('WebSocket is not open','InvalidStateError');
};
Guarded.prototype.close=function(code,reason){
  if(this.readyState===3)return;
  if(this._real){this.readyState=2;this._real.close(code,reason);}
  else{this._closePending=[code,reason];this.readyState=2;}
};
Object.defineProperty(Guarded.prototype,'bufferedAmount',{
  get:function(){
    return this._queuedBytes+
      (this._real?this._real.bufferedAmount:0);
  }});
['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k,i){
  Guarded[k]=i;Guarded.prototype[k]=i;
});
self.WebSocket=Guarded;
}
// TEAM16: fetch — القرار قبل أي إرسال؛ الشرعي بالأصلي
// وبوسائطه حرفيًا، والمحجوب رفض TypeError كحجب شبكة،
// وredirect استجابة محلية بجسم Rust، وremoveparam
// رابط معاد كتابته (Request يعاد بناؤه به).
var NativeFetch=self.fetch;
if(NativeFetch){
  var guardedFetch=function(input,init){
    var rawUrl,method='GET',signal=null,isRequest=false;
    try{
      if(input&&typeof input==='object'&&'url' in input){
        isRequest=true;rawUrl=input.url;
        method=input.method||'GET';signal=input.signal||null;
      }else rawUrl=String(input);
      if(init){
        if(init.method)method=init.method;
        if(init.signal)signal=init.signal;
      }
    }catch(e){return NativeFetch.call(self,input,init);}
    var abs=null;
    try{abs=new URL(rawUrl,location.href).href;}catch(e){}
    if(!abs||!/^https?:/i.test(abs)||(signal&&signal.aborted))
      return NativeFetch.call(self,input,init);
    method=String(method).toUpperCase();
    return new Promise(function(resolve,reject){
      var settled=false;
      if(signal&&signal.addEventListener){
        signal.addEventListener('abort',function(){
          if(settled)return;settled=true;
          reject(signal.reason||
            new DOMException('The operation was aborted','AbortError'));
        },{once:true});
      }
      requestDecide(abs,'xmlhttprequest',method,function(d){
        if(settled)return;settled=true;
        if(d.blocked){reject(new TypeError('Failed to fetch'));return;}
        try{
          if(d.redirectBody!==undefined&&d.redirectBody!==null){
            resolve(new Response(d.redirectBody,{
              status:200,statusText:'OK',
              headers:{'Content-Type':
                d.redirectMime||'application/octet-stream',
                'Cache-Control':'no-store'}}));
            return;
          }
          if(d.rewrite&&d.rewrite!==abs){
            if(isRequest)
              resolve(NativeFetch.call(self,
                new Request(d.rewrite,input),init));
            else
              resolve(NativeFetch.call(self,d.rewrite,init));
            return;
          }
          resolve(NativeFetch.call(self,input,init));
        }catch(e){reject(e);}
      });
    });
  };
  try{Object.defineProperty(guardedFetch,'name',{value:'fetch'});}
  catch(e){}
  try{
    Object.defineProperty(self,'fetch',{value:guardedFetch,
      writable:true,configurable:true});
  }catch(e){self.fetch=guardedFetch;}
}
// TEAM16: XHR — وكيل Proxy فوق الأصلي: الشرعي كله
// أصلي (خصائص/أحداث/ترويسات)، والمحجوب/redirect
// حالة اصطناعية readyState=4 يراها المعالج عبر
// this والهدف معًا، وremoveparam إعادة فتح بالرابط
// الجديد مع إعادة ترويسات المستخدم وoverrideMimeType.
var NativeXHR=self.XMLHttpRequest;
if(NativeXHR){
  function GuardedXHR(){
    var xhr=new NativeXHR();
    var st={method:'GET',url:'',async:true,openArgs:null,headers:[],
      mimeOverride:null,pending:false,aborted:false,synth:null,
      handlers:{},listeners:[]};
    var proxy;
    function retarget(e){
      try{Object.defineProperty(e,'target',{value:proxy});}catch(err){}
      try{Object.defineProperty(e,'currentTarget',
        {value:proxy});}catch(err){}
      return e;
    }
    function fire(type){
      var ev;
      try{ev=new ProgressEvent(type);}catch(e){ev=new Event(type);}
      xhr.dispatchEvent(ev);
    }
    function finishSynth(kind){
      fire('loadstart');fire('readystatechange');
      fire(kind);fire('loadend');
    }
    function synthResponse(){
      var s=st.synth,rt='';
      try{rt=xhr.responseType||'';}catch(e){}
      if(s.status===0)
        return rt==='arraybuffer'?new ArrayBuffer(0):
          rt==='blob'?new Blob([]):rt==='json'?null:'';
      if(rt==='arraybuffer')return s.body;
      if(rt==='blob')return new Blob([s.body],{type:s.mime||''});
      if(rt==='json'){
        try{return JSON.parse(s.text);}catch(e){return null;}
      }
      if(rt==='document')return null;
      return s.text;
    }
    proxy=new Proxy(xhr,{
      get:function(t,p){
        if(st.synth){
          if(p==='readyState')return 4;
          if(p==='status')return st.synth.status;
          if(p==='statusText')
            return st.synth.status===200?'OK':'';
          if(p==='responseURL')return st.url;
          if(p==='response')return synthResponse();
          if(p==='responseText'){
            var rt='';try{rt=xhr.responseType||'';}catch(e){}
            if(rt&&rt!=='text')
              throw new DOMException('responseText unavailable',
                'InvalidStateError');
            return st.synth.text||'';
          }
          if(p==='responseXML')return null;
          if(p==='getResponseHeader')return function(name){
            if(st.synth.status===200&&
               String(name).toLowerCase()==='content-type')
              return st.synth.mime||null;
            return null;
          };
          if(p==='getAllResponseHeaders')return function(){
            return st.synth.status===200&&st.synth.mime?
              'content-type: '+st.synth.mime+'\r\n':'';
          };
        }
        if(p==='open')return function(method,url,async,user,pass){
          var abs=null;
          try{abs=new URL(String(url),location.href).href;}
          catch(e){}
          st.method=String(method||'GET').toUpperCase();
          st.url=abs||String(url);
          st.async=async!==false;
          st.openArgs=[method,url,async,user,pass];
          st.headers=[];st.mimeOverride=null;
          st.synth=null;st.aborted=false;st.pending=false;
          return xhr.open.apply(xhr,arguments);
        };
        if(p==='setRequestHeader')return function(k,v){
          var r=xhr.setRequestHeader(k,v);
          st.headers.push([k,v]);return r;
        };
        if(p==='overrideMimeType')return function(m){
          var r=xhr.overrideMimeType(m);st.mimeOverride=m;return r;
        };
        if(p==='addEventListener')
          return function(type,listener,options){
            if(!listener)return;
            var wrapped=function(e){
              var fn=typeof listener==='function'?listener:
                listener.handleEvent;
              if(fn)fn.call(proxy,retarget(e));
            };
            st.listeners.push({type:type,listener:listener,
              wrapped:wrapped});
            xhr.addEventListener(type,wrapped,options);
          };
        if(p==='removeEventListener')
          return function(type,listener,options){
            for(var i=0;i<st.listeners.length;i++){
              var L=st.listeners[i];
              if(L.type===type&&L.listener===listener){
                xhr.removeEventListener(type,L.wrapped,options);
                st.listeners.splice(i,1);return;
              }
            }
          };
        if(p==='abort')return function(){
          if(st.pending){
            st.pending=false;st.aborted=true;
            st.synth={status:0,text:'',
              body:new ArrayBuffer(0),mime:''};
            fire('readystatechange');fire('abort');fire('loadend');
            return;
          }
          return xhr.abort();
        };
        if(p==='send')return function(body){
          if(!/^https?:/i.test(st.url))return xhr.send(body);
          if(!st.async)
            throw new DOMException(
              'Synchronous XHR in a guarded SharedWorker is blocked',
              'NetworkError');
          if(st.pending)
            throw new DOMException('send already in progress',
              'InvalidStateError');
          st.pending=true;st.aborted=false;
          requestDecide(st.url,'xmlhttprequest',st.method,
            function(d){
              if(st.aborted)return;
              st.pending=false;
              if(d.blocked){
                st.synth={status:0,text:'',
                  body:new ArrayBuffer(0),mime:''};
                finishSynth('error');return;
              }
              if(d.redirectBody!==undefined&&
                 d.redirectBody!==null){
                var text='';
                try{
                  text=new TextDecoder().decode(
                    new Uint8Array(d.redirectBody));
                }catch(e){}
                st.synth={status:200,text:text,body:d.redirectBody,
                  mime:d.redirectMime||''};
                finishSynth('load');return;
              }
              if(d.rewrite&&d.rewrite!==st.url){
                try{
                  xhr.open(st.method,d.rewrite,true,
                    st.openArgs?st.openArgs[3]:undefined,
                    st.openArgs?st.openArgs[4]:undefined);
                  for(var i=0;i<st.headers.length;i++)
                    xhr.setRequestHeader(st.headers[i][0],
                                         st.headers[i][1]);
                  if(st.mimeOverride)
                    xhr.overrideMimeType(st.mimeOverride);
                }catch(e){
                  st.synth={status:0,text:'',
                    body:new ArrayBuffer(0),mime:''};
                  finishSynth('error');return;
                }
              }
              xhr.send(body);
            });
        };
        if(typeof p==='string'&&p.length>2&&p.indexOf('on')===0)
          return st.handlers[p]||null;
        var v=Reflect.get(t,p,t);
        return typeof v==='function'?v.bind(t):v;
      },
      set:function(t,p,v){
        if(typeof p==='string'&&p.length>2&&p.indexOf('on')===0){
          st.handlers[p]=v;
          t[p]=typeof v==='function'?function(e){
            var h=st.handlers[p];
            if(h)h.call(proxy,retarget(e));
          }:null;
          return true;
        }
        return Reflect.set(t,p,v,t);
      }
    });
    return proxy;
  }
  GuardedXHR.prototype=NativeXHR.prototype;
  ['UNSENT','OPENED','HEADERS_RECEIVED','LOADING','DONE']
    .forEach(function(k){GuardedXHR[k]=NativeXHR[k];});
  try{
    Object.defineProperty(self,'XMLHttpRequest',
      {value:GuardedXHR,writable:true,configurable:true});
  }catch(e){self.XMLHttpRequest=GuardedXHR;}
}
}catch(e){}})();
)JS";
  size_t pos = js.find("__TOKEN__");
  if (pos != std::string::npos) js.replace(pos, 9, token);
  return js;
}

// TEAM7-INTEGRATION + TEAM8-TF06: قصّ احتفاظ التاريخ
// عبر LinkRuntime في Rust بدل مرآة PruneHistoryLines
// المحذوفة، بخرج ديناميكي يتسع لتمدد تطبيع أسطر
// الرابط-وحده (كان البفر الداخل+1024 فيفشل القصّ كله)
// وبلا تحويل حجم إلى int. فشل FFI المعلن (فوق سقف
// 256MiB أو تخصيص) يبقي الأسطر كما هي ويسجل صراحة،
// لا قصّ جزئي صامت.
static size_t PruneHistoryViaLink(std::vector<std::string>* lines,
                                  long long now_unix,
                                  long long retention_days_pref) {
  std::string text;
  for (auto& line : *lines) text += line + "\n";
  if (text.size() > (256u << 20)) {
    Log("HISTORY_PRUNE_FFI_FAILED", "code=input-too-large");
    return 0;
  }
  long long pruned = 0;
  long long out_len = 0;
  int status = 0;
  char* raw = onyx_link_history_prune_alloc(
      text.c_str(), now_unix, static_cast<int>(retention_days_pref),
      &out_len, &pruned, &status);
  if (!raw || out_len < 0) {
    Log("HISTORY_PRUNE_FFI_FAILED", "code=" + std::to_string(status));
    onyx_link_free(raw, out_len > 0 ? out_len : 0);
    return 0;
  }
  std::string out(raw, static_cast<size_t>(out_len));
  onyx_link_free(raw, out_len);
  std::vector<std::string> kept;
  size_t i = 0;
  while (i < out.size()) {
    size_t j = out.find('\n', i);
    std::string line =
        out.substr(i, j == std::string::npos ? j : j - i);
    if (!line.empty()) kept.push_back(line);
    if (j == std::string::npos) break;
    i = j + 1;
  }
  *lines = kept;
  return pruned > 0 ? static_cast<size_t>(pruned) : 0;
}
// ملخص بوابات خدماتنا الست عشرة عند الإقلاع من
// OwnServices::rows() عبر FFI: بوابة صريحة لا ادعاء
// خدمة منشورة (SPEC بندا 25/26).
static void LogServicesGates(const std::string& profile_dir) {
  static thread_local char buf[8192];
  int n = onyx_link_services_rows(profile_dir.c_str(), buf, sizeof(buf));
  if (n <= 0) {
    Log("SERVICES_GATES", "unavailable");
    return;
  }
  std::string tsv(buf, static_cast<size_t>(n));
  auto count_of = [&tsv](const char* needle) {
    int count = 0;
    size_t pos = 0;
    while ((pos = tsv.find(needle, pos)) != std::string::npos) {
      ++count;
      pos += std::string(needle).size();
    }
    return count;
  };
  int rows = count_of("\n");
  Log("SERVICES_GATES",
      "rows=" + std::to_string(rows) +
          " needs_own_service=" + std::to_string(count_of("NeedsOwnService")) +
          " ready_local=" + std::to_string(count_of("ReadyLocal")) +
          " ready_configured_unverified=" +
          std::to_string(count_of("ReadyConfiguredUnverified")) +
          " disabled_by_decision=" +
          std::to_string(count_of("DisabledByDecision")));
}


// TEAM16: حدث قرار بحث/Talk/حساب عبر FFI واحد
// (cef_ffi.rs): خرج TSV `key\tvalue` فيه action/
// gate/reason دائمًا. السجل بالقرار وحده: لا استعلام
// بحث ولا remote_url ولا أي سر يُسجَّل أبدًا. فشل
// FFI فشل مغلق معلن (خريطة فارغة = لا فعل خادمي).
static std::map<std::string, std::string> CefServiceEvent(
    const std::string& event, const std::string& fields) {
  static thread_local std::vector<char> buf(1 << 16);
  int n = onyx_cef_service_event(event.c_str(), fields.c_str(),
                                 buf.data(),
                                 static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("CEF_SERVICE_FFI_FAILED",
        event + " code=" + std::to_string(n));
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  Log("CEF_SERVICE", event + " action=" + kv["action"] +
                         " gate=" + kv["gate"] +
                         " reason=" + kv["reason"]);
  return kv;
}
// TEAM9: حدث سطح مضيف عبر FFI واحد (integration.rs):
// خرج TSV `key\tvalue`، وخطوات PSST بترميز طولي
// بعد أسطرها. فشل FFI معلن بسجل لا صمت.
static std::map<std::string, std::string> HostSurfaceEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out = nullptr) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_host_surface_event(event.c_str(), fields.c_str(), buf.data(),
                                  static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("HOST_SURFACE_FFI_FAILED",
        event + " code=" + std::to_string(n));
    if (raw_out) raw_out->clear();
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  if (raw_out) *raw_out = raw;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos && line.rfind("psst_step\t", 0) != 0)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
    if (line.rfind("psst_step\t", 0) == 0) break;
  }
  std::string extra;
  if (kv.count("disabled") && !kv["disabled"].empty())
    extra = " disabled=" + kv["disabled"];
  Log("HOST_SURFACE", event + " action=" + kv["action"] +
                          " gate=" + kv["gate"] + extra);
  return kv;
}
// TEAM11: حد بوابة حي من Rust (DRM/PDF/تهديد/جلب/
// تقرير) ببروتوكول TSV نفسه؛ فشل FFI معلن بسجل.
static std::map<std::string, std::string> GateBoundaryEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out = nullptr) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_gate_boundary(event.c_str(), fields.c_str(), buf.data(),
                             static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("GATE_BOUNDARY_FFI_FAILED", event + " code=" + std::to_string(n));
    if (raw_out) raw_out->clear();
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  if (raw_out) *raw_out = raw;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  Log("GATE_BOUNDARY", event + " action=" + kv["action"] +
                           " gate=" + kv["gate"] +
                           " reason=" + kv["reason"] +
                           " defect=" + kv["defect"]);
  return kv;
}
static std::map<std::string, std::string> ParseTsvMeta(const std::string& raw) {
  std::map<std::string, std::string> kv;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  return kv;
}
static std::string OriginOf(const std::string& url) {
  size_t scheme = url.find("://");
  if (scheme == std::string::npos) return "";
  size_t slash = url.find('/', scheme + 3);
  return slash == std::string::npos ? url : url.substr(0, slash);
}

static std::string UrlEncode(const std::string& s) {
  static const char* hex = "0123456789ABCDEF";
  std::string out;
  for (unsigned char c : s) {
    if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
        (c >= '0' && c <= '9') || c == '-' || c == '_' || c == '.' ||
        c == '~') {
      out += static_cast<char>(c);
    } else {
      out += '%';
      out += hex[c >> 4];
      out += hex[c & 15];
    }
  }
  return out;
}

// TEAM12: فك percent لmeta المحفظة (ملخص/نقطة RPC/
// معرّف إطار)؛ فاسد يبقى كما هو بلا انهيار.
static std::string WalletPctDecode(const std::string& s) {
  std::string out;
  for (size_t i = 0; i < s.size(); i++) {
    if (s[i] == '%' && i + 2 < s.size()) {
      auto hex = [](char c) -> int {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        return -1;
      };
      int hi = hex(s[i + 1]), lo = hex(s[i + 2]);
      if (hi >= 0 && lo >= 0) {
        out += static_cast<char>(hi * 16 + lo);
        i += 2;
        continue;
      }
    }
    out += s[i];
  }
  return out;
}

// مرحلتا 4 و5: صفحات/أفعال من Rust، وcallbacks تنزيل حية.
static bool IsStage45Page(const std::string& page) {
  return page == "downloads" || page == "bookmarks" || page == "history" ||
         page == "passwords" || page == "permissions" ||
         page == "clear-data" || page == "extensions" || page == "wallet";
}
static bool IsStage6Page(const std::string& page) {
  return page == "reliability" || page == "import" || page == "update" ||
         page == "accessibility" || page == "recovery";
}
static bool IsStage7Page(const std::string& page) {
  return page == "reader" || page == "translate" || page == "news" ||
         page == "playlist" || page == "leo" || page == "sync" ||
         page == "tor" || page == "rewards" ||
         page == "services" || page == "search" ||
         page == "talk" || page == "account" ||
         page == "host-surfaces";
}
// VIS2: عنوان تبويب صفحة داخلية باسمها المقروء بلغة
// الواجهة كما Brave (الإعدادات لا settings)؛ OnTitleChange
// لا يحدّث عناوين onyx:// فالمصدر هنا لمساري الفتح والتنقل.
static std::string InternalTabTitle(const std::string& page) {
  bool ar = g_profile.Ar();
  auto titled = [&](const char* slug, const char* a, const char* e) {
    return page == slug ? std::string(ar ? a : e) : std::string();
  };
  // VIS2R-05: كل الصفحات الداخلية المعروفة لا ست فقط؛
  // slug مجهول وحده يرجع كما هو.
  static const struct {
    const char* slug;
    const char* ar;
    const char* en;
  } kTitles[] = {
      {"settings", "الإعدادات", "Settings"},
      {"history", "السجل", "History"},
      {"bookmarks", "الإشارات", "Bookmarks"},
      {"downloads", "التنزيلات", "Downloads"},
      {"extensions", "الإضافات", "Extensions"},
      {"wallet", "المحفظة", "Wallet"},
      {"passwords", "كلمات المرور", "Passwords"},
      {"permissions", "أذونات المواقع", "Site permissions"},
      {"clear-data", "مسح بيانات التصفح", "Clear browsing data"},
      {"reliability", "الاعتمادية والذاكرة", "Reliability & memory"},
      {"import", "الاستيراد", "Import"},
      {"update", "التحديث", "Update"},
      {"accessibility", "إمكانية الوصول", "Accessibility"},
      {"recovery", "الاسترداد", "Recovery"},
      {"reader", "وضع القراءة", "Reader"},
      {"translate", "الترجمة", "Translate"},
      {"news", "الأخبار — ملغاة", "News — cancelled"},
      {"playlist", "قائمة التشغيل", "Playlist"},
      {"leo", "مساعد ONYX", "ONYX assistant"},
      {"sync", "المزامنة — ملغاة", "Sync — cancelled"},
      {"tor", "حالة Tor", "Tor status"},
      {"rewards", "المكافآت", "Rewards"},
      {"services", "الخدمات", "Services"},
      {"search", "البحث", "Search"},
      {"talk", "المكالمات", "Talk"},
      {"account", "الحساب", "Account"},
      {"host-surfaces", "أسطح المضيف", "Host surfaces"},
      {"version", "الإصدار والمحرك", "Version & engine"},
      {"shortcuts", "الاختصارات", "Shortcuts"},
      {"newtab", "تبويب جديد", "New tab"},
      {"customize", "تخصيص", "Customize"},
      {"vpn", "VPN — ملغى", "VPN — cancelled"},
  };
  for (const auto& row : kTitles) {
    std::string t = titled(row.slug, row.ar, row.en);
    if (!t.empty()) return t;
  }
  return page;
}

static bool IsHostPage(const std::string& page) {
  // S900CR-04: customize/vpn صفحتا مضيف صريحتان؛
  // عنوان صحيح فوق محتوى Settings احتياطي ممنوع.
  return page == "version" || page == "shortcuts" ||
         page == "customize" || page == "vpn";
}
static bool IsInternalPage(const std::string& page) {
  return IsStage45Page(page) || IsStage6Page(page) || IsStage7Page(page) ||
         IsHostPage(page);
}
static std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir = "") {
  static thread_local std::vector<char> buf(1 << 20);
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("INTERNAL_PAGE_REJECTED_NO_DIR", page);
    return "<p>error</p>";
  }
  int n = (IsStage7Page(page) ? onyx_stage7_page
           : IsStage6Page(page) ? onyx_stage6_page
                                : onyx_stage45_page)(
      page.c_str(), dir.c_str(),
                            query.c_str(), buf.data(),
                            static_cast<int>(buf.size()));
  if (n == -2) Log("PAGE_TOO_LARGE", page);
  return n > 0 ? std::string(buf.data(), n) : std::string("<p>error</p>");
}
static std::string Stage45Action(const std::string& page,
                                 const std::string& query,
                                 const std::string& dir = "") {
  static thread_local char buf[4096];
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("STAGE45", "ACTION_REJECTED_NO_DIR page=" + page);
    return "ACTION_REJECTED_NO_DIR";
  }
  int n = (IsStage7Page(page) ? onyx_stage7_action
           : IsStage6Page(page) ? onyx_stage6_action
                                : onyx_stage45_action)(
      page.c_str(), dir.c_str(),
                              query.c_str(), buf, sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "ACTION_LOG_TOO_LARGE" : "ACTION_FAILED");
  Log("STAGE45", log);  // سجل Rust بلا أسرار أبدًا
  return log;
}

// C6-INT-HOST + C6-FIX-HOST: قناة جسم POST لأفعال
// الأسرار (إغلاق REV2-02/REVSEC-01 من الطرف للطرف):
// مرحلتا 4 و5، ومرحلتا 6 و7 بعد وصول
// handle_action_body عندهما (C6-FIX-S67). الجسم يُقرأ
// من الطلب ويُمرر بطوله الصريح عبر FFI إلى
// handle_action_body مع علم الخاصة من المضيف نفسه؛
// لا يُسجَّل الجسم ولا أي جزء منه أبدًا، وتُصفَّر نسخة
// المضيف بعد التنفيذ. لا fetch_spec بعد فعل سر.
static void WipeString(std::string* s) {
  if (s && !s->empty()) std::fill(s->begin(), s->end(), '\0');
}
static std::string InternalActionBody(const std::string& page,
                                     const std::string& body,
                                     const std::string& dir,
                                     bool private_window) {
  static thread_local char buf[4096];
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("STAGE45", "ACTION_REJECTED_NO_DIR page=" + page);
    return "ACTION_REJECTED_NO_DIR";
  }
  int n = (IsStage7Page(page) ? onyx_stage7_action_body
           : IsStage6Page(page) ? onyx_stage6_action_body
                                : onyx_stage45_action_body)(
      page.c_str(), dir.c_str(),
      reinterpret_cast<const unsigned char*>(body.data()),
      static_cast<int>(body.size()), private_window ? 1 : 0, buf,
      sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "ACTION_LOG_TOO_LARGE"
                                     : "ACTION_FAILED");
  Log(IsStage7Page(page) ? "STAGE7"
      : IsStage6Page(page) ? "STAGE6"
                           : "STAGE45",
      log);  // سجل Rust رموز فقط بلا أسرار
  return log;
}
// قراءة جسم POST تنقّل داخلي: عناصر bytes فقط، نوع
// urlencoded فقط، حد 256KiB (نفس حد FFI). أي خلل
// رفض مغلق برمز سبب عام بلا جسم ولا طول في السجل،
// وبلا سقوط لتنفيذ query الرابط بدلًا منه.
static constexpr size_t kInternalPostBodyMax = 256 * 1024;
static bool ReadInternalPostBody(CefRefPtr<CefRequest> request,
                                 std::string* out) {
  out->clear();
  // في OnBeforeResourceLoad تظهر Content-Type فعلًا
  // (مثبت باختبار C6-INT-HOST) فتُشترط urlencoded
  // صراحة؛ غيابها أو غيرها رفض مغلق.
  std::string ctype;
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  for (auto& h : headers) {
    std::string name = h.first.ToString();
    for (auto& c : name)
      if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
    if (name == "content-type") ctype = h.second.ToString();
  }
  if (ctype.empty())
    ctype = request->GetHeaderByName("Content-Type").ToString();
  const std::string want = "application/x-www-form-urlencoded";
  bool ctype_ok = ctype.size() >= want.size();
  for (size_t i = 0; ctype_ok && i < want.size() && i < ctype.size();
       ++i) {
    char c = ctype[i];
    if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
    ctype_ok = c == want[i];
  }
  if (!ctype_ok) {
    Log("INTERNAL_POST_REJECTED", "content-type");
    return false;
  }
  auto post = request->GetPostData();
  if (!post) {
    Log("INTERNAL_POST_REJECTED", "no-post-data");
    return false;
  }
  if (post->HasExcludedElements()) {
    Log("INTERNAL_POST_REJECTED", "excluded-elements");
    return false;
  }
  CefPostData::ElementVector elements;
  post->GetElements(elements);
  for (auto& el : elements) {
    if (!el || el->GetType() == PDE_TYPE_EMPTY) continue;
    if (el->GetType() != PDE_TYPE_BYTES) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "non-bytes-element");
      return false;
    }
    size_t count = el->GetBytesCount();
    if (count > kInternalPostBodyMax - out->size()) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "too-large");
      return false;
    }
    size_t old = out->size();
    out->resize(old + count);
    size_t read = count ? el->GetBytes(count, &(*out)[old]) : 0;
    if (read != count) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "short-read");
      return false;
    }
  }
  if (out->empty()) {
    Log("INTERNAL_POST_REJECTED", "empty");
    return false;
  }
  Log("INTERNAL_POST_ACCEPTED", "ctype=urlencoded");
  return true;
}
// مرحلة 7: مواصفة جلب من Rust (قد تحمل مفتاح المستخدم؛
// لا تُسجَّل أبدًا) واستقبال نتائج استخراج/جلب.
static std::string Stage7FetchSpec(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir) {
  static thread_local std::vector<char> buf(1 << 20);
  if (dir.empty()) {  // لا مسارات نسبية لمجلد العمل الحالي
    Log("FETCH_SPEC_REJECTED_NO_DIR", page);
    return std::string();
  }
  int n = onyx_stage7_fetch_spec(page.c_str(), dir.c_str(), query.c_str(),
                                 buf.data(), static_cast<int>(buf.size()));
  if (n == -2) Log("FETCH_SPEC_TOO_LARGE", page);
  return n > 0 ? std::string(buf.data(), n) : std::string();
}
static std::string Stage7Ingest(const std::string& kind,
                                const std::string& dir,
                                const std::string& meta,
                                const std::string& body) {
  static thread_local char buf[4096];
  if (dir.empty()) {
    Log("STAGE7", "INGEST_REJECTED_NO_DIR kind=" + kind);
    return "INGEST_REJECTED_NO_DIR";
  }
  int n = onyx_stage7_ingest(kind.c_str(), dir.c_str(), meta.c_str(),
                             body.data(), static_cast<int>(body.size()), buf,
                             sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "INGEST_LOG_TOO_LARGE" : "INGEST_FAILED");
  Log("STAGE7", log);  // سجل Rust أعداد فقط بلا أسرار
  return log;
}
static std::string UnescField7(const std::string& v) {
  std::string out;
  for (size_t i = 0; i < v.size(); ++i) {
    if (v[i] == '\\' && i + 1 < v.size()) {
      char c = v[++i];
      out += (c == 't' ? '\t' : c == 'n' ? '\n' : c == 'r' ? '\r' : c);
    } else {
      out += v[i];
    }
  }
  return out;
}
static std::map<uint32_t,
                std::pair<CefRefPtr<CefDownloadItemCallback>, std::string>>
    g_download_callbacks;
// تنزيل خطر معلّق بانتظار تأكيد صريح قبل الحفظ (S45-03).
struct PendingDownload {
  CefRefPtr<CefBeforeDownloadCallback> callback;
  std::string path;
  std::string dir;  // بروفايل/خاصة صاحبة التنزيل
};
static std::map<uint32_t, PendingDownload> g_pending_downloads;
// H2/H5: سجلات تنزيل محسوبة على تبويبها فعلًا؛ منع
// عدّ مزدوج عند تكرار تحديث نهائي أو بدء مكرر.
static std::set<uint32_t> g_counted_downloads;

// مزامنة قراراتنا إلى حالة محتوى Chromium حتى لا تغلب
// حالة محفوظة قديمة قرار block عندنا (S45-02/08).
static void SyncPermissionContentSettings(CefRefPtr<CefRequestContext> ctx,
                                          const std::string& dir) {
  if (!ctx) return;
  std::ifstream in(dir + "/permissions.txt");
  std::string line;
  int synced = 0;
  while (std::getline(in, line)) {
    std::vector<std::string> f;
    size_t start = 0;
    while (true) {
      size_t tab = line.find('\t', start);
      if (tab == std::string::npos) { f.push_back(line.substr(start)); break; }
      f.push_back(line.substr(start, tab - start));
      start = tab + 1;
    }
    if (f.size() != 3) continue;
    cef_content_setting_types_t type;
    if (f[1] == "camera") type = CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_CAMERA;
    else if (f[1] == "microphone") type = CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_MIC;
    else if (f[1] == "location") type = CEF_CONTENT_SETTING_TYPE_GEOLOCATION;
    else if (f[1] == "notifications") type = CEF_CONTENT_SETTING_TYPE_NOTIFICATIONS;
    else if (f[1] == "clipboard") type = CEF_CONTENT_SETTING_TYPE_CLIPBOARD_READ_WRITE;
    else if (f[1] == "midi") type = CEF_CONTENT_SETTING_TYPE_MIDI;
    else if (f[1] == "protected_media") type = CEF_CONTENT_SETTING_TYPE_PROTECTED_MEDIA_IDENTIFIER;
    else continue;
    // S6-09: «اسأل» يعيد الافتراضي ويمسح قرارًا سابقًا،
    // لا يتحول حظرًا صامتًا.
    ctx->SetContentSetting(
        f[0], f[0], type,
        f[2] == "allow" ? CEF_CONTENT_SETTING_VALUE_ALLOW
        : f[2] == "block" ? CEF_CONTENT_SETTING_VALUE_BLOCK
                          : CEF_CONTENT_SETTING_VALUE_DEFAULT);
    ++synced;
  }
  if (synced) Log("PERMISSION_SYNC", std::to_string(synced));
}

// حجب سكربتات موقع بإعداد محتوى Chromium نفسه (يشمل
// inline، لا الشبكي فقط كما Brave block scripts).
static void SyncScriptsContentSetting(CefRefPtr<CefRequestContext> ctx,
                                      const std::string& host,
                                      bool blocked) {
  if (!ctx || host.empty()) return;
  for (const char* scheme : {"https://", "http://"}) {
    std::string origin = scheme + host;
    ctx->SetContentSetting(
        origin, origin, CEF_CONTENT_SETTING_TYPE_JAVASCRIPT,
        blocked ? CEF_CONTENT_SETTING_VALUE_BLOCK
                : CEF_CONTENT_SETTING_VALUE_DEFAULT);
  }
}

// مسح كوكيز/كاش على سياق النافذة صاحبة الفعل فقط،
// و«كل الوقت» فقط (S45-02/05): مدى جزئي لا يمسحهما كليًا.
static void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx = nullptr) {
  // S6-02: بوابة تأكيد في المضيف نفسه قبل أي أثر جانبي،
  // لا اعتماد على رفض Rust وحده. ومدى غير صالح رفض (S6-05).
  auto act = params.find("action");
  auto confirm = params.find("confirm");
  if (act == params.end() || act->second != "clear" ||
      confirm == params.end() || confirm->second != "1") {
    Log("CLEAR_HOST_REJECTED_NO_CONFIRM", "");
    return;
  }
  auto range_it = params.find("range");
  std::string range = range_it == params.end() ? "" : range_it->second;
  if (range != "all" && range != "hour" && range != "day" &&
      range != "week") {
    Log("CLEAR_HOST_REJECTED_INVALID_RANGE", range);
    return;
  }
  if (range != "all") {
    Log("CLEAR_HOST_SKIPPED_PARTIAL_RANGE", range);
    return;
  }
  if (!ctx) ctx = CefRequestContext::GetGlobalContext();
  if (!ctx) return;
  if (params.count("cookies")) {
    if (auto mgr = ctx->GetCookieManager(nullptr))
      mgr->DeleteCookies("", "", nullptr);
    Log("CLEAR_COOKIES", ctx->IsGlobal() ? "profile-context" : "window-context");
  }
  if (params.count("cache")) {
    ctx->ClearHttpCache(nullptr);
    Log("CLEAR_CACHE", ctx->IsGlobal() ? "profile-context" : "window-context");
  }
}

// سجل تنزيل حي: صف عند البدء وتحديث بالمعرّف (S45-03).
// الصيغة v2: id \t started \t url \t name \t received \t total \t state
// TEAM12 PDF: إعداد Brave الثنائي (فتح/تنزيل) من
// Rust إلى تفضيل Chromium الفعلي قبل التنقل، مع
// قراءة راجعة مسجلة؛ الفشل معلن لا مخفي.
static void ApplyPdfPreference(CefRefPtr<CefRequestContext> ctx,
                               const std::string& dir,
                               const char* label) {
  if (!ctx) {
    Log("PDF_PREF", std::string(label) + " no-context=1");
    return;
  }
  bool download = onyx_pdf_open_behavior(dir.c_str()) == 1;
  CefRefPtr<CefValue> value = CefValue::Create();
  value->SetBool(download);
  CefString pref_error;
  bool ok = ctx->SetPreference("plugins.always_open_pdf_externally",
                               value, pref_error);
  CefRefPtr<CefValue> read_back =
      ctx->GetPreference("plugins.always_open_pdf_externally");
  Log("PDF_PREF",
      std::string(label) + " always_open_pdf_externally=" +
          (download ? "true" : "false") + " set_ok=" + (ok ? "1" : "0") +
          " read_back=" +
          (read_back && read_back->GetType() == VTYPE_BOOL
               ? (read_back->GetBool() ? "true" : "false")
               : "unreadable"));
}

static std::string CleanField(std::string v) {
  for (auto& c : v) if (c == '\t' || c == '\n') c = ' ';
  return v;
}
static void UpsertDownloadRecord(const std::string& dir, uint32_t id,
                                 const std::string& url,
                                 const std::string& name, int64_t received,
                                 int64_t total, const std::string& state) {
  std::string path = dir + "/downloads.txt";
  std::vector<std::string> lines;
  {
    std::ifstream in(path);
    std::string line;
    while (std::getline(in, line))
      if (!line.empty()) lines.push_back(line);
  }
  std::string row = std::to_string(id) + "\t" +
                    std::to_string(static_cast<long long>(std::time(nullptr))) +
                    "\t" + CleanField(url) + "\t" + CleanField(name) + "\t" +
                    std::to_string(received) + "\t" + std::to_string(total) +
                    "\t" + state;
  bool replaced = false;
  for (auto& line : lines) {
    size_t tab = line.find('\t');
    if (tab != std::string::npos &&
        line.substr(0, tab) == std::to_string(id) && id != 0) {
      // حافظ على started الأصلي. S6-08: إلغاء/انقطاع CEF قد
      // يبلغ باسم فارغ وبايتات صفرية؛ لا يمسح الاسم ولا
      // البايتات المسجلة، وtotal=-1 يبقي القديم.
      std::vector<std::string> old_f, new_f;
      for (auto* src : {&line, &row}) {
        auto& dst = src == &line ? old_f : new_f;
        size_t st = 0;
        while (true) {
          size_t t = src->find('\t', st);
          if (t == std::string::npos) { dst.push_back(src->substr(st)); break; }
          dst.push_back(src->substr(st, t - st));
          st = t + 1;
        }
      }
      if (old_f.size() >= 7 && new_f.size() >= 7) {
        new_f[1] = old_f[1];
        if (new_f[2].empty()) new_f[2] = old_f[2];
        if (new_f[3].empty()) new_f[3] = old_f[3];
        if ((state == "canceled" || state == "interrupted") &&
            std::strtoll(new_f[4].c_str(), nullptr, 10) <
                std::strtoll(old_f[4].c_str(), nullptr, 10))
          new_f[4] = old_f[4];
        if (total < 0) new_f[5] = old_f[5];
        row = new_f[0];
        for (size_t k = 1; k < new_f.size(); ++k) row += "\t" + new_f[k];
      }
      line = row;
      replaced = true;
      break;
    }
  }
  if (!replaced) lines.push_back(row);
  std::string content;
  for (auto& l : lines) content += l + "\n";
  WriteFile0600Atomic(path, content);  // روابط تنزيل قد تحمل رموزًا
}

// S6-08: معرّفات CEF تتكرر عبر التشغيلات والنوافذ، فلا
// تصلح مفتاح سجل. لكل تنزيل حي معرّف سجل فريد فوق أكبر
// معرّف في downloads.txt وأي معرّف مستعمل الآن؛ الصفحة
// والتحكم يتعاملان بمعرّف السجل وحده. استئناف بعد إعادة
// تشغيل يعيد استعمال صفّه نفسه بدل صف مكرر.
static std::map<std::pair<std::string, uint32_t>, uint32_t>
    g_download_record_ids;  // (مجلد البيانات، معرّف CEF) -> سجل
static std::vector<std::tuple<std::string, std::string, uint32_t, long long>>
    g_resume_reuse;  // مجلد، رابط، سجل، وقت الطلب
static uint32_t NextDownloadRecordId(const std::string& dir) {
  static uint32_t counter = 0;
  uint32_t top = counter;
  std::ifstream in(dir + "/downloads.txt");
  std::string line;
  while (std::getline(in, line)) {
    uint32_t v = static_cast<uint32_t>(
        std::strtoul(line.c_str(), nullptr, 10));
    if (v > top) top = v;
  }
  for (const auto& kv : g_download_callbacks)
    if (kv.first > top) top = kv.first;
  for (const auto& kv : g_pending_downloads)
    if (kv.first > top) top = kv.first;
  for (const auto& kv : g_download_record_ids)
    if (kv.second > top) top = kv.second;
  counter = top + 1;
  return counter;
}
static uint32_t RecordIdForDownload(const std::string& dir, uint32_t cef_id,
                                    const std::string& url) {
  auto key = std::make_pair(dir, cef_id);
  if (auto it = g_download_record_ids.find(key);
      it != g_download_record_ids.end())
    return it->second;
  uint32_t record = 0;
  long long now = static_cast<long long>(std::time(nullptr));
  for (size_t i = 0; i < g_resume_reuse.size(); ++i) {
    const auto& r = g_resume_reuse[i];
    if (now - std::get<3>(r) > 30) continue;  // طلب قديم لا يخطف تنزيلًا
    if (std::get<0>(r) == dir && std::get<1>(r) == url) {
      record = std::get<2>(r);
      g_resume_reuse.erase(g_resume_reuse.begin() + i);
      break;
    }
  }
  if (record == 0) record = NextDownloadRecordId(dir);
  g_download_record_ids[key] = record;
  return record;
}
static void ForgetDownloadMapping(const std::string& dir, uint32_t record) {
  for (auto it = g_download_record_ids.begin();
       it != g_download_record_ids.end();) {
    if (it->first.first == dir && it->second == record)
      it = g_download_record_ids.erase(it);
    else
      ++it;
  }
}

static std::string DataUrl(const std::string& html) {
  return "data:text/html;charset=utf-8," + UrlEncode(html);
}
// S7-01: صفحة مشغل Playlist من data: لا تجلب وسائط http
// أصلًا (أثبتته المراجعة: لا طلب يصل الخادم). المشغل يُكتب
// ملفًا محليًا في مجلد البيانات (بروفايل/خاصة) فيُحمَّل من
// أصل file: مميز فتُجلب وسائط http/https فعلًا ويتقدم
// التشغيل (مثبت باختبار media-state وطلبات الخادم)؛ عنوان
// التبويب يبقى onyx://playlist بلا query. الملف بصلاحيات
// 0600 منذ الإنشاء، باسم فريد لكل كتابة حتى لا تتصادم
// نوافذ/تبويبات، وتُمحى كلها عند إغلاق النافذة.
static std::map<std::string, std::vector<std::string>> g_player_files;
static std::string InternalLoadUrl(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir,
                                   const std::string& html) {
  if (page == "playlist" && query.find("play=") != std::string::npos) {
    static int counter = 0;
    std::string path = dir + "/playlist-player-" +
                       std::to_string(static_cast<long long>(getpid())) +
                       "-" + std::to_string(++counter) + ".html";
    int fd = open(path.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
    if (fd < 0) {
      Log("PLAYLIST_PLAYER_FILE_FAILED", "open");
      return DataUrl(html);
    }
    fchmod(fd, 0600);
    const char* data = html.data();
    size_t left = html.size();
    bool ok = true;
    while (left > 0) {
      long long n = write(fd, data, left);
      if (n <= 0) { ok = false; break; }
      data += n;
      left -= static_cast<size_t>(n);
    }
    close(fd);
    if (!ok) {
      Log("PLAYLIST_PLAYER_FILE_FAILED", "write");
      std::error_code ec;
      std::filesystem::remove(path, ec);
      return DataUrl(html);
    }
    // لا نمحي ملف تبويب آخر قد يعيد التحميل؛ الكل يُمحى
    // عند إغلاق النافذة صاحبة المجلد.
    g_player_files[dir].push_back(path);
    return "file://" + path;
  }
  return DataUrl(html);
}
static bool IsPlayerFileUrl(const std::string& url) {
  return url.rfind("file://", 0) == 0 &&
         url.find("/playlist-player-") != std::string::npos;
}
static void RemovePlayerFile(const std::string& dir) {
  auto it = g_player_files.find(dir);
  if (it == g_player_files.end()) return;
  std::error_code ec;
  for (const auto& path : it->second) std::filesystem::remove(path, ec);
  g_player_files.erase(it);
}
static std::string HtmlEscape(const std::string& s) {
  std::string out;
  for (char c : s) {
    switch (c) {
      case '&': out += "&amp;"; break;
      case '<': out += "&lt;"; break;
      case '>': out += "&gt;"; break;
      case '"': out += "&quot;"; break;
      default: out += c;
    }
  }
  return out;
}

// تفسير العنوان من omnibox.rs المختبر عبر FFI (R-01/R-05).
static std::string ResolveInput(const std::string& raw) {
  char buf[4096];
  int n = onyx_resolve_input(raw.c_str(), g_profile.search_engine.c_str(),
                             buf, sizeof(buf));
  if (n > 0) return std::string(buf, n);
  return "onyx://newtab";
}

static const char* kPageCss =
    "body{background:#0a0a0a;color:#fff;font-family:sans-serif;margin:0}"
    "a{color:#fff}h1{font-size:28px}.muted{color:#a8a8a8}";


// TEAM17: أسطح NTP/الإعدادات في ui_surfaces.h (نطاق الأسطح).
#include "ui_surfaces.h"

// صفحتا onyx://version وonyx://shortcuts (Brave: brave://version
// وbrave://settings/shortcuts) بقيم حقيقية من هذا البناء.
static std::string HostPageHtml(const std::string& page) {
  bool ar = g_profile.Ar();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>" + page + "</title><style>" +
      kPageCss +
      ".wrap{max-width:760px;margin:48px auto;padding:0 24px}"
      "table{border-collapse:collapse;width:100%}"
      "td{padding:10px 8px;border-bottom:1px solid #262626;font-size:14px}"
      "td.k{color:#a8a8a8;width:42%}"
      "kbd{background:#1f1f1f;border:1px solid #333;border-radius:6px;"
      "padding:2px 8px;font-family:monospace;font-size:12.5px}"
      "</style></head><body><div class=wrap>";
  if (page == "version") {
    h += "<h1>" + L("حول ONYX RUST", "About ONYX RUST") + "</h1><table>";
    auto row = [&](const std::string& k, const std::string& v) {
      h += "<tr><td class=k>" + k + "</td><td>" + HtmlEscape(v) + "</td></tr>";
    };
    row(L("المتصفح", "Browser"), "ONYX RUST (core, Linux/CEF proof build)");
    row("CEF", std::to_string(cef_version_info(0)) + "." +
                   std::to_string(cef_version_info(1)) + "." +
                   std::to_string(cef_version_info(2)));
    row("Chromium", std::to_string(cef_version_info(4)) + "." +
                        std::to_string(cef_version_info(5)) + "." +
                        std::to_string(cef_version_info(6)) + "." +
                        std::to_string(cef_version_info(7)));
    row(L("اللغة", "Language"), g_profile.lang);
    row(L("محرك البحث", "Search engine"), g_profile.search_engine);
    h += "</table><p class=muted>" +
         L("بناء محلي للإثبات؛ لا تثبيت ولا نشر بعد، والشكل المؤقت ليس النهائي.",
           "Local proof build; not installed or published, interim look is not final.") +
         "</p>";
  } else if (page == "customize") {
    h += "<h1>" + L("تخصيص", "Customize") + "</h1><p>" +
         L("تخصيص الواجهة من الإعدادات: الثيم واللغة وشريط الإشارات. لا صفحة تخصيص منفصلة بعد، وهذا معلن لا محتوى إعدادات متنكر.",
           "Interface customization lives in Settings: theme, language and the bookmarks bar. No separate customize page yet; this is declared, not disguised Settings content.") +
         "</p><p><a href=\"onyx://settings\">" +
         L("فتح الإعدادات", "Open Settings") + "</a></p>";
  } else if (page == "vpn") {
    h += "<h1>" + L("VPN — ملغى", "VPN — cancelled") + "</h1><p>" +
         L("VPN ملغى بقرار صريح في هذا المتصفح؛ لا خدمة VPN ولا وعد بها هنا.",
           "VPN is cancelled by explicit decision in this browser; no VPN service or promise here.") +
         "</p>";
  } else {
    h += "<h1>" + L("اختصارات لوحة المفاتيح", "Keyboard shortcuts") + "</h1><table>";
    const struct { const char* keys; const char* ar; const char* en; } kRows[] = {
        {"Ctrl+T", "تبويب جديد", "New tab"},
        {"Ctrl+Shift+T", "إعادة فتح آخر تبويب مغلق", "Reopen last closed tab"},
        {"Ctrl+W", "إغلاق التبويب", "Close tab"},
        {"Ctrl+Shift+W", "إغلاق النافذة", "Close window"},
        {"Ctrl+N / Ctrl+Shift+N", "نافذة جديدة / خاصة", "New window / private"},
        {"Ctrl+Tab / Ctrl+Shift+Tab", "التبويب التالي / السابق", "Next / previous tab"},
        {"Ctrl+PageDown / PageUp", "التبويب التالي / السابق", "Next / previous tab"},
        {"Ctrl+Shift+PageDown / PageUp", "نقل التبويب", "Move tab"},
        {"Ctrl+1…8 / Ctrl+9", "تبويب برقمه / الأخير", "Tab by number / last"},
        {"Ctrl+L", "شريط العنوان", "Address bar"},
        {"Ctrl+R", "إعادة تحميل", "Reload"},
        {"Ctrl+F", "بحث في الصفحة", "Find in page"},
        {"Ctrl+D", "إضافة إشارة", "Bookmark this tab"},
        {"Ctrl+H", "السجل", "History"},
        {"Ctrl+J", "التنزيلات", "Downloads"},
        {"Ctrl+Shift+O", "الإشارات", "Bookmarks"},
        {"Ctrl+Shift+B", "شريط الإشارات دائمًا", "Always show bookmarks bar"},
        {"Ctrl+P", "طباعة", "Print"},
        {"Ctrl+S", "حفظ الصفحة HTML", "Save page as HTML"},
        {"Ctrl+U", "مصدر الصفحة", "View page source"},
        {"Ctrl+Shift+I", "أدوات المطور", "Developer tools"},
        {"Ctrl++ / Ctrl+- / Ctrl+0", "تكبير / تصغير / ضبط", "Zoom in / out / reset"},
    };
    for (auto& r : kRows)
      h += "<tr><td><kbd>" + std::string(r.keys) + "</kbd></td><td>" +
           L(r.ar, r.en) + "</td></tr>";
    h += "</table>";
  }
  h += "</div></body></html>";
  return h;
}

static std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar) {
  if (page == "Settings") return SettingsHtml();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (g_profile.Ar() ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>" + page +
                  "</title><style>" + kPageCss +
                  ".wrap{max-width:760px;margin:48px auto;padding:0 24px}"
                  ".row{padding:12px 0;border-bottom:1px solid #262626}"
                  "</style></head><body><div class=wrap>";
  if (page == "History") {
    h += "<h1>" + L("السجل", "History") + "</h1>";
    if (history.empty()) h += "<p class=muted>" + L("لا سجل بعد.", "No history yet.") + "</p>";
    for (const auto& u : history)
      h += "<div class=row><a href=\"" + HtmlEscape(u) + "\">" + HtmlEscape(u) + "</a></div>";
  } else if (page == "Bookmarks") {
    h += "<h1>" + L("الإشارات", "Bookmarks") + "</h1>";
    for (auto& sc : g_profile.shortcuts)
      h += "<div class=row><a href=\"" + HtmlEscape(sc.second) + "\">" +
           HtmlEscape(sc.first) + "</a></div>";
  } else if (page == "Downloads") {
    h += "<h1>" + L("التنزيلات", "Downloads") + "</h1>";
    std::ifstream in(g_profile_dir + "/downloads.txt");
    std::string line;
    bool any = false;
    while (std::getline(in, line)) {
      any = true;
      h += "<div class=row>" + HtmlEscape(line) + "</div>";
    }
    if (!any)
      h += "<p class=muted>" + L("لا تنزيلات بعد.", "No downloads yet.") + "</p>";
  }
  (void)bookmarks_bar;
  h += "</div></body></html>";
  return h;
}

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
  // HARD-02: العرض المفضل حد أقصى أيضًا وإلا تمددت
  // حاوية العنوان فوق 1080 مع الفواصل المرنة (مجس
  // closure-probes: 1238px عند 1920). صفر = بلا حد.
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
static void ApplyOnyxTheme(CefRefPtr<CefWindow> window);

class ShieldsPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  ShieldsPopup(std::string site, int blocked, onyx::SiteShields site_settings,
               std::function<void(int)> on_action)
      : site_(std::move(site)), blocked_(blocked), settings_(site_settings),
        on_action_(std::move(on_action)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    // مرساة الصورة: يسارًا في RTL (x=12) ومرآتها
    // يمينًا في LTR، تحت الكروم مباشرة (y=87).
    int x = g_profile.Ar() ? 12 : g_opt.width - 392;
    // تحت كروم الويب المقاس 137، وارتفاع محبوس بالنافذة.
    return CefRect(x, layout::kChromeUiHeight + 6, 380,
                   std::min(569, std::max(200, g_opt.height - layout::kChromeUiHeight - 16)));
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("درع الحماية");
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
      window->SetThemeColor(id, color::kShieldsBg);
    }
    window->SetThemeColor(CEF_ColorButtonBackgroundPressed,
                          color::kShieldsSep);
    window->SetThemeColor(CEF_ColorAppMenuRowBackgroundHovered,
                          color::kShieldsSep);
    // خلفية النافذة لون الحد: حشو 1px حول الصفوف
    // يرسم إطار اللوحة الدافئ كما حد الصورة.
    window->SetBackgroundColor(color::kShieldsBorder);
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 1;
    settings.inside_border_vertical_spacing = 1;
    settings.between_child_spacing = 0;
    window->SetToBoxLayout(settings);
    Build();
    window->Show();
    window->SetBackgroundColor(color::kShieldsBorder);
  }
  // قوائم اختيار موسعة داخل اللوحة (Brave advanced controls:
  // قيم منسدلة لا تدوير أعمى). أكواد الفعل للمضيف:
  // 1 تبديل Shields، 5 تجميلية، 6 إعادة ضبط، 7 حجب سكربتات،
  // 20+v إعلانات، 30+v كوكيز، 40+v HTTPS.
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
          new SizedPanelDelegate(378, 1, color::kShieldsSep));
      line->SetBackgroundColor(color::kShieldsSep);
      window_->AddChildView(line);
    };
    auto add = [&](const std::string& text, cef_color_t fg, int id,
                   bool enabled, int height, double font,
                   icon::Kind ic = icon::kShield, bool with_icon = false,
                   int icon_size = 20) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      btn->SetBackgroundColor(color::kShieldsBg);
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
                ? color::kWhite
                : fg;
        auto img = icon::Make(ic, icon_size, icon_fg);
        btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
        btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
        btn->SetImage(CEF_BUTTON_STATE_DISABLED, img);
      }
      window_->AddChildView(btn);
      return btn;
    };
    // ارتفاعات الصفوف من فواصل الصورة (ناقص فاصل
    // 1px تحت كل صف عدا الذيل): موقع 36، عداد 50،
    // شرح 28، مفتاح 50، متقدم 31، متقدمة 44×5،
    // بصمة 38، إعادة ضبط 42، حد CNAME ‏26، ذيل 48.
    add(site_.substr(0, 38), color::kAccent, 0, false, 35, 16,
        icon::kShield, true, 24);
    separator();
    add(std::to_string(blocked_), color::kAccent, 0, false, 49, 38);
    separator();
    add(t("إعلان ومتعقب محجوب على هذا الموقع",
          "Ads & trackers blocked on this site"),
        color::kCreamMuted, 0, false, 27, 13);
    separator();
    auto toggle = add(t("درع الحماية لهذا الموقع", "Protection shield for this site"),
                      color::kShieldsText, 1, true, 49, 15,
                      settings_.enabled ? icon::kToggleOn : icon::kToggleOff,
                      true, 36);
    toggle->SetAccessibleName(
        t("درع الحماية لهذا الموقع: ", "Protection shield for this site: ") +
        (settings_.enabled ? t("مفعّلة", "On") : t("موقوفة", "Off")));
    separator();
    add(t("الإعدادات المتقدمة", "Advanced settings"), color::kCreamMuted, 0,
        false, 30, 13);
    separator();
    auto choice_row = [&](int row, const std::string& label,
                          const char* values[3], int current, int code_base) {
      add(label + ":  " + values[current] +
              (expanded_ == row ? "  ⌄" : "  ›"),
          color::kShieldsText, row, true, 43, 14);
      separator();
      if (expanded_ == row) {
        for (int v = 0; v < 3; ++v) {
          add(std::string(v == current ? "● " : "○ ") + values[v],
              v == current ? color::kAccent : color::kCreamMuted,
              code_base + v, true, 32, 13);
          separator();
        }
      }
    };
    const char* ads[] = {"Aggressive", "Standard", "Allow"};
    choice_row(2, t("حجب الإعلانات/المتعقبات", "Trackers & ads blocking"),
               ads, settings_.ads, 20);
    const char* cookies[] = {"Cross-site blocked", "Blocked", "Allow"};
    choice_row(3, t("حجب الكوكيز", "Block cookies"), cookies,
               settings_.cookies, 30);
    const char* https[] = {"Strict", "Standard", "Disabled"};
    choice_row(4, t("ترقية الاتصالات إلى HTTPS", "Upgrade connections to HTTPS"),
               https, settings_.https, 40);
    add(t("الفلاتر التجميلية:  ", "Cosmetic filters:  ") +
            (settings_.cosmetic != 0 ? t("مفعلة", "On") : t("موقوفة", "Off")),
        color::kShieldsText, 5, true, 43, 14,
        settings_.cosmetic != 0 ? icon::kToggleOn : icon::kToggleOff, true,
        36);
    separator();
    add(t("حجب السكربتات:  ", "Block scripts:  ") +
            (settings_.scripts_blocked ? t("مفعّل", "On") : t("موقوف", "Off")),
        color::kShieldsText, 7, true, 43, 14,
        settings_.scripts_blocked ? icon::kToggleOn : icon::kToggleOff,
        true, 36);
    separator();
    add(t("حماية البصمة:  ", "Fingerprinting:  ") +
            (settings_.fingerprint == 0 ? t("سماح", "Allow")
             : settings_.fingerprint == 1 ? t("صارمة", "Strict")
                                          : t("قياسية", "Standard")),
        color::kShieldsText, 0, false, 37, 14);
    separator();
    add(t("إعادة ضبط إعدادات الموقع", "Reset site settings"),
        color::kShieldsText, 6, true, 41, 14);
    separator();
    // حد صريح بلا ادعاء: فك تمويه CNAME حي بانتظار
    // محدود (TEAM9)؛ أول طلب طرف ثالث مموّه قد يمر.
    add(t("حد حالي: فك تمويه CNAME حي بانتظار محدود",
          "Current limit: live CNAME uncloaking, bounded wait"),
        color::kCreamMuted, 0, false, 25, 12);
    separator();
    // ذيل فارغ أسفل اللوحة كما الصورة (46 + حدا
    // النافذة 1px فوق/تحت = ذيل 48 في قياس الصورة).
    auto tail = CefPanel::CreatePanel(
        new SizedPanelDelegate(378, 46, color::kShieldsBg));
    tail->SetBackgroundColor(color::kShieldsBg);
    window_->AddChildView(tail);
    // 569 كما الصورة؛ توسيع اختيار يضيف 3 صفوف
    // (32+فاصل)×3 أسفل صفها بلا قصّ بقية اللوحة.
    int height = 569 + (expanded_ ? 99 : 0);
    window_->SetSize(CefSize(380, height));
    window_->Layout();
    window_->SetBackgroundColor(color::kShieldsBorder);
    Log("TEAM18_SHIELDS",
        "x=" + std::to_string(g_profile.Ar() ? 12 : g_opt.width - 392) +
            " y=87 width=380 height=" + std::to_string(height) +
            " site=" + site_ + " blocked=" + std::to_string(blocked_) +
            " enabled=" + std::to_string(settings_.enabled ? 1 : 0) +
            " rows=14 seps=13 toggle=34x13 identity=ONYX-RUST");
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 2 || id == 3 || id == 4) {
      expanded_ = expanded_ == id ? 0 : id;
      Build();
      return;
    }
    if (id != 0 && on_action_) on_action_(id);
  }
  void Close() { if (window_) window_->Close(); }

 private:
  std::string site_;
  int blocked_;
  onyx::SiteShields settings_;
  std::function<void(int)> on_action_;
  CefRefPtr<CefWindow> window_;
  int expanded_ = 0;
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
    window->SetBackgroundColor(color::kSurface);
    window->SetThemeColor(CEF_ColorSysSurface, color::kSurface);
    window->SetThemeColor(CEF_ColorButtonBackground, color::kSurface);
    window->SetThemeColor(CEF_ColorTextfieldBackground, color::kBg);
    window->SetThemeColor(CEF_ColorTextfieldForeground, color::kWhite);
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
      btn->SetBackgroundColor(color::kSurface);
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
    add(t("اسم المجموعة ولونها", "Group name and color"), color::kMuted, 0,
        26);
    name_field_ = CefTextfield::CreateTextfield(this);
    name_field_->SetText(name_);
    name_field_->SetPlaceholderText(t("اسم المجموعة", "Group name"));
    name_field_->SetAccessibleName(t("اسم المجموعة", "Group name"));
    name_field_->SetBackgroundColor(color::kBg);
    name_field_->SetSize(CefSize(320, 40));
    name_field_->SetFontList("sans-serif, 14px");
    window->AddChildView(name_field_);
    // صف ألوان: رقاقة ملونة لكل فهرس لوحة.
    auto row = CefPanel::CreatePanel(new SizedPanelDelegate(320, 40, color::kSurface));
    row->SetBackgroundColor(color::kSurface);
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
    auto save = add(t("حفظ", "Save"), color::kBlack, 1);
    save->SetBackgroundColor(color::kAccent);
    save->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    add(collapsed_ ? t("توسيع المجموعة", "Expand group")
                   : t("طي المجموعة", "Collapse group"),
        color::kWhite, 3);
    add(t("إخراج التبويبات من المجموعة", "Ungroup tabs"), color::kMuted, 4);
    add(t("إغلاق المجموعة", "Close group"), color::kMuted, 5);
    add(t("إلغاء", "Cancel"), color::kMuted, 2);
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
      case 2: if (window_) window_->Close(); break;
      default: break;
    }
  }
  void Finish(const std::string& action) {
    std::string name = name_field_ ? name_field_->GetText().ToString() : name_;
    if (on_action_) on_action_(action, name, color_);
    if (window_) window_->Close();
  }
  void Close() { if (window_) window_->Close(); }

 private:
  std::string name_;
  int color_;
  bool collapsed_;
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
    int h = 150 + static_cast<int>(perms_.size()) * 40 + 120;
    return CefRect(x, layout::kChromeUiHeight + 6, 360,
                   std::min(h, std::max(200, g_opt.height - layout::kChromeUiHeight - 16)));
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    bool ar = g_profile.Ar();
    auto t = [&](const char* a, const char* e) { return std::string(ar ? a : e); };
    window->SetTitle(t("معلومات الموقع", "Site information"));
    window->SetBackgroundColor(color::kSurface);
    window->SetThemeColor(CEF_ColorSysSurface, color::kSurface);
    window->SetThemeColor(CEF_ColorButtonBackground, color::kSurface);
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
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(color::kWhite);  // TEAM10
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
    add(origin_.substr(0, 42), color::kWhite, 0, false,
        secure_ ? icon::kLock : icon::kGlobe, true);
    add(secure_ ? t("الاتصال آمن (HTTPS)", "Connection is secure (HTTPS)")
                : t("الاتصال غير آمن", "Connection is not secure"),
        secure_ ? color::kWhite : color::kMuted, 0, false);
    add(t("محجوب بدرع الحماية على هذا الموقع: ", "Blocked by protection shield here: ") +
            std::to_string(blocked_),
        color::kMuted, 0, false, icon::kShield, true);
    add(t("أذونات الموقع (اضغط للتبديل)", "Site permissions (tap to change)"),
        color::kMuted, 0, false);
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
      add(label + ":  " + decision + "  ›", color::kWhite,
          100 + static_cast<int>(i), true);
    }
    add(t("مسح كوكيز هذا الموقع", "Clear this site's cookies"),
        color::kWhite, 1, true);
    add(t("كل أذونات المواقع", "All site permissions"), color::kMuted, 2,
        true);
    add(t("إغلاق", "Close"), color::kMuted, 3, true);
    window->Show();
    Log("SITE_INFO_SHOWN", origin_);
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id >= 100 && id < 100 + static_cast<int>(perms_.size())) {
      if (on_action_) on_action_("perm:" + perms_[id - 100].first);
      if (window_) window_->Close();
      return;
    }
    if (id == 1 && on_action_) on_action_("clear-cookies");
    if (id == 2 && on_action_) on_action_("all-permissions");
    if (id != 0 && window_) window_->Close();
  }
  void Close() { if (window_) window_->Close(); }

 private:
  std::string origin_;
  bool secure_;
  int blocked_;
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
    window->SetBackgroundColor(color::kSurface);
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 16;
    settings.inside_border_vertical_spacing = 12;
    settings.between_child_spacing = 8;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, int id, bool enabled) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(color::kWhite);  // TEAM10
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(408, 36));
      btn->SetMaximumSize(CefSize(408, 36));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
    };
    bool ar = g_profile.Ar();
    char names[512];
    int nn = onyx_permission_names(static_cast<int>(bits_), names, sizeof(names));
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
    if (id == 0) return;
    if (id == 1 || id == 2) {
      const std::pair<uint32_t, const char*> kPerms[] = {
          {1u << 2, "camera"},       {1u << 4, "clipboard"},
          {1u << 8, "location"},     {1u << 12, "microphone"},
          {1u << 13, "midi"},        {1u << 15, "notifications"},
          {1u << 18, "protected_media"}};
      for (auto& [bit, key] : kPerms) {
        if (bits_ & bit) {
          Stage45Action("permissions",
                        "action=set&origin=" + UrlEncode(origin_) +
                            "&perm=" + key +
                            "&decision=" + (id == 1 ? "allow" : "block"),
                        dir_);
        }
      }
    }
    // TEAM9: تسجيل عمر المنح في سطح الأذونات
    // (حفظ = للأبد خيار 3، مرة = إغلاق صفحة خيار 0).
    if (id == 1 || id == 4) {
      const std::pair<uint32_t, const char*> kPerms[] = {
          {1u << 2, "camera"},       {1u << 4, "clipboard"},
          {1u << 8, "location"},     {1u << 12, "microphone"},
          {1u << 13, "midi"},        {1u << 15, "notifications"},
          {1u << 18, "protected_media"}};
      for (auto& [bit, key] : kPerms)
        if (bits_ & bit)
          HostSurfaceEvent("permission-grant",
                           origin_ + "\t" + key + "\t" +
                               (id == 1 ? "3" : "0"));
    }
    answered_ = true;
    if (callback_)
      callback_->Continue(id == 1 || id == 4
                              ? CEF_PERMISSION_RESULT_ACCEPT
                              : CEF_PERMISSION_RESULT_DENY);
    Log("PERMISSION_PROMPT_ANSWER", std::to_string(id));
    if (window_) window_->Close();
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    // إغلاق بلا جواب = رفض، لا callback معلق (S45-08).
    if (!answered_ && callback_) {
      callback_->Continue(CEF_PERMISSION_RESULT_DENY);
      Log("PERMISSION_PROMPT_CLOSED_DENY", origin_);
    }
    callback_ = nullptr;
  }

 private:
  std::string origin_;
  uint32_t bits_;
  bool answered_ = false;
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
    if (!is_sign_) return CefRect(g_opt.width / 2 - 220, 110, 440, 380);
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
    window->SetBackgroundColor(color::kSurface);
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
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(color::kWhite);
      btn->SetEnabled(enabled);
      int btn_width = is_sign_ ? 488 : 408;
      btn->SetMinimumSize(CefSize(btn_width, height));
      btn->SetMaximumSize(CefSize(btn_width, height));
      btn->SetFontList("sans-serif, " + std::to_string(font_px) + "px");
      window->AddChildView(btn);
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
    if (on_decision_) on_decision_(decision, password);
    std::fill(password.begin(), password.end(), '\0');
    if (window_) window_->Close();
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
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
  IMPLEMENT_REFCOUNTING(WalletPopup);
};

class ShellWindow;

// مرشح كوكيز CEF الحقيقي: تجريد ترويسة Cookie وحده لا يمنع
// مخزن الكوكيز من إرسالها (أثبته خادم الاختبار)، فالمنع هنا.
class ShieldsCookieFilter : public CefCookieAccessFilter {
 public:
  bool CanSendCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request,
                     const CefCookie&) override {
    Log("COOKIE_BLOCKED_SEND", SafeUrlForLog(request->GetURL().ToString()));
    return false;
  }
  bool CanSaveCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request, CefRefPtr<CefResponse>,
                     const CefCookie&) override {
    Log("COOKIE_BLOCKED_SAVE", SafeUrlForLog(request->GetURL().ToString()));
    return false;
  }
 private:
  IMPLEMENT_REFCOUNTING(ShieldsCookieFilter);
};

// حجب سكربتات Shields للإطار الرئيسي: حقن meta CSP في
// أول جسم HTML قبل أي سكربت (ترويسة الاستجابة لا تُعدَّل
// في CEF، وإعداد المحتوى وحده لم يمنع inline تشغيلًا).
class CspMetaFilter : public CefResponseFilter {
 public:
  bool InitFilter() override { return true; }
  FilterStatus Filter(void* data_in, size_t data_in_size,
                      size_t& data_in_read, void* data_out,
                      size_t data_out_size,
                      size_t& data_out_written) override {
    if (!injected_) {
      pending_ = "<meta http-equiv=\"Content-Security-Policy\" "
                 "content=\"script-src 'none'\">";
      injected_ = true;
    }
    data_in_read = 0;
    data_out_written = 0;
    if (!pending_.empty()) {
      size_t n = std::min(pending_.size(), data_out_size);
      std::memcpy(data_out, pending_.data(), n);
      pending_.erase(0, n);
      data_out_written = n;
      return RESPONSE_FILTER_NEED_MORE_DATA;
    }
    if (data_in && data_in_size > 0) {
      size_t n = std::min(data_in_size, data_out_size);
      std::memcpy(data_out, data_in, n);
      data_in_read = n;
      data_out_written = n;
      return n < data_in_size ? RESPONSE_FILTER_NEED_MORE_DATA
                              : RESPONSE_FILTER_DONE;
    }
    return RESPONSE_FILTER_DONE;
  }

 private:
  bool injected_ = false;
  std::string pending_;
  IMPLEMENT_REFCOUNTING(CspMetaFilter);
};

// TEAM14-INTEGRATION: استجابة PDF بقرار Rust 2
// (مخطط محظور) أو -1 (مدخل فاسد) لا تصل العارض
// ولا التنزيل: مرشح استجابة يخطئ فورًا فيُلغى
// التحميل فشلًا مغلقًا عند حد المحتوى نفسه.
class PdfBlockFilter : public CefResponseFilter {
 public:
  bool InitFilter() override { return true; }
  FilterStatus Filter(void*, size_t, size_t& data_in_read, void*,
                      size_t, size_t& data_out_written) override {
    data_in_read = 0;
    data_out_written = 0;
    return RESPONSE_FILTER_ERROR;
  }

 private:
  IMPLEMENT_REFCOUNTING(PdfBlockFilter);
};

// TEAM15-HOST/TEAM16: حارس عامل مشترك
// (websocket وfetch/XHR). لا يصل
// العامل المشترك autoAttach جلسة الصفحة (مقاس
// TEAM14: getTargets يراه attached=false ومصافحته
// تصل الخادم)، ولا سياق إطار له لحارس العارض،
// ومصافحة ws لا تصل OnBeforeResourceLoad (مقاس
// TEAM13). الآلية الحقيقية الباقية: سكربت العامل
// نفسه يمر بمرشح استجابة المضيف (RT_SHARED_WORKER)
// فيُسبق بحارس يلفّ WebSocket قبل أي كود عامل،
// بلا تغيير رابط العامل أو اسمه أو مشاركته (لا
// blob wrapper يكسر الهوية/المشاركة). قرار الحجب
// من Rust نفسه عبر BroadcastChannel نفس الأصل
// لحارس عارض الصفحة المنشئة برمز لا يعرفه كود
// الموقع (انظر EnsureWsDecideToken؛ طلبات العامل
// كلها تتجاوز معالجي موارد CEF مقاسًا فلا قناة
// شبكية للمضيف). لا مستمع/مهلة فشل مغلق معلن:
// المحجوب والشرعي معًا لا يفتحان بلا قرار.
// حدود: سكربت وحدة (module) وارداته تُقيَّم قبل
// جسمه فحارسه بعدها؛ عامل متداخل داخل مشترك بلا
// حارس منفصل؛ اللفّ قابل للكشف من كود العامل
// كحارسي الصفحة/المخصص؛ أرقام أسطر السكربت تنزاح
// بسطر الحارس. التوجيهات ('use strict') تُحفظ:
// يُمسح prologue التوجيهات في أول الجسم ويُدخل
// الحارس بعده لا قبله، بسقف مسح معلن.
class SharedWorkerGuardFilter : public CefResponseFilter {
 public:
  explicit SharedWorkerGuardFilter(std::string prelude)
      : prelude_(std::move(prelude)) {}
  bool InitFilter() override { return true; }
  FilterStatus Filter(void* data_in, size_t data_in_size,
                      size_t& data_in_read, void* data_out,
                      size_t data_out_size,
                      size_t& data_out_written) override {
    data_in_read = 0;
    data_out_written = 0;
    if (!decided_) {
      // اجمع أول الجسم حتى يحسم مسح التوجيهات موضع
      // الإدخال أو ينتهي الجسم/يبلغ السقف.
      if (data_in && data_in_size > 0) {
        size_t take = std::min(data_in_size, kScanCap - head_.size());
        head_.append(static_cast<const char*>(data_in), take);
        data_in_read = take;
      }
      bool eof = !data_in || data_in_size == 0;
      size_t insert_at = 0;
      if (!eof && head_.size() < kScanCap &&
          !ScanPrologue(head_, &insert_at, true))
        return RESPONSE_FILTER_NEED_MORE_DATA;
      ScanPrologue(head_, &insert_at, false);
      // ترميز UTF-16/32 بعلامة BOM: سبق ASCII يفسد
      // الجسم، فلا حارس وسجل عيب صريح بدل كسر عامل.
      if (head_.size() >= 2 &&
          ((static_cast<unsigned char>(head_[0]) == 0xFF &&
            static_cast<unsigned char>(head_[1]) == 0xFE) ||
           (static_cast<unsigned char>(head_[0]) == 0xFE &&
            static_cast<unsigned char>(head_[1]) == 0xFF))) {
        Log("SHARED_WORKER_GUARD_SKIPPED",
            "defect-shared-worker-utf16-script-unguarded");
        pending_ = head_;
      } else {
        pending_ = head_.substr(0, insert_at) + prelude_ +
                   head_.substr(insert_at);
        Log("SHARED_WORKER_GUARD_INSTALLED",
            "prologue_bytes=" + std::to_string(insert_at));
      }
      head_.clear();
      decided_ = true;
      if (eof && pending_.empty()) return RESPONSE_FILTER_DONE;
    }
    if (!pending_.empty()) {
      size_t n = std::min(pending_.size(), data_out_size);
      std::memcpy(data_out, pending_.data(), n);
      pending_.erase(0, n);
      data_out_written = n;
      return RESPONSE_FILTER_NEED_MORE_DATA;
    }
    if (data_in && data_in_size > 0) {
      size_t n = std::min(data_in_size, data_out_size);
      std::memcpy(data_out, data_in, n);
      data_in_read = n;
      data_out_written = n;
      return n < data_in_size ? RESPONSE_FILTER_NEED_MORE_DATA
                              : RESPONSE_FILTER_DONE;
    }
    return RESPONSE_FILTER_DONE;
  }

 private:
  static constexpr size_t kScanCap = 256 * 1024;
  // موضع إدخال الحارس بعد directive prologue
  // (BOM/فراغ/تعليقات ثم سلاسل حرفية بفواصلها).
  // need_more=true تعني أن الجسم الجزئي قد يمتد
  // بتوجيه آخر فلا تحسم بعد؛ false حسم نهائي.
  static bool ScanPrologue(const std::string& s, size_t* insert_at,
                           bool partial) {
    size_t i = 0;
    auto skip_ws_comments = [&]() -> bool {
      while (i < s.size()) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        if (c == ' ' || c == '\t' || c == '\n' || c == '\r' ||
            c == '\v' || c == '\f' ||
            (c == 0xEF && i + 2 < s.size() &&
             static_cast<unsigned char>(s[i + 1]) == 0xBB &&
             static_cast<unsigned char>(s[i + 2]) == 0xBF)) {
          i += (c == 0xEF ? 3 : 1);
          continue;
        }
        if (c == '/' && i + 1 < s.size() && s[i + 1] == '/') {
          size_t nl = s.find('\n', i);
          if (nl == std::string::npos) { i = s.size(); return false; }
          i = nl + 1;
          continue;
        }
        if (c == '/' && i + 1 < s.size() && s[i + 1] == '*') {
          size_t end = s.find("*/", i + 2);
          if (end == std::string::npos) { i = s.size(); return false; }
          i = end + 2;
          continue;
        }
        break;
      }
      return i < s.size();
    };
    size_t after_last_directive = 0;
    while (true) {
      if (!skip_ws_comments()) {
        *insert_at = after_last_directive;
        return !partial;
      }
      char quote = s[i];
      if (quote != '\'' && quote != '"') {
        *insert_at = after_last_directive;
        return true;
      }
      size_t j = i + 1;
      bool closed = false;
      while (j < s.size()) {
        if (s[j] == '\\') { j += 2; continue; }
        if (s[j] == quote) { closed = true; ++j; break; }
        if (s[j] == '\n' || s[j] == '\r') break;
        ++j;
      }
      if (!closed) {
        // سلسلة غير مغلقة في الجزئي: قد تكون توجيهًا
        // لم يكتمل وصوله، فلا تحسم؛ في النهائي ليست
        // توجيهًا صالحًا فالحارس قبلها.
        *insert_at = after_last_directive;
        return !partial;
      }
      // بعد السلسلة: فاصلة منقوطة أو سطر جديد (ASI)
      // أو نهاية؛ غير ذلك تعبير لا توجيه.
      size_t k = j;
      while (k < s.size() && (s[k] == ' ' || s[k] == '\t')) ++k;
      if (k < s.size() && s[k] == ';') {
        after_last_directive = k + 1;
        i = k + 1;
        continue;
      }
      if (k >= s.size() || s[k] == '\n' || s[k] == '\r' ||
          (s[k] == '/' && k + 1 < s.size() &&
           (s[k + 1] == '/' || s[k + 1] == '*'))) {
        after_last_directive = j;
        i = j;
        if (k >= s.size() && partial) {
          *insert_at = after_last_directive;
          return false;
        }
        continue;
      }
      *insert_at = after_last_directive;
      return true;
    }
  }
  std::string prelude_;
  std::string head_;
  std::string pending_;
  bool decided_ = false;
  IMPLEMENT_REFCOUNTING(SharedWorkerGuardFilter);
};

// عميل محرك واحد لكل نافذة: اعتراض وحجب، عناوين، اختصارات صفحة.

// TEAM10-ADBLOCK-HOST: خدمة مورد $redirect البديل محليًا
// بدل إلغاء الطلب. القرار والجسم والنوع من Rust عبر
// onyx_shields_decide_full؛ هنا تخزين مؤقت بمعرّف
// الطلب بين OnBeforeResourceLoad وGetResourceHandler
// فقط، بسقف صريح حتى لا تتراكم طلبات أُلغيت قبل الخدمة.
struct PendingRedirect {
  std::string mime;
  std::string body;
};
static std::mutex g_pending_redirect_mutex;
static std::map<uint64_t, PendingRedirect> g_pending_redirects;
static void StorePendingRedirect(uint64_t id, PendingRedirect pending) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  if (g_pending_redirects.size() >= 256) g_pending_redirects.clear();
  g_pending_redirects[id] = std::move(pending);
}
static bool TakePendingRedirect(uint64_t id, PendingRedirect* out) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  auto it = g_pending_redirects.find(id);
  if (it == g_pending_redirects.end()) return false;
  *out = std::move(it->second);
  g_pending_redirects.erase(it);
  return true;
}
class RedirectResourceHandler : public CefResourceHandler {
 public:
  RedirectResourceHandler(std::string mime, std::string body)
      : mime_(std::move(mime)), body_(std::move(body)) {}
  bool Open(CefRefPtr<CefRequest>, bool& handle_request,
            CefRefPtr<CefCallback>) override {
    handle_request = true;
    return true;
  }
  void GetResponseHeaders(CefRefPtr<CefResponse> response,
                          int64_t& response_length,
                          CefString& redirect_url) override {
    response->SetStatus(200);
    response->SetStatusText("OK");
    response->SetMimeType(mime_);
    response->SetHeaderByName("Cache-Control", "no-store", true);
    response_length = static_cast<int64_t>(body_.size());
    redirect_url.clear();
  }
  bool Skip(int64_t bytes_to_skip, int64_t& bytes_skipped,
            CefRefPtr<CefResourceSkipCallback>) override {
    int64_t remaining = static_cast<int64_t>(body_.size() - offset_);
    bytes_skipped = std::min(bytes_to_skip, remaining);
    offset_ += static_cast<size_t>(bytes_skipped);
    return true;
  }
  bool Read(void* data_out, int bytes_to_read, int& bytes_read,
            CefRefPtr<CefResourceReadCallback>) override {
    if (offset_ >= body_.size()) {
      bytes_read = 0;
      return false;
    }
    size_t n = std::min(static_cast<size_t>(bytes_to_read),
                        body_.size() - offset_);
    std::memcpy(data_out, body_.data() + offset_, n);
    offset_ += n;
    bytes_read = static_cast<int>(n);
    return true;
  }
  void Cancel() override {}

 private:
  std::string mime_;
  std::string body_;
  size_t offset_ = 0;
  IMPLEMENT_REFCOUNTING(RedirectResourceHandler);
};

class ShellClient : public CefClient,
                    public CefLifeSpanHandler,
                    public CefLoadHandler,
                    public CefDisplayHandler,
                    public CefRequestHandler,
                    public CefResourceRequestHandler,
                    public CefKeyboardHandler,
                    public CefPermissionHandler,
                    public CefContextMenuHandler,
                    public CefDownloadHandler,
                    public CefFindHandler,
                    public CefPrintHandler {
 public:
  explicit ShellClient(ShellWindow* shell) : shell_(shell) {}
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefPermissionHandler> GetPermissionHandler() override {
    return this;
  }
  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override {
    return this;
  }
  // TEAM14-INTEGRATION: عدّاد بحث الشريط وحوار طباعة
  // النظام بمعالجين حقيقيين (كانا غائبين: بحث بلا
  // عدّاد وطباعة نظام بلا إلغاء مسجل).
  CefRefPtr<CefFindHandler> GetFindHandler() override { return this; }
  CefRefPtr<CefPrintHandler> GetPrintHandler() override {
#ifdef _WIN32
    // CefPrintHandler عقد Linux فقط؛ إرجاعه على Windows
    // كان يحوّل الطباعة لمسار GTK/CUPS الغائب. nullptr
    // يترك حوار/مهمة طباعة Windows الأصلية في CEF تعمل.
    return nullptr;
#else
    return this;
#endif
  }
  void OnFindResult(CefRefPtr<CefBrowser> browser, int identifier,
                    int count, const CefRect& selection_rect,
                    int active_ordinal, bool final_update) override;
  void OnPrintStart(CefRefPtr<CefBrowser> browser) override;
  void OnPrintSettings(CefRefPtr<CefBrowser> browser,
                       CefRefPtr<CefPrintSettings> settings,
                       bool get_defaults) override;
  bool OnPrintDialog(CefRefPtr<CefBrowser> browser, bool has_selection,
                     CefRefPtr<CefPrintDialogCallback> callback) override;
  bool OnPrintJob(CefRefPtr<CefBrowser> browser,
                  const CefString& document_name,
                  const CefString& pdf_file_path,
                  CefRefPtr<CefPrintJobCallback> callback) override;
  void OnPrintReset(CefRefPtr<CefBrowser> browser) override;
  CefSize GetPdfPaperSize(CefRefPtr<CefBrowser> browser,
                          int device_units_per_inch) override;
  void OnBeforeContextMenu(CefRefPtr<CefBrowser> browser,
                           CefRefPtr<CefFrame> frame,
                           CefRefPtr<CefContextMenuParams> params,
                           CefRefPtr<CefMenuModel> model) override;
  bool OnContextMenuCommand(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame,
                            CefRefPtr<CefContextMenuParams> params,
                            int command_id,
                            cef_event_flags_t event_flags) override;
  // TEAM13: عرض مخصص داكن لقائمة السياق بدل قائمة
  // Alloy البيضاء؛ النموذج نفسه بلا حذف أي أمر.
  bool RunContextMenu(CefRefPtr<CefBrowser> browser,
                      CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefContextMenuParams> params,
                      CefRefPtr<CefMenuModel> model,
                      CefRefPtr<CefRunContextMenuCallback> callback) override;
  bool OnShowPermissionPrompt(
      CefRefPtr<CefBrowser>, uint64_t, const CefString& requesting_origin,
      uint32_t requested_permissions,
      CefRefPtr<CefPermissionPromptCallback> callback) override;
  bool OnRequestMediaAccessPermission(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      const CefString& requesting_origin, uint32_t requested_permissions,
      CefRefPtr<CefMediaAccessCallback> callback) override;
  bool OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
                     const CefString& target_url, const CefString&,
                     CefLifeSpanHandler::WindowOpenDisposition, bool, const CefPopupFeatures&,
                     CefWindowInfo&, CefRefPtr<CefClient>&,
                     CefBrowserSettings&,
                     CefRefPtr<CefDictionaryValue>& extra_info,
                     bool*) override;
  bool OnBeforeDownload(CefRefPtr<CefBrowser>,
                        CefRefPtr<CefDownloadItem> item,
                        const CefString& suggested_name,
                        CefRefPtr<CefBeforeDownloadCallback> callback) override;
  void OnDownloadUpdated(CefRefPtr<CefBrowser>,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback> callback) override;
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
      bool, bool, const CefString&, bool&) override {
    return this;
  }
  CefRefPtr<CefCookieAccessFilter> GetCookieAccessFilter(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request) override {
    // HARD-05: جلب favicon بلا كوكيز النافذة إطلاقًا.
    if (request->GetResourceType() == RT_FAVICON)
      return new ShieldsCookieFilter();
    std::string url = request->GetURL().ToString();
    if (url.rfind("http", 0) != 0) return nullptr;
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : (frame ? frame->GetURL().ToString() : url);
    if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
    onyx::SiteShields site = g_profile.ForHost(onyx::HostOf(fp));
    if (site.enabled &&
        onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1)
      return new ShieldsCookieFilter();
    return nullptr;
  }
  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;
  CefRefPtr<CefResourceHandler> GetResourceHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request) override {
    PendingRedirect pending;
    if (!request || !TakePendingRedirect(request->GetIdentifier(), &pending))
      return nullptr;
    return new RedirectResourceHandler(pending.mime, pending.body);
  }
  CefRefPtr<CefResponseFilter> GetResourceResponseFilter(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) override;
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override;
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override;
  // HARD-01: بلا DoClose يرجع الافتراضي false فيُترك
  // إغلاق متصفح التبويب معلّقًا حتى هدم النافذة العليا،
  // فتبقى عملية العرض وذاكرتها بعد التعليق/إغلاق التبويب
  // (مقاس: BROWSER_CLOSED عند تدمير النافذة لا التعليق).
  bool DoClose(CefRefPtr<CefBrowser> browser) override;
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override;
  void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                 int status) override;
  // SUSP-01: حالة تحميل الإطار الرئيسي تحرس قبول قياس
  // صوت/نموذج (لا قياس قبل اكتمال تحميل الصفحة).
  void OnLoadingStateChange(CefRefPtr<CefBrowser> browser, bool is_loading,
                            bool, bool) override;
  void OnLoadError(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                   ErrorCode, const CefString&,
                   const CefString& failed_url) override;
  void OnAddressChange(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                       const CefString& url) override;
  void OnTitleChange(CefRefPtr<CefBrowser> browser,
                     const CefString& title) override;
  void OnFaviconURLChange(CefRefPtr<CefBrowser> browser,
                          const std::vector<CefString>& icon_urls) override;
  bool OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                        cef_log_severity_t level,
                        const CefString& message,
                        const CefString& source, int line) override;
  bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent& event,
                     CefEventHandle, bool* is_keyboard_shortcut) override;
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser,
                                CefRefPtr<CefFrame> frame,
                                CefProcessId source_process,
                                CefRefPtr<CefProcessMessage> message) override;

  // TEAM13-ADBLOCK: اعتراض Fetch لمستندات object/embed
  // (تعريفهما بعد ShellWindow).
  void EnableObjectFetch(CefRefPtr<CefBrowser> browser);
  void DisableObjectFetch(CefRefPtr<CefBrowser> browser);
  // REGRESSION (REDSR-01): طلبات Fetch معلّقة لهذا
  // المتصفح (تنقّل رئيسي لم يُتعرَّف بعد أو object
  // بانتظار مالكه)؛ التعليق ممنوع ما دام واحد منها
  // معلّقًا فلا يُدمَّر تبويب وPOSTه لم يصل الخادم.
  int ObjectFetchPending(int browser_id);
  // TEAM14: طلب إطار رئيسي/favicon من OnBeforeResourceLoad
  // (خيط IO) يُرحَّل لخيط UI فيحلّ تعليق Fetch الأول بلا
  // مهلة مالك؛ الخريطة محروسة بقفل لأن النداء من IO.
  void NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                            const std::string& url);

 private:
  ShellWindow* shell_;
  std::map<int, std::pair<CefRefPtr<CefRegistration>,
                          CefRefPtr<CefDevToolsMessageObserver>>>
      object_fetch_;
  std::mutex object_fetch_mutex_;
  IMPLEMENT_REFCOUNTING(ShellClient);
};

// TABSTATE: حالة تبويب معلَّق/مستعاد كما يحفظها
// Chromium/Brave في discard/session restore: سجل تنقل
// التبويب نفسه (روابط/عناوين/موضع حالي) وموضع تمرير كل
// إدخال، لا حالة JS ولا محتوى نماذج. CEF يعرض قراءة
// الإدخالات (GetNavigationEntries) ولا يعرض كتابتها في
// متصفح جديد، فالمرآة عند المضيف والرجوع/التقدم خارج
// شريحة المتصفح الحية بإعادة إنشاء العرض (كاستئناف).
// حدود معلنة: 50 إدخالًا محفوظًا للتبويب، رابط 8192
// بايت، عنوان 512 بايت، 64KiB مسلسلة للتبويب في
// الجلسة، وانتهاء تفاصيل السجل/التمرير بعد 30 يومًا من
// الحفظ (التبويب نفسه يبقى). خاصة: ذاكرة فقط أبدًا.
struct NavEntryState {
  std::string url;
  std::string title;
  double scroll_x = 0.0;
  double scroll_y = 0.0;
  bool post = false;  // إدخال POST: لا جسم محفوظ ولا GET صامت
};
struct TabNavState {
  std::vector<NavEntryState> entries;
  int index = -1;       // الإدخال الحالي
  int base = 0;         // أول إدخال يقابل سجل المتصفح الحي
  int slice_len = 0;    // طول شريحة المتصفح الحي في entries
  long long saved_at = 0;  // unix عند آخر حفظ جلسة
};
static constexpr size_t kNavMaxEntries = 50;
static constexpr size_t kNavMaxUrlBytes = 8192;
static constexpr size_t kNavMaxTitleBytes = 512;
static constexpr size_t kNavMaxSerializedBytes = 64 * 1024;
static constexpr long long kNavExpirySeconds = 30LL * 24 * 3600;
static double ClampScroll(double v) {
  if (!std::isfinite(v) || v < 0) return 0.0;
  return std::min(v, 10000000.0);
}
static std::string TruncateUtf8(std::string v, size_t max_bytes) {
  if (v.size() <= max_bytes) return v;
  v.resize(max_bytes);
  while (!v.empty() &&
         (static_cast<unsigned char>(v.back()) & 0xC0) == 0x80)
    v.pop_back();
  if (!v.empty() && static_cast<unsigned char>(v.back()) >= 0xC0)
    v.pop_back();
  return v;
}
// رابط إدخال قابل للحفظ: http/https فقط، بلا userinfo
// (اعتماد مضمّن لا يُحفظ أبدًا) وبلا تجاوز حد الحجم.
static std::string NavStorableUrl(const std::string& url) {
  if (url.rfind("http://", 0) != 0 && url.rfind("https://", 0) != 0)
    return "";
  if (url.size() > kNavMaxUrlBytes) return "";
  return StripUserinfo(url);  // TABR-01
}

// TEAM15-HOST: جاهزية مكوّن عارض PDF بإشارة المكوّن
// نفسه لا بمؤقّت (كان 9 ثوانٍ من انتهاء التحميل في
// TEAM14-INTEGRATION): جلسة DevTools لإطار العارض
// (chrome-extension) تُستطلع حتى يعلن شريط أدواته
// عدد صفحات المستند الكلي (#numPages>0)، وهو ما لا
// يظهر إلا بعد تحميل المستند في المكوّن. الطباعة
// قبل الإشارة تُؤجَّل بعيب مسجل لا تُطبع هيكلًا،
// وغياب الإشارة حتى استنفاد التأجيلات فشل مغلق.
static std::string PdfUrlBase(const std::string& url) {
  return url.substr(0, url.find('#'));
}

struct Tab {
  CefRefPtr<CefBrowserView> view;
  CefRefPtr<CefLabelButton> button;
  CefRefPtr<CefLabelButton> close_button;
  std::string url = "onyx://newtab";
  std::string title = "New Tab";
  int browser_id = 0;
  double zoom = 0.0;
  bool pinned = false;
  bool suspended = false;
  bool muted = false;
  int group_id = 0;  // 0 = بلا مجموعة
  std::string group_name;
  int group_color = -1;  // فهرس لوحة مختار، -1 = حتمي من المعرّف
  bool favicon_fallback_tried = false;
  double last_active_s = 0.0;  // steady-clock seconds
  // favicon حقيقي من الصفحة (OnFaviconURLChange) مخزن في
  // مجلد بيانات النافذة؛ بلاطة الحرف بديل عند غيابه فقط.
  std::string favicon_url;
  std::string favicon_origin;
  CefRefPtr<CefImage> favicon_image;
  std::string favicon_data;  // VIS2FR-01: data URI لكروم HTML
  // حالة تعليق مقاسة من العارض (S6-06): صوت مشغّل/نموذج
  // غير محفوظ، مع وقت القياس حتى لا يُبنى قرار على قديم.
  bool audible = false;
  bool has_unsaved_form = false;
  double state_measured_s = -1e9;
  // SUSP-01: قياس الحالة لا يُقبل إلا لصفحة التبويب
  // الحالية بعد اكتمال تحميلها؛ measured_href يربط
  // القياس بصفحته ويُبطل عند أي تنقّل/تحميل جديد.
  bool is_loading = false;
  // TEAM14-INTEGRATION: قرار PDF بنوع المحتوى لهذا
  // التبويب (أكواد onyx_pdf_decide_response؛ -99 بلا
  // قرار) ورابطه ووقت انتهاء تحميله لبوابة الطباعة.
  // علم DRM: لا مصدر إشارة DRM لمستند PDF عند هذا
  // المضيف بعد (لا Widevine بلا ترخيص)، فيبقى false
  // وبوابة الفعل تغلق المخطط/الفاسد الآن وDRM عند
  // وصول إشارته — حد معلن في TEAM14-INTEGRATION.
  int pdf_decision = -99;
  std::string pdf_url;
  double pdf_load_end_s = -1e9;
  // TEAM15-HOST: إشارة جاهزية المكوّن نفسه (عدد
  // صفحات معلن من شريط أدوات العارض عبر DevTools)،
  // تُصفَّر مع كل قرار/تنقّل جديد فلا تلتصق بمستند
  // تالٍ. pdf_load_end_s للقياس/السجل فقط لا للقرار.
  bool pdf_viewer_ready = false;
  int pdf_viewer_pages = 0;
  bool pdf_drm_unlicensed = false;
  std::string measured_href;
  // H2: طلبات قياس حالة بلا رد (عارض معلّق/ميت لا يرد
  // أصلًا)؛ تُصفَّر عند أول قياس فعلي. بلا تتبعها كان
  // تبويب لم يُقَس قط لا يُعلَّق أبدًا حابسًا ذاكرته.
  int state_requests = 0;
  double first_state_request_s = -1e9;
  double last_state_request_s = -1e9;
  // TEAM11: سجل رفض التعليق لحماية صوت/نموذج مرة واحدة
  // لكل قياس (المؤقّت كل ثانية؛ بلا هذا إغراق سجل).
  double protected_log_for_measured_s = -1e9;
  // H2/H5: تنزيلات جارية بدأت من هذا التبويب؛ تدمير
  // متصفحه للتعليق يقطعها (CEF يربط التنزيل بمتصفحه)
  // فلا تعليق حتى حالة نهائية/انقطاع لكل تنزيل.
  int active_downloads = 0;
  // H4: خنق لقطات سجل التنقل (عنوان+عنوان صفحة+انتهاء
  // تحميل = ثلاث لقطات لكل تنقّل واحد).
  double last_nav_capture_s = -1e9;
  bool nav_capture_pending = false;
  // S7-01: نقرات تشغيل Playlist الموثوقة لهذا التبويب
  // (خنق حتى لا تنقلب النقرة إيقافًا، وسقف محاولات).
  int player_clicks = 0;
  double last_player_click_s = -1e9;
  // TABSTATE: مرآة سجل تنقل التبويب + تمرير معلّق
  // الاستعادة بعد استئناف/إعادة تشغيل/رجوع مضيف.
  TabNavState nav;
  unsigned long long nav_capture_gen = 0;
  bool current_post = false;
  // TABR-04: لقطة سجل مطلوبة لم تصل بعد؛ قرار تعليق/
  // نسخ/إغلاق لا يُبنى على current_post/مرآة بائتة.
  unsigned long long nav_snapshot_pending_gen = 0;
  double nav_snapshot_requested_s = -1e9;
  // الحالي غير قابل للحفظ (data/داخلي/طويل): علم POST
  // مجهول فلا تعليق حتى لقطة صالحة لصفحة جديدة.
  bool nav_current_unknown = false;
  // TABR-03: قياس إطارات فرعية (عبر الأصل أيضًا) برسائل
  // عملية لكل إطار؛ أعلامها تُجمع بnonce الطلب نفسه،
  // وإطار لم يرد يبقي القياس ناقصًا فلا تعليق.
  unsigned long long state_nonce = 0;
  int subframe_pending = 0;
  bool subframe_audible = false;
  bool subframe_unsaved = false;
  double duplicate_wait_until_s = 0;  // TABR-04 حد انتظار لقطة النسخ
  double scroll_x = 0.0;
  double scroll_y = 0.0;
  bool has_pending_scroll = false;
  double pending_scroll_x = 0.0;
  double pending_scroll_y = 0.0;
  std::string pending_scroll_url;
};
struct InitialTab {
  std::string url;
  std::string title;
  bool pinned = false;
  bool suspended = false;
  int group_id = 0;
  std::string group_name;
  bool muted = false;
  int group_color = -1;
  TabNavState nav;  // TABSTATE: من جلسة مستعادة
};
static double NowS() {
  return std::chrono::duration<double>(
             std::chrono::steady_clock::now().time_since_epoch())
      .count();
}
static std::string SessionPath() {
  if (!g_opt.session_file.empty()) return g_opt.session_file;
  return g_profile_dir + "/session.txt";
}
static std::string UnescField(std::string v) {
  std::string out;
  for (size_t i = 0; i < v.size(); ++i) {
    if (v[i] == '\\' && i + 1 < v.size()) {
      char c = v[++i];
      out += (c == 't' ? '\t' : c == 'n' ? '\n' : c);
    } else out += v[i];
  }
  return out;
}
static int g_initial_active = 0;
static std::string EscField(std::string v) {
  std::string out;
  for (char c : v) {
    if (c == '\\') out += "\\\\";
    else if (c == '\t') out += "\\t";
    else if (c == '\n') out += "\\n";
    else out += c;
  }
  return out;
}

enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnVerticalToggle, kBtnSidebarToggle,
  kBtnStar, kBtnWallet, kBtnLeo, kBtnTabSearch, kBtnSiteInfo,
  kBtnVerticalCollapse,
  // TEAM17: إضافات/بروفايل (التلات زراير الجانبية مع
  // زر اللوحة)، درع داخل حبة العنوان، إضافة للجانبي.
  kBtnExtensions, kBtnProfile, kBtnShieldsIn, kBtnSidebarAdd,
  kBtnSidebarGlass = 49,      // زجاج سكة خامل (فواصل/مسافة)
  kBtnSidebarBase = 50,       // + فهرس عنصر الشريط الجانبي
  kBtnSuggestionBase = 70,    // + فهرس اقتراح (حتى 8)
  kBtnFindPrev = 80, kBtnFindNext, kBtnFindClose,
  kBtnTabBase = 100, kBtnTabCloseBase = 1000, kBtnGroupBase = 2000,
  // TEAM16-RECORDING: شريط الإشارات نطاقه الخاص فوق
  // مجموعات التبويبات؛ الفحص في OnButtonPressed
  // بحدود صريحة وترتيب من الأعلى للأدنى فلا يبتلع
  // فحص المجموعات (id>=2000) نقرة إشارة (5000+).
  kBtnBookmarkBase = 5000, kBtnBookmarkMax = 12,
};
enum MenuId {
  kMenuNewTab = 1, kMenuPrivate, kMenuBookmarks, kMenuHistory,
  kMenuDownloads, kMenuSettings, kMenuFind, kMenuExit,
  kMenuPasswords = 20, kMenuPermissions, kMenuClearData, kMenuExtensions, kMenuWallet,
  kMenuReliability = 30, kMenuImport, kMenuUpdate, kMenuAccessibility,
  kMenuPrint, kMenuSavePdf, kMenuSuspendInactive,
  kMenuReader = 40, kMenuTranslatePage, kMenuNews, kMenuPlaylistAdd,
  kMenuPlaylist, kMenuLeoContext, kMenuLeo, kMenuSync, kMenuTorVpnRewards,
  kMenuNewsDiscover,
  kMenuNewWindow = 50, kMenuZoomIn, kMenuZoomOut, kMenuZoomReset,
  kMenuAbout, kMenuVerticalTabs, kMenuSidebar, kMenuReopenClosed,
  kMenuBookmarksBarAlways = 60, kMenuDevTools, kMenuViewSource,
  kMenuSavePage, kMenuVersion, kMenuShortcuts, kMenuCloseWindow,
  kMenuHostSurfaces, kMenuPdfPreview,
  kMenuRecentlyClosedBase = 3000,  // + فهرس في المغلقة حديثًا
  // قائمة سياق التبويب (ترتيب Brave/Chromium)
  kTabMenuNewRight = 100, kTabMenuReload, kTabMenuDuplicate,
  kTabMenuPin, kTabMenuMute, kTabMenuGroupNew, kTabMenuUngroup,
  kTabMenuMoveBack, kTabMenuMoveForward, kTabMenuClose,
  kTabMenuCloseOthers, kTabMenuCloseRight, kTabMenuBookmarkAll,
  kTabMenuCloseDuplicates, kTabMenuGroupEdit, kTabMenuGroupCollapse,
  kTabMenuGroupClose,
  kTabMenuGroupJoinBase = 200,  // + group_id
  kTabMenuActivateBase = 1000,  // + فهرس تبويب في قائمة البحث
  kTabMenuMoveToBase = 2000,    // + موضع هدف (بديل سحب بالماوس)
};
enum AcceleratorId {
  kAccelNewTab = 1, kAccelCloseTab, kAccelOmnibox, kAccelReload,
  kAccelFind, kAccelZoomIn, kAccelZoomOut, kAccelZoomReset, kAccelReopen, kAccelPrint,
};

class PdfCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_DONE", std::string(ok ? "ok=1 " : "ok=0 ") + path.ToString());
  }
 private:
  IMPLEMENT_REFCOUNTING(PdfCallback);
};

// TEAM10: ثيم ONYX الداكن بهوية ذهبية (بندا 32/33).
// نمط CEF الموثق: SetThemeColor قبل الإظهار ثم
// ThemeChanged، وإعادة التطبيق في OnThemeColorsChanged
// لأن تغير ثيم النظام يعيد الألوان القياسية الفاتحة
// (كانت الأزرار/القائمة ترسم بيضاء رغم الضبط وحده).
static void ApplyOnyxTheme(CefRefPtr<CefWindow> window) {
  // هوية أسود/أبيض عبر ألوان ثيم النافذة (SetBackgroundColor وحده
  // لا يغلب ثيم Views الفاتح الافتراضي، كما أظهرت أول لقطة).
  const struct { int id; cef_color_t c; } kTheme[] = {
      {CEF_ColorSysSurface, color::kBg},
      {CEF_ColorSysBase, color::kBg},
      {CEF_ColorSysHeader, color::kStrip},
      {CEF_ColorSysHeaderInactive, color::kStrip},
      {CEF_ColorFrameActive, color::kStrip},
      {CEF_ColorFrameInactive, color::kStrip},
      // TEAM18: خلفية أزرار CEF من الثيم لا من
      // SetBackgroundColor (مقاس باللقطة: كل زر رسم
      // #0a0a0a رغم ضبطه)؛ لون التولبار فيندمج
      // النشط/أزرار التولبار كما الصورة.
      // TEAM20 mix: لون أزرار وسيط kButtonBg (انظر تعريفه).
      {CEF_ColorButtonBackground, color::kButtonBg},
      {CEF_ColorButtonBackgroundTonal, color::kButtonBg},
      {CEF_ColorButtonBackgroundProminent, color::kButtonBg},
      {CEF_ColorMenuButtonBackground, color::kButtonBg},
      {CEF_ColorTabBackgroundHighlighted, color::kToolbar},
      {CEF_ColorButtonBackgroundPressed, color::kChromeHover},
      {CEF_ColorMenuBackground, color::kSurface},
      {CEF_ColorTabForeground, color::kCreamMuted},
      {CEF_ColorTabForegroundSelected, color::kCream},
      {CEF_ColorSysOnSurface, color::kWhite},
      {CEF_ColorSysOnHeaderPrimary, color::kWhite},
      {CEF_ColorBubbleBackground, color::kSurface},
      {CEF_ColorDialogBackground, color::kSurface},
      // TEAM10 بند 33: قائمة CEF الأصلية بيضاء في Alloy/Linux
      // رغم الثيم (لقطة)؛ نصها داكن مقروء، وبقية الكروم داكن. كل
      // معرفات القائمة/الزر/التبويب صراحة لا بعضها.
      {CEF_ColorMenuBorder, color::kBorder},
      {CEF_ColorMenuItemForeground, color::kBlack},
      {CEF_ColorMenuItemForegroundSecondary, color::kMuted},
      {CEF_ColorMenuItemForegroundDisabled, color::kDisabled},
      {CEF_ColorMenuItemForegroundHighlighted, color::kBlack},
      {CEF_ColorMenuItemForegroundSelected, color::kBlack},
      {CEF_ColorMenuItemBackgroundHighlighted, color::kSurfaceHover},
      {CEF_ColorMenuItemBackgroundSelected, color::kSurfaceHover},
      {CEF_ColorMenuSeparator, color::kBorder},
      {CEF_ColorMenuIcon, color::kBlack},
      {CEF_ColorMenuDropmarker, color::kBlack},
      {CEF_ColorMenuButtonBackgroundSelected, color::kSurfaceHover},
      {CEF_ColorButtonForeground, color::kWhite},
      {CEF_ColorButtonForegroundTonal, color::kWhite},
      {CEF_ColorButtonBorder, color::kStrip},  // TEAM19: بلا إطارات رمادية
      {CEF_ColorTabBorderSelected, color::kToolbar},
      {CEF_ColorTabContentSeparator, CefColorSetARGB(255, 0x6b, 0x55, 0x2c)},
      {CEF_ColorAppMenuRowBackgroundHovered, color::kSurfaceHover},
      // TEAM10: THEME_PROBE أثبت أن PrimaryBackground بقي
      // فاتحًا (fff6f5f4) وهو خلفية الأزرار/القائمة
      // البيضاء؛ كل حاويات السطح داكنة صراحة.
      {CEF_ColorPrimaryBackground, color::kButtonBg},
      {CEF_ColorPrimaryForeground, color::kCream},
      {CEF_ColorSysSurfaceVariant, color::kSurface},
      {CEF_ColorSysSurface1, color::kSurface},
      {CEF_ColorSysSurface2, color::kSurface},
      {CEF_ColorSysSurface3, color::kSurfaceHover},
      {CEF_ColorSysSurface4, color::kSurfaceHover},
      {CEF_ColorSysSurface5, color::kSurfaceHover},
      {CEF_ColorSysSurfaceContainerLowest, color::kBlack},
      {CEF_ColorSysSurfaceContainerLow, color::kBg},
      {CEF_ColorSysSurfaceContainer, color::kSurface},
      {CEF_ColorSysSurfaceContainerHigh, color::kSurfaceHover},
      {CEF_ColorSysSurfaceContainerHighest, color::kSurfaceHover},
      {CEF_ColorSysBaseContainer, color::kSurface},
      {CEF_ColorSysBaseContainerElevated, color::kSurfaceHover},
      {CEF_ColorSysHeaderContainer, color::kStrip},
      {CEF_ColorSysHeaderContainerInactive, color::kStrip},
      {CEF_ColorSysPrimary, color::kAccent},
      {CEF_ColorSysOnPrimary, color::kBlack},
      {CEF_ColorSysPrimaryContainer, color::kSurfaceHover},
      {CEF_ColorSysOnPrimaryContainer, color::kWhite},
      {CEF_ColorSysSecondaryContainer, color::kSurface},
      {CEF_ColorSysOnSecondaryContainer, color::kWhite},
      {CEF_ColorSysOnSurfaceVariant, color::kMuted},
      {CEF_ColorSysOnSurfaceSecondary, color::kMuted},
      {CEF_ColorSysOnSurfacePrimary, color::kWhite},
      {CEF_ColorSysOutline, color::kBorder},
      {CEF_ColorSysDivider, color::kBorder},
      {CEF_ColorSysNeutralContainer, color::kSurface},
      {CEF_ColorSysTonalContainer, color::kSurface},
      {CEF_ColorSysOnTonalContainer, color::kWhite},
  };
  for (const auto& t : kTheme) window->SetThemeColor(t.id, t.c);
  // TEAM19: حقل العنوان بلون الحبة نفسه في كل حالاته
  // (الثيم كان يفرض #1a1a1a فيرسم مستطيلًا داخل الحبة).
  window->SetThemeColor(CEF_ColorTextfieldBackground, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldFilledBackground, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldHover, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldBackgroundDisabled, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldOutline, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldOutlineDisabled, color::kPill);
#ifndef _WIN32
  // CEF_ColorNativeTextfieldBorderUnfocused غير معرّف في
  // ترويسات Windows CEF؛ بقية ألوان الحقل تكفي هناك.
  window->SetThemeColor(CEF_ColorNativeTextfieldBorderUnfocused,
                        color::kPill);
#endif
  window->SetThemeColor(CEF_ColorTextfieldFilledUnderline, color::kPill);
  window->SetThemeColor(CEF_ColorTextfieldForeground, color::kCream);
  window->SetThemeColor(CEF_ColorTextfieldForegroundPlaceholder,
                        color::kCreamMuted);
  window->SetThemeColor(CEF_ColorTextfieldSelectionBackground, color::kAccent);
  window->SetThemeColor(CEF_ColorTextfieldSelectionForeground, color::kBlack);
}

// TEAM28: عميل كروم الويب (صفحة onyx-browser-ui.html
// نفسها). لا تنقّل أبدًا، لا قائمة سياق، مناطق سحب
// النافذة من CSS الكود، وجسر cefQuery محروس بمعرّف
// متصفح الكروم وحده في HandleChromeQuery.
class ChromeUiDelegate : public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(0, layout::kChromeUiHeight);
  }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    return CefSize(0, layout::kChromeUiHeight);
  }
  CefSize GetMaximumSize(CefRefPtr<CefView>) override {
    return CefSize(100000, layout::kChromeUiHeight);
  }
  IMPLEMENT_REFCOUNTING(ChromeUiDelegate);
};
class DownloadsViewDelegate : public CefBrowserViewDelegate {
 public:
  std::function<void(int)> on_browser;
  void OnBrowserCreated(CefRefPtr<CefBrowserView> view,
                        CefRefPtr<CefBrowser> browser) override {
    if (on_browser && browser) on_browser(browser->GetIdentifier());
  }
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  CefSize GetMaximumSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  IMPLEMENT_REFCOUNTING(DownloadsViewDelegate);
};
class ChromeQueryHandler : public CefMessageRouterBrowserSide::Handler {
 public:
  std::function<bool(CefRefPtr<CefBrowser>, const std::string&)> on_query;
  bool OnQuery(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
               int64_t, const CefString& request, bool,
               CefRefPtr<Callback> callback) override {
    if (on_query && on_query(browser, request.ToString())) {
      callback->Success("ok");
      return true;
    }
    return false;
  }
};
class ChromeUiClient : public CefClient,
                       public CefLoadHandler,
                       public CefRequestHandler,
                       public CefContextMenuHandler,
                       public CefDragHandler,
                       public CefLifeSpanHandler {
 public:
  // SUSPENDMEM: معرّف متصفح الكروم المتوقع؛ رسالة هوية
  // العارض لا تُقبل إلا من هذا المتصفح نفسه (العميل هذا
  // ملحق بعرض الكروم وحده أصلًا، والمعرّف تحقق ثانٍ).
  int chrome_browser_id = 0;
  CefRefPtr<CefMessageRouterBrowserSide> router;
  std::function<void()> on_loaded;
  std::function<void(const std::vector<CefDraggableRegion>&)>
      on_drag_regions;
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override {
    return this;
  }
  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override {
    return this;
  }
  CefRefPtr<CefDragHandler> GetDragHandler() override { return this; }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override {
    return this;
  }
  void OnLoadEnd(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame,
                 int) override {
    if (frame->IsMain() && on_loaded) on_loaded();
  }
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                      CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override {
    std::string url = request->GetURL().ToString();
    if (url.rfind("data:text/html", 0) == 0) {
      if (router) router->OnBeforeBrowse(browser, frame);
      return false;
    }
    return true;  // الكروم لا يتنقل أبدًا
  }
  void OnRenderProcessTerminated(CefRefPtr<CefBrowser> browser,
                                 TerminationStatus, int,
                                 const CefString&) override {
    if (router) router->OnRenderProcessTerminated(browser);
  }
  bool OnProcessMessageReceived(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefProcessId source, CefRefPtr<CefProcessMessage> message) override {
    // SUSPENDMEM: هوية عملية عارض الكروم (pid+زمن بدء)
    // يبلّغها كود العارض الأصلي وحده؛ النوع زُرع في
    // extra_info عند إنشاء المتصفح من المضيف فلا تصنعه
    // صفحة ويب، والقبول مشروط بمطابقة متصفح الكروم.
    if (message->GetName() == "onyx-renderer-identity") {
      auto args = message->GetArgumentList();
      std::string kind =
          args->GetSize() > 0 ? args->GetString(0).ToString() : "";
      int pid = args->GetSize() > 1 ? args->GetInt(1) : 0;
      std::string start =
          args->GetSize() > 2 ? args->GetString(2).ToString() : "";
      // S900CR-05: start موجب رقمي صرف؛ -1 مرفوض.
      bool start_ok = !start.empty() && start != "0" &&
          start.find_first_not_of("0123456789") == std::string::npos;
      if (!browser || kind != "chrome" || pid <= 0 || !start_ok ||
          chrome_browser_id == 0 ||
          browser->GetIdentifier() != chrome_browser_id) {
        Log("CHROME_RENDERER_REJECTED",
            "kind=" + kind + " pid=" + std::to_string(pid));
        return true;
      }
      Log("CHROME_RENDERER",
          "pid=" + std::to_string(pid) + " start=" + start +
              " browser=" + std::to_string(browser->GetIdentifier()));
      return true;
    }
    return router &&
           router->OnProcessMessageReceived(browser, frame, source,
                                            message);
  }
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    if (router) router->OnBeforeClose(browser);
  }
  void OnBeforeContextMenu(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                           CefRefPtr<CefContextMenuParams>,
                           CefRefPtr<CefMenuModel> model) override {
    model->Clear();
  }
  void OnDraggableRegionsChanged(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      const std::vector<CefDraggableRegion>& regions) override {
    if (on_drag_regions) on_drag_regions(regions);
  }
  IMPLEMENT_REFCOUNTING(ChromeUiClient);
};

// Downloads panel: frameless overlay window floating above the
// page under the toolbar icon (never pushes content / black band).
class DownloadsPopup : public CefWindowDelegate {
 public:
  DownloadsPopup(std::string html, CefRefPtr<ChromeUiClient> client,
                 CefRefPtr<CefRequestContext> context, CefRect bounds,
                 std::function<void()> on_close,
                 std::function<void(int)> on_browser)
      : html_(std::move(html)), client_(client), context_(context),
        bounds_(bounds),
        on_close_(std::move(on_close)),
        on_browser_(std::move(on_browser)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return bounds_;
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("التنزيلات");
    window->SetBackgroundColor(CefColorSetARGB(255, 16, 16, 19));
    CefBrowserSettings settings;
    settings.background_color = CefColorSetARGB(255, 16, 16, 19);
    auto view = CefBrowserView::CreateBrowserView(
        client_, DataUrl(html_), settings, nullptr,
        context_, [this]() {
          auto* d = new DownloadsViewDelegate();
          d->on_browser = on_browser_;
          return d;
        }());
    window->SetToFillLayout();
    window->AddChildView(view);
    if (view->GetBrowser() && on_browser_)
      on_browser_(view->GetBrowser()->GetIdentifier());
    window->Show();
  }
  void OnWindowActivationChanged(CefRefPtr<CefWindow>, bool active) override {
    if (!active && window_) window_->Close();
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    if (on_close_) on_close_();
  }
  void Close() { if (window_) window_->Close(); }
 private:
  std::string html_;
  CefRefPtr<ChromeUiClient> client_;
  CefRefPtr<CefRequestContext> context_;
  CefRect bounds_;
  std::function<void()> on_close_;
  std::function<void(int)> on_browser_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(DownloadsPopup);
};

class ShellWindow : public CefWindowDelegate,
                    public CefTextfieldDelegate,
                    public CefMenuButtonDelegate,
                    public CefMenuModelDelegate,
                    public CefBrowserViewDelegate {
 public:
  ShellWindow(bool private_window, std::vector<InitialTab> initial_urls)
      : private_window_(private_window),
        initial_urls_(std::move(initial_urls)) {
    client_ = new ShellClient(this);
    if (private_window_) {
      CefRequestContextSettings settings;
      // بلا cache_path: سياق في الذاكرة (كوكيز/كاش خاصة).
      request_context_ = CefRequestContext::CreateContext(settings, nullptr);
      // S7-07/C6-PRIV: mkdtemp 0700 متحقق، وفشله رفض صريح
      // لا فتح على بروفايل العادية (كان REV3-01 fail-open).
      if (!g_initial_private_dir.empty()) {
        private_dir_ = g_initial_private_dir;
        g_initial_private_dir.clear();
        private_ok_ = true;
      } else {
        private_ok_ =
            MakePrivateTempDir(PrivateTemplate("onyx-private-XXXXXX"),
                               &private_dir_);
      }
      if (!request_context_) private_ok_ = false;
      if (private_ok_) WritePrivateOwnerPid(private_dir_);
      // TEAM12: تفضيل PDF لسياق الخاصة من مجلدها هي
      // (افتراضي الفتح) لا قراءة بروفايل العادية.
      if (private_ok_ && request_context_)
        ApplyPdfPreference(request_context_, private_dir_, "private");
    if (!private_ok_) {
        Log("PRIVATE_WINDOW_REJECTED",
            request_context_ ? "no-private-dir" : "no-request-context");
        if (!private_dir_.empty()) RemovePrivateTree(private_dir_);
        private_dir_.clear();
        request_context_ = nullptr;
      }
    }
    // TEAM15-HOST: رمز قرار حارس عامل مشترك يُكتب
    // في مجلد النافذة قبل أي صفحة (حارس العارض
    // يقرأه عند حقنه، وسبق سكربت العامل يضمّنه).
    if (!private_window_ || private_ok_)
      EnsureWsDecideToken(private_window_ ? private_dir_
                                          : g_profile_dir);
  }

  bool PrivateReady() const {
    return !private_window_ ||
           (private_ok_ && !private_dir_.empty() && request_context_);
  }
  void Create() {
    if (!PrivateReady()) {
      Log("PRIVATE_WINDOW_REJECTED", "create-refused");
      if (g_windows_open <= 0) CefQuitMessageLoop();
      return;
    }
    CefWindow::CreateTopLevelWindow(this);
  }

  // CefWindowDelegate
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(0, 0, g_opt.width, g_opt.height);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override;
  void OnThemeColorsChanged(CefRefPtr<CefWindow> window,
                            bool /*chrome_theme*/) override {
    ApplyOnyxTheme(window);
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override;
  // TABR-09/SUSP-06: إغلاق مدير النوافذ (Alt+F4/زر X)
  // يمر بحفظ الجلسة النهائي في CloseWindow لا يتجاوزه.
  bool CanClose(CefRefPtr<CefWindow>) override;
  void OnWindowBoundsChanged(CefRefPtr<CefWindow>,
                             const CefRect& bounds) override {
    // Responsive chrome: scale with window size (DIP, so DPI
    // is already accounted by CEF Views), clamped so small
    // windows are not inflated and large ones not empty.
    // 1280x800 -> 0.72 (Abdullah approved), range 0.55..0.85.
    if (chrome_delegate_) SetChromeHeight(layout::kChromeUiHeight);
    // HARD-02: حد 1080 نافذ عبر عرض مفضل لحاوية العنوان.
    if (!omnibox_delegate_) return;
    // TEAM11/TEAM19: حجز أزرار 300 (كان 400 Brave فحبة
    // 756 عند 1344؛ الصورة المعتمدة حبتها ~960 وعنقودنا
    // أكبر منها، فحجز فعلي 300 يعطي حبة 856 بلا قصّ).
    // TEAM18-SIDEBAR: السكة تحت التولبار فلا تخصم من
    // عرض حبة العنوان (التولبار بعرض النافذة كاملًا).
    int avail = bounds.width - 300 -
                (vertical_tabs_ ? (vertical_collapsed_ ? 56 : 220) : 0);
    // TEAM9/VIS-10: عرض/هامش بمنطق Brave الحرفي في Rust.
    int margin = 0;
    int w = onyx_location_bar_layout(bounds.width, avail, 240, &margin);
    w = std::clamp(w, 240, 1080);
    if (w != omnibox_width_) {
      omnibox_width_ = w;
      omnibox_delegate_->SetWidth(w);
      if (toolbar_) toolbar_->Layout();
      Log("OMNIBOX_WIDTH", std::to_string(w));
    }
    // TEAM17: العنقود يتبع عرض النافذة الحي.
    ApplyToolbarCluster(bounds.width);
  }
  bool OnAccelerator(CefRefPtr<CefWindow>, int command_id) override {
    return HandleAccelerator(command_id);
  }
  // TEAM14: Esc يغلق القائمة الداكنة حين التركيز في
  // الكروم؛ تركيز الصفحة يصله OnPreKeyEvent في العميل.
  bool OnKeyEvent(CefRefPtr<CefWindow>, const CefKeyEvent& event) override {
    if (event.type == KEYEVENT_RAWKEYDOWN &&
        event.windows_key_code == 27 && MenuOpen()) {
      DismissDarkMenu("escape");
      return true;
    }
    // TEAM16-RECORDING: احتياط نافذة لـEnter شريط
    // العنوان/البحث إن لم يصل مندوب الحقل؛ يصل هنا
    // بعد كل عناصر النافذة، والحارس تركيز الحقل
    // نفسه ومنع التكرار في HandleTextfieldKey، فلا
    // يبتلع Enter صفحة ويب أبدًا.
    bool enter = event.windows_key_code == 13 ||
                 event.windows_key_code == 65293 ||
                 event.windows_key_code == 65421 ||
                 (event.type == KEYEVENT_CHAR &&
                  (event.character == u'\r' || event.character == u'\n'));
    if (enter && event.type != KEYEVENT_KEYUP) {
      if (omnibox_ && omnibox_->HasFocus())
        return HandleTextfieldKey(omnibox_, 13, event.modifiers);
      if (find_field_ && find_field_->HasFocus())
        return HandleTextfieldKey(find_field_, 13, event.modifiers);
    }
    return false;
  }
  bool OnKeyboardEvent(CefRefPtr<CefWindow>,
                       const CefKeyboardInputEvent& event) override {
    bool enter = event.windows_key_code == 13 ||
                 event.windows_key_code == 65293 ||
                 event.windows_key_code == 65421 ||
                 event.text[0] == u'\r' || event.text[0] == u'\n';
    if (enter && event.type != CEF_KEY_EVENT_KEYUP) {
      if (omnibox_ && omnibox_->HasFocus())
        return HandleTextfieldKey(omnibox_, 13, event.modifiers);
      if (find_field_ && find_field_->HasFocus())
        return HandleTextfieldKey(find_field_, 13, event.modifiers);
    }
    return false;
  }
  void OnWindowActivationChanged(CefRefPtr<CefWindow>, bool active) override {
    if (!active && MenuOpen()) DismissDarkMenu("deactivate");
  }

  // CefBrowserViewDelegate
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }

  // CefButtonDelegate / CefMenuButtonDelegate / CefMenuModelDelegate
  void OnButtonPressed(CefRefPtr<CefButton> button) override;
  void OnButtonStateChanged(CefRefPtr<CefButton> button) override;
  CefSize GetMaximumSize(CefRefPtr<CefView> view) override {
    // VIS-10: حد عرض شريط العنوان 1080 كما Brave.
    if (omnibox_ && view == omnibox_) return CefSize(1080, 32);
    return CefSize();
  }
  void OnMenuButtonPressed(
      CefRefPtr<CefMenuButton> button, const CefPoint& point,
      CefRefPtr<CefMenuButtonPressedLock> lock) override;
  void ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                      cef_event_flags_t) override;

  // CefTextfieldDelegate
  bool OnKeyEvent(CefRefPtr<CefTextfield> field, const CefKeyEvent& event) override;
  // TEAM16-RECORDING: CEF 158 أضاف OnKeyboardEvent
  // وجعل OnKeyEvent مهجورًا؛ Enter شريط العنوان لم
  // يكن يصل المعالج القديم حيًا (كتابة تعمل وEnter
  // صامت، مقاس XTest). الجديد أولًا ويرجع true عند
  // المعالجة فلا يُجرَّب القديم لنفس الحدث، والقديم
  // يبقى مسارًا احتياطيًا بنفس المعالج المشترك.
  bool OnKeyboardEvent(CefRefPtr<CefTextfield> field,
                       const CefKeyboardInputEvent& event) override;
  bool HandleTextfieldKey(CefRefPtr<CefTextfield> field, int vk,
                          uint32_t modifiers);
  void OnAfterUserAction(CefRefPtr<CefTextfield> field) override;

  // أفعال يستدعيها العميل
  void BrowserCreated(int browser_id);
  // HARD-01: إتمام إغلاق متصفح تبويب (هدم عرضه وإسقاط
  // مرجعه) من DoClose؛ false لغير التبويبات (منبثقة).
  bool BrowserDoClose(CefRefPtr<CefBrowser> browser);
  // HARD-01: بدء تدمير متصفح تبويب للتعليق/الإغلاق.
  void DestroyTabBrowser(Tab& tab);
  void BrowserClosed(int browser_id);
  void LoadEnded(int browser_id, const std::string& url, int status);
  void LoadingStateChanged(int browser_id, bool is_loading);
  void AddressChanged(int browser_id, const std::string& url);
  void TitleChanged(int browser_id, const std::string& title);
  void FaviconUrlsChanged(int browser_id,
                          const std::vector<std::string>& urls);
  void FetchFaviconFallback(size_t index, const std::string& page_url);
  void FaviconFetched(int browser_id, const std::string& page_url,
                      int status, const std::string& bytes, bool truncated);
  // H2/H5: نشاط تنزيل تبويب (بدء/تقدم/انتهاء) يحرس
  // تعليقه ويحدّث خموله؛ delta +1 بدء و-1 انتهاء.
  void NoteDownloadActivity(int browser_id, int delta);
  void NoteTabState(int browser_id, bool audible, bool unsaved_form,
                    double scroll_x, double scroll_y,
                    const std::string& href, double measured_wall_ms,
                    unsigned long long nonce = 0);
  // TABR-03: رد قياس إطار فرعي (عبر الأصل أيضًا).
  void NoteSubframeState(int browser_id, bool audible,
                         bool unsaved_form,
                         unsigned long long nonce);
  // TABSTATE: لقطة سجل تنقل من CEF تدمج في مرآة التبويب،
  // ورجوع/تقدم مضيف خارج شريحة المتصفح الحية.
  void CaptureNavState(Tab& tab, bool force = false);
  void ApplyNavSnapshot(int browser_id, unsigned long long gen,
                        std::vector<NavEntryState> entries, int current);
  bool HostBackForward(bool back);
  void CreateTabBrowser(Tab& tab, const std::string& load_url);
  void ArmPendingScroll(Tab& tab);
  void RunTestAction(const std::string& action, const std::string& arg);
  // post_state: 0 تنقّل عادي، 1 جسم POST مقروء،
  // 2 POST/طريقة مرفوضة (لا تنفيذ، تحميل الأساس فقط).
  bool HandleInternalUrl(int browser_id, const std::string& url,
                         const std::string& post_body = "",
                         int post_state = 0);
  // S23-01 + C6-FIX-HOST (REVSEC-04): تنقّل onyx:// مسموح
  // فقط إن كان التبويب الحالي صفحة داخلية صريحة عند
  // المضيف (tab.url يضبطها LoadIntoTab/OpenTab قبل
  // التحميل، وفعل المستخدم من شريط العنوان/القائمة يمر
  // بهما مباشرة لا بهذه البوابة). الفارغ وabout:blank
  // لم يعودا سماحًا: محتوى ويب يملك سياق about:blank أو
  // تبويب لم يُحدَّث بعد لا يجتاز إلى فعل داخلي GET/POST.
  bool InternalNavigationAllowed(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    if (i < 0) return false;
    const std::string& cur = tabs_[i].url;
    return cur.rfind("onyx://", 0) == 0;
  }
  bool IsPrivate() const { return private_window_; }
  onyx::SiteShields SiteShieldsFor(const std::string& host);
  // عزل خاصة تنفيذًا (S45-01): كل أفعال/بيانات الخاصة في
  // مجلد مؤقت خاص بها يمحى عند الإغلاق، لا بروفايل العادية.
  std::string DataDir() const {
    return private_window_ ? private_dir_ : g_profile_dir;
  }
  // TEAM8-TF04: مجلد الخاصة يرافق إنشاء المتصفح نفسه
  // (extra_info يصل العارض في OnBrowserCreated قبل أي
  // سياق صفحة) فلا سباق رسالة عملية مع أول حقن.
  CefRefPtr<CefDictionaryValue> PrivateExtraInfo() const {
    return BrowserExtraInfo("tab");
  }
  // SUSPENDMEM: نوع المتصفح (tab/chrome/popup) يزرعه
  // المضيف في extra_info عند الإنشاء فيصل العارض في
  // OnBrowserCreated قبل أي سياق صفحة؛ به يبلّغ العارض
  // هويته (pid+زمن بدء) فيميّز المجس عارض الكروم من
  // عارضي التبويبات بيقين لا بحجمه أو عمره. مجلد الخاصة
  // للتبويبات/المنبثقات كما كان؛ الكروم بلا مجلد كما كان
  // (extra_info فارغًا قبلًا) فلا يتغير عزل خاصة/بروفايل.
  CefRefPtr<CefDictionaryValue> BrowserExtraInfo(const char* kind) const {
    auto info = CefDictionaryValue::Create();
    info->SetString("onyx_browser_kind", kind);
    if (private_window_ && std::string(kind) != "chrome")
      info->SetString("onyx_private_dir", private_dir_);
    return info;
  }
  CefRefPtr<CefRequestContext> RequestContext() const {
    // خاصة بلا سياقها لا ترث العام (كوكيز/كاش العادية) أبدًا.
    if (private_window_) return request_context_;
    return request_context_ ? request_context_
                            : CefRequestContext::GetGlobalContext();
  }
  bool DownloadControl(const std::map<std::string, std::string>& params);
  // مجلد تنزيلات النافذة: خاصة في Downloads المستخدم،
  // والعادية في download_dir المضبوط المطلق أو مجلدها.
  std::string DownloadDir() const {
    if (private_window_)
      return std::string(std::getenv("HOME") ? std::getenv("HOME")
                                              : "/tmp") +
             "/Downloads";
    if (!g_profile.download_dir.empty() &&
        g_profile.download_dir[0] == '/')
      return g_profile.download_dir;
    return DataDir() + "/downloads";
  }
  // مرحلة 7: استخراج بطلب مستخدم من القائمة فقط؛ النتيجة
  // لا تُقبل إلا لطلب معلّق بنفس المتصفح والرقم (nonce).
  void ExtractActivePage(const std::string& kind,
                         const std::string& open_page);
  bool HandleExtractResult(int browser_id, const std::string& kind,
                           int nonce, const std::string& payload);
  void StartStage7Fetch(const std::string& page, const std::string& query,
                        int browser_id);
  void StartNextStage7Fetch();
  void FetchDone(const std::string& ingest_kind, const std::string& meta,
                 int status, const std::string& body, int browser_id,
                 const std::string& page);
  void NoteHttpsUpgradePending(int browser_id, const std::string& http_url,
                               int mode) {
    https_pending_[browser_id] = {http_url, mode};
  }
  // S23-05: قياسي يرجع http عند فشل الترقية؛ صارم لا.
  // يعيد رابط الرجوع أو فارغًا. العدّاد عند النجاح فقط.
  std::string HttpsFallbackFor(int browser_id, bool failed) {
    auto it = https_pending_.find(browser_id);
    if (it == https_pending_.end()) return "";
    std::string http_url = it->second.first;
    int mode = it->second.second;
    https_pending_.erase(it);
    if (!failed) {
      NoteHttpsUpgrade();
      return "";
    }
    return mode == 1 ? http_url : "";
  }
  bool HandleShortcutKey(int vk, bool ctrl, bool shift);
  // TEAM29: رجوع/تقدم موحّد (شريحة حية أو سجل مضيف)
  // لزرّي الكروم وAlt+سهم في المحتوى والكروم.
  void BackForward(bool back);
  int SiteBlockedCount(const std::string& host) {
    if (private_window_) {
      auto it = private_blocked_counts_.find(host);
      return it == private_blocked_counts_.end() ? 0 : it->second;
    }
    return static_cast<int>(onyx_site_blocked_count(host.c_str()));
  }
  void NoteBlocked(bool third_party, const std::string& site_host,
                   const std::string& url) {
    if (closing_) return;  // H1
    if (private_window_) {
      if (!private_blocked_seen_.insert(site_host + "\n" + url).second) {
        Log("BLOCKED_DUP_IGNORED", SafeUrlForLog(url));
        return;
      }
      blocked_here_ = ++private_blocked_counts_[site_host];
      RequestCoalescedUi(false, true, false);  // H4
      return;
    }
    long long site_count = onyx_note_blocked(site_host.c_str(), url.c_str());
    if (site_count < 0) {
      Log("BLOCKED_DUP_IGNORED", SafeUrlForLog(url));
      return;  // عدّ مسبق مكرر (R-04)
    }
    blocked_here_ = static_cast<int>(site_count);
    ++g_blocked_total;
    if (!private_window_) {
      ++g_profile.ads_blocked;
      if (third_party) ++g_profile.trackers_blocked;
    }
    // H4: كل طلب محجوب كان RefreshChrome + قراءة/كتابة
    // profile.txt كاملة؛ العدّاد والكروم يُجمَّعان الآن.
    RequestCoalescedUi(false, true, false, !private_window_);
  }
  void NoteHttpsUpgrade() {
    // S6-04: عدّاد ترقية HTTPS من خاصة لا يكتب بروفايل
    // العادية (كان الاستثناء الوحيد بلا حارس خاصة).
    if (private_window_) return;
    ++g_profile.https_upgrades;
    RequestCoalescedUi(false, false, false, true);  // H4
  }
  void HandleShieldsAction(int action);
  int BlockedHere() const { return blocked_here_; }

  void OpenTab(const std::string& url, bool activate = true,
               bool pinned = false, bool suspended = false,
               const std::string& title = "", int group_id = 0,
               const std::string& group_name = "", bool muted = false,
               int group_color = -1,
               const TabNavState& nav = TabNavState());
  bool SuspendTab(size_t index);
  void ResumeTab(size_t index);
  void SuspendInactive(bool force);
  void RequestTabState(Tab& tab, bool force = false);
  // TEAM11: هل قياس الحالة يمنع التعليق الآن؟ (مشترك بين
  // SuspendInactive والمؤقّت وبوابة SuspendTab الأخيرة
  // حتى لا تنقسم القاعدة.)
  bool TabStateBlocksSuspend(const Tab& tab) const;
  bool TabSuspendProtected(const Tab& tab) const;
  void LogSuspendProtectedOnce(size_t index);
  int SuspendFlags(const Tab& tab) const;
  void CheckSuspendTimer();
  void PrintActive(bool to_pdf);
  // TEAM14-INTEGRATION: قرار PDF بنوع المحتوى من
  // خيط IO يُرحَّل هنا (خيط UI)، وعدّاد بحث الشريط
  // من CefFindHandler عبر حالة Rust لكل متصفح.
  void NotePdfDecision(int browser_id, const std::string& url, int code);
  // TEAM15-HOST: إشارة جاهزية مكوّن العارض نفسه
  // (عدد صفحات معلن) من مراقب DevTools.
  void NotePdfViewerReady(int browser_id, int pages);
  bool PdfDrmUnlicensed(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    return i >= 0 && tabs_[i].pdf_drm_unlicensed;
  }
  void NoteFindResult(int browser_id, int count, int active,
                      bool final_update);
  void RunFind(bool forward, bool step);
  void CloseFindBar();
  // TEAM9: أسطح مضيف حية + سحب ماوس.
  void HostSurfaceTick();
  void ShowPdfPreview(const std::string& url);
  void RunPsstForTab(size_t index, const std::string& url);
  void OnHostPageEvent(const std::string& kind, const std::string& origin,
                       const std::string& detail = "");
  // TEAM11: طلب مزوّد محفظة من صفحة (معرّف وطريقة
  // فقط) وحسم موافقة أصل من نافذة المضيف.
  void OnWalletRequest(int browser_id, const std::string& url,
                       long long page_request_id, const std::string& method);
  void ResolveWalletPrompt(long long pending_id, int browser_id,
                           const std::string& origin,
                           const std::string& decision,
                           const std::string& password,
                           const std::string& frame_id = "");
  // TEAM12: طلب native بقناة الإطار وحسم توقيع
  // ونتيجة RPC؛ القرار كله في Rust والمضيف يعرض/
  // ينفذ شبكة Chromium/ينفذ الرد في إطار الطلب.
  void OnWalletNativeRequest(int browser_id, const std::string& url,
                             const std::string& frame_id,
                             long long page_request_id,
                             const std::string& method,
                             const std::string& params_json);
  void ResolveWalletSignPrompt(long long pending_id,
                               const std::string& decision,
                               const std::string& password);
  void ForgetWalletFetch(CefRefPtr<CefURLRequest> request);
  void WalletRpcDone(long long rpc_id, int http_status,
                     const std::string& body, bool truncated);
  void HandleWalletSignOutcome(std::map<std::string, std::string>& kv,
                               const std::string& payload);
  void ExecuteWalletJs(int browser_id, const std::string& frame_id,
                       const std::string& origin, const std::string& js);
  void PollTabDrag();
  void StartTabDragPoll();
  std::string LoadUrlFor(const std::string& url);
  void CloseTab(size_t index);
  void ActivateTab(size_t index);
  // SOAK-04: فتح تبويبات الإقلاع المؤجلة على دفعات.
  void OpenDeferredTabs();
  void NavigateActive(const std::string& input);
  void ShowShieldsPanel();
  // تكافؤ بصري: تبويبات/قوائم/اقتراحات/عمودية/شريط جانبي
  void ShowTabMenu(CefRefPtr<CefMenuButton> button, const CefPoint& point);
  // TEAM12 VIS: قائمة داكنة overlay بهوية ONYX بدل
  // قائمة CEF الأصلية البيضاء؛ النموذج نفسه يتحول
  // لصفوف فلا يضيع أمر/حالة/قائمة فرعية.
  struct DarkMenuEntry {
    int command = 0;
    std::string label;
    // TEAM13: اختصار منفصل عند نهاية الاتجاه بلون
    // ثانوي (كان ملصقًا بالتسمية)، وحالة تمكين من
    // النموذج نفسه (المعطّل كان يظهر مفعّلًا).
    std::string accel;
    bool separator = false;
    bool checked = false;
    bool checkable = false;
    bool enabled = true;
    int submenu = -1;
  };
  std::vector<DarkMenuEntry> ConvertMenu(CefRefPtr<CefMenuModel> model);
  void ShowDarkMenu(CefRefPtr<CefMenuModel> model, bool align_right,
                    const std::string& kind);
  // TEAM16-RECORDING: تنفيذ صف قائمة داكنة مؤجل
  // لدورة UI التالية (انظر OnButtonPressed).
  void HandleDarkMenuRow(int id, int generation);
  // TEAM17-TAB-SIDEBAR: أزرار شريط التبويبات
  // (تبديل/إغلاق/مجموعة/جديد/طي عمودي) تنفيذها
  // يعيد بناء الشريط فيدمّر الزر المضغوط نفسه؛
  // تُؤجَّل لدورة UI التالية كصفوف القائمة.
  void HandleDeferredChromeButton(int id);
  // TEAM13: قائمة سياق صفحة الويب نفسها داكنة overlay
  // عند نقطة النقر؛ النموذج الافتراضي+قسم ONYX كما
  // هو، والاختيار يعود عبر callback فينفذ CEF الأمر
  // الافتراضي أو OnContextMenuCommand لأوامرنا.
  void ShowContextMenu(CefRefPtr<CefMenuModel> model, int browser_id,
                       int view_x, int view_y,
                       CefRefPtr<CefRunContextMenuCallback> callback);
  void RenderDarkMenu(const std::vector<DarkMenuEntry>& entries,
                      const std::string& title);
  void HideDarkMenu();
  // TEAM14: إغلاق القائمة بسبب معلن (نقر خارجي/Esc/
  // إلغاء تفعيل النافذة) كما Brave؛ HideDarkMenu وحدها
  // للتبديل/الاختيار بلا سجل سبب.
  void DismissDarkMenu(const std::string& reason);
  bool MenuOpen() const { return menu_overlay_ != nullptr; }
  void MoveTab(size_t from, size_t to);
  void TogglePin(size_t index);
  void GroupTabNew(size_t index);
  void UngroupTab(size_t index);
  void JoinGroup(size_t index, int group_id);
  void DuplicateTab(size_t index);
  void CloseOthers(size_t index);
  void CloseRight(size_t index);
  void ToggleVerticalTabs(bool persist = true);
  void SetVerticalTabs(bool on, bool persist = true);
  void ToggleVerticalCollapsed(bool persist = true);
  void ToggleSidebar(bool persist = true);
  void SetSidebar(bool on, bool persist = true);
  void ApplySetting(const std::string& key, const std::string& val);
  bool HandleNewTabAction(const std::map<std::string, std::string>& params);
  void CloseDuplicates(size_t keep_index);
  void CloseGroup(int group_id);
  void ShowGroupEditor(int group_id);
  void RenameGroup(int group_id, const std::string& name, int color_index);
  void ReopenClosedAt(size_t index);
  void ShowSiteInfo();
  void SavePageHtml();
  void OpenDevTools();
  void CopyTextViaPage(const std::string& text);
  void SearchSelection(const std::string& text) {
    if (!text.empty()) OpenTab(ResolveInput(text));
  }
  void DownloadOpenReveal(uint32_t id, const std::string& name, bool reveal);
  void StartRangeResume(uint32_t id, const std::string& url,
                        const std::string& name, int64_t have);
  void ShowSuggestions();
  void HideSuggestions();
  void ChooseSuggestion(size_t index);
  bool Rtl() const { return g_profile.Ar(); }
  void ShowPermissionPrompt(
      const std::string& origin, uint32_t bits,
      CefRefPtr<CefPermissionPromptCallback> callback);
  void ShowFindBar();
  void ApplyStateForScreenshot();
  void SaveSession(bool clean_exit = false);
  // LINK-05 (TEAM7-HOST): احتفاظ التاريخ في كل مسار حي
  // عند المضيف — تحميل/تسجيل/استيراد/فعل تاريخ — بقاعدة
  // Rust نفسها (افتراضي 90، -1 للأبد) من pref البروفايل.
  // الأسطر الكاملة (وقت/رابط/عنوان) هي مصدر الحقيقة؛
  // الحفظ لا يفقد الوقت والعنوان كما كان.
  void RefreshHistoryFromLines() {
    history_.clear();
    history_pairs_.clear();
    for (const std::string& line : history_lines_) {
      size_t t1 = line.find('\t');
      size_t t2 = t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
      std::string url = t2 == std::string::npos
                            ? line
                            : line.substr(t1 + 1, t2 - t1 - 1);
      std::string title =
          t2 == std::string::npos ? "" : line.substr(t2 + 1);
      history_.push_back(url);
      history_pairs_.push_back({url, title});
    }
  }
  void SaveHistory() {
    if (private_window_) return;
    std::string content;
    for (auto& line : history_lines_) content += line + "\n";
    WriteFile0600Atomic(g_profile_dir + "/history.txt", content);
  }
  // يعيد قراءة الملف (Rust قد كتبه استيرادًا/حذفًا) ثم
  // يقصّ المنتهي ويعيد كتابته مقصوصًا إن قصّ شيئًا.
  // خاصة لا تلمس سجل العادية أصلًا (S45-01).
  void PruneHistoryRetention(const char* reason) {
    if (private_window_) return;
    std::vector<std::string> lines;
    std::ifstream in(g_profile_dir + "/history.txt");
    std::string line;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      // TABR-01: ملف تاريخ قديم قد يحمل userinfo؛ يُنزع
      // عند القراءة فيُكتب نظيفًا عند أول حفظ تالٍ.
      size_t t1 = line.find('\t');
      size_t t2 = t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
      if (t2 != std::string::npos) {
        std::string u = line.substr(t1 + 1, t2 - t1 - 1);
        std::string clean = StripUserinfo(u);
        if (clean != u)
          line = line.substr(0, t1 + 1) + clean + line.substr(t2);
      } else {
        line = StripUserinfo(line);
      }
      lines.push_back(line);
    }
    size_t pruned = PruneHistoryViaLink(
        &lines, static_cast<long long>(std::time(nullptr)),
        g_profile.history_retention_days);
    history_lines_ = lines;
    RefreshHistoryFromLines();
    if (pruned > 0) {
      SaveHistory();
      Log("HISTORY_RETENTION_PRUNED",
          std::string(reason) + " count=" + std::to_string(pruned) +
              " pref_days=" +
              std::to_string(g_profile.history_retention_days));
    }
  }
  void LoadHistory() { PruneHistoryRetention("load"); }
  void ClearHistoryMemory() {
    history_.clear();
    history_pairs_.clear();
    history_lines_.clear();
  }
  void AddBookmarkForActive() {
    if (private_window_) {
      Log("PRIVATE_BOOKMARK_BLOCKED", "");
      return;
    }
    Tab* tab = ActiveTab();
    if (!tab || tab->url.rfind("http", 0) != 0) return;
    std::string clean_url = StripUserinfo(tab->url);  // TABR-01
    for (auto& sc : g_profile.shortcuts)
      if (sc.second == clean_url) return;
    g_profile.shortcuts.push_back({tab->title, clean_url});
    SaveProfileNow();
    Stage45Action("bookmarks",
                  "action=add&title=" + UrlEncode(tab->title) +
                      "&url=" + UrlEncode(clean_url) + "&folder=",
                  g_profile_dir);  // عادية فقط: الخاصة محظورة أعلاه
    Log("BOOKMARK_ADDED", SafeUrlForLog(tab->url));
  }
  Tab* ActiveTab() {
    return tabs_.empty() ? nullptr : &tabs_[active_];
  }
  CefRefPtr<CefBrowser> ActiveBrowser() {
    Tab* t = ActiveTab();
    return (t && t->view) ? t->view->GetBrowser() : nullptr;
  }
  // REGR-06: تبويب داخلي برابطه onyx:// (إطاره data:
  // لأن الصفحات الداخلية تُعرض DataUrl).
  bool IsInternalTabBrowser(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    return i >= 0 && tabs_[i].url.rfind("onyx://", 0) == 0;
  }
  int TabIndexForBrowser(int browser_id) {
    for (size_t i = 0; i < tabs_.size(); ++i)
      if (tabs_[i].browser_id == browser_id) return static_cast<int>(i);
    return -1;
  }

 private:
  CefRefPtr<CefLabelButton> MakeButton(const std::string& text, int id,
                                       int width, cef_color_t bg,
                                       cef_color_t fg);
  CefRefPtr<CefLabelButton> MakeIconButton(icon::Kind ic, int id,
                                           const std::string& name,
                                           cef_color_t fg = color::kWhite,
                                           int width = layout::kToolbarButton,
                                           // TEAM17: زر أدوات 28×28
                                           // (kToolbarButtonHeight)
                                           // لا 28×32 بارتفاع تبويب.
                                           int height = layout::kToolbarButton,
                                           int icon_size = layout::kToolbarIcon,
                                           const std::string& text = "");
  // TEAM20: زر كروم بصورة خلفية كاملة الحجم وhover مدوّر
  // (أزرار CEF ترسم لون الثيم فوق خلفيتها المضبوطة).
  CefRefPtr<CefLabelButton> MakeChromeIconButton(
      icon::Kind ic, int id, const std::string& name, cef_color_t fg,
      int width, int height, int glyph, cef_color_t bg,
      cef_color_t hover_fill = color::kChromeHover,
      cef_color_t outline = 0, cef_color_t grad_bottom = 0);
  CefRefPtr<CefPanel> MakeTabPill(size_t index, int width, bool vertical);
  CefRefPtr<CefView> MakeGroupChip(size_t index, int width,
                                          int height, bool collapsed_label);
  void RebuildTabStrip();
  // H4: تجميع إعادة بناء الشريط/تحديث الكروم/حفظ
  // الجلسة/عدّادات البروفايل من الأحداث عالية التكرار
  // (فتح مؤجل، تعليق جماعي، عنوان/تنقّل/حجب) في دفعة
  // واحدة بعد 250ms بدل إعادة بناء وحفظ لكل حدث
  // (O(n^2) عند فتح 24 تبويبًا). أفعال المستخدم المباشرة
  // (تفعيل/استئناف/فتح نشط) تبقى فورية كما كانت.
  void RequestCoalescedUi(bool strip, bool chrome, bool session,
                          bool profile_counters = false);
  void FlushCoalescedUi();
  void RebuildBookmarksBar();
  void RebuildSidebar();
  size_t PinnedCount() const;
  void RefreshChrome();
  // TEAM28: كروم الويب من كود عبد الله نفسه.
  void BuildChromeUi(CefRefPtr<CefPanel> main_column);
  void ChromeLoaded();
  void SetChromeHeight(int height);
  bool HandleChromeQuery(CefRefPtr<CefBrowser> browser,
                         const std::string& json);
  void PushChromeState();
  void SetChromeDragRegions(
      const std::vector<CefDraggableRegion>& regions);
  void LoadIntoTab(Tab& tab, const std::string& url);
  std::string DisplayUrl(const Tab& tab);
  bool HandleAccelerator(int command_id);
  void CloseWindow();

  bool private_window_;
  bool private_ok_ = false;
  std::string private_dir_;
  std::vector<InitialTab> initial_urls_;
  CefRefPtr<ShellClient> client_;
  CefRefPtr<CefRequestContext> request_context_;
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefPanel> tab_strip_;
  CefRefPtr<CefPanel> vtab_panel_;
  CefRefPtr<CefPanel> sidebar_rail_;
  CefRefPtr<CefPanel> sidebar_wrap_;  // TEAM18: سكة 42 + حد 1
  CefRefPtr<CefPanel> toolbar_;
  CefRefPtr<CefBrowserView> chrome_view_;
  CefRefPtr<CefPanel> chrome_panel_;
  SizedPanelDelegate* chrome_delegate_ = nullptr;
  int chrome_scale_milli_ = 1000;  // Brave: fixed DIP size, DPI only
  bool dl_panel_open_ = false;
  CefRefPtr<DownloadsPopup> dl_popup_;
  int dl_popup_browser_id_ = 0;
  void ShowDownloadsPanel();
  void HideDownloadsPanel();
  CefRefPtr<ChromeUiClient> chrome_client_;
  CefRefPtr<CefMessageRouterBrowserSide> chrome_router_;
  ChromeQueryHandler chrome_query_handler_;
  int chrome_browser_id_ = 0;
  bool chrome_ready_ = false;
  int chrome_pill_x_ = 8;
  int chrome_pill_w_ = 0;
  CefRefPtr<CefPanel> bookmarks_bar_;
  CefRefPtr<CefPanel> content_;
  CefRefPtr<CefTextfield> omnibox_;
  CefRefPtr<CefLabelButton> back_btn_, forward_btn_, shields_btn_;
  CefRefPtr<CefLabelButton> site_info_btn_;
  // TEAM18: شريحة هوية «ONYX RUST» داخل حبة العنوان
  // للصفحات الداخلية (مكان شريحة Chrome في الصورة)؛
  // للويب يظهر قفل/معلومات الموقع بدلها.
  CefRefPtr<CefLabelButton> identity_chip_;  // TEAM22 حبة مرسومة
  CefRefPtr<CefPanel> omnibox_panel_;
  SizedPanelDelegate* omnibox_delegate_ = nullptr;
  int omnibox_width_ = 0;

  CefRefPtr<CefLabelButton> star_btn_;
  // TEAM17: أزرار عنقود التولبار الاختيارية تُخفى/
  // تظهر بمنطق Rust عند تغير عرض النافذة بلا قصّ.
  CefRefPtr<CefLabelButton> vertical_btn_, home_btn_, wallet_btn_,
      leo_btn_, extensions_btn_, profile_btn_;
  int toolbar_cluster_ = -1;
  void ApplyToolbarCluster(int window_width);
  CefRefPtr<CefMenuButton> menu_btn_;
  CefRefPtr<CefMenuButton> tab_search_btn_;
  CefRefPtr<CefOverlayController> suggest_overlay_;
  CefRefPtr<CefOverlayController> menu_overlay_;
  // TEAM14: طبقة نقر خارجي شفافة بملء النافذة تحت
  // القائمة؛ نقرها يغلق القائمة ويبتلع النقرة كما
  // Brave (لا يفعّل رابطًا تحتها).
  CefRefPtr<CefOverlayController> menu_scrim_overlay_;
  // TEAM14: جيل القائمة؛ إغلاق مؤجل لا يغلق قائمة فُتحت
  // بعده في نفس دورة الأحداث.
  int menu_generation_ = 0;
  std::vector<DarkMenuEntry> menu_root_;
  std::vector<std::vector<DarkMenuEntry>> menu_subs_;
  std::vector<std::string> menu_sub_titles_;
  std::string menu_kind_;
  bool menu_align_right_ = true;
  // TEAM13: مرساة القائمة الحالية بإحداثيات النافذة
  // وارتفاعها الأقصى المتاح، وcallback قائمة السياق
  // المعلّق (يُلغى عند الإخفاء بلا اختيار، ويُستكمل
  // مرة واحدة عند الاختيار).
  int menu_anchor_x_ = 8;
  int menu_anchor_y_ = 76;
  int menu_avail_h_ = 0;
  CefRefPtr<CefRunContextMenuCallback> ctx_menu_callback_;
  struct SuggestionRow { std::string kind, title, url; int tab_index = -1; };
  std::vector<SuggestionRow> suggestions_;
  int suggestion_sel_ = -1;
  // TEAM16-RECORDING: منع تنفيذ مزدوج إن وصلت
  // ضغطة واحدة RAWKEYDOWN+KEYDOWN أو عبر المسارين
  // الجديد/القديم (Enter فعل داخلي لا يُكرَّر).
  int last_textfield_vk_ = 0;
  double last_textfield_key_ms_ = -1e9;
  bool last_textfield_find_ = false;
  bool vertical_tabs_ = false;
  bool vertical_collapsed_ = false;
  bool sidebar_on_ = false;
  SizedPanelDelegate* vtab_delegate_ = nullptr;  // ملكية اللوحة
  std::set<int> collapsed_groups_;
  int next_group_id_ = 1;
  size_t menu_tab_index_ = 0;
  size_t bookmarks_built_count_ = static_cast<size_t>(-1);
  std::vector<std::pair<std::string, std::string>> history_pairs_;
  std::vector<std::pair<CefRefPtr<CefPanel>, cef_color_t>> pill_bgs_;
  // TEAM13: أجزاء خلفية كل حبة (لوحة/صف/فواصل) وأزرارها
  // حتى يلوّن hover الحبة كلها لا زر العنوان وحده.
  std::map<size_t, std::vector<CefRefPtr<CefPanel>>> pill_hover_panels_;
  std::map<size_t, std::vector<CefRefPtr<CefLabelButton>>> pill_hover_btns_;
  // TEAM14: أزرار زوايا الحبة المدوّرة (صورة قوس) حتى
  // يعيد hover توليدها بلون الحبة الجديد لا تبقى بلون قديم.
  struct PillCornerBtn {
    CefRefPtr<CefLabelButton> btn;
    bool left = true;
    bool top = true;
  };
  std::map<size_t, std::vector<PillCornerBtn>> pill_corner_btns_;
  // TEAM20: صور أزرار الحبة (عادية/hover) حتى يبدّلها
  // hover أي جزء فلا تبقى أزرار بلون قديم على حبة ملونة.
  struct PillBtnImages {
    CefRefPtr<CefLabelButton> btn;
    CefRefPtr<CefImage> normal;
    CefRefPtr<CefImage> hover;
  };
  std::map<size_t, std::vector<PillBtnImages>> pill_btn_images_;
  // TEAM21: قطع جناحي التبويب (لوحة/عادي/hover) حتى
  // يبدّل hover غير النشط شكله العائم مع بقية الحبة.
  std::map<size_t,
           std::vector<std::tuple<CefRefPtr<CefPanel>, cef_color_t,
                                  cef_color_t>>>
      pill_wing_segments_;
  CefRefPtr<ShieldsPopup> shields_popup_;
  CefRefPtr<CefOverlayController> find_overlay_;
  CefRefPtr<CefTextfield> find_field_;
  // TEAM14-INTEGRATION: عدّاد «نشط/عدد» في شريط
  // البحث وحالة جلسته عند المضيف (العدّ نفسه في
  // Rust عبر onyx_pdf_find_*؛ النص لا يُسجَّل).
  CefRefPtr<CefLabelButton> find_count_;
  int find_browser_id_ = 0;
  std::string find_query_;
  int find_count_known_ = 0;
  int pdf_print_deferrals_ = 0;
  std::vector<Tab> tabs_;
  // HARD-01: عروض متصفحات بدأ إغلاقها ولم يصل DoClose
  // بعد (إغلاق غير متزامن محتمل)؛ تُزال وتُسقط مراجعها
  // في BrowserDoClose/BrowserClosed فلا تتسرب ولا تصطدم
  // باستئناف التبويب نفسه بعرض جديد.
  std::vector<CefRefPtr<CefBrowserView>> closing_views_;
  std::map<std::string, onyx::SiteShields> private_sites_;
  std::map<int, std::pair<std::string, int>> https_pending_;
  std::map<int, std::pair<std::string, int>> pending_extract_;
  int extract_nonce_ = 0;
  // R7F-02: فعل reliability في رابط ابتدائي يُنفذ بعد
  // إنشاء التبويب وتفعيله (PrintActive يحتاج تبويبًا نشطًا).
  bool pending_initial_print_ = false;
  bool pending_initial_suspend_ = false;
  // SOAK-04: تبويبات إقلاع لم تُفتح بعد (فتح متدرج)؛
  // تُحفظ في الجلسة عند إغلاق مبكر ولا تُفتح بعد الإغلاق.
  std::vector<InitialTab> pending_deferred_tabs_;
  bool closing_ = false;
  // TABR-09: إغلاق نهائي بعد حفظ الجلسة (CanClose يسمح)،
  // وحفظ أخير تم فعلًا (OnWindowDestroyed لا يعيده).
  bool close_final_ = false;
  bool session_saved_final_ = false;
  int close_nav_attempts_ = 0;  // TABR-04 انتظار لقطات الإغلاق
  // H4: حالة التجميع وكاشات قراءة القرص/الأيقونات.
  bool coalesce_flush_pending_ = false;
  bool coalesce_strip_ = false;
  bool coalesce_chrome_ = false;
  bool coalesce_session_ = false;
  bool profile_counters_dirty_ = false;
  long long coalesced_requests_ = 0;
  long long coalesced_flushes_ = 0;
  bool pill_color_task_pending_ = false;
  int chrome_icon_state_ = -1;  // bit0 آمن، bit1 مفضلة
  std::string shields_count_text_ = "0";  // TEAM22
  bool memory_saver_cached_ = false;
  std::string memory_saver_cache_key_;
  int memory_saver_mode_ = 1;
  double meminfo_read_s_ = -1e9;
  long long mem_total_kb_ = 0;
  long long mem_avail_kb_ = 0;
  double last_history_prune_s_ = -1e9;
  std::vector<CefRefPtr<CefURLRequest>> fetches_;
  std::vector<CefRefPtr<CefURLRequest>> favicon_fetches_;
  // TEAM9/VIS-02: سحب تبويب بماوس حقيقي عبر X11
  // (CEF Views بلا أحداث ماوس للعروض): استطلاع موضع
  // المؤشر وحالة الزر، والقرار/العتبة/الترتيب في Rust
  // DragSession عبر FFI. ويندوز بوابة صريحة لاحقة.
  std::vector<std::pair<size_t, CefRefPtr<CefPanel>>> tab_pills_;
  bool drag_polling_ = false;
  bool drag_button_down_ = false;
  bool drag_active_ = false;
  int drag_from_ = -1;
  CefRefPtr<CefOverlayController> pdf_overlay_;
  bool host_tick_started_ = false;
  struct PendingFetch {
    std::string spec, page, query;
    int browser_id = 0;
    int chunk = 0;
    int total = 1;
  };
  std::vector<PendingFetch> fetch_queue_;
  struct ClosedTab { std::string url, title; TabNavState nav; };
  double last_scroll_save_s_ = -1e9;  // TABSTATE خنق حفظ تمرير
  bool force_suspend_retry_pending_ = false;  // SUSP-01
  std::vector<ClosedTab> closed_tabs_;
  std::vector<std::string> history_;
  std::vector<std::string> history_lines_;  // أسطر كاملة بوقتها
  size_t active_ = 0;
  bool bookmarks_bar_on_ = true;  // يُزامَن من البروفايل
  int blocked_here_ = 0;
  // TEAM9: عدّاد محجوب الخاصة محلي للنافذة؛ العدّاد
  // العام في Rust للعادية، وعرضه في لوحة خاصة كان
  // يعرض أرقام العادية (تسرب واجهة).
  std::map<std::string, int> private_blocked_counts_;
  std::set<std::string> private_blocked_seen_;
  bool state_applied_ = false;

  IMPLEMENT_REFCOUNTING(ShellWindow);
};

// TEAM13-ADBLOCK: طبقة شبكية لobject/embed PDF فوق
// حارس العارض: تحميل العنصر المُدخل من المحلّل يبدأ
// قبل MutationObserver وDOMNodeInserted (مقاس: القرار
// صحيح والطلب وصل الخادم)، وOnBeforeResourceLoad
// يسلّمه RT_SUB_FRAME بلا Sec-Fetch-Dest. DevTools
// Fetch يعلّق مستندات http/https قبل الخادم، ومالك
// الإطار عبر DOM.getFrameOwner+describeNode يميّز
// OBJECT/EMBED عن IFRAME/الرئيسي بدقة، فلا يُحجب إلا
// مالكه object/embed وبقرار Rust نفسه. كل مستند آخر
// يُستأنف فورًا بلا تعديل؛ خطأ/مهلة = استئناف مسجّل لا
// طلب معلّق. websocket لا يعلّقه Fetch (مقاس TEAM13)
// فيبقى حارس العارض للصفحة، وTEAM14 يضيف حارس عامل
// مخصص عبر هدف DevTools الخاص به (Runtime.addBinding
// + evaluate قبل تشغيل سكربته بـwaitForDebuggerOnStart؛
// Fetch نفسه غير موجود في هدف العامل، مقاس).
class ObjectFetchObserver : public CefDevToolsMessageObserver {
 public:
  explicit ObjectFetchObserver(ShellWindow* shell) : shell_(shell) {
    // TEAM14: أسماء ربط/نتيجة عامل بعشوائية لكل متصفح
    // فلا تصطدم بمتغيرات موقع ولا تُخمَّن من صفحة أخرى.
    static std::atomic<unsigned long long> counter{0};
    unsigned long long seed =
        std::chrono::steady_clock::now().time_since_epoch().count() ^
        (static_cast<unsigned long long>(getpid()) << 32) ^
        (++counter * 0x9e3779b97f4a7c15ULL);
    char hex[24];
    std::snprintf(hex, sizeof(hex), "%016llx",
                  static_cast<unsigned long long>(seed));
    binding_name_ = std::string("__onyxWsGuard") + hex;
    result_name_ = std::string("__onyxWsResult") + hex;
  }

  // TEAM14 (خيط UI): طلب إطار رئيسي/favicon مؤكد من
  // CEF نفسه (RT_MAIN_FRAME/RT_FAVICON في
  // OnBeforeResourceLoad؛ object يصل RT_SUB_FRAME مقاسًا
  // فلا رمز له أبدًا). رمز برابطه الدقيق يُستهلك مرة
  // واحدة: يحلّ تعليقًا معلّقًا مطابقًا أو ينتظر تعليقه،
  // ويعلّم معرّف الإطار الرئيسي منه. بلا رمز/حدث يبقى
  // سؤال المالك ومهلته حماية تعليق كما كانا.
  void NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                            const std::string& url) {
    PruneTokens();
    for (auto& kv : pending_) {
      if (kv.second.session.empty() && kv.second.url == url) {
        std::string rid = kv.first;
        LearnMainFrame(browser, kv.second.frame_id, "resource-token");
        Finish(browser, rid, "");
        return;
      }
    }
    if (main_request_tokens_.size() >= 64)
      main_request_tokens_.erase(main_request_tokens_.begin());
    main_request_tokens_.push_back(
        {url, std::chrono::steady_clock::now()});
  }

  int PendingCount() const {
    return static_cast<int>(pending_.size());
  }

  void Enable(CefRefPtr<CefBrowser> browser) {
    Send(browser, "", "Target.setAutoAttach", AutoAttachParams());
    // TEAM14: أهداف iframe عبر-الأصل تُكتشف وتُرفق يدويًا
    // بلا إيقاف؛ إيقافها بـwaitForDebuggerOnStart علّق
    // سكربتاتها رغم استئناف مقبول الرد في CEF Alloy
    // (مقاس: كسر محفظة TEAM12 ‏16/30، والإرفاق اليدوي
    // waiting=0 أعاد تحميلها). الإيقاف للعامل وحده.
    {
      auto discover = CefDictionaryValue::Create();
      discover->SetBool("discover", true);
      auto filter = CefListValue::Create();
      auto iframe = CefDictionaryValue::Create();
      iframe->SetString("type", "iframe");
      iframe->SetBool("exclude", false);
      filter->SetDictionary(0, iframe);
      auto rest = CefDictionaryValue::Create();
      rest->SetBool("exclude", true);
      filter->SetDictionary(1, rest);
      discover->SetList("filter", filter);
      Send(browser, "", "Target.setDiscoverTargets", discover);
    }
    Send(browser, "", "DOM.enable", CefDictionaryValue::Create());
    // TEAM13-REVIEW/TEAM14: إطار رئيسي لا مالك له
    // وDOM.getFrameOwner لا يردّ لتنقّله أبدًا، وردّ
    // getFrameTree يتأخر حتى بعد استئناف التنقّل الأول
    // (مقاس: مهلة 1ث). TEAM14 يتعرّف الرئيسي قبل
    // التعليق بآليتين حقيقيتين: حدث Page.frameStarted-
    // Navigating على جلسة الجذر لإطار لم يُرفق كابن
    // (يصل قبل OnBeforeBrowse أصلًا، مقاس)، ورمز طلب
    // RT_MAIN_FRAME من OnBeforeResourceLoad برابطه.
    // getFrameTree يبقى تأكيدًا لاحقًا، والمهلة حماية
    // أخيرة فقط لا مسارًا عاديًا.
    Send(browser, "", "Page.enable", CefDictionaryValue::Create());
    frame_tree_msg_ids_.insert(
        Send(browser, "", "Page.getFrameTree",
             CefDictionaryValue::Create()));
    Send(browser, "", "Fetch.enable", FetchParams());
    Log("OBJECT_FETCH_ENABLED",
        "browser=" + std::to_string(browser->GetIdentifier()));
  }

  bool OnDevToolsMessage(CefRefPtr<CefBrowser> browser, const void* message,
                         size_t message_size) override {
    // REGRESSION (REDSR-02): إرسال DevTools متزامن داخل
    // إشعار المراقبين يعيد دخول قائمة مراقبي Chromium
    // (Check failed observer_list.h:181 عند الإغلاق).
    // داخل المعالج تُرحَّل الإرسالات لمهمة UI التالية
    // بترتيبها؛ خارج المعالج (التفعيل) فورية كما كانت
    // حتى لا يسبق التنقّل الأول تفعيل Fetch.
    struct InMessage {
      bool& flag;
      bool prev;
      explicit InMessage(bool& f) : flag(f), prev(f) { flag = true; }
      ~InMessage() { flag = prev; }
    } in_message(in_message_);
    auto value = CefParseJSON(message, message_size, JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) return false;
    auto root = value->GetDictionary();
    std::string session = root->HasKey("sessionId")
                              ? root->GetString("sessionId").ToString()
                              : "";
    if (root->HasKey("id")) {
      int id = root->GetInt("id");
      if (frame_tree_msg_ids_.erase(id)) {
        auto result = root->GetDictionary("result");
        auto tree = result ? result->GetDictionary("frameTree") : nullptr;
        auto frame = tree ? tree->GetDictionary("frame") : nullptr;
        std::string main_id =
            frame ? frame->GetString("id").ToString() : "";
        if (!main_id.empty())
          LearnMainFrame(browser, main_id, "frame-tree");
        return true;
      }
      if (pdf_eval_ids_.erase(id)) {
        // TEAM15-HOST: رد استطلاع مكوّن عارض PDF؛
        // pages>0 إشارة المكوّن نفسه أن المستند
        // حُمّل (شريط الأدوات يعلن العدد الكلي).
        std::string value;
        if (auto result = root->GetDictionary("result")) {
          if (auto inner = result->GetDictionary("result"))
            value = inner->GetString("value").ToString();
          if (result->HasKey("exceptionDetails")) value = "exception";
        }
        if (value != last_pdf_probe_) {
          last_pdf_probe_ = value;
          Log("PDF_VIEWER_PROBE",
              value.empty() ? std::string("error")
                            : value.substr(0, 160));
        }
        int pages = 0;
        size_t pp = value.find("pages=");
        if (pp != std::string::npos)
          pages = std::atoi(value.c_str() + pp + 6);
        bool component_ready =
            value.find("ready=1") != std::string::npos;
        if (pages > 0 || component_ready) {
          pdf_ready_sessions_.insert(session);
          if (shell_)
            shell_->NotePdfViewerReady(browser->GetIdentifier(), pages);
        } else if (value.find("viewer=0") != std::string::npos &&
                   value.find("loc=chrome-extension:") ==
                       std::string::npos &&
                   value.find("loc=about:") == std::string::npos &&
                   value.find("loc=;") == std::string::npos) {
          // إطار معروف الموقع بلا عارض (http/onyx/
          // file...): أوقف استطلاعه فلا عبء DevTools
          // على كل iframe. إطار العارض يبدأ
          // chrome-extension: من أول استطلاع (مقاس)،
          // وabout: وحده يبقى محتمل التنقل.
          pdf_sessions_.erase(session);
        }
        return true;
      }
      if (worker_eval_ids_.erase(id)) {
        std::string value;
        if (auto result = root->GetDictionary("result")) {
          if (auto inner = result->GetDictionary("result"))
            value = inner->GetString("value").ToString();
          if (result->HasKey("exceptionDetails")) value = "exception";
        }
        Log("WORKER_GUARD_EVAL",
            value.empty() ? std::string("error") : value.substr(0, 80));
        return true;
      }
      auto it = by_message_id_.find(id);
      if (it == by_message_id_.end()) {
        if (root->HasKey("error")) {
          auto error = root->GetDictionary("error");
          Log("OBJECT_FETCH_ERROR",
              "id=" + std::to_string(id) + " " +
                  (error
                       ? error->GetString("message").ToString().substr(0, 160)
                       : std::string("unknown")));
        }
        return true;
      }
      std::string request_id = it->second;
      by_message_id_.erase(it);
      auto pit = pending_.find(request_id);
      if (pit == pending_.end()) return true;
      if (root->HasKey("error") || !root->HasKey("result")) {
        // إطار رئيسي بلا مالك أو خطأ DOM: استئناف.
        Finish(browser, request_id, "");
        return true;
      }
      auto result = root->GetDictionary("result");
      if (pit->second.stage == 0) {
        int backend = result ? result->GetInt("backendNodeId") : 0;
        if (!backend) {
          Finish(browser, request_id, "");
          return true;
        }
        pit->second.stage = 1;
        auto params = CefDictionaryValue::Create();
        params->SetInt("backendNodeId", backend);
        int next = Send(browser, pit->second.session, "DOM.describeNode",
                        params);
        by_message_id_[next] = request_id;
        return true;
      }
      std::string owner;
      if (result) {
        auto node = result->GetDictionary("node");
        if (node) owner = node->GetString("nodeName").ToString();
      }
      Finish(browser, request_id, owner);
      return true;
    }
    std::string method = root->HasKey("method")
                             ? root->GetString("method").ToString()
                             : "";
    auto params = root->HasKey("params") ? root->GetDictionary("params")
                                         : nullptr;
    if (!params) return false;
    if (method == "Target.attachedToTarget") {
      std::string child = params->GetString("sessionId").ToString();
      auto info = params->GetDictionary("targetInfo");
      std::string kind = info ? info->GetString("type").ToString() : "";
      std::string target_url =
          info ? info->GetString("url").ToString() : "";
      bool waiting = params->GetBool("waitingForDebugger");
      if (!child.empty() && waiting) ArmResumeWatchdog(browser, child);
      if (!child.empty() && kind == "worker") {
        // TEAM14: عامل مخصص موقوف قبل سكربته
        // (waitForDebuggerOnStart)؛ نركّب حارس websocket
        // ثم نستأنفه دائمًا، فلا عامل معلّق أبدًا.
        InstallWorkerGuard(browser, child, target_url);
      } else if (!child.empty() && (kind == "iframe" || kind == "page")) {
        Send(browser, child, "DOM.enable", CefDictionaryValue::Create());
        // Page على iframe أيضًا لتتبع أبنائه المتداخلين
        // (إرفاق OOPIF متداخل بأب معروف).
        Send(browser, child, "Page.enable",
             CefDictionaryValue::Create());
        if (kind == "page") {
          frame_tree_msg_ids_.insert(Send(
              browser, child, "Page.getFrameTree",
              CefDictionaryValue::Create()));
        }
        Send(browser, child, "Fetch.enable", FetchParams());
        Log("OBJECT_FETCH_ATTACHED",
            "type=" + kind + " url=" + SafeUrlForLog(target_url));
        // TEAM15-HOST: إطار مكوّن عارض PDF يصل
        // attachedToTarget برابط فارغ (مقاس) ثم
        // يتنقل لصفحة الامتداد، فلا يُعرف من رابط
        // الإرفاق. استطلع كل إطار فرعي بإشارة
        // المكوّن نفسه؛ الاستطلاع يتوقف عند أول
        // موقع http/https معروف بلا عارض، ويكمل
        // لصفحة chrome-extension حتى عدد الصفحات.
        if (kind == "iframe") {
          pdf_sessions_.insert(child);
          PollPdfViewer(browser, child, 0);
        }
        if (waiting) ResumeTarget(browser, child);
      } else if (!child.empty() && waiting) {
        // أي هدف آخر موقوف (service_worker وغيره) يُستأنف
        // فورًا؛ لا WebSocket في عامل خدمة أصلًا، وعامل
        // مشترك لا يصل autoAttach جلسة الصفحة (مقاس:
        // getTargets يراه attached=false) فيبقى حدًا معلنًا.
        ResumeTarget(browser, child);
      }
      return true;
    }
    if (method == "Target.targetCreated") {
      auto info = params->GetDictionary("targetInfo");
      std::string kind = info ? info->GetString("type").ToString() : "";
      std::string target_id =
          info ? info->GetString("targetId").ToString() : "";
      std::string parent =
          info ? info->GetString("parentFrameId").ToString() : "";
      if (kind == "iframe" && !target_id.empty()) {
        // إرفاق إطارات هذا المتصفح وحدها (أب معروف:
        // رئيسي/ابن متتبَّع) فلا تلتقط نوافذ أخرى أهدافها.
        if (main_frame_ids_.count(parent) ||
            child_frame_ids_.count(parent)) {
          AttachIframeTarget(browser, target_id);
        } else if (pending_iframe_targets_.size() < 64) {
          pending_iframe_targets_[target_id] = parent;
        }
      }
      return true;
    }
    if (method == "Target.targetDestroyed") {
      pending_iframe_targets_.erase(
          params->GetString("targetId").ToString());
      return true;
    }
    if (method == "Target.detachedFromTarget") {
      std::string child = params->GetString("sessionId").ToString();
      worker_sessions_.erase(child);
      waiting_sessions_.erase(child);
      pdf_sessions_.erase(child);
      return true;
    }
    if (method == "Page.frameAttached") {
      std::string fid = params->GetString("frameId").ToString();
      if (!fid.empty()) {
        child_frame_ids_.insert(fid);
        main_candidates_.erase(fid);  // REGR-02
        AttachPendingIframes(browser);
      }
      return true;
    }
    if (method == "Page.frameDetached") {
      child_frame_ids_.erase(params->GetString("frameId").ToString());
      owner_cache_.erase(params->GetString("frameId").ToString());
      return true;
    }
    if (method == "Page.frameStartedNavigating") {
      // TEAM14: حدث جلسة الجذر لإطار لم يُرفق كابن هو
      // الإطار الرئيسي نفسه، ويصل قبل تعليق Fetch
      // لتنقّله الأول (مقاس) فيُستأنف بلا مهلة مالك.
      // إطارات object/iframe تُرفق كأبناء قبل تنقّلها
      // (مقاس) فلا تُصنَّف رئيسية أبدًا بهذا الطريق.
      std::string fid = params->GetString("frameId").ToString();
      // REGRESSION (REDSR-01): معرّف الإطار الرئيسي قد
      // يتغير بتنقّل عابر للعمليات؛ اشتراط مجموعة فارغة
      // كان يترك الرئيسي الجديد لسؤال مالك لا يردّ
      // ومهلته، فيُعلَّق تبويبه وPOSTه معلّق في Fetch.
      // REGR-02 (مقاس بمجس 30 object): إطار object قد
      // يبدأ تنقّله قبل وصول frameAttached له تحت
      // الدفعة، فتعلّمه رئيسيًا فورًا كان يفتح حارس
      // object لنحو نصفها (OBJECT_FETCH_MAIN=31).
      // الحسم: أول رئيسي (لا معروف بعد) يُتعلَّم فورًا؛
      // إطار مجهول لاحق مرشّح مؤجل 500ms — object/iframe
      // يُرفق كابن خلالها فيُلغى، ورئيسي عابر للعمليات
      // لا يُرفق أبدًا فيُتعلَّم بعدها ويحلّ معلّقاته.
      // أثناء التأجيل طلب Fetch معلّق وبوابة
      // DEFERRED_FETCH تحمي التعليق (REDSR-01 باقٍ).
      // S900CR-13: نافذة التأجيل 3ث لا 500ms؛ تحت حمل
      // مشترك تأخر frameAttached لأجسام object عن
      // 500ms فتعلّمت رئيسية وتجاوزت قرار المالك
      // (owners=15/30 وtimeouts=0 مقاسًا عند المراجع).
      // 3ث = مهلة مالك Fetch نفسها، والرئيسي العابر
      // للعمليات له رمز مورد يعلّمه فورًا غالبًا.
      if (session.empty() && !fid.empty() &&
          !child_frame_ids_.count(fid) &&
          !main_frame_ids_.count(fid)) {
        if (main_frame_ids_.empty()) {
          LearnMainFrame(browser, fid, "frame-event");
        } else if (main_candidates_.insert(fid).second) {
          CefPostDelayedTask(
              TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ObjectFetchObserver> self,
                     CefRefPtr<CefBrowser> b, std::string fid) {
                    self->main_candidates_.erase(fid);
                    if (!self->child_frame_ids_.count(fid))
                      self->LearnMainFrame(b, fid,
                                           "frame-event-deferred");
                  },
                  CefRefPtr<ObjectFetchObserver>(this), browser, fid),
              3000);
        }
      }
      return true;
    }
    if (method == "Runtime.bindingCalled") {
      if (params->GetString("name").ToString() == binding_name_ &&
          worker_sessions_.count(session))
        DecideWorkerWebSocket(browser, session,
                              params->GetString("payload").ToString());
      return true;
    }
    if (method != "Fetch.requestPaused") return false;
    std::string request_id = params->GetString("requestId").ToString();
    auto request = params->GetDictionary("request");
    std::string url = request ? request->GetString("url").ToString() : "";
    std::string frame_id = params->GetString("frameId").ToString();
    if (request_id.empty() || frame_id.empty()) {
      if (!request_id.empty()) {
        auto answer = CefDictionaryValue::Create();
        answer->SetString("requestId", request_id);
        Send(browser, session, "Fetch.continueRequest", answer);
      }
      return true;
    }
    if (main_frame_ids_.count(frame_id)) {
      auto answer = CefDictionaryValue::Create();
      answer->SetString("requestId", request_id);
      Send(browser, session, "Fetch.continueRequest", answer);
      return true;
    }
    // TEAM14: رمز طلب رئيسي/favicon مؤكد من CEF برابطه
    // الدقيق (جلسة جذر وحدها) يُستهلك مرة ويعلّم
    // الرئيسي؛ object لا رمز له فيمضي لسؤال المالك.
    if (session.empty() && ConsumeToken(url)) {
      LearnMainFrame(browser, frame_id, "resource-token");
      auto answer = CefDictionaryValue::Create();
      answer->SetString("requestId", request_id);
      Send(browser, session, "Fetch.continueRequest", answer);
      return true;
    }
    // REGR-02: مالك إطار معروف من تنقّل سابق لنفس
    // الإطار لا يُسأل مجددًا؛ الكاش يُمسح عند انفصال
    // الإطار فلا يرث إطار جديد قرار مالك قديم.
    auto cached_owner = owner_cache_.find(frame_id);
    if (cached_owner != owner_cache_.end()) {
      Pending done;
      done.session = session;
      done.url = url;
      done.frame_id = frame_id;
      pending_[request_id] = done;
      Finish(browser, request_id, cached_owner->second);
      return true;
    }
    Pending pending;
    pending.session = session;
    pending.url = url;
    pending.frame_id = frame_id;
    pending_[request_id] = pending;
    auto owner_params = CefDictionaryValue::Create();
    owner_params->SetString("frameId", frame_id);
    int id = Send(browser, session, "DOM.getFrameOwner", owner_params);
    by_message_id_[id] = request_id;
    // مهلة أمان أخيرة: لا مستند معلّق أبدًا إن ضاع رد
    // DOM أو فات حدث/رمز الرئيسي. رد مالك object/embed
    // مقاس 10–80ms بلا حمل، لكن REGR-02 قاس 26/30
    // timeout بمهلة 1ث تحت حمل مشترك (30 object دفعة
    // واحدة × رحلتي DevTools مؤجلتين) فصار الفشل
    // المفتوح هو الغالب لا الحد الأخير. المهلة 3ث:
    // الرئيسي لا يدفعها (متعلَّم/رمز)، وثمنها تأخير
    // مستند إطار فرعي مجهول المالك حتى 3ث عند ضياع
    // الرد فقط، مقابل قرار حجب فعلي تحت الحمل. حدّ
    // فشل مفتوح معلن باقٍ بعدها (حارس setter
    // الديناميكي باقٍ).
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string rid) {
              if (self->pending_.count(rid)) {
                Log("OBJECT_FETCH_TIMEOUT",
                    rid.substr(0, 64) + " pending=" +
                        std::to_string(self->pending_.size()));
                self->Finish(b, rid, "");
              }
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, request_id),
        3000);
    return true;
  }

 private:
  struct Pending {
    std::string session;
    std::string url;
    std::string frame_id;
    int stage = 0;
  };

  // TEAM14: تعلّم معرّف الإطار الرئيسي وحلّ أي تعليق
  // مطابق فورًا؛ السجل عند أول تعلّم فقط وبطريقته.
  void LearnMainFrame(CefRefPtr<CefBrowser> browser,
                      const std::string& frame_id, const char* via) {
    if (frame_id.empty()) return;
    if (main_frame_ids_.size() >= 16 &&
        !main_frame_ids_.count(frame_id))
      main_frame_ids_.erase(main_frame_ids_.begin());
    if (main_frame_ids_.insert(frame_id).second)
      Log("OBJECT_FETCH_MAIN",
          "id=" + frame_id + " via=" + via);
    std::vector<std::string> done;
    for (auto& kv : pending_)
      if (kv.second.frame_id == frame_id) done.push_back(kv.first);
    for (auto& rid : done) Finish(browser, rid, "");
    AttachPendingIframes(browser);
  }
  void AttachIframeTarget(CefRefPtr<CefBrowser> browser,
                          const std::string& target_id) {
    auto attach = CefDictionaryValue::Create();
    attach->SetString("targetId", target_id);
    attach->SetBool("flatten", true);
    Send(browser, "", "Target.attachToTarget", attach);
  }
  void AttachPendingIframes(CefRefPtr<CefBrowser> browser) {
    std::vector<std::string> ready;
    for (auto& kv : pending_iframe_targets_)
      if (main_frame_ids_.count(kv.second) ||
          child_frame_ids_.count(kv.second))
        ready.push_back(kv.first);
    for (auto& target_id : ready) {
      pending_iframe_targets_.erase(target_id);
      AttachIframeTarget(browser, target_id);
    }
  }
  void PruneTokens() {
    auto now = std::chrono::steady_clock::now();
    main_request_tokens_.erase(
        std::remove_if(main_request_tokens_.begin(),
                       main_request_tokens_.end(),
                       [&](const auto& t) {
                         return now - t.second >
                                std::chrono::seconds(15);
                       }),
        main_request_tokens_.end());
  }
  bool ConsumeToken(const std::string& url) {
    PruneTokens();
    for (size_t i = 0; i < main_request_tokens_.size(); ++i) {
      if (main_request_tokens_[i].first == url) {
        main_request_tokens_.erase(main_request_tokens_.begin() +
                                   static_cast<long>(i));
        return true;
      }
    }
    return false;
  }
  // TEAM14: استئناف هدف موقوف عند البدء دائمًا؛ حارس
  // زمني 3ث يمنع تعليق عامل/إطار إن فات مسار الاستئناف.
  void ResumeTarget(CefRefPtr<CefBrowser> browser,
                    const std::string& session) {
    waiting_sessions_.erase(session);
    // Runtime.enable أولًا: بدونه لا يستأنف هدف iframe
    // عبر-الأصل الموقوف (كسر محفظة TEAM12 حيًا 16/30).
    Send(browser, session, "Runtime.enable",
         CefDictionaryValue::Create());
    Send(browser, session, "Runtime.runIfWaitingForDebugger",
         CefDictionaryValue::Create());
  }
  void ArmResumeWatchdog(CefRefPtr<CefBrowser> browser,
                         const std::string& session) {
    waiting_sessions_.insert(session);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string session) {
              if (self->waiting_sessions_.count(session)) {
                Log("OBJECT_FETCH_RESUME_WATCHDOG", session.substr(0, 8));
                self->ResumeTarget(b, session);
              }
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, session),
        3000);
  }
  // TEAM15-HOST: استطلاع إشارة جاهزية مكوّن عارض
  // PDF في جلسته: عنصر pdf-viewer وشريط أدواته
  // (#numPages عدد صفحات المستند الكلي) لا يعلن
  // عددًا قبل تحميل المستند في المكوّن. كل 500ms
  // حتى 120 محاولة (60ث) أو الإشارة؛ لا مؤقّت
  // جاهزية أعمى بعد الآن. الاستطلاع قراءة DOM
  // المكوّن فقط، بلا محتوى مستند يغادر الجلسة
  // (عدد صفحات وحالة عناصر فقط في السجل).
  void PollPdfViewer(CefRefPtr<CefBrowser> browser,
                     const std::string& session, int attempt) {
    if (!pdf_sessions_.count(session)) return;
    if (attempt > 120) {
      Log("PDF_VIEWER_PROBE_EXHAUSTED",
          "defect-pdf-viewer-ready-signal-not-seen attempts=120");
      return;
    }
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString(
        "expression",
        "(function(){try{"
        "var v=document.querySelector('pdf-viewer');"
        "var sr=v&&v.shadowRoot;"
        // مكوّنات متداخلة: pdf-toolbar ظلّه الخاص فيه
        // #numPages/#pageSelector، فالبحث عميق عبر
        // كل جذور الظل لا جذر pdf-viewer وحده.
        "function deep(root,s,d){if(!root||d>6)return null;"
        "try{var f=root.querySelector(s);if(f)return f;"
        "var all=root.querySelectorAll('*');"
        "for(var i=0;i<all.length;i++){if(all[i].shadowRoot){"
        "var r=deep(all[i].shadowRoot,s,d+1);if(r)return r;}}}"
        "catch(e){}return null}"
        "function q(s){return deep(sr,s,0)}"
        "var num=q('#numPages');var sel=q('#pageSelector');"
        "var plugin=q('#plugin')||document.querySelector('embed');"
        "var pages=0;"
        "if(num){var m=String(num.textContent).match(/[0-9]+/);"
        "if(m)pages=parseInt(m[0],10);}"
        "var tb=q('#toolbar');"
        "var txt='';try{if(tb&&tb.shadowRoot)txt="
        "tb.shadowRoot.textContent.replace(/\\s+/g,' ');}"
        "catch(e){}"
        // عدد الصفحات من المكوّن نفسه: نص شريط الأدوات
        // ‎/ N‎ أو خصائص العنصر أو مصغّرات الشريط
        // الجانبي؛ #numPages غائب في هذا البناء (مقاس).
        "if(!pages){var sm=txt.match(/(?:\\/|of)\\s*([0-9]+)/);"
        "if(sm)pages=parseInt(sm[1],10);}"
        "var pc='';try{pc=[v&&v.pageCount,v&&v.pageCount_,"
        "tb&&tb.pageCount,tb&&tb.pageCount_].join(',');}catch(e){}"
        "if(!pages){var pm=pc.match(/[1-9][0-9]*/);"
        "if(pm)pages=parseInt(pm[0],10);}"
                // TEAM16-RECORDING: الجاهزية تُحسم قبل مسح
        // المصغّرات العميق؛ كان deepAll يجوب كل عناصر
        // كل جذور الظل في كل استطلاع (500ms) ولو
        // العارض جاهزًا وعدد الصفحات معروفًا، فينافس
        // رسم PDF نفسه تحت الحمل خاصة بمستند كبير.
        // المصغّرات مصدر عدد أخير فقط بلا جاهزية/عدد.
        "var selval=sel?parseInt(sel.value,10):0;"
        "var ready=(selval>=1&&plugin&&plugin.type)?1:0;"
        "function deepAll(root,sel2,d,out){if(!root||d>6)return;"
        "try{root.querySelectorAll(sel2).forEach("
        "function(e){out.push(e)});"
        "root.querySelectorAll('*').forEach(function(e){"
        "if(e.shadowRoot)deepAll(e.shadowRoot,sel2,d+1,out)});}"
        "catch(e){}}"
        "var thumbs=[];"
        "if(!ready&&!pages){deepAll(sr,'pdf-thumbnail',0,thumbs);"
        "if(thumbs.length)pages=thumbs.length;}"
        "return 'pages='+pages+';ready='+ready+';viewer='+(v?1:0)+"
        "';shadow='+(sr?1:0)+"
        "';page='+(sel?String(sel.value):'')+"
        "';plugin='+(plugin?String(plugin.type):'')+"
        "';rs='+document.readyState+"
        "';loc='+location.protocol+"
        "';pc='+pc+';thumbs='+thumbs.length+"
        "';txt='+txt.slice(0,60);"
        "}catch(e){return 'pages=0;err='+e}})()");
    eval_params->SetBool("returnByValue", true);
    pdf_eval_ids_.insert(
        Send(browser, session, "Runtime.evaluate", eval_params));
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string session,
               int attempt) {
              // توقف بعد الإشارة: NotePdfViewerReady
              // يعلّم الجلسة جاهزة فيزيلها من الاستطلاع.
              if (self->pdf_ready_sessions_.count(session)) return;
              self->PollPdfViewer(b, session, attempt + 1);
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, session,
            attempt),
        // TEAM16-RECORDING: تراجع تدريجي تحت الحمل؛
        // 500ms أول 5ث ثم 1ث ثم 2ث، فلا ينافس
        // الاستطلاع رسم المستند البطيء أصلًا، وبوابة
        // الطباعة تؤجل بعيبها المعلن حتى الإشارة.
        attempt < 10 ? 500 : attempt < 30 ? 1000 : 2000);
  }
  // TEAM14: حارس websocket عامل مخصص. العامل موقوف قبل
  // سكربته؛ Runtime.addBinding قناة قرار غير متزامنة
  // للمضيف (قرار Rust نفسه بإعداد موقع الرئيسي وفلاتر
  // بروفايل النافذة، خاصة بمجلدها)، والمنشئ الملفوف
  // يعيد وكيلًا بواجهة WebSocket: المحجوب error/close
  // 1006 بلا مصافحة، والمسموح مقبس أصلي تُمرَّر أحداثه
  // وإرسالاته المعلّقة. حدود معلنة: قابل للكشف/العبث
  // من كود العامل نفسه كحارس الصفحة، إرسال قبل الفتح
  // يُصفّ بدل رمي الأصلي، ولا حارس لعامل مشترك/خدمة.
  void InstallWorkerGuard(CefRefPtr<CefBrowser> browser,
                          const std::string& session,
                          const std::string& worker_url) {
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : "";
    if (shell_ && fp.rfind("http", 0) == 0 &&
        !shell_->SiteShieldsFor(onyx::HostOf(fp)).enabled) {
      Log("WORKER_GUARD_SKIPPED",
          SafeUrlForLog(worker_url) + " shields=off");
      ResumeTarget(browser, session);
      return;
    }
    worker_sessions_.insert(session);
    Send(browser, session, "Runtime.enable",
         CefDictionaryValue::Create());
    auto binding = CefDictionaryValue::Create();
    binding->SetString("name", binding_name_);
    Send(browser, session, "Runtime.addBinding", binding);
    std::string js = WorkerGuardJs();
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString("expression", js);
    eval_params->SetBool("returnByValue", true);
    worker_eval_ids_.insert(
        Send(browser, session, "Runtime.evaluate", eval_params));
    Log("WORKER_GUARD_INSTALLED", SafeUrlForLog(worker_url));
    ResumeTarget(browser, session);
  }
  void DecideWorkerWebSocket(CefRefPtr<CefBrowser> browser,
                             const std::string& session,
                             const std::string& payload) {
    auto value = CefParseJSON(payload.data(), payload.size(),
                              JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) return;
    auto root = value->GetDictionary();
    std::string id = root->GetString("id").ToString();
    std::string url = root->GetString("url").ToString();
    bool id_ok = !id.empty() && id.size() <= 80 &&
                 id.find_first_not_of(
                     "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                     "0123456789_-") == std::string::npos;
    if (!id_ok) return;  // بلا رد: مهلة الوكيل تغلقه مغلقًا
    bool url_ok = url.size() <= 8192 &&
                  (url.rfind("ws://", 0) == 0 ||
                   url.rfind("wss://", 0) == 0);
    bool block = false;
    std::string host;
    bool third = false;
    if (url_ok && shell_) {
      std::string fp = browser && browser->GetMainFrame()
                           ? browser->GetMainFrame()->GetURL().ToString()
                           : "";
      if (fp.rfind("http", 0) == 0) {
        host = onyx::HostOf(fp);
        onyx::SiteShields site = shell_->SiteShieldsFor(host);
        if (site.enabled) {
          std::string custom = CustomFiltersTextFor(shell_->DataDir());
          std::vector<char> out(
              std::max<size_t>(url.size() + 1, 8192));
          char mime[128] = {0};
          char resource_name[256] = {0};
          int out_len = 0;
          int decision = onyx_shields_decide_full(
              url.c_str(), fp.c_str(), "websocket", site.ads,
              custom.c_str(), "GET", 1, out.data(),
              static_cast<int>(out.size()), &out_len, mime,
              static_cast<int>(sizeof(mime)), resource_name,
              static_cast<int>(sizeof(resource_name)));
          block = decision == 1 || decision == 4 || decision == -2;
          third = onyx::ThirdParty(url, fp);
        }
      }
    }
    if (block) {
      Log("BLOCKED", SafeUrlForLog(url) + " fp=" + host +
                         " type=websocket via=worker-guard");
      if (shell_) shell_->NoteBlocked(third, host, url);
    }
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString("expression", result_name_ + "('" + id +
                                             "'," +
                                             (block ? "1" : "0") + ")");
    Send(browser, session, "Runtime.evaluate", eval_params);
  }
  std::string WorkerGuardJs() {
    std::string js = R"JS((function(){try{
var NativeWS=self.WebSocket;
if(!NativeWS||self.__onyxWorkerGuard)return 'noguard';
self.__onyxWorkerGuard=1;
var pending={},seq=0;
self.__RESULT__=function(id,blocked){
  var f=pending[id]; if(f){delete pending[id]; f(blocked);}
};
function Guarded(url,protocols){
  var abs=null;
  try{abs=new URL(String(url),location.href).href;}catch(e){}
  if(!abs||!/^wss?:/i.test(abs)){
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  var me=this;
  this.url=abs;this.readyState=0;this.extensions='';
  this.protocol='';this.binaryType='blob';
  this._queue=[];this._queuedBytes=0;
  this._real=null;this._closePending=null;this._decided=false;
  var id='w'+(++seq)+'-'+Math.floor(Math.random()*1e15).toString(36)+
         Math.floor(Math.random()*1e15).toString(36);
  var timer=setTimeout(function(){
    if(pending[id]){delete pending[id];me._fail();}
  },15000);
  pending[id]=function(blocked){
    clearTimeout(timer);
    if(me._decided)return; me._decided=true;
    if(blocked||me._closePending){me._fail();return;}
    var real;
    try{
      real=protocols===undefined?new NativeWS(url)
                                :new NativeWS(url,protocols);
    }catch(e){me._fail();return;}
    me._real=real;me.url=real.url;
    try{real.binaryType=me.binaryType;}catch(e){}
    real.onopen=function(){
      me.readyState=1;me.protocol=real.protocol;
      me.extensions=real.extensions;
      var q=me._queue;me._queue=[];me._queuedBytes=0;
      for(var i=0;i<q.length;i++){try{real.send(q[i]);}catch(e){}}
      me._fire(new Event('open'));
    };
    real.onmessage=function(e){
      var ev;
      try{ev=new MessageEvent('message',{data:e.data,
        origin:e.origin,lastEventId:e.lastEventId});}
      catch(err){ev=e;}
      me._fire(ev);
    };
    real.onerror=function(){me._fire(new Event('error'));};
    real.onclose=function(e){
      me.readyState=3;
      var ev;
      try{ev=new CloseEvent('close',{code:e.code,
        reason:e.reason,wasClean:e.wasClean});}
      catch(err){ev=e;}
      me._fire(ev);
    };
  };
  try{self.__BINDING__(JSON.stringify({id:id,url:abs}));}
  catch(e){if(pending[id]){delete pending[id];clearTimeout(timer);
    pending[id]=null;me._decided=true;me._fail();}}
}
// لا سلسلة NativeWS.prototype: خصائصها الواصفة
// (readyState/onopen) ترمي على وكيل غير أصلي؛
// EventTarget يعطي مستمعين حقيقيين وهدف حدث صحيحًا،
// وinstanceof WebSocket كاذب حدّ معلن كحارس الصفحة.
Guarded.prototype=Object.create(EventTarget.prototype);
Guarded.prototype.constructor=Guarded;
Guarded.prototype._fail=function(){
  if(this.readyState===3)return;
  this.readyState=3;this._queue=[];this._queuedBytes=0;
  this._fire(new Event('error'));
  var ev;
  try{ev=new CloseEvent('close',{code:1006,wasClean:false});}
  catch(e){ev=new Event('close');}
  this._fire(ev);
};
Guarded.prototype._fire=function(ev){
  var h=this['on'+ev.type];
  if(typeof h==='function'){try{h.call(this,ev);}catch(e){}}
  try{this.dispatchEvent(ev);}catch(e){}
};
Guarded.prototype.send=function(data){
  if(this.readyState===1&&this._real){this._real.send(data);return;}
  if(this.readyState===0){
    this._queue.push(data);
    this._queuedBytes+=typeof data==='string'?data.length:
      (data&&data.byteLength)||(data&&data.size)||0;
    return;
  }
  throw new DOMException('WebSocket is not open','InvalidStateError');
};
Guarded.prototype.close=function(code,reason){
  if(this.readyState===3)return;
  if(this._real){this.readyState=2;this._real.close(code,reason);}
  else{this._closePending=[code,reason];this.readyState=2;}
};
Object.defineProperty(Guarded.prototype,'bufferedAmount',{
  get:function(){
    return this._queuedBytes+
      (this._real?this._real.bufferedAmount:0);
  }});
['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k,i){
  Guarded[k]=i;Guarded.prototype[k]=i;
});
self.WebSocket=Guarded;
return 'installed';
}catch(e){return 'err:'+e}})())JS";
    auto replace_all = [](std::string& text, const std::string& from,
                          const std::string& to) {
      size_t pos = 0;
      while ((pos = text.find(from, pos)) != std::string::npos) {
        text.replace(pos, from.size(), to);
        pos += to.size();
      }
    };
    replace_all(js, "__BINDING__", binding_name_);
    replace_all(js, "__RESULT__", result_name_);
    return js;
  }
  void Finish(CefRefPtr<CefBrowser> browser, const std::string& request_id,
              const std::string& owner) {
    auto it = pending_.find(request_id);
    if (it == pending_.end()) return;
    Pending pending = it->second;
    pending_.erase(it);
    if (!owner.empty() && !pending.frame_id.empty()) {
      if (owner_cache_.size() >= 256) owner_cache_.clear();
      owner_cache_[pending.frame_id] = owner;
    }
    bool block = false;
    std::string host;
    bool third = false;
    if ((owner == "OBJECT" || owner == "EMBED") && shell_) {
      std::string fp = browser && browser->GetMainFrame()
                           ? browser->GetMainFrame()->GetURL().ToString()
                           : pending.url;
      if (fp.empty() || fp.rfind("data:", 0) == 0) fp = pending.url;
      host = onyx::HostOf(fp);
      onyx::SiteShields site = shell_->SiteShieldsFor(host);
      if (site.enabled) {
        std::string custom = CustomFiltersTextFor(shell_->DataDir());
        std::vector<char> out(
            std::max<size_t>(pending.url.size() + 1, 8192));
        char mime[128] = {0};
        char resource_name[256] = {0};
        int out_len = 0;
        int decision = onyx_shields_decide_full(
            pending.url.c_str(), fp.c_str(), "object", site.ads,
            custom.c_str(), "GET", 1, out.data(),
            static_cast<int>(out.size()), &out_len, mime,
            static_cast<int>(sizeof(mime)), resource_name,
            static_cast<int>(sizeof(resource_name)));
        block = decision == 1 || decision == 4 || decision == -2;
        third = onyx::ThirdParty(pending.url, fp);
      }
      Log("OBJECT_FETCH_OWNER",
          SafeUrlForLog(pending.url) + " owner=" + owner +
              (block ? " block=1" : " block=0"));
    }
    auto answer = CefDictionaryValue::Create();
    answer->SetString("requestId", request_id);
    if (block) {
      answer->SetString("errorReason", "BlockedByClient");
      Send(browser, pending.session, "Fetch.failRequest", answer);
      Log("BLOCKED", SafeUrlForLog(pending.url) + " fp=" + host +
                         " type=object via=devtools-fetch");
      if (shell_) shell_->NoteBlocked(third, host, pending.url);
    } else {
      Send(browser, pending.session, "Fetch.continueRequest", answer);
    }
  }
  static CefRefPtr<CefDictionaryValue> AutoAttachParams() {
    auto params = CefDictionaryValue::Create();
    params->SetBool("autoAttach", true);
    // TEAM14: إيقاف عند البدء للعامل المخصص وحده
    // (filter) حتى يُركَّب حارسه قبل سكربته؛ بقية
    // الأهداف لا تُرفق تلقائيًا ولا تُوقَف (iframe
    // يدويًا أعلاه، وpage بمتصفحه ومراقبه الخاص).
    params->SetBool("waitForDebuggerOnStart", true);
    params->SetBool("flatten", true);
    auto filter = CefListValue::Create();
    auto worker = CefDictionaryValue::Create();
    worker->SetString("type", "worker");
    worker->SetBool("exclude", false);
    filter->SetDictionary(0, worker);
    auto rest = CefDictionaryValue::Create();
    rest->SetBool("exclude", true);
    filter->SetDictionary(1, rest);
    params->SetList("filter", filter);
    return params;
  }
  static CefRefPtr<CefDictionaryValue> FetchParams() {
    auto patterns = CefListValue::Create();
    const char* specs[][2] = {{"http://*", "Document"},
                              {"https://*", "Document"},
                              {"http://*", "Other"},
                              {"https://*", "Other"}};
    int i = 0;
    for (auto& spec : specs) {
      auto pattern = CefDictionaryValue::Create();
      pattern->SetString("urlPattern", spec[0]);
      pattern->SetString("resourceType", spec[1]);
      pattern->SetString("requestStage", "Request");
      patterns->SetDictionary(i++, pattern);
    }
    auto params = CefDictionaryValue::Create();
    params->SetList("patterns", patterns);
    return params;
  }
  int Send(CefRefPtr<CefBrowser> browser, const std::string& session,
           const std::string& method,
           CefRefPtr<CefDictionaryValue> params) {
    int id = next_id_++;
    if (!browser || !browser->GetHost()) return id;
    auto root = CefDictionaryValue::Create();
    root->SetInt("id", id);
    root->SetString("method", method);
    root->SetDictionary("params", params);
    if (!session.empty()) root->SetString("sessionId", session);
    auto value = CefValue::Create();
    value->SetDictionary(root);
    std::string json =
        CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
    if (in_message_) {
      // REDSR-02: لا إرسال متزامن داخل إشعار المراقبين؛
      // مهمة UI التالية بترتيب الإرسالات نفسه، والمعرّف
      // محجوز الآن فلا تختلط الردود.
      CefPostTask(TID_UI,
                  base::BindOnce(
                      [](CefRefPtr<CefBrowser> b, std::string j) {
                        if (b && b->GetHost())
                          b->GetHost()->SendDevToolsMessage(j.data(),
                                                            j.size());
                      },
                      browser, json));
    } else {
      browser->GetHost()->SendDevToolsMessage(json.data(), json.size());
    }
    return id;
  }

  ShellWindow* shell_;
  bool in_message_ = false;  // REDSR-02
  int next_id_ = 2000;
  std::map<std::string, Pending> pending_;
  std::map<std::string, std::string> owner_cache_;  // REGR-02
  std::map<int, std::string> by_message_id_;
  std::set<int> frame_tree_msg_ids_;
  std::set<std::string> main_frame_ids_;
  // TEAM14
  std::set<std::string> child_frame_ids_;
  std::set<std::string> main_candidates_;  // REGR-02
  std::vector<std::pair<std::string,
                        std::chrono::steady_clock::time_point>>
      main_request_tokens_;
  std::set<std::string> worker_sessions_;
  std::set<std::string> waiting_sessions_;
  std::set<int> worker_eval_ids_;
  // TEAM15-HOST: جلسات مكوّن عارض PDF واستطلاعها.
  std::set<std::string> pdf_sessions_;
  std::set<std::string> pdf_ready_sessions_;
  std::set<int> pdf_eval_ids_;
  std::string last_pdf_probe_;
  std::map<std::string, std::string> pending_iframe_targets_;
  std::string binding_name_;
  std::string result_name_;
  IMPLEMENT_REFCOUNTING(ObjectFetchObserver);
};

void ShellClient::EnableObjectFetch(CefRefPtr<CefBrowser> browser) {
  if (!browser || !browser->GetHost()) return;
  int id = browser->GetIdentifier();
  CefRefPtr<ObjectFetchObserver> observer;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    if (object_fetch_.count(id)) return;
    observer = new ObjectFetchObserver(shell_);
    auto registration =
        browser->GetHost()->AddDevToolsMessageObserver(observer);
    object_fetch_[id] = {registration, observer};
  }
  observer->Enable(browser);
}
void ShellClient::DisableObjectFetch(CefRefPtr<CefBrowser> browser) {
  if (!browser) return;
  std::pair<CefRefPtr<CefRegistration>,
            CefRefPtr<CefDevToolsMessageObserver>>
      gone;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser->GetIdentifier());
    if (it == object_fetch_.end()) return;
    gone = it->second;
    object_fetch_.erase(it);
  }
  // REGRESSION (REDSR-02): هدم CefRegistration يزيل
  // المراقب من قائمة مراقبي Chromium؛ OnBeforeClose قد
  // يصل أثناء إشعار تلك القائمة (إغلاق/انفصال هدف)
  // فالإزالة المتزامنة تعيد دخولها (Check failed
  // observer_list.h:181، مقاس عند إغلاق كل متصفح).
  // الهدم مؤجل لمهمة UI التالية بعد انفضاض الإشعار؛
  // عند إيقاف العملية يموت مع العميل على أي حال.
  CefPostTask(TID_UI, base::BindOnce(
                          [](std::pair<CefRefPtr<CefRegistration>,
                                       CefRefPtr<
                                           CefDevToolsMessageObserver>>
                                 keep_alive) {},
                          gone));
}
int ShellClient::ObjectFetchPending(int browser_id) {
  CefRefPtr<CefDevToolsMessageObserver> found;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser_id);
    if (it != object_fetch_.end()) found = it->second.second;
  }
  if (!found) return 0;
  return CefRefPtr<ObjectFetchObserver>(
             static_cast<ObjectFetchObserver*>(found.get()))
      ->PendingCount();
}
void ShellClient::NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                                       const std::string& url) {
  if (!browser) return;
  CefRefPtr<CefDevToolsMessageObserver> found;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser->GetIdentifier());
    if (it != object_fetch_.end()) found = it->second.second;
  }
  if (!found) return;
  auto observer =
      CefRefPtr<ObjectFetchObserver>(
          static_cast<ObjectFetchObserver*>(found.get()));
  CefPostTask(TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ObjectFetchObserver> self,
                     CefRefPtr<CefBrowser> b, std::string u) {
                    self->NoteMainFrameRequest(b, u);
                  },
                  observer, browser, url));
}



// عميل جلب مرحلة 7 عبر شبكة Chromium (TLS/وكيل البروفايل).
// يُنشأ فقط من فعل داخلي للمستخدم وبمواصفة Rust؛ لا سجل
// للرابط الكامل ولا للترويسات ولا للجسم.
class Stage7FetchClient : public CefURLRequestClient {
 public:
  Stage7FetchClient(CefRefPtr<ShellWindow> shell, std::string ingest_kind,
                    std::string meta, int browser_id, std::string page)
      : shell_(shell),
        ingest_kind_(std::move(ingest_kind)),
        meta_(std::move(meta)),
        browser_id_(browser_id),
        page_(std::move(page)) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    int status = 0;
    if (auto response = request->GetResponse())
      status = response->GetStatus();
    if (request->GetRequestStatus() != UR_SUCCESS && status == 0)
      status = 0;
    shell_->FetchDone(ingest_kind_,
                      meta_ + (truncated_ ? "&truncated=1" : ""), status,
                      body_, browser_id_, page_);
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (4u << 20)) truncated_ = true;
    if (body_.size() < (4u << 20))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (4u << 20) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;  // لا اعتماد شبكة صامت
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  std::string ingest_kind_, meta_, page_, body_;
  bool truncated_ = false;
  int browser_id_;
  IMPLEMENT_REFCOUNTING(Stage7FetchClient);
};

// جلب favicon عبر شبكة Chromium بسياق طلب النافذة نفسه
// (خاصة معزولة)، حد 256KB، بلا سجل للرابط الكامل.
class FaviconFetchClient : public CefURLRequestClient {
 public:
  FaviconFetchClient(CefRefPtr<ShellWindow> shell, int browser_id,
                     std::string page_url)
      : shell_(shell), browser_id_(browser_id),
        page_url_(std::move(page_url)) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    int status = 0;
    if (auto response = request->GetResponse()) status = response->GetStatus();
    shell_->FaviconFetched(browser_id_, page_url_, status, body_, truncated_);
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (256u << 10)) truncated_ = true;
    if (body_.size() < (256u << 10))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (256u << 10) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  int browser_id_;
  std::string page_url_, body_;
  bool truncated_ = false;
  IMPLEMENT_REFCOUNTING(FaviconFetchClient);
};

static CefRefPtr<CefImage> MakeFaviconImage(const std::string& bytes) {
  auto image = CefImage::CreateImage();
  bool ok = false;
  if (bytes.size() > 3 && static_cast<unsigned char>(bytes[0]) == 0xff &&
      static_cast<unsigned char>(bytes[1]) == 0xd8) {
    ok = image->AddJPEG(1.0f, bytes.data(), bytes.size());
  } else {
    // مقياس يجعل العرض 16 DIP مهما كان حجم PNG الأصلي.
    float scale = 1.0f;
    if (bytes.size() >= 24 && bytes.compare(12, 4, "IHDR") == 0) {
      uint32_t w = (static_cast<unsigned char>(bytes[16]) << 24) |
                   (static_cast<unsigned char>(bytes[17]) << 16) |
                   (static_cast<unsigned char>(bytes[18]) << 8) |
                   static_cast<unsigned char>(bytes[19]);
      if (w >= 8 && w <= 512) scale = w / 16.0f;
    }
    ok = image->AddPNG(scale, bytes.data(), bytes.size());
  }
  return ok && !image->IsEmpty() ? image : nullptr;
}

// VIS2FR-01: favicon المنظّم (PNG/JPEG) كـdata URI
// لجسر كروم HTML الظاهر؛ بلا هذا كان المعيّن مكانه.
static std::string FaviconDataUri(const std::string& bytes) {
  static const char* kB64 =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out = (bytes.size() > 3 &&
                     static_cast<unsigned char>(bytes[0]) == 0xff &&
                     static_cast<unsigned char>(bytes[1]) == 0xd8)
                        ? "data:image/jpeg;base64,"
                        : "data:image/png;base64,";
  for (size_t i = 0; i < bytes.size(); i += 3) {
    unsigned v = static_cast<unsigned char>(bytes[i]) << 16;
    int rem = static_cast<int>(bytes.size() - i);
    if (rem > 1) v |= static_cast<unsigned char>(bytes[i + 1]) << 8;
    if (rem > 2) v |= static_cast<unsigned char>(bytes[i + 2]);
    out += kB64[(v >> 18) & 63];
    out += kB64[(v >> 12) & 63];
    out += rem > 1 ? kB64[(v >> 6) & 63] : '=';
    out += rem > 2 ? kB64[v & 63] : '=';
  }
  return out;
}

onyx::SiteShields ShellWindow::SiteShieldsFor(const std::string& host) {
  if (private_window_) {
    auto it = private_sites_.find(host);
    if (it != private_sites_.end()) return it->second;
    // TEAM8-TF04 إغلاق حي: موقع لم يُضبط في الخاصة
    // يأخذ افتراضيات بروفايلها المؤقت (كما يقرأها
    // العارض من ملفها)، لا استثناء/افتراض العادية —
    // وإلا حكم بروفايل العادية حجبَ الخاصة بينما
    // حقنها بافتراضياتها فتناقض المساران.
    return onyx::SiteShields{};
  }
  return g_profile.ForHost(host);
}

void ShellWindow::ExtractActivePage(const std::string& kind,
                                    const std::string& open_page) {
  Tab* tab = ActiveTab();
  auto browser = ActiveBrowser();
  // S7-01: media-state قراءة حالة مشغل Playlist الداخلي
  // فقط (currentTime/paused) لإثبات تقدم التشغيل فعليًا؛
  // بقية الأنواع من صفحات ويب http كما كانت.
  bool media_state = kind == "media-state" && tab &&
                     tab->url == "onyx://playlist";
  if (!tab || !browser ||
      (tab->url.rfind("http", 0) != 0 && !media_state)) {
    Log("EXTRACT_REJECTED", kind);
    return;
  }
  int nonce = ++extract_nonce_;
  pending_extract_[browser->GetIdentifier()] = {kind + "|" + open_page, nonce};
  auto msg = CefProcessMessage::Create("onyx-extract");
  msg->GetArgumentList()->SetString(0, kind);
  msg->GetArgumentList()->SetInt(1, nonce);
  browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
  Log("EXTRACT_START", kind);
}

bool ShellWindow::HandleExtractResult(int browser_id, const std::string& kind,
                                      int nonce,
                                      const std::string& payload) {
  auto it = pending_extract_.find(browser_id);
  if (it == pending_extract_.end() || it->second.second != nonce ||
      it->second.first.rfind(kind + "|", 0) != 0) {
    Log("EXTRACT_RESULT_IGNORED", kind);
    return true;
  }
  std::string open_page = it->second.first.substr(kind.size() + 1);
  pending_extract_.erase(it);
  if (kind == "media-state") {
    // الحمولة أعداد ورابط بلا query (ينزعها الـrenderer).
    Log("MEDIA_STATE", payload);
    return true;
  }
  if (kind == "scroll-state") {
    // TABSTATE إثبات: تمرير فعلي + مسار بلا query.
    Log("SCROLL_STATE", payload);
    return true;
  }
  int i = TabIndexForBrowser(browser_id);
  std::string meta = "url=" + UrlEncode(i >= 0 ? tabs_[i].url : "") +
                     "&title=" + UrlEncode(i >= 0 ? tabs_[i].title : "");
  Stage7Ingest(kind, DataDir(), meta, payload);
  OpenTab("onyx://" + open_page, true);
  return true;
}

void ShellWindow::StartStage7Fetch(const std::string& page,
                                   const std::string& query, int browser_id) {
  // C6-FIX-HOST (عقد C6-FIX-S67): لا جلب بعد فعل سر ولا
  // بـquery تحمل بارامتر سر، ولو رفض Rust التنفيذ من
  // GET؛ نقطة خنق واحدة لكل المستدعين، ولا تُسجَّل query.
  {
    auto params = onyx::QueryParams("onyx://" + page + "?" + query);
    std::string action = params.count("action") ? params["action"] : "";
    bool secret_action =
        ((page == "translate" || page == "leo") && action == "save-config") ||
        (page == "sync" && (action == "export" || action == "import"));
    bool secret_param = false;
    for (const char* name :
         {"master", "password", "passwd", "pwd", "passphrase", "key",
          "api_key", "apikey", "private_key", "seed", "sync_code_hex"})
      secret_param = secret_param || params.count(name) > 0;
    if (secret_action || secret_param) {
      Log("STAGE7_FETCH_SKIPPED_SECRET", page);
      return;
    }
  }
  std::string all = Stage7FetchSpec(page, query, DataDir());
  if (all.empty()) return;
  // S7-02: مواصفات قطع متعددة (ترجمة طويلة) تُنفذ متسلسلة.
  std::vector<std::string> specs;
  size_t pos = 0;
  while (pos < all.size()) {
    size_t sep = all.find("\n===\n", pos);
    if (sep == std::string::npos) {
      specs.push_back(all.substr(pos));
      break;
    }
    specs.push_back(all.substr(pos, sep - pos + 1));
    pos = sep + 5;
  }
  for (size_t i = 0; i < specs.size(); ++i)
    fetch_queue_.push_back({specs[i], page, query, browser_id,
                            static_cast<int>(i),
                            static_cast<int>(specs.size())});
  if (specs.size() > 1)
    Log("STAGE7_FETCH_CHUNKS", page + " total=" + std::to_string(specs.size()));
  StartNextStage7Fetch();
}

void ShellWindow::StartNextStage7Fetch() {
  if (fetch_queue_.empty()) return;
  PendingFetch next = fetch_queue_.front();
  fetch_queue_.erase(fetch_queue_.begin());
  const std::string& spec = next.spec;
  const std::string& page = next.page;
  const std::string& query = next.query;
  int browser_id = next.browser_id;
  // تحليل مواصفة Rust: سطر طريقة/رابط، H ترويسات، B جسم.
  std::string method, url, body;
  CefRequest::HeaderMap headers;
  size_t pos = 0;
  while (pos < spec.size()) {
    size_t nl = spec.find('\n', pos);
    std::string line = spec.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? spec.size() : nl + 1;
    std::vector<std::string> f;
    size_t start = 0;
    while (true) {
      size_t tab = line.find('\t', start);
      if (tab == std::string::npos) {
        f.push_back(UnescField7(line.substr(start)));
        break;
      }
      f.push_back(UnescField7(line.substr(start, tab - start)));
      start = tab + 1;
    }
    if (f.size() == 2 && method.empty()) {
      method = f[0];
      url = f[1];
    } else if (f.size() == 3 && f[0] == "H") {
      headers.insert({f[1], f[2]});
    } else if (f.size() == 2 && f[0] == "B") {
      body = f[1];
    }
  }
  if (url.empty()) return;
  auto params = onyx::QueryParams("onyx://" + page + "?" + query);
  std::string ingest_kind, meta;
  if (page == "news") {
    ingest_kind = "news-feed";
    meta = "feed=" + UrlEncode(params.count("feed") ? params["feed"] : "");
  } else if (page == "translate") {
    ingest_kind = "translate-service";
    meta = "chunk=" + std::to_string(next.chunk) +
           "&total=" + std::to_string(next.total);
  } else if (page == "leo") {
    ingest_kind = "leo-service";
  } else {
    return;
  }
  auto request = CefRequest::Create();
  request->SetURL(url);
  request->SetMethod(method.empty() ? "GET" : method);
  if (!headers.empty()) request->SetHeaderMap(headers);
  if (!body.empty()) {
    auto post = CefPostData::Create();
    auto element = CefPostDataElement::Create();
    element->SetToBytes(body.size(), body.data());
    post->AddElement(element);
    request->SetPostData(post);
  }
  auto client = new Stage7FetchClient(CefRefPtr<ShellWindow>(this),
                                      ingest_kind, meta, browser_id, page);
  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    fetches_.push_back(fetch);
    Log("STAGE7_FETCH_START", page);
  } else {
    Log("STAGE7_FETCH_CREATE_FAILED", page);
  }
}

void ShellWindow::FetchDone(const std::string& ingest_kind,
                            const std::string& meta, int status,
                            const std::string& body, int browser_id,
                            const std::string& page) {
  std::string full_meta = meta + (meta.empty() ? "" : "&") +
                          "status=" + std::to_string(status);
  Stage7Ingest(ingest_kind, DataDir(), full_meta, body);
  if (!fetch_queue_.empty()) {
    StartNextStage7Fetch();
    return;
  }
  int i = TabIndexForBrowser(browser_id);
  if (i >= 0) {
    LoadIntoTab(tabs_[i], "onyx://" + page);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
  }
}

CefRefPtr<CefLabelButton> ShellWindow::MakeButton(const std::string& text,
                                                  int id, int width,
                                                  cef_color_t bg,
                                                  cef_color_t fg) {
  auto btn = CefLabelButton::CreateLabelButton(this, text);
  btn->SetID(id);
  btn->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22: بلا إطار ثيم
  btn->SetBackgroundColor(bg);
  // TEAM10: سبب بياض الأزرار كان PrimaryBackground
  // الفاتح في الثيم (THEME_PROBE)، لا InkDrop.
  btn->SetEnabledTextColors(fg);
  btn->SetMinimumSize(CefSize(width, layout::kTabHeight));
  btn->SetMaximumSize(CefSize(width, layout::kTabHeight));
  btn->SetFontList("sans-serif, 15px"); // TEAM26
  return btn;
}

CefRefPtr<CefLabelButton> ShellWindow::MakeIconButton(
    icon::Kind ic, int id, const std::string& name, cef_color_t fg, int width,
    int height, int icon_size, const std::string& text) {
  auto btn = CefLabelButton::CreateLabelButton(this, text);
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

CefRefPtr<CefLabelButton> ShellWindow::MakeChromeIconButton(
    icon::Kind ic, int id, const std::string& name, cef_color_t fg, int width,
    int height, int glyph, cef_color_t bg, cef_color_t hover_fill,
    cef_color_t outline, cef_color_t grad_bottom) {
  auto btn = CefLabelButton::CreateLabelButton(this, "");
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

size_t ShellWindow::PinnedCount() const {
  size_t n = 0;
  while (n < tabs_.size() && tabs_[n].pinned) ++n;
  return n;
}

// حبة تبويب كما Brave: لوحة عائمة (نشط أبيض بهويتنا ونص أسود،
// غير نشط سطح داكن ونص ثانوي)، أيقونة موقع 16، عنوان، إغلاق.
// المثبت أيقونة فقط بعرض 40 ودبوس بدل الإغلاق.
CefRefPtr<CefPanel> ShellWindow::MakeTabPill(size_t index, int width,
                                             bool vertical) {
  bool active = index == active_;
  Tab& tab = tabs_[index];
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
      (index + 1 == active_) || (index > 0 && index - 1 == active_);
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
  auto fav = CefLabelButton::CreateLabelButton(this, "");
  fav->SetID(kBtnTabBase + static_cast<int>(index));
  fav->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  fav->SetBackgroundColor(row_bg);
  fav->SetMinimumSize(CefSize(vertical ? 20 : 40, row_h));
  fav->SetMaximumSize(CefSize(vertical ? 20 : 40, row_h));
  fav->SetAccessibleName((Rtl() ? "أيقونة تبويب: " : "Tab icon: ") +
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
  if (title == "New Tab" && Rtl()) title = "تبويب جديد";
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
  auto btn = MakeButton("", kBtnTabBase + static_cast<int>(index),
                        title_w, row_bg, fg);
  {
    auto title_normal = icon::MakeTextImage(
        title, title_w, row_h, fg, row_bg, Rtl(),
        vertical ? 13 : design::kTabTitlePx,
        -1, 0, 0, 0, 0, false, row_grad);
    auto title_hover = icon::MakeTextImage(
        title, title_w, row_h, fg, active ? row_bg : hover_bg, Rtl(),
        vertical ? 13 : design::kTabTitlePx);
    btn->SetImage(CEF_BUTTON_STATE_NORMAL, title_normal);
    btn->SetImage(CEF_BUTTON_STATE_HOVERED, title_hover);
    btn->SetImage(CEF_BUTTON_STATE_PRESSED, title_hover);
    if (!active)
      pill_btn_images_[index].push_back({btn, title_normal, title_hover});
  }
  btn->SetMinimumSize(CefSize(title_w, row_h));
  btn->SetMaximumSize(CefSize(title_w, row_h));
  btn->SetHorizontalAlignment(Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                    : CEF_HORIZONTAL_ALIGNMENT_LEFT);
  btn->SetAccessibleName(
      tab.suspended
          ? (Rtl() ? "تبويب معلَّق (إغلاق عرض بلا وعد تحرير ذاكرة)، فعّله للاستئناف: " + tab.title
                   : "Suspended tab (view closed, no memory-freeing promise), activate to resume: " + tab.title)
          : tab.title);
  tabs_[index].button = btn;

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
            ? (Rtl() ? "تبويب مثبت" : "Pinned tab")
            : (Rtl() ? "إغلاق التبويب" : "Close tab");
    close = MakeChromeIconButton(close_ic, close_id, close_name, fg, close_w,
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
  tabs_[index].close_button = close;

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
  if (Rtl()) std::reverse(parts.begin(), parts.end());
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
      auto c = CefLabelButton::CreateLabelButton(this, "");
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
  tab_pills_.push_back({index, pill});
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

void ShellWindow::RebuildBookmarksBar() {
  if (!bookmarks_bar_) return;
  // بصمة محتوى لا عدد فقط: تحرير عنوان بنفس العدد يظهر.
  size_t sig = g_profile.shortcuts.size();
  for (auto& sc : g_profile.shortcuts) {
    for (char c : sc.first + sc.second)
      sig = sig * 131 + static_cast<unsigned char>(c);
  }
  if (bookmarks_built_count_ == sig) return;
  bookmarks_built_count_ = sig;
  bookmarks_bar_->RemoveAllChildViews();
  std::vector<CefRefPtr<CefView>> views;
  for (size_t i = 0; i < g_profile.shortcuts.size() && i < 12; ++i) {
    // TEAM11: عرض على قدر العنوان لا 110 ثابتة تترك
    // فجوات/تزحم، وبلاطة حرف الموقع بدل أيقونة كرة
    // عامة (Brave: favicon+عنوان؛ الحرف بديل معلن).
    int w = std::clamp(
        52 + 8 * static_cast<int>(g_profile.shortcuts[i].first.size()),
        72, 170);
    auto b = MakeIconButton(icon::kGlobe,
                            kBtnBookmarkBase + static_cast<int>(i),
                            g_profile.shortcuts[i].first,
                            color::kCream, w,
                            28, 16, g_profile.shortcuts[i].first);
    char letter = g_profile.shortcuts[i].first.empty()
                      ? '?'
                      : g_profile.shortcuts[i].first[0];
    auto tile = icon::SiteTile(letter, 16, false);
    b->SetImage(CEF_BUTTON_STATE_NORMAL, tile);
    b->SetImage(CEF_BUTTON_STATE_HOVERED, tile);
    b->SetImage(CEF_BUTTON_STATE_PRESSED, tile);
    b->SetBackgroundColor(color::kToolbar);
    b->SetHorizontalAlignment(Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                    : CEF_HORIZONTAL_ALIGNMENT_LEFT);
    views.push_back(b);
  }
  // TEAM11: فاصل مرن في نهاية الاتجاه فيبدأ الشريط من
  // بداية الاتجاه (يمينًا في RTL) لا ملتصقًا باليسار.
  auto spacer = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, color::kToolbar));
  spacer->SetBackgroundColor(color::kToolbar);
  views.push_back(spacer);
  if (Rtl()) std::reverse(views.begin(), views.end());
  for (auto& v : views) bookmarks_bar_->AddChildView(v);
  if (auto layout_ptr = bookmarks_bar_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
}

// TEAM17: إظهار/إخفاء أزرار التولبار الاختيارية
// ببتات Rust (brave_layout::toolbar_cluster) حتى لا
// يُقصّ العنوان/القائمة في RTL الضيّق؛ الأساسي
// (رجوع/تقدم/تحديث/عنوان/عدّاد/جانبي/قائمة) لا يختفي.
void ShellWindow::ApplyToolbarCluster(int window_width) {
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

void ShellWindow::RebuildSidebar() {
  if (!sidebar_rail_) return;
  sidebar_rail_->RemoveAllChildViews();
  // TEAM18-SIDEBAR/TEAM19: سكة الصورة المعتمدة يسارًا
  // تحت التولبار: فوق إشارات/إضافات/صفحات ثم فاصل ثم
  // +، وتحت سجل/تنزيلات/قراءة/إعدادات. زر 42x32
  // بعرض السكة كاملًا مراكزه كل 40 وأيقونة 24 رسمها
  // 16-17 كريمية؛ أول مركز 24 من أعلى السكة وآخره 24
  // من أسفلها كما الصورة (113.5 و731 عند 756).
  // TEAM19: خلفية كل عنصر شريحة زجاج من صورة NTP
  // نفسها عند موضعه الرأسي (شفافية الصورة المعتمدة)
  // لا صلب #282118؛ الفواصل/المسافة عناصر زجاجية أيضًا
  // فلا خطوط صلبة، والمرور مربع أفتح مدوّر الحواف.
  struct Item { icon::Kind ic; const char* ar; const char* en; };
  static const Item kItems[] = {
      {icon::kBookmark, "الإشارات", "Bookmarks"},
      {icon::kPuzzle, "الإضافات", "Extensions"},
      {icon::kPages, "قائمة التشغيل", "Playlist"},
  };
  static const Item kBottom[] = {
      {icon::kHistory, "السجل", "History"},
      {icon::kTrayDownload, "التنزيلات", "Downloads"},
      {icon::kReader, "وضع القراءة", "Speedreader"},
      {icon::kGear, "الإعدادات", "Settings"},
  };
  const int rail_h = std::max(200, g_opt.height - layout::kChromeUiHeight);
  int page_index = 0;
  int cursor = 0;  // y الحالي داخل السكة
  auto glass_btn = [&](int h, bool sep_line = false) {
    auto b = CefLabelButton::CreateLabelButton(this, "");
    b->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
    b->SetID(kBtnSidebarGlass);
    b->SetMinimumSize(CefSize(layout::kSidebarWidth, h));
    b->SetMaximumSize(CefSize(layout::kSidebarWidth, h));
    b->SetBackgroundColor(color::kSidebarBg);
    auto img = icon::SidebarGlassImage(layout::kSidebarWidth, h, cursor,
                                       rail_h, 0, sep_line);
    b->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    b->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    b->SetImage(CEF_BUTTON_STATE_PRESSED, img);
    sidebar_rail_->AddChildView(b);
    cursor += h;
    return b;
  };
  auto gap = [&]() { glass_btn(8); };
  auto add_item = [&](const Item& item, int id_override = -1) {
    auto btn = MakeIconButton(
        item.ic,
        id_override >= 0 ? id_override : kBtnSidebarBase + page_index++,
                              Rtl() ? item.ar : item.en,
                              color::kSidebarIcon, layout::kSidebarWidth,
                              layout::kSidebarButton, layout::kSidebarIcon);
    // صورة 42x42 في زر 42x32 تُقصّ 5px من كل جهة رأسيًا،
    // فإزاحة الزجاج -5 لاتصال الصورة بلا قفزة.
    auto img = icon::Make(item.ic, layout::kSidebarWidth,
                          color::kSidebarIcon, 0, layout::kSidebarIcon,
                          cursor - 5, rail_h);
    auto hover = icon::Make(item.ic, layout::kSidebarWidth,
                            color::kSidebarIcon, 0, layout::kSidebarIcon,
                            cursor - 5, rail_h, true);
    btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    btn->SetImage(CEF_BUTTON_STATE_HOVERED, hover);
    btn->SetImage(CEF_BUTTON_STATE_PRESSED, hover);
    btn->SetBackgroundColor(color::kSidebarBg);
    sidebar_rail_->AddChildView(btn);
    cursor += layout::kSidebarButton;
  };
  gap();
  for (size_t i = 0; i < sizeof(kItems) / sizeof(kItems[0]); ++i) {
    if (i) gap();
    add_item(kItems[i]);
  }
  gap();
  // فاصل الصورة: خط 26x1 عند y~219 (129 تحت التولبار)
  // فوق زجاج السكة، ونقرته إضافة موقع كما قبل.
  {
    auto sep = glass_btn(1, true);
    sep->SetID(kBtnSidebarAdd);
    sep->SetAccessibleName(Rtl() ? "إضافة موقع للشريط الجانبي"
                                  : "Add site to sidebar");
  }
  gap();
  add_item({icon::kPlus, "إضافة موقع للشريط الجانبي",
            "Add site to sidebar"},
           kBtnSidebarAdd);
  // مسافة مرنة زجاجية بارتفاع النافذة الحالي؛ عند تغيير
  // الحجم تتمركز صورتها وخلفها لون زجاج وسطي احتياطي.
  const int bottom_h = 4 * layout::kSidebarButton + 4 * 8;
  const int spacer_h = std::max(0, rail_h - cursor - bottom_h);
  auto spacer = glass_btn(std::max(1, spacer_h));
  spacer->SetMinimumSize(CefSize(layout::kSidebarWidth, 0));
  spacer->SetMaximumSize(CefSize(layout::kSidebarWidth, 100000));
  if (auto layout_ptr = sidebar_rail_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
  cursor = rail_h - bottom_h;
  for (size_t i = 0; i < sizeof(kBottom) / sizeof(kBottom[0]); ++i) {
    if (i) gap();
    add_item(kBottom[i]);
  }
  gap();
  static bool logged = false;
  if (!logged) {
    logged = true;
    Log("TEAM18_SIDEBAR",
        "side=left width=42+1 button=32 icon=24 centers=40 "
        "top=bookmarks,extensions,pages,sep,add "
        "bottom=history,downloads,reader,settings");
    Log("TEAM19_VISUAL",
        "sidebar_glass=photo-strip alpha=0.50 hover=1 "
        "ntp_photo=generated-mountain omnibox_reserve=266");
    Log("TEAM20_CHROME",
        "mix=brave-onyx-smooth tab_width=200 fullbg_buttons=1 "
        "hover=rounded menu=dots omnibox_border=soft reserve=266 "
        "button_bg=342a16");
  }
}

void ShellWindow::SetVerticalTabs(bool on, bool persist) {
  vertical_tabs_ = on;
  if (vtab_panel_) vtab_panel_->SetVisible(vertical_tabs_);
  if (tab_strip_) tab_strip_->SetVisible(!vertical_tabs_);
  Log("VERTICAL_TABS", vertical_tabs_ ? "on" : "off");
  if (persist && private_window_)
    HostSurfaceEvent("private-pref",
                     g_profile_dir +
                         "\tbrave.tabs.vertical_tabs_enabled\t" +
                         (on ? "true" : "false"));
  if (persist && !private_window_) {
    g_profile.vertical_tabs = on;
    SaveProfileNow();
  }
  RebuildTabStrip();
  if (window_) window_->Layout();
}
void ShellWindow::ToggleVerticalTabs(bool persist) {
  SetVerticalTabs(!vertical_tabs_, persist);
}
void ShellWindow::ToggleVerticalCollapsed(bool persist) {
  vertical_collapsed_ = !vertical_collapsed_;
  int width = vertical_collapsed_ ? 56 : layout::kVerticalTabsWidth;
  if (vtab_delegate_) vtab_delegate_->SetWidth(width);
  if (vtab_panel_) vtab_panel_->SetSize(CefSize(width, g_opt.height));
  Log("VERTICAL_COLLAPSED", vertical_collapsed_ ? "on" : "off");
  if (persist && private_window_)
    HostSurfaceEvent("private-pref",
                     g_profile_dir +
                         "\tbrave.tabs.vertical_tabs_collapsed\t" +
                         (vertical_collapsed_ ? "true" : "false"));
  if (persist && !private_window_) {
    g_profile.vertical_collapsed = vertical_collapsed_;
    SaveProfileNow();
  }
  RebuildTabStrip();
  if (window_) window_->Layout();
}

void ShellWindow::SetSidebar(bool on, bool persist) {
  sidebar_on_ = on;
  if (sidebar_wrap_) sidebar_wrap_->SetVisible(sidebar_on_);
  Log("SIDEBAR", sidebar_on_ ? "on" : "off");
  if (private_window_) {
    HostSurfaceEvent("private-pref",
                     g_profile_dir +
                         "\tbrave.sidebar.sidebar_show_option\t" +
                         (sidebar_on_ ? "1" : "2"));
  }
  if (persist && !private_window_) {
    g_profile.sidebar_on = on;
    SaveProfileNow();
  }
  if (window_) window_->Layout();
  if (sidebar_wrap_) {
    auto b = sidebar_wrap_->GetBounds();
    auto pref = sidebar_wrap_->GetPreferredSize();
    Log("TEAM17_SIDEBAR_BOUNDS",
        "x=" + std::to_string(b.x) + " width=" + std::to_string(b.width) +
            " pref=" + std::to_string(pref.width));
  }
}
void ShellWindow::ToggleSidebar(bool persist) {
  SetSidebar(!sidebar_on_, persist);
}

// إعداد واحد من صفحة الإعدادات/رابط ابتدائي: يطبق فورًا
// على الكروم ويحفظ في البروفايل (خاصة لا تكتب أبدًا؛
// الحارس في المستدعين).
void ShellWindow::ApplySetting(const std::string& key,
                               const std::string& val) {
  bool on = val == "true";
  // TEAM9: كتابة pref من خاصة تمر بسطح الثبات:
  // الثابت بقائمة الكريت يُكتب في العادية فعلًا،
  // وغيره قيمة جلسة تموت بإغلاق الخاصة.
  if (private_window_) {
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
  else if (key == "show_shortcuts") g_profile.show_shortcuts = on;
  else if (key == "shields_enabled_default") g_profile.shields_default = on;
  else if (key == "gpc_enabled") g_profile.gpc = on;
  else if (key == "ask_download_path") g_profile.ask_download_path = on;
  else if (key == "pdf_open_behavior") {
    if (private_window_ || (val != "open" && val != "download")) {
      Log("PDF_SETTING_REJECTED", private_window_ ? "private" : val);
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
    RefreshChrome();
    return;
  }
  else if (key == "theme") {
    if (val == "onyx" || val == "classic") {
      std::string line = "theme=" + val;
      bool replaced = false;
      for (auto& u : g_profile.unknown_lines)
        if (u.rfind("theme=", 0) == 0) { u = line; replaced = true; }
      if (!replaced) g_profile.unknown_lines.push_back(line);
      if (!private_window_) SaveProfileNow();
      Log("THEME_SET", val);
      RefreshChrome();
      for (auto& t : tabs_)
        if (t.url.rfind("onyx://", 0) == 0 && t.view &&
            t.view->GetBrowser())
          t.view->GetBrowser()->GetMainFrame()->LoadURL(
              LoadUrlFor(t.url));
      Log("SETTING_SET", key + "=" + val);
      return;
    }
  }
  else if (key == "search_engine" && (val == "duckduckgo" || val == "google" || val == "bing")) { g_profile.search_engine = val; Log("SEARCH_ENGINE_CHOSEN", val); }
  else if (key == "language") {
    if (val == "ar" || val == "en") {
      g_profile.lang = val;
      if (!private_window_) SaveProfileNow();
      Log("LANGUAGE_SET",
          "lang=" + val + " dir=" + (val == "ar" ? "rtl" : "ltr"));
      // Flip the whole UI now: chrome via state push, internal
      // pages by reloading them in the new direction.
      RefreshChrome();
      for (auto& t : tabs_) {
        if (t.url.rfind("onyx://", 0) == 0 && t.view &&
            t.view->GetBrowser()) {
          std::string page = t.url.substr(
              7, t.url.find('?') == std::string::npos
                     ? std::string::npos
                     : t.url.find('?') - 7);
          std::string load =
              page == "newtab"
                  ? DataUrl(StartPageHtml(g_blocked_total, -2,
                                          private_window_))
                  : LoadUrlFor(t.url);
          t.view->GetBrowser()->GetMainFrame()->LoadURL(load);
        }
      }
      Log("SETTING_SET", key + "=" + val);
      return;
    }
  } else if (key == "startup") {
    if (val == "ntp" || val == "restore") g_profile.startup = val;
  } else if (key == "suspend_idle_minutes") {
    int m = std::atoi(val.c_str());
    g_profile.suspend_idle_minutes = std::clamp(m, 0, 1440);
  } else if (key == "vertical_tabs") {
    if (!private_window_) {
      g_profile.vertical_tabs = on;
      SaveProfileNow();
    }
    SetVerticalTabs(on, false);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "vertical_collapsed") {
    if (vertical_collapsed_ != on) ToggleVerticalCollapsed(!private_window_);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else if (key == "sidebar_on") {
    if (!private_window_) {
      g_profile.sidebar_on = on;
      SaveProfileNow();
    }
    SetSidebar(on, false);
    Log("SETTING_SET", key + "=" + val);
    return;
  } else {
    Log("SETTING_UNKNOWN", key);
    return;
  }
  Log("SETTING_SET", key + "=" + val);
  if (!private_window_) SaveProfileNow();
  RefreshChrome();
}

// أفعال بلاطات NTP: إضافة/تحرير/حذف/نقل بالسحب وتبديلات.
// true إن عولج فعل (حتى لو رُفضت قيمه). خاصة محظورة من
// المستدعين (لا كتابة في بروفايل العادية).
bool ShellWindow::HandleNewTabAction(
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
      Log("NTP_TILE_SAVED", action);
    } else {
      Log("NTP_TILE_REJECTED", action);
    }
  } else if (action == "tile-remove") {
    int idx = std::atoi(get("i").c_str());
    if (idx >= 0 && idx < static_cast<int>(g_profile.shortcuts.size())) {
      g_profile.shortcuts.erase(g_profile.shortcuts.begin() + idx);
      Log("NTP_TILE_REMOVED", std::to_string(idx));
    }
  } else if (action == "tile-move") {
    int from = std::atoi(get("from").c_str());
    int to = std::atoi(get("to").c_str());
    int n = static_cast<int>(g_profile.shortcuts.size());
    if (from >= 0 && from < n && to >= 0 && to < n && from != to) {
      auto item = g_profile.shortcuts[from];
      g_profile.shortcuts.erase(g_profile.shortcuts.begin() + from);
      g_profile.shortcuts.insert(g_profile.shortcuts.begin() + to, item);
      Log("NTP_TILE_MOVED",
          std::to_string(from) + "->" + std::to_string(to));
    }
  } else {
    return false;
  }
  if (!private_window_) SaveProfileNow();
  bookmarks_built_count_ = static_cast<size_t>(-1);
  RebuildBookmarksBar();
  return true;
}

void ShellWindow::CloseDuplicates(size_t keep_index) {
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

void ShellWindow::CloseGroup(int group_id) {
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

void ShellWindow::RenameGroup(int group_id, const std::string& name,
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
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::ReopenClosedAt(size_t index) {
  if (index >= closed_tabs_.size()) return;
  ClosedTab closed = closed_tabs_[index];
  closed_tabs_.erase(closed_tabs_.begin() + static_cast<long>(index));
  Log("TAB_REOPENED", SafeUrlForLog(closed.url));
  OpenTab(closed.url, true, false, false, closed.title, 0, "", false, -1,
          closed.nav);
}

// إعادة ترتيب باحترام منطقة المثبتة (مرآة visual_parity.rs).
void ShellWindow::MoveTab(size_t from, size_t to) {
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
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::TogglePin(size_t index) {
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
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::GroupTabNew(size_t index) {
  if (index >= tabs_.size() || tabs_[index].pinned) return;
  int gid = next_group_id_++;
  tabs_[index].group_id = gid;
  tabs_[index].group_name =
      (Rtl() ? "مجموعة " : "Group ") + std::to_string(gid);
  Log("TAB_GROUPED", "index=" + std::to_string(index) +
                         " group=" + std::to_string(gid));
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::UngroupTab(size_t index) {
  if (index >= tabs_.size()) return;
  tabs_[index].group_id = 0;
  tabs_[index].group_name.clear();
  Log("TAB_UNGROUPED", "index=" + std::to_string(index));
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::JoinGroup(size_t index, int group_id) {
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
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::DuplicateTab(size_t index) {
  if (index >= tabs_.size()) return;
  std::string url = tabs_[index].url;
  CaptureNavState(tabs_[index], true);  // TABSTATE: نسخة بسجلها كـBrave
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
                int k = self->TabIndexForBrowser(bid);
                if (k >= 0) self->DuplicateTab(k);
              },
              CefRefPtr<ShellWindow>(this), bid),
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

void ShellWindow::CloseOthers(size_t index) {
  for (size_t i = tabs_.size(); i-- > 0;) {
    if (i != index && !tabs_[i].pinned) CloseTab(i);
  }
  Log("TABS_CLOSE_OTHERS", "count=" + std::to_string(tabs_.size()));
}

void ShellWindow::CloseRight(size_t index) {
  for (size_t i = tabs_.size(); i-- > index + 1;) {
    if (!tabs_[i].pinned) CloseTab(i);
  }
  Log("TABS_CLOSE_RIGHT", "count=" + std::to_string(tabs_.size()));
}

void ShellWindow::OnWindowCreated(CefRefPtr<CefWindow> window) {
  Log("STARTUP", "window-created");
  window_ = window;
  ++g_windows_open;
  window->SetTitle(private_window_ ? "ONYX RUST — Private" : "ONYX RUST");
  window->SetBackgroundColor(color::kBg);
  ApplyOnyxTheme(window);
  // TEAM10: وضع داكن صريح لسياق الطلب؛ الافتراضي الفاتح
  // كان يرسم الأزرار/القائمة/حقل العنوان فاتحة رغم
  // SetThemeColor (لقطات قبل/بعد الأولى).
  if (auto ctx = RequestContext())
    ctx->SetChromeColorScheme(CEF_COLOR_VARIANT_DARK, 0);

  // هيكل الكروم: [تبويبات عمودية][عمود رئيسي][شريط جانبي]
  // ومرآته كاملة في RTL (بداية الاتجاه يمينًا كما Brave/Chromium).
  bool rtl = Rtl();
  CefBoxLayoutSettings root_settings;
  root_settings.horizontal = true;
  auto root_layout = window->SetToBoxLayout(root_settings);

  vertical_collapsed_ = g_profile.vertical_collapsed;
  vtab_delegate_ = new SizedPanelDelegate(
      vertical_collapsed_ ? 56 : layout::kVerticalTabsWidth, 0,
      color::kStrip);
  vtab_panel_ = CefPanel::CreatePanel(vtab_delegate_);
  vtab_panel_->SetBackgroundColor(color::kStrip);
  {
    CefBoxLayoutSettings vs;
    vs.horizontal = false;
    vs.inside_border_horizontal_spacing = 4;
    vs.inside_border_vertical_spacing = 4;
    vs.between_child_spacing = 4;
    vtab_panel_->SetToBoxLayout(vs);
  }
  vtab_panel_->SetVisible(false);

  // TEAM18-SIDEBAR: سكة الصورة 42 + حد أيمن 1 يسارًا
  // تحت التولبار مباشرة (لا بكامل ارتفاع النافذة كما
  // قبل): تُبنى هنا وتُضاف لصف المحتوى أسفل التولبار.
  // عرض 42 مضمون بـminimum_cross_axis_size في تخطيطها
  // (درس TEAM17: مفوّض الحجم وحده لا يُحترم)، وزر 32
  // متمركز بهامش 5/5، وهامش رأسي 8 وتباعد 8 فمراكز
  // الأيقونات كل 40 وأولها/آخرها 24 من الطرفين.
  sidebar_rail_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      layout::kSidebarWidth, 0, color::kSidebarBg));
  sidebar_rail_->SetBackgroundColor(color::kSidebarBg);
  {
    CefBoxLayoutSettings ss;
    ss.horizontal = false;
    ss.inside_border_horizontal_spacing = 0;  // TEAM19: زر 42 كامل
    ss.inside_border_vertical_spacing = 0;
    ss.between_child_spacing = 0;  // فواصل صريحة 8 في RebuildSidebar
    ss.minimum_cross_axis_size = layout::kSidebarWidth;
    ss.cross_axis_alignment = CEF_AXIS_ALIGNMENT_CENTER;
    sidebar_rail_->SetToBoxLayout(ss);
  }
  sidebar_wrap_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      layout::kSidebarWidth + layout::kSidebarEdge, 0, color::kSidebarBg));
  sidebar_wrap_->SetBackgroundColor(color::kSidebarBg);
  {
    CefBoxLayoutSettings ws;
    ws.horizontal = true;
    ws.inside_border_horizontal_spacing = 0;
    ws.inside_border_vertical_spacing = 0;
    ws.between_child_spacing = 0;
    ws.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
    auto wrap_layout = sidebar_wrap_->SetToBoxLayout(ws);
    // حد أيمن 1px: زر لا لوحة (لوحة 1px انضغطت لصفر
    // وخلفيتها لا تُرسم) بصورة عمود بلون الحد.
    auto edge = CefLabelButton::CreateLabelButton(this, "");
    edge->SetID(kBtnSidebarToggle);
    edge->SetMinimumSize(CefSize(layout::kSidebarEdge, 0));
    edge->SetMaximumSize(CefSize(layout::kSidebarEdge, 100000));
    edge->SetBackgroundColor(color::kSidebarEdge);
    // TEAM19: حد أيمن زجاجي من عمود الصورة الأخير.
    auto edge_img = icon::SidebarGlassImage(
        1, std::max(200, g_opt.height - layout::kChromeUiHeight),
        0, std::max(200, g_opt.height - layout::kChromeUiHeight), 42);
    edge->SetImage(CEF_BUTTON_STATE_NORMAL, edge_img);
    edge->SetImage(CEF_BUTTON_STATE_HOVERED, edge_img);
    edge->SetImage(CEF_BUTTON_STATE_PRESSED, edge_img);
    edge->SetAccessibleName(rtl ? "الشريط الجانبي" : "Sidebar");
    sidebar_wrap_->AddChildView(sidebar_rail_);
    sidebar_wrap_->AddChildView(edge);
    if (wrap_layout) {
      wrap_layout->SetFlexForView(sidebar_rail_, 0);
      wrap_layout->SetFlexForView(edge, 0);
    }
  }
  sidebar_wrap_->SetVisible(false);

  auto main_column =
      CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, color::kBg));
  main_column->SetBackgroundColor(color::kBg);
  CefBoxLayoutSettings main_settings;
  main_settings.horizontal = false;
  auto main_layout = main_column->SetToBoxLayout(main_settings);

  // ترتيب العرض من اليسار لليمين؛ العمودية يمينًا في
  // RTL ويسارًا في LTR. السكة ليست هنا: TEAM18 داخل
  // صف المحتوى يسارًا تحت التولبار كما الصورة دائمًا.
  if (rtl) {
    window->AddChildView(main_column);
    window->AddChildView(vtab_panel_);
  } else {
    window->AddChildView(vtab_panel_);
    window->AddChildView(main_column);
  }
  root_layout->SetFlexForView(main_column, 1);
  root_layout->SetFlexForView(vtab_panel_, 0);

  // TEAM28: الكروم العلوي الظاهر هو كود عبد الله نفسه
  // (onyx-browser-ui.html) كصفحة ويب مربوطة بجسر، لا
  // رسم CEF تقريبي. الشريط/التولبار الأصليان أدناه
  // يُبنيان بلا إضافة للنافذة: كائناتهما تخدم القوائم
  // والمنبثقات والاقتراحات والعمودية فقط، ولا يرسمان
  // بكسلًا واحدًا. حذفهما فيزيائيًا بعد حكم عبد الله
  // على التضمين حتى لا تنكسر وظائف قبل إثبات البديل.
  BuildChromeUi(main_column);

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
  tab_strip_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kTabStripHeight, color::kStrip));
  tab_strip_->SetBackgroundColor(color::kStrip);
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
  tab_strip_->SetToBoxLayout(strip_settings);
  // TEAM28: لا AddChildView — شريط التبويبات الظاهر
  // في صفحة الكروم؛ هذا هيكل منطق/عمودية فقط.

  // تولبار الكود 98 بتدرج أفقي، أزرار 55 أيقونتها
  // 34، حبة 70. ترتيب Brave ومرآته في RTL.
  toolbar_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kToolbarHeight, color::kToolbar));
  toolbar_->SetBackgroundColor(color::kToolbar);
  CefBoxLayoutSettings bar_settings;
  bar_settings.horizontal = true;
  bar_settings.inside_border_horizontal_spacing =
      design::kToolbarPad;
  bar_settings.inside_border_vertical_spacing =
      (design::kToolbarHeight - design::kLocationHeight) / 2;
  bar_settings.between_child_spacing = 0;
  bar_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_CENTER;
  bar_settings.minimum_cross_axis_size = layout::kToolbarHeight;
  auto bar_layout = toolbar_->SetToBoxLayout(bar_settings);

  // TEAM18: أزرار تنقّل الصورة 32 بأيقونة 18 كريمية
  // على خلفية التولبار، مراكزها كل 36.
  auto mirror_btn = [&](icon::Kind ic, int id, const std::string& name,
                        cef_color_t fg, double at = 0.15) {
    // خلفية الزر لون التدرج الأفقي عند موضعه.
    return MakeChromeIconButton(
        ic, id, name, fg, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::FromRgb(design::ToolbarColorAt(at)));
  };
  vertical_btn_ = mirror_btn(icon::kVerticalTabs, kBtnVerticalToggle,
                             rtl ? "الشريط الجانبي" : "Sidebar",
                             color::kCream, 0.97);
  // TEAM26 قص المرجع: سهم الرجوع لليسار كما الصورة.
  back_btn_ = mirror_btn(icon::kBack, kBtnBack,
                         rtl ? "رجوع" : "Back", color::kCreamDisabled, 0.93);
  forward_btn_ = mirror_btn(icon::kForward, kBtnForward,
                            rtl ? "تقدم" : "Forward", color::kCream, 0.93);
  auto reload_btn = mirror_btn(icon::kReload, kBtnReload,
                               rtl ? "إعادة تحميل" : "Reload", color::kCream, 0.89);
  home_btn_ = mirror_btn(icon::kHome, kBtnHome, rtl ? "البداية" : "Home",
                         color::kCream, 0.85);

  // TEAM18: قفل/معلومات موقع داخل حبة العنوان عند
  // بداية الاتجاه للويب، وشريحة هوية ONYX RUST
  // للصفحات الداخلية مكان شريحة Chrome في الصورة.
  site_info_btn_ = MakeChromeIconButton(
      icon::kGlobe, kBtnSiteInfo,
      rtl ? "معلومات الموقع" : "Site information", color::kCream,
      design::kLocationButtonWidth, design::kLocationRowHeight,
      design::kLocationGlyph, color::kPill, color::kChromeHover);
  omnibox_ = CefTextfield::CreateTextfield(this);
  omnibox_->SetPlaceholderText(rtl ? "ابحث أو اكتب عنوانًا"
                                   : "Search or type a URL");
  omnibox_->SetAccessibleName(rtl ? "شريط العنوان والبحث"
                                  : "Address and search bar");
  omnibox_->SetBackgroundColor(color::kPill);
  // VIS-10: أقصى عرض شريط عنوان Brave ‏1080 عبر مفوّض
  // العرض GetMaximumSize أدناه (لا SetMaximumSize للنص).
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
  omnibox_->SetFontList("sans-serif, 22px");
  {
    int margin = 0;
    omnibox_width_ = std::clamp(
        onyx_location_bar_layout(
            g_opt.width, g_opt.width - design::kToolbarReserve, 240,
                                 &margin),
        240, 1080);
    Log("LOCATION_BAR_LAYOUT",
        "width=" + std::to_string(omnibox_width_) +
            " margin=" + std::to_string(margin));
  }
  omnibox_delegate_ = new SizedPanelDelegate(
      omnibox_width_, layout::kLocationBarHeight, color::kPill);
  omnibox_panel_ = CefPanel::CreatePanel(omnibox_delegate_);
  omnibox_panel_->SetBackgroundColor(color::kPill);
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
        std::max(1, omnibox_width_ - 2 * soft::kLocationCapWidth);
    // المحتوى داخل الوسط كما شجرة Sol؛ تجربة طبقة
    // محتوى شفافة فوق السطح لإبقاء المراكز فشلت
    // مقاسًا: اللوحة بلا خلفية ترسم لون الثيم الوسيط
    // فوق الطرفين (MAE تولبار 9.39 مقابل 9.19).
    CefBoxLayoutSettings vs;
    vs.horizontal = true;
    vs.inside_border_horizontal_spacing = 0;
    vs.inside_border_vertical_spacing = 0;
    vs.between_child_spacing = 0;
    auto omni_layout = omnibox_panel_->SetToBoxLayout(vs);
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
      identity_chip_ = CefLabelButton::CreateLabelButton(this, "");
      identity_chip_->SetID(kBtnSiteInfo);
      identity_chip_->SetInsets(CefInsets(0, 0, 0, 0));
      identity_chip_->SetBackgroundColor(color::kPill);
      identity_chip_->SetMinimumSize(
          CefSize(design::kChipWidth, design::kChipHeight));
      identity_chip_->SetMaximumSize(
          CefSize(design::kChipWidth, design::kChipHeight));
      identity_chip_->SetAccessibleName("ONYX RUST");
      auto chip_img = icon::MakeTextImage(
          "ONYX RUST", design::kChipWidth, design::kChipHeight,
          color::kCream, color::kPill, rtl, design::kChipPx,
          icon::kOnyx, color::kAccent, design::kChipHeight / 2,
          color::kChip);
      identity_chip_->SetImage(CEF_BUTTON_STATE_NORMAL, chip_img);
      identity_chip_->SetImage(CEF_BUTTON_STATE_HOVERED, chip_img);
      identity_chip_->SetImage(CEF_BUTTON_STATE_PRESSED, chip_img);
    }
    // TEAM20: درع/نجمة داخل الحبة كريميان كما المعتمدة
    // (نجمتها كريمية) لا ذهبيين، وبلا صندوق ثيم.
    auto shields_in = MakeChromeIconButton(
        icon::kShield, kBtnShieldsIn,
        rtl ? "درع الحماية" : "Protection shield", color::kCream,
        design::kLocationButtonWidth, design::kLocationRowHeight,
        design::kLocationGlyph, color::kPill, color::kChromeHover);
    star_btn_ = MakeChromeIconButton(
        icon::kStar, kBtnStar,
        rtl ? "إضافة إشارة" : "Bookmark this tab", color::kCream,
        design::kLocationButtonWidth, design::kLocationRowHeight,
        design::kLocationGlyph, color::kPill, color::kChromeHover);
    // ترتيب منطقي: [حشو][شريحة/قفل][نص][درع][نجمة]
    // [حشو] داخل الوسط؛ ينعكس في RTL فالشريحة يمينًا
    // والدرع/النجمة يسارًا. الطرفان فيزيائيان متناظران.
    std::vector<CefRefPtr<CefView>> parts = {
        pad(8), identity_chip_, site_info_btn_, omnibox_,
        shields_in, star_btn_, pad(8)};
    if (rtl) std::reverse(parts.begin(), parts.end());
    for (auto& v : parts) row->AddChildView(v);
    if (row_layout) row_layout->SetFlexForView(omnibox_, 1);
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
                                            omnibox_width_);
            return std::pair{c, c};
          });
      return MakeSoftTile(columns, soft::kLocationHeight).panel;
    };
    omnibox_panel_->AddChildView(cap(0));
    omnibox_panel_->AddChildView(center);
    omnibox_panel_->AddChildView(
        cap(omnibox_width_ - soft::kLocationCapWidth));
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
      new SizedPanelDelegate(0, 1, color::kToolbar));
  bar_spacer_a->SetBackgroundColor(color::kToolbar);
  auto bar_spacer_b = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, color::kToolbar));
  bar_spacer_b->SetBackgroundColor(color::kToolbar);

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
  shields_btn_ = MakeButton("", kBtnShields,
                            design::kToolbarButtonWidth, color::kToolbar,
                            color::kCream);
  shields_btn_->SetMinimumSize(CefSize(
      design::kToolbarButtonWidth, design::kToolbarButtonHeight));
  shields_btn_->SetMaximumSize(CefSize(
      design::kToolbarButtonWidth, design::kToolbarButtonHeight));
  shields_btn_->SetAccessibleName(rtl ? "درع الحماية" : "Protection shield");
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
    shields_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    shields_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    shields_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }
  extensions_btn_ = mirror_btn(icon::kPuzzle, kBtnExtensions,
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
    extensions_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    extensions_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    extensions_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }
  auto sidebar_btn = mirror_btn(icon::kSidebarBars, kBtnSidebarToggle,
                                rtl ? "القارئ" : "Reader",
                                color::kCream, 0.19);
  wallet_btn_ = mirror_btn(icon::kWallet, kBtnWallet,
                           rtl ? "المحفظة" : "Wallet", color::kCream, 0.15);
  leo_btn_ = mirror_btn(icon::kLeo, kBtnLeo, rtl ? "مساعد ONYX" : "ONYX assistant", color::kAccent, 0.11);
  profile_btn_ = mirror_btn(icon::kProfile, kBtnProfile,
                            rtl ? "البروفايل" : "Profile", color::kCream, 0.06);
  menu_btn_ = CefMenuButton::CreateMenuButton(this, "");
  menu_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  menu_btn_->SetAccessibleName(rtl ? "القائمة الرئيسية" : "Main menu");
  menu_btn_->SetBackgroundColor(color::kToolbar);
  menu_btn_->SetEnabledTextColors(color::kCream);
  menu_btn_->SetMinimumSize(CefSize(design::kToolbarButtonWidth,
                                    design::kToolbarButtonHeight));
  menu_btn_->SetMaximumSize(CefSize(design::kToolbarButtonWidth,
                                    design::kToolbarButtonHeight));
  {
    // TEAM20: قائمة ⋮ عمودية كما المعتمدة، كاملة الخلفية.
    const cef_color_t bg =
        color::FromRgb(design::ToolbarColorAt(0.02));
    auto img = icon::MakeRect(
        icon::kMenuDots, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg);
    auto img_hover = icon::MakeRect(
        icon::kMenuDots, design::kToolbarButtonWidth,
        design::kToolbarButtonHeight, design::kToolbarGlyph,
        color::kCream, bg, color::kChromeHover);
    menu_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    menu_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    menu_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
  }

  std::vector<CefRefPtr<CefView>> bar_views = {
      vertical_btn_, back_btn_, forward_btn_, reload_btn, home_btn_,
      bar_spacer_a, omnibox_panel_, bar_spacer_b, shields_btn_,
      extensions_btn_, sidebar_btn, wallet_btn_, leo_btn_, profile_btn_,
      menu_btn_};
  if (rtl) std::reverse(bar_views.begin(), bar_views.end());
  for (auto& v : bar_views) toolbar_->AddChildView(v);
  bar_layout->SetFlexForView(bar_spacer_a, 1);
  bar_layout->SetFlexForView(bar_spacer_b, 1);
  // TEAM28: لا AddChildView — التولبار الظاهر في
  // صفحة الكروم؛ هذا هيكل منطق/منبثقات فقط.
  ApplyToolbarCluster(g_opt.width);

  // شريط الإشارات (يظهر على صفحة البداية افتراضيًا كمنطق النواة).
  bookmarks_bar_ = CefPanel::CreatePanel(new SizedPanelDelegate(
      0, layout::kBookmarksBarHeight, color::kToolbar));
  bookmarks_bar_->SetBackgroundColor(color::kToolbar);
  CefBoxLayoutSettings bm_settings;
  bm_settings.horizontal = true;
  bm_settings.inside_border_horizontal_spacing = 8;
  bm_settings.inside_border_vertical_spacing = 2;
  bm_settings.between_child_spacing = 4;
  bm_settings.minimum_cross_axis_size = layout::kBookmarksBarHeight;
  bookmarks_bar_->SetToBoxLayout(bm_settings);
  RebuildBookmarksBar();
  RebuildSidebar();

  // منطقة الصفحة: عروض المتصفح مكدسة، النشط فقط ظاهر.
  content_ = CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, color::kBg));
  content_->SetBackgroundColor(color::kBg);
  content_->SetToFillLayout();
  // TEAM18-SIDEBAR: صف المحتوى تحت التولبار مباشرة:
  // [سكة يسار 42+1][عمود: إشارات ثم صفحة] فتبدأ السكة
  // عند y=90 كما الصورة ولا يزاحمها شريط الإشارات،
  // والتولبار/التبويبات بعرض النافذة كاملًا فوقها.
  auto content_column =
      CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, color::kBg));
  content_column->SetBackgroundColor(color::kBg);
  CefBoxLayoutSettings cc_settings;
  cc_settings.horizontal = false;
  auto cc_layout = content_column->SetToBoxLayout(cc_settings);
  content_column->AddChildView(bookmarks_bar_);
  content_column->AddChildView(content_);
  if (cc_layout) cc_layout->SetFlexForView(content_, 1);
  auto content_row =
      CefPanel::CreatePanel(new SizedPanelDelegate(0, 0, color::kBg));
  content_row->SetBackgroundColor(color::kBg);
  CefBoxLayoutSettings cr_settings;
  cr_settings.horizontal = true;
  cr_settings.cross_axis_alignment = CEF_AXIS_ALIGNMENT_STRETCH;
  auto cr_layout = content_row->SetToBoxLayout(cr_settings);
  content_row->AddChildView(sidebar_wrap_);
  content_row->AddChildView(content_column);
  if (cr_layout) {
    cr_layout->SetFlexForView(sidebar_wrap_, 0);
    cr_layout->SetFlexForView(content_column, 1);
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

  LoadHistory();
  // تفضيلات كروم محفوظة تُستعاد عند الإقلاع كما Brave.
  if (g_profile.vertical_tabs) {
    vertical_tabs_ = true;
    vtab_panel_->SetVisible(true);
    tab_strip_->SetVisible(false);
  }
  if (g_profile.sidebar_on) {
    sidebar_on_ = true;
    sidebar_wrap_->SetVisible(true);
  }
  if (initial_urls_.empty()) initial_urls_.push_back({"onyx://newtab", "", false, false});
  // النافذة تظهر بأول تبويب فورًا وبقية التبويبات بعدها، حتى لا
  // يحبس إنشاء متصفحات كثيرة أول رسم (قياس 10 تبويبات أظهر ذلك).
  OpenTab(initial_urls_[0].url, false, initial_urls_[0].pinned,
          initial_urls_[0].suspended, initial_urls_[0].title,
          initial_urls_[0].group_id, initial_urls_[0].group_name,
          initial_urls_[0].muted, initial_urls_[0].group_color,
          initial_urls_[0].nav);
  ActivateTab(0);
  window->ThemeChanged();
  window->Show();
  if (initial_urls_.size() > 1) {
    pending_deferred_tabs_.assign(initial_urls_.begin() + 1,
                                  initial_urls_.end());
    // SOAK-04: فتح كل التبويبات المؤجلة في مهمة UI واحدة
    // حبس خيط الواجهة دقائق تحت الحمل (أول نبض صفحة بعد
    // 222 ثانية في ثبات 24 تبويبًا، وتعليق لم يبدأ في
    // دورات 16 تبويبًا). الفتح على دفعات صغيرة بمهمات
    // مؤجلة يترك الواجهة تتنفس بين تبويب وآخر.
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->OpenDeferredTabs(); },
            CefRefPtr<ShellWindow>(this)),
        50);
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce([](CefRefPtr<ShellWindow> self) {
        self->CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(this)),
      1000);
  Log("WINDOW_SHOWN", "tabs=" + std::to_string(tabs_.size()) +
                          (private_window_ ? " private" : ""));
  // TEAM9: نبضة أسطح المضيف واستطلاع سحب الماوس.
  HostSurfaceTick();
  StartTabDragPoll();
  if (g_opt.activate_after_seconds > 0 && g_opt.activate_index >= 0) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, int idx) {
              if (self->closing_) return;  // H1
              Log("ACTIVATE_TAB_TEST", std::to_string(idx));
              self->ActivateTab(static_cast<size_t>(idx));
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
              Log("NAVIGATE_AFTER_TEST", url.substr(0, url.find('?')));
              // S7-03: حاكِ كتابة يدوية في شريط العنوان
              // (نص + تركيز) ثم Enter عبر NavigateActive،
              // حتى يثبت الاختبار نزع السر من الشريط نفسه.
              if (self->omnibox_) {
                self->omnibox_->RequestFocus();
                self->omnibox_->SetText(url);
              }
              self->NavigateActive(url);
              if (auto browser = self->ActiveBrowser())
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
                self->ExtractActivePage(kind, page);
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
              if (!self->closing_) self->RunTestAction(action, arg);  // H1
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
  // TABR-09/SUSP-07: هدم بلا CloseWindow (مسار نظام/
  // انهيار واجهة) لا يفقد الجلسة صامتًا؛ حفظ أخير
  // بالمرآة الموجودة، وخاصة لا تحفظ أبدًا.
  if (!session_saved_final_ && !private_window_ && !tabs_.empty()) {
    SaveSession(true);
    session_saved_final_ = true;
    Log("SESSION_SAVED_ON_DESTROY", "tabs=" +
        std::to_string(tabs_.size()));
  }
  closing_ = true;  // SOAK-04: لا مهام مؤجلة تفتح/تعلّق بعد التدمير
  // H1: نافذة مدمرة لا تُستطلع ولا تُلمس بعدها أبدًا؛
  // في عملية بنافذتين كان PollTabDrag يستدعي
  // GetBoundsInScreen على نافذة ميتة 33 مرة/ثانية طوال
  // حياة العملية (فئة SIGSEGV خروج -11 + حرق CPU).
  window_ = nullptr;
  drag_polling_ = false;
  drag_button_down_ = false;
  drag_active_ = false;
  drag_from_ = -1;
  pill_bgs_.clear();
  pill_hover_panels_.clear();
  pill_hover_btns_.clear();
  pill_corner_btns_.clear();
  pill_btn_images_.clear();
  pill_wing_segments_.clear();  // TEAM21
  tab_pills_.clear();
  coalesce_strip_ = coalesce_chrome_ = coalesce_session_ = false;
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
  if (g_windows_open <= 0) CefQuitMessageLoop();
}

void ShellWindow::CloseWindow() {
  closing_ = true;  // SOAK-04: أوقف الفتح المتدرج قبل حفظ الجلسة
  // H4: عدّادات محجوب/ترقية مجمّعة تُكتب قبل الإغلاق
  // فلا تضيع بانتظار دفعة التجميع المحروسة بالإغلاق.
  if (profile_counters_dirty_) {
    profile_counters_dirty_ = false;
    if (!private_window_) SaveProfileNow();
  }
  Log("COALESCED_UI", "requests=" + std::to_string(coalesced_requests_) +
                          " flushes=" + std::to_string(coalesced_flushes_));
  // TABSTATE: لقطة أخيرة لكل تبويب حي قبل الحفظ.
  for (auto& tab : tabs_) CaptureNavState(tab, true);
  // TABR-04: حفظ قبل وصول اللقطات يفقد أحدث سجل/POST؛
  // انتظرها بمحاولات محدودة (10×300ms) ثم احفظ
  // بالمرآة الموجودة معلنًا بدل حبس الإغلاق.
  bool nav_pending = false;
  for (auto& tab : tabs_)
    nav_pending = nav_pending || tab.nav_snapshot_pending_gen != 0;
  if (nav_pending && close_nav_attempts_ < 10 && !close_final_) {
    ++close_nav_attempts_;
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
        std::to_string(close_nav_attempts_));
  SaveSession(true);  // إغلاق نظيف: لا تقرير عطل عند الإقلاع التالي
  session_saved_final_ = true;
  close_final_ = true;
  RemovePlayerFile(DataDir());  // S7-01: لا ملف مشغل يبقى في البروفايل
  for (auto& tab : tabs_) DestroyTabBrowser(tab);  // HARD-01
  if (window_) window_->Close();
}

std::string ShellWindow::DisplayUrl(const Tab& tab) {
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

void ShellWindow::LoadIntoTab(Tab& tab, const std::string& url) {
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
      if (private_window_)
        Log("PRIVATE_SETTING_BLOCKED", "newtab-action");
      else
        HandleNewTabAction(params);
    } else if (edit_index == -2) {
      RegisterNewTabView(private_window_);  // TF-02
    }
    load = DataUrl(StartPageHtml(g_blocked_total, edit_index, private_window_));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    std::string prev_title = tab.title;
    tab.title = InternalTabTitle(page);
    if (IsHostPage(page)) {
      load = DataUrl(HostPageHtml(page));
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
          PrintActive(true);
          tab.title = page;
        }
        if (page == "reliability" &&
            params["action"] == "suspend-inactive")
          SuspendInactive(true);
        if (page == "downloads") DownloadControl(params);
        std::string aq = private_window_ ? query + "&private=1" : query;
        Stage45Action(page, aq, DataDir());
        if (IsStage7Page(page))
          StartStage7Fetch(page, aq, tab.browser_id);
        if (page == "clear-data") ClearHostData(params, RequestContext());
        if (page == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
      }
      // TEAM16: قرار بحث/Talk/حساب من Rust قبل
      // العرض. بحث بموافقة ووجهة صالحة يتنقّل
      // لخدمتنا وحدها (remote_url لا يُسجَّل)؛
      // غيره صفحة محلية ببوابتها. Talk/حساب قرار
      // صفحة علوي تلقائي مسجل ببوابته.
      bool cef_remote_search = false;
      if (page == "search" && query.find("action=") == std::string::npos) {
        auto params = onyx::QueryParams(url);
        if (params.count("q") && !params["q"].empty()) {
          auto kv = CefServiceEvent(
              "search-decide",
              DataDir() + "\t" + (private_window_ ? "1" : "0") +
                  "\t" + params["q"]);
          if (kv["action"] == "remote" && !kv["remote_url"].empty()) {
            load = kv["remote_url"];
            tab.url = load;
            tab.title = "search";
            cef_remote_search = true;
          }
        }
      } else if (page == "talk") {
        CefServiceEvent("talk-decide",
                        DataDir() + "\t" +
                            (private_window_ ? "1" : "0") +
                            "\t0\tsurface");
      } else if (page == "account") {
        CefServiceEvent("account-decide",
                        DataDir() + "\t" +
                            (private_window_ ? "1" : "0") +
                            "\t1\tpage");
      }
      if (!cef_remote_search) {
        std::string render_query = private_window_
                                       ? (query.empty() ? "private=1"
                                                        : query + "&private=1")
                                       : query;
        load = InternalLoadUrl(page, query, DataDir(),
                               Stage45PageHtml(page, render_query, DataDir()));
      }
    } else {
      // إعدادات مكتوبة في شريط العنوان مع set=: تُطبق هنا
      // (روابط الصفحة نفسها تمر HandleInternalUrl أولًا).
      auto params = onyx::QueryParams(url);
      if (page == "settings" && params.count("set")) {
        if (private_window_) {
          Log("PRIVATE_SETTING_BLOCKED", params["set"]);
        } else {
          size_t colon = params["set"].find(':');
          ApplySetting(params["set"].substr(0, colon),
                       colon == std::string::npos
                           ? ""
                           : params["set"].substr(colon + 1));
        }
      }
      load = DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
    }
  }
  if (tab.view && tab.view->GetBrowser()) {
    tab.view->GetBrowser()->GetMainFrame()->LoadURL(load);
  }
  // VIS2FR-09: عنوان داخلي حي قابل للفحص لكل slug.
  if (tab.url.rfind("onyx://", 0) == 0)
    Log("INTERNAL_TAB_TITLE",
        "page=" + tab.url.substr(7) + " title=" + tab.title);
  RefreshChrome();
  SaveSession();
}

std::string ShellWindow::LoadUrlFor(const std::string& url) {
  if (url == "onyx://newtab") return DataUrl(StartPageHtml(g_blocked_total, -2, private_window_));
  if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(
        7, url.find('?') == std::string::npos ? std::string::npos
                                              : url.find('?') - 7);
    if (IsHostPage(page)) return DataUrl(HostPageHtml(page));
    if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      std::string render_query = private_window_
                                     ? (query.empty() ? "private=1"
                                                      : query + "&private=1")
                                     : query;
      return InternalLoadUrl(page, query, DataDir(),
                             Stage45PageHtml(page, render_query, DataDir()));
    }
    return DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
  }
  return url;
}

void ShellWindow::OpenTab(const std::string& url_in, bool activate,
                          bool pinned, bool suspended,
                          const std::string& title_in, int group_id,
                          const std::string& group_name, bool muted,
                          int group_color, const TabNavState& nav_in) {
  std::string url = url_in;
  if (url.rfind("onyx://", 0) == 0 && url.find('?') != std::string::npos) {
    // أفعال داخلية في رابط ابتدائي تُطبق قبل العرض
    auto params = onyx::QueryParams(url);
    if (params.count("set") && private_window_) {
      Log("PRIVATE_SETTING_BLOCKED", params["set"]);
    } else if (params.count("set")) {
      size_t colon = params["set"].find(':');
      ApplySetting(params["set"].substr(0, colon),
                   colon == std::string::npos
                       ? ""
                       : params["set"].substr(colon + 1));
    }
    if (params.count("action") && !private_window_ &&
        url.rfind("onyx://newtab?", 0) == 0) {
      HandleNewTabAction(params);
    }
    {
      std::string pg = url.substr(7, url.find('?') - 7);
      if (IsInternalPage(pg) && params.count("action")) {
        if (pg == "reliability" && params["action"] == "print-pdf")
          pending_initial_print_ = true;
        if (pg == "reliability" &&
            params["action"] == "suspend-inactive")
          pending_initial_suspend_ = true;
        if (pg == "downloads") DownloadControl(params);
        Stage45Action(pg, url.substr(url.find('?') + 1) +
                              (private_window_ ? "&private=1" : ""),
                      DataDir());
        if (pg == "clear-data") ClearHostData(params, RequestContext());
        if (pg == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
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
  settings.background_color = color::kBg;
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
      RegisterNewTabView(private_window_);
    load = DataUrl(StartPageHtml(g_blocked_total, edit_index, private_window_));
    tab.url = "onyx://newtab";
    tab.title = InternalTabTitle("newtab");  // VIS2FR-09
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = InternalTabTitle(page);
    if (IsHostPage(page)) {
      load = DataUrl(HostPageHtml(page));
      tab.url = SafeInternalTabUrl(url);
    } else if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      // TEAM16: قرار بحث/Talk/حساب لرابط ابتدائي
      // كما LoadIntoTab حرفيًا (remote_url لا يُسجَّل).
      bool cef_remote_search = false;
      if (page == "search" &&
          query.find("action=") == std::string::npos) {
        auto params = onyx::QueryParams(url);
        if (params.count("q") && !params["q"].empty()) {
          auto kv = CefServiceEvent(
              "search-decide",
              DataDir() + "\t" + (private_window_ ? "1" : "0") +
                  "\t" + params["q"]);
          if (kv["action"] == "remote" && !kv["remote_url"].empty()) {
            load = kv["remote_url"];
            tab.url = load;
            cef_remote_search = true;
          }
        }
      } else if (page == "talk") {
        CefServiceEvent("talk-decide",
                        DataDir() + "\t" +
                            (private_window_ ? "1" : "0") +
                            "\t0\tsurface");
      } else if (page == "account") {
        CefServiceEvent("account-decide",
                        DataDir() + "\t" +
                            (private_window_ ? "1" : "0") +
                            "\t1\tpage");
      }
      if (!cef_remote_search) {
        std::string render_query = private_window_
                                       ? (query.empty() ? "private=1"
                                                        : query + "&private=1")
                                       : query;
        load = InternalLoadUrl(page, query, DataDir(),
                               Stage45PageHtml(page, render_query, DataDir()));
        tab.url = SafeInternalTabUrl(url);
      }
    } else {
      load = DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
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
            (private_window_ ? " private=1" : ""));
  }
  if (!tab.suspended) {
    tab.view = CefBrowserView::CreateBrowserView(
        client_, load, settings, PrivateExtraInfo(), request_context_, this);
    tab.view->SetVisible(false);
    content_->AddChildView(tab.view);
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
  if (activate) ActivateTab(index);
  if (pending_initial_print_) {
    pending_initial_print_ = false;
    PrintActive(true);
  }
  if (pending_initial_suspend_) {
    pending_initial_suspend_ = false;
    SuspendInactive(true);
  }
  if (activate) {
    RebuildTabStrip();
    RefreshChrome();
    SaveSession();
  } else {
    // H4: فتح خلفي/مؤجل (24 تبويبًا عند الإقلاع) كان
    // إعادة بناء شريط + كروم + حفظ جلسة لكل تبويب.
    RequestCoalescedUi(true, true, true);
  }
  // فعل مرحلة 7 في رابط ابتدائي: ابدأ الجلب بعد وجود التبويب.
  if (url_in.rfind("onyx://", 0) == 0 &&
      url_in.find("action=") != std::string::npos) {
    std::string pg = url_in.substr(7, url_in.find('?') - 7);
    if (IsStage7Page(pg))
      StartStage7Fetch(pg, url_in.substr(url_in.find('?') + 1) +
                               (private_window_ ? "&private=1" : ""),
                       tabs_[index].browser_id);
  }
}

void ShellWindow::OpenDeferredTabs() {
  // SOAK-04: تبويب واحد كل مهمة مؤجلة (150ms) بدل عاصفة
  // إنشاء متصفحات متزامنة تحبس UI وقياسات التعليق.
  // لا فتح بعد بدء الإغلاق: مهمة مؤجلة متأخرة تحت الحمل
  // كانت تفتح تبويبات في نافذة تُغلق فتسقط العملية
  // (SIGSEGV في دورات فتح/إغلاق)؛ الباقي محفوظ في الجلسة.
  if (closing_) return;
  if (!pending_deferred_tabs_.empty()) {
    InitialTab t = pending_deferred_tabs_.front();
    pending_deferred_tabs_.erase(pending_deferred_tabs_.begin());
    OpenTab(t.url, false, t.pinned, t.suspended, t.title, t.group_id,
            t.group_name, t.muted, t.group_color, t.nav);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->OpenDeferredTabs(); },
            CefRefPtr<ShellWindow>(this)),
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
void ShellWindow::RequestCoalescedUi(bool strip, bool chrome,
                                     bool session,
                                     bool profile_counters) {
  if (closing_) return;  // H1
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
          [](CefRefPtr<ShellWindow> self) { self->FlushCoalescedUi(); },
          CefRefPtr<ShellWindow>(this)),
      250);
}

void ShellWindow::FlushCoalescedUi() {
  coalesce_flush_pending_ = false;
  bool strip = coalesce_strip_;
  bool chrome = coalesce_chrome_;
  bool session = coalesce_session_;
  coalesce_strip_ = coalesce_chrome_ = coalesce_session_ = false;
  if (closing_) return;  // H1: CloseWindow حفظ النهائي أصلًا
  ++coalesced_flushes_;
  if (strip) RebuildTabStrip();
  if (chrome) RefreshChrome();
  if (session) SaveSession();
  if (profile_counters_dirty_) {
    profile_counters_dirty_ = false;
    if (!private_window_) SaveProfileNow();
  }
}

void ShellWindow::CloseTab(size_t index) {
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
  if (tabs_.empty()) {
    OpenTab("onyx://newtab", true);
    return;
  }
  if (active_ >= tabs_.size()) active_ = tabs_.size() - 1;
  ActivateTab(active_);
  RebuildTabStrip();
}

void ShellWindow::ActivateTab(size_t index) {
  if (index >= tabs_.size()) return;
  if (active_ < tabs_.size() && active_ != index) {
    tabs_[active_].last_active_s = NowS();
    // TABSTATE: قياس تمرير/صوت/نموذج المغادَر فورًا حتى
    // لا يعتمد تعليقه على قياس قديم من زمن نشاطه.
    if (tabs_[active_].url.rfind("http", 0) == 0)
      RequestTabState(tabs_[active_], true);
  }
  active_ = index;
  tabs_[index].last_active_s = NowS();
  if (tabs_[index].suspended) ResumeTab(index);
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].view) tabs_[i].view->SetVisible(i == active_);
  }
  RebuildTabStrip();
  RefreshChrome();
  if (window_) window_->Layout();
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
void ShellWindow::DestroyTabBrowser(Tab& tab) {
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
    if (content_) content_->RemoveChildView(view);
    closing_views_.erase(
        std::remove(closing_views_.begin(), closing_views_.end(), view),
        closing_views_.end());
    Log("BROWSER_DOCLOSE", "id=0 no-browser=1");
  }
}

bool ShellWindow::BrowserDoClose(CefRefPtr<CefBrowser> browser) {
  int id = browser ? browser->GetIdentifier() : 0;
  for (size_t i = 0; i < closing_views_.size(); ++i) {
    CefRefPtr<CefBrowserView> view = closing_views_[i];
    CefRefPtr<CefBrowser> view_browser = view->GetBrowser();
    if (id != 0 && view_browser &&
        view_browser->GetIdentifier() == id) {
      if (content_) content_->RemoveChildView(view);
      closing_views_.erase(closing_views_.begin() +
                           static_cast<long>(i));
      Log("BROWSER_DOCLOSE",
          "id=" + std::to_string(id) +
              " closing_views=" + std::to_string(closing_views_.size()));
      return true;
    }
  }
  // متصفح تبويب لم يمر بـDestroyTabBrowser (إغلاق النافذة
  // يغلق كل التبويبات): اهدم عرضه هنا أيضًا.
  for (auto& tab : tabs_) {
    if (tab.view && tab.view->GetBrowser() &&
        tab.view->GetBrowser()->GetIdentifier() == id) {
      CefRefPtr<CefBrowserView> view = tab.view;
      tab.view = nullptr;
      tab.browser_id = 0;
      if (content_) content_->RemoveChildView(view);
      Log("BROWSER_DOCLOSE", "id=" + std::to_string(id) + " tab=1");
      return true;
    }
  }
  // منبثقة/DevTools ليست تبويبًا عندنا: سلوك CEF
  // الافتراضي (إشعار إغلاق لنافذتها هي) بلا تدخل.
  Log("BROWSER_DOCLOSE", "id=" + std::to_string(id) + " external=1");
  return false;
}

// TABSTATE: زائر إدخالات تنقل CEF؛ الإدخالات قيم منسوخة
// (رابط/عنوان/POST) بلا جسم POST ولا حالة نموذج.
class NavCaptureVisitor : public CefNavigationEntryVisitor {
 public:
  NavCaptureVisitor(CefRefPtr<ShellWindow> shell, int browser_id,
                    unsigned long long gen)
      : shell_(shell), browser_id_(browser_id), gen_(gen) {}
  bool Visit(CefRefPtr<CefNavigationEntry> entry, bool current, int index,
             int total) override {
    if (entry && entry->IsValid()) {
      NavEntryState e;
      e.url = NavStorableUrl(entry->GetURL().ToString());
      e.title = TruncateUtf8(entry->GetTitle().ToString(),
                             kNavMaxTitleBytes);
      e.post = entry->HasPostData();
      if (current) current_ = static_cast<int>(entries_.size());
      // إدخال غير قابل للحفظ (داخلي/data/طويل) يُسقط؛
      // إن كان الحالي فاللقطة كلها غير صالحة للمرآة.
      if (e.url.empty()) {
        if (current) current_ = -2;
      } else {
        entries_.push_back(e);
      }
    }
    if (index == total - 1)
      shell_->ApplyNavSnapshot(browser_id_, gen_, entries_,
                               current_ == -2 ? -1 : current_);
    return true;
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  int browser_id_;
  unsigned long long gen_;
  std::vector<NavEntryState> entries_;
  int current_ = -1;
  IMPLEMENT_REFCOUNTING(NavCaptureVisitor);
};

void ShellWindow::CaptureNavState(Tab& tab, bool force) {
  if (closing_ && !force) return;  // H1
  if (!tab.view || !tab.view->GetBrowser() || tab.suspended) return;
  if (tab.url.rfind("http", 0) != 0) return;
  double now = NowS();
  // H4: عنوان+عنوان صفحة+انتهاء تحميل كانت ثلاث لقطات
  // GetNavigationEntries (نسخ كل الإدخالات) لكل تنقّل
  // واحد؛ لقطة كل 500ms للتبويب مع لقطة أخيرة مؤجلة
  // تلتقط النهاية. الإغلاق/التعليق/النسخ يفرض فوريًا.
  if (!force && now - tab.last_nav_capture_s < 0.5) {
    if (!tab.nav_capture_pending) {
      tab.nav_capture_pending = true;
      int bid = tab.browser_id;
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self, int bid) {
                int k = self->TabIndexForBrowser(bid);
                if (k < 0) return;
                self->tabs_[k].nav_capture_pending = false;
                if (!self->closing_)
                  self->CaptureNavState(self->tabs_[k], true);
              },
              CefRefPtr<ShellWindow>(this), bid),
          500);
    }
    return;
  }
  tab.last_nav_capture_s = now;
  tab.nav_capture_pending = false;
  unsigned long long gen = ++tab.nav_capture_gen;
  // TABR-04: اللقطة غير متزامنة؛ علّمها معلّقة حتى
  // يصل ردها فلا قرار على علم POST/مرآة بائتين.
  tab.nav_snapshot_pending_gen = gen;
  tab.nav_snapshot_requested_s = now;
  tab.view->GetBrowser()->GetHost()->GetNavigationEntries(
      new NavCaptureVisitor(CefRefPtr<ShellWindow>(this), tab.browser_id,
                            gen),
      false);
}

void ShellWindow::ApplyNavSnapshot(int browser_id, unsigned long long gen,
                                   std::vector<NavEntryState> entries,
                                   int current) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = tabs_[i];
  if (gen == tab.nav_snapshot_pending_gen)
    tab.nav_snapshot_pending_gen = 0;
  if (tab.suspended || gen != tab.nav_capture_gen) return;
  if (current < 0 || current >= static_cast<int>(entries.size())) {
    // TABR-04: الحالي غير قابل للحفظ فعلم POST مجهول؛
    // لا تعليق على علم بائت ولا مسح للمرآة السابقة.
    tab.nav_current_unknown = true;
    Log("TABSTATE_CAPTURE_UNKNOWN",
        "tab=" + std::to_string(i) + " entries=" +
            std::to_string(entries.size()));
    return;
  }
  tab.nav_current_unknown = false;
  // تمرير الإدخالات يبقى من المرآة القديمة بمطابقة
  // الموضع والرابط أولًا ثم الرابط داخل الشريحة الحية.
  int base = std::clamp(tab.nav.base, 0,
                        static_cast<int>(tab.nav.entries.size()));
  int slice_len = std::clamp(
      tab.nav.slice_len, 0,
      static_cast<int>(tab.nav.entries.size()) - base);
  std::vector<NavEntryState> head(tab.nav.entries.begin(),
                                  tab.nav.entries.begin() + base);
  std::vector<NavEntryState> old_slice(
      tab.nav.entries.begin() + base,
      tab.nav.entries.begin() + base + slice_len);
  std::vector<NavEntryState> suffix(
      tab.nav.entries.begin() + base + slice_len, tab.nav.entries.end());
  for (size_t k = 0; k < entries.size(); ++k) {
    const NavEntryState* match = nullptr;
    if (k < old_slice.size() && old_slice[k].url == entries[k].url)
      match = &old_slice[k];
    if (!match)
      for (const auto& old : old_slice)
        if (old.url == entries[k].url) { match = &old; break; }
    if (match) {
      entries[k].scroll_x = match->scroll_x;
      entries[k].scroll_y = match->scroll_y;
    }
  }
  // تمرير مقاس حديث للإدخال الحالي يغلب المحفوظ، إلا
  // قبل تطبيق استعادة معلّقة فالمحفوظ هو الصحيح.
  if (entries[current].url == StripUserinfo(tab.url) &&
      !(tab.has_pending_scroll &&
        tab.pending_scroll_url == entries[current].url)) {
    entries[current].scroll_x = tab.scroll_x;
    entries[current].scroll_y = tab.scroll_y;
  }
  // تقدم مستعاد (suffix) يبقى ما لم تتغير روابط الشريحة
  // الحية بتنقّل جديد يقطع التقدم كما Chromium.
  bool same_slice = old_slice.size() == entries.size();
  if (same_slice)
    for (size_t k = 0; k < entries.size(); ++k)
      same_slice = same_slice && old_slice[k].url == entries[k].url;
  if (!same_slice) suffix.clear();
  std::vector<NavEntryState> merged = head;
  merged.insert(merged.end(), entries.begin(), entries.end());
  merged.insert(merged.end(), suffix.begin(), suffix.end());
  int new_index = base + current;
  bool changed = merged.size() != tab.nav.entries.size() ||
                 new_index != tab.nav.index ||
                 base != tab.nav.base ||
                 static_cast<int>(entries.size()) != tab.nav.slice_len;
  if (!changed)
    for (size_t k = 0; k < merged.size(); ++k)
      changed = changed || merged[k].url != tab.nav.entries[k].url ||
                merged[k].title != tab.nav.entries[k].title ||
                merged[k].post != tab.nav.entries[k].post ||
                merged[k].scroll_x != tab.nav.entries[k].scroll_x ||
                merged[k].scroll_y != tab.nav.entries[k].scroll_y;
  // H5: مرآة الذاكرة كانت تنمو بلا حد (تبويب يتنقل كل
  // 700ms يجمع آلاف الإدخالات وكل لقطة تنسخها O(n^2))؛
  // تُقصّ لحد الحفظ نفسه 50 إدخالًا من الأقدم مع ضبط
  // base/index/slice_len، أو من تقدم لاحق إن كان الحالي
  // أولها. سجل المتصفح الحي نفسه لا يُلمس.
  int current_adj = current;
  while (merged.size() > kNavMaxEntries) {
    if (base > 0) {
      // أقدم مستعاد قبل شريحة المتصفح الحي.
      merged.erase(merged.begin());
      --base;
      --new_index;
    } else if (new_index < static_cast<int>(merged.size()) - 1) {
      // TABR-08: ذيل قد يكون تقدمًا حيًا داخل الشريحة
      // لا مستعادًا بعدها؛ قصّ الشريحة معه حتى لا
      // يتجاوز slice_len نهاية المرآة.
      if (base + static_cast<int>(entries.size()) >
          static_cast<int>(merged.size()) - 1)
        entries.pop_back();
      merged.pop_back();
    } else {
      // الحالي آخرها والشريحة الحية تبدأ من أولها:
      // قصّ الأقدم الحي نفسه مع تقصير الشريحة وضبط
      // موضع الحالي داخلها (كان يُقرأ entries[current]
      // بعد الإزاحة فيشير لإدخال آخر).
      merged.erase(merged.begin());
      --new_index;
      if (entries.size() > 1) {
        entries.erase(entries.begin());
        if (current_adj > 0) --current_adj;
      }
    }
  }
  tab.nav.entries = merged;
  tab.nav.index = new_index;
  tab.nav.base = base;
  tab.nav.slice_len = std::clamp(
      static_cast<int>(entries.size()), 0,
      static_cast<int>(merged.size()) - base);
  tab.current_post = entries[current_adj].post;
  if (changed) {
    std::string scrolls;
    for (const auto& e : merged)
      scrolls += (scrolls.empty() ? "" : ",") +
                 std::to_string(static_cast<long long>(e.scroll_y));
    Log("TABSTATE_CAPTURED",
        "tab=" + std::to_string(i) +
            " entries=" + std::to_string(merged.size()) +
            " index=" + std::to_string(new_index) +
            " base=" + std::to_string(base) +
            " scrolls=" + scrolls +
            (tab.current_post ? " post=1" : "") +
            (private_window_ ? " private=1" : ""));
    RequestCoalescedUi(false, true, true);  // H4
  }
}

void ShellWindow::ArmPendingScroll(Tab& tab) {
  tab.has_pending_scroll = false;
  if (tab.nav.index < 0 ||
      tab.nav.index >= static_cast<int>(tab.nav.entries.size()))
    return;
  const NavEntryState& e = tab.nav.entries[tab.nav.index];
  if (e.url != StripUserinfo(tab.url)) return;  // TABR-01
  if (e.scroll_x <= 0 && e.scroll_y <= 0) return;
  tab.has_pending_scroll = true;
  tab.pending_scroll_x = ClampScroll(e.scroll_x);
  tab.pending_scroll_y = ClampScroll(e.scroll_y);
  tab.pending_scroll_url = e.url;
}

void ShellWindow::CreateTabBrowser(Tab& tab, const std::string& load_url) {
  // HARD-01: عرض قديم لم يُدمَّر بعد لا يُكتب فوقه فيتسرب.
  if (tab.view) DestroyTabBrowser(tab);
  CefBrowserSettings settings;
  settings.background_color = color::kBg;
  tab.view = CefBrowserView::CreateBrowserView(
      client_, load_url, settings, PrivateExtraInfo(), request_context_,
      this);
  size_t index = static_cast<size_t>(&tab - tabs_.data());
  tab.view->SetVisible(index == active_);
  content_->AddChildView(tab.view);
  if (tab.view->GetBrowser())
    tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
}


// TABSTATE: رجوع/تقدم خارج شريحة المتصفح الحي (سجل
// مستعاد بعد تعليق/إعادة تشغيل) بإعادة إنشاء العرض على
// الإدخال الهدف واستعادة تمريره، كاستئناف معلَّق تمامًا؛
// إدخالات POST تُتخطى فلا GET صامت لهدف POST.
void ShellWindow::BackForward(bool back) {
  auto browser = ActiveBrowser();
  if (browser && (back ? browser->CanGoBack()
                        : browser->CanGoForward())) {
    if (back) browser->GoBack();
    else browser->GoForward();
  } else {
    HostBackForward(back);
  }
  RefreshChrome();
}

bool ShellWindow::HostBackForward(bool back) {
  Tab* tab = ActiveTab();
  if (!tab || tab->suspended || tab->nav.index < 0) return false;
  int step = back ? -1 : 1;
  int target = tab->nav.index + step;
  while (target >= 0 &&
         target < static_cast<int>(tab->nav.entries.size()) &&
         tab->nav.entries[target].post)
    target += step;
  if (target < 0 || target >= static_cast<int>(tab->nav.entries.size()))
    return false;
  int from = tab->nav.index;
  tab->nav.index = target;
  tab->nav.base = target;
  tab->nav.slice_len = 1;
  tab->url = tab->nav.entries[target].url;
  tab->title = tab->nav.entries[target].title.empty()
                   ? tab->title
                   : tab->nav.entries[target].title;
  tab->scroll_x = tab->nav.entries[target].scroll_x;
  tab->scroll_y = tab->nav.entries[target].scroll_y;
  tab->current_post = false;
  tab->last_active_s = NowS();
  ArmPendingScroll(*tab);
  CreateTabBrowser(*tab, LoadUrlFor(tab->url));
  Log(back ? "TABSTATE_HOST_BACK" : "TABSTATE_HOST_FORWARD",
      "from=" + std::to_string(from) + " to=" + std::to_string(target) +
          " entries=" + std::to_string(tab->nav.entries.size()) +
          " scroll_y=" +
          std::to_string(static_cast<long long>(tab->scroll_y)) +
          (private_window_ ? " private=1" : ""));
  RebuildTabStrip();
  RefreshChrome();
  SaveSession();
  return true;
}

bool ShellWindow::SuspendTab(size_t index) {
  if (index >= tabs_.size() || index == active_) return false;
  Tab& tab = tabs_[index];
  if (tab.suspended || tab.pinned || tab.url.rfind("onyx://", 0) == 0)
    return false;
  // H2/H5: تنزيل جارٍ من هذا التبويب يمنع تعليقه؛
  // تدمير المتصفح يقطع التنزيل قبل اكتماله.
  if (tab.active_downloads > 0) {
    Log("TAB_SUSPEND_SKIPPED_DOWNLOAD",
        "index=" + std::to_string(index) + " active=" +
            std::to_string(tab.active_downloads));
    return false;
  }
  // TEAM11 بوابة أخيرة قبل التدمير الفعلي، داخل
  // SuspendTab نفسه لا عند المستدعين فقط: أي مسار حالي
  // أو مستقبلي يصل هنا لا يعلّق تبويبًا صوتيًا (غير
  // مكتوم) أو فيه نموذج غير محفوظ، ولا يعلّق بقياس
  // بائت/غائب مهما طال الخمول أو صمت العارض. لا مخرج
  // «غير مقاس» بعد الآن: عارض محجوب/بطيء تحت الحمل كان
  // يُعلَّق بعد 45ث خمول و15ث طلبات ولو فيه نموذج/صوت
  // لم يُقَس قط — فقدان بيانات بعكس وعد الواجهة. ثمن
  // الحماية معلن: تبويب عارضه محجوب يحتفظ بذاكرته حتى
  // يرد أو يغلقه المستخدم. مخططات لا تُقاس (data:/
  // about:) لا تُعلَّق أصلًا؛ http/https/file تُقاس.
  bool measurable = tab.url.rfind("http://", 0) == 0 ||
                    tab.url.rfind("https://", 0) == 0 ||
                    tab.url.rfind("file://", 0) == 0;
  if (!measurable) {
    Log("TAB_SUSPEND_SKIPPED_PROTECTED",
        "index=" + std::to_string(index) +
            " reason=unmeasurable-scheme");
    return false;
  }
  if (TabSuspendProtected(tab)) {
    LogSuspendProtectedOnce(index);
    return false;
  }
  // REGRESSION (REDSR-01): طلب مستند معلّق في Fetch
  // لهذا المتصفح (تنقّل رئيسي POST لم يُتعرَّف إطاره
  // بعد، أو object بانتظار مالكه) يعني تنقّلًا لم يصل
  // الخادم ولا علم POST له بعد؛ قياس الحالة يرى الصفحة
  // القديمة هادئة وis_loading كاذبة فكان التبويب
  // يُدمَّر وPOSTه معلّق (17/2 حتميًا). فشل مغلق:
  // لا تعليق حتى يُستأنف الطلب (مهلة المالك 3ث REGR-02 حدّ
  // أقصى) ثم يحسم علم POST/الحماية في الدورة التالية.
  if (client_ && tab.browser_id != 0) {
    int fetch_pending = client_->ObjectFetchPending(tab.browser_id);
    if (fetch_pending > 0) {
      Log("TAB_SUSPEND_DEFERRED_FETCH",
          "index=" + std::to_string(index) +
              " pending=" + std::to_string(fetch_pending));
      return false;
    }
  }
  if (TabStateBlocksSuspend(tab)) {
    double age_s = NowS() - tab.state_measured_s;
    Log("TAB_SUSPEND_SKIPPED_STALE_STATE",
        "index=" + std::to_string(index) + " age_ms=" +
            std::to_string(age_s > 1e6
                               ? -1LL
                               : static_cast<long long>(age_s * 1000)) +
            " requests=" + std::to_string(tab.state_requests) +
            " loading=" + (tab.is_loading ? "1" : "0"));
    RequestTabState(tab, true);
    return false;
  }
  // TABSTATE: لقطة أخيرة قبل التدمير (مرآة آخر تنقّل
  // موجودة أصلًا من LoadEnd/العنوان؛ هذه تحدّث العنوان).
  CaptureNavState(tab, true);
  // TABR-04: اللقطة لم تصل بعد فعلم POST قد يكون
  // بائتًا (POST حديث لم تلتقطه لقطة سابقة)؛ أجّل
  // التعليق لدورة المؤقّت التالية بدل قرار أعمى.
  // لقطة لا ترد أبدًا تبقي التبويب مفتوحًا (فشل مغلق
  // معلن) ويُعاد طلبها كل محاولة.
  if (tab.nav_snapshot_pending_gen != 0) {
    Log("TAB_SUSPEND_DEFERRED_NAV",
        "index=" + std::to_string(index) + " age_ms=" +
            std::to_string(static_cast<long long>(
                (NowS() - tab.nav_snapshot_requested_s) * 1000)));
    return false;
  }
  if (tab.nav_current_unknown) {
    Log("TAB_SUSPEND_SKIPPED_POST",
        "index=" + std::to_string(index) + " reason=nav-unknown");
    return false;
  }
  // إدخال حالي POST لا يُعلَّق: الاستئناف GET صامت قد
  // يغيّر معنى الصفحة، كحماية النموذج غير المحفوظ.
  if (tab.current_post) {
    Log("TAB_SUSPEND_SKIPPED_POST", "index=" + std::to_string(index));
    return false;
  }
  // تعليق فعلي: تدمير متصفح التبويب (HARD-01 عبر
  // DestroyTabBrowser/DoClose) مع إبقاء مرآة سجل التنقل
  // والتمرير للاستئناف عند التفعيل. البوابة أعلاه ضمنت
  // قياسًا طازجًا (<=2ث من لحظة قياس العارض) بلا صوت
  // ولا نموذج غير محفوظ؛ لا تعليق غير مقاس أبدًا.
  long long measured_age_ms = static_cast<long long>(
      (NowS() - tab.state_measured_s) * 1000);
  int suspended_browser_id = tab.browser_id;  // SUSPENDMEM
  DestroyTabBrowser(tab);
  tab.browser_id = 0;
  tab.suspended = true;
  tab.has_pending_scroll = false;
  Log("TAB_SUSPENDED",
      "index=" + std::to_string(index) +
          " browser=" + std::to_string(suspended_browser_id) + " " +
          SafeUrlForLog(tab.url) +
          " entries=" + std::to_string(tab.nav.entries.size()) +
          " nav_index=" + std::to_string(tab.nav.index) +
          " scroll_y=" +
          std::to_string(static_cast<long long>(tab.scroll_y)) +
          " measured_age_ms=" + std::to_string(measured_age_ms));
  RequestCoalescedUi(true, false, true);  // H4: تعليق جماعي دفعة واحدة
  return true;
}

void ShellWindow::ResumeTab(size_t index) {
  if (index >= tabs_.size()) return;
  Tab& tab = tabs_[index];
  if (!tab.suspended) return;
  tab.suspended = false;
  tab.last_active_s = NowS();
  tab.state_measured_s = -1e9;  // عارض جديد لم يُقَس بعد
  tab.measured_href.clear();
  tab.audible = false;
  tab.has_unsaved_form = false;
  tab.protected_log_for_measured_s = -1e9;
  tab.state_requests = 0;
  tab.first_state_request_s = -1e9;
  tab.last_state_request_s = -1e9;
  tab.active_downloads = 0;  // عارض جديد بلا تنزيلات
  // TABSTATE: المتصفح الجديد شريحته إدخال واحد هو
  // الحالي؛ ما قبله/بعده في المرآة رجوع/تقدم مضيف.
  if (tab.nav.index >= 0 &&
      tab.nav.index < static_cast<int>(tab.nav.entries.size()) &&
      tab.nav.entries[tab.nav.index].url == StripUserinfo(tab.url)) {
    tab.nav.base = tab.nav.index;
    tab.nav.slice_len = 1;
    tab.scroll_x = tab.nav.entries[tab.nav.index].scroll_x;
    tab.scroll_y = tab.nav.entries[tab.nav.index].scroll_y;
    ArmPendingScroll(tab);
  }
  CreateTabBrowser(tab, LoadUrlFor(tab.url));
  Log("TAB_RESUMED",
      "index=" + std::to_string(index) + " " +
          SafeUrlForLog(tab.url) +
          " entries=" + std::to_string(tab.nav.entries.size()) +
          " nav_index=" + std::to_string(tab.nav.index) +
          " scroll_y=" +
          std::to_string(static_cast<long long>(tab.scroll_y)));
  RebuildTabStrip();
  SaveSession();
}

// TABSTATE اختبار فقط (--actions-after): أفعال مجدولة
// بنفس مسارات المستخدم (تنقّل شريط عنوان، تفعيل تبويب،
// زرا رجوع/تقدم، تعليق خاملة) لا مسار جانبي.
void ShellWindow::RunTestAction(const std::string& action,
                                const std::string& arg) {
  Log("TEST_ACTION", action);
  if (action == "navigate") {
    NavigateActive(arg);
  } else if (action == "activate") {
    ActivateTab(static_cast<size_t>(std::atoi(arg.c_str())));
  } else if (action == "back") {
    if (auto browser = ActiveBrowser();
        browser && browser->CanGoBack())
      browser->GoBack();
    else
      HostBackForward(true);
  } else if (action == "forward") {
    if (auto browser = ActiveBrowser();
        browser && browser->CanGoForward())
      browser->GoForward();
    else
      HostBackForward(false);
  } else if (action == "scroll") {
    if (auto browser = ActiveBrowser()) {
      char js[128];
      std::snprintf(js, sizeof(js),
                    "(function(){try{window.scrollTo(0,%.1f)}"
                    "catch(e){}})()",
                    ClampScroll(std::atof(arg.c_str())));
      browser->GetMainFrame()->ExecuteJavaScript(
          js, browser->GetMainFrame()->GetURL(), 0);
    }
  } else if (action == "extract-scroll") {
    ExtractActivePage("scroll-state", "");
  } else if (action == "find") {
    // TEAM14 اختبار فقط: شريط بحث المضيف نفسه بنص
    // صريح (لا حقن لوحة مفاتيح في الاختبار الآلي).
    ShowFindBar();
    if (find_field_) find_field_->SetText(arg);
    RunFind(true, false);
  } else if (action == "find-next") {
    RunFind(true, true);
  } else if (action == "find-close") {
    CloseFindBar();
  } else if (action == "print-system") {
    // TEAM15 اختبار فقط: طباعة نظام بنفس مسار
    // القائمة/الاختصار (PrintActive) لا مسار جانبي.
    PrintActive(false);
  } else if (action == "print-pdf") {
    PrintActive(true);
  } else if (action == "click-form") {
    // REGR-06 اختبار فقط: نقر زر نموذج في صفحة داخلية
    // بنقر فأرة موثوق (SendMouseClickEvent) لا تنقّل
    // لرابط فعل ولا element.click() اصطناعي. العارض
    // يرجع مستطيل الزر (scrollIntoView أولًا) والمضيف
    // ينقر مركزه؛ صفحات الويب ممنوعة هنا صراحة.
    if (auto browser = ActiveBrowser();
        browser && browser->GetMainFrame() && ActiveTab() &&
        ActiveTab()->url.rfind("onyx://", 0) == 0) {
      auto msg = CefProcessMessage::Create("onyx-test-click-form");
      msg->GetArgumentList()->SetString(0, arg);
      browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
    } else {
      Log("TEST_CLICK_FORM", "rejected-non-internal");
    }
  } else if (action == "suspend-inactive") {
    SuspendInactive(true);
  } else if (action == "once-new-private-window" ||
             action == "once-close-window") {
    // H1 اختبار فقط: أفعال مجدولة تُجدول في كل نافذة
    // تُفتح؛ once- تُنفذ مرة واحدة في العملية كلها حتى
    // تُفتح خاصة من داخلها ثم تُغلق نافذة بينما أخرى
    // حية (إثبات حارس مهام النافذة المدمرة بنافذتين).
    static std::set<std::string> consumed;
    if (!consumed.insert(action).second) return;
    if (action == "once-new-private-window") {
      auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
      priv->Create();
      Log("PRIVATE_WINDOW", "opened-test-action");
    } else {
      CloseWindow();
    }
  }
}

void ShellWindow::RequestTabState(Tab& tab, bool force) {
  if (closing_ || !tab.view || !tab.view->GetBrowser()) return;  // H1
  double now = NowS();
  // H4: طلب حالة IPC لكل تبويب خامل كل ثانية كان ضغطًا
  // دائمًا على الواجهة والعارضين؛ طلب واحد كل 5 ثوانٍ
  // للتبويب يكفي لقرار تعليق عتبته بالثواني/الدقائق.
  // المغادرة/التنقّل/التعليق القسري تفرض طلبًا فوريًا.
  if (!force && now - tab.last_state_request_s < 5) return;
  if (tab.state_requests == 0) tab.first_state_request_s = now;
  ++tab.state_requests;
  tab.last_state_request_s = now;
  // TABR-03: قياس كل إطار فرعي برسالة عملية لإطاره
  // نفسه (عبر الأصل في عارضه الخاص)، لا DOM الرئيسي
  // وحده؛ الردود تُجمع بـnonce هذا الطلب، وإطار لا
  // يرد يبقي القياس ناقصًا فلا تعليق (فشل مغلق).
  unsigned long long nonce = ++tab.state_nonce;
  tab.subframe_pending = 0;
  tab.subframe_audible = false;
  tab.subframe_unsaved = false;
  auto browser = tab.view->GetBrowser();
  auto msg = CefProcessMessage::Create("onyx-tab-state");
  msg->GetArgumentList()->SetInt(0, static_cast<int>(nonce));
  browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
  std::vector<CefString> frame_ids;
  browser->GetFrameIdentifiers(frame_ids);
  size_t subframes = 0;
  for (auto& fid : frame_ids) {
    auto frame = browser->GetFrameByIdentifier(fid);
    if (!frame || frame->IsMain()) continue;
    ++subframes;
    if (subframes > 32) {
      // إطارات أكثر من حد القياس: مجهول معلن يحجب
      // التعليق بدل ادعاء قياس كامل.
      tab.subframe_unsaved = true;
      Log("TAB_STATE_SUBFRAME_CAP", "frames=" +
          std::to_string(frame_ids.size()));
      break;
    }
    auto sub = CefProcessMessage::Create("onyx-tab-state-sub");
    sub->GetArgumentList()->SetInt(0, static_cast<int>(nonce));
    frame->SendProcessMessage(PID_RENDERER, sub);
    ++tab.subframe_pending;
  }
}

// TEAM11/SUSP-01: لا تعليق إلا بقياس طازج (<=2ث من
// لحظة قياس العارض نفسه، لا لحظة وصول الرد للمضيف —
// رد متأخر تحت الحمل كان يُختم «الآن» فيبدو طازجًا
// وهو قديم) لصفحة التبويب الحالية نفسها بعد اكتمال
// تحميلها؛ المستدعي يطلب قياسًا فوريًا عند التأجيل
// فيصل الرد ويُحسم القرار في الدورة التالية بأعلام
// الصفحة الفعلية. لا استثناء لعارض صامت: مخرج
// «غير مقاس» السابق (خمول>=45ث و3 طلبات/15ث) أُلغي
// لأنه يعلّق نموذجًا/صوتًا لم يُقَس قط تحت الحمل.
// حد باقٍ معلن: سباق <=2ث بين قياس العارض والتدمير
// (سكربت يبدأ صوتًا/يوسّخ نموذجًا داخل النافذة)؛
// التبويب خامل فلا كتابة مستخدم فيه، ولا قناة قياس
// متزامنة آمنة من خيط الواجهة في CEF.
static constexpr double kSuspendFreshSeconds = 2.0;
bool ShellWindow::TabStateBlocksSuspend(const Tab& tab) const {
  bool measurable = tab.url.rfind("http://", 0) == 0 ||
                    tab.url.rfind("https://", 0) == 0 ||
                    tab.url.rfind("file://", 0) == 0;
  if (!measurable) return true;
  bool fresh = !tab.is_loading && tab.measured_href == tab.url &&
               NowS() - tab.state_measured_s <= kSuspendFreshSeconds;
  // TABR-03: إطار فرعي لم يرد بعد = قياس ناقص.
  return !fresh || tab.subframe_pending > 0;
}

bool ShellWindow::TabSuspendProtected(const Tab& tab) const {
  // صوت مشغّل غير مكتوم أو نموذج غير محفوظ بآخر قياس
  // مقبول لصفحته الحالية. المكتوم قابل للتعليق بسياسة
  // Memory Saver القائمة (حد معلن: موضع تشغيله يضيع).
  return ((tab.audible || tab.subframe_audible) && !tab.muted) ||
         tab.has_unsaved_form || tab.subframe_unsaved;
}

void ShellWindow::LogSuspendProtectedOnce(size_t index) {
  if (index >= tabs_.size()) return;
  Tab& tab = tabs_[index];
  if (tab.protected_log_for_measured_s == tab.state_measured_s) return;
  tab.protected_log_for_measured_s = tab.state_measured_s;
  bool audible = (tab.audible || tab.subframe_audible) && !tab.muted;
  bool unsaved = tab.has_unsaved_form || tab.subframe_unsaved;
  std::string reason = audible
                           ? (unsaved ? "audible+unsaved-form" : "audible")
                           : "unsaved-form";
  Log("TAB_SUSPEND_SKIPPED_PROTECTED",
      "index=" + std::to_string(index) + " reason=" + reason);
}

int ShellWindow::SuspendFlags(const Tab& tab) const {
  int flags = (tab.pinned ? 2 : 0) |
              (tab.url.rfind("onyx://", 0) == 0 ? 16 : 0);
  // S6-06: صوت/نموذج مقاسان فعلًا من العارض، لا افتراض.
  if (tab.audible && !tab.muted) flags |= 4;
  if (tab.has_unsaved_form) flags |= 8;
  return flags;
}

void ShellWindow::SuspendInactive(bool force) {
  int done = 0;
  bool deferred_fresh = false;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_ || tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(NowS() - tabs_[i].last_active_s);
    // SUSP-01: بلا قياس طازج لصفحة التبويب الحالية لا
    // تعليق؛ اطلب فورًا وأجّل (قسري يعيد المحاولة مرة
    // بعد وصول الرد بدل أن يضيع طلب المستخدم).
    if (client_ && tabs_[i].browser_id != 0 &&
        client_->ObjectFetchPending(tabs_[i].browser_id) > 0) {
      Log("TAB_SUSPEND_DEFERRED_FETCH",
          "index=" + std::to_string(i) + " pending=" +
              std::to_string(
                  client_->ObjectFetchPending(tabs_[i].browser_id)));
      continue;
    }
    if (TabStateBlocksSuspend(tabs_[i])) {
      RequestTabState(tabs_[i], true);
      Log("SUSPEND_DEFERRED_FRESH_STATE", "tab=" + std::to_string(i));
      deferred_fresh = true;
      continue;
    }
    int flags = SuspendFlags(tabs_[i]);
    if (TabSuspendProtected(tabs_[i])) LogSuspendProtectedOnce(i);
    bool yes = force
                   ? onyx_tab_should_suspend(999999, flags, 1, 1, 1) == 1
                   : onyx_tab_should_suspend(idle, flags, 1, 0,
                                             g_opt.suspend_idle_override) == 1;
    if (yes && SuspendTab(i)) ++done;
  }
  Log("SUSPEND_INACTIVE", "suspended=" + std::to_string(done));
  if (force && deferred_fresh && !force_suspend_retry_pending_) {
    force_suspend_retry_pending_ = true;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              self->force_suspend_retry_pending_ = false;
              if (!self->closing_) self->SuspendInactive(true);
            },
            CefRefPtr<ShellWindow>(this)),
        1500);
  }
}

void ShellWindow::CheckSuspendTimer() {
  if (closing_) return;  // SOAK-04: لا تعليق/إعادة جدولة بعد الإغلاق
  double now = NowS();
  // H4: وضع موفر الذاكرة يُقرأ عند تغيّر الملف فقط
  // (مفتاح mtime+حجم) لا فتح/قراءة قرص كل ثانية.
  {
    std::string path = DataDir() + "/memory-saver.txt";
    std::error_code ec;
    auto mtime = std::filesystem::last_write_time(path, ec);
    auto size = std::filesystem::file_size(path, ec);
    std::string key = ec ? "none"
                         : std::to_string(mtime.time_since_epoch().count()) +
                               ":" + std::to_string(size);
    if (!memory_saver_cached_ || key != memory_saver_cache_key_) {
      memory_saver_cached_ = true;
      memory_saver_cache_key_ = key;
      std::string mode_text;
      std::ifstream in(path);
      if (in) std::getline(in, mode_text);
      memory_saver_mode_ =
          mode_text == "off" ? 0 : (mode_text == "maximum" ? 2 : 1);
    }
  }
  int mode = memory_saver_mode_;
  // H4: /proc/meminfo كل 5 ثوانٍ لا كل ثانية؛ ضغط
  // الذاكرة لا ينقلب بمعنى قرار التعليق أسرع من ذلك.
  if (now - meminfo_read_s_ >= 5) {
    meminfo_read_s_ = now;
    std::ifstream in("/proc/meminfo");
    std::string key;
    long long val;
    std::string unit;
    while (in >> key >> val >> unit) {
      if (key == "MemTotal:") mem_total_kb_ = val;
      if (key == "MemAvailable:") mem_avail_kb_ = val;
    }
  }
  bool pressure = mem_total_kb_ > 0 &&
                  (mem_avail_kb_ < 1536 * 1024 ||
                   mem_avail_kb_ * 5 < mem_total_kb_);
  // TABSTATE: تمرير النشط يُقاس كل ~10 ثوانٍ (حفظه
  // مخنوق 10 ثوانٍ أصلًا) حتى تحفظ الجلسة موضعه قبل
  // إغلاق/انهيار (لا تعليق له).
  if (active_ < tabs_.size() && !tabs_[active_].suspended &&
      tabs_[active_].url.rfind("http", 0) == 0 &&
      now - tabs_[active_].state_measured_s > 10)
    RequestTabState(tabs_[active_]);
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_ || tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(now - tabs_[i].last_active_s);
    // H4: قياس صوت/نموذج للخاملة عند الاقتراب من عتبة
    // تعليق محتملة (خمول >=20ث) أو قياس أقدم من 60ث،
    // لا IPC لكل تبويب كل 5 ثوانٍ للأبد. عند عتبة
    // التعليق الفعلية يكون القياس حديثًا كما قبل.
    if (tabs_[i].url.rfind("http", 0) == 0 &&
        now - tabs_[i].state_measured_s > 5 &&
        (idle >= 20 || now - tabs_[i].state_measured_s > 60))
      RequestTabState(tabs_[i]);
    int flags = SuspendFlags(tabs_[i]);
    // إعداد المستخدم (دقائق خمول) عتبة صريحة ما لم يكن
    // موفر الذاكرة موقوفًا؛ تجاوز الاختبار يسبقه.
    int idle_override = g_opt.suspend_idle_override;
    if (idle_override <= 0 && mode != 0 && g_profile.suspend_idle_minutes > 0)
      idle_override = g_profile.suspend_idle_minutes * 60;
    // SUSP-01: بلوغ عتبة الخمول (بغض النظر عن أعلام
    // صوت/نموذج قديمة) يطلب قياسًا طازجًا لصفحة
    // التبويب الحالية ويؤجل القرار لدورة تالية؛ لا
    // تعليق بقياس قديم/قبل التحميل أبدًا.
    int idle_flags = flags & ~(4 | 8);
    if (onyx_tab_should_suspend(idle, idle_flags, mode, pressure ? 1 : 0,
                                idle_override) != 1)
      continue;
    // REGR-03: بوابة Fetch قبل تأجيل القياس البائت؛
    // ترتيب المؤقّت السابق كان يحجب سطر
    // TAB_SUSPEND_DEFERRED_FETCH دائمًا (قياس بائت/
    // تحميل يسبق SuspendTab) فلم تُمارس البوابة بسجل
    // في 3 محاولات إجبار. طلب معلّق = لا تعليق،
    // والسبب المسجّل هو Fetch نفسه.
    if (client_ && tabs_[i].browser_id != 0) {
      int fetch_pending =
          client_->ObjectFetchPending(tabs_[i].browser_id);
      if (fetch_pending > 0) {
        Log("TAB_SUSPEND_DEFERRED_FETCH",
            "index=" + std::to_string(i) +
                " pending=" + std::to_string(fetch_pending));
        continue;
      }
    }
    if (TabStateBlocksSuspend(tabs_[i])) {
      if (now - tabs_[i].last_state_request_s >= 2) {
        RequestTabState(tabs_[i], true);
        Log("SUSPEND_DEFERRED_FRESH_STATE",
            "tab=" + std::to_string(i));
      }
      continue;
    }
    if (TabSuspendProtected(tabs_[i])) {
      LogSuspendProtectedOnce(i);
      continue;
    }
    if (onyx_tab_should_suspend(idle, flags, mode, pressure ? 1 : 0,
                                idle_override) == 1)
      SuspendTab(i);
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce([](CefRefPtr<ShellWindow> self) {
        self->CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(this)),
      1000);
}

void ShellWindow::NoteSubframeState(int browser_id, bool audible,
                                    bool unsaved_form,
                                    unsigned long long nonce) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = tabs_[i];
  if (nonce == 0 || nonce != tab.state_nonce) return;  // رد طلب قديم
  if (tab.subframe_pending > 0) --tab.subframe_pending;
  tab.subframe_audible = tab.subframe_audible || audible;
  tab.subframe_unsaved = tab.subframe_unsaved || unsaved_form;
}

void ShellWindow::NotePdfDecision(int browser_id,
                                  const std::string& url, int code) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = tabs_[i];
  if (code == 0 || code == 1 || code == 2 || code == -1) {
    tab.pdf_decision = code;
    tab.pdf_url = url;
    if (code == 0) {
      tab.pdf_load_end_s = -1e9;  // حتى LoadEnded
      // مستند جديد: إشارة جاهزية سابقة لا تسري عليه.
      tab.pdf_viewer_ready = false;
      tab.pdf_viewer_pages = 0;
    }
  } else if (code == 3 && tab.pdf_decision == 0 &&
             PdfUrlBase(url) != PdfUrlBase(tab.pdf_url)) {
    tab.pdf_decision = -99;
    tab.pdf_url.clear();
    tab.pdf_load_end_s = -1e9;
    tab.pdf_viewer_ready = false;
    tab.pdf_viewer_pages = 0;
  }
}

// TEAM15-HOST: إشارة المكوّن نفسه (عدد صفحات معلن
// من شريط أدوات العارض عبر جلسة DevTools لإطاره).
// تُقبل لتبويب PDF بقرار MIME وحده، وتُسجَّل بزمنها
// من انتهاء تحميل المستند قياسًا لا قرارًا.
void ShellWindow::NotePdfViewerReady(int browser_id, int pages) {
  int i = TabIndexForBrowser(browser_id);
  // pages قد يكون 0: هذا البناء لا يعرض عدد
  // الصفحات في DOM المكوّن (لا #numPages ولا
  // خاصية ولا مصغّرات، مقاس)؛ إشارة الجاهزية
  // هي محدّد الصفحة والمكوّن الإضافي، لا العدد.
  if (i < 0) return;
  Tab& tab = tabs_[i];
  if (tab.pdf_decision != 0 || tab.pdf_viewer_ready) return;
  tab.pdf_viewer_ready = true;
  tab.pdf_viewer_pages = pages;
  long long elapsed_ms =
      tab.pdf_load_end_s > -1e8
          ? static_cast<long long>((NowS() - tab.pdf_load_end_s) * 1000)
          : -1;
  Log("PDF_VIEWER_READY",
      "pages=" + std::to_string(pages) +
          " via=component-signal elapsed_ms=" +
          std::to_string(elapsed_ms));
}

// TEAM14-INTEGRATION: بحث الشريط بجلسة Rust لكل
// متصفح — بدء عند استعلام جديد (فاسد/متجاوز حد
// يُرفض كله بلا بحث مقصوص)، وخطوة تالي/سابق تعرض
// الموضع الملتف من Rust فورًا ثم يؤكده عدّ المحرك
// في NoteFindResult. الحركة نفسها بـhost->Find كما
// كانت؛ نص الاستعلام لا يُسجَّل أبدًا.
void ShellWindow::RunFind(bool forward, bool step) {
  auto browser = ActiveBrowser();
  if (!browser || !find_field_) return;
  std::string query = find_field_->GetText().ToString();
  int browser_id = browser->GetIdentifier();
  if (query.empty()) {
    if (find_browser_id_) onyx_pdf_find_close(find_browser_id_);
    find_browser_id_ = 0;
    find_query_.clear();
    find_count_known_ = 0;
    if (find_count_) find_count_->SetText("0/0");
    browser->GetHost()->StopFinding(true);
    return;
  }
  bool new_query = query != find_query_ || find_browser_id_ != browser_id;
  if (new_query) {
    if (onyx_pdf_find_begin(browser_id, query.c_str()) != 0) {
      Log("FIND_REJECTED", "defect-pdf-find-query-invalid");
      if (find_count_) find_count_->SetText("0/0");
      return;
    }
    find_query_ = query;
    find_browser_id_ = browser_id;
    find_count_known_ = 0;
    if (find_count_) find_count_->SetText("0/0");
    Log("FIND_BEGIN", "browser=" + std::to_string(browser_id));
  } else if (step) {
    int predicted = onyx_pdf_find_step(browser_id, forward ? 1 : 0);
    if (predicted >= 0 && find_count_)
      find_count_->SetText(std::to_string(predicted) + "/" +
                           std::to_string(find_count_known_));
    Log("FIND_STEP", "active=" + std::to_string(predicted) +
                         " count=" + std::to_string(find_count_known_) +
                         (forward ? " forward=1" : " forward=0"));
  }
  browser->GetHost()->Find(query, forward, false, step && !new_query);
}

void ShellWindow::NoteFindResult(int browser_id, int count, int active,
                                 bool final_update) {
  int shown = onyx_pdf_find_result(browser_id, count, active);
  if (shown < 0) {
    // نتيجة بلا جلسة شريط (بحث داخل تركيز العارض
    // نفسه مثلًا): تُسجَّل بعدّها ولا تُخترع لها جلسة.
    Log("FIND_RESULT_NO_SESSION",
        "browser=" + std::to_string(browser_id) +
            " count=" + std::to_string(count) +
            " active=" + std::to_string(active));
    return;
  }
  if (browser_id == find_browser_id_) {
    find_count_known_ = count;
    if (find_count_)
      find_count_->SetText(std::to_string(shown) + "/" +
                           std::to_string(count));
  }
  Log("FIND_RESULT", "browser=" + std::to_string(browser_id) +
                         " count=" + std::to_string(count) +
                         " active=" + std::to_string(shown) +
                         (final_update ? " final=1" : " final=0"));
}

void ShellWindow::CloseFindBar() {
  if (find_overlay_) find_overlay_->SetVisible(false);
  if (find_browser_id_) onyx_pdf_find_close(find_browser_id_);
  find_browser_id_ = 0;
  find_query_.clear();
  find_count_known_ = 0;
  if (find_count_) find_count_->SetText("0/0");
  if (auto browser = ActiveBrowser()) {
    browser->GetHost()->StopFinding(true);
    browser->GetHost()->SetFocus(true);
  }
  Log("FIND_BAR", "closed");
}

void ShellWindow::PrintActive(bool to_pdf) {
  auto browser = ActiveBrowser();
  if (!browser) return;
  // TEAM14-INTEGRATION (TEAM14-PDF §5-3) + TEAM15:
  // تبويب PDF بقرار MIME لا يُطبع إلا ببوابة Rust
  // جاهزًا؛ قبل جاهزية المكوّن PrintToPDF يطبع
  // هيكل العارض لا المستند (مثبت حيًا TEAM14)،
  // فيُؤجَّل ويُعاد كل ثانية حتى إشارة المكوّن
  // نفسه (عدد صفحات معلن، لا مؤقّت 9 ثوانٍ) بعيب
  // مسجل، وDRM/مخطط/فاسد يغلق فورًا. طباعة النظام
  // تُؤجَّل كذلك بدل حظرها قبل الإشارة. --pdf-out
  // يمر هنا نفسه فينتظر الإشارة.
  if (Tab* tab = ActiveTab();
      tab && tab->pdf_decision == 0 && !tab->pdf_url.empty() &&
      PdfUrlBase(tab->url) == PdfUrlBase(tab->pdf_url)) {
    bool ready = tab->pdf_viewer_ready;
    int gate = onyx_pdf_print_gate(tab->pdf_url.c_str(), ready ? 1 : 0,
                                   tab->pdf_drm_unlicensed ? 1 : 0);
    if (gate == 5) {
      if (++pdf_print_deferrals_ > 60) {
        pdf_print_deferrals_ = 0;
        Log("PDF_PRINT_BLOCKED",
            "code=5 defect-pdf-print-before-viewer-ready "
            "deferrals-exhausted signal=component");
        return;
      }
      Log("PDF_PRINT_DEFERRED",
          "defect-pdf-print-before-viewer-ready deferral=" +
              std::to_string(pdf_print_deferrals_) +
              " waiting=component-signal");
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self, bool to_pdf) {
                if (!self->closing_) self->PrintActive(to_pdf);  // H1
              },
              CefRefPtr<ShellWindow>(this), to_pdf),
          1000);
      return;
    }
    if (gate != 0) {
      Log("PDF_PRINT_BLOCKED",
          "code=" + std::to_string(gate) +
              (gate == 4 ? " defect-pdf-drm-unlicensed-fail-closed"
               : gate == 5
                   ? " defect-pdf-print-before-viewer-ready"
                   : " defect-pdf-print-gate-fail-closed"));
      return;
    }
    pdf_print_deferrals_ = 0;
    Log("PDF_PRINT_GATE",
        "code=0 viewer_ready=1 via=component-signal pages=" +
            std::to_string(tab->pdf_viewer_pages));
  }
  if (!to_pdf) {
    browser->GetHost()->Print();
    Log("PRINT_DIALOG", "opened");
    return;
  }
  std::string path = g_opt.pdf_out;
  if (path.empty()) {
    // S6-04/S6-09: خاصة تحفظ في تنزيلات المستخدم لا بروفايل
    // العادية؛ اسم آمن UTF-8 ومحجوزات ويندوز وفريد.
    std::string dir = private_window_
                          ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                            : "/tmp") +
                                "/Downloads"
                          : g_profile_dir + "/downloads";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::string name = ActiveTab() ? ActiveTab()->title : "page";
    for (auto& c : name)
      if (c == '/' || c == '\\' || c == ':' || c == '\t' || c == '\n' ||
          static_cast<unsigned char>(c) < 0x20)
        c = '_';
    if (name.empty()) name = "page";
    while (name.size() > 80) {
      name.pop_back();
      while (!name.empty() &&
             (static_cast<unsigned char>(name.back()) & 0xC0) == 0x80)
        name.pop_back();
      if (!name.empty() &&
          static_cast<unsigned char>(name.back()) >= 0xC0)
        name.pop_back();
    }
    while (!name.empty() && (name.back() == '.' || name.back() == ' '))
      name.pop_back();
    if (name.empty()) name = "page";
    // S6-09: محجوزات ويندوز كلها وبجذع ما قبل النقطة
    // (CON.foo وCOM1 وLPT9 محجوزة أيضًا).
    std::string stem = name.substr(0, name.find('.'));
    for (auto& c : stem) c = std::toupper(static_cast<unsigned char>(c));
    bool reserved = stem == "CON" || stem == "PRN" || stem == "AUX" ||
                    stem == "NUL" ||
                    (stem.size() == 4 && stem[3] >= '1' && stem[3] <= '9' &&
                     (stem.rfind("COM", 0) == 0 || stem.rfind("LPT", 0) == 0));
    if (reserved) name = "_" + name;
    path = dir + "/" + name + ".pdf";
    for (int n = 1; std::filesystem::exists(path); ++n)
      path = dir + "/" + name + " (" + std::to_string(n) + ").pdf";
  }
  CefPdfPrintSettings settings;
  settings.landscape = false;
  settings.print_background = true;
  settings.scale = 1.0;
  settings.paper_width = 210.0 / 25.4;   // A4 بالإنش (وحدة CEF)
  settings.paper_height = 297.0 / 25.4;
  settings.margin_type = PDF_PRINT_MARGIN_CUSTOM;
  settings.margin_top = settings.margin_bottom = 10.0 / 25.4;
  settings.margin_left = settings.margin_right = 10.0 / 25.4;
  settings.generate_tagged_pdf = true;
  settings.generate_document_outline = true;
  browser->GetHost()->PrintToPDF(path, settings, new PdfCallback());
  Log("PDF_PRINT", path);
}

// لون رقاقة مجموعة من منطق Rust (لوحة Chromium/Brave).
static cef_color_t GroupChipColor(int group_id, bool* black_text,
                                  int color_index = -1) {
  unsigned char rgb[3] = {255, 255, 255};
  int black = color_index >= 0 ? onyx_group_color_index(color_index, rgb)
                               : onyx_group_color(group_id, rgb);
  if (black_text) *black_text = black == 1;
  return CefColorSetARGB(255, rgb[0], rgb[1], rgb[2]);
}

// HARD-03: رقاقة مجموعة زر واحد بصورة حبة ملونة ونص، كما
// رقائق ألوان محرر المجموعة الناجحة. التكديس السابق (لوحة
// Fill فيها صورة ثم زر شفاف) رسم خلفية ثيم بيضاء فوق اللون
// فظهرت الرقاقة بيضاء بلا لون في لقطة مجس مستقلة.
CefRefPtr<CefView> ShellWindow::MakeGroupChip(size_t index,
                                              int width, int height,
                                              bool collapsed_label) {
  bool black_text = true;
  cef_color_t chip_color = GroupChipColor(tabs_[index].group_id,
                                          &black_text,
                                          tabs_[index].group_color);
  // VIS2: رقاقة ممتلئة بلون المجموعة كاملة كما Brave
  // (title_chip_ في brave_tab_group_header.cc يمتد بعرض
  // الرقاقة ولونه لون المجموعة ونصه بأقصى تباين)، لا قطعة
  // ملونة بجانب اسم على الداكن كما HARD-03. البنية كبنية
  // حبة التبويب: شريطا زاوية قوس AA فوق/تحت وصف زر
  // بصورة خلفية كاملة بلون الرقاقة في الوسط، فلا يرسم
  // ثيم CEF مستطيل تولبار فوق اللون.
  std::string label = collapsed_label
      ? std::string()
      : tabs_[index].group_name +
            (collapsed_groups_.count(tabs_[index].group_id) ? "  ›"
                                                            : "  ⌄");
  {
    int truncated = 0;
    int name_px = static_cast<int>(tabs_[index].group_name.size()) * 7;
    int chip_w = onyx_group_chip_layout(name_px + 36, width, &truncated);
    if (!collapsed_label) width = std::max(64, chip_w);
    if (truncated)
      Log("GROUP_CHIP_TRUNCATED", tabs_[index].group_name);
  }
  const int band_h = std::max(2, (height - 24) / 2);
  const int radius = 8;
  auto chip = CefPanel::CreatePanel(
      new SizedPanelDelegate(width, height, color::kStrip));
  chip->SetBackgroundColor(color::kStrip);
  CefBoxLayoutSettings vs;
  vs.horizontal = false;
  vs.inside_border_horizontal_spacing = 0;
  vs.inside_border_vertical_spacing = 0;
  vs.between_child_spacing = 0;
  chip->SetToBoxLayout(vs);
  auto band = [&](bool top) {
    auto b = CefPanel::CreatePanel(
        new SizedPanelDelegate(width, band_h, color::kStrip));
    b->SetBackgroundColor(color::kStrip);
    CefBoxLayoutSettings hs;
    hs.horizontal = true;
    hs.inside_border_horizontal_spacing = 0;
    hs.between_child_spacing = 0;
    auto bl = b->SetToBoxLayout(hs);
    auto corner = [&](bool left) {
      auto c = CefLabelButton::CreateLabelButton(this, "");
      c->SetID(kBtnGroupBase + tabs_[index].group_id);
      c->SetBackgroundColor(color::kStrip);
      c->SetInsets(CefInsets(0, 0, 0, 0));  // VIS2R-03 لا لوح ثيم بالزوايا
      c->SetMinimumSize(CefSize(radius, band_h));
      c->SetMaximumSize(CefSize(radius, band_h));
      auto img = icon::PillCornerR(left, top, radius, band_h, 24,
                                   chip_color, chip_color, color::kStrip);
      c->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      c->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      c->SetImage(CEF_BUTTON_STATE_PRESSED, img);
      c->SetAccessibleName(tabs_[index].group_name);
      return CefRefPtr<CefView>(c);
    };
    auto mid = CefPanel::CreatePanel(new SizedPanelDelegate(
        std::max(1, width - 2 * radius), band_h, chip_color));
    mid->SetBackgroundColor(chip_color);
    pill_bgs_.push_back({mid, chip_color});
    b->AddChildView(corner(true));
    b->AddChildView(mid);
    b->AddChildView(corner(false));
    if (bl) bl->SetFlexForView(mid, 1);
    return b;
  };
  auto btn = CefLabelButton::CreateLabelButton(this, "");
  btn->SetID(kBtnGroupBase + tabs_[index].group_id);
  btn->SetAccessibleName(tabs_[index].group_name);
  btn->SetBackgroundColor(chip_color);
  btn->SetInsets(CefInsets(0, 0, 0, 0));
  // VIS2R-03: النص صورة Pango مشكّلة على لون الرقاقة
  // نفسه بعرضها الكامل (مسار TEAM22 لعنوان التبويب)،
  // فلا لوح ثيم داكن حول النص ولا نص على غير لون
  // مجموعته كما Brave title_chip_.
  auto chip_img = icon::MakeTextImage(
      label, width, 24, black_text ? color::kBlack : color::kWhite,
      chip_color, Rtl(), 13, -1, 0, 0, 0, 0, true);
  btn->SetImage(CEF_BUTTON_STATE_NORMAL, chip_img);
  btn->SetImage(CEF_BUTTON_STATE_HOVERED, chip_img);
  btn->SetImage(CEF_BUTTON_STATE_PRESSED, chip_img);
  btn->SetMinimumSize(CefSize(width, 24));
  btn->SetMaximumSize(CefSize(width, 24));
  auto mid_row = CefPanel::CreatePanel(
      new SizedPanelDelegate(width, 24, chip_color));
  mid_row->SetBackgroundColor(chip_color);
  pill_bgs_.push_back({mid_row, chip_color});
  CefBoxLayoutSettings ms;
  ms.horizontal = true;
  ms.between_child_spacing = 0;
  auto mid_bl = mid_row->SetToBoxLayout(ms);
  mid_row->AddChildView(btn);
  if (mid_bl) mid_bl->SetFlexForView(btn, 1);
  chip->AddChildView(band(true));
  chip->AddChildView(mid_row);
  chip->AddChildView(band(false));
  Log("GROUP_CHIP_FILLED",
      "group=" + std::to_string(tabs_[index].group_id) +
          " width=" + std::to_string(width) +
          " black_text=" + std::to_string(black_text ? 1 : 0));
  return chip;
}

// TEAM9: نبضة أسطح المضيف كل دقيقة: جدولة مكوّنات
// (إعادة جدولة بعد عزل خاصة)، مسح أذونات منتهية،
// وفحص قائمة إضافات محلية عند أول نبضة. الجلب
// الخادمي بوابة مقابلنا في نتائج Rust نفسها.
void ShellWindow::HostSurfaceTick() {
  if (closing_) return;  // H1: لا أحداث أسطح باسم نافذة ميتة
  long long now = static_cast<long long>(std::time(nullptr));
  auto tick = HostSurfaceEvent(
      "component-tick", std::to_string(now) + "\t0\t0\t1");
  if (tick["action"] == "not-scheduled") {
    // فترة عندنا (6 ساعات) لا فترة Brave مخترعة.
    HostSurfaceEvent("component-schedule",
                     std::to_string(now) + "\t21600\t0\t0\t1");
  }
  HostSurfaceEvent("permission-sweep", DataDir());
  if (!host_tick_started_) {
    host_tick_started_ = true;
    if (!private_window_) {
      HostSurfaceEvent("blocklist", DataDir() + "\tstable");
      // TEAM11: تقرير حدود الست من حالة البروفايل
      // الحقيقية مرة عند الإقلاع، كل سطر ببوابته
      // وعيبه (لا قدرة مدّعاة بلا دليل).
      std::string report;
      GateBoundaryEvent("gate-report", DataDir(), &report);
      size_t pos = 0;
      while (pos < report.size()) {
        size_t nl = report.find('\n', pos);
        std::string line = report.substr(
            pos, nl == std::string::npos ? std::string::npos : nl - pos);
        pos = nl == std::string::npos ? report.size() : nl + 1;
        if (line.rfind("gate_line\t", 0) == 0)
          Log("GATE_REPORT", line.substr(10));
      }
    }
  }
  if (!private_window_) {
    // TEAM11: جلب قوائم/PSST/مكوّن من مرآة محلية
    // مضبوطة في البروفايل عبر خط بصمة كامل؛ عند
    // الإقلاع ثم كل ساعة، لا كل نبضة دقيقة.
    static int gate_fetch_ticks = 0;
    if (gate_fetch_ticks++ % 60 == 0) {
      for (const char* kind :
           {"extension-blocklist", "psst-component", "component"}) {
        auto fetch = GateBoundaryEvent(
            "gate-fetch", DataDir() + "\t" + kind);
        (void)fetch;
      }
    }
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](CefRefPtr<ShellWindow> self) { self->HostSurfaceTick(); },
          CefRefPtr<ShellWindow>(this)),
      60000);
}

// TEAM9: معاينة PDF عند المضيف: حجم bitmap من Rust
// ولوحة معاينة ظاهرة بأبعادها؛ الرسم النقطي نفسه
// بوابة PendingHost صريحة (CEF Alloy بلا bitmap PDF).
void ShellWindow::ShowPdfPreview(const std::string& url) {
  auto kv = HostSurfaceEvent("pdf", url + "\t595\t842");
  if (!window_ || kv["action"] != "render-bitmap-pending-host") return;
  int w = std::atoi(kv["width"].c_str());
  int h = std::atoi(kv["height"].c_str());
  // TEAM11: ملف PDF محلي يُرسم فعلًا بالمحرّك
  // النظامي المعزول وتُكتب معاينة BMP في البروفايل؛
  // بعيد يبقى بوابة صريحة بلا جلب مخترع.
  auto gate = GateBoundaryEvent("pdf", DataDir() + "\t" + url);
  bool rendered = gate["action"] == "rendered-local-preview";
  if (rendered) {
    w = std::atoi(gate["width"].c_str());
    h = std::atoi(gate["height"].c_str());
  }
  auto panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(420, 300, color::kSurface));
  panel->SetBackgroundColor(color::kSurface);
  CefBoxLayoutSettings settings;
  settings.horizontal = false;
  settings.inside_border_horizontal_spacing = 16;
  settings.inside_border_vertical_spacing = 14;
  settings.between_child_spacing = 8;
  panel->SetToBoxLayout(settings);
  bool ar = Rtl();
  auto add = [&](const std::string& text, int height) {
    auto btn = CefLabelButton::CreateLabelButton(this, text);
    btn->SetID(0);
    btn->SetBackgroundColor(color::kSurface);
    btn->SetEnabledTextColors(color::kWhite);  // TEAM10
    btn->SetEnabled(false);
    btn->SetHorizontalAlignment(ar ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                   : CEF_HORIZONTAL_ALIGNMENT_LEFT);
    btn->SetMinimumSize(CefSize(388, height));
    btn->SetMaximumSize(CefSize(388, height));
    btn->SetFontList("sans-serif, 14px");
    panel->AddChildView(btn);
  };
  add(ar ? "معاينة PDF" : "PDF preview", 32);
  add(url.size() > 52 ? url.substr(0, 52) : url, 28);
  add((ar ? "حجم bitmap: " : "Bitmap size: ") + std::to_string(w) +
          "×" + std::to_string(h),
      28);
  add(rendered
          ? (ar ? "رُسمت الصفحة الأولى محليًا: pdf-preview.bmp"
                : "First page rendered locally: pdf-preview.bmp")
          : (ar ? "الرسم النقطي: بوابة صريحة " : "Raster: explicit gate ") +
                gate["gate"] + " " + gate["reason"],
      44);
  if (pdf_overlay_) {
    pdf_overlay_->Destroy();
    pdf_overlay_ = nullptr;
  }
  pdf_overlay_ =
      window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, false);
  if (pdf_overlay_) {
    pdf_overlay_->SetBounds(CefRect(g_opt.width / 2 - 210, 110, 420, 300));
    pdf_overlay_->SetVisible(true);
    panel->SetBackgroundColor(color::kSurface);
  }
  Log("PDF_PREVIEW_SHOWN",
      std::to_string(w) + "x" + std::to_string(h) +
          " gate=" + gate["gate"] + " action=" + gate["action"]);
}

// TEAM9: تنفيذ PSST في الصفحة فعلًا: خطوات جديدة من
// Rust بسكربتَي user/policy تُنفَّذ في الإطار الرئيسي
// ثم يُعترف بكل خطوة فلا تُعاد عند تحميل تالٍ.
void ShellWindow::RunPsstForTab(size_t index, const std::string& url) {
  if (index >= tabs_.size() || url.rfind("http", 0) != 0) return;
  std::string raw;
  auto kv = HostSurfaceEvent("psst", DataDir() + "\t" + url, &raw);
  int steps = std::atoi(kv["steps"].c_str());
  if (steps <= 0) return;
  auto browser = tabs_[index].view ? tabs_[index].view->GetBrowser()
                                   : nullptr;
  if (!browser || !browser->GetMainFrame()) return;
  size_t pos = 0;
  int executed = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    if (nl == std::string::npos) break;
    std::string line = raw.substr(pos, nl - pos);
    pos = nl + 1;
    if (line.rfind("psst_step\t", 0) != 0) continue;
    // psst_step \t rule \t version \t user_len \t policy_len
    std::vector<std::string> parts;
    size_t start = 0;
    while (start <= line.size()) {
      size_t tab = line.find('\t', start);
      parts.push_back(line.substr(
          start, tab == std::string::npos ? std::string::npos : tab - start));
      if (tab == std::string::npos) break;
      start = tab + 1;
    }
    if (parts.size() != 5) break;
    size_t user_len = static_cast<size_t>(std::atoll(parts[3].c_str()));
    size_t policy_len = static_cast<size_t>(std::atoll(parts[4].c_str()));
    if (pos + user_len + policy_len > raw.size()) break;
    std::string user_script = raw.substr(pos, user_len);
    std::string policy_script = raw.substr(pos + user_len, policy_len);
    pos += user_len + policy_len;
    if (pos < raw.size() && raw[pos] == '\n') pos++;
    if (!user_script.empty())
      browser->GetMainFrame()->ExecuteJavaScript(user_script, url, 0);
    if (!policy_script.empty())
      browser->GetMainFrame()->ExecuteJavaScript(policy_script, url, 0);
    HostSurfaceEvent("ack-psst",
                     url + "\t" + parts[1] + "\t" + parts[2]);
    executed++;
  }
  Log("PSST_EXECUTED",
      "steps=" + std::to_string(executed) + " gate=" + kv["gate"]);
}

// TEAM9: حدث صفحة من جسر الحقن (DRM/محفظة) عبر
// console: القرار في Rust، والعرض في صفحة الأسطح
// مع سجل صريح. أصل الصفحة وحده، لا محتوى.
void ShellWindow::OnHostPageEvent(const std::string& kind,
                                  const std::string& origin,
                                  const std::string& detail) {
  if (closing_) return;  // H1
  if (kind == "drm") {
    auto kv = HostSurfaceEvent("drm", DataDir() + "\t" + origin);
    if (kv["action"] == "show-opt-in-prompt")
      Log("DRM_PROMPT_PENDING", origin + " id=" + kv["id"]);
    // TEAM11: حد DRM الحي — فحص CDM محلي وإعداد
    // موافقة ونظام مفاتيح، بلا تسجيل/تشغيل مدّعى.
    std::string key_system = detail.empty() ? "com.widevine.alpha" : detail;
    GateBoundaryEvent("drm", DataDir() + "\t" + origin + "\t" + key_system);
  } else if (kind == "wallet") {
    // مزوّد غير مزوّدنا (إضافة): سطح قرار الأصل كما
    // كان؛ مزوّدنا المحقون يمر OnWalletRequest وحده.
    std::string host = onyx::HostOf(origin);
    HostSurfaceEvent("wallet", origin + "\t" + host);
  }
}

// TEAM11: طلب مزوّد محفظة وصل من console بمعرّف
// وطريقة فقط. الأصل من رابط إطار المتصفح هنا، لا
// من نص الرسالة، فصفحة لا تنتحل أصل غيرها. رد JS
// يُنفَّذ في نفس المتصفح إن بقي أصله كما هو.
void ShellWindow::OnWalletRequest(int browser_id, const std::string& url,
                                  long long page_request_id,
                                  const std::string& method) {
  if (closing_) return;  // H1
  char meta_buf[1024];
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_request(DataDir().c_str(), url.c_str(), browser_id,
                                  page_request_id, method.c_str(),
                                  private_window_ ? 1 : 0, &js_len, meta_buf,
                                  sizeof(meta_buf), &status);
  auto kv = ParseTsvMeta(meta_buf);
  std::string js = raw && js_len > 0
                       ? std::string(raw, static_cast<size_t>(js_len))
                       : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_REQUEST", kv["origin"] + " method=" + method +
                            " action=" + kv["action"] +
                            " gate=" + kv["gate"] +
                            " reason=" + kv["reason"]);
  if (kv["action"] == "prompt") {
    long long pending_id = std::atoll(kv["pending_id"].c_str());
    std::string origin = kv["origin"];
    auto* popup = new WalletPopup(
        origin, [self = CefRefPtr<ShellWindow>(this), pending_id, browser_id,
                 origin](std::string decision, std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             int bid, std::string o, std::string d,
                             std::string pw) {
                            shell->ResolveWalletPrompt(pid, bid, o, d, pw);
                            std::fill(pw.begin(), pw.end(), '\0');
                          },
                          self, pending_id, browser_id, origin, decision,
                          password));
          std::fill(password.begin(), password.end(), '\0');
        });
    CefWindow::CreateTopLevelWindow(popup);
    return;
  }
  if (js.empty()) return;
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || !tabs_[i].view || !tabs_[i].view->GetBrowser()) return;
  auto frame = tabs_[i].view->GetBrowser()->GetMainFrame();
  if (!frame || OriginOf(frame->GetURL().ToString()) != kv["origin"]) {
    Log("WALLET_RESPONSE_DROPPED_ORIGIN_CHANGED", kv["origin"]);
    return;
  }
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}


// TEAM12: عميل RPC محفظة عبر شبكة Chromium (TLS
// البروفايل) بمواصفة Rust؛ لا سجل لنقطة ولا جسم
// ولا رد، ومهلة 30ث إلغاء، وسقف رد 1MiB معلّم.
class WalletRpcClient : public CefURLRequestClient {
 public:
  WalletRpcClient(CefRefPtr<ShellWindow> shell, long long rpc_id)
      : shell_(shell), rpc_id_(rpc_id) {}
  void Attach(CefRefPtr<CefURLRequest> request) {
    request_ = request;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<WalletRpcClient> self) {
              if (!self->done_ && self->request_) self->request_->Cancel();
            },
            CefRefPtr<WalletRpcClient>(this)),
        30000);
  }
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    done_ = true;
    int status = 0;
    if (auto response = request->GetResponse()) status = response->GetStatus();
    shell_->WalletRpcDone(rpc_id_, status, body_, truncated_);
    // TEAM13: إخراج الطلب من fetches_ وكسر دورة
    // request<->client؛ كان كل RPC يسرّب عميله وجسمه
    // حتى إغلاق النافذة.
    shell_->ForgetWalletFetch(request);
    request_ = nullptr;
    body_.clear();
    body_.shrink_to_fit();
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (1u << 20)) truncated_ = true;
    if (body_.size() < (1u << 20))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (1u << 20) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;  // لا اعتماد شبكة صامت لنقطة RPC
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  long long rpc_id_;
  CefRefPtr<CefURLRequest> request_;
  std::string body_;
  bool truncated_ = false;
  bool done_ = false;
  IMPLEMENT_REFCOUNTING(WalletRpcClient);
};

// TEAM12: تنفيذ رد محفظة في إطار الطلب نفسه وحده؛
// تغيّر أصل الإطار أو غيابه إسقاط مسجل، لا تنفيذ
// في إطار آخر ولا رئيسي بديل.
void ShellWindow::ExecuteWalletJs(int browser_id,
                                  const std::string& frame_id,
                                  const std::string& origin,
                                  const std::string& js) {
  if (js.empty()) return;
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || !tabs_[i].view || !tabs_[i].view->GetBrowser()) return;
  auto browser = tabs_[i].view->GetBrowser();
  auto frame = frame_id.empty() ? browser->GetMainFrame()
                                : browser->GetFrameByIdentifier(frame_id);
  if (!frame || OriginOf(frame->GetURL().ToString()) != origin) {
    Log("WALLET_RESPONSE_DROPPED_ORIGIN_CHANGED", origin);
    return;
  }
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}

// TEAM12: تصريف نتيجة سطح التوقيع/RPC: نافذة
// موافقة بملخص، أو POST RPC بشبكة Chromium، أو رد
// في إطار الطلب. نقطة RPC والملخص لا يُسجَّلان.
void ShellWindow::HandleWalletSignOutcome(
    std::map<std::string, std::string>& kv, const std::string& payload) {
  int browser_id = std::atoi(kv["browser_id"].c_str());
  std::string frame_id = WalletPctDecode(kv["frame_id"]);
  std::string origin = kv["origin"];
  if (kv["action"] == "prompt" && kv["prompt_kind"] == "connect") {
    // موافقة أصل TEAM11 عبر قناة native (إطار فرعي
    // نفس الأصل أيضًا): نافذة الاتصال نفسها، والرد
    // في إطار الطلب عند الحسم.
    long long pending_id = std::atoll(kv["pending_id"].c_str());
    auto* popup = new WalletPopup(
        origin, [self = CefRefPtr<ShellWindow>(this), pending_id,
                 browser_id, origin, frame_id](std::string decision,
                                                std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             int bid, std::string o, std::string d,
                             std::string pw, std::string fid) {
                            shell->ResolveWalletPrompt(pid, bid, o, d, pw,
                                                       fid);
                            std::fill(pw.begin(), pw.end(), '\0');
                          },
                          self, pending_id, browser_id, origin, decision,
                          password, frame_id));
          std::fill(password.begin(), password.end(), '\0');
        });
    CefWindow::CreateTopLevelWindow(popup);
    return;
  }
  if (kv["action"] == "prompt") {
    long long pending_id = std::atoll(kv["pending_id"].c_str());
    std::string summary = WalletPctDecode(kv["prompt_summary"]);
    auto* popup = new WalletPopup(
        origin,
        [self = CefRefPtr<ShellWindow>(this), pending_id](
            std::string decision, std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             std::string d, std::string pw) {
                            shell->ResolveWalletSignPrompt(pid, d, pw);
                            std::fill(pw.begin(), pw.end(), '\0');
                          },
                          self, pending_id, decision, password));
          std::fill(password.begin(), password.end(), '\0');
        },
        summary, true);
    CefWindow::CreateTopLevelWindow(popup);
    return;
  }
  if (kv["action"] == "rpc") {
    long long rpc_id = std::atoll(kv["rpc_id"].c_str());
    std::string endpoint = WalletPctDecode(kv["rpc_endpoint"]);
    auto request = CefRequest::Create();
    request->SetURL(endpoint);
    request->SetMethod("POST");
    CefRequest::HeaderMap headers;
    headers.insert({"Content-Type", "application/json"});
    request->SetHeaderMap(headers);
    request->SetFlags(UR_FLAG_DISABLE_CACHE | UR_FLAG_STOP_ON_REDIRECT |
                      UR_FLAG_NO_RETRY_ON_5XX);
    auto post = CefPostData::Create();
    auto element = CefPostDataElement::Create();
    element->SetToBytes(payload.size(), payload.data());
    post->AddElement(element);
    request->SetPostData(post);
    auto client =
        new WalletRpcClient(CefRefPtr<ShellWindow>(this), rpc_id);
    auto fetch = CefURLRequest::Create(request, client, RequestContext());
    if (!fetch) {
      Log("WALLET_RPC_CREATE_FAILED", kv["method"]);
      WalletRpcDone(rpc_id, 0, "", false);
      return;
    }
    client->Attach(fetch);
    fetches_.push_back(fetch);
    Log("WALLET_RPC_START", kv["method"] + " origin=" + origin);
    return;
  }
  ExecuteWalletJs(browser_id, frame_id, origin, payload);
}

// TEAM12: طلب مزوّد بقناة native منسوبة للإطار
// الطالب (رابطه ومعرّفه من المتصفح لا نص صفحة)؛
// params للمضيف وحده ولا تدخل سجلًا.
void ShellWindow::OnWalletNativeRequest(int browser_id,
                                        const std::string& url,
                                        const std::string& frame_id,
                                        long long page_request_id,
                                        const std::string& method,
                                        const std::string& params_json) {
  if (closing_) return;  // H1
  bool tab_active = ActiveTab() && ActiveTab()->browser_id == browser_id;
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_request2(
      DataDir().c_str(), url.c_str(), browser_id, frame_id.c_str(),
      page_request_id, method.c_str(), params_json.c_str(),
      private_window_ ? 1 : 0, tab_active ? 1 : 0, &js_len, meta_buf.data(),
      static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_NATIVE_REQUEST",
      kv["origin"] + " method=" + method + " action=" + kv["action"] +
          " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM12: حسم موافقة توقيع؛ كلمة المرور تمر لRust
// مرة واحدة وتُصفَّر هنا ولا تُسجَّل.
void ShellWindow::ResolveWalletSignPrompt(long long pending_id,
                                          const std::string& decision,
                                          const std::string& password) {
  if (closing_) return;  // H1
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_sign_resolve(
      DataDir().c_str(), pending_id, decision.c_str(), password.c_str(),
      &js_len, meta_buf.data(), static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_SIGN_RESOLVE",
      kv["origin"] + " decision=" + decision + " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM12: نتيجة RPC من شبكة Chromium؛ التحقق
// والخطوة التالية في Rust، والجسم لا يُسجَّل.
void ShellWindow::ForgetWalletFetch(CefRefPtr<CefURLRequest> request) {
  fetches_.erase(
      std::remove(fetches_.begin(), fetches_.end(), request),
      fetches_.end());
}

void ShellWindow::WalletRpcDone(long long rpc_id, int http_status,
                                const std::string& body, bool truncated) {
  if (closing_) return;  // H1
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_rpc_result(
      DataDir().c_str(), rpc_id, http_status, body.c_str(),
      truncated ? 1 : 0, &js_len, meta_buf.data(),
      static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_RPC_DONE",
      kv["method"] + " action=" + kv["action"] + " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM11: حسم موافقة أصل؛ كلمة المرور تمر لRust
// مرة واحدة وتُصفَّر هنا، والرد لا يُنفَّذ إلا في
// متصفح الطلب نفسه وبأصله نفسه.
void ShellWindow::ResolveWalletPrompt(long long pending_id, int browser_id,
                                      const std::string& origin,
                                      const std::string& decision,
                                      const std::string& password,
                                      const std::string& frame_id) {
  if (closing_) return;  // H1
  char meta_buf[1024];
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_resolve(DataDir().c_str(), pending_id,
                                  decision.c_str(), password.c_str(),
                                  &js_len, meta_buf, sizeof(meta_buf),
                                  &status);
  auto kv = ParseTsvMeta(meta_buf);
  std::string js = raw && js_len > 0
                       ? std::string(raw, static_cast<size_t>(js_len))
                       : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_RESOLVE", origin + " decision=" + decision +
                            " reason=" + kv["reason"]);
  // TEAM12: رد موافقة الأصل في إطار الطلب نفسه
  // (فرعي نفس الأصل عبر native، رئيسي عبر console).
  ExecuteWalletJs(browser_id, frame_id, origin, js);
}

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

void ShellWindow::StartTabDragPoll() {
  if (drag_polling_ || closing_ || !window_) return;  // H1
  drag_polling_ = true;
  // H4: استطلاع خامل أهدأ (75ms) وسريع أثناء الضغط/
  // السحب (16ms) بدل 30ms دائمة تحرق CPU وتمنع الخمول.
  int delay_ms = (drag_button_down_ || drag_from_ >= 0) ? 16 : 75;
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](CefRefPtr<ShellWindow> self) { self->PollTabDrag(); },
          CefRefPtr<ShellWindow>(this)),
      delay_ms);
}

void ShellWindow::PollTabDrag() {
  drag_polling_ = false;
  if (closing_ || !window_) return;  // H1: لا إعادة جدولة بعد الإغلاق
  int px = 0, py = 0;
  unsigned int mask = 0;
  if (Pointer().Query(&px, &py, &mask)) {
    bool down = (mask & 0x100) != 0;  // Button1Mask
    CefRect wb = window_->GetBoundsInScreen();
    int rel_x = px - wb.x;
    int rel_y = py - wb.y;
    if (down && !drag_button_down_) {
      // ضغطة جديدة: داخل حبة تبويب أفقية؟
      for (auto& [index, pill] : tab_pills_) {
        if (!pill) continue;
        CefRect b = pill->GetBoundsInScreen();
        if (px >= b.x && px < b.x + b.width && py >= b.y &&
            py < b.y + b.height && !vertical_tabs_) {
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
      if (Rtl()) std::reverse(bounds.begin(), bounds.end());
      for (size_t i = 0; i < bounds.size(); ++i) {
        if (i) centers += ",";
        centers += std::to_string(bounds[i].second.x - wb.x +
                                  bounds[i].second.width / 2);
      }
      int insert = drag_from_;
      int dragging = onyx_tab_drag_move(rel_x, centers.c_str(),
                                        Rtl() ? 1 : 0, &insert);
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

void ShellWindow::RebuildTabStrip() {
  if (closing_) return;  // H1: لا إعادة بناء لشريط نافذة تُغلق
  pill_bgs_.clear();
  pill_hover_panels_.clear();
  pill_hover_btns_.clear();
  pill_corner_btns_.clear();
  pill_btn_images_.clear();
  pill_wing_segments_.clear();  // TEAM21
  tab_pills_.clear();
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
    tab_search_btn_ = CefMenuButton::CreateMenuButton(this, "");
  tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
    tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
    tab_search_btn_->SetAccessibleName(Rtl() ? "بحث في التبويبات وقائمة التبويب"
                                             : "Search tabs and tab menu");
    tab_search_btn_->SetBackgroundColor(color::kBlack);
    tab_search_btn_->SetMinimumSize(CefSize(32, 32));
    tab_search_btn_->SetMaximumSize(CefSize(32, 32));
    {
      auto img = icon::Make(icon::kChevronDown, 18, color::kWhite);
      tab_search_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      tab_search_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    }
    auto collapse_btn = MakeIconButton(
        vertical_collapsed_ ? icon::kChevronRight : icon::kChevronLeft,
        kBtnVerticalCollapse,
        Rtl() ? "طي/توسيع التبويبات العمودية" : "Collapse/expand vertical tabs",
        color::kMuted, 32, 32, 16);
    collapse_btn->SetBackgroundColor(color::kBlack);
    if (vertical_collapsed_) {
      head->AddChildView(collapse_btn);
    } else {
      auto brand = MakeButton("ONYX RUST", 0, 120, color::kBlack, color::kWhite);
      brand->SetEnabled(false);
      brand->SetTextColor(CEF_BUTTON_STATE_DISABLED, color::kWhite);
      brand->SetHorizontalAlignment(Rtl() ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                          : CEF_HORIZONTAL_ALIGNMENT_LEFT);
      if (Rtl()) {
        head->AddChildView(collapse_btn);
        head->AddChildView(brand);
        head->AddChildView(tab_search_btn_);
      } else {
        head->AddChildView(tab_search_btn_);
        head->AddChildView(brand);
        head->AddChildView(collapse_btn);
      }
      head_layout->SetFlexForView(brand, 1);
    }
    vtab_panel_->AddChildView(head);
    int last_group = 0;
    for (size_t i = 0; i < tabs_.size(); ++i) {
      if (tabs_[i].group_id > 0 && tabs_[i].group_id != last_group) {
        last_group = tabs_[i].group_id;
        vtab_panel_->AddChildView(
            MakeGroupChip(i, vwidth, 32, vertical_collapsed_));
      }
      if (tabs_[i].group_id == 0) last_group = 0;
      if (tabs_[i].group_id > 0 &&
          collapsed_groups_.count(tabs_[i].group_id) && i != active_)
        continue;
      vtab_panel_->AddChildView(MakeTabPill(i, vwidth, true));
    }
    auto plus = MakeIconButton(icon::kPlus, kBtnNewTab,
                               Rtl() ? "تبويب جديد" : "New tab", color::kAccent,
                               vwidth, 32, 18,
                               vertical_collapsed_
                                   ? ""
                                   : (Rtl() ? "تبويب جديد" : "New tab"));
    plus->SetBackgroundColor(color::kBlack);
    // TEAM11: محاذاة بداية الاتجاه كانت تقصّ أيقونة +
    // عند حافة اللوحة في RTL؛ التوسيط يبقيها كاملة.
    plus->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_CENTER);
    vtab_panel_->AddChildView(plus);
    if (window_) window_->Layout();
    // CEF يعيد ضبط خلفية العرض عند تغير الثيم؛ أعد تطبيقها بعد
    // الإضافة للشجرة حتى تُرسم الحبة فعلًا.
    vtab_panel_->SetBackgroundColor(color::kStrip);
    for (auto& pb : pill_bgs_) pb.first->SetBackgroundColor(pb.second);
    return;
  }
  if (!tab_strip_) return;
  tab_strip_->RemoveAllChildViews();
  bool rtl = Rtl();
  // TEAM11: احتياطي 300 (brave_layout.rs) حتى لا يُقصّ
  // زر بحث التبويبات عند حافة RTL.
  int available = std::max(200, g_opt.width - 380); // TEAM26
  size_t pinned = PinnedCount();
  size_t normal = tabs_.size() - pinned;
  int width = layout::kTabMaxWidth;
  if (normal > 0) {
    int used_pinned = static_cast<int>(pinned) * (layout::kPinnedTabWidth + 4);
    std::set<int> groups;
    for (auto& t : tabs_)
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
  tab_search_btn_ = CefMenuButton::CreateMenuButton(this, "");
  tab_search_btn_->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22
  tab_search_btn_->SetAccessibleName(rtl ? "بحث في التبويبات وقائمة التبويب"
                                         : "Search tabs and tab menu");
  tab_search_btn_->SetBackgroundColor(color::kStrip);
  namespace design = onyx::soft_chrome;
  tab_search_btn_->SetMinimumSize(
      CefSize(design::kDropdownWidth, design::kDropdownHeight));
  tab_search_btn_->SetMaximumSize(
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
    tab_search_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    tab_search_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
    tab_search_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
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
    wrap->AddChildView(tab_search_btn_);
    views.push_back(wrap);
  }
  int last_group = 0;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].group_id > 0 && tabs_[i].group_id != last_group) {
      last_group = tabs_[i].group_id;
      views.push_back(MakeGroupChip(i, 190, design::kTabHeight, false));
    }
    if (tabs_[i].group_id == 0) last_group = 0;
    if (tabs_[i].group_id > 0 && collapsed_groups_.count(tabs_[i].group_id) &&
        i != active_)
      continue;
    views.push_back(MakeTabPill(
        i, tabs_[i].pinned ? layout::kPinnedTabWidth : width, false));
  }
  {
    auto plus = MakeChromeIconButton(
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
  const bool maximized = window_ && window_->IsMaximized();
  for (auto [ic, id, ar, en] :
       {std::tuple{icon::kMinimize, kBtnMin, "تصغير", "Minimize"},
        std::tuple{maximized ? icon::kRestore : icon::kMaximize, kBtnMax,
                   maximized ? "استعادة" : "تكبير",
                   maximized ? "Restore" : "Maximize"},
        std::tuple{icon::kClose, kBtnCloseWin, "إغلاق", "Close"}}) {
    // TEAM23: أزرار نافذة راقية 46×36 برمز 16 رفيع،
    // hover مستطيل كامل وإغلاق أحمر Windows عند المرور.
    auto wb = MakeChromeIconButton(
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
  if (window_) window_->Layout();
  tab_strip_->SetBackgroundColor(color::kStrip);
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

void ShellWindow::BuildChromeUi(CefRefPtr<CefPanel> main_column) {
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
  settings.background_color = CefColorSetARGB(255, 11, 11, 13);
  chrome_view_ = CefBrowserView::CreateBrowserView(
      chrome_client_, DataUrl(onyx::chrome_ui::kHtml), settings,
      BrowserExtraInfo("chrome"), request_context_,
      new ChromeUiDelegate());
  // الحجم 137 (190×0.72) من مفوّض العرض.
  chrome_view_->SetBackgroundColor(CefColorSetARGB(255, 11, 11, 13));
  // ارتفاع 137 مضمون بلوحة حاوية (مفوّض حجم العرض
  // وحده أعطى ارتفاع صفر حيًا فملأ المحتوى النافذة).
  chrome_delegate_ = new SizedPanelDelegate(
      0, layout::kChromeUiHeight, CefColorSetARGB(255, 11, 11, 13));
  auto chrome_panel = CefPanel::CreatePanel(chrome_delegate_);
  chrome_panel_ = chrome_panel;
  chrome_panel->SetBackgroundColor(CefColorSetARGB(255, 11, 11, 13));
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

void ShellWindow::SetChromeHeight(int height) {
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
  if (window_) window_->Layout();
}


void ShellWindow::HideDownloadsPanel() {
  if (dl_popup_) {
    auto popup = dl_popup_;
    dl_popup_ = nullptr;
    dl_popup_browser_id_ = 0;
    dl_panel_open_ = false;
    popup->Close();
    Log("DOWNLOAD_PANEL", "closed");
  }
}

void ShellWindow::ShowDownloadsPanel() {
  if (dl_popup_) { HideDownloadsPanel(); return; }
  bool en = !g_profile.Ar();
  std::ifstream din(DataDir() + "/downloads.txt");
  std::string line;
  std::vector<std::string> rows;
  while (std::getline(din, line))
    if (!line.empty()) rows.push_back(line);
  int active = 0;
  std::string items;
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
    ++shown;
    long long recv = std::atoll(f[4].c_str());
    long long total = std::atoll(f[5].c_str());
    int pc = total > 0 ? static_cast<int>(std::min<long long>(100, recv * 100 / total)) : 0;
    if (f[6] == "in_progress") ++active;
    auto btn = [&](const char* op, const char* ar, const char* e) {
      return std::string("<button data-dl=\"") + op + "\" data-id=\"" + f[0] +
             "\">" + (en ? e : ar) + "</button>";
    };
    std::string btns;
    if (f[6] == "in_progress") btns = btn("pause", "إيقاف", "Pause") + btn("cancel", "إلغاء", "Cancel");
    else if (f[6] == "complete") btns = btn("open", "فتح", "Open") + btn("reveal", "المجلد", "Folder");
    else btns = btn("resume", "استئناف", "Resume") + btn("cancel", "إلغاء", "Cancel");
    items += "<div class=\"it\"><div class=\"row\"><span class=\"nm\">" +
             ChromeJsonEscape(f[3]) + "</span><span class=\"pc\">" +
             std::to_string(pc) + "%</span></div><div class=\"bar\"><div style=\"width:" +
             std::to_string(pc) + "%\"></div></div><div class=\"btns\">" + btns +
             "</div></div>";
  }
  if (items.empty())
    items = std::string("<div class=\"empty\">") +
            (en ? "No downloads yet" : "لا تنزيلات بعد") + "</div>";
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
      "</b><span class=\"act\">" + std::to_string(active) + " " +
      (en ? "active" : "نشط") +
      "</span><button id=\"x\" title=\"" + (en ? "Close" : "إغلاق") +
      "\">×</button></div>" + items +
      "<script>var send=function(o){if(window.cefQuery)cefQuery({request:JSON.stringify(o),onSuccess:function(){},onFailure:function(){}});};"
      "var until=Date.now()+6000;"
      "setInterval(function(){if(Date.now()>until)send({a:'dl-close'});},500);"
      "document.getElementById('x').onclick=function(){send({a:'dl-close'});};"
      "document.querySelectorAll('button[data-dl]').forEach(function(b){"
      "b.onclick=function(){until=Date.now()+6000;"
      "send({a:'dl-control',op:b.getAttribute('data-dl'),i:parseInt(b.getAttribute('data-id'),10)});};});"
      "</script></body></html>";
  CefRect wb = window_ ? window_->GetBounds() : CefRect(0, 0, g_opt.width, g_opt.height);
  int pw = 310, ph = 270;
  int px = en ? wb.x + wb.width - 510 : wb.x + 274;
  if (wb.width != 1280) {
    px = en ? wb.x + wb.width - static_cast<int>(510.0 * wb.width / 1280)
            : wb.x + static_cast<int>(274.0 * wb.width / 1280);
  }
  int py = wb.y + static_cast<int>(190 * chrome_scale_milli_ / 1000.0 + 0.5) + 6;
  dl_popup_ = new DownloadsPopup(
      html, chrome_client_, request_context_, CefRect(px, py, pw, ph),
      [this]() {
        if (dl_popup_) { dl_popup_ = nullptr; dl_popup_browser_id_ = 0; dl_panel_open_ = false; }
      },
      [this](int id) { dl_popup_browser_id_ = id; });
  dl_panel_open_ = true;
  CefWindow::CreateTopLevelWindow(dl_popup_);
  Log("DOWNLOAD_PANEL", "open overlay");
}

void ShellWindow::ChromeLoaded() {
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
  '.omnibox{flex:1 1 auto;max-width:1080px}'+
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
  '.tabs{height:40px;gap:4px;margin:0}.tab{height:36px;align-self:flex-end;padding:0 12px;border-radius:8px 8px 0 0;font-size:13px;color:#3c4043;background:transparent;flex:0 1 240px!important;max-width:240px}'+
  '.tab.active{background:#fff;color:#202124;box-shadow:none;text-shadow:none}.tab .ico{width:16px;height:16px;color:#5f6368;filter:none}.tab .label{text-align:start;transform:none!important}.tab .close{width:20px;height:20px;padding:2px}'+
  '.tabs-menu{width:28px;height:28px;border:0;background:transparent;color:#5f6368}.tabs-menu svg{width:16px;height:16px}'+
  '.toolbar{height:40px;padding:0 8px;background:#fff;box-shadow:inset 0 -1px 0 #dadce0}'+
  '.tb{width:32px;height:32px;color:#5f6368;border-radius:50%}.tb:hover{background:#f1f3f4}.tb svg{width:20px;height:20px}.tb .badge{display:none}'+
  '.tb.profile,.tb[aria-label="القارئ"],.tb[aria-label="الإضافات"],.tag{display:none!important}'+
  '.omnibox{height:34px;margin:0 8px;padding:0 12px;border-radius:17px;background:#f1f3f4;box-shadow:none;max-width:none}'+
  '.omnibox .ob{width:28px;height:28px;color:#5f6368}.omnibox .ob svg{width:18px;height:18px}.omnibox .url{font-size:14px;color:#202124;margin-left:8px}'+
  '.browser.ltr .tabbar{flex-direction:row;padding:0 0 0 8px}.browser.ltr .wc{flex-direction:row;padding:0}.browser.ltr .tabs{margin:0}.browser.ltr .toolbar{flex-direction:row}'+
  '.browser:not(.ltr) .tabbar{flex-direction:row;padding:0 0 0 8px}.browser:not(.ltr) .toolbar{flex-direction:row}'+'.tabbar{background:#dee1e6!important}.toolbar{background:#fff!important}.tab{color:#3c4043!important;background:transparent!important}.tab.active{background:#fff!important;color:#202124!important;box-shadow:none!important}.omnibox{background:#f1f3f4!important;box-shadow:none!important}.tb,.wc button{color:#5f6368!important}';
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
   '<path d="M3.5 12h16M13.5 5.5L20 12l-6.5 6.5"/></svg>';
 fwdBtn.addEventListener('click',function(e){
   send({a:'forward',x:Math.round(e.clientX),
         y:Math.round(e.clientY)});});
 if(backBtn)backBtn.after(fwdBtn);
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
   document.documentElement.dir='ltr';
   var br=document.querySelector('.browser');
   br.classList.toggle('ltr',ltr);
   br.classList.toggle('classic',s.theme==='classic');
   document.documentElement.style.zoom=1;
   if(!editing)input.value=s.url;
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
       var flex=t.active?298:(i===1?275:(i===2?265:240));
       html+='<div class="tab'+(t.active?' active':'')+
        '" data-i="'+i+'" style="flex:'+flex+' 1 0">'+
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
     var key=t.fav?('f'+favHash(t.fav)):'diamond';
     if(ico&&ico.dataset.k!==key){
       ico.dataset.k=key;
       if(t.fav){var im=document.createElement('img');
         im.width=16;im.height=16;im.alt='';im.src=t.fav;
         ico.replaceChildren(im);}
       else ico.innerHTML='<svg class="i"><use href="#diamond"/></svg>';
     }});
   var back=document.querySelector('.tb.back');
   if(back){back.classList.toggle('on',!!s.canBack);
     back.disabled=!s.canBack;}
   if(fwdBtn){fwdBtn.classList.toggle('on',!!s.canForward);
     fwdBtn.disabled=!s.canForward;}
   var star=document.querySelector(
     '.ob[aria-label="إضافة للمفضلة"]');
   if(star){star.style.color=s.bookmarked?'#f5c23d':'';
     var ssvg=star.querySelector('svg');
     if(ssvg)ssvg.style.fill=s.bookmarked?'currentColor':'none';}
   var tag=document.querySelector('.tag');
   if(tag)tag.style.visibility=s.internal?'visible':'hidden';
   var ub=document.getElementById('onyx-update-banner');
   if(s.upd&&!window.__onyxUpdDismissed){
     if(!ub){ub=document.createElement('div');
       ub.id='onyx-update-banner';
       ub.style.cssText='position:fixed;bottom:6px;inset-inline-start:10px;z-index:99;background:#2a2110;color:#f5c23d;border:1px solid #f5c23d;border-radius:12px;padding:8px 14px;font-size:19px;display:flex;gap:12px;align-items:center;box-shadow:0 4px 18px rgba(0,0,0,.5)';
       document.body.appendChild(ub);}
     ub.innerHTML='';
     var tx=document.createElement('span');
     tx.textContent='يتوفر تحديث ONYX RUST '+s.upd;
     var go=document.createElement('button');
     go.textContent='حدّث الآن';
     go.style.cssText='background:#f5c23d;color:#141109;border:0;border-radius:9px;padding:5px 14px;font-size:19px;font-weight:700;cursor:pointer';
     go.onclick=function(){send({a:'update-now'});};
     var later=document.createElement('button');
     later.textContent='لاحقًا';
     later.style.cssText='background:none;color:#f5c23d;border:1px solid #f5c23d;border-radius:9px;padding:5px 12px;font-size:19px;cursor:pointer';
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
     var omni=document.querySelector('.omnibox');
     omni.parentNode.insertBefore(dlBtn,omni);
     dlBtn.onclick=function(e){e.stopPropagation();
       send({a:'dl-panel',x:1});
     };
   }
   var dl=s.dl||[];
   var active=dl.filter(function(d){return d.state==='in_progress';});
   var badge=document.getElementById('onyx-dl-badge');
   if(badge){badge.style.display=active.length?'':'none';
     badge.textContent=active.length;}
   var pct=0;
   if(active.length&&active[0].total>0)
     pct=Math.min(100,Math.round(active[0].recv*100/active[0].total));
   dlBtn.style.borderRadius='50%';
   dlBtn.style.background=active.length?
     'conic-gradient(#c7b280 '+pct+'%,rgba(217,169,63,.15) '+pct+'%)':'';
   dlBtn.style.boxShadow=active.length?'inset 0 0 0 3px #101013':'';
   if(active.length&&!window.__onyxDlSeen){
     window.__onyxDlSeen=active[0].id;
     window.__onyxDlOpen=true;
     send({a:'dl-panel',x:1});
   }
   if(!active.length)window.__onyxDlSeen=0;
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
  // VIS2FR-02: دفعات مؤجلة حتى لا تضيع حالة مجموعة/
  // favicon أُنشئت قبل جاهزية الجسر.
  for (int delay : {400, 1200, 2500})
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              if (!self->closing_) self->PushChromeState();
            },
            CefRefPtr<ShellWindow>(this)),
        delay);
  Log("STARTUP", "chrome-bridge-ready");
  Log("CHROME_UI", "bridge=injected browser=" +
                       std::to_string(chrome_browser_id_));
  PushChromeState();
}

bool ShellWindow::HandleChromeQuery(CefRefPtr<CefBrowser> browser,
                                    const std::string& json) {
  // حارس: متصفح الكروم وحده؛ أي صفحة ويب مرفوضة.
  std::string action;
  if (!ChromeJsonString(json, "a", &action)) return false;
  bool from_popup = browser && dl_popup_browser_id_ != 0 &&
                    browser->GetIdentifier() == dl_popup_browser_id_;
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
    PushChromeState();
  } else if (action == "close-win") CloseWindow();
  else if (action == "min") { if (window_) window_->Minimize(); }
  else if (action == "max") {
    if (window_) {
      if (window_->IsMaximized()) window_->Restore();
      else window_->Maximize();
    }
  } else if (action == "dl-panel") {
    if (x != 0) ShowDownloadsPanel(); else HideDownloadsPanel();
  } else if (action == "dl-close") {
    HideDownloadsPanel();
  } else if (action == "dl-control") {
    std::string op;
    ChromeJsonString(json, "op", &op);
    DownloadControl({{"action", op},
                     {"id", std::to_string(i)},
                     {"confirm", "1"}});
    PushChromeState();
  } else if (action == "update-now") StartUpdateCheck(true, 0);
  else if (action == "new-tab") OpenTab("onyx://newtab");
  else if (action == "tab" && i >= 0) ActivateTab(static_cast<size_t>(i));
  else if (action == "tab-close" && i >= 0)
    CloseTab(static_cast<size_t>(i));
  else if (action == "tab-move") {
    int from = ChromeJsonInt(json, "from", -1);
    int to = ChromeJsonInt(json, "to", -1);
    if (from >= 0 && to >= 0)
      MoveTab(static_cast<size_t>(from), static_cast<size_t>(to));
  } else if (action == "tab-context" && i >= 0) {
    menu_tab_index_ = static_cast<size_t>(i);
    ShowTabMenu(tab_search_btn_, CefPoint(x, y));
  } else if (action == "group" && i > 0) {
    if (collapsed_groups_.count(i)) collapsed_groups_.erase(i);
    else collapsed_groups_.insert(i);
    Log("TAB_GROUP_TOGGLED", "group=" + std::to_string(i));
    RebuildTabStrip();
  } else if (action == "tab-menu") {
    menu_tab_index_ = active_;
    ShowTabMenu(tab_search_btn_, CefPoint(x, y));
  } else if (action == "menu") {
    OnMenuButtonPressed(menu_btn_, CefPoint(x, y), nullptr);
  } else if (action == "back") press(back_btn_);
  else if (action == "forward") press(forward_btn_);
  else if (action == "reload") {
    if (auto b = ActiveBrowser()) b->Reload();
  } else if (action == "home") press(home_btn_);
  else if (action == "star") press(star_btn_);
  else if (action == "shields") press(shields_btn_);
  else if (action == "site-info") press(site_info_btn_);
  else if (action == "extensions") press(extensions_btn_);
  else if (action == "profile") press(profile_btn_);
  else if (action == "leo") press(leo_btn_);
  else if (action == "wallet") press(wallet_btn_);
  else if (action == "reader") ExtractActivePage("reader", "reader");
  else if (action == "sidebar") press(vertical_btn_);
  else if (action == "navigate") {
    std::string q;
    if (ChromeJsonString(json, "q", &q) && !q.empty()) {
      HideSuggestions();
      if (suggestion_sel_ >= 0 &&
          suggestion_sel_ < static_cast<int>(suggestions_.size())) {
        ChooseSuggestion(static_cast<size_t>(suggestion_sel_));
      } else {
        NavigateActive(q);
        if (auto b = ActiveBrowser()) b->GetHost()->SetFocus(true);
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
              if (!self->closing_) self->HideSuggestions();
            },
            CefRefPtr<ShellWindow>(this)),
        200);
  } else {
    return false;
  }
  RefreshChrome();
  return true;
}

void ShellWindow::PushChromeState() {
  if (!chrome_ready_ || !chrome_view_ || !chrome_view_->GetBrowser())
    return;
  Tab* tab = ActiveTab();
  std::string url = tab ? DisplayUrl(*tab) : "";
  bool internal = tab && tab->url.rfind("onyx://", 0) == 0;
  auto browser = ActiveBrowser();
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
                   ",\"theme\":\"" +
                   [&] {
                     for (auto& u : g_profile.unknown_lines)
                       if (u.rfind("theme=", 0) == 0) return u.substr(6);
                     return std::string("onyx");
                   }() +
                   "\",\"lang\":\"" + g_profile.lang +
                   "\",\"tabs\":[";
  for (size_t i = 0; i < tabs_.size(); ++i) {
    std::string title = tabs_[i].title;
    if (title == "New Tab" && Rtl()) title = "تبويب جديد";
    if (title.empty()) title = tabs_[i].url;
    if (i) js += ",";
    bool gblack = true;
    cef_color_t gc = tabs_[i].group_id > 0
        ? GroupChipColor(tabs_[i].group_id, &gblack,
                         tabs_[i].group_color)
        : 0;
    char ghex[8] = "#5f6368";
    if (gc)
      std::snprintf(ghex, sizeof(ghex), "#%02x%02x%02x",
                    CefColorGetR(gc), CefColorGetG(gc),
                    CefColorGetB(gc));
    js += "{\"title\":\"" + ChromeJsonEscape(title) +
          "\",\"active\":" + (i == active_ ? "true" : "false") +
          ",\"fav\":\"" + tabs_[i].favicon_data +
          "\",\"gid\":" + std::to_string(tabs_[i].group_id) +
          ",\"gname\":\"" + ChromeJsonEscape(tabs_[i].group_name) +
          "\",\"gcolor\":\"" + ghex +
          "\",\"gblack\":" + (gblack ? "true" : "false") +
          ",\"collapsed\":" +
          (collapsed_groups_.count(tabs_[i].group_id) ? "true"
                                                      : "false") +
          "}";
  }
  js += "],\"dl\":[";
  {
    std::ifstream din(DataDir() + "/downloads.txt");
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
  js += "]})";
  auto frame = chrome_view_->GetBrowser()->GetMainFrame();
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}

void ShellWindow::SetChromeDragRegions(
    const std::vector<CefDraggableRegion>& regions) {
  if (!window_ || !chrome_view_) return;
  CefPoint origin(0, 0);
  chrome_view_->ConvertPointToWindow(origin);
  std::vector<CefDraggableRegion> shifted = regions;
  for (auto& r : shifted) {
    r.bounds.x += origin.x;
    r.bounds.y += origin.y;
  }
  window_->SetDraggableRegions(shifted);
  Log("CHROME_UI", "drag_regions=" + std::to_string(shifted.size()));
}

void ShellWindow::RefreshChrome() {
  if (closing_) return;  // H1
  PushChromeState();  // TEAM28: مزامنة كروم الويب
  // CLOSE-02: إعادة تطبيق ثيم الأزرار بعد الإظهار؛
  // التطبيق عند الإنشاء وحده تركه أبيض في اللقطات.
  if (window_) {
    // TEAM10: تشخيص ألوان الثيم الفعلية مرة واحدة؛
    // إعادة الضبط بعد الإظهار كانت تبيّض الأزرار.
    static bool probed = false;
    if (!probed && tab_strip_) {
      probed = true;
      auto hex = [](cef_color_t c) {
        char b[16];
        std::snprintf(b, sizeof(b), "%08x", static_cast<unsigned>(c));
        return std::string(b);
      };
      Log("THEME_PROBE",
          "btn=" + hex(tab_strip_->GetThemeColor(CEF_ColorButtonBackground)) +
              " menu=" + hex(tab_strip_->GetThemeColor(CEF_ColorMenuBackground)) +
              " primary=" +
              hex(tab_strip_->GetThemeColor(CEF_ColorPrimaryBackground)) +
              " sys=" + hex(tab_strip_->GetThemeColor(CEF_ColorSysSurface)) +
              " strip_bg=" + hex(tab_strip_->GetBackgroundColor()));
    }
  }
  if (toolbar_) toolbar_->SetBackgroundColor(color::kToolbar);
  if (bookmarks_bar_) bookmarks_bar_->SetBackgroundColor(color::kToolbar);
  if (tab_strip_) tab_strip_->SetBackgroundColor(color::kStrip);
  if (sidebar_rail_) sidebar_rail_->SetBackgroundColor(color::kSidebarBg);
  if (vtab_panel_) vtab_panel_->SetBackgroundColor(color::kStrip);
  for (auto& pb : pill_bgs_) pb.first->SetBackgroundColor(pb.second);
  Tab* tab = ActiveTab();
  if (!tab || !omnibox_) return;
  // TEAM18: شريحة ONYX RUST للصفحات الداخلية، وقفل/
  // معلومات الموقع للويب — كما شريحة Chrome في الصورة
  // بهويتنا لا بهويته.
  {
    bool internal = tab->url.rfind("onyx://", 0) == 0;
    if (identity_chip_) identity_chip_->SetVisible(internal);
    if (site_info_btn_) site_info_btn_->SetVisible(!internal);
  }
  if (omnibox_->GetText().ToString() != DisplayUrl(*tab) &&
      !omnibox_->HasFocus()) {
    omnibox_->SetText(DisplayUrl(*tab));
  }
  auto browser = ActiveBrowser();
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
            secure ? icon::kShield : icon::kGlobe,
            design::kLocationButtonWidth, design::kLocationRowHeight,
            design::kLocationGlyph, color::kCream, color::kPill);
        auto img_hover = icon::MakeRect(
            secure ? icon::kShield : icon::kGlobe,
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
        std::to_string(SiteBlockedCount(onyx::HostOf(tab->url)));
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
          (Rtl() ? "درع الحماية، محجوب: " : "Protection shield, blocked: ") +
          count);
      shields_btn_->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      shields_btn_->SetImage(CEF_BUTTON_STATE_HOVERED, img_hover);
      shields_btn_->SetImage(CEF_BUTTON_STATE_PRESSED, img_hover);
    }
  }
  RebuildBookmarksBar();
  if (bookmarks_bar_) {
    bookmarks_bar_->SetVisible(
        g_profile.bookmarks_bar_always ||
        (g_profile.bookmarks_bar && tab->url == "onyx://newtab"));
  }
  if (window_) window_->Layout();
  // آخر خطوة: خلفيات الحبوب بعد أي Layout/تغير ثيم.
  for (auto& pb : pill_bgs_) pb.first->SetBackgroundColor(pb.second);
  // H4/H1: مهمة ألوان واحدة معلّقة فقط (كانت مهمة لكل
  // RefreshChrome) ولا لمس لعروض نافذة تُغلق.
  if (!pill_color_task_pending_ && !closing_) {
    pill_color_task_pending_ = true;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) {
              self->pill_color_task_pending_ = false;
              if (self->closing_) return;
              for (auto& pb : self->pill_bgs_)
                pb.first->SetBackgroundColor(pb.second);
              if (self->tab_strip_)
                self->tab_strip_->SetBackgroundColor(color::kStrip);
              if (self->vtab_panel_)
                self->vtab_panel_->SetBackgroundColor(color::kStrip);
            },
            CefRefPtr<ShellWindow>(this)),
        400);
  }
}

void ShellWindow::NavigateActive(const std::string& input) {
  Tab* tab = ActiveTab();
  if (!tab) return;
  std::string url = ResolveInput(input);
  Log("NAVIGATE", SafeUrlForLog(url));
  if (url.rfind("onyx://", 0) == 0) {
    // S7-03: رابط فعل داخلي مكتوب يدويًا قد يحمل سرًا في
    // query؛ يُنزع من شريط العنوان فورًا حتى وهو مركز
    // (RefreshChrome لا يلمس الشريط المركز) وقبل أي تحميل.
    if (omnibox_) omnibox_->SetText(SafeInternalTabUrl(url));
    LoadIntoTab(*tab, url);
    return;
  }
  // TABSTATE: قياس تمرير الصفحة المغادَرة قبل التنقّل؛
  // الرد يحفظه في إدخالها ولو وصل بعد بدء التحميل.
  if (tab->url.rfind("http", 0) == 0) RequestTabState(*tab, true);
  tab->last_active_s = NowS();  // H3: بدء التنقّل نشاط
  tab->url = url;
  tab->has_pending_scroll = false;  // TABSTATE
  tab->scroll_x = 0;
  tab->scroll_y = 0;
  if (auto browser = ActiveBrowser())
    browser->GetMainFrame()->LoadURL(url);
  RefreshChrome();
  SaveSession();
}

void ShellWindow::OnButtonPressed(CefRefPtr<CefButton> button) {
  int id = button->GetID();
  auto browser = ActiveBrowser();
  // TEAM14: نقرة خارج القائمة على طبقة الالتقاط تغلقها
  // وتبتلع النقرة؛ أي زر كروم آخر يغلقها ثم ينفذ فعله.
  if (id == 400000) {
    DismissDarkMenu("outside");
    return;
  }
  if (menu_overlay_ && !(id >= 100000 && id < 400000))
    DismissDarkMenu("chrome");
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
    int generation = menu_generation_;
    CefPostTask(TID_UI,
                base::BindOnce(
                    [](CefRefPtr<ShellWindow> self, int row_id,
                       int generation) {
                      self->HandleDarkMenuRow(row_id, generation);
                    },
                    CefRefPtr<ShellWindow>(this), id, generation));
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
                      self->HandleDeferredChromeButton(btn_id);
                    },
                    CefRefPtr<ShellWindow>(this), id));
    return;
  } else if (id >= kBtnSuggestionBase && id < kBtnSuggestionBase + 8) {
    ChooseSuggestion(static_cast<size_t>(id - kBtnSuggestionBase));
  } else if (id >= kBtnSidebarBase && id < kBtnSidebarBase + 7) {
    // TEAM18-SIDEBAR: نفس ترتيب RebuildSidebar حرفيًا
    // (فوق ثم تحت؛ + زر مستقل kBtnSidebarAdd).
    static const char* kPages[] = {"onyx://bookmarks", "onyx://extensions",
                                   "onyx://playlist",  "onyx://history",
                                   "onyx://downloads", "onyx://reader",
                                   "onyx://settings"};
    NavigateActive(kPages[id - kBtnSidebarBase]);
  } else {
    switch (id) {
      case kBtnBack: BackForward(true); break;
      case kBtnForward: BackForward(false); break;
      case kBtnReload: if (browser) browser->Reload(); break;
      case kBtnHome: NavigateActive("onyx://newtab"); break;
      case kBtnShields: ShowShieldsPanel(); break;
      // TEAM17: درع داخل حبة العنوان يفتح اللوحة نفسها،
      // وإضافات/بروفايل/إضافة جانبي لصفحاتها الحقيقية
      // (بروفايل = إعدادات الحساب/المظهر عندنا معلنًا،
      // وإضافة جانبي = مدير الإشارات حيث تُدار المواقع).
      case kBtnShieldsIn: ShowShieldsPanel(); break;
      case kBtnExtensions: NavigateActive("onyx://extensions"); break;
      case kBtnProfile: NavigateActive("onyx://settings"); break;
      case kBtnSidebarAdd: NavigateActive("onyx://bookmarks"); break;
      case kBtnStar: AddBookmarkForActive(); break;
      case kBtnWallet: NavigateActive("onyx://wallet"); break;
      case kBtnLeo: NavigateActive("onyx://leo"); break;
      case kBtnVerticalToggle: ToggleVerticalTabs(); break;
      // kBtnVerticalCollapse/kBtnNewTab مؤجلان أعلاه
      // (HandleDeferredChromeButton) لا هنا.
      case kBtnSiteInfo: ShowSiteInfo(); break;
      case kBtnSidebarToggle: ToggleSidebar(); break;
      case kBtnMin: if (window_) window_->Minimize(); break;
      case kBtnMax:
        if (window_) {
          if (window_->IsMaximized()) window_->Restore();
          else window_->Maximize();
        }
        break;
      case kBtnCloseWin: CloseWindow(); break;
      case kBtnFindPrev: RunFind(false, true); break;
      case kBtnFindNext: RunFind(true, true); break;
      case kBtnFindClose: CloseFindBar(); break;
    }
  }
  RefreshChrome();
}


void ShellWindow::HandleDeferredChromeButton(int id) {
  if (closing_) return;  // H1: لا تنفيذ لنافذة تُغلق
  if (id == kBtnNewTab) {
    OpenTab("onyx://newtab");
  } else if (id == kBtnVerticalCollapse) {
    ToggleVerticalCollapsed();
  } else if (id >= kBtnGroupBase && id < kBtnBookmarkBase) {
    int gid = id - kBtnGroupBase;
    if (collapsed_groups_.count(gid)) collapsed_groups_.erase(gid);
    else collapsed_groups_.insert(gid);
    Log("TAB_GROUP_TOGGLED", "group=" + std::to_string(gid));
    RebuildTabStrip();
  } else if (id >= kBtnTabCloseBase && id < kBtnGroupBase) {
    CloseTab(static_cast<size_t>(id - kBtnTabCloseBase));
  } else if (id >= kBtnTabBase && id < kBtnTabCloseBase) {
    size_t index = static_cast<size_t>(id - kBtnTabBase);
    // الفهرس قد يبطل بين الضغطة والمهمة إن تغيرت
    // التبويبات؛ ActivateTab نفسها تحرس الحدود.
    Log("TAB_SWITCH", "index=" + std::to_string(index) + " deferred=1");
    ActivateTab(index);
  }
  RefreshChrome();
}

void ShellWindow::HandleDarkMenuRow(int id, int generation) {
  if (closing_ || !menu_overlay_ || generation != menu_generation_)
    return;
  Log("DARK_MENU_ROW", "id=" + std::to_string(id));
  if (id == 300000) {  // رجوع من قائمة فرعية
    RenderDarkMenu(menu_root_, "");
    RefreshChrome();
    return;
  }
  if (id >= 200000 && id < 300000) {
    size_t sub = static_cast<size_t>(id - 200000);
    if (sub < menu_subs_.size())
      RenderDarkMenu(menu_subs_[sub], menu_sub_titles_[sub]);
    RefreshChrome();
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
      }
      menu_kind_.clear();
      Log("CONTEXT_MENU", "command=" + std::to_string(command));
      cb->Continue(command, static_cast<cef_event_flags_t>(0));
      RefreshChrome();
      return;
    }
    HideDarkMenu();
    ExecuteCommand(nullptr, command, static_cast<cef_event_flags_t>(0));
    RefreshChrome();
    return;
  }
  RefreshChrome();
}

void ShellWindow::OnButtonStateChanged(CefRefPtr<CefButton> button) {
  // TEAM9/VIS-01 + TEAM13: hover حبة غير نشطة بأسلوب
  // Rust الكامل (style2) على الحبة كلها: لوحاتها
  // وفواصلها وأزرارها، لا زر العنوان وحده كما قبل
  // فكانت بقية الحبة بلون آخر. النشط ثابت. الفاصل
  // يختفي عند hover كما يقول النموذج (separator).
  int id = button->GetID();
  if (id < kBtnTabBase || id >= kBtnTabCloseBase) return;
  size_t index = static_cast<size_t>(id - kBtnTabBase);
  if (index >= tabs_.size() || index == active_) return;
  bool hovered = button->GetState() == CEF_BUTTON_STATE_HOVERED;
  unsigned char rgb[10] = {0, 0, 0, 0, 0, 0, 0, 0, 0, 0};
  onyx_tab_pill_style2(0, hovered ? 1 : 0, rgb);
  cef_color_t bg = vertical_tabs_
      ? CefColorSetARGB(255, rgb[0], rgb[1], rgb[2])
      : (hovered ? color::kStripHover : color::kStrip);
  cef_color_t fg = vertical_tabs_
      ? CefColorSetARGB(255, rgb[3], rgb[4], rgb[5])
      : color::kCream;
  for (auto& panel : pill_hover_panels_[index])
    if (panel) panel->SetBackgroundColor(bg);
  for (auto& btn : pill_hover_btns_[index]) {
    if (!btn) continue;
    btn->SetBackgroundColor(bg);
    btn->SetEnabledTextColors(fg);
  }
  // TEAM20: صور الأزرار كاملة الخلفية تتبع hover الحبة.
  for (auto& bi : pill_btn_images_[index]) {
    if (!bi.btn) continue;
    auto img = hovered ? bi.hover : bi.normal;
    bi.btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    bi.btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    bi.btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
  }
  // TEAM21: قطع الجناحين تتبع hover الحبة (شكل عائم
  // مدوّر لغير النشط) فلا تبقى بلون الشريط وحده.
  for (auto& seg : pill_wing_segments_[index]) {
    if (std::get<0>(seg))
      std::get<0>(seg)->SetBackgroundColor(
          hovered ? std::get<2>(seg) : std::get<1>(seg));
  }
  // TEAM18: زوايا مدوّرة بلون hover نفسه وخارجها لون
  // الشريط (حد غير النشط هو لون الحبة أصلًا).
  for (auto& corner : pill_corner_btns_[index]) {
    if (!corner.btn) continue;
    auto img = icon::PillCornerR(
        corner.left, corner.top, layout::kMirrorTabRadius,
        vertical_tabs_ ? 4 : 13,
        vertical_tabs_ ? 24 : onyx::soft_chrome::kTabRowHeight, bg,
        bg, color::kStrip);
    corner.btn->SetImage(CEF_BUTTON_STATE_NORMAL, img);
    corner.btn->SetImage(CEF_BUTTON_STATE_HOVERED, img);
    corner.btn->SetImage(CEF_BUTTON_STATE_PRESSED, img);
  }
}

// TEAM12 VIS: تحويل نموذج القائمة القائم (أوامر/
// حالات/فرعيات/اختصارات) إلى صفوف overlay داكنة.
// النموذج مصدر الحقيقة الوحيد فلا قائمة ثانية تنحرف.
// TEAM13: الاختصار وحالة التمكين منفصلان عن التسمية.
std::vector<ShellWindow::DarkMenuEntry> ShellWindow::ConvertMenu(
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

void ShellWindow::HideDarkMenu() {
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

void ShellWindow::DismissDarkMenu(const std::string& reason) {
  if (!menu_overlay_) return;
  // TEAM14: الإغلاق مؤجل لدورة UI التالية؛ تدمير طبقة
  // النقر الخارجي داخل معالج ضغطها نفسه انهار حيًا
  // (segfault عند إعادة فتح قائمة السياق بعد نقر خارجي).
  int generation = menu_generation_;
  CefPostTask(TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ShellWindow> self, int generation,
                     std::string reason) {
                    if (!self->menu_overlay_ ||
                        self->menu_generation_ != generation)
                      return;
                    std::string kind = self->menu_kind_;
                    self->HideDarkMenu();  // يلغي callback مرة واحدة
                    Log("DARK_MENU",
                        "kind=" + kind + " dismissed=" + reason);
                    self->RefreshChrome();
                  },
                  CefRefPtr<ShellWindow>(this), generation, reason));
}

void ShellWindow::ShowDarkMenu(CefRefPtr<CefMenuModel> model,
                               bool align_right, const std::string& kind) {
  // نقرة ثانية على الزر نفسه تغلق القائمة.
  if (menu_overlay_ && menu_kind_ == kind) {
    HideDarkMenu();
    Log("DARK_MENU", "kind=" + kind + " hidden=1");
    return;
  }
  HideDarkMenu();  // يلغي سياقًا معلّقًا إن وُجد
  HideSuggestions();
  menu_subs_.clear();
  menu_sub_titles_.clear();
  menu_root_ = ConvertMenu(model);
  menu_align_right_ = align_right;
  menu_kind_ = kind;
  // TEAM18-MENU: القائمة الرئيسية بطاقة عائمة كما
  // الصورة 1344×756 — يسارًا في RTL بهامش 10 وتحت
  // الكروم (41+49) بهامش 12 فتبدأ عند y=102، ومرآتها
  // يمينًا في LTR. قوائم التبويب تبقى عند شريطها.
  CefRect wb = window_ ? window_->GetBounds() : CefRect(0,0,g_opt.width,g_opt.height);
  int menu_w = Rtl() ? 501 : 390;
  menu_anchor_x_ = align_right ? wb.width - menu_w - 8 : 8;
  // تحت كروم الويب المقاس (137) لقائمة التطبيق،
  // وتحت شريط التبويبات المقاس (66) لقائمة التبويبات فوق
  // التولبار كما الأصل.
  menu_anchor_y_ = kind == "app" ? layout::kChromeUiHeight : layout::kChromeTabStripHeight;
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
void ShellWindow::ShowContextMenu(
    CefRefPtr<CefMenuModel> model, int browser_id, int view_x, int view_y,
    CefRefPtr<CefRunContextMenuCallback> callback) {
  CefPoint point(view_x, view_y);
  for (auto& tab : tabs_) {
    if (tab.browser_id == browser_id && tab.view) {
      tab.view->ConvertPointToWindow(point);
      break;
    }
  }
  int click_x = point.x;
  int click_y = point.y;
  HideDarkMenu();  // سياق سابق يُلغى قبل الجديد
  HideSuggestions();
  menu_subs_.clear();
  menu_sub_titles_.clear();
  menu_root_ = ConvertMenu(model);
  menu_kind_ = "context";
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
                   click_y, Rtl() ? 1 : 0, &x, &y);
  menu_anchor_x_ = x;
  menu_anchor_y_ = y;
  menu_avail_h_ = avail;
  Log("CONTEXT_MENU", "rows=" + std::to_string(rows) +
                          " seps=" + std::to_string(seps) +
                          " click=" + std::to_string(click_x) + "," +
                          std::to_string(click_y) +
                          " anchor=" + std::to_string(x) + "," +
                          std::to_string(y) +
                          " rtl=" + (Rtl() ? "1" : "0"));
  RenderDarkMenu(menu_root_, "");
}

void ShellWindow::RenderDarkMenu(const std::vector<DarkMenuEntry>& entries,
                                 const std::string& title) {
  if (!window_) return;
  // TEAM18-MENU: بطاقة القائمة كما الصورة المعتمدة
  // 1344×756 مقاسة بالبكسل: عرض 324 (x=10..334)،
  // زوايا 12، سطح بني داكن شبه شفاف تظهر الخلفية
  // خلفه، حد دافئ خافت، نص كريمي واختصار/أيقونة
  // كريمي خافت — لا خط ذهبي علوي ولا لوح أسود ملتصق.
  const int kWidth = Rtl() ? 501 : 390;
  const int kRadius = 8;
  // TEAM18-MENU حكم بصري: ألفا 242 لا 224 حتى لا
  // تنفذ شرائح NTP من صف خروج، وسطح أفتح قليلًا
  // نحو وسيط الصورة (35,32,27) فوق خلفية داكنة.
  const cef_color_t kMenuBg = CefColorSetARGB(255, 255, 255, 255);  // TEAM19 زجاج أدفأ فوق الصورة
  const cef_color_t kClear = CefColorSetARGB(0, 0, 0, 0);
  const cef_color_t kMenuText = CefColorSetARGB(255, 32, 33, 36);
  const cef_color_t kMenuMuted = CefColorSetARGB(255, 95, 99, 104);
  const cef_color_t kMenuIcon = CefColorSetARGB(255, 95, 99, 104);
  const cef_color_t kMenuDisabled = CefColorSetARGB(255, 120, 110, 92);
  const cef_color_t kMenuSep = CefColorSetARGB(255, 218, 220, 224);
  const cef_color_t kMenuBorder = CefColorSetARGB(255, 218, 220, 224);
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
      auto b = CefLabelButton::CreateLabelButton(this, "");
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
  auto menu_icon = [](int command, int /*submenu*/) -> int {
    // معرف الفرعية في command نفسه (GetCommandIdAt)؛
    // submenu فهرس داخلي لا معرف نموذج.
    switch (command) {
      case 900: return icon::kZoomIn;      // تكبير
      case 901: return icon::kTools;       // أدوات أخرى
      case 902: return icon::kHelp;        // مساعدة
      case 904: return icon::kPrinter;     // طباعة وPDF
      case 905: return icon::kOnyx;        // منتجات ONYX
      case 906: return icon::kBookmark;    // إشارات
      case 907: return icon::kHistory;     // أُغلق حديثًا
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
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetInkDropEnabled(false);
      btn->SetBackgroundColor(kClear);
      btn->SetEnabledTextColors(fg);
      btn->SetTextColor(CEF_BUTTON_STATE_DISABLED, kMenuDisabled);
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(w, row_h));
      btn->SetMaximumSize(CefSize(w, row_h));
      btn->SetFontList("sans-serif, 15px");  // مقاس نص الصورة
      bool right = Rtl() == align_start;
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
      parts.push_back(mk_btn(Rtl() ? "›" : "‹", 28, kMenuMuted, true));
    } else if (icon_kind >= 0) {
      menu_icons++;
      auto ic_btn = CefLabelButton::CreateLabelButton(this, "");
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
      int w = std::clamp(10 + 8 * static_cast<int>(end_text.size()), 24, 130);
      parts.push_back(mk_btn(end_text, w, kMenuMuted, false));
    }
    parts.push_back(pad(13));
    parts.push_back(pad(1, kMenuBorder));
    if (Rtl()) std::reverse(parts.begin(), parts.end());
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
    std::string label = e.label;
    if (e.checkable && e.checked) label = "✓ " + label;
    std::string end_text = e.accel;
    if (e.submenu >= 0) end_text = Rtl() ? "‹" : "›";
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
    auto scrim = CefLabelButton::CreateLabelButton(this, "");
    scrim->SetID(400000);
    // TEAM16-RECORDING: بلا ink-drop/hover paint؛
    // زر بملء النافذة أي رسم حالة له يسودّها كلها.
    scrim->SetInkDropEnabled(false);
    scrim->SetBackgroundColor(CefColorSetARGB(0, 0, 0, 0));
    scrim->SetMinimumSize(CefSize(g_opt.width, g_opt.height));
    scrim->SetMaximumSize(CefSize(g_opt.width, g_opt.height));
    scrim->SetAccessibleName(Rtl() ? "إغلاق القائمة" : "Close menu");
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
        window_->AddOverlayView(scrim, CEF_DOCKING_MODE_CUSTOM, false);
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
      window_->AddOverlayView(menu_view, CEF_DOCKING_MODE_CUSTOM, false);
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
                       " x=" + std::to_string(menu_anchor_x_) +
                       " y=" + std::to_string(menu_anchor_y_) +
                       " sub=" + (title.empty() ? "0" : "1"));
}

void ShellWindow::OnMenuButtonPressed(
    CefRefPtr<CefMenuButton> button, const CefPoint& point,
    CefRefPtr<CefMenuButtonPressedLock>) {
  if (button == tab_search_btn_) {
    menu_tab_index_ = active_;
    ShowTabMenu(button, point);
    return;
  }
  // قائمة تطبيق بترتيب Brave (brave_app_menu_model.cc: تبويبات
  // ونوافذ، منتجات Brave، متصفح، أدوات أخرى، كلمات مرور،
  // مساعدة) وبالعربية في RTL، وكل أوامر المراحل السابقة باقية.
  bool ar = Rtl();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  auto model = CefMenuModel::CreateMenuModel(this);
  model->AddItem(kMenuNewTab, t("تبويب جديد", "New tab"));
  model->AddItem(kMenuNewWindow, t("نافذة جديدة", "New window"));
  model->AddItem(kMenuPrivate,
                 t("نافذة خاصة جديدة", "New private window"));

  model->AddSeparator();
  model->AddItem(kMenuHistory, t("السجل", "History"));
  model->AddItem(kMenuDownloads, t("التنزيلات", "Downloads"));
  auto bookmarks_menu = model->AddSubMenu(906, t("الإشارات", "Bookmarks"));
  bookmarks_menu->AddItem(kMenuBookmarks,
                          t("مدير الإشارات", "Bookmark manager"));
  bookmarks_menu->AddItem(9, t("إضافة إشارة لهذا التبويب", "Bookmark this tab"));
  bookmarks_menu->AddCheckItem(kMenuBookmarksBarAlways,
                               t("شريط الإشارات دائمًا",
                                 "Always show bookmarks bar"));
  bookmarks_menu->SetChecked(kMenuBookmarksBarAlways,
                             g_profile.bookmarks_bar_always);
  if (!closed_tabs_.empty()) {
    auto recent = model->AddSubMenu(907, t("أُغلق حديثًا", "Recently closed"));
    size_t shown = 0;
    for (size_t i = closed_tabs_.size(); i-- > 0 && shown < 10; ++i, ++shown) {
      std::string label = closed_tabs_[i].title.empty()
                              ? closed_tabs_[i].url
                              : closed_tabs_[i].title;
      if (label.size() > 48) label = label.substr(0, 48);
      recent->AddItem(kMenuRecentlyClosedBase + static_cast<int>(i), label);
    }
  }
  model->AddSeparator();
  auto zoom = model->AddSubMenu(900, t("تكبير", "Zoom"));
  zoom->AddItem(kMenuZoomIn, t("تكبير", "Zoom in"));
  zoom->AddItem(kMenuZoomOut, t("تصغير", "Zoom out"));
  zoom->AddItem(kMenuZoomReset, t("إعادة ضبط", "Reset"));
  // VIS-05: القائمة كانت مقصوصة عند ارتفاع 800 و«الإعدادات»
  // مقطوعة؛ المنتجات والطباعة في قوائم فرعية حتى يظهر آخر
  // عنصر (خروج) كاملًا عند 1280×800 بلا تمرير.
  auto print_menu = model->AddSubMenu(904, t("طباعة وPDF", "Print & PDF"));
  print_menu->AddItem(kMenuPrint, t("طباعة", "Print"));
  print_menu->AddItem(kMenuSavePdf, t("حفظ كـPDF", "Save as PDF"));
  print_menu->AddItem(kMenuPdfPreview, t("معاينة PDF", "PDF preview"));
  model->AddItem(kMenuFind, t("بحث في الصفحة", "Find in page"));
  model->AddSeparator();
  auto products = model->AddSubMenu(905, t("منتجات ONYX", "ONYX products"));
  products->AddItem(kMenuLeo, t("مساعد ONYX", "ONYX assistant"));
  products->AddItem(kMenuWallet, t("المحفظة", "Wallet"));
  // بند 40: لا أخبار ولا مزامنة في القائمة (محلي فقط).
  products->AddItem(kMenuPlaylist, t("قائمة التشغيل Playlist", "Playlist"));
  // بند 38: لا VPN إطلاقًا؛ Tor وRewards فقط.
  products->AddItem(kMenuTorVpnRewards, t("حالة Tor / Rewards",
                                       "Tor / Rewards status"));
  // TEAM18-MENU: بلا فاصل هنا كما الصورة المعتمدة؛
  // منتجات ONYX والعمودية/الجانبي/الأدوات مجموعة واحدة.
  model->AddCheckItem(kMenuVerticalTabs, t("إظهار التبويبات العمودية",
                                           "Show vertical tabs"));
  model->SetChecked(kMenuVerticalTabs, vertical_tabs_);
  model->AddCheckItem(kMenuSidebar, t("إظهار الشريط الجانبي", "Show sidebar"));
  model->SetChecked(kMenuSidebar, sidebar_on_);
  auto tools = model->AddSubMenu(901, t("أدوات أخرى", "More tools"));
  tools->AddItem(kMenuReader, t("وضع القراءة Speedreader (هذه الصفحة)",
                                "Speedreader (this page)"));
  tools->AddItem(kMenuTranslatePage, t("ترجمة هذه الصفحة", "Translate this page"));
  tools->AddItem(kMenuPlaylistAdd, t("إضافة وسائط الصفحة إلى Playlist",
                                     "Add page media to Playlist"));
  tools->AddItem(kMenuLeoContext, t("مساعد ONYX: استعمال هذه الصفحة سياقًا",
                                    "ONYX assistant: use this page as context"));
  tools->AddSeparator();
  tools->AddItem(kMenuExtensions, t("الإضافات", "Extensions"));
  tools->AddItem(kMenuPermissions, t("أذونات المواقع", "Site permissions"));
  tools->AddItem(kMenuClearData, t("مسح بيانات التصفح", "Clear browsing data"));
  tools->AddItem(kMenuSuspendInactive, t("تعليق التبويبات الخاملة",
                                         "Suspend inactive tabs"));
  tools->AddItem(kMenuReliability, t("الاعتمادية والذاكرة",
                                     "Reliability & memory"));
  tools->AddItem(kMenuImport, t("استيراد من متصفح آخر",
                                "Import from another browser"));
  tools->AddItem(kMenuUpdate, t("التحديث", "Update"));
  tools->AddItem(kMenuAccessibility, t("إمكانية الوصول والوسائط",
                                       "Accessibility & media"));
  tools->AddSeparator();
  tools->AddItem(kMenuSavePage, t("حفظ الصفحة HTML", "Save page as HTML"));
  tools->AddItem(kMenuViewSource, t("مصدر الصفحة", "View page source"));
  tools->AddItem(kMenuDevTools, t("أدوات المطور", "Developer tools"));
  model->AddItem(kMenuPasswords, t("كلمات المرور والملء التلقائي",
                                    "Passwords and autofill"));
  model->AddItem(kMenuHostSurfaces, t("أسطح المضيف", "Host surfaces"));
  model->AddItem(kMenuSettings, t("الإعدادات", "Settings"));
  auto help = model->AddSubMenu(902, t("مساعدة", "Help"));
  help->AddItem(kMenuAbout, t("حول ONYX RUST", "About ONYX RUST"));
  help->AddItem(kMenuVersion, t("الإصدار والمحرك", "Version & engine"));
  help->AddItem(kMenuShortcuts,
                t("اختصارات لوحة المفاتيح", "Keyboard shortcuts"));
  model->AddSeparator();
  model->AddItem(kMenuExit, t("خروج", "Exit"));
  model->SetAccelerator(kMenuNewTab, 'T', false, true, false);
  model->SetAccelerator(kMenuNewWindow, 'N', false, true, false);
  model->SetAccelerator(kMenuPrivate, 'N', true, true, false);
  model->SetAccelerator(9, 'D', false, true, false);
  model->SetAccelerator(kMenuPrint, 'P', false, true, false);
  model->SetAccelerator(kMenuFind, 'F', false, true, false);
  {
    // TEAM9/VIS-05: ملاءمة القائمة بارتفاع النافذة
    // بمنطق Rust؛ CEF Views لا يقبل ضبط ارتفاع
    // القائمة، فالبنية الفرعية هي التخفيف والقرار
    // مسجل صراحة (تمرير عند الفائض لا قص صامت).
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
void ShellWindow::ShowTabMenu(CefRefPtr<CefMenuButton> button,
                              const CefPoint& point) {
  bool ar = Rtl();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  // TEAM28: menu_tab_index_ يضبطه المستدعي (dropdown =
  // النشط، سياق تبويب = ذلك التبويب) فلا يُصفَّر هنا.
  if (menu_tab_index_ >= tabs_.size()) menu_tab_index_ = active_;
  auto model = CefMenuModel::CreateMenuModel(this);
  for (size_t i = 0; i < tabs_.size() && i < 30; ++i) {
    std::string label = tabs_[i].title;
    if (label == "New Tab" && ar) label = "تبويب جديد";
    if (tabs_[i].pinned) label = std::string(t("[مثبت] ", "[Pinned] ")) + label;
    if (label.size() > 48) label = label.substr(0, 48);
    model->AddCheckItem(kTabMenuActivateBase + static_cast<int>(i), label);
    model->SetChecked(kTabMenuActivateBase + static_cast<int>(i), i == active_);
  }
  model->AddSeparator();
  model->AddItem(kTabMenuNewRight, t("تبويب جديد بجانبه", "New tab to the right"));
  model->AddItem(kTabMenuReload, t("إعادة تحميل", "Reload"));
  model->AddItem(kTabMenuDuplicate, t("تكرار التبويب", "Duplicate tab"));
  Tab* tab = ActiveTab();
  model->AddCheckItem(kTabMenuMute, t("كتم صوت التبويب", "Mute tab"));
  model->SetChecked(kTabMenuMute, tab && tab->muted);
  model->AddItem(kTabMenuPin,
                 tab && tab->pinned ? t("فك تثبيت التبويب", "Unpin tab")
                                    : t("تثبيت التبويب", "Pin tab"));
  if (tab && tab->group_id > 0) {
    model->AddItem(kTabMenuGroupEdit,
                   t("تحرير المجموعة (اسم ولون)", "Edit group (name & color)"));
    model->AddItem(kTabMenuGroupCollapse,
                   collapsed_groups_.count(tab->group_id)
                       ? t("توسيع المجموعة", "Expand group")
                       : t("طي المجموعة", "Collapse group"));
    model->AddItem(kTabMenuUngroup, t("إخراج من المجموعة", "Remove from group"));
    model->AddItem(kTabMenuGroupClose, t("إغلاق المجموعة", "Close group"));
  } else {
    model->AddItem(kTabMenuGroupNew, t("إضافة إلى مجموعة جديدة",
                                       "Add tab to new group"));
    std::set<int> seen;
    for (auto& tb : tabs_) {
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
  if (tabs_.size() > 1) {
    auto move_to = model->AddSubMenu(903, t("نقل إلى موضع", "Move to position"));
    for (size_t i = 0; i < tabs_.size() && i < 30; ++i) {
      move_to->AddCheckItem(kTabMenuMoveToBase + static_cast<int>(i),
                            std::to_string(i + 1));
      move_to->SetChecked(kTabMenuMoveToBase + static_cast<int>(i),
                          i == menu_tab_index_);
    }
  }

  model->AddItem(kMenuReopenClosed,
                 t("استعادة تبويب مغلق", "Reopen closed tab"));

  model->AddItem(kTabMenuBookmarkAll, t("إضافة إشارة لكل التبويبات",
                                        "Bookmark all tabs"));
  model->AddSeparator();
  model->AddCheckItem(kMenuVerticalTabs, t("إظهار التبويبات العمودية",
                                           "Show vertical tabs"));
  model->SetChecked(kMenuVerticalTabs, vertical_tabs_);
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


void ShellWindow::ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                                 cef_event_flags_t) {
  switch (command_id) {
    case kMenuNewTab: OpenTab("onyx://newtab"); break;
    case kMenuPrivate: {
      auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
      priv->Create();
      Log("PRIVATE_WINDOW", "opened");
      break;
    }
    case kMenuBookmarks: NavigateActive("onyx://bookmarks"); break;
    case 9: AddBookmarkForActive(); break;
    case kMenuHistory: NavigateActive("onyx://history"); break;
    case kMenuDownloads: NavigateActive("onyx://downloads"); break;
    case kMenuPasswords: NavigateActive("onyx://passwords"); break;
    case kMenuPermissions: NavigateActive("onyx://permissions"); break;
    case kMenuClearData: NavigateActive("onyx://clear-data"); break;
    case kMenuExtensions: NavigateActive("onyx://extensions"); break;
    case kMenuWallet: NavigateActive("onyx://wallet"); break;
    case kMenuHostSurfaces: NavigateActive("onyx://host-surfaces"); break;
    case kMenuPdfPreview: {
      Tab* tab = ActiveTab();
      if (tab) ShowPdfPreview(tab->url);
      break;
    }
    case kMenuSettings: NavigateActive("onyx://settings"); break;
    case kMenuPrint: PrintActive(false); break;
    case kMenuSavePdf: PrintActive(true); break;
    case kMenuSuspendInactive: SuspendInactive(true); break;
    case kMenuReliability: NavigateActive("onyx://reliability"); break;
    case kMenuImport: NavigateActive("onyx://import"); break;
    case kMenuUpdate: NavigateActive("onyx://update"); break;
    case kMenuAccessibility: NavigateActive("onyx://accessibility"); break;
    case kMenuReader: ExtractActivePage("reader", "reader"); break;
    case kMenuTranslatePage:
      ExtractActivePage("translate-page", "translate");
      break;
    case kMenuNews: NavigateActive("onyx://news"); break;
    case kMenuNewsDiscover: ExtractActivePage("news-discover", "news"); break;
    case kMenuPlaylistAdd:
      ExtractActivePage("playlist-detect", "playlist");
      break;
    case kMenuPlaylist: NavigateActive("onyx://playlist"); break;
    case kMenuLeoContext: ExtractActivePage("leo-context", "leo"); break;
    case kMenuLeo: NavigateActive("onyx://leo"); break;
    case kMenuSync: NavigateActive("onyx://sync"); break;
    case kMenuTorVpnRewards: NavigateActive("onyx://tor"); break;
    case kMenuFind: ShowFindBar(); break;
    case kMenuExit: CloseWindow(); break;
    case kMenuNewWindow: {
      auto* win = new ShellWindow(private_window_,
                                  {{"onyx://newtab", "", false, false}});
      win->Create();
      Log("NEW_WINDOW", "opened");
      break;
    }
    case kMenuZoomIn: HandleShortcutKey(187, true, false); break;
    case kMenuZoomOut: HandleShortcutKey(189, true, false); break;
    case kMenuZoomReset: HandleShortcutKey('0', true, false); break;
    case kMenuAbout: NavigateActive("onyx://version"); break;
    case kMenuVersion: NavigateActive("onyx://version"); break;
    case kMenuShortcuts: NavigateActive("onyx://shortcuts"); break;
    case kMenuBookmarksBarAlways:
      ApplySetting("bookmarks_bar_always",
                   g_profile.bookmarks_bar_always ? "false" : "true");
      break;
    case kMenuDevTools: OpenDevTools(); break;
    case kMenuSavePage: SavePageHtml(); break;
    case kMenuViewSource: {
      Tab* tab = ActiveTab();
      if (tab && tab->url.rfind("http", 0) == 0)
        OpenTab("view-source:" + tab->url);
      break;
    }
    case kMenuCloseWindow: CloseWindow(); break;
    case kMenuVerticalTabs: ToggleVerticalTabs(); break;
    case kMenuSidebar: ToggleSidebar(); break;
    case kMenuReopenClosed: HandleAccelerator(kAccelReopen); break;
    case kTabMenuNewRight: {
      OpenTab("onyx://newtab");
      if (tabs_.size() > menu_tab_index_ + 2)
        MoveTab(tabs_.size() - 1, menu_tab_index_ + 1);
      break;
    }
    case kTabMenuReload:
      if (auto b = ActiveBrowser()) b->Reload();
      break;
    case kTabMenuDuplicate: DuplicateTab(menu_tab_index_); break;
    case kTabMenuPin: TogglePin(menu_tab_index_); break;
    case kTabMenuMute: {
      if (menu_tab_index_ < tabs_.size()) {
        Tab& tb = tabs_[menu_tab_index_];
        tb.muted = !tb.muted;
        if (tb.view && tb.view->GetBrowser())
          tb.view->GetBrowser()->GetHost()->SetAudioMuted(tb.muted);
        Log("TAB_MUTE", tb.muted ? "muted" : "unmuted");
        RebuildTabStrip();
        SaveSession();
      }
      break;
    }
    case kTabMenuGroupNew: GroupTabNew(menu_tab_index_); break;
    case kTabMenuUngroup: UngroupTab(menu_tab_index_); break;
    case kTabMenuMoveBack:
      if (menu_tab_index_ > 0) MoveTab(menu_tab_index_, menu_tab_index_ - 1);
      break;
    case kTabMenuMoveForward:
      if (menu_tab_index_ + 1 < tabs_.size())
        MoveTab(menu_tab_index_, menu_tab_index_ + 1);
      break;
    case kTabMenuClose: CloseTab(menu_tab_index_); break;
    case kTabMenuCloseDuplicates: CloseDuplicates(menu_tab_index_); break;
    case kTabMenuGroupEdit:
      if (menu_tab_index_ < tabs_.size())
        ShowGroupEditor(tabs_[menu_tab_index_].group_id);
      break;
    case kTabMenuGroupCollapse:
      if (menu_tab_index_ < tabs_.size()) {
        int gid = tabs_[menu_tab_index_].group_id;
        if (collapsed_groups_.count(gid)) collapsed_groups_.erase(gid);
        else collapsed_groups_.insert(gid);
        RebuildTabStrip();
      }
      break;
    case kTabMenuGroupClose:
      if (menu_tab_index_ < tabs_.size())
        CloseGroup(tabs_[menu_tab_index_].group_id);
      break;
    case kTabMenuCloseOthers: CloseOthers(menu_tab_index_); break;
    case kTabMenuCloseRight: CloseRight(menu_tab_index_); break;
    case kTabMenuBookmarkAll: {
      if (!private_window_) {
        for (auto& tb : tabs_) {
          if (tb.url.rfind("http", 0) != 0) continue;
          bool dup = false;
          for (auto& sc : g_profile.shortcuts) dup = dup || sc.second == tb.url;
          if (!dup) g_profile.shortcuts.push_back({tb.title, tb.url});
        }
        SaveProfileNow();
        bookmarks_built_count_ = static_cast<size_t>(-1);
        Log("BOOKMARK_ALL_TABS", std::to_string(g_profile.shortcuts.size()));
      }
      break;
    }
    default:
      if (command_id >= kMenuRecentlyClosedBase &&
          command_id < kMenuRecentlyClosedBase + 100) {
        ReopenClosedAt(
            static_cast<size_t>(command_id - kMenuRecentlyClosedBase));
      } else if (command_id >= kTabMenuMoveToBase &&
          command_id < kTabMenuMoveToBase + 100) {
        MoveTab(menu_tab_index_,
                static_cast<size_t>(command_id - kTabMenuMoveToBase));
      } else if (command_id >= kTabMenuActivateBase &&
                 command_id < kTabMenuActivateBase + 100) {
        ActivateTab(static_cast<size_t>(command_id - kTabMenuActivateBase));
      } else if (command_id >= kTabMenuGroupJoinBase &&
                 command_id < kTabMenuGroupJoinBase + 800) {
        JoinGroup(menu_tab_index_, command_id - kTabMenuGroupJoinBase);
      }
      break;
  }
}

void ShellWindow::HideSuggestions() {
  suggestions_.clear();
  suggestion_sel_ = -1;
  if (suggest_overlay_) suggest_overlay_->SetVisible(false);
}

void ShellWindow::ShowGroupEditor(int group_id) {
  std::string name;
  int color_index = -1;
  for (auto& tab : tabs_) {
    if (tab.group_id == group_id) {
      name = tab.group_name;
      color_index = tab.group_color;
      break;
    }
  }
  if (name.empty()) return;
  if (color_index < 0) color_index = (group_id - 1) % 8;
  auto* popup = new GroupEditorPopup(
      name, color_index, collapsed_groups_.count(group_id) > 0,
      [this, group_id](std::string action, std::string new_name, int color) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self, int gid,
                                   std::string act, std::string nm, int col) {
                                  if (self->closing_) return;  // H1
                                  if (act == "save") {
                                    self->RenameGroup(gid, nm, col);
                                  } else if (act == "collapse") {
                                    if (self->collapsed_groups_.count(gid))
                                      self->collapsed_groups_.erase(gid);
                                    else
                                      self->collapsed_groups_.insert(gid);
                                    self->RebuildTabStrip();
                                  } else if (act == "ungroup") {
                                    for (size_t i = 0; i < self->tabs_.size(); ++i)
                                      if (self->tabs_[i].group_id == gid)
                                        self->UngroupTab(i);
                                  } else if (act == "close") {
                                    self->CloseGroup(gid);
                                  }
                                },
                                CefRefPtr<ShellWindow>(this), group_id,
                                action, new_name, color));
      });
  CefWindow::CreateTopLevelWindow(popup);
}

void ShellWindow::ShowSiteInfo() {
  Tab* tab = ActiveTab();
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
    std::ifstream in(DataDir() + "/permissions.txt");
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
      SiteBlockedCount(host), perms,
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
                                    self->NavigateActive("onyx://permissions");
                                  }
                                },
                                CefRefPtr<ShellWindow>(this), origin,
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

void ShellWindow::SavePageHtml() {
  auto browser = ActiveBrowser();
  Tab* tab = ActiveTab();
  if (!browser || !tab) return;
  std::string dir = private_window_
                        ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                          : "/tmp") +
                              "/Downloads"
                        : DataDir() + "/downloads";
  browser->GetMainFrame()->GetSource(new SavePageVisitor(dir, tab->title));
}

void ShellWindow::OpenDevTools() {
  auto browser = ActiveBrowser();
  if (!browser) return;
  CefWindowInfo window_info;
  CefBrowserSettings settings;
  browser->GetHost()->ShowDevTools(window_info, nullptr, settings,
                                   CefPoint());
  Log("DEVTOOLS_OPENED", "");
}

void ShellWindow::CopyTextViaPage(const std::string& text) {
  auto browser = ActiveBrowser();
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

void ShellWindow::ShowSuggestions() {
  if (!window_ || !omnibox_) return;
  std::string query = omnibox_->GetText().ToString();
  Tab* tab = ActiveTab();
  if (query.empty() || (tab && query == DisplayUrl(*tab))) {
    HideSuggestions();
    return;
  }
  std::string history_tsv, bookmarks_tsv;
  if (!private_window_) {
    for (auto& hp : history_pairs_) {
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
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_) continue;
    std::string title = tabs_[i].title, url = tabs_[i].url;
    for (auto& c : title) if (c == char(9) || c == char(10)) c = ' ';
    for (auto& c : url) if (c == char(9) || c == char(10)) c = ' ';
    tabs_tsv += title + char(9) + url + char(9) + std::to_string(i) +
                char(10);
  }
  char buf[16384];
  // TEAM9/VIS-12: خاصة تنادي مدخل الخاصة البنيوي
  // (لا سجل/إشارات في توقيعه)، لا العامة بقيم فارغة.
  int n = private_window_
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
      new SizedPanelDelegate(panel_w, height, color::kSurface));
  panel->SetBackgroundColor(color::kSurface);
  CefBoxLayoutSettings settings;
  settings.horizontal = false;
  settings.inside_border_horizontal_spacing = 6;
  settings.inside_border_vertical_spacing = 6;
  settings.between_child_spacing = 0;
  panel->SetToBoxLayout(settings);
  // TEAM11: خط ذهبي علوي يربط اللوحة بهوية ONYX.
  auto gold_bar = CefPanel::CreatePanel(
      new SizedPanelDelegate(panel_w - 12, 2, color::kAccent));
  gold_bar->SetBackgroundColor(color::kAccent);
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
          new SizedPanelDelegate(panel_w - 12, 38, color::kSurfaceHover));
      row_panel->SetBackgroundColor(color::kSurfaceHover);
      pill_bgs_.push_back({row_panel, color::kSurfaceHover});
      row_panel->SetToFillLayout();
      {
        auto bg = CefLabelButton::CreateLabelButton(this, "");
        bg->SetID(kBtnSuggestionBase + static_cast<int>(i));
        bg->SetMinimumSize(CefSize(panel_w - 12, 38));
        bg->SetMaximumSize(CefSize(panel_w - 12, 38));
        auto img = icon::Pill(panel_w - 12, 38, color::kSurfaceHover, 8);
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
      window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, false);
  if (suggest_overlay_) {
    // تحت شريط العنوان مباشرة؛ في RTL يبدأ من اليمين.
    int x = chrome_pill_x_;
    int w = panel_w;
    x = std::clamp(x, 8, std::max(8, g_opt.width - w - 8));
    suggest_overlay_->SetBounds(
        CefRect(x, layout::kChromeUiHeight + 6, w, height));
    suggest_overlay_->SetVisible(true);
    panel->SetBackgroundColor(color::kSurface);
  }
  // VIS-12: العدد وحالة خاصة فقط (لا نص استعلام) حتى
  // يُختبر تشغيلًا أن خاصة بلا سجل/إشارات.
  Log("OMNIBOX_SUGGESTIONS",
      "count=" + std::to_string(suggestions_.size()) +
          " private=" + (private_window_ ? "1" : "0"));
}

void ShellWindow::ChooseSuggestion(size_t index) {
  if (index >= suggestions_.size()) return;
  auto sug = suggestions_[index];
  HideSuggestions();
  if (sug.kind == "tab" && sug.tab_index >= 0 &&
      static_cast<size_t>(sug.tab_index) < tabs_.size()) {
    ActivateTab(static_cast<size_t>(sug.tab_index));
    Log("OMNIBOX_SWITCH_TAB", std::to_string(sug.tab_index));
    return;
  }
  NavigateActive(sug.url);
  if (auto browser = ActiveBrowser()) browser->GetHost()->SetFocus(true);
}

void ShellWindow::OnAfterUserAction(CefRefPtr<CefTextfield> field) {
  if (field == omnibox_) {
    suggestion_sel_ = -1;
    ShowSuggestions();
  } else if (find_field_ && field == find_field_) {
    RunFind(true, false);  // بحث تزايدي كما الأصل
  }
}

bool ShellWindow::OnKeyEvent(CefRefPtr<CefTextfield> field,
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

bool ShellWindow::OnKeyboardEvent(CefRefPtr<CefTextfield> field,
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

bool ShellWindow::HandleTextfieldKey(CefRefPtr<CefTextfield> field, int vk,
                                     uint32_t modifiers) {
  // TEAM16-RECORDING: مفاتيح X11 keysym إن وصلت
  // مكان vk على Linux تُطبَّع لقيم Windows نفسها.
  if (vk == 65293 || vk == 65421) vk = 13;       // Return / KP_Enter
  else if (vk == 65307) vk = 27;                 // Escape
  else if (vk == 65364) vk = 40;                 // Down
  else if (vk == 65362) vk = 38;                 // Up
  bool is_find = find_field_ && field == find_field_;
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
  if (vk == 27 && MenuOpen()) {  // TEAM14
    DismissDarkMenu("escape");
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
      if (Tab* tab = ActiveTab()) omnibox_->SetText(DisplayUrl(*tab));
      return true;
    }
    if (vk != 13) return false;  // Enter
    std::string input = omnibox_->GetText().ToString();
    Log("OMNIBOX_ENTER", SafeUrlForLog(ResolveInput(input)));
    HideSuggestions();
    NavigateActive(input);
    if (auto browser = ActiveBrowser()) browser->GetHost()->SetFocus(true);
    return true;
  }
  if (is_find) {
    if (vk == 27) {
      CloseFindBar();
      return true;
    }
    if (vk != 13) return false;
    bool shift = (modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
    RunFind(!shift, true);
    return true;
  }
  return false;
}


void ShellWindow::ShowShieldsPanel() {
  if (!window_) return;
  if (shields_popup_) {
    shields_popup_->Close();
    shields_popup_ = nullptr;
    return;
  }
  Tab* tab = ActiveTab();
  std::string host = tab ? onyx::HostOf(tab->url) : "";
  shields_popup_ = new ShieldsPopup(
      host.empty() ? (tab ? tab->url : "") : host,
      SiteBlockedCount(host),
      SiteShieldsFor(host),
      [this](int action) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self, int a) {
                                  self->HandleShieldsAction(a);
                                },
                                CefRefPtr<ShellWindow>(this), action));
      });
  CefWindow::CreateTopLevelWindow(shields_popup_);
  Log("SHIELDS_PANEL", "blocked=" + std::to_string(blocked_here_));
}


void ShellWindow::ShowPermissionPrompt(
    const std::string& origin, uint32_t bits,
    CefRefPtr<CefPermissionPromptCallback> callback) {
  auto* popup = new PermissionPopup(origin, bits, callback, DataDir());
  CefWindow::CreateTopLevelWindow(popup);
}

void ShellWindow::ShowFindBar() {
  if (!window_) return;
  auto panel = CefPanel::CreatePanel(
      new SizedPanelDelegate(420, 48, color::kSurface));
  panel->SetBackgroundColor(color::kSurface);
  CefBoxLayoutSettings settings;
  settings.horizontal = true;
  settings.inside_border_horizontal_spacing = 8;
  settings.inside_border_vertical_spacing = 8;
  panel->SetToBoxLayout(settings);
  find_field_ = CefTextfield::CreateTextfield(this);
  find_field_->SetPlaceholderText(Rtl() ? "بحث في الصفحة" : "Find in page");
  find_field_->SetAccessibleName(Rtl() ? "بحث في الصفحة" : "Find in page");
  find_field_->SetBackgroundColor(color::kBg);
  auto find_prev = MakeIconButton(Rtl() ? icon::kChevronRight : icon::kChevronLeft,
                                  kBtnFindPrev, Rtl() ? "السابق" : "Previous",
                                  color::kWhite, 30, 32, 16);
  auto find_next = MakeIconButton(Rtl() ? icon::kChevronLeft : icon::kChevronRight,
                                  kBtnFindNext, Rtl() ? "التالي" : "Next",
                                  color::kWhite, 30, 32, 16);
  auto find_close = MakeIconButton(icon::kClose, kBtnFindClose,
                                   Rtl() ? "إغلاق البحث" : "Close find bar",
                                   color::kWhite, 30, 32, 16);
  // TEAM14-INTEGRATION: عدّاد «نشط/عدد» من
  // CefFindHandler عبر Rust، بجانب الحقل كما الأصل.
  find_count_ = MakeButton("0/0", 0, 56, color::kSurface, color::kMuted);
  find_count_->SetAccessibleName(Rtl() ? "عدد نتائج البحث"
                                       : "Find result count");
  std::vector<CefRefPtr<CefView>> find_views = {find_field_, find_count_,
                                                find_prev, find_next,
                                                find_close};
  if (Rtl()) std::reverse(find_views.begin(), find_views.end());
  for (auto& v : find_views) panel->AddChildView(v);
  if (auto layout_ptr = panel->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout())
      box->SetFlexForView(find_field_, 1);
  }
  find_overlay_ =
      window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, true);
  if (find_overlay_) {
    find_overlay_->SetBounds(CefRect(Rtl() ? 20 : g_opt.width - 440, 84, 420, 48));
    find_overlay_->SetVisible(true);
    panel->SetBackgroundColor(color::kSurface);
  }
  find_field_->RequestFocus();
  Log("FIND_BAR", "shown");
}

bool ShellWindow::HandleAccelerator(int command_id) {
  switch (command_id) {
    case kAccelNewTab: OpenTab("onyx://newtab"); return true;
    case kAccelCloseTab: CloseTab(active_); return true;
    case kAccelOmnibox:
      if (chrome_view_ && chrome_view_->GetBrowser()) {
        chrome_view_->RequestFocus();
        chrome_view_->GetBrowser()->GetMainFrame()->ExecuteJavaScript(
            "window.__onyxFocusUrl&&__onyxFocusUrl()",
            chrome_view_->GetBrowser()->GetMainFrame()->GetURL(), 0);
      } else if (omnibox_) {
        omnibox_->RequestFocus();
        omnibox_->SelectAll(false);
      }
      return true;
    case kAccelReload:
      if (auto b = ActiveBrowser()) b->Reload();
      return true;
    case kAccelFind: ShowFindBar(); return true;
    case kAccelPrint: PrintActive(false); return true;
    case kAccelReopen:
      if (!closed_tabs_.empty()) ReopenClosedAt(closed_tabs_.size() - 1);
      return true;
  }
  return false;
}

bool ShellWindow::HandleShortcutKey(int vk, bool ctrl, bool shift) {
  if (closing_ || !ctrl) return false;  // H1
  switch (vk) {
    case 'T': return HandleAccelerator(shift ? kAccelReopen : kAccelNewTab);
    case 'W':
      if (shift) { CloseWindow(); return true; }
      return HandleAccelerator(kAccelCloseTab);
    case 'H': NavigateActive("onyx://history"); return true;
    case 'J': NavigateActive("onyx://downloads"); return true;
    case 'O':
      if (shift) { NavigateActive("onyx://bookmarks"); return true; }
      return false;
    case 'B':
      if (shift) {
        ApplySetting("bookmarks_bar_always",
                     g_profile.bookmarks_bar_always ? "false" : "true");
        return true;
      }
      return false;
    case 'I':
      if (shift) { OpenDevTools(); return true; }
      return false;
    case 'U': {
      Tab* t = ActiveTab();
      if (t && t->url.rfind("http", 0) == 0) OpenTab("view-source:" + t->url);
      return true;
    }
    case 'S': SavePageHtml(); return true;
    case 'L': return HandleAccelerator(kAccelOmnibox);
    case 'R': return HandleAccelerator(kAccelReload);
    case 'F': return HandleAccelerator(kAccelFind);
    case 'P': return HandleAccelerator(kAccelPrint);
    case 'D': AddBookmarkForActive(); return true;
    case 'N': {
      if (shift) {
        auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
        priv->Create();
        Log("PRIVATE_WINDOW", "opened");
      } else {
        auto* win = new ShellWindow(private_window_,
                                    {{"onyx://newtab", "", false, false}});
        win->Create();
        Log("NEW_WINDOW", "opened");
      }
      return true;
    }
    case 33:  // PageUp: تبويب سابق، ومع Shift نقل للخلف
      if (shift) {
        if (active_ > 0) MoveTab(active_, active_ - 1);
      } else if (!tabs_.empty()) {
        ActivateTab((active_ + tabs_.size() - 1) % tabs_.size());
      }
      return true;
    case 34:  // PageDown: تبويب تالٍ، ومع Shift نقل للأمام
      if (shift) {
        if (active_ + 1 < tabs_.size()) MoveTab(active_, active_ + 1);
      } else if (!tabs_.empty()) {
        ActivateTab((active_ + 1) % tabs_.size());
      }
      return true;
    case 9:  // Tab
      if (!tabs_.empty()) {
        size_t next = shift ? (active_ + tabs_.size() - 1) % tabs_.size()
                            : (active_ + 1) % tabs_.size();
        ActivateTab(next);
      }
      return true;
    case 187: case 107: {  // + zoom in
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = std::min(3.0, t->zoom + 0.5);
        ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    case 189: case 109: {  // - zoom out
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = std::max(-3.0, t->zoom - 0.5);
        ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    default:
      if (vk >= '1' && vk <= '9' && !shift) {
        size_t idx = vk == '9' ? tabs_.size() - 1
                               : static_cast<size_t>(vk - '1');
        if (idx < tabs_.size()) ActivateTab(idx);
        return true;
      }
      return false;
    case '0': {
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = 0.0;
        ActiveBrowser()->GetHost()->SetZoomLevel(0.0);
      }
      return true;
    }
  }
  return false;
}

void ShellWindow::SaveSession(bool clean_exit) {
  if (private_window_) return;  // TABSTATE: خاصة لا حالة على قرص عادية
  // TABSTATE v2: أسطر nav/nave بعد سطر تبويبها تحمل سجل
  // تنقله وتمريره بحدود معلنة (50 إدخالًا، 64KiB
  // للتبويب)؛ قارئ v1 القديم لا يقرأ v2، وقارئنا يقرأ
  // الاثنين. خاصة لا تصل هنا أصلًا.
  std::string content = "onyx-session-v2\tclean=" +
                        std::to_string(clean_exit ? 1 : 0) +
                        "\tactive=" + std::to_string(active_) + "\n";
  long long now = static_cast<long long>(std::time(nullptr));
  int ordinal = 0;
  auto append_nav = [&](const TabNavState& nav,
                        const std::string& saved_url) {
    if (nav.index < 0 ||
        nav.index >= static_cast<int>(nav.entries.size()) ||
        nav.entries[nav.index].url != saved_url)
      return;
    std::vector<NavEntryState> entries = nav.entries;
    int index = nav.index;
    auto serialized_bytes = [&]() {
      size_t bytes = 0;
      for (const auto& e : entries) bytes += e.url.size() + e.title.size() + 48;
      return bytes;
    };
    while (entries.size() > kNavMaxEntries ||
           (entries.size() > 1 &&
            serialized_bytes() > kNavMaxSerializedBytes)) {
      if (index > 0) {
        entries.erase(entries.begin());
        --index;
      } else {
        entries.pop_back();
      }
    }
    content += "nav\t" + std::to_string(ordinal) + "\t" +
               std::to_string(index) + "\t" + std::to_string(now) + "\n";
    for (const auto& e : entries) {
      char scroll_buf[64];
      std::snprintf(scroll_buf, sizeof(scroll_buf), "%.1f\t%.1f",
                    ClampScroll(e.scroll_x), ClampScroll(e.scroll_y));
      content += "nave\t" + std::to_string(ordinal) + "\t" +
                 EscField(e.url) + "\t" +
                 EscField(TruncateUtf8(e.title, kNavMaxTitleBytes)) +
                 "\t" + scroll_buf + "\t" + (e.post ? "1" : "0") + "\n";
    }
  };
  for (const auto& tab : tabs_) {
    if (tab.url.rfind("data:", 0) == 0 || tab.url.empty()) continue;
    // S7-01/S7-03 حزام أخير: لا مسار مشغل ولا query داخلية
    // في session.txt مهما كان مصدر العنوان.
    std::string saved_url =
        IsPlayerFileUrl(tab.url) ? "onyx://playlist"
        : tab.url.rfind("onyx://", 0) == 0 ? StripQuery(tab.url)
                                           : StripUserinfo(tab.url);
    content += EscField(saved_url) + "\t" + EscField(TruncateUtf8(tab.title, kNavMaxTitleBytes)) + "\t" +
               (tab.pinned ? "1" : "0") + "\t" +
               (tab.suspended ? "1" : "0") + "\t" +
               std::to_string(tab.group_id) + "\t" +
               EscField(tab.group_name) + "\t" + (tab.muted ? "1" : "0") +
               "\t" + std::to_string(tab.group_color) + "\n";
    append_nav(tab.nav, saved_url);
    ++ordinal;
  }
  // SOAK-04: تبويبات إقلاع لم تُفتح بعد (إغلاق مبكر أثناء
  // الفتح المتدرج) تبقى في الجلسة ولا تضيع.
  for (const auto& t : pending_deferred_tabs_) {
    if (t.url.rfind("data:", 0) == 0 || t.url.empty()) continue;
    std::string saved_url =
        IsPlayerFileUrl(t.url) ? "onyx://playlist"
        : t.url.rfind("onyx://", 0) == 0 ? StripQuery(t.url)
                                         : StripUserinfo(t.url);
    content += EscField(saved_url) + "\t" + EscField(TruncateUtf8(t.title, kNavMaxTitleBytes)) + "\t" +
               (t.pinned ? "1" : "0") + "\t" + (t.suspended ? "1" : "0") +
               "\t" + std::to_string(t.group_id) + "\t" +
               EscField(t.group_name) + "\t" + (t.muted ? "1" : "0") +
               "\t" + std::to_string(t.group_color) + "\n";
    append_nav(t.nav, saved_url);
    ++ordinal;
  }
  WriteFile0600Atomic(SessionPath(), content);
}

void ShellWindow::ApplyStateForScreenshot() {
  if (state_applied_) return;
  state_applied_ = true;
  Log("STATE", g_opt.state);
  if (g_opt.state == "menu" && menu_btn_) {
    CefPoint point(Rtl() ? 40 : g_opt.width - 40, 76);
    OnMenuButtonPressed(menu_btn_, point, nullptr);
  } else if (g_opt.state == "tabmenu" && tab_search_btn_) {
    CefPoint point(Rtl() ? g_opt.width - 40 : 40, 40);
    OnMenuButtonPressed(tab_search_btn_, point, nullptr);
  } else if (g_opt.state == "vertical") {
    ToggleVerticalTabs(false);
  } else if (g_opt.state == "vertical-collapsed") {
    SetVerticalTabs(true, false);
    if (!vertical_collapsed_) ToggleVerticalCollapsed(false);
  } else if (g_opt.state == "sidebar") {
    ToggleSidebar(false);
  } else if (g_opt.state == "suggestions" && omnibox_) {
    omnibox_->RequestFocus();
    omnibox_->SetText("git");
    ShowSuggestions();
  } else if (g_opt.state == "tabops") {
    // إثبات تشغيل: تثبيت وتجميع ونقل وعمودية وشريط جانبي.
    while (tabs_.size() < 4) OpenTab("onyx://newtab", false);
    ActivateTab(1);
    TogglePin(1);
    GroupTabNew(2);
    JoinGroup(3, tabs_[2].group_id);
    MoveTab(3, 1);
    ToggleSidebar(false);
    Log("TABOPS_DONE", "tabs=" + std::to_string(tabs_.size()) +
                           " pinned=" + std::to_string(PinnedCount()) +
                           " group2=" + std::to_string(tabs_[2].group_id) +
                           " group3=" + std::to_string(tabs_[3].group_id));
  } else if (g_opt.state == "shields") {
    ShowShieldsPanel();
  } else if (g_opt.state == "groupeditor") {
    while (tabs_.size() < 3) OpenTab("onyx://newtab", false);
    if (tabs_[1].group_id == 0) GroupTabNew(1);
    JoinGroup(2, tabs_[1].group_id);
    ShowGroupEditor(tabs_[1].group_id);
  } else if (g_opt.state == "siteinfo") {
    ShowSiteInfo();
  } else if (g_opt.state == "audible") {
    // إثبات تعليق صوتي: تفعيل تبويب الوسائط حتى يبدأ
    // التشغيل بلا حجب autoplay، ثم العودة للأول فيصبح
    // صوتيًا خاملًا مقاسًا من العارض.
    if (tabs_.size() > 1) {
      ActivateTab(1);
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (!self->closing_ && self->tabs_.size() > 1 &&
                    self->tabs_[1].view &&
                    self->tabs_[1].view->GetBrowser()) {
                  CefMouseEvent event;
                  event.x = 640;
                  event.y = 300;
                  event.modifiers = 0;
                  auto host = self->tabs_[1].view->GetBrowser()->GetHost();
                  host->SendMouseClickEvent(event, MBT_LEFT, false, 1);
                  host->SendMouseClickEvent(event, MBT_LEFT, true, 1);
                  Log("AUDIBLE_TEST_CLICK", "");
                }
              },
              CefRefPtr<ShellWindow>(this)),
          3000);
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (!self->closing_) self->ActivateTab(0);  // H1
              },
              CefRefPtr<ShellWindow>(this)),
          7000);
    }
  } else if (g_opt.state == "find") {
    ShowFindBar();
  } else if (g_opt.state == "privatepref") {
    // حالة إثبات: تغيير إعداد مستمر + إعداد جلسة داخل
    // النافذة الخاصة عبر مسار ApplySetting نفسه.
    ApplySetting("vertical_tabs", "true");
    ApplySetting("bookmarks_bar", "false");
  } else if (g_opt.state == "hostsurfaces") {
    // حالة إثبات/لقطة: أحداث أسطح حقيقية عبر FFI
    // نفسه ثم صفحة الأسطح تعرض المعلّق وبواباته.
    HostSurfaceEvent("drm", DataDir() + "\thttps://video.example");
    HostSurfaceEvent("threat", "https://files.example/setup.exe\t\t999");
    HostSurfaceEvent("wallet",
                     "https://example.com\texample.com");
    HostSurfaceEvent("pdf", "https://example.com/doc.pdf\t595\t842");
    NavigateActive("onyx://host-surfaces");
  } else if (g_opt.state == "omnibox" && omnibox_) {
    omnibox_->RequestFocus();
    omnibox_->SelectAll(false);
  } else if (g_opt.state.rfind("contextmenu", 0) == 0) {
    // TEAM13 إثبات حي: نقرة يمين حقيقية على الصفحة
    // فتظهر قائمة السياق الداكنة عند النقر؛ وchoose
    // يضغط صف «نسخ عنوان الرابط» (29009) بعد ظهورها
    // فيمر الاختيار عبر callback إلى أمرنا.
    bool bottom = g_opt.state == "contextmenu-bottom";
    bool choose = g_opt.state == "contextmenu-choose";
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, bool bottom) {
              if (self->closing_) return;
              auto browser = self->ActiveBrowser();
              if (!browser) return;
              CefMouseEvent event;
              event.x = 320;
              event.y = bottom ? 640 : 220;
              event.modifiers = 0;
              auto host = browser->GetHost();
              host->SendMouseClickEvent(event, MBT_RIGHT, false, 1);
              host->SendMouseClickEvent(event, MBT_RIGHT, true, 1);
              Log("CONTEXTMENU_TEST_CLICK",
                  "y=" + std::to_string(event.y));
            },
            CefRefPtr<ShellWindow>(this), bottom),
        2500);
    if (choose) {
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (self->closing_) return;
                auto btn = CefLabelButton::CreateLabelButton(self, "");
                btn->SetID(100000 + 29009);  // kCtxCopyLink
                self->OnButtonPressed(btn);
              },
              CefRefPtr<ShellWindow>(this)),
          5000);
    }
  }
}

// --- أحداث العميل ---

void ShellWindow::BrowserCreated(int browser_id) {
  // SUSP-05: الربط بمعرّف عرض التبويب الفعلي وحده؛
  // تخمين «أول تبويب بلا معرّف» قد يسند منبثقة لتبويب
  // مستأنف فيصل قياس/تحميل لغير صاحبه. بلا مطابقة
  // عرض لا إسناد (منبثقة/DevTools ليست تبويبًا).
  bool bound = false;
  for (auto& tab : tabs_) {
    if (tab.view && tab.view->GetBrowser() &&
        tab.view->GetBrowser()->GetIdentifier() == browser_id) {
      tab.browser_id = browser_id;
      bound = true;
      break;
    }
  }
  Log("BROWSER_CREATED",
      "id=" + std::to_string(browser_id) + (bound ? "" : " unbound=1"));
  RefreshChrome();
}
void ShellWindow::BrowserClosed(int browser_id) {
  onyx_pdf_find_close(browser_id);  // TEAM14 جلسة بحثه تنتهي معه
  // HARD-01: أي مرجع عرض معلّق لهذا المتصفح يُسقط هنا
  // إن دُمّر بهدم النافذة دون DoClose، فلا يتسرب.
  for (size_t i = 0; i < closing_views_.size(); ++i) {
    CefRefPtr<CefBrowser> view_browser = closing_views_[i]->GetBrowser();
    if (view_browser && view_browser->GetIdentifier() == browser_id) {
      closing_views_.erase(closing_views_.begin() +
                           static_cast<long>(i));
      break;
    }
  }
  Log("BROWSER_CLOSED", "id=" + std::to_string(browser_id) +
                            " closing_views=" +
                            std::to_string(closing_views_.size()));
}
void ShellWindow::LoadEnded(int browser_id, const std::string& url,
                            int status) {
  int i = TabIndexForBrowser(browser_id);
  if (i >= 0) tabs_[i].last_active_s = NowS();  // خمول من انتهاء التحميل
  Log("LOAD_END", "tab=" + std::to_string(i) +
                      " browser=" + std::to_string(browser_id) +
                      " status=" + std::to_string(status) + " " +
                      SafeUrlForLog(url));
  // TABSTATE: لقطة سجل بعد كل تحميل + استعادة تمرير
  // معلّق إن طابق الرابط المحمَّل فعلًا (إعادة توجيه
  // لرابط آخر تسقط الاستعادة، لا تمرير لصفحة غريبة).
  if (i >= 0 && url.rfind("http", 0) == 0) {
    CaptureNavState(tabs_[i]);
    Tab& tab = tabs_[i];
    if (tab.has_pending_scroll && status < 400) {
      if (url == tab.pending_scroll_url && tab.view &&
          tab.view->GetBrowser()) {
        char js[160];
        std::snprintf(js, sizeof(js),
                      "(function(){try{window.scrollTo(%.1f,%.1f)}"
                      "catch(e){}})()",
                      tab.pending_scroll_x, tab.pending_scroll_y);
        tab.view->GetBrowser()->GetMainFrame()->ExecuteJavaScript(js, url,
                                                                   0);
        Log("TABSTATE_SCROLL_RESTORED",
            "tab=" + std::to_string(i) + " x=" +
                std::to_string(static_cast<long long>(tab.pending_scroll_x)) +
                " y=" +
                std::to_string(static_cast<long long>(tab.pending_scroll_y)));
        // إعادة واحدة بعد استقرار التخطيط (صور/خطوط)؛
        // محروسة بنفس المتصفح والرابط فلا تخطف تنقّلًا.
        int bid = browser_id;
        double px = tab.pending_scroll_x, py = tab.pending_scroll_y;
        std::string purl = tab.pending_scroll_url;
        CefPostDelayedTask(
            TID_UI,
            base::BindOnce(
                [](CefRefPtr<ShellWindow> self, int bid, double px,
                   double py, std::string purl) {
                  if (self->closing_) return;  // H1
                  int k = self->TabIndexForBrowser(bid);
                  if (k < 0 || self->tabs_[k].url != purl ||
                      !self->tabs_[k].view ||
                      !self->tabs_[k].view->GetBrowser())
                    return;
                  char js2[160];
                  std::snprintf(js2, sizeof(js2),
                                "(function(){try{if(window.scrollY<%.1f)"
                                "window.scrollTo(%.1f,%.1f)}catch(e){}})()",
                                py - 2, px, py);
                  self->tabs_[k].view->GetBrowser()->GetMainFrame()
                      ->ExecuteJavaScript(js2, purl, 0);
                },
                CefRefPtr<ShellWindow>(this), bid, px, py, purl),
            700);
      } else {
        Log("TABSTATE_SCROLL_DROPPED",
            "tab=" + std::to_string(i) + " reason=url-mismatch");
      }
      tab.has_pending_scroll = false;
    }
  }
  // سجل بطابع زمني وعنوان (S45-04) حتى يعمل حذف بمدى وبحث.
  if (!private_window_ && i >= 0 && url.rfind("http", 0) == 0) {
    std::string title = tabs_[i].title;
    for (auto& c : title) if (c == '\t' || c == '\n') c = ' ';
    std::string clean_url = StripUserinfo(url);  // TABR-01
    for (auto& c : clean_url) if (c == '\t' || c == '\n') c = ' ';
    if (history_.empty() || history_.back() != clean_url) {
      // LINK-05/H4: قصّ المنتهي عند التسجيل، لكن فحص
      // كل الأسطر وإعادة بناء القوائم مع كل انتهاء
      // تحميل كان O(n^2) لتبويبات متنقلة؛ القصّ الكامل
      // كل 60 ثانية كحد أقصى (وعند الإقلاع/فعل تاريخ
      // كما كان)، والتسجيل بينهما إلحاق تزايدي.
      long long now = static_cast<long long>(std::time(nullptr));
      size_t pruned = 0;
      if (NowS() - last_history_prune_s_ >= 60) {
        last_history_prune_s_ = NowS();
        pruned = PruneHistoryViaLink(
            &history_lines_, now, g_profile.history_retention_days);
        if (pruned > 0) RefreshHistoryFromLines();
      }
      std::string line =
          std::to_string(now) + "\t" + clean_url + "\t" + title;
      history_lines_.push_back(line);
      history_.push_back(clean_url);
      history_pairs_.push_back({clean_url, title});
      if (pruned > 0) {
        SaveHistory();
        Log("HISTORY_RETENTION_PRUNED",
            "record count=" + std::to_string(pruned) + " pref_days=" +
                std::to_string(g_profile.history_retention_days));
      } else {
        AppendFile0600(g_profile_dir + "/history.txt", line + "\n");
      }
      Log("HISTORY_RECORDED", SafeUrlForLog(clean_url));
    }
  }
  RequestCoalescedUi(false, true, false);  // H4
  // TEAM9: PSST ينفذ في الصفحة بعد تحميلها.
  if (i >= 0 && status < 400 && url.rfind("http", 0) == 0)
    RunPsstForTab(static_cast<size_t>(i), url);
  // TEAM12/TEAM14-INTEGRATION: PDF يفتح في عارض
  // Chromium الحقيقي، وسجل PDF_VIEWER بقرار Rust
  // بنوع المحتوى (كود 0) لا بامتداد الرابط — /doc
  // بلا امتداد بنوع application/pdf يُسجَّل الآن،
  // و.pdf بنوع غير PDF لا يُسجَّل. وقت انتهاء
  // التحميل هنا هو بدء عدّ جاهزية بوابة الطباعة.
  if (i >= 0 && status < 400) {
    Tab& tab = tabs_[i];
    if (tab.pdf_decision == 0 &&
        PdfUrlBase(url) == PdfUrlBase(tab.pdf_url)) {
      tab.pdf_load_end_s = NowS();
      Log("PDF_VIEWER", SafeUrlForLog(url) + " mime-decision=0");
    } else if (tab.pdf_decision == 0 &&
               (url.rfind("http", 0) == 0 ||
                url.rfind("file://", 0) == 0 ||
                url.rfind("onyx://", 0) == 0)) {
      // تنقّل بعيد عن المستند: قرار PDF لا يلتصق
      // بالصفحة التالية (طباعة/تنزيل ببوابة قديمة).
      tab.pdf_decision = -99;
      tab.pdf_url.clear();
      tab.pdf_load_end_s = -1e9;
      tab.pdf_viewer_ready = false;
      tab.pdf_viewer_pages = 0;
    }
  }
  if (i == static_cast<int>(active_)) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          if (!self->closing_) self->ApplyStateForScreenshot();  // H1
        }, CefRefPtr<ShellWindow>(this)),
        600);
    if (!g_opt.pdf_out.empty()) {
      static bool pdf_done = false;
      if (!pdf_done) {
        pdf_done = true;
        CefPostDelayedTask(
            TID_UI,
            base::BindOnce([](CefRefPtr<ShellWindow> self) {
              if (!self->closing_) self->PrintActive(true);  // H1
            }, CefRefPtr<ShellWindow>(this)),
            800);
      }
    }
  }
}
// SUSP-01: بدء تحميل جديد يبطل قياس صوت/نموذج السابق
// كليًا؛ اكتماله يطلب قياسًا طازجًا لصفحته الحالية.
void ShellWindow::LoadingStateChanged(int browser_id, bool is_loading) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  tabs_[i].is_loading = is_loading;
  if (is_loading) {
    tabs_[i].state_measured_s = -1e9;
    tabs_[i].measured_href.clear();
    tabs_[i].audible = false;
    tabs_[i].has_unsaved_form = false;
    tabs_[i].protected_log_for_measured_s = -1e9;
  } else if ((tabs_[i].url.rfind("http", 0) == 0 ||
              tabs_[i].url.rfind("file://", 0) == 0) &&
             !tabs_[i].suspended) {
    RequestTabState(tabs_[i], true);
  }
}

void ShellWindow::NoteDownloadActivity(int browser_id, int delta) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = tabs_[i];
  if (delta > 0) ++tab.active_downloads;
  if (delta < 0 && tab.active_downloads > 0) --tab.active_downloads;
  // H3: بدء/انتهاء التنزيل نشاط؛ نبضات تقدم CEF كل
  // 500ms لا تُصفّر الخمول وإلا لم يُحاول التعليق أصلًا
  // وبقي حارس active_downloads بلا اختبار/أثر.
  if (delta != 0) tab.last_active_s = NowS();
}

void ShellWindow::AddressChanged(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  // H3: تغيّر العنوان بدء تنقّل فعلي؛ الخمول كان يُحسب
  // من انتهاء التحميل فقط فيُعلَّق تبويب يتنقل كل 700ms
  // وسط نشاطه إن تأخر LoadEnded تحت الحمل عن العتبة.
  if (url.rfind("http", 0) == 0) tabs_[i].last_active_s = NowS();
  // SUSP-01: عنوان جديد (تنقّل/SPA/هاش) يبطل قياس
  // الصفحة السابقة؛ لا حماية ولا سماح بقياس غير صفحته.
  if (url.rfind("http", 0) == 0 && url != tabs_[i].url) {
    tabs_[i].state_measured_s = -1e9;
    tabs_[i].measured_href.clear();
    tabs_[i].audible = false;
    tabs_[i].has_unsaved_form = false;
    tabs_[i].protected_log_for_measured_s = -1e9;
  }
  // S7-01: عنوان تبويب المشغل يبقى onyx://playlist؛
  // مسار file: المحلي لا يدخل الشريط ولا الجلسة أبدًا.
  if (url.rfind("data:", 0) != 0 && !IsPlayerFileUrl(url)) {
    if (url.rfind("http", 0) == 0 &&
        onyx::HostOf(url) != onyx::HostOf(tabs_[i].url))
      onyx_reset_site_count(onyx::HostOf(url).c_str());
    tabs_[i].url = url.rfind("onyx://", 0) == 0 ? StripQuery(url) : url;
  }
  // TABSTATE: تنقّل حقيقي لرابط آخر يلغي تمريرًا
  // معلّقًا؛ about:blank الابتدائي عند إنشاء متصفح
  // الاستئناف/الرجوع لا يلغيه. ولقطة سجل تلتقط
  // التنقّل داخل الصفحة/الرجوع أيضًا.
  if (tabs_[i].has_pending_scroll && url != tabs_[i].pending_scroll_url &&
      (url.rfind("http", 0) == 0 || url.rfind("onyx://", 0) == 0))
    tabs_[i].has_pending_scroll = false;
  if (url.rfind("http", 0) == 0) CaptureNavState(tabs_[i]);
  // تغير الأصل: أيقونة الموقع السابق لا تبقى؛ جرّب مخزن
  // مجلد البيانات فورًا (تبويب مستعاد/معلَّق يظهر أيقونته
  // قبل أي جلب)، والجلب الحي يأتي من OnFaviconURLChange.
  if (url.rfind("http", 0) == 0 &&
      tabs_[i].favicon_origin != onyx::HostOf(url)) {
    tabs_[i].favicon_image = nullptr;
    tabs_[i].favicon_data.clear();
    tabs_[i].favicon_url.clear();
    tabs_[i].favicon_fallback_tried = false;
    tabs_[i].favicon_origin = onyx::HostOf(url);
    char name_buf[128];
    int nn = onyx_favicon_cache_name(url.c_str(), name_buf, sizeof(name_buf));
    if (nn > 0 && !DataDir().empty()) {
      std::string cache_path =
          DataDir() + "/favicons/" + std::string(name_buf, nn);
      std::error_code cec;
      auto cache_size = std::filesystem::file_size(cache_path, cec);
      // CLOSE-08: عمر 7 أيام في مسار التنقل أيضًا لا
      // مسار تغير رابط الأيقونة وحده.
      struct stat cache_st {};
      bool cache_fresh =
          !cec && stat(cache_path.c_str(), &cache_st) == 0 &&
          onyx_favicon_cache_fresh(
              static_cast<long long>(cache_st.st_mtime),
              static_cast<long long>(std::time(nullptr))) == 1;
      std::ifstream in(cache_path, std::ios::binary);
      if (cache_fresh && in && cache_size <= (256u << 10)) {
        std::string bytes((std::istreambuf_iterator<char>(in)),
                          std::istreambuf_iterator<char>());
        if (auto image = MakeFaviconImage(bytes)) {
          tabs_[i].favicon_image = image;
          tabs_[i].favicon_data = FaviconDataUri(bytes);
          Log("FAVICON_CACHE_HIT", onyx::HostOf(url));
          RequestCoalescedUi(true, false, false);  // H4
        }
      }
    }
  }
  RequestCoalescedUi(false, true, true);  // H4
}
void ShellWindow::TitleChanged(int browser_id, const std::string& title) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || title.empty()) return;
  // S7-01: صفحة مشغل Playlist الداخلية تبلغ بإحداثيات زر
  // التشغيل بعد ضغط المستخدم «تشغيل»؛ نقرة موثوقة داخل
  // المشغل فقط تتجاوز حجب autoplay بصوت، بلا فتحه للويب.
  if (title.rfind("ONYX_PLAYER_CLICK ", 0) == 0 &&
      tabs_[i].url == "onyx://playlist" && tabs_[i].view &&
      tabs_[i].view->GetBrowser()) {
    int x = 0, y = 0;
    double now = NowS();
    if (std::sscanf(title.c_str(), "ONYX_PLAYER_CLICK %d %d", &x, &y) == 2 &&
        x > 0 && y > 0 && tabs_[i].player_clicks < 4 &&
        now - tabs_[i].last_player_click_s >= 2.5) {
      tabs_[i].player_clicks++;
      tabs_[i].last_player_click_s = now;
      CefMouseEvent event;
      event.x = x;
      event.y = y;
      event.modifiers = 0;
      auto host = tabs_[i].view->GetBrowser()->GetHost();
      host->SendMouseClickEvent(event, MBT_LEFT, false, 1);
      host->SendMouseClickEvent(event, MBT_LEFT, true, 1);
      Log("PLAYLIST_PLAYER_CLICK",
          std::to_string(x) + "," + std::to_string(y));
    }
    return;
  }
  bool title_changed = tabs_[i].title != title;
  if (tabs_[i].url.rfind("onyx://", 0) != 0) tabs_[i].title = title;
  if (!title_changed) return;  // H4: لا إعادة بناء لعنوان نفسه
  // TABSTATE: عنوان الإدخال الحالي في المرآة يتبع الصفحة.
  if (tabs_[i].url.rfind("http", 0) == 0) CaptureNavState(tabs_[i]);
  RequestCoalescedUi(true, false, true);  // H4
}

void ShellWindow::NoteTabState(int browser_id, bool audible,
                               bool unsaved_form, double scroll_x,
                               double scroll_y, const std::string& href,
                               double measured_wall_ms,
                               unsigned long long nonce) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = tabs_[i];
  // SUSP-01: أعلام صوت/نموذج ووقت القياس لا تُقبل إلا
  // من صفحة التبويب الحالية نفسها بعد اكتمال تحميلها.
  // قياس صفحة سابقة أو قبل التحميل كان يُقبل فيعلَّق
  // نموذج/صوت الصفحة الحالية بلا حماية (مراجعة SUSP-01).
  bool current_page =
      !href.empty() && href == tab.url && !tab.is_loading;
  // TEAM11: عمر القياس من ساعة العارض الحائطية (نفس
  // الجهاز) لا من وصول الرد؛ رد تأخر في IPC تحت الحمل
  // يُؤرَّخ بلحظة قياسه فيفشل حد الطزاجة بدل أن يمر
  // كأنه الآن. بلا ختم/ختم فاسد/أقدم من 60ث: لا قبول
  // أعلام (فشل مغلق)، والتمرير وحده يمر أدناه.
  double wall_now_ms =
      std::chrono::duration<double, std::milli>(
          std::chrono::system_clock::now().time_since_epoch())
          .count();
  double measured_age_s = (wall_now_ms - measured_wall_ms) / 1000.0;
  bool stamp_ok = measured_wall_ms > 0 && measured_age_s >= -1 &&
                  measured_age_s <= 60;
  if (current_page && stamp_ok &&
      (nonce == 0 || nonce == tab.state_nonce)) {
    bool changed = tab.audible != audible;
    tab.audible = audible;
    tab.has_unsaved_form = unsaved_form;
    tab.state_measured_s =
        NowS() - (measured_age_s > 0 ? measured_age_s : 0);
    tab.measured_href = href;
    tab.state_requests = 0;  // رد فعلي يصفّر تتبع H2
    tab.first_state_request_s = -1e9;
    if (changed) RequestCoalescedUi(true, false, false);  // H4
  }
  // TABSTATE: تمرير مقاس يُحفظ في إدخال صفحته نفسها
  // (href يطابق إدخالًا في مرآة التبويب)؛ رد متأخر بعد
  // تنقّل يصل لإدخال الصفحة المغادَرة لا الحالية.
  // href لا يُسجَّل أبدًا، وبلا مطابقة يُسقط القياس.
  if (href.empty()) return;
  // قياس قبل تطبيق تمرير معلّق الاستعادة لنفس الصفحة
  // يقرأ صفر ما قبل الاستعادة؛ قبوله يصفّر الإدخال
  // المحفوظ فيضيع تقدم/رجوع لاحق. يُسقط تمريره فقط،
  // وأعلامه أعلاه مقبولة لصفحته الحالية.
  if (tab.has_pending_scroll && href == tab.pending_scroll_url) return;
  double sx = ClampScroll(scroll_x), sy = ClampScroll(scroll_y);
  int entry_at = -1;
  if (tab.nav.index >= 0 &&
      tab.nav.index < static_cast<int>(tab.nav.entries.size()) &&
      tab.nav.entries[tab.nav.index].url == StripUserinfo(href)) {
    entry_at = tab.nav.index;
  } else {
    // TABR-06: رابط مكرر في السجل يُسند لأقرب إدخال
    // للحالي لا آخر مطابق في الذيل.
    int best_dist = 1 << 30;
    for (int k = 0; k < static_cast<int>(tab.nav.entries.size()); ++k) {
      if (tab.nav.entries[k].url != StripUserinfo(href)) continue;
      int dist = std::abs(k - tab.nav.index);
      if (dist < best_dist) { best_dist = dist; entry_at = k; }
    }
  }
  if (entry_at < 0 && href != tab.url) return;
  bool scroll_changed = false;
  if (href == tab.url && !tab.is_loading) {
    scroll_changed =
        std::abs(sx - tab.scroll_x) > 1 || std::abs(sy - tab.scroll_y) > 1;
    tab.scroll_x = sx;
    tab.scroll_y = sy;
  }
  if (entry_at >= 0) {
    scroll_changed = scroll_changed ||
                     std::abs(sx - tab.nav.entries[entry_at].scroll_x) > 1 ||
                     std::abs(sy - tab.nav.entries[entry_at].scroll_y) > 1;
    tab.nav.entries[entry_at].scroll_x = sx;
    tab.nav.entries[entry_at].scroll_y = sy;
  }
  if (scroll_changed)
    Log("TABSTATE_SCROLL_MEASURED",
        "tab=" + std::to_string(i) +
            " entry=" + std::to_string(entry_at) +
            " y=" + std::to_string(static_cast<long long>(sy)));
  // حفظ جلسة مخنوق: تمرير وحده لا يكتب الملف كل قياس؛
  // التعليق/الإغلاق يحفظان النهائي دائمًا.
  if (scroll_changed && !private_window_ &&
      NowS() - last_scroll_save_s_ > 10) {
    last_scroll_save_s_ = NowS();
    RequestCoalescedUi(false, false, true);  // H4
  }
}

// favicon حقيقي: اختيار Rust، جلب بسياق النافذة، تطبيع
// Rust (PNG/JPEG/ICO-PNG/data)، تخزين في مجلد بيانات
// النافذة فقط (خاصة لا تلمس بروفايل العادية)، وعرض في
// حبة التبويب. فشل أي خطوة يبقي بلاطة الحرف بصراحة.
void ShellWindow::FaviconUrlsChanged(int browser_id,
                                     const std::vector<std::string>& urls) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || tabs_[i].url.rfind("http", 0) != 0) return;
  std::string joined;
  for (auto& u : urls) joined += u + "\n";
  char buf[8192];
  int n = onyx_favicon_choose(joined.c_str(), tabs_[i].url.c_str(), buf,
                              sizeof(buf));
  if (n <= 0) return;
  std::string chosen(buf, n);
  if (chosen == tabs_[i].favicon_url && tabs_[i].favicon_image) return;
  tabs_[i].favicon_url = chosen;
  // مخزن حديث لنفس رابط الأيقونة: لا جلب شبكي مكرر.
  if (tabs_[i].favicon_image && chosen.rfind("data:", 0) != 0 &&
      !DataDir().empty()) {
    char name_buf[128];
    int nn = onyx_favicon_cache_name(tabs_[i].url.c_str(), name_buf,
                                     sizeof(name_buf));
    if (nn > 0) {
      std::string side_path = DataDir() + "/favicons/" +
                              std::string(name_buf, nn) + ".url";
      std::ifstream side(side_path);
      std::string stored;
      std::string expected = chosen;
      if (expected.rfind("data:", 0) == 0) {
        unsigned long long h = 1469598103934665603ull;
        for (char c : expected) {
          h ^= static_cast<unsigned char>(c);
          h *= 1099511628211ull;
        }
        expected = "data-hash:" + std::to_string(h) + ":" +
                   std::to_string(expected.size());
      }
      // HARD-05: كاش أقدم من 7 أيام يُعاد جلبه لا يُستعمل أبدًا.
      struct stat side_st {};
      bool fresh =
          stat(side_path.c_str(), &side_st) == 0 &&
          onyx_favicon_cache_fresh(
              static_cast<long long>(side_st.st_mtime),
              static_cast<long long>(std::time(nullptr))) == 1;
      if (fresh && side && std::getline(side, stored) &&
          stored == expected) {
        Log("FAVICON_CACHE_USED", onyx::HostOf(tabs_[i].url));
        return;
      }
    }
  }
  if (chosen.rfind("data:", 0) == 0) {
    std::vector<unsigned char> out(256 << 10);
    int m = onyx_favicon_normalize(chosen.c_str(), nullptr, 0, out.data(),
                                   static_cast<int>(out.size()));
    if (m > 0) {
      std::string bytes(reinterpret_cast<char*>(out.data()), m);
      FaviconFetched(browser_id, tabs_[i].url, 200, bytes, false);
    } else {
      Log("FAVICON_REJECTED", "data-format");
      FetchFaviconFallback(static_cast<size_t>(i), tabs_[i].url);
    }
    return;
  }
  auto request = CefRequest::Create();
  request->SetURL(chosen);
  request->SetMethod("GET");
  auto client = new FaviconFetchClient(CefRefPtr<ShellWindow>(this),
                                       browser_id, tabs_[i].url);
  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    if (favicon_fetches_.size() > 32)
      favicon_fetches_.erase(favicon_fetches_.begin(),
                             favicon_fetches_.begin() + 16);
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FETCH", onyx::HostOf(tabs_[i].url));
  }
}

void ShellWindow::FetchFaviconFallback(size_t index,
                                       const std::string& page_url) {
  // أيقونة معلنة غير قابلة للفك: محاولة واحدة لأصل
  // الموقع /favicon.ico قبل بلاطة الحرف.
  if (index >= tabs_.size() || tabs_[index].favicon_fallback_tried) return;
  size_t scheme_end = page_url.find("://");
  if (scheme_end == std::string::npos) return;
  size_t path = page_url.find('/', scheme_end + 3);
  std::string origin = path == std::string::npos
                           ? page_url
                           : page_url.substr(0, path);
  std::string fallback = origin + "/favicon.ico";
  if (tabs_[index].favicon_url == fallback) return;
  tabs_[index].favicon_fallback_tried = true;
  tabs_[index].favicon_url = fallback;
  auto request = CefRequest::Create();
  request->SetURL(fallback);
  request->SetMethod("GET");
  auto client = new FaviconFetchClient(CefRefPtr<ShellWindow>(this),
                                       tabs_[index].browser_id, page_url);
  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FALLBACK_FETCH", onyx::HostOf(page_url));
  }
}

void ShellWindow::FaviconFetched(int browser_id, const std::string& page_url,
                                 int status, const std::string& bytes,
                                 bool truncated) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || truncated || status < 200 || status >= 300) {
    if (i >= 0) {
      Log("FAVICON_REJECTED", "status=" + std::to_string(status));
      FetchFaviconFallback(static_cast<size_t>(i), page_url);
    }
    return;
  }
  // الصفحة قد تكون تنقلت لأصل آخر أثناء الجلب: لا أيقونة
  // موقع على تبويب موقع آخر.
  if (onyx::HostOf(tabs_[i].url) != onyx::HostOf(page_url)) return;
  std::vector<unsigned char> out(256 << 10);
  int m = onyx_favicon_normalize(
      "", reinterpret_cast<const unsigned char*>(bytes.data()),
      static_cast<int>(bytes.size()), out.data(),
      static_cast<int>(out.size()));
  if (m <= 0) {
    Log("FAVICON_REJECTED", "format");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }
  std::string normalized(reinterpret_cast<char*>(out.data()), m);
  auto image = MakeFaviconImage(normalized);
  if (!image) {
    Log("FAVICON_REJECTED", "decode");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }
  tabs_[i].favicon_image = image;
  tabs_[i].favicon_data = FaviconDataUri(normalized);
  tabs_[i].favicon_origin = onyx::HostOf(page_url);
  // تخزين داخل مجلد بيانات النافذة (0700/0600، tmp+rename).
  char name_buf[128];
  int nn = onyx_favicon_cache_name(page_url.c_str(), name_buf, sizeof(name_buf));
  if (nn > 0 && !DataDir().empty()) {
    std::string dir = DataDir() + "/favicons";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::filesystem::permissions(dir, std::filesystem::perms::owner_all,
                                 std::filesystem::perm_options::replace, ec);
    std::string path = dir + "/" + std::string(name_buf, nn);
    static int tmp_counter = 0;
    std::string tmp = path + ".tmp." +
                      std::to_string(static_cast<long long>(getpid())) +
                      "." + std::to_string(++tmp_counter);
    {
      int fd = open(tmp.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
      if (fd >= 0) {
        long long written = write(fd, normalized.data(), normalized.size());
        close(fd);
        if (written == static_cast<long long>(normalized.size())) {
          std::filesystem::rename(tmp, path, ec);
          if (i >= 0 && !tabs_[i].favicon_url.empty()) {
            // HARD-05: جانبي 0600 وبلا data URL كامل:
            // بصمة FNV قصيرة تكفي مطابقة الكاش.
            std::string stored = tabs_[i].favicon_url;
            if (stored.rfind("data:", 0) == 0) {
              unsigned long long h = 1469598103934665603ull;
              for (char c : stored) {
                h ^= static_cast<unsigned char>(c);
                h *= 1099511628211ull;
              }
              stored = "data-hash:" + std::to_string(h) + ":" +
                       std::to_string(stored.size());
            }
            WriteFile0600Atomic(path + ".url", stored + "\n");
          }
        }
      }
    }
  }
  Log("FAVICON_SET", onyx::HostOf(page_url) + " bytes=" + std::to_string(m));
  RequestCoalescedUi(true, false, false);  // H4
}

bool ShellWindow::HandleInternalUrl(int browser_id,
                                    const std::string& url,
                                    const std::string& post_body,
                                    int post_state) {
  if (closing_) return true;  // H1: لا فعل داخلي بعد الإغلاق
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return true;
  auto params = onyx::QueryParams(url);
  std::string base = url.substr(0, url.find('?'));
  std::string page = base.rfind("onyx://", 0) == 0 ? base.substr(7) : "";
  // TEAM16: بوابة تنقّل صفحة الحساب (مرآة throttle
  // الأصل): رابط من صفحة ليس تنقّلًا علويًا تلقائيًا،
  // فالميزة المفتوحة تلغيه برابط غير صالح؛ الميزة
  // المطفأة لا بوابة فتُعرض صفحة البوابة نفسها.
  if (post_state == 0 && page == "account" && !params.count("action")) {
    auto kv = CefServiceEvent(
        "account-decide",
        DataDir() + "\t" + (private_window_ ? "1" : "0") + "\t0\tpage");
    if (kv["action"] == "blocked" &&
        kv["reason"] == "cancel-invalid-url") {
      Log("ACCOUNT_PAGE_CANCELLED", "reason=cancel-invalid-url");
      return true;
    }
  }
  if (post_state != 0) {
    // C6-FIX-HOST (REVSEC-04): إعادة فحص الأصل عند
    // التنفيذ؛ تبويب تنقّل بعيدًا عن الداخلية بين طلب
    // POST ومهمة UI لا يُنفذ فعله ولا يُختطف بتحميل.
    if (!InternalNavigationAllowed(browser_id)) {
      Log("INTERNAL_POST_BLOCKED_ORIGIN", base);
      return true;
    }
    // C6-INT-HOST: الجسم وحده مصدر الفعل؛ query الرابط
    // تُهمل تمامًا فلا تخلط سرًا ولا تتجاوز الجسم. لا
    // StartStage7Fetch هنا أبدًا: عقد C6-FIX-S67 يمنع
    // fetch_spec بجسم/query فعل سر.
    if (post_state == 1 &&
        (IsStage45Page(page) || IsStage6Page(page) || IsStage7Page(page))) {
      if (page == "downloads" || page == "clear-data" ||
          page == "permissions") {
        // صفحات بلا أسرار: آثار المضيف الجانبية كما في
        // مسار GET حرفيًا (تنزيل/مسح/مزامنة أذونات).
        auto bparams =
            onyx::QueryParams("onyx://" + page + "?" + post_body);
        if (page == "downloads") DownloadControl(bparams);
        InternalActionBody(page, post_body, DataDir(),
                          private_window_);
        if (page == "clear-data") {
          ClearHostData(bparams, RequestContext());
          if (!private_window_ && bparams.count("history") &&
              bparams["range"] == "all" && bparams.count("confirm") &&
              bparams["confirm"] == "1")
            ClearHistoryMemory();
        }
        if (page == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
        for (auto& kv : bparams) WipeString(&kv.second);
      } else {
        // كلمات مرور/محفظة وغيرها: لا تحليل جسم في
        // المضيف أصلًا، تمرير مباشر لقناة Rust.
        InternalActionBody(page, post_body, DataDir(),
                          private_window_);
      }
      // LINK-05: استيراد/فعل تاريخ عبر الجسم قد كتب
      // history.txt في Rust؛ القصّ هنا قبل أي عرض.
      if (page == "import" || page == "history")
        PruneHistoryRetention("post-action");
    } else if (post_state == 1) {
      // POST لصفحة بلا قناة جسم (إعدادات/مضيف/جديدة):
      // رفض مغلق معلن، لا تنفيذ query ولا ابتلاع صامت.
      Log("INTERNAL_POST_REJECTED_PAGE", base);
    }
    LoadIntoTab(tabs_[i], base);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
    return true;
  }
  if (IsInternalPage(page) && params.count("action")) {
    std::string query = url.find('?') == std::string::npos
                            ? ""
                            : url.substr(url.find('?') + 1);
    if (page == "reliability" && params["action"] == "suspend-inactive") {
      SuspendInactive(true);
      LoadIntoTab(tabs_[i], base);
      return true;
    }
    if (page == "reliability" && params["action"] == "print-pdf") {
      PrintActive(true);
      return true;
    }
    if (page == "downloads") DownloadControl(params);
    std::string aq = private_window_ ? query + "&private=1" : query;
    Stage45Action(page, aq, DataDir());
    // LINK-05: استيراد/حذف مدى تاريخ كتب الملف في Rust.
    if (page == "import" || page == "history")
      PruneHistoryRetention("action");
    if (IsStage7Page(page)) StartStage7Fetch(page, aq, browser_id);
    if (page == "clear-data") {
      ClearHostData(params, RequestContext());
      // S6-02: مسح سجل الذاكرة بنفس بوابة التأكيد؛ بلا
      // confirm=1 لا أثر جانبي ولو في الذاكرة وحدها.
      if (!private_window_ && params.count("history") &&
          params["range"] == "all" && params.count("confirm") &&
          params["confirm"] == "1")
        ClearHistoryMemory();
    }
    if (page == "permissions")
      SyncPermissionContentSettings(RequestContext(), DataDir());
    LoadIntoTab(tabs_[i], base);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
    return true;
  }
  if (private_window_ &&
      (params.count("set") || params.count("add-shortcut") ||
       params.count("remove-shortcut") ||
       (page == "newtab" && params.count("action")) ||
       (params.count("action") &&
        (params["action"] == "bg-next" || params["action"] == "toggle-stats" ||
         params["action"] == "clear-history")))) {
    Log("PRIVATE_SETTING_BLOCKED", base);
    LoadIntoTab(tabs_[i], base);
    return true;
  }
  bool changed = false;
  auto it = params.find("set");
  if (it != params.end()) {
    size_t colon = it->second.find(':');
    ApplySetting(it->second.substr(0, colon),
                 colon == std::string::npos ? ""
                                            : it->second.substr(colon + 1));
    changed = true;
  }
  if (page == "newtab" && params.count("action")) {
    changed = HandleNewTabAction(params) || changed;
  }
  if (params.count("add-shortcut")) {
    std::string title = params["title"], surl = params["url"];
    bool dup = false;
    for (auto& sc : g_profile.shortcuts) dup = dup || sc.second == surl;
    if (!title.empty() &&
        (surl.rfind("https://", 0) == 0 || surl.rfind("http://", 0) == 0) &&
        !dup)
      g_profile.shortcuts.push_back({title, surl});
    changed = true;
  }
  if (params.count("action") && params["action"] == "clear-history") {
    ClearHistoryMemory();
    SaveHistory();
    changed = true;
  }
  if (params.count("remove-shortcut")) {
    std::string surl = params["remove-shortcut"];
    g_profile.shortcuts.erase(
        std::remove_if(g_profile.shortcuts.begin(), g_profile.shortcuts.end(),
                       [&](const auto& sc) { return sc.second == surl; }),
        g_profile.shortcuts.end());
    changed = true;
  }
  if (changed && !private_window_) SaveProfileNow();
  // بلا فعل: query عرض (q/show) تمر كاملة (S45-04).
  LoadIntoTab(tabs_[i], changed ? base : url);
  ActivateTab(static_cast<size_t>(i));
  RefreshChrome();
  return true;
}

bool ShellWindow::DownloadControl(
    const std::map<std::string, std::string>& params) {
  auto act_it = params.find("action");
  if (act_it == params.end()) return false;
  const std::string& action = act_it->second;
  if (action != "pause" && action != "resume" && action != "cancel" &&
      action != "confirm-dangerous" && action != "open" &&
      action != "reveal")
    return false;
  // S6-02: إلغاء/تأكيد خطر بلا confirm=1 لا ينفذ في المضيف.
  if ((action == "cancel" || action == "confirm-dangerous") &&
      (!params.count("confirm") || params.at("confirm") != "1")) {
    Log("DOWNLOAD_CONTROL_REJECTED_NO_CONFIRM", action);
    return true;
  }
  uint32_t id = 0;
  if (auto it = params.find("id"); it != params.end())
    id = static_cast<uint32_t>(std::strtoul(it->second.c_str(), nullptr, 10));
  // بلا id: صف idx في downloads.txt يعطي معرّفه.
  std::string record_url, record_name;
  int64_t record_received = 0, record_total = -1;
  {
    std::ifstream in(DataDir() + "/downloads.txt");
    std::string line;
    std::vector<std::vector<std::string>> rows;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      std::vector<std::string> f;
      size_t start = 0;
      while (true) {
        size_t tab = line.find('\t', start);
        if (tab == std::string::npos) { f.push_back(line.substr(start)); break; }
        f.push_back(line.substr(start, tab - start));
        start = tab + 1;
      }
      rows.push_back(f);
    }
    size_t idx = static_cast<size_t>(-1);
    if (auto it = params.find("idx"); it != params.end())
      idx = static_cast<size_t>(std::strtoul(it->second.c_str(), nullptr, 10));
    const std::vector<std::string>* row = nullptr;
    if (id != 0) {
      for (auto& r : rows)
        if (r.size() >= 7 && r[0] == std::to_string(id)) row = &r;
    } else if (idx < rows.size()) {
      row = &rows[idx];
      if (row->size() >= 7)
        id = static_cast<uint32_t>(std::strtoul((*row)[0].c_str(), nullptr, 10));
    }
    if (row && row->size() >= 7) {
      record_url = (*row)[2];
      record_name = (*row)[3];
      record_received = std::strtoll((*row)[4].c_str(), nullptr, 10);
      record_total = std::strtoll((*row)[5].c_str(), nullptr, 10);
    }
  }
  if (id == 0 && g_pending_downloads.size() == 1)
    id = g_pending_downloads.begin()->first;
  if (action == "confirm-dangerous") {
    auto it = g_pending_downloads.find(id);
    if (it != g_pending_downloads.end() && it->second.dir != DataDir()) {
      Log("DOWNLOAD_CONTROL_WRONG_PROFILE", std::to_string(id));
      return true;
    }
    if (it == g_pending_downloads.end()) {
      Log("DOWNLOAD_CONFIRM_NO_PENDING", std::to_string(id));
      return true;
    }
    PendingDownload pending = it->second;
    g_pending_downloads.erase(it);
    UpsertDownloadRecord(DataDir(), id, record_url, record_name, 0, -1,
                         "in_progress");
    Log("DOWNLOAD_DANGEROUS_CONFIRMED", record_name);
    pending.callback->Continue(pending.path, false);
    return true;
  }
  auto cb_it = g_download_callbacks.find(id);
  if (cb_it != g_download_callbacks.end() &&
      cb_it->second.second == DataDir()) {
    if (action == "pause") cb_it->second.first->Pause();
    else if (action == "resume") cb_it->second.first->Resume();
    else if (action == "cancel") cb_it->second.first->Cancel();
    else if (action == "open" || action == "reveal") {
      DownloadOpenReveal(id, record_name, action == "reveal");
      return true;
    }
    Log("DOWNLOAD_CONTROL", action + " id=" + std::to_string(id));
    return true;
  }
  // لا callback حي: إلغاء معلّق خطر، أو استئناف بإعادة تنزيل.
  if (action == "cancel") {
    auto pit = g_pending_downloads.find(id);
    if (pit != g_pending_downloads.end() && pit->second.dir == DataDir()) {
      g_pending_downloads.erase(pit);
      // SOAK-01: تحرير حجز اسم المعلّق الملغي.
      onyx_release_download_name(DownloadDir().c_str(),
                                 record_name.c_str());
      ForgetDownloadMapping(DataDir(), id);
      UpsertDownloadRecord(DataDir(), id, record_url, record_name,
                           record_received, record_total, "canceled");
      Log("DOWNLOAD_PENDING_CANCELED", std::to_string(id));
      return true;
    }
    UpsertDownloadRecord(DataDir(), id, record_url, record_name,
                         record_received, record_total, "canceled");
    Log("DOWNLOAD_CONTROL", action + " id=" + std::to_string(id));
    return true;
  }
  if (action == "open" || action == "reveal") {
    DownloadOpenReveal(id, record_name, action == "reveal");
    return true;
  }
  if (action == "resume" && !record_url.empty()) {
    // استئناف نطاق بايت حقيقي عند وجود جزئي على القرص،
    // وإلا إعادة تنزيل كاملة بالصف نفسه (S6-08).
    std::string partial = DownloadDir() + "/" + record_name;
    std::error_code ec;
    auto size = std::filesystem::file_size(partial, ec);
    if (!ec && size > 0 && record_name.find('/') == std::string::npos &&
        record_name.find("..") == std::string::npos) {
      StartRangeResume(id, record_url, record_name,
                       static_cast<int64_t>(size));
      return true;
    }
    if (!ActiveBrowser()) return true;
    UpsertDownloadRecord(DataDir(), id, record_url, record_name,
                         record_received, record_total, "interrupted");
    g_resume_reuse.push_back(
        {DataDir(), record_url, id,
         static_cast<long long>(std::time(nullptr))});
    Log("DOWNLOAD_RESUME_RESTART", SafeUrlForLog(record_url));
    ActiveBrowser()->GetHost()->StartDownload(record_url);
    return true;
  }
  Log("DOWNLOAD_CONTROL_NO_LIVE", action + " id=" + std::to_string(id));
  return true;
}

void ShellWindow::DownloadOpenReveal(uint32_t id, const std::string& name,
                                     bool reveal) {
  // اسم أساسي فقط وملف داخل مجلد تنزيلات النافذة فعلًا.
  if (name.empty() || name.find('/') != std::string::npos ||
      name.find("\\") != std::string::npos || name == "." || name == "..") {
    Log("DOWNLOAD_OPEN_REJECTED", name);
    return;
  }
  std::error_code ec;
  auto dir = std::filesystem::weakly_canonical(DownloadDir(), ec);
  auto path = std::filesystem::weakly_canonical(dir / name, ec);
  if (ec || path.parent_path() != dir ||
      !std::filesystem::is_regular_file(path, ec)) {
    Log("DOWNLOAD_OPEN_REJECTED", name);
    return;
  }
  std::string target = reveal ? dir.string() : path.string();
#ifdef _WIN32
  ShellExecuteA(nullptr, "open", target.c_str(), nullptr, nullptr,
                SW_SHOWNORMAL);
#else
  pid_t pid = fork();
  if (pid == 0) {
    execlp("xdg-open", "xdg-open", target.c_str(),
           static_cast<char*>(nullptr));
    _exit(127);
  }
#endif
  Log(reveal ? "DOWNLOAD_REVEAL" : "DOWNLOAD_OPEN",
      "id=" + std::to_string(id) + " " + target);
}

namespace {
// استئناف تنزيل بنطاق بايت عبر CefURLRequest على سياق
// النافذة (كوكيزها هي): 206 يلحق، 200 يعيد من الصفر
// بصدق، غيرهما متوقف بسبب مسجل.
class RangeResumeClient : public CefURLRequestClient {
 public:
  RangeResumeClient(std::string data_dir, uint32_t id, std::string url,
                    std::string path, std::string name, int64_t have)
      : data_dir_(std::move(data_dir)), id_(id), url_(std::move(url)),
        path_(std::move(path)), name_(std::move(name)), have_(have) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    if (!opened_) Finish(false, "no-response");
    else if (status_ == 206 || status_ == 200) {
      out_.flush();
      out_.close();
      int64_t total = total_ > 0 ? total_ : have_ + received_;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                           total, "complete");
      Log("DOWNLOAD_RANGE_COMPLETE",
          "id=" + std::to_string(id_) + " status=" +
              std::to_string(status_) + " bytes=" +
              std::to_string(have_ + received_));
    } else {
      Finish(false, "http-" + std::to_string(status_));
    }
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadData(CefRefPtr<CefURLRequest> request, const void* data,
                      size_t data_length) override {
    if (!opened_) {
      auto response = request->GetResponse();
      status_ = response ? response->GetStatus() : 0;
      if (status_ == 206) {
        // Content-Range: bytes <start>-<end>/<total>
        std::string range =
            response->GetHeaderByName("Content-Range").ToString();
        long long start = -1, total = -1;
        if (std::sscanf(range.c_str(), "bytes %lld-%*lld/%lld", &start,
                        &total) >= 1) {
          if (start != have_) {
            Finish(false, "range-start-mismatch");
            request->Cancel();
            return;
          }
          total_ = total;
        }
        out_.open(path_, std::ios::binary | std::ios::app);
      } else if (status_ == 200) {
        // الخادم تجاهل النطاق: إعادة كتابة كاملة لا إلحاق
        // مفسد، والسجل يبدأ من الصفر.
        have_ = 0;
        out_.open(path_, std::ios::binary | std::ios::trunc);
        Log("DOWNLOAD_RANGE_IGNORED_200", "id=" + std::to_string(id_));
      } else {
        Finish(false, "http-" + std::to_string(status_));
        request->Cancel();
        return;
      }
      if (!out_) {
        Finish(false, "open-failed");
        request->Cancel();
        return;
      }
      opened_ = true;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_, total_,
                           "in_progress");
    }
    out_.write(static_cast<const char*>(data),
               static_cast<std::streamsize>(data_length));
    received_ += static_cast<int64_t>(data_length);
    if (received_ - last_written_ >= 65536) {
      last_written_ = received_;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                           total_, "in_progress");
    }
  }
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;
  }

 private:
  void Finish(bool, const std::string& reason) {
    if (out_.is_open()) out_.close();
    UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                         total_, "interrupted");
    Log("DOWNLOAD_RANGE_FAILED",
        "id=" + std::to_string(id_) + " " + reason);
  }
  std::string data_dir_, url_, path_, name_;
  uint32_t id_;
  int64_t have_, received_ = 0, total_ = -1, last_written_ = 0;
  int status_ = 0;
  bool opened_ = false;
  std::ofstream out_;
  IMPLEMENT_REFCOUNTING(RangeResumeClient);
};
}  // namespace

void ShellWindow::StartRangeResume(uint32_t id, const std::string& url,
                                   const std::string& name, int64_t have) {
  // جزئي موجود على القرص يعني التنزيل الأصلي اجتاز
  // بوابة الخطر بتأكيد المستخدم؛ لا بوابة ثانية هنا.
  auto request = CefRequest::Create();
  request->SetURL(url);
  request->SetMethod("GET");
  CefRequest::HeaderMap headers;
  headers.insert(std::make_pair(
      CefString("Range"),
      CefString("bytes=" + std::to_string(have) + "-")));
  request->SetHeaderMap(headers);
  auto client = new RangeResumeClient(DataDir(), id, url,
                                      DownloadDir() + "/" + name, name,
                                      have);
  CefURLRequest::Create(request, client, RequestContext());
  Log("DOWNLOAD_RANGE_START", "id=" + std::to_string(id) + " from=" +
                                  std::to_string(have) + " " +
                                  SafeUrlForLog(url));
}

void ShellWindow::HandleShieldsAction(int action) {
  if (closing_) return;  // H1
  // خاصة: تغييرات Shields في ذاكرة النافذة فقط (S6-04).
  Tab* tab = ActiveTab();
  if (!tab) return;
  std::string host = onyx::HostOf(tab->url);
  if (host.empty()) return;
  onyx::SiteShields site = SiteShieldsFor(host);
  // أكواد اللوحة: 1/5/7 تبديلات، 6 إعادة ضبط،
  // 20+v إعلانات، 30+v كوكيز، 40+v HTTPS (قيم مختارة
  // من قائمة لا تدوير).
  if (action >= 20 && action < 23) {
    site.ads = action - 20;
    site.cosmetic = onyx::CosmeticForAdsMode(site.ads);
  }
  else if (action >= 30 && action < 33) site.cookies = action - 30;
  else if (action >= 40 && action < 43) site.https = action - 40;
  else switch (action) {
    case 1: site.enabled = !site.enabled; break;
    case 5:  // تجميل ثلاثي: Allow <-> مشتق من مستوى الإعلانات
      site.cosmetic = site.cosmetic == 0
                          ? onyx::CosmeticForAdsMode(site.ads)
                          : 0;
      break;
    case 7: site.scripts_blocked = !site.scripts_blocked; break;
    case 6:
      if (private_window_) {
        private_sites_.erase(host);
        // TEAM8-TF04: إعادة الضبط تسري على حقن العارض
        // أيضًا عبر ملف بروفايل الخاصة نفسه.
        onyx::Profile priv = onyx::LoadProfile(private_dir_);
        priv.sites.erase(host);
        onyx::SaveProfile(private_dir_, priv);
      }
      else { g_profile.sites.erase(host); SaveProfileNow(); }
      SyncScriptsContentSetting(RequestContext(), host, false);
      Log("SHIELDS_SITE_RESET", host);
      if (auto browser = ActiveBrowser()) browser->Reload();
      if (shields_popup_) { shields_popup_->Close(); shields_popup_ = nullptr; }
      ShowShieldsPanel();
      return;
    default: return;
  }
  if (private_window_) {
    private_sites_[host] = site;
    // TEAM8-TF04: إعداد خاصة يُكتب في بروفايلها المؤقت
    // (يمحى معها) حتى يحكم حقن العارض، لا ذاكرة
    // عملية المتصفح وحدها.
    onyx::Profile priv = onyx::LoadProfile(private_dir_);
    priv.sites[host] = site;
    onyx::SaveProfile(private_dir_, priv);
  }
  else { g_profile.sites[host] = site; SaveProfileNow(); }
  SyncScriptsContentSetting(RequestContext(), host,
                            site.enabled && site.scripts_blocked);
  Log("SHIELDS_SITE_SET", host + " enabled=" + std::to_string(site.enabled) +
                              " ads=" + std::to_string(site.ads) +
                              " cookies=" + std::to_string(site.cookies) +
                              " https=" + std::to_string(site.https) +
                              " scripts=" +
                              std::to_string(site.scripts_blocked));
  if (auto browser = ActiveBrowser()) browser->Reload();
  if (shields_popup_) { shields_popup_->Close(); shields_popup_ = nullptr; }
  ShowShieldsPanel();
}

// --- تنفيذ عميل المحرك ---


// قائمة سياق الصفحة: عناصر Chromium الافتراضية (رجوع/إعادة/
// نسخ/رابط) باقية، ونضيف قسم ONYX كما Brave يضيف قسمه
// (Shields/Speedreader/ترجمة/Playlist/Leo) بلا أصول Brave.
namespace {
enum ContextId {
  kCtxShields = 29000, kCtxReader, kCtxTranslate, kCtxPlaylist,
  kCtxLeo, kCtxBookmark, kCtxSavePdf, kCtxOpenLinkTab,
  kCtxOpenLinkPrivate, kCtxCopyLink, kCtxSaveLink, kCtxOpenImageTab,
  kCtxSaveImage, kCtxCopyImage, kCtxSearchSelection, kCtxViewSource,
  kCtxInspect, kCtxSavePage,
};
}  // namespace

void ShellClient::OnBeforeContextMenu(CefRefPtr<CefBrowser>,
                                      CefRefPtr<CefFrame>,
                                      CefRefPtr<CefContextMenuParams> params,
                                      CefRefPtr<CefMenuModel> model) {
  bool ar = g_profile.Ar();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  // TEAM13: تسميات CEF الافتراضية إنجليزية رغم locale
  // ar-EG؛ تُترجم المعروفة منها بمعرفاتها كما Brave
  // في واجهته العربية، والأوامر نفسها بلا تغيير.
  if (ar) {
    static const std::map<int, const char*> kArLabels = {
        {100, "رجوع"},          {101, "تقدم"},
        {102, "إعادة تحميل"},   {103, "إعادة تحميل بلا ذاكرة مؤقتة"},
        {104, "إيقاف"},         {110, "تراجع"},
        {111, "إعادة"},         {112, "قص"},
        {113, "نسخ"},           {114, "لصق"},
        {115, "لصق بمطابقة النمط"}, {116, "حذف"},
        {117, "تحديد الكل"},    {130, "بحث في الصفحة"},
        {131, "طباعة"},         {132, "عرض مصدر الصفحة"},
        {205, "لا اقتراحات إملائية"},
        {206, "إضافة إلى القاموس"},
    };
    for (size_t i = 0; i < model->GetCount(); ++i) {
      auto it = kArLabels.find(model->GetCommandIdAt(i));
      if (it != kArLabels.end()) model->SetLabelAt(i, it->second);
    }
  }
  model->AddSeparator();
  std::string link = params->GetLinkUrl().ToString();
  if (!link.empty() && link.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenLinkTab,
                   t("فتح الرابط في تبويب جديد", "Open link in new tab"));
    model->AddItem(kCtxOpenLinkPrivate,
                   t("فتح الرابط في نافذة خاصة",
                     "Open link in private window"));
    model->AddItem(kCtxCopyLink, t("نسخ عنوان الرابط", "Copy link address"));
    model->AddItem(kCtxSaveLink, t("حفظ الرابط كملف", "Save link as"));
  }
  std::string source = params->GetSourceUrl().ToString();
  if (params->GetMediaType() == CM_MEDIATYPE_IMAGE &&
      source.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenImageTab,
                   t("فتح الصورة في تبويب جديد", "Open image in new tab"));
    model->AddItem(kCtxSaveImage, t("حفظ الصورة", "Save image as"));
    model->AddItem(kCtxCopyImage,
                   t("نسخ عنوان الصورة", "Copy image address"));
  }
  if (!params->GetSelectionText().ToString().empty())
    model->AddItem(kCtxSearchSelection,
                   t("بحث عن التحديد", "Search for selection"));
  model->AddItem(kCtxShields, t("درع الحماية لهذا الموقع", "Protection shield for this site"));
  model->AddItem(kCtxReader, t("وضع القراءة Speedreader", "Speedreader"));
  model->AddItem(kCtxTranslate, t("ترجمة هذه الصفحة", "Translate this page"));
  model->AddItem(kCtxPlaylist,
                 t("إضافة وسائط الصفحة إلى Playlist",
                   "Add page media to Playlist"));
  model->AddItem(kCtxLeo, t("مساعد ONYX: استعمال هذه الصفحة سياقًا",
                            "ONYX assistant: use this page as context"));
  model->AddSeparator();
  model->AddItem(kCtxBookmark, t("إضافة إشارة لهذه الصفحة",
                                 "Bookmark this page"));
  model->AddItem(kCtxSavePdf, t("حفظ كـPDF", "Save as PDF"));
  model->AddItem(kCtxSavePage, t("حفظ الصفحة HTML", "Save page as HTML"));
  model->AddSeparator();
  model->AddItem(kCtxViewSource, t("مصدر الصفحة", "View page source"));
  model->AddItem(kCtxInspect, t("فحص العنصر", "Inspect"));
}

// TEAM13: قائمة سياق الويب لم تعد قائمة CEF الأصلية
// البيضاء؛ تُعرض overlay داكنة بهوية ONYX عند نقطة
// النقر بنفس النموذج (افتراضي Chromium + قسم ONYX
// من OnBeforeContextMenu) وكل حالاته وفرعياته.
// الاختيار يعود عبر callback فينفذ المحرك الأمر
// الافتراضي أو يصل أمرنا OnContextMenuCommand.
bool ShellClient::RunContextMenu(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
    CefRefPtr<CefContextMenuParams> params, CefRefPtr<CefMenuModel> model,
    CefRefPtr<CefRunContextMenuCallback> callback) {
  if (!shell_ || !model || model->GetCount() == 0) return false;
  shell_->ShowContextMenu(model, browser ? browser->GetIdentifier() : -1,
                          params->GetXCoord(), params->GetYCoord(),
                          callback);
  return true;
}

bool ShellClient::OnContextMenuCommand(CefRefPtr<CefBrowser> browser,
                                       CefRefPtr<CefFrame>,
                                       CefRefPtr<CefContextMenuParams> params,
                                       int command_id, cef_event_flags_t) {
  switch (command_id) {
    case kCtxShields: shell_->ShowShieldsPanel(); return true;
    case kCtxReader: shell_->ExtractActivePage("reader", "reader"); return true;
    case kCtxTranslate:
      shell_->ExtractActivePage("translate-page", "translate");
      return true;
    case kCtxPlaylist:
      shell_->ExtractActivePage("playlist-detect", "playlist");
      return true;
    case kCtxLeo:
      shell_->ExtractActivePage("leo-context", "leo");
      return true;
    case kCtxBookmark: shell_->AddBookmarkForActive(); return true;
    case kCtxSavePdf: shell_->PrintActive(true); return true;
    case kCtxOpenLinkTab: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) shell_->OpenTab(link, false);
      return true;
    }
    case kCtxOpenLinkPrivate: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) {
        auto* priv = new ShellWindow(true, {{link, "", false, false}});
        priv->Create();
        Log("PRIVATE_WINDOW", "opened-link");
      }
      return true;
    }
    case kCtxCopyLink:
      shell_->CopyTextViaPage(params->GetLinkUrl().ToString());
      return true;
    case kCtxSaveLink: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) browser->GetHost()->StartDownload(link);
      return true;
    }
    case kCtxOpenImageTab: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0) shell_->OpenTab(source, false);
      return true;
    }
    case kCtxSaveImage: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0)
        browser->GetHost()->StartDownload(source);
      return true;
    }
    case kCtxCopyImage:
      shell_->CopyTextViaPage(params->GetSourceUrl().ToString());
      return true;
    case kCtxSearchSelection:
      shell_->SearchSelection(params->GetSelectionText().ToString());
      return true;
    case kCtxSavePage: shell_->SavePageHtml(); return true;
    case kCtxViewSource: {
      std::string page = params->GetPageUrl().ToString();
      if (page.rfind("http", 0) == 0) shell_->OpenTab("view-source:" + page);
      return true;
    }
    case kCtxInspect: shell_->OpenDevTools(); return true;
    default: return false;
  }
}

bool ShellClient::OnShowPermissionPrompt(
    CefRefPtr<CefBrowser>, uint64_t, const CefString& requesting_origin,
    uint32_t requested_permissions,
    CefRefPtr<CefPermissionPromptCallback> callback) {
  std::string origin = requesting_origin.ToString();
  int decision = onyx_permission_decide(
      shell_->DataDir().c_str(), origin.c_str(),
      static_cast<int>(requested_permissions));
  Log("PERMISSION_REQUEST",
      origin + " bits=" + std::to_string(requested_permissions) +
          " decision=" + std::to_string(decision));
  if (decision == 1) {
    callback->Continue(CEF_PERMISSION_RESULT_ACCEPT);
    return true;
  }
  if (decision == 2) {
    callback->Continue(CEF_PERMISSION_RESULT_DENY);
    return true;
  }
  // اسأل: نافذة سماح/حظر؛ بلا سماح صامت أبدًا.
  shell_->ShowPermissionPrompt(origin, requested_permissions, callback);
  return true;
}

bool ShellClient::OnRequestMediaAccessPermission(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
    const CefString& requesting_origin, uint32_t requested_permissions,
    CefRefPtr<CefMediaAccessCallback> callback) {
  uint32_t bits = 0;
  if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_VIDEO_CAPTURE)
    bits |= (1u << 2);   // camera
  if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_AUDIO_CAPTURE)
    bits |= (1u << 12);  // microphone
  int decision = onyx_permission_decide(shell_->DataDir().c_str(),
                                        requesting_origin.ToString().c_str(),
                                        static_cast<int>(bits));
  Log("MEDIA_PERMISSION_REQUEST",
      requesting_origin.ToString() +
          " decision=" + std::to_string(decision));
  if (decision == 1) {
    callback->Continue(requested_permissions);
  } else {
    // اسأل/حظر: رفض الآن وحفظ القرار من صفحة الأذونات أو
    // prompt الأذونات العامة؛ لا سماح صامت.
    callback->Cancel();
  }
  return true;
}

void ShellClient::OnFindResult(CefRefPtr<CefBrowser> browser, int,
                               int count, const CefRect&,
                               int active_ordinal, bool final_update) {
  if (!browser) return;
  shell_->NoteFindResult(browser->GetIdentifier(), count,
                         active_ordinal, final_update);
}

// TEAM15-HOST: حوار طباعة نظام حقيقي على Linux.
// CEF Alloy لا يعرض حوارًا افتراضيًا (CefPrintHandler
// للعميل على Linux بنص الترويسة): العميل يعرض
// الحوار ويرسل المهمة. هنا GtkPrintUnixDialog
// النظامي نفسه عبر dlopen (سابقة X11 في هذا الملف،
// بلا ربط بناء ولا ترويسات GTK) وإرسال CUPS عبر
// dlopen أو نسخ لملف عند اختيار Print to File
// بوجهة output-uri من الحوار نفسه. غياب GTK/CUPS
// إلغاء مسجل بعيب صريح لا صمت. حدود: حوار Windows
// في مضيف WebView2 لا هنا؛ معاينة/عدد صفحات في
// الورقة من قدرات GTK اليدوية المعلنة أدناه فقط؛
// إعدادات متقدمة خاصة بطابعة (PPD) يمررها CUPS
// بافتراضاته لا من هذا المضيف.
struct SystemPrintChoice {
  std::string printer;
  std::string output_uri;
  int copies = 1;
  bool collate = false;
  bool reverse = false;
  std::string page_ranges;  // صيغة CUPS "1-3,5"
};
static SystemPrintChoice g_system_print_choice;

static void* DlSym(void* lib, const char* name) {
  return lib ? dlsym(lib, name) : nullptr;
}

void ShellClient::OnPrintStart(CefRefPtr<CefBrowser>) {
  Log("PRINT_START", "");
}
void ShellClient::OnPrintSettings(CefRefPtr<CefBrowser>,
                                  CefRefPtr<CefPrintSettings> settings,
                                  bool get_defaults) {
  if (!get_defaults || !settings || !settings->IsValid()) return;
  // افتراضات A4 طولي 300dpi هوامش 10mm كمسار
  // PrintToPDF، يعدّلها حوار النظام عند الاختيار.
  const int dpi = 300;
  auto mm = [dpi](double v) {
    return static_cast<int>(v / 25.4 * dpi);
  };
  settings->SetOrientation(false);
  settings->SetPrinterPrintableArea(
      CefSize(mm(210), mm(297)),
      CefRect(mm(10), mm(10), mm(190), mm(277)), false);
  settings->SetDPI(dpi);
  settings->SetCopies(1);
  settings->SetCollate(false);
  settings->SetColorModel(COLOR_MODEL_COLOR);
  settings->SetDuplexMode(DUPLEX_MODE_SIMPLEX);
}
bool ShellClient::OnPrintDialog(CefRefPtr<CefBrowser> browser,
                                bool has_selection,
                                CefRefPtr<CefPrintDialogCallback> callback) {
  // الحوار في مهمة UI تالية: إرجاع true يعني سيُعرض،
  // والنداء الراجع يُنفذ عند إغلاقه كما عقد CEF.
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<CefBrowser> browser,
                             bool has_selection,
                             CefRefPtr<CefPrintDialogCallback> callback) {
    using GtkInitCheck = int (*)(int*, char***);
    using GtkPrintUnixDialogNew = void* (*)(const char*, void*);
    using GtkDialogRun = int (*)(void*);
    using GtkWidgetDestroy = void (*)(void*);
    using GtkGetSelectedPrinter = void* (*)(void*);
    using GtkPrinterGetName = const char* (*)(void*);
    using GtkGetSettings = void* (*)(void*);
    using GtkGetPageSetup = void* (*)(void*);
    using GtkSetHasSelection = void (*)(void*, int);
    using GtkSetManualCapabilities = void (*)(void*, int);
    using GtkSettingsGetInt = int (*)(void*);
    using GtkSettingsGetBool = int (*)(void*);
    using GtkSettingsGet = const char* (*)(void*, const char*);
    using GtkSettingsGetPageRanges = void* (*)(void*, int*);
    using GtkPageSetupGetDouble = double (*)(void*, int);
    using GFree = void (*)(void*);
    void* gtk = dlopen("libgtk-3.so.0", RTLD_LAZY);
    void* glib = dlopen("libglib-2.0.so.0", RTLD_LAZY);
    auto gtk_init_check =
        reinterpret_cast<GtkInitCheck>(DlSym(gtk, "gtk_init_check"));
    auto dialog_new = reinterpret_cast<GtkPrintUnixDialogNew>(
        DlSym(gtk, "gtk_print_unix_dialog_new"));
    auto dialog_run =
        reinterpret_cast<GtkDialogRun>(DlSym(gtk, "gtk_dialog_run"));
    if (!gtk || !gtk_init_check || !dialog_new || !dialog_run ||
        !gtk_init_check(nullptr, nullptr)) {
      Log("PRINT_DIALOG",
          "defect-system-print-dialog-unavailable gtk=missing");
      callback->Cancel();
      return;
    }
    void* dialog = dialog_new("Print", nullptr);
    if (!dialog) {
      Log("PRINT_DIALOG",
          "defect-system-print-dialog-unavailable dialog=null");
      callback->Cancel();
      return;
    }
    if (auto set_sel = reinterpret_cast<GtkSetHasSelection>(
            DlSym(gtk, "gtk_print_unix_dialog_set_has_selection")))
      set_sel(dialog, has_selection ? 1 : 0);
    if (auto set_caps = reinterpret_cast<GtkSetManualCapabilities>(
            DlSym(gtk,
                  "gtk_print_unix_dialog_set_manual_capabilities")))
      // PAGE_SET|COPIES|COLLATE|REVERSE|GENERATE_PDF
      set_caps(dialog, (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) |
                           (1 << 5));
    Log("PRINT_DIALOG", "system-dialog-opening gtk=GtkPrintUnixDialog");
    // إظهار وتركيز صريح قبل الحلقة المتداخلة: بلا
    // مدير نوافذ (Xvfb) يبقى التركيز للمتصفح فلا
    // يصل Esc للحوار (مقاس)؛ على سطح مكتب حقيقي
    // present هو سلوك الحوار النظامي المتوقع.
    if (auto show = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_show")))
      show(dialog);
    if (auto present = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_window_present")))
      present(dialog);
    if (auto grab = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_grab_focus")))
      grab(dialog);
    int response = dialog_run(dialog);  // GTK_RESPONSE_OK=-5
    if (response != -5) {
      Log("PRINT_DIALOG",
          "system-dialog-cancelled response=" +
              std::to_string(response));
      if (auto destroy = reinterpret_cast<GtkWidgetDestroy>(
              DlSym(gtk, "gtk_widget_destroy")))
        destroy(dialog);
      callback->Cancel();
      return;
    }
    SystemPrintChoice choice;
    void* printer = nullptr;
    if (auto get_printer = reinterpret_cast<GtkGetSelectedPrinter>(
            DlSym(gtk, "gtk_print_unix_dialog_get_selected_printer")))
      printer = get_printer(dialog);
    if (printer) {
      if (auto get_name = reinterpret_cast<GtkPrinterGetName>(
              DlSym(gtk, "gtk_printer_get_name")))
        if (const char* name = get_name(printer)) choice.printer = name;
    }
    void* gtk_settings = nullptr;
    void* page_setup = nullptr;
    if (auto get_settings = reinterpret_cast<GtkGetSettings>(
            DlSym(gtk, "gtk_print_unix_dialog_get_settings")))
      gtk_settings = get_settings(dialog);
    if (auto get_setup = reinterpret_cast<GtkGetPageSetup>(
            DlSym(gtk, "gtk_print_unix_dialog_get_page_setup")))
      page_setup = get_setup(dialog);
    int orientation = 0, print_pages = 0;
    bool use_color = true;
    CefPrintSettings::PageRangeList ranges;
    if (gtk_settings) {
      auto get_int = [&](const char* name, int fallback) {
        auto fn = reinterpret_cast<GtkSettingsGetInt>(DlSym(gtk, name));
        return fn ? fn(gtk_settings) : fallback;
      };
      choice.copies = std::max(1, get_int("gtk_print_settings_get_n_copies", 1));
      choice.collate = get_int("gtk_print_settings_get_collate", 0) != 0;
      choice.reverse = get_int("gtk_print_settings_get_reverse", 0) != 0;
      orientation = get_int("gtk_print_settings_get_orientation", 0);
      print_pages = get_int("gtk_print_settings_get_print_pages", 0);
      use_color = get_int("gtk_print_settings_get_use_color", 1) != 0;
      if (auto get = reinterpret_cast<GtkSettingsGet>(
              DlSym(gtk, "gtk_print_settings_get")))
        if (const char* uri = get(gtk_settings, "output-uri"))
          choice.output_uri = uri;
      if (print_pages == 2) {  // GTK_PRINT_PAGES_RANGES
        if (auto get_ranges =
                reinterpret_cast<GtkSettingsGetPageRanges>(
                    DlSym(gtk,
                          "gtk_print_settings_get_page_ranges"))) {
          int num = 0;
          auto* raw = static_cast<int*>(get_ranges(gtk_settings, &num));
          for (int i = 0; raw && i < num; ++i) {
            int from = raw[i * 2] + 1, to = raw[i * 2 + 1] + 1;
            ranges.push_back(CefRange(static_cast<uint32_t>(from),
                                      static_cast<uint32_t>(to)));
            if (!choice.page_ranges.empty()) choice.page_ranges += ",";
            choice.page_ranges += std::to_string(from);
            if (to != from)
              choice.page_ranges += "-" + std::to_string(to);
          }
          if (raw) {
            if (auto g_free =
                    reinterpret_cast<GFree>(DlSym(glib, "g_free")))
              g_free(raw);
          }
        }
      }
    }
    double paper_w_mm = 210, paper_h_mm = 297;
    double margin_l = 10, margin_t = 10, margin_r = 10, margin_b = 10;
    if (page_setup) {
      auto get_double = [&](const char* name, double fallback) {
        auto fn =
            reinterpret_cast<GtkPageSetupGetDouble>(DlSym(gtk, name));
        return fn ? fn(page_setup, 3 /*GTK_UNIT_MM*/) : fallback;
      };
      paper_w_mm = get_double("gtk_page_setup_get_paper_width", paper_w_mm);
      paper_h_mm = get_double("gtk_page_setup_get_paper_height", paper_h_mm);
      margin_l = get_double("gtk_page_setup_get_left_margin", margin_l);
      margin_t = get_double("gtk_page_setup_get_top_margin", margin_t);
      margin_r = get_double("gtk_page_setup_get_right_margin", margin_r);
      margin_b = get_double("gtk_page_setup_get_bottom_margin", margin_b);
    }
    if (auto destroy = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_destroy")))
      destroy(dialog);
    g_system_print_choice = choice;
    auto settings = CefPrintSettings::Create();
    const int dpi = 300;
    auto mm = [dpi](double v) {
      return static_cast<int>(v / 25.4 * dpi);
    };
    bool landscape = orientation == 1 || orientation == 3;
    settings->SetOrientation(landscape);
    settings->SetPrinterPrintableArea(
        CefSize(mm(paper_w_mm), mm(paper_h_mm)),
        CefRect(mm(margin_l), mm(margin_t),
                mm(std::max(1.0, paper_w_mm - margin_l - margin_r)),
                mm(std::max(1.0, paper_h_mm - margin_t - margin_b))),
        false);
    settings->SetDeviceName(choice.printer);
    settings->SetDPI(dpi);
    settings->SetCopies(choice.copies);
    settings->SetCollate(choice.collate);
    settings->SetColorModel(use_color ? COLOR_MODEL_COLOR
                                      : COLOR_MODEL_GRAY);
    settings->SetDuplexMode(DUPLEX_MODE_SIMPLEX);
    if (!ranges.empty()) settings->SetPageRanges(ranges);
    settings->SetSelectionOnly(print_pages == 3);
    Log("PRINT_DIALOG",
        "system-dialog-accepted printer=" +
            (choice.printer.empty() ? std::string("(none)")
                                    : choice.printer) +
            " copies=" + std::to_string(choice.copies) +
            " output_uri=" +
            (choice.output_uri.empty() ? std::string("(none)")
                                       : choice.output_uri));
    (void)browser;
    callback->Continue(settings);
                          },
                          browser, has_selection, callback));
  return true;
}
bool ShellClient::OnPrintJob(CefRefPtr<CefBrowser>,
                             const CefString& document_name,
                             const CefString& pdf_file_path,
                             CefRefPtr<CefPrintJobCallback> callback) {
  std::string pdf_path = pdf_file_path.ToString();
  const SystemPrintChoice& choice = g_system_print_choice;
  // Print to File بوجهة من الحوار نفسه: نسخ PDF
  // الذي ولّده CEF لوجهة المستخدم حرفيًا.
  if (choice.output_uri.rfind("file://", 0) == 0) {
    std::string dest = onyx::UrlDecode(choice.output_uri.substr(7));
    if (dest.rfind("localhost/", 0) == 0) dest = dest.substr(9);
    std::error_code ec;
    std::filesystem::path dest_path(dest);
    if (dest_path.has_parent_path())
      std::filesystem::create_directories(dest_path.parent_path(), ec);
    bool ok = std::filesystem::copy_file(
        pdf_path, dest_path,
        std::filesystem::copy_options::overwrite_existing, ec);
    if (!ok) {
      Log("PRINT_JOB",
          "defect-system-print-to-file-failed dest=" + dest);
      return false;
    }
    auto bytes = std::filesystem::file_size(dest_path, ec);
    Log("PRINT_JOB",
        "system-print-to-file dest=" + dest +
            " bytes=" + std::to_string(static_cast<long long>(bytes)));
    callback->Continue();
    return true;
  }
  if (choice.printer.empty()) {
    Log("PRINT_JOB", "defect-system-print-no-printer-selected");
    return false;
  }
  // طابعة حقيقية: CUPS عبر dlopen، خيارات الحوار
  // (نسخ/تجميع/عكس/نطاقات) تمر كما اختارها المستخدم.
  void* cups = dlopen("libcups.so.2", RTLD_LAZY);
  struct CupsOption {
    const char* name;
    const char* value;
  };
  using CupsPrintFile = int (*)(const char*, const char*, const char*,
                                int, CupsOption*);
  auto cups_print_file = reinterpret_cast<CupsPrintFile>(
      DlSym(cups, "cupsPrintFile"));
  if (!cups || !cups_print_file) {
    Log("PRINT_JOB", "defect-system-print-cups-unavailable printer=" +
                         choice.printer);
    return false;
  }
  std::string copies = std::to_string(choice.copies);
  std::vector<CupsOption> options;
  options.push_back({"copies", copies.c_str()});
  options.push_back({"collate", choice.collate ? "true" : "false"});
  if (choice.reverse) options.push_back({"outputorder", "reverse"});
  if (!choice.page_ranges.empty())
    options.push_back({"page-ranges", choice.page_ranges.c_str()});
  std::string title = document_name.ToString().substr(0, 120);
  int job = cups_print_file(choice.printer.c_str(), pdf_path.c_str(),
                            title.empty() ? "ONYX RUST" : title.c_str(),
                            static_cast<int>(options.size()),
                            options.data());
  if (job <= 0) {
    Log("PRINT_JOB",
        "defect-system-print-cups-failed printer=" + choice.printer);
    return false;
  }
  Log("PRINT_JOB", "system-print-cups printer=" + choice.printer +
                       " job=" + std::to_string(job));
  callback->Continue();
  return true;
}
void ShellClient::OnPrintReset(CefRefPtr<CefBrowser>) {
  Log("PRINT_RESET", "");
}
CefSize ShellClient::GetPdfPaperSize(CefRefPtr<CefBrowser>,
                                     int device_units_per_inch) {
  // A4: 210x297mm كما pdf_host.cc.
  return CefSize(static_cast<int>(210.0 / 25.4 * device_units_per_inch),
                 static_cast<int>(297.0 / 25.4 * device_units_per_inch));
}

bool ShellClient::OnBeforeDownload(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefDownloadItem> item,
    const CefString& suggested_name,
    CefRefPtr<CefBeforeDownloadCallback> callback) {
  // TEAM14-INTEGRATION (TEAM14-PDF §5-6): تنزيل
  // أصل PDF (زر العارض/attachment/وضع التنزيل) يمر
  // ببوابة فعل Rust قبل Continue — DRM بلا ترخيص
  // (علم التبويب؛ لا إشارة DRM بعد) ومخطط محظور
  // ومدخل فاسد تغلق هنا، واسم آمن/حجر تهديد قائمان
  // بعدها كما كانا. إرجاع false في Alloy إلغاء.
  {
    std::string dl_mime = item->GetMimeType().ToString();
    for (auto& c : dl_mime)
      c = std::tolower(static_cast<unsigned char>(c));
    dl_mime = dl_mime.substr(0, dl_mime.find(';'));
    if (dl_mime == "application/pdf" || dl_mime == "text/pdf") {
      std::string dl_url = item->GetURL().ToString();
      int drm = browser && shell_->PdfDrmUnlicensed(
                               browser->GetIdentifier())
                    ? 1
                    : 0;
      int gate = onyx_pdf_decide_action(2, dl_url.c_str(), drm);
      Log("PDF_DOWNLOAD_GATE",
          "code=" + std::to_string(gate) + " drm=" +
              std::to_string(drm) + " " + SafeUrlForLog(dl_url));
      if (gate != 0) {
        Log("PDF_DOWNLOAD_BLOCKED",
            "code=" + std::to_string(gate) +
                (gate == 4
                     ? " defect-pdf-drm-unlicensed-fail-closed"
                     : " defect-pdf-download-gate-fail-closed"));
        return false;
      }
    }
  }
  std::string dir = shell_->DownloadDir();
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);
  char name_buf[1024];
  int nn = onyx_safe_download_name(suggested_name.ToString().c_str(),
                                   item->GetURL().ToString().c_str(),
                                   dir.c_str(), name_buf, sizeof(name_buf));
  std::string name = nn > 0 ? std::string(name_buf, nn) : "download";
  std::string path = dir + "/" + name;
  // معرّف سجل فريد، لا معرّف CEF المتكرر (S6-08).
  uint32_t id = RecordIdForDownload(shell_->DataDir(), item->GetId(),
                                    item->GetURL().ToString());
  // H2/H5: تبويب مصدر التنزيل لا يُعلَّق حتى ينتهي.
  if (browser && g_counted_downloads.insert(id).second)
    shell_->NoteDownloadActivity(browser->GetIdentifier(), +1);
  if (onyx_is_dangerous_file(name.c_str())) {
    // تحذير قبل الحفظ (S45-03): لا حفظ حتى تأكيد صريح
    // من صفحة التنزيلات؛ السجل الحي يظهره معلّقًا.
    g_pending_downloads[id] = {callback, path, shell_->DataDir()};
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         name, 0, item->GetTotalBytes(), "pending-danger");
    Log("DOWNLOAD_DANGEROUS_HELD", name + " id=" + std::to_string(id));
    // TEAM9: تنزيل خطير بلا مصدر حكم = تحذير Unknown
    // معلّق في صفحة الأسطح، لا آمن أبدًا.
    std::string subject = item->GetURL().ToString();
    subject = subject.substr(0, subject.find('?'));
    HostSurfaceEvent("threat", subject + "\t\t999");
    return true;
  }
  UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(), name,
                       0, item->GetTotalBytes(), "in_progress");
  // لا query في السجل (قد تحمل رمز تنزيل) كما بقية الأسطح.
  Log("DOWNLOAD_START",
      SafeUrlForLog(item->GetURL().ToString()) + " -> " + path +
          (shell_->IsPrivate() ? " private" : ""));
  callback->Continue(path, g_profile.ask_download_path &&
                               !shell_->IsPrivate());
  return true;
}

void ShellClient::OnDownloadUpdated(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefDownloadItem> item,
    CefRefPtr<CefDownloadItemCallback> callback) {
  uint32_t id = RecordIdForDownload(shell_->DataDir(), item->GetId(),
                                    item->GetURL().ToString());
  if (callback) g_download_callbacks[id] = {callback, shell_->DataDir()};
  std::string full = item->GetFullPath().ToString();
  size_t slash = full.find_last_of("/\\");
  std::string base = slash == std::string::npos ? full : full.substr(slash + 1);
  if (base.empty()) base = item->GetSuggestedFileName().ToString();
  // TEAM7-INTEGRATION: إعلان إتمام CEF لا يمر إلا عبر
  // بوابة LinkRuntime؛ صورة مدعومة تُجرَّد IPTC محليًا
  // في Rust قبل الإعلان (5 تجريد فعلي، 6 محاولة بلا
  // إزالة/فشل معلن يتمم كما الأصل بلا ادعاء)، و2/3
  // تعني لا إعلان إتمام بعد.
  std::string state;
  if (item->IsComplete()) {
    int gate = onyx_link_download_complete(
        shell_->DataDir().c_str(), static_cast<long long>(id),
        item->GetURL().ToString().c_str(), base.c_str(), full.c_str());
    if (gate == 0 || gate == 5 || gate == 6) {
      state = "complete";
      if (gate == 5) Log("IPTC_STRIPPED", base);
      if (gate == 6) Log("IPTC_STRIP_NOOP_OR_FAILED", base);
      // TEAM11: حكم تهديد محلي بمحتوى الملف المكتمل
      // وقائمة البروفايل؛ حجب = حجر بإعادة تسمية لا
      // حذف، وغيره ليس «آمن» (لا مصدر سحابي بعد).
      if (!full.empty()) {
        std::string subject = item->GetURL().ToString();
        subject = subject.substr(0, subject.find('?'));
        auto threat = GateBoundaryEvent(
            "threat-file", shell_->DataDir() + "\t" + shell_->DownloadDir() +
                               "\t" + subject + "\t" + base + "\t" + full);
        if (threat["action"] == "blocked-quarantined" ||
            threat["action"] == "blocked-quarantine-failed")
          state = "blocked";
      }
    } else {
      state = "in_progress";
      Log("DOWNLOAD_COMPLETION_BLOCKED",
          std::to_string(id) + " gate=" + std::to_string(gate));
    }
  } else if (item->IsCanceled()) {
    state = "canceled";
  } else if (item->IsPaused() || item->IsInterrupted()) {
    state = "interrupted";
  } else {
    state = "in_progress";
  }
  // تحديث سجل حي مخنوق: كل 64KB أو تغير حالة.
  static std::map<uint32_t, std::pair<int64_t, std::string>> last_written;
  auto& last = last_written[id];
  bool final_state = state == "complete" || state == "canceled";
  if (final_state || last.second != state ||
      item->GetReceivedBytes() - last.first >= 65536) {
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         base, item->GetReceivedBytes(),
                         item->GetTotalBytes(), state);
    last = {item->GetReceivedBytes(), state};
  }
  Log("DOWNLOAD_PROGRESS",
      std::to_string(id) + " " + std::to_string(item->GetReceivedBytes()) +
          "/" + std::to_string(item->GetTotalBytes()) + " " + state);
  // H2/H5: تقدم التنزيل نشاط تبويبه؛ حالة نهائية أو
  // انقطاع/إيقاف تحرر حارس التعليق مرة واحدة فقط.
  if (browser) {
    bool release = final_state || state == "interrupted";
    if (release && g_counted_downloads.erase(id) > 0)
      shell_->NoteDownloadActivity(browser->GetIdentifier(), -1);
    else if (!release)
      shell_->NoteDownloadActivity(browser->GetIdentifier(), 0);
  }
  if (final_state) {
    Log("DOWNLOAD_DONE", state + " " + full + " bytes=" +
                             std::to_string(item->GetReceivedBytes()));
    g_download_callbacks.erase(id);
    last_written.erase(id);
    // SOAK-01: تحرير حجز الاسم عند الحالة النهائية.
    onyx_release_download_name(shell_->DownloadDir().c_str(), base.c_str());
    ForgetDownloadMapping(shell_->DataDir(), id);
  }
}

CefRefPtr<CefResponseFilter> ShellClient::GetResourceResponseFilter(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
    CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) {
  // TEAM15-HOST/TEAM16: سكربت عامل مشترك يُسبق
  // بحارس websocket/fetch/XHR (انظر
  // SharedWorkerGuardFilter) حين
  // Shields موقع طرفه الأول مفعلة والاستجابة سكربت
  // ناجح http/https. ترميز UTF-16/32 معلنًا في
  // الترويسة يمنع السبق بسجل عيب (BOM يفحصه
  // المرشح نفسه أيضًا). Shields مطفأة: لا سبق
  // أصلًا كحارس العامل المخصص.
  if (request->GetResourceType() == RT_SHARED_WORKER) {
    std::string sw_url = request->GetURL().ToString();
    int status = response ? response->GetStatus() : 0;
    std::string sw_mime =
        response ? response->GetMimeType().ToString() : "";
    for (auto& c : sw_mime)
      c = std::tolower(static_cast<unsigned char>(c));
    bool js_mime = sw_mime.empty() ||
                   sw_mime.find("javascript") != std::string::npos ||
                   sw_mime.find("ecmascript") != std::string::npos;
    std::string charset;
    if (response) {
      CefResponse::HeaderMap headers;
      response->GetHeaderMap(headers);
      for (auto& kv : headers) {
        std::string name = kv.first.ToString();
        for (auto& c : name)
          if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
        if (name == "content-type") {
          std::string value = kv.second.ToString();
          for (auto& c : value)
            c = std::tolower(static_cast<unsigned char>(c));
          size_t cs = value.find("charset=");
          if (cs != std::string::npos)
            charset = value.substr(cs + 8);
        }
      }
    }
    if ((sw_url.rfind("http://", 0) != 0 &&
         sw_url.rfind("https://", 0) != 0) ||
        status < 200 || status >= 300 || !js_mime)
      return nullptr;
    if (charset.find("utf-16") != std::string::npos ||
        charset.find("utf-32") != std::string::npos ||
        charset.find("ucs-") != std::string::npos) {
      Log("SHARED_WORKER_GUARD_SKIPPED",
          "defect-shared-worker-utf16-script-unguarded " +
              SafeUrlForLog(sw_url));
      return nullptr;
    }
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : "";
    if (fp.rfind("http", 0) != 0) fp = sw_url;
    if (!shell_->SiteShieldsFor(onyx::HostOf(fp)).enabled) {
      Log("SHARED_WORKER_GUARD_SKIPPED",
          SafeUrlForLog(sw_url) + " shields=off");
      return nullptr;
    }
    std::string token = EnsureWsDecideToken(shell_->DataDir());
    Log("SHARED_WORKER_SCRIPT",
        SafeUrlForLog(sw_url) + " fp=" + onyx::HostOf(fp) +
            " browser=" +
            std::to_string(browser ? browser->GetIdentifier() : 0));
    return new SharedWorkerGuardFilter(
        SharedWorkerGuardPrelude(token));
  }
  if (request->GetResourceType() != RT_MAIN_FRAME) return nullptr;
  std::string url = request->GetURL().ToString();
  std::string mime = response ? response->GetMimeType().ToString() : "";
  // TEAM14-INTEGRATION (TEAM14-PDF §5-4): هنا يعرف
  // المضيف نوع محتوى استجابة الإطار الرئيسي فعلًا،
  // فيحسم قرار Rust بـMIME وContent-Disposition
  // وإعداد البروفايل لا بالامتداد. 0 عارض (يُسجَّل
  // PDF_VIEWER عند LoadEnded)، 1 تنزيل كما يفعل
  // المحرك بالتفضيل/attachment، 3 ليست PDF مسار
  // عادي، و2/-1 فشل مغلق بمرشح يخطئ فلا محتوى
  // يصل عارضًا ولا تنزيلًا صامتًا. خيط IO: حالة
  // التبويب تُرحَّل لخيط UI.
  if (browser && response) {
    std::string disposition;
    CefResponse::HeaderMap headers;
    response->GetHeaderMap(headers);
    for (auto& kv : headers) {
      std::string name = kv.first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name == "content-disposition")
        disposition = kv.second.ToString();
    }
    int code = onyx_pdf_decide_response(shell_->DataDir().c_str(),
                                        url.c_str(), mime.c_str(),
                                        disposition.c_str());
    std::string mime_lower = mime;
    for (auto& c : mime_lower)
      c = std::tolower(static_cast<unsigned char>(c));
    mime_lower = mime_lower.substr(0, mime_lower.find(';'));
    bool pdf_mime = mime_lower == "application/pdf" ||
                    mime_lower == "text/pdf";
    if (pdf_mime || code == 2 || code == -1)
      Log("PDF_DECISION",
          "code=" + std::to_string(code) + " mime=" + mime_lower +
              " attachment=" +
              (disposition.find("attachment") != std::string::npos
                   ? "1"
                   : "0") +
              " " + SafeUrlForLog(url));
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int id,
                               std::string u, int c) {
                              shell->NotePdfDecision(id, u, c);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url, code));
    // TEAM16-RECORDING: مرشح حجب PDF لنوع PDF وحده.
    // كان قرار -1 (رابط فوق حد 32KiB في Rust) يحجب
    // أي إطار رئيسي ولو text/html، فصفحة داخلية
    // كبيرة data: (onyx://services ‏58KiB) تموت
    // LOAD_END status=-330 سوداء حين يصلها المرشح.
    // غير PDF مسار عادي مهما طال رابطه؛ وRust نفسه
    // صار يرجع NotPdf قبل فحص طول الرابط.
    if (pdf_mime && (code == 2 || code == -1))
      return new PdfBlockFilter();
  }
  if (url.rfind("http", 0) != 0) return nullptr;
  if (!mime.empty() && mime.find("html") == std::string::npos)
    return nullptr;
  onyx::SiteShields site = shell_->SiteShieldsFor(onyx::HostOf(url));
  if (site.enabled && site.scripts_blocked) {
    Log("SCRIPTS_CSP_APPLIED", onyx::HostOf(url));
    return new CspMetaFilter();
  }
  return nullptr;
}

CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    // C6-INT-HOST: POST إطار رئيسي لصفحة داخلية اجتاز
    // بوابة OnBeforeBrowse (S23-01)؛ هنا وحده يظهر جسمه
    // (GetPostData). يُقرأ ويُلغى التحميل ويُنفذ الفعل
    // على خيط UI؛ أي طلب داخلي آخر (subresource/XHR/
    // إطار فرعي من ويب) يبقى محظورًا كما كان.
    // C6-FIX-HOST (REVSEC-04): لا اعتماد على بوابة
    // OnBeforeBrowse وحدها؛ أصل التبويب يُعاد فحصه هنا
    // قبل قراءة الجسم، ومرة ثالثة عند تنفيذ مهمة UI في
    // HandleInternalUrl (سباق تنقّل بين الطلب والتنفيذ).
    if (request->GetMethod().ToString() == "POST" &&
        request->GetResourceType() == RT_MAIN_FRAME && frame &&
        frame->IsMain() && browser) {
      if (!shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
        Log("INTERNAL_POST_BLOCKED_ORIGIN", SafeUrlForLog(url));
        return RV_CANCEL;
      }
      std::string body;
      bool ok = ReadInternalPostBody(request, &body);
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, int id,
                                 std::string u, std::string b,
                                 int state) {
                                shell->HandleInternalUrl(id, u, b, state);
                                WipeString(&b);
                              },
                              CefRefPtr<ShellWindow>(shell_),
                              browser->GetIdentifier(), url, body,
                              ok ? 1 : 2));
      WipeString(&body);
      return RV_CANCEL;
    }
    Log("INTERNAL_SUBRESOURCE_BLOCKED", url.substr(0, url.find('?')));
    return RV_CANCEL;  // S23-01: لا subresource داخلي من الويب
  }
  // TEAM12: ws/wss تصل قرار Shields بنوع websocket
  // (لا RT_WEBSOCKET في CEF؛ المخطط هو العلامة)،
  // وغير http/ws يمر كما كان.
  bool is_ws = url.rfind("ws://", 0) == 0 || url.rfind("wss://", 0) == 0;
  if (is_ws)
    Log("WS_RESOURCE", SafeUrlForLog(url) + " rt=" +
                           std::to_string(static_cast<int>(
                               request->GetResourceType())));
  if (!is_ws && url.rfind("http", 0) != 0) return RV_CONTINUE;
  std::string fp = browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : frame->GetURL().ToString();
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  std::string host = onyx::HostOf(fp);
  onyx::SiteShields site = shell_->SiteShieldsFor(host);
  std::string type = is_ws ? "websocket" : "other";
  if (!is_ws) switch (request->GetResourceType()) {
    case RT_SCRIPT: type = "script"; break;
    case RT_IMAGE: type = "image"; break;
    case RT_STYLESHEET: type = "stylesheet"; break;
    case RT_XHR: type = "xmlhttprequest"; break;
    case RT_SUB_FRAME: type = "subdocument"; break;
    case RT_MAIN_FRAME: type = "document"; break;
    case RT_FONT_RESOURCE: type = "font"; break;
    case RT_MEDIA: type = "media"; break;
    // TEAM12: $ping/$object كانتا تسقطان other في
    // stage7 فلا تطابق قواعدهما؛ worker سكربت،
    // favicon صورة (كما stage6).
    case RT_PING: type = "ping"; break;
    case RT_OBJECT: type = "object"; break;
    case RT_WORKER:
    case RT_SHARED_WORKER:
    case RT_SERVICE_WORKER: type = "script"; break;
    case RT_FAVICON: type = "image"; break;
    default: break;
  }
  // TEAM13-ADBLOCK: CEF Alloy لا يسلّم RT_OBJECT لعنصر
  // object/embed PDF بل RT_SUB_FRAME (مقاس: فلتر عام
  // حجبه بنوع subdocument و$object لم يطابق)؛ العلامة
  // الموثوقة ترويسة Sec-Fetch-Dest التي يضعها Chromium
  // نفسه (object/embed، ممنوعة على الصفحة) فتُصحَّح
  // النوع قبل قرار Rust. iframe/document لا يتغيران،
  // وRT_OBJECT إن وصل يبقى object كما كان.
  if (!is_ws && request->GetResourceType() == RT_SUB_FRAME) {
    CefRequest::HeaderMap dest_headers;
    request->GetHeaderMap(dest_headers);
    for (auto& kv : dest_headers) {
      std::string name = kv.first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name != "sec-fetch-dest") continue;
      std::string dest = kv.second.ToString();
      if (dest == "object" || dest == "embed") type = "object";
      break;
    }
  }
  bool third = onyx::ThirdParty(url, fp);
  bool is_main = request->GetResourceType() == RT_MAIN_FRAME;
  if (site.enabled && site.scripts_blocked &&
      request->GetResourceType() == RT_SCRIPT) {
    Log("BLOCKED_SCRIPT", SafeUrlForLog(url) + " fp=" + host);
    return RV_CANCEL;
  }
  // TEAM10: قرار كامل من Rust — redirect يُخدم محليًا
  // (GetResourceHandler) وremoveparam يعيد كتابة الرابط
  // الحي، بدل إلغاء/عدم تغيير. الإطار الرئيسي تطبق
  // عليه إعادة الكتابة وحدها؛ تنقّل المستخدم لا يُحجب
  // ولا يُستبدل بمورد بديل.
  if (site.enabled) {
    std::string method = request->GetMethod().ToString();
    std::string custom = CustomFiltersTextFor(shell_->DataDir());
    std::vector<char> out(std::max<size_t>(url.size() + 1, 8192));
    char mime[128] = {0};
    char resource_name[256] = {0};
    int out_len = 0;
    int decision = onyx_shields_decide_full(
        url.c_str(), fp.c_str(), type.c_str(), site.ads, custom.c_str(),
        method.c_str(), 1, out.data(), static_cast<int>(out.size()),
        &out_len, mime, static_cast<int>(sizeof(mime)), resource_name,
        static_cast<int>(sizeof(resource_name)));
    auto note_blocked = [&]() {
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, bool t,
                                 std::string h, std::string u) {
                                shell->NoteBlocked(t, h, u);
                              },
                              CefRefPtr<ShellWindow>(shell_), third, host,
                              url));
    };
    if (!is_main && (decision == 1 || decision == 4 || decision == -2)) {
      if (decision == 4)
        Log("REDIRECT_RESOURCE_UNKNOWN",
            std::string(resource_name) + " " + SafeUrlForLog(url));
      else
        Log("BLOCKED", SafeUrlForLog(url) + " fp=" + host + " type=" + type);
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_ws && !is_main && decision == 2 && request->GetIdentifier() == 0) {
      // معرّف صفر لا يصلح مفتاح تتبع بين النداءين:
      // إلغاء صريح مسجّل بدل خدمة مورد لطلب آخر.
      Log("REDIRECT_NO_REQUEST_ID", SafeUrlForLog(url));
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_ws && !is_main && decision == 2 && out_len >= 0) {
      StorePendingRedirect(
          request->GetIdentifier(),
          PendingRedirect{mime, std::string(out.data(),
                                            static_cast<size_t>(out_len))});
      Log("REDIRECT_RESOURCE",
          std::string(resource_name) + " " + SafeUrlForLog(url) +
              " fp=" + host + " type=" + type);
      note_blocked();
      return RV_CONTINUE;
    }
    if (!is_ws && decision == 3 && out_len > 0) {
      std::string rewritten(out.data(), static_cast<size_t>(out_len));
      Log("REMOVEPARAM",
          SafeUrlForLog(url) + " -> " + SafeUrlForLog(rewritten));
      request->SetURL(rewritten);
      url = rewritten;
    } else if (decision < 0) {
      Log("SHIELDS_DECISION_FAILED",
          "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
    }
  }
  // websocket: قرار الحجب أعلاه وحده؛ لا إعادة كتابة
  // ترويسات/رابط لمصافحة ws من هنا.
  if (is_ws) return RV_CONTINUE;
  // كوكيز طرف ثالث + GPC عبر ترويسات الطلب
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  bool modified = false;
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1) {
    auto it = headers.find("Cookie");
    if (it != headers.end()) {
      headers.erase(it);
      modified = true;
      Log("COOKIE_STRIPPED", SafeUrlForLog(url));
    }
  }
  // C6-FIX-HOST (REVSEC-07): قرار GPC من جسر privacy
  // عبر FFI لا المفتاح الخام؛ -1 = لا سياسة مفروضة عند
  // المضيف بعد (مفتاح المستخدم يحسم، وإطفاؤه يعمل)،
  // وعند وصول مصدر سياسة يمرر 0/1 فيحسم فوقه. أي
  // Sec-GPC قائمة تُحذف قبل الإدراج فلا تخرج ترويستان
  // متناقضتان. S23-06: GPC مع Shields المفعلة فقط.
  // TF-04: GPC الخاصة افتراض بروفايلها المؤقت كما
  // يقرأه العارض، لا مفتاح العادية.
  bool gpc_user = shell_->IsPrivate() ? onyx::Profile{}.gpc : g_profile.gpc;
  if (site.enabled && onyx_gpc_effective(gpc_user ? 1 : 0, -1) == 1) {
    for (auto it = headers.begin(); it != headers.end();) {
      std::string name = it->first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name == "sec-gpc")
        it = headers.erase(it);
      else
        ++it;
    }
    headers.insert(std::make_pair(CefString("Sec-GPC"), CefString("1")));
    modified = true;
  }
  if (modified) request->SetHeaderMap(headers);
  // TEAM14: طلب رئيسي/favicon مؤكد النوع من CEF؛ رمزه
  // يحلّ تعليق Fetch لتنقّله بلا مهلة مالك (object
  // RT_SUB_FRAME فلا رمز له). الرابط بعد إعادة الكتابة.
  if ((request->GetResourceType() == RT_MAIN_FRAME ||
       request->GetResourceType() == RT_FAVICON) &&
      url.rfind("http", 0) == 0)
    NoteMainFrameRequest(browser, url);
  return RV_CONTINUE;
}


void ShellClient::OnLoadError(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame, ErrorCode,
                              const CefString&,
                              const CefString& failed_url) {
  if (!frame->IsMain()) return;
  std::string back = shell_->HttpsFallbackFor(browser->GetIdentifier(), true);
  if (!back.empty()) {
    Log("HTTPS_FALLBACK", SafeUrlForLog(failed_url.ToString()) + " -> " + SafeUrlForLog(back));
    frame->LoadURL(back);
  }
}

bool ShellClient::OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                                 CefRefPtr<CefFrame> frame,
                                 CefRefPtr<CefRequest> request, bool, bool) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    // S23-01: لا وصول لأوامر داخلية من محتوى ويب إطلاقًا:
    // لا redirect ولا navigation ولا subframe.
    if (!frame->IsMain() ||
        !shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
      Log("INTERNAL_BLOCKED_FROM_WEB", url.substr(0, url.find('?')));
      return true;  // إلغاء التنقّل
    }
    // C6-INT-HOST: جسم POST لا يظهر في OnBeforeBrowse
    // أصلًا (GetPostData فارغ وContent-Type غائبة، مثبت
    // باختبار Xvfb)؛ يظهر في OnBeforeResourceLoad
    // لطلب الإطار الرئيسي. لذا POST الداخلي المسموح
    // أعلاه يمر إليه ليقرأ الجسم ويلغي التحميل، ولا
    // يسافر query ولا يُسجَّل. طريقة غير GET/POST رفض
    // مغلق بدل معاملتها تنقّلًا عاديًا ينفذ query.
    std::string method = request->GetMethod().ToString();
    if (method == "POST") return false;
    if (method != "GET") {
      Log("INTERNAL_METHOD_REJECTED", method);
      return shell_->HandleInternalUrl(browser->GetIdentifier(), url,
                                       "", 2);
    }
    return shell_->HandleInternalUrl(browser->GetIdentifier(), url);
  }
  // TEAM14-INTEGRATION: data: PDF لا يمر باستجابة
  // شبكية يعرف المضيف نوعها، لكن نوعه في الرابط
  // نفسه؛ قرار Rust يغلقه (مخطط محظور) قبل التنقل
  // فلا عارض ولا تنزيل صامت، كما TEAM14-PDF §4-6.
  if (frame->IsMain() && url.rfind("data:", 0) == 0) {
    std::string mediatype = url.substr(5, url.find_first_of(";,", 5) - 5);
    for (auto& c : mediatype)
      c = std::tolower(static_cast<unsigned char>(c));
    if (mediatype == "application/pdf" || mediatype == "text/pdf") {
      int code = onyx_pdf_decide_response(shell_->DataDir().c_str(),
                                          url.c_str(),
                                          mediatype.c_str(), "");
      Log("PDF_DECISION",
          "code=" + std::to_string(code) + " mime=" + mediatype +
              " scheme=data fail-closed");
      if (code == 2 || code == -1) return true;  // إلغاء التنقل
    }
  }
  if (frame->IsMain() && url.rfind("http://", 0) == 0) {
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = shell_->SiteShieldsFor(host);
    char buf[4096];
    int n = site.enabled
                ? onyx_https_upgrade(url.c_str(), site.https, buf, sizeof(buf))
                : -1;
    if (n > 0) {
      std::string upgraded(buf, n);
      Log("HTTPS_UPGRADE", SafeUrlForLog(url) + " -> " + SafeUrlForLog(upgraded));
      shell_->NoteHttpsUpgradePending(browser->GetIdentifier(), url,
                                      site.https);
      frame->LoadURL(upgraded);
      return true;
    }
  }
  return false;
}

bool ShellClient::OnProcessMessageReceived(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefProcessId, CefRefPtr<CefProcessMessage> message) {
  // SUSPENDMEM: هوية عارض تبويب/منبثقة؛ النوع مزروع من
  // المضيف في extra_info، ومعرّف المتصفح من الرسالة
  // نفسها لا من نصها. كروم يصل عبر عميله وحده فوصوله
  // هنا مرفوض معلن.
  if (message->GetName() == "onyx-renderer-identity") {
    auto args = message->GetArgumentList();
    std::string kind =
        args->GetSize() > 0 ? args->GetString(0).ToString() : "";
    int pid = args->GetSize() > 1 ? args->GetInt(1) : 0;
    std::string start =
        args->GetSize() > 2 ? args->GetString(2).ToString() : "";
    bool start_ok = !start.empty() && start != "0" &&
        start.find_first_not_of("0123456789") == std::string::npos;
    if (!browser || pid <= 0 || !start_ok ||
        (kind != "tab" && kind != "popup")) {
      Log("RENDERER_IDENTITY_REJECTED",
          "kind=" + kind + " pid=" + std::to_string(pid));
      return true;
    }
    Log(kind == "tab" ? "TAB_RENDERER" : "POPUP_RENDERER",
        "pid=" + std::to_string(pid) + " start=" + start +
            " browser=" + std::to_string(browser->GetIdentifier()));
    return true;
  }
  // TEAM12: طلب محفظة native من العارض؛ الإطار
  // الطالب نفسه (رابطه ومعرّفه) هو النسبة الموثوقة،
  // لا أي نص في الرسالة. تحليل صارم وفشل مغلق.
  if (message->GetName() == "onyx-wallet-native-request") {
    auto args = message->GetArgumentList();
    if (!browser || !frame || args->GetSize() < 3) return true;
    std::string id_text = args->GetString(0).ToString();
    std::string method = args->GetString(1).ToString();
    std::string params = args->GetString(2).ToString();
    std::string url = frame->GetURL().ToString();
    bool id_ok = !id_text.empty() && id_text.size() <= 19 &&
                 id_text.find_first_not_of("0123456789") ==
                     std::string::npos;
    bool method_ok = !method.empty() && method.size() <= 64 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                         "0123456789_") == std::string::npos;
    if (!id_ok || !method_ok || params.size() > 65536 ||
        url.rfind("http", 0) != 0)
      return true;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int bid,
                               std::string u, std::string fid, long long pid,
                               std::string m, std::string params) {
                              shell->OnWalletNativeRequest(bid, u, fid, pid,
                                                           m, params);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url,
                            frame->GetIdentifier().ToString(),
                            std::atoll(id_text.c_str()), method, params));
    return true;
  }
  // TEAM13-ADBLOCK: عدّ حجب حارس العارض (object/
  // websocket). النسبة من إطار الرسالة ومتصفحها،
  // والنوع/الرابط تحقق صارم؛ الصفحة لا قناة لها هنا.
  if (message->GetName() == "onyx-shields-guard-blocked") {
    auto args = message->GetArgumentList();
    if (!browser || !frame || args->GetSize() < 2) return true;
    std::string type = args->GetString(0).ToString();
    std::string blocked_url = args->GetString(1).ToString();
    std::string fp = browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : frame->GetURL().ToString();
    bool type_ok = type == "websocket" || type == "object" ||
                   type == "xmlhttprequest";
    bool url_ok = blocked_url.size() <= 8192 &&
                  (blocked_url.rfind("http", 0) == 0 ||
                   blocked_url.rfind("ws://", 0) == 0 ||
                   blocked_url.rfind("wss://", 0) == 0);
    if (!type_ok || !url_ok || fp.rfind("http", 0) != 0) return true;
    std::string host = onyx::HostOf(fp);
    Log("BLOCKED", SafeUrlForLog(blocked_url) + " fp=" + host +
                       " type=" + type + " via=renderer-guard");
    shell_->NoteBlocked(onyx::ThirdParty(blocked_url, fp), host,
                        blocked_url);
    return true;
  }
  if (message->GetName() == "onyx-extract-result") {
    auto args = message->GetArgumentList();
    return shell_->HandleExtractResult(browser->GetIdentifier(),
                                       args->GetString(0).ToString(),
                                       args->GetInt(1),
                                       args->GetString(2).ToString());
  }
  if (message->GetName() == "onyx-test-click-rect") {
    // REGR-06: مستطيل زر من عارض صفحة داخلية؛ النقر
    // موثوق من المضيف. تحقق: داخلية فقط وإحداثيات
    // داخل حدود معقولة، وإلا لا نقر.
    auto args = message->GetArgumentList();
    std::string url = browser && browser->GetMainFrame()
                          ? browser->GetMainFrame()->GetURL().ToString()
                          : "";
    int x = args->GetSize() > 0 ? args->GetInt(0) : -1;
    int y = args->GetSize() > 1 ? args->GetInt(1) : -1;
    if (!browser || !browser->GetHost() || !shell_ ||
        !shell_->IsInternalTabBrowser(browser->GetIdentifier()) ||
        x < 0 || y < 0 ||
        x > 10000 || y > 10000) {
      Log("TEST_CLICK_FORM", "not-found-or-rejected");
      return true;
    }
    CefMouseEvent event;
    event.x = x;
    event.y = y;
    event.modifiers = 0;
    browser->GetHost()->SendMouseMoveEvent(event, false);
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT, false, 1);
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT, true, 1);
    Log("TEST_CLICK_FORM",
        "x=" + std::to_string(x) + " y=" + std::to_string(y));
    return true;
  }
  if (message->GetName() == "onyx-tab-state-result") {
    auto args = message->GetArgumentList();
    // TABSTATE: تمرير + href للمطابقة فقط (لا يُسجَّل).
    shell_->NoteTabState(
        browser->GetIdentifier(), args->GetInt(0) != 0,
        args->GetInt(1) != 0,
        args->GetSize() > 2 ? args->GetDouble(2) : 0.0,
        args->GetSize() > 3 ? args->GetDouble(3) : 0.0,
        args->GetSize() > 4 ? args->GetString(4).ToString() : "",
        args->GetSize() > 5 ? args->GetDouble(5) : 0.0,
        args->GetSize() > 6
            ? static_cast<unsigned long long>(args->GetInt(6))
            : 0);
    return true;
  }
  if (message->GetName() == "onyx-tab-state-sub-result") {
    auto args = message->GetArgumentList();
    shell_->NoteSubframeState(
        browser->GetIdentifier(), args->GetInt(0) != 0,
        args->GetInt(1) != 0,
        args->GetSize() > 2
            ? static_cast<unsigned long long>(args->GetInt(2))
            : 0);
    return true;
  }
  return false;
}

bool ShellClient::OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                                   cef_log_severity_t,
                                   const CefString& message,
                                   const CefString&, int) {
  // TEAM9: علامة جسر أحداث الصفحة وحدها تُعالج؛
  // الأصل يُؤخذ من إطار المتصفح لا نص الرسالة حتى
  // لا ينتحل موقع أصل غيره.
  std::string text = message.ToString();
  std::string url =
      browser && browser->GetMainFrame()
          ? browser->GetMainFrame()->GetURL().ToString()
          : "";
  // TEAM11: طلب مزوّد محفظة بمعرّف وطريقة فقط.
  // تحليل صارم (رقم موجب وطريقة [A-Za-z0-9_])،
  // والأصل/الرابط من إطار المتصفح لا نص الرسالة.
  const std::string wallet_prefix = "ONYX_WALLET_REQUEST\t";
  if (text.rfind(wallet_prefix, 0) == 0) {
    if (url.rfind("http", 0) != 0 || !browser) return true;
    std::string rest = text.substr(wallet_prefix.size());
    size_t tab = rest.find('\t');
    if (tab == std::string::npos) return true;
    std::string id_text = rest.substr(0, tab);
    std::string method = rest.substr(tab + 1);
    bool id_ok = !id_text.empty() && id_text.size() <= 18 &&
                 id_text.find_first_not_of("0123456789") ==
                     std::string::npos;
    bool method_ok = !method.empty() && method.size() <= 64 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                         "0123456789_") == std::string::npos;
    if (!id_ok || !method_ok) return true;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int bid,
                               std::string u, long long pid,
                               std::string m) {
                              shell->OnWalletRequest(bid, u, pid, m);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url,
                            std::atoll(id_text.c_str()), method));
    return true;
  }
  const std::string prefix = "ONYX_HOST_EVENT\t";
  if (text.rfind(prefix, 0) != 0) return false;
  std::string rest = text.substr(prefix.size());
  std::string kind = rest.substr(0, rest.find('\t'));
  if (kind != "drm" && kind != "wallet") return true;
  if (url.rfind("http", 0) != 0) return true;
  std::string detail;
  size_t tab = rest.find('\t');
  if (tab != std::string::npos) detail = rest.substr(tab + 1, 64);
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, std::string k,
                             std::string o, std::string d) {
                            shell->OnHostPageEvent(k, o, d);
                          },
                          CefRefPtr<ShellWindow>(shell_), kind,
                          OriginOf(url), detail));
  return true;
}
bool ShellClient::OnBeforePopup(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
    const CefString& target_url, const CefString&,
    CefLifeSpanHandler::WindowOpenDisposition,
    bool, const CefPopupFeatures&, CefWindowInfo&, CefRefPtr<CefClient>&,
    CefBrowserSettings&, CefRefPtr<CefDictionaryValue>& extra_info, bool*) {
  // TEAM8-TF04: منبثقة خاصة ترث مجلد بروفايل نافذتها
  // (تعريف خارج الصنف: ShellWindow مكتمل هنا).
  extra_info = shell_->BrowserExtraInfo("popup");
  std::string url = target_url.ToString();
  if (url.rfind("onyx://", 0) == 0) {
    Log("INTERNAL_POPUP_BLOCKED", url.substr(0, url.find('?')));
    return true;  // S23-01
  }
  return false;
}
void ShellClient::OnAfterCreated(CefRefPtr<CefBrowser> browser) {
  if (shell_->IsPrivate()) {
    auto msg = CefProcessMessage::Create("onyx-private-browser");
    msg->GetArgumentList()->SetInt(0, browser->GetIdentifier());
    // TEAM8-TF04: مجلد بروفايل الخاصة نفسه يصل العارض
    // حتى يحكم حقنها بروفايلها لا بروفايل العادية.
    msg->GetArgumentList()->SetString(1, shell_->DataDir());
    browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
  }
  shell_->BrowserCreated(browser->GetIdentifier());
  EnableObjectFetch(browser);  // TEAM13-ADBLOCK
}
bool ShellClient::DoClose(CefRefPtr<CefBrowser> browser) {
  // HARD-01: إتمام إغلاق متصفح التبويب بهدم عرضه؛
  // غير التبويبات ترجع false لسلوك CEF الافتراضي.
  return shell_->BrowserDoClose(browser);
}
void ShellClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  DisableObjectFetch(browser);  // TEAM13-ADBLOCK
  shell_->BrowserClosed(browser->GetIdentifier());
}
void ShellClient::OnLoadingStateChange(CefRefPtr<CefBrowser> browser,
                                       bool is_loading, bool, bool) {
  shell_->LoadingStateChanged(browser->GetIdentifier(), is_loading);
}
void ShellClient::OnLoadEnd(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame, int status) {
  if (!frame->IsMain()) return;
  if (status < 400) shell_->HttpsFallbackFor(browser->GetIdentifier(), false);
  shell_->LoadEnded(browser->GetIdentifier(), frame->GetURL().ToString(),
                    status);
}
void ShellClient::OnAddressChange(CefRefPtr<CefBrowser> browser,
                                  CefRefPtr<CefFrame> frame,
                                  const CefString& url) {
  if (!frame->IsMain()) return;
  shell_->AddressChanged(browser->GetIdentifier(), url.ToString());
}
void ShellClient::OnTitleChange(CefRefPtr<CefBrowser> browser,
                                const CefString& title) {
  shell_->TitleChanged(browser->GetIdentifier(), title.ToString());
}
void ShellClient::OnFaviconURLChange(CefRefPtr<CefBrowser> browser,
                                     const std::vector<CefString>& icon_urls) {
  std::vector<std::string> urls;
  for (auto& u : icon_urls) urls.push_back(u.ToString());
  shell_->FaviconUrlsChanged(browser->GetIdentifier(), urls);
}
bool ShellClient::OnPreKeyEvent(CefRefPtr<CefBrowser>,
                                const CefKeyEvent& event, CefEventHandle,
                                bool* is_keyboard_shortcut) {
  if (event.type != KEYEVENT_RAWKEYDOWN) return false;
  // TEAM14: Esc يغلق القائمة الداكنة وتركيزه في الصفحة
  // (قائمة سياق/تطبيق) ولا يصل الصفحة؛ بلا قائمة يمر
  // كما كان (إيقاف تحميل/خروج ملء شاشة).
  if (event.windows_key_code == 27 && shell_ && shell_->MenuOpen()) {
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell) {
                              shell->DismissDarkMenu("escape");
                            },
                            CefRefPtr<ShellWindow>(shell_)));
    if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
    return true;
  }
  bool ctrl = (event.modifiers & EVENTFLAG_CONTROL_DOWN) != 0;
  bool shift = (event.modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
  bool alt = (event.modifiers & EVENTFLAG_ALT_DOWN) != 0;
  // TEAM29: Alt+سهم رجوع/تقدم وتركيز المحتوى عندنا
  // صراحة (لا اعتماد على افتراضي Chromium وحده، ولا
  // يموت وتركيز الكروم عند أزراره كما قيس).
  if (alt && !ctrl &&
      (event.windows_key_code == 37 || event.windows_key_code == 39)) {
    bool back = event.windows_key_code == 37;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, bool b) {
                              shell->BackForward(b);
                            },
                            CefRefPtr<ShellWindow>(shell_), back));
    if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
    return true;
  }
  if (!ctrl || alt) return false;  // Ctrl+Alt يمضي للصفحة/النظام
  // إصلاح R-02: اختصاراتنا فقط تُبتلع؛ Ctrl+C/V/A/Z وغيرها
  // تمضي للصفحة (نسخ/لصق/تحديد/تراجع استعمال يومي).
  int vk = event.windows_key_code;
  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 'H' ||
              vk == 'J' || vk == 'U' || vk == 'S' || vk == 9 ||
              vk == 33 || vk == 34 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا ما له معنى عندنا:
  // Tab سابق، R قسرية، T استعادة، N خاصة، W إغلاق نافذة،
  // O إشارات، B شريط إشارات، I أدوات مطور، PageUp/Down نقل.
  if (shift) {
    ours = vk == 9 || vk == 'R' || vk == 'T' || vk == 'N' || vk == 'W' ||
           vk == 'O' || vk == 'B' || vk == 'I' || vk == 33 || vk == 34;
  }
  if (!ours) return false;
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, int v, bool c,
                             bool s) { shell->HandleShortcutKey(v, c, s); },
                          CefRefPtr<ShellWindow>(shell_), vk, ctrl, shift));
  if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
  return true;
}

// حقن مبكر قبل سكربتات الصفحة (مسار تجميل/scriptlets/farbling لاحقًا).

// TEAM12: دالة native لقناة محفظة الإطار نفسه.
// تُنشأ لكل سياق إطار حُقن فيه المزوّد وحده، وترسل
// رسالة عملية للمتصفح؛ نسبة الأصل عند المضيف من
// إطار الرسالة لا من وسائط الصفحة. صفحة تستدعيها
// مباشرة تطلب لنفسها فقط وبنفس موافقات المزوّد.

// TEAM13-ADBLOCK: حارس object/websocket في العارض بعد
// استنفاد آليات الشبكة المشروعة بقياس حي: مصافحة ws لا
// تصل OnBeforeResourceLoad ولا مصنع مخطط ws/wss ولا
// DevTools Fetch (يرفض resourceType=WebSocket ونمط
// رابط ws لا يعلّقها)، وobject/embed PDF يصلان
// RT_SUB_FRAME وDocument بلا Sec-Fetch-Dest عند
// النداءين (تُضاف لاحقًا في خدمة الشبكة). الحارس
// الأضيق الباقي: قبل سكربتات الصفحة في OnContextCreated
// يُلفّ منشئ WebSocket وعناصر object/embed وحدهما،
// والقرار متزامن من Rust الحي نفسه
// onyx_shields_decide_full بنوع websocket/object
// وإعداد موقع الإطار الرئيسي وفلاتر مجلد البروفايل
// (خاصة بمجلدها). المسموح يمر بالمنشئ/العنصر الأصلي
// بلا تعديل؛ المحجوب ws يأخذ مقبسًا ميتًا حقيقيًا
// (127.0.0.1:0) فيفشل error/close كما فشل شبكة،
// والمحجوب object/embed تُفرَّغ سمته قبل التحميل.
// حدود معلنة: عامل مخصص/خدمة لا سياق إطار لهما فلا
// حارس فيهما، واللفّ قابل للكشف من الصفحة، وredirect/
// removeparam لا يُطبَّقان على النوعين هنا.
// TEAM16: ترميز خرج القرار الكامل لحارس العارض
// (JSON بسيط: رمز/نوع/جسم redirect ب64/رابط معاد).
static std::string JsonEscapeForGuard(const std::string& s) {
  std::string out;
  for (unsigned char c : s) {
    if (c == '"' || c == '\\') {
      out += '\\';
      out += static_cast<char>(c);
    } else if (c < 0x20) {
      char buf[8];
      std::snprintf(buf, sizeof(buf), "\\u%04x", c);
      out += buf;
    } else {
      out += static_cast<char>(c);
    }
  }
  return out;
}
static std::string Base64ForGuard(const char* data, size_t len) {
  static const char* table =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out;
  for (size_t i = 0; i < len; i += 3) {
    size_t n = std::min<size_t>(3, len - i);
    unsigned v = static_cast<unsigned char>(data[i]) << 16;
    if (n > 1) v |= static_cast<unsigned char>(data[i + 1]) << 8;
    if (n > 2) v |= static_cast<unsigned char>(data[i + 2]);
    out += table[(v >> 18) & 63];
    out += table[(v >> 12) & 63];
    out += n > 1 ? table[(v >> 6) & 63] : '=';
    out += n > 2 ? table[v & 63] : '=';
  }
  return out;
}

class ShieldsGuardHandler : public CefV8Handler {
 public:
  ShieldsGuardHandler(CefRefPtr<CefFrame> frame, std::string dir,
                      std::string first_party_url)
      : frame_(frame),
        dir_(std::move(dir)),
        first_party_url_(std::move(first_party_url)) {}
  // وسيطان (رابط،نوع) = عقد TEAM13: 1 محجوب/0 مسموح
  // لwebsocket/object. ثلاثة وسائط (رابط،نوع،طريقة)
  // = قرار TEAM16 الكامل JSON لfetch/XHR عامل مشترك:
  // code 0 مرور، 1 حجب (وأي فشل قرار: فشل مغلق)،
  // 2 redirect بجسم محلي، 3 removeparam برابط جديد.
  // البروفايل/المجلد والطرف الأول كما رُكّب الحارس
  // لإطار الصفحة (خاصة بمجلدها) ويعاد قراءته كل نداء
  // فيسري إطفاء Shields بعد بدء العامل.
  bool Execute(const CefString& name, CefRefPtr<CefV8Value>,
               const CefV8ValueList& arguments, CefRefPtr<CefV8Value>& retval,
               CefString& exception) override {
    if (name.ToString() != "__onyxShieldsGuardDecide") return false;
    bool full = arguments.size() == 3;
    retval = full ? CefV8Value::CreateString("{\"code\":1}")
                  : CefV8Value::CreateInt(0);
    if ((arguments.size() != 2 && !full) ||
        !arguments[0]->IsString() || !arguments[1]->IsString() ||
        (full && !arguments[2]->IsString()))
      return true;
    std::string url = arguments[0]->GetStringValue().ToString();
    std::string type = arguments[1]->GetStringValue().ToString();
    std::string method =
        full ? arguments[2]->GetStringValue().ToString() : "GET";
    bool type_ok = type == "websocket" || type == "object" ||
                   type == "xmlhttprequest";
    bool method_ok = !method.empty() && method.size() <= 16 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyz"
                         "ABCDEFGHIJKLMNOPQRSTUVWXYZ-") ==
                         std::string::npos;
    bool url_ok = url.size() <= 8192 &&
                  (url.rfind("http://", 0) == 0 ||
                   url.rfind("https://", 0) == 0 ||
                   url.rfind("ws://", 0) == 0 ||
                   url.rfind("wss://", 0) == 0);
    if (!type_ok || !method_ok || !url_ok) return true;
    std::string fp = first_party_url_;
    if (fp.rfind("http", 0) != 0) fp = url;
    onyx::Profile profile = onyx::LoadProfile(dir_);
    onyx::SiteShields site = profile.ForHost(onyx::HostOf(fp));
    if (!site.enabled) {
      if (full) retval = CefV8Value::CreateString("{\"code\":0}");
      return true;
    }
    std::string custom = CustomFiltersTextFor(dir_);
    std::vector<char> out(
        full ? std::max<size_t>(url.size() + 1, 1u << 20)
             : std::max<size_t>(url.size() + 1, 8192));
    char mime[128] = {0};
    char resource_name[256] = {0};
    int out_len = 0;
    int decision = onyx_shields_decide_full(
        url.c_str(), fp.c_str(), type.c_str(), site.ads, custom.c_str(),
        method.c_str(), 1, out.data(), static_cast<int>(out.size()),
        &out_len, mime, static_cast<int>(sizeof(mime)), resource_name,
        static_cast<int>(sizeof(resource_name)));
    auto note_blocked = [&]() {
      if (!frame_) return;
      auto message = CefProcessMessage::Create("onyx-shields-guard-blocked");
      message->GetArgumentList()->SetString(0, type);
      message->GetArgumentList()->SetString(1, url);
      frame_->SendProcessMessage(PID_BROWSER, message);
    };
    if (full && decision == 2 && out_len >= 0) {
      note_blocked();
      retval = CefV8Value::CreateString(
          "{\"code\":2,\"mime\":\"" + JsonEscapeForGuard(mime) +
          "\",\"name\":\"" + JsonEscapeForGuard(resource_name) +
          "\",\"body_b64\":\"" +
          Base64ForGuard(out.data(), static_cast<size_t>(out_len)) +
          "\"}");
      return true;
    }
    if (full && decision == 3 && out_len > 0) {
      retval = CefV8Value::CreateString(
          "{\"code\":3,\"rewrite\":\"" +
          JsonEscapeForGuard(
              std::string(out.data(), static_cast<size_t>(out_len))) +
          "\"}");
      return true;
    }
    if (decision != 1 && decision != 4 && decision != -2 &&
        !(full && decision < 0)) {
      if (decision < 0)
        Log("SHIELDS_DECISION_FAILED",
            "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
      if (full) retval = CefV8Value::CreateString("{\"code\":0}");
      return true;
    }
    if (decision < 0)
      Log("SHIELDS_DECISION_FAILED",
          "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
    if (decision == 4)
      Log("REDIRECT_RESOURCE_UNKNOWN",
          std::string(resource_name) + " " + SafeUrlForLog(url) +
              " via=renderer-guard");
    note_blocked();
    if (!full) retval = CefV8Value::CreateInt(1);
    return true;
  }

 private:
  CefRefPtr<CefFrame> frame_;
  std::string dir_;
  std::string first_party_url_;
  IMPLEMENT_REFCOUNTING(ShieldsGuardHandler);
};

class WalletNativeHandler : public CefV8Handler {
 public:
  explicit WalletNativeHandler(CefRefPtr<CefFrame> frame) : frame_(frame) {}
  bool Execute(const CefString& name, CefRefPtr<CefV8Value>,
               const CefV8ValueList& arguments, CefRefPtr<CefV8Value>& retval,
               CefString& exception) override {
    if (name.ToString() != "__onyxWalletNativeRequest") return false;
    if (arguments.size() != 3 || !arguments[0]->IsString() ||
        !arguments[1]->IsString() || !arguments[2]->IsString()) {
      exception = "invalid wallet request";
      return true;
    }
    std::string params = arguments[2]->GetStringValue().ToString();
    if (params.size() > 65536) {
      exception = "wallet params too large";
      return true;
    }
    auto message = CefProcessMessage::Create("onyx-wallet-native-request");
    auto args = message->GetArgumentList();
    args->SetString(0, arguments[0]->GetStringValue());
    args->SetString(1, arguments[1]->GetStringValue());
    args->SetString(2, params);
    if (frame_) frame_->SendProcessMessage(PID_BROWSER, message);
    retval = CefV8Value::CreateBool(true);
    return true;
  }

 private:
  CefRefPtr<CefFrame> frame_;
  IMPLEMENT_REFCOUNTING(WalletNativeHandler);
};

class Stage1RenderHandler : public CefRenderProcessHandler {
 public:
  // TEAM28: موجّه جسر كروم الويب؛ يُسجَّل cefQuery في
  // صفحة الكروم وحدها (data: بعنوان كود عبد الله)،
  // والمضيف يرفض أي متصفح غير متصفح الكروم أصلًا.
  CefRefPtr<CefMessageRouterRendererSide> ChromeRouter() {
    if (!chrome_router_)
      chrome_router_ = CefMessageRouterRendererSide::Create(
          CefMessageRouterConfig());
    return chrome_router_;
  }
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser,
                                CefRefPtr<CefFrame> frame,
                                CefProcessId source,
                                CefRefPtr<CefProcessMessage> message) override {
    if (chrome_router_ &&
        chrome_router_->OnProcessMessageReceived(browser, frame, source,
                                                 message))
      return true;
    if (message->GetName() == "onyx-private-browser") {
      auto args = message->GetArgumentList();
      private_browsers_.insert(args->GetInt(0));
      // TEAM8-TF04: بروفايل الخاصة لكل متصفح على حدة؛
      // نوافذ خاصة متعددة لا تتشارك مجلدًا واحدًا.
      if (args->GetSize() > 1)
        private_dirs_[args->GetInt(0)] = args->GetString(1).ToString();
      return true;
    }
    if (message->GetName() == "onyx-tab-state" ||
        message->GetName() == "onyx-tab-state-sub") {
      // قياس تعليق (S6-06/TABR-03): صوت مشغّل فعلًا أو
      // نموذج عدّله المستخدم ولم يُرسل، في الإطار
      // الرئيسي وكل إطار فرعي (عبر الأصل في عارضه).
      // قراءة DOM فقط، بلا محتوى يغادر العارض.
      bool is_sub = message->GetName() == "onyx-tab-state-sub";
      int nonce = message->GetArgumentList()->GetSize() > 0
                      ? message->GetArgumentList()->GetInt(0)
                      : 0;
      int audible = 0, unsaved = 0;
      double scroll_x = 0.0, scroll_y = 0.0, measured_wall_ms = 0.0;
      std::string href;
      if (frame && (is_sub || frame->IsMain())) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          // HARD-14/TABR-03: إطارات نفس الأصل هنا، وعبر
          // الأصل برسائل إطارها، وcontentEditable غير
          // فارغ (محرَّر ثم فقد التركيز لا يُميَّز عن
          // مسودة محمّلة فالحماية محافظة)، وWebAudio
          // بسياق running متتبَّع من إنشاء السياق،
          // وmediaSession playing. مستمع input المبكر
          // يعلّم التحرير الفعلي قبل أول قياس.
          const char* js =
              "(function(){try{var a=0,u=0,docs=[];"
              "function collect(d){if(!d||docs.indexOf(d)>=0)return;"
              "docs.push(d);if(!d.__onyxDirtyHook){d.__onyxDirtyHook=1;"
              "d.addEventListener('input',function(e){"
              "if(e.isTrusted)d.__onyxDirty=1},true)}"
              "d.querySelectorAll('iframe,frame').forEach(function(f){"
              "try{collect(f.contentDocument)}catch(e){}})}"
              "collect(document);"
              "docs.forEach(function(d){if(d.__onyxDirty)u=1;"
              "d.querySelectorAll('video,audio').forEach(function(m){"
              "if(!m.paused&&!m.ended&&m.readyState>2&&!m.muted&&"
              "m.volume>0)a=1});"
              "d.querySelectorAll('input,textarea,select')"
              ".forEach(function(el){var t=(el.type||'').toLowerCase();"
              "if(t=='hidden'||t=='submit'||t=='button')return;"
              "if(t=='password'){if(el.value&&"
              "(el.value!==el.defaultValue||d.activeElement===el))u=1;"
              "return}"
              "if(el.tagName=='SELECT'){if(el.selectedIndex!="
              "[...el.options].findIndex(function(o){"
              "return o.defaultSelected}))u=1}"
              "else if(el.type=='checkbox'||el.type=='radio')"
              "{if(el.checked!==el.defaultChecked)u=1}"
              "else if(el.value!==el.defaultValue)u=1});"
              "d.querySelectorAll('[contenteditable]')"
              ".forEach(function(el){if(el.isContentEditable&&"
              "el.textContent.trim())u=1});"
              "var w=d.defaultView;"
              "if(w&&(w.__onyxAudioCtxs||[]).some(function(c){"
              "return c.state=='running'}))a=1;"
              "try{if(w&&w.navigator.mediaSession&&"
              "w.navigator.mediaSession.playbackState=='playing')"
              "a=1}catch(e){}});"
              // TABSTATE: تمرير النافذة وhref للمطابقة عند
              // المضيف؛ لا محتوى نموذج يغادر العارض.
              "return a+','+u+','+(window.scrollX||0)+','+"
              "(window.scrollY||0)+','+Date.now()+'\\n'+location.href}"
              "catch(e){return '0,1,0,0,'+Date.now()+'\\n'+"
              "location.href}})()";
          bool ok = context->Eval(js, frame->GetURL(), 0, retval, exception);
          if (ok && retval && retval->IsString()) {
            std::string v = retval->GetStringValue().ToString();
            audible = v.rfind("1,", 0) == 0 ? 1 : 0;
            unsaved = v.size() >= 3 && v[2] == '1' ? 1 : 0;
            size_t nl = v.find('\n');
            std::string nums = v.substr(0, nl);
            if (nl != std::string::npos) href = v.substr(nl + 1);
            int parsed_a = 0, parsed_u = 0;
            if (std::sscanf(nums.c_str(), "%d,%d,%lf,%lf,%lf", &parsed_a,
                            &parsed_u, &scroll_x, &scroll_y,
                            &measured_wall_ms) < 5) {
              scroll_x = 0.0;
              scroll_y = 0.0;
              measured_wall_ms = 0.0;
            }
          }
          context->Exit();
        }
      }
      // TABR-03: فشل Eval/غياب سياق لا يسقط الاحتياط
      // الآمن: غير محفوظ=1 وhref من الإطار نفسه وختم
      // الآن، فيقبله المضيف حمايةً لا قياسًا فارغًا.
      if (href.empty() && frame) {
        href = frame->GetURL().ToString();
        unsaved = 1;
        measured_wall_ms =
            std::chrono::duration<double, std::milli>(
                std::chrono::system_clock::now().time_since_epoch())
                .count();
      }
      if (is_sub) {
        auto reply =
            CefProcessMessage::Create("onyx-tab-state-sub-result");
        reply->GetArgumentList()->SetInt(0, audible);
        reply->GetArgumentList()->SetInt(1, unsaved);
        reply->GetArgumentList()->SetInt(2, nonce);
        frame->SendProcessMessage(PID_BROWSER, reply);
        return true;
      }
      auto reply = CefProcessMessage::Create("onyx-tab-state-result");
      reply->GetArgumentList()->SetInt(0, audible);
      reply->GetArgumentList()->SetInt(1, unsaved);
      reply->GetArgumentList()->SetDouble(2, scroll_x);
      reply->GetArgumentList()->SetDouble(3, scroll_y);
      reply->GetArgumentList()->SetString(4, href);
      reply->GetArgumentList()->SetDouble(5, measured_wall_ms);
      reply->GetArgumentList()->SetInt(6, nonce);
      frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    if (message->GetName() == "onyx-test-click-form") {
      // REGR-06: زر نموذج بقيمة action المطلوبة في
      // صفحة داخلية؛ إرجاع مركز مستطيله بعد تمريره
      // للعرض، والنقر نفسه من المضيف موثوقًا.
      std::string wanted =
          message->GetArgumentList()->GetString(0).ToString();
      int cx = -1, cy = -1;
      if (frame && frame->IsMain() &&
          (frame->GetURL().ToString().rfind("onyx://", 0) == 0 ||
           frame->GetURL().ToString().rfind("data:", 0) == 0) &&
          wanted.find_first_not_of(
              "abcdefghijklmnopqrstuvwxyz-") == std::string::npos) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          std::string js =
              "(function(){try{var i=document.querySelector("
              "\"input[name=action][value='" + wanted + "']\");"
              "if(!i||!i.form)return '-1,-1';"
              "var b=i.form.querySelector('button');"
              "if(!b)return '-1,-1';"
              "b.scrollIntoView({block:'center'});"
              "var r=b.getBoundingClientRect();"
              "return Math.round(r.left+r.width/2)+','+"
              "Math.round(r.top+r.height/2)}"
              "catch(e){return '-1,-1'}})()";
          if (context->Eval(js, frame->GetURL(), 0, retval,
                            exception) &&
              retval && retval->IsString())
            std::sscanf(retval->GetStringValue().ToString().c_str(),
                        "%d,%d", &cx, &cy);
          context->Exit();
        }
      }
      auto reply = CefProcessMessage::Create("onyx-test-click-rect");
      reply->GetArgumentList()->SetInt(0, cx);
      reply->GetArgumentList()->SetInt(1, cy);
      if (frame) frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    if (message->GetName() == "onyx-extract") {
      // استخراج HTML الصفحة بطلب مستخدم من القائمة فقط؛
      // صفحة الويب لا تملك قناة رسائل عملية أصلًا.
      auto args = message->GetArgumentList();
      std::string kind = args->GetString(0).ToString();
      int nonce = args->GetInt(1);
      std::string payload;
      if (frame && frame->IsMain()) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          // S7-01: media-state يقرأ عنصر الوسائط في مشغل
          // Playlist الداخلي؛ src بلا query حتى لا يتسرب
          // رابط موقّع إلى السجل.
          const char* js =
              kind == "media-state"
                  ? "(function(){try{var m=document.querySelector("
                    "'video,audio');if(!m)return 'none';"
                    "return m.tagName.toLowerCase()+' t='+"
                    "m.currentTime.toFixed(2)+' paused='+(m.paused?1:0)+"
                    "' muted='+(m.muted?1:0)+"
                    "' ready='+m.readyState+' dur='+"
                    "(isFinite(m.duration)?m.duration.toFixed(2):'-1')+"
                    "' err='+(m.error?m.error.code:0)+' src='+"
                    "String(m.currentSrc||'').split('?')[0]}"
                    "catch(e){return 'error'}})()"
                  : kind == "scroll-state"
                  ? "(function(){try{return 'x='+"
                    "(window.scrollX||0).toFixed(1)+' y='+"
                    "(window.scrollY||0).toFixed(1)+' path='+"
                    "location.pathname}catch(e){return 'error'}})()"
                  : "(function(){try{return document.documentElement?"
                    "document.documentElement.outerHTML:''}"
                    "catch(e){return ''}})()";
          bool ok = context->Eval(js, frame->GetURL(), 0, retval, exception);
          if (ok && retval && retval->IsString())
            payload = retval->GetStringValue().ToString();
          context->Exit();
        }
      }
      if (payload.size() > (3u << 20)) payload.resize(3u << 20);
      auto reply = CefProcessMessage::Create("onyx-extract-result");
      reply->GetArgumentList()->SetString(0, kind);
      reply->GetArgumentList()->SetInt(1, nonce);
      reply->GetArgumentList()->SetString(2, payload);
      frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    return false;
  }
  void OnBrowserCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefDictionaryValue> extra_info) override {
    // SUSPENDMEM: نوع المتصفح من extra_info المضيف وحده.
    if (browser && extra_info &&
        extra_info->HasKey("onyx_browser_kind")) {
      std::string kind =
          extra_info->GetString("onyx_browser_kind").ToString();
      if (kind == "tab" || kind == "chrome" || kind == "popup") {
        browser_kinds_[browser->GetIdentifier()] = kind;
        ReportRendererIdentity(browser, browser->GetMainFrame());
      }
    }
    // TEAM8-TF04: تسجيل بروفايل الخاصة قبل أي سياق.
    if (browser && extra_info && extra_info->HasKey("onyx_private_dir")) {
      private_browsers_.insert(browser->GetIdentifier());
      private_dirs_[browser->GetIdentifier()] =
          extra_info->GetString("onyx_private_dir").ToString();
      Log("PRIVATE_BROWSER_REGISTERED",
          "id=" + std::to_string(browser->GetIdentifier()) + " source=extra-info");
    }
  }
  void OnBrowserDestroyed(CefRefPtr<CefBrowser> browser) override {
    // TEAM8-TF04: لا بقاء لمجلد خاصة بعد موت متصفحها
    // في العارض (معرّف معاد استعماله لا يرث بروفايلًا).
    if (browser) {
      private_browsers_.erase(browser->GetIdentifier());
      private_dirs_.erase(browser->GetIdentifier());
      browser_kinds_.erase(browser->GetIdentifier());
      identity_reported_.erase(browser->GetIdentifier());
    }
  }
  void OnContextCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefFrame> frame,
                        CefRefPtr<CefV8Context> context) override {
    if (frame && frame->IsMain())
      ReportRendererIdentity(browser, frame);  // SUSPENDMEM
    {
      std::string u = frame->GetURL().ToString();
      if (frame->IsMain() && u.rfind("data:text/html", 0) == 0 &&
          (u.find("Browser%20Chrome") != std::string::npos ||
           u.find("ONYX_DL_PANEL") != std::string::npos))
        ChromeRouter()->OnContextCreated(browser, frame, context);
    }
    CefRefPtr<CefV8Value> global = context->GetGlobal();
    global->SetValue("__onyx_early",
                     CefV8Value::CreateString("onyx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    global->SetValue("__onyx_ctx", CefV8Value::CreateString("ctx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    std::string url = frame->GetURL().ToString();
    // إطار فرعي about:blank: CEF يعيد استعمال سياقه
    // عند تنقل نفس الأصل (أثبته الحي: لا سياق http
    // ثانٍ)، فنحقن المحفظة فيه بأصل أبيه الموروث
    // وحده؛ تنقل عبر الأصل سياق/عملية جديدة بلا
    // مزوّد. بقية الحقن لا تسري على about:blank.
    // TEAM13: srcdoc يرث أصل الأب كـabout:blank؛ كان
    // بلا مزوّد رغم نفس الأصل (Brave يحقن بقاعدة
    // CanCreateProviders على الأصل الموروث).
    bool inherited_sub =
        !frame->IsMain() && (url == "about:blank" || url == "about:srcdoc");
    if (url.rfind("http", 0) != 0 && !inherited_sub) return;
    // TABR-03: خطاف قياس مبكر قبل سكربتات الصفحة في كل
    // إطار (رئيسي وفرعي عبر الأصل): تحرير فعلي موثوق
    // يعلّم المستند، وسياقات WebAudio تُتتبَّع من
    // إنشائها. بلا محتوى وبلا تغيير سلوك الصفحة؛
    // عبث الصفحة به يضر حمايتها هي فقط.
    frame->ExecuteJavaScript(
        "(function(){try{if(!document.__onyxDirtyHook){"
        "document.__onyxDirtyHook=1;"
        "document.addEventListener('input',function(e){"
        "if(e.isTrusted)document.__onyxDirty=1},true)}"
        "if(!window.__onyxAudioHook){window.__onyxAudioHook=1;"
        "window.__onyxAudioCtxs=[];"
        "['AudioContext','webkitAudioContext'].forEach(function(n){"
        "var Orig=window[n];if(!Orig)return;"
        "function Wrapped(){var c=new Orig(...arguments);"
        "window.__onyxAudioCtxs.push(c);return c}"
        "Wrapped.prototype=Orig.prototype;"
        "try{window[n]=Wrapped}catch(e){}})}}catch(e){}})()",
        url, 0);
    // خاصة: لا إضافات (افتراض Brave). العلم يصل برسالة
    // عملية من المتصفح؛ لا استدعاء واجهات متصفح من العارض.
    bool is_private_ctx =
        frame->GetBrowser() &&
        private_browsers_.count(frame->GetBrowser()->GetIdentifier()) > 0;
    // البروفايل يُقرأ من القرص هنا حتى تسري تبديلات اللوحة
    // على الصفحات الجديدة بلا إعادة تشغيل.
    // TEAM8-TF04: خاصة تقرأ بروفايلها هي (استثناءات
    // وفلاتر وGPC الخاصة)، لا ONYX_PROFILE_DIR العادية.
    // مجلد خاص مجهول (رسالة لم تصل) = رفض مغلق معلن،
    // لا رجوع صامت لبروفايل العادية.
    std::string dir;
    if (is_private_ctx) {
      auto it = private_dirs_.find(frame->GetBrowser()->GetIdentifier());
      if (it == private_dirs_.end() || it->second.empty()) {
        Log("INJECTION_PRIVATE_PROFILE_UNKNOWN", onyx::HostOf(url));
        return;
      }
      dir = it->second;
    } else {
#ifdef _WIN32
      {
        const char* local = std::getenv("LOCALAPPDATA");
        dir = onyx_win::NormalizeSlashes(
                  local ? local : "C:/Users/Default/AppData/Local") +
              "/ONYX/ONYX-RUST/User Data";
      }
#else
      dir = "/tmp/onyx-rust-profile";
#endif
      if (const char* env = std::getenv("ONYX_PROFILE_DIR"); env && *env)
        dir = env;
      else if (auto cmd = CefCommandLine::GetGlobalCommandLine();
               cmd && cmd->HasSwitch("onyx-profile-dir"))
        dir = cmd->GetSwitchValue("onyx-profile-dir").ToString();
    }
    onyx::Profile profile = onyx::LoadProfile(dir);
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = profile.ForHost(host);
    // TEAM12: حقن مزوّد محفظة ONYX RUST Wallet
    // (EIP-1193/6963) قبل سكربتات الصفحة والإضافات
    // بقاعدة Brave للإطارات: رئيسي أو فرعي نفس
    // الأصل عن الرئيسي الأعلى وحده، لا عبر الأصل
    // ولا مبهم sandbox ولا خاصة. قرار Rust، وقناة
    // native تُركَّب مع الحقن وحده قبل سكربت المزوّد.
    {
      // أصل الرئيسي الأعلى من ancestorOrigins في
      // سياق الإطار نفسه (مقابل
      // IsCrossOriginToOutermostMainFrame عند Brave)؛
      // سلسلة GetParent عبر الأصل لا تعطي رابطًا
      // موثوقًا في عارض معزول. فشل القراءة مع إطار
      // فرعي = أصل رئيسي مجهول يرفضه Rust مغلقًا.
      std::string main_frame_url = frame->IsMain() ? url : "";
      bool opaque_origin = false;
      {
        context->Enter();
        CefRefPtr<CefV8Value> retval;
        CefRefPtr<CefV8Exception> exception;
        // إطار فرعي لا يصل لأبيه رغم تطابق الأصل
        // الظاهر = مبهم sandbox في هذا المحرك
        // (location.origin لا يصير null هنا، أثبته
        // الحي؛ وframeElement نفسه متذبذب التوقيت
        // عند إنشاء السياق)؛ رفض مغلق أشد من Brave
        // قليلًا في عشّ عبر-أصل وسيط، موثق TEAM12.
        const char* probe =
            "location.origin+'\\n'+(location.ancestorOrigins.length?"
            "location.ancestorOrigins[location.ancestorOrigins.length-1]"
            ":location.origin)+'\\n'+(function(){try{"
            "return parent.location.href?'fe':'nofe'}"
            "catch(e){return 'nofe'}})()";
        if (context->Eval(probe, url, 0, retval, exception) && retval &&
            retval->IsString()) {
          std::string value = retval->GetStringValue().ToString();
          size_t nl = value.find('\n');
          size_t nl2 =
              nl == std::string::npos ? nl : value.find('\n', nl + 1);
          // about:blank: أصل موروث null وحده علامة
          // sandbox؛ وصول الأب متذبذب توقيتًا هنا.
          opaque_origin = value.substr(0, nl) == "null" ||
                          (!inherited_sub && !frame->IsMain() &&
                           nl2 != std::string::npos &&
                           value.substr(nl2 + 1) == "nofe" &&
                           value.substr(0, nl) ==
                               value.substr(nl + 1, nl2 - nl - 1));
          if (nl != std::string::npos && !frame->IsMain())
            main_frame_url = value.substr(nl + 1, nl2 - nl - 1);
          if (inherited_sub) {
            // about:blank نفس الأصل: origin null عند
            // إنشاء السياق في هذا المحرك (أثبته الحي)،
            // لكن frameElement بلا sandbox وأصل الأب
            // قابل للقراءة؛ sandbox الحقيقي له سمة
            // sandbox أو أب غير قابل للوصول. فشل أي
            // قراءة = مبهم مغلق.
            CefRefPtr<CefV8Value> rv2;
            CefRefPtr<CefV8Exception> ex2;
            const char* probe2 =
                "(function(){var fe=null;try{fe=window.frameElement}"
                "catch(e){}var sb='nofe';try{sb=fe?String(fe.getAttribute"
                "('sandbox')):'nofe'}catch(e){sb='err'}var po='err';"
                "try{po=parent.location.origin}catch(e){}"
                "return sb+'|'+po})()";
            opaque_origin = true;
            if (context->Eval(probe2, url, 0, rv2, ex2) && rv2 &&
                rv2->IsString()) {
              std::string v2 = rv2->GetStringValue().ToString();
              size_t bar = v2.find('|');
              if (bar != std::string::npos &&
                  v2.substr(0, bar) == "null" &&
                  v2.substr(bar + 1).rfind("http", 0) == 0) {
                opaque_origin = false;
                url = v2.substr(bar + 1) + "/";
                if (main_frame_url.empty() || main_frame_url == "null")
                  main_frame_url = url;
              }
            }
          }
          if (inherited_sub && nl != std::string::npos &&
              value.substr(0, nl) != "null")
            url = value.substr(0, nl) + "/";
        }
        context->Exit();
      }
      char meta_buf[512];
      long long js_len = 0;
      int status = 0;
      char* raw = onyx_wallet_provider_js2(
          dir.c_str(), url.c_str(), frame->IsMain() ? 1 : 0,
          main_frame_url.c_str(), is_private_ctx ? 1 : 0,
          opaque_origin ? 1 : 0, &js_len, meta_buf, sizeof(meta_buf),
          &status);
      auto kv = ParseTsvMeta(meta_buf);
      if (raw && js_len > 0) {
        global->SetValue(
            "__onyxWalletNativeRequest",
            CefV8Value::CreateFunction("__onyxWalletNativeRequest",
                                       new WalletNativeHandler(frame)),
            static_cast<cef_v8_propertyattribute_t>(
                V8_PROPERTY_ATTRIBUTE_READONLY |
                V8_PROPERTY_ATTRIBUTE_DONTENUM |
                V8_PROPERTY_ATTRIBUTE_DONTDELETE));
        // تنفيذ متزامن في السياق نفسه قبل سكربتات
        // الصفحة (كما تثبيت Brave في V8 context)؛
        // ExecuteJavaScript غير المتزامن سباقٌ مع
        // سكربت إطار فرعي سريع (تذبذب حي TEAM12).
        {
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          context->Enter();
          bool ok = context->Eval(
              std::string(raw, static_cast<size_t>(js_len)), url, 0,
              retval, exception);
          context->Exit();
          if (!ok)
            Log("WALLET_PROVIDER_EVAL_FAILED", host);
        }
        Log("WALLET_PROVIDER_INJECTED",
            kv["origin"] + " gate=" + kv["gate"] +
                (frame->IsMain()
                     ? " frame=main"
                     : " frame=subframe main=" + OriginOf(main_frame_url)));
      } else if (!is_private_ctx && frame->IsMain() &&
                 kv["reason"] != "wallet-origin-not-secure") {
        Log("WALLET_PROVIDER_NOT_INJECTED",
            host + " reason=" + kv["reason"]);
      } else if (!is_private_ctx && !frame->IsMain()) {
        // تشخيص قرار فرعي: مضيف/رئيسي/سبب فقط.
        Log("WALLET_SUBFRAME_NOT_INJECTED",
            host + " main=" + OriginOf(main_frame_url) +
                " reason=" + kv["reason"] +
                (opaque_origin ? " opaque=1" : " opaque=0"));
      }

      // TEAM13-ADBLOCK: تركيب الحارس متزامنًا قبل
      // سكربتات الصفحة (ExecuteJavaScript سباق) حين
      // Shields موقع الإطار أو الرئيسي مفعلة؛ القرار
      // نفسه يعيد قراءة البروفايل عند كل نداء.
      {
        onyx::SiteShields main_site =
            main_frame_url.rfind("http", 0) == 0
                ? profile.ForHost(onyx::HostOf(main_frame_url))
                : site;
        if (site.enabled || main_site.enabled) {
          global->SetValue(
              "__onyxShieldsGuardDecide",
              CefV8Value::CreateFunction(
                  "__onyxShieldsGuardDecide",
                  new ShieldsGuardHandler(frame, dir, main_frame_url)),
              V8_PROPERTY_ATTRIBUTE_DONTENUM);
          std::string guard_js = R"JS((function(){try{
var decide=window.__onyxShieldsGuardDecide;
try{delete window.__onyxShieldsGuardDecide;}catch(e){}
if(!decide||window.__onyxShieldsGuard)return;
Object.defineProperty(window,'__onyxShieldsGuard',{value:1});
var NativeWS=window.WebSocket;
if(NativeWS){
  function GuardedWebSocket(url,protocols){
    var abs=null;
    try{abs=new URL(String(url),location.href).href;}catch(e){}
    if(abs&&/^wss?:/i.test(abs)){
      var blocked=0;
      try{blocked=decide(abs,'websocket');}catch(e){}
      if(blocked){
        return protocols===undefined
          ?new NativeWS('ws://127.0.0.1:0/onyx-blocked')
          :new NativeWS('ws://127.0.0.1:0/onyx-blocked',protocols);
      }
    }
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  GuardedWebSocket.prototype=NativeWS.prototype;
  ['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k){
    try{Object.defineProperty(GuardedWebSocket,k,{value:NativeWS[k]});}
    catch(e){}
  });
  try{window.WebSocket=GuardedWebSocket;}catch(e){}
}
function wrapSetter(proto,prop){
  try{
    var desc=Object.getOwnPropertyDescriptor(proto,prop);
    if(!desc||!desc.set||!desc.configurable)return;
    Object.defineProperty(proto,prop,{
      configurable:true,enumerable:desc.enumerable,get:desc.get,
      set:function(v){
        try{
          var abs=new URL(String(v),location.href).href;
          if(/^https?:/i.test(abs)&&decide(abs,'object')){
            desc.set.call(this,'');return;
          }
        }catch(e){}
        desc.set.call(this,v);
      }});
  }catch(e){}
}
if(window.HTMLObjectElement)
  wrapSetter(HTMLObjectElement.prototype,'data');
if(window.HTMLEmbedElement)
  wrapSetter(HTMLEmbedElement.prototype,'src');
var origSetAttr=Element.prototype.setAttribute;
Element.prototype.setAttribute=function(name,value){
  try{
    var n=String(name).toLowerCase();
    if((this.tagName==='OBJECT'&&n==='data')||
       (this.tagName==='EMBED'&&n==='src')){
      var abs=new URL(String(value),location.href).href;
      if(/^https?:/i.test(abs)&&decide(abs,'object'))
        return origSetAttr.call(this,name,'');
    }
  }catch(e){}
  return origSetAttr.apply(this,arguments);
};
// TEAM15/TEAM16: مستمع قرار عامل مشترك عبر
// BroadcastChannel نفس الأصل برمز بروفايل لا
// يعرفه كود الموقع؛ الرد بقرار Rust نفسه ويُعدّ
// حجبًا كحجب صفحة. websocket رد ثنائي كما كان،
// وxmlhttprequest قرار كامل (حجب/redirect بجسم
// محلي/removeparam) وطريقة الطلب الحقيقية؛ أي
// خطأ تحليل/قرار ردّه حجب مغلق. بلا رمز لا مستمع.
try{
  var wsToken='__WS_TOKEN__';
  if(wsToken.length===32){
    var bc=new BroadcastChannel('onyx-ws-decide-'+wsToken);
    bc.onmessage=function(e){
      var d=e.data;
      if(!d||d.t!==wsToken||!d.id||!d.url)return;
      var reply={t:wsToken,id:d.id,blocked:1};
      try{
        if(d.type==='xmlhttprequest'){
          var method=(typeof d.method==='string'&&
            /^[A-Za-z-]{1,16}$/.test(d.method))?d.method:'GET';
          var raw=decide(String(d.url),'xmlhttprequest',method);
          var dec=(typeof raw==='string')?JSON.parse(raw):null;
          if(dec&&dec.code===0){
            reply.blocked=0;
          }else if(dec&&dec.code===3&&dec.rewrite){
            reply.blocked=0;reply.rewrite=String(dec.rewrite);
          }else if(dec&&dec.code===2){
            var bin=atob(dec.body_b64||'');
            var bytes=new Uint8Array(bin.length);
            for(var i=0;i<bin.length;i++)
              bytes[i]=bin.charCodeAt(i);
            reply.blocked=0;
            reply.redirectMime=String(dec.mime||'');
            reply.redirectBody=bytes.buffer;
          }
        }else{
          reply.blocked=decide(String(d.url),'websocket')?1:0;
        }
      }catch(err){reply={t:wsToken,id:d.id,blocked:1};}
      bc.postMessage(reply);
    };
  }
}catch(e){}
}catch(e){}})())JS";
          {
            std::string ws_token = ReadWsDecideToken(dir);
            size_t tp = guard_js.find("__WS_TOKEN__");
            if (tp != std::string::npos)
              guard_js.replace(tp, 12, ws_token);
          }
          CefRefPtr<CefV8Value> guard_retval;
          CefRefPtr<CefV8Exception> guard_exception;
          context->Enter();
          bool guard_ok =
              context->Eval(guard_js, url, 0, guard_retval, guard_exception);
          context->Exit();
          Log(guard_ok ? "SHIELDS_GUARD_INSTALLED"
                       : "SHIELDS_GUARD_FAILED",
              host + (frame->IsMain() ? " frame=main" : " frame=sub"));
        }
      }
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    }
    if (inherited_sub) return;
    if (!site.enabled) {
      static thread_local std::vector<char> ext_buf2(1 << 20);
      int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                      dir.c_str(), url.c_str(),
                                      frame->IsMain() ? 1 : 0, ext_buf2.data(),
                                      static_cast<int>(ext_buf2.size()));
      if (en > 0)
        frame->ExecuteJavaScript(std::string(ext_buf2.data(), en), url, 0);
      return;
    }
    std::ifstream fin(dir + "/filters.txt");
    std::string custom = fin ? std::string((std::istreambuf_iterator<char>(fin)),
                                           std::istreambuf_iterator<char>())
                             : "";
    // TEAM7-INTEGRATION: الحقن عبر LinkRuntime بإعدادات
    // موقع محسومة ثلاثية التجميل بصيغة تسلسل Rust،
    // وفلاتر المستخدم تُزامن قبل الحقن فلا تضيع،
    // وglobals تجميل الكريت تسبق حقن Shields. موقع
    // Shields مطفأة تخطيناه أعلاه كليًا كما كان (لا
    // حقن إطلاقًا)، وحارس التكامل الثاني يرجع فارغًا.
    // TEAM8-TF05: خرج ديناميكي بدل بفر 64KiB الذي كان
    // يلغي الحقن كله صامتًا مع فلاتر مستخدم كبيرة؛
    // الفشل (فوق سقف 64MiB/تخصيص) معلن بسجل صريح.
    static thread_local char meta_buf[256];
    std::string site_fields = onyx::SerializeSiteShields(site);
    long long js_len = 0;
    int status = 0;
    char* raw = onyx_link_navigation_alloc(
        host.c_str(), url.c_str(), site_fields.c_str(),
        profile.shields_default ? 1 : 0, profile.gpc ? 1 : 0, -1,
        custom.c_str(), &js_len, meta_buf, sizeof(meta_buf), &status);
    if (!raw || js_len < 0) {
      Log("INJECTION_FFI_FAILED",
          host + " code=" + std::to_string(status));
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    } else {
      if (js_len > 0)
        frame->ExecuteJavaScript(
            std::string(raw, static_cast<size_t>(js_len)), url, 0);
      onyx_link_free(raw, js_len);
      Log("LINK_NAVIGATION",
          host + " meta=" + std::string(meta_buf) +
              (is_private_ctx ? " private=1" : ""));
    }
    // إضافات unpacked مفعلة: content scripts مطابقة فقط
    // (لا background/chrome.* على CEF Alloy — عائق موثق).
    static thread_local std::vector<char> ext_buf(1 << 20);
    int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                    dir.c_str(), url.c_str(),
                                    frame->IsMain() ? 1 : 0, ext_buf.data(),
                                    static_cast<int>(ext_buf.size()));
    if (en > 0)
      frame->ExecuteJavaScript(std::string(ext_buf.data(), en), url, 0);
  }

  void OnContextReleased(CefRefPtr<CefBrowser> browser,
                         CefRefPtr<CefFrame> frame,
                         CefRefPtr<CefV8Context> context) override {
    if (chrome_router_)
      chrome_router_->OnContextReleased(browser, frame, context);
  }

 private:
  CefRefPtr<CefMessageRouterRendererSide> chrome_router_;
  std::set<int> private_browsers_;
  std::map<int, std::string> private_dirs_;
  // SUSPENDMEM: نوع كل متصفح في هذه العملية كما زرعه
  // المضيف، ومن بُلّغت هويته من هذه العملية (مرة واحدة؛
  // عملية عارض جديدة لتنقّل عبر موقع تبلّغ من جديد لأن
  // معالجها نسخة جديدة).
  std::map<int, std::string> browser_kinds_;
  std::set<int> identity_reported_;
  void ReportRendererIdentity(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame) {
    if (!browser || !frame) return;
    int id = browser->GetIdentifier();
    auto it = browser_kinds_.find(id);
    if (it == browser_kinds_.end() || identity_reported_.count(id))
      return;
    auto msg = CefProcessMessage::Create("onyx-renderer-identity");
    auto args = msg->GetArgumentList();
    args->SetString(0, it->second);
    args->SetInt(1, static_cast<int>(getpid()));
    args->SetString(2, std::to_string(ProcessStartTime(getpid())));
    // S900CR-05: SendProcessMessage في CEF هذا void؛
    // التحقق من صلاحية الإطار/المتصفح قبل الإرسال،
    // والتعليم بعده، وإعادة المحاولة عند غياب الصلاحية
    // (OnContextCreated احتياط) بدل تعليم أعمى.
    if (!frame->IsValid() || !browser->IsValid()) return;
    frame->SendProcessMessage(PID_BROWSER, msg);
    identity_reported_.insert(id);
  }
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};


// Self-update worker: check GitHub Releases manifest; notify only,
// unless apply (banner button / --apply-update-now), then download,
// verify sha256+size, launch installer, quit so it can replace files.
static void StartUpdateCheck(bool apply, int delay_seconds) {
  {
    std::lock_guard<std::mutex> lk(g_update_mu);
    if (g_update_busy) return;
    g_update_busy = true;
  }
  std::thread([apply, delay_seconds] {
    if (delay_seconds > 0)
      std::this_thread::sleep_for(std::chrono::seconds(delay_seconds));
    auto info = onyx_update::Check(g_opt.update_manifest_url,
                                   g_opt.current_version_override);
    Log("UPDATE_CHECK",
        "current=" + info.current + " latest=" + info.version +
            " available=" + (info.available ? "1" : "0") +
            (info.error.empty() ? "" : " error=" + info.error));
    if (!info.ok) {
      WriteUpdateStatus("check-failed",
                        "current=" + info.current + "\nerror=" + info.error);
    } else if (!info.available) {
      WriteUpdateStatus("up-to-date", "current=" + info.current +
                                          "\nlatest=" + info.version);
    } else {
      {
        std::lock_guard<std::mutex> lk(g_update_mu);
        g_update_available_version = info.version;
      }
      WriteUpdateStatus("available", "current=" + info.current +
                                        "\nlatest=" + info.version);
      Log("UPDATE_AVAILABLE",
          "version=" + info.version + " size=" + std::to_string(info.size));
      if (apply) {
        std::string err, installer;
        Log("UPDATE_DOWNLOAD", "version=" + info.version);
        if (onyx_update::DownloadVerifyLaunch(info, &err, &installer)) {
          Log("UPDATE_INSTALLER_LAUNCHED",
              "version=" + info.version + " sha256=verified");
          WriteUpdateStatus("installing", "latest=" + info.version +
                                              "\nsha256=verified");
          CefPostTask(TID_UI, base::BindOnce([] { CefQuitMessageLoop(); }));
        } else {
          Log("UPDATE_REJECTED", "version=" + info.version + " error=" + err);
          WriteUpdateStatus("rejected",
                            "latest=" + info.version + "\nerror=" + err);
        }
      }
    }
    std::lock_guard<std::mutex> lk(g_update_mu);
    g_update_busy = false;
  }).detach();
}

class Stage1App : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override {
    // نسخة واحدة لكل عملية عارض: حالة تسجيل الخاصة
    // (TF-04) تعيش في المعالج، ونسخة جديدة عند كل
    // نداء تفقدها بين OnBrowserCreated وOnContextCreated
    // فتقرأ الخاصة بروفايل العادية صامتًا (مثبت Xvfb).
    static CefRefPtr<Stage1RenderHandler> handler = new Stage1RenderHandler();
    return handler;
  }
  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override {
#ifndef _WIN32
    // بيئة فحص Linux/Xvfb بلا GPU حقيقي: رسم برمجي كما في
    // تجربة المحرك. على Windows هذا يقتل الرسم (نافذة سوداء
    // على GitHub runner 50583167602: لا مكتبات ANGLE في توزيعة
    // CEF minimal) ويفرض برمجيات على جهاز حقيقي؛ الافتراضي
    // D3D11/WARP هناك هو الصحيح.
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
#endif
    command_line->AppendSwitch("no-first-run");
    // TEAM12 PDF: لا disable-extensions — عارض PDF
    // مكوّن امتداد في Chromium وتعطيل الإضافات يقتله.
    // إضافات المستخدم عندنا بسجلّنا وحقن محتوى فقط؛
    // لا ادعاء chrome.* كامل (عائق معلن).
    // TEAM12 DRM: محدّث مكوّنات CEF لا يجلب CDM قبل
    // موافقة وترخيص Widevine؛ إذن Rust وحده يحكم.
    if (!onyx_drm_component_update_may_run(g_profile_dir.c_str())) {
      command_line->AppendSwitch("disable-component-update");
      if (process_type.empty())
        Log("DRM_COMPONENT_UPDATE",
            "component_update_may_run=0 disable-component-update=1 "
            "license=not-licensed");
    }
    // لا فرض وضع داكن على محتوى الويب (HARD-12): نص أسود
    // على صفحات فاتحة يبقى مقروءًا؛ صفحاتنا الداخلية داكنة
    // بـCSSها نفسه.
    // S7-01: لا مفتاح autoplay عالمي؛ تشغيل Playlist
    // بنقرة موثوقة داخل المشغل الداخلي فقط (TitleChanged).
    // جرّبنا content setting لأصل file: فلم يسمح Chromium.
    // HTTPS عندنا بقرار Shields (ترقية/رجوع)؛ وضع Chromium
    // HTTPS-First الافتراضي في بروفايل جديد يكسر http المحلي
    // ويتجاوز قرارنا، فيُعطَّل.
    command_line->AppendSwitchWithValue(
        "disable-features",
        "HttpsFirstMode,HttpsFirstModeV2,HttpsFirstBalancedMode,"
        "AutomaticHttps,BackForwardCache,"
        // تعطيلات Brave لميزات PDF الخادمية (Drive).
        "PdfSaveToDrive,PdfSaveToDriveSurvey");
    command_line->AppendSwitchWithValue("onyx-profile-dir", g_profile_dir);
    // TEAM9 اختبار فقط: خادم HTTPS محلي بشهادة ذاتية
    // (PSST https وحده)؛ بلا متغير البيئة لا مفتاح.
    if (std::getenv("ONYX_IGNORE_CERT_ERRORS"))
      command_line->AppendSwitch("ignore-certificate-errors");
    // TEAM14-INTEGRATION (TEAM14-PDF §5-5): عقد
    // مفاتيح الإقلاع الفعلية (مفاتيحنا + ما مرره
    // المستخدم) بقرار Rust؛ disable-extensions يقتل
    // مكوّن العارض وغياب تعطيلات Drive عيب، وغير
    // الصفر يفشل مغلقًا في OnContextInitialized.
    if (process_type.empty()) {
      CefCommandLine::SwitchMap switches;
      command_line->GetSwitches(switches);
      std::string lines;
      for (auto& kv : switches) {
        lines += kv.first.ToString();
        std::string value = kv.second.ToString();
        if (!value.empty()) lines += "=" + value;
        lines += "\n";
      }
      g_pdf_switches_code = onyx_pdf_host_switches_ok(lines.c_str());
      Log("PDF_HOST_SWITCHES",
          std::string("code=") + std::to_string(g_pdf_switches_code) +
              (g_pdf_switches_code == 0
                   ? " ok=1"
                   : g_pdf_switches_code == 1
                         ? " defect-pdf-host-disable-extensions-"
                           "kills-viewer"
                         : " defect-pdf-host-drive-features-not-"
                           "disabled"));
    }
  }
  void OnContextInitialized() override {
    // TEAM14-INTEGRATION: مفاتيح إقلاع تقتل العارض
    // أو تفتح Drive لا تُقلع بعارض ميت صامتًا.
    if (g_pdf_switches_code != 0) {
      Log("PDF_HOST_SWITCHES_REJECTED",
          "code=" + std::to_string(g_pdf_switches_code) +
              " fail-closed-no-window");
      CefQuitMessageLoop();
      return;
    }
    // S6-04: إقلاع خاصة وحده لا يلمس بروفايل العادية:
    // لا مزامنة أذونات ولا وسم تنزيلاتها منقطعة.
    if (g_opt.private_window) {
      CreateFirstWindow();
      return;
    }
    // قرارات أذوناتنا تغلب حالة Chromium المحفوظة، وتنزيلات
    // جارية من تشغيل سابق تصبح منقطعة قابلة للاستئناف.
    ApplyPdfPreference(CefRequestContext::GetGlobalContext(),
                       g_profile_dir, "global");
    SyncPermissionContentSettings(CefRequestContext::GetGlobalContext(),
                                  g_profile_dir);
    for (auto& kv : g_profile.sites)
      SyncScriptsContentSetting(CefRequestContext::GetGlobalContext(),
                                kv.first,
                                kv.second.enabled &&
                                    kv.second.scripts_blocked);
    {
      std::string path = g_profile_dir + "/downloads.txt";
      std::ifstream in(path);
      std::vector<std::string> lines;
      std::string line;
      bool changed = false;
      while (std::getline(in, line)) {
        if (line.size() >= 11 &&
            line.compare(line.size() - 11, 11, "in_progress") == 0) {
          line = line.substr(0, line.size() - 11) + "interrupted";
          changed = true;
        }
        if (!line.empty()) lines.push_back(line);
      }
      if (changed) {
        std::ofstream out(path, std::ios::trunc);
        for (auto& l : lines) out << l << "\n";
        Log("DOWNLOADS_MARKED_INTERRUPTED", "");
      }
    }
    CreateFirstWindow();
  }
  void CreateFirstWindow() {
    std::vector<InitialTab> urls;
    // افتراضي Brave: استعادة آخر جلسة. رابط/قالب صريح أو
    // --no-restore أو نافذة خاصة يلغي الاستعادة.
    bool explicit_start = !g_opt.url.empty() || !g_opt.url_template.empty();
    if (!g_opt.private_window && !g_opt.no_restore && !explicit_start) {
      std::ifstream in(SessionPath());
      std::string line;
      bool clean = true;
      bool header = false;
      std::vector<InitialTab> restored;
      // TABSTATE: v1 بلا سجل تنقل، v2 بأسطر nav/nave
      // بعد سطر تبويبها؛ تفاصيل منتهية (>30 يومًا) أو
      // متجاوزة الحدود أو غير مطابقة لرابط التبويب تُسقط
      // وحدها ويبقى التبويب كما في v1.
      std::map<int, TabNavState> nav_by_ordinal;
      long long now_unix = static_cast<long long>(std::time(nullptr));
      // TABR-05: حدود قراءة صريحة لملف جلسة مصنوع/تالف:
      // حجم كلي وطول سطر وعدد تبويبات؛ تجاوزها يوقف
      // القراءة عند الحد معلنًا لا ذاكرة بلا سقف.
      size_t session_bytes = 0;
      bool session_capped = false;
      while (std::getline(in, line)) {
        session_bytes += line.size() + 1;
        if (session_bytes > 8u * 1024 * 1024 || line.size() > 65536) {
          session_capped = true;
          break;
        }
        if (line.rfind("onyx-session-v1", 0) == 0 ||
            line.rfind("onyx-session-v2", 0) == 0) {
          header = true;
          clean = line.find("clean=1") != std::string::npos;
          size_t ap = line.find("active=");
          if (ap != std::string::npos)
            g_initial_active = std::atoi(line.c_str() + ap + 7);
          continue;
        }
        if (line.empty()) continue;
        std::vector<std::string> f;
        size_t start = 0;
        while (true) {
          size_t tab = line.find('\t', start);
          f.push_back(line.substr(start, tab == std::string::npos
                                             ? std::string::npos
                                             : tab - start));
          if (tab == std::string::npos) break;
          start = tab + 1;
        }
        if (f.size() >= 4 && f[0] == "nav") {
          int ordinal = std::atoi(f[1].c_str());
          if (ordinal > 1000) continue;  // TABR-05
          TabNavState nav;
          nav.index = std::atoi(f[2].c_str());
          nav.saved_at = std::atoll(f[3].c_str());
          if (ordinal >= 0) nav_by_ordinal[ordinal] = nav;
          continue;
        }
        if (f.size() >= 7 && f[0] == "nave") {
          int ordinal = std::atoi(f[1].c_str());
          auto it = nav_by_ordinal.find(ordinal);
          if (it == nav_by_ordinal.end()) continue;
          NavEntryState e;
          e.url = NavStorableUrl(UnescField(f[2]));
          e.title = TruncateUtf8(UnescField(f[3]), kNavMaxTitleBytes);
          e.scroll_x = ClampScroll(std::atof(f[4].c_str()));
          e.scroll_y = ClampScroll(std::atof(f[5].c_str()));
          e.post = f[6] == "1";
          if (!e.url.empty() &&
              it->second.entries.size() < kNavMaxEntries * 4)
            it->second.entries.push_back(e);
          continue;
        }
        if (f.empty() || f[0].rfind("data:", 0) == 0) continue;
        if (restored.size() >= 200) {  // TABR-05 سقف تبويبات
          session_capped = true;
          break;
        }
        InitialTab t;
        // TABR-01/05: جلسة قديمة قد تحمل userinfo في
        // سطر التبويب؛ يُنزع عند القراءة فلا يعود للقرص،
        // ورابط أطول من حد الحفظ لا يُستعاد تبويبًا.
        t.url = StripUserinfo(UnescField(f[0]));
        if (t.url.size() > kNavMaxUrlBytes &&
            t.url.rfind("onyx://", 0) != 0)
          continue;
        if (t.url.rfind("onyx://", 0) == 0) t.url = StripQuery(t.url);
        t.title = f.size() > 1
                      ? TruncateUtf8(UnescField(f[1]), kNavMaxTitleBytes)
                      : "";
        t.pinned = f.size() > 2 && f[2] == "1";
        t.suspended = f.size() > 3 && f[3] == "1";
        t.group_id = f.size() > 4 ? std::atoi(f[4].c_str()) : 0;
        t.group_name = f.size() > 5
                           ? TruncateUtf8(UnescField(f[5]), 128)
                           : "";
        t.muted = f.size() > 6 && f[6] == "1";
        t.group_color = f.size() > 7 ? std::atoi(f[7].c_str()) : -1;
        restored.push_back(t);
      }
      for (size_t ord = 0; ord < restored.size(); ++ord) {
        auto it = nav_by_ordinal.find(static_cast<int>(ord));
        if (it == nav_by_ordinal.end()) continue;
        TabNavState nav = it->second;
        // TABR-05: saved_at مستقبلي (بعد سماح انحراف
        // ساعة 5 دقائق) منتهٍ كالقديم، لا خالد.
        if (nav.saved_at <= 0 ||
            nav.saved_at > now_unix + 300 ||
            now_unix - nav.saved_at > kNavExpirySeconds) {
          Log("TABSTATE_SESSION_EXPIRED",
              "tab=" + std::to_string(ord) +
                  " entries=" + std::to_string(nav.entries.size()));
          continue;
        }
        size_t before = nav.entries.size();
        auto serialized_bytes = [&]() {
          size_t bytes = 0;
          for (const auto& e : nav.entries)
            bytes += e.url.size() + e.title.size() + 48;
          return bytes;
        };
        // TABR-05: 64KiB تُفرض عند التحميل كما الحفظ.
        while (nav.entries.size() > kNavMaxEntries ||
               (nav.entries.size() > 1 &&
                serialized_bytes() > kNavMaxSerializedBytes)) {
          if (nav.index > 0) {
            nav.entries.erase(nav.entries.begin());
            --nav.index;
          } else {
            nav.entries.pop_back();
          }
        }
        if (nav.entries.size() != before)
          Log("TABSTATE_SESSION_TRIMMED",
              "tab=" + std::to_string(ord) + " from=" +
                  std::to_string(before) + " to=" +
                  std::to_string(nav.entries.size()));
        if (nav.index < 0 ||
            nav.index >= static_cast<int>(nav.entries.size()) ||
            nav.entries[nav.index].url != restored[ord].url ||
            nav.entries[nav.index].post) {
          Log("TABSTATE_SESSION_DROPPED",
              "tab=" + std::to_string(ord) + " reason=mismatch");
          continue;
        }
        nav.base = nav.index;
        nav.slice_len = 1;
        restored[ord].nav = nav;
      }
      if (session_capped)
        Log("TABSTATE_SESSION_CAPPED",
            "tabs=" + std::to_string(restored.size()) +
                " bytes=" + std::to_string(session_bytes));
      if (!restored.empty()) {
        urls = restored;
        if (header && !clean) {
          // إغلاق غير نظيف: تقرير عطل محلي منقّى (مضيفات
          // فقط، sent=false) + استرداد مع إشعار في السجل.
          std::error_code ec;
          std::string dir = g_profile_dir + "/crashes";
          std::filesystem::create_directories(dir, ec);
          long long at = static_cast<long long>(std::time(nullptr));
          std::ofstream rep(dir + "/crash-" + std::to_string(at) + ".txt");
          rep << "onyx-crash-report-v1\nat_unix=" << at
              << "\nversion=stage7\ntabs_open=" << restored.size()
              << "\nreason=unclean-exit\nhosts=";
          std::set<std::string> hosts;
          for (const auto& t : restored) {
            std::string host = onyx::HostOf(t.url);
            hosts.insert(host.empty() ? "internal" : host);
          }
          bool first = true;
          for (const auto& host : hosts) {
            rep << (first ? "" : ",") << host;
            first = false;
          }
          rep << "\nsent=false\n";
          rep.close();
          // تدوير: آخر 10 تقارير فقط
          {
            std::vector<std::filesystem::path> reports;
            for (auto& e : std::filesystem::directory_iterator(dir))
              if (e.path().filename().string().rfind("crash-", 0) == 0)
                reports.push_back(e.path());
            std::sort(reports.begin(), reports.end());
            while (reports.size() > 10) {
              std::filesystem::remove(reports.front(), ec);
              reports.erase(reports.begin());
            }
          }
          Log("CRASH_RECOVERY", "tabs=" + std::to_string(restored.size()) +
                                    " report=local-only");
        } else {
          Log("SESSION_RESTORED",
              std::to_string(restored.size()) + " tab(s)");
        }
      }
    }
    if (urls.empty()) {
      for (int i = 0; i < std::max(1, g_opt.tabs); ++i) {
        InitialTab t;
        if (!g_opt.url_template.empty()) {
          t.url = g_opt.url_template;
          // {i1} = i+1 لأصول loopback مختلفة في القياس.
          size_t pos1 = t.url.find("{i1}");
          if (pos1 != std::string::npos)
            t.url.replace(pos1, 4, std::to_string(i + 1));
          size_t pos = t.url.find("{i}");
          if (pos != std::string::npos)
            t.url.replace(pos, 3, std::to_string(i));
        } else if (i == 0 && !g_opt.url.empty()) {
          t.url = g_opt.url;
        } else {
          t.url = "onyx://newtab";
        }
        urls.push_back(t);
      }
    }
    auto* shell = new ShellWindow(g_opt.private_window, urls);
    shell->Create();
    // Self-update: explicit flags act now; normal startup checks
    // after 20s and only notifies (banner), never installs silently.
    if (!g_opt.private_window) {
      if (g_opt.apply_update_now) StartUpdateCheck(true, 0);
      else if (g_opt.check_update_now) StartUpdateCheck(false, 0);
      else StartUpdateCheck(false, 20);
    }
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1App);
};

// نقطة دخول المضيف الواحدة: Linux main، وعلى Windows DLL
// يحمّلها bootstrap.exe الرسمي (sandbox مفعّلة؛ من M138 لا
// cef_sandbox.lib خارج بناء Chromium). onyx-rust.exe في
// الحزمة هو bootstrap معاد تسميته ويحمّل onyx-rust.dll.
static int OnyxHostMain(int argc, char* argv[], void* sandbox_info
#ifdef _WIN32
                        ,
                        HINSTANCE instance
#endif
) {
  g_t0 = std::chrono::steady_clock::now();
#ifdef _WIN32
  // bootstrap.exe يحمّل DLL: __argv في DLL لا يحمل وسائط سطر
  // الأوامر (مثبت على جهاز عبد الله: --url/--no-restore ضاعت
  // و--version ابتلعها Chromium). نعيد بناء argv من
  // GetCommandLineW نفسه عندما لا يحمل __argv وسائط.
  static std::vector<std::string> win_arg_storage;
  static std::vector<char*> win_argv;
  if (argc <= 1) {
    int wargc = 0;
    LPWSTR* wargv = CommandLineToArgvW(GetCommandLineW(), &wargc);
    if (wargv && wargc > 1) {
      win_arg_storage.clear();
      win_argv.clear();
      for (int i = 0; i < wargc; ++i) {
        int n = WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, nullptr, 0,
                                    nullptr, nullptr);
        std::string s(n > 0 ? n - 1 : 0, '\0');
        if (n > 1)
          WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, s.data(), n,
                              nullptr, nullptr);
        win_arg_storage.push_back(std::move(s));
      }
      for (auto& s : win_arg_storage) win_argv.push_back(s.data());
      argc = wargc;
      argv = win_argv.data();
    }
    if (wargv) LocalFree(wargv);
  }
#endif
  // --version قبل CefExecuteProcess/CefInitialize: Chromium نفسه
  // يبتلع المفتاح في CefInitialize فيطبع نسخته ويفشل التهيئة
  // (مثبت على GitHub Windows 50583167602). على Windows قد لا
  // يصل __argv كاملًا عبر bootstrap فنتحقق من سطر الأوامر أيضًا.
  {
    bool want_version = false;
    for (int i = 1; i < argc; ++i)
      if (argv[i] && std::string(argv[i]) == "--version")
        want_version = true;
#ifdef _WIN32
    if (!want_version) {
      std::string cmd = GetCommandLineA() ? GetCommandLineA() : "";
      want_version = cmd.find(" --version") != std::string::npos ||
                     cmd.find("\t--version") != std::string::npos;
    }
#endif
    if (want_version) {
      std::printf("ONYX RUST stage7 CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  }
  // أرشفة الحزمة الحالية قبل أول تحديث (إغلاق فجوة
  // الرجوع الأول): مسار التنفيذي الحقيقي لRust.
  {
    char self_buf[4096];
    long long len = readlink("/proc/self/exe", self_buf, sizeof(self_buf) - 1);
    if (len > 0) {
      self_buf[len] = '\0';
      setenv("ONYX_SELF_PATH", self_buf, 1);
    }
  }
#ifdef _WIN32
  onyx_win::Env();  // HOME من USERPROFILE قبل أي استعمال
  CefMainArgs main_args(instance);
#else
  CefMainArgs main_args(argc, argv);
#endif
  CefRefPtr<Stage1App> app(new Stage1App());
  int exit_code = CefExecuteProcess(main_args, app, sandbox_info);
  if (exit_code >= 0) return exit_code;
  CleanupPrivateLeftovers();  // HARD-06 بقايا SIGKILL/انهيار

  for (int i = 1; i < argc; ++i) {
    std::string a = argv[i];
    auto value = [&](const char* key) -> std::string {
      std::string prefix = std::string(key) + "=";
      return a.rfind(prefix, 0) == 0 ? a.substr(prefix.size()) : "";
    };
    if (auto v = value("--width"); !v.empty()) g_opt.width = std::stoi(v);
    else if (auto v = value("--height"); !v.empty()) g_opt.height = std::stoi(v);
    else if (auto v = value("--tabs"); !v.empty()) g_opt.tabs = std::stoi(v);
    else if (auto v = value("--url"); !v.empty()) g_opt.url = v;
    else if (auto v = value("--state"); !v.empty()) g_opt.state = v;
    else if (auto v = value("--hold-seconds"); !v.empty())
      g_opt.hold_seconds = std::stoi(v);
    else if (auto v = value("--session-file"); !v.empty())
      g_opt.session_file = v;
    else if (auto v = value("--profile-dir"); !v.empty()) g_opt.profile_dir = v;
    else if (auto v = value("--lang"); !v.empty()) g_opt.lang = v;
    else if (auto v = value("--suspend-idle-seconds"); !v.empty())
      g_opt.suspend_idle_override = std::stoll(v);
    else if (auto v = value("--pdf-out"); !v.empty()) g_opt.pdf_out = v;
    else if (auto v = value("--url-template"); !v.empty())
      g_opt.url_template = v;
    else if (auto v = value("--activate-after"); !v.empty()) {
      size_t colon = v.find(':');
      g_opt.activate_after_seconds = std::stoi(v.substr(0, colon));
      g_opt.activate_index = std::stoi(v.substr(colon + 1));
    }
    else if (auto v = value("--navigate-after"); !v.empty()) {
      size_t bar = v.find('|');
      g_opt.navigate_after_seconds = std::stoi(v.substr(0, bar));
      g_opt.navigate_after_url = v.substr(bar + 1);
    }
    else if (auto v = value("--extract-after"); !v.empty()) {
      size_t bar = v.find('|');
      size_t bar2 = v.find('|', bar + 1);
      g_opt.extract_after_seconds = std::stoi(v.substr(0, bar));
      g_opt.extract_kind = v.substr(bar + 1, bar2 - bar - 1);
      g_opt.extract_page = v.substr(bar2 + 1);
    }
    else if (auto v = value("--actions-after"); !v.empty()) {
      size_t bar = v.find('|');
      size_t bar2 = v.find('|', bar + 1);
      g_opt.actions_after.push_back(
          {std::stoi(v.substr(0, bar)),
           v.substr(bar + 1, bar2 - bar - 1),
           bar2 == std::string::npos ? "" : v.substr(bar2 + 1)});
    }
    else if (a == "--check-update-now") g_opt.check_update_now = true;
    else if (a == "--apply-update-now") g_opt.apply_update_now = true;
    else if (auto v = value("--update-manifest-url"); !v.empty())
      g_opt.update_manifest_url = v;
    else if (auto v = value("--current-version"); !v.empty())
      g_opt.current_version_override = v;
    else if (a == "--no-restore") g_opt.no_restore = true;
    else if (a == "--restore") g_opt.restore = true;
    else if (a == "--private") g_opt.private_window = true;
    else if (a == "--version") {
      std::printf("ONYX RUST stage7 CEF host (CEF 158 / Chromium 158)\n");
      return 0;
    }
  }

  if (!g_opt.profile_dir.empty()) {
    g_profile_dir = g_opt.profile_dir;
  } else {
#ifdef _WIN32
    // افتراضي Windows على C: %LOCALAPPDATA%\ONYX\ONYX-RUST\
    // User Data بجانب Application في التثبيت الافتراضي.
    const char* local = std::getenv("LOCALAPPDATA");
    g_profile_dir =
        onyx_win::NormalizeSlashes(local ? local : "C:/Users/Default/"
                                                   "AppData/Local") +
        "/ONYX/ONYX-RUST/User Data";
#else
    g_profile_dir = std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                    : "/tmp") +
                    "/.cache/onyx-rust-profile";
#endif
  }
  g_profile = onyx::LoadProfile(g_profile_dir);
  if (!g_opt.lang.empty()) g_profile.lang = g_opt.lang;
  setenv("ONYX_PROFILE_DIR", g_profile_dir.c_str(), 1);
  // S6-04: إقلاع خاصة وحده لا ينشئ/يكتب بروفايل العادية
  // أصلًا، ولو كان ملفها موجودًا (لا إعادة كتابة ولا --lang
  // يُحفظ منها).
  if (!g_opt.private_window) SaveProfileNow();
  Log("PROFILE", "dir=" + g_profile_dir + " lang=" + g_profile.lang +
                     " history_retention_days=" +
                     std::to_string(g_profile.history_retention_days));
  // LINK-02/03: القرار الحي Rust عبر FFI وحده؛ حد
  // adblock/CNAME معلن في السجل واللوحة بلا ادعاء.
  Log("SHIELDS_ENGINE",
      "rust-ffi adblock=embedded-subset cname=live-bounded-wait redirect=local-resource removeparam=rewrite");
  // TEAM7-INTEGRATION: بوابات خدماتنا الست عشرة معلنة
  // عند الإقلاع من OwnServices عبر FFI.
  LogServicesGates(g_profile_dir);
  // لا اقتراحات بحث (SPEC بند 39): لا تهيئة أول
  // تشغيل ولا طلبات قبل Enter عند الإقلاع.
  // TEAM7-HOST: sandbox مفعّلة افتراضيًا؛ تعطيلها
  // بإعلان محلي صريح فقط، والتوزيع يرفض التعطيل أصلًا.
  onyx_sandbox::Mode sandbox_mode = onyx_sandbox::Decide(argc, argv);
  if (sandbox_mode == onyx_sandbox::Mode::kRejectedDistribution) {
    Log("SANDBOX_GATE_REJECTED",
        "distribution build refuses --allow-no-sandbox");
    return 2;
  }
#ifdef _WIN32
  if (!sandbox_info &&
      sandbox_mode != onyx_sandbox::Mode::kDisabledExplicitLocal) {
    Log("SANDBOX_GATE_REJECTED",
        "windows bootstrap sandbox_info missing; run via "
        "onyx-rust.exe (bootstrap) loading onyx-rust.dll");
    return 2;
  }
#endif
  CefSettings settings;
  settings.no_sandbox =
      sandbox_mode == onyx_sandbox::Mode::kDisabledExplicitLocal;
  Log("SANDBOX", settings.no_sandbox ? "disabled-explicit-local"
                                      : "enabled");
  settings.windowless_rendering_enabled = false;
  // كاش/كوكيز داخل بروفايل المستخدم (S45-02): بروفايلان
  // لا يتشاركان، والخاصة سياق ذاكرة منفصل. إقلاع خاصة
  // وحده: كاش CEF العام نفسه في مجلد مؤقت 0700 يُمحى عند
  // الخروج، فلا كتابة في بروفايل العادية (S6-04). نافذة
  // عادية تُفتح من هذا الإقلاع ترث الكاش المؤقت؛ بيانات
  // البروفايل (سجل/إشارات) تبقى في مجلدها كالمعتاد.
  std::string private_cache_dir;
  std::error_code cache_ec;
  if (g_opt.private_window) {
    // C6-PRIV: فشل أي مجلد خاصة خروج صريح قبل CEF، لا
    // fallback لكاش/بروفايل العادية (كان fail-open).
    if (!MakePrivateTempDir(PrivateTemplate("onyx-private-XXXXXX"),
                            &g_initial_private_dir) ||
        !MakePrivateTempDir(
            PrivateTemplate("onyx-private-cache-XXXXXX"),
            &private_cache_dir)) {
      Log("PRIVATE_WINDOW_REJECTED", "startup-private-dir-failed");
      if (!g_initial_private_dir.empty())
        RemovePrivateTree(g_initial_private_dir);
      if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
      return 1;
    }
  }
  WritePrivateOwnerPid(g_initial_private_dir);
  WritePrivateOwnerPid(private_cache_dir);
  std::string cache_dir = private_cache_dir.empty()
                              ? g_profile_dir + "/cef-cache"
                              : private_cache_dir;
  std::filesystem::create_directories(cache_dir, cache_ec);
  CefString(&settings.cache_path) = cache_dir;
  CefString(&settings.locale) = g_profile.Ar() ? "ar-EG" : "en-US";
  if (!CefInitialize(main_args, settings, app, sandbox_info)) {
    Log("CEF_INIT", "FAILED profile-in-use-or-cef-error dir=" + g_profile_dir);
    if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
    if (!g_initial_private_dir.empty())
      RemovePrivateTree(g_initial_private_dir);
    return 1;
  }
  Log("CEF_INIT", "OK state=" + g_opt.state);
  CefRunMessageLoop();
  CefShutdown();
  if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
  Log("EXIT", "clean blocked_total=" + std::to_string(g_blocked_total));
  return 0;
}

#ifndef _WIN32
int main(int argc, char* argv[]) {
  return OnyxHostMain(argc, argv, nullptr);
}
#else
extern "C" __declspec(dllexport) int RunWinMain(
    HINSTANCE instance, LPWSTR, int, void* sandbox_info,
    cef_version_info_t*) {
  return OnyxHostMain(__argc, __argv, sandbox_info, instance);
}
extern "C" __declspec(dllexport) int RunConsoleMain(
    int argc, char* argv[], void* sandbox_info,
    cef_version_info_t*) {
  return OnyxHostMain(argc, argv, sandbox_info,
                      GetModuleHandle(nullptr));
}
#endif
