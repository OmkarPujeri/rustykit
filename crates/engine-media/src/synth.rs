use std::f32::consts::PI;
use std::io::Cursor;

use hound::{SampleFormat, WavSpec, WavWriter};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rustykit_core::{KitError, KitResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Waveform {
    Sine,
    Square,
    Triangle,
    Sawtooth,
}

impl Waveform {
    pub fn from_str_lossy(s: &str) -> KitResult<Self> {
        match s.trim().to_lowercase().as_str() {
            "sine" | "sin" => Ok(Self::Sine),
            "square" | "sq" => Ok(Self::Square),
            "triangle" | "tri" => Ok(Self::Triangle),
            "sawtooth" | "saw" => Ok(Self::Sawtooth),
            other => Err(KitError::InvalidInput(format!(
                "Unsupported waveform '{other}'; expected sine, square, triangle, or sawtooth"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseColor {
    White,
    Pink,
    Brown,
}

impl NoiseColor {
    pub fn from_str_lossy(s: &str) -> KitResult<Self> {
        match s.trim().to_lowercase().as_str() {
            "white" => Ok(Self::White),
            "pink" => Ok(Self::Pink),
            "brown" | "brownian" | "red" => Ok(Self::Brown),
            other => Err(KitError::InvalidInput(format!(
                "Unsupported noise color '{other}'; expected white, pink, or brown"
            ))),
        }
    }
}

pub fn encode_pcm16_wav(samples: &[f32], sample_rate: u32, channels: u16) -> KitResult<Vec<u8>> {
    if sample_rate == 0 {
        return Err(KitError::InvalidInput(
            "Sample rate must be greater than 0".to_string(),
        ));
    }
    if channels == 0 {
        return Err(KitError::InvalidInput(
            "Channel count must be greater than 0".to_string(),
        ));
    }
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = WavWriter::new(&mut cursor, spec)
            .map_err(|e| KitError::ExecutionFailed(format!("Failed to initialize WAV writer: {e}")))?;
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let quantized = (clamped * i16::MAX as f32).round() as i16;
            writer
                .write_sample(quantized)
                .map_err(|e| KitError::ExecutionFailed(format!("Failed to write WAV sample: {e}")))?;
        }
        writer
            .finalize()
            .map_err(|e| KitError::ExecutionFailed(format!("Failed to finalize WAV stream: {e}")))?;
    }
    Ok(cursor.into_inner())
}

fn apply_edge_envelope(samples: &mut [f32], sample_rate: u32, fade_ms: f32) {
    let fade_samples = ((fade_ms / 1000.0) * sample_rate as f32)
        .round()
        .max(1.0) as usize;
    let len = samples.len();
    let fade = fade_samples.min(len / 2);
    for i in 0..fade {
        let gain = i as f32 / fade as f32;
        samples[i] *= gain;
        samples[len - 1 - i] *= gain;
    }
}

pub fn generate_tone_wav(
    waveform: Waveform,
    frequency_hz: f32,
    duration_secs: f32,
    sample_rate: u32,
    amplitude: f32,
) -> KitResult<Vec<u8>> {
    if frequency_hz <= 0.0 || frequency_hz > (sample_rate as f32 / 2.0) {
        return Err(KitError::InvalidInput(format!(
            "Frequency {frequency_hz} Hz is out of valid range (0, {}]",
            sample_rate as f32 / 2.0
        )));
    }
    if duration_secs <= 0.0 || duration_secs > 600.0 {
        return Err(KitError::InvalidInput(
            "Duration must be between 0 and 600 seconds".to_string(),
        ));
    }
    let amp = amplitude.clamp(0.0, 1.0);
    let total_samples = (duration_secs * sample_rate as f32).round().max(1.0) as usize;
    let mut samples = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let phase = (t * frequency_hz).fract();
        let raw = match waveform {
            Waveform::Sine => (2.0 * PI * phase).sin(),
            Waveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Waveform::Sawtooth => 2.0 * phase - 1.0,
        };
        samples.push(raw * amp);
    }

    apply_edge_envelope(&mut samples, sample_rate, 5.0);
    encode_pcm16_wav(&samples, sample_rate, 1)
}

pub fn generate_noise_wav(
    color: NoiseColor,
    duration_secs: f32,
    sample_rate: u32,
    amplitude: f32,
    seed: Option<u64>,
) -> KitResult<Vec<u8>> {
    if duration_secs <= 0.0 || duration_secs > 600.0 {
        return Err(KitError::InvalidInput(
            "Duration must be between 0 and 600 seconds".to_string(),
        ));
    }
    let amp = amplitude.clamp(0.0, 1.0);
    let total_samples = (duration_secs * sample_rate as f32).round().max(1.0) as usize;
    let mut rng = match seed {
        Some(s) => StdRng::seed_from_u64(s),
        None => StdRng::from_entropy(),
    };

    let mut samples = Vec::with_capacity(total_samples);
    // Paul Kellet pink noise filter state
    let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // Brown noise integrator state
    let mut brown_last = 0.0f32;

    for _ in 0..total_samples {
        let white: f32 = rng.gen_range(-1.0..1.0);
        let sample = match color {
            NoiseColor::White => white,
            NoiseColor::Pink => {
                b0 = 0.99886 * b0 + white * 0.0555179;
                b1 = 0.99332 * b1 + white * 0.0750759;
                b2 = 0.96900 * b2 + white * 0.153_852;
                b3 = 0.86650 * b3 + white * 0.3104856;
                b4 = 0.55000 * b4 + white * 0.5329522;
                b5 = -0.7616 * b5 - white * 0.0168980;
                let pink = b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362;
                b6 = white * 0.115926;
                (pink * 0.11).clamp(-1.0, 1.0)
            }
            NoiseColor::Brown => {
                brown_last = (brown_last + 0.02 * white) / 1.02;
                (brown_last * 3.5).clamp(-1.0, 1.0)
            }
        };
        samples.push(sample * amp);
    }

    apply_edge_envelope(&mut samples, sample_rate, 5.0);
    encode_pcm16_wav(&samples, sample_rate, 1)
}

pub fn generate_sweep_wav(
    start_freq: f32,
    end_freq: f32,
    duration_secs: f32,
    logarithmic: bool,
    sample_rate: u32,
    amplitude: f32,
) -> KitResult<Vec<u8>> {
    if start_freq <= 0.0 || end_freq <= 0.0 {
        return Err(KitError::InvalidInput(
            "Start and end frequencies must be greater than 0 Hz".to_string(),
        ));
    }
    if duration_secs <= 0.0 || duration_secs > 600.0 {
        return Err(KitError::InvalidInput(
            "Duration must be between 0 and 600 seconds".to_string(),
        ));
    }
    let amp = amplitude.clamp(0.0, 1.0);
    let total_samples = (duration_secs * sample_rate as f32).round().max(1.0) as usize;
    let mut samples = Vec::with_capacity(total_samples);

    let f0 = start_freq as f64;
    let f1 = end_freq as f64;
    let dur = duration_secs as f64;

    for i in 0..total_samples {
        let t = i as f64 / sample_rate as f64;
        let phase = if logarithmic && (f1 - f0).abs() > 1e-6 {
            let ratio = f1 / f0;
            let k = ratio.ln() / dur;
            2.0 * std::f64::consts::PI * f0 * ((k * t).exp() - 1.0) / k
        } else {
            let slope = (f1 - f0) / dur;
            2.0 * std::f64::consts::PI * (f0 * t + 0.5 * slope * t * t)
        };
        samples.push((phase.sin() as f32) * amp);
    }

    apply_edge_envelope(&mut samples, sample_rate, 5.0);
    encode_pcm16_wav(&samples, sample_rate, 1)
}

pub fn generate_binaural_wav(
    base_freq: f32,
    beat_freq: f32,
    duration_secs: f32,
    sample_rate: u32,
    amplitude: f32,
) -> KitResult<Vec<u8>> {
    if base_freq <= 0.0 || (base_freq + beat_freq) <= 0.0 {
        return Err(KitError::InvalidInput(
            "Carrier and offset frequencies must be positive".to_string(),
        ));
    }
    if duration_secs <= 0.0 || duration_secs > 600.0 {
        return Err(KitError::InvalidInput(
            "Duration must be between 0 and 600 seconds".to_string(),
        ));
    }
    let amp = amplitude.clamp(0.0, 1.0);
    let total_frames = (duration_secs * sample_rate as f32).round().max(1.0) as usize;
    let left_freq = base_freq as f64;
    let right_freq = (base_freq + beat_freq) as f64;

    let mut samples = Vec::with_capacity(total_frames * 2);
    for i in 0..total_frames {
        let t = i as f64 / sample_rate as f64;
        let fade = {
            let fade_frames = (0.01 * sample_rate as f64).min(total_frames as f64 / 2.0);
            if (i as f64) < fade_frames {
                (i as f64 / fade_frames) as f32
            } else if ((total_frames - 1 - i) as f64) < fade_frames {
                ((total_frames - 1 - i) as f64 / fade_frames) as f32
            } else {
                1.0
            }
        };
        let l = (2.0 * std::f64::consts::PI * left_freq * t).sin() as f32 * amp * fade;
        let r = (2.0 * std::f64::consts::PI * right_freq * t).sin() as f32 * amp * fade;
        samples.push(l);
        samples.push(r);
    }

    encode_pcm16_wav(&samples, sample_rate, 2)
}

fn dtmf_pair(ch: char) -> Option<(f32, f32)> {
    match ch.to_ascii_uppercase() {
        '1' => Some((697.0, 1209.0)),
        '2' => Some((697.0, 1336.0)),
        '3' => Some((697.0, 1477.0)),
        'A' => Some((697.0, 1633.0)),
        '4' => Some((770.0, 1209.0)),
        '5' => Some((770.0, 1336.0)),
        '6' => Some((770.0, 1477.0)),
        'B' => Some((770.0, 1633.0)),
        '7' => Some((852.0, 1209.0)),
        '8' => Some((852.0, 1336.0)),
        '9' => Some((852.0, 1477.0)),
        'C' => Some((852.0, 1633.0)),
        '*' => Some((941.0, 1209.0)),
        '0' => Some((941.0, 1336.0)),
        '#' => Some((941.0, 1477.0)),
        'D' => Some((941.0, 1633.0)),
        _ => None,
    }
}

pub fn generate_dtmf_wav(
    sequence: &str,
    tone_ms: u32,
    gap_ms: u32,
    sample_rate: u32,
    amplitude: f32,
) -> KitResult<Vec<u8>> {
    let digits: Vec<char> = sequence
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.is_empty() {
        return Err(KitError::InvalidInput(
            "DTMF sequence must contain at least one valid keypad symbol (0-9, *, #, A-D)"
                .to_string(),
        ));
    }
    let tone_samples = ((tone_ms.max(20) as f32 / 1000.0) * sample_rate as f32).round() as usize;
    let gap_samples = ((gap_ms as f32 / 1000.0) * sample_rate as f32).round() as usize;
    let amp = amplitude.clamp(0.0, 1.0) * 0.5;
    let mut out = Vec::with_capacity(digits.len() * (tone_samples + gap_samples));

    for (idx, ch) in digits.iter().enumerate() {
        if *ch == ',' || *ch == 'p' || *ch == 'P' {
            out.extend(std::iter::repeat_n(0.0f32, tone_samples + gap_samples));
            continue;
        }
        let (f_low, f_high) = dtmf_pair(*ch).ok_or_else(|| {
            KitError::InvalidInput(format!("Invalid DTMF keypad character '{ch}'"))
        })?;
        let mut tone = Vec::with_capacity(tone_samples);
        for i in 0..tone_samples {
            let t = i as f32 / sample_rate as f32;
            let s = ((2.0 * PI * f_low * t).sin() + (2.0 * PI * f_high * t).sin()) * amp;
            tone.push(s);
        }
        apply_edge_envelope(&mut tone, sample_rate, 4.0);
        out.extend(tone);
        if idx + 1 < digits.len() && gap_samples > 0 {
            out.extend(std::iter::repeat_n(0.0f32, gap_samples));
        }
    }

    encode_pcm16_wav(&out, sample_rate, 1)
}

pub fn generate_metronome_wav(
    bpm: f32,
    beats_per_bar: u32,
    duration_secs: f32,
    sample_rate: u32,
    amplitude: f32,
) -> KitResult<Vec<u8>> {
    if !(20.0..=400.0).contains(&bpm) {
        return Err(KitError::InvalidInput(
            "BPM must be between 20 and 400".to_string(),
        ));
    }
    if duration_secs <= 0.0 || duration_secs > 600.0 {
        return Err(KitError::InvalidInput(
            "Duration must be between 0 and 600 seconds".to_string(),
        ));
    }
    let beats_per_bar = beats_per_bar.max(1);
    let amp = amplitude.clamp(0.0, 1.0);
    let total_samples = (duration_secs * sample_rate as f32).round().max(1.0) as usize;
    let mut samples = vec![0.0f32; total_samples];

    let beat_interval_samples = ((60.0 / bpm) * sample_rate as f32).round().max(1.0) as usize;
    let click_len = ((0.035) * sample_rate as f32).round() as usize;

    let mut beat_idx = 0u32;
    let mut pos = 0usize;
    while pos < total_samples {
        let is_accent = beat_idx.is_multiple_of(beats_per_bar);
        let freq = if is_accent { 1600.0 } else { 1000.0 };
        let click_amp = if is_accent { amp } else { amp * 0.7 };
        for i in 0..click_len {
            if pos + i >= total_samples {
                break;
            }
            let t = i as f32 / sample_rate as f32;
            let env = (-t * 110.0).exp();
            samples[pos + i] += (2.0 * PI * freq * t).sin() * env * click_amp;
        }
        beat_idx += 1;
        pos += beat_interval_samples;
    }

    encode_pcm16_wav(&samples, sample_rate, 1)
}
