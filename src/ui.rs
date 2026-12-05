mod smooth_scroll;
mod render;

use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, ClipboardItem, Context, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, Render, ScrollEvent, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, WindowControlArea, div,
    point, px, size,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _, Size as ComponentSize, StyledExt as _,
        VirtualListScrollHandle, WindowExt as _,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        scroll::Scrollbar,
        v_flex, v_virtual_list,
    },
    prelude::FluentBuilder as _,
};

use self::smooth_scroll::SmoothScroll;
use crate::{
    brand, hotkey, logging, memo, paste, preview, settings, settings_window, source,
};

const ROW_LINE_HEIGHT: f32 = 22.0;
const ROW_FOOTER_HEIGHT: f32 = 16.0;
const ROW_FOOTER_FONT_SIZE: f32 = 11.0;
const ROW_MARGIN_X: f32 = 8.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_PADDING_TOP: f32 = 12.0;
// 有备注/标签时底部收紧以突出正文；纯正文卡片上下留白保持一致。
const ROW_PADDING_BOTTOM: f32 = 6.0;
// 正文与备注/标签行之间留出和卡片顶部相同的间距。
const ROW_TEXT_FOOTER_GAP: f32 = ROW_PADDING_TOP;
const ROW_GAP: f32 = 8.0;
const PIN_SIZE: f32 = 28.0;
const PIN_INSET: f32 = 6.0;
const ROW_TEXT_RIGHT: f32 = PIN_SIZE + PIN_INSET + 6.0;
const TAG_ROW_HEIGHT: f32 = 30.0;
// 卡片正文按实际可用宽度估算换行；列表再窄会让估算失准，因此标签栏不能挤占到这里以下。
const MIN_MEMO_LIST_WIDTH: f32 = 410.0;
/// 窗口尺寸变化后延迟保存设置，避免拖拽过程中高频写盘。
const WINDOW_SIZE_SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
/// 使用次数/置顶等本地状态变更后的防抖写盘间隔；粘贴路径不等这次写盘。
const STATE_SAVE_DEBOUNCE: Duration = Duration::from_millis(2000);

pub struct MemoApp {
    source: source::ContentSource,
    data_source: source::DataSourceConfig,
    data_path: PathBuf,
    memos: Vec<memo::Memo>,
    /// 与 `memos` 同序的行展示缓存；渲染路径只做 `SharedString` 廉价克隆。
    row_displays: Vec<RowDisplay>,
    search_index: memo::SearchIndex,
    tags: Vec<String>,
    /// 与 `tags` 同序的侧栏文案缓存（显示标签、元素 id），避免每帧 format!。
    sidebar_entries: Rc<Vec<(SharedString, SharedString)>>,
    active_tag: Option<String>,
    settings: settings::Settings,
    filtered: Rc<Vec<usize>>,
    row_sizes: Rc<Vec<Size<Pixels>>>,
    line_units: usize,
    list_scroll: VirtualListScrollHandle,
    smooth_scroll: SmoothScroll,
    search: Entity<InputState>,
    focus_handle: FocusHandle,
    filter: String,
    hovered: Option<usize>,
    notice: Option<SharedString>,
    window_active: bool,
    suppress_blur_until: Option<Instant>,
    preview_generation: u64,
    loading: bool,
    pending_reload: bool,
    load_generation: u64,
    load_date: Option<chrono::NaiveDate>,
    pending_window_size: Option<(f32, f32)>,
    last_window_size: Option<(f32, f32)>,
    size_commit_scheduled: bool,
    state_save_pending: bool,
    state_save_scheduled: bool,
    settings_version: u64,
    scroll_height: f32,
    /// 底部状态文案与其依赖项快照；依赖不变时不再每帧 format!。
    footer_hint: SharedString,
    footer_hint_key: FooterHintKey,
    _subscriptions: Vec<Subscription>,
}

/// 与 `memos` 同序的行展示内容；只在备忘录列表变化时重建一次。
#[derive(Clone)]
struct RowDisplay {
    text: SharedString,
    /// 备注与标签合并后的底部行文本；两者都没有时为 `None`。
    footer: Option<SharedString>,
}

/// 底部状态文案的全部依赖项；比较相等即可复用上一次的文案。
#[derive(Default, PartialEq)]
struct FooterHintKey {
    source: &'static str,
    click: &'static str,
    hotkey_label: Option<SharedString>,
    hotkey_error: Option<SharedString>,
    loading: bool,
}

impl MemoApp {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        data_source: source::DataSourceConfig,
        data_path: PathBuf,
    ) -> Self {
        let app_settings = settings::current(cx);
        let content_source = source::ContentSource::resolve(&data_source, &data_path);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索备忘录…"));
        let focus_handle = cx.focus_handle();

        let subscription = cx.subscribe_in(
            &search,
            window,
            |this, state, event, window, cx| match event {
                InputEvent::Change => {
                    this.filter = state.read(cx).value().to_string();
                    this.refresh_filter();
                    this.scroll_to_top();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if !this.settings.enter_pastes_first {
                        return;
                    }
                    this.filter = state.read(cx).value().to_string();
                    this.refresh_filter();
                    if let Some(index) = this.filtered.first().copied() {
                        this.paste_index(index, window, cx);
                    }
                }
                _ => {}
            },
        );

        let mut notice: Option<SharedString> = None;
        let mut loading = false;
        let mut pending_reload = false;
        let mut load_date = None;
        let memos = if content_source.is_remote() {
            pending_reload = true;
            loading = true;
            match memo::load(&data_path) {
                Ok(mut cached) => {
                    memo::sort_for_display(&mut cached);
                    cached
                }
                Err(error) if data_path.exists() => {
                    logging::write(format!("启动时读取本地缓存失败：{error}"));
                    notice = Some(format!("无法读取本地缓存：{error}").into());
                    Vec::new()
                }
                Err(_) => Vec::new(),
            }
        } else {
            match source::load_merged(&content_source, &data_source, &data_path) {
                Ok(memos) => {
                    load_date = Some(Self::today());
                    if let Err(error) = memo::save_if_changed(&data_path, &memos) {
                        logging::write(format!("启动时写入本地状态失败：{error}"));
                        notice = Some(format!("无法写入数据文件：{error}").into());
                    }
                    memos
                }
                Err(error) => {
                    logging::write(format!("启动时读取备忘录失败：{error}"));
                    let mut cached = memo::load(&data_path).unwrap_or_default();
                    if cached.is_empty() {
                        notice = Some(format!("无法读取备忘录：{error}").into());
                    } else {
                        memo::sort_for_display(&mut cached);
                        notice = Some(
                            format!("无法读取备忘录：{error}；已显示本地缓存").into(),
                        );
                    }
                    cached
                }
            }
        };
        if content_source.is_remote() && notice.is_none() {
            notice = Some("正在加载远端数据源…".into());
        }
        let line_units =
            Self::line_units_for_window(app_settings.window_width, &app_settings);
        let tags = memo::sorted_tags(&memos);
        let row_displays = Self::build_row_displays(&memos);
        let sidebar_entries = Self::build_sidebar_entries(&tags);
        let search_index = memo::SearchIndex::build(&memos);
        let filtered = Rc::new(search_index.matching_indices(""));
        let row_sizes = Rc::new(Self::compute_row_sizes(
            &memos,
            filtered.as_slice(),
            &app_settings,
            line_units,
        ));
        let scroll_height =
            Self::compute_scroll_height(&memos, filtered.as_slice(), &app_settings, line_units);

        window.on_window_should_close(cx, |window, cx| {
            save_window_size(window, cx);
            preview::hide(cx);
            paste::hide_window(window);
            false
        });

        let activation_subscription = cx.observe_window_activation(window, |this, window, cx| {
            let active = window.is_window_active();
            let was_active = this.window_active;
            this.window_active = active;
            if was_active && !active {
                this.remember_window_size(window);
                this.commit_window_size(cx);
                this.cancel_preview(cx);
                let suppress = this
                    .suppress_blur_until
                    .is_some_and(|until| Instant::now() < until);
                if suppress {
                    this.suppress_blur_until = None;
                    this.window_active = true;
                } else if this.settings.auto_hide_on_blur {
                    this.cancel_preview(cx);
                    paste::hide_window(window);
                }
            }
            cx.notify();
        });
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, cx| {
            this.on_window_resized(window, cx);
        });
        let appearance_subscription = cx.observe_window_appearance(window, |_, _window, cx| {
            if settings::current(cx).theme == "system" {
                gpui_kit::component::Theme::sync_system_appearance(None, cx);
            }
        });

        let app = Self {
            source: content_source,
            data_source,
            data_path,
            memos,
            row_displays,
            search_index,
            tags,
            sidebar_entries,
            active_tag: None,
            settings: app_settings,
            filtered,
            row_sizes,
            line_units,
            list_scroll: VirtualListScrollHandle::new(),
            smooth_scroll: SmoothScroll::default(),
            search,
            focus_handle,
            filter: String::new(),
            hovered: None,
            notice,
            window_active: window.is_window_active(),
            suppress_blur_until: None,
            preview_generation: 0,
            loading,
            pending_reload,
            load_generation: 0,
            load_date,
            pending_window_size: None,
            last_window_size: None,
            size_commit_scheduled: false,
            state_save_pending: false,
            state_save_scheduled: false,
            settings_version: settings::version(cx),
            scroll_height,
            footer_hint: SharedString::from(String::new()),
            footer_hint_key: FooterHintKey::default(),
            _subscriptions: vec![
                subscription,
                activation_subscription,
                bounds_subscription,
                appearance_subscription,
            ],
        };
        if let Some(hwnd) = paste::window_hwnd(window) {
            paste::set_main_window(hwnd);
        }
        app.focus_handle.focus(window, cx);
        app
    }

    pub fn on_hotkey(&mut self, cx: &mut Context<Self>) {
        if paste::is_main_window_foreground() {
            self.commit_window_size(cx);
            self.window_active = false;
            self.cancel_preview(cx);
            paste::hide_main_window();
        } else {
            self.on_show_request(cx);
        }
    }

    pub fn on_show_request(&mut self, cx: &mut Context<Self>) {
        self.commit_window_size(cx);
        self.cancel_preview(cx);
        self.sync_settings(cx);
        if self.settings.theme == "system" {
            gpui_kit::component::Theme::sync_system_appearance(None, cx);
        }
        if self.settings.show_on_cursor_display {
            Self::schedule_show_on_cursor_display(cx);
        } else {
            paste::show_main_window();
        }
        self.window_active = true;
        self.suppress_blur_until = None;
        if self.load_date != Some(Self::today()) {
            self.reload(cx);
        }
        cx.notify();
    }

    fn schedule_show_on_cursor_display(cx: &mut Context<Self>) {
        cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1))
                .await;
            paste::move_main_window_to_cursor_display();
            paste::show_main_window();
        })
        .detach();
    }

    fn schedule_preview(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) {
        // 换到另一张卡片时先收起旧预览，避免旧内容在延迟期间继续停留。
        self.cancel_preview(cx);
        let Some(memo) = self.memos.get(index) else {
            return;
        };
        let text = SharedString::from(memo.text.clone());
        let description = (!memo.description.is_empty())
            .then(|| SharedString::from(memo.description.clone()));
        let tags = if memo.tags.is_empty() {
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
        let footer_threshold = (self.line_units as f32 * 2.0 / 3.0).max(24.0);
        let description_truncated = description.as_ref().is_some_and(|description| {
            memo::text_units(description.as_ref()) > footer_threshold
        });
        let tags_truncated = tags
            .as_ref()
            .is_some_and(|tags| memo::text_units(tags.as_ref()) > footer_threshold);
        let truncated = memo::is_truncated(
            text.as_ref(),
            self.settings.max_text_lines,
            self.line_units,
        );
        if !self.settings.hover_preview
            || !(truncated || description_truncated || tags_truncated)
        {
            self.cancel_preview(cx);
            return;
        }
        let Some((x, y, width, height)) = self.preview_physical_bounds(window, cx) else {
            self.cancel_preview(cx);
            return;
        };

        let content = preview::PreviewContent {
            text,
            description,
            tags,
            usage_count: memo.usage_count,
            pinned: memo.is_pinned,
        };
        let delay = self.settings.hover_preview_delay_ms;
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            let hwnd = weak
                .update(cx, |this, cx| {
                    if this.preview_generation != generation
                        || this.hovered != Some(index)
                        || this.smooth_scroll.is_active()
                    {
                        return None;
                    }
                    preview::prepare(content, cx)
                })
                .ok()
                .flatten();
            if let Some(hwnd) = hwnd {
                preview::show_window(hwnd, x, y, width, height);
            }
        })
        .detach();
    }

    fn cancel_preview(&mut self, cx: &mut Context<Self>) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        preview::hide(cx);
    }

    fn preview_physical_bounds(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<(i32, i32, i32, i32)> {
        let main = window.bounds();
        let center = main.center();
        let displays = cx.displays();
        let display = displays
            .iter()
            .find(|display| display.bounds().contains(&center))
            .cloned()
            .or_else(|| displays.first().cloned())?;
        let work = display.visible_bounds();
        let gap = px(8.0);
        let (width, height) = preview::window_size();
        let width = px(width)
            .min(work.size.width - gap * 2.0)
            .max(px(160.0));
        let height = px(height)
            .min(work.size.height - gap * 2.0)
            .max(px(120.0));
        let work_left = work.origin.x;
        let work_top = work.origin.y;
        let work_right = work_left + work.size.width;
        let work_bottom = work_top + work.size.height;

        let mut x = main.origin.x + main.size.width + gap;
        if x + width > work_right {
            x = main.origin.x - gap - width;
        }
        let max_x = (work_right - width - gap).max(work_left + gap);
        let x = x.max(work_left + gap).min(max_x);
        let max_y = (work_bottom - height - gap).max(work_top + gap);
        let y = (main.origin.y + gap)
            .max(work_top + gap)
            .min(max_y);

        let scale = window.scale_factor();
        Some((
            (f32::from(x) * scale).round() as i32,
            (f32::from(y) * scale).round() as i32,
            (f32::from(width) * scale).round() as i32,
            (f32::from(height) * scale).round() as i32,
        ))
    }

    fn sync_settings(&mut self, cx: &App) {
        // 先比代际号再 clone：渲染每帧都会走到这里，不能每次都复制整个 Settings。
        let version = settings::version(cx);
        if version == self.settings_version {
            return;
        }
        self.settings_version = version;
        let current = settings::current(cx);
        if current != self.settings {
            let layout_changed = current.max_text_lines != self.settings.max_text_lines;
            let source_changed = current.data_source != self.settings.data_source;
            self.settings = current;
            if source_changed {
                self.data_source = self.settings.data_source.clone();
                self.source = source::ContentSource::resolve(&self.data_source, &self.data_path);
                self.load_generation = self.load_generation.wrapping_add(1);
                self.loading = false;
                self.pending_reload = true;
                self.notice = Some(
                    format!(
                        "数据源已切换为 {}，正在重新加载…",
                        self.source.kind().label()
                    )
                    .into(),
                );
            }
            if layout_changed {
                self.refresh_filter();
            }
        }
    }

    fn on_list_scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_preview(cx);
        if !self.settings.smooth_scroll {
            self.smooth_scroll.reset();
            let mut delta = event.delta.pixel_delta(window.line_height());
            if event.modifiers.shift && delta.y == px(0.0) {
                delta.y = delta.x;
            }
            if delta.y == px(0.0) {
                return;
            }
            let current = self.list_scroll.as_ref().offset();
            let max_offset = self.list_scroll.as_ref().max_offset().y;
            let offset = (current.y + delta.y).clamp(-max_offset, px(0.0));
            self.list_scroll
                .as_ref()
                .set_offset(point(current.x, offset));
            self.hovered = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let was_scrolling = self.smooth_scroll.is_active();
        if self
            .smooth_scroll
            .handle_wheel(&self.list_scroll, event, window)
        {
            cx.stop_propagation();
            cx.notify();
        } else if was_scrolling && !self.smooth_scroll.is_active() {
            cx.notify();
        }
    }

    fn reload_clicked(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.reload(cx);
    }

    fn today() -> chrono::NaiveDate {
        chrono::Local::now().date_naive()
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.sync_settings(cx);
        self.start_load(cx);
        cx.notify();
    }

    fn start_load(&mut self, cx: &mut Context<Self>) {
        self.pending_reload = false;
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        self.loading = true;
        if self.source.is_remote() {
            self.notice = Some("正在加载远端数据源…".into());
        }

        let content_source = self.source.clone();
        let data_source = self.data_source.clone();
        let data_path = self.data_path.clone();
        let (sender, receiver) =
            async_channel::unbounded::<Result<Vec<memo::Memo>, String>>();
        std::thread::spawn(move || {
            let result = source::load_merged(&content_source, &data_source, &data_path)
                .map_err(|error| error.to_string());
            let _ = sender.try_send(result);
        });

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let Ok(result) = receiver.recv().await else {
                return;
            };
            let _ = weak.update(cx, |this, cx| this.finish_load(generation, result, cx));
        })
        .detach();
    }

    fn finish_load(
        &mut self,
        generation: u64,
        result: Result<Vec<memo::Memo>, String>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.load_generation {
            return;
        }
        self.loading = false;

        match result {
            Ok(mut memos) => {
                self.load_date = Some(Self::today());
                // 后台读取期间用户可能刚粘贴或置顶，保留界面上的最新状态。
                // 按文本建索引避免逐条线性查找；text 重复时沿用首次出现的记录。
                let local_states: HashMap<&str, &memo::Memo> =
                    self.memos.iter().fold(HashMap::new(), |mut map, current| {
                        map.entry(current.text.as_str()).or_insert(current);
                        map
                    });
                for memo in &mut memos {
                    if let Some(current) = local_states.get(memo.text.as_str()) {
                        memo.usage_count = current.usage_count;
                        memo.is_pinned = current.is_pinned;
                    }
                }
                memo::sort_for_display(&mut memos);

                let save_error = memo::save_if_changed(&self.data_path, &memos).err();
                if let Some(error) = &save_error {
                    logging::write(format!("重新加载后写入本地状态失败：{error}"));
                }

                self.memos = memos;
                self.row_displays = Self::build_row_displays(&self.memos);
                self.search_index = memo::SearchIndex::build(&self.memos);
                self.tags = memo::sorted_tags(&self.memos);
                self.sidebar_entries = Self::build_sidebar_entries(&self.tags);
                let active_tag = self.active_tag.take().and_then(|active| {
                    self.tags
                        .iter()
                        .find(|tag| tag.to_lowercase() == active.to_lowercase())
                        .cloned()
                });
                self.active_tag = active_tag;
                self.notice = save_error.map(|error| {
                    SharedString::from(format!("已重新加载备忘录，但保存数据失败：{error}"))
                });
                self.refresh_filter();
            }
            Err(error) => {
                logging::write(format!("重新加载备忘录失败：{error}"));
                self.notice = Some(format!("加载数据源失败：{error}").into());
            }
        }
        cx.notify();
    }

    fn open_data_file(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = memo::reveal(&self.data_path) {
            self.notice = Some(format!("无法打开数据文件：{error}").into());
            cx.notify();
        }
    }

    fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.suppress_blur_until = Some(Instant::now() + Duration::from_millis(800));
        if let Err(error) =
            settings_window::open(cx, self.source.clone(), self.data_path.clone())
        {
            self.suppress_blur_until = None;
            self.notice = Some(format!("无法打开设置：{error}").into());
            cx.notify();
        }
    }

    /// 记录当前窗口尺寸；返回尺寸相对上次记录是否变化。
    ///
    /// 与设置的一致性交给 `commit_window_size` 判断；这里按「相对上次记录」
    /// 判变化，避免改尺寸后紧跟的窗口移动把待提交的值清掉、之后不再有
    /// resize 事件补交。
    fn remember_window_size(&mut self, window: &Window) -> bool {
        let size = window.bounds().size;
        let width = f32::from(size.width);
        let height = f32::from(size.height);
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return false;
        }
        let changed = self.last_window_size != Some((width, height));
        self.last_window_size = Some((width, height));
        if changed {
            self.pending_window_size = Some((width, height));
        }
        changed
    }

    fn on_window_resized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 尺寸没变（如只移动窗口位置）或已有防抖在途时不重复安排提交；
        // 在途提交总会带上最新的 pending 值。
        if !self.remember_window_size(window) || self.size_commit_scheduled {
            return;
        }
        self.size_commit_scheduled = true;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(WINDOW_SIZE_SAVE_DEBOUNCE)
                .await;
            let _ = weak.update(cx, |this, cx| this.commit_window_size(cx));
        })
        .detach();
    }

    fn commit_window_size(&mut self, cx: &mut Context<Self>) {
        self.size_commit_scheduled = false;
        let Some((width, height)) = self.pending_window_size.take() else {
            return;
        };
        if (width - self.settings.window_width).abs() < 1.0
            && (height - self.settings.window_height).abs() < 1.0
        {
            return;
        }
        let mut next = settings::current(cx);
        next.window_width = width;
        next.window_height = height;
        let next = next.normalized();
        match settings::commit(cx, next.clone()) {
            Ok(()) => self.settings = next,
            Err(error) => logging::write(format!("保存窗口尺寸失败：{error}")),
        }
    }

    fn quit(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_window_size(window);
        self.commit_window_size(cx);
        // 防抖中的使用次数/置顶状态在退出前立刻落盘。
        self.flush_state_save(cx);
        // 后台队列里的设置保存（窗口尺寸等）在退出前同步写一次。
        settings::flush(cx);
        cx.quit();
    }

    fn toggle_pin(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.memos.get_mut(index) else {
            return;
        };
        entry.is_pinned = !entry.is_pinned;
        let pinned = entry.is_pinned;
        // 置顶只改顺序：按排序映射重排索引与展示缓存，不做全量重建。
        let order = memo::sort_for_display_with_order(&mut self.memos);
        self.search_index.reorder(&order);
        self.row_displays = Self::reorder_row_displays(&order, &self.row_displays);
        self.notice = None;
        self.refresh_filter();
        if pinned {
            self.scroll_to_top();
        }
        self.schedule_state_save(cx);
        cx.notify();
    }

    fn paste_index(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.memos.get(index).map(|memo| memo.text.clone()) else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        self.cancel_preview(cx);
        let track_usage = self.settings.track_usage;
        let paste_action = self.settings.paste_action;
        let clear_search = self.settings.clear_search_after_paste;

        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        let copied = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .is_some_and(|value| value == text);
        if !copied {
            self.notice = Some("写入剪贴板失败，请重试".into());
            cx.notify();
            return;
        }

        if track_usage {
            // 记次数只更新内存并打脏标记，写盘走防抖；剪贴板已写入，
            // 簿记失败不该阻塞粘贴。
            self.record_usage(index, cx);
        }

        self.notice = None;

        match paste_action {
            settings::PasteAction::AutoPaste => {
                let (outcome_sender, outcome_receiver) = async_channel::unbounded();
                if !paste::hide_then_paste(window, outcome_sender) {
                    self.notice =
                        Some("已复制到剪贴板；未找到可粘贴的窗口，请手动粘贴".into());
                    cx.notify();
                    return;
                }
                // 粘贴在后台线程完成，失败原因异步回传后再提示。
                let weak = cx.entity().downgrade();
                cx.spawn(async move |_this, cx| {
                    let Ok(outcome) = outcome_receiver.recv().await else {
                        return;
                    };
                    let message = match outcome {
                        paste::PasteOutcome::Pasted => return,
                        paste::PasteOutcome::TargetNotForeground => {
                            "未能把前台交还给目标窗口（可能已关闭，或需要管理员权限）；\
                             已复制到剪贴板，可手动粘贴"
                        }
                        paste::PasteOutcome::ModifiersNotReleased => {
                            "修饰键迟迟未松开，已复制到剪贴板，请手动粘贴"
                        }
                        paste::PasteOutcome::SendInputFailed => {
                            "模拟按键失败，已复制到剪贴板，请手动粘贴"
                        }
                    };
                    let _ = weak.update(cx, |this, cx| {
                        this.notice = Some(message.into());
                        cx.notify();
                    });
                })
                .detach();
            }
            settings::PasteAction::CopyOnly => {
                paste::hide_window(window);
            }
        }

        if clear_search {
            self.clear_search(window, cx);
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.clear();
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.refresh_filter();
    }

    fn record_usage(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.memos.get_mut(index) else {
            return;
        };
        entry.usage_count = entry.usage_count.saturating_add(1);
        // 次数只改排序：按排序映射重排索引与展示缓存，不做全量重建。
        let order = memo::sort_for_display_with_order(&mut self.memos);
        self.search_index.reorder(&order);
        self.row_displays = Self::reorder_row_displays(&order, &self.row_displays);
        self.refresh_filter();
        self.schedule_state_save(cx);
    }

    /// 使用次数/置顶等本地状态变更延迟合并写盘：粘贴路径不再等待
    /// YAML 序列化与 fsync；多次变更在间隔内只落盘一次。
    fn schedule_state_save(&mut self, cx: &mut Context<Self>) {
        self.state_save_pending = true;
        if self.state_save_scheduled {
            return;
        }
        self.state_save_scheduled = true;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            cx.background_executor().timer(STATE_SAVE_DEBOUNCE).await;
            let _ = weak.update(cx, |this, cx| {
                this.state_save_scheduled = false;
                this.flush_state_save(cx);
            });
        })
        .detach();
    }

    /// 立即落盘待写的本地状态（退出时调用）。写入的是当前内存中的
    /// 最新状态，后台加载期间写盘也是安全的（原子替换，读取方只会
    /// 看到完整的新旧之一）。
    fn flush_state_save(&mut self, cx: &mut Context<Self>) {
        if !self.state_save_pending {
            return;
        }
        self.state_save_pending = false;
        if let Err(error) = memo::save_if_changed(&self.data_path, &self.memos) {
            logging::write(format!("保存使用次数失败：{error}"));
            self.notice = Some(format!("保存使用次数失败：{error}").into());
            cx.notify();
        }
    }

    fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.focus_handle(cx).focus(window, cx);
    }

    fn select_tag(&mut self, tag: Option<String>, cx: &mut Context<Self>) {
        if self.active_tag != tag {
            self.active_tag = tag;
            self.cancel_preview(cx);
            self.refresh_filter();
        }
        self.scroll_to_top();
        cx.notify();
    }

    /// 重新计算过滤结果与行高缓存；备忘录或过滤词变化后必须调用。
    fn refresh_filter(&mut self) {
        self.smooth_scroll.reset();
        self.hovered = None;
        let filtered = self.search_index.matching_indices_with_tag(
            &self.filter,
            self.active_tag.as_deref(),
        );
        self.row_sizes = Rc::new(Self::compute_row_sizes(
            &self.memos,
            filtered.as_slice(),
            &self.settings,
            self.line_units,
        ));
        self.filtered = Rc::new(filtered);
        self.scroll_height = Self::compute_scroll_height(
            &self.memos,
            self.filtered.as_slice(),
            &self.settings,
            self.line_units,
        );
    }

    fn scroll_to_top(&mut self) {
        self.smooth_scroll.reset();
        self.list_scroll.set_offset(point(px(0.0), px(0.0)));
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }

        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;

        if key == "escape" {
            if !self.filter.is_empty() {
                self.filter.clear();
                self.search
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.refresh_filter();
                self.scroll_to_top();
                cx.notify();
            } else {
                self.remember_window_size(window);
                self.commit_window_size(cx);
                paste::hide_window(window);
            }
            cx.stop_propagation();
        } else if modifiers.control && !modifiers.alt && !modifiers.shift && key == "f" {
            self.focus_search(window, cx);
            cx.stop_propagation();
        } else if modifiers.control && !modifiers.alt && !modifiers.shift && key == "," {
            self.open_settings(cx);
            cx.stop_propagation();
        }
    }

    fn sidebar_width(window_width: f32, settings: &settings::Settings) -> f32 {
        settings
            .tag_sidebar_width
            .min(window_width - MIN_MEMO_LIST_WIDTH)
            .max(settings::TAG_SIDEBAR_WIDTH_MIN)
    }

    fn line_units_for_window(window_width: f32, settings: &settings::Settings) -> usize {
        let sidebar = Self::sidebar_width(window_width, settings);
        let text_width = window_width
            - sidebar
            - ROW_MARGIN_X * 2.0
            - ROW_PADDING_X * 2.0
            - ROW_TEXT_RIGHT;
        memo::line_units_for_width(text_width)
    }

    /// 窗口宽度变化后重新估算正文换行数；行高缓存必须与当前宽度一致。
    fn sync_line_units(&mut self, window: &Window) {
        let line_units = Self::line_units_for_window(
            f32::from(window.bounds().size.width),
            &self.settings,
        );
        if line_units == self.line_units {
            return;
        }
        self.line_units = line_units;
        self.row_sizes = Rc::new(Self::compute_row_sizes(
            &self.memos,
            self.filtered.as_slice(),
            &self.settings,
            self.line_units,
        ));
        self.scroll_height = Self::compute_scroll_height(
            &self.memos,
            self.filtered.as_slice(),
            &self.settings,
            self.line_units,
        );
    }

    fn compute_row_sizes(
        memos: &[memo::Memo],
        filtered: &[usize],
        settings: &settings::Settings,
        line_units: usize,
    ) -> Vec<Size<Pixels>> {
        filtered
            .iter()
            .filter_map(|index| memos.get(*index))
            .map(|memo| {
                size(
                    px(0.0),
                    px(Self::row_height(memo, settings, line_units)),
                )
            })
            .collect()
    }

    /// 列表总高度（滚动条用）；与 `compute_row_sizes` 一同维护。
    fn compute_scroll_height(
        memos: &[memo::Memo],
        filtered: &[usize],
        settings: &settings::Settings,
        line_units: usize,
    ) -> f32 {
        filtered
            .iter()
            .filter_map(|index| memos.get(*index))
            .map(|memo| Self::row_height(memo, settings, line_units))
            .sum()
    }

    fn row_height(
        memo: &memo::Memo,
        settings: &settings::Settings,
        line_units: usize,
    ) -> f32 {
        let lines =
            memo::display_line_count(&memo.text, settings.max_text_lines, line_units) as f32;
        let has_footer = !(memo.description.is_empty() && memo.tags.is_empty());
        let footer = if has_footer {
            ROW_TEXT_FOOTER_GAP + ROW_FOOTER_HEIGHT
        } else {
            0.0
        };
        let padding_bottom = if has_footer {
            ROW_PADDING_BOTTOM
        } else {
            ROW_PADDING_TOP
        };
        ROW_PADDING_TOP + lines * ROW_LINE_HEIGHT + footer + padding_bottom + ROW_GAP
    }

    /// 构建行展示缓存：正文与底部行文本只在备忘录变化时克隆一次，
    /// 每帧渲染路径只做 `SharedString` 的引用计数克隆。
    fn build_row_displays(memos: &[memo::Memo]) -> Vec<RowDisplay> {
        memos
            .iter()
            .map(|memo| {
                let text = SharedString::from(memo.text.clone());
                let description = (!memo.description.is_empty())
                    .then(|| SharedString::from(memo.description.clone()));
                let tags = (!memo.tags.is_empty()).then(|| {
                    SharedString::from(
                        memo.tags
                            .iter()
                            .map(|tag| format!("#{tag}"))
                            .collect::<Vec<_>>()
                            .join("  "),
                    )
                });
                let footer = match (description, tags) {
                    (Some(description), Some(tags)) => Some(SharedString::from(format!(
                        "{}  {}",
                        description.as_ref(),
                        tags.as_ref()
                    ))),
                    (Some(description), None) => Some(description),
                    (None, Some(tags)) => Some(tags),
                    (None, None) => None,
                };
                RowDisplay { text, footer }
            })
            .collect()
    }

    /// 构建侧栏文案缓存：显示标签 `#tag` 与元素 id `tag-item-{tag}`。
    fn build_sidebar_entries(tags: &[String]) -> Rc<Vec<(SharedString, SharedString)>> {
        Rc::new(
            tags.iter()
                .map(|tag| {
                    (
                        SharedString::from(format!("#{tag}")),
                        SharedString::from(format!("tag-item-{tag}")),
                    )
                })
                .collect(),
        )
    }

    /// 按 `order`（`order[新位置] = 旧位置`）重排与 memos 同序的展示缓存；
    /// 内容不变，只做引用计数克隆。
    fn reorder_row_displays(order: &[usize], displays: &[RowDisplay]) -> Vec<RowDisplay> {
        order.iter().map(|&index| displays[index].clone()).collect()
    }
}

impl Render for MemoApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_settings(cx);
        self.sync_line_units(window);
        if self.pending_reload {
            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.pending_reload {
                        this.start_load(cx);
                        cx.notify();
                    }
                });
            });
        }

        // 清除按钮等程序化改值不会发 Change 事件，这里按实际内容兜底同步过滤词。
        if self.search.read(cx).value() != self.filter.as_str() {
            self.filter = self.search.read(cx).value().to_string();
            self.refresh_filter();
            self.scroll_to_top();
        }
        self.smooth_scroll.advance(&self.list_scroll, window);

        let toolbar = self.render_toolbar(cx);
        let sidebar = self.render_sidebar(window, cx);
        let list = self.render_list(cx);
        let footer = self.render_footer(cx);

        v_flex()
            .id("memo-app")
            .size_full()
            .bg(cx.theme().muted)
            .text_color(cx.theme().foreground)
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.focus_handle.focus(window, cx);
            }))
            .child(toolbar)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(sidebar)
                    .child(list),
            )
            .child(footer)
            .on_key_down(cx.listener(Self::on_key_down))
    }
}


fn save_window_size(window: &Window, cx: &mut App) {
    let size = window.bounds().size;
    let width = f32::from(size.width);
    let height = f32::from(size.height);
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return;
    }
    let mut next = settings::current(cx);
    if (width - next.window_width).abs() < 1.0
        && (height - next.window_height).abs() < 1.0
    {
        return;
    }
    next.window_width = width;
    next.window_height = height;
    if let Err(error) = settings::commit(cx, next) {
        logging::write(format!("保存窗口尺寸失败：{error}"));
    }
}

fn render_empty_state(
    icon: IconName,
    title: &'static str,
    hint: &'static str,
    cx: &mut Context<MemoApp>,
) -> AnyElement {
    let muted_foreground = cx.theme().muted_foreground;

    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .p_6()
        .child(Icon::new(icon).large().text_color(muted_foreground))
        .child(div().text_sm().font_medium().child(title))
        .child(
            div()
                .text_xs()
                .text_color(muted_foreground)
                .text_center()
                .child(hint),
        )
        .into_any_element()
}
