//! Short-lived, fail-closed subscriptions to the host's own thread manager.
//! 仅订阅宿主线程管理器，对失焦和文档栈变化直接撤销授权。
use super::*;

pub(super) struct Connection {
    source: ITfSource,
    cookie: u32,
}

impl Connection {
    pub(super) fn advise<T: Interface>(source: ITfSource, sink: &IUnknown) -> Result<Self, Error> {
        // SAFETY: the source and observer share this STA. The source takes
        // its own reference and the cookie is retained for exactly one removal.
        let cookie = unsafe { source.AdviseSink(&T::IID, sink) }.map_err(host_error)?;
        if cookie == TF_INVALID_COOKIE {
            return Err(Error::Denied);
        }
        Ok(Self { source, cookie })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: the cookie is paired with the exact source that supplied it.
        // A host refusing detachment can retain only an inert weak observer.
        let _ = unsafe { self.source.UnadviseSink(self.cookie) };
    }
}

pub(super) struct Watch {
    token: FocusToken,
    _thread: Connection,
    _documents: Connection,
}

impl Watch {
    pub(super) fn attach(manager: &ITfThreadMgr, token: FocusToken) -> Result<Self, Error> {
        token.claim()?;
        let result = Self::subscribe(manager, &token);
        if result.is_err() {
            token.revoke();
        }
        result
    }

    fn subscribe(manager: &ITfThreadMgr, token: &FocusToken) -> Result<Self, Error> {
        let source = manager.cast::<ITfSource>().map_err(host_error)?;
        let listener: IUnknown = Observer(token.clone()).into();
        let thread = Connection::advise::<ITfThreadFocusSink>(source.clone(), &listener)?;
        let documents = Connection::advise::<ITfThreadMgrEventSink>(source, &listener)?;
        if !token.is_current() {
            return Err(Error::StaleFocus);
        }
        Ok(Self {
            token: token.clone(),
            _thread: thread,
            _documents: documents,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Revoke before UnadviseSink can re-enter. 先撤销，避免解绑时重入。
        self.token.revoke();
    }
}

// Never retain the manager or inspect a focus target in callbacks. Even a
// round trip back to the same document must not revive a candidate.
// 回调不保留管理器，也不检查新目标。焦点切回原文档仍须重新授权。
#[implement(ITfThreadMgrEventSink, ITfThreadFocusSink, Agile = false)]
struct Observer(FocusToken);

impl ITfThreadFocusSink_Impl for Observer_Impl {
    fn OnKillThreadFocus(&self) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }

    fn OnSetThreadFocus(&self) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for Observer_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> ComResult<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }

    fn OnSetFocus(&self, _: Ref<ITfDocumentMgr>, _: Ref<ITfDocumentMgr>) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }

    fn OnPushContext(&self, _: Ref<ITfContext>) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }

    fn OnPopContext(&self, _: Ref<ITfContext>) -> ComResult<()> {
        self.0.revoke();
        Ok(())
    }
}
