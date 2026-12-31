<script lang="ts">
  import {
    CheckCircle2,
    Cpu,
    Download,
    ExternalLink,
    HardDrive,
    Loader2,
    Shield,
    Trash2,
    X,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatBytes } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';

  let showF16 = $state(false);

  const visibleModels = $derived.by(() => {
    const all = studio.modelsCatalog?.models ?? [];
    if (showF16) return all;
    return all.filter((m) => m.quantized);
  });

  function formatSpeed(bps: number): string {
    if (!bps || bps <= 0) return '';
    return `${formatBytes(bps)}/s`;
  }

  function formatEta(secs: number | null): string {
    if (secs === null || !Number.isFinite(secs) || secs <= 0) return '';
    if (secs < 60) return `${Math.ceil(secs)}s`;
    return `${Math.floor(secs / 60)}m ${Math.ceil(secs % 60)}s`;
  }
</script>

{#if studio.showModelManager}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60">
    <div
      use:clickOutside={() => (studio.showModelManager = false)}
      class="studio-modal w-full max-w-3xl max-h-[84vh] rounded-2xl flex flex-col overflow-hidden"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-3">
          <div class="w-8 h-8 rounded-lg bg-brand-500/12 border border-brand-500/25 text-brand-600 dark:text-brand-400 flex items-center justify-center shrink-0">
            <Cpu class="w-4 h-4" strokeWidth={1.5} />
          </div>
          <div>
            <h2 class="text-sm font-medium text-ink-light dark:text-ink">
              {studio.isEnglish ? 'Whisper GGML models' : 'نماذج Whisper المحلية (GGML)'}
            </h2>
            <p class="text-xs text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish
                ? 'Quantized Q5 models cut RAM usage by roughly 65%'
                : 'نماذج Q5 المضغوطة تقلل استهلاك الذاكرة بنحو 65%'}
            </p>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = false)}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
          aria-label="Close"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <!-- Filter & Directory Bar -->
      <div class="px-5 py-3 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg flex flex-wrap items-center justify-between gap-2 text-xs">
        <div class="inline-flex rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-panel dark:bg-studio-panel p-0.5">
          <button
            type="button"
            onclick={() => (showF16 = false)}
            class="h-7 px-3 rounded-md font-medium transition-colors duration-150 {!showF16
              ? 'studio-active-surface text-ink-light dark:text-ink'
              : 'text-ink-light-secondary dark:text-ink-secondary'}"
          >
            {studio.isEnglish ? 'Quantized Q5' : 'مضغوط Q5'}
          </button>
          <button
            type="button"
            onclick={() => (showF16 = true)}
            class="h-7 px-3 rounded-md font-medium transition-colors duration-150 {showF16
              ? 'studio-active-surface text-ink-light dark:text-ink'
              : 'text-ink-light-secondary dark:text-ink-secondary'}"
          >
            {studio.isEnglish ? 'All (incl. F16)' : 'الكل (شامل F16)'}
          </button>
        </div>

        <div class="flex items-center gap-2">
          {#if studio.telemetry.loaded_model_id}
            <button
              type="button"
              onclick={() => void studio.unloadModelFromRam()}
              class="btn-secondary h-8 px-3 rounded-lg font-medium flex items-center gap-1.5"
            >
              <Zap class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Unload RAM' : 'تفريغ الذاكرة'}</span>
            </button>
          {/if}
          {#if studio.modelsCatalog?.modelsDir}
            <button
              type="button"
              onclick={() => studio.modelsCatalog && void revealInFileManager(studio.modelsCatalog.modelsDir)}
              class="btn-secondary h-8 px-3 rounded-lg font-medium flex items-center gap-1.5"
            >
              <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Models folder' : 'مجلد النماذج'}</span>
            </button>
          {/if}
        </div>
      </div>

      <!-- Models List -->
      <div class="flex-1 overflow-y-auto p-5 space-y-3">
        <!-- Native Silero VAD Card -->
        {#if studio.modelsCatalog?.vadModel}
          {@const vad = studio.modelsCatalog.vadModel}
          {@const dl = studio.downloadProgress[vad.id]}
          <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-4 flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <div class="flex items-center gap-3 min-w-0">
                <div class="w-8 h-8 rounded-lg bg-studio-light-panel dark:bg-studio-elevated border border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary flex items-center justify-center shrink-0">
                  <Shield class="w-4 h-4" strokeWidth={1.5} />
                </div>
                <div class="min-w-0">
                  <div class="text-[13px] font-medium text-ink-light dark:text-ink">
                    {studio.isEnglish ? vad.nameEn : vad.nameAr}
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                    {studio.isEnglish
                      ? 'Optional 1.8 MB silence filter to prevent Whisper hallucinations'
                      : 'مرشح صمت اختياري بحجم 1.8 MB لمنع هلوسة Whisper'}
                  </div>
                </div>
              </div>

              <div class="flex items-center gap-2 shrink-0">
                {#if vad.downloaded}
                  <span class="font-mono text-xs tabular-nums text-ok dark:text-ok-dark flex items-center gap-1.5">
                    <CheckCircle2 class="w-4 h-4" strokeWidth={1.5} />
                    <bdi dir="ltr">{formatBytes(vad.sizeBytes)}</bdi>
                  </span>
                  <button
                    type="button"
                    onclick={() => void studio.deleteModel(vad.id)}
                    class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
                    aria-label="Delete VAD"
                  >
                    <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                  </button>
                {:else if dl}
                  {@const isCancelling = Boolean(studio.cancellingModels[vad.id])}
                  <button
                    type="button"
                    disabled={isCancelling}
                    onclick={() => void studio.cancelModelDownload(vad.id)}
                    class="h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5 transition-colors duration-150 {isCancelling
                      ? 'bg-warn/12 text-warn dark:text-warn-dark cursor-wait'
                      : 'bg-err/10 dark:bg-err-dark/15 hover:bg-err dark:hover:bg-err-dark text-err dark:text-err-dark hover:text-white'}"
                  >
                    {#if isCancelling}
                      <Loader2 class="w-4 h-4 animate-spin" strokeWidth={1.5} />
                      <span>{studio.isEnglish ? 'Stopping' : 'إيقاف'}</span>
                    {:else}
                      <span>{studio.isEnglish ? 'Cancel' : 'إلغاء'}</span>
                    {/if}
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.downloadModel(vad.id)}
                    class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2"
                  >
                    <Download class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                    <bdi dir="ltr" class="font-mono tabular-nums">2 MB</bdi>
                  </button>
                {/if}
              </div>
            </div>
            {#if dl}
              <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-panel">
                <div
                  class="studio-progress-fill bg-brand-500"
                  style="transform: scaleX({Math.max(0.02, Math.min(1, dl.percent / 100))})"
                ></div>
              </div>
            {/if}
          </div>
        {/if}

        <!-- Whisper Models -->
        {#each visibleModels as m (m.id)}
          {@const dl = studio.downloadProgress[m.id]}
          <div class="rounded-xl border p-4 flex flex-col gap-3 transition-colors duration-150 {studio.modelId === m.id
            ? 'border-brand-600/50 dark:border-brand-500/50 bg-brand-500/8'
            : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg'}">
            <div class="flex items-center justify-between gap-3">
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2 flex-wrap">
                  <span class="text-[13px] font-medium text-ink-light dark:text-ink">
                    {studio.isEnglish ? m.nameEn : m.nameAr}
                  </span>
                  {#if m.recommended}
                    <span class="text-xs font-medium text-brand-700 dark:text-brand-400">
                      {studio.isEnglish ? 'Recommended' : 'موصى به'}
                    </span>
                  {/if}
                  {#if m.loadedInRam}
                    <span class="text-xs font-medium text-ok dark:text-ok-dark">
                      {studio.isEnglish ? 'Loaded' : 'محمّل'}
                    </span>
                  {/if}
                </div>
                <div dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted flex items-center gap-3 mt-1">
                  <span class="flex items-center gap-1.5">
                    <HardDrive class="w-4 h-4" strokeWidth={1.5} />
                    {m.downloaded ? formatBytes(m.sizeBytes) : `${m.estimatedMb} MB`}
                  </span>
                  <span>· RAM {m.ramEstimate}</span>
                  <span>· {m.speedLabel}</span>
                </div>
              </div>

              <div class="flex items-center gap-2 shrink-0">
                {#if m.downloaded}
                  <button
                    type="button"
                    onclick={() => {
                      studio.modelId = m.id;
                      studio.persistConfig();
                    }}
                    class="h-8 px-3 rounded-lg text-xs font-medium {studio.modelId === m.id
                      ? 'btn-primary'
                      : 'btn-secondary'}"
                  >
                    {studio.modelId === m.id
                      ? studio.isEnglish
                        ? 'Active'
                        : 'نشط'
                      : studio.isEnglish
                        ? 'Use'
                        : 'اختيار'}
                  </button>
                  <button
                    type="button"
                    onclick={() => void studio.deleteModel(m.id)}
                    class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
                    title={studio.isEnglish ? 'Delete from disk' : 'حذف من القرص'}
                    aria-label="Delete model"
                  >
                    <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                  </button>
                {:else if dl}
                  {@const isCancelling = Boolean(studio.cancellingModels[m.id])}
                  <button
                    type="button"
                    disabled={isCancelling}
                    onclick={() => void studio.cancelModelDownload(m.id)}
                    class="h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5 transition-colors duration-150 {isCancelling
                      ? 'bg-warn/12 text-warn dark:text-warn-dark cursor-wait'
                      : 'bg-err/10 dark:bg-err-dark/15 hover:bg-err dark:hover:bg-err-dark text-err dark:text-err-dark hover:text-white'}"
                  >
                    {#if isCancelling}
                      <Loader2 class="w-4 h-4 animate-spin" strokeWidth={1.5} />
                      <span>{studio.isEnglish ? 'Stopping' : 'إيقاف'}</span>
                    {:else}
                      <span>{studio.isEnglish ? 'Cancel' : 'إيقاف'}</span>
                    {/if}
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.downloadModel(m.id)}
                    class="btn-primary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5"
                  >
                    <Download class="w-4 h-4" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Download' : 'تحميل'}</span>
                  </button>
                {/if}
              </div>
            </div>

            {#if dl}
              <div class="space-y-1">
                <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-elevated">
                  <div
                    class="studio-progress-fill bg-brand-500"
                    style="transform: scaleX({Math.max(0.02, Math.min(1, dl.percent / 100))})"
                  ></div>
                </div>
                <div dir="ltr" class="flex items-center justify-between text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                  <span>{formatBytes(dl.downloadedBytes)} / {formatBytes(dl.totalBytes)} ({dl.percent.toFixed(1)}%)</span>
                  <span>
                    {formatSpeed(dl.speedBps)}
                    {#if formatEta(dl.etaSecs)} · ETA {formatEta(dl.etaSecs)}{/if}
                  </span>
                </div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}
