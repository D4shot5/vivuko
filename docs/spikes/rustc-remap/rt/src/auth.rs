use crate::{Arg, Cx, Result};

pub struct Session {
    pub visits: u32,
}

impl Arg for Session {
    fn take(_cx: &Cx, _name: &str) -> Result<Self> {
        Ok(Self { visits: 1 })
    }
}
