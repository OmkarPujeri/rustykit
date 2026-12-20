import { useMemo, useState } from "react";
import { ArrowLeftRight, Check, Copy } from "lucide-react";
import { Button, Panel, PanelHeader } from "../ui";
import type { FieldValues } from "../../lib/toolContract";

function parseHex(raw: string, fallback = "#e85d2a"): [number, number, number] {
  const clean = raw.trim().replace(/^#/, "");
  const exp =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  if (/^[0-9a-fA-F]{6}$/.test(exp)) {
    return [
      parseInt(exp.slice(0, 2), 16),
      parseInt(exp.slice(2, 4), 16),
      parseInt(exp.slice(4, 6), 16),
    ];
  }
  if (raw !== fallback) return parseHex(fallback, "#e85d2a");
  return [232, 93, 42];
}

function rgbToHex(r: number, g: number, b: number): string {
  const cl = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return `#${[cl(r), cl(g), cl(b)].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, Math.round(l * 100)];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [Math.round((h / 6) * 360), Math.round(s * 100), Math.round(l * 100)];
}

function hslToHex(h: number, s: number, l: number): string {
  const hn = ((h % 360) + 360) % 360;
  const sn = Math.max(0, Math.min(100, s)) / 100;
  const ln = Math.max(0, Math.min(100, l)) / 100;
  const c = (1 - Math.abs(2 * ln - 1)) * sn;
  const x = c * (1 - Math.abs(((hn / 60) % 2) - 1));
  const m = ln - c / 2;
  let rp = 0, gp = 0, bp = 0;
  if (hn < 60) [rp, gp, bp] = [c, x, 0];
  else if (hn < 120) [rp, gp, bp] = [x, c, 0];
  else if (hn < 180) [rp, gp, bp] = [0, c, x];
  else if (hn < 240) [rp, gp, bp] = [0, x, c];
  else if (hn < 300) [rp, gp, bp] = [x, 0, c];
  else [rp, gp, bp] = [c, 0, x];
  return rgbToHex((rp + m) * 255, (gp + m) * 255, (bp + m) * 255);
}

function luminance([r, g, b]: [number, number, number]): number {
  const f = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

export const COLOR_STUDIO_MODES = new Set(["contrast-checker", "color-tools", "palette-generator"]);

export function ColorStudio({
  mode,
  values,
  onChange,
}: {
  mode: string;
  values: FieldValues;
  onChange: (key: string, value: string) => void;
}) {
  const [copied, setCopied] = useState<string | null>(null);

  const copy = (val: string) => {
    navigator.clipboard.writeText(val).then(() => {
      setCopied(val);
      window.setTimeout(() => setCopied((p) => (p === val ? null : p)), 1200);
    });
  };

  if (mode === "contrast-checker") {
    const fgRaw = typeof values.fg === "string" && values.fg ? values.fg : "#fafafa";
    const bgRaw = typeof values.bg === "string" && values.bg ? values.bg : "#09090b";
    const fg = parseHex(fgRaw, "#fafafa");
    const bg = parseHex(bgRaw, "#09090b");
    const l1 = luminance(fg);
    const l2 = luminance(bg);
    const ratio = (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    const checks = [
      { label: "AA Normal", min: 4.5 },
      { label: "AA Large", min: 3.0 },
      { label: "AAA Normal", min: 7.0 },
      { label: "AAA Large", min: 4.5 },
    ];
    return (
      <Panel className="overflow-hidden">
        <PanelHeader
          title="Contrast preview"
          subtitle="WCAG 2.1 ratio"
          actions={
            <Button
              size="sm"
              variant="secondary"
              onClick={() => {
                onChange("fg", bgRaw);
                onChange("bg", fgRaw);
              }}
            >
              <ArrowLeftRight className="h-3.5 w-3.5" />
              Swap
            </Button>
          }
        />
        <div className="space-y-4 p-4">
          <div
            className="rounded-xl p-6"
            style={{
              background: rgbToHex(...bg),
              color: rgbToHex(...fg),
              border: "1px solid var(--border-subtle)",
            }}
          >
            <div className="text-[26px] font-bold tracking-tight">Large Heading Text</div>
            <p className="mt-2 text-[14px] leading-relaxed opacity-90">
              Regular body copy should remain effortless to read across light and dark ambient
              conditions without squinting.
            </p>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl p-4" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
            <div>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                Contrast ratio
              </div>
              <div className="text-[28px] font-bold tabular-nums leading-tight">
                {ratio.toFixed(2)} : 1
              </div>
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {checks.map((c) => {
                const pass = ratio >= c.min;
                return (
                  <span
                    key={c.label}
                    className="inline-flex items-center justify-between gap-2 rounded-md px-2.5 py-1 text-[11px] font-medium"
                    style={{
                      background: pass ? "var(--success-tint)" : "var(--danger-tint)",
                      color: pass ? "var(--success)" : "var(--danger)",
                      border: `1px solid ${pass ? "var(--success-border)" : "var(--danger-border)"}`,
                    }}
                  >
                    <span>{c.label}</span>
                    <span>{pass ? "Pass" : "Fail"}</span>
                  </span>
                );
              })}
            </div>
          </div>
        </div>
      </Panel>
    );
  }

  const baseRaw = typeof values.color === "string" && values.color ? values.color : "#e85d2a";
  const rgb = parseHex(baseRaw);
  const hex = rgbToHex(...rgb);
  const hsl = rgbToHsl(...rgb);
  const cmyk = useMemo(() => {
    const [r, g, b] = rgb.map((n) => n / 255);
    const k = 1 - Math.max(r, g, b);
    if (k >= 1) return [0, 0, 0, 100];
    return [
      Math.round(((1 - r - k) / (1 - k)) * 100),
      Math.round(((1 - g - k) / (1 - k)) * 100),
      Math.round(((1 - b - k) / (1 - k)) * 100),
      Math.round(k * 100),
    ];
  }, [rgb[0], rgb[1], rgb[2]]);

  if (mode === "color-tools") {
    const formats = [
      { label: "HEX", value: hex.toUpperCase() },
      { label: "RGB", value: `rgb(${rgb[0]}, ${rgb[1]}, ${rgb[2]})` },
      { label: "HSL", value: `hsl(${hsl[0]}, ${hsl[1]}%, ${hsl[2]}%)` },
      { label: "CMYK", value: `cmyk(${cmyk[0]}%, ${cmyk[1]}%, ${cmyk[2]}%, ${cmyk[3]}%)` },
    ];
    return (
      <Panel className="overflow-hidden">
        <PanelHeader title="Color inspector" subtitle={hex.toUpperCase()} />
        <div className="space-y-4 p-4">
          <div className="h-32 w-full rounded-xl" style={{ background: hex, border: "1px solid var(--border-subtle)" }} />
          <div className="overflow-hidden rounded-lg" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
            {formats.map((f) => (
              <div
                key={f.label}
                className="flex items-center justify-between px-3 py-2.5 text-[12px]"
                style={{ borderBottom: "1px solid var(--border-subtle)" }}
              >
                <span style={{ color: "var(--text-muted)" }}>{f.label}</span>
                <button
                  type="button"
                  onClick={() => copy(f.value)}
                  className="inline-flex items-center gap-1.5 font-mono-code font-medium cursor-pointer hover:opacity-80"
                  style={{ color: copied === f.value ? "var(--success)" : "var(--text-primary)" }}
                >
                  {f.value}
                  {copied === f.value ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                </button>
              </div>
            ))}
          </div>
        </div>
      </Panel>
    );
  }

  // palette-generator
  const shades = [92, 82, 70, 58, 46, 36, 26, 16].map((l) => hslToHex(hsl[0], hsl[1], l));
  const harmonies = [
    { name: "Complementary", colors: [hex, hslToHex(hsl[0] + 180, hsl[1], hsl[2])] },
    {
      name: "Analogous",
      colors: [hslToHex(hsl[0] - 30, hsl[1], hsl[2]), hex, hslToHex(hsl[0] + 30, hsl[1], hsl[2])],
    },
    {
      name: "Triadic",
      colors: [hex, hslToHex(hsl[0] + 120, hsl[1], hsl[2]), hslToHex(hsl[0] + 240, hsl[1], hsl[2])],
    },
  ];

  return (
    <Panel className="overflow-hidden">
      <PanelHeader title="Palette studio" subtitle="Click any swatch to copy" />
      <div className="space-y-4 p-4">
        <div className="space-y-1.5">
          <div className="text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
            Tints & shades
          </div>
          <div className="grid grid-cols-4 gap-1.5 sm:grid-cols-8">
            {shades.map((swatch) => (
              <button
                key={swatch}
                type="button"
                onClick={() => copy(swatch.toUpperCase())}
                className="group flex flex-col gap-1 text-center cursor-pointer"
                title={`Copy ${swatch.toUpperCase()}`}
              >
                <span className="h-14 w-full rounded-lg transition-transform group-hover:scale-[1.03]" style={{ background: swatch, border: "1px solid var(--border-subtle)" }} />
                <span className="font-mono-code text-[9.5px]" style={{ color: copied === swatch.toUpperCase() ? "var(--success)" : "var(--text-muted)" }}>
                  {copied === swatch.toUpperCase() ? "Copied" : swatch.toUpperCase()}
                </span>
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2.5">
          {harmonies.map((h) => (
            <div key={h.name} className="space-y-1">
              <div className="text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
                {h.name}
              </div>
              <div className="flex gap-1.5">
                {h.colors.map((swatch) => (
                  <button
                    key={`${h.name}-${swatch}`}
                    type="button"
                    onClick={() => copy(swatch.toUpperCase())}
                    className="flex h-12 flex-1 items-center justify-center rounded-lg font-mono-code text-[11px] font-medium text-white cursor-pointer"
                    style={{
                      background: swatch,
                      textShadow: "0 1px 2px rgba(0,0,0,0.45)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    {copied === swatch.toUpperCase() ? "Copied" : swatch.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </Panel>
  );
}
