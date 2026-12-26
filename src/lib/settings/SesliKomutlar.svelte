<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kendi sesli komutların: bir cümle ve duyunca açılacak bağlantı ya da program. Whisper (tamamen bu
  // bilgisayarda) cümleyi duyunca hedefi açar. Hangi cümle, neyi açacağı tamamen kullanıcının seçimi.
  import Bilgi from "../components/Bilgi.svelte";
  import { api } from "../api";
  import Switch from "../components/Switch.svelte";
  import Icon from "../Icon.svelte";
  import KomutDurumu from "./KomutDurumu.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";

  /** `baska`: tuşsuz hesap makinesi ya da çizim tahtası da açık, dinleyicinin durumu burada gösterilir. `tus`: sesle
      yazma tuşuyla seslenilen uşağın adı (kapalıysa boş): cümleler tuşsuz dinleme kapalıyken de çalışır. */
  let { baska = false, usak = false, tus = "", acik = $bindable(false) }: { baska?: boolean; usak?: boolean; tus?: string; acik?: boolean } = $props();

  type Komut = { phrase: string; kind: "url" | "app"; target: string; on: boolean };

  const AYRILMIS = ["hesapla", "çizim tahtası", "özür dilerim", "bana haset getir sana kaset getirdim"];
  const EN_COK = 30;

  let komutlar = $state<Komut[]>(getJson<Komut[]>("dictation.voiceCommands", []));
  let cumle = $state("");
  let tur = $state<"url" | "app">("url");
  let hedef = $state("");

  /** Tek tıkla eklenen komutlar (aynı adrese komut varsa gösterilmez). */
  const HAZIR: [string, string, string][] = [
    ["YouTube", "YouTube'u aç", "https://www.youtube.com"],
    ["Spotify", "Spotify'ı aç", "https://open.spotify.com"],
    ["Discord", "Discord'u aç", "https://discord.com/app"],
    ["Twitch", "Twitch'i aç", "https://www.twitch.tv"],
    ["Netflix", "Netflix'i aç", "https://www.netflix.com"],
    ["WhatsApp", "WhatsApp'ı aç", "https://web.whatsapp.com"],
  ];

  const normal = (s: string) =>
    s
      .toLocaleLowerCase("tr")
      .replace(/[^\p{L}\p{N}]+/gu, " ")
      .trim();
  const adi = (k: Komut) => (k.kind === "app" ? (k.target.split(/[\\/]/).pop() ?? k.target) : k.target.replace(/^https?:\/\//i, ""));

  function kaydet() {
    void setJson("dictation.voiceCommands", komutlar);
  }

  function ac(v: boolean) {
    acik = v;
    void setJson("dictation.voiceCustom", v);
    if (v) notify("Kendi sesli komutların açık: mikrofon bu bilgisayarda dinleniyor", "mic");
  }

  /** Eklenecek komutta sorun varsa açıklaması. */
  const sorun = $derived.by(() => {
    const c = normal(cumle);
    if (!c) return "";
    if (c.split(" ").length < 2) return "En az iki kelime olsun (sohbette yanlışlıkla açılmasın)";
    if (c.split(" ")[0] === normal(getJson<string>("dictation.usakAd", "") || "Edgar")) return "Uşağın adını yazma; adıyla da adsız da çalışır";
    if (AYRILMIS.some((a) => c === a || c.startsWith("hesapla "))) return "Bu cümle GMID'in kendi komutu";
    if (komutlar.some((k) => normal(k.phrase) === c)) return "Bu cümle zaten var";
    if (komutlar.length >= EN_COK) return `En çok ${EN_COK} komut`;
    return "";
  });

  async function sec() {
    const p = await api.voiceCommands.pick().catch(() => null);
    if (p) hedef = p;
  }

  function hedefi() {
    let t = hedef.trim();
    if (tur === "url" && t && !/^https?:\/\//i.test(t)) t = "https://" + t;
    return t;
  }

  function ekle() {
    const t = hedefi();
    if (!normal(cumle) || sorun || !t) return;
    komutlar = [...komutlar, { phrase: cumle.trim(), kind: tur, target: t, on: true }];
    kaydet();
    notify(`Eklendi: “${cumle.trim()}” deyince ${tur === "url" ? "bağlantı" : "program"} açılacak`, "check");
    cumle = hedef = "";
  }

  const hazirlar = $derived(HAZIR.filter(([, c, t]) => !komutlar.some((k) => k.target === t || normal(k.phrase) === normal(c))));

  function hazirEkle(phrase: string, target: string) {
    if (komutlar.length >= EN_COK) return notify(`En çok ${EN_COK} komut`, "info");
    komutlar = [...komutlar, { phrase, kind: "url", target, on: true }];
    kaydet();
    notify(`Eklendi: “${phrase}” de, açılsın`, "check");
  }

  function sil(i: number) {
    komutlar = komutlar.filter((_, j) => j !== i);
    kaydet();
  }

  function degistir(i: number, on: boolean) {
    komutlar[i].on = on;
    kaydet();
  }

  async function dene(k: { kind: "url" | "app"; target: string }) {
    try {
      await api.voiceCommands.run(k.kind, k.target);
    } catch (e) {
      notify(String(e), "info");
    }
  }
</script>

<div class="komutlar">
  <div class="ust">
    <div>
      <b><Icon name="mic" size={15} /> Kendi sesli komutların</b>
      <span class="sub small">
        Bir cümle yaz; duyunca seçtiğin site ya da program açılsın.<Bilgi>{#if tus}Ctrl + Alt basılı tutup adıyla söylersen (“{tus},
        müzik aç”) düğme kapalıyken de çalışır. {/if}Düğme açıkken mikrofon sürekli bu bilgisayarda dinlenir, ses hiçbir yere gitmez. Cümleyi kelimesi kelimesine
        söylemen gerekmez: “müzik aç” için “müziği açar mısın” da olur. Cümleyi söylemeden önce ve sonra kısacık sus.</Bilgi></span>
    </div>
    <Switch label="Kendi sesli komutların" checked={acik} onchange={ac} />
  </div>

  <!-- Uşak açıkken durum onun kartında görünür. -->
  {#if (acik || baska) && !usak}<KomutDurumu />{/if}

  {#if acik || tus}
    {#if komutlar.length}
      <ul>
        {#each komutlar as k, i (k.phrase)}
          <li class:kapali={!k.on}>
            <input type="checkbox" checked={k.on} onchange={(e) => degistir(i, e.currentTarget.checked)} title="Açık / kapalı" />
            <span class="cumle">“{k.phrase}”</span>
            <Icon name="arrow" size={13} />
            <span class="hedef" title={k.target}><Icon name={k.kind === "app" ? "monitor" : "link"} size={13} />{adi(k)}</span>
            <button class="btn ghost sm" onclick={() => dene(k)}>Dene</button>
            <button class="btn ghost sm" onclick={() => sil(i)} aria-label="Sil" title="Sil"><Icon name="trash" size={14} /></button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="sub small">Henüz komut yok. Birine dokun ya da aşağıdan kendin yaz.</p>
    {/if}

    {#if hazirlar.length}
      <div class="hazir" role="group" aria-label="Hazır komutlar">
        {#each hazirlar as [ad, c, t] (t)}
          <button class="chip" onclick={() => hazirEkle(c, t)} title={`“${c}” deyince açılır`}><Icon name="plus" size={13} />{ad}</button>
        {/each}
      </div>
    {/if}

    <div class="ekle">
      <label>
        <span class="sub small">Söyleyeceğin cümle</span>
        <input bind:value={cumle} maxlength="60" placeholder="ör. YouTube'u aç" onkeydown={(e) => e.key === "Enter" && ekle()} />
      </label>
      <div class="seg" role="group" aria-label="Ne açılsın">
        <button aria-pressed={tur === "url"} onclick={() => ((tur = "url"), (hedef = ""))}><Icon name="link" size={13} />Bağlantı</button>
        <button aria-pressed={tur === "app"} onclick={() => ((tur = "app"), (hedef = ""))}><Icon name="monitor" size={13} />Program</button>
      </div>
      {#if tur === "url"}
        <label>
          <span class="sub small">Açılacak bağlantı</span>
          <input bind:value={hedef} placeholder="ör. youtube.com" onkeydown={(e) => e.key === "Enter" && ekle()} />
        </label>
      {:else}
        <div class="sec">
          <button class="btn ghost sm" onclick={sec}><Icon name="folder" size={14} />Program seç…</button>
          <span class="sub small yol" title={hedef}>{hedef || "Bir .exe, kısayol ya da dosya"}</span>
        </div>
      {/if}
      <div class="alt">
        {#if sorun}<span class="sub small uyari">{sorun}</span>{:else}<span class="sub small">İki üç kelimelik, günlük konuşmada geçmeyen bir cümle seç.</span>{/if}
        <button class="btn ghost sm" disabled={!hedefi()} onclick={() => dene({ kind: tur, target: hedefi() })}>Dene</button>
        <button class="btn sm" disabled={!normal(cumle) || !!sorun || !hedefi()} onclick={ekle}><Icon name="plus" size={14} />Ekle</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .komutlar { display: flex; flex-direction: column; gap: 12px; }
  .ust { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .ust > div { display: flex; flex-direction: column; gap: 4px; min-width: 0; flex: 1 1 260px; }
  .ust b { display: inline-flex; align-items: center; gap: 6px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 10px;
    border: 1px solid var(--line);
    border-radius: 10px;
    min-width: 0;
  }
  li.kapali { opacity: 0.55; }
  li input { accent-color: var(--gold); width: 16px; height: 16px; flex: none; }
  .cumle { font-weight: 600; color: var(--gold); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 40%; }
  .hedef { display: inline-flex; align-items: center; gap: 5px; flex: 1; min-width: 0; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hazir { display: flex; flex-wrap: wrap; gap: 6px; }
  .hazir .chip { display: inline-flex; align-items: center; gap: 5px; cursor: pointer; }
  .ekle { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-radius: 12px; background: rgba(0, 0, 0, 0.18); }
  .ekle label { display: flex; flex-direction: column; gap: 4px; }
  .ekle input {
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.25);
    color: inherit;
    font: inherit;
  }
  .ekle input:focus-visible { outline: none; border-color: var(--gold); }
  .seg { align-self: flex-start; }
  .seg button { display: inline-flex; align-items: center; gap: 5px; }
  .sec { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .yol { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .alt { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .alt > span { flex: 1 1 200px; }
  .uyari { color: var(--bad); }
</style>
