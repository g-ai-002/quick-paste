//! 运行日志：启动路径、配置与备忘录加载结果。
//!
//! 日志追加写入数据目录下的 `app.log`；时间使用 UTC，由 chrono 格式化。

use std::{
    fs::{self, File, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use chrono::DateTime;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
/// 持久化的文件句柄与已写入字节数；`None` 表示尚未打开（含轮转后待重开）。
static LOG_FILE: OnceLock<Mutex<Option<(File, u64)>>> = OnceLock::new();

/// 设置日志文件路径；只生效一次。
pub fn init(path: PathBuf) {
    let _ = LOG_PATH.set(path);
    let _ = LOG_FILE.set(Mutex::new(None));
}

pub fn path() -> Option<&'static Path> {
    LOG_PATH.get().map(|path| path.as_path())
}

/// 单个日志文件的大小上限；超过后滚动为 `<文件名>.old`，只保留一代备份。
pub(crate) const MAX_LOG_BYTES: u64 = 1024 * 1024;

/// 追加一条日志；日志未初始化或写入失败时静默忽略。
pub fn write(message: impl AsRef<str>) {
    let Some(path) = LOG_PATH.get() else {
        return;
    };
    let Some(log) = LOG_FILE.get() else {
        return;
    };
    let Ok(mut slot) = log.lock() else {
        return;
    };
    let line = format!(
        "[{}] {}\n",
        format_timestamp(unix_seconds()),
        message.as_ref()
    );

    if !open_if_needed(&mut slot, path) {
        return;
    }
    if let Some((_, written)) = slot.as_ref()
        && *written >= MAX_LOG_BYTES
    {
        // Windows 不允许对已打开文件改名，轮转前必须先落回 None 关闭句柄。
        rotate(path, MAX_LOG_BYTES);
        *slot = None;
        if !open_if_needed(&mut slot, path) {
            return;
        }
    }
    if let Some((file, written)) = slot.as_mut()
        && file.write_all(line.as_bytes()).is_ok()
    {
        *written += line.len() as u64;
    }
}

/// 当前时间的格式化 UTC 时间戳；供 app.log 之外的日志文件（如 crash.log）统一格式。
pub(crate) fn now_timestamp() -> String {
    format_timestamp(unix_seconds())
}

fn open_if_needed(slot: &mut Option<(File, u64)>, path: &Path) -> bool {
    if slot.is_some() {
        return true;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => {
            let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
            *slot = Some((file, len));
            true
        }
        Err(_) => false,
    }
}

/// 超过 `max_bytes` 时把日志滚动为 `<文件名>.old`（先删除旧备份）。
/// 调用方负责先关闭文件句柄；app.log 之外的日志（如 crash.log）也用它轮转。
pub(crate) fn rotate(path: &Path, max_bytes: u64) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.len() <= max_bytes {
        return;
    }
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".old");
    let backup = PathBuf::from(backup);
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(path, &backup);
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn format_timestamp(seconds: u64) -> String {
    DateTime::from_timestamp(seconds as i64, 0)
        .unwrap_or(DateTime::UNIX_EPOCH)
        .format("%Y-%m-%d %H:%M:%S UTC")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_utc_timestamps() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(format_timestamp(1_700_000_000), "2023-11-14 22:13:20 UTC");
        assert_eq!(
            format_timestamp(1_735_689_599),
            "2024-12-31 23:59:59 UTC"
        );
    }

    #[test]
    fn rotates_oversized_log_and_keeps_one_backup() {
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("test.log");
        fs::write(&path, "x".repeat(100)).expect("write");
        rotate(&path, 50);
        assert!(!path.exists());
        let backup = directory.path().join("test.log.old");
        assert_eq!(fs::read_to_string(&backup).expect("backup").len(), 100);

        // 再次轮转会覆盖旧备份，只保留一代。
        fs::write(&path, "y".repeat(80)).expect("write");
        rotate(&path, 50);
        assert_eq!(fs::read_to_string(&backup).expect("backup").len(), 80);

        // 未超限时不轮转。
        fs::write(&path, "small").expect("write");
        rotate(&path, 50);
        assert!(path.exists());
        assert_eq!(fs::read_to_string(&backup).expect("backup").len(), 80);
    }
}
