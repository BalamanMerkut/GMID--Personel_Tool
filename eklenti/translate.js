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
  let shown = "";
  function bar() {
    if (host) return host;
    host = document.createElement("div");
    host.setAttribute("data-gmid", "cc");
    const root = host.attachShadow({ mode: "open" });
    root.innerHTML = `<style>
      :host { all: initial; position: absolute; left: 0; right: 0; bottom: 0; z-index: 2147483000; pointer-events: none;
        display: none; justify-content: center; transition: bottom .18s ease; }
      .bar { pointer-events: auto; position: relative; display: flex; align-items: center; gap: .7em; width: 100%; box-sizing: border-box;
        padding: .3em 2.4em .34em 1em; background: rgba(12, 13, 16, .84); border-top: 1px solid rgba(227, 194, 112, .45);
        font: 700 var(--fs, 18px)/1.3 "Inter", "Segoe UI", system-ui, sans-serif; color: #fff; letter-spacing: .005em;
        -webkit-font-smoothing: antialiased; }
      .tag { flex: none; font-size: .58em; font-weight: 800; letter-spacing: .08em; color: #1b1608; background: #e3c270;
        border-radius: 4px; padding: .12em .42em; }
      .t { flex: 1; text-align: center; text-wrap: balance; text-shadow: 0 1px 2px rgba(0, 0, 0, .6);
        display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
      .x { position: absolute; right: .5em; top: 50%; transform: translateY(-50%); border: 0; background: none; color: #fff;
        opacity: 0; font: 600 .9em/1 system-ui; cursor: pointer; padding: .2em .35em; border-radius: 4px; }
      .bar:hover .x { opacity: .7; } .x:hover { opacity: 1; background: rgba(255, 255, 255, .12); }
    </style><div class="bar"><span class="tag">TR</span><span class="t"></span><button class="x" title="Bu videoda çeviriyi gizle">✕</button></div>`;
    textEl = root.querySelector(".t");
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
    // Otomatik altyazıda satırlar üst üste biner: her satır bir sonrakine kadar.
    for (let i = 0; i < out.length - 1; i++) out[i].e = Math.min(out[i].e, out[i + 1].s);
    return out;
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
    // 1) YouTube'un kendi çevirisi: aynı istek, tlang=tr ile.
    try {
      u.searchParams.set("tlang", TO);
      const r = await fetch(u.href, { credentials: "include" });
      const list = r.ok ? parse(await r.text()) : [];
      if (list.length) return use(v, list);
    } catch {
      /* aşağıdaki yola düş */
    }
    // 2) Satırları kendimiz çeviririz (öbek öbek; geldikçe şeritte görünür).
    const src = merge(parse(text));
    if (!src.length) return;
    const list = src.map((c) => ({ ...c, t: "" }));
    use(v, list);
    for (let i = 0; i < src.length; i += 40) {
      const part = src.slice(i, i + 40);
      try {
        const tr = await ask(part.map((c) => c.t));
        tr.forEach((t, n) => (list[i + n].t = t));
      } catch {
        part.forEach((c, n) => (list[i + n].t = c.t));
      }
      if (cuesFor !== v) return;
    }
  }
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
    h.style.setProperty("--fs", `${Math.round(Math.max(15, Math.min(30, p.clientWidth * 0.021)))}px`);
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
    h.style.setProperty("--fs", `${Math.round(Math.max(14, Math.min(30, r.width * 0.021)))}px`);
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

  function apply(v) {
    on = v !== false;
    if (window === top || YT) window.postMessage({ __gmid: "cc-on", on }, "*");
    document.documentElement.classList.toggle("gmid-cc", on && cues.length > 0);
    if (!on) show("");
    else loop();
  }
  chrome.storage.local.get({ ccTranslate: true }, (s) => apply(s.ccTranslate));
  chrome.storage.onChanged.addListener((c) => c.ccTranslate && apply(c.ccTranslate.newValue));
})();
