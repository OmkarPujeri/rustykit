use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rustykit_core::{KitError, KitResult};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct VideoInspection {
    pub path: String,
    pub format: String,
    pub duration_secs: Option<f64>,
    pub bitrate_kbps: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_sample_rate: Option<u32>,
    pub has_audio: bool,
    pub preview_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtractedFrame {
    pub index: usize,
    pub path: Option<String>,
    pub byte_size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
}

fn find_binary(name: &str) -> Option<PathBuf> {
    rustykit_core::find_binary(name)
}

pub fn discover_ffmpeg() -> Option<PathBuf> {
    find_binary("ffmpeg")
}

pub fn discover_ffprobe() -> Option<PathBuf> {
    find_binary("ffprobe")
}

pub fn require_ffmpeg() -> KitResult<PathBuf> {
    discover_ffmpeg().ok_or_else(|| {
        KitError::ExternalToolMissing(
            "ffmpeg is required for video processing and compressed audio encoding; install it via Optional Packs, `brew install ffmpeg` (macOS), or `winget install Gyan.FFmpeg` (Windows)".to_string(),
        )
    })
}

pub fn run_ffmpeg(args: &[String]) -> KitResult<String> {
    let bin = require_ffmpeg()?;
    let output = Command::new(&bin)
        .arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .args(args)
        .output()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed to launch ffmpeg: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(KitError::ExecutionFailed(format!(
            "ffmpeg exited with {}: {}",
            output.status, stderr
        )));
    }
    Ok(String::from_utf8_lossy(&output.stderr).to_string())
}

pub fn decode_to_wav_bytes(input_path: &Path) -> KitResult<Vec<u8>> {
    let temp = tempfile::Builder::new()
        .suffix(".wav")
        .tempfile()
        .map_err(KitError::Io)?;
    let out_path = temp.path().to_string_lossy().to_string();
    let args = vec![
        "-i".to_string(),
        input_path.to_string_lossy().to_string(),
        "-vn".to_string(),
        "-acodec".to_string(),
        "pcm_s16le".to_string(),
        out_path,
    ];
    run_ffmpeg(&args)?;
    std::fs::read(temp.path()).map_err(KitError::Io)
}

fn parse_hms_duration(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let sec: f64 = parts[2].parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn parse_dimensions_token(token: &str) -> Option<(u32, u32)> {
    let clean = token.trim().trim_end_matches(',');
    let (w_str, h_str) = clean.split_once('x')?;
    // Sometimes ffmpeg appends SAR/DAR like "1280x720 [SAR ...]"
    let h_digits: String = h_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let w: u32 = w_str.parse().ok()?;
    let h: u32 = h_digits.parse().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

pub fn inspect_video(input_path: &Path, include_preview: bool) -> KitResult<VideoInspection> {
    if !input_path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Media file does not exist: {}",
            input_path.display()
        )));
    }

    let mut info = if let Some(ffprobe) = discover_ffprobe() {
        inspect_with_ffprobe(&ffprobe, input_path)?
    } else {
        inspect_with_ffmpeg_stderr(input_path)?
    };

    if include_preview {
        if let Ok(temp) = tempfile::Builder::new().suffix(".png").tempfile() {
            let seek_ts = info.duration_secs.map(|d| (d * 0.1).min(2.0)).unwrap_or(0.0);
            let args = vec![
                "-ss".to_string(),
                format!("{seek_ts:.3}"),
                "-i".to_string(),
                input_path.to_string_lossy().to_string(),
                "-vframes".to_string(),
                "1".to_string(),
                temp.path().to_string_lossy().to_string(),
            ];
            if run_ffmpeg(&args).is_ok() {
                if let Ok(bytes) = std::fs::read(temp.path()) {
                    if !bytes.is_empty() {
                        info.preview_base64 = Some(B64.encode(&bytes));
                    }
                }
            }
        }
    }

    Ok(info)
}

fn inspect_with_ffprobe(ffprobe: &Path, input_path: &Path) -> KitResult<VideoInspection> {
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(input_path)
        .output()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed to launch ffprobe: {e}")))?;

    if !out.status.success() {
        return inspect_with_ffmpeg_stderr(input_path);
    }

    let json: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| KitError::ParseError(format!("Invalid ffprobe JSON output: {e}")))?;

    let format = json
        .pointer("/format/format_name")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let duration_secs = json
        .pointer("/format/duration")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<f64>().ok());
    let bitrate_kbps = json
        .pointer("/format/bit_rate")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<u64>().ok())
        .map(|b| b / 1000);

    let mut width = None;
    let mut height = None;
    let mut fps = None;
    let mut video_codec = None;
    let mut audio_codec = None;
    let mut audio_sample_rate = None;
    let mut has_audio = false;

    if let Some(streams) = json.get("streams").and_then(|s| s.as_array()) {
        for s in streams {
            match s.get("codec_type").and_then(|v| v.as_str()) {
                Some("video") if video_codec.is_none() => {
                    video_codec = s
                        .get("codec_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    width = s.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
                    height = s.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                    if let Some(rate) = s.get("r_frame_rate").and_then(|v| v.as_str()) {
                        if let Some((num, den)) = rate.split_once('/') {
                            if let (Ok(n), Ok(d)) = (num.parse::<f64>(), den.parse::<f64>()) {
                                if d > 0.0 {
                                    fps = Some((n / d * 100.0).round() / 100.0);
                                }
                            }
                        }
                    }
                }
                Some("audio") if !has_audio => {
                    has_audio = true;
                    audio_codec = s
                        .get("codec_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    audio_sample_rate = s
                        .get("sample_rate")
                        .and_then(|v| v.as_str())
                        .and_then(|s| s.parse::<u32>().ok());
                }
                _ => {}
            }
        }
    }

    Ok(VideoInspection {
        path: input_path.to_string_lossy().to_string(),
        format,
        duration_secs,
        bitrate_kbps,
        width,
        height,
        fps,
        video_codec,
        audio_codec,
        audio_sample_rate,
        has_audio,
        preview_base64: None,
    })
}

fn inspect_with_ffmpeg_stderr(input_path: &Path) -> KitResult<VideoInspection> {
    let bin = require_ffmpeg()?;
    let output = Command::new(&bin)
        .arg("-hide_banner")
        .arg("-i")
        .arg(input_path)
        .output()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed to launch ffmpeg: {e}")))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("No such file") || stderr.contains("Invalid data found") {
        return Err(KitError::ParseError(format!(
            "Failed to probe media file '{}': {}",
            input_path.display(),
            stderr.lines().last().unwrap_or("unknown error")
        )));
    }

    let mut format = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("unknown")
        .to_lowercase();
    let mut duration_secs = None;
    let mut bitrate_kbps = None;
    let mut width = None;
    let mut height = None;
    let mut fps = None;
    let mut video_codec = None;
    let mut audio_codec = None;
    let mut audio_sample_rate = None;
    let mut has_audio = false;

    for line in stderr.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Input #0,") {
            if let Some((fmt_part, _)) = rest.split_once(", from ") {
                format = fmt_part.trim().to_string();
            }
        }
        if trimmed.starts_with("Duration:") {
            if let Some(dur_part) = trimmed.strip_prefix("Duration:") {
                if let Some((hms, _)) = dur_part.split_once(',') {
                    duration_secs = parse_hms_duration(hms);
                }
            }
            if let Some(br_idx) = trimmed.find("bitrate:") {
                let br_rest = trimmed[br_idx + "bitrate:".len()..].trim();
                if let Some(num_str) = br_rest.split_whitespace().next() {
                    bitrate_kbps = num_str.parse::<u64>().ok();
                }
            }
        }
        if trimmed.contains("Video:") && video_codec.is_none() {
            if let Some(idx) = trimmed.find("Video:") {
                let rest = trimmed[idx + "Video:".len()..].trim();
                let parts: Vec<&str> = rest.split(',').collect();
                if let Some(first) = parts.first() {
                    video_codec = first.split_whitespace().next().map(|s| s.to_string());
                }
                for part in &parts {
                    for token in part.split_whitespace() {
                        if width.is_none() {
                            if let Some((w, h)) = parse_dimensions_token(token) {
                                width = Some(w);
                                height = Some(h);
                            }
                        }
                    }
                    if part.contains("fps") {
                        if let Some(num) = part.split_whitespace().next() {
                            fps = num.parse::<f64>().ok();
                        }
                    }
                }
            }
        }
        if trimmed.contains("Audio:") && !has_audio {
            has_audio = true;
            if let Some(idx) = trimmed.find("Audio:") {
                let rest = trimmed[idx + "Audio:".len()..].trim();
                let parts: Vec<&str> = rest.split(',').collect();
                if let Some(first) = parts.first() {
                    audio_codec = first.split_whitespace().next().map(|s| s.to_string());
                }
                for part in &parts {
                    let t = part.trim();
                    if t.ends_with("Hz") {
                        if let Some(hz_str) = t.split_whitespace().next() {
                            audio_sample_rate = hz_str.parse::<u32>().ok();
                        }
                    }
                }
            }
        }
    }

    Ok(VideoInspection {
        path: input_path.to_string_lossy().to_string(),
        format,
        duration_secs,
        bitrate_kbps,
        width,
        height,
        fps,
        video_codec,
        audio_codec,
        audio_sample_rate,
        has_audio,
        preview_base64: None,
    })
}

pub fn build_atempo_chain(speed: f64) -> String {
    let mut rem = speed;
    let mut filters = Vec::new();
    while rem > 2.0 {
        filters.push("atempo=2.0".to_string());
        rem /= 2.0;
    }
    while rem < 0.5 {
        filters.push("atempo=0.5".to_string());
        rem /= 0.5;
    }
    filters.push(format!("atempo={rem:.4}"));
    filters.join(",")
}

/// Returns the best available OGG audio encoder flags for the installed `ffmpeg`.
///
/// Order of preference:
/// 1. `libvorbis` (widest compatibility, full channel support)
/// 2. `vorbis` with `-strict -2 -ac 2` (built-in FFmpeg Vorbis encoder, stereo-only)
/// 3. `libopus` (valid OGG/Opus container when no Vorbis encoder is compiled in)
pub fn ogg_encoder_args() -> &'static [&'static str] {
    static ENCODER: OnceLock<&'static [&'static str]> = OnceLock::new();
    ENCODER.get_or_init(|| {
        let output = discover_ffmpeg()
            .and_then(|bin| {
                Command::new(bin)
                    .args(["-hide_banner", "-encoders"])
                    .output()
                    .ok()
            })
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let has_encoder = |name: &str| {
            output
                .lines()
                .filter_map(|line| line.split_whitespace().nth(1))
                .any(|enc| enc == name)
        };

        if has_encoder("libvorbis") {
            &["-c:a", "libvorbis"]
        } else if has_encoder("vorbis") {
            &["-c:a", "vorbis", "-strict", "-2", "-ac", "2"]
        } else if has_encoder("libopus") {
            &["-c:a", "libopus"]
        } else {
            &["-c:a", "libvorbis"]
        }
    })
}

pub fn build_audio_convert_args(
    input_path: &Path,
    output_path: &Path,
    bitrate: Option<&str>,
) -> Vec<String> {
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("wav")
        .to_lowercase();
    let mut args = vec!["-i".to_string(), input_path.to_string_lossy().to_string()];
    match ext.as_str() {
        "mp3" => {
            args.extend(["-c:a".into(), "libmp3lame".into()]);
            args.extend(["-b:a".into(), bitrate.unwrap_or("192k").to_string()]);
        }
        "ogg" => {
            args.extend(ogg_encoder_args().iter().map(|s| (*s).to_string()));
            args.extend(["-b:a".into(), bitrate.unwrap_or("160k").to_string()]);
        }
        "opus" => {
            args.extend(["-c:a".into(), "libopus".into()]);
            args.extend(["-b:a".into(), bitrate.unwrap_or("160k").to_string()]);
        }
        "m4a" | "aac" => {
            args.extend(["-c:a".into(), "aac".into()]);
            args.extend(["-b:a".into(), bitrate.unwrap_or("192k").to_string()]);
        }
        "flac" => {
            args.extend(["-c:a".into(), "flac".into()]);
        }
        _ => {
            args.extend(["-c:a".into(), "pcm_s16le".into()]);
        }
    }
    args.push(output_path.to_string_lossy().to_string());
    args
}

pub fn convert_audio_file(
    input_path: &Path,
    output_path: &Path,
    bitrate: Option<&str>,
) -> KitResult<()> {
    let args = build_audio_convert_args(input_path, output_path, bitrate);
    run_ffmpeg(&args)?;
    Ok(())
}

pub fn extract_video_frames(
    input_path: &Path,
    output_dir: Option<&Path>,
    fps: Option<f64>,
    max_frames: usize,
    evenly_spaced_count: Option<usize>,
) -> KitResult<Vec<ExtractedFrame>> {
    let temp_dir;
    let target_dir = match output_dir {
        Some(dir) => {
            std::fs::create_dir_all(dir).map_err(KitError::Io)?;
            dir.to_path_buf()
        }
        None => {
            temp_dir = tempfile::tempdir().map_err(KitError::Io)?;
            temp_dir.path().to_path_buf()
        }
    };

    let include_b64 = output_dir.is_none();
    if let Some(count) = evenly_spaced_count {
        let count = count.clamp(1, 50);
        let info = inspect_video(input_path, false)?;
        let dur = info.duration_secs.unwrap_or(1.0).max(0.1);
        let mut frames = Vec::with_capacity(count);
        for i in 0..count {
            let ts = if count == 1 {
                dur * 0.25
            } else {
                dur * (i as f64 + 0.5) / (count as f64)
            };
            let out_file = target_dir.join(format!("thumb_{:03}.png", i + 1));
            let args = vec![
                "-ss".to_string(),
                format!("{ts:.3}"),
                "-i".to_string(),
                input_path.to_string_lossy().to_string(),
                "-vframes".to_string(),
                "1".to_string(),
                out_file.to_string_lossy().to_string(),
            ];
            run_ffmpeg(&args)?;
            let bytes = std::fs::read(&out_file).map_err(KitError::Io)?;
            frames.push(ExtractedFrame {
                index: i + 1,
                path: output_dir.map(|_| out_file.to_string_lossy().to_string()),
                byte_size: bytes.len(),
                base64: if include_b64 {
                    Some(B64.encode(&bytes))
                } else {
                    None
                },
            });
        }
        return Ok(frames);
    }

    let rate = fps.unwrap_or(1.0).clamp(0.1, 60.0);
    let pattern = target_dir.join("frame_%04d.png");
    let args = vec![
        "-i".to_string(),
        input_path.to_string_lossy().to_string(),
        "-vf".to_string(),
        format!("fps={rate:.3}"),
        "-frames:v".to_string(),
        max_frames.clamp(1, 200).to_string(),
        pattern.to_string_lossy().to_string(),
    ];
    run_ffmpeg(&args)?;

    let mut entries: Vec<PathBuf> = std::fs::read_dir(&target_dir)
        .map_err(KitError::Io)?
        .filter_map(|e| e.ok().map(|de| de.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
        .collect();
    entries.sort();

    let mut frames = Vec::with_capacity(entries.len());
    for (idx, p) in entries.into_iter().enumerate() {
        let bytes = std::fs::read(&p).map_err(KitError::Io)?;
        frames.push(ExtractedFrame {
            index: idx + 1,
            path: output_dir.map(|_| p.to_string_lossy().to_string()),
            byte_size: bytes.len(),
            base64: if include_b64 {
                Some(B64.encode(&bytes))
            } else {
                None
            },
        });
    }
    Ok(frames)
}
