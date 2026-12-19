//! Exercise Windows TSF itself on a dedicated, windowless COM apartment.
//! 只在无窗口独立线程上创建内存文档，不关联任何系统窗口或真实输入框。
use super::metadata::{attribute, Metadata};
use super::*;
use crate::{Field, FocusLease};
use windows::Win32::{
    Foundation::{E_NOTIMPL, HWND, POINT, RECT},
    System::{Com::*, Variant::VARIANT},
};
use windows_core::{BOOL, GUID};

struct Sta;

impl Drop for Sta {
    fn drop(&mut self) {
        // SAFETY: exactly one successful CoInitializeEx on this thread.
        unsafe { CoUninitialize() }
    }
}

struct Thread(ITfThreadMgrEx);

impl Drop for Thread {
    fn drop(&mut self) {
        // SAFETY: exactly one successful ActivateEx, before COM shutdown.
        let _ = unsafe { self.0.Deactivate() };
    }
}

struct Document(ITfDocumentMgr);

impl Drop for Document {
    fn drop(&mut self) {
        // SAFETY: only the test's own in-memory contexts can be on this stack.
        let _ = unsafe { self.0.Pop(TF_POPF_ALL) };
    }
}

#[implement(ITfContextOwner, Agile = false)]
struct Owner(Metadata, Rc<Cell<u32>>);

impl ITfContextOwner_Impl for Owner_Impl {
    fn GetACPFromPoint(&self, _: *const POINT, _: u32) -> ComResult<i32> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }

    fn GetTextExt(&self, _: i32, _: i32, _: *mut RECT, _: *mut BOOL) -> ComResult<()> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }

    fn GetScreenExt(&self) -> ComResult<RECT> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }

    fn GetStatus(&self) -> ComResult<TS_STATUS> {
        Ok(TS_STATUS::default())
    }

    fn GetWnd(&self) -> ComResult<HWND> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }

    fn GetAttribute(&self, id: *const GUID) -> ComResult<VARIANT> {
        // SAFETY: TSF passes the attribute GUID to this STA synchronously.
        if !id.is_null() && unsafe { *id } == GUID_PROP_INPUTSCOPE {
            self.1.set(self.1.get() + 1);
            Ok(attribute(self.0))
        } else {
            Ok(VARIANT::default())
        }
    }
}

fn create(doc: &ITfDocumentMgr, id: u32) -> (ITfContext, u32) {
    let mut out = None;
    let mut cookie = 0;
    // SAFETY: TSF creates its own empty store. The app owns the edit cookie.
    unsafe { doc.CreateContext(id, 0, None, &mut out, &mut cookie) }.unwrap();
    (out.unwrap(), cookie)
}

fn document(thread: &ITfThreadMgr, id: u32) -> (Document, ITfContext) {
    // SAFETY: this thread owns the document and its unused empty store.
    unsafe {
        let doc = Document(thread.CreateDocumentMgr().unwrap());
        let (context, _) = create(&doc.0, id);
        doc.0.Push(&context).unwrap();
        (doc, context)
    }
}

fn real_documents() {
    // SAFETY: no window, message hook, keyboard services or global registration.
    // NOACTIVATETIP and NOACTIVATEKEYBOARDLAYOUT are inseparable here.
    let mut id = 0;
    let flags = TF_TMAE_NOACTIVATETIP | TF_TMAE_NOACTIVATEKEYBOARDLAYOUT;
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
        .ok()
        .unwrap();
    let _sta = Sta;
    let service: ITfThreadMgrEx =
        unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }.unwrap();
    unsafe { service.ActivateEx(&mut id, flags) }.unwrap();
    let service = Thread(service);
    let manager = &service.0;
    assert_ne!(id, 0);
    assert!(!unsafe { manager.IsThreadFocus() }.unwrap().as_bool());
    let active = unsafe { manager.GetActiveFlags() }.unwrap();
    eprintln!("隔离线程标志 / Isolated thread flags {active:#x}");
    assert_ne!(active & TF_TMF_NOACTIVATETIP, 0);

    let (one, context) = document(manager, id);
    let (two, _) = document(manager, id);
    // SAFETY: ITfThreadMgr::SetFocus only selects one of this thread's TSF
    // documents. No HWND is ever supplied or assigned OS keyboard focus.
    unsafe { manager.SetFocus(&one.0) }.unwrap();
    let lease = FocusLease::request(Field::PlainText).unwrap();
    let watch = focus::Watch::attach(manager, lease.token()).unwrap();
    // Probe document identity only. This does not override the adapter's
    // separate refusal to bind a windowless NOACTIVATETIP thread.
    let binding = Binding {
        thread: manager.cast().unwrap(),
        context: context.clone(),
        client_id: id,
        focus: lease.token(),
    };
    binding.verify_document().unwrap();
    unsafe { manager.SetFocus(&two.0) }.unwrap();
    assert_eq!(unsafe { manager.GetFocus() }.unwrap(), two.0);
    let notified = !lease.token().is_current();
    assert_eq!(binding.verify_document(), Err(Error::StaleFocus));
    unsafe { manager.SetFocus(&one.0) }.unwrap();
    assert_eq!(unsafe { manager.GetFocus() }.unwrap(), one.0);
    assert_eq!(binding.verify_document(), Err(Error::StaleFocus));
    assert!(!lease.token().is_current());
    eprintln!("切换通知 / OnSetFocus observed = {notified}");
    drop(binding);
    drop(watch);
    assert_eq!(Rc::weak_count(&lease.0), 0);
    eprintln!("系统内存文档 / Windows TSF · A → B → A");

    let (overlay, _) = create(&one.0, id);
    let add = FocusLease::request(Field::PlainText).unwrap();
    let watch = focus::Watch::attach(manager, add.token()).unwrap();
    unsafe { one.0.Push(&overlay) }.unwrap();
    assert!(!add.token().is_current());
    drop(watch);
    let remove = FocusLease::request(Field::PlainText).unwrap();
    let watch = focus::Watch::attach(manager, remove.token()).unwrap();
    unsafe { one.0.Pop(0) }.unwrap();
    assert!(!remove.token().is_current());
    drop(watch);
    assert_eq!(Rc::weak_count(&remove.0), 0);
    let restored = unsafe { one.0.GetTop() }.unwrap();
    assert_eq!(
        context.cast::<IUnknown>().unwrap(),
        restored.cast::<IUnknown>().unwrap()
    );
    eprintln!("上下文栈 / Windows TSF · Push + Pop");

    let disabled = FocusLease::request(Field::PlainText).unwrap();
    assert!(matches!(
        Adapter::bind(manager.cast().unwrap(), context, id, disabled.token()),
        Err(Error::Denied)
    ));
    assert_eq!(Rc::weak_count(&disabled.0), 0);
    assert!(!unsafe { manager.IsThreadFocus() }.unwrap().as_bool());
    for _ in 0..128 {
        let lease = FocusLease::request(Field::PlainText).unwrap();
        let watch = focus::Watch::attach(manager, lease.token()).unwrap();
        drop(watch);
        assert_eq!(Rc::weak_count(&lease.0), 0);
        assert!(!lease.token().is_current());
    }
    eprintln!("订阅与释放 / Attach + detach × 128");

    for purpose in [
        Metadata::Values(&[IS_TEXT]),
        Metadata::Values(&[IS_DEFAULT]),
        Metadata::Values(&[IS_PRIVATE]),
        Metadata::Values(&[IS_TEXT, IS_PRIVATE]),
        Metadata::Values(&[IS_NUMERIC_PASSWORD]),
        Metadata::Missing,
    ] {
        let calls = Rc::new(Cell::new(0));
        let doc = Document(unsafe { manager.CreateDocumentMgr() }.unwrap());
        let (context, _) = create(&doc.0, id);
        let owner: IUnknown = Owner(purpose, calls.clone()).into();
        let connection =
            focus::Connection::advise::<ITfContextOwner>(context.cast().unwrap(), &owner).unwrap();
        unsafe { doc.0.Push(&context) }.unwrap();
        let anchor = Rc::new(Anchor::new(None));
        let out = anchor.clone();
        let locked = context.clone();
        let actual = dispatch(
            |session| unsafe { context.RequestEditSession(id, session, TF_ES_SYNC | TF_ES_READ) },
            move |cookie| {
                let range = unsafe { locked.GetStart(cookie) }.map_err(host_error)?;
                scope::require_text(&locked, cookie, &range)?;
                out.set(Some(range));
                Ok(Effect::Idle)
            },
        )
        .map(|_| ());

        eprintln!("输入范围 / Input scope · {actual:?}, n={}", calls.get());
        assert!(calls.get() > 0);
        assert_eq!(
            actual,
            match purpose {
                Metadata::Values([IS_TEXT]) => Ok(()),
                _ => Err(Error::Denied),
            }
        );
        if actual.is_ok() {
            let locked = context.clone();
            let expected = anchor.take().unwrap();
            // SAFETY: only compare positions across two synchronous read
            // sessions in the same context. The original cookie is discarded.
            let compare = dispatch(
                |session| unsafe {
                    context.RequestEditSession(id, session, TF_ES_SYNC | TF_ES_READ)
                },
                move |cookie| {
                    let current = unsafe { locked.GetStart(cookie) }.map_err(host_error)?;
                    if !unsafe { current.IsEqualStart(cookie, &expected, TF_ANCHOR_END) }
                        .map_err(host_error)?
                        .as_bool()
                    {
                        return Err(Error::SelectionChanged);
                    }
                    Ok(Effect::Idle)
                },
            );
            assert_eq!(compare, Ok(Effect::Idle));
            let mut samples = Vec::with_capacity(1000);
            for _ in 0..1000 {
                let start = std::time::Instant::now();
                let locked = context.clone();
                // SAFETY: only inspect metadata at the synthetic document start.
                let result = dispatch(
                    |session| unsafe {
                        context.RequestEditSession(id, session, TF_ES_SYNC | TF_ES_READ)
                    },
                    move |cookie| {
                        let range = unsafe { locked.GetStart(cookie) }.map_err(host_error)?;
                        scope::require_text(&locked, cookie, &range)?;
                        Ok(Effect::Idle)
                    },
                );
                samples.push(start.elapsed().as_nanos());
                assert_eq!(result, Ok(Effect::Idle));
            }
            samples.sort_unstable();
            eprintln!(
                "系统范围读取 / Native scope checks · n=1000 · p50={} ns · p95={} ns · max={} ns",
                samples[499], samples[949], samples[999]
            );
        }
        drop(connection);
        drop(owner);

        drop(context);
        drop(doc);
        assert_eq!(Rc::strong_count(&calls), 1);
    }
}

#[test]
#[ignore = "Windows desktop TSF, private STA only / 仅限 Windows 桌面隔离线程"]
fn windows_in_memory_documents() {
    std::thread::spawn(real_documents).join().unwrap();
}
