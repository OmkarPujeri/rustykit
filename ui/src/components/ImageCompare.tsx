import { useState } from "react";
import { Columns2, Eye, Grid2x2 } from "lucide-react";

export function ImageCompare({
  beforeSrc,
  afterSrc,
  alt = "Output preview",
  allowCheckerboard = true,
}: {
  beforeSrc?: string | null;
  afterSrc: string;
  alt?: string;
  allowCheckerboard?: boolean;
}) {
  const [compare, setCompare] = useState(Boolean(beforeSrc));
  const [pos, setPos] = useState(50);
  const [checker, setChecker] = useState(true);

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1">
          {beforeSrc ? (
            <button
              type="button"
              onClick={() => setCompare((v) => !v)}
              className="rk-chip !py-1 !text-[10.5px]"
              data-active={compare}
            >
              {compare ? <Columns2 className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
              {compare ? "Before / After" : "Output only"}
            </button>
          ) : null}
          {allowCheckerboard ? (
            <button
              type="button"
              onClick={() => setChecker((v) => !v)}
              className="rk-chip !py-1 !text-[10.5px]"
              data-active={checker}
            >
              <Grid2x2 className="h-3 w-3" />
              Grid
            </button>
          ) : null}
        </div>
        {compare && beforeSrc ? (
          <span className="text-[10.5px] tabular-nums" style={{ color: "var(--text-muted)" }}>
            Drag slider · {pos}%
          </span>
        ) : null}
      </div>

      <div
        className={`relative flex min-h-[160px] items-center justify-center overflow-hidden rounded-lg p-2 ${checker ? "rk-checkerboard" : ""}`}
        style={{
          backgroundColor: checker ? undefined : "var(--bg-canvas)",
          border: "1px solid var(--border-subtle)",
        }}
      >
        {compare && beforeSrc ? (
          <div className="relative flex w-full select-none items-center justify-center overflow-hidden rounded">
            <img
              src={afterSrc}
              alt={`${alt} after`}
              className="max-h-72 max-w-full object-contain"
              draggable={false}
            />
            <div
              className="pointer-events-none absolute inset-0 flex items-center justify-center overflow-hidden"
              style={{ clipPath: `inset(0 ${100 - pos}% 0 0)` }}
            >
              <img
                src={beforeSrc}
                alt={`${alt} before`}
                className="max-h-72 max-w-full object-contain"
                draggable={false}
              />
            </div>
            <div
              className="pointer-events-none absolute inset-y-0 w-[2px]"
              style={{ left: `${pos}%`, background: "var(--accent)" }}
            >
              <span
                className="absolute left-1/2 top-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full text-[10px] font-bold text-white"
                style={{ background: "var(--accent)", boxShadow: "0 2px 8px rgba(0,0,0,0.35)" }}
              >
                ↔
              </span>
            </div>
            <span
              className="pointer-events-none absolute left-2 top-2 rounded px-1.5 py-0.5 text-[10px] font-medium text-white"
              style={{ background: "rgba(9,9,11,0.72)" }}
            >
              Before
            </span>
            <span
              className="pointer-events-none absolute right-2 top-2 rounded px-1.5 py-0.5 text-[10px] font-medium text-white"
              style={{ background: "rgba(232,93,42,0.88)" }}
            >
              After
            </span>
            <input
              type="range"
              min={0}
              max={100}
              value={pos}
              aria-label="Before and after comparison position"
              onChange={(e) => setPos(Number(e.target.value))}
              className="absolute inset-0 h-full w-full cursor-ew-resize opacity-0"
            />
          </div>
        ) : (
          <img
            src={afterSrc}
            alt={alt}
            className="max-h-72 max-w-full rounded object-contain"
          />
        )}
      </div>
    </div>
  );
}
