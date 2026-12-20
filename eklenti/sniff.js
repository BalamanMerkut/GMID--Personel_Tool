// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID Tool eklentisi — sayfanın kendi dünyasında çalışır (oynatıcıyla aynı yerde).
// Bazı film siteleri yayın listesinin (HLS, m3u8) adresini ve türünü gizler: ".txt", ".png" ya da
// "text/plain" gibi görünür, ağ trafiğinden anlaşılmaz. Burada oynatıcının indirdiği yanıtın
// İÇERİĞİNE bakılır: "#EXTM3U" ile başlıyorsa bu bir yayın listesidir, "WEBVTT" ile başlıyorsa
// (ya da SRT biçimindeyse) altyazıdır; adresi eklentiye bildirilir.
// Hiçbir yanıt değiştirilmez, hiçbir şey dışarı gönderilmez.
(() => {
  if (window.__gmidSniff) return;
  Object.defineProperty(window, "__gmidSniff", { value: true });
  const MAX = 2 * 1024 * 1024;
  const SKIP = /^(video|audio|font)\/|json|html|javascript|ecmascript|css|wasm|svg|protobuf|grpc/;
  const seen = new Set();

  const SRT = /^\uFEFF?\d+\r?\n\d\d:\d\d:\d\d[,.]\d+ --> /;
  function report(url, text) {
    if (typeof text !== "string") return;
    const sub = /^\uFEFF?WEBVTT/.test(text) || SRT.test(text);
    if (!sub && !text.startsWith("#EXTM3U")) return;
    try {
      url = new URL(url, location.href).href;
    } catch {
      return;
    }
    if (!/^https?:/.test(url) || seen.has(url)) return;
    seen.add(url);
    if (sub) return window.postMessage({ __gmid: "sub", url }, "*");
    const master = text.includes("#EXT-X-STREAM-INF") || text.includes("#EXT-X-MEDIA:");
    const lines = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
    // Altyazı parçalarından oluşan liste video değildir.
    if (!master && lines.some((l) => !l.startsWith("#") && /\.(vtt|webvtt|srt)(\?|$)/i.test(l))) return;
    // Ana listenin alt listeleri (tek kalite, dublaj sesi, altyazı) ayrı video gibi görünmesin: ana liste
    // seçilince yt-dlp hepsini birlikte indirip birleştirir.
    const children = [];
    if (master) {
      for (const l of lines) {
        const u = l.startsWith("#") ? (/URI="([^"]+)"/.exec(l) || [])[1] : l;
        if (!u) continue;
        try {
          children.push(new URL(u, url).href);
        } catch {
          /* geç */
        }
      }
    }
    // Ana liste (çözünürlük seçenekleri) tek kalitelik listeden önce denenir.
    window.postMessage({ __gmid: "hls", url, master, children: children.slice(0, 60) }, "*");
  }

  const native = (fn, name) => {
    try {
      Object.defineProperty(fn, "toString", { value: () => `function ${name}() { [native code] }` });
    } catch {
      /* yok say */
    }
    return fn;
  };

  // YouTube altyazısı (çeviri şeridi için): oynatıcının kendi isteği okunur, değiştirilmez.
  const CC = /\/api\/timedtext/;
  const cc = (url, text) => {
    if (typeof text === "string" && text.length < MAX) window.postMessage({ __gmid: "cc", url: String(url), text }, "*");
  };

  // XMLHttpRequest (hls.js, video.js, JW Player…)
  const XHR = XMLHttpRequest.prototype;
  const open = XHR.open;
  const send = XHR.send;
  XHR.open = native(function (method, url) {
    try {
      this.__gmidUrl = String(url);
    } catch {
      /* yok say */
    }
    return open.apply(this, arguments);
  }, "open");
  XHR.send = native(function () {
    this.addEventListener("load", function () {
      try {
        const url = this.responseURL || this.__gmidUrl;
        if (CC.test(url)) {
          if (this.responseType === "" || this.responseType === "text") cc(url, this.responseText);
          return;
        }
        if (SKIP.test((this.getResponseHeader("content-type") || "").toLowerCase())) return;
        if (this.responseType === "" || this.responseType === "text") {
          if (this.responseText.length < MAX) report(url, this.responseText);
        } else if (this.responseType === "arraybuffer" && this.response && this.response.byteLength < MAX) {
          const head = new TextDecoder().decode(new Uint8Array(this.response, 0, Math.min(7, this.response.byteLength)));
          if (head === "#EXTM3U") report(url, new TextDecoder().decode(this.response));
        }
      } catch {
        /* yok say */
      }
    });
    return send.apply(this, arguments);
  }, "send");

  // fetch: yanıtın yalnızca ilk parçasına bakılır; yayın listesi değilse okumayı hemen bırakır.
  const origFetch = window.fetch;
  if (typeof origFetch === "function") {
    window.fetch = native(function () {
      const p = origFetch.apply(this, arguments);
      p.then((r) => {
        try {
          if (CC.test(r.url)) {
            if (r.ok) r.clone().text().then((t) => cc(r.url, t), () => {});
            return;
          }
          const type = (r.headers.get("content-type") || "").toLowerCase();
          const len = Number(r.headers.get("content-length") || 0);
          // Yayın listesi olamayacak türler (JSON, sayfa, betik, yazı tipi…) kopyalanıp okunmaz.
          if (!r.ok || !r.body || len > MAX || SKIP.test(type)) return;
          const reader = r.clone().body.getReader();
          const decoder = new TextDecoder();
          let text = "";
          const pump = () =>
            reader.read().then(({ done, value }) => {
              if (value) text += decoder.decode(value, { stream: true });
              if (text.length >= 8 && !/^(#EXTM3U|\uFEFF?WEBVTT|\uFEFF?\d)/.test(text)) return reader.cancel();
              if (text.length > MAX) return reader.cancel();
              if (done) return report(r.url, text);
              return pump();
            });
          pump().catch(() => {});
        } catch {
          /* yok say */
        }
      }, () => {});
      return p;
    }, "fetch");
  }
})();
