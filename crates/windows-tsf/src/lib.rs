//! Explicit text edits for an existing TSF host. No activation or input capture.
//! 已有 TSF 宿主按需发起的文本编辑。不激活服务，不捕获输入。
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

#[cfg(any(windows, test))]
mod edit;
#[cfg(windows)]
mod native;
#[cfg(windows)]
pub use native::{Adapter, InputPermit};
#[cfg(test)]
mod tests;

/// The host must classify fields before passing any data to the engine.
/// 宿主在向引擎传递任何数据之前判断字段用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Field {
    #[default]
    Unknown,
    PlainText,
    Protected,
    ReadOnly,
    AssistiveExclusive,
}

/// One grant per explicit host request. Drop on blur, field changes, external
/// edits or caret movement. Never reuse a grant after focus returns.
/// 每次明确请求只授权一次，失焦、字段变化、外部编辑或移动插入点时丢弃。
#[must_use]
pub struct FocusLease(Rc<Grant>);

#[derive(Debug)]
struct Grant {
    current: Cell<bool>,
    #[cfg(any(windows, test))]
    claimed: Cell<bool>,
}

/// The adapter cannot keep a focus grant alive. 适配器无法自行续期。
#[derive(Clone, Debug)]
pub struct FocusToken(Weak<Grant>);

impl FocusLease {
    pub fn request(field: Field) -> Result<Self, Error> {
        match field {
            Field::PlainText => Ok(Self(Rc::new(Grant {
                current: Cell::new(true),
                #[cfg(any(windows, test))]
                claimed: Cell::new(false),
            }))),
            _ => Err(Error::Denied),
        }
    }

    pub fn token(&self) -> FocusToken {
        FocusToken(Rc::downgrade(&self.0))
    }
}

impl FocusToken {
    pub fn is_current(&self) -> bool {
        self.0.upgrade().is_some_and(|grant| grant.current.get())
    }

    #[cfg(any(windows, test))]
    fn claim(&self) -> Result<(), Error> {
        let grant = self.0.upgrade().ok_or(Error::StaleFocus)?;
        if !grant.current.get() || grant.claimed.replace(true) {
            return Err(Error::StaleFocus);
        }
        Ok(())
    }

    #[cfg(any(windows, test))]
    fn revoke(&self) {
        if let Some(grant) = self.0.upgrade() {
            grant.current.set(false);
        }
    }
}

/// The text comes from the engine. Deliberately no Debug for payloads.
/// 只接收引擎提供的结果。避免将文本写入调试输出。
pub enum Edit<'a> {
    Update(&'a str),
    Commit(&'a str),
    Cancel,
}

pub const MAX_UTF16_UNITS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Composing,
    Committed,
    Cancelled,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Denied,
    StaleFocus,
    SelectionChanged,
    InvalidText,
    Interrupted,
    Refused,
    Uncertain,
    Host(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    ZhCn,
    En,
}

impl Error {
    /// Keep the original HRESULT in Host(i32) separate from localized copy.
    /// Host(i32) 保留原始 HRESULT，界面提示单独本地化。
    pub const fn message(self, lang: Language) -> &'static str {
        let (zh, en) = match self {
            Self::Denied => (
                "此输入框不支持组词。",
                "Composition is unavailable in this field.",
            ),
            Self::StaleFocus => ("输入焦点已变更。", "Input focus changed."),
            Self::SelectionChanged => (
                "请先将光标置于单个插入点。",
                "Place the caret at one insertion point.",
            ),
            Self::InvalidText => (
                "文字为空、过长或含不支持的字符。",
                "Text is empty, too long, or contains unsupported characters.",
            ),
            Self::Interrupted => (
                "组词已中断，请重新输入。",
                "Composition ended unexpectedly. Start again.",
            ),
            Self::Refused => ("应用未接受本次编辑。", "The app declined this edit."),
            Self::Uncertain => (
                "请检查当前文本，避免重复输入。",
                "Check the current text before entering it again.",
            ),
            Self::Host(_) => (
                "应用未能完成编辑。",
                "The app could not complete this edit.",
            ),
        };
        match lang {
            Language::ZhCn => zh,
            Language::En => en,
        }
    }
}
