import { AnimatePresence, motion } from "motion/react";
import { AudioLines, Check, Download, FolderOpen, Mic, MicOff, Pause, Pencil, Play, Plus, Trash2, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { TopBar } from "../components/Shell";
import { Badge, Button, IconButton, Select, Switch } from "../components/ui";
import { LiveWave, SeekWave } from "../components/Waveform";
import { api, audioSrc, openMicSettings, pickSavePath, reveal } from "../lib/api";
import { bytes, clock, cx, relDate } from "../lib/format";
import { os, thisDevice } from "../lib/platform";
import { useRecorder } from "../lib/recorder";
import { useApp } from "../lib/state";
import type { NoiseLevel, Recording } from "../lib/types";

const EASE = [0.23, 1, 0.32, 1] as const;
const enter = { initial: { opacity: 0, y: 6 }, animate: { opacity: 1, y: 0 }, exit: { opacity: 0, y: -6 }, transition: { duration: 0.22, ease: EASE } };

const NOISE: { value: NoiseLevel; label: string; about: string }[] = [
  { value: "off", label: "Off", about: "Hear it exactly as the microphone did." },
  { value: "low", label: "Low", about: "Softens a fan or hum. Sounds the most natural." },
  { value: "medium", label: "Medium", about: "Clears most background noise. Good for offices and cafes." },
  { value: "high", label: "High", about: "Removes nearly everything but the voice. Quiet speakers can sound clipped." },
];

export function RecordPage() {
  const { phase, current } = useRecorder();
  const live = phase !== "idle" && phase !== "denied";
  return (
    <div className="mx-auto max-w-[1280px] pb-10">
      <TopBar title="Record" subtitle="Record here, clean up the sound, and send it straight to a transcript." />
      <div className="grid grid-cols-[minmax(0,1fr)_320px] items-start gap-3">
        <div className="flex flex-col gap-3">
          <AnimatePresence mode="wait" initial={false}>
            {phase === "denied" ? (
              <Denied key="denied" />
            ) : live ? (
              <LiveCard key="live" />
            ) : current ? (
              <Review key={current.path} rec={current} />
            ) : (
              <Ready key="ready" />
            )}
          </AnimatePresence>
          <Library />
        </div>
        <Options />
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ record

function RecordButton({ onClick, label }: { onClick: () => void; label: string }) {
  return (
    <button aria-label={label} title={label} onClick={onClick} className="press group grid size-[72px] place-items-center rounded-full bg-white shadow-[0_0_0_1px_var(--color-line-strong),0_8px_24px_-10px_rgb(0_0_0/0.25)]">
      <span className="size-[54px] rounded-full bg-[#e5484d] shadow-[inset_0_1px_0_rgb(255_255_255/0.25)] transition-colors duration-150 group-hover:bg-[#dc3d43]" />
    </button>
  );
}

function Ready() {
  const { start } = useRecorder();
  return (
    <motion.div {...enter} className="card grid min-h-[300px] place-items-center p-10 text-center">
      <div className="flex flex-col items-center">
        <RecordButton onClick={start} label="Start recording" />
        <div className="mt-5 text-[18px] font-medium tracking-[-0.015em]">Start recording</div>
        <div className="mt-1.5 max-w-[380px] text-[13px] leading-normal text-ink-3">It's saved to {thisDevice} as you speak, so a crash or a flat battery won't lose it. Nothing is sent anywhere until you press Transcribe.</div>
      </div>
    </motion.div>
  );
}

function LiveCard() {
  const { phase, seconds, hint, levels, pause, stop, discard } = useRecorder();
  const [sure, setSure] = useState(false);
  const paused = phase === "paused";
  const ready = phase === "recording" || paused;
  return (
    <motion.div {...enter} className="card min-h-[300px] p-6">
      <div className="flex items-start justify-between">
        <div className="flex h-6 items-center gap-2 text-[13px] text-ink-2">
          <span className={cx("size-2 rounded-full transition-colors duration-200", paused || !ready ? "bg-ink-4" : "rec-dot bg-[#e5484d]")} />
          {phase === "starting" ? "Starting…" : phase === "saving" ? "Saving…" : paused ? "Paused" : "Recording"}
        </div>
        <AnimatePresence>
          {hint && !paused && (
            <motion.span role="status" initial={{ opacity: 0, y: -3 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.18 }}>
              <Badge tone="warn">
                <TriangleAlert className="size-3" />
                {hint === "loud" ? "Too loud. Move back a little" : "Can't hear anything. Is the right microphone chosen?"}
              </Badge>
            </motion.span>
          )}
        </AnimatePresence>
      </div>
      <div className="num mt-3 text-[56px] leading-none tracking-[-0.05em]" role="timer">
        {clock(seconds, seconds >= 3600)}
      </div>
      <div className="mt-5">
        <LiveWave levels={levels} active={phase === "recording"} />
      </div>
      <div className="mt-5 flex items-center justify-between border-t border-line pt-4">
        {sure ? (
          <Button variant="danger" onClick={discard} onMouseLeave={() => setSure(false)} onBlur={() => setSure(false)}>
            Discard for good?
          </Button>
        ) : (
          <Button variant="ghost" disabled={!ready} onClick={() => (seconds < 3 ? discard() : setSure(true))}>
            Discard
          </Button>
        )}
        <div className="flex gap-2">
          <Button size="lg" disabled={!ready} onClick={() => pause(!paused)} icon={paused ? <Mic className="size-4" /> : <Pause className="size-4" />}>
            {paused ? "Resume" : "Pause"}
          </Button>
          <Button size="lg" variant="primary" disabled={!ready} onClick={stop} icon={<Check className="size-4" />}>
            Done
          </Button>
        </div>
      </div>
    </motion.div>
  );
}

function Denied() {
  const { start, dismissDenied } = useRecorder();
  return (
    <motion.div {...enter} className="card grid min-h-[300px] place-items-center p-10 text-center">
      <div>
        <span className="mx-auto grid size-14 place-items-center rounded-[16px] bg-warn-bg text-warn">
          <MicOff className="size-5.5" strokeWidth={1.8} />
        </span>
        <div className="mt-5 text-[18px] font-medium tracking-[-0.015em]">The microphone is turned off for Saymoth</div>
        <div className="mx-auto mt-1.5 max-w-[400px] text-[13px] leading-normal text-ink-3">
          {os === "mac"
            ? "In System Settings, open Privacy & Security, then Microphone, and turn on Saymoth. macOS may ask you to reopen the app."
            : os === "windows"
              ? "In Settings, open Privacy & security, then Microphone, and let desktop apps use it."
              : "Check that your account can use the microphone in your system's sound or privacy settings."}
        </div>
        <div className="mt-5 flex justify-center gap-2">
          <Button variant="ghost" onClick={dismissDenied}>Not now</Button>
          {os !== "linux" && <Button onClick={openMicSettings}>Open settings</Button>}
          <Button variant="primary" onClick={start}>Try again</Button>
        </div>
      </div>
    </motion.div>
  );
}

// ------------------------------------------------------------------ review

type Version = "original" | "cleaned";

/** Removes a recording and its cleaned copies. The original can be restored from the Trash. */
function useMoveToTrash() {
  const { current, setCurrent, setLibrary } = useRecorder();
  const { toast } = useApp();
  return async (r: Recording) => {
    try {
      await api.deleteRecording(r.name);
      setLibrary((l) => l.filter((x) => x.path !== r.path));
      if (current?.path === r.path) setCurrent(null);
      toast(os === "windows" ? "Moved to the Recycle Bin" : "Moved to the Trash");
    } catch (e) {
      toast(String(e), "bad");
    }
  };
}

function Review({ rec }: { rec: Recording }) {
  const { options, setCurrent, setLibrary } = useRecorder();
  const { toast, transcribeFile } = useApp();
  const moveToTrash = useMoveToTrash();
  const [sure, setSure] = useState(false);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [srcs, setSrcs] = useState<Record<Version, { path: string; src: string } | null>>({ original: null, cleaned: null });
  const [making, setMaking] = useState<number | null>(null);
  const [heard, setHeard] = useState<Version>("cleaned");
  const [playing, setPlaying] = useState(false);
  const [at, setAt] = useState(0);
  const els = { original: useRef<HTMLAudioElement>(null), cleaned: useRef<HTMLAudioElement>(null) };

  const wantsCopy = options.noise !== "off" || options.even;
  const version: Version = heard === "cleaned" && srcs.cleaned && wantsCopy ? "cleaned" : "original";

  useEffect(() => {
    api.waveform(rec.name, 400).then(setPeaks, () => setPeaks([]));
    load("off", false).then((o) => setSrcs((s) => ({ ...s, original: o })), (e) => toast(String(e), "bad"));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  async function load(noise: NoiseLevel, even: boolean, progress = (_: number) => {}) {
    const path = await api.cleanRecording(rec.name, noise, even, progress);
    return { path, src: (await audioSrc(path)) ?? "" };
  }

  // Remake the cleaned copy when the options change. The newest request wins.
  useEffect(() => {
    let stale = false;
    setSrcs((s) => ({ ...s, cleaned: null }));
    if (!wantsCopy) return setMaking(null);
    setMaking(0);
    load(options.noise, options.even, (p) => !stale && setMaking(p))
      .then((c) => !stale && setSrcs((s) => ({ ...s, cleaned: c })))
      .catch((e) => !stale && toast(String(e), "bad"))
      .finally(() => !stale && setMaking(null));
    return () => void (stale = true);
  }, [options.noise, options.even]); // eslint-disable-line react-hooks/exhaustive-deps

  // Both versions line up exactly, so swapping mid-word keeps your place.
  const prev = useRef(version);
  useEffect(() => {
    if (prev.current === version) return;
    const [from, to] = [els[prev.current].current, els[version].current];
    prev.current = version;
    // The old player is gone if its version is being remade.
    const now = from?.currentTime ?? at;
    from?.pause();
    if (to) {
      to.currentTime = now;
      if (playing) void to.play().catch(() => setPlaying(false));
    }
  }, [version]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const step = () => {
      const el = els[version].current;
      if (el) setAt(el.currentTime);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [playing, version]); // eslint-disable-line react-hooks/exhaustive-deps

  const toggle = useCallback(() => {
    const el = els[version].current;
    if (!el) return;
    if (playing) el.pause();
    else void el.play().catch(() => toast("This recording couldn't be played", "bad"));
  }, [version, playing]); // eslint-disable-line react-hooks/exhaustive-deps

  const seek = (s: number) => {
    setAt(s);
    const el = els[version].current;
    if (el) el.currentTime = s;
  };

  async function saveCopy() {
    const v = srcs[version];
    if (!v) return;
    const dest = await pickSavePath(v.path.split(/[\\/]/).pop()!, "wav");
    if (!dest) return;
    try {
      await api.saveRecording(v.path, dest);
      toast("Copy saved", "good");
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  return (
    <motion.div {...enter} className="card min-h-[300px] p-6">
      {(["original", "cleaned"] as const).map(
        (v) =>
          srcs[v] && (
            <audio
              key={v + srcs[v]!.src}
              ref={els[v]}
              src={srcs[v]!.src}
              preload="auto"
              onPlay={() => v === version && setPlaying(true)}
              onPause={() => v === version && setPlaying(false)}
              onEnded={() => v === version && setPlaying(false)}
            />
          ),
      )}
      <div className="flex items-start justify-between gap-4">
        <Name rec={rec} onRenamed={(r) => { setLibrary((l) => l.map((x) => (x.path === rec.path ? r : x))); setCurrent(r); }} />
        <Button size="sm" onClick={() => setCurrent(null)} icon={<Plus className="size-3.5" />}>
          New recording
        </Button>
      </div>

      <div className="mt-6 flex items-center gap-5">
        <button aria-label={playing ? "Pause" : "Play"} onClick={toggle} disabled={!srcs[version]} className="press grid size-12 shrink-0 place-items-center rounded-full bg-ink text-white disabled:opacity-40">
          {playing ? <Pause className="size-4.5 fill-current" strokeWidth={0} /> : <Play className="ml-0.5 size-4.5 fill-current" strokeWidth={0} />}
        </button>
        <div className="min-w-0 flex-1">
          <SeekWave peaks={peaks} at={at} duration={rec.duration} onSeek={seek} />
        </div>
      </div>
      <div className="mt-3 flex h-9 items-center justify-between">
        <span className="num pl-[68px] text-[12px] text-ink-3">
          {clock(at)} / {clock(rec.duration)}
        </span>
        {wantsCopy ? (
          <div className="flex items-center gap-3">
            <span className="text-[12px] text-ink-3" role="status">{making !== null ? `Cleaning up the sound, ${Math.floor(making * 100)}%` : "Listen to"}</span>
            <Segments
              id="version"
              value={making !== null ? "original" : version}
              onChange={(v) => setHeard(v)}
              options={[{ value: "original", label: "Original" }, { value: "cleaned", label: "Cleaned", disabled: making !== null }]}
            />
          </div>
        ) : (
          <span className="text-[12px] text-ink-3">Playing the original</span>
        )}
      </div>

      <div className="mt-4 flex items-center justify-between gap-4 border-t border-line pt-4">
        <div className="flex items-center gap-1">
          {sure ? (
            <Button variant="danger" onClick={() => moveToTrash(rec).then(() => setSure(false))} onMouseLeave={() => setSure(false)} onBlur={() => setSure(false)}>
              Discard recording?
            </Button>
          ) : (
            <Button variant="ghost" onClick={() => setSure(true)}>
              Discard
            </Button>
          )}
          <Button variant="ghost" onClick={saveCopy} disabled={!srcs[version]} icon={<Download className="size-3.5" />}>
            Save a copy
          </Button>
        </div>
        <div className="flex items-center gap-3">
          {srcs.cleaned && wantsCopy && (
            <button onClick={() => transcribeFile(srcs.cleaned!.path)} className="text-[12.5px] text-ink-3 underline-offset-2 hover:text-ink hover:underline">
              Transcribe the cleaned version
            </button>
          )}
          <Button size="lg" variant="primary" disabled={!srcs.original} onClick={() => transcribeFile(srcs.original!.path)} icon={<AudioLines className="size-4" />}>
            Transcribe
          </Button>
        </div>
      </div>
    </motion.div>
  );
}

function Name({ rec, onRenamed }: { rec: Recording; onRenamed: (r: Recording) => void }) {
  const { toast } = useApp();
  const [draft, setDraft] = useState<string | null>(null);
  const done = useRef(false);
  async function save() {
    if (done.current) return;
    done.current = true;
    const to = (draft ?? "").trim();
    if (to && to !== rec.name) {
      try {
        onRenamed(await api.renameRecording(rec.name, to));
        return;
      } catch (e) {
        toast(String(e), "bad");
      }
    }
    setDraft(null);
  }
  return (
    <div className="min-w-0 flex-1">
      {draft === null ? (
        <button onClick={() => { done.current = false; setDraft(rec.name); }} title="Rename" className="group flex max-w-full items-center gap-2 text-left text-[17px] font-medium tracking-[-0.01em]">
          <span className="truncate">{rec.name}</span>
          <Pencil className="size-3.5 shrink-0 text-ink-4 transition-colors group-hover:text-ink-2" />
        </button>
      ) : (
        <input
          autoFocus
          aria-label="Recording name"
          value={draft}
          maxLength={120}
          onFocus={(e) => e.target.select()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={save}
          onKeyDown={(e) => {
            if (e.key === "Enter") void save();
            if (e.key === "Escape") { done.current = true; setDraft(null); }
          }}
          className="-mx-2 -my-1 w-full max-w-[460px] rounded-[8px] bg-black/[0.04] px-2 py-1 text-[17px] font-medium tracking-[-0.01em] outline-none"
        />
      )}
      <div className="num mt-1.5 text-[12px] text-ink-3">
        {relDate(rec.createdAt)} · {clock(rec.duration)} · {bytes(rec.size)}
      </div>
    </div>
  );
}

// ----------------------------------------------------------------- options

function Segments<T extends string>({ id, value, onChange, options, wide }: { id: string; value: T; onChange: (v: T) => void; options: { value: T; label: string; disabled?: boolean }[]; wide?: boolean }) {
  return (
    <div role="radiogroup" className={cx("flex rounded-[11px] bg-black/[0.045] p-[3px]", wide && "w-full")}>
      {options.map((o) => (
        <button
          key={o.value}
          role="radio"
          aria-checked={o.value === value}
          disabled={o.disabled}
          onClick={() => onChange(o.value)}
          className={cx("relative h-[30px] rounded-[9px] px-3 text-[12.5px] transition-colors duration-150 disabled:opacity-40", wide && "flex-1 px-1", o.value === value ? "text-ink" : "text-ink-2 hover:text-ink")}
        >
          {o.value === value && <motion.span layoutId={id} className="absolute inset-0 rounded-[9px] bg-white shadow-[0_1px_2px_rgb(0_0_0/0.1),0_0_0_1px_var(--color-line)]" transition={{ type: "spring", duration: 0.3, bounce: 0.1 }} />}
          <span className="relative">{o.label}</span>
        </button>
      ))}
    </div>
  );
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="border-t border-line px-5 py-4 first:border-t-0">
      <div className="mb-2 text-[13px] font-medium">{label}</div>
      {children}
    </div>
  );
}

function Options() {
  const { phase, mics, refreshMics, options, setOptions } = useRecorder();
  useEffect(() => {
    refreshMics();
    window.addEventListener("focus", refreshMics); // plugged something in
    return () => window.removeEventListener("focus", refreshMics);
  }, [refreshMics]);
  const def = mics.find((m) => m.default);
  const known = options.mic === null || mics.some((m) => m.id === options.mic);
  return (
    <div className="card sticky top-4 overflow-hidden">
      <Group label="Microphone">
        <Select
          disabled={phase !== "idle" && phase !== "denied"}
          value={known ? (options.mic ?? "") : ""}
          options={[{ value: "", label: def ? `Automatic (${def.name})` : "Automatic" }, ...mics.map((m) => ({ value: m.id, label: m.name }))]}
          onChange={(v) => setOptions({ mic: (v as string) || null })}
        />
      </Group>
      <Group label="Noise reduction">
        <Segments id="noise" wide value={options.noise} onChange={(noise) => setOptions({ noise })} options={NOISE} />
        <p className="mt-2.5 min-h-[34px] text-[12px] leading-snug text-ink-3">{NOISE.find((n) => n.value === options.noise)!.about}</p>
      </Group>
      <div className="flex items-center justify-between gap-4 border-t border-line px-5 py-4">
        <div>
          <div className="text-[13px] font-medium">Even out volume</div>
          <div className="mt-1 text-[12px] leading-snug text-ink-3">Brings quiet and loud speakers closer together.</div>
        </div>
        <Switch checked={options.even} onChange={(even) => setOptions({ even })} />
      </div>
      <div className="border-t border-line bg-black/[0.02] px-5 py-4 text-[12px] leading-[1.5] text-ink-2">
        These change what you hear, never the original. Transcripts use the original, because speech models are trained on real-world noise and cleaning can remove parts of words.
      </div>
    </div>
  );
}

// ----------------------------------------------------------------- library

function Library() {
  const { library, current, setCurrent, phase } = useRecorder();
  const { transcribeFile } = useApp();
  const moveToTrash = useMoveToTrash();
  const [confirm, setConfirm] = useState<string | null>(null);
  if (!library?.length) return null;
  const locked = phase !== "idle" && phase !== "denied";

  async function remove(r: Recording) {
    await moveToTrash(r);
    setConfirm(null);
  }

  return (
    <div className="card rise pb-2">
      <div className="px-5 pb-2 pt-4 text-[15px] font-medium">Recordings</div>
      <AnimatePresence initial={false}>
        {library.map((r) => (
          <motion.div key={r.path} initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.2, ease: EASE }} className={cx("group mx-2 flex overflow-hidden items-center gap-3 rounded-[11px] px-3 hover:bg-hover", current?.path === r.path && !locked && "bg-black/[0.035]")}>
            <button disabled={locked} onClick={() => setCurrent(r)} className="flex min-w-0 flex-1 items-center gap-3 py-2.5 text-left disabled:opacity-50">
              <span className="grid size-9 shrink-0 place-items-center rounded-[10px] bg-black/[0.04] text-ink-2">
                <Mic className="size-4" strokeWidth={1.7} />
              </span>
              <span className="min-w-0">
                <span className="block truncate text-[13.5px] font-[450]">{r.name}</span>
                <span className="num mt-0.5 block text-[12px] text-ink-3">
                  {clock(r.duration)} · {relDate(r.createdAt)}
                </span>
              </span>
            </button>
            {confirm === r.path ? (
              <Button size="sm" variant="danger" onClick={() => remove(r)} onMouseLeave={() => setConfirm(null)}>
                Delete?
              </Button>
            ) : (
              <span className="flex gap-1.5 opacity-0 transition-opacity duration-150 focus-within:opacity-100 group-hover:opacity-100">
                <IconButton label={os === "mac" ? "Show in Finder" : "Show in folder"} onClick={() => reveal(r.path)}><FolderOpen className="size-3.5" /></IconButton>
                <IconButton label="Delete" onClick={() => setConfirm(r.path)}><Trash2 className="size-3.5" /></IconButton>
                <Button size="sm" disabled={locked} onClick={() => transcribeFile(r.path)}>Transcribe</Button>
              </span>
            )}
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
}
