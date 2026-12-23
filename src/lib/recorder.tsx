import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./api";
import { useApp } from "./state";
import type { Mic, NoiseLevel, Recording, RecTick } from "./types";

export type RecPhase = "idle" | "starting" | "recording" | "paused" | "saving" | "denied";

export interface RecOptions {
  mic: string | null; // null follows the system's default
  noise: NoiseLevel;
  even: boolean;
}

const KEY = "recorder";
const DEFAULTS: RecOptions = { mic: null, noise: "medium", even: false };
const loadOptions = (): RecOptions => {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return DEFAULTS;
  }
};

/** Loudness over time while recording. Kept out of React: it changes 25 times a second. */
export class Levels {
  bars: number[] = [];
  /** When the newest bar arrived, to scroll smoothly between bars. */
  at = 0;
  private half: number | null = null;
  push(peak: number) {
    if (this.half === null) this.half = peak;
    else {
      this.bars.push(Math.max(this.half, peak));
      if (this.bars.length > 600) this.bars.splice(0, 200);
      this.half = null;
      this.at = performance.now();
    }
  }
  reset() {
    this.bars = [];
    this.half = null;
  }
}

interface Ctx {
  phase: RecPhase;
  seconds: number;
  hint: "quiet" | "loud" | null;
  levels: Levels;
  mics: Mic[];
  refreshMics: () => void;
  options: RecOptions;
  setOptions: (o: Partial<RecOptions>) => void;
  start: () => Promise<void>;
  pause: (on: boolean) => void;
  stop: () => Promise<void>;
  discard: () => Promise<void>;
  dismissDenied: () => void;
  /** The recording being reviewed. */
  current: Recording | null;
  setCurrent: (r: Recording | null) => void;
  library: Recording[] | null;
  setLibrary: (f: (r: Recording[]) => Recording[]) => void;
}

const RecCtx = createContext<Ctx | null>(null);

/** Lives above the pages, so recording carries on while you look around the app. */
export function RecorderProvider({ children }: { children: ReactNode }) {
  const { toast } = useApp();
  const [phase, setPhase] = useState<RecPhase>("idle");
  const [seconds, setSeconds] = useState(0);
  const [hint, setHint] = useState<"quiet" | "loud" | null>(null);
  const [mics, setMics] = useState<Mic[]>([]);
  const [options, setOpts] = useState(loadOptions);
  const [current, setCurrent] = useState<Recording | null>(null);
  const [library, setLib] = useState<Recording[] | null>(null);
  const levels = useMemo(() => new Levels(), []);
  const watch = useRef({ heard: 0, loud: 0 });
  const busy = useRef(false);

  const refreshMics = useCallback(() => void api.microphones().then(setMics, () => setMics([])), []);

  useEffect(() => {
    api
      .recoverRecordings()
      .then((found) => {
        if (found.length) toast(found.length === 1 ? "Recovered a recording that was cut off" : `Recovered ${found.length} recordings that were cut off`, "good");
      })
      .catch(() => {})
      .finally(() => api.recordings().then(setLib, () => setLib([])));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  async function end(keep: boolean) {
    if (busy.current) return;
    busy.current = true;
    setPhase("saving");
    try {
      const rec = await api.stopRecording(keep);
      if (rec) {
        setLib((l) => [rec, ...(l ?? [])]);
        setCurrent(rec);
      }
    } catch (e) {
      toast(String(e), "bad");
    }
    busy.current = false;
    setHint(null);
    setPhase("idle");
  }
  const endRef = useRef(end);
  endRef.current = end;

  function onTick(t: RecTick) {
    if (busy.current) return;
    if (t.stopped) {
      toast(`${t.stopped} Your recording up to then is saved.`, "bad");
      void endRef.current(true);
      return;
    }
    setSeconds(Math.floor(t.seconds));
    if (t.paused) return;
    levels.push(t.peak);
    const w = watch.current;
    if (t.peak > 0.002) w.heard = t.seconds;
    if (t.peak > 0.985) w.loud = t.seconds + 2.5;
    setHint(t.seconds < w.loud ? "loud" : t.seconds - w.heard > 4 ? "quiet" : null);
  }

  const ctx: Ctx = {
    phase,
    seconds,
    hint,
    levels,
    mics,
    refreshMics,
    options,
    setOptions: (o) =>
      setOpts((old) => {
        const next = { ...old, ...o };
        localStorage.setItem(KEY, JSON.stringify(next));
        return next;
      }),
    async start() {
      if (busy.current || (phase !== "idle" && phase !== "denied")) return;
      busy.current = true;
      setPhase("starting");
      try {
        if ((await api.micAccess(true)) !== "granted") {
          setPhase("denied");
          return;
        }
        levels.reset();
        watch.current = { heard: 0, loud: 0 };
        setSeconds(0);
        setCurrent(null);
        await api.startRecording(options.mic, onTick);
        setPhase("recording");
      } catch (e) {
        if (String(e).includes("isn't allowed")) setPhase("denied");
        else {
          toast(String(e), "bad");
          setPhase("idle");
        }
      } finally {
        busy.current = false;
      }
    },
    pause(on) {
      void api.pauseRecording(on);
      setHint(null);
      setPhase(on ? "paused" : "recording");
    },
    stop: () => end(true),
    discard: () => end(false),
    dismissDenied: () => setPhase("idle"),
    current,
    setCurrent,
    library,
    setLibrary: (f) => setLib((l) => f(l ?? [])),
  };
  return <RecCtx.Provider value={ctx}>{children}</RecCtx.Provider>;
}

export function useRecorder() {
  const c = useContext(RecCtx);
  if (!c) throw new Error("useRecorder outside provider");
  return c;
}
