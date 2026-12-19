// SPDX-License-Identifier: MIT
// Linux x86-64, librime 1.10.0 C ABI. Synthetic keys only.
// 仅在隔离目录运行，直接调用引擎。无全局键盘事件。
use std::{
    ffi::{c_char, CStr, CString},
    fs,
    path::Path,
    ptr,
    time::Instant,
};
type Str = *const c_char;
type Id = usize;
#[repr(C)]
struct Traits {
    size: i32,
    shared: Str,
    user: Str,
    name: Str,
    code: Str,
    version: Str,
    app: Str,
    modules: *const Str,
    min_log_level: i32,
    log: Str,
    prebuilt: Str,
    staging: Str,
}
#[repr(C)]
struct Commit {
    size: i32,
    text: Str,
}
#[repr(C)]
struct Candidate {
    text: Str,
    comment: Str,
    reserved: *mut (),
}
#[repr(C)]
struct Composition {
    length: i32,
    cursor: i32,
    start: i32,
    end: i32,
    preedit: Str,
}
#[repr(C)]
struct Menu {
    page_size: i32,
    page: i32,
    last: i32,
    highlight: i32,
    count: i32,
    items: *mut Candidate,
    keys: Str,
}
#[repr(C)]
struct Context {
    size: i32,
    composition: Composition,
    menu: Menu,
    preview: Str,
    labels: *mut Str,
}
#[link(name = "rime")]
unsafe extern "C" {
    fn RimeSetup(t: *mut Traits);
    fn RimeInitialize(t: *mut Traits);
    fn RimeStartMaintenance(full: i32) -> i32;
    fn RimeJoinMaintenanceThread();
    fn RimeCreateSession() -> Id;
    fn RimeSelectSchema(id: Id, name: Str) -> i32;
    fn RimeProcessKey(id: Id, key: i32, mask: i32) -> i32;
    fn RimeGetOption(id: Id, name: Str) -> i32;
    fn RimeSetOption(id: Id, name: Str, value: i32);
    fn RimeGetContext(id: Id, ctx: *mut Context) -> i32;
    fn RimeFreeContext(ctx: *mut Context) -> i32;
    fn RimeGetCommit(id: Id, commit: *mut Commit) -> i32;
    fn RimeFreeCommit(commit: *mut Commit) -> i32;
    fn RimeClearComposition(id: Id);
    fn RimeDestroySession(id: Id) -> i32;
    fn RimeFinalize();
}
fn abi<T>() -> i32 {
    (size_of::<T>() - 4) as i32
}
fn rss(field: &str) -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with(field))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}
// Each extra word has a unique sequence of synthetic syllables. These are
// stress fixtures, not real vocabulary or text from a user.
fn add_words(file: &Path, digits: u32) {
    use std::io::{BufWriter, Write};
    const ALPHABET: [(&str, &str); 10] = [
        ("八", "ba"),
        ("怕", "pa"),
        ("发", "fa"),
        ("他", "ta"),
        ("拉", "la"),
        ("嘎", "ga"),
        ("卡", "ka"),
        ("杂", "za"),
        ("擦", "ca"),
        ("洒", "sa"),
    ];
    if digits == 0 {
        return;
    }
    let mut output = BufWriter::new(fs::OpenOptions::new().append(true).open(file).unwrap());
    for mut value in 0..10usize.pow(digits) {
        let mut word = String::new();
        let mut code = String::new();
        for _ in 0..digits {
            let (ch, spelling) = ALPHABET[value % 10];
            value /= 10;
            word.push_str(ch);
            code.push_str(spelling);
            code.push(' ');
        }
        writeln!(output, "{word}\t{}\t1", code.trim_end()).unwrap();
    }
    output.flush().unwrap();
}
fn isolated(digits: u32) -> (CString, CString) {
    let root = std::env::current_dir()
        .unwrap()
        .join(format!("session-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    std::env::set_current_dir(&root).unwrap();
    for dir in ["shared", "user", "temp", "home"] {
        fs::create_dir(dir).unwrap();
    }
    let shared = root.join("shared");
    fs::write(
        root.join("user/codepinyin.schema.yaml"),
        include_str!("../codepinyin.schema.yaml"),
    )
    .unwrap();
    fs::write(
        shared.join("luna_pinyin.dict.yaml"),
        include_str!("../tests/fixtures/sample-dict.txt"),
    )
    .unwrap();
    fs::write(
        shared.join("default.yaml"),
        include_str!("../tests/fixtures/sample-default.txt"),
    )
    .unwrap();
    add_words(&shared.join("luna_pinyin.dict.yaml"), digits);
    fs::create_dir(shared.join("opencc")).unwrap();
    fs::write(
        shared.join("opencc/t2s.json"),
        include_str!("../tests/fixtures/local-t2s.json"),
    )
    .unwrap();
    fs::write(
        shared.join("opencc/chars.txt"),
        include_str!("../tests/fixtures/chars.txt"),
    )
    .unwrap();
    // Single-threaded, before any C library worker starts.
    unsafe {
        std::env::set_var("HOME", root.join("home"));
        std::env::set_var("TMPDIR", root.join("temp"));
    }
    let path = |p: &Path| CString::new(p.as_os_str().as_encoded_bytes()).unwrap();
    (path(&shared), path(&root.join("user")))
}
struct Engine(Id);
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            RimeDestroySession(self.0);
            RimeFinalize();
        }
    }
}
impl Engine {
    fn init(shared: &CStr, user: &CStr) -> Self {
        unsafe {
            let mut t = Traits {
                size: abi::<Traits>(),
                shared: shared.as_ptr(),
                user: user.as_ptr(),
                name: c"CodePinyin Lab".as_ptr(),
                code: c"codepinyin_lab".as_ptr(),
                version: c"0.1".as_ptr(),
                app: c"rime.codepinyin_lab".as_ptr(),
                modules: ptr::null(),
                min_log_level: 2,
                log: c"".as_ptr(),
                prebuilt: ptr::null(),
                staging: ptr::null(),
            };
            RimeSetup(&mut t);
            RimeInitialize(&mut t);
            assert_ne!(RimeStartMaintenance(1), 0);
            RimeJoinMaintenanceThread();
            let me = Engine(RimeCreateSession());
            assert_ne!(me.0, 0);
            assert_ne!(RimeSelectSchema(me.0, c"codepinyin".as_ptr()), 0);
            me
        }
    }
    fn menu_labels(&self) -> Vec<String> {
        unsafe {
            let mut ctx: Context = std::mem::zeroed();
            ctx.size = abi::<Context>();
            assert_ne!(RimeGetContext(self.0, &mut ctx), 0);
            let m = &ctx.menu;
            let labels = (0..m.count)
                .map(|i| {
                    CStr::from_ptr((*m.items.add(i as usize)).text)
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            RimeFreeContext(&mut ctx);
            labels
        }
    }
    fn candidate(&self) -> (String, i32, i32) {
        unsafe {
            let mut ctx: Context = std::mem::zeroed();
            ctx.size = abi::<Context>();
            assert_ne!(RimeGetContext(self.0, &mut ctx), 0);
            let m = &ctx.menu;
            let text = if m.count > 0 && !m.items.is_null() {
                CStr::from_ptr((*m.items).text)
                    .to_string_lossy()
                    .into_owned()
            } else {
                String::new()
            };
            let out = (text, m.page, m.count);
            RimeFreeContext(&mut ctx);
            out
        }
    }
    fn key(&self, key: i32, mask: i32) -> (bool, String) {
        unsafe {
            let taken = RimeProcessKey(self.0, key, mask) != 0;
            let mut c = Commit {
                size: abi::<Commit>(),
                text: ptr::null(),
            };
            let value = if RimeGetCommit(self.0, &mut c) != 0 {
                let out = CStr::from_ptr(c.text).to_string_lossy().into_owned();
                RimeFreeCommit(&mut c);
                out
            } else {
                String::new()
            };
            (taken, value)
        }
    }
    fn set(&self, o: &CStr, v: bool) {
        unsafe {
            RimeSetOption(self.0, o.as_ptr(), v as i32);
        }
        assert_eq!(self.get(o), v)
    }
    fn get(&self, o: &CStr) -> bool {
        unsafe { RimeGetOption(self.0, o.as_ptr()) != 0 }
    }
    fn clear(&self) {
        unsafe {
            RimeClearComposition(self.0);
        }
    }
    fn type_text(&self, s: &str) -> String {
        // Ordinary printable keys passed through by librime are emulated here.
        // 未被引擎接收的可打印字符由测试宿主模拟回填。
        let mut out = String::new();
        for b in s.bytes() {
            let (taken, text) = self.key(b as i32, 0);
            out.push_str(&text);
            if !taken {
                out.push(b as char);
            }
        }
        out
    }
}
fn regression(e: &Engine) {
    assert!(!e.get(c"ascii_mode") && e.get(c"ascii_punct") && !e.get(c"full_shape"));
    assert!(e.get(c"codepinyin_simplified"));
    assert_eq!(e.type_text("ceshi,"), "测试,");
    e.set(c"codepinyin_simplified", false);
    assert_eq!(e.type_text("ceshi,"), "測試,");
    e.set(c"codepinyin_simplified", true);
    let mut marks = 0;
    for b in (33..=126u8).filter(u8::is_ascii_punctuation) {
        let c = b as char;
        e.clear();
        assert_eq!(e.type_text(&c.to_string()), c.to_string());
        e.clear();
        assert_eq!(e.type_text("nihao"), "");
        assert_eq!(e.candidate().0, "你好");
        let shifted = b"~!@#$%^&*()_+{}|:\"<>?".contains(&b);
        let (taken, mut out) = e.key(i32::from(b), i32::from(shifted));
        if !taken {
            out.push(c);
        }
        if c == '\'' {
            assert_eq!(out, "");
            assert_eq!(e.candidate().0, "你好");
            e.clear();
            assert_eq!(e.type_text("nihao '"), "你好'");
        } else {
            assert_eq!(out, format!("你好{c}"));
            assert_eq!(e.candidate().2, 0);
            marks += 1;
        }
    }
    assert_eq!(marks, 31);
    for (raw, expected) in [
        ("xi'an ", "西安"),
        ("xian ", "先"),
        ("ni2", "拟"),
        ("zhongwen:ceshi();", "中文:测试();"),
        ("daima!=3.14", "代码!=3.14"),
    ] {
        e.clear();
        assert_eq!(e.type_text(raw), expected);
    }
    e.clear();
    e.type_text("ni");
    assert!(e.key(0xff56, 0).0 && e.candidate().1 == 1);
    assert!(e.key(0xff55, 0).0 && e.candidate().1 == 0);
    assert!(e.key(0xff1b, 0).0 && e.candidate().2 == 0);
    e.type_text("ni");
    assert_eq!(e.key(0xff0d, 0).1, "ni");
    // No OS event is sent. Verify the IME does not consume editor commands.
    let mut count = 0;
    for pending in [false, true] {
        for &b in b"avcxzsfpk.,/" {
            e.clear();
            if pending {
                e.type_text("ni");
            }
            let before = e.candidate();
            assert_eq!(e.key(b as i32, 4), (false, String::new()));
            assert_eq!(e.candidate(), before);
            count += 1;
        }
        e.clear();
        if pending {
            e.type_text("ni");
        }
        assert_eq!(e.key('P' as i32, 5), (false, String::new()));
        count += 1;
    }
    e.clear();
    e.set(c"ascii_punct", false);
    assert!(!e.get(c"ascii_mode") && !e.get(c"full_shape"));
    assert_eq!(e.type_text("nihao,ceshi."), "你好，测试。");
    e.set(c"ascii_punct", true);
    e.set(c"full_shape", true);
    // Known counterexample on librime 1.10.0. Future engines may differ.
    let counterexample = e.type_text("nihao,.");
    assert_eq!(counterexample, "你好，．");
    e.set(c"full_shape", false);
    assert_eq!(e.type_text("nihao,."), "你好,.");
    e.set(c"ascii_mode", true);
    assert_eq!(e.type_text("nihao,."), "nihao,.");
    e.set(c"ascii_mode", false);
    assert_eq!(e.type_text("nihao,."), "你好,.");
    println!("marks_idle=32 marks_pending={marks} delimiter=1 ctrl_combinations={count} full_shape_counterexample={counterexample}");
}
fn p95(v: &mut [u128]) -> u128 {
    v.sort_unstable();
    v[(v.len() * 95).div_ceil(100) - 1]
}
fn main() {
    let digits = match std::env::args().nth(1).as_deref() {
        None | Some("0") => 0,
        Some("10000") => 4,
        Some("100000") => 5,
        _ => panic!("Extra words / 额外合成词数量 0 | 10000 | 100000"),
    };
    let (s, u) = isolated(digits);
    let start = Instant::now();
    let extra = if digits == 0 { 0 } else { 10usize.pow(digits) };
    println!("synthetic_entries={}", 23 + extra);
    println!("startup_rss_kib={}", rss("VmRSS:"));
    let e = Engine::init(&s, &u);
    println!("engine_ready_rss_kib={}", rss("VmRSS:"));
    println!("deployment_ms={}", start.elapsed().as_millis());
    if digits > 0 {
        assert_eq!(
            e.type_text(&format!("{} ", "ba".repeat(digits as usize))),
            "八".repeat(digits as usize)
        );
    }
    regression(&e);
    for (expected, next_code, text) in [
        ("开发 / Code", false, "你好，测试。"),
        ("写作 / Prose", true, "你好,测试."),
    ] {
        assert!(e.key(0xffc1, 0).0); // F4 in the isolated test config
        let menu = e.menu_labels();
        assert!(menu.iter().all(|label| !label.trim().is_empty()));
        let index = menu.iter().position(|label| label == expected).unwrap();
        assert!(e.key('1' as i32 + index as i32, 0).0);
        assert_eq!(e.get(c"ascii_punct"), next_code);
        assert_eq!(e.type_text("nihao,ceshi."), text);
    }
    println!("menu_code_prose_code=pass");
    let mut latency = Vec::with_capacity(10000);
    let mut first = Vec::with_capacity(2000);
    let mut switches = Vec::with_capacity(30);
    for _ in 0..1000 {
        for (i, b) in b"nihao,ni.;".iter().enumerate() {
            let start = Instant::now();
            let (taken, mut output) = e.key(*b as i32, 0);
            let c = e.candidate();
            let ns = start.elapsed().as_nanos();
            latency.push(ns);
            if !taken {
                output.push(*b as char);
            }
            match i {
                1 | 7 => {
                    assert_eq!(c.0, "你");
                    first.push(ns);
                }
                5 => assert_eq!(output, "你好,"),
                8 => assert_eq!(output, "你."),
                9 => assert_eq!(output, ";"),
                _ => assert!(output.is_empty()),
            }
        }
    }
    for i in 0..30 {
        let start = Instant::now();
        e.key(0xffe1, 0);
        e.key(0xffe1, 1 << 30);
        assert_eq!(e.get(c"ascii_mode"), i % 2 == 0);
        switches.push(start.elapsed().as_nanos());
        assert!(e.get(c"ascii_punct") && !e.get(c"full_shape"));
        assert_eq!(
            e.type_text("nihao,"),
            if i % 2 == 0 { "nihao," } else { "你好," }
        );
    }
    println!(
        "keys=10000 calls_p95_ns={} first_ni=2000 ni_p95_ns={} shifts=30 shift_p95_ns={}",
        p95(&mut latency),
        p95(&mut first),
        p95(&mut switches)
    );
    println!(
        "after_load_rss_kib={} peak_rss_kib={}",
        rss("VmRSS:"),
        rss("VmHWM:")
    );
    drop(e);
    println!("finalized_rss_kib={}", rss("VmRSS:"));
}
