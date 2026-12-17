import * as RSelect from "@radix-ui/react-select";
import * as RSwitch from "@radix-ui/react-switch";
import { animate, motion, useMotionValue, useTransform } from "motion/react";
import { Check, ChevronDown, X } from "lucide-react";
import { forwardRef, useEffect, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cx } from "../lib/format";
import type { Opt, Value } from "../lib/types";

// ------------------------------------------------------------------ button

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md" | "lg";
  icon?: ReactNode;
};

export const Button = forwardRef<HTMLButtonElement, BtnProps>(function Button(
  { variant = "secondary", size = "md", icon, className, children, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      {...rest}
      className={cx(
        "press inline-flex items-center justify-center gap-2 whitespace-nowrap font-medium disabled:opacity-40",
        size === "sm" && "h-8 rounded-[10px] px-3 text-[12.5px]",
        size === "md" && "h-9 rounded-[11px] px-3.5 text-[13px]",
        size === "lg" && "h-11 rounded-[13px] px-5 text-[14px]",
        variant === "primary" && "bg-ink text-white shadow-[0_1px_2px_rgb(0_0_0/0.2),inset_0_1px_0_rgb(255_255_255/0.12)] hover:bg-[#2a2a2a]",
        variant === "secondary" && "bg-white text-ink shadow-[0_0_0_1px_var(--color-line-strong),0_1px_2px_rgb(0_0_0/0.04)] hover:bg-hover",
        variant === "ghost" && "text-ink-2 hover:bg-black/[0.045] hover:text-ink",
        variant === "danger" && "text-bad hover:bg-bad-bg",
        className,
      )}
    >
      {icon}
      {children}
    </button>
  );
});

export function IconButton({ label, children, className, ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button
      aria-label={label}
      title={label}
      {...rest}
      className={cx("press grid size-8 place-items-center rounded-[9px] text-ink-2 shadow-[0_0_0_1px_var(--color-line)] hover:bg-hover hover:text-ink", className)}
    >
      {children}
    </button>
  );
}

// ------------------------------------------------------------------ badge

export function Badge({ tone = "neutral", children, className }: { tone?: "good" | "bad" | "warn" | "neutral"; children: ReactNode; className?: string }) {
  return (
    <span
      className={cx(
        "inline-flex h-[22px] items-center gap-1 rounded-[7px] px-2 text-[11.5px] font-medium",
        tone === "good" && "bg-good-bg text-good",
        tone === "bad" && "bg-bad-bg text-bad",
        tone === "warn" && "bg-warn-bg text-warn",
        tone === "neutral" && "bg-black/[0.045] text-ink-2",
        className,
      )}
    >
      {children}
    </span>
  );
}

export function ProviderMark({ mono, color, size = 32, muted }: { mono: string; color: string; size?: number; muted?: boolean }) {
  const dark = ["#111111", "#2545D3", "#3B5BFD", "#0A7CD6", "#1A73E8", "#6D5DF6", "#F55036"].includes(color);
  return (
    <span
      className={cx("grid shrink-0 place-items-center font-semibold tracking-tight", muted && "opacity-50 grayscale")}
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.3,
        background: color,
        color: dark ? "white" : "#0b2a1b",
        fontSize: size * 0.36,
        boxShadow: "inset 0 0 0 1px rgb(0 0 0 / 0.06), inset 0 1px 0 rgb(255 255 255 / 0.25)",
      }}
    >
      {mono}
    </span>
  );
}

// ------------------------------------------------------------------ select

export function Select({
  value, options, onChange, className, disabled, align = "start",
}: {
  value: Value;
  options: Opt[];
  onChange: (v: Value) => void;
  className?: string;
  disabled?: boolean;
  align?: "start" | "end";
}) {
  const key = (v: Value) => JSON.stringify(v);
  const current = options.find((o) => key(o.value) === key(value)) ?? options[0];
  return (
    <RSelect.Root
      value={key(current?.value ?? "")}
      onValueChange={(k) => onChange(options.find((o) => key(o.value) === k)!.value)}
      disabled={disabled}
    >
      <RSelect.Trigger
        className={cx(
          "press group flex h-9 w-full items-center justify-between gap-2 rounded-[11px] bg-white pl-3 pr-2.5 text-left text-[13px] shadow-[0_0_0_1px_var(--color-line-strong),0_1px_2px_rgb(0_0_0/0.03)] outline-none hover:bg-hover data-[state=open]:shadow-[0_0_0_1px_rgb(0_0_0/0.25),0_0_0_4px_rgb(0_0_0/0.04)] disabled:opacity-40",
          className,
        )}
      >
        <span className="truncate">
          <RSelect.Value>{current?.label}</RSelect.Value>
        </span>
        <ChevronDown className="size-3.5 shrink-0 text-ink-3 transition-transform duration-200 group-data-[state=open]:rotate-180" />
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content
          position="popper"
          sideOffset={6}
          align={align}
          className="pop z-50 max-h-[min(360px,var(--radix-select-content-available-height))] min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-[13px] bg-white p-1 shadow-[var(--shadow-pop)]"
        >
          <RSelect.Viewport className="scroll-soft">
            {options.map((o) => (
              <RSelect.Item
                key={key(o.value)}
                value={key(o.value)}
                className="relative flex cursor-default select-none items-center justify-between gap-6 rounded-[9px] py-2 pl-2.5 pr-8 text-[13px] outline-none data-[highlighted]:bg-hover"
              >
                <RSelect.ItemText>{o.label}</RSelect.ItemText>
                {o.hint && <span className="text-[11.5px] text-ink-3">{o.hint}</span>}
                <RSelect.ItemIndicator className="absolute right-2.5">
                  <Check className="size-3.5" />
                </RSelect.ItemIndicator>
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  );
}

// ------------------------------------------------------------------ switch

export function Switch({ checked, onChange, disabled }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <RSwitch.Root
      checked={checked}
      onCheckedChange={onChange}
      disabled={disabled}
      className="relative h-[22px] w-[38px] shrink-0 rounded-full bg-black/[0.12] transition-colors duration-200 data-[state=checked]:bg-ink disabled:opacity-40"
    >
      <RSwitch.Thumb className="block size-[18px] translate-x-[2px] rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.2)] transition-transform duration-200 ease-[var(--ease-out)] data-[state=checked]:translate-x-[18px]" />
    </RSwitch.Root>
  );
}

// ------------------------------------------------------------- terms input

export function TermsInput({ value, onChange, placeholder }: { value: string[]; onChange: (v: string[]) => void; placeholder?: string }) {
  const [draft, setDraft] = useState("");
  const add = (raw: string) => {
    const parts = raw.split(/[,\n]/).map((t) => t.trim()).filter(Boolean);
    if (parts.length) onChange([...value, ...parts.filter((p) => !value.includes(p))]);
    setDraft("");
  };
  return (
    <div className="flex min-h-9 flex-wrap items-center gap-1.5 rounded-[11px] bg-white p-1.5 shadow-[0_0_0_1px_var(--color-line-strong)] focus-within:shadow-[0_0_0_1px_rgb(0_0_0/0.25),0_0_0_4px_rgb(0_0_0/0.04)]">
      {value.map((t) => (
        <motion.span
          layout
          initial={{ opacity: 0, scale: 0.9 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.16 }}
          key={t}
          className="inline-flex h-6 items-center gap-1 rounded-[7px] bg-black/[0.05] pl-2 pr-1 text-[12px]"
        >
          {t}
          <button aria-label={`Remove ${t}`} className="grid size-4 place-items-center rounded text-ink-3 hover:bg-black/[0.06] hover:text-ink" onClick={() => onChange(value.filter((x) => x !== t))}>
            <X className="size-3" />
          </button>
        </motion.span>
      ))}
      <input
        value={draft}
        onChange={(e) => (/[,\n]/.test(e.target.value) ? add(e.target.value) : setDraft(e.target.value))}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            add(draft);
          } else if (e.key === "Backspace" && !draft && value.length) onChange(value.slice(0, -1));
        }}
        onBlur={() => draft && add(draft)}
        placeholder={value.length ? "" : placeholder}
        className="h-6 min-w-[80px] flex-1 bg-transparent px-1.5 text-[13px] outline-none placeholder:text-ink-3"
      />
    </div>
  );
}

// ------------------------------------------------------------ animated nums

export function AnimatedNumber({ value, format = (n) => Math.round(n).toLocaleString(), className }: { value: number; format?: (n: number) => string; className?: string }) {
  const mv = useMotionValue(0);
  const text = useTransform(mv, (v) => format(v));
  useEffect(() => {
    const c = animate(mv, value, { duration: 0.9, ease: [0.23, 1, 0.32, 1] });
    return () => c.stop();
  }, [value, mv]);
  return <motion.span className={className}>{text}</motion.span>;
}

// ---------------------------------------------------------- progress ring

export function Ring({ pct, size = 56, stroke = 5, tone = "ink" }: { pct: number; size?: number; stroke?: number; tone?: "ink" | "good" | "bad" }) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const color = tone === "good" ? "var(--color-good-fill)" : tone === "bad" ? "var(--color-bad)" : "var(--color-ink)";
  return (
    <svg width={size} height={size} className="-rotate-90">
      <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="rgb(0 0 0 / 0.07)" strokeWidth={stroke} />
      <motion.circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke={color}
        strokeWidth={stroke}
        strokeLinecap="round"
        strokeDasharray={c}
        animate={{ strokeDashoffset: c * (1 - Math.min(100, Math.max(0, pct)) / 100), stroke: color }}
        transition={{ type: "spring", duration: 0.6, bounce: 0 }}
      />
    </svg>
  );
}

/** Smoothly follows a target percentage so step-wise updates still glide. */
export function useSmooth(target: number) {
  const [v, setV] = useState(target);
  const mv = useMotionValue(target);
  useEffect(() => {
    const c = animate(mv, target, { type: "spring", duration: 0.7, bounce: 0, onUpdate: setV });
    return () => c.stop();
  }, [target, mv]);
  return v;
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="rounded-[5px] bg-black/[0.05] px-1.5 py-0.5 font-sans text-[11px] text-ink-2">{children}</kbd>;
}
