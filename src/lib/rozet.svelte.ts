// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Menü ve sekmelerdeki canlı rozetler tek yerden: arkadaşlık isteği, bildirim, fırsat, indirme, hatırlatıcı, sayaç, kayıt.
import { api } from "./api";
import { on } from "./bus";
import { dealsBadge } from "./dealsBadge.svelte";
import { activeSummary } from "./downloads.svelte";
import type { NavGroup } from "./nav";
import { sosyal } from "./social.svelte";

export interface Rozet {
  yazi: string;
  ton: "red" | "teal";
  ipucu: string;
}

const ajanda = $state({ kayit: false, gelen: 0, yaklasan: 0, sayac: 0 });

/** Ajanda rozetlerini canlı tutar; durduran işlevi döndürür. */
export function rozetBaslat(): () => void {
  const ders = async () => {
    const s = await api.lecture.status().catch(() => null);
    ajanda.kayit = !!s && (s.recording || s.finishing);
  };
  const hatir = async () => {
    const l = await api.reminders.list().catch(() => []);
    const n = Date.now();
    ajanda.gelen = l.filter((r) => !r.done && r.dueAt <= n).length;
    ajanda.yaklasan = l.filter((r) => !r.done && r.dueAt > n).length;
  };
  const sayac = async () => {
    const t = await api.timers.state().catch(() => null);
    ajanda.sayac = t ? (t.stopwatch.running ? 1 : 0) + t.countdowns.filter((c) => c.endsAt !== null && !c.finished).length : 0;
  };
  void ders();
  void hatir();
  void sayac();
  const tik = setInterval(() => void hatir(), 30_000);
  const d = [on("lecture-changed", () => void ders()), on("reminders-changed", () => void hatir()), on("alarm-changed", () => void hatir()), on("timers-changed", () => void sayac())];
  return () => {
    clearInterval(tik);
    for (const x of d) void x.then((f) => f());
  };
}

export function rozet(id: string): Rozet | null {
  const n = (v: number, ton: Rozet["ton"], ipucu: string): Rozet | null => (v ? { yazi: String(v), ton, ipucu } : null);
  switch (id) {
    case "social": return n(sosyal.gelen.length, "red", "Arkadaşlık isteği");
    case "feed": return n(sosyal.bildirim, "red", "Paylaşımına beğeni ya da yorum");
    case "deals": return n(dealsBadge.count, "red", dealsBadge.wish ? "İstek listende indirime giren oyun var" : "Yeni ücretsiz oyun var");
    case "videos": return n(activeSummary().count, "teal", "İndirme sürüyor");
    case "lecture": return ajanda.kayit ? { yazi: "", ton: "red", ipucu: "Kayıt sürüyor" } : null;
    case "reminders": return n(ajanda.gelen, "red", "Zamanı gelen hatırlatıcı") ?? n(ajanda.yaklasan, "teal", "Yaklaşan hatırlatıcı");
    case "timer": return n(ajanda.sayac, "teal", "Çalışan sayaç");
  }
  return null;
}

/** Menüdeki girişin rozeti: önce ilgilenilmesi gereken (kırmızı), yoksa süren iş. Yaklaşan hatırlatıcı menüde sayılmaz. */
export function grupRozeti(g: NavGroup): Rozet | null {
  const r = g.tabs.flatMap((t) => t.parts).filter((p) => p.id !== "reminders" || ajanda.gelen).map((p) => rozet(p.id)).filter((x): x is Rozet => !!x);
  const k = r.filter((x) => x.ton === "red");
  if (k.length > 1 && k.every((x) => x.yazi)) return { yazi: String(k.reduce((a, x) => a + Number(x.yazi), 0)), ton: "red", ipucu: k.map((x) => `${x.ipucu}: ${x.yazi}`).join(" · ") };
  return k[0] ?? r[0] ?? null;
}
