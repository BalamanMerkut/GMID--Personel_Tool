<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Ajanda üst sekmeleri: Notlar · Ders Kaydı · Hatırlatıcılar · Sayaç.
  // Yan menüde alt bölümler ekranın altında kalabildiği için başlığın yanında da durur; canlı rozetler taşır.
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import type { NavGroup } from "../nav";

  let { tabs, current, onnavigate }: { tabs: NavGroup["tabs"]; current: string; onnavigate: (id: string) => void } = $props();

  let recording = $state(false);
  let due = $state(0);
  let upcoming = $state(0);
  let running = $state(0);

  async function refreshLecture() {
    const s = await api.lecture.status().catch(() => null);
    recording = !!s && (s.recording || s.finishing);
  }
  async function refreshReminders() {
    const list = await api.reminders.list().catch(() => []);
    const now = Date.now();
    due = list.filter((r) => !r.done && r.dueAt <= now).length;
    upcoming = list.filter((r) => !r.done && r.dueAt > now).length;
  }
  async function refreshTimers() {
    const t = await api.timers.state().catch(() => null);
    running = t ? (t.stopwatch.running ? 1 : 0) + t.countdowns.filter((c) => c.endsAt !== null && !c.finished).length : 0;
  }

  onMount(() => {
    void refreshLecture();
    void refreshReminders();
    void refreshTimers();
    // Zamanı gelen hatırlatıcı olay beklemeden de rozete düşsün.
    const tick = setInterval(() => void refreshReminders(), 30_000);
    const stops = [
      on("lecture-changed", () => void refreshLecture()),
      on("reminders-changed", () => void refreshReminders()),
      on("alarm-changed", () => void refreshReminders()),
      on("timers-changed", () => void refreshTimers()),
    ];
    return () => {
      clearInterval(tick);
      for (const s of stops) void s.then((f) => f());
    };
  });

  function badge(id: string): { text: string; tone: "red" | "teal"; title: string } | null {
    if (id === "lecture" && recording) return { text: "●", tone: "red", title: "Kayıt sürüyor" };
    if (id === "reminders" && due) return { text: String(due), tone: "red", title: `${due} hatırlatıcının zamanı geldi` };
    if (id === "reminders" && upcoming) return { text: String(upcoming), tone: "teal", title: `${upcoming} yaklaşan hatırlatıcı` };
    if (id === "timer" && running) return { text: String(running), tone: "teal", title: `${running} sayaç çalışıyor` };
    return null;
  }
</script>

<nav class="atabs" aria-label="Ajanda bölümleri">
  {#each tabs as t (t.id)}
    {@const b = badge(t.id)}
    <button class="tab" class:on={t.id === current} aria-current={t.id === current ? "page" : undefined} title={t.label} onclick={() => t.id !== current && onnavigate(t.id)}>
      <Icon name={t.icon} size={16} />
      <span class="lb">{t.label}</span>
      {#if b}<span class="bd {b.tone}" class:dot={b.text === "●"} title={b.title}>{b.text === "●" ? "" : b.text}</span>{/if}
    </button>
  {/each}
</nav>

<style>
  .atabs { display: flex; align-items: center; gap: 2px; padding: 4px; border-radius: 12px; background: rgba(255, 255, 255, 0.035); border: 1px solid var(--line); min-width: 0; }
  .tab { position: relative; display: inline-flex; align-items: center; gap: 7px; border: 0; background: transparent; color: var(--muted); font: inherit; font-size: 13.5px; font-weight: 600; padding: 7px 13px; border-radius: 9px; cursor: pointer; white-space: nowrap; transition: background 0.15s, color 0.15s; }
  .tab:hover:not(.on) { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .tab.on { color: #1a1408; background: var(--gold); box-shadow: 0 4px 14px rgba(227, 194, 112, 0.22); cursor: default; }
  .bd { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; font-size: 10.5px; font-weight: 800; display: grid; place-items: center; }
  .bd.teal { background: var(--teal); color: #071415; }
  .bd.red { background: #e5484d; color: #fff; }
  .bd.dot { min-width: 9px; width: 9px; height: 9px; padding: 0; animation: blink 1.2s ease-in-out infinite; }
  .tab.on .bd.teal { background: rgba(26, 20, 8, 0.82); color: var(--gold-glow); }
  @keyframes blink { 50% { opacity: 0.35; } }
  /* Dar pencerede seçili olmayan sekmeler yalnız simge. */
  @media (max-width: 1480px) {
    .tab:not(.on) .lb { display: none; }
    .tab:not(.on) { padding: 7px 10px; }
    .tab:not(.on) .bd { position: absolute; top: 1px; right: 1px; min-width: 15px; height: 15px; font-size: 9.5px; padding: 0 3px; }
    .tab:not(.on) .bd.dot { min-width: 8px; width: 8px; height: 8px; top: 5px; right: 5px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .bd.dot { animation: none; }
  }
</style>
