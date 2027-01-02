// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

/** Kurulum küçük kalsın: büyük ya da hiç okunmayan dosyalar pakete girmez. */
function kucukPaket(): Plugin {
  const MOTOR = "ort-wasm-simd-threaded.asyncify.wasm";
  return {
    name: "kucuk-paket",
    enforce: "pre",
    // Arka plan silme motoru (29 MB) ilk kullanımda iner (sticker.rs). Paket yükseltilip oradaki özet unutulursa derleme durur.
    buildStart() {
      const ozet = createHash("sha256").update(readFileSync(`node_modules/onnxruntime-web/dist/${MOTOR}`)).digest("hex");
      const surum = JSON.parse(readFileSync("node_modules/onnxruntime-web/package.json", "utf8")).version;
      const rs = readFileSync("src-tauri/src/sticker.rs", "utf8");
      if (!rs.includes(ozet) || !rs.includes(`onnxruntime-web@${surum}/`)) this.error(`sticker.rs: "motor" adresi ya da özeti eski (${surum}, ${ozet})`);
    },
    transform(code, id) {
      if (id.includes("onnxruntime-web") && code.includes(MOTOR)) {
        const yeni = code.replaceAll(`new URL("${MOTOR}",import.meta.url).href`, `"${MOTOR}"`);
        if (yeni === code) this.error("onnxruntime-web değişmiş: motor yine pakete girecek");
        return { code: yeni, map: null };
      }
      // WebView2 woff2 okur; eski tarayıcılar için gelen .woff kopyaları hiç kullanılmaz.
      if (id.includes("@fontsource") && id.endsWith(".css")) return { code: code.replace(/,\s*url\([^)]*\.woff\)\s*format\((['"])woff\1\)/g, ""), map: null };
    },
  };
}

// Tauri geliştirme sunucusu sabit portta çalışır; hata ekranı Tauri'nin kendi
// hatalarını gizlemesin diye clearScreen kapalı.
export default defineConfig({
  plugins: [kucukPaket(), svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  // Arka plan silme: motorun adresi yukarıda değişir; ön paketlemeye girmesin.
  optimizeDeps: { exclude: ["onnxruntime-web"] },
  // Telif bildirimi (/*! ... */) paketlenen dosyada da kalsın.
  esbuild: { legalComments: "eof" },
  build: {
    target: "es2022",
    // Windows'ta WebView2 (Chromium) kullanıldığı için modern çıktı yeterli.
    minify: "esbuild",
    sourcemap: false,
  },
});
