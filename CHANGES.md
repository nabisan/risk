## Unreleased

- `venue` v0.3.1, `ledger` a7e9cec.

## Release v0.1.0

- Initial release: `Risk::decide(now, command, ledger, refs, out)` with
  per-order `Qty`, `Value` and `Band` checks, worst-case `Position`,
  `Gross` per settle asset and `Exposure` per axis, the `Rate` window,
  `Duplicate` client ids and `Overflow`. `Risk::order` tracks working
  orders from `OrderEvent`s. Kill switch `Armed`/`Halted` with
  `Operator`, `Engine`, `Loss` and `CancelRatio` halts; `open` and
  `marks` compute loss from equity at session open.
