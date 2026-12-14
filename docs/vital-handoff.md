# Vital → Rust: handoff

A new session should be able to continue from this file alone. It records the state, the rules this codebase plays
by, the bugs already paid for, and exactly what to do next.

## State as of the last session

- Workspace: `/root/workspace/honeydew` (package `flm`, the app renamed to **FL Studio Mobile** in that session;
  crate `crates/audio` = `flm-audio`).
- Vital reference tree (do not edit): `/root/workspace/vital/vital-main` — GPL-3.0, Matt Tytel, 88,407 C++ lines,
  engine `src/synthesis/` 24,952 lines. Extracted from `/sdcard/Download/DSH-Go/vital-master-src.tar.gz`.
- **Committed:** `4e1843a` (the engine + params for the morph and matrix), `ab6b8fb` (the rebrand, OTT, the engine),
  `f2d8aa2` (upstream 0.5.6). On top of `4e1843a` the worktree carries only the panel (`src/panels/inst/vital.rs`) and
  `src/params/vital.rs`'s menu test — uncommitted, green. The user's rule is that an assistant does not commit unless
  asked — ask.
- Verify before touching code:
  - `cd /root/workspace/honeydew && export PATH=$HOME/.cargo/bin:$PATH`
  - `cargo check --lib` → 0 warnings
  - `cargo test -p flm-audio --lib` → **358 passed**
  - `cargo test --lib` → **4569 passed, 1 failed**, in `ui::views::preset_picker::tests` (`indexing_a_tree…` or
    `opening_the_folders…`, whichever the phone's disk is slow for that run): storage-timing tests on a 1.1 s budget that fail on this phone, with or without this work
    (re-run alone, one of the two still trips at 1.22 s). Nothing in the rack or the params fails, and the panel
    reference round trip passes.
  - `cargo check --lib --tests` → 0 warnings.
- The phone has no usable sandbox backend: run `bash` with `danger-full-access`. Builds are slow (audio crate ~1 min,
  main crate test binary ~20 min); `target/` grows ~0.8–7 GB, delete it when disk gets tight.

## What is ported

`crates/audio/src/vital/` (module doc + per-file porting notes, 3,398 lines with tests):

| File | From | Notes |
|---|---|---|
| `fft.rs` | `src/common/fourier_transform.h` | 2048-point real FFT, JUCE interleaved packing `[DC, Nyquist, bin1.re, bin1.im…]`, inverse `1/N` |
| `wave_frame.rs` | `lookups/wave_frame.{h,cpp}` | both domains; `to_time_domain` transforms *through* `time_domain` and does not write back the spectrum; `removed_dc` uses the DC term |
| `wavetable.rs` | `lookups/wavetable.{h,cpp}` | frame stack, `clamp_frame`, `frequency_bin = clamp(ilog2(1/inc),0,10)`, `WavetableData::spectra` — a `FrameSpectrum` a frame (per-harmonic amplitude + phase direction + the DC pair), `rebuild_spectra` / `set_frame_spectrum`, and `post_process` (span scaling + cross-frame phase alignment, a port of `postProcess`) |
| `oscillator.rs` | `producers/synth_oscillator.cpp` (pitch/unison parts) | u32 fixed-point phase (`2^32` a cycle), pitch law, 11 stack tables (**lane-level** ratios), `setPhaseIncMults`, a `VoiceStack` that renders |
| `distortion.rs` | same file (distortion parts) | 6 phase distortions + windows + `setDistortionValues` laws + `futils::sin` |
| `filter.rs` | `filters/digital_svf.{h,cpp}` | coefficient law, `setupFilter` blends, `tickBasic`/`tick24`, `hardTanh` |
| `envelope.rs` | `modulators/envelope.{h,cpp}` | six stages at control rate, `kVoiceKillTime 0.05` |
| `lfo.rs` | `modulators/synth_lfo.{h,cpp}` | six sync types, delay, fade, smoothing, Catmull reads (control rate only) |
| `filter.rs` | `filters/digital_svf.{h,cpp}` + `ladder` + `diode` + `sallen_key` + `comb` + `lookups/memory.h` | the SVF, `LadderFilter`, `DiodeFilter`, `SallenKeyFilter` and `CombFilter` (`Memory` with its Catmull-Rom read); `Model` enum (eight), `OnePole` with a `Saturator` (`Pass`/`AlgebraicSat`/`Tanh`/`Clamp` — note `OnePoleFilter::tick` saturates `current_state_` too), `futils_tanh` (the rational tanh), `algebraic_sat`, `futils_tanh`, `one_pole_coefficient` (`computeOnePoleFilterCoefficient` — the ladder and diode use it, the SVF uses `svf_coefficient`), and all six `Style`s (the SVF's `process` dispatches `Shelving`→`tickBasic`, `Db24`/`DualNotchBand`→`tick_basic_24` (its second section now mixes through `blends_other`, i.e. `tickDual`), the rest→`tick`; `setup` takes the `Style` and derives the three amounts, drive and post per style, with `Shelving`'s `ratioToMidiTranspose` cutoff shift); all eight `Model`s are now real (`PhaserFilter`, `DirtyFilter`, `FormantFilter` added, `setup_with_resonance` for the formant's 4…30 bounds); the other five models are placeholders through the SVF |
| `wavetable_creator.rs` | `common/wavetable/wavetable_creator.{h,cpp}` + `wave_source.{h,cpp}` + the four modifier cpps | the component chain: `OSCILLATOR_WAVE_FRAMES` 257, `WaveSource` (`None`/`Linear`/`Frequency`), `high_res_power_scale`, `WaveWarpModifier`, `WaveFoldModifier`, `WaveWindowModifier` (five `WindowShape`s), `SlewLimitModifier`, `tween_at` keyframe picking, `WavetableCreator::{render_frame, render_all, post_render, init_predefined_waves, into_wavetable}` — the editor graph and JSON state are the only original pieces left |
| `wave_frame.rs` | — | `frequency_interpolate`: `linearFrequencyInterpolate` (√-magnitude tween, shortest-arc phase, real DC/Nyquist) |
| `spectral.rs` | `producers/spectral_morph.h` | every morph in the file: `smear`, `low_pass`, `high_pass`, `harmonic_scale`, `shepardMorph` (`shepard_frame_with`), `inharmonicScaleMorph` (`inharmonic_frame_with`), `evenOddVocodeMorph` (`vocode_frame_with`, the vocode and the form scale), `randomAmplitudeMorph` (`random_frame_with` + `RandomStages`, an xorshift seeded `0x4` where Vital has `std::mt19937`), `phaseMorph` (`phase_frame_with`), `wavetableSkewMorph` (`skew_frame_with`), plus `morph_frame` (frame → spectrum → back); eleven of the twelve (the twelfth is the passthrough), and `shepard` reads its own frame only (it is not one of the cross-frame ones — the earlier plan had that wrong), and every one has an allocation-free `_into` form beside its `Vec` one |

`crates/audio/src/vital_synth.rs` — the playable instrument (`Instrument` impl, 34 params, 8 voices, control block 64,
5-source modulation matrix with `ModSource`/`ModulationRoute`/`modulate`). The last 11 params are the morph
(`OSC_MORPH` 23, `OSC_MORPH_AMOUNT` 24) and three matrix rows (`MATRIX_SOURCE` [25, 28, 31], `MATRIX_DEST` [26, 29, 32],
`MATRIX_AMOUNT` [27, 30, 33]); `set_parameter` compares the morph pair and rebuilds the frame through
`spectral::morph_frame_with` (allocation-free: the pristine saw and a `MorphScratch` are fields), or rebuilds the routes
from the three rows. Menu laws: `morph_of(v) = round(3v)`, `source_of(v) = round(4v)`, `destination_of(v) = 1 + round(21v)`.
The defaults reproduce `DEFAULT_ROUTES` — sources sit on quarters (0.0 Amp Env, 0.25 Filter Env, 0.5 LFO), destinations on
`(index − 1) / 21` (13/21 Sustain, 6/21 Cutoff), amounts 0.5 / 0.75 / 0.5.

Rack wiring (module type **1010**, appears as "Vital"): `src/params/vital.rs` (params + display laws, `MORPHS`,
`SOURCES`, `DESTINATIONS` 22 names in engine order), `src/panels/inst/vital.rs` (6-page panel + `REFERENCE`, `matrix_row`
builds a row: text `#id`, source menu, dest menu, amount knob, ids 28/32/36 and up), `src/params/instruments.rs` (`MODULES`),
`src/audio_engine/generators.rs` (`1010 => VitalSynth::new`), `src/song/mod.rs` (`SynthKind::Vital`),
`src/ui/rack.rs` (8.5 U), `src/ui/modules_browser.rs`, `src/ui/add_channel_menu.rs`.

Docs: `docs/vital-port.md` is the module-by-module map with status; `THIRD_PARTY_NOTICES.md` has the Vital entry.

## The rules this codebase plays by (learned the hard way)

1. **A new module must touch five consistency tables**, in this order, or `cargo test` fails:
   `params::inst_tests::OVERVIEW` (id, names, param count, tabs) → `params::inst_rows::ROWS` (one line a param:
   name, default, default display text, range descriptor) → `params::step_tests::SELECTORS` (one entry a **menu**
   param, and its law must equal what the audio picks) → `panels::tests::reference` (`inst::IDS`, and the panel's
   `REFERENCE` needs a `Case` a page: `params`, `settings`, `flags`, `rows` with `.p(index)` and **exactly** the
   size rule — tabs `.h(Size::U(1.25))`, text `.w(Size::U(1.2))`, a knob inside an hstack has none) →
   `ui::modules_browser::tests` (`SPEC`, `SYNTH_IDS`, top-level order), plus `add_channel_menu`, `song::tests`,
   `rack::tests` literals.
2. **Generate table rows, do not hand-write them**: add an `#[ignore]` test that prints the literals from the
   registry (`param.name`, `param.display_text(default)`, `param.kind`), run it with `--ignored --nocapture`, paste.
3. Panels: `panel() -> Option<Panel>`, files registered in `src/panels/{fx,inst}/mod.rs` via the `modules!` macro.

## Bugs already paid for (do not re-introduce)

- `utils::toInt` must **wrap**: `trunc as i64 as i32`; Rust's `as i32` saturates and pins phases.
- `halfSinWindow`'s phase scale is `1/(2·2^32)` (`kInvPhaseMult / 2`), not `1/2^31`.
- Sync distortion is the identity at **knob 0.5** (its amount is `2^((v−0.5)·8)/16`), not at 1.0.
- Attack power runs through `−power`, so a positive knob rises *faster*; decay power positive falls *slower*.
- Envelope `Off → Kill` must keep `position = 1` (resetting it makes the tail jump back to the peak).
- A full `smear` (1.0) is **silence** in the original; `low_pass`/`high_pass` cutoffs are on a log scale, so the
  bottom of the knob is where the pass band is.
- Render in **control-rate blocks** (`CONTROL_BLOCK = 64`); rendering a whole buffer at once freezes the envelopes
  and the LFO.
- `VitalSynth` must read its block settings *before* borrowing `&mut self.voices` (borrow-split via free functions).
- **`utils::mod` is `modff`, not a positive remainder** (`src/synthesis/framework/utils.h:145-147`): it keeps the
  sign of the operand. `lfo.rs`'s `wrap` (`value % 1.0`, then `+ 1.0` when negative) is the *other* convention. They
  look like the same function and are not: `skew_frame_with` needs Vital's (its `base_value = 1 − 2·mod(…)` assumes
  the sign survives), the LFO's phase needs the positive one. Do not unify them — one of the two breaks either way.
- **The per-frame spectra cost real memory on a phone.** A `FrameSpectrum` is 1024 amplitudes (4 KB) + 1024 phase
  **angles** (4 KB — the unit-vector pair was folded into its angle, 4 B against 8 B, rebuilt with `sin_cos` on read;
  the original's only non-unit pairs come from the alignment's straight-line blend over sub-0.1 amplitudes, so
  unitising is inaudible), ~8 KB a frame: a table of 257 frames is **~2 MB**, plus 2 MB of samples — the rack player
  pays **~4 MB an instance**. If it still bites, the remaining move is building a frame's spectrum lazily when a
  cross-frame morph first reads it (the morphs then take `&mut Wavetable` and a preallocated transform); the phase
  alignment is table-global, so a lazy first build means all frames at once — a one-time hitch, not per frame.

## Next, in order

1. ~~**Morph page + Matrix page.**~~ Done: 34 params, six tabs, five tables in step, and the three tests (a morph knob
   that darkens the render and comes back, a matrix row that wobbles a destination, the panel reference round trip).
   `docs/vital-port.md` records what the pass learned.
2. **The filter model dimension.** `FILTER_MODEL` (index 34) is in: an eight-item menu whose `Ladder` and `Diode` are
   ported, plus `Analog` (`SallenKeyFilter`) and `Comb` (`CombFilter` + `Memory`). The remaining placeholders (`Dirty`,
   `Formant` + vocal-tract, `Phase`) are the
   natural next filters, one at a time — the oscillator already carries the model through `vital_synth::model()`, so
   only `filter.rs` needs the new struct each time. Two fidelity fixes came out of the diode work: the one-pole filters
   use the warped `one_pole_coefficient` (not the SVF's), and `OnePole::tick` saturates `current_state` as the original
   does — without that the diode's PASS stages diverged to NaN.

3. **`WavetableCreator` is done for the audio path.** Sources, the warp, the fold, the window, the slew, both
   interpolation modes and `init_predefined_waves` are in; the rack's player holds the 257-frame predefined table
   (the default `OSC_FRAME` 0.8 plays the pulse region, and `set_morph` rebuilds the played frame from a pristine
   copy captured per index). The editor's keyframe graph and JSON state are the only original pieces left, and they
   are off the audio path.
3. **Vital's full parameter set** (~100 params vs today's 34), and the rest of the modules: other filter styles
   (ladder, comb, vocal tract, phaser), the other LFO shapes, the voice handler's pitch/mod routing.
4. **Presets** for the module, once the parameter set settles.

## Environment gotchas

- `PATH` needs `$HOME/.cargo/bin` (rustup was installed with the rsproxy mirror).
- GitHub is unreachable from this phone; use `https://gh-proxy.com/` or the raw mirrors for anything remote.
- Output files for the user go to `/sdcard/Download/DSH-Go/`.
- **`docs/` is invisible to git twice over**: `.gitignore` line 11 has `/docs/`, and the checkout is sparse
  (`core.sparseCheckoutCone`, `docs` outside the cone). A plain `git add` silently does nothing; use
  `git add --sparse -f docs/<file>` (and `git sparse-checkout add docs` if you want it in the working set). Every
  `docs/vital-*.md` before `f2d6d31` was on disk only.
