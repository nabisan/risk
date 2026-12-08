use fixed::Fixed;
use time_ns::Span;
use venue::{Amount, InstrumentId, Qty, Symbol, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_qty: Qty,
    pub max_value: Amount,
    pub band: Fixed<9>,
    pub max_position: Qty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetLimits {
    pub max_gross: Amount,
    pub max_loss: Amount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub orders: u32,
    pub per: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelRatio {
    pub base: u32,
    pub per_fill: u32,
    pub per: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub instruments: Vec<(InstrumentId, Limits)>,
    pub default: Option<Limits>,
    pub assets: Vec<(Symbol, AssetLimits)>,
    pub axes: Vec<(Text, Fixed<9>)>,
    pub rate: Rate,
    pub cancels: CancelRatio,
}
