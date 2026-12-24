<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import Gelismis from "../components/Gelismis.svelte";
  // Sesle yazma: Ctrl + Alt basılı tut, konuş, bırak; yazı odaktaki programa yazılır.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Switch from "../components/Switch.svelte";
  import SesliKomutlar from "./SesliKomutlar.svelte";
  import Icon from "../Icon.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import type { DictationEntry, DictationStatus, DictRule, ToolProgress, WhisperStatus } from "../types";

  let status: DictationStatus | null = $state(null);
  let whisper = $state<WhisperStatus | null>(null);
  let busy: string | null = $state(null);
  let progress: ToolProgress | null = $state(null);
  let lang = $state(getJson<string>("dictation.lang", "tr"));
  let gpu = $state(getJson("dictation.gpu", true));
  let tidy = $state(getJson("dictation.tidy", false));
  let autoLearn = $state(getJson("dictation.autoLearn", true));
  let learnNotify = $state(getJson("dictation.learnNotify", true));
  let onlyUnsure = $state(getJson("dictation.vocabOnlyUnsure", true));
  let offInGame = $state(getJson("dictation.offInGame", false));
  let words = $state(getJson<string>("dictation.words", ""));
  let sounds = $state(getJson("dictation.sounds", true));
  let preload = $state(getJson("dictation.preload", true));
  let voiceCalc = $state(getJson("dictation.voiceCalc", false));
  let voiceDraw = $state(getJson("dictation.voiceDraw", false));
  let calcState = $state<string | null>(null);
  function setCalc(v: boolean) {
    voiceCalc = v;
    void setJson("dictation.voiceCalc", v);
    if (v) notify("Tuşsuz hesap açık: \u201chesapla yirmi artı yirmi\u201d de", "info");
  }
  // Dinleyicinin durumu (indiriliyor, dinliyor, son duyduğu) açıkken birkaç saniyede bir yenilenir.
  $effect(() => {
    if (!voiceCalc && !voiceDraw) return;
    const tick = () => void api.replay.status().then((r) => (calcState = r.voice)).catch(() => {});
    tick();
    const t = setInterval(tick, 2500);
    return () => clearInterval(t);
  });
  let showRaw: number | null = $state(null);
  let rules: DictRule[] = $state([]);
  let newFrom = $state("");
  let newTo = $state("");
  /** Düzeltilen dikte (zamanı) ve taslağı. */
  let editing: number | null = $state(null);
  let draft = $state("");
  let proposals: [string, string][] = $state([]);

  async function addRule(from: string, to: string) {
    try {
      rules = await api.dictation.ruleAdd(from, to);
      proposals = proposals.filter(([f, t]) => !(f === from && t === to));
      newFrom = newTo = "";
      notify(`Öğrendim: “${from}” duyunca “${to}” yazacağım`, "check");
    } catch (e) {
      notify(String(e), "info");
    }
  }

  async function removeRule(from: string) {
    rules = await api.dictation.ruleRemove(from).catch(() => rules);
  }

  let confirmClear = $state(false);
  async function clearRules() {
    if (!confirmClear) {
      confirmClear = true;
      setTimeout(() => (confirmClear = false), 4000);
      return;
    }
    confirmClear = false;
    for (const r of [...rules]) rules = await api.dictation.ruleRemove(r.from).catch(() => rules);
    notify("Sözlük temizlendi", "check");
  }

  function startEdit(h: DictationEntry) {
    editing = h.at;
    draft = h.text;
    proposals = [];
  }

  async function saveEdit(h: DictationEntry) {
    proposals = await api.dictation.correct(h.at, draft).catch(() => []);
    if (!proposals.length) notify("Öğrenilecek bir sözcük değişikliği yok", "info");
    void navigator.clipboard?.writeText(draft).catch(() => {});
  }

  async function refresh() {
    [status, whisper] = await Promise.all([api.dictation.status(), api.transcripts.whisperStatus().catch(() => null)]);
  }

  // Ekran kartı hazırlanırken durum birkaç saniyede bir yenilenir (bitince kendiliğinden "Hazır" yazsın).
  $effect(() => {
    if (!status?.enabled || status.ready && !status.gpuPreparing) return;
    const t = setInterval(() => void api.dictation.status().then((s) => (status = s)).catch(() => {}), 3000);
    return () => clearInterval(t);
  });

  onMount(() => {
    void refresh();
    void api.dictation.rules().then((r) => (rules = r)).catch(() => {});
    const stops = [
      on<{ phase: DictationStatus["phase"]; error: string | null }>("dictation-state", (p) => {
        if (status) status = { ...status, phase: p.phase, lastError: p.error };
      }),
      on<DictationEntry>("dictation-entry", (e) => {
        if (status) status = { ...status, history: [e, ...status.history].slice(0, 20) };
      }),
      on("alerts-changed", () => void api.dictation.rules().then((r) => (rules = r)).catch(() => {})),
      on("dictation-toggled", () => void refresh()),
      on<ToolProgress>("tools-progress", (p) => {
        if (busy) progress = p;
      }),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  });

  async function setOpt(key: string, value: unknown) {
    await setJson(key, value);
    status = await api.dictation.apply();
  }

  async function toggle(v: boolean) {
    await setOpt("dictation.enabled", v);
    notify(v ? "Sesle yazma açık: Ctrl + Alt basılı tut, konuş" : "Sesle yazma kapalı", v ? "mic" : "info");
  }

  async function install(part: "whisper" | "gpu" | "llm") {
    busy = part;
    progress = null;
    try {
      status = await api.dictation.install(part);
      whisper = await api.transcripts.whisperStatus().catch(() => whisper);
      notify(part === "gpu" ? "NVIDIA hızlandırma kuruldu" : part === "llm" ? "Toparlayıcı kuruldu" : "Whisper hazır", "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = null;
      progress = null;
    }
  }

  async function useModel(id: string) {
    await setJson("transcript.model", id);
    busy = "whisper";
    try {
      whisper = await api.transcripts.installWhisper(id);
      status = await api.dictation.apply();
      // Yeni model hemen yüklensin: ilk dikte beklemesin, hangi kartta çalıştığı da görünsün.
      if (status.enabled && status.whisperReady) void warmUp();
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = null;
      progress = null;
    }
  }

  async function warmUp() {
    busy = "warm";
    try {
      status = await api.dictation.warmUp();
      notify(status.gpuActive ? `Hazır · ${status.gpuName ?? "ekran kartı"}${status.activeModel ? ` · ${status.activeModel}` : ""}` : "Hazır · işlemcide çalışıyor", "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = null;
    }
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      notify("Kopyalandı", "copy");
    } catch {
      notify(text, "info");
    }
  }

  const PHASES: Record<DictationStatus["phase"], string> = {
    idle: "Hazır",
    listening: "Dinliyor…",
    transcribing: "Yazıya döküyor…",
    tidying: "Toparlıyor…",
  };
  const pct = $derived.by(() => {
    const p = progress as ToolProgress | null;
    return p && p.total ? Math.round((p.done / p.total) * 100) : null;
  });
</script>

{#if status && !status.supported}
  <section class="panel"><p class="sub">Sesle yazma yalnızca Windows'ta çalışır.</p></section>
{:else if status}
  <section class="panel hero" class:live={status.phase !== "idle"}>
    <div class="line">
      <div>
        <h3 class="h2"><Icon name="mic" />Sesle yazma</h3>
        <span class="sub small">
          <kbd>Ctrl</kbd> + <kbd>Alt</kbd> (sol Alt) basılı tut, konuş, bırak: söylediğin, o an hangi programdaysan oraya
          yazılır. Ses bu bilgisayardan çıkmaz.</span>
      </div>
      <Switch label="Sesle yazma" checked={status.enabled} onchange={toggle} disabled={!status.whisperReady} />
    </div>
    {#if status.enabled}
      <div class="state">
        <span class="dot" class:on={status.phase !== "idle"}></span>
        <b>{status.phase !== "idle" || status.ready ? PHASES[status.phase] : status.gpuPreparing ? "Model yükleniyor…" : "Uykuda"}</b>
        {#if status.phase === "idle" && !status.ready && !status.gpuPreparing}<span class="sub small">Tuşa ilk basışta birkaç saniyede yüklenir, hazır olunca haber verir.</span>{/if}
        {#if status.lastError && status.phase === "idle"}<span class="err small">{status.lastError}</span>{/if}
      </div>
    {/if}
    {#if !status.whisperReady}
      <div class="line">
        <span class="warn small">Sesle yazma için Whisper'ın sunucu parçası ve seçili model gerekiyor (bir kez iner).</span>
        <button class="btn" disabled={busy !== null} onclick={() => install("whisper")}>
          <Icon name="download" size={17} />{busy === "whisper" ? "İndiriliyor…" : "Hazırla"}
        </button>
      </div>
    {/if}
    <div class="line">
      <div>
        <b>Oyundayken kapalı olsun</b>
        <span class="sub small">
          Açıksa bir oyun çalışırken Ctrl + Alt dinlenmez; oyun kapanınca kendiliğinden geri gelir.<Bilgi>Hızlıca açıp kapatmak için
          üst çubuktaki <b>Sesle yazma</b> düğmesi ya da <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Y</kbd>.</Bilgi></span>
      </div>
      <Switch label="Oyundayken kapalı olsun" checked={offInGame} onchange={(v) => ((offInGame = v), void setJson("dictation.offInGame", v))} />
    </div>
    <div class="line">
      <div>
        <b><Icon name="calc" size={15} /> Tuşsuz hesap makinesi</b>
        <span class="sub small">
          Tuşa basmadan, konuşurken <b>"hesapla yirmi artı yirmi"</b> de; sonuç sağ altta çıkar. Mikrofonu bu
          bilgisayarda dinler, sesi hiçbir yere göndermez.<Bilgi>Ctrl + Alt ile söylenen "hesapla" her zamanki gibi yazılır.
          Whisper dinler, yalnız konuşma duyunca çalışır; kurulu değilse açınca kendiliğinden iner (190 MB, bir kez).</Bilgi></span>
        {#if (voiceCalc || voiceDraw) && calcState}<span class="sub small calc">{calcState}</span>{/if}
      </div>
      <Switch label="Tuşsuz hesap makinesi" checked={voiceCalc} onchange={setCalc} />
    </div>
    <div class="line">
      <div>
        <b><Icon name="edit" size={15} /> Sesli çizim tahtası</b>
        <span class="sub small">
          Tuşa basmadan <b>"çizim tahtası"</b> de: boş bir tuval açılır. Ok, kutu, daire, kalem, yazı; <b>Ctrl+C</b> ile kopyala,
          Discord'da <b>Ctrl+V</b>. <button class="link" onclick={() => api.notes.openDraw()}>Şimdi aç</button>
        </span>
      </div>
      <Switch label="Sesli çizim tahtası" checked={voiceDraw} onchange={(v) => ((voiceDraw = v), void setJson("dictation.voiceDraw", v))} />
    </div>
    <SesliKomutlar />
    <div class="line">
      <div><b>Ses efekti</b><span class="sub small">Dinlemeye başlarken ve bırakınca kısa bir "tık" sesi.</span></div>
      <Switch label="Ses efekti" checked={sounds} onchange={(v) => ((sounds = v), void setJson("dictation.sounds", v))} />
    </div>
    <div class="line">
      <div>
        <b>Açılışta hazırla</b>
        <span class="sub small">
          GMID açıldıktan biraz sonra model arka planda yüklenir; ilk dikte beklemez.<Bilgi>Model bellekte birkaç GB yer tutar. Oyun açıkken 5 dakika,
          oyun yokken yarım saat kullanılmazsa bellekten atılır; sonraki basışta birkaç saniyede geri yüklenir.</Bilgi></span>
      </div>
      <Switch label="Açılışta hazırla" checked={preload} onchange={(v) => ((preload = v), void setJson("dictation.preload", v))} />
    </div>
    <p class="sub small">
      Türkçe klavyede <b>AltGr</b> (@, €, {"{"}…) dikteyi başlatmaz.<Bilgi>Ctrl+Alt+N gibi kısayollar da çalışmaya devam eder:
      araya başka bir tuş girerse dikte iptal olur.</Bilgi></p>
  </section>

  <section class="panel">
    <h3 class="h2"><Icon name="note" />Yazıya dökme (Whisper)</h3>
    {#if whisper}
      {#each whisper.models as m (m.id)}
        <div class="line tool">
          <div><b>{m.label}{#if whisper.selected === m.id && m.installed} · kullanılıyor{/if}</b><span class="sub small">{m.detail}</span></div>
          {#if m.installed && whisper.program && whisper.selected === m.id}
            <span class="ok"><Icon name="check" size={15} />Hazır</span>
          {:else}
            <button class="btn ghost" disabled={busy !== null} onclick={() => useModel(m.id)}>
              {busy === "whisper" ? "İndiriliyor…" : m.installed ? "Bunu kullan" : `İndir (~${m.sizeMb} MB)`}
            </button>
          {/if}
        </div>
      {/each}
    {/if}

    <div class="line">
      <div>
        <b>NVIDIA ekran kartıyla hızlandır</b>
        <span class="sub small">
          {#if status.gpuPreparing}
            <span class="ok">Ekran kartı hazırlanıyor{status.ready ? "; bu sırada yazılar hafif modelle yazılıyor" : ""}.</span><Bilgi>Bu bilgisayardaki ilk hazırlık birkaç dakika sürebilir, sonrakiler birkaç saniye.</Bilgi>
          {:else if status.gpuError}
            <span class="err">Ekran kartı kullanılamadı ({status.gpuError}); yazılar işlemcide hafif modelle yazılıyor.</span><Bilgi>10 dakika sonra kendiliğinden yeniden denenir; hemen denemek için aşağıdaki “Hazırla”ya bas. Düzelmiyorsa NVIDIA sürücüsünü güncelle ya da “Dengeli” modeli seç.</Bilgi>
          {:else if status.gpuActive === true}
            <span class="ok"><Icon name="check" size={14} />Şu an ekran kartında: {status.gpuName ?? "NVIDIA"}{status.activeModel ? ` · ${status.activeModel} modeli` : ""}.</span>
          {:else if status.gpuActive === false && gpu && status.gpuInstalled}
            <span class="err">Şu an işlemcide çalışıyor{status.activeModel ? ` (${status.activeModel} modeli)` : ""}. Aşağıdaki "Hazırla"ya basınca ekran kartı yeniden denenir.</span>
          {:else if status.gpuInstalled}
            Kurulu. İlk dikteyle (ya da "Hazırla" ile) model ekran kartına yüklenir.
          {:else}
            Dengeli model işlemcide 5–15 sn, ekran kartında ~1 sn. Bir kez iner (~650 MB). Şarkı sözü çıkarmayı da hızlandırır.
          {/if}
        </span>
      </div>
      {#if status.gpuInstalled}
        <button class="btn ghost" disabled={busy !== null} title="NVIDIA parçasının en yeni sürümünü yeniden indirir (~650 MB)" onclick={() => install("gpu")}>
          <Icon name="refresh" size={15} />{busy === "gpu" ? "İndiriliyor…" : "Güncelle"}
        </button>
        <Switch label="Ekran kartını kullan" checked={gpu} onchange={(v) => ((gpu = v), void setOpt("dictation.gpu", v))} />
      {:else}
        <button class="btn" disabled={busy !== null} onclick={() => install("gpu")}><Icon name="download" size={17} />{busy === "gpu" ? "İndiriliyor…" : "Kur (~650 MB)"}</button>
      {/if}
    </div>

    <div class="line">
      <div><b>Konuşma dili</b><span class="sub small">Türkçe seçiliyken araya giren İngilizce sözcükler de çoğunlukla doğru yazılır.</span></div>
      <div class="seg">
        {#each [["tr", "Türkçe"], ["en", "İngilizce"], ["auto", "Otomatik"]] as [v, l] (v)}
          <button aria-pressed={lang === v} onclick={() => ((lang = v), void setOpt("dictation.lang", v))}>{l}</button>
        {/each}
      </div>
    </div>

    <label class="field">
      <span>Özel sözcükler</span>
      <textarea
        rows="2"
        placeholder="GMID, Merkut, Valorant, CS2, Discord…"
        bind:value={words}
        onblur={() => void setOpt("dictation.words", words.trim())}
      ></textarea>
      <span class="sub small">Sık kullandığın adlar ve terimler: doğru yazılmaları için Whisper'a ipucu olarak verilir.</span>
    </label>

    <div class="row">
      <button class="btn ghost" disabled={busy !== null || !status.whisperReady} onclick={warmUp}>
        <Icon name="bolt" size={17} />{busy === "warm" ? "Yükleniyor…" : "Hazırla (modeli şimdi yükle)"}
      </button>
      <span class="sub small">Hangi model ve hangi ekran kartıyla çalıştığı yukarıda, her diktenin altında da yazar.</span>
    </div>
  </section>

  {#if busy && progress && progress.stage !== "done"}
    <section class="panel">
      <b>{progress.name}</b>
      <div class="pbar"><i style:width="{progress.stage === 'extract' ? 100 : (pct ?? 5)}%"></i></div>
      <span class="sub small tnum">{progress.stage === "extract" ? "Açılıyor…" : pct !== null ? `%${pct}` : "İndiriliyor…"}</span>
    </section>
  {/if}

  <section class="panel">
    <h3 class="h2"><Icon name="edit" />Dene</h3>
    <textarea class="try" rows="4" placeholder="Buraya tıkla, Ctrl + Alt basılı tutup konuş, bırak…"></textarea>
    {#if status.history.length}
      <h4 class="sub small up">Son dikteler</h4>
      {#each status.history as h, i (h.at)}
        <div class="hist">
          <div class="htext">
            {#if editing === h.at}
              <textarea rows="3" bind:value={draft} aria-label="Düzelt"></textarea>
              <div class="erow">
                <button class="btn sm" onclick={() => saveEdit(h)}><Icon name="check" size={14} />Kaydet ve öğren</button>
                <button class="btn ghost sm" onclick={() => ((editing = null), (proposals = []))}>Kapat</button>
              </div>
              {#each proposals as [f, t] (f + t)}
                <div class="prop">
                  <span>Duyunca <s>{f}</s> yerine <b>{t}</b> yazayım mı?</span>
                  <button class="btn sm" onclick={() => addRule(f, t)}>Evet, öğren</button>
                </div>
              {/each}
            {:else}
              <p>{showRaw === i ? h.raw : h.text}</p>
            {/if}
            <span class="sub small tnum">
              {ago(h.at)} · {(h.ms / 1000).toFixed(1)} sn{#if h.engine} · {h.engine}{/if}{#if h.tidied}{" · toparlandı · "}<button class="link" onclick={() => (showRaw = showRaw === i ? null : i)}>{showRaw === i ? "toparlanmışı göster" : "hamını göster"}</button>{/if}
            </span>
            {#if h.hint}<span class="err small">{h.hint}</span>{/if}
          </div>
          <button class="mini" title="Düzelt (sözlük öğrenir)" onclick={() => startEdit(h)}><Icon name="edit" size={16} /></button>
          <button class="mini" title="Kopyala" onclick={() => copy(showRaw === i ? h.raw : h.text)}><Icon name="copy" size={16} /></button>
        </div>
      {/each}
      <span class="sub small">Yazı bir yere yapışmadıysa (yönetici olarak açılmış programlar gibi) buradan kopyalayabilirsin.</span>
    {/if}
  </section>

  <Gelismis alt="Toparlama ve sözlük">
  <section class="panel">
    <div class="line">
      <div>
        <h3 class="h2"><Icon name="sparkle" />Toparlama (deneme)</h3>
        <span class="sub small">
          Yerel bir yapay zekâ (Gemma 3 4B) yazıyı temize çeker: noktalama, paragraflar, "ıı, şey" gibi dolgular,
          "yarın, yok yok cuma" gibi düzeltmeler ve devrik cümleler.<Bilgi>Ekran kartında birkaç saniye sürer; şüpheli bir
          sonuç çıkarsa ham yazı yapıştırılır.</Bilgi></span>
      </div>
      {#if status.llmInstalled}
        <Switch label="Toparla" checked={tidy} onchange={(v) => ((tidy = v), void setOpt("dictation.tidy", v))} />
      {:else}
        <button class="btn" disabled={busy !== null} onclick={() => install("llm")}><Icon name="download" size={17} />{busy === "llm" ? "İndiriliyor…" : "Kur (~3 GB)"}</button>
      {/if}
    </div>
  </section>

  <section class="panel">
    <div>
      <h3 class="h2"><Icon name="book" />Sözlük (kullandıkça öğrenir)</h3>
      <span class="sub small">
        Whisper bazı sözcükleri hep yanlış yazıyorsa (“GMID” yerine “GMD”, “VDS” yerine “videoyu”) sözlük düzeltir.<Bilgi>En kolayı:
        yazı yapıştırıldıktan sonra yanlış sözcüğü sil, doğrusunu yaz, mesajı gönder. GMID farkı görür.</Bilgi></span>
    </div>
    <div class="learnrow">
      <div>
        <b>Düzeltmelerimden kendiliğinden öğren</b>
        <span class="sub small">
          {autoLearn
            ? "Açık: Whisper'ın yanlış duyduğu sözcüğü düzeltince sözlüğe eklenir (emin olmadığı sözcük hemen, diğerleri aynı düzeltme ikinci kez görülünce); tek tıkla “Geri al” 20 sn sağ altta durur."
            : "Kapalı: her düzeltmede sağ altta “Bunu böyle mi yazayım?” diye sorar."}
        </span>
      </div>
      <Switch label="Düzeltmelerimden kendiliğinden öğren" checked={autoLearn} onchange={(v) => ((autoLearn = v), void setJson("dictation.autoLearn", v))} />
    </div>
    <div class="learnrow">
      <div>
        <b>Sözlüğe yalnız emin olmadığında bak</b>
        <span class="sub small">
          {onlyUnsure
            ? "Açık: Whisper bir sözcüğü net duyduysa duyduğunu yazar; sözlüğe yalnız bocaladığında danışır."
            : "Kapalı: sözlükteki kurallar her seferinde uygulanır (bir sözcük net duyulduğu halde hep yanlış yazılıyorsa kapat)."}
        </span>
      </div>
      <Switch label="Sözlüğe yalnız emin olmadığında bak" checked={onlyUnsure} onchange={(v) => ((onlyUnsure = v), void setJson("dictation.vocabOnlyUnsure", v))} />
    </div>
    {#if autoLearn}
      <div class="learnrow">
        <div>
          <b>Öğrenince haber ver</b>
          <span class="sub small">
            {learnNotify
              ? "Açık: sağ alttan “Sözlüğe eklendi” bildirimi kayar, yanında Geri al çıkar."
              : "Kapalı: sessizce öğrenir; eklenenleri aşağıdan görüp silebilirsin."}
          </span>
        </div>
        <Switch label="Öğrenince haber ver" checked={learnNotify} onchange={(v) => ((learnNotify = v), void setJson("dictation.learnNotify", v))} />
      </div>
    {/if}
    <details class="how">
      <summary>Nasıl çalışıyor, neyi öğrenmez?</summary>
      <ul class="sub small">
        <li>Yalnız <b>bir dikteyi yapıştırdıktan sonra</b>, en çok 2 dakika ve yalnız o yazı kutusuna bakar. Sürekli dinlemez, klavyeni kaydetmez, yazı hiçbir yere gönderilmez ya da saklanmaz.</li>
        <li>Windows'un erişilebilirlik özelliğiyle (ekran okuyucuların kullandığı) okunur; şifre kutularına hiç bakılmaz.</li>
        <li><b>Fikir değiştirmek öğrenilmez:</b> düzeltme cümlenin bütünüyle değerlendirilir. Cümleyi baştan yazdıysan, ikiden çok yeri değiştirdiysen ya da Whisper o sözcüğü net duymuşken değiştirdiysen (yanlış söyleyip düzelttin demektir) sözlüğe bir şey girmez.</li>
        <li><b>Silmek öğrenilmez:</b> cümleden vazgeçip silersen ya da yazının çoğunu değiştirirsen bir şey eklenmez.</li>
        <li><b>Başka söz söylemek öğrenilmez:</b> “nasılsın”ı “naber” yapmak gibi. Yalnız yanlış duyulmuşa benzeyenler öğrenilir: yazılışı yakın sözcükler (“Esad” → “Esat”), kısaltmalar ve adlar (“videoyu” → “VDS”, “gmd” → “GMID”), sayılar.</li>
        <li><b>Yalnız tek sözcük:</b> iki sözcüğü birleştiren (“bedava.QR”), boşluklu ya da yalnız eki değişen (“telefon” → “telefonlar”) düzeltmeler öğrenilmez.</li>
        <li>Aşağıdaki <b>Son dikteler</b>den de düzeltebilirsin; eklenen her kuralı buradan silebilirsin.</li>
      </ul>
    </details>
    <div class="rules">
      {#each rules as r (r.from)}
        <span class="rule"><s>{r.from}</s><Icon name="arrow" size={12} /><b>{r.to}</b>{#if r.hits}<i class="tnum">{r.hits}×</i>{/if}<button title="Sil" onclick={() => removeRule(r.from)}><Icon name="x" size={12} /></button></span>
      {:else}
        <span class="sub small">Henüz kural yok.</span>
      {/each}
      {#if rules.length > 1}
        <button class="btn ghost clearall" onclick={clearRules}>{confirmClear ? "Emin misin? Tekrar bas" : "Hepsini sil"}</button>
      {/if}
    </div>
    <div class="addrule">
      <input bind:value={newFrom} placeholder="Yanlış yazdığı: videoyu" aria-label="Yanlış yazılan" />
      <Icon name="arrow" size={14} />
      <input bind:value={newTo} placeholder="Olması gereken: VDS" aria-label="Doğrusu" onkeydown={(e) => e.key === "Enter" && newFrom.trim() && newTo.trim() && addRule(newFrom.trim(), newTo.trim())} />
      <button class="btn ghost sm" disabled={!newFrom.trim() || !newTo.trim()} onclick={() => addRule(newFrom.trim(), newTo.trim())}><Icon name="plus" size={14} />Ekle</button>
    </div>
    <span class="sub small">Gerçek bir sözcüğü (“videoyu”) değiştiren kural her yerde uygulanır; o sözcüğü başka anlamda da kullanıyorsan yalnız ipucu yeterli olabilir: doğrusunu yukarıdaki “Özel sözcükler”e yaz.</span>
  </section>
  </Gelismis>
{/if}

<style>
  .learnrow { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 10px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); }
  .clearall { margin-left: auto; }
  .learnrow > div { display: flex; flex-direction: column; gap: 2px; }
  .how summary { cursor: pointer; font-size: 13px; font-weight: 600; color: var(--gold); }
  .how ul { margin: 8px 0 0; padding-left: 18px; display: flex; flex-direction: column; gap: 5px; line-height: 1.5; }
  .panel { display: flex; flex-direction: column; gap: 14px; }
  .hero { border-color: rgba(227, 194, 112, 0.35); transition: box-shadow 0.3s; }
  .hero.live { box-shadow: 0 0 0 1px var(--gold), 0 0 30px rgba(227, 194, 112, 0.2); }
  .line { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .line > div:first-child { display: flex; flex-direction: column; gap: 4px; min-width: 0; flex: 1 1 260px; }
  .tool { padding: 8px 10px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); }
  .ok { color: var(--good); display: inline-flex; gap: 4px; align-items: center; font-weight: 600; font-size: 13px; }
  .state { display: flex; align-items: center; gap: 8px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--good); box-shadow: 0 0 8px rgba(92, 192, 138, 0.6); }
  .dot.on { background: var(--gold); box-shadow: 0 0 12px rgba(227, 194, 112, 0.9); animation: pulse 1s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.4; } }
  .err { color: var(--bad); }
  .warn { color: var(--gold); margin: 0; }
  kbd { font-family: ui-monospace, Consolas, monospace; font-size: 12px; border: 1px solid var(--line-2); border-bottom-width: 2px; border-radius: 6px; padding: 0 6px; color: var(--text); background: var(--coal-2); }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .field > span:first-child { font-size: 12px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: var(--dim); }
  textarea { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 10px; padding: 9px 12px; color: var(--text); font: inherit; resize: vertical; }
  textarea:focus { outline: none; border-color: var(--gold-dim); }
  .try { min-height: 96px; }
  .pbar { height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .pbar i { display: block; height: 100%; background: linear-gradient(90deg, var(--teal), var(--neon)); transition: width 0.3s; }
  .up { margin: 4px 0 0; text-transform: uppercase; letter-spacing: 0.06em; font-weight: 700; }
  .hist { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); }
  .htext { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .htext p { margin: 0; white-space: pre-line; }
  .mini { border: 0; background: transparent; color: var(--dim); padding: 6px; border-radius: 7px; display: inline-flex; }
  .mini:hover { color: var(--text); background: rgba(255, 255, 255, 0.07); }
  .rules { display: flex; flex-wrap: wrap; gap: 6px; }
  .rule { display: inline-flex; align-items: center; gap: 6px; padding: 5px 6px 5px 10px; border-radius: 999px; background: var(--coal-2); border: 1px solid var(--line-2); font-size: 13px; }
  .rule s, .prop s { color: var(--bad); }
  .rule b, .prop b { color: var(--gold-glow); }
  .rule i { font-style: normal; font-size: 12px; color: var(--dim); }
  .rule button { border: 0; background: none; color: var(--dim); padding: 2px; display: grid; border-radius: 50%; }
  .rule button:hover { color: var(--bad); }
  .addrule { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; color: var(--dim); }
  .addrule input { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 10px; padding: 7px 10px; color: var(--text); min-width: 0; flex: 1 1 160px; }
  .erow { display: flex; gap: 6px; }
  .prop { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 6px 8px 6px 12px; border-radius: 10px; background: rgba(227, 194, 112, 0.08); font-size: 13px; }
  .link { border: 0; background: none; padding: 0; color: var(--teal); font-weight: 600; font-size: inherit; }
  .link:hover { color: var(--neon); }
  .calc { display: block; margin-top: 6px; color: var(--teal, var(--muted)); }
</style>
