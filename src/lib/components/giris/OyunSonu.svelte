<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun kapanınca Giriş Salonu'nda çıkan özet: kapak, süre, haftalık toplam, seri, o oturumun
  // klipleri ve GMID'in o oyunda bilgisayarı ne kadar yorduğu.
  import { klipAdi } from "../../klipAdi";
  import { onMount } from "svelte";
  import { api } from "../../api";
  import { on } from "../../bus";
  import { requestFocus } from "../../focus.svelte";
  import Icon from "../../Icon.svelte";
  import { oyunNotuAc } from "../../oyunNotu";
  import { yukKopyala, yukToplami, yuzde } from "../../oyunYuku";
  import type { OyunSonu } from "../../oyunSonu";
  import { ago, playtime } from "../../time";
  import { notify } from "../../toast.svelte";
  import type { OyundaDurum } from "../../types";

  let { o, simdi, onnavigate, onkapat }: { o: OyunSonu; simdi: number; onnavigate: (id: string) => void; onkapat: () => void } = $props();

  const saat = (t: number) => new Date(t).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });
  const klip = $derived(o.klipler.filter((k) => k.kind === "clip").length);
  const goruntu = $derived(o.klipler.length - klip);
  const klipYazi = $derived([klip && `${klip} klip`, goruntu && `${goruntu} ekran görüntüsü`].filter(Boolean).join(", "));
  const git = (tur: string, id: string, ekran: string) => (requestFocus(tur, id), onnavigate(ekran));

  // Kapak açılamazsa geniş resmi, o da yoksa simge.
  let bozuk = $state<Record<string, boolean>>({});
  const ilkResim = (...l: (string | null)[]) => l.map(api.resim).find((r) => r && !bozuk[r]) ?? null;
  const kapak = $derived(ilkResim(o.oyun.cover, o.oyun.header));
  const arka = $derived(ilkResim(o.oyun.header, o.oyun.cover));

  // Son ölçüm bu oyuna aitse gösterilir (kısa oyunda ölçüm olmayabilir).
  let yuk = $state<OyundaDurum | null>(null);
  onMount(() => {
    void api.fps.oyunda().then((x) => (yuk = x)).catch(() => {});
    const stop = on<OyundaDurum>("oyunda", (x) => (yuk = x));
    return () => void stop.then((f) => f());
  });
  const rapor = $derived(yuk?.son && yuk.karar && yuk.son.at >= o.bas && yuk.son.at <= o.son + 120_000 ? yuk.son : null);
  const toplam = $derived(rapor && yukToplami(rapor.yuk));

  const notAl = () => void oyunNotuAc(o.oyun.name, onnavigate).catch((e) => notify(String(e), "info"));
</script>

<section class="son" aria-label="Son oyunun özeti">
  {#if arka}<img class="arka" src={arka} alt="" onerror={() => (bozuk[arka] = true)} />{/if}
  <button class="kapak" onclick={() => git("game", o.oyun.id, "library")} title="{o.oyun.name}: kütüphanede aç">
    {#if kapak}<img src={kapak} alt="" onerror={() => (bozuk[kapak] = true)} />{:else}<Icon name="library" size={30} />{/if}
  </button>
  <div class="orta">
    <span class="ust">Oyun bitti · {ago(o.son, simdi)}</span>
    <h3>{o.oyun.name}</h3>
    <div class="sayilar">
      <span class="sy buyuk"><b class="tnum">{playtime(o.sure / 1000)}</b><span>{saat(o.bas)} – {saat(o.son)}</span></span>
      {#if o.hafta > o.sure + 60_000}<span class="sy"><b class="tnum">{playtime(o.hafta / 1000)}</b><span>son 7 gün</span></span>{/if}
      {#if o.gun > 1}<span class="sy"><b class="tnum">{o.gun}. gün</b><span>arka arkaya</span></span>{/if}
      {#if o.rekor}<span class="rekor"><Icon name="trophy" size={15} />Son iki ayın en uzunu</span>{/if}
    </div>
  </div>
  {#if o.klipler.length}
    <div class="klipler">
      <div class="kareler">
        {#each o.klipler.slice(0, 3) as k (k.id)}
          <button class="kare" onclick={() => git("clip", k.id, "clips")} title={klipAdi(k.title, k.name, k.kind)}>
            {#if k.thumb && !bozuk[k.id]}<img src={api.resim(k.thumb)} alt="" loading="lazy" onerror={() => (bozuk[k.id] = true)} />{:else}<Icon name={k.kind === "clip" ? "clip" : "camera"} size={20} />{/if}
            {#if k.kind === "clip"}<span class="oy"><Icon name="play" size={12} /></span>{/if}
          </button>
        {/each}
      </div>
      <span class="small">Bu oyunda {klipYazi}</span>
    </div>
  {/if}
  <div class="isler">
    {#if o.oyun.launch}<button class="btn sm" onclick={() => void api.games.launch(o.oyun.id).catch((e) => notify(String(e), "info"))}><Icon name="play" size={14} />Yeniden oyna</button>{/if}
    <button class="btn ghost sm" onclick={notAl} title="Bu oyunun notunu aç"><Icon name="note" size={14} />Not al</button>
  </div>
  {#if toplam && yuk?.karar}
    <div class="yuk" class:iyi={yuk.karar.iyi}>
      <button class="ac" onclick={() => onnavigate("gamemode")} title="Oyun Modu'nda ayrıntısını gör">
      <Icon name={yuk.karar.iyi ? "check" : "bolt"} size={16} />
      <span class="kr">{yuk.karar.yazi}</span>
      <span class="gm tnum">GMID: ekran kartı <b>{yuzde(toplam.ekran)}</b> · işlemci <b>{yuzde(toplam.islemci)}</b></span>
      <Icon name="chevr" size={14} />
      </button>
      <button class="btn ghost sm" onclick={() => yukKopyala(yuk)} title="Oyun takılıyorsa sebebini anlatan yazıyı kopyalar"><Icon name="copy" size={14} />Özeti kopyala</button>
    </div>
  {/if}
  <button class="kapat" onclick={onkapat} title="Özeti kapat" aria-label="Özeti kapat"><Icon name="x" size={16} /></button>
</section>

<style>
  .son { position: relative; overflow: hidden; display: flex; align-items: center; flex-wrap: wrap; gap: 16px 22px; padding: 18px 52px 18px 20px; border-radius: 18px; border: 1px solid rgba(227, 194, 112, 0.28); background: #15181c; animation: gel 0.45s ease-out; }
  /* Kapağın renkleri zemine yayılır; durağan resim olduğu için bir kez çizilir. */
  .arka { position: absolute; inset: -40px; width: calc(100% + 80px); height: calc(100% + 80px); object-fit: cover; filter: blur(28px) saturate(1.2); opacity: 0.34; pointer-events: none; }
  .son > :not(.arka):not(.kapat) { position: relative; }
  .kapak { flex: none; width: 84px; height: 118px; padding: 0; border: 0; border-radius: 10px; overflow: hidden; display: grid; place-items: center; background: rgba(227, 194, 112, 0.1); color: var(--gold); box-shadow: 0 10px 24px rgba(0, 0, 0, 0.5); cursor: pointer; }
  .kapak img { width: 100%; height: 100%; object-fit: cover; }
  .orta { flex: 1 1 260px; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .ust { font-size: 13px; font-weight: 600; color: var(--gold); }
  h3 { margin: 0; font-family: var(--f-display); font-weight: 800; font-size: 22px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sayilar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 22px; margin-top: 6px; }
  .sy { display: flex; flex-direction: column; }
  .sy b { font-size: 17px; line-height: 1.25; }
  .sy.buyuk b { font-size: 24px; color: var(--gold); line-height: 1.1; }
  .sy span { font-size: 12.5px; color: rgba(233, 236, 241, 0.72); }
  .rekor { display: inline-flex; align-items: center; gap: 6px; padding: 5px 11px; border-radius: 999px; font-size: 12.5px; font-weight: 700; color: #1a1408; background: var(--gold); }
  .klipler { display: flex; flex-direction: column; gap: 6px; color: rgba(233, 236, 241, 0.8); }
  .kareler { display: flex; gap: 8px; }
  .kare { position: relative; width: 112px; height: 64px; padding: 0; border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 9px; overflow: hidden; display: grid; place-items: center; background: rgba(0, 0, 0, 0.35); color: var(--muted); cursor: pointer; transition: border-color 0.15s; }
  .kare:hover { border-color: var(--gold); }
  .kare img { width: 100%; height: 100%; object-fit: cover; }
  .oy { position: absolute; left: 6px; bottom: 6px; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; background: rgba(0, 0, 0, 0.65); color: #fff; }
  .isler { display: flex; flex-direction: column; gap: 8px; }
  .isler .btn { justify-content: center; }
  .yuk { flex: 1 0 100%; display: flex; align-items: center; gap: 8px; margin-right: -32px; padding: 5px 6px 5px 4px; border: 1px solid rgba(227, 194, 112, 0.3); border-radius: 13px; background: rgba(0, 0, 0, 0.3); color: var(--gold); }
  .yuk .btn { flex: none; }
  .ac { flex: 1; min-width: 0; display: flex; align-items: center; flex-wrap: wrap; gap: 4px 10px; padding: 6px 10px; border: 0; border-radius: 9px; background: none; color: inherit; font-size: 13.5px; text-align: left; cursor: pointer; transition: background 0.15s; }
  .ac:hover { background: rgba(255, 255, 255, 0.06); }
  .yuk.iyi { color: var(--teal); border-color: rgba(255, 255, 255, 0.12); }
  .kr { font-weight: 600; }
  .gm { margin-left: auto; color: rgba(233, 236, 241, 0.72); }
  .gm b { color: var(--text); }
  .kapat { position: absolute; top: 10px; right: 10px; width: 30px; height: 30px; display: grid; place-items: center; border: 0; border-radius: 9px; background: rgba(0, 0, 0, 0.3); color: rgba(233, 236, 241, 0.8); cursor: pointer; }
  .kapat:hover { background: rgba(0, 0, 0, 0.55); color: #fff; }
  @keyframes gel { from { opacity: 0; transform: translateY(-8px); } }
  @media (max-width: 1180px) { .isler { flex-direction: row; } }
  @media (prefers-reduced-motion: reduce) { .son { animation: none; } }
</style>
