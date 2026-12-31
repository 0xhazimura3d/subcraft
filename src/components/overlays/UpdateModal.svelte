<script lang="ts">
  import {
    AlertTriangle,
    ArrowRight,
    ArrowUpCircle,
    CheckCircle2,
    Download,
    ExternalLink,
    Loader2,
    RefreshCw,
    RotateCw,
    ShieldCheck,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';
  import { formatReleaseDate, formatUpdateBytes } from '../../lib/updater';

  const releaseDateLabel = $derived.by(() =>
    formatReleaseDate(studio.availableUpdate?.date ?? null, studio.isEnglish)
  );

  const isWorkActive = $derived(studio.isTranscribing || studio.batchRunning);
</script>

{#if studio.showUpdateModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60">
    <div
      use:clickOutside={() => studio.closeUpdateModal()}
      class="studio-modal rounded-2xl max-w-lg w-full overflow-hidden flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-brand-500/12 border border-brand-500/25 text-brand-600 dark:text-brand-400 flex items-center justify-center shrink-0">
            <ArrowUpCircle class="w-4 h-4" strokeWidth={1.5} />
          </div>
          <div class="min-w-0">
            <h2 class="font-medium text-sm text-ink-light dark:text-ink truncate">
              {#if studio.updatePhase === 'ready-to-restart'}
                {studio.isEnglish ? 'Update installed' : 'تم تثبيت التحديث'}
              {:else if studio.availableUpdate}
                {studio.isEnglish ? 'New version available' : 'يتوفر إصدار جديد'}
              {:else}
                {studio.isEnglish ? 'Software update' : 'تحديث التطبيق'}
              {/if}
            </h2>
            <p class="text-xs text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish
                ? 'Signed official SubCraft release'
                : 'إصدار رسمي موقّع رقمياً من ساب كرافت'}
            </p>
          </div>
        </div>

        <button
          type="button"
          onclick={() => studio.closeUpdateModal()}
          disabled={studio.isUpdateBusy}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated disabled:opacity-30 transition-colors duration-150"
          aria-label="Close update modal"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <!-- Content -->
      <div class="p-5 space-y-4 text-[13px]">
        {#if studio.availableUpdate}
          <div class="rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-4 flex items-center justify-between gap-3 flex-wrap">
            <div dir="ltr" class="flex items-center gap-2 font-mono text-xs tabular-nums">
              <span class="studio-kbd">v{studio.availableUpdate.currentVersion}</span>
              <ArrowRight class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              <span class="studio-kbd text-ok dark:text-ok-dark">v{studio.availableUpdate.version}</span>
            </div>

            {#if releaseDateLabel}
              <span class="text-xs text-ink-light-muted dark:text-ink-muted">
                {releaseDateLabel}
              </span>
            {/if}
          </div>

          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <span class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Release notes' : 'ما الجديد في هذا الإصدار'}
              </span>
              <button
                type="button"
                onclick={() => void studio.openUpdateReleasePage()}
                class="text-xs font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink flex items-center gap-1 transition-colors duration-150"
              >
                <span>{studio.isEnglish ? 'View on GitHub' : 'عرض على GitHub'}</span>
                <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              </button>
            </div>

            <div
              dir="auto"
              class="max-h-44 overflow-y-auto rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-3 text-ink-light-secondary dark:text-ink-secondary whitespace-pre-wrap leading-[1.7] select-text"
            >
              {studio.availableUpdate.body ??
                (studio.isEnglish
                  ? 'Bug fixes, stability improvements, and performance enhancements'
                  : 'إصلاحات وتحسينات في الأداء والاستقرار')}
            </div>
          </div>
        {:else if studio.updatePhase === 'checking'}
          <div class="py-8 flex flex-col items-center justify-center gap-2 text-ink-light-muted dark:text-ink-muted">
            <Loader2 class="w-4 h-4 animate-spin text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
            <span class="font-medium">
              {studio.isEnglish ? 'Checking for updates' : 'جارٍ التحقق من التحديثات'}
            </span>
          </div>
        {:else if studio.updatePhase === 'up-to-date'}
          <div class="py-6 flex flex-col items-center justify-center gap-2 text-center">
            <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark" strokeWidth={1.5} />
            <div class="font-medium text-ink-light dark:text-ink">
              {studio.isEnglish ? 'SubCraft' : 'ساب كرافت'}
              <bdi dir="ltr" class="font-mono">v{studio.appVersion}</bdi>
              {studio.isEnglish ? 'is up to date' : 'على أحدث إصدار'}
            </div>
          </div>
        {/if}

        {#if isWorkActive && studio.availableUpdate && !studio.isUpdateBusy}
          <div class="rounded-xl bg-warn/10 dark:bg-warn-dark/10 border border-warn/35 dark:border-warn-dark/35 p-3 flex items-start gap-2 text-warn dark:text-warn-dark">
            <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.5} />
            <div class="leading-[1.6] text-xs">
              {studio.isEnglish
                ? 'A transcription or batch job is currently running. Let it finish before installing.'
                : 'يوجد تفريغ أو قائمة دفعة قيد التشغيل حالياً. يرجى انتظار انتهائها قبل التثبيت.'}
            </div>
          </div>
        {/if}

        {#if studio.updatePhase === 'downloading'}
          <div class="rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-4 space-y-2">
            <div class="flex items-center justify-between font-medium text-ink-light dark:text-ink">
              <span class="flex items-center gap-2">
                <Loader2 class="w-4 h-4 animate-spin text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
                {studio.isEnglish ? 'Downloading update' : 'جارٍ تنزيل التحديث'}
              </span>
              <bdi dir="ltr" class="font-mono text-xs tabular-nums text-brand-700 dark:text-brand-400">
                {#if studio.updateProgress.percent !== null}
                  {studio.updateProgress.percent}%
                {:else}
                  {formatUpdateBytes(studio.updateProgress.downloadedBytes)}
                {/if}
              </bdi>
            </div>
            <div class="studio-progress h-1.5 bg-studio-light-panel dark:bg-studio-elevated">
              <div
                class="studio-progress-fill bg-brand-500"
                style="transform: scaleX({Math.max(0.04, Math.min(1, (studio.updateProgress.percent ?? 35) / 100))})"
              ></div>
            </div>
            <div dir="ltr" class="flex items-center justify-between text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
              <span>{formatUpdateBytes(studio.updateProgress.downloadedBytes)}</span>
              <span>
                {studio.updateProgress.totalBytes
                  ? formatUpdateBytes(studio.updateProgress.totalBytes)
                  : '—'}
              </span>
            </div>
          </div>
        {:else if studio.updatePhase === 'installing'}
          <div class="rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-4 flex items-start gap-3">
            <Loader2 class="w-4 h-4 animate-spin text-brand-600 dark:text-brand-400 shrink-0 mt-0.5" strokeWidth={1.5} />
            <div class="space-y-1">
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish
                  ? 'Verifying signature and installing'
                  : 'التحقق من التوقيع وتثبيت التحديث'}
              </div>
              <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                {studio.isEnglish
                  ? 'Your projects are saved automatically. SubCraft will restart once installation completes.'
                  : 'تم حفظ مشاريعك تلقائياً. سيعاد تشغيل التطبيق فور اكتمال التثبيت.'}
              </div>
            </div>
          </div>
        {:else if studio.updatePhase === 'ready-to-restart'}
          <div class="rounded-xl bg-ok/10 dark:bg-ok-dark/12 border border-ok/30 dark:border-ok-dark/30 p-4 flex items-start gap-3 text-ok dark:text-ok-dark">
            <CheckCircle2 class="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.5} />
            <div class="space-y-1">
              <div class="font-medium">
                {studio.isEnglish ? 'Update installed' : 'تم تثبيت التحديث'}
              </div>
              <div class="text-xs opacity-90">
                {studio.updateError ??
                  (studio.isEnglish
                    ? 'Restart SubCraft to switch to the new version'
                    : 'أعد تشغيل ساب كرافت للانتقال إلى النسخة الجديدة')}
              </div>
            </div>
          </div>
        {:else if studio.updatePhase === 'error' && studio.updateError}
          <div class="rounded-xl bg-err/10 dark:bg-err-dark/12 border border-err/30 dark:border-err-dark/30 p-4 flex items-start gap-3 text-err dark:text-err-dark">
            <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.5} />
            <div class="space-y-1 min-w-0">
              <div class="font-medium">
                {studio.isEnglish ? 'Update could not be completed' : 'تعذر إكمال التحديث'}
              </div>
              <div class="text-xs break-words leading-[1.6] opacity-90">{studio.updateError}</div>
            </div>
          </div>
        {/if}

        {#if studio.availableUpdate && studio.updatePhase === 'available'}
          <div class="flex items-center gap-2 text-xs text-ink-light-muted dark:text-ink-muted">
            <ShieldCheck class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
            <span>
              {studio.isEnglish
                ? 'Updates are cryptographically verified before installation and leave local projects untouched'
                : 'يتم التحقق من التوقيع الرقمي قبل التثبيت وتبقى مشاريعك ونماذجك المحلية كما هي'}
            </span>
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg flex items-center justify-between gap-2 text-[13px]">
        <button
          type="button"
          onclick={() => studio.closeUpdateModal()}
          disabled={studio.isUpdateBusy}
          class="h-8 px-3 rounded-lg font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated disabled:opacity-40 transition-colors duration-150"
        >
          {studio.isEnglish ? 'Later' : 'لاحقاً'}
        </button>

        <div class="flex items-center gap-2">
          {#if studio.updatePhase === 'error'}
            <button
              type="button"
              onclick={() => void studio.openUpdateReleasePage()}
              class="btn-secondary h-8 px-3 rounded-lg font-medium flex items-center gap-2"
            >
              <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Download manually' : 'تنزيل يدوي'}</span>
            </button>
            <button
              type="button"
              onclick={() =>
                studio.availableUpdate
                  ? void studio.installAvailableUpdate()
                  : void studio.checkForUpdates({ silent: false })}
              class="btn-primary h-8 px-4 rounded-lg font-medium flex items-center gap-2"
            >
              <RefreshCw class="w-4 h-4" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Retry' : 'إعادة المحاولة'}</span>
            </button>
          {:else if studio.updatePhase === 'ready-to-restart'}
            <button
              type="button"
              onclick={() => void studio.restartAfterUpdate()}
              class="btn-primary h-8 px-4 rounded-lg font-medium flex items-center gap-2"
            >
              <RotateCw class="w-4 h-4" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Restart now' : 'إعادة التشغيل الآن'}</span>
            </button>
          {:else if studio.availableUpdate}
            <button
              type="button"
              onclick={() => void studio.installAvailableUpdate()}
              disabled={studio.isUpdateBusy || isWorkActive}
              class="btn-primary h-8 px-4 rounded-lg font-medium disabled:opacity-40 flex items-center gap-2"
            >
              {#if studio.isUpdateBusy}
                <Loader2 class="w-4 h-4 animate-spin" strokeWidth={1.5} />
                <span>
                  {studio.updatePhase === 'installing'
                    ? studio.isEnglish
                      ? 'Installing'
                      : 'جارٍ التثبيت'
                    : studio.isEnglish
                      ? 'Downloading'
                      : 'جارٍ التنزيل'}
                </span>
              {:else}
                <Download class="w-4 h-4" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Update and restart' : 'تحديث وإعادة التشغيل'}</span>
              {/if}
            </button>
          {:else}
            <button
              type="button"
              onclick={() => void studio.checkForUpdates({ silent: false })}
              disabled={studio.updatePhase === 'checking'}
              class="btn-primary h-8 px-4 rounded-lg font-medium disabled:opacity-40 flex items-center gap-2"
            >
              <RefreshCw class="w-4 h-4 {studio.updatePhase === 'checking' ? 'animate-spin' : ''}" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Check again' : 'إعادة التحقق'}</span>
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
