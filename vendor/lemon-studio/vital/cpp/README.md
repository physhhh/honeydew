# Vital DSP core (vendored)

The synthesis engine of [Vital](https://github.com/mtytel/vital) by Matt Tytel, GPL-3.0, taken from
commit 636ca0e. Only the JUCE-free engine is vendored:

- `src/synthesis/**` — oscillators, filters, envelopes, LFOs, modulation, voice handling, the engine.
- `src/common/{synth_constants,synth_parameters,synth_types,line_generator}` — parameter metadata and helpers.
- `src/interface/look_and_feel/synth_strings.h` — display-name tables only.
- `third_party/kissfft`, `third_party/json` — its FFT and JSON headers.

Local changes, all mechanical:

- `stub/JuceHeader.h` stands in for JUCE's umbrella header (std includes, `JUCE_LEAK_DETECTOR`,
  `String`/`Base64`/`MemoryOutputStream`/`FloatVectorOperations` shims used by sample save/load).
- `stub/tuning.h` replaces the JUCE-backed tuning table with equal temperament.
- `vital_wrapper.{h,cpp}` is ours: the C ABI (`vital_create`, `vital_render_planar`, ...).
- `vital_wt.{h,cpp}` is ours: sample -> wavetable and hand-drawn stroke -> wavetable.
- `build.rs` forces `futils.h`, `memory.h`, `envelope.h`, `chorus_module.h` into every unit because
  upstream relies on its unity build for those includes.

Effects (`src/synthesis/effects/**`) are compiled only because the upstream engine references them; this
plugin does not expose them (no Effects view, effects bypassed).
