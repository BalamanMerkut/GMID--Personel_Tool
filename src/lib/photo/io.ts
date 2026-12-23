// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Fotoğraf açma, kaydetme ve panoya kopyalama.
import { inTauri } from "../api";

export const OPEN_EXT = ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "avif", "ico", "tif", "tiff", "heic", "heif", "tga"];

export function isImage(path: string) {
  return OPEN_EXT.includes(path.split(".").pop()?.toLowerCase() ?? "");
}

/** Deneme (tarayıcı) için renkli örnek resim. */
async function sample(name: string): Promise<Blob> {
  const c = document.createElement("canvas");
  c.width = 1600;
  c.height = 1067;
  const x = c.getContext("2d")!;
  const seed = [...name].reduce((a, ch) => a + ch.charCodeAt(0), 0);
  const g = x.createLinearGradient(0, 0, 1600, 1067);
  g.addColorStop(0, `hsl(${seed % 360} 70% 55%)`);
  g.addColorStop(1, `hsl(${(seed * 3) % 360} 60% 25%)`);
  x.fillStyle = g;
  x.fillRect(0, 0, 1600, 1067);
  x.fillStyle = "rgba(255,255,255,.85)";
  x.beginPath();
  x.arc(1150, 330, 160, 0, Math.PI * 2);
  x.fill();
  x.fillStyle = "rgba(10,20,30,.6)";
  x.beginPath();
  x.moveTo(0, 1067);
  x.lineTo(500, 520);
  x.lineTo(900, 860);
  x.lineTo(1250, 600);
  x.lineTo(1600, 1067);
  x.fill();
  return new Promise((r) => c.toBlob((b) => r(b!), "image/png"));
}

export async function readBlob(path: string): Promise<Blob> {
  if (!inTauri) return sample(path);
  const { invoke } = await import("@tauri-apps/api/core");
  const buf = await invoke<ArrayBuffer>("photo_read", { path });
  return new Blob([buf]);
}

export async function loadImage(path: string): Promise<ImageBitmap> {
  return blobToBitmap(await readBlob(path));
}

export function blobToBitmap(b: Blob) {
  return createImageBitmap(b, { imageOrientation: "from-image" });
}

export async function pickImages(multiple: boolean): Promise<string[]> {
  if (!inTauri) return multiple ? ["C:\\Resimler\\deniz.jpg", "C:\\Resimler\\dağ.jpg", "C:\\Resimler\\kedi.jpg", "C:\\Resimler\\şehir.jpg"] : ["C:\\Resimler\\deniz.jpg"];
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ multiple, directory: false, title: "Fotoğraf seç", filters: [{ name: "Resim", extensions: OPEN_EXT }] });
  return Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
}

export type Format = "png" | "jpg" | "webp";

export function toBlob(c: HTMLCanvasElement, fmt: Format, quality: number): Promise<Blob> {
  const type = fmt === "jpg" ? "image/jpeg" : `image/${fmt}`;
  // JPG saydamlık tutmaz; tarayıcı saydam yerleri siyaha boyar. Beyaz zemine konur.
  if (fmt === "jpg") {
    const z = document.createElement("canvas");
    z.width = c.width;
    z.height = c.height;
    const x = z.getContext("2d")!;
    x.fillStyle = "#fff";
    x.fillRect(0, 0, z.width, z.height);
    x.drawImage(c, 0, 0);
    c = z;
  }
  return new Promise((r, j) => c.toBlob((b) => (b ? r(b) : j(new Error("Resim oluşturulamadı"))), type, quality));
}

/** `maxBytes` verildiyse sınırın altına inene kadar kaliteyi düşürür (PNG ise WEBP'e geçmez, olduğu gibi döner). */
export async function encode(c: HTMLCanvasElement, fmt: Format, quality: number, maxBytes = 0): Promise<{ blob: Blob; quality: number }> {
  let q = quality;
  let blob = await toBlob(c, fmt, q);
  while (maxBytes && blob.size > maxBytes && fmt !== "png" && q > 0.3) {
    q = Math.round((q - 0.08) * 100) / 100;
    blob = await toBlob(c, fmt, q);
  }
  return { blob, quality: q };
}

/** Kaydet penceresi açar ve yazar. Vazgeçilirse `null`. */
export function saveAs(blob: Blob, suggested: string, fmt: Format): Promise<string | null> {
  return kaydet(blob, suggested, fmt.toUpperCase(), fmt === "jpg" ? ["jpg", "jpeg"] : [fmt]);
}
export const savePdf = (blob: Blob, suggested: string) => kaydet(blob, suggested, "PDF", ["pdf"]);

async function kaydet(blob: Blob, suggested: string, ad: string, extensions: string[]): Promise<string | null> {
  if (!inTauri) {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = suggested;
    a.click();
    return suggested;
  }
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({ title: "Kaydet", defaultPath: suggested, filters: [{ name: ad, extensions }] });
  if (!path) return null;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("photo_save", new Uint8Array(await blob.arrayBuffer()), { headers: { path: encodeURIComponent(path) } });
  return path;
}

export async function copyImage(c: HTMLCanvasElement) {
  const png = await toBlob(c, "png", 1);
  await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
}

export function stem(path: string) {
  const n = path.split(/[\\/]/).pop() ?? "foto";
  return n.replace(/\.[^.]+$/, "") || "foto";
}

export function sizeText(b: number) {
  if (b >= 1e6) return `${(b / 1e6).toFixed(1).replace(".", ",")} MB`;
  return `${Math.max(1, Math.round(b / 1e3))} KB`;
}
