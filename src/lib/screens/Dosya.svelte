<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Tek dosya ekranı: dosya bırakılır, türüne göre yapılabilecekler çıkar; seçilen iş doğru araçta açılır.
  import { onMount } from "svelte";
  import { inTauri } from "../api";
  import { handOff, type Handoff } from "../handoff";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { notify } from "../toast.svelte";

  let { onnavigate }: { onnavigate: (id: string) => void } = $props();

  type Tur = "video" | "ses" | "resim" | "pdf" | "belge";
  const UZANTI: Record<Tur, string[]> = {
    video: ["mp4", "mkv", "webm", "mov", "avi", "m4v", "ts", "wmv", "flv", "mpg", "mpeg"],
    ses: ["mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "wma"],
    resim: ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico", "avif"],
    pdf: ["pdf"],
    belge: ["docx", "doc", "odt", "rtf", "xlsx", "xls", "ods", "csv", "pptx", "ppt", "odp", "md", "txt", "html", "htm"],
  };
  const AD: Record<Tur, [string, IconName]> = { video: ["Video", "film"], ses: ["Ses", "headphones"], resim: ["Fotoğraf", "image"], pdf: ["PDF", "book"], belge: ["Belge", "note"] };
  /** ad, simge, ekran, araç, hedef biçim, birden çok dosya olur mu */
  type Is = [string, IconName, string, Handoff["to"], string?, boolean?];
  const ISLER: Record<Tur, Is[]> = {
    video: [["MP3 yap (sesini al)", "headphones", "convert", "convert", "mp3", true], ["GIF yap", "image", "convert", "convert", "gif", true], ["Başka biçime çevir ya da küçült", "convert", "convert", "convert", undefined, true], ["Sesini düzenle", "wave", "ses", "audio"], ["Sticker yap", "sparkle", "photo", "sticker"]],
    ses: [["Kes, yükselt, düzenle", "wave", "ses", "audio"], ["MP3 yap", "headphones", "convert", "convert", "mp3", true], ["Başka biçime çevir", "convert", "convert", "convert", undefined, true]],
    resim: [["Kırp, düzelt, yazı ekle", "edit", "photo", "edit"], ["Arka planı sil, sticker yap", "sparkle", "photo", "sticker"], ["A4'e yerleştir, PDF yap (kimlik fotokopisi)", "book", "photo", "sayfa", undefined, true], ["Kolaj yap", "grid", "photo", "collage", undefined, true], ["Başka biçime çevir", "convert", "convert", "convert", undefined, true], ["Her birini ayrı sayfa yap (PDF)", "book", "belge", "belge", "pdf", true]],
    pdf: [["Word'e çevir", "note", "belge", "belge", "docx", true], ["Excel'e çevir", "grid", "belge", "belge", "xlsx", true], ["Birleştir, böl, sayfaları sırala", "copy", "belge", "belge", undefined, true], ["Resme çevir", "image", "belge", "belge", "png", true]],
    belge: [["PDF yap", "book", "belge", "belge", "pdf", true], ["Başka biçime çevir", "convert", "belge", "belge", undefined, true]],
  };
  const TURLER = Object.keys(AD) as Tur[];

  let yollar = $state<string[]>([]);
  let elle = $state<Tur>("video");
  let ustte = $state(false);
  const turu = (p: string): Tur | null => {
    const u = p.split(".").pop()?.toLowerCase() ?? "";
    return TURLER.find((t) => UZANTI[t].includes(u)) ?? null;
  };
  const adi = (p: string) => p.split(/[\\/]/).pop() ?? p;
  const tur = $derived(yollar.length ? turu(yollar[0])! : elle);
  const isler = $derived(ISLER[tur].filter((x) => yollar.length < 2 || x[5]));

  function al(ps: string[]) {
    const bilinen = ps.filter(turu);
    if (!bilinen.length) return notify("Bu dosya türünü tanımıyorum: video, ses, fotoğraf, PDF ya da belge bırak.", "info");
    // Karışık bırakılırsa ilk türdekiler alınır.
    const t = turu(bilinen[0]);
    yollar = bilinen.filter((p) => turu(p) === t);
    if (yollar.length < ps.length) notify(`${yollar.length} ${AD[t!][0].toLocaleLowerCase("tr")} alındı; ötekiler farklı türde`, "info");
  }
  async function sec() {
    if (!inTauri) return al([`C:\\Users\\Sen\\Belgeler\\ornek.${UZANTI[elle][0]}`]);
    const { open } = await import("@tauri-apps/plugin-dialog");
    const p = await open({ multiple: true, directory: false, title: "Dosya seç" });
    if (p) al(Array.isArray(p) ? p : [p]);
  }
  function yap([, , ekran, to, hedef]: Is) {
    if (yollar.length) handOff({ to, path: yollar[0], paths: yollar, target: hedef });
    onnavigate(!yollar.length && (to === "sticker" || to === "collage" || to === "sayfa") ? `photo:${to}` : ekran);
  }

  onMount(() => {
    let off: (() => void) | undefined;
    let bitti = false;
    if (inTauri) {
      void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const t = e.payload.type;
            if (t === "enter" || t === "over") ustte = true;
            else {
              ustte = false;
              if (t === "drop") al(e.payload.paths);
            }
          })
          .then((u) => (bitti ? u() : (off = u))),
      );
    }
    return () => {
      bitti = true;
      off?.();
    };
  });
</script>

<div class="dosya">
  <section class="birak" class:ustte class:dolu={yollar.length > 0}>
    {#if yollar.length}
      <span class="im"><Icon name={AD[tur][1]} size={26} /></span>
      <div class="tx"><b>{yollar.length === 1 ? adi(yollar[0]) : `${yollar.length} dosya`}</b><span class="sub">{AD[tur][0]}{yollar.length > 1 ? ` · ${yollar.slice(0, 3).map(adi).join(", ")}${yollar.length > 3 ? "…" : ""}` : ""}</span></div>
      <button class="btn ghost" onclick={() => (yollar = [])}>Vazgeç</button>
      <button class="btn ghost" onclick={sec}>Başka dosya</button>
    {:else}
      <span class="im"><Icon name="folder" size={34} /></span>
      <h2>{ustte ? "Bırak" : "Dosyayı buraya bırak"}</h2>
      <p class="sub">Video, ses, fotoğraf, PDF ya da belge. Ne yapılabileceğini göstereyim.</p>
      <button class="btn" onclick={sec}><Icon name="folder" size={16} />Dosya seç</button>
    {/if}
  </section>

  {#if !yollar.length}
    <div class="turler" role="group" aria-label="Dosya türü">
      {#each TURLER as t (t)}<button class="tur" aria-pressed={t === elle} onclick={() => (elle = t)}><Icon name={AD[t][1]} size={18} />{AD[t][0]}</button>{/each}
    </div>
  {/if}
  <h3>{yollar.length ? "Ne yapalım?" : `${AD[tur][0]} ile yapılabilecekler`}</h3>
  <div class="isler">
    {#each isler as x (x[0])}
      <button class="is" onclick={() => yap(x)}><span class="ic"><Icon name={x[1]} size={20} /></span><b>{x[0]}</b><Icon name="chevr" size={16} /></button>
    {/each}
  </div>
</div>

<style>
  .dosya { max-width: 900px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
  .birak { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 42px 24px; text-align: center; border: 2px dashed var(--gold-dim); border-radius: 18px; background: radial-gradient(circle at 50% 0, rgba(227, 194, 112, 0.09), rgba(23, 26, 30, 0.8) 70%); transition: border-color 0.15s, background 0.15s; }
  .birak.ustte { border-color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .birak.dolu { flex-direction: row; text-align: left; padding: 18px 20px; border-style: solid; flex-wrap: wrap; }
  .birak h2 { margin: 4px 0 0; font: 700 21px var(--f-display); }
  .birak p { margin: 0 0 8px; }
  .im { color: var(--gold); display: grid; }
  .tx { flex: 1; min-width: 180px; display: flex; flex-direction: column; }
  .tx b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .turler { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; }
  .tur { display: inline-flex; align-items: center; gap: 8px; padding: 9px 15px; border-radius: 999px; border: 1px solid var(--line-2); background: var(--night-2); color: var(--muted); font-weight: 600; }
  .tur:hover { color: var(--text); }
  .tur[aria-pressed="true"] { border-color: var(--gold); color: var(--gold-glow); }
  h3 { margin: 4px 0 -4px; font: 700 16px var(--f-display); }
  .isler { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr)); gap: 10px; }
  .is { display: flex; align-items: center; gap: 12px; padding: 14px 14px; border-radius: 14px; border: 1px solid var(--line); background: var(--night-2); color: var(--text); text-align: left; transition: border-color 0.15s, transform 0.15s; }
  .is:hover { border-color: var(--gold-dim); transform: translateY(-1px); }
  .is b { flex: 1; font-weight: 600; }
  .ic { color: var(--gold); display: grid; }
</style>
