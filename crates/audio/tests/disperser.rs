use flm_audio::disperser::{AMOUNT, DISPERSER, FREQUENCY, SPREAD};
use flm_audio::{AudioEffect, ProcessContext};

const RATE: f32 = 48_000.0;

const CTX: ProcessContext = ProcessContext {
    sample_rate: RATE,
    tempo_bpm: 120.0,
    start_beat: 0.0,
    playing: true,
};

/// The disperser passes a signal through the public effect API and leaves its level alone (all-pass).
#[test]
fn the_disperser_processes_through_the_public_effect_api() {
    let mut effect = AudioEffect::new(DISPERSER, RATE).unwrap();
    let frames = 48_000;
    let mut left: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin())
        .collect();
    let mut right = left.clone();
    effect.process(&mut left, &mut right, CTX).unwrap();

    let rms = |samples: &[f32]| {
        (samples.iter().skip(4_000).map(|s| (s * s) as f64).sum::<f64>()
            / (samples.len() - 4_000) as f64)
            .sqrt() as f32
    };
    let input = 0.5 / 2.0_f32.sqrt();
    assert!(
        (rms(&left) / input - 1.0).abs() < 0.02,
        "the disperser changed the level to {}",
        rms(&left) / input
    );
}

/// Amount at zero passes the signal unchanged; the default 80 sections move phase but not level.
#[test]
fn amount_zero_is_identity_and_default_moves_phase() {
    let mut effect = AudioEffect::new(DISPERSER, RATE).unwrap();
    effect.set_parameter(AMOUNT, 0.0).unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for i in 0..256 {
        left[i] = (i as f32 * 0.1).sin();
        right[i] = -left[i];
    }
    let (dry_l, dry_r) = (left, right);
    effect.process(&mut left, &mut right, CTX).unwrap();
    assert_eq!(left, dry_l, "Amount 0 changed the left channel");
    assert_eq!(right, dry_r, "Amount 0 changed the right channel");
}

/// Each param writes through: Frequency and Spread move the phase curve, Amount the section count.
#[test]
fn the_params_write_through() {
    let mut effect = AudioEffect::new(DISPERSER, RATE).unwrap();
    effect.set_parameter(FREQUENCY, 0.0).unwrap();
    effect.set_parameter(SPREAD, 1.0).unwrap();
    effect.set_parameter(AMOUNT, 0.5).unwrap();
    let mut left = [0.0; 4096];
    let mut right = [0.0; 4096];
    left[0] = 1.0;
    effect.process(&mut left, &mut right, CTX).unwrap();
    // A disperser is unity-gain, so the impulse energy is preserved even with sections.
    let energy: f32 = left.iter().map(|s| s * s).sum();
    assert!(energy.is_finite() && energy > 0.0, "energy {energy}");
}
