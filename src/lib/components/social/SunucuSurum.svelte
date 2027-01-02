<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yönetici: GMID sunucusunun sürümü ve "Şimdi güncelle". Adres hiçbir yerde gösterilmez.
  import Bilgi from "../Bilgi.svelte";
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  interface Durum {
    /** Kiralık sunucu (bilgisayardaki deneme sunucusunda bu kart görünmez). */
    sabit?: boolean;
    surum?: string;
    /** Son güncelleme denetimi: "02.01 18:30:07 · Zaten en son sürüm". */
    guncelleme?: string | null;
  }
  let d = $state<Durum | null>(null);

  const oku = () => istek<Durum>("GET", "/api/tunel").then((x) => (d = x)).catch(() => {});
  onMount(() => {
    void oku();
    const t = setInterval(() => void (document.visibilityState === "visible" && oku()), 3000);
    return () => clearInterval(t);
  });

  /** "Şimdi güncelle"ye basıldığı andaki sonuç satırı; yenisi gelene kadar beklenir. */
  let beklenen = $state<string | null | undefined>(undefined);
  const guncelleniyor = $derived(beklenen !== undefined && (d?.guncelleme ?? null) === beklenen);
  async function guncelle() {
    if (!d) return;
    beklenen = d.guncelleme ?? null;
    try {
      await istek("POST", "/api/guncelle");
      // Sunucu yanıt vermezse düğme kilitli kalmasın.
      setTimeout(() => (beklenen = undefined), 120_000);
    } catch (e) {
      beklenen = undefined;
      notify(String(e instanceof Error ? e.message : e), "info");
    }
  }
</script>

{#if d?.sabit}
  <section class="panel">
    <h3 class="h2"><Icon name="server" />GMID sunucusu</h3>
    <div class="satir">
      <button class="btn ghost sm" disabled={guncelleniyor} onclick={guncelle}><Icon name="refresh" size={14} />{guncelleniyor ? "Bakılıyor…" : "Şimdi güncelle"}</button>
      <span class="sub small">{d.guncelleme ? `Sürüm ${d.surum} · son bakış ${d.guncelleme}` : `Sürüm ${d.surum}`}<Bilgi>Sunucu günde dört kez kendiliğinden güncellenir; müzik çalıyorsa bitmesini bekler.</Bilgi></span>
    </div>
  </section>
{/if}

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .satir { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .sm { padding: 6px 11px; font-size: 13px; }
</style>
