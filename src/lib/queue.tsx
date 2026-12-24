import { createContext, useContext, useMemo, useRef, useState, type ReactNode } from "react";
import { api, audioSrc } from "./api";
import { useApp } from "./state";
import { MAX_FILES } from "./limits";
import type { FileInfo, Progress, Settings } from "./types";

const JOB = "files";
/** With this many in a row failing, it's more likely the connection than the files. */
const GIVE_UP = 3;

export interface QueueItem extends FileInfo {
  /** Seconds, or null if it can't be read. Undefined while it's being worked out. */
  duration?: number | null;
  state: "waiting" | "running" | "done" | "failed";
  prog: Progress | null;
  error: string | null;
  result: { id: string; cached: boolean; speakers: number; words: number } | null;
}

export interface Run {
  providerName: string;
  active: boolean;
  /** Why it stopped early, if it did. */
  halted: string | null;
}

interface Ctx {
  items: QueueItem[];
  run: Run | null;
  stopping: boolean;
  /** Adds as many as fit, by name, and returns how many didn't. */
  add: (files: FileInfo[]) => number;
  /** How many more can be added now. */
  room: number;
  remove: (path: string) => void;
  retry: (path: string) => void;
  clear: () => void;
  start: (o: { provider: string; providerName: string; settings: Settings; useCache: boolean }) => Promise<void>;
  stop: () => void;
}

const QueueCtx = createContext<Ctx | null>(null);
const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** Length of a recording, from its header. Null if the player can't read it. */
export async function audioLength(path: string): Promise<number | null> {
  const src = await audioSrc(path);
  if (!src) return 180 + ((path.length * 397) % 3000); // browser preview
  return new Promise((done) => {
    const a = new Audio();
    const end = (v: number | null) => {
      clearTimeout(slow);
      a.onloadedmetadata = a.onerror = null;
      a.removeAttribute("src");
      done(v);
    };
    const slow = setTimeout(() => end(null), 10_000);
    a.preload = "metadata";
    a.onloadedmetadata = () => end(isFinite(a.duration) ? a.duration : null);
    a.onerror = () => end(null);
    a.src = src;
  });
}

/** A list of files, transcribed one after another. Lives above the pages, so it carries on while you look around. */
export function QueueProvider({ children }: { children: ReactNode }) {
  const { toast } = useApp();
  const [items, setItems] = useState<QueueItem[]>([]);
  const [run, setRun] = useState<Run | null>(null);
  const [stopping, setStopping] = useState(false);
  // What the loop below reads: files can be added and removed while it runs.
  const list = useRef<QueueItem[]>([]);
  const active = useRef(false);
  const stop = useRef(false);
  const measuring = useRef(false);

  const change = (f: (all: QueueItem[]) => QueueItem[]) => setItems((list.current = f(list.current)));
  const patch = (path: string, p: Partial<QueueItem>) => change((all) => all.map((i) => (i.path === path ? { ...i, ...p } : i)));

  /** One at a time: opening hundreds of files at once would stall the app. */
  async function measure() {
    if (measuring.current) return;
    measuring.current = true;
    for (let next; (next = list.current.find((i) => i.duration === undefined)); ) {
      patch(next.path, { duration: await audioLength(next.path).catch(() => null) });
    }
    measuring.current = false;
  }

  function add(files: FileInfo[]) {
    let left = 0;
    for (const f of [...files].sort((a, b) => byName.compare(a.name, b.name))) {
      const known = list.current.find((i) => i.path === f.path);
      if (known && inLine(known)) continue;
      if (!roomIn(list.current)) left++;
      // Adding a finished file again puts it back in line.
      else change((all) => (known ? all.map((i) => (i === known ? reset(i) : i)) : [...all, reset(f)]));
    }
    void measure();
    return left;
  }

  async function start(o: Parameters<Ctx["start"]>[0]) {
    if (active.current) return;
    active.current = true;
    stop.current = false;
    let halted: string | null = null;
    let [done, failed] = [0, 0];
    let inARow: string[] = [];
    setRun({ providerName: o.providerName, active: true, halted: null });
    for (let next; !stop.current && !halted && (next = list.current.find((i) => i.state === "waiting")); ) {
      const { path } = next;
      patch(path, { state: "running", error: null, prog: { pct: 0, stage: "read", label: "Reading file", detail: null } });
      try {
        const t = await api.transcribe(path, o.provider, o.settings, o.useCache, next.duration ?? null, (prog) => patch(path, { prog }), JOB);
        patch(path, { state: "done", prog: null, duration: t.duration || next.duration, result: { id: t.id, cached: t.cached, speakers: t.speakers.length, words: t.words.length || t.plain.split(/\s+/).length } });
        done++;
        inARow = [];
      } catch (e) {
        const error = String(e);
        if (stop.current) {
          patch(path, { state: "waiting", prog: null });
          break;
        }
        patch(path, { state: "failed", prog: null, error });
        failed++;
        // A file that can't be opened says nothing about the next one.
        if (!/^(Can't read|The file is empty)/.test(error)) inARow.push(path);
        // Every other file would fail the same way.
        const all = /API key|out of credit/.test(error);
        if (all || inARow.length >= GIVE_UP) {
          halted = error;
          // Not these files' fault, so they go back in line.
          const back = all ? [path] : inARow;
          change((l) => l.map((i) => (back.includes(i.path) ? reset(i) : i)));
        }
      }
    }
    active.current = false;
    setStopping(false);
    setRun({ providerName: o.providerName, active: false, halted });
    if (halted) toast("Stopped before the end", "bad");
    else if (stop.current) toast("Stopped. The rest are still in the list");
    else if (failed) toast(`${done} transcribed, ${failed} failed`, "bad");
    else toast(done === 1 ? "File transcribed" : `All ${done} files transcribed`, "good");
  }

  const ctx: Ctx = {
    items,
    run,
    stopping,
    add,
    remove: (path) => change((all) => all.filter((i) => i.path !== path || i.state === "running")),
    room: roomIn(items),
    retry: (path) => {
      if (!roomIn(list.current)) return toast(`${MAX_FILES} files are already in line. Try again once one is done`, "bad");
      change((all) => all.map((i) => (i.path === path ? reset(i) : i)));
    },
    clear: () => {
      if (active.current) return;
      change(() => []);
      setRun(null);
    },
    start,
    stop: () => {
      stop.current = true;
      setStopping(true);
      void api.cancel(JOB);
    },
  };
  return <QueueCtx.Provider value={ctx}>{children}</QueueCtx.Provider>;
}

const inLine = (i: QueueItem) => i.state === "waiting" || i.state === "running";
const roomIn = (all: QueueItem[]) => Math.max(0, MAX_FILES - all.filter(inLine).length);

const reset = (f: FileInfo & { duration?: number | null }): QueueItem => ({ name: f.name, path: f.path, size: f.size, ext: f.ext, duration: f.duration, state: "waiting", prog: null, error: null, result: null });

export function useQueue() {
  const c = useContext(QueueCtx);
  if (!c) throw new Error("useQueue outside provider");
  return c;
}

/** How far along the whole list is. */
export function useTotals() {
  const { items } = useQueue();
  return useMemo(() => {
    const count = (s: QueueItem["state"]) => items.filter((i) => i.state === s).length;
    const running = items.find((i) => i.state === "running");
    const [done, failed] = [count("done"), count("failed")];
    return {
      done,
      failed,
      waiting: count("waiting"),
      running,
      pct: items.length ? ((done + failed + (running?.prog?.pct ?? 0) / 100) / items.length) * 100 : 0,
      seconds: items.reduce((n, i) => n + (i.duration ?? 0), 0),
      measured: items.every((i) => i.duration !== undefined),
    };
  }, [items]);
}
