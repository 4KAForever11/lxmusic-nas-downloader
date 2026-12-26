use crate::{app::*, search::*, update};
use eframe::egui::*;
const NAV: [&str; 5] = ["搜索音乐", "下载队列", "音乐源", "连接设置", "关于"];
#[derive(Clone, Copy)]
struct Theme {
    bg: Color32,
    side: Color32,
    panel: Color32,
    sub: Color32,
    line: Color32,
    fg: Color32,
    dim: Color32,
    accent: Color32,
    on: Color32,
    tint: Color32,
}
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn theme(light: bool) -> Theme {
    let [bg, side, panel, sub, line, fg, dim, accent, on, tint] = if light {
        [
            0xf5f7fa, 0xffffff, 0xffffff, 0xeff3f7, 0xe0e6ee, 0x162335, 0x52637a, 0x006aa6,
            0xffffff, 0xe0f2ff,
        ]
    } else {
        [
            0x10131b, 0x151a24, 0x1a202c, 0x242d3c, 0x2c3546, 0xf3f6fc, 0xb0bdd1, 0x72d9ff,
            0x09253a, 0x1b394f,
        ]
    }
    .map(rgb);
    Theme {
        bg,
        side,
        panel,
        sub,
        line,
        fg,
        dim,
        accent,
        on,
        tint,
    }
}
#[derive(Clone, Copy)]
struct Draw {
    c: Theme,
    id: TextureId,
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(1.), h))
}
fn cell(ui: &mut Ui, r: Rect, add: impl FnOnce(&mut Ui)) {
    let mut sub = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    sub.set_clip_rect(r.intersect(ui.clip_rect()));
    add(&mut sub);
}
fn snap(ui: &Ui, p: Pos2) -> Pos2 {
    let scale = ui.ctx().pixels_per_point();
    pos2((p.x * scale).round() / scale, (p.y * scale).round() / scale)
}
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
fn font(size: f32, strong: bool) -> FontId {
    if strong {
        FontId::new(size, FontFamily::Name("strong".into()))
    } else {
        FontId::proportional(size)
    }
}
fn text(ui: &Ui, r: Rect, s: &str, size: f32, color: Color32) {
    let mut job = epaint::text::LayoutJob::simple_singleline(
        s.replace(['\n', '\r'], " "),
        font(size.max(13.), size >= 16.),
        color,
    );
    job.sections[0].format.extra_letter_spacing = 0.25;
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = ui.painter().layout_job(job);
    ui.painter().galley(
        snap(ui, pos2(r.left(), r.center().y - g.size().y / 2.)),
        g,
        color,
    );
}
fn block(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}
fn fill(ui: &Ui, r: Rect, radius: u8, color: Color32) {
    ui.painter().rect_filled(r, radius, color);
}
fn rule(ui: &Ui, r: Rect, c: Theme) {
    ui.painter()
        .hline(r.x_range(), r.bottom(), Stroke::new(1_f32, c.line));
}
fn brand(ui: &Ui, r: Rect, id: TextureId) {
    ui.painter().add(Shape::from(
        epaint::RectShape::filled(r, (r.width() * 0.22) as u8, Color32::WHITE)
            .with_texture(id, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))),
    ));
}
fn hero(ui: &Ui, center: Pos2, c: Theme, id: TextureId) {
    for side in [-1., 1.] {
        for (n, h) in [
            27., 15., 24., 52., 70., 38., 14., 34., 48., 27., 18., 10., 19., 8.,
        ]
        .into_iter()
        .enumerate()
        {
            let pos = center + vec2(side * (68. + n as f32 * 8.), 0.);
            fill(
                ui,
                Rect::from_center_size(pos, vec2(4., h)),
                2,
                blend(c.panel, c.accent, 0.46 - n as f32 * 0.028),
            );
        }
    }
    brand(ui, Rect::from_center_size(center, vec2(108., 108.)), id);
}

impl Draw {
    fn icon(self, ui: &Ui, r: Rect, i: usize, size: f32, color: Color32) {
        let uv = Rect::from_min_max(pos2(i as f32 / 33., 0.), pos2((i + 1) as f32 / 33., 1.));
        ui.painter().image(
            self.id,
            Rect::from_min_size(
                snap(ui, r.center() - vec2(size, size) * 0.5),
                vec2(size, size),
            ),
            uv,
            color,
        );
    }
    fn panel(self, ui: &Ui, r: Rect) {
        ui.painter().rect(
            r,
            15,
            self.c.panel,
            Stroke::new(1_f32, self.c.line),
            StrokeKind::Inside,
        );
    }
    fn button(
        self,
        ui: &mut Ui,
        r: Rect,
        i: usize,
        label: &str,
        primary: bool,
        enabled: bool,
    ) -> bool {
        let resp = ui.interact(
            r,
            ui.id()
                .with(("action", i, label, r.left().to_bits(), r.top().to_bits())),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        ui.skip_ahead_auto_ids(1);
        let c = self.c;
        let hover = enabled && (resp.hovered() || resp.has_focus());
        let down = enabled && resp.is_pointer_button_down_on();
        let tool = label.is_empty();
        let play = matches!(i, 9 | 10);
        let add = i == 16;

        let (bg, fg) = if !enabled {
            (if tool { Color32::TRANSPARENT } else { c.sub }, c.dim)
        } else if primary {
            (
                if down {
                    blend(c.accent, c.on, 0.18)
                } else if hover {
                    blend(c.accent, c.on, 0.08)
                } else {
                    c.accent
                },
                c.on,
            )
        } else if hover || down || add {
            (
                if down {
                    blend(c.tint, c.accent, 0.24)
                } else if hover && add {
                    blend(c.tint, c.accent, 0.14)
                } else {
                    c.tint
                },
                c.accent,
            )
        } else if !tool || play {
            (c.sub, c.fg)
        } else {
            (Color32::TRANSPARENT, c.dim)
        };
        let radius = if play || tool && primary { 22 } else { 9 };
        fill(ui, r, radius, bg);
        if resp.has_focus() && enabled {
            ui.painter().rect_stroke(
                r.expand(2.),
                radius,
                Stroke::new(1.5_f32, c.accent),
                StrokeKind::Outside,
            );
        }
        if tool {
            self.icon(ui, r, i, if primary { 20. } else { 18. }, fg);
        } else {
            let gap = if r.width() < 92. { 5. } else { 8. };
            let icon = 16.;
            let width = r.width() - icon - gap - 12.;
            let mut job = epaint::text::LayoutJob::simple_singleline(
                label.to_owned(),
                font(14., primary),
                fg,
            );
            job.sections[0].format.extra_letter_spacing = 0.35;
            job.wrap.max_width = width;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let g = ui.painter().layout_job(job);
            let x = r.center().x - (icon + gap + g.size().x) * 0.5;
            self.icon(ui, rect(x, r.top(), icon, r.height()), i, icon, fg);
            let pos = pos2(x + icon + gap, r.center().y - g.size().y * 0.5);
            ui.painter().galley(snap(ui, pos), g, fg);
        }
        if enabled {
            let tip = match i {
                5 => "浅色模式",
                6 => "深色模式",
                9 => "播放",
                10 => "暂停",
                11 => "上一首",
                12 => "下一首",
                13 => "静音",
                14 => "取消静音",
                15 => "关闭",
                17 => "清空队列",
                18 => "重试",
                27 => "最小化",
                28 => "最大化",
                29 => "还原",
                _ => "",
            };
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if label.is_empty() && !tip.is_empty() {
                return resp.on_hover_text(tip).clicked();
            }
            return resp.clicked();
        }
        false
    }
    fn action(self, ui: &mut Ui, r: Rect, i: usize, label: &str, primary: bool) -> bool {
        self.button(ui, r, i, label, primary, true)
    }
    fn tool(self, ui: &mut Ui, r: Rect, i: usize) -> bool {
        self.action(ui, r, i, "", false)
    }
}
pub fn create(cc: &eframe::CreationContext<'_>) -> App {
    let ctx = &cc.egui_ctx;
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    // ab_glyph measures the full ascender-to-descender height. Match YaHei's
    // effective em size to the requested UI size, including at fractional DPI.
    for (key, choices) in [
        (
            "regular",
            &["msyh.ttc", "NotoSansSC-VF.ttf", "simhei.ttf", "simsun.ttc"][..],
        ),
        ("strong", &["msyhbd.ttc", "Dengb.ttf"][..]),
    ] {
        if let Some(bytes) = choices
            .iter()
            .find_map(|name| std::fs::read(dir.join(name)).ok())
        {
            let mut face = FontData::from_owned(bytes);
            face.tweak.scale = 1.04;
            fonts.font_data.insert(key.into(), face.into());
        }
    }
    let mut base = fonts.families[&FontFamily::Proportional].clone();
    if fonts.font_data.contains_key("regular") {
        base.insert(0, "regular".into());
        fonts
            .families
            .get_mut(&FontFamily::Monospace)
            .unwrap()
            .push("regular".into());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, base.clone());
    if fonts.font_data.contains_key("strong") {
        base.insert(0, "strong".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("strong".into()), base);
    ctx.set_fonts(fonts);
    let img = image::load_from_memory(include_bytes!("../icons.png"))
        .unwrap()
        .to_rgba8();
    let tex = ctx.load_texture(
        "Lucide",
        ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        TextureOptions::LINEAR,
    );
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.spacing.item_spacing = vec2(8., 0.);
        s.spacing.interact_size.y = 32.;
        s.spacing.combo_width = 70.;
        s.spacing.button_padding = vec2(10., 7.);
        s.spacing.icon_spacing = 6.;
        s.spacing.scroll.bar_width = 7.;
        s.animation_time = 0.08;
    });
    let logo = image::load_from_memory(include_bytes!("../brand.ico"))
        .unwrap()
        .to_rgba8();
    let brand = ctx.load_texture(
        "Luoxue",
        ColorImage::from_rgba_unmultiplied(
            [logo.width() as usize, logo.height() as usize],
            logo.as_raw(),
        ),
        TextureOptions {
            mipmap_mode: Some(TextureFilter::Linear),
            ..TextureOptions::LINEAR
        },
    );
    App::new(ctx, tex, brand)
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        if let Some(p) = ctx
            .pointer_hover_pos()
            .filter(|_| !ctx.input(|i| i.viewport().maximized.unwrap_or(false)))
        {
            use ResizeDirection::*;
            let size = ctx.screen_rect().size();
            let edge = match (p.x < 5., size.x - p.x < 5., p.y < 5., size.y - p.y < 5.) {
                (true, _, true, _) => Some((NorthWest, CursorIcon::ResizeNwSe)),
                (_, true, _, true) => Some((SouthEast, CursorIcon::ResizeNwSe)),
                (true, _, _, true) => Some((SouthWest, CursorIcon::ResizeNeSw)),
                (_, true, true, _) => Some((NorthEast, CursorIcon::ResizeNeSw)),
                (true, _, _, _) => Some((West, CursorIcon::ResizeHorizontal)),
                (_, true, _, _) => Some((East, CursorIcon::ResizeHorizontal)),
                (_, _, true, _) => Some((North, CursorIcon::ResizeVertical)),
                (_, _, _, true) => Some((South, CursorIcon::ResizeVertical)),
                _ => None,
            };
            if let Some((edge, cursor)) = edge {
                ctx.set_cursor_icon(cursor);
                if ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(edge))
                }
            }
        }
        let light = self.settings.light;
        let c = theme(light);
        let d = Draw {
            c,
            id: self.icons.id(),
        };
        let mut visuals = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        visuals.override_text_color = Some(c.fg);
        visuals.panel_fill = c.bg;
        visuals.window_fill = c.panel;
        visuals.extreme_bg_color = c.sub;
        visuals.selection.bg_fill = c.tint;
        visuals.selection.stroke.color = c.accent;
        visuals.widgets.inactive.weak_bg_fill = c.sub;
        visuals.widgets.hovered.weak_bg_fill = c.tint;
        visuals.hyperlink_color = c.accent;
        for style in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            style.corner_radius = CornerRadius::same(8);
            style.fg_stroke = Stroke::new(1.5_f32, c.fg);
            style.bg_fill = c.sub;
            style.bg_stroke = Stroke::new(1_f32, c.line);
            style.expansion = 0.;
        }
        visuals.widgets.hovered.bg_stroke.color = c.accent;
        visuals.widgets.active.bg_stroke.color = c.accent;
        visuals.widgets.noninteractive.fg_stroke.color = c.dim;
        visuals.widgets.noninteractive.bg_stroke.color = c.line;
        visuals.window_corner_radius = CornerRadius::same(12);
        ctx.set_visuals(visuals);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(8., 0.);
            s.spacing.button_padding = vec2(10., 7.);
            s.spacing.interact_size.y = 32.;
        });
        let w = if ctx.screen_rect().width() < 1100. {
            208.
        } else {
            230.
        };
        SidePanel::left("nav")
            .resizable(false)
            .exact_width(w)
            .frame(Frame::NONE.fill(c.side))
            .show(ctx, |ui| {
                let h = ui.available_height();
                let drag = ui.interact(rect(0., 0., w, 72.), Id::new("brand"), Sense::drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                }
                let logo = rect(14., 18., 44., 44.);
                brand(ui, logo, self.brand.id());
                text(
                    ui,
                    rect(65., 21., w - 70., 38.),
                    "洛雪音乐下载器",
                    16.,
                    c.fg,
                );
                for (i, name) in NAV.iter().enumerate() {
                    let r = rect(15., 92. + i as f32 * 48., w - 30., 42.);
                    let response = ui
                        .interact(r, Id::new(("nav", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if response.clicked() {
                        self.page = i
                    }
                    let active = self.page == i;
                    if active || response.hovered() {
                        fill(ui, r, 11, if active { c.tint } else { c.sub })
                    }
                    d.icon(
                        ui,
                        rect(30., r.top(), 20., 42.),
                        i,
                        19.,
                        if active { c.accent } else { c.dim },
                    );
                    text(
                        ui,
                        rect(64., r.top(), 92., 42.),
                        name,
                        15.,
                        if active { c.accent } else { c.dim },
                    );
                    if i == 1 {
                        let n = self.queue.iter().filter(|e| e.file.is_none()).count();
                        if n > 0 {
                            let tag = rect(w - 58., r.top() + 10., 30., 22.);
                            fill(ui, tag, 11, if active { c.accent } else { c.sub });
                            ui.painter().text(
                                tag.center(),
                                Align2::CENTER_CENTER,
                                n.to_string(),
                                font(13., true),
                                if active { c.on } else { c.accent },
                            );
                        }
                    }
                }
                fill(ui, rect(14., h - 136., w - 28., 68.), 12, c.sub);
                ui.painter()
                    .vline(w - 1., 0.0..=h, Stroke::new(1_f32, c.line));
                d.icon(ui, rect(24., h - 122., 16., 22.), 7, 16., c.dim);
                text(
                    ui,
                    rect(48., h - 122., 126., 22.),
                    "本机下载位置",
                    13.,
                    c.dim,
                );
                let r = rect(24., h - 96., w - 44., 24.);
                let path = self.settings.location.display().to_string();
                text(ui, r, &path, 12., c.fg);
                ui.interact(r, Id::new("dir"), Sense::hover())
                    .on_hover_text(path);
                text(
                    ui,
                    rect(19., h - 51., w - 100., 32.),
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    12.,
                    c.dim,
                );
                fill(ui, rect(w - 91., h - 55., 74., 39.), 12, c.sub);
                for i in 0..2 {
                    let r = rect(w - 87. + i as f32 * 33., h - 51., 31., 31.);
                    if light == (i == 0) {
                        fill(ui, r, 8, c.panel)
                    }
                    if d.tool(ui, r, i + 5) {
                        self.settings.light = i == 0;
                        self.store()
                    }
                }
            });
        TopBottomPanel::top("title")
            .exact_height(48.)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(c.bg))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                let hit = ui.interact(
                    rect(w, 0., r.width() - 145., 48.),
                    Id::new("drag"),
                    Sense::click_and_drag(),
                );
                if hit.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                }

                if d.tool(ui, rect(r.right() - 142., 0., 46., 46.), 27) {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
                }
                if d.tool(
                    ui,
                    rect(r.right() - 96., 0., 46., 46.),
                    if max { 29 } else { 28 },
                ) || hit.double_clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
                }
                if d.tool(ui, rect(r.right() - 50., 0., 48., 46.), 15) {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            });
        if self.playing.is_some() {
            TopBottomPanel::bottom("player")
                .show_separator_line(false)
                .exact_height(76.)
                .frame(Frame::NONE.fill(c.side))
                .show(ctx, |ui| self.bar(ui, d));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(c.bg).inner_margin(Margin {
                left: 28,
                right: 28,
                top: 0,
                bottom: 20,
            }))
            .show(ctx, |ui| {
                let r = block(ui, 48.);
                text(ui, r, NAV[self.page], 25., c.fg);
                if self.page == 1
                    && d.action(
                        ui,
                        rect(r.right() - 112., r.top() + 4., 112., 38.),
                        0,
                        "搜索音乐",
                        true,
                    )
                {
                    self.page = 0
                }
                if self.page == 2
                    && d.action(
                        ui,
                        rect(r.right() - 138., r.top() + 4., 138., 38.),
                        26,
                        "导入 JS 音源",
                        true,
                    )
                    && let Err(e) = self.import(false)
                {
                    self.notify(e.to_string())
                }
                ui.add_space(12.);
                match self.page {
                    0 => self.search_page(ui, d),
                    1 => self.queue_page(ui, d),
                    _ => {
                        ScrollArea::vertical()
                            .id_salt(self.page)
                            .show(ui, |ui| match self.page {
                                2 => self.sources_page(ui, d),
                                3 => self.settings_page(ui, d),
                                _ => self.about(ui, d),
                            });
                    }
                }
            });
        if let Some(a) = self.confirm {
            let msg = match a {
                Confirm::Clear => "清空下载队列？已下载的文件会保留。".into(),
                Confirm::Download => {
                    format!("将待下载歌曲保存到 {}？", self.settings.location.display())
                }
                Confirm::Nas => format!(
                    "提交已下载的歌曲到 {}？请保持电脑在线，直到 NAS 拉取完成。",
                    self.settings.remote_dir
                ),
                Confirm::Import => "替换选中的音乐源？原文件会自动备份。".into(),
                Confirm::Install => "重启并安装更新？当前播放和临时队列将结束。".into(),
            };
            let modal = Modal::new(Id::new("confirm")).show(ctx, |ui| {
                ui.set_width(380.);
                ui.add_space(10.);
                ui.label(msg);
                ui.add_space(18.);
                ui.horizontal(|ui| {
                    if ui.add_sized([92., 36.], Button::new("取消")).clicked() {
                        self.confirm = None
                    }
                    if ui
                        .add_sized(
                            [92., 36.],
                            Button::new(RichText::new("确定").color(c.on)).fill(c.accent),
                        )
                        .clicked()
                    {
                        self.confirm = None;
                        if let Err(e) = self.apply(a) {
                            self.notify(e.to_string())
                        }
                    }
                });
            });
            if modal.should_close() {
                self.confirm = None
            }
        }
        if !self.notice.is_empty() && self.since.elapsed().as_secs() < 5 {
            Area::new(Id::new("notice"))
                .interactable(false)
                .movable(false)
                .order(Order::Foreground)
                .anchor(
                    Align2::RIGHT_BOTTOM,
                    vec2(-24., if self.playing.is_some() { -90. } else { -20. }),
                )
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(c.panel)
                        .stroke(Stroke::new(1_f32, c.line))
                        .corner_radius(8)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_max_width(440.);
                            ui.horizontal(|ui| {
                                ui.label(&self.notice);
                            });
                        });
                });
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(job) = &self.job {
            job.store(true, std::sync::atomic::Ordering::Relaxed)
        }
        self.store()
    }
}

impl App {
    fn search_page(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let r = block(ui, 56.);
        let x = r.left();
        let y = r.top();
        let right = r.right();
        d.panel(ui, r);
        d.icon(ui, rect(x + 18., y, 20., 56.), 0, 19., c.accent);
        let mut enter = false;
        cell(ui, rect(x + 48., y + 7., r.width() - 206., 42.), |ui| {
            let input = ui.add(
                TextEdit::singleline(&mut self.query)
                    .font(FontId::proportional(16.))
                    .hint_text("搜索歌曲、歌手或专辑")
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
            if input.has_focus() {
                ui.painter().with_clip_rect(r).rect_stroke(
                    r,
                    15,
                    Stroke::new(1.5_f32, c.accent),
                    StrokeKind::Inside,
                );
            }
            enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
        });
        if !self.query.is_empty() && d.tool(ui, rect(right - 144., y + 12., 32., 32.), 15) {
            self.clear()
        }
        if d.button(
            ui,
            rect(right - 104., y + 8., 96., 40.),
            0,
            "搜索",
            true,
            !self.searching && !self.query.trim().is_empty(),
        ) || enter
        {
            self.find(1)
        }
        ui.add_space(12.);
        let tabs = block(ui, 42.);
        fill(ui, rect(x, tabs.top(), 508., 42.), 12, c.sub);
        for (i, (_, name)) in PLATFORMS.iter().enumerate() {
            let r = rect(x + 4. + i as f32 * 100., tabs.top() + 4., 100., 34.);
            let resp = ui
                .interact(r, Id::new(("provider", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let active = self.provider == i;
            if active || resp.hovered() {
                fill(ui, r, 9, if active { c.panel } else { c.tint })
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                *name,
                font(14., active),
                if active { c.accent } else { c.dim },
            );
            if resp.clicked() {
                self.provider = i;
                self.find(1)
            }
        }
        ui.add_space(14.);
        let panel = ui.available_rect_before_wrap();
        d.panel(ui, panel);
        if self.results.list.is_empty() {
            let center = panel.center();
            let virgin =
                self.results.warning.is_empty() && self.results.size == 0 && !self.searching;
            let (label, description) = if self.searching {
                ("正在搜索…", "")
            } else if virgin {
                ("想听点什么？", "输入歌名、歌手或专辑，按 Enter 搜索")
            } else if !self.results.warning.is_empty() {
                ("暂时无法获取结果", self.results.warning.as_str())
            } else {
                ("没有找到匹配的歌曲", "试试其他关键词或音乐平台")
            };
            if self.searching {
                ui.put(
                    Rect::from_center_size(center - vec2(0., 26.), vec2(32., 32.)),
                    Spinner::new().size(28.).color(c.accent),
                );
            } else {
                hero(ui, center - vec2(0., 36.), c, self.brand.id());
            }
            ui.painter().text(
                center + vec2(0., 50.),
                Align2::CENTER_CENTER,
                label,
                font(20., true),
                c.fg,
            );
            ui.painter().text(
                center + vec2(0., 86.),
                Align2::CENTER_CENTER,
                description,
                font(14., false),
                c.dim,
            );
            return;
        }
        let r = block(ui, 57.);
        text(ui, rect(x + 18., r.top(), 86., 57.), "搜索结果", 17., c.fg);
        let total = self.results.total;
        let sub = if self.searching {
            "正在搜索…".into()
        } else if total > 0 {
            format!(
                "共 {total} 首   ·   本页 {} 首    {}",
                self.results.list.len(),
                self.results.warning
            )
        } else {
            self.results.warning.clone()
        };
        text(
            ui,
            rect(x + 110., r.top(), r.width() - 387., 57.),
            &sub,
            13.,
            c.dim,
        );
        if total > self.results.size {
            let y = r.top() + 11.;
            text(
                ui,
                rect(right - 267., y, 74., 34.),
                &format!("第 {} 页", self.number),
                13.,
                c.dim,
            );
            if d.button(
                ui,
                rect(right - 196., y, 86., 34.),
                30,
                "上一页",
                false,
                self.number > 1,
            ) {
                self.find(self.number - 1)
            }
            if d.button(
                ui,
                rect(right - 104., y, 86., 34.),
                31,
                "下一页",
                false,
                self.number * self.results.size < total,
            ) {
                self.find(self.number + 1)
            }
        }
        let r = block(ui, 36.);
        fill(ui, r.shrink2(vec2(1., 0.)), 0, blend(c.panel, c.sub, 0.66));
        rule(ui, r, c);
        let album = x + (r.width() - 383.) * 0.60;
        for (a, title) in [
            (x + 18., "歌曲"),
            (album, "专辑"),
            (right - 378., "时长"),
            (right - 316., "平台"),
            (right - 230., "音质"),
        ] {
            text(ui, rect(a, r.top(), 62., 36.), title, 12., c.dim)
        }
        // Fit complete rows between the table header and the rounded bottom edge.
        let height = (ui.available_height() - 10.).max(1.);
        let row_h = (height / (height / 64.).round().max(1.))
            .clamp(58., 78.)
            .floor();
        ui.shrink_clip_rect(rect(x + 1., ui.cursor().top(), panel.width() - 2., height));
        ScrollArea::vertical()
            .max_height(height)
            .id_salt(("results", self.number, self.provider, self.results.total))
            .auto_shrink([false, false])
            .show_rows(ui, row_h, self.results.list.len(), |ui, range| {
                for i in range {
                    let r = block(ui, row_h);
                    if !r.is_positive() {
                        continue;
                    }
                    let y = r.top() + ((row_h - 59.) / 2.).floor();
                    if ui.rect_contains_pointer(r) {
                        fill(ui, r, 5, c.sub)
                    }
                    rule(ui, r, c);
                    let song = &mut self.results.list[i];
                    let active = self.playing.as_ref().is_some_and(|p| {
                        p.song().info["id"] == song.info["id"] && !p.paused && p.audio.is_some()
                    });
                    let play = d.action(
                        ui,
                        rect(x + 16., y + 13., 32., 32.),
                        if active { 10 } else { 9 },
                        "",
                        active,
                    );
                    let name = rect(x + 58., y + 6., album - x - 70., 24.);
                    text(
                        ui,
                        name,
                        song.name(),
                        15.,
                        if active { c.accent } else { c.fg },
                    );
                    ui.interact(name, Id::new(("name", i)), Sense::hover())
                        .on_hover_text(song.name());
                    text(
                        ui,
                        rect(x + 58., y + 30., album - x - 70., 22.),
                        song.singer(),
                        12.,
                        c.dim,
                    );
                    text(
                        ui,
                        rect(album, y, right - 386. - album, 59.),
                        song.info["albumName"].as_str().unwrap_or(""),
                        13.,
                        c.dim,
                    );
                    text(
                        ui,
                        rect(right - 378., y, 62., 59.),
                        &crate::txt(&song.info["interval"]),
                        13.,
                        c.dim,
                    );
                    text(
                        ui,
                        rect(right - 316., y, 76., 59.),
                        platform(&crate::txt(&song.info["source"])),
                        13.,
                        c.dim,
                    );
                    cell(ui, rect(right - 238., y + 10., 105., 39.), |ui| {
                        ComboBox::from_id_salt(("quality", i))
                            .width(102.)
                            .selected_text(&song.quality)
                            .show_ui(ui, |ui| {
                                for q in qualities(&song.info) {
                                    ui.selectable_value(&mut song.quality, q.to_string(), q);
                                }
                            });
                    });
                    if d.action(
                        ui,
                        rect(right - 124., y + 12., 106., 35.),
                        16,
                        "加入队列",
                        false,
                    ) {
                        self.add(i)
                    }
                    if play {
                        self.play(false, i)
                    }
                }
            });
    }
    fn queue_page(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let count = self.queue.len();
        let done = self.queue.iter().filter(|e| e.file.is_some()).count();
        let src = self
            .sources
            .iter()
            .find(|s| s.id == self.settings.selected)
            .unwrap();
        let title = format!(
            "{}  v{}",
            crate::txt(&src.meta["name"]),
            crate::txt(&src.meta["version"])
        );
        let r = block(ui, 80.);
        d.panel(ui, r);
        let w = r.width() * 0.21;
        for (i, (key, value)) in [
            ("队列曲目", count.to_string()),
            ("待下载", (count - done).to_string()),
            ("已完成", done.to_string()),
            ("当前音源", title.clone()),
        ]
        .iter()
        .enumerate()
        {
            let x = r.left() + 17. + i as f32 * w;
            text(ui, rect(x, r.top() + 9., w - 22., 24.), key, 12., c.dim);
            text(
                ui,
                rect(
                    x,
                    r.top() + 33.,
                    if i == 3 { r.right() - x - 12. } else { w - 20. },
                    35.,
                ),
                value,
                if i == 3 { 15. } else { 22. },
                c.fg,
            );
        }
        ui.add_space(16.);
        let space = ui.available_rect_before_wrap();
        let side = space.width().mul_add(0.3, 0.).clamp(224., 310.);
        let x = space.left();
        let y = space.top();
        let a = space.right() - side;
        let b = a - 15.;
        let width = b - x;
        d.panel(ui, rect(a, y, side, 132.));
        text(ui, rect(a + 15., y + 10., 80., 34.), "音源状态", 15., c.fg);
        if d.action(
            ui,
            rect(a + side - 118., y + 10., 106., 34.),
            2,
            "管理音源",
            false,
        ) {
            self.page = 2
        }
        text(
            ui,
            rect(a + 15., y + 48., side - 30., 32.),
            &title,
            14.,
            c.accent,
        );
        text(
            ui,
            rect(a + 15., y + 83., side - 28., 26.),
            "试听和下载时运行所选脚本",
            12.,
            c.dim,
        );
        d.panel(ui, rect(a, y + 146., side, 148.));
        text(
            ui,
            rect(a + 15., y + 158., side - 70., 32.),
            "NAS 保存位置",
            15.,
            c.fg,
        );
        if d.tool(ui, rect(a + side - 48., y + 158., 32., 32.), 3) {
            self.page = 3
        }
        text(
            ui,
            rect(a + 15., y + 195., side - 30., 30.),
            &self.settings.remote_dir,
            14.,
            c.fg,
        );
        if d.action(ui, rect(a + 14., y + 243., 106., 36.), 3, "连接设置", false) {
            self.page = 3
        }
        text(
            ui,
            rect(a + 132., y + 245., side - 142., 32.),
            if self.connection.starts_with("已连接") {
                "已连接"
            } else {
                "待验证"
            },
            12.,
            c.dim,
        );
        let h = space.height();
        let busy = self.job.is_some();
        d.panel(ui, rect(x, y, width, h));
        text(
            ui,
            rect(x + 16., y + 8., 130., 42.),
            "待下载曲目",
            16.,
            c.fg,
        );
        if d.button(
            ui,
            rect(b - 48., y + 12., 32., 32.),
            17,
            "",
            false,
            !busy && count > 0,
        ) {
            self.confirm = Some(Confirm::Clear)
        }
        let album = width > 610.;
        let mx = b - 296.;
        for (pos, label) in [
            (x + 16., "歌曲"),
            (mx, "音质"),
            (mx + 70., "平台"),
            (mx + 144., "状态"),
        ] {
            text(ui, rect(pos, y + 56., 60., 27.), label, 12., c.dim)
        }
        if album {
            text(ui, rect(mx - 122., y + 56., 100., 27.), "专辑", 12., c.dim)
        }
        rule(ui, rect(x, y, width, 85.), c);
        let mut remove = None;
        let mut body = ui.new_child(UiBuilder::new().max_rect(rect(x, y + 86., width, h - 176.)));
        if count == 0 {
            d.icon(
                ui,
                body.max_rect().translate(vec2(0., -26.)),
                1,
                36.,
                c.accent,
            );
            ui.painter().text(
                body.max_rect().center() + vec2(0., 16.),
                Align2::CENTER_CENTER,
                "队列为空",
                FontId::proportional(15.),
                c.dim,
            );
        }
        ScrollArea::vertical()
            .id_salt("queue")
            .show_rows(&mut body, 59., count, |ui, range| {
                for i in range {
                    let r = block(ui, 59.);
                    let y = r.top();
                    rule(ui, r, c);
                    let e = &self.queue[i];
                    let active = self.playing.as_ref().is_some_and(|p| {
                        p.song().info["id"] == e.song.info["id"] && p.audio.is_some() && !p.paused
                    });
                    let play = d.action(
                        ui,
                        rect(x + 9., y + 13., 32., 32.),
                        if active { 10 } else { 9 },
                        "",
                        active,
                    );
                    let nw = mx - x - 58. - if album { 122. } else { 0. };
                    text(ui, rect(x + 48., y + 5., nw, 25.), e.song.name(), 14., c.fg);
                    text(
                        ui,
                        rect(x + 48., y + 29., nw, 23.),
                        e.song.singer(),
                        12.,
                        c.dim,
                    );
                    if album {
                        text(
                            ui,
                            rect(mx - 122., y, 114., 59.),
                            &crate::txt(&e.song.info["albumName"]),
                            12.,
                            c.dim,
                        )
                    }
                    text(ui, rect(mx, y, 68., 59.), &e.song.quality, 12., c.dim);
                    text(
                        ui,
                        rect(mx + 70., y, 72., 59.),
                        platform(&crate::txt(&e.song.info["source"])),
                        12.,
                        c.dim,
                    );
                    let state = rect(mx + 144., y, 105., 59.);
                    text(
                        ui,
                        state,
                        &e.state,
                        13.,
                        if e.state.contains("失败") {
                            rgb(0xe36c61)
                        } else {
                            c.accent
                        },
                    );
                    ui.interact(state, Id::new(("state", i)), Sense::hover())
                        .on_hover_text(if e.error.is_empty() {
                            e.file
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default()
                        } else {
                            e.error.clone()
                        });
                    if d.button(ui, rect(b - 44., y + 12., 30., 32.), 15, "", false, !busy) {
                        remove = Some(i)
                    }
                    if play {
                        self.play(true, i)
                    }
                }
            });
        if let Some(i) = remove {
            self.queue.remove(i);
            self.sync_queue()
        }
        let y = space.bottom() - 83.;
        rule(ui, rect(x, y, width, 1.), c);
        text(
            ui,
            rect(x + 16., y + 3., width - 32., 30.),
            &format!("本机  ·  {}", self.settings.location.display()),
            12.,
            c.dim,
        );
        if let Some(stop) = &self.job {
            if d.action(
                ui,
                rect(b - 148., y + 36., 132., 36.),
                15,
                "取消当前任务",
                false,
            ) {
                stop.store(true, std::sync::atomic::Ordering::Relaxed)
            }
        } else {
            if d.button(
                ui,
                rect(b - 302., y + 36., 97., 36.),
                20,
                "仅下载",
                false,
                count > done,
            ) {
                self.confirm = Some(Confirm::Download)
            }
            if d.button(
                ui,
                rect(b - 195., y + 36., 179., 36.),
                21,
                "提交已下载到 NAS",
                true,
                self.queue.iter().any(|e| e.file.is_some() && !e.sent)
                    && !self.settings.token.is_empty(),
            ) {
                self.confirm = Some(Confirm::Nas)
            }
        }
    }

    fn sources_page(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let r = block(ui, 55.);
        let x = r.left();
        let b = r.right();
        fill(ui, r, 8, c.sub);
        d.icon(ui, rect(x + 14., r.top(), 24., 55.), 32, 18., c.dim);
        text(
            ui,
            rect(x + 48., r.top(), r.width() - 56., 55.),
            "导入不会运行音源代码。开始试听或下载时会运行所选脚本。",
            14.,
            c.fg,
        );
        ui.add_space(15.);
        let r = block(ui, 84.);
        d.panel(ui, r);
        text(
            ui,
            rect(x + 18., r.top() + 10., 240., 30.),
            "默认音源更新",
            16.,
            c.fg,
        );
        text(
            ui,
            rect(x + 18., r.top() + 41., r.width() - 190., 30.),
            if self.source_msg.is_empty() {
                "GitHub  ·  lx-music-source-vX.js"
            } else {
                &self.source_msg
            },
            13.,
            c.dim,
        );
        let title = if let Some((n, _)) = &self.candidate {
            format!("更新到 v{n}")
        } else {
            "检查音源更新".into()
        };
        if d.button(
            ui,
            rect(b - 164., r.top() + 23., 146., 38.),
            18,
            &title,
            self.candidate.is_some(),
            !self.updating_source,
        ) {
            self.source_update()
        }
        ui.add_space(16.);
        let r = block(ui, 66.);
        d.panel(ui, r);
        text(
            ui,
            rect(x + 18., r.top(), 250., 66.),
            &format!("已导入音源    {}", self.sources.len()),
            16.,
            c.fg,
        );
        if d.action(
            ui,
            rect(b - 164., r.top() + 14., 146., 38.),
            18,
            "更新选中音源",
            false,
        ) {
            self.confirm = Some(Confirm::Import)
        }
        for i in 0..self.sources.len() {
            let src = &self.sources[i];
            let m = &src.meta;
            ui.add_space(6.);
            let r = block(ui, 88.);
            let active = src.id == self.settings.selected;
            let resp = ui
                .interact(r, Id::new(("source", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            fill(
                ui,
                r,
                8,
                if active {
                    c.tint
                } else if resp.hovered() {
                    c.sub
                } else {
                    c.panel
                },
            );
            d.icon(ui, rect(x + 18., r.top(), 24., 88.), 2, 23., c.accent);
            text(
                ui,
                rect(x + 58., r.top() + 6., r.width() - 120., 26.),
                &crate::txt(&m["name"]),
                15.,
                c.fg,
            );
            text(
                ui,
                rect(x + 58., r.top() + 33., r.width() - 120., 22.),
                &crate::txt(&m["description"]),
                13.,
                c.dim,
            );
            text(
                ui,
                rect(x + 58., r.top() + 56., r.width() - 120., 25.),
                &format!(
                    "版本 {}    {}    {:.1} KB",
                    crate::txt(&m["version"]),
                    crate::txt(&m["author"]),
                    src.code.len() as f32 / 1024.
                ),
                12.,
                c.dim,
            );
            if active {
                d.icon(ui, rect(b - 48., r.top(), 24., 88.), 25, 18., c.accent)
            }
            if resp.clicked() {
                self.settings.selected = src.id.clone();
                self.store()
            }
        }
        for t in &mut self.results.list {
            t.script = self.settings.selected.clone()
        }
    }
    fn settings_page(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let r = block(ui, 366.);
        let x = r.left();
        let b = r.right();
        let y = r.top();
        let a = x + (r.width() * 0.24).min(245.);
        text(ui, rect(x, y + 10., 150., 32.), "飞牛 NAS", 17., c.fg);
        text(
            ui,
            rect(x, y + 45., a - x - 8., 28.),
            "FNOS-API  ·  9932",
            13.,
            c.dim,
        );
        d.panel(ui, rect(a, y, b - a, 366.));
        for (i, (label, field)) in [
            ("API 地址", &mut self.draft.api_base),
            ("API Token", &mut self.draft.token),
            ("目标目录", &mut self.draft.remote_dir),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 12. + i as f32 * 78.;
            text(ui, rect(a + 18., top, 200., 27.), label, 13., c.dim);
            cell(ui, rect(a + 18., top + 28., b - a - 36., 38.), |ui| {
                ui.add(
                    TextEdit::singleline(field)
                        .password(i == 1)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(9, 7)),
                );
            });
        }
        text(
            ui,
            rect(a + 18., y + 241., b - a - 36., 27.),
            "NAS 通过下载任务拉取音乐，传输期间请保持电脑在线。",
            13.,
            c.dim,
        );
        let status = rect(a + 18., y + 268., b - a - 36., 35.);
        text(ui, status, &self.connection, 13., c.accent);
        ui.interact(status, Id::new("connection"), Sense::hover())
            .on_hover_text(&self.connection);
        if d.button(
            ui,
            rect(b - 253., y + 312., 112., 37.),
            25,
            "保存设置",
            false,
            !self.checking,
        ) {
            self.settings(false)
        }
        if d.button(
            ui,
            rect(b - 130., y + 312., 112., 37.),
            21,
            "检查连接",
            true,
            !self.checking,
        ) {
            self.settings(true)
        }
        ui.add_space(20.);
        let r = block(ui, 85.);
        text(
            ui,
            rect(x, r.top() + 7., a - x - 8., 44.),
            "本机下载位置",
            16.,
            c.fg,
        );
        d.panel(ui, rect(a, r.top(), b - a, 85.));
        let path = rect(a + 18., r.top(), b - a - 155., 85.);
        text(
            ui,
            path,
            &self.settings.location.display().to_string(),
            13.,
            c.fg,
        );
        ui.interact(path, Id::new("path"), Sense::hover())
            .on_hover_text(self.settings.location.display().to_string());
        if d.action(
            ui,
            rect(b - 130., r.top() + 24., 112., 37.),
            19,
            "选择目录",
            false,
        ) && let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.settings.location)
            .pick_folder()
        {
            self.settings.location = dir;
            self.store();
            self.notify("本机下载位置已保存")
        }
    }
    fn about(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let r = block(ui, 124.);
        let x = r.left();
        let b = r.right();
        fill(ui, r, 16, c.tint);
        let mark = rect(x + 26., r.top() + 28., 68., 68.);
        brand(ui, mark, self.brand.id());
        text(
            ui,
            rect(x + 115., r.top() + 22., 420., 42.),
            "洛雪音乐下载器",
            24.,
            c.fg,
        );
        text(
            ui,
            rect(x + 115., r.top() + 64., 460., 32.),
            "搜索和在线试听歌曲，将音乐收藏到电脑或飞牛 NAS。",
            14.,
            c.dim,
        );
        for (i, (title, sub, label, icon)) in [
            (
                "当前版本",
                format!("v{}  ·  Windows x64   {}", update::VER, self.update_msg),
                if self.updated.is_some() {
                    "重启并更新"
                } else if self.release.is_some() {
                    "下载更新"
                } else {
                    "检查更新"
                },
                18,
            ),
            ("项目主页", update::REPO.into(), "GitHub", 22),
            (
                "发行版",
                "更新记录、Windows 安装包与便携版".into(),
                "打开发行版",
                23,
            ),
        ]
        .iter()
        .enumerate()
        {
            ui.add_space(6.);
            let r = block(ui, if i == 0 { 138. } else { 94. });
            d.panel(ui, r);
            text(
                ui,
                rect(x + 22., r.top() + 15., 300., 30.),
                title,
                16.,
                c.fg,
            );
            text(
                ui,
                rect(x + 22., r.top() + 45., r.width() - 180., 30.),
                sub,
                13.,
                c.dim,
            );
            if i == 0 {
                let line = rect(x + 22., r.top() + 83., r.width() - 44., 38.);
                text(ui, line, "更新下载线路", 14., c.dim);
                cell(
                    ui,
                    rect(line.left() + 112., line.top(), line.width() - 112., 38.),
                    |ui| {
                        let mut proxy = self.settings.update_proxy;
                        ui.add_enabled_ui(!self.updating && self.updated.is_none(), |ui| {
                            ui.selectable_value(&mut proxy, false, "GitHub 直连");
                            ui.selectable_value(&mut proxy, true, "加速站 · gh-proxy.gdpicp.top")
                                .on_hover_text("仅代理软件安装文件，版本和 SHA-256 由 GitHub 提供");
                        });
                        if proxy != self.settings.update_proxy {
                            self.settings.update_proxy = proxy;
                            self.store();
                        }
                    },
                );
            }
            if d.button(
                ui,
                rect(b - 153., r.top() + 29., 132., 37.),
                *icon,
                label,
                i == 0,
                i != 0 || !self.updating,
            ) {
                if i == 0 {
                    self.update_app()
                } else {
                    ui.ctx().open_url(OpenUrl::new_tab(format!(
                        "{}{}",
                        update::HOME,
                        if i == 1 { "" } else { "/releases/latest" }
                    )))
                }
            }
        }
    }
    fn bar(&mut self, ui: &mut Ui, d: Draw) {
        let c = d.c;
        let r = ui.max_rect();
        let x = r.left() + 18.;
        let b = r.right() - 12.;
        let y = r.top();
        let p = self.playing.as_ref().unwrap();
        let t = p.song();
        let a = x + (r.width() * 0.24).clamp(172., 292.);
        fill(ui, rect(x, y + 17., 42., 42.), 12, c.tint);
        d.icon(ui, rect(x, y, 42., 76.), 24, 27., c.accent);
        text(
            ui,
            rect(x + 54., y + 10., a - x - 62., 29.),
            t.name(),
            14.,
            c.fg,
        );
        let subtitle = match p.status.as_str() {
            "失败" => "无法播放，点击重试".into(),
            "缓冲中" | "解析中" | "已结束" => p.status.clone(),
            _ => format!("{} · {}", t.singer(), p.quality),
        };
        text(
            ui,
            rect(x + 54., y + 39., a - x - 62., 25.),
            &subtitle,
            12.,
            c.dim,
        );
        let back = d.button(ui, rect(a, y + 21., 32., 34.), 11, "", false, p.index > 0);
        let play = d.action(
            ui,
            rect(a + 36., y + 18., 40., 40.),
            match p.status.as_str() {
                "失败" => 18,
                "解析中" => 15,
                _ if p.paused || p.audio.is_none() => 9,
                _ => 10,
            },
            "",
            true,
        );
        let next = d.button(
            ui,
            rect(a + 81., y + 21., 32., 34.),
            12,
            "",
            false,
            p.index + 1 < p.list.len(),
        );
        let (mut time, total) = p.audio.as_ref().map(|a| a.time()).unwrap_or_default();
        text(
            ui,
            rect(a + 121., y, 48., 76.),
            &clock(time as u64),
            12.,
            c.dim,
        );
        text(
            ui,
            rect(b - 210., y, 48., 76.),
            &clock(total as u64),
            12.,
            c.dim,
        );
        if slider(
            ui,
            rect(a + 170., y + 21., b - a - 390., 34.),
            &mut time,
            total,
            c,
            "seek",
        ) && let Some(audio) = &p.audio
        {
            let _ = audio.seek(time);
        }
        if d.tool(
            ui,
            rect(b - 166., y + 21., 32., 34.),
            if self.volume() == 0. { 14 } else { 13 },
        ) {
            self.muted = !self.muted;
            if self.settings.volume == 0. {
                self.settings.volume = 0.7;
                self.muted = false
            }
            self.level()
        }
        let mut vol = self.volume();
        if slider(
            ui,
            rect(b - 130., y + 21., 86., 34.),
            &mut vol,
            1.,
            c,
            "volume",
        ) {
            self.muted = false;
            self.settings.volume = vol;
            self.level()
        }
        if back {
            self.skip(-1)
        } else if next {
            self.skip(1)
        } else if play {
            self.toggle()
        } else if d.tool(ui, rect(b - 32., y + 21., 32., 34.), 15) {
            self.playing = None
        }
    }
}
fn slider(ui: &mut Ui, r: Rect, value: &mut f64, max: f64, c: Theme, key: &str) -> bool {
    let resp = ui
        .interact(r, Id::new(key), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hit = (resp.clicked() || resp.dragged()) && max > 0.;
    if hit && let Some(pos) = resp.interact_pointer_pos() {
        *value = (((pos.x - r.left()) / r.width()).clamp(0., 1.) as f64) * max
    }
    let t = if max > 0. {
        (*value / max).clamp(0., 1.) as f32
    } else {
        0.
    };
    let y = r.center().y;
    let x = r.left() + t * r.width();
    ui.painter()
        .hline(r.x_range(), y, Stroke::new(4_f32, c.line));
    ui.painter()
        .hline(r.left()..=x, y, Stroke::new(4_f32, c.accent));
    ui.painter().circle_filled(pos2(x, y), 5.5, c.accent);
    hit
}
