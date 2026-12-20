import { ColorField, ItemsEditor, RangeField, SegmentedControl, Select, Textarea, TextInput } from "./ui";
import type { FieldSpec, FieldValues } from "../lib/toolContract";

interface ToolFieldsProps {
  fields: FieldSpec[];
  values: FieldValues;
  onChange: (key: string, value: string | boolean) => void;
  disabled?: boolean;
}

export function ToolFields({ fields, values, onChange, disabled }: ToolFieldsProps) {
  const visible = fields.filter((field) => !field.showIf || field.showIf(values));
  if (visible.length === 0) return null;

  return (
    <div className="grid gap-x-3 gap-y-3 sm:grid-cols-2">
      {visible.map((field) => {
        const value = values[field.key];
        const stringValue = typeof value === "string" ? value : "";
        const wide = field.type === "textarea" || field.type === "items" || field.type === "range" || field.type === "segment";
        const id = `field-${field.key}`;

        if (field.type === "checkbox") {
          return (
            <label
              key={field.key}
              className={`flex cursor-pointer items-center gap-2.5 ${wide ? "sm:col-span-2" : ""}`}
            >
              <input
                type="checkbox"
                className="rk-checkbox"
                checked={Boolean(value)}
                disabled={disabled}
                onChange={(e) => onChange(field.key, e.target.checked)}
              />
              <span className="text-[12.5px]" style={{ color: "var(--text-primary)" }}>
                {field.label}
              </span>
            </label>
          );
        }

        return (
          <div key={field.key} className={wide ? "sm:col-span-2" : ""}>
            <label htmlFor={id} className="rk-label">
              {field.label}
              {field.required ? <span style={{ color: "var(--accent)" }}> *</span> : null}
            </label>

            {field.type === "select" ? (
              <Select
                id={id}
                value={stringValue || String(field.defaultValue ?? "")}
                options={field.options ?? []}
                disabled={disabled}
                onChange={(e) => onChange(field.key, e.target.value)}
              />
            ) : field.type === "segment" ? (
              <SegmentedControl
                value={stringValue}
                label={field.label}
                options={field.options ?? []}
                disabled={disabled}
                onChange={(v) => onChange(field.key, v)}
              />
            ) : field.type === "range" ? (
              <RangeField
                value={stringValue}
                label={field.label}
                min={field.min ?? 0}
                max={field.max ?? 100}
                step={field.step}
                unit={field.unit}
                onChange={(v) => onChange(field.key, v)}
              />
            ) : field.type === "textarea" ? (
              <Textarea
                id={id}
                rows={3}
                value={stringValue}
                placeholder={field.placeholder}
                disabled={disabled}
                onChange={(e) => onChange(field.key, e.target.value)}
              />
            ) : field.type === "items" ? (
              <ItemsEditor
                value={stringValue || "[]"}
                onChange={(json) => onChange(field.key, json)}
              />
            ) : field.type === "date" ? (
              <TextInput
                id={id}
                type="date"
                value={stringValue}
                disabled={disabled}
                onChange={(e) => onChange(field.key, e.target.value)}
              />
            ) : field.type === "color" ? (
              <ColorField
                id={id}
                value={stringValue}
                placeholder={field.placeholder}
                disabled={disabled}
                onChange={(v) => onChange(field.key, v)}
              />
            ) : (
              <div className="relative">
                <TextInput
                  id={id}
                  type={field.type === "password" ? "password" : field.type === "number" ? "number" : "text"}
                  inputMode={field.type === "number" ? "decimal" : undefined}
                  value={stringValue}
                  placeholder={field.placeholder}
                  min={field.min}
                  max={field.max}
                  step={field.step}
                  disabled={disabled}
                  className={field.unit ? "pr-10" : ""}
                  onChange={(e) => onChange(field.key, e.target.value)}
                />
                {field.unit ? (
                  <span
                    className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-[11px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {field.unit}
                  </span>
                ) : null}
              </div>
            )}

            {field.helper ? <p className="rk-help">{field.helper}</p> : null}
          </div>
        );
      })}
    </div>
  );
}
