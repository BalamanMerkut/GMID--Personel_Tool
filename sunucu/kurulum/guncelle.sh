#!/usr/bin/env bash
# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
# GMID sunucusunu GitHub'daki en son sürüme günceller; ayarlar ve veritabanı korunur.
#   sudo gmid-guncelle             → şimdi güncelle (yeni sürüm yoksa bir şey yapmaz)
#   gmid-guncelle --otomatik       → zamanlayıcının çağırdığı hali (aynısı, sessiz; müzik çalıyorsa bitmesini bekler)
#   gmid-guncelle --istek          → GMID Tool'daki "Şimdi güncelle" (sunucu istek dosyası bırakır)
#   sudo gmid-guncelle --kur       → yalnız bu betiği, araçları ve zamanlayıcıyı kur/tazele
# Her çalışmada önce kendini ve zamanlayıcıyı (günde dört kez) tazeler. Yeni program indirilince
# SHA-256 özeti denetlenir; yeni sürüm açılmazsa eskisine dönülür.
set -euo pipefail

KIP="${1:-}"
DEPO="BalamanMerkut/GMID--Personel_Tool"
URL="https://github.com/${DEPO}/releases/latest/download/gmid-sunucu-linux-x64"
HAM="https://raw.githubusercontent.com/${DEPO}/${GMID_DAL:-HEAD}/sunucu/kurulum"
PROGRAM=/opt/gmid/gmid-sunucu

[ "$(id -u)" -eq 0 ] || { echo "sudo ile çalıştır: sudo gmid-guncelle"; exit 1; }
gecici=$(mktemp -d)
trap 'rm -rf "$gecici"' EXIT
yaz() { [ "$KIP" = "--otomatik" ] || echo "$@"; }
# Son denetimin tek satırı: GMID Tool'da yöneticiye görünür.
sonuc() { echo "$*"; printf '%s · %s\n' "$(TZ=Europe/Istanbul date '+%d.%m %H:%M:%S')" "$*" > /run/gmid-guncelle.sonuc; }
# GitHub'ın bazı adreslerine ulaşılamayabiliyor: uzun beklemeden yeniden denenir (öbür adres bulunur).
indir() { curl -fsSL --connect-timeout 8 --retry 3 --retry-connrefused --speed-limit 1000 --speed-time 30 "$@"; }
rm -f /var/lib/gmid/guncelle-iste

# ---------- kendini ve zamanlayıcıyı tazele ----------
if [ -z "${GMID_YENI:-}" ] && indir "$HAM/guncelle.sh" -o "$gecici/guncelle.sh" && bash -n "$gecici/guncelle.sh"; then
  install -m 755 "$gecici/guncelle.sh" /usr/local/bin/gmid-guncelle.yeni
  # Yeni dosya (yeni inode): şu an çalışan bu betik bozulmaz.
  mv -f /usr/local/bin/gmid-guncelle.yeni /usr/local/bin/gmid-guncelle
  # Betik değiştiyse işin geri kalanını yenisi yapsın (yeni adımlar, ör. nginx ayarı, aynı çalışmada uygulansın).
  if ! cmp -s "$gecici/guncelle.sh" "$0" 2>/dev/null; then
    rm -rf "$gecici"
    GMID_YENI=1 exec /usr/local/bin/gmid-guncelle "$@"
  fi
fi
# Şarkı indirme aracı YouTube için Deno ister (yt-dlp'yi sunucu kendisi indirir).
if [ ! -x /opt/gmid/araclar/deno ] && [ -d /opt/gmid ]; then
  install -d -m 755 /opt/gmid/araclar
  if indir https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip -o "$gecici/deno.zip" \
    && python3 -m zipfile -e "$gecici/deno.zip" "$gecici/deno"; then
    install -m 755 "$gecici/deno/deno" /opt/gmid/araclar/deno
  else
    yaz "Deno indirilemedi; /p bazı şarkıları bulamayabilir (sonraki güncellemede yeniden denenir)."
  fi
fi
if ! grep -qs "00/6" /etc/systemd/system/gmid-guncelle.timer || [ ! -f /etc/systemd/system/gmid-guncelle.path ]; then
  cat > /etc/systemd/system/gmid-guncelle.service <<'UNIT'
[Unit]
Description=GMID sunucusu: yeni sürüm varsa güncelle
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
ExecStart=/usr/local/bin/gmid-guncelle --otomatik
UNIT
  cat > /etc/systemd/system/gmid-guncelle.timer <<'UNIT'
[Unit]
Description=GMID sunucusu: günde dört kez güncelleme denetimi

[Timer]
OnCalendar=*-*-* 00/6:30
RandomizedDelaySec=20m
Persistent=true

[Install]
WantedBy=timers.target
UNIT
  # GMID Tool → "Şimdi güncelle": sunucu bu dosyayı bırakır, güncelleme yönetici olarak çalışır.
  cat > /etc/systemd/system/gmid-guncelle.path <<'UNIT'
[Unit]
Description=GMID sunucusu: uygulamadan istenen güncelleme

[Path]
PathExists=/var/lib/gmid/guncelle-iste
Unit=gmid-guncelle-istek.service

[Install]
WantedBy=multi-user.target
UNIT
  cat > /etc/systemd/system/gmid-guncelle-istek.service <<'UNIT'
[Unit]
Description=GMID sunucusu: uygulamadan istenen güncelleme

[Service]
Type=oneshot
ExecStart=/usr/local/bin/gmid-guncelle --istek
UNIT
  systemctl daemon-reload
  KIP_AC=1
  yaz "Otomatik güncelleme açıldı (günde dört kez, yalnız yeni sürüm varsa)."
fi
# Yarım kalan bir taşıma zamanlayıcıyı kapatmış olabilir: kurulumda yeniden açılır.
if [ -n "${KIP_AC:-}" ] || [ "$KIP" = "--kur" ]; then
  systemctl enable gmid-guncelle.timer gmid-guncelle.path >/dev/null 2>&1
  systemctl restart gmid-guncelle.timer gmid-guncelle.path
fi

# ---------- nginx: klip yükleme sınırı (eski kurulumlarda yoktu; yalnız GMID'in kendi dosyası) ----------
for NG in /etc/nginx/sites-available/gmid-sunucu /etc/nginx/conf.d/gmid-sunucu.conf; do
  [ -f "$NG" ] && command -v nginx >/dev/null || continue
  grep -q client_max_body_size "$NG" && continue
  grep -q "proxy_read_timeout 3600s;" "$NG" || continue
  cp -f "$NG" "$gecici/nginx-yedek"
  sed -i 's/^\( *\)proxy_read_timeout 3600s;/&\n\1client_max_body_size 64m;/' "$NG"
  if nginx -t >/dev/null 2>&1; then
    systemctl reload nginx && yaz "nginx: klip yükleme sınırı 64 MB yapıldı."
  else
    cp -f "$gecici/nginx-yedek" "$NG"
    yaz "nginx ayarı denetimden geçmedi; dokunulmadı."
  fi
done
[ "$KIP" = "--kur" ] && exit 0

# ---------- yeni sürüm var mı? ----------
indir "$URL.sha256" -o "$gecici/ozet" || { sonuc "GitHub'a ulaşılamadı"; exit 1; }
yeni=$(cut -d' ' -f1 "$gecici/ozet")
eski=$(sha256sum "$PROGRAM" 2>/dev/null | cut -d' ' -f1 || true)
if [ -n "$yeni" ] && [ "$yeni" = "$eski" ]; then
  sonuc "Zaten en son sürüm"
  exit 0
fi
# Kendiliğinden güncelleme çalan müziği kesmez; en çok 3 saat beklenir.
if [ "$KIP" = "--otomatik" ]; then
  for _ in $(seq 1 36); do
    curl -fsS http://127.0.0.1:8780/saglik 2>/dev/null | grep -q '"muzik":true' || break
    sleep 300
  done
fi

indir "$URL" -o "$gecici/gmid-sunucu"
gercek=$(sha256sum "$gecici/gmid-sunucu" | cut -d' ' -f1)
[ "$gercek" = "$yeni" ] || { sonuc "İndirilen program bozuk; güncellenmedi"; exit 1; }
install -m 755 "$gecici/gmid-sunucu" "$PROGRAM.yeni"
cp -f "$PROGRAM" "$PROGRAM.onceki" 2>/dev/null || true
mv -f "$PROGRAM.yeni" "$PROGRAM"
# Hizmet dosyası da değişmiş olabilir.
if indir "$HAM/gmid-sunucu.service" -o "$gecici/gmid-sunucu.service"; then
  install -m 644 "$gecici/gmid-sunucu.service" /etc/systemd/system/gmid-sunucu.service
  systemctl daemon-reload
fi
systemctl restart gmid-sunucu
for _ in $(seq 1 20); do curl -fsS http://127.0.0.1:8780/saglik >/dev/null 2>&1 && break; sleep 1; done
if curl -fsS http://127.0.0.1:8780/saglik >/dev/null; then
  sonuc "Güncellendi: sürüm $(curl -fsS http://127.0.0.1:8780/saglik | sed -n 's/.*"surum":"\([^"]*\)".*/\1/p')"
else
  sonuc "Yeni sürüm açılmadı, eskisine dönüldü"
  mv -f "$PROGRAM.onceki" "$PROGRAM"
  systemctl restart gmid-sunucu
  exit 1
fi
