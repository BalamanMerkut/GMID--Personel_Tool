// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Yan menünün daraltılmış (yalnız ikon) hâli; seçim bu bilgisayarda hatırlanır.
const KEY = "gmid.side.mini";

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export const side = $state({ mini: read(), narrow: false });

/** Kullanıcı düğmeye basınca: dar pencerenin otomatik daraltması da bırakılır. */
export function setMini(v: boolean) {
  side.mini = v;
  side.narrow = false;
  try {
    localStorage.setItem(KEY, v ? "1" : "0");
  } catch {
    /* önemsiz */
  }
}

export function isMini(): boolean {
  return side.mini || side.narrow;
}
