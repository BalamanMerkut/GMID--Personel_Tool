// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Pencere önde değilken (oyun açık, başka programda, simge durumunda) süs hareketleri durur: ekran kartı oyuna kalır.
// Yalnız sonsuz dönen animasyonlar durdurulur; bir kez oynayan geçişler (belirme, kayma) yarıda kalmaz.

let uykuda = false;
const durdurulan = new Set<Animation>();

const sonsuz = (a: Animation) => a.effect?.getTiming().iterations === Infinity;

function durdur() {
  for (const a of document.getAnimations()) {
    if (a.playState !== "running" || !sonsuz(a)) continue;
    a.pause();
    durdurulan.add(a);
  }
}

function uyandir() {
  for (const a of durdurulan) {
    // Bu arada ekrandan kalkan parçanın animasyonu canlandırılmaz.
    const hedef = (a.effect as KeyframeEffect | null)?.target;
    if (hedef?.isConnected) a.play();
  }
  durdurulan.clear();
}

function bak() {
  const uyu = document.visibilityState !== "visible" || !document.hasFocus();
  if (uyu === uykuda) return;
  uykuda = uyu;
  if (uyu) durdur();
  else uyandir();
}

/** Ana pencerede bir kez kurulur. */
export function dinlenmeyiKur() {
  window.addEventListener("focus", bak);
  window.addEventListener("blur", bak);
  document.addEventListener("visibilitychange", bak);
  // Uykudayken ekrana gelen yeni parçaların süsü de başlamasın.
  document.addEventListener("animationstart", () => uykuda && durdur(), true);
  bak();
}
