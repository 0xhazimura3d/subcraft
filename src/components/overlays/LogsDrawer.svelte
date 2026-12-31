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
    if (level === 'ERROR') return 'text-err dark:text-err-dark';
    if (level === 'WARN') return 'text-warn dark:text-warn-dark';
    if (level === 'SUCCESS') return 'text-ok dark:text-ok-dark';
    return 'text-support dark:text-support-dark';
  }
</script>

{#if studio.logsDrawerOpen}
  <section
    style="height: {studio.logsDrawerHeight}px"
    class="shrink-0 border-t border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-bg flex flex-col overflow-hidden"
  >
    <!-- Header & Telemetry Bar -->
    <div dir="ltr" class="h-10 px-4 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-chrome flex items-center justify-between gap-3 text-xs">
      <div class="flex items-center gap-3">
        <span class="font-medium text-ink-light dark:text-ink">Engine logs</span>
        <div class="flex items-center gap-1">
          {#each ['ALL', 'INFO', 'SUCCESS', 'WARN', 'ERROR'] as lvl (lvl)}
            <button
              type="button"
              onclick={() => (levelFilter = lvl as typeof levelFilter)}
              class="h-6 px-2 rounded-md font-mono text-xs font-medium transition-colors duration-150 {levelFilter === lvl
                ? 'studio-active-surface text-ink-light dark:text-ink'
                : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink'}"
            >
              {lvl}
            </button>
          {/each}
        </div>
      </div>

      <!-- Live Telemetry Readouts -->
      <div class="flex items-center gap-3 font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted">
        <span class="flex items-center gap-1.5">
          <MemoryStick class="w-4 h-4" strokeWidth={1.5} />
          <span>RSS {studio.telemetry.rss_mb.toFixed(0)} MB</span>
        </span>
        <span class="hidden sm:flex items-center gap-1.5">
          <Cpu class="w-4 h-4" strokeWidth={1.5} />
          <span>{studio.cpuThreads}/{studio.telemetry.logical_cores}T</span>
        </span>
        {#if studio.telemetry.last_rtf}
          <span class="hidden md:flex items-center gap-1.5 text-brand-700 dark:text-brand-400 font-medium">
            <Gauge class="w-4 h-4" strokeWidth={1.5} />
            <span>{studio.telemetry.last_rtf}x RTF</span>
          </span>
        {/if}
        {#if studio.telemetry.loaded_model_id}
          <button
            type="button"
            onclick={() => void studio.unloadModelFromRam()}
            class="btn-secondary h-7 px-2 rounded-md text-xs font-medium flex items-center gap-1"
          >
            <Zap class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
            <span>Unload {studio.telemetry.loaded_model_id}</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={() => void studio.clearBackendLogs()}
          class="h-7 w-7 rounded-md flex items-center justify-center hover:bg-studio-light-panel dark:hover:bg-studio-elevated text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark transition-colors duration-150"
          title="Clear logs"
          aria-label="Clear logs"
        >
          <Trash2 class="w-4 h-4" strokeWidth={1.5} />
        </button>
        <button
          type="button"
          onclick={() => (studio.logsDrawerOpen = false)}
          class="h-7 w-7 rounded-md flex items-center justify-center hover:bg-studio-light-panel dark:hover:bg-studio-elevated text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
          title="Close drawer"
          aria-label="Close logs drawer"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>
    </div>

    <!-- Log Feed -->
    <div dir="ltr" class="flex-1 overflow-y-auto p-3 font-mono text-xs tabular-nums space-y-1">
      {#if filteredLogs.length === 0}
        <div class="py-6 text-center text-ink-light-muted dark:text-ink-muted">No log entries</div>
      {:else}
        {#each filteredLogs as entry (entry.id)}
          <div class="flex items-start gap-2 px-2 py-1 rounded hover:bg-studio-light-panel dark:hover:bg-studio-panel">
            <span class="text-ink-light-muted dark:text-ink-muted shrink-0">{entry.timestamp}</span>
            <span class="w-16 shrink-0 font-medium {levelColor(entry.level)}">
              {entry.level}
            </span>
            <span class="text-ink-light-secondary dark:text-ink-secondary shrink-0">[{entry.source}]</span>
            <span class="text-ink-light dark:text-ink break-words min-w-0">{entry.message}</span>
          </div>
        {/each}
      {/if}
    </div>
  </section>
{/if}
