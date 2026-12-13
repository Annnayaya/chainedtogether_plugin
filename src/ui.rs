use crate::{
    BINDING, KEYBOARD, STATUS, Status, game,
    glass::{Canyon, plate, tint, white},
    input::{SHOULDERS, VIEW},
};
use eframe::egui::{
    self, Align2, Color32, Context, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, ViewportCommand, pos2, vec2,
};
use std::{
    ptr::{null, null_mut},
    sync::atomic::Ordering::Relaxed,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const TITLE: PCWSTR = w!("链在一起  ·  双人回顶助手");
const WIDTH: f32 = 810.;
const HEIGHT: f32 = 540.;
const TEXT: Color32 = Color32::from_rgb(255, 250, 243);
const SOFT: Color32 = Color32::from_rgb(235, 218, 211);
const GOLD: Color32 = Color32::from_rgb(255, 192, 125);
const MINT: Color32 = Color32::from_rgb(118, 240, 190);
pub fn alert(msg: &str) {
    let text: Vec<u16> = msg.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(null_mut(), text.as_ptr(), TITLE, MB_ICONINFORMATION);
    }
}
pub fn restore() {
    unsafe {
        let h = FindWindowW(null(), TITLE);
        if !h.is_null() {
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
}

unsafe extern "system" fn find_game(hwnd: HWND, ptr: LPARAM) -> i32 {
    unsafe {
        let mut pid = 0;
        if IsWindowVisible(hwnd) != 0
            && GetWindowThreadProcessId(hwnd, &mut pid) != 0
            && game::is_game_process(pid)
        {
            *(ptr as *mut HWND) = hwnd;
            return 0;
        }
        1
    }
}

fn launch(ctx: &Context) {
    unsafe {
        let mut hwnd: HWND = null_mut();
        EnumWindows(Some(find_game), (&mut hwnd as *mut HWND) as LPARAM);
        if !hwnd.is_null() {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        } else if ShellExecuteW(
            null_mut(),
            w!("open"),
            w!("steam://rungameid/2567870"),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            <= 32
        {
            return alert("无法打开 Steam，请从游戏库启动《链在一起》。");
        }
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

fn fonts(ctx: &Context) {
    let root = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| r"C:\Windows".into())
        .join("Fonts");
    let mut defs = egui::FontDefinitions::default();
    let mut family = vec![];
    for (key, names) in [
        ("normal", ["msyh.ttc", "simhei.ttf", "simsun.ttc"]),
        ("bold", ["msyhbd.ttc", "simhei.ttf", "msyh.ttc"]),
    ] {
        if let Some(bytes) = names
            .iter()
            .find_map(|name| std::fs::read(root.join(name)).ok())
        {
            defs.font_data
                .insert(key.to_owned(), egui::FontData::from_owned(bytes).into());
            family.insert(0, key.to_owned());
            if key == "normal" {
                defs.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, key.to_owned());
            }
        }
    }
    family.extend(defs.families[&FontFamily::Proportional].clone());
    defs.families
        .insert(FontFamily::Name("heading".into()), family);
    ctx.set_fonts(defs);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("heading".into()))
    } else {
        FontId::proportional(size)
    }
}
fn label(ui: &Ui, x: f32, y: f32, s: f32, bold: bool, color: Color32, text: &str) {
    ui.painter()
        .text(pos2(x, y), Align2::LEFT_CENTER, text, font(s, bold), color);
}
fn center(ui: &Ui, at: Pos2, s: f32, color: Color32, text: &str) {
    ui.painter()
        .text(at, Align2::CENTER_CENTER, text, font(s, true), color);
}
fn hit(ui: &mut Ui, id: &str, r: Rect) -> Response {
    let response = ui
        .interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, id));
    response
}
fn led(ui: &Ui, at: Pos2, color: Color32) {
    ui.painter()
        .circle_filled(at, 7., color.gamma_multiply(0.16));
    ui.painter().circle_filled(at, 3.7, color);
}
fn controller(ui: &Ui, c: Pos2) {
    let p = ui.painter();
    let offsets = [
        (-8., -7.),
        (8., -7.),
        (10., -5.),
        (12., 3.),
        (12., 6.),
        (10., 8.),
        (8., 8.),
        (4., 4.),
        (-4., 4.),
        (-8., 8.),
        (-10., 8.),
        (-12., 6.),
        (-12., 3.),
        (-10., -5.),
    ];
    let edge = Stroke::new(1.7_f32, GOLD);
    p.add(Shape::closed_line(
        offsets.map(|(x, y)| c + vec2(x, y)).to_vec(),
        edge,
    ));
    p.line_segment([c + vec2(-8., -1.), c + vec2(-3., -1.)], edge);
    p.line_segment([c + vec2(-5.5, -3.5), c + vec2(-5.5, 1.5)], edge);
    p.circle_filled(c + vec2(4., 0.5), 1.25, GOLD);
    p.circle_filled(c + vec2(7., -2.), 1.25, GOLD);
}

struct App {
    scene: Canyon,
    logo: egui::TextureHandle,
    help: bool,
    drag_origin: Option<Pos2>,
}
impl App {
    fn header(&mut self, ui: &mut Ui) {
        // A quick drag can begin and end in the same frame. Consume both
        // endpoints, even if the pointer has crossed out of the title strip.
        let dest = ui.input(|i| {
            let window = i.viewport().outer_rect?;
            let mut movement = None;
            for event in &i.events {
                match *event {
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        pos,
                        ..
                    } => {
                        self.drag_origin =
                            rect(0., 0., WIDTH - 116., 70.).contains(pos).then_some(pos);
                    }
                    egui::Event::PointerMoved(pos)
                    | egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        pos,
                        ..
                    } => {
                        if let Some(origin) = self.drag_origin {
                            movement = Some(window.min + (pos - origin));
                        }
                        if matches!(event, egui::Event::PointerButton { .. }) {
                            self.drag_origin = None;
                        }
                    }
                    egui::Event::WindowFocused(false) => self.drag_origin = None,
                    _ => {}
                }
            }
            movement
        });
        if let Some(at) = dest {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(at));
        }
        ui.painter().image(
            self.logo.id(),
            rect(32., 22., 30., 30.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        label(ui, 73., 37., 18., true, TEXT, "链在一起");
        label(
            ui,
            160.,
            38.,
            11.,
            false,
            SOFT,
            "C H A I N E D   T O G E T H E R",
        );
        plate(ui, rect(700., 18., 88., 36.), 18, tint(38, 16, 24, 165));
        for (i, name) in ["最小化", "关闭"].iter().enumerate() {
            let c = pos2(723. + i as f32 * 42., 36.);
            let response = hit(ui, name, Rect::from_center_size(c, vec2(40., 34.)));
            if response.hovered() || response.has_focus() {
                ui.painter().circle_filled(
                    c,
                    15.,
                    if i == 1 {
                        tint(234, 67, 47, 190)
                    } else {
                        white(40)
                    },
                );
            }
            let stroke = Stroke::new(1.7_f32, TEXT);
            let segment = |v| {
                ui.painter().line_segment([c - v, c + v], stroke);
            };
            if i == 0 {
                segment(vec2(6., 0.))
            } else {
                segment(vec2(5., 5.));
                segment(vec2(-5., 5.));
            }
            if response.clicked() {
                ui.ctx().send_viewport_cmd(if i == 0 {
                    ViewportCommand::Minimized(true)
                } else {
                    ViewportCommand::Close
                });
            }
        }
    }

    fn controls(&self, ui: &mut Ui, status: Status) {
        label(ui, 33., 105., 37., true, TEXT, "一键回到最高点");
        label(
            ui,
            35.,
            148.,
            15.,
            false,
            SOFT,
            "本地双人   /   新手模式   Beginner Mode",
        );
        let body = rect(32., 184., 446., 194.);
        plate(ui, body, 26, tint(47, 33, 47, 137));
        controller(ui, pos2(67., 218.));
        label(ui, 89., 217., 17., true, TEXT, "手柄快捷键");
        let (state, light) = if status.pads == 0 {
            ("手柄未连接".to_owned(), GOLD)
        } else {
            (format!("已连接 {} 个手柄", status.pads), MINT)
        };
        let r = ui.painter().text(
            pos2(454., 218.),
            Align2::RIGHT_CENTER,
            state,
            font(14., false),
            light,
        );
        led(ui, pos2(r.left() - 13., 218.), light);

        let track = rect(54., 247., 402., 56.);
        ui.painter().rect_filled(track, 28, tint(16, 6, 18, 146));
        ui.painter()
            .rect_stroke(track, 28, Stroke::new(1_f32, white(40)), StrokeKind::Inside);
        let mut view = BINDING.load(Relaxed) == VIEW;
        for (i, id) in ["视图键 / Back", "LB + RB"].iter().enumerate() {
            let area = rect(58. + 197. * i as f32, 251., 197., 48.);
            let response = hit(ui, id, area);
            if response.clicked() {
                view = i == 0;
                BINDING.store(if view { VIEW } else { SHOULDERS }, Relaxed);
            }
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(area, 24, white(23));
            }
            if response.has_focus() {
                ui.painter()
                    .rect_stroke(area, 24, Stroke::new(1_f32, GOLD), StrokeKind::Inside);
            }
        }
        let slide = ui
            .ctx()
            .animate_bool_with_time(ui.id().with("shoulders"), !view, 0.16);
        let thumb = rect(58. + 197. * slide, 251., 197., 48.);
        plate(ui, thumb, 24, tint(211, 99, 47, 174));
        let (a, b) = if view { (TEXT, SOFT) } else { (SOFT, TEXT) };
        for (x, y) in [(90., 266.), (96., 271.)] {
            ui.painter().rect_stroke(
                rect(x, y, 15., 11.),
                2,
                Stroke::new(1.5_f32, a),
                StrokeKind::Inside,
            );
        }
        center(ui, pos2(171., 275.), 15., a, "视图键  /  Back");
        for (x, key) in [(323., "LB"), (384., "RB")] {
            let cap = Rect::from_center_size(pos2(x, 275.), vec2(36., 24.));
            ui.painter()
                .rect_stroke(cap, 7, Stroke::new(1.25_f32, b), StrokeKind::Inside);
            center(ui, cap.center(), 13., b, key);
        }
        center(ui, pos2(353.5, 275.), 16., b, "+");
        let hint = if view {
            "任一手柄长按视图键 0.5 秒"
        } else {
            "同一手柄同时按住双肩键 0.5 秒"
        };
        label(ui, 56., 339., 15., false, TEXT, hint);
        label(ui, 352., 339., 14., false, SOFT, "键盘");
        let key = rect(394., 326., 42., 26.);
        ui.painter().rect_filled(key, 7, white(25));
        ui.painter()
            .rect_stroke(key, 7, Stroke::new(1_f32, white(68)), StrokeKind::Inside);
        center(ui, key.center(), 14., TEXT, "F8");
    }

    fn guide(&self, ui: &Ui) {
        plate(ui, rect(32., 81., 446., 297.), 26, tint(37, 24, 36, 176));
        label(ui, 56., 116., 21., true, TEXT, "使用说明");
        let steps = [
            ("连接两只手柄", "确认助手能识别两只 XInput 手柄。"),
            (
                "开启本地双人游戏",
                "选择新手模式，第一玩家控制器选 Gamepad。",
            ),
            ("长按回顶", "任意一人长按所选快捷键，菜单出现后松开。"),
        ];
        for (i, (title, desc)) in steps.iter().enumerate() {
            let y = 163. + i as f32 * 64.;
            let c = pos2(70., y);
            ui.painter().circle_filled(c, 13., tint(255, 158, 76, 47));
            center(ui, c, 14., GOLD, &(i + 1).to_string());
            label(ui, 95., y, 16., true, TEXT, title);
            label(ui, 95., y + 24., 14., false, SOFT, desc);
        }
        label(
            ui,
            56.,
            348.,
            13.5,
            false,
            GOLD,
            "只在游戏前台生效。找不到「最高解锁点」时会停止点击。",
        );
    }

    fn actions(&mut self, ui: &mut Ui, status: Status) {
        let primary = rect(32., 405., 272., 56.);
        let secondary = rect(318., 405., 160., 56.);
        let open = hit(ui, "打开游戏", primary);
        let guide = hit(
            ui,
            if self.help {
                "返回设置"
            } else {
                "使用说明"
            },
            secondary,
        );
        let p = ui.painter();
        let active = |r: &Response| r.hovered() || r.has_focus();
        let fill = if open.is_pointer_button_down_on() {
            tint(178, 59, 18, 245)
        } else if active(&open) {
            tint(255, 116, 48, 246)
        } else {
            tint(239, 83, 26, 239)
        };
        plate(ui, primary, 28, fill);
        let c = primary.center() - vec2(48., 0.);
        p.add(Shape::convex_polygon(
            vec![c + vec2(-5., -8.), c + vec2(8., 0.), c + vec2(-5., 8.)],
            TEXT,
            Stroke::NONE,
        ));
        center(ui, primary.center() + vec2(12., 0.), 18., TEXT, "打开游戏");
        plate(
            ui,
            secondary,
            28,
            if active(&guide) {
                tint(132, 79, 66, 159)
            } else {
                tint(64, 46, 55, 150)
            },
        );
        let c = secondary.center() - vec2(43., 0.);
        if self.help {
            p.add(Shape::line(
                vec![c + vec2(4., -7.), c + vec2(-3., 0.), c + vec2(4., 7.)],
                Stroke::new(2_f32, TEXT),
            ));
        } else {
            p.circle_stroke(c, 9., Stroke::new(1.4_f32, TEXT));
            center(ui, c, 13., TEXT, "?");
        }
        center(
            ui,
            secondary.center() + vec2(12., 0.),
            16.,
            TEXT,
            if self.help {
                "返回设置"
            } else {
                "使用说明"
            },
        );
        if open.clicked() {
            launch(ui.ctx());
        }
        if guide.clicked() {
            self.help = !self.help;
        }
        let note = match status.source {
            Some(KEYBOARD) => format!("键盘 F8  ·  {}", status.message),
            Some(i) => format!("手柄 {}  ·  {}", i + 1, status.message),
            None => status.message.to_owned(),
        };
        let color = if status.error {
            GOLD
        } else if status.focused || status.source.is_some() {
            MINT
        } else {
            SOFT
        };
        let mut shade = egui::Mesh::default();
        for (x, alpha) in [(4., 0), (40., 175), (350., 165), (465., 115), (525., 0)] {
            for (y, a) in [(462., 0), (501., alpha), (529., 0)] {
                shade.colored_vertex(pos2(x, y), tint(19, 5, 11, a));
            }
        }
        for k in [0, 1, 3, 4, 6, 7, 9, 10] {
            shade.add_triangle(k, k + 1, k + 3);
            shade.add_triangle(k + 3, k + 1, k + 4);
        }
        p.add(Shape::mesh(shade));
        led(ui, pos2(41., 501.), color);
        label(
            ui,
            56.,
            500.,
            14.,
            false,
            if status.error { GOLD } else { TEXT },
            &note,
        );
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let status = *STATUS.lock().unwrap();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.help = false;
        }
        self.scene.paint(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                self.header(ui);
                if self.help {
                    self.guide(ui)
                } else {
                    self.controls(ui, status)
                }
                self.actions(ui, status);
            });
        if !ctx.input(|i| i.viewport().minimized.unwrap_or(false)) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

pub fn run() {
    let icon = egui::IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/chain.rgba")).to_vec(),
        width: 96,
        height: 96,
    };
    let options = eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(true)
            .with_icon(icon.clone())
            .with_inner_size([WIDTH, HEIGHT]),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "链在一起  ·  双人回顶助手",
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            fonts(ctx);
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            let logo = ctx.load_texture(
                "chain",
                egui::ColorImage::from_rgba_unmultiplied([96, 96], &icon.rgba),
                egui::TextureOptions::LINEAR,
            );
            Ok(Box::new(App {
                scene: Canyon::new(ctx),
                logo,
                help: false,
                drag_origin: None,
            }))
        }),
    ) {
        alert(&format!("无法打开助手窗口\n{e}"));
    }
}
