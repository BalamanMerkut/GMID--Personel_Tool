<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Poker öğreticisi: hiç bilmeyen biri için adım adım Texas Hold'em.
  import Icon from "../../Icon.svelte";
  import Kart from "./Kart.svelte";

  let { kapat, pratik }: { kapat: () => void; pratik: () => void } = $props();

  // Kart yazımı: "AS" = As ♠, "TH" = 10 ♥ (S ♠, H ♥, D ♦, C ♣).
  const k = (s: string) => "SHDC".indexOf(s[s.length - 1]) * 13 + "A23456789TJQK".indexOf(s.slice(0, -1));
  const el = (s: string) => s.split(" ").map(k);

  const ELLER: { ad: string; aciklama: string; ornek: string }[] = [
    { ad: "Royal flush", aciklama: "Aynı renkte 10-J-Q-K-A. En güçlü el, çok nadir.", ornek: "TS JS QS KS AS" },
    { ad: "Sıralı renk", aciklama: "Aynı renkte art arda 5 kart.", ornek: "5H 6H 7H 8H 9H" },
    { ad: "Kare", aciklama: "Aynı değerde 4 kart.", ornek: "9S 9H 9D 9C KS" },
    { ad: "Full", aciklama: "Bir üçlü + bir çift.", ornek: "QS QH QD 4C 4S" },
    { ad: "Renk (floş)", aciklama: "Aynı renkte (takımda) herhangi 5 kart.", ornek: "2D 7D 9D JD KD" },
    { ad: "Kent (sıralı)", aciklama: "Art arda 5 kart, renk fark etmez. A-2-3-4-5 de olur.", ornek: "4C 5H 6S 7D 8C" },
    { ad: "Üçlü", aciklama: "Aynı değerde 3 kart.", ornek: "7S 7H 7D KC 2S" },
    { ad: "İki çift", aciklama: "İki ayrı çift.", ornek: "JS JH 5D 5C AS" },
    { ad: "Bir çift", aciklama: "Aynı değerde 2 kart.", ornek: "AS AH 9D 6C 3S" },
    { ad: "Yüksek kart", aciklama: "Hiçbiri yoksa en büyük kart sayılır.", ornek: "AS JH 8D 5C 2S" },
  ];

  const ADIMLAR = ["Amaç", "Bir el nasıl geçer?", "Sıra sana gelince", "Hangi el kazanır?", "Ne zaman ne yapmalı?", "Hazırsın"];
  let adim = $state(0);
</script>

<div class="perde" role="presentation" onclick={(e) => e.target === e.currentTarget && kapat()}>
  <div class="kutu panel" role="dialog" aria-label="Poker nasıl oynanır">
    <header>
      <b class="baslik"><Icon name="book" size={18} />Poker nasıl oynanır?</b>
      <button class="x" aria-label="Kapat" onclick={kapat}><Icon name="x" size={16} /></button>
    </header>
    <nav class="noktalar">
      {#each ADIMLAR as a, i (a)}
        <button class:aktif={i === adim} class:gecti={i < adim} onclick={() => (adim = i)} title={a}>{i + 1}</button>
      {/each}
    </nav>
    <h3 class="h2">{ADIMLAR[adim]}</h3>

    <div class="icerik">
      {#if adim === 0}
        <p>Texas Hold'em pokerde herkese <b>2 kapalı kart</b> dağıtılır, ortaya da sırayla <b>5 açık kart</b> gelir. Ortadaki kartlar herkesindir.</p>
        <div class="ornek">
          <div><span class="sub small">Senin kartların</span><div class="kartlar"><Kart kart={k("AH")} /><Kart kart={k("KH")} /></div></div>
          <div><span class="sub small">Ortadaki kartlar</span><div class="kartlar">{#each el("QH JH 2C 7S TH") as c (c)}<Kart kart={c} />{/each}</div></div>
        </div>
        <p>Kendi 2 kartın ve ortadaki 5 kart arasından <b>en iyi 5'li eli</b> kurarsın. Yukarıdaki örnekte A-K-Q-J-10 hepsi kupa: <b>Royal flush</b>, yenilmez!</p>
        <p>Ortadaki fişlerin hepsini (<b>pot</b>) kazanmanın iki yolu var:</p>
        <ul>
          <li>Kartlar açıldığında <b>en iyi el sende</b> olur.</li>
          <li>Ya da öyle bahis yaparsın ki <b>herkes çekilir</b> (elin kötü olsa bile: buna <b>blöf</b> denir).</li>
        </ul>
        <p class="not">Fişler, masaya otururken altınından alınır; kalkınca kalan fişin altınına geri döner. Hepsi oyun parası, gerçek para yok.</p>
      {:else if adim === 1}
        <ol class="akis">
          <li><b>Körler:</b> Dağıtıcının (<span class="d">D</span>) solundaki iki kişi zorunlu küçük bahis koyar: <b>küçük kör</b> ve onun iki katı <b>büyük kör</b>. Böylece her elde ortada kazanılacak bir şey olur. Sıra her el kayar.</li>
          <li><b>Kartlar:</b> Herkese 2 kapalı kart. Sonra ilk bahis turu.</li>
          <li><b>Flop:</b> Ortaya 3 kart açılır. Bahis turu.</li>
          <li><b>Turn:</b> 4. kart açılır. Bahis turu.</li>
          <li><b>River:</b> 5. ve son kart. Son bahis turu.</li>
          <li><b>Hesaplaşma:</b> Kalanlar kartlarını açar, en iyi el potu alır. Eşitse pot bölünür.</li>
        </ol>
        <p class="not">Bir bahis turu, herkes aynı miktarı koyunca (ya da çekilince) biter. Tek kişi kalırsa kart açmadan potu o alır.</p>
      {:else if adim === 2}
        <div class="hamleler">
          <div><b>Kontrol</b><span>Kimse bahis koymadıysa: hiçbir şey koymadan sırayı geçersin.</span></div>
          <div><b>Gör (öde)</b><span>Biri bahis koyduysa aynı miktarı koyup oyunda kalırsın.</span></div>
          <div><b>Bahis / Artır</b><span>Miktarı yükseltirsin; diğerleri ya görmeli, ya artırmalı, ya çekilmeli. Artış en az bir önceki artış kadar olmalı.</span></div>
          <div><b>Çekil</b><span>Kartlarını bırakırsın; o ele koyduğun fişler gider ama daha fazlasını kaybetmezsin. Kötü elle en akıllıca hamle çoğu zaman budur.</span></div>
          <div><b>Hepsi (all-in)</b><span>Bütün fişini koyarsın. Fişin bitse de elde kalırsın; kazanırsan yalnız senin koyabildiğin kadarını herkesten alırsın (fazlası "yan pot" olur).</span></div>
        </div>
        <p class="not">Sıra sana gelince 30 saniyen var. Süre dolarsa ödemen gereken bir şey yoksa "kontrol", varsa "çekil" yapılır.</p>
      {:else if adim === 3}
        <p>En güçlüden en zayıfa. Üstteki el, alttakini her zaman yener:</p>
        <div class="eller">
          {#each ELLER as e, i (e.ad)}
            <div class="el-satir">
              <span class="no">{i + 1}</span>
              <div class="el-tx"><b>{e.ad}</b><span>{e.aciklama}</span></div>
              <div class="kartlar mini">{#each el(e.ornek) as c (c)}<Kart kart={c} boy={30} />{/each}</div>
            </div>
          {/each}
        </div>
        <p class="not">Aynı türde elde büyük kart kazanır: As çifti, Papaz çiftini yener. As en büyük karttır (kentte 1 gibi de kullanılabilir).</p>
      {:else if adim === 4}
        <ul class="ipuclari">
          <li><b>Her eli oynama.</b> İyi başlangıçlar: cep çifti (A-A, K-K, Q-Q…), iki büyük kart (A-K, A-Q, K-Q), aynı renk büyük kartlar. 7-2 gibi kartlarla çekil.</li>
          <li><b>Pot oranı:</b> Ödeyeceğin miktar, pot ile birlikte toplamın %25'i ise en az %25 kazanma şansın olmalı. Masada "İpuçları" açıkken uygulama sana <b>kazanma şansını</b> ve <b>ne yapmanın mantıklı olduğunu</b> söyler.</li>
          <li><b>Konum önemli:</b> Dağıtıcıya yakın olan sona kalır; diğerlerinin ne yaptığını görerek karar verir.</li>
          <li><b>Güçlüysen artır:</b> Potu büyüt, rakipler ödesin. Sadece görmek (pasif oynamak) kazancını küçültür.</li>
          <li><b>Blöf az ve yerinde:</b> Ortaya korkutucu kartlar gelince (ör. 3 aynı renk) büyük bahis, rakibi çekilmeye zorlayabilir. Ama sık blöf yapan yakalanır.</li>
          <li><b>Kaybetmeyi kabul et:</b> Çok fiş koydun diye kötü elle devam etme. Koyduğun fiş artık senin değil.</li>
        </ul>
      {:else}
        <p>Önce <b>pratik masası</b> aç: bilgisayar oyuncularıyla oynarsın, kimse acele ettirmez, ipuçları açık olur.</p>
        <p>Sonra <b>arkadaşlarınla</b>: biri "Masa aç" der, diğerleri listeden masaya oturur. Kişi eksikse masayı açan bilgisayar oyuncusu ekleyebilir.</p>
        <button class="btn" onclick={pratik}><Icon name="play" size={15} />Pratik masası aç</button>
      {/if}
    </div>

    <footer>
      <button class="btn ghost" disabled={adim === 0} onclick={() => adim--}><Icon name="chevl" size={15} />Geri</button>
      {#if adim < ADIMLAR.length - 1}
        <button class="btn" onclick={() => adim++}>İleri<Icon name="chevr" size={15} /></button>
      {:else}
        <button class="btn ghost" onclick={kapat}>Kapat</button>
      {/if}
    </footer>
  </div>
</div>

<style>
  .perde { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.6); display: grid; place-items: center; z-index: 50; padding: 16px; }
  .kutu { width: min(760px, 100%); max-height: calc(100vh - 32px); overflow: auto; display: flex; flex-direction: column; gap: 12px; }
  header, footer { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .baslik { display: flex; align-items: center; gap: 8px; font-size: 17px; color: var(--gold-glow); }
  .x { background: none; border: 0; color: var(--muted); cursor: pointer; padding: 4px; }
  .noktalar { display: flex; gap: 6px; }
  .noktalar button { width: 28px; height: 28px; border-radius: 50%; border: 1px solid var(--line-2); background: transparent; color: var(--muted); cursor: pointer; font-weight: 700; }
  .noktalar button.gecti { border-color: var(--gold-dim); color: var(--gold); }
  .noktalar button.aktif { background: var(--gold); color: #1d1f22; border-color: var(--gold); }
  .icerik { display: flex; flex-direction: column; gap: 10px; line-height: 1.55; }
  .icerik p, .icerik ul, .icerik ol { margin: 0; }
  .not { color: var(--muted); font-size: 13px; padding: 8px 12px; border-left: 3px solid var(--gold-dim); background: rgba(227, 194, 112, 0.05); border-radius: 0 8px 8px 0; }
  .ornek { display: flex; gap: 24px; flex-wrap: wrap; padding: 12px; border-radius: 14px; background: radial-gradient(ellipse at center, rgba(40, 110, 70, 0.35), rgba(20, 50, 35, 0.35)); }
  .ornek > div { display: flex; flex-direction: column; gap: 6px; }
  .kartlar { display: flex; gap: 6px; flex-wrap: wrap; }
  .kartlar.mini { gap: 3px; }
  .small { font-size: 12px; }
  .akis { display: flex; flex-direction: column; gap: 8px; padding-left: 20px; }
  .d { display: inline-grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: #f6f3ea; color: #1d1f22; font-size: 11px; font-weight: 800; }
  .hamleler { display: flex; flex-direction: column; gap: 8px; }
  .hamleler div { display: flex; flex-direction: column; gap: 2px; padding: 8px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); }
  .hamleler b { color: var(--gold-glow); }
  .hamleler span { color: var(--muted); font-size: 13.5px; }
  .eller { display: flex; flex-direction: column; gap: 4px; }
  .el-satir { display: flex; align-items: center; gap: 10px; padding: 6px 0; border-top: 1px solid rgba(68, 74, 81, 0.45); }
  .no { width: 20px; color: var(--dim); font-weight: 700; text-align: right; }
  .el-tx { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .el-tx span { color: var(--muted); font-size: 12.5px; }
  .ipuclari { display: flex; flex-direction: column; gap: 8px; padding-left: 20px; }
  @media (max-width: 600px) {
    .el-satir { flex-wrap: wrap; }
  }
</style>
