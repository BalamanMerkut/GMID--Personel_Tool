<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import Sekmeler from "../components/Sekmeler.svelte";
  // Fotoğraf: Düzenle (tek fotoğraf), Kolaj, A4 Sayfa (PDF) ve Sticker. Pencereye bırakılan dosyalar açık olan bölüme gider;
  // Ctrl+V ile panodaki resim düzenleyicide açılır; Kolaj'dayken seçili (ya da ilk boş) kutuya girer.
  import { onMount, tick, untrack } from "svelte";
  import { inTauri } from "../api";
  import Editor from "../components/photo/Editor.svelte";
  import Collage from "../components/photo/Collage.svelte";
  import Sayfa from "../components/photo/Sayfa.svelte";
  import Sticker from "../components/photo/Sticker.svelte";
  import { blobToBitmap, isImage } from "../photo/io";
  import { notify } from "../toast.svelte";
  import { focus, takeFocus } from "../focus.svelte";
  import { takeHandoff } from "../handoff";

  let mode = $state<"edit" | "collage" | "sayfa" | "sticker">("edit");
  let sticker = $state<ReturnType<typeof Sticker>>();
  let editor = $state<ReturnType<typeof Editor>>();
  let collage = $state<ReturnType<typeof Collage>>();
  let sayfa = $state<ReturnType<typeof Sayfa>>();

  function openInEditor(b: ImageBitmap, name: string) {
    mode = "edit";
    queueMicrotask(() => editor?.openBitmap(b, name));
  }

  async function paste(e: ClipboardEvent) {
    const t = e.target as HTMLElement;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA")) return;
    const file = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
    if (!file) return;
    e.preventDefault();
    if (mode === "sayfa") return void sayfa?.yapistir(file);
    try {
      const b = await blobToBitmap(file);
      if (mode === "collage") collage?.paste(b);
      else if (mode === "sticker") void sticker?.openBitmap(b, "yapistirilan");
      else openInEditor(b, "yapistirilan");
    } catch (err) {
      notify(`Yapıştırılamadı: ${err}`, "info");
    }
  }

  // Aramadan "arka planı sil" ya da "kolaj" ile gelindiyse o bölüm açılır.
  $effect(() => {
    void focus.n;
    const x = untrack(() => takeFocus("photo"));
    if (x === "sticker" || x === "collage" || x === "sayfa") mode = x;
  });

  onMount(() => {
    // Klipler gibi başka bir ekrandan "düzenleyicide aç" ile gelindiyse.
    const h = takeHandoff("edit", "sticker", "collage", "sayfa");
    if (h) {
      mode = h.to as typeof mode;
      void tick().then(() => {
        if (h.to === "collage") void collage?.drop(h.paths ?? [h.path!], -1, -1);
        else if (h.to === "sayfa") void sayfa?.yollarEkle(h.paths ?? [h.path!]);
        else if (h.to === "sticker" && h.path) void sticker?.openPath(h.path, h.start);
        else if (h.bitmap) editor?.openBitmap(h.bitmap, h.name ?? "kare");
        else if (h.path) void editor?.openPath(h.path);
      });
    }
    let off: (() => void) | undefined;
    let dead = false;
    if (inTauri) {
      void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const p = e.payload;
            const dpr = devicePixelRatio || 1;
            if (p.type === "over" || p.type === "enter") {
              if (mode === "collage") collage?.dragOver(p.position.x / dpr, p.position.y / dpr);
            } else if (p.type === "leave") collage?.dragLeave();
            else if (p.type === "drop") {
              if (mode === "sticker" && p.paths[0]) return void sticker?.openPath(p.paths[0]);
              const imgs = p.paths.filter(isImage);
              if (!imgs.length) return notify("Bırakılan dosyalar resim değil.", "info");
              if (mode === "collage") void collage?.drop(imgs, p.position.x / dpr, p.position.y / dpr);
              else if (mode === "sayfa") void sayfa?.yollarEkle(imgs);
              else void editor?.openPath(imgs[0]);
            }
          })
          .then((u) => (dead ? u() : (off = u))),
      );
    }
    return () => {
      dead = true;
      off?.();
    };
  });
</script>

<svelte:window onpaste={paste} />

<div class="photo">
  <Sekmeler
    sekmeler={[
      { id: "edit" as const, ad: "Düzenle", simge: "edit" as const },
      { id: "collage" as const, ad: "Kolaj", simge: "grid" as const },
      { id: "sayfa" as const, ad: "A4 Sayfa", simge: "book" as const },
      { id: "sticker" as const, ad: "Sticker", simge: "sparkle" as const },
    ]}
    secili={mode}
    sec={(m) => (mode = m)}
    etiket="Fotoğraf aracı"
  />
  <div class:hidden={mode !== "edit"}><Editor bind:this={editor} /></div>
  <div class:hidden={mode !== "collage"}><Collage bind:this={collage} onedit={openInEditor} /></div>
  <div class:hidden={mode !== "sayfa"}><Sayfa bind:this={sayfa} acik={mode === "sayfa"} /></div>
  <div class:hidden={mode !== "sticker"}><Sticker bind:this={sticker} /></div>
</div>

<style>
  .photo { display: flex; flex-direction: column; gap: 12px; max-width: 1500px; margin: 0 auto; }
  .hidden { display: none; }
</style>
