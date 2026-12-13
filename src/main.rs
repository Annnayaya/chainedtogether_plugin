#![windows_subsystem = "windows"]

mod action;
mod game;
mod glass;
mod input;
mod ui;
mod vision;

use game::Game;
use input::{Devices, KEYBOARD, Trigger, VIEW};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU16, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    },
    core::w,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Status {
    pads: usize,
    focused: bool,
    source: Option<usize>,
    message: &'static str,
    error: bool,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    pads: 0,
    focused: false,
    source: None,
    message: "正在初始化…",
    error: false,
});
static BINDING: AtomicU16 = AtomicU16::new(VIEW);
static STOP: AtomicBool = AtomicBool::new(false);

fn monitor() -> Result<(), &'static str> {
    game::init_dpi();
    let _runtime = vision::Runtime::new().map_err(|_| "无法初始化 Windows 文字识别")?;
    let reader = vision::Reader::new("zh-Hans-CN")
        .or_else(|_| vision::Reader::new("en-US"))
        .map_err(|_| "请安装 Windows 中文或英文 OCR 语言包")?;
    let mut devices = Devices::default();
    let mut shortcut = input::Shortcut::default();
    let mut binding = VIEW;
    let mut trigger = Trigger::default();
    let clock = Instant::now();
    let millis = || clock.elapsed().as_millis() as u64;
    let mut status = Status {
        message: "等待在游戏中触发",
        ..Status::default()
    };
    let mut game = None::<Game>;
    while !STOP.load(Relaxed) {
        let now = millis();
        devices.poll(now);
        status.pads = devices.count();
        let selected = BINDING.load(Relaxed);
        if selected != binding {
            trigger.reset();
            binding = selected;
        }
        if !game.is_some_and(Game::focused) {
            trigger.reset();
            game = Game::foreground();
            shortcut.focus(game.is_some());
        }
        status.focused = game.is_some();
        if let Some(g) = game
            && let Some(index) = trigger.update(now, devices.pressed(binding, shortcut.pressed()))
        {
            status.source = Some(index);
            status.message = "正在定位最高解锁点…";
            status.error = false;
            *STATUS.lock().unwrap() = status;
            match action::go(g, &reader) {
                Ok(()) => status.message = "已点击最高解锁点，菜单已关闭",
                Err(reason) => {
                    status.message = reason;
                    status.error = true;
                }
            }
            trigger.completed(millis());
        }
        *STATUS.lock().unwrap() = status;
        thread::sleep(Duration::from_millis(if game.is_some() { 12 } else { 180 }));
    }
    Ok(())
}

fn main() {
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, w!("Local\\ChainedReturn.Rust.1")) };
    if mutex.is_null() {
        return ui::alert("无法创建实例锁");
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        ui::restore();
        unsafe {
            CloseHandle(mutex);
        }
        return;
    }
    let worker = thread::spawn(|| {
        if let Err(message) = monitor() {
            *STATUS.lock().unwrap() = Status {
                error: true,
                message,
                ..Status::default()
            };
        }
    });
    ui::run();
    STOP.store(true, Relaxed);
    let _ = worker.join();
    unsafe {
        CloseHandle(mutex);
    }
}
