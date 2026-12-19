//! Shared transaction logic / 模拟宿主和原生宿主共用的事务逻辑
use crate::{Edit, Effect, Error, FocusToken, MAX_UTF16_UNITS};

pub(crate) struct Command {
    text: Vec<u16>,
    effect: Effect,
}

impl Command {
    pub fn prepare(edit: Edit<'_>) -> Result<Self, Error> {
        let (value, effect) = match edit {
            Edit::Update(v) => (v, Effect::Composing),
            Edit::Commit(v) => (v, Effect::Committed),
            Edit::Cancel => {
                return Ok(Self {
                    text: Vec::new(),
                    effect: Effect::Cancelled,
                })
            }
        };
        if value.is_empty()
            || value.len() > 3 * MAX_UTF16_UNITS
            || value.chars().any(|c| c.is_control() || c == '\u{fffc}')
            || value.encode_utf16().count() > MAX_UTF16_UNITS
        {
            return Err(Error::InvalidText);
        }
        Ok(Self {
            text: value.encode_utf16().collect(),
            effect,
        })
    }
}

/// Implementations operate on a single synchronous write lock. They check
/// focus and ownership again immediately before each mutation.
/// 只在一个同步写锁内执行。每次变更前再次核对焦点和所属范围。
pub(crate) trait Locked {
    type Composition;
    fn verify(&self) -> Result<(), Error>;
    fn begin(&self) -> Result<Self::Composition, Error>;
    fn live(&self, active: &Self::Composition) -> bool;
    fn replace(&self, active: &Self::Composition, text: &[u16]) -> Result<(), Error>;
    fn finish(&self, active: &Self::Composition) -> Result<(), Error>;
}

pub(crate) struct State<C> {
    pub focus: FocusToken,
    active: Option<C>,
    invalid: bool,
}

impl<C> State<C> {
    pub fn new(focus: FocusToken) -> Self {
        Self {
            focus,
            active: None,
            invalid: false,
        }
    }

    #[cfg(windows)]
    pub fn active(&self) -> Option<&C> {
        self.active.as_ref()
    }

    pub fn invalidate(&mut self) {
        self.invalid = true;
        self.active = None;
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.invalid {
            Err(Error::Interrupted)
        } else if !self.focus.is_current() {
            Err(Error::StaleFocus)
        } else {
            Ok(())
        }
    }

    pub fn run(
        &mut self,
        host: &impl Locked<Composition = C>,
        cmd: Command,
    ) -> Result<Effect, Error> {
        self.check()?;
        host.verify()?;
        if self.active.is_none() {
            if cmd.effect == Effect::Cancelled {
                return Ok(Effect::Idle);
            }
            self.active = Some(host.begin()?);
        }
        let active = self.active.as_ref().ok_or(Error::Interrupted)?;
        if !host.live(active) {
            self.invalidate();
            return Err(Error::Interrupted);
        }
        if let Err(err) = host.replace(active, &cmd.text) {
            // A failed replacement may leave a host composition open. Do not
            // retry or perform cleanup writes against a possibly changed field.
            // 宿主中途失败时，不向可能已变更的字段补写或自动重试。
            self.invalidate();
            return Err(err);
        }
        if !host.live(active) || self.check().is_err() {
            self.invalidate();
            return Err(Error::Uncertain);
        }
        if cmd.effect != Effect::Composing {
            if host.finish(active).is_err() {
                self.invalidate();
                return Err(Error::Uncertain);
            }
            self.active = None;
        }
        Ok(cmd.effect)
    }
}
