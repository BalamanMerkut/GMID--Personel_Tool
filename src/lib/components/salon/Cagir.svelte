<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masadayken "Arkadaş çağır": çevrim içi arkadaşların listesi, tek tıkla davet gider (onlarda "Masaya git" düğmeli
  // bildirim çıkar). Masada boş yer yoksa ya da oyun başladıysa düğme hiç görünmez.
  import { fly } from "svelte/transition";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import type { MasaOyunu } from "../../masalar.svelte";
  import { istek, sosyal } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  let { oyun, id, oturan }: { oyun: MasaOyunu; id: number; oturan: (string | null | undefined)[] } = $props();

  let acik = $state(false);
  let kok: HTMLElement | undefined = $state();
  let bekleyen = $state<string | null>(null);
  let cagrilan = $state<string[]>([]);
  /** Masada benden başka insan yoksa düğme altın durur, sonra sakinleşir. */
  const yalniz = $derived(oturan.filter(Boolean).length < 2);
  const kisiler = $derived(
    sosyal.arkadaslar
      .map((k) => sosyal.cevrimici[k.id])
      .filter((k) => !!k)
      .sort((a, b) => Number(oturan.includes(a.id)) - Number(oturan.includes(b.id)) || Number(!!a.oyun) - Number(!!b.oyun) || a.ad.localeCompare(b.ad, "tr")),
  );

  async function cagir(kime: string) {
    bekleyen = kime;
    try {
      await istek("POST", "/api/salon/cagir", { oyun, id, kime });
      cagrilan = [...cagrilan, kime];
      // Bir dakika sonra yeniden çağrılabilir (sunucu da öyle sayar).
      setTimeout(() => (cagrilan = cagrilan.filter((x) => x !== kime)), 61_000);
    } catch (e) {
      notify(String((e as Error).message ?? e), "users");
    } finally {
      bekleyen = null;
    }
  }
  /** Discord'da duyurma: bot ve oyuncu arama kanalı varsa görünür. */
  let discord = $state<{ var: boolean; duyuruldu: boolean } | null>(null);
  let duyuruyor = $state(false);
  $effect(() => {
    if (!acik) return;
    // Eski sunucuda bu yok: düğme görünmez.
    istek<{ var: boolean; duyuruldu: boolean }>("GET", `/api/salon/duyur?oyun=${oyun}&id=${id}`).then((v) => (discord = v), () => (discord = null));
  });
  async function duyur() {
    duyuruyor = true;
    try {
      await istek("POST", "/api/salon/duyur", { oyun, id });
      discord = { var: true, duyuruldu: true };
      notify("Masan Discord'da duyuruldu", "discord");
    } catch (e) {
      notify(String((e as Error).message ?? e), "discord");
    } finally {
      duyuruyor = false;
    }
  }
  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || !acik) return;
    e.preventDefault();
    acik = false;
  }
</script>

<svelte:window onkeydowncapture={tus} onpointerdown={(e) => acik && !kok?.contains(e.target as Node) && (acik = false)} />

<span class="kok" bind:this={kok}>
  <button class="btn sm" class:ghost={!yalniz} aria-expanded={acik} onclick={() => (acik = !acik)}><Icon name="users" size={14} />Arkadaş çağır</button>
  {#if acik}
    <div class="pan" role="dialog" aria-label="Arkadaş çağır" transition:fly={{ y: -6, duration: 140 }}>
      {#if discord?.var}
        <div class="satir dc">
          <span class="dc-s"><Icon name="discord" size={20} /></span>
          <span class="tx"><b>Discord'da duyur</b><small>Kanala kart düşer</small></span>
          {#if discord.duyuruldu}<span class="tamam"><Icon name="check" size={14} />Duyuruldu</span>
          {:else}<button class="btn sm" disabled={duyuruyor} onclick={duyur}>{duyuruyor ? "Yazılıyor…" : "Duyur"}</button>{/if}
        </div>
      {/if}
      {#each kisiler as k (k.id)}
        <div class="satir">
          <Avatar kisi={k} boy={34} />
          <span class="tx"><b>{k.ad}</b><small>{k.oyun ? `${k.oyun} oynuyor` : "Çevrim içi"}</small></span>
          {#if oturan.includes(k.id)}<span class="tamam">Masada</span>
          {:else if cagrilan.includes(k.id)}<span class="tamam"><Icon name="check" size={14} />Çağrıldı</span>
          {:else}<button class="btn sm" disabled={bekleyen !== null} onclick={() => cagir(k.id)}>Çağır</button>{/if}
        </div>
      {:else}
        <p>Şu an çevrim içi arkadaşın yok. Masan açık kalır, gelen arkadaşların oyun menüsünde görür.</p>
      {/each}
    </div>
  {/if}
</span>

<style>
  .kok { position: relative; }
  .pan { position: absolute; top: calc(100% + 8px); right: 0; z-index: 20; width: 300px; max-height: 340px; overflow-y: auto; padding: 8px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.4); background: linear-gradient(180deg, #221e18, #141312); box-shadow: 0 20px 48px rgba(0, 0, 0, 0.6); }
  .satir { display: flex; align-items: center; gap: 10px; padding: 8px; border-radius: 11px; }
  .satir:hover { background: rgba(255, 255, 255, 0.05); }
  .dc { margin-bottom: 4px; border-bottom: 1px solid rgba(255, 255, 255, 0.09); border-radius: 11px 11px 0 0; }
  .dc-s { flex: none; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; color: #fff; background: #5865f2; }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tx b, .tx small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx b { font-size: 14px; color: #f6f1e4; }
  .tx small { font-size: 12px; color: rgba(255, 255, 255, 0.66); }
  .tamam { flex: none; display: inline-flex; align-items: center; gap: 4px; font-size: 12.5px; font-weight: 700; color: var(--gold-glow); }
  p { margin: 0; padding: 10px; font-size: 13px; line-height: 1.5; color: rgba(255, 255, 255, 0.75); }
</style>
