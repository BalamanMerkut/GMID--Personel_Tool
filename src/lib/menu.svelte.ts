// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Yan menünün kişisel düzeni: sıra, gizlenenler ve "eski menü" seçimi.
import { groupOf, NAV, type NavGroup } from "./nav";
import { getJson, setJson } from "./settings.svelte";

const ESKI = "ui.menu.eski";
const DUZEN = "ui.menu.duzen";

export const menu = $state<{ eski: boolean; sira: string[]; gizli: string[]; duzenle: boolean }>({ eski: false, sira: [], gizli: [], duzenle: false });

/** Ayarlar yüklenince çağrılır. */
export function menuYukle() {
  menu.eski = getJson(ESKI, false);
  const d = getJson<{ sira?: string[]; gizli?: string[] }>(DUZEN, {});
  menu.sira = d.sira ?? [];
  menu.gizli = d.gizli ?? [];
}

const yaz = () => void setJson(DUZEN, { sira: menu.sira, gizli: menu.gizli }).catch(() => {});

export function eskiMenu(v: boolean) {
  menu.eski = v;
  menu.duzenle = false;
  void setJson(ESKI, v).catch(() => {});
}

/** Kişinin sırasıyla bütün girişler; sonradan eklenen girişler kendi yerinde görünür. */
export function siraliMenu(): NavGroup[] {
  const yer = (id: string) => {
    const i = menu.sira.indexOf(id);
    return i >= 0 ? i : NAV.findIndex((g) => g.id === id) - 0.5;
  };
  return menu.sira.length ? [...NAV].sort((a, b) => yer(a.id) - yer(b.id)) : NAV;
}

/** Menüde görünenler: gizlenen giriş, içindeyken yine görünür. */
export function gorunenMenu(ekran: string): NavGroup[] {
  const acik = groupOf(ekran)?.id;
  return siraliMenu().filter((g) => !menu.gizli.includes(g.id) || g.id === acik);
}

export function tasi(id: string, hedef: number) {
  const s = siraliMenu().map((g) => g.id);
  const i = s.indexOf(id);
  const j = Math.max(0, Math.min(s.length - 1, hedef));
  if (i < 0 || i === j) return;
  s.splice(j, 0, ...s.splice(i, 1));
  menu.sira = s;
  yaz();
}

export function gizle(id: string, v: boolean) {
  menu.gizli = v ? [...menu.gizli.filter((x) => x !== id), id] : menu.gizli.filter((x) => x !== id);
  yaz();
}

/** İlk açılıştaki seçim: istenenler üstte, istenmeyenler gizli. */
export function menuKur(sira: string[], gizli: string[]) {
  menu.sira = [...sira, ...NAV.map((g) => g.id).filter((x) => !sira.includes(x))];
  menu.gizli = gizli;
  yaz();
}

export function menuSifirla() {
  menu.sira = [];
  menu.gizli = [];
  yaz();
}
