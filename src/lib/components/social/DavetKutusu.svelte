<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Davet bağlantısını yapıştırma alanı; geçerliyse onay penceresini (DavetOnay) açar.
  import { davetCoz, sosyal } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  let davet = $state("");
  function ac() {
    const d = davetCoz(davet);
    if (!d) return notify("Bu bir GMID daveti değil. Discord'daki karttan Bağlan'a basınca gelen bağlantıyı yapıştır", "info");
    davet = "";
    sosyal.davet = d;
  }
</script>

<form onsubmit={(e) => (e.preventDefault(), ac())}>
  <input bind:value={davet} placeholder="https://….trycloudflare.com/baglan#k=…" aria-label="Davet bağlantısı" spellcheck="false" autocomplete="off" />
  <button class="btn sm" disabled={!davet.trim()}>Bağlan</button>
</form>

<style>
  form { display: flex; align-items: center; gap: 10px; }
  input { flex: 1; min-width: 0; padding: 9px 12px; border-radius: 10px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--text); font: inherit; font-size: 13.5px; }
  .sm { padding: 8px 14px; font-size: 13px; }
</style>
