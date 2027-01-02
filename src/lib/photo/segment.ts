// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Arka plan silme: ONNX modeli (silueta ya da IS-Net) onnxruntime-web ile çalışır; ekran kartı (WebGPU)
// varsa onu, yoksa işlemciyi kullanır. Motor (WebAssembly) ve model ilk kullanımda bir kez indirilir.
import type { InferenceSession } from "onnxruntime-web";
import { inTauri } from "../api";
import { canvas, type Rect } from "./pipeline";

export type ModelId = "fast" | "quality";
export const MODELS: Record<ModelId, { label: string; size: number; mean: number[]; std: number[]; mb: number; hint: string }> = {
  fast: { label: "Hızlı", size: 320, mean: [0.485, 0.456, 0.406], std: [0.229, 0.224, 0.225], mb: 44, hint: "Videolar ve çoğu fotoğraf için" },
  quality: { label: "Kaliteli", size: 1024, mean: [0.5, 0.5, 0.5], std: [1, 1, 1], mb: 178, hint: "Saç ve kürk gibi ince kenarlar" },
};
/** Modelleri çalıştıran motor: kurulumda yok, ilk kullanımda modelle birlikte iner. */
export const MOTOR = { id: "motor", mb: 29 };
const FILES: Record<string, string> = { motor: "motor.wasm", fast: "silueta.onnx", quality: "isnet-general-use.onnx" };

async function bytes(id: string): Promise<ArrayBuffer> {
  if (!inTauri) {
    const r = await fetch(`/__gmid_models/${FILES[id]}`);
    if (!r.ok) throw new Error("Model yok (deneme)");
    return r.arrayBuffer();
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<ArrayBuffer>("sticker_asset", { id });
}

type Ort = typeof import("onnxruntime-web/webgpu");
let ortP: Promise<Ort> | null = null;
const sessions = new Map<ModelId, Promise<InferenceSession>>();

function ort() {
  ortP ??= (async () => {
    const o = await import("onnxruntime-web/webgpu");
    o.env.wasm.numThreads = 1;
    o.env.logLevel = "error";
    o.env.wasm.wasmBinary = await bytes(MOTOR.id);
    return o;
  })().catch((e) => {
    ortP = null;
    throw e;
  });
  return ortP;
}

type GpuNav = { gpu?: { requestAdapter(): Promise<unknown> } };
let gpuP: Promise<boolean> | null = null;
/** Ekran kartı (WebGPU) gerçekten kullanılabilir mi. */
export function gpuReady() {
  gpuP ??= (async () => {
    try {
      return !!(await (navigator as unknown as GpuNav).gpu?.requestAdapter());
    } catch {
      return false;
    }
  })();
  return gpuP;
}

function session(id: ModelId) {
  let s = sessions.get(id);
  if (!s) {
    s = (async () => {
      const o = await ort();
      const model = new Uint8Array(await bytes(id));
      const gpu = await gpuReady();
      try {
        return await o.InferenceSession.create(model, { executionProviders: gpu ? ["webgpu", "wasm"] : ["wasm"] });
      } catch {
        return await o.InferenceSession.create(model, { executionProviders: ["wasm"] });
      }
    })();
    s.catch(() => sessions.delete(id));
    sessions.set(id, s);
  }
  return s;
}

/** Modelin ham çıktısı: S×S, 0–1 arası (en büyük/en küçük değere göre yayılmış). `box`: resimde hangi bölge. */
export interface Raw {
  data: Float32Array;
  S: number;
  box: Rect;
  /** Model bir nesneden emin mi. Değilse yayma gürültüyü benek benek maskeye çevirirdi: maske boş kalır. */
  found: boolean;
}

type Img = CanvasImageSource & { width: number; height: number };

export async function segment(img: Img, id: ModelId, box?: Rect): Promise<Raw> {
  const m = MODELS[id];
  const S = m.size;
  const b = box ?? { x: 0, y: 0, w: img.width, h: img.height };
  const c = canvas(S, S);
  const ctx = c.getContext("2d", { willReadFrequently: true })!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, b.x, b.y, b.w, b.h, 0, 0, S, S);
  const px = ctx.getImageData(0, 0, S, S).data;
  let max = 1;
  for (let i = 0; i < px.length; i += 4) max = Math.max(max, px[i], px[i + 1], px[i + 2]);
  const n = S * S;
  const input = new Float32Array(3 * n);
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 3; k++) input[k * n + i] = (px[i * 4 + k] / max - m.mean[k]) / m.std[k];
  }
  const o = await ort();
  const s = await session(id);
  const feeds = { [s.inputNames[0]]: new o.Tensor("float32", input, [1, 3, S, S]) };
  const out = await s.run(feeds);
  const t = out[s.outputNames[0]];
  const d = (await t.getData()) as Float32Array;
  const data = new Float32Array(d.subarray(0, n));
  for (const k of Object.keys(out)) out[k].dispose?.();
  let lo = Infinity;
  let hi = -Infinity;
  for (let i = 0; i < n; i++) {
    lo = Math.min(lo, data[i]);
    hi = Math.max(hi, data[i]);
  }
  // Bulanık, kareye sığmayan nesnede model hiçbir yerden emin olmaz (en yüksek değer ~0): o zaman yayılmaz.
  const found = hi >= 0.3;
  const span = hi - lo || 1;
  for (let i = 0; i < n; i++) data[i] = found ? (data[i] - lo) / span : 0;
  return { data, S, box: b, found };
}

/**
 * Ham çıktıdan resim boyutunda maske (beyaz, saydamlık = maske). `edge` 0 (yumuşak) – 100 (keskin):
 * keskinleştikçe yarı saydam kenarlar daralır.
 */
export function maskFrom(raw: Raw, W: number, H: number, edge: number): HTMLCanvasElement {
  const { S, data, box } = raw;
  const sm = canvas(S, S);
  const sctx = sm.getContext("2d")!;
  const im = sctx.createImageData(S, S);
  const half = 0.5 - (edge / 100) * 0.42;
  const lo = 0.5 - half;
  const hi = 0.5 + half;
  for (let i = 0; i < S * S; i++) {
    let a = (data[i] - lo) / (hi - lo);
    a = a < 0 ? 0 : a > 1 ? 1 : a;
    im.data[i * 4] = 255;
    im.data[i * 4 + 1] = 255;
    im.data[i * 4 + 2] = 255;
    im.data[i * 4 + 3] = a * 255;
  }
  sctx.putImageData(im, 0, 0);
  const out = canvas(W, H);
  const ctx = out.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(sm, box.x, box.y, box.w, box.h);
  return out;
}

export async function assetsReady(): Promise<Record<string, boolean>> {
  if (!inTauri) return { motor: true, fast: true, quality: true };
  const { invoke } = await import("@tauri-apps/api/core");
  const l = await invoke<{ id: string; ready: boolean }[]>("sticker_status");
  return Object.fromEntries(l.map((x) => [x.id, x.ready]));
}

export async function download(ids: string[]) {
  if (!inTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("sticker_download", { ids: [MOTOR.id, ...ids] });
}
