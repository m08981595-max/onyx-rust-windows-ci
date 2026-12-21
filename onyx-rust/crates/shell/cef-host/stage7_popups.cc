// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ثيم النوافذ المنبثقة

#include "stage7_popups.h"


// WAVE13-UI: ثيم فاتح كما Brave بدل الداكن الذهبي
// السابق (حد موجة 12 المعلن): أسطح بيضاء، شريط
// تبويبات #dee1e6، نص #202124، ثانوي #5f6368،
// حد #dadce0، مرور #f1f3f4، لهجة #1a73e8.
// نمط CEF الموثق: SetThemeColor قبل الإظهار ثم
// ThemeChanged، وإعادة التطبيق في OnThemeColorsChanged
// لأن تغير ثيم النظام يعيد الألوان القياسية.
void ApplyOnyxTheme(CefRefPtr<CefWindow> window) {
  const cef_color_t kStripLight = CefColorSetARGB(255, 0xde, 0xe1, 0xe6);
  const cef_color_t kPillLight = CefColorSetARGB(255, 0xf1, 0xf3, 0xf4);
  const struct { int id; cef_color_t c; } kTheme[] = {
      {CEF_ColorSysSurface, color::kPopupBg},
      {CEF_ColorSysBase, color::kPopupBg},
      {CEF_ColorSysHeader, kStripLight},
      {CEF_ColorSysHeaderInactive, kStripLight},
      {CEF_ColorFrameActive, kStripLight},
      {CEF_ColorFrameInactive, kStripLight},
      {CEF_ColorButtonBackground, color::kPopupBg},
      {CEF_ColorButtonBackgroundTonal, kPillLight},
      {CEF_ColorButtonBackgroundProminent, color::kPopupAccent},
      {CEF_ColorMenuButtonBackground, color::kPopupBg},
      {CEF_ColorTabBackgroundHighlighted, color::kPopupBg},
      {CEF_ColorButtonBackgroundPressed, color::kPopupHover},
      {CEF_ColorMenuBackground, color::kPopupBg},
      {CEF_ColorTabForeground, color::kPopupMuted},
      {CEF_ColorTabForegroundSelected, color::kPopupText},
      {CEF_ColorSysOnSurface, color::kPopupText},
      {CEF_ColorSysOnHeaderPrimary, color::kPopupText},
      {CEF_ColorBubbleBackground, color::kPopupBg},
      {CEF_ColorDialogBackground, color::kPopupBg},
      {CEF_ColorMenuBorder, color::kPopupBorder},
      {CEF_ColorMenuItemForeground, color::kPopupText},
      {CEF_ColorMenuItemForegroundSecondary, color::kPopupMuted},
      {CEF_ColorMenuItemForegroundDisabled,
       CefColorSetARGB(255, 0x9a, 0xa0, 0xa6)},
      {CEF_ColorMenuItemForegroundHighlighted, color::kPopupText},
      {CEF_ColorMenuItemForegroundSelected, color::kPopupText},
      {CEF_ColorMenuItemBackgroundHighlighted, color::kPopupHover},
      {CEF_ColorMenuItemBackgroundSelected, color::kPopupHover},
      {CEF_ColorMenuSeparator, color::kPopupBorder},
      {CEF_ColorMenuIcon, color::kPopupMuted},
      {CEF_ColorMenuDropmarker, color::kPopupMuted},
      {CEF_ColorMenuButtonBackgroundSelected, color::kPopupHover},
      {CEF_ColorButtonForeground, color::kPopupText},
      {CEF_ColorButtonForegroundTonal, color::kPopupText},
      {CEF_ColorButtonBorder, color::kPopupBorder},
      {CEF_ColorTabBorderSelected, color::kPopupBg},
      {CEF_ColorTabContentSeparator, color::kPopupBorder},
      {CEF_ColorAppMenuRowBackgroundHovered, color::kPopupHover},
      {CEF_ColorPrimaryBackground, color::kPopupBg},
      {CEF_ColorPrimaryForeground, color::kPopupText},
      {CEF_ColorSysSurfaceVariant, kPillLight},
      {CEF_ColorSysSurface1, color::kPopupBg},
      {CEF_ColorSysSurface2, color::kPopupBg},
      {CEF_ColorSysSurface3, color::kPopupHover},
      {CEF_ColorSysSurface4, color::kPopupHover},
      {CEF_ColorSysSurface5, color::kPopupHover},
      {CEF_ColorSysSurfaceContainerLowest, color::kPopupBg},
      {CEF_ColorSysSurfaceContainerLow, color::kPopupBg},
      {CEF_ColorSysSurfaceContainer, color::kPopupBg},
      {CEF_ColorSysSurfaceContainerHigh, color::kPopupHover},
      {CEF_ColorSysSurfaceContainerHighest, color::kPopupHover},
      {CEF_ColorSysBaseContainer, color::kPopupBg},
      {CEF_ColorSysBaseContainerElevated, color::kPopupBg},
      {CEF_ColorSysHeaderContainer, kStripLight},
      {CEF_ColorSysHeaderContainerInactive, kStripLight},
      {CEF_ColorSysPrimary, color::kPopupAccent},
      {CEF_ColorSysOnPrimary, color::kWhite},
      {CEF_ColorSysPrimaryContainer,
       CefColorSetARGB(255, 0xe8, 0xf0, 0xfe)},
      {CEF_ColorSysOnPrimaryContainer, color::kPopupText},
      {CEF_ColorSysSecondaryContainer, kPillLight},
      {CEF_ColorSysOnSecondaryContainer, color::kPopupText},
      {CEF_ColorSysOnSurfaceVariant, color::kPopupMuted},
      {CEF_ColorSysOnSurfaceSecondary, color::kPopupMuted},
      {CEF_ColorSysOnSurfacePrimary, color::kPopupText},
      {CEF_ColorSysOutline, color::kPopupBorder},
      {CEF_ColorSysDivider, color::kPopupBorder},
      {CEF_ColorSysNeutralContainer, kPillLight},
      {CEF_ColorSysTonalContainer, kPillLight},
      {CEF_ColorSysOnTonalContainer, color::kPopupText},
  };
  for (const auto& t : kTheme) window->SetThemeColor(t.id, t.c);
  // حقل العنوان بحبة فاتحة #f1f3f4 ونص داكن كما Brave.
  window->SetThemeColor(CEF_ColorTextfieldBackground, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldFilledBackground, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldHover, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldBackgroundDisabled, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldOutline, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldOutlineDisabled, kPillLight);
#ifndef _WIN32
  window->SetThemeColor(CEF_ColorNativeTextfieldBorderUnfocused,
                        kPillLight);
#endif
  window->SetThemeColor(CEF_ColorTextfieldFilledUnderline, kPillLight);
  window->SetThemeColor(CEF_ColorTextfieldForeground, color::kPopupText);
  window->SetThemeColor(CEF_ColorTextfieldForegroundPlaceholder,
                        color::kPopupMuted);
  window->SetThemeColor(CEF_ColorTextfieldSelectionBackground,
                        color::kPopupAccent);
  window->SetThemeColor(CEF_ColorTextfieldSelectionForeground,
                        color::kWhite);
}
