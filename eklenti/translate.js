// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID Tool eklentisi — anlık altyazı çevirisi. Yabancı dildeki videonun altyazısı seçilen dile (varsayılan Türkçe;
// eklenti penceresinde "Çeviri dili") çevrilip videonun altında ince, kalın yazılı tek bir şeritte gösterilir.
// YouTube: oynatıcının indirdiği altyazı (sniff.js yakalar) önce YouTube'un kendi çevirisiyle (tlang=tr) istenir,
// olmazsa satırlar Google Çeviri ile çevrilir. Diğer siteler: videonun kendi altyazı izi (<track>) varsa o çevrilir.
// Açıp kapatmak: eklenti penceresindeki "Altyazıyı Türkçeye çevir".
(() => {
  if (window.__gmidTr) return;
  window.__gmidTr = true;
  /** Hedef dil (ISO kodu): eklenti penceresindeki "Çeviri dili" (ccLang). */
  let TO = "tr";
  const YT = /(^|\.)youtube\.com$/.test(location.hostname);
  let on = true;
  /** YouTube'da altyazı yalnız kullanıcı CC düğmesine basınca (ya da C tuşu) çalışır. */
  let userOn = false;
  /** Altyazısı hiç olmayan videoda CC düğmesi basılı kalmaz: tıklama yine de bizim altyazıyı açar/kapatır. */
  let manualOn = false;

  // ------------------------------------------------------------ şerit
  let host = null;
  let textEl = null;
  let origEl = null;
  /** İki dil: üstte asıl dil, altta Türkçe (eklenti penceresinden kapatılabilir). */
  let dual = true;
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
      .t, .o { text-align: center; text-wrap: balance; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
      /* İki dil: üstte asıl dil biraz küçük ve hafif soğuk tonda, altta Türkçe beyaz. */
      .o { -webkit-line-clamp: 2; font-size: .84em; font-weight: 700; color: #cfd9e6; margin-bottom: .12em; }
      .o:empty, .o .w:empty { display: none; }
      /* Zeminsiz (varsayılan): kalın yazı, ince koyu kontur ve gölge, her zeminde okunur. */
      .w { -webkit-text-stroke: .16em rgba(0, 0, 0, .9); paint-order: stroke fill;
        text-shadow: 0 0 .12em rgba(0, 0, 0, .9), 0 .06em .25em rgba(0, 0, 0, .85); }
      /* "Yazı kadar zemin": koyu zemin yalnız sözcüklerin olduğu yerde. */
      .box .w { -webkit-text-stroke: 0; text-shadow: none; background: rgba(8, 9, 11, .78); padding: .06em .4em;
        border-radius: .22em; -webkit-box-decoration-break: clone; box-decoration-break: clone; }
      .x { position: absolute; right: .5em; top: 50%; transform: translateY(-50%); border: 0; background: rgba(0, 0, 0, .5); color: #fff;
        opacity: 0; font: 600 .7em/1 system-ui; cursor: pointer; padding: .3em .4em; border-radius: 4px; }
      .bar:hover .x { opacity: .75; } .x:hover { opacity: 1; }
    </style><div class="bar"><div class="o"><span class="w"></span></div><div class="t"><span class="w"></span></div><button class="x" title="Bu videoda çeviriyi gizle">✕</button></div>`;
    barEl = root.querySelector(".bar");
    barEl.classList.toggle("box", boxed);
    textEl = root.querySelector(".t .w");
    origEl = root.querySelector(".o .w");
    root.querySelector(".x").addEventListener("click", (e) => {
      e.stopPropagation();
      hiddenFor = key();
      show("");
    });
    return host;
  }
  function show(t, o = "") {
    if (!/[\p{L}\p{N}]/u.test(t)) t = ""; // yalnız nokta, tire… yazılmaz
    // Asıl dil yalnız çeviriden farklıysa (video zaten Türkçe değilse) üstte görünür.
    if (!dual || !t || !o || o.trim().toLowerCase() === t.trim().toLowerCase()) o = "";
    const k = `${t}\u0001${o}`;
    if (k === shown && host) return;
    shown = k;
    bar();
    textEl.textContent = t;
    origEl.textContent = o;
    origEl.parentNode.style.display = o ? "" : "none";
    host.style.display = t ? "flex" : "none";
  }

  let hiddenFor = null;
  const key = () => (YT ? new URLSearchParams(location.search).get("v") || location.pathname : activeVideo);

  // ------------------------------------------------------------ zamanlı satırlar
  /** {s, e, t}[] (ms), başlangıca göre sıralı. */
  let cues = [];
  let cuesFor = "";
  let cuesManual = false;
  /** O anki satır: [Türkçe, asıl dil]. */
  function both(ms, list = cues) {
    const c = cueAt(ms, list);
    return c ? [part(c, ms), c.o ? part(c, ms, "o") : ""] : ["", ""];
  }
  function cueAt(ms, list) {
    let lo = 0;
    let hi = list.length - 1;
    let hit = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (list[mid].s <= ms) {
        hit = mid;
        lo = mid + 1;
      } else hi = mid - 1;
    }
    return hit >= 0 && ms < list[hit].e ? list[hit] : null;
  }
  function at(ms, list = cues) {
    const cues = list;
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
    if (hit < 0 || ms >= cues[hit].e) return "";
    return part(cues[hit], ms);
  }

  /** Uzun satır (çeviri İngilizceden uzun çıkar) şeride sığmayıp kesilmesin: süresi içinde parça parça gösterilir. */
  const MAX = 90;
  function pieces(t) {
    if (t.length <= MAX) return [t];
    const mid = t.length / 2;
    let best = -1;
    for (const re of [/[.?!…]\s/g, /[,;:]\s/g, /\s[-–—]\s/g, /\s/g]) {
      for (const m of t.matchAll(re)) {
        const at = m.index + m[0].length - 1;
        if (at > t.length * 0.25 && at < t.length * 0.75 && (best < 0 || Math.abs(at - mid) < Math.abs(best - mid))) best = at;
      }
      if (best >= 0) break;
    }
    if (best < 0) return [t];
    return [...pieces(t.slice(0, best).trim()), ...pieces(t.slice(best).trim())];
  }
  function part(c, ms, key = "t") {
    const list = pieces(c[key]);
    if (list.length === 1) return c[key];
    const total = list.reduce((n, x) => n + x.length, 0);
    const pos = ((ms - c.s) / Math.max(1, c.e - c.s)) * total;
    let n = 0;
    for (const x of list) {
      n += x.length;
      if (pos < n) return x;
    }
    return list[list.length - 1];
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
        if (c.o && last.o && !last.o.includes(c.o)) last.o += ` ${c.o}`;
        last.e = Math.max(last.e, c.e);
      } else list.push(c);
    }
    return settle(list);
  }

  /** Satırlar üst üste binmez; aradaki kısa boşlukta yazı kaybolmaz (göz kırpması olmasın). */
  function settle(list) {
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
        if (c.o && last.o) last.o += ` ${c.o}`;
        last.e = c.e;
      } else out.push({ ...c });
    }
    return out;
  }

  /** Okunamayacak kadar kısa duran satır ardındakiyle tek seferde gösterilir (hızlı konuşmada yazı kaçmasın). */
  function readable(list) {
    const out = [];
    for (const c of list) {
      const last = out[out.length - 1];
      if (last && last.e - last.s < Math.max(1500, last.t.length * 55) && c.s - last.e < 1500 && last.t.length + c.t.length <= 110) {
        last.t += ` ${c.t}`;
        if (c.o && last.o) last.o += ` ${c.o}`;
        last.e = Math.max(last.e, c.e);
      } else out.push({ ...c });
    }
    return settle(out);
  }

  /** Eklenti yenilendikten sonra bu sayfada kalan eski kodun hatası. */
  const gone = (m) => /context invalidated/i.test(String(m || "")) || !chrome.runtime?.id;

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
    // Elle yazılmış altyazı (noktalamalı, doğru): YouTube'un çevirisi kusursuz; GMID'in yazmasına gerek yok.
    const manual = (u.searchParams.get("kind") || "") !== "asr";
    const mark = (list) => Object.assign(list, { manual });
    if (!manual) return; // otomatik altyazı kullanılmaz: GMID sesten yazar
    if (tlang.startsWith(TO)) return use(v, mark(parse(text)));
    // Altyazı zaten hedef dilde: yabancı bir videonun elle çevrilmiş altyazısıysa (yt-cc.js seçti) doğrudan gösterilir,
    // değilse video zaten o dilde, şerit gerekmez.
    if (lang.startsWith(TO) && !tlang) return use(v, direct.has(v) ? mark(parse(text)) : []);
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
        const list = r.ok ? withOrig(parse(await r.text()), parse(text)) : [];
        if (list.length) {
          store.set(k, mark(list));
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
    const list = mark(src.map((c) => ({ ...c, o: c.t })));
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
  /** Hedef dildeki elle yazılmış altyazısı doğrudan gösterilecek videolar (yt-cc.js bildirir). */
  const direct = new Set();
  /** Son indirilen YouTube altyazısı: dil değişince yeniden çevrilir. */
  let lastSub = null;
  /** YouTube'un çevirisindeki her satıra, ortası o satıra düşen asıl dil satırları eklenir (iki dil için). */
  function withOrig(list, orig) {
    for (const c of list) {
      c.o = orig
        .filter((x) => (x.s + x.e) / 2 >= c.s && (x.s + x.e) / 2 < c.e)
        .map((x) => x.t)
        .join(" ");
    }
    return list;
  }

  // ------------------------------------------------------------ GMID: sesten yazı (Whisper)
  // Elle yazılmış altyazısı olmayan videoda GMID sesi oynatma yerinin ilerisinden okuyup yazar;
  // hazır olan kısımda şerit ona geçer. GMID kapalıysa/eşleşmemişse yalnız YouTube altyazısı kullanılır.
  let live = null;
  const send = (msg) =>
    new Promise((ok, no) => {
      try {
        chrome.runtime.sendMessage(msg, (r) => (chrome.runtime.lastError || !r || !r.ok ? no(new Error(r?.error || "yok")) : ok(r.data)));
      } catch (e) {
        no(e);
      }
    });
  const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
  /** Reklam oynarken video öğesi reklamın zamanını verir: GMID'e videonun son bilinen yeri gönderilir. */
  let lastAt = 0;
  const ytTime = () => {
    const p = document.getElementById("movie_player");
    const v = p && p.querySelector("video");
    if (v && !p.classList.contains("ad-showing")) lastAt = v.currentTime;
    return lastAt;
  };
  function stopLive() {
    if (live && live.id) send({ type: "cc-stop", id: live.id }).catch(() => {});
    if (live) live.dead = true;
    live = null;
  }
  /** GMID'den gelen hata kısa süre şeritte görünür (neden altyazı yok, anlaşılsın). */
  let note = "";
  let noteUntil = 0;
  function tellUser(t) {
    note = t;
    noteUntil = Date.now() + 8000;
    shown = null;
    loop();
  }
  async function startLive(v, attempt = 0) {
    if (!on || !userOn || (live && live.v === v && !live.dead) || (cuesFor === v && cuesManual)) return;
    // Aynı videoda yeniden başlatılıyorsa eldeki satırlar korunur (yazı bir anda kaybolmasın).
    const old = live && live.v === v ? live : null;
    stopLive();
    const L = { v, id: null, since: 0, cues: old ? old.cues : [], view: old ? old.view : [], covered: old ? old.covered : [], prev: old ? old.covered : [], dead: false, same: old ? old.same : false };
    live = L;
    document.documentElement.classList.add("gmid-cc"); // YouTube'un kendi altyazısı görünmesin
    // Geçici aksaklıkta (GMID meşgul, eklenti arka planı uyandı…) vazgeçilmez: birkaç kez yeniden denenir.
    const retry = (why, again = attempt) => {
      L.dead = true;
      attempt = again;
      // Eklenti güncellendi/yenilendi: bu sekmedeki eski kod artık eklentiyle konuşamaz; yalnız sayfa yenilenince düzelir.
      if (gone(why)) return tellUser("GMID eklentisi güncellendi: altyazı için sayfayı yenile (F5)");
      if (attempt === 1 || attempt === 4) tellUser(`GMID altyazı: ${why}`);
      if (attempt < 6 && live === L) setTimeout(() => live === L && startLive(v, attempt + 1), 2500 * (attempt + 1));
      else if (attempt >= 6) {
        // Vazgeçildi: neden altyazı gelmediği şeritte bir süre kalır.
        tellUser(`GMID altyazı: ${why}`);
        noteUntil = Date.now() + 20000;
      }
    };
    try {
      const video = document.querySelector("#movie_player video");
      const title = (document.title || "").replace(/^\(\d+\)\s*/, "").replace(/\s*-\s*YouTube\s*$/, "");
      const duration = video && isFinite(video.duration) ? video.duration : 0;
      L.id = (await send({ type: "cc-start", url: `https://www.youtube.com/watch?v=${v}`, at: ytTime(), title, duration })).id;
    } catch (e) {
      const m = String(e && e.message);
      return retry(m === "APP_CLOSED" ? "GMID Tool kapalı" : m === "NOT_PAIRED" ? "eklenti GMID ile eşleşmemiş" : m);
    }
    let fails = 0;
    while (live === L && !L.dead) {
      let wait = 1000;
      try {
        const r = await send({ type: "cc-poll", id: L.id, at: ytTime(), since: L.since });
        fails = 0;
        // Oturum durmuş (sekme uzun süre arkadaydı, bilgisayar uyudu…): sessizce yeniden başlatılır, deneme sayılmaz.
        if (r.status === "gone") return retry("yeniden başlatılıyor", L.since > 0 ? -1 : attempt);
        if (r.status === "error") return retry(r.error || "bilinmeyen hata");
        if (r.status === "loading") {
          wait = 600;
          // İlk yazı gelene kadar çalıştığı görünsün.
          note = "GMID altyazıyı hazırlıyor…";
          noteUntil = Date.now() + 1500;
        }
        if (r.lang && r.lang.startsWith(TO)) L.same = true;
        if (r.segs && r.segs.length) {
          L.since += r.segs.length;
          const texts = r.segs.map((x) => x.t);
          let tr = texts;
          if (!L.same) tr = await ask(texts).catch(() => texts);
          // Yeniden başlayan oturum aynı yerleri yeniden yazabilir: yalnız yeni aralığın içinde başlayan eski satırlar
          // atılır. (Önceki parçanın yeni parçaya taşan son satırı kalır; eskiden o da siliniyor, parça aralarında
          // yazı kayboluyordu.)
          const lo = r.segs[0].s - 300;
          const hi = r.segs[r.segs.length - 1].e;
          L.cues = L.cues.filter((c) => c.s < lo || c.s >= hi);
          r.segs.forEach((x, i) => L.cues.push({ s: x.s, e: x.e, t: tr[i] || x.t, o: L.same ? "" : x.t }));
          L.cues.sort((a, b) => a.s - b.s);
          L.view = readable(L.cues);
          shown = null;
        }
        L.covered = L.prev.concat(r.covered || []);
        loop();
      } catch (e) {
        if (++fails >= 5) return retry(String(e && e.message));
      }
      await sleep(wait);
    }
  }
  function use(v, list) {
    cues = list;
    cuesFor = v;
    cuesManual = !!list.manual && list.length > 0;
    if (cuesManual && live && live.v === v) stopLive();
    document.documentElement.classList.toggle("gmid-cc", list.length > 0 && on && (userOn || !YT));
    loop();
  }

  function ytFrame() {
    const p = document.getElementById("movie_player");
    const video = p && p.querySelector("video.html5-main-video, video");
    const v = new URLSearchParams(location.search).get("v") || "";
    const L = live && live.v === v && !live.dead ? live : null;
    if (!p || !video || !on || !userOn || (cuesFor !== v && !L && Date.now() >= noteUntil) || hiddenFor === v || p.classList.contains("ad-showing")) return show(""), false;
    const h = bar();
    if (h.parentNode !== p) p.appendChild(h);
    // Normal altyazı yüksekliği: alttan ~%9; denetimler görünürken onların üstünde.
    const lift = Math.round(p.clientHeight * 0.09);
    h.style.bottom = `${p.classList.contains("ytp-autohide") ? lift : lift + 44}px`;
    h.style.setProperty("--fs", `${Math.round(Math.max(15, Math.min(30, p.clientWidth * 0.024)))}px`);
    const ms = video.currentTime * 1000;
    // Elle yazılmış altyazı varsa YouTube'un çevirisi; yoksa yalnız GMID'in sesten yazdığı (YouTube'un otomatik
    // altyazısı hiç kullanılmaz).
    if (cuesFor === v && cuesManual) show(...both(ms));
    else if (L && !L.same) {
      // Bu yer henüz yazılmadıysa (GMID geride kaldı, ileri sarıldı) şerit boş kalmaz: neden yok, söylenir.
      const behind = L.covered.length > 0 && !L.covered.some(([a, b]) => ms >= a - 500 && ms < b + 500);
      const [t, o] = both(ms, L.view);
      show(t || (Date.now() < noteUntil ? note : behind ? "GMID altyazıyı hazırlıyor…" : ""), t ? o : "");
    }
    else show(Date.now() < noteUntil ? note : "");
    return !video.paused;
  }

  // ------------------------------------------------------------ diğer siteler: <track> altyazısı
  let activeVideo = null;
  let trackCue = "";
  let trackOrig = "";
  function hookTracks(video) {
    if (video.__gmidTr) return;
    const tracks = [...video.textTracks].filter((t) => t.kind === "subtitles" || t.kind === "captions");
    if (!tracks.length) return;
    video.__gmidTr = true;
    const foreign = (t) => !(t.language || "").toLowerCase().startsWith(TO);
    const pick = tracks.find((t) => t.mode === "showing" && foreign(t)) || tracks.find(foreign);
    if (!pick) return;
    pick.mode = "hidden"; // sitenin kendi altyazısı yerine şerit
    pick.addEventListener("cuechange", async () => {
      const raw = [...(pick.activeCues || [])].map((c) => (c.text || "").replace(/<[^>]+>/g, "")).join(" ").replace(/\s+/g, " ").trim();
      activeVideo = video;
      trackOrig = raw;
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
    Object.assign(h.style, { position: "fixed", left: `${r.left}px`, width: `${r.width}px`, right: "auto", top: "auto", bottom: `${innerHeight - r.bottom + r.height * 0.09}px` });
    h.style.setProperty("--fs", `${Math.round(Math.max(14, Math.min(30, r.width * 0.024)))}px`);
    show(trackCue, trackOrig);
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
    if (e.data.__gmid === "cc-ask") return ccOn(on && (userOn || !YT));
    if (e.data.__gmid === "cc-tracks") return;
    if (e.data.__gmid === "cc-direct") {
      direct.add(e.data.v);
      // Altyazı bu bildirimden önce indirildiyse yeniden değerlendirilir.
      if (on && lastSub) fromYouTube(lastSub.url, lastSub.text).catch(() => {});
      return;
    }
    if (e.data.__gmid !== "cc" || !YT) return;
    lastSub = { url: e.data.url, text: e.data.text };
    if (on) fromYouTube(e.data.url, e.data.text).catch(() => {});
  });

  // YouTube'un kendi altyazı görüntüsü şerit açıkken gizli (aynı yazı iki kez görünmesin).
  if (YT) {
    const st = document.createElement("style");
    st.textContent = "html.gmid-cc .ytp-caption-window-container{display:none!important}";
    (document.head || document.documentElement).appendChild(st);
    // CC düğmesinin durumu izlenir; basılıysa (ya da altyazısız videoda tıklandıysa) sistem çalışır.
    const ccBtn = () => document.querySelector("#movie_player .ytp-subtitles-button");
    const pressed = () => ccBtn()?.getAttribute("aria-pressed") === "true";
    const syncCC = () => {
      const want = on && (pressed() || manualOn);
      if (want === userOn) return;
      userOn = want;
      ccOn(userOn);
      if (userOn) kick();
      else {
        stopLive();
        show("");
        document.documentElement.classList.remove("gmid-cc");
      }
      loop();
    };
    setInterval(syncCC, 700);
    const flip = () => {
      const before = pressed();
      setTimeout(() => {
        // Düğme durumunu değiştirmediyse (altyazısı yok) tıklamayı biz karşılarız.
        if (pressed() === before) manualOn = !manualOn;
        else manualOn = false;
        syncCC();
      }, 300);
    };
    document.addEventListener("click", (e) => e.target instanceof Element && e.target.closest(".ytp-subtitles-button") && flip(), true);
    document.addEventListener("keydown", (e) => {
      const t = e.target;
      const typing = t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
      if (!typing && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key === "c" || e.key === "C")) flip();
    }, true);
    document.addEventListener("yt-navigate-finish", () => {
      manualOn = false;
      hiddenFor = null;
      if (live && live.v !== new URLSearchParams(location.search).get("v")) stopLive();
      kick();
      loop();
    });
  }

  /** YouTube dünyasındaki yt-cc.js'e: şerit açık mı ve hedef dil. */
  function ccOn(v) {
    window.postMessage({ __gmid: "cc-on", on: v, lang: TO }, "*");
  }
  /** Çeviri dili değişti: eldeki çeviriler atılır, altyazı ve GMID'in sesten yazısı yeni dille baştan alınır. */
  function setLang(l) {
    l = (l || "tr").toLowerCase();
    if (l === TO) return;
    TO = l;
    store.clear();
    direct.clear();
    cues = [];
    cuesFor = null;
    cuesManual = false;
    trackCue = "";
    shown = null;
    if (window === top || YT) ccOn(on && (userOn || !YT));
    if (YT && lastSub && on) fromYouTube(lastSub.url, lastSub.text).catch(() => {});
    if (live) {
      stopLive();
      kick();
    }
    loop();
  }
  function applyStyle(v) {
    boxed = v === "box";
    if (barEl) barEl.classList.toggle("box", boxed);
  }
  // Her videoda GMID'in kendi yazısı hemen başlar; YouTube'un altyazı çevirisi yalnız GMID'in henüz
  // yazmadığı yerde (ilk saniyeler) ve GMID kapalıyken yedek olarak şeritte görünür.
  function kick(tries = 0) {
    if (!YT || !on) return;
    const v = new URLSearchParams(location.search).get("v") || "";
    if (v && document.querySelector("#movie_player video")) return void startLive(v);
    if (tries < 30) setTimeout(() => kick(tries + 1), 400);
  }
  function apply(v) {
    on = v !== false;
    if (window === top || YT) ccOn(on && (userOn || !YT));
    document.documentElement.classList.toggle("gmid-cc", on && (userOn || !YT) && cues.length > 0);
    if (!on) {
      show("");
      stopLive();
    }
    else {
      loop();
      kick();
    }
  }
  chrome.storage.local.get({ ccTranslate: true, ccStyle: "none", ccDual: true, ccLang: "tr" }, (s) => {
    dual = s.ccDual !== false;
    TO = (s.ccLang || "tr").toLowerCase();
    applyStyle(s.ccStyle);
    apply(s.ccTranslate);
  });
  chrome.storage.onChanged.addListener((c) => {
    if (c.ccStyle) applyStyle(c.ccStyle.newValue);
    if (c.ccDual) {
      dual = c.ccDual.newValue !== false;
      shown = null;
      loop();
    }
    if (c.ccTranslate) apply(c.ccTranslate.newValue);
    if (c.ccLang) setLang(c.ccLang.newValue);
  });
})();
