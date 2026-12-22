<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Sorun bildir: giriş yapıldıysa doğrudan bağlı GMID sunucusunun yöneticisine; yoksa (ya da istenirse) tek zip,
  // özet panoya, GMID Discord'u açılır.
  import { api } from "../api";
  import { community, joinDiscord } from "../community.svelte";
  import Icon from "../Icon.svelte";
  import { gecici, istek, sosyal } from "../social.svelte";
  import { notify } from "../toast.svelte";

  let text = $state("");
  let logs = $state(true);
  let busy = $state(false);
  let gitti = $state(false);

  async function yolla() {
    busy = true;
    try {
      const b = await api.report.brief(logs);
      await istek("POST", "/api/rapor", { metin: text, bilgi: b.info, gunluk: b.log });
      gitti = true;
      text = "";
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    } finally {
      busy = false;
    }
  }
  let done = $state<{ path: string; summary: string } | null>(null);

  async function create() {
    busy = true;
    try {
      done = await api.report.create(text, logs);
      try {
        await navigator.clipboard.writeText(done.summary);
        notify("Rapor hazır · özet panoya kopyalandı", "check");
      } catch {
        notify("Rapor hazır", "check");
      }
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel rep">
  <h3 class="h2"><Icon name="flag" />Sorun bildir</h3>
  {#if gitti}
    <div class="ok">
      <Icon name="check" size={18} />
      <div><b>Raporun ulaştı.</b><span class="sub small">Sorun çözüldü olarak işaretlenince, GMID Tool açıksa haber gelir.</span></div>
    </div>
    <div class="row"><button class="btn ghost" onclick={() => (gitti = false)}>Yeni rapor</button></div>
  {:else if done}
    <div class="ok">
      <Icon name="check" size={18} />
      <div>
        <b>Rapor hazır.</b>
        <span class="sub small">
          Klasörde açıldı. Özet panoya kopyalandı: {community.discord ? "GMID Discord'unda yapıştır (Ctrl+V) ve zip dosyasını sürükleyip bırak." : "Bana gönderirken yapıştır ve zip dosyasını ekle."}
        </span>
      </div>
    </div>
    <div class="row">
      {#if community.discord}<button class="btn" onclick={joinDiscord}><Icon name="discord" size={15} />GMID Discord'u aç</button>{/if}
      <button class="btn ghost" onclick={() => (done = null, text = "")}>Yeni rapor</button>
    </div>
  {:else}
    <p class="sub small">
      Bir şey bozulduysa ne olduğunu ve o sırada ne yaptığını kısaca yaz.
      {sosyal.anahtar
        ? `Yazdığın, sürüm, Windows bilgisi ve seçersen günlüğün son satırları ${gecici(sosyal.sunucu) ? "bağlı olduğun arkadaşının" : "bağlı olduğun"} GMID sunucusunun yöneticisine gider.`
        : "Sürüm, Windows bilgisi ve günlük dosyası tek bir zip'e konur."} Windows kullanıcı klasörünün yolu gizlenir.
    </p>
    <textarea bind:value={text} rows="3" placeholder="Ör. Oyun paneli açılınca oyun küçülüyor (VALORANT, kenarlıksız)…"></textarea>
    <div class="spread">
      <label class="chk"><input type="checkbox" bind:checked={logs} />Günlük dosyasını ekle (önerilir)</label>
      <span class="row">
        <button class="btn" class:ghost={!!sosyal.anahtar} disabled={busy} onclick={create}><Icon name="folder" size={15} />{sosyal.anahtar ? "Dosya olarak hazırla" : busy ? "Hazırlanıyor…" : "Raporu hazırla"}</button>
        {#if sosyal.anahtar}<button class="btn" disabled={busy || !text.trim()} onclick={yolla}><Icon name="flag" size={15} />{busy ? "Gönderiliyor…" : "Yöneticiye gönder"}</button>{/if}
      </span>
    </div>
  {/if}
</section>

<style>
  .rep { display: flex; flex-direction: column; gap: 10px; }
  .h2 { margin: 0; }
  p { margin: 0; }
  textarea { width: 100%; resize: vertical; background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 10px; color: var(--text); font: inherit; }
  .spread { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .chk { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }
  .chk input { accent-color: var(--gold); }
  .ok { display: flex; gap: 10px; color: var(--good); }
  .ok div { display: flex; flex-direction: column; gap: 2px; color: var(--text); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
