<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "Nasıl oynanır?": oyunu dört resimli kartta anlatır, adım adım gezdirmez (hepsi tek bakışta). Düğmesi masanın üst
  // satırında durur, kendiliğinden açılmaz. Pokerinki ayrı (`PokerOgretici`): o oyun daha uzun anlatım istiyor.
  import { fade, scale } from "svelte/transition";
  import Icon from "../../Icon.svelte";
  import EmlakResim from "./EmlakResim.svelte";
  import Kart from "./Kart.svelte";
  import OkeyTas from "./OkeyTas.svelte";
  import TahtaBoya from "./TahtaBoya.svelte";
  import TahtaTas from "./TahtaTas.svelte";
  import TavlaZar from "./TavlaZar.svelte";

  type Oyun = "okey" | "okey101" | "tavla" | "rulet" | "emlak" | "blackjack" | "kazik" | "satranc" | "dama";
  let { oyun }: { oyun: Oyun } = $props();
  let acik = $state(false);

  const ANLATIM: Record<Oyun, { ad: string; kartlar: [string, string][] }> = {
    okey: {
      ad: "Okey",
      kartlar: [
        ["Taşlarını perlere ayır", "Aynı renkten sıralı ya da aynı sayının farklı renkleri: en az 3 taş bir per eder."],
        ["Bir taş çek, bir taş at", "Sıran gelince ortadan ya da solundakinin attığından çek, işine yaramayanı at."],
        ["Okey her taşın yerine geçer", "Göstergenin bir üstü okeydir, köşesinde ★ durur. ♣ ise okeyin kendi sayısıdır."],
        ["14 taşı tamamla, bitir", "Hepsi per ya da 7 çift olunca son taşını atıp bitirirsin. Çiftten ya da okey atarak bitirmek iki kat öder."],
      ],
    },
    okey101: {
      ad: "101 Okey",
      kartlar: [
        ["Perlerini topla, 101'i geç", "Elin kendiliğinden dizilir, toplamı yazar. Perlerin 101 sayıyı ya da 5 çifti bulunca elini açarsın."],
        ["Açınca taşlarını işle", "Yeni per indir ya da taşlarını herkesin perine sürükle. Perdeki okeyi, yerine geçtiği taşı koyup alabilirsin."],
        ["Son taşını atan bitirir", "Bitiren −101 alır. Açanlara elinde kalan taşlar, açamayana 202 yazılır; okey atarak, çiftten ya da elden bitmek iki kattır."],
        ["Cezaya dikkat", "Masaya işlenen (＋ işaretli) taşı ya da okeyi atarsan 101 ceza yazılır. Eller bitince puanı en az olan kazanır."],
      ],
    },
    tavla: {
      ad: "Tavla",
      kartlar: [
        ["Pullarını evine getir", "Pulların okun yönünde dolaşır. Evin sağ alttaki altı yerdir."],
        ["Zar kadar ilerle", "Her zar bir pulu o kadar götürür. Çift atarsan dört kez oynarsın."],
        ["Tek pul kırılır, iki pul kapıdır", "Kapıya rakip gelemez. Kırılan pul önce tahtaya geri girmek zorundadır."],
        ["Hepsi evdeyse topla", "15 pulunu ilk toplayan eli alır. Rakip hiç toplayamadıysa mars olur: iki sayı."],
      ],
    },
    rulet: {
      ad: "Rulet",
      kartlar: [
        ["Fişini tabloya koy", "Alttan fişin değerini seç, bir yere bırak. İlk fişten 20 saniye sonra çark döner."],
        ["Az sayı, çok kazanç", "Tek sayı 36 kat öder. Fişi iki sayının arasına koyarsan 18, dördünün köşesine koyarsan 9 kat."],
        ["Kolay bahisler", "Kırmızı-siyah, tek-çift ve yarılar 2 kat; düzine ve sütunlar 3 kat öder."],
        ["Çark herkes için döner", "Masadaki herkes aynı sayıyı bekler. Yeşil 0 gelirse kolay bahislerin hepsi kaybeder."],
      ],
    },
    emlak: {
      ad: "Malikâne Emlak",
      kartlar: [
        ["Zar at, mülk al", "Boş bir semte gelince satın alabilirsin. Başkasının semtine gelince kira ödersin."],
        ["Aynı rengin ikisini topla", "Grup tamamlanınca kira iki katına çıkar ve köşk dikebilirsin; üç köşkten sonrası konak."],
        ["Eksik semti takasla iste", "Sıran gelince mülk ve para karşılığında takas teklif edebilirsin."],
        ["En zengin kazanır", "Turlar bitince parası ve mülkü en değerli olan kazanır. Kapıdan her geçiş 200 kazandırır."],
      ],
    },
    kazik: {
      ad: "Dost Kazığı",
      kartlar: [
        ["Aynısını bul, topla", "Elindeki kartın aynı sayısı ortada ya da birinin önünde en üstteyse kartın parlar. Oynayınca hepsini toplarsın."],
        ["Kazığı rakibine at", "Topladıklarını kartınla birlikte seçtiğin rakibin önüne koyarsın. Aynısı yoksa bir kartını ortaya bırakırsın."],
        ["Önündekini başkasına geçir", "Önünde en üstte duran kazığın aynısı elindeyse, üstüne ekleyip başkasına atarsın."],
        ["En az puan kazanır", "Önünde kalan kartlar puan yazar: 3'lü 30, vale 20, as, kız ve papaz 10, ötekiler sayısı kadar."],
        ["Iskartalı masa", "Ortada 4 açık kart durur, eşi olmayan kart yandaki ıskartaya atılır. Kazığı tek yerden alırsın. Hiç kazık yemeyen −100 alır."],
        ["Eşli masa", "Karşında oturan eşindir. Kazık yalnız rakiplere atılır, ikinizin puanı toplanır, az olan takım kazanır."],
      ],
    },
    satranc: {
      ad: "Satranç",
      kartlar: [
        ["Rakibin şahını sıkıştır", "Şaha saldırmaya şah çekmek denir. Kaçacak yeri kalmazsa mattır, oyunu kazanırsın."],
        ["Her taş kendi yolunda gider", "Kale düz, fil (mum alevi) çapraz, vezir iki türlü, at L biçiminde gider. Taşa basınca gidebileceği kareler parlar."],
        ["Rok ve terfi", "Şahı kaleye doğru iki kare götürürsen kale yanına geçer. Son sıraya varan piyon vezire dönüşür."],
        ["Saatine dikkat", "Saatin yalnız sıra sendeyken işler, süresi biten kaybeder. Hamlesiz kalma ve üç kez aynı konum beraberliktir."],
      ],
    },
    dama: {
      ad: "Dama",
      kartlar: [
        ["Bir kare ileri ya da yana", "Taşlar çapraz ve geri gitmez. Fildişi başlar."],
        ["Alabiliyorsan almak zorundasın", "Yanındaki rakip taşın arkası boşsa üstünden atlarsın. Birkaç yol varsa en çok taş alan oynanır."],
        ["Son sıraya varan dama olur", "Dama düz çizgide istediği kadar gider, uzaktaki taşı da alır. İki atlayış arasında geri dönemez."],
        ["Rakibi taşsız bırak", "Taşı ya da oynayacak yeri kalmayan kaybeder. İki tarafta da tek taş kalırsa berabere biter."],
      ],
    },
    blackjack: {
      ad: "Blackjack",
      kartlar: [
        ["21'e yaklaş, geçme", "Vale, kız ve papaz 10 sayılır. As 1 ya da 11 olur, hangisi işine yararsa."],
        ["Kart çek ya da dur", "21'i geçen hemen kaybeder. İlk iki kartta bahsini ikiye katlayıp tek kart da alabilirsin."],
        ["Krupiye 17'de durur", "Sen durunca krupiye 17 olana kadar çeker. 21'e daha yakın olan kazanır, eşitse bahsin geri gelir."],
        ["As + 10'luk: blackjack", "İlk iki kartta gelirse bahsin bir buçuk katını kazanırsın."],
      ],
    },
  };
  const a = $derived(ANLATIM[oyun]);

  /** Taş: renk (0 kırmızı, 1 sarı, 2 mavi, 3 siyah) ve sayı. */
  const tas = (r: number, n: number) => (r * 13 + n - 1) * 2;
  /** Kart: "AS" = maça as, "TH" = kupa 10. */
  const kart = (s: string) => "SHDC".indexOf(s[1]) * 13 + "A23456789TJQK".indexOf(s[0]);

  /** Sahnenin en üstüne taşınır; masanın altında kalmasın. */
  function uste(node: HTMLElement) {
    (node.closest(".sahne-tam") ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }
  function tus(e: KeyboardEvent) {
    if (!acik || e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    acik = false;
  }
</script>

<svelte:window onkeydowncapture={tus} />

<button class="nasil" title="Nasıl oynanır?" aria-label="Nasıl oynanır?" onclick={() => (acik = true)}><Icon name="book" size={14} /><span>Nasıl oynanır?</span></button>

{#snippet pul(x: number, y: number, koyu: boolean)}
  <circle cx={x} cy={y + 2} r="13" fill="#000" opacity="0.4" /><circle cx={x} cy={y} r="13" fill={koyu ? "#24201d" : "#f1e4c3"} stroke={koyu ? "#d9b65e" : "#a07a3a"} stroke-width="1.4" /><circle cx={x} cy={y} r="8.5" fill="none" stroke={koyu ? "#d9b65e" : "#a07a3a"} opacity="0.7" />
{/snippet}
{#snippet ucgenler(n: number)}
  {#each Array(n) as _, i (i)}<path d="M{12 + i * 36} 100h32L{28 + i * 36} 24Z" fill={i % 2 ? "#8c2f36" : "#e3c78f"} />{/each}
{/snippet}

<!-- Tahtadan bir parça: 6 × 2 kare; taşlar [harf, sütun, satır], oklar kare ortasından kare ortasına. -->
{#snippet parca(taslar: [string, number, number][], oklar: [number, number, number, number][], parlak: [number, number][] = [])}
  <svg viewBox="-3 -3 486 166"><TahtaBoya />
    {#each Array(12) as _, i (i)}<rect x={(i % 6) * 80} y={Math.floor(i / 6) * 80} width="80" height="80" fill={oyun === "dama" ? "#a87742" : (i + Math.floor(i / 6)) % 2 ? "#7a4a29" : "#e8d3a4"} stroke={oyun === "dama" ? "#5a3517" : "none"} stroke-width="2" />{/each}
    <rect x="-1" y="-1" width="482" height="162" fill="none" stroke="#e3c270" stroke-width="3" />
    {#each parlak as [x, y] (`${x}.${y}`)}<circle cx={x * 80 + 40} cy={y * 80 + 40} r="13" fill="#6fdca0" stroke="#0f3a22" stroke-width="2" />{/each}
    {#each taslar as [h, x, y] (`${x}.${y}`)}<g transform="translate({x * 80 + 40} {y * 80 + 40}) scale(0.94)"><TahtaTas harf={h} /></g>{/each}
    {#each oklar as [a, b, c, d], j (j)}<path d="M{a * 80 + 40} {b * 80 + 40}L{c * 80 + 40} {d * 80 + 40}" stroke="#ff9a3c" stroke-width="7" stroke-linecap="round" stroke-dasharray="2 14" /><circle cx={c * 80 + 40} cy={d * 80 + 40} r="10" fill="#ff9a3c" stroke="#5a2a08" stroke-width="2" />{/each}
  </svg>
{/snippet}

{#snippet resim(i: number)}
  {#if oyun === "okey"}
    {#if i === 0}
      <span class="tas-dizi">{#each [3, 4, 5] as n (n)}<OkeyTas tas={tas(0, n)} boy={54} />{/each}</span><span class="tas-dizi">{#each [2, 3, 1] as r (r)}<OkeyTas tas={tas(r, 7)} boy={54} />{/each}</span>
    {:else if i === 1}
      <OkeyTas tas={null} boy={54} /><b class="ok">→</b><span class="istaka"><OkeyTas tas={tas(2, 9)} boy={46} /><OkeyTas tas={tas(2, 10)} boy={46} /><OkeyTas tas={tas(2, 11)} boy={46} /></span><b class="ok">→</b><OkeyTas tas={tas(3, 2)} boy={54} />
    {:else if i === 2}
      <span class="etk"><OkeyTas tas={tas(0, 4)} boy={54} /><small>Gösterge</small></span><b class="ok">→</b><span class="etk"><OkeyTas tas={tas(0, 5)} okey={4} boy={54} /><small>Okey</small></span><span class="etk"><OkeyTas tas={104} boy={54} /><small>Sahte okey</small></span>
    {:else}
      <span class="istaka cok">{#each [[tas(1, 5), tas(1, 6), tas(1, 7)], [tas(0, 9), tas(2, 9), tas(3, 9), tas(1, 9)], [tas(3, 11), tas(3, 12), tas(3, 13), tas(3, 1)], [tas(2, 2), tas(2, 3), tas(2, 4)]] as per, j (j)}<span class="tas-dizi">{#each per as t (t)}<OkeyTas tas={t} boy={40} />{/each}</span>{/each}</span>
    {/if}
  {:else if oyun === "okey101"}
    {#if i === 0}
      <span class="etk"><span class="tas-dizi">{#each [10, 11, 12, 13] as n (n)}<OkeyTas tas={tas(0, n)} boy={42} />{/each}</span><small>46</small></span><span class="etk"><span class="tas-dizi">{#each [0, 1, 2, 3] as r (r)}<OkeyTas tas={tas(r, 8)} boy={42} />{/each}</span><small>32</small></span><b class="ok iyi">…101</b>
    {:else if i === 1}
      <OkeyTas tas={tas(2, 7)} boy={50} /><b class="ok">→</b><span class="istaka yere"><OkeyTas tas={tas(2, 4)} boy={46} /><OkeyTas tas={tas(2, 5)} boy={46} /><OkeyTas tas={tas(2, 6)} boy={46} /></span>
    {:else if i === 2}
      <span class="puanlar"><u class="iyi">−101</u><u>37</u><u>12</u><u class="kotu">202</u></span>
    {:else}
      <span class="etk"><OkeyTas tas={tas(1, 9)} okey={48} boy={54} /><small>İşlek taş</small></span><span class="etk"><OkeyTas tas={tas(3, 5)} okey={43} boy={54} /><small>Okey</small></span><b class="ok">atarsan +101</b>
    {/if}
  {:else if oyun === "tavla"}
    <svg viewBox="0 0 228 104">
      {#if i === 0}
        <rect x="24" y="4" width="180" height="96" rx="8" fill="#2e1b0e" stroke="#8a5a30" stroke-width="5" /><rect x="118" y="54" width="82" height="42" rx="4" fill="rgba(227,194,112,.28)" stroke="#e3c270" stroke-dasharray="4 4" />
        <path d="M188 28H52Q38 28 38 52T52 76H150" fill="none" stroke="#ffe08a" stroke-width="5" stroke-linecap="round" /><path d="M146 64l18 12-18 12Z" fill="#ffe08a" />{@render pul(186, 28, false)}<text x="180" y="81" text-anchor="middle" class="yz">EV</text>
      {:else if i === 1}
        {@render ucgenler(6)}{@render pul(28, 86, false)}<path d="M28 62Q82 4 136 60" fill="none" stroke="#ffe08a" stroke-width="3.5" stroke-dasharray="2 8" stroke-linecap="round" />{@render pul(136, 86, false)}<g transform="translate(190 34) scale(.72)"><TavlaZar x={0} y={0} n={3} /></g>
      {:else if i === 2}
        {@render ucgenler(6)}{@render pul(28, 86, true)}<g stroke="#ff8d7d" stroke-width="5" stroke-linecap="round"><path d="M14 50l28 -22M42 50l-28 -22" /></g>{@render pul(136, 86, true)}{@render pul(136, 60, true)}<path d="M136 8l15 6v11q0 11-15 17q-15-6-15-17V14Z" fill="#7fe0a8" stroke="#0f3a22" stroke-width="2" />
      {:else}
        <rect x="150" y="6" width="56" height="92" rx="7" fill="#1f1108" stroke="#8a5a30" stroke-width="4" />{#each [84, 73, 62, 51, 40] as y (y)}<rect x="156" y={y} width="44" height="8" rx="4" fill="#f1e4c3" stroke="#a07a3a" />{/each}
        {@render ucgenler(3)}{@render pul(28, 86, false)}{@render pul(100, 86, false)}<path d="M100 62Q124 24 146 32" fill="none" stroke="#ffe08a" stroke-width="3.5" stroke-dasharray="2 8" stroke-linecap="round" />
      {/if}
    </svg>
  {:else if oyun === "satranc"}
    {#if i === 0}{@render parca([["k", 5, 0], ["R", 0, 0], ["Q", 1, 1]], [[0, 0, 4, 0]])}
    {:else if i === 1}{@render parca([["N", 0, 1], ["R", 3, 0]], [], [[2, 0], [4, 0], [5, 0], [3, 1]])}
    {:else if i === 2}{@render parca([["K", 2, 0], ["R", 1, 0], ["P", 4, 1], ["Q", 5, 0]], [[4, 1, 4, 0]])}
    {:else}<span class="saatler"><u class="akan">4:32</u><u>6:10</u></span>{/if}
  {:else if oyun === "dama"}
    {#if i === 0}{@render parca([["M", 1, 1], ["M", 4, 1]], [], [[0, 1], [2, 1], [1, 0], [3, 1], [5, 1], [4, 0]])}
    {:else if i === 1}{@render parca([["M", 0, 1], ["m", 1, 1], ["m", 3, 1]], [[0, 1, 2, 1], [2, 1, 4, 1]])}
    {:else if i === 2}{@render parca([["D", 0, 1], ["m", 3, 1]], [], [[4, 1], [5, 1]])}
    {:else}{@render parca([["M", 1, 1], ["M", 2, 0], ["D", 4, 0]], [])}{/if}
  {:else if oyun === "rulet"}
    {#if i === 0}
      <span class="fisler">{#each [["10", "#4f7fc4"], ["50", "#b8322f"], ["100", "#2f8a57"]] as [n, r] (n)}<i class="fis" style:--r={r}>{n}</i>{/each}</span><b class="ok">→</b><span class="sayilar"><u class="k">7</u><u class="s">8<i class="fis kucuk" style:--r="#b8322f">50</i></u><u class="k">9</u></span>
    {:else if i === 1}
      <span class="sayilar dort"><u class="s">2</u><u class="k">5</u><u class="s">8</u><u class="k">1</u><u class="s">4</u><u class="k">7</u><i class="fis kucuk" style:left="16.6%" style:top="25%" style:--r="#c9962e">36</i><i class="fis kucuk" style:left="66.6%" style:top="25%" style:--r="#4f7fc4">18</i><i class="fis kucuk" style:left="33.3%" style:top="50%" style:--r="#2f8a57">9</i></span>
    {:else if i === 2}
      <span class="kolay"><u class="k">Kırmızı</u><u class="s">Siyah</u><u>Tek</u><u>Çift</u><u class="gen">1. düzine</u></span>
    {:else}
      <svg viewBox="0 0 104 104" class="cark"><circle cx="52" cy="52" r="49" fill="#5c381a" stroke="#e3c270" stroke-width="3" />{#each Array(12) as _, j (j)}<path d="M52 52L{52 + 42 * Math.cos((j * Math.PI) / 6)} {52 + 42 * Math.sin((j * Math.PI) / 6)}A42 42 0 0 1 {52 + 42 * Math.cos(((j + 1) * Math.PI) / 6)} {52 + 42 * Math.sin(((j + 1) * Math.PI) / 6)}Z" fill={j === 9 ? "#2f8a57" : j % 2 ? "#a92d2b" : "#17181b"} />{/each}<circle cx="52" cy="52" r="21" fill="#7a4c23" stroke="#e3c270" stroke-width="2" /><circle cx="62" cy="17" r="5" fill="#fff" /></svg>
    {/if}
  {:else if oyun === "emlak"}
    {#if i === 0}
      <span class="tapu" style:--g="#7d8b3a"><EmlakResim tur="mulk" grup={3} /><b>Moda</b><small>140</small></span><b class="ok">→</b><span class="tapu benim" style:--g="#7d8b3a"><EmlakResim tur="mulk" grup={3} /><b>Moda</b><small>Senin</small></span>
    {:else if i === 1}
      <span class="tapu benim" style:--g="#b8673a"><EmlakResim tur="mulk" grup={4} /><b>Cihangir</b><small>Senin</small></span><span class="tapu benim" style:--g="#b8673a"><EmlakResim tur="mulk" grup={4} aksam /><b>Galata</b><small>Senin</small></span><b class="ok">kira ×2</b>
    {:else if i === 2}
      <span class="tapu benim" style:--g="#2a9d8f"><EmlakResim tur="mulk" grup={5} /><b>Alaçatı</b><small>Senin</small></span><b class="ok">⇄</b><span class="tapu" style:--g="#34508f"><EmlakResim tur="mulk" grup={7} aksam /><b>Bebek</b><small>Onun</small></span>
    {:else}
      <span class="kupa">👑</span><span class="birik"><i>💰 Para</i><i>📜 Mülkler</i><i>🏠 Köşkler</i></span>
    {/if}
  {:else if oyun === "kazik"}
    {#if i === 0}
      <Kart kart={kart("9S")} boy={46} /><span class="isikli"><Kart kart={kart("7D")} boy={46} /></span><Kart kart={kart("QC")} boy={46} /><b class="ok">←</b><span class="isikli"><Kart kart={kart("7S")} boy={54} /></span>
    {:else if i === 1}
      <Kart kart={kart("7D")} boy={50} /><Kart kart={kart("7S")} boy={50} /><b class="ok">→</b><span class="rakip">🙂<small>+14</small></span>
    {:else if i === 2}
      <span class="rakip">😅<small>−60</small></span><b class="ok">→</b><Kart kart={kart("3S")} boy={42} /><Kart kart={kart("3D")} boy={42} /><Kart kart={kart("3H")} boy={42} /><b class="ok">→</b><span class="rakip">😱<small>+90</small></span>
    {:else if i === 4}
      <span class="ust-uste"><Kart kart={null} boy={50} /><Kart kart={null} boy={50} /><Kart kart={kart("9S")} boy={50} /></span><b class="ok">←</b><span class="isikli"><Kart kart={kart("9H")} boy={54} /></span>
    {:else if i === 5}
      <span class="rakip">😎🤝😄<small>45</small></span><b class="ok">⚔</b><span class="rakip">😬🤝😰<small>+120</small></span>
    {:else}
      {#each [["3H", "30"], ["JS", "20"], ["KD", "10"], ["6C", "6"]] as [k, p] (k)}<span class="etk"><Kart kart={kart(k)} boy={44} /><small>{p}</small></span>{/each}
    {/if}
  {:else if i === 0}
    <Kart kart={kart("KS")} boy={54} /><Kart kart={kart("8H")} boy={54} /><b class="ok">= 18</b>
  {:else if i === 1}
    <Kart kart={kart("9D")} boy={54} /><Kart kart={kart("5C")} boy={54} /><b class="ok">+</b><Kart kart={kart("7H")} boy={54} /><b class="ok iyi">= 21</b>
  {:else if i === 2}
    <Kart kart={kart("TC")} boy={54} /><Kart kart={kart("7D")} boy={54} /><b class="ok">17: durur</b>
  {:else}
    <Kart kart={kart("AS")} boy={54} /><Kart kart={kart("QH")} boy={54} /><b class="ok iyi">3'e 2</b>
  {/if}
{/snippet}

{#if acik}
  <div class="perde" role="presentation" use:uste transition:fade={{ duration: 130 }} onpointerdown={(e) => e.target === e.currentTarget && (acik = false)}>
    <div class="kutu" role="dialog" aria-modal="true" aria-label="{a.ad} nasıl oynanır" transition:scale={{ start: 0.96, duration: 160 }}>
      <header><h3>{a.ad} nasıl oynanır?</h3><button class="x" aria-label="Kapat" onclick={() => (acik = false)}><Icon name="x" size={18} /></button></header>
      <ol>
        {#each a.kartlar as [baslik, yazi], i (baslik)}
          <li><div class="resim r-{oyun}" aria-hidden="true">{@render resim(i)}</div><h4><i>{i + 1}</i>{baslik}</h4><p>{yazi}</p></li>
        {/each}
      </ol>
      <button class="btn" onclick={() => (acik = false)}>Anladım</button>
    </div>
  </div>
{/if}

<style>
  .nasil { display: inline-flex; align-items: center; gap: 6px; padding: 5px 11px; border-radius: 999px; font-size: 13px; font-weight: 600; white-space: nowrap; color: var(--gold-glow); border: 1px solid rgba(227, 194, 112, 0.32); background: rgba(10, 11, 13, 0.35); transition: background 0.15s; }
  /* Masanın üst satırında: soldaki yazının hemen yanında durur, ortada boşta kalmaz. */
  :global(.ust) > .nasil { margin-right: auto; }
  /* Dar pencerede masadakinin düğmeleri ikinci satıra düşmesin: yalnız simge. */
  @media (max-width: 1240px) { :global(.ust:has(.acts)) > .nasil span { display: none; } :global(.ust:has(.acts)) > .nasil { padding: 8px; } }
  .nasil:hover { background: rgba(227, 194, 112, 0.16); }
  .perde { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; padding: 18px; background: rgba(0, 0, 0, 0.66); }
  .kutu { width: min(860px, 100%); max-height: 100%; overflow-y: auto; display: flex; flex-direction: column; align-items: center; gap: 14px; padding: 18px 22px 20px; border-radius: 22px; color: #f3ecda; border: 1px solid rgba(227, 194, 112, 0.45); background: linear-gradient(180deg, #221c16, #131210); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.7); }
  header { width: 100%; display: flex; align-items: center; justify-content: space-between; }
  h3 { margin: 0; font: 800 21px var(--f-display); color: var(--gold-glow); }
  .x { padding: 6px; border: 0; border-radius: 9px; color: rgba(255, 255, 255, 0.7); background: none; }
  .x:hover { background: rgba(255, 255, 255, 0.08); }
  ol { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; flex-direction: column; gap: 6px; padding: 10px 10px 13px; border-radius: 16px; background: rgba(255, 255, 255, 0.045); }
  h4 { display: flex; align-items: center; gap: 9px; margin: 5px 4px 0; font: 700 16px var(--f-display); }
  h4 i { flex: none; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; font-style: normal; font-size: 13px; color: #1b1608; background: var(--gold); }
  p { margin: 0 4px; font-size: 14px; line-height: 1.45; color: rgba(255, 255, 255, 0.76); }
  .btn { padding: 11px 38px; }

  .resim { height: 124px; display: flex; align-items: center; justify-content: center; gap: 12px; border-radius: 12px; overflow: hidden; box-shadow: inset 0 0 40px rgba(0, 0, 0, 0.4); }
  .r-okey, .r-okey101, .r-blackjack, .r-rulet { background: radial-gradient(ellipse at 50% 30%, #2f7d54, #14402a); }
  .r-kazik { background: radial-gradient(ellipse at 50% 30%, #94354a, #41131f); }
  .isikli { display: inline-flex; border-radius: 8px; box-shadow: 0 0 0 3px var(--gold-glow), 0 0 16px rgba(240, 216, 120, 0.7); }
  .rakip { display: flex; flex-direction: column; align-items: center; font-size: 36px; line-height: 1.15; }
  .rakip small { font: 800 15px var(--f-display); color: #ffe9a8; }
  .ust-uste { display: grid; }
  .ust-uste > :global(*) { grid-area: 1 / 1; }
  .ust-uste > :global(:nth-child(3)) { position: relative; z-index: 1; }
  .ust-uste > :global(:nth-child(1)) { transform: translate(-9px, 5px) rotate(-10deg); }
  .ust-uste > :global(:nth-child(2)) { transform: translate(-4px, 3px) rotate(-5deg); }
  .r-tavla { background: radial-gradient(ellipse at 50% 30%, #6b3c22, #2c160b); }
  .r-satranc { background: radial-gradient(ellipse at 50% 30%, #44516b, #1a1f2c); }
  .r-dama { background: radial-gradient(ellipse at 50% 30%, #7d6a35, #2f240f); }
  .saatler { display: flex; gap: 14px; }
  .saatler u { padding: 8px 18px; border-radius: 12px; text-decoration: none; font: 800 26px var(--f-display); color: rgba(255, 255, 255, 0.7); background: rgba(0, 0, 0, 0.35); }
  .saatler .akan { color: #1b1608; background: linear-gradient(180deg, #f3dc9a, var(--gold)); }
  .r-emlak { background: radial-gradient(ellipse at 50% 30%, #36568c, #15233f); }
  .resim > svg { height: 104px; }
  .yz { font: 800 15px var(--f-display); fill: #ffe08a; }
  .ok { font: 800 18px var(--f-display); color: #ffe9a8; white-space: nowrap; }
  .ok.iyi { color: #a4f2c3; }
  .tas-dizi, .istaka, .fisler { display: flex; gap: 4px; }
  .istaka { padding: 7px 9px 9px; border-radius: 9px; background: linear-gradient(180deg, #9a6535, #5e3a1b); box-shadow: 0 4px 10px rgba(0, 0, 0, 0.45); }
  .istaka.yere { background: rgba(0, 0, 0, 0.28); box-shadow: 0 0 0 2px var(--gold-glow); }
  .puanlar { display: flex; gap: 8px; }
  .puanlar u { width: 72px; height: 62px; border-radius: 12px; border: 0; font-size: 22px; background: rgba(0, 0, 0, 0.35); }
  .puanlar .iyi { color: #a4f2c3; outline: 2px solid var(--gold-glow); }
  .puanlar .kotu { color: #ffb0a6; }
  .istaka.cok { display: grid; grid-template-columns: auto auto; justify-content: space-between; gap: 9px 14px; padding: 9px 12px 11px; }
  .istaka.cok .tas-dizi { gap: 2px; }
  .r-okey > .tas-dizi + .tas-dizi { margin-left: 14px; }
  .etk { display: flex; flex-direction: column; align-items: center; gap: 9px; }
  .etk small { font-size: 12px; color: rgba(255, 255, 255, 0.85); }
  .fis { display: grid; place-items: center; width: 42px; height: 42px; border-radius: 50%; font: 800 12.5px var(--f-display); color: #fff; border: 4px dashed rgba(255, 255, 255, 0.85); background: var(--r); box-shadow: 0 4px 9px rgba(0, 0, 0, 0.5); }
  .fis.kucuk { position: absolute; left: 50%; top: 50%; width: 34px; height: 34px; translate: -50% -50%; font-size: 12px; border-width: 3px; }
  .sayilar { position: relative; display: grid; grid-template-columns: repeat(3, 50px); }
  .sayilar.dort { grid-template-columns: repeat(3, 62px); }
  u { position: relative; display: grid; place-items: center; height: 52px; text-decoration: none; font: 800 17px var(--f-display); color: #fff; border: 1px solid rgba(255, 255, 255, 0.55); }
  u.k { background: #a92d2b; }
  u.s { background: #17181b; }
  .kolay { display: grid; grid-template-columns: repeat(4, 66px); }
  .kolay u { height: 44px; font-size: 13.5px; }
  .kolay .gen { grid-column: 1 / -1; }
  .tapu { width: 92px; display: flex; flex-direction: column; align-items: center; padding-bottom: 5px; border-radius: 9px; overflow: hidden; color: #2a2118; border-top: 8px solid var(--g); background: #f6eeda; box-shadow: 0 5px 12px rgba(0, 0, 0, 0.45); }
  .tapu :global(svg) { display: block; width: 100%; height: 48px; }
  .tapu b { margin-top: 3px; font-size: 13px; }
  .tapu small { font-size: 12px; }
  .tapu.benim { outline: 2.5px solid var(--gold-glow); outline-offset: 1px; }
  .kupa { font-size: 58px; }
  .birik { display: flex; flex-direction: column; gap: 6px; }
  .birik i { padding: 4px 13px; border-radius: 999px; font: 700 13px var(--f-body); color: #fff; background: rgba(0, 0, 0, 0.35); }
  @media (max-width: 720px) { ol { grid-template-columns: 1fr; } }
</style>
