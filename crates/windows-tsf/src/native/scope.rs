//! Read only the input-purpose metadata under a host-supplied TSF lock.
//! 仅在宿主提供的 TSF 锁内读取输入用途，绝不读取字段正文。
use super::*;
use windows::Win32::System::Com::CoTaskMemFree;

// An explicit positive host decision is still required. Windows input
// scopes are hints, and IS_DEFAULT cannot identify a plain-text control.
// 输入范围只是提示。宿主必须先明确放行。默认范围不足以确认普通文本。
pub(super) fn require_text(
    context: &ITfContext,
    cookie: u32,
    range: &ITfRange,
) -> Result<(), Error> {
    // SAFETY: caller verified the range's context and supplies a live edit
    // cookie. The returned VARIANT owns its contents and clears on drop.
    let value = unsafe {
        let prop = context
            .GetAppProperty(&GUID_PROP_INPUTSCOPE)
            .map_err(|_| Error::Denied)?;
        prop.GetValue(cookie, range).map_err(|_| Error::Denied)?
    };
    let scope = IUnknown::try_from(&value)
        .and_then(|object| object.cast::<ITfInputScope>())
        .map_err(|_| Error::Denied)?;
    require_plain_scope(&scope)
}

fn require_plain_scope(scope: &ITfInputScope) -> Result<(), Error> {
    let mut list = std::ptr::null_mut();
    let mut count = 0;
    // SAFETY: both outputs are initialized. A successful GetInputScopes
    // supplies count entries in a CoTaskMem buffer owned by this caller.
    unsafe { scope.GetInputScopes(&mut list, &mut count) }.map_err(|_| Error::Denied)?;
    if list.is_null() {
        return Err(Error::Denied);
    }
    // SAFETY: only a single concrete entry is read. Mixed scopes, an empty
    // array or an excessive count are denied without dereferencing the data.
    // Free every non-null successful result before returning.
    let allowed = unsafe {
        let plain = count == 1 && *list == IS_TEXT;
        CoTaskMemFree(Some(list.cast()));
        plain
    };
    allowed.then_some(()).ok_or(Error::Denied)
}
