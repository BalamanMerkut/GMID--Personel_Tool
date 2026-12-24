// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Dönem özetinin paylaşılabilir görseli (1080×1350): Wrapped ekranı ve hikâyenin son sayfası çizer.
import logoUrl from "../assets/gmid-logo.webp";
import { api } from "./api";
import { notify } from "./toast.svelte";
import type { Wrapped } from "./types";

export const W = 1080;
export const H = 1350;
export const AYLAR = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
export const GUNLER = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];

export const saatYazi = (s: number) => {
  const h = s / 3600;
  return h >= 10 ? `${Math.round(h)}` : h >= 1 ? h.toFixed(1).replace(".", ",") : `${Math.round(s / 60)} dk`;
};
export const saatBirim = (s: number) => (s / 3600 >= 1 ? " saat" : "");

function load(src: string): Promise<HTMLImageElement | null> {
  return new Promise((res) => {
    const img = new Image();
    img.onload = () => res(img);
    img.onerror = () => res(null);
    // Bilgisayardaki kapaklar da karta çizilip kaydedilebilsin.
    if (/^https?:/.test(src)) img.crossOrigin = "anonymous";
    img.src = src;
  });
}

function rr(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function cover(ctx: CanvasRenderingContext2D, img: HTMLImageElement, x: number, y: number, w: number, h: number) {
  // object-fit: cover
  const s = Math.max(w / img.width, h / img.height);
  const sw = w / s;
  const sh = h / s;
  ctx.drawImage(img, (img.width - sw) / 2, (img.height - sh) / 2, sw, sh, x, y, w, h);
}

function fit(ctx: CanvasRenderingContext2D, text: string, max: number) {
  if (ctx.measureText(text).width <= max) return text;
  let t = text;
  while (t.length > 1 && ctx.measureText(`${t}…`).width > max) t = t.slice(0, -1);
  return `${t}…`;
}

const GOLD = "#e3c270";
const TEXT = "#f1ede4";
const MUTED = "#a39e93";
const DISPLAY = "Montserrat, 'Segoe UI', sans-serif";
const BODY = "Inter, 'Segoe UI', sans-serif";

export async function ozetCiz(c: HTMLCanvasElement, w: Wrapped, title: string) {
  const ctx = c.getContext("2d");
  if (!ctx) return;
  const [logo, ...covers] = await Promise.all([load(logoUrl), ...w.top.map((t) => (t.cover ? load(api.resim(t.cover)!) : Promise.resolve(null)))]);
  c.width = W;
  c.height = H;

  // Zemin: gece rengi, sağ üstte altın parıltı.
  const bg = ctx.createLinearGradient(0, 0, 0, H);
  bg.addColorStop(0, "#101215");
  bg.addColorStop(1, "#18160f");
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, W, H);
  const glow = ctx.createRadialGradient(W - 120, 60, 10, W - 120, 60, 620);
  glow.addColorStop(0, "rgba(227,194,112,0.22)");
  glow.addColorStop(1, "rgba(227,194,112,0)");
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, W, H);

  const X = 72;
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = GOLD;
  ctx.font = `800 26px ${DISPLAY}`;
  ctx.letterSpacing = "6px";
  ctx.fillText("GMID WRAPPED", X, 100);
  ctx.letterSpacing = "0px";
  ctx.fillStyle = TEXT;
  ctx.font = `800 68px ${DISPLAY}`;
  ctx.fillText(title, X, 170);
  if (logo) ctx.drawImage(logo, W - X - 110, 56, 110, 110);

  // Ana sayı
  ctx.fillStyle = GOLD;
  ctx.font = `900 150px ${DISPLAY}`;
  const big = w.totalSeconds ? saatYazi(w.totalSeconds) : "0";
  ctx.fillText(big, X - 6, 330);
  const bw = ctx.measureText(big).width;
  ctx.fillStyle = TEXT;
  ctx.font = `700 44px ${DISPLAY}`;
  ctx.fillText(w.totalSeconds >= 3600 ? "saat oyun" : w.totalSeconds ? "oyun" : "saat oyun", X + bw + 18, 330);
  ctx.fillStyle = MUTED;
  ctx.font = `500 30px ${BODY}`;
  ctx.fillText(
    w.totalSeconds ? `${w.sessions} oturum · ${w.daysPlayed} gün · ${w.distinctGames} farklı oyun` : "Bu dönemde oyun kaydı yok",
    X,
    380,
  );

  // En çok oynananlar
  let y = 448;
  ctx.fillStyle = GOLD;
  ctx.font = `800 22px ${DISPLAY}`;
  ctx.letterSpacing = "4px";
  ctx.fillText("EN ÇOK OYNADIKLARIN", X, y);
  ctx.letterSpacing = "0px";
  y += 22;
  const max = w.top[0]?.seconds || 1;
  const rowH = 84;
  w.top.forEach((t, i) => {
    const top = y + i * rowH;
    const img = covers[i];
    ctx.save();
    rr(ctx, X, top, 58, 74, 9);
    ctx.clip();
    if (img) cover(ctx, img, X, top, 58, 74);
    else {
      ctx.fillStyle = "#2a2d33";
      ctx.fillRect(X, top, 58, 74);
      ctx.fillStyle = MUTED;
      ctx.font = `800 28px ${DISPLAY}`;
      ctx.textAlign = "center";
      ctx.fillText(t.name.slice(0, 1).toUpperCase(), X + 29, top + 48);
      ctx.textAlign = "left";
    }
    ctx.restore();
    const tx = X + 82;
    ctx.fillStyle = MUTED;
    ctx.font = `700 24px ${DISPLAY}`;
    ctx.fillText(`${i + 1}`, tx, top + 32);
    ctx.fillStyle = TEXT;
    ctx.font = `700 31px ${DISPLAY}`;
    ctx.fillText(fit(ctx, t.name, 600), tx + 34, top + 32);
    ctx.fillStyle = TEXT;
    ctx.font = `700 28px ${BODY}`;
    ctx.textAlign = "right";
    ctx.fillText(`${saatYazi(t.seconds)}${saatBirim(t.seconds)}`, W - X, top + 32);
    ctx.textAlign = "left";
    // Çubuk: tek renk (altın), uzunluk = süre.
    const bx = tx + 34;
    const full = W - X - bx;
    ctx.fillStyle = "rgba(255,255,255,0.07)";
    rr(ctx, bx, top + 50, full, 9, 4.5);
    ctx.fill();
    ctx.fillStyle = GOLD;
    rr(ctx, bx, top + 50, Math.max(9, (full * t.seconds) / max), 9, 4.5);
    ctx.fill();
  });
  y += Math.max(1, w.top.length) * rowH + 6;

  // Rozetler
  if (w.badges.length) {
    let bx = X;
    w.badges.forEach((b) => {
      ctx.font = `800 26px ${DISPLAY}`;
      const tw = ctx.measureText(`★ ${b.title}`).width + 40;
      if (bx + tw > W - X) return;
      ctx.fillStyle = "rgba(227,194,112,0.14)";
      ctx.strokeStyle = "rgba(227,194,112,0.6)";
      ctx.lineWidth = 2;
      rr(ctx, bx, y, tw, 52, 26);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = GOLD;
      ctx.fillText(`★ ${b.title}`, bx + 20, y + 35);
      bx += tw + 14;
    });
    ctx.fillStyle = MUTED;
    ctx.font = `500 22px ${BODY}`;
    // Açıklamalar en çok iki satır: parça parça dizilir, sığmayan ikinci satırda "…" ile kesilir.
    const lines = [""];
    for (const d of w.badges.map((b) => b.desc)) {
      const cur = lines[lines.length - 1];
      const next = cur ? `${cur} · ${d}` : d;
      if (!cur || ctx.measureText(next).width <= W - 2 * X || lines.length === 2) lines[lines.length - 1] = next;
      else lines.push(d);
    }
    lines.forEach((l, i) => ctx.fillText(fit(ctx, l, W - 2 * X), X, y + 84 + i * 28));
    y += lines.length === 2 ? 126 : 112;
  }

  // Kutular (3 × 2)
  const peak = w.hours.reduce((best, v, i, a) => (v > a[best] ? i : best), 0);
  const tiles: [string, string, string][] = [
    ["EN UZUN OTURUM", w.longest ? `${saatYazi(w.longest.seconds)}${saatBirim(w.longest.seconds)}` : "—", w.longest?.game ?? ""],
    ["EN SEVDİĞİN GÜN", w.bestWeekday != null ? GUNLER[w.bestWeekday] : "—", w.weekendShare >= 0.5 ? "hafta sonu oyuncusu" : ""],
    ["EN SEVDİĞİN SAAT", w.totalSeconds ? `${String(peak).padStart(2, "0")}:00` : "—", !w.totalSeconds ? "" : peak < 5 ? "gece kuşu" : peak < 12 ? "sabahçı" : peak < 18 ? "gündüz oyuncusu" : "akşam oyuncusu"],
    ["PUANLADIĞIN OYUN", `${w.ratedGames}`, w.bestGame ? `en iyisi ${w.bestGame[0]} · ${w.bestGame[1].toFixed(1).replace(".", ",")}` : ""],
    ["İZLEDİĞİN FİLM / DİZİ", `${w.titlesWatched}`, w.bestTitle ? `en iyisi ${w.bestTitle[0]}` : ""],
    ["KLİP · VİDEO", `${w.clips} · ${w.downloads}`, w.newGames ? `${w.newGames} yeni oyun` : ""],
  ];
  const gap = 14;
  const tw = (W - 2 * X - 2 * gap) / 3;
  const th = 118;
  tiles.forEach(([k, v, s], i) => {
    const tx = X + (i % 3) * (tw + gap);
    const ty = y + Math.floor(i / 3) * (th + gap);
    ctx.fillStyle = "rgba(255,255,255,0.045)";
    rr(ctx, tx, ty, tw, th, 18);
    ctx.fill();
    ctx.fillStyle = MUTED;
    ctx.font = `700 15px ${DISPLAY}`;
    ctx.letterSpacing = "1.5px";
    ctx.fillText(fit(ctx, k, tw - 36), tx + 20, ty + 32);
    ctx.letterSpacing = "0px";
    ctx.fillStyle = TEXT;
    ctx.font = `800 36px ${DISPLAY}`;
    ctx.fillText(fit(ctx, v, tw - 36), tx + 20, ty + 76);
    ctx.fillStyle = MUTED;
    ctx.font = `500 19px ${BODY}`;
    ctx.fillText(fit(ctx, s, tw - 36), tx + 20, ty + 104);
  });

  ctx.fillStyle = "rgba(241,237,228,0.45)";
  ctx.font = `600 20px ${BODY}`;
  ctx.fillText("GMID Tool · Merkut Studios", X, H - 40);
  ctx.textAlign = "right";
  ctx.fillText("Game Mansion In Discord", W - X, H - 40);
  ctx.textAlign = "left";
}

export async function ozetKaydet(c: HTMLCanvasElement, ad: string) {
  try {
    await api.wrapped.save(ad, c.toDataURL("image/png"));
    notify("Kaydedildi · Ozetler klasörü", "check");
  } catch (e) {
    notify(String(e), "info");
  }
}

export async function ozetKopyala(c: HTMLCanvasElement) {
  try {
    const blob = await new Promise<Blob | null>((r) => c.toBlob(r, "image/png"));
    if (!blob) throw new Error("Görsel oluşturulamadı");
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    notify("Panoya kopyalandı · Discord'da Ctrl+V", "check");
  } catch {
    notify("Panoya kopyalanamadı; Kaydet'i kullan", "info");
  }
}

/** Hikâyenin öne çıktığı günler (15 Aralık – 31 Ocak) hangi yılın özeti; başka zaman `null`. */
export function hikayeYili(t = new Date()): number | null {
  if (t.getMonth() === 11 && t.getDate() >= 15) return t.getFullYear();
  return t.getMonth() === 0 ? t.getFullYear() - 1 : null;
}
