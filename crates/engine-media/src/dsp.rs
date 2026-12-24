use std::f32::consts::PI;
use std::io::Cursor;

use hound::{SampleFormat, WavReader};
use rustykit_core::{KitError, KitResult};
use serde::Serialize;

use crate::synth::encode_pcm16_wav;

#[derive(Debug, Clone)]
pub struct WavBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub sample_format: &'static str,
    /// Interleaved normalized samples in [-1.0, 1.0].
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioInspection {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub sample_format: String,
    pub total_frames: usize,
    pub total_samples: usize,
    pub duration_secs: f64,
    pub peak_amplitude: f32,
    pub peak_db: f32,
    pub rms_db: f32,
    pub waveform_peaks: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpectrogramResult {
    pub sample_rate: u32,
    pub duration_secs: f64,
    pub time_frames: usize,
    pub freq_bins: usize,
    pub max_freq_hz: f32,
    /// Row-major [time_frames][freq_bins] normalized dB/magnitude values in [0.0, 1.0].
    pub matrix: Vec<Vec<f32>>,
}

impl WavBuffer {
    pub fn from_bytes(bytes: &[u8]) -> KitResult<Self> {
        let cursor = Cursor::new(bytes);
        let mut reader = WavReader::new(cursor)
            .map_err(|e| KitError::ParseError(format!("Invalid WAV audio stream: {e}")))?;
        let spec = reader.spec();
        let channels = spec.channels;
        if channels == 0 || spec.sample_rate == 0 {
            return Err(KitError::ParseError(
                "WAV header reports zero channels or sample rate".to_string(),
            ));
        }

        let (samples, sample_format): (Vec<f32>, &'static str) = match spec.sample_format {
            SampleFormat::Float => {
                let mut out = Vec::new();
                for s in reader.samples::<f32>() {
                    let val = s.map_err(|e| {
                        KitError::ParseError(format!("Failed reading float WAV sample: {e}"))
                    })?;
                    out.push(val.clamp(-1.0, 1.0));
                }
                (out, "float")
            }
            SampleFormat::Int => {
                let bits = spec.bits_per_sample.clamp(1, 32);
                let mut out = Vec::new();
                if bits <= 8 {
                    for s in reader.samples::<i8>() {
                        let val = s.map_err(|e| {
                            KitError::ParseError(format!("Failed reading 8-bit WAV sample: {e}"))
                        })?;
                        out.push((val as f32 / 128.0).clamp(-1.0, 1.0));
                    }
                } else if bits <= 16 {
                    for s in reader.samples::<i16>() {
                        let val = s.map_err(|e| {
                            KitError::ParseError(format!("Failed reading 16-bit WAV sample: {e}"))
                        })?;
                        out.push((val as f32 / 32768.0).clamp(-1.0, 1.0));
                    }
                } else {
                    let scale = (1i64 << (bits - 1)) as f32;
                    for s in reader.samples::<i32>() {
                        let val = s.map_err(|e| {
                            KitError::ParseError(format!("Failed reading {bits}-bit WAV sample: {e}"))
                        })?;
                        out.push((val as f32 / scale).clamp(-1.0, 1.0));
                    }
                }
                (out, "pcm_int")
            }
        };

        Ok(Self {
            sample_rate: spec.sample_rate,
            channels,
            bits_per_sample: spec.bits_per_sample,
            sample_format,
            samples,
        })
    }

    pub fn to_wav_bytes(&self) -> KitResult<Vec<u8>> {
        encode_pcm16_wav(&self.samples, self.sample_rate, self.channels)
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels as usize
    }

    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / self.sample_rate as f64
    }

    pub fn to_mono_samples(&self) -> Vec<f32> {
        let ch = self.channels as usize;
        if ch == 1 {
            return self.samples.clone();
        }
        let frames = self.frames();
        let mut mono = Vec::with_capacity(frames);
        for f in 0..frames {
            let base = f * ch;
            let sum: f32 = self.samples[base..base + ch].iter().sum();
            mono.push(sum / ch as f32);
        }
        mono
    }

    pub fn waveform_peaks(&self, bins: usize) -> Vec<[f32; 2]> {
        let bins = bins.clamp(8, 4096);
        let mono = self.to_mono_samples();
        if mono.is_empty() {
            return vec![[0.0, 0.0]; bins];
        }
        let mut peaks = Vec::with_capacity(bins);
        let n = mono.len();
        for b in 0..bins {
            let start = (b * n) / bins;
            let end = (((b + 1) * n) / bins).max(start + 1).min(n);
            let mut min_v = 0.0f32;
            let mut max_v = 0.0f32;
            for &s in &mono[start..end] {
                if s < min_v {
                    min_v = s;
                }
                if s > max_v {
                    max_v = s;
                }
            }
            peaks.push([min_v, max_v]);
        }
        peaks
    }

    pub fn inspect(&self, waveform_bins: usize) -> AudioInspection {
        let frames = self.frames();
        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f64;
        for &s in &self.samples {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += (s as f64) * (s as f64);
        }
        let rms = if self.samples.is_empty() {
            0.0f32
        } else {
            (sum_sq / self.samples.len() as f64).sqrt() as f32
        };
        let peak_db = if peak > 1e-7 {
            20.0 * peak.log10()
        } else {
            -120.0
        };
        let rms_db = if rms > 1e-7 {
            20.0 * rms.log10()
        } else {
            -120.0
        };

        AudioInspection {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: self.bits_per_sample,
            sample_format: self.sample_format.to_string(),
            total_frames: frames,
            total_samples: self.samples.len(),
            duration_secs: self.duration_secs(),
            peak_amplitude: peak,
            peak_db,
            rms_db,
            waveform_peaks: self.waveform_peaks(waveform_bins),
        }
    }

    pub fn spectrogram(&self, time_frames: usize, freq_bins: usize) -> SpectrogramResult {
        let time_frames = time_frames.clamp(4, 256);
        let freq_bins = freq_bins.clamp(8, 128);
        let window_size = (freq_bins * 2).min(256);
        let mono = self.to_mono_samples();

        let hann: Vec<f32> = (0..window_size)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (window_size - 1).max(1) as f32).cos()))
            .collect();

        let mut matrix = Vec::with_capacity(time_frames);
        let mut max_mag = 1e-6f32;

        if mono.is_empty() {
            return SpectrogramResult {
                sample_rate: self.sample_rate,
                duration_secs: 0.0,
                time_frames,
                freq_bins,
                max_freq_hz: self.sample_rate as f32 / 2.0,
                matrix: vec![vec![0.0; freq_bins]; time_frames],
            };
        }

        for tf in 0..time_frames {
            let center = (tf * mono.len()) / time_frames;
            let start = center.saturating_sub(window_size / 2);
            let mut row = Vec::with_capacity(freq_bins);
            for k in 1..=freq_bins {
                let mut re = 0.0f32;
                let mut im = 0.0f32;
                let angle_step = 2.0 * PI * (k as f32) / (window_size as f32);
                for (n, &h) in hann.iter().enumerate() {
                    let s = mono.get(start + n).copied().unwrap_or(0.0) * h;
                    let angle = angle_step * n as f32;
                    re += s * angle.cos();
                    im -= s * angle.sin();
                }
                let mag = (re * re + im * im).sqrt() / (window_size as f32);
                if mag > max_mag {
                    max_mag = mag;
                }
                row.push(mag);
            }
            matrix.push(row);
        }

        // Convert magnitudes to normalized [0, 1] log scale
        let log_floor = -60.0f32;
        for row in &mut matrix {
            for val in row.iter_mut() {
                let db = 20.0 * (*val / max_mag).max(1e-6).log10();
                *val = ((db - log_floor) / -log_floor).clamp(0.0, 1.0);
            }
        }

        SpectrogramResult {
            sample_rate: self.sample_rate,
            duration_secs: self.duration_secs(),
            time_frames,
            freq_bins,
            max_freq_hz: self.sample_rate as f32 / 2.0,
            matrix,
        }
    }

    pub fn trim(&self, start_secs: f64, end_secs: Option<f64>) -> KitResult<Self> {
        let total = self.frames();
        let ch = self.channels as usize;
        let start_frame = ((start_secs.max(0.0)) * self.sample_rate as f64).round() as usize;
        let end_frame = match end_secs {
            Some(e) => ((e.max(0.0)) * self.sample_rate as f64).round() as usize,
            None => total,
        }
        .min(total);

        if start_frame >= end_frame {
            return Err(KitError::InvalidInput(format!(
                "Invalid trim range: start ({start_secs:.3}s) must be before end ({:.3}s)",
                end_frame as f64 / self.sample_rate as f64
            )));
        }

        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: self.samples[start_frame * ch..end_frame * ch].to_vec(),
        })
    }

    pub fn apply_gain(&self, gain: f32) -> KitResult<Self> {
        if !gain.is_finite() || gain < 0.0 || gain > 20.0 {
            return Err(KitError::InvalidInput(
                "Gain must be between 0.0 and 20.0".to_string(),
            ));
        }
        let samples = self
            .samples
            .iter()
            .map(|&s| (s * gain).clamp(-1.0, 1.0))
            .collect();
        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples,
        })
    }

    pub fn apply_fade(&self, fade_in_secs: f64, fade_out_secs: f64) -> KitResult<Self> {
        if fade_in_secs < 0.0 || fade_out_secs < 0.0 {
            return Err(KitError::InvalidInput(
                "Fade durations must be non-negative".to_string(),
            ));
        }
        let frames = self.frames();
        let ch = self.channels as usize;
        let in_frames = ((fade_in_secs * self.sample_rate as f64).round() as usize).min(frames);
        let out_frames = ((fade_out_secs * self.sample_rate as f64).round() as usize).min(frames);

        let mut samples = self.samples.clone();
        for f in 0..frames {
            let mut factor = 1.0f32;
            if in_frames > 0 && f < in_frames {
                factor *= f as f32 / in_frames as f32;
            }
            if out_frames > 0 && f >= frames.saturating_sub(out_frames) {
                let rem = frames - 1 - f;
                factor *= rem as f32 / out_frames as f32;
            }
            for c in 0..ch {
                samples[f * ch + c] *= factor;
            }
        }

        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples,
        })
    }

    pub fn normalize(&self, target_peak_db: f32) -> KitResult<Self> {
        if target_peak_db > 0.0 || target_peak_db < -60.0 {
            return Err(KitError::InvalidInput(
                "Target peak dB must be between -60.0 and 0.0".to_string(),
            ));
        }
        let peak = self.samples.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        if peak < 1e-7 {
            return Ok(self.clone());
        }
        let target_linear = 10.0f32.powf(target_peak_db / 20.0);
        let gain = target_linear / peak;
        self.apply_gain(gain.min(20.0))
    }

    pub fn reverse(&self) -> Self {
        let frames = self.frames();
        let ch = self.channels as usize;
        let mut samples = Vec::with_capacity(self.samples.len());
        for f in (0..frames).rev() {
            let start = f * ch;
            samples.extend_from_slice(&self.samples[start..start + ch]);
        }
        Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples,
        }
    }

    pub fn stereo_to_mono(&self) -> Self {
        let mono = self.to_mono_samples();
        Self {
            sample_rate: self.sample_rate,
            channels: 1,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: mono,
        }
    }

    pub fn resample_speed(&self, speed: f32) -> KitResult<Self> {
        if !(0.25..=4.0).contains(&speed) {
            return Err(KitError::InvalidInput(
                "Speed/rate multiplier must be between 0.25 and 4.0".to_string(),
            ));
        }
        let in_frames = self.frames();
        if in_frames <= 1 || (speed - 1.0).abs() < 1e-4 {
            return Ok(self.clone());
        }
        let ch = self.channels as usize;
        let out_frames = ((in_frames as f64 / speed as f64).round() as usize).max(1);
        let mut out = Vec::with_capacity(out_frames * ch);

        for i in 0..out_frames {
            let src_pos = (i as f64) * (speed as f64);
            let idx0 = (src_pos.floor() as usize).min(in_frames - 1);
            let idx1 = (idx0 + 1).min(in_frames - 1);
            let frac = (src_pos - idx0 as f64) as f32;
            for c in 0..ch {
                let s0 = self.samples[idx0 * ch + c];
                let s1 = self.samples[idx1 * ch + c];
                out.push(s0 + (s1 - s0) * frac);
            }
        }

        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: out,
        })
    }

    /// Pitch-preserving tempo adjustment via WSOLA (overlap-add with correlation alignment).
    pub fn time_stretch_tempo(&self, tempo: f32) -> KitResult<Self> {
        if !(0.25..=4.0).contains(&tempo) {
            return Err(KitError::InvalidInput(
                "Tempo multiplier must be between 0.25 and 4.0".to_string(),
            ));
        }
        let in_frames = self.frames();
        if in_frames == 0 || (tempo - 1.0).abs() < 1e-4 {
            return Ok(self.clone());
        }
        let ch = self.channels as usize;
        let win_len = ((self.sample_rate as usize / 22).max(256)).min(in_frames);
        if in_frames < win_len * 2 {
            return self.resample_speed(tempo);
        }
        let syn_hop = (win_len / 4).max(1);
        let ana_hop = ((syn_hop as f32) * tempo).round().max(1.0) as usize;
        let search_radius = (win_len / 8).max(4);

        let hann: Vec<f32> = (0..win_len)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (win_len - 1) as f32).cos()))
            .collect();

        let out_frames_est = ((in_frames as f64 / tempo as f64).ceil() as usize).max(win_len) + win_len;
        let mut out_acc = vec![0.0f32; out_frames_est * ch];
        let mut norm_acc = vec![0.0f32; out_frames_est];

        let mut in_pos = 0usize;
        let mut out_pos = 0usize;

        while in_pos + win_len <= in_frames && out_pos + win_len <= out_frames_est {
            let best_in = if out_pos == 0 {
                in_pos
            } else {
                // Find best phase-aligned offset near in_pos using channel 0 overlap correlation
                let lo = in_pos.saturating_sub(search_radius);
                let hi = (in_pos + search_radius).min(in_frames - win_len);
                let mut best_off = in_pos;
                let mut best_corr = f32::NEG_INFINITY;
                let check_len = syn_hop.min(64);
                for cand in lo..=hi {
                    let mut corr = 0.0f32;
                    for k in 0..check_len {
                        let out_idx = (out_pos + k) * ch;
                        let in_idx = (cand + k) * ch;
                        corr += out_acc[out_idx] * self.samples[in_idx];
                    }
                    if corr > best_corr {
                        best_corr = corr;
                        best_off = cand;
                    }
                }
                best_off
            };

            for i in 0..win_len {
                let w = hann[i];
                norm_acc[out_pos + i] += w;
                for c in 0..ch {
                    out_acc[(out_pos + i) * ch + c] += self.samples[(best_in + i) * ch + c] * w;
                }
            }

            in_pos = in_pos.saturating_add(ana_hop);
            out_pos = out_pos.saturating_add(syn_hop);
        }

        let final_frames = out_pos.min(out_frames_est);
        let mut out = Vec::with_capacity(final_frames * ch);
        for f in 0..final_frames {
            let denom = norm_acc[f].max(1e-4);
            for c in 0..ch {
                out.push((out_acc[f * ch + c] / denom).clamp(-1.0, 1.0));
            }
        }

        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: out,
        })
    }

    pub fn shift_pitch(&self, factor: f32) -> KitResult<Self> {
        if !(0.25..=4.0).contains(&factor) {
            return Err(KitError::InvalidInput(
                "Pitch factor must be between 0.25 and 4.0".to_string(),
            ));
        }
        if (factor - 1.0).abs() < 1e-4 {
            return Ok(self.clone());
        }
        // Time-stretch by 1/factor (preserving pitch), then resample by factor (shifts pitch & restores duration)
        let stretched = self.time_stretch_tempo(1.0 / factor)?;
        stretched.resample_speed(factor)
    }

    pub fn remove_silence(&self, threshold_db: f32, min_silence_ms: u32) -> KitResult<Self> {
        let thresh = 10.0f32.powf(threshold_db / 20.0);
        let ch = self.channels as usize;
        let frames = self.frames();
        if frames == 0 {
            return Ok(self.clone());
        }
        let window_frames = ((self.sample_rate as usize * 20) / 1000).max(1);
        let min_silent_windows = ((min_silence_ms.max(20) as usize) / 20).max(1);

        let mut window_silent = Vec::new();
        let mut f = 0usize;
        while f < frames {
            let end = (f + window_frames).min(frames);
            let mut peak = 0.0f32;
            for i in f..end {
                for c in 0..ch {
                    peak = peak.max(self.samples[i * ch + c].abs());
                }
            }
            window_silent.push(peak < thresh);
            f = end;
        }

        // Only remove runs of silent windows >= min_silent_windows (keeping 1 pad window on edges)
        let mut keep_window = vec![true; window_silent.len()];
        let mut i = 0;
        while i < window_silent.len() {
            if window_silent[i] {
                let start = i;
                while i < window_silent.len() && window_silent[i] {
                    i += 1;
                }
                let run_len = i - start;
                if run_len >= min_silent_windows {
                    for slot in keep_window
                        .iter_mut()
                        .take(i.saturating_sub(1))
                        .skip(start + 1)
                    {
                        *slot = false;
                    }
                    if start == 0 && run_len > 1 {
                        keep_window[0] = false;
                    }
                    if i == window_silent.len() && run_len > 1 {
                        keep_window[i - 1] = false;
                    }
                }
            } else {
                i += 1;
            }
        }

        let mut out = Vec::new();
        for (w_idx, &keep) in keep_window.iter().enumerate() {
            if keep {
                let start_f = w_idx * window_frames;
                let end_f = ((w_idx + 1) * window_frames).min(frames);
                out.extend_from_slice(&self.samples[start_f * ch..end_f * ch]);
            }
        }

        if out.is_empty() {
            // Keep at least a tiny silent frame so output remains a valid WAV
            out.extend(std::iter::repeat_n(0.0f32, ch));
        }

        Ok(Self {
            sample_rate: self.sample_rate,
            channels: self.channels,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: out,
        })
    }

    pub fn join(buffers: &[Self]) -> KitResult<Self> {
        if buffers.is_empty() {
            return Err(KitError::InvalidInput(
                "At least one audio buffer is required to join".to_string(),
            ));
        }
        let target_sr = buffers[0].sample_rate;
        let target_ch = buffers.iter().map(|b| b.channels).max().unwrap_or(1);

        let mut joined = Vec::new();
        for buf in buffers {
            let resampled = if buf.sample_rate != target_sr {
                let ratio = buf.sample_rate as f32 / target_sr as f32;
                let mut tmp = buf.resample_speed(ratio.clamp(0.25, 4.0))?;
                tmp.sample_rate = target_sr;
                tmp
            } else {
                buf.clone()
            };

            let frames = resampled.frames();
            let ch = resampled.channels as usize;
            if ch == target_ch as usize {
                joined.extend_from_slice(&resampled.samples);
            } else if ch == 1 && target_ch == 2 {
                for &s in &resampled.samples {
                    joined.push(s);
                    joined.push(s);
                }
            } else {
                for f in 0..frames {
                    for c in 0..target_ch as usize {
                        let src_c = c.min(ch - 1);
                        joined.push(resampled.samples[f * ch + src_c]);
                    }
                }
            }
        }

        Ok(Self {
            sample_rate: target_sr,
            channels: target_ch,
            bits_per_sample: 16,
            sample_format: "pcm_int",
            samples: joined,
        })
    }
}
