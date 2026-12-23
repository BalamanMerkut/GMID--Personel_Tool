// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID Tool eklentisi — arka plan. Uygulamayla sadece bu bilgisayardaki köprü üzerinden konuşur.
//
// Videoyu iki yoldan bulur:
//  1) Sayfanın adresi: yt-dlp 1800'den fazla siteyi tanır (YouTube, X, Instagram, TikTok, Twitch…).
//  2) Yakalanan kaynak: sayfa tanınmıyorsa, oynatıcının indirdiği video dosyası ya da yayın listesi
//     (mp4, webm, m3u8, mpd) ağ trafiğinden yakalanır ve sayfa bilgisiyle (Referer) indirilir.
const PORTS = [47913, 47914, 47915, 47916, 47917];
// Giriş isteyen bu sitelerde sayfa bağlantısıyla indirirken o sitenin çerezleri geçici olarak verilir.
const COOKIE_SITES = ["instagram.com", "x.com", "twitter.com", "facebook.com"];
// Bu sitelerin kendi oynatıcı parçalarını yakalamaya gerek yok: yt-dlp sayfa adresinden indirir.
const SKIP_MEDIA_HOSTS = ["googlevideo.com", "youtube.com", "ytimg.com", "twimg.com", "cdninstagram.com", "fbcdn.net",
  "tiktok.com", "tiktokcdn.com", "tiktokcdn-us.com", "tiktokcdn-eu.com", "tiktokv.com", "tiktokv.us", "tiktokv.eu", "ibytedtos.com", "byteoversea.com"];
// Bu sitelerde oynatıcının dosyası tek başına inmez (imzalı, çereze bağlı): yalnızca gönderi bağlantısıyla.
const PAGE_ONLY = ["tiktok.com"];
const QUALITIES = [
  ["auto", "En iyi (1080p'ye kadar)"],
  ["720", "720p"],
  ["480", "480p"],
  ["mp3", "Sadece ses (MP3)"],
];

let base = null;

async function token() {
  return (await chrome.storage.local.get("token")).token || null;
}

async function ping(url) {
  try {
    const r = await fetch(url + "/v1/ping", { signal: AbortSignal.timeout(800) });
    const j = await r.json();
    return j.app === "GMID Tool" ? j : null;
  } catch {
    return null;
  }
}

async function findBase() {
  if (base && (await ping(base))) return base;
  base = null;
  for (const p of PORTS) {
    const url = `http://127.0.0.1:${p}`;
    if (await ping(url)) return (base = url);
  }
  return null;
}

async function api(path, body) {
  const b = await findBase();
  if (!b) throw new Error("APP_CLOSED");
  const t = await token();
  const r = await fetch(b + path, {
    method: body ? "POST" : "GET",
    headers: { "Content-Type": "application/json", ...(t ? { Authorization: "Bearer " + t } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const j = await r.json().catch(() => ({}));
  if (r.status === 401) {
    await chrome.storage.local.remove("token");
    throw new Error("NOT_PAIRED");
  }
  if (!r.ok) throw new Error(j.error || "HTTP " + r.status);
  return j;
}

// ---------------------------------------------------------------- yakalanan kaynaklar

/** Sekme kimliği → [{ url, kind, size, frameUrl, time }] (tarayıcı kapanınca silinir) */
const media = new Map();
/** Sekme kimliği → ana listelerin alt listeleri (ayrı video sayılmaz). */
const kids = new Map();
/** Sekme kimliği → [{ url, lang }]: oynatıcının ayrıca yüklediği altyazı dosyaları (film siteleri). */
const subs = new Map();

// Tarayıcı, eklentinin arka planını yarım dakika boş kalınca kapatır ve bellektekiler silinir. Film bir süre
// duraklatılınca "video bulunamadı" denmesin diye yakalananlar oturum belleğinde de durur (diske yazılmaz).
const hazir = chrome.storage.session.get("yakalanan").then(
  ({ yakalanan: y }) => {
    for (const [k, v] of y?.media || []) media.set(k, v);
    for (const [k, v] of y?.kids || []) kids.set(k, new Set(v));
    for (const [k, v] of y?.subs || []) subs.set(k, v);
  },
  () => {},
);
let saklanacak = 0;
function sakla() {
  if (saklanacak) return;
  saklanacak = setTimeout(() => {
    saklanacak = 0;
    const yakalanan = { media: [...media], kids: [...kids].map(([k, v]) => [k, [...v]]), subs: [...subs] };
    chrome.storage.session.set({ yakalanan }).catch(() => {});
  }, 200);
}

function unut(tabId) {
  const vardi = [media, subs, kids].map((m) => m.delete(tabId)).some(Boolean);
  if (vardi) sakla();
}

/** Altyazı adresinden dil tahmini: ".../tr.vtt", "turkce", "eng"… */
function guessLang(url) {
  let path = url.toLowerCase();
  try {
    path = decodeURIComponent(new URL(url).pathname + "?" + new URL(url).search).toLowerCase();
  } catch {
    /* adres olduğu gibi */
  }
  if (/(^|[^a-z])(tr|tur|turkce|türkçe|turkish|trk)([^a-z]|$)/.test(path)) return "tr";
  if (/(^|[^a-z])(en|eng|english|ingilizce)([^a-z]|$)/.test(path)) return "en";
  return "und";
}

function subsFor(tabId) {
  return (subs.get(tabId) || []).map(({ url, lang }) => ({ url, lang }));
}

function hostOf(url) {
  try {
    return new URL(url).hostname;
  } catch {
    return "";
  }
}

function kindOf(url, type) {
  const path = url.split(/[?#]/)[0].toLowerCase();
  type = (type || "").toLowerCase();
  if (path.endsWith(".m3u8") || type.includes("mpegurl")) return "hls";
  if (path.endsWith(".mpd") || type.includes("dash+xml")) return "dash";
  // Parça dosyaları (yayının küçük parçaları) değil, tam dosyalar.
  if (/\.(ts|m4s|aac|vtt|webvtt)$/.test(path) || type.includes("mp2t")) return null;
  if (/\.(mp4|webm|mov|m4v|mkv|flv)$/.test(path) || type.startsWith("video/")) return "file";
  return null;
}

chrome.webRequest.onHeadersReceived.addListener(
  (d) => {
    if (d.tabId < 0 || d.statusCode >= 400) return;
    const host = hostOf(d.url);
    if (!host || SKIP_MEDIA_HOSTS.some((h) => host === h || host.endsWith("." + h))) return;
    const header = (n) => d.responseHeaders?.find((h) => h.name.toLowerCase() === n)?.value || "";
    const kind = kindOf(d.url, header("content-type"));
    if (!kind) return;
    const size = Number(header("content-range").split("/")[1] || header("content-length")) || 0;
    // Reklam ve önizleme gibi çok küçük dosyalar sayılmaz.
    if (kind === "file" && size && size < 400 * 1024) return;
    const item = { url: d.url, kind, size, frameId: d.frameId, time: Date.now() };
    void hazir.then(() => addMedia(d.tabId, item));
  },
  { urls: ["<all_urls>"], types: ["media", "xmlhttprequest", "other"] },
  ["responseHeaders"],
);

// Yeni sayfa açılınca (yenilemede de: eski bağlantıların süresi geçmiş olabilir) o sekmenin listesi sıfırlanır.
const yeniSayfa = (tabId) => hazir.then(() => {
  unut(tabId);
  updateBadge(tabId);
});
chrome.webNavigation.onCommitted.addListener((d) => {
  if (d.frameId === 0) void yeniSayfa(d.tabId);
});
// Sayfayı yenilemeden adres değiştiren siteler.
chrome.tabs.onUpdated.addListener((tabId, info) => {
  if (info.status === "loading" && info.url) void yeniSayfa(tabId);
});
chrome.tabs.onRemoved.addListener((tabId) => void hazir.then(() => unut(tabId)));

function updateBadge(tabId) {
  const n = mediaOf(tabId).length;
  chrome.action.setBadgeBackgroundColor({ color: "#E3C270", tabId });
  chrome.action.setBadgeText({ text: n ? String(n) : "", tabId }).catch(() => {});
}

/** Kaynağı isteyen çerçevenin (iframe) adresi: gömülü oynatıcılar Referer olarak bunu bekler. */
async function frameUrl(tabId, frameId) {
  if (!frameId) return null;
  try {
    const f = await chrome.webNavigation.getFrame({ tabId, frameId });
    return f && /^https?:/.test(f.url) ? f.url : null;
  } catch {
    return null;
  }
}

/** En umut verici kaynak önce: ana yayın listesi (HLS/DASH), sonra en büyük dosya. */
function candidates(tabId) {
  const rank = { hls: 3, dash: 2, file: 1 };
  return mediaOf(tabId).sort(
    (a, b) => rank[b.kind] - rank[a.kind] || !!b.master - !!a.master || b.size - a.size || b.time - a.time,
  );
}

/** Yakalananlar; ana listesi de yakalanmış alt listeler (tek kalite, ses, altyazı) hariç. */
function mediaOf(tabId) {
  const k = kids.get(tabId);
  return (media.get(tabId) || []).filter((m) => !k || !k.has(m.url.split("#")[0]));
}

function addMedia(tabId, item) {
  if (!item.master && kids.get(tabId)?.has(item.url.split("#")[0])) return;
  const list = media.get(tabId) || [];
  const old = list.find((m) => m.url === item.url);
  if (old) {
    if (item.master) old.master = true;
    return sakla();
  }
  list.push(item);
  media.set(tabId, list.slice(-30));
  sakla();
  updateBadge(tabId);
}

// ---------------------------------------------------------------- çözümleme ve indirme

function cookieSite(url) {
  const host = hostOf(url);
  return COOKIE_SITES.find((d) => host === d || host.endsWith("." + d)) || null;
}

function netscape(list) {
  const lines = ["# Netscape HTTP Cookie File"];
  for (const c of list) {
    const domain = c.hostOnly ? c.domain : c.domain.startsWith(".") ? c.domain : "." + c.domain;
    lines.push([domain, c.hostOnly ? "FALSE" : "TRUE", c.path, c.secure ? "TRUE" : "FALSE",
      Math.floor(c.expirationDate || 0), c.name, c.value].join("\t"));
  }
  return lines.join("\n") + "\n";
}

/**
 * İndirme için çerezler: giriş isteyen sitelerde sayfanın, yakalanan kaynaklarda ise kaynağın
 * kendi alan adının çerezleri. Başka hiçbir sitenin çerezi gönderilmez.
 */
async function cookiesFor(url, fromMedia) {
  let list = [];
  if (fromMedia) list = await chrome.cookies.getAll({ url });
  else {
    const site = cookieSite(url);
    if (site) list = await chrome.cookies.getAll({ domain: site });
  }
  return list.length ? netscape(list) : null;
}

/**
 * Önce sayfa adresini dener; tanınmazsa yakalanan kaynakları sırayla dener.
 * Dönen: { kind, …probe, url, context, from: "page"|"media", mediaCount }
 */
async function smartProbe({ tabId, pageUrl, frameUrl: senderFrame, title, wholeList, src, hint }) {
  const tries = [];
  const fail = (e) => {
    if (["APP_CLOSED", "NOT_PAIRED"].includes(e.message) || e.message.includes("araçları kur")) throw e;
    tries.push(e.message);
  };
  // Akıştaki videonun kendi gönderisi (X, Instagram, YouTube ana sayfa): en güvenilir yol.
  if (hint && /^https?:/.test(hint)) {
    try {
      const p = await api("/v1/probe", { url: hint, wholeList: !!wholeList });
      return { ...p, url: p.url || hint, context: null, from: "page", mediaCount: mediaOf(tabId).length };
    } catch (e) {
      fail(e);
    }
  }
  const pageOnly = PAGE_ONLY.some((h) => hostOf(pageUrl) === h || hostOf(pageUrl).endsWith("." + h));
  // Üstünde durulan videonun kendi dosyası görünüyorsa (blob değilse) önce o.
  if (src && /^https?:/.test(src) && !wholeList && !pageOnly) {
    const context = { referer: senderFrame || pageUrl, userAgent: navigator.userAgent, title };
    try {
      const p = await api("/v1/probe", { url: src, context });
      return { ...p, url: src, context, from: "media", mediaCount: mediaOf(tabId).length, pageLink: true };
    } catch (e) {
      fail(e);
    }
  }
  const embed = senderFrame && senderFrame !== pageUrl && /^https?:/.test(senderFrame) ? senderFrame : null;
  for (const u of [pageUrl, embed]) {
    if (!u || !/^https?:/.test(u)) continue;
    try {
      const p = await api("/v1/probe", { url: u, wholeList: !!wholeList });
      return { ...p, url: p.url || u, context: null, from: "page", mediaCount: mediaOf(tabId).length };
    } catch (e) {
      fail(e);
    }
  }
  // Yakalanan kaynaklar: önce kaynağı isteyen iframe'in adresiyle (gömülü oynatıcılar bunu bekler),
  // sonra sayfanın adresiyle.
  for (const m of candidates(tabId).slice(0, 3)) {
    const frame = await frameUrl(tabId, m.frameId);
    const referers = [...new Set([frame, pageUrl].filter(Boolean))];
    for (const referer of referers) {
      const context = { referer, userAgent: navigator.userAgent, title };
      try {
        const p = await api("/v1/probe", { url: m.url, context });
        return { ...p, url: m.url, context, from: "media", mediaCount: mediaOf(tabId).length };
      } catch (e) {
        tries.push(e.message);
      }
    }
  }
  if (pageOnly && !hint) {
    throw new Error("TikTok akışında bu videonun bağlantısı bulunamadı. Videoya tıklayıp kendi sayfasında aç, sonra tekrar dene.");
  }
  throw new Error(tries.length && !candidates(tabId).length
    ? "Bu sayfada indirilebilir video bulunamadı. Videoyu birkaç saniye oynatıp tekrar dene."
    : tries[tries.length - 1] || "Video bulunamadı.");
}

async function download({ url, option, context }) {
  const fromMedia = !!context?.referer;
  const cookies = await cookiesFor(url, fromMedia);
  return api("/v1/download", { url, option, cookies, context: context || undefined });
}

async function status() {
  const b = await findBase();
  if (!b) return { app: false, paired: false };
  const t = await token();
  const r = await fetch(b + "/v1/ping", { headers: t ? { Authorization: "Bearer " + t } : {} });
  const j = await r.json();
  return { app: true, paired: !!j.paired, version: j.version };
}

/** Mesajı gönderen (içerik betiği ya da eklenti penceresi) için sekme bilgisi. */
async function tabInfo(msg, sender) {
  if (sender.tab) return { tabId: sender.tab.id, pageUrl: sender.tab.url, title: sender.tab.title, frameUrl: sender.url };
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return { tabId: tab?.id, pageUrl: tab?.url, title: tab?.title, frameUrl: null };
}

// ---------------------------------------------------------------- altyazı çevirisi
// Google Çeviri'nin herkese açık uç noktası; satırlar alt alta tek istekte gider, sonuç önbellekte kalır.
const trCache = new Map();
async function translate(texts, to) {
  const out = texts.map((t) => trCache.get(`${to}|${t}`));
  const todo = texts.map((t, i) => (out[i] === undefined && t.trim() ? i : -1)).filter((i) => i >= 0);
  /** Tek satırın çevirisi (birden çok satır karışırsa). */
  const single = async (t) => {
    const r = await fetch(`https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=${to}&dt=t&q=${encodeURIComponent(t)}`);
    if (!r.ok) throw new Error(`Çeviri yapılamadı (${r.status})`);
    return ((await r.json())[0] || []).map((x) => x[0] || "").join("");
  };
  for (let k = 0; k < todo.length; ) {
    const batch = [];
    let len = 0;
    while (k < todo.length && (batch.length === 0 || len + texts[todo[k]].length < 1800)) {
      batch.push(todo[k]);
      len += texts[todo[k]].length + 1;
      k++;
    }
    const parts = batch.map((i) => texts[i].replace(/\s*\n\s*/g, " "));
    let lines;
    try {
      const r = await fetch(`https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=${to}&dt=t&q=${encodeURIComponent(parts.join("\n"))}`);
      if (!r.ok || !(r.headers.get("content-type") || "").includes("json")) throw new Error(String(r.status));
      const j = await r.json();
      lines = (j[0] || []).map((x) => x[0] || "").join("").split("\n");
    } catch {
      // Yedek: Google'ın kendi Chrome çeviri eklentisinin kullandığı adres (satır başına bir q).
      const r = await fetch(`https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=auto&tl=${to}&${parts.map((t) => `q=${encodeURIComponent(t)}`).join("&")}`);
      if (!r.ok) throw new Error(`Çeviri yapılamadı (${r.status})`);
      const j = await r.json();
      const list = parts.length === 1 && !Array.isArray(j[0]) && typeof j[0] !== "string" ? [j] : j;
      lines = list.map((x) => (Array.isArray(x) ? x[0] : typeof x === "string" ? x : (x && x.sentences ? x.sentences.map((y) => y.trans || "").join("") : "")));
    }
    // Google bazen iki satırı birleştirir: satırlar kaymasın diye o öbek tek tek çevrilir.
    if (lines.length !== parts.length) {
      lines = [];
      for (const t of parts) lines.push(await single(t));
    }
    batch.forEach((i, n) => {
      const v = (lines[n] ?? "").trim();
      if (!v) return; // boş yanıt saklanmaz, yeniden istenebilir
      out[i] = v;
      if (trCache.size > 5000) trCache.clear();
      trCache.set(`${to}|${texts[i]}`, v);
    });
  }
  return out.map((v, i) => v ?? texts[i]);
}

// ---------------------------------------------------------------- kendini yenileme

// GMID Tool güncellenince eklentinin dosyalarını da yeniler; tarayıcı onları ancak eklenti yeniden yüklenince
// okur. İş bitince (yarım dakikadır düğme, indirme ya da altyazı isteği yoksa) eklenti kendini bir kez yeniler.
let sonIstek = 0;
const eskiMi = (benim, yeni) => {
  const [a, b] = [benim, yeni].map((v) => String(v).split(".").map(Number));
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) < (b[i] || 0);
  return false;
};
async function kendiniYenile() {
  const b = await findBase();
  const yeni = b && (await ping(b))?.eklenti;
  if (!yeni || !eskiMi(chrome.runtime.getManifest().version, yeni)) return;
  // Klasör başka yerdeyse sürüm değişmez: aynı sürüm için ikinci kez denenmez.
  if ((await chrome.storage.local.get("yenilenen")).yenilenen === yeni) return;
  if (Date.now() - sonIstek < 30_000) return void setTimeout(() => void kendiniYenile(), 20_000);
  await chrome.storage.local.set({ yenilenen: yeni });
  chrome.runtime.reload();
}
setTimeout(() => void kendiniYenile(), 10_000);

async function handle(msg, sender) {
  sonIstek = Date.now();
  await hazir;
  switch (msg.type) {
    case "status":
      return status();
    case "pair": {
      const j = await api("/v1/pair", { code: msg.code });
      await chrome.storage.local.set({ token: j.token });
      return { ok: true };
    }
    case "smart-probe": {
      const info = await tabInfo(msg, sender);
      let hint = msg.hint;
      // Eklenti penceresinden: akış sayfasında ekranda oynayan videonun kendi bağlantısı (TikTok, X…).
      if (!hint && !sender.tab && info.tabId != null) {
        hint = await chrome.tabs.sendMessage(info.tabId, { type: "hint-visible" }, { frameId: 0 }).catch(() => null);
      }
      return smartProbe({ ...info, wholeList: msg.wholeList, src: msg.src, hint });
    }
    case "found-sub": {
      if (!sender.tab || !/^https?:/.test(msg.url || "")) return null;
      const list = subs.get(sender.tab.id) || [];
      if (!list.some((x) => x.url === msg.url)) {
        list.push({ url: msg.url, lang: guessLang(msg.url) });
        subs.set(sender.tab.id, list.slice(-8));
        sakla();
      }
      return null;
    }
    case "found-media": {
      // sniff.js: adresi/türü gizlenmiş yayın listesi (içeriği "#EXTM3U" ile başlıyor).
      if (!sender.tab || !/^https?:/.test(msg.url || "")) return null;
      const host = hostOf(msg.url);
      if (SKIP_MEDIA_HOSTS.some((h) => host === h || host.endsWith("." + h))) return null;
      if (Array.isArray(msg.children) && msg.children.length) {
        const k = kids.get(sender.tab.id) || new Set();
        for (const c of msg.children.slice(0, 60)) if (typeof c === "string" && c !== msg.url) k.add(c.split("#")[0]);
        kids.set(sender.tab.id, k);
        sakla();
      }
      addMedia(sender.tab.id, { url: msg.url, kind: "hls", size: 0, master: !!msg.master, frameId: sender.frameId, time: Date.now() });
      return null;
    }
    case "media": {
      const { tabId } = await tabInfo(msg, sender);
      return candidates(tabId);
    }
    case "probe-media": {
      const { tabId, pageUrl, title } = await tabInfo(msg, sender);
      const m = (media.get(tabId) || []).find((x) => x.url === msg.url);
      const frame = m ? await frameUrl(tabId, m.frameId) : null;
      let last;
      for (const referer of [...new Set([frame, pageUrl].filter(Boolean))]) {
        const context = { referer, userAgent: navigator.userAgent, title };
        try {
          const p = await api("/v1/probe", { url: msg.url, context });
          return { ...p, url: msg.url, context, from: "media" };
        } catch (e) {
          last = e;
        }
      }
      throw last || new Error("Video bulunamadı.");
    }
    case "download": {
      // Sayfada yakalanan altyazılar da videoyla birlikte iner.
      const { tabId } = await tabInfo(msg, sender);
      const found = tabId != null ? subsFor(tabId) : [];
      const context = found.length ? { ...(msg.context || {}), extraSubs: found } : msg.context;
      return download({ ...msg, context });
    }
    case "playlist":
      return api("/v1/playlist", { url: msg.url, option: msg.option, ids: null });
    case "jobs":
      return api("/v1/jobs");
    case "open":
      return api("/v1/open", {});
    case "cc-start": {
      // Yaş sınırlı videonun sesini YouTube yalnız giriş yapmış hesaba verir: yalnız youtube.com çerezleri gider.
      const list = await chrome.cookies.getAll({ domain: "youtube.com" }).catch(() => []);
      const cookies = list.length ? netscape(list) : "";
      return api("/v1/cc/start", { url: msg.url, at: msg.at || 0, title: msg.title || "", duration: msg.duration || 0, cookies });
    }
    case "cc-poll":
      return api("/v1/cc/poll", { id: msg.id, at: msg.at || 0, since: msg.since || 0 });
    case "cc-stop":
      return api("/v1/cc/stop", { id: msg.id }).catch(() => null);
    case "translate":
      return translate(msg.texts || [], msg.to || "tr");
    default:
      throw new Error("Bilinmeyen istek");
  }
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  handle(msg, sender)
    .then((data) => reply({ ok: true, data }))
    .catch((e) => reply({ ok: false, error: String(e.message || e) }));
  return true; // yanıt sonra gelecek
});

// ---------------------------------------------------------------- sağ tık menüsü

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.removeAll(() => {
    const contexts = ["video", "audio", "link", "page"];
    chrome.contextMenus.create({ id: "gmid", title: "GMID Tool ile indir", contexts });
    chrome.contextMenus.create({ id: "gmid:pick", parentId: "gmid", title: "Kaliteyi seç…", contexts });
    chrome.contextMenus.create({ id: "gmid:sep", parentId: "gmid", type: "separator", contexts });
    for (const [id, title] of QUALITIES) {
      chrome.contextMenus.create({ id: "gmid:q:" + id, parentId: "gmid", title, contexts });
    }
  });
});

function flash(tabId, ok) {
  if (tabId === undefined) return;
  chrome.action.setBadgeBackgroundColor({ color: ok ? "#5CC08A" : "#E06A6A", tabId });
  chrome.action.setBadgeText({ text: ok ? "✓" : "!", tabId });
  setTimeout(() => updateBadge(tabId), 4000);
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  await hazir;
  const tabId = tab?.id;
  if (info.menuItemId === "gmid:pick") {
    chrome.tabs.sendMessage(tabId, { type: "open-panel" }, { frameId: info.frameId ?? 0 }).catch(() => {});
    return;
  }
  const option = String(info.menuItemId).replace("gmid:q:", "");
  if (!QUALITIES.some(([q]) => q === option)) return;
  try {
    const direct = [info.srcUrl].find((u) => u && /^https?:/.test(u) && kindOf(u, ""));
    if (info.linkUrl && /^https?:/.test(info.linkUrl)) {
      // Bağlantıya sağ tık: bağlantının gösterdiği video.
      await download({ url: info.linkUrl, option });
    } else if (direct) {
      // Videonun kendi dosyası görünüyorsa (blob değilse) doğrudan o.
      await download({ url: direct, option, context: { referer: info.pageUrl, userAgent: navigator.userAgent, title: tab?.title } });
    } else {
      // Akış sayfalarında sağ tıklanan videonun gönderisi (içerik betiğinden).
      const hint = await chrome.tabs.sendMessage(tabId, { type: "hint" }, { frameId: info.frameId ?? 0 }).catch(() => null);
      const p = await smartProbe({ tabId, pageUrl: info.pageUrl, frameUrl: info.frameUrl, title: tab?.title, hint });
      if (p.kind === "playlist") await api("/v1/playlist", { url: p.url, option, ids: null });
      else await download({ url: p.url, option, context: p.context });
    }
    flash(tabId, true);
  } catch (e) {
    await chrome.storage.local.set({ lastError: String(e.message || e) });
    flash(tabId, false);
  }
});

// ---------------------------------------------------------------- reklam engelleyici

// Kural setleri manifest'te (reklam/*.json); burada açılıp kapatılır. "Bu sitede kapat" listesi dinamik izin
// kurallarıyla: o sitede (ve içindeki çerçevelerde) hiçbir istek engellenmez.
const AD_SETS = ["reklam_genel", "reklam_tr"];
// AdGuard kurallarının en yüksek önceliğinden (~1,1 milyon) büyük olmalı.
const AD_ALLOW_PRIORITY = 2000000;

async function syncAds() {
  const { adblock, adblockOff } = await chrome.storage.local.get({ adblock: true, adblockOff: [] });
  let error = null;
  try {
    await chrome.declarativeNetRequest.updateEnabledRulesets(
      adblock !== false ? { enableRulesetIds: AD_SETS } : { disableRulesetIds: AD_SETS },
    );
  } catch (e) {
    error = String(e.message || e);
  }
  try {
    const old = await chrome.declarativeNetRequest.getDynamicRules();
    const sites = [...new Set((adblockOff || []).filter((h) => typeof h === "string" && h))].slice(0, 4000);
    await chrome.declarativeNetRequest.updateDynamicRules({
      removeRuleIds: old.map((r) => r.id),
      addRules: sites.map((h, i) => ({
        id: i + 1,
        priority: AD_ALLOW_PRIORITY,
        action: { type: "allowAllRequests" },
        condition: { requestDomains: [h], resourceTypes: ["main_frame", "sub_frame"] },
      })),
    });
  } catch (e) {
    error = error || String(e.message || e);
  }
  await chrome.storage.local.set({ adblockError: error });
}

chrome.runtime.onInstalled.addListener(() => void syncAds());
chrome.runtime.onStartup.addListener(() => void syncAds());
chrome.storage.onChanged.addListener((c, area) => {
  if (area === "local" && (c.adblock || c.adblockOff)) void syncAds();
});
