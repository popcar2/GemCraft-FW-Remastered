//! AIR: flash.filesystem (File, FileStream, FileMode) and NativeApplication.
//!
//! The game keeps its saves in `File.applicationStorageDirectory`. That is
//! AIR's own folder on Windows (`%APPDATA%\<app id>\Local Store`), so
//! existing saves keep working; on Linux it is
//! `~/.local/share/Gemcraft-FW-Remastered/Local Store`, filled once from
//! the game's Proton prefix if the Windows version was played there.
//!
//! The game also writes copies of the saves to GCFW-backup1 and
//! GCFW-backup2 in the player's Documents folder.
//!
//! `GCFW_SAVE_DIR` replaces the save folder, and its `Documents` subfolder
//! the player's (tests use it).

use std::path::{Path, PathBuf};

use super::events::{ext, fd};
use super::*;
use crate::builtins::bytearray::{ByteArrayData, FileBinding};
use crate::native_any;

static GAME_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static APP_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Where the game's files are. Called before the game starts.
pub fn configure(game_dir: PathBuf) {
    let _ = GAME_DIR.set(game_dir);
}

fn game_dir() -> Option<PathBuf> {
    GAME_DIR.get().cloned()
}

/// The game's own icon, from the player's game folder: the largest PNG of
/// application.xml's `<icon>` as (side, straight RGBA), if it is there.
pub fn icon() -> Option<(usize, Vec<u8>)> {
    let dir = game_dir()?;
    let xml = std::fs::read_to_string(dir.join("META-INF/AIR/application.xml")).ok()?;
    let list = xml.split_once("<icon>")?.1.split_once("</icon>")?.0;
    let files = list.split("<image").skip(1).filter_map(|t| Some(t.split_once('>')?.1.split_once("</")?.0.trim()));
    files
        .filter_map(|f| {
            let (w, h, px) = crate::render::png::decode(&std::fs::read(dir.join(f)).ok()?)?;
            (w == h).then_some((w as usize, px))
        })
        .max_by_key(|(n, _)| *n)
}

/// The AIR application id (`<id>` in META-INF/AIR/application.xml), which
/// names AIR's storage folder.
pub fn app_id() -> &'static str {
    APP_ID.get_or_init(|| {
        let xml = game_dir().and_then(|d| std::fs::read_to_string(d.join("META-INF/AIR/application.xml")).ok()).unwrap_or_default();
        // the application's own <id>, a direct child of <application>
        xml.split("<id>")
            .nth(1)
            .and_then(|r| r.split("</id>").next())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.contains(['/', '\\', '<']))
            .unwrap_or_else(|| "GCFW".to_string())
    })
}

pub fn storage_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("GCFW_SAVE_DIR") {
        return PathBuf::from(d);
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join(app_id()).join("Local Store");
        }
    }
    data_base().join(crate::launch::APP_DIR).join("Local Store")
}

/// Linux: `$XDG_DATA_HOME`, else `~/.local/share`.
fn data_base() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Linux: fill an empty save folder once from the game's Proton prefix
/// (saves made by the Windows version under Proton). Existing files are
/// never overwritten.
pub fn import_proton_saves() {
    if !cfg!(target_os = "linux") || std::env::var_os("GCFW_SAVE_DIR").is_some() {
        return;
    }
    let dst = storage_dir();
    if has_files(&dst) {
        return;
    }
    let Some(game) = game_dir() else { return };
    let Some(src) = proton_storage(&game) else { return };
    match copy_missing(&src, &dst) {
        Ok(0) => {}
        Ok(n) => eprintln!("[saves] copied {n} file(s) from the Proton prefix ({})", src.display()),
        Err(e) => eprintln!("[saves] could not copy all the Proton saves from {}: {e}", src.display()),
    }
}

/// steamapps/compatdata/<app>/pfx/.../AppData/Roaming/<id>/Local Store for
/// a game in steamapps/common/<game>.
fn proton_storage(game: &Path) -> Option<PathBuf> {
    let steamapps = game.ancestors().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("steamapps")))?;
    let app: u32 = std::fs::read_to_string(game.join("steam_appid.txt")).ok()?.trim().parse().ok()?;
    let d = steamapps
        .join("compatdata")
        .join(app.to_string())
        .join("pfx/drive_c/users/steamuser/AppData/Roaming")
        .join(app_id())
        .join("Local Store");
    d.is_dir().then_some(d)
}

fn has_files(d: &Path) -> bool {
    std::fs::read_dir(d).map(|rd| rd.flatten().next().is_some()).unwrap_or(false)
}

/// A copy of the file `from` at `to`, never half of one.
fn copy_whole(from: &Path, to: &Path) -> std::io::Result<()> {
    crate::files::write_whole(to, &std::fs::read(from)?)
}

/// Copy the files of `src` (recursively) that `dst` lacks. Returns how many.
/// One that cannot be copied does not keep the others back: the error is
/// returned once the rest are done.
fn copy_missing(src: &Path, dst: &Path) -> std::io::Result<usize> {
    let mut n = 0;
    let mut failed = None;
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let (from, to) = (e.path(), dst.join(e.file_name()));
        let ty = e.file_type()?;
        if ty.is_dir() {
            match copy_missing(&from, &to) {
                Ok(k) => n += k,
                Err(e) => failed = failed.or(Some(e)),
            }
        } else if ty.is_file() && !to.exists() {
            match copy_whole(&from, &to) {
                Ok(()) => n += 1,
                Err(e) => failed = failed.or(Some(e)),
            }
        }
    }
    failed.map_or(Ok(n), Err)
}

fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default()
}

/// The player's Documents folder.
fn documents() -> PathBuf {
    if let Some(d) = std::env::var_os("GCFW_SAVE_DIR") {
        return PathBuf::from(d).join("Documents");
    }
    system_documents().unwrap_or_else(|| home().join("Documents"))
}

/// Where Windows keeps it (it can be moved, to OneDrive for one).
#[cfg(windows)]
fn system_documents() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFolderPathW(hwnd: *mut u8, csidl: i32, token: *mut u8, flags: u32, path: *mut u16) -> i32;
    }
    const CSIDL_PERSONAL: i32 = 5;
    let mut buf = [0u16; 260];
    let hr = unsafe { SHGetFolderPathW(std::ptr::null_mut(), CSIDL_PERSONAL, std::ptr::null_mut(), 0, buf.as_mut_ptr()) };
    let n = buf.iter().position(|&c| c == 0)?;
    (hr >= 0 && n > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
}

/// XDG_DOCUMENTS_DIR of ~/.config/user-dirs.dirs (it can be moved, and its
/// name depends on the language).
#[cfg(not(windows))]
fn system_documents() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    documents_entry(&std::fs::read_to_string(config.join("user-dirs.dirs")).ok()?, &home())
}

#[cfg(not(windows))]
fn documents_entry(dirs: &str, home: &Path) -> Option<PathBuf> {
    let v = dirs.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME") {
        Some(r) => home.join(r.trim_start_matches('/')),
        None => PathBuf::from(v),
    };
    p.is_absolute().then_some(p)
}

pub struct FileData {
    pub path: PathBuf,
}

impl NativeData for FileData {
    native_any!();
}

fn file_path(v: Val) -> RF<PathBuf> {
    ext::<FileData>(v).map(|f| f.path.clone()).ok_or_else(|| throw_error(ErrKind::Type, "Error #1034: not a File."))
}

fn new_file(p: PathBuf) -> R {
    let o = new_obj(cls().file);
    let v = Val::obj(o);
    fd(v)?.ext = Some(Box::new(FileData { path: p }));
    Ok(v)
}

/// "app-storage:/x", "app:/x", "file:///x" or a native path.
fn parse_path(s: &str) -> PathBuf {
    if let Some(r) = s.strip_prefix("app-storage:/") {
        return storage_dir().join(r.trim_start_matches('/'));
    }
    if let Some(r) = s.strip_prefix("app:/") {
        return app_dir().join(r.trim_start_matches('/'));
    }
    if let Some(r) = s.strip_prefix("file://") {
        return PathBuf::from(r);
    }
    PathBuf::from(s)
}

/// copyTo, moveTo and writing make the folders that are missing.
fn make_parent(p: &Path) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
}

fn io_error(msg: &str) -> Thrown {
    throw_error(ErrKind::Io, msg)
}

fn install_file(c: &mut Classes) {
    let f = define_class("flash.filesystem", "File", c.event_dispatcher);
    c.file = f;
    unsafe {
        (*f).native_ctor = Some(|t, a| {
            let p = if arg(a, 0).is_nullish() { PathBuf::new() } else { parse_path(&arg_string(a, 0)?) };
            fd(t)?.ext = Some(Box::new(FileData { path: p }));
            Ok(Val::UNDEF)
        });
    }
    sgetter(f, "applicationStorageDirectory", |_, _| {
        let d = storage_dir();
        let _ = std::fs::create_dir_all(&d);
        new_file(d)
    });
    sgetter(f, "applicationDirectory", |_, _| new_file(app_dir()));
    sgetter(f, "userDirectory", |_, _| new_file(home()));
    sgetter(f, "documentsDirectory", |_, _| new_file(documents()));
    sgetter(f, "desktopDirectory", |_, _| new_file(home().join("Desktop")));
    sgetter(f, "separator", |_, _| ok_str(std::path::MAIN_SEPARATOR_STR));
    method(f, "resolvePath", |t, a| {
        let base = file_path(t)?;
        let rel = arg_string(a, 0)?;
        let mut p = base;
        for part in rel.split(['/', '\\']) {
            match part {
                "" | "." => {}
                ".." => {
                    p.pop();
                }
                x => p.push(x),
            }
        }
        new_file(p)
    });
    getter(f, "exists", |t, _| Ok(Val::bool(file_path(t)?.exists())));
    getter(f, "isDirectory", |t, _| Ok(Val::bool(file_path(t)?.is_dir())));
    getter(f, "isHidden", |_, _| Ok(Val::FALSE));
    getter(f, "size", |t, _| Ok(Val::num(std::fs::metadata(file_path(t)?).map(|m| m.len() as f64).unwrap_or(0.0))));
    accessor(
        f,
        "nativePath",
        |t, _| ok_str(&file_path(t)?.to_string_lossy()),
        |t, a| {
            let p = PathBuf::from(arg_string(a, 0)?);
            if let Some(d) = ext::<FileData>(t) {
                d.path = p;
            }
            Ok(Val::UNDEF)
        },
    );
    getter(f, "url", |t, _| ok_str(&format!("file://{}", file_path(t)?.to_string_lossy().replace('\\', "/"))));
    getter(f, "name", |t, _| ok_str(&file_path(t)?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    getter(f, "extension", |t, _| {
        Ok(match file_path(t)?.extension() {
            Some(e) => str_val(&e.to_string_lossy()),
            None => Val::NULL,
        })
    });
    getter(f, "parent", |t, _| match file_path(t)?.parent() {
        Some(p) => new_file(p.to_path_buf()),
        None => Ok(Val::NULL),
    });
    method(f, "createDirectory", |t, _| {
        std::fs::create_dir_all(file_path(t)?).map_err(|e| io_error(&format!("Error #3001: {e}")))?;
        Ok(Val::UNDEF)
    });
    method(f, "deleteFile", |t, _| {
        std::fs::remove_file(file_path(t)?).map_err(|_| io_error("Error #3003: File or directory does not exist."))?;
        Ok(Val::UNDEF)
    });
    method(f, "deleteDirectory", |t, a| {
        let p = file_path(t)?;
        let r = if arg_bool(a, 0, false) { std::fs::remove_dir_all(p) } else { std::fs::remove_dir(p) };
        r.map_err(|_| io_error("Error #3003: File or directory does not exist."))?;
        Ok(Val::UNDEF)
    });
    method(f, "copyTo", |t, a| {
        let src = file_path(t)?;
        let dst = file_path(arg(a, 0))?;
        if dst.exists() && !arg_bool(a, 1, false) {
            return Err(io_error("Error #3002: File or directory exists."));
        }
        make_parent(&dst);
        std::fs::copy(src, dst).map_err(|_| io_error("Error #3003: File or directory does not exist."))?;
        Ok(Val::UNDEF)
    });
    method(f, "moveTo", |t, a| {
        let src = file_path(t)?;
        let dst = file_path(arg(a, 0))?;
        if dst.exists() && !arg_bool(a, 1, false) {
            return Err(io_error("Error #3002: File or directory exists."));
        }
        make_parent(&dst);
        std::fs::rename(src, dst).map_err(|_| io_error("Error #3003: File or directory does not exist."))?;
        Ok(Val::UNDEF)
    });
    method(f, "getDirectoryListing", |t, _| {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(file_path(t)?)
            .map_err(|_| io_error("Error #3003: File or directory does not exist."))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        let items = entries.into_iter().map(new_file).collect::<RF<Vec<Val>>>()?;
        Ok(Val::obj(vm().new_array(items)))
    });
    method(f, "toString", |_, _| ok_str("[object File]"));

    enum_class(
        "flash.filesystem",
        "FileMode",
        &[("READ", "read"), ("WRITE", "write"), ("APPEND", "append"), ("UPDATE", "update")],
    );
}

fn stream(t: Val) -> RF<&'static mut ByteArrayData> {
    crate::builtins::bytearray::ba(t)
}

fn flush(b: &mut ByteArrayData) -> RF<()> {
    if let Some(f) = &b.file {
        if f.writable {
            // (a crash never leaves a half-written save)
            crate::files::write_whole(&f.path, &b.data).map_err(|e| io_error(&format!("Error #3013: {e}")))?;
        }
    }
    Ok(())
}

fn install_file_stream(c: &mut Classes) {
    let s = define_class("flash.filesystem", "FileStream", c.event_dispatcher);
    unsafe {
        (*s).alloc = Some(|_| ObjKind::ByteArray(ByteArrayData::default()));
        // the read/write API is ByteArray's
        let ba = class_named("flash.utils::ByteArray");
        let copies: Vec<(*mut Str, NsId, Binding)> = (*ba)
            .itraits
            .by_name
            .iter()
            .flat_map(|(n, v)| v.iter().map(move |(ns, b)| (*n, *ns, *b)))
            .collect();
        for (n, ns, b) in copies {
            let name = (*n).to_string_lossy();
            if name.starts_with("read")
                || name.starts_with("write")
                || ["bytesAvailable", "position", "endian", "objectEncoding"].contains(&name.as_str())
            {
                (*s).itraits.set(n, ns, b);
            }
        }
    }
    method(s, "open", |t, a| {
        let path = file_path(arg(a, 0))?;
        let mode = arg_string(a, 1)?;
        let b = stream(t)?;
        let existing = std::fs::read(&path);
        // a file that is there but cannot be read now (another program has
        // it open) must not be taken for an empty one and written back so
        let or_new = |r: std::io::Result<Vec<u8>>| match r {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_error(&format!("Error #3013: {e}"))),
            r => Ok(r.unwrap_or_default()),
        };
        let (data, pos, writable) = match mode.as_str() {
            "read" => (existing.map_err(|_| io_error("Error #3003: File or directory does not exist."))?, 0, false),
            "write" => (Vec::new(), 0, true),
            "append" => {
                let d = or_new(existing)?;
                let n = d.len();
                (d, n, true)
            }
            "update" => (or_new(existing)?, 0, true),
            _ => return Err(throw_error(ErrKind::Argument, "Error #2008: Parameter fileMode must be one of the accepted values.")),
        };
        // a file that cannot be written is an error here, not when it is
        // closed (the game expects it from open)
        if writable {
            make_parent(&path);
            std::fs::OpenOptions::new().append(true).create(true).open(&path).map_err(|e| io_error(&format!("Error #3013: {e}")))?;
        }
        b.data = data;
        b.pos = pos;
        b.file = Some(Box::new(FileBinding { path, writable }));
        Ok(Val::UNDEF)
    });
    method(s, "openAsync", |_, _| {
        not_implemented("FileStream.openAsync");
        Ok(Val::UNDEF)
    });
    method(s, "close", |t, _| {
        let b = stream(t)?;
        flush(b)?;
        b.file = None;
        b.data.clear();
        b.pos = 0;
        Ok(Val::UNDEF)
    });
    method(s, "truncate", |t, _| {
        let b = stream(t)?;
        let p = b.pos;
        b.data.truncate(p);
        Ok(Val::UNDEF)
    });
}

struct AppData;

impl NativeData for AppData {
    native_any!();
}

static NATIVE_APP: crate::global::GlobalVal = crate::global::GlobalVal::new(Val::NULL);

fn trace_app(m: &mut crate::gc::Marker) {
    m.val(NATIVE_APP.get());
}

pub fn native_app() -> Val {
    if NATIVE_APP.get().is_nullish() {
        let o = Val::obj(new_obj(cls().native_application));
        NATIVE_APP.set(o);
        if let Ok(f) = fd(o) {
            f.ext = Some(Box::new(AppData));
        }
    }
    NATIVE_APP.get()
}

/// The window gained or lost focus: Event.ACTIVATE / DEACTIVATE to the
/// display objects listening for it and to NativeApplication.
pub fn focus_changed(active: bool) {
    let ty = if active { "activate" } else { "deactivate" };
    super::display::broadcast(ty);
    send_app_event(ty);
}

/// The player closed the window: NativeApplication's Event.EXITING (the
/// game closes its Steam connection there).
pub fn exiting() {
    send_app_event("exiting");
}

fn send_app_event(ty: &str) {
    let (e, _) = super::events::new_event(cls().event, ty, false);
    if super::events::dispatch(native_app(), e).is_err() {
        let v = crate::vm::vm().take_pending();
        eprintln!("uncaught exception in a {ty} listener: {}", crate::errors::message_of(v));
    }
}

fn install_native_app(c: &mut Classes) {
    let n = define_class("flash.desktop", "NativeApplication", c.event_dispatcher);
    c.native_application = n;
    sgetter(n, "nativeApplication", |_, _| Ok(native_app()));
    sgetter(n, "supportsMenu", |_, _| Ok(Val::FALSE));
    sgetter(n, "supportsDockIcon", |_, _| Ok(Val::FALSE));
    sgetter(n, "supportsSystemTrayIcon", |_, _| Ok(Val::FALSE));
    method(n, "exit", |_, a| {
        let code = arg_int(a, 0, 0)?;
        super::display::player().exit_requested = Some(code);
        Ok(Val::UNDEF)
    });
    method(n, "activate", |_, _| Ok(Val::UNDEF));
    getter(n, "applicationID", |_, _| ok_str(app_id()));
    getter(n, "runtimeVersion", |_, _| ok_str("32.0.0.0"));
    getter(n, "runtimePatchLevel", |_, _| Ok(Val::int(0)));
    getter(n, "publisherID", |_, _| ok_str(""));
    accessor(n, "idleThreshold", |_, _| Ok(Val::int(300)), |_, _| Ok(Val::UNDEF));
    accessor(n, "autoExit", |_, _| Ok(Val::TRUE), |_, _| Ok(Val::UNDEF));
    accessor(n, "systemIdleMode", |_, _| ok_str("normal"), |_, _| Ok(Val::UNDEF));
    getter(n, "openedWindows", |_, _| Ok(Val::obj(vm().new_array(Vec::new()))));
    getter(n, "activeWindow", |_, _| Ok(Val::NULL));
    vm().root_hooks.push(trace_app);
}

pub fn install(c: &mut Classes) {
    install_file(c);
    install_file_stream(c);
    install_native_app(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proton_import_copies_only_missing_files() {
        let base = std::env::temp_dir().join(format!("gcfw-import-test-{}", std::process::id()));
        let (src, dst) = (base.join("src"), base.join("dst"));
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.dat"), "proton a").unwrap();
        std::fs::write(src.join("b.dat"), "proton b").unwrap();
        std::fs::write(src.join("sub/c.dat"), "proton c").unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(dst.join("a.dat"), "native a").unwrap();
        assert_eq!(copy_missing(&src, &dst).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(dst.join("a.dat")).unwrap(), "native a");
        assert_eq!(std::fs::read_to_string(dst.join("b.dat")).unwrap(), "proton b");
        assert_eq!(std::fs::read_to_string(dst.join("sub/c.dat")).unwrap(), "proton c");
        assert_eq!(copy_missing(&src, &dst).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }
}
