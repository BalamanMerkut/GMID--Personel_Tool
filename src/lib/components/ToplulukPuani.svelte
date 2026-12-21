<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Arşiv ayrıntısında "Topluluk" kutusu: ortalama, 1-10 dağılımı, kimin kaç verdiği ve tek cümlelik yorumu.
  import Avatar from "./social/Avatar.svelte";
  import { fmtScore, scoreTone } from "../review";
  import { sosyal } from "../social.svelte";
  import { toplulukAyrinti, type ToplulukAyrinti } from "../topluluk-puan.svelte";

  let { anahtar }: { anahtar: string } = $props();
  let veri = $state<ToplulukAyrinti | null>(null);
  let yukleniyor = $state(true);

  $effect(() => {
    const a = anahtar;
    yukleniyor = true;
    veri = null;
    void toplulukAyrinti(a).then((v) => {
      if (a === anahtar) {
        veri = v;
        yukleniyor = false;
      }
    });
  });

  const en = $derived(Math.max(1, ...(veri?.dagilim ?? [0])));
</script>

{#if sosyal.anahtar}
  <section class="tp" aria-label="Topluluk puanı">
    <header>
      <span class="eyebrow">Malikâne'nin görüşü</span>
      {#if veri?.ort != null}<span class="sayi small">{veri.sayi} kişi puanladı</span>{/if}
    </header>
    {#if yukleniyor}
      <div class="bos small sub">Topluluğa soruluyor…</div>
    {:else if !veri || veri.ort == null}
      <div class="bos small sub">Bunu toplulukta henüz kimse puanlamadı. Puanını paylaşan ilk kişi sen ol.</div>
    {:else}
      <div class="ust">
        <div class="buyuk">
          <b class={`tone-${scoreTone(veri.ort)}`}>{fmtScore(veri.ort)}</b><span class="sub">/ 10</span>
        </div>
        <div class="dagilim" aria-label="Puan dağılımı">
          {#each veri.dagilim as n, i (i)}
            <span class="sutun" title={`${i + 1}: ${n} kişi`}>
              <i class:dolu={n > 0} class:en={n === en && n > 0} style:height="{n ? Math.max(14, (n / en) * 100) : 6}%"></i>
              <small>{i + 1}</small>
            </span>
          {/each}
        </div>
      </div>
      <ul class="kisiler">
        {#each veri.kisiler.slice(0, 12) as k (k.kisi.id)}
          <li>
            <Avatar kisi={k.kisi} boy={30} />
            <div class="ky">
              <span class="ad">{k.kisi.ad}{#if k.kisi.id === sosyal.ben?.id}<em> (sen)</em>{/if}</span>
              {#if k.yorum}<span class="yorum">“{k.yorum}”</span>{/if}
            </div>
            {#if k.puan != null}<span class={`p tone-${scoreTone(k.puan)}`}>{fmtScore(k.puan)}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .tp { margin-top: 14px; padding: 14px 16px 12px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.28);
    background: linear-gradient(140deg, rgba(227, 194, 112, 0.09), rgba(30, 28, 26, 0.55) 55%); }
  header { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
  .eyebrow { font-family: var(--f-display); font-weight: 700; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold); }
  .sayi { color: var(--muted); }
  .bos { padding: 6px 0 4px; }
  .ust { display: flex; align-items: flex-end; gap: 18px; }
  .buyuk { display: flex; align-items: baseline; gap: 6px; flex: none; }
  .buyuk b { font-family: var(--f-display); font-weight: 800; font-size: 44px; line-height: 1; }
  .dagilim { flex: 1; display: grid; grid-template-columns: repeat(10, 1fr); gap: 5px; height: 64px; align-items: end; min-width: 0; }
  .sutun { display: flex; flex-direction: column; align-items: center; justify-content: flex-end; height: 100%; gap: 3px; }
  .sutun i { width: 100%; max-width: 22px; border-radius: 4px; background: rgba(227, 194, 112, 0.16); }
  .sutun i.dolu { background: rgba(227, 194, 112, 0.5); }
  .sutun i.en { background: var(--gold); box-shadow: 0 0 12px rgba(227, 194, 112, 0.35); }
  .sutun small { font-size: 10px; color: var(--muted); line-height: 1; }
  .kisiler { list-style: none; margin: 12px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 260px; overflow: auto; }
  li { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); }
  .ky { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .ad { font-weight: 600; font-size: 13.5px; }
  .ad em { font-style: normal; color: var(--muted); font-weight: 500; }
  .yorum { font-size: 12.5px; color: var(--muted); font-style: italic; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .p { font-family: var(--f-display); font-weight: 800; font-size: 16px; flex: none; }
  .tone-gold { color: var(--gold-glow); }
  .tone-good { color: var(--good); }
  .tone-mid { color: #e0a84a; }
  .tone-low { color: var(--bad); }
  .tone-none { color: var(--teal); }
</style>
