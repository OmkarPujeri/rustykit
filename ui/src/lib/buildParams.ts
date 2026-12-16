import type { FieldValues, ToolContract } from "./toolContract";

export function initialFieldValues(contract: ToolContract): FieldValues {
  const values: FieldValues = {};
  for (const field of contract.fields) {
    if (field.defaultValue !== undefined) {
      values[field.key] =
        typeof field.defaultValue === "boolean" ? field.defaultValue : String(field.defaultValue);
    }
  }
  return values;
}

export function buildFieldParams(
  contract: ToolContract,
  values: FieldValues
): Record<string, unknown> {
  const params: Record<string, unknown> = {};

  for (const field of contract.fields) {
    const raw = values[field.key];
    if (raw === undefined || raw === "") continue;
    if (field.showIf && !field.showIf(values)) continue;

    if (field.type === "checkbox") {
      params[field.key] = Boolean(raw);
      continue;
    }
    if (field.type === "items") {
      const parsed = JSON.parse(String(raw));
      if (!Array.isArray(parsed) || parsed.length === 0) continue;
      params[field.key] = parsed;
      continue;
    }
    if (field.type === "number" || field.type === "range") {
      const n = Number(raw);
      if (!Number.isNaN(n)) params[field.key] = n;
      continue;
    }
    if (
      (field.type === "select" || field.type === "segment") &&
      /^-?\d+(\.\d+)?$/.test(String(raw))
    ) {
      params[field.key] = Number(raw);
      continue;
    }
    params[field.key] = coerceValue(field.key, String(raw), contract.coerce);
  }

  return params;
}

function coerceValue(
  key: string,
  raw: string,
  coerce: ToolContract["coerce"]
): unknown {
  const mode = coerce?.[key];
  if (!mode) return raw;
  if (mode === "json") return JSON.parse(raw) as unknown;
  if (mode === "number-list") {
    return raw
      .split(/[\s,;]+/)
      .map((s) => s.trim())
      .filter(Boolean)
      .map((s) => Number(s));
  }
  if (mode === "key-value") {
    const out: Record<string, string> = {};
    for (const line of raw.split(/\r?\n/)) {
      const [key, ...rest] = line.split("=");
      if (!key.trim()) continue;
      out[key.trim()] = rest.join("=").trim();
    }
    return out;
  }
  return raw.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
}
