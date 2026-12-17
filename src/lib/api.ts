import type {
  CheckResult, ExportFormat, FileInfo, HistoryItem, KeyStatus, Progress,
  ProviderInfo, Settings, Transcript,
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

async function channel(onProgress: (p: Progress) => void) {
  if (!inTauri) return onProgress;
  const { Channel } = await import("@tauri-apps/api/core");
  const ch = new Channel<Progress>();
  ch.onmessage = onProgress;
  return ch;
}

export const api = {
  providers: () => call<ProviderInfo[]>("providers"),
  keyStatus: () => call<Record<string, KeyStatus>>("key_status"),
  saveKey: (provider: string, key: string) => call<KeyStatus>("save_key", { provider, key }),
  saveKeyFile: (provider: string, path: string) => call<KeyStatus>("save_key_file", { provider, path }),
  importEnvKey: (provider: string) => call<KeyStatus>("import_env_key", { provider }),
  deleteKey: (provider: string) => call<KeyStatus>("delete_key", { provider }),
  async checkProvider(provider: string, settings: Settings, full: boolean, onProgress: (p: Progress) => void) {
    return call<CheckResult>("check_provider", { provider, settings, full, onProgress: await channel(onProgress) });
  },
  fileInfo: (path: string) => call<FileInfo>("file_info", { path }),
  async transcribe(
    path: string, provider: string, settings: Settings, useCache: boolean,
    durationHint: number | null, onProgress: (p: Progress) => void,
  ) {
    return call<Transcript>("transcribe", {
      path, provider, settings, useCache, durationHint, onProgress: await channel(onProgress),
    });
  },
  cancel: () => call<void>("cancel"),
  history: () => call<HistoryItem[]>("history"),
  loadTranscript: (id: string) => call<Transcript>("load_transcript", { id }),
  deleteTranscript: (id: string) => call<void>("delete_transcript", { id }),
  renderExport: (id: string, format: ExportFormat) => call<string>("render_export", { id, format }),
  saveExport: (id: string, format: ExportFormat, dest: string) => call<void>("save_export", { id, format, dest }),
};

/** Ask the OS for an audio file. */
export async function pickAudio(): Promise<string | null> {
  if (!inTauri) return "/Users/you/Recordings/Team sync – 12 Dec.m4a";
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({
    multiple: false,
    filters: [{ name: "Audio & video", extensions: ["m4a", "mp3", "wav", "flac", "ogg", "oga", "opus", "webm", "mp4", "aac", "mov", "wma", "aiff", "aif"] }],
  });
  return typeof p === "string" ? p : null;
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

export async function audioSrc(path: string): Promise<string | null> {
  if (!inTauri) return null;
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
