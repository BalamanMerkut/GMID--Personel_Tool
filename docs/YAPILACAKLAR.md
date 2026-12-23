# GMID Tool · Yapılacaklar

Toplu yapılacak işler. Biten iş buradan silinir, `TASARIM.md`'deki sürüm tablosuna yazılır.
Son güncelleme: 31 Ekim 2026.

---

## 1. Ses Paneli (şimdilik bekliyor)

### 1.1 Tek tıkla kablo kurulumu — yapıldı (v0.286), gerçek Windows'ta denenecek
- Ses Paneli'nde tek "Kur" düğmesi:
  1. GMID, VB-CABLE'ı resmi siteden (vb-audio.com) indirir; FFmpeg'i indirdiği gibi.
  2. Zip'i açar, kurulumu yönetici izniyle başlatır. Windows bir kez izin ister.
  3. Kurulum bitince kabloyu kendisi tekrar arar.
  4. Windows varsayılan hoparlörü ya da mikrofonu kabloya çevirdiyse eski haline döndürür.
- Kullanıcıya kalan tek iş: Discord'da (ve istenirse Valorant'ta) bir kez Giriş Aygıtı olarak "CABLE Output" seçmek. Discord'un ayarlarına dışarıdan dokunulmaz.
- Kaldırıcı kuralı geçerli: GMID kabloyu kaldırmaz, sadece kendi indirdiği kurulum dosyalarını siler.

### 1.2 Diğer notlar
- ✅ (v0.288) Ses Paneli sayfasında not: oyun içi sesli sohbette (VALORANT) giriş aygıtı CABLE Output.
- ✅ (v0.288) Panel ya da GMID kapanınca varsayılan mikrofon CABLE Output ise gerçek mikrofona döner.

## 2. Bekleyen (öncekilerden)

- **FPS göstergesi:** Panelde FPS neden çıkmıyor, teşhis ve çözüm (PresentMon).
- **FPS testi (v0.291):** Oyun Modu'ndaki test gerçek oyunda denenecek; sonuca göre kaydın kare hızı ve yakalama yolu ayarlanacak.
- **Ses Paneli:** VB-CABLE ile ilk gerçek deneme. Sorun çıkarsa geri bildirime göre düzeltme.
- ✅ (v0.288) **Futbol:** Avrupa ve milli maçlar gerçek ESPN verisiyle denendi. Türkiye Kupası ESPN'de yok, kaldırıldı.
- **Windows'ta denenecekler (v0.73):**
  - Whisper sunucusunun sözcük güveni verdiği (`verbose_json`): günlükte "net duyuldu, sözlük … uygulanmadı" satırları görünmeli.
  - Fırsatlar'ın Steam/Epic uygulamasında açılması.
  - Ders kaydı: uzun kayıtta yazının akması, bitince notun oluşması.

## Ertelenenler / yapılmayacaklar

- **Ertelendi:** Disk temizliği.
- **Yapılmayacak:** Mola hatırlatıcısı, mikrofon testi.
- **VDS yol haritasında:** Discord botu özellikleri (botlar tek botta birleştirilecek; mevcut botlar taşınmıyor).

## 3. GMID sunucusu

VDS yok: sunucu ve bot kullanıcının kendi Windows bilgisayarında çalışır (`gmid-sunucu-windows-x64.exe`, ayarlar yanındaki
`gmid-sunucu.env`), kendini günceller. Topluluk, ortak dinleme, oyun gecesi ve puanlar yayında.
