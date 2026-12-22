<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kendi sesli komutların: bir cümle ve duyunca açılacak bağlantı ya da program. Tuşsuz dinleyici (Vosk,
  // tamamen bu bilgisayarda) cümleyi duyunca hedefi açar. Hangi cümle, neyi açacağı tamamen kullanıcının seçimi.
  import { api } from "../api";
  import Switch from "../components/Switch.svelte";
  import Icon from "../Icon.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";

  type Komut = { phrase: string; kind: "url" | "app"; target: string; on: boolean };

  const AYRILMIS = ["hesapla", "çizim tahtası", "özür dilerim", "bana haset getir sana kaset getirdim"];
  const EN_COK = 30;

  let acik = $state(getJson("dictation.voiceCustom", false));
  let komutlar = $state<Komut[]>(getJson<Komut[]>("dictation.voiceCommands", []));
  let cumle = $state("");
  let tur = $state<"url" | "app">("url");
  let hedef = $state("");
  let durum = $state<string | null>(null);

  const normal = (s: string) =>
    s
      .toLocaleLowerCase("tr")
      .replace(/[^\p{L}\p{N}]+/gu, " ")
      .trim();
  const adi = (k: Komut) => (k.kind === "app" ? (k.target.split(/[\\/]/).pop() ?? k.target) : k.target.replace(/^https?:\/\//i, ""));

  $effect(() => {
    if (!acik) return;
    const tick = () => void api.replay.status().then((r) => (durum = r.voice)).catch(() => {});
    tick();
    const t = setInterval(tick, 2500);
    return () => clearInterval(t);
  });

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
        Bir cümle yaz, duyunca neyin açılacağını seç: bir bağlantı (ör. bir site) ya da bilgisayarındaki bir program.
        Açıkken mikrofon, öteki tuşsuz komutlar gibi sürekli <b>bu bilgisayarda</b> dinlenir; ses hiçbir yere gitmez.
        Cümleyi duyunca seçtiğin şey kendiliğinden açılır. Küçük dinleyici emin olamazsa ve Whisper kuruluysa (Sesle yazma), son birkaç saniye
        Whisper'la doğrulanır (yine bu bilgisayarda); böylece hızlı ya da kısık söylenen cümle de kaçmaz.
      </span>
      {#if acik && durum}<span class="sub small durum">{durum}</span>{/if}
    </div>
    <Switch label="Kendi sesli komutların" checked={acik} onchange={ac} />
  </div>

  {#if acik}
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
      <p class="sub small">Henüz komut yok. Aşağıdan ilkini ekle.</p>
    {/if}

    <div class="ekle">
      <label>
        <span class="sub small">Söyleyeceğin cümle</span>
        <input bind:value={cumle} maxlength="60" placeholder="ör. video sitesini aç" onkeydown={(e) => e.key === "Enter" && ekle()} />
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
        {#if sorun}<span class="sub small uyari">{sorun}</span>{:else}<span class="sub small">Türkçe kelimeler daha iyi tanınır: “YouTube aç” yerine “video sitesini aç” gibi.</span>{/if}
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
  .durum { color: var(--teal, var(--muted)); }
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
  .ekle { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-radius: 12px; background: rgba(0, 0, 0, 0.18); }
  .ekle label { display: flex; flex-direction: column; gap: 4px; }
  .seg { align-self: flex-start; }
  .seg button { display: inline-flex; align-items: center; gap: 5px; }
  .sec { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .yol { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .alt { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .alt > span { flex: 1 1 200px; }
  .uyari { color: var(--bad); }
</style>
