use expect_test::expect;
use fixed::Fixed;
use risk::Risk;
use venue::{InstrumentId, Px, Side};

use crate::common::{at, config, events, hold, ledger};

fn marks(perp: &'static str, lin: &'static str) -> impl Fn(InstrumentId) -> Option<Px> {
    move |i: InstrumentId| match i.symbol.as_str() {
        "PERP" => Some(Px::lit(perp)),
        "LIN" => Some(Px::lit(lin)),
        _ => None,
    }
}

pub(crate) fn loss_trips_and_reset_needs_a_new_limit() {
    let mut l = ledger();
    hold(&mut l, "e1", "PERP", Side::Buy, "1000", "50000");
    let mut r = Risk::new(config());
    let mut out = Vec::new();
    r.open(&l, marks("50000", "3000")).expect("open");
    for (label, m) in [
        ("marks 49000", "49000"),
        ("marks 30000", "30000"),
        ("marks 30000", "30000"),
    ] {
        println!("{label}");
        r.marks(at(0), &l, marks(m, "3000"), &mut out)
            .expect("marks");
        events(&out);
    }
    println!("reset");
    r.reset(at(0), &mut out);
    events(&out);
    println!("marks 30000");
    r.marks(at(0), &l, marks("30000", "3000"), &mut out)
        .expect("marks");
    events(&out);
    let mut c = config();
    c.assets[0].1.max_loss = Fixed::lit("0.02");
    r.set_config(c);
    r.reset(at(0), &mut out);
    println!("max_loss 0.02, reset, marks 30000");
    r.marks(at(0), &l, marks("30000", "3000"), &mut out)
        .expect("marks");
    events(&out);
    hold(&mut l, "e2", "LIN", Side::Buy, "10", "3000");
    println!("LIN bought after open, marks 3000");
    r.marks(at(0), &l, marks("30000", "3000"), &mut out)
        .expect("marks");
    events(&out);
    println!("marks LIN 2900");
    r.marks(at(0), &l, marks("30000", "2900"), &mut out)
        .expect("marks");
    events(&out);
    expect!(
        r"
        marks 49000
        marks 30000
          halted loss BTC drop 0.013333333
        marks 30000
        reset
          reset
        marks 30000
          halted loss BTC drop 0.013333333
        max_loss 0.02, reset, marks 30000
        LIN bought after open, marks 3000
        marks LIN 2900
          halted loss USDC drop 1000
        "
    );
}

pub(crate) fn missing_mark_is_an_error() {
    let mut l = ledger();
    hold(&mut l, "e1", "PERP", Side::Buy, "1000", "50000");
    let mut r = Risk::new(config());
    let none = |_: InstrumentId| -> Option<Px> { None };
    assert!(r.open(&l, none).is_err());
}
