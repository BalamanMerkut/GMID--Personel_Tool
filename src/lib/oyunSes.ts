// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Salon oyunlarının sesleri: dosya yok, hepsi o anda üretilir (Web Audio). Oyun menüsündeki anahtarla kapanır.
import { getJson } from "./settings.svelte";

export type OyunSesi = "kart" | "fis" | "tas" | "zar" | "para" | "tik" | "dur" | "sira" | "kazan" | "buyuk" | "kaybet" | "bardak";

export const SES_AYARI = "salon.ses";
export const sesAcik = () => getJson(SES_AYARI, true);

let ctx: AudioContext | null = null;
let ana: GainNode | null = null;
let hisirti: AudioBuffer | null = null;

function hazir(): AudioContext | null {
  try {
    if (!ctx) {
      ctx = new AudioContext();
      ana = ctx.createGain();
      ana.gain.value = 0.32;
      ana.connect(ctx.destination);
      hisirti = ctx.createBuffer(1, ctx.sampleRate / 2, ctx.sampleRate);
      const d = hisirti.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    }
    if (ctx.state === "suspended") void ctx.resume();
    return ctx;
  } catch {
    return null; // Ses aygıtı yok: oyun sessiz sürer.
  }
}

/** Sönen tek nota. */
function nota(c: AudioContext, t: number, hz: number, sure: number, guc: number, tip: OscillatorType = "sine", son = hz) {
  const o = c.createOscillator();
  const g = c.createGain();
  o.type = tip;
  o.frequency.setValueAtTime(hz, t);
  if (son !== hz) o.frequency.exponentialRampToValueAtTime(son, t + sure);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(guc, t + 0.005);
  g.gain.exponentialRampToValueAtTime(0.0001, t + sure);
  o.connect(g).connect(ana!);
  o.start(t);
  o.stop(t + sure + 0.02);
}

/** Süzülmüş kısa hışırtı (kâğıt, tahta, fiş gövdesi). */
function vurus(c: AudioContext, t: number, hz: number, q: number, sure: number, guc: number) {
  const s = c.createBufferSource();
  const f = c.createBiquadFilter();
  const g = c.createGain();
  s.buffer = hisirti;
  f.type = "bandpass";
  f.frequency.value = hz;
  f.Q.value = q;
  g.gain.setValueAtTime(guc, t);
  g.gain.exponentialRampToValueAtTime(0.0001, t + sure);
  s.connect(f).connect(g).connect(ana!);
  s.start(t, Math.random() * 0.2, sure + 0.02);
}

const CAL: Record<OyunSesi, (c: AudioContext, t: number) => void> = {
  kart: (c, t) => vurus(c, t, 3200, 0.8, 0.09, 0.7),
  fis: (c, t) => {
    for (const [d, hz] of [[0, 3900], [0.05, 4500], [0.09, 4100]]) {
      nota(c, t + d, hz, 0.05, 0.22, "triangle");
      vurus(c, t + d, hz, 6, 0.03, 0.35);
    }
  },
  tas: (c, t) => {
    vurus(c, t, 1500, 3, 0.05, 1);
    nota(c, t, 620, 0.06, 0.3, "triangle", 380);
  },
  zar: (c, t) => {
    for (const d of [0, 0.07, 0.13, 0.22, 0.29, 0.38]) vurus(c, t + d, 1100 + Math.random() * 900, 4, 0.05, 0.9 - d);
  },
  para: (c, t) => {
    nota(c, t, 2637, 0.7, 0.3);
    nota(c, t, 3951, 0.5, 0.16);
    nota(c, t, 5920, 0.25, 0.08);
  },
  tik: (c, t) => vurus(c, t, 2400, 5, 0.02, 0.5),
  dur: (c, t) => {
    nota(c, t, 190, 0.12, 0.7, "triangle", 90);
    vurus(c, t, 900, 2, 0.05, 0.6);
  },
  sira: (c, t) => {
    nota(c, t, 784, 0.18, 0.25);
    nota(c, t + 0.11, 1175, 0.28, 0.25);
  },
  bardak: (c, t) => {
    for (const [d, hz] of [[0, 2093], [0.13, 2489], [0.21, 2217]]) nota(c, t + d, hz, 0.22, 0.2, "sine");
  },
  kazan: (c, t) => [659, 831, 988, 1319].forEach((hz, i) => nota(c, t + i * 0.085, hz, 0.35, 0.3, "triangle")),
  buyuk: (c, t) => {
    [523, 659, 784, 1047, 784, 1047, 1319, 1568].forEach((hz, i) => nota(c, t + i * 0.1, hz, 0.45, 0.32, "triangle"));
    for (let i = 0; i < 14; i++) nota(c, t + 0.7 + i * 0.07, 2200 + Math.random() * 2200, 0.25, 0.14);
  },
  kaybet: (c, t) => nota(c, t, 247, 0.32, 0.2, "sine", 185),
};

/** Sesi çalar. `gecikme`: kaç ms sonra. */
export function ses(ad: OyunSesi, gecikme = 0) {
  if (!sesAcik()) return;
  const c = hazir();
  if (c) CAL[ad](c, c.currentTime + gecikme / 1000);
}

/** Dönen makara ya da çark: `sure` ms boyunca, giderek seyrekleşen tıkırtı. */
export function tikirti(sure: number, ilk = 55, son = 260) {
  if (!sesAcik()) return;
  const c = hazir();
  if (!c) return;
  for (let t = 0; t < sure; t += ilk + (son - ilk) * (t / sure) ** 2) CAL.tik(c, c.currentTime + t / 1000);
}
