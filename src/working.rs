use std::collections::BTreeMap;

use venue::{InstrumentId, Px, Qty, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Priced {
    At(Px),
    Reference,
    Held { trigger: Px, past: Px },
    Trailing,
}

impl Priced {
    pub(crate) const fn moved(self, px: Px) -> Priced {
        match self {
            Priced::At(_) | Priced::Reference => Priced::At(px),
            Priced::Held { past, .. } => Priced::Held { trigger: px, past },
            Priced::Trailing => Priced::Trailing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Live {
    pub(crate) instrument: InstrumentId,
    pub(crate) side: Side,
    pub(crate) qty: Qty,
    pub(crate) filled: Qty,
    pub(crate) pending: Option<Qty>,
    pub(crate) reduce_only: bool,
    pub(crate) priced: Priced,
}

impl Live {
    pub(crate) fn counted(&self) -> Qty {
        let top = self.pending.map_or(self.qty, |p| p.max(self.qty));
        (top - self.filled).max(Qty::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Working {
    pub buy: Qty,
    pub sell: Qty,
    pub buy_reduce: Qty,
    pub sell_reduce: Qty,
}

impl Working {
    pub(crate) fn reduce(&self, side: Side) -> Qty {
        match side {
            Side::Buy => self.buy_reduce,
            Side::Sell => self.sell_reduce,
        }
    }
}

pub(crate) fn add(book: &mut BTreeMap<InstrumentId, Working>, live: &Live, sign: i64) {
    let q = live.counted() * sign;
    let w = book.entry(live.instrument).or_default();
    match live.side {
        Side::Buy => w.buy += q,
        Side::Sell => w.sell += q,
    }
    if live.reduce_only {
        match live.side {
            Side::Buy => w.buy_reduce += q,
            Side::Sell => w.sell_reduce += q,
        }
    }
    if *w == Working::default() {
        book.remove(&live.instrument);
    }
}
