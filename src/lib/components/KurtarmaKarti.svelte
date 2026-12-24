<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Veritabanı bozulup açılışta yedekten kurtarıldıysa bir kez, her ekranda söylenir (src-tauri/src/kurtarma.rs).
  import { fly } from "svelte/transition";
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { setJson } from "../settings.svelte";
  import Bilgi from "./Bilgi.svelte";

  let { yedek, onkapat }: { yedek: string | null; onkapat: () => void } = $props();

  const tarih = $derived(yedek ? new Date(yedek.replace(" ", "T")).toLocaleString("tr-TR", { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" }) : "");
  function kapat() {
    void setJson("veri.kurtarma", null);
    onkapat();
  }
</script>

<aside class="kart" role="status" transition:fly={{ y: 24, duration: 260 }}>
  <header><Icon name="shield" size={18} /><b>{yedek ? "Verilerin yedekten kurtarıldı" : "GMID baştan başladı"}</b></header>
  <p>
    {#if yedek}Veri dosyası bozulmuştu; <b>{tarih}</b> yedeği yerine kondu.{:else}Veri dosyası bozulmuştu ve sağlam yedek yoktu.{/if}
    <Bilgi>Bu genelde elektrik kesilince ya da bilgisayar donup kapanınca olur. Notların, Notlar klasöründeki kopyalarından geri alındı.{yedek ? " Yedekten sonra eklediğin başka şeyler gelmemiş olabilir." : ""} Bozulan dosya silinmedi, Yedekler klasöründe duruyor.</Bilgi>
  </p>
  <div class="alt">
    <button class="btn sm" onclick={kapat}>Tamam</button>
    <button class="btn ghost sm" onclick={() => api.openDataFolder("Yedekler")}><Icon name="folder" />Yedekler klasörü</button>
  </div>
</aside>

<style>
  .kart { position: fixed; right: 18px; bottom: 18px; z-index: 61; width: min(380px, calc(100vw - var(--side-w) - 36px)); padding: 16px 18px; border-radius: 16px; background: linear-gradient(160deg, #1d2430, #171a1e 70%); border: 1px solid var(--gold-dim); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55); }
  header { display: flex; align-items: center; gap: 9px; color: var(--gold-glow); }
  header b { font: 700 16px var(--f-display); }
  p { margin: 10px 0 14px; font-size: 14px; line-height: 1.45; }
  .alt { display: flex; gap: 8px; }
</style>
