<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yönetici: sunucusunu arkadaşlarına açar (port açmadan, Cloudflare'in geçici adresiyle). Kiralık sunucuda adres
  // kalıcıdır, açma kapama yoktur: sürümü ve "Şimdi güncelle" görünür.
  import Bilgi from "../Bilgi.svelte";
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Switch from "../Switch.svelte";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  interface Durum {
    acik: boolean;
    asama: "kapali" | "indiriliyor" | "aciliyor" | "acik" | "hata";
    adres: string | null;
    hata: string | null;
    /** Discord botu açık mı (davet kartı için). */
    bot: boolean;
    /** Kiralık sunucu: adresi değişmez, hep açık. */
    sabit?: boolean;
    surum?: string;
    /** Son güncelleme denetimi: "02.01 18:30:07 · Zaten en son sürüm". */
    guncelleme?: string | null;
  }
  let d = $state<Durum | null>(null);
  let eski = $state(false);
  let mesgul = $state(false);

  async function oku() {
    try {
      d = await istek<Durum>("GET", "/api/tunel");
      eski = false;
    } catch (e) {
      eski = String(e).includes("güncellenmesi");
    }
  }
  onMount(() => {
    void oku();
    const t = setInterval(() => void (document.visibilityState === "visible" && oku()), 3000);
    return () => clearInterval(t);
  });

  async function degistir(v: boolean) {
    mesgul = true;
    try {
      d = await istek<Durum>("POST", "/api/tunel", { acik: v });
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    } finally {
      mesgul = false;
    }
  }

  /** "Şimdi güncelle"ye basıldığı andaki sonuç satırı; yenisi gelene kadar beklenir. */
  let beklenen = $state<string | null | undefined>(undefined);
  const guncelleniyor = $derived(beklenen !== undefined && (d?.guncelleme ?? null) === beklenen);
  async function guncelle() {
    if (!d) return;
    beklenen = d.guncelleme ?? null;
    try {
      await istek("POST", "/api/guncelle");
      // Sunucu yanıt vermezse düğme kilitli kalmasın.
      setTimeout(() => (beklenen = undefined), 120_000);
    } catch (e) {
      beklenen = undefined;
      notify(String(e instanceof Error ? e.message : e), "info");
    }
  }

  async function kopyala() {
    if (!d?.adres) return;
    await navigator.clipboard.writeText(d.adres).then(
      () => notify("Adres kopyalandı", "check"),
      () => notify("Kopyalanamadı", "info"),
    );
  }

  const YAZI = { kapali: "Kapalı: yalnız bu bilgisayardan ulaşılır", indiriliyor: "Bağlantı programı indiriliyor (yalnız ilk sefer)…", aciliyor: "Dışarı açılıyor…", acik: "Açık: arkadaşların bağlanabilir", hata: "Açılamadı, yeniden denenecek" };
</script>

<section class="panel" class:acik={d?.asama === "acik"}>
  {#if d?.sabit}
    <h3 class="h2"><Icon name="server" />Sunucun internette</h3>
    <p class="durum acik" role="status"><i></i>Hep açık: bilgisayarın kapalıyken de çalışır</p>
    {@render adim(d.bot)}
    <div class="adres"><code>{d.adres?.replace("https://", "")}</code><button class="btn ghost sm" onclick={kopyala}><Icon name="copy" size={14} />Adresi kopyala</button></div>
    <div class="adres">
      <button class="btn ghost sm" disabled={guncelleniyor} onclick={guncelle}><Icon name="refresh" size={14} />{guncelleniyor ? "Bakılıyor…" : "Şimdi güncelle"}</button>
      <span class="sub small">{d.guncelleme ? `Sürüm ${d.surum} · son bakış ${d.guncelleme}` : `Sürüm ${d.surum}`}<Bilgi>Sunucu günde dört kez kendiliğinden güncellenir; müzik çalıyorsa bitmesini bekler.</Bilgi></span>
    </div>
  {:else}
  <div class="ust">
    <div>
      <h3 class="h2"><Icon name="server" />Sunucunu arkadaşlarına aç</h3>
      <p class="sub small">Arkadaşların kendi GMID Tool'larıyla bu bilgisayardaki sunucuya bağlanır.<Bilgi>Port açmak, Radmin ya da başka program gerekmez; CGNAT'ta da çalışır.</Bilgi></p>
    </div>
    {#if d}<Switch label="Sunucumu arkadaşlarıma aç" checked={d.acik} disabled={mesgul} onchange={degistir} />{/if}
  </div>
  {#if eski}
    <p class="sub small">Sunucu programının güncellenmesi gerekiyor; açıksa kendiliğinden güncellenir, kapatıp açarsan hemen bakar.</p>
  {:else if d}
    <p class="durum {d.asama}" role="status"><i></i>{YAZI[d.asama]}{#if d.asama === "hata" && d.hata}<span class="sub small">{d.hata}</span>{/if}</p>
    {#if d.asama === "acik" && d.adres}
      {@render adim(d.bot)}
      <div class="adres"><code>{d.adres.replace("https://", "")}</code><button class="btn ghost sm" onclick={kopyala}><Icon name="copy" size={14} />Adresi kopyala</button></div>
    {/if}
    {#if d.acik}<p class="sub small">Bilgisayarın ve sunucu penceresi açık olduğu sürece çalışır.<Bilgi>Arkadaşların bağlıyken bilgisayar kendiliğinden uykuya geçmez (ekran kapanabilir). Bilgisayarı kapatıp açınca adres değişir; arkadaşların aynı karttan yeniden Bağlan'a basar.</Bilgi> Yalnız Discord sunucunun üyeleri girebilir; bağlantı Cloudflare üzerinden geçer.</p>{/if}
  {/if}
  {/if}
</section>

{#snippet adim(bot: boolean)}
  <ol>
    <li>{#if bot}Discord'da arkadaşlarının olduğu kanala <kbd>/davet</kbd> yaz. Kart bir kez atılır, hep geçerli kalır.{:else}Discord botu kapalı görünüyor. Bot açılınca Discord'da <kbd>/davet</kbd> yazıp kartı atabilirsin.{/if}</li>
    <li>Arkadaşın karttaki <b>Bağlan</b>'a <b>kendisi</b> basar, GMID Tool açılır ve onay ister.<Bilgi>Karttan çıkan bağlantı basan kişinin hesabını açar; başkasına verilirse o kişi onun hesabıyla girer. Yalnız yöneticinin bağlantısı hesap taşımaz.</Bilgi></li>
  </ol>
{/snippet}

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; transition: border-color 0.3s; }
  .panel.acik { border-color: rgba(92, 192, 138, 0.45); }
  .ust { display: flex; align-items: flex-start; justify-content: space-between; gap: 18px; }
  .ust > div { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  p { margin: 0; }
  .durum { display: flex; align-items: center; gap: 9px; flex-wrap: wrap; font-weight: 600; font-size: 14px; }
  .durum i { width: 9px; height: 9px; border-radius: 50%; background: var(--muted); flex: none; }
  .durum.acik i { background: #5cc08a; box-shadow: 0 0 10px #5cc08a; }
  .durum.hata i { background: #ff7a6b; }
  .durum.aciliyor i, .durum.indiriliyor i { background: var(--gold); animation: nabiz 1.1s ease-in-out infinite; }
  @keyframes nabiz { 50% { opacity: 0.3; } }
  ol { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 5px; font-size: 14px; line-height: 1.5; }
  .adres { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  code { min-width: 0; overflow-wrap: anywhere; padding: 7px 12px; border-radius: 10px; border: 1px solid var(--line); background: var(--coal-2); color: var(--gold); font-size: 13px; }
  .sm { padding: 6px 11px; font-size: 13px; }
  @media (prefers-reduced-motion: reduce) { .durum i { animation: none !important; } }
</style>
