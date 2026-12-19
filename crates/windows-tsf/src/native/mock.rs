//! In-process TSF test doubles. All interfaces and strings are synthetic.
//! 进程内 TSF 模拟对象。所有接口与字符串均为合成测试数据。
use super::metadata::{attribute, Metadata};
use super::*;
use crate::{Field, FocusLease};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::{
    Foundation::{E_NOTIMPL, HWND},
    System::Com::IDataObject,
};
use windows_core::{IUnknownImpl, OutRef, BOOL, GUID, PCWSTR, PWSTR};

const CLIENT: u32 = 19;
const COOKIE: u32 = 23;

fn require(ok: bool) -> ComResult<()> {
    if ok {
        Ok(())
    } else {
        Err(ComError::from_hresult(E_ABORT))
    }
}

#[derive(Default)]
struct Data {
    text: RefCell<Vec<u16>>,
    cursor: Cell<i32>,
    selected: Cell<bool>,
    secure: Cell<bool>,
    read_only: Cell<bool>,
    writable: Cell<bool>,
    other_document: Cell<bool>,
    switch_on_lock: Cell<bool>,
    refuse_start: Cell<bool>,
    refuse_selection: Cell<bool>,
    status_flags: Cell<u32>,
    session_flags: Cell<u32>,
    writes: Cell<u32>,
    ends: Cell<u32>,
    requests: Cell<u32>,
    checks: Cell<u32>,
    purpose: Cell<Metadata>,
    hide_scope: Cell<bool>,
    change_on_write: Cell<bool>,
    change_on_start: Cell<bool>,
    focus_on_write: Cell<bool>,
    fail_documents: Cell<bool>,
    thread_sink: RefCell<Option<ITfThreadFocusSink>>,
    doc_sink: RefCell<Option<ITfThreadMgrEventSink>>,
    sink: RefCell<Option<ITfCompositionSink>>,
}

#[implement(
    ITfThreadMgrEx,
    ITfSource,
    ITfReadOnlyProperty,
    ITfDocumentMgr,
    ITfContext,
    ITfContextComposition,
    ITfComposition,
    Agile = false
)]
struct FakeStore(Rc<Data>);

#[implement(ITfRange, Agile = false)]
struct FakeRange {
    context: ITfContext,
    data: Rc<Data>,
    start: Cell<i32>,
    end: Cell<i32>,
}

fn range(context: ITfContext, data: Rc<Data>, start: i32, end: i32) -> ITfRange {
    FakeRange {
        context,
        data,
        start: Cell::new(start),
        end: Cell::new(end),
    }
    .into()
}

// Unsupported operations always decline, including all text retrieval.
// 未使用的接口一律拒绝，包括所有正文读取操作。
impl ITfThreadMgr_Impl for FakeStore_Impl {
    #[rustfmt::skip]
    fn Activate(&self) -> ComResult<u32> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn Deactivate(&self) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn CreateDocumentMgr(&self) -> ComResult<ITfDocumentMgr> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn EnumDocumentMgrs(&self) -> ComResult<IEnumTfDocumentMgrs> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn GetFocus(&self) -> ComResult<ITfDocumentMgr> {
        Ok(self.to_interface())
    }
#[rustfmt::skip]
    fn SetFocus(&self, _: Ref<ITfDocumentMgr>) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn AssociateFocus(&self, _: HWND, _: Ref<ITfDocumentMgr>) -> ComResult<ITfDocumentMgr> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn IsThreadFocus(&self) -> ComResult<BOOL> {
        Ok(true.into())
    }
#[rustfmt::skip]
    fn GetFunctionProvider(&self, _: *const GUID) -> ComResult<ITfFunctionProvider> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn EnumFunctionProviders(&self) -> ComResult<IEnumTfFunctionProviders> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetGlobalCompartment(&self) -> ComResult<ITfCompartmentMgr> { Err(ComError::from_hresult(E_NOTIMPL)) }
}
impl ITfThreadMgrEx_Impl for FakeStore_Impl {
    #[rustfmt::skip]
    fn ActivateEx(&self, _: *mut u32, _: u32) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn GetActiveFlags(&self) -> ComResult<u32> {
        Ok(TF_TMF_ACTIVATED
            | if self.0.secure.get() {
                TF_TMF_SECUREMODE
            } else {
                0
            })
    }
}
impl ITfDocumentMgr_Impl for FakeStore_Impl {
    #[rustfmt::skip]
    fn CreateContext(&self, _: u32, _: u32, _: Ref<IUnknown>, _: OutRef<ITfContext>, _: *mut u32) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn Push(&self, _: Ref<ITfContext>) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn Pop(&self, _: u32) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn GetTop(&self) -> ComResult<ITfContext> {
        if self.0.other_document.get() {
            Ok(FakeStore(Rc::new(Data::default())).into())
        } else {
            Ok(self.to_interface())
        }
    }
#[rustfmt::skip]
    fn GetBase(&self) -> ComResult<ITfContext> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn EnumContexts(&self) -> ComResult<IEnumTfContexts> { Err(ComError::from_hresult(E_NOTIMPL)) }
}
impl ITfContext_Impl for FakeStore_Impl {
    fn RequestEditSession(
        &self,
        tid: u32,
        pes: Ref<ITfEditSession>,
        dwflags: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    ) -> ComResult<HRESULT> {
        require(tid == CLIENT && !self.0.writable.get())?;
        let write = dwflags == TF_ES_SYNC | TF_ES_READWRITE;
        if write {
            self.0.requests.set(self.0.requests.get() + 1);
            if self.0.change_on_write.get() {
                self.0.purpose.set(Metadata::Values(&[IS_PRIVATE]));
            }
            if self.0.focus_on_write.get() {
                let sink = self
                    .0
                    .thread_sink
                    .borrow()
                    .clone()
                    .ok_or_else(|| ComError::from_hresult(E_ABORT))?;
                // SAFETY: synthetic, synchronous blur and return on this STA.
                unsafe {
                    sink.OnKillThreadFocus()?;
                    sink.OnSetThreadFocus()?;
                }
            }
        } else {
            require(dwflags == TF_ES_SYNC | TF_ES_READ)?;
            self.0.checks.set(self.0.checks.get() + 1);
        }
        self.0.session_flags.set(dwflags.0);
        if write && self.0.switch_on_lock.get() {
            self.0.other_document.set(true);
        }
        let callback = pes.ok()?;
        self.0.writable.set(write);
        // SAFETY: the supplied editor callback lives for this synchronous call.
        let result = unsafe { callback.DoEditSession(COOKIE) };
        self.0.writable.set(false);
        Ok(result.map_or_else(|err| err.code(), |_| S_OK))
    }
    fn InWriteSession(&self, tid: u32) -> ComResult<BOOL> {
        Ok((tid == CLIENT && self.0.writable.get()).into())
    }
    fn GetSelection(
        &self,
        ec: u32,
        ulindex: u32,
        ulcount: u32,
        pselection: *mut TF_SELECTION,
        pcfetched: *mut u32,
    ) -> ComResult<()> {
        require(
            ec == COOKIE
                && ulindex == TF_DEFAULT_SELECTION
                && ulcount == 1
                && !pselection.is_null()
                && !pcfetched.is_null(),
        )?;
        let at = self.0.cursor.get();
        let r = range(
            self.to_interface(),
            self.0.clone(),
            at,
            at + i32::from(self.0.selected.get()),
        );
        // SAFETY: the adapter supplied one writable slot and a count.
        unsafe {
            pselection.write(TF_SELECTION {
                range: ManuallyDrop::new(Some(r)),
                style: TF_SELECTIONSTYLE::default(),
            });
            pcfetched.write(1);
        }
        Ok(())
    }
    fn SetSelection(
        &self,
        ec: u32,
        ulcount: u32,
        pselection: *const TF_SELECTION,
    ) -> ComResult<()> {
        require(
            ec == COOKIE && ulcount == 1 && !pselection.is_null() && !self.0.refuse_selection.get(),
        )?;
        // SAFETY: this is the adapter's single live selection during the call.
        let selection = unsafe { &*pselection };
        let range = selection
            .range
            .as_ref()
            .ok_or_else(|| ComError::from_hresult(E_ABORT))?
            .cast_object_ref::<FakeRange>()?;
        require(range.start.get() == range.end.get())?;
        self.0.cursor.set(range.end.get());
        Ok(())
    }
#[rustfmt::skip]
    fn GetStart(&self, _: u32) -> ComResult<ITfRange> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetEnd(&self, _: u32) -> ComResult<ITfRange> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetActiveView(&self) -> ComResult<ITfContextView> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn EnumViews(&self) -> ComResult<IEnumTfContextViews> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn GetStatus(&self) -> ComResult<TS_STATUS> {
        Ok(TS_STATUS {
            dwDynamicFlags: if self.0.read_only.get() {
                TF_SD_READONLY
            } else {
                0
            },
            dwStaticFlags: self.0.status_flags.get(),
        })
    }
#[rustfmt::skip]
    fn GetProperty(&self, _: *const GUID) -> ComResult<ITfProperty> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn GetAppProperty(&self, guid: *const GUID) -> ComResult<ITfReadOnlyProperty> {
        // SAFETY: called with an immutable GUID from require_text.
        require(
            !guid.is_null() && unsafe { *guid } == GUID_PROP_INPUTSCOPE && !self.0.hide_scope.get(),
        )?;
        Ok(self.to_interface())
    }
#[rustfmt::skip]
    fn TrackProperties(&self, _: *const *const GUID, _: u32, _: *const *const GUID, _: u32) -> ComResult<ITfReadOnlyProperty> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn EnumProperties(&self) -> ComResult<IEnumTfProperties> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetDocumentMgr(&self) -> ComResult<ITfDocumentMgr> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn CreateRangeBackup(&self, _: u32, _: Ref<ITfRange>) -> ComResult<ITfRangeBackup> { Err(ComError::from_hresult(E_NOTIMPL)) }
}
impl ITfContextComposition_Impl for FakeStore_Impl {
    fn StartComposition(
        &self,
        ecwrite: u32,
        pcompositionrange: Ref<ITfRange>,
        psink: Ref<ITfCompositionSink>,
    ) -> ComResult<ITfComposition> {
        require(ecwrite == COOKIE && !self.0.refuse_start.get() && self.0.sink.borrow().is_none())?;
        let r = pcompositionrange.ok()?.cast_object_ref::<FakeRange>()?;
        require(r.start.get() == r.end.get() && r.start.get() == 0)?;
        if self.0.change_on_start.get() {
            self.0.purpose.set(Metadata::Values(&[IS_NUMERIC_PASSWORD]));
        }
        self.0.sink.replace(psink.cloned());
        Ok(self.to_interface())
    }
#[rustfmt::skip]
    fn EnumCompositions(&self) -> ComResult<IEnumITfCompositionView> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn FindComposition(&self, _: u32, _: Ref<ITfRange>) -> ComResult<IEnumITfCompositionView> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn TakeOwnership(&self, _: u32, _: Ref<ITfCompositionView>, _: Ref<ITfCompositionSink>) -> ComResult<ITfComposition> { Err(ComError::from_hresult(E_NOTIMPL)) }
}
impl ITfComposition_Impl for FakeStore_Impl {
    fn GetRange(&self) -> ComResult<ITfRange> {
        Ok(range(
            self.to_interface(),
            self.0.clone(),
            0,
            self.0.text.borrow().len() as i32,
        ))
    }
#[rustfmt::skip]
    fn ShiftStart(&self, _: u32, _: Ref<ITfRange>) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn ShiftEnd(&self, _: u32, _: Ref<ITfRange>) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn EndComposition(&self, ecwrite: u32) -> ComResult<()> {
        require(ecwrite == COOKIE && self.0.writable.get())?;
        self.0.ends.set(self.0.ends.get() + 1);
        self.0.sink.borrow_mut().take();
        Ok(())
    }
}
impl ITfRange_Impl for FakeRange_Impl {
    #[rustfmt::skip]
    fn GetText(&self, _: u32, _: u32, _: PWSTR, _: u32, _: *mut u32) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn SetText(&self, ec: u32, dwflags: u32, pchtext: &PCWSTR, cch: i32) -> ComResult<()> {
        require(
            ec == COOKIE
                && dwflags == 0
                && self.data.writable.get()
                && self.data.sink.borrow().is_some()
                && self.start.get() == 0
                && self.end.get() == self.data.text.borrow().len() as i32
                && cch >= 0
                && cch as usize <= crate::MAX_UTF16_UNITS,
        )?;
        let mut text = self.data.text.borrow_mut();
        text.clear();
        if cch != 0 {
            require(!pchtext.is_null())?;
            // SAFETY: only bounded synthetic commands reach this mock implementation.
            text.extend_from_slice(unsafe {
                std::slice::from_raw_parts(pchtext.as_ptr(), cch as usize)
            });
        }
        self.data.writes.set(self.data.writes.get() + 1);
        Ok(())
    }
#[rustfmt::skip]
    fn GetFormattedText(&self, _: u32) -> ComResult<IDataObject> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetEmbedded(&self, _: u32, _: *const GUID, _: *const GUID) -> ComResult<IUnknown> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn InsertEmbedded(&self, _: u32, _: u32, _: Ref<IDataObject>) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn ShiftStart(
        &self,
        ec: u32,
        cchreq: i32,
        pcch: *mut i32,
        phalt: *const TF_HALTCOND,
    ) -> ComResult<()> {
        require(ec == COOKIE && !pcch.is_null() && cchreq >= 0 && phalt.is_null())?;
        self.start.set(self.start.get() + cchreq);
        // SAFETY: pcch points to the adapter's local shift counter.
        unsafe { pcch.write(cchreq) };
        Ok(())
    }
#[rustfmt::skip]
    fn ShiftEnd(&self, _: u32, _: i32, _: *mut i32, _: *const TF_HALTCOND) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn ShiftStartToRange(&self, _: u32, _: Ref<ITfRange>, _: TfAnchor) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn ShiftEndToRange(&self, _: u32, _: Ref<ITfRange>, _: TfAnchor) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn ShiftStartRegion(&self, _: u32, _: TfShiftDir) -> ComResult<BOOL> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn ShiftEndRegion(&self, _: u32, _: TfShiftDir) -> ComResult<BOOL> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn IsEmpty(&self, ec: u32) -> ComResult<BOOL> {
        require(ec == COOKIE)?;
        Ok((self.start.get() == self.end.get()).into())
    }
    fn Collapse(&self, ec: u32, apos: TfAnchor) -> ComResult<()> {
        require(ec == COOKIE && apos == TF_ANCHOR_END)?;
        self.start.set(self.end.get());
        Ok(())
    }
    fn IsEqualStart(&self, ec: u32, pwith: Ref<ITfRange>, apos: TfAnchor) -> ComResult<BOOL> {
        require(ec == COOKIE && apos == TF_ANCHOR_END)?;
        Ok((self.start.get() == pwith.ok()?.cast_object_ref::<FakeRange>()?.end.get()).into())
    }
    fn IsEqualEnd(&self, ec: u32, pwith: Ref<ITfRange>, apos: TfAnchor) -> ComResult<BOOL> {
        require(ec == COOKIE && apos == TF_ANCHOR_END)?;
        Ok((self.end.get() == pwith.ok()?.cast_object_ref::<FakeRange>()?.end.get()).into())
    }
#[rustfmt::skip]
    fn CompareStart(&self, _: u32, _: Ref<ITfRange>, _: TfAnchor) -> ComResult<i32> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn CompareEnd(&self, _: u32, _: Ref<ITfRange>, _: TfAnchor) -> ComResult<i32> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn AdjustForInsert(&self, _: u32, _: u32) -> ComResult<BOOL> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn GetGravity(&self, _: *mut TfGravity, _: *mut TfGravity) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
#[rustfmt::skip]
    fn SetGravity(&self, _: u32, _: TfGravity, _: TfGravity) -> ComResult<()> { Err(ComError::from_hresult(E_NOTIMPL)) }
    fn Clone(&self) -> ComResult<ITfRange> {
        Ok(range(
            self.context.clone(),
            self.data.clone(),
            self.start.get(),
            self.end.get(),
        ))
    }
    fn GetContext(&self) -> ComResult<ITfContext> {
        Ok(self.context.clone())
    }
}

impl Adapter {
    fn try_edit(&mut self, edit: Edit<'_>) -> Result<Effect, Error> {
        let ticket = self.begin_input()?;
        self.apply(ticket, edit)
    }
}

fn fixture() -> (Adapter, FocusLease, Rc<Data>) {
    let data = Rc::new(Data::default());
    data.purpose.set(Metadata::Values(&[IS_TEXT]));
    let ctx: ITfContext = FakeStore(data.clone()).into();
    let thread = ctx.cast::<ITfThreadMgr>().unwrap();
    let lease = FocusLease::request(Field::PlainText).unwrap();
    let editor = Adapter::bind(thread, ctx, CLIENT, lease.token()).unwrap();
    (editor, lease, data)
}

#[test]
fn typed_update_confirm_cancel() {
    let (mut adapter, _lease, data) = fixture();
    assert_eq!(adapter.try_edit(Edit::Update("pin")), Ok(Effect::Composing));
    assert_eq!(
        adapter.try_edit(Edit::Update("拼🙂")),
        Ok(Effect::Composing)
    );
    assert_eq!(data.cursor.get(), 3);
    assert_eq!(adapter.try_edit(Edit::Cancel), Ok(Effect::Cancelled));
    assert!(data.text.borrow().is_empty());
    assert_eq!(data.cursor.get(), 0);
    assert_eq!(
        adapter.try_edit(Edit::Commit("中文,();")),
        Ok(Effect::Committed)
    );
    assert_eq!(String::from_utf16(&data.text.borrow()).unwrap(), "中文,();");
    assert_eq!(data.session_flags.get(), (TF_ES_SYNC | TF_ES_READWRITE).0);
    assert_eq!(data.requests.get(), 4);
    assert_eq!(data.writes.get(), 4);
    assert_eq!(data.ends.get(), 2);
    assert!(data.sink.borrow().is_none());
    drop(adapter);
    assert_eq!(Rc::strong_count(&data), 1);
}

#[test]
fn invalid_document_at_lock_is_rejected() {
    let (mut adapter, _lease, data) = fixture();
    data.switch_on_lock.set(true);
    assert_eq!(adapter.try_edit(Edit::Commit("x")), Err(Error::StaleFocus));
    assert_eq!(data.requests.get(), 1);
    assert_eq!(data.writes.get(), 0);
    data.other_document.set(false);
    assert_eq!(adapter.try_edit(Edit::Commit("x")), Err(Error::Interrupted));
}

#[test]
fn secure_readonly_or_disjoint_do_not_request_a_session() {
    for mode in 0..4 {
        let (mut adapter, _lease, data) = fixture();
        match mode {
            0 => data.secure.set(true),
            1 => data.read_only.set(true),
            2 => data.status_flags.set(TF_SS_DISJOINTSEL),
            _ => data.status_flags.set(TF_SS_TRANSITORY),
        }
        assert_eq!(adapter.try_edit(Edit::Update("x")), Err(Error::Denied));
        assert_eq!(data.requests.get(), 0);
        assert_eq!(data.writes.get(), 0);
    }
    assert!(!flags_allowed(0));
    assert!(!flags_allowed(
        TF_TMF_ACTIVATED | TF_TMF_UIELEMENTENABLEDONLY
    ));
    assert!(!status_allowed(TS_STATUS {
        dwDynamicFlags: TF_SD_LOADING,
        dwStaticFlags: 0
    }));
}

#[test]
fn refuse_selection_or_declined_composition() {
    for selected in [false, true] {
        let (mut adapter, _lease, data) = fixture();
        data.refuse_start.set(!selected);
        data.selected.set(selected);
        let result = adapter.try_edit(Edit::Update("x"));
        if selected {
            assert_eq!(result, Err(Error::SelectionChanged));
        } else {
            assert!(matches!(result, Err(Error::Host(_))));
        }
        assert_eq!(data.writes.get(), 0);
    }
}

#[test]
fn moved_caret_or_resized_range_preserved() {
    for resize in [false, true] {
        let (mut adapter, _lease, data) = fixture();
        adapter.try_edit(Edit::Update("abc")).unwrap();
        if resize {
            data.text.borrow_mut().push(0x41);
            data.cursor.set(4);
        } else {
            data.cursor.set(1);
        }
        assert_eq!(adapter.try_edit(Edit::Cancel), Err(Error::SelectionChanged));
        assert_eq!(data.writes.get(), 1);
    }
}

#[test]
fn owner_termination_disarms_future_edits() {
    let (mut adapter, _lease, data) = fixture();
    adapter.try_edit(Edit::Update("abc")).unwrap();
    let active = adapter.binding.context.cast::<ITfComposition>().unwrap();
    let sink = data.sink.borrow_mut().take().unwrap();
    // SAFETY: both objects belong to this synthetic test on the same thread.
    unsafe { sink.OnCompositionTerminated(COOKIE, &active) }.unwrap();
    assert_eq!(adapter.try_edit(Edit::Commit("a")), Err(Error::Interrupted));
    assert_eq!(data.writes.get(), 1);
}

#[test]
fn partial_mutation_disables_retry() {
    let (mut adapter, _lease, data) = fixture();
    data.refuse_selection.set(true);
    assert_eq!(adapter.try_edit(Edit::Commit("a")), Err(Error::Uncertain));
    data.refuse_selection.set(false);
    assert_eq!(adapter.try_edit(Edit::Commit("a")), Err(Error::Interrupted));
    assert_eq!(data.writes.get(), 1);
}

#[test]
fn callback_cannot_run_twice_or_after_return() {
    let mut retained = None;
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    let answer = dispatch(
        |cb| {
            retained = Some(cb.clone());
            Ok(S_OK)
        },
        move |_| {
            observed.set(observed.get() + 1);
            Ok(Effect::Committed)
        },
    );
    assert_eq!(answer, Err(Error::Refused));
    // SAFETY: retained in-process callback owns its slot. No host is involved.
    assert!(unsafe { retained.unwrap().DoEditSession(COOKIE) }.is_err());
    assert_eq!(calls.get(), 0);
    let observed = calls.clone();
    let answer = dispatch(
        |cb| {
            // SAFETY: both calls use this test's local callback synchronously.
            unsafe {
                cb.DoEditSession(COOKIE)?;
                assert!(cb.DoEditSession(COOKIE).is_err());
            }
            Ok(S_OK)
        },
        move |_| {
            observed.set(observed.get() + 1);
            Ok(Effect::Committed)
        },
    );
    assert_eq!(answer, Ok(Effect::Committed));
    assert_eq!(calls.get(), 1);
}

#[test]
fn outer_and_inner_status_must_agree() {
    let err = dispatch(|_| Ok(E_ABORT), |_| Ok(Effect::Committed));
    assert_eq!(err, Err(Error::Host(E_ABORT.0)));
    let err = dispatch(
        |cb| {
            // SAFETY: local callback only. Inject a failing status after success.
            unsafe { cb.DoEditSession(COOKIE) }?;
            Ok(E_ABORT)
        },
        |_| Ok(Effect::Committed),
    );
    assert_eq!(err, Err(Error::Uncertain));
}

#[test]
fn bounded_update_sample() {
    let (mut adapter, _lease, data) = fixture();
    let mut nanos = Vec::with_capacity(10_000);
    for n in 0..10_000 {
        let text = if n % 2 == 0 { "pin" } else { "拼音,pin()" };
        let start = std::time::Instant::now();
        assert_eq!(adapter.try_edit(Edit::Update(text)), Ok(Effect::Composing));
        nanos.push(start.elapsed().as_nanos());
    }
    assert_eq!(adapter.try_edit(Edit::Cancel), Ok(Effect::Cancelled));
    assert_eq!(data.writes.get(), 10_001);
    drop(adapter);
    assert_eq!(Rc::strong_count(&data), 1);
    nanos.sort_unstable();
    eprintln!(
        "模拟宿主 / Mock TSF · n=10000 · p50={} ns · p95={} ns · max={} ns",
        nanos[4999], nanos[9499], nanos[9999]
    );
}

impl ITfSource_Impl for FakeStore_Impl {
    fn AdviseSink(&self, iid: *const GUID, object: Ref<IUnknown>) -> ComResult<u32> {
        require(!iid.is_null())?;
        // SAFETY: the binder supplies a static interface ID.
        let iid = unsafe { *iid };
        if iid == ITfThreadFocusSink::IID {
            require(self.0.thread_sink.borrow().is_none())?;
            self.0.thread_sink.replace(Some(object.ok()?.cast()?));
            Ok(1)
        } else {
            require(
                iid == ITfThreadMgrEventSink::IID
                    && !self.0.fail_documents.get()
                    && self.0.doc_sink.borrow().is_none(),
            )?;
            self.0.doc_sink.replace(Some(object.ok()?.cast()?));
            Ok(2)
        }
    }
    fn UnadviseSink(&self, cookie: u32) -> ComResult<()> {
        require(match cookie {
            1 => self.0.thread_sink.borrow_mut().take().is_some(),
            2 => self.0.doc_sink.borrow_mut().take().is_some(),
            _ => false,
        })
    }
}

impl ITfReadOnlyProperty_Impl for FakeStore_Impl {
    fn GetType(&self) -> ComResult<GUID> {
        Ok(GUID_PROP_INPUTSCOPE)
    }

    fn EnumRanges(&self, _: u32, _: OutRef<IEnumTfRanges>, _: Ref<ITfRange>) -> ComResult<()> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }

    fn GetValue(&self, ec: u32, range: Ref<ITfRange>) -> ComResult<VARIANT> {
        let range = range.ok()?.cast_object_ref::<FakeRange>()?;
        require(ec == COOKIE && Rc::ptr_eq(&self.0, &range.data))?;
        Ok(attribute(self.0.purpose.get()))
    }

    fn GetContext(&self) -> ComResult<ITfContext> {
        Ok(self.to_interface())
    }
}

#[test]
fn sensitive_missing_ambiguous_or_malformed_fields_are_rejected_before_input() {
    for value in [
        Metadata::Missing,
        Metadata::WrongType,
        Metadata::Failed,
        Metadata::Null,
        Metadata::Values(&[]),
        Metadata::Values(&[IS_DEFAULT]),
        Metadata::Values(&[IS_PRIVATE]),
        Metadata::Values(&[IS_PASSWORD]),
        Metadata::Values(&[IS_NUMERIC_PASSWORD]),
        Metadata::Values(&[IS_NUMERIC_PIN]),
        Metadata::Values(&[IS_ALPHANUMERIC_PIN]),
        Metadata::Values(&[IS_ALPHANUMERIC_PIN_SET]),
        Metadata::Values(&[IS_TEXT, IS_PRIVATE]),
        Metadata::Values(&[IS_TEXT, IS_TEXT]),
        Metadata::Values(&[InputScope(9999)]),
    ] {
        let (mut adapter, lease, data) = fixture();
        data.purpose.set(value);
        assert!(matches!(adapter.begin_input(), Err(Error::Denied)));
        assert!(!lease.token().is_current());
        assert_eq!(data.checks.get(), 1);
        assert_eq!(data.requests.get(), 0);
        assert_eq!(data.writes.get(), 0);
        assert!(data.sink.borrow().is_none());
        drop(adapter);
        assert_eq!(Rc::strong_count(&data), 1);
    }
    let (mut adapter, _lease, data) = fixture();
    data.hide_scope.set(true);
    assert!(matches!(adapter.begin_input(), Err(Error::Denied)));
    assert_eq!(data.requests.get(), 0);
}

#[test]
fn field_changed_between_checks_never_receives_input() {
    for stage in 0..3 {
        let (mut adapter, lease, data) = fixture();
        let pending = adapter.begin_input().unwrap();
        match stage {
            0 => data.change_on_write.set(true),
            1 => data.change_on_start.set(true),
            _ => data.focus_on_write.set(true),
        }
        assert!(matches!(
            adapter.apply(pending, Edit::Commit("错")),
            Err(Error::Denied | Error::StaleFocus)
        ));
        assert_eq!(data.writes.get(), 0);
        assert!(!lease.token().is_current());
        drop(adapter);
        assert_eq!(Rc::strong_count(&data), 1);
    }
}

#[test]
fn stale_results_cannot_consume_a_newer_or_different_fields_permit() {
    let (mut a, _first, field_a) = fixture();
    let (mut b, _second, field_b) = fixture();
    let superseded = a.begin_input().unwrap();
    let from_a = a.begin_input().unwrap();
    let from_b = b.begin_input().unwrap();
    assert_eq!(
        a.apply(superseded, Edit::Commit("过期")),
        Err(Error::StaleFocus)
    );
    assert_eq!(b.apply(from_a, Edit::Commit("甲")), Err(Error::StaleFocus));
    assert_eq!(field_a.requests.get(), 0);
    assert_eq!(field_b.requests.get(), 0);
    assert_eq!(b.apply(from_b, Edit::Commit("乙")), Ok(Effect::Committed));
    assert_eq!(String::from_utf16(&field_b.text.borrow()).unwrap(), "乙");
    assert_eq!(field_b.writes.get(), 1);
}

#[test]
fn transient_focus_loss_and_late_callbacks_are_isolated() {
    let (mut adapter, lease, data) = fixture();
    adapter.try_edit(Edit::Update("pin")).unwrap();
    let stale = adapter.begin_input().unwrap();
    let old_sink = data.thread_sink.borrow().clone().unwrap();
    // SAFETY: these notifications target our in-memory object only.
    unsafe {
        old_sink.OnKillThreadFocus().unwrap();
        old_sink.OnSetThreadFocus().unwrap();
    }
    assert!(!lease.token().is_current());
    assert_eq!(adapter.apply(stale, Edit::Cancel), Err(Error::StaleFocus));
    assert_eq!(data.writes.get(), 1);
    assert_eq!(data.ends.get(), 0);
    assert_eq!(String::from_utf16(&data.text.borrow()).unwrap(), "pin");
    drop(adapter);
    assert!(data.thread_sink.borrow().is_none());
    assert!(data.doc_sink.borrow().is_none());
    assert_eq!(Rc::strong_count(&data), 1);
    let (mut next, renewed, _) = fixture();
    // SAFETY: a retained old observer can never revoke the new grant.
    unsafe { old_sink.OnKillThreadFocus().unwrap() };
    assert!(renewed.token().is_current());
    next.try_edit(Edit::Commit("新")).unwrap();
}

#[test]
fn failed_subscription_and_failed_focus_checks_rollback() {
    for fail_second in [true, false] {
        let data = Rc::new(Data::default());
        data.fail_documents.set(fail_second);
        data.other_document.set(!fail_second);
        let ctx: ITfContext = FakeStore(data.clone()).into();
        let thread = ctx.cast::<ITfThreadMgr>().unwrap();
        let lease = FocusLease::request(Field::PlainText).unwrap();
        assert!(Adapter::bind(thread, ctx, CLIENT, lease.token()).is_err());
        assert!(!lease.token().is_current());
        assert!(data.thread_sink.borrow().is_none());
        assert!(data.doc_sink.borrow().is_none());
        assert_eq!(Rc::strong_count(&data), 1);
        assert_eq!(Rc::weak_count(&lease.0), 0);
    }
}

#[test]
fn delayed_first_candidate_cannot_follow_a_moved_caret() {
    let (mut editor, _lease, data) = fixture();
    let pending = editor.begin_input().unwrap();
    data.cursor.set(1);
    assert_eq!(
        editor.apply(pending, Edit::Commit("旧")),
        Err(Error::SelectionChanged)
    );
    assert!(data.sink.borrow().is_none());
    assert_eq!(data.writes.get(), 0);
}

#[test]
fn an_outstanding_permit_cannot_keep_the_document_alive() {
    let (mut editor, lease, data) = fixture();
    let pending = editor.begin_input().unwrap();
    drop(editor);
    assert_eq!(Rc::strong_count(&data), 1);
    assert_eq!(Rc::weak_count(&lease.0), 0);
    assert!(!lease.token().is_current());
    assert!(pending.0.upgrade().is_none());
}

#[test]
fn document_callback_alone_revokes_a_reply_after_focus_returns() {
    let (mut editor, lease, data) = fixture();
    let ticket = editor.begin_input().unwrap();
    let sink = data.doc_sink.borrow().clone().unwrap();
    let original = editor.binding.context.cast::<ITfDocumentMgr>().unwrap();
    let other: ITfDocumentMgr = FakeStore(Rc::new(Data::default())).into();
    // SAFETY: only the two synthetic document interfaces are referenced.
    unsafe {
        sink.OnSetFocus(&other, &original).unwrap();
        sink.OnSetFocus(&original, &other).unwrap();
    }
    assert!(!lease.token().is_current());
    assert_eq!(
        editor.apply(ticket, Edit::Commit("旧")),
        Err(Error::StaleFocus)
    );
    assert_eq!(data.requests.get(), 0);
    assert_eq!(data.writes.get(), 0);
}
