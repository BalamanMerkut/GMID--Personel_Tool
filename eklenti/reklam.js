// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID reklam engelleyici: sayfadaki reklam kutularını gizler ve YouTube video reklamlarını atlar.
// Reklam isteklerinin kendisi tarayıcıda kurallarla engellenir (background.js, reklam/*.json).
(() => {
  if (window.__gmidReklam) return;
  window.__gmidReklam = true;

  // Çerçevelerde sitenin kendisi (üst sayfa) esas alınır: "bu sitede kapat" içindeki reklam çerçevelerini de kapsasın.
  const top = (location.ancestorOrigins && location.ancestorOrigins.length
    ? location.ancestorOrigins[location.ancestorOrigins.length - 1]
    : location.origin).replace(/^[a-z]+:\/\//, "").replace(/:\d+$/, "").replace(/^www\./, "");
  const isYT = /(^|\.)youtube\.com$/.test(location.hostname) && window === window.top;

  // Yalnız yaygın, adı açıkça reklam olan kutular: yanlışlıkla içerik gizlenmesin.
  const GENERIC = [
    "ins.adsbygoogle", ".adsbygoogle", '[id^="div-gpt-ad"]', '[id^="google_ads_iframe"]',
    'iframe[src*="googlesyndication.com"]', 'iframe[src*="doubleclick.net"]', 'iframe[src*="amazon-adsystem.com"]',
    ".GoogleActiveViewElement", 'div[aria-label="Advertisement"]', 'div[aria-label="Reklam"]',
    ".ad-slot", ".adslot", ".ad-banner", ".banner-ad", "#ad-banner", ".reklam-alani", ".reklamAlani",
    '[id^="taboola-"]', ".trc_related_container", ".OUTBRAIN", '[data-widget-id^="outbrain"]',
  ];
  const YOUTUBE = [
    "ytd-ad-slot-renderer", "ytd-in-feed-ad-layout-renderer", "ytd-banner-promo-renderer", "ytd-statement-banner-renderer",
    "ytd-promoted-sparkles-web-renderer", "ytd-promoted-video-renderer", "ytd-display-ad-renderer", "ytd-companion-slot-renderer",
    "#player-ads", "#masthead-ad", "ytd-rich-item-renderer:has(> #content > ytd-ad-slot-renderer)", ".ytp-ad-overlay-container",
    'ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"]',
    "ytm-promoted-sparkles-web-renderer", "ad-slot-renderer", "ytm-companion-ad-renderer",
  ];

  let style = null;
  let timer = null;
  function apply(on) {
    if (on && !style) {
      style = document.createElement("style");
      style.id = "gmid-reklam";
      style.textContent = `${GENERIC.concat(isYT ? YOUTUBE : []).join(",\n")} { display: none !important; }`;
      (document.head || document.documentElement).appendChild(style);
    } else if (!on && style) {
      style.remove();
      style = null;
    }
    if (isYT) {
      clearInterval(timer);
      timer = on ? setInterval(skipVideoAd, 250) : null;
      if (!on) restore();
    }
  }

  // YouTube video reklamı: sesi kıs, sonuna sar, "Atla" düğmesi çıkarsa bas; reklam bitince ses ve hız geri gelir.
  let saved = null;
  function skipVideoAd() {
    const p = document.querySelector(".html5-video-player");
    const v = p && p.querySelector("video");
    if (!p || !v) return;
    if (p.classList.contains("ad-showing")) {
      if (!saved) saved = { muted: v.muted, rate: v.playbackRate };
      const skip = p.querySelector(".ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-container button");
      if (skip) skip.click();
      v.muted = true;
      if (Number.isFinite(v.duration) && v.duration > 0 && v.currentTime < v.duration - 0.2) v.currentTime = v.duration - 0.1;
      if (v.playbackRate < 16) v.playbackRate = 16;
    } else if (saved) {
      restore();
    }
  }
  function restore() {
    const v = document.querySelector(".html5-video-player video");
    if (v && saved) {
      v.muted = saved.muted;
      v.playbackRate = saved.rate;
    }
    saved = null;
  }

  const offHere = (list) => (list || []).some((h) => top === h || top.endsWith("." + h));
  const read = () =>
    chrome.storage.local.get({ adblock: true, adblockOff: [] }, (s) => apply(s.adblock !== false && !offHere(s.adblockOff)));
  read();
  chrome.storage.onChanged.addListener((c) => (c.adblock || c.adblockOff) && read());
})();
