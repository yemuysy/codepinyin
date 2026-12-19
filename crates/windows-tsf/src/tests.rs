use super::{
    edit::{Command, Locked, State},
    *,
};
use std::cell::{Cell, RefCell};

/// In-memory document with a sentinel on each side. No OS editor.
/// 完全隔离的内存文档，左右各有一个标记，检查编辑不会波及周围文本。
struct Host {
    focus: FocusToken,
    lease: RefCell<Option<FocusLease>>,
    document: RefCell<String>,
    active: Cell<bool>,
    caret: Cell<bool>,
    deny: Cell<bool>,
    lose_on_begin: Cell<bool>,
    lose_after_write: Cell<bool>,
    refuse_finish: Cell<bool>,
    writes: Cell<usize>,
    closes: Cell<usize>,
}

impl Host {
    fn bind() -> (Self, State<()>) {
        let lease = FocusLease::request(Field::PlainText).unwrap();
        let state = State::new(lease.token());
        (
            Self {
                focus: lease.token(),
                lease: RefCell::new(Some(lease)),
                document: RefCell::new("[]".into()),
                active: Cell::new(false),
                caret: Cell::new(true),
                deny: Cell::new(false),
                lose_on_begin: Cell::new(false),
                lose_after_write: Cell::new(false),
                refuse_finish: Cell::new(false),
                writes: Cell::new(0),
                closes: Cell::new(0),
            },
            state,
        )
    }
    fn apply(&self, state: &mut State<()>, edit: Edit<'_>) -> Result<Effect, Error> {
        state.run(self, Command::prepare(edit)?)
    }
}

impl Locked for Host {
    type Composition = ();
    fn verify(&self) -> Result<(), Error> {
        if !self.focus.is_current() {
            return Err(Error::StaleFocus);
        }
        if self.deny.get() {
            return Err(Error::Denied);
        }
        Ok(())
    }
    fn begin(&self) -> Result<(), Error> {
        if !self.caret.get() {
            return Err(Error::SelectionChanged);
        }
        if self.lose_on_begin.get() {
            self.lease.borrow_mut().take();
        }
        self.active.set(true);
        Ok(())
    }
    fn live(&self, _: &()) -> bool {
        self.active.get()
    }
    fn replace(&self, _: &(), body: &[u16]) -> Result<(), Error> {
        self.verify()?;
        if !self.caret.get() {
            return Err(Error::SelectionChanged);
        }
        let mut text = self.document.borrow_mut();
        let end = text.len() - 1;
        text.replace_range(1..end, &String::from_utf16(body).unwrap());
        self.writes.set(self.writes.get() + 1);
        if self.lose_after_write.get() {
            self.lease.borrow_mut().take();
        }
        Ok(())
    }
    fn finish(&self, _: &()) -> Result<(), Error> {
        self.verify()?;
        if self.refuse_finish.get() {
            return Err(Error::Refused);
        }
        self.active.set(false);
        self.closes.set(self.closes.get() + 1);
        Ok(())
    }
}

#[test]
fn update_then_commit_keeps_boundaries_and_ascii() {
    let (host, mut state) = Host::bind();
    for value in ["ni", "nihao", "你好🙂"] {
        assert_eq!(
            host.apply(&mut state, Edit::Update(value)),
            Ok(Effect::Composing)
        );
        assert_eq!(&*host.document.borrow(), &format!("[{value}]"));
    }
    assert_eq!(
        host.apply(&mut state, Edit::Commit("你好,world();")),
        Ok(Effect::Committed)
    );
    assert_eq!(host.document.borrow().as_str(), "[你好,world();]");
    assert_eq!(host.closes.get(), 1);
    assert_eq!(host.apply(&mut state, Edit::Cancel), Ok(Effect::Idle));
    assert_eq!(host.writes.get(), 4);
}

#[test]
fn cancel_only_erases_own_composition() {
    let (host, mut state) = Host::bind();
    assert_eq!(host.apply(&mut state, Edit::Cancel), Ok(Effect::Idle));
    host.apply(&mut state, Edit::Update("ping")).unwrap();
    assert_eq!(host.apply(&mut state, Edit::Cancel), Ok(Effect::Cancelled));
    assert_eq!(host.document.borrow().as_str(), "[]");
    assert_eq!(host.closes.get(), 1);
    assert_eq!(
        host.apply(&mut state, Edit::Commit(".")),
        Ok(Effect::Committed)
    );
    assert_eq!(host.document.borrow().as_str(), "[.]");
}

#[test]
fn no_implicit_permission() {
    for field in [
        Field::default(),
        Field::Protected,
        Field::ReadOnly,
        Field::AssistiveExclusive,
    ] {
        assert!(matches!(FocusLease::request(field), Err(Error::Denied)));
    }
}

#[test]
fn old_token_stays_invalid_when_focus_returns() {
    let (host, mut state) = Host::bind();
    *host.lease.borrow_mut() = Some(FocusLease::request(Field::PlainText).unwrap());
    assert!(!host.focus.is_current());
    assert_eq!(
        host.apply(&mut state, Edit::Commit("旧")),
        Err(Error::StaleFocus)
    );
    assert_eq!(host.writes.get(), 0);
}

#[test]
fn loss_during_begin_does_not_write() {
    let (host, mut state) = Host::bind();
    host.lose_on_begin.set(true);
    assert_eq!(
        host.apply(&mut state, Edit::Update("pin")),
        Err(Error::StaleFocus)
    );
    assert_eq!(host.writes.get(), 0);
}

#[test]
fn recheck_field_and_caret() {
    let (host, mut state) = Host::bind();
    host.caret.set(false);
    assert_eq!(
        host.apply(&mut state, Edit::Update("x")),
        Err(Error::SelectionChanged)
    );
    assert!(!host.active.get());
    host.caret.set(true);
    host.apply(&mut state, Edit::Update("one")).unwrap();
    host.deny.set(true);
    assert_eq!(
        host.apply(&mut state, Edit::Commit("一")),
        Err(Error::Denied)
    );
    host.deny.set(false);
    host.caret.set(false);
    assert_eq!(
        host.apply(&mut state, Edit::Cancel),
        Err(Error::SelectionChanged)
    );
    assert_eq!(host.document.borrow().as_str(), "[one]");
    assert_eq!(host.writes.get(), 1);
}

#[test]
fn external_termination_cannot_restart_with_old_candidate() {
    let (host, mut state) = Host::bind();
    host.apply(&mut state, Edit::Update("pin")).unwrap();
    host.active.set(false);
    for _ in 0..2 {
        assert_eq!(
            host.apply(&mut state, Edit::Commit("拼")),
            Err(Error::Interrupted)
        );
    }
    assert_eq!(host.writes.get(), 1);
}

#[test]
fn failure_after_write_never_replays() {
    for lost in [false, true] {
        let (host, mut state) = Host::bind();
        host.lose_after_write.set(lost);
        host.refuse_finish.set(!lost);
        assert_eq!(
            host.apply(&mut state, Edit::Commit("字")),
            Err(Error::Uncertain)
        );
        assert_eq!(
            host.apply(&mut state, Edit::Commit("字")),
            Err(Error::Interrupted)
        );
        assert_eq!(host.writes.get(), 1);
        assert_eq!(host.closes.get(), 0);
    }
}

#[test]
fn bound_utf16_before_session() {
    for input in [
        "",
        "\0",
        "a\nb",
        "\u{fffc}",
        &"🙂".repeat(129),
        &"z".repeat(1_000_000),
    ] {
        assert!(matches!(
            Command::prepare(Edit::Update(input)),
            Err(Error::InvalidText)
        ));
        assert!(matches!(
            Command::prepare(Edit::Commit(input)),
            Err(Error::InvalidText)
        ));
    }
    for input in [&"🙂".repeat(128), &"字".repeat(256)] {
        assert!(Command::prepare(Edit::Commit(input)).is_ok());
    }
}

#[test]
fn messages_are_bilingual_and_payload_free() {
    for err in [
        Error::Denied,
        Error::StaleFocus,
        Error::SelectionChanged,
        Error::InvalidText,
        Error::Interrupted,
        Error::Refused,
        Error::Uncertain,
        Error::Host(-1),
    ] {
        let zh = err.message(Language::ZhCn);
        let en = err.message(Language::En);
        assert!(!zh.is_ascii() && en.is_ascii() && !en.is_empty());
        assert_ne!(zh, en);
    }
}

#[test]
fn single_binding_and_revocation_are_permanent() {
    let lease = FocusLease::request(Field::PlainText).unwrap();
    let first = lease.token();
    first.claim().unwrap();
    assert_eq!(lease.token().claim(), Err(Error::StaleFocus));
    first.revoke();
    assert!(!lease.token().is_current());
    assert_eq!(lease.token().claim(), Err(Error::StaleFocus));
    let second = FocusLease::request(Field::PlainText).unwrap();
    second.token().claim().unwrap();
    first.revoke();
    assert!(second.token().is_current());
}
