#![allow(dead_code)]

//! 视觉令牌：Lumen 风浅灰 chrome + 深色变体；启动门 mac 灰阶对齐主 UI。

use crate::nav::NavItem;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Margin, Rounding, Sense, Stroke, Style,
    TextStyle, Vec2, Visuals,
};
use mijian_core::store::MemoCategory;
use mijian_core::ThemePreference;
use parking_lot::RwLock;
use std::sync::OnceLock;

/// 解析后的主题模式（非用户偏好）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    /// 柔美粉：浅色基底 + 玫瑰雾面配色
    Blush,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub navy: Color32,
    pub navy_mid: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warn: Color32,
    pub list_hover: Color32,
    pub widget_active: Color32,
    pub code_bg: Color32,
    pub mac_bg: Color32,
    pub mac_bg_top: Color32,
    pub mac_card: Color32,
    pub mac_separator: Color32,
    pub mac_fill: Color32,
    pub mac_fill_hover: Color32,
    pub mac_text: Color32,
    pub mac_text_secondary: Color32,
    pub mac_text_tertiary: Color32,
    pub mac_blue: Color32,
    pub mac_blue_pressed: Color32,
    pub mac_red: Color32,
    /// 顶栏/菜单文字色（浅色主题为深字）
    pub chrome_fg: Color32,
    pub chrome_stroke: Color32,
    pub remind_bg: Color32,
    pub remind_fg: Color32,
    /// 分类壳层主色（蓝）
    pub shell_accent: Color32,
    pub shell_accent_soft: Color32,
    pub shell_nav_selected: Color32,
    pub shell_chip_green: Color32,
    pub shell_chip_green_fg: Color32,
    pub shell_chip_gray: Color32,
    pub shell_chip_gray_fg: Color32,
    pub shell_warn_bg: Color32,
    pub shell_warn_fg: Color32,
    pub shell_tag_bg: Color32,
    pub shell_tag_fg: Color32,
    pub shell_women_pill: Color32,
    pub shell_women_pill_fg: Color32,
    pub shell_men_pill: Color32,
    pub shell_men_pill_fg: Color32,
    pub period_pink_bg: Color32,
    pub period_day: Color32,
    pub period_fertile: Color32,
}

pub const ROUND_CARD: f32 = 10.0;
pub const ROUND_CTRL: f32 = 8.0;
/// 主壳左右浮卡片圆角（对齐效果稿 16px）
pub const ROUND_SHELL: f32 = 16.0;
pub const MAC_ROUND_SHEET: f32 = 10.0;
pub const MAC_ROUND_CTRL: f32 = 6.0;
pub const MAC_ROUND_PILL: f32 = 8.0;
/// 文字/菜单选中底：统一浅蓝，正文字色不变以保证对比度。
pub const SELECTION_BG: Color32 = Color32::from_rgb(0xBF, 0xDB, 0xFE);

fn light_palette() -> Palette {
    // 对齐 docs/ui-mockup：暖纸底 + 松针绿
    Palette {
        navy: Color32::from_rgb(0xFA, 0xF8, 0xF5),
        navy_mid: Color32::from_rgb(0xE2, 0xDC, 0xD3),
        bg: Color32::from_rgb(0xEB, 0xE6, 0xDF),
        panel: Color32::from_rgb(0xFA, 0xF8, 0xF5),
        card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        border: Color32::from_rgb(0xD8, 0xD2, 0xC8),
        border_strong: Color32::from_rgb(0xC4, 0xBC, 0xB0),
        text: Color32::from_rgb(0x1C, 0x24, 0x20),
        text_muted: Color32::from_rgb(0x5A, 0x65, 0x5E),
        accent: Color32::from_rgb(0x2F, 0x5D, 0x4A),
        accent_hover: Color32::from_rgb(0x24, 0x4A, 0x3B),
        accent_soft: Color32::from_rgb(0xE4, 0xEF, 0xE9),
        success: Color32::from_rgb(0x1F, 0x7A, 0x4D),
        success_soft: Color32::from_rgb(0xDC, 0xF5, 0xE7),
        danger: Color32::from_rgb(0xB4, 0x23, 0x18),
        danger_soft: Color32::from_rgb(0xFE, 0xE4, 0xE2),
        warn: Color32::from_rgb(0xB4, 0x53, 0x09),
        list_hover: Color32::from_rgb(0xF0, 0xEB, 0xE4),
        widget_active: Color32::from_rgb(0xD5, 0xE8, 0xDE),
        code_bg: Color32::from_rgb(0xF3, 0xEF, 0xE8),
        mac_bg: Color32::from_rgb(0xEB, 0xE6, 0xDF),
        mac_bg_top: Color32::from_rgb(0xFA, 0xF8, 0xF5),
        mac_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        mac_separator: Color32::from_rgb(0xD8, 0xD2, 0xC8),
        mac_fill: Color32::from_rgb(0xFA, 0xF8, 0xF5),
        mac_fill_hover: Color32::from_rgb(0xF0, 0xEB, 0xE4),
        mac_text: Color32::from_rgb(0x1C, 0x24, 0x20),
        mac_text_secondary: Color32::from_rgb(0x5A, 0x65, 0x5E),
        mac_text_tertiary: Color32::from_rgb(0x8A, 0x93, 0x8C),
        mac_blue: Color32::from_rgb(0x2F, 0x5D, 0x4A),
        mac_blue_pressed: Color32::from_rgb(0x24, 0x4A, 0x3B),
        mac_red: Color32::from_rgb(0xB4, 0x23, 0x18),
        chrome_fg: Color32::from_rgb(0x1C, 0x24, 0x20),
        chrome_stroke: Color32::from_rgb(0xD8, 0xD2, 0xC8),
        remind_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
        remind_fg: Color32::from_rgb(0xB4, 0x53, 0x09),
        shell_accent: Color32::from_rgb(0x2F, 0x5D, 0x4A),
        shell_accent_soft: Color32::from_rgb(0xE4, 0xEF, 0xE9),
        shell_nav_selected: Color32::from_rgb(0xE4, 0xEF, 0xE9),
        shell_chip_green: Color32::from_rgb(0xDC, 0xF5, 0xE7),
        shell_chip_green_fg: Color32::from_rgb(0x1F, 0x7A, 0x4D),
        shell_chip_gray: Color32::from_rgb(0xEE, 0xEA, 0xE3),
        shell_chip_gray_fg: Color32::from_rgb(0x5A, 0x65, 0x5E),
        shell_warn_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
        shell_warn_fg: Color32::from_rgb(0xB4, 0x53, 0x09),
        shell_tag_bg: Color32::from_rgb(0xE4, 0xEF, 0xE9),
        shell_tag_fg: Color32::from_rgb(0x2F, 0x5D, 0x4A),
        shell_women_pill: Color32::from_rgb(0xFD, 0xE8, 0xF0),
        shell_women_pill_fg: Color32::from_rgb(0xDB, 0x27, 0x7A),
        shell_men_pill: Color32::from_rgb(0xE0, 0xF2, 0xFE),
        shell_men_pill_fg: Color32::from_rgb(0x03, 0x67, 0xA1),
        // 预测浅填：够粉可辨、仍浅于手标实填；易孕：描边/角标用色，需与白底高对比
        period_pink_bg: Color32::from_rgb(0xFB, 0xCF, 0xE8),
        period_day: Color32::from_rgb(0xDB, 0x27, 0x7A),
        period_fertile: Color32::from_rgb(0x0F, 0x76, 0x6E),
    }
}

/// 柔美：雾面浅粉底 + 玫瑰强调，低对比柔和，适合长时间阅读与女性私密场景。
fn blush_palette() -> Palette {
    Palette {
        navy: Color32::from_rgb(0xFD, 0xF2, 0xF8),
        navy_mid: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        bg: Color32::from_rgb(0xFF, 0xF7, 0xFA),
        panel: Color32::from_rgb(0xFD, 0xF2, 0xF8),
        card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        border: Color32::from_rgb(0xFB, 0xE4, 0xEF),
        border_strong: Color32::from_rgb(0xF9, 0xC8, 0xDC),
        text: Color32::from_rgb(0x4A, 0x2C, 0x3D),
        text_muted: Color32::from_rgb(0x9D, 0x71, 0x88),
        accent: Color32::from_rgb(0xE8, 0x5A, 0x9B),
        accent_hover: Color32::from_rgb(0xDB, 0x27, 0x7A),
        accent_soft: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        success: Color32::from_rgb(0x0D, 0x94, 0x88),
        success_soft: Color32::from_rgb(0xCC, 0xFB, 0xF1),
        danger: Color32::from_rgb(0xE1, 0x1D, 0x48),
        danger_soft: Color32::from_rgb(0xFF, 0xE4, 0xE6),
        warn: Color32::from_rgb(0xC2, 0x4B, 0x6E),
        list_hover: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        widget_active: Color32::from_rgb(0xFB, 0xD0, 0xE8),
        code_bg: Color32::from_rgb(0xFD, 0xF2, 0xF8),
        mac_bg: Color32::from_rgb(0xFD, 0xF2, 0xF8),
        mac_bg_top: Color32::from_rgb(0xFF, 0xF7, 0xFA),
        mac_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        mac_separator: Color32::from_rgb(0xFB, 0xE4, 0xEF),
        mac_fill: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        mac_fill_hover: Color32::from_rgb(0xFB, 0xD0, 0xE8),
        mac_text: Color32::from_rgb(0x4A, 0x2C, 0x3D),
        mac_text_secondary: Color32::from_rgb(0x9D, 0x71, 0x88),
        mac_text_tertiary: Color32::from_rgb(0xB8, 0x8F, 0xA3),
        mac_blue: Color32::from_rgb(0xE8, 0x5A, 0x9B),
        mac_blue_pressed: Color32::from_rgb(0xDB, 0x27, 0x7A),
        mac_red: Color32::from_rgb(0xE1, 0x1D, 0x48),
        chrome_fg: Color32::from_rgb(0x4A, 0x2C, 0x3D),
        chrome_stroke: Color32::from_rgb(0xFB, 0xE4, 0xEF),
        remind_bg: Color32::from_rgb(0xFF, 0xED, 0xD5),
        remind_fg: Color32::from_rgb(0xC2, 0x41, 0x0C),
        shell_accent: Color32::from_rgb(0xE8, 0x5A, 0x9B),
        shell_accent_soft: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        shell_nav_selected: Color32::from_rgb(0xFB, 0xD0, 0xE8),
        shell_chip_green: Color32::from_rgb(0xCC, 0xFB, 0xF1),
        shell_chip_green_fg: Color32::from_rgb(0x0D, 0x94, 0x88),
        shell_chip_gray: Color32::from_rgb(0xFD, 0xF2, 0xF8),
        shell_chip_gray_fg: Color32::from_rgb(0x9D, 0x71, 0x88),
        shell_warn_bg: Color32::from_rgb(0xFF, 0xF1, 0xF2),
        shell_warn_fg: Color32::from_rgb(0xBE, 0x12, 0x3C),
        shell_tag_bg: Color32::from_rgb(0xFC, 0xE7, 0xF3),
        shell_tag_fg: Color32::from_rgb(0xBE, 0x18, 0x5D),
        shell_women_pill: Color32::from_rgb(0xFB, 0xD0, 0xE8),
        shell_women_pill_fg: Color32::from_rgb(0xBE, 0x18, 0x5D),
        shell_men_pill: Color32::from_rgb(0xE0, 0xF2, 0xFE),
        shell_men_pill_fg: Color32::from_rgb(0x0C, 0x4A, 0x6E),
        period_pink_bg: Color32::from_rgb(0xFB, 0xD0, 0xE8),
        period_day: Color32::from_rgb(0xBE, 0x18, 0x5D),
        period_fertile: Color32::from_rgb(0x0F, 0x76, 0x6E),
    }
}

/// 深色：浅灰顶栏条（略亮于 bg），避免旧海军蓝块。
fn dark_palette() -> Palette {
    Palette {
        navy: Color32::from_rgb(0x32, 0x32, 0x36),
        navy_mid: Color32::from_rgb(0x3A, 0x3A, 0x3E),
        bg: Color32::from_rgb(0x28, 0x28, 0x2C),
        panel: Color32::from_rgb(0x2E, 0x2E, 0x32),
        card: Color32::from_rgb(0x36, 0x36, 0x3A),
        border: Color32::from_rgb(0x48, 0x48, 0x4C),
        border_strong: Color32::from_rgb(0x5A, 0x5A, 0x5E),
        text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        text_muted: Color32::from_rgb(0xA1, 0xA1, 0xA6),
        accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
        accent_hover: Color32::from_rgb(0x40, 0x9C, 0xFF),
        accent_soft: Color32::from_rgb(0x1C, 0x3A, 0x5C),
        success: Color32::from_rgb(0x3D, 0xA8, 0x7C),
        success_soft: Color32::from_rgb(0x1F, 0x3A, 0x30),
        danger: Color32::from_rgb(0xE0, 0x5C, 0x5C),
        danger_soft: Color32::from_rgb(0x4A, 0x2A, 0x2A),
        warn: Color32::from_rgb(0xD4, 0xA0, 0x3C),
        list_hover: Color32::from_rgb(0x3E, 0x3E, 0x42),
        widget_active: Color32::from_rgb(0x2F, 0x4A, 0x6E),
        code_bg: Color32::from_rgb(0x2A, 0x2A, 0x2E),
        mac_bg: Color32::from_rgb(0x2E, 0x2E, 0x32),
        mac_bg_top: Color32::from_rgb(0x32, 0x32, 0x36),
        mac_card: Color32::from_rgb(0x3A, 0x3A, 0x3E),
        mac_separator: Color32::from_rgb(0x48, 0x48, 0x4C),
        mac_fill: Color32::from_rgb(0x3A, 0x3A, 0x3E),
        mac_fill_hover: Color32::from_rgb(0x48, 0x48, 0x4C),
        mac_text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        mac_text_secondary: Color32::from_rgb(0xA1, 0xA1, 0xA6),
        mac_text_tertiary: Color32::from_rgb(0x8E, 0x8E, 0x93),
        mac_blue: Color32::from_rgb(0x0A, 0x84, 0xFF),
        mac_blue_pressed: Color32::from_rgb(0x00, 0x6E, 0xD8),
        mac_red: Color32::from_rgb(0xFF, 0x45, 0x3A),
        chrome_fg: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        chrome_stroke: Color32::from_rgb(0x48, 0x48, 0x4C),
        remind_bg: Color32::from_rgb(0x4A, 0x3C, 0x1A),
        remind_fg: Color32::from_rgb(0xE8, 0xC4, 0x6A),
        shell_accent: Color32::from_rgb(0x60, 0xA5, 0xFA),
        shell_accent_soft: Color32::from_rgb(0x1E, 0x3A, 0x5F),
        shell_nav_selected: Color32::from_rgb(0x1E, 0x3A, 0x5F),
        shell_chip_green: Color32::from_rgb(0x1F, 0x3A, 0x30),
        shell_chip_green_fg: Color32::from_rgb(0x6E, 0xE7, 0xB7),
        shell_chip_gray: Color32::from_rgb(0x3A, 0x3A, 0x3E),
        shell_chip_gray_fg: Color32::from_rgb(0xA1, 0xA1, 0xA6),
        shell_warn_bg: Color32::from_rgb(0x4A, 0x3C, 0x1A),
        shell_warn_fg: Color32::from_rgb(0xFB, 0xBF, 0x24),
        shell_tag_bg: Color32::from_rgb(0x1E, 0x3A, 0x5F),
        shell_tag_fg: Color32::from_rgb(0x93, 0xC5, 0xFD),
        shell_women_pill: Color32::from_rgb(0x4A, 0x2A, 0x38),
        shell_women_pill_fg: Color32::from_rgb(0xF4, 0x72, 0xB6),
        shell_men_pill: Color32::from_rgb(0x1E, 0x3A, 0x5F),
        shell_men_pill_fg: Color32::from_rgb(0x7D, 0xD3, 0xFC),
        period_pink_bg: Color32::from_rgb(0x5C, 0x2E, 0x42),
        period_day: Color32::from_rgb(0xF4, 0x72, 0xB6),
        period_fertile: Color32::from_rgb(0x5E, 0xEA, 0xD4),
    }
}

fn current_lock() -> &'static RwLock<Palette> {
    static LOCK: OnceLock<RwLock<Palette>> = OnceLock::new();
    LOCK.get_or_init(|| RwLock::new(light_palette()))
}

pub fn c() -> Palette {
    *current_lock().read()
}

pub fn set_current(p: Palette) {
    *current_lock().write() = p;
}

pub fn palette_for(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Light => light_palette(),
        ThemeMode::Dark => dark_palette(),
        ThemeMode::Blush => blush_palette(),
    }
}

/// 将用户偏好解析为具体模式。`system_dark=None` 时按浅色回退。
pub fn resolve(pref: ThemePreference, system_dark: Option<bool>) -> ThemeMode {
    match pref {
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
        ThemePreference::Blush => ThemeMode::Blush,
        ThemePreference::System => {
            if system_dark.unwrap_or(false) {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            }
        }
    }
}

/// 读取操作系统是否偏好深色（egui 0.27 无 system_theme，自检）。
pub fn system_prefers_dark() -> Option<bool> {
    #[cfg(windows)]
    {
        system_prefers_dark_windows()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn system_prefers_dark_windows() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };

    // Software\Microsoft\Windows\CurrentVersion\Themes\Personalize
    const KEY: &[u16] = &[
        b'S' as u16, b'o' as u16, b'f' as u16, b't' as u16, b'w' as u16, b'a' as u16, b'r' as u16,
        b'e' as u16, b'\\' as u16, b'M' as u16, b'i' as u16, b'c' as u16, b'r' as u16, b'o' as u16,
        b's' as u16, b'o' as u16, b'f' as u16, b't' as u16, b'\\' as u16, b'W' as u16, b'i' as u16,
        b'n' as u16, b'd' as u16, b'o' as u16, b'w' as u16, b's' as u16, b'\\' as u16, b'C' as u16,
        b'u' as u16, b'r' as u16, b'r' as u16, b'e' as u16, b'n' as u16, b't' as u16, b'V' as u16,
        b'e' as u16, b'r' as u16, b's' as u16, b'i' as u16, b'o' as u16, b'n' as u16, b'\\' as u16,
        b'T' as u16, b'h' as u16, b'e' as u16, b'm' as u16, b'e' as u16, b's' as u16, b'\\' as u16,
        b'P' as u16, b'e' as u16, b'r' as u16, b's' as u16, b'o' as u16, b'n' as u16, b'a' as u16,
        b'l' as u16, b'i' as u16, b'z' as u16, b'e' as u16, 0,
    ];
    const VAL: &[u16] = &[
        b'A' as u16, b'p' as u16, b'p' as u16, b's' as u16, b'U' as u16, b's' as u16, b'e' as u16,
        b'L' as u16, b'i' as u16, b'g' as u16, b'h' as u16, b't' as u16, b'T' as u16, b'h' as u16,
        b'e' as u16, b'm' as u16, b'e' as u16, 0,
    ];

    unsafe {
        let mut hkey = 0;
        if RegOpenKeyExW(HKEY_CURRENT_USER, KEY.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut typ = 0u32;
        let mut data = 0u32;
        let mut data_bytes = 4u32;
        let rc = RegQueryValueExW(
            hkey,
            VAL.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            &mut data as *mut u32 as *mut u8,
            &mut data_bytes,
        );
        RegCloseKey(hkey);
        if rc != 0 || typ != REG_DWORD {
            return None;
        }
        // AppsUseLightTheme: 1 = 浅色, 0 = 深色
        Some(data == 0)
    }
}

pub fn navy() -> Color32 {
    c().navy
}
pub fn navy_mid() -> Color32 {
    c().navy_mid
}
pub fn bg() -> Color32 {
    c().bg
}
pub fn panel() -> Color32 {
    c().panel
}
pub fn code_bg() -> Color32 {
    c().code_bg
}
pub fn card() -> Color32 {
    c().card
}
pub fn border() -> Color32 {
    c().border
}
pub fn border_strong() -> Color32 {
    c().border_strong
}
pub fn text() -> Color32 {
    c().text
}
pub fn text_muted() -> Color32 {
    c().text_muted
}
pub fn accent() -> Color32 {
    c().accent
}
pub fn accent_hover() -> Color32 {
    c().accent_hover
}
pub fn accent_soft() -> Color32 {
    c().accent_soft
}
pub fn success() -> Color32 {
    c().success
}
pub fn success_soft() -> Color32 {
    c().success_soft
}
pub fn danger() -> Color32 {
    c().danger
}
pub fn danger_soft() -> Color32 {
    c().danger_soft
}
pub fn warn() -> Color32 {
    c().warn
}

/// 日历过期预警：浅红底 / 红字 / 红边。
pub fn warn_overdue_bg() -> Color32 {
    Color32::from_rgb(0xFE, 0xF2, 0xF2)
}
pub fn warn_overdue_fg() -> Color32 {
    Color32::from_rgb(0xDC, 0x26, 0x26)
}
pub fn warn_overdue_border() -> Color32 {
    Color32::from_rgb(0xFE, 0xCA, 0xCA)
}
/// 日历今天到期预警：浅橙底 / 橙字 / 橙边。
pub fn warn_due_today_bg() -> Color32 {
    Color32::from_rgb(0xFF, 0xF7, 0xED)
}
pub fn warn_due_today_fg() -> Color32 {
    Color32::from_rgb(0xEA, 0x58, 0x0C)
}
pub fn warn_due_today_border() -> Color32 {
    Color32::from_rgb(0xFE, 0xD7, 0xAA)
}
/// 即将到期（3 天内）：浅琥珀底 / 琥珀字 / 琥珀边。
pub fn warn_due_soon_bg() -> Color32 {
    Color32::from_rgb(0xFE, 0xF9, 0xC3)
}
pub fn warn_due_soon_fg() -> Color32 {
    Color32::from_rgb(0xCA, 0x8A, 0x04)
}
pub fn warn_due_soon_border() -> Color32 {
    Color32::from_rgb(0xFE, 0xF0, 0x8A)
}

/// 月格 chip：浅底 + 分类色字。
pub fn chip_soft_bg(cat: MemoCategory) -> Color32 {
    let c = category_icon_color(cat.canonical());
    Color32::from_rgb(
        ((c.r() as u16 * 1 + 255 * 4) / 5) as u8,
        ((c.g() as u16 * 1 + 255 * 4) / 5) as u8,
        ((c.b() as u16 * 1 + 255 * 4) / 5) as u8,
    )
}
pub fn chip_soft_fg(cat: MemoCategory) -> Color32 {
    category_icon_color(cat.canonical())
}

pub fn priority_pill_bg(p: mijian_core::MemoPriority) -> Color32 {
    match p {
        mijian_core::MemoPriority::High => warn_overdue_bg(),
        mijian_core::MemoPriority::Low => panel(),
        mijian_core::MemoPriority::Normal => accent_soft(),
    }
}
pub fn priority_pill_fg(p: mijian_core::MemoPriority) -> Color32 {
    match p {
        mijian_core::MemoPriority::High => warn_overdue_fg(),
        mijian_core::MemoPriority::Low => text_muted(),
        mijian_core::MemoPriority::Normal => shell_accent(),
    }
}

/// 标签柔和色轮（按 hash 取）。
pub fn tag_soft_pair(seed: u64) -> (Color32, Color32) {
    const PAIRS: [(Color32, Color32); 5] = [
        (
            Color32::from_rgb(0xDB, 0xEA, 0xFE),
            Color32::from_rgb(0x1D, 0x4E, 0xD8),
        ),
        (
            Color32::from_rgb(0xD1, 0xFA, 0xE5),
            Color32::from_rgb(0x04, 0x78, 0x57),
        ),
        (
            Color32::from_rgb(0xFF, 0xED, 0xD5),
            Color32::from_rgb(0xC2, 0x41, 0x0C),
        ),
        (
            Color32::from_rgb(0xF3, 0xE8, 0xFF),
            Color32::from_rgb(0x7E, 0x22, 0xCE),
        ),
        (
            Color32::from_rgb(0xFC, 0xE7, 0xF3),
            Color32::from_rgb(0xBE, 0x18, 0x5D),
        ),
    ];
    PAIRS[(seed as usize) % PAIRS.len()]
}
pub fn mac_bg() -> Color32 {
    c().mac_bg
}
pub fn mac_bg_top() -> Color32 {
    c().mac_bg_top
}
pub fn mac_card() -> Color32 {
    c().mac_card
}
pub fn mac_separator() -> Color32 {
    c().mac_separator
}
pub fn mac_fill() -> Color32 {
    c().mac_fill
}
pub fn mac_fill_hover() -> Color32 {
    c().mac_fill_hover
}
pub fn mac_text() -> Color32 {
    c().mac_text
}
pub fn mac_text_secondary() -> Color32 {
    c().mac_text_secondary
}
pub fn mac_text_tertiary() -> Color32 {
    c().mac_text_tertiary
}
pub fn mac_blue() -> Color32 {
    c().mac_blue
}
pub fn mac_blue_pressed() -> Color32 {
    c().mac_blue_pressed
}
pub fn mac_red() -> Color32 {
    c().mac_red
}
pub fn chrome_fg() -> Color32 {
    c().chrome_fg
}
pub fn chrome_stroke() -> Color32 {
    c().chrome_stroke
}
pub fn remind_bg() -> Color32 {
    c().remind_bg
}
pub fn remind_fg() -> Color32 {
    c().remind_fg
}
pub fn shell_accent() -> Color32 {
    c().shell_accent
}

fn dark_icons() -> bool {
    let [r, g, b, _] = c().bg.to_array();
    (r as u16) + (g as u16) + (b as u16) < 380
}

/// 分类图标语义色（三类桶；待办不用成功绿，以免像「已完成」）。
pub fn category_icon_color(cat: MemoCategory) -> Color32 {
    let dark = dark_icons();
    match cat.bucket() {
        MemoCategory::Credentials => {
            if dark {
                Color32::from_rgb(0x7E, 0xB6, 0xD9)
            } else {
                Color32::from_rgb(0x3D, 0x7A, 0xA8)
            }
        }
        MemoCategory::GenderPrivate => shell_women_pill_fg(),
        _ => shell_accent(),
    }
}

/// 左侧菜单图标语义色。
pub fn nav_icon_color(item: NavItem) -> Color32 {
    match item {
        NavItem::Today => {
            if dark_icons() {
                Color32::from_rgb(0x7A, 0xB8, 0x9A)
            } else {
                Color32::from_rgb(0x2F, 0x5D, 0x4A)
            }
        }
        NavItem::Calendar => {
            if dark_icons() {
                Color32::from_rgb(0x8E, 0xA4, 0xC8)
            } else {
                Color32::from_rgb(0x3D, 0x5A, 0x80)
            }
        }
        NavItem::Nodes => {
            if dark_icons() {
                Color32::from_rgb(0x9A, 0xB0, 0xC4)
            } else {
                Color32::from_rgb(0x4A, 0x6B, 0x5C)
            }
        }
        NavItem::Settings | NavItem::Trash => text_muted(),
        other => other
            .category()
            .map(category_icon_color)
            .unwrap_or_else(text),
    }
}

pub fn calendar_past_bg() -> Color32 {
    if dark_icons() {
        Color32::from_rgb(0x24, 0x24, 0x28)
    } else if blush_icons() {
        Color32::from_rgb(0xF3, 0xEA, 0xEF)
    } else {
        Color32::from_rgb(0xE6, 0xE8, 0xED)
    }
}

pub fn calendar_past_fg() -> Color32 {
    if dark_icons() {
        Color32::from_rgb(0x7A, 0x7A, 0x82)
    } else if blush_icons() {
        Color32::from_rgb(0xB8, 0x8F, 0xA3)
    } else {
        Color32::from_rgb(0x8B, 0x92, 0x9E)
    }
}

pub fn calendar_today_bg() -> Color32 {
    shell_nav_selected()
}

pub fn calendar_today_fg() -> Color32 {
    if dark_icons() {
        Color32::from_rgb(0x93, 0xC5, 0xFD)
    } else if blush_icons() {
        Color32::from_rgb(0xBE, 0x18, 0x5D)
    } else {
        Color32::from_rgb(0x1D, 0x4E, 0xD8)
    }
}

fn today_flash_id() -> egui::Id {
    egui::Id::new("mijian_today_cell_flash")
}

/// 点击「今天」后开始闪当前日格子，提示哪天是今天。
pub fn trigger_today_flash(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(today_flash_id(), now));
    ctx.request_repaint();
}

/// 闪烁强度 0..=1；约 1.5 秒、亮灭 3 次后归零。
pub fn today_flash_pulse(ctx: &egui::Context) -> f32 {
    let Some(start) = ctx.data(|d| d.get_temp::<f64>(today_flash_id())) else {
        return 0.0;
    };
    let elapsed = ctx.input(|i| i.time) - start;
    const DUR: f64 = 1.5;
    if !(0.0..=DUR).contains(&elapsed) {
        return 0.0;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(16));
    let u = (elapsed / DUR) as f32;
    (u * 3.0 * std::f32::consts::PI).sin().abs()
}

/// 今日格背景：闪烁时在原底上叠一层强调色。
pub fn today_flash_fill(base: Color32, pulse: f32) -> Color32 {
    if pulse <= 0.01 {
        return base;
    }
    let hi = shell_accent();
    let t = (0.35 + pulse * 0.55).clamp(0.0, 1.0);
    Color32::from_rgb(
        lerp_u8(base.r(), hi.r(), t),
        lerp_u8(base.g(), hi.g(), t),
        lerp_u8(base.b(), hi.b(), t),
    )
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

pub fn calendar_future_bg() -> Color32 {
    if dark_icons() {
        Color32::from_rgb(0x3A, 0x3E, 0x3C)
    } else if blush_icons() {
        Color32::from_rgb(0xFF, 0xFC, 0xFD)
    } else {
        Color32::from_rgb(0xF3, 0xFA, 0xF6)
    }
}

pub fn calendar_future_fg() -> Color32 {
    if dark_icons() {
        Color32::from_rgb(0xD1, 0xFA, 0xE5)
    } else if blush_icons() {
        Color32::from_rgb(0x0F, 0x76, 0x6E)
    } else {
        Color32::from_rgb(0x0F, 0x76, 0x6E)
    }
}

fn blush_icons() -> bool {
    let a = c().accent;
    a.r() > a.b().saturating_add(30)
}

/// 图标与标签分色排版。
pub fn icon_label_job(
    icon: &str,
    label: &str,
    icon_color: Color32,
    label_color: Color32,
    icon_size: f32,
    label_size: f32,
) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let icon_font = egui::FontId::proportional(icon_size);
    let label_font = egui::FontId::proportional(label_size);
    let row_h = icon_size.max(label_size);
    let mut job = LayoutJob::default();
    job.first_row_min_height = row_h;
    let icon_fmt = TextFormat {
        font_id: icon_font,
        color: icon_color,
        valign: egui::Align::Center,
        line_height: Some(row_h),
        ..Default::default()
    };
    let label_fmt = TextFormat {
        font_id: label_font,
        color: label_color,
        valign: egui::Align::Center,
        line_height: Some(row_h),
        ..Default::default()
    };
    job.append(icon, 0.0, icon_fmt);
    job.append("  ", 0.0, label_fmt.clone());
    job.append(label, 0.0, label_fmt);
    job
}

pub fn layout_galley(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, color))
}

/// 按字形墨水包围盒对齐，避免 emoji 与汉字视觉中心错位。
pub fn galley_pos_center(center: egui::Pos2, g: &egui::Galley) -> egui::Pos2 {
    let m = g.mesh_bounds;
    if m.width() > 0.5 && m.height() > 0.5 {
        egui::pos2(center.x - m.center().x, center.y - m.center().y)
    } else {
        egui::pos2(center.x - g.size().x * 0.5, center.y - g.size().y * 0.5)
    }
}

pub fn galley_pos_left_center(left_center: egui::Pos2, g: &egui::Galley) -> egui::Pos2 {
    let m = g.mesh_bounds;
    if m.height() > 0.5 {
        egui::pos2(left_center.x - m.left(), left_center.y - m.center().y)
    } else {
        egui::pos2(left_center.x, left_center.y - g.size().y * 0.5)
    }
}

/// 列表/回收站标题：图标与文字按墨水中心线对齐。
pub fn icon_label_heading(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    icon_color: Color32,
    label_color: Color32,
    icon_size: f32,
    label_size: f32,
) {
    let icon_g = layout_galley(
        ui,
        icon,
        egui::FontId::proportional(icon_size),
        icon_color,
    );
    let label_g = layout_galley(
        ui,
        label,
        egui::FontId::proportional(label_size),
        label_color,
    );
    let icon_slot = (icon_size * 1.35).max(icon_g.mesh_bounds.width());
    let h = icon_size.max(label_size) * 1.2;
    let w = icon_slot + 8.0 + label_g.size().x + 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
    let cy = rect.center().y;
    ui.painter().galley(
        galley_pos_center(egui::pos2(rect.left() + icon_slot * 0.5, cy), &icon_g),
        icon_g,
        icon_color,
    );
    ui.painter().galley(
        galley_pos_left_center(egui::pos2(rect.left() + icon_slot + 8.0, cy), &label_g),
        label_g,
        label_color,
    );
}
pub fn shell_accent_soft() -> Color32 {
    c().shell_accent_soft
}
pub fn shell_nav_selected() -> Color32 {
    c().shell_nav_selected
}
pub fn shell_chip_green() -> Color32 {
    c().shell_chip_green
}
pub fn shell_chip_green_fg() -> Color32 {
    c().shell_chip_green_fg
}
pub fn shell_chip_gray() -> Color32 {
    c().shell_chip_gray
}
pub fn shell_chip_gray_fg() -> Color32 {
    c().shell_chip_gray_fg
}
pub fn shell_warn_bg() -> Color32 {
    c().shell_warn_bg
}
pub fn shell_warn_fg() -> Color32 {
    c().shell_warn_fg
}
pub fn shell_tag_bg() -> Color32 {
    c().shell_tag_bg
}
pub fn shell_tag_fg() -> Color32 {
    c().shell_tag_fg
}
pub fn shell_women_pill() -> Color32 {
    c().shell_women_pill
}
pub fn shell_women_pill_fg() -> Color32 {
    c().shell_women_pill_fg
}
pub fn shell_men_pill() -> Color32 {
    c().shell_men_pill
}
pub fn shell_men_pill_fg() -> Color32 {
    c().shell_men_pill_fg
}
pub fn period_pink_bg() -> Color32 {
    c().period_pink_bg
}
pub fn period_day() -> Color32 {
    c().period_day
}
pub fn period_fertile() -> Color32 {
    c().period_fertile
}

/// 头像底色：按索引循环。
pub fn avatar_color(index: usize) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(0x3B, 0x82, 0xF6),
        Color32::from_rgb(0x0E, 0xA5, 0xE9),
        Color32::from_rgb(0x10, 0xB9, 0x81),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0xEF, 0x44, 0x44),
        Color32::from_rgb(0xEC, 0x48, 0x99),
        Color32::from_rgb(0x8B, 0x5C, 0xF6),
        Color32::from_rgb(0x14, 0xB8, 0xA6),
    ];
    COLORS[index % COLORS.len()]
}

pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    let p = palette_for(mode);
    set_current(p);

    let mut visuals = match mode {
        ThemeMode::Light | ThemeMode::Blush => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };
    visuals.dark_mode = matches!(mode, ThemeMode::Dark);
    visuals.window_fill = p.bg;
    visuals.panel_fill = p.bg;
    visuals.extreme_bg_color = p.bg;
    visuals.faint_bg_color = p.panel;
    visuals.code_bg_color = p.code_bg;
    // 勿设 override_text_color：否则 TextEdit hint 会在 layout 时被烘焙成正文字色，
    // painter 的 weak_text_color 无法生效。正文色走 widgets.*.fg_stroke。
    visuals.override_text_color = None;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.danger;
    visuals.window_rounding = Rounding::same(ROUND_CARD);
    // 右键菜单：圆角卡片（对齐 context-menu-focus）
    visuals.menu_rounding = Rounding::same(12.0);
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.panel;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.rounding = Rounding::same(ROUND_CTRL);
    visuals.widgets.inactive.bg_fill = p.card;
    visuals.widgets.inactive.weak_bg_fill = p.panel;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_strong);
    visuals.widgets.inactive.rounding = Rounding::same(ROUND_CTRL);
    visuals.widgets.hovered.bg_fill = p.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = p.panel;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.hovered.rounding = Rounding::same(ROUND_CTRL);
    visuals.widgets.active.bg_fill = p.widget_active;
    visuals.widgets.active.weak_bg_fill = p.panel;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
    visuals.widgets.active.rounding = Rounding::same(ROUND_CTRL);
    visuals.widgets.open.bg_fill = p.accent_soft;
    visuals.widgets.open.weak_bg_fill = p.panel;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.open.rounding = Rounding::same(ROUND_CTRL);
    // 文字拖选（patched egui：底在字形后）/ ComboBox / 菜单：浅蓝底 + 正文字色
    visuals.selection.bg_fill = SELECTION_BG;
    visuals.selection.stroke = Stroke::new(1.0, p.text);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.window_margin = Margin::same(16.0);
    style.spacing.indent = 18.0;
    style.interaction.tooltip_delay = 0.35;
    polish_text_styles(&mut style);
    ctx.set_style(style);
}

/// 若模式变化则应用并返回新模式。
pub fn sync(ctx: &egui::Context, pref: ThemePreference, last: &mut Option<ThemeMode>) {
    let mode = resolve(pref, system_prefers_dark());
    if last.map(|m| m != mode).unwrap_or(true) {
        apply(ctx, mode);
        *last = Some(mode);
    }
}

fn polish_text_styles(style: &mut Style) {
    use egui::FontFamily;
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(22.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.5, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
}

pub fn card_frame() -> Frame {
    Frame::none()
        .fill(card())
        .stroke(Stroke::new(1.0, border()))
        .rounding(Rounding::same(ROUND_CARD))
        .inner_margin(Margin::same(16.0))
}

/// 中央内容区：白底、极淡边或无边，贴近「白纸」。
pub fn content_frame() -> Frame {
    Frame::none()
        .fill(card())
        .inner_margin(Margin::same(16.0))
}

/// 启动门：大圆角白卡片（类似 macOS sheet）。
pub fn mac_sheet_frame() -> Frame {
    Frame::none()
        .fill(mac_card())
        .stroke(Stroke::new(0.5, mac_separator()))
        .rounding(Rounding::same(MAC_ROUND_SHEET))
        .inner_margin(Margin::symmetric(28.0, 26.0))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 8.0),
            blur: 24.0,
            spread: 0.0,
            color: Color32::from_black_alpha(32),
        })
}

pub fn panel_frame() -> Frame {
    Frame::none()
        .fill(panel())
        .inner_margin(Margin::same(12.0))
}

/// 左侧栏：浅灰 + 右侧细分割线。
pub fn left_panel_frame() -> Frame {
    Frame::none()
        .fill(panel())
        .stroke(Stroke::new(1.0, border()))
        .inner_margin(Margin::same(12.0))
}

/// 右侧栏：浅灰 + 左侧细分割线（用 stroke 整框，视觉足够）。
pub fn right_panel_frame() -> Frame {
    Frame::none()
        .fill(panel())
        .stroke(Stroke::new(1.0, border()))
        .inner_margin(Margin::same(12.0))
}

pub fn top_bar_frame() -> Frame {
    Frame::none()
        .fill(navy())
        .stroke(Stroke::new(1.0, border()))
        .inner_margin(Margin::symmetric(16.0, 10.0))
}

pub fn bottom_bar_frame() -> Frame {
    Frame::none()
        .fill(bg())
        .inner_margin(Margin::symmetric(18.0, 6.0))
}

/// 效果稿浮层卡片：侧栏 / 主区白壳。
pub fn shell_card_frame() -> Frame {
    Frame::none()
        .fill(card())
        .stroke(Stroke::new(1.0, border()))
        .rounding(Rounding::same(ROUND_SHELL))
        .inner_margin(Margin::ZERO)
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 8.0),
            blur: 28.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(28, 36, 32, 18),
        })
}

/// 侧栏表面（略暖于纯白）。
pub fn shell_rail_frame() -> Frame {
    Frame::none()
        .fill(panel())
        .stroke(Stroke::new(1.0, border()))
        .rounding(Rounding::same(ROUND_SHELL))
        .inner_margin(Margin::symmetric(12.0, 16.0))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 8.0),
            blur: 28.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(28, 36, 32, 18),
        })
}

pub fn list_row_fill(selected: bool, hovered: bool) -> Color32 {
    if selected {
        accent_soft()
    } else if hovered {
        c().list_hover
    } else {
        panel()
    }
}

/// 顶栏文字菜单项（无填充，疏朗）。
pub fn menu_text_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(14.0).color(chrome_fg()))
            .frame(false)
            .min_size(Vec2::new(0.0, 26.0)),
    )
}

/// 右键菜单内容区：最小宽度与行距。
pub fn style_context_menu(ui: &mut egui::Ui) {
    ui.set_min_width(176.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
    ui.spacing_mut().button_padding = Vec2::new(10.0, 7.0);
}

/// 右键菜单分组分隔线。
pub fn menu_sep(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    let full = ui.max_rect();
    let y = ui.cursor().top();
    ui.painter().hline(
        (full.left() + 6.0)..=(full.right() - 6.0),
        y,
        Stroke::new(1.0, border()),
    );
    ui.add_space(5.0);
}

/// 右键菜单分区标题（如「经期」「体检」）。
pub fn menu_section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(title)
            .size(11.0)
            .strong()
            .color(text_muted()),
    );
    ui.add_space(2.0);
}

/// 右键普通菜单项（可选左侧标记块）。
pub fn menu_item(ui: &mut egui::Ui, label: &str) -> egui::Response {
    menu_item_ex(ui, None, label, false)
}

/// 右键菜单项（带左侧短标记，如「开」「编」）。
pub fn menu_item_mark(ui: &mut egui::Ui, mark: &str, label: &str) -> egui::Response {
    menu_item_ex(ui, Some(mark), label, false)
}

/// 右键危险菜单项（移入回收站等，默认「删」标记）。
pub fn menu_item_danger(ui: &mut egui::Ui, label: &str) -> egui::Response {
    menu_item_ex(ui, Some("删"), label, true)
}

/// 右键危险菜单项（自定义标记）。
pub fn menu_item_danger_mark(ui: &mut egui::Ui, mark: &str, label: &str) -> egui::Response {
    menu_item_ex(ui, Some(mark), label, true)
}

fn menu_item_ex(
    ui: &mut egui::Ui,
    mark: Option<&str>,
    label: &str,
    is_danger: bool,
) -> egui::Response {
    let a = ui.available_width();
    let w = if a.is_finite() && a > 0.0 { a } else { 1.0 };
    let h = 32.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        if is_danger {
            danger_soft()
        } else {
            shell_accent_soft()
        }
    } else {
        Color32::TRANSPARENT
    };
    if fill.a() > 0 {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), fill);
    }
    let fg = if is_danger {
        danger()
    } else if resp.hovered() {
        shell_accent()
    } else {
        text()
    };
    let mut x = rect.left() + 8.0;
    if let Some(m) = mark {
        let badge = egui::Rect::from_center_size(
            egui::pos2(x + 9.0, rect.center().y),
            Vec2::splat(18.0),
        );
        let bbg = if is_danger {
            danger_soft()
        } else if resp.hovered() {
            Color32::from_rgb(0xDB, 0xEA, 0xFE)
        } else {
            shell_accent_soft()
        };
        let bfg = if is_danger { danger() } else { shell_accent() };
        ui.painter()
            .rect_filled(badge, Rounding::same(5.0), bbg);
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            m,
            FontId::proportional(10.5),
            bfg,
        );
        x += 24.0;
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        fg,
    );
    resp
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(accent()),
    )
}

/// 备忘页顶栏主按钮（圆角实心）。
pub fn page_primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .color(Color32::WHITE)
                .strong()
                .size(13.5),
        )
        .fill(shell_accent())
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// 备忘页顶栏次要描边按钮。
pub fn page_outline_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(13.5).color(text()))
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// 备忘页顶栏危险描边按钮（删除）。
pub fn page_danger_outline_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(13.5).color(danger()))
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// macOS 风格主按钮（系统蓝、大圆角）；宽度不超过当前列可用宽度。
pub fn mac_primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let text = egui::RichText::new(label)
        .color(Color32::WHITE)
        .strong()
        .size(15.0);
    let w = ui.available_width().clamp(120.0, 400.0);
    ui.add_enabled(
        enabled,
        egui::Button::new(text)
            .fill(mac_blue())
            .rounding(Rounding::same(MAC_ROUND_PILL))
            .min_size(Vec2::new(w, 36.0)),
    )
}

/// macOS 次要按钮（浅灰底）。
pub fn mac_secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(mac_text()).size(14.0))
            .fill(mac_fill())
            .rounding(Rounding::same(MAC_ROUND_CTRL))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

/// 两段式选择（类似 NSSegmentedControl）。
pub fn mac_segmented(ui: &mut egui::Ui, left: &str, right: &str, right_selected: &mut bool) {
    let full = ui.available_width().min(360.0);
    let h = 32.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(full, h), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(MAC_ROUND_CTRL),
        mac_fill(),
        Stroke::NONE,
    );
    let mid = rect.center().x;
    let left_rect = egui::Rect::from_min_max(rect.min, egui::pos2(mid, rect.max.y));
    let right_rect = egui::Rect::from_min_max(egui::pos2(mid, rect.min.y), rect.max);

    let paint_seg = |r: egui::Rect, selected: bool, label: &str| {
        if selected {
            painter.rect(
                r.shrink(2.0),
                Rounding::same(MAC_ROUND_CTRL - 1.0),
                mac_card(),
                Stroke::new(0.5, mac_separator()),
            );
        }
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.0),
            if selected {
                mac_text()
            } else {
                mac_text_secondary()
            },
        );
    };
    paint_seg(left_rect, !*right_selected, left);
    paint_seg(right_rect, *right_selected, right);

    let id = ui.id().with("mac_seg");
    let resp = ui.interact(rect, id, egui::Sense::click());
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            *right_selected = pos.x >= mid;
        }
    }
}

/// 步骤圆点指示（1-based current）。
pub fn mac_step_dots(ui: &mut egui::Ui, total: usize, current: usize) {
    ui.horizontal(|ui| {
        let w = (total as f32) * 14.0;
        ui.add_space(((ui.available_width() - w) * 0.5).max(0.0));
        for i in 1..=total {
            let active = i == current;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
            ui.painter().circle_filled(
                rect.center(),
                if active { 4.0 } else { 3.0 },
                if active { mac_blue() } else { mac_separator() },
            );
            ui.add_space(6.0);
        }
    });
}

pub fn success_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(success()),
    )
}

pub fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(danger()),
    )
}

/// 虚线矩形描边（备注内容卡等）。
pub fn paint_dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: Stroke) {
    let dash = 5.0_f32;
    let gap = 4.0_f32;
    let paint_h = |y: f32, x0: f32, x1: f32| {
        let mut x = x0;
        while x < x1 {
            let x2 = (x + dash).min(x1);
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(x2, y)],
                stroke,
            );
            x = x2 + gap;
        }
    };
    let paint_v = |x: f32, y0: f32, y1: f32| {
        let mut y = y0;
        while y < y1 {
            let y2 = (y + dash).min(y1);
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(x, y2)],
                stroke,
            );
            y = y2 + gap;
        }
    };
    paint_h(rect.top(), rect.left(), rect.right());
    paint_h(rect.bottom(), rect.left(), rect.right());
    paint_v(rect.left(), rect.top(), rect.bottom());
    paint_v(rect.right(), rect.top(), rect.bottom());
}

pub fn ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(label).color(text())))
}

/// HTML 风格密码框：文字与灰色提示均垂直居中、水平靠左。
pub fn password_field(
    ui: &mut egui::Ui,
    password: &mut String,
    hint: &str,
    width: f32,
    height: f32,
) -> egui::Response {
    use egui::{Align, TextEdit};

    let size = Vec2::new(width, height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let pad_x = 12.0_f32;

    let response = ui.put(
        rect,
        TextEdit::singleline(password)
            .password(true)
            .frame(true)
            .vertical_align(Align::Center)
            .horizontal_align(Align::LEFT)
            .margin(Margin::symmetric(pad_x, 0.0))
            .min_size(size)
            .desired_width(width),
    );

    if password.is_empty() && !hint.is_empty() {
        let font = FontId::proportional(14.5);
        let muted = text_muted();
        let galley = ui.fonts(|f| f.layout_no_wrap(hint.to_owned(), font, muted));
        let text_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + pad_x, rect.top()),
            Vec2::new((rect.width() - pad_x * 2.0).max(1.0), rect.height()),
        );
        let pos = Align2::LEFT_CENTER
            .align_size_within_rect(galley.size(), text_rect)
            .min;
        ui.painter().galley(pos, galley, muted);
    }

    response
}

pub const APP_NAME: &str = "密笺";
pub const APP_NAME_EN: &str = "Mijian";
pub const APP_COPYRIGHT: &str = "Copyright (C) 2026 Mijian. All rights reserved.";
/// 与根 `Cargo.toml` `[workspace.package] version` 同源（本 crate `version.workspace = true`）。
pub const APP_FILE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_DESCRIPTION: &str = "本地加密 · 局域网同步 · 绿色单文件密笺";

pub fn muted_label(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).color(text_muted())
}

/// 输入框占位提示：淡色，随当前主题 `text_muted` 变化。
pub fn hint(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).color(text_muted())
}

pub fn brand_title(size: f32) -> egui::RichText {
    egui::RichText::new(APP_NAME)
        .strong()
        .size(size)
        .color(text())
}

pub fn brand_title_on_navy(size: f32) -> egui::RichText {
    egui::RichText::new(APP_NAME)
        .strong()
        .size(size)
        .color(chrome_fg())
}

/// 贴屏约束的模态窗：居中、可缩放、不超过屏幕。
pub fn modal_window<'a>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
) -> egui::Window<'a> {
    let screen = ctx.screen_rect();
    let max = Vec2::new(
        (screen.width() - 24.0).max(320.0),
        (screen.height() - 24.0).max(240.0),
    );
    // 默认尺寸适中，避免仅改 width 时仍继承「接近全屏高」导致内容反向撑窗
    let default_h = 420.0_f32.min(max.y);
    let default_w = 520.0_f32.min(max.x);
    egui::Window::new(title)
        .collapsible(false)
        .resizable(true)
        .constrain(true)
        .constrain_to(screen)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(screen.center())
        .default_size([default_w, default_h])
        .min_size([320.0, 200.0])
        .max_size(max)
}

/// 固定尺寸表单弹窗：禁止内容反向撑开（每帧缓慢延伸）。
pub fn modal_fixed<'a>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
) -> egui::Window<'a> {
    let screen = ctx.screen_rect();
    let w = size[0].min((screen.width() - 24.0).max(280.0));
    let h = size[1].min((screen.height() - 24.0).max(180.0));
    modal_window(ctx, title)
        .fixed_size([w, h])
        .resizable(false)
}

/// 短确认框：不可缩放、居中贴屏。
pub fn modal_confirm<'a>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
) -> egui::Window<'a> {
    modal_fixed(ctx, title, [420.0, 180.0])
}

/// 一次模态会话：遮罩 + 窗口 Id。用法：
/// ```ignore
/// let modal = theme::begin_modal(ctx, "settings");
/// let mut open = true;
/// theme::modal_fixed(...).id(modal.window_id).open(&mut open).show(...);
/// if modal.end(ctx, open) { /* 仅标题栏 X 关闭；点遮罩不关 */ }
/// ```
pub struct ModalSession {
    pub window_id: egui::Id,
}

/// 绘制遮罩并分配窗口 Id（请用于 `.id(modal.window_id)`）。
pub fn begin_modal(ctx: &egui::Context, key: &'static str) -> ModalSession {
    let window_id = egui::Id::new(key);
    modal_dimmer(ctx, egui::Id::new((key, "dimmer")));
    ModalSession { window_id }
}

impl ModalSession {
    /// 窗体绘完后调用：抬升窗口；仅当标题栏 X 关掉时返回 `true`。
    /// `still_open`：标题栏关闭按钮对应的 `open`；无关闭按钮时传 `true`。
    /// 点遮罩**不会**关闭（遮罩只拦截底层交互）。
    pub fn end(self, ctx: &egui::Context, still_open: bool) -> bool {
        raise_modal(ctx, self.window_id);
        !still_open
    }
}

/// 半透明遮罩：拦截底层点击，**不**用于关闭弹窗。须在对应 Window **之前**调用。
///
/// egui 0.27 的 Window 固定在 `Order::Middle`（无公开 `.order()`）。
/// 侧栏预览/表单抽屉也必须用 Middle；若抽屉用 Foreground，确认框会被永远盖住。
/// 点击遮罩会 `move_to_top`，须在 Window 后调用 [`raise_modal`]（或 [`ModalSession::end`]）。
pub fn modal_dimmer(ctx: &egui::Context, id: impl Into<egui::Id>) {
    let screen = ctx.screen_rect();
    egui::Area::new(id.into())
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            // 先占位再绘制，避免 painter 裁剪到 Area 初始空矩形导致遮罩不可见
            let response = ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                response.rect,
                0.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
        });
}

/// 将模态 Window 抬到同层最顶（须与 Window 的 `.id(...)` 一致）。
pub fn raise_modal(ctx: &egui::Context, id: egui::Id) {
    ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
}
