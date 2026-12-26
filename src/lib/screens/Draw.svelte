<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun Masası → Çizim Tahtası: ayrı penceredeki tahtanın aynısı, uygulamanın içinde.
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import Bilgi from "../components/Bilgi.svelte";
  import DrawBoard from "../windows/DrawBoard.svelte";
</script>

<section class="draw">
  <div class="top">
    <span class="sub small">Çiz, Ctrl+C ile kopyala, Discord'da Ctrl+V.<Bilgi>Sesle açmak için "çizim tahtası" de. Sesli komutlar Ayarlar → Ses ve mikrofon → Uşak ve komutlar'dan açılır.</Bilgi></span>
    <button class="btn ghost sm" onclick={() => api.notes.openDraw()}><Icon name="expand" size={14} />Ayrı pencerede aç</button>
  </div>
  <div class="area"><DrawBoard embedded /></div>
</section>

<style>
  .draw { display: flex; flex-direction: column; gap: 10px; height: calc(100vh - 150px); min-height: 420px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .area { flex: 1; min-height: 0; }
</style>
