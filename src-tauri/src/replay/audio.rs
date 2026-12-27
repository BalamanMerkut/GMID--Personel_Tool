// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Klip kaydının ses izleri: masaüstü (Discord hariç), mikrofon ve Discord ayrı ayrı. Her iz ffmpeg'e
//! yerel bir TCP bağlantısıyla (127.0.0.1; adlı borular ffmpeg'de "Invalid argument" veriyordu) 48 kHz stereo 16 bit olarak gerçek zamanlı akar; o an ses yoksa (Discord
//! kapalı, mikrofon kapalı) sessizlik yazılır ki görüntüyle hizası kaymasın.
//!
//! Masaüstü ve Discord, Windows'un "süreç geri döngüsü" ile alınır (Windows 11 / Windows 10 20348+):
//! masaüstü = "Discord'un süreç ağacı hariç her şey", Discord = "yalnızca Discord". Bu yoksa masaüstü
//! eskisi gibi tüm sesi alır (Discord dahil) ve Discord izi sessiz kalır.

use std::collections::{HashMap, HashSet, VecDeque};

pub const RATE: u32 = 48_000;
#[cfg_attr(not(windows), allow(dead_code))]
pub const CHANNELS: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Desktop,
    Mic,
    Discord,
}

pub const SOURCES: [Source; 3] = [Source::Desktop, Source::Mic, Source::Discord];

impl Source {
    pub fn title(self) -> &'static str {
        match self {
            Source::Desktop => "Masaüstü",
            Source::Mic => "Mikrofon",
            Source::Discord => "Discord",
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
const DISCORD: &[&str] = &["discord.exe", "discordptb.exe", "discordcanary.exe"];

/// Discord'un ana süreci (üst süreci Discord olmayan Discord): ağacı tüm alt süreçlerini (ses dahil) kapsar.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn discord_root(procs: &[(u32, String)], parents: &HashMap<u32, u32>) -> Option<u32> {
    let ids: HashSet<u32> = procs
        .iter()
        .filter(|(_, n)| DISCORD.contains(&n.as_str()))
        .map(|(p, _)| *p)
        .collect();
    let mut roots: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|p| !parents.get(p).is_some_and(|pp| ids.contains(pp)))
        .collect();
    roots.sort_unstable();
    roots.first().copied()
}

/// Bir izin yazma hızı: gelen ses, dosyadaki yeri duvar saatini gösterecek kadar (en çok %0,3, duyulmaz)
/// uzatılır ya da kısaltılır. Ses kartının saati bilgisayarınkinden hep biraz farklıdır; düzeltilmezse iz
/// saatler içinde görüntüden 0,2-0,3 sn kayıyordu. Paket gecikmesi kayma sayılmaz: pencerenin en küçük farkına
/// bakılır (gecikme farkı yalnız büyütür). Ses gerçekten yokken sessizlik yazılır.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
pub struct Akort {
    /// Son dört giriş karesi (kübik ara değer için) ve bir sonraki çıkışın aralarındaki yeri.
    son: [[f32; 2]; 4],
    yer: f64,
    /// Giriş karesi başına çıkıştaki değişim (0: olduğu gibi).
    oran: f64,
    /// Son ses paketinin geldiği an ve pencerenin başı (kare).
    son_paket: i64,
    pencere: i64,
    en_az: Option<i64>,
    atilacak: i64,
    bosta: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Akort {
    /// Bu kadar gecikme olağan (paket boyu).
    const HEDEF: i64 = RATE as i64 / 200;
    const PENCERE: i64 = RATE as i64;
    /// Paket bu kadar gelmezse ses yok sayılır.
    const BOSLUK: i64 = RATE as i64 / 5;
    /// Fark bundan büyükse (bilgisayar takıldı, ses kayboldu) yavaş yavaş değil hemen düzeltilir.
    const SERT: i64 = RATE as i64 * 6 / 100;
    const EN_COK: f64 = 0.003;

    /// `kuyruk`: gelen ses (stereo). `simdi`: duvar saatine göre yazılmış olması gereken kare. `yazilan`:
    /// şimdiye kadar yazılan. Yazılacaklar `cikti`ya eklenir; dönüş eklenen kare sayısı.
    pub fn yaz(
        &mut self,
        kuyruk: &mut VecDeque<i16>,
        simdi: i64,
        yazilan: i64,
        cikti: &mut Vec<i16>,
    ) -> i64 {
        let bas = cikti.len();
        let gelen = kuyruk.len() / 2;
        if gelen == 0 {
            if simdi - self.son_paket > Self::BOSLUK {
                self.bosta = true;
                let n = (simdi - yazilan - Self::HEDEF).max(0);
                cikti.resize(bas + n as usize * 2, 0);
                return n;
            }
            return 0;
        }
        if std::mem::take(&mut self.bosta) {
            self.pencere_ac(simdi);
        }
        self.son_paket = simdi;
        let at = self.atilacak.min(gelen as i64);
        self.atilacak -= at;
        kuyruk.drain(..at as usize * 2);
        let adim = 1.0 / (1.0 + self.oran);
        let mut it = kuyruk.drain(..(gelen - at as usize) * 2);
        while let (Some(l), Some(r)) = (it.next(), it.next()) {
            self.son.rotate_left(1);
            self.son[3] = [l as f32, r as f32];
            while self.yer < 1.0 {
                cikti.extend(self.ara());
                self.yer += adim;
            }
            self.yer -= 1.0;
        }
        drop(it);
        let mut n = ((cikti.len() - bas) / 2) as i64;
        let fark = simdi - yazilan - n;
        self.en_az = Some(self.en_az.map_or(fark, |e| e.min(fark)));
        if simdi - self.pencere >= Self::PENCERE {
            let kayma = self.en_az.unwrap_or(fark) - Self::HEDEF;
            if kayma > Self::SERT {
                cikti.resize(cikti.len() + kayma as usize * 2, 0);
                n += kayma;
                self.oran = 0.0;
            } else if kayma < -Self::SERT {
                self.atilacak = -kayma;
                self.oran = 0.0;
            } else {
                // Kalan fark yaklaşık 10 sn'de kapanır.
                self.oran =
                    (kayma as f64 / (10.0 * RATE as f64)).clamp(-Self::EN_COK, Self::EN_COK);
            }
            self.pencere_ac(simdi);
        }
        n
    }

    fn pencere_ac(&mut self, simdi: i64) {
        self.pencere = simdi;
        self.en_az = None;
    }

    /// Dört kare arasından kübik (Catmull-Rom) ara değer; `yer` 0 iken ikinci karenin kendisi.
    fn ara(&self) -> [i16; 2] {
        let t = self.yer as f32;
        std::array::from_fn(|k| {
            let [a, b, c, d] = self.son.map(|x| x[k]);
            let v = b + 0.5
                * t
                * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            v.round().clamp(-32768.0, 32767.0) as i16
        })
    }
}

/// ffmpeg'in bağlanacağı adres.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn url(port: u16) -> String {
    format!("tcp://127.0.0.1:{port}")
}

/// ffmpeg bağlanana kadar bekler (durdurulursa ya da 20 sn'de gelmezse `None`).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn accept(
    l: &std::net::TcpListener,
    stop: &std::sync::atomic::AtomicBool,
) -> Option<std::net::TcpStream> {
    use std::time::{Duration, Instant};
    l.set_nonblocking(true).ok()?;
    let started = Instant::now();
    while !stop.load(std::sync::atomic::Ordering::Relaxed)
        && started.elapsed() < Duration::from_secs(20)
    {
        match l.accept() {
            Ok((c, _)) => {
                c.set_nonblocking(false).ok()?;
                let _ = c.set_nodelay(true);
                return Some(c);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(_) => return None,
        }
    }
    None
}

#[cfg(windows)]
pub use win::{kendi_dongusu, Mic, Tracks};

#[cfg(windows)]
mod win {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Ref, HSTRING};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, ActivateAudioInterfaceAsync,
        IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
        IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
        IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
        AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
        AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, PROCESS_LOOPBACK_MODE,
        PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        WAVEFORMATEX, WAVE_FORMAT_PCM,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, IAgileObject, IAgileObject_Impl, BLOB,
        CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::System::Variant::VT_BLOB;

    const FRAME: usize = CHANNELS as usize;
    /// Kuyrukta en çok bu kadar ses birikir (ffmpeg takılırsa); fazlası atılır.
    const MAX_QUEUE: usize = (RATE as usize) * FRAME * 2;

    /// Windows'un bizim için tuttuğu ses (100 ns): bilgisayar 1 sn takılsa da kayıp olmasın.
    const TAMPON: i64 = 10_000_000;

    fn format() -> WAVEFORMATEX {
        WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS as u16,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * CHANNELS * 2,
            nBlockAlign: (CHANNELS * 2) as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        }
    }

    struct Capture {
        _client: IAudioClient,
        cap: IAudioCaptureClient,
        /// Süreç geri döngüsünde hedef (değişirse yeniden açılır).
        target: u32,
    }

    #[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
    struct Done(Mutex<Option<mpsc::Sender<()>>>);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
        fn ActivateCompleted(
            &self,
            _op: Ref<IActivateAudioInterfaceAsyncOperation>,
        ) -> windows::core::Result<()> {
            if let Some(tx) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = tx.send(());
            }
            Ok(())
        }
    }

    impl IAgileObject_Impl for Done_Impl {}

    /// Süreç geri döngüsü: `pid`'in ağacının sesi (ya da `exclude` ise o ağaç hariç her şey).
    unsafe fn process_loopback(
        pid: u32,
        mode: PROCESS_LOOPBACK_MODE,
    ) -> Result<IAudioClient, String> {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: mode,
                },
            },
        };
        let pv = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    wReserved1: 0,
                    wReserved2: 0,
                    wReserved3: 0,
                    Anonymous: PROPVARIANT_0_0_0 {
                        blob: BLOB {
                            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                            pBlobData: &mut params as *mut _ as *mut u8,
                        },
                    },
                }),
            },
        };
        let (tx, rx) = mpsc::channel();
        let done: IActivateAudioInterfaceCompletionHandler = Done(Mutex::new(Some(tx))).into();
        let op = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&pv),
            &done,
        )
        .map_err(|e| format!("süreç sesi açılamadı: {e}"))?;
        // PROPVARIANT'ın kendi Drop'u blob'u serbest bırakmaya kalkmasın (bellek bizim).
        std::mem::forget(pv);
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "süreç sesi yanıt vermedi".to_string())?;
        let mut hr = windows::core::HRESULT(0);
        let mut unk = None;
        op.GetActivateResult(&mut hr, &mut unk)
            .map_err(|e| e.to_string())?;
        hr.ok().map_err(|e| format!("süreç sesi: {e}"))?;
        let client: IAudioClient = unk
            .ok_or("süreç sesi boş döndü")?
            .cast()
            .map_err(|e| e.to_string())?;
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                TAMPON,
                0,
                &format(),
                None,
            )
            .map_err(|e| format!("süreç sesi başlatılamadı: {e}"))?;
        Ok(client)
    }

    /// GMID'in (ve alt süreçlerinin) çaldığı her şey, stereo 16 bit.
    pub fn kendi_dongusu() -> Result<(IAudioClient, IAudioCaptureClient), String> {
        unsafe {
            let c = process_loopback(
                std::process::id(),
                PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            )?;
            let cap = c.GetService().map_err(|e| e.to_string())?;
            c.Start().map_err(|e| e.to_string())?;
            Ok((c, cap))
        }
    }

    /// Klasik geri döngü: varsayılan çıkışın tamamı (Discord dahil).
    unsafe fn endpoint(capture: bool) -> Result<IAudioClient, String> {
        let en: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = if capture {
            kayit_mikrofonu(&en).ok_or("mikrofon yok")?.0
        } else {
            en.GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?
        };
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | if capture {
                Default::default()
            } else {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            };
        client
            .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, TAMPON, 0, &format(), None)
            .map_err(|e| e.to_string())?;
        Ok(client)
    }

    /// Yalnız süreç adları ve üst süreçler (yol okunmaz: her süreci açmak pahalı).
    fn discord_pid() -> Option<u32> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        let mut procs = Vec::new();
        let mut parents = HashMap::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ok = Process32FirstW(snap, &mut e).is_ok();
            while ok {
                let len = e
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase();
                parents.insert(e.th32ProcessID, e.th32ParentProcessID);
                procs.push((e.th32ProcessID, name));
                ok = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = CloseHandle(snap);
        }
        discord_root(&procs, &parents)
    }

    /// Windows'un şu anki varsayılan mikrofonu.
    unsafe fn varsayilan(en: &IMMDeviceEnumerator) -> Option<(IMMDevice, String)> {
        let dev = en.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        let p = dev.GetId().ok()?;
        let id = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        Some((dev, id))
    }

    unsafe fn ad(dev: &IMMDevice) -> String {
        dev.OpenPropertyStore(STGM_READ)
            .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
            .map(|v| v.to_string())
            .unwrap_or_default()
    }

    /// Klibin mikrofonu: Windows'un varsayılanı; o sanal kabloysa Ses Paneli'nin açtığı gerçek mikrofon
    /// (kabloda çalan sesler de var, onlar masaüstü izinde zaten duyuluyor).
    unsafe fn kayit_mikrofonu(en: &IMMDeviceEnumerator) -> Option<(IMMDevice, String)> {
        let v = varsayilan(en)?;
        if crate::soundpad::is_virtual(&ad(&v.0)) {
            if let Some(id) = crate::soundpad::acik_mikrofon() {
                if let Ok(d) = en.GetDevice(&HSTRING::from(id.as_str())) {
                    return Some((d, id));
                }
            }
        }
        Some(v)
    }

    /// Klip mikrofonunun kimliğinden sayı: kullanıcı başka mikrofona geçince değişir (0: mikrofon yok).
    fn mikrofon_no() -> u32 {
        use std::hash::{Hash, Hasher};
        unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .ok()
                .and_then(|en| kayit_mikrofonu(&en))
                .map_or(0, |(_, id)| {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    id.hash(&mut h);
                    h.finish() as u32 | 1
                })
        }
    }

    /// Kaynağın şu anki hedefi: varsayılan mikrofon; masaüstünde hariç tutulacak, Discord'da alınacak süreç (0: yok).
    fn target_of(s: Source) -> u32 {
        match s {
            Source::Mic => mikrofon_no(),
            Source::Desktop => discord_pid().unwrap_or_else(std::process::id),
            Source::Discord => discord_pid().unwrap_or(0),
        }
    }

    /// Ayrı izler mümkün mü (süreç geri döngüsü bu Windows'ta var mı)?
    pub struct Shared {
        pub split: AtomicBool,
        stop: AtomicBool,
        /// Sesin 0. saniyesi: ilk bağlanan izin anı. Sonra bağlananlar aradaki süre kadar sessizlikle
        /// başlar (üç iz aynı zamanda olsun).
        zero: std::sync::Mutex<Option<Instant>>,
    }

    /// Varsayılan mikrofon, sesli komut için: sesle yazmadaki gibi 16 kHz tek kanal (Windows dönüştürür).
    pub struct Mic {
        _client: IAudioClient,
        cap: IAudioCaptureClient,
        en: IMMDeviceEnumerator,
        kimlik: String,
        pub ad: String,
    }

    impl Mic {
        pub fn open() -> Result<Mic, String> {
            let hata = |e: windows::core::Error| {
                if e.code().0 as u32 == 0x8007_0005 {
                    "Mikrofon izni yok: Windows Ayarlar → Gizlilik → Mikrofon".to_string()
                } else {
                    format!("Mikrofon açılamadı: {e}")
                }
            };
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let en: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(hata)?;
                let (dev, kimlik) = varsayilan(&en).ok_or("Mikrofon bulunamadı")?;
                let ad = ad(&dev);
                let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(hata)?;
                let fmt = WAVEFORMATEX {
                    wFormatTag: WAVE_FORMAT_PCM as u16,
                    nChannels: 1,
                    nSamplesPerSec: 16_000,
                    nAvgBytesPerSec: 32_000,
                    nBlockAlign: 2,
                    wBitsPerSample: 16,
                    cbSize: 0,
                };
                // 1 sn'lik tampon: bilgisayar çok yoğunken de ses kopmasın.
                client
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                        10_000_000,
                        0,
                        &fmt,
                        None,
                    )
                    .map_err(hata)?;
                let cap: IAudioCaptureClient = client.GetService().map_err(hata)?;
                client.Start().map_err(hata)?;
                Ok(Mic {
                    _client: client,
                    cap,
                    en,
                    kimlik,
                    ad,
                })
            }
        }

        /// Kullanıcı Windows'ta başka mikrofona mı geçti (kulaklık taktı)? Eski mikrofon çalışmayı sürdürdüğü
        /// için bu kendiliğinden anlaşılmaz.
        pub fn degisti(&self) -> bool {
            unsafe { varsayilan(&self.en) }.is_some_and(|(_, id)| id != self.kimlik)
        }

        /// Gelenleri ekler; mikrofon koptuysa `false`.
        pub fn read(&self, out: &mut Vec<i16>) -> bool {
            unsafe {
                loop {
                    match self.cap.GetNextPacketSize() {
                        Ok(0) => return true,
                        Ok(_) => {}
                        Err(_) => return false,
                    }
                    let mut data = std::ptr::null_mut();
                    let (mut frames, mut flags) = (0u32, 0u32);
                    if self
                        .cap
                        .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                        .is_err()
                    {
                        return false;
                    }
                    let n = frames as usize;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        out.resize(out.len() + n, 0);
                    } else {
                        out.extend_from_slice(std::slice::from_raw_parts(data as *const i16, n));
                    }
                    let _ = self.cap.ReleaseBuffer(frames);
                }
            }
        }
    }

    unsafe fn open(s: Source, target: u32, shared: &Shared) -> Option<Capture> {
        let client = match s {
            Source::Mic => endpoint(true).ok()?,
            Source::Discord => {
                if target == 0 || !shared.split.load(Ordering::Relaxed) {
                    return None;
                }
                process_loopback(target, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE).ok()?
            }
            Source::Desktop => {
                match process_loopback(target, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE) {
                    Ok(c) => c,
                    Err(e) => {
                        if shared.split.swap(false, Ordering::Relaxed) {
                            crate::log!("Klip kaydı: Discord sesi ayrılamıyor ({e}); masaüstü tüm sesi alıyor");
                        }
                        endpoint(false).ok()?
                    }
                }
            }
        };
        let cap: IAudioCaptureClient = client.GetService().ok()?;
        client.Start().ok()?;
        Some(Capture {
            _client: client,
            cap,
            target,
        })
    }

    /// Gelen paketleri kuyruğa alır; hata olursa (cihaz değişti) `false`.
    unsafe fn drain(c: &Capture, q: &mut VecDeque<i16>) -> bool {
        loop {
            match c.cap.GetNextPacketSize() {
                Ok(0) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            if c.cap
                .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                .is_err()
            {
                return false;
            }
            let n = frames as usize * FRAME;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                q.extend(std::iter::repeat(0i16).take(n));
            } else {
                q.extend(std::slice::from_raw_parts(data as *const i16, n));
            }
            let _ = c.cap.ReleaseBuffer(frames);
            if q.len() > MAX_QUEUE {
                let extra = q.len() - MAX_QUEUE;
                q.drain(..extra);
            }
        }
    }

    fn run(l: std::net::TcpListener, s: Source, on: bool, shared: Arc<Shared>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Some(mut out) = accept(&l, &shared.stop) else {
                return;
            };
            drop(l);
            let mut q: VecDeque<i16> = VecDeque::new();
            let mut cap = None;
            let mut checked = Instant::now() - Duration::from_secs(10);
            let t0 = *shared
                .zero
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_or_insert_with(Instant::now);
            let late = (t0.elapsed().as_secs_f64() * RATE as f64) as usize;
            if out.write_all(&vec![0u8; late * FRAME * 2]).is_err() {
                return;
            }
            let mut written: i64 = late as i64;
            let mut akort = Akort::default();
            let mut ses: Vec<i16> = Vec::new();
            let mut bytes: Vec<u8> = Vec::new();
            while !shared.stop.load(Ordering::Relaxed) {
                // Mikrofon kopunca ya da değişince, Discord açılıp kapanınca 5 sn içinde yeniden bağlanır.
                let every = if cap.is_none() { 3 } else { 5 };
                if on && checked.elapsed() >= Duration::from_secs(every) {
                    checked = Instant::now();
                    let t = target_of(s);
                    let stale = cap.as_ref().is_some_and(|c: &Capture| c.target != t);
                    if cap.is_none() || stale {
                        cap = open(s, t, &shared);
                    }
                }
                if let Some(c) = &cap {
                    if !drain(c, &mut q) {
                        cap = None;
                    }
                }
                // Ses Paneli'nin kabloya yazdığı konuşma masaüstü sesine de karışıyorsa mikrofon izi susar:
                // yoksa ses klipte iki kere duyulur.
                if s == Source::Mic
                    && shared.split.load(Ordering::Relaxed)
                    && crate::soundpad::sesim_masaustunde()
                {
                    q.clear();
                }
                let due = (t0.elapsed().as_secs_f64() * RATE as f64) as i64;
                ses.clear();
                let n = akort.yaz(&mut q, due, written, &mut ses);
                if n > 0 {
                    bytes.clear();
                    bytes.extend(ses.iter().flat_map(|v| v.to_le_bytes()));
                    if out.write_all(&bytes).is_err() {
                        break;
                    }
                    written += n;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Çalışan ses izleri; bırakılınca durur.
    pub struct Tracks {
        shared: Arc<Shared>,
    }

    impl Tracks {
        /// Her iz için bir yerel bağlantı noktası açar (ffmpeg başlamadan önce) ve okuyucuyu başlatır.
        /// ffmpeg'e verilecek adresler (masaüstü, mikrofon, Discord sırasıyla).
        pub fn start(desktop: bool, mic: bool) -> Result<(Tracks, Vec<String>), String> {
            let shared = Arc::new(Shared {
                split: AtomicBool::new(true),
                stop: AtomicBool::new(false),
                zero: std::sync::Mutex::new(None),
            });
            let mut urls = Vec::new();
            for s in SOURCES {
                let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| {
                    shared.stop.store(true, Ordering::Relaxed);
                    format!("ses bağlantısı açılamadı: {e}")
                })?;
                urls.push(url(l.local_addr().map_err(|e| e.to_string())?.port()));
                let on = match s {
                    Source::Mic => mic,
                    _ => desktop,
                };
                let sh = shared.clone();
                std::thread::Builder::new()
                    .name(format!("klip-ses-{}", s.title()))
                    .spawn(move || run(l, s, on, sh))
                    .map_err(|e| e.to_string())?;
            }
            Ok((Tracks { shared }, urls))
        }

        pub fn split(&self) -> bool {
            self.shared.split.load(Ordering::Relaxed)
        }

        /// Sesin 0. saniyesinin anı (ffmpeg bağlanınca belli olur; en çok 3 sn beklenir).
        pub fn zero(&self) -> Option<Instant> {
            let started = Instant::now();
            loop {
                if let Some(z) = *self.shared.zero.lock().unwrap_or_else(|e| e.into_inner()) {
                    return Some(z);
                }
                if started.elapsed() > Duration::from_secs(3) {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    impl Drop for Tracks {
        fn drop(&mut self) {
            self.shared.stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sahte ses kartı: saati `ppm` kadar farklı, her gerçek saniyenin başında bir vuruş. `yok(t)`: o an ses
    /// akmıyor. Dönüş: her vuruş için (gerçek an, dosyadaki yerinin ondan farkı ms; eksi: erken).
    fn dene(
        sure: f64,
        ppm: f64,
        gec: impl Fn(f64) -> f64,
        yok: impl Fn(f64) -> bool,
    ) -> Vec<(f64, f64)> {
        let r = RATE as f64;
        let (mut akort, mut q, mut cikti) = (Akort::default(), VecDeque::new(), Vec::new());
        let (mut t, mut yazilan, mut uretilen, mut tur) = (0.0f64, 0i64, 0i64, 0u32);
        let mut vuruslar = Vec::new();
        while t < sure {
            tur += 1;
            t += [0.0101, 0.0156, 0.0163][tur as usize % 3];
            // 10 ms'lik paketler; en son biten paketin sesi gelir.
            let hazir = ((t - gec(t)) * r * (1.0 + ppm / 1e6) / 480.0).floor() as i64 * 480;
            while uretilen < hazir {
                let an = uretilen as f64 / (r * (1.0 + ppm / 1e6));
                if !yok(an) {
                    let v = if (an + 1e-7).fract() * r < 1.5 {
                        20000
                    } else {
                        0
                    };
                    q.extend([v, v]);
                }
                uretilen += 1;
            }
            cikti.clear();
            let n = akort.yaz(&mut q, (t * r) as i64, yazilan, &mut cikti);
            assert_eq!(n as usize * 2, cikti.len());
            for (i, k) in cikti.chunks(2).enumerate() {
                if k[0] > 9000 {
                    let an = (yazilan + i as i64) as f64 / r;
                    let fark = (an - an.round()) * 1000.0;
                    if vuruslar
                        .last()
                        .map_or(true, |(b, _): &(f64, f64)| an - b > 0.5)
                    {
                        vuruslar.push((an, fark));
                    }
                }
            }
            yazilan += n;
        }
        vuruslar
    }

    #[test]
    fn ses_saatler_sonra_da_kaymaz() {
        for ppm in [-400.0, -80.0, 80.0, 400.0] {
            let v = dene(400.0, ppm, |_| 0.0, |_| false);
            assert!(v.len() >= 398, "{ppm}: {} vuruş", v.len());
            let en = v.iter().skip(5).map(|x| x.1.abs()).fold(0.0, f64::max);
            assert!(en < 15.0, "{ppm} ppm: {en} ms");
        }
    }

    #[test]
    fn geciken_paket_kayma_sayilmaz_kaybolan_ses_hemen_duzelir() {
        // Her 3 sn'de bir paketler 120 ms geç gelir: yeri değişmez.
        let v = dene(
            120.0,
            50.0,
            |t| if t % 3.0 < 0.2 { 0.12 } else { 0.0 },
            |_| false,
        );
        assert!(v.iter().skip(5).all(|x| x.1.abs() < 15.0), "{v:?}");
        // 20. saniyede 0,15 sn ses kayboldu (bilgisayar takıldı): 2 sn sonra yeniden yerinde.
        let v = dene(60.0, 0.0, |_| 0.0, |t| (20.3..20.45).contains(&t));
        assert!(
            v.iter().filter(|x| x.0 > 22.5).all(|x| x.1.abs() < 15.0),
            "{v:?}"
        );
    }

    #[test]
    fn susup_baslayan_ses_yerinde_baslar() {
        // Oyun sesi 7,3 sn'de bir 2,1 sn hiç akmaz.
        let v = dene(300.0, 80.0, |_| 0.0, |t| t % 7.3 < 2.1);
        assert!(v.len() > 200);
        let en = v.iter().map(|x| x.1.abs()).fold(0.0, f64::max);
        assert!(en < 25.0, "{en} ms");
    }

    #[test]
    fn duzgun_ses_oldugu_gibi_gecer() {
        let mut a = Akort::default();
        let giris: Vec<i16> = (0..4800).map(|i| (i * 7 % 20011) as i16 - 10000).collect();
        let mut q: VecDeque<i16> = giris.iter().copied().collect();
        let mut c = Vec::new();
        assert_eq!(a.yaz(&mut q, 2400, 0, &mut c), 2400);
        // Ara değer için iki kare gecikme.
        assert_eq!(c[4..], giris[..4796]);
    }

    #[test]
    fn discord_root_is_the_parent() {
        let procs = vec![
            (10, "update.exe".to_string()),
            (20, "discord.exe".to_string()),
            (21, "discord.exe".to_string()),
            (22, "discord.exe".to_string()),
            (30, "chrome.exe".to_string()),
        ];
        let parents: HashMap<u32, u32> = [(20, 10), (21, 20), (22, 20), (30, 1)].into();
        assert_eq!(discord_root(&procs, &parents), Some(20));
        assert_eq!(discord_root(&procs[4..], &parents), None);
    }
}
