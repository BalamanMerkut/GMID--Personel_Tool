// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// GMID topluluğu: Discord davet bağlantısı topluluk listesiyle (GitHub) gelir; yan menü, Giriş Salonu ve
// Hakkında aynı değeri gösterir.
import { api } from "./api";
import { on } from "./bus";
import { girisYap } from "./social.svelte";
import { notify } from "./toast.svelte";

export const community = $state<{ discord: string | null }>({ discord: null });

let started = false;

export function startCommunity(): void {
  if (started) return;
  started = true;
  void api.community.discord().then((d) => (community.discord = d)).catch(() => {});
  void on<string | null>("community", (d) => (community.discord = d));
}

export function joinDiscord(): void {
  if (community.discord) void api.openUrl(community.discord);
}

/** Discord ile giriş (hesabı yoksa açılır). Olmazsa nedeni söylenir; üye değilse yanında "Discord'a katıl" çıkar. */
export async function discordlaGir(): Promise<boolean> {
  try {
    await girisYap();
    return true;
  } catch (e) {
    const neden = String(e instanceof Error ? e.message : e);
    const uyeDegil = neden.includes("sunucusunun üyeleri") && !!community.discord;
    notify(neden, "info", uyeDegil ? { ad: "Discord'a katıl", yap: joinDiscord } : null);
    return false;
  }
}
