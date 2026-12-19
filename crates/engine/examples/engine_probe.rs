// SPDX-License-Identifier: MIT
//! Run only in a disposable verified bundle. Synthetic keys only.
//! 仅在已校验的临时副本中运行，只提交预设按键。
use codepinyin_engine::{Engine, Error, Key, Snapshot, Startup};
use std::{path::PathBuf, time::Instant};

fn entered(engine: &mut Engine, ascii: &str) -> (String, Snapshot) {
    let mut out = String::new();
    let mut view = Snapshot::default();
    for c in ascii.chars() {
        view = engine.input(Key::Ascii(c)).unwrap();
        out.push_str(&view.committed);
        if !view.consumed {
            out.push(c);
        }
    }
    (out, view)
}
fn punctuation(engine: &mut Engine) {
    let mut n = 0;
    for c in ('!'..='~').filter(|c| c.is_ascii_punctuation()) {
        engine.cancel().unwrap();
        let s = c.to_string();
        assert_eq!(entered(engine, &s).0, s);
        engine.cancel().unwrap();
        let (commit, snapshot) = entered(engine, &format!("nihao{c}"));
        if c == '\'' {
            assert!(commit.is_empty());
            assert_eq!(snapshot.candidates[0], "你好");
        } else {
            assert_eq!(commit, format!("你好{c}"));
            assert!(snapshot.raw.is_empty());
        }
        n += 1;
    }
    assert_eq!(n, 32);
}
fn scenarios(engine: &mut Engine) {
    for (ascii, target) in [
        ("nihao,ceshi();", "你好,测试();"),
        ("zhongwen:ceshi();", "中文:测试();"),
        ("daima!=3.14", "代码!=3.14"),
        ("xi'an ", "西安"),
        ("xian ", "先"),
    ] {
        engine.cancel().unwrap();
        let (commit, s) = entered(engine, ascii);
        assert_eq!(commit, target);
        assert!(s.preedit.is_empty());
    }
    punctuation(engine);
    engine.cancel().unwrap();
    let (commit, menu) = entered(engine, "nihao");
    assert!(commit.is_empty());
    assert_eq!(menu.raw, "nihao");
    assert!(!menu.preedit.is_empty());
    assert_eq!(menu.highlighted, Some(0));
    assert_eq!(menu.candidates[0], "你好");
    assert_eq!(
        engine.choose(menu.revision, usize::MAX),
        Err(Error::StaleCandidate)
    );
    let chosen = engine.choose(menu.revision, 0).unwrap();
    assert_eq!(chosen.committed, "你好");
    assert!(chosen.raw.is_empty() && chosen.candidates.is_empty());
    assert_eq!(engine.choose(menu.revision, 0), Err(Error::StaleCandidate));
    let (_, menu) = entered(engine, "ni");
    let page2 = engine.input(Key::PageDown).unwrap();
    assert!(!page2.candidates.is_empty());
    assert_ne!(menu.candidates, page2.candidates);
    assert_eq!(engine.choose(menu.revision, 0), Err(Error::StaleCandidate));
    let page1 = engine.input(Key::PageUp).unwrap();
    assert_eq!(menu.candidates, page1.candidates);
    assert_eq!(
        engine.choose(page1.revision, 1).unwrap().committed,
        page1.candidates[1]
    );
    let (_, edited) = entered(engine, "ceshii");
    assert_eq!(edited.raw, "ceshii");
    let back = engine.input(Key::Backspace).unwrap();
    assert_eq!(back.raw, "ceshi");
    let left = engine.input(Key::Left).unwrap();
    assert!(left.cursor < back.cursor);
    let right = engine.input(Key::Right).unwrap();
    // Rime may move left by a syllable and right by a character.
    let mut right = right;
    assert!(right.cursor > left.cursor);
    for _ in 0..back.raw.len() {
        if right.cursor == back.cursor {
            break;
        }
        right = engine.input(Key::Right).unwrap();
    }
    assert_eq!(right.cursor, back.cursor);
    assert_eq!(right.raw, back.raw);
    assert_eq!(right.preedit, back.preedit);
    let cancelled = engine.cancel().unwrap();
    assert!(
        cancelled.raw.is_empty()
            && cancelled.committed.is_empty()
            && cancelled.candidates.is_empty()
    );
    assert_eq!(engine.choose(back.revision, 0), Err(Error::StaleCandidate));
    assert_eq!(engine.input(Key::Ascii('\0')), Err(Error::InvalidKey));
    entered(engine, "ceshi");
    assert_eq!(engine.input(Key::Space).unwrap().committed, "测试");
    let (_, old) = entered(engine, "ni");
    let next = engine.new_session().unwrap();
    assert!(next.raw.is_empty() && next.committed.is_empty());
    assert_eq!(engine.choose(old.revision, 0), Err(Error::StaleCandidate));
    let (_, active) = entered(engine, "nihao");
    assert_eq!(engine.set_ascii_punct(false), Err(Error::CompositionActive));
    assert_eq!(engine.choose(active.revision, 0).unwrap().committed, "你好");
    assert_eq!(entered(engine, ",").0, ",");
    engine.set_ascii_punct(false).unwrap();
    assert_eq!(entered(engine, "nihao,ceshi();").0, "你好，测试（）；");
    engine.new_session().unwrap();
    assert_eq!(entered(engine, "nihao,").0, "你好，");
    engine.set_ascii_punct(true).unwrap();
    assert_eq!(entered(engine, "nihao,ceshi();").0, "你好,测试();");
    println!("mode_switch=pass busy_rejected=pass session_mode=pass");
    println!("scenarios=pass examples=5 idle_ascii=32 pending_ascii=31 apostrophe=delimiter menu=pass edit=pass cancel=pass new_session=pass");
}
fn bench(engine: &mut Engine) {
    let mut ticks = Vec::with_capacity(10000);
    for _ in 0..1000 {
        for c in "nihao,ni,.".chars() {
            let t = Instant::now();
            let _view = engine.input(Key::Ascii(c)).unwrap();
            ticks.push(t.elapsed().as_nanos());
        }
    }
    assert_eq!(ticks.len(), 10000);
    ticks.sort_unstable();
    println!(
        "keys={} p95_ns={} max_ns={}",
        ticks.len(),
        ticks[9499],
        ticks[9999]
    );
}
#[cfg(windows)]
fn memory(label: &str) {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Memory {
        bytes: u32,
        faults: u32,
        peak_ws: usize,
        ws: usize,
        pools: [usize; 4],
        page: usize,
        peak_page: usize,
        private: usize,
        private_ws: usize,
        shared: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(process: *mut c_void, dst: *mut Memory, size: u32) -> i32;
    }
    let mut m = Memory::default();
    // SAFETY: fixed Windows x64 PROCESS_MEMORY_COUNTERS_EX2 layout and a writable stack slot.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut m,
            std::mem::size_of::<Memory>() as u32,
        )
    };
    if ok != 0 {
        println!("phase={label} private_ws_kib={} ws_kib={} private_commit_kib={} peak_ws_kib={} peak_commit_kib={}",m.private_ws/1024,m.ws/1024,m.private/1024,m.peak_ws/1024,m.peak_page/1024);
    }
}
#[cfg(target_os = "linux")]
fn memory(label: &str) {
    let t = std::fs::read_to_string("/proc/self/status").unwrap();
    let v = |name: &str| {
        t.lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
    };
    println!(
        "phase={label} rss_kib={} peak_rss_kib={}",
        v("VmRSS:"),
        v("VmHWM:")
    );
}
fn main() {
    let here: PathBuf = std::env::current_dir().unwrap();
    assert!(
        here.join(".codepinyin-engine-lab").is_file(),
        "缺少隔离标记 / Missing isolated bundle marker"
    );
    let mode = match std::env::args().nth(1).as_deref() {
        Some("deploy") => Startup::Deploy,
        Some("reuse") => Startup::Reuse,
        Some("reject") => {
            assert!(matches!(
                Engine::open(&here, Startup::Deploy),
                Err(Error::RuntimeMismatch)
            ));
            println!("tampered_runtime=rejected");
            return;
        }
        _ => panic!("仅限隔离测试 / Isolated test only · engine_probe deploy|reuse|reject"),
    };
    memory("before");
    let now = Instant::now();
    let mut engine = Engine::open(&here, mode).unwrap();
    println!("mode={mode:?} ready_us={}", now.elapsed().as_micros());
    assert!(matches!(
        Engine::open(&here, mode),
        Err(Error::AlreadyOpened)
    ));
    memory("ready");
    scenarios(&mut engine);
    if here.join("user/codepinyin_plus.dict.yaml").is_file() {
        engine.cancel().unwrap();
        for (keys, expected) in [("juequling", "绝区零"), ("daimabuquan", "代码补全")] {
            let (_, view) = entered(&mut engine, keys);
            let index = view
                .candidates
                .iter()
                .position(|c| c == expected)
                .expect("缺少扩展候选 / Missing test word");
            assert_eq!(
                engine.choose(view.revision, index).unwrap().committed,
                expected
            );
        }
        println!("vocabulary=pass extra_candidates=2");
    }
    bench(&mut engine);
    memory("input");
    drop(engine);
    memory("after");
    assert!(matches!(
        Engine::open(&here, mode),
        Err(Error::AlreadyOpened)
    ));
    println!("finalized=pass");
}
