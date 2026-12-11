mod common;
mod exposure;
mod kill;
mod loss;
mod order;
mod position;
mod random;
mod stops;
mod throttle;
mod working;

use exposure::both_extremes_within_limits;
use kill::halt_reset_and_flatten;
use loss::{loss_trips_and_reset_needs_a_new_limit, missing_mark_is_an_error};
use order::{missing_reference, per_order_checks};
use position::{
    amend_counts_the_larger_until_answered, gross_per_settle_asset,
    worst_case_counts_working_orders,
};
use random::{random_streams_keep_limits_and_working, same_inputs_same_verdicts};
use stops::{held_amends_and_fires, stops_and_trails};
use throttle::{cancel_ratio_trips, rate_window};
use working::{closing_events, fills_and_amends};

expect_test::main!(
    per_order_checks,
    missing_reference,
    worst_case_counts_working_orders,
    amend_counts_the_larger_until_answered,
    gross_per_settle_asset,
    both_extremes_within_limits,
    fills_and_amends,
    closing_events,
    rate_window,
    cancel_ratio_trips,
    halt_reset_and_flatten,
    loss_trips_and_reset_needs_a_new_limit,
    missing_mark_is_an_error,
    random_streams_keep_limits_and_working,
    same_inputs_same_verdicts,
    stops_and_trails,
    held_amends_and_fires,
);
