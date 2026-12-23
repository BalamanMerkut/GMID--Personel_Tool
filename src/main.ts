// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
/*! @license GMID Tool - Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz, yapay zekâ eğitiminde kullanılamaz. */
// Sadece Latin + Türkçe karakterler (diğer alfabeler paketi büyütmesin).
import "@fontsource/montserrat/latin-600.css";
import "@fontsource/montserrat/latin-ext-600.css";
import "@fontsource/montserrat/latin-700.css";
import "@fontsource/montserrat/latin-ext-700.css";
import "@fontsource/montserrat/latin-800.css";
import "@fontsource/montserrat/latin-ext-800.css";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/latin-ext-400.css";
import "@fontsource/inter/latin-500.css";
import "@fontsource/inter/latin-ext-500.css";
import "@fontsource/inter/latin-600.css";
import "@fontsource/inter/latin-ext-600.css";
import "./app.css";
import { mount, type Component } from "svelte";
import { currentView } from "./lib/api";
import { dinlenmeyiKur } from "./lib/dinlen";

// Tarayıcının kendi sağ tık menüsü (videoda "Tüm kontrolleri göster", "Geri", "Yazdır"…) uygulamada
// görünmesin; yazı alanlarında kopyala/yapıştır menüsü kalsın.
document.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement | null;
  if (!t?.closest("input, textarea, [contenteditable=''], [contenteditable='true']")) e.preventDefault();
});

// Her pencere sadece kendi arayüzünü yükler (gösterge penceresi notları, notlar Ses ekranını yüklemez).
const view = currentView();
document.documentElement.dataset.view = view.kind;
if (view.kind === "main") dinlenmeyiKur();

async function root(): Promise<{ component: Component<any>; props: Record<string, unknown> }> {
  switch (view.kind) {
    case "osd":
      return { component: (await import("./lib/windows/Osd.svelte")).default, props: {} };
    case "dikte":
      return { component: (await import("./lib/windows/DictationPill.svelte")).default, props: {} };
    case "panel":
      return { component: (await import("./lib/windows/GamePanel.svelte")).default, props: {} };
    case "alarm":
      return { component: (await import("./lib/windows/Alarm.svelte")).default, props: {} };
    case "alerts":
      return { component: (await import("./lib/windows/Alerts.svelte")).default, props: {} };
    case "quicknote":
      return { component: (await import("./lib/windows/NoteWindow.svelte")).default, props: {} };
    case "cizim":
      return { component: (await import("./lib/windows/DrawBoard.svelte")).default, props: {} };
    case "sticky":
      return { component: (await import("./lib/windows/NoteWindow.svelte")).default, props: { id: view.id } };
    default:
      return { component: (await import("./App.svelte")).default, props: {} };
  }
}

void root().then(({ component, props }) => mount(component, { target: document.getElementById("app")!, props }));

// Sesle yazma GMID'in kendi penceresindeyken: yazı (Ctrl+V yerine) imlecin olduğu yere doğrudan konur.
if (["main", "quicknote", "sticky"].includes(view.kind)) {
  const label = view.kind === "sticky" ? `sticky-${view.id}` : view.kind;
  void import("./lib/insert").then((m) => m.listenDictationInsert(label));
}
