// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: إعلانات مشتركة + أنواع + layout/color
#pragma once

// ONYX RUST — مضيف مرحلة 6 فوق 4 و5 و2 و3: تعليق تبويبات فعلي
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
// حدود صريحة: أيقونات نصية لا متجهات Brave، لا سحب تبويبات،
// لا اقتراحات omnibox، قوائم سياق CEF الافتراضية. كلها عيوب
// مرقمة في docs/CORE-STAGE1-AR.md، ولا ادعاء توأم هنا.

#include <algorithm>
#include <chrono>
#include <ctime>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <functional>
#include <map>
#include <mutex>
#include <set>
#include <vector>
#include <cerrno>
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#include "sandbox_gate.h"
#include "stage23_core.h"
// حدود المحرك Rust فعليًا (R-01): قرار/حقن/عدّاد/عنوان من
// crates/shell/src/ffi.rs خلف EngineBoundary.
extern "C" {
int onyx_shields_decide(const char*, const char*, const char*, int, const char*);
// TEAM9: فك إخفاء CNAME حي في مسار طلبات stage6 كما
// stage7 (نفس مدخل FFI؛ أول طلب مموّه مرشح ينتظر
// امتلاء الكاش انتظارًا محدودًا داخل Rust).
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
                                 int, int, const char*, const char*,
                                 long long*, char*, int, int*);
char* onyx_link_history_prune_alloc(const char*, long long, int, long long*,
                                    long long*, int*);
void onyx_link_free(char*, long long);
int onyx_link_new_tab(long long, int, long long, long long*);
int onyx_link_download_complete(const char*, long long, const char*,
                                const char*, const char*);
int onyx_link_services_rows(const char*, char*, int);
// TF-08: عزل حالة التكامل العابرة عند إغلاق خاصة.
void onyx_link_reset_transient_state();
long long onyx_note_blocked(const char*, const char*);
long long onyx_site_blocked_count(const char*);
void onyx_reset_site_count(const char*);
int onyx_strip_cookie(const char*, const char*, int);
int onyx_https_upgrade(const char*, int, char*, int);
int onyx_resolve_input(const char*, const char*, char*, int);
int onyx_stage45_page(const char*, const char*, const char*, char*, int);
int onyx_stage45_action(const char*, const char*, const char*, char*, int);
int onyx_stage45_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_stage6_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_gpc_effective(int, int);
int onyx_permission_decide(const char*, const char*, int);
int onyx_extension_scripts(const char*, const char*, char*, int);
int onyx_extension_scripts_frame(const char*, const char*, int, char*, int);
int onyx_safe_download_name(const char*, const char*, const char*, char*, int);
int onyx_is_dangerous_file(const char*);
int onyx_permission_names(int, int, char*, int);
int onyx_stage6_page(const char*, const char*, const char*, char*, int);
int onyx_stage6_action(const char*, const char*, const char*, char*, int);
int onyx_tab_should_suspend(long long, int, int, int, long long);
}


#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_color_ids.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_display_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_download_item.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_cookie.h"
#include "include/cef_load_handler.h"
#include "include/cef_permission_handler.h"
#include "include/cef_process_message.h"
#include "include/cef_menu_model.h"
#include "include/cef_menu_model_delegate.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_resource_handler.h"
#include "include/cef_response.h"
#include "include/cef_task.h"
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
#include "include/views/cef_textfield.h"
#include "include/views/cef_textfield_delegate.h"
#include "include/views/cef_window.h"
#include "include/views/cef_window_delegate.h"
#include "include/wrapper/cef_closure_task.h"
#include "include/wrapper/cef_helpers.h"

// أبعاد Brave (مرآة crates/shell/src/brave_layout.rs).
namespace layout {
constexpr int kTabHeight = 32;
constexpr int kTabStripHeight = 40;
constexpr int kTabGap = 4;
constexpr int kToolbarHeight = 40;
constexpr int kLocationBarHeight = 32;
constexpr int kToolbarButton = 28;
constexpr int kBookmarksBarHeight = 32;  // ليست في brave-core: عيب مفتوح
constexpr int kTabMaxWidth = 240;        // حد Chromium: عيب مفتوح
constexpr int kTabMinWidth = 48;         // حد Chromium: عيب مفتوح
}  // namespace layout
namespace color {
constexpr cef_color_t kBlack = CefColorSetARGB(255, 0, 0, 0);
constexpr cef_color_t kWhite = CefColorSetARGB(255, 255, 255, 255);
constexpr cef_color_t kBg = CefColorSetARGB(255, 10, 10, 10);
constexpr cef_color_t kSurface = CefColorSetARGB(255, 26, 26, 26);
constexpr cef_color_t kSurfaceHover = CefColorSetARGB(255, 42, 42, 42);
constexpr cef_color_t kBorder = CefColorSetARGB(255, 64, 64, 64);
constexpr cef_color_t kMuted = CefColorSetARGB(255, 168, 168, 168);
}  // namespace color

class ShellWindow;
class ShellClient;
class ShieldsPopup;
class PermissionPopup;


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
  double last_active_s = 0.0;  // steady-clock seconds
};
struct InitialTab {
  std::string url;
  std::string title;
  bool pinned = false;
  bool suspended = false;
};
enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnTabBase = 100, kBtnTabCloseBase = 1000,
};
enum MenuId {
  kMenuNewTab = 1, kMenuPrivate, kMenuBookmarks, kMenuHistory,
  kMenuDownloads, kMenuSettings, kMenuFind, kMenuExit,
  kMenuPasswords = 20, kMenuPermissions, kMenuClearData, kMenuExtensions, kMenuWallet,
  kMenuReliability = 30, kMenuImport, kMenuUpdate, kMenuAccessibility,
  kMenuPrint, kMenuSavePdf, kMenuSuspendInactive,
};
enum AcceleratorId {
  kAccelNewTab = 1, kAccelCloseTab, kAccelOmnibox, kAccelReload,
  kAccelFind, kAccelZoomIn, kAccelZoomOut, kAccelZoomReset, kAccelReopen, kAccelPrint,
};

// متغيرات ودوال مشتركة بين وحدات الترجمة (تعريفاتها في ملفات .cc).
extern std::chrono::steady_clock::time_point g_t0;
extern Options g_opt;
extern int g_blocked_total;
extern int g_windows_open;
extern onyx::Profile g_profile;
extern std::string g_profile_dir;
extern std::string g_initial_private_dir;
extern std::map<uint32_t, CefRefPtr<CefDownloadItemCallback>>
    g_download_callbacks;
extern std::map<uint32_t, PendingDownload> g_pending_downloads;
void Log(const char* tag, const std::string& msg);
std::string StripQuery(const std::string& url);
std::string SafeUrlForLog(const std::string& url);
bool MakePrivateTempDir(const char* tmpl_literal, std::string* out);
bool RemovePrivateTree(const std::string& path);
bool WriteFile0600Atomic(const std::string& path,
                                const std::string& content);
bool AppendFile0600(const std::string& path,
                           const std::string& content);
void SaveProfileNow();
std::string CustomFiltersTextFor(const std::string& dir);
onyx::Profile RequestProfileFor(const std::string& dir);
size_t PruneHistoryViaLink(std::vector<std::string>* lines,
                                  long long now_unix,
                                  long long retention_days_pref);
void LogServicesGates(const std::string& profile_dir);
std::string UrlEncode(const std::string& s);
bool IsStage45Page(const std::string& page);
bool IsStage6Page(const std::string& page);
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
void SyncPermissionContentSettings(CefRefPtr<CefRequestContext> ctx,
                                          const std::string& dir);
void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx = nullptr);
void UpsertDownloadRecord(const std::string& dir, uint32_t id,
                                 const std::string& url,
                                 const std::string& name, int64_t received,
                                 int64_t total, const std::string& state);
std::string DataUrl(const std::string& html);
std::string ResolveInput(const std::string& raw);
std::string L(const char* ar, const char* en);
std::string StartPageHtml(int blocked);
std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar);
bool TakePendingRedirect(uint64_t id, PendingRedirect* out);
double NowS();
std::string SessionPath();
std::string EscField(std::string v);
// Stage1RenderHandler معرّف في stage6_render.cc وحده.
CefRefPtr<CefRenderProcessHandler> MakeStage1RenderHandler();
