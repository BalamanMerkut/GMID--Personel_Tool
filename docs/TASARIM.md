# GMID Tool — Game Mansion In Discord
## Tasarım Dokümanı · v0.14 (taslak)

> **Durum:** Faz 1 (İskelet), Faz 2 (Günlük araçlar), Faz 3a (Sunucular) ve Faz 5 (Video İndirici) kodlandı. Sonraki fazlar bu dokümana göre ilerliyor.
> Bu doküman birlikte güncelleniyor. Kesinleşen kararlar ✅, cevap bekleyenler ❓ ile işaretli;
> hepsinin özeti **Bölüm 11**'de.

---

## İçindekiler
1. [Vizyon ve temel ilkeler](#1-vizyon-ve-temel-ilkeler)
2. [Uygulama yapısı (kategoriler ve sekmeler)](#2-uygulama-yapısı-kategoriler-ve-sekmeler)
3. [Modüller](#3-modüller)
4. [Ek özellikler (öneriler)](#4-ek-özellikler-öneriler)
5. [Teknik mimari](#5-teknik-mimari)
6. [Veri klasörü düzeni (derli toplu yapı)](#6-veri-klasörü-düzeni-derli-toplu-yapı)
7. [Veritabanı taslağı](#7-veritabanı-taslağı)
8. [Gelecek: çevrim içi sürüm ve GMID evreni](#8-gelecek-çevrim-içi-sürüm-ve-gmid-evreni)
9. [Yol haritası](#9-yol-haritası)
10. [Riskler ve yasal notlar](#10-riskler-ve-yasal-notlar)
11. [Kesinleşen kararlar ve açık sorular](#11-kesinleşen-kararlar-ve-açık-sorular)

Ekler: [A — Oyun ve film puanlama araştırması](ARASTIRMA-PUANLAMA.md) ·
[B — Teknik fizibilite araştırması](ARASTIRMA-TEKNIK.md) ·
[C — Oyun içi panel, otomatik bilgi ve galeri araştırması](ARASTIRMA-OVERLAY-METADATA.md)

**Görsel taslak:** [taslak/gmid-tool-taslak.html](taslak/gmid-tool-taslak.html) — tıklanabilir prototip (açılış animasyonu, Giriş Salonu, Oyun Arşivi ve puanlama kartı, Kliplerim, Notlar, Ses & Mikrofon, Oyun İçi Panel). Tarayıcıda açılır.

---

## 1. Vizyon ve temel ilkeler

### 1.1 İsim ve hikâye

**GMID = Game Mansion In Discord.** Discord'da kurulmuş bir oyun malikânesi; Butler'ı, yapay zekâ
botu, müzik botu olan kendi oyun evrenimiz. **GMID Tool** da bu malikânenin **alet çantası**:
malikâne sakinlerinin bilgisayarında duran; oyunlarını, film-dizilerini, notlarını, kliplerini,
indirdiği videoları ve Windows'taki küçük can sıkıcı işleri tek bir şık pencerede toplayan uygulama.

Uygulama **Merkut Studios** imzasını taşır: açılışta Merkut Studios logosu belirir (§3.13), "Hakkında"
ekranında *GMID Tool · Merkut Studios* yazar.

### 1.2 Temel ilkeler

| İlke | Pratikte ne demek? |
|------|--------------------|
| **Optimizasyon** | Tepside beklerken ve oyun oynarken neredeyse sıfır kaynak (hedef: **< 30 MB RAM, ~%0 CPU**). Hızlı açılış (< 1 sn). |
| **Güzel görünüm** | Arka plan resmi/GIF, cam efektli paneller, oyun kapakları, yumuşak geçişler. Açtığında "vay" dedirtmeli. |
| **Anlaşılabilirlik** | Her ekran tek bir işi yapar. En fazla 2 tıkla her şeye ulaşılır. Türkçe arayüz, net ikonlar, boş ekranlarda "ne yapmalıyım" ipucu. Elle veri girmek en aza iner (bilgiler internetten otomatik gelir). |
| **Derli toplu** | GMID'in **kendi ürettiği her şey** (indirilen videolar, notlar, arka planlar, veritabanı, yedekler) tek bir klasörde durur: `Belgeler\GMID Tool`. Başka programların dosyaları (ör. NVIDIA klipleri) **yerinde kalır**, ama uygulamanın içinde **tek yerde, görsel olarak** gösterilir. Dosya gezgininde klasör aramak yerine her şeyi uygulamadan görür, çift tıklayıp açarsın. |

### 1.3 Denge kuralı: güzellik ↔ optimizasyon ✅

İkisinden de vazgeçmiyoruz. Kural şu:

> **Güzellik, sadece sen bakarken maliyet üretir.**
> Pencere açıkken uygulama tüm şıklığıyla çalışır; pencere kapalıyken, küçültülmüşken veya
> bir oyun açıkken görsel maliyet **sıfıra** iner.

Bunu sağlayan kurallar:
- **Ucuz güzellik serbest:** Renkler, yazı tipleri, gölgeler, köşeler, kapak resimleri, sabit arka plan — neredeyse hiçbir şeye mal olmaz, cömertçe kullanılır.
- **Pahalı güzellik akıllı:** Hareketli arka plan (video/GIF) ve bulanık cam efektleri ekran kartıyla çizilir, sadece görünürken çalışır; pencere arkada kalınca veya oyun başlayınca otomatik durur.
- Animasyonlar yalnızca ekran kartının "bedava" yaptığı türden (kayma, solma) olur; uygulamayı kasan ağır efektler kullanılmaz.
- **Görünüm kalitesi ayarı:** `Otomatik (önerilen)` · `Yüksek` · `Hafif`. Otomatik mod, bilgisayar zorlanırsa (ör. dizüstü pilde) efektleri kendisi azaltır.

### 1.4 Kapsam ✅

Başlangıçta **yerel (internetsiz çalışan), Windows 10/11**, sadece senin bilgisayarında ve uzun süre
sadece sen kullanacaksın. Arkadaşların da ileride puan girebilsin istiyorsun; ne zaman VDS'e geçileceği
belli değil. Bu yüzden:
- **Veri modeli baştan çok kişili** kuruluyor (her puanın, notun bir "yazarı" var).
- Sunucu gelene kadar **zorunlu hiçbir çevrim içi özellik yok.**
- Ortak arşiv geldiğinde (§8) hiçbir şeyi yeniden yazmak gerekmeyecek; istenirse sunucusuz bir ara çözüm de var (öneri #9).

### 1.5 Görsel kimlik: Oyun Malikânesi ✅

Üç logo tek bir temada buluşuyor: **gece, altın ve neon** — modern bir oyun malikânesi.

| Logo | Kullanıldığı yer | Dosya |
|------|------------------|-------|
| **Merkut Studios** (turkuaz kartal) | Açılış animasyonu, Hakkında ekranı | `assets/marka/merkut-studios.jpg` |
| **GMID** (altın şato) | Uygulama ikonu, görev çubuğu, sistem tepsisi, sol menünün üstü | `assets/marka/gmid-logo.webp` |
| **GMID AI Butler** (neon uşak) | Sadece renk ilhamı (neon camgöbeği ve mor) | `assets/marka/gmid-ai-butler.webp` |

**Renk paleti** (logolardan ölçüldü):

| Rol | Renk | Kaynak | Nerede? |
|-----|------|--------|---------|
| Gece (zemin) | `#121417` | — | Pencere zemini |
| Kömür (paneller) | `#2F3235` | GMID logosu zemini | Kartlar, menü, paneller |
| **Malikâne Altını** (ana vurgu) | `#E3C270` · parlama `#F0D878` | GMID logosu | Seçili menü, ana düğmeler, puan yıldızları, ince altın çizgiler |
| **Merkut Turkuazı** (ikincil vurgu) | `#35A0A2` | Merkut Studios | Aktif durumlar, ilerleme çubukları, bağlantılar |
| Neon Camgöbeği | `#60D8D8` | Butler | Ekran göstergesi, bildirim, "canlı" durumlar (ör. oyun oynanıyor) |
| Lacivert | `#0B203E` | Merkut Studios | Açılış ekranı geçişi, koyu vurgu alanları |
| Butler Moru | `#7848A8` | Butler | Çok az: etiketler, özel rozetler |

**Tarz:**
- GMID logosundaki gibi **ince çizgi (line-art) ikonlar**, seçiliyken hafif **altın parlama**.
- Koyu zemin + cam paneller; arka plan resmi/GIF'i bunların arkasında görünür (§3.10).
- Varsayılan arka plan: koyu zeminde çok hafif altın bir şato silueti (sabit resim, maliyeti yok).
- Yazı tipi: başlıklarda logodaki gibi yuvarlak hatlı kalın bir yazı tipi (ör. *Montserrat*), metinde okunaklı *Inter*.

**Menü isimleri:** Kategoriler malikânenin odaları; içlerindeki sekmeler **düz ve anlaşılır** isimde kalır
(tema havası verir ama "bu ne işe yarıyordu?" dedirtmez). Bkz. §2.

---

## 2. Uygulama yapısı (kategoriler ve sekmeler)

Sol tarafta daraltılabilir bir menü (en üstte altın GMID logosu), sağda içerik. Kategoriler malikânenin
odaları, sekmeler düz isimli:

```
🏰 Giriş Salonu          → Ana sayfa: bugün/bu hafta oynanan süre, son klipler, yaklaşan
                            hatırlatıcılar, son notlar, devam eden indirmeler

🎮 Oyun Salonu
   ├─ Sunucular          → GMID topluluğunun oyun sunucuları: açık mı, kaç kişi, harita; tek tıkla Bağlan
   ├─ Kütüphanem         → Steam / Epic / EA / elle eklenen oyunlar, kapaklar, oynama süreleri
   ├─ Oturum Geçmişi     → Hangi gün hangi oyunu ne kadar oynadım (grafik)
   ├─ Kliplerim          → Ekran görüntüleri ve klipler (NVIDIA Instant Replay vb.), oyuna göre
   └─ Oyun Modu          → Tek tıkla "oyuna hazırlan" profili

🍿 Eğlence Salonu
   ├─ Oyun Arşivi        → Puanladığımız oyunlar, yorumlar, notlar + tür/etiket filtreleme
   ├─ Film & Dizi Arşivi → Aynısı film ve diziler için
   └─ Video İndirici     → Bağlantı yapıştır + indirme kuyruğu + "Videolarım" kütüphanesi (IDM benzeri)

🧰 Çalışma Odası
   ├─ Notlar
   ├─ Hatırlatıcılar
   ├─ Sayaç              → Kronometre + geri sayım
   ├─ Ses & Mikrofon     → Kulaklık/hoparlör geçişi, mikrofon seviyesi kilidi, kısayollar
   └─ Format Sonrası Kurulum

⚙️ Kontrol Odası        → Ayarlar: görünüm (arka plan, kalite, açılış animasyonu), kısayol
                            tuşları, başlangıçta açılma, veri klasörü, yedekleme, eklenti bağlantısı
```

**Pencereyi açmadan erişim:**
- **Oyun İçi Panel** (Steam'deki `Shift+Tab` gibi): oyundan çıkmadan açılan yarı saydam panel — bkz. §3.11.
- **Sistem tepsisi ikonu** (saatin yanı): sağ tık → ses cihazı, mikrofon, hızlı not, hatırlatıcı, sayaç.
- **Genel kısayol tuşları** — tam liste §3.8'de, hepsi ayarlardan değiştirilebilir.

✅ Oyun arşivine hem **Eğlence Salonu → Oyun Arşivi**'nden hem de **oyunun kütüphane kartından** ulaşılır (veri tek yerde).
✅ Film'in yanında **dizi** de var.

---

## 3. Modüller

Her modül için: **Amaç → MVP (ilk sürümde olacaklar) → Sonra (sonraki sürümler) → Teknik not.**

### 3.1 Video İndirici + Chrome/Opera Eklentisi (IDM benzeri) ✅ *(Faz 5 — kodlandı)*

> **Kodlanan hâli (özet):**
> - **Araçlar ilk kullanımda iner:** yt-dlp (~18 MB), FFmpeg (~89 MB, sadece ffmpeg/ffprobe ve kütüphaneleri) ve
>   Deno (~43 MB) resmî GitHub sürümlerinden `Araclar\` klasörüne. Kurulum dosyası küçük kalır. yt-dlp günde en fazla
>   bir kez, boştayken kendini günceller; "Şimdi güncelle" ve "Araçları yeniden indir" düğmeleri var. İnternet
>   bağlantıları Windows'un sertifika deposunu ve vekil sunucu ayarını kullanır (antivirüs HTTPS taraması olan
>   bilgisayarlarda da çalışsın diye).
> - **Kalite kartları** sitenin gerçek biçim listesinden hesaplanır: her çözünürlük için önce her yerde açılan
>   H.264/MP4, sonra VP9, sonra AV1; doğrudan indirme parçalı yayından önce. Tahmini boyut, inecek dosyaların
>   toplamıdır. Önerilen: 1080p ya da altındaki en yüksek. Ayrıca "Sadece ses (MP3)".
> - **Kuyruk:** aynı anda 1–4 indirme (varsayılan 2), duraklat / devam ettir (kaldığı yerden), iptal (yarım dosyalar
>   silinir), hata olursa anlaşılır Türkçe mesaj ve "Tekrar dene". Uygulama kapanırken inenler açılışta "duraklatıldı".
> - **Dosya adları:** `Başlık [kimlik] 1080p.mp4`, ses için `Başlık [kimlik] (ses).mp3` — aynı videonun farklı
>   kaliteleri birbirinin üzerine yazmaz. Küçük resimler `Kapaklar\Videolar\`.
> - **Eklenti köprüsü:** Native Messaging yerine **sadece bu bilgisayardan erişilen küçük bir yerel sunucu**
>   (127.0.0.1, port 47913–47917). Sebep: Native Messaging ayrı bir yardımcı program ve her tarayıcı için ayrı kayıt
>   defteri girdisi istiyor; Opera'da çalışıp çalışmadığı belirsizdi. Güvenlik: eklenti bir kez uygulamada gösterilen
>   **6 haneli kodla** eşleşir (10 dk geçerli, 5 deneme) ve gizli bir anahtar alır; web sitelerinden gelen istekler
>   reddedilir.
> - **Eklenti:** araç çubuğu penceresi (kalite kartları + inen işlerin ilerlemesi), YouTube/X/Instagram/TikTok video
>   sayfalarında sol altta "GMID ile indir" düğmesi, sağ tık menüsünde "GMID Tool ile indir" (önerilen kaliteyle).
>   Instagram/X/Facebook'ta o sitenin çerezleri indirme süresince geçici dosyayla verilir, iş bitince silinir.
>   Eklenti dosyaları uygulamanın içinde gelir; "Hazırla" ile `Eklenti\` klasörüne yazılır.
> - **Çalma listeleri (v0.11):** liste bağlantısı → videolar seçilir, kalite seçilir, toplu iner; `Videolar\<Site>\<Liste adı>\`.
> - **Her sitede yakalama (v0.11):** sayfa tanınmazsa eklenti oynatıcının yüklediği mp4/HLS/DASH kaynağını ağ trafiğinden
>   yakalar; uygulama sayfa adresi (Referer), tarayıcı kimliği ve sayfa başlığıyla indirir. Video üstü düğme, sağ tık
>   kalite menüsü (istenen kalite yoksa en yakını).
> - **Oynatıcı ve yazılar (v0.11):** uygulama içi oynatıcı (MP4/WebM; MKV dışarıda açılır), sağda senkron yazılar,
>   o anki satır/kelime işaretli. Kaynak: sitenin altyazısı (YouTube'da önce videonun kendi dilindeki kelime zamanlı
>   otomatik altyazı) ya da yerel Whisper (whisper.cpp; model `Araclar\whisper\models`). `.srt`/`.lrc` dosyası yazılır.
> - **v0.12 (geri bildirim turu):**
>   - *Kendiliğinden yeniden deneme:* geçici hatalar (403, 5xx, zaman aşımı, bağlantı kopması) 3 kez, artan aralıkla
>     (5/10/20 sn) yeniden denenir; durum "Tekrar deneniyor (n/3)". Hata mesajları sebebe göre (internet ≠ site reddi).
>   - *Gizli yayın listeleri:* eklenti sayfanın kendi dünyasında (`sniff.js`, MAIN world) oynatıcının indirdiği
>     yanıtların içeriğine bakar; `#EXTM3U` ile başlayan her yanıt (adı `.txt`/`.png` olsa da) HLS olarak yakalanır.
>     Gömülü oynatıcıda (iframe) Referer olarak iframe'in adresi kullanılır. X/Instagram akışında videonun kendi
>     gönderi bağlantısı önce denenir.
>   - *Şarkı sözü veritabanı:* "Otomatik" kaynakta önce LRCLIB (lrclib.net; satır zamanlı sözler; yalnızca şarkı adı,
>     sanatçı ve süre gönderilir, süre ±6 sn tutmalı), sonra site altyazısı, sonra Whisper. Ayardan kapatılabilir.
>   - *Whisper uydurmaları:* dil kaydın ortasındaki 30 sn'den bulunur (girişteki müzik yanıltmasın), başlık ipucu
>     (`--prompt`) verilir, konuşma dışı simgeler bastırılır; "Altyazı M.K.", "Thanks for watching" gibi eğitim
>     verisi imzaları ve uzun sessizliğe yayılmış, aynen tekrarlanan kısa satırlar atılır.
>   - *Yeni oynatıcı:* özel kontroller (oynat/duraklat, önceki/sonraki, karıştır, tekrar: kapalı/liste/parça,
>     ilerleme, hız menüsü, ses kaydırıcısı + sessiz, tam ekran), kapağa/videoya tıklayınca durur, **Sahne** ve
>     **Liste** görünümü (solda parçalar, sağda sözler), Spotify benzeri alt çubuk, Windows medya tuşları.
> - **v0.13:**
>   - *Medya Oynatıcı ayrı ekran* (Eğlence Salonu): kütüphane (Müzik / Videolar / site / çalma listesi süzgeçleri,
>     "Hepsini çal"); Video İndirici yalnızca indirme işleri ve son indirilenler. Oynatıcı uygulama genelinde
>     yaşar: kapatınca (Esc / ⌄) küçülür, başka ekranlarda altta çalma çubuğu, video köşede küçük oynar.
>   - *Tam ekran düzeltildi:* filmde görüntü bütün ekranı kaplar, kontroller altta süzülür, fare durunca gizlenir.
>   - *Dublaj ve altyazı:* çözümlemede ses dilleri (biçimlerin `language` alanı) ve sitenin altyazıları listelenir;
>     indirirken seçilir (ayardaki tercih: Türkçe dublaj, Türkçe altyazı). Seçilen dil `ba[language=…]` ile,
>     altyazılar video bittikten sonra ayrı bir `--skip-download --write-subs` çağrısıyla `<ad>.<dil>.vtt` olarak
>     iner (altyazı hatası videoyu bozmaz). Eklenti oynatıcının ayrıca yüklediği WEBVTT/SRT dosyalarını da
>     içeriğinden tanır ve videoyla birlikte gönderir. Oynatıcıda **CC** menüsü; tercih edilen dil kendiliğinden açılır.
>   - *MP3 sabit bit hızı (320K CBR):* değişken hızlı MP3'te ileri sarınca sözler kayıyordu.
> - **v0.14 · Sesle yazma (Wispr Flow benzeri, tamamen yerel):**
>   - *Tuş:* `WH_KEYBOARD_LL` kancası yalnızca izler (tuşları engellemez, programların gönderdiği tuşları saymaz).
>     Ctrl (sol/sağ) + **sol** Alt, başka tuş olmadan 250 ms basılı → kayıt; AltGr'nin sahte sol Ctrl'u
>     (scanCode 0x21D) ve sağ Alt sayılmaz. Araya tuş girerse iptal. Alt bırakılınca menü açılmasın diye 0xE8
>     "maske" tuşu gönderilir.
>   - *Kayıt:* WASAPI paylaşımlı mod, `AUTOCONVERTPCM` ile doğrudan 16 kHz tek kanal 16 bit (dönüştürme Windows'ta).
>   - *Yazıya dökme:* `whisper-server` (model bir kez yüklenir; `/inference`, multipart), istekte ipucu: özel
>     sözcükler + noktalamalı örnek cümle. NVIDIA (CUDA 12) sürümü `Araclar\whisper-cuda\`; açılamazsa işlemci.
>     Şarkı sözü çıkaran `whisper-cli` de CUDA sürümünü önce dener.
>   - *Toparlama:* `llama-server` (llama.cpp CUDA 12 + cudart) + Gemma 3 4B Q4_K_M; OpenAI uyumlu
>     `/v1/chat/completions`, sıcaklık 0.2. Çıktı denetlenir (boş, %30'dan kısa ya da çok uzunsa ham yazı).
>   - *Yapıştırma:* Ctrl/Alt/Shift/Win bırakılınca pano + `SendInput` Ctrl+V; 0,7 sn sonra eski pano yazısı geri
>     konur. Yönetici olarak açılmış pencerelere yapıştırılamaz → son 20 dikte ayarlarda kopyalanabilir.
>   - Sunucular 15 dk kullanılmazsa kapanır; tuşa basınca konuşma sürerken yeniden yüklenir.
> - **v0.15 (geri bildirim):** Medya Oynatıcı **Müzik** (şarkı listesi) ve **Videolar** (kartlar, site süzgeci)
>   olarak ikiye ayrıldı. Tam ekranda fare pencerenin her yerinde izlenir, kontrollerin üstündeyken gizlenmez.
>   Kenar çubuğundaki gösterge duraklatınca durur. Eski şarkılar: LRCLIB'de yalnızca düz söz varsa, yazı oradan
>   alınır; zamanlama sitenin otomatik altyazısıyla ya da Whisper'ın duyduğu kelimelerle **hizalanarak**
>   (Needleman–Wunsch, Türkçe harf sadeleştirme) bulunur ("lyrics-timed"). Sesle yazma: mikrofon 90 ms'de açılır
>   (ilk hece kaçmaz), 220 ms'de başlangıç sesi; bırakınca bitiş sesi; gösterge penceresi önceden hazırlanır ve
>   gizleme sayacı pencere göründükten sonra başlar ("Yazıya dökülüyor…" takılı kalmaz).
> - **v0.16:** Kendi çalma listeleri (göç 8: `playlists`, `playlist_items`; şarkı silinince listeden düşer):
>   Müzik'te "+ Yeni liste", şarkı seçme penceresi (işaretleme sırası liste sırası), şarkı satırında "listeye ekle".
>   Tam ekranda kontroller görüntünün üstüne binmez, altta ayrı şerit; fare durunca kalkar, alt kenarda görünmez
>   bir "uyandırma bölgesi" var. Mini videoda sağ üst kapat, sağ alt büyüt. Sesle yazmada yazılı OSD yerine
>   ekranın alt ortasında yazısız gösterge (`dikte` penceresi): dinlerken mikrofon seviyesiyle oynayan dalga ve
>   süre, yazıya dökerken üç nokta; zamanlayıcıyla değil durumla kapanır.
> - **v0.17 — Faz 3b-1 (Kütüphanem + Oturum Geçmişi):** göç 9: `games` (kaynak + kaynak kimliği tekil; kurulum
>   klasörü, exe listesi, başlatma adresi, Steam appid, kapak, bilgiler, platform süresi) ve `play_sessions`.
>   "Oyunları tara": Steam (`libraryfolders.vdf`, `appmanifest_*.acf`, `localconfig.vdf` süreleri) ve Epic
>   (`Manifests/*.item`) okunur, istediklerini seçip içe aktarırsın. Elle ekleme: çalışan pencereli
>   uygulamalardan ya da .exe seçerek. Canlı algılama 5 sn'de bir süreç listesine bakar (kurulum klasörü ya da exe
>   adı eşleşmesi; hiçbir şey enjekte edilmez); 30 sn'den kısa oturumlar silinir, açık oturum dakikada bir kaydedilir,
>   uygulama çökerse açılışta kapatılır. Bilgi ve kapak: Steam mağazası (Türkçe açıklama, tür, geliştirici, yıl;
>   `library_600x900` kapak `Kapaklar/Oyunlar/`). Kütüphanem: kapak ızgarası, kaynak süzgeci, arama, sıralama,
>   "Şu an oynuyorsun" şeridi, ayrıntı penceresinde Oyna / Klasör / **Gerçek oynama** ve **Steam'deki süre** ayrı.
>   Oturum Geçmişi: 7/30 gün, günlük yığılmış çubuk grafik (ilk 5 oyun renkli, gerisi "Diğer"), gün gün oturumlar.
> - **v0.18 — Faz 3b-2 (Oyun Arşivi):** göç 10: `reviews` (yazar, konu, soru puanları JSON — `null` = "Yok",
>   elle düzeltme, genel puan, tek cümle, notlar, durum, tavsiye, bitirme tarihi; yazar+konu tekil), `games.tags`
>   (Türkçe etiket listesi) ve `games.in_library` (puanlanmış ama kurulu olmayan oyunlar yalnızca arşivde).
>   Etiketler Steam mağaza sayfasındaki kullanıcı etiketlerinden (`InitAppTagModal`) ve kategorilerden tek bir Türkçe
>   listeye çevrilir ("Action Roguelike", "Rogue-lite" → **Roguelike**; bilinmeyenler alınmaz). Puanlama kartı:
>   5 kaydırıcı (7'den başlar), Hikâye ve Performans'ta **Yok**, genel puan otomatik (35/20/20/15/10, "Yok"un payı
>   oransal dağılır) + yarımşar ±1 elle; durum (Oynuyorum · Bitirdim · %100 · Bıraktım · İstiyorum), tavsiye, notlarda
>   `||spoiler||`. Keşfet: sağda filtre kutusu (tür ve etiket — ilk 8 + "Tümünü göster", etiketler VE ile; puan 7+/8+/9+;
>   durum, tavsiye, mağaza VEYA ile), her seçeneğin yanında seçilirse kalacak oyun sayısı, sıfırsa soluk; seçilenler
>   ✕'li etiketler, "Temizle"; dar pencerede sağdan çekmece. Sıralama: puan, son oynama, süre, çıkış yılı, son puanlanan.
>   **Bana bir oyun seç**: filtreye uyanlardan (bırakılan ve "uzak dur" denenler hariç) rastgele, kısa bir zar animasyonu.
>   Arşive ekleme: kütüphaneden ya da Steam'de adıyla aratarak; Steam'de yoksa yalnızca adıyla. Son 30 günde oynanıp
>   puanlanmamış oyunlar arşivin üstünde "puanını bekliyor" şeridinde. Kütüphanem kartlarında puan rozeti, oyun
>   penceresinde "Puanla"; puanlanmış oyun kütüphaneden kaldırılırsa arşivde kalır.
> - **v0.19 — Faz 3b-3 (Kliplerim):** göç 11: `captures` (yol tekil, tür, kaynak, oyun, klasör/dosya adındaki oyun
>   ipucu, elle ad, boyut, süre, çözünürlük, küçük resim, favori, elle seçilen oyun). İzleme 15 sn'de bir:
>   Videolar kökünde OBS adları, `Captures` (Xbox), `Radeon ReLive` (AMD), `NVIDIA\<Oyun>` ve NVIDIA adlandırmasına
>   uyan (`Oyun 2024.10.11 - 21.33.12.02.DVR.mp4`) oyun klasörleri; Steam `userdata\*\760\remote\<appid>\screenshots`;
>   `C:\Medal`; kullanıcının eklediği klasörler. Kökteki rastgele filmler alınmaz. Dosya boyutu bir tur sabit kalınca
>   eklenir. Oyun: Steam appid → çekildiği an açık oyun (oturum ±) → klasör/dosya adı; kütüphaneye sonradan eklenen oyunla
>   10 dakikada bir yeniden eşleşir; elle seçilen korunur. Küçük resim ve süre ffmpeg ile (`Kapaklar\Klipler`).
>   Yeni klipte gösterge ("Klip kaydedildi — Valorant (0:30)"). Ekran: tür süzgeci, oyun seçimi, oyuna göre gruplar,
>   üzerine gelince sessiz önizleme, tıklayınca büyük görünüm (←/→), çift tıkla varsayılan programda açma; favori,
>   ad, oyun değiştirme, klasörde göster, sil (Geri Dönüşüm Kutusu). **Discord'a sığdır:** süreye göre bit hızı ve
>   çözünürlük (≤ 10 MB, gerekirse yeniden), kopya `Discord'a Hazır` (3 gün sonra silinir) ve panoya **dosya** olarak
>   (Discord'da Ctrl+V); zaten küçükse kendisi. Kontrol Odası → Oyunlar: klasörler, gösterge, eski klip temizliği
>   (favori olmayan, 30/60/90 günden eski; varsayılan kapalı).

**Amaç:** O an açık sekmedeki videoyu (YouTube, Twitter/X, Instagram…) yakalamak, mevcut
çözünürlükleri listelemek, seçileni **uygulamanın kendi Videolar klasörüne** indirmek.

**Nasıl çalışacak (akış):**
1. Tarayıcıda video olan bir sayfadasın → eklenti ikonunda bir rozet çıkar / videonun üstünde küçük "İndir" düğmesi belirir.
2. Tıklayınca eklenti sayfanın adresini masaüstü uygulamasına yollar.
3. Uygulama videonun kaynağını çözer ve seçenekleri döndürür: `2160p · 1440p · 1080p · 720p · 480p · Sadece ses (MP3/M4A)` + tahmini boyutlar.
4. Seçtiğin kalite indirilir, ilerleme hem eklentide hem uygulamada görünür.
5. Bitince Windows bildirimi: "İndirme tamamlandı — Aç / Klasörde göster".

**Uygulamada nerede?** ✅ Video indirici uygulamanın **en görünür** parçalarından biri:
- Eğlence Salonu'nda kendi sekmesi: **Video İndirici** (menüde devam eden indirme sayısını gösteren rozet).
- Üst çubukta her ekrandan görünen indirme göstergesi: "2 indiriliyor · %47" → tıklayınca Video İndirici açılır.
- Giriş Salonu'nda "Devam eden indirmeler" kutusu.

**Video İndirici ekranı (yukarıdan aşağıya):**
1. **Bağlantı yapıştır** kutusu → "Kaliteleri getir" → kalite kartları (2160p · 1440p · 1080p *önerilen* · 720p · 480p · sadece ses MP3), her birinde tahmini boyut → **İndir**. Tarayıcı açık olmasa da çalışır.
2. **Eklenti durumu:** "Chrome eklentisi bağlı · Opera eklentisi bağlı".
3. **İndirmeler** kuyruğu: küçük resim, başlık, site, kalite, ilerleme çubuğu, hız, kalan süre, duraklat / iptal.
4. **Videolarım:** indirilenler; siteye göre sekmeler (Tümü · YouTube · X · Instagram), çift tıkla aç.

**Tarayıcı eklentisi (Chrome / Opera):** Video olan sayfada eklenti simgesinde rozet çıkar; tıklayınca küçük bir
pencerede kaliteler listelenir → **İndir**. Videonun üstünde ayrıca küçük bir "GMID ile indir" düğmesi belirir.
İndirme başlayınca GMID Tool'un kuyruğunda görünür. (Görsel taslakta "Eklenti nasıl görünüyor?" ile görülebilir.)

**MVP**
- YouTube, Twitter/X, Instagram (ve yt-dlp'nin desteklediği yüzlerce site, ücretsiz bonus).
- Çözünürlük seçimi, sadece ses seçeneği, indirme kuyruğu, duraklat/iptal.
- **Videolarım** sekmesi: küçük resimli kartlar (başlık, kaynak site, süre, boyut, tarih); arama ve filtre; üzerine gelince kısa önizleme; **çift tık → video açılır**; sağ tık → klasörde göster / sil.
- Dosyalar arka planda `Belgeler\GMID Tool\Videolar\` altına, siteye göre alt klasörlere iner (`YouTube\`, `Twitter\`…). Klasöre girmen hiç gerekmez; hepsi uygulamada görünür.

**Sonra**
- Oynatma listesi / kanal toplu indirme, altyazı indirme, video kırpma (başlangıç–bitiş).
- Panodan otomatik link yakalama ("Panoda YouTube linki var, indireyim mi?").

**Teknik not:** Eklenti tek başına indirme yapmaz; sadece "kapı zili" görevi görür. Sayfa adresini
Chrome'un resmî **Native Messaging** kanalıyla (port açmadan) masaüstü uygulamasına iletir. Asıl işi
uygulamanın içindeki **yt-dlp + ffmpeg + deno** üçlüsü yapar (yüksek çözünürlüklerde görüntü ve ses
ayrı gelir, ffmpeg birleştirir; YouTube 2025 sonundan beri deno'yu da gerektiriyor). YouTube sık
değiştiği için yt-dlp kendini otomatik günceller. Instagram/X gibi giriş isteyen sitelerde eklenti
**yalnızca o sitenin** çerezlerini geçici olarak uygulamaya verir, iş bitince silinir.
Ayrıntılar: [Ek B](ARASTIRMA-TEKNIK.md) §1.

> ⚠️ **Önemli:** Chrome Web Store, YouTube'dan indirme yapan eklentileri kabul etmiyor. Bu yüzden
> eklenti mağazadan değil, **"Geliştirici modu → Paketlenmemiş öğe yükle"** ile kurulacak (kurulumu
> adım adım ben anlatacağım). Opera, Chrome eklentilerini doğrudan çalıştırabildiği için
> **aynı eklenti Opera'da da çalışacak**.

❓ Varsayılan kalite: "her seferinde sor" mu, "hep en iyisi" mi? Videonun üstüne düğme eklensin mi? (soru 4)

---

### 3.2 Oyun Kütüphanesi ve Süre Takibi (Discord tarzı algılama)

**Amaç:** Hangi platformdan olursa olsun oynadığın oyunları otomatik yakalayıp kaç saat
oynadığını kaydetmek.

**İki katmanlı algılama:**

| Katman | Ne yapar? | Kaynak |
|--------|-----------|--------|
| **1. Platform içe aktarma** | Steam / Epic / EA'da kurulu (ve Steam'de geçmişte oynanmış) oyunları ve **platformun kendi tuttuğu toplam süreyi** içe aktarır. | Steam yerel dosyaları + (isteğe bağlı) Steam Web API, Epic/EA kurulum kayıtları |
| **2. Canlı algılama (Discord gibi)** | Çalışan programları birkaç saniyede bir hafifçe kontrol eder; bilinen bir oyun açılınca **oturum başlatır**, kapanınca bitirir. Platformdan bağımsız: Battle.net, Riot, emülatörler, bağımsız oyunlar… | Discord'un herkese açık "algılanabilir oyunlar" listesi + Steam/Epic kurulum klasörleri + elle eklenen .exe'ler |

**MVP**
- İlk açılışta "Oyunlarını tara" sihirbazı → bulunan oyunlar listelenir, istemediklerini çıkarırsın.
- Her oyun için: **otomatik kapak** ve bilgiler (§3.3), toplam süre (platform + uygulamanın ölçtüğü), son oynama, oturum sayısı.
- **Oturum geçmişi**: günlük/haftalık grafik ("Bu hafta 14 saat oynadın, %60'ı Elden Ring").
- Tanınmayan bir oyun için: "Şu an çalışan uygulamalardan oyun ekle" düğmesi.
- AFK algılama (isteğe bağlı): 15 dk klavye/fare hareketi yoksa süreyi saymayı durdur.

- ✅ **"Kütüphaneye ekleyeyim mi?" (v0.21):** Kütüphanede olmayan bir program açılınca sorulur: Discord'un herkese açık
  bilinen oyunlar listesinde varsa 20 sn sonra, listede yoksa 1 dakikadan uzun tam ekran çalışırsa (tarayıcı, video
  oynatıcı, Windows programları hariç). Sağ altta sessiz kart: **Ekle · Şimdi değil · Bir daha sorma**; cevaplanmayanlar
  Kütüphanem'in üstünde "Algılanan oyunlar" olarak durur (ad düzeltilip eklenebilir). Ayarlardan kapatılabilir.

**Sonra:** Kütüphaneden oyunu doğrudan başlatma (Playnite gibi), yıllık "GMID Wrapped" özeti.

**İki ayrı süre:** Steam'in tuttuğu süre, kart toplama / süre artırma programlarıyla şişebilir.
Bu yüzden her oyunda iki sayı görünür: **"Gerçek oynama"** (GMID'in ölçtüğü, oyun gerçekten açıkken) ve
**"Steam'deki süre"**. İstatistikler ve Wrapped gerçek oynamayı kullanır.

**Teknik not:** Süreç kontrolü 5 sn aralıkla, sadece program adı karşılaştırmasıyla yapılır — işlemciye
etkisi ölçülemeyecek kadar az. Oyunların içine **hiçbir şey enjekte edilmez** (anti-cheat güvenliği).
Ayrıntılar: [Ek B](ARASTIRMA-TEKNIK.md) §2.

❓ Steam Web API anahtarı / AFK süresi (soru 3)

---

### 3.3 Oyun Arşivi — Puanla, Yaz, Keşfet

**Amaç:** Arkadaşlar arasında, samimi bir şekilde oyunları puanlayıp yorum ve not yazdığımız; sonra
**"canım roguelike bir şey oynamak istiyor"** dendiğinde tür seçip filtreleyerek eski puanlarımızı ve
notlarımızı görebildiğimiz arşiv.

#### a) Puanlama kartı: 5 kısa soru ✅

Sadece "1–10 kaç?" diye sormuyor, ama ayrıntıya da boğmuyor. **5 kısa soru**, hepsi tek kaydırıcı,
toplam ~30 saniye. Genel puan cevaplardan **otomatik hesaplanır**; içine sinmezse elle oynayabilirsin.

```
┌───────────────────────────────────────────────────────────────────┐
│ [KAPAK]  Hades II                                                  │
│          Roguelike · Aksiyon · İzometrik        2025 · Supergiant  │
│                                                                   │
│  🎮 Oynaması ne kadar zevkli?              ●━━━━━━━━━○  9         │
│  📖 Hikâye ve atmosfer nasıl?              ●━━━━━━━○━━  8   [Yok] │
│  🎨 Görsellik ve ses nasıl?                ●━━━━━━━━○━  9         │
│  ⚙️ Performans / optimizasyon nasıl?       ●━━━━━━━━○━  9         │
│  ❤️ Seni ne kadar sardı, aklında kaldı mı? ●━━━━━━━━━○ 10         │
│                                                                   │
│  ⭐ Genel puan: 9.0 / 10  (otomatik — istersen ±1 değiştir)         │
│                                                                   │
│  Tek cümle   "Bir tur daha derken sabah oldu."                     │
│  Durum       [Oynuyorum] [Bitirdim] [%100] [Bıraktım] [İstiyorum]   │
│  Tavsiye     👍 Kesin oyna   🤷 Duruma göre   👎 Uzak dur           │
│  Notlar      (uzun yazı, ipuçları, build'ler; spoiler gizlenebilir) │
│                                                      [Kaydet]     │
└───────────────────────────────────────────────────────────────────┘
```

**Sorular ve genel puana etkisi** (araştırmadaki 9 kriterin sadeleştirilmiş hali — [Ek A](ARASTIRMA-PUANLAMA.md)):

| Soru | İçinde neler var? | Etkisi |
|------|-------------------|--------|
| 🎮 Oynanış | Eğlence, kontroller, zorluk dengesi, içerik | **%35** |
| 📖 Hikâye & Atmosfer | Senaryo, karakterler, dünya, atmosfer | **%20** |
| ❤️ Keyif & Akılda kalıcılık | Seni ne kadar sardı, tekrar oynar mısın | **%20** |
| 🎨 Görsellik & Ses | Sanat tarzı, grafik, müzik, seslendirme | **%15** |
| ⚙️ Performans | FPS, hata/çökme, optimizasyon | **%10** |

- **[Yok] düğmesi:** Hikâyesi olmayan bir multiplayer oyunda "Hikâye" sorusu **Yok** işaretlenir; etkisi diğer sorulara oransal dağılır (puanı düşürmez). Kötü hikâye ≠ hikâye yok.
- **Puan rehberi:** Her kaydırıcının yanında `5 = vasat · 7 = iyi · 8 = çok iyi · 9 = mükemmel · 10 = başyapıt` → puanlar zamanla hep 8–9'a kaymaz.
- **Varsayılan konum:** Kaydırıcılar 7'den başlar; sadece farklı düşündüğün soruyu oynatırsın.
- Oynama süresi, platform ve bitirme tarihi **kütüphaneden otomatik** dolar.
- Yüzdeler ayarlardan değiştirilebilir (ama değiştirmek zorunda değilsin).

#### b) Bilgiler internetten otomatik gelir ✅

Oyun eklendiğinde (kütüphaneden ya da isimle aratarak) **hiçbir şeyi elle yazmazsın**. Otomatik gelenler:

| Bilgi | Örnek |
|-------|-------|
| Kapak, banner, logo | Yüksek kaliteli kapak resmi |
| Tür(ler) | Aksiyon, RPG, Strateji… |
| **Etiketler** | **Roguelike**, Soulslike, Metroidvania, Co-op, Açık dünya, Hayatta kalma, Hikâye odaklı… |
| Geliştirici / Yayıncı | Supergiant Games / Supergiant Games |
| Çıkış yılı, platformlar | 2025 · PC, PS5, Switch |
| Kısa açıklama | Mümkünse Türkçe |
| Oyun modları | Tek oyunculu, çok oyunculu, co-op |

- **Kaynaklar:** Steam'deki oyunlar için Steam mağazasının kendi bilgileri (türler **Türkçe** gelir, Co-op gibi
  kategoriler ve Roguelike gibi kullanıcı etiketleri dahil); Steam dışındaki oyunlar için büyük oyun
  veritabanları (önce IGDB, yedek RAWG); kapaklar için SteamGridDB. Ayrıntı: [Ek C](ARASTIRMA-OVERLAY-METADATA.md) §3.
- **Etiketler tek bir Türkçe listeye çevrilir:** Farklı kaynaklar "Rogue-like", "Roguelite", "Action Roguelike"
  gibi farklı yazsa da hepsi filtrede tek bir **Roguelike** kutusunda toplanır.
- Yanlış eşleşme olursa: "Bu oyun değil" → doğru oyunu seç. Bilgiler istenirse elle düzeltilebilir.

#### c) Keşfet ekranı (filtrele, bul, öner) ✅

**Yerleşim ✅:** Alışveriş sitelerindeki gibi **sağda filtre kutusu**, solda oyun kartları.
- Filtre grupları: **Tür ve etiket** (en çok kullanılan 8'i görünür, "Tümünü göster" ile hepsi), **Puan** (7+, 8+, 9+), **Durum**, **Tavsiye**, **Mağaza**.
- Her seçeneğin yanında, seçersen **kaç oyun kalacağı** yazar; sonuç çıkmayacak seçenekler soluk görünür.
- Seçilen filtreler kartların üstünde ✕'li etiketler olarak durur; tek tıkla kaldırılır. "Temizle" hepsini sıfırlar.
- Kartların üstünde: sonuç sayısı, sıralama ve **"Bana bir oyun seç"** düğmesi.
- Dar pencerede filtre kutusu gizlenir; **"Filtrele"** düğmesiyle sağdan açılan bir çekmeceye dönüşür ("5 oyunu göster" düğmesiyle kapanır).

Senaryo: *Arkadaşın "roguelike bir şey oynamak istiyorum" dedi.*

1. Oyun Arşivi → filtre çubuğundan **Roguelike** etiketine tıkla.
2. İstersen ekle: `Puan ≥ 7` · `Co-op` · `Kısa oyun` · `Bitirdiklerimiz` · `Kim puanladı`.
3. Sonuç: kapaklı kartlar; her kartta **verdiğimiz puanlar, tek cümlelik yorumlar, tavsiye simgesi**. Karta tıklayınca notların tamamı.
4. Kararsız mısın? **🎲 "Bana bir oyun seç"** düğmesi filtreye uyan oyunlardan birini rastgele önerir.

- Sıralama: puana, son oynamaya, oynama süresine, çıkış yılına göre.
- Arkadaşlar da puan girdiğinde (ortak arşiv, §8) kartta **"Ben 9 · Ali 7 · Ortalama 8"** gibi görünür.

---

### 3.4 Film & Dizi Arşivi

Oyun arşiviyle **aynı kart yapısı ve aynı Keşfet ekranı**; sorular filme göre:

| Soru | İçinde neler var? | Etkisi |
|------|-------------------|--------|
| 📖 Hikâye & Senaryo | Konu, diyaloglar, sonun tatmin ediciliği | **%25** |
| 🎭 Oyunculuk | İnandırıcılık, karakterler | **%20** |
| 🎬 Yönetmenlik & Görsellik | Görüntü, müzik, atmosfer | **%20** |
| ⏱️ Tempo | Sıktı mı, süresini hak etti mi | **%15** |
| ❤️ Keyif & Etki | Sende ne bıraktı, tekrar izler misin | **%20** |

- **Otomatik bilgi (TMDB):** Türkçe ad, afiş, özet, tür(ler), yönetmen, başrol oyuncuları, yıl, süre; dizilerde sezon/bölüm sayısı.
- **Kart alanları:** 5 soru + otomatik genel puan, tek cümle, durum (`İzlenecek · İzliyorum · İzledim · Yarıda bıraktım`), tavsiye, notlar, izleme tarihi, nerede izlendi (sinema/Netflix/…), kiminle izlendi.
- **Diziler için:** "Nerede kaldım?" (ör. **S2 · B5**) ve isteğe bağlı sezon bazında puan.
- Filtre örnekleri: "Bilim kurgu + puan ≥ 8", "Christopher Nolan filmleri", "Kısa diziler (1–2 sezon)".

---

### 3.5 Notlar

**Amaç:** "Yeni Metin Belgesi.txt" kaosunu bitirmek. Hızlı açılan, güzel görünen, kaybolmayan notlar.

**MVP**
- **Hızlı not penceresi:** Kısayolla (`Ctrl+Alt+N`) her yerden açılan küçük, kenarlıksız, yarı saydam pencere. Yaz → kapat → otomatik kaydedilir. "Kaydet" düğmesi yok, kaybolma riski yok.
- **Notlar sekmesi:** Solda not listesi (arama + sabitlenmiş notlar üstte), sağda düzenleyici.
- **Biçimlendirme:** Kalın, italik, başlık, madde işareti, **yapılacaklar kutucuğu ☐**, kod bloğu — ham işaretler görünmeden.
- **Görünüm:** Not başına renk/arka plan, birkaç şık küçük yazı tipi (ör. Inter, JetBrains Mono, Caveat el yazısı), yazı boyutu.
- **Yapışkan not:** Bir notu masaüstünde "her zaman üstte" küçük not olarak açık bırakabilme.
- Klasör/etiket, çöp kutusu (30 gün).
- **Oyuna bağlı notlar:** Bir oyunun kartından o oyuna ait not (build'ler, kodlar, nerede kaldım). Oyun İçi Panel'den de yazılabilir.

**Sonra:** Nota resim yapıştırma, dışa aktarma (.md / .txt).

**Teknik not:** Notlar veritabanının yanında `Notlar\` klasöründe **düz .md dosyası** olarak da
saklanabilir → uygulama olmasa bile Not Defteri'yle açılır.

❓ Notlar .md dosyası olarak da dursun mu? (soru 5)

---

### 3.6 Hatırlatıcılar

**MVP**
- Başlık + tarih/saat + (isteğe bağlı) not.
- Tekrar: tek sefer / her gün / hafta içi / haftalık / aylık / özel.
- Hızlı giriş: "**30 dk sonra**", "**yarın 09:00**" gibi hazır düğmeler.
- **Windows bildirimi** (sağ alt köşe) — "Ertele 10 dk" ve "Tamam" düğmeleriyle; isteğe bağlı ses.
- Pencere kapalıyken de çalışır (tepside bekler). Bilgisayar kapalıyken kaçırılanlar açılışta gösterilir.
- **Oyun sırasında:** Bildirim oyunun üstünde küçük bir gösterge olarak çıkar (§3.11), oyunu alta atmaz.

**Sonra:** "Epic ücretsiz oyun yenilendi" gibi otomatik hatırlatıcılar.

---

### 3.7 Sayaç

**MVP**
- **Kronometre** (tur kaydı ile) ve **geri sayım** (bitince bildirim + ses).
- Birden fazla geri sayım aynı anda (ör. "Fırın 20 dk", "Mola 5 dk").
- Tepsiden ve Oyun İçi Panel'den tek tıkla başlatma.

**Sonra:** Pomodoro modu; "oyun süre sınırı / mola hatırlatıcı" (öneri #5).

---

### 3.8 Ses & Mikrofon

**Amaç:** Windows ayarlarına girmeden, oyundan çıkmadan sesi ve mikrofonu yönetmek.

**MVP**
- **Çıkış cihazları:** Liste (ikon, ad, varsayılan işaretli); tıkla → varsayılan olur. Takma ad ("Kulaklık 🎧", "Hoparlör 🔊"), kullanılmayanları gizleme, cihaz başına ses seviyesi.
- **Mikrofonlar:** Aynı liste + seviye kaydırıcısı + sessize alma.
- **🔒 Mikrofon seviyesi kilidi:** "Mikrofonum kendi kendine kısılıyor, sürekli %100'e çekiyorum" sorununun çözümü.
  Kilidi açınca GMID, bir program mikrofon seviyesini değiştirdiği **anda** fark edip seçtiğin seviyeye (ör. %100) geri çeker.
  Sürekli kontrol etmez; Windows "seviye değişti" diye haber verince devreye girer → **işlemciye maliyeti sıfıra yakın**.
- **Neden kısılıyor? rehberi:** Ses & Mikrofon ekranında kısa bir kontrol listesi: Discord'un otomatik kazanç kontrolü,
  Chrome/Teams/Zoom'un "mikrofonu otomatik ayarla" seçenekleri, Windows'un "uygulamaların özel denetimine izin ver" ayarı.
  Asıl sebebi kapatmak da mümkün; kilit her durumda güvence.
- **Ekran göstergesi (OSD):** Her kısayolda ekranın köşesinde küçük, şık bir bilgi belirir (🎧 Kulaklık · 🔇 Mikrofon kapalı · 🎙️ %100 🔒).
  Oyundan odağı **çalmaz**, oyunu alta atmaz. Göstergenin görünmediği eski tip tam ekran oyunlarda
  **kısa sesli geri bildirim** verilir (§3.11).

**Kısayol tuşları** (varsayılanlar, hepsi ayarlardan değiştirilebilir):

| İşlem | Varsayılan kısayol |
|-------|--------------------|
| Ses çıkışını değiştir (kulaklık ↔ hoparlör) | `Ctrl+Alt+A` |
| Mikrofonu sessize al / aç | `Ctrl+Alt+M` |
| Mikrofon seviyesi kilidini aç / kapat | `Ctrl+Alt+L` |
| Mikrofon seviyesi +5 / −5 | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Mikrofonu hemen %100'e çek | `Ctrl+Alt+Home` |
| Oyun İçi Panel'i aç / kapat | `Ctrl+Shift+G` |
| Hızlı not | `Ctrl+Alt+N` |

(Not: `Ctrl+Alt+Ok tuşları` bazı Intel ekran kartı sürücülerinde ekranı döndürdüğü için bilerek kullanılmadı.)

**Sonra:** Uygulama bazlı çıkış (ör. Discord kulaklıktan, oyun hoparlörden), oyun açılınca otomatik kulaklığa geçiş (Oyun Modu ile).

**Teknik not:** Varsayılan cihazı değiştirmek için Windows'un resmî bir düğmesi yok; SoundSwitch gibi
açık kaynak programların yıllardır kullandığı yöntemle yapılıyor. Mikrofon kilidi ve sessize alma ise
Windows'un resmî ses arayüzüyle yapılıyor. Ayrıntılar: [Ek B](ARASTIRMA-TEKNIK.md) §3, [Ek C](ARASTIRMA-OVERLAY-METADATA.md) §2.

❓ Mikrofon kilidi için hedef seviye %100 mü? (soru 2)

---

### 3.9 Format Sonrası Kurulum

**Amaç:** Format attıktan sonra Chrome, Steam, Discord, Claude, WinRAR… gibi programları tek tek
indirmek yerine listeden seçip **tek tıkla hepsini kurmak**.

**MVP**
- **Hazır katalog** (kategorili, ikonlu): Tarayıcılar, Oyun platformları, İletişim, Araçlar, Medya…
- Kendi listeni oluştur: katalogdan ekle/çıkar, sürükle-bırak sıralama, birden fazla liste ("Oyun PC'si", "Minimal").
- "**Kur**" düğmesi → sırayla, sessiz kurulum, her biri için ilerleme ve ✅/❌ durumu.
- Katalogda olmayan bir program için arama (Microsoft'un paket deposunun tamamında).
- **Format sonrası uygulamanın kendisi de kurulu olmayacak.** Bu yüzden liste, **tek başına çalışan bir kurulum dosyasına**
  (`KurulumListem.bat`) dışa aktarılır. USB'ye / buluta koyarsın, formattan sonra çift tıklarsın, her şey kurulur — GMID Tool dahil.
- ✅ **GMID'in kendisi de yedeklenir (istek, 2026-10-11):** Dışa aktarma, kurulum listesinin yanına GMID'in tüm verisini de koyar:
  **ayarlar** (görünüm, kısayollar, sesle yazma, klip klasörleri…), veritabanı (notlar, hatırlatıcılar, oyun kütüphanesi,
  oturum geçmişi, puanlar, çalma listeleri, sunucular), notların .md kopyaları, arka planlar ve kapaklar
  (`GMID-Yedek.zip`). `.bat` önce GMID Tool'u kurar, sonra yedeği yerine açar: uygulama formattan önceki haliyle,
  geçmişiyle birlikte açılır. Büyük ve yeniden indirilebilen şeyler (Whisper/dil modelleri, yt-dlp/ffmpeg, indirilen
  videolar) isteğe bağlı; klipler zaten kendi programlarının klasöründe durur.

**Sonra:** Windows ayarları paketi (dosya uzantılarını göster, karanlık mod, gereksiz başlangıç programlarını kapat vb.).

**Teknik not:** Windows 10/11'de yerleşik **winget** (Microsoft'un resmî paket yöneticisi). Paket kimlikleri: [Ek B](ARASTIRMA-TEKNIK.md) §5.

✅ **Kodlandı (Faz 6b, v0.25):**
- **Katalog** (~60 program, 9 kategori): kimlikler Microsoft'un `winget-pkgs` deposunda tek tek doğrulandı (2026-10).
  WhatsApp Microsoft Store'dan (`msstore`); winget'te olmayan **NVIDIA App** ve **AMD Adrenalin** için resmî indirme
  sayfası açılır. Katalogda olmayanlar için **Tüm depoda ara** (`winget search`). Liste tek; sıra yukarı/aşağı ile.
  Çoklu liste ("Oyun PC'si", "Minimal") şimdilik yok — tek liste yeterli göründü.
- **Kurulu olanlar** `winget export` ile bulunur (Kurulu rozeti; "Şimdi kur" yalnız eksikleri kurar).
- **Şimdi kur:** sırayla, sessiz (`--silent --disable-interactivity`), her biri için indirme yüzdesi ve ✅/❌; "zaten
  kurulu" ve "yeniden başlatma gerekebilir" winget çıkış kodlarından ayrılır. **Durdur** o anki kurulumu yarıda
  kesmez (program yarım kalmasın), sıradakilere geçmez. Kurulamayanlar tek tıkla yeniden denenir.
- **Format Kiti** (seçilen klasörde, ör. USB): `Kur.bat` + `kurulum.ps1` + `GMID-Tool-Kurulum.exe` (İndirilenler'de
  bulunursa kendiliğinden) + `GMID-Yedek.zip` + `BENİOKU.txt`. Betik: winget hazır değilse kaydeder ya da Store'daki
  "Uygulama Yükleyicisi" sayfasını açar; programları kurar; GMID kapalıyken yedeği `Belgeler\GMID Tool`'a açar (orada
  eski veri varsa "GMID Tool (önceki …)" olarak kenara alır); GMID'i sessiz kurup açar; indirme sayfalarını açar; sonunda
  özet. PowerShell 5.1 Türkçe harfleri bozmasın diye UTF-8 BOM'lu.
- **Yedek:** veritabanı (tutarlı kopya, `VACUUM INTO`), Notlar, Arkaplanlar, Kapaklar, Sunucular, Eklenti; isteğe bağlı
  Videolar ve Araclar (modeller). Zip içindeki `gmid-yedek.json` eski veri klasörü ve kullanıcı klasörünü tutar; ilk
  açılışta veritabanındaki bütün yollar (düz ve JSON içindeki) yeni bilgisayara çevrilir — kullanıcı adı değişse de
  videolar, kapaklar, arka plan bozulmaz.
- **Kontrol Odası → Veri → Yedekten geri yükle:** zip doğrulanır (bildirge + SQLite başlığı; yalnız bilinen klasörler
  açılır, zip dışına yazamaz), onaylanınca uygulama yeniden başlar; veritabanı kapalıyken mevcut olan
  `Yedekler\geri-yukleme-oncesi-….db` olarak saklanır, yedek yerine konur.

❓ Listene kesin girecek programlar (soru 6)

---

### 3.10 Görünüm ve Arka Plan

**MVP**
- Arka plan: **düz renk / degrade / resim (JPG, PNG, WebP) / hareketli (GIF, WebM, MP4)**.
- Bulanıklık ve karartma kaydırıcıları (yazılar hep okunur kalsın diye), cam efektli paneller.
- Varsayılan tema **Malikâne** (§1.5: gece zemin, altın ve turkuaz vurgular); vurgu rengi değiştirilebilir. Açık tema seçeneği de olacak.
- Arka planlar `Arkaplanlar\` klasörüne kopyalanır (orijinal silinse de bozulmaz).
- Notlar ve hızlı not penceresi için ayrı arka plan seçimi.
- **Görünüm kalitesi:** Otomatik / Yüksek / Hafif (§1.3).

**Optimizasyon (denge kuralı gereği):**
- Pencere küçültülünce / arkada kalınca / **bir oyun algılanınca hareketli arka plan otomatik durur**.
- GIF seçersen, GMID onu arka planda aynı görünen ama 5–10 kat daha hafif bir videoya çevirir (görüntü aynı, yük daha az).
  *(Bu dönüştürme ffmpeg gerektirdiği için Faz 5'te Video İndirici ile birlikte gelecek. Faz 1'de GIF doğrudan gösterilir;
  pencere arkadayken ilk karesinde durdurulur.)*

---

### 3.11 Oyun İçi Panel (Steam'deki Shift+Tab gibi) ✅

**Amaç:** Oyunu alta atmadan, Alt+Tab yapmadan ses, mikrofon, not, sayaç gibi şeyleri kontrol etmek.

**Üç katman** (en hafiften en kapsamlıya):

| Katman | Ne yapar? | Nerede çalışır? |
|--------|-----------|-----------------|
| **1. Kısayol + ekran göstergesi** | Kısayola basarsın, iş yapılır; köşede küçük gösterge çıkar (§3.8). Odak oyunda kalır. | Pencereli ve **çerçevesiz tam ekran** (borderless) oyunlarda; Windows'un tam ekran iyileştirmeleri sayesinde modern tam ekran oyunların çoğunda da. Gösterge görünmese bile **kısayolun kendisi her durumda çalışır**. |
| **2. GMID Oyun Paneli** | `Ctrl+Shift+G` → oyunun üstünde yarı saydam panel açılır. Aynı tuş / `Esc` ile kapanır, oyuna geri dönersin. | Pencereli / çerçevesiz tam ekran oyunlarda ve modern tam ekran oyunların çoğunda. Eski tip "özel tam ekran" oyunlarda panel açılınca oyun alta düşebilir → orada katman 1 kullanılır. |
| **3. Xbox Game Bar parçacığı** *(v1'de yok, belki ileride)* | `Win+G` ile açılan Xbox Game Bar'ın içine GMID parçacığı. Microsoft'un resmî yolu, ama ayrı bir teknolojiyle (UWP) yazılması gerekiyor (~2–3 hafta ek iş). | Game Bar'ın açıldığı yerlerde; gerçek özel tam ekranda çalışıp çalışmadığı kesin değil. |

**Panelde neler var?**
- 🎧 Ses çıkışı seçimi, ses seviyesi
- 🎙️ Mikrofon: seviye, 🔒 kilit, sessize alma
- ⏱️ Bu oturumda oynanan süre, sayaç / mola zamanlayıcısı
- 📝 Bu oyuna not (oyuna bağlı notlar)
- 📸 Son kaydedilen klip / ekran görüntüsü
- 🔔 Yaklaşan hatırlatıcılar

**Güvenlik:** Steam'in ve Discord'un eski overlay'i gibi oyunun **içine** kod sokmuyoruz; panel, oyunun
üstünde duran **ayrı bir Windows penceresi**. Bu yüzden anti-cheat (Vanguard, EasyAntiCheat, BattlEye)
açısından risk yok. Discord da Mart 2025'te overlay'ini tam olarak bu yönteme geçirdi (ve o da yalnızca
çerçevesiz/pencereli modda çalışıyor) — yani doğru yoldayız. Ayrıntılar: [Ek C](ARASTIRMA-OVERLAY-METADATA.md) §1.

**Senin kullanımın ✅:** Çoğunlukla **çerçevesiz**, bazı oyunlarda **tam ekran** oynuyorsun. Buna göre:
- **Çerçevesiz oyunlar:** Panel ve gösterge sorunsuz çalışır.
- **Tam ekran oyunlar:** Modern oyunların çoğu (DX11/DX12) Windows'ta aslında "optimize pencere" olarak
  çalıştığı için panel büyük ihtimalle yine görünür. Görünmediği eski tip oyunlarda:
  - Kısayollar **yine çalışır** (mikrofon sessize alma, seviye, cihaz değiştirme).
  - Gösterge görünmediği için **sesli geri bildirim** devreye girer: mikrofon kapanınca/açılınca Discord'daki
    gibi farklı kısa sesler, cihaz değişince kısa bir "tık". (Ayarlardan kapatılabilir.)
  - GMID bu oyunları hatırlar; o oyunda paneli açmaya çalışıp oyunu alta atmaz.
- İleride tam ekran oyunlarda panel çok lazım olursa **Xbox Game Bar parçacığı** (katman 3) eklenebilir.

---

### 3.12 Kliplerim — Ekran Görüntüleri ve Klipler ✅

**Amaç:** NVIDIA Instant Replay, Xbox Game Bar, Steam vb.'nin her yere dağıttığı klip ve ekran
görüntülerini **uygulamanın içinde tek yerde, oyuna göre düzenli** göstermek.

✅ **Karar: Dosyalar taşınmaz, yerinde kalır.** GMID onları sadece **bulur, oyuna göre gruplar ve
gösterir**. Dosya gezgininde klasör aramak yerine her şeyi uygulamadan görürsün, çift tıklayıp açarsın.
Böylece:
- NVIDIA'nın, Steam'in, Medal'ın kendi galerileri de **bozulmadan** çalışmaya devam eder.
- Taşıma/kopyalama olmadığı için disk iki kat dolmaz, dosya kaybolma riski de yok.

**Nasıl çalışır?**
1. GMID, kayıt programlarının klasörlerini sessizce izler (NVIDIA App / Instant Replay, Xbox Game Bar, Steam, AMD, OBS, Medal…). İlk açılışta mevcut klipleri de tarar.
2. Yeni bir klip kaydedilince (ör. NVIDIA'da `Alt+F10`), dosyanın yazılması bitince listeye ekler.
3. **Hangi oyunda çekildiğini bilir** — çünkü o an hangi oyunun açık olduğunu zaten takip ediyor (§3.2).
   Böylece "Desktop" ya da garip isimli klasörlere düşen klipler bile uygulamada doğru oyunun altında görünür.
4. Küçük bir gösterge: "🎬 Klip kaydedildi — Valorant (0:30)".

**Kliplerim ekranı (MVP)**
- Oyuna göre gruplanmış kapaklı bölümler, içinde küçük resimler; tarih sırası.
- Üzerine gelince sessiz önizleme oynar; **çift tık → klip açılır.**
- Favori ⭐, yeniden adlandır, klasörde göster, sil (Windows Geri Dönüşüm Kutusu'na gider, geri alınabilir).
- **"Discord'a sığdır"** düğmesi: Klibin Discord'un ücretsiz yükleme sınırına (10 MB) sığan bir kopyasını
  üretir ve panoya koyar → Discord'a direkt yapıştırırsın. (Kopya `Belgeler\GMID Tool\Discord'a Hazır\`
  altında durur, birkaç gün sonra kendiliğinden silinir.)
- Disk koruması: "Favori olmayan, X günden eski klipleri geri dönüşüm kutusuna gönder" seçeneği (varsayılan kapalı).

**Sonra:** Klip kırpma (başlangıç–bitiş), birden fazla klibi birleştirme, GIF'e çevirme.

Ayrıntılar (klasör konumları): [Ek C](ARASTIRMA-OVERLAY-METADATA.md) §4.

---

### 3.13 Açılış Animasyonu ✅

Uygulama açılırken karanlıktan yumuşak bir geçişle **Merkut Studios** logosu belirir, sonra kararır ve
GMID Tool açılır:

```
 0.0 sn  ■ Tam siyah ekran
 0.3 sn  ◐ Merkut Studios logosu karanlıktan yavaşça belirir (hafif büyüyerek, %96 → %100)
 1.2 sn  ● Logo tam görünür; turkuaz çizgilerde çok hafif bir parıltı geçer
 2.0 sn  ◑ Logo yavaşça kararır
 2.5 sn  ▶ GMID Tool karanlıktan açılır (menü ve içerik yumuşakça belirir)
```

- Toplam ~2,5 saniye. **Tıklayınca veya `Esc`/`Boşluk`'a basınca atlanır.**
- Sadece ekran kartının "bedava" yaptığı geçişler kullanılır (solma, büyüme) → takılma olmaz.
- **Ne zaman oynar?** Uygulama **kapalıyken** açıldığında. Tepsiden pencereyi açarken **oynamaz** (anında açılır).
  Windows açılışında otomatik başlarken de oynamaz; uygulama sessizce tepsiye yerleşir.
- Ayar: `Açılış animasyonu: Açık / Kapalı` (Kontrol Odası → Görünüm).

### 3.14 Sunucular ✅ *(Faz 3a — kodlandı)*

GMID topluluğunun eski oyunlar için açtığı sunucular (Call of Duty 2, Minecraft…) tek ekranda:

```
┌──────────────────────────────────────────────┐
│ [CoD2]  GMID · Call of Duty 2        ● Açık  │
│         Call of Duty 2  GMID                 │
│ Her akşam 21:00'de TDM.                      │
│ 👥 14 / 24  ████████░░░░░░  🔒               │
│ Toujane · Takım ölüm maçı · 1.3 · 41 ms      │
│ cod2.gmid.gg:28960                    [⧉]    │
│ [▶ Bağlan] [Nasıl bağlanırım?] [👥 14]       │
└──────────────────────────────────────────────┘
```

- **Kutucuklar:** logo (yoksa oyunun kısa adıyla renkli rozet; Minecraft'ta sunucunun kendi simgesi),
  açık/kapalı, oyuncu sayısı ve doluluk çubuğu, harita, oyun modu (CoD için Türkçe: "Takım ölüm maçı",
  "Arama & İmha"…), sürüm, gecikme (ms), şifreli mi. "Oyuncular" ile içerideki oyuncuların adları ve skorları.
- **Canlı:** ekran açıkken her 30 saniyede bir sorulur; tek bir kaçırılan yanıt "Kapalı" saydırmaz
  (bir önceki bilgi soluk gösterilir). Giriş Salonu'nda da küçük bir özet kutusu var.
- **Bağlan:**
  | Oyun | Ne olur? |
  |---|---|
  | CoD 1 / UO / 2 / 4 | Oyun `+connect adres` ile açılır, doğrudan sunucuya girer. İlk seferde oyunun `.exe`'si Steam klasörlerinde aranır; bulunamazsa bir kez seçtirilir. |
  | CS 1.6, CS2, diğer Steam oyunları | `steam://connect/…` — Steam oyunu açıp sunucuya sokar. |
  | Minecraft Bedrock | Sunucu Minecraft'taki Sunucular listesine eklenir. |
  | SA-MP, MTA | Kendi istemcileri açılır. |
  | Minecraft Java, Valheim | Doğrudan bağlanma yolu yok → adres panoya kopyalanır, "Nasıl bağlanırım?" adım adım anlatır. |
- **Topluluk listesi:** GMID sunucuları bu projenin GitHub'daki [`topluluk/sunucular.json`](../topluluk/sunucular.json)
  dosyasından gelir. Dosya düzenlenince herkesin uygulamasında birkaç dakika içinde güncellenir (nasıl düzenleneceği:
  [`topluluk/README.md`](../topluluk/README.md)). İnternet yoksa son liste gösterilmeye devam eder. Adres Sunucular
  ekranının altından değiştirilebilir ya da kapatılabilir.
- **Kendi sunucuların:** "Sunucu ekle" ile (adres `1.2.3.4:28961` gibi portla da yazılabilir, isteğe bağlı logo,
  açıklama ve bağlanma notu). Bunlar sadece senin bilgisayarında durur.
- **Desteklenen sorgular** (hepsi uygulamanın kendi kodu, ek program yok): Quake 3 `getstatus` (Call of Duty ailesi;
  Türkçe isimler için Windows-1254), Minecraft Java durum sorgusu, Minecraft Bedrock (RakNet), Valve A2S
  (CS 1.6, CS2, TF2, GMod, Valheim…), SA-MP. MTA ve "Diğer" sadece adres ve bağlanma bilgisi gösterir.
- **Güvenlik:** listeden gelen adresler sadece harf, rakam, nokta ve tire içerebilir; oyun komut satırına ya da
  bağlantıya başka bir şey sızamaz. Logolar en fazla 2 MB.

---

## 4. Ek özellikler (öneriler)

**Durum:** ✅ = onaylandı · ⭐ = önerim · 👍 = eklenirse güzel olur · 🤔 = sonra düşünürüz · ❌ = eklemeyelim

**Onaylananlar:** Oyun Modu, mikrofon kısayolları (+ seviye kilidi), Oyun İçi Panel, otomatik kapak ve bilgi, Kliplerim.

| # | Özellik | Ne işe yarar? | Zorluk | Durum |
|---|---------|---------------|--------|-------|
| 1 | **Oyun Modu** | Tek tık (veya oyun açılınca otomatik): güç planını "Yüksek performans"a al, kulaklığa geç, mikrofon kilidini aç, bildirimleri sustur, seçtiğin uygulamaları (ör. tarayıcı) kapat, GMID animasyonlarını durdur. Oyun kapanınca her şeyi geri al. | Orta | ✅ |
| 2 | **Birleşik oyun başlatıcı** | Steam/Epic/EA oyunlarını GMID kütüphanesinden doğrudan başlat. | Orta | 👍 |
| 3 | **Ücretsiz oyun bildirimi** | Epic'in haftalık ücretsiz oyunu ve Steam'deki geçici ücretsiz oyunlar çıkınca bildirim. | Kolay | ⭐ |
| 4 | **İstek listesi + indirim takibi** | Oyun Arşivi'nde "İstiyorum" durumundaki oyun hedef fiyatın altına düşünce bildirim. | Kolay–Orta | 👍 |
| 5 | **Oyun süresi sınırı / mola hatırlatıcı** | "Bugün en fazla 3 saat" veya "her 2 saatte bir mola" → oyun algılanınca sayar, dolunca gösterge. | Kolay | 👍 |
| 6 | **Komut paleti (`Ctrl+K`)** | Her şeyi tek arama kutusundan yap: "kulaklık", "not: market", "hatırlat 20dk çay", "roguelike"… | Orta | 👍 |
| 7 | **Yıllık özet ("GMID Wrapped")** | En çok oynanan oyunlar, toplam saat, en yüksek puanlar, izlenen filmler — Discord'da paylaşılabilir görsel kart. | Kolay | ⭐ |
| 8 | **Discord Rich Presence** | Discord profilinde "GMID Tool'da: Hades II puanlıyor" gibi durum. Malikânenin tanıtımı için de iyi. | Kolay | ✅ v0.45 (Kontrol Odası → Oyunlar) |
| 9 | **Arşiv paylaşım dosyası** | Sunucu olmadan arkadaş puanları: puan ve yorumlarını tek bir dosya olarak dışa aktar, Discord'dan arkadaşına at; o içe aktarınca kartlarda "Ben 9 · Ali 7" görünür. VDS gelene kadar köprü. | Kolay | ⭐ |
| 10 | **FPS / donanım izleme** | CPU/GPU sıcaklık, FPS. Sıcaklık sürücüsü bazı anti-cheat'lerle sorun çıkarabiliyor; MSI Afterburner zaten iyi yapıyor. | Orta–Zor | 🤔 |
| 11 | **Sürücü güncelleme hatırlatıcısı** | "Ekran kartı sürücünü 60 gündür güncellemedin." | Orta | 🤔 |
| 12 | Pano geçmişi / ekran görüntüsü aracı | Windows'ta zaten var (`Win+V`, `Win+Shift+S`). | — | ❌ |
| 13 | Makro, otomatik tıklama, nişangâh (crosshair), oyunun **içine** çizim yapan overlay | Online oyunlarda **ban riski**. | — | ❌ |

> **Güvenlik kuralı (tüm uygulama için):** GMID Tool hiçbir oyunun belleğini okumaz, oyuna kod enjekte
> etmez, oyunun içine çizim yapmaz. Sadece "hangi program çalışıyor" bilgisini okur (Discord kadar) ve
> kendi ayrı pencerelerini gösterir. Böylece anti-cheat sistemleriyle sorun yaşanmaz.

---

## 5. Teknik mimari

### 5.1 Teknoloji seçimi ✅

Programlama tarafı tamamen bende olduğu için seçimi **optimizasyon + güzel görünüm** dengesine göre yaptım:

| Katman | Seçim | Neden? |
|--------|-------|--------|
| Uygulama çatısı | **Tauri 2** | Electron'a göre ~10 kat küçük kurulum ve çok daha az RAM; Windows'un derin özelliklerine (ses, süreçler, bildirimler) doğrudan erişim. |
| Çekirdek | **Rust** | Hızlı, az bellek, çökmeye dayanıklı. Oyun algılama, ses/mikrofon, indirme, galeri izleme burada. |
| Arayüz | **Svelte 5 + TypeScript** | Çok hafif ve hızlı; cam efektleri, hareketli arka plan, yumuşak geçişler kolay. |
| Veritabanı | **SQLite** (tek dosya) | Kurulum gerektirmez, hızlı, yedeklemesi = dosya kopyalamak. |
| Video | **yt-dlp + ffmpeg + deno** | Sektör standardı, ücretsiz, açık kaynak. Uygulamayla birlikte gelir, kendini günceller. |
| Oyun / film bilgileri | **Steam mağazası, IGDB/RAWG, SteamGridDB, TMDB** | Ücretsiz; bilgiler bir kez çekilip yerelde saklanır (internetsiz de görünür). |
| Program kurulumu | **winget** | Windows'ta yerleşik, Microsoft'un resmî paket yöneticisi. |
| Tarayıcı eklentisi | **Manifest V3** (Chrome + Opera aynı kod) | Chrome'un güncel eklenti standardı. |

Kurulum: Tek bir `GMID-Tool-Kurulum.exe`; güncellemeler uygulama içinden tek tıkla.

### 5.2 Genel yapı

```
┌──────────── Chrome / Opera ────────────┐
│  GMID Eklentisi (videoyu fark eder,     │
│  "İndir" düğmesi + kalite menüsü)       │
└───────────────────┬─────────────────────┘
                    │ Native Messaging (port açmadan, güvenli)
┌───────────────────▼───────────────────────────────────────────────┐
│ GMID Tool (Tauri 2)                                                 │
│                                                                     │
│  ┌─ Pencereler (sadece açıkken yaşar) ───────────────────────────┐  │
│  │  Ana pencere · Oyun İçi Panel · Ekran göstergesi · Hızlı not   │  │
│  └──────────────────────────┬─────────────────────────────────────┘  │
│                  komutlar ⇅ olaylar                                 │
│  ┌─ Çekirdek (Rust, her zaman çalışır, tepside) ─────────────────┐  │
│  │  Oyun Algılayıcı    → çalışan programlar (5 sn), tam ekran tespiti│
│  │  Ses Servisi        → cihazlar, mikrofon kilidi (olay tabanlı)  │  │
│  │  Klip İzleyici      → kayıt klasörlerini izler, klipleri listeler│  │
│  │  Bilgi Servisi      → oyun/film bilgisi ve kapak çeker, önbellek│  │
│  │  Zamanlayıcı        → hatırlatıcılar, sayaçlar, bildirimler     │  │
│  │  İndirme Yöneticisi → yt-dlp / ffmpeg / deno kuyruğu            │  │
│  │  Kurulum Servisi    → winget                                    │  │
│  │  Depo Katmanı       → SQLite + dosya klasörleri                 │  │
│  │  Tepsi ikonu · Genel kısayollar · Windows bildirimleri          │  │
│  └─────────────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────┘
```

### 5.3 Optimizasyon stratejisi

- **Pencere kapatılınca arayüz tamamen kapanır**, sadece küçük Rust çekirdeği tepside kalır. Pencereyi açınca arayüz yeniden yüklenir (< 1 sn).
- **Oyun açıkken "sessiz mod":** Animasyonlar durur; kapak indirme, güncelleme kontrolü gibi işler oyun bitene kadar ertelenir.
- **Olay tabanlı çalışma:** Mikrofon kilidi, galeri izleyici gibi servisler sürekli kontrol etmez; Windows "bir şey değişti" deyince uyanır.
- **Tembel yükleme:** Her sekme ancak açıldığında yüklenir. Kullanmadığın modül ayarlardan tamamen kapatılabilir.
- **Ölçülebilir hedefler** (her sürümde ölçülecek):

  | Durum | RAM | CPU |
  |-------|-----|-----|
  | Sadece tepside | < 30 MB | ~%0 |
  | Oyun oynanırken (panel kapalı) | < 30 MB | ~%0 |
  | Pencere açık, sabit arka plan | < 150 MB | < %1 |
  | Pencere açık, hareketli arka plan | < 200 MB | < %3 (ekran kartıyla çözülür) |

### 5.4 Arayüz ilkeleri

- **Malikâne kimliği:** Gece zemin, altın ve turkuaz vurgular, GMID logosu (§1.5). Yuvarlatılmış köşeler, cam paneller → arka plan görünür ama yazılar okunur.
- **Kapak odaklı:** Oyun ve film listeleri tablo değil, kapaklı kart vitrini.
- Her ekranda tek bir ana eylem düğmesi (ör. Notlar'da "+ Yeni not").
- Boş ekranlar boş kalmaz: "Henüz notun yok — `Ctrl+Alt+N` ile her yerden hızlı not alabilirsin" gibi yol gösterici mesajlar.
- Klavye dostu: ana işlemlerin kısayolu var.
- Silinen her şey önce çöp kutusuna gider; "Geri al" bildirimi.

### 5.5 Kendiliğinden sığan arayüz ✅

Pencereyi küçültüp büyüttüğünde, tam ekran yaptığında ya da farklı bir monitöre taşıdığında **her şey
kendiliğinden yerine oturur**. Hiçbir içerik pencerenin dışına taşmaz, arkasında kalmaz, ezilmez veya
uzamaz. Bunu sağlayan kurallar:

**Resimler, kapaklar, videolar**
- Hepsi **oranını koruyarak** sığar: kapaklar ve küçük resimler kutularını düzgünce doldurur, hiçbir zaman yamuk/uzamış görünmez.
- Video oynatıcı ve klip önizlemeleri pencere boyutuna göre büyür/küçülür; görüntü kesilmez (gerekirse kenarlarda ince siyah bant).
- Arka plan resmi/GIF'i her pencere boyutunda ekranı kaplar; resmin **hangi kısmının görüneceğini** (ör. karakterin yüzü) ayarlardan seçebilirsin, pencere daralınca o kısım ortada kalır.
- Ekranın netliğine göre doğru boyutta resim yüklenir (4K'da keskin, küçük pencerede gereksiz büyük resim yüklenmez → hız).

**Yerleşim**
- **Kart ızgaraları akışkan:** Oyun/film/video kartlarının sütun sayısı pencere genişliğine göre otomatik değişir (geniş pencerede 6–7, dar pencerede 2–3). Kartlar boşluk bırakmadan yeniden dizilir.
- **Sol menü:** Geniş pencerede isimleriyle, dar pencerede **sadece ikonlara** daralır, çok dar pencerede açılır-kapanır menüye dönüşür. İçerik alanı hiçbir zaman menünün altında kalmaz.
- **Uzun yazılar** satır kaydırır; tek satıra sığması gereken başlıklar "…" ile kısalır, üzerine gelince tamamı görünür.
- **Pencereler ve kutular** (puanlama kartı, ayarlar, onay pencereleri) her zaman pencerenin içinde ortalanır; sığmazsa kendi içinde kaydırılır — düğmeler asla görünmez olmaz.
- **Tablolar** dar pencerede karta dönüşür (yan yana sütunlar alt alta).
- En küçük pencere boyutu sınırlı (ör. 900×600); daha küçüğe indirmek "yarım ekran" görünümü bozmasın diye engellenir.

**Ekran ve monitör**
- Windows ekran ölçeklendirmesi (%100–%200), 1080p, 1440p, 4K ve geniş (ultrawide) ekranlarda aynı düzgünlükte görünür.
- Pencerenin boyutu ve konumu hatırlanır. Monitör çıkarılırsa ya da çözünürlük değişirse pencere **ekranın dışında açılmaz**, görünen alana geri getirilir.
- Açılış animasyonu, Oyun İçi Panel, ekran göstergesi, hızlı not ve yapışkan notlar da bulundukları ekrana göre ölçeklenir ve ekran kenarından taşmaz.

**Test kuralı:** Her faz sonunda her ekran şu boyutlarda kontrol edilir: küçük pencere (900×600), Full HD
tam ekran, 4K (%150 ölçek) ve ultrawide. Taşan, kesilen, üst üste binen tek bir öğe bile kalmaz.

---

## 6. Veri klasörü düzeni (derli toplu yapı)

Konum ✅: `Belgeler\GMID Tool\` (istersen ayarlardan başka diske taşınabilir).
Bu klasör arka planda düzenli durur ama **içine girmen gerekmez** — her şey uygulamada görsel olarak görünür.
Format atarken **bu tek klasörü yedeklemen yeterli.**

```
GMID Tool\
├─ gmid.db                  ← Tek SQLite veritabanı (oyunlar, puanlar, notlar, klip listesi, ayarlar)
├─ Videolar\                ← İndirilen videolar (uygulamada "Videolarım")
│  ├─ YouTube\  ├─ Twitter\  ├─ Instagram\  └─ Diger\
├─ Discord'a Hazır\         ← "Discord'a sığdır" kopyaları (birkaç gün sonra kendiliğinden silinir)
├─ Notlar\                  ← Notların .md kopyaları (uygulama olmadan da okunabilir)
├─ Arkaplanlar\
├─ Sunucular\              ← Sunucu logoları (topluluk listesinden indirilen ve elle seçilen)
├─ Eklenti\                ← Chrome/Opera eklentisi (tarayıcıda "Paketlenmemiş öğe yükle" ile bu klasör seçilir)
├─ Kapaklar\                ← Oyun/film kapak önbelleği ve video küçük resimleri (Videolar\)
├─ Kurulum\                 ← (ayrılmış) Format Kiti istenen yere, ör. USB'ye çıkarılır
├─ Yedekler\                ← Veritabanının otomatik günlük yedekleri (son 7 gün)
├─ Araclar\                 ← yt-dlp, ffmpeg, deno (ilk kullanımda iner, uygulama kendisi günceller)
└─ gmid.log                 ← Sorun olursa ne olduğunu gösteren küçük günlük dosyası
```

Klipler ve ekran görüntüleri bu klasörde **değildir**; kaydedildikleri yerde (NVIDIA, Steam vb. klasörleri)
kalır, uygulama sadece listesini tutar (§3.12).

---

## 7. Veritabanı taslağı

İlk sürüm için kabaca tablolar (kodlama aşamasında kesinleşecek):

| Tablo | Temel alanlar |
|-------|---------------|
| `people` | id, ad, avatar — şimdilik sadece "ben"; ortak arşivde arkadaşlar |
| `games` | id, ad, kaynak (steam/igdb/rawg/manual), kaynak_id, exe_adları, kapak, geliştirici, yayıncı, çıkış_yılı, açıklama, oyun_modları |
| `tags` / `game_tags` | Türkçe etiket listesi (Roguelike, Co-op…) · oyun↔etiket |
| `play_sessions` | id, game_id, başlangıç, bitiş, süre_sn, kaynak (canlı/içe aktarma) |
| `reviews` | id, yazar (people), konu (oyun/film/dizi + id), soru_puanları (JSON: soru→puan veya "yok"), genel_puan, elle_düzeltme, tek_cümle, notlar, durum, tavsiye, tarih |
| `titles` | id, tmdb_id, tür (film/dizi), ad, orijinal_ad, yıl, afiş, özet, yönetmen, oyuncular, sezon_sayısı |
| `captures` | id, game_id, dosya_yolu (dosyanın kendi yerinde), tür (klip/ekran görüntüsü), kaynak (nvidia/xbox/steam…), süre, boyut, favori, küçük_resim, tarih |
| `downloads` | id, url, video_kimliği, başlık, yükleyen, site, küçük_resim, süre, kalite, biçim_seçimi, parça_sayısı, sadece_ses, durum, ilerleme, boyut, dosya_yolu, hata, kaynak (uygulama/eklenti), tarihler *(Faz 5 ✅)* |
| `notes` | id, başlık, içerik, renk, yazı_tipi, sabit, klasör, etiketler, bağlı_oyun, güncellenme |
| `reminders` | id, başlık, zaman, tekrar_kuralı, ertelenen, tamamlandı |
| `audio_devices` | windows_id, takma_ad, ikon, gizli, sıra, kilit_seviyesi |
| `settings: install.list` | Format Sonrası Kurulum listesi (JSON: kimlik, ad, kaynak winget/msstore/web, kategori, sıra) *(Faz 6b ✅; ayrı tablo gerekmedi)* |
| `servers` | id, ad, oyun, adres, port, sorgu_portu, logo, logo_adresi, açıklama, bağlanma_notu, topluluk_mu, sıra *(Faz 3a ✅)* |
| `settings` | anahtar, değer |

Tüm kayıtlar ileride senkronizasyona hazır olacak şekilde benzersiz kimlik + oluşturma/güncelleme zamanı taşır.

---

## 8. Gelecek: çevrim içi sürüm ve GMID evreni

### 8.1 Ortak arşiv ve sunucu *(2026-11-01: VDS alındı, sunucu `sunucu/` klasöründe; kurulum `docs/SUNUCU.md`)*

- **Ortak arşiv:** Malikâne sakinlerinin oyun/film puanları ve yorumları tek havuzda; kartlarda "Ben 9 · Ali 7 · Ortalama 8".
  Veri modeli bunun için şimdiden hazır (§7 `people`, `reviews.yazar`).
- **VDS'teki küçük sunucu** (WebSocket): arkadaş listesi, "şu an ne oynuyor" durumu, sohbet, ortak oyun listeleri.
- Yerel veriler her zaman yerelde kalır; neyin paylaşılacağını herkes kendisi seçer.
- Sunucu gelene kadar arkadaş puanları için **paylaşım dosyası** (öneri #9) kullanılabilir.

### 8.1.1 Sohbet penceresi *(Faz 3c — barındırma kararı bekleniyor)*

Steam'deki arkadaş listesi + sohbet penceresi gibi: kim çevrim içi, kim hangi oyunda (Faz 3b'deki oyun algılamasından),
özel mesaj ve herkesin konuştuğu bir "Malikâne" odası. Ayrı, küçük bir pencere; tepsiden ve kısayolla açılır,
oyundayken gelen mesaj sağ altta odak çalmayan küçük bir kartla görünür.

- **Giriş:** Discord hesabıyla (şifre yok, herkes zaten Discord'da). Sadece GMID Discord sunucusunun üyeleri girebilir.
- **Gerekli olan:** mesajları ileten, sürekli açık küçük bir sunucu (WebSocket). Seçenekler ve maliyetleri sohbette
  konuşulup buraya yazılacak.

### 8.2 GMID evreninin diğer parçaları (bilgi için)

GMID Tool **tek başına çalışan** bir uygulama; Discord botlarına hiçbir şekilde ihtiyaç duymaz.
Botlarla tek ortak noktası **tema ve logolar**. İleride sunucu kurulursa bağlantı fikirleri isteğe bağlıdır.

| Proje | Teknoloji | GMID Tool ile ilişkisi |
|-------|-----------|------------------------|
| [GMID Butler](https://github.com/BalamanMerkut/GMID-Butler) | Python · discord.py · Gemini 2.5 Flash · SQLite · Render'da | Yok. Logosu tema renklerine ilham verdi. *(İleride istenirse: sunucu kurulduktan sonra Discord'da arşivden oyun önerebilir.)* |
| [GMID Music Bot](https://github.com/BalamanMerkut/GMID-Discord-MusicBot) | Python · discord.py · yt-dlp · OpenAI | Yok. |
| [Steam Card Idler](https://github.com/BalamanMerkut/Steam-Card-Idler) | C# · .NET 8 · WPF · SteamKit2 | Şimdilik gerek yok. |

**Botlar için bilmekte fayda var** (GMID Tool'dan bağımsız):
- Müzik botu da GMID Tool'un video indiricisi gibi **yt-dlp** kullanıyor. yt-dlp, 2025 sonundan beri YouTube için ek olarak
  **deno** istiyor. Müzik botu bir gün YouTube'dan çalmayı bırakırsa sebebi büyük ihtimalle bu: bot sunucusuna deno kurulup yt-dlp güncellenmeli.
- VDS'e geçildiğinde botlar da aynı VDS'e taşınabilir; Render'daki "uyanık tutma" hilesine gerek kalmaz.

---

## 9. Yol haritası

Mantık: **önce her gün kullanacağın, kolay ve hızlı biten modüller** → uygulamayı erkenden
kullanmaya başlarsın, eksikleri yaşarken görürsün. Zor modüller (video indirici) sonraya.

| Faz | İçerik | Sonunda elinde ne olacak? |
|-----|--------|---------------------------|
| **0 — Tasarım** ✅ | Bu doküman, kararlar, ekran taslakları | Onaylanmış plan |
| **1 — İskelet** ✅ *kodlandı* | Tauri projesi, Malikâne teması ve logolar, **açılış animasyonu**, sol menü, Kontrol Odası (ayarlar), veri klasörü, SQLite, tepsi ikonu, Windows ile başlatma, arka plan (resim/GIF/video), otomatik yedek | Boş ama şık, tepside duran uygulama |
| **2 — Günlük araçlar** ✅ *kodlandı* | Ses & Mikrofon (kilit, kısayollar, ekran göstergesi), Notlar (+ hızlı not, yapışkan not), Hatırlatıcılar, Sayaç | Her gün kullandığın araçlar |
| **3a — Sunucular** ✅ *kodlandı* | Topluluk ve kendi sunucuların, canlı oyuncu sayısı/harita, tek tıkla Bağlan, GitHub'dan güncellenen topluluk listesi | Discord'daki sunucuları uygulamadan görüp girmek |
| **3b — Oyun** ✅ *kodlandı* | Oyun algılama, Steam/Epic/EA içe aktarma, kütüphane, otomatik bilgi ve kapak, Oyun Arşivi (puan, yorum, keşfet), Kliplerim | Discord gibi oyun yakalayan, puanlayıp filtreleyebildiğin arşiv |
| **3c — Sohbet** *(barındırma kararından sonra)* | Discord ile giriş, arkadaş listesi + kim ne oynuyor, özel mesaj ve ortak oda | Steam sohbeti gibi pencere |
| **4 — Oyun içi deneyim** ✅ *kodlandı* | Oyun İçi Panel, Oyun Modu | Oyundan çıkmadan kontrol |
| **5 — Video İndirici** ✅ *kodlandı* | İndirme yöneticisi, Videolarım, Chrome/Opera eklentisi, araçların kendiliğinden kurulup güncellenmesi | IDM benzeri indirici |
| **6 — Film & Dizi + Kurulum** ✅ *kodlandı* | Film & Dizi Arşivi, format sonrası kurulum + dışa aktarılan .bat | Tüm istenen modüller tamam (**v1.0**) |
| **7 — Öneriler** 🔨 *büyük kısmı kodlandı* | ✅ Uygulama içinden güncelleme · ✅ Fırsatlar (ücretsiz oyunlar + istek listesi indirimleri) · ✅ GMID Wrapped · ✅ Her şeyde tek arama (Ctrl+K) · ✅ Klip kırpma + daha net Discord'a sığdırma · ✅ Panelde FPS/CPU/GPU · ⏸ Otomatik haftalık tam yedek *(şimdilik bekliyor)* | v1.x |
| **8 — Çevrim içi** *(tarih belirsiz)* | Sunucu (VDS), ortak arşiv, arkadaşlar, sohbet, **oyun gecesi planlayıcı**, **GMID'e paylaş** (puan kartı, klip, Wrapped ve "bu hafta ne oynadım" özetinin tek tıkla GMID Discord sunucusuna gitmesi; kullanıcı kararı: VDS ile birlikte) | v2.0 |

**Yapılacaklar listesi (2026-10-12, kullanıcıyla konuşulan):**
- ⏸ **Otomatik haftalık tam yedek:** Format Kiti'ndeki `GMID-Yedek.zip`, her hafta seçilen bir klasöre (OneDrive/Drive)
  kendiliğinden; son N tanesi saklanır. Altyapı hazır (`restore::archive`); yalnız zamanlayıcı ve ayar gerekiyor.
- ⏸ **GMID'e paylaş (VDS gerekince):** Discord sunucusuna gönderim bir bot/sunucu üzerinden. Not: yalnız bir kanala
  göndermek için Discord webhook'u VDS'siz de çalışır; istenirse ara adım olarak yapılabilir.
- ⏸ **Discord uygulaması / bot (VDS alınınca; 2026-10-13 kullanıcı kararı):** GMID'in Discord Developer Portal'daki
  uygulaması bot ile birlikte açılacak; paylaşma özellikleri (GMID'e paylaş, oyun gecesi) o bota bağlanacak. **Discord'da
  durum** (Rich Presence) kodu hazır (`presence.rs`, VDS gerektirmez) ama ayarı gizlendi: bot uygulamasının kimliği
  uygulamaya gömülünce kendiliğinden açılır, kullanıcıdan kimlik istenmez.
- ⏸ **Oyun gecesi planlayıcı (VDS alınınca; 2026-10-13 kullanıcı kararı):** "Cuma 21:00 CS2" gibi etkinlik oluştur;
  GMID Discord'una duyuru (bot), katılacaklar "Varım/Yokum" der, saati gelince katılanlara GMID hatırlatıcısı ve
  oyun içi panelde geri sayım; kaç kişi olduğuna göre Çark & Çekiliş'teki dengeli takımlar tek tıkla. Ortak takvim
  ve katılım listesi sunucuda tutulacağı için VDS ile birlikte.
- ⏸ **Disk temizliği (2026-10-13: kullanıcı "şimdilik kalsın" dedi):** yapılırsa kurallar: yalnız Windows'un geçici
  klasörleri (`%TEMP%`, `Windows\Temp`, Windows Update indirme önbelleği, küçük resim önbelleği, hata dökümleri) ya da
  Windows'un Disk Temizleme altyapısı; yalnız 7 günden eski ve kullanılmayan dosyalar; önce liste ve boyut, onaysız
  silme yok; İndirilenler, oyun klasörleri, klipler ve belgelere asla dokunulmaz.
- 💡 PlayStation Store ve Microsoft Store **indirimleri** için anahtarsız resmî kaynak yok; şimdilik yalnız ücretsizleri
  geliyor. Güvenilir bir kaynak bulunursa Fırsatlar'a eklenir.

**Sıra değişikliği (2026-10-11):** Önce uygulamanın tek kullanıcı için yerelde sağlam çalışması ve Video İndirici
istendi; Faz 3b (oyun algılama, kütüphane, arşiv, klipler), Faz 4 ve sohbet (3c) sonraya kaldı.

Her faz sonunda: çalışan bir sürüm (`.exe` kurulum dosyası), kısa değişiklik notu, performans ölçümü.
*(Sunucu beklemeden arkadaş puanları istenirse paylaşım dosyası — öneri #9 — Faz 7'de yapılabilir.)*

---

## 10. Riskler ve yasal notlar

| Risk | Etkisi | Önlem |
|------|--------|-------|
| YouTube/Instagram/X yapılarını değiştirir, indirme bozulur | Video indirici geçici çalışmaz | yt-dlp otomatik güncellenir; "Araçları güncelle" düğmesi |
| Eklenti Chrome Web Store'a konamaz | Mağazadan kurulamaz | Geliştirici modunda paketlenmemiş kurulum (kişisel kullanım için sorun yok) |
| YouTube kullanım şartları indirmeyi yasaklıyor | Kişisel kullanımda düşük; **herkese dağıtımda yüksek risk** | Çevrim içi sürümde video indirici ayrı/isteğe bağlı tutulur |
| Ses cihazı değiştirme belgelenmemiş Windows arayüzüne dayanıyor | Bir Windows güncellemesi bozabilir (düşük olasılık) | SoundSwitch gibi projeleri takip; yedek olarak Windows ses ayarlarını açan düğme |
| Discord oyun listesi / Epic / EA verileri belgelenmemiş | Bazı oyunlar algılanmayabilir | Elle ekleme + "çalışan programlardan ekle" düğmesi |
| Eski tip "özel tam ekran" oyunlar | Oyun İçi Panel orada açılamayabilir | Kısayollar her durumda çalışır; çerçevesiz pencere önerisi; ileride Xbox Game Bar parçacığı |
| Oyun bilgi kaynaklarının (IGDB/RAWG/Steam) kullanım sınırları | Çok hızlı toplu eklemede yavaşlama | Bilgiler bir kez çekilip yerelde saklanır; istekler sıraya alınır |
| Klipler diski doldurur | Disk alanı | İsteğe bağlı otomatik temizlik (geri dönüşüm kutusuna); klipler zaten kayıt programının seçtiği diskte durur |
| Anti-cheat sistemleri | Ban riski | Oyunlara enjeksiyon, bellek okuma, oyun içine çizim **yok** (§4 güvenlik kuralı) |
| Veri kaybı | Notlar, puanlar kaybolur | Günlük otomatik yedek (son 7 gün) + tek klasör + notların .md kopyası |
| Çerezlerin (Instagram/X) uygulamaya geçmesi | Hassas veri | Sadece ilgili site, sadece indirme sırasında, iş bitince silinir |

---

## 11. Kesinleşen kararlar ve açık sorular

### ✅ Kesinleşenler
- **İsim:** GMID Tool — *Game Mansion In Discord*'un alet çantası; imza: **Merkut Studios**.
- **Görsel kimlik:** Oyun Malikânesi teması — gece zemin, Malikâne Altını + Merkut Turkuazı, ince çizgi ikonlar; GMID logosu uygulama ikonu (§1.5).
- **Açılış animasyonu:** Karanlıktan Merkut Studios logosu belirir, kararır, uygulama açılır; atlanabilir (§3.13).
- **Menü:** Kategoriler malikâne odaları (Giriş Salonu, Oyun Salonu, Eğlence Salonu, Çalışma Odası, Kontrol Odası), sekmeler düz isimli (§2).
- **Kapsam:** Windows 10/11, yerel; başta sadece sen. Veri modeli baştan çok kişili; sunucu (VDS) tarihi belirsiz (§1.4, §8).
- **GMID Tool botlardan bağımsız**; Butler vb. ile zorunlu bir bağlantı yok. Steam Card Idler şimdilik yok.
- İlkeler: optimizasyon, güzel görünüm, anlaşılabilirlik, derli toplu — **denge kuralı** (§1.3).
- Teknoloji: Tauri 2 + Rust + Svelte + SQLite (kodlama tamamen benden).
- **Kendiliğinden sığan arayüz:** Pencere boyutu değişince resimler, videolar, kartlar ve menü otomatik uyum sağlar; hiçbir içerik taşmaz veya gizli kalmaz (§5.5).
- **Veri klasörü:** `Belgeler\GMID Tool`; ama her şey uygulamanın içinde görsel olarak gösterilir, klasöre girmek gerekmez.
- **Klipler taşınmaz:** yerinde kalır, uygulamada oyuna göre gruplanıp gösterilir; çift tıkla açılır (§3.12).
- **Puanlama: 5 kısa soru** → otomatik genel puan + tek cümle + notlar + durum + tavsiye (§3.3, §3.4). ✅ Onaylandı.
- **Oyun bilgileri (tür, etiket, geliştirici, yayıncı, yıl, kapak) internetten otomatik**; tür/etiket ile filtrelenebilir Keşfet ekranı.
- Film'in yanında **dizi** de var; bilgiler TMDB'den otomatik.
- Onaylanan ekler: **Oyun Modu, mikrofon kısayolları + seviye kilidi, Oyun İçi Panel, otomatik kapak, Kliplerim**.
- **Oyun İçi Panel:** Çerçevesiz oyunlar ana hedef; tam ekranda kısayollar + sesli geri bildirim.
- Video indirici: tarayıcı eklentisi + masaüstü ikilisi (Chrome öncelikli, Opera aynı eklentiyle); videolar uygulamada "Videolarım"da.
- Kodlamaya bu doküman onaylandıktan sonra geçilecek.

### ❓ Açık sorular
**Küçük ayarlar** (cevap vermezsen parantez içindeki varsayılanla ilerlerim)
1. Arayüz sadece Türkçe mi? *(Varsayılan: Türkçe; altyapı ileride İngilizce eklenebilecek şekilde.)*
2. Mikrofon kilidi hedef seviyesi? *(Varsayılan: %100.)*
3. Steam Web API anahtarı alalım mı? AFK süresi oyun süresine sayılsın mı? *(Varsayılan: anahtar isteğe bağlı; AFK 15 dk sonra sayılmaz.)*
4. Video indirmede varsayılan kalite? *(Varsayılan: her seferinde sor + "hep en iyisi" seçeneği; videonun üstünde küçük İndir düğmesi.)*
5. Notlar ayrıca .md dosyası olarak da dursun mu? *(Varsayılan: evet.)*
6. Format sonrası kurulum listene kesin girecek programlar? *(Varsayılan: Chrome, Steam, Discord, Claude, WinRAR, Epic Games, NVIDIA App, VLC, 7-Zip.)*

**Öneriler**
7. §4'teki öneriler (#2–#11) arasından istediklerin hangileri? *(Varsayılan: ⭐ olanlar — ücretsiz oyun bildirimi, GMID Wrapped, paylaşım dosyası.)*
8. Aklına gelen başka özellik var mı? 🙂

---

### Değişiklik geçmişi
| Sürüm | Tarih | Değişiklik |
|-------|-------|------------|
| v0.1 | 2026-10-10 | İlk taslak: istekler + araştırma sonuçları + öneriler |
| v0.51 | 2026-10-13 | **Program Kaldırıcı** (yeni; yan menüde Programlar → Format Kurulumu · Kaldırıcı). Kurulu programlar kaldırma kayıtlarından (HKLM, HKLM WOW6432Node, HKCU; sistem bileşenleri ve güncellemeler hariç; Windows kayıt API'siyle). **Kaldır**: programın kendi kaldırıcısı açılır (MSI'de `/I` → `/X`; ShellExecute, yönetici iznini kaldırıcı kendisi ister), kapanınca ya da kaldırma kaydı silinince **artık taraması**; program hâlâ kurulu görünüyorsa tarama yapılmaz (kurulu programın dosyasına dokunulmaz). **Katı kurallar** (`uninstall/rules.rs`, sınamalı): ad birebir tutmalı (sürüm/bit/dil ekleri atılmış ad, yayıncısız ad, kurulum klasörü adı; harf/noktalama farkı yok sayılır, benzerlik/içerme yetmez); yalnız Program Files ×2, ProgramData, AppData Roaming/Local, Local\Programs, Başlat menüsü (kullanıcı/ortak) birinci kat ve `Yayıncı\Program`; masaüstünde yalnız `.lnk`; Windows/Microsoft/Common Files/WindowsApps/Packages/System32… ve kök klasörlerin kendisi asla; hâlâ kurulu bir programın klasörü/exe'si adayın içindeyse ya da aday onun içindeyse, SharedDLLs'te geçen bir dosya varsa, çalışan bir program oradan açılmışsa, aday ya da içinde junction/symlink varsa → "dokunulmadı" (nedeniyle gösterilir); genel adlar (update, common, google, steam… ) ve 4 harften kısa adlar eşleşmez; exe adıyla eşleşen "zayıf" adaylar seçilmeden gelir; yayıncı klasörü/anahtarı yalnız içinde başka hiçbir şey kalmayacaksa. Kayıt defterinde yalnız `Software\<Ad>`, `Software\<Yayıncı>\<Ad>` (HKCU, HKLM, WOW6432Node), programın artık kalan kaldırma kaydı ve verisi programın klasörünü gösteren Run değerleri; Microsoft/Classes/Policies/servisler/COM hiç taranmaz. **Silme geri alınabilir:** dosyalar Geri Dönüşüm Kutusu'na (VisualBasic FileSystem, SendToRecycleBin), kayıtlar önce `reg export` (yedeklenemezse silinmez) sonra `reg delete`; yedekler `Yedekler\Kaldırıcı <tarih> <program>`; yalnız son taramada bulunan ve seçilen öğeler; HKLM ya da kullanıcı klasörü dışı öğe varsa tek UAC izni. Karaoke: kayıt penceresindeki önizleme aynı dosya adında önbellekten eski karışımı çalıyordu (ayarlar ve yankı işe yaramıyor görünüyordu) → `?v=` ile her yenilemede taze; yankı varsayılan kapalı ve çok daha hafif; sese hafif kapı (oda sesi/nefes); müzik −21 LUFS |
| v0.52 | 2026-10-13 | **Kaldırıcı simgeleri:** her programın simgesi (`uninstall/icon.rs`): sırayla `DisplayIcon` (ortam değişkenleri açılır, `,dizin` / `,-kaynak` desteklenir), MSI'de `Installer\Products\<sıkıştırılmış kod>\ProductIcon`, kurulum klasöründe adı programa en çok benzeyen exe (kaldırıcı/güncelleyici değil), son çare kaldırıcının exe'si; `SHDefExtractIconW` 64 px → RGBA (alfasız eski simgelerde maske) → PNG data URL, bellekte önbellek; liste önce gelir, simgeler arkadan dolar; simgesi olmayan programda baş harf. **Dışarı sürükleme:** Medya'da video kartları ve şarkılar, Kliplerim'de klipler basılı tutulup 8 px kaydırılınca Windows'un kendi sürüklemesi başlar (`dragout.rs`: kabuk öğe dizisinden IDataObject + `SHDoDragDrop`, yalnız kopyalama; Masaüstü, klasör, Discord, tarayıcı kabul eder); kısa tıklama eskisi gibi oynatır, sürüklemeden sonraki tıklama yutulur; görünüm değişmedi |
| v0.53 | 2026-10-13 | **Kaldırıcı: süzgeç ve ayrıntılar** (`uninstall/info.rs`, sınamalı). Her program için **tür**: Oyun (Steam/Epic/Riot kaldırma bağlantısı, `Steam App` kaydı ya da steamapps/Epic Games/Riot Games/… klasörü), Çalışma ortamı (Visual C++, .NET, DirectX, WebView2, Java, PhysX, Vulkan…), Sürücü & donanım (driver/chipset/BIOS/… adı ya da NVIDIA/AMD/Intel/Realtek/ASUS/MSI/Logitech/Razer/… yayıncısı), Microsoft, Uygulama; türün **uyarısı** (çalışma ortamı ve sürücü için kaldırmadan önce sarı uyarı, onay penceresinde de). **Gerçek klasör** (InstallLocation, yoksa ana exe ya da kaldırıcının klasörü; Windows\\Installer ve Package Cache sayılmaz), disk harfi, **yükleyici** (MSI, Steam, Epic, Riot, Inno Setup, Squirrel, kurulum paketi, kendi kaldırıcısı), **kapsam** (tüm kullanıcılar / yalnız bu kullanıcı), **mimari** (64/32-bit). Arayüz: tür düğmeleri (sayılarıyla), disk seçimi, aramada klasör yolu da; satıra tıklayınca ayrıntılar (konum + Klasörü aç, tür + uyarı, kurulum, boyut/tarih, kaldırma komutu, kayıt anahtarı); listede gizlenen sistem bileşeni/güncelleme sayısı ve nedeni. **Güvenlik:** gizlenen kayıtların (SystemComponent, güncelleme, alt bileşen) klasörleri de artık taramasında "başka programa ait" sayılır |
| v0.54 | 2026-10-13 | **Windows Defender yanlış alarmı (Trojan:Win32/Bearfoos.A!ml / B!ml)** için şeffaflık: (1) **Güncelleyici** artık kurulumu `%TEMP%`'e indirip görünmez `cmd` + `ping` beklemesiyle sessiz (`/S`) çalıştırmıyor; `%LOCALAPPDATA%\com.merkutstudios.gmidtool\Güncellemeler`'e indirir, SHA-256 doğrular, kurulumu ShellExecute ile **görünür ilerleme penceresiyle** `/P /R /UPDATE` açar (Tauri NSIS: soru yok, kısayollar yeniden oluşturulmaz, bitince GMID'i kendisi açar), eski kurulum dosyaları açılışta silinir. (2) **PowerShell**: hiçbir yerde `-EncodedCommand`, `-ExecutionPolicy Bypass`, `-WindowStyle Hidden` yok; betikler `…\gmidtool\Betikler\<ad>.ps1` olarak okunabilir dosya (UTF-8 BOM, CRLF) yazılıp `-ExecutionPolicy RemoteSigned -File` ile çalışır (sistem bilgisi, FPS izni, kaldırıcı temizliği; yönetici izni gerekenlerde UAC penceresi dosya yolunu gösterir); Format kiti `.bat`'ı da RemoteSigned. Kalıcı çözüm kod imzalama (README) |
| v0.55 | 2026-10-13 | **Medya'daki videolar için kırpma / Discord'a hazırla:** video kartında makas yerine klip simgeli "Kırp / Discord'a hazırla" düğmesi Kliplerim'in penceresini (ClipTrim) açar. Arka uçta kimlik `dl:<indirme>` ise klip yerine indirme kaydı kullanılır (`clips::lookup`: yol, başlık, süre, kaliteden yükseklik); seçenekler ffmpeg ile okunan gerçek boyuta göre (dikey videolar doğru). "Sınırsız" (yalnız kırp) kopya videonun yanına yazılır ve **Medya'ya yeni video** olarak eklenir (`downloader::add_copy`: başlık + "(kırpılmış)", aynı kanal/site/kapak, listeye girmez); boyutlu seçenekler eskisi gibi "Discord'a Hazır" klasörüne ve panoya |
| v0.56 | 2026-10-13 | **Oyun paneli fare:** bakış kipinde (fare oyunda kilitli, "Fareyi serbest bırak" düğmesine tıklanamıyordu) panel açıkken farenin **orta tuşu** (ayardan sol tık ya da kapalı) izlenir (kanca yok, `GetAsyncKeyState` 25 ms; panel kapanınca/odak alınca biter), basılınca panel odağı alır (`panel-grabbed`). Odak alırken `AttachThreadInput` ile gerçekten öne geçilir ve oyunun imleç kilidi (`ClipCursor`) kaldırılır. Oyun Modu → Oyun İçi Panel: "Panel açılınca fare" (Kendiliğinden / Hemen panele geçsin / Oyunda kalsın) ve geçiş tuşu. **Eklenti 1.5.1:** kalite menüsü dışarı tıklayınca ve Esc ile kapanır. **İndirme gecikmesi:** menüde gösterilen çözümleme önbelleğe sayfanın adresiyle konuyordu; "İndir" sitenin asıl adresini (`webpage_url`) gönderdiği için video ikinci kez yt-dlp ile çözümleniyordu. Artık iki adresle de önbelleğe alınır (sınamalı) |
| v0.57 | 2026-10-13 | **Futbol** (yeni; Eğlence Salonu → Futbol, `football.rs`, sınamalı). Kaynak ESPN'in sitesinin kullandığı açık, anahtarsız JSON servisi: maçlar `site/v2/sports/soccer/<lig>/scoreboard?dates=YYYYMMDD` (gün gün; aralık her sporda çalışmıyor), puan durumu `apis/v2/…/standings` (site/v2 boş döner). Ligler: Süper Lig, Şampiyonlar/Avrupa/Konferans Ligi, Premier Lig, La Liga, Serie A, Bundesliga, Ligue 1, Eredivisie, Liga Portugal (yalnız bu kodlar istenir). **Maçlar:** lig düğmeleri (Tüm ligler), gün şeridi (−3…+4; yerel gün için bir önceki gün de istenip yerel tarihe göre süzülür), canlı süzgeci; satırda saat ya da canlı dakika (nabızlı kırmızı nokta) / İY / MS / Ertelendi, logolar, skor, altında gol atanlar (P: penaltı, K.K.: kendi kalesine) ve kırmızı kartlar dakikalarıyla; canlı maç varken 30 sn'de bir, bugünse 5 dk'da bir kendiliğinden yenilenir. **Puan durumu:** # O G B M A:Y AV P, sıranın anlamına göre renkli kenar (Şampiyonlar Ligi, Avrupa, küme düşme…) ve açıklaması; gruplu ligler. Önbellek: bugün/canlı 30 sn, diğer günler ve puan durumu 10 dk; istekler aynı anda, bir kısmı başarısız olursa gelenler gösterilir. ESPN'e bu ortamdan erişilemediği için yanıt biçimi belgelere göre okunur, eksik alanlar hata sayılmaz |
| v0.58 | 2026-10-13 | Oyun paneli: kullanıcı isteğiyle "Oyun önde, fare oyunda · Fareyi serbest bırak" kutusu ve "Oyunda kalsın" seçeneği kaldırıldı (düğme sorun çıkarıyordu); kayıtlı `panel.mode = glance` kendiliğinden gibi davranır. Orta tuşla panele geçiş ve "Hemen panele geçsin" kaldı |
| v0.59 | 2026-10-13 | **Futbol 2:** solda gruplu lig menüsü (Türkiye · Avrupa kupaları · Avrupa ligleri; dar ekranda üstte), lig başlığı ve sekmeler **Maçlar · Puan durumu · Krallık**. **Takım sayfası** (maç satırındaki, puan tablosundaki ve krallıktaki takıma tıklayınca): logo, sıra ("Ligde N. sırada"), stat; **Kadro** mevkiye göre (Kaleciler, Defans, Orta saha, Forvet; forma no, yaş, uyruk Türkçe), **Maçlar**: sıradaki maçlar (başka kupadaysa etiketi) ve son maçlar G/B/M rozetleriyle, son 5 maç formu. Uçlar: `teams/<id>`, `/roster` (düz ya da mevkiye gruplu liste), `/schedule` ve `/schedule?fixture=true` (skor nesne olarak gelir), aynı anda; gelmeyen bölüm boş kalır. **Krallık:** gol ve asist ilk 10 (`sports.core.api.espn.com/…/leagues/<lig>/leaders`; oyuncu ve takım `$ref` bağlantıları yalnız bu sunucuya, https ile, aynı anda; 1 saat önbellek). **Gol dakikası** gelmiyordu: `clock.displayClock` yoksa `clock.value` (saniye) dakikaya çevrilir. Sınamalı (8 sınama) |
| v0.60 | 2026-10-14 | **Futbol 3:** maçlar **hafta hafta** (Pzt–Paz; ‹ › ile önceki/sonraki hafta, "Bu hafta"), günlere göre başlıklı (bugün altın), her günde lig lig; maçlı günler için süzgeç düğmeleri (gün · maç sayısı) ve "Tüm hafta". Arka uç `football_week`: lig başına tek aralık isteği (`dates=YYYYMMDD-YYYYMMDD`), site aralığı kabul etmezse gün gün (en çok 10 gün); yerel hafta için bir gün öncesi de istenir. **Krallık 400 hatası:** krallık servisi sırayla `leaders?lang=en&region=us`, `seasons/<yıl>/types/1/leaders`, `seasons/<yıl>/leaders` ile denenir (sezon yılı Temmuz'a göre); hiçbiri olmazsa gol krallığı sezonun maçlarındaki gollerden sayılır (kendi kalesine sayılmaz; bu yolda asist yok). Sınamalı |
| v0.61 | 2026-10-14 | Futbol maç satırı ortalandı: soldaki saat/durum sütunu kaldırıldı; ev sahibi · skor · deplasman simetrik, durum (MS, İY, canlı dakika nabızlı) skorun altında, başlamamış maçta skor kutusunda saat; olaylar aynı ızgarada |
| v0.62 | 2026-10-14 | Futbol favori takım: takım sayfasında ☆ Favorilere ekle, kenar menüde Favorilerim; arka planda favorilerin bugünkü maçları izlenir (oynanırken 45 sn, değilse 10 dk): maç başladı / GOL / maç bitti bildirimi (oyun öndeyse OSD, değilse Windows bildirimi; ilk görüşte bildirim yok), `football.notify` ile kapatılır. Oyun İçi Panel üstünde "Maç" şeridi (canlı skor + dakika), `panel.football` ile Futbol ekranından ya da paneldeki × ile gizlenir |
| v0.63 | 2026-10-14 | Geri bildirim turu: yedek ayarı (`backup.keep` 1/3/5/7, varsayılan 3; `backup.every` her gün/haftada bir/kapalı; yedek yalnız gmid.db, medya dosyaları girmez); sunucuya şifre sütunu (göç 17) ve `connect ip:port; password x` / `steam://connect/…` yapıştırma, Bağlan → Oyna; aynı anda indirme 2×2; klip penceresi düğmeleri (çöp kutusu, Oynatıcıda aç, Klasörü aç); dublaj/altyazı metinleri (sitenin ses parçaları, Whisper değil); sesle yazma düzeltmeleri kendiliğinden öğrenir (yalnız yanlış duyulmuşa benzeyenler: yakın yazılış, kısaltma/ad, sayı) + 10 sn Geri al kartı, `dictation.autoLearn`; Görünüm baştan (arka plan kartları, canlı önizleme, Arkaplanlar kitaplığı: tek tıkla dön/sil, kalite kartları); Fırsatlar kırmızı rozet (görülmemiş ücretsiz/istek listesi indirimi, `deals.viewed`); oynatıcı sol menüyü örtmez; Film & Dizi tür sekmeleri; çark sekme değişince sıfırlanır; turnuva ağacı iki taraftan ortaya, şampiyon ortada, Turnuvayı temizle; kronometre devam edince 00:00 kayması düzeltildi; yeni kliplerde kapak 20 sn sonra, başarısızsa 2 dk sonra yeniden + kareden yedek |
| v0.64 | 2026-10-14 | Film & Dizi: ayrıntı penceresinde iki tıkla "Arşivden kaldır"; İngilizce tür adları Türkçeleşir ve aynı anlamlılar birleşir (Thriller = Gerilim, Crime = Suç, Black comedy = Kara komedi). Sesle yazma: düzeltme artık gönderilmeden de görülür (yazı değişip 6 sn dokunulmazsa); yazı alanı okunamazsa ve öğrenilmeyen düzeltmeler gmid.log'a yazılır |
| v0.65 | 2026-10-14 | Favorinin Avrupa kupası maçları da izlenir (lig + 3 UEFA kupası; kupa sayfasından eklendiyse hepsi). Notlara resim: Ctrl+V ile ekran görüntüsü/kopyalanan resim, araç çubuğunda Resim ekle; dosyalar `Notlar\\Resimler`e kopyalanır (bayt imzasıyla PNG/JPG/GIF/WebP, en fazla 25 MB), notta `![](Resimler/ad.png)`; hiçbir notta geçmeyen 1 günden eski resimler açılışta silinir |
| v0.66 | 2026-10-14 | Sesle yazma göstergesi gecikmesi: Ctrl+Alt basılır basılmaz gösterge görünmez ("armed") olarak açılır, 220 ms dolunca yalnız görünür olur (gizli pencerenin ve sayfasının uyanması beklenmez); Whisper modelinin yüklenmesi 350 ms sonra başlar, göstergenin ilk çizimiyle çakışmaz |
| v0.67 | 2026-10-14 | Oyun İçi Panel notu zengin düzenleyici (resim yapıştırma). Tek tuşla ekran görüntüsü (`screen.shot`, varsayılan Print Screen; Windows tutuyorsa Ctrl+Print Screen): ön plandaki pencerenin ekranı DXGI masaüstü çoğaltmasıyla (olmazsa GDI) yakalanır, hiçbir pencere açılmaz ve odak değişmez; panoya PNG + DIB, `Videolar\\GMID\\<oyun>\\` altına PNG (Kliplerim'de "GMID" kaynağı), sağ üstte kısa gösterge |
| v0.68 | 2026-10-15 | Ekran görüntüsü kısayolu varsayılanı Ctrl+Alt+P (Print Screen Windows'la çakışıyordu; Kısayollar'dan değiştirilir). Mikrofon açılınca yükselen, kapanınca alçalan kısa ve kısık iki nota (kısayol, tepsi, uygulama); `audio.micSound` ile kapatılır |
| v0.69 | 2026-10-15 | Bağlantı Testi'nde DNS seçici: Cloudflare, Google, Quad9, AdGuard, Cloudflare Aile; yanıt süreleri UDP sorgusuyla aynı anda ölçülür (en hızlısı işaretlenir); seçilen DNS internete çıkan bağdaştırıcılara yönetici izniyle uygulanır (Set-DnsClientServerAddress + önbellek temizliği), Otomatiğe dön; oyun açıkken değiştirilmez |
| v0.70 | 2026-10-15 | Sesle yazma sözlüğü bozulmasın: yalnız tek sözcük düzeltmeleri öğrenilir (cümle sonunda boşluğu kaybolmuş "bedava.QR" gibi birleşik sözcükler ayrılır, boşluklu ya da yalnız eki değişen "telefon→telefonlar" düzeltmeleri öğrenilmez); eski bozuk kurallar bir kez temizlenir; kendiliğinden öğrenince sağ üstte "Sözlüğe eklendi" bildirimi (aç/kapa: Öğrenince haber ver), tek tık Geri al 20 sn; sözlükte Hepsini sil |
| v0.71 | 2026-10-16 | Ekran görüntüsü siyah çıkmasın: DXGI çoğaltmasının ilk (yalnız imleç) kareleri atlanır, ekranın çizildiği kare beklenir; kare yine siyahsa klasik kopyaya (GDI) geçilir. Futbol takım sayfası: lig + Avrupa kupaları + ülke kupası maçları birlikte (kupa adı satırda), Son maçlar en üstte (en yeni başta, 20 maç), Sıradaki maçlar altta; kupa sayfasından açılınca takımın asıl ligi bulunur. Görünüm: "Videolarımdan" ile indirilen MP4/WebM video arka plan yapılır (kopyalama arayüzü dondurmaz) |
| v0.72 | 2026-10-18 | Ses Paneli (Soundpad gibi), Ses & Mikrofon'un ikinci sekmesi: numpad (ya da F / Ctrl+Alt'lı) tuşlara ses ya da şarkı atanır, tuşa basınca mikrofondan çalar. Windows başka programın mikrofonuna ses koydurmadığından ücretsiz VB-CABLE sanal kablosu kullanılır (algılanır, yoksa kurulum adımları ve indirme sayfası): GMID gerçek mikrofonu + çalan sesleri WASAPI ile 48 kHz karıştırıp "CABLE Input"a yazar, Discord'da mikrofon "CABLE Output" seçilir; sesler kulaklıktan da duyulur (aç/kapa, seviye). Varsayılan mikrofon kabloya kaymışsa gerçek mikrofon kendiliğinden seçilir (geri besleme yok). Ses dosyaları yerinde kalır, FFmpeg ile arka planda çözülür (çözme sürerken çalmaya başlar, 300 MB önbellek); tuşlar yalnız panel açıkken kayıtlı, Num 0 hepsini durdurur, oyunda sağ üstte çalan sesin adı. Medyamdan ekleme, ses başına seviye, üst üste çalma, Discord'da kesilme için ipuçları |
| v0.73 | 2026-10-31 | Fırsatlar: son girişten beri gelenler kırmızı çerçeve ve YENİ etiketiyle en üstte ayrı şeritte (sayfaya girince etiket kalkar), her kartta ne zaman geldiği; mağaza sırası Steam, Epic, GOG, PlayStation, Xbox, Ubisoft, EA, Prime…; Steam/Epic/Microsoft Store yüklüyse ürün kendi uygulamasında açılır (değilse tarayıcı, kartta "Tarayıcıda aç"). Oyunlar: açılan yeni oyun sormadan kütüphaneye eklenir, kaldırılan bir daha eklenmez. Sesle yazma: Whisper'dan sözcük güveni (verbose_json); sözlük yalnız Whisper emin olmadığında uygulanır (ayar); düzeltme cümle bütünüyle değerlendirilir (cümle baştan yazıldıysa, ikiden çok yer değiştiyse ya da Whisper net duymuşsa öğrenilmez; bocalanan sözcük hemen, diğerleri ikinci görülüşte); üst çubukta aç/kapa düğmesi ve Ctrl+Alt+Y; "Oyundayken kapalı" ayarı (varsayılan kapalı). Ders Kaydı (Ajanda'da yeni sekme): uzun kayıt, ~25 sn'lik parçalar sessiz anda bölünüp canlı yazıya dökülür, duraklat/devam, bitince dakika işaretleriyle Notlar'a; istenirse ses Dersler klasörüne WAV; GMID kapanırsa o ana kadarki yazı saklanır |
| v0.74 | 2026-10-31 | Fırsatlar: GamerPower kısa bağlantısının gittiği asıl mağaza sayfası çözülür; Steam ürününde `steam://store/<id>` (ürün sayfası uygulamada), uygulama Windows'un kendi açma yöntemiyle (ShellExecute) başlatılır, kayıt defteri denetimi her değer türünü kabul eder, ne olduğu günlüğe yazılır. Sesle yazma: GMID'in kendi penceresinde (Notlar, Dene kutusu, yapışkan not) yazı Ctrl+V yerine imlecin olduğu yere doğrudan konur. Ders Kaydı: "Bilgisayarın sesi" kaynağı (varsayılan; online ders, kulaklık takılıyken de): varsayılan çıkışın geri döngüsü (WASAPI loopback), 48 kHz stereo → 16 kHz tek kanal, ses çalmayan anlar zaman çizelgesi kaymasın diye sessizlikle doldurulur; yazı yalnız GMID'de akar, imlece yazılmaz. Altyazı seçiminde istenen dil ile "-orig" eşitliği giderildi (CI'da ara sıra kırmızı test) |
| v0.75 | 2026-10-31 | Ders Kaydı doğruluğu: bilgisayar sesi 16 kHz'e düşürülmeden önce süzülür (pencereli sinc, 7 kHz; süzmeden düşürmek "s/ş/ç" seslerini katlıyor, Whisper yakın ama yanlış sözcük yazıyordu); her parçanın ses seviyesi dengelenir (en çok 8 kat); kesin okuma ışın aramasıyla (beam 5, best_of 5); sesle yazmanın kişisel sözlüğü ve sözcükleri derse uygulanmaz; yeni "Dersin terimleri" alanı Whisper'a ipucu olur. Canlı taslak: birikmiş ses ~2,5 sn'de bir (ekran kartı yoksa 6 sn) hızlıca okunup gri, kelime kelime akan yazı olarak görünür; konuşma duraksayınca parça dikkatlice okunup kesinleşir. Whisper modellerine "En doğru" (large-v3, ~1,1 GB) eklendi |
| v0.76 | 2026-10-31 | Notlar yenilendi: kartlar tarihe göre bölümlü (Sabitlenenler, Bugün, Dün, Bu hafta…), renk şeridi, ders kaydı simgesi, yapılacak ilerlemesi ve resim sayısı; filtreler (Tümü, Sabit, Dersler, Yapılacak); Yeni not menüsünde şablonlar (boş, yapılacaklar, ders notu) ve "Ders kaydı başlat"; açık notta tarih, sözcük sayısı, kayıt durumu, yapılacaklar ilerleme çubuğu; renk/yazı tipi tek küçük menüde; gruplu araç çubuğu (başlık 1/2, kalın/italik/üstü çizili, madde/numaralı/yapılacak, alıntı/kod/çizgi, resim, geri al/yinele). Ajanda sırası: Notlar, Ders Kaydı, Hatırlatıcılar, Sayaç. Bildirimler: sağ üstteki mavi kutu yerine sağ alttan kayarak gelen, başlıklı (Gol!, Sesle yazma kapalı…), simgesi renkli, alt çizgisi kalan süreyi gösteren sade kart; sağ alttaki uyarı kartları açıksa onların üstünde durur; favori takım bildirimleri de bu kartla (kapalıysa Windows bildirimi) |
| v0.77 | 2026-10-31 | Futbol yenilendi: maçlar kart görünümünde (canlı/saat/MS etiketi, kazanan kalın, gol-kart şeridi takım simgesiyle); hafta seçici tek parça (‹ Bu hafta · tarih aralığı ›, "Bu haftaya dön", sağda Canlı sayacı) ve altında takvim gibi yedi günlük şerit (gün, tarih, maç sayısı; maçsız gün soluk, bugün işaretli, "Tümü" başta). Önbellek: maçlar, puan durumu, krallık ve takım sayfası saklanır, ekrana girince anında görünür; süresi dolmadıysa hiç indirilmez (canlı maç 30 sn, bugün 2 dk, gelecek hafta 30 dk, geçmiş hafta 6 sa, puan durumu 20 dk, krallık 1 sa), dolmuşsa arkada tazelenir ve yalnız değiştiyse ekran yenilenir; internet yoksa eldeki gösterilir; Yenile her zaman tazeler. İlk yüklemede yazı yerine parıldayan iskelet kartlar. Fırsatlar: Epic bağlantısı `com.epicgames.launcher://store/product/<ad>` (eskisi yanlış biçimdi, siteye düşüyordu); bağlantı türü kayıtlı değilse Epic Games Launcher doğrudan çalıştırılır. Film & Dizi araması Türkçe Vikipedi'yi de tarar (yerli dizi/filmler; "dizisi", "filmi" tanımları), yönetmen/oyuncu sayfaları elenir |
| v0.78 | 2026-10-31 | Sesle yazma / Ders Kaydı: sözcük ortasına giren boşluk ("vers ene") düzeltildi. Sözcük güvenleri için istenen ayrıntılı yanıtta whisper-server yazıyı ~60 harflik parçalara, gerekirse sözcük ortasından bölüp `text` alanında satır sonuyla birleştiriyordu; yazı artık parçaların kendi metinleri uç uca eklenerek kurulur ve sunucudan sözcük sınırında bölmesi istenir (`split_on_word`) |
| v0.79 | 2026-10-31 | Sesle yazma uydurmaları: kayıt 30 ms'lik pencerelerle taranır, ortam gürültüsünün belirgin üstünde ~0,2 sn'den az ses varsa (tuşa basıp bir şey dememek, tık, nefes) Whisper'a hiç gönderilmez ("Thank you" çıkmaz); konuşma varsa baştaki ve sondaki sessizlik 0,3 sn pay bırakılarak kesilir. Türkçe dikte ederken tek başına "Thank you." atılır; sona eklenen "Evet." / "Teşekkürler." gibi kapanış Whisper onu net duymadıysa (güven < 0,6) silinir, net duyulan ya da tek başına söylenen "Evet." kalır |
| v0.80 | 2026-10-31 | Sesle yazma GMID'in kendi penceresinde (Notlar, Dene kutusu, hızlı/yapışkan not): konuşmanın başladığı GMID penceresi kayıt başında hatırlanır, yazı hazır olunca o pencere öne alınır ve yazı yalnız ona gönderilir; sayfa odak kaçmışsa (dikte göstergesi açılırken odak kayabiliyor) en son tıklanan yazı alanına döner; not düzenleyicisinde de önceki sözcüğe yapışmasın diye araya boşluk konur. Futbol kartları skor tabelası düzeninde: ev sahibi solda, deplasman sağda (büyük arma, ad), ortada skor ve durum (canlı dakika / MS / başlama saati); goller ve kartlar takımın kendi tarafında; iskelet kartlar da aynı düzende |
| v0.81 | 2026-10-31 | Sesle yazma donması: durum sorgusu Whisper sunucusunun kilidini bekliyordu; sunucu yüklenirken (ekran kartında dakikaları bulabilir) ana pencere donuyordu. Durum, aç/kapa ve ayar uygulama komutları ana iş parçacığından çıkarıldı, "ekran kartında mı" sorusu kilidi beklemez, kapatırken sunucu arka planda durdurulur; konuşulan pencere sorgusu en çok 150 ms bekler. Whisper'a v0.78'de eklenen `split_on_word` isteği geri alındı (sunucuyu zorlayıp her dikte de yeniden yüklemeye yol açıyor olabilirdi; sözcük ortası boşluk sorunu zaten yazının parçalardan kurulmasıyla çözülü) |
| v0.82 | 2026-10-31 | Sesle yazma takılması: Whisper isteğinin süresi sesin uzunluğuna göre sınırlı (30 sn + sesin 3 katı, en çok 3 dk; eskiden her deneme 3 dk, iki deneme); süre dolarsa sunucu takılmış sayılıp kapatılır, yeniden denenmez, "Whisper yanıt vermedi" denir ve sonraki dikte temiz bir sunucuyla başlar. 4 dakikadan uzun süren dikte "meşgul" sayılmaz ("Önceki yazı hazırlanıyor…"da kalınmaz). Her adımın süresi günlüğe yazılır (kayıt, yazıya dökme, bitiş); Sorun bildir raporuna Whisper sunucusunun günlüğü de eklenir |
| v0.83 | 2026-10-31 | Sesle yazma, ekran kartı: Whisper ekran kartında bir kez açılamayınca oturum boyunca işlemcide kalınıyordu; artık 10 dakika sonra ekran kartı kendiliğinden yeniden denenir, "Hazırla" hemen yeniden dener (ayarlarda bu yazıyor). Bekleme sınırı işlemcide çok daha geniş (90 sn + sesin 12 katı, en çok 10 dk; ekran kartında 30 sn + 3 katı): v0.82'deki sınır işlemcideki yavaş ama çalışan yazıya dökmeyi yarıda kesiyordu. Konuşma algılama eşiği 120 → 80 (kısık mikrofonda konuşma kaçmasın) |
| v0.84 | 2026-11-01 | Sesle yazma takılmasının kökü (kullanıcı raporu, RTX 3060 Ti): "En doğru" (large-v3) seçilince 1 sn'lik dikte 90–130 sn, sessizlikle ısınma 80–266 sn sürüyordu (ısınma kilidi tutarken dikte de bekliyordu). Sesle yazma artık her zaman hızlı modelle: "En doğru" seçiliyse ve "Dengeli" kuruluysa dikte Dengeli ile yapılır, En doğru Ders Kaydı'nda kullanılır. Sıcaklık artırarak yeniden deneme (temperature fallback) yalnız dikkatli okumada; kısa diktede ve ısınmada kapalı (sessizlikte aynı sesi 6 kez baştan çözüyordu) |
| v0.85 | 2026-11-01 | **GMID sunucusu (Faz 8 başlangıcı)**: `sunucu/` — Rust (axum 0.8, tokio, SQLite). Discord ile giriş (OAuth2 kodu sunucuda gizli anahtarla değiştirilir; dönüş adresi yalnız 127.0.0.1/localhost; `DISCORD_SUNUCU_ID` ayarlıysa yalnız GMID Discord üyeleri), oturum anahtarının yalnız SHA-256 özeti saklanır (90 gün kullanılmazsa geçersiz), WebSocket ile kim çevrim içi / ne oynuyor (aynı kişinin birden çok bağlantısı tek kişi sayılır; 30 sn nabız; geride kalan istemciye tam liste). Kurulum: `sunucu/kurulum/kur.sh` (Ubuntu 22.04/24.04; Caddy ile https, `gmid` kullanıcısıyla sıkılaştırılmış systemd hizmeti, ufw: 22/80/443, gecelik SQLite yedeği 14 gün), `gmid-guncelle` (açılmazsa eskisine döner). CI: sunucu Ubuntu 22.04'te biçim/clippy/test/derleme, `gmid-sunucu-linux-x64` her sürüme eklenir. Rehber: `docs/SUNUCU.md` (DuckDNS, SSH, tek komut, Discord uygulaması). Stabil yedek: derleme 93. Kullanıcı kararları: güncellemeler GitHub'dan kalır, Discord botları taşınmaz (tek botta birleştirilecek) |
| v0.86 | 2026-11-01 | **Topluluk** (yan menüde Giriş Salonu'nun altında; sunucu 0.2 ile): Discord ile giriş (tarayıcıda Discord onayı → 127.0.0.1:53682'de geçici dinleyici `tiny_http`, `state` doğrulaması → kod sunucuya; `identify guilds`), oturum anahtarı ayarlarda. **Akış:** "Emirhan bir diziyi izledi · Aykut Enişte · 8,5 · yorum" kartları, "oynamaya başladı", beğeni (anında), yorum, kendi paylaşımını/yorumunu silme, eski sayfalar; değişince WebSocket'ten gelen haberle kendiliğinden yenilenir. **Kişiler:** herkes, çevrim içi/oyunda olanlar önde, son görülme. **Profil:** puanları (Oyun/Film/Dizi süzgeci, afiş + puan rozeti + yorum), oyunları (süre, son oynama), paylaşımları; Mesaj gönder. **Mesajlar:** konuşma listesi (okunmamış sayısı), balonlar, anlık iletim, okundu; gelen mesaj ve beğeni/yorum sağ altta bildirim, yan menüde kırmızı rozet. **Paylaşım** (varsayılan açık, kapalıysa hiç gönderilmez): oyun kütüphanesi, oyun puanları, film/dizi puanları, şu an oynanan oyun. Profil eşitleme puan/oyun değişince kendiliğinden (gecikmeli, tek istek); Steam oyunlarında kapak Steam'den, diğer kapak/afişler 300 px JPEG'e küçültülüp bir kez yüklenir (`social_image` komutu dosyayı verir, tuval küçültür). CSP: yalnız `gmid.molayazilim.com.tr` (https/wss). Önizlemede yerel GMID sunucusuyla uçtan uca denendi |
| v0.87 | 2026-11-01 | **Sosyal yeniden düzen + arkadaşlar** (sunucu 0.3). **Arkadaş sistemi:** istek gönder / kabul / reddet / geri al / çıkar (`arkadaslar` tablosu); özel mesaj yalnız arkadaşlar arasında; akışta "Herkes / Arkadaşlarım" süzgeci. **Steam tarzı arkadaş listesi her ekranda** (sağ alt): Arkadaşlar düğmesi (çevrim içi sayısı, okunmamış + istek rozeti), liste paneli (Oyunda / Çevrim içi / Çevrim dışı, istekler, + ile üye arayıp ekle), **sekmeli sohbet penceresi** (birden çok konuşma, küçült, okundu); küçük oynatıcı açıksa üstünde durur. **Yan menü:** Topluluk (tanıtım, Discord sunucusuna katıl, Discord ile giriş, üyeler ve arkadaş düğmeleri; sekme: Profil), Eğlence Salonu → **Sosyal** (akış). **Profil (Steam tarzı):** favori oyunun kapağından bulanık arka plan, altın çerçeveli büyük resim, durum, Malikâne seviyesi (oynanan saat ve puanlarla), vitrinler: Şu an oynuyor, Favori oyunlar, En çok oynananlar (saat çubukları), Dizi vitrini, Film vitrini, Ortak oyunlarınız, Son etkinlik; yanda Malikâne kaydı (oyun, saat, puan sayıları, ortalama, arkadaş) ve arkadaşlar. **Kontrol Odası → Topluluk:** hesap, ne paylaşılsın, "Arkadaşım oyuna girince haber ver". **Sesle yazma:** v0.84'te kapatılan yeniden deneme (temperature fallback) diktede yeniden açık (kapalıyken Whisper emin olmadığı ilk tahmini yazıyordu); yalnız ısınmada kapalı |
| v0.88 | 2026-11-01 | Sunucu kendiliğinden güncellenir: `gmid-guncelle.timer` her gece ~04:30 (20 dk rastgele kayma, kaçırılırsa açılışta) `gmid-guncelle --otomatik` çalıştırır; GitHub'daki `.sha256` yerel programla aynıysa hiçbir şey yapmaz (sunucu yeniden başlamaz), değilse indirir, özeti denetler, değiştirir, hizmet dosyasını tazeler, açılmazsa eskisine döner. `gmid-guncelle` her çalışmada önce kendini (yeni inode ile) ve zamanlayıcıyı tazeler; `kur.sh` kurulumda zamanlayıcıyı açar |
| v0.89 | 2026-11-01 | Yan menü: **GMID Discord'una katıl** artık "GMID TOOL" başlığının yanında yalnız Discord simgesi (malikâne renklerinde altın halkalı yuvarlak düğme; dar menüde logonun altında). **Kendi kartın sol altta** (Discord gibi): profil resmi, ad, durum (oyunda / çevrim içi); tıklayınca profilin; giriş yoksa "Topluluğa katıl". Topluluk tek sekme, hero'da "Profilim" düğmesi. Sesle yazma: yedek sıcaklık adımı 0.4 (en çok 2 deneme), önceki hıza yakın. **Sunucu 0.4:** `/` tanıtım sayfası ve `/indir` (her zaman son GMID Tool kurulumuna yönlendirir); arkadaşlar uygulamayı buradan indirir. |
| v0.90 | 2026-11-01 | **Kliplerde tek tıkla Sosyal'de paylaş** (sunucu 0.5). Kliplerim'de kartın üstünde altın "Sosyal" düğmesi (ve büyük görünümde "Sosyal'de paylaş"): klip her yerde oynayan H.264 MP4'e, en çok 50 MB'a küçültülür (Discord'a sığdır altyapısı, panoya dokunmadan), kapağıyla GMID sunucusuna yüklenir; akışta oynatılabilir video kartı ("Valorant klibi paylaştı", süre, "6 gün sonra silinir"). **7 gün sonra** video da paylaşım da silinir (akıştan hemen düşer, sunucu saatte bir temizler). **Puanlar kalır:** silinen paylaşımın başkalarından aldığı beğeni ve yorumlar `kalici_puan`'a eklenir; profilde "Aldığı beğeni" (kendi beğenin sayılmaz). Sınırlar: kişi başı 10 klip, toplam 5 GB. nginx yükleme sınırı 64 MB (`kur.sh`; eski kurulumu `gmid-guncelle` düzeltir). |
| v0.91 | 2026-11-01 | Sosyal paylaşım penceresi (sunucu 0.6): Kliplerim'deki "Sosyal" düğmesi artık doğrudan paylaşmaz, önce pencere açar: kırpma (Discord penceresindeki zaman çizelgesi), ad, isteğe bağlı açıklama (≤300 harf); kapak seçilen bölümden çıkarılır, süre kırpılmış uzunluktur. Akışta açıklama videonun üstünde. **Paylaşım silme:** kendi paylaşımında sağ üstteki çöp kutusu iki tıkla siler ("Silinsin mi?"); profil sayfasında silme düğmesi önceden yalnız sayfayı yeniliyordu, artık gerçekten siler. |
| v0.92 | 2026-11-01 | Klip paylaşımı incelemesi (4 alan, her bulgu ayrıca doğrulandı) sonrası düzeltmeler: sunucu girişsiz `/api/klip` isteğini 60 MB'lık gövdeyi okumadan geri çevirir; yüklemeler sırayla işlenir (kişi başı 10 / toplam 5 GB sınırı aynı anda gelen yüklemelerle aşılamaz); `gmid-guncelle` kendini yeniledikten sonra işin kalanını yeni betikle yapar (nginx ayarı aynı çalışmada uygulanır). Uygulama: yükleme cevabı 2 dk gelmezse (bağlantı koptu) beklemez, pencere kilitlenmez; aynı anda iki kodlama (Discord + Sosyal) ayrı 2 geçiş dosyası kullanır; yarım kalan kopya silinir; "yarın/bugün silinir" yazısı doğru güne göre. |
| v0.93 | 2026-11-02 | **Sosyal, Twitter düzeninde** (sunucu 0.7). Üstte "Neler oluyor?" yazma kutusu: serbest gönderi (en çok 500 harf, sayaç; Ctrl+Enter), isteğe bağlı resim (en çok 1280 px'e küçültülüp yüklenir). Ortada tek sütun zaman tüneli: Herkes / Arkadaşlarım sekmeleri (altın alt çizgi), solda profil resmi, sağda "Ad · 5 dk", içerik, altta yanıt (mavi) ve beğeni (kırmızı) düğmeleri; puanlar ve oyunlar alıntı kutusu gibi, klipler video. Sağ sütun: Şu an oyunda, Gündem (akışta en çok geçen oyun/film), Tanıyor olabileceklerin (Ekle). Sunucu: `POST /api/gonderi {metin, resim}` (10 dakikada en çok 10 gönderi), olay türü `gonderi` (süresiz). |
| v0.94 | 2026-11-02 | **Gündem gerçek oldu** (sunucu 0.8): `GET /api/gundem` son 7 günün olaylarından en çok geçen oyun/film/dizi adlarını ve gönderilerdeki **#etiketleri** sayar; her paylaşım 1, aldığı her beğeni 1 puan daha (Herkes / Arkadaşlarım sekmesine göre). Gönderilerde #etiketler altın renkli ve tıklanır; etikete ya da gündemdeki bir konuya tıklayınca akış ona süzülür ("#CS2 ile ilgili paylaşımlar · Tüm akış"), `GET /api/akis?konu=`. **Yazma kutusu Twitter'dan uzaklaştı:** altın çerçeveli GMID kartı ("Emirhan · malikâneye yazıyor"), çerçeveli yazı alanı, değişen ipucu ("Bu akşam ne oynuyoruz?"), hazır başlangıçlar (Oyun daveti, Öneri, Başardım, Soru), "Resim" düğmesi, "#etiket yazarsan gündeme girer". |
| v0.95 | 2026-11-02 | Güvenilirlik (sunucu 0.9): **Güncellemeden sonra açılmama** düzeldi: kurulum hemen başlıyor ve bitince yeni sürümü açıyordu; eski sürüm hâlâ kapanıyorsa yeni sürüm "zaten açık" sanıp çıkıyordu. Artık gizli bir bekleyici eski sürüm tamamen kapanana kadar bekler (en çok 60 sn, sonra zorla kapatır), sonra kurar. **Sunucu gece yedeği:** her gün veritabanının tutarlı kopyası, en yeni 7 gün. **Yönetici ve şikâyet:** başkasının paylaşımında bayrak düğmesi (iki tık: "Şikâyet edilsin mi?") → çevrim içi yöneticilere bildirim; yönetici (`GMID_YONETICILER`, boşsa ilk giriş yapan) herkesin paylaşımını/yanıtını silebilir, akışta şikâyet sayısını görür. |
| v0.96 | 2026-11-02 | Sosyal (sunucu 0.11). **Oyun gecesi planlayıcı:** yazma kutusunda "Oyun gecesi" → oyun (kütüphanenden öneri), gün, saat, kişi sınırı, not. Akışa takvim kartı düşer (Bugün 21:00, "5 sa sonra"), arkadaşlara davet bildirimi gider; herkes Geliyorum / Belki / Gelemem der (sınır doluysa "Dolu"), gelenlerin yüzleri ve sayısı görünür; açan ya da yönetici iptal eder. Başlamadan 15 dk önce gelenlere ve belki diyenlere hatırlatma. Sağ sütunda "Yaklaşan oyun geceleri". **@anma:** gönderi ve yanıtlarda @Ad (çok kelimeli adlar da) mavi ve tıklanır, anılana bildirim gider; yazarken "@ze" deyince üye önerileri. **Profil sekmeleri:** Tümü / Gönderiler / Klipler / Beğendikleri (`/api/akis?tur=` ve `?begenen=`). |
| v0.97 | 2026-11-02 | **Birlikte dinleme** (sunucu 0.12). Oynatıcıda internetten indirilmiş bir parça çalarken "Arkadaşlarla dinle" → dinleme odası açılır; her oynat/duraklat/sarma/parça değişikliği sunucuya gider. Sosyal'in sağında "Birlikte dinle" kutusu: kim ne dinliyor, kaç kişi; "Katıl" deyince dinleyenin GMID'i şarkıyı kaynağından (yt-dlp ile doğrudan ses adresi) kendi bilgisayarında çalar ve sahibin konumuna eşitlenir (sunucu saatiyle; 1,2 sn'den fazla kayınca sarar). Dosya paylaşılmaz. Her ekranda alt ortada çubuk: "Ali ile dinliyorsun · şarkı", ses, Ayrıl; yayındaysan "2 arkadaşın seninle dinliyor", Bitir. Sahip çıkınca oda kapanır. Sunucu: `GET/POST/DELETE /api/dinle`, `POST/DELETE /api/dinle/{sahip}/katil`, WS `dinle`. CSP media-src https. |
| v0.98 | 2026-11-02 | **FPS'i dene** (Oyun Modu → FPS ölçümü): oyun açıkken basılır, 6 sn ölçer ve sorunun nerede olduğunu tek cümleyle söyler: araç kurulu değil / Windows izni yok / ölçüm başladı ama kare gelmedi (PresentMon'un hata satırı ya da görevin sonuç koduyla) / çalışıyor (en çok kare gönderen programlar ve FPS'leri). Sonuç günlüğe de yazılır; kullanıcı kutunun ekran görüntüsünü atınca kök neden görülür. |
| v0.99 | 2026-11-02 | Futbol ilk açılışta beklemesin: uygulama açıldıktan 15 sn sonra seçili ligin (ya da tüm liglerin) bu haftaki maçları ve puan durumu arkada önbelleğe alınır (Futbol ekranıyla aynı anahtarlar; taze veri varsa istenmez). Önbellek, iskelet animasyonu ve Türkçe film/dizi araması önceden yapılmıştı (9cda5d8). |
| v0.100 | 2026-11-02 | **İndirmeden birlikte dinleme:** Sosyal → "Birlikte dinle" kutusuna YouTube bağlantısı ya da şarkı adı yazılıp "Oda aç" (ad yazılırsa YouTube'daki ilk sonuç; yt-dlp ile çözülür). Sahibin GMID'i de şarkıyı kaynağından çalar; oynatıcıya ve indirmeye gerek yok. Alt çubukta oynat/duraklat, ilerleme çubuğuyla sarma, ses, dinleyenlerin yüzleri, Bitir; kutuya yeni ad/bağlantı yazıp "Değiştir" ile şarkı değişir, dinleyenler kendiliğinden geçer. Yarım dakikada bir konum bildirilir. Komut: `social_resolve`. |
| v0.101 | 2026-11-02 | **CS 1.6 sunucusu** (`oyun-sunucusu/cs16`): tek komutla kurulum (SteamCMD HLDS + ReHLDS + ReGameDLL + Metamod-R + AMX Mod X 1.10; ayrı `cs16` kullanıcısı, `gmid-cs16` hizmeti, 768 MB / 1 çekirdek sınırı; diğer projelere dokunmaz). Mod harita adına göre: `jail_*`/`jb_*` JailBreak (`gmid_jail`: mahkûm bıçakla, gardiyan M4+Deagle, 3'e 1 denge, /simon komutan, /ac hücre, /fd serbest gün, /lr bıçak/deagle düellosu), `35hp_*` 35 can + otomatik bunny hop, diğerleri (fy_iceworld) Pro Public bunny hop kapalı. Eklentiler sunucuda derlenir. Haritalar `haritalar.txt`. |
| v0.102 | 2026-11-02 | Sosyal: üst şeritte solda GMID logosu → tıklayınca akışın en üstüne kayar. Aşağıdayken başkası paylaşım yaparsa okuduğun yer kaymaz, şeridin altında altın "↑ Yeni gönderiler" düğmesi çıkar (Twitter gibi); tıklayınca yenilenip en üste gider. Yukarıdaysan yeni paylaşım hemen görünür (WS `akis` kimliksizse yeni paylaşım, kimlikliyse beğeni/yorum). Birlikte dinle: "Oda aç" hep tıklanır (boşken kutuya odaklanıp ne yazılacağını söyler), düğmede aşama yazar (Sunucu… / Şarkı aranıyor… / Ses hazırlanıyor… / Başlıyor…); sunucu eskiyse "sunucu güncellenmemiş" der, yt-dlp yoksa araçları kendiliğinden kurar, ses başlamazsa nedenini söyler; oda sunucuda açılmadan "açıldı" denmez. Kendi odan listede "Senin odan · Yayında". |
| v0.103 | 2026-11-02 | Birlikte dinleme sesi: YouTube'un doğrudan ses adresini uygulama içinde çalmak "desteklenen kaynak yok" hatası verip odayı kapatıyordu. Artık ses yt-dlp ile geçici klasöre alınır (`%TEMP%\gmid-birlikte`, en çok 80 MB, son 6 şarkı saklanır, kütüphaneye eklenmez) ve baytlar blob adresiyle çalınır (`social_stream_audio`); dinleyende de araçlar yoksa bir kez kendiliğinden kurulur. Topluluk sunucu listesine **GMID CS 1.6** eklendi (`topluluk/sunucular.json`: gmid.molayazilim.com.tr:27015); herkesin Sunucular ekranında kendiliğinden görünür. |
| v0.104 | 2026-11-02 | **Dinleme odaları 2.0 + birlikte izleme.** Önce oda açılır: ad, kişi sınırı (2–20 ya da sınırsız), kimler görür (herkes / arkadaşlarım), kim şarkı ekler (yalnız sahip / sahip + DJ'ler / odadaki herkes). Odada sıra listesi vardır: her öğede ekleyenin adı yazar, biten şarkıdan sonra sıradaki kendiliğinden başlar (en çok 50). Sahip ve DJ'ler oynat/duraklat/sar/atla yapar; sahip ayarları değiştirir, DJ yapar, odadan çıkarır, odayı kapatır. Sahip ayrılırsa oda en eski üyeye geçer, kimse kalmazsa kapanır; bir kişi aynı anda tek odadadır. "Video" işaretiyle eklenen öğe 720p görüntüsüyle gelir (birlikte izleme). Sağ altta **oda paneli** (şimdi çalan, sıra, odadakiler, ekleme kutusu), panel küçültülünce alt ortada **oda çubuğu**; Sosyal'in sağ sütununda **Dinleme odaları** kutusu (oda aç formu, açık odalar, Katıl). Medya oynatıcısındaki "Arkadaşlarla dinle" yerine **Odaya ekle / Oda aç**. Sunucu 0.13 (`oda.rs`, bellekte). |
| v0.105 | 2026-11-02 | **Sunucular ekranı yenilendi:** üstte özet kutuları (oyundaki kişi, açık sunucu, canlı/son kontrol); her kart oyunun rengine boyanmış bir şeritle açılır (logo varsa bulanık arka plan), büyük logo, durum ve gecikme rozetleri, büyük oyuncu sayısı + doluluk çubuğu, harita/sürüm etiketleri, 3 satıra kısaltılmış açıklama; adres, geniş **Oyna / Adresi kopyala** düğmesi ve simge düğmeleri (nasıl bağlanırım, oyuncular, bildirim) kartın altında hizalı, kartlar eşit boyda. **CS 1.6:** JailBreak tamamen bırakıldı (yalnız Pro Public); `gmid_jail.sma` silindi, `gmid_mod.sma`'dan JailBreak çıkarıldı, harita süresi **45 dakika** (`mp_timelimit 45`), KURULUM.md sunucunun gerçek durumuna göre yeniden yazıldı, topluluk listesinde ad "GMID · CS 1.6 Pro Public". |
| v0.106 | 2026-11-02 | Sosyal: aşağı inince **Herkes / Arkadaşlarım** çubuğu artık üst çubuğa boşluksuz yapışır (ana alanın üst boşluğu kadar yukarı çekilir, arka planı neredeyse opak); arasından gönderilerin görünmesi bitti. "Yeni gönderiler" düğmesi de buna göre hizalandı. |
| v0.107 | 2026-11-02 | **Odalarda çalma listesi:** oda panelindeki ekleme kutusuna YouTube (ya da SoundCloud) çalma listesi bağlantısı yapıştırılırsa listedeki her parça sıraya girer (`videos_probe` tüm liste, sıra en çok 50; sığmayanlar söylenir; "Video" işareti hepsine uygulanır). **Medya → Müzik**'te açık olan listenin (kendi listelerin, indirilen listeler, favoriler…) başlığında **Odada çal / Odaya ekle**: listedeki internet kaynağı olan şarkıların hepsi odanın sırasına eklenir (oda yoksa açılır). Sunucu değişikliği yok. |
| v0.108 | 2026-11-02 | Dinleme odası sesi: odaya girince (oda açınca ya da katılınca) ses **%10** ile başlar; odadayken açılan ses odadan çıkana kadar kalır. |
| v0.109 | 2026-11-02 | **Oyuncu arıyorum + sunucuya girdi bildirimi** (sunucu 0.14). Sosyal'deki yazma kutusunda **Oyuncu ara**: oyun, kaç kişi lazım (1–9), not → akışa yeşil "ŞİMDİ" kartı düşer, arkadaşlara "X oyuncu arıyor" bildirimi gider. Kartta **Varım** / **Vazgeç**; "Varım" diyen olunca arayana bildirim gelir; kişi tamamlanınca "Dolu", 2 saat sonra kapanır (oyun gecesi altyapısı, `geceler.hemen`). Sunucular'da bir GMID sunucusuna **Oyna / Adresi kopyala** denince arkadaşlara "X, GMID · CS 1.6 Pro Public'na girdi" bildirimi gider (aynı kişi için en çok 10 dakikada bir). |
| v0.110 | 2026-11-02 | **Sunucu kartlarında oyun kapağı:** kartın üst şeridinde oyunun geniş kapak resmi (Steam kütüphane kapağı: CS 1.6, CS2, CoD 1/UO/2/4, Valheim; Steam'de olmayan Minecraft ve SA-MP/MTA için topluluk listesi eşitlenirken bir kez Wikipedia'dan bulunur). Topluluk listesinde sunucuya özel `"kapak"` (ya da `"cover"`) adresi verilebilir (Warband: Steam 48700). Kendi eklediğin sunucularda da oyunun kapağı kendiliğinden gelir. Resim açılamazsa eskisi gibi logonun bulanık hali. Veritabanı: `servers.cover` (geçiş 18). Ayrıca Warband sunucusu için GMID temalı logo. |
| v0.111 | 2026-11-02 | **Anket + rozetler** (sunucu 0.14). Sosyal'in yazma kutusunda **Anket**: soru yazının kendisi, 2–4 seçenek, süre (1 sa – 1 hafta). Akışta seçenekler düğme olarak görünür; oy verince (ya da anket bitince) yüzdeler dolan çubuklarla çıkar, kendi oyun işaretlenir, fikir değiştirilebilir. **Rozetler** profilin sağ sütununda: Kurucu Üye (ilk 25 kişi), Sevilen (25+ beğeni) / Yıldız (100+), Gece Düzenleyicisi (3+ oyun gecesi), Sosyal (10+ arkadaş), Yazar (20+ gönderi); kalıcı rozetler (Haftanın Klibi, Şampiyon) sonraki adımlarda verilecek. Yazma kutusundaki "#etiket · @ad" ipucu, yazı alanının üzerine gelince çıkan bilgiye taşındı. |
| v0.112 | 2026-11-02 | **Haftanın klibi + haftalık GMID özeti** (sunucu 0.14, `hafta.rs`). Her pazartesi 12:00'de (TR) sunucu geçen haftayı özetler: akışa "GMID" hesabından (logolu, şikâyet edilemez, üye listelerinde yok) bir kart düşer: aktif üye, gönderi, klip, oyun gecesi sayıları, en çok oynanan 3 oyun, haftanın klibi ve en beğenilen gönderi (tıklanınca profil/konu). En çok beğeni alan klibin sahibine kalıcı **Haftanın Klibi** rozeti ve bildirim. `GMID_DISCORD_WEBHOOK` (isteğe bağlı) verilirse özet Discord kanalına da yazılır. Hareketsiz haftada kart düşmez. Yazma kutusunda kalan harf sayacı artık yalnız son 100 harfte ve kutunun köşesinde görünür (Paylaş düğmesi kaymaz). |
| v0.113 | 2026-11-02 | **Dinleme odası düzeltmeleri ve ekleri:** panel küçültülünce müzik artık durmaz (medya öğesi silinmek yerine gizli bir kutuya taşınır; duraklatılırsa kendiliğinden sürer). **Tam ekran** (görüntünün üstündeki düğme ya da çift tık; pencere de tam ekrana geçer, Esc ile çıkılır) ve **geniş panel** (başlıktaki genişlet düğmesi, videoyu büyük izlemek için). Sahip/DJ sıradaki bir şarkıya tıklayınca **hemen o çalar**. **Karıştır** (sıradaki rastgele) ve **tekrar** (kapalı → şarkıyı tekrarla → listeyi tekrarla; listede biten/atlanan sıranın sonuna döner). Akışta **beğeni solda, yanıt sağda**. |
| v0.114 | 2026-11-02 | **Topluluk turnuvaları** (sunucu 0.14, `turnuva.rs`). Sosyal'in sağ sütununda **Turnuvalar** kutusu: **Turnuva aç** (ad, oyun, 4/8/16/32 kişi) → akışa turnuva kartı düşer, arkadaşlara bildirim gider; kutuda açık turnuvalar küçük kartla (Katıl). Kayıt sürerken Katıl / Ayrıl; açan kişi **Başlat** deyince katılanlar karıştırılıp eleme ağacına yerleşir (kişi sayısı 2'nin kuvveti değilse bazıları ilk turu bay geçer), oyunculara "turnuva başladı" bildirimi. Akış kartında ağaç: Çeyrek final / Yarı final / Final sütunları; maç bitince maçın oyuncuları ya da açan kişi kazananın adına tıklar, kazanan üst tura çıkar (açan kişi, sonraki maç oynanmadıysa sonucu düzeltebilir). Finali kazanan **şampiyon**: kartta altın şampiyon şeridi, profiline kalıcı **Şampiyon** rozeti ve bildirim. Bir kişinin aynı anda en çok 3 açık turnuvası; biten turnuvalar 7 gün listede kalır. |
| v0.115 | 2026-11-02 | **Profil özelleştirme + oyundayken bildirim** (sunucu 0.14). Kendi profilinde **Profili özelleştir**: kapak resmi (yüklenir, profilin üstünde bulanıksız görünür; yoksa favori oyunun kapağı), vurgu rengi (8 renk; avatar çerçevesi ve seviye rozeti bu renge boyanır), kısa tanıtım (160 harf, adının altında) ve **Vitrin** (paylaştığın oyunlardan en çok 3'ü, kapaklarıyla). **Oyundayken mesaj:** GMID penceresi önde değilken (oyunda ya da başka programdayken) gelen özel mesajlar ve topluluk bildirimleri sağ alttan kayan kartla da gösterilir; kart oyunun üstünde görünür, odak almaz (ekran bildirimleri ayardan kapatılmışsa gelmez). |
| v0.116 | 2026-11-02 | **İki tür oda: müzik ve izleme.** Odaların türü var (`muzik` yalnız ses, `video` görüntülü; sunucu odaya eklenen her öğeyi türüne göre düzeltir). Sosyal'in üst sekmelerine **Birlikte izle** eklendi (Herkes · Arkadaşlarım · Birlikte izle): odada değilken açık izleme odaları kapak kartlarıyla (oynatılıyor işareti, izleyenler, Katıl) ve **İzleme odası aç** formu; odadayken sayfanın tamamını kullanan watch-together görünümü: büyük 16:9 görüntü (çift tık / düğme ile tam ekran), altında başlık, sarma çubuğu, oynat/atla/karıştır/tekrar/ses, ekleme kutusu (YouTube bağlantısı, video adı ya da liste); sağda oda adı ve ayarlar (sahip), küçük kapaklı sıra (sahip/DJ tıklayınca hemen oynar), izleyenler (DJ yap / çıkar), Ayrıl / Odayı kapat. "Dinleme odaları" kutusu artık yalnız müzik odalarını gösterir; yüzen oda paneli müzik odaları içindir (Video işareti kalktı). İzleme odasındayken başka sayfaya geçilirse alt çubuk kalır, "Oda" düğmesi Birlikte izle sekmesine döner. Sunucu 0.15. |
| v0.117 | 2026-11-02 | Oda düzeltmesi: duraklat/oynat, atla, sıradan seç, çıkar komutları artık sunucunun yanıtını hemen uygular (yalnız canlı bağlantının yankısına güvenmez) ve duraklat/oynat beklemeden yerelde de uygulanır; video duraklatılamıyor sorunu giderildi. Birlikte izle'de videoya tek tık oynat/duraklat (sahip/DJ), çift tık tam ekran, Boşluk tuşu oynat/duraklat. |
| v0.118 | 2026-11-02 | **Eklentiden birlikte izle** (eklenti 1.6.0, sunucu 0.15). Eklentinin video panelinde (sayfadaki düğme ve araç çubuğu penceresi) **GMID odasında birlikte izle**: yakalanan video, bulunduğu sayfa adresiyle birlikte GMID'e gider (`POST /v1/room`), GMID içinde olduğun odaya ekler (oda yoksa izleme odası açar) ve Birlikte izle'yi açar. Odadaki herkesin GMID'i videoyu o sayfa adresiyle (`--referer`) açar. Görüntülü öğe sınırı 2,5 GB (uzun videolar). Ayrıca sunucuda ekran/sekme paylaşımı altyapısı (`POST /api/oda/{id}/yayin`, canlı bağlantıda `yayin-sinyal` iletimi); arayüzü sonraki adımda. |
| v0.119 | 2026-11-02 | Birlikte izle hızı: hazırlanan video artık belleğe okunup aktarılmıyor, oynatıcı doğrudan geçici dosyadan açıyor (`social_stream_file`; büyük videolarda büyük fark). İndirme sürerken yüzde gösterilir (`oda-hazirlik` olayı): izleme ekranında ilerleme çubuğu ve açıklama, oda panelinde ve alt çubukta "Hazırlanıyor · %37". |
| v0.120 | 2026-11-02 | Birlikte izle: video inerken izlenir. GMID videoyu (720p H.264+AAC) ffmpeg ile parçalı MP4 olarak geçici dosyaya yazar (`akis.rs`: `oda_akis_baslat/durum/oku`), oynatıcı inen kısmı MediaSource ile ekler (`akis.ts`). İnmemiş yere sarılırsa inen kısmın sonuna döner; ilerleme çubuğunda inen kısım açık renkle görünür. İndirme bitince oynatıcı tam dosyaya geçer (her yere sarılabilir). Olmayan biçimlerde eski yol: önce tamamı iner. |
| v0.121 | 2026-11-02 | Birlikte izle siyah ekran düzeltmesi: videonun türü artık tahmin edilmiyor, inen dosyanın başından okunuyor (sesi olmayan ya da farklı biçimli videolarda oynatıcı siyah kalıyordu). Akış 40 sn içinde görüntü vermezse ya da oynatıcı çözemezse kendiliğinden "önce indir" yoluna geçer; bırakılan videonun indirmesi durdurulur (`oda_akis_birak`). Geçici klasör: en çok 2 video/şarkı (üçüncüsü açılınca en eskisi silinir), 1 günden eskiler her durumda silinir. Yan menüde "Sürüm 148" gibi derleme numarası. |
| v0.122 | 2026-11-02 | Birlikte izle donma düzeltmesi: odanın saati video hazırlanırken de işlediği için oynatıcı açılınca ileri (ör. 29. sn) atılıyor, inmemiş kısmın ucunda sürekli takılıyordu. Artık yeni açılan videoyu yöneten kişi odayı baştan başlatır; hedef saniye henüz inmediyse oraya atlanmaz, inen kısımdan oynamaya devam edilir. |
| v0.123 | 2026-11-02 | **Birlikte izle kaldırıldı** (kullanıcı kararı): Sosyal'deki sekme ve izleme salonu, inerken izleme (akış), eklentinin "GMID odasında birlikte izle" düğmesi (eklenti 1.6.1) ve köprüdeki `/v1/room` yolu çıkarıldı. Müzik dinleme odaları aynen duruyor; geçici klasör kuralı (en çok 2, 1 günden eskiler silinir) onlar için geçerli. |
| v0.124 | 2026-11-26 | **Performans düzeltmesi:** Oyun İçi Panel açılışta gizli hazırlanıyordu ve gizliyken de ölçüm yapıyordu: saniyede bir FPS/işlemci/ekran kartı (FPS için PresentMon bütün programların karelerini izleyip diske yazıyordu), 2 sn'de bir medya oturumu, 3 sn'de bir uygulama sesleri. Program açık kaldıkça bilgisayarı yoruyordu (işlemci, disk, Windows ses hizmeti). Artık ölçümler yalnız panel ekrandayken çalışır; `panel_perf` panel gizliyse ölçmez ve PresentMon'u durdurur. |
| v0.125 | 2026-11-26 | Medya oturumu sorgusu hafifletildi: Windows'un medya oturumu yöneticisi her sorguda yeniden istenmiyor, bir kez alınıp saklanıyor; şarkı kapağı yalnız şarkı değişince okunuyor (Windows "Now Playing" hizmetini yormasın). |
| v0.126 | 2026-11-26 | Eklenti 1.6.2 hafifletildi: video sığmayacak kadar küçük çerçevelerde (reklam kutuları) çalışmaz; video taraması 2 sn yerine 5 sn'de bir ve sayfa değişince en çok 0,5 sn'de bir, arkadaki sekmede hiç; gizli yayın listesi arayan dinleyici JSON/sayfa/betik/yazı tipi gibi yayın listesi olamayacak yanıtları kopyalayıp okumaz. |
| v0.127 | 2026-12-06 | Çalma listesi indirmeleri: listedeki bir video açılamazsa (kaldırılmış, ülkede engelli, yaş sınırlı…) aynı şarkının başka bir yüklemesi YouTube'da aranıp indirilir (`ytsearch1:Başlık Sanatçı`; dosya adı listedeki başlık kalır). YouTube kısa süreli engel koyarsa (bot doğrulaması, 429, "try again later") 1/2/5/10/15 dk beklenip yeniden denenir ve bu sırada yeni indirme başlatılmaz. |
| v0.128 | 2026-12-14 | İndirici: "Hatalıları tekrar dene" düğmesi. **Klip kaydı** (Kliplerim'in üstü): Windows masaüstü kopyalaması (ffmpeg `ddagrab`, oyuna bir şey sokulmaz) + ekran kartı sıkıştırıcısı (NVENC → AMF → Quick Sync, görüntü karttan çıkmaz; dizüstü için bellek üzerinden; en son işlemci, ≤60 FPS). Kayıt `Tekrar\` klasöründe 10 sn'lik MPEG-TS parçalardan halka; Ctrl+Alt+K son 30 sn–10 dk'yı yeniden sıkıştırmadan MP4'e birleştirir (`Videolar\GMID\<oyun>`). Süre / FPS (≤240) / kalite / ekran ayarı, "oyun açılınca başlasın". Ses sonraki fazda. |
| v0.129 | 2026-12-14 | Klip kaydı düzeltmesi: "Başlat" kilidi kendi içinde ikinci kez isteyip donuyordu (`match self.lock().enc` kilidi eşleşme boyunca tutuyordu); Kliplerim durum sorunca uygulama da donuyordu. Durum sorgusu artık ana iş parçacığında değil; deneme kaydı zaman aşımı 8 sn. |
| v0.130 | 2026-12-14 | Klip kaydı sesi (Faz 3): üç kaynak ayrı ayrı WASAPI ile okunup ffmpeg'e adlı borularla (48 kHz stereo s16, saate göre; ses yoksa sessizlik) akar. Masaüstü = süreç geri döngüsü "Discord ağacı hariç", Discord = "yalnız Discord ağacı" (Windows 11 / 20348+; yoksa masaüstü tüm sesi alır, Discord izi sessiz). Discord sonradan açılırsa 3 sn içinde yeniden bağlanır. Klipte izler: Hepsi (amix, varsayılan) · Masaüstü · Mikrofon · Discord (MP4 `handler_name`). Ayarlar: masaüstü sesi / mikrofon aç-kapa. |
| v0.131 | 2026-12-14 | Klip kaydı sesi düzeltmesi: adlı borular ffmpeg'de "Error opening input files: Invalid argument" veriyordu; ses artık yerel TCP ile akar (`tcp://127.0.0.1:<port>`, her iz için bir dinleyici, 20 sn'de bağlanmazsa vazgeçer). Sesle açılamazsa kayıt yalnız görüntüyle sürer ve kutuda belirtilir. |
| v0.132 | 2026-12-14 | Klip kaydı: asıl ses hatası `-thread_queue_size`'tı (güncel ffmpeg'de yalnız çıktı seçeneği → "Error opening input files: Invalid argument"); kaldırıldı, güncel yt-dlp ffmpeg ile 4 izli kayıt+birleştirme denendi. Ses açılmazsa ffmpeg hatası kutuda gösterilir. Kaydet 5 sn içinde (ve birleştirme bitiminden 5 sn) tekrar edilmez: basılı kalan tuşun Windows tekrarı ikinci klip çıkarıyordu. |
| v0.133 | 2026-12-14 | Güncelleme: GitHub API saatlik sınıra (403/429; VPN'de paylaşılan IP) takılınca `github.com/…/releases/latest` yönlendirmesinden son `build-N` okunur, indirme adresi etiketten kurulur (boyut indirmenin uzunluğundan). |
| v0.134 | 2026-12-14 | Klip kaydı: ses yazıcısı gelen sesi olduğu gibi yazar, sessizliği yalnız gerçek boşlukta (>0,2 sn) ekler (paket gecikmesinde araya sessizlik "blip" patlaması yapıyordu); "Hepsi" izine sınırlayıcı (alimiter). Discord süreci yalnız ToolHelp adlarıyla 5 sn'de bir aranır. Yazılan parçanın boyutu/saati dosyadan okunur (klasör listesi 0 gösteriyordu: son saniyeler klibe girmiyordu); `+faststart` kaldırıldı (klip anında). Oyun İçi Panel'de klip kaydı (başlat/durdur/kaydet, süre/FPS/kalite, ses). Şimdi çalan şarkıya "İndir": başlık+sanatçı YouTube'da aranıp MP3 sıraya eklenir. |
| v0.135 | 2026-12-14 | Klip kaydı MOV olarak kaydedilir (DaVinci Resolve MP4'teki çoklu ses izini tek iz okuyordu; MOV'da Hepsi/Masaüstü/Mikrofon/Discord ayrı). Kliplerim grupları en yeni klibe göre ("Diğer"/masaüstü artık hep en altta değil). Paneldeki indir simgesi ortalandı. |
| v0.136 | 2026-12-14 | Klip ses izlerinin hepsi açık (enabled, `-disposition default`) işaretlenir: ffmpeg yalnız ilkini açık yazıyordu (tkhd 15/14/14/14) ve Resolve kapalı izleri zaman çizelgesine koymuyordu (NVIDIA kayıtlarında iki iz de açık). |
| v0.137 | 2026-12-14 | Klip yine MP4 (NVIDIA gibi; MOV'da Resolve "Clip Attributes" yalnız Embedded Channel 1–2 gösterdi). Garanti: Masaüstü/Mikrofon/Discord izleri klibin yanında `Sesler\<klip> - <iz>.m4a` olarak da kopyalanır (yeniden sıkıştırma yok). |
| v0.138 | 2026-12-14 | Klip klasörleri NVIDIA gibi: `Videolar\GMID\<oyun>\<klip>\<klip>.mp4` + `Masaüstü.m4a`, `Mikrofon.m4a`, `Discord.m4a` (Sesler klasörü yerine). Kliplerim bu yapıyı tarar (ipucu: oyun klasörü); klip silinince klasörünün tamamı çöpe gider. |
| v0.139 | 2026-12-14 | Klip: MP4 tek ses izi (hepsi bir arada, Discord dahil); Masaüstü/Mikrofon/Discord ayrı `.m4a` dosyaları — tek geçişte (parçalar bir kez okunur), "Klip kaydediliyor…" hemen gösterilir. Tüm ekranlar seçeneği (aynı ffmpeg, her ekran ayrı halka → `<klip> - Ekran N.mp4`, açılamazsa yalnız seçili ekran). NVIDIA `p1 -tune ull`; `-progress` ile ölçülen gerçek FPS durumda gösterilir. Kontrol Odası → Klip kaydı bölümü. |
| v0.140 | 2026-12-14 | Klip akıcılığı: görüntü önce `gfxcapture` (Windows.Graphics.Capture; kareler oyun çizdikçe, gerçek zaman damgalı) ile alınır, olmazsa ddagrab (zamanlayıcısı ~15 ms: 144 FPS'te kareler topaklanıyordu; durumda "eski yakalama"). Ses en çok 0,06 sn geride kalır (ffmpeg 0,1 sn'yi geçince görüntüyü bekletiyordu: sesli kayıtta takılma). |
| v0.141 | 2026-12-14 | Klip: sesli kayıtta takılma — ffmpeg bir iz 0,1 sn'den fazla geride kalınca öndekinin kaynağını bekletiyor (ses işlenmesi ~0,1 sn gecikmeli → görüntü bekliyordu). Ses girişleri `-itsoffset 0.15` ile öne alınır; kaydederken ses listesi ikinci kez `-itsoffset -0.15` ile açılır, `-ss 0` eksi kısmı atar (klipte ses görüntüyle aynı yerde; gerçek ffmpeg ile doğrulandı). |
| v0.142 | 2026-12-14 | Klip: ses açıkken klip kesik kesik — ses ve görüntü artık ayrı ffmpeg'lerde (görüntü, sessizken akıcı olan düzenin aynısı; aynı süreçte ffmpeg geride kalan ses için görüntüyü bekletiyordu, öne alma yetmedi). Hizalama: görüntünün 0. saniyesi `-progress tcp://` akışından (an − yazılan süre, en erken tahmin), sesin 0. saniyesi ilk ses bağlantısının anı (sonraki izler aradaki süre kadar sessizlikle başlar); parça başlangıçları `-segment_list` csv'den; kaydederken ses `-itsoffset` ile kaydırılır, `-ss 0` öncesini atar. `replay/sync.rs`. |
| v0.143 | 2026-12-14 | Klip kaydı varsayılan açık (`enabled`, uygulama açılınca başlar; "Sadece oyunda" seçilebilir; başlatılamazsa 2 dk sonra yeniden dener). FPS "Otomatik" (0, varsayılan): her ekran kendi Hz'inde (EnumDisplayMonitors + EnumDisplaySettings, gfxcapture sırası); seçilen FPS ekranın Hz'ini geçmez (60 Hz ekranı 144'te almak tekrar karelerle takılıyordu). Sesli komut "Kaset getirdim": Vosk (libvosk çalışırken yüklenir, `<veri>\\Vosk`; küçük Türkçe model ilk seferde iner), kelimeler modelde varsa yalnız bu cümleyi arayan dilbilgisi + kelime güveni ≥0,7, yoksa serbest tanımada kök araması; mikrofon 48k stereo → 16k mono; model yolu kısa (8.3) yol. Ayarlar yalnız Kontrol Odası → Klip kaydı (Kliplerim'den kaldırıldı), Medal tarzı yeni tasarım; Klasörü aç. |
| v0.144 | Sesli klip komutu artık tam cümle: “Bana haset getir, sana kaset getirdim”. Dilbilgisi modunda kelimelerin ortalama güveni ≥0,7; serbest modda “kaset”+“getir” kökleri ile “haset/sana/bana”dan biri gerekir (yalnız “kaset getirdim” yetmez). |
| v0.145 | Sesli komut bölümünde “Son duyduğum: …” gösterilir (tanınan metin, eşleşirse “klip alındı”); günlüğe her sonuç yazılır. Tetiklenmeme sorununu teşhis için. |
| v0.146 | Sesli komut her aşamada durum yazar (hazırlanıyor / indiriliyor % veya MB / model yükleniyor / dinliyor); iş parçacığı çökerse hata ekranda görünür ve 10 dk sonra yeniden dener. Kayıt kapalıysa veya başlatılıyorsa kartta ayrıca söylenir. |
| v0.147 | Vosk modeli bulunamıyordu (“Modelde beklenen dosyalar yok”): small-tr-0.3 eski düzende (kökte final.mdl, am/ yok). Model artık `am/final.mdl` ya da kökte `final.mdl` ile tanınır; arşiv 3 seviyeye kadar aranır. |
| v0.148 | Yeni yan menü: üst sekmeler kalktı; çok ekranlı girişlerin alt bölümleri kendi ikonlarıyla menüde, girişin altında açılır. Kenardaki ok düğmesiyle menü daralır (yalnız ikonlar; açık girişin alt ikonları altında kalır); daralmışken üzerine gelince ad, sabit konumlu kâğıt şeritte açılır (tıklama alanı kaymaz). Seçim hatırlanır, 1100 px altında kendiliğinden daralır; `--side-w` buna göre değişir. Yeni **Araçlar** girişi: Bağlantı Testi, Format, Kaldırıcı (Sunucular tek ekran). Sayfa geçişi menüdeki yöne göre yumuşak kayar. |
| v0.149 | Sesle yazma oyunu dondurmasın: Whisper ve toparlayıcı sunucuları düşük öncelikte (BELOW_NORMAL) ve çekirdeklerin yarısıyla (en çok 6) çalışır; klavye kancası iş parçacığı en yüksek öncelikte (geç kalırsa Windows bütün klavyeyi bekletiyordu). Oyun açıkken dil modeli toparlaması ve yapıştırılan alanın UI Automation ile izlenmesi atlanır. |
| v0.150 | Oynatıcı yenilendi: oynat/duraklat ikonu şekil değiştirerek geçer (PlayIcon, CSS `d` geçişi); Boşluk basılı tutulunca 2× hız (bırakınca eski hız, kısa basış oynat/duraklat; K hep anında); videoya çift tık kenarlarda ±10 sn (dalga efekti), ortada tam ekran; 3 sn duraklatılınca üstte başlık bilgisi; her videonun ilk oynatılışında sağ üstte kısa "GMID" imzası; ilerleme çubuğunda elmas tutamak. Tam ekran: giriş/çıkışta görüntü yumuşakça büyür/oturur (`scale` animasyonu), kontroller aşağı kayarak gizlenir (1,8 sn hareketsizlik; fare pencereden çıkınca 0,1 sn), görüntü alanı geçişle büyür. Yeni **Kırp** düğmesi (C): videoyu duraklatıp kırpma penceresini açar (`downloadAsClip` Media ile ortak). Discord'a sığdır: tek tık artık çözünürlüğü zorla korumaz, bloklanmayan en yüksek çözünürlüğü seçer (KEEP_FLOOR 0,5→0,8); kodlama: önce kare hızı sonra lanczos küçültme, bit azsa hafif gürültü temizliği (hqdn3d), anahtar kare 10 sn, kısa kliplerde daha yavaş/net ön ayar (SVT-AV1 5/6/8, x264 slow/medium), düşük bit hızında ses 64k. |
| v0.151 | Tarayıcı eklentisi 1.6.3: videonun sağ üstündeki "GMID ile indir" düğmesi video oynarken fare durunca 1,2 sn'de kaybolur, oynatma başlayınca hemen gizlenir, tam ekranda hiç çıkmaz (duraklatılmış videoda eskisi gibi kalır). |
| v0.152 | Sesle yazma "Hazırlanıyor"da kalmasın: Whisper sunucusu yine normal öncelikte ve en çok 8 iş parçacığıyla açılır (düşük öncelikte, işlemci doluyken açılışı dakikalarca sürüyordu); toparlayıcı düşük öncelikte kalır. Oynatıcı: yazılar paneli videoda kapalı gelir (müzikte açık; ayrı hatırlanır), alt çubukta **Yazılar** düğmesi ve T kısayolu; videoya tek tık 230 ms bekletilir, çift tıkta (±10 sn / tam ekran) video bir an durmaz. Medya ikiye ayrıldı: menüde **Müzikler** (`media`) ve **Videolar** (`mvideos`), sayfa içindeki Müzik/Videolar seçicisi kalktı. |
| v0.153 | Sesle yazma "Hazırlanıyor"da kalmaz: dikte ekran kartının ilk hazırlığını (CUDA çekirdek derlemesi, oyun ekran kartı belleğini doldurmuşken açılış) beklemez. Ekran kartı sunucusu diktede 20 sn'de açılmazsa işlemciye geçilir ve 10 dk işlemcide kalınır (önceden yavaş açılış hata sayılmıyor, her dikte 240 sn bekliyordu). Ana sunucu o an hazırlanıyorsa dikte en çok 12 sn bekler, sonra işlemcideki **yedek sunucuyla** yazar (ana sunucu bir dikte yazınca yedek kapanır). Uzun hazırlık (240 sn + ısınma) yalnız açılıştaki arka plan hazırlığında, "Hazırla" düğmesinde ve ders kaydında; tuşa basınca başlayan hazırlık beklemez. Sunucu başlatma `spawn_whisper`e ayrıldı; işlemci sunucusunun günlüğü ayrı dosyada. Medya menüsünde Videolar üstte. |
| v0.154 | Arkadaşlar düğmesi (sağ alt) kapalıyken yalnız ikon (çevrim içi varsa yeşil nokta, okunmamış rozeti kalır); üzerine gelince ya da liste açıkken "Arkadaşlar · N" yumuşakça açılır. Ses & Mikrofon ekranı Kontrol Odası → Ses & Mikrofon sekmesine gömüldü (dar alanda kartlar taşmaz); menüdeki giriş kalktı, Ses Paneli tek giriş; eski `audio` adresleri `settings/ses`e gider. DNS seçici Bağlantı Testi'nden yeni **İnternet & DNS** sekmesine taşındı (`DnsCard`). |
| v0.155 | Arkadaşlar düğmesi ve sohbet pencereleri oynatıcı açıkken (video izlerken, tam ekranda) gizlenir; oynatıcı küçültülünce geri gelir. Yol haritasına Faz 13 (ses değiştirici planı) eklendi. |
| v0.156 | Discord'a sığdır: netlik tercihinde 720p'nin altına inilmez; çözünürlük korunurken kare hızı önce 30'a, sonra 24'e düşer; o da yetmezse 720p/24 (biraz bloklanır ama okunur). Uzun kliplerde (ör. 5 dk) asıl çözüm kırpmak. |
| v0.157 | Fırsatlar: veren site (Fanatical, IndieGala…) ile oyunun açıldığı platform ayrıldı; kartlar mağaza rengine bürünür, rozet veren siteyi, düğme platform logosunu gösterir. Sıra: Yakında ücretsiz → İstek listende indirimde → Şu an ücretsiz; yeniler üstte, altında "Önceki fırsatlar" ayırıcısı. Kliplerim: ikonlu, kayan göstergeli sekmeler; kartta üzerine gelince oynat dairesi. |
| v0.158 | Üzerine gelme önizlemesi (Kliplerim ve Medya › Videolar): YouTube gibi kısa gecikmeyle sessiz oynar; kapak video başlayana dek kalır, sonra yumuşakça geçer; altta ilerleme çizgisi; uzun videolarda giriş atlanır; oynat düğmesi önizlemeyi kapatmaz. Oynatıcı oranları kendi genişliğine göre: daraldıkça düğme yazıları simgeye döner, alt çubuk iki (çok dar ekranda üç) satıra iner. |
| v0.159 | Sesli hesap makinesi: sesle yazmada "hesapla …" ile başlayan söz yazılmaz, hesaplanır; sonuç sağ alttaki bildirimde ("20 + 20 =" / "40"). Sözle ya da rakamla sayılar (iki bin beş yüz, 1.250, 3 virgül 5), artı/eksi/çarpı/bölü, sonda fiil ("120'yi 4'e böl"), yüzde ("250'nin yüzde 18'i"), kare/karekök, parantez. Geri kalan tam bir işlem değilse normal yazı gibi yapıştırılır. |
| v0.160 | Tuşsuz hesap makinesi (Sesle yazma › "Tuşsuz hesap makinesi", varsayılan kapalı): "Bana haset getir…" klip komutunun dinleyicisi (Vosk, bilgisayarda) "hesapla" ve sayı/işlem sözcüklerini de tanır; "hesapla yirmi artı yirmi" → sağ altta sonuç. Klip kaydı kapalıyken de çalışır. "hesapla" en az %75 güvenle duyulmalı, ardındaki söz tam işlem olmalı; "hesapla" deyip duraksayınca 6 sn içindeki söz işlem sayılır. Ekli sayılar ("kırkı dörde böl") ayrı sayı. |
| v0.161 | Kliplerim › Sıkıştır (kartta küçültme simgesi): boyut sınırı olmadan, görüntü gözle fark edilmeyecek kalitede AV1 (SVT, CRF 28, tune=0; 10 dk üstünde daha hızlı ön ayar) ile yeniden kodlanır; çözünürlük, kare hızı ve bütün ses kanalları (yeniden kodlanmadan) aynen kalır. Kopya klibin yanına "(sıkıştırılmış)" adıyla; orijinal silinmez. Kazanç %15'ten azsa kopya atılır. |
| v0.162 | Ctrl + Alt ile söylenen "hesapla …" artık hesaplanmaz, her zamanki gibi yazılır (yapay zekâya "şunları hesapla" diye yazarken araya girmesin). Hesap makinesi yalnız tuşsuz dinleyicide. |
| v0.163 | Çizim tahtası: ayrı çerçevesiz pencere (sol üstte GMID logosu, sağ üstte tam ekran ve kapat; ortada beyaz tuval). Kalem, ok, kutu, daire, yazı, silgi; 6 renk, 3 kalınlık; Ctrl+Z/Y, Delete temizler, Ctrl+C PNG'yi panoya koyar (Discord'da Ctrl+V). Sesle yazma › "Sesli çizim tahtası" açıkken tuşsuz dinleyici "çizim tahtası" deyince açar. Dikte ekran kartında artık ışın aramasıyla (5 aday): yakın ama yanlış ekleri azaltır. |
| v0.164 | Çizim tahtası: arka plan seçilir (gece mavisi varsayılan, gri, açık; hatırlanır), beyaz kalem eklendi; Ctrl+C ile kopyalanan resmin ortasında silik (%10) GMID logosu (yalnız altın çizgiler, gri zemini yok). Tuşsuz hesap: küçük model (Vosk) artık yalnız "hesapla"yı yakalar; ardından söylenen kısım son 20 sn'lik sesten geri sarılıp sesle yazmanın Whisper'ına gider (hızlı konuşmayı da anlar), Whisper yoksa küçük modelin duyduğu kullanılır. Anlaşılmazsa sağ altta "Anlaşılmadı: …" çıkar. "hesapla" deyip 8 sn içinde de söylenebilir. |
| v0.165 | Kütüphane: aynı oyun bir kez. Aynı Steam kimliği ya da aynı ad (harf/rakam) taşıyan kopyalar açılışta, taramadan sonra ve oyun bilgisi gelince birleşir: süreler, klipler ve puanlar Steam kartına (yoksa en eski karta) taşınır, exe'ler birleşir. Elle ya da otomatik eklenen oyun aynı adla varsa yeni kart açılmaz. GMID'in kendi bulduğu oyunlarda "Elle eklendi" yerine "Otomatik eklendi". |
| v0.166 | Futbol: gün şeridinde yalnız maçlı günler (yatay kayar, hafta değişince kayarak gelir); oklarla maçsız haftalar (milli ara) kendiliğinden atlanır (en çok 6); komşu haftalar arka planda önceden alınır. Maç listesinde en yeni maç üstte (günler ve her ligdeki maçlar yeniden eskiye; Süper Lig'de lig ve kupa maçları karışık geliyordu). Yeni Transferler sekmesi (ESPN): oyuncu, eski → yeni takım (logolu), bedel / kiralık / bonservissiz; arama ve türe göre süzgeç; ay ay. Bu yılın listesi boşsa geçen yılınki gösterilir. |
| v0.167 | 2026-12-19 | Sesli hesap makinesi: Whisper ipucundaki örnek işlemler kaldırıldı (belirsiz seste "100 bölü 100"ü örnekteki "100 + 100" olarak yazıyordu); doğal cümleler: "100 sayısının %20'si kaçtır", "yüzde 20 fazlası / indirimlisi", "100 artı yüzde 20" (=120), "kaçtır/nedir/olur" gibi dolgu sözcükleri, "bölünürse/çarparsak" gibi fiiller. Sesle yazma GMID penceresinde: sayfa yazıyı koyup koyamadığını bildirir; koyamazsa ya da 700 ms içinde yanıt vermezse yazı Ctrl+V ile yapıştırılır, sebep günlüğe yazılır |
| v0.168 | 2026-12-19 | Kırpma ekranı (Kliplerim ve oynatıcıdaki Kırp) yeniden: tarayıcının kendi oynatıcı denetimleri kaldırıldı; film şeridi (gizli ikinci videodan eşit aralıklı kareler, tuvale), seçim dışı karartılır, iki altın tutamak + seçimi ortasından tutup kaydırma, oynatma çizgisi. Oynat hep seçimin içinde: oynatma çizgisi seçimin dışında ya da sonundaysa başlangıçtan başlar, sonda durup başa döner (Döngü açıksa yeniden oynar; kare kare denetim, bitiş taşmaz). Kısayollar: Boşluk/K oynat, I/O başlangıç/bitiş, ←/→ 1 sn (Shift 5, Alt tek kare), L döngü; videoya tıklamak oynat/duraklat |
| v0.169 | 2026-12-19 | Eklenti 1.7.0 — anlık altyazı çevirisi: YouTube'da oynatıcının indirdiği altyazı (sniff.js `/api/timedtext` yanıtını okur) önce YouTube'un kendi çevirisiyle (aynı istek + `tlang=tr`) alınır, olmazsa satırlar öbeklenip (otomatik altyazı parçaları cümleye yakın birleşir) Google Çeviri ile arka planda çevrilir (gtx, yedek clients5; önbellekli). yt-cc.js (sayfa dünyası) çeviri açıkken altyazı izini açar (elle yazılmış, önce İngilizce; yoksa otomatik); Türkçe videoya dokunulmaz, reklam sırasında gizli, YouTube'un kendi altyazısı şerit varken gizlenir. Diğer siteler: `<track>` altyazısı gizli moda alınıp her satır çevrilir. Şerit: videonun altında tam genişlik ince koyu bant, kalın beyaz yazı, altın "TR" etiketi, en çok 2 satır, boyut video genişliğine göre, denetimler görünürken yukarı kalkar, tam ekranda da; ✕ o videoda gizler. Eklenti penceresinde "Altyazıyı Türkçeye çevir" anahtarı (varsayılan açık) |
| v0.170 | 2026-12-19 | Eklenti 1.7.1 — çeviri şeridi zeminsiz (kalın yazı, ince koyu kontur + gölge; "TR" etiketi kalktı); eklenti penceresinde "Yazının arkasına koyu zemin" seçeneği (zemin yalnız sözcüklerin olduğu yerde). Kararlılık: video+dil başına çeviri önbelleği (altyazıyı kapatıp açınca/sarınca yeniden istenmez, sonuç değişmez); YouTube çevirisi yoğunlukta (429/boş) 3 kez denenir; kendi çevirimizde çevrilene kadar asıl yazı görünür ve o anki yerden başlanır; aynı anda başlayan satırlar birleşir, 1,2 sn'den kısa boşlukta yazı kaybolmaz; yazı biraz büyüdü |
| v0.171 | 2026-12-19 | Anlık çeviri, sesten yazı (eklenti 1.8.0 + GMID): elle yazılmış altyazısı olmayan YouTube videosunda (yt-cc.js iz listesini bildirir) eklenti GMID'den `/v1/cc/start` ister; GMID (livecc.rs) yt-dlp ile sesin doğrudan adresini bulur (WebM/Opus önce), FFmpeg oynatma yerinin ilerisinden parça okur (ilk 8 sn, sonra 30 sn; en çok 90 sn ileri; sarınca yeni yerden), Whisper (sesle yazmanın ayarları, istek başına dil: ilk parçada otomatik, sonra bulunan dil) noktalamalı zamanlı satır verir; parça sonunda yarım kalan satır sonrakine bırakılır, müzik/sessizlik uydurmaları atılır; adres süresi dolarsa bir kez yenilenir; 20 sn sorulmazsa durur; ses adresi aranırken Whisper ısınır. Eklenti saniyede bir `/v1/cc/poll` ile yeni satırları alıp çevirir; şerit, GMID'in yazdığı aralıkta ona, henüz yazılmamış yerde YouTube altyazısı çevirisine bakar (video başında boşluk olmaz). Türkçe video algılanınca şerit gizlenir. GMID kapalı/eşleşmemişse yalnız YouTube altyazısı |
| v0.172 | 2026-12-19 | Anlık çeviri (eklenti 1.8.1): GMID'in sesten yazısı her videoda, sayfa açılır açılmaz başlar (iz listesini beklemez; altyazısız videolar da). Elle yazılmış altyazısı olan videoda YouTube'un çevirisi kullanılır (kusursuz; gösterim yine şeritte), GMID durdurulur. Otomatik altyazılı/altyazısız videoda: GMID'in yazdığı aralıkta o, ilk saniyelerde YouTube otomatik altyazısının çevirisi. Whisper'a video başlığı ipucu olarak verilir (özel adlar, terimler); şarkı sözü satırları artık atılmaz (nota işaretleri silinir) |
| v0.173 | 2026-12-19 | Anlık çeviri (eklenti 1.8.2): şerit normal altyazı yüksekliğinde (alttan ~%9, denetimler görünürken onların üstünde); YouTube'un otomatik altyazısı hiç kullanılmaz (yalnız elle yazılmış altyazının çevirisi ya da GMID'in yazdığı; otomatik iz açılmaz, kendi altyazısı gizlenir); yalnız noktalama olan satır yazılmaz. GMID: satırlar cümle sınırından yeniden bölünür (sonraki cümlenin ilk sözcüğü önceki satıra yapışmaz; süre yazı uzunluğuna göre paylaşılır), "[Müzik]", "(alkış)" gibi notlar satır içinden de silinir; anlık altyazı hızlı modelle. Sesle yazma: "En doğru" seçiliyse ekran kartında gerçekten large-v3 kullanılır (yalnız işlemcide Dengeli; işlemcideki yedek sunucu hızlı modelle). Tuşsuz hesap: "hesapla" güven eşiği 0,75 → 0,45 |
| v0.174 | 2026-12-19 | Whisper modeli her yerde kişinin seçtiği: sesle yazma, işlemcideki yedek sunucu, sesli hesap ve anlık altyazı artık "En doğru"yu arkada "Dengeli"ye çevirmez (Kasım'dan beri gizli geçiş vardı) |
| v0.175 | 2026-12-19 | Anlık çeviri (eklenti 1.8.3): GMID ile ilk bağlantı ya da yazım bir kez aksayınca o videoda bir daha denenmiyordu (YouTube otomatik altyazısı kalkınca altyazı hiç gelmiyordu): artık 6 kez artan aralıkla yeniden denenir, ardışık 5 sorgu hatasına kadar sürer; GMID'in hatası ("GMID Tool kapalı", "eşleşmemiş", yt-dlp/FFmpeg/Whisper hatası) 8 sn şeritte yazar |
| v0.176 | 2026-12-19 | Anlık çeviri: FFmpeg boruya WAV yazınca başlıktaki uzunluklar 0xFFFFFFFF kalıyordu (Whisper sesi boş okuyup hatasız boş sonuç dönebiliyordu): artık ham s16le okunup WAV başlığı GMID'de yazılır. yt-dlp çıktısı sıraya bağımlı değil (adres son "http" satırı, başlık boşsa da). Sunucunun tam adla verdiği dil ("english", "turkish") kısa koda çevrilir (Türkçe video algılaması). İlk parçanın satır/örnek sayısı günlüğe yazılır. Eklenti 1.8.4: ilk yazı gelene kadar şeritte "GMID altyazıyı hazırlıyor…" |
| v0.177 | 2026-12-19 | Anlık çeviri: YouTube, FFmpeg'in doğrudan ses adresine gitmesine 403 veriyordu: ses artık yt-dlp'nin kendi indiricisiyle geçici dosyaya iner (WebM önce, `--no-part`), dosya inerken inen kısımdan (boyut/toplam × süre, 3 sn pay) FFmpeg parça okur; parça inmediyse beklenir; iş bitince dosya silinir, yt-dlp durdurulur. Eğlence Salonu'nda yeni "Oyun Masası" (zar simgesi): Çark & Çekiliş ve Çizim Tahtası alt sekmeleri; Çizim Tahtası uygulama içinde gömülü (başlık çubuğu yok, kısayollar yalnız tahtadayken; "Ayrı pencerede aç"). Tahtadaki "Ctrl+C / Ctrl+V" ipucu daha soluk |
| v0.178 | Anlık altyazı akışla: yt-dlp sesi boruya akıtır → FFmpeg → bellekte örnekler; uzun videoda da tam inme beklenmez, diske dosya yazılmaz (eski tmp/anlik-* silinir), video değişince süreçler kapanır, işlenen baştaki ses bellekten atılır. Parçalar 8/15/30 sn, sarınca yine 8 sn ile başlar. Başlık ve süre eklentiden gelir. Eklentide çok kısa duran satır ardındakiyle birlikte gösterilir (okuma süresi ≈ harf×55 ms, en az 1,5 sn; en çok 110 harf). Eklenti 1.8.5. |
| v0.179 | İndirici, tanınmayan siteler: ayrı ses parçalı HLS'te sesin acodec'i yok diye ses biçimleri atılıyordu (video sessiz iniyor, dublaj seçeneği çıkmıyordu): artık vcodec "none" olan her biçim ses sayılır. Böyle birleşen MKV, sığıyorsa kopyalanarak MP4 yapılır (uygulamada oynasın). Generic kimliklerine ("master", "index") adresten kısa iz eklenir; dosya adı ve kapak resmi kayıttaki kimlikle yazılır (filmler birbirinin dosyasını/resmini ezmez). Eklenti: ana listenin alt listeleri (tek kalite, dublaj sesi, altyazı) ve altyazı listeleri ayrı video gibi listelenmez. Eklenti 1.8.6. |
| v0.180 | Dublaj geçişi: videoyla birleşenin dışındaki dublajlar (en çok 3) iş bitince `<video>.ses-<dil>.m4a` olarak yanına iner; oynatıcının CC menüsünde "Ses" bölümü. Seçilen dublajda görüntü sessize alınır, ses dosyası görüntüyle eşzamanlı çalar (oynat/duraklat/sar/hız; 0,3 sn kayma düzeltilir), seçim hatırlanır. Video silinince ses dosyaları da silinir. |
| v0.181 | Oyun kütüphanesi: elle eklenmiş oyun, adı farklı olsa da exe'si taramada bulunan oyunun kurulum klasöründeyse ya da exe adı aynıysa (genel adlar — launcher.exe, game.exe… — hariç) o oyunla birleşir; taramada da "Kütüphanede" görünür. Var olan çiftler açılışta kendiliğinden birleşir. |
| v0.182 | Film & Dizi: filtre paneline "Oyuncu" bölümü (arşivde en çok geçenler + oyuncu arama kutusu); detayda yönetmen ve oyuncu adları tıklanır → arşivdeki diğer yapımları süzülür. Oyuncular eklerken Wikidata'dan kendiliğinden geliyordu (8 kişi), artık hepsi görünür. |
| v0.183 | Futbol transferleri: "Tümü" seçiliyken bütün liglerin transferleri tek listede (iki izlenen lig arasındaki transfer bir kez, "Lig" sütunuyla); sekmenin üstünde hızlı lig çipleri. Liste başlık satırlı, ince çizgili, sıra sıra açık/koyu zeminli tabloya döndü. |
| v0.184 | Dublajlar artık aynı indirmede gelir (`--audio-multistreams`, görüntü + ana ses + diğer sesler): ayrı indirme, sitenin çerezleri silindikten sonra yapıldığı için çerez isteyen sitelerde inmiyordu. İş bitince FFmpeg ilk sesi dosyada bırakır, diğerlerini kopyalayarak `<video>.ses-<dil>.m4a` yapar (MKV→MP4 ile aynı adımda). Site tek ses verdiyse eski yol yedek. Oynatıcı CC menüsü açılınca dublajlara yeniden bakar. Eklenti: "Extension context invalidated" (eklenti yenilenince eski sekme) yerine "sayfayı yenile (F5)" der, yeniden denemez. Eklenti 1.8.7. |
| v0.185 | YouTube altyazı çevirisi kapalı başlar: YouTube'un CC düğmesi (ya da C tuşu) basılıyken çalışır, kapatınca durur. Altyazısı hiç olmayan videoda CC düğmesi basılı kalmaz; tıklama yine de GMID altyazısını açıp kapatır. CC açıkken otomatik altyazı seçiliyse ve elle yazılmış varsa ona geçilir. Oynatıcı: inmeyen dublaj CC menüsünde "· inmedi" diye görünür; günlükte dosyadaki ses sayısı yazılır. Eklenti 1.8.8. |
| v0.186 | Eklenti: seçince çevir (`secim.js`, tüm sayfalar): yazı seçilince seçimin sonunda küçük altın GMID noktası; üstüne gelince (ya da tıklayınca) Türkçesi koyu bir kutuda. Yazı alanlarında çıkmaz; Esc, başka yere tıklama ya da seçimi kaldırma gizler. Çeviri altyazıyla aynı yoldan (önbellekli Google Çeviri). Eklenti penceresinde "Seçince çevir" anahtarı. Eklenti 1.8.9. |
| v0.187 | Video oynatıcı sade: videoda sıra listesi (Liste görünümü), Sahne/Liste seçici, Karaoke ve "Yazıları göster" üst düğmeleri yok; alt çubuktaki başlık/kapak tekrarı kalktı, denetimler tek satır. "Dışarıda aç" simgeye döndü. Önceki/sonraki düğmeleri sırayı izlemeye devam eder; müzikte her şey eskisi gibi. |
| v0.188 | Seçince çevir noktası 16px şeffaf çizgi GMID logosu, seçimin sağ üstünde (eklenti 1.9.0). Dosyası silinmiş videolar liste yüklenirken kendiliğinden kaldırılır; pencereye dönünce liste yenilenir. Mini oynatıcı yüksekliği ölçülüp (--mini-h) sayfa alt boşluğu, arkadaş paneli, oda paneli, birlikte çubuğu ve video önizlemesi buna göre konumlanır: alttaki içerik artık oynatıcının altında kalmaz. |
| v0.189 | **Dönüştürücü** (Araçlar → Dönüştürücü): sürükle bırak ya da dosya seç; video (MP4, MKV, WEBM, MOV, AVI, GIF), ses (MP3, M4A, WAV, FLAC, OGG, OPUS), görsel (PNG, JPG, WEBP, BMP, ICO, TIFF). Hepsini tek tıkla aynı biçime çevirme, dosya başına hedef seçimi, kalite (Yüksek/Dengeli/Küçük dosya) ve video boyutu. FFmpeg sırayla çalışır, ilerleme yüzdesi, iptal, klasörde göster. Biçim uygunsa yeniden kodlamadan kap değiştirilir (arayüzde "yeniden kodlamadan" yazar). Çıktı kaynağın yanına; ad doluysa (1) eklenir. Yol haritasına otomatik sticker / kesilmiş gif eklendi. |
| v0.190 | **Fotoğraf** (Araçlar → Fotoğraf): Düzenle ve Kolaj sekmeleri. Düzenleyici: kırp (oranlar), döndür, aynala, düzleştir; 13 ışık/renk ayarı; 21 filtre (küçük önizlemeli, yoğunluk); yazı (6 yazı tipi, kenar çizgisi, arka kutu, döndür/büyüt tutamacı), meme yazısı, 40 emoji; fırça, ok, çizgi, kutu, daire; mozaik/bulanık gizleme fırçası; kenarlık ve köşe yuvarlaklığı; hazır boyutlar (Discord profil/afiş/simge/emoji 256 KB, Instagram, YouTube, X, arka plan), PNG/JPG/WEBP, uzun kenar seçimi; geri al/ileri al, önce/sonra, panoya kopyala, Ctrl+V. Kolaj: 2–9 fotoğraf, 38 şablon, 6 oran, sürükle bırak, kutuda kaydır/tekerlekle yakınlaştır, kutular arası yer değiştir, boşluk/köşe/arka plan (renk ya da bulanık), 1080–3240 px kayıt, düzenleyicide aç. HEIC/TIFF gibi biçimler FFmpeg ile açılır. |
| v0.191 | Kolaj'da Ctrl+V: panodaki resim (ekran görüntüsü) seçili boş kutuya, yoksa ilk boş kutuya girer; kutular doluysa seçili kutudakini değiştirir (eskisi aşağıda bekler). Boş kutuya tek tıklama artık kutuyu seçer (üstte "Ctrl+V ile yapıştır · Fotoğraf seç"), ikinci tıklama dosya seçtirir. |
| v0.192 | Kolaj arka planı: renk, bulanık (ilk fotoğraf) ya da kendi seçtiğin fotoğraf (isteğe bağlı bulanıklaştır, değiştir, kaldır). Fotoğraf seçilince boşluk 4'ün altındaysa görünsün diye 6'ya çıkarılır. |
| v0.193 | Kolaj: fotoğrafın üstündeki Değiştir/Çıkar çubuğu boş yere (kutular arası boşluk, kolajın dışı) tıklayınca ya da Esc ile kapanır. |
| v0.194 | Sticker yapıcı: Fotoğraf ekranına "Sticker" sekmesi. onnxruntime-web uygulamaya gömülü (kurulum ~7 MB büyür), rembg modelleri (silueta 320 px / isnet-general-use 1024 px) Araclar/sticker altına sha256 denetimiyle ilk kullanımda iner. WebGPU varsa o, yoksa wasm (işlemci; Hızlı ~5 sn, Kaliteli ~13 sn). Tıklayarak seçme yerine kutu seçimi (ayrı SAM modeli indirilmesin diye). Video: ffmpeg ile kareler → her kare ayrı kesilir → ortak kutu → gif/webp/webm (şeffaf), boyut sınırına göre kalite düşürme döngüsü. CSP: script-src wasm-unsafe-eval, connect-src self. |
| v0.195 | Anlık altyazı kararlılığı (eklenti 1.9.1): (1) 20 sn sorulmayan oturum duruyordu ama poll eski yazıyı vermeye devam ettiği için eklenti yeniden başlatmıyor, altyazı o videoda tamamen kesiliyordu; artık durmuş oturum "gone" döner, eklenti sessizce yeniden başlatır (deneme sayılmaz), bekleme 45 sn. (2) Yeniden başlarken eldeki satırlar korunur, üst üste binen eskiler atılır. (3) Reklam sırasında reklamın zamanı değil videonun son yeri gönderilir. (4) 90 karakterden uzun satır, süresi içinde cümle/virgül sınırından parça parça gösterilir; şerit 3 satıra kadar. (5) GMID oynatma yerine yetişemediyse şerit boş kalmaz: "GMID altyazıyı hazırlıyor…". |
| v0.196 | Sticker: kutu çizilince hemen kesilmez, "Kutudakini kes / Vazgeç" sorulur (yeniden çizilebilir). Kesim sırasında "Durdur". Model hiçbir yerden emin değilse (en yüksek değer < 0,3: bulanık ya da kareye sığmayan nesne) çıktı yayılmaz, maske boş kalır; videoda o kareler animasyondan çıkarılır ve kaç kare olduğu söylenir (eskiden benekli çöp kareler çıkıyordu). sticker_put ilk karede eski o*.png kalıntılarını siler. BiRefNet denendi: işlemcide wasm bellek sınırına takılıyor, eklenmedi. |
| v0.197 | Anlık altyazı: ses hazırlanırken (yt-dlp açılışı birkaç sn) video ilerlediği için yazı videonun başından değil o anki yerden başlıyordu; artık altyazının açıldığı yerden (ilk 5 sn ise 0) başlanır, izleyici 20 sn'den fazla ileri sarmadıysa. Geri sarınca boşluk yalnız bir sonraki yazılmış yere kadar doldurulur (eskiden 8 sn'lik parça yazılmış yerin üstünden geçiyordu); 1,5 sn'den kısa boşluk işlenmiş sayılır. Yazılmış yerler bellekten gösterilir. |
| v0.198 | Anlık altyazı (eklenti 1.9.2): yaş sınırlı videolar için cc-start'a yalnız youtube.com çerezleri eklenir, yt-dlp --cookies ile (dosya oturum bitince silinir; kalıntılar açılışta temizlenir). Hata vermiş oturum yeniden denenince gerçekten yeniden başlar (eskiden aynı hatalı oturum dönüyordu). 45 sn hiç ses akmazsa sonsuz "hazırlanıyor" yerine hata. yt-dlp hataları anlaşılır Türkçe (yaş sınırı, bot denetimi, kullanılamayan video). 6 denemeden sonra neden şeritte 20 sn kalır. tidy_line sözcük içindeki yıldızı korur ("f***", "sh*t" düşmüyordu: küfürler kayboluyordu). |
| v0.199 | Anlık altyazı (eklenti 1.9.3): v0.195'teki üst üste binme temizliği, önceki parçanın yeni parçaya birkaç yüz ms taşan son satırını da siliyordu (şarkılarda parça aralarında yazı kayboluyordu). Artık yalnız yeni aralığın içinde başlayan eski satırlar atılır. |
| v0.200 | Sticker: "Arka plan: Sil / Kalsın · kare / Kalsın · yuvarlak" (WhatsApp gibi; bulanık videoda kesim yerine görüntü yuvarlak köşeli kare ya da daire olarak, model gerekmez; kutu kırpma için). Video bölümü yeniden: "Videonun hangi kısmı" (0:03 – 0:09 · 6 sn), "Nereden başlasın", "Kaç saniye sürsün" (en çok kalan süre/10 sn), "Akıcılık: Az/Orta/Çok"; ayar değişince kareler 0,7 sn sonra kendiliğinden yeniden alınır (eskiden "Bu aralığı al"a basılmazsa süre uygulanmıyor, kısa kalıyordu). Kayıt ve önizleme karelerin alındığı hızla oynar. Varsayılan süre 6 sn. Altyazı (eklenti 1.10.0): iki dil — üstte asıl dil (%84 boy, #cfd9e6), altta Türkçe beyaz; eklenti penceresinde "Asıl dili de göster" (varsayılan açık). YouTube çevirisinde asıl satırlar zaman ortasına göre eşlenir; uzun satır bölmesi iki dilde aynı oranla yapılır. |
| v0.201 | Belge Dönüştürücü (Araçlar → Belge, yeni oda): sürükle/seç, her dosyaya hedef seçimi, iş kuyruğu (tek işçi, belge-progress). PDF motoru pdfium (chromium/8179, ~4 MB, ilk PDF işinde otomatik iner, SHA-256 denetimli, Araclar/pdfium). PDF→Excel: satırlar y-merkezine, sütunlar çok hücreli satırlardaki boşluklara göre; ondalık virgül algısı, tutarlar sayı, ilk satır kalın, tek sekme ya da sayfa başına sekme; 8 karakterden az yazılı sayfa Windows.Media.Ocr ile (200 dpi) okunur. PDF→Word: Word COM SaveAs2 → LibreOffice writer_pdf_import → yoksa düz yazıdan docx (açıkça yazar). Word/Excel/PowerPoint→PDF: Office COM (PowerShell, yollar env ile, 240 sn zaman aşımı) ya da LibreOffice headless (ayrı profil); ikisi de yoksa hata mesajı, hiçbir şey kurulmaz. PDF→PNG/JPG (150/300 dpi)/TXT, resim→PDF (A4 ya da resim boyu, JPEG doğrudan), birleştir (liste sırası), böl, sayfa al/sil (1-3, 5, 8-), döndür 90/180/270. Excel↔CSV (; + BOM; okurken ayırıcı ve cp1254 algısı). Word↔ODT/MD/HTML/TXT pandoc 3.6.4 (~38 MB, yalnız onayla iner). Çıktı kaynağın yanına, ad çakışırsa (1). |
| v0.202 | Belge → PDF araçları: Küçült (lopdf, harici program yok): 8 bit gri/RGB resimler (DCT ya da büyükse Flate/ASCII85/LZW; ASCII85+DCT zinciri açılır) uzun kenarı Az 2400 / Orta 1800 / Çok 1300 px olacak şekilde küçültülüp JPEG (q85/72/60) yazılır, yalnız %10+ kazanç varsa; CMYK, Indexed, maske ve Decode dizili resimlere dokunulmaz; sonra compress + prune + nesne/xref akışlarıyla kayıt; %3'ten az küçülürse dosya yazılmaz, açıklayıcı hata. Not: "1,3 MB → 225 KB (%82 küçüldü)". Şifre koy: AES-256 (V5/R6), açma ve sahip şifresi aynı, tüm izinler, 4+ karakter, iki kez yazılır. Şifreyi kaldır: doğru şifreyle açıp şifresiz kaydeder; yanlışsa "Şifre yanlış." Şifre iş bitince bellekten silinir, listede/logda yok. Şifreli PDF'ye diğer araçlar anlaşılır hata verir. pdfium ve pypdf ile doğrulandı. |
| v0.203 | Taranmış (fotoğraf) PDF: yazı katmanı olmayan sayfa (8 harften az) 300 dpi çizilip Windows metin tanımasıyla okunur. PDF → Word: sayfaların yarısı ya da fazlası taranmışsa Word/LibreOffice atlanır (onlar yalnız resim aktarır), yazı docx'e satır satır yazılır, not düşülür; azı taranmışsa Office yolu ve "N taranmış sayfa resim olarak geldi" notu. PDF → TXT de aynı. Yeni hedef "Aranabilir PDF (yazı seçilir)" (pdf → pdf, "<ad> - aranabilir.pdf"): görüntü aynı kalır, her kelime görünmez (render mode 3) metin nesnesi olarak kelime kutusuna oturtulur (yazı boyu kutu yüksekliği, yatay ölçek kutu genişliği); Verdana/Tahoma/Arial CID yazı tipi gömülür (Türkçe harfler, kopyala-yapıştır doğru); /Rotate 90/180/270 sayfalar dönüşüm matrisiyle; CropBox kökeni dikkate alınır; yazısı olan sayfalara dokunulmaz. pdf→docx artık pdfium'u da (gerekirse otomatik) kullanır. Linux'ta tesseract ile denendi: düz ve döndürülmüş sayfada yazı geri okundu, konumlar kelimelerin üstünde. |
| v0.204 | Belge → Sayfa işleri → "Sayfaları sırala…": belge_thumbs her sayfayı 180 px JPEG (data URL) çizer (en çok 600 sayfa; PDF motoru yoksa önce iner). Küçük resim ızgarası: işaretçiyle sürükle (HTML sürükle-bırak Windows'ta dosya bırakmayla çakıştığı için pointer capture + elementFromPoint; sürüklerken flip animasyonu kapalı, yoksa kayan kutu yakalanıp geri atıyordu), ‹ › ile kaydır, ✕ ile çıkar (Geri al), Ters çevir, Baştan. Rozet: yeni sıra · asıl numara. "Yeni PDF olarak kaydet" → op reorder (opts.order, 0 tabanlı) → "<ad> - sıralı.pdf"; asıl dosya değişmez. extract artık sayfaları tek FPDF_ImportPages çağrısıyla verilen sırada kopyalar (ortak yazı tipi/resim bir kez). Gerçek PDF'le sıra doğrulandı. |
| v0.205 | Kliplerim → araçlara gönderme (src/lib/handoff.ts: handOff bırakır, hedef ekran onMount'ta takeHandoff ile alır). Ekran görüntüsü: görüntüleyicide "Düzenle" (Fotoğraf düzenleyici) ve "Sticker yap"; kartta küçük Düzenle düğmesi. Klip: "Bu kareyi düzenle" (video durdurulur, video_still komutu ffmpeg ile o saniyenin karesini asıl çözünürlükte PNG olarak verir, düzenleyicide "<ad> <dk-sn>" adıyla açılır), "Sticker yap" (Sticker video modunda, başlangıç durdurulan saniye; süre en çok 6 sn, sona sığacak kadar), "Dönüştür" (Dönüştürücü'ye dosya eklenir). Sticker.openPath(path, start) eklendi. |
| v0.206 | Ses Düzenleyici (Araçlar → Ses, oda "ses"). Rust sesduz.rs: ses_load (ffmpeg → 16 bit WAV, 2 kanal, 48 kHz, en çok 20 dk; video sesi de), ses_fx (gövde WAV; asetrate+aresample ile perde, atempo zinciri ile hız; perde süreyi, hız perdeyi değiştirmez), ses_save (WAV doğrudan; MP3 libmp3lame 192k, M4A aac 192k, OGG vorbis q6; önce .gmid-part adıyla yazılır), ses_tracks (GMID klip klasöründeki Discord/Mikrofon/Masaüstü .m4a). Arayüz src/lib/audio/edit.ts: kendi WAV okuyucusu (decodeAudioData cihaz hızına çevirirdi), cut (4 ms geçiş), crop, splice, silence, gain, fade (sin²), normalize (−1 dB), reverse, peaks (256 örnek blok). Ses.svelte: canvas dalga formu (cetvel, seçim altın, çalma çizgisi), sürükle seç / kenardan uzat, tıkla konumla, tekerlek yakınlaştır, Shift+tekerlek kaydır; Web Audio ile çalma (seçimi çal, döngü), canlı 3 bant EQ (lowshelf 150 / peaking 1200 / highshelf 5000) + 6 hazır ayar, kayıtta OfflineAudioContext ile aynı zincir (tepe 0,98'e sınırlanır); geri al ~500 MB sınırlı; kısayollar Boşluk, Delete, Ctrl+Z/Y/A, Esc. Kliplerim → "Sesi düzenle" (ayrı ses dosyası varsa menü). docs/DENENECEKLER.md: kullanıcının toplu deneme listesi. |
| v0.207 | Ajanda ekleri | Notlar: Yazdır (gizli çerçevede yalnız notun yazısı, beyaz kâğıt, uygulama yazı tipi). Ctrl+Shift+G oyun notu: Masaüstüne yapıştır (kaydedip yapışkan not açar). Yapışkan not penceresi saydam; başlıkta %30–100 saydamlık kaydırıcısı, not başına bu bilgisayarda hatırlanır. |
| v0.208 | Film & Dizi filtre paneli | Onay kutusu listeleri yerine: Hepsi/Film/Dizi ve "En az puan" (Hepsi · 6+ · 7+ · 8+ · 9+, eşik: seçilen ve üstü) bölümlü düğmeler, altında kaç kayıt kaldığı; Durum, Tavsiye, Tür (birden çok), Yönetmen, Oyuncu sayılı etiketler; sonuç vermeyecek seçenekler soluk. |
| v0.209 | Ajanda üst sekmeleri | Yan menüde Ajanda alt bölümleri küçük ekranda aşağıda kalıp görünmüyordu: Ajanda ekranlarında başlığın yanında tek parça sekme çubuğu (Notlar · Ders Kaydı · Hatırlatıcılar · Sayaç), seçili sekme altın dolgu. Canlı rozetler: zamanı gelen hatırlatıcı kırmızı sayı, yaklaşan mavi sayı; çalışan kronometre/geri sayım sayısı; ders kaydı sürerken yanıp sönen kırmızı nokta (olaylarla ve 30 sn’de bir tazelenir). 1480 px altında seçili olmayanlar yalnız simge, rozet köşede. Yalnız Ajanda’da; yan menü aynen kalır. |
| v0.210 | Çark & Çekiliş yerleşimi | Simetrik düzen: liste sütunu ile sahne aynı boyda ve pencereyi doldurur (liste uzayınca kendi içinde kayar). Sahnenin üst satırı üç bölmeli: mod sekmeleri tam ortada, ses ve Büyük göster sağda; dar sahnede (konteyner sorgusu, 980 px) alt alta ve ortalı; açıklama ortalı. Çark/Eleme: çark ortada, boyu pencere yüksekliğine göre (300–560 px, Büyük göster 820 px); altında tek satır sonuç kartı, Çevir düğmesi ve seçenekler yan yana; elenenler yatay sıra. Çarkın SVG’si döndürülünce köşeleri alttaki düğmeleri örtüyordu: pointer-events kapalı (göbek düğmesi çalışır). Kura: alt sekmeler ve düğmeler ortalı, sonuç yeri boşken kesik çizgili "Kazanan burada çıkacak" kutusu. Zar & Yazı-tura kartları dikeyde ortalı. Bağlantı biçimli düğmeler (Temizle, Baştan başla) gri kutu yerine yazı. |
| v0.211 | Küçük ekran turu | 32 ekran 1366×768, 1280×720 ve 1024×640’ta otomatik (yatay taşma, sınırı aşan öğe, kesilen yazı) ve gözle tarandı. Düzeltmeler: Ajanda sekmeli başlıkta 1440 px altında Ara / Sesle yazma / indirme göstergesi yalnız simge (1240 altında indirme yazısı da), 1000 px altında her ekranda Ara simgeye döner; başlık küçülmez. Sol menü 820 px’ten kısa ekranda sıkışır (logo, oda başlıkları, satır ve alt kart aralıkları) ve seçili ekran menüde aşağıda kaldıysa kendiliğinden görünür alana kayar. Çark & Çekiliş: sağdaki sekmelerin görünmez ipucu balonu sahneyi taşırıp yatay kaydırma çubuğu açıyordu, sağa yaslı açılır. Puanlarım filtre paneli Film & Dizi ile aynı tasarım (En az puan eşiği 6+–9+, sayılı etiketler). |
| v0.212 | Altyazı çeviri dili | Eklenti 1.11.0: penceresinde "Çeviri dili" seçimi (Türkçe varsayılan; İngilizce, Almanca, Fransızca, İspanyolca, İtalyanca, Portekizce, Felemenkçe, Lehçe, Rusça, Ukraynaca, Azerbaycanca, Arapça, Farsça, Japonca, Korece, Çince), `ccLang`. Sabit "tr" yerine her yolda seçilen dil: YouTube’un kendi çevirisi (`tlang`), Google Çeviri yedeği, GMID’in sesten yazısı (Whisper’ın duyduğu dil video diliyse şerit yok), diğer sitelerin `<track>` altyazısı. Dil değişince eldeki çeviriler atılır, son altyazı ve sesten yazı yeni dille baştan alınır (sayfa yenilemeden). yt-cc.js hedef dili bilir: altyazı yalnız hedef dildeyse dokunmaz; yabancı videonun hedef dilde elle çevrilmiş altyazısı varsa onu açar ve doğrudan gösterir (`cc-direct`). Uygulama: Whisper dil adı → kısa kod eşlemesi (`lang_code`, 20 dil). Seçince çevir Türkçe kalır. |
| v0.213 | Ses değiştirici (Faz 13, yapay zekâsız): yeni `voicefx.rs` (gecikme hatlı ses perdesi kaydırıcı ~20 ms, RBJ süzgeçler, halka modülasyonu, tarak, flanger, Schroeder yankı; 10 hazır ses, testli). Ses Paneli motorunda mikrofon kabloya gitmeden işlemciden geçer; "kendimi duy" kulaklığa ayrı kuyrukla karışır. `Config.voice` + `soundpad_voice` komutu (tuşlar yalnız gerekince yeniden kaydedilir). Kısayollar Ctrl+Shift+0–9 (isteğe bağlı; Ctrl+Alt = AltGr, Türkçe klavyede #$[]{} bozardı). Ses Paneli grubu iki sekme: Ses Paneli / Ses Değiştirici (kartlar, ton, kendimi duy, gecikme tahmini). Oyun içi panelde ses seçme kartı. |
| v0.214 | Faz 6: Oyun Modu profilleri (`gamemode.profiles`: ad, oyunlar, ayrı ayarlar; `pick()` açık oyuna göre seçer, elle seçim `gamemode_set(on, profile)`; kendiliğinden açma profilin kendi `auto`'suna bağlı; durumda profil adı). Takip ettiğim oyunlar: yeni `follow.rs` (Steam GetNewsForApp, yalnız `steam_community_announcements`; BBCode/HTML temizlenmiş özet; tür: patch/drops/season/news; oyun başına son 3; açılıştan 2 dk sonra ve 4 saatte bir, yenisinde Windows bildirimi `follow.toast`). Oyunlarım grubuna "Takip" sekmesi (arama, kütüphaneden öneri, oyun kartları). |
| v0.215 | Reklam engelleyici (eklenti 1.12.0): declarativeNetRequest statik setleri `reklam_genel` (AdGuard Temel, ~78 bin kural) ve `reklam_tr` (AdGuard Türkçe); `modifyHeaders` kuralları alınmaz; yönlendirmeler için `web-accessible-resources/redirects` (AdGuard Scriptlets). Kurallar repoda ve uygulamada .gz (1,7 MB), `extension::install` açar; yenileme aracı `eklenti/reklam/guncelle.py`. "Bu sitede kapat": dinamik `allowAllRequests` (öncelik 2 milyon). `reklam.js`: yaygın reklam kutusu seçicileri + YouTube kartları ve video reklamı atlama (sessiz, sona sar, Atla). Açılır pencerede aç/kapat, site düğmesi, `getMatchedRules` ile yaklaşık sayı (rozet video sayısında kaldı). |
| v0.216 | Faz 9 kalite turu: 49 ekran 1366×768 ve 1024×700'de taşma/üst üste binme/dikey kesik yazı taramasından geçti (yalnız kaydırma alanı içi yanlış alarmlar); ~5200 sözcük hunspell tr_TR ile, tekrar/çift boşluk/noktalama/İngilizce kalıntı ayrıca denetlendi. Düzeltmeler: eklenti kurulum adımlarında kaybolan liste numaraları (esnek kutu ::marker'ı gizliyordu → sayaç rozeti); satır içi `code` küçük dolgu (satırı şişiriyordu, `.path` blok olarak kaldı); Hakkında ve Güncelleme kartında sürüm "Sürüm N" (yan menüyle aynı; 0.1.0 ve "Derleme" kalktı); Wrapped rozet açıklamaları iki satır; "GMID'nin" → "GMID'in"; "Bir dahakine" → "Bir daha"; Ses Değiştirici "Kendi sesim"deyken üst yazı. |
| v0.217 | Telif koruması: LICENSE tescilli (tüm hakları saklıdır; yapay zekâ eğitimi/türetme yasağı, üçüncü taraf bileşenler kendi lisansında); 294 kaynak dosyasının başına tek satır telif bildirimi; paketlenen arayüz JS'inde `/*! @license */` (vite `esbuild.legalComments: "eof"`), .exe'ye gömülü `#[used] static TELIF`; kurulum dosyası copyright alanı, eklenti manifestinde `author`; Hakkında'da "© 2025-2026 Merkut Studios · Tüm hakları saklıdır."; yapay zekâ araçlarına bildirim: AGENTS.md, CLAUDE.md, .github/copilot-instructions.md, ai.txt; README Lisans bölümü ve tek tıkla exe indirme bağlantısı. |
| v0.218 | Discord botu ilk adım (Faz 11, sunucu 0.16): `sunucu/src/bot.rs` ağ geçidi istemcisi (tokio-tungstenite + rustls/ring; GUILDS + GUILD_VOICE_STATES, ayrıcalıksız; kalp atışı/ack, 4004/4013/4014 kalıcı hata, artan bekleme ile yeniden bağlanma). Yalnız `GMID_BOT_TOKEN` doluysa açılır (VDS'te değişiklik yok). Ses odası oluşturucu: adında "oda kur/oda oluştur/oda aç" geçen ses kanalına giren kişiye aynı kategoride "🔊 Ad'ın odası" (Türkçe iyelik eki), izinler kur kanalından kopyalanır + sahibe Kanalı Yönet/Üyeleri Taşı; sahip yeniden girerse kendi odasına taşınır; boşalınca silinir; odalar `bot_odalar` tablosunda, kapalıyken boşalanlar açılışta silinir. Saf olay işleyici (`Durum::isle` → `Is` listesi) testli; sahte Discord (Python websockets + HTTP) ile uçtan uca denendi. Windows'ta yerel deneme: CI `gmid-sunucu-windows-x64.exe` üretir; yanındaki `gmid-sunucu.env` okunur, yoksa örnek oluşturulur; hata mesajlarında pencere Enter'a kadar açık kalır. |
| v0.219 | Kayıt botu (sunucu 0.17, `sunucu/src/bot/kayit.rs`): GUILD_MODERATION niyeti + `GUILD_AUDIT_LOG_ENTRY_CREATE`; ~55 işlem türü Türkçe başlık/renk (kırmızı yıkıcı, sarı değişiklik, yeşil oluşturma), yapan/hedef/kime/nereye/sayı/sebep ve değişen alanlar (eski → yeni; susturma bitişi `<t:unix:f>`, renk #RRGGBB, roller adlarıyla); botun kendi işlemleri yazılmaz; `allowed_mentions` boş (kimse etiketlenmez). Kanal adla bulunur: "denetim", "mod-log", "gmid-kayıt"… (Türk sunucularındaki kayıt/üye kayıt kanallarıyla karışmasın diye "kayıt" tek başına sayılmaz). İşler artık tek iş parçacığında sırayla yapılır (kayıtlar olduğu sırada). Davet izinlerine Denetim Kaydını Görüntüle, Mesaj Gönder, Bağlantı Yerleştir eklendi. Kendi mesajını silmek ve sunucuya katılma/ayrılma denetim kaydına düşmez (ayrıcalıklı niyet gerekir), kapsam dışı. |
| v0.220 | Oyuncu aranıyor (sunucu 0.18, `sunucu/src/bot/lfg.rs`): READY'de `/oyuncu-ara` (oyun, kişi 1-20, not) genel komut olarak PUT ile kaydedilir; davet bağlantısı `bot applications.commands`. Komut yalnız sesli kanaldayken açılır (gizli yanıt); kart "oyuncu-ara"/"lfg" kanalına, yoksa komutun kanalına normal bot mesajı olarak gider (15 dk'lık etkileşim belirtecine bağlı kalmadan düzenlenebilsin). ➕ Katıl: seste olmayana oda bağlantılı gizli yanıt, seste olan sahibin odasına taşınır, kart sayacı güncellenir; kişi sayısı dolunca "doldu" (yalnız Kapat düğmesi). Kapanma: sahip sesten çıkınca, ses kanalı silinince, Kapat (sahip ya da Mesajları Yönet/Yönetici), 1 saat, kişi yeni ilan açınca eskisi. Sahip başka odaya geçerse kart yeni odayı gösterir. Açık kart kimlikleri `bot_ilanlar` tablosunda; bot yeniden başlayınca eski kartların düğmeleri kaldırılır. Yanıt önce gider (3 sn sınırı), sonra taşıma ve kart güncellemesi (tek sıra). |
| v0.221 | Müzik botu (sunucu 0.19, `sunucu/src/bot/muzik.rs` + `bot/api.rs`): songbird 0.6.1 yalnız `driver` (DAVE uçtan uca şifreleme davey ile; Opus libopus_sys/cmake; symphonia mp3/aac/isomp4/flac/wav/ogg). Ses bilgisi ana ağ geçidinden: op 4 → kendi VOICE_STATE_UPDATE (session_id) + VOICE_SERVER_UPDATE (token, endpoint) → `Driver::connect`; op 4 gönderimi için ağ geçidi döngüsüne mpsc kolu. `POST /api/muzik?ad=` (giriş + kişinin ses kanalı gövde okunmadan denetlenir; ≤60 MB; içerikten tür: mp3/m4a/ogg/flac/wav) → geçici klasöre yazılır, sıraya girer; bot aynı odadaysa yalnız sıraya ekler, başka odada dinleyicilere çalıyorsa 409 "meşgul", değilse odaya geçer. `GET /api/muzik` (çalan, sıra, isteyen adı, odada mı), `/gec`, `/durdur` yalnız botla aynı odadakiler. 15 sn'de bir: biten parçaların dosyaları silinir, sıra 2 dk boşsa ya da oda 30 sn dinleyicisizse çıkılır; bot sesten atılırsa çalar kapanır. `/müzik sıra|geç|durdur` komutu. Davete Konuş izni. Uygulama: `social_music_send` (dosya okunur, octet-stream yüklenir), Medya'da ses dosyalarında Discord düğmesi, çalarken mavi durum şeridi (çalan · kanal · +N sırada · Geç/Durdur; 8 sn'de bir, çalan bitince sormayı bırakır). Topluluk ayarlarında "Gelişmiş: sunucu adresi" (https ya da http://127.0.0.1/localhost; değişince oturum kapanır); yerel env örneğine DISCORD_CLIENT_ID/SECRET satırları. Sahte Discord ile op 4 → bağlantı denemesine kadar uçtan uca denendi; gerçek ses yalnız Discord'da denenebilir. |
| v0.222 | Duyuru botu (sunucu 0.20, `sunucu/src/bot/duyuru.rs`): kanal adla (yazı/duyuru kanalı): "ücretsiz/bedava" → GamerPower + Epic freeGamesPromotions (uygulamadaki Fırsatlar ayrıştırıcılarının sunucu kopyası; chrono yerine `kayit::unix`; Alienware/Gleam/Keyhub/mobil elenir; Epic kaydı önce, aynı oyun bir kez) saatte bir, kartta mağaza, ~~fiyat~~ → ücretsiz, `<t:R>` bitiş, büyük resim; "yama/patch" → takip edilen Steam oyunlarının GetNewsForApp resmî duyuruları (tür simgesi: yama/sezon/drops/haber, BBCode temizlenmiş 350 harf özet) yarım saatte bir; varsayılan CS2 (bir kez tohumlanır), `/yama ekle|çıkar|liste` (default_member_permissions Kanalları Yönet; ad → storesearch, sayı → appdetails; eklerken eski duyurular görüldü sayılır; önce ertelenmiş gizli yanıt, sonra @original düzenlemesi); "gmid-güncelleme/gmid-duyuru" → bu deponun en son GitHub sürümü 3 saatte bir (yalnız en yenisi; kayıt mesajı başlık + maddeler, imza satırları atılır, sarılmış satırlar birleşir, İndir bağlantısı). `bot_gorulen` tablosu (180 gün), her kaynağa ilk bakışta mevcutlar sessizce görüldü sayılır. Yayıncı bildirimleri sonraki adım. |
| v0.223 | Yayıncı bildirimleri (sunucu 0.21): `sunucu/src/bot/yayin.rs`. "yayın/stream/canlı" adlı kanala kart. YouTube: anahtarsız RSS (9 dk), yeni girdinin sayfasında `isLiveNow`/`isUpcoming` ile canlı/planlı/video ayrımı. Twitch Helix ve Kick public/v1 istemci belirteciyle (3 dk; anahtar yoksa atlanır). `/yayıncı ekle|çıkar|liste` (Kanalları Yönet), `bot_yayinci` tablosu, görülenler `bot_gorulen`; eklenirken mevcut videolar görüldü sayılır. |
| v0.224 | Destek talebi botu (sunucu 0.22): `sunucu/src/bot/destek.rs`. `/destek panel` (yetkili) düğmeli kart; düğme → form (modal: konu, ayrıntı) → panelin kategorisinde "🎫talep-NNNN" kanalı (@everyone göremez; açan, bot ve yetkili roller görür; eski davette yalnız görme izniyle yeniden dener). Yetkili: Yönetici/Kanalları Yönet/Mesajları Yönet ya da adı yetkili/moderatör/destek/admin/yönetici geçen rol; ad eşleşen roller etiketlenir. Kişi başı tek açık talep. Kapat (açan/yetkili): son 100 mesajın dökümü "destek-kayıt" (yoksa denetim kaydı) kanalına, kanal 5 sn sonra silinir. `/destek ekle kişi`. Roller GUILD_CREATE/GUILD_ROLE_* ile izlenir; Rest'e GET eklendi; davete Dosya Ekle + Geçmişi Oku. `bot_talepler` tablosu. |
| v0.225 | Gece temizliği (sunucu 0.23): `sunucu/src/bot/temizlik.rs`. Adında bot-komut/komutlar/bot-command geçen yazı kanalları her gece 03:00 (UTC+3) boşaltılır; sabitlenmiş mesajlar kalır. 14 günden yeniler 100'erli bulk-delete, eskiler tek tek (gecede en çok 300). Mesaj yaşı kimlikten (snowflake). `/temizle [adet]` (Mesajları Yönet), silme arka iş parçacığında, yanıt sonra düzenlenir. Davete Mesajları Yönet. |
| v0.226 | Topluluk sunucusu düzeni (sunucu 0.24): `sunucu/src/bot/duzen.rs`. `/kurulum öneri` (yönetici) GMID kanallarının durumu, `/kurulum yap` yalnız eksikleri kurar (var olanlara dokunmaz). Kategoriler: YETKİLİ (gizli), DUYURULAR (salt okunur, bot yazar), OYUN, DESTEK (panel otomatik), İÇERİK ÜRETİCİ (Yayıncı Odası herkes görür, yalnız YouTuber/Yayıncı bağlanır; içerik-sohbet gizli). Var olma denetimi her modülün kendi ad bulucusuyla; yetkili/üretici rolü yoksa açılır. Var olan kategori adla (anahtar kelime) bulunur; "İ" küçültmesi düzeltildi. |
| v0.227 | Faz 12 başlangıcı, Altın Salonu (sunucu 0.25): `sunucu/src/salon.rs` + `src/lib/screens/Salon.svelte` (Oyun Masası grubunda). Altın sunucuda (`salon_cuzdan`, `salon_hareket` son 50, `salon_el`); 1.000 başlangıç; saatlik 50 / günlük 500 + seri (×100, 7. günde 1.100; 48 sa içinde alınmazsa sıfır) / haftalık 2.500. Yazı tura ve blackjack sunucuda (getrandom, eşit dağılım; tek deste Fisher-Yates; krupiye 17'de durur; BJ 3:2; ikiye katla; bölme yok). El sürerken krupiyenin 2. kartı istemciye gönderilmez. Bahis 10-100.000. Uçlar: GET /api/salon, POST /api/salon/odul, /yazitura, /blackjack. |
| v0.228 | Poker + salon yönetimi (sunucu 0.26). `sunucu/src/poker.rs`: limitsiz Texas Hold'em, 6 koltuk, arkadaşlar + isteğe bağlı bilgisayar oyuncuları; el değerlendirme (21 kombinasyon), yan potlar, iki kişide dağıtıcı küçük kör, sıra süresi 30 sn (dolunca kontrol/çekil), el arası 6 sn, 5 dk bakmayan masadan kalkar (fişi döner). Bot ve öğretici ipucu: Monte Carlo kazanma şansı + pot oranı. Masa durumu `salon_masa` (JSON), oturan `salon_oturan`; zamanla olanlar istek geldikçe işlenir (uygulama 1,5 sn'de bir sorar). Alış 40-200 BB, kör 5/25/100/500. Arayüz: `components/salon/` Poker, PokerOgretici (6 adım), Kart, SalonYonetim. Yönetim: `GMID_YONETICILER`; tikli "Uygula" (salon uzaklaştırma süreli/süresiz `salon_yasak`, `bot::discord_yasak` ile Discord yasağı + kayıt kanalına not, masadan kaldır, altını sıfırla), son 24 saat şüpheli kazanç listesi, hareketler, altın düzeltme. Davete Üyeleri Yasakla. Kod açık olsa da yetki sunucuda. |
| v0.229 | Özür cezası (sunucu 0.27). Yönetici uzaklaştırırken "Hafif ceza: özür dileyince kalksın" (25/50/100/250 kez) seçebilir; `salon_yasak`a `ozur_hedef/ozur_sayi/ozur_son/discord` sütunları (pragma_table_info denetimli ALTER). `GET/POST /api/salon/ozur` (yasaklı da çağırır, `kim`): sayaç sunucuda; ilk bildirimde en çok 3, sonra son bildirimden geçen süreye sığan kadar (0,8 sn'de bir) sayılır (elle istek atan da konuşan kadar bekler). Hedefte yasak silinir, Discord'dan da yasaklandıysa bot yasağı kaldırır. Uygulama: sesli komut dinleyicisine (Vosk, bilgisayarda) dördüncü kip "özür dilerim" (dilbilgisinde iki kelime ≥ %60 güven; serbest tanımada "özür" kökü), `ozur_dinle`/`ozur_sayaci` komutları. `OzurCezasi.svelte`: tüm uygulamayı kaplayan, kapatılamayan ceza ekranı (sebep, süre, sayaç, ilerleme çubuğu, mikrofon durumu; Esc/kısayollar yutulur); 8 sn'de bir yasak sorulur, yönetici kaldırınca kendiliğinden kapanır. Tam kanıt değildir: ses kaydı gönderilmez, yalnız sayım. |
| v0.230 | Kendi sesli komutların. Ayarlar → Sesle yazma → "Kendi sesli komutların" (`SesliKomutlar.svelte`): cümle + bağlantı (http/https; "youtube.com" yazılırsa https:// eklenir) ya da dosya seçicisiyle program/dosya; açık/kapalı, Dene, Sil; en az iki kelime, GMID'in kendi cümleleri ve tekrarlar reddedilir, en çok 30. Ayarlar `dictation.voiceCustom` / `dictation.voiceCommands`. `replay/voice.rs`: kip `Mode` yapısına döndü (klip, hesap, çizim, özür, kendi komutları); cümleler normalleştirilip (Türkçe küçük harf, yalnız harf/rakam) dilbilgisine eklenir; modelde olmayan kelime varsa serbest tanımaya geçilir ve durum satırında söylenir. `custom_hit`: kelime sınırıyla en uzun eşleşen cümle, dilbilgisinde ortalama güven ≥ %70; aynı komut 4 sn içinde ikinci kez açılmaz. `run_custom`: yalnız http/https bağlantı ya da var olan dosya (opener). Açılınca köşede bildirim. |
| v0.231 | Bot "her şeyi kendisi yapsın" (sunucu 0.28). Davet izni Yönetici (`DAVET_IZINLERI = 8`; rol sıralaması yine geçerli). `Is::OtoKurulum`: her GUILD_CREATE'te gönderilir, bot sunucuyu ilk kez görüyorsa (`bot_kurulan` tablosu) `/kurulum yap` düzenini kendisi kurar, sonucu kayıt kanalına yazar; tamamı kurulamazsa (eski davet, izin yok) bir sonraki bağlanışta yeniden dener, kurulunca bir daha denemez (sonradan silinen kanalı geri açmaz). `/yama ekle` ve `/yayıncı ekle` kanalı yoksa önce eksikleri kurar (`kanal_yoksa_kur`). Açılan kanallar ağ geçidi olayı beklenmeden bilinenlere eklenir (`tanit`). |
| v0.232 | Yerel sunucu düzeltmeleri (sunucu 0.29). CSP `connect-src`/`img-src`/`media-src`: `http://127.0.0.1:*`, `localhost`, `http://*:8780` (+ ws) — yerel ya da ev ağındaki sunucuya bağlanırken "Failed to fetch" veriyordu. `/temizle`: önce son 14 gün topluca silinip hemen yanıt verilir, eskiler arkada tek tek; yeni `hepsi:True` seçeneği kanalın aynısını (ad, konu, kategori, sıra, izinler) açıp eskisini siler (anında; sabitlenmişler de gider). Bot ilk bağlanışta profil resmini GMID logosu yapar (`varlik/bot-avatar.png`, özet değişince bir kez; `PATCH /users/@me`). |
| v0.233 | Oda kontrol paneli (sunucu 0.30, `bot/oda.rs`). "➕ Oda Kur" ile açılan odanın kendi yazı sohbetine GMID altın renkli, "efendim" dilli bir panel konur: 🔒 Kilitle / 🔓 Aç (@everyone BAĞLAN), 👻 Gizle / 👁️ Göster (@everyone GÖR), ✏️ Ad (form), 👥 Sınır (form, 0-99) ve ➖ ➕, 👑 Sahiplen (sahip odada değilse, içerideki biri), ℹ️ Bilgi; iki kişi seçici: ✅ İzin ver (kilitli/gizliyken girebilir), 🚪 At (sesten çıkarılır + BAĞLAN yasağı; sahip atılamaz). Yalnız oda sahibi ya da Yönetici/Kanalları Yönet yetkilisi kullanır; yanıtlar yalnız kullanana görünür. Ad değişimi Discord'da 10 dakikada 2 kez; sınırlanınca açıklanır. |
| v0.234 | Discord'dan müzik ve kısa komutlar (sunucu 0.31). `/p şarkı` (`bot/calar.rs`, `bot/ytdlp.rs`): ad yazılırsa YouTube'da aranır, bağlantı doğrudan açılır, Spotify şarkı bağlantısında sayfa başlığından "şarkı sanatçı" okunup YouTube'da aranır (liste/albüm yok). yt-dlp sırası: `GMID_YTDLP`, .exe'nin yanı, `Belgeler\GMID Tool\Araclar` (Deno ile), PATH; yoksa resmi sürüm .exe'nin yanına indirilir, kendi indirdiğimiz başarısız olursa bir kez `-U`. Ses m4a öncelikli (webm/opus için symphonia `mkv`), canlı yayın ve 1 saatten uzun yok, en çok 60 MB. Düğmeli "şimdi çalıyor" paneli (kullanıcının eski GMID Music Bot'undaki gibi): ⏯️ ⏭️ ⏹️ 🔁 🔀 + 📜 Sıra; simgeler eski botun neon PNG'leri (128 px), ilk açılışta uygulama emojisi olarak yüklenir, durum simgesi küçük resim, YouTube kapağı büyük resim; altın çerçeve. Panel 5 sn'de bir şarkı değişince düzenlenir, müzik bitince "bitti" olur. Düğmeler yalnız botla aynı odadakilere. Kısa adlar: `/p` çal, `/s` geç, `/q` sıra, `/dc` durdur; `/oyuncu-ara`→`/lfg`, `/temizle`→`/sil`, `/kurulum`→`/kur`, `/yayıncı`→`/yayın` (`/yama`, `/destek` aynı). |
| v0.235 | GMID çerçeveli duyurular (sunucu 0.32). `duyuru::cercevele`: yama, ücretsiz oyun ve GMID sürümü gönderileri altın kenarlı, "GMID Malikânesi · bölüm" başlıklı, logolu alt bilgili (logo `gmid_logo` uygulama emojisi olarak yüklenir, CDN adresi ikon). Yama: "Efendim, **oyun** için bir yama yayımlandı (göreli zaman)", özet, "Duyurunun tamamı" bağlantısı, Steam kapak görseli (`header.jpg`). Ücretsiz oyun: "kaçırmayın" dili, mağaza bağlantısı. `/yama dene [oyun]` (Kanalları Yönet): son duyuruyu görüldü saymadan yeniden gönderir; oyun boşsa takipteki ilk oyunun yaması + güncel bir ücretsiz oyun + son GMID sürümü (üç çerçeve). Steam araması `steam_bul` olarak ayrıldı. |
| v0.236 | Örnek arka plan: kullanıcının Gemini'de ürettirdiği pop-art araba resmi (`src-tauri/assets/ornek-pop-art.webp`, 2000×1713, 312 KB; kullanıcı sorumluluğu kendisi üstlendi, kâr amaçsız küçük topluluk) uygulamaya gömülü. Görünüm → Kendi arka planın: kütüphanede "Örnek · Pop-art" kutusu (320 px küçük önizleme `src/assets/ornek-pop-art-kucuk.webp`); tıklanınca `sample_background` komutu resmi `Arkaplanlar\ornek-pop-art.webp` olarak bir kez yazar ve seçer. Hiç arka plan seçilmemişken "Kendi arka planın" artık dosya penceresi yerine örnekle açılır ("Yeni ekle" yanında). |
| v0.237 | Sunucu/bot kendini günceller (sunucu 0.33, `guncelle.rs`). Açılıştan 1 dk sonra ve 6 saatte bir `releases/latest/download/gmid-sunucu-<windows-x64.exe|linux-x64>.sha256` okunur; kendi dosyasının SHA-256'sı farklıysa yeni dosya indirilir, özeti doğrulanır, çalışan dosya `.old` yapılır (Windows çalışan dosyanın adını değiştirmeye izin verir), yenisi yerine konur, aynı argümanlarla aynı pencerede `GMID_GUNCELLENDI=1` ile başlatılır ve eski süreç çıkar. Yeni süreç 2 sn bekler, kapıyı 15 sn'ye kadar yeniden dener, açılışta `.old`/`.yeni` artıklarını siler. Müzik çalarken 10 dk'da bir yeniden bakılır. Dosya adı `gmid-sunucu-` ile başlamıyorsa (cargo run) atlanır; `GMID_OTO_GUNCELLE=0` kapatır; `GMID_GUNCELLEME_ADRESI`/`GMID_GUNCELLEME_BEKLE` deneme için. CI artık `gmid-sunucu-windows-x64.exe.sha256` da yayınlıyor. Yerel sahte sürüm sunucusuyla uçtan uca denendi (indir, doğrula, değiştir, aynı kapıda yeniden aç). |
| v0.238 | Oda paneli v2 ve sade müzik simgeleri (sunucu 0.34). Panel her işlemde yeni mesaj atmaz: etkileşime `type 6` (sessiz bekleme) verilir, işlem uygulanır, kanal yeniden okunur ve panel `@original` üzerinde düzenlenir. Panelde Kapı / Görünürlük / Kişi ("2 / 5") alanları ve son işlem satırı; Kilitle↔Kilidi aç, Gizle↔Göster tek düğme. 💾 Kaydet: ad, sınır, kilit, görünürlük `bot_oda_ayar`a (sunucu, sahip) yazılır; sahibin sonraki odası bunlarla açılır (`kayitla_izinler`). ↺ Sıfırla: kayıt silinir, oda açık/görünür/sınırsız ve varsayılan adla. ℹ️ Bilgi kalktı. Müzik simgeleri PIL ile yeniden çizildi: beyaz, ince koyu kenarlı düz şekiller; durdur kırmızı (düğmesi gri). Simge değişince eski uygulama emojisi silinip yenisi yüklenir (`simge:<ad>:<özet>`). |
| v0.239 | Ayrıntılı kayıt ve yeni kurulum kanalları (sunucu 0.35). Denetim kaydı kartları ProBot tarzı: üstte sunucu adı/simgesi, başlıkta "Kanal oluşturuldu: #ad" / "Rol silindi: @ad", altta "ID: …" ve Discord zaman damgası (kimlikten, `kayit::iso`); botun kendi yaptıkları da yazılır ("(GMID botu)"). Yeni olaylar: sese katıldı/ayrıldı/kanal değiştirdi (VOICE_STATE_UPDATE, botlar hariç); üye katıldı (hesap yaşı "1 ay 20 gün", bir haftadan yeniyse uyarı) / ayrıldı (GUILD_MEMBERS); mesaj düzenlendi (önce/sonra, bağlantı) ve silindi (içerik, ekler; son 5000 mesaj bellekte), toplu silme. Niyetlere GUILD_MESSAGES eklendi; ayrıcalıklı GUILD_MEMBERS + MESSAGE_CONTENT önce istenir, Discord 4014 verirse bir kez onlarsız yeniden bağlanılır ve Developer Portal'da nasıl açılacağı pencereye yazılır. Bot temizliği süren kanalda (30 dk) silinenler ve kayıt kanalının kendisi yazılmaz. Kurulum: 🌐 Sosyal Medya (salt okunur: bildirimler, youtube, kick, twitch, instagram, x) ve 🗿 meme/geek (videolar, fotoğraflar, postlar); var olan kanallar ad karşılaştırmasıyla (emoji/ayraç yok sayılır) tanınır. |
| v0.240 | Altın Salonu ödül sayacı düzeltmesi ve `/bakiye` (sunucu 0.36). Bir ödül alınınca diğerleri bir an "1 dk" görünüp kilitleniyordu: kalan süre `od.kalan - (simdi - alindi)` hesabında 15 sn'de bir ilerleyen `simdi` yanıt anından geride kalıp farkı eksiye düşürüyordu; fark sıfırın altına inmiyor ve yanıtta `simdi` de güncelleniyor (sunucuda gerçek bir bekleme yoktu). `/bakiye [kişi]` (`bot/bakiye.rs`): altın (binlik ayraçlı), sıralama, saatlik/günlük/haftalık ödülün hazır olup olmadığı; altın çerçeve, kişinin adı ve resmi. Uygulamaya hiç girmemiş biri için 1.000 altınlık cüzdan açılır. |
| v0.241 | `/anket` (sunucu 0.37; `bot/anket.rs`). Simple Poll benzeri: `soru`, `seçenekler` (noktalı virgülle, en çok 10, boşsa Evet; Hayır), `çoklu`, `gizli`, `süre` (10 dk–1 hafta). Bot anketi kanala kendisi yazar (mesaj kimliği saklanır), açana gizli "Anket açıldı" döner. Her seçenek: harf emojisi, ad, `▰▰▰▱▱▱` çubuk, yüzde (oy verenlere göre), oy sayısı ve (gizli değilse) ilk 5 oy verenin etiketi + kalan sayısı. Düğmeler (harf emojili, 5'erli satır) + kırmızı "Kapat" (açan ya da mesaj yönetme/yönetici yetkisi). Tek seçimde başka seçenek oyu taşır, aynısına basmak geri alır; çoklu seçimde aç/kapa. Oy verildikçe mesaj yerinde güncellenir (yanıt türü 7). Süre dolunca dakikalık döngü kapatır (kanal mesajı PATCH); kapanınca 🏆 kazanan, düğmeler kalkar. Tablolar `bot_anket`, `bot_anket_oy`. Ayrıca yol haritasına masa lobisi (sunucu listesi gibi, gri + koltuk), Okey, Rulet ve Monopoly tarzı emlak oyunu yazıldı. |
| v0.242 | LFG lobi kartı (sunucu 0.38; `bot/lobi.rs`). İlan kartına lobi resmi eklendi (`attachment://lobi.png`, multipart `Rest::iste_dosya`; gönderilemezse resimsiz kart): koltuklar 112 px yuvarlatılmış kareler (6'lı satırlar, en çok 24), dolu koltukta profil resmi (Discord CDN, bellekte önbellek), ilan sahibi altın çerçeveli, boş koltuk gri zemin + yumuşatılmış **+**; kapanınca soluk gri. Koltuklar odayla canlı: düğmeyle ya da kendiliğinden ilanın odasına giren oturur (yer varsa), çıkan kalkar; açılışta odada olanlar baştan oturur, `kişi` bunların üstüne eklenir (`kapasite`). Sahip başka odaya geçerse oradakiler oturur. Başlık "🎮 CS2 · 2 kişi aranıyor", açıklamada "👥 3/5 kişi" ve 👑 sahip. `image` (yalnız png) bağımlılığı eklendi. |
| v0.243 | Kart resimleri, futbol ve sosyal medya yönlendirmesi (sunucu 0.39). **`bot/cizim.rs`**: Montserrat SemiBold/ExtraBold gömülü (SIL OFL, `varlik/yazi/OFL.txt`; `ab_glyph`), yazı genişliği/sığdırma (…), gölgeli yazı, yumuşak kenarlı yuvarlak kutu, sığdırarak/yuvarlak yapıştırma, degrade, önbellekli resim indirme. **Lobi resmi** yenilendi: koyu sıcak zemin, üstte altın çizgi, oyun adı (altın) ve doluluk ("3 / 5"), koltuk altında adlar (sahip altın), boş koltukta "Boş"; profil resmi yoksa baş harf. **`bot/futbol.rs`** (ESPN `tur.1`, anahtarsız): 2 dakikada bir bugünün (TR saati) maçları; maç başladı (kısa kart), GOL! (saha resmi: biçilmiş çim şeritleri, orta çizgi/yuvarlak, beyaz diskte logolar, gol atanın diski altın halkalı, dev skor, dakika ve golcü), kırmızı kart, maç sonu (skor kartı + golcü listesi, stat). İlk bakışta o günün olayları yağmaz. `/futbol fikstür` (takvimden sıradaki 4 maç günü, `<t:…:t>` ile herkesin kendi saati), `/futbol puan` (logolu puan tablosu resmi, Avrupa/düşme renk şeridi), `/futbol takım ad:` (yalnız seçilen takımlar; yeniden yazınca çıkar). Takım adları Türkçeleştirilir. Kurulumda 📢 DUYURULAR altına `futbol`. **Yayın bildirimleri** platform kanalına gider: adı tam youtube/twitch/kick/x/instagram olan kanal varsa oraya, yoksa yayın-bildirim/bildirimler'e. `/yayın ekle platform:X|Instagram kanal:<RSS adresi>` (ücretsiz resmî erişim olmadığı için rss.app/RSSHub gibi servislerin RSS'i; RSS 2.0 ve Atom, resim media:content/enclosure/img'den), 9 dakikada bir, X siyah/Instagram pembe kart. |
| v0.244 | Topluluk puanları (uygulama + sunucu 0.40). **Sunucu `puanlar.rs`**: profillerdeki paylaşılan puanlardan (ayrı tablo yok, 60 sn önbellek) anahtar başına ortalama, 1-10 dağılım, kişiler; `GET /api/topluluk/puanlar` (rozetler için {ort, sayi}), `GET /api/topluluk/puan?anahtar=`. `Puan.kisiler` (film/dizide yönetmen + oyuncular, en çok 16) eklendi; uygulama gönderiyor. **Discord** (`bot/puan.rs`): `/puan ad:` (tam > baştan > içinde eşleşme) kart resmi: kapağın bulanık kararmış zemini, afiş/geniş kapak, tür·yıl rozeti, dev altın ortalama, "N kişi puanladı", 1-10 dağılım çubukları (en çok oy altın); altında son 6 kişinin puan ve yorumu. `/öner [tür] [kişi]`: en az 2 kişinin puanladığı ve sizin puanlamadığınız en yüksekler; `kişi:Tom Hardy` ile o oyuncunun/yönetmenin toplulukta puanlanmış yapımları. **Uygulama**: Oyun ve Film & Dizi Arşivi kartlarında sol altta altın çerçeveli topluluk rozeti (👥 8,4), ayrıntıda "Malikâne'nin görüşü" kutusu (`ToplulukPuani.svelte`: ortalama, dağılım sütunları, avatar + ad + puan + yorum listesi). `cizim::kapla` / `yapistir_kapla` (kutuyu doldurarak kırp). **Depolama**: gönderi/kapak resimleri önce WebP (aynı kalitede ~%30 küçük), desteklenmezse JPEG; sunucu zaten 400 KB sınırı ve özetle tekilleştirme yapıyordu. |
| v0.245 | Oyun masaları lobisi + Rulet (uygulama + sunucu 0.41). **Salon** sekmesi "Poker" → "Oyun Masaları": üstte keçe renkli oyun seçici (Poker yeşil, Rulet bordo), altında **lobi** (`MasaLobisi.svelte`): her oda yukarıdan bakılan yuvarlak, ahşap çerçeveli keçe masa; koltuklarda oturanların resmi (bilgisayar 🤖), boş koltuk gri kesikli **+** (tıklayınca o koltuğa oturulur), ortada oyun amblemi ve doluluk, altta "X masası", ayrıntı, canlı nokta + durum, Katıl; ilk kart "Yeni masa" (Poker'de körler/fiş ayarları kartın içinde). Poker listesi bu lobiye taşındı. **Sunucu** `salon_oda.rs`: genel oda katmanı (`salon_oda`, `salon_oda_oturan` tabloları; `Oyun` özelliği: otur/kalk/zaman/hamle/görünüm/özet; altın hareketleri `Odeme` olarak cüzdana; 5 dk bakmayan kalkar; boş oda silinir), uçlar `GET/POST /api/salon/oda`, `GET/POST /api/salon/oda/{id}`. **Rulet** (`rulet.rs`, Avrupa tek sıfır, 8 koltuk): ilk fişle 20 sn bahis → 7 sn çark (sonuç kriptografik zar) → 5 sn sonuç; sayı 36×, düzine/sütun 3×, renk/tek-çift/yarı 2× (bahis dahil); tur başına en çok 100.000; Tekrarla, ×2, Geri al; çark dönmeden kalkana bahsi geri. Uygulama (`Rulet.svelte`): SVG çark (ahşap kasa, altın çerçeve ve dört kollu göbek, 37 cep gerçek sırada), sonuç cebine yavaşlayarak dönen çark ve ters yönde dönen top, tepe işaretçisi; yeşil keçe bahis tablosu (0, 3×12, 2:1, düzineler, 1-18/ÇİFT/◆/◆/TEK/19-36), kazanan alanlar parlıyor; altın şeritli fişler (10/50/100/500/1B/5B), alanda kendi fişin ve başkalarınınki (ad ya da "2 kişi"); geçmiş sayılar, son 60 turda renk payı çubuğu, kazanç/kayıp listesi, bahis süresi çubuğu. `OyunSimge.svelte` (poker, rulet çarkı, okey taşı, emlak evi). |
| v0.246 | Okey (uygulama + sunucu 0.42). **Sunucu** `okey.rs`: 106 taş (4 renk × 1-13 × 2 + 2 sahte okey), gösterge → okey (13'ten sonra 1), sahte okey okeyin değeri; 14/15 taş dağıtım, ortadan ya da soldakinin attığından çekme, atma; bitiş denetimi en çok taşı pere yerleştiren aramayla (seri aynı renk ardışık ≥3, 12-13-1 olur 13-1-2 olmaz; grup aynı sayı farklı renk 3-4; okey her yere; ayrıca 7 çift). Giriş seçenekleri altınsız/50/100/250/500/1000 (el başı), biten 4× girişi alır, çiftten ya da okey atarak bitirmek 2×; ilk hamlede göstergenin eşini gösterene giriş kadar ödül; deste biterse el berabere, girişler geri. Boş yerlere bilgisayar (masa ayarı), sahip ekler/çıkarır; el sürerken kalkanın yerine bilgisayar oynar; insan 30 sn'de oynamazsa ortadan çekip en işe yaramaz taşı atar. Bilgisayar: elin değeri (pere yerleşen ×20 + yakın taşlar + okey) ile soldakinin taşını alma, en kötü taşı atma, bitebiliyorsa (önce okeyle) bitirme; denemede 12 elin 12'si ~27 çekişte bitti. **Uygulama** (`Okey.svelte`, `okey.ts`, `OkeyTas.svelte`): yeşil keçe masa (ahşap çerçeve, ince doku), karşı/sol/sağ oyuncu kartları (resim, ad, oturum neti, taş sırtları, sıra süresi çubuğu), köşelerde herkesin attığı taşlar (soldakinden "Al" parlar, kendi köşen "Buraya at"), ortada deste ("Çek"), eğik gösterge ve okey bilgisi; altta iki sıralı ahşap ıstaka: sürükle bırak, tıkla seç/boş yuvaya taşı, çift tıkla at; köşeye bırak = at, ortaya bırak = bitir. Yeni elde otomatik **Seri diz**, ayrıca **Çift diz**; "Pere dizili 12/15"; bitirebileceğin an bitiren taş ve Bitir düğmesi parlar. Fildişi taşlar (renkli sayı + nokta, sahte okey yonca, okey köşesinde altın yıldız). Sonuçta kazananın dizili eli, biçimi ve kazancı. |
| v0.247 | Malikâne Emlak (uygulama + sunucu 0.43): Monopoly tarzı ama **kendi tahtamız ve kurallarımız**. **Sunucu** `emlak.rs`: 28 kare (8×8 çerçeve): Malikâne Kapısı (geçen +200), Mahzen, Şömine Başı (vergiler ve kefaletler kumbarada birikir, gelen hepsini alır), Muhafız (Mahzen'e), 8 semt grubu × 2 (Balat…Malikâne Tepesi; özgün renkler: Taş, Lavanta, Zeytin, Bakır, Turkuaz, Bordo, Boğaz, Altın), 2 Kervansaray (40/100), 4 Kâhya kartı (14 özgün kart, kâhya dilinde: "Efendim, …"), 2 vergi. Başlangıç 1.500 akçe (oyun içi para; altınla karışmaz). İki zar, çift yeniden, üç çift Mahzen; Mahzen'den çift/50 kefalet/anahtar, 3. denemede zorunlu kefalet. Kira temel = fiyatın %12'si; grup tamsa ×2; 1-3 köşk ×5/×12/×28, konak ×40; köşk bedeli fiyatın %60'ı; bankaya satış yarı fiyat. Borç ödenemezse köşkler, sonra mülkler otomatik satılır; yetmezse iflas. 15/25/40 tur; tek kişi kalınca ya da tur sınırında en zengin (para + mülk + köşk) kazanır; masa girişi (altınsız/100/250/500/1000) × oyuncu sayısı kazananın. 2-6 koltuk, bilgisayar ekle/çıkar; oyun sürerken kalkanın yerine bilgisayar; insan 30 sn'de oynamazsa zar atılır, parası bolsa alır, sıra biter. Bilgisayar: 150 akçe pay kalacaksa ya da grubu tamamlıyorsa alır, 300 akçe pay kalacak şekilde köşk diker, erken turlarda kefaletle çıkar. **Uygulama** (`Emlak.svelte`): ahşap çerçeveli tahta, kareler koyu taş, grup rengi şeridi tahtanın içine bakan kenarda, köşelerde büyük simgeler (🏰 🗝️ 🔥 💂), sahibinin rengiyle alt çizgi ve parıltı, köşk ⌂ / konak 🏯; ortada lacivert keçe, kale silueti ve altın başlık, sallanan fildişi zarlar, eğik Kâhya kartı, sıradaki hamle düğmeleri (Zar at · Satın al/Geç · Sırayı bitir · Kefalet/Anahtar); piyonlar (oyuncu rengi halkalı resim) kare kare yürür, sıradaki zıplar; sağda oyuncular (para, mülk, servet, Mahzen/🗝️, iflas soluk) ve kareye tıklayınca tapu kartı (kira basamakları, şimdiki kira vurgulu, köşk dik / sat). |
| v0.248 | Sesli komutlarda Whisper doğrulaması: kendi sesli komutların küçük Vosk modeliyle dinlenmeye devam eder (hızlı, sürekli, işlemciye yükü az); model cümleyi "yarım" duyarsa (dilbilgisinde güven 0,4-0,7; serbest tanımada cümleye %60+ benzeyen söz) cümlenin başından bu yana ses, kuruluysa sesle yazmanın Whisper'ına gönderilir; Whisper'ın yazdığında cümle geçiyorsa (%80 benzerlik payıyla) komut açılır. Art arda doğrulama en fazla 3 sn'de bir; Whisper kurulu değilse sessizce vazgeçilir (yalnız günlük). Ses bilgisayardan çıkmaz. Ayarlar → Sesli komutlar açıklamasına eklendi. |
| v0.249 | Tek sekme bileşeni (`components/Sekmeler.svelte`): koyu oluk içinde sekmeler, seçilenin altın zemini kayarak (0,28 sn yumuşak eğri) geçer; simge ve sayı rozeti isteğe bağlı, kapalı sekme soluk ve ipuçlu; ok tuşlarıyla gezilir (role=tablist/tab, odaktaki sekme tabindex 0); pencere daralıp sekmeler alt satıra kayınca zemin yeniden ölçülür (ResizeObserver); hareket azaltma tercihinde kaymaz. Kliplerim'deki kayan zemin buraya taşındı; Videolar (site sekmeleri), Oturum Geçmişi (7/30 gün), Futbol (Maçlar/Puan durumu/Krallık/Transferler; takımda Kadro/Maçlar) ve Altın Salonu (Yazı Tura & Blackjack / Oyun Masaları / Yönetim) aynı bileşene geçti. Sosyal akıştaki alt çizgili sekmeler (X tarzı) bilerek ayrı kaldı. Yol haritasında Faz 1 menü düzeni (Araçlar sekmesi) ve Faz 2 Medya ekranı zaten yapılmıştı; işaretlendi. |
| v0.250 | Görsel inceleme (kullanıcı gözüyle tüm ekranlar, 34 ekran tarandı). Sunucular (Tümü/GMID/Benim eklediklerim/Şu an açık), Oyunlarım (mağaza süzgeci) ve Fotoğraf (Düzenle/Kolaj/Sticker) da tek sekme bileşenine geçti; artık tüm sekme/süzgeç sıraları aynı kayan altın zeminle. Araçlar → Belge, Ses ve Dönüştürücü'de boşken bırakma alanı ekranın üstünde ince bir şerit yerine ortalı, 320 px yüksekliğinde, kesik altın çerçeveli, hafif altın ışımalı bir alan: büyük simge (76 px, halkalı parıltı), 24 px başlık; dosya sürüklenince simge hafifçe yükselir. Profil'in "giriş yap" kutusu Sosyal'deki gibi ortalı ve dar. |
| v0.251 | Discord karşılama kartı ve ilgi rolleri (sunucu 0.44). Yeni `🏰 GİRİŞ` kategorisi ve `#hoş-geldin` kanalı (`/kur yap`; herkes okur, bot yazar); içine kalıcı "Malikâneye hoş geldin" paneli. Biri katılınca (bot değilse) bot kanala 1100×420 kart atar: gece mavisinden kömüre degrade, profil resminin arkasında sıcak altın ışıma, altın iç çerçeve, sağ altta soluk kale silueti, profil resmi altın halkada (yoksa baş harfi), "MALİKÂNEYE HOŞ GELDİN", adı (uzunsa küçülür/kısalır), altın ayraç, "Malikânenin N. sakini" (sunucu üye sayısından) ve kâhyanın 6 sözünden biri ("Efendim, kapılar sizin için açıldı…"). Mesajda kişi etiketlenir; altında 8 ilgi rolü düğmesi (🎯 FPS, ⛏️ Hayatta Kalma, ⚔️ MMO & RPG, 🧩 Strateji, 🏆 Rekabetçi, ⚽ Futbol, 🎬 Film & Dizi, 🎵 Müzik): basan rolü alır, yeniden basan bırakır; rol yoksa ilk basışta açılır (renkli, etiketlenebilir, izinsiz); yanıt yalnız basana görünür, kâhya dilinde. (Nitro olmadan davet bağlantısında hareketli karşılama mümkün değil; bunun yerine kanal kartı.) |
| v0.252 | Giriş Salonu yenilendi. Karşılama bandı: gece mavisinden kömüre degrade, sol altta şömine ışığı (sıcak turuncu ışıma), ortada soluk altın kale silueti ve hafifçe aydınlık kapısı, altın ince çerçeve; "Günaydın, malikâne sakini." altında "Kapılar açık, şömine yanıyor. Bugün ne yapalım?". Eski geliştirme planı kutusu (İskelet, Günlük araçlar… fazları; kullanıcıya anlamsız) kaldırıldı; yerine **Malikânenin odaları**: 3×2 kapı kartı (dar pencerede 2 sütun), her biri kendi renginde degrade, koyu kutuda altın simge, ad ve kısa açıklama; üzerine gelince yükselir, altın çerçeve ve ok belirir. Odalar: Oyun Masaları (poker, okey, rulet, emlak), Sinema Odası (film & dizi), Müzik Odası, Şömine Başı (sosyal akış), Kütüphane (sunucularda kaç kişinin oynadığını canlı gösterir), Futbol Kulübü. |
| v0.253 | Altın Salonu "Şans Oyunları" (eski adı Yazı Tura & Blackjack) yenilendi; sunucu 0.45. **Yazı tura:** iki yüzlü 3B altın para (yazı yüzü "1 ALTIN", tura yüzü kale silueti; kabartma iç halkalar); atınca havaya kalkıp takla atar, altında gölge küçülür, inişte sonuç yüzüne döne döne oturur; kazanınca yeşil, kaybedince kırmızı halka; son 12 atış Y/T şeridi. **Yeni: Malikâne Slotu:** bordo-ahşap dolap, altın kenar, üstte 11 lamba (kazanınca sırayla yanıp söner), koyu pencerede 3 fildişi makara (üst/alt semboller soluk), kırmızı kazanç çizgisi (kazanınca altın parlar); makaralar bulanık titreyerek döner ve soldan sağa tek tek durur; 10× ve üstü "BÜYÜK İKRAMİYE" ve dolap sallanır. Semboller 🏰 Kale 50×, 👑 Taç 20×, 🔥 Şömine 10×, 🍷 Şarap 6×, 🎲 Zar 4×, 🃏 Kart 3× (üçlü); herhangi iki aynı 1,5×; ağırlıklı makaralar, oyuncuya dönüş ≈ %93 (test tüm 21³ olasılığı sayar). Sonuç sunucuda (`POST /api/salon/slot`). **Blackjack:** tam genişlik gerçek masa: ahşap kenar, yeşil çuha, krupiye tarafı düz, oyuncu tarafı kavisli; ortada soluk altın "BLACKJACK 3:2 ÖDER · KRUPİYE 17'DE DURUR"; kartlar köşe indeksli (değer + takım) ve ortada büyük takım, desteden kayarak gelir; kapalı kart bordo desenli, ortada altın mühür; bahis kırmızı-beyaz fiş olarak masada; boş masada iki kapalı kart. |
| v0.254 | Giriş kapısı: Topluluk girişi isteyen ekranlar (Sosyal / Şömine Başı, Altın Salonu, Profil) artık ortak `KapiGiris` bileşenini gösterir: gece mavisi kart, üstte şömine ışıması; taş kemerli, altın çivili ahşap çift kanatlı kapı, aralığından titreyen sıcak ışık sızar (üzerine gelince kanatlar aralanır), altında altın madalyonda ekranın simgesi; ekrana özgü başlık ("Şömine başına buyur", "Altın Salonu'na buyur", "Malikânedeki odan seni bekliyor"), kısa açıklama, altın onaylı 3 madde, doğrudan **Discord ile giriş yap** (artık Topluluk ekranına gitmeden) ve Topluluk düğmesi; altta "Yalnız Discord adın ve profil resmin kullanılır; şifren GMID'e gelmez." |
| v0.255 | Film & Dizi'ye sinema bandı: iki yanda altın korniş altında bordo kadife perdeler (kıvrımlı, alt uçları içe kıvrık), sıcak spot ışıması; ortada siyah tabelada altın ışıltılı "SİNEMA ODASI", üst ve alt sırada sırayla yanıp sönen 14'er ampul; tabeladaki "🎲 Bu akşam ne izlesek?" düğmesi rastgele seçimi başlatır (eski çubuktaki "Bana bir film seç" buraya taşındı). Yanında kesik çizgili bilet: film / dizi / ortalama puan / izlenecek sayıları; "Şu an izliyorsun" altında en fazla 3 küçük afiş (sezon · bölüm altın), tıklayınca ayrıntı açılır. |
| v0.256 | Futbol başlık paneli saha oldu: koyu çim yeşili zemin, 60 px'lik biçilmiş çim şeritleri, ortada beyaz orta saha çizgisi ve santra yuvarlağı, içte ince saha kenar çizgisi; lig adı gölgeli. |
| v0.257 | Müzikler başlığında kapağın arkasından plak taşar: siyah oluklu plak, ışık yansıması, altın etiket; üzerine gelince biraz dışarı kayar, şarkı çalarken daha çok çıkıp döner (azaltılmış hareket ayarında dönmez). |
| v0.258 | **Malikânem** (küçük idle oyun; Oyun Masası'nda yeni sekme; sunucu 0.46, `malikane.rs`, `GET/POST /api/salon/malikane`). Herkesin kendi malikânesi: Mutfak (saatte 25/seviye, ilk açılışta hazır), Şarap Mahzeni (60), Kütüphane (140), Sinema Salonu (320), Oyun Salonu (700), Gözcü Kulesi (üretmez; depoyu 4 saatten seviye başına +2 saat, en çok 24). Bedel = ilk × 1,55^seviye; odalar 20, kule 10 seviye. Üretim sen yokken de sürer, depo dolunca durur; "Topla" altını cüzdana geçirir (uçan altın paralar); geliştirmeden önce depo kendiliğinden toplanır. Harcanan altın "görkem"dir; "En görkemli malikâneler" sıralaması. Görsel: gece manzarası (titreşen yıldızlar, hilal, iki katman tepe, kalenin önünde seviyeyle güçlenen sıcak ışık); ana bina hep var, kurdukça büyür: Mutfak → bacadan tüten duman, Mahzen → yan kapı ve titreyen fener, Kütüphane → sol kanat (her seviye bir pencere daha yanar), Sinema → sağ kanat, ampullü "SİNEMA" tabelası, Oyun Salonu → altın kubbe, Kule → seviyeyle uzayan kule, dalgalanan altın bayrak. Sol altta buzlu cam kasa: saatlik gelir, görkem, canlı dolan altın depo çubuğu (doluysa parlar, "Depo dolu!"), dolum süresi, Topla düğmesi. Altında 3×2 oda kartı: emoji madalyon (kurulmamışsa soluk), seviye/üst sınır, altın ilerleme çubuğu, oda notu, Kur/Geliştir · bedel (yetmiyorsa soluk). |
| v0.259 | Kronometreye cep saati kadranı: koyu kadran, altın çerçeve, 60 çentik (beşlikler altın ve uzun), dakika içinde dolan parlak altın yay ve ince ibre, turlar kadranda turkuaz nokta; rakamlar ortada; bir dakikayı geçince altında "N dakika geçti". Giriş Salonu'ndaki Oyun Masaları kartında Malikânem de anılır. |
| v0.260 | Discord'da `/malikane [kişi]` (sunucu 0.47): 960×500 kart; uygulamadaki gece manzarası ve kurulan odalarla büyüyen kale (duman, fener, yanan pencereler, SİNEMA tabelası, altın kubbe, bayraklı kule) bottan çizilir; sol üstte ad, saatlik gelir, görkem; altta depo çubuğu ve 6 odanın seviyesi. **🪙 Topla** düğmesine yalnız sahibi basabilir: depo cüzdana geçer, kart yerinde yenilenir; başkasına yanıt gizlidir. Salon yasağı burada da geçerli. Başkasına bakmak ona malikâne açmaz. |
| v0.261 | Çark çerçevesi: duran koyu ahşap halka, altın kenarlar ve 24 ampul; çark dönerken ampuller sırayla koşar. Liste boşken boş daire yerine 8 solgun renkli dilim çok yavaş döner. Fırsatlar'da istek listesi satırında "YENİ" etiketi oyun adına yapışmıyor. |
| v0.262 | Sosyal sağ sütunda **şömine başı** (`social/Somine.svelte`): taş şömine, raf, yanan ateş, önünde çevrim içi üyelerin avatarları (oyunda olmayanlar önde, en çok 6 + sayı); kimse yoksa ateş kısılır. Ortak `Neler.svelte` bilgi kartları: Topluluk (giriş yapınca neler var), Fotoğraf, Dönüştürücü ve Belge boş ekranları. Topluluk arması yuvarlak. Giriş Salonu'nda Kütüphane kartının altında sunucu sayısı yazmıyor. Derleme: yeni gönderim süren derlemeyi iptal etmez, en yenisi sıraya girer. |
| v0.263 | Oyun Modu: araba çalıştırma düğmesi ve devir göstergesi (açılınca 31 çizgi sırayla yanar, sonu kırmızı, lamba yeşil). Ses Paneli: her sesin kendi renginde ışıklı pad; çalarken parlar. Ses Değiştirici: her sesin rengi, seçili kartta oynayan ses çubukları. Hatırlatıcılar: yaklaşanlarda takvim yaprağı (bugün altın, diğerleri kırmızı başlık), boşken davetkâr kart. |
| v0.264 | Discord'da `/slot <bahis>` (sunucu 0.48): uygulamadaki Malikâne Slotu'nun aynısı; oran, sınır (10–100.000) ve kasa ortak. 840×430 kart: altın kenarlı ahşap makine, ampuller, çizilmiş kale/taç/şömine/şarap/zar/kart sembolleri; kazandıran makaralar altın çerçeveli. **🎰 Yine çevir** aynı bahisle kartı yerinde yeniler, yalnız çeviren basabilir. Yasaklı oynayamaz; kasası olmayan uygulamada giriş yapmaya yönlendirilir. |
| v0.265 | Discord'da `/düello @kişi <bahis>` (sunucu 0.49): iki üye eşit altın koyar, ikişer zar; büyük atan alır, eşitlikte yeniden atılır. Rakip etiketlenir ve **Kabul** demeden altın yer değiştirmez; davet 10 dk geçerli, iki taraf da vazgeçebilir, sonuçta **Rövanş**. 960×440 yeşil çuhalı kart: avatarlar, kırmızı/mavi zarlar, kazananın başında taç. Altın tek işlemde taşınır (`salon::duello`); aynı mesaj ikinci kez oynanamaz. |
| v0.266 | Altın Salonu → **Kupalar** (sunucu 0.50; `basarim.rs`, `Kupalar.svelte`): ahşap camlı dolapta 18 madalya. Kilitliyken gri ve ilerleme çubuklu; hedef dolunca renklenip sallanır, ödül bir kez elle alınır (250–10.000 altın), 8 tanesi profilde rozet olur. Sayım `salon::hareket` içinden altın hareketinin nedenine göre yapılır (yeni oyun eklenince `basarim_isle`'ye bir satır). Kasa rekoru ve görkem geçmişi sayar, diğerleri bu sürümden itibaren. Bekleyen ödül sayısı sekmede. |
| v0.267 | **Düello odası** (kullanıcı isteği: sohbet arasında kaybolmasın, ticket gibi): `/düello` yalnız iki oyuncunun gördüğü `⚔️ad-ad` kanalını açar (`bot/duello_oda.rs`, `destek::ozel_kanal_ac` ortak). Sonuçtan **3 dk** sonra silinir, rövanşta süre baştan; vazgeçilince 20 sn, cevapsızsa davetle. Ana kanalda tek satır kalır, skorla güncellenir. Kanal izni yoksa düello olduğu yerde. **İstatistik** (`istatistik.rs`): 8 oyunun sonucu `oyun_sonucu` ile deftere, düellolar tek tek zarlarıyla (`salon_duello`); `/istatistik [kişi]` kartı, Altın Salonu → İstatistik sekmesi (rakibe tıklayınca onun karnesi). Süren okey/emlak'tan kalkan kaybetmiş, poker oturum oturum sayılır. Sayım bu sürümden başlar. **`/profil [kişi]`** kartı (`bot/profil.rs`): seviye, rozetler, sayılar, kapak vitrini. Sunucu 0.51 |
| v0.268 | **Oyunlar tam ekran** (sunucu 0.52): Altın Salonu'nda "Şans Oyunları" ve "Oyun Masaları" sekmeleri tek "Oyunlar" menüsü oldu (`OyunMenusu.svelte`, yedi resimli kart). Karta basınca `OyunSahnesi.svelte` pencerenin tamamını kaplar: solda üstte yalnız "‹ Oyunlar" (Esc de döner), her oyunun kendi mekânı (perdeli slot salonu, şömine ışığında ahşap masa, yarım ay blackjack çuhası, lambalı poker/okey, bordo rulet, gece şehri). Slotun makaraları gerçekten akar ve sırayla durur, kolu çekilir, ödeme tablosu ve son çevirişler yanındadır; ortak bahis çubuğu `BahisCubugu.svelte`. `Masalar.svelte` kaldırıldı. **Hız:** uzun listelerde yalnız görünen satırlar çizilir (`SanalListe.svelte`: şarkılar, kapaklar, videolar, indirme sırası, çalma sırası, futbol transferleri), kart ızgaralarında `.tembel` (content-visibility). 3 kat yavaşlatılmış işlemcide 900 şarkı 10→41, 2.500 transfer 16→49, sıra 29→51 kare/sn. **Silinen klasör:** çalma listesinin klasörü bütünüyle silinince kayıtları da kalkar (`is_gone`); çıkarılmış diskteki dosyalara dokunulmaz. **Sesle yazma:** whisper.cpp kartı bulamayınca sessizce işlemciye geçiyordu; artık günlüğünden doğrulanır, kullanılan kart ve model ayarlarda ve her diktede yazar; flash attention açık; "En doğru (tam boy)" modeli; NVIDIA parçası için "Güncelle"; model oyun yokken 2 saat bellekte kalır. **Sunucu:** güncellemeye açılıştan 5 sn sonra bakar, "Sürüm güncel" yazar. |
| v0.269 | **Poker gerçek masada:** oval çuha, oturan hep altta ortada, ötekiler sıra yönünde çevrede; önlerinde bahis fişi, sıradakinin süresi resminin çevresindeki halkada; olaylar solda, ipucu sağda köşede. **Oyun sesleri** (`oyunSes.ts`, dosyasız, Web Audio): kart, fiş, taş, zar, para, makara, sıra sende, kazanma; Oyunlar menüsündeki "Oyun sesleri" ile kapanır (`salon.ses`, başta açık). **Sesle yazma** (`dictation/sound.rs`): 70 Hz altı uğultu süzülür, 1,5 sn'den uzun aralar 0,8 sn'ye iner, kısık ses yükseltilir; mikrofon belirgin biçimde kısık, patlıyor ya da gürültülüyse bir kez kartla söylenir ve o diktenin altında yazar; bitiş sesi kayıt kapandıktan sonra çalar (son sözcüğe karışmasın). Notlar, Oturumlar, Ders Kaydı ve Ses Paneli'nin müzik seçicisinde görünmeyen satırlar çizilmez. |
| v0.270 | Discord'da `/blackjack <bahis>` (sunucu 0.53): kurallar, sınır (10–100.000), kasa ve süren el uygulamadakiyle ortak; uygulamada başlanan el Discord'da, oradaki burada bitirilebilir. 840×530 çuha masa: üstte Kâhya Rıfat, altta oynayan, ortada sonuç; takım işaretleri çizilir. Düğmeler Kart / Dur / İkiye katla, bitince "Yeni el" (aynı bahis); yalnız oynayan basabilir, kart yerinde yenilenir. Süren el varken yeni bahis düşmez. Uzaklaştırılan yeni el açamaz ama yatmış bahsin elini bitirebilir. |
| v0.271 | **Sunucunu arkadaşlarına aç** (sunucu 0.54): CGNAT arkasında port açmadan. Kontrol Odası → Topluluk'ta yalnız yöneticinin gördüğü anahtar (başta kapalı, seçim hatırlanır); sunucu Cloudflare'in resmî `cloudflared` programını indirir ve hesapsız geçici `https://….trycloudflare.com` adresi alır (`tunel.rs`; yalnız kendi kapısına yönlenir, bağlantı koparsa yeniden kurar). Sunucu kendini güncellerken `cloudflared` açık kalır, adres değişmez; bilgisayar yeniden başlayınca değişir. **`/davet`** (Sunucuyu Yönet yetkisi): kalıcı kart; Bağlan'a basana o anki adresi ve 15 dakikalık, tek kullanımlık giriş kodunu taşıyan gizli bağlantı. `/baglan` sayfası `gmid://` ile GMID Tool'u açar, uygulama adresi gösterip onay ister; yedek yol: Davetle bağlan kutusu. Dışarı açıkken girişte botun bulunduğu Discord sunucusuna üyelik aranır (`DISCORD_SUNUCU_ID` varsa o). Uygulama yalnız GMID adresi, `*.trycloudflare.com` ve kendi bilgisayarıyla konuşabilir. Kaldırıcı `gmid://` kaydını siler. |
| v0.272 | **Sorun raporu doğrudan yöneticiye** (sunucu 0.55, `rapor.rs`): giriş yapmış kişi Kontrol Odası → Hakkında → Sorun bildir'den yazıp **Yöneticiye gönder**'e basar; açıklama, sürüm/Windows satırı ve seçerse günlüğün son 400 satırı bağlı olduğu sunucuya gider (dosya olarak hazırlama yolu durur). Yöneticiye bildirim düşer; Kontrol Odası → Topluluk'ta **Gelen sorun raporları**: günlüğü aç, kopyala, çözüldü (yollayana haber gider), sil. Kişi başı günde 10; 90 gün ve en çok 200 rapor saklanır. Günlükteki kullanıcı klasörü yolu artık düz bölü ve çift ters bölüyle yazılmışsa da gizlenir; "İ" geçen satırlardaki kayma düzeltildi. |
| v0.273 | **İki kullanıcılı deneme düzeltmeleri** (gerçek sunucu, tünel gibi gecikmeli ve kopan bağlantı): yollanan mesaj sunucu cevabını beklemeden görünür (soluk, onaylanınca tam); bağlantı kopup gelince açık sohbet yenilenir, arada yazılanlar kaybolmaz; Akış ekrandayken gelen beğeni ve yanıtlar rozette birikmez; başka oyunun masasında oturan kişi lobide "Okey masasında oturuyorsun" uyarısını, **Masaya dön** ve **Masadan kalk** düğmelerini görür (önceden yalnız kısa bir hata çıkıyordu). |
| v0.274 | **Davetle ilk kez gelen arkadaş** (sunucu 0.55.1): davet bağlantısıyla açılışta önce davet penceresi, sonra tanıtım turu görünür (ikisi üst üste binmiyordu ama davet kapanınca turu da kapatıyordu); giriş yapmamış kişinin Topluluk ekranında **Arkadaşın mı çağırdı?** kutusu (`DavetKutusu.svelte`, ayarlarla ortak); sunucuya ulaşılamayınca teknik ağ hatası yerine ne yapacağı yazar; davet kartı ve sayfası eski sürümü de anar. Turnuvada kazananı seçmek iki tıklama ("Kazandı mı?"): yanlışlıkla üst tura çıkarmaz. |
| v0.275 | **Dinleme odası internet üzerinden** (sunucu 0.56.0): sunucu saati gidiş-dönüş süresinin ortasına göre ölçülür (3 ölçümün en kısası, 5 dakikada bir); kayma 2 saniyede bir denetlenir, 1,2 saniyenin altındaysa hız en çok %5 değiştirilerek kapanır, üstündeyse atlanır (10 saniyede en çok bir). Geç hazır olan DJ şarkıyı herkeste başa döndürmez. Bağlantısı kopan kişinin odadaki yeri 45 saniye bekler (`KOPMA_PAYI`; önce anında atılıyordu). Giriş mesajı gecikince sunucu "Giriş geçersiz" demez, uygulama da bu iletide anahtarı sınamadan çıkış yapmaz. |
| v0.276 | **Sunucu yeniden başlayınca oda dağılmaz** (sunucu 0.57.0): açık dinleme odaları (üyeler, sıra, konum) iki saniyede bir değiştiyse `sunucu_ayar` tablosuna yazılır, 10 dakika içinde yeniden açılırsa geri konur; 75 saniyede dönmeyen üye çıkarılır (`oda::sakla`). Şarkı bağlantı kopukken bittiyse uygulama bağlanınca yeniden bildirir, oda takılı kalmaz. **Uyku engeli:** dışarı açıkken yöneticiden başka bağlı biri varsa Windows uykuya geçmez (`SetThreadExecutionState`; ekran kapanabilir), son arkadaş çıkınca kalkar. |
| v0.277 | **Bot Discord sunucusunu kendisi toparlar** (sunucu 0.58.0). Yeni sürümle ilk bağlanışta bir kez kendiliğinden, sonra `/kur düzenle` (yönetici) ile (`bot/toparla.rs`; işaret `sunucu_ayar` tablosunda `toparla-surum:<sunucu>`): eksikler kurulur; 🏰 GİRİŞ en üste, hoş-geldin içinde ilk sıraya alınır; GMID kanalları kendi kategorilerine taşınır; kategorisiz kanallar (Discord'da hep en üstte durur) SOHBET'e, kurallar/duyuru GİRİŞ'e iner; karşılama yazısı yoksa konur. Kategori sırası: GİRİŞ, DUYURULAR, SOHBET (yeni), OYUN, meme/geek, Sosyal Medya, İÇERİK ÜRETİCİ, DESTEK, YETKİLİ, sonra gerisi. **Silme onaylı**: botla ilgisi olmayan kanal, kategori ve roller #yetkili-sohbet'te tek kartta listelenir (son mesaj zamanıyla), "Kalsın" seçimi, "Listedekileri sil" ve "Hepsi kalsın"; yalnız Yönetici izinli basabilir, eski kart silmez, adı değişen ya da içinde biri olan atlanır. Önerilmeyenler: topluluk sunucusunun zorunlu kanalları, AFK, kural/duyuru/müzik adlı kanallar, açık talepler, düello ve oda kanalları, yetkili/bot/ilgi/içerik rolleri, botun üstündeki roller. Silinenlerin ayarı saklanır, "Geri aç" aynı ad ve izinle boş olarak yeniden açar (mesajlar gelmez). **#sunucu-durumu** (`bot/oyun_durum.rs`): `topluluk/sunucular.json` listesindeki sunucular 2 dakikada bir sorulur (A2S, Minecraft), tek mesaj güncellenir: açık/kapalı, oyuncu, harita, adres, GMID Tool sunucusunun dışarıya açık olup olmadığı. |
| v0.278 | **Discord'un kendi giriş ekranı** (sunucu 0.59.0, `bot/giris.rs`). Kullanıcı isteği: girişte kuralları okuyup onaylama ve ilgi alanı seçme, ardından #hoş-geldin'deki rol paneli. Yeni `#kurallar` kanalı (hoş-geldin'in altında; 8 hazır kural, kullanıcının kendi yazdığı varsa dokunulmaz ve onayda onlar çıkar). Topluluk özelliği kapalıysa açılır (onaylı e-posta, medya taraması, bildirim yalnız etiketlenince). Kural onayı: `PATCH /guilds/{id}/member-verification` — Discord belgelerinden kaldırılmış uç; `form_fields` dizi ve yazı olarak denenir, sonuç sunucunun `MEMBER_VERIFICATION_GATE_ENABLED` özelliğinden doğrulanır, açılmadıysa onay ilk **zorunlu soru** olur. İlgi alanları: `PUT /guilds/{id}/onboarding` (belgeli), 8 rol; herkese açık kanalların hepsi varsayılan kanal (yoksa yeni gelen göremez); Discord şartı en az 7 kanal, 5'i yazılabilir. Yöneticinin kendi soruları korunur, soru ve seçenek kimlikleri yeniden kurulunca aynı kalır. Yeni sürümle bir kez kendiliğinden (0.58 ile toparlanmışsa yalnız kurallar kanalı eklenir, silinen kanallar geri açılmaz), sonuç yetkili-sohbet'e yazılır. `/kur giriş` yeniden kurar, `/kur kurallar` pencereden düzenler. Botun resmi hiç yoksa her bağlanışta yeniden yüklenir. |
| v0.279 | **Botun yeni yüzü ve adı** (sunucu 0.60.0). Profil resmi, GMID AI Butler çiziminden esinlenen kâhya: gece mavisi yüz, altın saç, bıyık ve monokl, arkada kale kuleleri ve şömine ışığı, altın halka; papyon küçük ve koyu, üstünde silik oyun kolu tuşları (kullanıcı: büyük altın papyon sırıtıyor). Kaynak `assets/marka/gmid-bot-kahya.svg`, bota gömülen `sunucu/varlik/bot-avatar.png` (512 px). Adı bir kez **GMID - BOT** yapılır (`PATCH /users/@me`), sonradan elle değiştirilirse dokunulmaz. |
| v0.280 | **Oyunlar tek tıkla masada** (sunucu 0.61.0). Rulet, Okey, Poker ve Emlak doğrudan masayı açar: açık masa varsa izlenir, yoksa boş masa gösterilir; oturmaya masada karar verilir (`OdaMasasi`, `MasaKapisi`; sunucu oda listesinde boş masa görünümünü `bos` ile verir). **Slot kolu** tutulup aşağı çekilir, yarıda bırakılırsa yaylanıp döner, dibe inince çevirir. **Rulet:** fişler sürüklenip bırakılır, masadaki fiş taşınır ya da dışarı atılıp geri alınır; araya koyma: ikili 18, üçlü 12, dörtlü 9, altılı 6 kat (`n:1-2`, hamle `tasi`). **Blackjack:** 1.000.000 elle ölçüldü: oyuncu %43,5, berabere %8,35, krupiye %48,15, geri dönüş %99,55; oranlar doğru. Hamle önerisi (kapatılabilir) ve oturum skoru eklendi, ölçüm test olarak duruyor. **Malikâne Emlak:** her semte resim, parşömen kareler, ortada büyük tapu ve Kâhya kartı, köşk dikilebilen kare parlar, satış yalnız kareye tıklayınca. |
| v0.281 | **Uygulama sadeleşti.** Ad listesi, menü, başlık ve arama tek yerden (`nav.ts`; eski adlar aranınca bulunur). **Kısa menü:** 9 giriş + altta Yenilikler ve Ayarlar; açılır alt liste yok, bölümler her sayfada aynı yerdeki sekme satırında (`SayfaSekmeleri`), küçük bölümler sayfa başındaki ikinci satırda. **Menüyü düzenle:** sürükle (pointer), gizle, sıfırla; eski uzun menü anahtarı (`ui.menu.eski`, `ui.menu.duzen`). **Yenilikler** sayfası ve güncellemeden sonra bir kez kart; yeni yerlerde ilk girişe kadar nokta (`yenilikler.ts`: HER SÜRÜMDE EN ÜSTE GİRİŞ EKLENİR). **Arama** (`arama.ts`): günlük söz, ek ve yazım hatası toleransı, boş dönmez (75 sözde 37 boş → 0); `eylemler.ts` ile sayfa açmadan iş: sayaç, hatırlatıcı, not, mikrofon, Oyun Modu, bilgisayarı zamanla kapat, klip. **Dosya** ekranı: bırak, türüne göre işler çıkar (`handoff` artık birden çok dosya ve hedef biçim taşır). |
| v0.282 | **Yılbaşı malikânesi, "şu an" Giriş, 7 başlıklı Ayarlar, kısa ve okunur yazılar.** *Yılbaşı* (`yilbasi.svelte.ts`, 15 Aralık–6 Ocak, `ui.yilbasi` ile kapanır): Giriş'te kar, ışık ve kale (`KaleSahnesi`), şöminede çelenk ve çoraplar; hediye ve gece yarısı kutlaması sunucudan. *Giriş Salonu:* dört kutu (Şu an içeride, Kaldığın yer, Sırada, Yeni); son çalınan `media.son`da. *Ayarlar:* 7 başlık + başlık içinde sekmeler, adresler (`settings/<sekme>`) değişmedi; az kullanılanlar `Gelismis.svelte` ile kapalı gelir. *Yazı kuralı:* ekranda tek cümle, gerisi `<Bilgi>` ("?") içinde; metin en az **12 px** (yalnız SVG çizimindeki tabela ve rulet sayıları hariç). Uyarı, izin ve gizlilikle ilgili cümleler "?"nin arkasına saklanmaz. |
| v0.283 | **İlk açılışta tek seçim; kalabalık ekranlar sadeleşti.** *İlk açılış:* beş adımlı tur kalktı; tek soru "Ne için kullanacaksın?" (altı resimli kart, `OdaResmi.svelte`), seçilenler menüde, kalanlar gizli; menünün altında "N yer gizli · düzenle" hep görünür. *Tek sağ tık menüsü* (`sagMenu.svelte.ts`, `SagMenu.svelte`): kartın ⋯ düğmesi ve sağ tık aynı listeyi açar; silme menü içinde ikinci tıkla onaylanır. **Kural: kartta en çok iki düğme, onlar da üstüne gelince; gerisi menüde.** Ekrandaki düğme sayısı: Klipler 48→7, Format 51→23, Notlar 43→17. *Not düzenleyici:* biçim araçları seçimin üstünde çıkar, diğerleri "Ekle"de; nota yalnız tıklamak artık notun tarihini değiştirmez. |
| v0.284 | Zil: üst çubukta tek liste (`zil.svelte.ts`, `Zil.svelte`); cevap bekleyenler üstte ve Temizle ile gitmez, 3'ten çok indirme/ücretsiz oyun tek satır. Sunucu bildirimleri 14 gün saklar (`bildirim.rs`, `GET /api/bildirimler`, sunucu 0.63.0). Oyun içi panel: kartlar sıralanır/gizlenir (`panel.kartlar`), boş kart yer kaplamaz. |
| v0.285 | Birlikte seç (`sec.svelte.ts`, `BirlikteSec.svelte`, sunucu `sec.rs` 0.64.0): tek pencere, oyun için ocak ışığı, film için perde. Üç oy hakkı, eşitlikte kura, kazanan spot ışığında. Liste yalnız katılınca o oylamaya gider, bellekte en çok 3 saat; profilde zaten paylaşılan oyun/izlenecekler katılmadan da görünür. Kapağı olmayan her şey adına göre sabit renkte. |
| v0.286 | Karakter sesleri (Ses Değiştirici): boşken portreli tek davet, form tek kutu, parçalar dinle/seç/sil kartları; canlı ses dönüşümünün henüz olmadığı açıklamada açıkça yazar. Sanal kablo: 4 adımlık yazı yerine Kur düğmesi, indirme çubuğu, sonra tek Discord adımı. |
| v0.287 | Oyun Haberleri: Steam dışı üç oyun aramanın altında kendi renginde tek tıklık şerit; kart kapağı son duyurunun görseli, görsel yoksa oyunun renginde geçiş. |
| v0.288 | **Futbol, gerçek ESPN verisiyle denetlendi.** Site tarih aralığını artık reddediyor (400): maçlar ay ay alınır, dün/bugün/yarın günlük listeden tazelenir. Türkiye Kupası ESPN'de yok, kaldırıldı; Avrupa elemeleri (tem–ağu) ve milli turnuvalar eklendi. `is_fav` yalnız takım kimliğine bakar: Süper Lig'den eklenen favorinin Avrupa maçı bildirilmiyordu. Adlar `src-tauri/assets/takim-adlari.txt` (uygulama ve sunucu ortak). Bot 9 turnuvaya bakar: Süper Lig 2 dk'da bir; diğerleri bizim takımların maçı yakın/oynanıyorsa 2, değilse 10 dk'da bir; gün Türkiye saatiyle 04.00'te değişir (gece yarısını geçen maç yarıda kalıyordu). Ses Paneli motoru durunca varsayılan mikrofon kablo ise gerçek mikrofona alınır. |
| v0.289 | **Yapay zekâ uşak** (`sunucu/src/bot/usak.rs`, sunucu 0.67). `GMID_YZ_ANAHTAR` yoksa komut kaydedilmez, seslenişe yanıt verilmez. Anahtar `gsk_` ile başlıyorsa Groq, değilse Google (ikisi de OpenAI uyumlu adres). Model listesi servisten alınır (12 sa), en yeni Flash → Flash-Lite sırasıyla en çok 4 model denenir: 429/503'te 90 sn, 400/404'te 6 sa atlanır; böylece bir model kaldırılınca kod değişmez. Sınırlar: kişi başına 4 sn ara ve günde 40, toplam günde 200 (`GMID_YZ_GUNLUK`). Dışarı yalnız uşağa yazılan mesaj ve o kişiyle son 8 satır gider; ad ve kimlik gitmez, etiketler "(biri)" olur; konuşma bellekte 20 dk. Kişinin ilk yanıtına gizlilik satırı eklenir. Yanıt kimseyi etiketleyemez. Sesleniş = metinde @bot ya da uşağın yanıtına cevap; duyurulara cevap sayılmaz. Windows'ta env dosyasının sonuna boş `GMID_YZ_ANAHTAR=` satırı bir kez eklenir. |
| v0.290 | Ölçüm (tarayıcıda, yazılımla çizim, 1600×900, 60 Hz; çizim+ekran kartı sürecinin bir çekirdeğe oranı, önce → sonra): Giriş Salonu %37 → %23, Film & Dizi %40 → %4, Futbol %25 → %8, Sayaç %22 → %7, Sunucular %20 → %5, Altın Salonu %24 → %4, Profil %18 → %3, müzik çalarken %40–50 → %20–25; pencere arkadayken Giriş Salonu %37 → %3. Eski hareketler ekranın Hz'iyle artıyordu (144 Hz'de 2,4 kat), yeniler artmaz. Kurallar: hep süren süs yalnız dönüşüm/saydamlık oynatır, ışıltılar steps() ile kademeli; gölge, renk, yükseklik, filtre ve background-position oynatılmaz; kar tek tuvalde 30 kare; sürekli görünen parçada backdrop-filter yok; her karede state yazan döngü yok (oynatıcı 4 Hz, kelime işaretleme 30 Hz). dinlen.ts odak gidince yalnız sonsuz animasyonları durdurur. Klip: Otomatik = ekran Hz'inin 90'ı geçmeyen tam böleni (144→72, 240→80, 60→60); yük kare sayısıyla doğru orantılı, eşit aralık bozulmaz. Gerçek ekran kartında ve oyunda ölçülmedi. |
| v0.291 | Klip kaydının oyuna etkisi oyunda ölçülür (etki.rs): PresentMon ile açık 12 sn, kapalı 24 sn, açık 12 sn; her geçişte 4 sn beklenir. Karar: %3 altı yok, %8 altı az, üstü belirgin; iki açık ölçüm %12'den çok oynarsa belirsiz; ikisi de ekran hızındaysa sınır. Kayıt test boyunca askıya alınır ve sonunda her durumda geri gelir. libx264'e düşen kayıt düşük öncelikle, Otomatik'te 30 karede çalışır; seçim 5 dakikadan eskiyse yeni kayıtta ekran kartı yeniden denenir. |
| v0.292 | Whisper ve toparlayıcı sunucuları oyun açıldığından beri kullanılmadıysa 30 sn sonra kapanır (önceden 5 dk boş kalması beklenirdi), oyun bitince ve ön yükleme açıksa yeniden ısınır. Oyunda, model hazır değilken küçük modelin kararsız kaldığı sesli komutlar Whisper'a sorulmaz. Oyunda dikte kullanılırsa model son kullanımdan sonra 5 dk hazır kalır. |
| v0.293 | Hikâye YilHikayesi.svelte: tam ekran, sağ/sol ok, Esc; verisi olmayan oda atlanır; hareketler bir kez oynar. Çizim ozetKart.ts'e taşındı, Wrapped ekranı ve hikâyenin son sayfası aynı kartı çizer. 15 Aralık – 31 Ocak arası Giriş Salonu'nda "Yeni" listesinde görünür ve ekran yıl özetiyle açılır. Aylar (ya da günler) mumla, saatler kadranla gösterilir. Süreç yolları önbelleğe alınır; 5 saniyede bir yalnız yeni süreçler açılır. |
| v0.294 | Neden: v0.290'ın kare hızı sınırı yalnız Otomatik'te geçerliydi; elle 144/240 ya da "tüm ekranlar" seçiliyken kayıt oyunda tam yükle, üstelik normalin üstü öncelikle çalışıyordu. Hafif kip (varsayılan): oyun açılınca kayıt yeniden başlar; tek ekran (tüm ekranlar seçiliyse oyunun ekranı), Hz'in 75'i geçmeyen tam böleni, gfxcapture içinde 1080p'ye küçültme, NVENC'te 30 Mbit üst sınır, normal işlemci önceliği. Oyun kapandıktan 5 dk sonra seçilen ayarlara döner (yeniden başlamak halkayı siler). oncelik.rs: D3DKMTSetProcessSchedulingPriorityClass ile yalnız GMID'in ffmpeg'i ve WebView2 süreçleri ekran kartında normalin altına iner; oyun içi panel açılınca pencereler normale döner. Oyuna ve başka programlara dokunulmaz. Ana sürecin işlemci önceliği düşürülmez (klavye dinleyicisi orada). |
| v0.295 | sunucu/src/odul.rs hesaplar, bot/odul.rs sahne kartını çizer (kırmızı perde, altın çerçeve). 31 Aralık 20:00 TR'de kesinleşir; bilgisayar kapalıysa 7 Ocak'a kadar ilk açılışta. En az 3 kişi ve 2 ödül yoksa tören yapılmaz. Bot kendiliğinden her sunucunun sohbet kanalına bir kez, uygulamada akışa bir kez yazar. Yalnız kişilerin toplulukta zaten paylaştıkları sayılır. |
| v0.296 | FPS: PresentMon zorla kapatılınca (schtasks /end) Windows'taki GMIDPanel izleme oturumu kapanmıyordu; yeni 'GMID FPS Kapat' görevi (logman stop) ve açılışta ControlTraceW ile temizlik. İzin yoksa 'Yeniden başlat' bildirimi. Eski görev artık kullanılmaz; Performance Log Users grubunda olmayan kullanıcı FPS ölçümünü bir kez yeniden açar. uyku.rs: oyun açıkken gizli, küçültülmüş ya da öndeki pencerenin tamamen örttüğü WebView2 pencerelerine 2 sn sonra SetIsVisible(false); gösterilince hemen uyanır. İkinci ekranda görünen pencere uyumaz. Panelde nvidia-smi saniyede bir değil 3 saniyede bir. Oyunda klip klasörü taraması 15 sn yerine 60 sn. Kütüphanede olmayan tam ekran oyun da oyun sayılır (procs::tam_ekran_oyun; tarayıcı, oynatıcı ve büyütülmüş sıradan pencereler hariç), ama "yalnız oyunda" klip kaydını tek başına başlatmaz. Oyunda Ctrl+Alt basılınca görünmez dikte penceresi önceden açılmaz. yuk.rs: yalnız GMID süreçlerinin işlemci ve ekran kartı payı. Ajanda: AgendaTabs başlığın yanında (sekme çizgisi yerine), notta sabitle/kopyala/yazdır/yapıştır/sil simgeleri; ⋯ düğmesi kalktı, sağ tık menüsü duruyor. |
| v0.297 | Oyunda (oyunda.rs, Oyunda.svelte): `oyunda.hafif` ayarı, varsayılan kapalı. Açıkken oyun boyunca klip kaydı durur (klip ayarı değişmez), Vosk dinleyicisi kapanır (özür dinlemesi hariç), inen dosyalar duraklar ve `oyunda.indirmeler`e yazılır (GMID kapanırsa sonraki açılışta sürer), sıradakiler bekler; uyuyan pencereler WebView2 bellek hedefini düşürür. Rapor: iki kipte de oyunun 1. dakikasından sonra dakikada bir 3 saniyelik ölçüm (yuk.rs), ortalaması `oyunda.son`. Yalnız GMID'in kendi süreçleri ölçülür, bilgisayardan çıkmaz; tek satır özeti günlüğe yazılır. |
| v0.298 | Oyun sonu özeti (oyunSonu.ts, giris/OyunSonu.svelte): son oturum 10 dk'dan uzunsa ve 12 saatten yeniyse Giriş Salonu'nda, açık oyun yokken görünür; × ile kapatılınca (`home.oyunSonu`) aynı oturum için bir daha çıkmaz. 10 dk'dan kısa aralar (çökme) tek oturum sayılır. Rekor rozeti son 60 güne bakar, en az üç oturum daha ister. Kendiliğinden pencere ya da bildirim açmaz. |
| v0.299 | Oyuna hazır mı (hekim.rs, Hekim.svelte): yalnız kullanıcı "Kontrol et"e basınca çalışır, kendiliğinden hiçbir şey değiştirmez. Okunamayan satır gösterilmez. Düğmeyle değişen iki ayar: Xbox arka plan kaydı (HKCU GameDVR HistoricalCaptureEnabled=0) ve güç tasarrufu planı → Dengeli; öbürleri Windows'un kendi sayfasını açar. Ekran kablosu uyarısı yalnız pilsiz bilgisayarda (dizüstünde bu bağlantı olağan). RAM'in etiket hızı parça kodundan tahmin edilir, ekranda yanılabileceği yazar. Öbür programların adı ve yükü saklanmaz, günlüğe yazılmaz, dışarı gönderilmez. |
| v0.300 | Sunucunun Windows'la açılması (sunucu 0.69, acilis.rs): GET/POST /api/acilis, yalnız yönetici; varsayılan kapalı. Kullanıcının başlangıç listesine (HKCU Run, "GMID Sunucusu") tek satır yazılır, kapatınca silinir. Komut çalışma klasörünü de verir (gmid.db orada aranır). Program taşınırsa satır açılışta yenilenir. Kapı (8780) artık bottan önce alınır: ikinci kopya bota bağlanmaz. |
| v0.301 | Eklenti eşleştirmesi: bütün tarayıcılar ve Chrome hesapları aynı anahtarı kullanır (bridge.rs try_pair var olanı verir); eskiden yeni eşleştirme anahtarı değiştirip ilk hesabı koparıyordu. Bağlantıyı kaldır hepsini keser ve düğmede bu yazar. Bağlıyken de klasör ve kurulum adımları tek tık uzakta. |
| v0.302 | A4 Sayfa (Fotoğraf sekmesi; Sayfa.svelte, photo/sayfa.ts): ölçüler mm. Eklenen taramanın boş kenarı kırpılır (geri alınabilir, ekranda haber verilir); oranı 85,6/54'e %5 yakınsa gerçek kart boyu, değilse dosyadaki dpi, o da yoksa 9 cm. PDF uygulamanın içinde yazılır (PDF motoru inmez): her resim ayrı JPEG, en çok 400 dpi. Resimler saklanmaz, bilgisayardan çıkmaz. Kaydedilen PDF'i açma komutu yalnız var olan .pdf dosyasını açar. |
| v0.303 | A4 Sayfa kenar bulma: belirgin (16) ve hassas (taramanın gürültüsüne göre 5-16) iki eşik. Belirgin bölge kart oranındaysa o; hassas bölge de kart oranında ve 1,25 kattan büyükse o (yazıların kapladığı yer rastlantıyla kart oranında olabilir). |
| v0.304 | A4 Sayfa kart bulma (photo/sayfa.ts kartBul): renge bakmaz; 85,6/54 oranında, kenarlarında boydan boya çizgi olan ve yazıların %88'ini içine alan dikdörtgeni arar. A4 biçimindeki ya da dpi'ı bilinen taramada kartın piksel boyu bellidir, önce o aranır. Netleştir: parlaklık aralığı açılır + keskinleştirme (0,2 mm), yalnız kart bulununca kendiliğinden açılır. PDF'te 300-600 dpi. 220 dpi altı tarama uyarılır. |
| v0.305 | Tara (src-tauri/src/tara.rs + tara.ps1, photo/Tara.svelte): WIA, PowerShell betiğiyle ayrı işlemde (sürücü takılırsa kapatılır, 3 dk sınır, Durdur). Kimlik: köşeden 130x130 mm, 600 dpi; kart bulunamazsa bütün cam 300 dpi. Belge: 210x297 mm, 300 dpi, kırpılmaz. Aygıt istenen dpi'ı kabul etmezse 300, 200'e iner. BMP başlığına gerçek dpi yazılır. Geçici klasör okunur okunmaz silinir; günlüğe yalnız hata kodu gider. |
| v0.306 | **LFG:** kart resmindeki boş koltukta numara yazar, işlem alttaki aynı numaralı yeşil düğmededir (Discord resme tıklatmaz). Kanalın en altında kalıcı panel durur (`bot_lfg_panel`); sorular pencerede (modal) açılır, kanalda iz bırakmaz. Aşamalar: aranıyor (30 dk hareketsizse sorulur) → onay (sarı, 5 dk) → kapandı (5 dk sonra silinir). Giriş çıkış süreyi yeniler. Sahibe en çok 10 dakikada bir ses odasının sohbetinden seslenilir; dakikada bir ilan. **Canlı altyazı:** oturum yeniden başlayınca yazılmış yerler korunur; ses akışı koparsa yeniden bağlanılır; çeviri izlenen yerden başlar ve ayrı döngüde denenir, dil değişince yalnız çeviri yenilenir; arkadaki sekme öndekinin oturumunu kesmez. |
| v0.307 | **Discord düzeni, duyuru afişi, iki müzisyen** (sunucu 0.71). `duzen::KATEGORILER` sırası: giriş, duyuru, içerik, sosyal, yetkili, destek, sohbet, meme, oyun; `plan()` aynı sırada. Yeni ögeler: `oyun-sohbet`, `➕ Sohbet Odası Kur` (adında 'sohbet' geçen kur kanalı; oda aynı kategoride, 💬 ile açılır), `➕ Oda Kur` şablonda `➕ Oyun Odası Kur` oldu (eski adlı kanal da sayılır). genel/yetkili/içerik-sohbet için yalnız en iyi eşleşen tek kanal şablondadır, benzer adlı ötekiler `/kur öneri` ve `/kur düzenle` listesine düşer. `konu(ad)`: kanal açıklaması, yalnız boşsa yazılır. `toparla::SURUM` 3: eski sunucu bir kez kendiliğinden sıralanır, yalnız `SONRADAN` listesindeki yeni kanallar açılır, hiçbir şey silinmez, yetkili kanalına bilgi yazılır. Afiş (`afis.rs`, 1200×600 JPEG): oyun görseli + koyu perde + altın etiket + üstü çizili fiyat; görsel inmezse altın zemin. Kart düğmeleri bağlantı düğmesidir (Discord yalnız http kabul eder, steam:// olmaz). `Bot.muzikler`: 0 ana bot, 1-2 yardımcılar (`GMID_MUZIK2_TOKEN`, `GMID_MUZIK3_TOKEN`; `yardimci.rs` yalnız ses için küçük bir bağlantı); `muzik::sec`: aynı odadaki, sonra boştaki, sonra dinleyeni kalmayan. Panel ve komutlar hep ana bottandır, düğme hangi panele basıldıysa o müzisyeni yönetir. |
| v0.308 | Oyun masalarında ayar ve masa listesi masanın üstüne binmez: ortak `MasaYani` paneli sağda (ayaktayken hep açık, oturunca Masalar düğmesiyle). Eski lobi ızgarası ve ortadaki kapı kartı kalktı. Sürükleme HTML5 ile değil işaretçi olaylarıyla yapılır (Tauri penceresi HTML5 bırakmayı yutar). Adım adım pencereler sabit boyda olur, dışına tıklamak kapatmaz. |
| v0.309 | Puanlarım: vitrin (en yüksek puan + özet), üç görünüm, puan halkası, filtre kutusu isteğe bağlı açılır. Künye bileşeni (Kunye.svelte) Puanlarım ve Kütüphane ayrıntısında ortaktır; firmalar Steam'den, kişiler Vikipedi oyun kutusu ve Wikidata'dan, eksikler kalemle elle. Çark: modlar üstte tam satır, solda 268 px pencere, sonuç kartı çarkın üstüne biner (çark küçülmez). Menü: Film ve Dizi ayrı giriş; Müzik ve Video = Müzik, Videolarım, İndirici. |
| v0.310 | Künye kaynağı 'çok istek' dediğinde Retry-After kadar beklenir, en çok 5 deneme; olmazsa oyun sonraki açılışa kalır. |
| v0.311 | yuk.rs Olcum::herkes oyunun 1. dakikasından sonra dakikada bir; oyunun kendisi (kütüphane süreçleri, tam ekran program) sayılmaz. Öbür programların adları yalnız bellekte durur, ayara ve günlüğe yazılmaz. Karar eşiği %8 (oyunda.rs karar), bildirim en az 5 ölçümde. Sunucunun alt süreçleri (yt-dlp) artık sunucunun yüküne sayılır ve Windows'ta normalin altı öncelikle çalışır (sunucu 0.73.2). |
| v0.312 | Havai fişek kar tuvalinde çizilir (30 kare, pencere önde değilken durur), 31 Aralık 20.00 – 1 Ocak 06.00. Son 10 dakika saniye saniye sayılır (yilbasi.svelte.ts kalanSure, fisekli). |
| v0.313 | Bütün ekranlar 1366×768 ve 900×700 boyunda gezildi. `klipAdi.ts`: kaydedicinin verdiği tarihli dosya adı (NVIDIA, Xbox, Steam, OBS, GMID) ekranda "Klip · gün saat" olur; dosyaya dokunulmaz, kullanıcının verdiği ad hep öndedir. Kırmızı yalnız hata ve silme içindir: Fırsatlar'daki YENİ çerçevesi altına döndü. Görünür düğme küçükse tıklama alanı görünmez biçimde en az ~26 px'e büyütülür. Boş bekleme yerine sonucun geleceği yerler çizilir. |
| v0.314 | İki deneme hesabıyla gerçek sunucuda oynanarak bulunanlar. Rulet: kasa çipi, `geri_al` artık adım adım (sunucuda `adimlar`; taşınan fişin adımı da taşınır), ilk fişle oturunca yan liste kapanmaz ki tablo kaymasın. Boş masanın başındaki kişiye arkadaşının açtığı masa gelir. Slot kolu %75'te tetikler. Akış yazma kartı: ekler + Paylaş bir satır, arkadaş toplama işleri çizgi altında ayrı satır. Özel adlara hâl eki sunucuda `ekler.rs` ile ("Rıfat'a", "İki'ye"). Süreler ortak `kalan()` ile yazılır, sıfır parçalar atlanır. |
| v0.315 | İndirici ilk kez gerçek yt-dlp ve FFmpeg ile baştan sona denendi: `downloader/yerel_deneme.rs` yerel bir siteye ayrı sesli HLS (türü yazan, yarım yazan, hiç yazmayan), dublaj, altyazı, DASH ve bozuk dosya koyar (`cargo test yerel_deneme -- --ignored`). Tür yazmayan ayrı sesli yayında yt-dlp görüntüyü sesli sanıyor; tahmin yerine inen dosyaya bakılır (`eksik_ses`): ses akışı yoksa ayrı ses indirilip kopyalanarak eklenir. `medya_mi` açılmayan dosyayı reddeder. YouTube dışı listede adressiz satıra YouTube adresi uydurulmaz. |
| v0.316 | Hep üstte duran yarı saydam pencere, Windows'un tam ekran oyunu ekrana doğrudan vermesini (independent flip) engelleyebilir. `uyku.rs` `sabitleri_yerlestir`: oyun öndeyken aynı ekrandaki yapışkan not, hızlı not ve çizim tahtası oyunun arkasına alınır ve uyur; Alt+Tab'da ya da oyun bitince geri gelir. İkinci ekrandakilere, bildirim, panel ve alarma dokunulmaz. `panel::oyun_bitsin`: güncelleme, fırsat, takip, sürücü, kapak ve künye işleri oyun sürerken bekler (GMID öndeyse beklemez). Gol bildirimi, sunucu takibi ve hatırlatıcılar sürer. |
| v0.317 | Eklenti 1.14.0. Chrome, arka planı 30 sn boş kalınca kapatıyor ve yakalanan yayınlar siliniyordu; artık `chrome.storage.session`da da durur (diske yazılmaz, tarayıcı kapanınca silinir). Sayfa yenilenince eski liste sıfırlanır (rozet iki kat sayıyordu). İndirme sonrası kapanma sayacı yeni açılan paneli kapatmaz. Kendini yenileme: köprünün `/v1/ping` yanıtı klasöre tamamı yazılmış eklenti sürümünü verir (`eklenti`); eskiyse ve 30 sn istek yoksa `chrome.runtime.reload()`, aynı sürüm için bir kez. Geliştirici modu kapalıysa Chrome yenilenen eklentiyi açmaz, ama o mod kapalıyken paketlenmemiş eklenti zaten çalışmaz. Gerçek Chromium'da sahte film sitesiyle baştan sona denendi. |
| v0.318 | Dönüştürücü ilk kez gerçek FFmpeg ile bütün biçimlere karşı denendi (`convert_deneme.rs`, `cargo test convert_deneme -- --ignored`). MKV'ye yalnız görüntü, ses ve yazı altyazılar taşınır (MP4'ün altyazısı SRT'ye çevrilir, zaman kodu gibi veri izleri atılır). "720p" kısa kenar sayılır. Opus'un tanımadığı 5.1(side) düzeni 5.1'e çevrilir. H.265 MP4/MOV `hvc1` etiketiyle yazılır (iPhone açabilsin). |
| v0.319 | CSV ayracı ilk 20 satırda en tutarlı geçen işarettir: tırnak içi sayılmaz, eşitlikte virgül en sona kalır ("Çay;1,50"). UTF-16 ve "sep=;" satırı tanınır. Resimden PDF'e geçerken EXIF yönü resme uygulanır; yönü düz olan JPEG'e dokunulmaz (kalite kaybı yok). JPG'ye saydam yer her zaman beyaz geçer (`toBlob`). GMID arkadayken süs hareketlerinin durduğu ölçüldü: iş payı %0,1–0,9, dönen animasyon 0. |
| v0.320 | Açılışta veritabanı `kurtarma::ac` ile açılır. Bozuksa (yalnız SQLite "corrupt" ya da "not a database" derse; kilit ve izin hataları sayılmaz) dosya silinmeden `Yedekler\bozuk-….db` olur, en yeni sağlam yedek yerine konur ve kullanıcıya bir kez kart gösterilir. Son sefer yarıda kesildiyse (`-wal` kalmışsa) `quick_check` de çalışır. Günlük yedek önce `.part` adıyla yazılır. Geri yüklemede veritabanı yerine konamazsa eskisi geri gelir. |
| v0.321 | Sunucu 0.73.4: `yedek::ac` uygulamadaki `kurtarma::ac` ile aynı yolu izler (bozuk dosya `yedek/bozuk-….db` olarak kalır). Farkı: sağlam yedek yoksa boş başlamaz, hatayla durur; herkesin altını ve puanı sessizce sıfırlanmasın. |
| v0.322 | Aylık tekrarda asıl gün (`anchor_at`) saklanır. Kurtarmadan sonra yedekte olmayan ya da yedekten sonra değişen notlar `Notlar\*.md` kopyalarından alınır (`notes::kopyalardan_al`; yalnız otomatik kurtarmada, elle geri yüklemede değil). Resim temizliği .md kopyalarına da bakar. Not dosyası adları Windows gibi harf büyüklüğüne bakmadan karşılaştırılır ve kullanıcının kendi dosyasının üstüne yazılmaz. |
| v0.323 | Oturum süresi başlangıç–bitiş farkı değil, geçen turların toplamıdır (`Running::say`); iki tur arası 60 sn'yi geçerse (uyku, saat değişimi) sayılmaz. Arayüzdeki ve Discord'daki başlangıç anı da buna göre kayar. Süreç listesi bir an boş gelirse açık oyunlar kapanmış sayılmaz. |
| v0.324 | Kullanıcının dosyası kalıcı silinmez: klipler gibi indirilenler de `clips::win::recycle` ile Geri Dönüşüm Kutusu'na gider (260 karakterden uzun yol istisna). Klip birleştirme hatayla bittiyse dosya ancak süresi okunabiliyorsa kabul edilir; yoksa yarım dosyalar ve boş klasörü silinir. Disk dolması FFmpeg çıktısından tanınır (`util::disk_dolu`) ve düz Türkçe söylenir. |
| v0.325 | Süren ders her parçada `ders-yarim.json`a yazılır; not kaydedilince silinir, açılışta duruyorsa nota çevrilir (`lecture::acilis`). WAV başlığı 10 saniyede bir düzeltilir. Kopan aygıt saniyede bir yeniden denenir, seçilen mikrofon gelmezse varsayılanla sürer; bilgisayar sesi dinlenirken varsayılan çıkış 3 sn'de bir karşılaştırılır. Yazıya dökülemeyen parça bir kez daha denenir, yine olmazsa notta `[bu bölüm yazıya dökülemedi]` kalır. |
| v0.326 | Ses Paneli motoru aygıt kaybında kapanmaz: 2 sn'de bir yeniden bağlanır, bu arada nedeni durumda yazar. Varsayılan çıkış/mikrofon 3 sn'de bir karşılaştırılır, değiştiyse ya da çıkarılan seçili mikrofon geri geldiyse motor çalan sesleri koruyarak yeniden kurulur. Açılışta aygıt yoksa bir dakika denenir. |
| v0.327 | Sunucu her bağlantıya 30 sn'de bir `nabiz` yollar; uygulama 90 sn sessizlikte bağlantıyı bırakıp yeniden bağlanır, sunucu 100 sn ses vermeyeni çevrimdışı sayar. Discord ağ geçidine bağlanma 20 sn, ilk selam 30 sn ile sınırlıdır. Düzenli işler `aralikli` ile kurulur: uykuda kaçan turlar art arda koşulmaz. |
| v0.328 | Uzun beklemeler `util::bekle` ile duvar saatine göredir (uykuda geçen süre sayılır, uyanınca 20 sn internet payı). İnternet yoksa fırsatlar 30, takip ve güncelleme 15 dakikada bir yeniden dener. Fiyatı sorulamayan istek listesi oyununun bilinen indirimi korunur. Günlük yedek saatte bir denetlenir. |
| v0.329 | Oyun Modu'nun değiştirdikleri `gamemode.geri` ayarına yazılır; kapanışta silinir, yarım kaldıysa açılışta ve yeni Oyun Modu'ndan önce geri alınır. Şu anki değer Oyun Modu'nun koyduğu değer değilse kullanıcınındır, dokunulmaz. |
| v0.330 | Yazı ve düğme boyutu `ui.boyut` (0 = otomatik, yoksa yüzde) ve `boyut.rs`: ana pencerenin WebView yakınlaştırması. Otomatik: pencere içi 2560×1360'ta %125, 3840×2080'de %150, Full HD'de %100. Elle seçilen boyut, arayüz 900×600'ün altına düşmeyecek kadar küçülür. |
| v0.331 | Oyun İçi Panel kendi boyutuna, bildirim/uyarı/alarm/dikte pencereleri birincil ekrana göre `boyut.rs` ile büyür; küçük pencerenin boyutu da aynı oranla çarpılır. |
| v0.332 | Bahis çubuğu sahnenin altına yapışık (sticky, opak zemin). 680 px ve altı yükseklikte daraltılmış menü sıkışır. |
| v0.333 | Ses bağlantısı koparsa sıra silinmez: 15 sn arayla yeniden girilir, 5 dk olmazsa bırakılır. Botu atmak müziği yine kapatır. |
| v0.334 | yt-dlp: aynı anda 2, sırada 10 bekleyen, 150 sn süre; sırada en çok 50 şarkı. Hatalar tek Türkçe cümle. Ev ağı adresleri açılmaz. |
| v0.335 | Tek seferlik duyuru ancak Discord kabul edince yapıldı sayılır; istekler nonce ile gider, yinelenen mesaj açılmaz. |
| v0.336 | Kanala duyurular Rest::duyur ile gider: geçici hatada sırada (en çok 40) bekler, dakikada bir sırayla denenir. |
| v0.337 | Boş sayfa kalıbı her yerde aynı: simge, başlık, tek cümle, tek altın düğme. Açıklama yazılarının son satırında tek sözcük kalmaz (text-wrap: pretty). |
| v0.338 | Sunucuya ulaşılamayınca topluluk ekranlarında tek ortak kart: ışıkları sönük malikâne (SunucuYok.svelte). Ekranda içerik varsa ince şerit, yoksa ortada büyük hâli. İngilizce hata yazısı ekrana çıkmaz. |
| v0.339 | Salon masalarının saati sunucu açıkken işler. Kapalı kalınan süre sayaçlara eklenir (30 dk'ya kadar); daha uzunsa masa dağılır ve süren oyunun altını iade edilir. Masa kaydı ile altın hareketi tek işlemde yazılır. |
| v0.340 | Süren oylama değiştikçe kaydedilir, sunucu açılınca geri gelir (dinleme odaları gibi). Kapalı sunucu kartında en çok iki düğme: Yeniden dene ve davetle bağlananda Discord'u aç. |
| v0.341 | `cagir.rs`: açık masaların ortak listesi ve davet (yalnız arkadaşa, yalnız oturduğun masaya, kişi başı dakikada bir). Davet zilde 10 dakika düğmeli durur, aynı kişinin yalnız son daveti görünür. Bildirim (`notify`) düğme alabilir: 12 sn kalır, üst çubuğun altında durur, zil açılınca kapanır. `salon:okey-12` yolu oyunu o masayla açar. Çağır düğmesi masada başka insan yokken altındır, sonra sade olur; oyun başlayınca (okey, emlak) ya da masa dolunca gizlenir. |
| v0.342 | `emlak/takas.rs`. Yalnız sırası olan teklif eder (sırada en çok 3). Teklif açıkken sıranın süresi durur: insan 25 sn, bilgisayar 2,6 sn içinde yanıtlar, yanıtsız teklif düşer; hazırlarken sıraya bir kez 45 sn eklenir. Köşklü semtin mülkü takas edilmez. Bilgisayar tamamlanan semte 1,9 kat değer verir, rakibi güçlendiren takası pahalı satar, en sık 4 turda bir teklif eder. 300 oyunluk ölçüm (1 yanıtsız insan + 3 bilgisayar): köşk 10,1 → 22,3, iflas 0,56 → 1,48, tur sayısı aynı. Kart tahtanın ortasında; tahtadaki kareye basmak da mülkü ekler/çıkarır. |
| v0.343 | `POST /api/salon/tepki` (`cagir.rs`): 12 sabit anahtar, serbest yazı yok; yalnız masada oturanlara gider, saklanmaz, kişi başı 1,8 saniyede bir. `Tepkiler.svelte` balonu gönderenin sahnedeki resmini (`data-kisi`) bulup üstünde 3,2 sn gösterir; yakın balonlar üst üste binmez. Masada başka insan yoksa düğme çıkmaz. |
| v0.50 | 2026-10-13 | Geri bildirim: internetten bulunan müzikle karaoke iyi, ama **kayıtta ses çok kısık, müzik çok yüksek** (mikrofon kaydı ham seviyede, müzik masterlanmış tam seviyede karıştırılıyordu). Artık karıştırmadan önce iki kaydın ses yüksekliği ölçülür (ffmpeg `ebur128`, EBU R128, LUFS; müzikte yalnız şarkının kayıt aralığı): ses −16, müzik −20 LUFS'a getirilir (ses en çok +40 dB yükseltilir, müzik en çok −20 dB kısılır), sese 80 Hz alt kesme ve hafif sıkıştırma (3:1, −20 dB), sonunda sınırlayıcı; sonuç penceresinde Sesin / Müzik kaydırıcıları bu dengeli noktanın üzerine çarpan. Sınama: −52 LUFS'luk (çok kısık) ses, karışımda müziğin +1,5 dB üstünde. Kayıt boyunca mikrofondan neredeyse hiç ses gelmediyse uyarı (doğru mikrofon seçili mi). **Hafif bozulma:** kaydederken taşan örnekler tek tek kırpılıyordu (YouTube sesleri 0 dBFS'e yakın; 48→44,1 kHz dönüşümünde taşabiliyor) → artık taşma varsa bütün parça birlikte kısılır |
| v0.49 | 2026-10-13 | Geri bildirim: karaoke çalışıyor, ama ses girince yapay zekâyla ayrılan müzik boğuklaşıyor (maske ayırmanın doğası; erişilebilir daha iyi model yok). Kullanıcının önerisi (müziği notalardan yeniden üretmek, ör. Spotify Basic Pitch → MIDI) davul, tını ve miksi kaybeder, "MIDI kapağı" gibi yapmacık çıkar; onun yerine **İnternetten temiz müzik bul**: şarkının resmî enstrümantal / karaoke sürümü YouTube'da aranır (yt-dlp `ytsearch8`, sorgu = başlıktan "(Official Video)" gibi ekler atılmış ad + instrumental / karaoke / beat), süre farkı gösterilir ("süre tutuyor" ≤4 sn), seçilen indirilir ve şarkıya **hizalanır**: iki kaydın ilk 2 dakikası 11 kHz tek kanala indirgenip FFT ile çapraz ilinti, ±20 sn içinde en iyi kayma (sınama: 1,37 sn geç ve 1 sn erken başlayan sürümler örnek düzeyinde bulundu), kaydırılıp şarkı uzunluğuna getirilir, `muzik-internet-<zaman>.m4a` (her indirmede yeni ad: arayüz önbellekten eskisini çalmasın) + `muzik-internet.json` (başlık, adres, kayma, benzerlik). Karaoke önce bunu, yoksa ayrılanı çalar; kayıt karışımı da aynı müzikle. Kurulum ekranı iki seçenekli; hazır ekranda müzik kaynağı satırı (Değiştir, Yapay zekâyla ayrılana dön, İşlemciyle yeniden ayır); vokal dosyası yoksa "Orijinal ses" kaydırıcısı gizlenir. Not: Spleeter (Deezer, 2019) Demucs v4'ten (kullandığımız HTDemucs) belirgin şekilde zayıf |
| v0.48 | 2026-10-13 | Geri bildirim: **karaoke müziği yerine cızırtı/patlama.** İşlemci yolu doğru (yeni sınama: flite ile konuşan ses + davul/bas/akor müziği karıştırılıp ayrıldı → vokal 21,1 dB, müzik 21,3 dB); bozuk sonuç ekran kartı (DirectML) yolundan. Artık: ekran kartı varsa şarkının ortasından tek parçalık kesit hem ekran kartıyla hem işlemciyle ayrılır, ikisi ≥20 dB tutmazsa (ya da ekran kartı hata verirse) bütün şarkı işlemciyle ayrılır (günlüğe uyum yazılır); sonuç kaydedilmeden önce denetlenir (sayı olmayan örnek ya da karışımdan 1,5 kat güçlü "vokal" → kaydetmez, uyarır); kaydederken örnekler [-1, 1]'e kırpılır (patlama olmaz). Sonuç sürümü (`surum.txt` = 2): önceki bozuk karaoke dosyaları kendiliğinden yeniden hazırlanır. Karaoke ekranında "Müzik bozuk mu? İşlemciyle yeniden hazırla"; vokal–müzik eşitleme en çok saniyede bir (sık atlatma cızırtı yapar) |
| v0.47 | 2026-10-13 | Geri bildirim: **karaoke müziği hiç çalmıyordu** — arayüz yalnız izin verilen klasörlerdeki dosyaları açabiliyor (`asset_protocol_scope`), `Karaoke` klasörü listede yoktu → eklendi; dosya açılamazsa artık ekranda yazar. **Kura** sekmesinde "Kaç kazanan" kutusu düğmenin altına giriyordu (listedeki sıra numarası için eklenen `.num` sınıfı aynı adlı etiketi 18 px'e daraltıyordu; `.ino` oldu). **Kronometre** çalışırken de iki haneli salise (00:21,63); son iki hane kaymaz, eşit genişlikli rakamlar (genişlik sabit, ölçüldü) |
| v0.46 | 2026-10-13 | Geri bildirim turu. **Karaoke** (oynatıcıda düğme): vokal ayırma Rust'ta — HTDemucs (ONNX, npm `demucs@1.0.0` paketindeki ağırlıklar; Meta'nın ağırlıkları kişisel kullanım lisanslı, uygulamayla dağıtılmaz, kullanıcının bilgisayarına iner) + ONNX Runtime 1.24.4 DirectML (PyPI `onnxruntime-directml` tekerleğinden `onnxruntime.dll`, `DirectML.dll`; `ort` 2.0.0-rc.10 `load-dynamic`), ikisi de SHA-256 ile doğrulanır; DirectML olmazsa işlemci. `_spec`/`_ispec` PyTorch ile aynı (yansıtmalı dolgu torch'taki gibi; 4096/1024 Hann, normalized), 7,8 sn'lik %25 üst üste parçalar, üçgen ağırlık; müzik = karışım − vokal; ffmpeg ile çözme (44,1 kHz stereo f32) ve AAC kayıt (`Karaoke\<id>\muzik.m4a`, `vokal.m4a`). Sınamalar: spec→ispec birebir (kenar çerçeveleri hariç), gerçek modelle dört kaynağın toplamı karışımı 28 dB tutuyor, uçtan uca çöz→ayır→kaydet→sesle karıştır, npm paketinden model çıkarma. Ekran: sözler ortada kelime kelime dolar (önceki, şimdiki büyük, sonraki iki satır; girişte 3-2-1), Orijinal ses ve Müzik kaydırıcıları, iki dosya eşzamanlı (80 ms'den fazla kayarsa vokal yetişir); **Kaydet**: `getUserMedia` (kulaklıkta yankı engelleme kapalı) + MediaRecorder (opus), seviye göstergesi; bitince ffmpeg ile karışım (`atrim` ile gecikme, ses seviyesi, isteğe bağlı `aecho`, `alimiter`) → `Karaoke\Kayıtlar\<şarkı> - <tarih>.m4a`; sonuç penceresinde dinle, ses/gecikme/yankı ile yeniden karıştır, klasörde göster, sil. **Sözler kelime kelime:** kelime zamanı olmayan satırlarda (LRCLIB) satır süresi kelime uzunluğuna göre paylaştırılır (saniyede ~9 harf üst sınırı, araya müzik girince dolum erken biter); her karede `--p` ile soldan sağa yumuşak kenarlı altın dolum. **Whisper %0'da bekliyordu:** dil tespiti NVIDIA sürümü kuruluyken bile işlemcideki Whisper'la yapılıyordu (büyük modelle dakikalar) → kurulu en hızlı sürümle; ekranda "Şarkının dili bulunuyor" / "Whisper hazırlanıyor (model yükleniyor)" ve yüzde gelene kadar kayan şerit. **Oyun İçi Panel → Şimdi çalan:** ilerleme çubuğu (konuma git), karıştır ve tekrar (kapalı → liste → parça; program desteklemiyorsa soluk), çalan programın ses seviyesi (karıştırıcıdaki süreçle eşleşir); GMID'in kendi oynatıcısı Windows'a karıştır/tekrar bildirmediği için oynatıcı ile panel pencereler arası olayla konuşur (`gmid-player` durum, `gmid-player-cmd` komut). Karıştırıcıda GMID'in WebView2 süreci "Msedgewebview2" yerine "GMID Tool". **Medya:** kartın/satırın herhangi bir yerine tıklamak oynatır (içindeki düğmeler kendi işini yapar). **Yan menü sadeleşti (20 → 12 giriş):** Oyunlarım (Kütüphane · Oturumlar · Puanlarım · Wrapped), Sunucular (Sunucular · Bağlantı Testi), Kliplerim, Fırsatlar, Oyun Modu; Medya (Oynatıcı · İndirici), Film & Dizi, Çark & Çekiliş; Ajanda (Notlar · Hatırlatıcılar · Sayaç), Ses & Mikrofon, Format Kurulumu; sekmeler başlığın yanında, girişe tekrar tıklayınca son açık sekme; adresler aynı. **Çark & Çekiliş listesi sade:** tek giriş kutusu (çok satır/virgüllü yapıştırma hepsini ekler; ayrı "Toplu ekle" kalktı), başlıkta karıştır/kaydet/temizle simgeleri, Hızlı doldur üç kutucuk, kayıtlı listeler "Listelerim", satırlarda sıra no ve × yalnız üzerine gelince. **Hatırlatıcı (panel):** düğmeler aynı yükseklikte, sustur kare. **Discord'da durum** ayarı gizlendi: Discord uygulaması bot ile birlikte VDS'e (yol haritası) |
| v0.45 | 2026-10-13 | Öneri listesinden seçilenler + **Medya Oynatıcı yeni tasarım**. **Oyun İçi Panel → Şimdi çalan:** Windows'un medya oturumu (`GlobalSystemMediaTransportControlsSessionManager`; Spotify, tarayıcı, VLC, Apple Music…): program adı, şarkı, sanatçı, kapak (≤512 KB, data URL), önceki / oynat-duraklat / sonraki; panel açıkken 2 sn'de bir. **Discord'da durum** (Rich Presence, VDS gerekmez): Discord'un yerel bağlantısı (`\\.\pipe\discord-ipc-N`; çerçeve: işlem kodu + uzunluk + JSON; el sıkışma → READY → `SET_ACTIVITY`); oyundayken "X oynuyor", "Game Mansion In Discord", geçen süre, büyük resim `gmid`, **GMID'e katıl** düğmesi (topluluk listesindeki davet); 15 sn'de bir, değişmediyse gönderilmez; Discord kapalıysa bağlanmaya çalışmaz. Discord, durumu bir uygulama kimliği adına gösterdiği için Developer Portal'da bir kez "GMID Tool" uygulaması açılıp kimliği Kontrol Odası → Oyunlar → Discord'da durum'a yapıştırılır (açık/kapalı anahtarı orada). **Medya Oynatıcı:** Müzikte solda liste şeridi (Kitaplık: Tüm şarkılar, Favoriler `media.favs`, Son eklenenler (en yeni 30), En çok dinlenenler (`media.plays`, oynatıcıda her şarkı açılışında +1); Listelerim (+ Yeni liste); İndirilen listeler; boyut ve Klasör), dar pencerede yatay çipler. Üstte **Şimdi çalan** kartı: kapağın bulanık hali arka plan, 152 px kapak (tıkla → oynatıcı), "Şimdi çalıyor" ses dalgası, ad, sanatçı · liste, **o an söylenen söz satırı** (oynatıcıdaki zamanlı sözlerden, satır değişince kayarak gelir), büyük oynat/duraklat (oynatıcı öne gelmeden), Karıştırarak çal, Oynatıcıyı aç; çalan yokken seçili listenin kartı (4 kapaklı mozaik, şarkı sayısı/süre, Hepsini çal, Karıştır). Satırlar sade: "LOL" liste sütunu kalktı; kalp (favori), ekle/klasör/sil yalnız üzerine gelince (menü açıkken ya da silme onayı beklerken görünür kalır); kapağın üstünde oynat; çalan satır altın + ses dalgası (duraklatılınca durgun). Sıralama: Eklenme / liste sırası, Ad, Sanatçı, Süre, En çok dinlenen (`media.sort`); **Liste / Kapak** görünümü (`media.layout`; kapakta kare kartlar, üzerine gelince oynat ve kalp). Şarkıya tıklamak artık oynatıcıyı tam ekran açmaz, altta çalar (videolar açar). **Videolar:** kartlar büyüdü (en az 290 px), süre ve kalite kapağın üstünde, üzerine gelince kalkar ve 56 px oynat; Eklenme / Ad / Süre sıralaması. Yapılmadı (istenmedi): mola hatırlatıcısı, mikrofon testi. FPS sorunu kullanıcının yeniden başlatma denemesinden sonra |
| v0.44 | 2026-10-13 | Geri bildirim: **Sayaç** kronometresi çalışırken saniyenin onda biri (salise her karede değişip titreşiyor, "son rakam parlıyor" görünüyordu); durunca salise. **Oyun İçi Panel**: çalan hatırlatıcı/sayaç çubuğu kırmızı ile GMID sarısı arasında 0,9 sn'de yumuşak gidip gelir (çerçeve, ışıltı, zil). **Discord'a hazırla** penceresi yukarıdan sabit, video alanı sabit yükseklikte (46vh); zaman çizelgesi/seçenekler/hazırlananlar altta kendi içinde kayar. **Sistem özellikleri** veritabanında saklanır (`sysinfo.cache`): her açılışta PowerShell çalışmaz, "Yenile" yeniden okur; açık kalma süresi `GetTickCount64` ile hep güncel; ekranda "bilgiler N gün önce okundu". **Yazıcılar** (Win32_Printer; PDF/XPS/OneNote/Faks gibi sanallar hariç, varsayılan önce) ve **kameralar** (PnP Camera/Image). Sürücü denetimi kurulu sürümü saklanan bilgiden değil kayıt defterinden okur (`…\Class\{4d36e968…}\00NN` DriverDesc/DriverVersion) → sürücü güncellenince yanlış uyarı vermez. **Çark & Çekiliş**: sekmeler koyu ray üzerinde, seçili altın; her sekme ve Kura alt sekmesinde "i" → üzerine gelince açıklama balonu. **Turnuva**: ad (ör. "LoL 1v1 Turnuvası"), kürsü (şampiyon, finalist, yarı finalistler), **şampiyon kartı** (1200×675 PNG: ad, kupa, 1-2-3, oyuncu sayısı, final, tarih) panoya → Discord'da Ctrl+V; yazı olarak da kopyalanır |
| v0.43 | 2026-10-13 | Geri bildirim + öneri listesinden seçilenler. **Klip kapakları** bazı arkadaşlarda yoktu: kapak ffmpeg ile çıkarılıyor, ffmpeg ise yalnız Video İndirici'nin araçlarıyla iniyordu → kapağı eksik klip varsa yalnız ffmpeg arka planda kendiliğinden iner (`Tools::install_only`), Kliplerim'de durum notu; kare sürenin %20–60'ı arasından rastgele (JPEG ≥6 KB değilse, yani neredeyse tek renkse başka yer); başarısızlar 6 saat sonra yeniden denenir (eskiden bir kez denenip bırakılıyordu), son 2 dk'da değişen dosya sonraki tura kalır, silinen kapak dosyası yeniden üretilir; açılamayan kapakta simge. **Bağlantı Testi** (yeni ekran, Oyun Salonu): Windows ICMP (`IcmpSendEcho`, yönetici gerekmez) ile modem (`GetAdaptersAddresses` ağ geçidi; Wi-Fi/kablo türü), Cloudflare, Google, Discord, GMID sunucuları (ping'e kapalıysa oyunun UDP sorgusu) ve Steam SDR yönlendirme noktalarından en yakın üçüne (GetSDRConfig; hepsine 2 ping, en hızlılar saklanır) aynı anda 12 ping; ortalama/en iyi/en kötü/titreme/kayıp, ping çubukları; teşhis kuralları: modemde kayıp ≥%3, titreme >15 ms ya da gecikme >25 ms (Wi-Fi) / >10 ms (kablo) → "ev ağı"; internette kayıp ≥%3, titreme >25 ya da >90 ms → "sağlayıcı"; yalnız bir sunucu kayıplı/yavaşsa → "sunucu tarafı". **Oyun İçi Panel'de Ping kartı**: tek tıkla 6 ping'lik kısa test. **Ekran kartı sürücüsü:** NVIDIA'da kurulu sürüm (32.0.15.6614 → 566.14), ürün listesinden (lookupValueSearch) seri/ürün numarası, sürücü servisinden en yeni WHQL DCH sürümü; açılıştan 3 dk sonra ve 12 saatte bir, her yeni sürüm için bir bildirim (ayar: Bildirimler); Sistem özelliklerinde "Sürücü güncel" ya da "Yeni sürücü · İndir"; AMD/Intel için kurulu sürüm ve resmî sayfa. **Turnuva** (Çark & Çekiliş): eleme ağacı (2'nin kuvveti değilse ilk turda bay; bay-bay maçı olmaz), kazanana tıkla (yeniden tıkla: geri al, sonraki turlar temizlenir), 🎲 tek maçı ya da kalanların hepsini rastgele oynat, şampiyon kutlaması, Discord'a tur tur sonuç. **Dengeli takımlar:** Kura → Takımlara böl → "Seviyeye göre dengele": listede 1–5 yıldız; en yüksekten başlayıp en zayıf takıma ekleme (kişi sayısı en çok bir fark) + güç farkını azaltan takaslar; eşit seviyeler rastgele. Yol haritası: **oyun gecesi planlayıcı** VDS ile birlikte (§ Yapılacaklar) |
| v0.42 | 2026-10-13 | Geri bildirim (Çark & Çekiliş → Zar & yazı-tura): üç araç önce seçim kartı; birine tıklayınca liste paneli gizlenir, araç sahnenin ortasında büyür, sol üstte Geri (Esc), Boşluk/Enter atar. **Yazı-tura** baştan: 3B para (iki yüz + 9 katlı kenar, `preserve-3d`, perspektif), Web Animations ile atış: 1,6 sn'de yükselip düşer (yavaşlayan çıkış, hızlanan iniş, küçük sekme), X ekseninde 5–7 tur döner ve seçilen yüzde durur; yerdeki gölge küçülüp büyür; atışta ve yere değişte metal "ting" sesi; oturumluk Yazı/Tura sayacı. **Zar**: noktalı fildişi yüzler (3×3 ızgara), yuvarlanırken zıplayıp döner, dururken yerine oturur; 1–6 zar seçimi düğmelerle. **Sayı seç**: büyük rakam |
| v0.41 | 2026-10-13 | Geri bildirim: **Çark & Çekiliş** (Eğlence Salonu, yeni ekran): liste (tek tek, toplu yapıştırma: satır ya da virgül, baştaki "1." "-" atılır; en çok 100; İzlenecek filmler / İstediğim oyunlar / Kurulu oyunlar ile doldurma; adlı listeler `fun.lists`), **Çark** (ilk çıkan; çıkan sonraki çevirişte çıkarılabilir), **Eleme** (son kalan; elenen dilim 450 ms'de daralır, renkler listedeki yere bağlı kalır; Otomatik), **Kura** (N kazanan / sıraya diz / takımlara böl: sayılar en çok bir farklı), **Zar & yazı-tura** (1–6 zar, yazı-tura, aralıktan sayı). `crypto.getRandomValues` + red örnekleme (modülo yanlılığı yok), Fisher–Yates; çark önce hedef dilimi seçer, sonra o dilimin %15–85 arasında duracak son açıyı hesaplar (`landing`; 40 dilime kadar her hedef için sınandı); dörtlü yavaşlama, dilim geçişinde WebAudio tık ve ibre sekmesi; kutlama (konfeti, hareket azaltmada yok), Büyük göster, son 15 sonuç, Discord'a kopyala. **Sayaç akıcı:** rakamlar kayarak değişir (`RollingClock`: değişen rakam alttan/üstten gelir, salise canlandırılmaz), güncelleme 100 ms aralık yerine her karede. **Zamanlı kapatma:** son dakika uyarısında × ile gizle (plan `hidden`; süre işler, zamanı gelince uygulanır; OSD'de kalan süre); oyun içi panel, kapatma uyarısı için açıldığında hemen kapanıyordu (yalnız hatırlatıcı/sayaca bakılıyordu), düzeltildi. **Eklenti 1.5.0 · TikTok:** akışta adres çubuğu akışın adresi; videonun kimliği oynatıcı kutusundan (`xgwrapper-…-KİMLİK`) ya da karttaki `/video/` bağlantısından, kullanıcı adı profil bağlantısından → `tiktok.com/@kullanıcı/video/KİMLİK`. TikTok'ta oynatıcının dosyası (imzalı, çereze bağlı) denenmez; eklenti penceresinden de ekranda en çok görünen/oynayan videonun bağlantısı alınır |
| v0.40 | 2026-10-13 | Geri bildirim: **sesle yazma ilk kullanımda yavaş.** Nedenler: sunucular ilk dikteyle başlıyordu (model diske/ekran kartı belleğine yükleniyor); ekran kartının ilk işi CUDA hazırlığı (yeni kartlarda sürücü çekirdekleri derler, önbelleğe alır); ilk açılışta büyük CUDA dosyaları virüs taramasından geçer; NVIDIA sürümü 90 sn'de hazır olmazsa oturum boyunca işlemciye düşülüyordu (dikte başına 5–15 sn). Düzeltme: GMID açıldıktan 20 sn sonra (oyun öndeyse değil) modeller arka planda yüklenir ("Açılışta hazırla", varsayılan açık); sunucu hazır olunca 1 sn'lik sessiz sesle ısındırılır (ekran kartında), toparlayıcı tek sözcüklük istekle; NVIDIA sürümüne 240 sn verilir ve yalnızca program çökerse işlemciye geçilir (yavaş açılış sonraki diktede yeniden ekran kartını dener). Model yüklenirken gösterge "Hazırlanıyor" der (5 dk'ya kadar). Günlüğe açılış ve ısınma süreleri yazılır |
| v0.39 | 2026-10-13 | Geri bildirim: **Sistem özellikleri yeniden düzenlendi** ("biraz karışık"). Arka uç artık yapılı veri döndürür (Specs: os/cpu/gpu/ram/board/disks/volumes/monitors/input/audio/net; Windows PowerShell 5.1'in `{"value":[…],"Count":n}` dizi biçimi ve tek öğe/null durumları ayrıştırmada düzeltilir). Toparlama: işlemci adı sadeleşir ("AMD Ryzen 7 7800X3D"), uzak/sanal/temel ekran bağdaştırıcıları atılır, ekran kartları VRAM'e göre sıralanır, EDID ve JEDEC üretici kodları markaya çevrilir (GSM→LG, 04CD→G.Skill), aynı fare/klavye/ses aygıtı bir kez, adı olan aygıt varken "HID-compliant mouse" gibi genel adlar gizlenir; monitör boyutu inç olarak (EDID fiziksel boyuttan). Görünüm: üstte bilgisayar adı, Windows sürümü, açık kalma süresi; dört kutu (İşlemci, Ekran kartı, Bellek, Depolama; dar pencerede 2×2); altında sütunlara akan kartlar: sürücü doluluk çubukları (%90 üstü kırmızı) + disk türü (NVMe · SSD), ekranlar (inç, yıl, ana ekran çözünürlüğü/Hz), çevre birimleri, bellek modülleri, anakart/BIOS, ağ. "Discord'a kopyala" aynı veriden düzenli bir özet yazar |
| v0.38 | 2026-10-13 | Geri bildirim: **Hatırlatıcı/sayaç açılır pencere** (ortada; Ertele 5/10 dk/1 saat, Kapat; Enter/Esc) ve **sakin melodi** (bellekte üretilen kısık müzik kutusu WAV'ı, döngü, en geç 90 sn; ses düzeyi ayarı ve "Dinle"). Öndeki pencere ekranı kaplıyorsa (oyun) pencere yerine **Oyun İçi Panel** açılır, uyarı en üstte; uyarılar bitince panel kapanır, oyuna dönülür. Ayarlar: açılır pencere, oyunda panel, melodi + ses. **Zamanlı kapatma** (Kontrol Odası → Genel, onaylı): Kapat / Yeniden başlat / Uyut, 10 dk–2 saat ya da elle; son 60 sn'de ortada (oyundaysa panelde) geri sayım, İptal / Şimdi; `shutdown /s|/r /f /t 0`, uyku SetSuspendState; GMID kapanırsa plan düşer. **Sistem özellikleri** (Kontrol Odası): Windows, işlemci, ekran kartı (gerçek VRAM kayıt defterinden), RAM modülleri, anakart/BIOS, diskler (SSD/NVMe), monitörler (EDID adı), fare/klavye (USB ürün adı), ses, ağ; tek PowerShell (EncodedCommand, çıktı base64), önbellek, "Kopyala" (Discord'a). **Panelde ek ölçümler** (PDH): işlemci saat hızı, ACPI sıcaklığı (varsa, yaklaşık; sahte sabit değerler ayıklanır), VRAM, disk etkinliği, ağ indirme/yükleme. Gerçek çekirdek sıcaklığı sürücü (WinRing0 vb.) gerektirdiği için okunmuyor (anti-cheat/Defender riski) |
| v0.37 | 2026-10-13 | Geri bildirim: **FPS görevi** bazı bilgisayarlarda arka plan oturumunda (S4U) hiç başlamadı. Yeni görev "GMID FPS 2": kullanıcının oturumunda (Interactive, en yüksek yetki), `conhost --headless` içinde (pencere açmaz), PresentMon hata çıktısı `%TEMP%\gmid-fps.err`'e; 12 sn'de çıktı yoksa nedeni (hata satırı ya da görevin son sonuç kodu) panelde ve günlükte. Eski görev yeniden kurulumda silinir. **Kırp ve hazırla:** başlangıç/bitiş tutamağı sürüklenirken video o kareye gider, tutamakların üstünde zaman yazar |
| v0.36 | 2026-10-12 | Geri bildirim: yan menüdeki Discord düğmesi kenardan taşıyordu (`width: 100%` + yan boşluk): logo solda, "GMID'e katıl". **Sesle yazma sözlüğü:** "şunu duyunca bunu yaz" kuralları (sözcük sınırında, büyük/küçük harf ve noktalı/noktasız i fark etmez, kesme işaretli ek korunur; toparlamadan önce ve sonra uygulanır; doğru yazılışlar Whisper ipucuna eklenir). Öğrenme: yapıştırılan alan UI Automation ile ~2 dk izlenir (değer ya da belge metni; şifre alanı atlanır); gönderilince/silinince son hal sözcük düzeyinde LCS ile karşılaştırılır, en çok 3'er sözcüklük değişiklikler (ve kısaltma büyük harf düzeltmeleri) sağ altta "Bunu böyle mi yazayım?" kartı olur; "Hayır" denenler bir daha sorulmaz. Kontrol Odası'nda kural listesi, elle ekleme, "Son dikteler"de düzelt-öğren. **Discord'a sığdır tek tık:** yeniden anında; varsayılan çözünürlüğü korumak (60 sn 1080p60 → 10 MB: 1080p30 SSIM 0,921 > 900p30 0,918 aynı boyutta); bit piksel başına AV1 eşiğinin yarısının altına düşerse küçültülür. SVT-AV1 `tune=0` (görsel kalite; ölçümde biraz daha iyi). ⚙ seçenekleri açar; "Orijinal çözünürlük" seçeneği eklendi |
| v0.35 | 2026-10-12 | Geri bildirim: **FPS oturum kapatmadan:** "FPS ölçümünü aç" tek UAC ile "GMID FPS" zamanlanmış görevini kaydeder (kullanıcı, S4U, en yüksek yetki, pencere açmaz, 20 dk sınır) — kullanıcı her an başlatabildiği için oturum yenilemesi gerekmez; çıktı `%TEMP%\gmid-fps.csv`'den okunur. Grup üyeliği (Performance Log Users) yedek yol olarak kalır (Add-LocalGroupMember + `net localgroup`, doğrulamalı). PresentMon tüm programları izler (dwm hariç); öndeki pencerenin süreci kare göndermiyorsa (başlatıcı) en çok kare gönderen alınır, oyun duraklamışsa başka programınki gösterilmez. Panelde FPS yoksa nedeni ve "FPS ölçümünü aç" düğmesi görünür. **Kenarlıksız tam ekran** (Borderless Gaming gibi, enjeksiyonsuz): listedeki oyun pencereli açılınca çerçevesi kaldırılır ve ekranı kaplar; panel özel tam ekranda açılamazsa (oyun küçülür) oyun listeye kendiliğinden eklenir, Windows bildirimiyle "Pencereli moda al" denir. Küçülme bir saniye boyunca izlenir. **Discord'a hazırla seçenekleri:** Net / Akıcı (60 fps) / Uyumlu (H.264) 10 MB, Nitro Basic 50 MB, Nitro 500 MB, Olduğu gibi; her birinde çözünürlük, kare hızı, beklenen MB, netlik; uzun klipte "Son 30 sn" önerisi; hazırlanan kopya pencerede izlenir, birden çok seçenek yan yana denenebilir (dosya adı seçeneği söyler) |
| v0.34 | 2026-10-12 | **Uygulama başına ses** (Windows ses karıştırıcısı: `IAudioSessionManager2`, varsayılan çıkış, süreç başına gruplu; Oyun İçi Panel'de "Uygulamalar" ve Ses & Mikrofon'da). **Sorun bildir** (Hakkında): açıklama + sürüm/derleme + Windows sürümü + son günlükler tek zip (`Raporlar\`), kullanıcı klasörü yolu `%USERPROFILE%` olarak gizlenir, kısa özet panoya, Discord açılır. **Sunucu bildirimi**: kartın zil düğmesi — açılınca ve/veya en az N kişi olunca (yalnızca izlenen sunucular 2 dakikada bir sorgulanır; ilk gözlem sessiz, 45 dk bekleme, kalabalık bildirimi sayı düşünce yeniden kurulur). **İlk açılış rehberi** (5 adım: hoş geldin + Discord, kısayollar, oyun içi panel + FPS izni, klip klasörleri, Windows ile başlat; bir kez çıkar, Hakkında'dan yeniden açılır) |
| v0.33 | 2026-10-12 | Geri bildirim: **Oyun İçi Panel Shift+Tab gibi**: pencere açılışta gizli hazırlanır (oyunda ilk oluşturulurken odak kapıp oyunu küçültmesin), odak almadan yerleştirilir; kenarlıksız/pencereli oyunda **etkileşim kipi** (odak alır, fare serbest, oyun arkada görünür), özel tam ekranda (`SHQueryUserNotificationState`) **bakış kipi** + ipucu; oyun odak gidince küçülürse geri getirilir, bakış kipine geçilir ve o oyun hatırlanır. Gerçek oyun içi katman (Steam/Discord gibi oyuna DLL enjekte etmek) anti-cheat yasağı riski yüzünden yapılmadı. **FPS RTSS olmadan:** Intel PresentMon 2.4.1 (SHA-256 sabit, ~1 MB, `Araclar\PresentMon`), ETW ile, oyuna dokunmaz; Windows izni için bir kez UAC ile "Performance Log Users" (S-1-5-32-559) grubuna ekleme + oturumu yenileme (Oyun Modu → FPS ölçümünü aç). **GMID Discord'a katıl** düğmesi (yan menü, Giriş Salonu, Hakkında); davet bağlantısı `topluluk/sunucular.json` → `discord` alanından gelir (uygulama yeniden derlenmeden değiştirilebilir) |
| v0.32 | 2026-10-12 | **Oyun İçi Panel'de performans şeridi:** FPS (RivaTuner/RTSS açıksa paylaşılan belleğinden, oyuna enjeksiyon yok), işlemci yükü, ekran kartı yükü ve sıcaklığı (NVIDIA: `nvidia-smi`; diğerleri: Windows GPU sayacı, sıcaklıksız), RAM; yalnız panel açıkken saniyede bir. Yol haritası §9: Faz 7 durumu ve yapılacaklar listesi (haftalık otomatik yedek bekliyor, GMID'e paylaş VDS ile) |
| v0.31 | 2026-10-12 | **Her şeyde tek arama** (her yerden Ctrl+K ya da üst çubuktaki "Ara"): ekranlar, Kontrol Odası sekmeleri, notlar (başlık ve içerik, eşleşen yerin çevresi gösterilir), oyunlar (kütüphane ve arşiv), film/diziler (yönetmen dahil), videolar/müzikler (açınca çalar), klipler, hatırlatıcılar. Türkçe harfler katlanır ("isik" ~ "ışık"); başta eşleşen önce. Sonuca tıklayınca o kayıt kendi ekranında açılır |
| v0.30 | 2026-10-12 | **GMID Wrapped** (Oyun Salonu): ay ya da yıl özeti tek görselde (1080×1350 PNG) — toplam saat, oturum/gün/oyun sayısı, en çok oynanan 5 oyun (kapaklı, süre çubukları), rozetler (Sadık, Gece Kuşu, Maratoncu, Hafta Sonu Savaşçısı, Kâşif, Sinefil, Eleştirmen, Klip Avcısı; en fazla 3), en uzun oturum, en sevilen gün ve saat, puanlanan oyunlar, bitirilen film/diziler, klip ve video sayısı. "PNG olarak kaydet" (`Ozetler\`) ve "Panoya kopyala" (Discord'da Ctrl+V) |
| v0.29 | 2026-10-12 | **Fırsatlar** (Oyun Salonu): her platformda şu an ücretsiz oyunlar (GamerPower: Steam, Epic, GOG, PlayStation, Xbox, Ubisoft, EA, Prime Gaming, itch, Battle.net; Epic'in kendi listesi kesin tarihli, sıradaki ücretsiz dahil), istek listesindeki ("İstiyorum") oyunların indirimleri (Steam Türkiye fiyatı + CheapShark: GOG, Humble, EA, Ubisoft, Epic, Fanatical…). 3 saatte bir bakılır; yeni ücretsiz oyun ve yeni/daha büyük indirim Windows bildirimiyle (mağaza seçimi, en az indirim %). PlayStation Store ve Microsoft Store indirimleri için anahtarsız resmî kaynak yok: yalnız ücretsizleri (GamerPower) gelir |
| v0.28 | 2026-10-12 | **Uygulama içinden güncelleme:** her derleme GitHub'da `build-N` sürümü olarak yayınlanır (kurulum + SHA-256); uygulama derleme numarasını bilir, açılıştan 30 sn sonra ve 6 saatte bir bakar, Windows bildirimi + yan menüde "Güncelleme var"; Kontrol Odası → Hakkında'dan tek tıkla indir, doğrula, kapan, sessiz kur, yeniden aç |
| v0.27 | 2026-10-12 | **Klip kırpma** ve daha net "Discord'a sığdır": başlangıç/bitiş seçimi, hedef boyut (10 MB ücretsiz · 50 MB Nitro Basic · 500 MB Nitro · sınırsız = yalnız kırp, kopya klibin yanına), kodlama **Net (AV1)** ya da **Uyumlu (H.264, iki geçiş)**; çözünürlük ve kare hızı piksel başına bite göre seçilir (önce netlik), hazırlamadan önce beklenen sonuç gösterilir. Ölçüm (SSIM, aynı boyut): eski 480p tek geçiş 0,897 · H.264 iki geçiş 0,901 · AV1 1080p 0,920 |
| v0.26 | 2026-10-12 | Geri bildirim: film/dizi afişleri birden çok anahtarsız kaynaktan (İngilizce ve Türkçe Vikipedi, Wikidata/Commons afişi, filmde iTunes, dizide TVmaze; ad ve yıl tutmalı), gelmeyenler yeniden denenir (göç 16), **Afiş seç** ile elle; **Oyun İçi Panel odak almadan açılır** — oyun önde kalır, tam ekran oyunlar küçülüp masaüstüne (alt-tab) düşmez; klavye odağı yalnız nota yazarken alınır, kapanınca oyun (küçülmüşse büyütülerek) öne getirilir |
| v0.25 | 2026-10-11 | Faz 6b kodlandı: **Format Sonrası Kurulum** (doğrulanmış winget kataloğu, depoda arama, kurulu olanları bulma, sırayla sessiz kurulum ve ilerleme) ve **Format Kiti** (Kur.bat + kurulum.ps1 + GMID kurulumu + GMID-Yedek.zip); Kontrol Odası'ndan yedekten geri yükleme, yolların yeni bilgisayara çevrilmesi (§3.9). Kritik düzeltme: "Discord'a Hazır" temizliği yanlış klasöre bakıp veri klasörünün kökündeki eski dosyaları silebilirdi |
| v0.24 | 2026-10-11 | Faz 6a kodlandı: **Film & Dizi Arşivi** — bilgiler anahtar gerektirmeyen kaynaklardan (Wikipedia arama + Wikidata: Türkçe ad, yıl, süre, sezon/bölüm, yönetmen/yaratıcı, oyuncular, tür; Türkçe Vikipedi özeti; afiş), 5 film sorusu (hikâye %25, oyunculuk %20, yönetmenlik %20, tempo %15, keyif %20), durumlar (İzliyorum · İzledim · Yarıda bıraktım · İzlenecek — puansız), dizide "nerede kaldın" (S·B), nerede/kiminle izlendi; Keşfet süzgeçleri (film/dizi, tür, yönetmen, puan, durum, tavsiye), "Bana bir film seç"; göç 15 (`titles`, `reviews.extra`). TMDB yerine Wikipedia/Wikidata: kullanıcıdan anahtar istenmesin diye |
| v0.23 | 2026-10-11 | Faz 4 kodlandı: **Oyun Modu** (güç planı yüksek performans, seçilen ses çıkışı, mikrofon kilidi, sessiz, hareketli arka plan durur, seçilen uygulamalar kapanır; elle, Ctrl+Alt+O ya da oyun açılınca kendiliğinden; kapanınca ve uygulama kapanırken geri alınır) ve **Oyun İçi Panel** (Ctrl+Shift+G, oyunun bulunduğu ekranın üstünde yarı saydam: ses, mikrofon, Oyun Modu, sayaç, oyuna not, son klip ve Discord'a sığdır, hatırlatıcılar; Esc ile kapanır, odak oyuna döner) |
| v0.22 | 2026-10-11 | Geri bildirim: video küçük resimleri kaybolmuyor (aynı videonun iki indirmesi ortak resmi silmiyordu → kontrol; eksik/bozuk resimler açılışta ve kartta onarılır: siteden ya da videodan kare, müzikte gömülü kapak), Kliplerim kartında sil (ilk tık "Sil?"), sesle yazma göstergesi inceltildi (34 px), Steam dışı oyunlara Microsoft Store'un dikey posteri (Minecraft; yoksa Wikipedia; göç 14), oyun tam ekranken görünmeyen "Kütüphaneye ekleyeyim mi?" kartı oyun kapanınca yeniden gösterilir |
| v0.21 | 2026-10-11 | Geri bildirim: tam ekran video ekrana tam sığıyor (alt kısmı kesilmiyor, 4:3 yanlarda bantla), fare dururken hiçbir düğme yok, kontroller görüntünün üstüne binmiyor; tarayıcının sağ tık menüsü kapatıldı; Minecraft (Java: pencere başlığıyla, Bedrock) ve Xbox uygulaması oyunları taramada; Steam dışı oyunlara Wikipedia'dan kapak; kütüphanede olmayan oyun açılınca "Kütüphaneye ekleyeyim mi?" (Discord'un bilinen oyunlar listesi + tam ekran ipucu; göç 13) |
| v0.20 | 2026-10-11 | Geri bildirim: sesle yazma göstergesi takılı kalmıyor (pencere Windows'a doğrudan gizletiliyor + gösterge kendi güvenlik ağı), Riot oyunları (League of Legends, VALORANT) taramada, elle kapak seçme, puan kartında önce durum ("İstiyorum"da puan yok; göç 12), format yedeğine GMID ayarları ve geçmişi (§3.9) |
| v0.19 | 2026-10-11 | Faz 3b-3 kodlandı (Faz 3b tamam): Kliplerim — NVIDIA/Xbox/AMD/OBS/Steam/Medal klasörleri, oyuna göre gruplama, önizleme, Discord'a sığdır (10 MB, panoya dosya), Geri Dönüşüm Kutusu'na silme, eski klip temizliği |
| v0.18 | 2026-10-11 | Faz 3b-2 kodlandı: Oyun Arşivi (5 soruluk puan kartı, Yok seçeneği, otomatik genel puan), Türkçe etiketler, Keşfet filtre kutusu, Bana bir oyun seç, arşive Steam'den arayarak ekleme |
| v0.17 | 2026-10-11 | Faz 3b-1 kodlandı: Kütüphanem (Steam/Epic tarama, elle ekleme, otomatik bilgi ve kapak, oyunu başlatma), canlı oyun algılama ve Oturum Geçmişi (grafik) |
| v0.16 | 2026-10-11 | Kendi çalma listeleri, tam ekran kontrol şeridi, mini videoda kapat/büyüt, sesle yazmada alt ortada yazısız gösterge |
| v0.15 | 2026-10-11 | Medya: Müzik ve Videolar sekmeleri, eski şarkılarda düz sözlerin hizalanması, sesle yazmada geri bildirim sesi ve hızlı açılış |
| v0.14 | 2026-10-11 | Sesle yazma (Ctrl+Alt basılı tut): klavye kancası (AltGr ayrımı), WASAPI kayıt, whisper-server (NVIDIA CUDA ya da işlemci), yerel toparlama (Gemma 3 4B / llama.cpp), pano ile yapıştırma; Kontrol Odası → Sesle yazma |
| v0.13 | 2026-10-11 | Medya Oynatıcı ayrı ekran ve arka planda çalma (mini oynatıcı), film tam ekranı düzeltildi, dublaj/altyazı seçimi (indirme, eklenti, oynatıcıda CC), MP3 sabit bit hızı; sesle yazma (Wispr Flow benzeri) araştırıldı |
| v0.12 | 2026-10-11 | Geri bildirim turu: indirmelerde kendiliğinden yeniden deneme ve doğru hata mesajları, eklentide gizli HLS yakalama + iframe Referer + X/Instagram akışı, şarkı sözü veritabanı (LRCLIB), Whisper uydurma süzgeci ve dil tespiti, oynatıcı yeniden yazıldı (özel kontroller, liste görünümü, alt çalma çubuğu) |
| v0.11 | 2026-10-11 | Video İndirici genişledi: YouTube çalma listeleri (seçerek toplu indirme, liste klasörü), eklenti her sitede video yakalama (HLS/DASH/mp4 + Referer), video üstü düğme ve sağ tık kalite menüsü, uygulama içi oynatıcı ve senkron yazılar (site altyazısı ya da yerel Whisper; .srt/.lrc), parçalı hızlı indirme |
| v0.10 | 2026-10-11 | Kontrol Odası sekmeli ayarlar merkezine dönüştü (arama, kısayollar burada, gruplu); yeni kısayollar: pencereyi aç, panodaki bağlantıyı indir; ekran göstergesi ayarı; Video İndirici'de Türkçe Windows dosya adı hatası giderildi |
| v0.9 | 2026-10-11 | Faz 5 kodlandı: Video İndirici (§3.1 özet kutusu), yerel eklenti köprüsü ve eşleştirme, Chrome/Opera eklentisi; kararlılık: Windows'ta pencere açarken kilitlenme giderildi, hatırlatıcılara Windows bildirimi, `gmid.log`; sıra değişikliği (3b/4/3c sonraya) |
| v0.8 | 2026-10-11 | Faz 3a kodlandı: Sunucular (§3.14) — CoD/Minecraft/Steam/SA-MP sunucu sorguları, canlı oyuncu sayısı, Bağlan, GitHub'daki topluluk listesi; sohbet penceresi Faz 3c olarak plana eklendi (§8.1.1) |
| v0.7 | 2026-10-11 | Faz 2 kodlandı: Ses & Mikrofon (Windows Core Audio, olay tabanlı mikrofon kilidi), değiştirilebilir genel kısayollar, odak çalmayan ekran göstergesi, Notlar (TipTap, .md kopyası, çöp kutusu), hızlı not ve yapışkan not pencereleri, hatırlatıcılar (tekrar, erteleme, sağ alt uyarı kartı), kronometre ve geri sayımlar |
| v0.6 | 2026-10-11 | Faz 1 (İskelet) kodlandı: Tauri 2 + Svelte 5 projesi, açılış animasyonu, Malikâne teması, menü, Kontrol Odası, veri klasörü, SQLite, günlük yedek, tepsi, Windows ile başlatma; GitHub Actions ile otomatik Windows kurulum dosyası |
| v0.5 | 2026-10-11 | Görsel taslak eklendi; Keşfet sağ filtre paneline taşındı (alışveriş sitesi düzeni); Video İndirici uygulamada görünür hale geldi (kendi sekmesi, menü rozeti, üst çubuk göstergesi, Giriş Salonu kutusu, bağlantı yapıştırma, eklenti önizlemesi) |
| v0.4 | 2026-10-10 | Görsel kimlik (Malikâne teması, logolardan ölçülen renk paleti, Merkut Studios imzası); açılış animasyonu; malikâne odası isimli menü; klipler taşınmıyor, uygulamada gösteriliyor (Galeri → Kliplerim); Videolarım; GMID Tool botlardan bağımsız, Butler önerileri ve Card Idler çıkarıldı; kendiliğinden sığan arayüz kuralları (§5.5); açık sorular varsayılanlarla sadeleştirildi |
| v0.3 | 2026-10-10 | Puanlama 5 kısa soruya çevrildi (oyun ve film); kapsam: önce yerel, sunucu tarihi belirsiz; Galeri taşıma kararı; tam ekran oyunlar için sesli geri bildirim; "gerçek oynama" ve "Steam süresi" ayrımı; GMID evreninin mevcut parçaları (Butler, Music Bot, Card Idler) incelendi; yeni öneriler: paylaşım dosyası, Butler'ın ağzından bildirimler, Steam Kart Toplayıcı |
| v0.2 | 2026-10-10 | İsim ve hikâye (Game Mansion In Discord); denge kuralı; sade puanlama + otomatik oyun bilgisi + Keşfet ekranı; dizi eklendi; Ses & Mikrofon (seviye kilidi, kısayollar, ekran göstergesi); yeni modüller: Oyun İçi Panel, Galeri; Oyun Modu onaylandı; teknoloji seçimi kesinleşti; Butler entegrasyonu fikri; yol haritası güncellendi |
