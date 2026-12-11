use expect_test::expect;
use fixed::Fixed;
use ledger::Ledger;
use risk::Risk;
use venue::{Basis, ClientOrderId, Command, Gap, Order, OrderEvent, OrderKind, Px, Side, Then};

use crate::common::{amend, at, config, decide, filled, id, ledger, num, order, sell, ts};

fn show(r: &Risk) {
    let w = r.working(id("LIN"));
    println!("  working: buy {} sell {}", num(w.buy), num(w.sell));
}

fn cmd(r: &mut Risk, l: &Ledger, label: &str, c: &Command) {
    decide(r, l, 0, label, c);
    show(r);
}

fn stop(coid: u64, side: Side, qty: &str, trigger: &str, then: Then) -> Command {
    Command::Submit(Order {
        kind: OrderKind::Stop {
            trigger: Px::lit(trigger),
            on: Basis::Last,
            then,
        },
        ..order(coid, "LIN", side, qty, None)
    })
}

fn within(d: &str) -> Then {
    Then::Within(Px::lit(d))
}

fn trail(coid: u64, qty: &str) -> Command {
    Command::Submit(Order {
        kind: OrderKind::Trail {
            gap: Gap::Fraction(Fixed::lit("0.05")),
            step: Px::lit("0"),
            on: Basis::Last,
            then: within("10"),
        },
        ..order(coid, "LIN", Side::Sell, qty, None)
    })
}

pub(crate) fn stops_and_trails() {
    let l = ledger();
    let mut r = Risk::new(config());
    println!("reference 3000, band 5 %, max value 100000, max position 20");
    let steps = [
        ("c1 sell 10 @ 2000", sell(1, "LIN", "10", "2000")),
        (
            "c2 sell 10 stop 2000 then within 10",
            stop(2, Side::Sell, "10", "2000", within("10")),
        ),
        (
            "c3 buy 10 stop 9995 then within 10",
            stop(3, Side::Buy, "10", "9995", within("10")),
        ),
        (
            "c4 buy 10 stop 9990 then within 10",
            stop(4, Side::Buy, "10", "9990", within("10")),
        ),
        (
            "c5 buy 10 stop 10001 then market",
            stop(5, Side::Buy, "10", "10001", Then::Market),
        ),
        (
            "c6 buy 10 stop 10000 then market",
            stop(6, Side::Buy, "10", "10000", Then::Market),
        ),
        ("c7 sell 10 trail 5 % then within 10", trail(7, "10")),
        (
            "c8 sell 1 stop 2000 then market",
            stop(8, Side::Sell, "1", "2000", Then::Market),
        ),
    ];
    for (label, c) in &steps {
        cmd(&mut r, &l, label, c);
    }
    expect!(
        r"
        reference 3000, band 5 %, max value 100000, max position 20
        c1 sell 10 @ 2000: deny band reference 3000
          working: buy 0 sell 0
        c2 sell 10 stop 2000 then within 10: allow
          working: buy 0 sell 10
        c3 buy 10 stop 9995 then within 10: deny value
          working: buy 0 sell 10
        c4 buy 10 stop 9990 then within 10: allow
          working: buy 10 sell 10
        c5 buy 10 stop 10001 then market: deny value
          working: buy 10 sell 10
        c6 buy 10 stop 10000 then market: allow
          working: buy 20 sell 10
        c7 sell 10 trail 5 % then within 10: allow
          working: buy 20 sell 20
        c8 sell 1 stop 2000 then market: deny position worst 21
          working: buy 20 sell 20
        "
    );
}

pub(crate) fn held_amends_and_fires() {
    let l = ledger();
    let mut r = Risk::new(config());
    let steps = [
        (
            "c1 sell 10 stop 2000 then within 10",
            stop(1, Side::Sell, "10", "2000", within("10")),
        ),
        (
            "c2 buy 10 stop 9990 then within 10",
            stop(2, Side::Buy, "10", "9990", within("10")),
        ),
        ("c3 sell 10 trail 5 % then within 10", trail(3, "10")),
        ("amend c1 px 10010", amend(1, Some("10010"), None)),
        ("amend c1 px 2500", amend(1, Some("2500"), None)),
        ("amend c2 px 9995", amend(2, Some("9995"), None)),
        ("amend c3 qty 5", amend(3, None, Some("5"))),
    ];
    for (label, c) in &steps {
        cmd(&mut r, &l, label, c);
    }
    let triggered = OrderEvent::Triggered {
        coid: ClientOrderId(1),
        trigger: Px::lit("2500"),
        ts: ts(0),
    };
    r.order(at(0), &triggered);
    println!("triggered c1 at 2500");
    show(&r);
    r.order(at(0), &filled(1, "LIN", Side::Sell, "10", "0"));
    println!("fill c1 10 leaves 0");
    show(&r);
    expect!(
        r"
        c1 sell 10 stop 2000 then within 10: allow
          working: buy 0 sell 10
        c2 buy 10 stop 9990 then within 10: allow
          working: buy 10 sell 10
        c3 sell 10 trail 5 % then within 10: allow
          working: buy 10 sell 20
        amend c1 px 10010: deny value
          working: buy 10 sell 20
        amend c1 px 2500: allow
          working: buy 10 sell 20
        amend c2 px 9995: deny value
          working: buy 10 sell 20
        amend c3 qty 5: allow
          working: buy 10 sell 20
        triggered c1 at 2500
          working: buy 10 sell 20
        fill c1 10 leaves 0
          working: buy 10 sell 10
        "
    );
}
