import { useMemo } from "react";

interface Token {
  type: "key" | "str" | "num" | "bool" | "null" | "punc" | "comment" | "prop" | "plain";
  text: string;
}

function tokenizeJson(src: string): Token[] {
  const re =
    /("(?:\\u[a-fA-F0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(?:true|false)\b|\bnull\b|-?\d+(?:\.\d*)?(?:[eE][+-]?\d+)?|[{}\[\],:])/g;
  const out: Token[] = [];
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = re.exec(src)) !== null) {
    if (match.index > last) out.push({ type: "plain", text: src.slice(last, match.index) });
    const raw = match[0];
    if (raw.startsWith('"')) {
      if (match[2]) {
        const colonIdx = raw.lastIndexOf(":");
        out.push({ type: "key", text: raw.slice(0, colonIdx) });
        out.push({ type: "punc", text: ":" });
      } else {
        out.push({ type: "str", text: raw });
      }
    } else if (raw === "true" || raw === "false") {
      out.push({ type: "bool", text: raw });
    } else if (raw === "null") {
      out.push({ type: "null", text: raw });
    } else if (/^[{}\[\],:]$/.test(raw)) {
      out.push({ type: "punc", text: raw });
    } else {
      out.push({ type: "num", text: raw });
    }
    last = re.lastIndex;
  }
  if (last < src.length) out.push({ type: "plain", text: src.slice(last) });
  return out;
}

function tokenizeCss(src: string): Token[] {
  const re =
    /(\/\*[\s\S]*?\*\/|"[^"]*"|'[^']*'|#[0-9a-fA-F]{3,8}\b|[a-z-]+(?=\s*:)|-?\d+(?:\.\d+)?(?:px|rem|em|%|deg|s|ms|vh|vw|fr)?\b|[{}:;,()])/g;
  const out: Token[] = [];
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = re.exec(src)) !== null) {
    if (match.index > last) out.push({ type: "plain", text: src.slice(last, match.index) });
    const raw = match[0];
    if (raw.startsWith("/*")) out.push({ type: "comment", text: raw });
    else if (raw.startsWith('"') || raw.startsWith("'")) out.push({ type: "str", text: raw });
    else if (raw.startsWith("#")) out.push({ type: "bool", text: raw });
    else if (/^[{}:;,()]$/.test(raw)) out.push({ type: "punc", text: raw });
    else if (/^-?\d/.test(raw)) out.push({ type: "num", text: raw });
    else out.push({ type: "prop", text: raw });
    last = re.lastIndex;
  }
  if (last < src.length) out.push({ type: "plain", text: src.slice(last) });
  return out;
}

function tokenizeMarkup(src: string): Token[] {
  const re = /(<!--[\s\S]*?-->|<\/?[a-zA-Z0-9:_-]+|\s+[a-zA-Z0-9:_-]+(?==)|"[^"]*"|'[^']*'|\/?>)/g;
  const out: Token[] = [];
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = re.exec(src)) !== null) {
    if (match.index > last) out.push({ type: "plain", text: src.slice(last, match.index) });
    const raw = match[0];
    if (raw.startsWith("<!--")) out.push({ type: "comment", text: raw });
    else if (raw.startsWith("<")) out.push({ type: "key", text: raw });
    else if (raw === ">" || raw === "/>") out.push({ type: "punc", text: raw });
    else if (raw.startsWith('"') || raw.startsWith("'")) out.push({ type: "str", text: raw });
    else out.push({ type: "prop", text: raw });
    last = re.lastIndex;
  }
  if (last < src.length) out.push({ type: "plain", text: src.slice(last) });
  return out;
}

const TOKEN_COLOR: Record<Token["type"], string | undefined> = {
  key: "var(--tok-key)",
  str: "var(--tok-str)",
  num: "var(--tok-num)",
  bool: "var(--tok-bool)",
  null: "var(--tok-null)",
  punc: "var(--tok-punc)",
  comment: "var(--tok-comment)",
  prop: "var(--tok-prop)",
  plain: undefined,
};

export function detectLang(code: string, ext?: string): "json" | "css" | "markup" | "plain" {
  const lower = (ext ?? "").toLowerCase();
  if (lower === "json") return "json";
  if (lower === "css") return "css";
  if (lower === "html" || lower === "htm" || lower === "xml" || lower === "svg") return "markup";
  const trimmed = code.trim();
  if ((trimmed.startsWith("{") && trimmed.endsWith("}")) || (trimmed.startsWith("[") && trimmed.endsWith("]"))) {
    return "json";
  }
  if (trimmed.startsWith("<") && trimmed.includes(">")) return "markup";
  return "plain";
}

export function CodeView({
  code,
  ext,
  wrap = true,
  maxHeightClass = "max-h-[460px]",
}: {
  code: string;
  ext?: string;
  wrap?: boolean;
  maxHeightClass?: string;
}) {
  const lang = useMemo(() => detectLang(code, ext), [code, ext]);
  const tokens = useMemo(() => {
    if (code.length > 40_000) return null;
    if (lang === "json") return tokenizeJson(code);
    if (lang === "css") return tokenizeCss(code);
    if (lang === "markup") return tokenizeMarkup(code);
    return null;
  }, [code, lang]);

  return (
    <pre
      className={`${maxHeightClass} overflow-auto rounded-lg p-3 font-mono-code text-[12px] leading-relaxed ${wrap ? "whitespace-pre-wrap break-words" : "whitespace-pre"}`}
      style={{
        background: "var(--bg-well)",
        color: "var(--text-primary)",
        border: "1px solid var(--border-strong)",
      }}
    >
      {tokens
        ? tokens.map((tok, i) =>
            TOKEN_COLOR[tok.type] ? (
              <span key={i} style={{ color: TOKEN_COLOR[tok.type] }}>
                {tok.text}
              </span>
            ) : (
              tok.text
            )
          )
        : code}
    </pre>
  );
}
