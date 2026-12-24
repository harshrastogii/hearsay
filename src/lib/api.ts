import type {
  CheckResult, ExportFormat, FileInfo, HistoryItem, KeyStatus, Mic, NoiseLevel, Progress,
  ProviderInfo, Recording, RecTick, Settings, Transcript,
} from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) {
    const mock = await import("./mock");
    return mock.handle(cmd, args ?? {}) as Promise<T>;
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

async function channel<T = Progress>(onProgress: (p: T) => void) {
  if (!inTauri) return onProgress;
  const { Channel } = await import("@tauri-apps/api/core");
  const ch = new Channel<T>();
  ch.onmessage = onProgress;
  return ch;
}

const LOCKED = "keychain-locked";
/** The person chose not to let macOS ask. */
export const NOT_NOW = "Saymoth needs to open your saved API key to do this.";

let explain: ((provider: string) => Promise<void>) | null = null;
let explaining: Promise<void> | null = null;

/** Called when macOS would ask for the login password. Resolves once keys can be read. */
export function onLocked(f: (provider: string) => Promise<void>) {
  explain = f;
  return () => void (explain = null);
}

/** Do something that needs a saved key. If macOS would ask first, explain, then try again. */
async function withKey<T>(provider: string, act: () => Promise<T>): Promise<T> {
  try {
    return await act();
  } catch (e) {
    if (String(e) !== LOCKED) throw e;
    if (!explain) throw NOT_NOW;
    await (explaining ??= explain(provider).finally(() => (explaining = null)));
    return act();
  }
}

export const api = {
  providers: () => call<ProviderInfo[]>("providers"),
  keyStatus: () => call<Record<string, KeyStatus>>("key_status"),
  saveKey: (provider: string, key: string) => withKey(provider, () => call<KeyStatus>("save_key", { provider, key })),
  saveKeyFile: (provider: string, path: string) => withKey(provider, () => call<KeyStatus>("save_key_file", { provider, path })),
  importEnvKey: (provider: string) => withKey(provider, () => call<KeyStatus>("import_env_key", { provider })),
  deleteKey: (provider: string) => withKey(provider, () => call<KeyStatus>("delete_key", { provider })),
  /** Lets macOS ask for the login password, if it needs to. */
  unlockKeys: (provider: string) => call<KeyStatus>("unlock_keys", { provider }),
  async checkProvider(provider: string, settings: Settings, full: boolean, onProgress: (p: Progress) => void) {
    return withKey(provider, async () => call<CheckResult>("check_provider", { provider, settings, full, onProgress: await channel(onProgress) }));
  },
  /** The recordings among these files and folders, and the names of any others. */
  audioFiles: (paths: string[]) => call<{ files: FileInfo[]; skipped: string[] }>("audio_files", { paths }),
  async transcribe(
    path: string, provider: string, settings: Settings, useCache: boolean,
    durationHint: number | null, onProgress: (p: Progress) => void, job = "main",
  ) {
    return withKey(provider, async () =>
      call<Transcript>("transcribe", { path, provider, settings, useCache, durationHint, job, onProgress: await channel(onProgress) }),
    );
  },
  cancel: (job = "main") => call<void>("cancel", { job }),
  /** Change what a line says. `was` is the line as it was on screen. */
  editLine: (id: string, line: number, was: string, text: string) => call<Transcript>("edit_line", { id, line, was, text }),
  nameSpeaker: (id: string, speakers: string[], name: string) => call<Transcript>("name_speaker", { id, speakers, name }),
  undoEdit: (id: string) => call<Transcript>("undo_edit", { id }),
  history: () => call<HistoryItem[]>("history"),
  loadTranscript: (id: string) => call<Transcript>("load_transcript", { id }),
  deleteTranscript: (id: string) => call<void>("delete_transcript", { id }),
  renderExport: (id: string, format: ExportFormat) => call<string>("render_export", { id, format }),
  saveExport: (id: string, format: ExportFormat, dest: string) => call<void>("save_export", { id, format, dest }),
  /** Save several into a folder. Returns how many were saved. */
  saveExports: (ids: string[], format: ExportFormat, suffix: string, folder: string) => call<number>("save_exports", { ids, format, suffix, folder }),

  microphones: () => call<Mic[]>("microphones"),
  micAccess: (ask: boolean) => call<"granted" | "ask" | "denied">("mic_access", { ask }),
  startRecording: async (mic: string | null, onTick: (t: RecTick) => void) => call<void>("start_recording", { mic, onTick: await channel(onTick) }),
  pauseRecording: (paused: boolean) => call<void>("pause_recording", { paused }),
  stopRecording: (keep: boolean) => call<Recording | null>("stop_recording", { keep }),
  recordings: () => call<Recording[]>("recordings"),
  recoverRecordings: () => call<Recording[]>("recover_recordings"),
  waveform: (name: string, bars: number) => call<number[]>("waveform", { name, bars }),
  /** Path of the chosen version. "off" without evening is the original itself. */
  cleanRecording: async (name: string, level: NoiseLevel, even: boolean, onProgress: (p: number) => void) =>
    call<string>("clean_recording", { name, level, even, onProgress: await channel(onProgress) }),
  renameRecording: (name: string, to: string) => call<Recording>("rename_recording", { name, to }),
  deleteRecording: (name: string) => call<void>("delete_recording", { name }),
  saveRecording: (path: string, dest: string) => call<void>("save_recording", { path, dest }),
};

/** Ask the OS for audio files. */
export async function pickAudio(): Promise<string[]> {
  if (!inTauri) return ["Team sync – 12 Dec.m4a", "Interview 2 – Margaret.mp3", "Interview 10 – Tomasz.mp3", "Council meeting.wav", "Broken file.m4a"].map((n) => `/Users/you/Recordings/${n}`);
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({
    multiple: true,
    filters: [{ name: "Audio & video", extensions: ["m4a", "mp3", "wav", "flac", "ogg", "oga", "opus", "webm", "mp4", "aac", "mov", "wma", "aiff", "aif"] }],
  });
  return p ?? [];
}

export async function pickFolder(): Promise<string | null> {
  if (!inTauri) return "/Users/you/Documents/Transcripts";
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({ directory: true, multiple: false });
}

export async function pickJson(): Promise<string | null> {
  if (!inTauri) return "/Users/you/Downloads/my-project-1234.json";
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({ multiple: false, filters: [{ name: "Service account key", extensions: ["json"] }] });
  return typeof p === "string" ? p : null;
}

export async function pickSavePath(defaultName: string, ext: string): Promise<string | null> {
  if (!inTauri) return `/Users/you/Downloads/${defaultName}`;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath: defaultName, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}

export async function openUrl(url: string) {
  if (!inTauri) return void window.open(url, "_blank");
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

/** Show a file in Finder or the file manager. */
export async function reveal(path: string) {
  if (!inTauri) return;
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  await revealItemInDir(path);
}

/** Open the system's page for microphone permissions. */
export const openMicSettings = () =>
  openUrl(/Windows/i.test(navigator.userAgent) ? "ms-settings:privacy-microphone" : "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone");

export async function audioSrc(path: string): Promise<string | null> {
  if (!inTauri) return path.includes("/recordings/") ? (await import("./mock")).demoAudio(path) : null;
  const { convertFileSrc } = await import("@tauri-apps/api/core");
  return convertFileSrc(path);
}

/** Subscribe to files dropped on the window. Returns an unsubscribe fn. */
export async function onFileDrop(handlers: {
  over: (inside: boolean) => void;
  drop: (paths: string[]) => void;
}): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "enter" || p.type === "over") handlers.over(true);
    else if (p.type === "leave") handlers.over(false);
    else if (p.type === "drop") {
      handlers.over(false);
      handlers.drop(p.paths);
    }
  });
}
