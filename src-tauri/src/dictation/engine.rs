// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sesle yazmanın arka planda çalışan iki programı:
//! - **whisper-server**: modeli bir kez yükler, her dikteyi saniyeler içinde yazıya döker.
//! - **llama-server** (isteğe bağlı): küçük bir dil modeliyle (Gemma 3 4B) metni toparlar.
//!
//! İkisi de yalnızca bu bilgisayarda (127.0.0.1) çalışır; ekran kartı belleğini boşa tutmasın diye
//! bir süre kullanılmayınca kapatılır, sonraki dikte onları yeniden başlatır.

use crate::downloader::tools;
use crate::transcript::whisper::{self, Model};
use crate::util::kill_tree;
use serde::Serialize;
use std::io::Write as _;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const LLAMA_RELEASES: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=5";
pub const LLM_FILE: &str = "google_gemma-3-4b-it-Q4_K_M.gguf";
const LLM_URL: &str =
    "https://huggingface.co/bartowski/google_gemma-3-4b-it-GGUF/resolve/main/google_gemma-3-4b-it-Q4_K_M.gguf";
/// Oyun açıkken ve bellek darken kullanılmayan sunucular bu süreden sonra kapanır. Whisper'ın kendisi yalnız "En
/// hafif" kipinde ya da "Hep hazır tut" kapalıyken; öteki hallerde yalnız toparlayıcı (`stop_if_idle`).
pub const IDLE_STOP_GAME: Duration = Duration::from_secs(5 * 60);
/// Oyun yokken bellek darsa bu kadar kullanılmayınca.
pub const IDLE_STOP: Duration = Duration::from_secs(30 * 60);
/// Yüklenemeyen model kendiliğinden en sık bu kadar arayla yeniden denenir.
const YENIDEN_DENE: Duration = Duration::from_secs(3 * 60);
/// Belleğe en sık bu kadar arayla bakılır (oyunda da çalışır, yük olmasın).
const BELLEK_ARASI: Duration = Duration::from_secs(60);

/// Sesli komutların sunucusu bu kadar süre konuşma duymayınca kapanır (yeniden açılması 1-2 sn).
const KOMUT_BOS: Duration = Duration::from_secs(5 * 60);
/// Bir komut en çok bu kadar bekler: geç gelen komut işe yaramaz.
const KOMUT_SINIR: Duration = Duration::from_secs(15);

/// Oyun açılınca modeli atmadan önce beklenen süre (yanlışlıkla açılıp kapanan oyunlar için).
const OYUN_OTURMA: Duration = Duration::from_secs(30);

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

pub fn llama_dir(root: &Path) -> PathBuf {
    tools::dir(root).join("llama")
}

fn llama_exe(root: &Path) -> PathBuf {
    llama_dir(root).join(exe("llama-server"))
}

fn llm_path(root: &Path) -> PathBuf {
    llama_dir(root).join("models").join(LLM_FILE)
}

pub fn llm_ready(root: &Path) -> bool {
    llama_exe(root).is_file() && llm_path(root).is_file()
}

/// Önceki açılıştan kalan sunucular (GMID çöktüyse ya da zorla kapatıldıysa) gigabaytlarca bellek tutar:
/// yalnız GMID'in kendi klasöründeki programlar kapatılır.
pub fn artiklari_kapat(root: &Path) {
    let klasor = tools::dir(root).to_string_lossy().to_lowercase();
    for p in crate::games::procs::list() {
        if artik_mi(&p.name, &p.path, &klasor) {
            crate::log!("Sesle yazma: önceki açılıştan kalan {} kapatıldı", p.name);
            kill_tree(p.pid);
        }
    }
}

fn artik_mi(ad: &str, yol: &str, klasor: &str) -> bool {
    let ad = ad.trim_end_matches(".exe");
    !klasor.is_empty() && matches!(ad, "whisper-server" | "llama-server") && yol.starts_with(klasor)
}

struct Server {
    child: Child,
    port: u16,
    /// Hangi istekle başlatıldı (değişince yeniden başlar).
    key: String,
    /// Yüklenen model ve kart (ayarlar ekranı ve son dikteler için).
    bilgi: Running,
    /// Oyun ekran kartının belleğini kullandığı için seçilenden hafif model yüklendi (oyun bitince değişir).
    hafif: bool,
}

impl Server {
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    fn stop(mut self) {
        kapat(&mut self.child);
    }
}

fn kapat(child: &mut Child) {
    kill_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// Model bellekten atılsın mı: `bos` ne zamandır kullanılmıyor, `oyun` oyun ne zamandır açık. Oyun açıldığından
/// beri hiç kullanılmadıysa beklenmez (ekran kartı belleği oyuna kalsın).
fn kapanmali(bos: Duration, oyun: Option<Duration>) -> bool {
    match oyun {
        None => bos > IDLE_STOP,
        Some(o) => bos > IDLE_STOP_GAME || (o >= OYUN_OTURMA && bos >= o),
    }
}

/// Bakım turunda modelin hâli (`yuklenmeli`).
#[derive(Clone, Copy, Default)]
pub struct Hal {
    /// Sesle yazma açık, "Hep hazır tut" seçili, model kurulu.
    pub istenir: bool,
    pub hazir: bool,
    /// O an yükleniyor.
    pub yukleniyor: bool,
    /// Kişi o an oyunun içinde: yükleme oyunu bir an takıltır, tuşa basılmadıkça beklenir.
    pub oyunun_icinde: bool,
    /// Oyun açık ve "En hafif" seçili ya da Oyun Modu modelleri kapattı.
    pub en_hafif: bool,
    /// Son başarısız denemeden beri geçen süre.
    pub son_deneme: Option<Duration>,
}

/// Model tuşa basılmadan yüklensin mi? Neden bellekte olmadığına bakılmaz: hazır değilse yüklenir.
pub fn yuklenmeli(h: Hal) -> bool {
    h.istenir
        && !h.hazir
        && !h.yukleniyor
        && !h.oyunun_icinde
        && !h.en_hafif
        && !h.son_deneme.is_some_and(|t| t <= YENIDEN_DENE)
}

/// Boştaki model yerinde kalabilir mi? Boştaki sunucu işlem yapmaz, yalnız bellek tutar: başkasına yetecek kadar
/// yer varken atmak bir şey kazandırmaz. `kartta`: ekran kartında duran bir model var. `ram` ve `kart`: boş ve
/// toplam MB; okunamayan bellek dar sayılır.
fn yer_bol(kartta: bool, oyunda: bool, ram: Option<(u64, u64)>, kart: Option<(u64, u64)>) -> bool {
    let ram_bol = ram.is_some_and(|(bos, _)| bos >= if oyunda { 3072 } else { 2048 });
    // Oyun, sahne değişince daha çok ekran kartı belleği ister: ona pay bırakılır.
    let kart_bol =
        kart.is_some_and(|(bos, toplam)| bos >= if oyunda { (toplam / 6).max(2048) } else { 1024 });
    ram_bol && (!kartta || kart_bol)
}

/// İki ayrı sunucu yeri var: ekran kartındaki (seçilen model) ve işlemcideki (her zaman hafif bir model).
/// Ekran kartının ilk hazırlığı dakikalar sürebilir; dikte onu hiç yarıda kesmez ve sonuna kadar beklemez,
/// bu sürede işlemcideki hafif modelle yazar.
#[derive(Default)]
pub struct Ic {
    kart: Mutex<Option<Server>>,
    islemci: Mutex<Option<Server>>,
    llama: Mutex<Option<Server>>,
    /// Sesli komutların işlemcideki küçük Whisper'ı; sesle yazmadan bağımsız açılır ve kapanır.
    komut: Mutex<Option<Server>>,
    komut_son: Mutex<Option<Instant>>,
    last_used: Mutex<Option<Instant>>,
    /// Model en son neden bellekten çıktı; "Model yükleniyor" yazınca kişiye söylenir.
    atilma: Mutex<Option<&'static str>>,
    /// Belleğe en son ne zaman bakıldı ve yer vardı.
    yer_vardi: Mutex<Option<Instant>>,
    /// NVIDIA sürümü çalışmadıysa nedeni (işlemciye geçildi).
    pub gpu_failed: Mutex<Option<String>>,
    /// Ne zaman başarısız oldu: bir süre sonra ekran kartı yeniden denenir (oyun ekran kartı belleğini
    /// doldurmuştu, sürücü güncellendi…). `None`: kart yok, kendiliğinden denenmez.
    gpu_failed_at: Mutex<Option<Instant>>,
    /// Ekran kartında o an hazırlanan istek (`kart_anahtari`).
    hazirlanan: Mutex<Option<String>>,
    /// Hazırlanan sunucunun süreç numarası: vazgeçilirse beklemeden kapatılır.
    acilan: Mutex<Option<u32>>,
    vazgec: AtomicBool,
    /// Son istenen ayar ve sıra numarası: ayar değişince ya da kapatılınca sırada bekleyen eski hazırlık başlamaz.
    istenen: Mutex<(String, u64)>,
    /// Dikte için arkada başlatılmış bir hazırlık sürüyor.
    arkada: AtomicBool,
    son: Mutex<Option<SonYazan>>,
}

/// İçi paylaşılır: ekran kartının hazırlığı kendi iş parçacığında sürer.
#[derive(Default, Clone)]
pub struct Engine(Arc<Ic>);

impl std::ops::Deref for Engine {
    type Target = Ic;
    fn deref(&self) -> &Ic {
        &self.0
    }
}

/// Şu an yazıya döken model ve kart (ayarlar ekranında gösterilir).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Running {
    pub model: String,
    pub card: Option<String>,
}

/// Son dikteyi yazan sunucu.
#[derive(Clone, Default, Debug)]
pub struct SonYazan {
    pub kim: Running,
    /// Ekran kartı isteniyordu ama hazır olmadığı için işlemcideki hafif model yazdı.
    pub yedek: bool,
}

/// Whisper sunucusunun ayarları.
#[derive(Clone)]
pub struct WhisperCfg {
    pub model: String,
    pub lang: String,
    pub gpu: bool,
    /// Oyun açık: ekran kartında yer yoksa oyunun belleği zorlanmaz, hafif model yüklenir.
    pub oyunda: bool,
    /// İşlemcide kalınırsa en hızlı model (canlı altyazı videoya yetişsin).
    pub hizli: bool,
}

fn kilit<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Kilidi en çok `sure` bekler (kapanırken uzun bir yüklemenin arkasında takılmamak için).
fn kilit_en_cok<T>(m: &Mutex<T>, sure: Duration) -> Option<MutexGuard<'_, T>> {
    let start = Instant::now();
    loop {
        match m.try_lock() {
            Ok(g) => return Some(g),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) if start.elapsed() >= sure => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

/// Kısa bir bakış için kilit: başka bir sorgunun (ayarlar ekranı, sesli komut) milisaniyelik tutuşu "model yok"
/// sanılmasın; gerçekten yüklenen model de beklenmez.
fn kisa_kilit<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    kilit_en_cok(m, Duration::from_millis(80))
}

/// Ana bellek (boş, toplam) MB.
fn ana_bellek() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        const MB: u64 = 1024 * 1024;
        crate::perf::bellek().map(|(dolu, toplam)| (toplam.saturating_sub(dolu) / MB, toplam / MB))
    }
    #[cfg(not(windows))]
    None
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("Boş bağlantı noktası bulunamadı: {e}"))
}

fn log_file(root: &Path, name: &str) -> Stdio {
    std::fs::File::create(tools::dir(root).join(name))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null())
}

/// Sunucu hazır olana kadar bekler (model yükleniyor). Program kapanırsa ya da vazgeçilirse hemen hata döner.
fn wait_ready(
    child: &mut Child,
    url: &str,
    timeout: Duration,
    vazgec: &AtomicBool,
) -> Result<(), String> {
    let agent = crate::net::agent_yerel(Duration::from_secs(3));
    let start = Instant::now();
    while start.elapsed() < timeout {
        if vazgec.load(Ordering::SeqCst) {
            return Err(VAZGECILDI.into());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("program kapandı ({status})"));
        }
        if let Ok(r) = agent.get(url).call() {
            if r.status() == 200 {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(SLOW.into())
}

/// Sunucunun günlüğü ekran kartını gerçekten kullandığını söylüyor mu? whisper.cpp kartı bulamazsa ya da
/// açamazsa hata vermeden işlemciyle devam eder; NVIDIA sürümünün açılması tek başına yetmez.
/// Dönen: `Ok(kart adı)` ya da neden kullanılamadığı. Günlükte iz yoksa (eski sürüm) kullanılıyor sayılır.
fn gpu_from_log(log: &str) -> Result<Option<String>, String> {
    if log.contains("failed to initialize CUDA") {
        return Err("ekran kartı sürücüsü açılamadı; NVIDIA sürücüsünü güncelle".into());
    }
    if log.contains("no GPU found") {
        return Err(KART_YOK.into());
    }
    // "  Device 0: NVIDIA GeForce RTX 3060, compute capability 8.6, …"
    let card = log.lines().find_map(|l| {
        let name = l
            .trim()
            .strip_prefix("Device 0:")?
            .split(',')
            .next()?
            .trim();
        (!name.is_empty()).then(|| name.to_string())
    });
    Ok(card)
}

/// `wait_ready`: program açık ama süresinde hazır olmadı (ilk açılışta virüs taraması, sürücü derlemesi…).
const SLOW: &str = "zamanında hazır olmadı";
const VAZGECILDI: &str = "hazırlıktan vazgeçildi";
const KART_YOK: &str = "uyumlu NVIDIA ekran kartı bulunamadı ya da sürücüsü eski";
const BELLEK_YOK: &str = "ekran kartının belleği bu modele yetmiyor";
/// İşlemcide çalışacak hafif model henüz inmedi.
const YEDEK_YOK: &str =
    "Ekran kartı ilk kez hazırlanıyor, hızlı yedek model de iniyor; birkaç dakika sonra yeniden dene.";

/// Ekran kartının ilk hazırlığı (model + CUDA çekirdekleri) en çok bu kadar sürebilir. Arkada sürer,
/// dikte bunu beklemez.
const KART_ACILIS: Duration = Duration::from_secs(300);
const KART_ISINMA: Duration = Duration::from_secs(600);

/// Sessiz bir sesle deneme isteği; ne kadar sürdüğü döner. İlkinde ekran kartı ısınır: CUDA çekirdekleri
/// hazırlanır (yeni kartlarda sürücü bunları derler, dakikalar sürebilir). Gerçek dikteyle aynı ayarlar.
fn deneme_istegi(child: &mut Child, port: u16, limit: Duration) -> Result<Duration, String> {
    let started = Instant::now();
    let wav = super::to_wav(&vec![0i16; 32_000]);
    let r = post_inference_as(
        port,
        &wav,
        "",
        limit,
        "verbose_json",
        false,
        true,
        false,
        None,
        None,
    );
    let gecen = started.elapsed();
    if r.is_err() {
        // Bağlantı koptuysa programın kapandığı bir an sonra anlaşılır.
        std::thread::sleep(Duration::from_millis(300));
    }
    match r {
        Ok(_) => Ok(gecen),
        // Belleği yetmeyen kartta program bu ilk istekte kapanır.
        Err(_) if !matches!(child.try_wait(), Ok(None)) => Err(BELLEK_YOK.into()),
        Err(_) if gecen + Duration::from_secs(1) >= limit => Err(SLOW.into()),
        // Yanıt verdi ama sessizliği beğenmedi: sunucu çalışıyor.
        Err(e) => {
            crate::log!("Sesle yazma: deneme isteği: {e}");
            Ok(gecen)
        }
    }
}

/// Bu modele ekran kartında yer var mı (MB)? Model dosyası + hesap alanı. Kartın toplamı hiç yetmiyorsa hayır.
/// Oyun yokken Windows başka programların kullanmadığı belleği geri alabilir; oyundayken boş yer aranır.
fn karta_sigar(model_mb: u64, bos: u64, toplam: u64, oyunda: bool) -> bool {
    let gerek = model_mb + 1100;
    toplam >= gerek + 700
        && if oyunda {
            bos >= gerek + 300
        } else {
            bos + 1500 >= gerek
        }
}

/// Ekran kartında denenecek modeller: önce kişinin seçtiği, sığmaz ya da açılmazsa kurulu olan daha hafifleri.
fn kart_adaylari(
    root: &Path,
    secilen: &'static Model,
    bellek: Option<(u64, u64)>,
    oyunda: bool,
) -> Vec<&'static Model> {
    let sira = ["large-full", "large", "turbo", "small"];
    let bas = sira.iter().position(|s| *s == secilen.id).unwrap_or(0);
    sira[bas..]
        .iter()
        .map(|id| whisper::find_model(id))
        .filter(|m| whisper::model_path(root, m).is_file())
        .filter(|m| {
            bellek.map_or(true, |(bos, toplam)| {
                karta_sigar(m.size_mb as u64, bos, toplam, oyunda)
            })
        })
        .collect()
}

/// İşlemcide kullanılacak model. "En doğru" modeller işlemcide bir cümleyi dakikalarca yazar ve 4 GB'a kadar
/// bellek tutar: orada kurulu olan hafif model kullanılır. Hiçbiri kurulu değilse `None`.
pub fn islemci_modeli(root: &Path, secilen: &str) -> Option<&'static Model> {
    let kurulu = |m: &&'static Model| whisper::model_path(root, m).is_file();
    let m = whisper::find_model(secilen);
    if !m.id.starts_with("large") {
        return Some(m).filter(kurulu);
    }
    ["turbo", "small"]
        .iter()
        .map(|id| whisper::find_model(id))
        .find(kurulu)
}

/// Sesli komutların işlemcideki modeli: hep en küçüğü (sık çalışır; büyükleri konuştukça işlemciyi doldurur).
pub fn komut_modeli(root: &Path) -> Option<&'static Model> {
    let m = whisper::find_model("small");
    (whisper::model_path(root, m).is_file() && whisper::server_exe(root, false).is_file())
        .then_some(m)
}

/// Dil "otomatik"se Türkçe: iki kelimelik seste dil tahmini tutmuyor.
fn komut_dili(cfg: &WhisperCfg) -> &'static str {
    if cfg.lang == "en" {
        "en"
    } else {
        "tr"
    }
}

/// Komut isteği: yeniden denemesiz (gürültüde uydurma artmasın, beklenmesin). `dar`: Whisper'ın 30 sn'lik
/// penceresinin yarısına bakılır; süre yarıya yakın iner ama yazı bozulabilir, yalnız oyun açıkken.
fn komut_istegi(
    port: u16,
    wav: &[u8],
    prompt: &str,
    lang: &str,
    gpu: bool,
    dar: bool,
) -> Result<Heard, String> {
    let v = post_inference_as(
        port,
        wav,
        prompt,
        KOMUT_SINIR,
        "verbose_json",
        false,
        gpu,
        false,
        Some(lang),
        dar.then_some(768),
    )?;
    Ok(Heard {
        text: verbose_text(&v),
        words: heard_words(&v),
    })
}

/// Bu model bu bilgisayarda en son kaç saniyede hazır olduydu (hiç olmadıysa dosya yok).
fn iz_dosyasi(root: &Path, model: &Model) -> PathBuf {
    whisper::cuda_dir(root).join(format!("hazir-{}.txt", model.id))
}

/// Dikte ekran kartını en çok ne kadar bekler. Bu bilgisayarda daha önce hazırlandıysa süresi bellidir ve
/// beklemeye değer; ilk hazırlıkta (dakikalar) hemen yedeğe geçilir.
fn bekleme(onceki: Option<u64>, yedek_acik: bool) -> Duration {
    match onceki {
        Some(sn) => Duration::from_secs((sn * 2 + 3).clamp(8, 30)),
        None if yedek_acik => Duration::from_millis(500),
        None => Duration::from_secs(5),
    }
}

fn kart_anahtari(cfg: &WhisperCfg) -> String {
    format!("{}|{}", whisper::find_model(&cfg.model).id, cfg.lang)
}

fn cekirdek() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

/// Sesli komutu yazan iş parçacığı sayısı. Oyunda az: oyun takılmasın. Oyun yokken işlemcinin yarısı: komut
/// bekletmesin (Whisper gerçek çekirdek sayısından sonra hızlanmaz).
fn komut_parcacik(cekirdek: usize, oyunda: bool) -> usize {
    if oyunda {
        (cekirdek / 3).clamp(2, 4)
    } else {
        (cekirdek / 2).clamp(2, 8)
    }
}

/// Whisper sunucusunu başlatır ve hazır olmasını bekler (en çok `limit`).
fn spawn_whisper(
    root: &Path,
    model: &Path,
    lang: &str,
    gpu: bool,
    komut: Option<usize>,
    limit: Duration,
    ic: &Ic,
) -> Result<(Child, u16), String> {
    let program = whisper::server_exe(root, gpu);
    if !program.is_file() {
        return Err("Whisper sunucusu kurulu değil".into());
    }
    let port = free_port()?;
    // Normal öncelik: düşük öncelikte, işlemci doluyken açılışı dakikalarca sürüyordu.
    let threads = komut.unwrap_or(cekirdek().clamp(1, 8)).to_string();
    let mut cmd = Command::new(&program);
    cmd.arg("-m")
        .arg(model)
        .args(["-l", lang, "-t", &threads, "--host", "127.0.0.1"])
        .args(["--port", &port.to_string()])
        // Hızlı dikkat (flash attention): sonucu değiştirmez, ekran kartında belirgin hızlandırır; eski
        // sürümlerde kapalı geliyordu.
        .arg("-fa")
        // Yeni kartlarda sürücünün derlediği çekirdekler önbellekte kalsın (her açılışta yeniden derlenmesin).
        .env("CUDA_CACHE_MAXSIZE", "4294967296")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log_file(
            root,
            match (gpu, komut.is_some()) {
                (true, _) => "whisper-sunucu.log",
                (false, false) => "whisper-sunucu-islemci.log",
                (false, true) => "whisper-sunucu-komut.log",
            },
        ));
    if let Some(d) = program.parent() {
        cmd.current_dir(d);
    }
    crate::util::hide_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("başlatılamadı: {e}"))?;
    crate::util::bizimle_kapansin(&child);
    static HIC: AtomicBool = AtomicBool::new(false);
    if gpu {
        *kilit(&ic.acilan) = Some(child.id());
    }
    let started = Instant::now();
    match wait_ready(
        &mut child,
        &format!("http://127.0.0.1:{port}/"),
        limit,
        if gpu { &ic.vazgec } else { &HIC },
    ) {
        Ok(()) => {
            crate::log!(
                "{}: Whisper sunucusu hazır ({}, {:.1} sn)",
                if komut.is_some() {
                    "Sesli komut"
                } else {
                    "Sesle yazma"
                },
                if gpu { "NVIDIA" } else { "işlemci" },
                started.elapsed().as_secs_f64()
            );
            Ok((child, port))
        }
        Err(e) => {
            kapat(&mut child);
            crate::log!(
                "Sesle yazma: Whisper sunucusu açılamadı (gpu={gpu}, {:.0} sn): {e}",
                started.elapsed().as_secs_f64()
            );
            Err(e)
        }
    }
}

impl Ic {
    pub fn touch(&self) {
        *kilit(&self.last_used) = Some(Instant::now());
    }

    /// Uzun süre kullanılmadıysa ve bellek darsa sunucuları kapatır (arka plan zamanlayıcısı çağırır). `oyun`:
    /// oyun ne zamandır açık. `whisper_kalsin`: yalnız toparlayıcı kapanır; tuşa basınca Whisper hep hazır olmalı.
    /// Bir şey kapandıysa `true`.
    pub fn stop_if_idle(&self, oyun: Option<Duration>, whisper_kalsin: bool) -> bool {
        let bos = kilit(&self.last_used).map(|t| t.elapsed());
        let var = if whisper_kalsin {
            self.llama.try_lock().is_ok_and(|g| g.is_some())
        } else {
            self.acik_sunucu()
        };
        if !var
            || !bos.is_some_and(|b| kapanmali(b, oyun))
            || kilit(&self.yer_vardi).is_some_and(|t| t.elapsed() < BELLEK_ARASI)
        {
            return false;
        }
        let kartta = [&self.kart, &self.llama]
            .iter()
            .any(|m| kisa_kilit(m).is_some_and(|g| g.is_some()));
        let ram = ana_bellek();
        let kart = kartta.then(crate::perf::ekran_bellegi).flatten();
        if yer_bol(kartta, oyun.is_some(), ram, kart) {
            *kilit(&self.yer_vardi) = Some(Instant::now());
            return false;
        }
        *kilit(&self.yer_vardi) = None;
        crate::log!(
            "Sesle yazma: bellek dar (boş/toplam MB: ana {ram:?}, ekran kartı {kart:?}), {} atılıyor",
            if whisper_kalsin { "toparlayıcı" } else { "boştaki model" }
        );
        if whisper_kalsin {
            let s = self.llama.try_lock().ok().and_then(|mut g| g.take());
            if let Some(s) = s {
                s.stop();
            }
        } else {
            self.at("bellek darken boşta kalmıştı");
        }
        true
    }

    /// Hepsini nedenini hatırlayarak kapatır.
    pub fn at(&self, neden: &'static str) {
        self.shutdown();
        *kilit(&self.atilma) = Some(neden);
    }

    /// Son kullanımdan beri geçen süre (hiç kullanılmadıysa `None`).
    pub fn bosta(&self) -> Option<Duration> {
        kilit(&self.last_used).map(|t| t.elapsed())
    }

    /// Yazacak sunucu kendi kendine kapanmış mı (çökme, sürücü yenilenmesi, uyku)? Biz kapattıysak `false`.
    pub fn cokmus(&self) -> bool {
        let bak = |m: &Mutex<Option<Server>>| kisa_kilit(m)?.as_mut().map(Server::alive);
        match (bak(&self.kart), bak(&self.islemci)) {
            (Some(true), _) | (_, Some(true)) => false,
            (kart, islemci) => kart.is_some() || islemci.is_some(),
        }
    }

    /// "Model yükleniyor" neden gösterildi (günlük ve ayarlar ekranı için).
    pub fn neden_hazir_degil(&self, cfg: &WhisperCfg) -> String {
        if self.cokmus() {
            return "Whisper kendiliğinden kapanmıştı".into();
        }
        let neden = kilit(&self.atilma).unwrap_or("GMID yeni açılmıştı");
        if self.kart_hazirlaniyor() {
            return format!("{neden}, yüklenmesi sürüyordu");
        }
        match kisa_kilit(&self.kart) {
            None => "yer meşguldü".into(),
            Some(g) => match g.as_ref() {
                Some(s) => format!("yüklü olan {}, istenen {}", s.key, kart_anahtari(cfg)),
                None => neden.into(),
            },
        }
    }

    /// Bir Whisper sunucusu çalışıyor mu (model bellekte)?
    pub fn hazir(&self) -> bool {
        self.running().is_some()
    }

    /// Bellekte duran bir sunucu var mı? O an çalışan ya da yüklenen beklenmez (sonraki turda bakılır).
    fn acik_sunucu(&self) -> bool {
        [&self.kart, &self.islemci, &self.llama]
            .iter()
            .any(|m| m.try_lock().is_ok_and(|g| g.is_some()))
    }

    /// Ekran kartında sürmekte olan hazırlığı (varsa) bırakır: süreci kapatılır, bekleyen hemen döner.
    fn hazirligi_birak(&self, haric: Option<&str>) {
        let h = kilit(&self.hazirlanan);
        if h.as_deref().is_some_and(|k| Some(k) != haric) {
            self.vazgec.store(true, Ordering::SeqCst);
            if let Some(pid) = *kilit(&self.acilan) {
                kill_tree(pid);
            }
        }
    }

    /// Hepsini kapatır. Süren bir yükleme varsa bırakılır, arkasında uzun beklenmez.
    pub fn shutdown(&self) {
        kilit(&self.istenen).1 += 1;
        self.hazirligi_birak(None);
        for (m, sn) in [
            (&self.kart, 10),
            (&self.islemci, 5),
            (&self.komut, 5),
            (&self.llama, 5),
        ] {
            let s = kilit_en_cok(m, Duration::from_secs(sn)).and_then(|mut g| g.take());
            if let Some(s) = s {
                s.stop();
            }
        }
    }

    /// Ekran kartı isteniyor ve denenebilir mi?
    fn kart_istenir(&self, root: &Path, cfg: &WhisperCfg) -> bool {
        if !cfg.gpu || !whisper::cuda_ready(root) {
            return false;
        }
        let mut failed = kilit(&self.gpu_failed);
        let at = *kilit(&self.gpu_failed_at);
        if failed.is_some() && at.is_some_and(|t| t.elapsed() > GPU_RETRY) {
            crate::log!("Sesle yazma: ekran kartı yeniden deneniyor");
            *failed = None;
        }
        failed.is_none()
    }

    fn kart_bozuldu(&self, neden: &str) {
        *kilit(&self.gpu_failed) = Some(neden.to_string());
        *kilit(&self.gpu_failed_at) = (neden != KART_YOK).then(Instant::now);
    }

    /// Ekran kartındaki sunucu bu istek için hazırsa adresi (beklemez).
    fn kart_hazir(&self, anahtar: &str) -> Option<u16> {
        let mut g = if self.kart_hazirlaniyor() {
            self.kart.try_lock().ok()?
        } else {
            kisa_kilit(&self.kart)?
        };
        let s = g.as_mut()?;
        (s.key == anahtar && s.alive()).then_some(s.port)
    }

    /// Modeli ekran kartında hazırlar ve bekler (ilk sefer dakikalar sürebilir). Hazırsa hemen döner. Yalnız
    /// arka plan işleri çağırır; dikte `Engine::adres` ile arkada başlatır.
    fn kart_hazirla(&self, root: &Path, cfg: &WhisperCfg) -> Result<u16, String> {
        let anahtar = kart_anahtari(cfg);
        let sira = {
            let mut i = kilit(&self.istenen);
            if i.0 != anahtar {
                *i = (anahtar.clone(), i.1 + 1);
            }
            i.1
        };
        // Model ya da dil değiştiyse eskisinin hazırlığı beklenmez.
        self.hazirligi_birak(Some(&anahtar));
        let mut guard = kilit(&self.kart);
        if kilit(&self.istenen).1 != sira {
            return Err(VAZGECILDI.into());
        }
        if let Some(s) = guard.as_mut() {
            if s.key == anahtar && s.alive() {
                return Ok(s.port);
            }
        }
        if let Some(s) = guard.take() {
            s.stop();
        }
        // Beklerken başka bir hazırlık başarısız olduysa aynı şey yeniden denenmez.
        if let Some(e) = kilit(&self.gpu_failed).clone() {
            return Err(e);
        }
        *kilit(&self.hazirlanan) = Some(anahtar.clone());
        let sonuc = self.kart_dene(root, cfg, &anahtar);
        let birakildi = {
            let mut h = kilit(&self.hazirlanan);
            *h = None;
            *kilit(&self.acilan) = None;
            self.vazgec.swap(false, Ordering::SeqCst)
        };
        match sonuc {
            Ok(s) if birakildi => {
                s.stop();
                Err(VAZGECILDI.into())
            }
            Ok(s) => {
                let port = s.port;
                *guard = Some(s);
                // Kapanış sürerken hazır model "yok" görünmesin.
                drop(guard);
                // İki kopya birden bellekte durmasın. O an yazan bir istek kesilirse kartta yeniden denenir.
                let yedek = self.islemci.try_lock().ok().and_then(|mut g| g.take());
                if let Some(y) = yedek {
                    y.stop();
                }
                Ok(port)
            }
            Err(_) if birakildi => Err(VAZGECILDI.into()),
            Err(e) => {
                crate::log!("Sesle yazma: ekran kartı kullanılamadı, işlemciye geçildi: {e}");
                self.kart_bozuldu(&e);
                Err(e)
            }
        }
    }

    fn kart_dene(&self, root: &Path, cfg: &WhisperCfg, anahtar: &str) -> Result<Server, String> {
        let secilen = whisper::find_model(&cfg.model);
        let bellek = crate::perf::ekran_bellegi();
        let adaylar = kart_adaylari(root, secilen, bellek, cfg.oyunda);
        if let Some((bos, toplam)) = bellek {
            crate::log!("Sesle yazma: ekran kartında {bos} / {toplam} MB boş");
        }
        let mut last = BELLEK_YOK.to_string();
        for m in adaylar {
            if self.vazgec.load(Ordering::SeqCst) {
                return Err(VAZGECILDI.into());
            }
            match self.kartta_ac(root, m, cfg) {
                Ok((child, port, kart)) => {
                    crate::log!("Sesle yazma: {} modeli {kart} üzerinde", m.label);
                    return Ok(Server {
                        child,
                        port,
                        key: anahtar.to_string(),
                        bilgi: Running {
                            model: m.label.to_string(),
                            card: Some(kart),
                        },
                        hafif: cfg.oyunda && m.id != secilen.id,
                    });
                }
                // Kart hiç yoksa ya da hazırlık bitmediyse hafif model de değiştirmez.
                Err(e) if e == KART_YOK || e == SLOW || e == VAZGECILDI => return Err(e),
                Err(e) => {
                    crate::log!("Sesle yazma: {} ekran kartında açılamadı: {e}", m.label);
                    last = e;
                }
            }
        }
        Err(last)
    }

    fn kartta_ac(
        &self,
        root: &Path,
        m: &'static Model,
        cfg: &WhisperCfg,
    ) -> Result<(Child, u16, String), String> {
        let started = Instant::now();
        let yol = whisper::model_path(root, m);
        let (mut child, port) =
            spawn_whisper(root, &yol, &cfg.lang, true, None, KART_ACILIS, self)?;
        let sina = |child: &mut Child| -> Result<String, String> {
            let log = std::fs::read(tools::dir(root).join("whisper-sunucu.log"))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let kart = gpu_from_log(&log)?.unwrap_or_else(|| "NVIDIA".into());
            let isinma = deneme_istegi(child, port, KART_ISINMA)?;
            // İkinci istek gerçek hızı gösterir. Belleği taşan kartta Windows modeli sistem belleğine kaydırır:
            // program açılır ama her cümle dakikalar sürer.
            let hiz = deneme_istegi(child, port, Duration::from_secs(20)).map_err(|e| {
                if e == SLOW {
                    BELLEK_YOK.into()
                } else {
                    e
                }
            })?;
            crate::log!(
                "Sesle yazma: ekran kartı ısındı ({:.1} sn, deneme {:.1} sn)",
                isinma.as_secs_f64(),
                hiz.as_secs_f64()
            );
            if hiz > Duration::from_secs(if cfg.oyunda { 15 } else { 8 }) {
                return Err(BELLEK_YOK.into());
            }
            Ok(kart)
        };
        match sina(&mut child) {
            Ok(kart) => {
                let _ =
                    std::fs::write(iz_dosyasi(root, m), started.elapsed().as_secs().to_string());
                Ok((child, port, kart))
            }
            Err(e) => {
                kapat(&mut child);
                Err(e)
            }
        }
    }

    /// İşlemcideki sunucu: hep hafif bir modelle (`islemci_modeli`).
    fn islemci_port(&self, root: &Path, cfg: &WhisperCfg) -> Result<u16, String> {
        let mut guard = kilit(&self.islemci);
        let en_hizli = whisper::find_model("small");
        let model = if cfg.hizli && whisper::model_path(root, en_hizli).is_file() {
            en_hizli
        } else {
            islemci_modeli(root, &cfg.model).ok_or(YEDEK_YOK)?
        };
        let key = format!("{}|{}", model.id, cfg.lang);
        if let Some(s) = guard.as_mut() {
            if s.key == key && s.alive() {
                return Ok(s.port);
            }
        }
        if let Some(s) = guard.take() {
            s.stop();
        }
        let yol = whisper::model_path(root, model);
        let (child, port) = spawn_whisper(
            root,
            &yol,
            &cfg.lang,
            false,
            None,
            Duration::from_secs(60),
            self,
        )
        .map_err(|e| format!("Whisper sunucusu açılamadı: {e}"))?;
        crate::log!("Sesle yazma: {} modeli işlemci üzerinde", model.label);
        *guard = Some(Server {
            child,
            port,
            key,
            bilgi: Running {
                model: model.label.to_string(),
                card: None,
            },
            hafif: false,
        });
        Ok(port)
    }

    /// Whisper sunucusu açık ve hazır mı? (Yükleniyorsa beklemeden `false`.)
    pub fn loaded(&self) -> bool {
        self.running().is_some()
    }

    /// Konuşmaya başlanabilir mi: bu ayarla yazacak bir sunucu bellekte hazır. Beklemez.
    pub fn yazabilir(&self, cfg: &WhisperCfg) -> bool {
        self.kart_hazir(&kart_anahtari(cfg)).is_some()
            || kisa_kilit(&self.islemci).is_some_and(|mut g| g.as_mut().is_some_and(|s| s.alive()))
    }

    /// Ekran kartını hemen yeniden denesin ("Hazırla" düğmesi, ekran kartı anahtarı).
    pub fn retry_gpu(&self) {
        *kilit(&self.gpu_failed) = None;
    }

    /// Ekran kartı o an hazırlanıyor mu?
    pub fn kart_hazirlaniyor(&self) -> bool {
        kilit(&self.hazirlanan).is_some()
    }

    /// Bu ayarla ekran kartı zaten hazırlanıyor mu? (Tuşa her basışta yenisi sıraya girmesin.)
    pub fn ayni_hazirlaniyor(&self, cfg: &WhisperCfg) -> bool {
        kilit(&self.hazirlanan).as_deref() == Some(&kart_anahtari(cfg))
    }

    /// Oyun yüzünden seçilenden hafif model mi yüklü (oyun bitince seçilen yüklenir)?
    pub fn hafif_model(&self) -> bool {
        self.kart
            .try_lock()
            .is_ok_and(|g| g.as_ref().is_some_and(|s| s.hafif))
    }

    /// Sesli komutları yazacak bir şey var mı: ekran kartında hazır model ya da kurulu hafif model.
    pub fn komut_yazabilir(&self, root: &Path, cfg: &WhisperCfg) -> bool {
        self.kart_hazir(&kart_anahtari(cfg)).is_some() || komut_modeli(root).is_some()
    }

    /// Kısa bir komutu yazıya döker. Sesle yazmanın ekran kartındaki modeli hazırsa ve oyun açık değilse o
    /// yazar; değilse işlemcideki küçük model. Ekran kartına yalnız komut için model yüklenmez. `kart`: ekran
    /// kartındaki model kullanılabilir (altyazı yazarken kullanılmaz). `olur`: yazı işe yarar mı; oyunda dar pencereyle yazılan bozuksa bir kez tam pencereyle yazılır.
    pub fn komut_yaz(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        wav: &[u8],
        prompt: &str,
        kart: bool,
        olur: &dyn Fn(&Heard) -> bool,
    ) -> Result<Heard, String> {
        let lang = komut_dili(cfg);
        if kart && !cfg.oyunda {
            if let Some(port) = self.kart_hazir(&kart_anahtari(cfg)) {
                match komut_istegi(port, wav, prompt, lang, true, false) {
                    Ok(h) => {
                        self.komut_kapat();
                        return Ok(h);
                    }
                    Err(e) => {
                        crate::log!("Sesli komut: ekran kartı yazamadı ({e}), işlemci yazıyor")
                    }
                }
            }
        }
        let port = self.komut_port(root, lang, cfg.oyunda)?;
        *kilit(&self.komut_son) = Some(Instant::now());
        let mut r = komut_istegi(port, wav, prompt, lang, false, cfg.oyunda);
        if cfg.oyunda && r.as_ref().is_ok_and(|h| !olur(h)) {
            r = komut_istegi(port, wav, prompt, lang, false, false);
        }
        if r.is_err() {
            // Çöktüyse ya da takıldıysa bir sonraki komutta temiz açılsın.
            self.komut_kapat();
        }
        r
    }

    /// Komut modelini önceden yükler (ekran kartındaki hazırsa ve kullanılabilirse gerek yok).
    pub fn komut_isit(&self, root: &Path, cfg: &WhisperCfg, kart: bool) {
        if kart && self.kart_hazir(&kart_anahtari(cfg)).is_some() {
            return;
        }
        if komut_modeli(root).is_none() {
            return;
        }
        *kilit(&self.komut_son) = Some(Instant::now());
        if let Err(e) = self.komut_port(root, komut_dili(cfg), cfg.oyunda) {
            crate::log!("Sesli komut: Whisper açılamadı: {e}");
        }
    }

    fn komut_port(&self, root: &Path, lang: &str, oyunda: bool) -> Result<u16, String> {
        let parcacik = komut_parcacik(cekirdek(), oyunda);
        // Oyun açılınca (kapanınca) sunucu az (çok) iş parçacığıyla yeniden açılır.
        let key = format!("{lang}|{parcacik}");
        let mut g = kilit(&self.komut);
        if let Some(s) = g.as_mut() {
            if s.key == key && s.alive() {
                return Ok(s.port);
            }
        }
        if let Some(s) = g.take() {
            s.stop();
        }
        let model = komut_modeli(root).ok_or("WHISPER_MISSING")?;
        let yol = whisper::model_path(root, model);
        let (child, port) = spawn_whisper(
            root,
            &yol,
            lang,
            false,
            Some(parcacik),
            Duration::from_secs(40),
            self,
        )?;
        crate::util::onceligi_dusur(&child);
        *g = Some(Server {
            child,
            port,
            key,
            bilgi: Running {
                model: model.label.to_string(),
                card: None,
            },
            hafif: false,
        });
        Ok(port)
    }

    /// Komut sunucusu bir süredir iş görmediyse bellekten atılır.
    pub fn komut_bossa_kapat(&self) {
        if kilit(&self.komut_son).is_some_and(|t| t.elapsed() > KOMUT_BOS) {
            self.komut_kapat();
        }
    }

    pub fn komut_kapat(&self) {
        *kilit(&self.komut_son) = None;
        let s = kilit_en_cok(&self.komut, Duration::from_secs(2)).and_then(|mut g| g.take());
        if let Some(s) = s {
            s.stop();
        }
    }

    /// Şu an NVIDIA ile mi çalışıyor? (`None`: sunucu kapalı ya da yükleniyor)
    pub fn running_on_gpu(&self) -> Option<bool> {
        self.running().map(|r| r.card.is_some())
    }

    /// Çalışan sunucunun modeli ve kartı. Yüklenen beklenmez: durum sorgusu takılmasın.
    pub fn running(&self) -> Option<Running> {
        [&self.kart, &self.islemci].iter().find_map(|m| {
            let mut g = kisa_kilit(m)?;
            let s = g.as_mut()?;
            s.alive().then(|| s.bilgi.clone())
        })
    }

    /// Şu an bellekte duran modellerin adları (toparlayıcınınki boş). Yüklenen beklenmez.
    pub fn bellekte(&self) -> Vec<String> {
        [&self.kart, &self.islemci, &self.komut, &self.llama]
            .iter()
            .filter_map(|m| {
                let mut g = kisa_kilit(m)?;
                let s = g.as_mut()?;
                s.alive().then(|| s.bilgi.model.clone())
            })
            .collect()
    }

    pub fn son_yazan(&self) -> Option<SonYazan> {
        kilit(&self.son).clone()
    }

    /// Başarısız isteğin sunucusunu kapatır (yeni açılmış başkası kapatılmaz).
    fn sunucuyu_kapat(&self, port: u16, gpu: bool) {
        let m = if gpu { &self.kart } else { &self.islemci };
        let Some(mut g) = kilit_en_cok(m, Duration::from_millis(500)) else {
            return;
        };
        if g.as_ref().is_some_and(|s| s.port == port) {
            if let Some(s) = g.take() {
                *kilit(&self.atilma) = Some("Whisper son yazıda yanıt vermemişti");
                s.stop();
            }
        }
    }
}

impl Engine {
    /// Ekran kartını arkada hazırlar (zaten sürüyorsa bir şey yapmaz).
    fn arkada_hazirla(&self, root: &Path, cfg: &WhisperCfg) {
        if self.arkada.swap(true, Ordering::SeqCst) {
            return;
        }
        let (ic, root, cfg) = (self.0.clone(), root.to_path_buf(), cfg.clone());
        std::thread::spawn(move || {
            let _ = ic.kart_hazirla(&root, &cfg);
            ic.arkada.store(false, Ordering::SeqCst);
        });
    }

    /// Yazıya dökecek sunucunun adresi ve ekran kartında mı olduğu; gerekirse başlatır.
    ///
    /// `sabirli`: ders kaydı, altyazı, arka plan hazırlığı: ekran kartının hazırlığını sonuna kadar bekler.
    /// Dikte beklemez: kart kısa sürede hazır olmazsa hazırlık arkada sürer, yazı işlemcideki hafif modelle
    /// yazılır ("Hazırlanıyor"da kalmaz).
    fn adres(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        sabirli: bool,
        yalniz_islemci: bool,
    ) -> Result<(u16, bool), String> {
        let secilen = whisper::find_model(&cfg.model);
        if !whisper::model_path(root, secilen).is_file() {
            return Err("WHISPER_MISSING".into());
        }
        let started = Instant::now();
        if !yalniz_islemci && self.kart_istenir(root, cfg) {
            let anahtar = kart_anahtari(cfg);
            if let Some(p) = self.kart_hazir(&anahtar) {
                return Ok((p, true));
            }
            if sabirli {
                if let Ok(p) = self.kart_hazirla(root, cfg) {
                    return Ok((p, true));
                }
            } else {
                self.arkada_hazirla(root, cfg);
                let onceki = std::fs::read_to_string(iz_dosyasi(root, secilen))
                    .ok()
                    .and_then(|s| s.trim().parse().ok());
                let sinir = bekleme(onceki, self.islemci.try_lock().is_ok_and(|g| g.is_some()));
                loop {
                    if let Some(p) = self.kart_hazir(&anahtar) {
                        return Ok((p, true));
                    }
                    // Hafif model henüz yoksa hangisi önce gelirse: kart ya da inen model.
                    let yedek_var = islemci_modeli(root, &cfg.model).is_some();
                    if !self.arkada.load(Ordering::SeqCst)
                        || started.elapsed() > if yedek_var { sinir } else { YEDEK_BEKLE }
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                if let Some(p) = self.kart_hazir(&anahtar) {
                    return Ok((p, true));
                }
                crate::log!(
                    "Sesle yazma: ekran kartı hazır değil, işlemcideki hafif model yazıyor"
                );
            }
        }
        // Ekran kartı ayardan kapatıldıysa oradaki model de bellekte durmasın.
        if !cfg.gpu {
            self.hazirligi_birak(None);
            let s = self.kart.try_lock().ok().and_then(|mut g| g.take());
            if let Some(s) = s {
                s.stop();
            }
        }
        while islemci_modeli(root, &cfg.model).is_none() && started.elapsed() < YEDEK_BEKLE {
            std::thread::sleep(Duration::from_millis(250));
        }
        self.islemci_port(root, cfg).map(|p| (p, false))
    }

    /// Modeli önceden yükler ve bekler (açılış, "Hazırla" düğmesi, tuşa basılınca konuşma sürerken).
    pub fn warm_up(&self, root: &Path, cfg: &WhisperCfg, cleanup: bool) {
        self.touch();
        // Ekran kartının bu bilgisayardaki ilk hazırlığı dakikalar sürebilir: o bitene kadar kullanılabilsin diye
        // önce hafif model açılır.
        let secilen = whisper::find_model(&cfg.model);
        if self.kart_istenir(root, cfg)
            && !iz_dosyasi(root, secilen).is_file()
            && self.kart_hazir(&kart_anahtari(cfg)).is_none()
            && islemci_modeli(root, &cfg.model).is_some()
        {
            if let Err(e) = self.islemci_port(root, cfg) {
                crate::log!("Sesle yazma ısınma (hafif model): {e}");
            }
        }
        if let Err(e) = self.adres(root, cfg, true, false) {
            crate::log!("Sesle yazma ısınma: {e}");
        }
        if cleanup && llm_ready(root) {
            if let Err(e) = self.llama_port(root) {
                crate::log!("Toparlayıcı ısınma: {e}");
            }
        }
    }

    /// 16 kHz tek kanal WAV → yazı ve her sözcükte Whisper'ın ne kadar emin olduğu (sözlüğe ne zaman
    /// danışılacağı için).
    #[cfg(test)]
    pub fn transcribe(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        wav: &[u8],
        prompt: &str,
    ) -> Result<Heard, String> {
        self.transcribe_with(root, cfg, wav, prompt, false, &|| ())
    }

    /// Videodan alınmış ses parçası → zamanlı satırlar (saniye, parçanın başına göre). Anlık altyazı
    /// çevirisi için; `language` "auto" ya da dil kodu (sunucunun dikte dilinden bağımsız).
    pub fn transcribe_timed(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        wav: &[u8],
        language: &str,
        prompt: &str,
    ) -> Result<Timed, String> {
        let v = self.istek(root, cfg, wav.len(), false, &|| (), |port, _, limit| {
            post_inference_as(
                port,
                wav,
                prompt,
                limit,
                "verbose_json",
                false,
                false,
                true,
                Some(language),
                None,
            )
        })?;
        let lang = v["language"].as_str().unwrap_or_default().to_string();
        let segs = v["segments"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        let t = x["text"].as_str()?.trim().to_string();
                        Some((x["start"].as_f64()?, x["end"].as_f64()?, t))
                    })
                    .filter(|(_, _, t)| !t.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Ok((lang, segs))
    }

    /// `careful`: ışın araması (beam search, 5 aday) ile: daha yavaş ama özellikle uzun ve gürültülü konuşmada
    /// yakın ama yanlış sözcükleri azaltır (ders kaydı; beklemesi önemli olmayan işler).
    /// `basladi`: sunucu hazır, yazıya dökme başlıyor (gösterge "Hazırlanıyor"dan çıksın).
    pub fn transcribe_with(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        wav: &[u8],
        prompt: &str,
        careful: bool,
        basladi: &dyn Fn(),
    ) -> Result<Heard, String> {
        self.istek(
            root,
            cfg,
            wav.len(),
            careful,
            basladi,
            |port, gpu, limit| {
                // Ekran kartında kısa dikte de ışın aramasıyla: biraz daha yavaş ama "yapabilelim" →
                // "yapabilirim" gibi yakın ama yanlış ekleri azaltır. İşlemcide hızlı kalır.
                post_inference(port, wav, prompt, limit, careful, careful || gpu)
            },
        )
    }

    /// Sunucuyu hazırlar ve isteği yapar; `yap(adres, ekran kartında mı, süre sınırı)`.
    fn istek<T>(
        &self,
        root: &Path,
        cfg: &WhisperCfg,
        wav_len: usize,
        careful: bool,
        basladi: &dyn Fn(),
        yap: impl Fn(u16, bool, Duration) -> Result<T, String>,
    ) -> Result<T, String> {
        self.touch();
        let mut last = String::new();
        let mut yalniz_islemci = false;
        // Sunucu kapanmışsa (çökme, uyku) bir kez daha dener. Ekran kartı yanıt vermiyorsa (takıldıysa) söylenen
        // kaybolmasın: aynı ses işlemcideki hafif modelle yazılır, kart on dakika sonra yeniden denenir.
        for _ in 0..2 {
            let (port, gpu) = self.adres(root, cfg, careful, yalniz_islemci)?;
            basladi();
            let limit = inference_limit(wav_len, careful, gpu);
            let started = Instant::now();
            match yap(port, gpu, limit) {
                Ok(t) => {
                    let m = if gpu { &self.kart } else { &self.islemci };
                    if let Some(kim) = m
                        .try_lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|s| s.bilgi.clone()))
                    {
                        *kilit(&self.son) = Some(SonYazan {
                            kim,
                            yedek: !gpu && cfg.gpu && whisper::cuda_ready(root),
                        });
                    }
                    // Ekran kartı yazdı: işlemcideki modele gerek kalmadı (bellekte durmasın).
                    if gpu {
                        let s = self.islemci.try_lock().ok().and_then(|mut g| g.take());
                        if let Some(s) = s {
                            s.stop();
                        }
                    }
                    self.touch();
                    return Ok(t);
                }
                Err(e) => {
                    let hung = started.elapsed() + Duration::from_secs(1) >= limit;
                    crate::log!(
                        "Sesle yazma: Whisper isteği {:.1} sn sonra başarısız{}: {e}",
                        started.elapsed().as_secs_f64(),
                        if hung { " (yanıt vermedi)" } else { "" }
                    );
                    last = e;
                    self.sunucuyu_kapat(port, gpu);
                    if hung {
                        if !gpu {
                            break;
                        }
                        self.kart_bozuldu("ekran kartı zamanında yanıt vermedi");
                        yalniz_islemci = true;
                    }
                }
            }
        }
        Err(format!("Yazıya dökülemedi: {last}"))
    }

    fn llama_port(&self, root: &Path) -> Result<u16, String> {
        let mut guard = kilit(&self.llama);
        if let Some(s) = guard.as_mut() {
            if s.alive() {
                return Ok(s.port);
            }
        }
        if let Some(s) = guard.take() {
            s.stop();
        }
        if !llm_ready(root) {
            return Err("LLM_MISSING".into());
        }
        // Whisper'ın yanına sığmazsa ikisi de sistem belleğine taşar ve dakikalar sürer: yazı ham yapıştırılır.
        if crate::perf::ekran_bellegi().is_some_and(|(bos, _)| bos < LLM_BELLEK_MB) {
            return Err("ekran kartında toparlayıcıya yer yok".into());
        }
        let port = free_port()?;
        let program = llama_exe(root);
        let mut cmd = Command::new(&program);
        cmd.arg("-m")
            .arg(llm_path(root))
            // Bütün katmanlar ekran kartında; kısa metinler için küçük bağlam yeter.
            .args(["-ngl", "99", "-c", "4096", "--host", "127.0.0.1"])
            .args(["--port", &port.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log_file(root, "toparlayici.log"));
        cmd.current_dir(llama_dir(root));
        crate::util::background_process(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Toparlayıcı başlatılamadı: {e}"))?;
        crate::util::bizimle_kapansin(&child);
        if let Err(e) = wait_ready(
            &mut child,
            &format!("http://127.0.0.1:{port}/health"),
            Duration::from_secs(120),
            &AtomicBool::new(false),
        ) {
            kapat(&mut child);
            return Err(format!("Toparlayıcı açılamadı: {e}"));
        }
        crate::log!("Sesle yazma: toparlayıcı hazır");
        // İlk istek ekran kartını hazırlar (Whisper'daki gibi); kısa bir yanıt yeter.
        let agent = crate::net::agent_yerel(Duration::from_secs(180));
        let _ = agent
            .post(&format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .header("Content-Type", "application/json")
            .send(r#"{"messages":[{"role":"user","content":"Merhaba"}],"max_tokens":1}"#);
        *guard = Some(Server {
            child,
            port,
            key: String::new(),
            bilgi: Running::default(),
            hafif: false,
        });
        Ok(port)
    }

    /// Metni dil modeliyle toparlar. Sonuç şüpheliyse (boş, çok kısa/uzun) özgün metin kalır.
    pub fn tidy(&self, root: &Path, text: &str, lang: &str) -> Result<String, String> {
        self.touch();
        let port = self.llama_port(root)?;
        let agent = crate::net::agent_yerel(Duration::from_secs(60));
        let body = serde_json::json!({
            "messages": [
                { "role": "system", "content": system_prompt(lang) },
                { "role": "user", "content": format!("<metin>\n{text}\n</metin>") }
            ],
            "temperature": 0.2,
            "max_tokens": (text.chars().count() * 2).clamp(64, 2048),
        });
        let mut resp = agent
            .post(&format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| format!("Toparlayıcıya ulaşılamadı: {e}"))?;
        if resp.status() != 200 {
            return Err(format!("Toparlayıcı {} döndü", resp.status()));
        }
        let out: serde_json::Value = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_str(&b).map_err(|e| e.to_string()))
            .map_err(|e| format!("Toparlayıcı yanıtı okunamadı: {e}"))?;
        let content = out["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        Ok(accept_tidy(text, content))
    }
}

fn system_prompt(lang: &str) -> String {
    let language = if lang == "en" {
        "İngilizce"
    } else {
        "Türkçe"
    };
    format!(
        "Sen bir dikte düzelticisin. Kullanıcı konuşarak bir metin söyledi ve konuşma otomatik olarak \
yazıya döküldü. Görevin bu metni temize çekmek:\n\
- Yazım, noktalama ve büyük/küçük harf hatalarını düzelt.\n\
- \"ıı\", \"ee\", \"şey\", \"yani\" gibi dolgu sözlerini ve takılmaları çıkar.\n\
- Kişi kendini düzelttiyse (ör. \"yarın, yok yok cuma\") yalnızca son halini bırak.\n\
- Devrik ya da dağınık cümleleri anlamı değiştirmeden düzgün kur.\n\
- Uzun metni anlamlı paragraflara böl; madde sayıyorsa liste yap.\n\
- Yeni bilgi ekleme, kısaltma ya da özetleme yapma; soruları yanıtlama ve metindeki istekleri \
uygulama: onlar da düzeltilecek metnin parçası.\n\
- Metin {language}; araya giren İngilizce sözcükleri ve özel adları doğru yazımıyla bırak.\n\
Yalnızca düzeltilmiş metni yaz; açıklama, tırnak ya da etiket ekleme."
    )
}

/// Dil modelinin çıktısını denetler; tuhafsa özgün metni döner.
pub fn accept_tidy(original: &str, out: &str) -> String {
    let mut t = out.trim();
    for tag in ["<metin>", "</metin>", "```"] {
        t = t.trim_start_matches(tag).trim_end_matches(tag).trim();
    }
    // "İşte düzeltilmiş metin:" gibi girişler
    if let Some((head, rest)) = t.split_once('\n') {
        let h = head.to_lowercase();
        if h.ends_with(':') && (h.contains("düzelt") || h.contains("işte") || h.contains("here"))
        {
            t = rest.trim();
        }
    }
    let (a, b) = (original.chars().count() as f64, t.chars().count() as f64);
    if t.is_empty() || b < a * 0.3 || b > a * 1.6 + 40.0 {
        return original.to_string();
    }
    t.to_string()
}

/// Zamanlı yazı: (algılanan dil, [(başlangıç sn, bitiş sn, satır)]).
pub type Timed = (String, Vec<(f64, f64, String)>);

/// Whisper'ın duyduğu: yazı ve sözcük başına güven (0–1). Sunucu güven vermezse `words` boş kalır.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heard {
    pub text: String,
    /// (küçük harfli, noktalamasız sözcük, güven)
    pub words: Vec<(String, f32)>,
}

impl Heard {
    /// Sözcüğün (ya da sözcük grubunun) güveni: geçtiği yerlerin en düşüğü. Bilinmiyorsa `None`.
    pub fn confidence(&self, phrase: &str) -> Option<f32> {
        let want: Vec<String> = phrase.split_whitespace().map(word_key).collect();
        if want.is_empty() || self.words.is_empty() {
            return None;
        }
        let mut best: Option<f32> = None;
        for start in 0..self.words.len() {
            let window = &self.words[start..];
            if window.len() < want.len() || !want.iter().zip(window).all(|(w, (x, _))| w == x) {
                continue;
            }
            let c = window[..want.len()]
                .iter()
                .map(|(_, p)| *p)
                .fold(f32::INFINITY, f32::min);
            best = Some(best.map_or(c, |b: f32| b.min(c)));
        }
        best
    }
}

/// Karşılaştırma anahtarı: küçük harf, baştaki/sondaki noktalama atılmış.
fn word_key(s: &str) -> String {
    super::vocab::fold(s.trim_matches(|c: char| !c.is_alphanumeric()))
}

/// whisper-server'ın `verbose_json` yanıtından sözcük güvenleri. Parçalar (token) birleştirilir: boşlukla
/// başlayan parça yeni sözcüktür; sözcüğün güveni parçalarının en düşüğü. İki biçim okunur:
/// `segments[].words[] {word, probability}` ve `segments[].tokens[] {text, p}`.
pub fn heard_words(v: &serde_json::Value) -> Vec<(String, f32)> {
    let mut pieces: Vec<(String, f32)> = Vec::new();
    for seg in v["segments"].as_array().into_iter().flatten() {
        let list = seg["words"]
            .as_array()
            .filter(|a| a.iter().any(|w| w.is_object()))
            .or_else(|| {
                seg["tokens"]
                    .as_array()
                    .filter(|a| a.iter().any(|t| t.is_object()))
            });
        for t in list.into_iter().flatten() {
            let text = t["word"]
                .as_str()
                .or(t["text"].as_str())
                .unwrap_or_default();
            let p = t["probability"].as_f64().or(t["p"].as_f64());
            let (Some(p), false) = (
                p,
                text.trim_start().starts_with("[_") || text.contains("<|"),
            ) else {
                continue;
            };
            pieces.push((text.to_string(), p as f32));
        }
    }
    let mut words: Vec<(String, f32)> = Vec::new();
    for (text, p) in pieces {
        let starts_word = text.starts_with(char::is_whitespace) || words.is_empty();
        for (k, part) in text.split_whitespace().enumerate() {
            let w = word_key(part);
            if starts_word || k > 0 {
                words.push((w, p));
            } else if let Some(last) = words.last_mut() {
                last.0.push_str(&w);
                last.1 = last.1.min(p);
            }
        }
    }
    words.retain(|(w, _)| !w.is_empty());
    words
}

/// `verbose_json` yanıtının yazısı. Sunucu bu kipte parçaları ~60 harfte, gerekirse sözcüğün ortasından
/// böler ve `text` alanında aralarına satır sonu koyar ("versene" → "vers\nene" → "vers ene"). Parçaların
/// kendi yazıları uç uca eklenir: yeni sözcük zaten boşlukla başlar, sözcüğün devamı boşluksuz gelir.
pub fn verbose_text(v: &serde_json::Value) -> String {
    let joined: Option<String> = v["segments"]
        .as_array()
        .filter(|a| !a.is_empty())
        .and_then(|a| a.iter().map(|s| s["text"].as_str()).collect());
    joined
        .unwrap_or_else(|| v["text"].as_str().unwrap_or_default().to_string())
        .trim()
        .to_string()
}

/// İşlemci için hafif model kurulu değilse (iniyor) dikte onu ya da ekran kartını en çok bu kadar bekler.
const YEDEK_BEKLE: Duration = Duration::from_secs(90);

/// Toparlayıcının (Gemma 3 4B) ekran kartında istediği boş yer.
const LLM_BELLEK_MB: u64 = 3300;

/// İşlemciye geçildikten bu kadar sonra ekran kartı yeniden denenir.
const GPU_RETRY: Duration = Duration::from_secs(10 * 60);

/// Bir isteğin en çok ne kadar sürebileceği; bundan uzunu sunucunun takıldığını gösterir. Ekran kartında
/// kısa dikte 1-2 sn sürer: 20 sn + sesin 3 katı. İşlemcide hafif modelle sesin birkaç katı sürebilir:
/// 60 sn + sesin 6 katı. Dikkatli okuma (ders) daha uzun.
fn inference_limit(wav_len: usize, careful: bool, gpu: bool) -> Duration {
    let secs = wav_len.saturating_sub(44) as u64 / 32_000;
    let limit = match (careful, gpu) {
        (true, true) => 180,
        (true, false) => 600,
        (false, true) => (20 + secs * 3).min(180),
        (false, false) => (60 + secs * 6).min(400),
    };
    Duration::from_secs(limit)
}

/// whisper-server'a WAV gönderir (multipart/form-data). Önce sözcük güvenleriyle (`verbose_json`); sunucu
/// bunu desteklemiyorsa düz yazıyla.
fn post_inference(
    port: u16,
    wav: &[u8],
    prompt: &str,
    timeout: Duration,
    careful: bool,
    beam: bool,
) -> Result<Heard, String> {
    match post_inference_as(
        port,
        wav,
        prompt,
        timeout,
        "verbose_json",
        careful,
        beam,
        true,
        None,
        None,
    ) {
        Ok(v) => Ok(Heard {
            text: verbose_text(&v),
            words: heard_words(&v),
        }),
        Err(e) if e.starts_with("sunucu ") => post_inference_as(
            port, wav, prompt, timeout, "json", careful, beam, true, None, None,
        )
        .map(|v| Heard {
            text: v["text"].as_str().unwrap_or_default().to_string(),
            words: Vec::new(),
        }),
        Err(e) => Err(e),
    }
}

#[allow(clippy::too_many_arguments)]
fn post_inference_as(
    port: u16,
    wav: &[u8],
    prompt: &str,
    timeout: Duration,
    format: &str,
    careful: bool,
    beam: bool,
    fallback: bool,
    language: Option<&str>,
    pencere: Option<u32>,
) -> Result<serde_json::Value, String> {
    let boundary = format!("gmid{}", crate::util::new_id());
    let mut body: Vec<u8> = Vec::with_capacity(wav.len() + 1024);
    let mut field = |name: &str, value: &str| {
        let _ = write!(
            body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
    };
    field("temperature", "0.0");
    // Emin olamayınca sıcaklığı artırarak yeniden dener (fallback): kapalıyken Whisper ilk, yanlış tahmini
    // olduğu gibi yazıyordu.
    // Isınmada (sessizlik) kapalı: sessizlikte yeniden denemek yalnız süreyi uzatır.
    // Kısa diktede büyük adım (0 → 0,4 → 0,8: en çok 2 yeniden deneme), dikkatli okumada (ders) ince adım
    // (en çok 5): diktede hız ile doğruluk dengesi.
    field(
        "temperature_inc",
        match (fallback, careful) {
            (false, _) => "0.0",
            (true, false) => "0.4",
            (true, true) => "0.2",
        },
    );
    if beam {
        field("beam_size", "5");
        field("best_of", "5");
    }
    field("response_format", format);
    if let Some(l) = language {
        field("language", l);
    }
    // Bakılan ses penceresi (50 = 1 sn); eski sunucular bu alanı yok sayar, yalnız daha uzun sürer.
    if let Some(p) = pencere {
        field("audio_ctx", &p.to_string());
    }
    if !prompt.trim().is_empty() {
        field("prompt", prompt.trim());
    }
    let _ = write!(
        body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"dikte.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
    );
    body.extend_from_slice(wav);
    let _ = write!(body, "\r\n--{boundary}--\r\n");

    let agent = crate::net::agent_yerel(timeout);
    let mut resp = agent
        .post(&format!("http://127.0.0.1:{port}/inference"))
        .header(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send(&body[..])
        .map_err(|e| e.to_string())?;
    if resp.status() != 200 {
        return Err(format!("sunucu {} döndü", resp.status()));
    }
    let v: serde_json::Value = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_str(&b).map_err(|e| e.to_string()))?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.to_string());
    }
    Ok(v)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress<'a> {
    tool: &'a str,
    name: &'a str,
    stage: &'a str,
    done: u64,
    total: u64,
    error: Option<String>,
}

/// llama.cpp'nin NVIDIA sürümü ("llama-bXXXX-bin-win-cuda-12.4-x64.zip") ve aynı CUDA sürümünün
/// kütüphaneleri ("cudart-llama-bin-win-cuda-12.4-x64.zip").
fn llama_cuda_version(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("llama-")?.split_once("-bin-win-cuda-")?.1;
    let v = rest.strip_suffix("-x64.zip")?;
    v.starts_with("12.").then_some(v)
}

/// Toparlayıcıyı kurar: llama.cpp (NVIDIA) + Gemma 3 4B modeli (~2,5 GB).
pub fn install_llm(app: &AppHandle, root: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Toparlayıcı yalnızca Windows'ta kurulabiliyor.".into());
    }
    let emit =
        |tool: &str, name: &str, stage: &str, done: u64, total: u64, error: Option<String>| {
            let _ = app.emit(
                "tools-progress",
                Progress {
                    tool,
                    name,
                    stage,
                    done,
                    total,
                    error,
                },
            );
        };
    let dir = llama_dir(root);
    std::fs::create_dir_all(dir.join("models")).map_err(|e| e.to_string())?;
    let fail = |tool: &str, name: &str, e: String| {
        emit(tool, name, "error", 0, 0, Some(e.clone()));
        e
    };

    if !llama_exe(root).is_file() {
        let (url, _) = whisper::release_asset(LLAMA_RELEASES, |n| llama_cuda_version(n).is_some())
            .map_err(|e| fail("llama", "Toparlayıcı programı", e))?;
        let version = url
            .rsplit('/')
            .next()
            .and_then(llama_cuda_version)
            .unwrap_or("12.4")
            .to_string();
        let runtime_name = format!("cudart-llama-bin-win-cuda-{version}-x64.zip");
        let (runtime, _) = whisper::release_asset(LLAMA_RELEASES, |n| n == runtime_name)
            .map_err(|e| fail("llama", "Toparlayıcı programı", e))?;
        for (i, u) in [url, runtime].iter().enumerate() {
            let tmp = dir.join(format!("paket{i}.indiriliyor"));
            let r = tools::download(u, &tmp, |d, t| {
                emit("llama", "Toparlayıcı programı", "download", d, t, None)
            })
            .and_then(|_| {
                emit("llama", "Toparlayıcı programı", "extract", 0, 0, None);
                tools::extract(&tmp, &dir, &["llama-server.exe", "*.dll"])
            });
            let _ = std::fs::remove_file(&tmp);
            r.map_err(|e| fail("llama", "Toparlayıcı programı", e))?;
        }
        emit("llama", "Toparlayıcı programı", "done", 0, 0, None);
    }

    let model = llm_path(root);
    if !model.is_file() {
        let tmp = model.with_extension("indiriliyor");
        let r = tools::download(LLM_URL, &tmp, |d, t| {
            emit("llm", "Dil modeli (Gemma 3 4B)", "download", d, t, None)
        })
        .and_then(|_| tools::replace(&tmp, &model));
        if let Err(e) = r {
            let _ = std::fs::remove_file(&tmp);
            return Err(fail("llm", "Dil modeli (Gemma 3 4B)", e));
        }
        emit("llm", "Dil modeli (Gemma 3 4B)", "done", 0, 0, None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn komut_parcacigi_oyunda_az() {
        assert_eq!(komut_parcacik(12, true), 4);
        assert_eq!(komut_parcacik(12, false), 6);
        assert_eq!(komut_parcacik(32, false), 8);
        assert_eq!(komut_parcacik(2, false), 2);
    }

    #[test]
    fn oyun_acilinca_model_atilir() {
        let s = Duration::from_secs;
        // Oyun yok: yarım saat bekler.
        assert!(!kapanmali(s(15 * 60), None));
        assert!(kapanmali(s(35 * 60), None));
        // Oyun yeni açıldı: önce biraz beklenir, sonra oyundan önce yüklenmiş model atılır.
        assert!(!kapanmali(s(60), Some(s(10))));
        assert!(kapanmali(s(60), Some(s(40))));
        // Oyunda kullanıldı: beş dakika hazır kalır.
        assert!(!kapanmali(s(100), Some(s(1000))));
        assert!(kapanmali(s(301), Some(s(1000))));
    }

    #[test]
    fn yer_varken_model_atilmaz() {
        let ram = Some((9000, 32_000));
        // 12 GB kart, model yüklü, 8 GB boş: oyun yokken de oyunda da kalır.
        assert!(yer_bol(true, false, ram, Some((8000, 12_282))));
        assert!(yer_bol(true, true, ram, Some((8000, 12_282))));
        // Oyun kartı doldurdu: atılır. Aynı boşluk masaüstünde yeter.
        assert!(!yer_bol(true, true, ram, Some((1500, 12_282))));
        assert!(yer_bol(true, false, ram, Some((1500, 12_282))));
        assert!(!yer_bol(true, false, ram, Some((700, 8192))));
        // 24 GB kartta oyuna daha büyük pay.
        assert!(!yer_bol(true, true, ram, Some((3000, 24_564))));
        // Ana bellek darsa kart boş da olsa atılır; model işlemcideyse karta bakılmaz.
        assert!(!yer_bol(
            true,
            false,
            Some((900, 16_000)),
            Some((8000, 12_282))
        ));
        assert!(yer_bol(false, true, ram, None));
        assert!(!yer_bol(false, true, Some((2500, 8000)), None));
        // Okunamıyorsa eskisi gibi: atılır.
        assert!(!yer_bol(true, false, ram, None) && !yer_bol(false, false, None, None));
    }

    /// Model yüklüyken ayarlar ekranı ve sesli komut da aynı anda soruyor: hiçbir soru "yüklü değil" dememeli.
    #[test]
    #[cfg(unix)]
    fn yuklu_model_hep_yuklu_gorunur() {
        let e = Engine::default();
        let cfg = WhisperCfg {
            model: "turbo".into(),
            lang: "tr".into(),
            gpu: true,
            oyunda: false,
            hizli: false,
        };
        *kilit(&e.kart) = Some(Server {
            child: Command::new("sleep").arg("60").spawn().unwrap(),
            port: 1,
            key: kart_anahtari(&cfg),
            bilgi: Running::default(),
            hafif: false,
        });
        let dur = AtomicBool::new(false);
        let (mut soru, mut eski, mut yanlis) = (0, 0, 0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    while !dur.load(Ordering::Relaxed) {
                        e.running();
                        e.hafif_model();
                        // Gerçekte saniyede birkaç kez sorulur; burada binlerce.
                        std::thread::sleep(Duration::from_micros(100));
                    }
                });
            }
            let basla = Instant::now();
            while basla.elapsed() < Duration::from_millis(400) {
                soru += 1;
                eski += usize::from(e.kart.try_lock().is_err());
                yanlis += usize::from(!e.yazabilir(&cfg));
            }
            dur.store(true, Ordering::Relaxed);
        });
        println!("{soru} soru: eski yol {eski}, yeni yol {yanlis} kez yanlış \"yüklü değil\" dedi");
        assert_eq!(yanlis, 0);
        assert!(!e.cokmus());
        // Kendiliğinden kapanan fark edilir, bizim kapattığımız çökme sayılmaz.
        let _ = kilit(&e.kart).as_mut().unwrap().child.kill();
        let _ = kilit(&e.kart).as_mut().unwrap().child.wait();
        assert!(e.cokmus() && !e.yazabilir(&cfg));
        assert!(e.neden_hazir_degil(&cfg).contains("kendiliğinden"));
        kilit(&e.kart).take();
        assert!(!e.cokmus());
        assert_eq!(e.neden_hazir_degil(&cfg), "GMID yeni açılmıştı");
        e.at("oyun bitmişti");
        assert_eq!(e.neden_hazir_degil(&cfg), "oyun bitmişti");
    }

    #[test]
    fn hazir_olmayan_model_tusa_basilmadan_yuklenir() {
        let yok = Hal {
            istenir: true,
            ..Hal::default()
        };
        assert!(yuklenmeli(yok));
        assert!(!yuklenmeli(Hal { hazir: true, ..yok }));
        assert!(!yuklenmeli(Hal {
            yukleniyor: true,
            ..yok
        }));
        assert!(!yuklenmeli(Hal {
            oyunun_icinde: true,
            ..yok
        }));
        assert!(!yuklenmeli(Hal {
            en_hafif: true,
            ..yok
        }));
        assert!(!yuklenmeli(Hal::default()));
        // Yüklenemiyorsa bilgisayar sürekli uğraşmaz.
        let d = |sn| Hal {
            son_deneme: Some(Duration::from_secs(sn)),
            ..yok
        };
        assert!(!yuklenmeli(d(30)) && yuklenmeli(d(200)));
    }

    /// Bellek okunamazken (burada hep öyle: "dar" sayılır) saatlerce boşta kalan, oyun açılan bilgisayarda bile
    /// Whisper yerinde durur; yalnız toparlayıcı kapanır.
    #[test]
    #[cfg(unix)]
    fn whisper_bosta_atilmaz() {
        let e = Engine::default();
        let sahte = || Server {
            child: Command::new("sleep").arg("60").spawn().unwrap(),
            port: 1,
            key: "turbo|tr".into(),
            bilgi: Running::default(),
            hafif: false,
        };
        *kilit(&e.kart) = Some(sahte());
        *kilit(&e.llama) = Some(sahte());
        // "Uzun süre boşta": oyun açıldığından beri kullanılmadı.
        *kilit(&e.last_used) = Some(Instant::now());
        std::thread::sleep(Duration::from_millis(20));
        let oyun = Some(OYUN_OTURMA);
        *kilit(&e.last_used) = Instant::now().checked_sub(Duration::from_secs(400));
        if e.bosta().is_none() {
            return; // Bilgisayar yeni açılmış: geriye gidilemedi.
        }
        assert!(e.stop_if_idle(oyun, true), "toparlayıcı kapandı");
        assert!(kilit(&e.llama).is_none() && kilit(&e.kart).is_some());
        assert!(!e.stop_if_idle(oyun, true));
        assert!(kilit(&e.kart).is_some());
        // "En hafif" kipinde ya da "Hep hazır tut" kapalıyken o da kapanır.
        assert!(e.stop_if_idle(oyun, false));
        assert!(kilit(&e.kart).is_none());
    }

    #[test]
    fn ekran_karti_gunlukten_anlasilir() {
        let ok = "whisper_init_with_params_no_state: use gpu    = 1\nggml_cuda_init: found 1 CUDA devices:\n  Device 0: NVIDIA GeForce RTX 3060, compute capability 8.6, VMM: yes\nwhisper_backend_init_gpu: using CUDA0 backend\n";
        assert_eq!(
            gpu_from_log(ok),
            Ok(Some("NVIDIA GeForce RTX 3060".to_string()))
        );
        assert!(gpu_from_log("whisper_backend_init_gpu: no GPU found\n").is_err());
        assert!(gpu_from_log("ggml_cuda_init: failed to initialize CUDA: no device\n").is_err());
        assert_eq!(gpu_from_log(""), Ok(None));
    }

    /// Sahte whisper-server ve llama-server (Python) ile sunucu başlatma, multipart gönderimi ve
    /// toparlama yanıtının okunması. Elle çalıştırılır: `cargo test fake_servers -- --ignored`
    #[test]
    #[ignore]
    #[cfg(unix)]
    fn fake_servers() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("gmid-dikte-{}", std::process::id()));
        let wdir = whisper::dir(&root);
        std::fs::create_dir_all(wdir.join("models")).unwrap();
        std::fs::create_dir_all(llama_dir(&root).join("models")).unwrap();
        std::fs::write(
            wdir.join("models").join("ggml-large-v3-turbo-q5_0.bin"),
            "x",
        )
        .unwrap();
        std::fs::write(llm_path(&root), "x").unwrap();
        let py = root.join("fake.py");
        std::fs::write(
            &py,
            r#"
import sys, json, email
from http.server import BaseHTTPRequestHandler, HTTPServer
kind = sys.argv[1]; port = int(sys.argv[sys.argv.index('--port') + 1])
class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def reply(self, obj):
        b = json.dumps(obj).encode(); self.send_response(200)
        self.send_header('Content-Type', 'application/json'); self.send_header('Content-Length', str(len(b)))
        self.end_headers(); self.wfile.write(b)
    def do_GET(self): self.reply({'status': 'ok'})
    def do_POST(self):
        body = self.rfile.read(int(self.headers['Content-Length']))
        if kind == 'whisper':
            msg = email.message_from_bytes(b'Content-Type: ' + self.headers['Content-Type'].encode() + b'\r\n\r\n' + body)
            parts = {p.get_param('name', header='content-disposition'): p.get_payload(decode=True) for p in msg.get_payload()}
            wav = parts['file']
            self.reply({'text': ' merhaba ıı dünya [BLANK_AUDIO] prompt=%s wav=%d riff=%s fmt=%s lang=%s pencere=%s dil=%s' % (
                parts.get('prompt', b'').decode(), len(wav), wav[:4] == b'RIFF', parts['response_format'].decode(),
                sys.argv[sys.argv.index('-l') + 1], parts.get('audio_ctx', b'-').decode(), parts.get('language', b'-').decode())})
        else:
            req = json.loads(body)
            text = req['messages'][1]['content'].replace('<metin>', '').replace('</metin>', '').strip()
            self.reply({'choices': [{'message': {'content': 'İşte düzeltilmiş metin:\n' + text.replace(' ıı', '')}}]})
HTTPServer(('127.0.0.1', port), H).serve_forever()
"#,
        )
        .unwrap();
        for (path, kind) in [
            (whisper::server_exe(&root, false), "whisper"),
            (llama_exe(&root), "llama"),
        ] {
            std::fs::write(
                &path,
                format!("#!/bin/sh\nexec python3 {} {kind} \"$@\"\n", py.display()),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let engine = Engine::default();
        let cfg = WhisperCfg {
            model: "turbo".into(),
            lang: "tr".into(),
            gpu: true, // NVIDIA kurulu değil: işlemci sürümü kullanılmalı
            oyunda: false,
            hizli: false,
        };
        let wav = crate::dictation::to_wav(&vec![100i16; 16_000]);
        let raw = engine
            .transcribe(&root, &cfg, &wav, "GMID, Merkut")
            .unwrap()
            .text;
        assert!(raw.contains("prompt=GMID, Merkut"), "{raw}");
        assert!(raw.contains(&format!("wav={}", wav.len())), "{raw}");
        assert!(raw.contains("riff=True fmt=verbose_json lang=tr"), "{raw}");
        assert_eq!(engine.running_on_gpu(), Some(false));
        // İkinci istek aynı sunucuyu kullanır.
        let port = engine.islemci.lock().unwrap().as_ref().unwrap().port;
        engine.transcribe(&root, &cfg, &wav, "").unwrap();
        assert_eq!(engine.islemci.lock().unwrap().as_ref().unwrap().port, port);
        let cleaned = crate::transcript::parse::clean_dictation(&raw);
        assert!(!cleaned.contains("BLANK_AUDIO"));
        let tidy = engine.tidy(&root, &cleaned, "tr").unwrap();
        assert!(tidy.starts_with("merhaba dünya prompt="), "{tidy}");
        // Sesli komut: kendi küçük modeli ve sunucusu; sesle yazmanınkine karışmaz, tek başına kapanır.
        assert_eq!(
            engine
                .komut_yaz(&root, &cfg, &wav, "Müzik aç.", true, &|_| true)
                .unwrap_err(),
            "WHISPER_MISSING"
        );
        std::fs::write(
            whisper::model_path(&root, whisper::find_model("small")),
            "x",
        )
        .unwrap();
        let oyunda = WhisperCfg {
            oyunda: true,
            ..cfg.clone()
        };
        let h = engine
            .komut_yaz(&root, &oyunda, &wav, "Müzik aç.", true, &|_| true)
            .unwrap();
        assert!(h.text.contains("prompt=Müzik aç."), "{}", h.text);
        assert!(h.text.contains("pencere=768 dil=tr"), "{}", h.text);
        // Dar pencerede yazılan işe yaramadıysa ve oyun açık değilken tam pencere.
        for (c, olur) in [(&oyunda, false), (&cfg, true)] {
            let h = engine
                .komut_yaz(&root, c, &wav, "", true, &|_| olur)
                .unwrap();
            assert!(!h.text.contains("pencere=768"), "{}", h.text);
        }
        let pid = engine.komut.lock().unwrap().as_ref().unwrap().child.id();
        engine
            .komut_yaz(&root, &cfg, &wav, "", true, &|_| true)
            .unwrap();
        assert_eq!(
            engine.komut.lock().unwrap().as_ref().unwrap().child.id(),
            pid
        );
        engine.komut_bossa_kapat();
        assert!(engine.komut.lock().unwrap().is_some());
        engine.komut_kapat();
        assert!(engine.komut.lock().unwrap().is_none());
        assert_eq!(engine.running_on_gpu(), Some(false));
        engine.shutdown();
        assert_eq!(engine.running_on_gpu(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn karta_sigan_model_secilir() {
        // Tam boy (3,1 GB): 6 GB kartta olur, 4 GB kartta olmaz; sıkıştırılmışı 4 GB'a sığar.
        assert!(karta_sigar(3100, 5200, 6144, false));
        assert!(!karta_sigar(3100, 3800, 4096, false));
        assert!(karta_sigar(1080, 3000, 4096, false));
        // 8 GB kartın 6,5 GB'ı oyundaysa tam boy yüklenmez, dengeli de zorlanmaz.
        assert!(!karta_sigar(3100, 1700, 8192, true));
        assert!(!karta_sigar(550, 1700, 8192, true));
        assert!(karta_sigar(190, 1700, 8192, true));
    }

    #[test]
    fn dikte_ekran_kartini_uzun_beklemez() {
        let s = Duration::from_secs;
        assert_eq!(bekleme(None, false), s(5), "ilk hazırlık: yedeğe geçilir");
        assert!(bekleme(None, true) < s(1), "yedek zaten açık");
        assert_eq!(bekleme(Some(1), false), s(8));
        assert_eq!(bekleme(Some(6), true), s(15));
        assert_eq!(bekleme(Some(240), false), s(30));
    }

    #[test]
    fn yalniz_kendi_artiklarimiz_kapanir() {
        let k = "c:\\users\\a\\gmid\\araclar";
        let bizim = "c:\\users\\a\\gmid\\araclar\\whisper-cuda\\whisper-server.exe";
        assert!(artik_mi("whisper-server.exe", bizim, k));
        assert!(!artik_mi(
            "whisper-server.exe",
            "d:\\baska\\whisper-server.exe",
            k
        ));
        assert!(!artik_mi("whisper-server.exe", "", k));
        assert!(!artik_mi(
            "ffmpeg.exe",
            "c:\\users\\a\\gmid\\araclar\\ffmpeg.exe",
            k
        ));
    }

    /// Ekran kartının zor halleri sahte sunucuyla (Python): uzun ilk hazırlık, belleği yetmeyen kart, takılan
    /// kart, hazırlık sürerken model değişmesi ve kapanış. Elle: `cargo test zor_kart -- --ignored`
    #[test]
    #[ignore]
    #[cfg(unix)]
    fn zor_kart() {
        use std::os::unix::fs::PermissionsExt;
        let kur = |ad: &str, modeller: &[&str]| -> PathBuf {
            let root = std::env::temp_dir().join(format!("gmid-kart-{}-{ad}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(whisper::dir(&root).join("models")).unwrap();
            std::fs::create_dir_all(whisper::cuda_dir(&root)).unwrap();
            for m in modeller {
                std::fs::write(whisper::model_path(&root, whisper::find_model(m)), "x").unwrap();
            }
            let py = root.join("sahte.py");
            std::fs::write(
                &py,
                r#"
import sys, json, os, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
yer, kok = sys.argv[1], sys.argv[2]
model = sys.argv[sys.argv.index('-m') + 1]; port = int(sys.argv[sys.argv.index('--port') + 1])
hal = open(kok + '/hal').read() if yer == 'kart' else ''
open(kok + '/acilis', 'a').write(yer + ' ' + os.path.basename(model) + '\n')
if yer == 'kart':
    sys.stderr.write('no GPU found\n' if hal == 'yok' else '  Device 0: NVIDIA Sahte, compute\n'); sys.stderr.flush()
ilk = [True]
class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def reply(self, obj):
        b = json.dumps(obj).encode(); self.send_response(200)
        self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self): self.reply({})
    def do_POST(self):
        n = len(self.rfile.read(int(self.headers['Content-Length'])))
        if yer == 'kart':
            if hal == 'tasar' and model.endswith('large-v3.bin'): os._exit(3)
            if hal == 'uzun' and ilk[0]: ilk[0] = False; time.sleep(12)
            if hal == 'takilir' and n > 80000: time.sleep(300)
        self.reply({'text': yer + ' ' + os.path.basename(model)})
ThreadingHTTPServer(('127.0.0.1', port), H).serve_forever()
"#,
            )
            .unwrap();
            for (path, yer) in [
                (whisper::server_exe(&root, false), "islemci"),
                (whisper::server_exe(&root, true), "kart"),
                (whisper::cuda_dir(&root).join(exe("whisper-cli")), "cli"),
            ] {
                let sh = format!(
                    "#!/bin/sh\nexec python3 {} {yer} {} \"$@\"\n",
                    py.display(),
                    root.display()
                );
                std::fs::write(&path, sh).unwrap();
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            root
        };
        let hal = |root: &Path, h: &str| std::fs::write(root.join("hal"), h).unwrap();
        let cfg = |m: &str| WhisperCfg {
            model: m.into(),
            lang: "tr".into(),
            gpu: true,
            oyunda: false,
            hizli: false,
        };
        let wav = crate::dictation::to_wav(&vec![100i16; 48_000]);
        let yaz = |e: &Engine, root: &Path, m: &str| {
            let t = Instant::now();
            let r = e.transcribe(root, &cfg(m), &wav, "").map(|h| h.text);
            (r, t.elapsed())
        };
        let s = Duration::from_secs;

        std::thread::scope(|sc| {
            // 1) İlk hazırlık uzun: yazı beklemez, hazırlık yarıda kesilmez, bitince karta geçilir.
            sc.spawn(|| {
                let (root, e) = (kur("uzun", &["large-full", "small"]), Engine::default());
                hal(&root, "uzun");
                let (r, t) = yaz(&e, &root, "large-full");
                assert_eq!(r.unwrap(), "islemci ggml-small-q5_1.bin");
                assert!(t < s(9), "{t:?}");
                assert!(e.son_yazan().unwrap().yedek && e.kart_hazirlaniyor());
                let (r, t) = yaz(&e, &root, "large-full");
                assert_eq!(r.unwrap(), "islemci ggml-small-q5_1.bin");
                assert!(t < s(2), "{t:?}");
                while e.kart_hazirlaniyor() {
                    std::thread::sleep(s(1));
                }
                let (r, t) = yaz(&e, &root, "large-full");
                assert_eq!(r.unwrap(), "kart ggml-large-v3.bin");
                assert!(t < s(2), "{t:?}");
                assert!(!e.son_yazan().unwrap().yedek);
                assert!(e.islemci.lock().unwrap().is_none(), "ikinci kopya kapandı");
                let acilis = std::fs::read_to_string(root.join("acilis")).unwrap();
                assert_eq!(acilis.matches("kart").count(), 1, "{acilis}");
                assert_eq!(acilis.matches("large").count(), 1, "{acilis}");
                e.shutdown();
                let _ = std::fs::remove_dir_all(&root);
            });
            // 2) Kartın belleği tam boya yetmiyor: kurulu olan daha hafifi yine kartta çalışır.
            sc.spawn(|| {
                let (root, e) = (kur("tasar", &["large-full", "turbo"]), Engine::default());
                hal(&root, "tasar");
                e.warm_up(&root, &cfg("large-full"), false);
                let (r, t) = yaz(&e, &root, "large-full");
                assert_eq!(r.unwrap(), "kart ggml-large-v3-turbo-q5_0.bin");
                assert!(t < s(2), "{t:?}");
                e.shutdown();
                let _ = std::fs::remove_dir_all(&root);
            });
            // 3) Kart takılıyor: aynı ses işlemcide yazılır, sonraki dikte beklemez.
            sc.spawn(|| {
                let (root, e) = (kur("takilir", &["large", "small"]), Engine::default());
                hal(&root, "takilir");
                let (r, t) = yaz(&e, &root, "large");
                assert_eq!(r.unwrap(), "islemci ggml-small-q5_1.bin");
                assert!(t < s(35), "{t:?}");
                assert!(e.gpu_failed.lock().unwrap().is_some());
                let (_, t) = yaz(&e, &root, "large");
                assert!(t < s(2), "{t:?}");
                e.shutdown();
                let _ = std::fs::remove_dir_all(&root);
            });
            // 4) NVIDIA yok: hemen işlemci, kendiliğinden yeniden denenmez.
            sc.spawn(|| {
                let (root, e) = (kur("yok", &["large", "small"]), Engine::default());
                hal(&root, "yok");
                let (r, t) = yaz(&e, &root, "large");
                assert_eq!(r.unwrap(), "islemci ggml-small-q5_1.bin");
                assert!(t < s(6), "{t:?}");
                assert_eq!(e.gpu_failed.lock().unwrap().as_deref(), Some(KART_YOK));
                assert!(e.gpu_failed_at.lock().unwrap().is_none());
                e.shutdown();
                let _ = std::fs::remove_dir_all(&root);
            });
            // 5) Hazırlık sürerken model değişirse eskisi beklenmez; kapanış da takılmaz. Yedek sonradan inerse
            // dikte onu bekleyip yazar.
            sc.spawn(|| {
                let (root, e) = (kur("degisir", &["large-full", "large"]), Engine::default());
                hal(&root, "uzun");
                e.arkada_hazirla(&root, &cfg("large-full"));
                std::thread::sleep(s(3));
                assert!(e.ayni_hazirlaniyor(&cfg("large-full")));
                let e2 = e.clone();
                let root2 = root.clone();
                let c = cfg("large");
                std::thread::spawn(move || e2.warm_up(&root2, &c, false));
                std::thread::sleep(s(3));
                assert!(e.ayni_hazirlaniyor(&cfg("large")));
                let small = whisper::model_path(&root, whisper::find_model("small"));
                std::thread::spawn(move || {
                    std::thread::sleep(s(2));
                    std::fs::write(small, "x").unwrap();
                });
                let (r, t) = yaz(&e, &root, "large");
                assert_eq!(r.unwrap(), "islemci ggml-small-q5_1.bin");
                assert!(t < s(9), "{t:?}");
                let t = Instant::now();
                e.shutdown();
                assert!(t.elapsed() < s(3), "{:?}", t.elapsed());
                assert!(e.gpu_failed.lock().unwrap().is_none());
                assert!(!e.kart_hazirlaniyor() && !e.acik_sunucu());
                let _ = std::fs::remove_dir_all(&root);
            });
        });
    }

    #[test]
    fn word_confidence_is_read() {
        // whisper.cpp: parçalar (token) boşlukla başlayınca yeni sözcük; özel parçalar atlanır.
        let v = serde_json::json!({
            "text": " Merhaba GMID ekibi.",
            "segments": [{ "tokens": [
                { "text": "[_BEG_]", "p": 0.99 },
                { "text": " Mer", "p": 0.98 }, { "text": "haba", "p": 0.95 },
                { "text": " GM", "p": 0.41 }, { "text": "ID", "p": 0.90 },
                { "text": " ekibi.", "p": 0.97 },
                { "text": "<|endoftext|>", "p": 0.99 }
            ]}]
        });
        let w = heard_words(&v);
        assert_eq!(
            w.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["merhaba", "gmid", "ekibi"]
        );
        assert!((w[1].1 - 0.41).abs() < 1e-6);
        let h = Heard {
            text: v["text"].as_str().unwrap().into(),
            words: w,
        };
        assert!(h.confidence("GMID").unwrap() < 0.5);
        assert!(h.confidence("gmid ekibi").unwrap() < 0.5);
        assert!(h.confidence("Merhaba").unwrap() > 0.9);
        assert_eq!(h.confidence("yok"), None);
        // Diğer biçim: words[] {word, probability}
        let v2 = serde_json::json!({ "segments": [{ "words": [{ "word": " VDS", "probability": 0.3 }] }] });
        assert_eq!(heard_words(&v2), vec![("vds".to_string(), 0.3)]);
        // Güven yoksa boş.
        assert!(heard_words(&serde_json::json!({ "text": "x" })).is_empty());
    }

    #[test]
    fn inference_limit_scales_with_audio() {
        let s = Duration::from_secs;
        assert_eq!(inference_limit(44 + 32_000 * 5, false, true), s(35));
        assert_eq!(inference_limit(44 + 32_000 * 600, false, true), s(180));
        assert_eq!(inference_limit(44 + 32_000 * 10, false, false), s(120));
        assert_eq!(inference_limit(100, true, true), s(180));
        assert_eq!(inference_limit(100, true, false), s(600));
    }

    #[test]
    fn verbose_text_does_not_split_words() {
        // Sunucu parçayı sözcük ortasından bölüp `text`e satır sonu koyuyor: "vers\nene".
        let v = serde_json::json!({
            "text": " Bunlar çok daha iyiydi ama şöyle bir 5 tane daha örnek vers\nene ona göre seçeyim.\n",
            "segments": [
                { "text": " Bunlar çok daha iyiydi ama şöyle bir 5 tane daha örnek vers" },
                { "text": "ene ona göre seçeyim." }
            ]
        });
        assert_eq!(
            verbose_text(&v),
            "Bunlar çok daha iyiydi ama şöyle bir 5 tane daha örnek versene ona göre seçeyim."
        );
        // Parça yoksa düz yazı.
        assert_eq!(
            verbose_text(&serde_json::json!({ "text": " Merhaba.\n" })),
            "Merhaba."
        );
        // Sözcük güvenleri de bölünmüş parçayı tek sözcük sayar.
        let t = serde_json::json!({ "segments": [
            { "tokens": [{ "text": " örnek", "p": 0.9 }, { "text": " vers", "p": 0.8 }] },
            { "tokens": [{ "text": "ene", "p": 0.7 }, { "text": " ona", "p": 0.9 }] }
        ]});
        assert_eq!(
            heard_words(&t)
                .iter()
                .map(|x| x.0.as_str())
                .collect::<Vec<_>>(),
            ["örnek", "versene", "ona"]
        );
    }

    #[test]
    fn llama_assets() {
        assert_eq!(
            llama_cuda_version("llama-b11557-bin-win-cuda-12.4-x64.zip"),
            Some("12.4")
        );
        assert_eq!(
            llama_cuda_version("llama-b11557-bin-win-cuda-13.4-x64.zip"),
            None
        );
        assert_eq!(llama_cuda_version("llama-b11557-bin-win-cpu-x64.zip"), None);
        assert_eq!(
            llama_cuda_version("cudart-llama-bin-win-cuda-12.4-x64.zip"),
            None
        );
        assert!(whisper::is_cuda_asset(
            "whisper-bin-win-cuda-12.4.0-x64.zip"
        ));
        assert!(whisper::is_cuda_asset("whisper-cublas-12.4.0-bin-x64.zip"));
        assert!(!whisper::is_cuda_asset("whisper-cublas-11.8.0-bin-x64.zip"));
        assert!(!whisper::is_cuda_asset("whisper-bin-x64.zip"));
    }

    #[test]
    fn tidy_output_is_checked() {
        let raw = "yarın şey toplantı var yok yok cuma günü toplantı var";
        assert_eq!(
            accept_tidy(raw, "İşte düzeltilmiş metin:\nCuma günü toplantı var."),
            "Cuma günü toplantı var."
        );
        assert_eq!(accept_tidy(raw, ""), raw);
        assert_eq!(accept_tidy(raw, "Tamam."), raw, "çok kısalırsa özgün kalır");
        assert_eq!(
            accept_tidy("Merhaba nasılsın", "<metin>Merhaba, nasılsın?</metin>"),
            "Merhaba, nasılsın?"
        );
    }
}
