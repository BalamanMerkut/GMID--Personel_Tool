// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// İndirmelerin uygulama genelindeki durumu: üst çubuktaki gösterge, menü rozeti, Giriş Salonu ve
// Video İndirici ekranı aynı listeyi kullanır.
import { api } from "./api";
import { on } from "./bus";
import type { Clip, Download, Live } from "./types";

/** Listeler ham tutulur: yüzlerce kaydın her alanı ayrı ayrı izlenmez, bütün olarak değiştirilir. */
class Downloads {
  list = $state.raw<Download[]>([]);
  live = $state.raw<Record<string, Live>>({});
  loaded = $state(false);
}
export const downloads = new Downloads();

const ACTIVE = new Set(["queued", "retrying", "downloading", "processing"]);

export function isActive(d: Download): boolean {
  return ACTIVE.has(d.status);
}

/** Üst çubuk için: kaç tane iniyor, ortalama yüzde. */
export function activeSummary(): { count: number; percent: number } {
  const active = downloads.list.filter(isActive);
  if (!active.length) return { count: 0, percent: 0 };
  const sum = active.reduce((s, d) => s + (downloads.live[d.id]?.progress ?? d.progress), 0);
  return { count: active.length, percent: Math.round((sum / active.length) * 100) };
}

/** Değişmeyen kayıtların nesnesi korunur; ekranda yalnız gerçekten değişen satır yeniden çizilir. */
function merge(next: Download[]): Download[] {
  const old = new Map(downloads.list.map((d) => [d.id, d]));
  let same = next.length === downloads.list.length;
  const out = next.map((d, i) => {
    const o = old.get(d.id);
    const keep = o && (Object.keys(d) as (keyof Download)[]).every((k) => o[k] === d[k]) ? o : d;
    if (keep !== downloads.list[i]) same = false;
    return keep;
  });
  return same ? downloads.list : out;
}

let running = false;
let again = false;
/** Art arda gelen değişiklikler (uzun bir liste inerken) tek tazelemede toplanır. */
async function reload() {
  if (running) {
    again = true;
    return;
  }
  running = true;
  try {
    downloads.list = merge(await api.videos.list());
    const live = await api.videos.live();
    downloads.live = Object.fromEntries(live.map((l) => [l.id, l]));
    downloads.loaded = true;
  } catch (e) {
    console.error(e);
  } finally {
    running = false;
    if (again) {
      again = false;
      setTimeout(() => void reload(), 250);
    }
  }
}

let started = false;

/** Bir kez çağrılır (ana pencere açılınca). */
export function startDownloadsSync(): () => void {
  if (started) return () => {};
  started = true;
  void reload();
  // Pencereye dönünce (ör. Gezgin'de dosya silindikten sonra) liste tazelenir; dosyası silinen video kalkar.
  let last = Date.now();
  const onFocus = () => {
    if (Date.now() - last < 3000) return;
    last = Date.now();
    void reload();
  };
  window.addEventListener("focus", onFocus);
  const stops = [
    on("downloads-changed", () => void reload()),
    on<Live[]>("downloads-progress", (live) => {
      downloads.live = Object.fromEntries(live.map((l) => [l.id, l]));
    }),
  ];
  return () => {
    started = false;
    window.removeEventListener("focus", onFocus);
    stops.forEach((s) => void s.then((f) => f()));
  };
}

export function formatSpeed(bps: number | null | undefined): string {
  if (!bps) return "";
  if (bps < 1024 * 1024) return `${Math.round(bps / 1024)} KB/sn`;
  return `${(bps / 1024 / 1024).toFixed(1)} MB/sn`;
}

export function formatEta(sec: number | null | undefined): string {
  if (sec == null) return "";
  if (sec < 60) return `${sec} sn`;
  if (sec < 3600) return `${Math.floor(sec / 60)} dk ${sec % 60} sn`;
  return `${Math.floor(sec / 3600)} sa ${Math.floor((sec % 3600) / 60)} dk`;
}

export function formatDuration(sec: number | null | undefined): string {
  if (!sec) return "";
  const s = Math.round(sec);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${r}` : `${m}:${r}`;
}

/** Site adı → kısa görünen ad ve sekme. */
export function siteLabel(site: string): string {
  const s = site.toLowerCase();
  if (s.startsWith("youtube")) return "YouTube";
  if (s.startsWith("twitter")) return "X";
  if (s.startsWith("instagram")) return "Instagram";
  if (s.startsWith("tiktok")) return "TikTok";
  if (s === "generic") return "Diğer";
  return site;
}

/** İndirilen videoyu kırpma penceresi (ClipTrim) için klip gibi gösterir (kimlik "dl:…"). */
export function downloadAsClip(d: Download): Clip {
  const h = parseInt(d.quality, 10);
  return {
    id: `dl:${d.id}`,
    path: d.filePath ?? "",
    name: d.title,
    kind: "clip",
    source: "folder",
    gameId: null,
    gameHint: null,
    title: d.title,
    size: d.size ?? 0,
    duration: d.duration ?? null,
    width: null,
    height: Number.isFinite(h) ? h : null,
    thumb: null,
    favorite: false,
    createdAt: d.createdAt,
  };
}
