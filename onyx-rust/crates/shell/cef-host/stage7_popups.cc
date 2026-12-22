// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ثيم النوافذ المنبثقة

#include "stage7_popups.h"

#include <cctype>

// Fix D: غراء محلل المظهر الموحد (appearance.h).
// كشف نظام التشغيل هنا وحده؛ القرار النقي هناك.
// Windows: AppsUseLightTheme في السجل (نفس ما يقرأه
// Chromium لوضع system). Linux: GTK_THEME الداكن أو
// gsettings color-scheme=prefer-dark. غياب الدليل =
// فاتح (افتراضي Brave على نظام بلا داكن)، لا فرض.
static bool SystemDark() {
#ifdef _WIN32
  DWORD value = 1;
  DWORD size = sizeof(value);
  if (RegGetValueW(HKEY_CURRENT_USER,
                   L"Software\\Microsoft\\Windows\\CurrentVersion\\"
                   L"Themes\\Personalize",
                   L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr,
                   &value, &size) == ERROR_SUCCESS)
    return value == 0;
  return false;
#else
  if (const char* gtk = std::getenv("GTK_THEME")) {
    std::string theme = gtk;
    for (char& c : theme) c = std::tolower(static_cast<unsigned char>(c));
    if (theme.find("dark") != std::string::npos) return true;
  }
  // قراءة واحدة مخزنة: gsettings عملية فرعية لا تُطلق
  // مع كل سطح/إعادة رسم.
  static int cached = -1;
  if (cached < 0) {
    cached = 0;
    if (FILE* pipe = popen(
            "gsettings get org.gnome.desktop.interface "
            "color-scheme 2>/dev/null",
            "r")) {
      char buf[128] = {};
      if (std::fgets(buf, sizeof(buf), pipe) &&
          std::string(buf).find("prefer-dark") != std::string::npos)
        cached = 1;
      pclose(pipe);
    }
  }
  return cached == 1;
#endif
}

onyx::appearance::Mode AppearanceMode() {
  std::string legacy;
  for (auto& u : g_profile.unknown_lines)
    if (u.rfind("theme=", 0) == 0) legacy = u.substr(6);
  return onyx::appearance::ParseMode(g_profile.appearance_mode, legacy);
}

bool AppearanceDark() {
  return onyx::appearance::EffectiveDark(AppearanceMode(), SystemDark());
}

const onyx::appearance::Palette& AppearancePalette() {
  return onyx::appearance::PaletteFor(AppearanceDark());
}

cef_color_t AppearanceColor(onyx::appearance::Rgb c) {
  return CefColorSetARGB(255, c.r, c.g, c.b);
}

std::string ThemedInternalHtml(const std::string& html) {
  return onyx::appearance::InjectInternalCss(html, AppearanceDark());
}

// وضع CEF للويب من الوضع نفسه: system يتبع النظام،
// وlight/dark صريحان. لا DARK قسري بعد اليوم، فلا
// prefers-color-scheme داكن على example.com في وضع
// فاتح/نظام فاتح؛ والداكن الفعلي وحده يعطيه كما Brave.
void ApplyAppearanceToContext(CefRefPtr<CefRequestContext> ctx) {
  if (!ctx) return;
  cef_color_variant_t variant = CEF_COLOR_VARIANT_SYSTEM;
  if (AppearanceMode() == onyx::appearance::Mode::kLight)
    variant = CEF_COLOR_VARIANT_LIGHT;
  else if (AppearanceMode() == onyx::appearance::Mode::kDark)
    variant = CEF_COLOR_VARIANT_DARK;
  ctx->SetChromeColorScheme(variant, 0);
  Log("APPEARANCE",
      std::string("mode=") +
          onyx::appearance::ModeName(AppearanceMode()) +
          " effective=" + (AppearanceDark() ? "dark" : "light"));
}

// WAVE13-UI + Fix D: ثيم المنبثقات من لوحة المظهر
// الموحدة؛ الفاتح حرفيًا كما كان (أبيض، شريط
// #dee1e6، نص #202124، ثانوي #5f6368، حد #dadce0،
// مرور #f1f3f4، لهجة #1a73e8) والداكن مقابله من
// اللوحة نفسها لا سطح منفصل.
// نمط CEF الموثق: SetThemeColor قبل الإظهار ثم
// ThemeChanged، وإعادة التطبيق في OnThemeColorsChanged
// لأن تغير ثيم النظام يعيد الألوان القياسية.
void ApplyOnyxTheme(CefRefPtr<CefWindow> window) {
  const auto& p = AppearancePalette();
  const cef_color_t kStrip = AppearanceColor(p.strip);
  const cef_color_t kPill = AppearanceColor(p.omnibox);
  const cef_color_t kBg = AppearanceColor(p.popup_bg);
  const cef_color_t kText = AppearanceColor(p.popup_text);
  const cef_color_t kMuted = AppearanceColor(p.popup_muted);
  const cef_color_t kBorder = AppearanceColor(p.popup_border);
  const cef_color_t kHover = AppearanceColor(p.popup_hover);
  const cef_color_t kAccent = AppearanceColor(p.accent);
  const cef_color_t kOnAccent = AppearanceColor(p.on_accent);
  const struct { int id; cef_color_t c; } kTheme[] = {
      {CEF_ColorSysSurface, kBg},
      {CEF_ColorSysBase, kBg},
      {CEF_ColorSysHeader, kStrip},
      {CEF_ColorSysHeaderInactive, kStrip},
      {CEF_ColorFrameActive, kStrip},
      {CEF_ColorFrameInactive, kStrip},
      {CEF_ColorButtonBackground, kBg},
      {CEF_ColorButtonBackgroundTonal, kPill},
      {CEF_ColorButtonBackgroundProminent, kAccent},
      {CEF_ColorMenuButtonBackground, kBg},
      {CEF_ColorTabBackgroundHighlighted, kBg},
      {CEF_ColorButtonBackgroundPressed, kHover},
      {CEF_ColorMenuBackground, kBg},
      {CEF_ColorTabForeground, kMuted},
      {CEF_ColorTabForegroundSelected, kText},
      {CEF_ColorSysOnSurface, kText},
      {CEF_ColorSysOnHeaderPrimary, kText},
      {CEF_ColorBubbleBackground, kBg},
      {CEF_ColorDialogBackground, kBg},
      {CEF_ColorMenuBorder, kBorder},
      {CEF_ColorMenuItemForeground, kText},
      {CEF_ColorMenuItemForegroundSecondary, kMuted},
      {CEF_ColorMenuItemForegroundDisabled,
       CefColorSetARGB(255, 0x9a, 0xa0, 0xa6)},
      {CEF_ColorMenuItemForegroundHighlighted, kText},
      {CEF_ColorMenuItemForegroundSelected, kText},
      {CEF_ColorMenuItemBackgroundHighlighted, kHover},
      {CEF_ColorMenuItemBackgroundSelected, kHover},
      {CEF_ColorMenuSeparator, kBorder},
      {CEF_ColorMenuIcon, kMuted},
      {CEF_ColorMenuDropmarker, kMuted},
      {CEF_ColorMenuButtonBackgroundSelected, kHover},
      {CEF_ColorButtonForeground, kText},
      {CEF_ColorButtonForegroundTonal, kText},
      {CEF_ColorButtonBorder, kBorder},
      {CEF_ColorTabBorderSelected, kBg},
      {CEF_ColorTabContentSeparator, kBorder},
      {CEF_ColorAppMenuRowBackgroundHovered, kHover},
      {CEF_ColorPrimaryBackground, kBg},
      {CEF_ColorPrimaryForeground, kText},
      {CEF_ColorSysSurfaceVariant, kPill},
      {CEF_ColorSysSurface1, kBg},
      {CEF_ColorSysSurface2, kBg},
      {CEF_ColorSysSurface3, kHover},
      {CEF_ColorSysSurface4, kHover},
      {CEF_ColorSysSurface5, kHover},
      {CEF_ColorSysSurfaceContainerLowest, kBg},
      {CEF_ColorSysSurfaceContainerLow, kBg},
      {CEF_ColorSysSurfaceContainer, kBg},
      {CEF_ColorSysSurfaceContainerHigh, kHover},
      {CEF_ColorSysSurfaceContainerHighest, kHover},
      {CEF_ColorSysBaseContainer, kBg},
      {CEF_ColorSysBaseContainerElevated, kBg},
      {CEF_ColorSysHeaderContainer, kStrip},
      {CEF_ColorSysHeaderContainerInactive, kStrip},
      {CEF_ColorSysPrimary, kAccent},
      {CEF_ColorSysOnPrimary, kOnAccent},
      {CEF_ColorSysPrimaryContainer,
       AppearanceDark() ? CefColorSetARGB(255, 0x39, 0x4a, 0x63)
                        : CefColorSetARGB(255, 0xe8, 0xf0, 0xfe)},
      {CEF_ColorSysOnPrimaryContainer, kText},
      {CEF_ColorSysSecondaryContainer, kPill},
      {CEF_ColorSysOnSecondaryContainer, kText},
      {CEF_ColorSysOnSurfaceVariant, kMuted},
      {CEF_ColorSysOnSurfaceSecondary, kMuted},
      {CEF_ColorSysOnSurfacePrimary, kText},
      {CEF_ColorSysOutline, kBorder},
      {CEF_ColorSysDivider, kBorder},
      {CEF_ColorSysNeutralContainer, kPill},
      {CEF_ColorSysTonalContainer, kPill},
      {CEF_ColorSysOnTonalContainer, kText},
  };
  for (const auto& t : kTheme) window->SetThemeColor(t.id, t.c);
  // حقل العنوان بحبة اللوحة ونصها كما Brave في الوضعين.
  window->SetThemeColor(CEF_ColorTextfieldBackground, kPill);
  window->SetThemeColor(CEF_ColorTextfieldFilledBackground, kPill);
  window->SetThemeColor(CEF_ColorTextfieldHover, kPill);
  window->SetThemeColor(CEF_ColorTextfieldBackgroundDisabled, kPill);
  window->SetThemeColor(CEF_ColorTextfieldOutline, kPill);
  window->SetThemeColor(CEF_ColorTextfieldOutlineDisabled, kPill);
#ifndef _WIN32
  window->SetThemeColor(CEF_ColorNativeTextfieldBorderUnfocused, kPill);
#endif
  window->SetThemeColor(CEF_ColorTextfieldFilledUnderline, kPill);
  window->SetThemeColor(CEF_ColorTextfieldForeground, kText);
  window->SetThemeColor(CEF_ColorTextfieldForegroundPlaceholder, kMuted);
  window->SetThemeColor(CEF_ColorTextfieldSelectionBackground, kAccent);
  window->SetThemeColor(CEF_ColorTextfieldSelectionForeground, kOnAccent);
}
