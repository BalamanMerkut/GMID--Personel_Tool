<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Belge dönüştürücü: PDF ↔ Excel/Word/resim, Office → PDF, Excel ↔ CSV, Word ↔ Markdown/HTML ve PDF araçları.
  // Dosyalar sürüklenir ya da seçilir; her dosya için hedef seçilir; işler arka planda sırayla yürür.
  // Çıktı kaynağın yanına yazılır. Gereken parçalar (PDF motoru, pandoc) yalnız ilk gerektiğinde iner; ekranda yazar.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { flip } from "svelte/animate";
  import { api, inTauri } from "../api";
  import { on } from "../bus";
  import Neler from "../components/Neler.svelte";
  import Icon from "../Icon.svelte";
  import { takeHandoff } from "../handoff";
  import { notify } from "../toast.svelte";
  import type { IconName } from "../icons";
  import type { DocItem, DocJob, DocProbe, DocStatus } from "../types";

  type Row = DocProbe & { target: string };

  const LABEL: Record<string, string> = {
    xlsx: "Excel (tablolar)",
    docx: "Word",
    png: "Resim · PNG (her sayfa)",
    jpg: "Resim · JPG (her sayfa)",
    txt: "Düz yazı",
    pdf: "PDF",
    csv: "CSV",
    odt: "ODT (LibreOffice)",
    md: "Markdown",
    html: "Web sayfası (HTML)",
  };
  const KIND_ICON: Record<string, IconName> = { pdf: "note", word: "note", text: "note", excel: "grid", csv: "grid", slides: "image", image: "image" };
  const KIND_NAME: Record<string, string> = { pdf: "PDF", word: "Word", text: "Yazı", excel: "Excel", csv: "CSV", slides: "Sunum", image: "Resim" };

  let rows = $state<Row[]>([]);
  let jobs = $state<DocJob[]>([]);
  let st = $state<DocStatus | null>(null);
  let over = $state(false);
  let reading = $state(false);
  let oneSheet = $state(true);
  let dpi = $state(150);
  let a4 = $state(true);
  let askPandoc = $state(false);

  // PDF araçları
  let toolPdf = $state("");
  let pages = $state("");
  let deg = $state(90);
  let level = $state<"az" | "orta" | "cok">("orta");
  let pass = $state("");
  let pass2 = $state("");
  let showPass = $state(false);

  // Sayfa sıralama: order = yeni sıradaki asıl sayfa numaraları (0 tabanlı).
  let sortPdf = $state("");
  let thumbs = $state<string[]>([]);
  let order = $state<number[]>([]);
  let loadingThumbs = $state(false);
  let dragFrom = $state<number | null>(null);
  const changed = $derived(order.length !== thumbs.length || order.some((v, i) => v !== i));

  const pdfs = $derived(rows.filter((r) => r.kind === "pdf"));
  const images = $derived(rows.filter((r) => r.kind === "image"));
  const active = $derived(jobs.filter((j) => j.status === "queued" || j.status === "running").length);
  const finished = $derived(jobs.length - active);
  const hasOffice = $derived(!!st && (st.office.word || st.office.excel || st.office.powerpoint || st.office.libreoffice));

  $effect(() => {
    if (!pdfs.some((r) => r.path === toolPdf)) toolPdf = pdfs[0]?.path ?? "";
  });
  $effect(() => {
    if (sortPdf && sortPdf !== toolPdf) closeSorter();
  });

  async function openSorter() {
    if (!toolPdf) return;
    sortPdf = toolPdf;
    loadingThumbs = true;
    thumbs = [];
    order = [];
    try {
      const t = await api.belge.thumbs(toolPdf);
      if (sortPdf !== toolPdf) return;
      thumbs = t;
      order = t.map((_, i) => i);
    } catch (e) {
      notify(String(e), "info");
      sortPdf = "";
    } finally {
      loadingThumbs = false;
    }
  }

  function closeSorter() {
    sortPdf = "";
    thumbs = [];
    order = [];
    dragFrom = null;
  }

  function shift(pos: number, d: number) {
    const to = pos + d;
    if (to < 0 || to >= order.length) return;
    const o = [...order];
    [o[pos], o[to]] = [o[to], o[pos]];
    order = o;
  }

  // Sürükleme işaretçiyle yapılır (Windows'ta tarayıcının sürükle-bırakı dosya bırakmayla çakışır).
  function pDown(e: PointerEvent, pos: number) {
    if ((e.target as HTMLElement).closest("button") || e.button !== 0) return;
    dragFrom = pos;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function pMove(e: PointerEvent) {
    if (dragFrom === null) return;
    const el = (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-pos]");
    if (!el) return;
    const to = Number(el.dataset.pos);
    if (to === dragFrom || Number.isNaN(to)) return;
    const o = [...order];
    const [x] = o.splice(dragFrom, 1);
    o.splice(to, 0, x);
    order = o;
    dragFrom = to;
  }
  function pUp() {
    dragFrom = null;
  }

  async function saveOrder() {
    if (!order.length) return notify("En az bir sayfa kalmalı.", "info");
    await send([{ op: "reorder", paths: [sortPdf], opts: { order } }]);
    closeSorter();
  }

  function defaultTarget(p: DocProbe) {
    return p.targets[0] ?? "";
  }

  async function add(paths: string[], hedef?: string) {
    const fresh = paths.filter((p) => !rows.some((r) => r.path === p));
    if (!fresh.length) return;
    reading = true;
    try {
      const probes = await api.belge.probe(fresh);
      const ok = probes.filter((p) => p.targets.length);
      const bad = fresh.length - ok.length;
      rows = [...rows, ...ok.map((p) => ({ ...p, target: hedef && p.targets.includes(hedef) ? hedef : defaultTarget(p) }))];
      if (bad) notify(`${bad} dosya desteklenmiyor (PDF, Word, Excel, PowerPoint, CSV, Markdown, HTML ya da resim olmalı).`, "info");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      reading = false;
    }
  }

  async function pick() {
    const paths = await api.belge.pick();
    if (paths.length) await add(paths);
  }

  function move(i: number, d: number) {
    const j = i + d;
    if (j < 0 || j >= rows.length) return;
    const r = [...rows];
    [r[i], r[j]] = [r[j], r[i]];
    rows = r;
  }

  /** Bu hedef için bilgisayarda eksik olan; boşsa sorun yok. */
  function warn(r: Row): { text: string; bad: boolean } | null {
    if (!st) return null;
    if (r.kind === "pdf" && r.target === "pdf")
      return st.ocr
        ? { text: "Görüntü aynı kalır; taranmış sayfalara seçilebilir, aranabilir yazı eklenir", bad: false }
        : { text: "Metin tanıma bu bilgisayarda yok (yalnız Windows)", bad: true };
    if (r.kind === "pdf" && r.target === "docx" && !st.office.word && !st.office.libreoffice)
      return { text: "Word ya da LibreOffice yok: yalnız yazı aktarılır (taranmışsa metin tanımayla); biçim ve resim gelmez", bad: false };
    if (r.kind === "pdf" && (r.target === "docx" || r.target === "txt") && st.ocr)
      return { text: "Taranmış (fotoğraf) sayfalar metin tanımayla yazıya çevrilir", bad: false };
    if (r.target === "pdf" && ["word", "excel", "slides"].includes(r.kind)) {
      const has = r.kind === "word" ? st.office.word : r.kind === "excel" ? st.office.excel : st.office.powerpoint;
      if (!has && !st.office.libreoffice) return { text: "Microsoft Office ya da ücretsiz LibreOffice gerekiyor", bad: true };
    }
    if (r.kind === "pdf" && r.target === "xlsx") return { text: "Taranmış sayfalar metin tanımayla okunur; rakamları kontrol et", bad: false };
    return null;
  }

  function needsPandoc(r: Row) {
    return (r.kind === "word" || r.kind === "text") && r.target !== "pdf";
  }

  async function send(items: DocItem[]) {
    try {
      await api.belge.start(items);
      jobs = await api.belge.list();
    } catch (e) {
      notify(String(e), "info");
    }
  }

  async function start(confirmed = false) {
    const list = rows.filter((r) => !warn(r)?.bad);
    if (!list.length) return notify("Bu dosyalar için gereken program bilgisayarda yok.", "info");
    if (!confirmed && st && !st.pandoc && list.some(needsPandoc)) {
      askPandoc = true;
      return;
    }
    askPandoc = false;
    await send(
      list.map((r) => ({
        op: "convert",
        paths: [r.path],
        target: r.target,
        opts: { oneSheet, dpi, a4 },
      })),
    );
    const left = rows.length - list.length;
    rows = rows.filter((r) => !list.includes(r));
    if (left) notify(`${left} dosya, gereken program olmadığı için listede bırakıldı.`, "info");
  }

  async function tool(op: DocItem["op"]) {
    if (op === "merge") {
      if (pdfs.length < 2) return;
      return send([{ op, paths: pdfs.map((r) => r.path) }]);
    }
    if (op === "images") {
      if (!images.length) return;
      return send([{ op, paths: images.map((r) => r.path), opts: { a4 } }]);
    }
    if (!toolPdf) return;
    if ((op === "extract" || op === "delete") && !pages.trim()) return notify("Sayfa numaralarını yaz (ör. 1-3, 5).", "info");
    if (op === "compress") return send([{ op, paths: [toolPdf], opts: { level } }]);
    if (op === "protect") {
      if (pass.length < 4) return notify("Şifre en az 4 karakter olmalı.", "info");
      if (pass !== pass2) return notify("İki şifre aynı değil.", "info");
      await send([{ op, paths: [toolPdf], opts: { password: pass } }]);
      pass = pass2 = "";
      return;
    }
    if (op === "unlock") {
      await send([{ op, paths: [toolPdf], opts: { password: pass } }]);
      pass = pass2 = "";
      return;
    }
    await send([{ op, paths: [toolPdf], opts: { pages: pages.trim(), deg } }]);
  }

  function size(b: number) {
    if (!b) return "";
    if (b >= 1e6) return `${(b / 1e6).toFixed(1).replace(".", ",")} MB`;
    return `${Math.max(1, Math.round(b / 1e3))} KB`;
  }

  function folder(p: string) {
    const i = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
    return i > 0 ? p.slice(0, i) : p;
  }

  function refreshStatus() {
    void api.belge.status().then((s) => (st = s)).catch(() => {});
  }

  onMount(() => {
    const h = takeHandoff("belge");
    if (h?.path) void add(h.paths ?? [h.path], h.target);
    refreshStatus();
    void api.belge.list().then((l) => (jobs = l));
    const offs: (() => void)[] = [];
    void on<DocJob[]>("belge-progress", (l) => {
      const wasActive = jobs.some((j) => j.status === "running");
      jobs = l;
      if (wasActive && !l.some((j) => j.status === "running")) refreshStatus();
    }).then((u) => offs.push(u));
    if (inTauri) {
      void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const t = e.payload.type;
            if (t === "enter" || t === "over") over = true;
            else if (t === "leave") over = false;
            else if (t === "drop") {
              over = false;
              void add(e.payload.paths);
            }
          })
          .then((u) => offs.push(u)),
      );
    }
    return () => offs.forEach((u) => u());
  });
</script>

<div class="bel">
  <section class="panel drop" class:over class:has={rows.length > 0}>
    <span class="mark"><Icon name="note" size={28} /></span>
    <div class="tx">
      <b class="title">{reading ? "Dosyalar okunuyor…" : over ? "Bırak, ekleyelim" : "Belgeleri buraya sürükle"}</b>
      <span class="sub">PDF → Excel, PDF → Word, Word/Excel/PowerPoint → PDF, resim → PDF, PDF birleştir ve böl, Excel ↔ CSV…</span>
    </div>
    <button class="btn" onclick={pick} disabled={reading}><Icon name="folder" size={15} />Dosya seç</button>
  </section>

  {#if st}
    <div class="env">
      <span class="sub small">Bu bilgisayarda:</span>
      <span class="chip" class:ok={st.office.word || st.office.excel || st.office.powerpoint}>
        <Icon name={st.office.word || st.office.excel ? "check" : "x"} size={12} />Microsoft Office
      </span>
      <span class="chip" class:ok={st.office.libreoffice}><Icon name={st.office.libreoffice ? "check" : "x"} size={12} />LibreOffice</span>
      {#if st.ocr}<span class="chip ok"><Icon name="check" size={12} />Metin tanıma (Windows)</span>{/if}
      <span class="chip" class:ok={st.pdfium}>{#if st.pdfium}<Icon name="check" size={12} />PDF motoru{:else}PDF motoru: ilk PDF işinde iner (4 MB){/if}</span>
      {#if !hasOffice}
        <span class="sub small">Word/Excel/PowerPoint → PDF için Office ya da ücretsiz <b>LibreOffice</b> (libreoffice.org) kurulu olmalı.</span>
      {/if}
    </div>
  {/if}

  {#if !rows.length}
    <Neler
      liste={[
        { ikon: "note", renk: "#5cc08a", ad: "PDF → Excel", yazi: "Tablolar sütunlarına ayrılır, tutarlar Excel'de sayı olur." },
        { ikon: "edit", renk: "#6f9fe8", ad: "PDF → Word", yazi: "Yazıyı düzenlenebilir belgeye çevirir; taranmış sayfayı da okur." },
        { ikon: "convert", renk: "#e3c270", ad: "Office ve resim → PDF", yazi: "Word, Excel, PowerPoint ya da fotoğraflardan tek PDF." },
        { ikon: "copy", renk: "#a889e8", ad: "PDF birleştir", yazi: "Birkaç PDF'i istediğin sırayla tek dosyada topla." },
        { ikon: "cut", renk: "#ff9a4a", ad: "PDF böl", yazi: "Yalnız istediğin sayfaları ayrı dosyaya al." },
        { ikon: "grid", renk: "#4fb6b0", ad: "Excel ↔ CSV", yazi: "Tabloyu iki biçim arasında çevir." },
      ]}
    />
  {/if}

  {#if rows.length}
    <section class="panel">
      <div class="head">
        <h3 class="h2">Hazırlanan dosyalar <span class="sub small">{rows.length}</span></h3>
        <button class="btn ghost sm" onclick={() => (rows = [])}><Icon name="x" size={13} />Listeyi boşalt</button>
      </div>

      <div class="list">
        {#each rows as r, i (r.path)}
          {@const w = warn(r)}
          <div class="row">
            <span class="kind k-{r.kind}" title={KIND_NAME[r.kind]}><Icon name={KIND_ICON[r.kind] ?? "note"} size={16} /></span>
            <div class="who">
              <b title={r.path}>{r.name}</b>
              <span class="sub small">{KIND_NAME[r.kind]} · {size(r.size)}{#if w} · <span class:err={w.bad} class:hint={!w.bad}>{w.text}</span>{/if}</span>
            </div>
            <Icon name="arrow" size={14} />
            <select bind:value={r.target} aria-label="Neye çevrilsin">
              {#each r.targets as t (t)}<option value={t}>{r.kind === "pdf" && t === "pdf" ? "Aranabilir PDF (yazı seçilir)" : (LABEL[t] ?? t.toUpperCase())}</option>{/each}
            </select>
            <div class="mv">
              <button class="icon-btn" title="Yukarı (birleştirme sırası)" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" size={14} /></button>
              <button class="icon-btn" title="Listeden çıkar" onclick={() => rows.splice(i, 1)}><Icon name="x" size={14} /></button>
            </div>
          </div>
        {/each}
      </div>

      {#if rows.some((r) => r.kind === "pdf" && r.target === "xlsx") || rows.some((r) => r.kind === "pdf" && (r.target === "png" || r.target === "jpg")) || images.length}
        <div class="opts">
          {#if rows.some((r) => r.kind === "pdf" && r.target === "xlsx")}
            <div class="opt">
              <span class="sub small">Excel'de sayfalar</span>
              <div class="seg">
                <button class:on={oneSheet} onclick={() => (oneSheet = true)}>Hepsi tek sekmede</button>
                <button class:on={!oneSheet} onclick={() => (oneSheet = false)}>Her sayfa ayrı sekme</button>
              </div>
            </div>
          {/if}
          {#if rows.some((r) => r.kind === "pdf" && (r.target === "png" || r.target === "jpg"))}
            <div class="opt">
              <span class="sub small">Resim kalitesi</span>
              <div class="seg">
                <button class:on={dpi === 150} onclick={() => (dpi = 150)}>Ekran için</button>
                <button class:on={dpi === 300} onclick={() => (dpi = 300)}>Baskı için (büyük)</button>
              </div>
            </div>
          {/if}
          {#if images.length}
            <div class="opt">
              <span class="sub small">PDF sayfası</span>
              <div class="seg">
                <button class:on={a4} onclick={() => (a4 = true)}>A4</button>
                <button class:on={!a4} onclick={() => (a4 = false)}>Resim boyutunda</button>
              </div>
            </div>
          {/if}
        </div>
      {/if}

      {#if askPandoc}
        <div class="ask">
          <span>Word/Markdown/HTML arası dönüştürme için <b>pandoc</b> gerekiyor. Bir kez indirilir (~{st?.pandocMb ?? 38} MB).</span>
          <button class="btn sm" onclick={() => start(true)}><Icon name="download" size={13} />İndir ve dönüştür</button>
          <button class="btn ghost sm" onclick={() => (askPandoc = false)}>Vazgeç</button>
        </div>
      {/if}

      <div class="go">
        <span class="sub small">Her dosya ayrı çevrilir, kendi klasörüne kaydedilir; aynı adda dosya varsa sonuna (1) eklenir.</span>
        <button class="btn" onclick={() => start()}><Icon name="convert" size={15} />Dönüştür ({rows.length})</button>
      </div>
    </section>

    {#if pdfs.length || images.length >= 2}
      <section class="panel tools">
        <div class="thead">
          <h3 class="h2">PDF araçları</h3>
          {#if pdfs.length > 1}
            <select bind:value={toolPdf} aria-label="Hangi PDF">
              {#each pdfs as p (p.path)}<option value={p.path}>{p.name}</option>{/each}
            </select>
          {:else if pdfs.length}<span class="sub small">{pdfs[0].name}</span>{/if}
        </div>
        <div class="tgrid">
          {#if pdfs.length >= 2}
            <div class="tool">
              <b>Birleştir</b>
              <span class="sub small">{pdfs.length} PDF tek dosya olur, listedeki sırayla (sırayı ok düğmesiyle değiştir).</span>
              <button class="btn sm" onclick={() => tool("merge")}><Icon name="plus" size={13} />Birleştir</button>
            </div>
          {/if}
          {#if images.length >= 2}
            <div class="tool">
              <b>Resimleri tek PDF yap</b>
              <span class="sub small">{images.length} resim, her biri bir sayfa ({a4 ? "A4" : "resim boyutunda"}).</span>
              <button class="btn sm" onclick={() => tool("images")}><Icon name="image" size={13} />PDF yap</button>
            </div>
          {/if}
          {#if pdfs.length}
            <div class="tool wide">
              <b>Sayfa işleri</b>
              <label class="pg">
                <span class="sub small">Sayfalar</span>
                <input bind:value={pages} placeholder="ör. 1-3, 5, 8-" />
              </label>
              <div class="acts">
                <button class="btn ghost sm" onclick={() => tool("extract")} title="Yazdığın sayfalardan yeni PDF">Bu sayfaları al</button>
                <button class="btn ghost sm" onclick={() => tool("delete")} title="Yazdığın sayfalar olmadan yeni PDF">Bu sayfaları sil</button>
                <button class="btn ghost sm" onclick={() => tool("split")} title="Her sayfa ayrı PDF">Her sayfayı ayır</button>
                <button class="btn ghost sm" onclick={openSorter} title="Sayfaları sürükleyerek yeniden sırala"><Icon name="grid" size={13} />Sayfaları sırala…</button>
                <span class="rot">
                  <span class="seg">
                    {#each [90, 180, 270] as d (d)}<button class:on={deg === d} onclick={() => (deg = d)}>{d}°</button>{/each}
                  </span>
                  <button class="btn ghost sm" onclick={() => tool("rotate")}>Döndür {pages.trim() ? "(yazılan sayfalar)" : "(hepsi)"}</button>
                </span>
              </div>
              <span class="sub small">Asıl dosyaya dokunulmaz; sonuç yanına yeni dosya olarak yazılır.</span>
            </div>
            <div class="tool">
              <b>Küçült (sıkıştır)</b>
              <span class="sub small">Büyük resimler küçültülür, gereksiz veri atılır. Yazılar aynı kalır; e-posta ve WhatsApp için.</span>
              <div class="seg">
                <button class:on={level === "az"} onclick={() => (level = "az")} title="Resimler net kalır">Az</button>
                <button class:on={level === "orta"} onclick={() => (level = "orta")} title="Çoğu belge için iyi denge">Orta</button>
                <button class:on={level === "cok"} onclick={() => (level = "cok")} title="En küçük dosya; resimler biraz bulanıklaşır">Çok</button>
              </div>
              <button class="btn sm" onclick={() => tool("compress")}><Icon name="shrink" size={13} />Küçült</button>
            </div>
            <div class="tool">
              <b>Şifre</b>
              <span class="sub small">Koyarsan PDF açılırken şifre sorulur (AES-256). Şifreyi unutursan dosya açılamaz.</span>
              <div class="pw">
                <input type={showPass ? "text" : "password"} bind:value={pass} placeholder="Şifre" autocomplete="new-password" />
                <button class="icon-btn" title={showPass ? "Gizle" : "Göster"} onclick={() => (showPass = !showPass)}><Icon name={showPass ? "lock" : "eye"} size={14} /></button>
              </div>
              <input type={showPass ? "text" : "password"} bind:value={pass2} placeholder="Şifre (tekrar, yalnız koyarken)" autocomplete="new-password" />
              <div class="acts">
                <button class="btn sm" onclick={() => tool("protect")} disabled={!pass}><Icon name="lock" size={13} />Şifre koy</button>
                <button class="btn ghost sm" onclick={() => tool("unlock")} title="Şifreli PDF'nin şifresini yaz">Şifreyi kaldır</button>
              </div>
            </div>
          {/if}
        </div>
      </section>
    {/if}

    {#if sortPdf}
      <section class="panel sorter">
        <div class="head">
          <h3 class="h2">Sayfa sırası <span class="sub small">{rows.find((r) => r.path === sortPdf)?.name}</span></h3>
          <span class="acts">
            <button class="btn ghost sm" onclick={() => (order = [...order].reverse())} disabled={order.length < 2}>Ters çevir</button>
            <button class="btn ghost sm" onclick={() => (order = thumbs.map((_, i) => i))} disabled={!changed}><Icon name="undo" size={13} />Baştan</button>
            <button class="btn ghost sm" onclick={closeSorter}>Vazgeç</button>
            <button class="btn sm" onclick={saveOrder} disabled={!changed || !order.length}><Icon name="check" size={13} />Yeni PDF olarak kaydet</button>
          </span>
        </div>
        {#if loadingThumbs}
          <p class="sub small">Sayfalar hazırlanıyor…</p>
        {:else}
          <p class="sub small">Sayfayı tutup istediğin yere sürükle. Küçük oklarla da kaydırabilir, ✕ ile sayfayı çıkarabilirsin.<Bilgi>Asıl dosya değişmez.</Bilgi></p>
          <div class="thumbs" class:dragging={dragFrom !== null}>
            {#each order as pg, pos (pg)}
              <div
                class="th"
                class:held={dragFrom === pos}
                data-pos={pos}
                role="listitem"
                animate:flip={{ duration: dragFrom === null ? 160 : 0 }}
                onpointerdown={(e) => pDown(e, pos)}
                onpointermove={pMove}
                onpointerup={pUp}
                onpointercancel={pUp}
              >
                <img src={thumbs[pg]} alt="Sayfa {pg + 1}" draggable="false" />
                <span class="no">{pos + 1}{#if pg !== pos}<i> · asıl {pg + 1}</i>{/if}</span>
                <span class="tb">
                  <button class="icon-btn" title="Sola" disabled={pos === 0} onclick={() => shift(pos, -1)}><Icon name="chevl" size={13} /></button>
                  <button class="icon-btn" title="Sayfayı çıkar" onclick={() => (order = order.filter((_, i) => i !== pos))}><Icon name="x" size={13} /></button>
                  <button class="icon-btn" title="Sağa" disabled={pos === order.length - 1} onclick={() => shift(pos, 1)}><Icon name="chevr" size={13} /></button>
                </span>
              </div>
            {/each}
          </div>
          {#if order.length < thumbs.length}
            <p class="sub small">{thumbs.length - order.length} sayfa çıkarılacak.
              <button class="link" onclick={() => (order = [...order, ...thumbs.map((_, i) => i).filter((i) => !order.includes(i))])}>Geri al</button>
            </p>
          {/if}
        {/if}
      </section>
    {/if}
  {/if}

  {#if jobs.length}
    <section class="panel">
      <div class="head">
        <h3 class="h2">Yapılanlar {#if active}<span class="sub small">{active} sırada</span>{/if}</h3>
        {#if finished}<button class="btn ghost sm" onclick={() => api.belge.clear()}><Icon name="check" size={13} />Bitenleri temizle</button>{/if}
      </div>
      <div class="list">
        {#each jobs as j (j.id)}
          <div class="row job {j.status}">
            <span class="kind st"><Icon name={j.status === "done" ? "check" : j.status === "error" || j.status === "cancelled" ? "x" : "convert"} size={16} /></span>
            <div class="who">
              <b title={j.output}>{j.name} <span class="to">· {j.label}</span></b>
              <span class="sub small">
                {#if j.status === "queued"}Sırada bekliyor
                {:else if j.status === "running"}{j.note || "Çalışıyor"} · {Math.round(j.progress * 100)}%
                {:else if j.status === "done"}Bitti{j.note ? ` · ${j.note}` : ""} · {folder(j.output)}
                {:else if j.status === "cancelled"}İptal edildi
                {:else}<span class="err">{j.error}</span>{/if}
              </span>
              {#if j.status === "running" || j.status === "queued"}
                <span class="bar"><i style:width="{Math.round(j.progress * 100)}%"></i></span>
              {/if}
            </div>
            {#if j.status === "done"}
              <span class="jb">
                <button class="btn ghost sm" onclick={() => api.belge.open(j.id)}><Icon name="external" size={13} />Aç</button>
                <button class="btn ghost sm" onclick={() => api.belge.reveal(j.id)}><Icon name="folder" size={13} />Klasörde göster</button>
              </span>
            {:else if j.status === "queued"}
              <button class="btn ghost sm" onclick={() => api.belge.cancel(j.id)}><Icon name="x" size={13} />İptal</button>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}

  <p class="sub small foot">
    PDF → Excel: tablolar sütunlarına ayrılır, tutarlar Excel'de sayı olur (toplanabilir).<Bilgi>Taranmış (resim) sayfalar
    Windows'un metin tanımasıyla okunur; rakamları kontrol et. Fotoğraf gibi taranmış PDF'ler Word'e ya da düz yazıya
    metin tanımayla çevrilir; "Aranabilir PDF" ise görüntüyü bozmadan yazıyı seçilebilir ve aranabilir yapar. Yazılı
    (taranmamış) PDF → Word en iyi sonucu Microsoft Word ile verir. Word/Excel/PowerPoint → PDF için Office ya da LibreOffice kullanılır; hiçbir program
    kendiliğinden kurulmaz. PDF motoru (~4 MB) ilk PDF işinde, pandoc (~38 MB) yalnız sorulup onay verilince iner.</Bilgi></p>
</div>

<style>
  .bel { display: flex; flex-direction: column; gap: 14px; max-width: 1000px; margin: 0 auto; }
  .drop {
    display: flex; align-items: center; gap: 18px; flex-wrap: wrap; padding: 28px 24px;
    border: 1.5px dashed rgba(227, 194, 112, 0.35); transition: border-color 0.15s, background 0.15s;
  }
  .drop.has { padding: 16px 20px; }
  .drop.over { border-color: var(--gold); background: rgba(227, 194, 112, 0.08); }
  .drop:not(.has) { flex-direction: column; justify-content: center; text-align: center; min-height: 320px; padding: 44px 24px; background-image: radial-gradient(ellipse at 50% 35%, rgba(227, 194, 112, 0.08), transparent 65%); }
  .drop:not(.has) .tx { flex: none; align-items: center; max-width: 580px; }
  .drop:not(.has) .mark { width: 76px; height: 76px; border-radius: 22px; box-shadow: 0 0 0 8px rgba(227, 194, 112, 0.05), 0 0 40px rgba(227, 194, 112, 0.16); transition: transform 0.2s; }
  .drop:not(.has).over .mark { transform: translateY(-4px) scale(1.06); }
  .drop:not(.has) .title { font-size: 24px; }
  .mark { width: 56px; height: 56px; border-radius: 16px; display: grid; place-items: center; flex: none; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .tx { flex: 1 1 300px; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .title { font-family: var(--f-display); font-size: 20px; }
  .env { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; padding: 0 4px; }
  .chip { display: inline-flex; align-items: center; gap: 5px; padding: 3px 9px; border-radius: 999px; font-size: 12px; border: 1px solid var(--line-2); color: var(--muted); }
  .chip.ok { color: var(--good); border-color: rgba(92, 192, 138, 0.35); }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 10px; }
  .head .h2 { display: flex; align-items: baseline; gap: 8px; }
  .list { display: flex; flex-direction: column; }
  .row { display: grid; grid-template-columns: 34px minmax(0, 1fr) auto minmax(170px, 230px) auto; gap: 12px; align-items: center; padding: 9px 0; border-top: 1px solid var(--line); }
  .row.job { grid-template-columns: 34px minmax(0, 1fr) auto; }
  .row > :global(svg) { color: var(--muted); }
  .kind { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; background: rgba(255, 255, 255, 0.05); color: var(--muted); }
  .k-pdf { color: #e06a6a; }
  .k-word, .k-text { color: #6aa5e0; }
  .k-excel, .k-csv { color: var(--good); }
  .k-slides { color: #e0956a; }
  .k-image { color: #c9a0e8; }
  .who { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .who b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .who .sub { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .to { color: var(--gold); font-weight: 600; }
  .hint { color: var(--gold); }
  .err { color: var(--bad); }
  select { width: 100%; }
  .mv { display: flex; gap: 2px; }
  .icon-btn { width: 30px; height: 30px; border-radius: 8px; border: 0; background: transparent; color: var(--muted); display: grid; place-items: center; cursor: pointer; }
  .icon-btn:hover:not(:disabled) { background: rgba(255, 255, 255, 0.06); color: var(--text); }
  .icon-btn:disabled { opacity: 0.3; cursor: default; }
  .opts { display: flex; flex-wrap: wrap; gap: 14px 28px; padding: 12px 0; border-top: 1px solid var(--line); }
  .opt { display: flex; flex-direction: column; gap: 6px; }
  .seg { display: inline-flex; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; }
  .seg button { padding: 6px 12px; background: transparent; border: 0; color: var(--muted); font-size: 13px; cursor: pointer; }
  .seg button + button { border-left: 1px solid var(--line-2); }
  .seg button.on { background: rgba(227, 194, 112, 0.16); color: var(--gold); }
  .ask { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; padding: 10px 12px; margin-top: 6px; border-radius: 10px; background: rgba(227, 194, 112, 0.08); border: 1px solid rgba(227, 194, 112, 0.3); font-size: 13px; }
  .ask span { flex: 1 1 260px; }
  .go { display: flex; align-items: center; justify-content: space-between; gap: 14px; flex-wrap: wrap; padding-top: 12px; border-top: 1px solid var(--line); }
  .thead { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; flex-wrap: wrap; }
  .thead select { max-width: 340px; width: auto; }
  .pw { display: flex; align-items: center; gap: 4px; width: 100%; }
  .pw input { flex: 1; }
  .tool > input { width: 100%; }
  .tgrid { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 10px; }
  .tool { display: flex; flex-direction: column; gap: 8px; align-items: flex-start; padding: 12px; border-radius: 12px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.02); }
  .tool.wide { grid-column: 1 / -1; }
  .pg { display: flex; align-items: center; gap: 8px; }
  .pg input { width: 200px; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .rot { display: inline-flex; align-items: center; gap: 6px; }
  .jb { display: inline-flex; gap: 6px; }
  .bar { display: block; height: 4px; border-radius: 4px; background: rgba(255, 255, 255, 0.07); overflow: hidden; margin-top: 3px; }
  .bar i { display: block; height: 100%; border-radius: inherit; background: linear-gradient(90deg, var(--teal), var(--gold)); transition: width 0.3s; }
  .job.done .st { color: var(--good); background: rgba(92, 192, 138, 0.12); }
  .job.error .st { color: var(--bad); background: rgba(224, 106, 106, 0.12); }
  .job.running .st { color: var(--teal); }
  .job.cancelled { opacity: 0.6; }
  .foot { line-height: 1.55; }
  .sorter .head { flex-wrap: wrap; }
  .thumbs { display: grid; grid-template-columns: repeat(auto-fill, minmax(128px, 1fr)); gap: 12px; margin-top: 10px; user-select: none; }
  .th { position: relative; display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 8px; border-radius: 12px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); cursor: grab; touch-action: none; }
  .th:hover { border-color: rgba(227, 194, 112, 0.4); }
  .th.held { cursor: grabbing; border-color: var(--gold); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45); transform: scale(1.03); z-index: 2; }
  .thumbs.dragging .th:not(.held) { opacity: 0.85; }
  .th img { width: 100%; height: auto; max-height: 180px; object-fit: contain; border-radius: 4px; background: #fff; pointer-events: none; }
  .no { font-size: 12px; font-weight: 600; }
  .no i { font-style: normal; font-weight: 400; color: var(--muted); }
  .tb { display: flex; gap: 2px; }
  .tb .icon-btn { width: 26px; height: 26px; }
  .link { background: none; border: 0; padding: 0; color: var(--gold); cursor: pointer; font: inherit; text-decoration: underline; }
  @media (max-width: 760px) {
    .row { grid-template-columns: 34px minmax(0, 1fr) auto; }
    .row > :global(svg) { display: none; }
    .row select { grid-column: 2 / 3; }
  }
</style>
