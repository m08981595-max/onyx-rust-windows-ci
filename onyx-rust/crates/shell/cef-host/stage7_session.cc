// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: جلسة/أحداث تحميل وعنوان وأيقونة/روابط داخلية/تنزيلات

#include "stage7_window.h"

void SessionController::SaveSession(bool clean_exit) {
  if (host_->private_window_) return;  // TABSTATE: خاصة لا حالة على قرص عادية
  // TABSTATE v2: أسطر nav/nave بعد سطر تبويبها تحمل سجل
  // تنقله وتمريره بحدود معلنة (50 إدخالًا، 64KiB
  // للتبويب)؛ قارئ v1 القديم لا يقرأ v2، وقارئنا يقرأ
  // الاثنين. خاصة لا تصل هنا أصلًا.
  std::string content = "onyx-session-v2\tclean=" +
                        std::to_string(clean_exit ? 1 : 0) +
                        "\tactive=" + std::to_string(host_->tabs().active_) + "\n";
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
  for (const auto& tab : host_->tabs().tabs_) {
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
  for (const auto& t : host_->tabs().pending_deferred_tabs_) {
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
void SessionController::ApplyStateForScreenshot() {
  if (state_applied_) return;
  state_applied_ = true;
  Log("STATE", g_opt.state);
  if (g_opt.state == "menu" && host_->chrome().menu_btn_) {
    CefPoint point(host_->chrome().Rtl() ? 40 : g_opt.width - 40, 76);
    host_->menus().OnMenuButtonPressed(host_->chrome().menu_btn_, point, nullptr);
  } else if (g_opt.state == "tabmenu" && host_->chrome().tab_search_btn_) {
    CefPoint point(host_->chrome().Rtl() ? g_opt.width - 40 : 40, 40);
    host_->menus().OnMenuButtonPressed(host_->chrome().tab_search_btn_, point, nullptr);
  } else if (g_opt.state == "vertical") {
    host_->strip().ToggleVerticalTabs(false);
  } else if (g_opt.state == "vertical-collapsed") {
    host_->strip().SetVerticalTabs(true, false);
    if (!host_->strip().vertical_collapsed_) host_->strip().ToggleVerticalCollapsed(false);
  } else if (g_opt.state == "sidebar") {
    host_->strip().ToggleSidebar(false);
  } else if (g_opt.state == "suggestions" && host_->chrome().omnibox_) {
    host_->chrome().omnibox_->RequestFocus();
    host_->chrome().omnibox_->SetText("git");
    host_->chrome().ShowSuggestions();
  } else if (g_opt.state == "tabops") {
    // إثبات تشغيل: تثبيت وتجميع ونقل وعمودية وشريط جانبي.
    while (host_->tabs().tabs_.size() < 4) host_->tabs().OpenTab("onyx://newtab", false);
    host_->tabs().ActivateTab(1);
    host_->tabs().TogglePin(1);
    host_->tabs().GroupTabNew(2);
    host_->tabs().JoinGroup(3, host_->tabs().tabs_[2].group_id);
    host_->tabs().MoveTab(3, 1);
    host_->strip().ToggleSidebar(false);
    Log("TABOPS_DONE", "tabs=" + std::to_string(host_->tabs().tabs_.size()) +
                           " pinned=" + std::to_string(host_->tabs().PinnedCount()) +
                           " group2=" + std::to_string(host_->tabs().tabs_[2].group_id) +
                           " group3=" + std::to_string(host_->tabs().tabs_[3].group_id));
  } else if (g_opt.state == "shields") {
    host_->menus().ShowShieldsPanel();
  } else if (g_opt.state == "groupeditor") {
    while (host_->tabs().tabs_.size() < 3) host_->tabs().OpenTab("onyx://newtab", false);
    if (host_->tabs().tabs_[1].group_id == 0) host_->tabs().GroupTabNew(1);
    host_->tabs().JoinGroup(2, host_->tabs().tabs_[1].group_id);
    host_->menus().ShowGroupEditor(host_->tabs().tabs_[1].group_id);
  } else if (g_opt.state == "siteinfo") {
    host_->menus().ShowSiteInfo();
  } else if (g_opt.state == "walletpopup") {
    // WAVE14-UI حالة لقطة: نافذة موافقة محفظة حقيقية
    // (WalletPopup نفسه) بأصل مثال وقرار يُسجَّل فقط؛
    // لا طلب موقع ولا محفظة تُفتح ولا كلمة مرور تُمرر.
    auto* popup = new WalletPopup(
        "https://example.com",
        [](std::string decision, std::string password) {
          std::fill(password.begin(), password.end(), '\0');
          Log("WALLET_POPUP_STATE_DECISION", decision);
        });
    CefWindow::CreateTopLevelWindow(popup);
  } else if (g_opt.state == "permissionpopup") {
    // موجة 18أ إثبات: PermissionPopup الحقيقي نفسه
    // (إصلاح التأجيل موجة 17أ كان مراجعة كود بلا نقر)
    // بأصل مثال وcallback فارغ؛ النقر على «رفض هذه
    // المرة» لا يكتب إذنًا ولا يفتح شيئًا.
    auto* popup = new PermissionPopup("https://example.com",
                                      1u << 12, nullptr,
                                      host_->DataDir());
    CefWindow::CreateTopLevelWindow(popup);
  } else if (g_opt.state == "downloadspopup") {
    // موجة 18أ إثبات: لوحة التنزيلات الحقيقية نفسها
    // (DownloadsPopup عبر ShowDownloadsPanel)؛ إغلاقها
    // بزر × أو فقدان التفعيل، بلا تنزيل فعلي.
    host_->downloads().ShowDownloadsPanel();
  } else if (g_opt.state == "audible") {
    // إثبات تعليق صوتي: تفعيل تبويب الوسائط حتى يبدأ
    // التشغيل بلا حجب autoplay، ثم العودة للأول فيصبح
    // صوتيًا خاملًا مقاسًا من العارض.
    if (host_->tabs().tabs_.size() > 1) {
      host_->tabs().ActivateTab(1);
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (!self->closing_ && self->tabs().tabs_.size() > 1 &&
                    self->tabs().tabs_[1].view &&
                    self->tabs().tabs_[1].view->GetBrowser()) {
                  CefMouseEvent event;
                  event.x = 640;
                  event.y = 300;
                  event.modifiers = 0;
                  auto host = self->tabs().tabs_[1].view->GetBrowser()->GetHost();
                  host->SendMouseClickEvent(event, MBT_LEFT, false, 1);
                  host->SendMouseClickEvent(event, MBT_LEFT, true, 1);
                  Log("AUDIBLE_TEST_CLICK", "");
                }
              },
              CefRefPtr<ShellWindow>(host_)),
          3000);
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (!self->closing_) self->tabs().ActivateTab(0);  // H1
              },
              CefRefPtr<ShellWindow>(host_)),
          7000);
    }
  } else if (g_opt.state == "find") {
    host_->page().ShowFindBar();
  } else if (g_opt.state == "privatepref") {
    // حالة إثبات: تغيير إعداد مستمر + إعداد جلسة داخل
    // النافذة الخاصة عبر مسار ApplySetting نفسه.
    host_->page().ApplySetting("vertical_tabs", "true");
    host_->page().ApplySetting("bookmarks_bar", "false");
  } else if (g_opt.state == "hostsurfaces") {
    // حالة إثبات/لقطة: أحداث أسطح حقيقية عبر FFI
    // نفسه ثم صفحة الأسطح تعرض المعلّق وبواباته.
    HostSurfaceEvent("drm", host_->DataDir() + "\thttps://video.example");
    HostSurfaceEvent("threat", "https://files.example/setup.exe\t\t999");
    HostSurfaceEvent("wallet",
                     "https://example.com\texample.com");
    HostSurfaceEvent("pdf", "https://example.com/doc.pdf\t595\t842");
    host_->chrome().NavigateActive("onyx://host-surfaces");
  } else if (g_opt.state == "omnibox" && host_->chrome().omnibox_) {
    host_->chrome().omnibox_->RequestFocus();
    host_->chrome().omnibox_->SelectAll(false);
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
              auto browser = self->tabs().ActiveBrowser();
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
            CefRefPtr<ShellWindow>(host_), bottom),
        2500);
    if (choose) {
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ShellWindow> self) {
                if (self->closing_) return;
                auto btn = CefLabelButton::CreateLabelButton(self, "");
                btn->SetID(100000 + 29009);  // kCtxCopyLink
                self->chrome().OnButtonPressed(btn);
              },
              CefRefPtr<ShellWindow>(host_)),
          5000);
    }
  }
}

// --- أحداث العميل ---

void TabLifecycleController::BrowserCreated(int browser_id) {
  // SUSP-05: الربط بمعرّف عرض التبويب الفعلي وحده؛
  // تخمين «أول تبويب بلا معرّف» قد يسند منبثقة لتبويب
  // مستأنف فيصل قياس/تحميل لغير صاحبه. بلا مطابقة
  // عرض لا إسناد (منبثقة/DevTools ليست تبويبًا).
  bool bound = false;
  for (auto& tab : host_->tabs().tabs_) {
    if (tab.view && tab.view->GetBrowser() &&
        tab.view->GetBrowser()->GetIdentifier() == browser_id) {
      tab.browser_id = browser_id;
      bound = true;
      break;
    }
  }
  Log("BROWSER_CREATED",
      "id=" + std::to_string(browser_id) + (bound ? "" : " unbound=1"));
  (bound ? known_tab_browsers_ : known_popup_browsers_)
      .insert(browser_id);
  auto pit = pending_identities_.find(browser_id);
  if (pit != pending_identities_.end()) {
    PendingIdentity pending = pit->second;
    pending_identities_.erase(pit);
    NoteRendererIdentity(browser_id, pending.kind, pending.pid,
                         pending.start, pending.attempts);
  }
  host_->chrome().RefreshChrome();
}
void TabLifecycleController::NoteRendererIdentity(int browser_id,
                                       const std::string& kind, int pid,
                                       const std::string& start,
                                       int attempts) {
  // SUSPMR-05: عند OnAfterCreated قد لا يكون عرض
  // التبويب مربوطًا بمتصفحه بعد فيُصنَّف unbound؛
  // إعادة فحص التبويبات عند وصول الهوية (وبإعادة
  // محاولة مؤجلة حتى 10ث) تحسم الدور بالربط الفعلي
  // لا بلحظة الإنشاء. مقاس قبل الإصلاح: رفض 5/5
  // هويات تبويب في suspend-memory.
  for (auto& tab : host_->tabs().tabs_) {
    if (tab.browser_id == browser_id ||
        (tab.view && tab.view->GetBrowser() &&
         tab.view->GetBrowser()->GetIdentifier() == browser_id)) {
      tab.browser_id = browser_id;
      known_tab_browsers_.insert(browser_id);
      known_popup_browsers_.erase(browser_id);
      break;
    }
  }
  bool known_tab = known_tab_browsers_.count(browser_id) != 0;
  bool known_popup = known_popup_browsers_.count(browser_id) != 0;
  // S900DR-05: تعليق الهوية لا يسقط صامتًا عند سقف 64،
  // والمنبثقة المجهولة لها مؤقّت إعادة كالتبويب لا اعتماد
  // على وصول BrowserCreated وحده. المهمة تحمل الهوية،
  // والسجل يعلن الامتلاء؛ القبول عند الربط يلغي الإعادة
  // بلا تكرار (stored وغيابها من الخريطة = قُبلت).
  auto schedule_retry = [&]() {
    bool stored = true;
    if (pending_identities_.size() >= 64 &&
        !pending_identities_.count(browser_id)) {
      stored = false;
      Log("RENDERER_IDENTITY_PENDING_FULL",
          "kind=" + kind + " browser=" + std::to_string(browser_id));
    } else {
      pending_identities_[browser_id] = {kind, pid, start,
                                         attempts + 1};
    }
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, int browser_id,
               std::string kind, int pid, std::string start,
               int attempts, bool stored) {
              auto it = self->lifecycle().pending_identities_.find(browser_id);
              if (it != self->lifecycle().pending_identities_.end())
                self->lifecycle().pending_identities_.erase(it);
              else if (stored)
                return;
              self->lifecycle().NoteRendererIdentity(browser_id, kind,
                                         pid, start, attempts);
            },
            CefRefPtr<ShellWindow>(host_), browser_id, kind, pid, start,
            attempts + 1, stored),
        500);
  };
  if (kind == "tab" && !known_tab) {
    if (attempts < 20) {
      schedule_retry();
      return;
    }
    Log("RENDERER_IDENTITY_REJECTED",
        "kind=" + kind + " pid=" + std::to_string(pid) +
            " browser=" + std::to_string(browser_id) +
            " role-mismatch=1");
    return;
  }
  if (!known_tab && !known_popup) {
    // منبثقة لم يصل BrowserCreated بعد؛ تُعلَّق عنده
    // وتُعاد محاولتها حتى 10ث، ثم رفض معلن لا صمت.
    if (attempts < 20) {
      schedule_retry();
      return;
    }
    Log("RENDERER_IDENTITY_REJECTED",
        "kind=" + kind + " pid=" + std::to_string(pid) +
            " browser=" + std::to_string(browser_id) +
            " role-unknown-timeout=1");
    pending_identities_.erase(browser_id);
    return;
  }
  if ((kind == "tab") != known_tab) {
    Log("RENDERER_IDENTITY_REJECTED",
        "kind=" + kind + " pid=" + std::to_string(pid) +
            " browser=" + std::to_string(browser_id) +
            " role-mismatch=1");
    return;
  }
  Log(kind == "tab" ? "TAB_RENDERER" : "POPUP_RENDERER",
      "pid=" + std::to_string(pid) + " start=" + start +
          " browser=" + std::to_string(browser_id));
}
void TabLifecycleController::BrowserClosed(int browser_id) {
  known_tab_browsers_.erase(browser_id);
  known_popup_browsers_.erase(browser_id);
  pending_identities_.erase(browser_id);
  onyx_pdf_find_close(browser_id);  // TEAM14 جلسة بحثه تنتهي معه
  // HARD-01: أي مرجع عرض معلّق لهذا المتصفح يُسقط هنا
  // إن دُمّر بهدم النافذة دون DoClose، فلا يتسرب.
  for (size_t i = 0; i < host_->tabs().closing_views_.size(); ++i) {
    CefRefPtr<CefBrowser> view_browser = host_->tabs().closing_views_[i]->GetBrowser();
    if (view_browser && view_browser->GetIdentifier() == browser_id) {
      host_->tabs().closing_views_.erase(host_->tabs().closing_views_.begin() +
                           static_cast<long>(i));
      break;
    }
  }
  Log("BROWSER_CLOSED", "id=" + std::to_string(browser_id) +
                            " closing_views=" +
                            std::to_string(host_->tabs().closing_views_.size()));
}
// موجة 17أ: زيارة تنقّل واحدة (تحميل كامل أو SPA
// داخل المستند) تصل LinkedCrates وتُسجَّل تاريخًا
// بمسار واحد. قبلها كان التسجيل عند LoadEnded وحده
// فتنقّل pushState/hash لا تاريخ له ولا حدث خدمات
// (عيب wave9-C المعلن في تعليق LoadEnded نفسه).
void PageController::RecordNavigationVisit(int i, const std::string& url,
                                           const char* reason) {
  if (i < 0 || i >= static_cast<int>(host_->tabs().tabs_.size()) ||
      url.rfind("http", 0) != 0)
    return;
  int browser_id = host_->tabs().tabs_[i].browser_id;
  {
    std::string clean_url = url;
    for (auto& c : clean_url)
      if (c == '\t' || c == '\n' || c == '\r') c = ' ';
    LinkedCratesEvent(
        "navigation",
        std::string(host_->private_window_ ? "1" : "0") + "\t" +
            std::to_string(browser_id) + "\t" + clean_url);
  }
  host_->tabs().tabs_[i].last_visit_recorded_url = url;
  // سجل بطابع زمني وعنوان (S45-04) حتى يعمل حذف بمدى وبحث.
  if (host_->private_window_) return;
  std::string title = host_->tabs().tabs_[i].title;
  for (auto& c : title) if (c == '\t' || c == '\n') c = ' ';
  std::string clean_url = StripUserinfo(url);  // TABR-01
  for (auto& c : clean_url) if (c == '\t' || c == '\n') c = ' ';
  if (!host_->history().history_.empty() &&
      host_->history().history_.back() == clean_url)
    return;
  // LINK-05/H4: قصّ المنتهي عند التسجيل بحد 60 ثانية
  // كما كان؛ التسجيل بينهما إلحاق تزايدي.
  long long now = static_cast<long long>(std::time(nullptr));
  size_t pruned = 0;
  if (NowS() - host_->history().last_history_prune_s_ >= 60) {
    host_->history().last_history_prune_s_ = NowS();
    pruned = PruneHistoryViaLink(
        &host_->history().history_lines_, now,
        g_profile.history_retention_days);
    if (pruned > 0) host_->history().RefreshHistoryFromLines();
  }
  std::string line = std::to_string(now) + "\t" + clean_url + "\t" + title;
  host_->history().history_lines_.push_back(line);
  host_->history().history_.push_back(clean_url);
  host_->history().history_pairs_.push_back({clean_url, title});
  if (pruned > 0) {
    host_->history().SaveHistory();
    Log("HISTORY_RETENTION_PRUNED",
        "record count=" + std::to_string(pruned) + " pref_days=" +
            std::to_string(g_profile.history_retention_days));
  } else {
    AppendFile0600(g_profile_dir + "/history.txt", line + "\n");
  }
  Log("HISTORY_RECORDED",
      SafeUrlForLog(clean_url) + " reason=" + reason);
}
void PageController::LoadEnded(int browser_id, const std::string& url,
                            int status) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  // REL-001: انتهاء تحميل خلفي ليس نشاط مستخدم؛
  // تصفيره أبقى تبويبات nav ذاتية التنقل حية طوال
  // soak. النشط وحده يُصفَّر، وبوابات التعليق كما هي.
  if (i == static_cast<int>(host_->tabs().active_))
    host_->tabs().tabs_[i].last_active_s = NowS();
  Log("LOAD_END", "tab=" + std::to_string(i) +
                      " browser=" + std::to_string(browser_id) +
                      " status=" + std::to_string(status) + " " +
                      SafeUrlForLog(url));
  // TABSTATE: لقطة سجل بعد كل تحميل + استعادة تمرير
  // معلّق إن طابق الرابط المحمَّل فعلًا (إعادة توجيه
  // لرابط آخر تسقط الاستعادة، لا تمرير لصفحة غريبة).
  if (i >= 0 && url.rfind("http", 0) == 0) {
    host_->lifecycle().CaptureNavState(host_->tabs().tabs_[i]);
    Tab& tab = host_->tabs().tabs_[i];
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
                  int k = self->tabs().TabIndexForBrowser(bid);
                  if (k < 0 || self->tabs().tabs_[k].url != purl ||
                      !self->tabs().tabs_[k].view ||
                      !self->tabs().tabs_[k].view->GetBrowser())
                    return;
                  char js2[160];
                  std::snprintf(js2, sizeof(js2),
                                "(function(){try{if(window.scrollY<%.1f)"
                                "window.scrollTo(%.1f,%.1f)}catch(e){}})()",
                                py - 2, px, py);
                  self->tabs().tabs_[k].view->GetBrowser()->GetMainFrame()
                      ->ExecuteJavaScript(js2, purl, 0);
                },
                CefRefPtr<ShellWindow>(host_), bid, px, py, purl),
            700);
      } else {
        Log("TABSTATE_SCROLL_DROPPED",
            "tab=" + std::to_string(i) + " reason=url-mismatch");
      }
      tab.has_pending_scroll = false;
    }
  }
  RecordNavigationVisit(i, url, "load");
  host_->chrome().RequestCoalescedUi(false, true, false);  // H4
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
    Tab& tab = host_->tabs().tabs_[i];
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
  if (i == static_cast<int>(host_->tabs().active_)) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          if (!self->closing_) self->session().ApplyStateForScreenshot();  // H1
        }, CefRefPtr<ShellWindow>(host_)),
        600);
    if (!g_opt.pdf_out.empty()) {
      static bool pdf_done = false;
      if (!pdf_done) {
        pdf_done = true;
        CefPostDelayedTask(
            TID_UI,
            base::BindOnce([](CefRefPtr<ShellWindow> self) {
              if (!self->closing_) self->page().PrintActive(true);  // H1
            }, CefRefPtr<ShellWindow>(host_)),
            800);
      }
    }
  }
}
// SUSP-01: بدء تحميل جديد يبطل قياس صوت/نموذج السابق
// كليًا؛ اكتماله يطلب قياسًا طازجًا لصفحته الحالية.
void PageController::LoadingStateChanged(int browser_id, bool is_loading) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  host_->tabs().tabs_[i].is_loading = is_loading;
  if (is_loading) {
    host_->tabs().tabs_[i].state_measured_s = -1e9;
    host_->tabs().tabs_[i].measured_href.clear();
    host_->tabs().tabs_[i].audible = false;
    host_->tabs().tabs_[i].has_unsaved_form = false;
    host_->tabs().tabs_[i].protected_log_for_measured_s = -1e9;
  } else if ((host_->tabs().tabs_[i].url.rfind("http", 0) == 0 ||
              host_->tabs().tabs_[i].url.rfind("file://", 0) == 0) &&
             !host_->tabs().tabs_[i].suspended) {
    host_->lifecycle().RequestTabState(host_->tabs().tabs_[i], true);
  }
}
void TabLifecycleController::NoteDownloadActivity(int browser_id, int delta) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
  if (delta > 0) ++tab.active_downloads;
  if (delta < 0 && tab.active_downloads > 0) --tab.active_downloads;
  // H3: بدء/انتهاء التنزيل نشاط؛ نبضات تقدم CEF كل
  // 500ms لا تُصفّر الخمول وإلا لم يُحاول التعليق أصلًا
  // وبقي حارس active_downloads بلا اختبار/أثر.
  if (delta != 0) tab.last_active_s = NowS();
}
void PageController::AddressChanged(int browser_id, const std::string& url) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  // موجة 17أ: تنقّل داخل المستند (pushState/hash/
  // popstate) يغيّر العنوان بلا تحميل ولا LoadEnded،
  // فلا تاريخ ولا حدث LinkedCrates له قبلها. كشفه:
  // رابط http جديد مختلف بنفس الأصل (pushState لا
  // يعبر الأصل أصلًا) والتبويب غير محمِّل — تنقّل
  // كامل جارٍ is_loading فيتولاه LoadEnded وحده فلا
  // ازدواج. حد معلن: AddressChanged لتنقّل كامل قبل
  // وصول LoadingStateChanged(true) قد يُحسب SPA
  // فيصل حدث خدمات مرتين (التاريخ محمي بإلغاء تكرار
  // آخر رابط)؛ لم يُرصد في إثبات هذه الموجة.
  std::string prev_url = host_->tabs().tabs_[i].url;
  bool spa_candidate =
      url.rfind("http", 0) == 0 && prev_url.rfind("http", 0) == 0 &&
      url != prev_url && OriginOf(url) == OriginOf(prev_url);
  bool spa_navigation =
      spa_candidate && !host_->tabs().tabs_[i].is_loading;
  // موجة 17أ (إنهاء، مقاس after2): is_loading بقي
  // true عند pushState رغم LoadEnded قبله فأسقطت
  // البوابة SPA كله (العنوان تحدّث ولا تاريخ).
  // المرشح أثناء التحميل يُفحص بعد 1.5ث: إن سجّله
  // LoadEnded (تحميل كامل) سكت، وإن بقي رابط
  // التبويب بلا تسجيل فهو داخل المستند فعلًا.
  if (spa_candidate && !spa_navigation) {
    Log("SPA_CANDIDATE_DEFERRED", SafeUrlForLog(url));
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, int bid, std::string u) {
              if (self->closing_) return;
              int k = self->tabs().TabIndexForBrowser(bid);
              if (k < 0 || self->tabs().tabs_[k].url != u ||
                  self->tabs().tabs_[k].last_visit_recorded_url == u)
                return;
              Log("SPA_NAVIGATION", SafeUrlForLog(u));
              self->page().RecordNavigationVisit(k, u, "spa");
            },
            CefRefPtr<ShellWindow>(host_), browser_id, url),
        1500);
  }
  // REL-001: تغيّر عنوان تبويب خلفي (تنقّل ذاتي/SPA)
  // لا يصفّر خموله؛ تنقّل المستخدم في النشط يصفّره.
  // قياس الحالة الطازج وحماية الصوت/النموذج بلا تخفيف.
  if (url.rfind("http", 0) == 0 &&
      i == static_cast<int>(host_->tabs().active_))
    host_->tabs().tabs_[i].last_active_s = NowS();
  // SUSP-01: عنوان جديد (تنقّل/SPA/هاش) يبطل قياس
  // الصفحة السابقة؛ لا حماية ولا سماح بقياس غير صفحته.
  if (url.rfind("http", 0) == 0 && url != host_->tabs().tabs_[i].url) {
    host_->tabs().tabs_[i].state_measured_s = -1e9;
    host_->tabs().tabs_[i].measured_href.clear();
    host_->tabs().tabs_[i].audible = false;
    host_->tabs().tabs_[i].has_unsaved_form = false;
    host_->tabs().tabs_[i].protected_log_for_measured_s = -1e9;
  }
  // S7-01: عنوان تبويب المشغل يبقى onyx://playlist؛
  // مسار file: المحلي لا يدخل الشريط ولا الجلسة أبدًا.
  if (url.rfind("data:", 0) != 0 && !IsPlayerFileUrl(url)) {
    if (url.rfind("http", 0) == 0 &&
        onyx::HostOf(url) != onyx::HostOf(host_->tabs().tabs_[i].url))
      // موجة 15ب: تصفير العدّاد واللوحة معًا، وخاصة
      // محليًا لا في عدّادات العادية.
      host_->fetch().ResetSiteCounts(onyx::HostOf(url));
    host_->tabs().tabs_[i].url = url.rfind("onyx://", 0) == 0 ? StripQuery(url) : url;
  }
  if (spa_navigation) {
    Log("SPA_NAVIGATION", SafeUrlForLog(url));
    RecordNavigationVisit(i, url, "spa");
  }
  // TABSTATE: تنقّل حقيقي لرابط آخر يلغي تمريرًا
  // معلّقًا؛ about:blank الابتدائي عند إنشاء متصفح
  // الاستئناف/الرجوع لا يلغيه. ولقطة سجل تلتقط
  // التنقّل داخل الصفحة/الرجوع أيضًا.
  if (host_->tabs().tabs_[i].has_pending_scroll && url != host_->tabs().tabs_[i].pending_scroll_url &&
      (url.rfind("http", 0) == 0 || url.rfind("onyx://", 0) == 0))
    host_->tabs().tabs_[i].has_pending_scroll = false;
  if (url.rfind("http", 0) == 0) host_->lifecycle().CaptureNavState(host_->tabs().tabs_[i]);
  // تغير الأصل: أيقونة الموقع السابق لا تبقى؛ جرّب مخزن
  // مجلد البيانات فورًا (تبويب مستعاد/معلَّق يظهر أيقونته
  // قبل أي جلب)، والجلب الحي يأتي من OnFaviconURLChange.
  if (url.rfind("http", 0) == 0 &&
      host_->tabs().tabs_[i].favicon_origin != onyx::HostOf(url)) {
    host_->tabs().tabs_[i].favicon_image = nullptr;
    host_->tabs().tabs_[i].favicon_data.clear();
    host_->tabs().tabs_[i].favicon_url.clear();
    host_->tabs().tabs_[i].favicon_fallback_tried = false;
    host_->tabs().tabs_[i].favicon_origin = onyx::HostOf(url);
    char name_buf[128];
    int nn = onyx_favicon_cache_name(url.c_str(), name_buf, sizeof(name_buf));
    if (nn > 0 && !host_->DataDir().empty()) {
      std::string cache_path =
          host_->DataDir() + "/favicons/" + std::string(name_buf, nn);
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
          host_->tabs().tabs_[i].favicon_image = image;
          host_->tabs().tabs_[i].favicon_data = FaviconDataUri(bytes);
          Log("FAVICON_CACHE_HIT", onyx::HostOf(url));
          host_->chrome().RequestCoalescedUi(true, false, false);  // H4
        }
      }
    }
  }
  host_->chrome().RequestCoalescedUi(false, true, true);  // H4
}
void PageController::TitleChanged(int browser_id, const std::string& title) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0 || title.empty()) return;
  // S7-01: صفحة مشغل Playlist الداخلية تبلغ بإحداثيات زر
  // التشغيل بعد ضغط المستخدم «تشغيل»؛ نقرة موثوقة داخل
  // المشغل فقط تتجاوز حجب autoplay بصوت، بلا فتحه للويب.
  if (title.rfind("ONYX_PLAYER_CLICK ", 0) == 0 &&
      host_->tabs().tabs_[i].url == "onyx://playlist" && host_->tabs().tabs_[i].view &&
      host_->tabs().tabs_[i].view->GetBrowser()) {
    int x = 0, y = 0;
    double now = NowS();
    if (std::sscanf(title.c_str(), "ONYX_PLAYER_CLICK %d %d", &x, &y) == 2 &&
        x > 0 && y > 0 && host_->tabs().tabs_[i].player_clicks < 4 &&
        now - host_->tabs().tabs_[i].last_player_click_s >= 2.5) {
      host_->tabs().tabs_[i].player_clicks++;
      host_->tabs().tabs_[i].last_player_click_s = now;
      CefMouseEvent event;
      event.x = x;
      event.y = y;
      event.modifiers = 0;
      auto host = host_->tabs().tabs_[i].view->GetBrowser()->GetHost();
      host->SendMouseClickEvent(event, MBT_LEFT, false, 1);
      host->SendMouseClickEvent(event, MBT_LEFT, true, 1);
      Log("PLAYLIST_PLAYER_CLICK",
          std::to_string(x) + "," + std::to_string(y));
    }
    return;
  }
  bool title_changed = host_->tabs().tabs_[i].title != title;
  if (host_->tabs().tabs_[i].url.rfind("onyx://", 0) != 0) host_->tabs().tabs_[i].title = title;
  if (!title_changed) return;  // H4: لا إعادة بناء لعنوان نفسه
  // موجة 17أ: عنوان SPA يصل غالبًا بعد تسجيل زيارته
  // (pushState ثم document.title) فآخر سطر تاريخ
  // لرابط التبويب نفسه يأخذ العنوان الجديد بدل عنوان
  // الصفحة السابقة؛ خاصة لا تاريخ لها أصلًا.
  if (!host_->private_window_ &&
      host_->tabs().tabs_[i].url.rfind("http", 0) == 0 &&
      !host_->history().history_lines_.empty() &&
      !host_->history().history_.empty() &&
      host_->history().history_.back() ==
          StripUserinfo(host_->tabs().tabs_[i].url)) {
    std::string clean_title = title;
    for (auto& c : clean_title) if (c == '\t' || c == '\n') c = ' ';
    std::string& line = host_->history().history_lines_.back();
    size_t t1 = line.find('\t');
    size_t t2 =
        t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
    if (t2 != std::string::npos &&
        line.substr(t2 + 1) != clean_title) {
      line = line.substr(0, t2 + 1) + clean_title;
      if (!host_->history().history_pairs_.empty())
        host_->history().history_pairs_.back().second = clean_title;
      host_->history().SaveHistory();
      Log("HISTORY_TITLE_UPDATED", SafeUrlForLog(host_->tabs().tabs_[i].url));
    }
  }
  // TABSTATE: عنوان الإدخال الحالي في المرآة يتبع الصفحة.
  if (host_->tabs().tabs_[i].url.rfind("http", 0) == 0) host_->lifecycle().CaptureNavState(host_->tabs().tabs_[i]);
  host_->chrome().RequestCoalescedUi(true, false, true);  // H4
}
void TabLifecycleController::NoteTabState(int browser_id, bool audible,
                               bool unsaved_form, double scroll_x,
                               double scroll_y, const std::string& href,
                               double measured_wall_ms,
                               unsigned long long nonce) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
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
    if (changed) host_->chrome().RequestCoalescedUi(true, false, false);  // H4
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
  if (scroll_changed && !host_->private_window_ &&
      NowS() - last_scroll_save_s_ > 10) {
    last_scroll_save_s_ = NowS();
    host_->chrome().RequestCoalescedUi(false, false, true);  // H4
  }
}
bool PageController::HandleInternalUrl(int browser_id,
                                    const std::string& url,
                                    const std::string& post_body,
                                    int post_state) {
  if (host_->closing_) return true;  // H1: لا فعل داخلي بعد الإغلاق
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  // FIX-C: فعل من داخل اللوحة الجانبية (Leo/Wallet/
  // Talk) يُنفَّذ بنفس آثاره ثم يعيد تحميل اللوحة
  // نفسها لا التبويب النشط؛ i تبقى فهرسًا صالحًا
  // لمسارات الآثار الجانبية وحدها.
  const bool from_panel = i < 0 && host_->strip().SidebarPanelBrowser(browser_id);
  if (i < 0 && !from_panel) return true;
  if (from_panel) i = static_cast<int>(host_->tabs().active_);
  auto reload_target = [this, from_panel, i](const std::string& target) {
    if (from_panel) {
      std::string pg = target.rfind("onyx://", 0) == 0
                           ? target.substr(7, target.find('?') == std::string::npos
                                                  ? std::string::npos
                                                  : target.find('?') - 7)
                           : host_->strip().SidebarPanelPage();
      host_->strip().ShowSidebarPanel(pg);
      if (host_->strip().sidebar_panel_view_ &&
          host_->strip().sidebar_panel_view_->GetBrowser())
        host_->strip().sidebar_panel_view_->GetBrowser()
            ->GetMainFrame()
            ->LoadURL(host_->tabs().LoadUrlFor(target));
    } else {
      host_->tabs().LoadIntoTab(host_->tabs().tabs_[i], target);
      host_->tabs().ActivateTab(static_cast<size_t>(i));
    }
  };
  auto params = onyx::QueryParams(url);
  std::string base = url.substr(0, url.find('?'));
  std::string page = base.rfind("onyx://", 0) == 0 ? base.substr(7) : "";
  // MTR-03: رابط حفظ من الإعدادات يحمل قسمه وتمريره؛
  // يُخزنان في التبويب قبل أي إعادة تحميل فيبقى مكانه.
  if (page == "settings" && params.count("sec") && !from_panel) {
    host_->tabs().tabs_[i].settings_section =
        NormalizeSettingsSection(params["sec"]);
    host_->tabs().tabs_[i].settings_scroll = NormalizeSettingsScroll(
        params.count("scroll") ? params["scroll"] : "");
  }
  // TEAM16: بوابة تنقّل صفحة الحساب (مرآة throttle
  // الأصل): رابط من صفحة ليس تنقّلًا علويًا تلقائيًا،
  // فالميزة المفتوحة تلغيه برابط غير صالح؛ الميزة
  // المطفأة لا بوابة فتُعرض صفحة البوابة نفسها.
  if (post_state == 0 && page == "account" && !params.count("action")) {
    auto kv = CefServiceEvent(
        "account-decide",
        host_->DataDir() + "\t" + (host_->private_window_ ? "1" : "0") + "\t0\tpage");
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
    if (!host_->tabs().InternalNavigationAllowed(browser_id)) {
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
        if (page == "downloads") host_->downloads().DownloadControl(bparams);
        InternalActionBody(page, post_body, host_->DataDir(),
                          host_->private_window_);
        if (page == "clear-data") {
          ClearHostData(bparams, host_->RequestContext());
          if (!host_->private_window_ && bparams.count("history") &&
              bparams["range"] == "all" && bparams.count("confirm") &&
              bparams["confirm"] == "1")
            host_->history().ClearHistoryMemory();
        }
        if (page == "permissions")
          SyncPermissionContentSettings(host_->RequestContext(), host_->DataDir());
        for (auto& kv : bparams) WipeString(&kv.second);
      } else {
        // كلمات مرور/محفظة وغيرها: لا تحليل جسم في
        // المضيف أصلًا، تمرير مباشر لقناة Rust.
        InternalActionBody(page, post_body, host_->DataDir(),
                          host_->private_window_);
      }
      // LINK-05: استيراد/فعل تاريخ عبر الجسم قد كتب
      // history.txt في Rust؛ القصّ هنا قبل أي عرض.
      if (page == "import" || page == "history")
        host_->history().PruneHistoryRetention("post-action");
    } else if (post_state == 1) {
      // POST لصفحة بلا قناة جسم (إعدادات/مضيف/جديدة):
      // رفض مغلق معلن، لا تنفيذ query ولا ابتلاع صامت.
      Log("INTERNAL_POST_REJECTED_PAGE", base);
    }
    reload_target(base);
    host_->chrome().RefreshChrome();
    return true;
  }
  // CORE-CUSTOMIZE: customize صفحة مضيف؛ فعلها
  // (bg-next) يعالجه HandleNewTabAction أدناه لا
  // Stage45Action (كان يبتلعه فلا تتغير الخلفية).
  // EXT-TITLE: مدخل المدير الأصلي من صفحة تبويب
  // الإضافات (رابط داخلي فقط؛ S23-01 يمنع الويب من
  // onyx:// أصلًا في OnBeforeBrowse). خاصة: رفض
  // معلن وإبقاء التبويب، لا مدير ولا كتابة بروفايل.
  if (page == "extensions" && params.count("action") &&
      params["action"] == "native-manager") {
    if (host_->private_window_) {
      Log("PRIVATE_SETTING_BLOCKED", "extensions-native-manager");
      reload_target(base);
    } else {
      host_->ShowExtensions("chrome://extensions/");
    }
    host_->chrome().RefreshChrome();
    return true;
  }
  if (page != "customize" && IsInternalPage(page) &&
      params.count("action")) {
    std::string query = url.find('?') == std::string::npos
                            ? ""
                            : url.substr(url.find('?') + 1);
    if (page == "reliability" && params["action"] == "suspend-inactive") {
      host_->lifecycle().SuspendInactive(true);
      reload_target(base);
      return true;
    }
    if (page == "reliability" && params["action"] == "print-pdf") {
      PrintActive(true);
      return true;
    }
    if (page == "downloads") host_->downloads().DownloadControl(params);
    std::string aq = host_->private_window_ ? query + "&private=1" : query;
    Stage45Action(page, aq, host_->DataDir());
    // LINK-05: استيراد/حذف مدى تاريخ كتب الملف في Rust.
    if (page == "import" || page == "history")
      host_->history().PruneHistoryRetention("action");
    if (IsStage7Page(page)) host_->fetch().StartStage7Fetch(page, aq, browser_id);
    if (page == "clear-data") {
      ClearHostData(params, host_->RequestContext());
      // S6-02: مسح سجل الذاكرة بنفس بوابة التأكيد؛ بلا
      // confirm=1 لا أثر جانبي ولو في الذاكرة وحدها.
      if (!host_->private_window_ && params.count("history") &&
          params["range"] == "all" && params.count("confirm") &&
          params["confirm"] == "1")
        host_->history().ClearHistoryMemory();
    }
    if (page == "permissions")
      SyncPermissionContentSettings(host_->RequestContext(), host_->DataDir());
    reload_target(base);
    host_->chrome().RefreshChrome();
    return true;
  }
  if (host_->private_window_ &&
      (params.count("set") || params.count("add-shortcut") ||
       params.count("remove-shortcut") ||
       ((page == "newtab" || page == "customize" ||
         page == "settings") &&
        params.count("action")) ||
       (params.count("action") &&
        (params["action"] == "bg-next" || params["action"] == "toggle-stats" ||
         params["action"] == "clear-history")))) {
    Log("PRIVATE_SETTING_BLOCKED", base);
    reload_target(base);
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
  if ((page == "newtab" || page == "customize" ||
       page == "settings") &&
      params.count("action")) {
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
    host_->history().ClearHistoryMemory();
    host_->history().SaveHistory();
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
  if (changed && !host_->private_window_) SaveProfileNow();
  // بلا فعل: query عرض (q/show) تمر كاملة (S45-04).
  reload_target(changed ? base : url);
  host_->chrome().RefreshChrome();
  return true;
}
bool DownloadsController::DownloadControl(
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
    std::ifstream in(host_->DataDir() + "/downloads.txt");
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
    if (it != g_pending_downloads.end() && it->second.dir != host_->DataDir()) {
      Log("DOWNLOAD_CONTROL_WRONG_PROFILE", std::to_string(id));
      return true;
    }
    if (it == g_pending_downloads.end()) {
      Log("DOWNLOAD_CONFIRM_NO_PENDING", std::to_string(id));
      return true;
    }
    PendingDownload pending = it->second;
    g_pending_downloads.erase(it);
    UpsertDownloadRecord(host_->DataDir(), id, record_url, record_name, 0, -1,
                         "in_progress");
    Log("DOWNLOAD_DANGEROUS_CONFIRMED",
        "id=" + std::to_string(id));  // WSKR-05
    pending.callback->Continue(pending.path, false);
    return true;
  }
  auto cb_it = g_download_callbacks.find(id);
  if (cb_it != g_download_callbacks.end() &&
      cb_it->second.second == host_->DataDir()) {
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
    if (pit != g_pending_downloads.end() && pit->second.dir == host_->DataDir()) {
      g_pending_downloads.erase(pit);
      // SOAK-01: تحرير حجز اسم المعلّق الملغي.
      onyx_release_download_name(DownloadDir().c_str(),
                                 record_name.c_str());
      ForgetDownloadMapping(host_->DataDir(), id);
      UpsertDownloadRecord(host_->DataDir(), id, record_url, record_name,
                           record_received, record_total, "canceled");
      Log("DOWNLOAD_PENDING_CANCELED", std::to_string(id));
      return true;
    }
    UpsertDownloadRecord(host_->DataDir(), id, record_url, record_name,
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
    if (!host_->tabs().ActiveBrowser()) return true;
    UpsertDownloadRecord(host_->DataDir(), id, record_url, record_name,
                         record_received, record_total, "interrupted");
    g_resume_reuse.push_back(
        {host_->DataDir(), record_url, id,
         static_cast<long long>(std::time(nullptr))});
    Log("DOWNLOAD_RESUME_RESTART", SafeUrlForLog(record_url));
    host_->tabs().ActiveBrowser()->GetHost()->StartDownload(record_url);
    return true;
  }
  Log("DOWNLOAD_CONTROL_NO_LIVE", action + " id=" + std::to_string(id));
  return true;
}
void DownloadsController::DownloadOpenReveal(uint32_t id, const std::string& name,
                                     bool reveal) {
  // اسم أساسي فقط وملف داخل مجلد تنزيلات النافذة فعلًا.
  if (name.empty() || name.find('/') != std::string::npos ||
      name.find("\\") != std::string::npos || name == "." || name == "..") {
    Log("DOWNLOAD_OPEN_REJECTED",
        "id=" + std::to_string(id));  // WSKR-05
    return;
  }
  std::error_code ec;
  auto dir = std::filesystem::weakly_canonical(DownloadDir(), ec);
  auto path = std::filesystem::weakly_canonical(dir / name, ec);
  if (ec || path.parent_path() != dir ||
      !std::filesystem::is_regular_file(path, ec)) {
    Log("DOWNLOAD_OPEN_REJECTED",
        "id=" + std::to_string(id));  // WSKR-05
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
void DownloadsController::StartRangeResume(uint32_t id, const std::string& url,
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
  auto client = new RangeResumeClient(host_->DataDir(), id, url,
                                      DownloadDir() + "/" + name, name,
                                      have);
  CefURLRequest::Create(request, client, host_->RequestContext());
  Log("DOWNLOAD_RANGE_START", "id=" + std::to_string(id) + " from=" +
                                  std::to_string(have) + " " +
                                  SafeUrlForLog(url));
}
void FetchController::HandleShieldsAction(int action) {
  if (host_->closing_) return;  // H1
  // خاصة: تغييرات Shields في ذاكرة النافذة فقط (S6-04).
  Tab* tab = host_->tabs().ActiveTab();
  if (!tab) return;
  std::string host = onyx::HostOf(tab->url);
  if (host.empty()) return;
  onyx::SiteShields site = SiteShieldsFor(host);
  // أكواد اللوحة: 1/5/7 تبديلات، 6 إعادة ضبط،
  // 20+v إعلانات، 30+v كوكيز، 40+v HTTPS (قيم مختارة
  // من قائمة لا تدوير)، 50/51/52 بصمة (موجة 18أ:
  // كان الصف عرضًا فقط فـMaximum غير قابل للوصول).
  if (action >= 20 && action < 23) {
    site.ads = action - 20;
    site.cosmetic = onyx::CosmeticForAdsMode(site.ads);
  }
  else if (action >= 30 && action < 33) site.cookies = action - 30;
  else if (action >= 40 && action < 43) site.https = action - 40;
  // ControlType كما Rust: Default=3 قياسية(Balanced)،
  // Block=1 صارمة(Maximum)، Allow=0 سماح(Off).
  else if (action == 50) site.fingerprint = 3;
  else if (action == 51) site.fingerprint = 1;
  else if (action == 52) site.fingerprint = 0;
  else switch (action) {
    case 1: site.enabled = !site.enabled; break;
    case 5:  // تجميل ثلاثي: Allow <-> مشتق من مستوى الإعلانات
      site.cosmetic = site.cosmetic == 0
                          ? onyx::CosmeticForAdsMode(site.ads)
                          : 0;
      break;
    case 7: site.scripts_blocked = !site.scripts_blocked; break;
    case 6:
      if (host_->private_window_) {
        private_sites_.erase(host);
        // TEAM8-TF04: إعادة الضبط تسري على حقن العارض
        // أيضًا عبر ملف بروفايل الخاصة نفسه.
        onyx::Profile priv = onyx::LoadProfile(host_->private_dir_);
        priv.sites.erase(host);
        onyx::SaveProfile(host_->private_dir_, priv);
      }
      else { g_profile.sites.erase(host); SaveProfileNow(); }
      SyncScriptsContentSetting(host_->RequestContext(), host, false);
      Log("SHIELDS_SITE_RESET", host);
      if (auto browser = host_->tabs().ActiveBrowser()) browser->Reload();
      if (host_->menus().shields_popup_) { host_->menus().shields_popup_->Close(); host_->menus().shields_popup_ = nullptr; }
      host_->menus().ShowShieldsPanel();
      return;
    default: return;
  }
  if (host_->private_window_) {
    private_sites_[host] = site;
    // TEAM8-TF04: إعداد خاصة يُكتب في بروفايلها المؤقت
    // (يمحى معها) حتى يحكم حقن العارض، لا ذاكرة
    // عملية المتصفح وحدها.
    onyx::Profile priv = onyx::LoadProfile(host_->private_dir_);
    priv.sites[host] = site;
    onyx::SaveProfile(host_->private_dir_, priv);
  }
  else { g_profile.sites[host] = site; SaveProfileNow(); }
  SyncScriptsContentSetting(host_->RequestContext(), host,
                            site.enabled && site.scripts_blocked);
  Log("SHIELDS_SITE_SET", host + " enabled=" + std::to_string(site.enabled) +
                              " ads=" + std::to_string(site.ads) +
                              " cookies=" + std::to_string(site.cookies) +
                              " https=" + std::to_string(site.https) +
                              " fingerprint=" +
                              std::to_string(site.fingerprint) +
                              " scripts=" +
                              std::to_string(site.scripts_blocked));
  if (auto browser = host_->tabs().ActiveBrowser()) browser->Reload();
  if (host_->menus().shields_popup_) { host_->menus().shields_popup_->Close(); host_->menus().shields_popup_ = nullptr; }
  host_->menus().ShowShieldsPanel();
}
