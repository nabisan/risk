use expect_test::expect;
use ledger::Ledger;
use risk::Risk;
use venue::{ClientOrderId, Command, OrderEvent, Px, Qty, Reject, Side};

use crate::common::{amend, at, buy, cancel, config, decide, filled, id, ledger, num, sell, ts};

fn show(r: &Risk, label: &str) {
    let w = r.working(id("LIN"));
    println!("{label}: buy {} sell {}", num(w.buy), num(w.sell));
}

fn ev(r: &mut Risk, label: &str, e: &OrderEvent) {
    r.order(at(0), e);
    show(r, label);
}

fn cmd(r: &mut Risk, l: &Ledger, label: &str, c: &Command) {
    decide(r, l, 0, label, c);
    show(r, label);
}

fn c(n: u64) -> ClientOrderId {
    ClientOrderId(n)
}

pub(crate) fn fills_and_amends() {
    let l = ledger();
    let mut r = Risk::new(config());
    cmd(&mut r, &l, "submit c1 buy 8", &buy(1, "LIN", "8", "3000"));
    let unknown = OrderEvent::Unknown {
        coid: c(1),
        ts: ts(0),
    };
    ev(&mut r, "unknown c1", &unknown);
    ev(
        &mut r,
        "fill c1 3 leaves 5",
        &filled(1, "LIN", Side::Buy, "3", "5"),
    );
    cmd(&mut r, &l, "amend c1 qty 10", &amend(1, None, Some("10")));
    let rejected = OrderEvent::AmendRejected {
        coid: c(1),
        reason: Reject::Lost,
        ts: ts(0),
    };
    ev(&mut r, "amend rejected c1", &rejected);
    cmd(&mut r, &l, "amend c1 qty 5", &amend(1, None, Some("5")));
    let amended = OrderEvent::Amended {
        coid: c(1),
        px: Px::lit("3000"),
        qty: Qty::lit("5"),
        ts: ts(0),
    };
    ev(&mut r, "amended c1 qty 5", &amended);
    ev(
        &mut r,
        "fill c1 2 leaves 0",
        &filled(1, "LIN", Side::Buy, "2", "0"),
    );
    expect!(
        r"
        submit c1 buy 8: allow
        submit c1 buy 8: buy 8 sell 0
        unknown c1: buy 8 sell 0
        fill c1 3 leaves 5: buy 5 sell 0
        amend c1 qty 10: allow
        amend c1 qty 10: buy 7 sell 0
        amend rejected c1: buy 5 sell 0
        amend c1 qty 5: allow
        amend c1 qty 5: buy 5 sell 0
        amended c1 qty 5: buy 2 sell 0
        fill c1 2 leaves 0: buy 0 sell 0
        "
    );
}

pub(crate) fn closing_events() {
    let l = ledger();
    let mut r = Risk::new(config());
    cmd(&mut r, &l, "submit c2 sell 4", &sell(2, "LIN", "4", "3000"));
    cmd(&mut r, &l, "cancel c2", &cancel(2));
    ev(
        &mut r,
        "canceled c2",
        &OrderEvent::Canceled {
            coid: c(2),
            ts: ts(0),
        },
    );
    cmd(&mut r, &l, "submit c3 buy 6", &buy(3, "LIN", "6", "3000"));
    ev(
        &mut r,
        "fill c3 6 leaves 0 before ack",
        &filled(3, "LIN", Side::Buy, "6", "0"),
    );
    cmd(&mut r, &l, "submit c4 sell 2", &sell(4, "LIN", "2", "3000"));
    let rejected = OrderEvent::Rejected {
        coid: c(4),
        reason: Reject::Lost,
        ts: ts(0),
    };
    ev(&mut r, "rejected c4", &rejected);
    cmd(&mut r, &l, "submit c5 sell 2", &sell(5, "LIN", "2", "3000"));
    ev(
        &mut r,
        "expired c5",
        &OrderEvent::Expired {
            coid: c(5),
            ts: ts(0),
        },
    );
    ev(
        &mut r,
        "fill c9 never allowed",
        &filled(9, "LIN", Side::Buy, "1", "0"),
    );
    expect!(
        r"
        submit c2 sell 4: allow
        submit c2 sell 4: buy 0 sell 4
        cancel c2: allow
        cancel c2: buy 0 sell 4
        canceled c2: buy 0 sell 0
        submit c3 buy 6: allow
        submit c3 buy 6: buy 6 sell 0
        fill c3 6 leaves 0 before ack: buy 0 sell 0
        submit c4 sell 2: allow
        submit c4 sell 2: buy 0 sell 2
        rejected c4: buy 0 sell 0
        submit c5 sell 2: allow
        submit c5 sell 2: buy 0 sell 2
        expired c5: buy 0 sell 0
        fill c9 never allowed: buy 0 sell 0
        "
    );
}
