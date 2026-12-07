// Sample -> wavetable conversion for the Vital port (standalone, JUCE-free).
#pragma once

#include <vector>

namespace vital { class Wavetable; }

namespace vt {

struct WavetableData {
  int frame_size = 2048;
  int frame_count = 0;
  float detected_hz = 0.0f;
  std::vector<float> samples;  // frame_count * frame_size
};

// A hand-drawn stroke: x in [0,1) is the cycle position, y in [-1,1] the amplitude.
struct StrokePoint { float x; float y; };

struct DrawOptions {
  int harmonics = 48;    // keep harmonics below this index (anti-alias)
  float smooth = 0.3f;   // 0 = raw stroke, 1 = heavy smoothing
  bool limit = true;     // apply the harmonic limit
};

// Interpolate a stroke into one 2048-point frame (wrap-around, smoothed, limited).
bool from_stroke(const std::vector<StrokePoint>& stroke, const DrawOptions& options,
                 WavetableData* out);

// Normalized autocorrelation over a windowed slice; false if silent/unclear.
bool detect_pitch(const float* x, int n, int rate, float* hz);

// One cycle at the detected pitch, resampled to 2048.
bool single_cycle(const float* x, int n, int rate, WavetableData* out);

// Up to `frames` cycles taken across the sample, resampled to 2048 each.
bool pitch_splice(const float* x, int n, int rate, int frames, WavetableData* out);

// Write the frames into a Vital Wavetable (table must outlive the call).
bool install(const WavetableData& data, vital::Wavetable* table);

}  // namespace vt
