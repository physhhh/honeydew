// C ABI around the JUCE-free Vital SoundEngine, for the Rust plugin shell.
#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VitalEngine VitalEngine;

VitalEngine* vital_create(int rate);
void vital_destroy(VitalEngine* engine);

void vital_set_param(VitalEngine* engine, const char* name, float value);
float vital_get_param(VitalEngine* engine, const char* name);

void vital_note_on(VitalEngine* engine, int note, float velocity);
void vital_note_off(VitalEngine* engine, int note);

// Interleaved stereo output, `frames` at a time (must be <= 128).
void vital_render(VitalEngine* engine, float* stereo, int frames);
// Planar stereo output (what the plugin host's buffers want).
void vital_render_planar(VitalEngine* engine, float* left, float* right, int frames);

// Install a wavetable: frames * 2048 mono samples.
int vital_wavetable_set(VitalEngine* engine, int osc, const float* frames, int frame_count);
// Replace an oscillator's wavetable from one hand-drawn stroke; points are (x,y) pairs.
int vital_wavetable_draw(VitalEngine* engine, int osc, const float* stroke_xy, int points,
                         int harmonics, float smooth);
// Replace an oscillator's wavetable from mono audio (mode 0 = single cycle, 1 = pitch splice).
// Install one of Vital's builtin single-cycle shapes (0 sin .. 5 saw).
int vital_set_shape(VitalEngine* engine, int osc, int shape);

// Modulation: source/destination names of Vital's engine, amount -1..1 (see the matrix page).
int vital_connect_modulation(VitalEngine* engine, int index, const char* source, const char* destination);
int vital_disconnect_modulation(VitalEngine* engine, int index);

int vital_wavetable_import(VitalEngine* engine, int osc, const float* mono, int samples, int rate,
                           int mode, int frames);

#ifdef __cplusplus
}
#endif
