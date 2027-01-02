// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Tarayıcıda (Tauri olmadan) geliştirirken kullanılan taklit çekirdek. Uygulamanın kendisinde yüklenmez.
import { localBus } from "./bus";
import type {
  Clip, Countdown, InstallItem, InstallRun, Device, Title, TitleHit, DictationStatus, Download, Game, PlaySession, Review, ReviewExtra, ReviewInput, ReviewStatus, Recommend, Scores, UserPlaylist, GameInfo, Live, Probe, Segment, Transcript, HotkeyStatus, Note, NoteInput, Reminder, ReminderInput, Server, ServerInput, ServerStatus,
} from "./types";
import { overallOf } from "./review";

const emit = (name: string, detail?: unknown) => localBus.dispatchEvent(new CustomEvent(name, { detail }));
const now = () => Date.now();
let seq = 0;
const id = () => `${now().toString(16)}${(seq++).toString(16)}`;

const outputs: Device[] = [
  { id: "out-1", name: "Kulaklık (HyperX Cloud II)", isDefault: true, level: 0.62, muted: false },
  { id: "out-2", name: "Hoparlör (Realtek(R) Audio)", isDefault: false, level: 0.4, muted: false },
  { id: "out-3", name: "LG ULTRAGEAR (NVIDIA High Definition Audio)", isDefault: false, level: 1, muted: false },
];
const inputs: Device[] = [
  { id: "in-1", name: "Mikrofon (HyperX Cloud II)", isDefault: true, level: 1, muted: false },
  { id: "in-2", name: "Mikrofon Dizisi (Realtek(R) Audio)", isDefault: false, level: 0.8, muted: false },
];
let lock: number | null = 1;
let fpsReady = false;
let replayAyar: Record<string, unknown> = { game: "light", enabled: true, auto: false, seconds: 60, fps: 0, quality: "normal", monitor: 0, allMonitors: false, desktop: true, mic: true, voice: false };
let oyundaHafif = false;
let xboxKayit = true;
let fpsEtki: { asama: string; yazi: string; yuzde: number; sonuc: unknown } = { asama: "bos", yazi: "", yuzde: 0, sonuc: null };
let mockMedia = { app: "Spotify", title: "Gül ki Sevgilim", artist: "Oğuzhan Koç", playing: true, thumb: null as string | null, source: "Spotify.exe", shuffle: false as boolean | null, repeat: "none" as string | null, position: 74 as number | null, duration: 213 as number | null };
let powerPlan: { action: "shutdown" | "restart" | "sleep"; at: number; hidden: boolean } | null = new URLSearchParams(location.search).has("power") ? { action: "shutdown", at: Date.now() + 42_000, hidden: false } : null;
let borderlessList = ["cod2mp_s.exe"];

const hotkeys: HotkeyStatus[] = [
  ["audio.cycleOutput", "Ses", "Ses çıkışını değiştir (kulaklık ↔ hoparlör)", "Ctrl+Alt+A"],
  ["mic.toggleMute", "Mikrofon", "Mikrofonu sessize al / aç", "Ctrl+Alt+M"],
  ["mic.toggleLock", "Mikrofon", "Mikrofon seviyesi kilidini aç / kapat", "Ctrl+Alt+L"],
  ["mic.up", "Mikrofon", "Mikrofon +5", "Ctrl+Alt+PageUp"],
  ["mic.down", "Mikrofon", "Mikrofon −5", "Ctrl+Alt+PageDown"],
  ["mic.max", "Mikrofon", "Mikrofonu %100'e çek", "Ctrl+Alt+Home"],
  ["note.quick", "Uygulama", "Hızlı not", "Ctrl+Alt+N"],
  ["app.show", "Uygulama", "GMID Tool penceresini aç", "Ctrl+Alt+G"],
  ["videos.clipboard", "İndirici", "Panodaki bağlantıyı indir (önerilen kalite)", "Ctrl+Alt+D"],
].map(([i, group, label, a]) => ({ id: i, group, label, accel: a, defaultAccel: a, error: null }));

const notes: Note[] = [
  {
    id: "n1", title: "Hades II · Nyx build denemesi", color: "plum", font: "inter", pinned: true,
    body: "Selene aspect + Artemis çağrısı birlikte **çok güçlü**.\n\n- [x] Asfodel'i 15 dakikanın altında bitir\n- [ ] Kılıçla korku 16'yı dene\n- [ ] Hecate'ye hediye götür",
    createdAt: now() - 86_400_000, updatedAt: now() - 3_600_000, deletedAt: null,
  },
  {
    id: "n2", title: "Hafta sonu co-op listesi", color: "teal", font: "inter", pinned: false,
    body: "Cumartesi akşamı herkes müsait.\n\n- [ ] Risk of Rain 2\n- [x] It Takes Two\n- [ ] Stardew · ortak çiftlik",
    createdAt: now() - 2 * 86_400_000, updatedAt: now() - 2 * 86_400_000, deletedAt: null,
  },
  {
    id: "n4", title: "Fizik · Türev · 30.10.2026", color: "default", font: "inter", pinned: false,
    body: "*Ders kaydı · 14:05 başladı · 52 dk*\n\n**00:00** Bugün türevin tanımıyla başlıyoruz. Bir fonksiyonun bir noktadaki türevi, o noktadaki teğetin eğimidir.\n\n**00:25** Limit tanımını hatırlayalım: h sıfıra giderken f(x+h) eksi f(x) bölü h.\n\n**00:50** Ödev olarak kitabın 42. sayfasındaki ilk on soruyu çözün.",
    createdAt: now() - 26 * 3_600_000, updatedAt: now() - 26 * 3_600_000, deletedAt: null,
  },
  {
    id: "n3", title: "Market", color: "gold", font: "hand", pinned: false,
    body: "- [ ] Çay\n- [ ] Kahve\n- [x] Ekmek", createdAt: now() - 4 * 86_400_000, updatedAt: now() - 4 * 86_400_000, deletedAt: null,
  },
];

// Çok notlu liste (sıkışma denemesi).
for (let i = 0; i < 12; i++)
  notes.push({ id: `nx${i}`, title: `Backlog not ${i + 1}`, color: ["default", "plum", "teal", "rose"][i % 4], font: "inter", pinned: false,
    body: "Bir iki üç dört beş altı yedi sekiz dokuz on.\n\nİkinci paragraf burada.", createdAt: now() - (i + 3) * 86_400_000, updatedAt: now() - (i + 3) * 86_400_000, deletedAt: null });

const reminders: Reminder[] = [
  { id: "r1", title: "Çay demle", note: "", dueAt: now() + 25 * 60_000, repeat: "none", notified: false, done: false, createdAt: now() },
  { id: "r2", title: "Epic ücretsiz oyun yenilendi", note: "Kütüphaneye eklemeyi unutma", dueAt: now() + 3 * 86_400_000, repeat: "weekly", notified: false, done: false, createdAt: now() },
  { id: "r3", title: "Su iç", note: "", dueAt: now() - 4 * 60_000, repeat: "daily", notified: true, done: false, createdAt: now() },
];

const sw = { started: null as number | null, accum: 0, laps: [] as number[] };
const countdowns: Countdown[] = [
  { id: "c1", label: "Fırın", totalMs: 20 * 60_000, endsAt: now() + 13 * 60_000, remainingMs: 0, finished: false },
  { id: "c2", label: "Mola", totalMs: 5 * 60_000, endsAt: null, remainingMs: 3 * 60_000 + 12_000, finished: false },
];

const COD_HOWTO = "Oyunu aç → Multiplayer → Join Game. Ya da konsolu (~) açıp yaz: /connect {host}:{port}";
const STEAM_HOWTO = "Bağlan'a basınca Steam oyunu açıp sunucuya sokar. Elle: konsola (~) connect {host}:{port}";
const games: GameInfo[] = (
  [
    ["cod2", "Call of Duty 2", "CoD2", 28960, "exe", "CoD2MP_s.exe", COD_HOWTO],
    ["cod4", "Call of Duty 4", "CoD4", 28960, "exe", "iw3mp.exe", COD_HOWTO],
    ["coduo", "Call of Duty: United Offensive", "UO", 28960, "exe", "CoDUOMP.exe", COD_HOWTO],
    ["cod1", "Call of Duty", "CoD", 28960, "exe", "CoDMP.exe", COD_HOWTO],
    ["minecraft", "Minecraft (Java)", "MC", 25565, "copy", null, "Minecraft'ı aç → Çok Oyunculu → Sunucu Ekle. Adres: {host}:{port}"],
    ["minecraft-bedrock", "Minecraft (Bedrock)", "MCB", 19132, "uri", null, "Bağlan'a basınca sunucu Minecraft'taki Sunucular listesine eklenir."],
    ["cs16", "Counter-Strike 1.6", "CS", 27015, "steam", null, STEAM_HOWTO],
    ["cs2", "Counter-Strike 2", "CS2", 27015, "steam", null, STEAM_HOWTO],
    ["source", "Diğer Steam oyunları (TF2, GMod…)", "SRC", 27015, "steam", null, STEAM_HOWTO],
    ["valheim", "Valheim", "VH", 2456, "copy", null, "Valheim → Oyuna Başla → karakter → Sunucuya Katıl → IP ekle: {host}:{port}"],
    ["samp", "GTA San Andreas (SA-MP)", "SA", 7777, "uri", null, "Bağlan'a basınca SA-MP açılır. Elle: SA-MP → Add Server → {host}:{port}"],
    ["mta", "MTA: San Andreas", "MTA", 22003, "uri", null, "Bağlan'a basınca MTA açılır. Elle: Quick Connect → {host}:{port}"],
    ["other", "Diğer", "?", 0, "copy", null, "Adres: {host}:{port}"],
  ] as const
).map(([gid, name, short, defaultPort, join, exe, howTo]) => ({
  id: gid, name, short, defaultPort, join, exe, queryable: !["mta", "other"].includes(gid), howTo,
}));

const servers: Server[] = [
  { id: "r-cod2", name: "GMID · Call of Duty 2", game: "cod2", host: "cod2.gmid.gg", port: 28960, queryPort: null, logo: null, cover: null,
    description: "Her akşam 21:00'de TDM. Toujane, Carentan, Dawnville dönüyor.", connectNotes: "Şifre Discord'da #sunucular kanalında.", remote: true, createdAt: 1, password: "" },
  { id: "r-mc", name: "GMID Survival", game: "minecraft", host: "mc.gmid.gg", port: 25565, queryPort: null, logo: null, cover: null,
    description: "1.21 hayatta kalma, beyaz liste var. Discord'dan isim yaz, eklensin.", connectNotes: "", remote: true, createdAt: 2, password: "" },
  { id: "r-cs", name: "GMID · CS 1.6 Public", game: "cs16", host: "cs.gmid.gg", port: 27015, queryPort: null, logo: null, cover: null,
    description: "Klasik haritalar, 5v5 hafta sonu.", connectNotes: "", remote: true, createdAt: 3, password: "" },
  { id: "l-1", name: "Kuzenlerle Valheim", game: "valheim", host: "88.231.14.7", port: 2456, queryPort: null, logo: null, cover: null,
    description: "", connectNotes: "", password: "kahve", remote: false, createdAt: 4 },
];

const P = (name: string, score: number, ping: number) => ({ name, score, ping });
const statuses: Record<string, ServerStatus> = {
  "r-cod2": { id: "r-cod2", state: "online", error: null, checkedAt: now(), stale: false, info: {
    name: "GMID CoD2 | TDM 7/24", map: "mp_toujane", mode: "tdm", version: "1.3", players: 14, maxPlayers: 24, bots: 0, password: true,
    playerList: [P("Merkut", 42, 38), P("Balaman", 37, 41), P("Kaptan", 25, 55), P("Ağaç", 19, 62), P("Fırtına", 12, 47), P("Yıldırım", 9, 33),
      P("Kartal", 7, 71), P("Şahin", 6, 49), P("Gölge", 4, 58), P("Sis", 3, 44), P("Pars", 2, 39), P("Kurt", 1, 66), P("Tilki", 0, 52), P("Baykuş", 0, 80)],
    favicon: null, pingMs: 41 } },
  "r-mc": { id: "r-mc", state: "online", error: null, checkedAt: now(), stale: false, info: {
    name: "GMID Survival · 1.21", map: "", mode: "", version: "Paper 1.21.1", players: 3, maxPlayers: 20, bots: 0, password: false,
    playerList: [P("Merkut", 0, 0), P("Balaman", 0, 0), P("Kaptan", 0, 0)].map((p) => ({ ...p, score: null, ping: null })), favicon: null, pingMs: 28 } },
  "r-cs": { id: "r-cs", state: "offline", error: "Yanıt vermedi", checkedAt: now(), stale: false, info: null },
  "l-1": { id: "l-1", state: "online", error: null, checkedAt: now(), stale: false, info: {
    name: "Kuzenler", map: "", mode: "valheim", version: "0.219.14", players: 2, maxPlayers: 10, bots: 0, password: true,
    playerList: [], favicon: null, pingMs: 63 } },
};

// ---- İndirici ----
/** Kapaklar gerçek uygulamadaki gibi dosya yoludur; yalnız `api.fileSrc` gösterilebilir adrese çevirir. */
const thumb = (a: string, b: string, t: string) => {
  const yol = `C:\\Kapaklar\\${`${a}${b}${t}`.replace(/[^a-z0-9]/gi, "_")}.jpg`;
  (globalThis.gmidResim ??= {})[yol] = resimCiz(a, b, t);
  return yol;
};
const resimCiz = (a: string, b: string, t: string) =>
  "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient></defs><rect width="320" height="180" fill="url(#g)"/><text x="20" y="160" font-family="Segoe UI,sans-serif" font-size="22" font-weight="700" fill="rgba(255,255,255,.85)">${t}</text></svg>`);
const toolsReady = !new URLSearchParams(location.search).has("tools");
const dl = (o: Partial<Download>): Download => ({
  id: id(), url: "https://www.youtube.com/watch?v=x", videoId: "x", title: "", uploader: "", site: "Youtube", thumbnail: null,
  duration: 300, quality: "1080p", audioOnly: false, status: "done", progress: 1, size: 120_000_000, filePath: "C:\\Videolar\\a.mp4",
  error: null, source: "app", createdAt: now() - 3_600_000, finishedAt: now() - 3_000_000, playlist: null, ...o,
});
const downloadsList: Download[] = [
  dl({ title: "Hades II — Tüm silahlar ve en iyi build'ler (Rehber)", uploader: "Supergiant Rehber", status: "downloading", progress: 0.47, size: 412_000_000, finishedAt: null, thumbnail: thumb("#7848a8", "#121417", "HADES II") }),
  dl({ title: "Elden Ring Nightreign ilk bakış", uploader: "Oyun Günlüğü", status: "queued", progress: 0, quality: "720p", size: 180_000_000, finishedAt: null, thumbnail: thumb("#8a7646", "#121417", "NIGHTREIGN") }),
  dl({ title: "Bu clip efsane 😂", uploader: "@merkut", site: "Twitter", status: "error", progress: 0.1, quality: "720p", error: "Bu site giriş istiyor. Tarayıcı eklentisinden indirirsen giriş bilgin kullanılır.", finishedAt: null, thumbnail: thumb("#0b203e", "#35a0a2", "X") }),
  dl({ title: "CoD2 Toujane 1v5 clutch", uploader: "GMID Klipler", duration: 74, size: 48_200_000, thumbnail: thumb("#c9a35a", "#2f3235", "CoD2"), finishedAt: now() - 600_000 }),
  dl({ title: "Lofi oyun müzikleri · 1 saat", uploader: "Chill Malikâne", quality: "MP3", audioOnly: true, duration: 3600, size: 86_000_000, thumbnail: thumb("#35a0a2", "#121417", "LOFI"), finishedAt: now() - 86_400_000, playlist: "GMID Lofi" }),
  dl({ title: "Gece Sürüşü", uploader: "Chill Malikâne", quality: "MP3", audioOnly: true, duration: 186, size: 7_400_000, thumbnail: thumb("#7848a8", "#121417", "2"), finishedAt: now() - 86_400_000, playlist: "GMID Lofi" }),
  dl({ title: "Minecraft sunucumuzun turu", uploader: "@gmid", site: "Instagram", quality: "1080p", duration: 45, size: 22_000_000, thumbnail: thumb("#e06a6a", "#7848a8", "REELS"), finishedAt: now() - 2 * 86_400_000 }),
  dl({ title: "Yeryüzü Şarkısı (2026)", uploader: "", site: "Generic", quality: "1080p", duration: 7116, filePath: "ornek/film.mp4", size: 2_100_000_000, thumbnail: thumb("#0b203e", "#e3c270", "FİLM"), finishedAt: now() - 7_200_000 }),
  dl({ title: "Stardew Valley ortak çiftlik planı", uploader: "Çiftçi Abi", quality: "1440p", duration: 1260, size: 640_000_000, thumbnail: thumb("#5cc08a", "#0b203e", "STARDEW"), finishedAt: now() - 3 * 86_400_000 }),
];
const liveMap: Record<string, Live> = {};
setInterval(() => {
  const d = downloadsList.find((x) => x.status === "downloading");
  if (!d) return;
  const l = (liveMap[d.id] ??= { id: d.id, progress: d.progress, speed: 6_400_000, eta: 0, downloaded: 0, total: d.size, phase: "download" });
  l.progress = Math.min(0.97, l.progress + 0.004);
  l.speed = 5_800_000 + Math.random() * 1_400_000;
  l.eta = Math.round(((1 - l.progress) * (d.size ?? 0)) / l.speed);
  emit("downloads-progress", Object.values(liveMap));
}, 1000);
const probeResult: Probe = {
  url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ", videoId: "dQw4w9WgXcQ", title: "GMID Malikâne turu — 4K", uploader: "Merkut Studios", site: "Youtube",
  duration: 212, thumbnail: thumb("#e3c270", "#0b203e", "GMID TOOL"),
  options: [
    { id: "2160", label: "2160p · 4K", detail: "MKV", size: 912_000_000, audioOnly: false, recommended: false },
    { id: "1440", label: "1440p · 2K", detail: "MKV", size: 402_000_000, audioOnly: false, recommended: false },
    { id: "1080", label: "1080p", detail: "60 fps · MP4", size: 168_000_000, audioOnly: false, recommended: true },
    { id: "720", label: "720p", detail: "MP4", size: 74_000_000, audioOnly: false, recommended: false },
    { id: "480", label: "480p", detail: "MP4", size: 31_000_000, audioOnly: false, recommended: false },
    { id: "mp3", label: "Sadece ses", detail: "MP3", size: 3_400_000, audioOnly: true, recommended: false },
  ],
  audioLangs: [{ code: "tur", label: "Türkçe" }, { code: "eng", label: "İngilizce" }],
  subtitles: [{ code: "tr", label: "Türkçe" }, { code: "en", label: "İngilizce" }, { code: "de", label: "Almanca" }],
};

// ---- Oyunlar ----
const gameTags: string[][] = [
  ["Roguelike", "Hack and Slash", "Zor", "Tek oyunculu", "Fantastik"],
  ["FPS", "Rekabetçi", "Çok oyunculu", "Taktik"],
  ["Soulslike", "Açık dünya", "Zor", "Fantastik", "Atmosferik", "Co-op"],
  ["Rahatlatıcı", "Piksel grafik", "Co-op", "Üretim"],
  ["Battle Royale", "Çok oyunculu", "İnşa"],
  ["FPS", "Taktik", "Rekabetçi", "Çok oyunculu"],
  ["Sandbox", "Hayatta kalma", "Co-op", "Üretim", "Açık dünya"],
  ["Metroidvania", "Zor", "Atmosferik", "Piksel grafik"],
  ["Açık dünya", "Hikâye odaklı", "Atmosferik"],
];
const gameNames: [string, string, string, number, string[], number][] = [
  // ad, kaynak, renk, Steam dakikası, türler, yıl
  ["Hades II", "steam", "#7848a8", 2950, ["Aksiyon", "Bağımsız", "RPG"], 2025],
  ["Counter-Strike 2", "steam", "#c9a35a", 41230, ["Aksiyon", "Ücretsiz Oyna"], 2023],
  ["Elden Ring", "steam", "#8a7646", 9380, ["Aksiyon", "RPG"], 2022],
  ["Stardew Valley", "steam", "#5cc08a", 4410, ["Bağımsız", "RPG", "Simülasyon"], 2016],
  ["Fortnite", "epic", "#35a0a2", 0, ["Aksiyon"], 2017],
  ["Valorant", "manual", "#e06a6a", 0, ["Aksiyon"], 2020],
  ["Minecraft", "manual", "#5c8a3a", 0, ["Macera"], 2011],
  ["Hollow Knight", "steam", "#4a6a9a", 0, ["Aksiyon", "Bağımsız", "Macera"], 2017],
  ["Red Dead Redemption 2", "archive", "#9a4a3a", 0, ["Aksiyon", "Macera"], 2019],
];
/** Geliştirici, yayımcı, tasarımcı, yönetmen (gerçek künyeler). */
const kunyeler: [string[], string[], string[], string[]][] = [
  [["Supergiant Games"], ["Supergiant Games"], ["Greg Kasavin", "Eduardo Gorinstein"], ["Amir Rao"]],
  [["Valve"], ["Valve"], [], []],
  [["FromSoftware"], ["Bandai Namco Entertainment", "FromSoftware"], ["Hiroshi Yoshida", "Yuji Kaneko"], ["Hidetaka Miyazaki", "Yui Tanimura"]],
  [["ConcernedApe"], ["ConcernedApe"], ["Eric Barone"], []],
  [["Epic Games"], ["Epic Games"], ["Darren Sugg"], []],
  [["Riot Games"], ["Riot Games"], ["Trevor Romleski", "Salvatore Garozzo"], ["David Nottingham"]],
  [["Mojang Studios"], ["Mojang Studios", "Xbox Game Studios"], ["Markus Persson", "Jens Bergensten"], []],
  [["Team Cherry"], ["Team Cherry"], ["Ari Gibson", "William Pellen"], []],
  [["Rockstar Games"], ["Rockstar Games"], [], []],
];
const libGames: Game[] = gameNames.map(([name, source, color, minutes, genres, year], i) => ({
  id: `g${i}`, name, source: source as Game["source"], sourceId: String(1000 + i), installDir: null, exes: [], launch: null,
  steamAppid: source === "steam" ? 1000 + i : null, cover: thumb(color, "#121417", name.toUpperCase()), header: null,
  developer: kunyeler[i][0][0], publisher: kunyeler[i][1][0],
  developers: kunyeler[i][0], publishers: kunyeler[i][1], designers: kunyeler[i][2], directors: kunyeler[i][3], year, description: "Kısa oyun açıklaması Steam mağazasından Türkçe gelir.", genres, categories: ["Tek oyunculu"],
  tags: gameTags[i], inLibrary: i < 7,
  platformMinutes: minutes, platformLastPlayed: null, hidden: false, addedAt: now() - 9 * 86_400_000,
  playedSeconds: 0, sessions: 0, lastPlayed: null, runningSince: null,
}));
const playSessions: PlaySession[] = [];
{
  const weights = [5, 4, 2, 2, 1, 2, 1, 0, 0];
  let k = 0;
  for (let day = 20; day >= 0; day--) {
    const n = (day * 7 + 3) % 4;
    for (let j = 0; j < n; j++) {
      const gi = (day * 3 + j * 5) % 7;
      const secs = Math.round((25 + ((day * 37 + j * 53) % 140)) * 60 * (weights[gi] / 3 + 0.4));
      const start = now() - day * 86_400_000 - (j + 1) * 4 * 3_600_000;
      playSessions.push({ id: `s${k++}`, gameId: libGames[gi].id, startedAt: start, endedAt: start + secs * 1000, seconds: secs });
    }
  }
  for (const g of libGames) {
    const mine = playSessions.filter((s) => s.gameId === g.id);
    g.playedSeconds = mine.reduce((t, s) => t + s.seconds, 0);
    g.sessions = mine.length;
    g.lastPlayed = mine.length ? Math.max(...mine.map((s) => s.endedAt ?? s.startedAt)) : null;
  }
  // Denemede `mock.oyunBitti` varsa açık oyun yok: Giriş Salonu oyun sonu özetini gösterir.
  if (localStorage.getItem("mock.oyunBitti")) {
    for (const g of [0, 1, 2]) {
      const son = now() - 20 * 60_000 - g * 86_400_000;
      playSessions.push({ id: `b${g}`, gameId: libGames[0].id, startedAt: son - (g ? 80 : 310) * 60_000, endedAt: son, seconds: (g ? 80 : 310) * 60 });
    }
    libGames[0].lastPlayed = now() - 20 * 60_000;
  } else libGames[0].runningSince = now() - 47 * 60_000;
}

// ---- Puanlarım ----
const sc = (g: number, st: number | null, e: number, v: number, p: number | null) => ({ gameplay: g, story: st, enjoyment: e, visuals: v, performance: p });
const reviews: Review[] = (
  [
    ["g0", sc(9, 8, 10, 9, 9), 0, "Bir tur daha derken sabah oldu.", "finished", "yes", "Zagreus'tan bile iyi. ||Son boss'ta Chronos ikinci fazda saati durduruyor||, kalkanı aç."],
    ["g1", sc(8, null, 8, 7, 6), 0, "Arkadaşlarla akşamları vazgeçilmez.", "playing", "yes", null],
    ["g2", sc(10, 9, 10, 10, 6), 0.5, "Zor ama her ölüm bir ders.", "completed", "yes", "Malenia için bleed build."],
    ["g3", sc(8, 6, 9, 8, 10), 0, "Kafa dağıtmak için birebir.", "playing", "maybe", null],
    ["g4", sc(6, null, 5, 7, 7), 0, "Eskisi gibi değil.", "dropped", "no", null],
    ["g7", sc(9, 8, 9, 9, 9), 0, "Metroidvania'nın zirvesi.", "finished", "yes", null],
    ["g8", sc(8, 10, 9, 10, 7), 0, "Arthur'u unutmak mümkün değil.", "finished", "yes", "PS4'te oynadım."],
  ] as [string, Scores, number, string, ReviewStatus, Recommend, string | null][]
).map(([gid, scores, adjust, oneLiner, status, recommend, notes], i) => ({
  id: `r${i}`, author: "me", subjectKind: "game" as const, subjectId: gid, scores, adjust, extra: null,
  overall: overallOf(scores, adjust) ?? 7, oneLiner, notes, status, recommend,
  finishedAt: status === "finished" || status === "completed" ? now() - i * 20 * 86_400_000 : null,
  createdAt: now() - i * 86_400_000, updatedAt: now() - i * 86_400_000,
}));

// ---- Algılanan, kütüphanede olmayan oyunlar ----
const suggestions = [
  { path: "d:\\games\\gtav\\gta5.exe", exe: "gta5.exe", name: "Grand Theft Auto V", reason: "discord" as const, seenAt: now() - 5 * 60_000 },
  { path: "c:\\oyunlar\\hollow knight\\hollow_knight.exe", exe: "hollow_knight.exe", name: "Hollow Knight", reason: "fullscreen" as const, seenAt: now() - 3 * 86_400_000 },
];

// ---- Oyun Modu ----
let gameMode = { active: false, reason: null as "manual" | "auto" | null, since: null as number | null, quiet: true, stopBackground: true, modeller: true };
let sesModelleri = [
  { id: "large", ad: "En doğru", kullanim: "secili", boyutMb: 1081, bellekte: true, silinebilir: false },
  { id: "small", ad: "Hızlı", kullanim: "yedek", boyutMb: 190, bellekte: false, silinebilir: false },
  { id: "large-full", ad: "En doğru (tam boy)", kullanim: "bos", boyutMb: 3095, bellekte: false, silinebilir: true },
  { id: "toparla", ad: "Yazıyı toparlama", kullanim: "bos", boyutMb: 3773, bellekte: false, silinebilir: true },
];

// ---- Klipler ----
const clipList: Clip[] = (
  [
    ["g1", "nvidia", "clip", "Counter-strike 2 2026.10.11 - 21.33.12.02.DVR", "ACE · Mirage", 30, 48_000_000, "#c9a35a", 0.2, true],
    ["g1", "nvidia", "clip", "Counter-strike 2 2026.10.11 - 20.10.44.01.DVR", null, 30, 46_000_000, "#a8843a", 1.5, false],
    ["g1", "nvidia", "clip", "Counter-strike 2 2026.10.10 - 23.02.10.03.DVR", "Clutch 1v3", 60, 95_000_000, "#8a6a2a", 20, false],
    ["g0", "xbox", "clip", "Hades II 2026-10-11 18-05-00", null, 45, 31_000_000, "#7848a8", 3, false],
    ["g0", "steam", "shot", "20261011181233_1", null, null, 2_400_000, "#9a58c8", 3.2, true],
    ["g0", "steam", "shot", "20261011181530_1", null, null, 2_100_000, "#5a3888", 3.3, false],
    ["g2", "nvidia", "clip", "Elden Ring 2026.10.09 - 22.40.11.04.DVR", "Malenia ikinci faz", 120, 230_000_000, "#8a7646", 50, true],
    ["g5", "nvidia", "clip", "Valorant 2026.10.11 - 12.40.00.01.DVR", null, 20, 28_000_000, "#e06a6a", 8, false],
    ["g5", "nvidia", "shot", "Valorant Screenshot 2026.10.11 - 12.41.00.01", null, null, 3_100_000, "#c04a4a", 8.1, false],
    [null, "obs", "clip", "2026-10-08 19-00-12", null, 300, 410_000_000, "#3a5a7a", 70, false],
  ] as [string | null, Clip["source"], Clip["kind"], string, string | null, number | null, number, string, number, boolean][]
).map(([gameId, source, kind, name, title, duration, size, color, hoursAgo, favorite], i) => ({
  id: `c${i}`, path: "/ornek/klip.mp4", name, kind, source, gameId, gameHint: gameId ? null : "Desktop", title, size, duration,
  width: 1920, height: 1080, thumb: thumb(color, "#121417", (title ?? name).slice(0, 18).toUpperCase()), favorite,
  createdAt: now() - hoursAgo * 3_600_000,
}));

// ---- Film & Dizi ----
const poster = (c: string, t: string) =>
  "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="200" height="300"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c}"/><stop offset="1" stop-color="#0c0d10"/></linearGradient></defs><rect width="200" height="300" fill="url(#g)"/><text x="14" y="270" font-family="Segoe UI,sans-serif" font-size="20" font-weight="800" fill="rgba(255,255,255,.9)">${t}</text></svg>`);
const titles: Title[] = (
  [
    ["t0", "movie", "Başlangıç", "Inception", 2010, "#2a4a6a", ["Christopher Nolan"], ["Leonardo DiCaprio", "Joseph Gordon-Levitt", "Elliot Page"], ["Bilimkurgu", "Aksiyon", "Gerilim"], 148, null],
    ["t1", "series", "Breaking Bad", null, 2008, "#4a6a2a", ["Vince Gilligan"], ["Bryan Cranston", "Aaron Paul"], ["Suç", "Dram", "Gerilim"], null, 5],
    ["t2", "movie", "Esaretin Bedeli", "The Shawshank Redemption", 1994, "#6a4a2a", ["Frank Darabont"], ["Tim Robbins", "Morgan Freeman"], ["Dram"], 142, null],
    ["t3", "series", "Dark", null, 2017, "#2a2a4a", ["Baran bo Odar", "Jantje Friese"], ["Louis Hofmann", "Lisa Vicari"], ["Bilimkurgu", "Gizem"], null, 3],
    ["t4", "movie", "Yıldızlararası", "Interstellar", 2014, "#3a3a5a", ["Christopher Nolan"], ["Matthew McConaughey", "Anne Hathaway"], ["Bilimkurgu", "Dram"], 169, null],
    ["t5", "movie", "Dune: İkinci Bölüm", "Dune: Part Two", 2024, "#7a5a2a", ["Denis Villeneuve"], ["Timothée Chalamet", "Zendaya"], ["Bilimkurgu", "Macera"], 166, null],
  ] as [string, "movie" | "series", string, string | null, number, string, string[], string[], string[], number | null, number | null][]
).map(([id, kind, name, original, year, color, directors, cast, genres, runtime, seasons], i) => ({
  id, kind, name, original, year, poster: poster(color, name.toUpperCase().slice(0, 14)),
  summary: "Kısa özet Türkçe Vikipedi'den gelir. Filmin konusu birkaç cümleyle anlatılır; spoiler içermez.",
  directors, cast, genres, runtime, seasons, episodes: seasons ? seasons * 10 : null, wikiTitle: original ?? name, addedAt: now() - i * 86_400_000,
}));
const tsc = (st: number, ac: number, di: number, pa: number, en: number) => ({ story: st, acting: ac, direction: di, pace: pa, enjoyment: en });
const titleReviews: Review[] = (
  [
    ["t0", tsc(9, 9, 10, 8, 10), "Rüya içinde rüya, sonu hâlâ tartışılıyor.", "watched", "yes", { where: "Sinema", with: "Arkadaşlarla" }],
    ["t1", tsc(10, 10, 9, 8, 10), "Say my name.", "watching", "yes", { season: 4, episode: 6, where: "Netflix" }],
    ["t2", tsc(10, 10, 9, 8, 10), "Umut asla ölmez.", "watched", "yes", { where: "Televizyon" }],
    ["t3", tsc(9, 8, 9, 6, 8), "Kafa karıştırıcı ama değer.", "dropped", "maybe", { season: 2, episode: 3, where: "Netflix" }],
    ["t5", null, "Herkes ikincisinin daha iyi olduğunu söylüyor.", "watchlist", null, null],
  ] as [string, Scores | null, string, ReviewStatus, Recommend | null, ReviewExtra | null][]
).map(([tid, scores, oneLiner, status, recommend, extra], i) => ({
  id: `tr${i}`, author: "me", subjectKind: "title" as const, subjectId: tid, scores: scores ?? {}, adjust: 0, extra,
  overall: scores ? overallOf(scores, 0, "title") : null, oneLiner, notes: null, status, recommend,
  finishedAt: status === "watched" ? now() - i * 30 * 86_400_000 : null, createdAt: now() - i * 86_400_000, updatedAt: now() - i * 86_400_000,
}));

// ---- Kendi çalma listeleri ----
const userPlaylists: UserPlaylist[] = [];

// ---- Sesle yazma ----
const dictation: DictationStatus = {
  supported: true, enabled: false, whisperReady: true, gpuInstalled: true, gpuActive: true, gpuError: null, gpuPreparing: false, ready: true, gpuName: "NVIDIA GeForce RTX 4060", activeModel: "En doğru",
  llmInstalled: false, phase: "idle", lastError: null, bekleme: [now() - 3_600_000, "GMID yeni açılmıştı"],
  history: [
    { text: "Yarın akşam 9'da Valorant turnuvası var, herkes Discord'da olsun.\n\nKazanan takıma Steam kartı veriyoruz.", raw: "yarın akşam dokuzda valorant turnuvası var herkes discordda olsun ee kazanan takıma steam kartı veriyoruz", at: now() - 120_000, ms: 1840, tidied: true, engine: "En doğru · NVIDIA GeForce RTX 4060" },
    { text: "Toplantı cuma günü saat 3'te.", raw: "toplantı perşembe yok yok cuma günü saat üçte", at: now() - 600_000, ms: 2210, tidied: true, engine: "En doğru · NVIDIA GeForce RTX 4060" },
    { text: "Akşam GMD sunucusunda buluşalım, videoyu da kiraladım.", raw: "akşam gmd sunucusunda buluşalım videoyu da kiraladım", at: now() - 900_000, ms: 4500, tidied: false, engine: "En doğru · işlemci", hint: "Mikrofon çok kısık: yaklaş ya da Ayarlar → Ses ve mikrofon'dan seviyesini yükselt." },
  ],
};
let dictRules = [{ from: "GMI", to: "GMID", hits: 4 }];
let mockDns: string | null = null;
let dictLearn: { id: number; from: string; to: string; added?: boolean }[] = [{ id: 1, from: "videoyu", to: "VDS", added: true }, { id: 2, from: "gmd", to: "GMID" }];

// ---- Yazılar ----
let unState = { running: false, removed: false };
const mockPrograms = [
  { id: "HKLM\\...\\Coolapp_is1", name: "Coolapp 2.1 (x64)", version: "2.1.0", publisher: "Acme", location: "C:\\Program Files\\Coolapp", uninstall: "\"C:\\Program Files\\Coolapp\\unins000.exe\"", exe: "C:\\Program Files\\Coolapp\\coolapp.exe", sizeKb: 184_000, date: "20250911", kind: "app", note: "", folder: "C:\\Program Files\\Coolapp", scope: "machine", arch: "64", installer: "Inno Setup" },
  { id: "HKLM\\...\\7zip", name: "7-Zip 23.01 (x64)", version: "23.01", publisher: "Igor Pavlov", location: "C:\\Program Files\\7-Zip", uninstall: "C:\\Program Files\\7-Zip\\Uninstall.exe", exe: "", sizeKb: 5_600, date: "20240102", kind: "app", note: "", folder: "C:\\Program Files\\7-Zip", scope: "machine", arch: "64", installer: "Kendi kaldırıcısı" },
  { id: "HKCU\\...\\Discord", name: "Discord", version: "1.0.9170", publisher: "Discord Inc.", location: "C:\\Users\\ali\\AppData\\Local\\Discord", uninstall: "...", exe: "", sizeKb: 410_000, date: "20260301", kind: "app", note: "", folder: "C:\\Users\\ali\\AppData\\Local\\Discord", scope: "user", arch: "", installer: "Squirrel" },
  { id: "HKLM\\...\\VLC", name: "VLC media player", version: "3.0.21", publisher: "VideoLAN", location: "C:\\Program Files\\VideoLAN\\VLC", uninstall: "...", exe: "", sizeKb: 170_000, date: "20250520", kind: "app", note: "", folder: "C:\\Program Files\\VideoLAN\\VLC", scope: "machine", arch: "64", installer: "Kendi kaldırıcısı" },
  { id: "HKLM\\...\\Steam App 730", name: "Counter-Strike 2", version: "", publisher: "Valve", location: "D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive", uninstall: "steam://uninstall/730", exe: "", sizeKb: 34_000_000, date: "", kind: "game", note: "Oyun: kayıtların (save) buluta yedekli değilse kaldırınca kaybolabilir.", folder: "D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive", scope: "machine", arch: "64", installer: "Steam" },
  { id: "HKLM\\...\\{AMD}", name: "AMD Chipset Software", version: "7.09.23.2230", publisher: "Advanced Micro Devices, Inc.", location: "", uninstall: "MsiExec.exe /X{AMD}", exe: "", sizeKb: 15_900, date: "", kind: "driver", note: "Sürücü ya da donanım yazılımı: kaldırırsan ses, görüntü, ağ, RGB ya da fan kontrolü gibi şeyler çalışmayabilir.", folder: "", scope: "machine", arch: "64", installer: "MSI (Windows Installer)" },
  { id: "HKLM\\...\\{VC}", name: "Microsoft Visual C++ 2015-2022 Redistributable (x64)", version: "14.40.33810", publisher: "Microsoft Corporation", location: "", uninstall: "\"C:\\ProgramData\\Package Cache\\{VC}\\VC_redist.x64.exe\" /uninstall", exe: "", sizeKb: 20_000, date: "20240611", kind: "runtime", note: "Çalışma ortamı: başka programlar ve oyunlar buna ihtiyaç duyabilir; kaldırırsan onlar açılmayabilir. Emin değilsen dokunma.", folder: "", scope: "machine", arch: "32", installer: "Kurulum paketi" },
  { id: "HKCU\\...\\Teams", name: "Microsoft Teams", version: "1.7", publisher: "Microsoft Corporation", location: "", uninstall: "...", exe: "", sizeKb: 0, date: "20250101", kind: "microsoft", note: "Microsoft programı: bazı Windows özellikleri buna bağlı olabilir; ne olduğunu biliyorsan kaldır.", folder: "C:\\Users\\ali\\AppData\\Local\\Microsoft\\Teams", scope: "user", arch: "", installer: "Squirrel" },
];
const karaokeReady = new Set<string>();
const karaokeOnline = new Map<string, { file: string; title: string; url: string; offset: number; score: number }>();
let karaokeRecs: { path: string; name: string; size: number; modified: number }[] = [];
/** Adreste `?kablo=yok`: Ses Paneli'nin kurulum hâli denenir. */
let kabloVar = !location.search.includes("kablo=yok");
const karakterler: { id: string; ad: string; olusturma: number; parcalar: { dosya: string; sn: number; yol: string }[] }[] = [];
const karaokeOf = (id: string) => {
  const online = karaokeOnline.get(id) ?? null;
  const sep = karaokeReady.has(id);
  return {
    ready: sep || !!online,
    music: online ? `/mock/Karaoke/${id}/${online.file}` : sep ? `/mock/Karaoke/${id}/muzik.m4a` : null,
    vocals: sep ? `/mock/Karaoke/${id}/vokal.m4a` : null,
    downloadMb: karaokeReady.size ? 0 : 123,
    online,
    separated: sep,
  };
};

const lyric = (start: number, text: string): Segment => {
  const words = text.split(" ");
  const step = 2.6 / words.length;
  return { start, end: start + 3, text, words: words.map((w, i) => ({ start: start + i * step, end: start + (i + 1) * step, text: w })) };
};
const transcripts: Record<string, Transcript> = {};
const demoLyrics = [
  "Gece yine uzun, yol yine sessiz", "Farlarda kayan şehir ışıkları", "Radyoda eski bir şarkı çalıyor",
  "Ve ben seni düşünüyorum hâlâ", "Malikânenin kapısı aralık", "Şöminede çıtırdayan odunlar",
  "Bu gece de oyun bitmeyecek", "Sabaha kadar biz buradayız", "Gece sürüşü, gece sürüşü", "Yıldızlar yolu gösteriyor",
];

function preview(body: string) {
  return body.split("\n").map((l) => l.replace(/^[#>\-*+\s]*(\[[ x]\])?\s*/, "").replace(/[*_`]/g, "").trim()).filter(Boolean).join(" · ").slice(0, 140);
}

function snapshot() {
  return {
    now: now(),
    stopwatch: { running: sw.started !== null, elapsedMs: sw.accum + (sw.started ? now() - sw.started : 0), laps: [...sw.laps] },
    countdowns: countdowns.map((c) => ({ ...c })),
  };
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const cat = (category: string, list: [string, string, string?][], source: InstallItem["source"] = "winget"): InstallItem[] =>
  list.map(([id, name, note]) => ({ id, name, category, source, note: note ?? null, url: null }));
const installCatalog: InstallItem[] = [
  ...cat("Tarayıcılar", [["Google.Chrome", "Google Chrome"], ["Mozilla.Firefox", "Firefox"], ["Brave.Brave", "Brave"], ["Opera.OperaGX", "Opera GX"]]),
  ...cat("Oyun platformları", [["Valve.Steam", "Steam"], ["EpicGames.EpicGamesLauncher", "Epic Games"], ["ElectronicArts.EADesktop", "EA app"], ["Ubisoft.Connect", "Ubisoft Connect"], ["Blizzard.BattleNet", "Battle.net"], ["RiotGames.Valorant.EU", "VALORANT", "Riot Client ile gelir"]]),
  ...cat("İletişim", [["Discord.Discord", "Discord"], ["Telegram.TelegramDesktop", "Telegram"]]),
  { id: "9NKSQGP7F2NH", name: "WhatsApp", category: "İletişim", source: "msstore", note: "Microsoft Store'dan", url: null },
  ...cat("Araçlar", [["Anthropic.Claude", "Claude"], ["RARLab.WinRAR", "WinRAR"], ["7zip.7zip", "7-Zip"], ["Notepad++.Notepad++", "Notepad++"], ["Microsoft.PowerToys", "PowerToys"], ["voidtools.Everything", "Everything", "Anında dosya arama"]]),
  ...cat("Medya", [["VideoLAN.VLC", "VLC"], ["Spotify.Spotify", "Spotify"], ["OBSProject.OBSStudio", "OBS Studio"]]),
  { id: "nvidia-app", name: "NVIDIA App", category: "Donanım", source: "web", url: "https://www.nvidia.com/tr-tr/software/nvidia-app/", note: "winget'te yok: indirme sayfası açılır" },
  ...cat("Donanım", [["Guru3D.Afterburner", "MSI Afterburner"], ["Logitech.GHUB", "Logitech G HUB"], ["CPUID.CPU-Z", "CPU-Z"]]),
  ...cat("Oyun bileşenleri", [["Microsoft.VCRedist.2015+.x64", "Visual C++ (2015-2022)", "Çoğu oyun ister"], ["Microsoft.DirectX", "DirectX (eski oyunlar)"]]),
];
let installList: InstallItem[] = ["Google.Chrome", "Valve.Steam", "Discord.Discord", "Anthropic.Claude", "RARLab.WinRAR", "EpicGames.EpicGamesLauncher", "nvidia-app", "VideoLAN.VLC", "7zip.7zip"]
  .map((i) => installCatalog.find((c) => c.id === i)!)
  .filter(Boolean);
let installRun: InstallRun = { running: false, stopping: false, steps: [], started: null, finished: null };
let installStop = false;
const watchRules: Record<string, { online: boolean; minPlayers: number | null }> = {};
const mixApps = [
  { pid: 4120, name: "VALORANT", exe: "valorant-win64-shipping.exe", level: 0.8, muted: false, active: true },
  { pid: 2210, name: "Discord", exe: "discord.exe", level: 0.55, muted: false, active: true },
  { pid: 3300, name: "Spotify", exe: "spotify.exe", level: 0.3, muted: false, active: true },
  { pid: 5100, name: "Chrome", exe: "chrome.exe", level: 1, muted: true, active: false },
  { pid: 0, name: "Sistem sesleri", exe: "", level: 0.6, muted: false, active: false },
];
const day = 86_400_000;
const gw = (id: string, title: string, store: string, platforms: string, worth: string | null, ends: number | null, color: string, upcoming = false) => ({
  id, title, store, platforms, worth, ends, upcoming, starts: upcoming ? now() + 4 * day : now() - day,
  image: resimCiz(color, "#121417", title.toUpperCase()), url: "https://store.epicgames.com/tr/free-games",
});
let dealsSnap = {
  free: [
    gw("epic-1", "Hogwarts Legacy", "epic", "PC, Epic Games Store", "₺1.799,00", now() + 2 * day + 3_600_000, "#6b4aa8"),
    { ...gw("gp-2", "Rogue Lords", "steam", "PC, Steam", "$19.99", now() + 5 * day, "#3a5f8a"), giver: "fanatical" },
    { ...gw("gp-3", "Alan Wake", "steam", "PC, Steam", "$14.99", now() + 9 * 3_600_000, "#7a3a3a"), giver: "indiegala" },
    gw("gp-4", "Ghostrunner", "prime", "PC, DRM-Free", "$29.99", now() + 20 * day, "#3a7a5a"),
    gw("gp-5", "Sackboy Weekend", "playstation", "PS4, PS5", null, now() + 2 * day, "#2a4a9a"),
    gw("gp-6", "Halo Free Weekend", "xbox", "Xbox Series X|S, Xbox One", null, null, "#2a7a2a"),
  ],
  upcoming: [gw("epic-9", "Mystery Game", "epic", "PC, Epic Games Store", null, now() + 11 * day, "#4a4a4a", true)],
  wishlist: [
    { gameId: "g2", name: "Baldur's Gate 3", cover: thumb("#8a5a2a", "#121417", "BG3"), store: "Steam", price: "$41.99", regular: "$59.99", discount: 30, url: "https://store.steampowered.com/app/1086940" },
    { gameId: "g5", name: "Hades II", cover: thumb("#5a2a6a", "#121417", "HADES"), store: "GOG", price: "$22.49", regular: "$29.99", discount: 25, url: "https://www.gog.com" },
  ],
  wishCount: 4,
  fetchedAt: now() - 40 * 60_000,
  error: null as string | null,
};
let updateStatus = { current: 29 as number | null, latest: null as unknown, available: false, checkedAt: null as number | null, error: null as string | null, progress: null as number | null };

let followed = [
  { appid: 252490, name: "Rust", checked: Date.now() - 40 * 60_000, error: null as string | null, updates: [
    { gid: "r3", title: "December Update", url: "https://store.steampowered.com/news/app/252490", date: Math.floor(Date.now() / 1000) - 2 * 86400, kind: "patch",
      summary: "Yeni bir anıt, elektrik sisteminde iyileştirmeler, yeni silah görünümleri ve yüzlerce hata düzeltmesi. Sunucular zorunlu silme ile yeniden başlıyor." },
    { gid: "r2", title: "Twitch Drops Round 31", url: "https://twitch.facepunch.com", date: Math.floor(Date.now() / 1000) - 6 * 86400, kind: "drops",
      summary: "Katılan yayıncıları izleyerek özel görünümler kazan. Kick Drops da bu turda açık." },
    { gid: "r1", title: "November Update", url: "https://store.steampowered.com/news/app/252490", date: Math.floor(Date.now() / 1000) - 33 * 86400, kind: "patch",
      summary: "Yeni araçlar, balıkçılık değişiklikleri ve performans iyileştirmeleri." },
  ] },
  { appid: 730, name: "Counter-Strike 2", checked: Date.now() - 40 * 60_000, error: null as string | null, updates: [
    { gid: "c1", title: "Counter-Strike 2 Update", url: "https://store.steampowered.com/news/app/730", date: Math.floor(Date.now() / 1000) - 86400, kind: "patch",
      summary: "[ MAPS ] Dust II'de görüş hattı düzeltmeleri. [ GAMEPLAY ] Bomba kurma sesi iyileştirildi." },
    { gid: "c0", title: "Operation Riptide Returns", url: "https://store.steampowered.com/news/app/730", date: Math.floor(Date.now() / 1000) - 20 * 86400, kind: "season",
      summary: "Yeni operasyon: görevler, yıldızlar ve ödül kutusu." },
  ] },
] as { appid: number; name: string; checked: number; error: string | null; updates: { gid: string; title: string; url: string; date: number; summary: string; kind: string; image?: string }[] }[];

const soundpad = {
  config: {
    enabled: true, soundVolume: 0.5, micVolume: 1, passthrough: true, monitor: true, monitorVolume: 0.5, micId: "", stopKey: "Numpad0", overlap: false,
    voice: { preset: "off", pitch: 0, hearSelf: false, keys: false },
    pads: [
      { id: "p1", key: "Numpad1", path: "C:\\Müzik\\Tarkan - Şımarık.mp3", name: "Tarkan - Şımarık", volume: 1 },
      { id: "p2", key: "Numpad2", path: "C:\\Sesler\\bruh.wav", name: "bruh", volume: 1.4 },
      { id: "p3", key: "Numpad3", path: "C:\\Sesler\\alkis.mp3", name: "alkış", volume: 1 },
      { id: "p4", key: "", path: "C:\\Sesler\\silinmis.mp3", name: "silinmiş ses", volume: 1 },
    ],
  },
  playing: [] as string[],
};

let lecture: Record<string, unknown> | null = null;
let lectureTimer: ReturnType<typeof setInterval> | undefined;
const lectureIdle = { supported: true, recording: false, paused: false, finishing: false, title: "", startedAt: 0, elapsed: 0, level: 0, segments: [], busy: false, draft: "", error: null, noteId: null, audio: null };
const LECTURE_LINES = [
  "Bugün türevin tanımıyla başlıyoruz. Bir fonksiyonun bir noktadaki türevi, o noktadaki teğetin eğimidir.",
  "Limit tanımını hatırlayalım: h sıfıra giderken f(x+h) eksi f(x) bölü h.",
  "Örnek olarak x kare fonksiyonunu alalım; türevi 2x çıkıyor, tahtaya yazıyorum.",
  "Ödev olarak kitabın 42. sayfasındaki ilk on soruyu çözün, perşembe kontrol edeceğim.",
];

let convJobs: Record<string, unknown>[] = [];
const belgeJobs: { id: string; name: string; label: string; output: string; status: string; progress: number; note: string; error: string }[] = [];
let convTimer: ReturnType<typeof setInterval> | undefined;

export async function handle(cmd: string, a: Record<string, unknown>): Promise<unknown> {
  switch (cmd) {
    case "lecture_status":
      return lecture ?? lectureIdle;
    case "lecture_start": {
      lecture = { ...lectureIdle, recording: true, title: (a.title as string) || "Ders", startedAt: now(), audio: a.keepAudio ? "C:\\Belgeler\\GMID Tool\\Dersler\\Fizik.wav" : null, segments: [] };
      let t = 0;
      clearInterval(lectureTimer);
      lectureTimer = setInterval(() => {
        if (!lecture || !lecture.recording || lecture.paused) return;
        t += 1;
        lecture.elapsed = (lecture.elapsed as number) + 5;
        lecture.level = 0.2 + Math.random() * 0.5;
        const segs = lecture.segments as { at: number; text: string }[];
        // Her 5 tikte bir parça kesinleşir; arada taslak sözcük sözcük büyür.
        const line = LECTURE_LINES[Math.floor((t - 1) / 5)];
        if (line) {
          const words = line.split(" ");
          const k = (t - 1) % 5;
          if (k === 4) {
            segs.push({ at: segs.length * 25, text: line });
            lecture.draft = "";
          } else lecture.draft = words.slice(0, Math.ceil(((k + 1) / 4) * words.length)).join(" ");
        }
        emit("lecture-changed");
      }, 700);
      emit("lecture-changed");
      return lecture;
    }
    case "lecture_pause":
      if (lecture) lecture.paused = a.paused;
      emit("lecture-changed");
      return lecture;
    case "lecture_stop":
      if (lecture) {
        lecture.recording = false;
        lecture.finishing = true;
        clearInterval(lectureTimer);
        setTimeout(() => {
          if (lecture) Object.assign(lecture, { finishing: false, noteId: "n1" });
          emit("lecture-changed");
        }, 1200);
      }
      emit("lecture-changed");
      return lecture;
    case "lecture_clear":
      lecture = null;
      return lectureIdle;
    case "soundpad_status":
    case "soundpad_voice":
    case "soundpad_save":
    case "soundpad_add": {
      if (cmd === "soundpad_save") soundpad.config = a.config as typeof soundpad.config;
      if (cmd === "soundpad_voice") soundpad.config.voice = a.voice as typeof soundpad.config.voice;
      if (cmd === "soundpad_add")
        for (const p of a.paths as string[])
          soundpad.config.pads.push({ id: String(Date.now()), key: "Numpad5", path: p, name: p.split(/[\\/]/).pop() ?? p, volume: 1 });
      return {
        supported: true, config: structuredClone(soundpad.config), running: soundpad.config.enabled, error: null, karisiyor: false, playing: [...soundpad.playing],
        missing: ["p4"], keyErrors: {}, ffmpeg: true,
        voices: [
          ["off", "Kendi sesim", "Değiştirmeden", false], ["deep", "Kalın", "Daha tok, derin bir ses", true], ["high", "İnce", "Daha genç, ince bir ses", true],
          ["chipmunk", "Sincap", "Çizgi film gibi tiz", true], ["giant", "Dev", "Çok kalın, yankılı", true], ["robot", "Robot", "Metalik, makine sesi", false],
          ["radio", "Telsiz", "Asker telsizi gibi cızırtılı", false], ["phone", "Telefon", "Eski telefon hattı", false], ["cave", "Mağara", "Geniş yankılı salon", false],
          ["alien", "Uzaylı", "Dalgalanan, garip", true],
        ].map(([id, name, desc, shifts], i) => ({ id, name, desc, shifts, key: `Ctrl+Shift+${i}` })),
        devices: {
          cable: !kabloVar ? null : { id: "cable", name: "CABLE Input (VB-Audio Virtual Cable)", isDefault: false, virtualCable: true }, cableMic: "CABLE Output",
          inputs: [
            { id: "mic1", name: "Mikrofon (HyperX Cloud II)", isDefault: true, virtualCable: false },
            { id: "mic2", name: "Mikrofon (Logitech C920)", isDefault: false, virtualCable: false },
            { id: "cableout", name: "CABLE Output (VB-Audio Virtual Cable)", isDefault: false, virtualCable: true },
          ],
          defaultOutputIsCable: false, defaultInputIsCable: false, defaultOutputName: "Kulaklık (HyperX Cloud II)",
        },
      };
    }
    case "soundpad_toggle": {
      const id = a.id as string;
      soundpad.playing = soundpad.playing.includes(id) ? soundpad.playing.filter((x) => x !== id) : soundpad.config.overlap ? [...soundpad.playing, id] : [id];
      emit("soundpad-changed");
      return;
    }
    case "soundpad_stop":
      soundpad.playing = [];
      emit("soundpad-changed");
      return;
    case "soundpad_cable_install":
      for (let i = 1; i <= 5; i++) {
        emit("kablo-kurulum", { asama: "indir", oran: i / 5 });
        await wait(200);
      }
      emit("kablo-kurulum", { asama: "izin", oran: 0 });
      await wait(900);
      kabloVar = true;
      emit("soundpad-changed");
      return { hazir: true };
    case "karakter_liste":
      return structuredClone(karakterler);
    case "karakter_yeni": {
      const k = { id: `k${Date.now()}`, ad: String(a.ad).trim(), olusturma: Date.now(), parcalar: [] as { dosya: string; sn: number; yol: string }[] };
      karakterler.unshift(k);
      return structuredClone(k);
    }
    case "karakter_ekle": {
      const k = karakterler.find((x) => x.id === a.id)!;
      for (const [stage, n] of [["decode", 1], ["separate", 8], ["save", 1]] as const)
        for (let i = 1; i <= n; i++) {
          await wait(120);
          emit("karaoke-progress", { id: "karakter", stage, progress: i / n, gpu: true });
        }
      for (const sn of [3.2, 5.8, 2.1, 7.4, 4]) k.parcalar.push({ dosya: `${k.ad} ${String(k.parcalar.length + 1).padStart(2, "0")}.wav`, sn, yol: `C:\\ses\\${k.id}-${k.parcalar.length}.wav` });
      return structuredClone(k);
    }
    case "karakter_ad": {
      const k = karakterler.find((x) => x.id === a.id)!;
      k.ad = String(a.ad);
      return structuredClone(k);
    }
    case "karakter_parca_sil": {
      const k = karakterler.find((x) => x.id === a.id)!;
      k.parcalar = k.parcalar.filter((p) => p.dosya !== a.dosya);
      return structuredClone(k);
    }
    case "karakter_sil":
      karakterler.splice(karakterler.findIndex((x) => x.id === a.id), 1);
      return;
    case "soundpad_cable_page":
      window.open("https://vb-audio.com/Cable/", "_blank");
      return;
    case "audio_state":
      return { supported: true, outputs: outputs.map((d) => ({ ...d })), inputs: inputs.map((d) => ({ ...d })), lock };
    case "audio_set_default": {
      const list = outputs.some((d) => d.id === a.id) ? outputs : inputs;
      list.forEach((d) => (d.isDefault = d.id === a.id));
      emit("audio-changed");
      return;
    }
    case "audio_set_volume": {
      const d = [...outputs, ...inputs].find((x) => x.id === a.id);
      if (d) d.level = a.level as number;
      if (lock !== null && d?.id === "in-1") lock = d.level;
      emit("audio-changed");
      return;
    }
    case "audio_set_mute": {
      const d = [...outputs, ...inputs].find((x) => x.id === a.id);
      if (d) d.muted = a.muted as boolean;
      emit("audio-changed");
      return;
    }
    case "mic_set_lock":
      lock = (a.level as number | null) ?? null;
      if (lock !== null) inputs[0].level = lock;
      emit("audio-changed");
      return { level: inputs[0].level, muted: inputs[0].muted, lock };
    case "hotkeys_list":
      return hotkeys.map((h) => ({ ...h }));
    case "hotkey_set": {
      const h = hotkeys.find((x) => x.id === a.id)!;
      const accel = a.accel === null ? h.defaultAccel : (a.accel as string);
      const other = hotkeys.find((x) => x.id !== h.id && accel && x.accel.toLowerCase() === accel.toLowerCase());
      if (other) throw `Bu kısayol zaten "${other.label}" için kullanılıyor.`;
      h.accel = accel;
      return hotkeys.map((x) => ({ ...x }));
    }
    case "notes_list":
      return notes
        .filter((n) => (a.trash ? n.deletedAt !== null : n.deletedAt === null))
        .sort((x, y) => Number(y.pinned) - Number(x.pinned) || y.updatedAt - x.updatedAt)
        .map((n) => {
          const tasks = n.body.match(/^\s*[-*+]\s*\[( |x|X)\]/gm) ?? [];
          return {
            id: n.id, title: n.title, preview: preview(n.body).replace(/^Ders kaydı ·[^·]*·[^·]*· /, ""), color: n.color, pinned: n.pinned,
            updatedAt: n.updatedAt, deletedAt: n.deletedAt, createdAt: n.createdAt,
            kind: n.body.trimStart().startsWith("*Ders kaydı ·") ? "lecture" : "note",
            tasksDone: tasks.filter((t) => /x\]/i.test(t)).length, tasksTotal: tasks.length,
            images: (n.body.match(/!\[/g) ?? []).length, words: n.body.split(/\s+/).filter((w) => /\p{L}|\d/u.test(w)).length,
          };
        });
    case "note_get":
      return notes.find((n) => n.id === a.id) ?? null;
    case "note_save": {
      const input = a.input as NoteInput;
      let n = notes.find((x) => x.id === input.id);
      if (!n) {
        n = { ...input, id: input.id ?? id(), createdAt: now(), updatedAt: now(), deletedAt: null };
        notes.push(n);
      } else Object.assign(n, input, { updatedAt: now() });
      emit("notes-changed", n.id);
      return { ...n };
    }
    case "note_trash":
    case "note_restore":
    case "note_delete": {
      const i = notes.findIndex((n) => n.id === a.id);
      if (i >= 0) {
        if (cmd === "note_delete") notes.splice(i, 1);
        else notes[i].deletedAt = cmd === "note_trash" ? now() : null;
      }
      emit("notes-changed", a.id);
      return;
    }
    case "open_quick_note":
    case "open_sticky":
    case "close_sticky":
      return;
    case "reminders_list":
      return [...reminders].sort((x, y) => Number(x.done) - Number(y.done) || x.dueAt - y.dueAt);
    case "reminder_save": {
      const input = a.input as ReminderInput;
      if (!input.title.trim()) throw "Hatırlatıcıya bir başlık yaz.";
      let r = reminders.find((x) => x.id === input.id);
      if (!r) {
        r = { ...input, id: id(), notified: false, done: false, createdAt: now() };
        reminders.push(r);
      } else Object.assign(r, input, { notified: false, done: false });
      emit("reminders-changed");
      return r;
    }
    case "reminder_delete": {
      const i = reminders.findIndex((x) => x.id === a.id);
      if (i >= 0) reminders.splice(i, 1);
      emit("reminders-changed");
      return;
    }
    case "reminder_complete": {
      const r = reminders.find((x) => x.id === a.id);
      if (r) {
        if (r.repeat === "none") r.done = true;
        else r.dueAt += 86_400_000;
        r.notified = false;
      }
      emit("reminders-changed");
      emit("alerts-changed");
      return;
    }
    case "reminder_snooze": {
      const r = reminders.find((x) => x.id === a.id);
      if (r) {
        r.dueAt = now() + (a.minutes as number) * 60_000;
        r.notified = false;
      }
      emit("reminders-changed");
      emit("alerts-changed");
      return;
    }
    case "timers_state":
      return snapshot();
    case "stopwatch_toggle":
      if (sw.started) {
        sw.accum += now() - sw.started;
        sw.started = null;
      } else sw.started = now();
      return snapshot();
    case "stopwatch_lap":
      if (sw.started) sw.laps.push(sw.accum + now() - sw.started);
      return snapshot();
    case "stopwatch_reset":
      Object.assign(sw, { started: null, accum: 0, laps: [] });
      return snapshot();
    case "countdown_add":
      countdowns.push({ id: id(), label: (a.label as string) || "Geri sayım", totalMs: a.ms as number, endsAt: now() + (a.ms as number), remainingMs: a.ms as number, finished: false });
      return snapshot();
    case "countdown_toggle": {
      const c = countdowns.find((x) => x.id === a.id);
      if (c) {
        if (c.finished) Object.assign(c, { finished: false, endsAt: now() + c.totalMs, remainingMs: c.totalMs });
        else if (c.endsAt) Object.assign(c, { remainingMs: Math.max(0, c.endsAt - now()), endsAt: null });
        else c.endsAt = now() + c.remainingMs;
      }
      return snapshot();
    }
    case "countdown_remove": {
      const i = countdowns.findIndex((x) => x.id === a.id);
      if (i >= 0) countdowns.splice(i, 1);
      emit("alerts-changed");
      return snapshot();
    }
    case "take_osd":
      return { id: 1, icon: "trophy", title: "Gol!", text: "Fenerbahçe 2-1 Galatasaray · 67' Dzeko", ms: 60_000 };
    case "alerts_list":
      return {
        reminders: reminders.filter((r) => r.notified && !r.done),
        timers: [{ id: "c9", label: "Fırın", totalMs: 1_200_000, endsAt: null, remainingMs: 0, finished: true }],
        games: suggestions.slice(0, 1),
        words: dictLearn,
      };
    case "system_info":
      await wait(700);
      return {
        os: { name: "Microsoft Windows 11 Pro", version: "24H2", build: "26100", computer: "MALIKANE", maker: "ASUS", model: "System Product Name", uptimeMin: 1692 },
        cpu: [{ name: "AMD Ryzen 7 7800X3D", cores: 8, threads: 16, mhz: 4201 }],
        gpu: [
          { name: "NVIDIA GeForce RTX 4070", vram: 12 * 1024 ** 3, driver: "32.0.15.6614", width: 2560, height: 1440, hz: 165 },
          { name: "AMD Radeon Graphics", vram: 512 * 1024 ** 2, driver: "31.0.21912.14", width: 0, height: 0, hz: 0 },
        ],
        ram: { total: 32 * 1024 ** 3, modules: [
          { slot: "DIMM_A2", size: 16 * 1024 ** 3, speed: 6000, maker: "G.Skill", part: "F5-6000J3038F16G", type: 34 },
          { slot: "DIMM_B2", size: 16 * 1024 ** 3, speed: 6000, maker: "G.Skill", part: "F5-6000J3038F16G", type: 34 },
        ] },
        board: { maker: "ASUSTeK COMPUTER INC.", product: "TUF GAMING B650-PLUS WIFI", bios: "3024", biosDate: "2025-02-14" },
        disks: [
          { name: "Samsung SSD 990 PRO 2TB", size: 2_000_398_934_016, media: "SSD", bus: "NVMe" },
          { name: "WDC WD20EZBX-00AYRA0", size: 2_000_398_934_016, media: "HDD", bus: "SATA" },
        ],
        volumes: [
          { letter: "C:", label: "", size: 999_000_000_000, free: 442_000_000_000 },
          { letter: "D:", label: "Oyunlar", size: 1_000_202_039_296, free: 120_000_000_000 },
          { letter: "E:", label: "Arşiv", size: 2_000_381_014_016, free: 1_210_000_000_000 },
        ],
        monitors: [
          { name: "LG ULTRAGEAR", maker: "LG", year: 2023, inches: 27 },
          { name: "VG249Q1A", maker: "ASUS", year: 2021, inches: 23.8 },
        ],
        input: [{ kind: "Fare", name: "G502 HERO Gaming Mouse" }, { kind: "Klavye", name: "HyperX Alloy Origins" }],
        audio: [
          { kind: "Çıkış", name: "Kulaklık (HyperX Cloud II)" },
          { kind: "Çıkış", name: "LG ULTRAGEAR (NVIDIA High Definition Audio)" },
          { kind: "Giriş", name: "Mikrofon (HyperX Cloud II)" },
        ],
        net: [{ name: "Ethernet", desc: "Realtek Gaming 2.5GbE Family Controller", speed: "1 Gbps" }],
        printers: [{ kind: "Varsayılan", name: "HP LaserJet M110w" }],
        cameras: [{ kind: "Kamera", name: "Logitech BRIO" }],
        readAt: Date.now() - 3 * 86_400_000,
      };
    case "driver_status":
      await wait(500);
      return { vendor: "nvidia", gpu: "NVIDIA GeForce RTX 4070", installed: "566.14", latest: "572.83", released: "Tue Mar 18, 2025", newer: true, url: "https://www.nvidia.com/tr-tr/geforce/drivers/", checkedAt: Date.now(), error: null };
    case "system_info_text":
      return "🖥️ Sistem özellikleri (GMID Tool)\n…";
    case "presence_refresh":
      return;
    case "media_now":
      return mockMedia;
    case "media_control":
      if (a.action === "toggle") mockMedia = { ...mockMedia, playing: !mockMedia.playing };
      else if (a.action === "shuffle") mockMedia = { ...mockMedia, shuffle: !mockMedia.shuffle };
      else if (a.action === "repeat") mockMedia = { ...mockMedia, repeat: mockMedia.repeat === "list" ? "track" : mockMedia.repeat === "track" ? "none" : "list" };
      else if (String(a.action).startsWith("seek:")) mockMedia = { ...mockMedia, position: Number(String(a.action).slice(5)) };
      else mockMedia = { ...mockMedia, title: a.action === "next" ? "Yakar Geçerim" : "Dudu", artist: a.action === "next" ? "Ajda Pekkan" : "Tarkan", playing: true };
      return;
    case "net_test": {
      await wait(a.quick ? 900 : 2200);
      const mk = (id: string, group: string, label: string, host: string, base: number, spread: number, lost: number[] = [], via = "icmp") => {
        const samples = Array.from({ length: a.quick ? 6 : 12 }, (_, i) => (lost.includes(i) ? null : Math.round(base + Math.random() * spread)));
        const ok = samples.filter((x): x is number => x != null);
        const avg = ok.length ? ok.reduce((x, y) => x + y, 0) / ok.length : null;
        const jitter = ok.length > 1 ? ok.slice(1).reduce((t, v, i) => t + Math.abs(v - ok[i]), 0) / (ok.length - 1) : 0;
        return { id, group, label, host, samples, avg, min: ok.length ? Math.min(...ok) : null, max: ok.length ? Math.max(...ok) : null, jitter, loss: Math.round(((samples.length - ok.length) / samples.length) * 100), via };
      };
      return {
        at: Date.now(),
        quick: !!a.quick,
        link: { kind: "wifi", name: "Wi-Fi" },
        probes: [
          mk("gateway", "net", "Modem", "192.168.1.1", 2, 6),
          mk("cloudflare", "internet", "Cloudflare", "1.1.1.1", 17, 5),
          mk("google", "internet", "Google", "8.8.8.8", 22, 6),
          ...(a.quick ? [] : [mk("discord", "internet", "Discord", "discord.com", 24, 8)]),
          mk("gmid-1", "gmid", "GMID CoD2 · Klasik", "cod2.gmid.gg", 38, 9, [], "game"),
          mk("gmid-2", "gmid", "GMID Minecraft", "mc.gmid.gg", 41, 12, [7]),
          mk("steam-fra", "game", "Steam · Frankfurt", "155.133.226.75", 48, 6),
          ...(a.quick ? [] : [mk("steam-vie", "game", "Steam · Vienna", "155.133.230.2", 52, 5), mk("steam-ist", "game", "Steam · Istanbul", "155.133.233.98", 29, 4)]),
        ],
        verdict: { level: "good", title: "Bağlantın sağlıklı", detail: "İnternet 19 ms · titreme 2 ms · kayıp %0. Wi-Fi'desin; oyunda kablo daha da kararlı olur." },
      };
    }
    case "power_status":
      return powerPlan;
    case "power_schedule":
      powerPlan = { action: a.action as "shutdown", at: Date.now() + Number(a.minutes) * 60_000, hidden: false };
      emit("power-changed", powerPlan);
      return powerPlan;
    case "power_cancel":
      powerPlan = null;
      emit("power-changed", null);
      return;
    case "power_now":
      return;
    case "power_dismiss":
      if (powerPlan) powerPlan = { ...powerPlan, hidden: true };
      emit("power-changed", powerPlan);
      emit("alarm-changed", null);
      return;
    case "alarm_mute":
    case "alarm_hide":
    case "alarm_preview":
      return;
    case "alerts_fit":
    case "alerts_close":
      return;
    case "servers_games":
      return games;
    case "servers_list":
      return servers.map((x) => ({ ...x }));
    case "servers_sync":
      await new Promise((r) => setTimeout(r, 300));
      return {
        servers: servers.map((x) => ({ ...x })), error: null,
        url: "https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/topluluk/sunucular.json",
        defaultUrl: "https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/topluluk/sunucular.json",
      };
    case "servers_cached":
      return [];
    case "servers_query":
      await new Promise((r) => setTimeout(r, 700));
      return servers.map((x) => statuses[x.id] ?? { id: x.id, state: games.find((g) => g.id === x.game)?.queryable ? "offline" : "unknown",
        info: null, error: "Yanıt vermedi", checkedAt: now(), stale: false });
    case "server_save": {
      const input = a.input as ServerInput;
      if (!/^[a-z0-9.-]+(:\d+)?$/i.test(input.host.trim())) throw "Adres geçersiz. Örnek: 185.12.34.56 ya da cod2.gmid.gg";
      const game = games.find((g) => g.id === input.game)!;
      let [host, port] = input.host.trim().split(":");
      const srv: Server = {
        id: input.id ?? id(), name: input.name.trim() || `${game.name} sunucusu`, game: input.game, host: host.toLowerCase(),
        port: Number(port) || input.port || game.defaultPort, queryPort: input.queryPort, logo: input.logo, cover: null,
        description: input.description, connectNotes: input.connectNotes, password: input.password ?? "", remote: false, createdAt: now(),
      };
      const i = servers.findIndex((x) => x.id === srv.id);
      if (i >= 0) servers[i] = srv;
      else servers.push(srv);
      return srv;
    }
    case "server_delete": {
      const i = servers.findIndex((x) => x.id === a.id);
      if (i >= 0) servers.splice(i, 1);
      return;
    }
    case "server_join": {
      const srv = servers.find((x) => x.id === a.id)!;
      const game = games.find((g) => g.id === srv.game)!;
      const address = `${srv.host}:${srv.port}`;
      if (game.join === "exe") throw `EXE_NEEDED:${game.id}`;
      return { kind: game.join === "copy" ? "copy" : "launched", address };
    }
    case "server_set_exe":
      return;
    case "videos_tools":
      return {
        ready: toolsReady, installing: false, version: toolsReady ? "2026.08.19" : null,
        tools: [
          { id: "yt-dlp", name: "yt-dlp", purpose: "Videoyu bulur ve indirir", installed: toolsReady, sizeMb: 18 },
          { id: "ffmpeg", name: "FFmpeg", purpose: "Görüntü ile sesi birleştirir, MP3'e çevirir", installed: toolsReady, sizeMb: 89 },
          { id: "deno", name: "Deno", purpose: "YouTube'un doğrulamasını çözer", installed: toolsReady, sizeMb: 43 },
        ],
      };
    case "videos_install_tools":
    case "videos_update":
      return handle("videos_tools", {});
    case "videos_probe": {
      await new Promise((r) => setTimeout(r, 900));
      const u = String(a.url);
      if (!/^https?:\/\//.test(u)) throw "Geçerli bir bağlantı yapıştır (https://… ile başlamalı).";
      if (u.includes("/playlist") || (a.wholeList && u.includes("list="))) {
        const songs = ["Lo-fi Malikâne", "Gece Sürüşü", "Yağmurlu Kütüphane", "Şömine Başında", "Kale Bahçesi", "Ay Işığı Sonatı (lofi)", "Sabah Kahvesi", "Kuzey Rüzgârı"];
        return {
          kind: "playlist", url: u, title: "GMID Lofi · Çalışma ve Oyun", uploader: "Chill Malikâne", site: "YoutubeTab",
          entries: songs.map((t, i) => ({ id: `s${i}`, url: `https://www.youtube.com/watch?v=s${i}`, title: t, duration: 140 + i * 23, uploader: "Chill Malikâne",
            thumbnail: thumb(["#35a0a2", "#7848a8", "#e3c270", "#0b203e"][i % 4], "#121417", String(i + 1)) })),
        };
      }
      return { kind: "video", ...probeResult };
    }
    case "videos_download_playlist":
      return (a.ids as string[] | null)?.length ?? 8;
    case "videos_download": {
      const o = probeResult.options.find((x) => x.id === a.option)!;
      const d = dl({ title: probeResult.title, uploader: probeResult.uploader, thumbnail: probeResult.thumbnail, status: "queued", progress: 0,
        quality: o.audioOnly ? "MP3" : `${o.id}p`, audioOnly: o.audioOnly, size: o.size, finishedAt: null, createdAt: now() });
      downloadsList.unshift(d);
      emit("downloads-changed");
      return d;
    }
    case "videos_list":
      return downloadsList.map((x) => ({ ...x, progress: liveMap[x.id]?.progress ?? x.progress }));
    case "videos_live":
      return Object.values(liveMap);
    case "videos_pause":
    case "videos_resume":
    case "videos_cancel":
    case "videos_remove": {
      const d = downloadsList.find((x) => x.id === a.id);
      if (d) {
        if (cmd === "videos_pause") { d.status = "paused"; delete liveMap[d.id]; }
        if (cmd === "videos_resume") d.status = "queued";
        if (cmd === "videos_cancel" || cmd === "videos_remove") downloadsList.splice(downloadsList.indexOf(d), 1);
      }
      emit("downloads-changed");
      emit("downloads-progress", Object.values(liveMap));
      return;
    }
    case "transcript_get": {
      const d = downloadsList.find((x) => x.id === a.id);
      if (d && d.title === "Gece Sürüşü" && !transcripts[d.id])
        transcripts[d.id] = { downloadId: d.id, source: "lyrics", language: "tr", createdAt: now(), segments: demoLyrics.map((t, i) => lyric(1 + i * 3.2, t)) };
      return transcripts[a.id as string] ?? null;
    }
    case "transcript_create": {
      for (const p of [0.1, 0.35, 0.6, 0.85, 1]) {
        await new Promise((r) => setTimeout(r, 300));
        emit("transcript-progress", { id: a.id, stage: "whisper", progress: p });
      }
      transcripts[a.id as string] = { downloadId: a.id as string, source: a.mode === "whisper" ? "whisper" : a.mode === "lyrics" ? "lyrics" : "subtitles", language: "tr", createdAt: now(),
        segments: ["Merhaba, malikâneye hoş geldin.", "Bugün yeni bir oyuna bakıyoruz.", "Önce ayarları açalım.", "Grafikler gerçekten çok güzel."].map((t, i) => lyric(0.5 + i * 3.4, t)) };
      return transcripts[a.id as string];
    }
    case "convert_probe":
      return (a.paths as string[]).map((p) => {
        const name = p.split("\\").pop() ?? p;
        const ext = name.split(".").pop()!.toLowerCase();
        const kind = ["png", "jpg", "webp"].includes(ext) ? "image" : ["mp3", "flac", "wav", "m4a"].includes(ext) ? "audio" : "video";
        const targets = kind === "image" ? ["png", "jpg", "webp", "bmp", "ico", "tiff"] : kind === "audio" ? ["mp3", "m4a", "wav", "flac", "ogg", "opus"] : ["mp4", "mkv", "webm", "mov", "avi", "gif", "mp3", "m4a", "wav", "flac", "ogg", "opus"];
        return { path: p, name, size: kind === "video" ? 84_000_000 : kind === "audio" ? 31_000_000 : 1_200_000, kind, duration: kind === "image" ? 0 : kind === "audio" ? 214 : 96, width: kind === "audio" ? 0 : 1920, height: kind === "audio" ? 0 : 1080, vcodec: kind === "audio" ? "" : "h264", acodec: kind === "image" ? "" : "aac", targets };
      });
    case "belge_probe":
      return (a.paths as string[]).map((p) => {
        const name = p.split("\\").pop() ?? p;
        const ext = name.split(".").pop()!.toLowerCase();
        const kind = ext === "pdf" ? "pdf" : ["doc", "docx", "odt", "rtf"].includes(ext) ? "word" : ["xls", "xlsx", "ods"].includes(ext) ? "excel" : ext === "csv" ? "csv" : ["ppt", "pptx"].includes(ext) ? "slides" : ["png", "jpg", "jpeg"].includes(ext) ? "image" : ["md", "txt", "html"].includes(ext) ? "text" : "unknown";
        const targets = { pdf: ["xlsx", "docx", "pdf", "txt", "png", "jpg"], word: ["pdf", "odt", "md", "html", "txt"], excel: ["pdf", "csv"], csv: ["xlsx"], slides: ["pdf"], image: ["pdf"], text: ["docx", "odt", "html", "txt"], unknown: [] }[kind];
        return { path: p, name, size: 840_000, ext, kind, targets };
      });
    case "ses_load": {
      // 8 sn: iki notalı melodi + biraz gürültü, 48 kHz stereo 16 bit WAV.
      const rate = 48000, n = rate * 8, ch = 2;
      const out = new ArrayBuffer(44 + n * ch * 2);
      const v = new DataView(out);
      const w = (o: number, s: string) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
      w(0, "RIFF"); v.setUint32(4, 36 + n * ch * 2, true); w(8, "WAVE"); w(12, "fmt ");
      v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, ch, true); v.setUint32(24, rate, true);
      v.setUint32(28, rate * ch * 2, true); v.setUint16(32, ch * 2, true); v.setUint16(34, 16, true);
      w(36, "data"); v.setUint32(40, n * ch * 2, true);
      const pcm = new Int16Array(out, 44);
      for (let i = 0; i < n; i++) {
        const t = i / rate;
        const env = Math.abs(Math.sin(Math.PI * t * 1.5));
        const s = (Math.sin(2 * Math.PI * (t % 2 < 1 ? 330 : 440) * t) * 0.5 + (Math.random() - 0.5) * 0.08) * env;
        pcm[i * 2] = pcm[i * 2 + 1] = s * 0x7fff;
      }
      return out;
    }
    case "ses_tracks":
      return ["Discord", "Masaüstü", "Mikrofon"].map((ad) => ({ ad, yol: `C:\\Klipler\\ACE\\${ad}.m4a`, iz: null }));
    case "video_still": {
      const cv = document.createElement("canvas");
      cv.width = 960;
      cv.height = 540;
      const g = cv.getContext("2d")!;
      const gr = g.createLinearGradient(0, 0, 960, 540);
      gr.addColorStop(0, "#c9a04a");
      gr.addColorStop(1, "#1d2430");
      g.fillStyle = gr;
      g.fillRect(0, 0, 960, 540);
      g.fillStyle = "#fff";
      g.font = "bold 72px sans-serif";
      g.fillText(`Kare ${Number(a.t).toFixed(1)} sn`, 60, 300);
      return new Promise<ArrayBuffer>((ok) => cv.toBlob((b) => void b!.arrayBuffer().then(ok), "image/png"));
    }
    case "belge_thumbs":
      return Array.from({ length: 7 }, (_, i) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="180" height="254"><rect width="180" height="254" fill="#fff"/><rect x="20" y="30" width="140" height="10" fill="#bbb"/><rect x="20" y="50" width="110" height="8" fill="#ddd"/><text x="90" y="160" font-size="64" text-anchor="middle" fill="#888" font-family="sans-serif">${i + 1}</text></svg>`)}`);
    case "belge_status":
      return { pdfium: false, pandoc: false, pandocMb: 38, ocr: true, office: { word: true, excel: true, powerpoint: false, libreoffice: false } };
    case "belge_list":
      return belgeJobs;
    case "belge_start": {
      const ids: string[] = [];
      for (const it of a.items as { op: string; paths: string[]; target?: string }[]) {
        const id = String(Math.random()).slice(2);
        const name = it.paths[0].split("\\").pop() ?? "";
        belgeJobs.push({ id, name, label: it.op === "convert" ? `PDF → ${String(it.target).toUpperCase()}` : it.op, output: it.paths[0], status: "done", progress: 1, note: it.target === "xlsx" ? "2 taranmış sayfa metin tanımayla okundu; rakamları kontrol et" : "", error: "" });
        ids.push(id);
      }
      return ids;
    }
    case "belge_clear":
      belgeJobs.length = 0;
      return null;
    case "convert_list":
      return convJobs;
    case "convert_start": {
      const ids: string[] = [];
      for (const it of a.items as { path: string; target: string }[]) {
        const id = String(Math.random()).slice(2);
        const name = it.path.split("\\").pop() ?? it.path;
        convJobs.push({ id, input: it.path, name, output: it.path.replace(/\.[^.]+$/, "." + it.target), target: it.target, status: "queued", progress: 0, fast: it.target === "mkv", error: "", size: 0 });
        ids.push(id);
      }
      clearInterval(convTimer);
      convTimer = setInterval(() => {
        const j = convJobs.find((x) => x.status === "running") ?? convJobs.find((x) => x.status === "queued");
        if (!j) return clearInterval(convTimer);
        j.status = "running";
        j.progress = Math.min(1, (j.progress as number) + (j.fast ? 0.5 : 0.12));
        if ((j.progress as number) >= 1) { j.status = "done"; j.size = 12_400_000; }
        emit("convert-progress", convJobs.map((x) => ({ ...x })));
      }, 400);
      emit("convert-progress", convJobs.map((x) => ({ ...x })));
      return ids;
    }
    case "convert_cancel": {
      const j = convJobs.find((x) => x.id === a.id);
      if (j && (j.status === "queued" || j.status === "running")) j.status = "cancelled";
      emit("convert-progress", convJobs.map((x) => ({ ...x })));
      return;
    }
    case "convert_clear":
      convJobs = convJobs.filter((x) => x.status === "queued" || x.status === "running");
      emit("convert-progress", convJobs.map((x) => ({ ...x })));
      return;
    case "convert_reveal":
      return;
    case "uninstall_list":
      await wait(400);
      return { programs: mockPrograms, hidden: 37 };
    case "social_login":
      await wait(600);
      throw "Önizlemede Discord girişi yok";
    case "social_music_send":
      await wait(500);
      return { sira: 1, kanal: "Sohbet" };
    case "football_leagues":
      return [["tur.1", "Süper Lig"], ["uefa.champions", "Şampiyonlar Ligi"], ["eng.1", "Premier Lig"], ["esp.1", "La Liga"], ["ita.1", "Serie A"], ["ger.1", "Bundesliga"]];
    case "football_week":
    case "football_matches": {
      await wait(350);
      const days = (a.days as string[] | undefined) ?? [String(a.to)];
      const d = days[days.length - 1];
      const at = (h: string, back = 0) => {
        const x = new Date(Date.UTC(+d.slice(0, 4), +d.slice(4, 6) - 1, +d.slice(6, 8) - (a.days ? 0 : back)));
        return `${x.toISOString().slice(0, 10)}T${h}Z`;
      };
      const t = (id: string, name: string) => ({ id, name, short: name, logo: "" });
      const side = (team: ReturnType<typeof t>, score: number | null, winner = false) => ({ team, score, winner });
      const all = [
        { id: "1", league: "tur.1", date: at("14:00", 2), state: "post", status: "MS", home: side(t("1", "Galatasaray"), 3, true), away: side(t("2", "Konyaspor"), 1),
          events: [{ kind: "goal", minute: "12'", player: "M. Icardi", side: "home" }, { kind: "pen", minute: "38'", player: "V. Osimhen", side: "home" }, { kind: "goal", minute: "61'", player: "U. Nayir", side: "away" }, { kind: "goal", minute: "88'", player: "B. Yılmaz", side: "home" }] },
        { id: "2", league: "tur.1", date: at("16:00"), state: "in", status: "67'", home: side(t("3", "Fenerbahçe"), 1), away: side(t("4", "Beşiktaş"), 1),
          events: [{ kind: "goal", minute: "23'", player: "E. Dzeko", side: "home" }, { kind: "red", minute: "54'", player: "G. Paulista", side: "away" }, { kind: "goal", minute: "59'", player: "C. Immobile", side: "away" }] },
        { id: "3", league: "tur.1", date: at("17:00"), state: "pre", status: "", home: side(t("5", "Trabzonspor"), null), away: side(t("6", "Başakşehir"), null), events: [] },
        { id: "4", league: "eng.1", date: at("11:30", 1), state: "post", status: "MS", home: side(t("7", "Arsenal"), 2, true), away: side(t("8", "Chelsea"), 0),
          events: [{ kind: "goal", minute: "45'+2'", player: "B. Saka", side: "home" }, { kind: "own", minute: "77'", player: "L. Colwill", side: "away" }] },
        { id: "5", league: "esp.1", date: at("19:00"), state: "pre", status: "", home: side(t("9", "Real Madrid"), null), away: side(t("10", "Barcelona"), null), events: [] },
        { id: "6", league: "uefa.euroq", date: at("17:00", 3), state: "pre", status: "", home: side(t("465", "Türkiye"), null), away: side(t("468", "Slovakya"), null), events: [] },
      ];
      const want = a.leagues as string[];
      return all.filter((m) => want.includes(m.league));
    }
    case "football_team": {
      await wait(300);
      const t = (id: string, name: string) => ({ id, name, short: name, logo: "" });
      const side = (team: ReturnType<typeof t>, score: number | null, winner = false) => ({ team, score, winner });
      const pl = (id: string, name: string, jersey: string, pos: string, age: number, nation: string) => ({ id, name, jersey, pos, age, nation, photo: "" });
      return {
        team: t("1", "Galatasaray"), league: a.league, standing: "1st in Turkish Super Lig", venue: "RAMS Park",
        players: [pl("1", "Uğurcan Çakır", "1", "G", 29, "Turkey"), pl("2", "Günay Güvenç", "19", "G", 34, "Turkey"), pl("3", "Davinson Sánchez", "6", "D", 29, "Colombia"),
          pl("4", "Abdülkerim Bardakcı", "42", "D", 31, "Turkey"), pl("5", "Wilfried Singo", "90", "D", 24, "Côte d'Ivoire"), pl("6", "Lucas Torreira", "34", "M", 29, "Uruguay"),
          pl("7", "Gabriel Sara", "8", "M", 26, "Brazil"), pl("8", "Barış Alper Yılmaz", "53", "F", 25, "Turkey"), pl("9", "Victor Osimhen", "45", "F", 26, "Nigeria"), pl("10", "Mauro Icardi", "9", "F", 32, "Argentina")],
        results: [
          { id: "r1", league: a.league, date: "2026-10-05T17:00Z", state: "post", status: "MS", home: side(t("1", "Galatasaray"), 3, true), away: side(t("2", "Konyaspor"), 1), events: [] },
          { id: "r1e", league: "uefa.champions", date: "2026-10-01T19:00Z", state: "post", status: "MS", home: side(t("7", "Liverpool"), 1), away: side(t("1", "Galatasaray"), 2, true), events: [] },
          { id: "r2", league: a.league, date: "2026-09-28T17:00Z", state: "post", status: "MS", home: side(t("3", "Fenerbahçe"), 1), away: side(t("1", "Galatasaray"), 1), events: [] },
          { id: "r3", league: a.league, date: "2026-09-21T17:00Z", state: "post", status: "MS", home: side(t("1", "Galatasaray"), 0), away: side(t("4", "Beşiktaş"), 2, true), events: [] },
        ],
        fixtures: [
          { id: "f1", league: a.league, date: "2026-10-19T17:00Z", state: "pre", status: "", home: side(t("5", "Trabzonspor"), null), away: side(t("1", "Galatasaray"), null), events: [] },
          { id: "f2", league: "uefa.champions", date: "2026-10-22T19:00Z", state: "pre", status: "", home: side(t("1", "Galatasaray"), null), away: side(t("6", "Bayern Munich"), null), events: [] },
        ],
      };
    }
    case "football_leaders": {
      await wait(300);
      const L = (name: string, team: string, value: number) => ({ name, photo: "", team: { id: team, name: team, short: team, logo: "" }, value });
      return {
        goals: [L("Victor Osimhen", "Galatasaray", 9), L("Edin Dzeko", "Fenerbahçe", 7), L("Ciro Immobile", "Beşiktaş", 6), L("Paul Onuachu", "Trabzonspor", 5), L("Romulo", "Göztepe", 5)],
        assists: [L("Dušan Tadić", "Fenerbahçe", 6), L("Gabriel Sara", "Galatasaray", 5), L("Rafa Silva", "Beşiktaş", 4)],
      };
    }
    case "note_image_paste":
      return a.data;
    case "note_image_import":
      return null;
    case "notes_folder":
      return "C:\\Users\\Sen\\Documents\\GMID Tool\\Notlar";
    case "dns_status":
    case "dns_set": {
      const P = [
        { id: "cloudflare", name: "Cloudflare", detail: "Çoğu yerde en hızlılardan; sorgu kaydı tutmaz.", servers: ["1.1.1.1", "1.0.0.1"] },
        { id: "google", name: "Google", detail: "Hızlı ve çok kararlı.", servers: ["8.8.8.8", "8.8.4.4"] },
        { id: "quad9", name: "Quad9", detail: "Bilinen zararlı (virüs, dolandırıcılık) siteleri açmaz.", servers: ["9.9.9.9", "149.112.112.112"] },
        { id: "adguard", name: "AdGuard", detail: "Reklam ve izleyici sitelerini engeller.", servers: ["94.140.14.14", "94.140.15.15"] },
        { id: "cloudflare-family", name: "Cloudflare Aile", detail: "Zararlı ve yetişkin içerikli siteleri açmaz.", servers: ["1.1.1.3", "1.0.0.3"] },
      ];
      if (cmd === "dns_set") mockDns = a.id === "auto" ? null : String(a.id);
      const cur = P.find((p) => p.id === mockDns);
      return { servers: cur ? cur.servers : ["192.168.1.1"], adapters: ["Ethernet"], preset: mockDns, presets: P };
    }
    case "dns_bench":
      await wait(900);
      return [{ id: "cloudflare", ms: 9 }, { id: "google", ms: 14 }, { id: "quad9", ms: 22 }, { id: "adguard", ms: 41 }, { id: "cloudflare-family", ms: 10 }, { id: "current", ms: 18 }];
    case "backgrounds_list":
      return [];
    case "import_background":
      await wait(400);
      return a.source;
    case "background_remove":
      return null;
    case "backup_policy": {
      const st = JSON.parse(localStorage.getItem("gmid.settings") ?? "{}");
      const keep = Number(a.keep ?? st["backup.keep"] ?? 3);
      const every = a.every ?? JSON.parse(st["backup.every"] ?? '"day"');
      const all = [["2026-10-14 00:10", 736e3], ["2026-10-13 00:55", 548e3], ["2026-10-12 00:04", 556e3]] as const;
      return { policy: { keep, every }, backups: all.slice(0, keep).map(([created, size]) => ({ name: created, created, size })) };
    }
    case "football_refresh_live":
      return null;
    case "football_live": {
      const t = (id: string, name: string) => ({ id, name, short: name, logo: "" });
      return { show: JSON.parse(localStorage.getItem("gmid.settings") ?? "{}")["panel.football"] !== "false", matches: [
        { id: "2", league: "tur.1", date: new Date().toISOString(), state: "in", status: "67'", home: { team: t("3", "Fenerbahçe"), score: 1, winner: false }, away: { team: t("1", "Galatasaray"), score: 2, winner: false },
          events: [{ kind: "goal", minute: "23'", player: "E. Dzeko", side: "home" }, { kind: "goal", minute: "41'", player: "V. Osimhen", side: "away" }, { kind: "goal", minute: "64'", player: "M. Icardi", side: "away" }] },
      ] };
    }
    case "football_transfers": {
      const tm = (id: string, name: string) => ({ id, name, short: "", logo: "" });
      return [2025, [
        { date: "2025-09-01T08:00Z", player: "Victor Osimhen", playerId: "1", from: tm("1", "Napoli"), to: tm("2", "Galatasaray"), kind: "fee", amount: 75000000 },
        { date: "2025-08-20T08:00Z", player: "Milan Skriniar", playerId: "2", from: tm("3", "Paris Saint-Germain"), to: tm("4", "Fenerbahçe"), kind: "fee", amount: 9000000 },
        { date: "2025-08-02T08:00Z", player: "Leroy Sané", playerId: "3", from: tm("5", "Bayern Münih"), to: tm("2", "Galatasaray"), kind: "free", amount: 0 },
        { date: "2025-07-15T08:00Z", player: "Ciro Immobile", playerId: "4", from: tm("6", "Beşiktaş"), to: tm("7", "Bologna"), kind: "undisclosed", amount: 0 },
        { date: "2025-07-03T08:00Z", player: "Wilfried Zaha", playerId: "5", from: tm("2", "Galatasaray"), to: tm("8", "Charlotte FC"), kind: "loan", amount: 0 },
      ]];
    }
    case "football_standings": {
      await wait(300);
      const names = ["Galatasaray", "Fenerbahçe", "Samsunspor", "Beşiktaş", "Göztepe", "Trabzonspor", "Başakşehir", "Kocaelispor", "Gaziantep FK", "Alanyaspor", "Rizespor", "Konyaspor", "Kasımpaşa", "Antalyaspor", "Eyüpspor", "Kayserispor", "Gençlerbirliği", "Karagümrük"];
      const note = (i: number) => (i === 0 ? ["Champions League", "#81D6AC"] : i === 1 ? ["Champions League qualifying", "#B2D7FD"] : i === 2 ? ["Europa League qualifying", "#FFC979"] : i >= 15 ? ["Relegation", "#FF7F84"] : ["", ""]);
      return [{ name: "Süper Lig", rows: names.map((n, i) => {
        const [desc, color] = note(i);
        const w = Math.max(0, 7 - Math.floor(i / 3)), dr = (i * 7) % 3, l = 9 - w - dr;
        return { rank: i + 1, team: { id: String(i), name: n, short: n, logo: "" }, played: 9, won: w, draw: dr, lost: l, gf: 20 - i, ga: 6 + i, points: w * 3 + dr, note: desc, color };
      }) }];
    }
    case "uninstall_open_folder":
      return null;
    case "uninstall_icons": {
      await wait(300);
      const tile = (bg: string, t: string) =>
        "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="4" y="4" width="56" height="56" rx="14" fill="${bg}"/><text x="32" y="43" font-size="30" font-family="sans-serif" font-weight="700" fill="#fff" text-anchor="middle">${t}</text></svg>`);
      return { [mockPrograms[0].id]: tile("#e0533d", "C"), [mockPrograms[1].id]: tile("#222", "7z"), [mockPrograms[2].id]: tile("#5865f2", "D") };
    }
    case "uninstall_run":
      unState = { running: true, removed: false };
      setTimeout(() => (unState = { running: false, removed: true }), 2500);
      return null;
    case "uninstall_state":
      return unState;
    case "uninstall_scan":
      await wait(700);
      return {
        id: a.id, name: mockPrograms.find((p) => p.id === a.id)?.name ?? "", removed: true,
        items: [
          { kind: "dir", path: "C:\\Program Files\\Coolapp", value: null, reason: "Programın kurulum klasörü (kaldırıcı silmemiş)", strong: true, size: 48_000_000 },
          { kind: "dir", path: "C:\\Users\\ali\\AppData\\Roaming\\Coolapp", value: null, reason: "Adı programla birebir aynı", strong: true, size: 2_400_000 },
          { kind: "dir", path: "C:\\Users\\ali\\AppData\\Local\\coolapp", value: null, reason: "Adı programın exe adıyla aynı (kontrol et)", strong: false, size: 120_000 },
          { kind: "file", path: "C:\\Users\\ali\\Desktop\\Coolapp.lnk", value: null, reason: "Programın kısayolu", strong: true, size: 1200 },
          { kind: "key", path: "HKCU\\Software\\Coolapp", value: null, reason: "Programın ayar anahtarı (adı birebir aynı)", strong: true, size: 0 },
          { kind: "key", path: "HKLM\\SOFTWARE\\Acme\\Coolapp", value: null, reason: "Yayıncı anahtarında, adı programla birebir aynı", strong: true, size: 0 },
          { kind: "value", path: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", value: "Coolapp", reason: "Başlangıçta açılma kaydı (programın klasörünü gösteriyor)", strong: true, size: 0 },
        ],
        skipped: [
          { path: "C:\\ProgramData\\Coolapp", reason: "Hâlâ kurulu başka bir programla ilgili (c:\\programdata\\coolapp\\plugin)" },
          { path: "C:\\Users\\ali\\AppData\\Roaming\\Acme", reason: "Yayıncı klasörü: içinde başka program var" },
        ],
      };
    case "uninstall_clean":
      await wait(900);
      return { done: (a.keys as string[]).map((k) => k.split("|")[1]), failed: [], backup: "C:\\Users\\ali\\Documents\\GMID Tool\\Yedekler\\Kaldırıcı 2026-10-13 Coolapp" };
    case "karaoke_status":
      return { ...karaokeOf(a.id as string), busy: null };
    case "karaoke_prepare": {
      const id = a.id as string;
      for (const [stage, steps] of [["model", 3], ["decode", 1], ["separate", 6], ["save", 1]] as const) {
        for (let i = 1; i <= steps; i++) {
          await new Promise((r) => setTimeout(r, 250));
          emit("karaoke-progress", { id, stage, progress: i / steps, gpu: true });
        }
      }
      karaokeReady.add(id);
      return { ...karaokeOf(id), busy: null };
    }
    case "karaoke_cancel":
      return null;
    case "karaoke_search": {
      await wait(700);
      const q = String(a.query).replace(/ (instrumental|karaoke|beat)$/i, "");
      return [
        { url: "https://www.youtube.com/watch?v=i1", title: `${q} (Instrumental)`, channel: "Resmî Kanal", duration: 186 },
        { url: "https://www.youtube.com/watch?v=i2", title: `${q} - Karaoke Version`, channel: "Sing King", duration: 189 },
        { url: "https://www.youtube.com/watch?v=i3", title: `${q} beat (remake)`, channel: "Prod. Biri", duration: 240 },
      ];
    }
    case "karaoke_online": {
      const id = a.id as string;
      for (const [stage, p] of [["download", 0], ["align", 0.3], ["align", 1]] as const) {
        await wait(400);
        emit("karaoke-progress", { id, stage, progress: p, gpu: false });
      }
      karaokeOnline.set(id, { file: `muzik-internet-${Date.now()}.m4a`, title: String(a.title), url: String(a.url), offset: 0.42, score: 0.61 });
      return { ...karaokeOf(id), busy: null };
    }
    case "karaoke_online_remove":
      karaokeOnline.delete(a.id as string);
      return { ...karaokeOf(a.id as string), busy: null };
    case "karaoke_voice":
      return "/mock/Karaoke/Kayıtlar/.ham/ses.webm";
    case "karaoke_mix": {
      const m = a.mix as { title: string; output: string | null };
      const path = m.output ?? `/mock/Karaoke/Kayıtlar/${m.title} - 2026-10-13 21.00.m4a`;
      if (!karaokeRecs.some((r) => r.path === path)) karaokeRecs.unshift({ path, name: path.split("/").pop()!.replace(".m4a", ""), size: 3_400_000, modified: now() });
      return path;
    }
    case "karaoke_recordings":
      return karaokeRecs;
    case "karaoke_reveal":
      return null;
    case "karaoke_delete":
      karaokeRecs = karaokeRecs.filter((r) => r.path !== a.path);
      return null;
    case "transcript_delete":
      delete transcripts[a.id as string];
      return;
    case "media_tracks": {
      const d = downloadsList.find((x) => x.id === a.id);
      return d && !d.audioOnly
        ? [{ file: "a.tr.vtt", lang: "tr", label: "Türkçe" }, { file: "a.en.vtt", lang: "en", label: "İngilizce" }]
        : [];
    }
    case "media_track": {
      const tr = String(a.file).includes(".tr.");
      const lines = tr
        ? ["Bu dünya hepimizin.", "Onu korumak zorundayız.", "Bak, denizler ağlıyor.", "Peki ya biz ne yapıyoruz?"]
        : ["This world belongs to all of us.", "We have to protect it.", "Look, the seas are crying.", "And what are we doing?"];
      return Array.from({ length: 40 }, (_, i) => ({ start: 1 + i * 3, end: 3.6 + i * 3, text: lines[i % 4] }));
    }
    case "games_list":
      return libGames;
    case "games_scan":
      await new Promise((r) => setTimeout(r, 900));
      return [
        ...libGames.filter((g) => g.source !== "manual").map((g) => ({ source: g.source, sourceId: g.sourceId, name: g.name, installDir: null, exes: [], launch: null, steamAppid: g.steamAppid, platformMinutes: g.platformMinutes, lastPlayed: null, already: true })),
        { source: "steam", sourceId: "413150", name: "Baldur's Gate 3", installDir: "D:\\SteamLibrary\\steamapps\\common\\Baldurs Gate 3", exes: ["bg3.exe"], launch: null, steamAppid: 1086940, platformMinutes: 6120, lastPlayed: now() - 20 * 86_400_000, already: false },
        { source: "epic", sourceId: "Kinglet", name: "Rocket League", installDir: null, exes: [], launch: null, steamAppid: null, platformMinutes: 0, lastPlayed: null, already: false },
      ];
    case "games_import":
      return (a.found as unknown[]).length;
    case "games_running_apps":
      return [{ name: "riotclientux.exe", path: "c:\\riot games\\riot client\\riotclientux.exe", title: "Riot Client" }];
    case "games_set_credits": {
      const g = libGames.find((x) => x.id === a.id);
      const k = a.kunye as { tasarimci: string[]; yonetmen: string[]; gelistirici: string[]; yayimci: string[] };
      if (g) Object.assign(g, { designers: k.tasarimci, directors: k.yonetmen, developers: k.gelistirici, publishers: k.yayimci });
      emit("games-changed", null);
      return null;
    }
    case "games_add_manual":
    case "games_set_hidden":
    case "games_rename":
    case "games_remove":
    case "games_refresh_meta":
    case "games_launch":
    case "games_reveal":
      if (cmd === "games_set_hidden") libGames.find((g) => g.id === a.id)!.hidden = a.hidden as boolean;
      return;
    case "games_suggestions":
      return suggestions;
    case "games_suggestion_answer": {
      const i = suggestions.findIndex((x) => x.path === a.path);
      if (i >= 0 && a.action !== "later") {
        if (a.action === "add") libGames.push({ ...libGames[0], id: `g${Date.now()}`, name: String(a.name ?? suggestions[i].name), source: "manual", runningSince: null, cover: thumb("#4a6a4a", "#121417", String(a.name ?? suggestions[i].name).toUpperCase()) });
        suggestions.splice(i, 1);
      }
      emit("games-suggestions");
      emit("games-changed");
      return;
    }
    case "games_set_cover":
      return;
    case "follow_list":
    case "follow_refresh":
      return structuredClone(followed);
    case "follow_add":
      if (!followed.some((f) => f.appid === a.appid))
        followed.push({ appid: a.appid as number, name: a.name as string, checked: now(), error: null, updates: a.appid === 2 ? [
          { gid: "v1", title: "OPERATION NIGHTFALL Tanıtımını İzleyin ve Yeni Bir Oyuncu Kartı Alın", url: "https://playvalorant.com/tr-tr/news/", date: Math.floor(Date.now() / 1000) - 12 * 86400, summary: "Yeni operasyonun tanıtımı yayında.", kind: "season", image: resimCiz("#7a1c2a", "#120a10", "VALORANT") },
          { gid: "v2", title: "VALORANT 13.11 Yama Notları", url: "https://playvalorant.com/tr-tr/news/", date: Math.floor(Date.now() / 1000) - 22 * 86400, summary: "Ajan dengeleri ve hata düzeltmeleri.", kind: "patch" },
        ] : [
          { gid: String(Date.now()), title: "Yeni güncelleme", url: "https://store.steampowered.com", date: Math.floor(Date.now() / 1000) - 3600, summary: "Hata düzeltmeleri ve denge değişiklikleri.", kind: "patch" },
        ] });
      return structuredClone(followed);
    case "follow_remove":
      followed = followed.filter((f) => f.appid !== a.appid);
      return structuredClone(followed);
    case "gamemode_status":
      return gameMode;
    case "gamemode_set":
      gameMode = a.on ? { ...gameMode, active: true, reason: "manual", since: now() } : { ...gameMode, active: false, reason: null, since: null };
      sesModelleri = sesModelleri.map((m) => ({ ...m, bellekte: !gameMode.active && m.kullanim === "secili" }));
      emit("gamemode", gameMode);
      return gameMode;
    case "modeller_liste":
      return structuredClone(sesModelleri);
    case "model_sil":
      sesModelleri = sesModelleri.filter((m) => m.id !== a.id);
      return structuredClone(sesModelleri);
    case "audio_apps":
      return mixApps;
    case "audio_set_app_volume": {
      const m = mixApps.find((x) => x.pid === a.pid);
      if (m) m.level = Number(a.level);
      return;
    }
    case "audio_set_app_mute": {
      const m = mixApps.find((x) => x.pid === a.pid);
      if (m) m.muted = Boolean(a.muted);
      return;
    }
    case "servers_watch_rules":
      return watchRules;
    case "servers_watch_set": {
      const r = a.rule as { online: boolean; minPlayers: number | null };
      if (r.online || r.minPlayers) watchRules[String(a.id)] = r;
      else delete watchRules[String(a.id)];
      return;
    }
    case "report_create":
      await wait(500);
      return { path: "C:\\Users\\Sen\\Documents\\GMID Tool\\Raporlar\\GMID-Sorun.zip", summary: `🐞 GMID Tool sorunu: ${String(a.description).split("\n")[0] || "açıklama yok"}` };
    case "report_brief":
      return { info: "GMID Tool 0.1.0 · Derleme 312 · Windows 11 Pro 24H2 (derleme 26100)", log: a.withLogs ? "2026-12-22 14:00:00 Örnek günlük satırı" : null };
    case "community_discord":
      return "https://discord.gg/upu9VQwFrV";
    case "fps_status":
      return { state: fpsReady ? "ready" : "missing", relogin: false, message: null };
    case "fps_setup":
      await wait(1200);
      fpsReady = true;
      return { state: "ready", relogin: false, message: null };
    case "replay_status":
      return { supported: true, running: true, starting: false, encoder: "NVIDIA", fps: 72, since: Date.now(), bufferBytes: 0, error: null, audio: true, discordSplit: true, realFps: 72, voice: null, light: true, settings: replayAyar };
    case "replay_set_settings":
      replayAyar = a.settings as Record<string, unknown>;
      return handle("replay_status", {});
    case "hekim_bak":
      await wait(1500);
      return {
        at: Date.now(),
        bulgular: [
          { id: "hz", onem: "kotu", ad: "Ekran hızı", yazi: "Ekranın 240 Hz yapabiliyor ama 60 Hz'te.", bilgi: "Oyun yüksek FPS verse de ekran bu kadarını gösterir. Açılan sayfada \"Yenileme hızı seçin\"den en yükseğini seç.", dugme: "Ayarı aç" },
          ...(xboxKayit ? [{ id: "xbox", onem: "kotu", ad: "Xbox arka plan kaydı", yazi: "Hem Xbox hem GMID aynı anda kaydediyor; ekran kartı iki kez yoruluyor.", bilgi: "Kapatınca Windows + Alt + G ile son anı kaydetme çalışmaz; GMID'in klip kaydı etkilenmez.", dugme: "Kapat" }] : []),
          { id: "ramhiz", onem: "uyari", ad: "RAM hızı", yazi: "RAM'in 3200 hızında görünüyor ama 2133 hızında çalışıyor.", bilgi: "Genelde BIOS'ta XMP kapalı olduğundandır.", dugme: null },
          { id: "acik", onem: "uyari", ad: "Yeniden başlatma", yazi: "Windows 9 gündür yeniden başlatılmadı.", bilgi: "\"Kapat\" Windows'u tam kapatmaz.", dugme: null },
          { id: "kablo", onem: "iyi", ad: "Ekran kablosu", yazi: "Ekranın doğru karta bağlı (NVIDIA GeForce RTX 4070).", bilgi: null, dugme: null },
          { id: "oyunmodu", onem: "iyi", ad: "Windows Oyun Modu", yazi: "Açık.", bilgi: null, dugme: null },
          { id: "guc", onem: "iyi", ad: "Güç", yazi: "Tasarrufta değil.", bilgi: null, dugme: null },
          { id: "bellek", onem: "iyi", ad: "RAM", yazi: "%48 dolu (15 / 32 GB).", bilgi: null, dugme: null },
          { id: "isi", onem: "iyi", ad: "Ekran kartı sıcaklığı", yazi: "52 °C.", bilgi: null, dugme: null },
          { id: "disk", onem: "iyi", ad: "Windows diski", yazi: "212 GB boş.", bilgi: null, dugme: null },
          ...(xboxKayit ? [] : [{ id: "xbox", onem: "iyi", ad: "Xbox arka plan kaydı", yazi: "Kapalı.", bilgi: null, dugme: null }]),
        ],
        programlar: [{ ad: "Chrome", islemci: 6.2, ekran: 11.4 }, { ad: "Wallpaper Engine", islemci: 1.1, ekran: 9.8 }, { ad: "Discord", islemci: 2.4, ekran: 1.9 }, { ad: "GMID", islemci: 1.3, ekran: 0.8 }],
      };
    case "hekim_yap":
      if (a.id === "xbox") xboxKayit = false;
      return;
    case "oyunda_durum":
      return { hafif: oyundaHafif, etkin: false, oyun: null, son: { at: Date.now() - 38 * 60_000, oyun: "VALORANT", dakika: 72, olcum: 70, hafif: false, yuk: [{ ad: "Klip kaydı", islemci: 0.8, ekran: 3.9 }, { ad: "GMID çekirdeği (ses dinleme dahil)", islemci: 1.2, ekran: 0 }, { ad: "GMID pencereleri", islemci: 0.2, ekran: 0.1 }] }, digerleri: [{ ad: "Chrome", islemci: 3.1, ekran: 14.6 }, { ad: "Discord", islemci: 2.4, ekran: 1.2 }], ustte: [{ ad: "Discord", oran: 96 }, { ad: "NVIDIA kaydı", oran: 100 }], karar: { iyi: false, yazi: "Arkada en çok Chrome yormuş (ekran kartı %15)." } };
    case "oyunda_sec":
      oyundaHafif = !!a.hafif;
      return handle("oyunda_durum", {});
    case "fps_etki_durum":
      return fpsEtki;
    case "fps_etki_basla":
      void (async () => {
        const yay = (asama: string, yazi: string, yuzde: number, sonuc: unknown = null) => {
          fpsEtki = { asama, yazi, yuzde, sonuc };
          localBus.dispatchEvent(new CustomEvent("fps-etki", { detail: fpsEtki }));
        };
        yay("bekliyor", "Oyununa geç ve sabit bir yerde dur.", 0);
        await wait(1500);
        for (let i = 0; i <= 100; i += 4) {
          if (fpsEtki.asama === "bos") return;
          yay("olcuyor", i < 24 ? "GMID açık" : i < 70 ? "GMID uykuda" : "GMID yine açık", i);
          await wait(150);
        }
        yay("bitti", "", 100, { at: Date.now(), oyun: "VALORANT-Win64-Shipping", acik: 187, kapali: 221, acikDip: 118, kapaliDip: 152, kayip: 15.4, kayitFps: 72, kodlayici: "NVIDIA", karar: "belirgin", yuk: [{ ad: "GMID pencereleri", islemci: 1.4, ekran: 9.2 }, { ad: "Klip kaydı", islemci: 0.6, ekran: 4.1 }, { ad: "GMID çekirdeği (ses dinleme dahil)", islemci: 1.1, ekran: 0 }] });
      })();
      return;
    case "fps_etki_iptal":
      fpsEtki = { asama: "bos", yazi: "", yuzde: 0, sonuc: null };
      localBus.dispatchEvent(new CustomEvent("fps-etki", { detail: fpsEtki }));
      return;
    case "borderless_list":
      return [...borderlessList];
    case "borderless_set": {
      const exe = String(a.exe).toLowerCase();
      borderlessList = borderlessList.filter((x) => x !== exe);
      if (a.on) borderlessList = [...borderlessList, exe].sort();
      return [...borderlessList];
    }
    case "panel_perf":
      return {
        cpu: 30 + Math.random() * 25, ramUsed: 14.2e9, ramTotal: 32e9, gpu: 85 + Math.random() * 12, gpuTemp: 66 + Math.random() * 4,
        vramUsed: 7.1e9, vramTotal: 12e9, gpuName: "NVIDIA GeForce RTX 4070", fps: fpsReady ? 140 + Math.random() * 20 : null,
        fpsApp: fpsReady ? "VALORANT-Win64-Shipping.exe" : null, rtss: false, fpsSource: fpsReady ? "presentmon" : null,
        fpsState: fpsReady ? "running" : "missing", fpsNote: null,
        cpuTemp: 58 + Math.random() * 6, cpuMhz: 4700 + Math.random() * 300, disk: Math.random() * 12,
        netRx: 2_400_000 + Math.random() * 600_000, netTx: 90_000 + Math.random() * 30_000,
      };
    case "panel_hide":
    case "panel_focus":
    case "panel_interact":
      return;
    case "clips_list":
      return clipList;
    case "clips_roots":
      return [
        { path: "C:\\Users\\Merkut\\Videos", label: "Videolar (NVIDIA, Xbox Game Bar, AMD, OBS)", custom: false, exists: true },
        { path: "C:\\Program Files (x86)\\Steam\\userdata", label: "Steam ekran görüntüleri", custom: false, exists: true },
      ];
    case "clips_rescan":
    case "clips_open":
    case "clips_reveal":
      return;
    case "clips_set_favorite":
    case "clips_rename":
    case "clips_set_game":
    case "clips_delete": {
      const c = clipList.find((x) => x.id === a.id);
      if (!c) return;
      if (cmd === "clips_set_favorite") c.favorite = a.on as boolean;
      if (cmd === "clips_rename") c.title = String(a.title).trim() || null;
      if (cmd === "clips_set_game") c.gameId = (a.game as string) ?? null;
      if (cmd === "clips_delete") clipList.splice(clipList.indexOf(c), 1);
      emit("clips-changed");
      return;
    }
    case "clips_plan": {
      const o = a.options as { start?: number; end?: number; limitMb: number | null; codec: string };
      const c = clipList.find((x) => x.id === a.id);
      const d = Math.max(0.5, (o.end ?? c?.duration ?? 30) - (o.start ?? 0));
      if (o.limitMb == null) return { video: 0, audio: 192, height: c?.height ?? 1080, fps: 60, quality: "great" };
      const kbps = (o.limitMb * 1e6 * 0.94 * 8) / 1000 / d;
      const bpp = o.codec === "av1" ? 0.022 : 0.065;
      const h = [1440, 1080, 720, 540, 480, 360].filter((x) => x <= (c?.height ?? 1080)).find((x) => (kbps * 1000) / (x * x * 1.777 * 30) >= bpp);
      const fps = h && (kbps * 1000) / (h * h * 1.777 * 60) >= bpp ? 60 : 30;
      return { video: Math.round(kbps - 96), audio: 96, height: h ?? 360, fps, quality: !h ? "poor" : h >= 1080 ? "great" : h >= 720 ? "good" : h >= 480 ? "ok" : "poor" };
    }
    case "clips_fit_discord": {
      for (let k = 1; k <= 10; k++) {
        await new Promise((r) => setTimeout(r, 150));
        emit("clip-fit", { id: a.id, progress: k / 10 });
      }
      const o = (a.options ?? { limitMb: 10, codec: "av1" }) as { limitMb: number | null; codec: string; smooth?: boolean };
      const c = clipList.find((x) => x.id === a.id);
      return { path: c?.path ?? "", size: (o.limitMb ?? 80) * 1e6 * 0.91, height: o.smooth ? 720 : 1080, fps: o.smooth ? 60 : 30, original: false };
    }
    case "clips_choices": {
      const c = clipList.find((x) => x.id === a.id);
      const full = a.start == null;
      const d = Math.max(0.5, ((a.end as number | null) ?? c?.duration ?? 30) - ((a.start as number | null) ?? 0));
      const out: Record<string, unknown>[] = [];
      const add = (key: string, title: string, note: string, mb: number, codec: string, smooth: boolean, keep = false) => {
        if (full && (c?.size ?? 0) <= mb * 1e6) {
          if (!out.some((x) => x.key === "orijinal")) out.push({ key: "orijinal", title: "Olduğu gibi", note: `zaten ${mb} MB'tan küçük, orijinal kalite`, options: { limitMb: mb, codec, smooth }, height: c?.height ?? 1080, fps: 60, size: c?.size ?? 0, quality: "great", recommended: false });
          return;
        }
        const kbps = (mb * 1e6 * 0.94 * 8 * (codec === "av1" ? 0.93 : 1)) / 1000 / d;
        const bpp = codec === "av1" ? 0.022 : 0.065;
        const fpsList = smooth ? [60] : [60, 30];
        let pick: [number, number] | null = null;
        if (keep) {
          const h = c?.height ?? 1080;
          const f = (kbps * 1000) / (h * h * 1.777 * 60) >= bpp * 0.7 ? 60 : 30;
          if ((kbps * 1000) / (h * h * 1.777 * f) < bpp * 0.5) return;
          pick = [h, f];
        }
        for (const h of [1440, 1080, 900, 720, 540, 480, 360].filter((x) => !pick && x <= (c?.height ?? 1080))) {
          for (const f of fpsList) if (!pick && (kbps * 1000) / (h * h * 1.777 * f) >= bpp) pick = [h, f];
        }
        const [h, f] = pick ?? [360, smooth ? 60 : 30];
        out.push({ key, title, note, options: { limitMb: mb, codec, smooth, keep, start: a.start, end: a.end }, height: h, fps: f, size: Math.min(mb * 1e6, (kbps * 1000 * d) / 8), quality: !pick ? "poor" : h >= 1080 ? "great" : h >= 720 ? "good" : h >= 480 ? "ok" : "poor", recommended: false });
      };
      add("orijinal-cozunurluk", "Orijinal çözünürlük", "Tek tık “Discord'a sığdır” böyle yapar · çözünürlük aynı kalır, gerekirse 30 kare", 10, "av1", false, true);
      add("net-10", "Net", "Discord ücretsiz · AV1: aynı boyutta en net görüntü", 10, "av1", false);
      add("akici-10", "Akıcı", "Discord ücretsiz · 60 kare korunur, görüntü biraz yumuşar", 10, "av1", true);
      add("uyumlu-10", "Uyumlu", "Discord ücretsiz · H.264: her telefonda oynar, biraz daha bulanık", 10, "h264", false);
      add("nitro-basic", "Nitro Basic", "50 MB sınırı olanlar için", 50, "av1", false);
      add("nitro", "Nitro", "500 MB · neredeyse orijinal, her yerde oynar", 500, "h264", false);
      const first = out.find((x) => (x.options as { limitMb: number }).limitMb === 10);
      if (first) first.recommended = true;
      return out;
    }
    case "clips_ready_copy":
    case "clips_ready_reveal":
      return;
    case "reviews_list":
      return a.kind === "title" ? titleReviews : reviews;
    case "review_save": {
      const input = a.input as ReviewInput;
      const list = input.subjectKind === "title" ? titleReviews : reviews;
      const wish = input.status === "wishlist" || input.status === "watchlist";
      const overall = wish ? null : overallOf(input.scores, input.adjust, input.subjectKind);
      if (!wish && overall == null) throw "En az bir soruya puan ver";
      if (wish) input.recommend = null;
      const old = list.find((r) => r.subjectId === input.subjectId);
      const r: Review = { id: old?.id ?? `r${Date.now()}`, author: "me", ...input, extra: input.extra ?? null, adjust: Math.max(-1, Math.min(1, input.adjust)), overall,
        finishedAt: ["finished", "completed", "watched"].includes(input.status ?? "") ? (old?.finishedAt ?? now()) : null,
        createdAt: old?.createdAt ?? now(), updatedAt: now() };
      if (old) Object.assign(old, r);
      else list.unshift(r);
      emit(input.subjectKind === "title" ? "titles-changed" : "reviews-changed");
      return r;
    }
    case "review_delete": {
      const i = reviews.findIndex((r) => r.id === a.id);
      if (i >= 0) {
        const gid = reviews[i].subjectId;
        reviews.splice(i, 1);
        const gi = libGames.findIndex((g) => g.id === gid && !g.inLibrary);
        if (gi >= 0) libGames.splice(gi, 1);
      }
      const j = titleReviews.findIndex((r) => r.id === a.id);
      if (j >= 0) {
        const tid = titleReviews[j].subjectId;
        titleReviews.splice(j, 1);
        titles.splice(titles.findIndex((t) => t.id === tid), 1);
        emit("titles-changed");
      }
      return;
    }
    case "titles_list":
      return titles;
    case "titles_search": {
      const q = String(a.term).toLocaleLowerCase("tr-TR");
      const hits: TitleHit[] = [
        { wikiTitle: "The Matrix", name: "The Matrix", description: "1999 film by the Wachowskis", image: poster("#1a4a2a", "MATRIX"), wikidata: "Q83495", kind: "movie", year: 1999 },
        { wikiTitle: "The Matrix Reloaded", name: "The Matrix Reloaded", description: "2003 film by the Wachowskis", image: poster("#1a3a2a", "RELOADED"), wikidata: "Q189600", kind: "movie", year: 2003 },
        { wikiTitle: "Dark (TV series)", name: "Dark", description: "German science fiction television series", image: poster("#2a2a4a", "DARK"), wikidata: "Q27877", kind: "series", year: null },
      ];
      return hits.filter((h) => h.name.toLocaleLowerCase("tr-TR").includes(q) || q.length < 3);
    }
    case "titles_add": {
      const h = a.hit as TitleHit | null;
      const t: Title = { id: `t${Date.now()}`, kind: h?.kind ?? ((a.kind as "movie" | "series") || "movie"), name: h?.name ?? String(a.name), original: null,
        year: h?.year ?? null, poster: h?.image ?? null, summary: null, directors: [], cast: [], genres: [], runtime: null, seasons: null, episodes: null,
        wikiTitle: h?.wikiTitle ?? null, addedAt: now() };
      titles.unshift(t);
      return t;
    }
    case "titles_discard": {
      if (!titleReviews.some((r) => r.subjectId === a.id)) {
        const i = titles.findIndex((t) => t.id === a.id);
        if (i >= 0) titles.splice(i, 1);
      }
      return;
    }
    case "titles_refresh":
      return;
    case "games_store_search": {
      const t = String(a.term).toLocaleLowerCase("tr-TR");
      return [
        { appid: 1086940, name: "Baldur's Gate 3", image: resimCiz("#6a3a2a", "#121417", "BG3") },
        { appid: 367520, name: "Hollow Knight", image: resimCiz("#4a6a9a", "#121417", "HK") },
        { appid: 1145360, name: "Hades", image: resimCiz("#a84838", "#121417", "HADES") },
        { appid: 504230, name: "Celeste", image: resimCiz("#8a4a9a", "#121417", "CELESTE") },
      ].filter((h) => h.name.toLocaleLowerCase("tr-TR").includes(t));
    }
    case "games_add_archive": {
      const id = `g${Date.now()}`;
      libGames.push({ ...libGames[0], id, name: String(a.name), source: a.appid ? "steam" : "archive", steamAppid: (a.appid as number) ?? null,
        cover: thumb("#3a5a7a", "#121417", String(a.name).toUpperCase()), tags: [], genres: [], inLibrary: false, developer: null, publisher: null, developers: [], publishers: [], designers: [], directors: [], year: null,
        playedSeconds: 0, sessions: 0, lastPlayed: null, runningSince: null, platformMinutes: 0 });
      return id;
    }
    case "games_sessions":
      return playSessions.filter((s) => (s.endedAt ?? s.startedAt) >= (a.since as number)).sort((x, y) => y.startedAt - x.startedAt);
    case "playlists_list":
      return userPlaylists;
    case "playlist_save": {
      const items = (a.items as string[]).filter((x, i, all) => all.indexOf(x) === i);
      const existing = userPlaylists.find((p) => p.id === a.id);
      if (existing) {
        existing.name = String(a.name);
        existing.items = items;
        return existing;
      }
      const p = { id: id(), name: String(a.name), createdAt: now(), items };
      userPlaylists.push(p);
      return p;
    }
    case "playlist_delete":
      userPlaylists.splice(userPlaylists.findIndex((p) => p.id === a.id), 1);
      return;
    case "dictation_view_state": {
      // Tarayıcı önizlemesi: ?view=dikte&demo=listening|loading|processing|error
      const demo = new URLSearchParams(location.search).get("demo") ?? "listening";
      if (demo === "listening") setInterval(() => emit("dikte-level", Math.random() * 0.8), 80);
      return { state: demo, secs: 7 };
    }
    case "dictation_rules":
      return dictRules;
    case "dictation_rule_add":
      dictRules = [...dictRules.filter((r) => r.from.toLowerCase() !== String(a.from).toLowerCase()), { from: String(a.from), to: String(a.to), hits: 0 }];
      return dictRules;
    case "dictation_rule_remove":
      dictRules = dictRules.filter((r) => r.from.toLowerCase() !== String(a.from).toLowerCase());
      return dictRules;
    case "dictation_learn": {
      const l = dictLearn.find((x) => x.id === a.id);
      dictLearn = dictLearn.filter((x) => x.id !== a.id);
      if (l && a.accept) dictRules = [...dictRules, { from: l.from, to: l.to, hits: 0 }];
      emit("alerts-changed", null);
      return;
    }
    case "dictation_correct": {
      const h = dictation.history.find((x) => x.at === a.at);
      if (!h) return [];
      const oldW = h.text.split(/\s+/);
      const newW = String(a.text).split(/\s+/);
      const clean = (w: string) => w.replace(/[.,!?]+$/, "");
      return oldW.flatMap((w, i) => (newW[i] && clean(newW[i]) !== clean(w) ? [[clean(w), clean(newW[i])]] : [])).slice(0, 3);
    }
    case "dictation_toggle": {
      const st = JSON.parse(localStorage.getItem("gmid.settings") ?? "{}");
      const on = st["dictation.enabled"] !== "true";
      st["dictation.enabled"] = String(on);
      localStorage.setItem("gmid.settings", JSON.stringify(st));
      emit("dictation-toggled", on);
      return on;
    }
    case "dictation_status":
    case "dictation_apply":
    case "dictation_warm_up":
    case "dictation_install": {
      if (cmd === "dictation_install") await new Promise((r) => setTimeout(r, 800));
      if (cmd === "dictation_install" && a.part === "gpu") dictation.gpuInstalled = true;
      if (cmd === "dictation_install" && a.part === "llm") dictation.llmInstalled = true;
      if (cmd === "dictation_install" && a.part === "whisper") dictation.whisperReady = true;
      if (cmd === "dictation_warm_up") dictation.gpuActive = dictation.gpuInstalled;
      try {
        dictation.enabled = JSON.parse(localStorage.getItem("gmid.settings") ?? "{}")["dictation.enabled"] === "true";
      } catch {
        /* tarayıcı depolaması kapalı */
      }
      return { ...dictation };
    }
    case "whisper_status":
      return { program: false, ready: false, selected: "turbo", models: [
        { id: "turbo", label: "Dengeli (önerilen)", detail: "large-v3-turbo · en iyi doğruluğa çok yakın, hızlı", sizeMb: 550, installed: false },
        { id: "small", label: "Hızlı", detail: "small · eski bilgisayarlar için, daha az doğru; ekran kartı hazır değilken yedek", sizeMb: 190, installed: false },
      ] };
    case "whisper_install":
      return { program: true, ready: true, selected: a.model, models: [] };
    case "videos_repair_thumb":
      return false;
    case "videos_open":
    case "videos_reveal":
      return;
    case "bridge_status":
      return { port: 47913, paired: true, lastSeen: now() - 120_000, browser: "Chrome" };
    case "bridge_pair":
      return "482915";
    case "bridge_unpair":
      return;
    case "tara_liste":
      return [{ id: "{6bdd1fc6}\\0001", ad: "HP DeskJet 2700" }];
    case "tara_baslat": {
      // Örnek tarama: gri camın köşesinde kart; gerçek kimlik yok.
      await new Promise((r) => setTimeout(r, 900));
      const dpi = Number(a.dpi);
      const m = dpi / 25.4;
      const c = new OffscreenCanvas(Number(a.en) * m, Number(a.boy) * m);
      const x = c.getContext("2d")!;
      x.fillStyle = "#cfcfcf";
      x.fillRect(0, 0, c.width, c.height);
      x.fillStyle = "#b9c4cc";
      x.fillRect(2 * m, 2 * m, 85.6 * m, 54 * m);
      x.fillStyle = "#333";
      x.font = `600 ${4 * m}px sans-serif`;
      for (let i = 0; i < 6; i++) x.fillText(`ÖRNEK SATIR ${i + 1}`, 34 * m, (14 + i * 7) * m);
      x.fillRect(8 * m, 14 * m, 20 * m, 28 * m);
      const p = new Uint8Array(await (await c.convertToBlob({ type: "image/jpeg", quality: 0.95 })).arrayBuffer());
      p[13] = 1;
      p[14] = p[16] = dpi >> 8;
      p[15] = p[17] = dpi & 255;
      return p.buffer;
    }
    case "tara_iptal":
    case "tara_ayar":
    case "photo_pdf_ac":
    case "open_data_folder":
      return;
    case "extension_install":
      return "C:\\Users\\Sen\\Documents\\GMID Tool\\Eklenti";
    case "search_all": {
      const q = String(a.query).toLocaleLowerCase("tr");
      if (q.trim().length < 2) return [];
      const has = (t: string) => t.toLocaleLowerCase("tr").includes(q);
      return [
        ...notes.filter((n) => has(n.title) || has(n.body)).slice(0, 6).map((n) => ({ kind: "note", id: n.id, title: n.title || "Adsız not", sub: n.body.replace(/[#*\n]/g, " ").slice(0, 80), image: null })),
        ...libGames.filter((g) => has(g.name)).slice(0, 6).map((g) => ({ kind: "game", id: g.id, title: g.name, sub: "Kütüphane", image: g.cover })),
        ...titles.filter((t) => has(t.name)).slice(0, 6).map((t) => ({ kind: "title", id: t.id, title: t.name, sub: `${t.kind === "series" ? "Dizi" : "Film"} · ${t.year ?? ""}`, image: t.poster })),
        ...clipList.filter((c) => has(c.title ?? c.name)).slice(0, 6).map((c) => ({ kind: "clip", id: c.id, title: c.title ?? c.name, sub: c.kind === "clip" ? "Klip" : "Ekran görüntüsü", image: c.thumb })),
      ];
    }
    case "wrapped_get": {
      const h = (n: number) => n * 3600;
      const hours = Array.from({ length: 24 }, (_, i) => (i < 3 ? h(6) : i >= 20 ? h(9) : i >= 14 ? h(2) : 0));
      return {
        from: a.from, to: a.to, totalSeconds: h(87), sessions: 41, daysPlayed: 22, distinctGames: 9,
        top: [
          { name: "VALORANT", seconds: h(38), sessions: 17, cover: thumb("#c94a4a", "#121417", "VALORANT") },
          { name: "Hades II", seconds: h(21), sessions: 9, cover: thumb("#5a2a6a", "#121417", "HADES II") },
          { name: "Counter-Strike 2", seconds: h(14), sessions: 8, cover: thumb("#c9a35a", "#121417", "CS2") },
          { name: "Minecraft", seconds: h(9), sessions: 4, cover: null },
          { name: "Baldur's Gate 3", seconds: h(5), sessions: 3, cover: thumb("#8a5a2a", "#121417", "BG3") },
        ],
        longest: { game: "VALORANT", seconds: h(5) + 1200, at: now() - 6 * 86_400_000 },
        bestWeekday: 5, hours, nightShare: 0.34, weekendShare: 0.48, newGames: 3, ratedGames: 4,
        bestGame: ["Hades II", 9.4], titlesWatched: 6, bestTitle: ["Dark", 9.1], clips: 14, shots: 6, downloads: 11, notes: 7,
        badges: [
          { id: "night", title: "Gece Kuşu", desc: "Oyunlarının %34'i gece 00:00–05:00 arası" },
          { id: "marathon", title: "Maratoncu", desc: "VALORANT ile 5 saatlik tek oturum" },
          { id: "explorer", title: "Kâşif", desc: "9 farklı oyun" },
        ],
        slices: Number(a.to) - Number(a.from) > 40 * 86_400_000 ? [4, 6, 3, 5, 8, 12, 14, 11, 6, 5, 7, 6].map(h) : Array.from({ length: 31 }, (_, i) => h((i * 7) % 6)),
        busiestDay: [new Date(2026, 6, 18, 20).getTime(), h(9)], streak: 12, first: ["Hades II", new Date(2026, 0, 2, 21).getTime()], prevSeconds: h(64),
        posters: [["Dark", 9.1, "#33485a"], ["Oppenheimer", 8.8, "#a2542a"], ["Arcane", 8.7, "#6a3f7a"], ["Dune", 8.4, "#b98a4a"], ["Interstellar", 8.2, "#22354e"], ["The Bear", 7.9, "#3b5a44"]].map(([name, overall, renk]) => ({ name, overall, poster: poster(renk as string, String(name).toUpperCase()) })),
        moments: [["Son saniye ace", "VALORANT", "#c94a4a"], ["1v4 clutch", "Counter-Strike 2", "#c9a35a"], [null, "Hades II", "#5a2a6a"], ["Ejderha düştü", "Minecraft", "#3f7a4a"], [null, "VALORANT", "#7a3a4a"]].map(([title, game, renk], i) => ({ title, game, thumb: thumb(renk as string, "#121417", String(game).toUpperCase()), at: now() - (i + 1) * 20 * 86_400_000 })),
      };
    }
    case "wrapped_save":
      return "C:\\Users\\Sen\\Documents\\GMID Tool\\Ozetler\\GMID Wrapped.png";
    case "deals_get":
      return dealsSnap;
    case "deals_open":
      window.open(a.url as string, "_blank");
      return a.store === "steam" && !a.browser ? "app" : "browser";
    case "deals_refresh":
      await wait(800);
      dealsSnap = { ...dealsSnap, fetchedAt: now() };
      emit("deals", dealsSnap);
      return dealsSnap;
    case "update_status":
      return updateStatus;
    case "update_check":
      await wait(700);
      updateStatus = {
        ...updateStatus,
        checkedAt: now(),
        available: true,
        latest: { build: 31, title: "Klip kırpma ve daha net 'Discord'a sığdır'", notes: "- Kırp ve hazırla penceresi\n- Net (AV1) ya da Uyumlu (H.264)", published: new Date().toISOString(), size: 9_400_000 },
      };
      emit("update", updateStatus);
      return updateStatus;
    case "update_install":
      for (let k = 0; k <= 10; k++) {
        updateStatus = { ...updateStatus, progress: k / 10 };
        emit("update", updateStatus);
        await wait(200);
      }
      return;
    case "install_catalog":
      return installCatalog;
    case "install_list":
      return installList;
    case "install_save_list":
      installList = a.items as InstallItem[];
      return;
    case "install_state":
      return installRun;
    case "install_installed":
      await wait(900);
      return ["google.chrome", "valve.steam", "discord.discord"];
    case "install_search": {
      await wait(700);
      const q = String(a.query).toLowerCase();
      return [
        { id: "Ookla.Speedtest.Desktop", name: "Speedtest by Ookla", version: "1.17.188.1" },
        { id: "WinSCP.WinSCP", name: "WinSCP", version: "6.5.3" },
        { id: "Rufus.Rufus", name: "Rufus", version: "4.15" },
      ].filter((h) => q.length < 2 || h.name.toLowerCase().includes(q) || q === "test");
    }
    case "install_run": {
      const items = a.items as InstallItem[];
      installStop = false;
      installRun = {
        running: true, stopping: false, started: now(), finished: null,
        steps: items.map((i) => ({ id: i.id, name: i.name, state: "waiting", progress: null, message: null })),
      };
      emit("install", installRun);
      void (async () => {
        for (const [k, item] of items.entries()) {
          const st = installRun.steps[k];
          if (installStop) { st.state = "skipped"; st.message = "Durduruldu"; emit("install", { ...installRun }); continue; }
          st.state = "running";
          if (item.source === "web") { st.state = "opened"; st.message = "İndirme sayfası tarayıcıda açıldı"; emit("install", { ...installRun }); continue; }
          for (let p = 0; p <= 1; p += 0.2) { st.progress = p; emit("install", { ...installRun }); await wait(250); }
          st.progress = null; st.message = "Paket yüklemesi başlatılıyor..."; emit("install", { ...installRun }); await wait(500);
          if (item.id === "Discord.Discord") { st.state = "already"; st.message = "Zaten kurulu"; }
          else if (item.id === "Anthropic.Claude") { st.state = "failed"; st.message = "kod 0x80070005: Erişim engellendi"; }
          else { st.state = "done"; st.message = null; }
          emit("install", { ...installRun });
        }
        installRun = { ...installRun, running: false, stopping: false, finished: now() };
        emit("install", installRun);
      })();
      return installRun;
    }
    case "install_stop":
      installStop = true;
      installRun = { ...installRun, stopping: true };
      emit("install", installRun);
      return;
    case "install_find_setup":
      return "C:\\Users\\Sen\\Downloads\\GMID Tool_0.1.0_x64-setup.exe";
    case "install_backup_size": {
      const o = a.options as { videos: boolean; tools: boolean };
      return 38_400_000 + (o.videos ? 4_200_000_000 : 0) + (o.tools ? 2_100_000_000 : 0);
    }
    case "install_export": {
      const r = a.request as { dir: string; items: InstallItem[]; setup: string | null; backup: boolean };
      emit("install-kit", { stage: "script", done: 0, total: 1 });
      await wait(300);
      if (r.backup) for (let d = 0; d <= 10; d++) { emit("install-kit", { stage: "backup", done: d * 3_840_000, total: 38_400_000 }); await wait(150); }
      emit("install-kit", { stage: "done", done: 1, total: 1 });
      return { path: `${r.dir.replace(/\\$/, "")}\\GMID Format Kiti`, programs: r.items.length, setup: !!r.setup, backupSize: r.backup ? 31_200_000 : null };
    }
    case "install_open_kit":
      return;
    case "backup_restore_stage":
      await wait(600);
      return { app: "GMID Tool", version: "0.1.0", created: now() - 3 * 86_400_000, root: "C:\\Users\\Sen\\Documents\\GMID Tool", home: "C:\\Users\\Sen", folders: ["Notlar", "Arkaplanlar", "Kapaklar", "Sunucular", "Eklenti"] };
    case "backup_restore_daily":
      await wait(300);
      return { app: "GMID Tool", version: "", created: now() - 86_400_000, root: "", home: "", folders: [] };
    case "backup_restore_cancel":
    case "backup_restore_apply":
    case "ozur_dinle":
    case "voice_custom_run":
      return;
    case "usak_dinlet":
      return null;
    case "voice_ornek":
      await new Promise((r) => setTimeout(r, 500));
      return [1, 2, 3];
    case "voice_ogret":
      {
        const s = JSON.parse(localStorage.getItem("gmid.settings") ?? "{}");
        s[`dictation.iz.${a.ne}`] = JSON.stringify({ ad: JSON.parse(s["dictation.usakAd"] ?? '"Edgar"'), iz: a.iz });
        localStorage.setItem("gmid.settings", JSON.stringify(s));
      }
      return null;
    case "voice_canli": {
      const s = Math.max(0, Math.sin(now() / 700)) * 0.8 + 0.08;
      return { durum: "Dinliyor: 2 kendi komutun \u00b7 Son duyduğum: \u201cYouTube'u aç.\u201d \u2192 \u201cYouTube'u aç\u201d açıldı", mikrofon: "Mikrofon (HyperX QuadCast S)", seviye: s, konusuyor: s > 0.4 };
    }
    case "ozur_sayaci":
      return { sayi: Math.floor((now() / 1500) % 1000), durum: "Dinliyor: \u201cözür dilerim\u201d" };
    default:
      throw new Error(`Taklit katmanda tanımsız komut: ${cmd}`);
  }
}
