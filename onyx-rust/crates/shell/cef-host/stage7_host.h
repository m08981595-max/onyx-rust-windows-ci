// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: إعلانات مشتركة + أنواع + layout/color
#pragma once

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
#include "appearance.h"  // Fix D: محلل المظهر الموحد الواحد
// ntp_background.h (TEAM19) يُضمَّن في stage7_icon.cc وstage7_pages.cc
// فقط (بيانات static كبيرة لا تُنسخ في كل وحدة ترجمة).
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
// موجة 15ب: وسيط token جلسة farbling (hex) قبل len_out؛
// فارغ = احتياطي LinkRuntime في عملية العارض.
char* onyx_link_navigation_alloc(const char*, const char*, const char*, int,
                                 int, int, const char*, const char*,
                                 long long*, char*, int, int*);
char* onyx_link_history_prune_alloc(const char*, long long, int, long long*,
                                    long long*, int*);
void onyx_link_free(char*, long long);
// CORE-WEBSTORE-RELABEL-SHELL + WSRR-01/02/04/09:
// JS إعادة تسمية زر المتجر بهوية ONYX RUST من مصدره
// الوحيد في crates/browser (نصوص لغات webstore.ts
// الـ68 ونطاق manifest بحوافه)؛ 0 لغير المتجر، -2
// تجاوز بفر. بلا بوابة Shields: مكوّن مدمج كما
// Brave، يُحقن في تبويب المتجر ونافذة المدير
// الأصلي (EXT-002) وإطاراتهما الفرعية ذات نطاق
// المتجر. قرار النطاق نفسه FFI لاعتراض المدير،
// وقرار وكيل المحاكاة loopback وحده (WSRR-04).
int onyx_webstore_relabel_js(const char*, char*, int);
int onyx_is_webstore_url(const char*);
int onyx_proxy_server_allowed(const char*);
int onyx_ignore_cert_errors_allowed(const char*, const char*);
// CORE-NTP-FRECENCY: ترتيب بلاطات الأكثر زيارة في Rust
// (crates/shell/src/frecency.rs)؛ TSV title\turl مرتب،
// يحرره المضيف بـonyx_link_free. خاصة لا تستدعيه.
char* onyx_ntp_frecency_tiles_alloc(const char*, const char*, long long,
                                    int, long long*, int*);
int onyx_link_new_tab(long long, int, long long, long long*);
int onyx_link_download_complete(const char*, long long, const char*,
                                const char*, const char*);
int onyx_link_services_rows(const char*, char*, int);
// TEAM16: قرارات بحث/Talk/حساب من نماذج/بوابات Rust
// الحالية (cef_ffi.rs) + ودجت Talk. لا اقتراحات بحث
// ولا تهيئة أول تشغيل لها (SPEC بند 39).
int onyx_cef_service_event(const char*, const char*, char*, int);
// wave9-C: أحداث مضيف حقيقية (بروفايل/نافذة/تبويب/
// تنقّل/إغلاق/خروج) إلى LinkedCrates وخدمات
// البروفايل عبر FFI واحد؛ خرج TSV بلا رابط/مسار.
int onyx_linked_crates_event(const char*, const char*, char*, int);
int onyx_talk_ntp_visible(const char*);
// TF-08: عزل حالة التكامل العابرة عند إغلاق خاصة.
void onyx_link_reset_transient_state();
long long onyx_note_blocked(const char*, const char*);
// موجة 15ب: تسجيل قرار بنوع قسم لوحة (0 إعلانات،
// 1 سكربتات، 2 بصمة، 3 كوكيز، 4 HTTPS) وبيانات
// اللوحة TSV (عدّادات + تفاصيل) لرسمها في المضيف.
long long onyx_note_blocked_kind(const char*, const char*, int);
int onyx_shields_panel_data(const char*, char*, int);
long long onyx_site_blocked_count(const char*);
void onyx_reset_site_count(const char*);
int onyx_strip_cookie(const char*, const char*, int);
// موجة 15ب: فلتر Set-Cookie على ترويسات ردّ CEF
// (مفصولة بأسطر)؛ الباقي وأسماء المسقَطة خارجًا،
// والعودة عدد المسقَطة أو -2 تجاوز بفر.
int onyx_filter_set_cookie_headers(const char*, const char*, int,
                                   const char*, char*, int, char*, int);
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
int onyx_ext_registry_startup(const char*, char*, int);
int onyx_ext_pin_shutdown(const char*, char*, int);
int onyx_ext_validate_action(const char*, const char*, const char*,
                             char*, int);
int onyx_ext_immediate_result(const char*, const char*, const char*,
                              int, const char*, char*, int);
int onyx_unified_extensions_tsv(const char*, char*, int);
int onyx_safe_download_name(const char*, const char*, const char*, char*, int);
void onyx_release_download_name(const char*, const char*);
int onyx_is_dangerous_file(const char*);
int onyx_permission_names(int, int, char*, int);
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
int onyx_sidebar_panel_width(int);  // FIX-C لوحة نسبية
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
#include "include/views/cef_display.h"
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
// FIX-C: نسب Brave حرفيًا (sidebar_button_view.h:
// زر 28 + هامش 4×2 = عرض 36، أيقونة 20، تباعد رأسي
// kMargin=4 فالخطوة 32) بدل 42/42×32/خطوة 40 التي
// وصفها عبد الله ضخمة ومهدرة.
constexpr int kSidebarWidth = 36;
constexpr int kSidebarEdge = 1;
constexpr int kSidebarButton = 28;
constexpr int kSidebarGap = 4;
// FIX-C: لوحة جانبية بعرض Chromium الافتراضي
// kSidePanelDefaultContentWidth=360 (يستعمله
// brave_multi_contents_view.cc:153 لعرض لوحة الويب؛
// الثابت نفسه في Chromium upstream لا لقطة
// brave-core) بدل فتح Leo/Talk/Wallet صفحة كاملة.
constexpr int kSidebarPanelWidth = 360;
constexpr int kSidebarPanelHeader = 40;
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
// WAVE12-CHROME: سكة Brave الفاتحة: بيضاء، أيقونات
// رمادية #5f6368، حد #dadce0، في نهاية الاتجاه.
constexpr cef_color_t kSidebarBg = CefColorSetARGB(255, 0xff, 0xff, 0xff);
constexpr cef_color_t kSidebarIcon = CefColorSetARGB(255, 0x5f, 0x63, 0x68);
constexpr cef_color_t kSidebarSep = CefColorSetARGB(255, 0xda, 0xdc, 0xe0);
constexpr cef_color_t kSidebarEdge = CefColorSetARGB(255, 0xda, 0xdc, 0xe0);
constexpr cef_color_t kBookmarksBg = CefColorSetARGB(255, 0xff, 0xff, 0xff);
constexpr cef_color_t kBookmarksText = CefColorSetARGB(255, 0x3c, 0x40, 0x43);
// WAVE13-UI: ثيم منبثقات فاتح كما Brave (أبيض، نص
// #202124، ثانوي #5f6368، حد/فاصل #dadce0، مرور
// #f1f3f4) بدل الزجاج الداكن الدافئ السابق؛ لوحة
// Shields وكل المنبثقات الأصلية تأخذ منه.
constexpr cef_color_t kPopupBg = CefColorSetARGB(255, 0xff, 0xff, 0xff);
constexpr cef_color_t kPopupText = CefColorSetARGB(255, 0x20, 0x21, 0x24);
constexpr cef_color_t kPopupMuted = CefColorSetARGB(255, 0x5f, 0x63, 0x68);
constexpr cef_color_t kPopupBorder = CefColorSetARGB(255, 0xda, 0xdc, 0xe0);
constexpr cef_color_t kPopupHover = CefColorSetARGB(255, 0xf1, 0xf3, 0xf4);
constexpr cef_color_t kPopupAccent = CefColorSetARGB(255, 0x1a, 0x73, 0xe8);
constexpr cef_color_t kShieldsBg = kPopupBg;
constexpr cef_color_t kShieldsBorder = kPopupBorder;
constexpr cef_color_t kShieldsSep = kPopupBorder;
constexpr cef_color_t kShieldsText = kPopupText;
}  // namespace color

class ShellWindow;
class ShellClient;
class ShieldsPopup;
class GroupEditorPopup;
class SiteInfoPopup;
class PermissionPopup;
class WalletPopup;
class DownloadsPopup;
class ChromeUiClient;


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
// تنزيل خطر معلّق بانتظار تأكيد صريح قبل الحفظ (S45-03).
struct PendingDownload {
  CefRefPtr<CefBeforeDownloadCallback> callback;
  std::string path;
  std::string dir;  // بروفايل/خاصة صاحبة التنزيل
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
inline constexpr size_t kNavMaxEntries = 50;
inline constexpr size_t kNavMaxUrlBytes = 8192;
inline constexpr size_t kNavMaxTitleBytes = 512;
inline constexpr size_t kNavMaxSerializedBytes = 64 * 1024;
inline constexpr long long kNavExpirySeconds = 30LL * 24 * 3600;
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
  // موجة 17أ (إنهاء): آخر رابط سُجّلت زيارته
  // (LoadEnded أو SPA) لهذا التبويب؛ فحص SPA
  // المؤجل به يميّز pushState عن تحميل كامل
  // سجّله LoadEnded أثناء الانتظار.
  std::string last_visit_recorded_url;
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
  // MTR-03: قسم الإعدادات وموضع تمريره لهذا التبويب؛
  // حفظ أي ضابط يعيد تحميل الصفحة فيبقى القسم/التمرير
  // كما Brave، لا يرجع لـ«الخطوات الأولى». ذاكرة تبويب
  // فقط، لا بروفايل ولا جلسة.
  std::string settings_section = "get-started";
  int settings_scroll = 0;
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
enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnVerticalToggle, kBtnSidebarToggle,
  kBtnStar, kBtnWallet, kBtnLeo, kBtnTabSearch, kBtnSiteInfo,
  kBtnVerticalCollapse,
  // TEAM17: إضافات/بروفايل (التلات زراير الجانبية مع
  // زر اللوحة)، درع داخل حبة العنوان، إضافة للجانبي.
  kBtnExtensions, kBtnProfile, kBtnShieldsIn, kBtnSidebarAdd,
  kBtnSidebarPanelClose = 48,  // FIX-C: إغلاق اللوحة الجانبية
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
  // WAVE13-UI: زر Apps بعد نطاق الإشارات فلا يبتلعه
  // فحص التبويبات المؤجل (100..4999) ولا الإشارات.
  kBtnApps = 5012,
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
  // WAVE11-UI: صفوف قائمة Brave البنيوية (Tor/شريط جانبي ثلاثي/تكبير مدمج)
  kMenuTorWindow = 70, kMenuSidebarRow, kMenuSidebarOn,
  kMenuSidebarAutohide, kMenuSidebarOff, kMenuZoomRow, kMenuFullscreen,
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

// متغيرات ودوال مشتركة بين وحدات الترجمة (تعريفاتها في ملفات .cc).
extern std::chrono::steady_clock::time_point g_t0;
extern Options g_opt;
extern int g_blocked_total;
extern int g_pdf_switches_code;
extern int g_windows_open;
extern onyx::Profile g_profile;
extern std::string g_profile_dir;
// CORE-CUSTOMIZE-BACKGROUND: سبب آخر رفض صورة مخصصة
// (رمز قصير بلا مسار) يعرضه التخصيص/المظهر صراحة؛
// فارغ = لا رفض معلّق. جلسة فقط لا بروفايل.
extern std::string g_custom_background_notice;
extern std::mutex g_update_mu;
extern std::string g_update_available_version;
extern bool g_update_busy;
extern std::string g_initial_private_dir;
extern std::map<uint32_t,
                std::pair<CefRefPtr<CefDownloadItemCallback>, std::string>>
    g_download_callbacks;
extern std::map<uint32_t, PendingDownload> g_pending_downloads;
extern std::set<uint32_t> g_counted_downloads;
extern std::vector<std::tuple<std::string, std::string, uint32_t, long long>>
    g_resume_reuse;  // مجلد، رابط، سجل، وقت الطلب;
extern std::mutex g_pending_redirect_mutex;
extern std::map<uint64_t, PendingRedirect> g_pending_redirects;
extern int g_initial_active;
double ElapsedMs();
void Log(const char* tag, const std::string& msg);
std::string StripQuery(const std::string& url);
std::string StripUserinfo(const std::string& url);
std::string SafeInternalTabUrl(const std::string& url);
std::string SafeUrlForLog(const std::string& url);
std::string PrivateTemplate(const char* leaf);
bool MakePrivateTempDir(const std::string& tmpl_literal,
                               std::string* out);
bool RemovePrivateTree(const std::string& path);
long long ProcessStartTime(long long pid);
void WritePrivateOwnerPid(const std::string& dir);
void CleanupPrivateLeftovers();
bool WriteFile0600Atomic(const std::string& path,
                                const std::string& content);
bool AppendFile0600(const std::string& path,
                           const std::string& content);
void WriteUpdateStatus(const std::string& state,
                              const std::string& detail);
void SaveProfileNow();
void NoteProfileBaseline();  // CUSR-01: أساس دمج unknown عند التحميل
// WAVE15-UI: المتصفح الافتراضي فعليًا (مقابل
// BraveDefaultBrowserWorker::SetAsDefaultImpl في شبكة
// Brave، وDefaultBrowserMonitor المترجم عندنا بلا مستهلك
// مضيف قبلها). Linux: .desktop للمستخدم + xdg-settings/
// xdg-mime + تحقق بالقراءة. Windows: فتح صفحة إعدادات
// النظام (UserChoice لا يُكتب صامتًا) والحالة غير مقروءة
// هنا فتُعلن كما هي. detail للسجل وحده بلا أسرار.
bool MakeDefaultBrowser(std::string* detail);
bool IsDefaultBrowser(std::string* current);
std::string CustomFiltersTextFor(const std::string& dir);
std::string EnsureWsDecideToken(const std::string& dir);
// موجة 15ب: token جلسة farbling من عملية المتصفح
// (عادية: واحد لكل عملية؛ خاصة: جديد لكل نافذة).
std::string FarblingSessionToken(bool private_window);
std::string ReadWsDecideToken(const std::string& dir);
std::string SharedWorkerGuardPrelude(const std::string& token);
size_t PruneHistoryViaLink(std::vector<std::string>* lines,
                                  long long now_unix,
                                  long long retention_days_pref);
void LogServicesGates(const std::string& profile_dir);
std::map<std::string, std::string> CefServiceEvent(
    const std::string& event, const std::string& fields);
// wave9-C: غلاف onyx_linked_crates_event؛ يسجّل
// action/gate وملخصًا آمنًا وحده (لا رابط/مسار).
std::map<std::string, std::string> LinkedCratesEvent(
    const std::string& event, const std::string& fields);
std::map<std::string, std::string> HostSurfaceEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out = nullptr);
std::map<std::string, std::string> GateBoundaryEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out = nullptr);
std::map<std::string, std::string> ParseTsvMeta(const std::string& raw);
std::string OriginOf(const std::string& url);
std::string UrlEncode(const std::string& s);
std::string WalletPctDecode(const std::string& s);
bool IsStage45Page(const std::string& page);
bool IsStage6Page(const std::string& page);
bool IsStage7Page(const std::string& page);
std::string InternalTabTitle(const std::string& page);
bool IsHostPage(const std::string& page);
bool IsInternalPage(const std::string& page);
std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir = "");
std::string Stage45Action(const std::string& page,
                                 const std::string& query,
                                 const std::string& dir = "");
void WipeString(std::string* s);
std::string InternalActionBody(const std::string& page,
                                     const std::string& body,
                                     const std::string& dir,
                                     bool private_window);
bool ReadInternalPostBody(CefRefPtr<CefRequest> request,
                                 std::string* out);
std::string Stage7FetchSpec(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir);
std::string Stage7Ingest(const std::string& kind,
                                const std::string& dir,
                                const std::string& meta,
                                const std::string& body);
std::string UnescField7(const std::string& v);
void SyncPermissionContentSettings(CefRefPtr<CefRequestContext> ctx,
                                          const std::string& dir);
void SyncScriptsContentSetting(CefRefPtr<CefRequestContext> ctx,
                                      const std::string& host,
                                      bool blocked);
void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx = nullptr);
void ApplyPdfPreference(CefRefPtr<CefRequestContext> ctx,
                               const std::string& dir,
                               const char* label);
void ApplyNoSuggestPreference(CefRefPtr<CefRequestContext> ctx,
                              const char* label);
void UpsertDownloadRecord(const std::string& dir, uint32_t id,
                                 const std::string& url,
                                 const std::string& name, int64_t received,
                                 int64_t total, const std::string& state);
uint32_t RecordIdForDownload(const std::string& dir, uint32_t cef_id,
                                    const std::string& url);
void ForgetDownloadMapping(const std::string& dir, uint32_t record);
std::string DataUrl(const std::string& html);
std::string InternalLoadUrl(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir,
                                   const std::string& html);
bool IsPlayerFileUrl(const std::string& url);
void RemovePlayerFile(const std::string& dir);
std::string ResolveInput(const std::string& raw);
// FIX-A: رابط بحث بمحرك البروفايل المختار، أو فارغ
// إن لم يُختر محرك بعد (لا بحث قبل الاختيار).
std::string ChosenSearchUrl(const std::string& query);
std::string HostPageHtml(const std::string& page, bool private_window);
std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar,
                                    const std::string& settings_section,
                                    int settings_scroll,
                                    bool private_window);
// MTR-03: تطبيع قسم/تمرير إعدادات وارد من رابط داخلي؛
// قسم مجهول يرجع get-started وتمرير يُقصّ لنطاق آمن.
std::string NormalizeSettingsSection(const std::string& raw);
int NormalizeSettingsScroll(const std::string& raw);
// MTR-05: آخر موقع حُجب من بلاطات frecency في هذه
// الجلسة لتراجع واحد (HandleUndoMostVisitedTileAction
// في Brave يفك آخر محظور وحده)؛ فارغ = لا تراجع.
extern std::string g_last_blocked_shortcut;
// MTRR-04: إشعار تراجع على NTP نفسه كما Brave
// (notification.tsx: نص + تراجع + استعادة الكل عند
// الحجب + إغلاق، وإغلاق تلقائي بعد 3000ms؛
// HandleUndoMostVisitedTileAction يفك آخر محظور أو
// UndoCustomLinkAction للمفضلة). حالة جلسة واحدة:
// آخر حذف فقط، تنتهي بعد 3ث أو بالإغلاق/التراجع.
struct NtpUndoNotice {
  std::string kind;  // "" | "blocked" | "favorite"
  std::string url;
  std::string title;  // للمفضلة: لإعادتها كما كانت
  int index = -1;     // موضع المفضلة الأصلي
  double expires_s = 0;  // NowS() + 3
};
extern NtpUndoNotice g_ntp_undo;
bool TakePendingRedirect(uint64_t id, PendingRedirect* out);
double ClampScroll(double v);
std::string TruncateUtf8(std::string v, size_t max_bytes);
std::string NavStorableUrl(const std::string& url);
std::string PdfUrlBase(const std::string& url);
double NowS();
std::string SessionPath();
std::string UnescField(std::string v);
std::string EscField(std::string v);
void ApplyOnyxTheme(CefRefPtr<CefWindow> window);
// Fix D: مظهر موحد من محلل واحد (appearance.h).
// الوضع من البروفايل (appearance_mode، وهجرة theme
// القديمة)، والفعلي داكن/فاتح بعد كشف نظام التشغيل.
// كل الأسطح تأخذ من هنا: كروم HTML، صفحات داخلية،
// منبثقات/قوائم CEF، شريط جانبي وإشارات، وCEF
// color scheme للويب (لا فرض داكن إلا فعليًا داكن).
onyx::appearance::Mode AppearanceMode();
bool AppearanceDark();
const onyx::appearance::Palette& AppearancePalette();
cef_color_t AppearanceColor(onyx::appearance::Rgb c);
std::string ThemedInternalHtml(const std::string& html);
void ApplyAppearanceToContext(CefRefPtr<CefRequestContext> ctx);
CefRefPtr<CefImage> MakeFaviconImage(const std::string& bytes);
std::string FaviconDataUri(const std::string& bytes);
cef_color_t GroupChipColor(int group_id, bool* black_text,
                                  int color_index = -1);
void StartUpdateCheck(bool apply, int delay_seconds);
// ui_surfaces.h (أسطح TEAM17) يُضمَّن مرة واحدة في stage7_pages.cc؛
// هذان غلافان خارجيان حول تعريفيه static بلا تغيير سلوك.
std::string StartPageHtml(int blocked, int edit_index,
                          bool private_window);
std::string SettingsHtml(const std::string& section, int scroll,
                         bool private_window);
// Stage1RenderHandler معرّف في stage7_render.cc وحده.
CefRefPtr<CefRenderProcessHandler> MakeStage1RenderHandler();
