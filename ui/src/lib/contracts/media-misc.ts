import {
  ANY_FILTER,
  AUDIO_FILTER,
  VIDEO_FILTER,
  ZIP_FILTER,
  chk,
  fileContract,
  multiFileContract,
  num,
  rng,
  seg,
  sel,
  txt,
  type ToolContract,
} from "../toolContract";

const audio = (action: string, fields: Parameters<typeof fileContract>[2] = [], extra: Partial<ToolContract> = {}) =>
  fileContract(AUDIO_FILTER, action, fields, { resultKind: "audio", outputExt: "wav", ...extra });
const video = (action: string, fields: Parameters<typeof fileContract>[2] = [], extra: Partial<ToolContract> = {}) =>
  fileContract(VIDEO_FILTER, action, fields, { resultKind: "video", outputExt: "mp4", ...extra });
const FFMPEG = "Requires ffmpeg on your PATH.";

export const MEDIA_MISC_CONTRACTS: Record<string, ToolContract> = {
  /* -------------------------------- Media -------------------------------- */
  "tone-generator": {
    input: "none",
    action: "Generate tone",
    fields: [
      seg("waveform", "Waveform", [["sine", "Sine"], ["square", "Square"], ["sawtooth", "Saw"], ["triangle", "Triangle"]], { defaultValue: "sine" }),
      num("frequency", "Frequency", { defaultValue: 440, min: 20, max: 20000, unit: "Hz" }),
      num("duration_secs", "Duration", { defaultValue: 2, min: 0.05, max: 60, step: 0.1, unit: "s" }),
      rng("amplitude", "Volume", 0, 1, { defaultValue: 0.8, step: 0.05 }),
      num("sample_rate", "Sample rate", { defaultValue: 44100, min: 8000, max: 192000, unit: "Hz" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  "noise-generator": {
    input: "none",
    action: "Generate noise",
    fields: [
      sel("color", "Noise color", [["white", "White"], ["pink", "Pink"], ["brown", "Brown"]], { defaultValue: "white" }),
      num("duration_secs", "Duration", { defaultValue: 2, min: 0.05, max: 60, step: 0.1, unit: "s" }),
      rng("amplitude", "Volume", 0, 1, { defaultValue: 0.6, step: 0.05 }),
      num("seed", "Seed", { placeholder: "Random" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  "frequency-sweep": {
    input: "none",
    action: "Generate sweep",
    fields: [
      num("start_freq", "Start frequency", { defaultValue: 20, min: 1, max: 20000, unit: "Hz" }),
      num("end_freq", "End frequency", { defaultValue: 2000, min: 1, max: 20000, unit: "Hz" }),
      num("duration_secs", "Duration", { defaultValue: 2, min: 0.05, max: 60, step: 0.1, unit: "s" }),
      seg("curve", "Curve", [["log", "Logarithmic"], ["linear", "Linear"]], { defaultValue: "log" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  "binaural-beats": {
    input: "none",
    action: "Generate binaural beat",
    fields: [
      num("base_freq", "Carrier frequency", { defaultValue: 200, min: 20, max: 2000, unit: "Hz" }),
      num("beat_freq", "Beat frequency", { defaultValue: 10, min: 0.5, max: 40, step: 0.1, unit: "Hz" }),
      num("duration_secs", "Duration", { defaultValue: 2, min: 0.05, max: 300, step: 0.1, unit: "s" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  "dtmf-generator": {
    input: "none",
    action: "Generate DTMF tones",
    fields: [
      txt("sequence", "Key sequence", { defaultValue: "123456789*0#" }),
      num("tone_ms", "Tone length", { defaultValue: 150, min: 20, max: 2000, unit: "ms" }),
      num("gap_ms", "Gap", { defaultValue: 50, min: 0, max: 2000, unit: "ms" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  metronome: {
    input: "none",
    action: "Generate metronome",
    fields: [
      num("bpm", "Tempo", { defaultValue: 120, min: 20, max: 300, unit: "BPM" }),
      num("beats_per_bar", "Beats per bar", { defaultValue: 4, min: 1, max: 16 }),
      num("duration_secs", "Duration", { defaultValue: 4, min: 0.1, max: 120, step: 0.5, unit: "s" }),
    ],
    resultKind: "audio",
    outputExt: "wav",
  },
  "audio-inspector": audio("Inspect audio", [
    num("bins", "Waveform bins", { defaultValue: 128, min: 8, max: 2048 }),
  ], { resultKind: "keyvalue" }),
  "audio-waveform": audio("Extract waveform", [
    num("bins", "Bins", { defaultValue: 128, min: 8, max: 2048 }),
    chk("export_wav", "Also export WAV"),
  ], { resultKind: "keyvalue" }),
  "audio-spectrogram": audio("Plot spectrogram", [
    num("time_frames", "Time frames", { defaultValue: 32, min: 4, max: 512 }),
    num("freq_bins", "Frequency bins", { defaultValue: 32, min: 4, max: 512 }),
  ], { resultKind: "table" }),
  "audio-trimmer": audio("Trim audio", [
    num("start_secs", "Start", { defaultValue: 0, min: 0, step: 0.1, unit: "s" }),
    num("end_secs", "End", { placeholder: "End of file", min: 0, step: 0.1, unit: "s" }),
  ]),
  "audio-volume": audio("Adjust volume", [
    rng("gain_db", "Gain", -30, 30, { defaultValue: 0, unit: "dB" }),
  ]),
  "audio-fade": audio("Fade audio", [
    num("fade_in_secs", "Fade in", { defaultValue: 0.5, min: 0, step: 0.1, unit: "s" }),
    num("fade_out_secs", "Fade out", { defaultValue: 0.5, min: 0, step: 0.1, unit: "s" }),
  ]),
  "normalize-audio": audio("Normalize audio", [
    num("target_peak_db", "Target peak", { defaultValue: -1, min: -30, max: 0, step: 0.1, unit: "dB" }),
  ]),
  "reverse-audio": audio("Reverse audio"),
  "audio-speed": audio("Change speed", [
    rng("speed", "Speed", 0.25, 4, { defaultValue: 1, step: 0.05 }),
  ]),
  "audio-pitch": audio("Shift pitch", [
    num("semitones", "Semitones", { defaultValue: 2, min: -24, max: 24, step: 1, unit: "st" }),
  ]),
  "audio-tempo": audio("Change tempo", [
    num("tempo", "Tempo factor", { defaultValue: 1.25, min: 0.25, max: 4, step: 0.05 }),
  ]),
  "stereo-to-mono": audio("Convert to mono"),
  "remove-silence": audio("Remove silence", [
    num("threshold_db", "Silence threshold", { defaultValue: -40, min: -80, max: 0, unit: "dB" }),
    num("min_silence_ms", "Minimum silence", { defaultValue: 200, min: 10, max: 10000, unit: "ms" }),
  ]),
  "audio-joiner": multiFileContract(AUDIO_FILTER, "Join audio", [], { resultKind: "audio", outputExt: "wav", minFiles: 2 }),
  "audio-converter": audio("Convert audio", [
    sel("format", "Target format", ["mp3", "wav", "ogg", "flac", "m4a", "aac", "opus"], { defaultValue: "mp3" }),
    txt("bitrate", "Bitrate", { placeholder: "192k" }),
  ], { outputExt: "mp3", note: FFMPEG }),
  "video-inspector": video("Inspect video", [chk("include_preview", "Include preview frame", true)], { resultKind: "keyvalue", note: FFMPEG }),
  "video-compress": video("Compress video", [
    rng("crf", "Quality", 10, 51, { defaultValue: 28, helper: "Lower is better quality; higher is smaller." }),
    sel("preset", "Encoder speed", ["ultrafast", "fast", "medium", "slow", "veryslow"], { defaultValue: "medium" }),
    num("max_width", "Max width", { placeholder: "Keep original", min: 16, unit: "px" }),
  ], { note: FFMPEG }),
  "video-resize": video("Resize video", [
    num("width", "Width", { defaultValue: 1280, min: 2, unit: "px" }),
    num("height", "Height", { defaultValue: -2, min: -2, helper: "-2 keeps aspect ratio." }),
  ], { note: FFMPEG }),
  "video-trim": video("Trim video", [
    num("start_secs", "Start", { defaultValue: 0, min: 0, step: 0.1, unit: "s" }),
    num("end_secs", "End", { placeholder: "End of clip", min: 0, step: 0.1, unit: "s" }),
  ], { note: FFMPEG }),
  "mute-video": video("Mute video", [], { note: FFMPEG }),
  "video-crop": video("Crop video", [
    num("width", "Width", { defaultValue: 1280, min: 2, unit: "px" }),
    num("height", "Height", { defaultValue: 720, min: 2, unit: "px" }),
    num("x", "X", { defaultValue: 0, min: 0, unit: "px" }),
    num("y", "Y", { defaultValue: 0, min: 0, unit: "px" }),
  ], { note: FFMPEG }),
  "video-rotate": video("Rotate video", [
    seg("degrees", "Rotation", [["90", "90°"], ["180", "180°"], ["270", "270°"]], { defaultValue: "90" }),
  ], { note: FFMPEG }),
  "video-speed": video("Change video speed", [
    rng("speed", "Speed", 0.25, 4, { defaultValue: 1.5, step: 0.05 }),
  ], { note: FFMPEG }),
  "video-converter": video("Convert video", [
    sel("format", "Target format", ["mp4", "webm", "mov", "mkv", "avi"], { defaultValue: "mp4" }),
  ], { note: FFMPEG }),
  "extract-audio": video("Extract audio", [
    sel("format", "Audio format", ["wav", "mp3", "flac", "m4a", "ogg"], { defaultValue: "wav" }),
  ], { resultKind: "audio", note: FFMPEG }),
  "video-to-gif": video("Make GIF", [
    rng("fps", "Frame rate", 1, 30, { defaultValue: 12, unit: "fps" }),
    num("width", "Width", { defaultValue: 480, min: 64, max: 1920, unit: "px" }),
    num("start_secs", "Start", { placeholder: "0", min: 0, step: 0.1, unit: "s" }),
    num("duration_secs", "Duration", { placeholder: "Full clip", min: 0, step: 0.1, unit: "s" }),
  ], { resultKind: "image", outputExt: "gif", note: FFMPEG }),
  "gif-maker-media": video("Make GIF", [
    rng("fps", "Frame rate", 1, 30, { defaultValue: 12, unit: "fps" }),
    num("width", "Width", { defaultValue: 480, min: 64, max: 1920, unit: "px" }),
  ], { resultKind: "image", outputExt: "gif", note: FFMPEG }),
  "video-frames": video("Extract frames", [
    num("max_frames", "Maximum frames", { defaultValue: 20, min: 1, max: 200 }),
    num("fps", "Frame rate", { placeholder: "Every frame", min: 0.1, max: 60 }),
  ], { resultKind: "images", note: FFMPEG }),
  "video-thumbnails": video("Generate thumbnails", [
    num("count", "Thumbnails", { defaultValue: 4, min: 1, max: 100 }),
  ], { resultKind: "images", note: FFMPEG }),
  "webcam-photo": fileContract(ANY_FILTER, "Inspect capture", [], {
    inputOptional: true,
    interactive: true,
    note: "Captures from the webcam in the desktop studio. Drop an existing photo to inspect it instead.",
    resultKind: "image",
  }),
  "screen-recorder": fileContract(ANY_FILTER, "Inspect recording", [], {
    inputOptional: true,
    interactive: true,
    note: "Records the screen in the desktop studio. Drop an existing recording to inspect it instead.",
    resultKind: "video",
  }),
  "voice-recorder": fileContract(ANY_FILTER, "Inspect recording", [], {
    inputOptional: true,
    interactive: true,
    note: "Records the microphone in the desktop studio. Drop an existing audio file to convert it instead.",
    resultKind: "audio",
  }),
  "webcam-recorder": fileContract(ANY_FILTER, "Inspect recording", [], {
    inputOptional: true,
    interactive: true,
    note: "Records the webcam in the desktop studio. Drop an existing recording to inspect it instead.",
    resultKind: "video",
  }),

  /* ------------------------------- Archive ------------------------------- */
  "hex-viewer": fileContract(ANY_FILTER, "View hex", [
    num("offset", "Offset", { defaultValue: 0, min: 0, unit: "bytes" }),
    num("length", "Length", { defaultValue: 512, min: 1, max: 65536, unit: "bytes" }),
  ], { resultKind: "text", outputExt: "txt" }),
  "zip-tool": fileContract(ZIP_FILTER, "Inspect archive", [
    sel("action", "Action", [["list", "List contents"], ["extract", "Extract to folder"]], { defaultValue: "list" }),
  ], { resultKind: "files" }),
  "zip-browser": fileContract(ZIP_FILTER, "Browse archive", [
    sel("action", "Action", [["list", "List contents"], ["extract", "Extract to folder"]], { defaultValue: "list" }),
  ], { resultKind: "files" }),
  "zip-create": multiFileContract(ANY_FILTER, "Create ZIP", [], { resultKind: "file", outputExt: "zip", minFiles: 1 }),
  "file-compare": multiFileContract(ANY_FILTER, "Compare files", [], { resultKind: "keyvalue", minFiles: 2 }),
  "duplicate-files": multiFileContract(ANY_FILTER, "Find duplicates", [
    num("min_size", "Minimum size", { defaultValue: 0, min: 0, unit: "bytes" }),
  ], { resultKind: "table" }),
  "batch-rename": multiFileContract(ANY_FILTER, "Preview rename", [
    txt("prefix", "Prefix", { placeholder: "e.g. 2026_" }),
    txt("suffix", "Suffix", { placeholder: "e.g. _final" }),
    txt("find", "Find", { placeholder: "Optional" }),
    txt("replace", "Replace with", { placeholder: "Optional" }),
    num("numbering_start", "Start numbering", { placeholder: "Off" }),
    num("numbering_pad", "Zero-pad", { placeholder: "Off", min: 1, max: 12 }),
    chk("apply", "Apply rename on disk"),
  ], { resultKind: "table" }),
  "file-size-analyzer": multiFileContract(ANY_FILTER, "Analyze sizes", [], { resultKind: "table" }),

  /* -------------------------------- Detect ------------------------------- */
  "file-inspector": fileContract(ANY_FILTER, "Inspect file", [], { resultKind: "keyvalue" }),
  "file-type-detector": fileContract(ANY_FILTER, "Detect file type", [], { resultKind: "keyvalue" }),
  "folder-inspector": {
    input: "folder",
    inputLabel: "Folder",
    inputHint: "Choose a folder to scan.",
    action: "Inspect folder",
    fields: [chk("recursive", "Include subfolders", true)],
    resultKind: "table",
  },

  /* ----------------------------- WebPlayground --------------------------- */
  "html-playground": {
    input: "text",
    textLabel: "HTML",
    textPlaceholder: "<!doctype html>\n<h1>Hello rustyKit</h1>",
    action: "Run",
    fields: [],
    resultKind: "none",
    interactive: true,
    example: { label: "HTML starter", value: '<div style="font-family:system-ui;padding:32px;background:#0e0e10;color:#fafafa;border-radius:16px">\n  <h1 style="margin:0 0 8px;color:#e85d2a">rustyKit</h1>\n  <p style="margin:0;color:#a1a1aa">Edit on the left. Preview updates live.</p>\n</div>' },
  },
  "css-playground": {
    input: "text",
    textLabel: "HTML + CSS",
    textPlaceholder: "<style>body{font-family:system-ui}</style>\n<h1>Hello rustyKit</h1>",
    action: "Run",
    fields: [],
    resultKind: "none",
    interactive: true,
    example: { label: "CSS card", value: "<style>body{margin:0;display:grid;place-items:center;height:100vh;background:#0e0e10}.card{background:#141416;border:1px solid #27272a;border-radius:16px;padding:32px;color:#fafafa;font-family:system-ui}</style><div class=\"card\">Styled live.</div>" },
  },
  "javascript-playground": {
    input: "text",
    textLabel: "HTML + JavaScript",
    textPlaceholder: "<h1 id=\"out\">…</h1>\n<script>document.getElementById('out').textContent = 'Hello rustyKit'</script>",
    action: "Run",
    fields: [],
    resultKind: "none",
    interactive: true,
    example: { label: "JS counter", value: "<button id=\"b\">0</button>\n<script>let n=0;b.onclick=()=>b.textContent=++n</script>" },
  },
};
