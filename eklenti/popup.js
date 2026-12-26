// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Eklenti penceresi: açık sekmedeki videonun kalitelerini gösterir, seçileni GMID Tool'a indirtir.
const view = document.getElementById("view");

function send(msg) {
  return new Promise((resolve, reject) =>
    chrome.runtime.sendMessage(msg, (r) => (r && r.ok ? resolve(r.data) : reject(new Error(r ? r.error : "Bağlantı yok")))),
  );
}

function el(tag, attrs = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v);
  }
  for (const c of children) if (c != null) e.append(c);
  return e;
}

function size(b) {
  if (!b) return "";
  if (b < 1024 * 1024) return `~${Math.round(b / 1024)} KB`;
  if (b < 1024 ** 3) return `~${(b / 1024 / 1024).toFixed(b < 100 * 1024 * 1024 ? 1 : 0)} MB`;
  return `~${(b / 1024 ** 3).toFixed(1)} GB`;
}

function show(...nodes) {
  view.replaceChildren(...nodes);
}

function explain(e) {
  const m = String(e.message || e);
  if (m === "APP_CLOSED") return "GMID Tool kapalı görünüyor. Uygulamayı aç (tepside, saatin yanında çalışıyor olmalı).";
  if (m === "NOT_PAIRED") return "Eşleştirme gerekli.";
  return m;
}

async function currentUrl() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return tab && /^https?:/.test(tab.url || "") ? tab.url : null;
}

function pairView() {
  const input = el("input", { maxlength: "6", inputmode: "numeric", placeholder: "000000", autofocus: "" });
  const msg = el("p", { class: "err" });
  const btn = el("button", { class: "btn", onclick: async () => {
    btn.disabled = true;
    try {
      await send({ type: "pair", code: input.value });
      start();
    } catch (e) {
      msg.textContent = explain(e);
      btn.disabled = false;
    }
  } }, "Eşleştir");
  input.addEventListener("keydown", (e) => e.key === "Enter" && btn.click());
  show(
    el("p", {}, "Eklentiyi GMID Tool'a bir kez bağlaman gerekiyor:"),
    el("ol", {},
      el("li", {}, "GMID Tool → Müzik ve Video → İndirici → Tarayıcı eklentisi"),
      el("li", {}, "“Eşleştir”e bas, çıkan 6 haneli kodu buraya yaz")),
    input, btn, msg,
  );
  input.focus();
}

let polling = null;

async function jobsView(container) {
  const render = async () => {
    try {
      const { downloads, live } = await send({ type: "jobs" });
      const byId = Object.fromEntries(live.map((l) => [l.id, l]));
      container.replaceChildren(...downloads.slice(0, 5).map((d) => {
        const l = byId[d.id];
        const pct = Math.round(((l ? l.progress : d.progress) || 0) * 100);
        const state = d.status === "done" ? el("span", { class: "done" }, "İndi ✓")
          : d.status === "error" ? el("span", { class: "err" }, "Hata")
          : d.status === "queued" ? el("span", { class: "muted" }, "Sırada")
          : d.status === "paused" ? el("span", { class: "muted" }, "Duraklatıldı")
          : el("span", {}, d.status === "processing" ? "Birleştiriliyor" : `%${pct}`);
        return el("div", { class: "job" },
          el("div", { class: "row" }, el("span", { class: "name", title: d.title }, d.title), state),
          d.status === "done" ? null : el("div", { class: "bar" }, el("i", { style: `width:${pct}%` })));
      }));
    } catch {
      /* uygulama kapandıysa sessizce dur */
    }
  };
  await render();
  clearInterval(polling);
  polling = setInterval(render, 1000);
}

function optionsView(p, jobs) {
  const parts = [];
  if (p.thumbnail) parts.push(el("img", { class: "thumb", src: p.thumbnail, alt: "" }));
  parts.push(el("p", { class: "title" }, p.title));
  parts.push(el("p", { class: "muted" }, [p.uploader, p.from === "media" ? "Sayfadan yakalanan video" : p.site].filter(Boolean).join(" · ")));
  if (p.kind === "playlist") {
    parts.push(el("p", { class: "muted" }, `Çalma listesi · ${p.entries.length} video. Hepsini indir (seçerek indirmek için GMID Tool'da aç):`));
    parts.push(el("div", { class: "opts" }, ...[["1080", "1080p"], ["720", "720p"], ["mp3", "Sadece ses (MP3)"]].map(([id, label]) =>
      el("button", { class: "opt", onclick: async (e) => {
        const b = e.currentTarget;
        b.disabled = true;
        try {
          const r = await send({ type: "playlist", url: p.url, option: id });
          b.replaceChildren(el("b", {}, `${r.added} video sıraya eklendi ✓`));
        } catch (err) {
          b.replaceChildren(el("span", { class: "err" }, explain(err)));
        }
      } }, el("b", {}, label), el("small", {}, `${p.entries.length} dosya`)))));
    parts.push(jobs);
    return parts;
  }
  parts.push(el("div", { class: "opts" }, ...p.options.map((o) =>
    el("button", { class: "opt" + (o.recommended ? " rec" : ""), onclick: async (e) => {
      const b = e.currentTarget;
      b.disabled = true;
      try {
        await send({ type: "download", url: p.url, option: o.id, context: p.context });
        b.replaceChildren(el("b", {}, "Sıraya eklendi ✓"));
      } catch (err) {
        b.replaceChildren(el("span", { class: "err" }, explain(err)));
      }
    } },
      el("span", {}, el("b", {}, o.label), o.recommended ? el("span", { class: "tag" }, "ÖNERİLEN") : null,
        o.detail ? el("small", {}, " · " + o.detail) : null),
      el("small", {}, size(o.size))))));
  parts.push(jobs);
  return parts;
}

const KIND = { hls: "Yayın (HLS)", dash: "Yayın (DASH)", file: "Video dosyası" };

async function mediaList(container) {
  const list = await send({ type: "media" }).catch(() => []);
  if (!list.length) return;
  container.replaceChildren(
    el("p", { class: "muted" }, `Bu sayfada yakalanan videolar (${list.length}):`),
    ...list.slice(0, 6).map((m) => el("button", { class: "opt", onclick: async () => {
      show(el("p", { class: "muted" }, "Video aranıyor…"));
      try {
        const p = await send({ type: "probe-media", url: m.url });
        show(...optionsView(p, el("div")));
      } catch (e) {
        show(el("p", { class: "err" }, explain(e)));
      }
    } }, el("span", {}, el("b", {}, KIND[m.kind] || m.kind), el("small", {}, " · " + new URL(m.url).hostname)), el("small", {}, size(m.size)))),
  );
}

async function videoView(wholeList = false) {
  const url = await currentUrl();
  const jobs = el("div");
  const extra = el("div", { class: "opts" });
  if (!url) {
    show(el("p", { class: "muted" }, "Bu sekmede indirilecek bir şey yok. Video olan bir sayfada tekrar dene."), jobs);
    return jobsView(jobs);
  }
  show(el("p", { class: "muted" }, "Video aranıyor…"), jobs);
  void jobsView(jobs);
  try {
    const p = await send({ type: "smart-probe", wholeList });
    const parts = optionsView(p, jobs);
    if (p.kind === "video" && p.from === "page" && /[?&]list=/.test(url) && !wholeList) {
      parts.splice(parts.length - 1, 0, el("button", { class: "link", onclick: () => videoView(true) }, "Bu çalma listesinin tamamını göster"));
    }
    if (p.mediaCount > 1 || (p.from === "page" && p.mediaCount)) parts.splice(parts.length - 1, 0, extra);
    show(...parts);
    void mediaList(extra);
  } catch (e) {
    show(el("p", { class: "err" }, explain(e)), extra, jobs);
    void mediaList(extra);
  }
}

async function start() {
  try {
    const s = await send({ type: "status" });
    if (!s.app) return show(el("p", { class: "err" }, explain(new Error("APP_CLOSED"))));
    if (!s.paired) return pairView();
    const { lastError } = await chrome.storage.local.get("lastError");
    if (lastError) await chrome.storage.local.remove("lastError");
    await videoView();
    if (lastError) view.prepend(el("p", { class: "err" }, "Son sağ tık indirmesi: " + lastError));
  } catch (e) {
    show(el("p", { class: "err" }, explain(e)));
  }
}

document.getElementById("open").addEventListener("click", () => send({ type: "open" }).catch(() => {}));
start();

// Altyazı çevirisi aç/kapat (translate.js dinler).
const ccBox = document.getElementById("cc");
chrome.storage.local.get({ ccTranslate: true }, (s) => {
  ccBox.checked = s.ccTranslate !== false;
  ccSiteView();
});
ccBox.addEventListener("change", async () => {
  await chrome.storage.local.set({ ccTranslate: ccBox.checked });
  ccSiteView();
});
// Altyazı bu sitede açık mı: akan sitelerde (Twitter, Instagram…) kapalı gelir. translate.js'teki listeyle aynı.
const AKIS = ["x.com", "twitter.com", "instagram.com", "facebook.com", "threads.net", "threads.com", "tiktok.com", "reddit.com", "linkedin.com", "bsky.app", "9gag.com", "pinterest.com", "tumblr.com"];
const altinda = (h, s) => h === s || h.endsWith("." + s);
async function ccSiteView() {
  const kutu = document.getElementById("ccsite");
  const { ccSites } = await chrome.storage.local.get({ ccSites: {} });
  let h = "";
  try {
    h = new URL(await currentUrl()).hostname.replace(/^www\./, "");
  } catch {
    /* site değil */
  }
  if (!h || !ccBox.checked) return void (kutu.hidden = true);
  const kayit = Object.keys(ccSites).find((s) => altinda(h, s));
  const akis = AKIS.find((s) => altinda(h, s));
  const acik = kayit ? ccSites[kayit] !== false : !akis;
  const yt = altinda(h, "youtube.com");
  kutu.hidden = false;
  kutu.classList.toggle("off", !acik);
  document.getElementById("ccsitetxt").textContent = acik
    ? yt ? "YouTube: CC düğmesine basınca çıkar" : `${h}: açık`
    : akis ? `${h}: kapalı, gezerken her videoda çıkmasın` : `${h}: kapalı`;
  const b = document.getElementById("ccsitebtn");
  b.textContent = acik ? "Bu sitede kapat" : "Bu sitede aç";
  b.onclick = async () => {
    await chrome.storage.local.set({ ccSites: { ...ccSites, [kayit || akis || h]: !acik } });
    ccSiteView();
  };
}
const selBox = document.getElementById("sel");
chrome.storage.local.get({ selTranslate: true }, (s) => (selBox.checked = s.selTranslate !== false));
selBox.addEventListener("change", () => chrome.storage.local.set({ selTranslate: selBox.checked }));
const ccBg = document.getElementById("ccbox");
chrome.storage.local.get({ ccStyle: "none" }, (s) => (ccBg.checked = s.ccStyle === "box"));
ccBg.addEventListener("change", () => chrome.storage.local.set({ ccStyle: ccBg.checked ? "box" : "none" }));
// Çeviri dili (translate.js ve yt-cc.js dinler).
const ccLang = document.getElementById("cclang");
const langName = () => ccLang.options[ccLang.selectedIndex]?.text.split(" (")[0] || "Türkçe";
function langText() {
  const n = langName();
  document.getElementById("ccdualinfo").textContent = `Üstte asıl dil, altta ${n}`;
  document.getElementById("ccinfo").textContent = `Yabancı videolarda altta ince bir ${n} şeridi`;
}
chrome.storage.local.get({ ccLang: "tr" }, (s) => {
  ccLang.value = s.ccLang || "tr";
  if (!ccLang.value) ccLang.value = "tr";
  langText();
});
ccLang.addEventListener("change", () => {
  chrome.storage.local.set({ ccLang: ccLang.value });
  langText();
});
const ccDual = document.getElementById("ccdual");
chrome.storage.local.get({ ccDual: true }, (s) => (ccDual.checked = s.ccDual !== false));
ccDual.addEventListener("change", () => chrome.storage.local.set({ ccDual: ccDual.checked }));

// Reklam engelleyici (background.js kural setlerini açıp kapatır, reklam.js sayfadaki kutuları gizler).
const AD_SETS = ["reklam_genel", "reklam_tr"];
const adsBox = document.getElementById("ads");
const adSite = document.getElementById("adsite");
let adHost = "";
let adTab = null;
async function adsView() {
  const s = await chrome.storage.local.get({ adblock: true, adblockOff: [], adblockError: null });
  adsBox.checked = s.adblock !== false;
  const info = document.getElementById("adsinfo");
  if (s.adblockError && adsBox.checked) {
    info.textContent = "Kurallar açılamadı: " + s.adblockError;
    info.style.color = "var(--bad)";
  }
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  adTab = tab || null;
  try {
    adHost = new URL(tab.url).hostname.replace(/^www\./, "");
  } catch {
    adHost = "";
  }
  if (!adsBox.checked || !adHost || !/^https?:/.test(tab.url)) return void (adSite.hidden = true);
  const off = (s.adblockOff || []).some((h) => adHost === h || adHost.endsWith("." + h));
  adSite.hidden = false;
  adSite.classList.toggle("off", off);
  const txt = document.getElementById("adsitetxt");
  document.getElementById("adsitebtn").textContent = off ? "Bu sitede aç" : "Bu sitede kapat";
  if (off) return void (txt.textContent = `${adHost} sitesinde kapalı`);
  txt.textContent = adHost;
  try {
    // Açılır pencere açılınca bu sekme için izin vardır (activeTab); sayı yaklaşık.
    const m = await chrome.declarativeNetRequest.getMatchedRules({ tabId: tab.id });
    const n = m.rulesMatchedInfo.filter((r) => AD_SETS.includes(r.rule.rulesetId)).length;
    txt.textContent = n ? `Bu sayfada ${n} reklam isteği engellendi` : `${adHost}: reklam bulunmadı`;
  } catch {
    /* sayı alınamazsa yalnız site adı kalır */
  }
}
adsBox.addEventListener("change", async () => {
  await chrome.storage.local.set({ adblock: adsBox.checked });
  setTimeout(adsView, 300);
});
document.getElementById("adsitebtn").addEventListener("click", async () => {
  if (!adHost) return;
  const { adblockOff } = await chrome.storage.local.get({ adblockOff: [] });
  const off = adblockOff.some((h) => adHost === h || adHost.endsWith("." + h));
  const next = off ? adblockOff.filter((h) => !(adHost === h || adHost.endsWith("." + h))) : [...adblockOff, adHost];
  await chrome.storage.local.set({ adblockOff: next });
  // Değişiklik sayfa yenilenince tam oturur.
  setTimeout(() => adTab && chrome.tabs.reload(adTab.id), 350);
  setTimeout(adsView, 400);
});
adsView();

