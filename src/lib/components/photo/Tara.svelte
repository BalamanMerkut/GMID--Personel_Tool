<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yazıcının tarayıcısından doğrudan A4 Sayfa'ya: kaliteyi ve alanı biz seçeriz. Taranan resim saklanmaz.
  import { onDestroy } from "svelte";
  import Icon from "../../Icon.svelte";
  import { api } from "../../api";
  import { getJson, setJson } from "../../settings.svelte";
  import Bilgi from "../Bilgi.svelte";

  /** `ekle`: resmi sayfaya koyar; kimlik aranıp bulunamazsa koymaz ve `false` döner. */
  let { ekle, kapat }: { ekle: (b: Blob, ad: string, kimlik: boolean) => Promise<boolean>; kapat: () => void } = $props();

  let aygitlar = $state<{ id: string; ad: string }[] | null>(null);
  let aygit = $state("");
  let kimlik = $state(true);
  let adim = $state(0);
  let surer = $state("");
  let hata = $state("");
  let kapandi = false;

  async function ara() {
    aygitlar = null;
    hata = "";
    try {
      const l = await api.tara.liste();
      aygit = l.find((a) => a.id === getJson("foto.tarayici", ""))?.id ?? l[0]?.id ?? "";
      aygitlar = l;
    } catch (e) {
      aygitlar = [];
      if (String(e) !== "vazgecildi") hata = String(e);
    }
  }
  ara();

  const al = async (dpi: number, en: number, boy: number) => new Blob([await api.tara.baslat(aygit, dpi, en, boy)], { type: "image/bmp" });

  async function tara() {
    hata = "";
    surer = kimlik ? (adim ? "Arka yüz taranıyor…" : "Ön yüz taranıyor…") : "Sayfa taranıyor…";
    const ad = kimlik ? (adim ? "Arka yüz" : "Ön yüz") : "Belge";
    try {
      if (kimlik) {
        // Köşe 600 dpi taranır: hızlı ve net. Kart köşede değilse bütün cama bakılır.
        if (!(await ekle(await al(600, 130, 130), ad, true))) {
          if (kapandi) return;
          surer = "Köşede bulunamadı, bütün cam taranıyor…";
          if (!(await ekle(await al(300, 216, 297), ad, true))) {
            hata = "Camda kimlik bulunamadı. Yazılı yüzü cama bakacak biçimde koyup kapağı kapat.";
            return;
          }
        }
      } else await ekle(await al(300, 210, 297), ad, false);
      if (kapandi) return;
      if (kimlik && !adim) adim = 1;
      else kapat();
    } catch (e) {
      if (String(e) !== "vazgecildi") hata = String(e);
    } finally {
      surer = "";
    }
  }

  function tur(k: boolean) {
    kimlik = k;
    adim = 0;
    hata = "";
  }
  function vazgec() {
    if (surer) void api.tara.iptal();
    else kapat();
  }
  onDestroy(() => {
    kapandi = true;
    if (surer) void api.tara.iptal();
  });
  const soz = $derived(
    kimlik ? (adim ? "Şimdi kimliği ters çevir, yine aynı köşeye koy." : "Kimliği camın işaretli köşesine, ön yüzü cama bakacak biçimde koy.") : "Sayfayı camın işaretli köşesine, yazılı yüzü cama bakacak biçimde koy.",
  );
</script>

<svelte:window onkeydowncapture={(e) => { if (e.key === "Escape") { e.stopPropagation(); vazgec(); } }} />

<div class="arka" role="presentation" onpointerdown={(e) => { e.stopPropagation(); if (e.target === e.currentTarget && !surer) kapat(); }}>
  <div class="kart" role="dialog" aria-label="Tarayıcıdan al">
    <div class="ust">
      <h3>Tarayıcıdan al</h3>
      <div class="tur" role="group" aria-label="Ne taranacak">
        <button class:on={kimlik} aria-pressed={kimlik} disabled={!!surer} onclick={() => tur(true)}>Kimlik</button>
        <button class:on={!kimlik} aria-pressed={!kimlik} disabled={!!surer} onclick={() => tur(false)}>A4 belge</button>
      </div>
    </div>

    <svg class="cam" viewBox="0 0 260 178" aria-hidden="true">
      <rect x="4" y="4" width="252" height="170" rx="14" fill="#1c1f24" stroke="rgba(227,194,112,.35)" />
      <rect x="20" y="18" width="220" height="142" rx="4" fill="#2c3239" stroke="rgba(255,255,255,.14)" />
      <path d="M8 6 L20 6 L8 18 Z" transform="translate(4 4)" fill="var(--gold)" />
      {#if kimlik}
        <g class="kimlik" class:cevrik={adim > 0}>
          <rect x="24" y="22" width="86" height="54" rx="5" fill="#e6ebef" />
          {#if adim}
            <rect x="32" y="32" width="14" height="12" rx="2" fill="#c9a24b" />
            <path d="M54 34h46M54 41h34" stroke="#8b939d" stroke-width="3" />
            <path d="M31 56h72M31 62h72M31 68h72" stroke="#6b737d" stroke-width="2.5" stroke-dasharray="4 2" />
          {:else}
            <rect x="31" y="36" width="22" height="30" rx="2" fill="#9aa4af" />
            <circle cx="42" cy="46" r="5" fill="#6b737d" /><path d="M33 66c0-8 18-8 18 0z" fill="#6b737d" />
            <path d="M31 29h72" stroke="#b0454f" stroke-width="3" />
            <path d="M60 40h38M60 49h28M60 58h34" stroke="#6b737d" stroke-width="3" />
          {/if}
        </g>
      {:else}
        <rect x="22" y="20" width="190" height="136" rx="2" fill="#eef0f2" />
        <path d="M38 40h120M38 54h150M38 68h140M38 82h150M38 96h110" stroke="#8b939d" stroke-width="4" />
      {/if}
      {#if surer}<g class="isik"><rect x="20" y="19" width="5" height="140" rx="2.5" fill="var(--gold)" /><rect x="25" y="19" width="16" height="140" fill="rgba(227,194,112,.22)" /></g>{/if}
    </svg>

    {#if aygitlar === null}
      <p class="soz">Tarayıcı aranıyor…</p>
    {:else if !aygitlar.length}
      <p class="soz">{hata || "Bağlı tarayıcı bulunamadı."}<Bilgi>Yazıcı açık ve Windows'ta "Yazıcılar ve tarayıcılar" listesinde olmalı. Listede olduğu hâlde bulunmuyorsa markasının kendi sürücüsünü kurmak gerekir; Windows'un hazır sürücüsü bazen yalnız yazdırır.</Bilgi></p>
      <div class="alt">
        <button class="btn ghost" onclick={() => api.tara.ayar().catch(() => {})}>Windows ayarını aç</button>
        <button class="btn" onclick={ara}>Yeniden ara</button>
      </div>
    {:else}
      {#if aygitlar.length > 1}
        <select aria-label="Tarayıcı" bind:value={aygit} disabled={!!surer} onchange={() => setJson("foto.tarayici", aygit)}>
          {#each aygitlar as a (a.id)}<option value={a.id}>{a.ad}</option>{/each}
        </select>
      {/if}
      <p class="soz" class:kotu={!!hata && !surer} role="status">{surer || hata || soz}</p>
      <div class="alt">
        <button class="btn ghost" onclick={vazgec}>{surer ? "Durdur" : "Vazgeç"}</button>
        <button class="btn" onclick={tara} disabled={!!surer}><Icon name="printer" size={15} />{kimlik ? (adim ? "Arka yüzü tara" : "Ön yüzü tara") : "Tara"}</button>
      </div>
    {/if}
    <p class="not">Taranan resim bilgisayarına kaydedilmez, yalnız bu sayfada durur.</p>
  </div>
</div>

<style>
  .arka { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; background: rgba(10, 11, 13, 0.72); }
  .kart { width: min(420px, calc(100vw - 40px)); display: flex; flex-direction: column; gap: 14px; padding: 20px; border-radius: 18px; border: 1px solid var(--line-2); background: #23262b; box-shadow: 0 24px 70px rgba(0, 0, 0, 0.6); }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  h3 { margin: 0; font: 700 18px var(--f-display); }
  .tur { display: flex; padding: 3px; border-radius: 10px; border: 1px solid var(--line); }
  .tur button { padding: 6px 12px; border: 0; border-radius: 8px; background: transparent; color: var(--muted); font-size: 13px; cursor: pointer; }
  .tur button.on { background: var(--gold); color: #1b1d21; font-weight: 600; }
  .cam { width: 100%; height: auto; display: block; }
  .kimlik { transform-box: fill-box; transform-origin: center; }
  .kimlik.cevrik { animation: cevir 0.5s ease-out; }
  @keyframes cevir { from { transform: scaleX(-1); } to { transform: none; } }
  .isik { animation: tara 2.4s ease-in-out infinite alternate; }
  @keyframes tara { to { transform: translateX(180px); } }
  .soz { margin: 0; min-height: 42px; font-size: 14px; line-height: 1.5; text-align: center; }
  .soz.kotu { color: var(--bad); }
  select { padding: 8px 10px; border-radius: 9px; border: 1px solid var(--line-2); background: var(--night-2); color: var(--text); font-size: 13px; }
  .alt { display: flex; justify-content: center; gap: 8px; }
  .not { margin: 0; font-size: 12px; color: var(--muted); text-align: center; }
  @media (prefers-reduced-motion: reduce) { .isik, .kimlik.cevrik { animation: none; } }
</style>
