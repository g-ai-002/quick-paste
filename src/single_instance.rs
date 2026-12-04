//! 文件锁实现的单实例，以及再次启动时唤回已有窗口的通知。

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

pub struct SingleInstance {
    _lock: File,
    activation_path: PathBuf,
}

impl SingleInstance {
    /// 取得单实例锁；已有实例时写入唤回标记并返回 `Ok(None)`。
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
                OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(runtime_directory.join("activate"))?;
                Ok(None)
            }
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// 已取得锁后构造实例；同时清掉上次实例可能残留的唤回标记，
    /// 避免本次启动的监视线程把旧标记当成本次唤回、启动即弹窗。
    fn locked(runtime_directory: &Path, lock: File) -> io::Result<Self> {
        let activation_path = runtime_directory.join("activate");
        let _ = fs::remove_file(&activation_path);
        Ok(Self {
            _lock: lock,
            activation_path,
        })
    }

    /// 监听其他实例写入的唤回标记。
    pub fn activation_receiver(&self) -> async_channel::Receiver<()> {
        let (sender, receiver) = async_channel::unbounded();
        let path = self.activation_path.clone();

        thread::Builder::new()
            .name("quick-paste-activation".to_owned())
            .spawn(move || loop {
                if path.exists() {
                    let _ = fs::remove_file(&path);
                    if sender.try_send(()).is_err() {
                        return;
                    }
                }
                thread::sleep(Duration::from_millis(250));
            })
            .ok();

        receiver
    }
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
