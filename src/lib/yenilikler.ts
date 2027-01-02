// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// "Yenilikler" sayfasının içeriği. Kullanıcıya görünen her değişiklikte EN ÜSTE yeni bir sürüm eklenir:
// sade cümle, teknik söz yok. `git`: "Göster" düğmesinin açtığı yer (ekran adresi, "salon:rulet" gibi derin adres).
// En üstteki sürümün `git` yerleri menüde ve sekmede, ilk girişe kadar nokta ile işaretlenir.
export type Nerede = "uygulama" | "discord";
export interface Yenilik {
  yazi: string;
  git?: string;
}
export interface Surum {
  v: number;
  tarih: string;
  baslik: string;
  nerede: Nerede;
  maddeler: Yenilik[];
}

export const YENILIKLER: Surum[] = [
  {
    v: 392, tarih: "2027-01-02", baslik: "Boşuna çalışan işler kapandı", nerede: "uygulama",
    maddeler: [
      { yazi: "Ekran kilitliyken klip kaydı iki dakikada bir 14 kez başlamayı deniyordu; artık yalnız 2 kısa deneme yapıyor, ekran açılınca kayıt kendiliğinden başlıyor" },
      { yazi: "Sesle yazma göstergesi gizliyken saniyede 18 kez boşuna uyanıyordu, artık uyanmıyor" },
      { yazi: "Oyun raporu klip kaydını olduğundan ağır gösteriyordu: ekran kartının ayrı video yongası artık oyunun payından sayılmıyor", git: "gamemode" },
    ],
  },
  {
    v: 391, tarih: "2027-01-02", baslik: "Daha küçük kurulum", nerede: "uygulama",
    maddeler: [
      { yazi: "Kurulum ve güncellemeler küçüldü. Sticker'da arka plan silme, ilk kullanımda bir kez 29 MB'lık parçasını indirir; sonrası internetsiz çalışır", git: "photo" },
    ],
  },
  {
    v: 390, tarih: "2027-01-02", baslik: "Oyunda daha hafif", nerede: "uygulama",
    maddeler: [
      { yazi: "Mikrofon artık sen tuşa basmadıkça dinlenmiyor: klip cümlesi açık kaldığı için oyunda her konuşma yazıya dökülüp işlemciyi yoruyordu. Edgar Ctrl + Alt ile eskisi gibi çalışır", git: "settings/usak" },
      { yazi: "Oyun Modu'nu açınca ses modelleri bellekten çıkar, ekran kartının belleği oyuna kalır; kapatınca geri gelir", git: "gamemode" },
      { yazi: "Oyun Modu'nda yeni bölüm: hangi ses modeli kullanılıyor, hangisi boşuna yer tutuyor; istemediğini oradan silersin", git: "gamemode" },
      { yazi: "Oyuna girince, Oyun Modu kapalıysa, panelden nasıl açacağını söyleyen kısa bir bildirim çıkar; istemezsen Oyun Modu ekranından kapat", git: "gamemode" },
    ],
  },
  {
    v: 389, tarih: "2027-01-02", baslik: "Bilgiler sunucudan", nerede: "uygulama",
    maddeler: [
      { yazi: "Futbol, fırsatlar, oyun haberleri, film, dizi ve oyun bilgileri ile şarkı sözleri artık GMID sunucusundan geliyor: birinin açtığı, herkese hazır. Aradığın ad sunucuya gider, kimin aradığı kaydedilmez" },
      { yazi: "Topluluk oyun sunucularının kaç kişi olduğu da oradan geliyor; gecikme yine senin bilgisayarından ölçülüyor", git: "servers" },
      { yazi: "GMID sunucusuna ulaşılamazsa bilgiler eskisi gibi doğrudan kaynağından alınır" },
      { yazi: "Discord'daki futbol kanalına yalnız Süper Lig maçları düşüyor; Avrupa ve milli maçlar paylaşılmıyor" },
    ],
  },
  {
    v: 388, tarih: "2027-01-02", baslik: "Açar açmaz bağlı", nerede: "uygulama",
    maddeler: [
      { yazi: "GMID Tool açılınca sunucuya kendiliğinden bağlanıyor. İlk sefer sol alttaki Giriş yap'a basıp Discord'da onaylaman yeterli, hesabın o anda açılıyor" },
      { yazi: "Davet kartı, davet bağlantısı ve sunucu adresi kalktı: kimse adres görmüyor, yazmıyor" },
      { yazi: "Discord'da Masaya otur'a basınca açık GMID Tool'un doğruca masaya gidiyor; kapalıysa açınca gidiyor", git: "salon" },
      { yazi: "Altın Salonu yeni sezona başladı: herkesin kasasında 1.000 altın var, malikâneler ilk hâlinde. Başarımlar, rozetler ve istatistikler duruyor", git: "salon" },
    ],
  },
  {
    v: 387, tarih: "2027-01-02", baslik: "Sunucuyu internete taşıma", nerede: "uygulama",
    maddeler: [
      { yazi: "Sunucu kiralık bir sunucuya tek satırla taşınabiliyor: altınlar, masalar, puanlar ve bot ayarları birlikte gidiyor" },
      { yazi: "Taşınınca bağlantı adresi bir daha değişmiyor; Discord'daki karttan bir kez Bağlan'a basmak yetiyor" },
      { yazi: "Yönetici sunucunun sürümünü görüyor ve Şimdi güncelle diyebiliyor", git: "settings/topluluk" },
    ],
  },
  {
    v: 386, tarih: "2026-12-27", baslik: "Dost Kazığı ıskartası düzeldi, hediyeler masaya kondu", nerede: "uygulama",
    maddeler: [
      { yazi: "Iskartalı Dost Kazığı: ortada 4 açık kart yan yana durur, eşi olmayan kart ayrı ıskarta yığınına atılır.", git: "salon:kazik" },
      { yazi: "Kartın aynısı birkaç yerdeyse önce hangisini alacağını, sonra kime atacağını seçersin. Hiç kazık yemeyen −100 alır.", git: "salon:kazik" },
      { yazi: "Çay, kahve ve öteki hediyeler artık ismin yanında değil, masanın boş köşelerinde duruyor." },
    ],
  },
  {
    v: 385, tarih: "2026-12-27", baslik: "Klipte ses ve görüntü aynı anda", nerede: "uygulama",
    maddeler: [
      { yazi: "Güncellemeden sonra eski klip kaydı arkada açık kalıp yenisiyle aynı klibe karışıyordu: ses saniyelerce kayıyor, görüntü ekranlar arasında atlıyordu." },
      { yazi: "Arkada kalan eski kayıtlar açılışta kapatılıyor; bilgisayarı da boşuna yormuyorlar." },
      { yazi: "Yedek yakalama yöntemi artık yanlış ekranı değil, seçtiğin ekranı kaydediyor." },
    ],
  },
  {
    v: 384, tarih: "2026-12-27", baslik: "Klip kaydı hemen başlıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "GMID açılınca ya da güncellenince klip kaydı bir dakikaya kadar gecikebiliyordu; ekran yakalama takılırsa artık hemen öteki yönteme geçiyor." },
      { yazi: "Ekran dururken ekran kartı “çalışmıyor” sayılıp kayıt 30 FPS'e düşmüyor." },
      { yazi: "Sorun raporuna eski sürümlerin yazdığı konuşma satırları girmiyor." },
    ],
  },
  {
    v: 383, tarih: "2026-12-27", baslik: "Klipte ve yayında sesin bir kere, yerinde", nerede: "uygulama",
    maddeler: [
      { yazi: "Ses Paneli açıkken konuşman kliplere iki kere giriyordu; artık bir kere giriyor.", git: "soundpad" },
      { yazi: "Discord'da bütün ekranı yayınlayınca da sesin iki kere gitmesin diye GMID sanal kabloyu yalnız kendine ayırıyor. Panel açıkken başka program kabloya ses gönderemez.", git: "soundpad" },
      { yazi: "Kliplerde ses görüntüden kaymıyor: uzun kayıtta ses kartının saatine göre sürekli ayarlanıyor." },
    ],
  },
  {
    v: 382, tarih: "2026-12-27", baslik: "Hediyeler, ıskartalı ve eşli Dost Kazığı", nerede: "uygulama",
    maddeler: [
      { yazi: "Masadaki \"Çay ısmarla\" artık Hediyeler: çayı seç, oyuncunun yerine tıkla; bardak masanın üstünden uçup yanına konur.", git: "salon" },
      { yazi: "Kimin kime ne gönderdiği masadaki herkese yazılır: \"Ali, Veli'ye çay gönderdi\" gibi." },
      { yazi: "Dost Kazığı'na Iskartalı oyun geldi: ortaya bırakılan kartlar üst üste konur, yalnız en üstteki oynanır.", git: "salon" },
      { yazi: "Dost Kazığı eşli de oynanır: karşında oturan eşindir, puanınız birlikte sayılır.", git: "salon" },
    ],
  },
  {
    v: 381, tarih: "2026-12-27", baslik: "Model hep yüklü bekler", nerede: "uygulama",
    maddeler: [
      { yazi: "Sesle yazma modeli artık boşta kalınca da oyunda da atılmaz; hazır değilse tuşa basmanı beklemeden yüklenir", git: "settings/dikte" },
      { yazi: "\"Model yükleniyor\" yazdıysa ne zaman ve neden yazdığı ayarlarda görünür", git: "settings/dikte" },
    ],
  },
  {
    v: 380, tarih: "2026-12-27", baslik: "Tek kelimelik sesli komut ve düzenleme", nerede: "uygulama",
    maddeler: [
      { yazi: "Kendi sesli komutun tek kelime olabilir: \"Edgar, müzik\" demen yeter", git: "settings/usak" },
      { yazi: "Eklediğin komutu silmeden değiştirebilirsin: yanındaki kaleme bas", git: "settings/usak" },
    ],
  },
  {
    v: 379, tarih: "2026-12-27", baslik: "Sesle yazma hep hazır", nerede: "uygulama",
    maddeler: [
      { yazi: "Ctrl+Alt'a basınca sık sık \"Model yükleniyor\" yazmıyor: model, bellekte yer olduğu sürece boştayken de oyunda da hazır bekler", git: "settings/ses" },
      { yazi: "Oyun bitince ya da sesle yazmayı kapatıp açınca model kendiliğinden yüklenir, ilk basışı beklemez" },
    ],
  },
  {
    v: 378, tarih: "2026-12-27", baslik: "Satranç ve dama", nerede: "uygulama",
    maddeler: [
      { yazi: "Altın Salonu'na satranç geldi: arkadaşınla ya da üç seviyeli bilgisayara karşı.", git: "salon:satranc" },
      { yazi: "Türk daması da geldi; alınacak taş varsa kendiliğinden parlar.", git: "salon:dama" },
      { yazi: "Taşlar malikânenin takımı: kale kule, fil mum alevi, piyon papyonlu uşak." },
    ],
  },
  {
    v: 377, tarih: "2026-12-27", baslik: "Dost Kazığı", nerede: "uygulama",
    maddeler: [
      { yazi: "Dost Kazığı geldi: eşini bulan kartları toplar, kazığı istediği rakibine atar; 2-4 kişi, boş yerlere bilgisayar oturur", git: "salon:kazik" },
      { yazi: "Yeni başarım: altınlı Dost Kazığı'nda 3 oyun kazanana 1.500 altın", git: "salon:kazik" },
    ],
  },
  {
    v: 376, tarih: "2026-12-27", baslik: "Arkadaşlarla Blackjack masası", nerede: "uygulama",
    maddeler: [
      { yazi: "Blackjack artık online: bir masada 4 kişi, aynı krupiyeye karşı, herkes kendi bahsiyle", git: "salon:bjmasa" },
      { yazi: "Fişe basman yeter: masaya oturur, bahsini koyarsın; herkes \"Hazırım\" deyince beklenmeden dağıtılır", git: "salon:bjmasa" },
    ],
  },
  {
    v: 375, tarih: "2026-12-27", baslik: "101 Okey, masaya çay ısmarlama ve hep dönen rulet", nerede: "uygulama",
    maddeler: [
      { yazi: "101 Okey geldi: el kendiliğinden dizilir, açma sayın ve bütün puanlar otomatik hesaplanır, katlamalı da oynanır", git: "salon:okey101" },
      { yazi: "Masadaki arkadaşına altınınla çay, kahve, simit, lokum, limonata ya da pasta ısmarla", git: "salon:okey101" },
      { yazi: "Rulet çarkı artık her turda ve herkeste dönüyor", git: "salon:rulet" },
      { yazi: "Altının masaya yetmiyorsa ne kadar gerektiği yazar, hazır ödülünü oradan alırsın", git: "salon:poker" },
    ],
  },
  {
    v: 374, tarih: "2026-12-26", baslik: "Ctrl + Alt GMID'in içinde de çalışır", nerede: "uygulama",
    maddeler: [
      { yazi: "GMID penceresi öndeyken Ctrl + Alt algılanmayabiliyordu; sesle yazma ve \"Edgar, …\" artık uygulamanın içinde de çalışır.", git: "settings/usak" },
    ],
  },
  {
    v: 373, tarih: "2026-12-26", baslik: "Edgar kendi komutlarına da yanıt veriyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Kendi eklediğin komutu söyleyince Edgar da \"Hemen hallediyorum\", \"Derhal\" ya da \"Hemen açıyorum\" der.", git: "settings/usak" },
      { yazi: "Açılamazsa \"Üzgünüm, bunu yapamadım\" der, nedeni ekranda yazar." },
    ],
  },
  {
    v: 372, tarih: "2026-12-26", baslik: "Edgar konuşuyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Edgar artık sesiyle yanıt verir: \"Klibi aldım\", \"Hemen açıyorum\", \"Bunu anlayamadım\".", git: "settings/usak" },
      { yazi: "Geri sayım bitince önce Edgar haber verir, melodi ardından çalar.", git: "settings/usak" },
      { yazi: "İstemezsen Uşak ve komutlar'daki \"Sesli yanıt\"ı kapat.", git: "settings/usak" },
    ],
  },
  {
    v: 371, tarih: "2026-12-26", baslik: "Edgar adını öğreniyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Tuşsuz seslenmek için Edgar'a adını dört kez söyle; sonra yalnız o adı duyunca uyanır.", git: "settings/usak" },
      { yazi: "Öteki konuşmaların artık yazıya dökülmez: bilgisayar yorulmaz, komut gecikmez." },
      { yazi: "Klip cümlesini de öğretebilirsin, aynı şekilde hafifler.", git: "settings/usak" },
      { yazi: "Tuşsuz \"hesapla\" ve \"çizim tahtası\" kalktı; yerine \"Edgar, hesapla 5 çarpı 3\" de.", git: "settings/usak" },
      { yazi: "Kendi cümlelerin de adıyla söylenir: \"Edgar, müzik aç\".", git: "settings/usak" },
    ],
  },
  {
    v: 370, tarih: "2026-12-26", baslik: "Edgar'a tuşla seslen", nerede: "uygulama",
    maddeler: [
      { yazi: "Ctrl + Alt basılı tut, \"Edgar, çizim tahtası\" de, bırak: yazı yazılmaz, iş yapılır.", git: "settings/usak" },
      { yazi: "Tuşa basmadıkça hiçbir şey dinlenmez: bilgisayar yorulmaz, komut gecikmez." },
      { yazi: "Edgar'ın bilmediği bir şeyse söylediğin her zamanki gibi yazılır." },
      { yazi: "Kendi cümlelerin de böyle çalışır: \"Edgar, müzik listemi aç\".", git: "settings/usak" },
      { yazi: "Tuşsuz dinlemenin hepsi tek düğmeyle kapanır.", git: "settings/usak" },
    ],
  },
  {
    v: 369, tarih: "2026-12-26", baslik: "Sesli komutlar birikip topluca açılmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Bilgisayar yoğunken söylediğin eski komutlar sırada beklemez; son söylediğin öne geçer.", git: "settings/usak" },
      { yazi: "Aynı komutu sabırsızlanıp tekrar söylersen iki kez açılmaz." },
      { yazi: "10 saniyeden geç anlaşılan komut yapılmaz, haber verilir; klip yine alınır." },
      { yazi: "Oyun kapalıyken sesli komutlar işlemciyi daha çok kullanır, daha çabuk yazılır." },
    ],
  },
  {
    v: 368, tarih: "2026-12-26", baslik: "Ayarların Discord hesabında", nerede: "uygulama",
    maddeler: [
      { yazi: "Bilgisayarına format atsan da Discord ile yeniden girince menün, kısayolların, favori takımların ve sesli komutların geri gelir.", git: "settings/topluluk" },
      { yazi: "Yeni bilgisayarda yaptığın seçimlerin üstüne yazılmaz; hepsini almak istersen \"Buraya getir\"e bas.", git: "settings/topluluk" },
      { yazi: "Dosyaların, notların ve klasör yolların gönderilmez; kapatınca sunucudaki kayıt silinir.", git: "settings/topluluk" },
    ],
  },
  {
    v: 367, tarih: "2026-12-26", baslik: "Uşağın adı Edgar, sesle iş yapıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Malikânenin uşağı Edgar geldi: \"Edgar, bilgisayarı kapat\", \"Edgar, sesi kıs\", \"Edgar, Valorant'ı aç\" de, yapsın. Ayarlardan açılır.", git: "settings/usak" },
      { yazi: "Kapatmadan önce 30 saniyelik geri sayım çıkar; \"vazgeç\" dersen durur.", git: "settings/usak" },
      { yazi: "Adını istediğin gibi değiştirebilirsin; adı söylenmeden hiçbir iş yapmaz.", git: "settings/usak" },
      { yazi: "Discord botunun adı da GMID - Edgar: mesaja \"Edgar, …\" diye başlayınca yanıt verir." },
    ],
  },
  {
    v: 366, tarih: "2026-12-26", baslik: "Menüde kategoriler, sürüklenen sekmeler", nerede: "uygulama",
    maddeler: [
      { yazi: "Yan menü Discord'daki gibi kategorili: Giriş Salonu en üstte, altında Oyun Salonu, Eğlence Salonu ve Çalışma Odası. Başlığa basınca toplanır." },
      { yazi: "Menüyü düzenle'de kendi kategorini ekle, adlandır, sil; yerleri istediğin odaya koy.", git: "settings/gorunum" },
      { yazi: "Menüdeki bir yeri ya da sayfanın üstündeki sekmeyi basılı tutup sürükle, yeri hemen değişsin." },
    ],
  },
  {
    v: 365, tarih: "2026-12-26", baslik: "Küçük ekrana sığan arayüz", nerede: "uygulama",
    maddeler: [
      { yazi: "Küçük monitörde ya da küçük pencerede arayüz kendiliğinden küçülür, hiçbir şey ekranın altında kalmaz.", git: "settings/gorunum" },
      { yazi: "Oyun içi panel (Ctrl+Shift+G) ekrana göre yayılıp küçülür; notlar hep görünür." },
      { yazi: "Kliplerde yeni oynatıcı: kalın ilerleme çubuğu, 5 saniye geri ve ileri, ses, tam ekran.", git: "clips" },
      { yazi: "Yan menüyü daraltan düğme ince bir çizgi oldu; üzerine gelince oku çıkar. Üst çubuktaki sesle yazma düğmesi kalktı, yeri Ayarlar." },
    ],
  },
  {
    v: 364, tarih: "2026-12-26", baslik: "Sesli komutlar duyuyor, bayrakla çeviri", nerede: "uygulama",
    maddeler: [
      { yazi: "Sesli komutlar düzeldi: GMID açıldıktan sonra Ctrl+Alt ile bir kez yazana kadar hiçbir komut duyulmuyordu.", git: "settings/ses" },
      { yazi: "Oda gürültülüyken ya da klavyeye basarken de komutun bittiği hemen anlaşılır." },
      { yazi: "Discord'da bir mesaja bayrak tepkisi ver (İngiltere, Türkiye, Almanya…): bot o mesajı o dile çevirip yanıtlar." },
    ],
  },
  {
    v: 363, tarih: "2026-12-26", baslik: "Altyazı ve sesli komut düzeltmeleri", nerede: "uygulama",
    maddeler: [
      { yazi: "YouTube altyazısında videonun başlığı konuşma gibi yazılıp kalabiliyordu; artık fark edilip o yer yeniden yazılır. Sesli komutlar da altyazıyı bekletmez." },
      { yazi: "Sonradan kulaklık takınca ya da mikrofon değişince sesli komutlar eski mikrofonda kalıyordu; artık sesle yazmanın kullandığı mikrofona kendiliğinden geçer.", git: "settings/ses" },
      { yazi: "Bilgisayar uyuyup uyanınca donan mikrofon üç saniyede yeniden açılır, kısık ses de duyulur." },
      { yazi: "Canlı ses çubuğu: hangi mikrofonun dinlendiği ve seni duyup duymadığı ekranda görünür.", git: "settings/ses" },
      { yazi: "Whisper sen konuşurken hazırlanır, ilk komut daha az bekletir. Klip kaydı da değişen mikrofona geçer." },
    ],
  },
  {
    v: 362, tarih: "2026-12-26", baslik: "Sesli komutlar onarıldı, Twitter'da altyazı kendiliğinden çıkmıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Büyük Whisper modeli kurulu bilgisayarlarda komutları dinleyen küçük model hiç inmeyebiliyordu; artık kendiliğinden iner (190 MB, bir kez).", git: "settings/ses" },
      { yazi: "Arkada video ya da sohbet varken söylenen, klavye sesine karışan komutlar da duyulur." },
      { yazi: "Komut çalışmazsa nedeni yazar: ne duyduğu, sesin kısık geldiği ya da mikrofonun kapalı olduğu.", git: "settings/ses" },
      { yazi: "Altyazı çevirisi Twitter, Instagram, TikTok gibi akan sitelerde kapalı gelir. Eklenti penceresinden her siteye ayrı ayrı açılıp kapanır." },
    ],
  },
  {
    v: 361, tarih: "2026-12-24", baslik: "Davet bağlantısı artık hesabını başkasına vermiyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Discord'daki karttan çıkan bağlantı, düğmeye basan kişinin hesabını açıyordu; onu arkadaşına veren kişi farkında olmadan kendi hesabını (ve yöneticiliğini) veriyordu. Yöneticinin bağlantısı artık hesap taşımaz: açan kendi Discord hesabıyla girer." },
      { yazi: "Davetle bağlanırken kimin hesabıyla gireceğin yazar: \"Ege olarak gireceksin\". Sen değilsen bağlanma." },
      { yazi: "Hesap ve paylaşım'da yeni düğme: Diğerlerinden çık. Hesabını bu bilgisayar dışında her yerde kapatır.", git: "settings/topluluk" },
    ],
  },
  {
    v: 360, tarih: "2026-12-24", baslik: "Sesli komutları artık Whisper dinliyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Eski dinleyici tamamen kalktı; klip cümlesi, hesapla, çizim tahtası ve kendi komutların Whisper'la tanınıyor.", git: "settings/ses" },
      { yazi: "Cümleyi birebir söylemen gerekmiyor: \"müzik aç\" yerine \"müziği açar mısın\" da olur." },
      { yazi: "Hazır komutlar: YouTube, Spotify, Discord, Twitch, Netflix ve WhatsApp tek dokunuşla eklenir.", git: "settings/ses" },
    ],
  },
  {
    v: 359, tarih: "2026-12-24", baslik: "Sesle yazma \"Hazırlanıyor\"da kalmıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Model hazır değilken sesle yazma başlamaz: \"Model yükleniyor\" yazar, hazır olunca \"Hazır, konuş\" der", git: "settings/ses" },
      { yazi: "Ekran kartı ilk kez hazırlanırken yazılar hafif modelle yazılır; o model yoksa bir kez kendiliğinden iner (190 MB)" },
      { yazi: "Whisper daha az bellek tutar: iki kopya açılmaz, yarım saat kullanılmayınca kapanır, GMID kapanınca arkada kalmaz" },
      { yazi: "YouTube altyazısı artık neyi beklediğini saniyesiyle yazar ve takılırsa kendini toparlar" },
    ],
  },
  {
    v: 358, tarih: "2026-12-24", baslik: "İlgi alanı seçimi Discord'da", nerede: "discord",
    maddeler: [
      { yazi: "Uygulamanın ilk açılışındaki \"Ne için kullanacaksın?\" sorusu kalktı; herkes tam menüyle doğrudan Giriş Salonu'na girer." },
      { yazi: "İlgi alanı ve rol seçimi yalnız Discord sunucusuna girerken: önce kurallar onaylanır, sonra ilgi alanları seçilir, roller kendiliğinden gelir." },
      { yazi: "Bot giriş ekranını kuramadıysa artık her bağlandığında yeniden dener." },
    ],
  },
  {
    v: 357, tarih: "2026-12-24", baslik: "FPS testi oyunun içinden başlıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun İçi Panel'de FPS'in altındaki \"Test et\", GMID'in oyununu ne kadar yavaşlattığını bir dakikada ölçer; sonuç oyunun üstünde çıkar." },
      { yazi: "Aramaya \"fps testi\" ya da \"gmid kasıyor\" yazınca aynı test oradan da başlar.", git: "gamemode" },
      { yazi: "Dar pencerede Film ve Arşiv süzgeci Esc ile kapanır." },
    ],
  },
  {
    v: 356, tarih: "2026-12-24", baslik: "Esc her pencereyi kapatır", nerede: "uygulama",
    maddeler: [
      { yazi: "Kütüphane, Puanlarım, Film ve Dizi, Sunucular ve Program Kaldırıcı'daki pencereler artık Esc ile kapanıyor; üst üste açıksa yalnız en üstteki kapanır.", git: "library" },
      { yazi: "\"Film ekle\", \"Oyun puanla\" ve \"Sunucu ekle\" açılınca hemen yazmaya başlayabilirsin.", git: "films" },
      { yazi: "\"Bana bir film seç\" dönerken kapatınca pencere kendi kendine geri açılmıyor.", git: "films" },
    ],
  },
  {
    v: 355, tarih: "2026-12-24", baslik: "Oyunun üstünde ne duruyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Modu artık oyunun üstünde duran pencereleri de söylüyor (Discord ya da NVIDIA katmanı gibi); bunlar FPS'i düşürebilir ama ekran kartı yüzdesinde görünmez.", git: "gamemode" },
      { yazi: "\"Özeti kopyala\" bunu da yazıyor.", git: "home" },
    ],
  },
  {
    v: 354, tarih: "2026-12-24", baslik: "Oyun yükü özeti oyun kartında", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyundan çıkınca Giriş Salonu'ndaki oyun kartında \"Özeti kopyala\" var: GMID'in ve diğer programların o oyundaki yükünü yazı olarak kopyalar.", git: "home" },
      { yazi: "Altın Salonu'nda oyun kartları ve istatistik kutuları küçük pencerede yan yana sığıyor.", git: "salon" },
    ],
  },
  {
    v: 353, tarih: "2026-12-24", baslik: "Küçük pencerede de her şey yerinde", nerede: "uygulama",
    maddeler: [
      { yazi: "Ajanda'nın üstündeki kısayollar, menü genişken arama düğmesinin üstüne binmiyor.", git: "reminders" },
      { yazi: "Hatırlatıcıların adı artık kırpılmıyor: ad üstte, zamanı altında.", git: "reminders" },
      { yazi: "Oyunlar'daki beş sekme küçük pencereye de sığıyor.", git: "library" },
    ],
  },
  {
    v: 352, tarih: "2026-12-24", baslik: "Her oyunun bir notu var", nerede: "uygulama",
    maddeler: [
      { yazi: "Kütüphanede oyuna tıklayınca oyun notun ve son kliplerin de görünüyor.", git: "library" },
      { yazi: "Oyun sonu özetindeki \"Not al\" artık yeni not açmıyor: oyunda panelden yazdığın notu açıyor, imleç hazır bekliyor.", git: "home" },
      { yazi: "Ana ekrandan açılan oyun penceresinde son oturumlar artık görünüyor.", git: "library" },
    ],
  },
  {
    v: 351, tarih: "2026-12-24", baslik: "Oyun yükünü tek tıkla kopyala", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Modu'nda \"Özeti kopyala\": son oyunda GMID'in ve diğer programların yükü yazı olarak kopyalanır.", git: "gamemode" },
      { yazi: "GMID yeniden açıldıktan sonra, artık bilmediği programlar için \"yoran yok\" demiyor.", git: "gamemode" },
    ],
  },
  {
    v: 350, tarih: "2026-12-24", baslik: "Kapak resimleri yerine oturdu", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun sonu özetinde, Kaldığın yer'de, zilde ve yıl hikâyesinde kırık görünen oyun kapakları düzeldi; dosyası silinmişse yerine simge çıkıyor.", git: "home" },
      { yazi: "Son 7 günün oyun süresi saatle yazıyor; Giriş Salonu'nun kutuları aynı hizada.", git: "home" },
    ],
  },
  {
    v: 349, tarih: "2026-12-24", baslik: "Oyundan çıkınca yük özeti", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyundan çıkınca Giriş Salonu'ndaki özette arkada en çok neyin yorduğu ve GMID'in payı yazıyor; tıklayınca ayrıntısı açılıyor.", git: "home" },
      { yazi: "Masadan ayrılıp ana ekrana dönersen Kaldığın yer'de \"Masana dön\" var.", git: "home" },
    ],
  },
  {
    v: 348, tarih: "2026-12-24", baslik: "Sıra sende", nerede: "uygulama",
    maddeler: [
      { yazi: "Okey, tavla, emlak ya da poker masasından başka ekrana ya da başka pencereye geçersen sıran gelince haber gelir; \"Masaya git\" seni geri götürür.", git: "salon" },
      { yazi: "Emlak ve tavlada masadan uzaklaşan kişinin sırası daha çabuk geçer, kimse bir buçuk dakika beklemez." },
    ],
  },
  {
    v: 347, tarih: "2026-12-24", baslik: "Oyunlar resimle anlatılıyor", nerede: "uygulama",
    maddeler: [
      { yazi: "Okey, tavla, rulet, blackjack ve Malikâne Emlak'ta \"Nasıl oynanır?\" düğmesi var: oyunu dört resimli kartta anlatıyor.", git: "salon" },
    ],
  },
  {
    v: 346, tarih: "2026-12-23", baslik: "Aranızdaki skor", nerede: "uygulama",
    maddeler: [
      { yazi: "Tavlada rakibinle bugüne kadar kaç kaç olduğunuz masada yazıyor.", git: "salon:tavla" },
      { yazi: "Altın Salonu → İstatistik'te Rakiplerin: düello ve tavla birlikte sayılır. Discord'da /istatistik de aynı skoru gösterir.", git: "salon:istatistik" },
    ],
  },
  {
    v: 345, tarih: "2026-12-23", baslik: "Masanı Discord'da duyur", nerede: "discord",
    maddeler: [
      { yazi: "Masadayken Arkadaş çağır → Discord'da duyur: #oyuncu-ara kanalına koltukları gösteren kart düşer.", git: "salon" },
      { yazi: "Karttaki Masaya otur'a basan arkadaşın GMID Tool'da doğruca o masaya gelir; bağlı değilse önce bağlanır." },
      { yazi: "Biri oturunca kart yenilenir, masa kapanınca silinir." },
    ],
  },
  {
    v: 344, tarih: "2026-12-23", baslik: "Tavla", nerede: "uygulama",
    maddeler: [
      { yazi: "Altın Salonu'na tavla geldi: arkadaşınla ya da bilgisayara karşı, tek el, 3 ya da 5 sayıya kadar.", git: "salon:tavla" },
      { yazi: "Pulu sürükle ya da tıkla; oynayabileceğin yerler parlar, hamleni geri alabilirsin.", git: "salon:tavla" },
      { yazi: "Bütün masalarda rakibin hamlesi artık beklemeden ekrana gelir.", git: "salon" },
    ],
  },
  {
    v: 343, tarih: "2026-12-23", baslik: "Masada tepkiler", nerede: "uygulama",
    maddeler: [
      { yazi: "Arkadaşınla aynı masadayken \"Tepki\" düğmesiyle 😂 👏 🔥 ya da \"Şansa bak!\" gibi hazır sözler gönderebilirsin; resminin üstünde herkes görür.", git: "salon" },
    ],
  },
  {
    v: 342, tarih: "2026-12-23", baslik: "Emlak'ta takas", nerede: "uygulama",
    maddeler: [
      { yazi: "Malikâne Emlak'ta sıran gelince \"Takas teklif et\" ile başka oyuncuyla mülk ve para değiş tokuş edebilirsin; semtini böyle tamamlarsın.", git: "salon" },
      { yazi: "Bilgisayar oyuncular teklifini değerlendirir, ara sıra kendileri de teklif getirir.", git: "salon" },
    ],
  },
  {
    v: 341, tarih: "2026-12-23", baslik: "Arkadaşını masaya çağır", nerede: "uygulama",
    maddeler: [
      { yazi: "Poker, okey, rulet ve emlak masasında \"Arkadaş çağır\" düğmesi var: çevrim içi arkadaşına \"Masaya git\" düğmeli davet gider.", git: "salon" },
      { yazi: "Oyun menüsünün başında açık bütün masalar görünür; tek tıkla katılır ya da kendi masana dönersin.", git: "salon" },
      { yazi: "Giriş Salonu'nda arkadaşının hangi masada oturduğu yazar, yanından katılabilirsin.", git: "home" },
    ],
  },
  {
    v: 340, tarih: "2026-12-23", baslik: "Oylama sunucu yeniden başlayınca sürer", nerede: "uygulama",
    maddeler: [
      { yazi: "\"Bu akşam ne oynasak\" ve \"Birlikte ne izlesek\" oylamaları sunucu güncellenince silinmez, oylar yerinde kalır.", git: "feed" },
      { yazi: "Arkadaşının sunucusuna ulaşılamayınca kartta Discord'u açan düğme de var." },
    ],
  },
  {
    v: 339, tarih: "2026-12-23", baslik: "Sunucu kapanınca masalar bekler", nerede: "uygulama",
    maddeler: [
      { yazi: "Sunucu yeniden başlarken okey, emlak, poker ve rulet masaları durur, sıra kimdeyse onda kalır.", git: "salon" },
      { yazi: "Yarım saatten uzun kapanmada masa dağılır; giriş, bahis ve fişler geri döner.", git: "salon" },
      { yazi: "Masadan kalkmadan çıkanın poker fişi birkaç dakikada kasasına döner.", git: "salon" },
    ],
  },
  {
    v: 338, tarih: "2026-12-23", baslik: "Sunucu kapalıyken malikâne haber verir", nerede: "uygulama",
    maddeler: [
      { yazi: "Sunucu kapalıyken Akış, Üyeler, Profil ve Altın Salonu bunu açıkça söyler, sunucu gelince kendiliğinden yenilenir.", git: "feed" },
      { yazi: "Oyun masasında kısa kopmada masa ekranda kalır, art arda uyarı çıkmaz.", git: "salon" },
    ],
  },
  {
    v: 337, tarih: "2026-12-23", baslik: "Boş sayfalar ne yapacağını söyler", nerede: "uygulama",
    maddeler: [
      { yazi: "Klipler boşken GMID'in klip tuşunu gösterir, klip ayarına tek düğmeyle gider.", git: "clips" },
      { yazi: "Müzik ve Videolarım boşken indirme düğmesi ortada durur.", git: "media" },
    ],
  },
  {
    v: 336, tarih: "2026-12-23", baslik: "Bot duyuruları internet kesilince kaybolmaz", nerede: "discord",
    maddeler: [
      { yazi: "Yayın, yeni video, gol, yama ve ücretsiz oyun duyurusu o an gönderilemezse internet gelince yazılır." },
      { yazi: "Geç kalan haber yazılmaz: gol 1, yayın 3, ücretsiz oyun 24 saat bekler." },
    ],
  },
  {
    v: 335, tarih: "2026-12-23", baslik: "Yılbaşı duyuruları kaçmaz", nerede: "discord",
    maddeler: [
      { yazi: "Gece yarısı internet kesikse bot yılbaşı kutlamasını gelince yazar, iki kez yazmaz." },
      { yazi: "Yılın ödülleri duyurusu ve anket kapanışı da internet gelince tamamlanır." },
    ],
  },
  {
    v: 334, tarih: "2026-12-23", baslik: "/p artık takılmaz", nerede: "discord",
    maddeler: [
      { yazi: "Donan indirme 2,5 dakikada bırakılır, bot nedenini Türkçe söyler." },
      { yazi: "Herkes aynı anda şarkı istese de bilgisayarında en çok iki indirme çalışır." },
    ],
  },
  {
    v: 333, tarih: "2026-12-23", baslik: "Müzik botu kopunca geri gelir", nerede: "discord",
    maddeler: [
      { yazi: "İnternet kopup gelince bot odaya geri girer, şarkı kaldığı yerden sürer." },
      { yazi: "Botu başka odaya taşırsan müzik orada devam eder." },
    ],
  },
  {
    v: 332, tarih: "2026-12-23", baslik: "Küçük pencerede oyun düğmeleri kaybolmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Slot ve Blackjack'te bahis ve oyna düğmesi, pencere küçükken de hep görünür." },
      { yazi: "Pencereyi küçültünce yan menünün bütün simgeleri sığar." },
    ],
  },
  {
    v: 331, tarih: "2026-12-23", baslik: "Oyun paneli de büyük ekranda büyür", nerede: "uygulama",
    maddeler: [
      { yazi: "2K ve 4K ekranda Oyun İçi Panel, bildirimler, uyarılar ve sesle yazma göstergesi de büyür." },
      { yazi: "Hepsi Ayarlar'daki yazı boyutu seçimine uyar.", git: "settings/gorunum" },
    ],
  },
  {
    v: 330, tarih: "2026-12-23", baslik: "Büyük ekranda yazılar büyür", nerede: "uygulama",
    maddeler: [
      { yazi: "2K ve 4K ekranda pencere büyüyünce yazılar ve düğmeler de büyür." },
      { yazi: "Boyutu kendin de seçebilirsin: Normal, Büyük, Daha büyük, En büyük.", git: "settings/gorunum" },
    ],
  },
  {
    v: 329, tarih: "2026-12-23", baslik: "Oyun Modu ayarlarını her durumda geri verir", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun sırasında bilgisayar kapanırsa güç planı, ses çıkışı ve mikrofon kilidi sonraki açılışta eski haline döner." },
      { yazi: "Oyun içinde kendin değiştirdiğin ses çıkışı ya da güç planı, oyun bitince senin seçtiğin gibi kalır." },
    ],
  },
  {
    v: 328, tarih: "2026-12-23", baslik: "Bildirimler ve yedekler gecikmez", nerede: "uygulama",
    maddeler: [
      { yazi: "Bilgisayar uyuyup uyanınca indirim, oyun duyurusu ve maç bildirimleri saatlerce beklemez." },
      { yazi: "GMID günlerce açık kalsa da yedek her gün alınır." },
      { yazi: "İnternet bir an kopunca aynı indirim yeniden haber verilmez." },
    ],
  },
  {
    v: 327, tarih: "2026-12-23", baslik: "Bilgisayar uyanınca her şey yeniden bağlanır", nerede: "uygulama",
    maddeler: [
      { yazi: "Bilgisayar uyuyup uyanınca ya da internet yarım kopunca Sosyal ve bot kendiliğinden yeniden bağlanır.", git: "feed" },
      { yazi: "Bilgisayarı kapanan ya da uyuyan arkadaşın çevrimiçi görünmeye devam etmez." },
      { yazi: "O an internet yoksa güncelleme 6 saat beklemez, 10-15 dakika sonra yeniden denenir." },
    ],
  },
  {
    v: 326, tarih: "2026-12-23", baslik: "Ses Paneli açıkken sesin kesilmez", nerede: "uygulama",
    maddeler: [
      { yazi: "Kulaklık çıkıp takılınca ya da bilgisayar uyanınca Ses Paneli kendiliğinden yeniden bağlanır; arkadaşların seni duymaya devam eder.", git: "soundpad" },
      { yazi: "Ses Paneli'nde mikrofon değiştirince hemen geçer." },
      { yazi: "Sesle yazma takılırsa söylediğin kaybolmaz, bir kez daha denenir." },
    ],
  },
  {
    v: 325, tarih: "2026-12-23", baslik: "Ders kaydı yarıda kalsa da kaybolmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Ders sürerken elektrik gider ya da uygulama kapanırsa, o ana kadarki yazı sonraki açılışta Notlar'a konur.", git: "notes" },
      { yazi: "Mikrofon ya da kulaklık değişirse kayıt durmaz, kendiliğinden yeniden bağlanır ve sana söyler." },
      { yazi: "Ders kaydı sürerken bilgisayar kendiliğinden uyumaz." },
    ],
  },
  {
    v: 324, tarih: "2026-12-23", baslik: "Sildiğin video geri alınabilir", nerede: "uygulama",
    maddeler: [
      { yazi: "Medya'dan silinen video ve şarkılar artık Geri Dönüşüm Kutusu'na gider; yanlışlıkla silersen geri alırsın.", git: "media" },
      { yazi: "Disk dolunca yarım kalan klip \"kaydedildi\" diye görünmez, nedenini söyler.", git: "clips" },
      { yazi: "Klasörüyle birlikte sildiğin klibin boş kartı listede kalmaz." },
    ],
  },
  {
    v: 323, tarih: "2026-12-23", baslik: "Uyuyan bilgisayar oynama süreni şişirmez", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun açıkken bilgisayar uykuya geçerse uyunan saatler oynama süresine yazılmaz.", git: "library" },
      { yazi: "Güncelleme başlatılamazsa ekran \"indiriliyor\"da takılı kalmaz, nedenini söyler." },
    ],
  },
  {
    v: 322, tarih: "2026-12-23", baslik: "Hatırlatıcılar kaymaz, notlar kaybolmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Ayın 31'ine kurulan hatırlatıcı şubattan sonra yine 31'ine döner.", git: "reminders" },
      { yazi: "Ertelediğin hatırlatıcının adını düzeltmek saatini kaydırmaz.", git: "reminders" },
      { yazi: "Veri dosyası bozulsa bile notların ve içlerindeki resimler geri gelir.", git: "notes" },
    ],
  },
  {
    v: 321, tarih: "2026-12-23", baslik: "Altınlar ve puanlar da korunur", nerede: "discord",
    maddeler: [
      { yazi: "Sunucunun veri dosyası bozulursa sunucu ve bot en yeni sağlam yedekten kendiliğinden açılır." },
    ],
  },
  {
    v: 320, tarih: "2026-12-23", baslik: "Verilerin kaybolmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Elektrik kesilip veri dosyası bozulursa GMID kendini en yeni sağlam yedekten kurtarır." },
      { yazi: "Listedeki her yedeğin yanında \"Geri yükle\" var: tek tıkla o güne dönersin.", git: "settings" },
      { yazi: "Yarım kalmış yedek artık sağlam yedeğin yerini almaz.", git: "settings" },
    ],
  },
  {
    v: 319, tarih: "2026-12-23", baslik: "Belge ve fotoğraf araçları zor dosyalarda şaşmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Yan çekilmiş telefon fotoğrafı PDF'e dik girer.", git: "belge" },
      { yazi: "Başlığı olmayan ya da Excel'den \"Unicode metin\" diye kaydedilen tablolar doğru sütunlara ayrılır.", git: "belge" },
      { yazi: "CSV'de saatler 14:30, küsuratlar 0,3 diye yazılır.", git: "belge" },
      { yazi: "Saydam resim JPG kaydedilince zemin siyah değil beyaz olur.", git: "photo" },
    ],
  },
  {
    v: 318, tarih: "2026-12-23", baslik: "Dönüştürücü zor dosyaları da çevirir", nerede: "uygulama",
    maddeler: [
      { yazi: "Telefon, kamera ve altyazılı videolar MKV'ye sorunsuz çevrilir.", git: "convert" },
      { yazi: "Dik videolar küçültülünce artık minicik kalmaz.", git: "convert" },
      { yazi: "Şarkı çevrilince albüm kapağı kaybolmaz.", git: "convert" },
      { yazi: "5.1 sesli filmler WebM ve Opus'a çevrilir; saydam resimler JPG'de beyaz zeminli olur.", git: "convert" },
    ],
  },
  {
    v: 317, tarih: "2026-12-23", baslik: "Eklenti videoyu unutmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Film bir süre duraklatılınca eklenti artık \"video bulunamadı\" demez.", git: "videos" },
      { yazi: "Eklenti, uygulama güncellenince kendini yeniler.", git: "videos" },
      { yazi: "Eklentinin simgesi ve indirme paneli düzeldi." },
    ],
  },
  {
    v: 316, tarih: "2026-12-23", baslik: "Oyunda daha sessiz", nerede: "uygulama",
    maddeler: [
      { yazi: "Tam ekran oyunun üstünde kalan yapışkan notlar oyunun arkasına geçer, oyundan çıkınca geri gelir.", git: "notes" },
      { yazi: "Güncelleme, fırsat ve kapak indirme gibi arka plan işleri oyun bitene kadar bekler.", git: "gamemode" },
    ],
  },
  {
    v: 315, tarih: "2026-12-23", baslik: "İndirici: ses eksik kalmaz", nerede: "uygulama",
    maddeler: [
      { yazi: "Film sitelerinden sessiz inen videolara sesi kendiliğinden eklenir.", git: "videos" },
      { yazi: "Site video yerine hata sayfası verirse \"tamamlandı\" demez, nedenini yazar.", git: "videos" },
      { yazi: "Yalnız ses indirince yanına altyazı ya da dublaj dosyası düşmez.", git: "videos" },
    ],
  },
  {
    v: 314, tarih: "2026-12-23", baslik: "Oyun masaları ve Akış", nerede: "uygulama",
    maddeler: [
      { yazi: "Rulette kasandaki altın fişlerin yanında yazar; Geri al yalnız son koyduğunu alır.", git: "salon" },
      { yazi: "Arkadaşın masa açınca sen bakarken o masa kendiliğinden gelir.", git: "salon" },
      { yazi: "Slot kolunu sonuna kadar çekmen gerekmez, dörtte üçü yeter.", git: "salon" },
      { yazi: "Akış'ta Paylaş düğmesi artık kutudan taşmaz; Birlikte oyna kısayolları ayrı satırda.", git: "feed" },
      { yazi: "Malikânem manzarası geniş pencerede de tam görünür.", git: "salon" },
    ],
  },
  {
    v: 313, tarih: "2026-12-23", baslik: "Ekranlarda ince ayar", nerede: "uygulama",
    maddeler: [
      { yazi: "Kliplerin karışık dosya adı yerine \"Klip · 11 Eki 20:10\" yazar.", git: "clips" },
      { yazi: "Bağlantı Testi ölçerken boş durmaz, sonuçların yeri görünür.", git: "ping" },
      { yazi: "Küçük pencerede çizim tahtasının Kopyala düğmesi kesilmez.", git: "draw" },
      { yazi: "Soru işaretleri ve silme çarpıları daha kolay tıklanır." },
    ],
  },
  {
    v: 312, tarih: "2026-12-23", baslik: "Yılbaşı gecesi", nerede: "uygulama",
    maddeler: [
      { yazi: "31 Aralık akşamı Giriş Salonu'nda havai fişekler ve yeni yıla geri sayım var.", git: "home" },
      { yazi: "1 Ocak'ta malikâne seni \"Mutlu yıllar\" diye karşılar.", git: "home" },
      { yazi: "Küçük pencerede malikâne resmi artık düğmelerin altına girmiyor." },
    ],
  },
  {
    v: 311, tarih: "2026-12-23", baslik: "Oyununu ne yavaşlatıyor?", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun oynarken arkada en çok neyin yorduğunu GMID kendisi ölçer; test başlatmana gerek yok.", git: "gamemode" },
      { yazi: "Belirgin yoran bir şey varsa oyun kapanınca bir cümleyle söyler (günde en çok bir kez).", git: "gamemode" },
    ],
  },
  {
    v: 310, tarih: "2026-12-23", baslik: "Oyun künyeleri daha eksiksiz", nerede: "uygulama",
    maddeler: [
      { yazi: "Tasarımcı ve yönetmen bilgisi kaynak yoğunken boş kalmıyor; uygulama bekleyip yeniden soruyor.", git: "archive" },
    ],
  },
  {
    v: 309, tarih: "2026-12-23", baslik: "Büyük çark, oyun künyeleri ve derli toplu adlar", nerede: "uygulama",
    maddeler: [
      { yazi: "Puanlarım baştan tasarlandı: en yüksek puanın vitrinde; Kapaklar, Liste ve Stüdyolar görünümleri var.", git: "archive" },
      { yazi: "Her oyunda künye: tasarımcı, yönetmen, geliştirici, yayımcı. Ada basınca o adın puanladığın bütün oyunları gelir.", git: "archive" },
      { yazi: "Çark normal görünümde de büyük; liste ve son sonuçlar solunda küçük bir pencerede.", git: "fun" },
      { yazi: "Film ve Dizi menüde kendi yerinde, artık aramadan da kolay bulunuyor.", git: "films" },
      { yazi: "Eski adlar bütün uygulamada, eklentide ve botta yenileriyle değişti." },
    ],
  },
  {
    v: 308, tarih: "2026-12-23", baslik: "Masalar yan panelde, Okey'de taş sürükleme", nerede: "uygulama",
    maddeler: [
      { yazi: "Poker, Okey, Rulet ve Emlak'ta açık masalar sağda hep görünür; + Masa aç ile kendi masanı kur, herkes görsün", git: "salon:poker" },
      { yazi: "Okey'de taşı tutup sürükle: ıstakada diz, ortadan ya da soldan çek, köşeye at", git: "salon:okey" },
      { yazi: "Pokerde masa büyüklüğü, getireceğin fiş ve ipuçları yandaki panelde seçilir, masanın üstü boş kalır", git: "salon:poker" },
      { yazi: "Poker öğreticisi tek boyda açılıyor, yanlışlıkla kapanmıyor", git: "salon:poker" },
    ],
  },
  {
    v: 307, tarih: "2026-12-23", baslik: "Discord'da yeni düzen, büyük duyuru afişleri, iki odada müzik", nerede: "discord",
    maddeler: [
      { yazi: "Kanal düzeni yenilendi: haberler ve yayıncılar üstte, yetkili ve destek ortada, sohbet ve oyun altta" },
      { yazi: "Sohbet Odası Kur: içine girene sohbet odası açılır, herkes çıkınca silinir" },
      { yazi: "Oyunların konuşulduğu oyun-sohbet kanalı ve her kanalın üstünde tek cümlelik açıklama" },
      { yazi: "/kur öneri artık şablonda olmayan kanalları da gösterir" },
      { yazi: "Ücretsiz oyun, yama ve sürüm duyuruları büyük afişle gelir: üstü çizili fiyat, son gün ve mağaza düğmesi" },
      { yazi: "Yama notları tek paragraf değil, madde madde" },
      { yazi: "İkinci bir müzik botu eklenirse iki ses odası aynı anda farklı şarkı dinleyebilir" },
    ],
  },
  {
    v: 306, tarih: "2026-12-23", baslik: "Oyuncu aramada düğmeli koltuklar ve düzelen hatalar", nerede: "discord",
    maddeler: [
      { yazi: "#oyuncu-ara kanalında kalıcı panel: oyunu seç, iki soruyu yanıtla, ilanın açılsın" },
      { yazi: "İlan kartında her boş yer artık bir düğme; basan doğrudan odana gelir" },
      { yazi: "Kadro dolunca ilan size sorulur; biri çıkarsa arama sürer, unutulan ilan kendiliğinden kapanır" },
      { yazi: "Kendi odan varken Oda Kur'a girince oda silinmiyor, sesten düşmüyorsun" },
      { yazi: "Bot odaları kayıt kanalını doldurmuyor; Spotify şarkı adı üç ayrı yoldan okunuyor" },
      { yazi: "Klipte Sesi düzenle: Tüm ses, Yalnız Discord ya da Yalnız Mikrofon seçilir", git: "clips" },
      { yazi: "Sayaçta dakika ve saniye boş gelir, 5 saniye yazmak kolay", git: "timer" },
      { yazi: "YouTube canlı altyazısı kopunca kaldığı yerden sürer, dil değişince baştan başlamaz", git: "settings/downloader" },
    ],
  },
  {
    v: 305, tarih: "2026-12-23", baslik: "Kimliği doğrudan yazıcıdan al", nerede: "uygulama",
    maddeler: [
      { yazi: "Tarayıcıdan al: kimliği cama koy, ön ve arka yüzü sırayla tara; sayfaya kendisi yerleşir.", git: "photo:sayfa" },
      { yazi: "Tarama kalitesini uygulama seçer, dosya kaydetmekle uğraşmazsın. Taranan resim bilgisayarda saklanmaz.", git: "photo:sayfa" },
      { yazi: "A4 belge de taranır ve kâğıdın tamamına oturur.", git: "photo:sayfa" },
    ],
  },
  {
    v: 304, tarih: "2026-12-23", baslik: "Kimlik fotokopisi: gri zemin yok, yazılar net", nerede: "uygulama",
    maddeler: [
      { yazi: "Tarayıcının gri ya da gölgeli kâğıdı artık PDF'e girmez; yalnız kimlik kalır.", git: "photo:sayfa" },
      { yazi: "Netleştir: zemin beyaza çekilir, yazılar koyulaşır. Kimlikte kendiliğinden açılır, istersen kapat.", git: "photo:sayfa" },
      { yazi: "Tarama baskı için düşük kaliteliyse uyarır.", git: "photo:sayfa" },
    ],
  },
  {
    v: 303, tarih: "2026-12-23", baslik: "Soluk taranmış kimlik de doğru kırpılır", nerede: "uygulama",
    maddeler: [
      { yazi: "A4 Sayfa: kâğıda çok yakın renkte taranmış kimliğin kenarları artık kesilmez.", git: "photo:sayfa" },
    ],
  },
  {
    v: 302, tarih: "2026-12-23", baslik: "A4 Sayfa: kimlik fotokopisi", nerede: "uygulama",
    maddeler: [
      { yazi: "Kimliğin önünü ve arkasını kâğıda istediğin gibi yerleştir, döndür, tek sayfa PDF olarak kaydet.", git: "photo:sayfa" },
      { yazi: "Taramanın boş kenarları kendiliğinden kırpılır, kart gerçek kimlik boyuna gelir.", git: "photo:sayfa" },
      { yazi: "İstersen üstüne soluk bir yazı ekle (\"Yalnız ev kiralama için\") ya da siyah beyaz yap.", git: "photo:sayfa" },
    ],
  },
  {
    v: 301, tarih: "2026-12-23", baslik: "Eklentiyi başka Chrome hesabına kur", nerede: "uygulama",
    maddeler: [
      { yazi: "Tarayıcı eklentisi kartında artık her zaman Klasörü aç ve Başka hesaba kur düğmeleri var.", git: "videos" },
      { yazi: "Birden çok Chrome hesabı ve tarayıcı aynı anda bağlı kalır; yenisini bağlayınca eskisi kopmaz.", git: "videos" },
      { yazi: "Aramaya (Ctrl+K) \"eklenti\" yazınca klasör doğrudan açılır." },
    ],
  },
  {
    v: 300, tarih: "2026-12-23", baslik: "Sunucu Windows'la birlikte açılsın", nerede: "uygulama",
    maddeler: [
      { yazi: "Bilgisayarı yeniden başlatınca GMID sunucusu ve Discord botu kendiliğinden geri gelebilir; bir kez açman yeter (yalnız yönetici).", git: "settings/topluluk" },
      { yazi: "Sunucu yanlışlıkla iki kez açılırsa ikincisi bota bağlanmadan kapanır; komutlar iki kez cevaplanmaz." },
    ],
  },
  {
    v: 299, tarih: "2026-12-23", baslik: "Bilgisayarın oyuna hazır mı?", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Modu'nda yeni kontrol: ekran hızı, ekran kablosu, Xbox arka plan kaydı, güç planı, RAM, sıcaklık ve disk gibi oyunu yavaşlatan şeylere bakar.", git: "gamemode" },
      { yazi: "Bulduğunu tek cümleyle söyler, düzeltilebileni tek düğmeyle düzeltir ya da doğru ayar sayfasını açar.", git: "gamemode" },
      { yazi: "O an bilgisayarını en çok yoran programları da listeler.", git: "gamemode" },
    ],
  },
  {
    v: 298, tarih: "2026-12-23", baslik: "Oyun bitince özet", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyunu kapatınca Giriş Salonu'nda özeti çıkar: ne kadar oynadın, bu hafta toplamın, kaç gündür arka arkaya ve o oyunda aldığın klipler.", git: "home" },
      { yazi: "Özetten tek tıkla oyuna not alabilir ya da yeniden oynayabilirsin.", git: "home" },
    ],
  },
  {
    v: 297, tarih: "2026-12-23", baslik: "Oyunda en hafif GMID", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Modu'nda yeni seçenek: En hafif. Oyun açıkken klip kaydı, sesli komutlar ve indirmeler durur, oyun kapanınca geri gelir.", git: "gamemode" },
      { yazi: "Oyun bitince GMID'in o oyunda bilgisayarını ne kadar yorduğu parça parça görünür; test başlatmak gerekmez.", git: "gamemode" },
      { yazi: "Arama kutusuna \"oyunum kasıyor\" yazınca en hafif kip tek tuşla açılır." },
    ],
  },
  {
    v: 296, tarih: "2026-12-23", baslik: "Oyunda GMID uyur, ajanda kısayolları döndü", nerede: "uygulama",
    maddeler: [
      { yazi: "Düzeltildi: oyun içi paneldeki FPS ölçümü panel kapanınca arka planda açık kalabiliyor, bilgisayar yeniden başlayana kadar oyunu yavaşlatabiliyordu." },
      { yazi: "Oyundayken görünmeyen GMID pencereleri uyur: ekran kartını kullanmaz, müzik ve bildirimler sürer. Kütüphanede olmayan tam ekran oyunlarda da geçerli." },
      { yazi: "\"GMID oyunu yavaşlatıyor mu?\" testi artık GMID'in tamamını ölçer ve en çok yoran parçayı yazar.", git: "gamemode" },
      { yazi: "Ajanda'nın üstteki kısayolları ve notun üstündeki simgeler geri geldi.", git: "notes" },
    ],
  },
  {
    v: 295, tarih: "2026-12-23", baslik: "Malikâne Ödülleri", nerede: "discord",
    maddeler: [
      { yazi: "31 Aralık 20:00'de yılın enleri açıklanır: yılın oyunu, yapımı, klibi, düellocusu, eleştirmeni ve daha fazlası." },
      { yazi: "/ödüller: şimdilik kimin önde olduğunu gösterir." },
      { yazi: "Kazananların profiline kalıcı rozet eklenir, zillerine haber düşer.", git: "profile" },
    ],
  },
  {
    v: 294, tarih: "2026-12-23", baslik: "Oyun önce gelir", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun açılınca klip kaydı hafifler: tek ekran, en çok 1080p ve 75 kare. 144/240 kare ya da tüm ekranlar seçiliyse oyunda bunlar geçerli olmaz.", git: "settings/klip" },
      { yazi: "Klip kaydı ve GMID'in pencereleri ekran kartında oyunun arkasında sıra bekler." },
      { yazi: "Yeni \"Oyun açıkken\" ayarı: Hafif, Tam kalite ya da Kaydetme.", git: "settings/klip" },
      { yazi: "Sesli komut dinleyicisi işlemciyi oyundan arta kalan zamanda kullanır." },
    ],
  },
  {
    v: 293, tarih: "2026-12-23", baslik: "2026 nasıl geçti?", nerede: "uygulama",
    maddeler: [
      { yazi: "Yılın hikâyesi: malikânenin kapısı açılır, oyun odası, takvim duvarı, saat kulesi, sinema, albüm ve kupa odasını gezersin. Sonunda paylaşılacak kartın var.", git: "wrapped" },
      { yazi: "Aynı hikâye her ay için de açılır: üstten ayı seç.", git: "wrapped" },
      { yazi: "Oyun algılama daha hafif: açık programları her seferinde baştan sorgulamaz." },
    ],
  },
  {
    v: 292, tarih: "2026-12-23", baslik: "Oyun açılınca ekran kartı belleği boşalır", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun açıldıktan yarım dakika kadar sonra sesle yazma modeli ekran kartı belleğinden atılır, oyun kapanınca kendiliğinden geri yüklenir. Oyunda ilk dikte bu yüzden biraz geç başlar.", git: "settings/dikte" },
      { yazi: "Oyunda sesli komuta benzeyen bir söz duyulunca artık model yüklenmez. Kendi komutlarını oyunda biraz daha net söylemen gerekebilir.", git: "settings/dikte" },
    ],
  },
  {
    v: 291, tarih: "2026-12-23", baslik: "GMID oyunu yavaşlatıyor mu?", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Modu'nda yeni test: klip kaydı açık ve kapalıyken oyununun FPS'ini ölçer, farkı söyler, tek dokunuşla hafifletir.", git: "gamemode" },
      { yazi: "Kayıt ekran kartı yerine işlemciye düştüğünde artık oyuna yol verir ve birkaç dakika sonra ekran kartını yeniden dener. Eskiden uygulama kapanana kadar öyle kalıyordu.", git: "settings/klip" },
      { yazi: "Kayıt işlemciyle yapılıyorsa Klip kaydı ayarında bunu görürsün.", git: "settings/klip" },
    ],
  },
  {
    v: 290, tarih: "2026-12-23", baslik: "Akıcılık: uygulama ve oyun için hafifletme", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun öndeyken ya da pencere arkadayken bütün süs hareketleri durur; ekran kartı oyuna kalır." },
      { yazi: "Klip kaydında Otomatik artık ekran hızının yarısı civarında (144 Hz ekranda 72 kare): oyuna yükü yarıya iner. 144'ü elle seçebilirsin.", git: "settings/klip" },
      { yazi: "Müzik çalarken uygulama çok daha az çalışır.", git: "media" },
      { yazi: "Giriş Salonu'ndaki kar ve ışıklar, sinema ampulleri, canlı noktaları aynı görünür ama çok daha hafif çizilir.", git: "home" },
      { yazi: "Oyundayken kullanılmayan sesle yazma modeli 15 yerine 5 dakikada ekran kartı belleğinden çıkar." },
    ],
  },
  {
    v: 289, tarih: "2026-12-23", baslik: "Malikânenin uşağı konuşuyor", nerede: "discord",
    maddeler: [
      { yazi: "Discord'da bota @ ile seslen ya da /uşak yaz: sohbet eder, soruları yanıtlar, hangi komutun ne yaptığını anlatır." },
      { yazi: "Yapay zekâ isteğe bağlı: sunucu sahibi ücretsiz bir anahtar yazmadan çalışmaz." },
    ],
  },
  {
    v: 288, tarih: "2026-12-23", baslik: "Futbol: Milli Takım ve Avrupa maçları", nerede: "uygulama",
    maddeler: [
      { yazi: "Futbol'da Milli takımlar bölümü: Türkiye'nin maçları ve kadrosu, EURO elemeleri, Uluslar Ligi.", git: "football" },
      { yazi: "Favori takımının Avrupa maçları da artık bildirilir; takım ve ülke adları Türkçe." },
      { yazi: "Discord futbol kanalı Türk takımlarının Avrupa maçlarını ve Milli Takım'ı da duyurur." },
      { yazi: "Ses Paneli kapanınca Windows'un varsayılan mikrofonu kabloda kalmışsa gerçek mikrofonuna döner.", git: "soundpad" },
    ],
  },
  {
    v: 287, tarih: "2026-12-23", baslik: "Valorant, LoL ve Fortnite haberleri", nerede: "uygulama",
    maddeler: [
      { yazi: "Oyun Haberleri'nde artık Valorant, League of Legends ve Fortnite da takip edilebiliyor; Riot haberleri Türkçe gelir.", git: "follow" },
      { yazi: "Takip ettiğin her oyunda en son yama notu hep görünür.", git: "follow" },
      { yazi: "Discord'da /yama ekle valorant yazınca bu oyunların duyuruları da yama kanalına düşer." },
    ],
  },
  {
    v: 286, tarih: "2026-12-23", baslik: "Karakter sesleri ve tek tıkla kablo", nerede: "uygulama",
    maddeler: [
      { yazi: "Karakter sesleri: bağlantıyı yapıştır, GMID yalnız konuşmayı çıkarsın, beğendiğin replikleri Ses Paneli'ne ekle.", git: "voice" },
      { yazi: "Sanal ses kablosu artık tek \"Kur\" düğmesiyle kuruluyor.", git: "soundpad" },
      { yazi: "Zilin üstündeki sayı artık kırmızı zeminde." },
    ],
  },
  {
    v: 285, tarih: "2026-12-23", baslik: "Ne oynasak, ne izlesek?", nerede: "uygulama",
    maddeler: [
      { yazi: "Bu akşam ne oynasak? Arkadaşlarını seç, hepinizde olan oyunlar çıksın, oy verin; kazananla oyun gecesi kur.", git: "sec-oyun" },
      { yazi: "Birlikte ne izlesek? “İzlenecek” listelerinizden birlikte seçin, kazananla izleme odası açılsın.", git: "sec-film" },
    ],
  },
  {
    v: 284, tarih: "2026-12-23", baslik: "Kaçırdıkların zilde, panel sana göre", nerede: "uygulama",
    maddeler: [
      { yazi: "Üst çubukta zil var: biten indirme, arkadaşlık isteği, davet, ücretsiz oyun ve geçen hatırlatıcı tek yerde. Uygulaman kapalıyken gelenler de duruyor." },
      { yazi: "Oyun içi panelde kalem düğmesi: kartları sürükleyip sırala, istemediğini gizle." },
    ],
  },
  {
    v: 283, tarih: "2026-12-23", baslik: "Daha az düğme, sağ tık menüsü", nerede: "uygulama",
    maddeler: [
      { yazi: "Klipler, Notlar ve Format sadeleşti: bir klibe, nota ya da programa sağ tıkla, yapılabilecekler çıksın.", git: "clips" },
      { yazi: "Notta yazıyı seçince biçim araçları üstünde beliriyor; liste, başlık ve resim “Ekle”de.", git: "notes" },
    ],
  },
  {
    v: 282, tarih: "2026-12-23", baslik: "Malikânede yılbaşı", nerede: "uygulama",
    maddeler: [
      { yazi: "Giriş'te kar ve ışıklar, şöminede çoraplar. 31 Aralık'ta sürpriz bir hediye var.", git: "home" },
      { yazi: "Giriş Salonu artık “şu an”ı gösteriyor: kim içeride, nerede kaldın, sırada ne var.", git: "home" },
      { yazi: "Ayarlar 7 başlığa indi; az kullanılanlar kapalı “Gelişmiş” bölümünde.", git: "settings/genel" },
      { yazi: "Yazılar büyüdü ve kısaldı. Ayrıntı merak edersen “?” işaretine bas." },
    ],
  },
  {
    v: 281, tarih: "2026-12-23", baslik: "Uygulama sadeleşti", nerede: "uygulama",
    maddeler: [
      { yazi: "Menü 16 satırdan 9'a indi; bölümler artık hep sayfanın üstünde. Hiçbir şey silinmedi." },
      { yazi: "Menünü kendin düzenle: sırala, istemediğini gizle. Eski menüye tek tıkla dönülür.", git: "settings/gorunum" },
      { yazi: "Arama artık günlük dili anlıyor: “okey”, “sesimi değiştir”, hatta “15 dk sayaç” yaz.", git: "ara" },
      { yazi: "Tek dosya ekranı: dosyayı bırak, ne yapılabileceğini göstersin.", git: "dosya" },
      { yazi: "Bu sayfa: en son ne eklendiğini buradan görürsün." },
    ],
  },
  {
    v: 280, tarih: "2026-12-22", baslik: "Oyunlar tek tıkla masada", nerede: "uygulama",
    maddeler: [
      { yazi: "Rulette fişi sürükleyip bırak; ikili, üçlü, dörtlü bahis yap.", git: "salon:rulet" },
      { yazi: "Slot kolunu tutup aşağı çek.", git: "salon:slot" },
      { yazi: "Blackjack'te hamle önerisi ve adalet testi.", git: "salon:blackjack" },
      { yazi: "Emlak'ta semt resimleri ve büyük tapu kartları.", git: "salon:emlak" },
    ],
  },
  { v: 279, tarih: "2026-12-22", baslik: "GMID - BOT'un yeni yüzü", nerede: "discord", maddeler: [{ yazi: "Botun yeni resmi: malikânenin kâhyası." }] },
  { v: 278, tarih: "2026-12-22", baslik: "Discord'a giriş ekranı", nerede: "discord", maddeler: [{ yazi: "Yeni gelen önce kuralları onaylar, sonra ilgi alanlarını seçer." }] },
  { v: 275, tarih: "2026-12-22", baslik: "Dinleme odası her yerden", nerede: "uygulama", maddeler: [{ yazi: "Farklı evlerdeki arkadaşlarla aynı anda, aynı saniyede dinle.", git: "feed" }] },
  {
    v: 272, tarih: "2026-12-22", baslik: "Arkadaşların için kolaylıklar", nerede: "uygulama",
    maddeler: [
      { yazi: "Sorun raporu doğrudan yöneticiye gider.", git: "settings/hakkinda" },
      { yazi: "Arkadaşların, sen port açmadan sunucuna bağlanabilir.", git: "settings/topluluk" },
    ],
  },
  { v: 270, tarih: "2026-12-22", baslik: "Discord'da oyunlar", nerede: "discord", maddeler: [{ yazi: "/blackjack, /slot ve /düello; altının uygulamadakiyle ortak." }] },
  { v: 269, tarih: "2026-12-22", baslik: "Poker gerçek masada", nerede: "uygulama", maddeler: [{ yazi: "Oval masa, bahis fişleri ve oyun sesleri.", git: "salon:poker" }] },
  { v: 266, tarih: "2026-12-22", baslik: "Kupa dolabı", nerede: "uygulama", maddeler: [{ yazi: "18 madalya; hedefini doldur, altınını al.", git: "salon:kupalar" }] },
  { v: 263, tarih: "2026-12-22", baslik: "Araçlara yeni görünüm", nerede: "uygulama", maddeler: [{ yazi: "Oyun Modu'na çalıştırma düğmesi, Ses Paneli'ne ışıklı tuşlar.", git: "gamemode" }] },
  { v: 262, tarih: "2026-12-22", baslik: "Şömine başı", nerede: "uygulama", maddeler: [{ yazi: "Akış'ın yanında yanan şömine; başında kim var görünür.", git: "feed" }] },
  { v: 258, tarih: "2026-12-22", baslik: "Malikânem", nerede: "uygulama", maddeler: [{ yazi: "Kendi malikâneni büyüt; sen yokken de altın biriktirir.", git: "salon:malikane" }] },
  { v: 255, tarih: "2026-12-22", baslik: "Sinema havası", nerede: "uygulama", maddeler: [{ yazi: "Film & Dizi'ye perdeler ve ışıklı tabela.", git: "films" }] },
  { v: 247, tarih: "2026-12-22", baslik: "Okey ve Emlak", nerede: "uygulama", maddeler: [{ yazi: "Dört kişilik okey; eksik yere bilgisayar oturur.", git: "salon:okey" }, { yazi: "Kendi tahtamızla mülk oyunu.", git: "salon:emlak" }] },
  { v: 244, tarih: "2026-12-21", baslik: "Topluluk puanları", nerede: "uygulama", maddeler: [{ yazi: "Bir filme ya da oyuna malikânenin kaç verdiğini gör.", git: "films" }] },
  { v: 234, tarih: "2026-12-21", baslik: "Discord'da müzik", nerede: "discord", maddeler: [{ yazi: "/p ile şarkı çal; düğmeli çalar paneli." }] },
  { v: 230, tarih: "2026-12-21", baslik: "Kendi sesli komutların", nerede: "uygulama", maddeler: [{ yazi: "Bir cümle seç; söyleyince istediğin program ya da site açılsın.", git: "settings/dikte" }] },
  { v: 227, tarih: "2026-12-21", baslik: "Altın Salonu açıldı", nerede: "uygulama", maddeler: [{ yazi: "Saatlik, günlük ve haftalık altın ödülü; gerçek para yok.", git: "salon" }] },
  { v: 215, tarih: "2026-12-20", baslik: "Reklam engelleyici", nerede: "uygulama", maddeler: [{ yazi: "Tarayıcı eklentisine reklam engelleme geldi.", git: "settings/indirici" }] },
  { v: 214, tarih: "2026-12-20", baslik: "Oyun haberleri ve profiller", nerede: "uygulama", maddeler: [{ yazi: "Takip ettiğin oyunların yamalarından haberin olsun.", git: "follow" }, { yazi: "Her oyuna ayrı Oyun Modu profili.", git: "gamemode" }] },
  { v: 213, tarih: "2026-12-20", baslik: "Ses değiştirici", nerede: "uygulama", maddeler: [{ yazi: "Discord'da robot, telsiz, mağara gibi seslerle konuş.", git: "voice" }] },
];

export const SON = YENILIKLER[0];
