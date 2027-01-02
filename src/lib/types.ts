// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Rust çekirdeğiyle paylaşılan veri tipleri (alan adları serde camelCase ile birebir).

export interface Device {
  id: string;
  name: string;
  isDefault: boolean;
  level: number;
  muted: boolean;
}

export interface AudioState {
  supported: boolean;
  outputs: Device[];
  inputs: Device[];
  lock: number | null;
}

export interface MicStatus {
  level: number;
  muted: boolean;
  lock: number | null;
}

export interface DevicePrefs {
  name?: string | null;
  icon?: "headphones" | "speaker" | "monitor" | null;
  hidden?: boolean;
}

export interface HotkeyStatus {
  id: string;
  group: string;
  label: string;
  accel: string;
  defaultAccel: string;
  error: string | null;
}

export interface Note {
  id: string;
  title: string;
  body: string;
  color: string;
  font: string;
  pinned: boolean;
  createdAt: number;
  updatedAt: number;
  deletedAt: number | null;
}

export interface NoteSummary {
  id: string;
  title: string;
  preview: string;
  color: string;
  pinned: boolean;
  updatedAt: number;
  deletedAt: number | null;
  createdAt: number;
  /** "lecture": Ders Kaydı'ndan gelen not. */
  kind: "note" | "lecture";
  tasksDone: number;
  tasksTotal: number;
  images: number;
  words: number;
}

export interface NoteInput {
  id: string | null;
  title: string;
  body: string;
  color: string;
  font: string;
  pinned: boolean;
}

export type Repeat = "none" | "daily" | "weekdays" | "weekly" | "monthly";

export interface Reminder {
  id: string;
  title: string;
  note: string;
  dueAt: number;
  repeat: Repeat;
  notified: boolean;
  done: boolean;
  createdAt: number;
}

export interface ReminderInput {
  id: string | null;
  title: string;
  note: string;
  dueAt: number;
  repeat: Repeat;
}

export interface Countdown {
  id: string;
  label: string;
  totalMs: number;
  endsAt: number | null;
  remainingMs: number;
  finished: boolean;
}

export interface TimersSnapshot {
  now: number;
  stopwatch: { running: boolean; elapsedMs: number; laps: number[] };
  countdowns: Countdown[];
}

export interface Alerts {
  reminders: Reminder[];
  timers: Countdown[];
  /** "Kütüphaneye ekleyeyim mi?" kartları. */
  games: GameSuggestion[];
  /** Sesle yazma: "Bunu böyle mi yazayım?" kartları. */
  words: { id: number; from: string; to: string; added?: boolean }[];
}

/** Sesle yazma sözlüğü: `from` duyulunca `to` yazılır. */
export interface DictRule {
  from: string;
  to: string;
  hits: number;
}

/** Kütüphanede olmayan, açıldığı görülen oyun. */
export interface GameSuggestion {
  path: string;
  exe: string;
  name: string;
  /** discord: bilinen oyun listesinde; fullscreen: tam ekran çalışan program. */
  reason: "discord" | "fullscreen";
  seenAt: number;
}

export interface OsdMessage {
  id: number;
  icon: string;
  /** Kısa başlık; boşsa simgeden ya da "Başlık: yazı" biçiminden çıkarılır. */
  title: string;
  text: string;
  /** Ekranda kalma süresi (ms). */
  ms: number;
}

export type JoinKind = "steam" | "exe" | "uri" | "copy";

export interface GameInfo {
  id: string;
  name: string;
  short: string;
  defaultPort: number;
  join: JoinKind;
  exe: string | null;
  queryable: boolean;
  howTo: string;
}

export interface Server {
  id: string;
  name: string;
  game: string;
  host: string;
  port: number;
  queryPort: number | null;
  logo: string | null;
  /** Kart kapağı (https): listede verilen ya da oyunun Steam/Wikipedia kapağı. */
  cover: string | null;
  description: string;
  connectNotes: string;
  /** Sunucu şifresi (Oyna'da oyuna verilir). */
  password: string;
  /** Topluluk listesinden geldi (düzenlenemez). */
  remote: boolean;
  createdAt: number;
}

export interface ServerInput {
  id: string | null;
  name: string;
  game: string;
  host: string;
  port: number | null;
  queryPort: number | null;
  logo: string | null;
  description: string;
  connectNotes: string;
  password: string;
}

export interface Player {
  name: string;
  score: number | null;
  ping: number | null;
}

export interface ServerInfo {
  name: string;
  map: string;
  mode: string;
  version: string;
  players: number;
  maxPlayers: number;
  bots: number;
  password: boolean;
  playerList: Player[];
  favicon: string | null;
  pingMs: number;
}

export interface ServerStatus {
  id: string;
  state: "online" | "offline" | "unknown";
  info: ServerInfo | null;
  error: string | null;
  checkedAt: number;
  stale: boolean;
}

export interface SyncResult {
  servers: Server[];
  error: string | null;
  url: string;
  defaultUrl: string;
}

export interface JoinResult {
  kind: "launched" | "copy";
  address: string;
}

export interface ToolStatus {
  id: string;
  name: string;
  purpose: string;
  installed: boolean;
  sizeMb: number;
}

export interface ToolsState {
  tools: ToolStatus[];
  ready: boolean;
  installing: boolean;
  version: string | null;
}

export interface ToolProgress {
  tool: string;
  name: string;
  stage: "download" | "extract" | "done" | "error";
  done: number;
  total: number;
  error: string | null;
}

export interface QualityOption {
  id: string;
  label: string;
  detail: string;
  size: number | null;
  audioOnly: boolean;
  recommended: boolean;
}

export interface Probe {
  url: string;
  videoId: string;
  title: string;
  uploader: string;
  site: string;
  duration: number | null;
  thumbnail: string | null;
  options: QualityOption[];
  /** Birden çok ses dili (dublaj) varsa. */
  audioLangs: Track[];
  /** Sitenin altyazıları. */
  subtitles: Track[];
}

/** Ses dili ya da altyazı. `code` sitenin kullandığı ad ("tr", "tur", "en-US"…). */
export interface Track {
  code: string;
  label: string;
}

/** İndirmede seçilen dublaj ve altyazılar. */
export interface Langs {
  audio: string | null;
  subs: string[];
}

/** Videonun yanındaki dublaj sesi (`… .ses-en.m4a`). */
export interface Dub {
  path: string;
  lang: string;
  label: string;
}

/** Videonun yanındaki altyazı dosyası. */
export interface Sidecar {
  file: string;
  /** "tr", "en"…; uygulamanın yazıya döktüğünde boş. */
  lang: string;
  label: string;
}

export interface PlaylistEntry {
  id: string;
  url: string;
  title: string;
  duration: number | null;
  uploader: string;
  thumbnail: string | null;
}

export interface PlaylistProbe {
  url: string;
  title: string;
  uploader: string;
  site: string;
  entries: PlaylistEntry[];
}

/** Bağlantı tek video mu, çalma listesi mi? */
export type Parsed = ({ kind: "video" } & Probe) | ({ kind: "playlist" } & PlaylistProbe);

export type DownloadStatus = "queued" | "retrying" | "downloading" | "processing" | "paused" | "done" | "error";

export interface Download {
  id: string;
  url: string;
  videoId: string;
  title: string;
  uploader: string;
  site: string;
  thumbnail: string | null;
  duration: number | null;
  quality: string;
  audioOnly: boolean;
  status: DownloadStatus;
  progress: number;
  size: number | null;
  filePath: string | null;
  error: string | null;
  source: "app" | "extension";
  createdAt: number;
  finishedAt: number | null;
  /** Çalma listesinden geldiyse listenin adı. */
  playlist: string | null;
}

export interface Live {
  id: string;
  progress: number;
  speed: number | null;
  eta: number | null;
  downloaded: number;
  total: number | null;
  phase: "download" | "processing";
}

export interface BridgeStatus {
  port: number;
  paired: boolean;
  lastSeen: number | null;
  browser: string | null;
}

export interface Word {
  start: number;
  end: number;
  text: string;
}

export interface Segment {
  start: number;
  end: number;
  text: string;
  words?: Word[];
}

export interface Transcript {
  downloadId: string;
  source: "lyrics" | "lyrics-timed" | "subtitles" | "whisper";
  language: string;
  segments: Segment[];
  createdAt: number;
}

export interface WhisperModel {
  id: string;
  label: string;
  detail: string;
  sizeMb: number;
  installed: boolean;
}

export interface WhisperStatus {
  program: boolean;
  models: WhisperModel[];
  selected: string;
  ready: boolean;
}

export interface TranscriptProgress {
  id: string;
  /** lang: dil bulunuyor; load: model yükleniyor; whisper: dinliyor (progress 0..1). */
  stage: "lyrics" | "subtitles" | "audio" | "lang" | "load" | "whisper";
  progress: number;
}

/** Sesle yazmadaki bir dikte. */
export interface DictationEntry {
  text: string;
  /** Whisper'ın ham çıktısı (toparlanmadan önce). */
  raw: string;
  at: number;
  /** Bırakıştan yapıştırmaya kadar geçen süre (ms). */
  ms: number;
  tidied: boolean;
  /** Hangi model, hangi kart. */
  engine?: string;
  /** Mikrofonda belirgin bir dert varsa kısa açıklaması. */
  hint?: string | null;
}

export interface DictationStatus {
  supported: boolean;
  enabled: boolean;
  whisperReady: boolean;
  gpuInstalled: boolean;
  /** true: şu an ekran kartında çalışıyor; null: sunucu kapalı. */
  gpuActive: boolean | null;
  /** Şu an yüklü model ve ekran kartının adı. */
  activeModel?: string | null;
  gpuName?: string | null;
  gpuError: string | null;
  /** Model o an ekran kartına yükleniyor (ilk sefer birkaç dakika sürebilir). */
  gpuPreparing?: boolean;
  /** Model bellekte: tuşa basınca hemen yazılır. */
  ready?: boolean;
  llmInstalled: boolean;
  /** "Model yükleniyor" en son ne zaman (ms) ve neden yazdı. */
  bekleme?: [number, string] | null;
  phase: "idle" | "listening" | "transcribing" | "tidying";
  lastError: string | null;
  history: DictationEntry[];
}

/** Kullanıcının kendi çalma listesi. */
export interface UserPlaylist {
  id: string;
  name: string;
  createdAt: number;
  /** Sıralı indirme kimlikleri. */
  items: string[];
}

/** Kütüphanedeki oyun. */
export interface Game {
  id: string;
  name: string;
  source: "steam" | "epic" | "riot" | "xbox" | "other" | "manual" | "archive";
  sourceId: string;
  installDir: string | null;
  exes: string[];
  launch: string | null;
  steamAppid: number | null;
  cover: string | null;
  header: string | null;
  developer: string | null;
  publisher: string | null;
  /** Künye (hepsi olabilir, boş olabilir). */
  developers: string[];
  publishers: string[];
  designers: string[];
  directors: string[];
  year: number | null;
  description: string | null;
  genres: string[];
  categories: string[];
  /** Türkçe etiketler (Roguelike, Co-op…). */
  tags: string[];
  /** Kütüphanede mi; değilse yalnızca Puanlarım'da. */
  inLibrary: boolean;
  /** Platformun (Steam) tuttuğu süre, dakika. */
  platformMinutes: number;
  platformLastPlayed: number | null;
  hidden: boolean;
  addedAt: number;
  /** GMID'in ölçtüğü gerçek oynama (saniye). */
  playedSeconds: number;
  sessions: number;
  lastPlayed: number | null;
  /** Şu an açıksa başlangıcı (ms). */
  runningSince: number | null;
  /** GMID'in oyun algılaması ekledi (kullanıcı elle eklemedi). */
  auto?: boolean;
}

/** Taramada bulunan oyun. */
export interface FoundGame {
  source: "steam" | "epic" | "riot" | "xbox" | "other" | "manual";
  sourceId: string;
  name: string;
  installDir: string | null;
  exes: string[];
  launch: string | null;
  steamAppid: number | null;
  platformMinutes: number;
  lastPlayed: number | null;
  already: boolean;
}

export interface PlaySession {
  id: string;
  gameId: string;
  startedAt: number;
  endedAt: number | null;
  seconds: number;
}

export interface RunningApp {
  name: string;
  path: string;
  title: string;
}

/** Puanlama kartının 5 sorusu; `null` = "Yok". */
/** Soru → puan (1–10) ya da null ("Yok"). Oyunda: gameplay, story, enjoyment, visuals, performance;
 *  filmde: story, acting, direction, pace, enjoyment. */
export type Scores = Record<string, number | null>;

/** Oyun: playing · finished · completed · dropped · wishlist — Film/dizi: watching · watched · dropped · watchlist */
export type ReviewStatus = "playing" | "finished" | "completed" | "dropped" | "wishlist" | "watching" | "watched" | "watchlist";

/** Film/dizi için ek alanlar. */
export interface ReviewExtra {
  season?: number | null;
  episode?: number | null;
  where?: string | null;
  with?: string | null;
}
export type Recommend = "yes" | "maybe" | "no";

export interface Review {
  id: string;
  author: string;
  subjectKind: "game" | "title";
  subjectId: string;
  scores: Scores;
  extra: ReviewExtra | null;
  /** Elle düzeltme (−1 … +1). */
  adjust: number;
  /** "İstiyorum" durumunda puan yok. */
  overall: number | null;
  oneLiner: string | null;
  notes: string | null;
  status: ReviewStatus | null;
  recommend: Recommend | null;
  finishedAt: number | null;
  createdAt: number;
  updatedAt: number;
}

export interface ReviewInput {
  subjectKind: "game" | "title";
  subjectId: string;
  scores: Scores;
  adjust: number;
  oneLiner: string | null;
  notes: string | null;
  status: ReviewStatus | null;
  recommend: Recommend | null;
  extra?: ReviewExtra | null;
}

/** Takip ettiğim oyunlar: son 3 resmi duyuru. */
export interface FollowUpdate { gid: string; title: string; url: string; date: number; summary: string; kind: "patch" | "drops" | "season" | "news"; /** Steam dışı oyunlarda duyurunun görseli. */ image?: string }
export interface Followed { appid: number; name: string; updates: FollowUpdate[]; checked: number | null; error: string | null }

/** Steam mağazası arama sonucu. */
export interface StoreHit {
  appid: number;
  name: string;
  image: string | null;
}

/** Klipler: kayıt programlarının klip ve ekran görüntüleri (dosyalar yerinde). */
export interface Clip {
  id: string;
  path: string;
  /** Dosya adı (uzantısız). */
  name: string;
  kind: "clip" | "shot";
  source: "nvidia" | "xbox" | "amd" | "obs" | "steam" | "medal" | "folder" | "gmid";
  gameId: string | null;
  gameHint: string | null;
  title: string | null;
  size: number;
  duration: number | null;
  width: number | null;
  height: number | null;
  thumb: string | null;
  favorite: boolean;
  createdAt: number;
}

export interface ReplaySettings {
  seconds: number;
  fps: number;
  quality: "low" | "normal" | "high";
  auto: boolean;
  monitor: number;
  desktop: boolean;
  mic: boolean;
  allMonitors: boolean;
  enabled: boolean;
  voice: boolean;
  /** Oyun açıkken: hafif | seçilen ayarlarla | kaydetme. */
  game: "light" | "full" | "off";
}

export interface ReplayStatus {
  supported: boolean;
  running: boolean;
  starting: boolean;
  encoder: string | null;
  fps: number;
  since: number | null;
  bufferBytes: number;
  error: string | null;
  audio: boolean;
  discordSplit: boolean;
  realFps: number | null;
  voice: string | null;
  /** Oyun için hafif kipte kaydediyor. */
  light: boolean;
  /** "Oyunda en hafif" kip yüzünden bekliyor. */
  hafifBekliyor?: boolean;
  settings: ReplaySettings;
}

export interface ClipRoot {
  path: string;
  label: string;
  custom: boolean;
  exists: boolean;
}

/** Oyun Modu ayarları (`gamemode.profile`). */
export interface GameModeProfile {
  /** Kütüphanedeki bir oyun açılınca kendiliğinden. */
  auto: boolean;
  power: boolean;
  /** Geçilecek ses çıkışı; null değiştirme. */
  output: string | null;
  micLock: boolean;
  quiet: boolean;
  stopBackground: boolean;
  /** Ses modelleri bellekten çıksın. */
  modeller: boolean;
  closeApps: string[];
}

export interface GameModeStatus {
  active: boolean;
  reason: "manual" | "auto" | null;
  since: number | null;
  quiet: boolean;
  stopBackground: boolean;
  modeller: boolean;
  /** Kullanılan profilin adı (null: Genel). */
  profile?: string | null;
}
/** Oyun Modu → "Ses modelleri": kurulu bir model. */
export interface SesModeli {
  id: string;
  ad: string;
  /** Seçili olan, o sığmayınca çalışan yedek ya da hiç kullanılmayan. */
  kullanim: "secili" | "yedek" | "bos";
  boyutMb: number;
  bellekte: boolean;
  silinebilir: boolean;
}
/** Oyuna özel Oyun Modu profili. */
export interface GameModeNamed { id: string; name: string; games: string[]; profile: GameModeProfile }

/** Film & Dizi kaydı (bilgiler Wikipedia + Wikidata). */
export interface Title {
  id: string;
  kind: "movie" | "series";
  name: string;
  original: string | null;
  year: number | null;
  poster: string | null;
  summary: string | null;
  directors: string[];
  cast: string[];
  genres: string[];
  /** Dakika (film). */
  runtime: number | null;
  seasons: number | null;
  episodes: number | null;
  wikiTitle: string | null;
  addedAt: number;
}

/** Film/dizi araması sonucu. */
export interface TitleHit {
  wikiTitle: string;
  name: string;
  description: string;
  image: string | null;
  wikidata: string | null;
  kind: "movie" | "series";
  year: number | null;
}

/** Format: katalogdaki ya da listedeki bir program. */
export interface InstallItem {
  /** winget / Mağaza kimliği; web için kısa ad. */
  id: string;
  name: string;
  /** winget · msstore (Microsoft Store) · web (indirme sayfası açılır) */
  source: "winget" | "msstore" | "web";
  category?: string | null;
  url?: string | null;
  note?: string | null;
}

export type InstallStepState = "waiting" | "running" | "done" | "already" | "opened" | "failed" | "skipped";

export interface InstallStep {
  id: string;
  name: string;
  state: InstallStepState;
  /** 0..1, indirilirken. */
  progress: number | null;
  message: string | null;
}

export interface InstallRun {
  running: boolean;
  stopping: boolean;
  steps: InstallStep[];
  started: number | null;
  finished: number | null;
}

/** winget araması sonucu. */
export interface InstallHit {
  id: string;
  name: string;
  version: string;
}

export interface KitRequest {
  dir: string;
  items: InstallItem[];
  setup: string | null;
  backup: boolean;
  backupOptions: { videos: boolean; tools: boolean };
}

export interface KitResult {
  path: string;
  programs: number;
  setup: boolean;
  backupSize: number | null;
}

export interface KitProgress {
  stage: "script" | "setup" | "backup" | "done";
  done: number;
  total: number;
}

/** GMID-Yedek.zip içindeki bilgi. */
export interface BackupManifest {
  app: string;
  version: string;
  created: number;
  root: string;
  home: string;
  folders: string[];
}

/** Klip kırpma / Discord'a sığdırma seçenekleri. */
export interface FitOptions {
  start?: number | null;
  end?: number | null;
  /** Hedef boyut (MB); `null`: sınırsız, yalnız kırp. */
  limitMb: number | null;
  /** av1: aynı boyutta daha net · h264: her yerde oynar */
  codec: "av1" | "h264";
  /** Kare hızını koru (60 fps), gerekirse çözünürlük düşsün. */
  smooth?: boolean;
  /** Çözünürlüğü koru (tek tık varsayılanı). */
  keep?: boolean;
}

export interface FitResult {
  path: string;
  /** Bayt. */
  size: number;
  height: number;
  fps: number;
  /** Zaten sığıyordu, klibin kendisi kopyalandı. */
  original: boolean;
}

/** "Discord'a hazırla" hazır seçeneği. */
export interface FitChoice {
  key: string;
  title: string;
  note: string;
  options: FitOptions;
  height: number;
  fps: number;
  /** Beklenen boyut (bayt). */
  size: number;
  quality: "great" | "good" | "ok" | "poor";
  recommended: boolean;
}

export interface FitPlan {
  video: number;
  audio: number;
  height: number;
  fps: number;
  quality: "great" | "good" | "ok" | "poor";
}

export interface UpdateRelease {
  build: number;
  title: string;
  notes: string;
  published: string;
  size: number;
}

export interface UpdateStatus {
  /** Bu kopyanın derleme numarası (geliştirme derlemesinde yok). */
  current: number | null;
  latest: UpdateRelease | null;
  available: boolean;
  checkedAt: number | null;
  error: string | null;
  progress: number | null;
}

/** Ücretsiz oyun dağıtımı (GamerPower ya da Epic). */
export interface Giveaway {
  id: string;
  title: string;
  /** epic | steam | gog | playstation | xbox | ubisoft | ea | prime | itch | battlenet | mobile | other */
  store: string;
  platforms: string;
  worth: string | null;
  image: string | null;
  url: string;
  starts: number | null;
  ends: number | null;
  upcoming: boolean;
  /** Oyunu veren site (fanatical, indiegala…); boşsa veren = platform. */
  giver?: string;
}

/** İstek listesindeki bir oyunun en iyi indirimi. */
export interface WishDeal {
  gameId: string;
  name: string;
  cover: string | null;
  store: string;
  price: string;
  regular: string | null;
  discount: number;
  url: string;
}

export interface DealsSnapshot {
  free: Giveaway[];
  upcoming: Giveaway[];
  wishlist: WishDeal[];
  wishCount: number;
  fetchedAt: number | null;
  error: string | null;
}

export interface DealsPrefs {
  notifyFree: boolean;
  /** Bildirim gelecek mağazalar (boşsa hepsi). */
  stores: string[];
  notifyWish: boolean;
  minDiscount: number;
}

/** GMID Wrapped: dönem özeti. */
export interface Wrapped {
  from: number;
  to: number;
  totalSeconds: number;
  sessions: number;
  daysPlayed: number;
  distinctGames: number;
  top: { name: string; seconds: number; sessions: number; cover: string | null }[];
  longest: { game: string; seconds: number; at: number } | null;
  /** 0 = Pazartesi */
  bestWeekday: number | null;
  hours: number[];
  nightShare: number;
  weekendShare: number;
  newGames: number;
  ratedGames: number;
  bestGame: [string, number] | null;
  titlesWatched: number;
  bestTitle: [string, number] | null;
  clips: number;
  shots: number;
  downloads: number;
  notes: number;
  badges: { id: string; title: string; desc: string }[];
  /** Oynama süreleri (sn): dönem bir aydan uzunsa ay ay, değilse gün gün. */
  slices: number[];
  /** En çok oynanan gün: [an, saniye] */
  busiestDay: [number, number] | null;
  streak: number;
  /** Dönemin ilk oturumu: [oyun, an] */
  first: [string, number] | null;
  /** Bir önceki aynı uzunluktaki dönem (sn). */
  prevSeconds: number;
  posters: { name: string; poster: string; overall: number | null }[];
  moments: { title: string | null; game: string | null; thumb: string; at: number }[];
}

/** Genel arama sonucu. */
export interface SearchHit {
  kind: "note" | "game" | "title" | "video" | "clip" | "reminder";
  id: string;
  title: string;
  sub: string;
  image: string | null;
}

/** Oyun İçi Panel performans ölçümü. */
export interface PerfSample {
  cpu: number | null;
  ramUsed: number | null;
  ramTotal: number | null;
  gpu: number | null;
  gpuTemp: number | null;
  vramUsed: number | null;
  vramTotal: number | null;
  gpuName: string | null;
  fps: number | null;
  fpsApp: string | null;
  /** RivaTuner (RTSS) çalışıyor mu. */
  rtss: boolean;
  fpsSource: "rtss" | "presentmon" | null;
  /** PresentMon: missing (kurulmamış) · permission (izin yok) · ready · running · error */
  fpsState: "missing" | "permission" | "ready" | "running" | "error";
  /** FPS neden yok (görünür açıklama). */
  fpsNote: string | null;
  /** ACPI sıcaklığı (°C, yaklaşık; her bilgisayarda yok). */
  cpuTemp: number | null;
  /** İşlemcinin şu anki saat hızı (MHz). */
  cpuMhz: number | null;
  /** Disk etkinliği (%). */
  disk: number | null;
  /** Ağ indirme / yükleme (bayt/sn). */
  netRx: number | null;
  netTx: number | null;
}

/** Oyun İçi Panel hangi kipte açıldı. */
export interface PanelOpen {
  mode: "interactive" | "glance";
  /** Oyun özel tam ekranda. */
  exclusive: boolean;
  /** Oyun odak gidince küçüldü. */
  minimizes: boolean;
  exe: string | null;
  /** Oyun kenarlıksız tam ekran listesinde. */
  borderless: boolean;
  /** Bakış kipinde fareyi panele geçiren tuş. */
  grab?: "middle" | "left" | "off";
}

export interface FpsTest {
  kurulu: boolean;
  grupta: boolean;
  gorev: boolean;
  state: FpsStatus["state"];
  message: string | null;
  kare: number;
  /** [program adı, fps] */
  programlar: [string, number][];
  ayrinti: string | null;
}

/** GMID'in oyuna etkisi: GMID açık ve uykudayken ölçülen kare hızları. */
export interface FpsEtkiSonuc {
  at: number;
  oyun: string;
  acik: number;
  kapali: number;
  /** En yavaş yüzde 1'lik karelerin FPS'i. */
  acikDip: number;
  kapaliDip: number;
  kayip: number;
  /** 0: klip kaydı kapalıydı. */
  kayitFps: number;
  /** NVIDIA | AMD | Intel | İşlemci */
  kodlayici: string;
  karar: "yok" | "az" | "belirgin" | "belirsiz" | "sinir";
  /** GMID açıkken parçalarının yükü (yüzde), en çok yoran önce. */
  yuk: { ad: string; islemci: number; ekran: number }[];
}

export interface FpsEtki {
  asama: "bos" | "bekliyor" | "olcuyor" | "bitti" | "hata";
  yazi: string;
  yuzde: number;
  sonuc: FpsEtkiSonuc | null;
}

/** "Oyun açıkken GMID": en hafif kip ve son oyunda GMID'in ortalama yükü. */
export interface OyundaDurum {
  hafif: boolean;
  /** Şu an en hafif kipte mi (oyun açık). */
  etkin: boolean;
  oyun: string | null;
  son: { at: number; oyun: string; dakika: number; olcum: number; hafif: boolean; yuk: FpsEtkiSonuc["yuk"] } | null;
  /** Son oyunda GMID'den başka en çok yoran programlar (GMID kapanınca unutulur). */
  digerleri: FpsEtkiSonuc["yuk"];
  /** Son oyunda oyunun üstünde duran pencereler; oran: bakışların yüzdesi. */
  ustte: { ad: string; oran: number }[];
  karar: { iyi: boolean; yazi: string } | null;
}

/** "Bilgisayarın oyuna hazır mı?" sonucu; önemli olan üstte. */
export interface HekimRapor {
  at: number;
  bulgular: { id: string; onem: "kotu" | "uyari" | "iyi"; ad: string; yazi: string; bilgi: string | null; dugme: string | null }[];
  /** Şu an en çok yoran programlar (yüzde). */
  programlar: { ad: string; islemci: number; ekran: number }[];
}

export interface FpsStatus {
  state: "missing" | "permission" | "ready" | "running" | "error";
  /** İzin istendi ama Windows oturumu henüz yenilenmedi. */
  relogin: boolean;
  message: string | null;
}

/** Ses karıştırıcısındaki bir uygulama. */
export interface AppVolume {
  /** 0: sistem sesleri */
  pid: number;
  name: string;
  exe: string;
  level: number;
  muted: boolean;
  /** Şu an ses çıkarıyor mu. */
  active: boolean;
}

/** Sunucu bildirimi: açılınca ve/veya en az N kişi olunca. */
export interface ServerWatch {
  online: boolean;
  minPlayers: number | null;
}

/** Zamanlı kapatma. */
export interface PowerPlan {
  action: "shutdown" | "restart" | "sleep";
  /** Ne zaman (ms). */
  at: number;
  /** Son dakika uyarısı kapatıldı (süre işlemeye devam eder). */
  hidden: boolean;
}

/** Şimdi çalan (Windows medya oturumu: Spotify, YouTube…). */
export interface NowPlaying {
  app: string;
  title: string;
  artist: string;
  playing: boolean;
  /** Kapak (data: URL). */
  thumb: string | null;
  /** Ham uygulama kimliği (ses karıştırıcısıyla eşlemek için). */
  source: string;
  /** Program desteklemiyorsa null. */
  shuffle: boolean | null;
  repeat: "none" | "track" | "list" | null;
  /** Saniye; bilinmiyorsa null. */
  position: number | null;
  duration: number | null;
}

/** Bağlantı testi: bir hedefin ping sonuçları. */
export interface NetProbe {
  id: string;
  group: "net" | "internet" | "gmid" | "game";
  label: string;
  host: string;
  /** Her ping (ms); yanıt yoksa null. */
  samples: (number | null)[];
  avg: number | null;
  min: number | null;
  max: number | null;
  jitter: number | null;
  /** Kayıp yüzdesi. */
  loss: number;
  /** "game": sunucu ping'e kapalı, oyunun sorgusuyla ölçüldü. */
  via: "icmp" | "game";
}

export interface NetReport {
  at: number;
  quick: boolean;
  link: { kind: "wifi" | "ethernet" | "other" | ""; name: string };
  probes: NetProbe[];
  verdict: { level: "good" | "warn" | "bad"; title: string; detail: string };
}

/** Ekran kartı sürücüsü: kurulu ve (NVIDIA'da) en yeni sürüm. */
export interface DriverStatus {
  vendor: "nvidia" | "amd" | "intel" | "";
  gpu: string;
  installed: string;
  latest: string | null;
  released: string | null;
  newer: boolean;
  url: string;
  checkedAt: number;
  error: string | null;
}

/** Sistem özellikleri (Windows'un kendi kayıtlarından; boyutlar bayt). */
export interface Specs {
  os: { name: string; version: string; build: string; computer: string; maker: string; model: string; uptimeMin: number };
  cpu: { name: string; cores: number; threads: number; mhz: number }[];
  /** Ekran kartları, belleği büyükten küçüğe; ilki asıl kart. */
  gpu: { name: string; vram: number; driver: string; width: number; height: number; hz: number }[];
  /** `type`: SMBIOS bellek türü (26 DDR4, 34 DDR5). */
  ram: { total: number; modules: { slot: string; size: number; speed: number; maker: string; part: string; type: number }[] };
  board: { maker: string; product: string; bios: string; biosDate: string };
  disks: { name: string; size: number; media: string; bus: string }[];
  volumes: { letter: string; label: string; size: number; free: number }[];
  monitors: { name: string; maker: string; year: number; inches: number }[];
  input: { kind: string; name: string }[];
  audio: { kind: string; name: string }[];
  net: { name: string; desc: string; speed: string }[];
  /** `kind`: "Varsayılan" | "Yazıcı" */
  printers: { kind: string; name: string }[];
  cameras: { kind: string; name: string }[];
  /** Ne zaman okundu (ms); bilgiler saklanır, Yenile ile yeniden okunur. */
  readAt: number;
}

/** Karaoke: şarkının ayrılmış müziği/vokali. */
export interface KaraokeStatus {
  ready: boolean;
  music: string | null;
  vocals: string | null;
  /** İlk kullanımda inecek (MB); 0: hazır. */
  downloadMb: number;
  /** Şu an hazırlanan şarkı. */
  busy: string | null;
  /** Müzik internetten bulunan temiz sürümse. */
  online: KaraokeOnline | null;
  /** Yapay zekâyla ayrılmış müzik de var mı. */
  separated: boolean;
}

export interface KaraokeOnline {
  file: string;
  title: string;
  url: string;
  /** Hizalama kayması (sn). */
  offset: number;
  /** 0..1 benzerlik. */
  score: number;
}

export interface KaraokeHit {
  url: string;
  title: string;
  channel: string;
  duration: number | null;
}

/** Bir videodan çıkarılmış temiz konuşma parçaları. */
export interface Karakter {
  id: string;
  ad: string;
  olusturma: number;
  parcalar: { dosya: string; sn: number; yol: string }[];
}

export interface KaraokeProgress {
  id: string;
  stage: "runtime" | "model" | "decode" | "check" | "separate" | "save" | "download" | "align";
  progress: number;
  gpu: boolean;
}

export interface KaraokeMix {
  voice: string;
  songStart: number;
  latency: number;
  voiceGain: number;
  musicGain: number;
  echo: boolean;
  output: string | null;
  title: string;
}

export interface KaraokeRecording {
  path: string;
  name: string;
  size: number;
  modified: number;
}

/** GMID'in kendi oynatıcısının durumu (oyun içi paneldeki "Şimdi çalan" için, pencereler arası). */
export interface GmidPlayerState {
  title: string;
  artist: string;
  thumb: string | null;
  playing: boolean;
  shuffle: boolean;
  repeat: "none" | "track" | "list";
  position: number;
  duration: number;
  volume: number;
  muted: boolean;
}

/** Program Kaldırıcı: kurulu program. */
export interface InstalledProgram {
  id: string;
  name: string;
  version: string;
  publisher: string;
  location: string;
  uninstall: string;
  exe: string;
  sizeKb: number;
  /** "20240131" */
  date: string;
  kind: ProgramKind;
  /** Türün uyarısı (boş olabilir). */
  note: string;
  /** Gerçek kurulum klasörü (bilinmiyorsa boş). */
  folder: string;
  /** "machine": tüm kullanıcılar, "user": yalnız bu kullanıcı */
  scope: "machine" | "user";
  /** "64" | "32" | "" */
  arch: string;
  installer: string;
}

export type ProgramKind = "app" | "game" | "driver" | "runtime" | "microsoft";

export interface ProgramList {
  programs: InstalledProgram[];
  /** Listede gösterilmeyen sistem bileşeni / güncelleme sayısı. */
  hidden: number;
}

export interface UninstallState {
  running: boolean;
  removed: boolean;
}

export interface Leftover {
  kind: "dir" | "file" | "key" | "value";
  path: string;
  value: string | null;
  reason: string;
  strong: boolean;
  size: number;
}

export interface LeftoverScan {
  id: string;
  name: string;
  removed: boolean;
  items: Leftover[];
  skipped: { path: string; reason: string }[];
}

export interface CleanResult {
  done: string[];
  failed: [string, string][];
  backup: string;
}

export interface FootballTransfer {
  date: string;
  player: string;
  playerId: string;
  from: FootballTeam;
  to: FootballTeam;
  /** loan | free | undisclosed | fee | (ham tür) */
  kind: string;
  amount: number;
}

export interface FootballTeam {
  id: string;
  name: string;
  short: string;
  logo: string;
}

export interface FootballMatch {
  id: string;
  league: string;
  /** Başlama zamanı (UTC). */
  date: string;
  state: "pre" | "in" | "post";
  /** "67'", "İY", "MS"… (başlamamışsa boş) */
  status: string;
  home: { team: FootballTeam; score: number | null; winner: boolean };
  away: { team: FootballTeam; score: number | null; winner: boolean };
  events: { kind: "goal" | "pen" | "own" | "red"; minute: string; player: string; side: "home" | "away" }[];
}

export interface FootballRow {
  rank: number;
  team: FootballTeam;
  played: number;
  won: number;
  draw: number;
  lost: number;
  gf: number;
  ga: number;
  points: number;
  note: string;
  color: string;
}

export interface FootballGroup {
  name: string;
  rows: FootballRow[];
}

export interface FootballPlayer {
  id: string;
  name: string;
  jersey: string;
  /** G kaleci · D defans · M orta saha · F forvet */
  pos: "G" | "D" | "M" | "F" | "";
  age: number | null;
  nation: string;
  photo: string;
}

export interface FootballTeamPage {
  team: FootballTeam;
  league: string;
  standing: string;
  venue: string;
  players: FootballPlayer[];
  results: FootballMatch[];
  fixtures: FootballMatch[];
}

export interface FootballLeader {
  name: string;
  photo: string;
  team: FootballTeam;
  value: number;
}

export interface FootballLeaders {
  goals: FootballLeader[];
  assists: FootballLeader[];
}

export interface FootballFav {
  league: string;
  id: string;
  name: string;
  logo: string;
}

/** DNS seçici. */
export interface DnsPreset { id: string; name: string; detail: string; servers: string[] }
export interface DnsStatus { servers: string[]; adapters: string[]; preset: string | null; presets: DnsPreset[] }
export interface DnsBench { id: string; ms: number | null }

/** Ses Paneli: bir tuşa atanmış ses. */
export interface SoundPad { id: string; key: string; path: string; name: string; volume: number }
export interface SoundpadConfig {
  enabled: boolean;
  pads: SoundPad[];
  soundVolume: number;
  micVolume: number;
  passthrough: boolean;
  monitor: boolean;
  monitorVolume: number;
  micId: string;
  stopKey: string;
  overlap: boolean;
  voice: VoiceConfig;
}
export interface VoiceConfig { preset: string; pitch: number; hearSelf: boolean; keys: boolean }
export interface VoicePreset { id: string; name: string; desc: string; key: string; shifts: boolean }
export interface SoundEndpoint { id: string; name: string; isDefault: boolean; virtualCable: boolean }
export interface SoundpadStatus {
  supported: boolean;
  config: SoundpadConfig;
  devices: {
    cable: SoundEndpoint | null;
    cableMic: string;
    inputs: SoundEndpoint[];
    defaultOutputIsCable: boolean;
    defaultInputIsCable: boolean;
    defaultOutputName: string;
  };
  running: boolean;
  error: string | null;
  /** Discord bütün ekranı yayınlarken konuşma iki kere gider (kablo özel kullanımda açılamadı). */
  karisiyor?: boolean;
  playing: string[];
  missing: string[];
  /** Ses kimliği ("stop": durdurma tuşu) → neden kaydedilemedi. */
  keyErrors: Record<string, string>;
  ffmpeg: boolean;
  voices: VoicePreset[];
}

/** Ders kaydı: dakika işaretli yazı parçası. */
export interface LectureSegment { at: number; text: string }
export interface LectureStatus {
  supported: boolean;
  recording: boolean;
  paused: boolean;
  /** Kayıt bitti, son parça yazıya dökülüyor. */
  finishing: boolean;
  title: string;
  startedAt: number;
  elapsed: number;
  level: number;
  segments: LectureSegment[];
  busy: boolean;
  /** Henüz kesinleşmemiş parçanın taslağı (kelime kelime akar). */
  draft: string;
  error: string | null;
  noteId: string | null;
  audio: string | null;
}

/** Belge dönüştürücü: okunan dosya. */
export interface DocProbe {
  path: string;
  name: string;
  size: number;
  ext: string;
  kind: "pdf" | "word" | "text" | "excel" | "csv" | "slides" | "image" | "unknown";
  targets: string[];
}

export interface DocItem {
  op: "convert" | "merge" | "images" | "split" | "extract" | "rotate" | "delete" | "compress" | "protect" | "unlock" | "reorder";
  paths: string[];
  target?: string;
  opts?: { pages?: string; deg?: number; oneSheet?: boolean; a4?: boolean; dpi?: number; level?: string; password?: string; order?: number[] };
}

export interface DocJob {
  id: string;
  name: string;
  label: string;
  output: string;
  status: "queued" | "running" | "done" | "error" | "cancelled";
  progress: number;
  note: string;
  error: string;
}

export interface DocStatus {
  pdfium: boolean;
  pandoc: boolean;
  pandocMb: number;
  ocr: boolean;
  office: { word: boolean; excel: boolean; powerpoint: boolean; libreoffice: boolean };
}

/** Dönüştürücü: okunan dosya. */
export interface ConvProbe {
  path: string;
  name: string;
  size: number;
  kind: "video" | "audio" | "image" | "unknown";
  duration: number;
  width: number;
  height: number;
  vcodec: string;
  acodec: string;
  targets: string[];
}

export interface ConvItem {
  path: string;
  target: string;
  quality: "high" | "medium" | "small";
  height: number;
}

export interface ConvJob {
  id: string;
  input: string;
  name: string;
  output: string;
  target: string;
  status: "queued" | "running" | "done" | "error" | "cancelled";
  progress: number;
  fast: boolean;
  error: string;
  size: number;
}

/** Sesli komut dinleyicisinin şu anki hâli. */
export interface KomutCanli {
  durum: string | null;
  /** Dinlenen mikrofon; dinlenmiyorsa null. */
  mikrofon: string | null;
  /** 0..1 */
  seviye: number;
  konusuyor: boolean;
}
