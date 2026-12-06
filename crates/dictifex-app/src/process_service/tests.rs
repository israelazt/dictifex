use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use dictifex_dsp::loudness::Loudness;

use super::*;

const RATE: u32 = 48_000;

fn output(len: usize) -> ChainOutput {
    let loudness = Loudness {
        integrated_lufs: -16.0,
        true_peak_db: -1.5,
        sample_peak_db: -2.0,
    };
    ChainOutput {
        samples: vec![0.25; len],
        before: loudness,
        after: loudness,
        gain_capped: false,
    }
}

#[test]
fn the_result_carries_the_gains_that_make_both_versions_equally_loud() {
    let mut chain = output(100);
    chain.before = Loudness {
        integrated_lufs: -44.0,
        true_peak_db: -25.0,
        sample_peak_db: -26.0,
    };
    let result = clean_result(chain, None);
    assert_eq!(
        (result.original_gain_db, result.clean_gain_db),
        (25.0, -3.0)
    );
}

#[test]
fn the_distance_between_the_voice_and_the_noise_does_not_depend_on_the_volume() {
    let original: Vec<f32> = (0..1000)
        .map(|i| if i < 400 { 0.001 } else { 0.2 })
        .collect();
    let mut chain = output(1000);
    chain.samples = original.iter().map(|x| x * 0.5).collect();
    chain.before.integrated_lufs = -16.0;
    chain.after.integrated_lufs = -16.0 - 6.0206;
    let range = SampleRange { start: 0, end: 400 };
    let distance = noise_distance(&original, &chain, range).unwrap();
    assert!(
        (distance.before_db - distance.after_db).abs() < 0.01,
        "{distance:?}"
    );
    assert!(noise_distance(
        &original,
        &chain,
        SampleRange {
            start: 2000,
            end: 3000
        }
    )
    .is_none());
    chain.after.integrated_lufs = f32::NEG_INFINITY;
    assert!(noise_distance(&original, &chain, range).is_none());
}

/// A chain that answers at once and counts how many times it ran.
fn counting(runs: &Arc<AtomicUsize>) -> ChainFn {
    let runs = Arc::clone(runs);
    Arc::new(move |samples, _, _, _, report, _| {
        runs.fetch_add(1, Ordering::Relaxed);
        report(1.0);
        Ok(output(samples.len()))
    })
}

fn settings() -> ProcessSettings {
    ProcessSettings {
        noise: NoiseChoice::Medio,
        echo: EchoChoice::No,
        character: CharacterChoice::Natural,
        volume: VolumeChoice::VozEnOff,
    }
}

/// 2 s of silence, then 2 s of a tone: a take with a noise sample.
fn take_with_silence() -> Audio {
    let mut samples = vec![0.0001_f32; RATE as usize * 2];
    samples.extend((0..RATE as usize * 2).map(|i| 0.3 * (i as f32 * 0.13).sin()));
    Audio::new(RATE, samples)
}

/// Polls until `done` says so or ten seconds pass; returns every event seen.
fn poll_until(
    service: &mut ProcessService,
    now: u64,
    done: impl Fn(&[AppEvent]) -> bool,
) -> Vec<AppEvent> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while !done(&seen) && started.elapsed() < Duration::from_secs(10) {
        seen.extend(service.poll(now));
        std::thread::yield_now();
    }
    seen
}

fn is_done(events: &[AppEvent]) -> bool {
    events.iter().any(|e| matches!(e, AppEvent::ProcessDone(_)))
}

#[test]
fn two_changes_within_150_ms_start_one_calculation() {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut service = ProcessService::new(counting(&runs));
    service.open(take_with_silence());
    service.request(settings(), 0);
    service.request(settings(), 100);
    assert!(service.poll(200).is_empty() && service.is_busy());
    assert_eq!(service.next_deadline(), Some(250));
    let events = poll_until(&mut service, 250, is_done);
    assert!(is_done(&events));
    assert_eq!(runs.load(Ordering::Relaxed), 1);
    assert!(!service.is_busy());
}

#[test]
fn a_calculation_that_ends_before_300_ms_reports_no_progress() {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut service = ProcessService::new(counting(&runs));
    service.open(take_with_silence());
    service.request_now(settings(), 0);
    let events = poll_until(&mut service, 0, is_done);
    assert!(!events
        .iter()
        .any(|e| matches!(e, AppEvent::ProcessProgress(_))));
}

/// A chain that reports 42 % and then waits until the test lets it go.
fn slow() -> (ChainFn, Receiver<()>, std::sync::mpsc::SyncSender<()>) {
    let (reached_tx, reached_rx) = sync_channel(1);
    let (release_tx, release_rx) = sync_channel::<()>(1);
    let release_rx = Mutex::new(release_rx);
    let run: ChainFn = Arc::new(move |samples, _, _, _, report, _| {
        report(0.42);
        let _ = reached_tx.send(());
        let _ = release_rx.lock().map(|r| r.recv());
        Ok(output(samples.len()))
    });
    (run, reached_rx, release_tx)
}

#[test]
fn a_slow_calculation_reports_its_progress_after_300_ms_in_steps_of_one_percent() {
    let (run, reached, release) = slow();
    let mut service = ProcessService::new(run);
    service.open(take_with_silence());
    service.request_now(settings(), 0);
    service.poll(0);
    reached.recv().unwrap();
    assert!(service.poll(100).is_empty());
    assert_eq!(service.poll(400), vec![AppEvent::ProcessProgress(0.42)]);
    assert!(service.poll(401).is_empty());
    release.send(()).unwrap();
    assert!(is_done(&poll_until(&mut service, 500, is_done)));
}

#[test]
fn a_take_without_silence_cannot_remove_noise_and_the_chain_is_told_so() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let run: ChainFn = Arc::new(move |samples, _, chain, sample, _, _| {
        log.lock()
            .unwrap()
            .push((chain.noise, sample.map(<[f32]>::len)));
        Ok(output(samples.len()))
    });
    let mut service = ProcessService::new(run);
    service.open(Audio::new(RATE, vec![0.3; RATE as usize * 3]));
    assert!(!service.noise_available() && service.noise_range().is_none());
    assert_eq!(service.effective(settings()).noise, NoiseChoice::No);
    service.request_now(settings(), 0);
    poll_until(&mut service, 0, is_done);
    assert_eq!(*seen.lock().unwrap(), vec![(None, None)]);
}

#[test]
fn a_take_with_silence_gives_the_chain_its_noise_sample() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let run: ChainFn = Arc::new(move |samples, _, chain, sample, _, _| {
        log.lock()
            .unwrap()
            .push((chain.noise, sample.map(<[f32]>::len)));
        Ok(output(samples.len()))
    });
    let mut service = ProcessService::new(run);
    service.open(take_with_silence());
    let range = service.noise_range().unwrap();
    assert_eq!(range.start, 0);
    service.request_now(settings(), 0);
    poll_until(&mut service, 0, is_done);
    assert_eq!(
        *seen.lock().unwrap(),
        vec![(Some(NoiseLevel::Medio), Some(range.len()))]
    );
}

#[test]
fn a_new_calculation_cancels_the_one_in_progress_and_only_the_new_one_answers() {
    let (cancelled_tx, cancelled_rx) = sync_channel(1);
    let (reached_tx, reached_rx) = sync_channel(1);
    let first = Arc::new(AtomicBool::new(true));
    let run: ChainFn = Arc::new(move |samples, _, _, _, _, cancel| {
        if first.swap(false, Ordering::Relaxed) {
            let _ = reached_tx.send(());
            while !cancel.load(Ordering::Relaxed) {
                std::thread::yield_now();
            }
            let _ = cancelled_tx.send(());
            return Err(CANCELLED.to_string());
        }
        Ok(output(samples.len()))
    });
    let mut service = ProcessService::new(run);
    service.open(take_with_silence());
    service.request_now(settings(), 0);
    service.poll(0);
    reached_rx.recv().unwrap();
    service.request_now(
        ProcessSettings {
            volume: VolumeChoice::Video,
            ..settings()
        },
        10,
    );
    let events = poll_until(&mut service, 10, is_done);
    cancelled_rx.recv().unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, AppEvent::ProcessDone(_)))
            .count(),
        1
    );
}

#[test]
fn a_failure_of_the_chain_is_reported() {
    let run: ChainFn = Arc::new(|_, _, _, _, _, _| Err("sin memoria".to_string()));
    let mut service = ProcessService::new(run);
    service.open(take_with_silence());
    service.request_now(settings(), 0);
    let events = poll_until(&mut service, 0, |e| !e.is_empty());
    assert_eq!(
        events,
        vec![AppEvent::ProcessFailed("sin memoria".to_string())]
    );
}

#[test]
fn opening_another_take_drops_what_was_waiting() {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut service = ProcessService::new(counting(&runs));
    service.open(take_with_silence());
    service.request(settings(), 0);
    service.open(take_with_silence());
    assert!(!service.is_busy());
    assert!(service.poll(1000).is_empty());
    assert_eq!(runs.load(Ordering::Relaxed), 0);
}
