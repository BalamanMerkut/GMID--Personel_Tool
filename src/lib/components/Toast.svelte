<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import Icon from "../Icon.svelte";
  import { toast } from "../toast.svelte";
</script>

<div class="toast" class:show={toast.visible} class:dugmeli={!!toast.dugme} role="status" aria-live="polite">
  <Icon name={toast.icon} />
  <span>{toast.text}</span>
  {#if toast.dugme}{@const g = toast.dugme}<button class="btn sm" tabindex={toast.visible ? 0 : -1} onclick={() => { toast.visible = false; g.yap(); }}>{g.ad}</button>
    <button class="kapat" tabindex={toast.visible ? 0 : -1} aria-label="Kapat" onclick={() => (toast.visible = false)}><Icon name="x" size={14} /></button>{/if}
</div>

<style>
  .toast {
    position: fixed; top: 16px; right: 16px; z-index: 150;
    display: flex; align-items: center; gap: 10px;
    max-width: calc(100% - 32px);
    padding: 10px 14px; border-radius: 12px;
    background: rgba(12, 14, 17, 0.92);
    border: 1px solid rgba(96, 216, 216, 0.45);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5), 0 0 20px rgba(96, 216, 216, 0.12);
    opacity: 0; transform: translateY(-12px);
    transition: opacity 0.2s ease, transform 0.2s ease;
    pointer-events: none;
  }
  .toast.show { opacity: 1; transform: none; }
  /* Düğmelisi uzun kalır: üst çubuktaki zili ve düğmeleri örtmesin. */
  .toast.dugmeli { top: 68px; border-color: rgba(227, 194, 112, 0.6); }
  .toast.dugmeli.show { pointer-events: auto; }
  .kapat { display: grid; place-items: center; width: 26px; height: 26px; padding: 0; border: 0; border-radius: 50%; background: none; color: var(--muted); }
  .kapat:hover { background: rgba(255, 255, 255, 0.1); color: var(--text); }
  .toast > :global(svg) { color: var(--neon); }
</style>
