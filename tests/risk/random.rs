use std::collections::BTreeMap;

use ledger::Ledger;
use risk::{Halt, Risk, Verdict};
use venue::{ClientOrderId, Command, OrderEvent, Px, Qty, Reject, Side};

use time_ns::Time;

use crate::common::{at, config, filled, hold, id, ledger, order, refs, text, ts};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[usize::try_from(self.below(xs.len() as u64)).expect("small")]
    }
}

#[derive(Clone, Copy, Debug)]
struct Model {
    name: &'static str,
    side: Side,
    qty: Qty,
    filled: Qty,
    pending: Option<Qty>,
}

impl Model {
    fn counted(&self) -> Qty {
        (self.pending.map_or(self.qty, |p| p.max(self.qty)) - self.filled).max(Qty::default())
    }
}

const NAMES: [&str; 3] = ["PERP", "OPT", "LIN"];

fn size(r: &mut Rng, name: &str) -> &'static str {
    match name {
        "PERP" => ["10", "100", "300", "600", "1000"][usize::try_from(r.below(5)).expect("small")],
        "OPT" => ["0.1", "0.5", "1", "3", "6"][usize::try_from(r.below(5)).expect("small")],
        _ => ["1", "2", "5", "8", "11"][usize::try_from(r.below(5)).expect("small")],
    }
}

fn price(r: &mut Rng, name: &str) -> &'static str {
    match name {
        "PERP" => r.pick(&["46000", "48000", "50000", "51500", "54000"]),
        "OPT" => r.pick(&["0.035", "0.039", "0.04", "0.0415", "0.045"]),
        _ => r.pick(&["2800", "2950", "3000", "3100", "3300"]),
    }
}

fn extreme(l: &Ledger, models: &BTreeMap<u64, Model>, name: &str, side: Side) -> Qty {
    let pos = l.position(id(name)).qty;
    let w: Qty = models
        .values()
        .filter(|m| m.name == name && m.side == side)
        .fold(Qty::default(), |a, m| a + m.counted());
    match side {
        Side::Buy => (pos + w).checked_abs().expect("abs"),
        Side::Sell => (pos - w).checked_abs().expect("abs"),
    }
}

fn max_position(name: &str) -> Qty {
    let c = config();
    c.instruments
        .iter()
        .find(|(i, _)| *i == id(name))
        .expect("limits")
        .1
        .max_position
}

fn same_working(r: &Risk, models: &BTreeMap<u64, Model>) {
    for name in NAMES {
        for side in [Side::Buy, Side::Sell] {
            let want: Qty = models
                .values()
                .filter(|m| m.name == name && m.side == side)
                .fold(Qty::default(), |a, m| a + m.counted());
            let w = r.working(id(name));
            let got = if side == Side::Buy { w.buy } else { w.sell };
            assert_eq!(got, want, "{name} {side:?}");
        }
    }
}

struct Run {
    rng: Rng,
    seed: u64,
    book: Ledger,
    risk: Risk,
    models: BTreeMap<u64, Model>,
    verdicts: Vec<Verdict>,
    out: Vec<risk::RiskEvent>,
    next: u64,
    exec: u64,
}

impl Run {
    fn any(&mut self) -> Option<u64> {
        let n = self.models.len() as u64;
        let i = usize::try_from(self.rng.below(n.max(1))).expect("small");
        self.models.keys().nth(i).copied()
    }

    fn submit(&mut self, now: Time) {
        self.next += 1;
        let name = self.rng.pick(&NAMES);
        let side = if self.rng.below(2) == 0 {
            Side::Buy
        } else {
            Side::Sell
        };
        let (qty, px) = (size(&mut self.rng, name), price(&mut self.rng, name));
        let mut o = order(self.next, name, side, qty, Some(px));
        o.reduce_only = self.rng.below(5) == 0;
        let before = extreme(&self.book, &self.models, name, side);
        let halted = self.risk.halted().is_some();
        let verdict = self
            .risk
            .decide(now, &Command::Submit(o), &self.book, refs, &mut self.out);
        if verdict == Verdict::Allow {
            assert!(
                !halted || o.reduce_only,
                "seed {}: grew while halted",
                self.seed
            );
            self.models.insert(
                self.next,
                Model {
                    name,
                    side,
                    qty: o.qty,
                    filled: Qty::default(),
                    pending: None,
                },
            );
            let after = extreme(&self.book, &self.models, name, side);
            assert!(
                after <= max_position(name) || after <= before,
                "seed {}: {name} {side:?} {before} -> {after}",
                self.seed
            );
        }
        self.verdicts.push(verdict);
    }

    fn amend(&mut self, now: Time) {
        let Some(k) = self.any() else { return };
        let m = self.models[&k];
        let qty = Qty::lit(size(&mut self.rng, m.name));
        let before = extreme(&self.book, &self.models, m.name, m.side);
        let cmd = Command::Amend {
            coid: ClientOrderId(k),
            px: None,
            qty: Some(qty),
        };
        let verdict = self.risk.decide(now, &cmd, &self.book, refs, &mut self.out);
        if verdict == Verdict::Allow {
            self.models.get_mut(&k).expect("model").pending = Some(qty);
            let after = extreme(&self.book, &self.models, m.name, m.side);
            assert!(after <= max_position(m.name) || after <= before);
        }
        self.verdicts.push(verdict);
    }

    fn fill(&mut self, k: u64) -> Option<OrderEvent> {
        let m = self.models[&k];
        let open = m.qty - m.filled;
        if !open.is_positive() {
            return None;
        }
        let lot = Qty::lit(match m.name {
            "PERP" => "10",
            "OPT" => "0.1",
            _ => "1",
        });
        let q = if self.rng.below(2) == 0 {
            open
        } else {
            lot.min(open)
        };
        self.exec += 1;
        let px = refs(id(m.name)).expect("ref").to_string();
        let exec = format!("e{}", self.exec);
        hold(&mut self.book, &exec, m.name, m.side, &q.to_string(), &px);
        let mm = self.models.get_mut(&k).expect("model");
        mm.filled += q;
        let leaves = mm.qty - mm.filled;
        if leaves.is_zero() {
            self.models.remove(&k);
        }
        Some(filled(
            k,
            m.name,
            m.side,
            &q.to_string(),
            &leaves.to_string(),
        ))
    }

    fn event(&mut self, now: Time, step: i64) {
        let Some(k) = self.any() else { return };
        let coid = ClientOrderId(k);
        let ev = match self.rng.below(6) {
            0 | 1 => self.fill(k),
            2 => {
                self.models.remove(&k);
                Some(OrderEvent::Canceled { coid, ts: ts(step) })
            }
            3 => {
                let m = self.models.get_mut(&k).expect("model");
                match m.pending {
                    Some(p) if p > m.filled => {
                        m.qty = p;
                        m.pending = None;
                        Some(OrderEvent::Amended {
                            coid,
                            px: Px::lit("1"),
                            qty: p,
                            ts: ts(step),
                        })
                    }
                    _ => None,
                }
            }
            4 => {
                self.models.get_mut(&k).expect("model").pending = None;
                Some(OrderEvent::AmendRejected {
                    coid,
                    reason: Reject::Lost,
                    ts: ts(step),
                })
            }
            _ => Some(OrderEvent::Unknown { coid, ts: ts(step) }),
        };
        if let Some(ev) = ev {
            self.risk.order(now, &ev);
        }
    }
}

fn stream(seed: u64) -> Vec<Verdict> {
    let mut cfg = config();
    cfg.rate.orders = 1_000_000;
    let mut run = Run {
        rng: Rng(seed),
        seed,
        book: ledger(),
        risk: Risk::new(cfg),
        models: BTreeMap::new(),
        verdicts: Vec::new(),
        out: Vec::new(),
        next: 0,
        exec: 0,
    };
    for step in 0..3_000_i64 {
        let now = at(step);
        match run.rng.below(100) {
            0..40 => run.submit(now),
            40..55 => run.amend(now),
            55..62 => {
                let k = run.any().unwrap_or(0);
                let cmd = Command::Cancel {
                    coid: ClientOrderId(k),
                };
                let verdict = run.risk.decide(now, &cmd, &run.book, refs, &mut run.out);
                run.verdicts.push(verdict);
            }
            62..95 => run.event(now, step),
            95..97 => run
                .risk
                .halt(now, Halt::Operator(text("desk")), &mut run.out),
            _ => run.risk.reset(now, &mut run.out),
        }
        same_working(&run.risk, &run.models);
    }
    run.verdicts
}

pub(crate) fn random_streams_keep_limits_and_working() {
    for seed in 1..=10_u64 {
        stream(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    }
}

pub(crate) fn same_inputs_same_verdicts() {
    assert_eq!(stream(7), stream(7));
}
