#!/usr/bin/env python3
# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
"""Reklam engelleyici kurallarını yeniler (geliştirici aracı; kullanıcı çalıştırmaz).

Kaynak: AdGuard'ın hazır Chrome kural setleri (npm: @adguard/dnr-rulesets, GPL-3.0) ve siteleri bozmamak için
reklam dosyalarının yerine konan boş dosyalar (npm: @adguard/scriptlets, GPL-3.0).

    npm pack @adguard/dnr-rulesets @adguard/scriptlets   (iki .tgz'yi ayrı klasörlere aç)
    python3 eklenti/reklam/guncelle.py <dnr-rulesets/package> <scriptlets/package>

Çıktı: eklenti/reklam/genel.json.gz (AdGuard Temel: reklamlar), tr.json.gz (AdGuard Türkçe),
eklenti/web-accessible-resources/redirects/*. Uygulama eklentiyi kurarken .gz'leri açar.
"""
import gzip, json, shutil, sys
from pathlib import Path

SETS = {"genel": 2, "tr": 13}
HERE = Path(__file__).resolve().parent
OUT_RED = HERE.parent / "web-accessible-resources" / "redirects"


def clean(rules):
    out = []
    for r in rules:
        t = r["action"]["type"]
        # Başlık değiştiren kurallar (CSP ekleme vb.) alınmaz: sitelerde beklenmedik bozulma yapabiliyor.
        if t == "modifyHeaders":
            continue
        if t == "block" and r["condition"].get("urlFilter") == "dummy.rule.adguard.com":
            continue
        out.append({k: v for k, v in r.items() if k != "metadata"})
    return out


def main(dnr, scr):
    base = Path(dnr) / "dist/filters/chromium-mv3/declarative"
    used, top = set(), 0
    for name, fid in SETS.items():
        rules = clean(json.load(open(base / f"ruleset_{fid}/ruleset_{fid}.json")))
        for r in rules:
            top = max(top, r.get("priority", 1))
            red = r["action"].get("redirect", {})
            if "extensionPath" in red:
                used.add(red["extensionPath"].rsplit("/", 1)[1])
        data = json.dumps(rules, separators=(",", ":"), ensure_ascii=False).encode()
        (HERE / f"{name}.json.gz").write_bytes(gzip.compress(data, 9, mtime=0))
        print(f"{name}: {len(rules)} kural, {len(data) // 1024} KB")
    OUT_RED.mkdir(parents=True, exist_ok=True)
    for f in sorted(used):
        shutil.copy(Path(scr) / "dist/redirect-files" / f, OUT_RED / f)
    print(f"{len(used)} yedek dosya; en yüksek öncelik {top}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
