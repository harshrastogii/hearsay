import * as Popover from "@radix-ui/react-popover";
import { AnimatePresence, motion } from "motion/react";
import { ArrowLeft, ArrowRight, AudioLines, Check, Download, FileAudio, Plus, RotateCcw, Square, TriangleAlert, X } from "lucide-react";
import { memo, useEffect, useRef, useState, type ReactNode } from "react";
import { api, pickFolder, reveal } from "../lib/api";
import { bytes, clock, cx, fmtInt, humanDuration } from "../lib/format";
import { MAX_FILES } from "../lib/limits";
import { useQueue, useTotals, type QueueItem } from "../lib/queue";
import { useApp } from "../lib/state";
import { EXPORTS } from "./Results";
import { Button, Ring, useSmooth } from "./ui";

const EASE = [0.23, 1, 0.32, 1] as const;
const files = (n: number) => `${fmtInt(n)} file${n === 1 ? "" : "s"}`;

/** Several files, transcribed one after another. */
export function FileList({ over, note, cost, disabled, onAdd, onStart }: { over: boolean; note: ReactNode; cost: (lengths: (number | null)[]) => ReactNode; disabled: boolean; onAdd: () => void; onStart: () => void }) {
  const { setTranscript, toast } = useApp();
  const { items, run, stopping, room, remove, retry, clear, stop } = useQueue();
  const totals = useTotals();
  const box = useRef<HTMLDivElement>(null);
  const running = !!run?.active;
  const now = totals.running?.path;

  // Follow the file being worked on, by scrolling the list and not the page.
  useEffect(() => {
    const row = now && [...(box.current?.children ?? [])].find((r) => (r as HTMLElement).dataset.path === now);
    if (!box.current || !row) return;
    const [l, r] = [box.current.getBoundingClientRect(), row.getBoundingClientRect()];
    if (r.top < l.top || r.bottom > l.bottom) box.current.scrollBy({ top: r.top - l.top - l.height / 3, behavior: "smooth" });
  }, [now]);

  const act = useRef({ open: async (_: string) => {}, remove, retry });
  act.current = {
    remove,
    retry,
    async open(id) {
      try {
        setTranscript(await api.loadTranscript(id));
      } catch (e) {
        toast(String(e), "bad");
      }
    },
  };

  return (
    <motion.div initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.22, ease: EASE }} className={cx("card overflow-hidden transition-shadow duration-200", over && "shadow-[0_0_0_2px_#161616]")}>
      <div className="flex items-center gap-2 px-5 pb-3 pt-4">
        <div className="mr-auto">
          <div className="text-[15px] font-medium">{files(items.length)}</div>
          <div className="num mt-0.5 text-[12px] text-ink-3">{totals.measured ? (totals.seconds ? `${humanDuration(totals.seconds)} in total` : bytes(items.reduce((n, i) => n + i.size, 0))) : "reading lengths…"}</div>
        </div>
        {!running && (
          <Button variant="ghost" size="sm" onClick={clear}>
            Clear
          </Button>
        )}
        <Button size="sm" onClick={onAdd} disabled={!room} title={room ? undefined : `Up to ${MAX_FILES} files at a time`} icon={<Plus className="size-3.5" />}>
          Add files
        </Button>
        {totals.done > 0 && !running && <SaveAll />}
      </div>

      <div ref={box} className="scroll-soft max-h-[46vh] overflow-y-auto border-t border-line px-2 py-1.5">
        {items.map((i) => (
          <Row key={i.path} item={i} act={act} />
        ))}
      </div>

      <div className="border-t border-line px-5 py-4">
        <AnimatePresence mode="wait" initial={false}>
          {running ? (
            <motion.div key="run" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
              <div className="flex items-center justify-between gap-4">
                <div>
                  <div className="text-[14px] font-medium">
                    <span className="num">{totals.done + totals.failed}</span> of <span className="num">{items.length}</span> finished
                  </div>
                  <div className="mt-0.5 text-[12px] text-ink-3">With {run.providerName}. You can use other pages while it works.</div>
                </div>
                <Button size="sm" onClick={stop} disabled={stopping} icon={<Square className="size-3" fill="currentColor" />}>
                  {stopping ? "Stopping…" : "Stop"}
                </Button>
              </div>
              <Bar pct={totals.pct} className="mt-3.5 h-2" />
            </motion.div>
          ) : (
            <motion.div key="go" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
              {run?.halted && (
                <div className="mb-4 flex items-start gap-3 rounded-[12px] bg-bad-bg p-3.5 text-[13px] text-bad">
                  <TriangleAlert className="mt-0.5 size-4 shrink-0" />
                  <div>
                    <div className="font-medium">Stopped, so the other files don't fail the same way</div>
                    <div className="mt-0.5 text-[12.5px] opacity-90">{run.halted}</div>
                  </div>
                </div>
              )}
              <div className="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-3">
                <div className="flex min-w-[230px] flex-1 flex-col gap-1 text-[12.5px] text-ink-2">
                  {totals.waiting ? (
                    <>
                      {totals.measured && cost(items.flatMap((i) => (i.state === "waiting" ? [i.duration ?? null] : [])))}
                      {note}
                    </>
                  ) : (
                    <span>
                      {[totals.done && `${files(totals.done)} transcribed`, totals.failed && `${totals.failed} failed`].filter(Boolean).join(", ")}.{totals.done > 0 && " Finished transcripts are in History too."}
                    </span>
                  )}
                </div>
                {totals.waiting > 0 && (
                  <Button size="lg" variant="primary" disabled={disabled} onClick={onStart} icon={<AudioLines className="size-4" />}>
                    Transcribe {files(totals.waiting)}
                  </Button>
                )}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.div>
  );
}

function Bar({ pct, className }: { pct: number; className?: string }) {
  const v = useSmooth(pct);
  return (
    <div className={cx("relative overflow-hidden rounded-full bg-black/[0.05]", className)}>
      <div className="absolute inset-0 rounded-full bg-ink will-change-transform" style={{ transform: `translateX(${v - 100}%)` }}>
        <div className="sheen absolute inset-0 rounded-full" />
      </div>
    </div>
  );
}

type Act = React.RefObject<{ open: (id: string) => Promise<void>; remove: (p: string) => void; retry: (p: string) => void }>;

/** Only the row that changed is drawn again, so long lists stay quick. */
const Row = memo(function Row({ item: i, act }: { item: QueueItem; act: Act }) {
  const open = i.result ? () => void act.current.open(i.result!.id) : undefined;
  return (
    <div data-path={i.path} onClick={open} className={cx("group flex min-h-[54px] items-center gap-3.5 rounded-[11px] px-3 py-2 transition-colors duration-150", i.state === "running" ? "bg-black/[0.025]" : open && "hover:bg-hover")}>
      <Mark item={i} />
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13.5px] font-[450]">{i.name}</div>
        <div className={cx("mt-0.5 truncate text-[12px]", i.state === "failed" ? "text-bad" : "text-ink-3", i.state === "waiting" && "num")} title={i.error ?? undefined}>
          {i.state === "running" && i.prog ? (
            <>
              {i.prog.label}
              {i.prog.stage === "upload" && i.prog.detail ? ` · ${i.prog.detail}` : "…"}
            </>
          ) : i.state === "failed" ? (
            i.error
          ) : i.result ? (
            [i.duration ? clock(i.duration) : null, `${fmtInt(i.result.words)} words`, i.result.speakers ? `${i.result.speakers} speaker${i.result.speakers === 1 ? "" : "s"}` : null, i.result.cached ? "from History, no credit used" : null].filter(Boolean).join(" · ")
          ) : (
            [bytes(i.size), i.duration === undefined ? "reading length…" : i.duration === null ? null : clock(i.duration)].filter(Boolean).join(" · ")
          )}
        </div>
      </div>
      {i.state === "running" && <span className="num text-[13px] text-ink-2">{Math.floor(i.prog?.pct ?? 0)}%</span>}
      {i.state === "failed" && (
        <Button size="sm" variant="ghost" onClick={() => act.current.retry(i.path)} icon={<RotateCcw className="size-3.5" />}>
          Try again
        </Button>
      )}
      {(i.state === "waiting" || i.state === "failed") && (
        <button aria-label={`Remove ${i.name}`} title="Remove from the list" onClick={() => act.current.remove(i.path)} className="press grid size-8 shrink-0 place-items-center rounded-[9px] text-ink-3 opacity-0 transition-opacity hover:bg-black/[0.05] hover:text-ink focus-visible:opacity-100 group-hover:opacity-100">
          <X className="size-4" />
        </button>
      )}
      {open && (
        <button
          aria-label={`Open ${i.name}`}
          onClick={(e) => {
            e.stopPropagation();
            open();
          }}
          className="grid size-8 shrink-0 place-items-center rounded-[9px] text-ink-3 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-ink"
        >
          <ArrowRight className="size-4" />
        </button>
      )}
    </div>
  );
});

function Mark({ item: i }: { item: QueueItem }) {
  return (
    <span className="grid size-9 shrink-0 place-items-center">
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span key={i.state} initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, transition: { duration: 0.1 } }} transition={{ duration: 0.2, ease: EASE }} className={cx("grid size-9 place-items-center rounded-[11px]", i.state === "waiting" && "bg-black/[0.04] text-ink-3", i.state === "done" && "bg-good-bg text-good", i.state === "failed" && "bg-bad-bg text-bad")}>
          {i.state === "running" ? <Ring pct={i.prog?.pct ?? 0} size={30} stroke={3.5} /> : i.state === "done" ? <Check className="size-4" strokeWidth={2.2} /> : i.state === "failed" ? <X className="size-4" strokeWidth={2.2} /> : <FileAudio className="size-4" strokeWidth={1.7} />}
        </motion.span>
      </AnimatePresence>
    </span>
  );
}

/** Every finished transcript into one folder, in one format. */
function SaveAll() {
  const { items } = useQueue();
  const { toast } = useApp();
  const [busy, setBusy] = useState(false);
  const ids = items.flatMap((i) => (i.result ? [i.result.id] : []));

  async function save(e: (typeof EXPORTS)[number]) {
    const folder = await pickFolder();
    if (!folder) return;
    setBusy(true);
    try {
      const n = await api.saveExports(ids, e.f, e.suffix && `-${e.suffix}`, folder);
      toast(n === ids.length ? `Saved ${files(n)}` : `Saved ${n} of ${ids.length}. The others aren't in History any more`, n === ids.length ? "good" : "bad");
      if (n) void reveal(folder).catch(() => {});
    } catch (err) {
      toast(String(err), "bad");
    }
    setBusy(false);
  }

  return (
    <Popover.Root>
      <Popover.Trigger asChild>
        <Button size="sm" variant="primary" disabled={busy} icon={<Download className="size-3.5" />}>
          {busy ? "Saving…" : ids.length === 1 ? "Save" : `Save all ${ids.length}`}
        </Button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="end" sideOffset={6} className="pop z-50 w-[240px] rounded-[14px] bg-white p-1.5 shadow-[var(--shadow-pop)]">
          <div className="px-2.5 pb-1.5 pt-1.5 text-[11.5px] font-medium text-ink-3">Save into a folder as</div>
          {EXPORTS.map((e) => (
            <Popover.Close asChild key={e.f}>
              <button onClick={() => void save(e)} className="flex w-full items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-left text-[13px] hover:bg-hover">
                <e.icon className="size-3.5 text-ink-2" strokeWidth={1.8} /> {e.label}
              </button>
            </Popover.Close>
          ))}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** Shown above a transcript that was opened from the list, or while the list is still going. */
export function BackToList({ name, onBack }: { name: string; onBack: () => void }) {
  const { items, run } = useQueue();
  const totals = useTotals();
  return (
    <motion.div initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.22, ease: EASE }} className="card flex items-center gap-4 p-4 pl-5">
      <div className="min-w-0 flex-1">
        <div className="truncate text-[15px] font-medium">{name}</div>
        <div className="mt-1 text-[12px] text-ink-3">{run?.active ? `Still transcribing: ${totals.done + totals.failed} of ${items.length} finished` : `One of your ${files(items.length)}`}</div>
      </div>
      {run?.active && <Bar pct={totals.pct} className="h-1.5 w-40" />}
      <Button size="sm" variant="primary" onClick={onBack} icon={<ArrowLeft className="size-3.5" />}>
        Back to your files
      </Button>
    </motion.div>
  );
}
