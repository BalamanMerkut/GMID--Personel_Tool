// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID Tool eklentisi — YouTube'un kendi dünyasında: kullanıcı CC'ye basınca (çeviri açıkken) videonun elle yazılmış altyazısını açar ki oynatıcı
// altyazıyı indirsin (sniff.js yakalar, translate.js çevirip şeritte gösterir). YouTube'un kendi altyazı görüntüsü
// şerit açıkken gizlenir. Altyazısı yalnız hedef dilde olan videoya (video zaten o dilde) dokunulmaz.
(() => {
  if (window.__gmidYtCc) return;
  Object.defineProperty(window, "__gmidYtCc", { value: true });
  let on = false;
  /** Hedef çeviri dili (translate.js bildirir). */
  let lang = "tr";
  let doneFor = "";

  const vid = () => new URLSearchParams(location.search).get("v") || location.pathname.split("/shorts/")[1] || "";

  function ensure(tries = 0) {
    if (!on) return;
    const id = vid();
    const p = document.getElementById("movie_player");
    if (!id || !p || typeof p.getOption !== "function") {
      if (tries < 20) setTimeout(() => ensure(tries + 1), 500);
      return;
    }
    if (doneFor === id) return;
    try {
      p.loadModule && p.loadModule("captions");
      const list = p.getOption("captions", "tracklist") || [];
      if (!list.length) {
        if (tries < 12) setTimeout(() => ensure(tries + 1), 700);
        else {
          doneFor = id;
          tell(id, false);
        }
        return;
      }
      doneFor = id;
      // Elle yazılmış altyazı yoksa (yalnız otomatik ya da hiç) GMID sesten yazar.
      tell(id, list.some((t) => t.kind !== "asr"));
      const cur = p.getOption("captions", "track") || {};
      const manual = list.filter((t) => t.kind !== "asr");
      const inTarget = (t) => (t.languageCode || "").toLowerCase().startsWith(lang);
      const others = manual.filter((t) => !inTarget(t));
      // Elle yazılmış bir altyazı zaten açık: oynatıcı indirdi/indirecek. Otomatik altyazı açıksa elle yazılmışa geçilir.
      if (cur.languageCode && (cur.kind !== "asr" || !manual.length)) {
        // Açık olan, yabancı videonun hedef dildeki elle çevirisiyse doğrudan gösterilsin.
        if (cur.kind !== "asr" && inTarget(cur) && others.length) window.postMessage({ __gmid: "cc-direct", v: id }, "*");
        return;
      }
      // Yalnız elle yazılmış altyazı açılır (otomatik altyazı yerine GMID sesten yazar).
      // Yalnız hedef dilde altyazı var: video büyük olasılıkla zaten o dilde.
      if (!others.length) return;
      // Yabancı videonun hedef dilde elle çevrilmiş altyazısı varsa o (makine çevirisinden iyi) doğrudan gösterilir.
      const human = manual.find(inTarget);
      if (human) window.postMessage({ __gmid: "cc-direct", v: id }, "*");
      const pick = human || others.find((t) => /^en/.test(t.languageCode)) || others[0];
      p.setOption("captions", "track", { languageCode: pick.languageCode, kind: pick.kind });
    } catch {
      /* YouTube değiştiyse sessizce geç */
    }
  }

  const tell = (v, manual) => window.postMessage({ __gmid: "cc-tracks", v, manual }, "*");

  window.addEventListener("message", (e) => {
    if (e.source !== window || !e.data || e.data.__gmid !== "cc-on") return;
    on = !!e.data.on;
    const l = (e.data.lang || "tr").toLowerCase();
    if (l !== lang) {
      lang = l;
      doneFor = ""; // yeni dille altyazı seçimi baştan
    }
    if (on) ensure();
  });
  window.postMessage({ __gmid: "cc-ask" }, "*");
  document.addEventListener("yt-navigate-finish", () => {
    doneFor = "";
    setTimeout(ensure, 800);
  });
})();
