// ONYX RUST — موجة 9: تقسيم مسؤوليات ShellWindow إلى مكونات
// مملوكة حقيقية (حالة + دوال) على نمط BrowserView/controllers
// في Brave، بلا تغيير سلوك أو واجهة مستخدم. كل مكوّن يملك
// حالته ودوال مجاله، ويرجع للمضيف ShellWindow بمؤشر host_
// (عمره عمر النافذة نفسها) للمندوبين والحالة المشتركة.
#pragma once

#include "stage7_host.h"
#include "stage7_popups.h"

// أحداث الصفحة والروابط الداخلية وPDF والبحث داخل الصفحة والأسطح المضيفة — يملكها ShellWindow.
class PageController {
 public:
  explicit PageController(ShellWindow* host) : host_(host) {}
  void LoadEnded(int browser_id, const std::string& url, int status);
  void LoadingStateChanged(int browser_id, bool is_loading);
  void AddressChanged(int browser_id, const std::string& url);
  // موجة 17أ: تسجيل زيارة تاريخ + حدث تنقّل LinkedCrates
  // لمسارَي LoadEnded وتنقّل SPA داخل المستند معًا،
  // فلا نسختان تتباعدان. reason: load|spa للسجل.
  void RecordNavigationVisit(int tab_index, const std::string& url,
                             const char* reason);
  void TitleChanged(int browser_id, const std::string& title);
  // post_state: 0 تنقّل عادي، 1 جسم POST مقروء،
  // 2 POST/طريقة مرفوضة (لا تنفيذ، تحميل الأساس فقط).
  bool HandleInternalUrl(int browser_id, const std::string& url,
                       const std::string& post_body = "",
                       int post_state = 0);
  void PrintActive(bool to_pdf);
  // TEAM14-INTEGRATION: قرار PDF بنوع المحتوى من
  // خيط IO يُرحَّل هنا (خيط UI)، وعدّاد بحث الشريط
  // من CefFindHandler عبر حالة Rust لكل متصفح.
  void NotePdfDecision(int browser_id, const std::string& url, int code);
  // TEAM15-HOST: إشارة جاهزية مكوّن العارض نفسه
  // (عدد صفحات معلن) من مراقب DevTools.
  void NotePdfViewerReady(int browser_id, int pages);
  bool PdfDrmUnlicensed(int browser_id);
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
  void ApplySetting(const std::string& key, const std::string& val);
  bool HandleNewTabAction(const std::map<std::string, std::string>& params);
  // CORE-CUSTOMIZE-BACKGROUND-LIST: نتيجة منتقي ملفات
  // الصور المخصصة المتعدد (فارغ = إلغاء)؛ إضافة
  // للقائمة حتى 48 بتحقق/نسخ/حفظ أو رفض معلن لكل ملف.
  void OnCustomBackgroundChosen(
      const std::vector<std::string>& paths);
  void SavePageHtml();
  void OpenDevTools();
  void CopyTextViaPage(const std::string& text);
  void SearchSelection(const std::string& text);
  void ShowFindBar();

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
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
  CefRefPtr<CefOverlayController> pdf_overlay_;
  bool host_tick_started_ = false;
};

// الاستخراج والجلب والأيقونات وShields وترقية HTTPS — يملكها ShellWindow.
class FetchController {
 public:
  explicit FetchController(ShellWindow* host) : host_(host) {}
  struct PendingFetch {
  std::string spec, page, query;
  int browser_id = 0;
  int chunk = 0;
  int total = 1;
};
void FaviconUrlsChanged(int browser_id,
                        const std::vector<std::string>& urls);
void FetchFaviconFallback(size_t index, const std::string& page_url);
void FaviconFetched(int browser_id, const std::string& page_url,
                    int status, const std::string& bytes, bool truncated);
onyx::SiteShields SiteShieldsFor(const std::string& host);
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
                             int mode);
// S23-05: قياسي يرجع http عند فشل الترقية؛ صارم لا.
// يعيد رابط الرجوع أو فارغًا. العدّاد عند النجاح فقط.
std::string HttpsFallbackFor(int browser_id, bool failed);
int SiteBlockedCount(const std::string& host);
// موجة 15ب: kind قسم لوحة Shields (0 إعلانات،
// 1 سكربتات، 2 بصمة، 3 كوكيز، 4 HTTPS).
void NoteBlocked(bool third_party, const std::string& site_host,
                 const std::string& url, int kind = 0);
// موجة 15ب: قرار لوحة لا يمسّ إحصاء إعلانات
// البروفايل (كوكي مسقَطة/مجرّدة، ترقية HTTPS):
// عدّاد الموقع الكلي وسجل اللوحة فقط.
void NotePanelDecision(const std::string& site_host,
                       const std::string& label, int kind);
// موجة 15ب: بيانات لوحة الموقع TSV للرسم (خاصة من
// ذاكرة النافذة، عادية من سجل Rust).
std::string ShieldsPanelTsv(const std::string& host);
// موجة 15ب: تصفير عدّادات/لوحة موقع عند تنقّل
// لمضيف آخر (خاصة محليًا، عادية في Rust).
void ResetSiteCounts(const std::string& host);
void NoteHttpsUpgrade(const std::string& site_host = "");
void HandleShieldsAction(int action);
int BlockedHere() const;

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  bool RecordPrivatePanel(const std::string& site_host,
                          const std::string& label, int kind);
  ShellWindow* host_;
std::map<std::string, onyx::SiteShields> private_sites_;
std::map<int, std::pair<std::string, int>> https_pending_;
std::map<int, std::pair<std::string, int>> pending_extract_;
int extract_nonce_ = 0;
std::vector<CefRefPtr<CefURLRequest>> fetches_;
std::vector<CefRefPtr<CefURLRequest>> favicon_fetches_;
std::vector<PendingFetch> fetch_queue_;
// يُزامَن من البروفايل
int blocked_here_ = 0;
// TEAM9: عدّاد محجوب الخاصة محلي للنافذة؛ العدّاد
// العام في Rust للعادية، وعرضه في لوحة خاصة كان
// يعرض أرقام العادية (تسرب واجهة).
std::map<std::string, int> private_blocked_counts_;
std::set<std::string> private_blocked_seen_;
// موجة 15ب: لوحة خاصة في ذاكرة النافذة وحدها
// (عدّادات أقسام + تفاصيل مدمجة بسقف 128 كما سجل
// Rust) تموت بإغلاقها؛ لا روابط خاصة في Rust العام.
struct PrivatePanelCounters {
  long long kind[5] = {0, 0, 0, 0, 0};
};
struct PrivatePanelEntry {
  int kind;
  std::string label;
  long long count;
};
std::map<std::string, PrivatePanelCounters> private_panel_counters_;
std::map<std::string, std::vector<PrivatePanelEntry>>
    private_panel_entries_;
};

// طلبات المحفظة وتوقيعها وRPC — يملكها ShellWindow.
class WalletController {
 public:
  explicit WalletController(ShellWindow* host) : host_(host) {}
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

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
};

