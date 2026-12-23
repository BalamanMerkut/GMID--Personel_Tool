// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Tauri olayları. Tarayıcıda (geliştirme) taklit katman aynı adlarla yerel olay yayar.
import { inTauri } from "./api";

export const localBus = new EventTarget();

export type AppEvent =
  | "navigate"
  | "clips-thumbs"
  | "audio-changed"
  | "notes-changed"
  | "reminders-changed"
  | "timers-changed"
  | "alerts-changed"
  | "osd"
  | "downloads-changed"
  | "downloads-progress"
  | "convert-progress"
  | "sticker-download"
  | "belge-progress"
  | "tools-progress"
  | "bridge-changed"
  | "transcript-progress"
  | "karaoke-progress"
  | "kablo-kurulum"
  | "dictation-state"
  | "dictation-entry"
  | "dikte"
  | "dikte-level"
  | "games-changed"
  | "reviews-changed"
  | "clips-changed"
  | "replay-status"
  | "clip-fit"
  | "games-suggestions"
  | "gamemode"
  | "fps-etki" | "oyunda"
  | "panel-open"
  | "titles-changed"
  | "install"
  | "install-kit"
  | "update"
  | "deals"
  | "panel-close"
  | "panel-grabbed"
  | "football-live"
  | "community"
  | "alarm-changed"
  | "panel-alarm"
  | "power-changed"
  | "gmid-player"
  | "gmid-player-cmd"
  | "soundpad-changed"
  | "follow-changed"
  | "dictation-toggled"
  | "lecture-changed"
  | "dictation-insert";

/** Olayı dinler; dinlemeyi bırakmak için dönen fonksiyonu çağır. */
export async function on<T = unknown>(event: AppEvent, cb: (payload: T) => void): Promise<() => void> {
  if (inTauri) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => cb(e.payload));
  }
  const handler = (e: Event) => cb((e as CustomEvent<T>).detail);
  localBus.addEventListener(event, handler);
  return () => localBus.removeEventListener(event, handler);
}

/** Bütün pencerelere olay gönderir (ör. ana penceredeki oynatıcı ↔ oyun içi panel). */
export async function emitAll(event: AppEvent, payload: unknown): Promise<void> {
  if (inTauri) {
    const { emit } = await import("@tauri-apps/api/event");
    await emit(event, payload);
    return;
  }
  localBus.dispatchEvent(new CustomEvent(event, { detail: payload }));
}

/** Ardı ardına gelen olayları tek çağrıya indirir. */
export function debounce<A extends unknown[]>(fn: (...a: A) => void, ms: number): (...a: A) => void {
  let t: ReturnType<typeof setTimeout> | undefined;
  return (...a: A) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
}
