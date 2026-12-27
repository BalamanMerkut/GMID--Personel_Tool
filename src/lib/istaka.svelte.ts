// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Okey ıstakası (okey ve 101 okey ortak): iki raflı yuvalar, taşı tutup sürükleme, araya sokma, seçme ve elin sunucuyla
// eşitlenmesi. HTML5 sürükleme uygulama penceresinde çalışmadığı için işaretçi olaylarıyla yapılır.
import { ses } from "./oyunSes";

export type Kaynak = "istaka" | "deste" | "sol";
/** Bırakma yeri: ıstakada yuva numarası ya da masadaki `data-birak` adı ("at", "per-3"…). */
export type Yer = string | number;

type Secenek = {
  kilitli: () => boolean;
  /** Istaka dışına bırakılan taş. */
  birakildi: (tas: number, yer: string) => void;
  /** Ortadan ya da soldan ıstakaya sürüklendi; oldu mu. */
  cekildi: (kaynak: "deste" | "sol") => Promise<boolean>;
  /** Taşın yerini kişi elle değiştirdi. */
  elle?: () => void;
};

export class Istaka {
  yuva = $state<(number | null)[]>([]);
  secili = $state<number | null>(null);
  /** Fareyle tutulan taş. `tas` null: ortadan çekiliyor (kapalı). */
  elde = $state<{ tas: number | null; kaynak: Kaynak; x: number; y: number; bx: number; by: number; tasindi: boolean } | null>(null);
  /** Bırakılınca ne olacağı. */
  hedef = $state<Yer | null>(null);
  /** Rafların kutusu (`bind:this`). */
  kutu = $state<HTMLElement>();
  /** Sürükleme bitince gelen tıklama yutulur. */
  tikYut = false;
  /** Çekilen taşın konacağı yuva (sürükleyip bıraktığın yer). */
  #gelecek: number | null = null;

  constructor(
    readonly en: number,
    private s: Secenek,
  ) {
    this.yuva = Array(en * 2).fill(null);
  }

  yerlestir(y: (number | null)[]) {
    this.yuva = y;
    this.secili = null;
  }

  /** Sunucudaki elle eşitler: giden taşlar kalkar, gelen taş sağ uca (ya da bırakılan yere) konur. */
  esitle(el: number[]) {
    const var_ = new Set(el);
    const y = this.yuva.map((t) => (t !== null && var_.has(t) ? t : null));
    const yerde = new Set(y);
    for (const t of el) {
      if (yerde.has(t)) continue;
      let i = -1;
      if (this.#gelecek !== null) {
        this.#yerAc(y, this.#gelecek);
        if (y[this.#gelecek] === null) i = this.#gelecek;
        this.#gelecek = null;
      }
      for (let j = this.en - 1; j >= 0 && i < 0; j--) if (y[j] === null) i = j;
      for (let j = this.en * 2 - 1; j >= this.en && i < 0; j--) if (y[j] === null) i = j;
      if (i >= 0) y[i] = t;
    }
    if (this.secili !== null && !var_.has(this.secili)) this.secili = null;
    this.yuva = y;
  }

  /** Dolu yuvayı boşaltır: aynı raftaki taşları en yakın boşluğa doğru birer kaydırır (gerçek ıstakadaki gibi). */
  #yerAc(y: (number | null)[], i: number) {
    if (y[i] === null) return;
    const [bas, son] = i < this.en ? [0, this.en - 1] : [this.en, this.en * 2 - 1];
    let [sag, sol] = [i, i];
    while (sag <= son && y[sag] !== null) sag++;
    while (sol >= bas && y[sol] !== null) sol--;
    if (sag <= son && (sol < bas || sag - i <= i - sol)) for (let j = sag; j > i; j--) [y[j], y[j - 1]] = [y[j - 1], null];
    else if (sol >= bas) for (let j = sol; j < i; j++) [y[j], y[j + 1]] = [y[j + 1], null];
  }

  /** Istakada taşı yuvaya taşır; yuva doluysa araya girer. */
  tasi(t: number, i: number) {
    const j = this.yuva.indexOf(t);
    if (j < 0 || j === i) return;
    const y = [...this.yuva];
    y[j] = null;
    this.#yerAc(y, i);
    if (y[i] !== null) y[j] = y[i];
    y[i] = t;
    this.yuva = y;
    this.s.elle?.();
    ses("tas");
  }

  tik(i: number) {
    if (this.tikYut) return;
    const t = this.yuva[i];
    if (t !== null) this.secili = this.secili === t ? null : t;
    else if (this.secili !== null) {
      this.tasi(this.secili, i);
      this.secili = null;
    }
  }

  tut(e: PointerEvent, kaynak: Kaynak, tas: number | null) {
    if (e.button !== 0 || this.s.kilitli()) return;
    (e.target as HTMLElement).releasePointerCapture?.(e.pointerId);
    this.elde = { tas, kaynak, x: e.clientX, y: e.clientY, bx: e.clientX, by: e.clientY, tasindi: false };
  }

  /** Noktanın altındaki bırakma yeri; ıstakada en yakın yuva. */
  #yerBul(x: number, y: number): Yer | null {
    const k = this.kutu?.getBoundingClientRect();
    if (k && x > k.left - 12 && x < k.right + 12 && y > k.top - 24 && y < k.bottom + 12) {
      let [en, uzak] = [0, Infinity];
      this.kutu!.querySelectorAll(".yuva").forEach((el, i) => {
        const r = el.getBoundingClientRect();
        const d = Math.hypot(x - (r.left + r.right) / 2, y - (r.top + r.bottom) / 2);
        if (d < uzak) [en, uzak] = [i, d];
      });
      return en;
    }
    if (this.elde?.kaynak !== "istaka") return null;
    return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-birak]")?.dataset.birak ?? null;
  }

  kaydir = (e: PointerEvent) => {
    const f = this.elde;
    if (!f || (!f.tasindi && Math.hypot(e.clientX - f.bx, e.clientY - f.by) < 6)) return;
    this.elde = { ...f, x: e.clientX, y: e.clientY, tasindi: true };
    this.hedef = this.#yerBul(e.clientX, e.clientY);
  };

  birak = (e: PointerEvent) => {
    const f = this.elde;
    const ne = f?.tasindi ? this.#yerBul(e.clientX, e.clientY) : null;
    this.vazgec();
    if (!f?.tasindi) return;
    this.tikYut = true;
    setTimeout(() => (this.tikYut = false));
    if (ne === null) return;
    if (f.kaynak !== "istaka") {
      if (typeof ne !== "number") return;
      this.#gelecek = ne;
      void this.s.cekildi(f.kaynak).then((oldu) => !oldu && (this.#gelecek = null));
    } else if (typeof ne === "number") this.tasi(f.tas!, ne);
    else this.s.birakildi(f.tas!, ne);
  };

  vazgec = () => {
    this.elde = this.hedef = null;
  };
}
