import { useEffect, useRef, useState } from "react";
import { Camera, Check, Copy, Download, Mic, Monitor, Square, Video } from "lucide-react";
import { Badge, Banner, Button, Panel, PanelHeader } from "../ui";

export const CAPTURE_STUDIO_MODES = new Set([
  "webcam-photo",
  "voice-recorder",
  "webcam-recorder",
  "screen-recorder",
]);

export function BrowserInfoStudio() {
  const [copied, setCopied] = useState(false);
  const [now, setNow] = useState(() => new Date().toLocaleString());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date().toLocaleString()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const rows: [string, string][] = [
    ["Platform", navigator.platform || "Unknown"],
    ["Language", navigator.language],
    ["Timezone", Intl.DateTimeFormat().resolvedOptions().timeZone],
    ["Local time", now],
    ["Viewport", `${window.innerWidth} × ${window.innerHeight} px`],
    ["Screen", `${window.screen.width} × ${window.screen.height} px`],
    ["Pixel ratio", `${window.devicePixelRatio}x`],
    ["CPU cores", navigator.hardwareConcurrency ? String(navigator.hardwareConcurrency) : "Unknown"],
    ["Color scheme", window.matchMedia("(prefers-color-scheme: dark)").matches ? "Dark" : "Light"],
    ["Online", navigator.onLine ? "Yes" : "Offline"],
    ["Cookies enabled", navigator.cookieEnabled ? "Yes" : "No"],
    ["User agent", navigator.userAgent],
  ];

  const copyAll = () => {
    const txt = rows.map(([k, v]) => `${k}: ${v}`).join("\n");
    navigator.clipboard.writeText(txt).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1400);
    });
  };

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="System & webview info"
        subtitle="Read locally — nothing leaves your device"
        actions={
          <Button size="sm" variant="primary" onClick={copyAll}>
            {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
            {copied ? "Copied" : "Copy report"}
          </Button>
        }
      />
      <div className="p-4">
        <div className="overflow-hidden rounded-lg" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
          {rows.map(([label, val]) => (
            <div
              key={label}
              className="flex items-start justify-between gap-4 px-3 py-2 text-[12px]"
              style={{ borderBottom: "1px solid var(--border-subtle)" }}
            >
              <span className="shrink-0" style={{ color: "var(--text-muted)" }}>
                {label}
              </span>
              <span className="break-all text-right font-mono-code text-[11.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                {val}
              </span>
            </div>
          ))}
        </div>
      </div>
    </Panel>
  );
}

interface KeyEntry {
  key: string;
  code: string;
  keyCode: number;
  location: number;
  ctrl: boolean;
  meta: boolean;
  alt: boolean;
  shift: boolean;
  repeat: boolean;
}

export function KeyboardTesterStudio() {
  const [last, setLast] = useState<KeyEntry | null>(null);
  const [activeCodes, setActiveCodes] = useState<Set<string>>(new Set());
  const [history, setHistory] = useState<string[]>([]);

  useEffect(() => {
    const onDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") return;
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      e.preventDefault();
      const entry: KeyEntry = {
        key: e.key === " " ? "Space" : e.key,
        code: e.code,
        keyCode: e.keyCode,
        location: e.location,
        ctrl: e.ctrlKey,
        meta: e.metaKey,
        alt: e.altKey,
        shift: e.shiftKey,
        repeat: e.repeat,
      };
      setLast(entry);
      setActiveCodes((prev) => new Set(prev).add(e.code));
      if (!e.repeat) {
        setHistory((prev) => [entry.key, ...prev].slice(0, 14));
      }
    };
    const onUp = (e: KeyboardEvent) => {
      setActiveCodes((prev) => {
        const next = new Set(prev);
        next.delete(e.code);
        return next;
      });
    };
    window.addEventListener("keydown", onDown);
    window.addEventListener("keyup", onUp);
    return () => {
      window.removeEventListener("keydown", onDown);
      window.removeEventListener("keyup", onUp);
    };
  }, []);

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Live keyboard tester"
        subtitle="Press any key to inspect its event"
        actions={
          history.length > 0 ? (
            <Button size="sm" variant="ghost" onClick={() => { setHistory([]); setLast(null); }}>
              Clear
            </Button>
          ) : null
        }
      />
      <div className="space-y-4 p-4">
        <div
          className="flex min-h-[160px] flex-col items-center justify-center gap-3 rounded-xl p-6 text-center"
          style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
        >
          {last ? (
            <>
              <div className={`rk-keycap ${activeCodes.has(last.code) ? "rk-keycap-active" : ""} !h-16 !min-w-[72px] !text-[22px]`}>
                {last.key}
              </div>
              <div className="flex flex-wrap justify-center gap-1.5">
                {last.ctrl ? <Badge tone="accent">Ctrl</Badge> : null}
                {last.meta ? <Badge tone="accent">⌘ / Meta</Badge> : null}
                {last.alt ? <Badge tone="accent">Alt</Badge> : null}
                {last.shift ? <Badge tone="accent">Shift</Badge> : null}
                {last.repeat ? <Badge>Repeat</Badge> : null}
              </div>
            </>
          ) : (
            <span className="text-[13px]" style={{ color: "var(--text-muted)" }}>
              Press any key on your keyboard…
            </span>
          )}
        </div>

        {last ? (
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {[
              ["event.key", last.key],
              ["event.code", last.code],
              ["keyCode", String(last.keyCode)],
              ["location", String(last.location)],
            ].map(([k, v]) => (
              <div key={k} className="rounded-lg p-2.5" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
                <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>{k}</div>
                <div className="mt-0.5 truncate font-mono-code text-[12.5px] font-semibold">{v}</div>
              </div>
            ))}
          </div>
        ) : null}

        {history.length > 0 ? (
          <div className="space-y-1.5">
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              Recent keys
            </div>
            <div className="flex flex-wrap gap-1.5">
              {history.map((k, idx) => (
                <span key={`${k}-${idx}`} className="rk-keycap !h-8 !min-w-[32px] !px-2 !text-[11px]">
                  {k}
                </span>
              ))}
            </div>
          </div>
        ) : null}
      </div>
    </Panel>
  );
}

export function MediaCaptureStudio({ mode }: { mode: string }) {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const chunksRef = useRef<Blob[]>([]);

  const [active, setActive] = useState(false);
  const [recording, setRecording] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [capturedUrl, setCapturedUrl] = useState<string | null>(null);
  const [capturedExt, setCapturedExt] = useState("png");

  const stopStream = () => {
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
    if (videoRef.current) videoRef.current.srcObject = null;
    setActive(false);
    setRecording(false);
  };

  useEffect(() => () => stopStream(), []);

  const isAudioOnly = mode === "voice-recorder";
  const isScreen = mode === "screen-recorder";
  const isPhoto = mode === "webcam-photo";

  const startDevice = async () => {
    setErr(null);
    if (capturedUrl) {
      URL.revokeObjectURL(capturedUrl);
      setCapturedUrl(null);
    }
    try {
      if (!navigator.mediaDevices) {
        throw new Error("Media capture is not available in this WebView. Drop an existing file on the left to inspect or convert it.");
      }
      const stream = isScreen
        ? await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true })
        : isAudioOnly
          ? await navigator.mediaDevices.getUserMedia({ audio: true })
          : await navigator.mediaDevices.getUserMedia({ video: true, audio: !isPhoto });
      streamRef.current = stream;
      setActive(true);
      if (videoRef.current && !isAudioOnly) {
        videoRef.current.srcObject = stream;
        await videoRef.current.play().catch(() => undefined);
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const snapPhoto = () => {
    const v = videoRef.current;
    if (!v || !v.videoWidth) return;
    const canvas = document.createElement("canvas");
    canvas.width = v.videoWidth;
    canvas.height = v.videoHeight;
    canvas.getContext("2d")?.drawImage(v, 0, 0);
    canvas.toBlob((blob) => {
      if (!blob) return;
      setCapturedExt("png");
      setCapturedUrl(URL.createObjectURL(blob));
      stopStream();
    }, "image/png");
  };

  const startRecording = () => {
    if (!streamRef.current) return;
    chunksRef.current = [];
    const mime = isAudioOnly ? "audio/webm" : "video/webm";
    const rec = MediaRecorder.isTypeSupported(mime)
      ? new MediaRecorder(streamRef.current, { mimeType: mime })
      : new MediaRecorder(streamRef.current);
    rec.ondataavailable = (ev) => {
      if (ev.data.size > 0) chunksRef.current.push(ev.data);
    };
    rec.onstop = () => {
      const blob = new Blob(chunksRef.current, { type: rec.mimeType || mime });
      setCapturedExt("webm");
      setCapturedUrl(URL.createObjectURL(blob));
      stopStream();
    };
    recorderRef.current = rec;
    rec.start();
    setRecording(true);
  };

  const stopRecording = () => {
    recorderRef.current?.stop();
    setRecording(false);
  };

  const downloadCapture = () => {
    if (!capturedUrl) return;
    const a = document.createElement("a");
    a.href = capturedUrl;
    a.download = `${mode}.${capturedExt}`;
    a.click();
  };

  const Icon = isAudioOnly ? Mic : isScreen ? Monitor : isPhoto ? Camera : Video;

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Live capture"
        subtitle="Stays 100% local on your device"
        actions={recording ? <Badge tone="accent">Recording…</Badge> : null}
      />
      <div className="space-y-3 p-4">
        {err ? <Banner tone="warning">{err}</Banner> : null}

        <div
          className="flex min-h-[220px] flex-col items-center justify-center overflow-hidden rounded-xl p-4"
          style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
        >
          {capturedUrl ? (
            isPhoto ? (
              <img src={capturedUrl} alt="Captured snapshot" className="max-h-72 rounded object-contain" />
            ) : isAudioOnly ? (
              <audio controls src={capturedUrl} className="w-full" />
            ) : (
              <video controls src={capturedUrl} className="max-h-72 w-full rounded bg-black" />
            )
          ) : !isAudioOnly && active ? (
            <video ref={videoRef} muted playsInline className="max-h-72 w-full rounded bg-black" />
          ) : (
            <div className="flex flex-col items-center gap-2 text-center" style={{ color: "var(--text-muted)" }}>
              <Icon className="h-7 w-7" />
              <div className="text-[12.5px]">
                {active && isAudioOnly ? "Microphone ready — click Start recording." : "Click Enable device to start capturing, or drop an existing file on the left."}
              </div>
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {!active ? (
            <Button variant="primary" onClick={() => void startDevice()}>
              <Icon className="h-3.5 w-3.5" />
              {capturedUrl ? "Capture again" : "Enable device"}
            </Button>
          ) : isPhoto ? (
            <>
              <Button variant="primary" onClick={snapPhoto}>
                <Camera className="h-3.5 w-3.5" />
                Take photo
              </Button>
              <Button variant="secondary" onClick={stopStream}>Cancel</Button>
            </>
          ) : recording ? (
            <Button variant="danger" onClick={stopRecording}>
              <Square className="h-3.5 w-3.5 fill-current" />
              Stop recording
            </Button>
          ) : (
            <>
              <Button variant="primary" onClick={startRecording}>
                <Icon className="h-3.5 w-3.5" />
                Start recording
              </Button>
              <Button variant="secondary" onClick={stopStream}>Cancel</Button>
            </>
          )}

          {capturedUrl ? (
            <Button variant="secondary" onClick={downloadCapture}>
              <Download className="h-3.5 w-3.5" />
              Save {capturedExt.toUpperCase()}
            </Button>
          ) : null}
        </div>
      </div>
    </Panel>
  );
}
