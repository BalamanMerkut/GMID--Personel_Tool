// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Son oyunda GMID'in yükü: Oyun Modu ve Giriş Salonu'ndaki oyun özeti aynı yazıyı gösterir ve kopyalar.
import { api } from "./api";
import { notify } from "./toast.svelte";
import type { OyundaDurum } from "./types";
import { SON } from "./yenilikler";

export const yuzde = (v: number) => `%${v.toFixed(1).replace(".", ",")}`;
export const oyunSuresi = (dk: number) => (dk < 1 ? "1 dk'dan kısa" : dk < 60 ? `${dk} dk` : `${Math.floor(dk / 60)} sa${dk % 60 ? ` ${dk % 60} dk` : ""}`);
export const yukToplami = (yuk: { islemci: number; ekran: number }[]) =>
  yuk.reduce((t, y) => ({ islemci: t.islemci + y.islemci, ekran: t.ekran + y.ekran }), { islemci: 0, ekran: 0 });

/** Yapıştırılınca sebebi tek başına anlatan özet: ölçüm, klip kaydının ayarı ve varsa FPS denemesi. */
export async function yukKopyala(d: OyundaDurum | null) {
  const son = d?.son;
  if (!d || !son) return;
  const toplam = yukToplami(son.yuk);
  const [k, e] = await Promise.all([api.replay.status().catch(() => null), api.fps.etki().catch(() => null)]);
  const satir = (y: { ad: string; ekran: number; islemci: number }) => `- ${y.ad}: ekran kartı ${yuzde(y.ekran)}, işlemci ${yuzde(y.islemci)}`;
  const f = e?.sonuc;
  const metin = [
    `GMID oyun yükü · sürüm ${SON.v}`,
    `${son.oyun} · ${oyunSuresi(son.dakika)} · ${son.olcum} ölçüm · ${son.hafif ? "En hafif" : "Normal"}`,
    d.karar?.yazi,
    `GMID toplam: ekran kartı ${yuzde(toplam.ekran)}, işlemci ${yuzde(toplam.islemci)}`,
    ...son.yuk.map(satir),
    ...(d.digerleri.length ? ["Diğer programlar:", ...d.digerleri.map(satir)] : []),
    d.ustte.length > 0 && `Oyunun üstünde duran: ${d.ustte.map((u) => `${u.ad} %${u.oran}`).join(", ")}`,
    k && `Klip kaydı: ${k.settings.enabled ? { light: "oyunda hafif", full: "oyunda tam", off: "oyunda kapalı" }[k.settings.game] : "kapalı"} · ${k.settings.fps ? `${k.settings.fps} FPS` : "ekran hızında"} · ${k.encoder ?? "kodlayıcı yok"}${k.settings.allMonitors ? " · bütün ekranlar" : ""}`,
    f && `FPS denemesi (${f.oyun}): GMID açık ${Math.round(f.acik)} (en düşük ${Math.round(f.acikDip)}), uykuda ${Math.round(f.kapali)} (en düşük ${Math.round(f.kapaliDip)})`,
  ];
  await navigator.clipboard.writeText(metin.filter(Boolean).join("\n")).then(
    () => notify("Özet kopyalandı, Ctrl+V ile yapıştırabilirsin", "check"),
    () => notify("Kopyalanamadı", "info"),
  );
}
