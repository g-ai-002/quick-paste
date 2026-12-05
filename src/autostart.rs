//! Windows 当前用户登录自启：注册计划任务（管理员模式以最高权限令牌运行，
//! 登录后直接提权、不再弹 UAC），并清理旧版注册表 Run 键值。

/// 计划任务启动实例时携带的参数；用于识别「开机自启」这一启动来源
/// （app.rs 据此不弹主窗口）。
pub(crate) const AUTOSTART_ARGUMENT: &str = "--autostart";

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::AUTOSTART_ARGUMENT;
    use std::{env, io, path::Path};

    use windows::{
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, RPC_E_CHANGED_MODE},
            System::{
                Com::{
                    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
                    CoInitializeEx, CoUninitialize,
                },
                TaskScheduler::{
                    ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN,
                    TaskScheduler,
                },
                Variant::VARIANT,
            },
        },
        core::{BSTR, HRESULT},
    };
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "QuickPaste";
    const TASK_NAME: &str = "QuickPaste";

    pub(crate) fn set_enabled(enabled: bool, run_as_administrator: bool) -> io::Result<()> {
        sync_task(TASK_NAME, enabled, run_as_administrator)
            .map_err(|error| io::Error::other(format!("同步登录任务失败：{error}")))?;
        cleanup_legacy_run_value()
    }

    /// 旧版通过注册表 Run 键值开机自启；仅在检测到残留值时清理，
    /// 避免每次启动都创建注册表键。任务注册成功后再清理，防止旧值被删、
    /// 新任务又注册失败时两头落空。
    fn cleanup_legacy_run_value() -> io::Result<()> {
        let current_user = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(run_key) = current_user.open_subkey(RUN_KEY_PATH) else {
            return Ok(());
        };
        // 旧值是字符串；用类型标注让推断适配 winreg 的泛型签名。
        let legacy: io::Result<String> = run_key.get_value(VALUE_NAME);
        if legacy.is_err() {
            return Ok(());
        }
        let (run_key, _) = current_user.create_subkey(RUN_KEY_PATH)?;
        match run_key.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    struct ComGuard(bool);

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // 只释放本次调用取得的 COM 初始化计数。
                unsafe { CoUninitialize() };
            }
        }
    }

    fn sync_task(
        task_name: &str,
        enabled: bool,
        run_as_administrator: bool,
    ) -> windows::core::Result<()> {
        // GPUI 可能已经初始化 COM；已有另一种线程模型时直接复用。
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if initialized.is_err() && initialized != RPC_E_CHANGED_MODE {
            initialized.ok()?;
        }
        let _com = ComGuard(initialized.is_ok());
        // COM 接口均在当前线程使用，并先于 _com 释放。
        let service: ITaskService =
            unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }?;
        let empty = VARIANT::default();
        unsafe { service.Connect(&empty, &empty, &empty, &empty) }?;
        let folder = unsafe { service.GetFolder(&BSTR::from("\\")) }?;
        let name = BSTR::from(task_name);
        if !enabled {
            // 任务不存在时无需删除（GetTask 报错即视为不存在）。
            if unsafe { folder.GetTask(&name) }.is_ok() {
                // HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)：SEVERITY_ERROR(1)
                // | FACILITY_WIN32(7) | 错误码。
                let not_found = HRESULT::from_components(1, 7, ERROR_FILE_NOT_FOUND.0);
                return match unsafe { folder.DeleteTask(&name, 0) } {
                    Err(error) if error.code() == not_found => Ok(()),
                    result => result,
                };
            }
            return Ok(());
        }
        let user = unsafe { service.ConnectedUser() }?;
        let domain = unsafe { service.ConnectedDomain() }?;
        // BSTR 实现 Deref<Target=[u16]>（不含结尾 NUL）；用户与域名应为合法
        // UTF-16，lossy 转换只是防御未配对代理单元。
        let user = String::from_utf16_lossy(&user);
        let domain = String::from_utf16_lossy(&domain);
        let user = if domain.is_empty() {
            user
        } else {
            format!(r"{domain}\{user}")
        };
        let executable = env::current_exe()?;
        // 已注册任务与期望配置一致时跳过重注册；exe 路径、权限级别或
        // 自启参数变化时才写入，避免每次启动都重写计划任务。
        if let Ok(task) = unsafe { folder.GetTask(&name) } {
            if let Ok(existing) = unsafe { task.Xml() } {
                let existing = String::from_utf16_lossy(&existing);
                if task_xml_matches(&existing, &user, &executable, run_as_administrator) {
                    return Ok(());
                }
            }
        }
        let xml = task_xml(&user, &executable, run_as_administrator);
        unsafe {
            folder.RegisterTask(
                &name,
                &BSTR::from(xml),
                TASK_CREATE_OR_UPDATE.0,
                &VARIANT::from(user.as_str()),
                &empty,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &empty,
            )
        }?;
        Ok(())
    }

    fn task_xml(user: &str, executable: &Path, run_as_administrator: bool) -> String {
        let user = escape_xml(user);
        let executable = escape_xml(&executable.to_string_lossy());
        let run_level = if run_as_administrator {
            "HighestAvailable"
        } else {
            "LeastPrivilege"
        };
        format!(
            r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <LogonTrigger><UserId>{user}</UserId></LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="CurrentUser">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>{run_level}</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="CurrentUser">
    <Exec><Command>{executable}</Command><Arguments>{AUTOSTART_ARGUMENT}</Arguments></Exec>
  </Actions>
</Task>"#
        )
    }

    fn escape_xml(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// 比较已注册任务的 XML 与期望配置。Task Scheduler 注册后会用自己的
    /// 格式重排 XML，因此按关键字段子串匹配；误判不匹配只会多注册一次，
    /// 不会错过对 exe 路径变化、权限级别变化的修复。
    fn task_xml_matches(
        existing: &str,
        user: &str,
        executable: &Path,
        run_as_administrator: bool,
    ) -> bool {
        let run_level = if run_as_administrator {
            "HighestAvailable"
        } else {
            "LeastPrivilege"
        };
        let user = escape_xml(user);
        let executable = escape_xml(&executable.to_string_lossy());
        existing.contains(&format!("<UserId>{user}</UserId>"))
            && existing.contains(&format!("<Command>{executable}</Command>"))
            && existing.contains(&format!("<Arguments>{AUTOSTART_ARGUMENT}</Arguments>"))
            && existing.contains(&format!("<RunLevel>{run_level}</RunLevel>"))
            && existing.contains("<LogonType>InteractiveToken</LogonType>")
            && existing.contains("<LogonTrigger>")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn task_xml_uses_current_user_permissions_and_allows_battery_power() {
            for (run_as_administrator, run_level) in
                [(false, "LeastPrivilege"), (true, "HighestAvailable")]
            {
                let xml = task_xml(
                    r"电脑\用户&测试",
                    Path::new(r"C:\剪贴板 & 工具\QuickPaste.exe"),
                    run_as_administrator,
                );
                assert!(xml.contains(&format!("<RunLevel>{run_level}</RunLevel>")));
                assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
                assert_eq!(xml.matches(r"<UserId>电脑\用户&amp;测试</UserId>").count(), 2);
                assert!(xml.contains(r"<Command>C:\剪贴板 &amp; 工具\QuickPaste.exe</Command>"));
                assert!(xml.contains(&format!("<Arguments>{AUTOSTART_ARGUMENT}</Arguments>")));
                assert!(xml.contains(
                    "<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"
                ));
                assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
                assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
            }
        }

        #[test]
        fn task_xml_matches_detects_config_drift() {
            let user = r"电脑\用户&测试";
            let executable = Path::new(r"C:\剪贴板 & 工具\QuickPaste.exe");
            let xml = task_xml(user, executable, false);

            assert!(task_xml_matches(&xml, user, executable, false));
            // exe 路径变化时不匹配，触发重新注册。
            assert!(!task_xml_matches(
                &xml,
                user,
                Path::new(r"C:\Other\QuickPaste.exe"),
                false
            ));
            // 权限级别变化时不匹配。
            assert!(!task_xml_matches(&xml, user, executable, true));
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use windows_impl::set_enabled;

#[cfg(not(target_os = "windows"))]
pub(crate) fn set_enabled(_enabled: bool, _run_as_administrator: bool) -> std::io::Result<()> {
    Ok(())
}
