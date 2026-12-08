use fixed::Fixed;
use ledger::{Applied, Entry, Ledger};
use risk::{AssetLimits, CancelRatio, Config, Deny, Halt, Limits, Rate, Risk, RiskEvent, Verdict};
use time_ns::{Span, Time};
use venue::{
    Amount, ClientOrderId, Command, ExecId, Fill, Instrument, InstrumentId, InstrumentKind,
    Liquidity, Margin, Order, OrderEvent, OrderKind, Px, Qty, Right, Side, Symbol, Text, Tif, Ts,
    Value, VenueId,
};

pub(crate) fn sym(s: &str) -> Symbol {
    Symbol::new(s).expect("symbol")
}

pub(crate) fn id(s: &str) -> InstrumentId {
    InstrumentId {
        venue: VenueId(1),
        symbol: sym(s),
    }
}

pub(crate) fn at(ms: i64) -> Time {
    Time::from_unix_ns(1_800_000_000_000_000_000 + ms * 1_000_000)
}

pub(crate) fn ts(ms: i64) -> Ts {
    Ts {
        venue: Some(at(ms)),
        recv: at(ms),
    }
}

fn instrument(name: &str, value: Value, margin: Margin, settle: &str) -> Entry {
    let kind = match margin {
        Margin::Variation => InstrumentKind::Perp,
        Margin::Premium => InstrumentKind::Option {
            strike: Px::lit("50000"),
            right: Right::Call,
        },
    };
    Entry::Instrument(Instrument {
        id: id(name),
        kind,
        tick: Px::lit("0.0001"),
        lot: Qty::lit("0.1"),
        min_qty: Qty::lit("0.1"),
        value,
        margin,
        base: sym("BTC"),
        quote: sym("USD"),
        settle: sym(settle),
        expiry: None,
    })
}

pub(crate) fn book(l: &mut Ledger, e: &Entry) {
    let mut out = Vec::new();
    assert_eq!(l.apply(e, &mut out), Ok(Applied::Booked), "{e:?}");
}

pub(crate) fn ledger() -> Ledger {
    let mut l = Ledger::new();
    for e in [
        instrument(
            "PERP",
            Value::Inverse(Amount::lit("1")),
            Margin::Variation,
            "BTC",
        ),
        instrument(
            "OPT",
            Value::Linear(Amount::lit("1")),
            Margin::Premium,
            "BTC",
        ),
        instrument(
            "LIN",
            Value::Linear(Amount::lit("1")),
            Margin::Variation,
            "USDC",
        ),
        instrument(
            "ETH",
            Value::Linear(Amount::lit("1")),
            Margin::Variation,
            "ETH",
        ),
    ] {
        book(&mut l, &e);
    }
    l
}

pub(crate) fn hold(l: &mut Ledger, exec: &str, name: &str, side: Side, qty: &str, px: &str) {
    book(
        l,
        &Entry::Fill(Fill {
            instrument: id(name),
            side,
            voi: None,
            exec: ExecId::new(exec).expect("exec"),
            px: Px::lit(px),
            qty: Qty::lit(qty),
            fee: Amount::from_raw(0),
            fee_asset: sym(if name == "LIN" { "USDC" } else { "BTC" }),
            liquidity: Liquidity::Taker,
            ts: ts(0),
        }),
    );
}

pub(crate) fn limits(max_qty: &str, max_value: &str, max_position: &str) -> Limits {
    Limits {
        max_qty: Qty::lit(max_qty),
        max_value: Amount::lit(max_value),
        band: Fixed::lit("0.05"),
        max_position: Qty::lit(max_position),
    }
}

pub(crate) fn config() -> Config {
    Config {
        instruments: vec![
            (id("PERP"), limits("1000", "1", "2000")),
            (id("OPT"), limits("5", "1", "10")),
            (id("LIN"), limits("10", "100000", "20")),
        ],
        default: None,
        assets: vec![
            (
                sym("BTC"),
                AssetLimits {
                    max_gross: Amount::lit("1"),
                    max_loss: Amount::lit("0.01"),
                },
            ),
            (
                sym("USDC"),
                AssetLimits {
                    max_gross: Amount::lit("100000"),
                    max_loss: Amount::lit("500"),
                },
            ),
        ],
        axes: Vec::new(),
        rate: Rate {
            orders: 100,
            per: Span::seconds(1),
        },
        cancels: CancelRatio {
            base: 100,
            per_fill: 10,
            per: Span::seconds(10),
        },
    }
}

pub(crate) fn refs(i: InstrumentId) -> Option<Px> {
    match i.symbol.as_str() {
        "PERP" => Some(Px::lit("50000")),
        "OPT" => Some(Px::lit("0.04")),
        "LIN" | "ETH" => Some(Px::lit("3000")),
        _ => None,
    }
}

pub(crate) fn order(coid: u64, name: &str, side: Side, qty: &str, px: Option<&str>) -> Order {
    Order {
        coid: ClientOrderId(coid),
        instrument: id(name),
        side,
        qty: Qty::lit(qty),
        kind: px.map_or(OrderKind::Market, |p| OrderKind::Limit(Px::lit(p))),
        tif: Tif::Gtc,
        post_only: false,
        reduce_only: false,
    }
}

pub(crate) fn buy(coid: u64, name: &str, qty: &str, px: &str) -> Command {
    Command::Submit(order(coid, name, Side::Buy, qty, Some(px)))
}

pub(crate) fn sell(coid: u64, name: &str, qty: &str, px: &str) -> Command {
    Command::Submit(order(coid, name, Side::Sell, qty, Some(px)))
}

pub(crate) fn reduce(coid: u64, name: &str, side: Side, qty: &str, px: &str) -> Command {
    Command::Submit(Order {
        reduce_only: true,
        ..order(coid, name, side, qty, Some(px))
    })
}

pub(crate) fn amend(coid: u64, px: Option<&str>, qty: Option<&str>) -> Command {
    Command::Amend {
        coid: ClientOrderId(coid),
        px: px.map(Px::lit),
        qty: qty.map(Qty::lit),
    }
}

pub(crate) fn cancel(coid: u64) -> Command {
    Command::Cancel {
        coid: ClientOrderId(coid),
    }
}

pub(crate) fn filled(coid: u64, name: &str, side: Side, qty: &str, leaves: &str) -> OrderEvent {
    OrderEvent::Filled {
        coid: ClientOrderId(coid),
        fill: Fill {
            instrument: id(name),
            side,
            voi: None,
            exec: ExecId::new(&format!("x{coid}")).expect("exec"),
            px: Px::lit("1"),
            qty: Qty::lit(qty),
            fee: Amount::from_raw(0),
            fee_asset: sym("BTC"),
            liquidity: Liquidity::Taker,
            ts: ts(0),
        },
        leaves: Qty::lit(leaves),
    }
}

pub(crate) fn num(x: Fixed<9>) -> String {
    let s = x.to_string();
    let s = s.trim_end_matches('0');
    s.strip_suffix('.').unwrap_or(s).to_owned()
}

pub(crate) fn text(s: &str) -> Text {
    Text::new(s).expect("text")
}

fn deny(d: Deny) -> String {
    match d {
        Deny::NoReference(i) => format!("no-reference {i}"),
        Deny::NoExposure(i) => format!("no-exposure {i}"),
        Deny::Band { reference } => format!("band reference {}", num(reference)),
        Deny::Position { worst } => format!("position worst {}", num(worst)),
        Deny::Gross { asset, worst } => format!("gross {asset} worst {}", num(worst)),
        Deny::Exposure { axis, worst } => format!("exposure axis {axis} worst {}", num(worst)),
        other => format!("{other:?}").to_lowercase(),
    }
}

fn halt(h: Halt) -> String {
    match h {
        Halt::Operator(t) => format!("operator {t}"),
        Halt::Engine(t) => format!("engine {t}"),
        Halt::Loss { asset, drop } => format!("loss {asset} drop {}", num(drop)),
        Halt::CancelRatio => "cancel-ratio".to_owned(),
    }
}

pub(crate) fn events(out: &[RiskEvent]) {
    for e in out {
        match e {
            RiskEvent::Halted { why, .. } => println!("  halted {}", halt(*why)),
            RiskEvent::Reset { .. } => println!("  reset"),
        }
    }
}

pub(crate) fn decide(r: &mut Risk, l: &Ledger, ms: i64, label: &str, cmd: &Command) -> Verdict {
    let mut out = Vec::new();
    let v = r.decide(at(ms), cmd, l, refs, &mut out);
    match v {
        Verdict::Allow => println!("{label}: allow"),
        Verdict::Deny(d) => println!("{label}: deny {}", deny(d)),
    }
    events(&out);
    v
}
