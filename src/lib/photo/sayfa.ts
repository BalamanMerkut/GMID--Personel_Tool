// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// "A4 Sayfa": resimleri kâğıda milimetreyle yerleştirme, boş kenarları bulma ve PDF yazma. Ölçüler mm, y aşağı doğru.

export interface Kirp { x0: number; y0: number; x1: number; y1: number }
export interface Parca {
  id: number;
  ad: string;
  bmp: ImageBitmap;
  /** Resmin bir pikseli kaç mm. */
  k: number;
  /** Gösterilen bölge (0-1). */
  kirp: Kirp;
  /** Ortasının kâğıttaki yeri. */
  x: number;
  y: number;
  /** Saat yönünde derece. */
  rot: number;
}

type Piksel = { data: Uint8ClampedArray; width: number; height: number };

export const TAM: Kirp = { x0: 0, y0: 0, x1: 1, y1: 1 };
/** Kimlik, ehliyet ve banka kartı boyu (ISO/IEC 7810 ID-1). */
export const KART = { w: 85.6, h: 54 };

export const boy = (p: Pick<Parca, "bmp" | "k" | "kirp">) => ({
  w: (p.kirp.x1 - p.kirp.x0) * p.bmp.width * p.k,
  h: (p.kirp.y1 - p.kirp.y0) * p.bmp.height * p.k,
});

/** Döndürülmüş hâlinin kapladığı kutu. */
export function kutu(p: Pick<Parca, "bmp" | "k" | "kirp" | "rot">) {
  const { w, h } = boy(p);
  const a = (p.rot * Math.PI) / 180;
  const c = Math.abs(Math.cos(a));
  const s = Math.abs(Math.sin(a));
  return { w: w * c + h * s, h: w * s + h * c };
}

const orta = (l: number[]) => l.sort((a, b) => a - b)[l.length >> 1] ?? 0;

/**
 * Taramanın boş kenarlarını atar: zeminden farklı olan bölgeyi bulur. Kenarları düz renk değilse (sıradan fotoğraf)
 * ya da atılacak bir şey yoksa `null`.
 */
export function kenarBul(d: Piksel, mmPx = 0): Kirp | null {
  if (d.width < 20 || d.height < 20) return null;
  const kart = kartBul(d, mmPx);
  const renk = renkleBul(d);
  if (!kart || !renk) return kart ?? renk;
  // Hafif eğri kartta renkle bulunan kutu köşeleri de içine alır.
  const alan = (r: Kirp) => (r.x1 - r.x0) * (r.y1 - r.y0);
  const icinde = renk.x0 < kart.x0 + 0.01 && renk.y0 < kart.y0 + 0.01 && renk.x1 > kart.x1 - 0.01 && renk.y1 > kart.y1 - 0.01;
  return icinde && alan(renk) < alan(kart) * 1.15 ? renk : kart;
}

/**
 * Kimlik biçimli kartı zeminin rengine bakmadan bulur: 85,6/54 oranında, kenarlarında boydan boya çizgi olan ve
 * sayfadaki bütün yazıyı içine alan dikdörtgen. Gri, dokulu ya da gölgeli kâğıtta da çalışır. Kart yoksa `null`.
 * `mmPx`: bir pikselin mm'si (taramanın çözünürlüğü biliniyorsa); A4 biçimindeki resimde kendisi hesaplar.
 */
export function kartBul({ data, width: W, height: H }: Piksel, mmPx = 0): Kirp | null {
  const enBoy = Math.max(W, H) / Math.min(W, H);
  // A4 (210×297) ya da tarayıcı camı (216×297): kartın kaç piksel olacağı bellidir.
  if (!mmPx && (Math.abs(enBoy - 297 / 210) < 0.012 || Math.abs(enBoy - 297 / 216) < 0.008)) mmPx = 297 / Math.max(W, H);
  // Parlaklık; kâğıdın dokusu kaybolsun diye iki kez yumuşatılır.
  let g = new Float32Array(W * H);
  for (let i = 0; i < g.length; i++) g[i] = data[i * 4] * 0.3 + data[i * 4 + 1] * 0.59 + data[i * 4 + 2] * 0.11;
  for (let t = 0; t < 2; t++) {
    const y1 = new Float32Array(W * H);
    for (let y = 0; y < H; y++)
      for (let x = 0; x < W; x++) {
        const u = Math.max(0, y - 1) * W;
        const a = Math.min(H - 1, y + 1) * W;
        const l = Math.max(0, x - 1);
        const s = Math.min(W - 1, x + 1);
        const o = y * W;
        y1[o + x] = (g[u + l] + 2 * g[u + x] + g[u + s] + 2 * g[o + l] + 4 * g[o + x] + 2 * g[o + s] + g[a + l] + 2 * g[a + x] + g[a + s]) / 16;
      }
    g = y1;
  }
  const gx = new Float32Array(W * H);
  const gy = new Float32Array(W * H);
  for (let y = 1; y < H - 1; y++)
    for (let x = 1; x < W - 1; x++) {
      const i = y * W + x;
      gx[i] = Math.abs(g[i + 1] - g[i - 1]);
      gy[i] = Math.abs(g[i + W] - g[i - W]);
    }
  const guc = gx.map((v, i) => Math.max(v, gy[i]));
  // Zeminin kendi dokusu: noktaların sakin olan üçte biri.
  const sirali = guc.slice().sort();
  const esik = sirali[Math.floor(sirali.length * 0.35)] * 2.2 + 1.2;
  // Toplam tabloları: yazının toplamı (iki yönlü) ve kenar noktaları (dikey kenar için sütun, yatay için satır boyunca).
  const T = new Float64Array((W + 1) * (H + 1));
  const DX = new Uint16Array((H + 1) * W);
  const DY = new Uint16Array(H * (W + 1));
  // Kapağın kenar gölgesi yazı sayılmasın.
  const pay = Math.round(Math.max(W, H) * 0.024);
  for (let y = 0; y < H; y++) {
    let satir = 0;
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (x >= pay && y >= pay && x < W - pay && y < H - pay) satir += Math.min(40, Math.max(0, guc[i] - esik * 1.6));
      T[(y + 1) * (W + 1) + x + 1] = T[y * (W + 1) + x + 1] + satir;
      const vx = Math.max(gx[i], x ? gx[i - 1] : 0, x < W - 1 ? gx[i + 1] : 0) > esik;
      const vy = Math.max(gy[i], y ? gy[i - W] : 0, y < H - 1 ? gy[i + W] : 0) > esik;
      DX[(y + 1) * W + x] = DX[y * W + x] + (vx ? 1 : 0);
      DY[y * (W + 1) + x + 1] = DY[y * (W + 1) + x] + (vy ? 1 : 0);
    }
  }
  const hepsi = T[T.length - 1];
  if (!hepsi) return null;
  const ic = (x0: number, y0: number, x1: number, y1: number) => T[y1 * (W + 1) + x1] - T[y0 * (W + 1) + x1] - T[y1 * (W + 1) + x0] + T[y0 * (W + 1) + x0];
  const KENAR = 3;
  const puan = (x0: number, y0: number, x1: number, y1: number, enAz: number) => {
    // Resmin kenarına dayanan kenar görünmez: ne artı ne eksi.
    const dik = (x: number) => (x < KENAR || x > W - 1 - KENAR ? -1 : (DX[y1 * W + x] - DX[y0 * W + x]) / (y1 - y0));
    const yat = (y: number) => (y < KENAR || y > H - 1 - KENAR ? -1 : (DY[y * (W + 1) + x1] - DY[y * (W + 1) + x0]) / (x1 - x0));
    let t = 0;
    let gorunen = 0;
    for (const k of [dik(x0), dik(x1 - 1), yat(y0), yat(y1 - 1)]) {
      if (k >= 0 && k < enAz) return 0;
      if (k >= 0) gorunen++;
      t += k < 0 ? 0.72 : k;
    }
    return gorunen ? t / 4 : 0;
  };
  type Kutu = [number, number, number, number];
  const O = KART.w / KART.h;
  const ara = (az: number, cok: number, enAz: number, esikPuan: number): Kutu | null => {
    let p0 = esikPuan;
    let r: Kutu | null = null;
    for (const yatay of [true, false])
      for (let u = Math.round(az); u <= cok; u += 2) {
        const w = Math.round(yatay ? u : u / O);
        const h = Math.round(yatay ? u / O : u);
        if (w > W + 2 || h > H + 2) break;
        for (let y = 0; y <= Math.max(0, H - h); y += 2)
          for (let x = 0; x <= Math.max(0, W - w); x += 2) {
            const x1 = Math.min(W, x + w);
            const y1 = Math.min(H, y + h);
            const pay = ic(x, y, x1, y1) / hepsi;
            if (pay < 0.88) continue;
            const p = puan(x, y, x1, y1, enAz) * (0.8 + 0.2 * pay);
            if (p > p0) (p0 = p), (r = [x, y, x1, y1]);
          }
      }
    return r;
  };
  const boyu = mmPx ? KART.w / mmPx : 0;
  const bilinen = boyu ? ara(boyu * 0.985, boyu * 1.02 + 1, 0.25, 0.5) : null;
  const iyi = bilinen ?? ara(Math.max(W, H) * 0.22, Math.max(W, H), 0.5, 0.62);
  if (!iyi) return null;
  // Her kenar birkaç nokta oynatılıp en belirgin çizgiye oturtulur.
  let [x0, y0, x1, y1] = iyi;
  const otur = (v: number, son: number, cizgi: (v: number) => number, dis: 1 | -1) => {
    if (v < KENAR + 1) return 0;
    if (v > son - KENAR - 1) return son;
    let en = v;
    let enP = -1;
    for (let k = -4; k <= 4; k++) {
      const q = v + k;
      if (q < 1 || q > son - 2) continue;
      const c = cizgi(q) * (1 - Math.abs(k) * 0.02);
      if (c > enP) (enP = c), (en = q);
    }
    return en + (dis > 0 ? 1 : 0);
  };
  const sut = (x: number) => { let t = 0; for (let y = y0 + 3; y < y1 - 3; y++) t += Math.min(8, gx[y * W + x]); return t; };
  const sat = (y: number) => { let t = 0; for (let x = x0 + 3; x < x1 - 3; x++) t += Math.min(8, gy[y * W + x]); return t; };
  if (bilinen) {
    // Boyu belli kart boyuyla birlikte kaydırılır: içindeki koyu yazı tek kenarı kendine çekip kartı küçültmesin.
    const kay = (a: number, b: number, son: number, cizgi: (v: number) => number, uz: number): [number, number] => {
      let en: [number, number] = [a, b];
      let enP = -1;
      for (let k = -4; k <= 4; k++)
        for (let f = -1; f <= 2; f++) {
          const [p, q] = [a + k, a + k + Math.round(uz) + f];
          if (p < 0 || q > son) continue;
          // Görünmeyen (resmin ucundaki) kenar, görünenden biraz az sayılır.
          const gorunur = (v: number) => v >= KENAR && v <= son - 1 - KENAR;
          const [m, n] = [gorunur(p) ? cizgi(p) : -1, gorunur(q - 1) ? cizgi(q - 1) : -1];
          const t = m < 0 && n < 0 ? 1 : m < 0 ? n * 1.8 : n < 0 ? m * 1.8 : m + n;
          if (t > enP) (enP = t), (en = [p, q]);
        }
      return en;
    };
    const yatay = x1 - x0 > y1 - y0;
    const [uw, uh] = yatay ? [boyu, boyu / O] : [boyu / O, boyu];
    [x0, x1] = kay(x0, x1, W, sut, uw);
    [y0, y1] = kay(y0, y1, H, sat, uh);
    return { x0: x0 / W, y0: y0 / H, x1: x1 / W, y1: y1 / H };
  }
  [x0, x1] = [otur(x0, W, sut, -1), otur(x1 - 1, W, sut, 1)];
  [y0, y1] = [otur(y0, H, sat, -1), otur(y1 - 1, H, sat, 1)];
  if ((x1 - x0) * (y1 - y0) > W * H * 0.93) return null;
  return { x0: x0 / W, y0: y0 / H, x1: x1 / W, y1: y1 / H };
}

/** Düz zeminde: zeminin renginden farklı olan bölge. */
function renkleBul({ data, width: W, height: H }: Piksel): Kirp | null {
  const cevre: number[] = [];
  for (let x = 0; x < W; x++) cevre.push(x, W + x, (H - 1) * W + x, (H - 2) * W + x);
  for (let y = 2; y < H - 2; y++) cevre.push(y * W, y * W + 1, y * W + W - 1, y * W + W - 2);
  const zemin = [0, 1, 2].map((k) => orta(cevre.map((i) => data[i * 4 + k])));
  const fark = (i: number) => Math.max(Math.abs(data[i * 4] - zemin[0]), Math.abs(data[i * 4 + 1] - zemin[1]), Math.abs(data[i * 4 + 2] - zemin[2]));
  const cevreFark = cevre.map(fark).sort((a, b) => a - b);
  if (cevreFark[Math.floor(cevreFark.length * 0.7)] > 16) return null;
  // Belirgin fark gölgeyi dışarıda bırakır; hassas olan (taramanın kendi gürültüsünün biraz üstü) zemine çok yakın
  // soluk kartı da görür. Yazıların kapladığı yer rastlantıyla kart oranında olabilir: hassas bölge de kart
  // biçimindeyse ve belirgin biçimde büyükse kart odur.
  const belirgin = bolge(fark, 16, W, H);
  const hassas = bolge(fark, Math.min(16, Math.max(5, cevreFark[Math.floor(cevreFark.length * 0.6)] * 3 + 2)), W, H);
  const kart = (r: Kirp | null) => !!r && kartMi((r.x1 - r.x0) * W, (r.y1 - r.y0) * H);
  const alan = (r: Kirp) => (r.x1 - r.x0) * (r.y1 - r.y0);
  if (belirgin && kart(belirgin) && !(hassas && kart(hassas) && alan(hassas) > alan(belirgin) * 1.25)) return belirgin;
  return hassas ?? belirgin;
}

/** Farkı `esik`i geçen noktaların kapladığı bölge; atılacak bir şey yoksa `null`. */
function bolge(fark: (i: number) => number, esik: number, W: number, H: number): Kirp | null {
  const satir = new Array<number>(H).fill(0);
  const sutun = new Array<number>(W).fill(0);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (fark(y * W + x) > esik) (satir[y]++, sutun[x]++);
  // Tek tük toz ve çizgi sayılmaz; küçük boşluklarla ayrılan parçalar birleşir, en dolu parça alınır.
  const aralik = (l: number[], az: number): [number, number] | null => {
    const bosluk = Math.max(3, l.length * 0.05);
    let iyi: [number, number, number] | null = null;
    let bas = -1;
    let son = -1;
    let toplam = 0;
    const bitir = () => {
      if (bas >= 0 && (!iyi || toplam > iyi[2])) iyi = [bas, son, toplam];
    };
    l.forEach((n, i) => {
      if (n <= az) return;
      if (bas < 0 || i - son > bosluk) {
        bitir();
        bas = i;
        toplam = 0;
      }
      son = i;
      toplam += n;
    });
    bitir();
    return iyi ? [iyi[0], iyi[1] + 1] : null;
  };
  const ys = aralik(satir, W * 0.008);
  const xs = aralik(sutun, H * 0.008);
  if (!ys || !xs) return null;
  const r = { x0: xs[0] / W, x1: xs[1] / W, y0: ys[0] / H, y1: ys[1] / H };
  const alan = (r.x1 - r.x0) * (r.y1 - r.y0);
  return alan > 0.93 || alan < 0.01 ? null : r;
}

/**
 * Fotokopi gibi netleştirir (yerinde): kartın açık zemini beyaza çekilir, yazılar koyulaşır ve kenarları keskinleşir.
 * `r`: keskinleştirme yarıçapı (piksel).
 */
export function netlestir({ data, width: W, height: H }: Piksel, r: number): void {
  const n = W * H;
  const l = new Float32Array(n);
  const sayi = new Uint32Array(256);
  for (let i = 0; i < n; i++) {
    l[i] = data[i * 4] * 0.3 + data[i * 4 + 1] * 0.59 + data[i * 4 + 2] * 0.11;
    sayi[Math.round(l[i])]++;
  }
  const yuzde = (o: number) => {
    let t = 0;
    for (let v = 0; v < 256; v++) if ((t += sayi[v]) >= n * o) return v;
    return 255;
  };
  const koyu = Math.min(80, yuzde(0.02));
  const acik = Math.max(koyu + 90, Math.max(140, yuzde(0.6)));
  const kat = 246 / (acik - koyu);
  // Kutu ortalaması iki yönde: hızlı yumuşatma.
  const R = Math.max(1, Math.round(r));
  const orta = (g: Float32Array, dis: number, ic: number, ad: number, ai: number) => {
    const c = new Float32Array(n);
    for (let d = 0; d < dis; d++) {
      let t = 0;
      const al = (k: number) => g[d * ad + Math.min(ic - 1, Math.max(0, k)) * ai];
      for (let k = -R; k <= R; k++) t += al(k);
      for (let k = 0; k < ic; k++) {
        c[d * ad + k * ai] = t / (2 * R + 1);
        t += al(k + R + 1) - al(k - R);
      }
    }
    return c;
  };
  const b = orta(orta(l, H, W, W, 1), W, H, 1, W);
  for (let i = 0; i < n; i++) {
    const f = l[i] - b[i];
    // Küçük farklar kâğıdın dokusudur, büyütülmez.
    const k = Math.sign(f) * Math.max(0, Math.abs(f) - 4) * 1.1;
    for (let c = 0; c < 3; c++) data[i * 4 + c] = (data[i * 4 + c] + k - koyu) * kat;
  }
}

/** Dosyada yazan tarama çözünürlüğü (nokta/inç); yazmıyorsa ya da ekran değeriyse (72/96) `null`. */
export function dpiOku(b: Uint8Array): number | null {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  let dpi = 0;
  if (b.length > 24 && v.getUint32(0) === 0x89504e47) {
    for (let i = 8; i + 12 <= b.length; ) {
      const n = v.getUint32(i);
      const tur = String.fromCharCode(...b.subarray(i + 4, i + 8));
      if (tur === "pHYs" && i + 17 <= b.length) {
        if (b[i + 16] === 1) dpi = v.getUint32(i + 8) * 0.0254;
        break;
      }
      if (tur === "IDAT") break;
      i += 12 + n;
    }
  } else if (b.length > 18 && v.getUint16(0) === 0xffd8 && v.getUint16(2) === 0xffe0) {
    if (b[13] === 1) dpi = v.getUint16(14);
    else if (b[13] === 2) dpi = v.getUint16(14) * 2.54;
  }
  else if (b.length > 54 && b[0] === 0x42 && b[1] === 0x4d) dpi = v.getInt32(38, true) * 0.0254;
  dpi = Math.round(dpi);
  return dpi >= 100 && dpi <= 2400 ? dpi : null;
}

/** Kart gibi mi (kimlik, ehliyet): uzun kenarın kısaya oranı 85,6 / 54. */
export function kartMi(w: number, h: number) {
  const o = Math.max(w, h) / Math.min(w, h);
  return Math.abs(o / (KART.w / KART.h) - 1) < 0.05;
}

/** Uzun kenarı kimlik boyu olacak ölçek. */
export const kartOlcegi = (p: Pick<Parca, "bmp" | "k" | "kirp">) => {
  const { w, h } = boy(p);
  return (p.k * KART.w) / Math.max(w, h);
};

/** Resimleri yan yana ya da alt alta dizer; sığmıyorsa hepsini aynı oranda küçültür. */
export function diz(l: Parca[], yon: "yan" | "alt", PW: number, PH: number): Parca[] {
  if (!l.length) return l;
  const ara = 8;
  const pay = 12;
  const k0 = l.map(kutu);
  const uzun = k0.reduce((t, b) => t + (yon === "yan" ? b.w : b.h), 0);
  const kisa = Math.max(...k0.map((b) => (yon === "yan" ? b.h : b.w)));
  const [A, B] = yon === "yan" ? [PW, PH] : [PH, PW];
  const o = Math.min(1, (A - 2 * pay - ara * (l.length - 1)) / uzun, (B - 2 * pay) / kisa);
  // Yan yana olanlar kâğıdın üst kısmına, alt alta olanlar yukarıdan aşağı ortaya.
  let i = yon === "yan" ? (PW - uzun * o - ara * (l.length - 1)) / 2 : Math.min(25, (PH - uzun * o - ara * (l.length - 1)) / 2);
  const karsi = yon === "yan" ? Math.min(25 + (kisa * o) / 2, PH / 2) : PW / 2;
  return l.map((p, n) => {
    const e = (yon === "yan" ? k0[n].w : k0[n].h) * o;
    const m = i + e / 2;
    i += e + ara;
    return { ...p, k: p.k * o, x: yon === "yan" ? m : karsi, y: yon === "yan" ? karsi : m };
  });
}

/** PDF'e girecek resim: hazır JPEG ve kâğıttaki yeri. */
export interface PdfResim { jpeg: Uint8Array; px: number; py: number; x: number; y: number; w: number; h: number; rot: number }

/** Resmin birim karesini kâğıttaki yerine taşıyan PDF matrisi (nokta; y yukarı doğru). */
export function matris(r: Pick<PdfResim, "x" | "y" | "w" | "h" | "rot">, PH: number): number[] {
  const n = 72 / 25.4;
  const a = (r.rot * Math.PI) / 180;
  const u = [Math.cos(a) * r.w * n, -Math.sin(a) * r.w * n];
  const v = [Math.sin(a) * r.h * n, Math.cos(a) * r.h * n];
  return [u[0], u[1], v[0], v[1], r.x * n - (u[0] + v[0]) / 2, (PH - r.y) * n - (u[1] + v[1]) / 2];
}

/** Tek sayfalık PDF: her resim ayrı ve kendi çözünürlüğünde durur. */
export function pdfYaz(resimler: PdfResim[], PW: number, PH: number): Uint8Array {
  const n = 72 / 25.4;
  const f = (x: number) => (Math.abs(x) < 1e-4 ? "0" : x.toFixed(4));
  const enc = new TextEncoder();
  const parca: Uint8Array[] = [];
  const yer: number[] = [];
  let boyut = 0;
  const yaz = (x: string | Uint8Array) => {
    const b = typeof x === "string" ? enc.encode(x) : x;
    parca.push(b);
    boyut += b.length;
  };
  const nesne = (no: number, ic: string, akis?: Uint8Array) => {
    yer[no] = boyut;
    yaz(`${no} 0 obj\n${ic}\n`);
    if (akis) (yaz("stream\n"), yaz(akis), yaz("\nendstream\n"));
    yaz("endobj\n");
  };
  yaz("%PDF-1.4\n");
  yaz(new Uint8Array([37, 226, 227, 207, 211, 10]));
  const icerik = enc.encode(resimler.map((r, i) => `q ${matris(r, PH).map(f).join(" ")} cm /R${i} Do Q`).join("\n"));
  nesne(1, "<< /Type /Catalog /Pages 2 0 R >>");
  nesne(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
  nesne(3, `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${f(PW * n)} ${f(PH * n)}] /Contents 4 0 R /Resources << /XObject << ${resimler.map((_, i) => `/R${i} ${5 + i} 0 R`).join(" ")} >> >> >>`);
  nesne(4, `<< /Length ${icerik.length} >>`, icerik);
  resimler.forEach((r, i) =>
    nesne(5 + i, `<< /Type /XObject /Subtype /Image /Width ${r.px} /Height ${r.py} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${r.jpeg.length} >>`, r.jpeg),
  );
  const bas = boyut;
  const adet = 5 + resimler.length;
  yaz(`xref\n0 ${adet}\n0000000000 65535 f \n`);
  for (let i = 1; i < adet; i++) yaz(`${String(yer[i]).padStart(10, "0")} 00000 n \n`);
  yaz(`trailer\n<< /Size ${adet} /Root 1 0 R >>\nstartxref\n${bas}\n%%EOF\n`);
  const cikti = new Uint8Array(boyut);
  let i = 0;
  for (const p of parca) (cikti.set(p, i), (i += p.length));
  return cikti;
}
