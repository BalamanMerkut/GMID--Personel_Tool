<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "Başka oyunun masasında oturuyorsun" şeridi: masaya dön ya da oradan kalk (aynı anda tek masada oynanır).
  import { odaHamle, type OdaOyunu } from "../../salon-oda";
  import { notify } from "../../toast.svelte";
  import OyunSimge from "./OyunSimge.svelte";

  let { baska, git, kalkti }: { baska: { id: number; oyun: OdaOyunu }; git?: (oyun: OdaOyunu) => void; kalkti?: () => void } = $props();

  const OYUN: Record<OdaOyunu, string> = { rulet: "Rulet", okey: "Okey", okey101: "101 Okey", tavla: "Tavla", emlak: "Emlak", bjmasa: "Blackjack", kazik: "Dost Kazığı", satranc: "Satranç", dama: "Dama" };
  let kalkiyor = $state(false);
  async function kalk() {
    kalkiyor = true;
    try {
      await odaHamle(baska.id, "kalk");
      kalkti?.();
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    } finally {
      kalkiyor = false;
    }
  }
</script>

<div class="baska" role="status">
  <span class="amb"><OyunSimge ad={baska.oyun} boy={26} /></span>
  <span class="yazi"><b>{OYUN[baska.oyun]} masasında oturuyorsun</b><span class="sub">Aynı anda tek masada oynanır. Oyun sürüyorsa kalkınca yerine bilgisayar geçer.</span></span>
  <button class="btn sm" onclick={() => git?.(baska.oyun)}>Masaya dön</button>
  <button class="btn ghost sm" disabled={kalkiyor} onclick={kalk}>Masadan kalk</button>
</div>

<style>
  .baska { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; width: fit-content; max-width: 100%; padding: 10px 16px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.45); background: rgba(12, 10, 9, 0.72); }
  .amb { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 50%; background: rgba(227, 194, 112, 0.14); }
  .yazi { display: flex; flex-direction: column; gap: 2px; text-align: left; min-width: 0; flex: 1 1 240px; }
  .sub { font-size: 12px; }
</style>
