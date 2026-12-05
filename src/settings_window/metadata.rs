use super::SettingsPage;

#[derive(Debug, Clone, Copy)]
pub(super) struct SettingMeta {
    pub(super) id: &'static str,
    pub(super) page: SettingsPage,
    pub(super) title: &'static str,
    pub(super) description: &'static str,
    pub(super) keywords: &'static [&'static str],
}

pub(super) const SETTING_META: &[SettingMeta] = &[
    SettingMeta {
        id: "data_source_kind",
        page: SettingsPage::DataSource,
        title: "数据源类型",
        description: "本地文件仅本机可用；Gitea / Gitee / GitHub / GitLab 可在多台设备间共享同一份 memos.yaml。",
        keywords: &["数据源", "本地", "Gitea", "Gitee", "GitHub", "GitLab", "仓库", "同步"],
    },
    SettingMeta {
        id: "data_source_local_path",
        page: SettingsPage::DataSource,
        title: "本地 YAML 文件",
        description: "本地文件数据源使用；留空时自动查找当前工作目录和程序目录，也可填写绝对路径。",
        keywords: &["本地", "路径", "YAML", "文件", "memos"],
    },
    SettingMeta {
        id: "data_source_url",
        page: SettingsPage::DataSource,
        title: "远端 YAML 文件 URL",
        description: "远端数据源使用；填写仓库文件页面或 raw 地址，程序会自动转换为原始文件地址。",
        keywords: &["URL", "远端", "raw", "YAML", "文件", "仓库", "GitLab"],
    },
    SettingMeta {
        id: "data_source_token",
        page: SettingsPage::DataSource,
        title: "访问令牌（TOKEN）",
        description: "私有仓库需要；公开仓库可留空。TOKEN 以明文保存在本机 settings.yaml。",
        keywords: &["TOKEN", "令牌", "私有仓库", "认证"],
    },
    SettingMeta {
        id: "data_source_apply",
        page: SettingsPage::DataSource,
        title: "应用数据源",
        description: "保存后主窗口会重新读取；使用次数与置顶状态仍保存在本机。",
        keywords: &["应用", "保存", "重新加载", "缓存"],
    },
    SettingMeta {
        id: "show_on_cursor_display",
        page: SettingsPage::General,
        title: "在鼠标所在屏幕弹出",
        description: "按快捷键唤出窗口时，显示在鼠标指针所在的显示器中央。",
        keywords: &["显示器", "屏幕", "多屏", "鼠标"],
    },
    SettingMeta {
        id: "auto_hide_on_blur",
        page: SettingsPage::General,
        title: "失去焦点时自动隐藏",
        description: "窗口切到后台后立即收起，保持随用随走的工具手感。",
        keywords: &["失焦", "隐藏", "自动关闭"],
    },
    SettingMeta {
        id: "start_hidden",
        page: SettingsPage::General,
        title: "启动时隐藏窗口",
        description: "程序启动后只驻留后台，按快捷键才唤出窗口。",
        keywords: &["启动", "后台", "驻留"],
    },
    SettingMeta {
        id: "auto_start",
        page: SettingsPage::General,
        title: "开机自启",
        description: "登录 Windows 后自动启动程序，无需手动打开。",
        keywords: &["开机", "自启", "启动", "登录", "自启动", "计划任务"],
    },
    SettingMeta {
        id: "run_as_admin",
        page: SettingsPage::General,
        title: "管理员启动",
        description: "以管理员权限运行程序；开启时弹出 UAC 确认并重启程序，关闭后重启生效。与开机自启同时开启时，登录后直接以管理员权限启动，不再弹出 UAC。",
        keywords: &["管理员", "权限", "UAC", "提权", "开机自启"],
    },
    SettingMeta {
        id: "tray_icon",
        page: SettingsPage::General,
        title: "托盘图标",
        description: "在任务栏通知区显示图标：左键打开设置，右键打开菜单。",
        keywords: &["托盘", "通知区", "图标", "菜单", "右键"],
    },
    SettingMeta {
        id: "hover_preview",
        page: SettingsPage::Preview,
        title: "悬停预览完整内容",
        description: "鼠标停在未完整显示的卡片上时，在卡片右侧弹出完整文本、备注、标签与使用次数。",
        keywords: &["悬停", "预览", "完整"],
    },
    SettingMeta {
        id: "hover_preview_delay_ms",
        page: SettingsPage::Preview,
        title: "悬停停留时间",
        description: "鼠标停留多久后显示完整内容预览；0 秒表示立即显示。",
        keywords: &["延迟", "停留", "时间"],
    },
    SettingMeta {
        id: "max_text_lines",
        page: SettingsPage::Preview,
        title: "卡片最多显示行数",
        description: "列表卡片正文最多展示几行，超出部分用悬停预览查看。",
        keywords: &["行数", "高度", "卡片"],
    },
    SettingMeta {
        id: "theme",
        page: SettingsPage::Appearance,
        title: "主题",
        description: "选择 GPUI Kit 内置主题，或跟随系统外观。",
        keywords: &["配色", "深色", "浅色", "系统"],
    },
    SettingMeta {
        id: "card_radius",
        page: SettingsPage::Appearance,
        title: "卡片圆角",
        description: "调整列表卡片的圆角大小。",
        keywords: &["圆角", "外观"],
    },
    SettingMeta {
        id: "tag_sidebar_width",
        page: SettingsPage::Appearance,
        title: "主窗口标签栏宽度",
        description: "主窗口左侧标签栏宽度，可在 80–240 px 之间调整；窗口过窄时会自动收窄。",
        keywords: &["标签", "标签栏", "侧栏", "宽度", "布局"],
    },
    SettingMeta {
        id: "smooth_scroll",
        page: SettingsPage::Appearance,
        title: "平滑滚动",
        description: "滚轮滚动时使用缓动动画。",
        keywords: &["滚动", "动画", "滚轮"],
    },
    SettingMeta {
        id: "hotkey",
        page: SettingsPage::Shortcuts,
        title: "唤出快捷键",
        description: "点击“录制”后按下组合键，修改后立即生效。",
        keywords: &["全局", "热键", "快捷键", "自定义", "录制"],
    },
    SettingMeta {
        id: "fixed_shortcuts",
        page: SettingsPage::Shortcuts,
        title: "主窗口快捷键",
        description: "Ctrl+F 聚焦搜索，Esc 清空搜索或隐藏窗口。",
        keywords: &["搜索", "Esc", "Ctrl+F"],
    },
    SettingMeta {
        id: "click_action",
        page: SettingsPage::QuickPaste,
        title: "粘贴触发方式",
        description: "双击或单击卡片时粘贴。",
        keywords: &["单击", "双击", "点击"],
    },
    SettingMeta {
        id: "paste_action",
        page: SettingsPage::QuickPaste,
        title: "粘贴方式",
        description: "自动发送 Ctrl+V，或只复制到剪贴板。",
        keywords: &["粘贴", "复制", "剪贴板"],
    },
    SettingMeta {
        id: "track_usage",
        page: SettingsPage::QuickPaste,
        title: "统计使用次数",
        description: "粘贴成功后增加使用次数并重新排序。",
        keywords: &["排序", "次数", "统计"],
    },
    SettingMeta {
        id: "clear_search_after_paste",
        page: SettingsPage::QuickPaste,
        title: "粘贴后清空搜索",
        description: "下次唤出窗口时从完整列表开始。",
        keywords: &["搜索", "清空"],
    },
    SettingMeta {
        id: "enter_pastes_first",
        page: SettingsPage::QuickPaste,
        title: "回车粘贴第一条",
        description: "搜索框按 Enter 时粘贴第一条匹配记录。",
        keywords: &["回车", "Enter", "搜索"],
    },
    SettingMeta {
        id: "about_version",
        page: SettingsPage::About,
        title: "版本",
        description: "当前程序版本。",
        keywords: &["版本号", "更新"],
    },
    SettingMeta {
        id: "about_data",
        page: SettingsPage::About,
        title: "数据目录",
        description: "程序维护的本地状态文件，包含使用次数与置顶状态；远端数据源断网时也作为缓存。",
        keywords: &["数据", "目录", "状态"],
    },
    SettingMeta {
        id: "about_source",
        page: SettingsPage::About,
        title: "数据源",
        description: "当前使用的数据源；远端地址不显示 TOKEN，程序只读取其中的 text、description 和 tags。",
        keywords: &["YAML", "数据源", "memos"],
    },
    SettingMeta {
        id: "about_log",
        page: SettingsPage::About,
        title: "运行日志",
        description: "启动路径、配置与备忘录加载结果；时间为 UTC。",
        keywords: &["日志", "log", "app.log", "排查", "错误"],
    },
    SettingMeta {
        id: "about_hotkey",
        page: SettingsPage::About,
        title: "全局快捷键",
        description: "当前注册的全局唤出快捷键。",
        keywords: &["热键"],
    },
    SettingMeta {
        id: "about_homepage",
        page: SettingsPage::About,
        title: "项目主页",
        description: "GitHub 仓库与问题反馈。",
        keywords: &["GitHub", "主页", "反馈"],
    },
    SettingMeta {
        id: "about_license",
        page: SettingsPage::About,
        title: "许可证",
        description: "MIT 开源协议。",
        keywords: &["MIT", "协议"],
    },
];

pub(super) fn meta(id: &str) -> &'static SettingMeta {
    SETTING_META
        .iter()
        .find(|meta| meta.id == id)
        .expect("setting metadata must exist")
}

pub(super) fn matching_meta(query: &str) -> Vec<&'static SettingMeta> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }

    SETTING_META
        .iter()
        .filter(|meta| {
            let haystack = format!(
                "{} {} {} {} {}",
                meta.title,
                meta.description,
                meta.page.title(),
                meta.page.description(),
                meta.keywords.join(" "),
            )
            .to_lowercase();
            haystack.contains(&query)
        })
        .collect()
}
