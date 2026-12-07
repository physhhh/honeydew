#pragma once
// Minimal stand-in for JUCE's umbrella header, so Vital's synthesis core compiles without JUCE.

#include <algorithm>
#include <atomic>
#include <cassert>
#include <cmath>
#include <complex>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "kissfft/kissfft.h"

#define JUCE_LEAK_DETECTOR(x)
#define JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(x)

// A memory stream, for the sample JSON paths.
class MemoryOutputStream {
  public:
    explicit MemoryOutputStream(size_t = 0) {}
    bool write(const void* data, size_t size) {
        const char* p = static_cast<const char*>(data);
        buf_.insert(buf_.end(), p, p + size);
        return true;
    }
    void flush() {}
    const void* getData() const { return buf_.data(); }
    size_t getDataSize() const { return buf_.size(); }

  private:
    std::vector<char> buf_;
};

class String {
  public:
    String() = default;
    String(const char* s) : s_(s) {}
    String(const std::string& s) : s_(s) {}
    std::string toStdString() const { return s_; }

  private:
    std::string s_;
};

struct Base64 {
    static String toBase64(const void* data, size_t size) {
        static const char* t = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        const unsigned char* p = static_cast<const unsigned char*>(data);
        std::string out;
        for (size_t i = 0; i < size; i += 3) {
            unsigned v = p[i] << 16;
            if (i + 1 < size) v |= p[i + 1] << 8;
            if (i + 2 < size) v |= p[i + 2];
            out += t[(v >> 18) & 63];
            out += t[(v >> 12) & 63];
            out += i + 1 < size ? t[(v >> 6) & 63] : '=';
            out += i + 2 < size ? t[v & 63] : '=';
        }
        return String(out);
    }

    static void convertFromBase64(MemoryOutputStream& out, const std::string& in) {
        static const std::string t = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        std::vector<unsigned char> bytes;
        for (size_t i = 0; i + 3 < in.size(); i += 4) {
            int v = 0;
            for (int j = 0; j < 4; ++j) {
                char ch = in[i + j];
                v <<= 6;
                if (ch != '=') v |= (int)t.find(ch);
            }
            bytes.push_back((v >> 16) & 255);
            if (in[i + 2] != '=') bytes.push_back((v >> 8) & 255);
            if (in[i + 3] != '=') bytes.push_back(v & 255);
        }
        out.write(bytes.data(), bytes.size());
    }

    static void convertFromBase64(const String& in, void* out) {
        MemoryOutputStream stream;
        convertFromBase64(stream, in.toStdString());
        if (stream.getDataSize()) memcpy(out, stream.getData(), stream.getDataSize());
    }
};

struct FloatVectorOperations {
    static void disableDenormalisedNumberSupport() {}
    static void enableDenormalisedNumberSupport() {}
};
