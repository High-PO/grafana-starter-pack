/// Threshold comparison: the rule fires when `value <op> threshold`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Gt,
    Lt,
}

impl Op {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Gt => "gt",
            Self::Lt => "lt",
        }
    }
}
