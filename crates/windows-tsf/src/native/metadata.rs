//! Synthetic input-purpose providers shared by the mock and the TSF lab.
//! 模拟宿主与系统内存文档共用，不访问真实控件。
use super::*;
use windows::Win32::{
    Foundation::{E_NOTIMPL, E_OUTOFMEMORY},
    System::{Com::CoTaskMemAlloc, Variant::VARIANT},
};
use windows_core::BSTR;

#[derive(Clone, Copy, Default)]
pub(super) enum Metadata {
    #[default]
    Missing,
    WrongType,
    Failed,
    Null,
    Values(&'static [InputScope]),
}

pub(super) fn attribute(data: Metadata) -> VARIANT {
    match data {
        Metadata::Missing => VARIANT::default(),
        Metadata::WrongType => VARIANT::from(57u32),
        value => {
            let object: IUnknown = Scope(value).into();
            VARIANT::from(object)
        }
    }
}

#[implement(ITfInputScope, Agile = false)]
struct Scope(Metadata);

impl ITfInputScope_Impl for Scope_Impl {
    fn GetInputScopes(&self, out: *mut *mut InputScope, count: *mut u32) -> ComResult<()> {
        if out.is_null() || count.is_null() {
            return Err(ComError::from_hresult(E_ABORT));
        }
        // SAFETY: caller supplies valid output slots. On success the caller
        // owns exactly one COM task allocation, including for an empty array.
        unsafe {
            out.write(std::ptr::null_mut());
            count.write(0);
            if matches!(self.0, Metadata::Null) {
                count.write(1);
                return Ok(());
            }
            let Metadata::Values(values) = self.0 else {
                return Err(ComError::from_hresult(E_ABORT));
            };
            let bytes = std::mem::size_of_val(values).max(std::mem::size_of::<InputScope>());
            let list = CoTaskMemAlloc(bytes).cast::<InputScope>();
            if list.is_null() {
                return Err(ComError::from_hresult(E_OUTOFMEMORY));
            }
            list.copy_from_nonoverlapping(values.as_ptr(), values.len());
            out.write(list);
            count.write(values.len() as u32);
        }
        Ok(())
    }
    fn GetPhrase(&self, _: *mut *mut BSTR, _: *mut u32) -> ComResult<()> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }
    fn GetRegularExpression(&self) -> ComResult<BSTR> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }
    fn GetSRGS(&self) -> ComResult<BSTR> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }
    fn GetXML(&self) -> ComResult<BSTR> {
        Err(ComError::from_hresult(E_NOTIMPL))
    }
}
