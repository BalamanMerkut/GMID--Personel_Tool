<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Uşağa adını (ya da klip cümlesini) öğretme: söz birkaç kez söylenir, ses izi bu bilgisayarda saklanır. Sonra
  // Whisper yalnız bu söz duyulunca çalışır (bkz. src-tauri/src/replay/tani.rs).
  import { onDestroy } from "svelte";
  import Icon from "../Icon.svelte";
  import { api } from "../api";
  import { loadSettings } from "../settings.svelte";

  let { ne, soz, onbitti, onvazgec }: { ne: "ad" | "klip"; soz: string; onbitti: () => void; onvazgec: () => void } = $props();

  const KAC = 4;
  let izler = $state<number[][]>([]);
  let hata = $state("");
  let dinliyor = $state(false);
  let kapandi = false;
  onDestroy(() => (kapandi = true));

  async function basla() {
    if (dinliyor) return;
    dinliyor = true;
    hata = "";
    let ust_uste = 0;
    try {
      while (izler.length < KAC && !kapandi) {
        try {
          const iz = await api.voiceCommands.ornek(ne);
          if (kapandi) return;
          izler = [...izler, iz];
          hata = "";
          ust_uste = 0;
        } catch (e) {
          hata = String(e);
          // Kimse söylemiyorsa mikrofon açık kalmasın.
          if (++ust_uste >= 3) return;
        }
      }
      if (kapandi) return;
      await api.voiceCommands.ogret(ne, $state.snapshot(izler));
      await loadSettings();
      onbitti();
    } catch (e) {
      hata = String(e);
      izler = [];
    } finally {
      dinliyor = false;
    }
  }
  void basla();
</script>

<div class="ogret" aria-live="polite">
  <div class="mik" class:dinliyor><Icon name="mic" size={22} /></div>
  <div class="yazi">
    <b>{dinliyor ? `“${soz}” de` : "Durdum"}</b>
    <span class="sub small" class:hata>{hata || (izler.length ? "Güzel, bir daha" : "Her zamanki sesinle söyle, sonra kısacık sus")}</span>
  </div>
  <div class="noktalar" role="img" aria-label="{izler.length} / {KAC}">
    {#each { length: KAC }, i}<i class:dolu={i < izler.length}></i>{/each}
  </div>
  {#if !dinliyor}<button class="btn sm" onclick={basla}>Devam et</button>{/if}
  <button class="btn ghost sm" onclick={onvazgec}>Vazgeç</button>
</div>

<style>
  .ogret { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; padding: 14px 16px; border: 1px solid rgba(227, 194, 112, 0.4); border-radius: 14px; background: rgba(227, 194, 112, 0.08); }
  .mik { position: relative; flex: none; width: 46px; height: 46px; display: grid; place-items: center; border-radius: 50%; color: var(--muted); background: rgba(0, 0, 0, 0.25); }
  .mik.dinliyor { color: #1b1508; background: var(--gold); }
  .mik.dinliyor::after { content: ""; position: absolute; inset: 0; border-radius: 50%; border: 2px solid var(--gold); animation: halka 1.5s ease-out infinite; }
  @keyframes halka { to { transform: scale(1.7); opacity: 0; } }
  .yazi { flex: 1 1 190px; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .yazi b { font-family: var(--f-display); font-size: 17px; color: var(--gold-glow); }
  .hata { color: var(--text); }
  .noktalar { display: flex; gap: 7px; }
  .noktalar i { width: 11px; height: 11px; border-radius: 50%; border: 1.5px solid var(--gold); transition: background 0.25s, transform 0.25s; }
  .noktalar i.dolu { background: var(--gold); transform: scale(1.15); }
</style>
