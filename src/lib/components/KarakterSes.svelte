<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Karakter sesleri: bir karakterin geçtiği videolardan temiz konuşma parçaları çıkarılır; dinlenir, elenir,
  // Ses Paneli'ne eklenir. (Bu sesle canlı konuşma, motor denemesinden sonra buraya gelecek.)
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { api, inTauri } from "../api";
  import Icon from "../Icon.svelte";
  import { asamaYazisi, karakter, karakterDurdur, karakterEkle, karakterYaz, karakterYukle, type Kaynak } from "../karakter.svelte";
  import { sagMenuAc } from "../sagMenu.svelte";
  import { notify } from "../toast.svelte";
  import type { Download, Karakter } from "../types";
  import Bilgi from "./Bilgi.svelte";

  let { onnavigate }: { onnavigate: (id: string) => void } = $props();

  let acik = $state<string | null>(null);
  /** Yeni ses ("yeni") ya da var olana kaynak ekleme (kimliği). */
  let form = $state<string | null>(null);
  let ad = $state("");
  let kaynaklar = $state<Kaynak[]>([]);
  let baglanti = $state("");
  let ayir = $state(true);
  let indirilenler = $state<Download[] | null>(null);
  let calan = $state<string | null>(null);
  let secili = $state<string[]>([]);
  let ses: HTMLAudioElement | undefined = $state();

  onMount(() => {
    if (!karakter.yuklendi) void karakterYukle();
    return () => ses?.pause();
  });

  const hata = (e: unknown) => notify(e instanceof Error ? e.message : String(e), "info");
  const toplam = (k: Karakter) => k.parcalar.reduce((a, p) => a + p.sn, 0);
  const sure = (sn: number) => (sn < 60 ? `${Math.round(sn)} sn` : `${Math.floor(sn / 60)} dk ${Math.round(sn % 60)} sn`);
  const gecerli = $derived(/^https?:\/\/\S+$/.test(baglanti.trim()));

  function formAc(id: string) {
    form = id;
    ad = "";
    kaynaklar = [];
    baglanti = "";
    indirilenler = null;
  }
  const koy = (adres: string, kad: string) => {
    if (!kaynaklar.some((x) => x.adres === adres)) kaynaklar = [...kaynaklar, { adres, ad: kad }];
  };
  async function dosyaSec() {
    const l = await api.soundpad.pick();
    if (!l.length && !inTauri) koy("C:\\Videolar\\Geralt en iyi replikler.mp4", "Geralt en iyi replikler.mp4");
    for (const p of l) koy(p, p.split(/[\\/]/).pop() ?? p);
  }
  function baglantiKoy() {
    if (!gecerli) return;
    const u = baglanti.trim();
    koy(u, u.replace(/^https?:\/\/(www\.)?/, "").slice(0, 60));
    baglanti = "";
  }
  async function indirilenAc() {
    indirilenler = indirilenler ? null : (await api.videos.list().catch(() => [] as Download[])).filter((d) => d.status === "done" && d.filePath).slice(0, 60);
  }
  async function basla() {
    if (gecerli) baglantiKoy();
    if (!kaynaklar.length) return;
    try {
      let id = form!;
      if (id === "yeni") {
        const k = await api.karakter.create(ad);
        karakterYaz(k);
        id = k.id;
      }
      acik = id;
      form = null;
      void karakterEkle(id, kaynaklar, ayir);
    } catch (e) {
      hata(e);
    }
  }

  function cal(yol: string) {
    if (!ses) return;
    if (calan === yol) return void (ses.pause(), (calan = null));
    calan = yol;
    ses.src = api.fileSrc(yol);
    void ses.play().catch(() => (calan = null));
  }
  /** Ses Paneli'ndeki bir düğme bu dosyaları çalıyorsa silinmez (düğme sessiz kalırdı). */
  async function panelde(yollar: string[]): Promise<boolean> {
    const st = await api.soundpad.status().catch(() => null);
    const var_ = !!st?.config.pads.some((p) => yollar.includes(p.path));
    if (var_) notify("Ses Paneli'nde kullanılıyor; önce oradan çıkar", "info");
    return var_;
  }
  async function sesSil(k: Karakter) {
    if (await panelde(k.parcalar.map((p) => p.yol))) return;
    if (k.parcalar.some((p) => p.yol === calan)) (ses?.pause(), (calan = null));
    try {
      await api.karakter.remove(k.id);
      karakter.liste = karakter.liste.filter((x) => x.id !== k.id);
    } catch (e) {
      hata(e);
    }
  }
  async function parcaSil(k: Karakter, dosya: string, yol: string) {
    if (await panelde([yol])) return;
    if (calan === yol) (ses?.pause(), (calan = null));
    try {
      karakterYaz(await api.karakter.removePart(k.id, dosya));
      secili = secili.filter((x) => x !== yol);
    } catch (e) {
      hata(e);
    }
  }
  async function paneleEkle() {
    try {
      await api.soundpad.add([...secili]);
      notify(`${secili.length} ses Ses Paneli'ne eklendi`, "check");
      secili = [];
    } catch (e) {
      hata(e);
    }
  }
  const menu = (e: MouseEvent, k: Karakter) =>
    sagMenuAc(e, [
      { ad: "Kaynak ekle", simge: "plus", yap: () => formAc(k.id), kapali: !!karakter.is },
      { ad: "Klasörünü aç", simge: "folder", yap: () => void api.karaoke.reveal(k.parcalar[0].yol).catch(hata), kapali: !k.parcalar.length },
      null,
      { ad: "Sesi sil", simge: "trash", onay: "Parçalarıyla silinsin mi?", kapali: karakter.is?.id === k.id, yap: () => void sesSil(k) },
    ]);
</script>

<audio bind:this={ses} onended={() => (calan = null)}></audio>

<section class="panel wide">
  <div class="spread">
    <h3 class="h2"><Icon name="sparkle" />Karakter sesleri</h3>
    {#if karakter.liste.length && form === null}<button class="btn ghost sm" onclick={() => formAc("yeni")} disabled={!!karakter.is}><Icon name="plus" size={15} />Yeni ses</button>{/if}
  </div>
  <p class="sub">
    Sevdiğin karakterin videosundan yalnız konuşmasını çıkar, repliklerini Discord'da çal.<Bilgi>Müzik ve gürültü ayrılır, konuşma cümle cümle kesilir. Her şey bilgisayarında yapılır.
      Bu sesle canlı konuşma daha yok: önce senin ekran kartında denenmesi gerekiyor. Burada hazırladığın sesler o gelince örnek olarak kullanılacak; 30 saniye temiz konuşma yeter.</Bilgi>
  </p>

  {#if form !== null}
    <form class="yeni" transition:slide={{ duration: 180 }} onsubmit={(e) => (e.preventDefault(), void basla())}>
      {#if form === "yeni"}<input class="g" bind:value={ad} maxlength="40" placeholder="Karakterin adı, ör. Geralt" required />{/if}
      <div class="ky">
        <input class="g" type="url" bind:value={baglanti} placeholder="Video bağlantısı yapıştır" onkeydown={(e) => e.key === "Enter" && gecerli && (e.preventDefault(), baglantiKoy())} />
        {#if gecerli}<button type="button" class="btn ghost sm" onclick={baglantiKoy}>Ekle</button>{/if}
        <button type="button" class="btn ghost sm" onclick={dosyaSec}><Icon name="folder" size={15} />Dosya</button>
        <button type="button" class="btn ghost sm" aria-expanded={!!indirilenler} onclick={indirilenAc}><Icon name="download" size={15} />İndirilenler</button>
      </div>
      {#if indirilenler}
        <div class="ind">
          {#each indirilenler as d (d.id)}<button type="button" onclick={() => koy(d.filePath!, d.title)} disabled={kaynaklar.some((x) => x.adres === d.filePath)}><Icon name={d.audioOnly ? "headphones" : "play"} size={14} /><span>{d.title}</span></button>
          {:else}<span class="sub small">İndirdiğin bir şey yok.</span>{/each}
        </div>
      {/if}
      {#if kaynaklar.length}
        <ul class="kl">{#each kaynaklar as k (k.adres)}<li><span>{k.ad}</span><button type="button" aria-label="Çıkar" title="Çıkar" onclick={() => (kaynaklar = kaynaklar.filter((x) => x !== k))}><Icon name="x" size={13} /></button></li>{/each}</ul>
      {/if}
      <label class="ay"><input type="checkbox" bind:checked={ayir} /><span>Arkada müzik ya da gürültü var <small>(ayırmak birkaç dakika sürer; ilk seferde bir kez ayırma programı iner)</small></span></label>
      <div class="row"><button class="btn" disabled={(!kaynaklar.length && !gecerli) || (form === "yeni" && !ad.trim())}>Konuşmaları çıkar</button><button type="button" class="btn ghost" onclick={() => (form = null)}>Vazgeç</button></div>
    </form>
  {:else if karakter.yuklendi && !karakter.liste.length}
    <button class="ilk" onclick={() => formAc("yeni")}>
      <svg viewBox="0 0 150 90" width="150" height="90" aria-hidden="true">
        <!-- Yaldızlı çerçevede konuşan portre. -->
        <defs><linearGradient id="kcr" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fbeab8" /><stop offset=".5" stop-color="#e3c270" /><stop offset="1" stop-color="#7a5c24" /></linearGradient></defs>
        <rect x="12" y="6" width="62" height="78" rx="8" fill="#1a1512" stroke="url(#kcr)" stroke-width="5" />
        <circle cx="43" cy="36" r="13" fill="#6d5a49" /><path d="M21 80c2-17 11-24 22-24s20 7 22 24z" fill="#4a2b2b" /><path d="M29 34c0-12 7-17 14-17s15 5 14 18c-3-6-8-8-14-8s-11 2-14 7z" fill="#c9c2b4" />
        {#each [14, 30, 44, 26, 36, 18, 10] as h, i (i)}<rect x={88 + i * 8} y={45 - h / 2} width="4" height={h} rx="2" fill="#e3c270" opacity={1 - i * 0.1} />{/each}
      </svg>
      <b>İlk karakterini ekle</b>
      <span class="sub small">Bir bağlantı ya da dosya yeter</span>
    </button>
  {/if}

  {#each karakter.liste as k (k.id)}
    {@const is = karakter.is?.id === k.id ? karakter.is : null}
    {@const buSecili = k.parcalar.filter((p) => secili.includes(p.yol)).length}
    <article class="kr" class:acik={acik === k.id}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="bas" oncontextmenu={(e) => menu(e, k)}>
        <button class="ac" aria-expanded={acik === k.id} onclick={() => (acik = acik === k.id ? null : k.id)}>
          <span class="hf">{k.ad.slice(0, 1).toLocaleUpperCase("tr")}</span>
          <span class="bl"><b>{k.ad}</b><small>{k.parcalar.length ? `${k.parcalar.length} parça · ${sure(toplam(k))} temiz konuşma` : is ? "Hazırlanıyor" : "Henüz parça yok"}</small></span>
        </button>
        <button class="uc" aria-label="Diğer işler" title="Diğer işler" onclick={(e) => menu(e, k)}><Icon name="more" size={18} /></button>
      </div>
      {#if is}
        <div class="sr">
          <span class="cb"><i style:width="{Math.round(is.oran * 100)}%"></i></span>
          <span class="sub small">{asamaYazisi(is.asama)} · %{Math.round(is.oran * 100)}{is.toplam > 1 ? ` · ${is.sira}/${is.toplam}` : ""}</span>
          <button class="btn ghost sm" disabled={is.iptal} onclick={karakterDurdur}>{is.iptal ? "Duruyor…" : "Durdur"}</button>
        </div>
      {/if}
      {#if acik === k.id && k.parcalar.length}
        <div class="pr" transition:slide={{ duration: 180 }}>
          {#each k.parcalar as p (p.yol)}
            <div class="p" class:cal={calan === p.yol} class:sec={secili.includes(p.yol)}>
              <button class="oy" title={calan === p.yol ? "Durdur" : "Dinle"} aria-label={calan === p.yol ? "Durdur" : "Dinle"} onclick={() => cal(p.yol)}><Icon name={calan === p.yol ? "pause" : "play"} size={15} /></button>
              <button class="ad" aria-pressed={secili.includes(p.yol)} title="Seç" onclick={() => (secili = secili.includes(p.yol) ? secili.filter((x) => x !== p.yol) : [...secili, p.yol])}><b>{p.dosya.replace(/\.wav$/, "")}</b><small class="tnum">{p.sn.toLocaleString("tr-TR")} sn</small></button>
              <button class="sl" title="Sil" aria-label="Sil" onclick={() => parcaSil(k, p.dosya, p.yol)}><Icon name="trash" size={14} /></button>
            </div>
          {/each}
        </div>
        <div class="alt">
          <span class="sub small">{buSecili ? `${buSecili} parça seçili` : "Başkası konuşuyorsa parçayı sil; beğendiklerini seç."}</span>
          {#if buSecili}<button class="btn sm" onclick={paneleEkle}><Icon name="plus" size={15} />Ses Paneli'ne ekle</button>
          {:else}<button class="btn ghost sm" onclick={() => onnavigate("soundpad")}>Ses Paneli</button>{/if}
        </div>
      {/if}
    </article>
  {/each}
</section>

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; grid-column: 1 / -1; }
  .spread { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .yeni { display: grid; gap: 12px; padding: 16px; border-radius: 14px; border: 1px solid var(--line-2); background: rgba(0, 0, 0, 0.2); }
  .g { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 10px; padding: 9px 12px; color: var(--text); font: inherit; font-size: 14px; outline: none; min-width: 0; width: 100%; }
  .g:focus { border-color: var(--gold-dim); }
  .ky { display: flex; gap: 8px; }
  .ky .g { flex: 1; }
  .ky .btn { flex: none; }
  .ind { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 6px; max-height: 190px; overflow: auto; }
  .ind button { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: 9px; border: 1px solid var(--line); background: none; color: var(--text); font-size: 13px; text-align: left; min-width: 0; }
  .ind button:hover:not(:disabled) { border-color: var(--gold-dim); }
  .ind button:disabled { opacity: 0.45; }
  .ind span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kl { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 8px; }
  .kl li { display: flex; align-items: center; gap: 6px; padding: 5px 6px 5px 12px; border-radius: 999px; background: rgba(227, 194, 112, 0.12); font-size: 13px; max-width: 100%; }
  .kl span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 320px; }
  .kl button { display: grid; place-items: center; width: 22px; height: 22px; border: 0; border-radius: 50%; background: rgba(0, 0, 0, 0.3); color: var(--text); }
  .ay { display: flex; align-items: flex-start; gap: 9px; font-size: 13.5px; }
  .ay input { margin-top: 3px; accent-color: var(--gold); }
  small { color: var(--muted); font-size: 12.5px; }
  .ilk { display: grid; justify-items: center; gap: 4px; padding: 20px; border-radius: 14px; border: 1px dashed var(--line-2); background: rgba(255, 255, 255, 0.015); color: var(--text); }
  .ilk:hover { border-color: var(--gold-dim); background: rgba(227, 194, 112, 0.05); }
  .ilk b { margin-top: 8px; }

  .kr { border-radius: 14px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.02); }
  .kr.acik { border-color: rgba(227, 194, 112, 0.35); }
  .bas { display: flex; align-items: center; padding-right: 8px; }
  .ac { flex: 1; display: flex; align-items: center; gap: 14px; padding: 12px 14px; border: 0; background: none; color: inherit; text-align: left; min-width: 0; }
  .hf { width: 42px; height: 42px; flex: none; display: grid; place-items: center; border-radius: 10px; font: 800 18px var(--f-display); color: var(--gold-glow); background: #1a1512; box-shadow: inset 0 0 0 2px var(--gold-dim); }
  .bl { display: grid; gap: 2px; min-width: 0; }
  .uc { width: 34px; height: 34px; display: grid; place-items: center; border: 0; border-radius: 9px; background: none; color: var(--muted); }
  .uc:hover { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  .sr { display: flex; align-items: center; gap: 12px; padding: 0 14px 12px; flex-wrap: wrap; }
  .cb { flex: 1; min-width: 120px; height: 7px; border-radius: 999px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .cb i { display: block; height: 100%; background: var(--gold); border-radius: 999px; transition: width 0.3s; }
  .pr { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 8px; padding: 2px 14px 12px; max-height: 380px; overflow: auto; }
  .p { display: flex; align-items: center; gap: 4px; padding: 5px; border-radius: 11px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.18); }
  .p.sec { border-color: var(--gold); background: rgba(227, 194, 112, 0.09); }
  .oy { width: 34px; height: 34px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: rgba(227, 194, 112, 0.14); color: var(--gold); }
  .p.cal .oy { background: var(--gold); color: #1b1509; }
  .ad { flex: 1; min-width: 0; display: grid; border: 0; background: none; color: inherit; text-align: left; padding: 2px 6px; }
  .ad b { font-size: 13px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sl { width: 28px; height: 28px; display: grid; place-items: center; border: 0; border-radius: 8px; background: none; color: var(--muted); opacity: 0; }
  .p:hover .sl, .sl:focus-visible { opacity: 1; }
  .sl:hover { color: var(--bad); background: rgba(255, 255, 255, 0.06); }
  .alt { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 14px; border-top: 1px solid var(--line); }
</style>
