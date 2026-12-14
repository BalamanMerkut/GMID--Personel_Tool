# GMID Tool — Yol haritası (kullanıcı istekleri, 14 Aralık 2026)

Her fazda önce **örnek görsel/tasarım** sunulur, onay gelince kodlanır. Tema: Game Mansion (Discord) — koyu zemin, altın vurgu, kale silueti.

## Faz 0 — Tasarım araştırması ve örnekler
- [ ] İyi bilinen uygulamaların (Discord, Steam, Medal, Spotify, Plex/Jellyfin, Notion, Arc) sekme, menü ve oynatıcı tasarımlarını incele.
- [ ] Örnek görseller hazırla: sekme bileşeni, sekmeler arası geçiş animasyonu, sol menü (açık/daraltılmış), Arkadaşlar balonu, video oynatıcı, Medya, Kliplerim, Fırsatlar kartı, Film arşivi filtresi, Futbol takvimi, Çark.
- [ ] Kullanıcı her birine revizyon verir.

## Faz 1 — Uygulama kabuğu (her ekranı etkiler)
- [ ] Sol menü sürüklenerek daraltılıp genişletilebilsin; daralınca yalnız ikonlar kalsın (durum hatırlansın).
- [ ] Tek, profesyonel **sekme bileşeni** (Kütüphane/Oturumlar…, Tümü/Klipler/Ekran görüntüleri, Steam/Epic…) ve yumuşak sekme geçişi; tüm uygulamada aynı.
- [ ] **Arkadaşlar** balonu: normalde küçük ikon, üzerine gelince animasyonla büyüsün; video/tam ekranda araya girmesin.
- [ ] Menü düzeni:
  - [ ] Yeni sol sekme **Araçlar**: Bağlantı testi (Sunucular'dan taşınır), **Format** (eski "Programlar": format sonrası kurulacak uygulamalar), Kaldırıcı, Dönüştürücü (Faz 5), Ses düzenleyici (Faz 5).
  - [ ] **DNS** ayarı Kontrol Odası'nda ayrı bölüm.
  - [ ] Sol menüdeki **Ses & Mikrofon**, Kontrol Odası'ndaki Ses ve Mikrofon ile birleşsin.

## Faz 2 — Video oynatıcı ve Medya (en öncelikli)
- [ ] Video oynatıcı: akıcı, sade kontroller (oynat/duraklat, ileri-geri sarma, ses, hız, tam ekran, sürükleyince küçük önizleme, klavye kısayolları, kaldığı yerden devam).
- [ ] Medya ekranı baştan tasarım: düğmelerin yeri belli olsun, her videonun kime ait olduğu (kanal/kaynak) net görünsün, kaliteli kartlar, düzgün listeler/filtreler.

## Faz 3 — Kliplerim ve Fırsatlar
- [ ] Kliplerim: Tümü/Klipler/Ekran görüntüleri sekmeleri ve kartlar görsel olarak yenilensin.
- [ ] Fırsatlar:
  - [ ] "Yakında ücretsiz" ve "İstek listende indirimde" en üste.
  - [ ] Vitrin düzeni: **Yeni** başlığı, altında ayırıcı çizgi, sonra eski fırsatlar.
  - [ ] Kart rengi **veren mağazaya** göre (Steam, Epic, GOG, Fanatical…); "Al" yerine **oyunun etkinleştirileceği platformun logosu** (ör. Fanatical kartı, sağ altta Steam logosu).
  - [ ] Hata: Fanatical'ın Steam anahtarı "Steam" diye etiketleniyor; mağaza ile platform ayrılmalı.

## Faz 4 — Ajanda
- [ ] Sesli yazma GMID Tool penceresi öndeyken de çalışsın (şu an yalnız diğer uygulamalarda çalışıyor).
- [ ] Ajanda için yeniden tasarlanmış üst sekmeler.
- [ ] **Yazdır**: arayüz değil, yalnız ajanda yazıları basılsın.
- [ ] Ctrl+Shift+G panelindeki Notlar için "masaüstüne yapıştır" seçeneği ve basit, şık bir **opaklık kaydırıcısı**.

## Faz 5 — Araçlar: dönüştürücü ve ses düzenleyici (ffmpeg arka planda, harici büyük uygulama yok)
- [ ] Format dönüştürücü: ffmpeg'in desteklediği tüm video, ses ve görsel dönüşümleri (mp4→mp3 vb.); sürükle-bırak.
- [ ] Basit ses düzenleyici: dalga formu, kes/kırp, ses seviyesi, ekolayzer, ses inceltme/kalınlaştırma (pitch); Soundpad'e ekleme. Klip m4a dosyalarından (Discord sesi) doğrudan açılabilsin.

## Faz 6 — Oyun takibi ve Oyun modu
- [ ] **Takip ettiğim oyunlar**: kullanıcı oyun ekler (Rust, CS2, Valorant, Fortnite…). Her oyun için son **3** güncellemenin özeti; 4. gelince en eskisi silinir.
- [ ] Rust için Twitch Drops ve Kick Drops haberleri; diğer oyunlarda battle pass, sezon gibi önemli duyurular.
- [ ] Oyun modu **profilleri**: kullanıcı adını verir (ör. "Valorant"); her profilin kapatılacak uygulama listesi ayrı (ör. Steam oyununda Steam kapanmaz).

## Faz 7 — İndirici düzeltmeleri
- [ ] Bir video birden çok dosya (ya da boş dosya) olarak inmesin; gerekirse ek dosyalar videonun klasöründe toplansın.
- [ ] Bilinmeyen sitelerde ses gelmiyor, yanında dağınık dosyalar iniyor: ses birleşsin; Türkçe/İngilizce altyazı ve dublaj seçilebilsin ya da videoya gömülsün.

## Faz 8 — Ekran ekran görsel düzeltmeler
- [ ] Film & Dizi arşivi: sağdaki filtre paneli yeniden tasarlansın; puan filtresi "en az X" eşiği olsun (10 alan film 9+, 8+, 7+ hepsinde görünür).
- [ ] Futbol: maç olmayan gün/haftalar gizlensin; şık, hızlı, yatay kayan takvim; tüm liglerde en yeni maç üstte (Süper Lig'de şu an değil).
- [ ] Çark & Çekiliş: oranları simetrik, dengeli yeni yerleşim.

## Faz 9 — Genel kalite turu (en son)
- [ ] Tüm uygulamada yazım hataları, taşan ya da kırılan yazılar, oran ve hizalama hataları (ör. tarayıcı eklentisi kartındaki `chrome://extensions` satırı) taranıp düzeltilsin.

## Eskiden kalan
- [ ] Dikte iyileştirmesi: Silero VAD, sessizken işlem yapmama, uzun duraklamaları koruma.
- [ ] İsteğe bağlı oyun içi (hook) yakalama modu.
- [ ] Sesli klip komutunun gerçek kullanımda denenip hassasiyetinin ayarlanması.
