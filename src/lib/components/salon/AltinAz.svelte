<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Altını masaya yetmeyen: ne kadar gerektiği, kendisinde ne kadar olduğu ve hazır ödülü varsa oracıkta alması.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";

  let { gerek, altin }: { gerek: number; altin: number } = $props();

  type Odul = { ad: string; kalan: number; miktar: number };
  let oduller = $state<Odul[]>([]);
  let mesgul = $state(false);
  const yaz = (n: number) => n.toLocaleString("tr-TR");
  const hazir = $derived(oduller.filter((o) => o.kalan <= 0));
  const siradaki = $derived(oduller.length && !hazir.length ? Math.min(...oduller.map((o) => o.kalan)) : 0);

  async function yukle() {
    try {
      oduller = (await istek<{ oduller: Odul[] }>("GET", "/api/salon")).oduller;
    } catch {
      /* ödül satırı görünmez, gereken altın yine yazar */
    }
  }
  async function al() {
    mesgul = true;
    let toplam = 0;
    try {
      for (const o of hazir) toplam += (await istek<{ kazanilan: number }>("POST", "/api/salon/odul", { tur: o.ad })).kazanilan;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    }
    if (toplam) {
      ses("kazan");
      notify(`+${yaz(toplam)} altın kasanda`, "coin");
    }
    await yukle();
    mesgul = false;
  }
  onMount(() => void yukle());
</script>

<div class="az" role="status">
  <Icon name="coin" size={18} />
  <span><b>Altının yetmiyor</b>En az {yaz(gerek)} gerekli, sende {yaz(altin)} var{siradaki ? `; sıradaki ödülün ${siradaki < 3_600_000 ? `${Math.ceil(siradaki / 60_000)} dk` : `${Math.ceil(siradaki / 3_600_000)} saat`} sonra` : ""}.</span>
  {#if hazir.length}<button class="btn sm" disabled={mesgul} onclick={al}>Ödülünü al · +{yaz(hazir.reduce((t, o) => t + o.miktar, 0))}</button>{/if}
</div>

<style>
  .az { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 10px; padding: 10px 12px; border-radius: 12px; border: 1px solid var(--gold-dim); background: rgba(227, 194, 112, 0.1); color: var(--gold-glow); }
  .az span { flex: 1 1 150px; display: flex; flex-direction: column; gap: 2px; font-size: 13px; color: var(--text); }
  .az b { color: var(--gold-glow); font-size: 14px; }
  .az .btn { flex: 1 1 auto; justify-content: center; }
</style>
