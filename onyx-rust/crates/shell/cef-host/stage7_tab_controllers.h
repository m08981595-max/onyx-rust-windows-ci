// ONYX RUST — موجة 9: تقسيم مسؤوليات ShellWindow إلى مكونات
// مملوكة حقيقية (حالة + دوال) على نمط BrowserView/controllers
// في Brave، بلا تغيير سلوك أو واجهة مستخدم. كل مكوّن يملك
// حالته ودوال مجاله، ويرجع للمضيف ShellWindow بمؤشر host_
// (عمره عمر النافذة نفسها) للمندوبين والحالة المشتركة.
#pragma once

#include "stage7_host.h"

// ملكية التبويبات وعملياتها وسحبها — يملكها ShellWindow.
class TabController {
 public:
  explicit TabController(ShellWindow* host) : host_(host) {}
  struct ClosedTab { std::string url, title; TabNavState nav; };
  // HARD-01: بدء تدمير متصفح تبويب للتعليق/الإغلاق.
  void DestroyTabBrowser(Tab& tab);
  void CreateTabBrowser(Tab& tab, const std::string& load_url);
  void ArmPendingScroll(Tab& tab);
  // S23-01 + C6-FIX-HOST (REVSEC-04): تنقّل onyx:// مسموح
  // فقط إن كان التبويب الحالي صفحة داخلية صريحة عند
  // المضيف (tab.url يضبطها LoadIntoTab/OpenTab قبل
  // التحميل، وفعل المستخدم من شريط العنوان/القائمة يمر
  // بهما مباشرة لا بهذه البوابة). الفارغ وabout:blank
  // لم يعودا سماحًا: محتوى ويب يملك سياق about:blank أو
  // تبويب لم يُحدَّث بعد لا يجتاز إلى فعل داخلي GET/POST.
  bool InternalNavigationAllowed(int browser_id);
  void OpenTab(const std::string& url, bool activate = true,
             bool pinned = false, bool suspended = false,
             const std::string& title = "", int group_id = 0,
             const std::string& group_name = "", bool muted = false,
             int group_color = -1,
             const TabNavState& nav = TabNavState());
  void PollTabDrag();
  void StartTabDragPoll();
  std::string LoadUrlFor(const std::string& url,
                         const std::string& settings_section = "",
                         int settings_scroll = 0);
  void CloseTab(size_t index);
  void ActivateTab(size_t index);
  // SOAK-04: فتح تبويبات الإقلاع المؤجلة على دفعات.
  void OpenDeferredTabs();
  void MoveTab(size_t from, size_t to);
  void TogglePin(size_t index);
  void GroupTabNew(size_t index);
  void UngroupTab(size_t index);
  void JoinGroup(size_t index, int group_id);
  void DuplicateTab(size_t index);
  void CloseOthers(size_t index);
  void CloseRight(size_t index);
  void CloseDuplicates(size_t keep_index);
  void CloseGroup(int group_id);
  void RenameGroup(int group_id, const std::string& name, int color_index);
  void ReopenClosedAt(size_t index);
  Tab* ActiveTab();
  CefRefPtr<CefBrowser> ActiveBrowser();
  // REGR-06: تبويب داخلي برابطه onyx:// (إطاره data:
  // لأن الصفحات الداخلية تُعرض DataUrl).
  bool IsInternalTabBrowser(int browser_id);
  int TabIndexForBrowser(int browser_id);
  size_t PinnedCount() const;
  void LoadIntoTab(Tab& tab, const std::string& url);

 private:
  friend class ShellWindow;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
  // ملكية اللوحة
  std::set<int> collapsed_groups_;
  int next_group_id_ = 1;
  size_t menu_tab_index_ = 0;
  std::vector<Tab> tabs_;
  // HARD-01: عروض متصفحات بدأ إغلاقها ولم يصل DoClose
  // بعد (إغلاق غير متزامن محتمل)؛ تُزال وتُسقط مراجعها
  // في BrowserDoClose/BrowserClosed فلا تتسرب ولا تصطدم
  // باستئناف التبويب نفسه بعرض جديد.
  std::vector<CefRefPtr<CefBrowserView>> closing_views_;
  // SOAK-04: تبويبات إقلاع لم تُفتح بعد (فتح متدرج)؛
  // تُحفظ في الجلسة عند إغلاق مبكر ولا تُفتح بعد الإغلاق.
  std::vector<InitialTab> pending_deferred_tabs_;
  // TEAM9/VIS-02: سحب تبويب بماوس حقيقي عبر X11
  // (CEF Views بلا أحداث ماوس للعروض): استطلاع موضع
  // المؤشر وحالة الزر، والقرار/العتبة/الترتيب في Rust
  // DragSession عبر FFI. ويندوز بوابة صريحة لاحقة.
  std::vector<std::pair<size_t, CefRefPtr<CefPanel>>> tab_pills_;
  bool drag_polling_ = false;
  bool drag_button_down_ = false;
  bool drag_active_ = false;
  int drag_from_ = -1;
  // SUSP-01
  std::vector<ClosedTab> closed_tabs_;
  // أسطر كاملة بوقتها
  size_t active_ = 0;
};

// دورة حياة متصفحات التبويبات والتعليق وحالة التنقل — يملكها ShellWindow.
class TabLifecycleController {
 public:
  explicit TabLifecycleController(ShellWindow* host) : host_(host) {}
  struct PendingIdentity { std::string kind; int pid; std::string start; int attempts = 0; };
  // أفعال يستدعيها العميل
  void BrowserCreated(int browser_id);
  // SUSPMR-05: هوية عارض تبويب/منبثقة لا تُقبل إلا
  // لمتصفح معروف بدوره (مربوط بعرض تبويب أو غير مربوط
  // كمنبثقة)؛ وصولها قبل BrowserCreated يُعلَّق ويُحسم
  // عنده، فلا قبول أعمى ولا رفض سباق.
  void NoteRendererIdentity(int browser_id, const std::string& kind,
                          int pid, const std::string& start,
                          int attempts = 0);
  // HARD-01: إتمام إغلاق متصفح تبويب (هدم عرضه وإسقاط
  // مرجعه) من DoClose؛ false لغير التبويبات (منبثقة).
  bool BrowserDoClose(CefRefPtr<CefBrowser> browser);
  void BrowserClosed(int browser_id);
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
  // TEAM29: رجوع/تقدم موحّد (شريحة حية أو سجل مضيف)
  // لزرّي الكروم وAlt+سهم في المحتوى والكروم.
  void BackForward(bool back);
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

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
  std::set<int> known_tab_browsers_;
  std::set<int> known_popup_browsers_;
  std::map<int, PendingIdentity> pending_identities_;
  // R7F-02: فعل reliability في رابط ابتدائي يُنفذ بعد
  // إنشاء التبويب وتفعيله (PrintActive يحتاج تبويبًا نشطًا).
  bool pending_initial_print_ = false;
  bool pending_initial_suspend_ = false;
  double last_scroll_save_s_ = -1e9;
  // TABSTATE خنق حفظ تمرير
  bool force_suspend_retry_pending_ = false;
};

