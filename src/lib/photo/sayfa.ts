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
export function kenarBul(d: { data: Uint8ClampedArray; width: number; height: number }): Kirp | null {
  const { data, width: W, height: H } = d;
  if (W < 20 || H < 20) return null;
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
