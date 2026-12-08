use expect_test::expect;
use risk::{Risk, Verdict};
use venue::{Command, InstrumentId, Px, Side};

use crate::common::{at, buy, config, decide, ledger, limits, order};

pub(crate) fn per_order_checks() {
    let l = ledger();
    let mut r = Risk::new(config());
    decide(
        &mut r,
        &l,
        0,
        "buy 10 PERP @ 50000",
        &buy(1, "PERP", "10", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 1001 PERP @ 50000",
        &buy(2, "PERP", "1001", "50000"),
    );
    decide(&mut r, &l, 0, "buy 5 OPT @ 0.3", &buy(3, "OPT", "5", "0.3"));
    decide(
        &mut r,
        &l,
        0,
        "buy 1 OPT @ 0.05",
        &buy(4, "OPT", "1", "0.05"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 1 OPT @ 0.042",
        &buy(5, "OPT", "1", "0.042"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 1 OPT @ 0.0421",
        &buy(6, "OPT", "1", "0.0421"),
    );
    decide(
        &mut r,
        &l,
        0,
        "market buy 5 OPT",
        &Command::Submit(order(7, "OPT", Side::Buy, "5", None)),
    );
    decide(&mut r, &l, 0, "buy 1 XRP @ 1", &buy(8, "XRP", "1", "1"));
    decide(
        &mut r,
        &l,
        0,
        "buy 1 ETH @ 3000",
        &buy(9, "ETH", "1", "3000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 10 PERP @ 50000 again c1",
        &buy(1, "PERP", "10", "50000"),
    );
    let mut c = config();
    c.default = Some(limits("10", "100000", "10"));
    r.set_config(c);
    decide(
        &mut r,
        &l,
        0,
        "default limits, no ETH asset limits, buy 1 ETH @ 3000",
        &buy(9, "ETH", "1", "3000"),
    );
    expect!(
        r"
        buy 10 PERP @ 50000: allow
        buy 1001 PERP @ 50000: deny qty
        buy 5 OPT @ 0.3: deny value
        buy 1 OPT @ 0.05: deny band reference 0.04
        buy 1 OPT @ 0.042: allow
        buy 1 OPT @ 0.0421: deny band reference 0.04
        market buy 5 OPT: allow
        buy 1 XRP @ 1: deny nospec
        buy 1 ETH @ 3000: deny nolimits
        buy 10 PERP @ 50000 again c1: deny duplicate
        default limits, no ETH asset limits, buy 1 ETH @ 3000: deny nolimits
        "
    );
}

pub(crate) fn missing_reference() {
    let l = ledger();
    let mut r = Risk::new(config());
    let mut out = Vec::new();
    let none = |_: InstrumentId| -> Option<Px> { None };
    let v = r.decide(at(0), &buy(1, "PERP", "10", "50000"), &l, none, &mut out);
    assert_eq!(
        v,
        Verdict::Deny(risk::Deny::NoReference(crate::common::id("PERP")))
    );
}
