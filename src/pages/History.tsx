import { AnimatePresence, motion } from "motion/react";
import { ArrowRight, Clock, History as HistoryIcon, Search, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { TopBar } from "../components/Shell";
import { AnimatedNumber, Badge, Button, ProviderMark } from "../components/ui";
import { api } from "../lib/api";
import { clock, cx, humanDuration, relDate } from "../lib/format";
import { useApp } from "../lib/state";
import { thisDevice } from "../lib/platform";
import type { HistoryItem } from "../lib/types";

export function HistoryPage() {
  const { providers, setTranscript, go, toast } = useApp();
  const [items, setItems] = useState<HistoryItem[] | null>(null);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<string>("all");
  const [confirm, setConfirm] = useState<string | null>(null);

  useEffect(() => {
    api.history().then(setItems).catch((e) => toast(String(e), "bad"));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const shown = useMemo(
    () =>
      (items ?? []).filter(
        (i) => (filter === "all" || i.provider === filter) && (!q || (i.fileName + " " + i.preview).toLowerCase().includes(q.toLowerCase())),
      ),
    [items, q, filter],
  );
  const totalSecs = (items ?? []).reduce((a, b) => a + b.duration, 0);
  const used = [...new Set((items ?? []).map((i) => i.provider))];

  async function open(id: string) {
    try {
      setTranscript(await api.loadTranscript(id));
      go("transcribe");
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  return (
    <div className="mx-auto max-w-[1180px] pb-10">
      <TopBar title="History" subtitle={`Every transcript is saved on ${thisDevice}. Opening one again uses no credit.`} />

      <div className="grid grid-cols-3 gap-3">
        {[
          { label: "Transcripts", v: items?.length ?? 0, f: (n: number) => Math.round(n).toString() },
          { label: "Audio transcribed", v: totalSecs, f: (n: number) => humanDuration(n) },
          { label: "Providers used", v: used.length, f: (n: number) => Math.round(n).toString() },
        ].map((k, i) => (
          <div key={k.label} className="card rise p-4" style={{ animationDelay: `${i * 50}ms` }}>
            <div className="text-[13px] text-ink-2">{k.label}</div>
            <div className="num mt-3 text-[28px] leading-none">
              <AnimatedNumber value={k.v} format={k.f} />
            </div>
          </div>
        ))}
      </div>

      <div className="card rise mt-3 overflow-hidden" style={{ animationDelay: "150ms" }}>
        <div className="flex items-center gap-3 border-b border-line p-3 pl-5">
          <div className="text-[15px] font-medium">Recent transcripts</div>
          <div className="ml-auto flex items-center gap-1">
            {["all", ...used].map((id) => {
              const p = providers.find((x) => x.id === id);
              return (
                <button key={id} onClick={() => setFilter(id)} className={cx("relative h-7 rounded-[8px] px-2.5 text-[12.5px] transition-colors", filter === id ? "text-ink" : "text-ink-3 hover:text-ink")}>
                  {filter === id && <motion.span layoutId="hist-filter" className="absolute inset-0 rounded-[8px] bg-black/[0.05]" transition={{ type: "spring", duration: 0.3, bounce: 0.1 }} />}
                  <span className="relative">{id === "all" ? "All" : p?.name ?? id}</span>
                </button>
              );
            })}
          </div>
          <div className="flex h-8 w-[240px] items-center gap-2 rounded-[10px] bg-black/[0.035] px-2.5">
            <Search className="size-3.5 text-ink-3" />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search files and text" className="h-full min-w-0 flex-1 bg-transparent text-[12.5px] outline-none placeholder:text-ink-3" />
          </div>
        </div>

        <div className="grid grid-cols-[minmax(0,2.4fr)_minmax(0,1.3fr)_90px_80px_100px_150px_84px] gap-4 px-5 pb-2 pt-3 text-[12px] text-ink-3">
          <span>File</span>
          <span>Provider</span>
          <span>Length</span>
          <span>Speakers</span>
          <span>Confidence</span>
          <span>Created</span>
          <span />
        </div>

        {items === null ? (
          <div className="space-y-2 px-5 pb-5">
            {[0, 1, 2].map((i) => (
              <div key={i} className="h-12 animate-pulse rounded-[10px] bg-black/[0.03]" />
            ))}
          </div>
        ) : shown.length === 0 ? (
          <div className="grid place-items-center px-5 py-16 text-center">
            <span className="grid size-12 place-items-center rounded-[14px] bg-black/[0.04] text-ink-3">
              <HistoryIcon className="size-5" strokeWidth={1.6} />
            </span>
            <div className="mt-4 text-[14px] font-medium">{items.length ? "Nothing matches" : "No transcripts yet"}</div>
            <div className="mt-1 text-[12.5px] text-ink-3">{items.length ? "Try a different search." : "Transcribe a recording and it'll show up here."}</div>
            {!items.length && (
              <Button className="mt-4" variant="primary" onClick={() => go("transcribe")}>
                Transcribe a file
              </Button>
            )}
          </div>
        ) : (
          <div className="pb-2">
            <AnimatePresence initial={false}>
              {shown.map((i, idx) => {
                const p = providers.find((x) => x.id === i.provider);
                const conf = i.confidence != null ? i.confidence * 100 : null;
                return (
                  <motion.div
                    key={i.id}
                    layout
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0, transition: { delay: Math.min(idx, 10) * 0.03, duration: 0.25 } }}
                    exit={{ opacity: 0, height: 0, transition: { duration: 0.2 } }}
                    onClick={() => open(i.id)}
                    className="group mx-2 grid cursor-default grid-cols-[minmax(0,2.4fr)_minmax(0,1.3fr)_90px_80px_100px_150px_84px] items-center gap-4 rounded-[11px] border-t border-line px-3 py-3 first:border-t-0 hover:border-transparent hover:bg-hover [&:hover+div]:border-transparent"
                  >
                    <div className="min-w-0">
                      <div className="truncate text-[13.5px] font-[450]">{i.fileName}</div>
                      <div className="mt-0.5 truncate text-[12px] text-ink-3">{i.preview}</div>
                    </div>
                    <div className="flex min-w-0 items-center gap-2 text-[13px]">
                      {p && <ProviderMark mono={p.monogram} color={p.color} size={22} />}
                      <span className="truncate">
                        {i.providerName} <span className="text-ink-3">· {i.model}</span>
                      </span>
                    </div>
                    <span className="num text-[13px]">{clock(i.duration)}</span>
                    <span className="num text-[13px]">{i.speakers || "—"}</span>
                    <span>{conf != null ? <Badge tone={conf >= 90 ? "good" : conf >= 75 ? "warn" : "bad"}>{conf.toFixed(1)}%</Badge> : "—"}</span>
                    <span className="flex items-center gap-1.5 text-[12.5px] text-ink-2">
                      <Clock className="size-3 text-ink-3" /> {relDate(i.createdAt)}
                    </span>
                    <span className="flex justify-end gap-1" onClick={(e) => e.stopPropagation()}>
                      {confirm === i.id ? (
                        <Button
                          size="sm"
                          variant="danger"
                          onClick={async () => {
                            await api.deleteTranscript(i.id);
                            setItems((xs) => xs?.filter((x) => x.id !== i.id) ?? null);
                            setConfirm(null);
                            toast("Removed from History");
                          }}
                          onMouseLeave={() => setConfirm(null)}
                        >
                          Delete?
                        </Button>
                      ) : (
                        <>
                          <button aria-label="Delete" onClick={() => setConfirm(i.id)} className="grid size-8 place-items-center rounded-[9px] text-ink-3 opacity-0 transition-opacity hover:bg-black/[0.05] hover:text-bad group-hover:opacity-100">
                            <Trash2 className="size-3.5" />
                          </button>
                          <span className="grid size-8 place-items-center text-ink-3 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-ink">
                            <ArrowRight className="size-4" />
                          </span>
                        </>
                      )}
                    </span>
                  </motion.div>
                );
              })}
            </AnimatePresence>
          </div>
        )}
      </div>
    </div>
  );
}
