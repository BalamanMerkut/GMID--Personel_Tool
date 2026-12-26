// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Yan menünün kişisel düzeni (Discord'daki gibi kategoriler, sıra, gizlenenler), sayfa sekmelerinin sırası ve
// "eski menü" seçimi.
import { groupOf, NAV, type NavGroup, type NavTab } from "./nav";
import { getJson, setJson } from "./settings.svelte";

const ESKI = "ui.menu.eski";
const DUZEN = "ui.menu.duzen";
const SEKME = "ui.sekme.sira";

export interface Kategori {
  id: string;
  /** Boşsa kategorisiz: menünün en üstünde, başlıksız durur (yalnız ilki). */
  ad: string;
  /** Başlığına basınca toplanmış. */
  kapali?: boolean;
  uyeler: string[];
}

/** Hazır düzen: Giriş Salonu tek başına en üstte, altında malikânenin odaları. */
const HAZIR: Kategori[] = [
  { id: "ust", ad: "", uyeler: ["home"] },
  { id: "oyun", ad: "Oyun Salonu", uyeler: ["games", "clips", "masa"] },
  { id: "eglence", ad: "Eğlence Salonu", uyeler: ["friends", "media", "films", "football"] },
  { id: "calisma", ad: "Çalışma Odası", uyeler: ["agenda", "tools"] },
];
export const AD_SINIRI = 24;

export const menu = $state<{ eski: boolean; kategoriler: Kategori[]; gizli: string[]; duzenle: boolean; sekmeler: Record<string, string[]> }>({
  eski: false,
  kategoriler: tamamla([]),
  gizli: [],
  duzenle: false,
  sekmeler: {},
});

/** Bozuk ya da eski kaydı onarır: her giriş tam bir yerde olur, sonradan eklenen giriş hazır düzendeki odasına girer. */
function tamamla(k: Kategori[]): Kategori[] {
  const kopya = (x: Kategori[]) => x.map((y) => ({ ...y, uyeler: [...y.uyeler] }));
  if (!k.length) return kopya(HAZIR);
  const gorulen = new Set<string>();
  const l = k.map((x, i) => ({
    id: String(x.id),
    ad: i ? String(x.ad || "Kategori").slice(0, AD_SINIRI) : "",
    kapali: !!x.kapali,
    uyeler: (x.uyeler ?? []).filter((u) => NAV.some((g) => g.id === u) && !gorulen.has(u) && !!gorulen.add(u)),
  }));
  for (const g of NAV) {
    if (gorulen.has(g.id)) continue;
    const oda = HAZIR.find((x) => x.uyeler.includes(g.id));
    (l.find((x) => x.id === oda?.id) ?? l[l.length - 1]).uyeler.push(g.id);
  }
  return l;
}

/** Ayarlar yüklenince çağrılır. */
export function menuYukle() {
  menu.eski = getJson(ESKI, false);
  const d = getJson<{ sira?: string[]; gizli?: string[]; kategoriler?: Kategori[] }>(DUZEN, {});
  menu.kategoriler = tamamla(Array.isArray(d.kategoriler) ? d.kategoriler : []);
  // Kategoriler gelmeden önce yapılmış sıralama, her odanın içinde korunur.
  const eskiSira = d.sira ?? [];
  if (!d.kategoriler && eskiSira.length) {
    const yer = (id: string) => (eskiSira.includes(id) ? eskiSira.indexOf(id) : 99);
    for (const k of menu.kategoriler) k.uyeler.sort((a, b) => yer(a) - yer(b));
  }
  menu.gizli = d.gizli ?? [];
  menu.sekmeler = getJson<Record<string, string[]>>(SEKME, {});
}

const yaz = () => void setJson(DUZEN, { kategoriler: $state.snapshot(menu.kategoriler), gizli: $state.snapshot(menu.gizli) }).catch(() => {});

export function eskiMenu(v: boolean) {
  menu.eski = v;
  menu.duzenle = false;
  void setJson(ESKI, v).catch(() => {});
}

export const girisi = (id: string): NavGroup => NAV.find((g) => g.id === id)!;

/** Menüde görünen girişler. Gizlenen ya da toplanmış kategorideki giriş, içindeyken yine görünür. */
export function gorunenler(k: Kategori, ekran: string, tutulan: string | null, hepsi = false): NavGroup[] {
  const acik = groupOf(ekran)?.id;
  return k.uyeler.filter((u) => u === acik || u === tutulan || (!menu.gizli.includes(u) && (hepsi || !k.kapali))).map(girisi);
}

/** Taşıma, başlıklarla girişlerin tek listesi üstünde yapılır: giriş, üstünden geçtiği başlığın odasına girer. */
export const baslikTok = (id: string) => `k:${id}`;
const duzListe = () => menu.kategoriler.flatMap((k, i) => (i ? [baslikTok(k.id), ...k.uyeler] : k.uyeler));

function yerlestir(id: string, j: number) {
  const l = duzListe();
  const i = l.indexOf(id);
  j = Math.max(0, Math.min(l.length - 1, j));
  if (i < 0 || i === j) return;
  l.splice(j, 0, ...l.splice(i, 1));
  const yeni = menu.kategoriler.map((k) => ({ ...k, uyeler: [] as string[] }));
  let k = yeni[0];
  for (const t of l) {
    const b = yeni.find((x) => baslikTok(x.id) === t);
    if (b) k = b;
    else k.uyeler.push(t);
  }
  menu.kategoriler = yeni;
  yaz();
}
export const girisTasi = (id: string, hedef: string) => yerlestir(id, duzListe().indexOf(hedef));
export const girisKaydir = (id: string, yon: number) => yerlestir(id, duzListe().indexOf(id) + yon);

export function kategoriKaydir(id: string, yon: number) {
  const i = menu.kategoriler.findIndex((k) => k.id === id);
  const j = i + yon;
  if (i < 1 || j < 1 || j >= menu.kategoriler.length) return;
  menu.kategoriler.splice(j, 0, ...menu.kategoriler.splice(i, 1));
  yaz();
}
export function kategoriTasi(id: string, hedef: string) {
  const yer = (x: string) => menu.kategoriler.findIndex((k) => k.id === x);
  kategoriKaydir(id, yer(hedef) - yer(id));
}

export function kategoriEkle(): string {
  const id = `k${Date.now().toString(36)}`;
  menu.kategoriler.push({ id, ad: "Yeni kategori", uyeler: [] });
  yaz();
  return id;
}

export function kategoriAdi(id: string, ad: string) {
  const k = menu.kategoriler.find((x) => x.id === id);
  const temiz = ad.trim().slice(0, AD_SINIRI);
  if (!k || !temiz || k.ad === temiz) return;
  k.ad = temiz;
  yaz();
}

/** Kategori silinir, içindekiler bir üsttekine geçer. */
export function kategoriSil(id: string) {
  const i = menu.kategoriler.findIndex((x) => x.id === id);
  if (i < 1) return;
  menu.kategoriler[i - 1].uyeler.push(...menu.kategoriler[i].uyeler);
  menu.kategoriler.splice(i, 1);
  yaz();
}

export function kategoriTopla(id: string) {
  const k = menu.kategoriler.find((x) => x.id === id);
  if (!k) return;
  k.kapali = !k.kapali;
  yaz();
}

export function gizle(id: string, v: boolean) {
  menu.gizli = v ? [...menu.gizli.filter((x) => x !== id), id] : menu.gizli.filter((x) => x !== id);
  yaz();
}

export function menuSifirla() {
  menu.kategoriler = tamamla([]);
  menu.gizli = [];
  menu.sekmeler = {};
  yaz();
  void setJson(SEKME, {}).catch(() => {});
}

/** Girişin sekmeleri, kişinin sırasıyla; sonradan eklenen sekme kendi yerinde görünür. */
export function siraliSekmeler(g: NavGroup): NavTab[] {
  const s = menu.sekmeler[g.id];
  if (!s?.length) return g.tabs;
  const yer = (id: string) => (s.includes(id) ? s.indexOf(id) : g.tabs.findIndex((t) => t.id === id) - 0.5);
  return [...g.tabs].sort((a, b) => yer(a.id) - yer(b.id));
}

export function sekmeTasi(g: NavGroup, id: string, hedef: string) {
  const s = siraliSekmeler(g).map((t) => t.id);
  const [i, j] = [s.indexOf(id), s.indexOf(hedef)];
  if (i < 0 || j < 0 || i === j) return;
  s.splice(j, 0, ...s.splice(i, 1));
  menu.sekmeler[g.id] = s;
  void setJson(SEKME, $state.snapshot(menu.sekmeler)).catch(() => {});
}

/** Klavyeyle: Ctrl+Shift+ok, seçili sekmeyi bir yana kaydırır. */
export function sekmeTus(e: KeyboardEvent, g: NavGroup, id: string) {
  if (!e.ctrlKey || !e.shiftKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
  const s = siraliSekmeler(g);
  const h = s[s.findIndex((t) => t.id === id) + (e.key === "ArrowLeft" ? -1 : 1)];
  e.preventDefault();
  if (h) sekmeTasi(g, id, h.id);
}
