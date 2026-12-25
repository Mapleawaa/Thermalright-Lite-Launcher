#![windows_subsystem = "windows"]
#![allow(clippy::needless_pass_by_value)]

use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    DragDropEvent, Emitter, Manager, State, WindowEvent,
    ipc::{InvokeBody, Request, Response},
};
use tauri_plugin_dialog::DialogExt;
use trcc_core::{
    autostart, clip, config,
    protocol::{COMPAT, PRIMARY},
    screen,
};

type Result<T> = std::result::Result<T, String>;
const TYPES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "bmp", "avif", "gif", "mp4"];
const MAX_BYTES: u64 = 128 * 1024 * 1024;
struct App {
    dir: PathBuf,
    tray: PathBuf,
    draft: Mutex<Option<Draft>>,
}
struct Draft {
    path: PathBuf,
    id: String,
    files: [File; 2],
    count: usize,
}

fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
fn child(root: &Path, key: &str) -> Result<PathBuf> {
    if !screen::valid_id(key) {
        return Err("无效编号".into());
    }
    Ok(root.join(key))
}
fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn running(dir: &Path) -> bool {
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(dir.join(config::TRAY_LOCK))
        .is_err_and(|e| e.raw_os_error() == Some(32))
}
fn folders(dir: &Path) -> Vec<String> {
    let mut ids: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|k| screen::valid_id(k))
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids
}
#[derive(Serialize)]
struct Item {
    id: String,
    name: String,
    favorite: bool,
}
#[derive(Serialize)]
struct View {
    assets: Vec<Item>,
    profiles: Vec<(String, String)>,
    current: Option<String>,
    boot: bool,
    running: bool,
    panel: String,
    status: String,
}
#[tauri::command]
fn state(app: State<App>) -> View {
    let assets = app.dir.join("assets");
    let profiles = app.dir.join("profiles");
    View {
        assets: folders(&assets)
            .into_iter()
            .filter_map(|id| {
                let dir = assets.join(&id);
                let name = text(&dir.join("name"));
                (!name.is_empty()).then(|| Item {
                    id,
                    name,
                    favorite: dir.join("favorite").exists(),
                })
            })
            .collect(),
        profiles: folders(&profiles)
            .into_iter()
            .map(|id| {
                let cfg = text(&profiles.join(&id).join("settings"));
                (id, cfg)
            })
            .collect(),
        current: screen::active(&app.dir),
        boot: autostart::is_enabled(&app.tray),
        running: running(&app.dir),
        panel: text(&app.dir.join("panel")),
        status: text(&app.dir.join("state")),
    }
}
fn import(dir: &Path, path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !TYPES.contains(&ext.as_str()) || !path.is_file() {
        return Err("请选择图片、GIF 或 MP4 文件".into());
    }
    let source = File::open(path).map_err(msg)?;
    if !(1..=MAX_BYTES).contains(&source.metadata().map_err(msg)?.len()) {
        return Err("素材大小应在 1 字节至 128 MiB 之间".into());
    }
    let key = id();
    let target = dir.join("assets").join(&key);
    fs::create_dir(&target).map_err(msg)?;
    let result = (|| {
        let mut out = File::create(target.join("source")).map_err(msg)?;
        if std::io::copy(&mut source.take(MAX_BYTES + 1), &mut out).map_err(msg)? > MAX_BYTES {
            return Err("素材过大".to_string());
        }
        fs::write(
            target.join("name"),
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_bytes(),
        )
        .map_err(msg)
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(target);
        return Err(e);
    }
    Ok(key)
}
#[tauri::command]
async fn pick(handle: tauri::AppHandle) -> Result<Vec<String>> {
    let files = handle
        .dialog()
        .file()
        .add_filter("图片与视频", &TYPES)
        .blocking_pick_files()
        .unwrap_or_default();
    files
        .into_iter()
        .map(|file| import(&handle.state::<App>().dir, &file.into_path().map_err(msg)?))
        .collect()
}
#[tauri::command]
fn media(app: State<App>, key: String, thumb: bool) -> Result<Response> {
    let path = child(&app.dir.join("assets"), &key)?.join(if thumb { "thumb" } else { "source" });
    let file = File::open(path).map_err(msg)?;
    let limit = if thumb { 1024 * 1024 } else { MAX_BYTES };
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(msg)?;
    if bytes.len() as u64 > limit {
        return Err("文件过大".into());
    }
    Ok(Response::new(bytes))
}
#[tauri::command]
fn favorite(app: State<App>, key: String) -> Result<()> {
    let path = child(&app.dir.join("assets"), &key)?.join("favorite");
    if path.exists() {
        fs::remove_file(path)
    } else {
        fs::write(path, [])
    }
    .map_err(msg)
}
#[tauri::command]
fn remove(app: State<App>, key: String, profile: bool) -> Result<()> {
    if profile && screen::active(&app.dir).as_deref() == Some(&key) {
        return Err("请先切换到其他方案或停止播放".into());
    }
    let root = app.dir.join(if profile { "profiles" } else { "assets" });
    fs::remove_dir_all(child(&root, &key)?).map_err(msg)
}
#[tauri::command]
fn activate(app: State<App>, key: String) -> Result<()> {
    if !key.is_empty()
        && !child(&app.dir.join("profiles"), &key)?
            .join("settings")
            .is_file()
    {
        return Err("方案不存在".into());
    }
    screen::publish(&app.dir.join("active"), key.as_bytes()).map_err(msg)
}
#[tauri::command]
fn boot(app: State<App>, enabled: bool) -> Result<()> {
    autostart::set(&app.tray, enabled).map_err(msg)
}
#[tauri::command]
fn start(app: State<App>) -> Result<()> {
    if !running(&app.dir) {
        std::process::Command::new(&app.tray).spawn().map_err(msg)?;
    }
    Ok(())
}
#[tauri::command]
fn begin(app: State<App>, settings: String, video: bool) -> Result<()> {
    if settings.len() > 8192 {
        return Err("参数过长".into());
    }
    let mut draft = app.draft.lock().map_err(msg)?;
    if draft.is_some() {
        return Err("已有导出任务".into());
    }
    let key = id();
    let path = app.dir.join(format!("draft-{key}"));
    fs::create_dir(&path).map_err(msg)?;
    fs::write(path.join("settings"), settings).map_err(msg)?;
    if video {
        fs::write(path.join("video"), []).map_err(msg)?;
    }
    let files = [
        File::create(path.join("640.bin")).map_err(msg)?,
        File::create(path.join("480.bin")).map_err(msg)?,
    ];
    *draft = Some(Draft {
        path,
        id: key,
        files,
        count: 0,
    });
    Ok(())
}
fn number(data: &[u8]) -> Result<usize> {
    Ok(u32::from_le_bytes(data.get(..4).ok_or("记录不完整")?.try_into().map_err(msg)?) as usize)
}
impl Draft {
    fn push(&mut self, data: &[u8]) -> Result<()> {
        if self.count >= clip::FRAME_LIMIT {
            return Err("帧数超过 3600".into());
        }
        let delay = u32::try_from(number(data)?).map_err(msg)?;
        let end = 8 + number(&data[4..])?;
        let first = data.get(8..end).ok_or("帧长度无效")?;
        clip::append(&mut self.files[0], delay, first, PRIMARY).map_err(msg)?;
        clip::append(&mut self.files[1], delay, &data[end..], COMPAT).map_err(msg)?;
        self.count += 1;
        Ok(())
    }
}
#[tauri::command]
fn append(app: State<App>, request: Request<'_>) -> Result<()> {
    let InvokeBody::Raw(data) = request.body() else {
        return Err("需要二进制数据".into());
    };
    if let Some(key) = request.headers().get("x-thumbnail") {
        if data.len() > 1024 * 1024 {
            return Err("缩略图过大".into());
        }
        return fs::write(
            child(&app.dir.join("assets"), key.to_str().map_err(msg)?)?.join("thumb"),
            data,
        )
        .map_err(msg);
    }
    app.draft
        .lock()
        .map_err(msg)?
        .as_mut()
        .ok_or("没有导出任务")?
        .push(data)
}
#[tauri::command]
fn finish(app: State<App>, save: bool) -> Result<()> {
    let Some(mut draft) = app.draft.lock().map_err(msg)?.take() else {
        return Ok(());
    };
    for file in &mut draft.files {
        file.flush().map_err(msg)?;
    }
    drop(draft.files);
    if !save || draft.count == 0 {
        return fs::remove_dir_all(draft.path).map_err(msg);
    }
    fs::rename(&draft.path, app.dir.join("profiles").join(&draft.id)).map_err(msg)?;
    activate(app, draft.id)
}
fn run() -> Result<()> {
    let dir = config::app_dir().map_err(msg)?;
    for sub in ["assets", "profiles"] {
        fs::create_dir_all(dir.join(sub)).map_err(msg)?;
    }
    let tray = std::env::current_exe()
        .map_err(msg)?
        .with_file_name("Thermalright-Lite-Launcher-Tray.exe");
    let app = App {
        dir: dir.clone(),
        tray,
        draft: Mutex::default(),
    };
    if !running(&dir) {
        std::process::Command::new(&app.tray).spawn().map_err(msg)?;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .setup(move |app| {
            let mut watchers = Vec::new();
            for name in ["panel", "state", "active"] {
                let handle = app.handle().clone();
                let listener = screen::observe(&dir.join(name), move || {
                    let _ = handle.emit("changed", ());
                })?;
                watchers.push(listener);
            }
            app.manage(Mutex::new(watchers));
            Ok(())
        })
        .on_window_event(|win, e| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = e {
                for path in paths {
                    let added = import(&win.state::<App>().dir, path);
                    let _ = win.emit("added", added);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            state, pick, media, favorite, remove, activate, boot, start, begin, append, finish
        ])
        .run(tauri::generate_context!())
        .map_err(msg)
}
fn main() {
    if let Err(e) = run()
        && let Ok(dir) = config::app_dir()
    {
        let _ = fs::write(dir.join("ui-error.log"), e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_is_independent_and_paths_are_scoped() {
        let root = std::env::temp_dir().join(id());
        fs::create_dir_all(root.join("assets")).unwrap();
        let source = root.join("测试.png");
        fs::write(&source, b"abc").unwrap();
        let key = import(&root, &source).unwrap();
        fs::remove_file(source).unwrap();
        assert_eq!(
            fs::read(root.join("assets").join(key).join("source")).unwrap(),
            b"abc"
        );
        assert!(child(&root, "../config").is_err());
        assert!(child(&root, "C:\\Windows").is_err());
        assert!(number(&[0, 1]).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
