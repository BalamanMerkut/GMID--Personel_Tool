// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Oyun masasında gönderilen hediyeler: bardak, alan kişinin yerinde (MasaHediye) 10 dakika durur. Ücretler sunucudaki
// `ikram.rs` ile aynı; altın gönderenin kasasından düşer, kimseye geçmez.
export type IkramTuru = "cay" | "kahve" | "simit" | "lokum" | "limonata" | "pasta";
export const IKRAMLAR: { tur: IkramTuru; ad: string; altin: number }[] = [
  { tur: "cay", ad: "Çay", altin: 10 },
  { tur: "kahve", ad: "Kahve", altin: 25 },
  { tur: "simit", ad: "Simit", altin: 30 },
  { tur: "lokum", ad: "Lokum", altin: 50 },
  { tur: "limonata", ad: "Limonata", altin: 75 },
  { tur: "pasta", ad: "Pasta", altin: 250 },
];
export const ikramAdi = (t: string) => IKRAMLAR.find((x) => x.tur === t)?.ad ?? "Hediye";

/** Kişi → önündeki hediye. Yalnız masada otururken dolu (`Hediyeler.svelte` doldurur ve boşaltır). */
export const masada = $state<{ ikram: Record<string, { tur: IkramTuru; kimden: string; bitis: number }> }>({ ikram: {} });

/** Adın yönelme eki: Ali'ye, Zeynep'e, Umut'a, Ayla'ya, Can42'ye. Süslü harfler sadesi gibi okunur. */
export function kime(ad: string): string {
  const s = ad.normalize("NFKC").toLocaleLowerCase("tr").replace(/[^\p{L}\p{N}]+$/u, "");
  const son = s.at(-1) ?? "";
  const rakam = { "0": "a", "1": "e", "2": "ye", "3": "e", "4": "e", "5": "e", "6": "ya", "7": "ye", "8": "e", "9": "a" }[son];
  if (rakam) return `${ad}'${rakam}`;
  const unlu = [...s].reverse().find((h) => "aeıioöuüâîû".includes(h));
  const ek = unlu && "aıouâû".includes(unlu) ? "a" : "e";
  return `${ad}'${"aeıioöuüâîû".includes(son) && son ? "y" : ""}${ek}`;
}
