<script lang="ts">
  import { Cpu, Gauge, MemoryStick, Trash2, X, Zap } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';

  let levelFilter = $state<'ALL' | 'INFO' | 'WARN' | 'ERROR' | 'SUCCESS'>('ALL');

  const filteredLogs = $derived.by(() => {
    const list = studio.logs;
    if (levelFilter === 'ALL') return list;
    return list.filter((l) => l.level === levelFilter);
  });

  function levelColor(level: string): string {
    if (level === 'ERROR') return 'text-red-400 bg-red-500/10';
    if (level === 'WARN') return 'text-amber-400 bg-amber-500/10';
    if (level === 'SUCCESS') return 'text-emerald-400 bg-emerald-500/10';
    return 'text-brand-400 bg-brand-500/10';
  }
</script>

{#if studio.logsDrawerOpen}
  <section
    style="height: {studio.logsDrawerHeight}px"
    class="shrink-0 border-t border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-bg flex flex-col overflow-hidden"
  >
    <!-- Header & Telemetry Bar -->
    <div dir="ltr" class="h-9 px-3 border-b border-studio-light-border dark:border-studio-border bg-slate-50 dark:bg-studio-chrome flex items-center justify-between gap-3 text-xs">
      <div class="flex items-center gap-2">
        <span class="font-bold text-slate-700 dark:text-slate-200">Engine Logs & Telemetry</span>
        <div class="flex items-center gap-1">
          {#each ['ALL', 'INFO', 'SUCCESS', 'WARN', 'ERROR'] as lvl (lvl)}
            <button
              type="button"
              onclick={() => (levelFilter = lvl as typeof levelFilter)}
              class="px-1.5 py-0.5 rounded font-mono text-[10px] font-bold transition {levelFilter === lvl
                ? 'bg-brand-600 text-white'
                : 'text-slate-400 hover:bg-slate-200 dark:hover:bg-studio-elevated'}"
            >
              {lvl}
            </button>
          {/each}
        </div>
      </div>

      <!-- Live Telemetry Readouts -->
      <div class="flex items-center gap-3 font-mono text-[11px] text-slate-500 dark:text-slate-400">
        <span class="flex items-center gap-1">
          <MemoryStick class="w-3.5 h-3.5 text-brand-500" />
          <span>RSS {studio.telemetry.rss_mb.toFixed(0)} MB</span>
        </span>
        <span class="hidden sm:flex items-center gap-1">
          <Cpu class="w-3.5 h-3.5 text-emerald-500" />
          <span>{studio.cpuThreads}/{studio.telemetry.logical_cores}T</span>
        </span>
        {#if studio.telemetry.last_rtf}
          <span class="hidden md:flex items-center gap-1 text-emerald-500 font-bold">
            <Gauge class="w-3.5 h-3.5" />
            <span>{studio.telemetry.last_rtf}x RTF</span>
          </span>
        {/if}
        {#if studio.telemetry.loaded_model_id}
          <button
            type="button"
            onclick={() => void studio.unloadModelFromRam()}
            class="px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-500 hover:bg-amber-500 hover:text-slate-950 font-bold flex items-center gap-1 transition"
          >
            <Zap class="w-3 h-3" />
            <span>Unload {studio.telemetry.loaded_model_id}</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={() => void studio.clearBackendLogs()}
          class="p-1 rounded hover:bg-slate-200 dark:hover:bg-studio-elevated text-slate-400 hover:text-red-500"
          title="Clear logs"
        >
          <Trash2 class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onclick={() => (studio.logsDrawerOpen = false)}
          class="p-1 rounded hover:bg-slate-200 dark:hover:bg-studio-elevated text-slate-400 hover:text-white"
          title="Close drawer"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    </div>

    <!-- Log Feed -->
    <div dir="ltr" class="flex-1 overflow-y-auto p-2 font-mono text-[11px] space-y-1">
      {#if filteredLogs.length === 0}
        <div class="py-6 text-center text-slate-400">No log entries.</div>
      {:else}
        {#each filteredLogs as entry (entry.id)}
          <div class="flex items-start gap-2 px-2 py-0.5 rounded hover:bg-slate-100/70 dark:hover:bg-studio-panel/80">
            <span class="text-slate-500 shrink-0">{entry.timestamp}</span>
            <span class="px-1.5 rounded text-[10px] font-bold shrink-0 {levelColor(entry.level)}">
              {entry.level}
            </span>
            <span class="text-brand-500 font-bold shrink-0">[{entry.source}]</span>
            <span class="text-slate-700 dark:text-slate-300 break-words min-w-0">{entry.message}</span>
          </div>
        {/each}
      {/if}
    </div>
  </section>
{/if}
