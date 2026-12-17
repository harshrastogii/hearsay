import { AnimatePresence, motion } from "motion/react";
import { Captions, Copy, Download, FileJson, FileText, Pause, Play, Search, Users, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, audioSrc, pickSavePath } from "../lib/api";
import { clock, cx, fmtInt, humanDuration, speakerColor } from "../lib/format";
import { useApp } from "../lib/state";
import type { ExportFormat, Segment, Transcript, Word } from "../lib/types";
import { AnimatedNumber, Badge, Button } from "./ui";

// ---------------------------------------------------------------- helpers

function useWidth<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [w, setW] = useState(0);
  useLayoutEffect(() => {
    if (!ref.current) return;
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, []);
  return [ref, w] as const;
}

/** Catmull-Rom → cubic Bézier for a smooth line through points. */
function smoothPath(pts: [number, number][]) {
  if (pts.length < 2) return "";
  let d = `M${pts[0][0]},${pts[0][1]}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const [x0, y0] = pts[i - 1] ?? pts[i];
    const [x1, y1] = pts[i];
    const [x2, y2] = pts[i + 1];
    const [x3, y3] = pts[i + 2] ?? pts[i + 1];
    const c1x = x1 + (x2 - x0) / 6, c1y = y1 + (y2 - y0) / 6;
    const c2x = x2 - (x3 - x1) / 6, c2y = y2 - (y3 - y1) / 6;
    d += ` C${c1x},${c1y} ${c2x},${c2y} ${x2},${y2}`;
  }
  return d;
}

const spLabel = (sp: string | null) => (sp == null ? "Unlabelled" : `Speaker ${sp}`);

interface SpeakerStat {
  sp: string;
  secs: number;
  words: number;
  share: number;
}

function speakerStats(t: Transcript): SpeakerStat[] {
  const m = new Map<string, { secs: number; words: number }>();
  for (const s of t.segments) {
    if (s.speaker == null) continue;
    const e = m.get(s.speaker) ?? { secs: 0, words: 0 };
    e.secs += Math.max(0, s.end - s.start);
    e.words += s.text.split(/\s+/).filter(Boolean).length;
    m.set(s.speaker, e);
  }
  const total = [...m.values()].reduce((a, b) => a + b.secs, 0) || 1;
  return t.speakers.filter((sp) => m.has(sp)).map((sp) => ({ sp, ...m.get(sp)!, share: m.get(sp)!.secs / total }));
}

// ------------------------------------------------------------------ cards

function Kpi({ label, children, badge, sub, i }: { label: string; children: ReactNode; badge?: ReactNode; sub?: ReactNode; i: number }) {
  return (
    <div className="card rise flex flex-col p-4" style={{ animationDelay: `${i * 50}ms` }}>
      <div className="flex items-center justify-between gap-2">
        <span className="text-[13px] text-ink-2">{label}</span>
        {badge}
      </div>
      <div className="num mt-3 text-[28px] leading-none tracking-[-0.03em]">{children}</div>
      <div className="mt-2.5 text-[12px] text-ink-3">{sub}</div>
    </div>
  );
}

function Kpis({ t }: { t: Transcript }) {
  const words = t.words.length || t.plain.split(/\s+/).filter(Boolean).length;
  const wpm = t.duration ? words / (t.duration / 60) : 0;
  const conf = t.confidence != null ? t.confidence * 100 : null;
  const speed = t.elapsed && t.duration ? t.duration / t.elapsed : 0;
  return (
    <div className="grid grid-cols-5 gap-3">
      <Kpi i={0} label="Audio length" sub={t.language ? `Language · ${t.language}` : "Language not reported"}>
        {clock(t.duration)}
      </Kpi>
      <Kpi i={1} label="Speakers" sub={t.speakers.length ? "Detected in the recording" : "Speaker labels off"}>
        <AnimatedNumber value={t.speakers.length} />
      </Kpi>
      <Kpi i={2} label="Words" sub={`${Math.round(wpm)} words per minute`}>
        <AnimatedNumber value={words} format={(n) => fmtInt(Math.round(n))} />
      </Kpi>
      <Kpi
        i={3}
        label="Confidence"
        badge={conf != null && <Badge tone={conf >= 90 ? "good" : conf >= 75 ? "warn" : "bad"}>{conf >= 90 ? "High" : conf >= 75 ? "Fair" : "Low"}</Badge>}
        sub="Average across all words"
      >
        {conf != null ? <AnimatedNumber value={conf} format={(n) => `${n.toFixed(1)}%`} /> : "—"}
      </Kpi>
      <Kpi
        i={4}
        label={t.cached ? "Source" : "Processing"}
        badge={t.cached ? <Badge tone="good">No credit used</Badge> : speed > 1 ? <Badge tone="good">{speed.toFixed(0)}× real time</Badge> : undefined}
        sub={`${t.providerName} · ${t.model}`}
      >
        {t.cached ? "History" : humanDuration(t.elapsed)}
      </Kpi>
    </div>
  );
}

function ActivityChart({ t, time, seek }: { t: Transcript; time: number; seek: (s: number) => void }) {
  const [ref, w] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const H = 150;
  const dur = Math.max(1, t.duration);
  const bins = useMemo(() => {
    const n = Math.min(80, Math.max(24, Math.round(dur / 15)));
    const arr = new Array(n).fill(0);
    const src: { start: number }[] = t.words.length ? t.words : t.segments;
    for (const w of src) arr[Math.min(n - 1, Math.floor((w.start / dur) * n))]++;
    const max = Math.max(1, ...arr);
    return arr.map((v) => v / max);
  }, [t, dur]);
  const pts: [number, number][] = bins.map((v, i) => [(i / (bins.length - 1)) * w, 10 + (1 - v) * (H - 24)]);
  const line = smoothPath(pts);
  const area = line ? `${line} L${w},${H} L0,${H} Z` : "";
  const order = t.speakers;
  const lanes = order.length ? order : [null];
  const hoverSeg = hover != null ? t.segments.find((s) => hover >= s.start && hover <= s.end + 0.5) : undefined;
  const x = (s: number) => (s / dur) * w;
  const ticks = 6;

  return (
    <div className="card rise flex flex-col p-5" style={{ animationDelay: "120ms" }}>
      <div className="flex items-start justify-between">
        <div>
          <div className="text-[15px] font-medium">Speech activity</div>
          <div className="mt-1 text-[12.5px] text-ink-3">How much is said across the recording, and by whom. Click to jump there.</div>
        </div>
        <div className="flex items-end gap-6 text-right">
          <div>
            <div className="flex items-center justify-end gap-1.5 text-[12px] text-ink-3">
              <span className="size-1.5 rounded-full bg-good-fill" /> Segments
            </div>
            <div className="num mt-1 text-[26px] leading-none">{fmtInt(t.segments.length)}</div>
          </div>
          <div>
            <div className="text-[12px] text-ink-3">Longest turn</div>
            <div className="num mt-1 text-[26px] leading-none">{clock(Math.max(0, ...t.segments.map((s) => s.end - s.start)))}</div>
          </div>
        </div>
      </div>

      <div
        ref={ref}
        className="relative mt-5 select-none"
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setHover(Math.max(0, Math.min(dur, ((e.clientX - r.left) / r.width) * dur)));
        }}
        onMouseLeave={() => setHover(null)}
        onClick={() => hover != null && seek(hover)}
      >
        {w > 0 && (
          <svg width={w} height={H + 8 + lanes.length * 18} className="block overflow-visible">
            <defs>
              <linearGradient id="actfill" x1="0" x2="0" y1="0" y2="1">
                <stop offset="0" stopColor="#8bd9a6" stopOpacity="0.32" />
                <stop offset="1" stopColor="#8bd9a6" stopOpacity="0" />
              </linearGradient>
            </defs>
            {[0.25, 0.5, 0.75].map((g) => (
              <line key={g} x1={0} x2={w} y1={10 + g * (H - 24)} y2={10 + g * (H - 24)} stroke="rgb(0 0 0 / 0.05)" strokeDasharray="2 4" />
            ))}
            <motion.path d={area} fill="url(#actfill)" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.6, delay: 0.3 }} />
            <motion.path
              d={line}
              fill="none"
              stroke="#7fd39c"
              strokeWidth={2}
              strokeLinecap="round"
              initial={{ pathLength: 0 }}
              animate={{ pathLength: 1 }}
              transition={{ duration: 1.1, ease: [0.77, 0, 0.175, 1], delay: 0.15 }}
            />
            {lanes.map((sp, li) => (
              <g key={sp ?? "none"} transform={`translate(0 ${H + 8 + li * 18})`}>
                <rect x={0} y={0} width={w} height={10} rx={5} fill="rgb(0 0 0 / 0.035)" />
                {t.segments
                  .filter((s) => s.speaker === sp)
                  .map((s, i) => (
                    <motion.rect
                      key={i}
                      x={x(s.start)}
                      y={0}
                      height={10}
                      rx={3}
                      fill={speakerColor(sp, order)}
                      initial={{ width: 0, opacity: 0 }}
                      animate={{ width: Math.max(2, x(s.end) - x(s.start)), opacity: 1 }}
                      transition={{ duration: 0.5, delay: 0.25 + (s.start / dur) * 0.6, ease: [0.23, 1, 0.32, 1] }}
                    />
                  ))}
              </g>
            ))}
            {/* playhead */}
            {time > 0 && <line x1={x(time)} x2={x(time)} y1={0} y2={H + lanes.length * 18 + 6} stroke="#161616" strokeWidth={1.5} />}
            {hover != null && (
              <>
                <line x1={x(hover)} x2={x(hover)} y1={0} y2={H + lanes.length * 18 + 6} stroke="rgb(0 0 0 / 0.18)" strokeDasharray="3 3" />
                <circle
                  cx={x(hover)}
                  cy={pts.length ? pts[Math.min(pts.length - 1, Math.round((hover / dur) * (pts.length - 1)))][1] : 0}
                  r={4.5}
                  fill="#7fd39c"
                  stroke="white"
                  strokeWidth={2}
                />
              </>
            )}
          </svg>
        )}
        <AnimatePresence>
          {hover != null && (
            <motion.div
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12 }}
              className="pointer-events-none absolute top-0 z-10 w-[240px] rounded-[11px] bg-white p-2.5 text-[12px] shadow-[var(--shadow-pop)]"
              style={{ left: Math.min(Math.max(0, x(hover) + 12), w - 250) }}
            >
              <div className="num text-ink-3">{clock(hover)}</div>
              {hoverSeg ? (
                <>
                  <div className="mt-1 flex items-center gap-1.5 font-medium">
                    <span className="size-2 rounded-full" style={{ background: speakerColor(hoverSeg.speaker, order) }} />
                    {spLabel(hoverSeg.speaker)}
                  </div>
                  <div className="mt-0.5 line-clamp-2 text-ink-2">{hoverSeg.text}</div>
                </>
              ) : (
                <div className="mt-1 text-ink-3">Silence</div>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      <div className="mt-2 flex justify-between text-[11.5px] text-ink-3">
        {Array.from({ length: ticks }, (_, i) => (
          <span key={i} className="num">
            {clock((dur * i) / (ticks - 1))}
          </span>
        ))}
      </div>
    </div>
  );
}

function TalkTime({ t }: { t: Transcript }) {
  const stats = speakerStats(t);
  const top = [...stats].sort((a, b) => b.share - a.share)[0];
  return (
    <div className="card rise flex flex-col p-5" style={{ animationDelay: "170ms" }}>
      <div className="flex items-start justify-between">
        <div>
          <div className="text-[15px] font-medium">Talk time</div>
          <div className="mt-1 text-[12.5px] text-ink-3">Share of speaking time per speaker</div>
        </div>
        {top && (
          <div className="text-right">
            <div className="text-[12px] text-ink-3">{spLabel(top.sp)}</div>
            <div className="num mt-1 text-[26px] leading-none">
              <AnimatedNumber value={top.share * 100} format={(n) => `${Math.round(n)}%`} />
            </div>
          </div>
        )}
      </div>
      {stats.length === 0 ? (
        <div className="grid flex-1 place-items-center py-8 text-center text-[13px] text-ink-3">
          <div>
            <Users className="mx-auto mb-2 size-5" strokeWidth={1.5} />
            Turn on speaker labels to see who spoke when.
          </div>
        </div>
      ) : (
        <>
          {/* vertical bars, echoing the reference's funnel */}
          <div className="mt-6 flex h-[104px] items-end gap-[5px]">
            {stats.map((s, i) =>
              Array.from({ length: 6 }, (_, j) => {
                const rel = s.share / (top?.share || 1);
                const h = j === 0 ? Math.max(8, rel * 100) : Math.max(6, rel * 100 * (1 - (j / 6) * 0.8) * 0.6);
                return (
                  <motion.span
                    key={`${s.sp}-${j}`}
                    initial={{ scaleY: 0 }}
                    animate={{ scaleY: 1 }}
                    transition={{ duration: 0.6, delay: 0.2 + i * 0.08 + j * 0.025, ease: [0.23, 1, 0.32, 1] }}
                    style={{ height: `${h}%`, background: j === 0 ? speakerColor(s.sp, t.speakers) : "rgb(0 0 0 / 0.06)", transformOrigin: "bottom" }}
                    className="flex-1 rounded-[3px]"
                  />
                );
              }),
            )}
          </div>
          <div className="mt-3 grid gap-y-2.5" style={{ gridTemplateColumns: `repeat(${Math.min(stats.length, 4)}, minmax(0, 1fr))` }}>
            {stats.map((s) => (
              <div key={s.sp} className="text-[12px]">
                <div className="flex items-center gap-1.5 text-ink-2">
                  <span className="size-2 rounded-full" style={{ background: speakerColor(s.sp, t.speakers) }} />
                  {spLabel(s.sp)}
                </div>
                <div className="num mt-0.5 text-[13px] text-ink">
                  {clock(s.secs)} <span className="text-ink-3">· {Math.round(s.share * 100)}%</span>
                </div>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

function Gauge({ t }: { t: Transcript }) {
  const conf = t.confidence ?? 0;
  const low = t.words.filter((w) => (w.confidence ?? 1) < 0.6).length;
  const r = 70;
  const arc = `M ${90 - r} 90 A ${r} ${r} 0 0 1 ${90 + r} 90`;
  return (
    <div className="card rise flex flex-col p-5" style={{ animationDelay: "220ms" }}>
      <div className="text-[15px] font-medium">Accuracy</div>
      <div className="relative mx-auto mt-3 w-[180px]">
        <svg viewBox="0 0 180 100" className="w-full overflow-visible">
          <path d={arc} fill="none" stroke="rgb(0 0 0 / 0.06)" strokeWidth={12} strokeLinecap="round" />
          <motion.path
            d={arc}
            fill="none"
            stroke="#8bd9a6"
            strokeWidth={12}
            strokeLinecap="round"
            initial={{ pathLength: 0 }}
            animate={{ pathLength: conf }}
            transition={{ duration: 1.2, ease: [0.23, 1, 0.32, 1], delay: 0.3 }}
          />
        </svg>
        <div className="absolute inset-x-0 bottom-1 text-center">
          <div className="num text-[28px] leading-none">{t.confidence != null ? <AnimatedNumber value={conf * 100} format={(n) => `${Math.round(n)}%`} /> : "—"}</div>
          <div className="mt-1 text-[11.5px] text-ink-3">confidence</div>
        </div>
      </div>
      <div className="mt-auto flex justify-between border-t border-line pt-3 text-[12px]">
        <span className="text-ink-3">Words to double-check</span>
        <span className="num">{fmtInt(low)}</span>
      </div>
    </div>
  );
}

// ------------------------------------------------------------- transcript

type Tab = "speakers" | "plain" | "timestamps";

function wordsBySegment(segs: Segment[], words: Word[]) {
  const out: Word[][] = segs.map(() => []);
  let j = 0;
  for (let i = 0; i < segs.length; i++) {
    while (j < words.length && words[j].start < segs[i].start - 0.05) j++;
    while (j < words.length && words[j].start <= segs[i].end + 0.05) out[i].push(words[j++]);
  }
  return out;
}

function Highlight({ text, q }: { text: string; q: string }) {
  if (!q) return <>{text}</>;
  const parts = text.split(new RegExp(`(${q.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")})`, "gi"));
  return (
    <>
      {parts.map((p, i) =>
        p.toLowerCase() === q.toLowerCase() ? (
          <mark key={i} className="rounded-[3px] bg-[#fde68a] px-0.5 text-ink">
            {p}
          </mark>
        ) : (
          p
        ),
      )}
    </>
  );
}

function TranscriptCard({ t, time, playing, seek, toggle, hasAudio }: { t: Transcript; time: number; playing: boolean; seek: (s: number) => void; toggle: () => void; hasAudio: boolean }) {
  const { toast } = useApp();
  const [tab, setTab] = useState<Tab>("speakers");
  const [q, setQ] = useState("");
  const listRef = useRef<HTMLDivElement>(null);
  const segWords = useMemo(() => wordsBySegment(t.segments, t.words), [t]);
  const active = t.segments.findIndex((s) => time >= s.start && time < s.end + 0.3);
  const matches = q ? t.segments.filter((s) => s.text.toLowerCase().includes(q.toLowerCase())).length : 0;

  useEffect(() => {
    if (!playing || active < 0) return;
    listRef.current?.querySelector(`[data-seg="${active}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [active, playing]);

  const tabs: { id: Tab; label: string }[] = [
    { id: "speakers", label: "By speaker" },
    { id: "plain", label: "Plain text" },
    { id: "timestamps", label: "Timestamps" },
  ];

  return (
    <div className="card rise flex min-h-[520px] flex-col overflow-hidden" style={{ animationDelay: "260ms" }}>
      <div className="flex items-center gap-3 border-b border-line p-3 pl-4">
        <div className="relative flex rounded-[11px] bg-black/[0.04] p-[3px]">
          {tabs.map((x) => (
            <button key={x.id} onClick={() => setTab(x.id)} className={cx("relative h-7 rounded-[8px] px-3 text-[12.5px] transition-colors", tab === x.id ? "text-ink" : "text-ink-2 hover:text-ink")}>
              {tab === x.id && <motion.span layoutId="tab-pill" className="absolute inset-0 rounded-[8px] bg-white shadow-[0_1px_2px_rgb(0_0_0/0.08),0_0_0_1px_rgb(0_0_0/0.04)]" transition={{ type: "spring", duration: 0.3, bounce: 0.1 }} />}
              <span className="relative">{x.label}</span>
            </button>
          ))}
        </div>
        <div className="flex h-8 flex-1 items-center gap-2 rounded-[10px] bg-black/[0.035] px-2.5">
          <Search className="size-3.5 text-ink-3" />
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search the transcript" className="h-full min-w-0 flex-1 bg-transparent text-[12.5px] outline-none placeholder:text-ink-3" />
          {q && (
            <>
              <span className="num text-[11.5px] text-ink-3">{matches} found</span>
              <button aria-label="Clear search" onClick={() => setQ("")} className="text-ink-3 hover:text-ink">
                <X className="size-3.5" />
              </button>
            </>
          )}
        </div>
        <Button
          size="sm"
          icon={<Copy className="size-3.5" />}
          onClick={async () => {
            const fmt: ExportFormat = tab === "plain" ? "txt" : tab === "timestamps" ? "timestamped" : "speakers";
            await navigator.clipboard.writeText(await api.renderExport(t.id, fmt));
            toast("Copied to clipboard", "good");
          }}
        >
          Copy
        </Button>
      </div>

      {/* player */}
      <div className="flex items-center gap-3 border-b border-line px-4 py-2.5">
        <button
          aria-label={playing ? "Pause" : "Play"}
          disabled={!hasAudio}
          onClick={toggle}
          className="press grid size-8 shrink-0 place-items-center rounded-full bg-ink text-white disabled:opacity-30"
        >
          {playing ? <Pause className="size-3.5" fill="currentColor" /> : <Play className="ml-0.5 size-3.5" fill="currentColor" />}
        </button>
        <span className="num w-[92px] shrink-0 text-[12px] text-ink-2">
          {clock(time)} <span className="text-ink-4">/ {clock(t.duration)}</span>
        </span>
        <div
          className="relative h-6 flex-1 cursor-pointer"
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            seek(((e.clientX - r.left) / r.width) * t.duration);
          }}
        >
          <div className="absolute inset-x-0 top-1/2 h-[6px] -translate-y-1/2 overflow-hidden rounded-full bg-black/[0.05]">
            {t.segments.map((s, i) => (
              <span key={i} className="absolute inset-y-0 opacity-60" style={{ left: `${(s.start / t.duration) * 100}%`, width: `${((s.end - s.start) / t.duration) * 100}%`, background: speakerColor(s.speaker, t.speakers) }} />
            ))}
            <span className="absolute inset-y-0 left-0 bg-ink/25" style={{ width: `${(time / Math.max(1, t.duration)) * 100}%` }} />
          </div>
          <span className="absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_0_0_1.5px_#161616,0_1px_3px_rgb(0_0_0/0.2)]" style={{ left: `${(time / Math.max(1, t.duration)) * 100}%` }} />
        </div>
        {!hasAudio && <span className="text-[11.5px] text-ink-3">Audio file not found</span>}
      </div>

      <div ref={listRef} className="scroll-soft selectable max-h-[620px] flex-1 overflow-y-auto px-4 py-3">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={tab} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.14 }}>
            {tab === "plain" && (
              <div className="max-w-[760px] space-y-4 py-2 text-[14px] leading-[1.7] text-ink">
                {t.plain.split(/\n{2,}/).map((p, i) => (
                  <p key={i}>
                    <Highlight text={p} q={q} />
                  </p>
                ))}
              </div>
            )}
            {tab === "timestamps" && (
              <div className="num space-y-1 py-1 text-[12.5px] leading-relaxed">
                {t.segments.map((s, i) => (
                  <div key={i} data-seg={i} onClick={() => seek(s.start)} className={cx("flex gap-3 rounded-[8px] px-2 py-1 hover:bg-hover", i === active && "bg-good-bg/60")}>
                    <span className="shrink-0 text-ink-3">
                      [{clock(s.start, true)} – {clock(s.end, true)}]
                    </span>
                    {s.speaker && <span className="shrink-0 text-ink-2">{spLabel(s.speaker)}</span>}
                    <span className="font-sans text-ink">
                      <Highlight text={s.text} q={q} />
                    </span>
                  </div>
                ))}
              </div>
            )}
            {tab === "speakers" && (
              <div className="space-y-0.5">
                {t.segments.map((s, i) => {
                  const sameAsPrev = i > 0 && t.segments[i - 1].speaker === s.speaker;
                  const ws = segWords[i];
                  return (
                    <div
                      key={i}
                      data-seg={i}
                      onClick={(e) => {
                        if (window.getSelection()?.toString()) return;
                        const target = (e.target as HTMLElement).closest("[data-t]") as HTMLElement | null;
                        seek(target ? Number(target.dataset.t) : s.start);
                      }}
                      className={cx("group grid grid-cols-[124px_1fr] gap-4 rounded-[10px] px-2 py-2 transition-colors duration-200", i === active ? "bg-good-bg/70" : "hover:bg-hover")}
                    >
                      <div className={cx("pt-0.5", sameAsPrev && "opacity-0 group-hover:opacity-100")}>
                        {s.speaker != null && (
                          <div className="flex items-center gap-1.5 text-[12.5px] font-medium">
                            <span className="size-2 rounded-full" style={{ background: speakerColor(s.speaker, t.speakers) }} />
                            {spLabel(s.speaker)}
                          </div>
                        )}
                        <div className="num mt-0.5 text-[11.5px] text-ink-3">{clock(s.start)}</div>
                      </div>
                      <p className="text-[14px] leading-[1.65]">
                        {q || !ws.length ? (
                          <Highlight text={s.text} q={q} />
                        ) : (
                          ws.map((w, k) => (
                            <span key={k} data-t={w.start} title={(w.confidence ?? 1) < 0.6 ? `Low confidence (${Math.round((w.confidence ?? 0) * 100)}%)` : undefined} className={cx((w.confidence ?? 1) < 0.6 && "underline decoration-[#E8B04B] decoration-dotted decoration-2 underline-offset-[3px]", time >= w.start && time < w.end && "rounded-[3px] bg-good-fill/50")}>
                              {w.text}{" "}
                            </span>
                          ))
                        )}
                      </p>
                    </div>
                  );
                })}
              </div>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

const EXPORTS: { f: ExportFormat; label: string; desc: string; ext: string; suffix: string; icon: typeof FileText }[] = [
  { f: "txt", label: "Plain text", desc: "Paragraphs only", ext: "txt", suffix: "transcript", icon: FileText },
  { f: "speakers", label: "With speakers", desc: "Speaker 1: …", ext: "txt", suffix: "speakers", icon: Users },
  { f: "timestamped", label: "Timestamped", desc: "[0:01:12 – 0:01:20]", ext: "txt", suffix: "timestamped", icon: FileText },
  { f: "srt", label: "Subtitles .srt", desc: "For video editors", ext: "srt", suffix: "", icon: Captions },
  { f: "vtt", label: "Subtitles .vtt", desc: "For the web", ext: "vtt", suffix: "", icon: Captions },
  { f: "json", label: "Full data", desc: "Words, timings, JSON", ext: "json", suffix: "data", icon: FileJson },
];

function ExportCard({ t }: { t: Transcript }) {
  const { toast } = useApp();
  const base = t.fileName.replace(/\.[^.]+$/, "");
  return (
    <div className="card rise p-5" style={{ animationDelay: "300ms" }}>
      <div className="text-[15px] font-medium">Export</div>
      <div className="mt-1 text-[12.5px] text-ink-3">Same formats for every provider</div>
      <div className="mt-4 flex flex-col gap-1">
        {EXPORTS.map((e) => (
          <button
            key={e.f}
            onClick={async () => {
              const dest = await pickSavePath(`${base}${e.suffix ? "-" + e.suffix : ""}.${e.ext}`, e.ext);
              if (!dest) return;
              try {
                await api.saveExport(t.id, e.f, dest);
                toast(`Saved ${dest.split("/").pop()}`, "good");
              } catch (err) {
                toast(String(err), "bad");
              }
            }}
            className="press group flex items-center gap-3 rounded-[11px] p-2 text-left hover:bg-hover"
          >
            <span className="grid size-8 place-items-center rounded-[9px] bg-black/[0.04] text-ink-2">
              <e.icon className="size-3.5" strokeWidth={1.8} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-[13px] font-[450]">{e.label}</span>
              <span className="block truncate text-[11.5px] text-ink-3">{e.desc}</span>
            </span>
            <Download className="size-3.5 text-ink-3 opacity-0 transition-opacity group-hover:opacity-100" />
          </button>
        ))}
      </div>
    </div>
  );
}

// ------------------------------------------------------------------- root

export function Results({ t }: { t: Transcript }) {
  const audio = useRef<HTMLAudioElement>(null);
  const [src, setSrc] = useState<string | null>(null);
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [hasAudio, setHasAudio] = useState(false);

  useEffect(() => {
    setTime(0);
    setPlaying(false);
    setHasAudio(false);
    audioSrc(t.filePath).then(setSrc);
  }, [t.filePath, t.id]);

  // smooth playhead while playing
  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const loop = () => {
      if (audio.current) setTime(audio.current.currentTime);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [playing]);

  const seek = (s: number) => {
    setTime(s);
    if (audio.current && hasAudio) audio.current.currentTime = s;
  };
  const toggle = () => {
    const a = audio.current;
    if (!a || !hasAudio) return;
    if (a.paused) a.play();
    else a.pause();
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement).tagName;
      if (e.code === "Space" && tag !== "INPUT" && tag !== "TEXTAREA" && tag !== "BUTTON") {
        e.preventDefault();
        toggle();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <div className="flex flex-col gap-3">
      {src && (
        <audio
          ref={audio}
          src={src}
          preload="metadata"
          onLoadedMetadata={() => setHasAudio(true)}
          onError={() => setHasAudio(false)}
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onEnded={() => setPlaying(false)}
          className="hidden"
        />
      )}
      <Kpis t={t} />
      <div className="grid grid-cols-[minmax(0,1.9fr)_minmax(0,1fr)] gap-3">
        <ActivityChart t={t} time={time} seek={seek} />
        <TalkTime t={t} />
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)_260px] gap-3">
        <TranscriptCard t={t} time={time} playing={playing} seek={seek} toggle={toggle} hasAudio={hasAudio} />
        <div className="flex flex-col gap-3">
          <Gauge t={t} />
          <ExportCard t={t} />
        </div>
      </div>
    </div>
  );
}
