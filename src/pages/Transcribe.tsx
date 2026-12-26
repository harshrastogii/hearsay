import { AnimatePresence, motion } from "motion/react";
import { ArrowRight, AudioLines, FileAudio, History, Mic, Plus, RotateCcw, SlidersHorizontal, Upload, X } from "lucide-react";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { Cost } from "../components/Cost";
import { BackToList, FileList } from "../components/FileList";
import { Results } from "../components/Results";
import { SettingsPanel } from "../components/SettingsPanel";
import { ProviderPicker, TopBar } from "../components/Shell";
import { Badge, Button, useSmooth } from "../components/ui";
import { api, onFileDrop, pickAudio } from "../lib/api";
import { bytes, clock, cx, humanDuration } from "../lib/format";
import { MAX_FILES } from "../lib/limits";
import { audioLength, useQueue } from "../lib/queue";
import { providerStatus, useApp } from "../lib/state";
import { keyStore } from "../lib/platform";
import type { FileInfo, Progress } from "../lib/types";

type Phase = "idle" | "running" | "error";

export function TranscribePage() {
  const { provider, keys, checks, settingsFor, transcript, setTranscript, go, toast, takeFile } = useApp();
  const queue = useQueue();
  const [file, setFile] = useState<FileInfo | null>(null);
  /** Seconds, or null if it can't be read. Undefined while it's being worked out. */
  const [duration, setDuration] = useState<number | null>();
  const [over, setOver] = useState(false);
  const [phase, setPhase] = useState<Phase>("idle");
  const [prog, setProg] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [useCache, setUseCache] = useState(true);
  const [started, setStarted] = useState(0);
  const [now, setNow] = useState(Date.now());
  const [drawer, setDrawer] = useState(false);
  const [incoming, setIncoming] = useState(() => takeFile(true) !== null);

  /** One file opens on its own. More than one (or `more`, to add to what's there) makes a list. */
  async function choose(paths: string[], more = false) {
    if (!paths.length) return;
    if (phase === "running") return toast("Let this file finish first, or cancel it", "bad");
    try {
      const { files, skipped } = await api.audioFiles(paths);
      if (skipped.length) toast(skipped.length === 1 ? `${skipped[0]} isn't an audio or video file` : `Skipped ${skipped.length} files that aren't audio or video`, "bad");
      else if (!files.length) toast("No audio or video files in there", "bad");
      if (!files.length) return;
      const kept = more && file ? [file] : [];
      const all = [...kept, ...files.filter((f) => f.path !== kept[0]?.path)];
      setError(null);
      setPhase("idle");
      if (all.length > 1 || queue.items.length) {
        setFile(null);
        setTranscript(null);
        // A file that was already on screen keeps its place.
        const left = queue.add(kept) + queue.add(all.slice(kept.length));
        if (left) toast(`Up to ${MAX_FILES} files at a time, so ${left} ${left === 1 ? "wasn't" : "weren't"} added`, "bad");
        return;
      }
      const [one] = all;
      if (transcript && transcript.filePath !== one.path) setTranscript(null);
      setFile(one);
      setDuration(undefined);
      latest.current = one.path;
      const length = await audioLength(one.path);
      if (latest.current === one.path) setDuration(length);
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  const latest = useRef("");
  const chooseRef = useRef(choose);
  chooseRef.current = choose;
  // A recording sent over from the Record page.
  useEffect(() => {
    const path = takeFile();
    if (path) void chooseRef.current([path]).finally(() => setIncoming(false));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    let off = () => {};
    onFileDrop({ over: setOver, drop: (paths) => void chooseRef.current(paths) }).then((f) => (off = f));
    return () => off();
  }, []);

  useEffect(() => {
    if (phase !== "running") return;
    const iv = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(iv);
  }, [phase]);

  if (!provider) return null;
  const st = providerStatus(keys, checks, provider.id);
  const hasKey = keys[provider.id]?.saved;

  async function start() {
    if (!file || !provider) return;
    setPhase("running");
    setError(null);
    setStarted(Date.now());
    setNow(Date.now()); // or the timer starts from whenever the clock last ran
    setProg({ pct: 0, stage: "read", label: "Reading file", detail: null });
    try {
      const t = await api.transcribe(file.path, provider.id, settingsFor(provider.id), useCache, duration ?? null, setProg);
      // Let the bar fill before the results replace it.
      await new Promise((r) => setTimeout(r, 550));
      setTranscript(t);
      setPhase("idle");
      toast(t.cached ? "Loaded from History, no credit used" : `Transcribed in ${humanDuration(t.elapsed)}`, "good");
    } catch (e) {
      setError(String(e));
      setPhase("error");
    }
  }

  const showResult = transcript && phase !== "running";
  const fromList = !!transcript && queue.items.length > 0 && (!!queue.run?.active || queue.items.some((i) => i.result?.id === transcript.id));
  const listing = !transcript && queue.items.length > 0;
  const locked = listing && !!queue.run?.active;
  const note = !hasKey ? (
    <button onClick={() => go("providers")} className="flex items-center gap-1 text-warn hover:underline">
      Add your {provider.name} key first <ArrowRight className="size-3.5" />
    </button>
  ) : st.tone === "good" ? (
    <span className="flex items-center gap-2">
      <Badge tone="good">Working</Badge> {provider.name} passed its connection check
    </span>
  ) : st.tone === "bad" ? (
    <button onClick={() => go("providers")} className="flex items-center gap-2 text-bad hover:underline">
      <Badge tone="bad">Check failed</Badge> Fix the connection first
    </button>
  ) : (
    <button onClick={() => go("providers")} className="flex items-center gap-1 text-ink-2 hover:text-ink">
      Tip: check the connection before a long upload <ArrowRight className="size-3.5" />
    </button>
  );
  const cost = (lengths: (number | null)[]) => <Cost provider={provider} settings={settingsFor(provider.id)} lengths={lengths} useCache={useCache} />;
  const compact = !!transcript;

  return (
    <div className="mx-auto max-w-[1280px] pb-10">
      <TopBar
        title="Transcribe"
        subtitle={showResult ? `${transcript.fileName} · ${transcript.providerName} ${transcript.model}` : "Drop your recordings, pick your settings, and press Transcribe."}
        right={<ProviderPicker />}
      />

      <div className={cx("grid items-start gap-3", compact ? "grid-cols-1" : "grid-cols-[minmax(0,1fr)_320px]")}>
        <div className="flex flex-col gap-3">
          <AnimatePresence mode="wait" initial={false}>
            {fromList ? (
              <BackToList key="back" name={transcript.fileName} onBack={() => setTranscript(null)} />
            ) : listing ? (
              <FileList
                key="list"
                over={over}
                note={note}
                cost={cost}
                disabled={!hasKey}
                onAdd={async () => choose(await pickAudio(), true)}
                onStart={() => void queue.start({ provider: provider.id, providerName: provider.name, settings: settingsFor(provider.id), useCache })}
              />
            ) : !file && transcript ? (
              <OpenedCard key="opened" name={transcript.fileName} onRerun={() => choose([transcript.filePath])} onNew={() => setTranscript(null)} />
            ) : !file && incoming ? null : !file ? (
              <DropZone key="drop" over={over} onPick={async () => choose(await pickAudio())} onRecord={() => go("record")} />
            ) : (
              <motion.div key="file" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }}>
                <div className={cx("card p-5 transition-shadow duration-200", over && "shadow-[0_0_0_2px_#161616]")}>
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
                    <span className="grid size-12 place-items-center rounded-[13px] bg-good-bg text-good">
                      <FileAudio className="size-5" strokeWidth={1.7} />
                    </span>
                    <div className="min-w-[180px] flex-1">
                      <div className="truncate text-[15px] font-medium">{file.name}</div>
                      <div className="num mt-1 flex items-center gap-2 text-[12px] text-ink-3">
                        <span className="whitespace-nowrap">{bytes(file.size)}</span>
                        <span className="text-ink-4">·</span>
                        {duration !== null && (
                          <>
                            <span className="whitespace-nowrap">{duration === undefined ? "reading length…" : clock(duration)}</span>
                            <span className="text-ink-4">·</span>
                          </>
                        )}
                        <span className="uppercase">{file.ext}</span>
                      </div>
                    </div>
                    {phase !== "running" && (
                      <div className="ml-auto flex items-center gap-2">
                        {compact && (
                          <Button size="sm" onClick={() => setDrawer(true)} icon={<SlidersHorizontal className="size-3.5" />}>
                            Settings
                          </Button>
                        )}
                        <Button variant="ghost" size="sm" onClick={async () => choose(await pickAudio())}>
                          Change
                        </Button>
                        <Button size="sm" onClick={async () => choose(await pickAudio(), true)} icon={<Plus className="size-3.5" />}>
                          Add files
                        </Button>
                        <button aria-label="Remove file" onClick={() => { setFile(null); setTranscript(null); setPhase("idle"); setError(null); }} className="press grid size-8 place-items-center rounded-[9px] text-ink-3 hover:bg-hover hover:text-ink">
                          <X className="size-4" />
                        </button>
                      </div>
                    )}
                  </div>

                  <AnimatePresence mode="wait" initial={false}>
                    {phase === "running" && prog ? (
                      <RunProgress key="run" prog={prog} elapsed={(now - started) / 1000} providerName={provider.name} onCancel={() => api.cancel()} />
                    ) : (
                      <motion.div key="go" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }} className="mt-5 flex flex-wrap items-center justify-between gap-x-4 gap-y-3 border-t border-line pt-4">
                        <div className="flex min-w-[230px] flex-1 flex-col gap-1 text-[12.5px] text-ink-2">
                          {duration === undefined ? <span className="py-0.5 text-[14px] text-ink-3">Working out the cost…</span> : cost([duration])}
                          {note}
                        </div>
                        <Button size="lg" variant="primary" disabled={!hasKey} onClick={start} icon={<AudioLines className="size-4" />}>
                          Transcribe with {provider.name}
                        </Button>
                      </motion.div>
                    )}
                  </AnimatePresence>

                  <AnimatePresence>
                    {phase === "error" && error && (
                      <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} className="overflow-hidden">
                        <div className="mt-4 flex items-start gap-3 rounded-[12px] bg-bad-bg p-3.5 text-[13px] text-bad">
                          <X className="mt-0.5 size-4 shrink-0" />
                          <div className="flex-1">
                            <div className="font-medium">{error === "Cancelled." ? "Transcription cancelled" : "Transcription failed"}</div>
                            {error !== "Cancelled." && <div className="mt-0.5 text-[12.5px] opacity-90">{error}</div>}
                          </div>
                          <Button size="sm" onClick={start} icon={<RotateCcw className="size-3.5" />}>
                            Try again
                          </Button>
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          {!showResult && !listing && phase !== "running" && <HowItWorks />}
        </div>

        {!compact && (
          <div inert={locked} title={locked ? "The files under way keep the settings they started with" : undefined} className={cx("sticky top-4 transition-opacity duration-200", locked && "opacity-45")}>
            <SettingsPanel useCache={useCache} setUseCache={setUseCache} />
          </div>
        )}
      </div>

      <Drawer open={drawer} onClose={() => setDrawer(false)}>
        <SettingsPanel useCache={useCache} setUseCache={setUseCache} />
      </Drawer>

      <AnimatePresence>
        {showResult && (
          <motion.div key={transcript.id} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="mt-3">
            <Results t={transcript} />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function DropZone({ over, onPick, onRecord }: { over: boolean; onPick: () => void; onRecord: () => void }) {
  return (
    <motion.div
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0, scale: over ? 1.01 : 1 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }}
      className={cx(
        "card relative grid min-h-[300px] place-items-center overflow-hidden p-10 text-center transition-shadow duration-200",
        over && "shadow-[0_0_0_2px_#161616,var(--shadow-card)]",
      )}
    >
      {/* soft dotted field */}
      <div className="pointer-events-none absolute inset-3 rounded-[12px] border-[1.5px] border-dashed border-black/[0.09]" />
      <div className="pointer-events-none absolute inset-0 opacity-60 [background-image:radial-gradient(rgb(0_0_0/0.045)_1px,transparent_1px)] [background-size:16px_16px] [mask-image:radial-gradient(ellipse_at_center,black_20%,transparent_70%)]" />
      <div className="relative">
        <motion.div animate={{ y: over ? -4 : 0 }} transition={{ type: "spring", duration: 0.4, bounce: 0.3 }} className="mx-auto grid size-14 place-items-center rounded-[16px] bg-ink text-white shadow-[0_8px_24px_-8px_rgb(0_0_0/0.35)]">
          <Upload className="size-5.5" strokeWidth={1.8} />
        </motion.div>
        <div className="mt-5 text-[18px] font-medium tracking-[-0.015em]">{over ? "Drop to add" : "Drop audio or video files"}</div>
        <div className="mt-1.5 text-[13px] text-ink-3">Up to {MAX_FILES} at a time. Multi-hour recordings are fine.</div>
        <div className="mt-5 flex justify-center gap-2">
          <Button onClick={onPick}>Choose files</Button>
          <Button onClick={onRecord} icon={<Mic className="size-3.5" />}>
            Record audio
          </Button>
        </div>
      </div>
    </motion.div>
  );
}

function RunProgress({ prog, elapsed, providerName, onCancel }: { prog: Progress; elapsed: number; providerName: string; onCancel: () => void }) {
  const pct = useSmooth(prog.pct);
  const stages = [
    { id: "upload", label: "Upload", match: ["read", "upload"] },
    { id: "process", label: `${providerName} transcribing`, match: ["process"] },
    { id: "save", label: "Save", match: ["save", "done"] },
  ];
  // Long files go up in parts, each with its own upload. The steps still only
  // move forward, so "Upload" doesn't light up again for every part.
  const furthest = useRef(0);
  if (prog.stage === "read") furthest.current = 0;
  furthest.current = Math.max(furthest.current, stages.findIndex((s) => s.match.includes(prog.stage)));
  const cur = furthest.current;
  return (
    <motion.div initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }} className="mt-5 border-t border-line pt-4">
      <div className="flex items-end justify-between gap-4">
        <div>
          <AnimatePresence mode="wait" initial={false}>
            <motion.div key={prog.label} initial={{ opacity: 0, y: 3, filter: "blur(2px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} exit={{ opacity: 0, y: -3, filter: "blur(2px)" }} transition={{ duration: 0.16 }} className="text-[14px] font-medium">
              {prog.label}
              {prog.stage !== "done" && "…"}
            </motion.div>
          </AnimatePresence>
          <div className="num mt-0.5 text-[12px] text-ink-3">
            {prog.detail && prog.stage === "upload" ? prog.detail : `${Math.floor(elapsed)}s elapsed`}
          </div>
        </div>
        <div className="flex items-end gap-4">
          <span className="num text-[34px] leading-none tracking-[-0.04em]">
            {Math.floor(pct)}
            <span className="text-[18px] text-ink-3">%</span>
          </span>
          <Button size="sm" variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
        </div>
      </div>
      <div className="relative mt-3.5 h-2 overflow-hidden rounded-full bg-black/[0.05]">
        {/* slid into place rather than resized, so the sheen keeps an even pace */}
        <div className="absolute inset-0 rounded-full bg-ink will-change-transform" style={{ transform: `translateX(${pct - 100}%)` }}>
          <div className="sheen absolute inset-0 rounded-full" />
        </div>
      </div>
      <div className="mt-3 flex gap-5 text-[12px]">
        {stages.map((s, i) => (
          <span key={s.id} className={cx("flex items-center gap-1.5 transition-colors duration-200", i < cur ? "text-good" : i === cur ? "text-ink" : "text-ink-3")}>
            <span className={cx("size-1.5 rounded-full transition-colors duration-200", i < cur ? "bg-good-fill" : i === cur ? "bg-ink" : "bg-ink-4")} />
            {s.label}
          </span>
        ))}
      </div>
    </motion.div>
  );
}

function HowItWorks() {
  const steps = [
    { n: "1", t: "Add a key", d: `In Providers & keys. It's stored in your ${keyStore}.` },
    { n: "2", t: "Check the connection", d: "A 5-second test proves the model works before a long upload." },
    { n: "3", t: "Transcribe and export", d: "Speakers, timestamps, subtitles. Same file and settings never cost twice." },
  ];
  return (
    <div className="grid grid-cols-3 gap-3">
      {steps.map((s, i) => (
        <div key={s.n} className="card rise p-4" style={{ animationDelay: `${80 + i * 50}ms` }}>
          <span className="num grid size-6 place-items-center rounded-[7px] bg-black/[0.05] text-[12px] text-ink-2">{s.n}</span>
          <div className="mt-3 text-[13.5px] font-medium">{s.t}</div>
          <div className="mt-1 text-[12px] leading-snug text-ink-3">{s.d}</div>
        </div>
      ))}
    </div>
  );
}

function OpenedCard({ name, onRerun, onNew }: { name: string; onRerun: () => void; onNew: () => void }) {
  return (
    <motion.div key="opened" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }} className="card flex items-center gap-4 p-5">
      <span className="grid size-12 place-items-center rounded-[13px] bg-black/[0.04] text-ink-2">
        <History className="size-5" strokeWidth={1.7} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-[15px] font-medium">{name}</div>
        <div className="mt-1 text-[12px] text-ink-3">Opened from History</div>
      </div>
      <Button size="sm" onClick={onRerun} icon={<RotateCcw className="size-3.5" />}>
        Transcribe again
      </Button>
      <Button size="sm" variant="primary" onClick={onNew} icon={<Plus className="size-3.5" />}>
        New recording
      </Button>
    </motion.div>
  );
}

/** Settings slide in from the right once results take the full width. */
function Drawer({ open, onClose, children }: { open: boolean; onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    if (!open) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [open, onClose]);
  return (
    <AnimatePresence>
      {open && (
        <>
          <motion.div
            key="scrim"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0, transition: { duration: 0.18 } }}
            transition={{ duration: 0.25 }}
            onClick={onClose}
            className="fixed inset-0 z-40 bg-black/[0.12] backdrop-blur-[2px]"
          />
          <motion.div
            key="panel"
            initial={{ transform: "translateX(105%)" }}
            animate={{ transform: "translateX(0%)" }}
            exit={{ transform: "translateX(105%)", transition: { duration: 0.22, ease: [0.32, 0.72, 0, 1] } }}
            transition={{ duration: 0.42, ease: [0.32, 0.72, 0, 1] }}
            className="scroll-soft fixed bottom-2.5 right-2.5 top-2.5 z-50 w-[360px] overflow-y-auto rounded-[18px] bg-white shadow-[var(--shadow-pop)]"
          >
            <div className="relative">
              <button aria-label="Close settings" onClick={onClose} className="press absolute right-3 top-3 z-10 grid size-8 place-items-center rounded-[9px] text-ink-3 hover:bg-hover hover:text-ink">
                <X className="size-4" />
              </button>
              {children}
            </div>
          </motion.div>
        </>
      )}
    </AnimatePresence>
  );
}
