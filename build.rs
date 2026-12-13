// Two broken oval strokes and a central bridge form a diagonal chain.
fn emblem() -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..96 {
        for x in 0..96 {
            let (u, v) = (x as f32 - 47.5, y as f32 - 47.5);
            let (a, b) = (
                (u - v) * std::f32::consts::FRAC_1_SQRT_2,
                (v + u) * std::f32::consts::FRAC_1_SQRT_2,
            );
            let ring = ((a.abs() - 18.).abs() - 8.).max(0.).hypot(b);
            let chain = (ring - 10.).abs() < 3.3 && (a.abs() > 10. || b.abs() > 6.);
            let bridge = (a.abs() - 12.).max(0.).hypot(b) < 3.4;
            let outside = (u.abs() - 25.).max(0.).hypot((v.abs() - 25.).max(0.)) > 22.;
            let pixel = if outside {
                [0, 0, 0, 0]
            } else if chain || bridge {
                [255, 249, 227, 255]
            } else {
                [248 - (y / 2) as u8, 140 - y as u8, 44, 255]
            };
            rgba.extend(pixel);
        }
    }
    rgba
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let dest = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let rgba = emblem();
    std::fs::write(dest.join("chain.rgba"), &rgba)?;
    // Windows accepts a PNG payload in an ICO directory. Share the same
    // 96-pixel asset with the window, taskbar and Explorer.
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, 96, 96);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgba)?;
    let mut ico = vec![0, 0, 1, 0, 1, 0, 96, 96, 0, 0, 1, 0, 32, 0];
    ico.extend((data.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(data);
    let icon = dest.join("chain.ico");
    std::fs::write(&icon, ico)?;
    winresource::WindowsResource::new()
        .set_icon(&icon.to_string_lossy().replace('\\', "/"))
        .set("ProductName", "Chained Return")
        .set("FileDescription", "链在一起 · 双人回顶助手")
        .set("OriginalFilename", "ChainedReturn.exe")
        .compile()?;
    Ok(())
}
