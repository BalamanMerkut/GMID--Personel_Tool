// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID Tool eklentisi — seçince çevir: sayfada bir yazı seçilince seçimin sonunda küçük bir GMID noktası
// çıkar; farenin ucu noktaya gelince seçilen kelime ya da cümlenin Türkçesi küçük bir kutuda görünür.
// Çeviri altyazıyla aynı yoldan (arka plandaki Google Çeviri) gelir; sayfaya başka hiçbir şey eklenmez.
(() => {
  if (window.__gmidSecim) return;
  window.__gmidSecim = true;
  const TO = "tr";
  let on = true;
  let host = null;
  let root = null;
  let text = "";
  let shownFor = "";
  let hideTimer = 0;

  function ui() {
    if (host && host.isConnected) return root;
    host = document.createElement("div");
    host.dataset.gmid = "secim";
    Object.assign(host.style, { position: "absolute", left: "0", top: "0", width: "0", height: "0", zIndex: "2147483647" });
    root = host.attachShadow({ mode: "closed" });
    root.innerHTML = `<style>
      :host { all: initial; }
      .dot { position: absolute; width: 16px; height: 16px; cursor: pointer; display: none; border-radius: 50%;
        background: url("data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A//www.w3.org/2000/svg%22%20viewBox%3D%220%200%2024%2024%22%20fill%3D%22none%22%20stroke%3D%22%23e3c270%22%20stroke-width%3D%221.3%22%20stroke-linecap%3D%22round%22%20stroke-linejoin%3D%22round%22%3E%3Ccircle%20cx%3D%2212%22%20cy%3D%2212%22%20r%3D%2210.6%22/%3E%3Cpath%20d%3D%22M6.2%2017.6V10h3v7.4M6.2%2010V8.6h1v1.4h1V8.6h1V10%22/%3E%3Cpath%20d%3D%22M14.8%2017.4V10h3v7.6M14.8%2010V8.6h1v1.4h1V8.6h1V10%22/%3E%3Cpath%20d%3D%22M9.2%2017.2v-5.6h5.6v5.6M10%2011.6V8.6h4v3M9.6%208.6%2012%205.2l2.4%203.4%22/%3E%3Cpath%20d%3D%22M11%2017.2v-1.6a1%201%200%200%201%202%200v1.6M5%2018.2q7-2%2014%200%22/%3E%3C/svg%3E") center / 16px no-repeat;
        filter: drop-shadow(0 0 1px rgba(0, 0, 0, 0.55)); transition: transform 0.12s; }
      .dot:hover { transform: scale(1.18); }
      .box { position: absolute; display: none; width: max-content; max-width: 380px; min-width: 120px; padding: 10px 13px; border-radius: 10px;
        background: #1d1f23; color: #f1efe9; border: 1px solid rgba(227, 194, 112, 0.45); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
        font: 500 14.5px/1.45 system-ui, "Segoe UI", sans-serif; white-space: pre-wrap; word-break: break-word; }
      .box .k { display: block; margin-bottom: 4px; font-size: 10.5px; font-weight: 800; letter-spacing: 0.08em; color: #e3c270; }
      .box.wait { color: #a9adb3; }
    </style><div class="dot" title="GMID: Türkçesini göster"></div><div class="box"></div>`;
    const dot = root.querySelector(".dot");
    const box = root.querySelector(".box");
    dot.addEventListener("mouseenter", () => translate());
    dot.addEventListener("mousedown", (e) => (e.preventDefault(), e.stopPropagation(), translate()));
    for (const el of [dot, box]) {
      el.addEventListener("mouseenter", () => clearTimeout(hideTimer));
      el.addEventListener("mouseleave", () => (hideTimer = setTimeout(() => (box.style.display = "none"), 500)));
    }
    box.addEventListener("mousedown", (e) => e.stopPropagation());
    (document.body || document.documentElement).appendChild(host);
    return root;
  }

  function hide() {
    text = "";
    shownFor = "";
    if (!root) return;
    root.querySelector(".dot").style.display = "none";
    root.querySelector(".box").style.display = "none";
  }

  function editable(node) {
    const el = node && (node.nodeType === 1 ? node : node.parentElement);
    return !!el && (el.isContentEditable || !!el.closest("input, textarea, select, [contenteditable=''], [contenteditable='true']"));
  }

  function place() {
    const sel = getSelection();
    const t = sel ? sel.toString().replace(/\s+/g, " ").trim() : "";
    if (!on || !t || t.length > 1500 || !/\p{L}/u.test(t) || !sel.rangeCount || editable(sel.anchorNode)) return hide();
    const rects = [...sel.getRangeAt(sel.rangeCount - 1).getClientRects()].filter((r) => r.width || r.height);
    const r = rects[rects.length - 1];
    if (!r) return hide();
    text = t;
    shownFor = "";
    const R = ui();
    const dot = R.querySelector(".dot");
    R.querySelector(".box").style.display = "none";
    // Seçimin son satırının sağ üst köşesinde (üs gibi): sonraki yazının üstüne binmez.
    const x = Math.min(r.right + 1, document.documentElement.clientWidth - 20) + scrollX;
    const y = r.top - 11 + scrollY;
    Object.assign(dot.style, { left: `${x}px`, top: `${y}px`, display: "block" });
  }

  function translate() {
    if (!text || !root) return;
    const box = root.querySelector(".box");
    const dot = root.querySelector(".dot");
    const left = parseFloat(dot.style.left);
    const maxLeft = document.documentElement.clientWidth + scrollX - 392;
    Object.assign(box.style, { left: `${Math.max(scrollX + 8, Math.min(left - 10, maxLeft))}px`, top: `${parseFloat(dot.style.top) + 18 + 16}px`, display: "block" });
    if (shownFor === text) return;
    const want = text;
    shownFor = want;
    box.className = "box wait";
    box.innerHTML = '<span class="k">GMID ÇEVİRİ</span>Çevriliyor…';
    try {
      chrome.runtime.sendMessage({ type: "translate", texts: [want], to: TO }, (r) => {
        if (shownFor !== want) return;
        const err = chrome.runtime.lastError || !r || !r.ok;
        const out = err ? "" : (r.data && r.data[0]) || "";
        box.className = "box";
        const k = document.createElement("span");
        k.className = "k";
        k.textContent = "GMID ÇEVİRİ";
        box.replaceChildren(
          k,
          err
            ? /context invalidated/i.test(String(chrome.runtime.lastError?.message || ""))
              ? "Eklenti güncellendi: sayfayı yenile (F5)"
              : "Çevrilemedi, biraz sonra yeniden dene."
            : out.toLocaleLowerCase("tr-TR") === want.toLocaleLowerCase("tr-TR")
              ? "Bu yazı zaten Türkçe."
              : out,
        );
      });
    } catch {
      box.className = "box";
      box.textContent = "Eklenti güncellendi: sayfayı yenile (F5)";
    }
  }

  document.addEventListener("mouseup", (e) => {
    if (host && e.composedPath().includes(host)) return;
    setTimeout(place, 10);
  }, true);
  document.addEventListener("keyup", (e) => e.shiftKey && setTimeout(place, 10), true);
  document.addEventListener("mousedown", (e) => {
    if (host && e.composedPath().includes(host)) return;
    hide();
  }, true);
  document.addEventListener("keydown", (e) => e.key === "Escape" && hide(), true);
  document.addEventListener("selectionchange", () => {
    const sel = getSelection();
    if (text && (!sel || !sel.toString().trim())) hide();
  });

  try {
    chrome.storage.local.get({ selTranslate: true }, (s) => (on = s.selTranslate !== false));
    chrome.storage.onChanged.addListener((c) => {
      if (c.selTranslate) {
        on = c.selTranslate.newValue !== false;
        if (!on) hide();
      }
    });
  } catch {
    /* eklenti yenilendiyse */
  }
})();
