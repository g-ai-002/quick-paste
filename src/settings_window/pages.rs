use super::*;

impl SettingsWindow {
    fn render_general(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();

        let control = self.bool_switch(
            "general-show-on-cursor-display",
            self.settings.show_on_cursor_display,
            Self::set_show_on_cursor_display,
            cx,
        );
        rows.push(self.setting_row(meta("show_on_cursor_display"), control, cx));

        let control = self.bool_switch(
            "general-auto-hide-on-blur",
            self.settings.auto_hide_on_blur,
            Self::set_auto_hide_on_blur,
            cx,
        );
        rows.push(self.setting_row(meta("auto_hide_on_blur"), control, cx));

        let control = self.bool_switch(
            "general-start-hidden",
            self.settings.start_hidden,
            Self::set_start_hidden,
            cx,
        );
        rows.push(self.setting_row(meta("start_hidden"), control, cx));

        let control = self.bool_switch(
            "general-auto-start",
            self.settings.auto_start,
            Self::set_auto_start,
            cx,
        );
        rows.push(self.setting_row(meta("auto_start"), control, cx));

        let control = self.bool_switch(
            "general-run-as-admin",
            self.settings.run_as_admin,
            Self::set_run_as_admin,
            cx,
        );
        rows.push(self.setting_row(meta("run_as_admin"), control, cx));

        let control = self.bool_switch(
            "general-tray-icon",
            self.settings.tray_icon,
            Self::set_tray_icon,
            cx,
        );
        rows.push(self.setting_row(meta("tray_icon"), control, cx));

        let extra = vec![self.info_card(
            "后台驻留",
            "关闭主窗口只会隐藏，程序继续在后台运行；要完全退出请点主窗口右下角「退出」。",
            cx,
        )];
        self.page_layout(SettingsPage::General, rows, extra, cx)
    }

    fn render_data_source(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();

        let kinds: Vec<_> = SourceKind::ALL
            .into_iter()
            .map(|kind| (kind, kind.label()))
            .collect();
        let control = self.segmented(
            "data-source-kind",
            &kinds,
            self.data_source.kind,
            Self::set_data_source_kind,
            cx,
        );
        rows.push(self.setting_row(meta("data_source_kind"), control, cx));

        let local_path_control = div()
            .w(px(320.0))
            .child(
                Input::new(&self.local_path_input)
                    .small()
                    .cleanable(true)
                    .w_full(),
            )
            .into_any_element();
        rows.push(self.setting_row(
            meta("data_source_local_path"),
            local_path_control,
            cx,
        ));

        let url_control = div()
            .w(px(320.0))
            .child(
                Input::new(&self.remote_url_input)
                    .small()
                    .cleanable(true)
                    .w_full(),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("data_source_url"), url_control, cx));

        let token_control = div()
            .w(px(320.0))
            .child(
                Input::new(&self.token_input)
                    .small()
                    .cleanable(true)
                    .mask_toggle()
                    .w_full(),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("data_source_token"), token_control, cx));

        let dirty = self.data_source != self.settings.data_source;
        let apply_control = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("data-source-apply")
                    .xsmall()
                    .primary()
                    .label("应用")
                    .on_click(cx.listener(Self::apply_data_source)),
            )
            .child(
                Button::new("data-source-revert")
                    .xsmall()
                    .ghost()
                    .label("还原")
                    .on_click(cx.listener(Self::revert_data_source)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if dirty { "有未应用的修改" } else { "已保存" }),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("data_source_apply"), apply_control, cx));

        let status = match self.data_source.validation_error() {
            Some(error) => format!("配置有误：{error}"),
            None if dirty => "修改尚未保存。".to_owned(),
            None => format!("当前数据源：{}", self.source.location()),
        };

        let extra = vec![
            self.info_card_with_status("数据源状态", &status, cx),
            self.info_card(
                "远端与本地",
                "远端文件只读取 text 和 tags；使用次数与置顶状态仍保存在本机。启动时先显示本地缓存，网络恢复后点主窗口刷新按钮即可更新。",
                cx,
            ),
            self.info_card(
                "TOKEN 说明",
                "Gitea / Gitee / GitHub / GitLab 的私有仓库需要 TOKEN；公开仓库可以留空。TOKEN 以明文保存在本机 settings.yaml，不会显示在关于页或日志里。",
                cx,
            ),
        ];
        self.page_layout(SettingsPage::DataSource, rows, extra, cx)
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();

        let control = self.bool_switch(
            "preview-hover-preview",
            self.settings.hover_preview,
            Self::set_hover_preview,
            cx,
        );
        rows.push(self.setting_row(meta("hover_preview"), control, cx));

        let delays = [
            (0_u64, "0 秒"),
            (100, "0.1 秒"),
            (200, "0.2 秒"),
            (300, "0.3 秒"),
            (400, "0.4 秒"),
        ];
        let control = self.segmented(
            "preview-delay",
            &delays,
            self.settings.hover_preview_delay_ms,
            Self::set_hover_preview_delay,
            cx,
        );
        rows.push(self.setting_row(meta("hover_preview_delay_ms"), control, cx));

        let lines = [(2_usize, "2 行"), (3, "3 行"), (4, "4 行"), (5, "5 行")];
        let control = self.segmented(
            "preview-lines",
            &lines,
            self.settings.max_text_lines,
            Self::set_max_text_lines,
            cx,
        );
        rows.push(self.setting_row(meta("max_text_lines"), control, cx));

        let extra = vec![self.info_card(
            "悬停预览",
            "只有超出卡片行数、未完整显示的内容才会弹出预览；鼠标滚轮滚动时预览会自动收起。",
            cx,
        )];
        self.page_layout(SettingsPage::Preview, rows, extra, cx)
    }

    fn render_appearance(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();

        let control = self.theme_picker(cx);
        rows.push(self.setting_row(meta("theme"), control, cx));

        let radii = [
            (0.0_f32, "直角"),
            (4.0, "小"),
            (6.0, "中"),
            (10.0, "大"),
        ];
        let control = self.segmented(
            "appearance-radius",
            &radii,
            self.settings.card_radius,
            Self::set_card_radius,
            cx,
        );
        rows.push(self.setting_row(meta("card_radius"), control, cx));

        let width = self.settings.tag_sidebar_width;
        let control = h_flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("appearance-sidebar-width-decrease")
                    .xsmall()
                    .ghost()
                    .label("−")
                    .tooltip("收窄标签栏")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let value = (this.settings.tag_sidebar_width
                            - settings::TAG_SIDEBAR_WIDTH_STEP)
                            .max(settings::TAG_SIDEBAR_WIDTH_MIN);
                        if value != this.settings.tag_sidebar_width {
                            this.set_tag_sidebar_width(value, window, cx);
                        }
                    })),
            )
            .child(
                div()
                    .w(px(56.0))
                    .text_center()
                    .text_sm()
                    .child(format!("{width:.0} px")),
            )
            .child(
                Button::new("appearance-sidebar-width-increase")
                    .xsmall()
                    .ghost()
                    .label("+")
                    .tooltip("加宽标签栏")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let value = (this.settings.tag_sidebar_width
                            + settings::TAG_SIDEBAR_WIDTH_STEP)
                            .min(settings::TAG_SIDEBAR_WIDTH_MAX);
                        if value != this.settings.tag_sidebar_width {
                            this.set_tag_sidebar_width(value, window, cx);
                        }
                    })),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("tag_sidebar_width"), control, cx));

        let control = self.bool_switch(
            "appearance-smooth-scroll",
            self.settings.smooth_scroll,
            Self::set_smooth_scroll,
            cx,
        );
        rows.push(self.setting_row(meta("smooth_scroll"), control, cx));

        let extra = vec![self.info_card(
            "主窗口标签栏宽度",
            "窗口较窄时会优先保证右侧卡片可读，标签栏自动收窄；拉宽窗口后恢复设定宽度。",
            cx,
        )];
        self.page_layout(SettingsPage::Appearance, rows, extra, cx)
    }

    fn render_shortcuts(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        let recording = self.recording_hotkey;
        let hotkey_label = if recording {
            "请按下组合键…".to_owned()
        } else {
            self.settings.hotkey.label()
        };
        let control = v_flex()
            .items_end()
            .gap_1()
            .child(div().text_sm().font_medium().child(hotkey_label))
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("record-hotkey")
                            .xsmall()
                            .when(recording, |button| button.primary())
                            .when(!recording, |button| button.ghost())
                            .label(if recording { "取消" } else { "录制" })
                            .on_click(cx.listener(Self::toggle_recording_hotkey)),
                    )
                    .child(
                        Button::new("default-hotkey")
                            .ghost()
                            .xsmall()
                            .label("默认")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.recording_hotkey = false;
                                this.set_hotkey(HotkeyChoice::default(), window, cx);
                                this.search.focus_handle(cx).focus(window, cx);
                            })),
                    ),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("hotkey"), control, cx));

        let hotkey_state = hotkey::state(cx);
        let status = match (&hotkey_state.label, &hotkey_state.error) {
            (Some(label), _) => format!("当前生效：{label}"),
            (None, Some(error)) => format!("注册失败：{error}"),
            (None, None) => "当前没有可用的全局快捷键".to_owned(),
        };

        let mut shortcut_rows = vec![
            ("Ctrl+F", "聚焦搜索框"),
            ("Ctrl+,", "打开设置"),
            ("Esc", "清空搜索 / 隐藏窗口"),
        ];
        if self.settings.enter_pastes_first {
            shortcut_rows.push(("Enter", "粘贴第一条匹配记录"));
        }

        let fixed = v_flex()
            .id("setting-fixed_shortcuts")
            .w_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .when(self.highlight == Some("fixed_shortcuts"), |this| {
                this.bg(cx.theme().accent)
            })
            .overflow_hidden()
            .children(shortcut_rows.into_iter().map(|(keys, action)| {
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_sm().child(action))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(keys),
                    )
                    .into_any_element()
            }));

        let extra = vec![
            self.info_card_with_status("全局快捷键状态", &status, cx),
            self.info_card("主窗口快捷键", "这些快捷键在主窗口内固定生效。", cx),
            fixed.into_any_element(),
        ];
        self.page_layout(SettingsPage::Shortcuts, rows, extra, cx)
    }

    fn info_card_with_status(
        &self,
        title: &'static str,
        status: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                    .child(status.to_owned()),
            )
            .into_any_element()
    }

    fn render_quick_paste(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();

        let click_actions: Vec<_> = ClickAction::ALL
            .into_iter()
            .map(|action| (action, action.label()))
            .collect();
        let control = self.segmented(
            "quick-paste-click",
            &click_actions,
            self.settings.click_action,
            Self::set_click_action,
            cx,
        );
        rows.push(self.setting_row(meta("click_action"), control, cx));

        let paste_actions: Vec<_> = PasteAction::ALL
            .into_iter()
            .map(|action| (action, action.label()))
            .collect();
        let control = self.segmented(
            "quick-paste-action",
            &paste_actions,
            self.settings.paste_action,
            Self::set_paste_action,
            cx,
        );
        rows.push(self.setting_row(meta("paste_action"), control, cx));

        let control = self.bool_switch(
            "quick-paste-track-usage",
            self.settings.track_usage,
            Self::set_track_usage,
            cx,
        );
        rows.push(self.setting_row(meta("track_usage"), control, cx));

        let control = self.bool_switch(
            "quick-paste-clear-search",
            self.settings.clear_search_after_paste,
            Self::set_clear_search_after_paste,
            cx,
        );
        rows.push(self.setting_row(meta("clear_search_after_paste"), control, cx));

        let control = self.bool_switch(
            "quick-paste-enter-first",
            self.settings.enter_pastes_first,
            Self::set_enter_pastes_first,
            cx,
        );
        rows.push(self.setting_row(meta("enter_pastes_first"), control, cx));

        let extra = vec![self.info_card(
            "置顶与排序",
            "卡片右上角的星标用于置顶 / 取消置顶；其余记录按使用次数从多到少排列。",
            cx,
        )];
        self.page_layout(SettingsPage::QuickPaste, rows, extra, cx)
    }

    fn render_about(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        let muted_foreground = cx.theme().muted_foreground;
        let border = cx.theme().border;

        let version = div()
            .text_sm()
            .child(format!("v{}", env!("CARGO_PKG_VERSION")))
            .into_any_element();
        rows.push(self.setting_row(meta("about_version"), version, cx));

        let data_path = self.data_path.clone();
        let data_control = h_flex()
            .items_center()
            .gap_2()
            .max_w(px(280.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_xs()
                    .text_color(muted_foreground)
                    .child(self.data_path.display().to_string()),
            )
            .child(
                Button::new("about-open-data")
                    .ghost()
                    .xsmall()
                    .label("打开")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reveal_path(data_path.clone(), cx)
                    })),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("about_data"), data_control, cx));

        let source = self.source.clone();
        let source_action = match &source {
            ContentSource::Local(path) => {
                let path = path.clone();
                Button::new("about-open-source")
                    .ghost()
                    .xsmall()
                    .label("打开")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reveal_path(path.clone(), cx)
                    }))
                    .into_any_element()
            }
            ContentSource::Remote { .. } => {
                let url = source.public_url().unwrap_or_default();
                Button::new("about-open-source")
                    .ghost()
                    .xsmall()
                    .label("打开")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_url(url.clone(), cx)
                    }))
                    .into_any_element()
            }
        };
        let source_control = h_flex()
            .items_center()
            .gap_2()
            .max_w(px(280.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_xs()
                    .text_color(muted_foreground)
                    .child(source.location()),
            )
            .child(source_action)
            .into_any_element();
        rows.push(self.setting_row(meta("about_source"), source_control, cx));

        let log_path = logging::path().map(|path| path.to_path_buf());
        let log_control = if let Some(log_path) = log_path {
            let display_path = log_path.display().to_string();
            let reveal_path = log_path;
            h_flex()
                .items_center()
                .gap_2()
                .max_w(px(280.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_xs()
                        .text_color(muted_foreground)
                        .child(display_path),
                )
                .child(
                    Button::new("about-open-log")
                        .ghost()
                        .xsmall()
                        .label("打开")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reveal_path(reveal_path.clone(), cx)
                        })),
                )
                .into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(muted_foreground)
                .child("日志尚未初始化")
                .into_any_element()
        };
        rows.push(self.setting_row(meta("about_log"), log_control, cx));

        let hotkey_state = hotkey::state(cx);
        let hotkey_label = hotkey_state
            .label
            .clone()
            .unwrap_or_else(|| "未注册".into());
        let hotkey_control = div()
            .text_sm()
            .child(hotkey_label)
            .into_any_element();
        rows.push(self.setting_row(meta("about_hotkey"), hotkey_control, cx));

        let homepage_control = h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(muted_foreground)
                    .child("github.com/g-ai-002/quick-paste"),
            )
            .child(
                Button::new("about-open-homepage")
                    .ghost()
                    .xsmall()
                    .label("打开")
                    .on_click(cx.listener(|this, _, _, cx| this.open_homepage(cx))),
            )
            .into_any_element();
        rows.push(self.setting_row(meta("about_homepage"), homepage_control, cx));

        let license_control = div().text_sm().child("MIT").into_any_element();
        rows.push(self.setting_row(meta("about_license"), license_control, cx));

        let brand_card = h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .rounded(px(8.0))
            .border_1()
            .border_color(border)
            .bg(cx.theme().title_bar)
            .p_3()
            .child(brand::logo(44.0))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_lg().font_semibold().child(brand::NAME))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted_foreground)
                            .child(
                                "把常用文本存成备忘录，双击即可粘贴回刚才的输入框。所有数据都保存在本机。",
                            ),
                    ),
            )
            .into_any_element();
        let extra = vec![brand_card];
        self.page_layout(SettingsPage::About, rows, extra, cx)
    }

    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let pages = SettingsPage::ALL.into_iter().map(|page| {
            let active = self.active_page == page;
            let icon_color = if active {
                theme.secondary_foreground
            } else {
                theme.sidebar_foreground
            };
            div()
                .id(SharedString::from(format!("settings-nav-{}", page.id())))
                .w_full()
                .h(px(34.0))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .rounded(px(6.0))
                .text_sm()
                .cursor_pointer()
                .when(active, |this| {
                    this.bg(theme.secondary).text_color(theme.secondary_foreground)
                })
                .when(!active, |this| {
                    this.text_color(theme.sidebar_foreground).hover(|style| {
                        style
                            .bg(theme.sidebar_accent)
                            .text_color(theme.sidebar_accent_foreground)
                    })
                })
                .on_click(
                    cx.listener(move |this, _, window, cx| this.select_page(page, window, cx)),
                )
                .child(
                    Icon::new(page.icon_name())
                        .small()
                        .text_color(icon_color),
                )
                .child(page.title())
                .into_any_element()
        });

        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .gap_3()
            .p_3()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .child(
                Input::new(&self.search)
                    .small()
                    .w_full()
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(if self.query.trim().is_empty() {
                        "设置".to_owned()
                    } else {
                        format!("搜索 “{}”", self.query.trim())
                    }),
            )
            .child(v_flex().w_full().gap_1().children(pages))
            .child(div().flex_1())
            .child(
                v_flex()
                    .w_full()
                    .border_t_1()
                    .border_color(theme.border)
                    .pt_3()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .child(brand::logo(32.0))
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(div().text_sm().font_semibold().child(brand::NAME))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_search_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = matching_meta(&self.query);
        let theme = cx.theme();
        let count = entries.len();

        let mut page = v_flex()
            .id("settings-search-results")
            .w_full()
            .gap_4()
            .p_5()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_lg().font_semibold().child("搜索结果"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(if count == 0 {
                                "没有匹配的设置项".to_owned()
                            } else {
                                format!("找到 {count} 个设置项")
                            }),
                    ),
            );

        if entries.is_empty() {
            page = page.child(
                v_flex()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py(px(48.0))
                    .child(
                        Icon::new(IconName::Search)
                            .large()
                            .text_color(theme.muted_foreground),
                    )
                    .child(div().text_sm().child("没有匹配的设置项"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("换个关键词试试"),
                    ),
            );
        } else {
            let rows = entries.into_iter().map(|meta| {
                let meta = *meta;
                h_flex()
                    .id(SharedString::from(format!("search-result-{}", meta.id)))
                    .w_full()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.accent))
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.select_search_result(&meta, window, cx)
                        }),
                    )
                    .child(
                        Icon::new(meta.page.icon_name())
                            .small()
                            .text_color(theme.muted_foreground),
                    )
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
                                    .truncate()
                                    .child(meta.description),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.primary)
                                    .child(format!(
                                        "{} · {}",
                                        meta.page.title(),
                                        meta.page.description()
                                    )),
                            ),
                    )
                    .into_any_element()
            });

            page = page.child(
                v_flex()
                    .w_full()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .overflow_hidden()
                    .children(rows),
            );
        }

        page.into_any_element()
    }

    pub(super) fn render_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted;
        let border = cx.theme().border;
        let danger = cx.theme().danger;
        let content = if !self.query.trim().is_empty() {
            self.render_search_results(cx)
        } else {
            match self.active_page {
                SettingsPage::General => self.render_general(cx),
                SettingsPage::DataSource => self.render_data_source(cx),
                SettingsPage::Preview => self.render_preview(cx),
                SettingsPage::Appearance => self.render_appearance(cx),
                SettingsPage::Shortcuts => self.render_shortcuts(cx),
                SettingsPage::QuickPaste => self.render_quick_paste(cx),
                SettingsPage::About => self.render_about(cx),
            }
        };

        v_flex()
            .id("settings-content-scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .bg(muted)
            .children(self.notice.clone().map(|notice| {
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .px_5()
                    .py_3()
                    .border_b_1()
                    .border_color(border)
                    .bg(danger.opacity(0.12))
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(danger))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(danger)
                            .child(notice),
                    )
            }))
            .child(content)
            .into_any_element()
    }
}
