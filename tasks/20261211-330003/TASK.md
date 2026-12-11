# Stops and trails in the gate

- STATUS: CLOSED
- PRIORITY: 80

venue v0.4.0 adds `OrderKind::Stop` and `Trail` and `OrderEvent::Triggered`
(its task 20261206-280004).

A stop is valued at its trigger; a buy stop that runs as a limit, at the
trigger plus its distance. A trail is valued at the reference, as a market
order is. The band stays for limit orders only: a trigger is meant to be away
from the price. A held stop is a working order for every other check.
`Triggered` changes nothing in the gate's books, so a fired stop keeps the
value it was allowed with.

tests/risk/stops.rs holds the two transcripts; the 15 earlier ones are
unchanged.
