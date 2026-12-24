import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type Dispatch, type ReactNode, type SetStateAction } from "react";
import { api, inTauri } from "./api";
import type { CheckResult, KeyStatus, ProviderInfo, Settings, Transcript } from "./types";

export type Page = "transcribe" | "record" | "history" | "providers";

export interface LastCheck {
  ok: boolean;
  at: string;
  latencyMs: number;
  full: boolean;
}

export interface Preset {
  name: string;
  provider: string;
  settings: Settings;
}

export interface Toast {
  id: number;
  text: string;
  tone?: "good" | "bad" | "neutral";
}

const load = <T,>(k: string, d: T): T => {
  try {
    const v = localStorage.getItem(k);
    return v ? (JSON.parse(v) as T) : d;
  } catch {
    return d;
  }
};
const save = (k: string, v: unknown) => localStorage.setItem(k, JSON.stringify(v));

interface Ctx {
  page: Page;
  go: (p: Page) => void;
  providers: ProviderInfo[];
  available: ProviderInfo[];
  keys: Record<string, KeyStatus>;
  setKey: (id: string, s: KeyStatus) => void;
  refreshKeys: () => Promise<void>;
  providerId: string;
  setProviderId: (id: string) => void;
  provider: ProviderInfo | undefined;
  settingsFor: (id: string) => Settings;
  setSetting: (id: string, key: string, value: Settings[string]) => void;
  replaceSettings: (id: string, s: Settings) => void;
  checks: Record<string, LastCheck>;
  recordCheck: (id: string, r: CheckResult) => void;
  presets: Preset[];
  savePreset: (p: Preset) => void;
  deletePreset: (name: string) => void;
  transcript: Transcript | null;
  setTranscript: Dispatch<SetStateAction<Transcript | null>>;
  /** Open the Transcribe page with this file ready to go. */
  transcribeFile: (path: string) => void;
  /** The file handed over. Taking it clears it; peeking leaves it. */
  takeFile: (peek?: boolean) => string | null;
  toasts: Toast[];
  toast: (text: string, tone?: Toast["tone"]) => void;
  sidebarCollapsed: boolean;
  setSidebarCollapsed: (v: boolean) => void;
}

const AppCtx = createContext<Ctx | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [page, setPage] = useState<Page>("transcribe");
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [keys, setKeys] = useState<Record<string, KeyStatus>>({});
  const [providerId, setProviderIdRaw] = useState<string>(() => load("provider", "deepgram"));
  const [settings, setSettings] = useState<Record<string, Settings>>(() => load("settings", {}));
  const [checks, setChecks] = useState<Record<string, LastCheck>>(() => load("checks", {}));
  const [presets, setPresets] = useState<Preset[]>(() => load("presets", []));
  const [transcript, setTranscript] = useState<Transcript | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [sidebarCollapsed, setSidebarCollapsedRaw] = useState<boolean>(() => load("sidebar", false));

  const handedOver = useRef<string | null>(null);

  const refreshKeys = useCallback(async () => setKeys(await api.keyStatus()), []);

  useEffect(() => {
    api.providers().then(setProviders);
    refreshKeys();
  }, [refreshKeys]);

  // Browser preview only: ?demo=results | providers | history opens that
  // screen filled with sample data (used for the README screenshots).
  useEffect(() => {
    if (inTauri || providers.length === 0) return;
    const demo = new URLSearchParams(window.location.search).get("demo");
    if (!demo) return;
    const at = new Date().toISOString();
    setChecks(Object.fromEntries(["deepgram", "speechmatics", "assemblyai"].map((id) => [id, { ok: true, at, latencyMs: 3600, full: true }])));
    if (demo === "results") import("./mock").then((m) => setTranscript(m.demoTranscript()));
    setPage(demo === "results" ? "transcribe" : (demo as Page));
  }, [providers.length]);

  const available = useMemo(() => providers.filter((p) => p.available), [providers]);
  const provider = providers.find((p) => p.id === providerId) ?? available[0];

  const settingsFor = useCallback(
    (id: string) => {
      const p = providers.find((x) => x.id === id);
      const base: Settings = {};
      p?.settings.forEach((d) => (base[d.key] = d.default));
      return { ...base, ...(settings[id] ?? {}) };
    },
    [providers, settings],
  );

  const ctx: Ctx = {
    page,
    go: setPage,
    providers,
    available,
    keys,
    setKey: (id, s) => setKeys((k) => ({ ...k, [id]: s })),
    refreshKeys,
    providerId: provider?.id ?? providerId,
    setProviderId: (id) => {
      setProviderIdRaw(id);
      save("provider", id);
    },
    provider,
    settingsFor,
    setSetting: (id, key, value) =>
      setSettings((all) => {
        const next = { ...all, [id]: { ...(all[id] ?? {}), [key]: value } };
        save("settings", next);
        return next;
      }),
    replaceSettings: (id, s) =>
      setSettings((all) => {
        const next = { ...all, [id]: s };
        save("settings", next);
        return next;
      }),
    checks,
    recordCheck: (id, r) =>
      setChecks((c) => {
        const next = { ...c, [id]: { ok: r.ok, at: new Date().toISOString(), latencyMs: r.latencyMs, full: r.full } };
        save("checks", next);
        return next;
      }),
    presets,
    savePreset: (p) =>
      setPresets((all) => {
        const next = [...all.filter((x) => x.name !== p.name), p];
        save("presets", next);
        return next;
      }),
    deletePreset: (name) =>
      setPresets((all) => {
        const next = all.filter((x) => x.name !== name);
        save("presets", next);
        return next;
      }),
    transcript,
    setTranscript,
    transcribeFile: (path) => {
      handedOver.current = path;
      setPage("transcribe");
    },
    takeFile: (peek) => {
      const path = handedOver.current;
      if (!peek) handedOver.current = null;
      return path;
    },
    toasts,
    toast: (text, tone = "neutral") => {
      const id = Date.now() + Math.random();
      setToasts((t) => [...t.slice(-2), { id, text, tone }]);
      setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 2600);
    },
    sidebarCollapsed,
    setSidebarCollapsed: (v) => {
      setSidebarCollapsedRaw(v);
      save("sidebar", v);
    },
  };

  return <AppCtx.Provider value={ctx}>{children}</AppCtx.Provider>;
}

export function useApp() {
  const c = useContext(AppCtx);
  if (!c) throw new Error("useApp outside provider");
  return c;
}

/** "Working", "Key saved", "No key", "Failed" for a provider. */
export function providerStatus(keys: Record<string, KeyStatus>, checks: Record<string, LastCheck>, id: string) {
  const k = keys[id];
  const c = checks[id];
  if (!k?.saved) return { label: "No key", tone: "warn" as const };
  if (c && !c.ok) return { label: "Check failed", tone: "bad" as const };
  if (c?.ok) return { label: "Working", tone: "good" as const };
  return { label: "Key saved", tone: "neutral" as const };
}
