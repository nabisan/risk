use expect_test::expect;
use risk::{Halt, Risk};
use venue::Side;

use crate::common::{at, buy, cancel, config, decide, events, hold, ledger, reduce, sell, text};

pub(crate) fn halt_reset_and_flatten() {
    let mut l = ledger();
    hold(&mut l, "e1", "PERP", Side::Buy, "1000", "50000");
    let mut r = Risk::new(config());
    let mut out = Vec::new();
    println!("halt operator");
    r.halt(at(0), Halt::Operator(text("desk")), &mut out);
    events(&out);
    println!("halt engine while halted");
    r.halt(at(0), Halt::Engine(text("recon")), &mut out);
    events(&out);
    decide(&mut r, &l, 0, "buy 10 PERP", &buy(1, "PERP", "10", "50000"));
    decide(
        &mut r,
        &l,
        0,
        "sell 10 PERP",
        &sell(2, "PERP", "10", "50000"),
    );
    decide(&mut r, &l, 0, "cancel", &cancel(1));
    decide(
        &mut r,
        &l,
        0,
        "reduce sell 600",
        &reduce(3, "PERP", Side::Sell, "600", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "reduce sell 500",
        &reduce(4, "PERP", Side::Sell, "500", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "reduce sell 400",
        &reduce(5, "PERP", Side::Sell, "400", "50000"),
    );
    decide(
        &mut r,
        &l,
        0,
        "reduce buy 10",
        &reduce(6, "PERP", Side::Buy, "10", "50000"),
    );
    println!("reset");
    r.reset(at(0), &mut out);
    events(&out);
    println!("reset while armed");
    r.reset(at(0), &mut out);
    events(&out);
    decide(&mut r, &l, 0, "buy 10 PERP", &buy(7, "PERP", "10", "50000"));
    expect!(
        r"
        halt operator
          halted operator desk
        halt engine while halted
        buy 10 PERP: deny halted
        sell 10 PERP: deny halted
        cancel: allow
        reduce sell 600: allow
        reduce sell 500: deny halted
        reduce sell 400: allow
        reduce buy 10: deny halted
        reset
          reset
        reset while armed
        buy 10 PERP: allow
        "
    );
}
