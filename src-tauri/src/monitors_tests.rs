use super::*;

#[test]
fn paused_position_freezes_creep_but_allows_seeks() {
    // Mirrors QQ Music behavior measured live: elapsedTime keeps
    // advancing while paused and snaps back on resume.
    let mut held: Option<f64> = None;
    let mut prev_raw: Option<f64> = None;
    let step = |raw, playing, prev, held: &mut Option<f64>| {
        sanitize_paused_position(Some(raw), playing, prev, held)
    };

    // Playing positions pass through.
    assert_eq!(step(71.2, true, prev_raw, &mut held), Some(71.2));
    prev_raw = Some(71.2);

    // First paused sample lands within the last playing position's
    // creep window — held at the last playing value.
    assert_eq!(step(71.8, false, prev_raw, &mut held), Some(71.2));
    prev_raw = Some(71.8);

    // Subsequent paused creep stays frozen.
    assert_eq!(step(72.9, false, prev_raw, &mut held), Some(71.2));
    prev_raw = Some(72.9);
    assert_eq!(step(73.99, false, prev_raw, &mut held), Some(71.2));
    prev_raw = Some(73.99);

    // A forward seek while paused (≥2s in one poll) is adopted.
    assert_eq!(step(100.0, false, prev_raw, &mut held), Some(100.0));
    prev_raw = Some(100.0);

    // A backward seek while paused is adopted.
    assert_eq!(step(50.0, false, prev_raw, &mut held), Some(50.0));
    prev_raw = Some(50.0);

    // Resume passes the snapped-back true position through.
    assert_eq!(step(71.0, true, prev_raw, &mut held), Some(71.0));
}

#[test]
fn paused_position_none_and_cold_start_pass_through() {
    let mut held: Option<f64> = None;
    // No history: adopt whatever arrives.
    assert_eq!(
        sanitize_paused_position(Some(30.0), false, None, &mut held),
        Some(30.0)
    );
    // None (player omitted elapsedTime) passes through as None.
    assert_eq!(
        sanitize_paused_position(None, false, Some(30.0), &mut held),
        None
    );
    assert_eq!(held, None);
}

#[test]
fn budget_alerts_dedup_per_day_and_reset_on_rollover_with_spike_cooldown() {
    let mut monitor = BudgetAndSpikeMonitor::default();
    let t0 = Instant::now();
    let empty_sessions = HashMap::new();

    // Below 80% -> no alert.
    let (alert, spikes) = monitor.check("2026-12-01", 7.5, Some(10.0), &empty_sessions, None, t0);
    assert!(alert.is_none());
    assert!(spikes.is_empty());

    // 80% warning fires once per day.
    let (alert, _) = monitor.check("2026-12-01", 8.0, Some(10.0), &empty_sessions, None, t0);
    assert_eq!(alert.as_ref().map(|a| a.level), Some("warning"));
    let (alert, _) = monitor.check("2026-12-01", 8.5, Some(10.0), &empty_sessions, None, t0);
    assert!(alert.is_none());

    // 100% exceeded fires once per day.
    let (alert, _) = monitor.check("2026-12-01", 10.2, Some(10.0), &empty_sessions, None, t0);
    assert_eq!(alert.as_ref().map(|a| a.level), Some("exceeded"));
    let (alert, _) = monitor.check("2026-12-01", 12.0, Some(10.0), &empty_sessions, None, t0);
    assert!(alert.is_none());

    // Next day resets both thresholds.
    let (alert, _) = monitor.check("2026-12-02", 8.2, Some(10.0), &empty_sessions, None, t0);
    assert_eq!(alert.as_ref().map(|a| a.level), Some("warning"));

    // Rolling 60s session spike with 5-minute cooldown.
    let s1_start = HashMap::from([("s1".to_string(), 1_000u64)]);
    let (_, spikes) = monitor.check("2026-12-02", 0.0, None, &s1_start, Some(5_000), t0);
    assert!(spikes.is_empty());

    let s1_burst = HashMap::from([("s1".to_string(), 11_000u64)]);
    let (_, spikes) = monitor.check(
        "2026-12-02",
        0.0,
        None,
        &s1_burst,
        Some(5_000),
        t0 + Duration::from_secs(60),
    );
    assert_eq!(spikes.len(), 1);
    assert_eq!(spikes[0].session_id, "s1");
    assert_eq!(spikes[0].tokens_per_min, 10_000);

    // Within 5-min cooldown -> suppressed.
    let s1_burst2 = HashMap::from([("s1".to_string(), 25_000u64)]);
    let (_, spikes) = monitor.check(
        "2026-12-02",
        0.0,
        None,
        &s1_burst2,
        Some(5_000),
        t0 + Duration::from_secs(120),
    );
    assert!(spikes.is_empty());

    // After 5-min cooldown -> fires again with fresh 60s window samples.
    let s1_baseline = HashMap::from([("s1".to_string(), 25_000u64)]);
    let (_, spikes) = monitor.check(
        "2026-12-02",
        0.0,
        None,
        &s1_baseline,
        Some(5_000),
        t0 + Duration::from_secs(361),
    );
    assert!(spikes.is_empty());
    let s1_burst3 = HashMap::from([("s1".to_string(), 35_000u64)]);
    let (_, spikes) = monitor.check(
        "2026-12-02",
        0.0,
        None,
        &s1_burst3,
        Some(5_000),
        t0 + Duration::from_secs(410),
    );
    assert_eq!(spikes.len(), 1);
}
