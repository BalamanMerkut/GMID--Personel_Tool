<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "En son ne eklendi?" sorusunun cevabı: sürüm sürüm, sade cümlelerle; "Göster" doğrudan oraya götürür.
  import Sekmeler from "../components/Sekmeler.svelte";
  import Icon from "../Icon.svelte";
  import { findScreen } from "../nav";
  import { YENILIKLER, type Nerede } from "../yenilikler";

  let { onnavigate }: { onnavigate: (id: string) => void } = $props();
  let yer = $state<"hepsi" | Nerede>("hepsi");
  const liste = $derived(YENILIKLER.filter((s) => yer === "hepsi" || s.nerede === yer));
  const gun = (t: string) => new Date(`${t}T12:00:00`).toLocaleDateString("tr-TR", { day: "numeric", month: "long" });
  const simge = (git: string) => findScreen(git.split(/[/:]/)[0])?.icon ?? ("search" as const);
</script>

<div class="yen">
  <div class="ust">
    <p class="sub">En son ne eklendi, en yenisi üstte. <b>Göster</b> seni oraya götürür.</p>
    <Sekmeler sekmeler={[{ id: "hepsi" as const, ad: "Hepsi" }, { id: "uygulama" as const, ad: "Uygulama" }, { id: "discord" as const, ad: "Discord" }]} secili={yer} sec={(x) => (yer = x)} boy="kucuk" etiket="Nerede" />
  </div>
  {#each liste as s, i (s.v)}
    <article class="panel" class:son={i === 0 && yer !== "discord"}>
      <header>
        <h2>{s.baslik}</h2>
        {#if s === YENILIKLER[0]}<span class="et">En yeni</span>{/if}
        {#if s.nerede === "discord"}<span class="et dc"><Icon name="discord" size={13} />Discord</span>{/if}
        <span class="t tnum">{gun(s.tarih)} · v0.{s.v}</span>
      </header>
      <ul>
        {#each s.maddeler as m (m.yazi)}
          <li>
            <span class="ic"><Icon name={m.git ? simge(m.git) : s.nerede === "discord" ? "discord" : "check"} size={17} /></span>
            <span class="yz">{m.yazi}</span>
            {#if m.git}<button class="btn ghost sm" onclick={() => onnavigate(m.git!)}>Göster</button>{/if}
          </li>
        {/each}
      </ul>
    </article>
  {/each}
  <p class="sub small bitis">Daha eskileri burada yazmıyor; bütün özellikler menüde ve aramada (Ctrl+K).</p>
</div>

<style>
  .yen { max-width: 860px; margin: 0 auto; display: flex; flex-direction: column; gap: 14px; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .ust p { margin: 0; }
  article { display: flex; flex-direction: column; gap: 8px; }
  .son { border-color: var(--gold-dim); background: linear-gradient(180deg, rgba(227, 194, 112, 0.09), rgba(23, 26, 30, 0.86) 60%); }
  header { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  h2 { margin: 0; font: 700 17px var(--f-display); }
  .et { font-size: 12px; font-weight: 700; padding: 2px 9px; border-radius: 999px; background: var(--gold); color: #1a1408; display: inline-flex; align-items: center; gap: 5px; }
  .dc { background: rgba(88, 101, 242, 0.25); color: #c9cfff; }
  .t { margin-left: auto; font-size: 13px; color: var(--dim); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px 0; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  .ic { color: var(--gold); display: grid; flex: none; }
  .yz { flex: 1; min-width: 0; line-height: 1.45; }
  .bitis { text-align: center; }
</style>
