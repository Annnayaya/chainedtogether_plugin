use crate::game::Game;
use std::{mem::size_of, ptr::null_mut};
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{HSTRING, Result},
};
use windows_sys::Win32::Graphics::Gdi::*;

pub struct Reader(OcrEngine);
pub struct Runtime;
impl Runtime {
    pub fn new() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

#[derive(Debug)]
pub struct Line {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct Frame {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    gray: Vec<u8>,
}

impl Frame {
    pub fn enhance(&mut self) {
        for px in &mut self.gray {
            *px = px.saturating_sub(65).saturating_mul(2);
        }
    }
    pub fn capture(game: Game) -> Option<Self> {
        if !game.focused() {
            return None;
        }
        let (x, y) = (game.w / 10, game.h * 14 / 100);
        let (w, h) = (game.w * 55 / 100, game.h * 41 / 100);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        // The visible desktop reflects the actual game viewport even with DirectX rendering.
        let gray = unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return None;
            }
            let mem = CreateCompatibleDC(screen);
            let mut data = null_mut();
            let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            let mut pixels = None;
            if !mem.is_null() && !bmp.is_null() && !data.is_null() {
                let prev = SelectObject(mem, bmp);
                if !prev.is_null()
                    && BitBlt(mem, 0, 0, w, h, screen, game.x + x, game.y + y, SRCCOPY) != 0
                    && GdiFlush() != 0
                {
                    // Top-down 32-bit DIB, four bytes per pixel with no row padding.
                    let bytes =
                        std::slice::from_raw_parts(data.cast::<u8>(), w as usize * h as usize * 4);
                    pixels = Some(
                        bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|b| b[0].min(b[1]).min(b[2]))
                            .collect(),
                    );
                }
                if !prev.is_null() {
                    SelectObject(mem, prev);
                }
            }
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
            ReleaseDC(null_mut(), screen);
            pixels?
        };
        game.focused().then_some(Self { x, y, w, h, gray })
    }
}
impl Reader {
    pub fn new(lang: &str) -> Result<Self> {
        Ok(Self(OcrEngine::TryCreateFromLanguage(
            &Language::CreateLanguage(&HSTRING::from(lang))?,
        )?))
    }
    pub fn read(&self, frame: &Frame) -> Result<Vec<Line>> {
        let buf = CryptographicBuffer::CreateFromByteArray(&frame.gray)?;
        let bmp =
            SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Gray8, frame.w, frame.h)?;
        let result = self.0.RecognizeAsync(&bmp)?.join()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            let mut x = frame.w;
            let mut y = frame.h;
            let (mut right, mut bottom) = (0, 0);
            for word in line.Words()? {
                let rect = word.BoundingRect()?;
                x = x.min(rect.X as i32);
                y = y.min(rect.Y as i32);
                right = right.max((rect.X + rect.Width) as i32);
                bottom = bottom.max((rect.Y + rect.Height) as i32);
            }
            if right > x && bottom > y {
                let text = line
                    .Text()?
                    .to_string()
                    .split_whitespace()
                    .collect::<String>()
                    .to_lowercase();
                lines.push(Line {
                    text,
                    x: x + frame.x,
                    y: y + frame.y,
                    w: right - x,
                    h: bottom - y,
                });
            }
        }
        Ok(lines)
    }
}
