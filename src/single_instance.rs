//! 文件锁实现的单实例，以及再次启动时唤回已有实例的通知。

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

/// 提权重启时传给新实例：等旧实例退出并释放锁文件后再取得单实例。
pub const WAIT_FOR_INSTANCE_ARGUMENT: &str = "--wait-instance";

/// 等待旧实例退出的超时时间。
const WAIT_FOR_INSTANCE_TIMEOUT: Duration = Duration::from_secs(15);

/// 兜底唤回标记文件：命名事件不可用（旧版本实例在跑、事件被其他进程占用）
/// 时仍走文件轮询。
const ACTIVATE_FILE_NAME: &str = "activate";

/// 兜底轮询间隔；命名事件唤醒是即时的，只有回退到文件时才会等到下一轮。
const ACTIVATE_POLL_INTERVAL: Duration = Duration::from_millis(250);

pub struct SingleInstance {
    _lock: File,
    activation_path: PathBuf,
}

impl SingleInstance {
    /// 取得单实例锁；已有实例时发送唤回信号并返回 `Ok(None)`。
    ///
    /// `wait_for_instance` 用于提权重启：新实例等旧实例退出锁文件后再继续，
    /// 等待超时按普通重复启动处理。
    pub fn acquire(runtime_directory: &Path, wait_for_instance: bool) -> io::Result<Option<Self>> {
        fs::create_dir_all(runtime_directory)?;

        // 锁文件不能删除，否则两个进程可能分别锁住不同的文件。
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(runtime_directory.join("quick-paste.lock"))?;

        match lock.try_lock() {
            Ok(()) => Self::locked(runtime_directory, lock).map(Some),
            Err(TryLockError::WouldBlock) => {
                if wait_for_instance && wait_for_lock(&lock).is_ok() {
                    return Self::locked(runtime_directory, lock).map(Some);
                }
                notify_running_instance(runtime_directory)?;
                Ok(None)
            }
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// 已取得锁后构造实例；同时清掉上次实例可能残留的唤回标记，
    /// 避免本次启动的监视线程把旧标记当成本次唤回、启动即弹窗。
    fn locked(runtime_directory: &Path, lock: File) -> io::Result<Self> {
        let activation_path = runtime_directory.join(ACTIVATE_FILE_NAME);
        let _ = fs::remove_file(&activation_path);
        Ok(Self {
            _lock: lock,
            activation_path,
        })
    }

    /// 监听其他实例的唤回信号：命名事件即时唤醒，兜底轮询唤回标记文件。
    pub fn activation_receiver(&self) -> async_channel::Receiver<()> {
        let (sender, receiver) = async_channel::unbounded();
        let path = self.activation_path.clone();

        thread::Builder::new()
            .name("quick-paste-activation".to_owned())
            .spawn(move || activation_loop(path, sender))
            .ok();

        receiver
    }
}

fn activation_loop(path: PathBuf, sender: async_channel::Sender<()>) {
    #[cfg(target_os = "windows")]
    let activate_event = windows_impl::create_activate_event();

    loop {
        #[cfg(target_os = "windows")]
        let signaled =
            windows_impl::wait_activate_event(activate_event, ACTIVATE_POLL_INTERVAL);
        #[cfg(not(target_os = "windows"))]
        let signaled = {
            thread::sleep(ACTIVATE_POLL_INTERVAL);
            false
        };

        if signaled || path.exists() {
            let _ = fs::remove_file(&path);
            if sender.try_send(()).is_err() {
                return;
            }
        }
    }
}

/// 通知已有实例唤回窗口：优先命名事件（即时），失败再写兜底标记文件。
fn notify_running_instance(runtime_directory: &Path) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    if windows_impl::signal_activate_event().is_ok() {
        return Ok(());
    }
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(runtime_directory.join(ACTIVATE_FILE_NAME))
        .map(|_| ())
}

/// 反复尝试加锁，直到旧实例退出或超时。
fn wait_for_lock(lock: &File) -> Result<(), TryLockError> {
    let deadline = Instant::now() + WAIT_FOR_INSTANCE_TIMEOUT;
    loop {
        thread::sleep(Duration::from_millis(200));
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => continue,
            Err(error) => return Err(error),
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::time::Duration;

    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::{
            Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
            System::Threading::{
                CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
            },
        },
    };

    use super::ACTIVATE_EVENT_NAME;

    /// 唤回命名事件。不带 `Global\` 前缀，默认落在登录会话本地命名空间，
    /// 不同 Windows 用户之间互不干扰。
    const ACTIVATE_EVENT_NAME: &str = "Local\\QuickPaste.Activate";

    fn event_name() -> HSTRING {
        HSTRING::from(ACTIVATE_EVENT_NAME)
    }

    /// 创建（或打开已有的）自动重置命名事件；由监视线程持有，
    /// 句柄不关闭、随进程存活由系统回收。
    pub(super) fn create_activate_event() -> Option<HANDLE> {
        let name = event_name();
        // SAFETY: 名称字符串在调用期间有效；只创建事件对象，不涉及其他资源。
        unsafe { CreateEventW(None, false, false, PCWSTR::from_raw(name.as_ptr())).ok() }
    }

    /// 等待唤回事件；返回本次是否被信号唤醒（超时或无事件返回 false）。
    pub(super) fn wait_activate_event(event: Option<HANDLE>, timeout: Duration) -> bool {
        let Some(event) = event else {
            // 事件创建失败：完全回退到文件轮询节奏，不能空转。
            std::thread::sleep(timeout);
            return false;
        };
        let millis = timeout.as_millis().min(u32::MAX as u128) as u32;
        // SAFETY: event 是监视线程创建且未关闭的句柄，只在本线程等待。
        let wait = unsafe { WaitForSingleObject(event, millis) };
        wait == WAIT_OBJECT_0
    }

    /// 向已有实例的唤回事件发送一次信号。
    pub(super) fn signal_activate_event() -> Result<(), ()> {
        let name = event_name();
        // SAFETY: 名称字符串在调用期间有效；只向已有事件发信号。
        let event =
            unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR::from_raw(name.as_ptr())) }
                .map_err(|_| ())?;
        let result = unsafe { SetEvent(event) };
        // SAFETY: event 由本次 OpenEventW 取得，用完即关。
        unsafe {
            let _ = CloseHandle(event);
        }
        result.map_err(|_| ())
    }
}
