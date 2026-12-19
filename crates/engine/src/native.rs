// SPDX-License-Identifier: MIT
use crate::{Error, Key, Snapshot, Startup};
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_char, c_void, CString},
    fs::{self, File, OpenOptions},
    io::Read,
    marker::PhantomData,
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

#[cfg(windows)]
const RUNTIME: (&str, &str, &[u8]) = (
    "rime.dll",
    "61f5793a3dffd532b06cd9aef4db0314c4abcbf75d007e4b4da813bd910c7e62",
    b"1.18.0\0",
);
#[cfg(target_os = "linux")]
const RUNTIME: (&str, &str, &[u8]) = (
    "librime.so.1.10.0",
    "eb432b3d6ed639bc892e30026c422fbbd8130b812bc00352d953c270bc5c4fbd",
    b"1.10.0\0",
);
// Published CodePinyin 0.1.1 with LF or CRLF.
const SCHEMA: [&str; 2] = [
    "939b68501b772404c91b449c8317defa7611c4c70fbf6e3352f6c007f36143fd",
    "c8339020475b0f6513a838a8a17ff29382aad60303f4d645c22594b10b724762",
];

// Pinned developer vocabulary. Either supply both known files or neither.
const PLUS_PATCH: [&str; 2] = [
    "d75357e510fc293633a7c34b6b15836ef83ec59a51af0abea69226b00acdd9fc",
    "274054c08bfb09942bfd6b81d34f9ec4bebc849eabf2266bd2b320e0d1335d11",
];
const PLUS_DICT: [&str; 2] = [
    "d8b2b97be8981535eead4be2eb223940577777dac31f081e52ee01ebc30ac01e",
    "e75f5358c74f808286013ac799760397b18adea76b0b14daf13975fce017f14a",
];

#[repr(C)]
struct Frame {
    count: i32,
    focus: i32,
    cursor: i32,
    code: [u8; 512],
    preedit: [u8; 1024],
    commit: [u8; 4096],
    options: [[u8; 512]; 10],
}
extern "C" {
    fn cp_start(
        library: *const c_void,
        version: *const c_char,
        shared: *const c_char,
        state: *const c_char,
        deploy: i32,
        frame_bytes: usize,
    ) -> i32;
    fn cp_session(code_mode: i32) -> i32;
    fn cp_ascii_punct(enabled: i32) -> i32;
    fn cp_key(key: i32, mods: i32) -> i32;
    fn cp_pick(i: usize) -> i32;
    fn cp_read(out: *mut Frame) -> i32;
    fn cp_cancel();
    fn cp_finish();
}

fn check_kind(p: &Path, dir: bool) -> Result<(), Error> {
    let m = fs::symlink_metadata(p).map_err(|_| Error::PrivateBundle)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(Error::PrivateBundle);
        }
    }
    if m.is_symlink() || !(if dir { m.is_dir() } else { m.is_file() }) {
        return Err(Error::PrivateBundle);
    }
    Ok(())
}

fn verify(file: &Path, expected: &[&str]) -> Result<File, Error> {
    check_kind(file, false)?;
    let mut open = OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.share_mode(1); // FILE_SHARE_READ only during verification and use.
    }
    let mut f = open.open(file).map_err(|_| Error::PrivateBundle)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 16384];
    let mut total = 0usize;
    loop {
        let n = f.read(&mut buf).map_err(|_| Error::PrivateBundle)?;
        if n == 0 {
            break;
        }
        total += n;
        if total > 64 * 1024 * 1024 {
            return Err(Error::RuntimeMismatch);
        }
        hash.update(&buf[..n]);
    }
    let hex = hash
        .finalize()
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    if !expected.contains(&hex.as_str()) {
        return Err(Error::RuntimeMismatch);
    }
    Ok(f)
}

fn path_string(path: &Path) -> Result<CString, Error> {
    CString::new(path.to_str().ok_or(Error::PrivateBundle)?).map_err(|_| Error::PrivateBundle)
}
fn text(buf: &[u8]) -> Result<String, Error> {
    let n = buf
        .iter()
        .position(|&c| c == 0)
        .ok_or(Error::NativeFailure)?;
    std::str::from_utf8(&buf[..n])
        .map(String::from)
        .map_err(|_| Error::NativeFailure)
}

fn optional_private_file(p: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(p) {
        Ok(_) => {
            check_kind(p, false)?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Error::PrivateBundle),
    }
}
fn private_extension(user: &Path) -> Result<Option<[File; 2]>, Error> {
    let patch = user.join("codepinyin.custom.yaml");
    let vocab = user.join("codepinyin_plus.dict.yaml");
    match (
        optional_private_file(&patch)?,
        optional_private_file(&vocab)?,
    ) {
        (false, false) => Ok(None),
        (true, true) => Ok(Some([
            verify(&patch, &PLUS_PATCH)?,
            verify(&vocab, &PLUS_DICT)?,
        ])),
        _ => Err(Error::RuntimeMismatch),
    }
}

fn validate_build(user: &Path, plus: bool) -> Result<(), Error> {
    let build = user.join("build");
    check_kind(&build, true)?;
    let (table, dict) = if plus {
        ("codepinyin_plus.table.bin", "dictionary: codepinyin_plus")
    } else {
        ("luna_pinyin.table.bin", "dictionary: luna_pinyin")
    };
    for name in ["codepinyin.schema.yaml", "codepinyin.prism.bin", table] {
        let path = build.join(name);
        check_kind(&path, false)?;
        if fs::metadata(path).map_err(|_| Error::PrivateBundle)?.len() == 0 {
            return Err(Error::PrivateBundle);
        }
    }
    // Match the generated profile, not an unrelated table left by another build.
    let mut profile = String::new();
    File::open(build.join("codepinyin.schema.yaml"))
        .map_err(|_| Error::PrivateBundle)?
        .take(1024 * 1024)
        .read_to_string(&mut profile)
        .map_err(|_| Error::PrivateBundle)?;
    if !profile.lines().any(|s| s.trim() == dict)
        || !profile
            .lines()
            .any(|s| s.trim() == "enable_user_dict: false")
    {
        return Err(Error::RuntimeMismatch);
    }
    Ok(())
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// One native service per worker process. Create new sessions on this thread.
/// 宿主传入受信任、独占的本地资源目录。每个进程只启动一个服务。
/// Never accept a path supplied by a webview or mix a personal input profile
/// with these directories. The host must verify dictionary and dependency assets.
pub struct Engine {
    _owner: PhantomData<Rc<()>>,
    _paths: [CString; 2],
    _pins: [File; 2],
    _extension: Option<[File; 2]>,
    revision: u64,
    available: usize,
    pending: usize,
    ascii_punct: bool,
    failed: bool,
}
impl Engine {
    pub fn open(bundle: &Path, mode: Startup) -> Result<Self, Error> {
        if STARTED.load(Ordering::Acquire) {
            return Err(Error::AlreadyOpened);
        }
        if !bundle.is_absolute()
            || bundle.parent().is_none()
            || bundle
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(Error::PrivateBundle);
        }
        let bundle = bundle.components().collect::<std::path::PathBuf>();
        check_kind(&bundle, true)?;
        let shared = bundle.join("shared");
        let user = bundle.join("user");
        for path in [&shared, &user] {
            check_kind(path, true)?;
        }
        for name in ["essay.txt", "luna_pinyin.dict.yaml", "default.yaml"] {
            check_kind(&shared.join(name), false)?;
        }
        let extension = private_extension(&user)?;
        if mode == Startup::Reuse {
            validate_build(&user, extension.is_some())?;
        }
        let schema = verify(&user.join("codepinyin.schema.yaml"), &SCHEMA)?;
        let library = bundle.join(RUNTIME.0);
        let pin = verify(&library, &[RUNTIME.1])?;
        let paths = [path_string(&shared)?, path_string(&user)?];
        #[cfg(windows)]
        let encoded = {
            use std::os::windows::ffi::OsStrExt;
            library
                .as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        #[cfg(target_os = "linux")]
        let encoded = {
            use std::os::fd::AsRawFd;
            format!("/proc/self/fd/{}\0", pin.as_raw_fd()).into_bytes()
        };
        STARTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::AlreadyOpened)?;
        // SAFETY: the module is digest-pinned. The retained CStrings outlive
        // finalize. cp_start checks the runtime API and frame size, synchronously
        // joins deployment and cleans up failures. STARTED never resets.
        let ok = unsafe {
            cp_start(
                encoded.as_ptr().cast(),
                RUNTIME.2.as_ptr().cast(),
                paths[0].as_ptr(),
                paths[1].as_ptr(),
                i32::from(mode == Startup::Deploy),
                std::mem::size_of::<Frame>(),
            )
        };
        if ok == 0 {
            return Err(Error::NativeFailure);
        }
        if mode == Startup::Deploy {
            if let Err(error) = validate_build(&user, extension.is_some()) {
                // SAFETY: cp_start succeeded and the service has not escaped.
                unsafe {
                    cp_finish();
                }
                return Err(error);
            }
        }
        Ok(Self {
            _owner: PhantomData,
            _paths: paths,
            _pins: [pin, schema],
            _extension: extension,
            revision: 0,
            available: 0,
            pending: 0,
            ascii_punct: true,
            failed: false,
        })
    }
    fn active(&self) -> Result<(), Error> {
        if self.failed || self.revision == u64::MAX {
            Err(Error::NativeFailure)
        } else {
            Ok(())
        }
    }
    fn read(&mut self, consumed: bool) -> Result<Snapshot, Error> {
        self.failed = true;
        let mut frame = std::mem::MaybeUninit::<Frame>::uninit();
        // SAFETY: one live session on this thread. A successful cp_read fills
        // the entire checked repr(C) frame before releasing all native strings.
        let frame = unsafe {
            if cp_read(frame.as_mut_ptr()) == 0 {
                return Err(Error::NativeFailure);
            }
            frame.assume_init()
        };
        let raw = text(&frame.code)?;
        let preedit = text(&frame.preedit)?;
        let cursor = usize::try_from(frame.cursor).map_err(|_| Error::NativeFailure)?;
        if !preedit.is_char_boundary(cursor) {
            return Err(Error::NativeFailure);
        }
        let committed = text(&frame.commit)?;
        let candidates = frame
            .options
            .get(..frame.count as usize)
            .ok_or(Error::NativeFailure)?
            .iter()
            .map(|s| text(s))
            .collect::<Result<Vec<_>, _>>()?;
        let highlighted = usize::try_from(frame.focus)
            .ok()
            .filter(|&n| n < candidates.len());
        self.revision += 1;
        self.available = candidates.len();
        self.pending = raw.len().max(usize::from(!preedit.is_empty()));
        self.failed = false;
        Ok(Snapshot {
            revision: self.revision,
            raw,
            preedit,
            cursor,
            candidates,
            highlighted,
            committed,
            consumed,
        })
    }
    /// Switch between Code (true) and Prose (false) while idle.
    /// 开发模式用半角，写作模式用中文标点，组合中保留当前候选。
    pub fn set_ascii_punct(&mut self, enabled: bool) -> Result<Snapshot, Error> {
        self.active()?;
        if self.pending != 0 || self.available != 0 {
            return Err(Error::CompositionActive);
        }
        // SAFETY: the active session is idle and uniquely owned. The shim
        // verifies both the selected option and lack of a full-shape override.
        if unsafe { cp_ascii_punct(i32::from(enabled)) } == 0 {
            self.failed = true;
            return Err(Error::NativeFailure);
        }
        self.ascii_punct = enabled;
        self.read(true)
    }
    pub fn new_session(&mut self) -> Result<Snapshot, Error> {
        self.active()?;
        // SAFETY: exclusive access to one live service and session.
        if unsafe { cp_session(i32::from(self.ascii_punct)) } == 0 {
            self.failed = true;
            return Err(Error::NativeFailure);
        }
        self.read(true)
    }
    pub fn cancel(&mut self) -> Result<Snapshot, Error> {
        self.active()?;
        // SAFETY: exclusive access to one live session.
        unsafe {
            cp_cancel();
        }
        self.read(true)
    }
    pub fn choose(&mut self, revision: u64, index: usize) -> Result<Snapshot, Error> {
        self.active()?;
        if revision != self.revision || index >= self.available {
            return Err(Error::StaleCandidate);
        }
        // SAFETY: index was returned by this session in the latest page.
        if unsafe { cp_pick(index) } == 0 {
            self.failed = true;
            return Err(Error::NativeFailure);
        }
        self.read(true)
    }
    pub fn input(&mut self, key: Key) -> Result<Snapshot, Error> {
        self.active()?;
        let (code, mods) = key.code()?;
        if self.pending >= 128 && matches!(key, Key::Ascii(c) if c.is_ascii_alphabetic() || c=='\'')
        {
            return Err(Error::TooLong);
        }
        // SAFETY: only logical input, validated above, reaches the native call.
        let consumed = unsafe { cp_key(code, mods) != 0 };
        self.read(consumed)
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: one service. Retained native path storage is dropped afterwards.
        unsafe {
            cp_finish();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_utf8() {
        assert_eq!(text(b"ok\0xx").unwrap(), "ok");
        assert_eq!(text(b"bad"), Err(Error::NativeFailure));
        assert_eq!(text(b"\xff\0"), Err(Error::NativeFailure));
    }
    #[test]
    fn refuse_ambient_or_system_roots() {
        assert!(matches!(
            Engine::open(Path::new("."), Startup::Deploy),
            Err(Error::PrivateBundle)
        ));
        #[cfg(unix)]
        assert!(matches!(
            Engine::open(Path::new("/"), Startup::Deploy),
            Err(Error::PrivateBundle)
        ));
    }
}
