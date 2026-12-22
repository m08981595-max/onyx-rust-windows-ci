// ONYX RUST — موجة 9: تقسيم مسؤوليات ShellWindow إلى مكونات
// مملوكة حقيقية (حالة + دوال) على نمط BrowserView/controllers
// في Brave، بلا تغيير سلوك أو واجهة مستخدم. كل مكوّن يملك
// حالته ودوال مجاله، ويرجع للمضيف ShellWindow بمؤشر host_
// (عمره عمر النافذة نفسها) للمندوبين والحالة المشتركة.
#pragma once

#include "stage7_host.h"
#include "stage7_chrome_controllers.h"

// سجل التصفح واحتفاظه والعلامات — يملكها ShellWindow.
class HistoryController {
 public:
  explicit HistoryController(ShellWindow* host) : host_(host) {}
  // LINK-05 (TEAM7-HOST): احتفاظ التاريخ في كل مسار حي
  // عند المضيف — تحميل/تسجيل/استيراد/فعل تاريخ — بقاعدة
  // Rust نفسها (افتراضي 90، -1 للأبد) من pref البروفايل.
  // الأسطر الكاملة (وقت/رابط/عنوان) هي مصدر الحقيقة؛
  // الحفظ لا يفقد الوقت والعنوان كما كان.
  void RefreshHistoryFromLines();
  void SaveHistory();
  // يعيد قراءة الملف (Rust قد كتبه استيرادًا/حذفًا) ثم
  // يقصّ المنتهي ويعيد كتابته مقصوصًا إن قصّ شيئًا.
  // خاصة لا تلمس سجل العادية أصلًا (S45-01).
  void PruneHistoryRetention(const char* reason);
  void LoadHistory();
  void ClearHistoryMemory();
  void AddBookmarkForActive();

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
  std::vector<std::pair<std::string, std::string>> history_pairs_;
  double last_history_prune_s_ = -1e9;
  std::vector<std::string> history_;
  std::vector<std::string> history_lines_;
};

// لوحة التنزيلات والتحكم بها واستئنافها — يملكها ShellWindow.
class DownloadsController {
 public:
  explicit DownloadsController(ShellWindow* host) : host_(host) {}
  bool DownloadControl(const std::map<std::string, std::string>& params);
  // مجلد تنزيلات النافذة: خاصة في Downloads المستخدم،
  // والعادية في download_dir المضبوط المطلق أو مجلدها.
  std::string DownloadDir() const;
  void DownloadOpenReveal(uint32_t id, const std::string& name, bool reveal);
  void StartRangeResume(uint32_t id, const std::string& url,
                      const std::string& name, int64_t have);
  void ShowDownloadsPanel();
  void HideDownloadsPanel();
  void RefreshDownloadsPanel();

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class SessionController;
  ShellWindow* host_;
  // Brave: fixed DIP size, DPI only
  bool dl_panel_open_ = false;
  CefRefPtr<DownloadsPopup> dl_popup_;
  int dl_popup_browser_id_ = 0;
  std::string last_dl_json_;
  std::string DownloadsJson(int* active_out);
};

// حفظ الجلسة وحالة اللقطة وأفعال الاختبار — يملكها ShellWindow.
class SessionController {
 public:
  explicit SessionController(ShellWindow* host) : host_(host) {}
  void RunTestAction(const std::string& action, const std::string& arg);
  void ApplyStateForScreenshot();
  void SaveSession(bool clean_exit = false);

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  ShellWindow* host_;
  bool session_saved_final_ = false;
  int close_nav_attempts_ = 0;
  bool state_applied_ = false;
};

