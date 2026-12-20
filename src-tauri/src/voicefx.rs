// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ses değiştirici: mikrofon sesini gerçek zamanlı değiştiren, yapay zekâsız efektler (48 kHz, tek kanal).
//! Ses Paneli motoru mikrofonu kabloya aktarırken her örneği buradan geçirir. Gecikme düşük tutulur:
//! ses perdesi kaydırıcı ~20 ms, diğer efektler gecikmesiz.

// İşlemci yalnız Windows ses motorunda çalışır; diğer sistemlerde yalnız testler ve kart bilgisi kullanır.
#![cfg_attr(not(windows), allow(dead_code))]

use std::f32::consts::PI;

const RATE: f32 = 48_000.0;

/// Hazır sesler: kimlik, ad, kısa açıklama. Sıra arayüzdeki kart ve kısayol (Ctrl+Alt+1…) sırasıdır.
pub const PRESETS: &[(&str, &str, &str)] = &[
    ("off", "Kendi sesim", "Değiştirmeden"),
    ("deep", "Kalın", "Daha tok, derin bir ses"),
    ("high", "İnce", "Daha genç, ince bir ses"),
    ("chipmunk", "Sincap", "Çizgi film gibi tiz"),
    ("giant", "Dev", "Çok kalın, yankılı"),
    ("robot", "Robot", "Metalik, makine sesi"),
    ("radio", "Telsiz", "Asker telsizi gibi cızırtılı"),
    ("phone", "Telefon", "Eski telefon hattı"),
    ("cave", "Mağara", "Geniş yankılı salon"),
    ("alien", "Uzaylı", "Dalgalanan, garip"),
];

/// Bir hazır sesin efekt ayarları.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Recipe {
    /// Ses perdesi (yarım ton).
    pitch: f32,
    /// Halka modülasyonu: taşıyıcı frekansı (Hz) ve karışım (0 = yok).
    ring: (f32, f32),
    /// Bant geçiren: alt ve üst kesim (Hz); 0 = yok.
    band: (f32, f32),
    /// Bozulma (1 = yok).
    drive: f32,
    /// Metalik tarak: gecikme (ms) ve geri besleme (0 = yok).
    comb: (f32, f32),
    /// Dalgalanma (flanger): karışım (0 = yok).
    flange: f32,
    /// Yankı odası: karışım (0 = yok) ve oda büyüklüğü (0–1).
    reverb: (f32, f32),
}

const PLAIN: Recipe = Recipe {
    pitch: 0.0,
    ring: (0.0, 0.0),
    band: (0.0, 0.0),
    drive: 1.0,
    comb: (0.0, 0.0),
    flange: 0.0,
    reverb: (0.0, 0.0),
};

fn recipe(id: &str) -> Recipe {
    match id {
        "deep" => Recipe {
            pitch: -4.0,
            ..PLAIN
        },
        "high" => Recipe {
            pitch: 4.0,
            ..PLAIN
        },
        "chipmunk" => Recipe {
            pitch: 9.0,
            ..PLAIN
        },
        "giant" => Recipe {
            pitch: -9.0,
            reverb: (0.25, 0.6),
            ..PLAIN
        },
        "robot" => Recipe {
            ring: (70.0, 0.85),
            comb: (9.0, 0.55),
            ..PLAIN
        },
        "radio" => Recipe {
            band: (450.0, 2600.0),
            drive: 4.0,
            ..PLAIN
        },
        "phone" => Recipe {
            band: (350.0, 3400.0),
            drive: 1.6,
            ..PLAIN
        },
        "cave" => Recipe {
            reverb: (0.45, 0.88),
            ..PLAIN
        },
        "alien" => Recipe {
            pitch: 3.0,
            ring: (420.0, 0.3),
            flange: 0.7,
            ..PLAIN
        },
        _ => PLAIN,
    }
}

/// Arayüzden gelen seçim: hazır ses ve kullanıcının ton ayarı (yarım ton, hazır sesinkine eklenir).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub preset: usize,
    pub pitch: f32,
}

impl Params {
    pub fn new(preset: &str, pitch: f32) -> Params {
        Params {
            preset: PRESETS.iter().position(|p| p.0 == preset).unwrap_or(0),
            pitch: pitch.clamp(-12.0, 12.0),
        }
    }
    pub fn is_off(&self) -> bool {
        self.preset == 0 && self.pitch.abs() < 0.05
    }
}

// ---------------------------------------------------------------- yapı taşları

/// İki okuma başlı gecikme hattıyla ses perdesi kaydırma (süre değişmez). Pencere 40 ms.
struct Pitch {
    buf: Vec<f32>,
    w: usize,
    pos: usize,
    phase: f32,
    ratio: f32,
}

impl Pitch {
    fn new() -> Pitch {
        let w = (RATE * 0.040) as usize;
        Pitch {
            buf: vec![0.0; w * 2 + 4],
            w,
            pos: 0,
            phase: 0.0,
            ratio: 1.0,
        }
    }
    fn read(&self, delay: f32) -> f32 {
        let n = self.buf.len();
        let d = delay.max(1.0);
        let i = d.floor() as usize;
        let f = d - d.floor();
        let a = self.buf[(self.pos + n - i) % n];
        let b = self.buf[(self.pos + n - i - 1) % n];
        a + (b - a) * f
    }
    fn tick(&mut self, x: f32) -> f32 {
        let n = self.buf.len();
        self.pos = (self.pos + 1) % n;
        self.buf[self.pos] = x;
        if (self.ratio - 1.0).abs() < 1e-3 {
            return x;
        }
        // Gecikme oranla değişir: perde yükselirken okuma başı yazana yaklaşır, alçalırken uzaklaşır.
        self.phase = (self.phase + (1.0 - self.ratio) / self.w as f32).rem_euclid(1.0);
        let p2 = (self.phase + 0.5) % 1.0;
        let w = self.w as f32;
        // sin² pencereler: toplamları hep 1, geçişte tık sesi olmaz.
        let g1 = (PI * self.phase).sin().powi(2);
        let g2 = (PI * p2).sin().powi(2);
        self.read(self.phase * w) * g1 + self.read(p2 * w) * g2
    }
}

/// İkinci dereceden süzgeç (RBJ).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn new(kind: char, freq: f32, q: f32) -> Biquad {
        let w = 2.0 * PI * freq / RATE;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let (b0, b1, b2) = if kind == 'h' {
            ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0)
        } else {
            ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0)
        };
        let a0 = 1.0 + alpha;
        Biquad {
            b: [b0 / a0, b1 / a0, b2 / a0],
            a: [-2.0 * c / a0, (1.0 - alpha) / a0],
            z: [0.0; 2],
        }
    }
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Geri beslemeli gecikme (tarak süzgeci; yankı odasında da kullanılır).
struct Comb {
    buf: Vec<f32>,
    pos: usize,
    damp: f32,
    last: f32,
}

impl Comb {
    fn new(len: usize) -> Comb {
        Comb {
            buf: vec![0.0; len.max(1)],
            pos: 0,
            damp: 0.25,
            last: 0.0,
        }
    }
    fn tick(&mut self, x: f32, fb: f32) -> f32 {
        let y = self.buf[self.pos];
        self.last = y * (1.0 - self.damp) + self.last * self.damp;
        self.buf[self.pos] = x + self.last * fb;
        self.pos = (self.pos + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    pos: usize,
}

impl Allpass {
    fn new(len: usize) -> Allpass {
        Allpass {
            buf: vec![0.0; len.max(1)],
            pos: 0,
        }
    }
    fn tick(&mut self, x: f32) -> f32 {
        let b = self.buf[self.pos];
        let y = b - x;
        self.buf[self.pos] = x + b * 0.5;
        self.pos = (self.pos + 1) % self.buf.len();
        y
    }
}

/// Küçük Schroeder yankı odası: 4 tarak + 2 tüm geçiren.
struct Reverb {
    combs: Vec<Comb>,
    aps: Vec<Allpass>,
}

impl Reverb {
    fn new() -> Reverb {
        Reverb {
            combs: [1557, 1617, 1491, 1422]
                .iter()
                .map(|n| Comb::new(n * 48 / 44))
                .collect(),
            aps: [556, 441]
                .iter()
                .map(|n| Allpass::new(n * 48 / 44))
                .collect(),
        }
    }
    fn tick(&mut self, x: f32, room: f32) -> f32 {
        let fb = 0.7 + room * 0.28;
        let mut y = self.combs.iter_mut().map(|c| c.tick(x, fb)).sum::<f32>() * 0.25;
        for a in &mut self.aps {
            y = a.tick(y);
        }
        y
    }
}

/// Dalgalanma: 1–6 ms arası salınan kısa gecikme.
struct Flanger {
    buf: Vec<f32>,
    pos: usize,
    lfo: f32,
}

impl Flanger {
    fn new() -> Flanger {
        Flanger {
            buf: vec![0.0; (RATE * 0.012) as usize],
            pos: 0,
            lfo: 0.0,
        }
    }
    fn tick(&mut self, x: f32) -> f32 {
        let n = self.buf.len();
        self.lfo = (self.lfo + 0.35 / RATE) % 1.0;
        let d = (0.0035 + 0.0025 * (2.0 * PI * self.lfo).sin()) * RATE;
        let i = d as usize;
        let f = d - i as f32;
        let a = self.buf[(self.pos + n - i) % n];
        let b = self.buf[(self.pos + n - i - 1) % n];
        let y = a + (b - a) * f;
        self.buf[self.pos] = x + y * 0.6;
        self.pos = (self.pos + 1) % n;
        y
    }
}

// ---------------------------------------------------------------- işlemci

/// Motor iş parçacığında yaşayan işlemci: ayar değişince durumunu (gecikme hatları) korur.
pub struct VoiceFx {
    params: Params,
    r: Recipe,
    pitch: Pitch,
    hp: Biquad,
    lp: Biquad,
    comb: Comb,
    flanger: Flanger,
    reverb: Reverb,
    ring_phase: f32,
}

impl Default for VoiceFx {
    fn default() -> Self {
        VoiceFx::new(Params::new("off", 0.0))
    }
}

impl VoiceFx {
    pub fn new(params: Params) -> VoiceFx {
        let mut fx = VoiceFx {
            params,
            r: PLAIN,
            pitch: Pitch::new(),
            hp: Biquad::default(),
            lp: Biquad::default(),
            comb: Comb::new(1),
            flanger: Flanger::new(),
            reverb: Reverb::new(),
            ring_phase: 0.0,
        };
        fx.load(params);
        fx
    }

    fn load(&mut self, p: Params) {
        let r = recipe(PRESETS[p.preset.min(PRESETS.len() - 1)].0);
        self.pitch.ratio = 2f32.powf((r.pitch + p.pitch).clamp(-12.0, 12.0) / 12.0);
        if r.band.0 > 0.0 {
            self.hp = Biquad::new('h', r.band.0, 0.707);
            self.lp = Biquad::new('l', r.band.1, 0.707);
        }
        if r.comb.0 > 0.0 {
            self.comb = Comb::new((r.comb.0 / 1000.0 * RATE) as usize);
            self.comb.damp = 0.0;
        }
        if r != self.r {
            self.reverb = Reverb::new();
            self.flanger = Flanger::new();
        }
        self.r = r;
        self.params = p;
    }

    /// Ayar değişti (aynıysa bir şey yapılmaz).
    pub fn set(&mut self, p: Params) {
        if p != self.params {
            self.load(p);
        }
    }

    pub fn is_off(&self) -> bool {
        self.params.is_off()
    }

    /// Bu ayarın eklediği gecikme (ms): yalnız ses perdesi kaydırıcı geciktirir.
    pub fn latency_ms(&self) -> u32 {
        if (self.pitch.ratio - 1.0).abs() < 1e-3 {
            0
        } else {
            20
        }
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if self.is_off() {
            return;
        }
        let r = self.r;
        for s in buf.iter_mut() {
            let mut x = self.pitch.tick(*s);
            if r.band.0 > 0.0 {
                x = self.lp.tick(self.hp.tick(x));
            }
            if r.drive > 1.0 {
                x = (x * r.drive).tanh() / r.drive.tanh();
            }
            if r.ring.1 > 0.0 {
                self.ring_phase = (self.ring_phase + r.ring.0 / RATE) % 1.0;
                let m = (2.0 * PI * self.ring_phase).sin();
                x = x * (1.0 - r.ring.1) + x * m * r.ring.1;
            }
            if r.comb.1 > 0.0 {
                x = x * 0.5 + self.comb.tick(x, r.comb.1) * 0.5;
            }
            if r.flange > 0.0 {
                x = x * (1.0 - r.flange * 0.5) + self.flanger.tick(x) * r.flange * 0.5;
            }
            if r.reverb.0 > 0.0 {
                x = x * (1.0 - r.reverb.0 * 0.5)
                    + self.reverb.tick(x, r.reverb.1) * r.reverb.0 * 1.4;
            }
            // Patlamasın: yumuşak sınırlayıcı.
            *s = if x.abs() > 0.9 {
                x.signum() * (0.9 + (x.abs() - 0.9).tanh() * 0.1)
            } else {
                x
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, secs: f32) -> Vec<f32> {
        (0..(RATE * secs) as usize)
            .map(|i| (2.0 * PI * freq * i as f32 / RATE).sin() * 0.5)
            .collect()
    }

    /// Sıfırdan geçiş sayısından kaba frekans.
    fn freq_of(x: &[f32]) -> f32 {
        let z = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        z as f32 / (x.len() as f32 / RATE)
    }

    #[test]
    fn off_is_untouched() {
        let mut fx = VoiceFx::default();
        let src = sine(220.0, 0.2);
        let mut b = src.clone();
        fx.process(&mut b);
        assert_eq!(b, src);
    }

    #[test]
    fn pitch_moves_frequency() {
        // Bir oktav yukarı: 220 → ~440 Hz; aşağı: 220 → ~110 Hz. Süre değişmez.
        for (st, want) in [(12.0, 440.0), (-12.0, 110.0)] {
            let mut fx = VoiceFx::new(Params::new("off", st));
            let mut b = sine(220.0, 1.0);
            fx.process(&mut b);
            let f = freq_of(&b[4_800..]);
            assert!((f - want).abs() < want * 0.12, "{st}: {f} Hz");
            assert_eq!(b.len(), 48_000);
        }
    }

    #[test]
    fn every_preset_is_finite_and_bounded() {
        for (i, (id, _, _)) in PRESETS.iter().enumerate() {
            let mut fx = VoiceFx::new(Params::new(id, 0.0));
            assert_eq!(fx.params.preset, i);
            let mut b = sine(180.0, 0.5);
            b.extend(vec![0.0; 24_000]);
            fx.process(&mut b);
            assert!(b.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{id}");
            if *id != "off" {
                assert!(b.iter().any(|v| v.abs() > 0.01), "{id} sessiz kaldı");
            }
        }
    }

    #[test]
    fn switching_keeps_running() {
        let mut fx = VoiceFx::new(Params::new("cave", 0.0));
        let mut b = sine(300.0, 0.2);
        fx.process(&mut b);
        fx.set(Params::new("robot", 2.0));
        assert_eq!(fx.latency_ms(), 20);
        fx.process(&mut b);
        assert!(b.iter().all(|v| v.is_finite()));
        fx.set(Params::new("radio", 0.0));
        assert_eq!(fx.latency_ms(), 0);
    }
}
