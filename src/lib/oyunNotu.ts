// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Her oyunun tek bir notu vardır: Oyun İçi Panel, oyun sonu özeti ve kütüphane aynı notu açar. Bağ, notun adıdır.
import { api } from "./api";
import { requestFocus } from "./focus.svelte";
import type { NoteSummary } from "./types";

export const oyunNotuAdi = (oyun: string | null | undefined) => (oyun ? `🎮 ${oyun}` : "🎮 Oyun notları");

export async function oyunNotuBul(oyun: string | null | undefined): Promise<NoteSummary | null> {
  const ad = oyunNotuAdi(oyun);
  return (await api.notes.list()).find((n) => n.title === ad) ?? null;
}

/** Oyunun notunu açar; yoksa boş not oluşturur. */
export async function oyunNotuAc(oyun: string, onnavigate: (id: string) => void): Promise<void> {
  const id = (await oyunNotuBul(oyun))?.id ?? (await api.notes.save({ id: null, title: oyunNotuAdi(oyun), body: "", color: "default", font: "inter", pinned: false })).id;
  requestFocus("note", id);
  onnavigate("notes");
}
