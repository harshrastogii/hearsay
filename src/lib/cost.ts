// What a transcription should cost, from each provider's public
// pay-as-you-go prices for recordings. Providers change these without notice:
// when you update one, check them all and move CHECKED on.
import type { Settings } from "./types";

/** The day every price below was read from the pages in `url`. */
export const CHECKED = "25 December 2026";

export interface Rate {
  currency: "USD" | "EUR";
  /** Price for an hour of audio. The first is the model, the rest are extras that are switched on. */
  parts: { label: string | null; hour: number }[];
  /** True when the provider only publishes a price that's likely higher than ours. */
  atMost?: boolean;
  note?: string;
  /** Fewer seconds than this are charged as this many. */
  minimum?: number;
  url: string;
}

type Price = (s: Settings) => Omit<Rate, "url"> | null;
const hasWords = (s: Settings) => Array.isArray(s.keyterms) && s.keyterms.length > 0;
const words = (s: Settings, hour: number) => (hasWords(s) ? [{ label: "Custom words", hour }] : []);
const base = (hour: number | undefined) => (hour === undefined ? null : { label: null, hour });

const PROVIDERS: Record<string, { url: string; price: Price }> = {
  deepgram: {
    url: "https://deepgram.com/pricing",
    price: (s) => {
      const old: Record<string, number> = { "nova-2": 0.35, enhanced: 0.99, base: 0.87 };
      const model = String(s.model);
      if (model in old) return { currency: "USD", parts: [{ label: null, hour: old[model] }], atMost: true, note: "Deepgram only lists this model's price for live audio, which is usually higher than for recordings." };
      if (model === "whisper") return { currency: "USD", parts: [{ label: null, hour: 0.0048 * 60 }] };
      if (model !== "nova-3") return null;
      return { currency: "USD", parts: [{ label: null, hour: (s.language === "multi" ? 0.0052 : 0.0043) * 60 }, ...words(s, 0.0013 * 60)] };
    },
  },
  speechmatics: {
    url: "https://www.speechmatics.com/pricing",
    price: (s) => {
      // Their page opens with a 33% discount already taken off, for accounts
      // that let them train on the audio. That's off unless someone turns it on.
      const b = base({ enhanced: 0.75, standard: 0.45, "melia-1": 0.24, "oak-1": 0.3 }[String(s.operating_point)]);
      return b && { currency: "USD", parts: [b], note: "It's a third less if your account lets Speechmatics train on your audio." };
    },
  },
  assemblyai: {
    url: "https://www.assemblyai.com/pricing",
    price: (s) => {
      const older = s.speech_model === "universal-2";
      const b = base({ "assemblyai-stt-3-7": 0.21, "universal-2": 0.15 }[String(s.speech_model)]);
      return b && { currency: "USD", parts: [b, ...(s.diarize ? [{ label: "Speaker labels", hour: 0.02 }] : []), ...(older ? [] : words(s, 0.05))] };
    },
  },
  gladia: {
    url: "https://www.gladia.io/pricing",
    price: (s) => {
      const b = base({ "solaria-1": 0.28, "solaria-3": 0.17 }[String(s.model)]);
      return b && { currency: "EUR", parts: [b] };
    },
  },
  elevenlabs: {
    url: "https://elevenlabs.io/pricing/api",
    price: (s) => {
      const b = base({ scribe_v3: 0.2, scribe_v2: 0.2 }[String(s.model_id)]);
      return b && { currency: "USD", parts: [b, ...words(s, 0.05)] };
    },
  },
  groq: {
    url: "https://console.groq.com/docs/speech-to-text",
    price: (s) => {
      const b = base({ "whisper-large-v3": 0.111, "whisper-large-v3-turbo": 0.04 }[String(s.model)]);
      return b && { currency: "USD", parts: [b], minimum: 10 };
    },
  },
  azure: {
    url: "https://azure.microsoft.com/pricing/details/speech/",
    // Fast transcription. The LLM model shares its price, and so do all the
    // regions we offer but two, which Azure's price list leaves out.
    price: (s) => ({
      currency: "USD",
      parts: [{ label: null, hour: 0.36 }],
      ...(["germanywestcentral", "italynorth"].includes(String(s.region)) && { note: "Azure doesn't list a price for your region, so this is the price in its other regions." }),
    }),
  },
  google: {
    url: "https://cloud.google.com/speech-to-text/pricing",
    // Version 1, without letting Google keep the audio.
    price: () => ({ currency: "USD", parts: [{ label: null, hour: 0.024 * 60 }], note: "Google's first 60 minutes each month are free." }),
  },
};

/** The price for these settings, or null if we don't know it. */
export function rateFor(provider: string, settings: Settings): Rate | null {
  const p = PROVIDERS[provider];
  const r = p?.price(settings);
  return r ? { ...r, url: p.url } : null;
}

export const perHour = (r: Rate) => r.parts.reduce((n, p) => n + p.hour, 0);

export function costOf(r: Rate, lengths: number[]): number {
  return lengths.reduce((n, s) => n + (Math.max(s, r.minimum ?? 0) / 3600) * perHour(r), 0);
}

const SIGN = { USD: "US$", EUR: "€" };
export const money = (n: number, c: Rate["currency"]) => SIGN[c] + n.toLocaleString("en-AU", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** "About US$0.26", "Up to US$0.35" or "Less than US$0.01". */
export function estimate(r: Rate, lengths: number[]): string {
  const n = costOf(r, lengths);
  if (n < 0.01) return `Less than ${money(0.01, r.currency)}`;
  return `${r.atMost ? "Up to" : "About"} ${money(n, r.currency)}`;
}
