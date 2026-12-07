#pragma once
// Minimal stand-in for Vital's JUCE-backed Tuning (equal temperament, no file loading).
class Tuning {
  public:
    static constexpr int kTuningSize = 256;
    float convertMidiNote(int note) const { return (float)note; }
    bool isDefault() const { return true; }
    const char* getName() const { return ""; }
};
