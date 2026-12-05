//! 设置窗口：七个设置页、设置项搜索与即时保存。

use std::{
    path::PathBuf,
    process::Command,
};

use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, BorrowAppContext as _, ClickEvent, Context,
    Entity, FocusHandle, Focusable, Global, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeRegistry,
        WindowExt as _,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        switch::Switch,
        v_flex,
    },
    prelude::FluentBuilder as _,
};

use crate::{
    autostart, brand, elevation,
    hotkey::{self, HotkeyChoice},
    logging, memo, preview, tray,
    settings::{self, ClickAction, PasteAction, Settings},
    source::{ContentSource, DataSourceConfig, SourceKind},
};

mod metadata;
mod pages;

use metadata::{matching_meta, meta, SettingMeta};

const SETTINGS_WINDOW_WIDTH: f32 = 800.0;
const SETTINGS_WINDOW_HEIGHT: f32 = 600.0;
const SETTINGS_WINDOW_MIN_WIDTH: f32 = 700.0;
const SETTINGS_WINDOW_MIN_HEIGHT: f32 = 500.0;
const SIDEBAR_WIDTH: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsPage {
    General,
    DataSource,
    Preview,
    Appearance,
    Shortcuts,
    QuickPaste,
    About,
}

impl SettingsPage {
    const ALL: [Self; 7] = [
        Self::General,
        Self::DataSource,
        Self::Preview,
        Self::Appearance,
        Self::Shortcuts,
        Self::QuickPaste,
        Self::About,
    ];

    const fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::DataSource => "data-source",
            Self::Preview => "preview",
            Self::Appearance => "appearance",
            Self::Shortcuts => "shortcuts",
            Self::QuickPaste => "quick-paste",
            Self::About => "about",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::General => "常规",
            Self::DataSource => "数据源",
            Self::Preview => "预览",
            Self::Appearance => "外观",
            Self::Shortcuts => "快捷键",
            Self::QuickPaste => "粘贴",
            Self::About => "关于",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::General => "控制窗口如何出现、何时隐藏。",
            Self::DataSource => "选择本地文件或远端仓库中的 memos.yaml。",
            Self::Preview => "决定列表里能看到多少内容。",
            Self::Appearance => "主题、主窗口标签栏宽度、圆角与滚动手感。",
            Self::Shortcuts => "全局唤出键与窗口内操作。",
            Self::QuickPaste => "触发、粘贴与排序。",
            Self::About => "版本、数据文件与项目信息。",
        }
    }

    fn icon_name(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::DataSource => IconName::FileText,
            Self::Preview => IconName::Eye,
            Self::Appearance => IconName::Palette,
            Self::Shortcuts => IconName::SquareTerminal,
            Self::QuickPaste => IconName::Copy,
            Self::About => IconName::Info,
        }
    }

    const fn is_resettable(self) -> bool {
        !matches!(self, Self::DataSource | Self::About)
    }
}

#[derive(Default)]
struct SettingsWindowService {
    window: Option<AnyWindowHandle>,
}

impl Global for SettingsWindowService {}

impl SettingsWindowService {
    fn install(cx: &mut App) {
        cx.set_global(Self::default());
        cx.on_window_closed(|cx, _| {
            cx.defer(|cx| {
                let open_windows = cx.windows();
                cx.update_global::<Self, _>(|service, _| {
                    if let Some(window) = service.window
                        && !open_windows
                            .iter()
                            .any(|handle| handle.window_id() == window.window_id())
                    {
                        service.window = None;
                    }
                });
            });
        })
        .detach();
    }
}

pub fn install(cx: &mut App) {
    SettingsWindowService::install(cx);
}

pub fn open(
    cx: &mut App,
    source: ContentSource,
    data_path: PathBuf,
) -> Result<(), String> {
    let existing = cx
        .try_global::<SettingsWindowService>()
        .and_then(|service| service.window);
    if let Some(window) = existing
        && window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        cx.activate(true);
        return Ok(());
    }

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(SETTINGS_WINDOW_WIDTH), px(SETTINGS_WINDOW_HEIGHT)),
            cx,
        )),
        titlebar: Some(TitlebarOptions {
            title: Some("设置".into()),
            ..Default::default()
        }),
        window_min_size: Some(size(
            px(SETTINGS_WINDOW_MIN_WIDTH),
            px(SETTINGS_WINDOW_MIN_HEIGHT),
        )),
        focus: true,
        app_id: Some("com.g-ai-002.quick-paste".to_owned()),
        ..Default::default()
    };

    let (window, _) = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| SettingsWindow::new(window, cx, source, data_path))
    })
    .map_err(|error| format!("无法创建设置窗口：{error}"))?;

    cx.set_global(SettingsWindowService {
        window: Some(window),
    });
    Ok(())
}

struct SettingsWindow {
    source: ContentSource,
    data_path: PathBuf,
    settings: Settings,
    data_source: DataSourceConfig,
    active_page: SettingsPage,
    search: Entity<InputState>,
    local_path_input: Entity<InputState>,
    remote_url_input: Entity<InputState>,
    token_input: Entity<InputState>,
    query: String,
    highlight: Option<&'static str>,
    notice: Option<SharedString>,
    recording_hotkey: bool,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SettingsWindow {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        source: ContentSource,
        data_path: PathBuf,
    ) -> Self {
        let current_settings = settings::current(cx);
        let data_source = current_settings.data_source.clone();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索设置…"));

        let local_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("留空自动查找当前目录 / 程序目录")
        });
        local_path_input.update(cx, |state, cx| {
            state.set_value(data_source.local_path.as_str(), window, cx);
        });
        let remote_url_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://…/memos.yaml")
        });
        remote_url_input.update(cx, |state, cx| {
            state.set_value(data_source.url.as_str(), window, cx);
        });
        let token_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("公开仓库可留空")
        });
        token_input.update(cx, |state, cx| {
            state.set_value(data_source.token.as_str(), window, cx);
            state.toggle_masked(window, cx);
        });

        let subscription = cx.subscribe_in(
            &search,
            window,
            |this, state, event, window, cx| match event {
                InputEvent::Change => {
                    this.query = state.read(cx).value().to_string();
                    this.highlight = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(meta) = matching_meta(&this.query).first().copied() {
                        this.select_search_result(meta, window, cx);
                    }
                }
                _ => {}
            },
        );

        let local_path_subscription = cx.subscribe_in(
            &local_path_input,
            window,
            |this, state, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.data_source.local_path = state.read(cx).value().to_string();
                    cx.notify();
                } else if matches!(event, InputEvent::PressEnter { .. }) {
                    this.apply_data_source_now(window, cx);
                }
            },
        );
        let remote_url_subscription = cx.subscribe_in(
            &remote_url_input,
            window,
            |this, state, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.data_source.url = state.read(cx).value().to_string();
                    cx.notify();
                } else if matches!(event, InputEvent::PressEnter { .. }) {
                    this.apply_data_source_now(window, cx);
                }
            },
        );
        let token_subscription = cx.subscribe_in(
            &token_input,
            window,
            |this, state, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.data_source.token = state.read(cx).value().to_string();
                    cx.notify();
                } else if matches!(event, InputEvent::PressEnter { .. }) {
                    this.apply_data_source_now(window, cx);
                }
            },
        );

        let appearance_subscription =
            cx.observe_window_appearance(window, |_, _window, cx| {
                if settings::current(cx).theme == "system" {
                    gpui_kit::component::Theme::sync_system_appearance(None, cx);
                }
            });

        let focus_handle = cx.focus_handle();
        let blur_subscription = cx.on_blur(&focus_handle, window, |this, _window, cx| {
            if this.recording_hotkey {
                this.recording_hotkey = false;
                cx.notify();
            }
        });

        let app = Self {
            source,
            data_path,
            settings: current_settings,
            data_source,
            active_page: SettingsPage::General,
            search,
            local_path_input,
            remote_url_input,
            token_input,
            query: String::new(),
            highlight: None,
            notice: None,
            recording_hotkey: false,
            focus_handle,
            _subscriptions: vec![
                subscription,
                local_path_subscription,
                remote_url_subscription,
                token_subscription,
                appearance_subscription,
                blur_subscription,
            ],
        };
        app.search.focus_handle(cx).focus(window, cx);
        app
    }

    fn select_page(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.active_page = page;
        self.highlight = None;
        self.recording_hotkey = false;
        self.clear_search_value(window, cx);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn select_search_result(
        &mut self,
        meta: &SettingMeta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_page = meta.page;
        self.highlight = Some(meta.id);
        self.recording_hotkey = false;
        self.clear_search_value(window, cx);
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn clear_search_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() {
            return;
        }
        self.query.clear();
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    fn update_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Settings),
    ) {
        let previous = self.settings.clone();
        let mut next = previous.clone();
        edit(&mut next);
        let next = next.normalized();

        if next.hotkey != previous.hotkey {
            if let Err(error) = hotkey::set_choice(next.hotkey.clone(), cx) {
                self.notice = Some(error.into());
                cx.notify();
                return;
            }
        }

        if let Err(error) = settings::commit(cx, next.clone()) {
            if next.hotkey != previous.hotkey {
                let _ = hotkey::set_choice(previous.hotkey.clone(), cx);
            }
            self.notice = Some(format!("无法保存设置：{error}").into());
            self.settings = previous;
            cx.notify();
            return;
        }

        if next.theme != previous.theme {
            settings::apply_theme(&next.theme, Some(window), cx);
        }

        if next.tray_icon != previous.tray_icon {
            tray::sync_visible(cx, next.tray_icon);
        }
        if next.auto_start != previous.auto_start
            || next.run_as_admin != previous.run_as_admin
        {
            // 从普通权限申请提权时，最高权限登录任务要等提权重启后的新实例
            // 再注册，避免普通进程注册失败导致设置被回滚。
            let should_sync = !next.run_as_admin
                || next.run_as_admin == previous.run_as_admin
                || elevation::is_elevated().unwrap_or(false);
            if should_sync
                && let Err(error) = autostart::set_enabled(next.auto_start, next.run_as_admin)
            {
                // 登录任务同步失败时回滚设置，保持界面与系统状态一致。
                let _ = settings::commit(cx, previous.clone());
                self.settings = previous;
                self.notice = Some(format!("无法设置开机自启：{error}").into());
                cx.notify();
                return;
            }
        }

        self.settings = next;
        self.highlight = None;
        self.notice = None;
        cx.notify();
    }

    fn set_data_source_kind(
        &mut self,
        value: SourceKind,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.data_source.kind != value {
            self.data_source.kind = value;
            self.notice = None;
            cx.notify();
        }
    }

    fn apply_data_source(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_data_source_now(window, cx);
    }

    fn apply_data_source_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.data_source = self.data_source.clone().normalized();
        if let Some(error) = self.data_source.validation_error() {
            self.notice = Some(format!("数据源配置无效：{error}").into());
            cx.notify();
            return;
        }

        let data_source = self.data_source.clone();
        self.update_settings(window, cx, move |settings| {
            settings.data_source = data_source;
        });

        if self.settings.data_source == self.data_source {
            self.source = ContentSource::resolve(&self.data_source, &self.data_path);
            self.notice = Some("数据源已保存，主窗口正在重新加载。".into());
            self.sync_data_source_inputs(window, cx);
        }
        cx.notify();
    }

    fn revert_data_source(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.data_source = self.settings.data_source.clone();
        self.sync_data_source_inputs(window, cx);
        self.notice = None;
        cx.notify();
    }

    fn sync_data_source_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data_source = self.data_source.clone();
        self.local_path_input.update(cx, |state, cx| {
            state.set_value(data_source.local_path.as_str(), window, cx);
        });
        self.remote_url_input.update(cx, |state, cx| {
            state.set_value(data_source.url.as_str(), window, cx);
        });
        self.token_input.update(cx, |state, cx| {
            state.set_value(data_source.token.as_str(), window, cx);
        });
    }

    fn set_show_on_cursor_display(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.show_on_cursor_display = value;
        });
    }

    fn set_auto_hide_on_blur(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.auto_hide_on_blur = value;
        });
    }

    fn set_start_hidden(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.start_hidden = value;
        });
    }

    fn set_auto_start(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.auto_start = value;
        });
    }

    fn set_run_as_admin(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if value == self.settings.run_as_admin {
            return;
        }
        if !value {
            // 已提权的进程无法降权，只能等下次启动以普通权限运行。
            self.update_settings(window, cx, |settings| settings.run_as_admin = false);
            self.notice = Some("已关闭，重新启动程序后以普通权限运行。".into());
            cx.notify();
            return;
        }
        match elevation::is_elevated() {
            Ok(true) => {
                self.update_settings(window, cx, |settings| settings.run_as_admin = true);
                self.notice = Some("当前已以管理员身份运行。".into());
            }
            Ok(false) => {
                // 先保存设置，新实例启动时再校验权限；UAC 被拒绝则回滚。
                self.update_settings(window, cx, |settings| settings.run_as_admin = true);
                if self.settings.run_as_admin {
                    match elevation::relaunch_elevated() {
                        Ok(()) => {
                            // 退出前确保提权标记已写进设置文件，新实例才能读到。
                            settings::flush(cx);
                            cx.quit();
                        }
                        Err(error) => {
                            self.update_settings(window, cx, |settings| {
                                settings.run_as_admin = false;
                            });
                            self.notice = Some(format!("请求管理员权限失败：{error}").into());
                        }
                    }
                }
            }
            Err(error) => {
                self.notice = Some(format!("读取管理员权限状态失败：{error}").into());
            }
        }
        cx.notify();
    }

    fn set_tray_icon(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.tray_icon = value;
        });
    }

    fn set_hover_preview(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 关闭时销毁已创建的预览窗口；再次开启由悬停路径懒创建。
        preview::set_enabled(cx, value);
        self.update_settings(window, cx, |settings| {
            settings.hover_preview = value;
        });
    }

    fn set_hover_preview_delay(
        &mut self,
        value: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.hover_preview_delay_ms = value;
        });
    }

    fn set_max_text_lines(
        &mut self,
        value: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.max_text_lines = value;
        });
    }

    fn set_theme(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.theme = value;
        });
    }

    fn theme_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        let selected_theme = self.settings.theme.as_str();
        let themes: Vec<(String, &'static str)> = ThemeRegistry::global(cx)
            .sorted_themes()
            .into_iter()
            .map(|config| {
                let mode = if config.mode.is_dark() { "深色" } else { "浅色" };
                (config.name.to_string(), mode)
            })
            .collect();

        let mut items = Vec::with_capacity(themes.len() + 1);
        items.push(self.theme_row(
            "system".to_owned(),
            "跟随系统".to_owned(),
            None,
            selected_theme == "system",
            cx,
        ));
        for (name, mode) in themes {
            let selected = selected_theme == name.as_str();
            items.push(self.theme_row(name.clone(), name, Some(mode), selected, cx));
        }

        v_flex()
            .id("appearance-theme-scroll")
            .w(px(320.0))
            .max_h(px(220.0))
            .overflow_y_scroll()
            .child(
                v_flex()
                    .id("appearance-theme-list")
                    .w_full()
                    .gap_1()
                    .children(items),
            )
            .into_any_element()
    }

    fn theme_row(
        &self,
        value: String,
        label: String,
        mode: Option<&'static str>,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (background, foreground, hover_background, mode_foreground) = {
            let theme = cx.theme();
            (
                if selected {
                    theme.secondary
                } else {
                    theme.background
                },
                if selected {
                    theme.secondary_foreground
                } else {
                    theme.foreground
                },
                theme.accent,
                if selected {
                    theme.secondary_foreground
                } else {
                    theme.muted_foreground
                },
            )
        };
        let id = SharedString::from(format!("theme-choice-{value}"));

        h_flex()
            .id(id)
            .w_full()
            .h(px(28.0))
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .px_2()
            .rounded(px(6.0))
            .bg(background)
            .text_color(foreground)
            .cursor_pointer()
            .hover(move |this| this.bg(hover_background))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_theme(value.clone(), window, cx);
            }))
            .child(div().flex_1().min_w_0().truncate().text_sm().child(label))
            .children(
                mode.map(|mode| {
                    div()
                        .text_xs()
                        .text_color(mode_foreground)
                        .child(mode)
                }),
            )
            .into_any_element()
    }

    fn set_card_radius(
        &mut self,
        value: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.card_radius = value;
        });
    }

    fn set_tag_sidebar_width(
        &mut self,
        value: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.tag_sidebar_width = value;
        });
    }

    fn set_smooth_scroll(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.smooth_scroll = value;
        });
    }

    fn set_hotkey(
        &mut self,
        value: HotkeyChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if value == self.settings.hotkey {
            // 配置里已经是这个键时也允许再点一次重试注册（例如启动时被占用）。
            match hotkey::set_choice(value, cx) {
                Ok(()) => self.notice = None,
                Err(error) => self.notice = Some(error.into()),
            }
            self.highlight = None;
            cx.notify();
            return;
        }
        self.update_settings(window, cx, |settings| {
            settings.hotkey = value;
        });
    }

    fn toggle_recording_hotkey(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recording_hotkey = !self.recording_hotkey;
        if self.recording_hotkey {
            self.query.clear();
            self.search
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.highlight = None;
            self.notice = None;
            self.focus_handle.focus(window, cx);
        } else {
            self.search.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn set_click_action(
        &mut self,
        value: ClickAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.click_action = value;
        });
    }

    fn set_paste_action(
        &mut self,
        value: PasteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.paste_action = value;
        });
    }

    fn set_track_usage(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.track_usage = value;
        });
    }

    fn set_clear_search_after_paste(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.clear_search_after_paste = value;
        });
    }

    fn set_enter_pastes_first(
        &mut self,
        value: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_settings(window, cx, |settings| {
            settings.enter_pastes_first = value;
        });
    }

    fn reset_page(
        &mut self,
        page: SettingsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let defaults = Settings::default();
        self.update_settings(window, cx, move |settings| match page {
            SettingsPage::General => {
                settings.show_on_cursor_display = defaults.show_on_cursor_display;
                settings.start_hidden = defaults.start_hidden;
                settings.auto_hide_on_blur = defaults.auto_hide_on_blur;
                settings.auto_start = defaults.auto_start;
                settings.run_as_admin = defaults.run_as_admin;
                settings.tray_icon = defaults.tray_icon;
            }
            SettingsPage::Preview => {
                settings.hover_preview = defaults.hover_preview;
                settings.hover_preview_delay_ms = defaults.hover_preview_delay_ms;
                settings.max_text_lines = defaults.max_text_lines;
            }
            SettingsPage::Appearance => {
                settings.theme = defaults.theme.clone();
                settings.card_radius = defaults.card_radius;
                settings.tag_sidebar_width = defaults.tag_sidebar_width;
                settings.smooth_scroll = defaults.smooth_scroll;
            }
            SettingsPage::Shortcuts => {
                settings.hotkey = defaults.hotkey.clone();
            }
            SettingsPage::QuickPaste => {
                settings.click_action = defaults.click_action;
                settings.paste_action = defaults.paste_action;
                settings.track_usage = defaults.track_usage;
                settings.clear_search_after_paste = defaults.clear_search_after_paste;
                settings.enter_pastes_first = defaults.enter_pastes_first;
            }
            SettingsPage::DataSource | SettingsPage::About => {}
        });
        self.highlight = None;
        self.recording_hotkey = false;
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn reveal_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Err(error) = memo::reveal(&path) {
            self.notice = Some(format!("无法打开 {}：{error}", path.display()).into());
            cx.notify();
        }
    }

    fn open_url(&mut self, url: String, cx: &mut Context<Self>) {
        if let Err(error) = Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(url.as_str())
            .spawn()
        {
            self.notice = Some(format!("无法打开 {url}：{error}").into());
        }
        cx.notify();
    }

    fn open_homepage(&mut self, cx: &mut Context<Self>) {
        self.open_url("https://github.com/g-ai-002/quick-paste".to_owned(), cx);
    }

    fn bool_switch(
        &self,
        id: &'static str,
        checked: bool,
        apply: fn(&mut Self, bool, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Switch::new(id)
            .checked(checked)
            .on_click(
                cx.listener(move |this, checked: &bool, window, cx| {
                    apply(this, *checked, window, cx)
                }),
            )
            .into_any_element()
    }

    fn segmented<T>(
        &self,
        prefix: &'static str,
        options: &[(T, &'static str)],
        selected: T,
        apply: fn(&mut Self, T, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        T: Copy + PartialEq + 'static,
    {
        h_flex()
            .flex_wrap()
            .gap_1()
            .children(options.iter().enumerate().map(|(index, (value, label))| {
                let value = *value;
                Button::new(SharedString::from(format!("{prefix}-{index}")))
                    .xsmall()
                    .label(*label)
                    .when(value == selected, |button| button.primary())
                    .when(value != selected, |button| button.ghost())
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            apply(this, value, window, cx)
                        }),
                    )
            }))
            .into_any_element()
    }

    fn setting_row(
        &self,
        meta: &'static SettingMeta,
        control: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let highlighted = self.highlight == Some(meta.id);

        h_flex()
            .id(SharedString::from(format!("setting-{}", meta.id)))
            .w_full()
            .items_center()
            .gap_6()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(theme.border)
            .when(highlighted, |this| this.bg(theme.accent))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_sm().font_medium().child(meta.title))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(meta.description),
                    ),
            )
            .child(div().flex_shrink_0().child(control))
            .into_any_element()
    }

    fn page_layout(
        &self,
        page: SettingsPage,
        rows: Vec<AnyElement>,
        extra: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        v_flex()
            .id(SharedString::from(format!("settings-page-{}", page.id())))
            .w_full()
            .gap_4()
            .p_5()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_lg().font_semibold().child(page.title()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(page.description()),
                            ),
                    )
                    .children(page.is_resettable().then(|| {
                        Button::new(SharedString::from(format!("reset-{}", page.id())))
                            .ghost()
                            .xsmall()
                            .label("恢复默认")
                            .on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.reset_page(page, window, cx)
                                }),
                            )
                    })),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .overflow_hidden()
                    .children(rows),
            )
            .children(extra)
            .into_any_element()
    }

    fn info_card(&self, title: &'static str, body: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        v_flex()
            .w_full()
            .gap_1()
            .rounded(px(8.0))
            .border_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .p_3()
            .child(div().text_sm().font_medium().child(title))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(body),
            )
            .into_any_element()
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }

        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;

        if self.recording_hotkey {
            if key == "escape" {
                self.recording_hotkey = false;
                self.notice = None;
                self.search.focus_handle(cx).focus(window, cx);
                cx.notify();
            } else if let Some(binding) =
                hotkey::capture(modifiers.control, modifiers.alt, modifiers.shift, key)
            {
                self.recording_hotkey = false;
                self.set_hotkey(HotkeyChoice::Custom(binding), window, cx);
                self.search.focus_handle(cx).focus(window, cx);
            } else if !matches!(
                key,
                "control" | "ctrl" | "shift" | "alt" | "meta" | "super" | "fn" | "function"
            ) {
                self.notice = Some(
                    "快捷键需要包含 Ctrl、Alt 或 Shift，并搭配字母、数字或功能键".into(),
                );
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }

        if key == "escape" {
            if !self.query.trim().is_empty() {
                self.query.clear();
                self.search
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.highlight = None;
                cx.notify();
            } else {
                window.remove_window();
            }
            cx.stop_propagation();
        } else if modifiers.control && !modifiers.alt && !modifiers.shift && key == "f" {
            self.search.focus_handle(cx).focus(window, cx);
            cx.stop_propagation();
        }
    }
}

impl Focusable for SettingsWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_string();
        if query != self.query {
            self.query = query;
        }

        let sidebar = self.render_sidebar(cx);
        let content = self.render_content(cx);

        v_flex()
            .id("settings-window")
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .track_focus(&self.focus_handle)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(sidebar)
                    .child(content),
            )
            .on_key_down(cx.listener(Self::on_key_down))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::metadata::SETTING_META;

    #[test]
    fn search_matches_titles_descriptions_and_keywords() {
        assert!(matching_meta("悬停").iter().any(|meta| meta.id == "hover_preview"));
        assert!(matching_meta("显示器").iter().any(|meta| meta.id == "show_on_cursor_display"));
        assert!(matching_meta("MIT").iter().any(|meta| meta.id == "about_license"));
        assert!(matching_meta("快捷键").iter().any(|meta| meta.id == "hotkey"));
        assert!(matching_meta("不存在的设置").is_empty());
    }

    #[test]
    fn every_page_has_at_least_one_entry() {
        for page in SettingsPage::ALL {
            assert!(
                SETTING_META.iter().any(|meta| meta.page == page),
                "{page:?} 没有设置项"
            );
        }
    }
}
