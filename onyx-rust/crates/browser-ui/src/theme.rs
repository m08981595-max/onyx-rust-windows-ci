//! هوية ONYX RUST: أسود وأبيض مع لمسة ذهبية من صاعقة
//! الأيقونة الرسمية (SPEC-AR.md بنود 11 و32 و33: الواجهة
//! المحسنة بهويتنا قريبة من Brave وجميلة، لا نسخ حرفي).
//! الذهبي لمسة تمييز فقط (حافة التبويب النشط، Shields،
//! تركيز بحث NTP) لا خلفيات واسعة.

/// اسم المنتج كما اختاره عبد الله.
pub const PRODUCT_NAME: &str = "ONYX RUST";

/// لون RGB بسيط مستقل عن أي مكتبة رسم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// تمثيل CSS سداسي مثل `#0a0a0a`.
    #[must_use]
    pub fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// هل اللون رمادي/محايد (لا صبغة لونية)؟ شرط الهوية.
    #[must_use]
    pub const fn is_neutral(self) -> bool {
        self.0 == self.1 && self.1 == self.2
    }
}

pub const BLACK: Rgb = Rgb(0, 0, 0);
pub const WHITE: Rgb = Rgb(255, 255, 255);
/// خلفية النافذة وصفحة البداية.
pub const BACKGROUND: Rgb = Rgb(10, 10, 10);
/// أسطح مرتفعة (بطاقات، شريط عنوان).
pub const SURFACE: Rgb = Rgb(26, 26, 26);
pub const SURFACE_HOVER: Rgb = Rgb(42, 42, 42);
pub const BORDER: Rgb = Rgb(64, 64, 64);
pub const TEXT: Rgb = WHITE;
pub const TEXT_MUTED: Rgb = Rgb(168, 168, 168);
/// ذهبي الهوية (صاعقة الأيقونة): لمسة تمييز فقط.
pub const ACCENT: Rgb = Rgb(255, 204, 0);
/// TEAM18 — كروم الصورة المعتمدة (نسخة أخوه في كروم،
/// `image-f7315df0.png` ‏1344×756): قياسات/ألوان مقاسة
/// بالبكسل من الصورة نفسها لا مخترعة. شريط التبويبات
/// بني/زيتي داكن، والتولبار أفتح منه، والتبويب النشط
/// بلون التولبار نفسه مندمجًا فيه بلا إطار ذهبي (كما
/// كروم)، وغير النشط يذوب في الشريط، والنص كريمي.
/// الهوية هويتنا: شريحة «ONYX RUST» بمعيّننا مكان
/// شريحة Chrome، وأيقونة التبويب معيّننا المعتمد.
pub const TAB_STRIP_BG: Rgb = Rgb(0x2a, 0x20, 0x10); // TEAM25 مقاس image.jpg
/// خلفية التولبار (وشريط الإشارات) في الصورة.
pub const TOOLBAR_BG: Rgb = Rgb(0x5e, 0x4c, 0x29); // TEAM25
pub const BOOKMARK_BAR_BG: Rgb = TOOLBAR_BG;
/// نص الكروم الكريمي وأيقوناته، وثانويّه.
pub const CHROME_TEXT: Rgb = Rgb(0xe8, 0xdd, 0xbf);
pub const CHROME_MUTED: Rgb = Rgb(0xd8, 0xc9, 0xa3); // TEAM25 تباين على تولبار أفتح
/// التبويب النشط بلون التولبار مندمجًا فيه (TEAM18)،
/// نصه كريمي فاتح، وحدّه لون التولبار نفسه فلا إطار
/// مرئي — الاندماج هو الشكل في الصورة المعتمدة.
pub const TAB_ACTIVE_BG: Rgb = Rgb(0x74, 0x5d, 0x32); // TEAM25 قاع تدرج النشط المضيء
pub const TAB_ACTIVE_TEXT: Rgb = Rgb(0xf2, 0xe8, 0xd0);
pub const TAB_ACTIVE_ACCENT: Rgb = ACCENT;
pub const TAB_ACTIVE_BORDER: Rgb = TAB_ACTIVE_BG;
/// تبويب غير نشط يذوب في الشريط ومروره أفتح قليلًا
/// (مشتق بين الشريط والتولبار، لا عينة مرور في
/// الصورة)، ونص مقروء بتباين مقاس في الاختبارات.
pub const TAB_INACTIVE_BG: Rgb = TAB_STRIP_BG;
pub const TAB_INACTIVE_TEXT: Rgb = Rgb(0xc9, 0xbb, 0x9c);
pub const TAB_HOVER_BG: Rgb = Rgb(0x45, 0x35, 0x1a);
pub const TAB_HOVER_TEXT: Rgb = TAB_ACTIVE_TEXT;
/// فاصل غير النشطة: أفتح من الشريط بدرجة الصورة.
pub const TAB_SEPARATOR: Rgb = Rgb(0x6b, 0x55, 0x2c);
/// قائمة داكنة بهوية ONYX (TEAM12) بدل قائمة CEF
/// البيضاء في Alloy/Linux: سطح مرتفع قليلًا عن الخلفية،
/// مرور أفتح، حد محايد وخط ذهبي علوي عند المضيف/HTML.
pub const MENU_BG: Rgb = Rgb(20, 20, 20);
pub const MENU_HOVER_BG: Rgb = SURFACE_HOVER;
pub const MENU_BORDER: Rgb = Rgb(58, 58, 58);
pub const MENU_TEXT: Rgb = WHITE;
pub const MENU_SHORTCUT: Rgb = TEXT_MUTED;
pub const MENU_SEPARATOR: Rgb = Rgb(44, 44, 44);
pub const MENU_DISABLED_TEXT: Rgb = Rgb(110, 110, 110);
/// بطاقة widget في NTP: زجاج داكن فوق الخلفية السوداء؛
/// حدها الذهبي الشفاف في CSS، والسطح هنا أساسها الصلب.
pub const NTP_WIDGET_BG: Rgb = SURFACE;
pub const NTP_WIDGET_BORDER: Rgb = MENU_BORDER;
/// حبة شريط العنوان (TEAM18، الصورة المعتمدة): غائرة
/// أغمق من التولبار بحد خافت، داخلها عند بداية
/// الاتجاه شريحة هوية «ONYX RUST» بلون التولبار
/// ومعيّننا الذهبي (مكان شريحة Chrome في الصورة)،
/// ودرع ذهبي ونجمة كريمية داخل نهايتها.
pub const OMNIBOX_BG: Rgb = Rgb(0x46, 0x36, 0x1c); // TEAM25 أغمق من التولبار
pub const OMNIBOX_BORDER: Rgb = Rgb(0x8a, 0x71, 0x3f);
pub const OMNIBOX_ICON: Rgb = ACCENT;
pub const OMNIBOX_STAR: Rgb = CHROME_TEXT;
/// شريحة الهوية داخل الحبة: سطح التولبار ونص كريمي.
pub const IDENTITY_CHIP_BG: Rgb = Rgb(0x66, 0x56, 0x35); // TEAM25 شريحة المرجع
pub const IDENTITY_CHIP_TEXT: Rgb = TAB_ACTIVE_TEXT;
/// TEAM18-SHIELDS — لوحة Shields في الصورة المعتمدة
/// (`image-26ffef27.png` ‏1344×756، لوحة يسار RTL):
/// زجاج داكن دافئ شفاف فوق صورة جبال، فألوانه تتدرج
/// مع ما خلفه (أعلى ≈`#25221d` ووسط دافئ ≈`#463626`
/// وأسفل ≈`#21211f`)؛ الأساس الصلب هنا عينة الأعلى
/// لأن مضيف CEF يرسمها نافذة معتمة لا زجاجًا فوق
/// الصفحة (فرق معلن في TEAM18-MIRROR-SHIELDS-AR).
/// موقع/عداد ذهبي، نص كريمي، ثانوي كريمي خافت،
/// فواصل صفوف بعرض اللوحة وحد دافئ خافت، ومفتاح
/// تشغيل أبيض ممتلئ بمقبض داكن كما الصورة حرفيًا
/// (لا ذهبي الإعدادات) وإيقاف إطار كريمي بمقبض فاتح.
pub const SHIELDS_BG: Rgb = Rgb(0x33, 0x2b, 0x22);
pub const SHIELDS_BORDER: Rgb = Rgb(0x5a, 0x50, 0x42);
pub const SHIELDS_SEPARATOR: Rgb = Rgb(0x4d, 0x42, 0x34);
pub const SHIELDS_TEXT: Rgb = Rgb(0xf2, 0xea, 0xd8);
pub const SHIELDS_MUTED: Rgb = CHROME_MUTED;
pub const SHIELDS_GOLD: Rgb = ACCENT;
pub const SHIELDS_TOGGLE_ON: Rgb = WHITE;
pub const SHIELDS_TOGGLE_KNOB_OFF: Rgb = CHROME_TEXT;

impl Rgb {
    /// إضاءة نسبية WCAG ‏2.x.
    #[must_use]
    pub fn relative_luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let v = f64::from(c) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }

    /// نسبة تباين WCAG بين لونين (1..=21).
    #[must_use]
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// كل ألوان الهوية، لاختبارها دفعة واحدة.
pub const PALETTE: [Rgb; 44] = [
    BLACK,
    WHITE,
    BACKGROUND,
    SURFACE,
    SURFACE_HOVER,
    BORDER,
    TEXT,
    TEXT_MUTED,
    TAB_ACTIVE_BG,
    TAB_ACTIVE_TEXT,
    TAB_STRIP_BG,
    TOOLBAR_BG,
    BOOKMARK_BAR_BG,
    CHROME_TEXT,
    CHROME_MUTED,
    TAB_INACTIVE_BG,
    TAB_INACTIVE_TEXT,
    TAB_HOVER_BG,
    TAB_HOVER_TEXT,
    ACCENT,
    TAB_ACTIVE_ACCENT,
    TAB_ACTIVE_BORDER,
    TAB_SEPARATOR,
    MENU_BG,
    MENU_HOVER_BG,
    MENU_BORDER,
    MENU_TEXT,
    MENU_SHORTCUT,
    MENU_SEPARATOR,
    MENU_DISABLED_TEXT,
    NTP_WIDGET_BG,
    NTP_WIDGET_BORDER,
    OMNIBOX_BG,
    OMNIBOX_BORDER,
    OMNIBOX_ICON,
    OMNIBOX_STAR,
    IDENTITY_CHIP_BG,
    IDENTITY_CHIP_TEXT,
    SHIELDS_BG,
    SHIELDS_BORDER,
    SHIELDS_SEPARATOR,
    SHIELDS_TEXT,
    SHIELDS_MUTED,
    SHIELDS_TOGGLE_KNOB_OFF,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_is_black_white_and_neutral_grays_only() {
        // TEAM18: أسطح الصفحات أسود/أبيض/محايد وذهبي
        // الهوية، والكروم وحده بني/كريمي مقاس من
        // الصورة المعتمدة (شريط/تولبار/حبة/شريحة).
        let chrome = [
            TAB_STRIP_BG,
            TOOLBAR_BG,
            CHROME_TEXT,
            CHROME_MUTED,
            TAB_ACTIVE_TEXT,
            TAB_INACTIVE_TEXT,
            TAB_HOVER_BG,
            TAB_SEPARATOR,
            TAB_ACTIVE_BG,
            IDENTITY_CHIP_BG,
            OMNIBOX_BG,
            OMNIBOX_BORDER,
            // TEAM18-SHIELDS: بني/كريمي لوحة الصورة.
            SHIELDS_BG,
            SHIELDS_BORDER,
            SHIELDS_SEPARATOR,
            SHIELDS_TEXT,
            SHIELDS_MUTED,
            SHIELDS_TOGGLE_KNOB_OFF,
        ];
        assert!(PALETTE
            .iter()
            .all(|c| c.is_neutral() || *c == ACCENT || chrome.contains(c)));
        // عينات الصورة بالحرف (1344×756):
        assert_eq!(TAB_STRIP_BG.css(), "#2a2010");
        assert_eq!(TOOLBAR_BG.css(), "#5e4c29");
        assert_eq!(TAB_ACTIVE_BG.css(), "#745d32");
        assert_eq!(TAB_ACTIVE_BORDER, TAB_ACTIVE_BG);
        assert_eq!(OMNIBOX_BG.css(), "#46361c");
        assert_eq!(IDENTITY_CHIP_BG.css(), "#665635");
        // TEAM18-SHIELDS عينات لوحة الصورة بالحرف:
        assert_eq!(SHIELDS_BG.css(), "#332b22");
        assert_eq!(SHIELDS_BORDER.css(), "#5a5042");
        assert_eq!(SHIELDS_SEPARATOR.css(), "#4d4234");
        assert_eq!(SHIELDS_TEXT.css(), "#f2ead8");
        assert_eq!(SHIELDS_GOLD, ACCENT);
        assert_eq!(SHIELDS_TOGGLE_ON, WHITE);
        assert_eq!(ACCENT.css(), "#ffcc00");
        assert_eq!(BLACK.css(), "#000000");
        assert_eq!(WHITE.css(), "#ffffff");
        assert_eq!(BACKGROUND.css(), "#0a0a0a");
    }

    #[test]
    fn chrome_text_pairs_meet_wcag_contrast() {
        // VIS-01/CLOSE-02: كل زوج نص/خلفية في الكروم
        // 4.5:1 على الأقل، والنشط أقصى تباين.
        for (fg, bg) in [
            (TAB_ACTIVE_TEXT, TAB_ACTIVE_BG),
            (TAB_INACTIVE_TEXT, TAB_INACTIVE_BG),
            (TAB_HOVER_TEXT, TAB_HOVER_BG),
            (TEXT, BACKGROUND),
            (TEXT_MUTED, BACKGROUND),
            (TEXT_MUTED, SURFACE),
            (ACCENT, BACKGROUND),
            (BLACK, ACCENT),
            // TEAM12: قائمة داكنة وwidgets NTP مقروءة أيضًا.
            (MENU_TEXT, MENU_BG),
            (MENU_TEXT, MENU_HOVER_BG),
            (MENU_SHORTCUT, MENU_BG),
            (TEXT, NTP_WIDGET_BG),
            (TEXT_MUTED, NTP_WIDGET_BG),
            // TEAM18: كريمي الكروم على بني الصورة.
            (CHROME_TEXT, TOOLBAR_BG),
            (CHROME_MUTED, TAB_STRIP_BG),
            (CHROME_MUTED, TOOLBAR_BG),
            (TAB_INACTIVE_TEXT, TAB_STRIP_BG),
            (IDENTITY_CHIP_TEXT, IDENTITY_CHIP_BG),
            (WHITE, OMNIBOX_BG),
            (ACCENT, TAB_STRIP_BG),
            (ACCENT, TOOLBAR_BG),
            // TEAM18-SHIELDS: نص/عداد/ثانوي اللوحة.
            (SHIELDS_TEXT, SHIELDS_BG),
            (SHIELDS_MUTED, SHIELDS_BG),
            (SHIELDS_GOLD, SHIELDS_BG),
        ] {
            assert!(
                fg.contrast_ratio(bg) >= 4.5,
                "{fg:?} on {bg:?} = {}",
                fg.contrast_ratio(bg)
            );
        }
        assert!((BLACK.contrast_ratio(WHITE) - 21.0).abs() < 0.01);
        // تأكيدات Sol (الدالة قائمة أصلًا بنفس الصيغة):
        assert!(ACCENT.contrast_ratio(BLACK) > 7.0);
        assert!(TAB_ACTIVE_TEXT.contrast_ratio(TAB_ACTIVE_BG) >= 4.5); // TEAM25 نشط مضيء
        assert_eq!(ACCENT.contrast_ratio(BLACK), BLACK.contrast_ratio(ACCENT));
        // TEAM18: الإشارات بلون التولبار لا الشريط.
        assert_eq!(TOOLBAR_BG, BOOKMARK_BAR_BG);
        assert_ne!(TAB_STRIP_BG, TOOLBAR_BG);
    }
}
