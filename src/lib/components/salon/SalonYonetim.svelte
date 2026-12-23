<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Altın Salonu yönetimi (yalnız yöneticiler; yetki sunucuda denetlenir). Hile yapanı seç, yapılacakları
  // işaretle (salondan uzaklaştır, Discord'dan yasakla, masadan kaldır, altını sıfırla), "Uygula" hepsini yapar.
  import Bilgi from "../Bilgi.svelte";
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import { istek, type Kisi } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  type Satir = { kisi: Kisi; altin: number; yasak: { sebep: string; bitis: number | null; ozur_hedef?: number | null; ozur_sayi?: number | null } | null };
  type Hizli = { kisi: Kisi; net: number; oyun: number };
  type Ozet = { oyuncular: Satir[]; hizli: Hizli[]; yapilan?: string[]; uyari?: string | null };
  type Hareket = { zaman: number; miktar: number; neden: string };

  const sayi = (n: number) => n.toLocaleString("tr-TR");
  const tarih = (t: number) => new Date(t).toLocaleString("tr-TR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

  let o = $state<Ozet | null>(null);
  let ara = $state("");
  let secili = $state<Kisi | null>(null);
  let hareketler = $state<Hareket[]>([]);
  let mesgul = $state(false);
  // Uygulanacaklar
  let salon = $state(true);
  let discord = $state(false);
  let masa = $state(true);
  let sifirla = $state(false);
  let gun = $state(0);
  let ozur = $state(false);
  let ozurHedef = $state(100);
  let sebep = $state("Hile");
  let yeniAltin = $state(0);

  const liste = $derived(
    (o?.oyuncular ?? []).filter((s) => !ara.trim() || s.kisi.ad.toLocaleLowerCase("tr").includes(ara.trim().toLocaleLowerCase("tr")) || s.kisi.id.includes(ara.trim())),
  );
  const seciliSatir = $derived(o?.oyuncular.find((s) => s.kisi.id === secili?.id) ?? null);

  async function yukle() {
    try {
      o = await istek<Ozet>("GET", "/api/salon/yonetim");
    } catch (e) {
      notify(String((e as Error).message ?? e), "shield");
    }
  }

  async function sec(k: Kisi) {
    secili = k;
    yeniAltin = o?.oyuncular.find((s) => s.kisi.id === k.id)?.altin ?? 0;
    hareketler = [];
    try {
      hareketler = (await istek<{ hareketler: Hareket[] }>("GET", `/api/salon/yonetim?kisi=${encodeURIComponent(k.id)}`)).hareketler;
    } catch {
      /* boş kalsın */
    }
  }

  async function gonder(govde: Record<string, unknown>) {
    if (!secili) return;
    mesgul = true;
    try {
      const v = await istek<Ozet>("POST", "/api/salon/yonetim", { kullanici: secili.id, ...govde });
      o = v;
      if (v.yapilan?.length) notify(`${secili.ad}: ${v.yapilan.join(", ")}`, "shield");
      if (v.uyari) notify(v.uyari, "shield");
      await sec(secili);
    } catch (e) {
      notify(String((e as Error).message ?? e), "shield");
    } finally {
      mesgul = false;
    }
  }

  function uygula() {
    if (!secili) return;
    const isler = [salon && `salondan ${gun > 0 ? gun + " gün" : "süresiz"} uzaklaştır${ozur ? ` (${ozurHedef} kez özür dileyince kalkar)` : ""}`, discord && "Discord sunucusundan yasakla", masa && !salon && "masadan kaldır", sifirla && "altınını sıfırla"].filter(Boolean);
    if (!isler.length) return notify("Önce yapılacakları işaretle", "shield");
    if (!confirm(`${secili.ad}:\n• ${isler.join("\n• ")}\n\nUygulansın mı?`)) return;
    void gonder({ eylem: "uygula", salon, discord, masa, sifirla, gun, sebep, ozur: salon && ozur, ozur_hedef: ozurHedef });
  }

  onMount(() => void yukle());
</script>

<div class="yonetim">
  <section class="panel bilgi">
    <Icon name="shield" size={20} />
    <span class="sub">Bu bölümü yalnız yöneticiler görür.<Bilgi>Yöneticiler, sunucu ayarındaki <code>GMID_YONETICILER</code> satırına yazılan Discord kimlikleridir; yetki sunucuda denetlenir.</Bilgi></span>
  </section>

  {#if o?.hizli.length}
    <section class="panel">
      <h3 class="h2"><Icon name="flag" size={17} />Son 24 saatte en çok kazananlar</h3>
      <span class="sub small">Ödüller hariç oyunlardan net kazanç. Olağandışı hızlı kazanç hile işareti olabilir; hareketlerine bak.</span>
      {#each o.hizli as h (h.kisi.id)}
        <button class="satir" onclick={() => sec(h.kisi)}>
          <Avatar kisi={h.kisi} boy={26} nokta={false} /><span class="ad">{h.kisi.ad}</span><span class="sub small">{h.oyun} hareket</span><b class="iyi">+{sayi(h.net)}</b>
        </button>
      {/each}
    </section>
  {/if}

  <div class="duzen">
    <section class="panel">
      <h3 class="h2"><Icon name="users" size={17} />Oyuncular</h3>
      <input class="ara" placeholder="Ad ya da Discord kimliği ara" bind:value={ara} />
      <div class="liste">
        {#each liste as s (s.kisi.id)}
          <button class="satir" class:secili={secili?.id === s.kisi.id} onclick={() => sec(s.kisi)}>
            <Avatar kisi={s.kisi} boy={26} nokta={false} /><span class="ad">{s.kisi.ad}</span>
            {#if s.yasak}<span class="rozet">Uzaklaştırıldı</span>{/if}
            <b>{sayi(s.altin)}</b>
          </button>
        {/each}
      </div>
    </section>

    <section class="panel detay">
      {#if !secili}
        <p class="sub">Soldan bir oyuncu seç.</p>
      {:else}
        <div class="kim"><Avatar kisi={secili} boy={40} nokta={false} /><div><b>{secili.ad}</b><span class="sub small">Discord: {secili.id} · {sayi(seciliSatir?.altin ?? 0)} altın</span></div></div>
        {#if seciliSatir?.yasak}
          <div class="yasakli">
            <span>Uzaklaştırıldı: {seciliSatir.yasak.sebep} · {seciliSatir.yasak.bitis ? `${tarih(seciliSatir.yasak.bitis)} tarihine kadar` : "süresiz"}{#if seciliSatir.yasak.ozur_hedef} · özür: {seciliSatir.yasak.ozur_sayi ?? 0}/{seciliSatir.yasak.ozur_hedef}{/if}</span>
            <button class="btn ghost sm" disabled={mesgul} onclick={() => gonder({ eylem: "kaldir", discord: false })}>Kaldır</button>
            <button class="btn ghost sm" disabled={mesgul} onclick={() => gonder({ eylem: "kaldir", discord: true })} title="Discord sunucusundaki yasağı da kaldırır">Kaldır + Discord yasağını kaldır</button>
          </div>
        {/if}

        <h4>Yapılacaklar</h4>
        <label class="tik"><input type="checkbox" bind:checked={salon} /><span><b>Altın Salonu'ndan uzaklaştır</b><small>Hiçbir oyunu oynayamaz, ödül alamaz.</small></span></label>
        {#if salon}
          <div class="ic">
            <span class="sub small">Süre</span>
            <div class="seg">
              {#each [[1, "1 gün"], [7, "7 gün"], [30, "30 gün"], [0, "Süresiz"]] as [g, ad] (g)}
                <button aria-pressed={gun === g} onclick={() => (gun = g as number)}>{ad}</button>
              {/each}
            </div>
          </div>
          <label class="tik ic2"><input type="checkbox" bind:checked={ozur} /><span><b>Hafif ceza: özür dileyince kalksın</b><small>Uygulamasında kapatılamayan bir ekran açılır; mikrofona bu kadar kez “özür dilerim” deyince yasak (Discord yasağı da) kendiliğinden kalkar.<Bilgi>İstersen yine buradan elle kaldırırsın.</Bilgi></small></span></label>
          {#if ozur}
            <div class="ic">
              <span class="sub small">Kaç kez</span>
              <div class="seg">
                {#each [25, 50, 100, 250] as n (n)}
                  <button aria-pressed={ozurHedef === n} onclick={() => (ozurHedef = n)}>{n}</button>
                {/each}
              </div>
            </div>
          {/if}
        {/if}
        <label class="tik"><input type="checkbox" bind:checked={discord} /><span><b>Discord sunucusundan yasakla</b><small>GMID botu, botun olduğu Discord sunucularından yasaklar ve kayıt kanalına not düşer.</small></span></label>
        <label class="tik"><input type="checkbox" bind:checked={masa} disabled={salon} /><span><b>Poker masasından kaldır</b><small>{salon ? "Uzaklaştırma zaten masadan kaldırır." : "Fişi altınına döner."}</small></span></label>
        <label class="tik"><input type="checkbox" bind:checked={sifirla} /><span><b>Altınını sıfırla</b><small>Hileyle kazandığı her şey gider (masadaysa önce fişi döner, sonra sıfırlanır).</small></span></label>
        <label class="sebep"><span class="sub small">Sebep (Discord kayıt kanalında da görünür)</span><input bind:value={sebep} maxlength="200" /></label>
        <button class="btn tehlike" disabled={mesgul || !(salon || discord || masa || sifirla)} onclick={uygula}><Icon name="shield" size={15} />Uygula</button>

        <h4>Altını düzelt</h4>
        <div class="ic">
          <input type="number" min="0" bind:value={yeniAltin} />
          <button class="btn ghost sm" disabled={mesgul} onclick={() => gonder({ eylem: "altin", miktar: Math.max(0, Math.floor(yeniAltin)) })}>Kaydet</button>
        </div>

        <h4>Son hareketleri</h4>
        <div class="hareketler">
          {#each hareketler as h, i (i)}
            <div class="h"><span>{h.neden}</span><small>{tarih(h.zaman)}</small><b class:iyi={h.miktar > 0} class:kotu={h.miktar < 0}>{h.miktar > 0 ? "+" : ""}{sayi(h.miktar)}</b></div>
          {:else}<span class="sub small">Hareket yok.</span>{/each}
        </div>
      {/if}
    </section>
  </div>
</div>

<style>
  .yonetim { display: flex; flex-direction: column; gap: 14px; }
  .bilgi { display: flex; align-items: center; gap: 12px; color: var(--gold); }
  code { font-size: 12px; padding: 1px 5px; border-radius: 5px; background: rgba(255, 255, 255, 0.07); }
  .h2 { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .small { font-size: 12px; }
  .duzen { display: grid; grid-template-columns: minmax(260px, 1fr) minmax(320px, 1.3fr); gap: 14px; align-items: start; }
  .ara, .sebep input, .ic input { background: var(--coal-2); border: 1px solid var(--line); border-radius: 12px; padding: 8px 12px; color: var(--text); width: 100%; }
  .ic input { width: 140px; }
  .liste { display: flex; flex-direction: column; max-height: 520px; overflow: auto; margin-top: 8px; }
  .satir { display: flex; align-items: center; gap: 10px; padding: 7px 6px; border: 0; border-top: 1px solid rgba(68, 74, 81, 0.45); background: none; color: var(--text); cursor: pointer; text-align: left; width: 100%; border-radius: 8px; }
  .satir:hover, .satir.secili { background: rgba(227, 194, 112, 0.08); }
  .ad { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rozet { font-size: 12px; padding: 2px 8px; border-radius: 999px; background: rgba(224, 106, 106, 0.18); color: var(--bad); }
  .detay { display: flex; flex-direction: column; gap: 10px; }
  .kim { display: flex; align-items: center; gap: 12px; }
  .kim div { display: flex; flex-direction: column; }
  .yasakli { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding: 8px 12px; border-radius: 10px; background: rgba(224, 106, 106, 0.1); color: var(--bad); }
  h4 { margin: 8px 0 0; font-size: 14px; color: var(--gold-glow); }
  .tik { display: flex; align-items: flex-start; gap: 10px; padding: 8px 10px; border-radius: 10px; border: 1px solid var(--line); cursor: pointer; }
  .tik input { accent-color: var(--gold); width: 18px; height: 18px; margin-top: 2px; flex: none; }
  .tik span { display: flex; flex-direction: column; }
  .tik small { color: var(--muted); font-size: 12px; }
  .ic2 { margin-left: 28px; }
  .ic { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; padding-left: 28px; }
  .sebep { display: flex; flex-direction: column; gap: 4px; }
  .tehlike { background: var(--bad); color: #fff; align-self: flex-start; }
  .hareketler { display: flex; flex-direction: column; max-height: 300px; overflow: auto; }
  .h { display: flex; align-items: center; gap: 10px; padding: 5px 0; border-top: 1px solid rgba(68, 74, 81, 0.45); font-size: 13px; }
  .h span { flex: 1; }
  .h small { color: var(--dim); }
  .iyi { color: var(--good); }
  .kotu { color: var(--bad); }
  @media (max-width: 860px) {
    .duzen { grid-template-columns: 1fr; }
  }
</style>
