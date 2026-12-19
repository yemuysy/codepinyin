//! Offline, opt-in profile placement. No registry, network, key events or process launch.
mod messages;
use messages as msg;
use std::{
    env,
    ffi::OsString,
    fs::{self, Metadata},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::ExitCode,
};
type Result<T> = std::result::Result<T, &'static str>;
const PROFILE: &str = "codepinyin.schema.yaml";
const INSTALLED: &[u8] = concat!(
    "# Placed by the CodePinyin CLI. Manual changes disable automatic rollback.\n",
    include_str!("../codepinyin.schema.yaml")
)
.as_bytes();

fn link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

fn directory(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(msg::PATH);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(msg::PATH);
        };
        let Prefix::Disk(drive) = prefix.kind() else {
            return Err(msg::PATH);
        };
        let root = [drive as u16, 58, 92, 0];
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6) {
            return Err(msg::PATH);
        }
    }
    // Check parents first. Never follow an intermediate symlink to probe its contents.
    let chain: Vec<_> = path.ancestors().collect();
    if chain.len() < 2 || path.parent().is_none() {
        return Err(msg::PATH);
    }
    for part in chain.into_iter().rev() {
        let m = fs::symlink_metadata(part).map_err(|_| msg::PATH)?;
        if !m.is_dir() || link(&m) {
            return Err(msg::PATH);
        }
    }
    fs::canonicalize(path).map_err(|_| msg::PATH)
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Err(msg::IO),
    }
}
fn regular(path: &Path) -> Result<u64> {
    let m = fs::symlink_metadata(path).map_err(|_| msg::IO)?;
    if m.is_file() && !link(&m) && m.len() > 0 {
        Ok(m.len())
    } else {
        Err(msg::IO)
    }
}
fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    if regular(path)? > limit as u64 {
        return Err(msg::IO);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| msg::IO)?;
    if bytes.len() > limit {
        return Err(msg::IO);
    }
    Ok(bytes)
}
fn verify_dicts(value: &serde_json::Value, dir: &Path) -> Result<usize> {
    let mut count = 0;
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if key == "file" {
                    let name = item.as_str().ok_or(msg::OPENCC)?;
                    if name.starts_with('.')
                        || !name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
                    {
                        return Err(msg::OPENCC);
                    }
                    regular(&dir.join(name)).map_err(|_| msg::OPENCC)?;
                    count += 1;
                } else {
                    count += verify_dicts(item, dir)?;
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                count += verify_dicts(item, dir)?;
            }
        }
        _ => {}
    }
    Ok(count)
}
// The supported Luna source format has a small, flat YAML header ending
// with "...". Do not guess the dependencies of other YAML variants.
fn luna_uses_essay(path: &Path) -> Result<bool> {
    use std::io::BufRead;
    let size = regular(path).map_err(|_| msg::BASE)?;
    let file = fs::File::open(path).map_err(|_| msg::BASE)?;
    let mut reader = io::BufReader::new(file.take(64 * 1024));
    let mut line = String::new();
    let mut name = false;
    let mut opened = false;
    let mut preset = None;
    let mut consumed = 0u64;
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|_| msg::HEADER)?;
        if n == 0 {
            return Err(msg::HEADER);
        }
        consumed += n as u64;
        let raw = line
            .trim_start_matches('\u{feff}')
            .split('#')
            .next()
            .unwrap_or_default()
            .trim();
        let scalar = |s: &str| s.trim().trim_matches(['\'', '"']).to_owned();
        match raw {
            "" => continue,
            "---" if !opened => {
                opened = true;
                continue;
            }
            "..." if opened && name && consumed < size && line.ends_with('\n') => {
                return Ok(preset.unwrap_or(false))
            }
            _ if !opened => return Err(msg::HEADER),
            _ => {}
        }
        let (key, value) = raw.split_once(':').ok_or(msg::HEADER)?;
        let value = scalar(value);
        match scalar(key).as_str() {
            "name" if !name && value == "luna_pinyin" => name = true,
            "use_preset_vocabulary" if preset.is_none() => {
                preset = Some(match value.to_ascii_lowercase().as_str() {
                    "true" => true,
                    "false" => false,
                    _ => return Err(msg::HEADER),
                });
            }
            "version" | "sort" | "columns" | "encoder" | "encoder/rules" | "vocabulary"
            | "max_phrase_length" | "min_phrase_weight"
                if !value.is_empty() => {}
            _ => return Err(msg::HEADER),
        }
    }
}
fn essay_available(dir: &Path) -> bool {
    use std::io::BufRead;
    let path = dir.join("essay.txt");
    if regular(&path).is_err() {
        return false;
    }
    let Ok(f) = fs::File::open(path) else {
        return false;
    };
    for line in io::BufReader::new(f.take(16384)).lines() {
        let Ok(line) = line else { return false };
        let row = line.trim_start_matches('\u{feff}').trim();
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        return row.split_once('\t').is_some_and(|(word, count)| {
            !word.trim().is_empty() && count.trim().parse::<u64>().is_ok()
        });
    }
    false
}

fn requirements(data: &Path, report: bool) -> Result<bool> {
    let default = regular(&data.join("default.yaml")).is_ok();
    let dictionary = luna_uses_essay(&data.join("luna_pinyin.dict.yaml"));
    let essay = dictionary == Ok(true);
    let frequencies = !essay || essay_available(data);
    let converter = opencc(data);
    if report {
        for (name, ok) in [
            ("default.yaml", default),
            ("luna_pinyin.dict.yaml", dictionary.is_ok()),
            ("opencc/t2s.json", converter.is_ok()),
        ] {
            println!("{}  {name}", if ok { msg::OK } else { msg::REVIEW });
        }
        if essay {
            println!(
                "{}  essay.txt",
                if frequencies { msg::OK } else { msg::REVIEW }
            );
        }
    }
    if !default {
        return Err(msg::BASE);
    }
    dictionary?;
    if !frequencies {
        return Err(msg::ESSAY);
    }
    converter?;
    Ok(essay)
}

fn opencc(data: &Path) -> Result<()> {
    let dir = data.join("opencc");
    let m = fs::symlink_metadata(&dir).map_err(|_| msg::OPENCC)?;
    if !m.is_dir() || link(&m) {
        return Err(msg::OPENCC);
    }
    let bytes = bounded(&dir.join("t2s.json"), 65536).map_err(|_| msg::OPENCC)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| msg::OPENCC)?;
    let steps = value["conversion_chain"].as_array().ok_or(msg::OPENCC)?;
    if steps.is_empty() {
        return Err(msg::OPENCC);
    }
    for step in steps {
        if verify_dicts(&step["dict"], &dir)? == 0 {
            return Err(msg::OPENCC);
        }
    }
    verify_dicts(&value["segmentation"], &dir)?;
    Ok(())
}
fn owned(path: &Path) -> bool {
    bounded(path, INSTALLED.len()).is_ok_and(|b| b == INSTALLED)
}
fn apply(user: &Path, shared: &Path, install: bool) -> Result<&'static str> {
    let user = directory(user)?;
    let shared = directory(shared)?;
    if user.starts_with(&shared) || shared.starts_with(&user) {
        return Err(msg::USER);
    }
    if requirements(&shared, !install)? && exists(&user.join("essay.txt"))? {
        return Err(msg::CUSTOM);
    }
    let path = user.join(PROFILE);
    let local_opencc = user.join("opencc");
    if exists(&local_opencc)? {
        let local = fs::symlink_metadata(&local_opencc).map_err(|_| msg::IO)?;
        if link(&local) || !local.is_dir() {
            return Err(msg::CUSTOM);
        }
    }
    for other in [
        shared.join(PROFILE),
        shared.join("codepinyin.custom.yaml"),
        user.join("codepinyin.custom.yaml"),
        user.join("luna_pinyin.dict.yaml"),
        user.join("opencc/t2s.json"),
    ] {
        if exists(&other)? {
            return Err(msg::CUSTOM);
        }
    }
    if exists(&path)? {
        return if owned(&path) {
            Ok(msg::MATCH)
        } else {
            Err(msg::CUSTOM)
        };
    }
    if !install {
        return Ok(msg::READY);
    }
    let mut temp = tempfile::NamedTempFile::new_in(&user).map_err(|_| msg::IO)?;
    temp.write_all(INSTALLED)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| msg::IO)?;
    temp.persist_noclobber(path).map_err(|_| msg::IO)?;
    Ok(msg::DONE)
}
fn rollback(user: &Path) -> Result<PathBuf> {
    let user = directory(user)?;
    let path = user.join(PROFILE);
    if !owned(&path) {
        return Err(msg::MISSING);
    }
    // A fresh private directory avoids overwriting an earlier backup. Moving the
    // existing file preserves it even if an external editor races this operation.
    let dir = tempfile::Builder::new()
        .prefix("codepinyin-backup-")
        .tempdir_in(user)
        .map_err(|_| msg::IO)?;
    let dest = dir.path().join("profile.disabled");
    if !owned(&path) {
        return Err(msg::MISSING);
    }
    fs::rename(path, &dest).map_err(|_| msg::IO)?;
    let _kept = dir.keep();
    Ok(dest)
}
fn host() -> &'static str {
    match env::consts::OS {
        "windows" => msg::WINDOWS,
        "macos" => msg::MACOS,
        "linux" => msg::LINUX,
        _ => msg::OTHER,
    }
}
fn show_help() {
    println!("{}\n{}\n{}", msg::VERSION, msg::HELP, host());
}
fn run(args: &[OsString]) -> Result<()> {
    match args {
        [] => show_help(),
        [flag] if flag == "--help" || flag == "-h" || flag == "guide" => show_help(),
        [flag] if flag == "--version" || flag == "-V" => println!("{}", msg::VERSION),
        [action, d, data] if action == "check" && d == "--shared" => {
            requirements(&directory(Path::new(data))?, true)?;
            println!("{}", msg::SHARED_OK);
        }
        [action, u, user, d, data]
            if (action == "check" || action == "install") && u == "--user" && d == "--shared" =>
        {
            println!(
                "{}",
                apply(Path::new(user), Path::new(data), action == "install")?
            );
            if action == "install" {
                println!("{}", host());
            }
        }
        [action, u, user] if action == "rollback" && u == "--user" => {
            let backup = rollback(Path::new(user))?;
            println!("{}\n{}", msg::RESTORED, backup.display());
        }
        _ => return Err(msg::HELP),
    }
    Ok(())
}
fn main() -> ExitCode {
    match run(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
