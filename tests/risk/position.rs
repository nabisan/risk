use expect_test::expect;
use fixed::Fixed;
use risk::Risk;
use venue::Side;

use crate::common::{amend, buy, config, decide, filled, hold, id, ledger, limits, sell};

fn working(r: &Risk, name: &str) {
    let w = r.working(id(name));
    println!(
        "  working {name} buy {} sell {}",
        crate::common::num(w.buy),
        crate::common::num(w.sell)
    );
}

pub(crate) fn worst_case_counts_working_orders() {
    let mut l = ledger();
    let mut r = Risk::new(config());
    decide(
        &mut r,
        &l,
        0,
        "buy 1000 PERP",
        &buy(1, "PERP", "1000", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 1000 PERP",
        &buy(2, "PERP", "1000", "50000"),
    );
    decide(&mut r, &l, 0, "buy 10 PERP", &buy(3, "PERP", "10", "50000"));
    decide(
        &mut r,
        &l,
        0,
        "sell 1000 PERP",
        &sell(4, "PERP", "1000", "50000"),
    );
    hold(&mut l, "e1", "PERP", Side::Buy, "1000", "50000");
    r.order(
        crate::common::at(0),
        &filled(1, "PERP", Side::Buy, "1000", "0"),
    );
    working(&r, "PERP");
    decide(
        &mut r,
        &l,
        0,
        "buy 10 PERP after c1 fills",
        &buy(5, "PERP", "10", "50000"),
    );
    r.order(
        crate::common::at(0),
        &venue::OrderEvent::Canceled {
            coid: venue::ClientOrderId(4),
            ts: crate::common::ts(0),
        },
    );
    working(&r, "PERP");
    let mut c = config();
    c.instruments[0].1 = limits("1000", "1", "500");
    r.set_config(c);
    decide(
        &mut r,
        &l,
        0,
        "limit 500: buy 10 PERP",
        &buy(6, "PERP", "10", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "limit 500: sell 10 PERP",
        &sell(7, "PERP", "10", "50000"),
    );
    expect!(
        r"
        buy 1000 PERP: allow
        buy 1000 PERP: allow
        buy 10 PERP: deny position worst 2010
        sell 1000 PERP: allow
          working PERP buy 1000 sell 1000
        buy 10 PERP after c1 fills: deny position worst 2010
          working PERP buy 1000 sell 0
        limit 500: buy 10 PERP: deny position worst 2010
        limit 500: sell 10 PERP: allow
        "
    );
}

pub(crate) fn amend_counts_the_larger_until_answered() {
    let l = ledger();
    let mut r = Risk::new(config());
    decide(&mut r, &l, 0, "buy 10 LIN", &buy(1, "LIN", "10", "3000"));
    decide(&mut r, &l, 0, "buy 10 LIN", &buy(2, "LIN", "10", "3000"));
    decide(&mut r, &l, 0, "amend c2 qty 5", &amend(2, None, Some("5")));
    working(&r, "LIN");
    decide(&mut r, &l, 0, "buy 5 LIN", &buy(3, "LIN", "5", "3000"));
    r.order(
        crate::common::at(0),
        &venue::OrderEvent::Amended {
            coid: venue::ClientOrderId(2),
            px: venue::Px::lit("3000"),
            qty: venue::Qty::lit("5"),
            ts: crate::common::ts(0),
        },
    );
    working(&r, "LIN");
    decide(&mut r, &l, 0, "buy 6 LIN", &buy(4, "LIN", "6", "3000"));
    decide(&mut r, &l, 0, "buy 5 LIN", &buy(5, "LIN", "5", "3000"));
    decide(&mut r, &l, 0, "amend c5 qty 6", &amend(5, None, Some("6")));
    decide(
        &mut r,
        &l,
        0,
        "amend c5 px 3100",
        &amend(5, Some("3100"), None),
    );
    working(&r, "LIN");
    expect!(
        r"
        buy 10 LIN: allow
        buy 10 LIN: allow
        amend c2 qty 5: allow
          working LIN buy 20 sell 0
        buy 5 LIN: deny position worst 25
          working LIN buy 15 sell 0
        buy 6 LIN: deny position worst 21
        buy 5 LIN: allow
        amend c5 qty 6: deny position worst 21
        amend c5 px 3100: allow
          working LIN buy 20 sell 0
        "
    );
}

pub(crate) fn gross_per_settle_asset() {
    let mut l = ledger();
    let mut c = config();
    c.assets[0].1.max_gross = Fixed::lit("0.05");
    let mut r = Risk::new(c);
    hold(&mut l, "e1", "OPT", Side::Buy, "0.5", "0.04");
    decide(
        &mut r,
        &l,
        0,
        "buy 1000 PERP",
        &buy(1, "PERP", "1000", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 600 PERP",
        &buy(2, "PERP", "600", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "buy 400 PERP",
        &buy(3, "PERP", "400", "50000"),
    );
    decide(&mut r, &l, 0, "buy 5 LIN", &buy(4, "LIN", "5", "3000"));
    expect!(
        r"
        buy 1000 PERP: allow
        buy 600 PERP: deny gross BTC worst 0.052
        buy 400 PERP: allow
        buy 5 LIN: allow
        "
    );
}
