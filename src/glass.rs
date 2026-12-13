//! Shared screen-space lens technique from the sibling trainer, with a canyon
//! surface and warm edge lighting. No runtime dependency on that project.
use eframe::egui::{
    self, Color32, Context, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, Ui, pos2,
};
use std::f32::consts::FRAC_PI_2;

pub fn white(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}
pub fn tint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub struct Canyon {
    scene: TextureHandle,
    frost: TextureHandle,
}
impl Canyon {
    pub fn new(ctx: &Context) -> Self {
        let image = image::load_from_memory(include_bytes!("../assets/canyon.png"))
            .expect("embedded canyon")
            .to_rgb8();
        let texture = |name, src: &image::RgbImage| {
            ctx.load_texture(
                name,
                egui::ColorImage::from_rgb(
                    [src.width() as usize, src.height() as usize],
                    src.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            )
        };
        // Downsample once. Bilinear reconstruction keeps the frosted layers
        // in register at any Windows display scale.
        let base = image::imageops::resize(&image, 96, 64, image::imageops::FilterType::Triangle);
        let frost = image::imageops::blur(&base, 1.2);
        Self {
            scene: texture("canyon", &image),
            frost: texture("frost", &frost),
        }
    }
    pub fn paint(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("glass-texture"), self.frost.id()));
        let window = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        painter.add(
            egui::epaint::RectShape::filled(window, 23, Color32::WHITE)
                .with_texture(self.scene.id(), uv),
        );
        painter.rect_stroke(
            window,
            23,
            Stroke::new(1_f32, white(70)),
            egui::StrokeKind::Inside,
        );
    }
}

pub fn plate(ui: &Ui, r: Rect, radius: u8, color: Color32) {
    ui.painter().add(lens(ui, r, radius, color));
    ui.painter().rect_stroke(
        r,
        radius,
        Stroke::new(0.8_f32, white(47)),
        egui::StrokeKind::Inside,
    );
}
// A rounded lens with a short refracting bevel. Interpolating the UVs between
// concentric rings keeps the centre still while the edge bends the wallpaper.
pub fn lens(ui: &Ui, r: Rect, radius: u8, tint: Color32) -> Shape {
    if r.width() < 2.0 || r.height() < 2.0 {
        return Shape::Noop;
    }
    let screen = ui.ctx().screen_rect();
    let id = ui
        .ctx()
        .data(|d| d.get_temp::<TextureId>(egui::Id::new("glass-texture")));
    let mut layers = Vec::new();
    let shadow = egui::epaint::Shadow {
        offset: [0, 5],
        blur: 19,
        spread: 0,
        color: Color32::from_black_alpha(51),
    };
    layers.push(Shape::Rect(shadow.as_shape(r, radius)));
    let rad = (radius as f32).min(0.5 * r.height()).min(0.5 * r.width());
    let centers = r.shrink(rad);
    let corners = [
        centers.right_bottom(),
        centers.left_bottom(),
        centers.left_top(),
        centers.right_top(),
    ];
    let mut rim = Vec::with_capacity(44);
    for (i, center) in corners.iter().enumerate() {
        for j in 0..=10 {
            let n = egui::Vec2::angled((i as f32 + j as f32 / 10.0) * FRAC_PI_2);
            rim.push((*center + n * rad, n));
        }
    }
    if let Some(texture) = id {
        let mut mesh = Mesh::with_texture(texture);
        let uv = |p: Pos2| ((p - screen.min) / screen.size()).to_pos2();
        let vertex = |pos, sample| egui::epaint::Vertex {
            pos,
            uv: uv(sample),
            color: Color32::WHITE,
        };
        mesh.vertices.push(vertex(r.center(), r.center()));
        for &(p, n) in &rim {
            let inside = p - n * 4.0;
            mesh.vertices.push(vertex(inside, inside));
            mesh.vertices.push(vertex(p, p - n * 11.0));
        }
        for i in 0..rim.len() as u32 {
            let a = 1 + i * 2;
            let b = 1 + ((i + 1) % rim.len() as u32) * 2;
            mesh.add_triangle(0, a, b);
            mesh.add_triangle(a, a + 1, b + 1);
            mesh.add_triangle(b + 1, b, a);
        }
        layers.push(Shape::mesh(mesh));
    }
    layers.push(Shape::rect_filled(r, radius, tint));
    let mut gleam = Mesh::default();
    for &(p, n) in &rim {
        let light = (-n.x * 0.55 - n.y * 0.83).abs();
        let alpha = 28.0 + 92.0 * light.powi(3);
        gleam.colored_vertex(p, white(alpha as u8));
        gleam.colored_vertex(p - n * 1.0, white((alpha * 0.18) as u8));
        gleam.colored_vertex(p - n * 3.5, white(0));
    }
    for i in 0..rim.len() as u32 {
        let a = i * 3;
        let b = ((i + 1) % rim.len() as u32) * 3;
        for k in 0..2 {
            gleam.add_triangle(a + k, b + k, b + k + 1);
            gleam.add_triangle(b + k + 1, a + k + 1, a + k);
        }
    }
    layers.push(Shape::mesh(gleam));
    Shape::Vec(layers)
}
