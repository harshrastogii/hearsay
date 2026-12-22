// Checking for and installing new versions. In the app this uses Tauri's
// updater, which downloads a release from GitHub and verifies its signature
// before installing. In the browser preview it's simulated (add ?update=1
// to the URL to see an update offered).
import { inTauri } from "./api";

export interface AvailableUpdate {
  version: string;
  current: string;
  notes?: string;
  /** Downloads, verifies and installs. Reports bytes so far and total (if known). */
  install: (onProgress: (got: number, total: number | null) => void) => Promise<void>;
}

export async function appVersion(): Promise<string> {
  if (!inTauri) return "0.2.0";
  const { getVersion } = await import("@tauri-apps/api/app");
  return getVersion();
}

export async function checkForUpdate(): Promise<AvailableUpdate | null> {
  if (!inTauri) {
    if (!new URLSearchParams(window.location.search).has("update")) return null;
    return {
      version: "0.3.0",
      current: "0.2.0",
      notes: "Side-by-side comparison of two providers.",
      install: async (onProgress) => {
        const total = 9_800_000;
        for (let got = 0; got < total; got += 260_000) {
          onProgress(got, total);
          await new Promise((r) => setTimeout(r, 70));
        }
        onProgress(total, total);
        await new Promise((r) => setTimeout(r, 900));
      },
    };
  }
  const { check } = await import("@tauri-apps/plugin-updater");
  const update = await check();
  if (!update) return null;
  return {
    version: update.version,
    current: update.currentVersion,
    notes: update.body,
    install: async (onProgress) => {
      let got = 0;
      let total: number | null = null;
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? null;
        else if (e.event === "Progress") {
          got += e.data.chunkLength;
          onProgress(got, total);
        } else onProgress(total ?? got, total ?? got);
      });
    },
  };
}

/** Start the newly installed version. (On Windows the installer does this.) */
export async function restart() {
  if (!inTauri) return window.location.reload();
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}
