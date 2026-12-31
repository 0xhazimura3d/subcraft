<script lang="ts">
  import {
    AudioWaveform,
    CheckCircle2,
    Download,
    ExternalLink,
    FileAudio,
    FolderOpen,
    Loader2,
    RotateCcw,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { pickMediaFiles, revealInFileManager } from '../../lib/tauri';
  import type { EnhanceParams, EnhanceStyle } from '../../lib/types';
  import RangeSlider from '../ui/RangeSlider.svelte';

  interface DspPreset {
    id: string;
    en: string;
    ar: string;
    params: EnhanceParams;
  }

  const presets: DspPreset[] = [
    {
      id: 'speech',
      en: 'Clean speech',
      ar: 'كلام نقي',
      params: {
        hpfHz: 80,
        denoiseStrength: 0.55,
        targetLufs: -16,
        compressor: true,
        adaptiveEq: false,
        style: 'balanced',
      },
    },
    {
      id: 'podcast',
      en: 'Podcast studio',
      ar: 'بودكاست',
      params: {
        hpfHz: 85,
        denoiseStrength: 0.45,
        targetLufs: -16,
        compressor: true,
        adaptiveEq: true,
        style: 'balanced',
      },
    },
    {
      id: 'noisy',
      en: 'Noisy room',
      ar: 'ضوضاء عالية',
      params: {
        hpfHz: 100,
        denoiseStrength: 0.85,
        targetLufs: -16,
        compressor: true,
        adaptiveEq: true,
        style: 'crisp',
      },
    },
    {
      id: 'warm',
      en: 'Warm voice',
      ar: 'صوت دافئ',
      params: {
        hpfHz: 70,
        denoiseStrength: 0.35,
        targetLufs: -16,
        compressor: true,
        adaptiveEq: true,
        style: 'warm',
      },
    },
  ];

  const styles: Array<{ id: EnhanceStyle; en: string; ar: string }> = [
    { id: 'warm', en: 'Warm', ar: 'دافئ' },
    { id: 'balanced', en: 'Balanced', ar: 'متوازن' },
    { id: 'crisp', en: 'Crisp', ar: 'واضح' },
  ];

  function isPresetActive(p: DspPreset): boolean {
    const cur = studio.enhanceParams;
    return (
      Math.round(cur.hpfHz) === Math.round(p.params.hpfHz) &&
      Math.round(cur.denoiseStrength * 100) === Math.round(p.params.denoiseStrength * 100) &&
      Math.abs(cur.targetLufs - p.params.targetLufs) < 0.05 &&
      cur.compressor === p.params.compressor &&
      cur.adaptiveEq === p.params.adaptiveEq &&
      (!cur.adaptiveEq || cur.style === p.params.style)
    );
  }

  function basenameOf(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function fmtDb(val: number): string {
    return `${val > 0 ? '+' : ''}${val.toFixed(1)} dB`;
  }

  async function pickAndExportOtherFile() {
    const picked = await pickMediaFiles(false);
    if (picked.length > 0) {
      await studio.exportEnhancedAudioFile(picked[0]);
    }
  }
</script>

{#if studio.showAudioEnhanceModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60">
    <div
      use:clickOutside={() => {
        if (!studio.isExportingEnhancedAudio) studio.showAudioEnhanceModal = false;
      }}
      class="studio-modal rounded-2xl max-w-xl w-full overflow-hidden flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-support/12 dark:bg-support-dark/12 border border-support/25 dark:border-support-dark/25 text-support dark:text-support-dark flex items-center justify-center shrink-0">
            <AudioWaveform class="w-4 h-4" strokeWidth={1.5} />
          </div>
          <div class="min-w-0">
            <h2 class="font-medium text-sm text-ink-light dark:text-ink truncate">
              {studio.isEnglish ? 'Audio enhancement (DSP)' : 'تحسين الصوت (DSP)'}
            </h2>
            <p class="text-xs text-ink-light-muted dark:text-ink-muted truncate">
              {studio.isEnglish
                ? 'High-pass, adaptive EQ, spectral denoise, compressor, and LUFS loudness'
                : 'ترشيح ترددات، معادل تكيّفي، تنقية ضوضاء، ضغط ديناميكي وموازنة LUFS'}
            </p>
          </div>
        </div>
        <button
          type="button"
          disabled={studio.isExportingEnhancedAudio}
          onclick={() => (studio.showAudioEnhanceModal = false)}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated disabled:opacity-40 transition-colors duration-150"
          aria-label="Close audio enhancement"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <!-- Body -->
      <div class="p-5 space-y-5 max-h-[72vh] overflow-y-auto text-[13px]">
        <!-- Pre-Transcription Toggle Card -->
        <label class="flex items-start justify-between gap-3 p-4 rounded-xl border transition-colors duration-150 cursor-pointer {studio.enhanceBeforeTranscribe
          ? 'border-support/45 dark:border-support-dark/45 bg-support/10 dark:bg-support-dark/10'
          : 'bg-studio-light-bg dark:bg-studio-bg border-studio-light-border dark:border-studio-border hover:border-studio-light-border-strong dark:hover:border-studio-border-strong'}">
          <div class="flex items-start gap-3">
            <input
              type="checkbox"
              checked={studio.enhanceBeforeTranscribe}
              onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
              class="mt-1 rounded"
            />
            <div class="space-y-0.5">
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish
                  ? 'Apply automatically before Whisper transcription and batch queue'
                  : 'تطبيق التحسين تلقائياً قبل التفريغ وقائمة الدفعة'}
              </div>
              <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                {studio.isEnglish
                  ? 'Runs in memory on decoded audio without modifying the source file'
                  : 'يعمل في الذاكرة على الصوت قبل التفريغ دون تعديل الملف الأصلي'}
              </div>
            </div>
          </div>
          <span
            class="shrink-0 font-mono text-xs font-medium {studio.enhanceBeforeTranscribe
              ? 'text-support dark:text-support-dark'
              : 'text-ink-light-muted dark:text-ink-muted'}"
          >
            {studio.enhanceBeforeTranscribe
              ? studio.isEnglish
                ? 'ON'
                : 'مفعّل'
              : studio.isEnglish
                ? 'OFF'
                : 'متوقف'}
          </span>
        </label>

        <!-- Quick Presets -->
        <div class="space-y-2">
          <span class="block text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
            {studio.isEnglish ? 'Presets' : 'إعدادات جاهزة'}
          </span>
          <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
            {#each presets as p (p.id)}
              <button
                type="button"
                onclick={() => studio.updateEnhanceParams({ ...p.params })}
                class="h-8 px-3 rounded-lg text-xs font-medium border transition-colors duration-150 {isPresetActive(p)
                  ? 'studio-active-surface border-brand-600/50 dark:border-brand-500/50 text-ink-light dark:text-ink'
                  : 'bg-studio-light-bg dark:bg-studio-bg border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
              >
                {studio.isEnglish ? p.en : p.ar}
              </button>
            {/each}
          </div>
        </div>

        <!-- DSP Sliders -->
        <div class="rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-4 space-y-4">
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <label for="dsp-hpf" class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'High-pass filter' : 'مرشح الترددات المنخفضة'}
              </label>
              <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                {Math.round(studio.enhanceParams.hpfHz)} Hz
              </bdi>
            </div>
            <RangeSlider
              id="dsp-hpf"
              min={20}
              max={200}
              step={5}
              value={studio.enhanceParams.hpfHz}
              oninput={(v) => studio.updateEnhanceParams({ hpfHz: v })}
            />
            <p class="text-xs text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish
                ? 'Cuts rumble, wind, and desk thumps (60–110 Hz typical for speech)'
                : 'يزيل طنين المكيف والاهتزازات المنخفضة (60–110 Hz عادةً للصوت البشري)'}
            </p>
          </div>

          <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
            <div class="flex items-center justify-between">
              <label for="dsp-denoise" class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Spectral noise reduction' : 'تنقية الضوضاء الطيفية'}
              </label>
              <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                {Math.round(studio.enhanceParams.denoiseStrength * 100)}%
              </bdi>
            </div>
            <RangeSlider
              id="dsp-denoise"
              min={0}
              max={1}
              step={0.05}
              value={studio.enhanceParams.denoiseStrength}
              oninput={(v) => studio.updateEnhanceParams({ denoiseStrength: v })}
            />
            <p class="text-xs text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish
                ? 'Reduces steady room hiss and fan hum (0% disables)'
                : 'يقلل الضوضاء المستمرة كالمروحة وهسهسة الغرفة (0% للتعطيل)'}
            </p>
          </div>

          <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
            <div class="flex items-center justify-between">
              <label for="dsp-lufs" class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Target loudness' : 'مستوى الصوت المستهدف'}
              </label>
              <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                {studio.enhanceParams.targetLufs.toFixed(1)} LUFS
              </bdi>
            </div>
            <RangeSlider
              id="dsp-lufs"
              min={-24}
              max={-12}
              step={0.5}
              value={studio.enhanceParams.targetLufs}
              oninput={(v) => studio.updateEnhanceParams({ targetLufs: v })}
            />
            <p class="text-xs text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish
                ? 'Podcast and YouTube standard is -16 LUFS with a -1 dBFS peak limiter'
                : 'المعيار الموصى به للبودكاست ويوتيوب هو -16 LUFS مع محدّد قمم -1 dBFS'}
            </p>
          </div>
        </div>

        <!-- Compressor & Adaptive EQ Toggles -->
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <label class="flex items-start gap-3 p-3 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.enhanceParams.compressor}
              onchange={(e) => studio.updateEnhanceParams({ compressor: e.currentTarget.checked })}
              class="mt-1 rounded"
            />
            <div class="space-y-0.5">
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Voice compressor' : 'ضاغط الصوت'}
              </div>
              <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                {studio.isEnglish
                  ? 'Evens quiet and loud speech passages (2.5:1)'
                  : 'يوازن المقاطع الهادئة والمرتفعة'}
              </div>
            </div>
          </label>

          <label class="flex items-start gap-3 p-3 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.enhanceParams.adaptiveEq}
              onchange={(e) => studio.updateEnhanceParams({ adaptiveEq: e.currentTarget.checked })}
              class="mt-1 rounded"
            />
            <div class="space-y-0.5">
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Adaptive 7-band EQ' : 'معادل تكيّفي (7 نطاقات)'}
              </div>
              <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                {studio.isEnglish
                  ? 'Cuts 250 Hz mud and lifts vocal clarity'
                  : 'يخفف الكتمان ويعزز وضوح الصوت'}
              </div>
            </div>
          </label>
        </div>

        <!-- Adaptive EQ Tonal Style -->
        {#if studio.enhanceParams.adaptiveEq}
          <div class="space-y-2">
            <span class="block text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Tonal target' : 'الطابع الصوتي'}
            </span>
            <div class="grid grid-cols-3 gap-1 p-1 rounded-xl bg-studio-light-panel dark:bg-studio-bg border border-studio-light-border dark:border-studio-border">
              {#each styles as s (s.id)}
                <button
                  type="button"
                  onclick={() => studio.updateEnhanceParams({ style: s.id })}
                  class="h-8 rounded-lg text-xs font-medium transition-colors duration-150 {studio.enhanceParams.style === s.id
                    ? 'studio-active-surface text-ink-light dark:text-ink'
                    : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
                >
                  {studio.isEnglish ? s.en : s.ar}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <!-- Standalone Enhanced WAV Export -->
        <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-4 space-y-3">
          <div class="min-w-0 space-y-0.5">
            <div class="font-medium text-ink-light dark:text-ink flex items-center gap-2">
              <FileAudio class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Enhanced WAV export' : 'تصدير ملف صوتي محسّن (WAV)'}</span>
            </div>
            <p class="text-xs text-ink-light-muted dark:text-ink-muted truncate">
              {#if studio.mediaPath}
                {studio.isEnglish ? 'Active media:' : 'الملف الحالي:'}
                <bdi class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                  {studio.probedInfo?.filename || basenameOf(studio.mediaPath)}
                </bdi>
              {:else}
                {studio.isEnglish
                  ? 'No active media loaded — choose any audio or video file to enhance'
                  : 'لا يوجد ملف مفتوح حالياً — اختر أي ملف صوت أو فيديو لتحسينه'}
              {/if}
            </p>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              disabled={studio.isExportingEnhancedAudio}
              onclick={() => void studio.exportEnhancedAudioFile()}
              class="btn-primary flex-1 h-9 px-4 rounded-lg font-medium text-[13px] disabled:opacity-50 flex items-center justify-center gap-2"
            >
              {#if studio.isExportingEnhancedAudio}
                <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Processing WAV' : 'جاري المعالجة والحفظ'}</span>
              {:else}
                <Download class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                <span>
                  {studio.mediaPath
                    ? studio.isEnglish
                      ? 'Export enhanced WAV'
                      : 'تصدير الصوت المحسّن (WAV)'
                    : studio.isEnglish
                      ? 'Pick file and export WAV'
                      : 'اختيار ملف وتصدير WAV'}
                </span>
              {/if}
            </button>

            {#if studio.mediaPath}
              <button
                type="button"
                disabled={studio.isExportingEnhancedAudio}
                onclick={() => void pickAndExportOtherFile()}
                class="btn-secondary h-9 px-3 rounded-lg font-medium text-xs disabled:opacity-40 flex items-center gap-2 shrink-0"
              >
                <FolderOpen class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Other file' : 'ملف آخر'}</span>
              </button>
            {/if}
          </div>

          {#if studio.enhanceExportError}
            <div class="rounded-lg bg-err/10 dark:bg-err-dark/12 border border-err/30 dark:border-err-dark/30 px-3 py-2 text-xs text-err dark:text-err-dark break-words">
              {studio.enhanceExportError}
            </div>
          {/if}

          {#if studio.lastEnhanceResult}
            {@const r = studio.lastEnhanceResult}
            <div class="rounded-xl bg-studio-light-chrome dark:bg-studio-panel border border-studio-light-border-strong dark:border-studio-border-strong p-3 space-y-3">
              <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-2 min-w-0">
                  <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark shrink-0" strokeWidth={1.5} />
                  <span class="font-medium text-ink-light dark:text-ink truncate" title={r.outputPath}>
                    <bdi>{basenameOf(r.outputPath)}</bdi>
                  </span>
                </div>
                <bdi dir="ltr" class="font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted shrink-0">
                  {r.elapsedMs} ms
                </bdi>
              </div>

              <div dir="ltr" class="grid grid-cols-3 gap-2 text-xs font-mono tabular-nums">
                <div class="rounded-lg bg-studio-light-bg dark:bg-studio-bg px-3 py-2 border border-studio-light-border dark:border-studio-border">
                  <div class="text-xs font-sans text-ink-light-muted dark:text-ink-muted">Loudness</div>
                  <div class="font-medium text-brand-700 dark:text-brand-400 mt-0.5">
                    {r.inputLufs.toFixed(1)} → {r.outputLufs.toFixed(1)}
                  </div>
                </div>
                <div class="rounded-lg bg-studio-light-bg dark:bg-studio-bg px-3 py-2 border border-studio-light-border dark:border-studio-border">
                  <div class="text-xs font-sans text-ink-light-muted dark:text-ink-muted">Peak</div>
                  <div class="font-medium text-ink-light dark:text-ink mt-0.5">
                    {r.peakDb.toFixed(1)} dBFS
                  </div>
                </div>
                <div class="rounded-lg bg-studio-light-bg dark:bg-studio-bg px-3 py-2 border border-studio-light-border dark:border-studio-border">
                  <div class="text-xs font-sans text-ink-light-muted dark:text-ink-muted">Format</div>
                  <div class="font-medium text-ink-light dark:text-ink mt-0.5">
                    {(r.sampleRate / 1000).toFixed(1)}k · {r.channels}ch · {formatPlayerTime(r.durationSecs)}
                  </div>
                </div>
              </div>

              {#if r.adaptiveEqPlan}
                {@const eq = r.adaptiveEqPlan}
                <div dir="ltr" class="flex flex-wrap gap-2 text-xs font-mono tabular-nums text-ink-light-secondary dark:text-ink-secondary">
                  <span class="studio-kbd">HPF {Math.round(eq.hpfHz)} Hz</span>
                  {#if eq.lowCutDb < -0.2}
                    <span class="studio-kbd">Low {fmtDb(eq.lowCutDb)}</span>
                  {/if}
                  {#if eq.mudCutDb < -0.2}
                    <span class="studio-kbd">Mud {fmtDb(eq.mudCutDb)}</span>
                  {/if}
                  {#if eq.upperMidBoostDb > 0.2}
                    <span class="studio-kbd">Mid {fmtDb(eq.upperMidBoostDb)}</span>
                  {/if}
                  {#if eq.presenceBoostDb > 0.2}
                    <span class="studio-kbd">Pres {fmtDb(eq.presenceBoostDb)}</span>
                  {/if}
                  {#if eq.airBoostDb > 0.2}
                    <span class="studio-kbd">Air {fmtDb(eq.airBoostDb)}</span>
                  {/if}
                </div>
              {/if}

              <div class="flex items-center gap-2">
                <button
                  type="button"
                  onclick={() => void revealInFileManager(r.outputPath)}
                  class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5"
                >
                  <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}</span>
                </button>
                <button
                  type="button"
                  onclick={() => {
                    studio.showAudioEnhanceModal = false;
                    void studio.openMediaPath(r.outputPath);
                  }}
                  class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5"
                >
                  <FileAudio class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Open in studio' : 'فتح في الاستوديو'}</span>
                </button>
              </div>
            </div>
          {/if}
        </div>
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg flex items-center justify-between text-[13px]">
        <button
          type="button"
          onclick={() => studio.resetEnhanceParams()}
          class="h-8 px-3 rounded-lg font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 transition-colors duration-150"
        >
          <RotateCcw class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Reset defaults' : 'استعادة الافتراضي'}</span>
        </button>
        <button
          type="button"
          disabled={studio.isExportingEnhancedAudio}
          onclick={() => (studio.showAudioEnhanceModal = false)}
          class="btn-primary h-8 px-4 rounded-lg font-medium disabled:opacity-40"
        >
          {studio.isEnglish ? 'Done' : 'تم'}
        </button>
      </div>
    </div>
  </div>
{/if}
