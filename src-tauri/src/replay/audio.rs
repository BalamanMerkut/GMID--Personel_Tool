//! Klip kaydının ses izleri: masaüstü (Discord hariç), mikrofon ve Discord ayrı ayrı. Her iz ffmpeg'e
//! adlı bir boruyla (named pipe) 48 kHz stereo 16 bit olarak gerçek zamanlı akar; o an ses yoksa (Discord
//! kapalı, mikrofon kapalı) sessizlik yazılır ki görüntüyle hizası kaymasın.
//!
//! Masaüstü ve Discord, Windows'un "süreç geri döngüsü" ile alınır (Windows 11 / Windows 10 20348+):
//! masaüstü = "Discord'un süreç ağacı hariç her şey", Discord = "yalnızca Discord". Bu yoksa masaüstü
//! eskisi gibi tüm sesi alır (Discord dahil) ve Discord izi sessiz kalır.

use std::collections::{HashMap, HashSet};

pub const RATE: u32 = 48_000;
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

pub fn pipe_name(tag: &str, s: Source) -> String {
    format!(
        r"\\.\pipe\gmid-tekrar-{}-{tag}-{}",
        std::process::id(),
        s as u8
    )
}

#[cfg(windows)]
pub use win::Tracks;

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::VecDeque;
    use std::fs::File;
    use std::io::Write;
    use std::os::windows::io::FromRawHandle;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Ref, HSTRING};
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, ActivateAudioInterfaceAsync,
        IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
        IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
        IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
        AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
        AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, PROCESS_LOOPBACK_MODE,
        PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        WAVEFORMATEX, WAVE_FORMAT_PCM,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING,
        PIPE_ACCESS_OUTBOUND,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IAgileObject, IAgileObject_Impl, BLOB, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Variant::VT_BLOB;

    const FRAME: usize = CHANNELS as usize;
    /// Yazıcı, sesin gelmesi için bu kadar geriden gelir (paket aralarında boşluk olmasın).
    const LAG: f64 = 0.06;
    /// Kuyrukta en çok bu kadar ses birikir (saatler arasındaki kayma); fazlası atılır.
    const MAX_QUEUE: usize = (RATE as usize) * FRAME / 3;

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

    fn discord_pid() -> Option<u32> {
        let procs: Vec<(u32, String)> = crate::games::procs::list()
            .into_iter()
            .map(|p| (p.pid, p.name))
            .collect();
        discord_root(&procs, &crate::games::procs::parents())
    }

    /// Kaynağın şu anki hedefi: masaüstünde hariç tutulacak, Discord'da alınacak süreç (0: yok).
    fn target_of(s: Source) -> u32 {
        match s {
            Source::Mic => 0,
            Source::Desktop => discord_pid().unwrap_or_else(std::process::id),
            Source::Discord => discord_pid().unwrap_or(0),
        }
    }

    /// Ayrı izler mümkün mü (süreç geri döngüsü bu Windows'ta var mı)?
    pub struct Shared {
        pub split: AtomicBool,
        stop: AtomicBool,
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

    fn run(pipe: HANDLE, s: Source, on: bool, shared: Arc<Shared>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            // ffmpeg boruyu açana kadar bekler (zaten bağlandıysa "hata" döner, sorun değil).
            let _ = ConnectNamedPipe(pipe, None);
            if shared.stop.load(Ordering::Relaxed) {
                let _ = CloseHandle(pipe);
                return;
            }
            let mut out = File::from_raw_handle(pipe.0 as _);
            let mut q: VecDeque<i16> = VecDeque::new();
            let mut cap = None;
            let mut checked = Instant::now() - Duration::from_secs(10);
            let t0 = Instant::now();
            let mut written: u64 = 0;
            let mut bytes: Vec<u8> = Vec::new();
            while !shared.stop.load(Ordering::Relaxed) {
                if on && checked.elapsed() >= Duration::from_secs(3) {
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
                let due = ((t0.elapsed().as_secs_f64() - LAG).max(0.0) * RATE as f64) as u64;
                let frames = due.saturating_sub(written) as usize;
                if frames > 0 {
                    bytes.clear();
                    let take = (frames * FRAME).min(q.len());
                    for v in q.drain(..take) {
                        bytes.extend_from_slice(&v.to_le_bytes());
                    }
                    bytes.resize(frames * FRAME * 2, 0);
                    if out.write_all(&bytes).is_err() {
                        break;
                    }
                    written += frames as u64;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Çalışan ses izleri; bırakılınca durur.
    pub struct Tracks {
        shared: Arc<Shared>,
        names: Vec<String>,
    }

    impl Tracks {
        /// Boruları açar (ffmpeg başlamadan önce) ve her iz için bir okuyucu başlatır.
        pub fn start(tag: &str, desktop: bool, mic: bool) -> Result<Tracks, String> {
            let shared = Arc::new(Shared {
                split: AtomicBool::new(true),
                stop: AtomicBool::new(false),
            });
            let mut names = Vec::new();
            for s in SOURCES {
                let name = pipe_name(tag, s);
                let h = unsafe {
                    CreateNamedPipeW(
                        &HSTRING::from(name.as_str()),
                        PIPE_ACCESS_OUTBOUND,
                        PIPE_TYPE_BYTE | PIPE_WAIT,
                        1,
                        1 << 16,
                        0,
                        0,
                        None,
                    )
                };
                if h.is_invalid() {
                    shared.stop.store(true, Ordering::Relaxed);
                    return Err("Ses için boru açılamadı".into());
                }
                let on = match s {
                    Source::Mic => mic,
                    _ => desktop,
                };
                let sh = shared.clone();
                // HANDLE Send değil: sayı olarak taşınır.
                let raw = h.0 as isize;
                std::thread::Builder::new()
                    .name(format!("klip-ses-{}", s.title()))
                    .spawn(move || run(HANDLE(raw as _), s, on, sh))
                    .map_err(|e| e.to_string())?;
                names.push(name);
            }
            Ok(Tracks { shared, names })
        }

        pub fn split(&self) -> bool {
            self.shared.split.load(Ordering::Relaxed)
        }
    }

    impl Drop for Tracks {
        fn drop(&mut self) {
            self.shared.stop.store(true, Ordering::Relaxed);
            // ffmpeg hiç bağlanmadıysa bekleyen okuyucu uyansın: boruya bir an kendimiz bağlanırız.
            for n in &self.names {
                unsafe {
                    if let Ok(h) = CreateFileW(
                        &HSTRING::from(n.as_str()),
                        GENERIC_READ.0,
                        FILE_SHARE_NONE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        None,
                    ) {
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
