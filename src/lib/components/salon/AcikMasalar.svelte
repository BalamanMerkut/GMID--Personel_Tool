<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun menüsünün başı: şu an açık bütün masalar. Kendi masan ve arkadaşlarınınki önde. Açık masa yoksa hiç görünmez.
  import Avatar from "../social/Avatar.svelte";
  import { MASA_ADI, masaAcik, masaBos, masadaMi, masalar, masalariYukle, type AcikMasa } from "../../masalar.svelte";
  import { masayaGit, sosyal } from "../../social.svelte";
  import OyunSimge from "./OyunSimge.svelte";

  /** Oyun tam ekran açıkken menü arkada durur: liste o sırada yenilenmez. */
  let { acik }: { acik: boolean } = $props();

  const RENK: Record<AcikMasa["oyun"], string> = { poker: "yesil", okey: "kahve", okey101: "yesil", bjmasa: "yesil", tavla: "bordo", rulet: "bordo", emlak: "lacivert", kazik: "bordo", satranc: "lacivert", dama: "kahve" };
  const benim = (m: AcikMasa) => masadaMi(m, sosyal.ben?.id);
  const arkadasli = (m: AcikMasa) => sosyal.arkadaslar.some((a) => masadaMi(m, a.id));
  const puan = (m: AcikMasa) => (benim(m) ? 4 : 0) + (masaAcik(m) ? 2 : 0) + (arkadasli(m) ? 1 : 0);
  const liste = $derived([...masalar.liste].sort((a, b) => puan(b) - puan(a) || b.id - a.id).slice(0, 6));

  $effect(() => {
    if (!acik) return;
    void masalariYukle();
    const t = setInterval(() => !document.hidden && void masalariYukle(), 5000);
    return () => clearInterval(t);
  });
</script>

{#if liste.length}
  <section>
    <h3 class="baslik">Açık masalar</h3>
    <div class="sira">
      {#each liste as m (`${m.oyun}${m.id}`)}
        <button class="masa" class:benim={benim(m)} onclick={() => masayaGit(m.oyun, m.id)}>
          <span class="kece {RENK[m.oyun]}"><OyunSimge ad={m.oyun} boy={26} /></span>
          <span class="tx">
            <b>{benim(m) ? `${MASA_ADI[m.oyun]} masan` : `${m.sahip} · ${MASA_ADI[m.oyun]}`}</b>
            <small>{masaBos(m) ? `${masaBos(m)} boş yer` : "Dolu"} · {m.oynaniyor ? m.durum : "Başlamadı"}</small>
            <span class="yuzler">
              {#each m.koltuklar as k, i (i)}
                {#if k?.bot}<span class="yuz" title={k.ad}>🤖</span>
                {:else if k}<span title={k.ad}><Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={22} nokta={false} /></span>
                {:else}<span class="yuz bos"></span>{/if}
              {/each}
            </span>
          </span>
          <span class="git" class:soluk={!benim(m) && !masaAcik(m)}>{benim(m) ? "Masana dön" : masaAcik(m) ? "Katıl" : "İzle"}</span>
        </button>
      {/each}
    </div>
  </section>
{/if}

<style>
  section { margin-bottom: 4px; }
  .baslik { margin: 4px 2px 10px; font-family: var(--f-display); font-size: 13px; font-weight: 700; letter-spacing: 0.06em; color: var(--muted); }
  .sira { display: grid; grid-template-columns: repeat(auto-fill, minmax(310px, 1fr)); gap: 12px; }
  .masa { display: flex; align-items: center; gap: 13px; padding: 11px 13px 11px 11px; border-radius: 18px; text-align: left; border: 1px solid var(--line-2); background: linear-gradient(120deg, rgba(227, 194, 112, 0.09), rgba(20, 19, 18, 0.85) 70%); transition: border-color 0.15s, transform 0.15s; }
  .masa:hover, .masa:focus-visible { border-color: var(--gold); transform: translateY(-2px); }
  .masa.benim { border-color: var(--gold-dim); }
  .kece { flex: none; display: grid; place-items: center; width: 58px; height: 58px; border-radius: 50%; border: 4px solid #5a3b1e; box-shadow: inset 0 0 12px rgba(0, 0, 0, 0.5), 0 4px 10px rgba(0, 0, 0, 0.45); }
  .yesil { background: radial-gradient(circle at 50% 35%, #2f8a5d, #17492f); }
  .kahve { background: radial-gradient(circle at 50% 35%, #a06c35, #462a11); }
  .bordo { background: radial-gradient(circle at 50% 35%, #93303f, #4a131c); }
  .lacivert { background: radial-gradient(circle at 50% 35%, #34599b, #142a50); }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .tx b, .tx small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx b { font-size: 15px; color: #fbf3de; }
  .tx small { font-size: 12.5px; color: rgba(255, 255, 255, 0.7); }
  .yuzler { display: flex; gap: 3px; margin-top: 4px; }
  .yuz { flex: none; width: 22px; height: 22px; display: grid; place-items: center; border-radius: 50%; font-size: 14px; background: #22252a; }
  .yuz.bos { background: none; border: 1.5px dashed rgba(255, 255, 255, 0.28); }
  .git { flex: none; padding: 7px 14px; border-radius: 999px; font-size: 13px; font-weight: 800; color: #1b1608; background: var(--gold); }
  .git.soluk { color: rgba(255, 255, 255, 0.75); background: rgba(255, 255, 255, 0.09); }
</style>
