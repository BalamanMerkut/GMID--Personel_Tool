<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Fotoğraf: Düzenle (tek fotoğraf) ve Kolaj. Pencereye bırakılan dosyalar açık olan bölüme gider;
  // Ctrl+V ile panodaki resim düzenleyicide açılır; Kolaj'dayken seçili (ya da ilk boş) kutuya girer.
  import { onMount, tick } from "svelte";
  import { inTauri } from "../api";
  import Icon from "../Icon.svelte";
  import Editor from "../components/photo/Editor.svelte";
  import Collage from "../components/photo/Collage.svelte";
  import Sticker from "../components/photo/Sticker.svelte";
  import { blobToBitmap, isImage } from "../photo/io";
  import { notify } from "../toast.svelte";
  import { takeHandoff } from "../handoff";

  let mode = $state<"edit" | "collage" | "sticker">("edit");
  let sticker = $state<ReturnType<typeof Sticker>>();
  let editor = $state<ReturnType<typeof Editor>>();
  let collage = $state<ReturnType<typeof Collage>>();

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
    try {
      const b = await blobToBitmap(file);
      if (mode === "collage") collage?.paste(b);
      else if (mode === "sticker") void sticker?.openBitmap(b, "yapistirilan");
      else openInEditor(b, "yapistirilan");
    } catch (err) {
      notify(`Yapıştırılamadı: ${err}`, "info");
    }
  }

  onMount(() => {
    // Kliplerim gibi başka bir ekrandan "düzenleyicide aç" ile gelindiyse.
    const h = takeHandoff("edit", "sticker");
    if (h) {
      mode = h.to === "sticker" ? "sticker" : "edit";
      void tick().then(() => {
        if (h.to === "sticker" && h.path) void sticker?.openPath(h.path, h.start);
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
  <div class="tabs">
    <button class:on={mode === "edit"} onclick={() => (mode = "edit")}><Icon name="edit" size={15} />Düzenle</button>
    <button class:on={mode === "collage"} onclick={() => (mode = "collage")}><Icon name="grid" size={15} />Kolaj</button>
    <button class:on={mode === "sticker"} onclick={() => (mode = "sticker")}><Icon name="sparkle" size={15} />Sticker</button>
  </div>
  <div class:hidden={mode !== "edit"}><Editor bind:this={editor} /></div>
  <div class:hidden={mode !== "collage"}><Collage bind:this={collage} onedit={openInEditor} /></div>
  <div class:hidden={mode !== "sticker"}><Sticker bind:this={sticker} /></div>
</div>

<style>
  .photo { display: flex; flex-direction: column; gap: 12px; max-width: 1500px; margin: 0 auto; }
  .tabs { display: inline-flex; align-self: flex-start; border: 1px solid var(--line-2); border-radius: 12px; overflow: hidden; }
  .tabs button { display: flex; align-items: center; gap: 7px; padding: 8px 16px; border: 0; background: transparent; color: var(--muted); font-weight: 600; cursor: pointer; }
  .tabs button + button { border-left: 1px solid var(--line-2); }
  .tabs button.on { background: rgba(227, 194, 112, 0.14); color: var(--gold); }
  .hidden { display: none; }
</style>
