<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Altın Salonu karnesi: oyun oyun galibiyet, altın farkı ve seri; rakiplere karşı skor (düello, tavla, satranç, dama) ve son düellolar.
  // Rakibe tıklayınca onun karnesi açılır. Sayım sunucuda (`istatistik.rs`).
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import type { IconName } from "../../icons";
  import { istek } from "../../social.svelte";
  import Avatar from "../social/Avatar.svelte";

  type Kisi = { id: string; ad: string; avatar: string | null };
  type Oyun = { id: string; ad: string; oynanan: number; kazanan: number; kaybeden: number; net: number; oran: number | null; en_buyuk: number; seri: number; en_seri: number };
  type Rakip = Kisi & { galibiyet: number; maglubiyet: number; net: number };
  type Duello = { zaman: number; rakip: string; rakip_ad: string; kazandi: boolean; bahis: number; zar: string; rakip_zar: string };
  type Veri = { kisi: Kisi; oyunlar: Oyun[]; rakipler: Rakip[]; duellolar: Duello[]; aramizda: [number, number] | null };

  const SIMGE: Record<string, IconName> = { duello: "dice", blackjack: "heart", slot: "sparkle", yazitura: "coin", rulet: "wheel", poker: "users", okey: "grid", okey101: "grid", tavla: "board", satranc: "castle", dama: "board", emlak: "castle", kazik: "users" };
  const fmt = (n: number) => n.toLocaleString("tr-TR");
  const isaretli = (n: number) => (n > 0 ? "+" : "") + fmt(n);

  let kim = $state("ben");
  let v = $state<Veri | null>(null);
  let hata = $state("");

  $effect(() => {
    const k = kim;
    hata = "";
    void istek<Veri>("GET", `/api/salon/istatistik/${k}`)
      .then((x) => k === kim && (v = x))
      .catch((e) => (hata = String((e as Error).message ?? e)));
  });

  const toplam = (f: (o: Oyun) => number) => (v?.oyunlar ?? []).reduce((t, o) => t + f(o), 0);
  const net = $derived(toplam((o) => o.net));
  const kazanan = $derived(toplam((o) => o.kazanan));
  const sonuclu = $derived(kazanan + toplam((o) => o.kaybeden));
  const enCok = $derived((v?.oyunlar ?? []).reduce<Oyun | null>((a, o) => (!a || o.oynanan > a.oynanan ? o : a), null));
  /** Zar noktaları (3×3 ızgarada hangi gözler dolu). */
  const NOKTA: Record<string, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
</script>

{#snippet zarlar(z: string, renk: string)}
  <span class="zarlar" style:--z={renk} aria-label={`Zarlar ${z}`}>
    {#each z.split("-") as n, i (i)}<span class="zar">{#each { length: 9 } as _, k (k)}<i class:dolu={NOKTA[n]?.includes(k)}></i>{/each}</span>{/each}
  </span>
{/snippet}

{#if hata}<p class="err">{hata}</p>{/if}
{#if v}
  {#if kim !== "ben"}
    <section class="panel baskasi">
      <button class="btn sm ghost" onclick={() => (kim = "ben")}><Icon name="back" size={16} />Benim karnem</button>
      <Avatar kisi={v.kisi} boy={34} nokta={false} /><b>{v.kisi.ad}</b>
      {#if v.aramizda && v.aramizda[0] + v.aramizda[1] > 0}<span class="sub ara">Aranızda: sen <b class="tnum">{v.aramizda[0]} – {v.aramizda[1]}</b> {v.kisi.ad}</span>{/if}
    </section>
  {/if}
  {#if v.oyunlar.length === 0}
    <section class="panel bos">
      <span class="buyuk"><Icon name="chart" size={30} /></span>
      <b>Karne henüz boş</b>
      <span class="sub">Bir el blackjack oyna, slotu çevir ya da Discord'da <code>/düello</code> yaz. Sayım bu sürümle başladı; eski oyunlar sayılmıyor.</span>
    </section>
  {:else}
    <section class="kutular">
      <div class="panel"><b class="tnum">{fmt(toplam((o) => o.oynanan))}</b><span>oyun</span></div>
      <div class="panel"><b class="tnum">{sonuclu ? `%${Math.round((kazanan * 100) / sonuclu)}` : "–"}</b><span>kazanma</span></div>
      <div class="panel"><b class="tnum" class:iyi={net > 0} class:kotu={net < 0}>{isaretli(net)}</b><span>altın farkı</span></div>
      <div class="panel"><b class="tnum">{fmt(Math.max(...v.oyunlar.map((o) => o.en_buyuk)))}</b><span>en büyük kazanç</span></div>
      <div class="panel"><b>{enCok?.ad}</b><span>en çok oynanan</span></div>
    </section>

    <section class="panel tablo">
      <div class="bas"><span>Oyun</span><span>Kazandı – kaybetti</span><span class="sag">Şu anki seri</span><span class="sag">En uzun seri</span><span class="sag">Altın</span></div>
      {#each v.oyunlar as o (o.id)}
        {@const n = o.kazanan + o.kaybeden}
        <div class="sat">
          <span class="oy"><span class="sim"><Icon name={SIMGE[o.id] ?? "star"} size={16} /></span><span><b>{o.ad}</b><small class="tnum">{fmt(o.oynanan)} kez</small></span></span>
          <span class="gm">
            <span class="cubuk" class:yok={n === 0} title={o.oran === null ? "" : `%${o.oran} kazanma`}>{#if o.kazanan > 0}<i class="g" style:flex={o.kazanan}></i>{/if}{#if o.kaybeden > 0}<i class="m" style:flex={o.kaybeden}></i>{/if}</span>
            <span class="tnum sayi">{fmt(o.kazanan)} – {fmt(o.kaybeden)}</span>
          </span>
          <span class="sag tnum">{o.seri === 0 ? "–" : `${Math.abs(o.seri)} ${o.seri > 0 ? "galibiyet" : "mağlubiyet"}`}</span>
          <span class="sag tnum">{o.en_seri || "–"}</span>
          <b class="sag tnum" class:iyi={o.net > 0} class:kotu={o.net < 0}>{isaretli(o.net)}</b>
        </div>
      {/each}
    </section>

    {#if v.rakipler.length}
      <div class="iki">
        <section class="panel">
          <h3 class="h2"><Icon name="shield" size={18} />{kim === "ben" ? "Rakiplerin" : "Rakipleri"}<Bilgi>Düellolar ve arkadaşına karşı oynadığın tavla, satranç ve dama sayılır.</Bilgi></h3>
          {#each v.rakipler as r (r.id)}
            <button class="rakip" onclick={() => (kim = r.id)} title={`${r.ad} karnesi`}>
              <Avatar kisi={r} boy={32} nokta={false} /><span class="ad">{r.ad}</span>
              <span class="skor tnum" class:onde={r.galibiyet > r.maglubiyet} class:geride={r.galibiyet < r.maglubiyet}>{r.galibiyet} – {r.maglubiyet}</span>
              <span class="fark tnum" class:iyi={r.net > 0} class:kotu={r.net < 0}>{isaretli(r.net)}</span>
            </button>
          {/each}
        </section>
        {#if v.duellolar.length}
        <section class="panel">
          <h3 class="h2"><Icon name="dice" size={18} />Son düellolar</h3>
          {#each v.duellolar as d, i (i)}
            <div class="duel">
              {@render zarlar(d.zar, "#b3302e")}<span class="vs">vs</span>{@render zarlar(d.rakip_zar, "#2b57a5")}
              <span class="ad">{d.rakip_ad}<small>{new Date(d.zaman).toLocaleDateString("tr-TR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}</small></span>
              <b class="tnum" class:iyi={d.kazandi} class:kotu={!d.kazandi}>{d.kazandi ? "+" : "-"}{fmt(d.bahis)}</b>
            </div>
          {/each}
        </section>
        {/if}
      </div>
    {/if}
  {/if}
{/if}

<style>
  .iyi { color: #7fd6a0; }
  .kotu { color: #f0897f; }
  .sag { text-align: right; }
  .baskasi { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .ara { margin-left: auto; }
  .bos { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 44px 20px; text-align: center; }
  .bos .sub { max-width: 460px; }
  .buyuk { width: 64px; height: 64px; border-radius: 20px; display: grid; place-items: center; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .kutular { text-align: center; display: grid; grid-template-columns: repeat(auto-fit, minmax(104px, 1fr)); gap: 12px; }
  .kutular .panel { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 14px 10px; }
  .kutular b { font-family: var(--f-display); font-size: 20px; white-space: nowrap; }
  .kutular span { font-size: 12.5px; color: var(--muted, #a2978a); }
  .bas, .sat { display: grid; grid-template-columns: 1.1fr 1.7fr 1fr 0.8fr 0.8fr; gap: 14px; align-items: center; padding: 10px 12px; }
  .bas { font-size: 12.5px; color: #a2978a; padding-top: 2px; }
  .sat { border-radius: 12px; font-size: 14px; }
  .sat:nth-child(even) { background: rgba(255, 255, 255, 0.03); }
  .oy { display: flex; align-items: center; gap: 10px; }
  .oy > span:last-child { display: flex; flex-direction: column; line-height: 1.25; }
  .sim { width: 34px; height: 34px; flex: none; border-radius: 10px; display: grid; place-items: center; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  small { display: block; font-size: 12px; font-weight: 400; color: #a2978a; }
  .gm { display: flex; align-items: center; gap: 12px; }
  .sayi { min-width: 72px; white-space: nowrap; }
  .cubuk { display: flex; gap: 2px; flex: 1; min-width: 60px; height: 10px; }
  .cubuk i { display: block; border-radius: 3px; min-width: 4px; }
  .cubuk i:first-child { border-radius: 6px 3px 3px 6px; }
  .cubuk i:last-child { border-radius: 3px 6px 6px 3px; }
  .cubuk i:only-child { border-radius: 6px; }
  .cubuk.yok { background: rgba(255, 255, 255, 0.08); border-radius: 6px; }
  .g { background: #4fae7d; }
  .m { background: #c25a50; }
  .iki { display: grid; grid-template-columns: repeat(auto-fit, minmax(330px, 1fr)); gap: 14px; }
  .rakip, .duel { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px; border-radius: 12px; font-size: 14px; }
  .rakip { background: none; border: 0; color: inherit; text-align: left; cursor: pointer; }
  .rakip:hover { background: rgba(255, 255, 255, 0.05); }
  .ad { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .skor { padding: 4px 12px; border-radius: 999px; font-weight: 700; background: rgba(255, 255, 255, 0.07); }
  .onde { background: rgba(79, 174, 125, 0.2); }
  .geride { background: rgba(194, 90, 80, 0.2); }
  .fark { min-width: 64px; text-align: right; font-weight: 600; }
  .vs { font-size: 12px; color: #a2978a; }
  .zarlar { display: inline-flex; gap: 4px; }
  .zar { width: 26px; height: 26px; padding: 4px; border-radius: 6px; display: grid; grid-template-columns: repeat(3, 1fr); place-items: center; background: var(--z); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.25), 0 2px 4px rgba(0, 0, 0, 0.35); }
  .zar i { width: 4.5px; height: 4.5px; border-radius: 50%; }
  .zar i.dolu { background: #fff; }
  @media (max-width: 720px) {
    .bas { display: none; }
    .sat { grid-template-columns: 1fr auto; }
    .sat .gm { grid-column: 1 / -1; order: 3; }
    .sat > .sag:not(b) { display: none; }
  }
</style>
