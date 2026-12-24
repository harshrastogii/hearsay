// Browser-only preview backend (used when the page isn't running inside the
// desktop app). Simulates the Rust commands so the UI can be designed and
// reviewed in a normal browser. Never used in the built app.
import type { HistoryItem, Mic, Progress, ProviderInfo, Recording, RecTick, Segment, Transcript, Word } from "./types";

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const keys: Record<string, boolean> = { deepgram: true, speechmatics: true, assemblyai: true, gladia: false, elevenlabs: false, groq: false, azure: false, google: false };
const store: Record<string, Transcript> = {};
const jobs: Record<string, object> = {};

const common = (langs: [string, string][], def: string) => [
  { key: "language", label: "Language", help: "Spoken language.", kind: "select", group: "common", options: langs.map(([value, label]) => ({ value, label })), default: def },
  { key: "diarize", label: "Speaker labels", help: "Work out who is speaking.", kind: "toggle", group: "common", options: [], default: true },
  { key: "keyterms", label: "Custom words", help: "Names, places or acronyms to get right.", kind: "terms", group: "common", options: [], default: [] },
];

const providers: ProviderInfo[] = [
  {
    id: "deepgram", name: "Deepgram", tagline: "Fastest results, great English accuracy", monogram: "Dg", color: "#13EF93", available: true,
    keyUrl: "https://console.deepgram.com/", envVar: "DEEPGRAM_API_KEY", flow: "Sends the file and waits for the answer",
    settings: [
      ...common([["en-AU", "English (Australia)"], ["en-US", "English (US)"], ["en-GB", "English (UK)"], ["hi", "Hindi"], ["auto", "Auto-detect"]], "en-AU"),
      { key: "model", label: "Model", help: "Nova-3 is the most accurate.", kind: "select", group: "provider", options: [{ value: "nova-3", label: "Nova-3", hint: "Best accuracy" }, { value: "nova-2", label: "Nova-2" }, { value: "whisper", label: "Whisper (hosted)", hint: "No speaker labels" }], default: "nova-3" },
      { key: "smart_format", label: "Smart formatting", help: "Punctuation, dates, numbers.", kind: "toggle", group: "provider", options: [], default: true },
      { key: "filler_words", label: "Keep filler words", help: "Include “um” and “uh”.", kind: "toggle", group: "provider", options: [], default: false },
    ],
  },
  {
    id: "speechmatics", name: "Speechmatics", tagline: "Strong on accents and many languages", monogram: "Sm", color: "#3B5BFD", available: true,
    keyUrl: "https://portal.speechmatics.com/settings/api-keys", envVar: "SPEECHMATICS_API_KEY", flow: "Starts a job and checks back until it's done",
    settings: [
      ...common([["en", "English"], ["hi", "Hindi"], ["es", "Spanish"], ["auto", "Auto-detect"]], "en"),
      { key: "region", label: "Region", help: "Where audio is processed.", kind: "select", group: "connection", options: [{ value: "eu1", label: "Europe (EU1)" }, { value: "us1", label: "United States (US1)" }, { value: "au1", label: "Australia (AU1)" }], default: "eu1" },
      { key: "operating_point", label: "Accuracy", help: "Enhanced is more accurate.", kind: "select", group: "provider", options: [{ value: "enhanced", label: "Enhanced", hint: "Most accurate" }, { value: "standard", label: "Standard", hint: "Faster, cheaper" }], default: "enhanced" },
      { key: "enable_entities", label: "Smart formatting", help: "Written-form numbers.", kind: "toggle", group: "provider", options: [], default: true },
    ],
  },
  {
    id: "assemblyai", name: "AssemblyAI", tagline: "Accurate, with prompting and many languages", monogram: "Ai", color: "#2545D3", available: true,
    keyUrl: "https://www.assemblyai.com/dashboard/api-keys", envVar: "ASSEMBLYAI_API_KEY", flow: "Uploads the file, then checks back until it's done",
    settings: [
      ...common([["en_au", "English (Australia)"], ["en_us", "English (US)"], ["auto", "Auto-detect"]], "en_au"),
      { key: "speech_model", label: "Model", help: "STT 3.7 is recommended.", kind: "select", group: "provider", options: [{ value: "assemblyai-stt-3-7", label: "STT 3.7", hint: "Recommended" }, { value: "universal-2", label: "Universal-2" }], default: "assemblyai-stt-3-7" },
      { key: "speakers_expected", label: "Number of speakers", help: "If you know it.", kind: "select", group: "provider", options: [{ value: "auto", label: "Work it out" }, { value: "2", label: "2" }, { value: "3", label: "3" }], default: "auto" },
    ],
  },
  {
    id: "gladia", name: "Gladia", tagline: "Fast, multilingual, code-switching", monogram: "G", color: "#6D5DF6", available: true,
    keyUrl: "https://app.gladia.io/apikeys", envVar: "GLADIA_API_KEY", flow: "Uploads the file, then checks back until it's done",
    settings: [
      ...common([["en", "English"], ["hi", "Hindi"], ["auto", "Auto-detect"], ["switch", "Mixed languages"]], "en"),
      { key: "model", label: "Model", help: "Solaria-1 handles any language.", kind: "select", group: "provider", options: [{ value: "solaria-1", label: "Solaria-1", hint: "Default" }, { value: "solaria-3", label: "Solaria-3", hint: "Newest, 5 languages" }], default: "solaria-1" },
    ],
  },
  {
    id: "elevenlabs", name: "ElevenLabs Scribe", tagline: "Speaker labels and audio events like (laughter)", monogram: "11", color: "#111111", available: true,
    keyUrl: "https://elevenlabs.io/app/settings/api-keys", envVar: "ELEVENLABS_API_KEY", flow: "Sends the file and waits for the answer",
    settings: [
      ...common([["auto", "Auto-detect"], ["en", "English"], ["hi", "Hindi"]], "en"),
      { key: "model_id", label: "Model", help: "Scribe v3 is the newest.", kind: "select", group: "provider", options: [{ value: "scribe_v3", label: "Scribe v3", hint: "Newest" }, { value: "scribe_v2", label: "Scribe v2" }], default: "scribe_v3" },
      { key: "tag_audio_events", label: "Tag sounds", help: "Mark (laughter), (applause).", kind: "toggle", group: "provider", options: [], default: false },
    ],
  },
  {
    id: "groq", name: "Groq", tagline: "Whisper large-v3, very fast, no speaker labels", monogram: "Gq", color: "#F55036", available: true,
    keyUrl: "https://console.groq.com/keys", envVar: "GROQ_API_KEY", flow: "Sends the file and waits; big files are compressed first",
    settings: [
      ...common([["en", "English"], ["hi", "Hindi"], ["auto", "Auto-detect"]], "en").filter((d) => d.key !== "diarize"),
      { key: "model", label: "Model", help: "Turbo is faster.", kind: "select", group: "provider", options: [{ value: "whisper-large-v3", label: "Whisper large-v3", hint: "Most accurate" }, { value: "whisper-large-v3-turbo", label: "Whisper large-v3 Turbo", hint: "Faster" }], default: "whisper-large-v3" },
    ],
  },
  {
    id: "azure", name: "Azure AI Speech", tagline: "Microsoft's fast transcription, many languages", monogram: "Az", color: "#0A7CD6", available: true,
    keyUrl: "https://portal.azure.com", envVar: "AZURE_SPEECH_KEY", flow: "Sends the file and waits for the answer",
    settings: [
      ...common([["en-AU", "English (Australia)"], ["en-US", "English (US)"], ["auto", "Auto-detect"]], "en-AU"),
      { key: "region", label: "Region", help: "Must match the region of your Speech resource in Azure.", kind: "select", group: "connection", options: [{ value: "eastus", label: "East US" }, { value: "australiaeast", label: "Australia East" }, { value: "westeurope", label: "West Europe" }], default: "eastus" },
      { key: "model", label: "Model", help: "Enhanced uses Azure's LLM speech model.", kind: "select", group: "provider", options: [{ value: "standard", label: "Standard", hint: "Fast transcription" }, { value: "llm", label: "Enhanced (LLM)", hint: "Higher accuracy" }], default: "standard" },
    ],
  },
  {
    id: "google", name: "Google Cloud STT", tagline: "Google's speech models; API key or service account", monogram: "Go", color: "#1A73E8", available: true,
    keyUrl: "https://console.cloud.google.com", envVar: "GOOGLE_SPEECH_API_KEY", flow: "Converts the audio, sends it, then checks back until it's done",
    settings: [
      ...common([["en-AU", "English (Australia)"], ["en-US", "English (US)"], ["hi-IN", "Hindi"]], "en-AU"),
      { key: "model", label: "Model", help: "Latest long suits meetings and recordings.", kind: "select", group: "provider", options: [{ value: "latest_long", label: "Latest long", hint: "Recordings, meetings" }, { value: "video", label: "Video", hint: "Premium, many speakers" }], default: "latest_long" },
    ],
  },
] as ProviderInfo[];

const LINES: [string, string][] = [
  ["1", "Okay, let's get started. Thanks everyone for joining the creek planning call this morning."],
  ["2", "Happy to be here. I've pulled together the numbers from the last three working bees."],
  ["1", "Great. Before we dive in, can we confirm the date for the creek restoration day?"],
  ["3", "We pencilled in Saturday the fourteenth, but the council permit only came through yesterday."],
  ["2", "That still works. We had forty-two volunteers last time, and I expect a few more now the weather's warmer."],
  ["1", "Good. Do we have enough tube stock for the planting?"],
  ["3", "Around eight hundred plants from the nursery, mostly lomandra and river red gums."],
  ["2", "I'd like us to also set aside time for the weed survey along the northern bank."],
  ["1", "Agreed. Let's split into two teams: planting in the morning, survey after lunch."],
  ["3", "I can lead the survey team. I'll bring the GPS units and the data sheets."],
  ["2", "And I'll sort the barbecue and the safety briefing."],
  ["1", "Perfect. Action items then: permit copy to everyone, volunteer roster by Wednesday, and a reminder email on Friday."],
];

export function demoTranscript() {
  const t = mockTranscript("/Users/you/Recordings/Creek planning call.m4a", "deepgram");
  return (store[t.id] = t);
}

// ------------------------------------------------------- fixing by hand

const undo: { t: Transcript }[] = [];

/** Close to the real thing, except a fix to a line restarts its timings. */
function mockEdit(id: string, change: (t: Transcript) => Transcript): Transcript {
  undo.push({ t: store[id] });
  return (store[id] = { ...change(store[id]), edited: true });
}

function mockLine(t: Transcript, line: number, text: string): Transcript {
  const s = t.segments[line];
  const now = text.split(/\s+/).filter(Boolean);
  const step = (s.end - s.start) / Math.max(1, now.length);
  const words = [
    ...t.words.filter((w) => w.start < s.start - 0.01),
    ...now.map<Word>((w, i) => ({ text: w, start: s.start + i * step, end: s.start + (i + 1) * step, confidence: null, speaker: s.speaker })),
    ...t.words.filter((w) => w.start >= s.end),
  ];
  const segments = t.segments.map((x, i) => (i === line ? { ...x, text: now.join(" ") } : x)).filter((x) => x.text);
  return { ...t, words, segments, plain: segments.map((x) => x.text).join("\n\n") };
}

function mockTranscript(path: string, provider: string): Transcript {
  const words: Word[] = [];
  const segments: Segment[] = [];
  let t = 0.6;
  for (const [sp, text] of LINES) {
    const start = t;
    for (const w of text.split(" ")) {
      const d = 0.22 + Math.random() * 0.25;
      words.push({ text: w, start: t, end: t + d, confidence: 0.86 + Math.random() * 0.14, speaker: sp });
      t += d + 0.04;
    }
    segments.push({ start, end: t, speaker: sp, text, confidence: 0.9 + Math.random() * 0.09 });
    t += 0.5 + Math.random() * 1.4;
  }
  const p = providers.find((x) => x.id === provider)!;
  const name = path.split("/").pop()!;
  return {
    id: Math.random().toString(16).slice(2, 18).padEnd(16, "0"),
    provider, providerName: p.name, model: provider === "deepgram" ? "Nova-3" : provider === "speechmatics" ? "Enhanced" : "STT 3.7",
    fileName: name, filePath: path, fileSize: 18_400_000, createdAt: new Date().toISOString(),
    duration: t + 1, language: "en-AU", confidence: 0.947, speakers: ["1", "2", "3"], segments, words,
    plain: LINES.map((l) => l[1]).join("\n\n"), elapsed: 3.4, cached: false, settings: {}, names: {}, edited: false,
  };
}

// ------------------------------------------------- recording (made-up sound)

const DIR = "/Users/you/Library/recordings/";
const mics: Mic[] = [
  { id: "builtin", name: "MacBook Pro Microphone", default: true },
  { id: "usb", name: "USB Microphone", default: false },
];
const rec = (name: string, duration: number, daysAgo: number): Recording => ({
  name, path: `${DIR}${name}.wav`, duration, size: Math.round(duration * 96_000) + 44, createdAt: new Date(Date.now() - daysAgo * 86400_000).toISOString(),
});
let recs: Recording[] = [rec("Creek planning notes", 24, 0.05), rec("Interview with Margaret", 1284, 1.1), rec("Ideas on the drive home", 163, 2.2)];
let live: { t: number; paused: boolean; timer: ReturnType<typeof setInterval> } | null = null;
let cleaning = 0;

/** Looks like talking: phrases with gaps between them. */
const talk = (t: number) => Math.max(0, Math.sin(t * 1.1) + 0.45) * (0.35 + 0.65 * Math.abs(Math.sin(t * 7.3) * Math.sin(t * 3.1))) * 0.55;

/** A short tone with hiss, or without it for the cleaned version, to try the player with. */
export function demoAudio(path: string): string {
  const [rate, secs] = [16_000, 24];
  const b = new DataView(new ArrayBuffer(44 + rate * secs * 2));
  const text = (at: number, s: string) => [...s].forEach((c, i) => b.setUint8(at + i, c.charCodeAt(0)));
  text(0, "RIFF"); b.setUint32(4, b.byteLength - 8, true); text(8, "WAVEfmt "); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true);
  b.setUint32(24, rate, true); b.setUint32(28, rate * 2, true); b.setUint16(32, 2, true); b.setUint16(34, 16, true); text(36, "data"); b.setUint32(40, rate * secs * 2, true);
  const hiss = path.includes("/cleaned/") ? 0 : 0.03;
  for (let i = 0; i < rate * secs; i++) b.setInt16(44 + i * 2, (Math.sin((i / rate) * 1382) * talk(i / rate) * 0.3 + (Math.random() - 0.5) * hiss) * 32767, true);
  return URL.createObjectURL(new Blob([b.buffer], { type: "audio/wav" }));
}

type Emit = (p: Progress) => void;

async function run(emit: Emit, steps: [string, string, number, number][]) {
  let from = 0;
  for (const [stage, label, to, ms] of steps) {
    const n = Math.max(1, Math.round(ms / 120));
    for (let i = 1; i <= n; i++) {
      emit({ stage, label, pct: from + ((to - from) * i) / n, detail: null });
      await sleep(120);
    }
    from = to;
  }
}

// ?locked shows what happens when macOS wants the login password; add &deny for a no.
const query = (name: string) => new URLSearchParams(window.location.search).has(name);
let locked = query("locked");

export async function handle(cmd: string, a: Record<string, any>): Promise<unknown> {
  if (locked && ["save_key", "delete_key", "check_provider", "transcribe"].includes(cmd)) throw "keychain-locked";
  switch (cmd) {
    case "providers": return providers;
    case "key_status":
      return Object.fromEntries(Object.entries(keys).map(([k, v]) => [k, v ? { saved: true, source: k === "deepgram" ? "env" : "keychain", hint: locked ? null : "••••••••a91f" } : { saved: false, source: null, hint: null }]));
    case "unlock_keys": await sleep(1500); if (query("deny")) throw "macOS didn't let Saymoth read your saved API key."; locked = false; return { saved: true, source: "keychain", hint: "••••••••a91f" };
    case "save_key": keys[a.provider] = true; await sleep(300); return { saved: true, source: "keychain", hint: "••••••••" + String(a.key).slice(-4) };
    case "save_key_file": keys[a.provider] = true; await sleep(300); return { saved: true, source: "keychain", hint: "Service account · saymoth" };
    case "import_env_key": keys[a.provider] = true; return { saved: true, source: "keychain", hint: "••••••••a91f" };
    case "delete_key": keys[a.provider] = false; return { saved: false, source: null, hint: null };
    case "check_provider": {
      const emit = a.onProgress as Emit;
      if (!keys[a.provider]) throw "No API key saved for this provider yet.";
      await run(emit, [
        ["key", "API key found", 12, 400], ["reach", "Reaching " + providers.find((p) => p.id === a.provider)!.name, 38, 700],
        ["auth", "Key accepted", 40, 200],
        ...(a.full ? [["upload", "Sending a 5-second test clip", 60, 700], ["process", "Transcribing", 92, 1600], ["verify", "Checking what it heard", 96, 400]] as [string, string, number, number][] : []),
      ]);
      emit({ stage: "done", label: "Model is working", pct: 100, detail: null });
      return { ok: true, full: a.full, heard: a.full ? "Testing. One, two, three. The quick brown fox jumps over the lazy dog." : null, expected: "", matchPct: a.full ? 100 : null, latencyMs: 3120, model: "Nova-3", message: "Transcribed the test clip correctly." };
    }
    case "audio_files": return { files: a.paths.map((path: string) => ({ name: path.split("/").pop(), path, size: 9_000_000 + path.length * 310_000, ext: path.split(".").pop() })), skipped: [] };
    case "transcribe": {
      const token = {};
      jobs[a.job] = token;
      const emit = (p: Progress) => {
        if (jobs[a.job] !== token) throw "Cancelled.";
        a.onProgress(p);
      };
      emit({ stage: "read", label: "Reading file", pct: 2, detail: null });
      await sleep(300);
      if (a.path.includes("Broken")) throw "Deepgram error 400: the audio in this file can't be read.";
      if (new URLSearchParams(window.location.search).get("key") === "bad") throw "Deepgram rejected the API key (401)."; // ?key=bad
      for (let i = 0; i <= 20; i++) {
        emit({ stage: "upload", label: "Uploading audio", pct: 5 + (50 * i) / 20, detail: `${((18.4 * i) / 20).toFixed(1)} of 18.4 MB` });
        await sleep(90);
      }
      for (let i = 0; i < 24; i++) {
        emit({ stage: "process", label: "Transcribing", pct: 55 + 40 * (1 - Math.exp(-i / 8)), detail: `${Math.round(i / 4)}s` });
        await sleep(120);
      }
      emit({ stage: "save", label: "Saving to history", pct: 97, detail: null });
      await sleep(200);
      const t = mockTranscript(a.path, a.provider);
      store[t.id] = t;
      emit({ stage: "done", label: "Done", pct: 100, detail: null });
      return t;
    }
    case "cancel": delete jobs[a.job]; return;
    case "edit_line":
      await sleep(30);
      if (store[a.id].segments[a.line]?.text !== a.was) throw "This line has changed since you opened it. Try again.";
      if (!a.text.trim() && store[a.id].segments.length === 1) throw "This is the only line, so it can't be left empty.";
      return mockEdit(a.id, (t) => mockLine(t, a.line, a.text));
    case "name_speaker":
      await sleep(30);
      return mockEdit(a.id, (t) => ({ ...t, names: Object.fromEntries([...Object.entries(t.names).filter(([k]) => !a.speakers.includes(k)), ...(a.name ? a.speakers.map((s: string) => [s, a.name]) : [])]) }));
    case "undo_edit": {
      const last = undo.pop();
      if (!last) throw "There's nothing left to undo.";
      return (store[a.id] = last.t);
    }
    case "history": {
      if (Object.keys(store).length === 0) {
        for (const [i, prov] of ["deepgram", "speechmatics", "assemblyai", "deepgram"].entries()) {
          const t = mockTranscript(["/x/Creek planning call.m4a", "/x/Interview – Margaret.mp3", "/x/Council meeting 03.wav", "/x/Voice memo 118.m4a"][i], prov);
          t.createdAt = new Date(Date.now() - i * 86400_000 * 1.7).toISOString();
          store[t.id] = t;
        }
      }
      return Object.values(store)
        .sort((x, y) => y.createdAt.localeCompare(x.createdAt))
        .map<HistoryItem>((t) => ({ id: t.id, provider: t.provider, providerName: t.providerName, model: t.model, fileName: t.fileName, filePath: t.filePath, createdAt: t.createdAt, duration: t.duration, speakers: t.speakers.length, words: t.words.length, confidence: t.confidence, preview: t.plain.slice(0, 160) }));
    }
    case "load_transcript": return { ...store[a.id], cached: true };
    case "delete_transcript": delete store[a.id]; return;
    case "render_export": return store[a.id]?.plain ?? "";
    case "save_export": await sleep(200); return;
    case "save_exports": await sleep(300); return a.ids.length;
    case "microphones": return mics;
    case "mic_access": {
      await sleep(200);
      return new URLSearchParams(window.location.search).get("mic") === "denied" ? "denied" : "granted"; // ?mic=denied
    }
    case "start_recording": {
      const s = { t: 0, paused: false, timer: 0 as unknown as ReturnType<typeof setInterval> };
      s.timer = setInterval(() => {
        if (!s.paused) s.t += 0.04;
        const lost = new URLSearchParams(window.location.search).get("mic") === "lost" && s.t > 3; // ?mic=lost
        (a.onTick as (t: RecTick) => void)({ seconds: s.t, peak: s.paused ? 0 : talk(s.t) + Math.random() * 0.02, paused: s.paused, stopped: lost ? "The microphone was disconnected." : null });
      }, 40);
      live = s;
      return;
    }
    case "pause_recording": if (live) live.paused = a.paused; return;
    case "stop_recording": {
      if (!live) throw "Nothing is being recorded.";
      clearInterval(live.timer);
      const r = rec("Recording 2026-12-23 at 10.15.32", live.t, 0);
      live = null;
      await sleep(150);
      if (!a.keep) return null;
      recs = [r, ...recs];
      return r;
    }
    case "recordings": return recs;
    case "recover_recordings": return [];
    case "waveform": return Array.from({ length: a.bars }, (_, i) => talk((i / a.bars) * 24) + 0.01);
    case "clean_recording": {
      if (a.level === "off" && !a.even) return `${DIR}${a.name}.wav`;
      const mine = ++cleaning;
      for (let i = 0; i <= 12; i++) {
        if (cleaning !== mine) throw "Cancelled.";
        a.onProgress(i / 12);
        await sleep(70);
      }
      return `${DIR}cleaned/${a.name} (noise reduction ${a.level}).wav`;
    }
    case "rename_recording": {
      const r = { ...recs.find((x) => x.name === a.name)!, name: a.to, path: `${DIR}${a.to}.wav` };
      recs = recs.map((x) => (x.name === a.name ? r : x));
      return r;
    }
    case "delete_recording": recs = recs.filter((x) => x.name !== a.name); return;
    case "save_recording": await sleep(200); return;
  }
  throw `mock: unknown command ${cmd}`;
}
