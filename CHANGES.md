## Unreleased

- `venue` v0.4.0, `ledger` a16aa4f.
- Stops and trails. A stop is valued at its trigger, a buy stop that runs as
  a limit at the trigger plus its distance, and a trail at the reference, as
  a market order is. The band applies to limit orders only. A held stop
  counts as a working order for position, gross, exposure, rate and the
  cancel ratio. An amend with a price moves a stop's trigger and leaves a
  trail as it is. `OrderEvent::Triggered` changes nothing.

## Release v0.1.0

- Initial release: `Risk::decide(now, command, ledger, refs, out)` with
  per-order `Qty`, `Value` and `Band` checks, worst-case `Position`,
  `Gross` per settle asset and `Exposure` per axis, the `Rate` window,
  `Duplicate` client ids and `Overflow`. `Risk::order` tracks working
  orders from `OrderEvent`s. Kill switch `Armed`/`Halted` with
  `Operator`, `Engine`, `Loss` and `CancelRatio` halts; `open` and
  `marks` compute loss from equity at session open.
