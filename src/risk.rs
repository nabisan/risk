use std::collections::{BTreeMap, HashMap};

use fixed::Fixed;
use ledger::Ledger;
use time_ns::Time;
use venue::{
    Amount, ClientOrderId, Command, InstrumentId, Order, OrderEvent, OrderKind, Px, Qty, Side,
    Symbol, Then,
};

use crate::check::{self, Ask};
use crate::config::{AssetLimits, Config, Limits};
use crate::kill::{Halt, Kill, RiskEvent};
use crate::verdict::{Deny, Verdict};
use crate::window::Window;
use crate::working::{self, Live, Priced, Working};

#[derive(Debug)]
pub struct Risk {
    cfg: Config,
    limits: HashMap<InstrumentId, Limits>,
    assets: HashMap<Symbol, AssetLimits>,
    kill: Kill,
    orders: HashMap<ClientOrderId, Live>,
    working: BTreeMap<InstrumentId, Working>,
    exposure: HashMap<InstrumentId, Vec<Fixed<9>>>,
    rate: Window,
    cancels: Window,
    fills: Window,
    open: BTreeMap<Symbol, Amount>,
    up: Vec<Fixed<9>>,
    down: Vec<Fixed<9>>,
}

impl Risk {
    pub fn new(cfg: Config) -> Risk {
        let mut r = Risk {
            limits: HashMap::new(),
            assets: HashMap::new(),
            kill: Kill::Armed,
            orders: HashMap::new(),
            working: BTreeMap::new(),
            exposure: HashMap::new(),
            rate: Window::new(cfg.rate.per),
            cancels: Window::new(cfg.cancels.per),
            fills: Window::new(cfg.cancels.per),
            open: BTreeMap::new(),
            up: Vec::new(),
            down: Vec::new(),
            cfg,
        };
        r.set_config(r.cfg.clone());
        r
    }

    pub fn set_config(&mut self, cfg: Config) {
        self.limits = cfg.instruments.iter().copied().collect();
        self.assets = cfg.assets.iter().copied().collect();
        self.rate.respan(cfg.rate.per);
        self.cancels.respan(cfg.cancels.per);
        self.fills.respan(cfg.cancels.per);
        self.cfg = cfg;
    }

    pub fn kill(&self) -> Kill {
        self.kill
    }

    pub fn halted(&self) -> Option<Halt> {
        match self.kill {
            Kill::Armed => None,
            Kill::Halted { why, .. } => Some(why),
        }
    }

    pub fn working(&self, id: InstrumentId) -> Working {
        self.working.get(&id).copied().unwrap_or_default()
    }

    pub fn exposure(&mut self, id: InstrumentId, per_unit: &[Fixed<9>]) {
        assert_eq!(
            per_unit.len(),
            self.cfg.axes.len(),
            "one exposure per configured axis"
        );
        let e = self.exposure.entry(id).or_default();
        e.clear();
        e.extend_from_slice(per_unit);
    }

    pub fn halt(&mut self, now: Time, why: Halt, out: &mut Vec<RiskEvent>) {
        out.clear();
        self.kill.halt(why, now, out);
    }

    pub fn reset(&mut self, now: Time, out: &mut Vec<RiskEvent>) {
        out.clear();
        self.kill.reset(now, out);
    }

    pub fn open(
        &mut self,
        ledger: &Ledger,
        marks: impl Fn(InstrumentId) -> Option<Px>,
    ) -> Result<(), ledger::Error> {
        self.open = ledger
            .equity(marks)?
            .into_iter()
            .map(|e| (e.asset, e.total))
            .collect();
        Ok(())
    }

    pub fn marks(
        &mut self,
        now: Time,
        ledger: &Ledger,
        marks: impl Fn(InstrumentId) -> Option<Px>,
        out: &mut Vec<RiskEvent>,
    ) -> Result<(), ledger::Error> {
        out.clear();
        for e in ledger.equity(marks)? {
            let Some(lim) = self.assets.get(&e.asset) else {
                continue;
            };
            let reference = *self.open.entry(e.asset).or_insert(e.total);
            let drop = reference
                .checked_sub(e.total)
                .ok_or(ledger::Error::Overflow)?;
            if drop > lim.max_loss {
                self.kill.halt(
                    Halt::Loss {
                        asset: e.asset,
                        drop,
                    },
                    now,
                    out,
                );
            }
        }
        Ok(())
    }

    pub fn decide(
        &mut self,
        now: Time,
        cmd: &Command,
        ledger: &Ledger,
        refs: impl Fn(InstrumentId) -> Option<Px>,
        out: &mut Vec<RiskEvent>,
    ) -> Verdict {
        out.clear();
        let r = match *cmd {
            Command::Submit(o) => self.submit(now, &o, ledger, &refs),
            Command::Amend { coid, px, qty } => self.amend(now, coid, px, qty, ledger, &refs),
            Command::Cancel { .. } | Command::CancelAll { .. } => {
                self.cancel(now, out);
                Ok(())
            }
            Command::Subscribe(_) | Command::Unsubscribe(_) | Command::Snapshot => Ok(()),
        };
        match r {
            Ok(()) => Verdict::Allow,
            Err(d) => Verdict::Deny(d),
        }
    }

    pub fn order(&mut self, now: Time, ev: &OrderEvent) {
        match *ev {
            OrderEvent::Accepted { .. }
            | OrderEvent::Unknown { .. }
            | OrderEvent::CancelRejected { .. }
            | OrderEvent::Triggered { .. } => {}
            OrderEvent::Rejected { coid, .. }
            | OrderEvent::Canceled { coid, .. }
            | OrderEvent::Expired { coid, .. } => self.update(coid, true, |_| {}),
            OrderEvent::Filled { coid, fill, leaves } => {
                self.fills.push(now);
                self.update(coid, leaves.is_zero(), |l| l.filled += fill.qty);
            }
            OrderEvent::Amended { coid, qty, .. } => self.update(coid, false, |l| {
                l.qty = qty;
                l.pending = None;
            }),
            OrderEvent::AmendRejected { coid, .. } => {
                self.update(coid, false, |l| l.pending = None);
            }
        }
    }

    fn update(&mut self, coid: ClientOrderId, done: bool, f: impl FnOnce(&mut Live)) {
        let Some(mut live) = self.orders.get(&coid).copied() else {
            return;
        };
        working::add(&mut self.working, &live, -1);
        if done {
            self.orders.remove(&coid);
            return;
        }
        f(&mut live);
        working::add(&mut self.working, &live, 1);
        self.orders.insert(coid, live);
    }

    fn cancel(&mut self, now: Time, out: &mut Vec<RiskEvent>) {
        self.cancels.push(now);
        let c = &self.cfg.cancels;
        let allowed = u64::from(c.base) + u64::from(c.per_fill) * u64::from(self.fills.count(now));
        if u64::from(self.cancels.count(now)) > allowed {
            self.kill.halt(Halt::CancelRatio, now, out);
        }
    }

    fn submit(
        &mut self,
        now: Time,
        o: &Order,
        ledger: &Ledger,
        refs: &impl Fn(InstrumentId) -> Option<Px>,
    ) -> Result<(), Deny> {
        let priced = match o.kind {
            OrderKind::Limit(p) => Priced::At(p),
            OrderKind::Market => Priced::Reference,
            OrderKind::Stop {
                trigger,
                on: _,
                then,
            } => Priced::Held {
                trigger,
                past: match (o.side, then) {
                    (Side::Buy, Then::Within(d)) => d,
                    (Side::Buy, Then::Market) | (Side::Sell, _) => Px::default(),
                },
            },
            OrderKind::Trail { .. } => Priced::Trailing,
        };
        let ask = Ask {
            instrument: o.instrument,
            side: o.side,
            size: o.qty,
            delta: o.qty,
            priced,
            reduce_only: o.reduce_only,
        };
        self.armed(&ask, ledger)?;
        if self.orders.contains_key(&o.coid) {
            return Err(Deny::Duplicate);
        }
        self.limits(now, &ask, ledger, refs)?;
        let live = Live {
            instrument: o.instrument,
            side: o.side,
            qty: o.qty,
            filled: Qty::default(),
            pending: None,
            reduce_only: o.reduce_only,
            priced,
        };
        working::add(&mut self.working, &live, 1);
        self.orders.insert(o.coid, live);
        self.rate.push(now);
        Ok(())
    }

    fn amend(
        &mut self,
        now: Time,
        coid: ClientOrderId,
        px: Option<Px>,
        qty: Option<Qty>,
        ledger: &Ledger,
        refs: &impl Fn(InstrumentId) -> Option<Px>,
    ) -> Result<(), Deny> {
        let Some(live) = self.orders.get(&coid).copied() else {
            return Ok(());
        };
        let mut next = live;
        let total = qty.unwrap_or(live.pending.unwrap_or(live.qty));
        next.pending = Some(total);
        if let Some(p) = px {
            next.priced = live.priced.moved(p);
        }
        let ask = Ask {
            instrument: live.instrument,
            side: live.side,
            size: total,
            delta: (next.counted() - live.counted()).max(Qty::default()),
            priced: next.priced,
            reduce_only: live.reduce_only,
        };
        self.armed(&ask, ledger)?;
        self.limits(now, &ask, ledger, refs)?;
        working::add(&mut self.working, &live, -1);
        working::add(&mut self.working, &next, 1);
        self.orders.insert(coid, next);
        self.rate.push(now);
        Ok(())
    }

    fn armed(&self, ask: &Ask, ledger: &Ledger) -> Result<(), Deny> {
        if self.kill == Kill::Armed
            || check::shrinks(
                ask,
                ledger.position(ask.instrument).qty,
                self.working(ask.instrument),
            )?
        {
            return Ok(());
        }
        Err(Deny::Halted)
    }

    fn limits(
        &mut self,
        now: Time,
        ask: &Ask,
        ledger: &Ledger,
        refs: &impl Fn(InstrumentId) -> Option<Px>,
    ) -> Result<(), Deny> {
        let id = ask.instrument;
        let spec = ledger.spec(id).ok_or(Deny::NoSpec)?;
        let lim = self
            .limits
            .get(&id)
            .copied()
            .or(self.cfg.default)
            .ok_or(Deny::NoLimits)?;
        let asset = *self.assets.get(&spec.settle).ok_or(Deny::NoLimits)?;
        let reference = refs(id).ok_or(Deny::NoReference(id))?;
        if ask.size > lim.max_qty {
            return Err(Deny::Qty);
        }
        let px = check::valued(ask.priced, reference)?;
        if check::worth(spec.value, ask.size, px)? > lim.max_value {
            return Err(Deny::Value);
        }
        if let Priced::At(px) = ask.priced {
            check::band(px, reference, lim.band)?;
        }
        if ask.delta.is_positive() {
            let old = check::extremes(ledger.position(id).qty, self.working(id));
            let new = check::with(ask, id, old);
            let (was, now) = match ask.side {
                Side::Buy => (old.0, new.0),
                Side::Sell => (old.1, new.1),
            };
            if check::worse(now, was, lim.max_position)? {
                return Err(Deny::Position {
                    worst: check::abs(now)?,
                });
            }
            self.book(ask, spec.settle, asset, ledger, refs)?;
        }
        if self.rate.count(now) >= self.cfg.rate.orders {
            return Err(Deny::Rate);
        }
        Ok(())
    }

    fn book(
        &mut self,
        ask: &Ask,
        settle: Symbol,
        asset: AssetLimits,
        ledger: &Ledger,
        refs: &impl Fn(InstrumentId) -> Option<Px>,
    ) -> Result<(), Deny> {
        let axes = self.cfg.axes.len();
        let zero = Fixed::from_raw(0);
        let Risk {
            working,
            exposure,
            up,
            down,
            ..
        } = self;
        up.clear();
        up.resize(axes, zero);
        down.clear();
        down.resize(axes, zero);
        let (mut gross, mut gross_was) = (zero, zero);
        let present =
            working.contains_key(&ask.instrument) || !ledger.position(ask.instrument).is_flat();
        let mut visit = |id: InstrumentId, pos: Qty, w: Working| -> Result<(), Deny> {
            let was = check::extremes(pos, w);
            let (long, short) = check::with(ask, id, was);
            let spec = ledger.spec(id).ok_or(Deny::NoSpec)?;
            if spec.settle == settle {
                let r = refs(id).ok_or(Deny::NoReference(id))?;
                let side = |l, s| -> Result<Fixed<9>, Deny> {
                    Ok(check::worth(spec.value, l, r)?.max(check::worth(spec.value, s, r)?))
                };
                gross = check::add(gross, side(long, short)?)?;
                gross_was = check::add(gross_was, side(was.0, was.1)?)?;
            }
            if axes > 0 {
                let e = exposure
                    .get(&id)
                    .filter(|e| e.len() == axes)
                    .ok_or(Deny::NoExposure(id))?;
                for j in 0..axes {
                    up[j] = check::add(up[j], check::times(long, e[j])?)?;
                    down[j] = check::add(down[j], check::times(short, e[j])?)?;
                }
            }
            Ok(())
        };
        let mut held = ledger.positions().filter(|(_, p)| !p.is_flat()).peekable();
        let mut open = working.iter().peekable();
        loop {
            match (held.peek().copied(), open.peek()) {
                (None, None) => break,
                (Some((i, p)), Some(&(&j, &w))) if i == j => {
                    held.next();
                    open.next();
                    visit(i, p.qty, w)?;
                }
                (Some((i, p)), Some(&(&j, _))) if i < j => {
                    held.next();
                    visit(i, p.qty, Working::default())?;
                }
                (Some((i, p)), None) => {
                    held.next();
                    visit(i, p.qty, Working::default())?;
                }
                (_, Some(&(&j, &w))) => {
                    open.next();
                    visit(j, Qty::default(), w)?;
                }
            }
        }
        if !present {
            visit(ask.instrument, Qty::default(), Working::default())?;
        }
        if check::worse(gross, gross_was, asset.max_gross)? {
            return Err(Deny::Gross {
                asset: settle,
                worst: gross,
            });
        }
        if axes > 0 {
            let e = &exposure[&ask.instrument];
            for (j, &(_, limit)) in self.cfg.axes.iter().enumerate() {
                let step = check::times(ask.delta, e[j])?;
                let (now, was) = match ask.side {
                    Side::Buy => (self.up[j], self.up[j].checked_sub(step)),
                    Side::Sell => (self.down[j], self.down[j].checked_add(step)),
                };
                let was = was.ok_or(Deny::Overflow)?;
                if check::worse(now, was, limit)? {
                    return Err(Deny::Exposure {
                        axis: j,
                        worst: check::abs(now)?,
                    });
                }
            }
        }
        Ok(())
    }
}
