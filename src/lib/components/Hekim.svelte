<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "Bilgisayarın oyuna hazır mı?": oyunu yavaşlatan sık görülen ayarları bulur, düzeltmesini gösterir.
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { notify } from "../toast.svelte";
  import type { HekimRapor } from "../types";
  import Bilgi from "./Bilgi.svelte";

  let r = $state<HekimRapor | null>(null);
  let bakiyor = $state(false);
  let mesgul = $state("");
  let iyiler = $state(false);

  const sorunlar = $derived(r?.bulgular.filter((b) => b.onem !== "iyi") ?? []);
  const yolunda = $derived(r?.bulgular.filter((b) => b.onem === "iyi") ?? []);
  const yuzde = (v: number) => `%${v.toFixed(1).replace(".", ",")}`;

  async function bak() {
    bakiyor = true;
    try {
      r = await api.fps.hekim();
    } catch (e) {
      notify(String(e), "info");
    } finally {
      bakiyor = false;
    }
  }

  async function duzelt(id: string) {
    mesgul = id;
    try {
      await api.fps.hekimYap(id);
      // Bunlar hemen değişir; öbürleri Windows'un kendi sayfasını açar.
      if (id === "xbox" || id === "guc") {
        notify(id === "xbox" ? "Xbox arka plan kaydı kapandı" : "Güç planı: Dengeli", "check");
        await bak();
      }
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = "";
    }
  }
</script>

<section class="panel hekim">
  <div class="ust">
    <div class="yz">
      <h3 class="h2"><Icon name="monitor" />Bilgisayarın oyuna hazır mı?</h3>
      <p class="sub small">
        Oyunu yavaşlatan sık görülen ayarlara bakar; birkaç saniye sürer.<Bilgi>Ekran hızı, ekran kablosu, Xbox kaydı, güç planı, RAM,
        sıcaklık ve disk gibi şeylere bakar. Kendiliğinden hiçbir şeyi değiştirmez; sonuç bilgisayarından çıkmaz.</Bilgi>
      </p>
    </div>
    <button class="btn" class:ghost={!!r} disabled={bakiyor} onclick={bak}>{bakiyor ? "Bakılıyor…" : r ? "Yeniden bak" : "Kontrol et"}</button>
  </div>

  {#if r}
    <div class="sonuc" class:solgun={bakiyor}>
      <b class="karar" class:temiz={!sorunlar.length}>
        <Icon name={sorunlar.length ? "info" : "check"} size={18} />
        {sorunlar.length ? `${sorunlar.length} şey oyununu yavaşlatıyor olabilir` : r.bulgular.length ? "Bilgisayarın oyuna hazır" : "Bilgisayar okunamadı"}
      </b>
      {#each sorunlar as b (b.id)}
        <div class="li {b.onem}">
          <span class="nokta" aria-hidden="true"></span>
          <div class="tx"><b>{b.ad}</b><span class="small sub">{b.yazi}{#if b.bilgi}<Bilgi>{b.bilgi}</Bilgi>{/if}</span></div>
          {#if b.dugme}<button class="btn sm" class:ghost={b.onem !== "kotu"} disabled={!!mesgul || bakiyor} onclick={() => duzelt(b.id)}>{b.dugme}</button>{/if}
        </div>
      {/each}
      {#if yolunda.length}
        <button class="ac small" aria-expanded={iyiler} onclick={() => (iyiler = !iyiler)}><Icon name="check" size={14} />{yolunda.length} şey yolunda<span class="ok" class:acik={iyiler}><Icon name="chevr" size={14} /></span></button>
        {#if iyiler}
          <ul>{#each yolunda as b (b.id)}<li class="small"><b>{b.ad}</b><span class="sub">{b.yazi}</span></li>{/each}</ul>
        {/if}
      {/if}
      {#if r.programlar.length}
        <div class="prog">
          <b class="small">Şu an en çok yoran programlar<Bilgi>Son üç saniyenin ortalaması. Oyun açıkken bakarsan oyunun kendisi de burada görünür.</Bilgi></b>
          {#each r.programlar as p (p.ad)}
            <div class="ps small"><span>{p.ad}</span><span class="tnum sub">ekran kartı {yuzde(p.ekran)} · işlemci {yuzde(p.islemci)}</span></div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .hekim, .sonuc { display: flex; flex-direction: column; gap: 14px; }
  .sonuc { gap: 10px; transition: opacity 0.2s; }
  .solgun { opacity: 0.5; }
  .ust { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .yz { flex: 1 1 320px; display: flex; flex-direction: column; gap: 4px; }
  .yz p { margin: 0; }
  .karar { display: flex; align-items: center; gap: 8px; font-family: var(--f-display); font-size: 17px; color: var(--gold); }
  .karar.temiz { color: var(--good); }
  .li { display: flex; align-items: center; gap: 14px; padding: 11px 14px; border-radius: 12px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.025); }
  .li.kotu { border-color: rgba(229, 72, 77, 0.5); }
  .nokta { flex: none; width: 10px; height: 10px; border-radius: 50%; background: var(--gold); }
  .kotu .nokta { background: #e5484d; }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .li .btn { flex: none; }
  .ac { align-self: flex-start; display: inline-flex; align-items: center; gap: 7px; padding: 4px 0; border: 0; background: none; color: var(--good); font-weight: 600; cursor: pointer; }
  .ok { display: inline-flex; transition: transform 0.15s; }
  .ok.acik { transform: rotate(90deg); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(270px, 1fr)); gap: 6px 20px; }
  li { display: flex; flex-direction: column; }
  .prog { display: flex; flex-direction: column; gap: 5px; padding-top: 12px; border-top: 1px solid var(--line); }
  .ps { display: flex; justify-content: space-between; gap: 12px; }
</style>
