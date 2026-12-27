// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Oyun masasında ısmarlananlar: bardak, alan kişinin resminin yanında (Avatar) 10 dakika durur. Ücretler sunucudaki
// `ikram.rs` ile aynı; altın ısmarlayanın kasasından düşer, kimseye geçmez.
export type IkramTuru = "cay" | "kahve" | "simit" | "lokum" | "limonata" | "pasta";
export const IKRAMLAR: { tur: IkramTuru; ad: string; altin: number }[] = [
  { tur: "cay", ad: "Çay", altin: 10 },
  { tur: "kahve", ad: "Kahve", altin: 25 },
  { tur: "simit", ad: "Simit", altin: 30 },
  { tur: "lokum", ad: "Lokum", altin: 50 },
  { tur: "limonata", ad: "Limonata", altin: 75 },
  { tur: "pasta", ad: "Pasta", altin: 250 },
];
export const ikramAdi = (t: string) => IKRAMLAR.find((x) => x.tur === t)?.ad ?? "İkram";

/** Kişi → önündeki ikram. Yalnız masada otururken dolu (`Ikram.svelte` doldurur ve boşaltır). */
export const masada = $state<{ ikram: Record<string, { tur: IkramTuru; kimden: string; bitis: number }> }>({ ikram: {} });
