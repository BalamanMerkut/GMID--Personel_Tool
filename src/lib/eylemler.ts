// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Aramadan (Ctrl+K) sayfa açmadan yapılan işler: "15 dk sayaç", "mikrofonu kilitle", "çay demle 20 dk sonra hatırlat"…
import { api } from "./api";
import { saatOku, sade, sureOku } from "./arama";
import type { IconName } from "./icons";
import { getJson } from "./settings.svelte";
import { relative, span, when } from "./time";
import { nav } from "./player.svelte";
import { notify } from "./toast.svelte";

export interface Eylem {
  id: string;
  ad: string;
  alt: string;
  simge: IconName;
  yap: () => Promise<unknown>;
}

const kapat = (t: string) => /\b(kapat|kapa|durdur|ac\s*ma|kaldir|birak)/.test(t);

/** Süre ve saat sözlerini çıkarıp geriye kalan başlığı verir. */
function baslik(s: string): string {
  return s
    .replace(/\b(yarın|bugün)\b/gi, "")
    .replace(/(\d+([.,]\d+)?|yarım|bir|iki|üç|dört|beş|on|yirmi|otuz|kırk|elli)\s*(saniye|sn|dakika|dk|saat|sa)(ya|ye|a|e)?(?![a-zçğıöşü])/gi, "")
    .replace(/\d{1,2}[:.]\d{2}(['’]?(de|da|te|ta))?/g, "")
    .replace(/(sonra|sonraya|hatırlat(ıcı)?(\s*kur)?|geri say(ım)?|sayaç(\s*kur)?|zamanlayıcı|alarm(\s*kur)?|bana|kur|başlat)(?![a-zçğıöşü])/gi, "")
    .replace(/\s+/g, " ")
    .trim();
}
const buyuk = (s: string) => (s ? s[0].toLocaleUpperCase("tr") + s.slice(1) : s);

export function eylemBul(soru: string): Eylem[] {
  const t = sade(soru.trim());
  const out: Eylem[] = [];
  if (t.length < 2) return out;
  const sure = sureOku(t);
  const saat = saatOku(t);
  const has = (re: RegExp) => re.test(t);

  // Bilgisayarı kapat: süreyle birlikte yazılırsa (yanlışlıkla hemen kapanmasın).
  const pc = has(/\b(bilgisayar|pc)/);
  if (pc && sure && has(/kapat|kapan|uyut|uyku|yeniden/)) {
    const ne = has(/yeniden/) ? "restart" : has(/uyut|uyku/) ? "sleep" : "shutdown";
    const ad = { restart: "yeniden başlat", sleep: "uyut", shutdown: "kapat" }[ne];
    out.push({
      id: "pc", ad: `Bilgisayarı ${span(sure)} sonra ${ad}`, alt: "Son dakikada uyarır, vazgeçebilirsin", simge: "power",
      yap: () => api.power.schedule(ne as "shutdown", Math.max(1, Math.round(sure / 60_000))).then(() => notify(`Bilgisayar ${span(sure)} sonra: ${ad}`, "power")),
    });
    return out;
  }
  const hatirlat = has(/hatirlat|alarm|uyandir/);
  if ((sure || saat) && (hatirlat || (saat && !sure))) {
    const at = saat ?? Date.now() + sure!;
    const ad = buyuk(baslik(soru)) || "Hatırlatıcı";
    out.push({
      id: "hatirlat", ad: `Hatırlat: ${ad}`, alt: `${when(at)} · ${relative(at)}`, simge: "bell",
      yap: () => api.reminders.save({ id: null, title: ad, note: "", dueAt: at, repeat: "none" }).then(() => notify(`Hatırlatıcı kuruldu: ${when(at)}`, "bell")),
    });
  } else if (sure && !hatirlat) {
    const ad = buyuk(baslik(soru)) || span(sure);
    out.push({
      id: "sayac", ad: `${span(sure)} geri sayımı başlat`, alt: ad === span(sure) ? "Sayaç" : ad, simge: "timer",
      yap: () => api.timers.add(ad, sure).then(() => notify(`Sayaç başladı: ${span(sure)}`, "timer")),
    });
  }
  if (has(/^(not|not al|not yaz|not ekle)\b/)) {
    const metin = soru.trim().replace(/^not(\s+(al|yaz|ekle))?\s*:?\s*/i, "");
    out.push(
      metin
        ? {
            id: "not", ad: `Not olarak kaydet`, alt: metin, simge: "note",
            yap: () => api.notes.save({ id: null, title: metin.slice(0, 60), body: metin, color: "default", font: "inter", pinned: false }).then(() => notify("Not kaydedildi", "note")),
          }
        : { id: "hizlinot", ad: "Hızlı not aç", alt: "Küçük not penceresi", simge: "note", yap: () => api.notes.openQuick() },
    );
  }
  if (has(/\bmikrofon|\bmik\b/)) {
    const kapa = kapat(t);
    if (has(/kilit|sabitle/)) {
      const k = kapa || has(/kilidini ac|kilidi ac/) ? null : getJson<number>("audio.micLockLevel", 1);
      out.push({
        id: "mikkilit", ad: k === null ? "Mikrofon kilidini kaldır" : `Mikrofonu %${Math.round(k * 100)} seviyesine kilitle`, alt: "", simge: "lock",
        yap: () => api.audio.setLock(k).then(() => notify(k === null ? "Mikrofon kilidi kalktı" : "Mikrofon kilitlendi", "lock")),
      });
    } else if (kapa || has(/\bac\b|sustur|sessiz/)) {
      const sus = kapa || has(/sustur|sessiz/);
      out.push({
        id: "mik", ad: sus ? "Mikrofonu kapat" : "Mikrofonu aç", alt: "", simge: sus ? "micoff" : "mic",
        yap: async () => {
          const d = (await api.audio.state()).inputs.find((x) => x.isDefault);
          if (!d) throw new Error("Mikrofon bulunamadı");
          await api.audio.setMute(d.id, sus);
          notify(sus ? "Mikrofon kapalı" : "Mikrofon açık", sus ? "micoff" : "mic");
        },
      });
    }
  }
  if (has(/oyun modu/)) {
    const on = !kapat(t);
    out.push({ id: "oyunmodu", ad: on ? "Oyun Modu'nu aç" : "Oyun Modu'nu kapat", alt: on ? "Oyuna göre hazırlanır" : "Değişenler geri alınır", simge: "bolt", yap: () => api.gamemode.set(on).then(() => notify(on ? "Oyun Modu açık" : "Oyun Modu kapalı", "bolt")) });
  }
  if (has(/fps (test|olc)|gmid.*(yavas|kasi)|yavaslatiyor mu/))
    out.push({ id: "fpstest", ad: "GMID oyunu yavaşlatıyor mu? Ölç", alt: "Başlatıp oyununa geç, bir dakika sabit dur", simge: "bolt", yap: () => api.fps.status().then((s) => (["ready", "running"].includes(s.state) ? api.fps.etkiBasla().then(() => notify("Şimdi oyununa geç ve sabit bir yerde dur", "bolt")) : nav.go("gamemode"))) });
  if (has(/en hafif|fps (dus|art)|oyun(um)? (kasiyor|takiliyor|yavas)/)) {
    const on = !has(/en hafif/) || !kapat(t);
    out.push({ id: "enhafif", ad: on ? "Oyunda GMID'i en hafife al" : "Oyunda GMID'i normale döndür", alt: on ? "Oyun açıkken klip, sesli komut ve indirmeler durur" : "Klip, sesli komut ve indirmeler oyunda da sürer", simge: "bolt", yap: () => api.fps.oyundaSec(on).then(() => notify(on ? "Oyunda en hafif: açık" : "Oyunda en hafif: kapalı", "bolt")) });
  }
  if (has(/eklenti/))
    out.push({ id: "eklenti", ad: "Eklenti klasörünü aç", alt: "Chrome ya da Opera'ya yüklenen klasör", simge: "folder", yap: () => api.videos.openExtension() });
  if (has(/sesle yaz|dikte/))
    out.push({ id: "dikte", ad: "Sesle yazmayı aç ya da kapat", alt: "Ctrl + Alt basılı tut, konuş", simge: "mic", yap: () => api.dictation.toggle().then((v) => notify(v ? "Sesle yazma açık" : "Sesle yazma kapalı", v ? "mic" : "micoff")) });
  if (has(/klip (kaydet|al)|klibi kaydet|son dakikayi kaydet/))
    out.push({ id: "klip", ad: "Klibi şimdi kaydet", alt: "Son dakikalar (klip kaydı açıksa)", simge: "clip", yap: () => api.replay.save() });
  if (has(/^cizim|tahta ac|ciz(im)? tahtasi/)) out.push({ id: "cizim", ad: "Çizim tahtasını ayrı pencerede aç", alt: "", simge: "edit", yap: () => api.notes.openDraw() });
  if (has(/^(durdur|duraklat|devam|muzigi durdur|sonraki sarki|sarkiyi gec|onceki sarki)/)) {
    const c = has(/sonraki|gec/) ? "next" : has(/onceki/) ? "prev" : "toggle";
    out.push({ id: "muzik", ad: { next: "Sonraki şarkı", prev: "Önceki şarkı", toggle: "Müziği durdur ya da sürdür" }[c]!, alt: "Spotify, YouTube ya da GMID", simge: c === "toggle" ? "pause" : c, yap: () => api.media.control(c) });
  }
  return out;
}
