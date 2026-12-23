// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Neyin yeni olduğu: güncellemeden sonra bir kez çıkan kart ve ilk girişte sönen noktalar.
import { getJson, setJson } from "./settings.svelte";
import { SON, YENILIKLER } from "./yenilikler";

const KEY = "ui.yenilik";
type Kayit = { taban: number; kart: number; sayfa: number; yerler: Record<string, number> };

export const yenilik = $state<Kayit & { hazir: boolean }>({ taban: SON.v, kart: SON.v, sayfa: SON.v, yerler: {}, hazir: false });

const yaz = () => void setJson(KEY, { taban: yenilik.taban, kart: yenilik.kart, sayfa: yenilik.sayfa, yerler: yenilik.yerler }).catch(() => {});

/** `yeniKisi`: uygulamayı ilk kez açan; ona her şey yeni, nokta ve kart gösterilmez. */
export function yenilikYukle(yeniKisi: boolean) {
  const k = getJson<Kayit | null>(KEY, null);
  if (k) Object.assign(yenilik, k);
  else {
    const once = yeniKisi ? SON.v : (YENILIKLER[1]?.v ?? SON.v);
    Object.assign(yenilik, { taban: once, kart: once, sayfa: once, yerler: {} });
    yaz();
  }
  yenilik.hazir = true;
}

const ekran = (git: string) => git.split(/[/:]/)[0];

/** Bu ekranda henüz bakılmamış bir yenilik var mı. */
export function yeniMi(id: string): boolean {
  if (id === "yenilikler") return yenilik.sayfa < SON.v;
  if (id === "settings") return false;
  return YENILIKLER.some((s) => s.v > yenilik.taban && s.v > (yenilik.yerler[id] ?? 0) && s.maddeler.some((m) => m.git && ekran(m.git) === id));
}

export function bakildi(id: string) {
  if (!yenilik.hazir || !yeniMi(id)) return;
  if (id === "yenilikler") yenilik.sayfa = yenilik.kart = SON.v;
  else yenilik.yerler[id] = SON.v;
  yaz();
}

export function kartKapat() {
  yenilik.kart = SON.v;
  yaz();
}
