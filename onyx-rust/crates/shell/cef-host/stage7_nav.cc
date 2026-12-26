// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: حالة تنقل/تعليق تبويبات/بحث/طباعة/PDF/أسطح مضيف

#include "stage7_window.h"

class PdfCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_DONE", ok ? "ok=1" : "ok=0");  // WSJR-06: لا مسار
  }
 private:
  IMPLEMENT_REFCOUNTING(PdfCallback);
};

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
      shell_->lifecycle().ApplyNavSnapshot(browser_id_, gen_, entries_,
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
void TabLifecycleController::CaptureNavState(Tab& tab, bool force) {
  if (host_->closing_ && !force) return;  // H1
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
                int k = self->tabs().TabIndexForBrowser(bid);
                if (k < 0) return;
                self->tabs().tabs_[k].nav_capture_pending = false;
                if (!self->closing_)
                  self->lifecycle().CaptureNavState(self->tabs().tabs_[k], true);
              },
              CefRefPtr<ShellWindow>(host_), bid),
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
      new NavCaptureVisitor(CefRefPtr<ShellWindow>(host_), tab.browser_id,
                            gen),
      false);
}
void TabLifecycleController::ApplyNavSnapshot(int browser_id, unsigned long long gen,
                                   std::vector<NavEntryState> entries,
                                   int current) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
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
            (host_->private_window_ ? " private=1" : ""));
    host_->chrome().RequestCoalescedUi(false, true, true);  // H4
  }
}
void TabController::ArmPendingScroll(Tab& tab) {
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
void TabController::CreateTabBrowser(Tab& tab, const std::string& load_url) {
  // HARD-01: عرض قديم لم يُدمَّر بعد لا يُكتب فوقه فيتسرب.
  if (tab.view) DestroyTabBrowser(tab);
  CefBrowserSettings settings;
  settings.background_color = AppearanceColor(AppearancePalette().bg);
  tab.view = CefBrowserView::CreateBrowserView(
      host_->client_, load_url, settings, host_->PrivateExtraInfo(), host_->request_context_, host_);
  size_t index = static_cast<size_t>(&tab - tabs_.data());
  tab.view->SetVisible(index == active_);
  host_->content_->AddChildView(tab.view);
  if (tab.view->GetBrowser())
    tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
}


// TABSTATE: رجوع/تقدم خارج شريحة المتصفح الحي (سجل
// مستعاد بعد تعليق/إعادة تشغيل) بإعادة إنشاء العرض على
// الإدخال الهدف واستعادة تمريره، كاستئناف معلَّق تمامًا؛
// إدخالات POST تُتخطى فلا GET صامت لهدف POST.
void TabLifecycleController::BackForward(bool back) {
  auto browser = host_->tabs().ActiveBrowser();
  if (browser && (back ? browser->CanGoBack()
                        : browser->CanGoForward())) {
    if (back) browser->GoBack();
    else browser->GoForward();
  } else {
    HostBackForward(back);
  }
  host_->chrome().RefreshChrome();
}
bool TabLifecycleController::HostBackForward(bool back) {
  Tab* tab = host_->tabs().ActiveTab();
  if (!tab || tab->suspended || tab->nav.index < 0) return false;
  int step = back ? -1 : 1;
  int target = tab->nav.index + step;
  int skipped_post = 0;
  while (target >= 0 &&
         target < static_cast<int>(tab->nav.entries.size()) &&
         tab->nav.entries[target].post) {
    // TABR-06: إدخال POST يُتخطى صراحة بسجل، لا GET
    // صامت لهدف POST ولا تخطٍّ صامت بلا أثر.
    ++skipped_post;
    target += step;
  }
  if (skipped_post > 0)
    Log(back ? "TABSTATE_HOST_BACK_SKIPPED_POST"
             : "TABSTATE_HOST_FORWARD_SKIPPED_POST",
        "skipped=" + std::to_string(skipped_post) +
            " from=" + std::to_string(tab->nav.index) +
            " to=" + std::to_string(target));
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
  host_->tabs().ArmPendingScroll(*tab);
  host_->tabs().CreateTabBrowser(*tab, host_->tabs().LoadUrlFor(tab->url, tab->settings_section,
                                       tab->settings_scroll));
  Log(back ? "TABSTATE_HOST_BACK" : "TABSTATE_HOST_FORWARD",
      "from=" + std::to_string(from) + " to=" + std::to_string(target) +
          " entries=" + std::to_string(tab->nav.entries.size()) +
          " scroll_y=" +
          std::to_string(static_cast<long long>(tab->scroll_y)) +
          (host_->private_window_ ? " private=1" : ""));
  host_->strip().RebuildTabStrip();
  host_->chrome().RefreshChrome();
  host_->session().SaveSession();
  return true;
}
bool TabLifecycleController::SuspendTab(size_t index) {
  if (index >= host_->tabs().tabs_.size() || index == host_->tabs().active_) return false;
  Tab& tab = host_->tabs().tabs_[index];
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
  // لا تعليق حتى يُستأنف الطلب (مهلة المالك 10ث SUSPMR-01 حدّ
  // أقصى) ثم يحسم علم POST/الحماية في الدورة التالية.
  if (host_->client_ && tab.browser_id != 0) {
    int fetch_pending = host_->client_->ObjectFetchPending(tab.browser_id);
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
  host_->tabs().DestroyTabBrowser(tab);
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
  host_->chrome().RequestCoalescedUi(true, false, true);  // H4: تعليق جماعي دفعة واحدة
  return true;
}
void TabLifecycleController::ResumeTab(size_t index) {
  if (index >= host_->tabs().tabs_.size()) return;
  Tab& tab = host_->tabs().tabs_[index];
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
    host_->tabs().ArmPendingScroll(tab);
  }
  host_->tabs().CreateTabBrowser(tab, host_->tabs().LoadUrlFor(tab.url, tab.settings_section,
                                       tab.settings_scroll));
  Log("TAB_RESUMED",
      "index=" + std::to_string(index) + " " +
          SafeUrlForLog(tab.url) +
          " entries=" + std::to_string(tab.nav.entries.size()) +
          " nav_index=" + std::to_string(tab.nav.index) +
          " scroll_y=" +
          std::to_string(static_cast<long long>(tab.scroll_y)));
  host_->strip().RebuildTabStrip();
  host_->session().SaveSession();
}

// TABSTATE اختبار فقط (--actions-after): أفعال مجدولة
// بنفس مسارات المستخدم (تنقّل شريط عنوان، تفعيل تبويب،
// زرا رجوع/تقدم، تعليق خاملة) لا مسار جانبي.
void SessionController::RunTestAction(const std::string& action,
                                const std::string& arg) {
  Log("TEST_ACTION", action);
  if (action == "navigate") {
    host_->chrome().NavigateActive(arg);
  } else if (action == "activate") {
    host_->tabs().ActivateTab(static_cast<size_t>(std::atoi(arg.c_str())));
  } else if (action == "back") {
    if (auto browser = host_->tabs().ActiveBrowser();
        browser && browser->CanGoBack())
      browser->GoBack();
    else
      host_->lifecycle().HostBackForward(true);
  } else if (action == "forward") {
    if (auto browser = host_->tabs().ActiveBrowser();
        browser && browser->CanGoForward())
      browser->GoForward();
    else
      host_->lifecycle().HostBackForward(false);
  } else if (action == "scroll") {
    if (auto browser = host_->tabs().ActiveBrowser()) {
      char js[128];
      std::snprintf(js, sizeof(js),
                    "(function(){try{window.scrollTo(0,%.1f)}"
                    "catch(e){}})()",
                    ClampScroll(std::atof(arg.c_str())));
      browser->GetMainFrame()->ExecuteJavaScript(
          js, browser->GetMainFrame()->GetURL(), 0);
    }
  } else if (action == "extract-scroll") {
    host_->fetch().ExtractActivePage("scroll-state", "");
  } else if (action == "find") {
    // TEAM14 اختبار فقط: شريط بحث المضيف نفسه بنص
    // صريح (لا حقن لوحة مفاتيح في الاختبار الآلي).
    host_->page().ShowFindBar();
    if (host_->page().find_field_) host_->page().find_field_->SetText(arg);
    host_->page().RunFind(true, false);
  } else if (action == "find-next") {
    host_->page().RunFind(true, true);
  } else if (action == "find-close") {
    host_->page().CloseFindBar();
  } else if (action == "print-system") {
    // TEAM15 اختبار فقط: طباعة نظام بنفس مسار
    // القائمة/الاختصار (PrintActive) لا مسار جانبي.
    host_->page().PrintActive(false);
  } else if (action == "print-pdf") {
    host_->page().PrintActive(true);
  } else if (action == "click-form") {
    // REGR-06 اختبار فقط: نقر زر نموذج في صفحة داخلية
    // بنقر فأرة موثوق (SendMouseClickEvent) لا تنقّل
    // لرابط فعل ولا element.click() اصطناعي. العارض
    // يرجع مستطيل الزر (scrollIntoView أولًا) والمضيف
    // ينقر مركزه؛ صفحات الويب ممنوعة هنا صراحة.
    if (auto browser = host_->tabs().ActiveBrowser();
        browser && browser->GetMainFrame() && host_->tabs().ActiveTab() &&
        host_->tabs().ActiveTab()->url.rfind("onyx://", 0) == 0) {
      auto msg = CefProcessMessage::Create("onyx-test-click-form");
      msg->GetArgumentList()->SetString(0, arg);
      browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
    } else {
      Log("TEST_CLICK_FORM", "rejected-non-internal");
    }
  } else if (action == "app-menu") {
    // FIX-C اختبار فقط: قائمة التطبيق بنفس مسار زرها.
    host_->menus().OnMenuButtonPressed(host_->chrome().menu_btn_,
                                       CefPoint(0, 0), nullptr);
  } else if (action == "menu-command") {
    // FIX-C اختبار فقط: صف قائمة برقم أمره بنفس
    // مسار نقره المؤجل (HandleDarkMenuRow).
    host_->menus().HandleDarkMenuRow(
        100000 + std::atoi(arg.c_str()),
        host_->menus().menu_generation_);
    Log("TEST_MENU_STATE",
        std::string("open=") + (host_->menus().MenuOpen() ? "1" : "0"));
  } else if (action == "sidebar-panel") {
    // FIX-C اختبار فقط: لوحة جانبية بنفس مسار زرها.
    host_->strip().ToggleSidebarPanel(arg);
  } else if (action == "sidebar-on") {
    host_->strip().SetSidebarMode("on", false);
  } else if (action == "resize") {
    // PINP-05 اختبار فقط: تغيير حجم النافذة بنفس
    // SetBounds الذي يستعمله مدير النوافذ فيمر
    // OnWindowBoundsChanged الحقيقي؛ arg=WxH.
    int w = 0, h = 0;
    if (std::sscanf(arg.c_str(), "%dx%d", &w, &h) == 2 && w > 0 &&
        h > 0 && host_->window_) {
      host_->window_->SetBounds(CefRect(0, 0, w, h));
      Log("TEST_RESIZE", std::to_string(w) + "x" + std::to_string(h));
    }
  } else if (action == "fullscreen") {
    if (host_->window_)
      host_->window_->SetFullscreen(!host_->window_->IsFullscreen());
    Log("TEST_FULLSCREEN",
        host_->window_ && host_->window_->IsFullscreen() ? "1" : "0");
  } else if (action == "suspend-inactive") {
    host_->lifecycle().SuspendInactive(true);
  } else if (action == "downloads-panel") {
    // CORE-GAPS اختبار فقط: لوحة التنزيلات بنفس مسار زر
    // التولبار (ShowDownloadsPanel) لقياس هوية chrome-aux
    // حيًا في سيناريو الذاكرة، لا مسار جانبي.
    if (!host_->downloads().dl_popup_) host_->downloads().ShowDownloadsPanel();
  } else if (action == "ext-immediate") {
    // CORE-EXT-IMMEDIATE-ACTIONS تجربة/اختبار فقط:
    // arg=action:id بنفس حقن المضيف في إطار المدير
    // الأصلي الذي تستعمله الأسطح، لا مسار جانبي.
    size_t colon = arg.find(':');
    if (colon != std::string::npos && !host_->private_window_)
      onyx_ext::ProbeImmediateAction(arg.substr(0, colon),
                                     arg.substr(colon + 1));
  } else if (action == "ext-prefs-probe") {
    onyx_ext::ProbeExtPrefs(host_->RequestContext());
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
      host_->CloseWindow();
    }
  }
}
void TabLifecycleController::RequestTabState(Tab& tab, bool force) {
  if (host_->closing_ || !tab.view || !tab.view->GetBrowser()) return;  // H1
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
bool TabLifecycleController::TabStateBlocksSuspend(const Tab& tab) const {
  bool measurable = tab.url.rfind("http://", 0) == 0 ||
                    tab.url.rfind("https://", 0) == 0 ||
                    tab.url.rfind("file://", 0) == 0;
  if (!measurable) return true;
  bool fresh = !tab.is_loading && tab.measured_href == tab.url &&
               NowS() - tab.state_measured_s <= kSuspendFreshSeconds;
  // TABR-03: إطار فرعي لم يرد بعد = قياس ناقص.
  return !fresh || tab.subframe_pending > 0;
}
bool TabLifecycleController::TabSuspendProtected(const Tab& tab) const {
  // صوت مشغّل غير مكتوم أو نموذج غير محفوظ بآخر قياس
  // مقبول لصفحته الحالية. المكتوم قابل للتعليق بسياسة
  // Memory Saver القائمة (حد معلن: موضع تشغيله يضيع).
  return ((tab.audible || tab.subframe_audible) && !tab.muted) ||
         tab.has_unsaved_form || tab.subframe_unsaved;
}
void TabLifecycleController::LogSuspendProtectedOnce(size_t index) {
  if (index >= host_->tabs().tabs_.size()) return;
  Tab& tab = host_->tabs().tabs_[index];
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
int TabLifecycleController::SuspendFlags(const Tab& tab) const {
  int flags = (tab.pinned ? 2 : 0) |
              (tab.url.rfind("onyx://", 0) == 0 ? 16 : 0);
  // S6-06: صوت/نموذج مقاسان فعلًا من العارض، لا افتراض.
  if (tab.audible && !tab.muted) flags |= 4;
  if (tab.has_unsaved_form) flags |= 8;
  return flags;
}
void TabLifecycleController::SuspendInactive(bool force) {
  int done = 0;
  bool deferred_fresh = false;
  for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
    if (i == host_->tabs().active_ || host_->tabs().tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(NowS() - host_->tabs().tabs_[i].last_active_s);
    // SUSP-01: بلا قياس طازج لصفحة التبويب الحالية لا
    // تعليق؛ اطلب فورًا وأجّل (قسري يعيد المحاولة مرة
    // بعد وصول الرد بدل أن يضيع طلب المستخدم).
    if (host_->client_ && host_->tabs().tabs_[i].browser_id != 0 &&
        host_->client_->ObjectFetchPending(host_->tabs().tabs_[i].browser_id) > 0) {
      Log("TAB_SUSPEND_DEFERRED_FETCH",
          "index=" + std::to_string(i) + " pending=" +
              std::to_string(
                  host_->client_->ObjectFetchPending(host_->tabs().tabs_[i].browser_id)));
      continue;
    }
    if (TabStateBlocksSuspend(host_->tabs().tabs_[i])) {
      RequestTabState(host_->tabs().tabs_[i], true);
      Log("SUSPEND_DEFERRED_FRESH_STATE", "tab=" + std::to_string(i));
      deferred_fresh = true;
      continue;
    }
    int flags = SuspendFlags(host_->tabs().tabs_[i]);
    if (TabSuspendProtected(host_->tabs().tabs_[i])) LogSuspendProtectedOnce(i);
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
              self->lifecycle().force_suspend_retry_pending_ = false;
              if (!self->closing_) self->lifecycle().SuspendInactive(true);
            },
            CefRefPtr<ShellWindow>(host_)),
        1500);
  }
}
void TabLifecycleController::CheckSuspendTimer() {
  if (host_->closing_) return;  // SOAK-04: لا تعليق/إعادة جدولة بعد الإغلاق
  double now = NowS();
  // H4: وضع موفر الذاكرة يُقرأ عند تغيّر الملف فقط
  // (مفتاح mtime+حجم) لا فتح/قراءة قرص كل ثانية.
  {
    std::string path = host_->DataDir() + "/memory-saver.txt";
    std::error_code ec;
    auto mtime = std::filesystem::last_write_time(path, ec);
    auto size = std::filesystem::file_size(path, ec);
    std::string key = ec ? "none"
                         : std::to_string(mtime.time_since_epoch().count()) +
                               ":" + std::to_string(size);
    if (!host_->chrome().memory_saver_cached_ || key != host_->chrome().memory_saver_cache_key_) {
      host_->chrome().memory_saver_cached_ = true;
      host_->chrome().memory_saver_cache_key_ = key;
      std::string mode_text;
      std::ifstream in(path);
      if (in) std::getline(in, mode_text);
      host_->chrome().memory_saver_mode_ =
          mode_text == "off" ? 0 : (mode_text == "maximum" ? 2 : 1);
    }
  }
  int mode = host_->chrome().memory_saver_mode_;
  // H4: /proc/meminfo كل 5 ثوانٍ لا كل ثانية؛ ضغط
  // الذاكرة لا ينقلب بمعنى قرار التعليق أسرع من ذلك.
  if (now - host_->chrome().meminfo_read_s_ >= 5) {
    host_->chrome().meminfo_read_s_ = now;
    std::ifstream in("/proc/meminfo");
    std::string key;
    long long val;
    std::string unit;
    while (in >> key >> val >> unit) {
      if (key == "MemTotal:") host_->chrome().mem_total_kb_ = val;
      if (key == "MemAvailable:") host_->chrome().mem_avail_kb_ = val;
    }
  }
  bool pressure = host_->chrome().mem_total_kb_ > 0 &&
                  (host_->chrome().mem_avail_kb_ < 1536 * 1024 ||
                   host_->chrome().mem_avail_kb_ * 5 < host_->chrome().mem_total_kb_);
  // TABSTATE: تمرير النشط يُقاس كل ~10 ثوانٍ (حفظه
  // مخنوق 10 ثوانٍ أصلًا) حتى تحفظ الجلسة موضعه قبل
  // إغلاق/انهيار (لا تعليق له).
  if (host_->tabs().active_ < host_->tabs().tabs_.size() && !host_->tabs().tabs_[host_->tabs().active_].suspended &&
      host_->tabs().tabs_[host_->tabs().active_].url.rfind("http", 0) == 0 &&
      now - host_->tabs().tabs_[host_->tabs().active_].state_measured_s > 10)
    RequestTabState(host_->tabs().tabs_[host_->tabs().active_]);
  for (size_t i = 0; i < host_->tabs().tabs_.size(); ++i) {
    if (i == host_->tabs().active_ || host_->tabs().tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(now - host_->tabs().tabs_[i].last_active_s);
    // H4: قياس صوت/نموذج للخاملة عند الاقتراب من عتبة
    // تعليق محتملة (خمول >=20ث) أو قياس أقدم من 60ث،
    // لا IPC لكل تبويب كل 5 ثوانٍ للأبد. عند عتبة
    // التعليق الفعلية يكون القياس حديثًا كما قبل.
    if (host_->tabs().tabs_[i].url.rfind("http", 0) == 0 &&
        now - host_->tabs().tabs_[i].state_measured_s > 5 &&
        (idle >= 20 || now - host_->tabs().tabs_[i].state_measured_s > 60))
      RequestTabState(host_->tabs().tabs_[i]);
    int flags = SuspendFlags(host_->tabs().tabs_[i]);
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
    if (host_->client_ && host_->tabs().tabs_[i].browser_id != 0) {
      int fetch_pending =
          host_->client_->ObjectFetchPending(host_->tabs().tabs_[i].browser_id);
      if (fetch_pending > 0) {
        Log("TAB_SUSPEND_DEFERRED_FETCH",
            "index=" + std::to_string(i) +
                " pending=" + std::to_string(fetch_pending));
        continue;
      }
    }
    if (TabStateBlocksSuspend(host_->tabs().tabs_[i])) {
      if (now - host_->tabs().tabs_[i].last_state_request_s >= 2) {
        RequestTabState(host_->tabs().tabs_[i], true);
        Log("SUSPEND_DEFERRED_FRESH_STATE",
            "tab=" + std::to_string(i));
      }
      continue;
    }
    if (TabSuspendProtected(host_->tabs().tabs_[i])) {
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
        self->lifecycle().CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(host_)),
      1000);
}
void TabLifecycleController::NoteSubframeState(int browser_id, bool audible,
                                    bool unsaved_form,
                                    unsigned long long nonce) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
  if (nonce == 0 || nonce != tab.state_nonce) return;  // رد طلب قديم
  if (tab.subframe_pending > 0) --tab.subframe_pending;
  tab.subframe_audible = tab.subframe_audible || audible;
  tab.subframe_unsaved = tab.subframe_unsaved || unsaved_form;
}
void PageController::NotePdfDecision(int browser_id,
                                  const std::string& url, int code) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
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
void PageController::NotePdfViewerReady(int browser_id, int pages) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  // pages قد يكون 0: هذا البناء لا يعرض عدد
  // الصفحات في DOM المكوّن (لا #numPages ولا
  // خاصية ولا مصغّرات، مقاس)؛ إشارة الجاهزية
  // هي محدّد الصفحة والمكوّن الإضافي، لا العدد.
  if (i < 0) return;
  Tab& tab = host_->tabs().tabs_[i];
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
void PageController::RunFind(bool forward, bool step) {
  auto browser = host_->tabs().ActiveBrowser();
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
void PageController::NoteFindResult(int browser_id, int count, int active,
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
void PageController::CloseFindBar() {
  if (find_overlay_) find_overlay_->SetVisible(false);
  if (find_browser_id_) onyx_pdf_find_close(find_browser_id_);
  find_browser_id_ = 0;
  find_query_.clear();
  find_count_known_ = 0;
  if (find_count_) find_count_->SetText("0/0");
  if (auto browser = host_->tabs().ActiveBrowser()) {
    browser->GetHost()->StopFinding(true);
    browser->GetHost()->SetFocus(true);
  }
  Log("FIND_BAR", "closed");
}
void PageController::PrintActive(bool to_pdf) {
  auto browser = host_->tabs().ActiveBrowser();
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
  if (Tab* tab = host_->tabs().ActiveTab();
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
                if (!self->closing_) self->page().PrintActive(to_pdf);  // H1
              },
              CefRefPtr<ShellWindow>(host_), to_pdf),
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
    std::string dir = host_->private_window_
                          ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                            : "/tmp") +
                                "/Downloads"
                          : g_profile_dir + "/downloads";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::string name = host_->tabs().ActiveTab() ? host_->tabs().ActiveTab()->title : "page";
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
  Log("PDF_PRINT", "started");  // WSJR-06: لا مسار
}

// لون رقاقة مجموعة من منطق Rust (لوحة Chromium/Brave).
cef_color_t GroupChipColor(int group_id, bool* black_text,
                                  int color_index) {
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
CefRefPtr<CefView> TabStripController::MakeGroupChip(size_t index,
                                              int width, int height,
                                              bool collapsed_label) {
  bool black_text = true;
  cef_color_t chip_color = GroupChipColor(host_->tabs().tabs_[index].group_id,
                                          &black_text,
                                          host_->tabs().tabs_[index].group_color);
  // VIS2: رقاقة ممتلئة بلون المجموعة كاملة كما Brave
  // (title_chip_ في brave_tab_group_header.cc يمتد بعرض
  // الرقاقة ولونه لون المجموعة ونصه بأقصى تباين)، لا قطعة
  // ملونة بجانب اسم على الداكن كما HARD-03. البنية كبنية
  // حبة التبويب: شريطا زاوية قوس AA فوق/تحت وصف زر
  // بصورة خلفية كاملة بلون الرقاقة في الوسط، فلا يرسم
  // ثيم CEF مستطيل تولبار فوق اللون.
  std::string label = collapsed_label
      ? std::string()
      : host_->tabs().tabs_[index].group_name +
            (host_->tabs().collapsed_groups_.count(host_->tabs().tabs_[index].group_id) ? "  ›"
                                                            : "  ⌄");
  {
    int truncated = 0;
    int name_px = static_cast<int>(host_->tabs().tabs_[index].group_name.size()) * 7;
    int chip_w = onyx_group_chip_layout(name_px + 36, width, &truncated);
    if (!collapsed_label) width = std::max(64, chip_w);
    if (truncated)
      Log("GROUP_CHIP_TRUNCATED", host_->tabs().tabs_[index].group_name);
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
      auto c = CefLabelButton::CreateLabelButton(host_, "");
      c->SetID(kBtnGroupBase + host_->tabs().tabs_[index].group_id);
      c->SetBackgroundColor(color::kStrip);
      c->SetInsets(CefInsets(0, 0, 0, 0));  // VIS2R-03 لا لوح ثيم بالزوايا
      c->SetMinimumSize(CefSize(radius, band_h));
      c->SetMaximumSize(CefSize(radius, band_h));
      auto img = icon::PillCornerR(left, top, radius, band_h, 24,
                                   chip_color, chip_color, color::kStrip);
      c->SetImage(CEF_BUTTON_STATE_NORMAL, img);
      c->SetImage(CEF_BUTTON_STATE_HOVERED, img);
      c->SetImage(CEF_BUTTON_STATE_PRESSED, img);
      c->SetAccessibleName(host_->tabs().tabs_[index].group_name);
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
  auto btn = CefLabelButton::CreateLabelButton(host_, "");
  btn->SetID(kBtnGroupBase + host_->tabs().tabs_[index].group_id);
  btn->SetAccessibleName(host_->tabs().tabs_[index].group_name);
  btn->SetBackgroundColor(chip_color);
  btn->SetInsets(CefInsets(0, 0, 0, 0));
  // VIS2R-03: النص صورة Pango مشكّلة على لون الرقاقة
  // نفسه بعرضها الكامل (مسار TEAM22 لعنوان التبويب)،
  // فلا لوح ثيم داكن حول النص ولا نص على غير لون
  // مجموعته كما Brave title_chip_.
  auto chip_img = icon::MakeTextImage(
      label, width, 24, black_text ? color::kBlack : color::kWhite,
      chip_color, host_->chrome().Rtl(), 13, -1, 0, 0, 0, 0, true);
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
      "group=" + std::to_string(host_->tabs().tabs_[index].group_id) +
          " width=" + std::to_string(width) +
          " black_text=" + std::to_string(black_text ? 1 : 0));
  return chip;
}

// TEAM9: نبضة أسطح المضيف كل دقيقة: جدولة مكوّنات
// (إعادة جدولة بعد عزل خاصة)، مسح أذونات منتهية،
// وفحص قائمة إضافات محلية عند أول نبضة. الجلب
// الخادمي بوابة مقابلنا في نتائج Rust نفسها.
void PageController::HostSurfaceTick() {
  if (host_->closing_) return;  // H1: لا أحداث أسطح باسم نافذة ميتة
  long long now = static_cast<long long>(std::time(nullptr));
  auto tick = HostSurfaceEvent(
      "component-tick", std::to_string(now) + "\t0\t0\t1");
  if (tick["action"] == "not-scheduled") {
    // فترة عندنا (6 ساعات) لا فترة Brave مخترعة.
    HostSurfaceEvent("component-schedule",
                     std::to_string(now) + "\t21600\t0\t0\t1");
  }
  HostSurfaceEvent("permission-sweep", host_->DataDir());
  if (!host_tick_started_) {
    host_tick_started_ = true;
    if (!host_->private_window_) {
      HostSurfaceEvent("blocklist", host_->DataDir() + "\tstable");
      // TEAM11: تقرير حدود الست من حالة البروفايل
      // الحقيقية مرة عند الإقلاع، كل سطر ببوابته
      // وعيبه (لا قدرة مدّعاة بلا دليل).
      std::string report;
      GateBoundaryEvent("gate-report", host_->DataDir(), &report);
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
  if (!host_->private_window_) {
    // TEAM11: جلب قوائم/PSST/مكوّن من مرآة محلية
    // مضبوطة في البروفايل عبر خط بصمة كامل؛ عند
    // الإقلاع ثم كل ساعة، لا كل نبضة دقيقة.
    static int gate_fetch_ticks = 0;
    if (gate_fetch_ticks++ % 60 == 0) {
      for (const char* kind :
           {"extension-blocklist", "psst-component", "component"}) {
        auto fetch = GateBoundaryEvent(
            "gate-fetch", host_->DataDir() + "\t" + kind);
        (void)fetch;
      }
    }
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](CefRefPtr<ShellWindow> self) { self->page().HostSurfaceTick(); },
          CefRefPtr<ShellWindow>(host_)),
      60000);
}

// TEAM9: معاينة PDF عند المضيف: حجم bitmap من Rust
// ولوحة معاينة ظاهرة بأبعادها؛ الرسم النقطي نفسه
// بوابة PendingHost صريحة (CEF Alloy بلا bitmap PDF).
void PageController::ShowPdfPreview(const std::string& url) {
  auto kv = HostSurfaceEvent("pdf", url + "\t595\t842");
  if (!host_->window_ || kv["action"] != "render-bitmap-pending-host") return;
  int w = std::atoi(kv["width"].c_str());
  int h = std::atoi(kv["height"].c_str());
  // TEAM11: ملف PDF محلي يُرسم فعلًا بالمحرّك
  // النظامي المعزول وتُكتب معاينة BMP في البروفايل؛
  // بعيد يبقى بوابة صريحة بلا جلب مخترع.
  auto gate = GateBoundaryEvent("pdf", host_->DataDir() + "\t" + url);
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
  bool ar = host_->chrome().Rtl();
  auto add = [&](const std::string& text, int height) {
    auto btn = CefLabelButton::CreateLabelButton(host_, text);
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
      host_->window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, false);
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
void PageController::RunPsstForTab(size_t index, const std::string& url) {
  if (index >= host_->tabs().tabs_.size() || url.rfind("http", 0) != 0) return;
  std::string raw;
  auto kv = HostSurfaceEvent("psst", host_->DataDir() + "\t" + url, &raw);
  int steps = std::atoi(kv["steps"].c_str());
  if (steps <= 0) return;
  auto browser = host_->tabs().tabs_[index].view ? host_->tabs().tabs_[index].view->GetBrowser()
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
void PageController::OnHostPageEvent(const std::string& kind,
                                  const std::string& origin,
                                  const std::string& detail) {
  if (host_->closing_) return;  // H1
  if (kind == "drm") {
    auto kv = HostSurfaceEvent("drm", host_->DataDir() + "\t" + origin);
    if (kv["action"] == "show-opt-in-prompt")
      Log("DRM_PROMPT_PENDING", origin + " id=" + kv["id"]);
    // TEAM11: حد DRM الحي — فحص CDM محلي وإعداد
    // موافقة ونظام مفاتيح، بلا تسجيل/تشغيل مدّعى.
    std::string key_system = detail.empty() ? "com.widevine.alpha" : detail;
    GateBoundaryEvent("drm", host_->DataDir() + "\t" + origin + "\t" + key_system);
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
void WalletController::OnWalletRequest(int browser_id, const std::string& url,
                                  long long page_request_id,
                                  const std::string& method) {
  if (host_->closing_) return;  // H1
  char meta_buf[1024];
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_request(host_->DataDir().c_str(), url.c_str(), browser_id,
                                  page_request_id, method.c_str(),
                                  host_->private_window_ ? 1 : 0, &js_len, meta_buf,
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
        origin, [self = CefRefPtr<ShellWindow>(host_), pending_id, browser_id,
                 origin](std::string decision, std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             int bid, std::string o, std::string d,
                             std::string pw) {
                            shell->wallet().ResolveWalletPrompt(pid, bid, o, d, pw);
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
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0 || !host_->tabs().tabs_[i].view || !host_->tabs().tabs_[i].view->GetBrowser()) return;
  auto frame = host_->tabs().tabs_[i].view->GetBrowser()->GetMainFrame();
  if (!frame || OriginOf(frame->GetURL().ToString()) != kv["origin"]) {
    Log("WALLET_RESPONSE_DROPPED_ORIGIN_CHANGED", kv["origin"]);
    return;
  }
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}
