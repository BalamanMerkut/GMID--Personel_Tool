// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ses Paneli motoru (WASAPI): gerçek mikrofon + çalan sesler → sanal kablo; çalan sesler → kulaklık.
//! Bütün ses nesneleri bu iş parçacığında yaşar; dışarıyla yalnız komut kanalıyla konuşulur.
#![allow(non_snake_case)]

use super::sizinti;
use super::{
    is_virtual, konusma_yaz, to_i16, Cmd, Devices, Endpoint, Konusma, Levels, Voice, ACIK_MIKROFON,
    RATE,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::core::{w, Result as WinResult, GUID, HSTRING};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, EDataFlow, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED, AUDCLNT_E_UNSUPPORTED_FORMAT, AUDCLNT_SHAREMODE_EXCLUSIVE,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, DEVICE_STATE_ACTIVE, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;

/// Motorla dış dünya arasında paylaşılanlar.
pub struct Shared {
    pub playing: Arc<Mutex<Vec<String>>>,
    pub alive: Arc<AtomicBool>,
    pub error: Arc<Mutex<Option<String>>>,
    pub app: AppHandle,
}

/// Kablo ve kulaklık arabelleğinde tutulan ses (gecikme ≈ bu kadar).
const TARGET_MS: u32 = 40;
/// Mikrofon kuyruğu bundan uzarsa (saatler kayınca) baştan kırpılır.
const MIC_MAX_MS: u32 = 120;
const MIC_KEEP_MS: u32 = 40;

fn frames(ms: u32) -> usize {
    (RATE / 1000 * ms) as usize
}

fn format(channels: u16) -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: channels,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2 * channels as u32,
        nBlockAlign: 2 * channels,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

fn enumerator() -> WinResult<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

unsafe fn device_id(dev: &IMMDevice) -> WinResult<String> {
    let p = dev.GetId()?;
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    Ok(s)
}

unsafe fn friendly_name(dev: &IMMDevice) -> WinResult<String> {
    let store = dev.OpenPropertyStore(STGM_READ)?;
    Ok(store.GetValue(&PKEY_Device_FriendlyName)?.to_string())
}

fn list(en: &IMMDeviceEnumerator, flow: EDataFlow) -> WinResult<Vec<Endpoint>> {
    unsafe {
        let default = en
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| device_id(&d).ok());
        let coll = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..coll.GetCount()? {
            let dev = coll.Item(i)?;
            let id = device_id(&dev)?;
            let name = friendly_name(&dev).unwrap_or_else(|_| "Adsız cihaz".into());
            out.push(Endpoint {
                is_default: default.as_deref() == Some(id.as_str()),
                virtual_cable: is_virtual(&name),
                id,
                name,
            });
        }
        Ok(out)
    }
}

pub fn devices() -> WinResult<Devices> {
    let en = enumerator()?;
    let outputs = list(&en, eRender)?;
    let inputs = list(&en, eCapture)?;
    // Önce VB-CABLE'ın kendi girişi, yoksa Voicemeeter'ınki.
    let cable = outputs
        .iter()
        .find(|d| d.name.to_lowercase().contains("cable input"))
        .or_else(|| outputs.iter().find(|d| d.virtual_cable))
        .cloned();
    let cable_mic = match &cable {
        Some(c) if c.name.to_lowercase().contains("voicemeeter") => {
            "VoiceMeeter Output".to_string()
        }
        Some(_) => "CABLE Output".to_string(),
        None => String::new(),
    };
    let default_out = outputs.iter().find(|d| d.is_default);
    Ok(Devices {
        cable,
        cable_mic,
        default_output_is_cable: default_out.is_some_and(|d| d.virtual_cable),
        default_output_name: default_out.map(|d| d.name.clone()).unwrap_or_default(),
        default_input_is_cable: inputs.iter().any(|d| d.is_default && d.virtual_cable),
        inputs,
    })
}

/// Açılmış bir akış.
struct Stream {
    client: IAudioClient,
    size: u32,
    /// Örnek başına bayt (paylaşımlı kipte hep 2).
    bayt: usize,
    /// Aygıt yalnız GMID'in: başka hiçbir kayda karışmaz.
    ozel: bool,
}

unsafe fn open(dev: &IMMDevice, channels: u16) -> WinResult<Stream> {
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
    client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
        // 100 ms: Windows bundan küçük de verebilir; doldurma hedefi TARGET_MS.
        1_000_000,
        0,
        &format(channels),
        None,
    )?;
    let size = client.GetBufferSize()?;
    Ok(Stream {
        client,
        size,
        bayt: 2,
        ozel: false,
    })
}

/// Aygıtı özel kullanımda açar: ses Windows'un karıştırıcısından geçmez, bu yüzden klibin ve Discord yayınının
/// topladığı masaüstü sesine girmez. Biçim aygıtın kabul ettiği olmalı (dönüştürme yok).
unsafe fn open_ozel(dev: &IMMDevice) -> WinResult<Stream> {
    const PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
    let ac = || dev.Activate::<IAudioClient>(CLSCTX_ALL, None);
    let mut client = ac()?;
    let bicim = |kap: u16, dolu: u16| WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: 0xFFFE,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2 * kap as u32 / 8,
            nBlockAlign: 2 * kap / 8,
            wBitsPerSample: kap,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: dolu,
        },
        dwChannelMask: 3,
        SubFormat: PCM,
    };
    let (kap, f) = [(16, 16), (32, 24), (32, 32), (24, 24)]
        .into_iter()
        .map(|(kap, dolu)| (kap, bicim(kap, dolu)))
        .find(|(_, f)| {
            client
                .IsFormatSupported(
                    AUDCLNT_SHAREMODE_EXCLUSIVE,
                    (f as *const WAVEFORMATEXTENSIBLE).cast(),
                    None,
                )
                .is_ok()
        })
        .ok_or_else(|| windows::core::Error::from(AUDCLNT_E_UNSUPPORTED_FORMAT))?;
    let mut sure = 1_000_000i64;
    for son in [false, true] {
        match client.Initialize(
            AUDCLNT_SHAREMODE_EXCLUSIVE,
            0,
            sure,
            0,
            (&f as *const WAVEFORMATEXTENSIBLE).cast(),
            None,
        ) {
            Ok(()) => break,
            // Aygıt tamponu belli bir kat ister: söylediği boyla yeniden açılır.
            Err(e) if !son && e.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
                let n = client.GetBufferSize()? as i64;
                sure = (n * 10_000_000 + RATE as i64 / 2) / RATE as i64;
                client = ac()?;
            }
            Err(e) => return Err(e),
        }
    }
    let size = client.GetBufferSize()?;
    Ok(Stream {
        client,
        size,
        bayt: kap as usize / 8,
        ozel: true,
    })
}

/// Özel kullanımın denemesi: motor kabloya yazdığını buraya da koyar, ölçüm karşılaştırır.
#[derive(Default)]
struct Olcum {
    yazilan: Mutex<VecDeque<f32>>,
    /// Ölçüm sonucu (`Konusma`; `Yok`: daha belli değil).
    sonuc: AtomicU8,
    /// Özel kullanımda ses kablonun öbür ucuna ulaşmıyor: paylaşımlıya dönülmeli.
    ulasmiyor: AtomicBool,
    dur: AtomicBool,
}

/// Bırakılınca ölçüm de durur.
struct Olcen(Arc<Olcum>);

impl Drop for Olcen {
    fn drop(&mut self) {
        self.0.dur.store(true, Ordering::Relaxed);
    }
}

fn ekle(q: &mut VecDeque<f32>, s: impl Iterator<Item = f32>) {
    q.extend(s);
    let en_cok = RATE as usize * sizinti::SURE * 5 / 4;
    if q.len() > en_cok {
        q.drain(..q.len() - en_cok);
    }
}

unsafe fn topla(cap: &IAudioCaptureClient, kanal: usize, q: &mut VecDeque<f32>) -> WinResult<()> {
    while cap.GetNextPacketSize()? > 0 {
        let mut data: *mut u8 = std::ptr::null_mut();
        let (mut n, mut flags) = (0u32, 0u32);
        cap.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
        if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
            ekle(q, std::iter::repeat(0.0).take(n as usize));
        } else {
            let s = std::slice::from_raw_parts(data as *const i16, n as usize * kanal);
            ekle(q, s.chunks_exact(kanal).map(|c| c[0] as f32 / 32768.0));
        }
        cap.ReleaseBuffer(n)?;
    }
    Ok(())
}

/// İlk konuşmada iki şeye bakar, sonra biter: ses kablonun öbür ucuna ulaşıyor mu, masaüstü sesine karışıyor mu.
unsafe fn olc(o: &Olcum, ozel: bool, app: &AppHandle) -> Result<(), String> {
    let yazi = |e: windows::core::Error| e.to_string();
    let en = enumerator().map_err(yazi)?;
    let uc = list(&en, eCapture)
        .map_err(yazi)?
        .into_iter()
        .find(|d| d.name.to_lowercase().contains("cable output"))
        .and_then(|d| en.GetDevice(&HSTRING::from(d.id.as_str())).ok())
        .and_then(|d| {
            let s = open(&d, 1).ok()?;
            let c: IAudioCaptureClient = s.client.GetService().ok()?;
            s.client.Start().ok()?;
            Some((s, c))
        });
    let dongu = crate::replay::audio::kendi_dongusu();
    if let Err(e) = &dongu {
        crate::log!("Ses Paneli: masaüstü sesi denetlenemedi ({e})");
    }
    let (mut ucta, mut masaustu) = (VecDeque::new(), VecDeque::new());
    let (mut var, mut yok, mut karisan, mut temiz) = (0, 0, 0, 0);
    // Karşılaştırma iki yakalama da açıkken yazılanla yapılır.
    o.yazilan.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let mut bakis = std::time::Instant::now();
    while !o.dur.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(25));
        if let Some((_, c)) = &uc {
            topla(c, 1, &mut ucta).map_err(yazi)?;
        }
        if let Ok((_, c)) = &dongu {
            topla(c, 2, &mut masaustu).map_err(yazi)?;
        }
        if bakis.elapsed() < Duration::from_millis(500) {
            continue;
        }
        bakis = std::time::Instant::now();
        let yazilan: Vec<f32> = {
            let mut y = o.yazilan.lock().unwrap_or_else(|e| e.into_inner());
            if y.len() < RATE as usize * sizinti::SURE * 11 / 10 {
                continue;
            }
            let v: Vec<f32> = y.iter().copied().collect();
            if sizinti::seviye(&v) < 0.004 {
                continue;
            }
            // Bir dahaki bakış başka bir konuşmayla olsun.
            y.clear();
            v
        };
        if uc.is_some() {
            let u: Vec<f32> = ucta.iter().copied().collect();
            if sizinti::seviye(&u) > sizinti::seviye(&yazilan) * 0.05 {
                var += 1;
            } else {
                yok += 1;
            }
        } else {
            var += 1;
        }
        let m: Vec<f32> = masaustu.iter().copied().collect();
        if sizinti::benzerlik(&yazilan, &m) > 0.5 {
            karisan += 1;
        } else {
            temiz += 1;
        }
        if ozel && yok >= 3 && var == 0 {
            crate::log!(
                "Ses Paneli: özel kullanımda ses kablodan geçmiyor; paylaşımlıya dönülüyor"
            );
            o.ulasmiyor.store(true, Ordering::Relaxed);
            return Ok(());
        }
        let k = if karisan >= 2 {
            Konusma::Karisiyor
        } else if temiz >= 3 && (var > 0 || !ozel) {
            Konusma::Temiz
        } else {
            continue;
        };
        crate::log!("Ses Paneli: konuşma masaüstü sesine karışıyor mu: {k:?} (özel kullanım: {ozel}, ulaşan: {var}/{})", var + yok);
        o.sonuc.store(k as u8, Ordering::Relaxed);
        let _ = app.emit("soundpad-changed", ());
        return Ok(());
    }
    Ok(())
}

/// Kablonun özel kullanımda açılabilirliği (motor yeniden kurulsa da hatırlanır).
struct Ozel {
    olur: bool,
    acildi: Option<std::time::Instant>,
    kopma: u8,
}

/// Bir çıkışa yazılacak kare sayısı: arabellek hedefe kadar doldurulur.
unsafe fn room(s: &Stream) -> WinResult<usize> {
    let pad = s.client.GetCurrentPadding()?;
    let target = (frames(TARGET_MS) as u32).min(s.size);
    Ok(target.saturating_sub(pad) as usize)
}

unsafe fn write(s: &Stream, render: &IAudioRenderClient, mono: &[f32]) -> WinResult<()> {
    if mono.is_empty() {
        return Ok(());
    }
    let n = mono.len();
    let data = render.GetBuffer(n as u32)?;
    let out = std::slice::from_raw_parts_mut(data, n * 2 * s.bayt);
    for (o, v) in out.chunks_exact_mut(2 * s.bayt).zip(mono) {
        // Küçük uçlu: 16 bitlik örnek üst baytlara, altı sıfır.
        let b = ((to_i16(*v) as i32) << 16).to_le_bytes();
        let (sol, sag) = o.split_at_mut(s.bayt);
        sol.copy_from_slice(&b[4 - s.bayt..]);
        sag.copy_from_slice(&b[4 - s.bayt..]);
    }
    render.ReleaseBuffer(n as u32, 0)
}

/// Motorun dönüş nedeni.
enum Bitis {
    Kapat,
    /// Aygıtlar değişti (kulaklık takıldı, mikrofon geri geldi, başka mikrofon seçildi): yeniden kurulur.
    Yenile,
}

/// Motor iş parçacığı. Açılış sonucu `ready` ile bildirilir; sonra `Quit` gelene kadar sürer. Aygıt kaybolursa
/// (kulaklık çıktı, bilgisayar uyudu) 2 sn'de bir yeniden bağlanır: Discord'un mikrofonu sanal kablo olduğu
/// için motor durursa karşı taraf kullanıcıyı duyamaz.
pub fn run(
    mut secili: String,
    mut levels: Levels,
    rx: Receiver<Cmd>,
    shared: Shared,
    ready: Sender<Result<(), String>>,
) {
    let mut ready = Some(ready);
    let mut voices: Vec<Voice> = Vec::new();
    let mut ozel = Ozel {
        olur: true,
        acildi: None,
        kopma: 0,
    };
    // Oyun işlemciyi doldururken konuşma kesilmesin.
    let mut gorev = 0;
    if let Err(e) = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut gorev) } {
        crate::log!("Ses Paneli: ses önceliği alınamadı: {e}");
    }
    loop {
        let sonuc = unsafe {
            engine(
                &mut secili,
                &mut levels,
                &rx,
                &shared,
                &mut ready,
                &mut voices,
                &mut ozel,
            )
        };
        konusma_yaz(Konusma::Yok);
        *ACIK_MIKROFON.lock().unwrap_or_else(|e| e.into_inner()) = None;
        match sonuc {
            Ok(Bitis::Kapat) => break,
            Ok(Bitis::Yenile) => continue,
            Err(e) => {
                // Özel kullanım açılır açılmaz iki kez koptuysa bırakılır.
                if ozel
                    .acildi
                    .take()
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
                {
                    ozel.kopma += 1;
                    ozel.olur = ozel.kopma < 2;
                }
                let hata = |m: String| {
                    *shared.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(m);
                };
                // Açılışta düştüyse bekleyen tarafa bildirilir, sürdürülmez.
                if let Some(r) = ready.take() {
                    let msg = format!("Ses aygıtı açılamadı: {e}");
                    crate::log!("Ses Paneli: {msg}");
                    let _ = r.send(Err(msg.clone()));
                    hata(msg);
                    break;
                }
                voices.clear();
                if let Ok(mut p) = shared.playing.lock() {
                    p.clear();
                }
                let ilk = shared
                    .error
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_none();
                if ilk {
                    crate::log!("Ses Paneli: aygıt kayboldu ({e}); yeniden bağlanılıyor");
                    hata("Ses aygıtının bağlantısı koptu; yeniden bağlanılıyor.".into());
                    let _ = shared.app.emit("soundpad-changed", ());
                }
                if !bekle(&rx, &mut secili, &mut levels) {
                    break;
                }
            }
        }
    }
    shared.alive.store(false, Ordering::SeqCst);
    if let Ok(mut p) = shared.playing.lock() {
        p.clear();
    }
    let _ = shared.app.emit("soundpad-changed", ());
}

/// Aygıt yokken 2 sn bekler, gelen ayarları alır. `false`: panel kapatıldı.
fn bekle(rx: &Receiver<Cmd>, secili: &mut String, levels: &mut Levels) -> bool {
    use std::sync::mpsc::RecvTimeoutError;
    let son = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        match rx.recv_timeout(son.saturating_duration_since(std::time::Instant::now())) {
            Ok(Cmd::Levels(l)) => *levels = l,
            Ok(Cmd::Mikrofon(m)) => *secili = m,
            Ok(Cmd::Play { .. } | Cmd::Stop(_)) => {}
            Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => return true,
        }
    }
}

/// Windows'un varsayılan çıkışı ve mikrofonu (değişti mi diye bakmak için).
unsafe fn varsayilanlar(en: &IMMDeviceEnumerator) -> [Option<String>; 2] {
    [eRender, eCapture].map(|f| {
        en.GetDefaultAudioEndpoint(f, eConsole)
            .ok()
            .and_then(|d| device_id(&d).ok())
    })
}

unsafe fn takili(en: &IMMDeviceEnumerator, id: &str) -> bool {
    en.GetDevice(&HSTRING::from(id))
        .and_then(|d| d.GetState())
        .is_ok_and(|s| s == DEVICE_STATE_ACTIVE)
}

unsafe fn engine(
    secili: &mut String,
    levels: &mut Levels,
    rx: &Receiver<Cmd>,
    shared: &Shared,
    ready: &mut Option<Sender<Result<(), String>>>,
    voices: &mut Vec<Voice>,
    ozel: &mut Ozel,
) -> WinResult<Bitis> {
    let devs = devices()?;
    let kablo = devs
        .cable
        .as_ref()
        .map(|c| c.id.clone())
        .unwrap_or_default();
    let cable_id = kablo.as_str();
    let mic_id = super::kullanilacak_mikrofon(&devs, secili);
    let en = enumerator()?;
    let varsayilan = varsayilanlar(&en);
    let cable_dev = en.GetDevice(&HSTRING::from(cable_id))?;
    // Kablo Windows'un varsayılan hoparlörüyse özel kullanım diğer programların sesini keserdi.
    let cable = if ozel.olur && varsayilan[0].as_deref() != Some(cable_id) {
        match open_ozel(&cable_dev) {
            Ok(s) => s,
            Err(e) => {
                crate::log!(
                    "Ses Paneli: kablo özel kullanımda açılamadı ({e}); paylaşımlı açılıyor"
                );
                open(&cable_dev, 2)?
            }
        }
    } else {
        open(&cable_dev, 2)?
    };
    ozel.acildi = cable.ozel.then(std::time::Instant::now);
    let cable_out: IAudioRenderClient = cable.client.GetService()?;

    // Kulaklık: Windows'un varsayılan çıkışı (kablonun kendisi değilse).
    let monitor = match en.GetDefaultAudioEndpoint(eRender, eConsole) {
        Ok(d) if device_id(&d).ok().as_deref() != Some(cable_id) => match open(&d, 2) {
            Ok(s) => {
                let r: IAudioRenderClient = s.client.GetService()?;
                Some((s, r))
            }
            Err(e) => {
                crate::log!("Ses Paneli: kulaklık açılamadı ({e}); sesler yalnız karşıya gider");
                None
            }
        },
        _ => None,
    };

    // Gerçek mikrofon (izin yoksa ya da yoksa sesler yine de gider).
    let mic = mic_id
        .as_deref()
        .and_then(|id| en.GetDevice(&HSTRING::from(id)).ok())
        .and_then(|d| match open(&d, 1) {
            Ok(s) => {
                let c: IAudioCaptureClient = s.client.GetService().ok()?;
                Some((s, c))
            }
            Err(e) => {
                crate::log!("Ses Paneli: mikrofon açılamadı ({e}); yalnız sesler gidecek");
                None
            }
        });

    if cable.ozel {
        // Özel kullanımda boş tampon eski sesi yineler: sessizlikle başlanır.
        write(&cable, &cable_out, &vec![0.0; room(&cable)?])?;
    }
    cable.client.Start()?;
    if let Some((s, _)) = &monitor {
        s.client.Start()?;
    }
    if let Some((s, _)) = &mic {
        s.client.Start()?;
    }
    if let Some(r) = ready.take() {
        let _ = r.send(Ok(()));
    }
    // Yeniden bağlanıldıysa uyarı kalkar.
    if shared
        .error
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some()
    {
        crate::log!("Ses Paneli: yeniden bağlandı");
        let _ = shared.app.emit("soundpad-changed", ());
    }
    let mut bakis = std::time::Instant::now();
    if mic.is_some() {
        *ACIK_MIKROFON.lock().unwrap_or_else(|e| e.into_inner()) = mic_id.clone();
    }
    let olcum = Olcen(Arc::new(Olcum::default()));
    if mic.is_some() {
        let (o, app, ozel) = (olcum.0.clone(), shared.app.clone(), cable.ozel);
        let _ = std::thread::Builder::new()
            .name("ses-paneli-olcum".into())
            .spawn(move || {
                if let Err(e) = unsafe { olc(&o, ozel, &app) } {
                    crate::log!("Ses Paneli: ölçüm yarım kaldı: {e}");
                }
                o.dur.store(true, Ordering::Relaxed);
            });
    }

    let mut mic_q: VecDeque<f32> = VecDeque::with_capacity(frames(MIC_MAX_MS) * 2);
    let mut last_playing: Vec<String> = Vec::new();
    let mut buf: Vec<f32> = Vec::with_capacity(frames(TARGET_MS));
    // Ses değiştirici: mikrofon kabloya gitmeden bundan geçer; "kendimi duy" açıksa kulaklığa da gider.
    let mut fx = crate::voicefx::VoiceFx::new(levels.voice);
    let mut self_q: VecDeque<f32> = VecDeque::with_capacity(frames(MIC_MAX_MS) * 2);
    let mut packet: Vec<f32> = Vec::new();
    loop {
        // Komutlar.
        loop {
            match rx.try_recv() {
                Ok(Cmd::Play {
                    id,
                    clip,
                    gain,
                    exclusive,
                }) => {
                    if exclusive {
                        voices.clear();
                    } else {
                        voices.retain(|v| v.id != id);
                    }
                    voices.push(Voice {
                        id,
                        clip,
                        gain,
                        pos: [0, 0],
                    });
                }
                Ok(Cmd::Stop(None)) => voices.clear(),
                Ok(Cmd::Stop(Some(id))) => voices.retain(|v| v.id != id),
                Ok(Cmd::Levels(l)) => {
                    *levels = l;
                    fx.set(l.voice);
                }
                Ok(Cmd::Mikrofon(m)) => {
                    if *secili != m {
                        *secili = m;
                        return Ok(Bitis::Yenile);
                    }
                }
                Ok(Cmd::Quit) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let _ = cable.client.Stop();
                    if let Some((s, _)) = &monitor {
                        let _ = s.client.Stop();
                    }
                    if let Some((s, _)) = &mic {
                        let _ = s.client.Stop();
                    }
                    return Ok(Bitis::Kapat);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }

        // Varsayılan aygıt değiştiyse ya da çıkarılan seçili mikrofon geri geldiyse yeniden kurulur.
        if bakis.elapsed() >= Duration::from_secs(3) {
            bakis = std::time::Instant::now();
            if varsayilanlar(&en) != varsayilan
                || (!secili.is_empty() && mic_id.as_deref() != Some(secili) && takili(&en, secili))
            {
                crate::log!("Ses Paneli: ses aygıtı değişti, yeniden kuruluyor");
                return Ok(Bitis::Yenile);
            }
        }

        if olcum.0.ulasmiyor.load(Ordering::Relaxed) {
            ozel.olur = false;
            return Ok(Bitis::Yenile);
        }
        konusma_yaz(if !levels.passthrough || mic.is_none() {
            Konusma::Yok
        } else {
            match olcum.0.sonuc.load(Ordering::Relaxed) {
                x if x == Konusma::Temiz as u8 => Konusma::Temiz,
                x if x == Konusma::Karisiyor as u8 => Konusma::Karisiyor,
                _ if cable.ozel => Konusma::Temiz,
                _ => Konusma::Karisiyor,
            }
        });

        // Mikrofondan gelenler kuyruğa.
        if let Some((_, cap)) = &mic {
            while cap.GetNextPacketSize()? > 0 {
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut n = 0u32;
                let mut flags = 0u32;
                cap.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                if levels.passthrough {
                    packet.clear();
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        packet.resize(n as usize, 0.0);
                    } else {
                        let s = std::slice::from_raw_parts(data as *const i16, n as usize);
                        packet.extend(s.iter().map(|v| *v as f32 / 32768.0));
                    }
                    fx.process(&mut packet);
                    mic_q.extend(packet.iter().copied());
                    if levels.hear_self && monitor.is_some() {
                        self_q.extend(packet.iter().map(|v| v * levels.mic));
                    }
                }
                cap.ReleaseBuffer(n)?;
            }
            if mic_q.len() > frames(MIC_MAX_MS) {
                let extra = mic_q.len() - frames(MIC_KEEP_MS);
                mic_q.drain(..extra);
            }
            if self_q.len() > frames(MIC_MAX_MS) {
                let extra = self_q.len() - frames(MIC_KEEP_MS);
                self_q.drain(..extra);
            }
            if !levels.passthrough {
                mic_q.clear();
            }
            if !levels.passthrough || !levels.hear_self {
                self_q.clear();
            }
        }

        // Kablo: mikrofon + sesler.
        let n = room(&cable)?;
        if n > 0 {
            buf.clear();
            buf.extend((0..n).map(|_| mic_q.pop_front().unwrap_or(0.0) * levels.mic));
            for v in voices.iter_mut() {
                v.mix_into(0, &mut buf, levels.sound);
            }
            write(&cable, &cable_out, &buf)?;
            // Kulaklıktan da çalınan ses masaüstünde zaten var: yalnız düz konuşma ölçülür.
            if !olcum.0.dur.load(Ordering::Relaxed) {
                let mut y = olcum.0.yazilan.lock().unwrap_or_else(|e| e.into_inner());
                if voices.is_empty() && !levels.hear_self {
                    ekle(&mut y, buf.iter().copied());
                } else {
                    y.clear();
                }
            }
        }

        // Kulaklık: yalnız sesler.
        if let Some((s, r)) = &monitor {
            let n = room(s)?;
            if n > 0 {
                buf.clear();
                buf.resize(n, 0.0);
                let gain = if levels.monitor {
                    levels.monitor_volume
                } else {
                    0.0
                };
                for v in voices.iter_mut() {
                    v.mix_into(1, &mut buf, gain);
                }
                // Kendi (değişmiş) sesim: kulaklık seviyesiyle.
                let take = n.min(self_q.len());
                for (o, x) in buf.iter_mut().zip(self_q.drain(..take)) {
                    *o += x * levels.monitor_volume;
                }
                write(s, r, &buf)?;
            }
        }

        // İki çıkışta da biten sesler atılır (kulaklık yoksa yalnız kablo).
        let has_monitor = monitor.is_some();
        voices.retain(|v| {
            let len = v.clip.samples.read().map(|s| s.len()).unwrap_or(0);
            let done = v.clip.done.load(Ordering::SeqCst);
            let cable_done = done && v.pos[0] >= len;
            let mon_done = !has_monitor || (done && v.pos[1] >= len);
            !(cable_done && mon_done)
        });

        let now: Vec<String> = voices.iter().map(|v| v.id.clone()).collect();
        if now != last_playing {
            if let Ok(mut p) = shared.playing.lock() {
                p.clone_from(&now);
            }
            last_playing = now;
            let _ = shared.app.emit("soundpad-changed", ());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
