use super::*;

impl MemoApp {
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;

        v_flex()
            .w_full()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .w_full()
                    .h(px(12.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                h_flex()
                    .w_full()
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_2()
                            .pl(px(12.0))
                            .pr(px(12.0))
                            .self_stretch()
                            .window_control_area(WindowControlArea::Drag)
                            .child(brand::logo(24.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .child(brand::NAME),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Input::new(&self.search)
                                    .cleanable(true)
                                    .prefix(Icon::new(IconName::Search).small()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(12.0))
                            .self_stretch()
                            .window_control_area(WindowControlArea::Drag),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(12.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .into_any_element()
    }

    pub(super) fn render_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let mut items = Vec::with_capacity(self.tags.len() + 1);
        items.push(self.render_tag_item(None, "全部", cx));
        for tag in &self.tags {
            items.push(self.render_tag_item(Some(tag.clone()), tag, cx));
        }

        let window_width = f32::from(window.bounds().size.width);
        let width = Self::sidebar_width(window_width, &self.settings);
        let theme = cx.theme();
        v_flex()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .child(
                v_flex()
                    .id("tag-list-scroll")
                    .min_h_0()
                    .w_full()
                    .gap_1()
                    .p_2()
                    .overflow_y_scroll()
                    .children(items),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .ml(px(8.0))
                    .window_control_area(WindowControlArea::Drag),
            )
            .into_any_element()
    }

    fn render_tag_item(
        &self,
        tag: Option<String>,
        label: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.active_tag == tag;
        let (selected_bg, selected_fg, sidebar_fg, hover_bg, hover_fg) = {
            let theme = cx.theme();
            (
                theme.secondary,
                theme.secondary_foreground,
                theme.muted_foreground,
                theme.sidebar_accent,
                theme.sidebar_accent_foreground,
            )
        };
        let id = match &tag {
            Some(tag) => SharedString::from(format!("tag-item-{tag}")),
            None => SharedString::from("tag-item-all"),
        };
        let label: SharedString = match &tag {
            Some(tag) => format!("#{tag}").into(),
            None => label.to_owned().into(),
        };

        h_flex()
            .id(id)
            .w_full()
            .h(px(TAG_ROW_HEIGHT))
            .flex_shrink_0()
            .items_center()
            .px_2()
            .rounded(px(6.0))
            .text_xs()
            .cursor_pointer()
            .when(selected, |this| {
                this.bg(selected_bg).text_color(selected_fg)
            })
            .when(!selected, |this| {
                this.text_color(sidebar_fg).hover(move |this| {
                    this.bg(hover_bg).text_color(hover_fg)
                })
            })
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.select_tag(tag.clone(), cx);
            }))
            .child(div().w_full().min_w_0().truncate().child(label))
            .into_any_element()
    }

    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        // 右侧列表在横排容器里：flex_1 只分配宽度，高度必须显式撑满，否则会塌缩。
        if self.filtered.is_empty() {
            let content = if self.memos.is_empty() {
                let hint = if self.source.is_remote() {
                    "在远端 memos.yaml 中添加记录，再点「重新加载」"
                } else {
                    "在数据源 memos.yaml 中添加记录，再点「重新加载」"
                };
                render_empty_state(IconName::FileText, "还没有备忘录", hint, cx)
            } else {
                render_empty_state(
                    IconName::Search,
                    "没有匹配的备忘录",
                    "换个关键词或标签试试",
                    cx,
                )
            };
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .w_full()
                .h_full()
                .child(content)
                .into_any_element();
        }

        let filtered = self.filtered.clone();
        let list = v_virtual_list(
            cx.entity(),
            "memo-list",
            self.row_sizes.clone(),
            move |this, range, _window, cx| {
                range
                    .filter_map(|index| {
                        filtered
                            .get(index)
                            .copied()
                            .map(|memo_index| this.render_row(memo_index, cx))
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.list_scroll)
        .overflow_hidden()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .w_full();

        let scroll_height: f32 = self
            .filtered
            .iter()
            .filter_map(|index| self.memos.get(*index))
            .map(|memo| Self::row_height(memo, &self.settings, self.line_units))
            .sum();
        let scroll_size = size(px(0.0), px(scroll_height));

        div()
            .id("memo-list-scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .w_full()
            .h_full()
            .overflow_hidden()
            .pt_2()
            .on_scroll(cx.listener(Self::on_list_scroll))
            .child(list)
            .child(Scrollbar::vertical(&self.list_scroll).scroll_size(scroll_size))
            .into_any_element()
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(memo) = self.memos.get(index) else {
            return div().into_any_element();
        };

        let text = SharedString::from(memo.text.clone());
        let description: Option<SharedString> = (!memo.description.is_empty())
            .then(|| SharedString::from(memo.description.clone()));
        let tags: Option<SharedString> = if memo.tags.is_empty() {
            None
        } else {
            Some(SharedString::from(
                memo.tags
                    .iter()
                    .map(|tag| format!("#{tag}"))
                    .collect::<Vec<_>>()
                    .join("  "),
            ))
        };
        let footer_text = match (description, tags) {
            (Some(description), Some(tags)) => Some(SharedString::from(format!(
                "{}  {}",
                description.as_ref(),
                tags.as_ref()
            ))),
            (Some(description), None) => Some(description),
            (None, Some(tags)) => Some(tags),
            (None, None) => None,
        };
        let max_lines = self.settings.max_text_lines;
        let line_count =
            memo::display_line_count(text.as_ref(), max_lines, self.line_units);
        let pinned = memo.is_pinned;
        let row_height = Self::row_height(memo, &self.settings, self.line_units);
        let card_height = row_height - ROW_GAP;
        let card_radius = self.settings.card_radius;
        let click_action = self.settings.click_action;

        let scrolling = self.smooth_scroll.is_active();
        let hovered = !scrolling && self.hovered == Some(index);
        let card_bg = cx.theme().background;
        let primary = cx.theme().primary;
        let pin_hover_bg = cx.theme().muted;
        let muted_foreground = cx.theme().muted_foreground;

        let card = v_flex()
            .id(("memo-card", index))
            .relative()
            .w_full()
            .h(px(card_height))
            .gap(px(ROW_TEXT_FOOTER_GAP))
            .overflow_hidden()
            .rounded(px(card_radius))
            .bg(card_bg)
            .px(px(ROW_PADDING_X))
            .pt(px(ROW_PADDING_TOP))
            .pb(px(if footer_text.is_some() {
                ROW_PADDING_BOTTOM
            } else {
                ROW_PADDING_TOP
            }))
            .when(hovered, |this| this.shadow_sm())
            .on_hover(cx.listener(move |this, is_hovered: &bool, window, cx| {
                let next = if *is_hovered {
                    Some(index)
                } else if this.hovered == Some(index) {
                    None
                } else {
                    return;
                };
                if this.hovered != next {
                    this.hovered = next;
                    if this.smooth_scroll.is_active() {
                        this.cancel_preview(cx);
                    } else if next.is_some() {
                        this.schedule_preview(index, window, cx);
                    } else {
                        this.cancel_preview(cx);
                    }
                    if !this.smooth_scroll.is_active() {
                        cx.notify();
                    }
                }
            }))
            .cursor_pointer()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let should_paste = match click_action {
                    settings::ClickAction::DoubleClick => event.click_count() == 2,
                    settings::ClickAction::SingleClick => event.click_count() >= 1,
                };
                if should_paste {
                    this.paste_index(index, window, cx);
                }
            }))
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .h(px(line_count as f32 * ROW_LINE_HEIGHT))
                    .overflow_hidden()
                    .pr(px(ROW_TEXT_RIGHT))
                    .text_sm()
                    .line_height(px(ROW_LINE_HEIGHT))
                    .line_clamp(line_count)
                    .child(text),
            )
            .children(footer_text.map(|footer_text| {
                div()
                    .w_full()
                    .min_w_0()
                    .h(px(ROW_FOOTER_HEIGHT))
                    .truncate()
                    .text_size(px(ROW_FOOTER_FONT_SIZE))
                    .line_height(px(ROW_FOOTER_HEIGHT))
                    .text_color(muted_foreground)
                    .child(footer_text)
            }))
            .children((pinned || hovered).then(|| {
                div()
                    .id(("memo-pin", index))
                    .absolute()
                    .top(px(PIN_INSET))
                    .right(px(PIN_INSET))
                    .w(px(PIN_SIZE))
                    .h(px(PIN_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |this| this.bg(pin_hover_bg))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        cx.stop_propagation();
                        this.toggle_pin(index, cx);
                    }))
                    .child(
                        Icon::new(if pinned {
                            IconName::StarFill
                        } else {
                            IconName::Star
                        })
                        .with_size(ComponentSize::Medium)
                        .text_color(primary),
                    )
            }));

        v_flex()
            .id(("memo-row", index))
            .w_full()
            .h(px(row_height))
            .px(px(ROW_MARGIN_X))
            .pb(px(ROW_GAP))
            .child(card)
            .into_any_element()
    }

    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted_foreground = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let danger = cx.theme().danger;
        let hotkey = hotkey::state(cx);
        let click_hint = match self.settings.click_action {
            settings::ClickAction::DoubleClick => "双击粘贴",
            settings::ClickAction::SingleClick => "单击粘贴",
        };
        let source_label = match self.source.kind() {
            source::SourceKind::Local => "本地",
            source::SourceKind::Gitea => "Gitea",
            source::SourceKind::Gitee => "Gitee",
            source::SourceKind::GitHub => "GitHub",
            source::SourceKind::GitLab => "GitLab",
        };

        let hint: String = match (&hotkey.label, &hotkey.error) {
            (Some(label), _) => {
                format!("数据源：{source_label} · {click_hint} · {label} 显示/隐藏")
            }
            (None, Some(error)) => format!("数据源：{source_label} · {click_hint} · {error}"),
            (None, None) => format!("数据源：{source_label} · {click_hint}"),
        };
        let hint: SharedString = if self.loading {
            format!("{hint} · 正在加载数据源…").into()
        } else {
            hint.into()
        };

        v_flex()
            .w_full()
            .gap_2()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(border)
            .children(self.notice.clone().map(|notice| {
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(danger))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(danger)
                            .child(notice),
                    )
            }))
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted_foreground)
                            .window_control_area(WindowControlArea::Drag)
                            .child(hint),
                    )
                    .child(
                        Button::new("reload-memos")
                            .ghost()
                            .small()
                            .icon(IconName::RefreshCw)
                            .tooltip("重新加载备忘录")
                            .on_click(cx.listener(Self::reload_clicked)),
                    )
                    .child(
                        Button::new("open-data")
                            .ghost()
                            .small()
                            .icon(IconName::FolderOpen)
                            .tooltip("打开数据文件")
                            .on_click(cx.listener(Self::open_data_file)),
                    )
                    .child(
                        Button::new("open-settings")
                            .ghost()
                            .small()
                            .icon(IconName::Settings)
                            .tooltip("设置")
                            .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                    )
                    .child(
                        Button::new("quit-app")
                            .ghost()
                            .small()
                            .label("退出")
                            .on_click(cx.listener(Self::quit)),
                    ),
            )
            .into_any_element()
    }
}
