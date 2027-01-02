# Devir notu: yeni sohbet buradan başlar

Son güncelleme: 2027-01-02, v0.392. Bu depo herkese açıktır: buraya şifre, anahtar, IP adresi, kişi adı ya
da başka özel bilgi yazılmaz.

## 1. Proje ne?

- **GMID Tool:** Windows masaüstü uygulaması. Tauri 2 (`src-tauri/`, Rust) + Svelte 5 (`src/`).
- **Tarayıcı eklentisi:** `eklenti/`.
- **Sunucu ve Discord botu:** `sunucu/`, tek Rust programı. Hesaplar, altınlar, oyun masaları, müzik.
- Ayrıntılar: [TASARIM.md](TASARIM.md) (sürüm sürüm kararlar tablosu en değerli kısım), [SUNUCU.md](SUNUCU.md),
  [DENENECEKLER.md](DENENECEKLER.md), [YAPILACAKLAR.md](YAPILACAKLAR.md).

## 2. Şu anki durum

- v0.387: sunucu evdeki bilgisayardan kiralık sunucuya (Ubuntu 24.04) taşındı (2027-01-02, `sunucu/kurulum/tasi.ps1`).
  Betik `BİTTİ` dedi: 5 kişi taşındı, kalıcı `sslip.io` adresi ve sertifikası alındı, ilk yedek bilgisayara indi.
- Taşıma denetlendi: program, bot, sertifika, günlük ve ilk yedek sağlam; kullanıcı altın ve profilini yerinde gördü.
  Sunucuya SSH ile yalnız anahtarla girilir (şifre kapalı; `/etc/ssh/sshd_config.d/00-gmid-anahtar.conf`).
- v0.388: uygulama açılınca sunucuya kendiliğinden bağlanır, hesap Discord ile açılır, davet tamamen kalktı. Sunucu adresi
  depoda yazmaz; GitHub sırrı `GMID_SUNUCU`dan derlemeye girer (sunucu değişirse o sır güncellenip yeniden derlenir).
- Altınlar ve malikâneler 2027-01-02'de sıfırlandı; öncesi `altin-sifirlamadan-once-2027-01-02.db` (sunucu ve bilgisayardaki
  yedek klasörleri).
- Sunucudan GitHub'ın bazı adreslerine (raw.githubusercontent.com) ulaşılamıyor; `guncelle.sh` artık 8 sn'de
  vazgeçip yeniden dener.
- v0.392: uygulama yük için baştan sona ölçüldü; sonuçlar ve bilerek dokunulmayanlar TASARIM.md v0.392 satırında.
- v0.391: arka plan silme motoru kurulumdan çıktı, ilk kullanımda iner. `onnxruntime-web` yükseltilirse `sticker.rs`teki
  `motor` sürümü, boyutu ve özeti de değişir (derleme unutturmaz).
- v0.390: mikrofon tuşa basılmadıkça dinlenmez (klip cümlesi yalnız öğretildiyse); ses modelleri yalnız Oyun Modu açılınca
  bellekten çıkar, oyun açılınca değil (kullanıcı istedi); Oyun Modu'nda model listesi ve oyuna girince bildirim.
- v0.389 (sunucu 0.90.0): futbol, fırsatlar, oyun haberleri, film/dizi/oyun bilgisi, şarkı sözleri ve topluluk oyun sunucularının
  hali sunucudan gelir (`sunucu/src/veri.rs`, `oyun_sunucu.rs`; uygulamada `src-tauri/src/ortak.rs`). Yeni bir kaynak eklenirse
  `veri.rs` `KAYNAKLAR` listesine de yazılır. Discord futbol kanalı yalnız Süper Lig (kullanıcı istedi).
- Kullanıcının uygulamadan henüz doğrulamadıkları açık işlerde.

### Açık işler

| İş | Durum |
|----|-------|
| Günlük yedeğin bilgisayara inmesi | Görev kurulu; ilk kez 2027-01-03 13:20'de çalışacak, indi mi bakılacak |
| Topluluk oyun sunucuları | 2027-01-02'de beşi de yanıtsızdı (makine açık, oyun kapıları kapalı); `gmid.molayazilim.com.tr` adı çözülmüyor, Minecraft ve Valheim bu adı kullanıyor. Kullanıcıya söylendi |
| `/p` ile YouTube müziği | YouTube kiralık sunucu adreslerini engelleyebilir; denenmedi |
| Klipte ve Discord yayınında sesin iki kere gitmesi (VB-CABLE, v0.383) | Ses kaymasının düzeldiği doğrulandı; çift ses için açık onay gelmedi |
| Canlı ses dönüştürme | Kullanıcının NVIDIA ekran kartlı bilgisayarında deneme bekliyor |
| Edgar'ın yeni ses dosyaları | Gelirse `src-tauri/src/replay/usak_ses.rs` içindeki `sesler!` listesine ve `KENDI` havuzuna eklenir |
| `DENENECEKLER.md` | Kullanıcının kendi bilgisayarında deneyeceği maddeler |

## 3. Kullanıcının kuralları

**İletişim**
- Türkçe ve kısa yaz. Kullanıcı programcı değil; adımları tek tek, yapıştırılacak satırla ver.
- "Efendim" yalnız botun ve uşağın dilidir, sohbette kullanılmaz.
- İstenen işi sormadan sonuna kadar yap; "başlayayım mı?" diye turu bitirme. Derleme bitince haber ver.
- Yalnız tek sohbetten konuşmak istiyor; ona başka sohbet açtırma.
- Uygulamanın kendiliğinden yaptığı her şeyi (arka plan görevi, silme, kayıt) açıkça söyle.

**Tasarım**
- Tema: oyun malikânesi. Oyunlar, filmler, şömine başı sohbet, arkadaşlar; altın rengi `#E3C270`. Görsellik çok önemli.
- Sadelik ve anlaşılırlık önce gelir: ekranda tek cümle, gerisi `<Bilgi>` içinde; yazı en az 12 px; kartta en çok iki düğme;
  kırmızı yalnız hata ve silme için; sürekli animasyon yalnız `transform`/`opacity`.
- Uygulama ilk açılışta soru sormaz. İlgi alanı/rol seçimi yalnız Discord sunucusunun girişindedir.
- Her ekran 1100 ve 900 piksel genişlikte denenir (en küçük pencere 900×600).
- Reddedilen tasarımlar: vitrin kartları, başlık seçici, dock. Panel ipucu ve "Oyunda kalsın" geri eklenmez.

**Dokunulmayacaklar**
- **Edgar:** sesli komut/uşak tasarımı şimdilik olduğu gibi kalır; kullanıcı "Edgar'ı düzenle" demeden değiştirilmez.
- **Kararlı alanlar:** sesle yazma, sesli komut dinleyicisi (`src-tauri/src/replay/voice.rs`), canlı altyazı (`livecc.rs`
  ve eklenti). Eşikler, model seçimi ve sıra yalnız bildirilen bir hata için, ölçerek değişir. Yeni özellik üstüne eklenir.
- Ses tanımanın tamamı Whisper'dır; Vosk geri gelmez. Model bellekte değilken kayıt başlamaz. Dikte bilgisayarda çalışır.
- "hesapla", uşağın adı söylenmeden hesap makinesini açmaz.

**Sınırlar**
- Oyunlara kod enjekte edilmez (hile koruması). DPI aşma ve VPN yok. Korsan site özelliği yok.
- CS 1.6 yalnız Pro Public; `oyun-sunucusu/cs16/kur.sh` kullanıcıya çalıştırtılmaz.
- Kaldırıcı yalnız GMID'in kendi dosyalarını siler, VB-CABLE'a dokunmaz.
- Canlı altyazıda yalnız youtube.com çerezleri kullanılır ve dosya iş bitince silinir.
- Başka sitelerin oyunlarından yalnız kurallar alınır; kod, tasarım ve metin kopyalanmaz.
- A4 aracındaki görseller (kimlik vb.) bilgisayardan çıkmaz ve kaydedilmez.

**Gizlilik**
- Root şifresi, bot jetonu, Discord Client Secret, yapay zekâ ve ElevenLabs anahtarları sohbete, koda ya da depoya yazılmaz.
  Yerleri yalnız sunucudaki `/etc/gmid/sunucu.env`. `~/.ssh/gmid_sunucu` anahtarı okunup gösterilmez, kopyalanmaz.
- Kullanıcının sorun raporlarında konuşma metinleri olabilir; tekrarlanmaz, saklanmaz.

## 4. Çalışma düzeni

Varsayılan ve tek dal: `claude/pensive-ptolemy-h3upjc`. Başka dala gönderilmez, istenmeden PR açılmaz.

1. **Denetle** (yalnız değişen tarafı):
   - Arayüz: `npm run check` (0 hata, 0 uyarı) ve `npm run build`. Uygulama tarayıcıda da açılır: `npm run dev`.
   - `src-tauri/` ve `sunucu/`: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. `src-tauri` en düşük
     Rust 1.80'i hedefler (`is_none_or`, `repeat_n` kullanılmaz). Bilgisayarda Rust yoksa derlemedeki denetimler yeter.
   - Yeni Tauri olayı `src/lib/bus.ts` içindeki `AppEvent`'e de eklenir.
   - Sunucu adresinin biçimi değişirse GitHub sırrı `GMID_SUNUCU` ve `tauri.conf.json` CSP birlikte değişir.
2. **Belgele:** her sürümde `src/lib/yenilikler.ts` en üstüne kayıt, `docs/TASARIM.md` sürüm tablosuna satır,
   `docs/DENENECEKLER.md` sonuna maddeler. Son sürüm 392, sıradaki **393**. Sunucu değiştiyse `sunucu/Cargo.toml` sürümü artar
   (şu an 0.90.0).
3. **Gönder:** başlık `v0.N: kısa Türkçe başlık`. Her gönderim yaklaşık 15 dakikalık derleme başlatır, `build-N` sürümü
   yayınlar; uygulama ve sunucu kendilerini bundan günceller. Yalnız belge değiştiyse mesaja `[skip ci]` eklenir.
4. **Bekle:** derleme yeşilse ve sürüm yayınlandıysa kullanıcıya haber ver. Derleme sürerken `.github/` değiştirilmez.

## 5. Kiralık sunucuyu yönetme

Bu bölüm yalnız kullanıcının Windows bilgisayarında çalışan sohbet içindir; bulut sohbetleri SSH açamaz. IP adresi depoda
yazmaz, kullanıcıya sorulur.

```
ssh -i $HOME\.ssh\gmid_sunucu root@<IP>
```

| Ne | Komut |
|----|-------|
| Durum | `systemctl status gmid-sunucu` · `curl -s http://127.0.0.1:8780/saglik` |
| Günlük | `journalctl -u gmid-sunucu -n 50` |
| Yeniden başlat | `systemctl restart gmid-sunucu` |
| Güncelle | `gmid-guncelle` (kendiliğinden günde dört kez; sonuç `/run/gmid-guncelle.sonuc`) |
| Adres ve sertifika | `grep ^GMID_DIS_ADRES /etc/gmid/sunucu.env` · `journalctl -u caddy -n 50` |
| Yedekler | `/var/lib/gmid/yedek` (son 7); bilgisayarda `Belgeler\GMID Sunucu Yedek` (son 14, her gün 13:20) |

- Bakmak serbesttir. Veri silen ya da değiştiren işten (veritabanı, ayar dosyası, paket kaldırma, yeniden kurulum) önce
  kullanıcıya ne yapılacağı söylenir ve onayı alınır; veritabanına dokunmadan önce yedek alınır.
- `sunucu.env` ekrana bütün olarak yazdırılmaz (içinde jetonlar var); yalnız gereken satırın adı aranır.
- Kod sunucuda elle değiştirilmez: düzeltme depoya yapılır, sunucu yeni sürümü kendisi alır.
- Evdeki eski sunucu klasöründe `TASINDI.txt` varken program açılmaz. Aynı bot iki yerde birden çalıştırılmaz.

### Taşıma bitti mi?

1. PowerShell penceresinde `BİTTİ` yazmalı.
2. `/saglik` `"surum":"0.88.0"` ya da daha yenisini göstermeli.
3. `GMID_DIS_ADRES` `https://…sslip.io` ya da `…nip.io` olmalı. Satır yoksa sertifika alınamamış, Cloudflare'in geçici adresi
   kullanılıyordur: 80 ve 443 portlarına ve Caddy günlüğüne bakılır.
4. GMID Tool açılınca kendiliğinden bağlanmalı; altınlar ve profil yerinde olmalı.
