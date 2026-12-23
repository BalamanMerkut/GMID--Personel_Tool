// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Karakter sesleri: videolardan temiz konuşma parçaları. İş uzun sürer; ekran değişse de sürer (durum burada durur).
import { api, inTauri } from "./api";
import { on } from "./bus";
import { notify } from "./toast.svelte";
import type { Karakter, KaraokeProgress } from "./types";

export interface Kaynak {
  /** Dosya yolu ya da video bağlantısı. */
  adres: string;
  ad: string;
}
export const karakter = $state({
  liste: [] as Karakter[],
  yuklendi: false,
  /** Hazırlanan ses, kaçıncı kaynakta ve hangi aşamada. */
  is: null as { id: string; sira: number; toplam: number; asama: string; oran: number; iptal: boolean } | null,
});

const ASAMA: Record<string, string> = {
  link: "Video iniyor", runtime: "Ses ayırma programı iniyor (bir kez)", model: "Ses ayırma modeli iniyor (bir kez)",
  decode: "Ses okunuyor", check: "Ekran kartı deneniyor", separate: "Konuşma müzikten ayrılıyor", save: "Kaydediliyor",
};
export const asamaYazisi = (a: string) => ASAMA[a] ?? "Hazırlanıyor";

const yazi = (e: unknown) => (e instanceof Error ? e.message : String(e));

export async function karakterYukle() {
  karakter.liste = await api.karakter.list().catch(() => []);
  karakter.yuklendi = true;
}
export function karakterYaz(k: Karakter) {
  karakter.liste = karakter.liste.some((x) => x.id === k.id) ? karakter.liste.map((x) => (x.id === k.id ? k : x)) : [k, ...karakter.liste];
}

/** Bağlantının sesi geçici klasöre iner (kütüphaneye eklenmez). */
async function indir(url: string): Promise<string> {
  if (!inTauri) return url;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("social_stream_file", { url, video: false, sayfa: null });
}

export async function karakterEkle(id: string, kaynaklar: Kaynak[], ayir: boolean) {
  if (karakter.is || !kaynaklar.length) return;
  karakter.is = { id, sira: 1, toplam: kaynaklar.length, asama: "decode", oran: 0, iptal: false };
  const dur = await on<KaraokeProgress>("karaoke-progress", (p) => {
    if (karakter.is && p.id === "karakter") {
      karakter.is.asama = p.stage;
      karakter.is.oran = p.progress;
    }
  });
  const hatalar: string[] = [];
  const once = karakter.liste.find((k) => k.id === id)?.parcalar.length ?? 0;
  for (const [i, k] of kaynaklar.entries()) {
    if (karakter.is.iptal) break;
    karakter.is.sira = i + 1;
    karakter.is.oran = 0;
    try {
      const baglanti = /^https?:/.test(k.adres);
      karakter.is.asama = baglanti ? "link" : "decode";
      karakterYaz(await api.karakter.add(id, baglanti ? await indir(k.adres) : k.adres, ayir));
    } catch (e) {
      if (!karakter.is.iptal) hatalar.push(`${k.ad}: ${yazi(e)}`);
    }
  }
  dur();
  const iptal = karakter.is.iptal;
  karakter.is = null;
  const n = (karakter.liste.find((k) => k.id === id)?.parcalar.length ?? 0) - once;
  if (hatalar.length) notify(hatalar[0], "info");
  else if (iptal) notify("Durduruldu", "info");
  else notify(`${n} konuşma parçası hazır`, "check");
}

export function karakterDurdur() {
  if (!karakter.is) return;
  karakter.is.iptal = true;
  void api.karaoke.cancel();
}
