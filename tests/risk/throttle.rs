use expect_test::expect;
use risk::{CancelRatio, Rate, Risk};
use time_ns::Span;
use venue::Side;

use crate::common::{at, buy, cancel, config, decide, filled, ledger};

pub(crate) fn rate_window() {
    let l = ledger();
    let mut c = config();
    c.rate = Rate {
        orders: 3,
        per: Span::seconds(1),
    };
    let mut r = Risk::new(c);
    decide(&mut r, &l, 0, "t0 buy", &buy(1, "LIN", "1", "3000"));
    decide(&mut r, &l, 100, "t100 buy", &buy(2, "LIN", "1", "3000"));
    decide(&mut r, &l, 200, "t200 buy", &buy(3, "LIN", "1", "3000"));
    decide(&mut r, &l, 300, "t300 buy", &buy(4, "LIN", "1", "3000"));
    decide(&mut r, &l, 300, "t300 cancel", &cancel(1));
    decide(&mut r, &l, 999, "t999 buy", &buy(5, "LIN", "1", "3000"));
    decide(&mut r, &l, 1000, "t1000 buy", &buy(6, "LIN", "1", "3000"));
    decide(&mut r, &l, 1000, "t1000 buy", &buy(7, "LIN", "1", "3000"));
    expect!(
        r"
        t0 buy: allow
        t100 buy: allow
        t200 buy: allow
        t300 buy: deny rate
        t300 cancel: allow
        t999 buy: deny rate
        t1000 buy: allow
        t1000 buy: deny rate
        "
    );
}

pub(crate) fn cancel_ratio_trips() {
    let l = ledger();
    let mut c = config();
    c.cancels = CancelRatio {
        base: 2,
        per_fill: 1,
        per: Span::seconds(10),
    };
    let mut r = Risk::new(c);
    decide(&mut r, &l, 0, "buy c1", &buy(1, "LIN", "2", "3000"));
    decide(&mut r, &l, 0, "cancel", &cancel(9));
    decide(&mut r, &l, 0, "cancel", &cancel(9));
    r.order(at(0), &filled(1, "LIN", Side::Buy, "1", "1"));
    decide(&mut r, &l, 0, "cancel after one fill", &cancel(9));
    decide(&mut r, &l, 0, "cancel", &cancel(9));
    decide(&mut r, &l, 0, "cancel", &cancel(9));
    decide(&mut r, &l, 0, "buy", &buy(2, "LIN", "1", "3000"));
    decide(
        &mut r,
        &l,
        10_000,
        "t10000 cancel, window passed",
        &cancel(9),
    );
    expect!(
        r"
        buy c1: allow
        cancel: allow
        cancel: allow
        cancel after one fill: allow
        cancel: allow
          halted cancel-ratio
        cancel: allow
        buy: deny halted
        t10000 cancel, window passed: allow
        "
    );
}
