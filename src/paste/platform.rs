use std::{
    ffi::c_void,
    mem::size_of,
    sync::atomic::{AtomicIsize, Ordering},
    thread,
    time::Duration,
};

use super::PasteOutcome;

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HMODULE, HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
        MonitorFromWindow,
    },
    System::Threading::GetCurrentProcessId,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT, VK_V,
        },
        WindowsAndMessaging::{
            GetMessageW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
            GetWindowThreadProcessId, GWL_EXSTYLE, IsIconic, IsWindow, IsWindowVisible, MSG,
            SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, ShowWindowAsync,
            EVENT_SYSTEM_FOREGROUND, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, WINEVENT_OUTOFCONTEXT,
            WINEVENT_SKIPOWNPROCESS, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        },
    },
    // SetWinEventHook / HWINEVENTHOOK 属于 WinEvents API 组，在 Accessibility 模块。
    UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook},
};

static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);
static LAST_TARGET: AtomicIsize = AtomicIsize::new(0);

pub fn start_foreground_tracker() {
    // 用 EVENT_SYSTEM_FOREGROUND 事件替代 120ms 轮询：只有前台真正切换时
    // 才记录目标窗口，避免常驻线程反复查询。
    let _ = thread::Builder::new()
        .name("quick-paste-foreground".to_owned())
        .spawn(|| unsafe {
            // SAFETY: 回调 foreground_event_proc 是静态函数，随进程存活；
            // WINEVENT_OUTOFCONTEXT 要求在装钩子的线程上跑消息泵，否则收不到事件。
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                HMODULE(std::ptr::null_mut()),
                Some(foreground_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if hook.0.is_null() {
                return;
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {}
        });
}

unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND || id_object != 0 {
        // id_object == 0 即 OBJID_WINDOW，忽略菜单等对象的事件。
        return;
    }
    if hwnd.0.is_null() || is_current_process(hwnd) {
        return;
    }
    LAST_TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
}

pub fn window_hwnd(window: &Window) -> Option<isize> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(handle.hwnd.get())
}

pub fn set_main_window(hwnd: isize) {
    MAIN_WINDOW.store(hwnd, Ordering::Relaxed);
}

/// 主窗口不进任务栏：加 `WS_EX_TOOLWINDOW`、去 `WS_EX_APPWINDOW`。
///
/// 必须在窗口可见前调用（窗口以 `show: false` 创建后立即调用），否则 Shell
/// 会抢先登记任务栏按钮。
pub fn apply_main_window_taskbar_style() {
    let hwnd = MAIN_WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 {
        return;
    }
    let handle = HWND(hwnd as *mut c_void);
    // SAFETY: hwnd 是本进程记录的窗口句柄；只调整扩展样式，不影响其他窗口。
    unsafe {
        let style = GetWindowLongPtrW(handle, GWL_EXSTYLE);
        let style = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(handle, GWL_EXSTYLE, style);
    }
}

/// 按逻辑尺寸把主窗口定位到其所在显示器的工作区中央。
///
/// gpui 隐藏创建（`show: false`）的窗口在首次显示前拿到的原生尺寸不可靠
/// （可能落在系统默认大小，接近满屏），显示前必须用逻辑尺寸×窗口 DPI 显式设定。
pub fn position_main_window(width: f32, height: f32) {
    let hwnd = MAIN_WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 || !width.is_finite() || !height.is_finite() {
        return;
    }
    let handle = HWND(hwnd as *mut c_void);
    // SAFETY: hwnd 是本进程记录的窗口句柄；DPI、显示器信息与矩形都写入栈上变量。
    unsafe {
        let dpi = GetDpiForWindow(handle);
        let scale = (dpi.max(96) as f32) / 96.0;
        let width = (width * scale).round() as i32;
        let height = (height * scale).round() as i32;
        if width <= 0 || height <= 0 {
            return;
        }

        let monitor = MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            let _ = SetWindowPos(
                handle,
                None,
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
            return;
        }

        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let work = info.rcWork;
        let x = work.left + (work.right - work.left - width).max(0) / 2;
        let y = work.top + (work.bottom - work.top - height).max(0) / 2;
        let _ = SetWindowPos(
            handle,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

/// 把主窗口移动到鼠标指针所在显示器的工作区中央。
pub fn move_main_window_to_cursor_display() -> bool {
    let hwnd = MAIN_WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 {
        return false;
    }

    let handle = HWND(hwnd as *mut c_void);
    // SAFETY: hwnd 是本进程记录的窗口句柄；坐标与矩形都写入栈上变量。
    unsafe {
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() {
            return false;
        }
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return false;
        }

        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }

        let mut rect = RECT::default();
        if GetWindowRect(handle, &mut rect).is_err() {
            return false;
        }
        let width = rect.right.saturating_sub(rect.left);
        let height = rect.bottom.saturating_sub(rect.top);
        if width <= 0 || height <= 0 {
            return false;
        }
        let work = info.rcWork;
        let x = work.left + (work.right - work.left - width).max(0) / 2;
        let y = work.top + (work.bottom - work.top - height).max(0) / 2;

        SetWindowPos(
            handle,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}

pub fn show_preview_window(hwnd: isize, x: i32, y: i32, width: i32, height: i32) {
    if hwnd == 0 {
        return;
    }
    let handle = HWND(hwnd as *mut c_void);
    // SAFETY: hwnd 是本进程创建的预览窗口；只移动尺寸并以不激活方式显示。
    unsafe {
        let _ = SetWindowPos(
            handle,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        let _ = ShowWindowAsync(handle, SW_SHOWNOACTIVATE);
    }
}

/// 立即隐藏窗口。
///
/// 这里必须用同步的 `ShowWindow`：`ShowWindowAsync` 只投递消息，事件循环
/// 可能还会再渲染一帧，观感上就像窗口淡出或变慢。
fn hide_window_now(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    // SAFETY: hwnd 是本进程 UI 线程创建的窗口句柄，同步隐藏不会跨线程阻塞。
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut c_void), SW_HIDE);
    }
}

pub fn hide_preview_window(hwnd: isize) {
    hide_window_now(hwnd);
}

pub fn hide_window(window: &Window) {
    let Some(hwnd) = window_hwnd(window) else {
        return;
    };
    hide_window_now(hwnd);
    crate::memory_trim::schedule_hidden_trim();
}

pub fn hide_main_window() {
    let hwnd = MAIN_WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 {
        return;
    }
    hide_window_now(hwnd);
    crate::memory_trim::schedule_hidden_trim();
}

pub fn show_main_window() {
    let hwnd = MAIN_WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 {
        return;
    }
    let handle = HWND(hwnd as *mut c_void);
    // SAFETY: hwnd 是本进程记录的窗口句柄。
    unsafe {
        let command = if IsIconic(handle).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindowAsync(handle, command);
        let _ = SetForegroundWindow(handle);
    }
    crate::memory_trim::cancel_hidden_trim();
}

pub fn is_main_window_foreground() -> bool {
    let main = MAIN_WINDOW.load(Ordering::Relaxed);
    if main == 0 {
        return false;
    }
    // SAFETY: GetForegroundWindow 只读取当前前台窗口句柄。
    let foreground = unsafe { GetForegroundWindow() };
    foreground.0 as isize == main
}

pub fn is_main_window_visible() -> bool {
    let main = MAIN_WINDOW.load(Ordering::Relaxed);
    if main == 0 {
        return false;
    }
    // SAFETY: hwnd 是本进程记录的窗口句柄，IsWindowVisible 只查询显示状态。
    unsafe { IsWindowVisible(HWND(main as *mut c_void)).as_bool() }
}

/// 隐藏本窗口并把 Ctrl+V 发到刚才的前台窗口。没有可用目标时返回 `false`；
/// 粘贴结果由后台线程通过 `outcome` 回传（无论成败都恰好发一次）。
pub fn hide_then_paste(window: &Window, outcome: async_channel::Sender<PasteOutcome>) -> bool {
    let Some(target) = valid_target() else {
        return false;
    };

    // 先把前台交还给目标窗口，再隐藏自己：本进程此刻仍持有前台权限，
    // 比隐藏之后再调用 SetForegroundWindow 更可靠。
    let handle = HWND(target as *mut c_void);
    // SAFETY: target 已通过 IsWindow 校验，SetForegroundWindow 只切换前台窗口。
    unsafe {
        let _ = SetForegroundWindow(handle);
    }
    hide_window(window);

    let spawned = thread::Builder::new()
        .name("quick-paste-paste".to_owned())
        .spawn(move || {
            // 热键可能还按着 Ctrl/Shift，等物理按键松开再模拟，避免再次触发本程序热键。
            if !wait_for_modifiers_released() {
                let _ = outcome.try_send(PasteOutcome::ModifiersNotReleased);
                return;
            }
            thread::sleep(Duration::from_millis(60));

            if !wait_until_foreground(target) {
                let _ = outcome.try_send(PasteOutcome::TargetNotForeground);
                return;
            }

            // SAFETY: 模拟的组合键只发给当前前台窗口。
            unsafe {
                match send_ctrl_v() {
                    Ok(()) => {
                        let _ = outcome.try_send(PasteOutcome::Pasted);
                    }
                    Err(()) => {
                        let _ = outcome.try_send(PasteOutcome::SendInputFailed);
                    }
                }
            }
        })
        .is_ok();

    if !spawned {
        show_main_window();
        return false;
    }
    true
}

fn valid_target() -> Option<isize> {
    let target = LAST_TARGET.load(Ordering::Relaxed);
    if target == 0 {
        return None;
    }
    // SAFETY: target 来自 GetForegroundWindow，IsWindow 只查询它是否仍然有效。
    let valid = unsafe { IsWindow(Some(HWND(target as *mut c_void))).as_bool() };
    valid.then_some(target)
}

fn is_current_process(hwnd: HWND) -> bool {
    let mut process_id = 0u32;
    // SAFETY: hwnd 来自 GetForegroundWindow，进程 ID 写入栈上变量。
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }
    // SAFETY: GetCurrentProcessId 无参数，仅返回本进程 ID。
    process_id == unsafe { GetCurrentProcessId() }
}

fn wait_for_modifiers_released() -> bool {
    for _ in 0..25 {
        // SAFETY: GetAsyncKeyState 只读取按键状态。
        let control = unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } < 0;
        let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
        let alt = unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
        if !control && !shift && !alt {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

fn wait_until_foreground(target: isize) -> bool {
    for _ in 0..10 {
        // SAFETY: GetForegroundWindow 只读取当前前台窗口句柄。
        let foreground = unsafe { GetForegroundWindow() };
        if foreground.0 as isize == target {
            return true;
        }
        thread::sleep(Duration::from_millis(30));
    }
    false
}

unsafe fn send_ctrl_v() -> Result<(), ()> {
    let down = [
        keyboard_input(VK_CONTROL, false),
        keyboard_input(VK_V, false),
    ];
    let up = [keyboard_input(VK_V, true), keyboard_input(VK_CONTROL, true)];
    let size = std::mem::size_of::<INPUT>() as i32;

    // SAFETY: down 与 up 都是完整的 INPUT 数组，size 与结构体大小一致。
    let sent_down = unsafe { SendInput(&down, size) };
    thread::sleep(Duration::from_millis(8));
    let sent_up = unsafe { SendInput(&up, size) };

    if sent_down == down.len() as u32 && sent_up == up.len() as u32 {
        Ok(())
    } else {
        Err(())
    }
}

fn keyboard_input(key: VIRTUAL_KEY, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: if key_up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}
