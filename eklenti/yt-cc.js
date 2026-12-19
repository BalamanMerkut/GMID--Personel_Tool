// GMID Tool eklentisi — YouTube'un kendi dünyasında: çeviri şeridi açıkken videonun altyazısını açar ki oynatıcı
// altyazıyı indirsin (sniff.js yakalar, translate.js çevirip şeritte gösterir). YouTube'un kendi altyazı görüntüsü
// şerit açıkken gizlenir. Türkçe altyazılı videoya dokunulmaz.
(() => {
  if (window.__gmidYtCc) return;
  Object.defineProperty(window, "__gmidYtCc", { value: true });
  let on = false;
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
      if (cur.languageCode) return; // altyazı zaten açık: oynatıcı indirdi/indirecek
      // Elle yazılmış altyazı (önce İngilizce), yoksa otomatik altyazı.
      const manual = list.filter((t) => t.kind !== "asr");
      // Yalnız elle yazılmış altyazı açılır (otomatik altyazı yerine GMID sesten yazar).
      const pick = manual.find((t) => /^en/.test(t.languageCode)) || manual[0];
      if (!pick) return;
      if (/^tr/.test(pick.languageCode)) return;
      p.setOption("captions", "track", { languageCode: pick.languageCode, kind: pick.kind });
    } catch {
      /* YouTube değiştiyse sessizce geç */
    }
  }

  const tell = (v, manual) => window.postMessage({ __gmid: "cc-tracks", v, manual }, "*");

  window.addEventListener("message", (e) => {
    if (e.source !== window || !e.data || e.data.__gmid !== "cc-on") return;
    on = !!e.data.on;
    if (on) ensure();
  });
  window.postMessage({ __gmid: "cc-ask" }, "*");
  document.addEventListener("yt-navigate-finish", () => {
    doneFor = "";
    setTimeout(ensure, 800);
  });
})();
