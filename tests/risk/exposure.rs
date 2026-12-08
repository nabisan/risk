use expect_test::expect;
use fixed::Fixed;
use risk::Risk;

use crate::common::{buy, config, decide, id, ledger, sell, text};

fn axes() -> risk::Config {
    let mut c = config();
    c.axes = vec![
        (text("delta"), Fixed::lit("1")),
        (text("vega"), Fixed::lit("0.3")),
    ];
    c
}

pub(crate) fn both_extremes_within_limits() {
    let l = ledger();
    let mut r = Risk::new(axes());
    r.exposure(id("PERP"), &[Fixed::lit("0.00002"), Fixed::lit("0")]);
    r.exposure(id("OPT"), &[Fixed::lit("0.5"), Fixed::lit("0.1")]);
    decide(&mut r, &l, 0, "buy 2 OPT", &buy(1, "OPT", "2", "0.04"));
    decide(&mut r, &l, 0, "buy 1 OPT", &buy(2, "OPT", "1", "0.04"));
    decide(
        &mut r,
        &l,
        0,
        "buy 1000 PERP",
        &buy(3, "PERP", "1000", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "sell 1000 PERP",
        &sell(4, "PERP", "1000", "50000"),
    );
    decide(&mut r, &l, 0, "sell 2 OPT", &sell(5, "OPT", "2", "0.04"));
    decide(&mut r, &l, 0, "sell 3 OPT", &sell(6, "OPT", "3", "0.04"));
    decide(&mut r, &l, 0, "buy 1 LIN", &buy(7, "LIN", "1", "3000"));
    decide(&mut r, &l, 0, "sell 1 OPT", &sell(8, "OPT", "1", "0.04"));
    r.exposure(id("LIN"), &[Fixed::lit("0"), Fixed::lit("0.05")]);
    decide(&mut r, &l, 0, "buy 5 LIN", &buy(9, "LIN", "5", "3000"));
    decide(&mut r, &l, 0, "buy 1 LIN", &buy(10, "LIN", "1", "3000"));
    expect!(
        r"
        buy 2 OPT: allow
        buy 1 OPT: deny exposure axis 0 worst 1.5
        buy 1000 PERP: deny exposure axis 0 worst 1.02
        sell 1000 PERP: allow
        sell 2 OPT: deny exposure axis 0 worst 1.02
        sell 3 OPT: deny exposure axis 0 worst 1.52
        buy 1 LIN: deny no-exposure LIN
        sell 1 OPT: allow
        buy 5 LIN: deny exposure axis 1 worst 0.45
        buy 1 LIN: allow
        "
    );
}
