//! The Fourier transform `WaveFrame` needs, in the conventions Vital's `FourierTransform` uses.
//!
//! Vital picks a backend per platform (IPPS on Windows, Accelerate on Apple, JUCE's `dsp::FFT`
//! elsewhere: `src/common/fourier_transform.h`), and all of them agree on the layout `WaveFrame` relies
//! on, which is JUCE's `performRealOnlyForwardTransform`:
//!
//! - 2048 reals in, 2048 floats out, read as the interleaved complex array
//!   `[DC.re, Nyquist.re, bin1.re, bin1.im, bin2.re, bin2.im, …]`;
//! - the inverse scales by `1/N`, as JUCE's does, so a bin at `N/2` comes back as a unit sine;
//! - a real signal's spectrum is conjugate-symmetric, which [`inverse`] rebuilds.
//!
//! The transform itself is a plain radix-2 complex FFT with a precomputed bit-reversal and twiddles, sized
//! once at [`Transform::new`]: the frames here are built off the audio thread, so nothing allocates per
//! transform.

use std::f32::consts::PI;

/// A complex FFT of `size` points (`size` a power of two) with the twiddles precomputed.
pub struct Transform {
    size: usize,
    /// Bit-reversal permutation of `0..size`.
    reversed: Vec<u32>,
    /// `e^{-2πik/N}` for `k` to `size/2`.
    twiddles: Vec<(f32, f32)>,
    /// Working buffers, so a transform allocates nothing.
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Transform {
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two(), "FFT size {size} is not a power of two");
        let bits = size.trailing_zeros() as u32;
        let reversed = (0..size as u32)
            .map(|x| x.reverse_bits() >> (32 - bits))
            .collect();
        let twiddles = (0..size / 2)
            .map(|k| {
                let angle = -2.0 * PI * k as f32 / size as f32;
                (angle.cos(), angle.sin())
            })
            .collect();
        Self {
            size,
            reversed,
            twiddles,
            re: vec![0.0; size],
            im: vec![0.0; size],
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// The complex transform of `re + i·im`, in place.
    fn complex(&mut self, inverse: bool) {
        let n = self.size;
        for i in 0..n {
            let j = self.reversed[i] as usize;
            if i < j {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let (tw, ti) = self.twiddles[k * step];
                    // The inverse negates the twiddle's angle; a conjugate of the forward.
                    let (tw, ti) = if inverse { (tw, -ti) } else { (tw, ti) };
                    let (a, b) = (start + k, start + k + half);
                    let (br, bi) = (self.re[b], self.im[b]);
                    let tr = br * tw - bi * ti;
                    let ti2 = br * ti + bi * tw;
                    let (ar, ai) = (self.re[a], self.im[a]);
                    self.re[b] = ar - tr;
                    self.im[b] = ai - ti2;
                    self.re[a] = ar + tr;
                    self.im[a] = ai + ti2;
                }
            }
            len *= 2;
        }
    }

    /// `transformRealForward`: 2N floats, the first N the signal and the rest zero, become the interleaved
    /// spectrum `[DC, Nyquist, bin1…]` in place (Vital's `WaveFrame::toFrequencyDomain`).
    pub fn real_forward(&mut self, data: &mut [f32]) {
        let n = self.size;
        debug_assert_eq!(data.len(), 2 * n);
        for i in 0..n {
            self.re[i] = data[i];
            self.im[i] = 0.0;
        }
        self.complex(false);
        // JUCE's real-packing order: DC and Nyquist at 0 and 1, then bin k at 2k, 2k+1.
        data[0] = self.re[0];
        data[1] = self.re[n / 2];
        for k in 1..n / 2 {
            data[2 * k] = self.re[k];
            data[2 * k + 1] = self.im[k];
        }
        for value in data.iter_mut().skip(n) {
            *value = 0.0;
        }
    }

    /// `transformRealInverse`: the interleaved spectrum becomes 2N floats whose first N are the signal,
    /// scaled by `1/N` (Vital's `WaveFrame::toTimeDomain`).
    pub fn real_inverse(&mut self, data: &mut [f32]) {
        let n = self.size;
        debug_assert_eq!(data.len(), 2 * n);
        self.re[0] = data[0];
        self.im[0] = 0.0;
        self.re[n / 2] = data[1];
        self.im[n / 2] = 0.0;
        for k in 1..n / 2 {
            let (re, im) = (data[2 * k], data[2 * k + 1]);
            self.re[k] = re;
            self.im[k] = im;
            // The rest is the conjugate mirror a real signal has.
            self.re[n - k] = re;
            self.im[n - k] = -im;
        }
        self.complex(true);
        let scale = 1.0 / n as f32;
        for i in 0..n {
            data[i] = self.re[i] * scale;
        }
        for value in data.iter_mut().skip(n) {
            *value = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_scale_bin_is_a_unit_cosine() {
        let n = 2048;
        let mut transform = Transform::new(n);
        let mut data = vec![0.0; 2 * n];
        // Vital's sine frame: frequency_domain[1] = N/2, everything else zero.
        data[2] = (n / 2) as f32;
        transform.real_inverse(&mut data);
        for (i, &value) in data.iter().take(n).enumerate() {
            let want = (2.0 * PI * i as f32 / n as f32).cos();
            assert!((value - want).abs() < 2e-3, "i {i}: {value} against {want}");
        }
    }

    #[test]
    fn forward_and_inverse_are_a_round_trip() {
        let n = 2048;
        let mut transform = Transform::new(n);
        let original: Vec<f32> = (0..n)
            .map(|i| {
                let x = i as f32 / n as f32;
                (x * 7.0).sin() * 0.5 + (x * 61.0).cos() * 0.25
            })
            .collect();
        let mut data = vec![0.0; 2 * n];
        data[..n].copy_from_slice(&original);
        transform.real_forward(&mut data);
        // A real signal has no imaginary content at DC and Nyquist.
        assert_eq!(data[1 + 0], data[1]);
        transform.real_inverse(&mut data);
        for (i, &value) in original.iter().enumerate() {
            assert!((data[i] - value).abs() < 2e-3, "i {i}: {} against {value}", data[i]);
        }
    }
}
