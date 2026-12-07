// C ABI around the JUCE-free Vital SoundEngine (phase 0/1 shell for the Rust plugin).
#include "vital_wrapper.h"

#include <algorithm>
#include <cstring>
#include <string>
#include <vector>

#include "sound_engine.h"
#include "sample_source.h"
#include "synth_parameters.h"
#include "synth_types.h"
#include "modulation_connection_processor.h"
#include "wave_frame.h"
#include "wavetable.h"
#include "vital_wt.h"

using namespace vital;

struct VitalEngine {
  SoundEngine engine;
  control_map controls;
  int rate = 44100;
  std::vector<float> scratch;  // interleaved stereo for one block
};

namespace {

void install_shape(Wavetable* table, PredefinedWaveFrames::Shape shape) {
  if (table == nullptr) return;
  table->setNumFrames(1);
  WaveFrame frame;
  frame.copy(PredefinedWaveFrames::getWaveFrame(shape));
  frame.index = 0;
  table->loadWaveFrame(&frame, 0);
  table->markUsed();
}

// A sane starting patch: the raw parameter defaults leave the oscillator silent.
void apply_init_patch(VitalEngine* e) {
  auto set = [&](const char* name, float value) {
    auto it = e->controls.find(name);
    if (it != e->controls.end()) it->second->set(value);
  };
  set("volume", 5473.0f);
  set("osc_1_level", 0.8f);
  set("osc_2_level", 0.0f);
  set("osc_3_level", 0.0f);
  set("filter_1_on", 0.0f);
  set("stereo_routing", 0.0f);
  set("env_1_attack", 0.005f);
  set("env_1_decay", 0.4f);
  set("env_1_sustain", 0.8f);
  set("env_1_release", 0.3f);
  set("polyphony", 16.0f);
  e->engine.setBpm(140.0f);
  e->engine.updateAllModulationSwitches();
  e->engine.correctToTime(0.0);
}

}  // namespace

extern "C" {

VitalEngine* vital_create(int rate) {
  if (rate <= 0) rate = 44100;
  VitalEngine* e = new VitalEngine();
  e->rate = rate;
  e->engine.setSampleRate(rate);
  for (int i = 0; i < kNumOscillators; ++i) {
    install_shape(e->engine.getWavetable(i), i == 0 ? PredefinedWaveFrames::kSaw
                                                    : PredefinedWaveFrames::kSin);
  }
  if (Sample* sample = e->engine.getSample()) sample->init();
  e->controls = e->engine.getControls();
  apply_init_patch(e);
  return e;
}

void vital_destroy(VitalEngine* engine) { delete engine; }

void vital_set_param(VitalEngine* engine, const char* name, float value) {
  if (engine == nullptr || name == nullptr) return;
  auto it = engine->controls.find(name);
  if (it != engine->controls.end()) it->second->set(value);
}

float vital_get_param(VitalEngine* engine, const char* name) {
  if (engine == nullptr || name == nullptr) return 0.0f;
  auto it = engine->controls.find(name);
  return it == engine->controls.end() ? 0.0f : it->second->value();
}

void vital_note_on(VitalEngine* engine, int note, float velocity) {
  if (engine) engine->engine.noteOn(note, velocity, 0, 0);
}

void vital_note_off(VitalEngine* engine, int note) {
  if (engine) engine->engine.noteOff(note, 0.5f, 0, 0);
}

void vital_render(VitalEngine* engine, float* stereo, int frames) {
  if (engine == nullptr || stereo == nullptr) return;
  int done = 0;
  while (done < frames) {
    const int block = std::min(128, frames - done);
    engine->engine.process(block);
    const float* out = (const float*)engine->engine.output(0)->buffer;
    for (int i = 0; i < block; ++i) {
      stereo[2 * (done + i) + 0] = out[poly_float::kSize * i + 0];
      stereo[2 * (done + i) + 1] = out[poly_float::kSize * i + 1];
    }
    done += block;
  }
}

void vital_render_planar(VitalEngine* engine, float* left, float* right, int frames) {
  if (engine == nullptr || left == nullptr || right == nullptr) return;
  int done = 0;
  while (done < frames) {
    const int block = std::min(128, frames - done);
    engine->engine.process(block);
    const float* out = (const float*)engine->engine.output(0)->buffer;
    for (int i = 0; i < block; ++i) {
      left[done + i] = out[poly_float::kSize * i + 0];
      right[done + i] = out[poly_float::kSize * i + 1];
    }
    done += block;
  }
}

int vital_set_shape(VitalEngine* engine, int osc, int shape) {
  if (engine == nullptr || osc < 0 || osc >= kNumOscillators) return 0;
  const int count = int(PredefinedWaveFrames::kNumShapes);
  if (shape < 0) shape = 0;
  if (shape >= count) shape = count - 1;
  install_shape(engine->engine.getWavetable(osc), PredefinedWaveFrames::Shape(shape));
  return 1;
}

static bool build_change(VitalEngine* e, int index, modulation_change* change) {
  if (e == nullptr || change == nullptr || index < 0) return false;
  ModulationConnectionBank& bank = e->engine.getModulationBank();
  if (index >= int(bank.numConnections())) return false;
  ModulationConnection* connection = bank.atIndex(index);
  if (connection == nullptr) return false;
  change->source = e->engine.getModulationSource(connection->source_name);
  change->mono_destination = e->engine.getMonoModulationDestination(connection->destination_name);
  change->mono_modulation_switch = e->engine.getMonoModulationSwitch(connection->destination_name);
  change->destination_scale = Parameters::getParameterRange(connection->destination_name);
  change->poly_modulation_switch = e->engine.getPolyModulationSwitch(connection->destination_name);
  change->poly_destination = e->engine.getPolyModulationDestination(connection->destination_name);
  change->modulation_processor = connection->modulation_processor.get();
  change->disconnecting = false;
  change->num_audio_rate = 0;
  return change->source && change->mono_destination && change->mono_modulation_switch &&
         change->modulation_processor;
}

int vital_connect_modulation(VitalEngine* engine, int index, const char* source,
                             const char* destination) {
  if (engine == nullptr || source == nullptr || destination == nullptr) return 0;
  ModulationConnectionBank& bank = engine->engine.getModulationBank();
  if (index < 0 || index >= int(bank.numConnections())) return 0;
  bank.atIndex(index)->resetConnection(source, destination);
  modulation_change change;
  if (!build_change(engine, index, &change)) {
    bank.atIndex(index)->resetConnection("", "");
    return 0;
  }
  engine->engine.connectModulation(change);
  return 1;
}

int vital_disconnect_modulation(VitalEngine* engine, int index) {
  if (engine == nullptr) return 0;
  modulation_change change;
  if (!build_change(engine, index, &change)) return 0;
  engine->engine.disconnectModulation(change);
  return 1;
}

int vital_wavetable_set(VitalEngine* engine, int osc, const float* frames, int frame_count) {
  if (engine == nullptr || frames == nullptr || frame_count < 1) return 0;
  Wavetable* table = engine->engine.getWavetable(osc);
  if (table == nullptr) return 0;
  vt::WavetableData data;
  data.frame_size = 2048;
  data.frame_count = frame_count;
  data.samples.assign(frames, frames + size_t(frame_count) * 2048);
  return vt::install(data, table) ? 1 : 0;
}

int vital_wavetable_draw(VitalEngine* engine, int osc, const float* stroke_xy, int points,
                         int harmonics, float smooth) {
  if (engine == nullptr || stroke_xy == nullptr || points < 2) return 0;
  Wavetable* table = engine->engine.getWavetable(osc);
  if (table == nullptr) return 0;
  std::vector<vt::StrokePoint> stroke(points);
  for (int i = 0; i < points; ++i) {
    stroke[i].x = stroke_xy[2 * i];
    stroke[i].y = stroke_xy[2 * i + 1];
  }
  vt::DrawOptions options;
  options.harmonics = harmonics;
  options.smooth = smooth;
  vt::WavetableData data;
  if (!vt::from_stroke(stroke, options, &data)) return 0;
  return vt::install(data, table) ? 1 : 0;
}

int vital_wavetable_import(VitalEngine* engine, int osc, const float* mono, int samples, int rate,
                           int mode, int frames) {
  if (engine == nullptr || mono == nullptr || samples < 512) return 0;
  Wavetable* table = engine->engine.getWavetable(osc);
  if (table == nullptr) return 0;
  vt::WavetableData data;
  const bool ok = mode == 0 ? vt::single_cycle(mono, samples, rate, &data)
                            : vt::pitch_splice(mono, samples, rate, frames, &data);
  return ok && vt::install(data, table) ? 1 : 0;
}

}  // extern "C"
