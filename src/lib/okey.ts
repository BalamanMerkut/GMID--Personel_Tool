// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Okey taşları ve otomatik dizme (sunucudaki `okey.rs` ile aynı kurallar): en çok taşı pere yerleştiren arama,
// "Seri diz" / "Çift diz" düzeni ve "bu elle bitebilir miyim" denetimi.

export const SAHTE = 52;
export const RENKLER = ["kirmizi", "sari", "mavi", "siyah"] as const;
export const RENK_ADI = ["Kırmızı", "Sarı", "Mavi", "Siyah"];

export const tur = (t: number) => (t >= 104 ? SAHTE : t >> 1);
export const renk = (k: number) => Math.floor(k / 13);
export const sayi = (k: number) => (k % 13) + 1;

/** Taşın oyundaki değeri: sahte okey okeyin türüdür; okey (joker) -1. */
function deger(t: number, okey: number): number {
  const k = tur(t);
  if (k === okey) return -1;
  return k === SAHTE ? okey : k;
}

type Per = (number | -1)[]; // türler; -1 = okey
type Plan = { v: number; perler: Per[] };

function enCok(c: number[], w: number, m: Map<string, Plan>): Plan {
  const k = c.findIndex((x) => x > 0);
  if (k < 0) return { v: 0, perler: [] };
  const anahtar = c.join(",") + "|" + w;
  const b = m.get(anahtar);
  if (b) return b;
  const r = Math.floor(k / 13);
  const n = k % 13;
  c[k]--;
  let iyi: Plan = enCok(c, w, m);
  const dene = (per: Per, kalanW: number) => {
    const p = enCok(c, kalanW, m);
    if (per.length + p.v > iyi.v) iyi = { v: per.length + p.v, perler: [per, ...p.perler] };
  };
  // Grup
  const diger = [0, 1, 2, 3].filter((r2) => r2 !== r && c[r2 * 13 + n] > 0).map((r2) => r2 * 13 + n);
  for (let maske = 0; maske < 1 << diger.length; maske++) {
    const secilen = diger.filter((_, i) => maske & (1 << i));
    for (let j = 0; j <= w; j++) {
      const boy = secilen.length + 1 + j;
      if (boy < 3 || boy > 4) continue;
      for (const x of secilen) c[x]--;
      dene([k, ...secilen, ...Array(j).fill(-1)], w - j);
      for (const x of secilen) c[x]++;
    }
  }
  // Seri (bu taş en küçük gerçek taş)
  const uzat = (p: number, kalanW: number, per: Per) => {
    if (per.length >= 3) dene(per, kalanW);
    if (p > 13 || per.length >= 13) return;
    if (p <= 12 && c[r * 13 + p] > 0) {
      c[r * 13 + p]--;
      uzat(p + 1, kalanW, [...per, r * 13 + p]);
      c[r * 13 + p]++;
    }
    if (kalanW > 0) uzat(p + 1, kalanW - 1, [...per, -1]);
  };
  for (let once = 0; once <= Math.min(w, n); once++) uzat(n + 1, w - once, [...Array(once).fill(-1), k]);
  // …12-13-1
  if (n === 0) {
    const sonda = (p: number, kalanW: number, per: Per) => {
      if (p === 13) {
        if (per.length + 1 >= 3) dene([...per, k], kalanW);
        return;
      }
      if (c[r * 13 + p] > 0) {
        c[r * 13 + p]--;
        sonda(p + 1, kalanW, [...per, r * 13 + p]);
        c[r * 13 + p]++;
      }
      if (kalanW > 0) sonda(p + 1, kalanW - 1, [...per, -1]);
    };
    for (let bas = 1; bas <= 11; bas++) sonda(bas, w, []);
  }
  c[k]++;
  m.set(anahtar, iyi);
  return iyi;
}

function sayac(el: number[], okey: number): { c: number[]; w: number } {
  const c = Array(52).fill(0);
  let w = 0;
  for (const t of el) {
    const d = deger(t, okey);
    if (d < 0) w++;
    else c[d]++;
  }
  return { c, w };
}

/** Pere yerleşen taş sayısı. */
export function yerlesen(el: number[], okey: number): number {
  const { c, w } = sayac(el, okey);
  return enCok(c, w, new Map()).v;
}

export function ciftMi(el: number[], okey: number): boolean {
  if (el.length !== 14) return false;
  const { c, w } = sayac(el, okey);
  return c.reduce((a, x) => a + (x % 2), 0) <= w;
}

export function bitmis(el: number[], okey: number): "normal" | "cift" | null {
  if (el.length !== 14) return null;
  if (yerlesen(el, okey) === 14) return "normal";
  return ciftMi(el, okey) ? "cift" : null;
}

/** 15 taşta bitiren atış (önce okeyi atmayı dener: iki kat). */
export function bitisAtisi(el: number[], okey: number): number | null {
  if (el.length !== 15) return null;
  const adaylar = [...new Set(el)].sort((a, b) => Number(tur(a) !== okey) - Number(tur(b) !== okey));
  for (const t of adaylar) {
    const kalan = [...el];
    kalan.splice(kalan.indexOf(t), 1);
    if (bitmis(kalan, okey)) return t;
  }
  return null;
}

const sirala = (okey: number) => (a: number, b: number) => {
  const da = deger(a, okey), db = deger(b, okey);
  if (da < 0 || db < 0) return da < 0 ? 1 : -1;
  return da - db;
};

/** Seri diz: perler (taş kimlikleriyle) ve açıkta kalanlar. */
export function seriDiz(el: number[], okey: number): { perler: number[][]; kalan: number[] } {
  const { c, w } = sayac(el, okey);
  const plan = enCok(c, w, new Map());
  const havuz = new Map<number, number[]>();
  const jokerler: number[] = [];
  for (const t of el) {
    const d = deger(t, okey);
    if (d < 0) jokerler.push(t);
    else havuz.set(d, [...(havuz.get(d) ?? []), t]);
  }
  const perler = plan.perler.map((p) => p.map((k) => (k < 0 ? jokerler.pop()! : havuz.get(k)!.pop()!)));
  const kalan = [...havuz.values()].flat().concat(jokerler).sort(sirala(okey));
  return { perler, kalan };
}

/** Çift diz: aynı taşlar yan yana, okeyler eşi olmayanların yanına. */
export function ciftDiz(el: number[], okey: number): { perler: number[][]; kalan: number[] } {
  const havuz = new Map<number, number[]>();
  const jokerler: number[] = [];
  for (const t of [...el].sort(sirala(okey))) {
    const d = deger(t, okey);
    if (d < 0) jokerler.push(t);
    else havuz.set(d, [...(havuz.get(d) ?? []), t]);
  }
  const perler: number[][] = [];
  const tekler: number[] = [];
  for (const ts of havuz.values()) {
    while (ts.length >= 2) perler.push([ts.pop()!, ts.pop()!]);
    if (ts.length) tekler.push(ts[0]);
  }
  while (jokerler.length && tekler.length) perler.push([tekler.shift()!, jokerler.pop()!]);
  if (jokerler.length === 2) perler.push(jokerler.splice(0));
  return { perler, kalan: [...tekler, ...jokerler] };
}

/** Gruplar ıstakaya (2 sıra × `en` yuva) aralarında boşlukla yerleşir. */
export function istakayaYerlestir(d: { perler: number[][]; kalan: number[] }, en = 15): (number | null)[] {
  const yuva: (number | null)[] = Array(en * 2).fill(null);
  let sira = 0;
  let sutun = 0;
  const koy = (g: number[]) => {
    if (sutun + g.length > en && sira === 0) {
      sira = 1;
      sutun = 0;
    }
    for (const t of g) {
      const i = sira * en + sutun;
      if (sutun < en && yuva[i] === null) yuva[i] = t;
      else {
        const bos = yuva.indexOf(null);
        if (bos >= 0) yuva[bos] = t;
      }
      sutun++;
    }
    sutun++;
  };
  for (const g of d.perler) koy(g);
  if (d.kalan.length) koy(d.kalan);
  return yuva;
}
