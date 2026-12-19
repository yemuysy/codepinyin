// SPDX-License-Identifier: MIT
//! Portable, private Rime data. Only the helper deploys a new dictionary.
//! 便携试打使用专用目录，仅首次编译子进程执行部署。
use codepinyin_engine::{Engine, Startup};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

type Checked<T> = Result<T, &'static str>;
const ASSETS: &str = "assets";
const CACHE: &str = "cache";
const COMPILE: &str = "compile";
const MANIFEST: &str = include_str!("../shared.sha256");
const PROFILE: [(&str, &str); 4] = [
    ("user/codepinyin.schema.yaml", include_str!("../../codepinyin.schema.yaml")),
    ("user/codepinyin_plus.dict.yaml", include_str!("../codepinyin_plus.dict.yaml")),
    ("user/default.custom.yaml", "patch:\n  schema_list: [ {schema: codepinyin} ]\n"),
    ("user/codepinyin.custom.yaml", "patch:\n  translator/enable_user_dict: false\n  translator/user_dict: codepinyin\n  translator/dictionary: codepinyin_plus\n"),
];
#[cfg(windows)]
const LIB: (&str, &str) = (
    "rime.dll",
    "61f5793a3dffd532b06cd9aef4db0314c4abcbf75d007e4b4da813bd910c7e62",
);
#[cfg(target_os = "linux")]
const LIB: (&str, &str) = (
    "librime.so.1.10.0",
    "eb432b3d6ed639bc892e30026c422fbbd8130b812bc00352d953c270bc5c4fbd",
);
const COMPILED: [&str; 6] = [
    "user/build/default.yaml",
    "user/build/codepinyin.schema.yaml",
    "user/build/codepinyin.prism.bin",
    "user/build/codepinyin_plus.reverse.bin",
    "user/build/codepinyin_plus.table.bin",
    "user/installation.yaml",
];
const STAGE: &str = "CODEPINYIN_PRIVATE_STAGE";
const PREFIX: &str = ".cp-build-";
const READY: &str = "ready.sha256";
// One process owns mutable Rime preferences. The OS unlocks on exit, including crashes.
// 一个进程独占方案状态，异常退出也由系统解锁。
static OWNER: Mutex<Option<File>> = Mutex::new(None);

fn real(path: &Path, directory: bool) -> Checked<u64> {
    let m = fs::symlink_metadata(path).map_err(|_| CACHE)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(CACHE);
        }
    }
    if m.is_symlink() || !(if directory { m.is_dir() } else { m.is_file() }) {
        return Err(CACHE);
    }
    Ok(m.len())
}

fn hex(buf: &[u8]) -> String {
    buf.iter().map(|x| format!("{x:02x}")).collect()
}

fn fingerprint() -> String {
    let mut h = Sha256::new();
    for s in [env!("CARGO_PKG_VERSION"), LIB.1, MANIFEST]
        .into_iter()
        .chain(PROFILE.map(|(_, v)| v))
    {
        h.update(s.replace("\r\n", "\n"));
        h.update([0]);
    }
    hex(&h.finalize())
}

fn write_new(path: &Path, data: &[u8]) -> Checked<()> {
    let mut f = File::create_new(path).map_err(|_| CACHE)?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|_| CACHE)
}

// Stream and optionally copy the same checked bytes. Only embedded paths are used.
// 校验的字节与复制的字节来自同一次读取，文件名仅来自内置清单。
fn digest(path: &Path, copy_to: Option<&Path>) -> Checked<String> {
    let len = real(path, false)?;
    if !(1..=64 * 1024 * 1024).contains(&len) {
        return Err(CACHE);
    }
    let mut file = File::open(path).map_err(|_| CACHE)?.take(len + 1);
    let mut out = copy_to
        .map(File::create_new)
        .transpose()
        .map_err(|_| CACHE)?;
    let mut sha = Sha256::new();
    let mut n = 0;
    let mut buf = [0u8; 32768];
    loop {
        let m = file.read(&mut buf).map_err(|_| CACHE)?;
        if m == 0 {
            break;
        }
        n += m as u64;
        sha.update(&buf[..m]);
        if let Some(f) = &mut out {
            f.write_all(&buf[..m]).map_err(|_| CACHE)?;
        }
    }
    if n != len {
        return Err(CACHE);
    }
    if let Some(f) = out {
        f.sync_all().map_err(|_| CACHE)?;
    }
    Ok(hex(&sha.finalize()))
}

fn assets() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(LIB).chain(MANIFEST.lines().map(|line| {
        let (sum, name) = line.split_once("  ").unwrap_or(("", ""));
        (name, sum)
    }))
}

fn inspect_assets(source: &Path, copy_to: Option<&Path>) -> Checked<()> {
    for dir in ["", "shared", "shared/opencc"] {
        real(&source.join(dir), true)?;
    }
    for (name, sum) in assets() {
        if name != LIB.0
            && (!name.starts_with("shared/")
                || name.split('/').any(|part| {
                    part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':'])
                }))
        {
            return Err(ASSETS);
        }
        if digest(&source.join(name), copy_to.map(|d| d.join(name)).as_deref())? != sum {
            return Err(ASSETS);
        }
    }
    Ok(())
}

// No extra schemas, custom files, plugins or personal dictionaries in a reused bundle.
// 仅识别本工具生成的目录，拒绝未约定的方案、插件和个人词库。
fn validate(root: &Path) -> Checked<()> {
    let dirs = ["shared", "shared/opencc", "user", "user/build"];
    let expected: Vec<_> = assets()
        .map(|(n, _)| n)
        .chain(PROFILE.map(|(n, _)| n))
        .chain(COMPILED)
        .chain(dirs)
        .chain(["user/user.yaml", READY])
        .collect();
    for dir in std::iter::once("").chain(dirs) {
        let p = root.join(dir);
        real(&p, true)?;
        for entry in fs::read_dir(&p).map_err(|_| CACHE)? {
            let file = entry.map_err(|_| CACHE)?.file_name();
            let name = file.to_str().ok_or(CACHE)?;
            let full = if dir.is_empty() {
                name.to_owned()
            } else {
                format!("{dir}/{name}")
            };
            if !expected.contains(&full.as_str()) {
                return Err(CACHE);
            }
        }
    }
    // Rime may update its schema-selection timestamp between sessions.
    // 引擎可能在会话间更新方案选择时间。
    if real(&root.join("user/user.yaml"), false)? > 16384 {
        return Err(CACHE);
    }
    inspect_assets(root, None).map_err(|_| CACHE)?;
    for (path, data) in PROFILE {
        if digest(&root.join(path), None)? != hex(&Sha256::digest(data.replace("\r\n", "\n"))) {
            return Err(CACHE);
        }
    }
    let marker = root.join(READY);
    if real(&marker, false)? != 64 || fs::read_to_string(marker).map_err(|_| CACHE)? != seal(root)?
    {
        return Err(CACHE);
    }
    Ok(())
}

// The local seal detects incomplete or changed output. Fixed inputs are pinned separately.
// 本地摘要检查未完成或发生变化的产物，固定输入另行核验。
fn seal(root: &Path) -> Checked<String> {
    let mut h = Sha256::new();
    h.update(fingerprint());
    for file in COMPILED {
        h.update(digest(&root.join(file), None)?);
    }
    Ok(hex(&h.finalize()))
}

fn paths() -> Checked<(PathBuf, PathBuf)> {
    let exe = env::current_exe().map_err(|_| ASSETS)?;
    let base = exe.parent().ok_or(ASSETS)?.to_path_buf();
    if !base.is_absolute() {
        return Err(ASSETS);
    }
    real(&base, true).map_err(|_| ASSETS)?;
    Ok((exe, base))
}

/// Only dispatched by the executable before initializing the UI.
/// 仅供同一程序在初始化界面之前分派。
pub fn compile_child() -> Result<(), &'static str> {
    let (_, base) = paths()?;
    let token = env::var(STAGE).map_err(|_| COMPILE)?;
    let suffix = token.strip_prefix(PREFIX).ok_or(COMPILE)?;
    if suffix.len() != 16 || !suffix.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(COMPILE);
    }
    let stage = base.join(&token);
    real(&stage, true)?;
    let root = stage.join("bundle");
    fs::create_dir(&root).map_err(|_| CACHE)?;
    for sub in ["shared", "shared/opencc", "user"] {
        fs::create_dir(root.join(sub)).map_err(|_| CACHE)?;
    }
    inspect_assets(&base.join("runtime"), Some(&root))?;
    for (path, data) in PROFILE {
        write_new(&root.join(path), data.replace("\r\n", "\n").as_bytes())?;
    }
    drop(Engine::open(&root, Startup::Deploy).map_err(|_| COMPILE)?);
    write_new(&root.join(READY), seal(&root)?.as_bytes())
}

fn deploy(exe: &Path, base: &Path, target: &Path, stop: &AtomicBool) -> Checked<()> {
    let stage = tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(16)
        .tempdir_in(base)
        .map_err(|_| CACHE)?;
    let mut run = Command::new(exe);
    run.arg("--compile-dictionary")
        .env(STAGE, stage.path().file_name().ok_or(CACHE)?)
        .current_dir(stage.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        run.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    if stop.load(Ordering::Acquire) {
        return Err(COMPILE);
    }
    let mut child = run.spawn().map_err(|_| COMPILE)?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(COMPILE),
            Ok(None)
                if !stop.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(45) =>
            {
                thread::sleep(Duration::from_millis(35))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(COMPILE);
            }
        }
    }
    let pending = stage.path().join("bundle");
    validate(&pending)?;
    if !matches!(fs::symlink_metadata(target),Err(e) if e.kind()==io::ErrorKind::NotFound) {
        return Err(CACHE);
    }
    fs::rename(pending, target).map_err(|_| CACHE)
}

fn lock(path: &Path) -> Checked<File> {
    let f = match File::create_new(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if real(path, false)? != 0 {
                return Err(CACHE);
            }
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .map_err(|_| CACHE)?
        }
        _ => return Err(CACHE),
    };
    f.try_lock().map_err(|_| CACHE)?;
    Ok(f)
}

/// Call on a background thread, then open Startup::Reuse on the engine thread.
/// 在后台调用，成功后由引擎线程使用 Startup::Reuse 打开。
pub fn prepare(stop: &AtomicBool) -> Result<PathBuf, &'static str> {
    let (exe, base) = paths()?;
    let name = format!(
        "cp-cache-{}-{}",
        env!("CARGO_PKG_VERSION"),
        &fingerprint()[..16]
    );
    let mut owner = OWNER.try_lock().map_err(|_| CACHE)?;
    let guard = if owner.is_none() {
        Some(lock(&base.join(format!("{name}.lock")))?)
    } else {
        None
    };
    inspect_assets(&base.join("runtime"), None).map_err(|_| ASSETS)?;
    let root = base.join(name);
    match fs::symlink_metadata(&root) {
        Ok(_) => validate(&root).map_err(|_| "damaged")?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => deploy(&exe, &base, &root, stop)?,
        Err(_) => return Err(CACHE),
    }
    if let Some(file) = guard {
        *owner = Some(file);
    }
    Ok(root)
}
