import { useMemo, useState } from "react";
import { Check, Copy } from "lucide-react";
import { CodeView } from "../CodeView";
import { Badge, Banner, Panel, PanelHeader } from "../ui";

export const JWT_STUDIO_MODES = new Set(["jwt-decoder", "jwt-inspect"]);

function decodeB64Url(segment: string): string {
  const norm = segment.replace(/-/g, "+").replace(/_/g, "/");
  const padded = norm + "=".repeat((4 - (norm.length % 4)) % 4);
  const bin = atob(padded);
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

function fmtTs(epoch: unknown): string | null {
  if (typeof epoch !== "number" || !Number.isFinite(epoch)) return null;
  const d = new Date(epoch * 1000);
  if (Number.isNaN(d.getTime())) return null;
  return d.toLocaleString();
}

export function JwtStudio({ token }: { token: string }) {
  const [copied, setCopied] = useState<string | null>(null);

  const parsed = useMemo(() => {
    const clean = token.trim().replace(/^Bearer\s+/i, "");
    if (!clean) return { empty: true as const };
    const parts = clean.split(".");
    if (parts.length !== 3) {
      return { error: "A JWT must have 3 dot-separated parts: header.payload.signature." };
    }
    try {
      const headerJson = JSON.parse(decodeB64Url(parts[0])) as Record<string, unknown>;
      const payloadJson = JSON.parse(decodeB64Url(parts[1])) as Record<string, unknown>;
      const nowSec = Math.floor(Date.now() / 1000);
      const exp = typeof payloadJson.exp === "number" ? payloadJson.exp : null;
      const expired = exp !== null ? exp < nowSec : null;
      return {
        parts,
        headerJson,
        payloadJson,
        expired,
        alg: typeof headerJson.alg === "string" ? headerJson.alg : "unknown",
        iat: fmtTs(payloadJson.iat),
        exp: fmtTs(payloadJson.exp),
        nbf: fmtTs(payloadJson.nbf),
      };
    } catch {
      return { error: "Could not base64url-decode the JWT header or payload as valid JSON." };
    }
  }, [token]);

  const copy = (value: string, key: string) => {
    navigator.clipboard.writeText(value).then(() => {
      setCopied(key);
      window.setTimeout(() => setCopied((p) => (p === key ? null : p)), 1200);
    });
  };

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Decoded JWT"
        subtitle="Decoded locally in memory"
        actions={
          "alg" in parsed ? (
            <div className="flex items-center gap-1.5">
              <Badge tone="accent">{parsed.alg}</Badge>
              {parsed.expired === true ? (
                <span className="rounded px-2 py-0.5 text-[10.5px] font-medium" style={{ background: "var(--danger-tint)", color: "var(--danger)" }}>
                  Expired
                </span>
              ) : parsed.expired === false ? (
                <span className="rounded px-2 py-0.5 text-[10.5px] font-medium" style={{ background: "var(--success-tint)", color: "var(--success)" }}>
                  Unexpired
                </span>
              ) : null}
            </div>
          ) : null
        }
      />

      <div className="space-y-3 p-4">
        {"empty" in parsed ? (
          <div className="flex h-56 items-center justify-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            Paste a JWT on the left to inspect Header, Payload, and Claims live.
          </div>
        ) : "error" in parsed ? (
          <Banner tone="danger">{parsed.error}</Banner>
        ) : (
          <>
            <div className="break-all rounded-lg p-3 font-mono-code text-[11.5px] leading-relaxed" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
              <span style={{ color: "#f87171" }}>{parsed.parts[0]}</span>
              <span style={{ color: "var(--text-muted)" }}>.</span>
              <span style={{ color: "#c084fc" }}>{parsed.parts[1]}</span>
              <span style={{ color: "var(--text-muted)" }}>.</span>
              <span style={{ color: "#60a5fa" }}>{parsed.parts[2]}</span>
            </div>

            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-semibold" style={{ color: "#f87171" }}>
                  Header
                </span>
                <button
                  type="button"
                  onClick={() => copy(JSON.stringify(parsed.headerJson, null, 2), "h")}
                  className="inline-flex items-center gap-1 text-[10.5px] cursor-pointer"
                  style={{ color: "var(--text-muted)" }}
                >
                  {copied === "h" ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                  {copied === "h" ? "Copied" : "Copy"}
                </button>
              </div>
              <CodeView code={JSON.stringify(parsed.headerJson, null, 2)} ext="json" maxHeightClass="max-h-[160px]" />
            </div>

            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-semibold" style={{ color: "#c084fc" }}>
                  Payload
                </span>
                <button
                  type="button"
                  onClick={() => copy(JSON.stringify(parsed.payloadJson, null, 2), "p")}
                  className="inline-flex items-center gap-1 text-[10.5px] cursor-pointer"
                  style={{ color: "var(--text-muted)" }}
                >
                  {copied === "p" ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                  {copied === "p" ? "Copied" : "Copy"}
                </button>
              </div>
              <CodeView code={JSON.stringify(parsed.payloadJson, null, 2)} ext="json" maxHeightClass="max-h-[240px]" />
            </div>

            {(parsed.iat || parsed.exp || parsed.nbf) ? (
              <div className="overflow-hidden rounded-lg" style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}>
                {parsed.iat ? (
                  <div className="flex justify-between px-3 py-1.5 text-[11.5px]" style={{ borderBottom: "1px solid var(--border-subtle)" }}>
                    <span style={{ color: "var(--text-muted)" }}>Issued at (iat)</span>
                    <span className="font-mono-code tabular-nums">{parsed.iat}</span>
                  </div>
                ) : null}
                {parsed.nbf ? (
                  <div className="flex justify-between px-3 py-1.5 text-[11.5px]" style={{ borderBottom: "1px solid var(--border-subtle)" }}>
                    <span style={{ color: "var(--text-muted)" }}>Not before (nbf)</span>
                    <span className="font-mono-code tabular-nums">{parsed.nbf}</span>
                  </div>
                ) : null}
                {parsed.exp ? (
                  <div className="flex justify-between px-3 py-1.5 text-[11.5px]">
                    <span style={{ color: "var(--text-muted)" }}>Expires (exp)</span>
                    <span className="font-mono-code tabular-nums" style={{ color: parsed.expired ? "var(--danger)" : "var(--success)" }}>
                      {parsed.exp}
                    </span>
                  </div>
                ) : null}
              </div>
            ) : null}

            <p className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
              Click Run with an optional secret on the left to verify the HMAC signature via the Rust engine.
            </p>
          </>
        )}
      </div>
    </Panel>
  );
}
