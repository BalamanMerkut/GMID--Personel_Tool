<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kendi sesli komutların: bir cümle ve uşağa söylenince açılacak bağlantı ya da program. Hangi cümle, neyi açacağı tamamen kullanıcının seçimi.
  import Bilgi from "../components/Bilgi.svelte";
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";

  let { ad }: { ad: string } = $props();

  type Komut = { phrase: string; kind: "url" | "app"; target: string; on: boolean };

  const AYRILMIS = ["hesapla", "çizim tahtası", "özür dilerim", "bana haset getir sana kaset getirdim", "vazgeç", "iptal", "boşver"];
  const EN_COK = 30;

  let komutlar = $state<Komut[]>(getJson<Komut[]>("dictation.voiceCommands", []));
  /** Doldurulan komut; bağlantı ve program ayrı tutulur ki tür değişince yazılan kaybolmasın. */
  type Taslak = { phrase: string; kind: "url" | "app"; url: string; app: string };
  const bos = (): Taslak => ({ phrase: "", kind: "url", url: "", app: "" });
  let yeni = $state<Taslak>(bos());
  /** Düzenlenen komutun sırası ve yeni hâli. */
  let sira = $state(-1);
  let duzen = $state<Taslak>(bos());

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

  /** Komutta sorun varsa açıklaması. `i`: düzenlenen komut (yeni eklenende -1). */
  function sorun(f: Taslak, i: number): string {
    const c = normal(f.phrase);
    if (!f.phrase.trim()) return "";
    if (!c.split(" ").some((w) => w.length > 1)) return "En az iki harfli bir kelime yaz";
    if (c.split(" ")[0] === normal(ad)) return `${ad} yazma, yalnız işi yaz`;
    if (AYRILMIS.includes(c) || c.startsWith("hesapla ")) return "Bu cümle GMID'in kendi komutu";
    if (komutlar.some((k, j) => j !== i && normal(k.phrase) === c)) return "Bu cümle zaten var";
    if (i < 0 && komutlar.length >= EN_COK) return `En çok ${EN_COK} komut`;
    return "";
  }

  async function sec(f: Taslak) {
    const p = await api.voiceCommands.pick().catch(() => null);
    if (p) f.app = p;
  }

  function hedefi(f: Taslak) {
    const t = (f.kind === "url" ? f.url : f.app).trim();
    return f.kind === "url" && t && !/^https?:\/\//i.test(t) ? "https://" + t : t;
  }

  const olur = (f: Taslak, i: number) => !!normal(f.phrase) && !sorun(f, i) && !!hedefi(f);

  function ekle() {
    if (!olur(yeni, -1)) return;
    const phrase = yeni.phrase.trim();
    komutlar = [...komutlar, { phrase, kind: yeni.kind, target: hedefi(yeni), on: true }];
    kaydet();
    notify(`Eklendi: “${ad}, ${phrase}” deyince ${yeni.kind === "url" ? "bağlantı" : "program"} açılacak`, "check");
    yeni = bos();
  }

  function duzenle(i: number) {
    const k = komutlar[i];
    duzen = { phrase: k.phrase, kind: k.kind, url: k.kind === "url" ? k.target : "", app: k.kind === "app" ? k.target : "" };
    sira = i;
  }

  function degistirildi() {
    if (sira < 0 || !olur(duzen, sira)) return;
    const phrase = duzen.phrase.trim();
    komutlar[sira] = { ...komutlar[sira], phrase, kind: duzen.kind, target: hedefi(duzen) };
    kaydet();
    sira = -1;
    notify(`Değişti: “${ad}, ${phrase}”`, "check");
  }

  const hazirlar = $derived(HAZIR.filter(([, c, t]) => !komutlar.some((k) => k.target === t || normal(k.phrase) === normal(c))));

  function hazirEkle(phrase: string, target: string) {
    if (komutlar.length >= EN_COK) return notify(`En çok ${EN_COK} komut`, "info");
    komutlar = [...komutlar, { phrase, kind: "url", target, on: true }];
    kaydet();
    notify(`Eklendi: “${ad}, ${phrase}” de, açılsın`, "check");
  }

  function sil(i: number) {
    komutlar = komutlar.filter((_, j) => j !== i);
    if (i === sira) sira = -1;
    else if (i < sira) sira--;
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
        Bir söz yaz; <b>“{ad}, müzik aç”</b> gibi söyleyince seçtiğin site ya da program açılsın.<Bilgi>Tuşla da tuşsuz da adıyla
        söylenir. Kelimesi kelimesine olması gerekmez: “müzik aç” için “müziği açar mısın” da olur. Tek
        kelime de yeter (“müzik”); o zaman adından sonra yalnız o kelimeyi söyle.</Bilgi></span>
    </div>
  </div>

    {#if komutlar.length}
      <ul>
        {#each komutlar as k, i (k.phrase)}
          {#if i === sira}
            <li class="acik">{@render form(duzen, i)}</li>
          {:else}
          <li class:kapali={!k.on}>
            <input type="checkbox" checked={k.on} onchange={(e) => degistir(i, e.currentTarget.checked)} title="Açık / kapalı" />
            <span class="cumle">“{k.phrase}”</span>
            <Icon name="arrow" size={13} />
            <span class="hedef" title={k.target}><Icon name={k.kind === "app" ? "monitor" : "link"} size={13} />{adi(k)}</span>
            <button class="btn ghost sm" onclick={() => dene(k)}>Dene</button>
            <button class="btn ghost sm" onclick={() => duzenle(i)} aria-label="Düzenle: {k.phrase}" title="Düzenle"><Icon name="edit" size={14} /></button>
            <button class="btn ghost sm" onclick={() => sil(i)} aria-label="Sil: {k.phrase}" title="Sil"><Icon name="trash" size={14} /></button>
          </li>
          {/if}
        {/each}
      </ul>
    {:else}
      <p class="sub small">Henüz komut yok. Birine dokun ya da aşağıdan kendin yaz.</p>
    {/if}

    {#if hazirlar.length}
      <div class="hazir" role="group" aria-label="Hazır komutlar">
        {#each hazirlar as [site, c, t] (t)}
          <button class="chip" onclick={() => hazirEkle(c, t)} title={`“${ad}, ${c}” deyince açılır`}><Icon name="plus" size={13} />{site}</button>
        {/each}
      </div>
    {/if}

    {@render form(yeni, -1)}
</div>

{#snippet form(f: Taslak, i: number)}
  {@const bitir = i < 0 ? ekle : degistirildi}
  {@const uyari = sorun(f, i)}
  {@const tus = (e: KeyboardEvent) => {
    if (e.key === "Enter") bitir();
    else if (e.key === "Escape" && i >= 0) {
      e.stopPropagation();
      sira = -1;
    }
  }}
  <div class="ekle">
    <label>
      <span class="sub small">Söyleyeceğin söz</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={f.phrase} maxlength="60" placeholder="ör. müzik" onkeydown={tus} autofocus={i >= 0} />
    </label>
    <div class="seg" role="group" aria-label="Ne açılsın">
      <button aria-pressed={f.kind === "url"} onclick={() => (f.kind = "url")}><Icon name="link" size={13} />Bağlantı</button>
      <button aria-pressed={f.kind === "app"} onclick={() => (f.kind = "app")}><Icon name="monitor" size={13} />Program</button>
    </div>
    {#if f.kind === "url"}
      <label>
        <span class="sub small">Açılacak bağlantı</span>
        <input bind:value={f.url} placeholder="ör. youtube.com" onkeydown={tus} />
      </label>
    {:else}
      <div class="sec">
        <button class="btn ghost sm" onclick={() => sec(f)}><Icon name="folder" size={14} />Program seç…</button>
        <span class="sub small yol" title={f.app}>{f.app || "Bir .exe, kısayol ya da dosya"}</span>
      </div>
    {/if}
    <div class="alt">
      {#if uyari}<span class="sub small uyari">{uyari}</span>{:else}<span class="sub small">“{ad}, {f.phrase.trim() || "müzik"}” deyince açılır.</span>{/if}
      <button class="btn ghost sm" disabled={!hedefi(f)} onclick={() => dene({ kind: f.kind, target: hedefi(f) })}>Dene</button>
      {#if i >= 0}<button class="btn ghost sm" onclick={() => (sira = -1)}>Vazgeç</button>{/if}
      <button class="btn sm" disabled={!olur(f, i)} onclick={bitir}><Icon name={i < 0 ? "plus" : "check"} size={14} />{i < 0 ? "Ekle" : "Kaydet"}</button>
    </div>
  </div>
{/snippet}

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
  li.acik { padding: 0; border-color: var(--gold); }
  li.acik .ekle { flex: 1; min-width: 0; }
  li.kapali { opacity: 0.55; }
  li > input { accent-color: var(--gold); width: 16px; height: 16px; flex: none; }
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
