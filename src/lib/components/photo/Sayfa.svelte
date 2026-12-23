<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // A4 Sayfa: taranmış kimlik gibi resimler kâğıda istenildiği gibi yerleştirilir (taşı, büyüt, döndür, kırp) ve
  // tek sayfalık PDF olarak kaydedilir. Resimler bilgisayardan çıkmaz, saklanmaz.
  import { onDestroy } from "svelte";
  import Icon from "../../Icon.svelte";
  import { canvas } from "../../photo/pipeline";
  import { blobToBitmap, pickImages, readBlob, savePdf, sizeText, stem, toBlob } from "../../photo/io";
  import { boy, diz, dpiOku, kartMi, kartOlcegi, KART, kenarBul, kutu, netlestir, pdfYaz, TAM, type Parca } from "../../photo/sayfa";
  import { api } from "../../api";
  import { notify } from "../../toast.svelte";
  import Bilgi from "../Bilgi.svelte";
  import Switch from "../Switch.svelte";
  import Tara from "./Tara.svelte";

  let { acik }: { acik: boolean } = $props();

  let parcalar = $state.raw<Parca[]>([]);
  let sec = $state(0);
  let yatay = $state(false);
  let gri = $state(false);
  let net = $state(false);
  let yazi = $state("");
  let mesgul = $state(false);
  let kayitli = $state("");
  let tarama = $state(false);
  let gecmis = $state.raw<Parca[][]>([]);
  /** Kullanıcı bir şeyi eliyle yerleştirdi: yeni eklenen, var olanları yerinden oynatmaz. */
  let elle = false;
  let no = 0;

  let sw = $state(0);
  let sh = $state(0);
  let kagit = $state<HTMLDivElement>();
  let cizgi = $state<{ x: number | null; y: number | null }>({ x: null, y: null });

  const PW = $derived(yatay ? 297 : 210);
  const PH = $derived(yatay ? 210 : 297);
  /** Kâğıdın bir mm'si ekranda kaç piksel. */
  const olcek = $derived(Math.max(0.5, Math.min((sw - 56) / PW, (sh - 56) / PH)));
  const secili = $derived(parcalar.find((p) => p.id === sec) ?? null);
  const egim = $derived(secili ? Math.round((secili.rot - Math.round(secili.rot / 90) * 90) * 10) / 10 : 0);

  /** Resmin kâğıttaki boyuna göre çözünürlüğü; baskı için yetersizse sayı, yeterliyse 0. */
  const dusuk = $derived(secili && 25.4 / secili.k < 220 ? Math.round(25.4 / secili.k) : 0);

  function anla() {
    gecmis = [...gecmis.slice(-49), parcalar];
    kayitli = "";
  }
  function geriAl() {
    const son = gecmis.at(-1);
    if (!son) return;
    parcalar = son;
    gecmis = gecmis.slice(0, -1);
    kayitli = "";
  }
  const degis = (id: number, d: Partial<Parca>) => (parcalar = parcalar.map((p) => (p.id === id ? { ...p, ...d } : p)));
  /** Seçili resme tek adımlık iş. */
  function isle(d: (p: Parca) => Partial<Parca>) {
    if (!secili) return;
    anla();
    degis(secili.id, d(secili));
  }

  function kenarlar(b: ImageBitmap, dpi: number | null = null) {
    const s = Math.min(1, 500 / Math.max(b.width, b.height));
    const c = canvas(b.width * s, b.height * s);
    const x = c.getContext("2d", { willReadFrequently: true })!;
    x.fillStyle = "#fff";
    x.fillRect(0, 0, c.width, c.height);
    x.drawImage(b, 0, 0, c.width, c.height);
    return kenarBul(x.getImageData(0, 0, c.width, c.height), dpi ? 25.4 / dpi / s : 0);
  }

  async function ekle(l: { blob: Blob; ad: string }[], sessiz = false) {
    const yeni: Parca[] = [];
    let kirpilan = 0;
    for (const { blob, ad } of l) {
      try {
        const bmp = await blobToBitmap(blob);
        const dpi = dpiOku(new Uint8Array(await blob.slice(0, 65536).arrayBuffer()));
        const bulunan = kenarlar(bmp, dpi);
        const p: Parca = { id: ++no, ad, bmp, k: dpi ? 25.4 / dpi : 90 / bmp.width, kirp: bulunan ?? TAM, x: PW / 2, y: PH / 2, rot: 0 };
        if (bulunan) kirpilan++;
        const { w, h } = boy(p);
        // Kart biçimindeyse gerçek kimlik boyu; değilse taramadaki boyu, o da yoksa 9 cm. Kâğıttan taşmaz.
        if (kartMi(w, h)) {
          p.k = kartOlcegi(p);
          // Kimlikte yazılar minik: fotokopi gibi netleştirme kendiliğinden açılır.
          net = true;
        }
        else if (!dpi && bulunan) p.k *= 90 / w;
        const b = kutu(p);
        p.k *= Math.min(1, (PW - 24) / b.w, (PH - 24) / b.h);
        yeni.push(p);
      } catch (e) {
        notify(`${ad} açılamadı: ${e}`, "info");
      }
    }
    if (!yeni.length) return;
    anla();
    parcalar = elle ? [...parcalar, ...yeni] : diz([...parcalar, ...yeni], "yan", PW, PH);
    sec = yeni[0].id;
    if (kirpilan && !sessiz) notify(kirpilan === 1 ? "Taramanın boş kenarları kırpıldı" : `${kirpilan} taramanın boş kenarları kırpıldı`, "check");
  }

  export async function yollarEkle(yollar: string[]) {
    mesgul = true;
    const l: { blob: Blob; ad: string }[] = [];
    for (const y of yollar) {
      try {
        l.push({ blob: await readBlob(y), ad: stem(y) });
      } catch (e) {
        notify(`${stem(y)} açılamadı: ${e}`, "info");
      }
    }
    await ekle(l);
    mesgul = false;
  }
  export const yapistir = (b: Blob) => ekle([{ blob: b, ad: "yapıştırılan" }]);

  /** Tarayıcıdan gelen resim. Kimlik aranırken bulunamazsa sayfaya konmaz. */
  async function tarandi(blob: Blob, ad: string, kimlik: boolean) {
    if (kimlik) {
      const bmp = await blobToBitmap(blob);
      const r = kenarlar(bmp, dpiOku(new Uint8Array(await blob.slice(0, 64).arrayBuffer())));
      const var_ = !!r && kartMi((r.x1 - r.x0) * bmp.width, (r.y1 - r.y0) * bmp.height);
      bmp.close();
      if (!var_) return false;
    }
    if (kimlik) {
      await ekle([{ blob, ad }], true);
      return true;
    }
    // A4 belge: kırpılmadan kâğıdın tamamına oturur.
    const bmp = await blobToBitmap(blob);
    anla();
    const p: Parca = { id: ++no, ad, bmp, k: Math.min(PW / bmp.width, PH / bmp.height), kirp: TAM, x: PW / 2, y: PH / 2, rot: 0 };
    parcalar = [...parcalar, p];
    sec = p.id;
    elle = true;
    return true;
  }

  async function resimSec() {
    const y = await pickImages(true);
    if (y.length) await yollarEkle(y);
  }

  function dizil(yon: "yan" | "alt") {
    anla();
    parcalar = diz(parcalar, yon, PW, PH);
    elle = false;
  }
  function yonDegis(v: boolean) {
    if (v === yatay) return;
    yatay = v;
    kayitli = "";
    parcalar = parcalar.map((p) => ({ ...p, x: Math.min(p.x, PW - 5), y: Math.min(p.y, PH - 5) }));
    if (!elle) parcalar = diz(parcalar, "yan", PW, PH);
  }
  const cevir = (d: number) => isle((p) => ({ rot: (((p.rot + d) % 360) + 360) % 360 }));
  function sigdir() {
    isle((p) => {
      const b = kutu(p);
      return { k: p.k * Math.min((PW - 20) / b.w, (PH - 20) / b.h), x: PW / 2, y: PH / 2 };
    });
    elle = true;
  }
  function genislik(cm: number) {
    if (!(cm >= 0.5 && cm <= 40)) return;
    isle((p) => ({ k: (p.k * cm * 10) / boy(p).w }));
  }
  function kirpma() {
    if (!secili) return;
    if (secili.kirp !== TAM) return isle(() => ({ kirp: TAM }));
    const b = kenarlar(secili.bmp);
    if (b) isle(() => ({ kirp: b }));
    else notify("Atılacak boş kenar bulunamadı; kenardaki tutamaçlardan elle kırpabilirsin.", "info");
  }
  function sil() {
    if (!secili) return;
    anla();
    parcalar = parcalar.filter((p) => p.id !== sec);
    sec = parcalar.at(-1)?.id ?? 0;
    if (!parcalar.length) elle = false;
  }

  // ——— Çizim ———
  /** Resmin görünen bölgesi: gri tonlama ve üstüne yazıyla. Yazı, resim nasıl dönerse dönsün kâğıda göre düz okunur. */
  function boya(c: HTMLCanvasElement, p: Parca, W: number, H: number, griMi: boolean, netMi: boolean, metin: string) {
    c.width = Math.max(1, Math.round(W));
    c.height = Math.max(1, Math.round(H));
    const x = c.getContext("2d")!;
    x.imageSmoothingQuality = "high";
    x.fillStyle = "#fff";
    x.fillRect(0, 0, c.width, c.height);
    if (griMi) x.filter = "grayscale(1)";
    const { kirp: r, bmp } = p;
    x.drawImage(bmp, r.x0 * bmp.width, r.y0 * bmp.height, (r.x1 - r.x0) * bmp.width, (r.y1 - r.y0) * bmp.height, 0, 0, c.width, c.height);
    x.filter = "none";
    if (netMi) {
      const v = x.getImageData(0, 0, c.width, c.height);
      netlestir(v, (c.width / boy(p).w) * 0.2);
      x.putImageData(v, 0, 0);
    }
    if (!metin.trim()) return;
    const mm = c.width / boy(p).w;
    x.translate(c.width / 2, c.height / 2);
    x.rotate(((-p.rot - 24) * Math.PI) / 180);
    x.font = `600 ${3.6 * mm}px Inter, sans-serif`;
    x.textAlign = "center";
    x.textBaseline = "middle";
    x.lineWidth = 0.5 * mm;
    x.strokeStyle = "rgba(255,255,255,.45)";
    x.fillStyle = griMi ? "rgba(40,40,40,.5)" : "rgba(150,20,20,.5)";
    const capraz = Math.hypot(c.width, c.height) / 2;
    const adim = x.measureText(metin).width + 12 * mm;
    for (let s = 0, y = -Math.floor(capraz / (15 * mm)) * 15 * mm; y <= capraz; y += 15 * mm, s++)
      for (let t = -Math.ceil(capraz / adim) * adim + (s % 2 ? adim / 2 : 0); t <= capraz + adim; t += adim) {
        x.strokeText(metin, t, y);
        x.fillText(metin, t, y);
      }
  }

  type Onizle = [Parca, boolean, boolean, string];
  function onizle(c: HTMLCanvasElement, ilk: Onizle) {
    let son: Onizle | null = null;
    const ciz = (y: Onizle) => {
      const [p, g, n, m] = y;
      // Yalnız taşınınca ya da büyütülünce yeniden çizmek gerekmez.
      if (son && son[1] === g && son[2] === n && son[3] === m && son[0].kirp === p.kirp && son[0].bmp === p.bmp && (!m.trim() || (son[0].rot === p.rot && son[0].k === p.k))) return;
      son = y;
      const w = (p.kirp.x1 - p.kirp.x0) * p.bmp.width;
      const h = (p.kirp.y1 - p.kirp.y0) * p.bmp.height;
      const s = Math.min(1, 1100 / Math.max(w, h));
      boya(c, p, w * s, h * s, g, n, m);
    };
    ciz(ilk);
    return { update: ciz };
  }

  // ——— Fare ———
  type Tutus = "tasi" | "dondur" | { kose: [number, number] } | { kenar: [number, number] };
  let tut: { tur: Tutus; p: Parca; mx: number; my: number; oynadi: boolean } | null = null;
  const KOSELER: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
  const KENARLAR: [number, number][] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

  const mm = (e: PointerEvent) => {
    const b = kagit!.getBoundingClientRect();
    return { x: (e.clientX - b.left) / olcek, y: (e.clientY - b.top) / olcek };
  };
  const don = (x: number, y: number, derece: number) => {
    const a = (derece * Math.PI) / 180;
    return { x: x * Math.cos(a) - y * Math.sin(a), y: x * Math.sin(a) + y * Math.cos(a) };
  };

  function bas(e: PointerEvent, p: Parca, tur: Tutus) {
    if (e.button) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    (document.activeElement as HTMLElement | null)?.blur?.();
    sec = p.id;
    const m = mm(e);
    tut = { tur, p, mx: m.x, my: m.y, oynadi: false };
  }

  function oynat(e: PointerEvent) {
    if (!tut) return;
    const m = mm(e);
    const dx = m.x - tut.mx;
    const dy = m.y - tut.my;
    if (!tut.oynadi) {
      if (Math.hypot(dx, dy) * olcek < 3) return;
      tut.oynadi = true;
      elle = true;
      anla();
    }
    const { p, tur } = tut;
    const { w, h } = boy(p);
    if (tur === "tasi") {
      let x = Math.max(0, Math.min(PW, p.x + dx));
      let y = Math.max(0, Math.min(PH, p.y + dy));
      cizgi = { x: null, y: null };
      // Kâğıdın ortasına ve öbür resimlerin hizasına yapışır (Alt basılıyken yapışmaz).
      if (!e.altKey) {
        const o = parcalar.filter((q) => q.id !== p.id);
        const yak = (v: number, l: number[]) => l.find((h) => Math.abs(h - v) < 5 / olcek);
        const hx = yak(x, [PW / 2, ...o.map((q) => q.x)]);
        const hy = yak(y, [...o.map((q) => q.y), PH / 2]);
        if (hx !== undefined) x = hx;
        if (hy !== undefined) y = hy;
        cizgi = { x: hx ?? null, y: hy ?? null };
      }
      degis(p.id, { x, y });
    } else if (tur === "dondur") {
      let r = (Math.atan2(m.y - p.y, m.x - p.x) * 180) / Math.PI + 90;
      const dik = Math.round(r / 90) * 90;
      if (Math.abs(r - dik) < 3 && !e.altKey) r = dik;
      degis(p.id, { rot: ((Math.round(r * 10) / 10) % 360 + 360) % 360 });
    } else if ("kose" in tur) {
      // Karşı köşe yerinde kalır, oran bozulmaz.
      const [sx, sy] = tur.kose;
      const v = don(sx * w, sy * h, p.rot);
      const ax = p.x - v.x / 2;
      const ay = p.y - v.y / 2;
      const f = Math.max(8 / Math.max(w, h), Math.min(420 / Math.max(w, h), ((v.x + dx) * v.x + (v.y + dy) * v.y) / (v.x * v.x + v.y * v.y)));
      degis(p.id, { k: p.k * f, x: ax + (v.x * f) / 2, y: ay + (v.y * f) / 2 });
    } else {
      // Kenar tutamacı kırpar: öbür kenar yerinde kalır.
      const [sx, sy] = tur.kenar;
      const l = don(dx, dy, -p.rot);
      const r = { ...p.kirp };
      const tam = sx ? p.bmp.width * p.k : p.bmp.height * p.k;
      const ist = (sx ? l.x : l.y) / tam;
      const [az, cok] = sx ? (["x0", "x1"] as const) : (["y0", "y1"] as const);
      const en = 0.03;
      let kay: number;
      if ((sx || sy) > 0) {
        r[cok] = Math.max(r[az] + en, Math.min(1, r[cok] + ist));
        kay = r[cok] - p.kirp[cok];
      } else {
        r[az] = Math.min(r[cok] - en, Math.max(0, r[az] + ist));
        kay = r[az] - p.kirp[az];
      }
      const c = don(sx ? (kay * tam) / 2 : 0, sx ? 0 : (kay * tam) / 2, p.rot);
      degis(p.id, { kirp: r, x: p.x + c.x, y: p.y + c.y });
    }
  }
  function birak() {
    tut = null;
    cizgi = { x: null, y: null };
  }

  function tus(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (!acik || tarama || (t.tagName === "INPUT" && (t as HTMLInputElement).type !== "range") || t.tagName === "TEXTAREA") return;
    if (e.ctrlKey && e.key.toLowerCase() === "z") {
      e.preventDefault();
      return geriAl();
    }
    if (!secili || t.tagName === "INPUT") return;
    const ok: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    if (e.key === "Delete") sil();
    else if (e.key === "Escape") sec = 0;
    else if (ok[e.key]) {
      e.preventDefault();
      const d = e.shiftKey ? 5 : 1;
      elle = true;
      isle((p) => ({ x: p.x + ok[e.key][0] * d, y: p.y + ok[e.key][1] * d }));
    }
  }

  // ——— Kaydetme ———
  async function kaydet() {
    if (!parcalar.length) return;
    mesgul = true;
    try {
      const l = [];
      for (const p of parcalar) {
        const { w, h } = boy(p);
        // Baskıda 600 nokta/inçten fazlası görünmez. Düşük taramayı yazıcı kaba büyütmesin diye 300'e burada çıkarılır.
        const px = Math.min(Math.max((p.kirp.x1 - p.kirp.x0) * p.bmp.width, (w / 25.4) * 300), (w / 25.4) * 600, 9000);
        const c = canvas(1, 1);
        boya(c, p, px, (px * h) / w, gri, net, yazi);
        l.push({ jpeg: new Uint8Array(await (await toBlob(c, "jpg", 0.95)).arrayBuffer()), px: c.width, py: c.height, x: p.x, y: p.y, w, h, rot: p.rot });
      }
      const pdf = new Blob([pdfYaz(l, PW, PH) as BlobPart], { type: "application/pdf" });
      const yol = await savePdf(pdf, "sayfa.pdf");
      if (yol) {
        kayitli = yol;
        notify(`PDF kaydedildi · ${sizeText(pdf.size)}`, "check");
      }
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = false;
    }
  }
  const pdfAc = (goster: boolean) => api.photoPdfAc(kayitli, goster).catch((e) => notify(String(e), "info"));

  onDestroy(() => parcalar.forEach((p) => p.bmp.close()));
</script>

<svelte:window onkeydown={tus} />

<div class="col">
  <div class="top">
    <div class="acts">
      <button class="btn sm" class:ghost={parcalar.length > 0} onclick={resimSec} disabled={mesgul}><Icon name="plus" size={13} />Resim ekle</button>
      <button class="btn ghost sm" onclick={() => (tarama = true)} disabled={mesgul}><Icon name="printer" size={13} />Tara</button>
      <button class="btn ghost sm" onclick={geriAl} disabled={!gecmis.length} title="Ctrl + Z"><Icon name="undo" size={13} />Geri al</button>
    </div>
    <div class="acts">
      {#if kayitli}
        <button class="btn ghost sm" onclick={() => pdfAc(false)}><Icon name="book" size={13} />PDF'i aç</button>
        <button class="btn ghost sm" onclick={() => pdfAc(true)}><Icon name="folder" size={13} />Klasörde göster</button>
      {/if}
      <button class="btn sm" onclick={kaydet} disabled={mesgul || !parcalar.length}><Icon name="download" size={13} />PDF kaydet</button>
    </div>
  </div>

  <div class="body">
    <aside class="side">
      <h4>Diziliş</h4>
      <div class="chips">
        <button class="cb" onclick={() => dizil("yan")} disabled={!parcalar.length}>Yan yana</button>
        <button class="cb" onclick={() => dizil("alt")} disabled={!parcalar.length}>Alt alta</button>
      </div>
      <h4>Kâğıt (A4)</h4>
      <div class="chips">
        <button class="cb" class:on={!yatay} aria-pressed={!yatay} onclick={() => yonDegis(false)}>Dikey</button>
        <button class="cb" class:on={yatay} aria-pressed={yatay} onclick={() => yonDegis(true)}>Yatay</button>
      </div>
      <label class="tg"><Switch label="Siyah beyaz" checked={gri} onchange={(v) => { gri = v; kayitli = ""; }} />Siyah beyaz</label>
      <label class="tg"><Switch label="Netleştir" checked={net} onchange={(v) => { net = v; kayitli = ""; }} />Netleştir<Bilgi>Fotokopi gibi: gri zemin beyaza çekilir, yazılar koyulaşır. Sıradan fotoğrafta kapat.</Bilgi></label>
      <label class="al">
        <span>Üstüne yazı<Bilgi>Resimlerin üstüne soluk ve çapraz yazılır. Kimlik kopyana ne için verdiğini yazarsan başka işte kullanılması zorlaşır.</Bilgi></span>
        <input bind:value={yazi} oninput={() => (kayitli = "")} maxlength="60" placeholder="Örn. Yalnız ev kiralama için" />
      </label>

      {#if secili}
        <hr />
        <h4 class="ad" title={secili.ad}>{secili.ad}</h4>
        <div class="chips">
          <button class="cb" onclick={() => cevir(180)}><Icon name="refresh" size={13} />Ters çevir</button>
          <button class="cb" onclick={() => cevir(-90)}><Icon name="undo" size={13} />Sola</button>
          <button class="cb" onclick={() => cevir(90)}><Icon name="redo" size={13} />Sağa</button>
        </div>
        <label class="al">
          <span>Eğriliği düzelt <b>{egim.toFixed(1).replace(".", ",")}°</b></span>
          <input type="range" min="-15" max="15" step="0.1" value={egim} onpointerdown={anla} oninput={(e) => { const p = secili!; degis(p.id, { rot: Math.round(p.rot / 90) * 90 + +e.currentTarget.value }); kayitli = ""; }} />
        </label>
        <div class="chips">
          <button class="cb" title="{KART.w / 10} × {KART.h / 10} cm" onclick={() => isle((p) => ({ k: kartOlcegi(p) }))}>Gerçek kimlik boyu</button>
          <button class="cb" onclick={sigdir}>Sayfaya sığdır</button>
        </div>
        <label class="al yan"><span>Genişlik (cm)</span><input type="number" min="0.5" max="40" step="0.1" value={(boy(secili).w / 10).toFixed(1)} onchange={(e) => genislik(+e.currentTarget.value)} /></label>
        {#if dusuk}<p class="uy">Tarama kalitesi düşük ({dusuk} dpi), baskıda bulanık çıkar.<Bilgi>En kolayı üstteki "Tara": kaliteyi uygulama seçer. Kendi programınla tarıyorsan 300 ya da 600 dpi seç; düşük taramadan net yazı çıkarılamaz.</Bilgi></p>{/if}
        <div class="chips">
          <button class="cb" onclick={kirpma}><Icon name="shrink" size={13} />{secili.kirp === TAM ? "Boş kenarları kırp" : "Kırpmayı kaldır"}</button>
          <button class="cb sil" onclick={sil}><Icon name="trash" size={13} />Çıkar</button>
        </div>
      {/if}
    </aside>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="stage" bind:clientWidth={sw} bind:clientHeight={sh} onpointerdown={() => (sec = 0)}>
      <div class="kagit" bind:this={kagit} style:width="{PW * olcek}px" style:height="{PH * olcek}px">
        <div class="ic">
          {#each parcalar as p (p.id)}
            {@const b = boy(p)}
            <canvas
              class="resim"
              use:onizle={[p, gri, net, yazi]}
              style:left="{p.x * olcek}px" style:top="{p.y * olcek}px" style:width="{b.w * olcek}px" style:height="{b.h * olcek}px"
              style:transform="translate(-50%, -50%) rotate({p.rot}deg)"
              onpointerdown={(e) => bas(e, p, "tasi")} onpointermove={oynat} onpointerup={birak} onpointercancel={birak}
            ></canvas>
          {/each}
          {#if cizgi.x !== null}<i class="kl dik" style:left="{cizgi.x * olcek}px"></i>{/if}
          {#if cizgi.y !== null}<i class="kl" style:top="{cizgi.y * olcek}px"></i>{/if}
        </div>
        {#if secili}
          {@const p = secili}
          {@const b = boy(p)}
          <div class="cerceve" style:left="{p.x * olcek}px" style:top="{p.y * olcek}px" style:width="{b.w * olcek}px" style:height="{b.h * olcek}px" style:transform="translate(-50%, -50%) rotate({p.rot}deg)">
            {#each KENARLAR as [x, y] (`${x}${y}`)}
              <span class="kn" class:dik={x !== 0} title="Kırp" style:left="{50 + x * 50}%" style:top="{50 + y * 50}%" onpointerdown={(e) => bas(e, p, { kenar: [x, y] })} onpointermove={oynat} onpointerup={birak} onpointercancel={birak}></span>
            {/each}
            {#each KOSELER as [x, y] (`${x}${y}`)}
              <span class="ks" title="Büyüt, küçült" style:left="{50 + x * 50}%" style:top="{50 + y * 50}%" onpointerdown={(e) => bas(e, p, { kose: [x, y] })} onpointermove={oynat} onpointerup={birak} onpointercancel={birak}></span>
            {/each}
            <span class="dn" title="Döndür" onpointerdown={(e) => bas(e, p, "dondur")} onpointermove={oynat} onpointerup={birak} onpointercancel={birak}><Icon name="refresh" size={13} /></span>
          </div>
        {/if}
        {#if !parcalar.length}
          <div class="bos">
            <Icon name="image" size={34} />
            <b>Resimleri buraya bırak</b>
            <span>Kimliğin önü ve arkası, belge, fotoğraf. Ctrl + V de olur.</span>
            <div class="iki">
              <button class="btn" onclick={resimSec} disabled={mesgul}><Icon name="plus" size={15} />Resim seç</button>
              <button class="btn" onclick={() => (tarama = true)} disabled={mesgul}><Icon name="printer" size={15} />Tarayıcıdan al</button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
  <p class="hint">Resmi sürükleyerek taşı, köşesinden büyüt, kenarından kırp, üstündeki yuvarlaktan döndür.<Bilgi>Ok tuşları 1 mm kaydırır (Shift ile 5 mm). Resimler hizaya gelince kendiliğinden yapışır; Alt basılıyken yapışmaz. Yazdırırken "Gerçek boyut" ya da "%100" seçersen kimlik kâğıtta gerçek boyunda çıkar.</Bilgi></p>
</div>

{#if tarama}<Tara ekle={tarandi} kapat={() => (tarama = false)} />{/if}

<style>
  .col { display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .acts, .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .body { display: grid; grid-template-columns: 290px minmax(0, 1fr); gap: 10px; height: calc(100vh - 345px); min-height: 480px; }
  .side { overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 14px; border-radius: 14px; border: 1px solid var(--line); background: rgba(34, 37, 42, 0.72); }
  h4 { margin: 2px 0 0; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold); font-weight: 600; }
  .ad { letter-spacing: 0; text-transform: none; font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: none; }
  hr { width: 100%; margin: 4px 0; border: 0; border-top: 1px solid var(--line); }
  .cb { display: inline-flex; align-items: center; gap: 5px; padding: 7px 11px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); font-size: 13px; cursor: pointer; }
  .cb:hover:not(:disabled) { border-color: var(--gold-dim); }
  .cb.on { border-color: var(--gold); color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .cb:disabled { opacity: 0.45; cursor: default; }
  .cb.sil:hover { border-color: var(--bad); color: var(--bad); }
  .tg { display: flex; align-items: center; gap: 10px; font-size: 13px; cursor: pointer; }
  .al { display: flex; flex-direction: column; gap: 5px; font-size: 13px; color: var(--muted); }
  .al b { color: var(--text); }
  .al input:not([type="range"]) { width: 100%; padding: 8px 10px; border-radius: 9px; border: 1px solid var(--line-2); background: var(--night-2); color: var(--text); font-size: 13px; }
  .al input[type="range"] { width: 100%; accent-color: var(--gold); }
  .al.yan { flex-direction: row; align-items: center; justify-content: space-between; }
  .al.yan input { width: 86px; }
  .uy { margin: 0; font-size: 12.5px; line-height: 1.5; color: var(--gold); }
  .stage { position: relative; min-width: 0; min-height: 0; display: grid; place-items: center; border-radius: 14px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.25); overflow: hidden; user-select: none; }
  .kagit { position: relative; background: #fff; box-shadow: 0 14px 40px rgba(0, 0, 0, 0.5); }
  .ic { position: absolute; inset: 0; overflow: hidden; }
  .resim { position: absolute; display: block; touch-action: none; cursor: grab; }
  .resim:active { cursor: grabbing; }
  .cerceve { position: absolute; outline: 2px solid #b8923a; pointer-events: none; }
  .cerceve span { position: absolute; pointer-events: auto; touch-action: none; transform: translate(-50%, -50%); }
  .ks { width: 14px; height: 14px; border-radius: 50%; background: #fff; border: 2px solid #b8923a; cursor: nwse-resize; }
  .kn { width: 26px; height: 8px; border-radius: 4px; background: #b8923a; border: 1px solid #fff; cursor: ns-resize; }
  .kn.dik { width: 8px; height: 26px; cursor: ew-resize; }
  .dn { left: 50%; top: -26px; width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; background: var(--gold); color: #1b1d21; border: 1px solid #fff; cursor: grab; }
  .kl { position: absolute; left: 0; right: 0; height: 0; border-top: 1px dashed #35a0a2; pointer-events: none; }
  .kl.dik { left: auto; right: auto; top: 0; bottom: 0; width: 0; height: auto; border-top: 0; border-left: 1px dashed #35a0a2; }
  .bos { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; padding: 24px; text-align: center; color: #5b6068; font-size: 13.5px; }
  .bos b { color: #1b1d21; font: 700 18px var(--f-display); }
  .iki { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; margin-top: 8px; }
  .hint { margin: 0; font-size: 12.5px; color: var(--muted); line-height: 1.5; }
  @media (max-width: 900px) { .body { grid-template-columns: 230px minmax(0, 1fr); } }
</style>
