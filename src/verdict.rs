use fixed::Fixed;
use venue::{InstrumentId, Px, Qty, Symbol};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deny {
    Halted,
    NoSpec,
    NoLimits,
    NoReference(InstrumentId),
    NoExposure(InstrumentId),
    Qty,
    Value,
    Band { reference: Px },
    Position { worst: Qty },
    Gross { asset: Symbol, worst: Fixed<9> },
    Exposure { axis: usize, worst: Fixed<9> },
    Rate,
    Duplicate,
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny(Deny),
}
