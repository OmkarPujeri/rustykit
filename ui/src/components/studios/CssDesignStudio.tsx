import { useMemo, useState } from "react";
import { Check, Copy, RefreshCw } from "lucide-react";
import { CodeView } from "../CodeView";
import { Button, Panel, PanelHeader } from "../ui";
import type { FieldValues } from "../../lib/toolContract";

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.trim().replace(/^#/, "");
  const exp =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  if (exp.length >= 6 && /^[0-9a-fA-F]{6}/.test(exp)) {
    return [
      parseInt(exp.slice(0, 2), 16),
      parseInt(exp.slice(2, 4), 16),
      parseInt(exp.slice(4, 6), 16),
    ];
  }
  return [232, 93, 42];
}

function shiftHex(hex: string, factor: number): string {
  const [r, g, b] = hexToRgb(hex);
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v * factor)));
  return `#${[c(r), c(g), c(b)].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

const str = (v: FieldValues, key: string, fb: string) =>
  typeof v[key] === "string" && (v[key] as string).trim() !== "" ? (v[key] as string).trim() : fb;
const num = (v: FieldValues, key: string, fb: number) => {
  const n = Number(v[key]);
  return v[key] !== undefined && v[key] !== "" && Number.isFinite(n) ? n : fb;
};

export const CSS_STUDIO_MODES = new Set([
  "gradient-generator",
  "css-shadow",
  "border-radius",
  "text-shadow-generator",
  "glassmorphism-generator",
  "neumorphism-generator",
  "neo-brutalism-generator",
  "css-button-generator",
  "css-blob-generator",
  "css-noise-generator",
  "font-pairing",
  "font-inspector",
]);

const FONT_PAIRINGS: Record<string, { heading: string; body: string; mono: string; note: string }> = {
  modern: { heading: "Inter", body: "Inter", mono: "JetBrains Mono", note: "Clean UI hierarchy through weight and size." },
  editorial: { heading: "Georgia, serif", body: "system-ui, sans-serif", mono: "ui-monospace, monospace", note: "Warm serif display paired with legible sans body." },
  tech: { heading: "system-ui, sans-serif", body: "ui-sans-serif, sans-serif", mono: "ui-monospace, SF Mono, monospace", note: "Crisp geometric proportions with strong monospace pairing." },
  humanist: { heading: "system-ui, sans-serif", body: "system-ui, sans-serif", mono: "ui-monospace, monospace", note: "Open, approachable rhythm for product interfaces." },
  brutalist: { heading: "ui-monospace, monospace", body: "system-ui, sans-serif", mono: "ui-monospace, monospace", note: "Stark high-contrast contrast between heading and body." },
};

export function CssDesignStudio({ mode, values }: { mode: string; values: FieldValues }) {
  const [copied, setCopied] = useState(false);
  const [stageBg, setStageBg] = useState<"dark" | "light" | "color">("dark");

  const { css, preview } = useMemo(() => {
    switch (mode) {
      case "gradient-generator": {
        const type = str(values, "type", "linear");
        const angle = num(values, "angle", 135);
        const c1 = str(values, "color1", "#e85d2a");
        const c2 = str(values, "color2", "#f59e0b");
        const c3 = typeof values.color3 === "string" && values.color3.trim() ? values.color3.trim() : "";
        const stops = c3 ? `${c1} 0%, ${c2} 50%, ${c3} 100%` : `${c1} 0%, ${c2} 100%`;
        const expr =
          type === "radial"
            ? `radial-gradient(circle at center, ${stops})`
            : type === "conic"
              ? `conic-gradient(from ${angle}deg at 50% 50%, ${stops})`
              : `linear-gradient(${angle}deg, ${stops})`;
        return {
          css: `background: ${expr};`,
          preview: <div className="h-56 w-full rounded-xl" style={{ background: expr }} />,
        };
      }
      case "css-shadow": {
        const x = num(values, "x", 0);
        const y = num(values, "y", 12);
        const blur = num(values, "blur", 32);
        const spread = num(values, "spread", -8);
        const opacity = num(values, "opacity", 0.35);
        const color = str(values, "color", "#000000");
        const inset = Boolean(values.inset);
        const [r, g, b] = hexToRgb(color);
        const shadow = `${inset ? "inset " : ""}${x}px ${y}px ${blur}px ${spread}px rgba(${r}, ${g}, ${b}, ${opacity.toFixed(2)})`;
        return {
          css: `box-shadow: ${shadow};`,
          preview: (
            <div
              className="flex h-36 w-52 items-center justify-center rounded-xl text-[13px] font-medium"
              style={{
                background: stageBg === "light" ? "#ffffff" : "#1f1f24",
                color: stageBg === "light" ? "#18181b" : "#fafafa",
                boxShadow: shadow,
              }}
            >
              Preview Card
            </div>
          ),
        };
      }
      case "border-radius": {
        const unit = str(values, "unit", "px");
        const tl = num(values, "tl", 16);
        const tr = num(values, "tr", 16);
        const br = num(values, "br", 16);
        const bl = num(values, "bl", 16);
        const val =
          tl === tr && tr === br && br === bl
            ? `${tl}${unit}`
            : `${tl}${unit} ${tr}${unit} ${br}${unit} ${bl}${unit}`;
        return {
          css: `border-radius: ${val};`,
          preview: (
            <div
              className="flex h-40 w-52 items-center justify-center text-[13px] font-medium text-white"
              style={{
                borderRadius: val,
                background: "linear-gradient(135deg, #e85d2a 0%, #c2410c 100%)",
              }}
            >
              {val}
            </div>
          ),
        };
      }
      case "text-shadow-generator": {
        const x = num(values, "x", 0);
        const y = num(values, "y", 4);
        const blur = num(values, "blur", 14);
        const opacity = num(values, "opacity", 0.45);
        const color = str(values, "color", "#000000");
        const [r, g, b] = hexToRgb(color);
        const shadow = `${x}px ${y}px ${blur}px rgba(${r}, ${g}, ${b}, ${opacity.toFixed(2)})`;
        return {
          css: `text-shadow: ${shadow};`,
          preview: (
            <div
              className="text-center text-[34px] font-bold tracking-tight"
              style={{
                color: stageBg === "light" ? "#18181b" : "#fafafa",
                textShadow: shadow,
              }}
            >
              rustyKit Studio
            </div>
          ),
        };
      }
      case "glassmorphism-generator": {
        const blur = num(values, "blur", 16);
        const opacity = num(values, "opacity", 0.14);
        const borderOpacity = num(values, "border_opacity", 0.22);
        const saturation = num(values, "saturation", 160);
        const color = str(values, "color", "#ffffff");
        const [r, g, b] = hexToRgb(color);
        const cssText = `background: rgba(${r}, ${g}, ${b}, ${opacity.toFixed(2)});\nbackdrop-filter: blur(${blur}px) saturate(${saturation}%);\n-webkit-backdrop-filter: blur(${blur}px) saturate(${saturation}%);\nborder: 1px solid rgba(${r}, ${g}, ${b}, ${borderOpacity.toFixed(2)});\nborder-radius: 16px;\nbox-shadow: 0 8px 32px rgba(0, 0, 0, 0.24);`;
        return {
          css: cssText,
          preview: (
            <div
              className="relative flex h-56 w-full items-center justify-center overflow-hidden rounded-xl"
              style={{
                background:
                  "radial-gradient(circle at 20% 25%, #e85d2a 0%, transparent 45%), radial-gradient(circle at 80% 75%, #2563eb 0%, transparent 48%), #111827",
              }}
            >
              <div
                className="flex h-32 w-60 flex-col justify-between p-4 text-white"
                style={{
                  background: `rgba(${r}, ${g}, ${b}, ${opacity})`,
                  backdropFilter: `blur(${blur}px) saturate(${saturation}%)`,
                  WebkitBackdropFilter: `blur(${blur}px) saturate(${saturation}%)`,
                  border: `1px solid rgba(${r}, ${g}, ${b}, ${borderOpacity})`,
                  borderRadius: "16px",
                  boxShadow: "0 8px 32px rgba(0,0,0,0.24)",
                }}
              >
                <div className="text-[11px] opacity-80">Glass Surface</div>
                <div className="text-[15px] font-semibold">Blur {blur}px</div>
              </div>
            </div>
          ),
        };
      }
      case "neumorphism-generator": {
        const color = str(values, "color", "#e0e5ec");
        const distance = num(values, "distance", 10);
        const blur = num(values, "blur", 20);
        const intensity = num(values, "intensity", 0.15);
        const shape = str(values, "shape", "flat");
        const dark = shiftHex(color, 1 - intensity);
        const light = shiftHex(color, 1 + intensity);
        const bg =
          shape === "concave"
            ? `linear-gradient(145deg, ${shiftHex(color, 0.9)}, ${shiftHex(color, 1.07)})`
            : shape === "convex"
              ? `linear-gradient(145deg, ${shiftHex(color, 1.07)}, ${shiftHex(color, 0.9)})`
              : color;
        const shadow =
          shape === "pressed"
            ? `inset ${distance}px ${distance}px ${blur}px ${dark}, inset -${distance}px -${distance}px ${blur}px ${light}`
            : `${distance}px ${distance}px ${blur}px ${dark}, -${distance}px -${distance}px ${blur}px ${light}`;
        return {
          css: `border-radius: 20px;\nbackground: ${bg};\nbox-shadow: ${shadow};`,
          preview: (
            <div className="flex h-56 w-full items-center justify-center rounded-xl" style={{ background: color }}>
              <div className="flex h-28 w-28 items-center justify-center rounded-[20px] text-[12px] font-medium" style={{ background: bg, boxShadow: shadow, color: "#334155" }}>
                {shape}
              </div>
            </div>
          ),
        };
      }
      case "neo-brutalism-generator": {
        const bg = str(values, "bg_color", "#fde047");
        const border = str(values, "border_color", "#111111");
        const shadow = str(values, "shadow_color", "#111111");
        const borderW = num(values, "border_width", 3);
        const offset = num(values, "offset", 6);
        const radius = num(values, "radius", 8);
        return {
          css: `background: ${bg};\nborder: ${borderW}px solid ${border};\nborder-radius: ${radius}px;\nbox-shadow: ${offset}px ${offset}px 0px ${shadow};`,
          preview: (
            <div
              className="flex h-36 w-56 flex-col justify-between p-4 text-[#111111]"
              style={{
                background: bg,
                border: `${borderW}px solid ${border}`,
                borderRadius: `${radius}px`,
                boxShadow: `${offset}px ${offset}px 0px ${shadow}`,
              }}
            >
              <span className="text-[11px] font-bold uppercase">Neo-Brutal</span>
              <span className="text-[16px] font-extrabold">Hard Offset</span>
            </div>
          ),
        };
      }
      case "css-button-generator": {
        const bg = str(values, "bg_color", "#e85d2a");
        const text = str(values, "text_color", "#ffffff");
        const px = num(values, "padding_x", 20);
        const py = num(values, "padding_y", 10);
        const radius = num(values, "radius", 8);
        const fontSize = num(values, "font_size", 14);
        const hover = shiftHex(bg, 0.9);
        return {
          css: `.btn {\n  background: ${bg};\n  color: ${text};\n  padding: ${py}px ${px}px;\n  border: none;\n  border-radius: ${radius}px;\n  font-size: ${fontSize}px;\n  font-weight: 600;\n  cursor: pointer;\n}\n.btn:hover {\n  background: ${hover};\n}`,
          preview: (
            <button
              type="button"
              className="cursor-pointer font-semibold transition-transform active:scale-95"
              style={{
                background: bg,
                color: text,
                padding: `${py}px ${px}px`,
                borderRadius: `${radius}px`,
                fontSize: `${fontSize}px`,
              }}
            >
              Click me
            </button>
          ),
        };
      }
      case "css-blob-generator": {
        const tl = num(values, "tl", 62);
        const tr = num(values, "tr", 38);
        const br = num(values, "br", 46);
        const bl = num(values, "bl", 54);
        const color = str(values, "color", "#e85d2a");
        const radius = `${tl}% ${tr}% ${br}% ${bl}% / ${100 - bl}% ${100 - tl}% ${100 - tr}% ${100 - br}%`;
        return {
          css: `border-radius: ${radius};\nbackground: ${color};`,
          preview: <div className="h-44 w-44 transition-all duration-200" style={{ borderRadius: radius, background: color }} />,
        };
      }
      case "css-noise-generator": {
        const opacity = num(values, "opacity", 0.14);
        const freq = num(values, "frequency", 0.8);
        const size = num(values, "size", 200);
        const uri = `data:image/svg+xml,%3Csvg viewBox='0 0 ${size} ${size}' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='${freq.toFixed(2)}' numOctaves='3' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='${opacity.toFixed(2)}'/%3E%3C/svg%3E`;
        return {
          css: `background-image: url("${uri}");\nbackground-repeat: repeat;\nbackground-size: ${size}px ${size}px;`,
          preview: (
            <div className="relative h-48 w-full overflow-hidden rounded-xl" style={{ background: "#1f2937" }}>
              <div className="absolute inset-0" style={{ backgroundImage: `url("${uri}")`, backgroundSize: `${size}px ${size}px` }} />
              <div className="relative flex h-full items-center justify-center text-[13px] font-medium text-white">
                Noise grain · opacity {opacity.toFixed(2)}
              </div>
            </div>
          ),
        };
      }
      case "font-pairing": {
        const style = str(values, "style", "modern");
        const pair = FONT_PAIRINGS[style] ?? FONT_PAIRINGS.modern;
        return {
          css: `/* ${style} */\n--font-heading: '${pair.heading}', system-ui, sans-serif;\n--font-body: '${pair.body}', system-ui, sans-serif;\n--font-mono: '${pair.mono}', ui-monospace, monospace;`,
          preview: (
            <div className="w-full space-y-2 rounded-xl p-5" style={{ background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
              <div className="text-[24px] font-bold tracking-tight" style={{ fontFamily: pair.heading }}>
                Design with restraint.
              </div>
              <p className="text-[13px] leading-relaxed" style={{ fontFamily: pair.body, color: "var(--text-secondary)" }}>
                {pair.note} Body copy stays crisp and readable at 13–16px.
              </p>
              <code className="block rounded px-2 py-1 text-[11.5px]" style={{ fontFamily: pair.mono, background: "var(--bg-well)", color: "var(--accent)" }}>
                heading: {pair.heading} · body: {pair.body}
              </code>
            </div>
          ),
        };
      }
      default: {
        const fam = str(values, "family", "sans");
        const stack =
          fam === "serif"
            ? "Georgia, Cambria, 'Times New Roman', Times, serif"
            : fam === "mono"
              ? "ui-monospace, 'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace"
              : "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'Segoe UI', Inter, system-ui, sans-serif";
        return {
          css: `font-family: ${stack};`,
          preview: (
            <div className="w-full space-y-2 p-4" style={{ fontFamily: stack }}>
              <div className="text-[28px] font-semibold">Aa Bb Cc 0123456789</div>
              <p className="text-[13px]" style={{ color: "var(--text-secondary)" }}>
                The quick brown fox jumps over the lazy dog.
              </p>
            </div>
          ),
        };
      }
    }
  }, [mode, values, stageBg]);

  const copyCss = () => {
    navigator.clipboard.writeText(css).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1400);
    });
  };

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Live preview"
        subtitle="Updates as you adjust options"
        actions={
          <>
            {(mode === "css-shadow" || mode === "text-shadow-generator" || mode === "neo-brutalism-generator" || mode === "css-button-generator" || mode === "css-blob-generator") ? (
              <div className="flex items-center gap-1">
                {(["dark", "light"] as const).map((t) => (
                  <button
                    key={t}
                    type="button"
                    className="rk-chip !py-0.5 !px-2 !text-[10px]"
                    data-active={stageBg === t}
                    onClick={() => setStageBg(t)}
                  >
                    {t === "dark" ? "Dark" : "Light"}
                  </button>
                ))}
              </div>
            ) : null}
            <Button size="sm" variant="primary" onClick={copyCss}>
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              {copied ? "Copied" : "Copy CSS"}
            </Button>
          </>
        }
      />
      <div className="space-y-4 p-4">
        <div
          className="flex min-h-[240px] items-center justify-center rounded-xl p-6"
          style={{
            background: stageBg === "light" ? "#f4f4f5" : "var(--bg-well)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          {preview}
        </div>
        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-[11px]" style={{ color: "var(--text-muted)" }}>
            <span>Generated CSS</span>
            {mode === "css-blob-generator" ? (
              <span className="inline-flex items-center gap-1">
                <RefreshCw className="h-3 w-3" /> Adjust curves on the left
              </span>
            ) : null}
          </div>
          <CodeView code={css} ext="css" maxHeightClass="max-h-[220px]" />
        </div>
      </div>
    </Panel>
  );
}
