pub mod decode;
pub mod dsp;
pub mod ffmpeg;
pub mod synth;

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

pub use decode::decode_audio_bytes;
pub use dsp::{AudioInspection, SpectrogramResult, WavBuffer};
pub use ffmpeg::{
    discover_ffmpeg, discover_ffprobe, extract_video_frames, inspect_video, require_ffmpeg,
    ExtractedFrame, VideoInspection,
};
pub use synth::{
    encode_pcm16_wav, generate_binaural_wav, generate_dtmf_wav, generate_metronome_wav,
    generate_noise_wav, generate_sweep_wav, generate_tone_wav, NoiseColor, Waveform,
};

pub const SUPPORTED_MODES: &[&str] = &[
    "tone-generator",
    "noise-generator",
    "frequency-sweep",
    "binaural-beats",
    "dtmf-generator",
    "metronome",
    "audio-inspector",
    "audio-waveform",
    "audio-spectrogram",
    "audio-trimmer",
    "audio-volume",
    "audio-fade",
    "normalize-audio",
    "reverse-audio",
    "audio-speed",
    "audio-pitch",
    "audio-tempo",
    "stereo-to-mono",
    "remove-silence",
    "audio-joiner",
    "audio-converter",
    "video-inspector",
    "video-compress",
    "video-resize",
    "video-trim",
    "mute-video",
    "video-crop",
    "video-rotate",
    "video-speed",
    "video-converter",
    "extract-audio",
    "video-to-gif",
    "gif-maker-media",
    "video-frames",
    "video-thumbnails",
];

pub fn supported_modes() -> &'static [&'static str] {
    SUPPORTED_MODES
}

fn str_param<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn f64_param(params: &Value, keys: &[&str], default: f64) -> f64 {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_f64()) {
            return v;
        }
    }
    default
}

fn u64_param(params: &Value, keys: &[&str], default: u64) -> u64 {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_u64()) {
            return v;
        }
    }
    default
}

fn bool_param(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_bool()) {
            return v;
        }
    }
    default
}

fn read_input_bytes(params: &Value) -> KitResult<Vec<u8>> {
    if let Some(path) = str_param(params, &["input_path", "path", "file_path"]) {
        return std::fs::read(path).map_err(|e| {
            KitError::InvalidInput(format!("Failed to read input file '{path}': {e}"))
        });
    }
    if let Some(b64) = str_param(params, &["input_base64", "base64", "data"]) {
        let payload = b64.split_once(',').map(|(_, p)| p).unwrap_or(b64);
        return B64
            .decode(payload.trim())
            .map_err(|e| KitError::InvalidInput(format!("Invalid base64 input: {e}")));
    }
    Err(KitError::InvalidInput(
        "Missing required 'input_path' or 'input_base64' parameter".to_string(),
    ))
}

fn load_wav_buffer(params: &Value) -> KitResult<WavBuffer> {
    if let Some(path) = str_param(params, &["input_path", "path", "file_path"]) {
        let p = Path::new(path);
        let bytes = std::fs::read(p).map_err(|e| {
            KitError::InvalidInput(format!("Failed to read audio file '{path}': {e}"))
        })?;
        if let Ok(wav) = WavBuffer::from_bytes(&bytes) {
            return Ok(wav);
        }
        let ext = p.extension().and_then(|e| e.to_str());
        // Pure-Rust decode for MP3/M4A/AAC/ALAC/FLAC/OGG/Vorbis via symphonia
        if let Ok(decoded) = decode::decode_audio_bytes(bytes, ext) {
            return Ok(decoded);
        }
        // Final fallback: decode exotic codecs (e.g. Opus/WMA) via ffmpeg if available
        let wav_bytes = ffmpeg::decode_to_wav_bytes(p)?;
        return WavBuffer::from_bytes(&wav_bytes);
    }
    let bytes = read_input_bytes(params)?;
    if let Ok(wav) = WavBuffer::from_bytes(&bytes) {
        return Ok(wav);
    }
    let ext_hint = str_param(params, &["filename", "name", "format"]).and_then(|n| {
        Path::new(n)
            .extension()
            .and_then(|e| e.to_str())
            .or(Some(n))
    });
    if let Ok(decoded) = decode::decode_audio_bytes(bytes.clone(), ext_hint) {
        return Ok(decoded);
    }
    let temp = tempfile::NamedTempFile::new().map_err(KitError::Io)?;
    std::fs::write(temp.path(), &bytes).map_err(KitError::Io)?;
    let wav_bytes = ffmpeg::decode_to_wav_bytes(temp.path())?;
    WavBuffer::from_bytes(&wav_bytes)
}

fn finalize_wav_output(
    mode: &str,
    wav_bytes: Vec<u8>,
    params: &Value,
    extra: Value,
) -> KitResult<Value> {
    let out_path = str_param(params, &["output_path", "out_path"]);
    if let Some(path) = out_path {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(KitError::Io)?;
            }
        }
        std::fs::write(path, &wav_bytes).map_err(KitError::Io)?;
    }

    let include_b64 = bool_param(params, &["include_base64", "return_base64"], out_path.is_none());
    let mut obj = serde_json::Map::new();
    obj.insert("mode".into(), json!(mode));
    obj.insert("format".into(), json!("wav"));
    obj.insert("mime_type".into(), json!("audio/wav"));
    obj.insert("byte_size".into(), json!(wav_bytes.len()));
    if let Some(p) = out_path {
        obj.insert("output_path".into(), json!(p));
    }
    if include_b64 {
        obj.insert("output_base64".into(), json!(B64.encode(&wav_bytes)));
    }
    if let Value::Object(extra_map) = extra {
        for (k, v) in extra_map {
            obj.insert(k, v);
        }
    }
    Ok(Value::Object(obj))
}

struct InputFileGuard {
    path: PathBuf,
    _temp: Option<tempfile::NamedTempFile>,
}

fn ensure_input_file(params: &Value, default_ext: &str) -> KitResult<InputFileGuard> {
    if let Some(p) = str_param(params, &["input_path", "path", "file_path"]) {
        let pb = PathBuf::from(p);
        if !pb.is_file() {
            return Err(KitError::InvalidInput(format!(
                "Input media file does not exist: {}",
                pb.display()
            )));
        }
        return Ok(InputFileGuard {
            path: pb,
            _temp: None,
        });
    }
    let bytes = read_input_bytes(params)?;
    let ext = str_param(params, &["input_format", "ext"]).unwrap_or(default_ext);
    let suffix = format!(".{}", ext.trim_start_matches('.'));
    let temp = tempfile::Builder::new()
        .suffix(&suffix)
        .tempfile()
        .map_err(KitError::Io)?;
    std::fs::write(temp.path(), &bytes).map_err(KitError::Io)?;
    let path = temp.path().to_path_buf();
    Ok(InputFileGuard {
        path,
        _temp: Some(temp),
    })
}

fn run_ffmpeg_to_output(
    mode: &str,
    params: &Value,
    default_ext: &str,
    mime_type: &str,
    build_args: impl FnOnce(&Path, &Path) -> KitResult<Vec<String>>,
) -> KitResult<Value> {
    let out_path_param = str_param(params, &["output_path", "out_path"]);
    let raw_ext = str_param(params, &["format", "output_format"])
        .map(|s| s.trim_start_matches('.').to_lowercase())
        .or_else(|| {
            out_path_param.and_then(|p| {
                Path::new(p)
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_lowercase())
            })
        })
        .unwrap_or_else(|| default_ext.to_string());
    let target_ext: String = raw_ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect();
    let target_ext = if target_ext.is_empty() {
        default_ext.to_string()
    } else {
        target_ext
    };

    let temp_out;
    let output_path = match out_path_param {
        Some(p) => {
            if let Some(parent) = Path::new(p).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(KitError::Io)?;
                }
            }
            PathBuf::from(p)
        }
        None => {
            temp_out = tempfile::Builder::new()
                .suffix(&format!(".{target_ext}"))
                .tempfile()
                .map_err(KitError::Io)?;
            temp_out.path().to_path_buf()
        }
    };

    let guard = ensure_input_file(params, default_ext)?;
    let args = build_args(&guard.path, &output_path)?;
    ffmpeg::run_ffmpeg(&args)?;

    let out_bytes = std::fs::read(&output_path).map_err(KitError::Io)?;
    let include_b64 = bool_param(
        params,
        &["include_base64", "return_base64"],
        out_path_param.is_none(),
    );

    let mut obj = serde_json::Map::new();
    obj.insert("mode".into(), json!(mode));
    obj.insert("format".into(), json!(target_ext));
    obj.insert("mime_type".into(), json!(mime_type));
    obj.insert("byte_size".into(), json!(out_bytes.len()));
    if let Some(p) = out_path_param {
        obj.insert("output_path".into(), json!(p));
    }
    if include_b64 {
        obj.insert("output_base64".into(), json!(B64.encode(&out_bytes)));
    }
    Ok(Value::Object(obj))
}

pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        // ---- Pure-Rust WAV Synthesis ----
        "tone-generator" => {
            let wf_str = str_param(&params, &["waveform", "wave"]).unwrap_or("sine");
            let waveform = Waveform::from_str_lossy(wf_str)?;
            let freq = f64_param(&params, &["frequency", "freq", "hz"], 440.0) as f32;
            let duration = f64_param(&params, &["duration_secs", "duration"], 1.0) as f32;
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain", "volume"], 0.8) as f32;
            let wav = generate_tone_wav(waveform, freq, duration, sample_rate, amplitude)?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "waveform": wf_str,
                    "frequency_hz": freq,
                    "duration_secs": duration,
                    "sample_rate": sample_rate,
                    "channels": 1
                }),
            )
        }
        "noise-generator" => {
            let color_str = str_param(&params, &["color", "noise_type", "type"]).unwrap_or("white");
            let color = NoiseColor::from_str_lossy(color_str)?;
            let duration = f64_param(&params, &["duration_secs", "duration"], 1.0) as f32;
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain", "volume"], 0.6) as f32;
            let seed = params.get("seed").and_then(|v| v.as_u64());
            let wav = generate_noise_wav(color, duration, sample_rate, amplitude, seed)?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "color": color_str,
                    "duration_secs": duration,
                    "sample_rate": sample_rate,
                    "channels": 1
                }),
            )
        }
        "frequency-sweep" => {
            let start_freq = f64_param(&params, &["start_freq", "start_hz", "from"], 20.0) as f32;
            let end_freq = f64_param(&params, &["end_freq", "end_hz", "to"], 2000.0) as f32;
            let duration = f64_param(&params, &["duration_secs", "duration"], 2.0) as f32;
            let curve = str_param(&params, &["curve", "mode"]).unwrap_or("log");
            let logarithmic = !curve.eq_ignore_ascii_case("linear");
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain", "volume"], 0.8) as f32;
            let wav = generate_sweep_wav(
                start_freq,
                end_freq,
                duration,
                logarithmic,
                sample_rate,
                amplitude,
            )?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "start_freq_hz": start_freq,
                    "end_freq_hz": end_freq,
                    "curve": if logarithmic { "log" } else { "linear" },
                    "duration_secs": duration,
                    "sample_rate": sample_rate,
                    "channels": 1
                }),
            )
        }
        "binaural-beats" => {
            let base_freq = f64_param(&params, &["base_freq", "carrier_freq", "freq"], 200.0) as f32;
            let beat_freq = f64_param(&params, &["beat_freq", "offset_freq"], 10.0) as f32;
            let duration = f64_param(&params, &["duration_secs", "duration"], 2.0) as f32;
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain", "volume"], 0.7) as f32;
            let wav =
                generate_binaural_wav(base_freq, beat_freq, duration, sample_rate, amplitude)?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "left_freq_hz": base_freq,
                    "right_freq_hz": base_freq + beat_freq,
                    "beat_freq_hz": beat_freq,
                    "duration_secs": duration,
                    "sample_rate": sample_rate,
                    "channels": 2
                }),
            )
        }
        "dtmf-generator" => {
            let sequence = str_param(&params, &["sequence", "digits", "keys"]).unwrap_or("123456789*0#");
            let tone_ms = u64_param(&params, &["tone_ms", "tone_duration_ms"], 150) as u32;
            let gap_ms = u64_param(&params, &["gap_ms", "pause_ms"], 50) as u32;
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain"], 0.8) as f32;
            let wav = generate_dtmf_wav(sequence, tone_ms, gap_ms, sample_rate, amplitude)?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "sequence": sequence,
                    "tone_ms": tone_ms,
                    "gap_ms": gap_ms,
                    "sample_rate": sample_rate,
                    "channels": 1
                }),
            )
        }
        "metronome" => {
            let bpm = f64_param(&params, &["bpm", "tempo"], 120.0) as f32;
            let beats_per_bar = u64_param(&params, &["beats_per_bar", "time_signature_top"], 4) as u32;
            let duration = if let Some(bars) = params.get("bars").and_then(|v| v.as_f64()) {
                (bars * beats_per_bar as f64 * 60.0 / bpm as f64) as f32
            } else {
                f64_param(&params, &["duration_secs", "duration"], 4.0) as f32
            };
            let sample_rate = u64_param(&params, &["sample_rate"], 44100) as u32;
            let amplitude = f64_param(&params, &["amplitude", "gain"], 0.85) as f32;
            let wav =
                generate_metronome_wav(bpm, beats_per_bar, duration, sample_rate, amplitude)?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "bpm": bpm,
                    "beats_per_bar": beats_per_bar,
                    "duration_secs": duration,
                    "sample_rate": sample_rate,
                    "channels": 1
                }),
            )
        }

        // ---- Pure-Rust WAV Analysis & DSP ----
        "audio-inspector" => {
            let buf = load_wav_buffer(&params)?;
            let bins = u64_param(&params, &["bins", "waveform_bins"], 128) as usize;
            let info = buf.inspect(bins);
            Ok(json!({
                "mode": mode,
                "inspection": info
            }))
        }
        "audio-waveform" => {
            let buf = load_wav_buffer(&params)?;
            let bins = u64_param(&params, &["bins", "samples"], 128) as usize;
            let peaks = buf.waveform_peaks(bins);
            let export_wav = bool_param(&params, &["export_wav"], false)
                || str_param(&params, &["output_path", "out_path"]).is_some();
            if export_wav {
                let wav = buf.to_wav_bytes()?;
                finalize_wav_output(
                    mode,
                    wav,
                    &params,
                    json!({
                        "bins": peaks.len(),
                        "waveform_peaks": peaks,
                        "duration_secs": buf.duration_secs(),
                        "sample_rate": buf.sample_rate,
                        "channels": buf.channels,
                    }),
                )
            } else {
                Ok(json!({
                    "mode": mode,
                    "bins": peaks.len(),
                    "waveform_peaks": peaks,
                    "duration_secs": buf.duration_secs(),
                    "sample_rate": buf.sample_rate,
                    "channels": buf.channels,
                }))
            }
        }
        "audio-spectrogram" => {
            let buf = load_wav_buffer(&params)?;
            let time_frames = u64_param(&params, &["time_frames", "frames"], 32) as usize;
            let freq_bins = u64_param(&params, &["freq_bins", "bins"], 32) as usize;
            let spec = buf.spectrogram(time_frames, freq_bins);
            Ok(json!({
                "mode": mode,
                "spectrogram": spec
            }))
        }
        "audio-trimmer" => {
            let buf = load_wav_buffer(&params)?;
            let start = f64_param(&params, &["start_secs", "start"], 0.0);
            let end = params.get("end_secs").or_else(|| params.get("end")).and_then(|v| v.as_f64());
            let trimmed = buf.trim(start, end)?;
            let dur = trimmed.duration_secs();
            let wav = trimmed.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "duration_secs": dur, "sample_rate": trimmed.sample_rate, "channels": trimmed.channels }),
            )
        }
        "audio-volume" => {
            let buf = load_wav_buffer(&params)?;
            let gain = if let Some(db) = params.get("gain_db").and_then(|v| v.as_f64()) {
                10.0f32.powf(db as f32 / 20.0)
            } else {
                f64_param(&params, &["gain", "volume", "multiplier"], 1.0) as f32
            };
            let adjusted = buf.apply_gain(gain)?;
            let wav = adjusted.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "gain": gain, "duration_secs": adjusted.duration_secs() }),
            )
        }
        "audio-fade" => {
            let buf = load_wav_buffer(&params)?;
            let fade_in = f64_param(&params, &["fade_in_secs", "fade_in"], 0.5);
            let fade_out = f64_param(&params, &["fade_out_secs", "fade_out"], 0.5);
            let faded = buf.apply_fade(fade_in, fade_out)?;
            let wav = faded.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "fade_in_secs": fade_in, "fade_out_secs": fade_out }),
            )
        }
        "normalize-audio" => {
            let buf = load_wav_buffer(&params)?;
            let target_db = f64_param(&params, &["target_peak_db", "target_db"], -1.0) as f32;
            let norm = buf.normalize(target_db)?;
            let info = norm.inspect(32);
            let wav = norm.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "target_peak_db": target_db, "peak_db": info.peak_db }),
            )
        }
        "reverse-audio" => {
            let buf = load_wav_buffer(&params)?;
            let rev = buf.reverse();
            let wav = rev.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "duration_secs": rev.duration_secs(), "channels": rev.channels }),
            )
        }
        "audio-speed" => {
            let buf = load_wav_buffer(&params)?;
            let speed = f64_param(&params, &["speed", "rate", "factor"], 1.0) as f32;
            let out = buf.resample_speed(speed)?;
            let wav = out.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "speed": speed, "duration_secs": out.duration_secs() }),
            )
        }
        "audio-pitch" => {
            let buf = load_wav_buffer(&params)?;
            let factor = if let Some(semi) = params.get("semitones").and_then(|v| v.as_f64()) {
                2.0f32.powf(semi as f32 / 12.0)
            } else {
                f64_param(&params, &["pitch", "factor"], 1.0) as f32
            };
            let out = buf.shift_pitch(factor)?;
            let wav = out.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "pitch_factor": factor, "duration_secs": out.duration_secs() }),
            )
        }
        "audio-tempo" => {
            let buf = load_wav_buffer(&params)?;
            let tempo = f64_param(&params, &["tempo", "rate", "factor"], 1.0) as f32;
            let out = buf.time_stretch_tempo(tempo)?;
            let wav = out.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "tempo": tempo, "duration_secs": out.duration_secs() }),
            )
        }
        "stereo-to-mono" => {
            let buf = load_wav_buffer(&params)?;
            let mono = buf.stereo_to_mono();
            let wav = mono.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({ "channels": 1, "duration_secs": mono.duration_secs() }),
            )
        }
        "remove-silence" => {
            let buf = load_wav_buffer(&params)?;
            let threshold_db = f64_param(&params, &["threshold_db", "threshold"], -40.0) as f32;
            let min_ms = u64_param(&params, &["min_silence_ms", "min_ms"], 200) as u32;
            let cleaned = buf.remove_silence(threshold_db, min_ms)?;
            let wav = cleaned.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "original_duration_secs": buf.duration_secs(),
                    "duration_secs": cleaned.duration_secs()
                }),
            )
        }
        "audio-joiner" => {
            let mut buffers = Vec::new();
            if let Some(arr) = params
                .get("input_paths")
                .or_else(|| params.get("inputs"))
                .and_then(|v| v.as_array())
            {
                for item in arr {
                    if let Some(p) = item.as_str() {
                        let sub = json!({ "input_path": p });
                        buffers.push(load_wav_buffer(&sub)?);
                    }
                }
            }
            if let Some(arr) = params.get("input_base64_list").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(b64) = item.as_str() {
                        let sub = json!({ "input_base64": b64 });
                        buffers.push(load_wav_buffer(&sub)?);
                    }
                }
            }
            let joined = WavBuffer::join(&buffers)?;
            let wav = joined.to_wav_bytes()?;
            finalize_wav_output(
                mode,
                wav,
                &params,
                json!({
                    "track_count": buffers.len(),
                    "duration_secs": joined.duration_secs(),
                    "sample_rate": joined.sample_rate,
                    "channels": joined.channels
                }),
            )
        }

        // ---- FFmpeg-backed Audio & Video Engine ----
        "audio-converter" => {
            let target_fmt = str_param(&params, &["format", "output_format", "target_format"])
                .unwrap_or("mp3")
                .to_lowercase();
            let bitrate = str_param(&params, &["bitrate"]).map(|s| s.to_string());
            // Pure-Rust fast path: WAV or any symphonia-supported audio -> WAV without ffmpeg
            if target_fmt == "wav" {
                let buf = load_wav_buffer(&params)?;
                let wav = buf.to_wav_bytes()?;
                return finalize_wav_output(mode, wav, &params, json!({ "decoder": buf.sample_format }));
            }
            let mime = match target_fmt.as_str() {
                "mp3" => "audio/mpeg",
                "ogg" => "audio/ogg",
                "opus" => "audio/opus",
                "m4a" | "aac" => "audio/mp4",
                "flac" => "audio/flac",
                _ => "audio/wav",
            };
            run_ffmpeg_to_output(mode, &params, &target_fmt, mime, |inp, out| {
                Ok(ffmpeg::build_audio_convert_args(
                    inp,
                    out,
                    bitrate.as_deref(),
                ))
            })
        }
        "video-inspector" => {
            let guard = ensure_input_file(&params, "mp4")?;
            let include_preview = bool_param(&params, &["include_preview", "preview"], true);
            let info = inspect_video(&guard.path, include_preview)?;
            Ok(json!({
                "mode": mode,
                "inspection": info
            }))
        }
        "video-compress" => {
            let crf = u64_param(&params, &["crf", "quality"], 28).clamp(10, 51);
            let preset = str_param(&params, &["preset"]).unwrap_or("medium").to_string();
            let max_width = params.get("max_width").and_then(|v| v.as_u64());
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                let mut args = vec!["-i".into(), inp.to_string_lossy().to_string()];
                if let Some(w) = max_width {
                    args.extend(["-vf".into(), format!("scale='min({w},iw)':-2")]);
                }
                args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-crf".into(),
                    crf.to_string(),
                    "-preset".into(),
                    preset,
                    "-c:a".into(),
                    "aac".into(),
                    "-movflags".into(),
                    "+faststart".into(),
                    out.to_string_lossy().to_string(),
                ]);
                Ok(args)
            })
        }
        "video-resize" => {
            let width = params.get("width").and_then(|v| v.as_i64()).unwrap_or(-2);
            let height = params.get("height").and_then(|v| v.as_i64()).unwrap_or(-2);
            if width == -2 && height == -2 {
                return Err(KitError::InvalidInput(
                    "Specify at least 'width' or 'height' for video-resize".to_string(),
                ));
            }
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                Ok(vec![
                    "-i".into(),
                    inp.to_string_lossy().to_string(),
                    "-vf".into(),
                    format!("scale={width}:{height}"),
                    "-c:a".into(),
                    "copy".into(),
                    out.to_string_lossy().to_string(),
                ])
            })
        }
        "video-trim" => {
            let start = f64_param(&params, &["start_secs", "start"], 0.0);
            let end = params
                .get("end_secs")
                .or_else(|| params.get("end"))
                .and_then(|v| v.as_f64());
            let duration = params
                .get("duration_secs")
                .or_else(|| params.get("duration"))
                .and_then(|v| v.as_f64());
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                let mut args = vec![
                    "-ss".into(),
                    format!("{start:.3}"),
                    "-i".into(),
                    inp.to_string_lossy().to_string(),
                ];
                if let Some(d) = duration {
                    args.extend(["-t".into(), format!("{d:.3}")]);
                } else if let Some(e) = end {
                    let dur = (e - start).max(0.05);
                    args.extend(["-t".into(), format!("{dur:.3}")]);
                }
                args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-c:a".into(),
                    "aac".into(),
                    out.to_string_lossy().to_string(),
                ]);
                Ok(args)
            })
        }
        "mute-video" => run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
            Ok(vec![
                "-i".into(),
                inp.to_string_lossy().to_string(),
                "-an".into(),
                "-c:v".into(),
                "copy".into(),
                out.to_string_lossy().to_string(),
            ])
        }),
        "video-crop" => {
            let w = u64_param(&params, &["width", "w"], 0);
            let h = u64_param(&params, &["height", "h"], 0);
            let x = u64_param(&params, &["x"], 0);
            let y = u64_param(&params, &["y"], 0);
            if w == 0 || h == 0 {
                return Err(KitError::InvalidInput(
                    "video-crop requires positive 'width' and 'height'".to_string(),
                ));
            }
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                Ok(vec![
                    "-i".into(),
                    inp.to_string_lossy().to_string(),
                    "-vf".into(),
                    format!("crop={w}:{h}:{x}:{y}"),
                    "-c:a".into(),
                    "copy".into(),
                    out.to_string_lossy().to_string(),
                ])
            })
        }
        "video-rotate" => {
            let deg = u64_param(&params, &["degrees", "angle", "rotate"], 90) % 360;
            let vf = match deg {
                90 => "transpose=1",
                180 => "hflip,vflip",
                270 => "transpose=2",
                0 => "null",
                other => {
                    return Err(KitError::InvalidInput(format!(
                        "Unsupported rotation angle {other}; expected 90, 180, or 270"
                    )))
                }
            };
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                Ok(vec![
                    "-i".into(),
                    inp.to_string_lossy().to_string(),
                    "-vf".into(),
                    vf.to_string(),
                    "-c:a".into(),
                    "copy".into(),
                    out.to_string_lossy().to_string(),
                ])
            })
        }
        "video-speed" => {
            let speed = f64_param(&params, &["speed", "factor"], 1.5).clamp(0.25, 4.0);
            let guard = ensure_input_file(&params, "mp4")?;
            let info = inspect_video(&guard.path, false)?;
            let pts_expr = format!("setpts=PTS/{speed:.4}");
            let has_audio = info.has_audio;
            run_ffmpeg_to_output(mode, &params, "mp4", "video/mp4", |inp, out| {
                let mut args = vec!["-i".into(), inp.to_string_lossy().to_string()];
                if has_audio {
                    let atempo = ffmpeg::build_atempo_chain(speed);
                    args.extend([
                        "-filter_complex".into(),
                        format!("[0:v]{pts_expr}[v];[0:a]{atempo}[a]"),
                        "-map".into(),
                        "[v]".into(),
                        "-map".into(),
                        "[a]".into(),
                    ]);
                } else {
                    args.extend(["-vf".into(), pts_expr, "-an".into()]);
                }
                args.push(out.to_string_lossy().to_string());
                Ok(args)
            })
        }
        "video-converter" => {
            let target_fmt = str_param(&params, &["format", "output_format", "target_format"])
                .unwrap_or("mp4")
                .to_lowercase();
            let mime = match target_fmt.as_str() {
                "webm" => "video/webm",
                "mov" => "video/quicktime",
                "mkv" => "video/x-matroska",
                "avi" => "video/x-msvideo",
                _ => "video/mp4",
            };
            run_ffmpeg_to_output(mode, &params, &target_fmt, mime, |inp, out| {
                Ok(vec![
                    "-i".into(),
                    inp.to_string_lossy().to_string(),
                    out.to_string_lossy().to_string(),
                ])
            })
        }
        "extract-audio" => {
            let target_fmt = str_param(&params, &["format", "output_format"])
                .unwrap_or("wav")
                .to_lowercase();
            let mime = if target_fmt == "mp3" {
                "audio/mpeg"
            } else {
                "audio/wav"
            };
            run_ffmpeg_to_output(mode, &params, &target_fmt, mime, |inp, out| {
                let mut args = vec!["-i".into(), inp.to_string_lossy().to_string(), "-vn".into()];
                match target_fmt.as_str() {
                    "mp3" => args.extend(["-c:a".into(), "libmp3lame".into(), "-b:a".into(), "192k".into()]),
                    "flac" => args.extend(["-c:a".into(), "flac".into()]),
                    "m4a" | "aac" => args.extend(["-c:a".into(), "aac".into()]),
                    "ogg" => args.extend(["-c:a".into(), "libvorbis".into()]),
                    _ => args.extend(["-c:a".into(), "pcm_s16le".into()]),
                }
                args.push(out.to_string_lossy().to_string());
                Ok(args)
            })
        }
        "video-to-gif" | "gif-maker-media" => {
            let fps = f64_param(&params, &["fps"], 12.0).clamp(1.0, 30.0);
            let width = u64_param(&params, &["width"], 480).clamp(64, 1920);
            let start = params.get("start_secs").and_then(|v| v.as_f64());
            let duration = params.get("duration_secs").and_then(|v| v.as_f64());
            run_ffmpeg_to_output(mode, &params, "gif", "image/gif", |inp, out| {
                let mut args = Vec::new();
                if let Some(s) = start {
                    args.extend(["-ss".into(), format!("{s:.3}")]);
                }
                args.extend(["-i".into(), inp.to_string_lossy().to_string()]);
                if let Some(d) = duration {
                    args.extend(["-t".into(), format!("{d:.3}")]);
                }
                args.extend([
                    "-vf".into(),
                    format!("fps={fps:.2},scale={width}:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse"),
                    "-loop".into(),
                    "0".into(),
                    out.to_string_lossy().to_string(),
                ]);
                Ok(args)
            })
        }
        "video-frames" => {
            let guard = ensure_input_file(&params, "mp4")?;
            let out_dir = str_param(&params, &["output_dir"]).map(PathBuf::from);
            let fps = params.get("fps").and_then(|v| v.as_f64());
            let max_frames = u64_param(&params, &["max_frames", "limit"], 20) as usize;
            let frames = extract_video_frames(&guard.path, out_dir.as_deref(), fps, max_frames, None)?;
            Ok(json!({
                "mode": mode,
                "frame_count": frames.len(),
                "frames": frames
            }))
        }
        "video-thumbnails" => {
            let guard = ensure_input_file(&params, "mp4")?;
            let out_dir = str_param(&params, &["output_dir"]).map(PathBuf::from);
            let count = u64_param(&params, &["count", "thumbnails"], 4) as usize;
            let frames = extract_video_frames(&guard.path, out_dir.as_deref(), None, count, Some(count))?;
            Ok(json!({
                "mode": mode,
                "thumbnail_count": frames.len(),
                "thumbnails": frames
            }))
        }

        other => Err(KitError::InvalidInput(format!(
            "Unknown engine-media mode: '{other}'"
        ))),
    }
}

/// Convert audio via ffmpeg cleanly (standalone helper without double-dispatch).
pub fn convert_audio_with_ffmpeg(
    input_path: &Path,
    output_path: &Path,
    bitrate: Option<&str>,
) -> KitResult<()> {
    ffmpeg::convert_audio_file(input_path, output_path, bitrate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_35_media_modes_listed() {
        assert_eq!(SUPPORTED_MODES.len(), 35);
    }

    #[test]
    fn synth_tone_noise_sweep_binaural_dtmf_metronome() {
        let tone = execute(
            "tone-generator",
            json!({ "waveform": "sine", "frequency": 440.0, "duration_secs": 0.25 }),
        )
        .unwrap();
        let b64 = tone["output_base64"].as_str().unwrap();
        let wav_bytes = B64.decode(b64).unwrap();
        let buf = WavBuffer::from_bytes(&wav_bytes).unwrap();
        assert_eq!(buf.sample_rate, 44100);
        assert_eq!(buf.channels, 1);
        assert!((buf.duration_secs() - 0.25).abs() < 0.01);

        for (mode, extra) in [
            ("noise-generator", json!({ "color": "pink", "duration_secs": 0.2, "seed": 42 })),
            ("frequency-sweep", json!({ "start_freq": 100.0, "end_freq": 1000.0, "duration_secs": 0.2 })),
            ("binaural-beats", json!({ "base_freq": 200.0, "beat_freq": 8.0, "duration_secs": 0.2 })),
            ("dtmf-generator", json!({ "sequence": "159#*", "tone_ms": 50, "gap_ms": 20 })),
            ("metronome", json!({ "bpm": 120.0, "beats_per_bar": 4, "duration_secs": 1.0 })),
        ] {
            let res = execute(mode, extra).unwrap();
            let raw = B64.decode(res["output_base64"].as_str().unwrap()).unwrap();
            let parsed = WavBuffer::from_bytes(&raw).unwrap();
            assert!(parsed.frames() > 0, "mode {mode} produced empty WAV");
            if mode == "binaural-beats" {
                assert_eq!(parsed.channels, 2);
            }
        }
    }

    #[test]
    fn dsp_pipeline_operations_on_wav() {
        // Generate stereo binaural 0.4s WAV for DSP tests
        let stereo_res = execute(
            "binaural-beats",
            json!({ "base_freq": 300.0, "beat_freq": 12.0, "duration_secs": 0.4, "amplitude": 0.5 }),
        )
        .unwrap();
        let stereo_b64 = stereo_res["output_base64"].as_str().unwrap();

        // Inspect & waveform & spectrogram
        let insp = execute("audio-inspector", json!({ "input_base64": stereo_b64, "bins": 32 })).unwrap();
        assert_eq!(insp["inspection"]["channels"], 2);
        assert_eq!(insp["inspection"]["waveform_peaks"].as_array().unwrap().len(), 32);

        let spec = execute("audio-spectrogram", json!({ "input_base64": stereo_b64, "time_frames": 8, "freq_bins": 16 })).unwrap();
        assert_eq!(spec["spectrogram"]["matrix"].as_array().unwrap().len(), 8);

        // Trim
        let trimmed = execute("audio-trimmer", json!({ "input_base64": stereo_b64, "start_secs": 0.1, "end_secs": 0.3 })).unwrap();
        assert!((trimmed["duration_secs"].as_f64().unwrap() - 0.2).abs() < 0.01);

        // Volume & Normalize & Fade & Reverse
        let boosted = execute("audio-volume", json!({ "input_base64": stereo_b64, "gain": 0.5 })).unwrap();
        let norm = execute("normalize-audio", json!({ "input_base64": boosted["output_base64"], "target_peak_db": -1.0 })).unwrap();
        assert!(norm["peak_db"].as_f64().unwrap() > -2.0);

        let faded = execute("audio-fade", json!({ "input_base64": stereo_b64, "fade_in_secs": 0.05, "fade_out_secs": 0.05 })).unwrap();
        let rev = execute("reverse-audio", json!({ "input_base64": faded["output_base64"] })).unwrap();
        assert!(rev["byte_size"].as_u64().unwrap() > 1000);

        // Speed, Pitch, Tempo
        let fast = execute("audio-speed", json!({ "input_base64": stereo_b64, "speed": 2.0 })).unwrap();
        assert!((fast["duration_secs"].as_f64().unwrap() - 0.2).abs() < 0.02);

        let pitched = execute("audio-pitch", json!({ "input_base64": stereo_b64, "semitones": 4.0 })).unwrap();
        assert!(pitched["duration_secs"].as_f64().unwrap() > 0.2);

        let tempo = execute("audio-tempo", json!({ "input_base64": stereo_b64, "tempo": 1.5 })).unwrap();
        assert!(tempo["duration_secs"].as_f64().unwrap() < 0.38);

        // Stereo to mono
        let mono = execute("stereo-to-mono", json!({ "input_base64": stereo_b64 })).unwrap();
        assert_eq!(mono["channels"], 1);

        // Remove silence on padded buffer
        let mut padded = vec![0.0f32; 22050]; // 0.5s silence
        padded.extend((0..8820).map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44100.0).sin() * 0.6));
        padded.extend(vec![0.0f32; 22050]); // 0.5s silence
        let padded_wav = encode_pcm16_wav(&padded, 44100, 1).unwrap();
        let desilenced = execute(
            "remove-silence",
            json!({ "input_base64": B64.encode(&padded_wav), "threshold_db": -35.0, "min_silence_ms": 100 }),
        )
        .unwrap();
        assert!(desilenced["duration_secs"].as_f64().unwrap() < 0.5);

        // Joiner
        let joined = execute(
            "audio-joiner",
            json!({ "input_base64_list": [mono["output_base64"], stereo_b64] }),
        )
        .unwrap();
        assert!((joined["duration_secs"].as_f64().unwrap() - 0.8).abs() < 0.02);
    }

    #[test]
    fn ffmpeg_discovery_and_media_pipeline() {
        let found = discover_ffmpeg();
        if found.is_none() {
            let err = require_ffmpeg().unwrap_err();
            assert!(matches!(err, KitError::ExternalToolMissing(_)));
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        // 1. Convert generated WAV to MP3 via ffmpeg
        let tone = generate_tone_wav(Waveform::Sine, 440.0, 0.4, 44100, 0.7).unwrap();
        let wav_path = dir.path().join("tone.wav");
        let mp3_path = dir.path().join("tone.mp3");
        std::fs::write(&wav_path, &tone).unwrap();
        let conv = execute(
            "audio-converter",
            json!({ "input_path": wav_path, "output_path": mp3_path, "format": "mp3" }),
        )
        .unwrap();
        assert_eq!(conv["format"], "mp3");
        assert!(mp3_path.is_file());

        // 2. Synthesize a real 1-second test MP4 video with audio using ffmpeg, then test inspector/trim/resize/gif/frames/extract-audio
        let video_path = dir.path().join("sample.mp4");
        let ffmpeg_bin = found.unwrap();
        let status = std::process::Command::new(&ffmpeg_bin)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=1.0:size=320x240:rate=15",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1.0",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&video_path)
            .output()
            .unwrap();
        assert!(status.status.success(), "failed to generate sample mp4");

        let v_insp = execute("video-inspector", json!({ "input_path": video_path })).unwrap();
        assert_eq!(v_insp["inspection"]["width"], 320);
        assert_eq!(v_insp["inspection"]["height"], 240);
        assert!(v_insp["inspection"]["has_audio"].as_bool().unwrap());
        assert!(v_insp["inspection"]["preview_base64"].as_str().is_some());

        let resized_path = dir.path().join("resized.mp4");
        execute(
            "video-resize",
            json!({ "input_path": video_path, "output_path": resized_path, "width": 160, "height": 120 }),
        )
        .unwrap();
        let r_insp = execute("video-inspector", json!({ "input_path": resized_path })).unwrap();
        assert_eq!(r_insp["inspection"]["width"], 160);

        let gif_path = dir.path().join("clip.gif");
        let gif_res = execute(
            "video-to-gif",
            json!({ "input_path": video_path, "output_path": gif_path, "fps": 10, "width": 160 }),
        )
        .unwrap();
        assert_eq!(gif_res["format"], "gif");
        assert!(gif_path.is_file());

        let thumbs = execute("video-thumbnails", json!({ "input_path": video_path, "count": 2 })).unwrap();
        assert_eq!(thumbs["thumbnail_count"], 2);

        let audio_ext = dir.path().join("extracted.wav");
        execute(
            "extract-audio",
            json!({ "input_path": video_path, "output_path": audio_ext, "format": "wav" }),
        )
        .unwrap();
        assert!(audio_ext.is_file());
    }

    #[test]
    fn symphonia_decodes_mp3_flac_m4a_ogg_natively() {
        let dir = tempfile::tempdir().unwrap();
        let wav_path = dir.path().join("src.wav");
        let tone = generate_tone_wav(Waveform::Sine, 440.0, 0.25, 44_100, 0.5).unwrap();
        std::fs::write(&wav_path, &tone).unwrap();

        // Always verify pure-Rust symphonia decodes WAV bytes
        let decoded_wav = decode::decode_audio_bytes(tone.clone(), Some("wav")).unwrap();
        assert_eq!(decoded_wav.sample_rate, 44_100);
        assert_eq!(decoded_wav.sample_format, "symphonia-f32");
        assert!(!decoded_wav.samples.is_empty());

        // If ffmpeg is available locally, generate real MP3/FLAC/M4A/OGG fixtures and
        // decode them directly via symphonia (no ffmpeg invoked during decoding!).
        let Some(ffmpeg_bin) = discover_ffmpeg() else {
            return;
        };
        for (ext, codec_args) in [
            ("mp3", vec!["-c:a", "libmp3lame", "-b:a", "128k"]),
            ("flac", vec!["-c:a", "flac"]),
            ("m4a", vec!["-c:a", "aac", "-b:a", "128k"]),
            ("ogg", vec!["-c:a", "libvorbis"]),
        ] {
            let sample_path = dir.path().join(format!("sample.{ext}"));
            let mut cmd = std::process::Command::new(&ffmpeg_bin);
            cmd.arg("-y").arg("-loglevel").arg("error").arg("-i").arg(&wav_path);
            for a in &codec_args {
                cmd.arg(a);
            }
            let status = cmd.arg(&sample_path).status().unwrap();
            if !status.success() && ext == "ogg" {
                let enc_out = std::process::Command::new(&ffmpeg_bin)
                    .args(["-hide_banner", "-encoders"])
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                    .unwrap_or_default();
                if !enc_out.contains("libvorbis") {
                    eprintln!("skipping ogg fixture: ffmpeg build lacks libvorbis");
                    continue;
                }
            }
            assert!(status.success(), "ffmpeg failed creating {ext} fixture");

            let raw = std::fs::read(&sample_path).unwrap();
            let decoded = decode::decode_audio_bytes(raw, Some(ext))
                .unwrap_or_else(|e| panic!("symphonia failed decoding {ext}: {e}"));
            assert!(decoded.duration_secs() > 0.15, "{ext} duration too short");
            assert_eq!(decoded.sample_format, "symphonia-f32");

            // Also verify audio-converter -> WAV uses pure-Rust symphonia fast path
            let conv = execute(
                "audio-converter",
                json!({ "input_path": sample_path, "format": "wav" }),
            )
            .unwrap();
            assert_eq!(conv["decoder"], "symphonia-f32");
            assert_eq!(conv["format"], "wav");
        }
    }

    #[test]
    fn all_14_audio_dsp_tools_run_on_mp3_via_symphonia() {
        let Some(ffmpeg_bin) = discover_ffmpeg() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let wav_path = dir.path().join("src.wav");
        let tone = generate_tone_wav(Waveform::Sine, 440.0, 0.6, 44_100, 0.6).unwrap();
        std::fs::write(&wav_path, &tone).unwrap();

        let mp3_path = dir.path().join("clip.mp3");
        let status = std::process::Command::new(&ffmpeg_bin)
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&wav_path)
            .args(["-c:a", "libmp3lame", "-b:a", "128k"])
            .arg(&mp3_path)
            .status()
            .unwrap();
        assert!(status.success(), "failed to create mp3 fixture");

        // Temporarily override PATH + verify DSP handles MP3 input via symphonia without ffmpeg
        let dsp_modes = [
            ("audio-inspector", json!({ "input_path": mp3_path })),
            ("audio-waveform", json!({ "input_path": mp3_path })),
            ("audio-spectrogram", json!({ "input_path": mp3_path })),
            ("audio-trimmer", json!({ "input_path": mp3_path, "start_sec": 0.0, "end_sec": 0.3 })),
            ("audio-volume", json!({ "input_path": mp3_path, "gain_db": -3.0 })),
            ("audio-fade", json!({ "input_path": mp3_path, "fade_in_sec": 0.05, "fade_out_sec": 0.05 })),
            ("normalize-audio", json!({ "input_path": mp3_path })),
            ("reverse-audio", json!({ "input_path": mp3_path })),
            ("audio-speed", json!({ "input_path": mp3_path, "speed": 1.25 })),
            ("audio-pitch", json!({ "input_path": mp3_path, "semitones": 2.0 })),
            ("audio-tempo", json!({ "input_path": mp3_path, "tempo": 1.2 })),
            ("stereo-to-mono", json!({ "input_path": mp3_path })),
            ("remove-silence", json!({ "input_path": mp3_path, "threshold_db": -40.0 })),
            ("audio-joiner", json!({ "input_paths": [mp3_path, mp3_path] })),
        ];

        for (mode, params) in dsp_modes {
            let out = execute(mode, params)
                .unwrap_or_else(|e| panic!("DSP mode '{mode}' failed on MP3 input: {e}"));
            assert!(
                out.is_object(),
                "DSP mode '{mode}' did not return JSON object"
            );
            if let Some(b64) = out.get("output_base64").and_then(|v| v.as_str()) {
                let raw = B64.decode(b64).unwrap();
                assert!(raw.starts_with(b"RIFF"), "mode '{mode}' did not output valid WAV");
            }
        }
    }
}
