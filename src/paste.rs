//! 把备忘录文本粘贴回刚才的前台窗口。
//!
//! 思路：后台线程持续记录“不属于本进程的前台窗口”，粘贴时先把前台交还给
//! 那个窗口，再隐藏本窗口，最后模拟 Ctrl+V。

/// 一次「隐藏后粘贴」的最终结果；由后台线程经通道回传给 UI。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteOutcome {
    Pasted,
    /// 前台没有交还到目标窗口：目标可能已关闭，或因 UIPI 限制
    /// （目标是管理员权限窗口而本进程未提权）无法切换前台。
    TargetNotForeground,
    /// Ctrl/Alt/Shift 迟迟没有松开，放弃模拟按键。
    ModifiersNotReleased,
    /// 系统拒绝了模拟按键（SendInput 数量不符）。
    SendInputFailed,
}

#[cfg(target_os = "windows")]
mod platform;

#[cfg(target_os = "windows")]
pub use platform::*;

#[cfg(not(target_os = "windows"))]
mod stub {
    use async_channel::Sender;
    use gpui_kit::Window;

    use super::PasteOutcome;

    pub fn start_foreground_tracker() {}
    pub fn window_hwnd(_window: &Window) -> Option<isize> {
        None
    }
    pub fn set_main_window(_hwnd: isize) {}
    pub fn apply_main_window_taskbar_style() {}
    pub fn position_main_window(_width: f32, _height: f32) {}
    pub fn move_main_window_to_cursor_display() -> bool {
        false
    }
    pub fn show_preview_window(_hwnd: isize, _x: i32, _y: i32, _width: i32, _height: i32) {}
    pub fn hide_preview_window(_hwnd: isize) {}
    pub fn hide_window(_window: &Window) {}
    pub fn hide_main_window() {}
    pub fn show_main_window() {}
    pub fn is_main_window_visible() -> bool {
        false
    }
    pub fn is_main_window_foreground() -> bool {
        false
    }
    pub fn hide_then_paste(_window: &Window, _outcome: Sender<PasteOutcome>) -> bool {
        false
    }
}

#[cfg(not(target_os = "windows"))]
pub use stub::*;
