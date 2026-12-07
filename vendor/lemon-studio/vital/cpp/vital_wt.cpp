// Sample -> wavetable conversion for the Vital port. No JUCE, no audio I/O here:
// the caller supplies mono float samples and the Wavetable to fill.
#include "vital_wt.h"

#include <algorithm>
#include <cmath>
#include <cstring>

#include "wave_frame.h"
#include "wavetable.h"

namespace vt {

namespace {
constexpr int kFrameSize = 2048;

float slice_rms(const float* x, int n) {
  double sum = 0.0;
  for (int i = 0; i < n; ++i) sum += double(x[i]) * x[i];
  return n > 0 ? float(std::sqrt(sum / n)) : 0.0f;
}

void remove_dc(float* x, int n) {
  double sum = 0.0;
  for (int i = 0; i < n; ++i) sum += x[i];
  float mean = n > 0 ? float(sum / n) : 0.0f;
  for (int i = 0; i < n; ++i) x[i] -= mean;
}

void normalize(float* x, int n) {
  float peak = 0.0f;
  for (int i = 0; i < n; ++i) peak = std::max(peak, std::fabs(x[i]));
  if (peak > 1e-6f) {
    for (int i = 0; i < n; ++i) x[i] *= 0.98f / peak;
  }
}

// Linear resample of `count` input samples (one period) into the frame.
void resample_period(const float* src, float period, int available, float* out) {
  for (int i = 0; i < kFrameSize; ++i) {
    float pos = period * i / kFrameSize;
    int a = int(pos);
    int b = (a + 1) % available;
    float t = pos - a;
    out[i] = src[a] * (1.0f - t) + src[b] * t;
  }
}

int find_zero_crossing(const float* x, int n, int from, int period);

// Average several consecutive aligned periods: synchronous averaging kills noise
// and gives a cleaner single-cycle frame than taking just one period.
void accumulate_cycles(const float* x, int n, int start, float period, int cycles, float* out) {
  std::fill(out, out + kFrameSize, 0.0f);
  std::vector<float> tmp(kFrameSize);
  int pos = start;
  int used = 0;
  for (int c = 0; c < cycles; ++c) {
    const int available = std::min(4 * int(period) + 8, n - pos);
    if (available < int(period) + 2) break;
    resample_period(x + pos, period, available, tmp.data());
    for (int i = 0; i < kFrameSize; ++i) out[i] += tmp[i];
    ++used;
    int next = find_zero_crossing(x, n, pos + int(period) - 2, int(period));
    if (next <= pos) break;
    pos = next;
  }
  if (used > 0) {
    for (int i = 0; i < kFrameSize; ++i) out[i] /= float(used);
  }
}

int find_zero_crossing(const float* x, int n, int from, int period) {
  int limit = std::min(n - period - 1, from + period * 2);
  for (int i = std::max(from, 1); i < limit; ++i) {
    if (x[i - 1] <= 0.0f && x[i] > 0.0f) return i;
  }
  return std::max(from, 0);
}
}  // namespace

bool detect_pitch(const float* x, int n, int rate, float* hz) {
  if (x == nullptr || n < 256 || rate <= 0) return false;
  const int window = std::min(n, 8192);
  const float rms = slice_rms(x, window);
  if (rms < 1e-4f) return false;

  const int min_lag = std::max(2, rate / 2000);
  const int max_lag = std::min(window / 2, rate / 40);
  if (max_lag <= min_lag) return false;

  double best = -1.0;
  int best_lag = min_lag;
  std::vector<double> corr(max_lag + 1, 0.0);
  for (int lag = min_lag; lag <= max_lag; ++lag) {
    double sum = 0.0;
    for (int i = 0; i < window - lag; ++i) sum += double(x[i]) * x[i + lag];
    corr[lag] = sum / (window - lag);
    if (corr[lag] > best) {
      best = corr[lag];
      best_lag = lag;
    }
  }
  double best_energy = 0.0;
  for (int i = 0; i < window; ++i) best_energy += double(x[i]) * x[i];
  best_energy /= window;
  if (best_energy <= 1e-12 || best / best_energy < 0.3) return false;

  // Parabolic refinement around the best integer lag.
  double refined = best_lag;
  if (best_lag > min_lag && best_lag < max_lag) {
    double y0 = corr[best_lag - 1], y1 = corr[best_lag], y2 = corr[best_lag + 1];
    double denom = y0 - 2.0 * y1 + y2;
    if (std::fabs(denom) > 1e-12) refined = best_lag + 0.5 * (y0 - y2) / denom;
  }
  *hz = float(rate / refined);
  return *hz >= 20.0f && *hz <= 4000.0f;
}

bool single_cycle(const float* x, int n, int rate, WavetableData* out) {
  float hz = 0.0f;
  if (!detect_pitch(x, n, rate, &hz)) return false;
  const float period = rate / hz;
  const int window = std::min(n, 8192);
  const int start = find_zero_crossing(x, window, std::max(0, window / 2), int(period));
  const int available = std::min(4 * int(period) + 8, n - start);
  if (available < int(period) + 2) return false;

  out->frame_size = kFrameSize;
  out->frame_count = 1;
  out->detected_hz = hz;
  out->samples.assign(kFrameSize, 0.0f);
  accumulate_cycles(x, window, start, period, 8, out->samples.data());
  remove_dc(out->samples.data(), kFrameSize);
  normalize(out->samples.data(), kFrameSize);
  return true;
}

bool pitch_splice(const float* x, int n, int rate, int frames, WavetableData* out) {
  if (frames < 1) frames = 1;
  if (frames > 64) frames = 64;
  const int span = std::min(n, rate * 10);  // analyze at most 10 s
  if (span < 2048) return false;

  float hz = 0.0f;
  if (!detect_pitch(x, span, rate, &hz)) return false;
  const float period = rate / hz;
  if (period < 2.0f || period > span) return false;

  out->frame_size = kFrameSize;
  out->frame_count = frames;
  out->detected_hz = hz;
  out->samples.assign(size_t(kFrameSize) * frames, 0.0f);

  for (int f = 0; f < frames; ++f) {
    float pos = float(span - period - 4) * f / std::max(1, frames - 1);
    int start = int(pos);
    start = find_zero_crossing(x, span, start, int(period));
    const int available = std::min(4 * int(period) + 8, span - start);
    if (available < int(period) + 2) return false;
    float* frame = out->samples.data() + size_t(f) * kFrameSize;
    accumulate_cycles(x, span, start, period, 4, frame);
    remove_dc(frame, kFrameSize);
    normalize(frame, kFrameSize);
  }
  return true;
}

bool from_stroke(const std::vector<StrokePoint>& stroke, const DrawOptions& options,
                 WavetableData* out) {
  if (stroke.size() < 2 || out == nullptr) return false;

  std::vector<StrokePoint> pts = stroke;
  std::sort(pts.begin(), pts.end(), [](const StrokePoint& a, const StrokePoint& b) { return a.x < b.x; });
  for (auto& p : pts) {
    p.x = std::min(0.999999f, std::max(0.0f, p.x));
    p.y = std::min(1.0f, std::max(-1.0f, p.y));
  }

  out->frame_size = kFrameSize;
  out->frame_count = 1;
  out->detected_hz = 0.0f;
  out->samples.assign(kFrameSize, 0.0f);

  // Linear interpolation through the stroke points, wrapping the last point back to the first.
  size_t seg = 0;
  for (int i = 0; i < kFrameSize; ++i) {
    float x = float(i) / kFrameSize;
    while (seg + 1 < pts.size() && pts[seg + 1].x < x) ++seg;
    float x0 = pts[seg].x;
    float y0 = pts[seg].y;
    float x1, y1;
    if (seg + 1 < pts.size()) {
      x1 = pts[seg + 1].x;
      y1 = pts[seg + 1].y;
    } else {
      x1 = pts[0].x + 1.0f;
      y1 = pts[0].y;
    }
    float t = (x >= x0 && x1 > x0) ? (x - x0) / (x1 - x0) : 0.0f;
    t = std::min(1.0f, std::max(0.0f, t));
    out->samples[i] = y0 * (1.0f - t) + y1 * t;
  }

  // Circular smoothing: radius scales with the option (0 disables).
  int radius = int(std::min(1.0f, std::max(0.0f, options.smooth)) * 24.0f);
  if (radius > 0) {
    std::vector<float> tmp(kFrameSize);
    for (int i = 0; i < kFrameSize; ++i) {
      float sum = 0.0f;
      for (int d = -radius; d <= radius; ++d) sum += out->samples[(i + d + kFrameSize) % kFrameSize];
      tmp[i] = sum / float(2 * radius + 1);
    }
    out->samples.swap(tmp);
  }

  // Harmonic limit through Vital's own FFT so the wavetable does not alias at high notes.
  if (options.limit) {
    vital::WaveFrame frame;
    frame.loadTimeDomain(out->samples.data());
    int keep = std::max(1, std::min(options.harmonics, vital::WaveFrame::kNumRealComplex - 1));
    for (int i = keep; i < vital::WaveFrame::kNumRealComplex; ++i) frame.frequency_domain[i] = 0.0f;
    frame.toTimeDomain();
    for (int i = 0; i < kFrameSize; ++i) out->samples[i] = frame.time_domain[i];
  }

  remove_dc(out->samples.data(), kFrameSize);
  normalize(out->samples.data(), kFrameSize);
  return true;
}

bool install(const WavetableData& data, vital::Wavetable* table) {
  if (table == nullptr || data.frame_count < 1 || data.frame_size != kFrameSize) return false;
  if (int(data.samples.size()) != data.frame_count * kFrameSize) return false;

  table->setNumFrames(data.frame_count);
  for (int i = 0; i < data.frame_count; ++i) {
    vital::WaveFrame frame;
    frame.index = i;
    frame.loadTimeDomain(const_cast<float*>(data.samples.data() + size_t(i) * kFrameSize));
    table->loadWaveFrame(&frame, i);
  }
  return true;
}

}  // namespace vt
