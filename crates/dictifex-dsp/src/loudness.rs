//! Integrated loudness (LUFS) and peaks, measured with the `ebur128` crate
//! (ITU-R BS.1770-4 / EBU R128) on mono audio.

use ebur128::{EbuR128, Mode};

use crate::level::db;

/// What one measurement reports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Integrated loudness in LUFS; `-inf` when the audio is silent or too short to gate.
    pub integrated_lufs: f32,
    /// True peak in dBTP (intersample peaks included).
    pub true_peak_db: f32,
    /// Highest absolute sample in dBFS.
    pub sample_peak_db: f32,
}

/// Measures mono `samples` at `rate` Hz.
pub fn measure(samples: &[f32], rate: u32) -> Result<Loudness, String> {
    let mut meter = EbuR128::new(1, rate, Mode::I | Mode::TRUE_PEAK | Mode::SAMPLE_PEAK)
        .map_err(|e| format!("ebur128 no pudo iniciarse: {e}"))?;
    meter
        .add_frames_f32(samples)
        .map_err(|e| format!("ebur128 no pudo medir: {e}"))?;
    let integrated = meter
        .loudness_global()
        .map_err(|e| format!("ebur128 no pudo dar la sonoridad: {e}"))?;
    let true_peak = meter
        .true_peak(0)
        .map_err(|e| format!("ebur128 no pudo dar el pico verdadero: {e}"))?;
    let sample_peak = meter
        .sample_peak(0)
        .map_err(|e| format!("ebur128 no pudo dar el pico: {e}"))?;
    Ok(Loudness {
        integrated_lufs: integrated as f32,
        true_peak_db: db(true_peak as f32),
        sample_peak_db: db(sample_peak as f32),
    })
}

/// The integrated loudness alone, in LUFS: two and a half times cheaper than [`measure`].
pub fn integrated_lufs(samples: &[f32], rate: u32) -> Result<f32, String> {
    let mut meter =
        EbuR128::new(1, rate, Mode::I).map_err(|e| format!("ebur128 no pudo iniciarse: {e}"))?;
    meter
        .add_frames_f32(samples)
        .map_err(|e| format!("ebur128 no pudo medir: {e}"))?;
    meter
        .loudness_global()
        .map(|lufs| lufs as f32)
        .map_err(|e| format!("ebur128 no pudo dar la sonoridad: {e}"))
}

/// The integrated loudness (LUFS) and the sample peak (dBFS), without the true peak, which is
/// what makes [`measure`] slow.
pub fn levels(samples: &[f32], rate: u32) -> Result<(f32, f32), String> {
    let mut meter = EbuR128::new(1, rate, Mode::I | Mode::SAMPLE_PEAK)
        .map_err(|e| format!("ebur128 no pudo iniciarse: {e}"))?;
    meter
        .add_frames_f32(samples)
        .map_err(|e| format!("ebur128 no pudo medir: {e}"))?;
    let lufs = meter
        .loudness_global()
        .map_err(|e| format!("ebur128 no pudo dar la sonoridad: {e}"))?;
    let peak = meter
        .sample_peak(0)
        .map_err(|e| format!("ebur128 no pudo dar el pico: {e}"))?;
    Ok((lufs as f32, db(peak as f32)))
}

/// The true peak alone, in dBTP: cheaper than [`measure`] when the loudness is not needed.
pub fn true_peak_db(samples: &[f32], rate: u32) -> Result<f32, String> {
    let mut meter = EbuR128::new(1, rate, Mode::TRUE_PEAK)
        .map_err(|e| format!("ebur128 no pudo iniciarse: {e}"))?;
    meter
        .add_frames_f32(samples)
        .map_err(|e| format!("ebur128 no pudo medir: {e}"))?;
    let peak = meter
        .true_peak(0)
        .map_err(|e| format!("ebur128 no pudo dar el pico verdadero: {e}"))?;
    Ok(db(peak as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::sine;

    #[test]
    fn a_mono_sine_at_minus_23_dbfs_peak_measures_minus_26_lufs() {
        let amp = 10f32.powf(-23.0 / 20.0);
        let m = measure(&sine(48_000, 1000.0, amp, 5.0), 48_000).unwrap();
        assert!((m.integrated_lufs + 26.0).abs() < 0.1, "{m:?}");
        assert!((m.sample_peak_db + 23.0).abs() < 0.1, "{m:?}");
    }

    #[test]
    fn the_cheaper_measures_agree_with_the_whole_one() {
        let audio = sine(48_000, 440.0, 0.3, 3.0);
        let whole = measure(&audio, 48_000).unwrap();
        assert_eq!(
            integrated_lufs(&audio, 48_000).unwrap(),
            whole.integrated_lufs
        );
        assert_eq!(
            levels(&audio, 48_000).unwrap(),
            (whole.integrated_lufs, whole.sample_peak_db)
        );
    }

    #[test]
    fn the_true_peak_of_a_full_scale_12_khz_sine_is_about_zero() {
        let m = measure(&sine(48_000, 12_000.0, 1.0, 2.0), 48_000).unwrap();
        assert!(m.true_peak_db.abs() < 0.5, "{m:?}");
    }

    #[test]
    fn the_true_peak_alone_equals_the_one_of_the_full_measure() {
        let tone = sine(48_000, 12_000.0, 0.8, 1.0);
        let full = measure(&tone, 48_000).unwrap().true_peak_db;
        assert_eq!(true_peak_db(&tone, 48_000).unwrap(), full);
    }

    #[test]
    fn silence_has_no_loudness() {
        let m = measure(&[0.0; 48_000], 48_000).unwrap();
        assert_eq!(m.integrated_lufs, f32::NEG_INFINITY);
    }
}
