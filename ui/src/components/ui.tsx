import type {
  ButtonHTMLAttributes,
  HTMLAttributes,
  InputHTMLAttributes,
  ReactNode,
  SelectHTMLAttributes,
} from "react";
import { AlertCircle, CheckCircle2, Info, Loader2, Plus, Trash2 } from "lucide-react";

type Variant = "primary" | "secondary" | "ghost" | "danger";
type Size = "sm" | "md" | "lg";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  loading?: boolean;
}

export function Button({
  variant = "secondary",
  size = "md",
  loading = false,
  className = "",
  disabled,
  children,
  ...props
}: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled || loading}
      className={`rk-btn rk-btn-${variant} rk-btn-${size} ${className}`}
      {...props}
    >
      {loading ? <Loader2 className="h-3.5 w-3.5 rk-spin" aria-hidden /> : null}
      {children}
    </button>
  );
}

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  tone?: "default" | "danger";
}

export function IconButton({
  label,
  tone = "default",
  className = "",
  children,
  ...props
}: IconButtonProps) {
  return (
    <button
      type="button"
      className={`rk-iconbtn ${className}`}
      style={tone === "danger" ? { color: "var(--danger)" } : undefined}
      aria-label={label}
      title={label}
      {...props}
    >
      {children}
    </button>
  );
}

export function Panel({
  className = "",
  children,
  ...props
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={`rk-panel ${className}`} {...props}>
      {children}
    </div>
  );
}

export function PanelHeader({
  title,
  subtitle,
  actions,
  icon,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
  icon?: ReactNode;
}) {
  return (
    <div className="rk-panel-header">
      <div className="flex min-w-0 items-center gap-2.5">
        {icon ? <span className="shrink-0">{icon}</span> : null}
        <div className="min-w-0">
          <div
            className="truncate text-[12px] font-semibold tracking-[0.02em]"
            style={{ color: "var(--text-primary)" }}
          >
            {title}
          </div>
          {subtitle ? (
            <div className="truncate text-[11px]" style={{ color: "var(--text-muted)" }}>
              {subtitle}
            </div>
          ) : null}
        </div>
      </div>
      {actions ? <div className="flex shrink-0 items-center gap-1.5">{actions}</div> : null}
    </div>
  );
}

export function SectionLabel({ children }: { children: ReactNode }) {
  return (
    <div
      className="text-[10px] font-semibold uppercase tracking-[0.08em]"
      style={{ color: "var(--text-muted)" }}
    >
      {children}
    </div>
  );
}

export function Field({
  label,
  helper,
  htmlFor,
  children,
}: {
  label: ReactNode;
  helper?: ReactNode;
  htmlFor?: string;
  children: ReactNode;
}) {
  return (
    <div>
      <label className="rk-label" htmlFor={htmlFor}>
        {label}
      </label>
      {children}
      {helper ? <p className="rk-help">{helper}</p> : null}
    </div>
  );
}

export function ColorField({
  id,
  value,
  placeholder = "#e85d2a",
  disabled,
  onChange,
}: {
  id?: string;
  value: string;
  placeholder?: string;
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  const trimmed = value.trim();
  const isEmpty = trimmed.length === 0;
  const swatchHex = /^#[0-9a-fA-F]{6}$/.test(trimmed)
    ? trimmed
    : /^#[0-9a-fA-F]{3}$/.test(trimmed)
      ? `#${trimmed[1]}${trimmed[1]}${trimmed[2]}${trimmed[2]}${trimmed[3]}${trimmed[3]}`
      : /^#[0-9a-fA-F]{6}$/.test(placeholder.trim())
        ? placeholder.trim()
        : "#e85d2a";
  return (
    <div className="flex items-center gap-2">
      <label
        className={`relative flex h-9 w-10 shrink-0 cursor-pointer items-center justify-center overflow-hidden rounded-lg ${isEmpty ? "rk-checkerboard" : ""}`}
        style={{
          background: isEmpty ? undefined : swatchHex,
          border: "1px solid var(--border-strong)",
          opacity: disabled ? 0.5 : 1,
        }}
        title={isEmpty ? "Unset — click to pick a color" : `Pick color (${swatchHex})`}
      >
        <input
          type="color"
          value={swatchHex}
          disabled={disabled}
          onChange={(e) => onChange(e.target.value)}
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
          aria-label="Color swatch"
        />
      </label>
      <TextInput
        id={id}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        spellCheck={false}
        className="rk-input-mono uppercase"
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}

export function TextInput({ className = "", ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={`rk-input ${className}`} {...props} />;
}

export function Textarea({
  className = "",
  mono = false,
  ...props
}: React.TextareaHTMLAttributes<HTMLTextAreaElement> & { mono?: boolean }) {
  return (
    <textarea
      className={`rk-input ${mono ? "rk-input-mono" : ""} resize-y ${className}`}
      {...props}
    />
  );
}

export function Select({
  className = "",
  options,
  ...props
}: SelectHTMLAttributes<HTMLSelectElement> & {
  options: { value: string; label: string }[];
}) {
  return (
    <select className={`rk-input ${className}`} {...props}>
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Checkbox({
  label,
  checked,
  onChange,
  disabled,
}: {
  label: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <label className="flex cursor-pointer items-center gap-2.5 py-1">
      <input
        type="checkbox"
        className="rk-checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="text-[12.5px]" style={{ color: "var(--text-primary)" }}>
        {label}
      </span>
    </label>
  );
}

export function SegmentedControl({
  value,
  options,
  onChange,
  disabled,
  label,
}: {
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
  disabled?: boolean;
  label?: string;
}) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="flex w-full gap-0.5 rounded-lg p-0.5"
      style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
    >
      {options.map((o) => {
        const active = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={active}
            disabled={disabled}
            onClick={() => onChange(o.value)}
            className="flex-1 rounded-md px-2 py-1.5 text-[11.5px] font-medium transition-colors disabled:opacity-50 cursor-pointer"
            style={{
              background: active ? "var(--bg-surface)" : "transparent",
              color: active ? "var(--text-primary)" : "var(--text-muted)",
              boxShadow: active ? "0 1px 3px rgba(0,0,0,0.18)" : undefined,
            }}
          >
            {o.label}
          </button>
        );
      })}
    </div>
  );
}

export function RangeField({
  value,
  min,
  max,
  step = 1,
  unit,
  label,
  onChange,
}: {
  value: string;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  label?: string;
  onChange: (value: string) => void;
}) {
  const numeric = Number(value);
  const shown = Number.isFinite(numeric) ? numeric : min;
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        className="rk-range"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={shown}
        onChange={(e) => onChange(e.target.value)}
      />
      <div
        className="flex h-7 w-16 shrink-0 items-center justify-center rounded-md text-[11.5px] font-medium tabular-nums"
        style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
      >
        {shown}
        {unit ? <span style={{ color: "var(--text-muted)" }}>{unit}</span> : null}
      </div>
    </div>
  );
}

export function Badge({
  children,
  tone = "default",
}: {
  children: ReactNode;
  tone?: "default" | "accent";
}) {
  return <span className={`rk-badge ${tone === "accent" ? "rk-badge-accent" : ""}`}>{children}</span>;
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="rk-kbd">{children}</kbd>;
}

export function Banner({
  tone = "info",
  children,
  action,
}: {
  tone?: "info" | "success" | "warning" | "danger";
  children: ReactNode;
  action?: ReactNode;
}) {
  const Icon =
    tone === "success" ? CheckCircle2 : tone === "danger" ? AlertCircle : tone === "warning" ? AlertCircle : Info;
  return (
    <div
      role={tone === "danger" ? "alert" : "status"}
      className={`rk-banner ${tone !== "info" ? `rk-banner-${tone}` : ""}`}
    >
      <Icon className="mt-0.5 h-4 w-4 shrink-0" aria-hidden />
      <div className="min-w-0 flex-1 break-words">{children}</div>
      {action ? <div className="shrink-0">{action}</div> : null}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon?: ReactNode;
  title: ReactNode;
  description?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex min-h-[220px] flex-1 flex-col items-center justify-center gap-2.5 p-8 text-center">
      {icon ? <div style={{ color: "var(--text-muted)" }}>{icon}</div> : null}
      <div className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
        {title}
      </div>
      {description ? (
        <div className="max-w-sm text-[12px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
          {description}
        </div>
      ) : null}
      {action ? <div className="mt-1">{action}</div> : null}
    </div>
  );
}

export function Spinner({ className = "h-4 w-4" }: { className?: string }) {
  return <Loader2 className={`rk-spin ${className}`} aria-hidden />;
}

/* ----------------------------- line items ------------------------------ */

export interface LineItem {
  name: string;
  description: string;
  quantity: number;
  rate: number;
}

function parseItems(value: string): LineItem[] {
  try {
    const parsed = JSON.parse(value || "[]");
    if (!Array.isArray(parsed)) return [];
    return parsed.map((row) => ({
      name: String(row?.name ?? ""),
      description: String(row?.description ?? ""),
      quantity: Number(row?.quantity ?? 1) || 1,
      rate: Number(row?.rate ?? 0) || 0,
    }));
  } catch {
    return [];
  }
}

export function ItemsEditor({
  value,
  onChange,
}: {
  value: string;
  onChange: (json: string) => void;
}) {
  const items = parseItems(value);

  const update = (rows: LineItem[]) => onChange(JSON.stringify(rows));

  return (
    <div className="space-y-2">
      {items.length === 0 ? (
        <div
          className="rounded-lg px-3 py-4 text-center text-[11.5px]"
          style={{ background: "var(--bg-well)", border: "1px dashed var(--border-strong)", color: "var(--text-muted)" }}
        >
          No line items yet.
        </div>
      ) : (
        <div className="space-y-1.5">
          {items.map((item, idx) => (
            <div
              key={idx}
              className="grid grid-cols-[1fr_52px_74px_28px] items-center gap-1.5 rounded-md p-1.5"
              style={{ background: "var(--bg-well)", border: "1px solid var(--border-subtle)" }}
            >
              <input
                className="rk-input !py-1.5"
                value={item.name}
                placeholder={idx === 0 ? "Item or service" : "Item"}
                onChange={(e) =>
                  update(items.map((r, i) => (i === idx ? { ...r, name: e.target.value } : r)))
                }
              />
              <input
                className="rk-input !py-1.5 text-center tabular-nums"
                type="number"
                min={1}
                value={item.quantity}
                aria-label="Quantity"
                onChange={(e) =>
                  update(
                    items.map((r, i) =>
                      i === idx ? { ...r, quantity: Number(e.target.value) } : r
                    )
                  )
                }
              />
              <input
                className="rk-input !py-1.5 text-right tabular-nums"
                type="number"
                min={0}
                step="0.01"
                value={item.rate}
                aria-label="Rate"
                onChange={(e) =>
                  update(
                    items.map((r, i) => (i === idx ? { ...r, rate: Number(e.target.value) } : r))
                  )
                }
              />
              <IconButton
                label={`Remove ${item.name || `item ${idx + 1}`}`}
                tone="danger"
                onClick={() => update(items.filter((_, i) => i !== idx))}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </IconButton>
            </div>
          ))}
        </div>
      )}
      <Button
        size="sm"
        variant="ghost"
        onClick={() =>
          update([...items, { name: "", description: "", quantity: 1, rate: 0 }])
        }
      >
        <Plus className="h-3.5 w-3.5" />
        Add item
      </Button>
    </div>
  );
}
