// SPDX-License-Identifier: MIT
//! CodePinyin · 进程内输入会话 / In-process input session.
//! No OS input hooks, clipboard, networking or system registration.
//! No native library or C toolchain is required without the librime feature.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(feature = "librime")]
mod native;
#[cfg(feature = "librime")]
pub use native::Engine;

/// Deploy in a private worker or reuse the already compiled private dictionary.
/// 首次部署在独立工作线程执行，后续重用同一份私有缓存。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Deploy,
    Reuse,
}

/// Logical keys only. The host owns hotkeys and platform-specific input.
/// 逻辑输入，不直接读键盘。快捷键和系统事件由宿主处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Ascii(char),
    Space,
    Backspace,
    Enter,
    Left,
    Right,
    PageUp,
    PageDown,
}

impl Key {
    #[cfg(any(feature = "librime", test))]
    fn code(self) -> Result<(i32, i32), Error> {
        Ok(match self {
            Self::Ascii(c) if c.is_ascii_graphic() || c == ' ' => {
                let shift = c.is_ascii_uppercase() || r#"~!@#$%^&*()_+{}|:"<>?"#.contains(c);
                (c as i32, i32::from(shift))
            }
            Self::Ascii(_) => return Err(Error::InvalidKey),
            Self::Space => (32, 0),
            Self::Backspace => (0xff08, 0),
            Self::Enter => (0xff0d, 0),
            Self::Left => (0xff51, 0),
            Self::Right => (0xff53, 0),
            Self::PageUp => (0xff55, 0),
            Self::PageDown => (0xff56, 0),
        })
    }
}

/// Owned UTF-8 data. Cursor is a UTF-8 byte offset and candidate indexes start at zero.
/// 所有字符串均由 Rust 持有。光标按 UTF-8 字节计，候选下标从零开始。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub revision: u64,
    pub raw: String,
    pub preedit: String,
    pub cursor: usize,
    pub candidates: Vec<String>,
    pub highlighted: Option<usize>,
    /// Deliver once. When consumed is false, the host must also forward the key.
    /// 只上屏一次。若 consumed 为假，宿主还需转发原键。
    pub committed: String,
    pub consumed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    PrivateBundle,
    RuntimeMismatch,
    AlreadyOpened,
    NativeFailure,
    InvalidKey,
    TooLong,
    StaleCandidate,
    CompositionActive,
}

impl Error {
    pub fn message(self, chinese: bool) -> &'static str {
        let (zh, en) = match self {
            Self::PrivateBundle => (
                "引擎专用目录或资料不可用",
                "The private engine bundle is unavailable",
            ),
            Self::RuntimeMismatch => (
                "引擎或方案校验失败",
                "Engine or profile verification failed",
            ),
            Self::AlreadyOpened => (
                "当前进程已初始化过引擎，请新建会话",
                "The engine already started in this process. Create another session.",
            ),
            Self::NativeFailure => (
                "原生引擎操作失败，请重启引擎进程",
                "Native engine failure. Restart the engine worker.",
            ),
            Self::InvalidKey => (
                "需要可打印的 ASCII 字符或指定控制键",
                "Use printable ASCII or a supported control key",
            ),
            Self::TooLong => (
                "请先选词或取消当前组合",
                "Select a candidate or cancel the composition first",
            ),
            Self::CompositionActive => (
                "请先选词或取消组合，再切换标点模式",
                "Choose a candidate or cancel the composition before changing punctuation.",
            ),
            Self::StaleCandidate => (
                "候选已变化，请重新选择",
                "The candidates changed. Select again.",
            ),
        };
        if chinese {
            zh
        } else {
            en
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_keys() {
        assert_eq!(Key::Ascii('a').code(), Ok((97, 0)));
        assert_eq!(Key::Ascii(':').code(), Ok((58, 1)));
        assert_eq!(Key::Space.code(), Key::Ascii(' ').code());
        for bad in ['\0', '\n', '\u{007f}', '汉'] {
            assert_eq!(Key::Ascii(bad).code(), Err(Error::InvalidKey));
        }
    }
    #[test]
    fn localized_errors() {
        for e in [
            Error::PrivateBundle,
            Error::RuntimeMismatch,
            Error::AlreadyOpened,
            Error::NativeFailure,
            Error::InvalidKey,
            Error::TooLong,
            Error::StaleCandidate,
            Error::CompositionActive,
        ] {
            assert!(!e.message(false).is_empty() && e.message(false).is_ascii());
            assert!(!e.message(true).is_ascii());
        }
    }
}
