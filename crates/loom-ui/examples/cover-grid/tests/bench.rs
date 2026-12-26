use crate::bench::{offset_at, percentile};

const FLOAT_EPSILON: f64 = 1.0e-9;

fn assert_close(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() < FLOAT_EPSILON,
        "{label}: got {actual}, expected {expected}"
    );
}

#[test]
fn bench_offset_at_sweeps_the_scroll_range() {
    assert_close(offset_at(0.0, 10.0, 1_000.0, None), 0.0, "start");
    assert_close(offset_at(5.0, 10.0, 1_000.0, None), 1_000.0, "peak");
    assert_close(offset_at(10.0, 10.0, 1_000.0, None), 0.0, "round trip");
    assert_close(
        offset_at(2.0, 10.0, 1_000.0, Some(500.0)),
        1_000.0,
        "speed peak",
    );
    assert_close(
        offset_at(3.0, 10.0, 1_000.0, Some(500.0)),
        500.0,
        "speed return",
    );
    assert_close(offset_at(1.0, 10.0, 0.0, None), 0.0, "no scroll");
    assert_close(offset_at(1.0, 0.0, 1_000.0, None), 0.0, "zero duration");
}

#[test]
fn bench_percentile_reports_expected_ranks() {
    let sorted = [1.0, 2.0, 3.0, 4.0, 100.0];
    assert_close(percentile(&sorted, 50), 3.0, "p50");
    assert_close(percentile(&sorted, 95), 100.0, "p95");
    assert_close(percentile(&sorted, 99), 100.0, "p99");
    assert_close(percentile(&[], 50), 0.0, "empty");
    assert_close(percentile(&[2.0], 50), 2.0, "single");
}
