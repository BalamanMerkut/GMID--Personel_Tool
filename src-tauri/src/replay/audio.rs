// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Klip kaydının ses izleri: masaüstü (Discord hariç), mikrofon ve Discord ayrı ayrı. Her iz ffmpeg'e
//! yerel bir TCP bağlantısıyla (127.0.0.1; adlı borular ffmpeg'de "Invalid argument" veriyordu) 48 kHz stereo 16 bit olarak gerçek zamanlı akar; o an ses yoksa (Discord
//! kapalı, mikrofon kapalı) sessizlik yazılır ki görüntüyle hizası kaymasın.
//!
//! Masaüstü ve Discord, Windows'un "süreç geri döngüsü" ile alınır (Windows 11 / Windows 10 20348+):
//! masaüstü = "Discord'un süreç ağacı hariç her şey", Discord = "yalnızca Discord". Bu yoksa masaüstü
//! eskisi gibi tüm sesi alır (Discord dahil) ve Discord izi sessiz kalır.

use std::collections::{HashMap, HashSet};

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

/// Bu turda ne yazılacağı (çerçeve = stereo örnek çifti). `deficit`: duvar saatine göre yazılması gereken
/// ile yazılan arasındaki fark. Gelen ses olduğu gibi yazılır (paket gecikmelerinde araya sessizlik
/// konmaz: "blip" patlamaları buradan geliyordu); sessizlik yalnız ses gerçekten yokken (kaynak sustu,
/// Discord kapalı) eklenir. Ses saati duvar saatinden hızlı giderse fazlası atılır.
/// Dönüş: (kuyruktan alınacak, atılacak, eklenecek sessizlik).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pace(queued: usize, deficit: i64) -> (usize, usize, usize) {
    const R: i64 = RATE as i64;
    let gap = R / 5; // 0,2 sn
    let ahead = R / 4; // 0,25 sn
    if queued == 0 {
        let pad = if deficit > gap { deficit - R / 20 } else { 0 };
        return (0, 0, pad.max(0) as usize);
    }
    let after = deficit - queued as i64;
    let drop = if after < -ahead {
        ((-after) - R / 10).min(queued as i64)
    } else {
        0
    };
    (queued - drop as usize, drop as usize, 0)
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
pub use win::{Mic, Tracks};

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::VecDeque;
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Ref};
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
                2_000_000,
                0,
                &format(),
                None,
            )
            .map_err(|e| format!("süreç sesi başlatılamadı: {e}"))?;
        Ok(client)
    }

    /// Klasik geri döngü: varsayılan çıkışın tamamı (Discord dahil).
    unsafe fn endpoint(capture: bool) -> Result<IAudioClient, String> {
        let en: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = en
            .GetDefaultAudioEndpoint(if capture { eCapture } else { eRender }, eConsole)
            .map_err(|e| e.to_string())?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | if capture {
                Default::default()
            } else {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            };
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                2_000_000,
                0,
                &format(),
                None,
            )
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

    /// Varsayılan mikrofonun kimliğinden sayı: kullanıcı başka mikrofona geçince değişir (0: mikrofon yok).
    fn mikrofon_no() -> u32 {
        use std::hash::{Hash, Hasher};
        unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .ok()
                .and_then(|en| varsayilan(&en))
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
                let ad = dev
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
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
                let due = (t0.elapsed().as_secs_f64() * RATE as f64) as i64;
                let (take, drop, pad) = pace(q.len() / FRAME, due - written);
                q.drain(..drop * FRAME);
                let frames = take + pad;
                if frames > 0 {
                    bytes.clear();
                    for v in q.drain(..take * FRAME) {
                        bytes.extend_from_slice(&v.to_le_bytes());
                    }
                    bytes.resize(frames * FRAME * 2, 0);
                    if out.write_all(&bytes).is_err() {
                        break;
                    }
                    written += frames as i64;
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

    #[test]
    fn pacing_keeps_real_sound_and_fills_only_real_gaps() {
        let r = RATE as i64;
        // Paket biraz geç geldi: araya sessizlik konmaz, gelen yazılır.
        assert_eq!(pace(0, r / 20), (0, 0, 0));
        assert_eq!(pace(480, r / 20), (480, 0, 0));
        // Ses hiç yok (kaynak sustu): sessizlik eklenir.
        assert_eq!(pace(0, r / 2), (0, 0, (r / 2 - r / 20) as usize));
        // Ses saati hızlı: fazlası atılır, 0,1 sn önde kalır.
        let (take, drop, pad) = pace(r as usize, r / 2);
        assert_eq!(pad, 0);
        assert_eq!(take + drop, r as usize);
        assert_eq!(r / 2 - take as i64, -r / 10);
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
