use time_ns::Time;
use venue::{Amount, Symbol, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    Operator(Text),
    Engine(Text),
    Loss { asset: Symbol, drop: Amount },
    CancelRatio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kill {
    Armed,
    Halted { why: Halt, since: Time },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskEvent {
    Halted { why: Halt, at: Time },
    Reset { at: Time },
}

impl Kill {
    pub(crate) fn halt(&mut self, why: Halt, at: Time, out: &mut Vec<RiskEvent>) {
        if *self == Kill::Armed {
            *self = Kill::Halted { why, since: at };
            out.push(RiskEvent::Halted { why, at });
        }
    }

    pub(crate) fn reset(&mut self, at: Time, out: &mut Vec<RiskEvent>) {
        if *self != Kill::Armed {
            *self = Kill::Armed;
            out.push(RiskEvent::Reset { at });
        }
    }
}
