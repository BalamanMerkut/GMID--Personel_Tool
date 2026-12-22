<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Topluluk girişi isteyen ekranların ortak kapısı: taş kemer, aralık ahşap kapıdan sızan şömine ışığı,
  // ne kazanılacağı ve tek tıkla Discord girişi.
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { nav } from "../player.svelte";
  import { girisYap, sosyal } from "../social.svelte";
  import { notify } from "../toast.svelte";

  let { simge, baslik, aciklama, ozellikler = [] }: { simge: IconName; baslik: string; aciklama: string; ozellikler?: string[] } = $props();

  async function gir() {
    try {
      await girisYap();
    } catch (e) {
      notify(String((e as Error).message ?? e), "users");
    }
  }
</script>

<section class="kapi-giris">
  <div class="kemer" aria-hidden="true">
    <svg viewBox="0 0 200 220">
      <defs>
        <linearGradient id="kg-tas" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3f48" /><stop offset="1" stop-color="#262a31" /></linearGradient>
        <linearGradient id="kg-ahsap" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#5a3519" /><stop offset="1" stop-color="#7a4a22" /></linearGradient>
        <radialGradient id="kg-isik" cx="0.5" cy="1" r="0.8"><stop offset="0" stop-color="#ffcf7a" stop-opacity="0.95" /><stop offset="1" stop-color="#e3a84a" stop-opacity="0" /></radialGradient>
      </defs>
      <path d="M14 220V96a86 86 0 0 1 172 0v124Z" fill="url(#kg-tas)" />
      <path d="M14 96a86 86 0 0 1 172 0" fill="none" stroke="rgba(227,194,112,.35)" stroke-width="2" stroke-dasharray="14 4" />
      <path d="M36 220V100a64 64 0 0 1 128 0v120Z" fill="#120d08" />
      <path class="isik" d="M92 220V60h16v160Z" fill="url(#kg-isik)" />
      <path class="kanat sol" d="M36 220V100a64 64 0 0 1 56-63.5V220Z" fill="url(#kg-ahsap)" />
      <path class="kanat sag" d="M164 220V100a64 64 0 0 0-56-63.5V220Z" fill="url(#kg-ahsap)" />
      <g stroke="rgba(0,0,0,.35)" stroke-width="1.5"><path d="M50 220V80M64 220V58M78 220V46M122 220V46M136 220V58M150 220V80" /></g>
      <g fill="none" stroke="#c9a14a" stroke-width="3"><path d="M36 130h56M36 186h56M108 130h56M108 186h56" opacity=".7" /></g>
      <circle cx="84" cy="150" r="5" fill="#e3c270" /><circle cx="116" cy="150" r="5" fill="#e3c270" />
    </svg>
    <span class="simge"><Icon name={simge} size={22} /></span>
  </div>
  <h3>{baslik}</h3>
  <p class="sub">{aciklama}</p>
  {#if ozellikler.length}
    <ul>
      {#each ozellikler as o (o)}<li><span class="ok"><Icon name="check" size={14} /></span>{o}</li>{/each}
    </ul>
  {/if}
  <div class="dugmeler">
    <button class="btn" disabled={sosyal.giriliyor} onclick={gir}><Icon name="discord" size={16} />{sosyal.giriliyor ? "Kapı açılıyor…" : "Discord ile giriş yap"}</button>
    <button class="btn ghost" onclick={() => nav.go("social")}><Icon name="users" size={16} />Topluluk</button>
  </div>
  <small class="sub">Yalnız Discord adın ve profil resmin kullanılır; şifren GMID'e gelmez.</small>
</section>

<style>
  .kapi-giris {
    position: relative; overflow: hidden; display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center;
    max-width: 560px; margin: 28px auto; padding: 28px 28px 24px; border-radius: 22px; border: 1px solid rgba(227, 194, 112, 0.3);
    background: radial-gradient(ellipse at 50% 0%, rgba(227, 168, 74, 0.16), transparent 60%), linear-gradient(180deg, #1c2333, #15181e 70%);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.04);
  }
  .kemer { position: relative; width: 150px; margin-bottom: 4px; filter: drop-shadow(0 10px 18px rgba(0, 0, 0, 0.45)); }
  .kemer svg { display: block; width: 100%; }
  .kanat { transition: transform 0.6s cubic-bezier(0.2, 0.8, 0.25, 1); }
  .kanat.sol { transform-origin: 36px 0; }
  .kanat.sag { transform-origin: 164px 0; }
  .kapi-giris:hover .kanat.sol { transform: scaleX(0.82); }
  .kapi-giris:hover .kanat.sag { transform: scaleX(0.82); }
  .isik { animation: titrek 3.2s ease-in-out infinite; }
  @keyframes titrek { 0%, 100% { opacity: 0.75; } 40% { opacity: 1; } 70% { opacity: 0.85; } }
  .simge { position: absolute; left: 50%; bottom: -10px; transform: translateX(-50%); width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center;
    color: #1b1608; background: radial-gradient(circle at 35% 30%, #fbe7a8, #e3c270 60%, #b8892a); box-shadow: 0 0 0 4px #15181e, 0 0 18px rgba(227, 194, 112, 0.45); }
  h3 { margin: 8px 0 0; font-family: var(--f-display); font-size: 20px; text-wrap: balance; }
  p { margin: 0; max-width: 440px; }
  ul { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; text-align: left; }
  li { display: flex; align-items: center; gap: 8px; font-size: 13.5px; color: var(--text); }
  .ok { display: grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; flex: none; color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .dugmeler { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; margin-top: 8px; }
  small { font-size: 11.5px; opacity: 0.8; }
  @media (prefers-reduced-motion: reduce) { .isik, .kanat { animation: none; transition: none; } }
</style>
