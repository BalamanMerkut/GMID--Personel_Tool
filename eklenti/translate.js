// GMID Tool eklentisi — anlık altyazı çevirisi. Yabancı dildeki videonun altyazısı Türkçeye çevrilip videonun
// altında ince, kalın yazılı tek bir şeritte gösterilir.
// YouTube: oynatıcının indirdiği altyazı (sniff.js yakalar) önce YouTube'un kendi çevirisiyle (tlang=tr) istenir,
// olmazsa satırlar Google Çeviri ile çevrilir. Diğer siteler: videonun kendi altyazı izi (<track>) varsa o çevrilir.
// Açıp kapatmak: eklenti penceresindeki "Altyazıyı Türkçeye çevir".
(() => {
  if (window.__gmidTr) return;
  window.__gmidTr = true;
  const TO = "tr";
  const YT = /(^|\.)youtube\.com$/.test(location.hostname);
  let on = true;

  // ------------------------------------------------------------ şerit
  let host = null;
  let textEl = null;
  let barEl = null;
  let boxed = false;
  let shown = "";
  function bar() {
    if (host) return host;
    host = document.createElement("div");
    host.setAttribute("data-gmid", "cc");
    const root = host.attachShadow({ mode: "open" });
    root.innerHTML = `<style>
      :host { all: initial; position: absolute; left: 0; right: 0; bottom: 0; z-index: 2147483000; pointer-events: none;
        display: none; justify-content: center; transition: bottom .18s ease; }
      .bar { pointer-events: auto; position: relative; width: 100%; box-sizing: border-box; padding: .3em 2.4em .45em;
        font: 800 var(--fs, 18px)/1.32 "Inter", "Segoe UI", system-ui, sans-serif; color: #fff; letter-spacing: .005em;
        -webkit-font-smoothing: antialiased; }
      .t { text-align: center; text-wrap: balance; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
      /* Zeminsiz (varsayılan): kalın yazı, ince koyu kontur ve gölge, her zeminde okunur. */
      .w { -webkit-text-stroke: .16em rgba(0, 0, 0, .9); paint-order: stroke fill;
        text-shadow: 0 0 .12em rgba(0, 0, 0, .9), 0 .06em .25em rgba(0, 0, 0, .85); }
      /* "Yazı kadar zemin": koyu zemin yalnız sözcüklerin olduğu yerde. */
      .box .w { -webkit-text-stroke: 0; text-shadow: none; background: rgba(8, 9, 11, .78); padding: .06em .4em;
        border-radius: .22em; -webkit-box-decoration-break: clone; box-decoration-break: clone; }
      .x { position: absolute; right: .5em; top: 50%; transform: translateY(-50%); border: 0; background: rgba(0, 0, 0, .5); color: #fff;
        opacity: 0; font: 600 .7em/1 system-ui; cursor: pointer; padding: .3em .4em; border-radius: 4px; }
      .bar:hover .x { opacity: .75; } .x:hover { opacity: 1; }
    </style><div class="bar"><div class="t"><span class="w"></span></div><button class="x" title="Bu videoda çeviriyi gizle">✕</button></div>`;
    barEl = root.querySelector(".bar");
    barEl.classList.toggle("box", boxed);
    textEl = root.querySelector(".w");
    root.querySelector(".x").addEventListener("click", (e) => {
      e.stopPropagation();
      hiddenFor = key();
      show("");
    });
    return host;
  }
  function show(t) {
    if (t === shown && host) return;
    shown = t;
    bar();
    textEl.textContent = t;
    host.style.display = t ? "flex" : "none";
  }

  let hiddenFor = null;
  const key = () => (YT ? new URLSearchParams(location.search).get("v") || location.pathname : activeVideo);

  // ------------------------------------------------------------ zamanlı satırlar
  /** {s, e, t}[] (ms), başlangıca göre sıralı. */
  let cues = [];
  let cuesFor = "";
  function at(ms) {
    let lo = 0;
    let hi = cues.length - 1;
    let hit = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (cues[mid].s <= ms) {
        hit = mid;
        lo = mid + 1;
      } else hi = mid - 1;
    }
    return hit >= 0 && ms < cues[hit].e ? cues[hit].t : "";
  }

  function parse(text) {
    const out = [];
    const t = text.trim();
    if (t.startsWith("{")) {
      for (const ev of JSON.parse(t).events || []) {
        if (!ev.segs) continue;
        const line = ev.segs.map((x) => x.utf8 || "").join("").replace(/\s+/g, " ").trim();
        if (line) out.push({ s: ev.tStartMs || 0, e: (ev.tStartMs || 0) + (ev.dDurationMs || 2500), t: line });
      }
    } else if (t.startsWith("<")) {
      const doc = new DOMParser().parseFromString(t, "text/xml");
      for (const p of doc.querySelectorAll("p, text")) {
        const line = (p.textContent || "").replace(/\s+/g, " ").trim();
        if (!line) continue;
        const ms = p.hasAttribute("t");
        const s = ms ? +p.getAttribute("t") : +p.getAttribute("start") * 1000;
        const d = ms ? +p.getAttribute("d") : +p.getAttribute("dur") * 1000;
        out.push({ s, e: s + (d || 2500), t: line });
      }
    }
    out.sort((a, b) => a.s - b.s);
    // Aynı anda başlayan satırlar birleşir.
    const list = [];
    for (const c of out) {
      const last = list[list.length - 1];
      if (last && c.s - last.s < 150) {
        if (!last.t.includes(c.t)) last.t += ` ${c.t}`;
        last.e = Math.max(last.e, c.e);
      } else list.push(c);
    }
    // Satırlar üst üste binmez; aradaki kısa boşlukta yazı kaybolmaz (göz kırpması olmasın).
    for (let i = 0; i < list.length - 1; i++) {
      const next = list[i + 1].s;
      if (list[i].e > next || next - list[i].e < 1200) list[i].e = next;
    }
    return list;
  }

  /** Otomatik altyazının kısa parçalarını cümleye yakın öbeklere toplar (daha doğru çeviri). */
  function merge(list) {
    const out = [];
    for (const c of list) {
      const last = out[out.length - 1];
      if (last && c.s - last.e < 900 && last.t.length + c.t.length < 110 && !/[.?!…]$/.test(last.t)) {
        last.t += ` ${c.t}`;
        last.e = c.e;
      } else out.push({ ...c });
    }
    return out;
  }

  function ask(texts) {
    return new Promise((ok, no) => {
      try {
        chrome.runtime.sendMessage({ type: "translate", texts, to: TO }, (r) => {
          if (chrome.runtime.lastError || !r || !r.ok) return no(new Error(r?.error || "çeviri yok"));
          ok(r.data);
        });
      } catch (e) {
        no(e);
      }
    });
  }

  // ------------------------------------------------------------ YouTube
  async function fromYouTube(url, text) {
    let u;
    try {
      u = new URL(url, location.href);
    } catch {
      return;
    }
    const v = u.searchParams.get("v") || new URLSearchParams(location.search).get("v") || "";
    const lang = (u.searchParams.get("lang") || "").toLowerCase();
    const tlang = (u.searchParams.get("tlang") || "").toLowerCase();
    if (tlang.startsWith(TO)) return use(v, parse(text));
    if (lang.startsWith(TO) && !tlang) return use(v, []); // video zaten Türkçe
    // Aynı altyazı yeniden indirildiyse (altyazıyı kapatıp açmak, sarmak…) eldeki çeviri kullanılır.
    const k = `${v}|${lang}|${u.searchParams.get("kind") || ""}`;
    const have = store.get(k);
    if (have) return use(v, have);
    // 1) YouTube'un kendi çevirisi: aynı istek, tlang=tr ile. Yoğunlukta (429) birkaç kez denenir.
    u.searchParams.set("tlang", TO);
    for (const wait of [0, 1200, 3500]) {
      if (wait) await new Promise((ok) => setTimeout(ok, wait));
      try {
        const r = await fetch(u.href, { credentials: "include" });
        const list = r.ok ? parse(await r.text()) : [];
        if (list.length) {
          store.set(k, list);
          return use(v, list);
        }
        if (r.ok && r.status !== 429) break;
      } catch {
        /* yeniden dene */
      }
    }
    // 2) Satırları kendimiz çeviririz. Çevrilene kadar asıl yazı görünür; önce o anki yerden başlanır.
    const src = merge(parse(text));
    if (!src.length) return;
    const list = src.map((c) => ({ ...c }));
    store.set(k, list);
    use(v, list);
    const video = document.querySelector("#movie_player video");
    const now = (video ? video.currentTime : 0) * 1000;
    const from = Math.max(0, list.findIndex((c) => c.e > now));
    const order = [...list.keys()].slice(from).concat([...list.keys()].slice(0, from));
    for (let i = 0; i < order.length; i += 25) {
      const idx = order.slice(i, i + 25);
      try {
        const tr = await ask(idx.map((n) => src[n].t));
        tr.forEach((t, n) => t && (list[idx[n]].t = t));
      } catch {
        await new Promise((ok) => setTimeout(ok, 1500));
      }
      if (cuesFor !== v) return;
      shown = null;
    }
  }
  const store = new Map();
  function use(v, list) {
    cues = list;
    cuesFor = v;
    document.documentElement.classList.toggle("gmid-cc", list.length > 0 && on);
    loop();
  }

  function ytFrame() {
    const p = document.getElementById("movie_player");
    const video = p && p.querySelector("video.html5-main-video, video");
    const v = new URLSearchParams(location.search).get("v") || "";
    if (!p || !video || !on || cuesFor !== v || hiddenFor === v || p.classList.contains("ad-showing")) return show(""), false;
    const h = bar();
    if (h.parentNode !== p) p.appendChild(h);
    h.style.bottom = p.classList.contains("ytp-autohide") ? "0px" : "54px";
    h.style.setProperty("--fs", `${Math.round(Math.max(15, Math.min(30, p.clientWidth * 0.024)))}px`);
    show(at(video.currentTime * 1000));
    return !video.paused;
  }

  // ------------------------------------------------------------ diğer siteler: <track> altyazısı
  let activeVideo = null;
  let trackCue = "";
  function hookTracks(video) {
    if (video.__gmidTr) return;
    const tracks = [...video.textTracks].filter((t) => t.kind === "subtitles" || t.kind === "captions");
    if (!tracks.length) return;
    video.__gmidTr = true;
    const pick = tracks.find((t) => t.mode === "showing" && !/^tr/i.test(t.language)) || tracks.find((t) => !/^tr/i.test(t.language));
    if (!pick) return;
    pick.mode = "hidden"; // sitenin kendi altyazısı yerine şerit
    pick.addEventListener("cuechange", async () => {
      const raw = [...(pick.activeCues || [])].map((c) => (c.text || "").replace(/<[^>]+>/g, "")).join(" ").replace(/\s+/g, " ").trim();
      activeVideo = video;
      if (!raw) return (trackCue = "");
      try {
        const [t] = await ask([raw]);
        trackCue = t;
      } catch {
        trackCue = raw;
      }
      loop();
    });
  }
  function genericFrame() {
    const video = activeVideo;
    if (!video || !video.isConnected || !on || hiddenFor === video || !trackCue) return show(""), false;
    const r = video.getBoundingClientRect();
    const fs = document.fullscreenElement;
    const parent = fs && fs.contains(video) ? fs : document.documentElement;
    const h = bar();
    if (h.parentNode !== parent) parent.appendChild(h);
    Object.assign(h.style, { position: "fixed", left: `${r.left}px`, width: `${r.width}px`, right: "auto", top: "auto", bottom: `${innerHeight - r.bottom + r.height * 0.04}px` });
    h.style.setProperty("--fs", `${Math.round(Math.max(14, Math.min(30, r.width * 0.024)))}px`);
    show(trackCue);
    return !video.paused;
  }

  // ------------------------------------------------------------ döngü
  let raf = 0;
  function loop() {
    if (raf) return;
    const step = () => {
      raf = 0;
      const busy = YT ? ytFrame() : genericFrame();
      if (busy) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
  }
  document.addEventListener("play", (e) => {
    if (!on) return;
    if (!YT && e.target instanceof HTMLVideoElement) {
      hookTracks(e.target);
      activeVideo = e.target;
    }
    loop();
  }, true);
  for (const ev of ["seeked", "pause", "fullscreenchange"]) document.addEventListener(ev, loop, true);
  addEventListener("resize", loop);

  window.addEventListener("message", (e) => {
    if (e.source !== window || !e.data) return;
    if (e.data.__gmid === "cc-ask") return window.postMessage({ __gmid: "cc-on", on }, "*");
    if (e.data.__gmid !== "cc" || !on || !YT) return;
    fromYouTube(e.data.url, e.data.text).catch(() => {});
  });

  // YouTube'un kendi altyazı görüntüsü şerit açıkken gizli (aynı yazı iki kez görünmesin).
  if (YT) {
    const st = document.createElement("style");
    st.textContent = "html.gmid-cc .ytp-caption-window-container{display:none!important}";
    (document.head || document.documentElement).appendChild(st);
    document.addEventListener("yt-navigate-finish", () => {
      hiddenFor = null;
      loop();
    });
  }

  function applyStyle(v) {
    boxed = v === "box";
    if (barEl) barEl.classList.toggle("box", boxed);
  }
  function apply(v) {
    on = v !== false;
    if (window === top || YT) window.postMessage({ __gmid: "cc-on", on }, "*");
    document.documentElement.classList.toggle("gmid-cc", on && cues.length > 0);
    if (!on) show("");
    else loop();
  }
  chrome.storage.local.get({ ccTranslate: true, ccStyle: "none" }, (s) => {
    applyStyle(s.ccStyle);
    apply(s.ccTranslate);
  });
  chrome.storage.onChanged.addListener((c) => {
    if (c.ccStyle) applyStyle(c.ccStyle.newValue);
    if (c.ccTranslate) apply(c.ccTranslate.newValue);
  });
})();
