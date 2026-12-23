<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yönetici: Windows açılınca GMID sunucusu (ve Discord botu) da kendiliğinden açılsın.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import Bilgi from "../Bilgi.svelte";
  import Switch from "../Switch.svelte";

  interface Durum { destekli: boolean; acik: boolean }
  let d = $state<Durum | null>(null);
  let mesgul = $state(false);

  // Eski sunucu sürümünde bu ayar yok: kart hiç görünmez.
  onMount(() => void istek<Durum>("GET", "/api/acilis").then((x) => (d = x)).catch(() => {}));

  async function degistir(acik: boolean) {
    mesgul = true;
    try {
      d = await istek<Durum>("POST", "/api/acilis", { acik });
      notify(acik ? "Sunucu artık Windows'la birlikte açılacak" : "Sunucu kendiliğinden açılmayacak", "check");
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    } finally {
      mesgul = false;
    }
  }
</script>

{#if d?.destekli}
  <section class="panel">
    <div>
      <h3 class="h2"><Icon name="power" />Sunucu Windows'la birlikte açılsın</h3>
      <p class="sub small">Bilgisayarı yeniden başlatınca sunucu ve Discord botu kendiliğinden geri gelir.<Bilgi>Windows oturumun açılınca başlar; penceresi görev çubuğunda küçük durur. Program dosyasını silersen açılmaz.</Bilgi></p>
    </div>
    <Switch label="Sunucu Windows'la birlikte açılsın" checked={d.acik} disabled={mesgul} onchange={degistir} />
  </section>
{/if}

<style>
  .panel { display: flex; align-items: center; justify-content: space-between; gap: 18px; }
  .panel > div { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  p { margin: 0; }
</style>
