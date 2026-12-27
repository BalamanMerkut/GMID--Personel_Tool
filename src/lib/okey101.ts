// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// 101 Okey'in ekran tarafı: ıstakada yan yana duran taşlardan perleri ve puanı okur, otomatik dizilişi yerleştirir, bir
// taşın masadaki pere olup olmadığını söyler. Kural sunucudaki `okey101.rs` ile aynı; en iyi dizilişi sunucu bulur.
import { SAHTE, tur } from "./okey";

export type Per = { tur: "seri" | "grup"; puan: number; bas: number; renk: number; taslar: number[] };

/** Taşın değeri: [renk, sayı]; okey (joker) null. Sahte okey okeyin kendisidir. */
export function yuz(t: number, okey: number): [number, number] | null {
  let k = tur(t);
  if (k === okey) return null;
  if (k === SAHTE) k = okey;
  return [Math.floor(k / 13), (k % 13) + 1];
}

const seri = (taslar: number[], renk: number, bas: number): Per => ({ tur: "seri", taslar, renk, bas, puan: taslar.reduce((a, _, i) => a + bas + i, 0) });

function seriMi(t: number[], okey: number): Per | null {
  const g = t.map((x, i) => [i, yuz(x, okey)] as const).filter((x): x is readonly [number, [number, number]] => !!x[1]);
  if (!g.length) return null;
  const renk = g[0][1][0];
  if (g.some(([, y]) => y[0] !== renk)) return null;
  const bas = g[0][1][1] - g[0][0];
  if (bas >= 1 && bas + t.length - 1 <= 13 && g.every(([i, y]) => y[1] === bas + i)) return seri(t, renk, bas);
  // Karışık dizilmiş: okeyler boşluklara, artanı üste, sığmazsa alta.
  const yer = new Map<number, number>();
  for (const [i, y] of g) {
    if (yer.has(y[1])) return null;
    yer.set(y[1], t[i]);
  }
  const okeyler = t.filter((x) => !yuz(x, okey));
  let a = Math.min(...yer.keys());
  let b = Math.max(...yer.keys());
  for (let n = a; n <= b; n++) {
    if (yer.has(n)) continue;
    const o = okeyler.pop();
    if (o === undefined) return null;
    yer.set(n, o);
  }
  for (const o of okeyler) {
    if (b < 13) yer.set(++b, o);
    else if (a > 1) yer.set(--a, o);
    else return null;
  }
  return seri(Array.from({ length: b - a + 1 }, (_, i) => yer.get(a + i)!), renk, a);
}

function grupMu(t: number[], okey: number): Per | null {
  const g = t.map((x) => yuz(x, okey)).filter((x) => x !== null);
  if (t.length > 4 || !g.length || new Set(g.map((x) => x[0])).size !== g.length || g.some((x) => x[1] !== g[0][1])) return null;
  return { tur: "grup", taslar: t, renk: 0, bas: g[0][1], puan: g[0][1] * t.length };
}

export function perCoz(t: number[], okey: number): Per | null {
  if (t.length < 3 || t.length > 13) return null;
  const [s, g] = [seriMi(t, okey), grupMu(t, okey)];
  if (s && g && s.taslar !== t) return s.puan > g.puan ? s : g;
  return s ?? g;
}

export function ciftMi(a: number, b: number, okey: number): boolean {
  const [x, y] = [yuz(a, okey), yuz(b, okey)];
  return !x || !y || (x[0] === y[0] && x[1] === y[1]);
}

/** Bu taş masadaki pere olur mu (ucuna eklenir ya da okeyin yerine konur). */
export function islenir(per: number[], t: number, okey: number): boolean {
  if (per.length < 3) return false;
  const p = perCoz(per, okey);
  const y = yuz(t, okey);
  if (!p) return false;
  if (p.tur === "grup") {
    if (!y) return per.length < 4;
    const var_ = per.some((x) => yuz(x, okey)?.[0] === y[0]);
    return y[1] === p.bas && !var_ && (per.length < 4 || per.some((x) => !yuz(x, okey)));
  }
  const son = p.bas + per.length - 1;
  if (!y) return son < 13 || p.bas > 1;
  if (y[0] !== p.renk) return false;
  return y[1] === p.bas - 1 || y[1] === son + 1 || (y[1] >= p.bas && y[1] <= son && !yuz(p.taslar[y[1] - p.bas], okey));
}

/** Istakada boşluksuz yan yana duran taş dizileri. */
function diziler(yuva: (number | null)[], en: number): number[][] {
  const l: number[][] = [];
  for (let s = 0; s < yuva.length; s += en) {
    let g: number[] = [];
    for (const t of [...yuva.slice(s, s + en), null]) {
      if (t !== null) g.push(t);
      else if (g.length) {
        l.push(g);
        g = [];
      }
    }
  }
  return l;
}

/** Istakada dizili perler (en çok puan eden bölünüşle) ve toplamı. */
export function rafPerleri(yuva: (number | null)[], en: number, okey: number): { perler: number[][]; puan: number } {
  const perler: number[][] = [];
  let puan = 0;
  for (const d of diziler(yuva, en)) {
    const f: { v: number; per: Per | null; git: number }[] = Array(d.length + 1);
    f[d.length] = { v: 0, per: null, git: d.length };
    for (let i = d.length - 1; i >= 0; i--) {
      f[i] = { v: f[i + 1].v, per: null, git: i + 1 };
      for (let j = i + 3; j <= Math.min(d.length, i + 13); j++) {
        const p = perCoz(d.slice(i, j), okey);
        if (p && p.puan + f[j].v > f[i].v) f[i] = { v: p.puan + f[j].v, per: p, git: j };
      }
    }
    for (let i = 0; i < d.length; i = f[i].git) if (f[i].per) perler.push(f[i].per!.taslar);
    puan += f[0].v;
  }
  return { perler, puan };
}

/** Istakada yan yana duran çiftler. */
export function rafCiftleri(yuva: (number | null)[], en: number, okey: number): number[][] {
  const l: number[][] = [];
  for (const d of diziler(yuva, en)) {
    for (let i = 0; i + 1 < d.length; i++) {
      if (!ciftMi(d[i], d[i + 1], okey)) continue;
      l.push([d[i], d[i + 1]]);
      i++;
    }
  }
  return l;
}

/** Son taş atılacağı için elde biri kalmalı: perler bütün eli götürüyorsa uzun perin ucu, yoksa bir per elde bırakılır. */
export function biriKalsin(perler: number[][], el: number, okey: number): number[][] {
  if (perler.reduce((a, p) => a + p.length, 0) < el) return perler;
  const uzun = perler.filter((p) => p.length > 3);
  const okeyli = (p: number[]) => (!yuz(p[p.length - 1], okey) ? 2 : !yuz(p[0], okey) ? 1 : 0);
  const s = uzun.sort((a, b) => okeyli(b) - okeyli(a))[0];
  if (!s) return perler.slice(0, -1);
  return perler.map((p) => (p !== s ? p : okeyli(p) === 1 ? p.slice(1) : p.slice(0, -1)));
}

/** Otomatik diziliş: perler aralarında boşlukla iki rafa, açıkta kalanlar renk ve sayı sırasıyla sona. */
export function yerlestir(perler: number[][], el: number[], en: number, okey: number): (number | null)[] {
  const yuva: (number | null)[] = Array(en * 2).fill(null);
  const son = [0, 0];
  for (const p of [...perler].sort((a, b) => b.length - a.length)) {
    const r = son[0] + p.length <= en ? 0 : son[1] + p.length <= en ? 1 : -1;
    if (r < 0) continue;
    p.forEach((t, i) => (yuva[r * en + son[r] + i] = t));
    son[r] += p.length + 1;
  }
  const konan = new Set(yuva);
  const deger = (t: number) => {
    const y = yuz(t, okey);
    return y ? y[0] * 20 + y[1] : 999;
  };
  const kalan = el.filter((t) => !konan.has(t)).sort((a, b) => deger(a) - deger(b));
  // Sığıyorsa tek parça alt rafa; değilse üstte kalan yerden başlar.
  let i = son[1] + kalan.length <= en ? en + son[1] : son[0];
  for (const t of kalan) {
    if (i === en) i = en + son[1];
    if (i >= en * 2 || yuva[i] !== null) i = yuva.indexOf(null);
    yuva[i++] = t;
  }
  return yuva;
}
