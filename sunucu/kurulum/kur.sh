#!/usr/bin/env bash
# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
# GMID sunucusu kurulumu (Ubuntu 22.04 / 24.04). Başka projelerin çalıştığı sunucuda da güvenle kurulur:
#   - Mevcut web sunucusunun (nginx / Caddy) ayarlarının ÜZERİNE YAZILMAZ; yalnız GMID'in alan adı için ayrı bir
#     bölüm eklenir, önce denetlenir (nginx -t / caddy validate), hata varsa geri alınır.
#   - Başka projelerin dosyalarına, portlarına ve güvenlik duvarı kurallarına dokunulmaz (güvenlik duvarı kapalıysa
#     açılmaz; açıksa yalnız 80/443 izni eklenir).
#   - GMID ayrı bir kullanıcıyla, yalnız kendi klasörlerinde çalışır: /opt/gmid, /var/lib/gmid, /etc/gmid.
#
# Önce yalnız kontrol (hiçbir şey değiştirmez):
#   curl -fsSL https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/sunucu/kurulum/kur.sh | sudo bash -s -- --kontrol gmid.ornek.com
# Kurulum:
#   curl -fsSL https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/sunucu/kurulum/kur.sh | sudo bash -s -- gmid.ornek.com
# Alan adı verilmezse sunucunun IP adresinden ücretsiz, değişmeyen bir ad kullanılır (1-2-3-4.sslip.io; olmazsa
# nip.io). İkisi de https alamazsa Cloudflare'in geçici adresine düşülür.
# Windows'taki sunucuyu taşıma: `tasi.ps1` bu betiği iki kez çağırır; ikincisinde `--veri paket.tar`.
# Yeniden çalıştırmak güvenlidir (güncelleme gibi davranır).
set -euo pipefail

KONTROL=0; VERI=""
while :; do
  case "${1:-}" in
    --kontrol) KONTROL=1; shift ;;
    --veri) VERI="${2:-}"; shift 2 ;;
    *) break ;;
  esac
done
ALAN="${1:-}"; YEDEK_ALAN=""
PORT=8780
DEPO="BalamanMerkut/GMID--Personel_Tool"
PROGRAM_URL="https://github.com/${DEPO}/releases/latest/download/gmid-sunucu-linux-x64"
HAM="https://raw.githubusercontent.com/${DEPO}/${GMID_DAL:-HEAD}/sunucu/kurulum"

[ "$(id -u)" -eq 0 ] || { echo "root olarak çalıştır (sudo)."; exit 1; }
[ "$(uname -m)" = x86_64 ] || { echo "Bu sunucu türü desteklenmiyor: $(uname -m) (x86_64 gerekli)"; exit 1; }
[ -z "$VERI" ] || [ -f "$VERI" ] || { echo "Taşınacak dosya yok: $VERI"; exit 1; }
SUNUCU_IP="${GMID_IP:-$(curl -fsS4 --max-time 5 https://api.ipify.org 2>/dev/null || ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' || true)}"
if [ -z "$ALAN" ]; then
  [[ "$SUNUCU_IP" =~ ^[0-9]+(\.[0-9]+){3}$ ]] || { echo "Sunucunun IP adresi bulunamadı; alan adı ver."; exit 1; }
  ALAN="${SUNUCU_IP//./-}.sslip.io"; YEDEK_ALAN="${SUNUCU_IP//./-}.nip.io"
  GMID_DNS_ATLA=1
fi
[[ "$ALAN" =~ ^[A-Za-z0-9.-]+\.[A-Za-z]{2,}$ ]] || { echo "Geçersiz alan adı: $ALAN"; exit 1; }

etkin() { systemctl is-active --quiet "$1" 2>/dev/null; }
port_sahibi() { ss -tlnpH "sport = :$1" 2>/dev/null | sed -n 's/.*users:(("\([^"]*\)".*/\1/p' | head -1 || true; }

# ---------- Durum ----------
WEB=""
if etkin nginx; then WEB=nginx
elif etkin caddy; then WEB=caddy
elif etkin apache2; then WEB=apache
fi
P80="$(port_sahibi 80)"; P443="$(port_sahibi 443)"; PG="$(port_sahibi $PORT)"
ALAN_IP="$(getent ahostsv4 "$ALAN" 2>/dev/null | awk 'NR==1{print $1}' || true)"

echo "== GMID kurulum kontrolü =="
echo "Sistem      : $(. /etc/os-release && echo "$PRETTY_NAME") · $(uname -m)"
echo "Disk (/)    : $(df -h / | awk 'NR==2{print $4" boş / "$2}')"
echo "Bellek      : $(free -h | awk '/Mem:/{print $7" boş / "$2}')"
echo "Web sunucusu: ${WEB:-yok}  (80: ${P80:-boş} · 443: ${P443:-boş})"
echo "GMID portu  : $PORT → ${PG:-boş}"
echo "Güvenlik d. : $(ufw status 2>/dev/null | head -1 || echo 'ufw yok')"
echo "Alan adı    : $ALAN → ${ALAN_IP:-çözülmedi} (sunucu: ${SUNUCU_IP:-?})"
if etkin gmid-sunucu; then echo "GMID        : zaten kurulu ve çalışıyor (güncellenecek)"; fi

SORUN=0
if [ -n "$PG" ] && [ "$PG" != "gmid-sunucu" ]; then
  echo "SORUN: $PORT portunu '$PG' kullanıyor."; SORUN=1
fi
if [ "$WEB" = "apache" ]; then
  echo "SORUN: Apache otomatik ayarlanmıyor; elle ayar gerekir (bana yaz)."; SORUN=1
fi
if [ -z "$WEB" ] && { [ -n "$P80" ] || [ -n "$P443" ]; }; then
  echo "SORUN: 80/443 portunu tanımadığım bir program kullanıyor (${P80:-}${P443:+ / $P443}); ona dokunmuyorum (bana yaz)."; SORUN=1
fi
# Cloudflare gibi bir vekil arkasındaysa IP farklı görünür: GMID_DNS_ATLA=1 ile bu denetim atlanır.
if [ "${GMID_DNS_ATLA:-0}" != 1 ] && { [ -z "$ALAN_IP" ] || { [ -n "$SUNUCU_IP" ] && [ "$ALAN_IP" != "$SUNUCU_IP" ]; }; }; then
  echo "SORUN: $ALAN bu sunucuyu göstermiyor. Alan adı panelinde A kaydı ekle: ${ALAN%%.*} → ${SUNUCU_IP:-sunucu IP adresi}"; SORUN=1
fi
if [ "$KONTROL" = 1 ]; then
  [ "$SORUN" = 0 ] && echo "Kontrol tamam: kurulum yapılabilir (hiçbir şey değiştirilmedi)."
  exit 0
fi
[ "$SORUN" = 0 ] || { echo "Kurulum yapılmadı; yukarıdaki sorun çözülünce yeniden çalıştır."; exit 1; }

# ---------- GMID programı ----------
echo "==> GMID programı"
export DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1
# Yeni açılan Ubuntu kendi güncellemesini yapar ve paket kilidini tutar: bitene kadar beklenir (en çok 15 dakika).
paket() {
  local kayit sonuc basla=$SECONDS soylendi=""
  kayit="$(mktemp)"
  while :; do
    sonuc=0
    LC_ALL=C apt-get -q -o DPkg::Lock::Timeout=60 "$@" >"$kayit" 2>&1 </dev/null || sonuc=$?
    if [ "$sonuc" = 0 ]; then rm -f "$kayit"; return 0; fi
    if ! grep -qE 'Could not get lock|Unable to (lock|acquire)' "$kayit" || [ $((SECONDS - basla)) -gt 900 ]; then
      tail -n 15 "$kayit"; rm -f "$kayit"; return "$sonuc"
    fi
    [ -n "$soylendi" ] || echo "Ubuntu kendi güncellemesini yapıyor; bitmesi bekleniyor (15 dakikayı bulabilir, pencereyi kapatma)…"
    soylendi=1
    sleep 5
  done
}
command -v sqlite3 >/dev/null || { echo "Paketler kuruluyor (birkaç dakika yeni yazı gelmeyebilir)…"; paket update; paket install -y sqlite3; }
# `.env` satırı yaz: varsa değiştir, yoksa ekle.
ayar_yaz() {
  local g; g=$(mktemp)
  grep -v "^$1=" /etc/gmid/sunucu.env > "$g" || true
  printf '%s=%s\n' "$1" "$2" >> "$g"
  cat "$g" > /etc/gmid/sunucu.env; rm -f "$g"
}
id gmid >/dev/null 2>&1 || useradd --system --home /var/lib/gmid --shell /usr/sbin/nologin gmid
install -d -o gmid -g gmid -m 750 /var/lib/gmid /var/lib/gmid/yedek
install -d -m 755 /opt/gmid
install -d -m 750 /etc/gmid
if [ ! -f /etc/gmid/sunucu.env ]; then
  cat > /etc/gmid/sunucu.env <<ENV
# GMID sunucusu ayarları. Değiştirince: systemctl restart gmid-sunucu
GMID_ADRES=127.0.0.1:$PORT
GMID_VERITABANI=/var/lib/gmid/gmid.db
# Discord Developer Portal → uygulaman → OAuth2 (doldurulana kadar giriş kapalı kalır)
DISCORD_CLIENT_ID=
DISCORD_CLIENT_SECRET=
# GMID Discord sunucusunun kimliği (yalnız üyeler girebilsin)
DISCORD_SUNUCU_ID=
# Yöneticiler (herkesin gönderisini silebilir, şikâyetleri görür); boşsa ilk giriş yapan kişi.
GMID_YONETICILER=
ENV
fi
chmod 600 /etc/gmid/sunucu.env

# ---------- Windows'tan gelen veriler ----------
if [ -n "$VERI" ]; then
  echo "==> Veriler yerine konuyor"
  T=$(mktemp -d /var/lib/gmid/tasi.XXXXXX)
  tar -xf "$VERI" -C "$T" --no-same-owner
  [ -f "$T/gmid.db" ] || { rm -rf "$T"; echo "Pakette gmid.db yok; hiçbir şey değiştirilmedi."; exit 1; }
  # Yarım kalmış kayıtlar (-wal) burada asıl dosyaya işlenir; bozuksa durulur.
  SAGLAM="$(sqlite3 "$T/gmid.db" 'PRAGMA wal_checkpoint(TRUNCATE); PRAGMA quick_check;' 2>&1 | tail -1)"
  [ "$SAGLAM" = ok ] || { rm -rf "$T"; echo "Veritabanı sağlam değil ($SAGLAM); hiçbir şey değiştirilmedi."; exit 1; }
  systemctl stop gmid-sunucu 2>/dev/null || true
  if [ -f /var/lib/gmid/gmid.db ]; then
    sqlite3 /var/lib/gmid/gmid.db 'PRAGMA wal_checkpoint(TRUNCATE);' >/dev/null 2>&1 || true
    mv -f /var/lib/gmid/gmid.db "/var/lib/gmid/yedek/tasimadan-once-$(date +%s).db"
  fi
  rm -f /var/lib/gmid/gmid.db-wal /var/lib/gmid/gmid.db-shm
  # Taşımadan önceki boş sunucunun yedekleri gerçek yedek sanılmasın (bugünkü yedek yeniden alınır).
  for y in /var/lib/gmid/yedek/gmid-*.db; do
    if [ -f "$y" ]; then mv -f "$y" "/var/lib/gmid/yedek/tasimadan-once-$(basename "$y")"; fi
  done
  mv -f "$T/gmid.db" /var/lib/gmid/gmid.db
  for k in resim klip; do
    [ -d "$T/$k" ] || continue
    install -d /var/lib/gmid/$k
    cp -r "$T/$k/." /var/lib/gmid/$k/
  done
  # Bot şifreleri ve diğer ayarlar: Windows satır sonları temizlenir, Windows'a özel yollar alınmaz.
  if [ -f "$T/gmid-sunucu.env" ]; then
    sed -e '1s/^\xef\xbb\xbf//' -e 's/\r$//' "$T/gmid-sunucu.env" | while IFS= read -r satir || [ -n "$satir" ]; do
      [[ "$satir" =~ ^[[:space:]]*([A-Z][A-Z0-9_]*)[[:space:]]*=[[:space:]]*(.*)$ ]] || continue
      ad="${BASH_REMATCH[1]}"; deger="${BASH_REMATCH[2]}"
      deger="${deger%"${deger##*[![:space:]]}"}"; deger="${deger#\"}"; deger="${deger%\"}"
      case "$ad" in GMID_ADRES|GMID_VERITABANI|GMID_DIS_ADRES|GMID_YTDLP|GMID_CLOUDFLARED|GMID_OTO_GUNCELLE) continue ;; esac
      if [ -n "$deger" ]; then ayar_yaz "$ad" "$deger"; fi
    done
  fi
  rm -rf "$T" "$VERI"
  chown -R gmid:gmid /var/lib/gmid
  echo "Taşınan kişi: $(sqlite3 /var/lib/gmid/gmid.db 'SELECT count(*) FROM kullanicilar')"
fi
# Yeni sürüm tam yayınlanırken dosya birkaç dakika eksik olabilir: yeniden denenir.
curl -fsSL --retry 12 --retry-delay 20 --retry-all-errors "$PROGRAM_URL" -o /opt/gmid/gmid-sunucu.yeni
chmod 755 /opt/gmid/gmid-sunucu.yeni
mv -f /opt/gmid/gmid-sunucu.yeni /opt/gmid/gmid-sunucu
curl -fsSL "$HAM/gmid-sunucu.service" -o /etc/systemd/system/gmid-sunucu.service
curl -fsSL "$HAM/guncelle.sh" -o /usr/local/bin/gmid-guncelle
chmod 755 /usr/local/bin/gmid-guncelle
# Her gece yeni sürüm varsa kendiliğinden güncellesin.
/usr/local/bin/gmid-guncelle --kur || true
# Günlük yedeği sunucu kendisi alır (/var/lib/gmid/yedek, son 7 gün); eski kurulumların ikinci yedeği kalkar.
rm -f /etc/cron.daily/gmid-yedek
systemctl daemon-reload
systemctl enable --now gmid-sunucu >/dev/null 2>&1
systemctl restart gmid-sunucu
for _ in $(seq 1 20); do curl -fsS "http://127.0.0.1:$PORT/saglik" >/dev/null 2>&1 && break; sleep 1; done
curl -fsS "http://127.0.0.1:$PORT/saglik" >/dev/null 2>&1 || { echo "GMID açılmadı: journalctl -u gmid-sunucu -n 50"; exit 1; }
# Kalıcı adresi 0.88'den eski sürüm bilmez; yeni derleme yayınlanmadan taşınmasın.
SURUM="$(curl -fsS "http://127.0.0.1:$PORT/saglik" | sed -n 's/.*"surum":"0\.\([0-9]*\)\..*/\1/p')"
if [ -n "$SURUM" ] && [ "$SURUM" -lt 88 ]; then
  echo "GMID'in yeni sürümü henüz yayınlanmadı (inen: 0.$SURUM). Yarım saat sonra yeniden dene."
  exit 1
fi

# ---------- https ----------
echo "==> https ($ALAN, web sunucusu: ${WEB:-yok → Caddy kurulacak})"
case "$WEB" in
  nginx)
    # Ubuntu düzeni (sites-enabled) yoksa conf.d kullanılır.
    if grep -rqs "sites-enabled" /etc/nginx/nginx.conf; then
      CONF=/etc/nginx/sites-available/gmid-sunucu; ETKIN=/etc/nginx/sites-enabled/gmid-sunucu
    else
      CONF=/etc/nginx/conf.d/gmid-sunucu.conf; ETKIN=""
    fi
    cat > "$CONF" <<NGINX
# GMID sunucusu (kur.sh ekledi; yalnız $ALAN için)
map \$http_upgrade \$gmid_baglanti { default upgrade; '' close; }
server {
    listen 80;
    listen [::]:80;
    server_name $ALAN;
    location / {
        proxy_pass http://127.0.0.1:$PORT;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection \$gmid_baglanti;
        proxy_set_header Host \$host;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
        proxy_read_timeout 3600s;
        # Paylaşılan klipler (en çok ~60 MB).
        client_max_body_size 64m;
    }
}
NGINX
    [ -n "$ETKIN" ] && ln -sf "$CONF" "$ETKIN"
    if ! nginx -t 2>/dev/null; then
      rm -f "${ETKIN:-$CONF}"
      echo "nginx ayarı denetimden geçmedi; GMID bölümü geri alındı, sitene dokunulmadı."; nginx -t || true; exit 1
    fi
    systemctl reload nginx
    command -v certbot >/dev/null || paket install -y certbot python3-certbot-nginx
    # Yalnız bu alan adının sertifikası; certbot yalnız GMID bölümüne https ekler.
    certbot --nginx -d "$ALAN" --non-interactive --agree-tos --register-unsafely-without-email --redirect
    ;;
  caddy)
    F=/etc/caddy/Caddyfile
    EK=""
    for a in $ALAN $YEDEK_ALAN; do grep -q "^$a " "$F" 2>/dev/null || EK="$EK $a"; done
    if [ -n "$EK" ]; then
      cp "$F" "$F.gmid-yedek-$(date +%s)"
      for a in $EK; do
        printf '\n# GMID sunucusu (kur.sh ekledi)\n%s {\n\tencode gzip\n\treverse_proxy 127.0.0.1:%s\n}\n' "$a" "$PORT" >> "$F"
      done
      if ! caddy validate --config "$F" --adapter caddyfile >/dev/null 2>&1; then
        cp "$(ls -t "$F".gmid-yedek-* | head -1)" "$F"
        echo "Caddy ayarı denetimden geçmedi; eski haline döndürüldü."; exit 1
      fi
    fi
    systemctl reload caddy
    ;;
  "")
    echo "Web sunucusu (Caddy) kuruluyor (birkaç dakika yeni yazı gelmeyebilir)…"
    paket update; paket install -y gnupg curl ca-certificates
    # Caddy'nin kendi deposu; ulaşılamazsa Ubuntu'nun paketi.
    if curl -1sLf --max-time 30 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' -o /tmp/caddy.key \
      && curl -1sLf --max-time 30 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' -o /tmp/caddy.list; then
      gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg < /tmp/caddy.key
      install -m 644 /tmp/caddy.list /etc/apt/sources.list.d/caddy-stable.list
      paket update
    fi
    rm -f /tmp/caddy.key /tmp/caddy.list
    paket install -y caddy
    : > /etc/caddy/Caddyfile
    for a in $ALAN $YEDEK_ALAN; do
      printf '%s {\n\tencode gzip\n\treverse_proxy 127.0.0.1:%s\n}\n\n' "$a" "$PORT" >> /etc/caddy/Caddyfile
    done
    systemctl enable caddy >/dev/null 2>&1; systemctl restart caddy
    ;;
esac

if ufw status 2>/dev/null | grep -q "Status: active"; then
  ufw allow 80/tcp >/dev/null; ufw allow 443/tcp >/dev/null
fi

# ---------- kalıcı adres ----------
# Sertifika ilk seferde bir iki dakika sürebilir; çalışan ilk ad kullanılır.
ADRES=""
# Veriler taşınırken bot kapalı bekler: adres ilk kurulumda denendi, burada uzun beklenmez.
[ -z "$VERI" ] || GMID_ADRES_DENEME="${GMID_ADRES_DENEME:-3}"
echo "Güvenli adres hazırlanıyor (en çok birkaç dakika)…"
for _ in $(seq 1 "${GMID_ADRES_DENEME:-36}"); do
  for a in $ALAN $YEDEK_ALAN; do
    if curl -fsS --max-time 8 "https://$a/saglik" >/dev/null 2>&1; then ADRES="https://$a"; break 2; fi
  done
  sleep 5
done
if [ -n "$ADRES" ]; then
  ayar_yaz GMID_DIS_ADRES "$ADRES"
elif [ -n "$YEDEK_ALAN" ]; then
  # Ücretsiz ad sertifika alamadı: Cloudflare'in geçici adresi (bilgisayardaki gibi; sunucu açılınca değişir).
  sed -i '/^GMID_DIS_ADRES=/d' /etc/gmid/sunucu.env
  systemctl stop gmid-sunucu
  sqlite3 /var/lib/gmid/gmid.db "INSERT OR REPLACE INTO sunucu_ayar (ad, deger) VALUES ('tunel', '1');"
fi
systemctl restart gmid-sunucu
for _ in $(seq 1 20); do curl -fsS "http://127.0.0.1:$PORT/saglik" >/dev/null 2>&1 && break; sleep 1; done
curl -fsS "http://127.0.0.1:$PORT/saglik" >/dev/null || { echo "GMID açılmadı: journalctl -u gmid-sunucu -n 50"; exit 1; }

echo
if [ -n "$ADRES" ]; then
  echo "TAMAM $ADRES"
elif [ -n "$YEDEK_ALAN" ]; then
  echo "GECICI Kalıcı adres alınamadı; Cloudflare'in geçici adresi kullanılıyor (GMID Tool bu adrese bağlanmaz)."
else
  echo "GMID çalışıyor; https birkaç dakika içinde hazır olur: https://$ALAN/saglik"
fi
echo "Günde dört kez kendiliğinden güncellenir. Hemen güncellemek için: sudo gmid-guncelle"
