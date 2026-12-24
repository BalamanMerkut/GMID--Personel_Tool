<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kütüphanedeki oyun penceresinde o oyundan kalanlar: tek oyun notu ve son klipler.
  import { api } from "../api";
  import { requestFocus } from "../focus.svelte";
  import Icon from "../Icon.svelte";
  import { klipAdi } from "../klipAdi";
  import { oyunNotuAc, oyunNotuBul } from "../oyunNotu";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import type { Clip, Game, NoteSummary } from "../types";

  let { oyun, onnavigate }: { oyun: Game; onnavigate: (id: string) => void } = $props();

  let not = $state<NoteSummary | null>(null);
  let klipler = $state<Clip[]>([]);
  let bozuk = $state<Record<string, boolean>>({});

  $effect(() => {
    const { id, name } = oyun;
    let gecerli = true;
    void Promise.all([oyunNotuBul(name).catch(() => null), api.clips.list().catch(() => [])]).then(([n, k]) => {
      if (!gecerli) return;
      not = n;
      klipler = k.filter((x) => x.gameId === id).sort((a, b) => b.createdAt - a.createdAt).slice(0, 4);
    });
    return () => void (gecerli = false);
  });

  const klibeGit = (k: Clip) => (requestFocus("clip", k.id), onnavigate("clips"));
</script>

<div class="ani">
  <button class="not" onclick={() => void oyunNotuAc(oyun.name, onnavigate).catch((e) => notify(String(e), "info"))}>
    <span class="sim"><Icon name="note" size={17} /></span>
    <span class="tx"><b>{not ? "Oyun notun" : "Not al"}</b><span class="sub small">{not ? not.preview || "Henüz boş" : "Build, kod, nerede kaldın…"}</span></span>
    {#if not}<span class="sub small">{ago(not.updatedAt)}</span>{/if}
    <Icon name="chevr" size={14} />
  </button>
  {#if klipler.length}
    <div class="klipler">
      {#each klipler as k (k.id)}
        <button class="kare" onclick={() => klibeGit(k)} title={klipAdi(k.title, k.name, k.kind)}>
          {#if k.thumb && !bozuk[k.id]}<img src={api.resim(k.thumb)} alt="" loading="lazy" onerror={() => (bozuk[k.id] = true)} />{:else}<Icon name={k.kind === "clip" ? "clip" : "camera"} size={20} />{/if}
          {#if k.kind === "clip"}<span class="oy"><Icon name="play" size={12} /></span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ani { display: flex; flex-direction: column; gap: 10px; }
  .not { display: flex; align-items: center; gap: 12px; padding: 9px 14px 9px 10px; border: 1px solid var(--line); border-radius: 12px; background: rgba(255, 255, 255, 0.03); color: var(--text); text-align: left; transition: border-color 0.15s; }
  .not:hover { border-color: var(--gold-dim); }
  .sim { flex: none; width: 36px; height: 36px; display: grid; place-items: center; border-radius: 10px; background: rgba(227, 194, 112, 0.09); color: var(--gold); }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tx .sub { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .klipler { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
  .kare { position: relative; aspect-ratio: 16 / 9; padding: 0; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; display: grid; place-items: center; background: rgba(0, 0, 0, 0.35); color: var(--muted); transition: border-color 0.15s; }
  .kare:hover { border-color: var(--gold); }
  .kare img { width: 100%; height: 100%; object-fit: cover; }
  .oy { position: absolute; left: 6px; bottom: 6px; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; background: rgba(0, 0, 0, 0.65); color: #fff; }
</style>
