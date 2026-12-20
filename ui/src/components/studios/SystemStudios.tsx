import { useEffect, useState } from "react";
import { Check, Copy } from "lucide-react";
import { Badge, Button, Panel, PanelHeader } from "../ui";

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
