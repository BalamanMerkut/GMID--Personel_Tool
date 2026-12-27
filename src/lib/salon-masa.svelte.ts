// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Rulet, Okey, Tavla ve Emlak'ın ortak masa akışı. Oyuna girince doğrudan bir masa açılır: oturduğun masa,
// yoksa oturulabilir açık bir masa (izleyerek), o da yoksa boş masanın kendisi. Oturup oturmamaya masada karar
// verilir; boş masaya oturunca gerçek oda açılır. Masa açıkken saniyede bir ve başkası oynadığı an yenilenir.
import { odaAc, odaGetir, odaHamle, odaListe, type LobiOda, type OdaCevap, type OdaOyunu } from "./salon-oda";
import { masadayim } from "./siram";
import { BaglantiYok, wsEk } from "./social.svelte";
import { notify } from "./toast.svelte";

/** Şu an oturulabilir mi: boş koltuk var ve (rulet ve blackjack dışında) oyun sürmüyor. Okeyde, tavlada, satrançta, damada ve Dost Kazığı'nda bilgisayarın yerine de oturulur. */
export function oturulur(oyun: OdaOyunu, o: LobiOda): boolean {
  if (oyun !== "rulet" && oyun !== "bjmasa" && o.oynaniyor) return false;
  return o.koltuklar.some((k) => !k || ((oyun === "okey" || oyun === "okey101" || oyun === "tavla" || oyun === "kazik" || oyun === "satranc" || oyun === "dama") && k.bot));
}

type Secenek<T> = {
  altin: (n: number) => void;
  /** Bakılan masanın yeni hâli; `onceki` yoksa masa yeni açıldı. */
  geldi?: (yeni: T, onceki: T | null) => void;
  /** Boş masaya oturunca açılacak odanın ayarları (giriş, tur…). */
  ayar?: () => Record<string, unknown>;
  /** Önce bu masaya bakılır (davetten ya da "Açık masalar"dan gelindi). */
  masa?: number | null;
};

export class OdaMasasi<T extends object> {
  odalar = $state.raw<LobiOda[]>([]);
  /** Bakılan oda. null iken `oda` boş masanın önizlemesidir. */
  odaId = $state<number | null>(null);
  oda = $state.raw<T | null>(null);
  sahip = $state(false);
  mesgul = $state(false);
  /** İlk liste geldi. */
  yuklendi = $state(false);
  /** Otururken açılan "Masalar" listesi (otururken gizlidir, ayaktayken hep görünür). */
  listeAcik = $state(false);
  zaman = $state(Date.now());
  alindi = $state(Date.now());
  /** Başka oyunun masasında oturuyorsa o masa (burada oturmadan önce kalkması gerekir). */
  baska = $state.raw<{ id: number; oyun: OdaOyunu } | null>(null);
  readonly onizleme = $derived(this.odaId === null && this.oda !== null);
  readonly bakilan = $derived(this.odalar.find((o) => o.id === this.odaId) ?? null);
  /** Masa kendisi seçilsin mi: ilk açılışta ve masadan kalkınca; kişi boş masayı seçtiyse hayır. */
  #sec = true;
  #sayac = 0;
  #ekranda = false;
  #istenen: number | null = null;
  /** İsteklerin sırası: yavaş internette sonradan gelen eski cevap yenisinin üstüne yazmasın. */
  #istek = 0;
  #yazilan = 0;

  constructor(
    readonly oyun: OdaOyunu,
    private s: Secenek<T>,
  ) {
    this.#istenen = s.masa ?? null;
  }

  /** `onMount` içinden: yenilemeyi başlatır, durduran işlevi döndürür. */
  baslat(saat = 250): () => void {
    this.#ekranda = true;
    void this.liste();
    const t = setInterval(() => (this.zaman = Date.now()), saat);
    const y = setInterval(() => {
      if (this.mesgul) return;
      const listeyeBak = this.odaId === null || ((this.listeAcik || !this.#oturuyor) && this.#sayac++ % 3 === 2);
      if (this.odaId !== null) void this.getir();
      if (listeyeBak) void this.liste();
    }, 1000);
    // Masada biri oynadı: sıradaki yenileme beklenmez.
    const oynandi = (v: Record<string, unknown>) => {
      if (v.tip === "masa" && v.masa === this.odaId && !this.mesgul) void this.getir();
    };
    wsEk.add(oynandi);
    return () => {
      this.#ekranda = false;
      masadayim(null);
      wsEk.delete(oynandi);
      clearInterval(t);
      clearInterval(y);
    };
  }

  /** Bakılan masada koltuğum var mı. */
  get #oturuyor(): boolean {
    const o = this.oda as { ben?: number | null; oturdum?: boolean } | null;
    return this.odaId !== null && (o?.oturdum ?? (o?.ben ?? null) !== null);
  }
  get oturuyor(): boolean {
    return this.#oturuyor;
  }

  hata(e: unknown) {
    notify(String((e as Error).message ?? e), "coin");
  }

  async liste() {
    try {
      const v = await odaListe<T>(this.oyun);
      if (this.mesgul) return;
      this.odalar = v.odalar;
      this.s.altin(v.altin);
      this.baska = v.benim && v.benim_oyun && v.benim_oyun !== this.oyun ? { id: v.benim, oyun: v.benim_oyun } : null;
      if (v.benim && v.benim_oyun === this.oyun && this.odaId !== v.benim) return void (await this.git(v.benim));
      if (this.odaId !== null) return;
      const istenen = this.#istenen;
      this.#istenen = null;
      if (istenen !== null) {
        if (v.odalar.some((o) => o.id === istenen)) return void (await this.git(istenen));
        notify("O masa kapanmış", "users");
      }
      // Boş masanın başındayken arkadaşı masa açarsa o masa gelir (kendi masasını kurmak isteyene dokunulmaz).
      const m = this.#sec ? v.odalar.find((o) => oturulur(this.oyun, o)) : undefined;
      if (m) await this.git(m.id);
      else {
        this.oda = v.bos ?? null;
        this.sahip = false;
      }
    } catch (e) {
      // Sunucu kapalıyken her saniye uyarı çıkmasın: sahnedeki kart söylüyor.
      if (!this.oda && !(e instanceof BaglantiYok)) this.hata(e);
    } finally {
      this.yuklendi = true;
    }
  }

  /** Masayı açar (oturmadan bakar). */
  async git(id: number) {
    this.odaId = id;
    this.oda = null;
    await this.getir();
  }

  /** Kendi masasını kurmak isteyen boş masaya döner. */
  bosMasa() {
    this.odaId = null;
    this.oda = null;
    this.#sec = false;
    void this.liste();
  }

  async getir() {
    const id = this.odaId;
    if (id === null) return;
    const no = ++this.#istek;
    try {
      const v = await odaGetir<T>(id);
      if (this.odaId === id && !this.mesgul && no > this.#yazilan) this.#yaz(v, no);
    } catch (e) {
      // Kısa kopmada masa ekranda kalır, bağlantı gelince kaldığı yerden sürer.
      if (this.odaId !== id || (e instanceof BaglantiYok && this.oda)) return;
      const oturuyordum = this.#oturuyor;
      this.odaId = null;
      this.oda = null;
      this.#sec = true;
      if (oturuyordum) this.hata(e);
      void this.liste();
    }
  }

  #yaz(v: OdaCevap<T>, no: number) {
    this.#yazilan = no;
    this.s.altin(v.altin);
    if (!v.oda) {
      this.odaId = null;
      this.oda = null;
      this.#sec = true;
      void this.liste();
      return;
    }
    const onceki = this.odaId === v.id ? this.oda : null;
    this.odaId = v.id;
    // Ekran kapandıktan sonra gelen son cevap "masaya bakıyor" saydırmasın.
    if (this.#ekranda) masadayim(`${this.oyun}-${v.id}`);
    this.oda = v.oda;
    this.sahip = !!v.sahip;
    this.alindi = this.zaman = Date.now();
    this.s.geldi?.(v.oda, onceki);
  }

  async #yap(f: () => Promise<OdaCevap<T>>): Promise<boolean> {
    if (this.mesgul) return false;
    this.mesgul = true;
    let v: OdaCevap<T>;
    try {
      v = await f();
    } catch (e) {
      this.hata(e);
      return false;
    } finally {
      this.mesgul = false;
    }
    this.#yaz(v, ++this.#istek);
    return true;
  }

  /** Oturunca liste kapanır: masaya yer açılsın. */
  async #oturma(f: () => Promise<OdaCevap<T>>): Promise<boolean> {
    const oldu = await this.#yap(f);
    if (oldu) {
      this.listeAcik = false;
      void this.liste();
    }
    return oldu;
  }

  /** Yeni oda açar ve ilk koltuğa oturur. */
  yeni = () => this.#oturma(() => odaAc<T>(this.oyun, this.s.ayar?.() ?? {}));
  katil = (id: number, yer: number | null = null) => this.#oturma(() => odaHamle<T>(id, "otur", yer === null ? {} : { yer }));
  /** Bakılan masaya oturur; boş masaysa odayı açar. */
  otur = (yer: number | null = null) => (this.odaId === null ? this.yeni() : this.katil(this.odaId, yer));
  hamle = async (eylem: string, ek: Record<string, unknown> = {}) => {
    const id = this.odaId;
    return id === null ? false : this.#yap(() => odaHamle<T>(id, eylem, ek));
  };
}
