<script lang="ts">
  import { AlertTriangle, Link2, Play, Plus, Scissors, Trash2 } from 'lucide-svelte';
  import { evaluateCueQc } from '../../lib/qc';
  import { studio } from '../../lib/studio.svelte';
  import type { Cue } from '../../lib/types';

  interface Props {
    cue: Cue;
    nextCue?: Cue;
    contentRev: number;
    isSelected: boolean;
    isActivePlayback: boolean;
    isEnglish: boolean;
    maxChars: number;
  }

  let { cue, nextCue, contentRev, isSelected, isActivePlayback, isEnglish, maxChars }: Props =
    $props();

  let textareaEl: HTMLTextAreaElement | null = $state(null);
  let liveText = $state('');

  $effect(() => {
    const _rev = contentRev;
    const next = cue.text;
    void _rev;
    liveText = next;
    if (textareaEl && textareaEl.value !== next) {
      textareaEl.value = next;
    }
  });

  function handleTextInput(e: Event) {
    const val = (e.currentTarget as HTMLTextAreaElement).value;
    liveText = val;
    studio.updateCueText(cue.uid, val);
  }

  const cueId = $derived((void contentRev, cue.id));
  const startFormatted = $derived((void contentRev, cue.start_formatted));
  const endFormatted = $derived((void contentRev, cue.end_formatted));

  const qc = $derived.by(() => {
    void contentRev;
    return evaluateCueQc({ ...cue, text: liveText }, nextCue, maxChars);
  });

  const canSplitAtPlayhead = $derived(
    studio.currentTime > cue.start + 0.2 && studio.currentTime < cue.end - 0.2
  );
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  id="cue-card-{cue.uid}"
  onclick={() => studio.selectCue(cue.uid)}
  class="group rounded-xl border p-2.5 flex flex-col sm:flex-row items-stretch gap-3 transition-colors duration-100 cursor-pointer {qc.hasOverlap
    ? 'border-red-500/60 bg-red-500/[0.03] dark:bg-red-500/[0.05]'
    : isSelected
      ? 'border-brand-500 ring-1 ring-brand-500/30 bg-brand-50/40 dark:bg-brand-500/[0.06]'
      : isActivePlayback
        ? 'border-emerald-500/50 bg-emerald-500/[0.03] dark:bg-emerald-500/[0.05]'
        : 'border-slate-200/90 dark:border-studio-border hover:border-slate-300 dark:hover:border-studio-border-strong bg-white dark:bg-studio-panel'}"
>
  <!-- Start Column: Cue Number, Duration, Play & Timecodes -->
  <div class="flex flex-col justify-between gap-2 sm:w-52 shrink-0 border-b sm:border-b-0 sm:border-e border-slate-100 dark:border-studio-border pb-2 sm:pb-0 sm:pe-3">
    <div class="flex items-center justify-between gap-1.5">
      <div dir="ltr" class="flex items-center gap-1.5">
        <span class="font-mono text-xs font-bold px-1.5 py-0.5 rounded-md {isSelected ? 'bg-brand-600 text-white' : 'bg-brand-500/12 text-brand-600 dark:text-brand-400'}">
          #{cueId}
        </span>
        <span class="text-[11px] font-mono {qc.isTooShort ? 'text-amber-500 font-bold' : 'text-slate-400'}">
          {qc.duration.toFixed(1)}s
        </span>
        {#if qc.hasOverlap}
          <span
            class="inline-flex items-center gap-0.5 px-1 py-0.5 rounded bg-red-500/15 text-red-500 text-[10px] font-bold"
            title={isEnglish ? 'Overlaps next cue' : 'يتداخل مع السطر التالي'}
          >
            <AlertTriangle class="w-3 h-3" />
          </span>
        {/if}
      </div>

      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          studio.playCueSegment(cue);
        }}
        class="px-2 py-0.5 rounded-md text-xs font-bold bg-brand-500/12 text-brand-600 dark:text-brand-400 hover:bg-brand-600 hover:text-white flex items-center gap-1 transition"
        title={isEnglish ? 'Play segment (Enter)' : 'تشغيل المقطع (Enter)'}
      >
        <Play class="w-3 h-3 fill-current" />
        <span>{isEnglish ? 'Play' : 'تشغيل'}</span>
      </button>
    </div>

    <div class="grid grid-cols-1 gap-1 w-full">
      <div class="flex items-center justify-between gap-1">
        <span class="text-[11px] font-bold text-slate-400 w-6 text-start">
          {isEnglish ? 'IN' : 'من'}
        </span>
        <div dir="ltr" class="inline-flex items-center rounded-lg border border-slate-200 dark:border-studio-border bg-slate-50 dark:bg-studio-bg p-0.5">
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'start', -0.1);
            }}
            class="w-5 h-5 flex items-center justify-center rounded text-slate-500 hover:bg-slate-200 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white font-mono text-xs transition"
            title="-0.1s"
          >
            -
          </button>
          <input
            type="text"
            dir="ltr"
            value={startFormatted}
            onchange={(e) => studio.updateCueTime(cue.uid, 'start', e.currentTarget.value)}
            class="w-28 text-center font-mono text-xs py-0.5 bg-transparent text-slate-700 dark:text-slate-200 focus:outline-none focus:text-brand-500 select-text"
            aria-label="Cue start"
          />
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'start', 0.1);
            }}
            class="w-5 h-5 flex items-center justify-center rounded text-slate-500 hover:bg-slate-200 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white font-mono text-xs transition"
            title="+0.1s"
          >
            +
          </button>
        </div>
      </div>

      <div class="flex items-center justify-between gap-1">
        <span class="text-[11px] font-bold text-slate-400 w-6 text-start">
          {isEnglish ? 'OUT' : 'إلى'}
        </span>
        <div dir="ltr" class="inline-flex items-center rounded-lg border border-slate-200 dark:border-studio-border bg-slate-50 dark:bg-studio-bg p-0.5">
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'end', -0.1);
            }}
            class="w-5 h-5 flex items-center justify-center rounded text-slate-500 hover:bg-slate-200 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white font-mono text-xs transition"
            title="-0.1s"
          >
            -
          </button>
          <input
            type="text"
            dir="ltr"
            value={endFormatted}
            onchange={(e) => studio.updateCueTime(cue.uid, 'end', e.currentTarget.value)}
            class="w-28 text-center font-mono text-xs py-0.5 bg-transparent text-slate-700 dark:text-slate-200 focus:outline-none focus:text-brand-500 select-text"
            aria-label="Cue end"
          />
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'end', 0.1);
            }}
            class="w-5 h-5 flex items-center justify-center rounded text-slate-500 hover:bg-slate-200 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white font-mono text-xs transition"
            title="+0.1s"
          >
            +
          </button>
        </div>
      </div>
    </div>
  </div>

  <!-- End Column: Subtitle Textarea & QC + Action Footer -->
  <div class="flex-1 min-w-0 flex flex-col justify-between gap-1.5">
    <textarea
      bind:this={textareaEl}
      id="cue-textarea-{cue.uid}"
      dir="auto"
      onfocus={() => studio.onCueFocus(cue.uid)}
      onblur={() => studio.onCueBlur(cue.uid)}
      oninput={handleTextInput}
      onkeydown={(e) => studio.handleCueTextareaKeydown(e, cue)}
      rows="2"
      class="w-full bg-slate-50/80 dark:bg-studio-bg border border-slate-200/80 dark:border-studio-border rounded-lg px-3 py-1.5 text-[15px] font-bold text-slate-800 dark:text-slate-100 leading-relaxed outline-none focus:border-brand-500 transition-colors resize-none select-text"
    ></textarea>

    <div class="flex items-center justify-between gap-2 text-[11px] flex-wrap">
      <!-- Live QC Pills: Chars & CPS -->
      <div class="flex items-center gap-1.5">
        <span
          dir="ltr"
          class="font-mono px-1.5 py-0.5 rounded-md {qc.isTooLong
            ? 'bg-amber-500/15 text-amber-500 font-bold'
            : 'bg-slate-100 dark:bg-studio-bg text-slate-400'}"
        >
          {qc.charCount}/{maxChars}
        </span>

        <span
          dir="ltr"
          class="font-mono px-1.5 py-0.5 rounded-md {qc.isTooFast
            ? 'bg-red-500/15 text-red-400 font-bold'
            : qc.isWarnFast
              ? 'bg-amber-500/15 text-amber-500 font-bold'
              : 'bg-emerald-500/10 text-emerald-500'}"
          title={isEnglish ? 'Characters per second (ideal <= 20)' : 'سرعة القراءة (حرف/ثانية — المثالي <= 20)'}
        >
          {qc.cps.toFixed(1)} CPS
        </span>
      </div>

      <!-- Compact Cue Operations -->
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.splitCueByUid(cue.uid, canSplitAtPlayhead ? studio.currentTime : undefined);
          }}
          class="px-2 py-0.5 rounded-md bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-600 dark:text-slate-300 flex items-center gap-1 transition"
          title={canSplitAtPlayhead
            ? isEnglish
              ? 'Split at playhead'
              : 'تقسيم عند مؤشر التشغيل'
            : isEnglish
              ? 'Split cue in half'
              : 'تقسيم السطر من المنتصف'}
        >
          <Scissors class="w-3 h-3" />
          <span class="hidden md:inline">
            {canSplitAtPlayhead
              ? isEnglish
                ? 'Split Here'
                : 'قص هنا'
              : isEnglish
                ? 'Split'
                : 'تقسيم'}
          </span>
        </button>

        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.mergeWithNextByUid(cue.uid);
          }}
          class="px-2 py-0.5 rounded-md bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-600 dark:text-slate-300 flex items-center gap-1 transition"
          title={isEnglish ? 'Merge with next cue' : 'دمج مع السطر التالي'}
        >
          <Link2 class="w-3 h-3" />
          <span class="hidden md:inline">{isEnglish ? 'Merge' : 'دمج'}</span>
        </button>

        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.addCueAfterByUid(cue.uid);
          }}
          class="px-2 py-0.5 rounded-md bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-600 dark:text-slate-300 flex items-center gap-1 transition"
          title={isEnglish ? 'Insert cue after' : 'إدراج سطر بعده'}
        >
          <Plus class="w-3 h-3" />
          <span class="hidden md:inline">{isEnglish ? 'Insert' : 'إدراج'}</span>
        </button>

        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.deleteCueByUid(cue.uid);
          }}
          class="p-1 rounded-md bg-red-500/10 hover:bg-red-500 text-red-500 hover:text-white transition"
          title={isEnglish ? 'Delete cue' : 'حذف السطر'}
          aria-label="Delete cue"
        >
          <Trash2 class="w-3 h-3" />
        </button>
      </div>
    </div>
  </div>
</div>
