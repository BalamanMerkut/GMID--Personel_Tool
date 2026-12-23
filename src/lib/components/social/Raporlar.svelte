<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yönetici: GMID Tool'dan yollanan sorun raporları.
  import Icon from "../../Icon.svelte";
  import { istek, sosyal, type Kisi } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import Avatar from "./Avatar.svelte";
  import { once } from "./metin";

  interface Rapor {
    id: number;
    kisi: Kisi;
    metin: string;
    bilgi: string;
    gunluk: boolean;
    zaman: number;
    cozuldu: boolean;
  }
  let liste = $state<Rapor[] | null>(null);
  let silOnay = $state<number | null>(null);
  let gunluk = $state<{ id: number; metin: string } | null>(null);
  const acik = $derived(liste?.filter((r) => !r.cozuldu).length ?? 0);
  const de = (e: unknown) => notify(String(e instanceof Error ? e.message : e), "info");

  async function oku() {
    try {
      liste = (await istek<{ raporlar: Rapor[] }>("GET", "/api/raporlar")).raporlar;
    } catch {
      /* eski sunucu ya da bağlantı yok: bölüm görünmez */
    }
  }
  // Yeni rapor gelince (bildirim) liste de yenilenir.
  $effect(() => {
    void sosyal.raporSurum;
    void oku();
  });

  async function isaretle(r: Rapor) {
    try {
      await istek("POST", `/api/rapor/${r.id}`, { cozuldu: !r.cozuldu });
      await oku();
    } catch (e) {
      de(e);
    }
  }
  async function sil(r: Rapor) {
    if (silOnay !== r.id) {
      silOnay = r.id;
      return;
    }
    silOnay = null;
    try {
      await istek("DELETE", `/api/rapor/${r.id}`);
      await oku();
    } catch (e) {
      de(e);
    }
  }
  async function gunlukAc(r: Rapor) {
    if (gunluk?.id === r.id) {
      gunluk = null;
      return;
    }
    try {
      gunluk = { id: r.id, metin: (await istek<{ gunluk: string | null }>("GET", `/api/rapor/${r.id}`)).gunluk ?? "" };
    } catch (e) {
      de(e);
    }
  }
  async function kopyala(r: Rapor) {
    try {
      const g = r.gunluk ? (await istek<{ gunluk: string | null }>("GET", `/api/rapor/${r.id}`)).gunluk : null;
      await navigator.clipboard.writeText(`${r.metin}\n\n${r.bilgi}${g ? `\n\n${g}` : ""}`);
      notify("Rapor kopyalandı", "check");
    } catch (e) {
      de(e);
    }
  }
</script>

{#if liste}
  <section class="panel">
    <h3 class="h2"><Icon name="flag" />Gelen sorun raporları{#if acik}<span class="sayi tnum">{acik}</span>{/if}</h3>
    {#if !liste.length}
      <p class="sub small">Henüz rapor yok. Arkadaşların Ayarlar → Bilgisayar ve yedek → Sorun bildir'den yollayınca burada görünür ve sana bildirim gelir.</p>
    {:else}
      <ul>
        {#each liste as r (r.id)}
          <li class:cozuldu={r.cozuldu}>
            <Avatar kisi={r.kisi} boy={36} />
            <div class="ic">
              <span class="ust"><b>{r.kisi.ad}</b><span class="sub small">{once(r.zaman)}</span>{#if r.cozuldu}<span class="tamam"><Icon name="check" size={13} />Çözüldü</span>{/if}</span>
              <p>{r.metin}</p>
              {#if r.bilgi}<span class="sub small">{r.bilgi}</span>{/if}
              {#if gunluk?.id === r.id}<pre>{gunluk.metin}</pre>{/if}
              <span class="is">
                <button class="btn ghost sm" onclick={() => isaretle(r)}>{r.cozuldu ? "Yeniden aç" : "Çözüldü"}</button>
                {#if r.gunluk}<button class="btn ghost sm" aria-expanded={gunluk?.id === r.id} onclick={() => gunlukAc(r)}>{gunluk?.id === r.id ? "Günlüğü gizle" : "Günlük"}</button>{/if}
                <button class="btn ghost sm" onclick={() => kopyala(r)}><Icon name="copy" size={13} />Kopyala</button>
                <button class="btn ghost sm" class:onay={silOnay === r.id} onclick={() => sil(r)} onblur={() => (silOnay = null)}>{silOnay === r.id ? "Emin misin?" : "Sil"}</button>
              </span>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; }
  h3 { margin: 0; }
  p { margin: 0; line-height: 1.5; }
  .sayi { margin-left: 4px; padding: 1px 8px; border-radius: 999px; background: #e5484d; color: #fff; font-size: 12px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; max-height: 560px; overflow-y: auto; }
  li { display: flex; gap: 12px; padding: 14px 4px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; padding-top: 2px; }
  li.cozuldu p, li.cozuldu b { opacity: 0.6; }
  .ic { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px; }
  .ic p { white-space: pre-wrap; overflow-wrap: anywhere; }
  .ust, .is { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .tamam { display: inline-flex; align-items: center; gap: 4px; color: var(--good); font-size: 12.5px; font-weight: 600; }
  .sm { padding: 5px 10px; font-size: 12.5px; }
  .onay { border-color: #e5484d; color: #ff9a8c; }
  pre { margin: 0; max-height: 280px; overflow: auto; padding: 10px 12px; border-radius: 10px; border: 1px solid var(--line); background: var(--coal-2); font-size: 12px; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
