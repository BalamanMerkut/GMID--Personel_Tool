<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // İlk açılış: tur yok, tek soru. "Ne için kullanacaksın?" Seçilenler menüde üstte durur, kalanlar gizlenir
  // (arama hepsini bulur). Ayarlar → Hakkında'dan "Menünü baştan kur" ile yeniden açılır.
  import { onMount, untrack } from "svelte";
  import gmidLogo from "../../assets/gmid-logo.webp";
  import { api, inTauri } from "../api";
  import Icon from "../Icon.svelte";
  import { eskiMenu, menu, menuKur } from "../menu.svelte";
  import { NAV } from "../nav";
  import { getJson } from "../settings.svelte";
  import { finishWelcome } from "../welcome.svelte";
  import OdaResmi from "./giris/OdaResmi.svelte";
  import Switch from "./Switch.svelte";

  let { onnavigate }: { onnavigate: (route: string) => void } = $props();

  const SECIM: [string, string, string, string[]][] = [
    ["oyun", "Oyun", "Kütüphanen, sunucular, fırsatlar, klipler", ["games", "clips"]],
    ["arkadas", "Arkadaşlar", "Akış, sohbet, birlikte oynanan masalar", ["friends", "masa"]],
    ["medya", "Müzik ve video", "Şarkılar, filmler, video indirme", ["media"]],
    ["futbol", "Futbol", "Canlı skor, goller, puan durumu", ["football"]],
    ["ders", "Ders ve notlar", "Notlar, hatırlatıcı, sayaç, ders kaydı", ["agenda"]],
    ["dosya", "Dosya ve bilgisayar", "PDF, fotoğraf, dönüştürme, oyun modu", ["tools"]],
  ];
  /** Yeniden açıldıysa şimdiki menü seçili gelir. */
  const ilk = untrack(() => (getJson("ui.welcomed", false) ? SECIM.filter(([, , , g]) => g.some((x) => !menu.gizli.includes(x))).map((s) => s[0]) : []));
  let secili = $state<string[]>(ilk);
  const acik = $derived(NAV.filter((g) => g.id === "home" || SECIM.some(([id, , , gs]) => secili.includes(id) && gs.includes(g.id))));

  let baslat = $state(false);
  let baslatHazir = $state(false);
  onMount(() => {
    void api.autostart.isEnabled().then((on) => ((baslat = on), (baslatHazir = inTauri))).catch(() => {});
  });
  async function baslatDegis(on: boolean) {
    try {
      await api.autostart.set(on);
      baslat = on;
    } catch {
      /* Ayarlar → Genel'den yeniden denenir */
    }
  }

  const sec = (id: string) => (secili = secili.includes(id) ? secili.filter((x) => x !== id) : [...secili, id]);
  function bitir(hepsi: boolean) {
    if (menu.eski) eskiMenu(false);
    if (hepsi) menuKur([], []);
    else menuKur(acik.map((g) => g.id), NAV.filter((g) => !acik.includes(g)).map((g) => g.id));
    finishWelcome();
    onnavigate("home");
  }
  function tus(e: KeyboardEvent) {
    if (e.key === "Escape") finishWelcome();
  }
</script>

<svelte:window onkeydown={tus} />

<div class="arka" role="presentation">
  <div class="kart" role="dialog" aria-labelledby="ilk-baslik" aria-modal="true">
    <header>
      <img src={gmidLogo} alt="" />
      <div>
        <h2 id="ilk-baslik">Ne için kullanacaksın?</h2>
        <p>İstediğin kadar seç; menün ona göre kurulsun.</p>
      </div>
    </header>
    <div class="orta">
      <div class="secimler">
        {#each SECIM as [id, ad, ne] (id)}
          <button class="oda" aria-pressed={secili.includes(id)} onclick={() => sec(id)}>
            <span class="resim"><OdaResmi oda={id} /><i class="tik"><Icon name="check" size={16} /></i></span>
            <span class="yazi"><b>{ad}</b><span>{ne}</span></span>
          </button>
        {/each}
      </div>
      <aside aria-label="Menün böyle olacak">
        <span class="ust">Menün</span>
        {#each acik as g (g.id)}<div class="satir"><Icon name={g.icon} size={17} />{g.label}</div>{/each}
        {#if !secili.length}<p>Seçtikçe buraya eklenir.</p>{:else if acik.length < NAV.length}<p>Kalanlar gizli durur; <kbd>Ctrl</kbd>+<kbd>K</kbd> hepsini bulur.</p>{/if}
      </aside>
    </div>
    <footer>
      {#if baslatHazir}<label class="acilis"><Switch label="Windows açılınca başlat" checked={baslat} onchange={baslatDegis} /><span>Windows açılınca sessizce başlasın</span></label>{/if}
      <div class="dugmeler">
        <button class="btn ghost" onclick={() => bitir(true)}>Hepsi görünsün</button>
        <button class="btn" disabled={!secili.length} onclick={() => bitir(false)}><Icon name="check" size={16} />Başla</button>
      </div>
    </footer>
  </div>
</div>

<style>
  .arka { position: fixed; inset: 0; z-index: 80; display: grid; place-items: center; padding: 16px; background: rgba(5, 7, 11, 0.72); backdrop-filter: blur(5px); animation: gel 0.25s ease; }
  .kart { width: min(980px, 100%); max-height: calc(100vh - 32px); display: flex; flex-direction: column; border-radius: 20px; background: var(--night-2); border: 1px solid var(--line-2); box-shadow: 0 30px 90px rgba(0, 0, 0, 0.6); overflow: hidden; }
  header { display: flex; align-items: center; gap: 16px; padding: 24px 28px 18px; }
  header img { width: 56px; height: 56px; border-radius: 50%; }
  h2 { margin: 0; font: 700 24px var(--f-display); }
  header p { margin: 4px 0 0; color: var(--muted); font-size: 15px; }
  .orta { display: grid; grid-template-columns: 1fr 210px; gap: 18px; padding: 0 28px 20px; overflow-y: auto; min-height: 0; }
  .secimler { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; align-content: start; }
  .oda { display: flex; flex-direction: column; padding: 0; border: 1px solid var(--line-2); border-radius: 14px; background: var(--coal-2); color: var(--text); text-align: left; overflow: hidden; transition: border-color 0.15s, transform 0.15s, box-shadow 0.15s; }
  .oda:hover { transform: translateY(-2px); border-color: var(--gold-dim); }
  .oda[aria-pressed="true"] { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold), 0 8px 24px rgba(227, 194, 112, 0.14); }
  .resim { position: relative; display: block; height: 104px; filter: saturate(0.7) brightness(0.8); transition: filter 0.2s; }
  .oda:hover .resim, .oda[aria-pressed="true"] .resim { filter: none; }
  .tik { position: absolute; top: 8px; right: 8px; display: grid; place-items: center; width: 26px; height: 26px; border-radius: 50%; background: var(--gold); color: #241b06; scale: 0; transition: scale 0.18s cubic-bezier(0.3, 1.6, 0.6, 1); }
  .oda[aria-pressed="true"] .tik { scale: 1; }
  .yazi { display: flex; flex-direction: column; gap: 3px; padding: 11px 13px 13px; }
  .yazi b { font-size: 15.5px; }
  .yazi span { font-size: 13px; line-height: 1.4; color: var(--muted); }
  aside { display: flex; flex-direction: column; gap: 3px; padding: 14px 10px; border-radius: 14px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.22); }
  .ust { padding: 0 8px 6px; font-size: 13px; color: var(--dim); }
  .satir { display: flex; align-items: center; gap: 10px; padding: 7px 8px; border-radius: 9px; font-size: 14px; animation: gel 0.2s ease; }
  .satir:first-of-type { background: rgba(227, 194, 112, 0.12); color: var(--gold); }
  aside p { margin: 8px 8px 0; font-size: 13px; line-height: 1.5; color: var(--dim); }
  kbd { font: 600 12px var(--f-body); padding: 1px 6px; border-radius: 5px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--text); }
  footer { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; padding: 14px 28px 18px; border-top: 1px solid var(--line); }
  .acilis { display: flex; align-items: center; gap: 10px; font-size: 14px; color: var(--muted); }
  .dugmeler { margin-left: auto; display: flex; gap: 10px; }
  @keyframes gel { from { opacity: 0; } }
  @media (max-width: 860px) { .orta { grid-template-columns: 1fr; } aside { display: none; } .secimler { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  @media (prefers-reduced-motion: reduce) { .arka, .satir { animation: none; } .oda, .tik, .resim { transition: none; } }
</style>
