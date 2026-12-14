# Vital → Rust, module by module

Vital (`/root/workspace/vital/vital-main`, **GPL-3.0**, the same licence as this app) is 88 407 lines of
C++ across 426 files; its synthesis engine alone (`src/synthesis/`) is 24 952 lines. This is the port's map: one row
a module, the C++ file it comes from, where it lands in Rust, and how far it has got. Every ported module keeps the
original's names, constants and order of operations so the two can be read side by side, and carries tests that pin
the behaviour the C++ has.

The target is a new instrument in `crates/audio` — a rack module like `supersaw.rs` or `minisynth.rs`, with Vital's
parameters — so the port runs inside this app rather than as a separate plugin host.

## Status

| Vital source | Rust | Status |
|---|---|---|
| `src/common/fourier_transform.h` | `vital/fft.rs` | **ported** — real FFT in JUCE's interleaved packing, `1/N` inverse; our own radix-2 instead of IPPS/JUCE/vDSP |
| `src/synthesis/lookups/wave_frame.{h,cpp}` | `vital/wave_frame.rs` | **ported** — 2048-sample frames in both domains, `PredefinedWaveFrames`' six shapes |
| `src/synthesis/lookups/wavetable.{h,cpp}` | `vital/wavetable.rs` | **ported** — frame stack, clamping, frequency bins, interpolation, and `WavetableData`'s per-frame `spectra` (`frequency_amplitudes` + `normalized_frequencies`, one `FrameSpectrum` a frame: each harmonic's amplitude and the unit vector its phase points along, plus the DC bin's own pair), filled by `set_frame_spectrum` from a transformed frame or by `rebuild_spectra` from the samples |
| `src/synthesis/lookups/lookup_table.h` | `vital/wavetable.rs` | partly — the read side; the loading side waits on `WavetableCreator` |
| `src/common/wavetable/*` (creator, modifiers) | `vital/wavetable_creator.rs` | **the component chain is in** — `WavetableCreator` owns a table of up to [`OSCILLATOR_WAVE_FRAMES`] frames and draws each from its `WaveSource`s: keyframes copied (`kNone`), time-tweened (`kTime`) or frequency-tweened (`kFrequency`, magnitudes through their square roots and the phases along the shortest arc); then `WaveWarpModifier` (horizontal/vertical `highResPowerScale`, asymmetric flags), `WaveFoldModifier` (`sin(max · boost · asin(v/max))`), `WaveWindowModifier` (edge windows, five shapes) and `SlewLimitModifier` (up/down run-rise) run in order; sources averaged, DC removed, the span normalised to 2 and the phases aligned across frames (`Wavetable::post_process`); `init_predefined_waves` builds the default six-shape table, which the rack's player holds. The spectra now store a phase **angle** per harmonic where the original stores a unit-vector pair (4 B against 8 B) — same direction, rebuilt with a `sin_cos` on read; the only non-unit pairs the original holds come from the alignment's straight-line blend, which only lands on sub-0.1 amplitudes, so unitising on read is inaudible |
| `src/synthesis/producers/synth_oscillator.cpp` (1514 lines) | `vital/oscillator.rs` + `vital/distortion.rs` | **mostly** — fixed-point phase, pitch law, 11 unison stacks, detune spread, a rendering voice stack; the six phase distortions with their windows and amount laws (`adjust_phase`, `get_phase_window`, `setDistortionValues`); the morph menu wires four of the twelve spectral morphs into the player's frame (see `spectral.rs`); still to come: FM/RM modulation inputs and the other eight morphs |
| `src/synthesis/producers/spectral_morph.h` (478) | `vital/spectral.rs` | **eleven of the twelve** (the twelfth is the passthrough the identity already is) — `smear`, `low_pass`, `high_pass`, `harmonic_scale`, `shepardMorph` (`shepard_frame_with`: the Shepard step — odd harmonics fade `1 − shift` while each even one cross-fades its amplitude and phase with the harmonic one octave below, so a full step doubles the spectrum's frequency and the timbre returns), `inharmonicScaleMorph` (`inharmonic_frame_with`: harmonic `h` moves to `max(1, mult^(log2(h)/10) · (h − 1) + 1)` and splits between its two whole neighbours, `mult = 2^(24 · amount)`), `evenOddVocodeMorph` (`vocode_frame_with`: harmonic `i` reads the same-parity pair bracketing `i · shift` and lands scaled by `shift`; `2^(−4 · amount)` for the vocode, `2^(−2 · amount)` for the form scale), `randomAmplitudeMorph` (`random_frame_with`: each harmonic is scaled by `(1 + s) · max(1 − s − s · r, 0)` from the seeded stage buffer, capped at 1024; the port's xorshift stands in for Vital's `std::mt19937`, both seeded `0x4`), `phaseMorph` (`phase_frame_with`: every harmonic keeps its amplitude and is rotated by `mod(((index − 24)² − 23²) · amount · 0.5/π)` turns, so harmonics 2 and 48 stand still and the ones far from the centre move most), and `wavetableSkewMorph` (`skew_frame_with`: each harmonic reads its amplitude and phase out of a frame picked by `(1 − |1 − mod((base_t + shift · log2(i) / kFrequencyBins) · 0.5) · 2|) · 256`, interpolated between the two it falls between) — scalar over a harmonic slice instead of Vital's packed `poly_float` buffer, plus `morph_frame`, which takes a `WaveFrame` out to its spectrum, morphs and brings it back, and `VitalSynth::set_morph`, which rebuilds the player's saw frame through it — the round trip the oscillator makes when a morph changes; the four are selectable from the panel's MORPH page through `VitalSynth::set_morph`, which copies the player's pristine saw into a scratch frame, morphs it with `morph_frame_with` and hands it to the table — no allocation, so a knob move is safe on the audio thread and repeated moves do not accumulate the round trip's rounding. **`shepard` turned out to read its own frame's spectrum only** — the first plan misread it as cross-frame — so it already speaks on the two-frame table. **The skew needs a table of many frames to move at all**: it is the frame *index* over 256 that decides which frame a harmonic borrows, so on the player's two-frame table (sine, saw) it lands on the saw itself and changes nothing — Vital's tables hold 256 frames, and `WavetableCreator` is what will give this port one. **`skew` is not a time warp**: `wavetableSkewMorph` (`spectral_morph.h:132-176`) reads each harmonic's amplitude and phase out of *another frame* of the table (`shifted_index = (1 − |base_value|) · max_frame`, with `shift_scale = log2(i) / kFrequencyBins`), so porting it needs the table's per-frame spectra — `WavetableData` carries only samples here, and that goes in with `WavetableCreator` |
| `src/synthesis/filters/digital_svf.{h,cpp}` (595) | `vital/filter.rs` | **core ported** — coefficient lookup law, `setupFilter`'s blend arithmetic, `tickBasic`/`tick24`, `hardTanh`, resonance `0.5…16` through the cube; the five other styles and the polyphonic block loops wait for the voice layer |
| `src/synthesis/filters/*` (ladder, comb, formant, vocal tract, diode, phaser) | — | after the voice layer |
| `src/synthesis/modulators/envelope.{h,cpp}` (332) | `vital/envelope.rs` | **ported** — delay/attack/hold/decay/release/kill at control rate, the power curves, the stage transitions, `kVoiceKillTime 0.05`, retrigger and the state the UI reads |
| `src/synthesis/modulators/synth_lfo.{h,cpp}` (448) | `vital/lfo.rs` | **control rate ported** — the six sync types, delay, fade-in, smoothing with `kHalfLifeRatio`, Catmull-Rom source reads, the `±1` clamp; the audio-rate path and tempo-synced offsets wait for the transport |
| `src/synthesis/modulators/{random_lfo,line_map,trigger_random}` | — | next |
| `src/synthesis/framework/*` (`poly_utils.h` — `powerScale`, `centsToRatio`, `midiNoteToFrequency`) | `vital/oscillator.rs` | the three tuning helpers |
| `src/synthesis/framework/poly_values.h` + `synth_module`'s modulation matrix | `vital_synth.rs` | **first matrix** — 5 sources (amp env, filter env, LFO, velocity, key), routes `(source, destination, amount)` summed into the destination's normalised value before its law, clamped `0…1`; three rows are parameters (`MATRIX_SOURCE` / `MATRIX_DEST` / `MATRIX_AMOUNT`, each a menu and a bipolar amount) that `set_parameter` turns back into routes, and their defaults spell out `DEFAULT_ROUTES`; Vital's full source list and its drag-and-drop matrix editor still come |
| `src/synthesis/synth_engine/sound_engine.cpp` (397) + `src/synthesis/framework/voice_handler.cpp` (897) | `vital_synth.rs` + `src/params/vital.rs` + `src/panels/inst/vital.rs` | **playable in the rack** — module type 1010, 43 params with their laws, a seven-page panel (OSC / FILTER / ENV / LFO / MORPH / MATRIX / VOICE), 8.5 U in the rack, in the browser's SYNTH group and the add-channel menu; the engine itself is the slice below — an 8-voice player over the ported modules (oscillator + unison + distortion → digital SVF ← filter envelope and LFO → amp envelope), exposed as this app's `Instrument`; the full modulation matrix, the remaining modules and Vital's parameter set still come |
| `src/synthesis/synth_engine/sound_engine.cpp` (397) + `src/common/synth_parameters.cpp` | — | last: the engine and its parameter set, wired into the rack |
| `src/interface/*`, `src/plugin/*` | — | not ported: this app has its own UI and plugin host |

## Deviations, and why

- **Scalar, not SIMD.** Vital runs four voices through `poly_float`; this port is scalar until the voice layer
  exists, then the same code becomes a 4-lane version. Arithmetic is identical, so results differ at most in float
  rounding.
- **The FFT is ours** (`vital/fft.rs`): Vital picks IPPS on Windows, Accelerate on Apple, JUCE elsewhere. The packing
  and the `1/N` inverse are JUCE's, which is the layout `WaveFrame` codes against.
- **`removedDc` takes the DC term itself** (`frequency_domain[0]`, scaled by `1/N` to a mean). Vital reads
  `frequency_domain[0].imag()`, the float beside the DC bin: zero on its IPPS backend, the Nyquist term on its JUCE
  one. The port removes the offset the method is named for.
- **No atomic table swap yet.** Vital swaps `WavetableData` into the audio thread atomically; this slice builds the
  table off the audio thread and the oscillator will borrow it, with the swap arriving when the editor does.

## Checks

`cargo test -p flm-audio --lib vital` — 48 tests, plus 10 for the player: the FFT round trip, a full-scale bin coming back as a unit cosine,
the six predefined shapes (a unit sine, odd harmonics on the square, every fourth missing on the pulse, all present
on the saw), a domain round trip per shape, normalisation, DC removal, frame clamping, the frequency-bin law, and
frame writes read back at their phases; and the oscillator's A4 = 440 Hz, the wrapping phase indexing a frame, the
stack tables from the array (lane-level ratios: Octave is 1, 1, 2, 2, 1, 1, 2, 2), a detune spread symmetric to
±50 cents, `powerScale`, a rendered quarter second crossing zero 220 times at A4, and a detuned unison staying finite
and in level; the six distortions' identity amounts, their values at known phases, finiteness over the whole knob
range, the formant window's half sine (`futils::sin`, turns not radians — a factor of four I had wrong until the
test caught it), and each amount law's ends; the filter's coefficient law, its low/high/band responses, resonance
lifting the corner while `hardTanh` keeps a driven self-oscillating loop bounded, and its gain/resonance maps; and one
end-to-end render of a unison stack through the filter; and the envelope's attack rise, its delay hold, decay to the
sustain, release from where the note was, the 50 ms kill fade, both power curves' direction, and a retrigger that
restarts the attack and releases from the new peak; and the LFO's Catmull-Rom reads, its free-running cycles, the
one-shot envelope types holding their end, the delay holding it still, the fade bringing it in, and smoothing taking
the steps out; and the player's note on/off, cutoff brightness, the LFO's route to the cutoff, unison beating and every
distortion type staying finite, and the matrix's routes; and the four spectral morphs' shapes, and the morph and matrix
pages' behaviour: the morph knob darkening the render and the saw coming back when the menu returns to no amount, the
menu laws at every item and half step (a half step rounds away from zero), a fresh player's routes being exactly
`DEFAULT_ROUTES` and staying so when each row is rewritten with its own value, a row's menus and amount writing their
route, and a row whose source is the LFO on the oscillator level wobbling a render that is steady at no amount. 63
tests under `vital`, 315 in the audio crate.

## Done: the Morph and Matrix pages

Both landed without `WavetableCreator`: `OSC_MORPH` (a menu of the four ported kinds) and `OSC_MORPH_AMOUNT` reach
`set_morph` from `set_parameter`, and three matrix rows of `(source menu, destination menu, amount)` rebuild the routes,
so the registry, the panel and the engine agree — `OVERVIEW` 34 params and six tabs, `ROWS` 34 lines, `SELECTORS` an
entry a menu (morph 3, sources 4, destinations 21), `REFERENCE` a case a page (the MATRIX rows' columns are 1.2 + 4.26 +
4.27 + 4.27 U wide at 1.73 U a row).

Two things learned while doing it:

- `set_morph` had to stop allocating before `set_parameter` could call it: the audio thread may not. The frame is now a
  field the player keeps pristine (the table holds the morphed copy), the morph runs through `MorphScratch`
  (`Transform`, its interleaved buffer, the two harmonic slices), and `spectral`'s laws have `_into` forms beside their
  `Vec`-returning ones.
- The matrix defaults are `DEFAULT_ROUTES`, so a fresh player's sound is unchanged: the source menus sit on quarters
  (`0.25` is Filter Env, `1.0` would be Key) and a destination value is `(index − 1) / 21`.

## What is left (scope set by the operator)

**Out of scope, decided 2026-12-14:** Vital's effects (`src/synthesis/effects/` + the nine-`Effect` chain in
`modules/`) and the module's presets are not part of this port. Honeydew already has its own effects; Vital's effect
chain and preset bank are skipped on purpose.

The port's remaining work, in the order it will be picked up. The order follows the code's shape, not just the
sound: each new **parameter** has to be threaded through six tables (`vital_synth::PARAMS`/`DEFAULTS`, the spec table,
`inst_rows::ROWS`, `step_tests::SELECTORS`, `inst_tests::OVERVIEW`, and the panel plus its `REFERENCE` transcription)
and added to the matrix's destination menu, so parameters are added in **batches**, and everything that needs no new
parameter goes in between.

1. ~~The spectral morphs.~~ Done — all eleven are ported.
2. ~~`WavetableCreator` (audio path).~~ Done — the 257-frame predefined table feeds the rack.
3. ~~Filter models `Ladder`, `Diode`, `Analog`, `Comb`.~~ Done, with `Memory`'s Catmull-Rom delay.
4. ~~The four filter styles.~~ Done — `Style` is six (`NotchPassSwap`, `DualNotchBand`, `BandPeakNotch`,
   `Shelving` added), the SVF and the ladder carry them, and the slope menu reads all six. The param table rows and the
   `SELECTORS` law went from two items to six with no new parameter.
5. ~~Parameter batch A — modulation sources: the LFO's waveform menu, the unison detune power and stack style.~~ Done
   — `LFO_WAVE` (6 shapes: `WaveShape::{Sine, Triangle, Square, Saw, Ramp, Random}`), `OSC_DETUNE_POWER` (the
   `kDetunePower` power curve in `set_phase_inc_mults`) and `OSC_STACK_STYLE` (the 11 `StackStyle`s), 38 parameters in
   all; the panel's OSC page now carries 8 controls and the LFO page 4.
6. ~~Parameter batch B — playability: `portamento`, `pitch bend` and `transpose`.~~ Done — `PORTAMENTO` (`time_seconds`
   law), `PITCH_BEND` (bipolar, ±2 semitones) and `TRANSPOSE` (−24…+24 semitones), 41 parameters; the note path gains
   a per-voice linear glide (`glide_from`/`glide_time`/`glide_elapsed`, `glide_note`) and the block refills the unison
   increments in place (`oscillator::fill_phase_inc_mults`, no allocation) when the pitch moves. The panel gains a
   seventh page, VOICE.
7. ~~Parameter details — `LFO_SYNC` (the six `SyncType`s on the LFO menu) and `KEYTRACK` (the cutoff follows the key,
   a semitone a note step at full).~~ Done — 45 parameters; the panel's VOICE page now carries seven controls (49, 50).
   ~~Still open in this line: the audio-rate LFO route.~~ Done — `LFO_AUDIO_RATE` (a toggle, 47 parameters): the
   digital SVF's cutoff modulation is re-evaluated per sample from the LFO source (`lfo::catmull` at the block's phase
   plus `i · frequency / sample_rate`), where the other models keep the block-rate modulation. A partial path: Vital
   switches the LFO to audio rate for every destination that needs it.
8. ~~FM/RM, the modulator oscillator.~~ Done — a second phase accumulator per voice (the carrier's table read at
   `FM_RATIO`, `0.5 · 16^v`) now feeds the FM phase offset and the RM window, replacing the self-modulation's previous
   sample; Vital's `first_mod_oscillator_` is a whole other oscillator (its own params and frame knob), so the port's
   modulator is the ratio-driven stand-in. 46 parameters; VOICE page eight controls.
9. ~~Parameter batch C — FM/RM.~~ Partly done — `FM_AMOUNT` and `RM_AMOUNT` are in (43 parameters), but as
   **self-modulation**: the modulator is the oscillator's own previous sample (feedback FM, ring-mod by the previous
   sample), where Vital's `kFmOscillatorA/B` / `kRmOscillatorA/B` take a second oscillator or a sample as the
   modulation buffer. The formulas are the original's (`toInt(mod · amount² · kFmPhaseMult) · 48` added to the phase,
   the `rmWindow` interpolation `1 + (mod − 1) · amount²`), the modulator is the deviation. The audio-rate LFO route
   is not done.
8. **`Formant` filter** — `formant_filter` + `formant_manager` (the vowel tables), the one model that needs new data
   rather than new arithmetic — done, with `Dirty` and `Phase`; all eight filter models are real.
9. ~~The modulation matrix editor.~~ Done as far as the panel framework allows — each row is now an `XyPad` whose X
   picks the source and Y the destination (the drag editor, `xy_pad(id, MATRIX_SOURCE[r], MATRIX_DEST[r])`), with the
   amount still a knob; the `set_routes`/`routes_from_params` mechanism underneath is unchanged. Vital's full grid
   (drag between a source row and a destination column to connect, with the amount on the wire) needs a bespoke widget
   the panel framework does not have.
10. ~~The Wavetable editor UI.~~ Partly done — the JSON state is in (`WavetableCreator::state_to_json` / `json_to_state`:
   sources' keyframes carry their time-domain samples and spectrum as `f32::to_bits` (so the round-trip is bit-exact
   through JSON's `f64` numbers), modifiers their keyframes and flags; `serde_json` added to `flm-audio`). What remains
   is the keyframe graph itself (a drag widget the panel framework does not have) and the audio-file import
   (`initFromAudioFile`, whose `FileSource` pitch detection is a separate port).

The first three steps need no new parameter at all; steps 5–7 are the three parameter batches and should each land as
one commit through the six tables; steps 8–10 are self-contained, large, and last.


