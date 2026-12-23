# GMID Tool — Yol haritası (kullanıcı istekleri, 14 Aralık 2026)

Her fazda önce **örnek görsel/tasarım** sunulur, onay gelince kodlanır. Tema: Game Mansion (Discord) — koyu zemin, altın vurgu, kale silueti.

## İş sırası (kullanıcının belirlediği, 19 Aralık 2026)
1. İndirici düzeltmeleri (Faz 7)
2. Dönüştürücü ve basit ses düzenleyici (Faz 5)
3. Ajanda ekleri (yazdır, opaklık kaydırıcısı)
4. Görsel düzeltmeler (Faz 8, küçük ekran düzeni)
5. ~~Altyazı çeviri dili seçimi (Türkçe videoda İngilizce altyazı vb.)~~ ✅ v0.212
6. Ses değiştirici (Faz 13)
7. Oyun takibi ve Oyun modu profilleri (Faz 6)
8. Genel kalite turu (Faz 9)
9. Sunucu gerektiren işler (Discord botları, Oyun ekonomisi, MMO, yapay zekâ uşağı)

## Acil — hata
- [x] Sesli yazma (dikte) yazacak yer bulamayınca bilgisayarı donduruyor (Rust'ta raid kaybettirdi). Önce bu düzeltilecek.

## Faz 10 — Yeni araçlar (19 Aralık 2026 istekleri)
- [x] Oynatıcıya tek tıkla "Kırp" düğmesi: video ve klipler oynatıcıda kırpılsın.
- [x] "Discord'a sığdır" görüntüyü bozmasın: çözünürlüğü ezmek yerine hedef boyuta göre yeniden kodlama (iki geçişli, bit hızı hesaplı).
- [x] Sesli hesap makinesi: "hesapla" deyince dinlesin, "yirmi artı yirmi" gibi işlemleri anlasın, sonucu sağ altta bildirim olarak göstersin.
- [x] Anlatmak için çizim aracı: ekranın üstüne hızlıca ok, daire, kalem, yazı; tek tuşla aç/kapat/temizle (sanat programı değil).
- [x] Reklam engelleyici (GMID tarayıcı eklentisi üzerinden). (v0.215, eklenti 1.12.0: AdGuard Temel + Türkçe kuralları, sayfa kutuları, YouTube reklam atlama, "bu sitede kapat")
- [x] Futbol: Transferler sekmesi (hangi oyuncu, hangi takımdan hangisine, kaç bedelle).

## Faz 11 — Discord eklentileri (sunucudaki GMID botu; ana bağlantı uygulama)
- [x] Ses odası oluşturucu (Voice Master benzeri): "oda kur" kanalına girene özel oda açılır, boşalınca silinir. Çok önemli. (v0.218, sunucu 0.16: adında "oda kur" geçen ses kanalı; oda sahibine ad/sınır/çıkarma yetkisi; bot yerelde `gmid-sunucu-windows-x64.exe` ile denenir) — v0.233, sunucu 0.30: odanın sohbetinde düğmeli kontrol paneli (kilitle, gizle, ad, sınır, izin ver, at, sahiplen, bilgi)
- [x] Kayıt botu: yasak, rol, kanal silme, taşıma vb. gizli bir kanala yazılır. (v0.219, sunucu 0.17: Discord denetim kaydı → "denetim-kaydı" adlı yazı kanalı)
- [x] Oyuncu aranıyor (LFG): küçük kartlar, "+" ile kişi sesli odaya alınır; istek açmak için sesli odada olmak gerekir. (v0.220, sunucu 0.18: `/lfg` (eski `/oyuncu-ara`), ➕ Katıl, doldu/kapandı)
- [x] Bot .exe'si uygulama gibi kendini güncellesin. (v0.237, sunucu 0.33: 6 saatte bir, müzik çalarken bekler)
- [x] Müzik botu uygulamayla bağlantılı: indirilen şarkıları çalar, bulunduğun kanala gelir; aynı odadan iki kişi çağırınca iki kere girmez. (v0.221, sunucu 0.19: Medya → Discord simgesi; `/müzik sıra|geç|durdur`; v0.234, sunucu 0.31: Discord'dan `/p` ile YouTube/Spotify, düğmeli panel, kısa komutlar `/p /s /q /dc`)
- [x] Ücretsiz oyun duyuruları, oyun yama notları (ör. CS), kendi oyun deposunun güncellemeleri ve yayıncı bildirimleri kanallara düşsün. (v0.235: GMID çerçevesi, Steam kapak görseli, `/yama dene`; v0.222, sunucu 0.20: ücretsiz oyunlar, Steam yama notları + `/yama`, GMID Tool sürümleri; v0.223, sunucu 0.21: yayıncı bildirimleri + `/yayıncı`: YouTube anahtarsız, Twitch/Kick resmî API anahtarıyla)
- [x] Destek talebi (ticket) botu: her talebe yeni kanal, kapanınca silinir ya da arşivlenir. (v0.224, sunucu 0.22: `/destek panel`, form, özel kanal, kapatınca döküm "destek-kayıt" kanalına, kanal silinir)
- [x] Bot komutları kanalı her gece 03:00'te temizlensin (kanal kalır). (v0.225, sunucu 0.23: sabitlenmiş mesajlar kalır; elle `/temizle [adet]`)
- [x] Topluluk sunucusu düzeni: kanal önerileri, yetkili özel sohbeti, YouTuber ve yayıncılara kilitli odalar. (v0.226, sunucu 0.24: `/kurulum öneri|yap`, yalnız eksikleri kurar)

## Faz 12 — Eğlence Salonu: "Oyun" sekmesi
- [x] Altın para birimi, saatlik/günlük/haftalık ödül; sunucuda veritabanı (gerçek para yok). (v0.227, sunucu 0.25: Eğlence Salonu → Oyun Masası → Altın Salonu; 1.000 başlangıç, günlük seri, en zenginler)
- [x] Blackjack, yazı tura, poker. (v0.227: yazı tura ve blackjack; v0.228, sunucu 0.26: arkadaşlarla Texas Hold'em masası, 6 koltuk, isteğe bağlı bilgisayar oyuncuları, adım adım öğretici ve oyun içi ipuçları)
- [x] Hile yapanlar için yönetim paneli: yöneticiler Discord hesabıyla (sunucu ayarı `GMID_YONETICILER`); tikli işlemler (salondan uzaklaştır, Discord sunucusundan bot ile yasakla, masadan kaldır, altını sıfırla) tek "Uygula" ile. (v0.228)
- [x] Hafif ceza: uzaklaştırılan kişi uygulamada kapatılamayan ekranda mikrofona N kez "özür dilerim" deyince yasak (Discord yasağı da) kalkar; yönetici istediği an elle kaldırır. (v0.229)
- [x] Kendi sesli komutların: kullanıcı bir cümle yazar, duyunca açılacak bağlantıyı ya da programı kendisi seçer (bilgisayarda tanıma). (v0.230)
- [x] **Masa lobisi (sunucu listesi gibi):** her oyunun odaları liste/kart olarak; her odada koltuklar avatarla, boş koltuk gri **+**, tıklayınca katılınır (ör. Okey'de 4 oda, ikisinde toplam 2 kişi eksik). Lobi görselleri özenli (masa, keçe, ahşap; Malikâne teması). Poker de bu lobiye taşınır. (v0.245: yuvarlak keçe masa kartları, Poker taşındı)
- [x] **Okey:** 4 kişilik, arkadaşlarla birlikte; boş yere isteğe bağlı bilgisayar oyuncusu; altınla masa. (v0.246: otomatik seri/çift diz, bitiş denetimi, gösterge)
- [x] **Rulet:** aynı masada birden çok kişi bahis koyar, çark herkes için birlikte döner. (v0.245)
- [x] **Emlak oyunu (Monopoly tarzı, kendi kurallarımız ve kendi tahtamız):** 2-6 kişi, kısa süren (30-40 dk) bir tur; özgün mülk adları ve kartlar. (v0.247: Malikâne Emlak — 28 kare, Kâhya kartları, Şömine kumbarası, tur sınırı; v0.280: semt resimleri, büyük tapu kartı)
- [x] Küçük bir idle oyun: **Malikânem** (v0.258; Oyun Masası → Altın Salonu → Malikânem: odalar sen yokken altın üretir, geliştir, görkem sıralaması).
- [x] En son: yalnızca ücretsiz kotayla çalışan yapay zekâ uşak. (v0.289, sunucu 0.67: `/uşak` ya da bota @ ile seslenme; anahtar isteğe bağlı, gerçek anahtarla denenecek)

## Faz 13 — Ses değiştirici (sunucu gerekmez; plan, onay bekliyor)
- [x] **Kablo:** VB-CABLE tek tıkla kurulur (v0.286; gerçek Windows'ta denenecek). Ses Paneli ile aynı yol: mikrofon → ses değiştirici → panel sesleri → "CABLE Input"; Discord'da bir kez "CABLE Output" seçilir. (Kendi sanal mikrofon sürücümüz imzalı çekirdek sürücüsü ister; yapılmaz.)
- [ ] **Motor denemesi:** eğitimsiz ya da kısa ayarlı, gerçek zamanlı ses dönüştürme (Seed-VC / MeanVC2 / RVC hızlı eğitim) kullanıcının bilgisayarında gecikme ve benzerlik açısından denenir; en iyisi seçilir. Whisper gibi isteğe bağlı iner, yerel sunucu olarak çalışır. NVIDIA ekran kartı gerekir.
- [x] **Ses oluşturma penceresi (v0.286, Ses Değiştirici → Karakter sesleri; parçalar şimdilik Ses Paneli'nde çalınır, motor gelince örnek olur):** karakterin 3-4 videosu ya da bağlantısı atılır → ses çıkarılır → müzik ve gürültü ayrılır (karaoke ayırıcısı) → konuşma parçaları kesilir → ses profili kaydedilir (birkaç dakika; 60 dk eğitim yok).
- [x] **Ses paneli arayüzü (Ses Paneli → Ses Değiştirici):** sesler kart olarak, tıkla anında geç; "Kendi sesim" kartı; kısayollar (Ctrl+Shift+0-9; Ctrl+Alt Türkçe klavyede AltGr olduğu için kullanılmadı); ton ayarı; "kendimi duy"; gecikme göstergesi; oyun içi panelde ses seçme kartı. (v0.213)
- [x] **Yapay zekâsız sesler:** Kalın, İnce, Sincap, Dev, Robot, Telsiz, Telefon, Mağara, Uzaylı; gerçek zamanlı, Ses Paneli'nin mikrofon yolunda (v0.213). Yapay zekâ ile karakter sesleri yukarıdaki motor denemesinden sonra kartlara eklenecek.

## Faz 0 — Tasarım araştırması ve örnekler
- [x] İyi bilinen uygulamaların (Discord, Steam, Medal, Spotify, Plex/Jellyfin, Notion, Arc) sekme, menü ve oynatıcı tasarımlarını incele.
- [x] Örnek görseller hazırla: sekme bileşeni, sekmeler arası geçiş animasyonu, sol menü (açık/daraltılmış), Arkadaşlar balonu, video oynatıcı, Medya, Kliplerim, Fırsatlar kartı, Film arşivi filtresi, Futbol takvimi, Çark.
- [x] Kullanıcı her birine revizyon verir.

## Faz 1 — Uygulama kabuğu (her ekranı etkiler)
- [x] Sol menü sürüklenerek daraltılıp genişletilebilsin; daralınca yalnız ikonlar kalsın (durum hatırlansın).
- [x] Tek, profesyonel **sekme bileşeni** (Kütüphane/Oturumlar…, Tümü/Klipler/Ekran görüntüleri, Steam/Epic…) ve yumuşak sekme geçişi; tüm uygulamada aynı. (v0.249: `Sekmeler` bileşeni — Kliplerim, Videolar, Oturumlar, Futbol, Altın Salonu)
- [x] **Arkadaşlar** balonu: normalde küçük ikon, üzerine gelince animasyonla büyüsün; video/tam ekranda araya girmesin.
- [x] Menü düzeni:
  - [x] Yeni sol sekme **Araçlar**: Bağlantı testi (Sunucular'dan taşınır), **Format** (eski "Programlar": format sonrası kurulacak uygulamalar), Kaldırıcı, Dönüştürücü (Faz 5), Ses düzenleyici (Faz 5).
  - [x] **DNS** ayarı Kontrol Odası'nda ayrı bölüm.
  - [x] Sol menüdeki **Ses & Mikrofon**, Kontrol Odası'ndaki Ses ve Mikrofon ile birleşsin.

## Faz 2 — Video oynatıcı ve Medya (en öncelikli)
- [x] Video oynatıcı: akıcı, sade kontroller (oynat/duraklat, ileri-geri sarma, ses, hız, tam ekran, sürükleyince küçük önizleme, klavye kısayolları, kaldığı yerden devam).
- [x] Medya ekranı baştan tasarım: düğmelerin yeri belli olsun, her videonun kime ait olduğu (kanal/kaynak) net görünsün, kaliteli kartlar, düzgün listeler/filtreler.

## Faz 3 — Kliplerim ve Fırsatlar
- [x] Kliplerim: Tümü/Klipler/Ekran görüntüleri sekmeleri ve kartlar görsel olarak yenilensin.
- [x] Fırsatlar:
  - [x] "Yakında ücretsiz" ve "İstek listende indirimde" en üste.
  - [x] Vitrin düzeni: **Yeni** başlığı, altında ayırıcı çizgi, sonra eski fırsatlar.
  - [x] Kart rengi **veren mağazaya** göre (Steam, Epic, GOG, Fanatical…); "Al" yerine **oyunun etkinleştirileceği platformun logosu** (ör. Fanatical kartı, sağ altta Steam logosu).
  - [x] Hata: Fanatical'ın Steam anahtarı "Steam" diye etiketleniyor; mağaza ile platform ayrılmalı.

## Faz 3b — Küçük ekran
- [x] Oynatıcı alt/üst çubuğu genişliğe göre kendini ayarlar.
- [x] Uygulamanın geri kalanı küçük ekranda (1366×768 ve altı) elden geçirilsin. (v0.211: 32 ekran 1366×768, 1280×720, 1024×640 tarandı)

## Faz 4 — Ajanda
- [x] Sesli yazma GMID Tool penceresi öndeyken de çalışsın (şu an yalnız diğer uygulamalarda çalışıyor).
- [x] Ajanda için yeniden tasarlanmış üst sekmeler. (v0.209: başlığın yanında Notlar · Ders Kaydı · Hatırlatıcılar · Sayaç, canlı rozetli)
- [x] **Yazdır**: arayüz değil, yalnız ajanda yazıları basılsın. (v0.207: Notlar → yazıcı düğmesi, beyaz kâğıda yalnız notun yazısı)
- [x] Ctrl+Shift+G panelindeki Notlar için "masaüstüne yapıştır" seçeneği ve basit, şık bir **opaklık kaydırıcısı**. (v0.207: yapışkan not başlığında %30–100 kaydırıcı, not başına hatırlanır)

## Faz 5 — Araçlar: dönüştürücü ve ses düzenleyici (ffmpeg arka planda, harici büyük uygulama yok)
- [x] Format dönüştürücü: video, ses ve görsel dönüşümleri (mp4→mp3, video→gif vb.); sürükle-bırak, kalite ve boyut seçimi (v0.189).
- [x] Fotoğraf düzenleyici (v0.190): kırp/döndür/düzleştir, ışık-renk ayarları, 21 hazır filtre, yazı/emoji/meme, çizim (fırça, ok, kutu, daire), bulanık/mozaik ile gizleme, çerçeve ve yuvarlak köşe, Discord/Instagram/YouTube hazır boyutları, geri al/ileri al, panoya kopyala, Ctrl+V ile yapıştır.
- [x] Kolaj (v0.190): 2–9 fotoğraf, 38 şablon, 6 boyut; kutulara sürükle bırak, kutuda kaydır/yakınlaştır, kutular arası yer değiştir, boşluk/köşe/arka plan, düzenleyicide açma.
- [x] GMID ekran görüntülerini ve kliplerini doğrudan düzenleyicide açma (v0.205): ekran görüntüsü → Düzenle / Sticker yap; klip → Bu kareyi düzenle (durdurulan kare) / Sticker yap (durdurulan yerden) / Dönüştür.
- [x] Belge dönüştürme (v0.201, Araçlar → Belge): PDF→Excel (tablolar sütunlara ayrılır, tutarlar sayı; taranmış sayfa Windows OCR), PDF→Word (Word/LibreOffice varsa onlarla, yoksa yalnız yazı), Word/Excel/PowerPoint→PDF (Office ya da LibreOffice), PDF→PNG/JPG/TXT, resim→PDF, PDF birleştir/böl/sayfa al/sil/döndür, Excel↔CSV, Word↔ODT/Markdown/HTML/TXT (pandoc, onayla iner). v0.202: PDF küçült (Az/Orta/Çok) ve şifre koy/kaldır (AES-256). v0.203: taranmış PDF → Word/TXT metin tanımayla, "Aranabilir PDF" (görünmez yazı katmanı). v0.204: sayfa sırala (küçük resimlerle sürükle, çıkar, ters çevir).
- [x] Sticker yapıcı (v0.194): fotoğraftan otomatik arka plan silme (Hızlı 44 MB / Kaliteli 178 MB model, ilk kullanımda bir kez iner; ekran kartı varsa onu, yoksa işlemciyi kullanır), tıklayarak seçme yerine "Kutu içine al" (ek model gerektirmez), silgi/geri getir fırçası, kontur, gölge, döndürme, alt yazı; videodan şeffaf gif/webp/webm; Discord emoji/sticker, WhatsApp, Telegram hazır boyutları.
- [x] Ses düzenleyici (v0.206, Araçlar → Ses): dalga formu, seç/yakınlaştır, kes, yalnız seçili kalsın, sessiz yap, ses düzeyi, yavaş açılış/kapanış, normalleştir, ters çevir, ses inceltme/kalınlaştırma ve hız (ffmpeg), 3 bant ekolayzer + hazır ayarlar, geri al/ileri al, MP3/WAV/M4A/OGG kaydet, Ses Paneli'ne ekle; videoların ve GMID kliplerinin ayrı ses dosyaları (Discord, Mikrofon, Masaüstü) doğrudan açılır.

## Faz 6 — Oyun takibi ve Oyun modu
- [x] **Takip ettiğim oyunlar**: kullanıcı oyun ekler (Rust, CS2…). Her oyun için son **3** resmi duyuru; 4. gelince en eskisi silinir; yenisinde Windows bildirimi. (v0.214; Steam'deki oyunlar)
- [x] Steam dışı oyunlar (Valorant, Fortnite, LoL) için duyuru kaynağı. (v0.287)
- [x] Rust için Twitch Drops ve Kick Drops haberleri; diğer oyunlarda battle pass, sezon gibi önemli duyurular: geliştiricinin duyurularında "Drops" / "Sezon" etiketiyle öne çıkar. (v0.214)
- [x] Oyun modu **profilleri**: kullanıcı adını verir (ör. "Valorant"); her profilin kapatılacak uygulama listesi ve oyunları ayrı (ör. Steam oyununda Steam kapanmaz). (v0.214)

## Faz 7 — İndirici düzeltmeleri
- [x] Bir video birden çok dosya (ya da boş dosya) olarak inmesin; gerekirse ek dosyalar videonun klasöründe toplansın. (v0.179; v0.315'te yerel deneme sitesiyle baştan sona doğrulandı, kalan sessiz video kusuru düzeldi)
- [x] Bilinmeyen sitelerde ses gelmiyor, yanında dağınık dosyalar iniyor: ses birleşsin; Türkçe/İngilizce altyazı ve dublaj seçilebilsin ya da videoya gömülsün. (v0.179; v0.315'te yerel deneme sitesiyle baştan sona doğrulandı, kalan sessiz video kusuru düzeldi)

## Faz 8 — Ekran ekran görsel düzeltmeler
- [x] Film & Dizi arşivi: sağdaki filtre paneli yeniden tasarlansın; puan filtresi "en az X" eşiği olsun (10 alan film 9+, 8+, 7+ hepsinde görünür). (v0.208)
- [x] Futbol: maç olmayan gün/haftalar gizlensin; şık, hızlı, yatay kayan takvim; tüm liglerde en yeni maç üstte (Süper Lig'de şu an değil).
- [x] Çark & Çekiliş: oranları simetrik, dengeli yeni yerleşim. (v0.210)

## Faz 9 — Genel kalite turu (en son)
- [x] Tüm uygulamada yazım hataları, taşan ya da kırılan yazılar, oran ve hizalama hataları (ör. tarayıcı eklentisi kartındaki `chrome://extensions` satırı) taranıp düzeltilsin. (v0.216: 49 ekran 1366 ve 1024'te otomatik tarandı, ~5200 sözcük Türkçe sözlükle denetlendi)

## Eskiden kalan
- [x] Dikte iyileştirmesi: sessizken işlem yapmama, uzun duraklamaları koruma. (v0.269; ayrı bir VAD modeli yerine ses seviyesinden bulunuyor)
- [ ] İsteğe bağlı oyun içi (hook) yakalama modu.
- [ ] Sesli klip ve tuşsuz hesap komutlarının gerçek kullanımda denenip hassasiyetinin ayarlanması.
