<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Her şeyde tek arama (Ctrl+K): ekranlar ve ayarlar burada, notlar/oyunlar/filmler/videolar/klipler çekirdekte aranır.
  // Ok tuşlarıyla gezilir, Enter açar, Esc kapatır.
  import { pencere } from "../pencere";
  import { tick } from "svelte";
  import { api } from "../api";
  import { requestFocus } from "../focus.svelte";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { yerBul, YERLER, type Yer } from "../arama";
  import { eylemBul, type Eylem } from "../eylemler";
  import { play } from "../player.svelte";
  import { notify } from "../toast.svelte";
  import { klipAdi } from "../klipAdi";
  import type { SearchHit } from "../types";

  let { open = $bindable(false), onnavigate, son = [] }: { open: boolean; onnavigate: (route: string) => void; son?: string[] } = $props();

  type Row = { key: string; group: string; icon: IconName; title: string; sub: string; image: string | null; go: () => void };

  const KIND: Record<SearchHit["kind"], [string, IconName]> = {
    note: ["Notlar", "note"],
    game: ["Oyunlar", "library"],
    title: ["Film ve Dizi", "film"],
    video: ["Videolar ve müzikler", "headphones"],
    clip: ["Klipler", "clip"],
    reminder: ["Hatırlatıcılar", "bell"],
  };

  let query = $state("");
  let hits = $state<SearchHit[]>([]);
  let active = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  let list = $state<HTMLElement | null>(null);

  $effect(() => {
    if (open) {
      query = "";
      hits = [];
      active = 0;
      void tick().then(() => input?.focus());
    }
  });

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const q = query.trim();
    clearTimeout(timer);
    if (q.length < 2) {
      hits = [];
      return;
    }
    timer = setTimeout(() => {
      void api.search(q).then((h) => {
        if (query.trim() === q) hits = h;
      }).catch(() => {});
    }, 120);
  });

  function close() {
    open = false;
  }

  async function openHit(h: SearchHit) {
    close();
    switch (h.kind) {
      case "note":
        requestFocus("note", h.id);
        onnavigate("notes");
        break;
      case "game":
        requestFocus("game", h.id);
        onnavigate(h.sub.startsWith("Puanlarım") ? "archive" : "library");
        break;
      case "title":
        requestFocus("title", h.id);
        onnavigate("films");
        break;
      case "clip":
        requestFocus("clip", h.id);
        onnavigate("clips");
        break;
      case "reminder":
        onnavigate("reminders");
        break;
      case "video": {
        const all = await api.videos.list().catch(() => []);
        const item = all.find((d) => d.id === h.id);
        if (item) play(item, all.filter((d) => d.status === "done" && d.audioOnly === item.audioOnly));
        else notify("Video bulunamadı", "info");
        break;
      }
    }
  }

  const ORNEK = ["15 dk sayaç", "çay demle 20 dk sonra hatırlat", "pdf birleştir", "ne izlesek"];

  const satir = (v: Yer, group: string): Row => ({ key: `y-${group}-${v.git}-${v.ad}`, group, icon: v.simge, title: v.ad, sub: v.alt, image: null, go: () => (close(), onnavigate(v.git)) });
  async function calistir(x: Eylem) {
    close();
    try {
      await x.yap();
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    }
  }

  const rows = $derived.by((): Row[] => {
    const q = query.trim();
    if (!q) {
      // Boşken: son gidilen yerler (yoksa en çok aranacaklar).
      const git = [...new Set([...son, "library", "clips", "media", "notes", "salon"])].slice(0, 5);
      return git.flatMap((id) => YERLER.find((v) => v.git === id) ?? []).map((v) => satir(v, son.length ? "Son gittiklerin" : "Hızlı geçiş"));
    }
    const out: Row[] = eylemBul(q).map((x) => ({ key: `e-${x.id}`, group: "Hemen yap", icon: x.simge, title: x.ad, sub: x.alt, image: null, go: () => void calistir(x) }));
    out.push(...yerBul(q).map((v) => satir(v, "Yerler")));
    for (const h of hits) {
      const [group, icon] = KIND[h.kind];
      out.push({ key: `${h.kind}-${h.id}`, group, icon, title: h.kind === "clip" ? klipAdi(null, h.title, h.sub.startsWith("Klip") ? "clip" : "shot") : h.title, sub: h.sub, image: h.image, go: () => void openHit(h) });
    }
    if (!out.length && q.length >= 2) {
      for (const id of ["dosya", "library", "feed", "settings", "yenilikler"]) {
        const v = YERLER.find((x) => x.git === id);
        if (v) out.push(satir(v, "Tam bulamadım, bunlara bak"));
      }
    }
    return out;
  });

  $effect(() => {
    void rows.length;
    active = Math.min(active, Math.max(0, rows.length - 1));
  });

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(rows.length - 1, active + 1);
      scroll();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
      scroll();
    } else if (e.key === "Enter") {
      e.preventDefault();
      rows[active]?.go();
    }
  }

  function scroll() {
    void tick().then(() => list?.querySelector(".row.on")?.scrollIntoView({ block: "nearest" }));
  }

  const img = (p: string | null) => (!p ? null : /^(https?:|data:)/.test(p) ? p : api.fileSrc(p));
</script>

{#if open}
  <div class="back" role="presentation" use:pencere={close} onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="pal" role="dialog" aria-label="Ara">
      <label class="field">
        <Icon name="search" size={18} />
        <input bind:this={input} bind:value={query} onkeydown={onkey} placeholder="Ne arıyorsun ya da ne yapayım?" aria-label="Ara" />
        <kbd>Esc</kbd>
      </label>
      <div class="list" bind:this={list}>
        {#each rows as r, i (r.key)}
          {#if i === 0 || rows[i - 1].group !== r.group}<div class="group">{r.group}</div>{/if}
          <button class="row" class:on={i === active} onmouseenter={() => (active = i)} onclick={r.go}>
            {#if r.image}<img src={img(r.image)} alt="" loading="lazy" />{:else}<span class="ic"><Icon name={r.icon} size={16} /></span>{/if}
            <span class="tx"><b>{r.title}</b>{#if r.sub}<span>{r.sub}</span>{/if}</span>
            {#if i === active}<span class="enter">↵</span>{/if}
          </button>
        {/each}
        {#if !query.trim()}
          <div class="group">Böyle de yazabilirsin</div>
          <div class="ornek">
            {#each ORNEK as o (o)}<button onclick={() => ((query = o), input?.focus())}>{o}</button>{/each}
          </div>
        {/if}
      </div>
      <div class="foot"><span>↑↓ gez</span><span>↵ aç</span><span>Ctrl+K her yerden</span></div>
    </div>
  </div>
{/if}

<style>
  .back { position: fixed; inset: 0; z-index: 90; background: rgba(5, 6, 8, 0.66); display: flex; justify-content: center; align-items: flex-start; padding: 12vh 16px 16px; }
  .pal { width: min(640px, 100%); max-height: 70vh; display: flex; flex-direction: column; border-radius: 16px; overflow: hidden; background: var(--night-2); border: 1px solid var(--line-2); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); }
  .field { display: flex; align-items: center; gap: 10px; padding: 14px 16px; border-bottom: 1px solid var(--line); color: var(--muted); }
  .field input { flex: 1; min-width: 0; background: none; border: 0; outline: none; color: var(--text); font-size: 16px; }
  kbd { font: 600 12px var(--f-body); padding: 2px 6px; border-radius: 5px; border: 1px solid var(--line-2); color: var(--dim); }
  .list { overflow-y: auto; padding: 6px; }
  .group { padding: 10px 10px 4px; font-size: 12px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--dim); }
  .row { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 10px; border: 0; border-radius: 10px; background: none; color: var(--text); text-align: left; }
  .row.on { background: rgba(227, 194, 112, 0.12); }
  .row img, .ic { width: 34px; height: 34px; border-radius: 8px; object-fit: cover; flex: none; background: var(--coal-2); }
  .ic { display: grid; place-items: center; color: var(--gold); }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tx b { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx span { font-size: 12px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .enter { color: var(--gold); font-size: 14px; }
  .ornek { display: flex; flex-wrap: wrap; gap: 6px; padding: 2px 10px 10px; }
  .ornek button { border: 1px solid var(--line-2); background: var(--coal-2); color: var(--muted); border-radius: 999px; padding: 6px 12px; font-size: 13px; }
  .ornek button:hover { border-color: var(--gold-dim); color: var(--gold-glow); }
  .foot { display: flex; gap: 14px; padding: 8px 16px; border-top: 1px solid var(--line); font-size: 12px; color: var(--dim); }
</style>
