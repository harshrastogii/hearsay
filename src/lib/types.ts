export type Value = string | boolean | number | string[];
export type Settings = Record<string, Value>;

export interface Opt {
  value: Value;
  label: string;
  hint?: string;
}

export interface SettingDef {
  key: string;
  label: string;
  help: string;
  kind: "select" | "toggle" | "terms";
  group: "common" | "provider" | "connection";
  options: Opt[];
  default: Value;
}

export interface ProviderInfo {
  id: string;
  name: string;
  tagline: string;
  monogram: string;
  color: string;
  available: boolean;
  keyUrl: string;
  envVar: string;
  flow: string;
  settings: SettingDef[];
}

export interface KeyStatus {
  saved: boolean;
  source: "keychain" | "env" | null;
  hint: string | null;
}

export interface Progress {
  pct: number;
  stage: string;
  label: string;
  detail: string | null;
}

export interface CheckResult {
  ok: boolean;
  full: boolean;
  heard: string | null;
  expected: string;
  matchPct: number | null;
  latencyMs: number;
  model: string | null;
  message: string;
}

export interface Word {
  text: string;
  start: number;
  end: number;
  confidence: number | null;
  speaker: string | null;
}

export interface Segment {
  start: number;
  end: number;
  speaker: string | null;
  text: string;
  confidence: number | null;
}

export interface Transcript {
  id: string;
  provider: string;
  providerName: string;
  model: string;
  fileName: string;
  filePath: string;
  fileSize: number;
  createdAt: string;
  duration: number;
  language: string | null;
  confidence: number | null;
  speakers: string[];
  segments: Segment[];
  words: Word[];
  plain: string;
  elapsed: number;
  cached: boolean;
  settings: Settings;
  /** Names people gave the speakers: "1" → "Priya". */
  names: Record<string, string>;
  edited: boolean;
}

export interface HistoryItem {
  id: string;
  provider: string;
  providerName: string;
  model: string;
  fileName: string;
  filePath: string;
  createdAt: string;
  duration: number;
  speakers: number;
  words: number;
  confidence: number | null;
  preview: string;
}

export interface FileInfo {
  name: string;
  path: string;
  size: number;
  ext: string;
}

export interface Mic {
  id: string;
  name: string;
  default: boolean;
}

export interface RecTick {
  seconds: number;
  peak: number;
  paused: boolean;
  stopped: string | null;
}

export interface Recording {
  name: string;
  path: string;
  createdAt: string;
  duration: number;
  size: number;
}

export type NoiseLevel = "off" | "low" | "medium" | "high";

export type ExportFormat = "txt" | "speakers" | "timestamped" | "srt" | "vtt" | "json";
