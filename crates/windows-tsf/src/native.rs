//! Caller-owned TSF interfaces on the owning STA. No keyboard or input service
//! installation, activation, focus changes, or document text retrieval.
//! 仅使用调用方所属单线程单元的 TSF 接口。不安装、不激活、不转移焦点、不取正文。
use crate::edit::{Command, Locked, State};
use crate::{Edit, Effect, Error, FocusToken};
use std::{
    cell::{Cell, RefCell},
    mem::ManuallyDrop,
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
};
use windows::Win32::{
    Foundation::{E_ABORT, S_OK},
    UI::TextServices::*,
};
use windows_core::{
    implement, Error as ComError, IUnknown, Interface, Ref, Result as ComResult, HRESULT,
};

mod focus;
mod scope;

fn host_error(err: ComError) -> Error {
    Error::Host(err.code().0)
}

/// A single editor bound to an already active host's document and client ID.
/// 与已有宿主的文档及客户端 ID 绑定，不能跨线程使用。
pub struct Adapter {
    _watch: focus::Watch,
    pending: Option<Rc<Anchor>>,
    binding: Rc<Binding>,
    state: Rc<RefCell<State<Active>>>,
}

/// A one-shot reply destination for this input and field. Not cloneable.
/// 一次输入对应一个不可复制的回复目标，过期结果不得转交新字段。
#[must_use]
pub struct InputPermit(std::rc::Weak<Anchor>);

// Only the adapter keeps the caret alive. A delayed reply holds a weak
// identity and cannot retain the document or its scope provider.
// 只有适配器持有插入点，延迟回复不会让文档或字段提供方常驻。
type Anchor = Cell<Option<ITfRange>>;

impl Adapter {
    /// Pass the current context explicitly. Do not infer a destination from
    /// whichever editor happens to be active later.
    /// 宿主明确传入目标上下文，禁止稍后跟随另一个焦点改写目标。
    pub fn bind(
        thread: ITfThreadMgr,
        context: ITfContext,
        client_id: u32,
        focus: FocusToken,
    ) -> Result<Self, Error> {
        if client_id == 0 {
            return Err(Error::Denied);
        }
        let watch = focus::Watch::attach(&thread, focus.clone())?;
        let binding = Rc::new(Binding {
            thread,
            context,
            client_id,
            focus: focus.clone(),
        });
        binding.verify()?;
        Ok(Self {
            _watch: watch,
            pending: None,
            binding,
            state: Rc::new(RefCell::new(State::new(focus))),
        })
    }

    fn check(&self) -> Result<(), Error> {
        self.state
            .try_borrow()
            .map_err(|_| Error::Refused)?
            .check()?;
        if let Err(error) = self.binding.verify() {
            self.state
                .try_borrow_mut()
                .map_err(|_| Error::Uncertain)?
                .invalidate();
            self.binding.focus.revoke();
            return Err(error);
        }
        Ok(())
    }

    /// Call before sending input to the engine. Only a single outstanding
    /// request is accepted. A new read supersedes the previous result.
    /// 交给引擎前先检查字段。再次申请将自动废弃前一次结果。
    pub fn begin_input(&mut self) -> Result<InputPermit, Error> {
        self.pending = None;
        self.check()?;
        let binding = self.binding.clone();
        let state = self.state.clone();
        let pending = Rc::new(Anchor::new(None));
        let anchor = pending.clone();
        let result = dispatch(
            |session| {
                // SAFETY: synchronous read only on the host's bound context.
                unsafe {
                    self.binding.context.RequestEditSession(
                        self.binding.client_id,
                        session,
                        TF_ES_SYNC | TF_ES_READ,
                    )
                }
            },
            move |cookie| {
                let host = WindowEdit {
                    binding: &binding,
                    cookie,
                };
                let state = state.try_borrow().map_err(|_| Error::Refused)?;
                state.check()?;
                binding.verify()?;
                anchor.set(Some(host.check_target(state.active())?));
                binding.verify()?;
                Ok(Effect::Idle)
            },
        );
        if let Err(error) = result {
            self.invalidate()?;
            return Err(error);
        }
        self.check()?;
        let permit = InputPermit(Rc::downgrade(&pending));
        self.pending = Some(pending);
        Ok(permit)
    }

    fn invalidate(&self) -> Result<(), Error> {
        self.binding.focus.revoke();
        self.state
            .try_borrow_mut()
            .map_err(|_| Error::Uncertain)?
            .invalidate();
        Ok(())
    }

    /// Only in a host callback that allows synchronous TSF edits.
    /// 只在宿主允许同步 TSF 编辑的回调中调用。
    pub fn apply(&mut self, permit: InputPermit, edit: Edit<'_>) -> Result<Effect, Error> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|current| std::ptr::eq(Rc::as_ptr(current), permit.0.as_ptr()))
        {
            return Err(Error::StaleFocus);
        }
        let expected = self
            .pending
            .take()
            .and_then(|value| value.take())
            .ok_or(Error::StaleFocus)?;
        self.check()?;
        let cmd = Command::prepare(edit)?;
        let binding = self.binding.clone();
        let state = self.state.clone();
        let answer = dispatch(
            |session| {
                // SAFETY: caller's thread and context were checked. The session
                // owns its data, and the callback is disarmed on return.
                unsafe {
                    self.binding.context.RequestEditSession(
                        self.binding.client_id,
                        session,
                        TF_ES_SYNC | TF_ES_READWRITE,
                    )
                }
            },
            move |cookie| {
                let host = WindowEdit {
                    binding: &binding,
                    cookie,
                };
                host.verify()?;
                let current = host.caret()?;
                // SAFETY: both are collapsed ranges from this context. Use
                // the new lock's cookie, never a cookie from an old session.
                if !unsafe { current.IsEqualStart(cookie, &expected, TF_ANCHOR_END) }
                    .map_err(host_error)?
                    .as_bool()
                {
                    return Err(Error::SelectionChanged);
                }
                state
                    .try_borrow_mut()
                    .map_err(|_| Error::Refused)?
                    .run(&host, cmd)
            },
        );
        if answer.is_err() {
            self.invalidate()?;
        } else if !self.binding.focus.is_current() {
            self.invalidate()?;
            return Err(Error::Uncertain);
        }
        answer
    }
}

struct Binding {
    thread: ITfThreadMgr,
    context: ITfContext,
    client_id: u32,
    focus: FocusToken,
}

impl Binding {
    fn verify(&self) -> Result<(), Error> {
        if !self.focus.is_current() {
            return Err(Error::StaleFocus);
        }
        // SAFETY: all interfaces belong to the same STA, never marshalled out.
        // Only TSF state and COM identities are queried. No text is requested.
        unsafe {
            let flags = self
                .thread
                .cast::<ITfThreadMgrEx>()
                .map_err(host_error)?
                .GetActiveFlags()
                .map_err(host_error)?;
            if !flags_allowed(flags) {
                return Err(Error::Denied);
            }
            let status = self.context.GetStatus().map_err(host_error)?;
            if !status_allowed(status) {
                return Err(Error::Denied);
            }
            if !self.thread.IsThreadFocus().map_err(host_error)?.as_bool() {
                return Err(Error::StaleFocus);
            }
        }
        self.verify_document()
    }

    fn verify_document(&self) -> Result<(), Error> {
        // SAFETY: verify the current top independently of focus notifications.
        // An unfocused thread can change its TSF document silently.
        let current = unsafe { self.thread.GetFocus().and_then(|doc| doc.GetTop()) };
        if let Ok(top) = current {
            if self.matches(&top).is_ok() {
                return Ok(());
            }
        }
        self.focus.revoke();
        Err(Error::StaleFocus)
    }

    fn matches(&self, context: &ITfContext) -> Result<(), Error> {
        let current = context.cast::<IUnknown>().map_err(host_error)?;
        let expected = self.context.cast::<IUnknown>().map_err(host_error)?;
        if self.focus.is_current() && current.as_raw() == expected.as_raw() {
            Ok(())
        } else {
            Err(Error::StaleFocus)
        }
    }
}

fn flags_allowed(flags: u32) -> bool {
    flags & TF_TMF_ACTIVATED != 0
        && flags & (TF_TMF_SECUREMODE | TF_TMF_NOACTIVATETIP | TF_TMF_UIELEMENTENABLEDONLY) == 0
}

fn status_allowed(status: TS_STATUS) -> bool {
    status.dwDynamicFlags & (TF_SD_READONLY | TF_SD_LOADING) == 0
        && status.dwStaticFlags & (TF_SS_DISJOINTSEL | TF_SS_TRANSITORY) == 0
}

type Action = Box<dyn FnOnce(u32) -> Result<Effect, Error>>;

struct Slot {
    action: Cell<Option<Action>>,
    answer: Cell<Option<Result<Effect, Error>>>,
}

// Only the STA that requested the edit may use these callbacks.
// 仅允许申请编辑的线程执行回调。
#[implement(ITfEditSession, Agile = false)]
struct Session(Rc<Slot>);

impl ITfEditSession_Impl for Session_Impl {
    fn DoEditSession(&self, cookie: u32) -> ComResult<()> {
        let Some(action) = self.0.action.take() else {
            return Err(ComError::from_hresult(E_ABORT));
        };
        let result =
            catch_unwind(AssertUnwindSafe(|| action(cookie))).unwrap_or(Err(Error::Uncertain));
        self.0.answer.set(Some(result));
        result
            .map(|_| ())
            .map_err(|_| ComError::from_hresult(E_ABORT))
    }
}

fn dispatch(
    request: impl FnOnce(&ITfEditSession) -> ComResult<HRESULT>,
    apply: impl FnOnce(u32) -> Result<Effect, Error> + 'static,
) -> Result<Effect, Error> {
    let slot = Rc::new(Slot {
        action: Cell::new(Some(Box::new(apply))),
        answer: Cell::new(None),
    });
    let session: ITfEditSession = Session(slot.clone()).into();
    let hr = request(&session);
    // A retained or late callback no longer owns an edit.
    // 延迟或重复的回调没有再次写入的机会。
    drop(slot.action.take());
    match (slot.answer.take(), hr) {
        (Some(Ok(effect)), Ok(S_OK)) => Ok(effect),
        (Some(Err(error)), _) => Err(error),
        (Some(Ok(_)), _) => Err(Error::Uncertain),
        (None, Err(error)) => Err(host_error(error)),
        (None, Ok(code)) if code.is_err() => Err(Error::Host(code.0)),
        (None, Ok(_)) => Err(Error::Refused),
    }
}

struct Active {
    composition: ITfComposition,
    live: Rc<Cell<bool>>,
    units: Cell<i32>,
}

// A separate flag per composition prevents an old sink from cancelling a
// newer composition. No document handle is retained by the sink.
// 每次组词单独持有终止标志，旧回调不会终止后续组词。
#[implement(ITfCompositionSink, Agile = false)]
struct Sink(Rc<Cell<bool>>);

impl ITfCompositionSink_Impl for Sink_Impl {
    fn OnCompositionTerminated(&self, _: u32, _: Ref<ITfComposition>) -> ComResult<()> {
        self.0.set(false);
        Ok(())
    }
}

struct WindowEdit<'a> {
    binding: &'a Binding,
    cookie: u32,
}

// TF_SELECTION::range uses ManuallyDrop in the Win32 bindings. Always release
// the one owned reference, even on an error or a refused selection.
// 绑定层的选区不自动释放，所有返回路径均归还持有的引用。
#[derive(Default)]
struct Selection(TF_SELECTION);
impl Drop for Selection {
    fn drop(&mut self) {
        // SAFETY: default is None, successful GetSelection supplies an owned
        // reference, and outgoing selections transfer one local reference here.
        unsafe { ManuallyDrop::drop(&mut self.0.range) }
    }
}

impl WindowEdit<'_> {
    fn caret(&self) -> Result<ITfRange, Error> {
        let mut sel = Selection::default();
        let mut count = 0;
        // SAFETY: one initialized out parameter lives through the call. The
        // default selection is sufficient because disjoint stores are denied.
        unsafe {
            self.binding
                .context
                .GetSelection(
                    self.cookie,
                    TF_DEFAULT_SELECTION,
                    std::slice::from_mut(&mut sel.0),
                    &mut count,
                )
                .map_err(host_error)?;
            let range = sel.0.range.as_ref().ok_or(Error::SelectionChanged)?;
            if count != 1
                || sel.0.style.fInterimChar.as_bool()
                || !range.IsEmpty(self.cookie).map_err(host_error)?.as_bool()
            {
                return Err(Error::SelectionChanged);
            }
            self.binding
                .matches(&range.GetContext().map_err(host_error)?)?;
            scope::require_text(&self.binding.context, self.cookie, range)?;
            Ok(range.clone())
        }
    }

    fn checked_range(&self, active: &Active) -> Result<ITfRange, Error> {
        if !self.live(active) {
            return Err(Error::Interrupted);
        }
        // SAFETY: this is a fresh range from our own live composition.
        // Shift a clone only. This checks its width without reading text.
        unsafe {
            let range = active.composition.GetRange().map_err(host_error)?;
            self.binding
                .matches(&range.GetContext().map_err(host_error)?)?;
            let mut moved = 0;
            let copy = range.Clone().map_err(host_error)?;
            if active.units.get() != 0 {
                copy.ShiftStart(
                    self.cookie,
                    active.units.get(),
                    &mut moved,
                    std::ptr::null(),
                )
                .map_err(host_error)?;
            }
            if moved != active.units.get()
                || !copy
                    .IsEqualStart(self.cookie, &range, TF_ANCHOR_END)
                    .map_err(host_error)?
                    .as_bool()
            {
                return Err(Error::SelectionChanged);
            }
            scope::require_text(&self.binding.context, self.cookie, &range)?;
            Ok(range)
        }
    }

    fn range_at_caret(&self, active: &Active, caret: &ITfRange) -> Result<ITfRange, Error> {
        let range = self.checked_range(active)?;
        // SAFETY: both anchors refer to this document under the same lock.
        if !unsafe { range.IsEqualEnd(self.cookie, caret, TF_ANCHOR_END) }
            .map_err(host_error)?
            .as_bool()
        {
            return Err(Error::SelectionChanged);
        }
        Ok(range)
    }

    fn check_target(&self, active: Option<&Active>) -> Result<ITfRange, Error> {
        let caret = self.caret()?;
        if let Some(active) = active {
            self.range_at_caret(active, &caret)?;
        }
        Ok(caret)
    }

    fn verify_live(&self, active: &Active) -> Result<(), Error> {
        self.verify()?;
        if self.live(active) {
            Ok(())
        } else {
            Err(Error::Interrupted)
        }
    }

    fn place_caret(&self, active: &Active) -> Result<(), Error> {
        let caret = self.checked_range(active)?;
        // SAFETY: collapse the returned range, not the composition or document.
        unsafe { caret.Collapse(self.cookie, TF_ANCHOR_END) }.map_err(host_error)?;
        let sel = Selection(TF_SELECTION {
            range: ManuallyDrop::new(Some(caret)),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: false.into(),
            },
        });
        self.verify_live(active)?;
        // SAFETY: the range is retained until SetSelection returns.
        unsafe {
            self.binding
                .context
                .SetSelection(self.cookie, std::slice::from_ref(&sel.0))
        }
        .map_err(host_error)
    }
}

impl Locked for WindowEdit<'_> {
    type Composition = Active;
    fn verify(&self) -> Result<(), Error> {
        // SAFETY: the ID belongs to the calling host's active TSF client.
        let writable = unsafe { self.binding.context.InWriteSession(self.binding.client_id) }
            .map_err(host_error)?;
        if !writable.as_bool() {
            return Err(Error::Denied);
        }
        self.binding.verify()
    }

    fn live(&self, active: &Active) -> bool {
        active.live.get()
    }

    fn begin(&self) -> Result<Active, Error> {
        let caret = self.caret()?;
        let manager = self
            .binding
            .context
            .cast::<ITfContextComposition>()
            .map_err(host_error)?;
        let live = Rc::new(Cell::new(true));
        let sink: ITfCompositionSink = Sink(live.clone()).into();
        self.verify()?;
        // SAFETY: we own the write lock and start on a collapsed caret only.
        // A successful HRESULT with a null result also fails in the binding.
        let composition =
            unsafe { manager.StartComposition(self.cookie, &caret, &sink) }.map_err(host_error)?;
        Ok(Active {
            composition,
            live,
            units: Cell::new(0),
        })
    }

    fn replace(&self, active: &Active, text: &[u16]) -> Result<(), Error> {
        let range = self.range_at_caret(active, &self.caret()?)?;
        self.verify_live(active)?;
        // SAFETY: text belongs to the bounded, caller-supplied command. The
        // empty slice deletes only our composition during explicit cancellation.
        unsafe { range.SetText(self.cookie, 0, text) }.map_err(|_| Error::Uncertain)?;
        active.units.set(text.len() as i32);
        self.place_caret(active).map_err(|_| Error::Uncertain)
    }

    fn finish(&self, active: &Active) -> Result<(), Error> {
        self.check_target(Some(active))?;
        self.verify_live(active)?;
        // SAFETY: our own composition and its live edit cookie on the STA.
        unsafe { active.composition.EndComposition(self.cookie) }.map_err(host_error)
    }
}

#[cfg(test)]
mod mock;

#[cfg(test)]
mod metadata;

#[cfg(test)]
mod documents;
