#![windows_subsystem = "windows"]

mod win;

use std::fs::{self, File, OpenOptions};
use std::ops::ControlFlow;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use anyhow::Context;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use trcc_core::config;

use trcc_core::player::{self, Command, Status};
use trcc_core::usb::UsbTransport;
use trcc_core::{Lcd, autostart, screen};

const TOOLTIP_MAX: usize = 120;
const UI_EXE: &str = "Thermalright-Lite-Launcher.exe";

type Shared<T> = Arc<Mutex<T>>;

fn main() {
    if let Err(e) = run()
        && let Ok(dir) = config::app_dir()
    {
        let _ = fs::write(dir.join("tray-error.log"), format!("{e:#}\n"));
    }
}

fn next_profile(dir: &Path) {
    let mut ids = Vec::new();
    if let Ok(entries) = fs::read_dir(dir.join("profiles")) {
        for entry in entries.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            if screen::valid_id(&id) && entry.path().join("settings").exists() {
                ids.push(id);
            }
        }
    }
    ids.sort();
    let current = screen::active(dir).unwrap_or_default();
    if let Some(id) = ids.iter().find(|s| **s > current).or(ids.first()) {
        let _ = screen::publish(&dir.join("active"), id.as_bytes());
    }
}

fn run() -> anyhow::Result<()> {
    let dir = config::app_dir()?;
    fs::create_dir_all(&dir)?;
    let Some(_lock) = single_instance(&dir) else {
        return Ok(());
    };
    screen::publish(&dir.join("panel"), "连接中".as_bytes())?;
    screen::publish(&dir.join("state"), "等待画面".as_bytes())?;
    let ui = win::LoopHandle::current();
    let status: Shared<Status> = Arc::new(Mutex::new(Status::Idle));
    let (player_tx, player_rx) = mpsc::channel();
    let load = {
        let tx = player_tx.clone();
        let folder = dir.clone();
        move || {
            let source = screen::active(&folder).map(|id| folder.join("profiles").join(id));
            let _ = tx.send(Command::Load(source));
        }
    };
    let _watcher = screen::observe(&dir.join("active"), load.clone())?;
    spawn_player(player_rx, Arc::clone(&status), ui, dir.clone())?;
    load();
    let exe = std::env::current_exe()?;
    let status_item = MenuItem::new("正在启动", false, None);
    let open_window = MenuItem::new("打开 Thermalright-Lite-Launcher", true, None);
    let pause = MenuItem::new("暂停", true, None);
    let next = MenuItem::new("下一套方案", true, None);
    let reload = MenuItem::new("重新连接", true, None);
    let open_folder = MenuItem::new("打开数据目录", true, None);
    let start_with_windows =
        CheckMenuItem::new("开机启动", true, autostart::is_enabled(&exe), None);
    let quit = MenuItem::new("退出", true, None);
    let menu = Menu::with_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &open_window,
        &pause,
        &next,
        &reload,
        &open_folder,
        &start_with_windows,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Thermalright-Lite-Launcher")
        .with_icon(icon()?)
        .build()
        .context("could not create the tray icon")?;

    let mut paused = false;
    let mut shown = String::new();
    win::run(|| {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *quit.id() {
                let _ = player_tx.send(Command::Quit);
                return ControlFlow::Break(());
            } else if event.id == *open_window.id() {
                if let Some(dir) = exe.parent() {
                    let _ = std::process::Command::new(dir.join(UI_EXE)).spawn();
                }
            } else if event.id == *pause.id() {
                paused = !paused;
                let _ = player_tx.send(if paused {
                    Command::Pause
                } else {
                    Command::Resume
                });
                pause.set_text(if paused { "继续" } else { "暂停" });
            } else if event.id == *next.id() {
                next_profile(&dir);
            } else if event.id == *reload.id() {
                let _ = player_tx.send(Command::Reconnect);
            } else if event.id == *open_folder.id() {
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            } else if event.id == *start_with_windows.id() {
                let wanted = start_with_windows.is_checked();
                if autostart::set(&exe, wanted).is_err() {
                    start_with_windows.set_checked(!wanted);
                }
            }
        }
        let text = describe(&lock(&status));
        if text != shown {
            status_item.set_text(&text);
            let tip: String = format!("Thermalright-Lite-Launcher · {text}")
                .chars()
                .take(TOOLTIP_MAX)
                .collect();
            let _ = tray.set_tooltip(Some(tip));
            shown = text;
        }
        ControlFlow::Continue(())
    });
    Ok(())
}

fn spawn_player(
    commands: Receiver<Command>,
    status: Shared<Status>,
    ui: win::LoopHandle,
    dir: PathBuf,
) -> std::io::Result<()> {
    thread::Builder::new()
        .name("player".into())
        .spawn(move || {
            if std::env::var_os("THERMALRIGHT_LITE_LAUNCHER_OFFLINE").is_some() {
                let _ = screen::publish(&dir.join("panel"), "离线测试".as_bytes());
                let _ = screen::publish(&dir.join("state"), "仅预览 · USB 已禁用".as_bytes());
                *lock(&status) = Status::Disconnected("离线测试 · USB 已禁用".into());
                ui.wake();
                return;
            }
            player::run(
                || {
                    let lcd = Lcd::connect(UsbTransport::open()?)?;
                    let p = lcd.panel();
                    let model = if p.width == 640 {
                        "雷神之锤 360"
                    } else {
                        "兼容面板"
                    };
                    let _ = screen::publish(
                        &dir.join("panel"),
                        format!(
                            "{model} · {}×{} · PM {} / SUB {}",
                            p.width,
                            p.height,
                            lcd.info().pm,
                            lcd.info().sub
                        )
                        .as_bytes(),
                    );
                    let _ = config::Config {
                        width: p.width,
                        ..Default::default()
                    }
                    .save(&dir.join("config.toml"));
                    Ok(lcd)
                },
                &commands,
                player::REFRESH,
                |s| {
                    if matches!(s, Status::Disconnected(_)) {
                        let _ = screen::publish(&dir.join("panel"), "未连接".as_bytes());
                    }
                    let _ = screen::publish(&dir.join("state"), describe(s).as_bytes());
                    *lock(&status) = s.clone();
                    ui.wake();
                },
            );
        })?;
    Ok(())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Holding this file open without sharing keeps a second copy from starting.
fn single_instance(dir: &Path) -> Option<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join(config::TRAY_LOCK))
        .ok()
}

fn describe(status: &Status) -> String {
    match status {
        Status::Idle => "等待画面".into(),
        Status::Showing => "正在播放".into(),
        Status::Paused => "已暂停".into(),
        Status::Disconnected(e) => format!("未连接 · {e}"),
        Status::Invalid(e) => format!("缓存错误 · {e}"),
    }
}

/// A small square "screen" drawn in code, so no image file ships with the app.
fn icon() -> anyhow::Result<Icon> {
    const S: u32 = 32;
    let mut rgba = Vec::with_capacity((S * S * 4) as usize);
    for y in 0..S {
        for x in 0..S {
            let edge = !(3..S - 3).contains(&x) || !(3..S - 3).contains(&y);
            let corner = !(3..S - 3).contains(&x) && !(3..S - 3).contains(&y);
            let wave =
                (i64::from(y) - (20 - i64::from(x) / 3)).abs() <= 1 && (6..S - 6).contains(&x);
            let px: [u8; 4] = if corner {
                [0, 0, 0, 0]
            } else if edge {
                [235, 235, 235, 255]
            } else if wave {
                [96, 205, 255, 255]
            } else {
                [24, 24, 24, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    Ok(Icon::from_rgba(rgba, S, S)?)
}
