// SPDX-License-Identifier: MIT
//! 本地试打窗口。系统输入适配器独立验证。 / Local typing window, separate from OS integration.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bundle;
use codepinyin_engine::{Engine, Error, Key, Snapshot, Startup};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
};
use tauri::Manager;
use tokio::sync::oneshot;

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Action {
    Begin { code: bool },
    Mode { code: bool },
    Key { value: String },
    Pick { revision: u64, index: usize },
    Cancel,
}

fn logical(value: &str) -> Result<Key, Error> {
    match value {
        " " => Ok(Key::Space),
        "Backspace" => Ok(Key::Backspace),
        "Enter" => Ok(Key::Enter),
        "ArrowLeft" => Ok(Key::Left),
        "ArrowRight" => Ok(Key::Right),
        "PageUp" => Ok(Key::PageUp),
        "PageDown" => Ok(Key::PageDown),
        _ if value.len() == 1 && value.as_bytes()[0].is_ascii_graphic() => {
            Ok(Key::Ascii(value.as_bytes()[0] as char))
        }
        _ => Err(Error::InvalidKey),
    }
}

#[derive(Serialize)]
struct Frame {
    revision: u64,
    raw: String,
    preedit: String,
    caret: usize,
    candidates: Vec<String>,
    highlighted: Option<usize>,
    committed: String,
    consumed: bool,
}
impl From<Snapshot> for Frame {
    fn from(s: Snapshot) -> Self {
        Self {
            revision: s.revision,
            raw: s.raw,
            // JS uses UTF-16 indices, Rime supplies a UTF-8 byte offset.
            // JS 使用 UTF-16 下标，引擎返回 UTF-8 字节偏移。
            caret: s
                .preedit
                .get(..s.cursor)
                .unwrap_or_default()
                .encode_utf16()
                .count(),
            preedit: s.preedit,
            candidates: s.candidates,
            highlighted: s.highlighted,
            committed: s.committed,
            consumed: s.consumed,
        }
    }
}
fn step(engine: &mut Engine, action: Action) -> Result<Frame, Error> {
    match action {
        Action::Begin { code } => {
            engine.new_session()?;
            engine.set_ascii_punct(code)
        }
        Action::Mode { code } => engine.set_ascii_punct(code),
        Action::Cancel => engine.cancel(),
        Action::Key { value } => engine.input(logical(&value)?),
        Action::Pick { revision, index } => engine.choose(revision, index),
    }
    .map(Frame::from)
}

#[derive(Serialize)]
#[serde(untagged)]
enum Issue {
    Code(&'static str),
    Native { zh: &'static str, en: &'static str },
}
impl From<Error> for Issue {
    fn from(error: Error) -> Self {
        if matches!(error, Error::AlreadyOpened | Error::NativeFailure) {
            return Self::Code("restart");
        }
        Self::Native {
            zh: error.message(true),
            en: error.message(false),
        }
    }
}
type Reply = Result<Frame, Issue>;
type Request = (Action, oneshot::Sender<Reply>);
struct Service {
    tx: mpsc::SyncSender<Option<Request>>,
    stop: Arc<AtomicBool>,
    task: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Service {
    fn create() -> std::io::Result<Self> {
        // 有界队列。空闲时阻塞，无后台定时器。 / Bounded queue, blocking while idle.
        let (tx, rx) = mpsc::sync_channel::<Option<Request>>(8);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let task = thread::Builder::new()
            .name("codepinyin".into())
            .spawn(move || {
                let mut engine = None;
                while let Ok(Some((action, reply))) = rx.recv() {
                    if stopping.load(Ordering::Acquire) {
                        break;
                    }
                    if reply.is_closed() {
                        continue;
                    }
                    let result = (|| {
                        if engine.is_none() {
                            if !matches!(action, Action::Begin { .. }) {
                                return Err(Issue::Code("starting"));
                            }
                            let root = bundle::prepare(&stopping).map_err(Issue::Code)?;
                            engine = Some(Engine::open(&root, Startup::Reuse)?);
                        }
                        let current = engine.as_mut().ok_or(Issue::Code("failed"))?;
                        Ok(step(current, action)?)
                    })();
                    let _ = reply.send(result);
                }
            })?;
        Ok(Self {
            tx,
            stop,
            task: Mutex::new(Some(task)),
        })
    }
    fn stop(&self) {
        if let Ok(mut task) = self.task.lock() {
            if let Some(handle) = task.take() {
                self.stop.store(true, Ordering::Release);
                let _ = self.tx.try_send(None);
                let _ = handle.join();
            }
        }
    }
}

#[tauri::command]
async fn update(
    window: tauri::WebviewWindow,
    service: tauri::State<'_, Service>,
    action: Action,
) -> Reply {
    if window.label() != "main" {
        return Err(Issue::Code("failed"));
    }
    let (tx, rx) = oneshot::channel();
    service
        .tx
        .try_send(Some((action, tx)))
        .map_err(|_| Issue::Code("busy"))?;
    rx.await.map_err(|_| Issue::Code("failed"))?
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--compile-dictionary" {
        if bundle::compile_child().is_err() {
            std::process::exit(2)
        }
        return;
    }
    if !args.is_empty() {
        std::process::exit(2)
    }
    let Ok(service) = Service::create() else {
        std::process::exit(3)
    };
    let app = tauri::Builder::default()
        .manage(service)
        .invoke_handler(tauri::generate_handler![update])
        .build(tauri::generate_context!());
    let Ok(app) = app else { std::process::exit(4) };
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            app.state::<Service>().stop()
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_only_for_unrecoverable_native_errors() {
        for error in [Error::NativeFailure, Error::AlreadyOpened] {
            assert!(matches!(Issue::from(error), Issue::Code("restart")));
        }
        for error in [Error::InvalidKey, Error::TooLong, Error::StaleCandidate] {
            assert!(matches!(Issue::from(error), Issue::Native { .. }));
        }
    }
    #[test]
    fn preedit_offsets_match_browser() {
        let s = Snapshot {
            revision: 1,
            raw: "x".into(),
            preedit: "字𠀀x".into(),
            cursor: 7,
            candidates: vec![],
            highlighted: None,
            committed: String::new(),
            consumed: true,
        };
        assert_eq!(Frame::from(s).caret, 3);
    }

    #[test]
    fn single_logical_keys() {
        for invalid in [
            "",
            "ctrl",
            "\n",
            "绝",
            "x y",
            "ArrowDown",
            "Control",
            "\u{7f}",
        ] {
            assert_eq!(logical(invalid), Err(Error::InvalidKey));
        }
        for byte in 32..=126u8 {
            assert!(logical(&(byte as char).to_string()).is_ok());
        }
        assert_eq!(logical("PageDown"), Ok(Key::PageDown));
    }
    #[test]
    fn idle_worker_stops_once() {
        let service = Service::create().unwrap();
        service.stop();
        service.stop();
        assert!(service.tx.try_send(None).is_err());
    }
}
