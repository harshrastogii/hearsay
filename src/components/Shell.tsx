import { AnimatePresence, motion } from "motion/react";
import { AudioLines, CheckCircle2, ChevronDown, History, KeyRound, Mic, PanelLeft, ShieldCheck, XCircle } from "lucide-react";
import * as Popover from "@radix-ui/react-popover";
import type { ReactNode } from "react";
import { clock, cx } from "../lib/format";
import { useQueue, useTotals } from "../lib/queue";
import { useRecorder } from "../lib/recorder";
import { providerStatus, useApp, type Page } from "../lib/state";
import { keyStore, os, thisDevice } from "../lib/platform";
import { ProviderMark } from "./ui";
import { Updates } from "./Updates";

const NAV: { id: Page; label: string; icon: typeof AudioLines }[] = [
  { id: "transcribe", label: "Transcribe", icon: AudioLines },
  { id: "record", label: "Record", icon: Mic },
  { id: "history", label: "History", icon: History },
  { id: "providers", label: "Providers & keys", icon: KeyRound },
];

export function Logo({ collapsed }: { collapsed?: boolean }) {
  return (
    <div className="flex items-center gap-2.5">
      {/* the app icon's moth: one wing, and lines of text for the other */}
      <span className="grid size-[28px] place-items-center rounded-[8px] bg-linear-to-b from-[#3D3778] to-[#211D47] text-[#F8E6BE] shadow-[inset_0_1px_0_rgb(255_255_255/0.15)]">
        <svg viewBox="180 180 664 664" className="size-[22px]" aria-hidden>
          <path fill="currentColor" d="M498 390C498 374 482 368 470 380C372 470 276 584 226 712C214 744 238 770 270 764C356 750 438 718 484 670C494 660 498 650 498 636Z" />
          <g fill="none" stroke="currentColor" strokeLinecap="round">
            <path strokeWidth="46" d="M552 446H590M552 540H664M552 634H722M552 728H758" />
            <path strokeWidth="34" d="M530 330C542 268 594 232 662 240M494 330C482 268 430 232 362 240" />
          </g>
        </svg>
      </span>
      {!collapsed && <span className="text-[15px] font-semibold tracking-[-0.01em]">Saymoth</span>}
    </div>
  );
}

export function Sidebar() {
  const { page, go, sidebarCollapsed: collapsed, setSidebarCollapsed, available, keys, checks } = useApp();
  const rec = useRecorder();
  const { items, run } = useQueue();
  const totals = useTotals();
  const recording = rec.phase === "recording" || rec.phase === "paused";
  const ready = available.filter((p) => providerStatus(keys, checks, p.id).tone === "good").length;
  return (
    <motion.aside
      animate={{ width: collapsed ? 68 : 236 }}
      transition={{ duration: 0.28, ease: [0.32, 0.72, 0, 1] }}
      className="card relative flex shrink-0 flex-col overflow-hidden rounded-[18px]"
    >
      {/* room for the macOS traffic lights; other systems have a normal title bar */}
      <div data-tauri-drag-region className={os === "mac" ? "h-11 shrink-0" : "h-4 shrink-0"} />
      <div className={cx("flex items-center px-4 pb-6", collapsed ? "justify-center" : "justify-between")}>
        {!collapsed && <Logo />}
        <button
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          onClick={() => setSidebarCollapsed(!collapsed)}
          className="press grid size-7 place-items-center rounded-[8px] text-ink-3 shadow-[0_0_0_1px_var(--color-line-strong)] hover:bg-hover hover:text-ink"
        >
          <PanelLeft className="size-3.5" />
        </button>
      </div>

      <nav className="flex flex-col gap-0.5 px-2.5">
        {NAV.map((n) => {
          const active = page === n.id;
          return (
            <button
              key={n.id}
              onClick={() => go(n.id)}
              title={collapsed ? n.label : undefined}
              className={cx(
                "relative flex h-9 items-center gap-3 rounded-[10px] text-[13.5px] transition-colors duration-150",
                collapsed ? "justify-center" : "px-3",
                active ? "text-ink" : "text-ink-2 hover:text-ink",
              )}
            >
              {active && (
                <motion.span
                  layoutId="nav-pill"
                  className="absolute inset-0 rounded-[10px] bg-black/[0.05]"
                  transition={{ type: "spring", duration: 0.35, bounce: 0.12 }}
                />
              )}
              <n.icon className="relative size-[17px] shrink-0" strokeWidth={1.6} />
              {!collapsed && <span className="relative font-[450]">{n.label}</span>}
              {n.id === "transcribe" && run?.active && (
                <span className={cx("num flex items-center gap-1.5 text-[11.5px] text-ink-2", collapsed ? "absolute right-1.5 top-1.5" : "relative ml-auto")} title={`Transcribing: ${totals.done + totals.failed} of ${items.length} finished`}>
                  <span className="rec-dot size-1.5 rounded-full bg-good-fill" />
                  {!collapsed && `${totals.done + totals.failed}/${items.length}`}
                </span>
              )}
              {n.id === "record" && recording && (
                <span className={cx("num flex items-center gap-1.5 text-[11.5px] text-ink-2", collapsed ? "absolute right-1.5 top-1.5" : "relative ml-auto")} title={rec.phase === "paused" ? "Paused" : "Recording"}>
                  <span className={cx("size-1.5 rounded-full", rec.phase === "paused" ? "bg-ink-4" : "rec-dot bg-[#e5484d]")} />
                  {!collapsed && clock(rec.seconds)}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="mt-auto px-2.5 pb-3">
        {!collapsed && (
          <div className="mb-2 rounded-[12px] bg-black/[0.03] p-3 text-[12px] leading-[1.45] text-ink-2">
            <div className="mb-1 flex items-center gap-1.5 font-medium text-ink">
              <ShieldCheck className="size-3.5" strokeWidth={1.8} /> Private by default
            </div>
            Files stay on {thisDevice}. Keys live in your {keyStore}. Audio is only sent when you press Transcribe.
          </div>
        )}
        <button
          onClick={() => go("providers")}
          className={cx("flex h-9 w-full items-center gap-2.5 rounded-[10px] text-[12.5px] text-ink-2 hover:bg-black/[0.04]", collapsed ? "justify-center" : "px-3")}
          title={`${ready} of ${available.length} providers working`}
        >
          <span className="relative flex size-2">
            <span className={cx("absolute inset-0 rounded-full", ready ? "bg-good-fill" : "bg-ink-4")} />
            {ready > 0 && <span className="absolute inset-0 animate-ping rounded-full bg-good-fill opacity-40 [animation-duration:2.4s]" />}
          </span>
          {!collapsed && (
            <span>
              {ready} of {available.length} providers working
            </span>
          )}
        </button>
        <Updates collapsed={collapsed} onExpand={() => setSidebarCollapsed(false)} />
      </div>
    </motion.aside>
  );
}

export function TopBar({ title, subtitle, right }: { title: string; subtitle?: ReactNode; right?: ReactNode }) {
  return (
    <header data-tauri-drag-region className="flex shrink-0 items-end justify-between gap-6 px-1 pb-6 pt-7">
      <div data-tauri-drag-region>
        <h1 className="text-[30px] font-[520] leading-none tracking-[-0.025em]">{title}</h1>
        {subtitle && <p className="mt-2.5 text-[13.5px] text-ink-2">{subtitle}</p>}
      </div>
      <div className="flex items-center gap-2">{right}</div>
    </header>
  );
}

/** The pill in the top-right, like the reference's brand switcher. */
export function ProviderPicker() {
  const { available, provider, setProviderId, keys, checks, go } = useApp();
  if (!provider) return null;
  const st = providerStatus(keys, checks, provider.id);
  return (
    <Popover.Root>
      <Popover.Trigger className="press flex h-10 items-center gap-2.5 rounded-full bg-white pl-1.5 pr-3.5 text-[13px] font-medium shadow-[var(--shadow-card),0_0_0_1px_var(--color-line)] hover:bg-hover data-[state=open]:bg-hover">
        <ProviderMark mono={provider.monogram} color={provider.color} size={28} />
        {provider.name}
        <StatusDot tone={st.tone} />
        <ChevronDown className="size-3.5 text-ink-3" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="end" sideOffset={8} className="pop z-50 w-[300px] rounded-[16px] bg-white p-1.5 shadow-[var(--shadow-pop)]">
          <div className="px-2.5 pb-1.5 pt-2 text-[11.5px] font-medium text-ink-3">Transcribe with</div>
          {available.map((p) => {
            const s = providerStatus(keys, checks, p.id);
            return (
              <Popover.Close asChild key={p.id}>
                <button
                  onClick={() => setProviderId(p.id)}
                  className={cx("flex w-full items-center gap-3 rounded-[11px] p-2 text-left hover:bg-hover", p.id === provider.id && "bg-black/[0.035]")}
                >
                  <ProviderMark mono={p.monogram} color={p.color} size={30} />
                  <span className="min-w-0 flex-1">
                    <span className="block text-[13px] font-medium">{p.name}</span>
                    <span className="block truncate text-[11.5px] text-ink-3">{p.tagline}</span>
                  </span>
                  <StatusIcon tone={s.tone} />
                </button>
              </Popover.Close>
            );
          })}
          <div className="mx-2 my-1.5 h-px bg-line" />
          <Popover.Close asChild>
            <button onClick={() => go("providers")} className="flex w-full items-center gap-2 rounded-[10px] px-2.5 py-2 text-[12.5px] text-ink-2 hover:bg-hover hover:text-ink">
              <KeyRound className="size-3.5" /> Manage keys and check connections
            </button>
          </Popover.Close>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

export function StatusDot({ tone }: { tone: "good" | "bad" | "warn" | "neutral" }) {
  return (
    <span
      className={cx(
        "size-1.5 rounded-full",
        tone === "good" && "bg-good-fill",
        tone === "bad" && "bg-bad",
        tone === "warn" && "bg-[#E8B04B]",
        tone === "neutral" && "bg-ink-4",
      )}
    />
  );
}

function StatusIcon({ tone }: { tone: "good" | "bad" | "warn" | "neutral" }) {
  if (tone === "good") return <CheckCircle2 className="size-4 text-good" strokeWidth={1.8} />;
  if (tone === "bad") return <XCircle className="size-4 text-bad" strokeWidth={1.8} />;
  if (tone === "warn") return <span className="text-[11px] text-warn">No key</span>;
  return <span className="text-[11px] text-ink-3">Not checked</span>;
}

export function Toasts() {
  const { toasts } = useApp();
  return (
    <div className="pointer-events-none fixed bottom-6 left-1/2 z-50 flex -translate-x-1/2 flex-col items-center gap-2">
      <AnimatePresence initial={false}>
        {toasts.map((t) => (
          <motion.div
            key={t.id}
            layout
            initial={{ opacity: 0, y: 16, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.98, transition: { duration: 0.15 } }}
            transition={{ duration: 0.3, ease: [0.23, 1, 0.32, 1] }}
            className="flex items-center gap-2 rounded-full bg-ink py-2.5 pl-3.5 pr-4 text-[13px] text-white shadow-[0_10px_30px_-8px_rgb(0_0_0/0.4)]"
          >
            {t.tone === "good" && <CheckCircle2 className="size-4 text-good-fill" />}
            {t.tone === "bad" && <XCircle className="size-4 text-[#ff8a85]" />}
            {t.text}
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
}
