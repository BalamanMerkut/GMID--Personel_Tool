<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun Modu → "Ses modelleri": hangisi kullanılıyor, hangisi şu an bellekte, hangisi boşuna yer tutuyor.
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { notify } from "../toast.svelte";
  import type { GameModeStatus, SesModeli } from "../types";
  import Bilgi from "./Bilgi.svelte";

  let { mod }: { mod: GameModeStatus } = $props();
  let l = $state<SesModeli[]>([]);
  let eminMi = $state("");
  let mesgul = $state(false);

  const boy = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toLocaleString("tr", { maximumFractionDigits: 1 })} GB` : `${mb} MB`);
  const SIRA = { secili: 0, yedek: 1, bos: 2 };
  const sirali = $derived([...l].sort((a, b) => SIRA[a.kullanim] - SIRA[b.kullanim]));
  const bellekte = $derived(l.filter((m) => m.bellekte));
  const bosta = $derived(l.filter((m) => m.kullanim === "bos").reduce((t, m) => t + m.boyutMb, 0));

  function ne(m: SesModeli): string {
    if (m.id === "toparla") return m.kullanim === "bos" ? "Yazıyı toparlama ayarı kapalı olduğu için hiç çalışmıyor." : "Söylediklerini yazdıktan sonra düzeltir.";
    if (m.kullanim === "secili") return "Seçtiğin model: konuşmanı yazıya döker.";
    if (m.kullanim === "yedek") return "Seçtiğin model ekran kartına sığmazsa bu çalışır.";
    return "Daha hafifini seçtiğin için hiç çalışmıyor.";
  }

  // Modeller arkada yüklenip çıkar: ekran açıkken ara ara yeniden bakılır.
  $effect(() => {
    void mod.active;
    const bak = () => !document.hidden && !mesgul && void api.gamemode.modeller().then((x) => (l = x)).catch(() => {});
    bak();
    const ilk = setTimeout(bak, 1500);
    const t = setInterval(bak, 5000);
    return () => {
      clearTimeout(ilk);
      clearInterval(t);
    };
  });

  async function sil(m: SesModeli) {
    if (eminMi !== m.id) return void (eminMi = m.id);
    eminMi = "";
    mesgul = true;
    try {
      l = await api.gamemode.modelSil(m.id);
      notify(`${m.ad} silindi, ${boy(m.boyutMb)} yer açıldı`, "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = false;
    }
  }
</script>

{#if l.length}
  <section class="panel">
    <div class="bas">
      <h3 class="h2"><Icon name="mic" />Ses modelleri</h3>
      <span class="ozet" class:dolu={bellekte.length > 0}>
        {bellekte.length ? `Şu an bellekte: ${bellekte.map((m) => m.ad).join(", ")}` : mod.active && mod.modeller ? "Oyun Modu açık: hepsi bellekten çıktı" : "Şu an hiçbiri bellekte değil"}
      </span>
    </div>
    <p class="sub small">
      Sesle yazma bu dosyalarla çalışır; yalnız Oyun Modu'nu açınca bellekten çıkarlar.<Bilgi>Oyun açılınca kendiliğinden kapanmazlar. Oyun
      Modu açıkken sesle yazma tuşuna basarsan model yeniden yüklenir, ilk yazı birkaç saniye bekletir; işi bitince yine çıkar. Oyun Modu
      kapanınca geri gelir. Diskten hiçbiri kendiliğinden silinmez.</Bilgi>
    </p>
    <ul>
      {#each sirali as m (m.id)}
        <li class:bos={m.kullanim === "bos"}>
          <div class="tx">
            <b>{m.ad}</b>
            <span class="sub small">{ne(m)}</span>
          </div>
          <span class="durum {m.kullanim}">{m.bellekte ? "Bellekte" : m.kullanim === "secili" ? "Kullanılıyor" : m.kullanim === "yedek" ? "Yedek" : "Kullanılmıyor"}</span>
          <span class="boy tnum">{boy(m.boyutMb)}</span>
          <span class="is">
            {#if m.silinebilir}
              <button class="btn ghost sm sil" class:emin={eminMi === m.id} disabled={mesgul} onclick={() => sil(m)} onblur={() => (eminMi = "")}>
                <Icon name="trash" size={14} />{eminMi === m.id ? "Emin misin?" : "Sil"}
              </button>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
    {#if bosta}<p class="sub small">Kullanılmayanlar diskte <b>{boy(bosta)}</b> yer tutuyor. Silersen ileride ayarlardan yeniden indirebilirsin.</p>{/if}
  </section>
{/if}

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .bas { display: flex; align-items: center; justify-content: space-between; gap: 6px 16px; flex-wrap: wrap; }
  .h2, p { margin: 0; }
  .ozet { font-size: 13px; color: var(--muted); }
  .ozet.dolu { color: var(--gold); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: grid; grid-template-columns: minmax(0, 1fr) 112px 64px 138px; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--line); }
  .tx { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .durum { justify-self: start; font-size: 12px; font-weight: 700; padding: 3px 9px; border-radius: 999px; background: rgba(255, 255, 255, 0.07); color: var(--muted); }
  .durum.secili { background: rgba(227, 194, 112, 0.16); color: var(--gold-glow); }
  .boy { text-align: right; font-size: 13px; color: var(--muted); }
  .is { display: flex; justify-content: flex-end; }
  .bos b { color: var(--muted); }
  .sil { white-space: nowrap; }
  .sil:hover, .sil.emin { color: var(--bad); border-color: var(--bad); }
</style>
