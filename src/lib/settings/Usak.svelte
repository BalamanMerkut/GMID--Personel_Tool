<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikânenin uşağı: adıyla seslenince verilen işi yapar ("Edgar, bilgisayarı kapat"). Adı kullanıcı değiştirebilir.
  import { onMount } from "svelte";
  import portre from "../../assets/usak.webp";
  import Bilgi from "../components/Bilgi.svelte";
  import Switch from "../components/Switch.svelte";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import KomutDurumu from "./KomutDurumu.svelte";
  import Ogret from "./Ogret.svelte";
  import SesliKomutlar from "./SesliKomutlar.svelte";
  import { api } from "../api";
  import { nav } from "../player.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";

  const HAZIR_AD = "Edgar";
  /** Sesle yazma tuşuyla "Edgar, …" (hazır açık) ve tuşsuz, sürekli dinleme (hazır kapalı). */
  let tus = $state(getJson("dictation.usakTus", true));
  let acik = $state(getJson("dictation.voiceUsak", false));
  let sesli = $state(getJson("dictation.usakSes", true));
  let ad = $state(getJson<string>("dictation.usakAd", "") || HAZIR_AD);
  let taslak = $state("");
  let duzenle = $state(false);

  /** Tuşsuz dinleme için öğretilen sözler: ad değişince yeniden öğretilir. */
  const ogrendi = () => getJson<{ ad: string } | null>("dictation.iz.ad", null)?.ad === ad;
  let adBiliyor = $state(ogrendi());
  let klipBiliyor = $state(!!getJson("dictation.iz.klip", null));
  let ogret = $state<"" | "ad" | "klip">("");

  function ogretildi() {
    if (ogret === "ad") {
      adBiliyor = true;
      ac(true);
    } else {
      klipBiliyor = true;
      notify("Klip cümlesini öğrendim", "check");
    }
    ogret = "";
  }

  let yazma = $state<boolean | null>(null);
  onMount(() => void api.dictation.status().then((s) => (yazma = s.enabled && s.whisperReady)).catch(() => {}));

  /** Rust'taki `usak::ad` ile aynı kural. */
  const uygun = $derived(/^\p{L}{3,16}$/u.test(taslak.trim()));

  function ac(v: boolean) {
    acik = v;
    void setJson("dictation.voiceUsak", v);
    if (v) notify(`${ad} dinliyor: “${ad}, saat kaç” de`, "mic");
  }

  function kaydet() {
    if (!uygun) return;
    const t = taslak.trim();
    ad = t.charAt(0).toLocaleUpperCase("tr") + t.slice(1);
    duzenle = false;
    void setJson("dictation.usakAd", ad);
    adBiliyor = ogrendi();
  }

  const ISLER: [IconName, string, string[]][] = [
    ["power", "Bilgisayar", ["bilgisayarı kapat", "yarım saat sonra kapat", "bilgisayarı kilitle"]],
    ["speaker", "Ses ve müzik", ["sesi kıs", "sesi yüzde 30 yap", "sonraki şarkı"]],
    ["play", "Aç, kapat", ["Valorant'ı aç", "Discord'u kapat", "çizim tahtası"]],
    ["clip", "Oyunda", ["klip al", "ekran görüntüsü al", "oyun modunu aç"]],
    ["note", "Ajanda", ["not al, yarın süt alınacak", "10 dakika sonra çayı hatırlat"]],
    ["search", "Ara, sor", ["YouTube'da lofi aç", "saat kaç", "hesapla 12 çarpı 4"]],
  ];
</script>

<section class="panel usak" class:acik={tus || (acik && adBiliyor)}>
  <div class="ust">
    <img src={portre} alt="" width="84" height="84" />
    <div class="kim">
      {#if duzenle}
        <form onsubmit={(e) => (e.preventDefault(), kaydet())}>
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:value={taslak} maxlength="16" aria-label="Uşağın adı" autofocus onkeydown={(e) => e.key === "Escape" && (duzenle = false)} />
          <button class="btn sm" disabled={!uygun}><Icon name="check" size={14} />Kaydet</button>
        </form>
        <span class="sub small">Tek sözcük, 3-16 harf; konuşmada sık geçmeyen bir ad seç.</span>
      {:else}
        <h3 class="h2">{ad}<button class="kalem" onclick={() => ((taslak = ad), (duzenle = true))} aria-label="Adını değiştir" title="Adını değiştir"><Icon name="edit" size={15} /></button></h3>
        <span class="sub small">
          Malikânenin uşağı: <b>“{ad}, bilgisayarı kapat”</b> de, yapsın.<Bilgi>Yalnız adını söyleyince iş yapar. Ses
          internete gitmez. Kapatma ve yeniden başlatmadan önce 30 saniyelik geri sayım çıkar: “vazgeç” dersen ya da İptal'e basarsan durur.</Bilgi>
        </span>
      {/if}
    </div>
  </div>

  <div class="yollar">
    <div class="line">
      <div>
        <b><Icon name="keyboard" size={15} />Sesle yazma tuşuyla</b>
        <span class="sub small">
          {#if tus && yazma === false}
            Sesle yazma kapalı: <button class="bag" onclick={() => nav.go("settings/dikte")}>aç</button>, sonra {ad}'a tuşla seslen.
          {:else}
            <b>Ctrl + Alt</b> basılı tut, <b>“{ad}, çizim tahtası”</b> de, bırak.<Bilgi>En kesin yol: gürültüde de çalışır. Söz {ad} ile başlıyorsa yazı yazılmaz, iş
            yapılır. Bilmediği bir şeyse her zamanki gibi yazılır. Tuşa basmadıkça hiçbir şey dinlenmez, bilgisayar yorulmaz.</Bilgi>
          {/if}
        </span>
      </div>
      <Switch label="Sesle yazma tuşuyla {ad}" checked={tus} onchange={(v) => ((tus = v), void setJson("dictation.usakTus", v))} />
    </div>
    <div class="line">
      <div>
        <b><Icon name="mic" size={15} />Tuşsuz</b>
        <span class="sub small">
          {adBiliyor ? (acik ? `Mikrofonu sürekli dinler, “${ad}” duyunca uyanır.` : "Kapalı: tuşa basmadıkça hiçbir şey dinlenmez.") : `Önce ${ad}'a adını öğret: dört kez söylemen yeter.`}<Bilgi>Adını söyleyişin
          bu bilgisayarda saklanır, ses kaydedilmez. {ad} yalnız o adı bekler; duyunca Whisper sözünü yazıya döker. Öteki
          konuşmaların yazıya dökülmez, bilgisayar yorulmaz. Adını sözün başında söyle: “{ad}, sesi kıs”. Gürültülü odada adını
          kaçırabilir; o zaman tuşu kullan. Whisper kurulu değilse bir kez iner (190 MB).</Bilgi>
        </span>
      </div>
      {#if adBiliyor}
        <button class="btn ghost sm" onclick={() => (ogret = "ad")}>Yeniden öğret</button>
        <Switch label="{ad}: tuşsuz dinle" checked={acik} onchange={ac} />
      {:else}
        <button class="btn sm" disabled={ogret !== ""} onclick={() => (ogret = "ad")}><Icon name="mic" size={14} />Adını öğret</button>
      {/if}
    </div>
    {#if ogret === "ad"}<Ogret ne="ad" soz={ad} onbitti={ogretildi} onvazgec={() => (ogret = "")} />{/if}
    <div class="line">
      <div>
        <b><Icon name="speaker" size={15} />Sesli yanıt</b>
        <span class="sub small">{ad} yaptığını sesiyle de söyler.<Bilgi>Sözler uygulamanın içinde hazır durur, internete bir şey gitmez.
          Ses değiştirme, hesap ve saat gibi yanıtlar ekranda yazar. Geri sayım bitince de önce {ad} haber verir.</Bilgi></span>
      </div>
      <button class="btn ghost sm" onclick={() => void api.voiceCommands.dinlet().catch(() => {})}><Icon name="play" size={14} />Dinle</button>
      <Switch label="{ad}: sesli yanıt" checked={sesli} onchange={(v) => ((sesli = v), void setJson("dictation.usakSes", v))} />
    </div>
    <div class="line">
      <div>
        <b><Icon name="clip" size={15} />Klip cümlesi</b>
        <span class="sub small">
          “Bana haset getir, sana kaset getirdim”{klipBiliyor ? ": öğrendi." : ": öğretirsen tuşsuz da klip alır."}<Bilgi>Öğretmezsen dinlenmez;
          tuşla “{ad}, klip al” her zaman çalışır. Cümleyi Klipler'in ayarlarından kapatabilirsin.</Bilgi>
        </span>
      </div>
      <button class="btn ghost sm" disabled={ogret !== ""} onclick={() => (ogret = "klip")}>{klipBiliyor ? "Yeniden öğret" : "Öğret"}</button>
    </div>
    {#if ogret === "klip"}<Ogret ne="klip" soz="Bana haset getir, sana kaset getirdim" onbitti={ogretildi} onvazgec={() => (ogret = "")} />{/if}
  </div>

  {#if acik && adBiliyor}<KomutDurumu />{/if}

  <ul>
    {#each ISLER as [simge, baslik, sozler] (baslik)}
      <li>
        <b><Icon name={simge} size={15} />{baslik}</b>
        {#each sozler as s (s)}<span>“{s}”</span>{/each}
      </li>
    {/each}
  </ul>
</section>

<section class="panel">
  <SesliKomutlar {ad} />
</section>

<style>
  .line { display: flex; justify-content: space-between; align-items: center; gap: 16px; padding: 10px 0; }
  .line > div { display: flex; flex-direction: column; gap: 4px; min-width: 0; flex: 1; }
  .line b { display: inline-flex; align-items: center; gap: 6px; }
  .yollar { display: flex; flex-direction: column; }
  .yollar .line + .line { border-top: 1px solid var(--line); }
  .bag { padding: 0; border: 0; background: none; color: var(--gold); font: inherit; text-decoration: underline; cursor: pointer; }
  .sub b { display: inline; color: var(--text); }
  .usak { display: flex; flex-direction: column; gap: 16px; background: radial-gradient(420px 200px at 60px 40px, rgba(227, 194, 112, 0.13), transparent 70%), var(--card, transparent); }
  .ust { display: flex; align-items: center; gap: 18px; }
  img { flex: none; border-radius: 50%; filter: saturate(0.55) brightness(0.8); transition: filter 0.4s, box-shadow 0.4s; }
  .acik img { filter: none; box-shadow: 0 0 26px rgba(227, 194, 112, 0.32); }
  .kim { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 5px; }
  h3 { margin: 0; display: flex; align-items: center; gap: 6px; font-size: 22px; color: var(--gold-glow); }
  .kalem { width: 28px; height: 28px; padding: 0; display: grid; place-items: center; border: 0; border-radius: 8px; background: none; color: var(--muted); cursor: pointer; }
  .kalem:hover { color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  form { display: flex; gap: 8px; align-items: center; }
  form input { width: 170px; padding: 7px 11px; border-radius: 9px; border: 1px solid var(--line-2); background: rgba(0, 0, 0, 0.25); color: inherit; font: 700 16px var(--f-display); }
  form input:focus-visible { outline: none; border-color: var(--gold); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 10px; }
  li { display: flex; flex-direction: column; gap: 5px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 12px; background: rgba(0, 0, 0, 0.16); font-size: 13px; }
  li b { display: inline-flex; align-items: center; gap: 7px; color: var(--gold); font-family: var(--f-display); }
  li span { color: var(--muted); }
</style>
