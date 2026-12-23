// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Müzik botu: Medya'daki bir şarkı "Discord'da çal" ile GMID sunucusuna gider; GMID botu kişinin bulunduğu
// Discord ses kanalına gelip çalar. Çalarken Medya'da durum şeridi (çalan, sıra, Geç, Durdur).
import { api } from "./api";
import { istek, sosyal } from "./social.svelte";
import { notify } from "./toast.svelte";
import type { Download } from "./types";

export interface MuzikDurum {
  kanal: string | null;
  liste: { ad: string; isteyen: string }[];
  /** Ben botla aynı odada mıyım (Geç/Durdur yalnız odadakilere). */
  odada: boolean;
}

export const dm = $state({ durum: null as MuzikDurum | null, gonderiliyor: null as string | null });

let zamanlayici: ReturnType<typeof setInterval> | null = null;

export async function yenile(): Promise<void> {
  if (!sosyal.anahtar) return;
  try {
    dm.durum = await istek<MuzikDurum>("GET", "/api/muzik");
  } catch {
    dm.durum = null;
  }
  // Çalan bir şey yoksa sormayı bırak; yeni şarkı gönderilince yeniden başlar.
  if (!dm.durum?.kanal && zamanlayici) {
    clearInterval(zamanlayici);
    zamanlayici = null;
  }
}

function izle() {
  if (!zamanlayici) zamanlayici = setInterval(() => void yenile(), 8000);
}

export async function discordaCal(d: Download): Promise<void> {
  if (!sosyal.anahtar) {
    notify("Önce Ayarlar → Hesap ve paylaşım'dan Discord ile giriş yap", "info");
    return;
  }
  if (!d.filePath) return;
  dm.gonderiliyor = d.id;
  try {
    const r = await api.social.musicSend(sosyal.sunucu, sosyal.anahtar, d.filePath, d.title || "Şarkı");
    notify(r.sira === 0 ? `Discord'da çalıyor · ${r.kanal}` : `Discord'da sıraya eklendi (${r.sira}. sırada) · ${r.kanal}`, "check");
    izle();
    void yenile();
  } catch (e) {
    notify(String(e instanceof Error ? e.message : e), "info");
  } finally {
    dm.gonderiliyor = null;
  }
}

async function eylem(yol: string, mesaj: string) {
  try {
    await istek("POST", yol);
    notify(mesaj, "check");
  } catch (e) {
    notify(String(e instanceof Error ? e.message : e), "info");
  }
  setTimeout(() => void yenile(), 800);
}

export const gec = () => eylem("/api/muzik/gec", "Sıradaki şarkıya geçildi");
export const durdur = () => eylem("/api/muzik/durdur", "Discord'daki müzik durduruldu");
