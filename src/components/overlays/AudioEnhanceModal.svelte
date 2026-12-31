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

  interface DspPreset {
    id: string;
    en: string;
    ar: string;
    params: EnhanceParams;
  }

  const presets: DspPreset[] = [
    {
      id: 'speech',
      en: 'Clean Speech',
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
      en: 'Podcast Studio',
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
      en: 'Noisy Room',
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
      en: 'Warm Voice',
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
    { id: 'crisp', en: 'Crisp', ar: 'واضح وحاد' },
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
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-xs">
    <div
      use:clickOutside={() => {
        if (!studio.isExportingEnhancedAudio) studio.showAudioEnhanceModal = false;
      }}
      class="bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong rounded-2xl max-w-xl w-full overflow-hidden shadow-2xl flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-3.5 border-b border-slate-200 dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-2.5 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-emerald-500/12 text-emerald-600 dark:text-emerald-400 flex items-center justify-center shrink-0">
            <AudioWaveform class="w-4 h-4" />
          </div>
          <div class="min-w-0">
            <h2 class="font-bold text-sm text-slate-900 dark:text-white truncate">
              {studio.isEnglish ? 'Audio Enhancement (DSP)' : 'تحسين الصوت (DSP)'}
            </h2>
            <p class="text-[11px] text-slate-400 truncate">
              {studio.isEnglish
                ? 'Offline high-pass, adaptive EQ, spectral denoise, compression & LUFS loudness'
                : 'ترشيح ترددات، موازن تكيّفي، تنقية ضوضاء، ضغط ديناميكي وموازنة LUFS محلياً'}
            </p>
          </div>
        </div>
        <button
          type="button"
          disabled={studio.isExportingEnhancedAudio}
          onclick={() => (studio.showAudioEnhanceModal = false)}
          class="p-1 rounded-lg text-slate-400 hover:text-slate-900 dark:hover:text-white disabled:opacity-40 transition"
          aria-label="Close audio enhancement"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Body -->
      <div class="p-5 space-y-4 max-h-[72vh] overflow-y-auto text-xs">
        <!-- Pre-Transcription Toggle Card -->
        <label class="flex items-start justify-between gap-3 p-3.5 rounded-xl border transition cursor-pointer {studio.enhanceBeforeTranscribe
          ? 'bg-emerald-500/8 border-emerald-500/35'
          : 'bg-slate-50 dark:bg-studio-bg border-slate-200 dark:border-studio-border hover:border-slate-300 dark:hover:border-studio-border-strong'}">
          <div class="flex items-start gap-2.5">
            <input
              type="checkbox"
              checked={studio.enhanceBeforeTranscribe}
              onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
              class="mt-0.5 rounded text-emerald-600 focus:ring-emerald-500"
            />
            <div>
              <div class="font-bold text-slate-800 dark:text-slate-100">
                {studio.isEnglish
                  ? 'Apply automatically before Whisper transcription & batch queue'
                  : 'تطبيق التحسين تلقائياً قبل التفريغ وقائمة الدفعة'}
              </div>
              <div class="text-[11px] text-slate-400 mt-0.5">
                {studio.isEnglish
                  ? 'Runs in memory on decoded audio before speech recognition without modifying your source file.'
                  : 'يعمل في الذاكرة على الصوت قبل التفريغ لتحسين دقة Whisper دون تعديل الملف الأصلي.'}
              </div>
            </div>
          </div>
          <span
            class="shrink-0 px-2 py-0.5 rounded-md font-mono text-[10px] font-bold {studio.enhanceBeforeTranscribe
              ? 'bg-emerald-500/20 text-emerald-600 dark:text-emerald-400'
              : 'bg-slate-200/80 dark:bg-studio-elevated text-slate-500 dark:text-slate-400'}"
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
        <div class="space-y-1.5">
          <span class="block text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
            {studio.isEnglish ? 'Quick Presets' : 'إعدادات جاهزة'}
          </span>
          <div class="grid grid-cols-2 sm:grid-cols-4 gap-1.5">
            {#each presets as p (p.id)}
              <button
                type="button"
                onclick={() => studio.updateEnhanceParams({ ...p.params })}
                class="py-1.5 px-2.5 rounded-lg text-xs font-bold border transition {isPresetActive(p)
                  ? 'bg-brand-600 border-brand-600 text-white shadow-xs'
                  : 'bg-slate-50 dark:bg-studio-bg border-slate-200 dark:border-studio-border text-slate-700 dark:text-slate-200 hover:border-brand-500/50'}"
              >
                {studio.isEnglish ? p.en : p.ar}
              </button>
            {/each}
          </div>
        </div>

        <!-- DSP Sliders -->
        <div class="rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-3.5 space-y-3.5">
          <!-- High-pass Filter -->
          <div>
            <div class="flex items-center justify-between mb-1">
              <label for="dsp-hpf" class="font-bold text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'High-Pass Filter (Rumble Cut)' : 'مرشح الترددات المنخفضة (HPF)'}
              </label>
              <span dir="ltr" class="font-mono font-bold text-brand-500">
                {Math.round(studio.enhanceParams.hpfHz)} Hz
              </span>
            </div>
            <input
              id="dsp-hpf"
              type="range"
              min="20"
              max="200"
              step="5"
              value={studio.enhanceParams.hpfHz}
              oninput={(e) => studio.updateEnhanceParams({ hpfHz: Number(e.currentTarget.value) })}
              class="w-full accent-brand-500 cursor-pointer"
            />
            <p class="text-[11px] text-slate-400 mt-0.5">
              {studio.isEnglish
                ? 'Removes AC hum, wind rumble, and desk thumps (60–110 Hz typical for voice).'
                : 'يزيل طنين المكيف والاهتزازات المنخفضة (عادةً 60–110 Hz للصوت البشري).'}
            </p>
          </div>

          <!-- Spectral Denoise -->
          <div class="pt-2.5 border-t border-slate-200/70 dark:border-studio-border">
            <div class="flex items-center justify-between mb-1">
              <label for="dsp-denoise" class="font-bold text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Spectral Noise Reduction' : 'تنقية الضوضاء الطيفية'}
              </label>
              <span dir="ltr" class="font-mono font-bold text-brand-500">
                {Math.round(studio.enhanceParams.denoiseStrength * 100)}%
              </span>
            </div>
            <input
              id="dsp-denoise"
              type="range"
              min="0"
              max="1"
              step="0.05"
              value={studio.enhanceParams.denoiseStrength}
              oninput={(e) =>
                studio.updateEnhanceParams({ denoiseStrength: Number(e.currentTarget.value) })}
              class="w-full accent-brand-500 cursor-pointer"
            />
            <p class="text-[11px] text-slate-400 mt-0.5">
              {studio.isEnglish
                ? 'Reduces steady background hiss, fan noise, and room hum (0% disables).'
                : 'يقلل الضوضاء المستمرة كالمروحة وهسهسة الغرفة (0% لتعطيله).'}
            </p>
          </div>

          <!-- Target Loudness -->
          <div class="pt-2.5 border-t border-slate-200/70 dark:border-studio-border">
            <div class="flex items-center justify-between mb-1">
              <label for="dsp-lufs" class="font-bold text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Target Loudness (ITU-R BS.1770-4)' : 'مستوى الصوت المستهدف (LUFS)'}
              </label>
              <span dir="ltr" class="font-mono font-bold text-brand-500">
                {studio.enhanceParams.targetLufs.toFixed(1)} LUFS
              </span>
            </div>
            <input
              id="dsp-lufs"
              type="range"
              min="-24"
              max="-12"
              step="0.5"
              value={studio.enhanceParams.targetLufs}
              oninput={(e) =>
                studio.updateEnhanceParams({ targetLufs: Number(e.currentTarget.value) })}
              class="w-full accent-brand-500 cursor-pointer"
            />
            <p class="text-[11px] text-slate-400 mt-0.5">
              {studio.isEnglish
                ? 'Podcast & YouTube speech standard is -16 LUFS with a -1 dBFS peak limiter.'
                : 'المعيار الموصى به للبودكاست ويوتيوب هو -16 LUFS مع محدّد قمم -1 dBFS.'}
            </p>
          </div>
        </div>

        <!-- Compressor & Adaptive EQ Toggles -->
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.enhanceParams.compressor}
              onchange={(e) => studio.updateEnhanceParams({ compressor: e.currentTarget.checked })}
              class="mt-0.5 rounded text-brand-600"
            />
            <div>
              <div class="font-bold text-slate-800 dark:text-slate-100">
                {studio.isEnglish ? 'Voice Compressor' : 'ضاغط الصوت الديناميكي'}
              </div>
              <div class="text-[11px] text-slate-400 mt-0.5">
                {studio.isEnglish
                  ? 'Evens out quiet and loud speech passages (2.5:1).'
                  : 'يوازن المقاطع الهادئة والمرتفعة لصوت متجانس.'}
              </div>
            </div>
          </label>

          <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.enhanceParams.adaptiveEq}
              onchange={(e) => studio.updateEnhanceParams({ adaptiveEq: e.currentTarget.checked })}
              class="mt-0.5 rounded text-brand-600"
            />
            <div>
              <div class="font-bold text-slate-800 dark:text-slate-100">
                {studio.isEnglish ? 'Adaptive 7-Band EQ' : 'معادل تكيّفي (7 نطاقات)'}
              </div>
              <div class="text-[11px] text-slate-400 mt-0.5">
                {studio.isEnglish
                  ? 'Auto-cuts muddiness (250 Hz) and lifts vocal clarity.'
                  : 'يخفف الكتمان تلقائياً ويعزز وضوح ونقاء الصوت.'}
              </div>
            </div>
          </label>
        </div>

        <!-- Adaptive EQ Tonal Style -->
        {#if studio.enhanceParams.adaptiveEq}
          <div class="space-y-1.5">
            <span class="block text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
              {studio.isEnglish ? 'Adaptive EQ Tonal Target' : 'الطابع الصوتي للمعادل التكيّفي'}
            </span>
            <div class="grid grid-cols-3 gap-1 p-1 rounded-xl bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border">
              {#each styles as s (s.id)}
                <button
                  type="button"
                  onclick={() => studio.updateEnhanceParams({ style: s.id })}
                  class="py-1.5 rounded-lg text-xs font-bold transition {studio.enhanceParams.style === s.id
                    ? 'bg-white dark:bg-studio-elevated text-brand-600 dark:text-brand-400 shadow-xs'
                    : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
                >
                  {studio.isEnglish ? s.en : s.ar}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <!-- Standalone Enhanced WAV Export Section -->
        <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-slate-50/80 dark:bg-studio-bg p-3.5 space-y-3">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <div class="font-bold text-slate-800 dark:text-slate-100 flex items-center gap-1.5">
                <FileAudio class="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                <span>
                  {studio.isEnglish ? 'Standalone Enhanced Audio Export' : 'تصدير ملف صوتي محسّن (WAV)'}
                </span>
              </div>
              <p class="text-[11px] text-slate-400 mt-0.5 truncate" dir="auto">
                {#if studio.mediaPath}
                  {studio.isEnglish ? 'Active media:' : 'الملف الحالي:'}
                  <span class="font-semibold text-slate-600 dark:text-slate-300">
                    {studio.probedInfo?.filename || basenameOf(studio.mediaPath)}
                  </span>
                {:else}
                  {studio.isEnglish
                    ? 'No active media loaded — choose any audio or video file to enhance.'
                    : 'لا يوجد ملف مفتوح حالياً — اختر أي ملف صوت أو فيديو لتحسينه.'}
                {/if}
              </p>
            </div>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              disabled={studio.isExportingEnhancedAudio}
              onclick={() => void studio.exportEnhancedAudioFile()}
              class="flex-1 py-2 px-3 rounded-xl font-bold text-xs text-white bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 flex items-center justify-center gap-2 transition"
            >
              {#if studio.isExportingEnhancedAudio}
                <Loader2 class="w-4 h-4 animate-spin shrink-0" />
                <span>{studio.isEnglish ? 'Enhancing & Writing WAV...' : 'جاري المعالجة وحفظ WAV...'}</span>
              {:else}
                <Download class="w-4 h-4 shrink-0" />
                <span>
                  {studio.mediaPath
                    ? studio.isEnglish
                      ? 'Export Enhanced WAV...'
                      : 'تصدير الصوت المحسّن (WAV)...'
                    : studio.isEnglish
                      ? 'Pick File & Export Enhanced WAV...'
                      : 'اختيار ملف وتصدير WAV محسّن...'}
                </span>
              {/if}
            </button>

            {#if studio.mediaPath}
              <button
                type="button"
                disabled={studio.isExportingEnhancedAudio}
                onclick={() => void pickAndExportOtherFile()}
                class="py-2 px-3 rounded-xl font-bold text-xs bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong text-slate-700 dark:text-slate-200 hover:border-brand-500/60 disabled:opacity-40 flex items-center gap-1.5 transition shrink-0"
              >
                <FolderOpen class="w-3.5 h-3.5" />
                <span>{studio.isEnglish ? 'Other File' : 'ملف آخر'}</span>
              </button>
            {/if}
          </div>

          {#if studio.enhanceExportError}
            <div class="rounded-lg bg-red-500/10 border border-red-500/30 px-3 py-2 text-[11px] text-red-500 font-medium break-words">
              {studio.enhanceExportError}
            </div>
          {/if}

          {#if studio.lastEnhanceResult}
            {@const r = studio.lastEnhanceResult}
            <div class="rounded-xl bg-white dark:bg-studio-panel border border-emerald-500/30 p-3 space-y-2">
              <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-1.5 min-w-0">
                  <CheckCircle2 class="w-4 h-4 text-emerald-500 shrink-0" />
                  <span class="font-bold text-slate-800 dark:text-slate-100 truncate" dir="auto" title={r.outputPath}>
                    {basenameOf(r.outputPath)}
                  </span>
                </div>
                <span dir="ltr" class="font-mono text-[10px] text-slate-400 shrink-0">
                  {r.elapsedMs} ms
                </span>
              </div>

              <div dir="ltr" class="grid grid-cols-3 gap-1.5 text-[11px] font-mono">
                <div class="rounded-lg bg-slate-50 dark:bg-studio-bg px-2 py-1.5 border border-slate-200/70 dark:border-studio-border">
                  <div class="text-[9px] text-slate-400 uppercase">Loudness</div>
                  <div class="font-bold text-emerald-600 dark:text-emerald-400">
                    {r.inputLufs.toFixed(1)} → {r.outputLufs.toFixed(1)}
                  </div>
                </div>
                <div class="rounded-lg bg-slate-50 dark:bg-studio-bg px-2 py-1.5 border border-slate-200/70 dark:border-studio-border">
                  <div class="text-[9px] text-slate-400 uppercase">Peak</div>
                  <div class="font-bold text-slate-800 dark:text-slate-100">
                    {r.peakDb.toFixed(1)} dBFS
                  </div>
                </div>
                <div class="rounded-lg bg-slate-50 dark:bg-studio-bg px-2 py-1.5 border border-slate-200/70 dark:border-studio-border">
                  <div class="text-[9px] text-slate-400 uppercase">Format</div>
                  <div class="font-bold text-slate-800 dark:text-slate-100">
                    {(r.sampleRate / 1000).toFixed(1)}k · {r.channels}ch · {formatPlayerTime(r.durationSecs)}
                  </div>
                </div>
              </div>

              {#if r.adaptiveEqPlan}
                {@const eq = r.adaptiveEqPlan}
                <div dir="ltr" class="flex flex-wrap gap-1 text-[10px] font-mono">
                  <span class="px-1.5 py-0.5 rounded bg-brand-500/12 text-brand-600 dark:text-brand-400 font-bold">
                    HPF {Math.round(eq.hpfHz)}Hz
                  </span>
                  {#if eq.lowCutDb < -0.2}
                    <span class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      Low {fmtDb(eq.lowCutDb)}
                    </span>
                  {/if}
                  {#if eq.mudCutDb < -0.2}
                    <span class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      Mud {fmtDb(eq.mudCutDb)}
                    </span>
                  {/if}
                  {#if eq.upperMidBoostDb > 0.2}
                    <span class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      Mid {fmtDb(eq.upperMidBoostDb)}
                    </span>
                  {/if}
                  {#if eq.presenceBoostDb > 0.2}
                    <span class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      Pres {fmtDb(eq.presenceBoostDb)}
                    </span>
                  {/if}
                  {#if eq.airBoostDb > 0.2}
                    <span class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      Air {fmtDb(eq.airBoostDb)}
                    </span>
                  {/if}
                </div>
              {/if}

              <div class="flex items-center gap-2 pt-0.5">
                <button
                  type="button"
                  onclick={() => void revealInFileManager(r.outputPath)}
                  class="px-2.5 py-1 rounded-lg text-[11px] font-bold bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-700 dark:text-slate-200 flex items-center gap-1 transition"
                >
                  <ExternalLink class="w-3 h-3" />
                  <span>{studio.isEnglish ? 'Reveal in Folder' : 'فتح المجلد'}</span>
                </button>
                <button
                  type="button"
                  onclick={() => {
                    studio.showAudioEnhanceModal = false;
                    void studio.openMediaPath(r.outputPath);
                  }}
                  class="px-2.5 py-1 rounded-lg text-[11px] font-bold bg-brand-500/12 hover:bg-brand-500/20 text-brand-600 dark:text-brand-400 flex items-center gap-1 transition"
                >
                  <FileAudio class="w-3 h-3" />
                  <span>{studio.isEnglish ? 'Open in Studio' : 'فتح في الاستوديو'}</span>
                </button>
              </div>
            </div>
          {/if}
        </div>
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-slate-200 dark:border-studio-border bg-slate-50/60 dark:bg-studio-bg/60 flex items-center justify-between text-xs">
        <button
          type="button"
          onclick={() => studio.resetEnhanceParams()}
          class="px-3 py-1.5 rounded-lg font-bold text-slate-500 hover:text-slate-900 dark:hover:text-white hover:bg-slate-200/60 dark:hover:bg-studio-elevated flex items-center gap-1.5 transition"
        >
          <RotateCcw class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Reset DSP Defaults' : 'إعادة ضبط المعالجة'}</span>
        </button>
        <button
          type="button"
          disabled={studio.isExportingEnhancedAudio}
          onclick={() => (studio.showAudioEnhanceModal = false)}
          class="px-4 py-1.5 rounded-xl font-bold bg-brand-600 hover:bg-brand-500 disabled:opacity-40 text-white transition"
        >
          {studio.isEnglish ? 'Done' : 'تم'}
        </button>
      </div>
    </div>
  </div>
{/if}
