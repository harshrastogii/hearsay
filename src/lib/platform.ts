// Which desktop system the app is running on, for wording and small layout
// differences. Tauri's web views report it in the user agent.
const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;

export const os: "mac" | "windows" | "linux" = /Windows/i.test(ua) ? "windows" : /Mac/i.test(ua) ? "mac" : "linux";

/** Where keys are kept, in the system's own words. */
export const keyStore = os === "mac" ? "Keychain" : os === "windows" ? "Credential Manager" : "system keyring";

/** "this Mac" or "this computer". */
export const thisDevice = os === "mac" ? "this Mac" : "this computer";
