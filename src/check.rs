use fixed::{Fixed, Rounding};
use venue::{InstrumentId, Px, Qty, Side, Value};

use crate::verdict::Deny;
use crate::working::{Priced, Working};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    pub(crate) instrument: InstrumentId,
    pub(crate) side: Side,
    pub(crate) size: Qty,
    pub(crate) delta: Qty,
    pub(crate) priced: Priced,
    pub(crate) reduce_only: bool,
}

pub(crate) fn valued(priced: Priced, reference: Px) -> Result<Px, Deny> {
    match priced {
        Priced::At(px) => Ok(px),
        Priced::Reference | Priced::Trailing => Ok(reference),
        Priced::Held { trigger, past } => add(trigger, past),
    }
}

pub(crate) fn abs(x: Fixed<9>) -> Result<Fixed<9>, Deny> {
    x.checked_abs().ok_or(Deny::Overflow)
}

pub(crate) fn times(a: Fixed<9>, b: Fixed<9>) -> Result<Fixed<9>, Deny> {
    a.mul::<9, 9>(b, Rounding::Bankers).ok_or(Deny::Overflow)
}

pub(crate) fn add(a: Fixed<9>, b: Fixed<9>) -> Result<Fixed<9>, Deny> {
    a.checked_add(b).ok_or(Deny::Overflow)
}

pub(crate) fn worth(value: Value, qty: Qty, px: Px) -> Result<Fixed<9>, Deny> {
    abs(value.value(qty, px).ok_or(Deny::Overflow)?)
}

pub(crate) fn band(px: Px, reference: Px, band: Fixed<9>) -> Result<(), Deny> {
    let room = times(reference, band)?;
    let off = abs(px.checked_sub(reference).ok_or(Deny::Overflow)?)?;
    if off > room {
        return Err(Deny::Band { reference });
    }
    Ok(())
}

pub(crate) fn extremes(pos: Qty, w: Working) -> (Qty, Qty) {
    (pos + w.buy, pos - w.sell)
}

pub(crate) fn with(ask: &Ask, id: InstrumentId, (long, short): (Qty, Qty)) -> (Qty, Qty) {
    if id != ask.instrument {
        return (long, short);
    }
    match ask.side {
        Side::Buy => (long + ask.delta, short),
        Side::Sell => (long, short - ask.delta),
    }
}

pub(crate) fn worse(new: Fixed<9>, old: Fixed<9>, limit: Fixed<9>) -> Result<bool, Deny> {
    let (new, old) = (abs(new)?, abs(old)?);
    Ok(new > limit && new > old)
}

pub(crate) fn shrinks(ask: &Ask, pos: Qty, w: Working) -> Result<bool, Deny> {
    let opposite = match ask.side {
        Side::Buy => pos.is_negative(),
        Side::Sell => pos.is_positive(),
    };
    Ok(ask.reduce_only && opposite && add(w.reduce(ask.side), ask.delta)? <= abs(pos)?)
}
