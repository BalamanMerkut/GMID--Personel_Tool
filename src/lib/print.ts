// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Yalnız verilen yazıyı basar (uygulama arayüzü değil): görünmez bir çerçevede beyaz kâğıt üzerine.

function esc(s: string) {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
}

/** Uygulamanın yüklediği yazı tipleri (çerçeve kendi belgesi olduğu için ayrıca tanıtılır). */
function fontFaces(): string {
  const out: string[] = [];
  for (const sh of [...document.styleSheets]) {
    try {
      for (const r of [...sh.cssRules]) if (r instanceof CSSFontFaceRule) out.push(r.cssText);
    } catch {
      /* başka kaynaktan stil: okunamaz */
    }
  }
  return out.join("\n");
}

/** `var(--x)` içeren yazı tipini gerçek değerine çevirir. */
function resolveFont(f: string): string {
  return f.replace(/var\((--[\w-]+)\)/g, (_, v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim() || "sans-serif");
}

export function printHtml(title: string, html: string, font = "Inter, 'Segoe UI', system-ui, sans-serif"): void {
  font = resolveFont(font);
  const f = document.createElement("iframe");
  f.setAttribute("aria-hidden", "true");
  f.style.cssText = "position:fixed;right:0;bottom:0;width:0;height:0;border:0;visibility:hidden";
  document.body.appendChild(f);
  const doc = f.contentDocument!;
  doc.open();
  doc.write(`<!doctype html><html lang="tr"><head><meta charset="utf-8"><title>${esc(title || "Not")}</title>
<style>${fontFaces()}</style><style>
  @page { margin: 18mm 16mm; }
  * { box-sizing: border-box; }
  body { margin: 0; color: #111; background: #fff; font-family: ${font}; font-size: 11.5pt; line-height: 1.55; }
  h1.t { font-size: 20pt; margin: 0 0 12pt; }
  h1, h2, h3 { line-height: 1.25; margin: 14pt 0 6pt; break-after: avoid; }
  p { margin: 0 0 7pt; }
  ul, ol { margin: 0 0 7pt; padding-left: 18pt; }
  ul[data-type="taskList"] { list-style: none; padding-left: 2pt; }
  ul[data-type="taskList"] li { display: flex; gap: 6pt; align-items: flex-start; }
  ul[data-type="taskList"] li > label { flex: none; }
  ul[data-type="taskList"] li > div { flex: 1; }
  blockquote { margin: 0 0 7pt; padding-left: 10pt; border-left: 3px solid #bbb; color: #444; }
  pre, code { font-family: "JetBrains Mono", Consolas, monospace; font-size: 10pt; }
  pre { background: #f3f3f3; padding: 8pt; border-radius: 4pt; white-space: pre-wrap; }
  img { max-width: 100%; height: auto; break-inside: avoid; }
  hr { border: 0; border-top: 1px solid #ccc; margin: 10pt 0; }
  a { color: #111; }
  .ProseMirror-trailingBreak, .ProseMirror-separator { display: none; }
</style></head><body>${title ? `<h1 class="t">${esc(title)}</h1>` : ""}${html}</body></html>`);
  doc.close();
  const go = () => {
    f.contentWindow?.focus();
    f.contentWindow?.print();
    setTimeout(() => f.remove(), 1000);
  };
  // Resimler yüklensin.
  const imgs = [...doc.images].filter((i) => !i.complete);
  if (!imgs.length) setTimeout(go, 50);
  else {
    let left = imgs.length;
    const done = () => --left <= 0 && go();
    imgs.forEach((i) => ((i.onload = done), (i.onerror = done)));
    setTimeout(() => left > 0 && ((left = 0), go()), 3000);
  }
}
