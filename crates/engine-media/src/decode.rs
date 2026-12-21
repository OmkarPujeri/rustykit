use std::io::Cursor;

use rustykit_core::{KitError, KitResult};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::dsp::WavBuffer;

/// Maximum decoded sample count (~180 MB of f32) to guard against malformed inputs.
const MAX_DECODED_SAMPLES: usize = 45_000_000;

/// Decode MP3, M4A/AAC/ALAC, FLAC, OGG/Vorbis, or WAV audio bytes purely in Rust
/// using `symphonia`, returning interleaved normalized `f32` samples in `[-1.0, 1.0]`.
pub fn decode_audio_bytes(bytes: Vec<u8>, extension_hint: Option<&str>) -> KitResult<WavBuffer> {
    if bytes.is_empty() {
        return Err(KitError::InvalidInput("Audio input is empty".to_string()));
    }

    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = extension_hint {
        let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        if !cleaned.is_empty() {
            hint.with_extension(&cleaned);
        }
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| KitError::ParseError(format!("Unsupported or invalid audio container: {e}")))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| KitError::ParseError("No decodable audio track found".to_string()))?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| KitError::UnsupportedFormat(format!("Unsupported audio codec: {e}")))?;

    let mut sample_rate = codec_params.sample_rate.unwrap_or(0);
    let mut channels = codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(0);
    let mut samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                if !samples.is_empty() {
                    break;
                }
                return Err(KitError::ParseError(format!(
                    "Failed reading audio packet: {e}"
                )));
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                if !samples.is_empty() {
                    break;
                }
                return Err(KitError::ParseError(format!(
                    "Failed decoding audio frame: {e}"
                )));
            }
        };

        let spec = *decoded.spec();
        if sample_rate == 0 {
            sample_rate = spec.rate;
        }
        if channels == 0 {
            channels = spec.channels.count() as u16;
        }

        let buf = sample_buf.get_or_insert_with(|| {
            SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
        });
        if buf.capacity() < decoded.frames() * spec.channels.count() {
            *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);

        let chunk = buf.samples();
        if samples.len().saturating_add(chunk.len()) > MAX_DECODED_SAMPLES {
            return Err(KitError::InvalidInput(
                "Decoded audio exceeds rustyKit's safe in-memory limit".to_string(),
            ));
        }
        samples.extend(chunk.iter().map(|s| s.clamp(-1.0, 1.0)));
    }

    if sample_rate == 0 || channels == 0 || samples.is_empty() {
        return Err(KitError::ParseError(
            "Audio stream contained no decodable samples".to_string(),
        ));
    }

    Ok(WavBuffer {
        sample_rate,
        channels,
        bits_per_sample: 16,
        sample_format: "symphonia-f32",
        samples,
    })
}
