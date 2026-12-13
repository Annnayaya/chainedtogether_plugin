use std::{mem::size_of, path::Path, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn init_dpi() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
pub fn down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    window: HWND,
    pid: u32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn is_game_process(pid: u32) -> bool {
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return false;
        }
    }
    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    Path::new(&path)
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("ChainedTogether-Win64-Shipping.exe"))
}

impl Game {
    fn current() -> Option<Self> {
        let mut pid = 0;
        let mut r = RECT::default();
        let mut pt = POINT::default();
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null()
                || IsIconic(window) != 0
                || GetWindowThreadProcessId(window, &mut pid) == 0
                || GetClientRect(window, &mut r) == 0
                || ClientToScreen(window, &mut pt) == 0
                || r.right < 640
                || r.bottom < 360
            {
                return None;
            }
            Some(Self {
                window,
                pid,
                x: pt.x,
                y: pt.y,
                w: r.right,
                h: r.bottom,
            })
        }
    }

    pub fn foreground() -> Option<Self> {
        Self::current().filter(|g| is_game_process(g.pid))
    }

    pub fn focused(self) -> bool {
        !crate::STOP.load(std::sync::atomic::Ordering::Relaxed) && Self::current() == Some(self)
    }

    fn point(self, x: i32, y: i32) -> Result<POINT, &'static str> {
        let pt = POINT {
            x: self.x + x,
            y: self.y + y,
        };
        if !self.focused() || unsafe { WindowFromPoint(pt) } != self.window || down(VK_LBUTTON) {
            return Err("窗口已变化，或鼠标正在使用");
        }
        Ok(pt)
    }

    pub fn aim(self, x: i32, y: i32) -> Result<(), &'static str> {
        let pt = self.point(x, y)?;
        if unsafe { SetCursorPos(pt.x, pt.y) } == 0 {
            return Err("无法定位鼠标");
        }
        Ok(())
    }

    pub fn click(self, x: i32, y: i32) -> Result<(), &'static str> {
        let pt = self.point(x, y)?;
        let mut actual = POINT::default();
        if unsafe { GetCursorPos(&mut actual) } == 0 || actual.x != pt.x || actual.y != pt.y {
            return Err("鼠标已移动，取消点击");
        }
        let mouse = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        send(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)])
    }

    pub fn pause(self) -> Result<(), &'static str> {
        if !self.focused()
            || [VK_MENU, VK_CONTROL, VK_SHIFT, VK_LWIN, VK_RWIN, VK_ESCAPE]
                .into_iter()
                .any(down)
        {
            return Err("窗口已切换或有其他按键按下");
        }
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wScan: 1,
                    dwFlags: KEYEVENTF_SCANCODE | flags,
                    ..Default::default()
                },
            },
        };
        send(&[key(0)])?;
        sleep(Duration::from_millis(100));
        send(&[key(KEYEVENTF_KEYUP)])
    }
}

fn send(events: &[INPUT]) -> Result<(), &'static str> {
    let count = unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if count as usize == events.len() {
        Ok(())
    } else {
        Err("Windows 未接受操作，请检查游戏与助手的权限是否相同")
    }
}
