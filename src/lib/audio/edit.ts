// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Ses düzenleyicinin işlemleri: hepsi yeni bir AudioBuffer döner (geri al için eskisi saklanır).
// Aralıklar örnek (sample) cinsindendir: [a, b).

export type Buf = AudioBuffer;

function make(channels: number, length: number, rate: number): Buf {
  return new AudioBuffer({ numberOfChannels: channels, length: Math.max(1, length), sampleRate: rate });
}

function clone(b: Buf): Buf {
  const o = make(b.numberOfChannels, b.length, b.sampleRate);
  for (let c = 0; c < b.numberOfChannels; c++) o.copyToChannel(b.getChannelData(c), c);
  return o;
}

function clamp(b: Buf, a: number, z: number): [number, number] {
  const x = Math.max(0, Math.min(b.length, Math.round(Math.min(a, z))));
  const y = Math.max(0, Math.min(b.length, Math.round(Math.max(a, z))));
  return [x, y];
}

/** Ek yerlerinde tık sesi olmasın diye kısa yumuşatma (örnek sayısı). */
const ramp = (rate: number) => Math.round(rate * 0.004);

/** Seçili aralığı siler. */
export function cut(b: Buf, a: number, z: number): Buf {
  [a, z] = clamp(b, a, z);
  const o = make(b.numberOfChannels, b.length - (z - a), b.sampleRate);
  const r = Math.min(ramp(b.sampleRate), a, b.length - z);
  for (let c = 0; c < b.numberOfChannels; c++) {
    const s = b.getChannelData(c);
    const d = o.getChannelData(c);
    d.set(s.subarray(0, a), 0);
    d.set(s.subarray(z), a);
    for (let i = 0; i < r; i++) {
      const k = i / r;
      d[a - r + i] *= 1 - k * 0.5;
      d[a + i] *= 0.5 + k * 0.5;
    }
  }
  return o;
}

/** Yalnız seçili aralık kalır. */
export function crop(b: Buf, a: number, z: number): Buf {
  [a, z] = clamp(b, a, z);
  return slice(b, a, z);
}

export function slice(b: Buf, a: number, z: number): Buf {
  [a, z] = clamp(b, a, z);
  const o = make(b.numberOfChannels, z - a, b.sampleRate);
  for (let c = 0; c < b.numberOfChannels; c++) o.copyToChannel(b.getChannelData(c).subarray(a, z), c);
  return o;
}

/** [a, z) aralığını `seg` ile değiştirir (uzunluk farklı olabilir; ör. hız değişince). */
export function splice(b: Buf, a: number, z: number, seg: Buf): Buf {
  [a, z] = clamp(b, a, z);
  const o = make(b.numberOfChannels, b.length - (z - a) + seg.length, b.sampleRate);
  for (let c = 0; c < b.numberOfChannels; c++) {
    const s = b.getChannelData(c);
    const d = o.getChannelData(c);
    d.set(s.subarray(0, a), 0);
    d.set(seg.getChannelData(Math.min(c, seg.numberOfChannels - 1)), a);
    d.set(s.subarray(z), a + seg.length);
  }
  return o;
}

/** Aralığa örnek örnek bir işlem uygular; kenarlarda kısa geçişle. */
function apply(b: Buf, a: number, z: number, f: (x: number, i: number, n: number) => number, edges = true): Buf {
  [a, z] = clamp(b, a, z);
  const o = clone(b);
  const n = z - a;
  const r = edges ? Math.min(ramp(b.sampleRate), Math.floor(n / 2)) : 0;
  for (let c = 0; c < o.numberOfChannels; c++) {
    const d = o.getChannelData(c);
    for (let i = 0; i < n; i++) {
      const x = d[a + i];
      const y = f(x, i, n);
      const k = r && i < r ? i / r : r && i >= n - r ? (n - 1 - i) / r : 1;
      d[a + i] = x + (y - x) * k;
    }
  }
  return o;
}

export function silence(b: Buf, a: number, z: number): Buf {
  return apply(b, a, z, () => 0);
}

export function gain(b: Buf, a: number, z: number, db: number): Buf {
  const g = Math.pow(10, db / 20);
  return apply(b, a, z, (x) => Math.max(-1, Math.min(1, x * g)));
}

/** Yavaş açılış (`in`) ya da yavaş kapanış (`out`). */
export function fade(b: Buf, a: number, z: number, dir: "in" | "out"): Buf {
  return apply(
    b,
    a,
    z,
    (x, i, n) => {
      const t = n > 1 ? i / (n - 1) : 1;
      const k = Math.sin(((dir === "in" ? t : 1 - t) * Math.PI) / 2);
      return x * k * k;
    },
    false,
  );
}

/** En yüksek nokta −1 dB olacak şekilde sesi yükseltir/alçaltır. */
export function normalize(b: Buf, a: number, z: number): Buf {
  const p = peak(b, a, z);
  if (p < 1e-5) return b;
  return gain(b, a, z, 20 * Math.log10(0.891 / p));
}

export function peak(b: Buf, a: number, z: number): number {
  [a, z] = clamp(b, a, z);
  let m = 0;
  for (let c = 0; c < b.numberOfChannels; c++) {
    const d = b.getChannelData(c);
    for (let i = a; i < z; i++) {
      const v = Math.abs(d[i]);
      if (v > m) m = v;
    }
  }
  return m;
}

export function reverse(b: Buf, a: number, z: number): Buf {
  [a, z] = clamp(b, a, z);
  const o = clone(b);
  for (let c = 0; c < o.numberOfChannels; c++) o.getChannelData(c).subarray(a, z).reverse();
  return o;
}

/** Dalga formu için blok blok en küçük/en büyük değerler (kanallar birleşik). */
export type Peaks = { block: number; min: Float32Array; max: Float32Array };
export function peaks(b: Buf, block = 256): Peaks {
  const n = Math.ceil(b.length / block);
  const min = new Float32Array(n);
  const max = new Float32Array(n);
  min.fill(1);
  max.fill(-1);
  for (let c = 0; c < b.numberOfChannels; c++) {
    const d = b.getChannelData(c);
    for (let i = 0; i < d.length; i++) {
      const j = (i / block) | 0;
      const v = d[i];
      if (v < min[j]) min[j] = v;
      if (v > max[j]) max[j] = v;
    }
  }
  return { block, min, max };
}

/** 16 bit PCM WAV. */
export function toWav(b: Buf): ArrayBuffer {
  const ch = b.numberOfChannels;
  const n = b.length;
  const out = new ArrayBuffer(44 + n * ch * 2);
  const v = new DataView(out);
  const str = (o: number, s: string) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  str(0, "RIFF");
  v.setUint32(4, 36 + n * ch * 2, true);
  str(8, "WAVE");
  str(12, "fmt ");
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, ch, true);
  v.setUint32(24, b.sampleRate, true);
  v.setUint32(28, b.sampleRate * ch * 2, true);
  v.setUint16(32, ch * 2, true);
  v.setUint16(34, 16, true);
  str(36, "data");
  v.setUint32(40, n * ch * 2, true);
  const data = [...Array(ch)].map((_, c) => b.getChannelData(c));
  const pcm = new Int16Array(out, 44);
  for (let i = 0, k = 0; i < n; i++)
    for (let c = 0; c < ch; c++, k++) {
      const s = Math.max(-1, Math.min(1, data[c][i]));
      pcm[k] = s < 0 ? s * 0x8000 : s * 0x7fff;
    }
  return out;
}

/** 16 bit PCM WAV'ı örnek hızını değiştirmeden okur (decodeAudioData cihaz hızına çevirirdi). */
export function fromWav(buf: ArrayBuffer): Buf {
  const v = new DataView(buf);
  const tag = (o: number) => String.fromCharCode(v.getUint8(o), v.getUint8(o + 1), v.getUint8(o + 2), v.getUint8(o + 3));
  if (tag(0) !== "RIFF" || tag(8) !== "WAVE") throw new Error("WAV değil");
  let o = 12;
  let ch = 2;
  let rate = 48000;
  let bits = 16;
  while (o + 8 <= v.byteLength) {
    const id = tag(o);
    let size = v.getUint32(o + 4, true);
    if (id === "fmt ") {
      ch = v.getUint16(o + 10, true);
      rate = v.getUint32(o + 12, true);
      bits = v.getUint16(o + 22, true);
    } else if (id === "data") {
      if (bits !== 16) throw new Error("Desteklenmeyen WAV");
      // Akıştan gelen WAV'da boyut bilinmeyebilir (0xFFFFFFFF): dosya sonuna kadar.
      if (size === 0xffffffff || o + 8 + size > v.byteLength) size = v.byteLength - o - 8;
      const n = Math.floor(size / (2 * ch));
      const b = make(ch, n, rate);
      const at = o + 8;
      const pcm = at % 2 ? new Int16Array(buf.slice(at, at + n * ch * 2)) : new Int16Array(buf, at, n * ch);
      const data = [...Array(ch)].map((_, c) => b.getChannelData(c));
      for (let i = 0, k = 0; i < n; i++) for (let c = 0; c < ch; c++, k++) data[c][i] = pcm[k] / 0x8000;
      return b;
    }
    o += 8 + size + (size & 1);
  }
  throw new Error("WAV'da ses yok");
}
