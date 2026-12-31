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
    canSplitAtPlayhead: boolean;
    isEnglish: boolean;
    maxChars: number;
  }

  let {
    cue,
    nextCue,
    contentRev,
    isSelected,
    isActivePlayback,
    canSplitAtPlayhead,
    isEnglish,
    maxChars,
  }: Props = $props();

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
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  id="cue-card-{cue.uid}"
  onclick={() => studio.selectCue(cue.uid)}
  class="group rounded-xl border p-3 flex flex-col sm:flex-row items-stretch gap-3 transition-colors duration-150 cursor-pointer {qc.hasOverlap
    ? 'border-err/60 dark:border-err-dark/60 bg-err/[0.04] dark:bg-err-dark/[0.06]'
    : isSelected
      ? 'border-brand-600/60 dark:border-brand-500/60 bg-brand-500/[0.07]'
      : isActivePlayback
        ? 'border-support/55 dark:border-support-dark/55 bg-support/[0.05] dark:bg-support-dark/[0.07]'
        : 'border-studio-light-border dark:border-studio-border hover:border-brand-500/35 bg-studio-light-chrome dark:bg-studio-panel'}"
>
  <!-- Start Column: Cue Number, Duration, Play & Timecodes -->
  <div class="flex flex-col justify-between gap-2 sm:w-52 shrink-0 border-b sm:border-b-0 sm:border-e border-studio-light-border dark:border-studio-border pb-2 sm:pb-0 sm:pe-3">
    <div class="flex items-center justify-between gap-2">
      <div dir="ltr" class="flex items-center gap-2 font-mono tabular-nums">
        <span class="text-xs font-medium {isSelected ? 'studio-badge-brand' : 'text-brand-700 dark:text-brand-400'}">
          #{cueId}
        </span>
        <span class="text-xs {qc.isTooShort ? 'text-warn dark:text-warn-dark font-medium' : 'text-ink-light-muted dark:text-ink-muted'}">
          {qc.duration.toFixed(1)}s
        </span>
        {#if qc.hasOverlap}
          <span
            class="inline-flex items-center text-err dark:text-err-dark"
            title={isEnglish ? 'Overlaps next cue' : 'يتداخل مع السطر التالي'}
          >
            <AlertTriangle class="w-4 h-4" strokeWidth={1.5} />
          </span>
        {/if}
      </div>

      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          studio.playCueSegment(cue);
        }}
        class="btn-secondary h-7 px-2 rounded-md text-xs font-medium flex items-center gap-1.5"
        title={isEnglish ? 'Play segment (Enter)' : 'تشغيل المقطع (Enter)'}
      >
        <Play class="w-3.5 h-3.5 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <span>{isEnglish ? 'Play' : 'تشغيل'}</span>
      </button>
    </div>

    <div class="grid grid-cols-1 gap-1.5 w-full">
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-mono text-ink-light-muted dark:text-ink-muted w-7 text-start">
          {isEnglish ? 'IN' : 'من'}
        </span>
        <div dir="ltr" class="inline-flex items-center rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-0.5">
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'start', -0.1);
            }}
            class="w-6 h-6 flex items-center justify-center rounded text-ink-light-muted dark:text-ink-muted hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink font-mono text-xs transition-colors duration-150"
            title="-0.1s"
          >
            -
          </button>
          <input
            type="text"
            dir="ltr"
            value={startFormatted}
            onchange={(e) => studio.updateCueTime(cue.uid, 'start', e.currentTarget.value)}
            class="w-28 text-center font-mono text-xs tabular-nums bg-transparent text-ink-light dark:text-ink focus:outline-none focus:text-brand-600 dark:focus:text-brand-400 select-text"
            aria-label="Cue start"
          />
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'start', 0.1);
            }}
            class="w-6 h-6 flex items-center justify-center rounded text-ink-light-muted dark:text-ink-muted hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink font-mono text-xs transition-colors duration-150"
            title="+0.1s"
          >
            +
          </button>
        </div>
      </div>

      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-mono text-ink-light-muted dark:text-ink-muted w-7 text-start">
          {isEnglish ? 'OUT' : 'إلى'}
        </span>
        <div dir="ltr" class="inline-flex items-center rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-0.5">
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'end', -0.1);
            }}
            class="w-6 h-6 flex items-center justify-center rounded text-ink-light-muted dark:text-ink-muted hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink font-mono text-xs transition-colors duration-150"
            title="-0.1s"
          >
            -
          </button>
          <input
            type="text"
            dir="ltr"
            value={endFormatted}
            onchange={(e) => studio.updateCueTime(cue.uid, 'end', e.currentTarget.value)}
            class="w-28 text-center font-mono text-xs tabular-nums bg-transparent text-ink-light dark:text-ink focus:outline-none focus:text-brand-600 dark:focus:text-brand-400 select-text"
            aria-label="Cue end"
          />
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              studio.nudgeCue(cue.uid, 'end', 0.1);
            }}
            class="w-6 h-6 flex items-center justify-center rounded text-ink-light-muted dark:text-ink-muted hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink font-mono text-xs transition-colors duration-150"
            title="+0.1s"
          >
            +
          </button>
        </div>
      </div>
    </div>
  </div>

  <!-- End Column: Subtitle Textarea & Quiet Telemetry + Actions -->
  <div class="flex-1 min-w-0 flex flex-col justify-between gap-2">
    <textarea
      bind:this={textareaEl}
      id="cue-textarea-{cue.uid}"
      dir="auto"
      onfocus={() => studio.onCueFocus(cue.uid)}
      onblur={() => studio.onCueBlur(cue.uid)}
      oninput={handleTextInput}
      onkeydown={(e) => studio.handleCueTextareaKeydown(e, cue)}
      rows="2"
      class="w-full bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border rounded-lg px-3 py-2 text-[20px] font-medium text-ink-light dark:text-ink leading-[1.8] outline-none focus:border-brand-500 transition-colors duration-150 resize-none select-text"
    ></textarea>

    <div class="flex items-center justify-between gap-2 text-xs flex-wrap">
      <!-- Quiet Mono QC Telemetry -->
      <div dir="ltr" class="flex items-center gap-3 font-mono tabular-nums">
        <span class={qc.isTooLong ? 'text-warn dark:text-warn-dark font-medium' : 'text-ink-light-muted dark:text-ink-muted'}>
          {qc.charCount}/{maxChars}
        </span>

        <span
          class={qc.isTooFast
            ? 'text-err dark:text-err-dark font-medium'
            : qc.isWarnFast
              ? 'text-warn dark:text-warn-dark font-medium'
              : 'text-ok dark:text-ok-dark'}
          title={isEnglish ? 'Characters per second (ideal <= 20)' : 'حرف في الثانية (المثالي <= 20)'}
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
          class="h-7 px-2 rounded-md text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-1.5 transition-colors duration-150"
          title={canSplitAtPlayhead
            ? isEnglish
              ? 'Split at playhead'
              : 'تقسيم عند مؤشر التشغيل'
            : isEnglish
              ? 'Split cue in half'
              : 'تقسيم السطر من المنتصف'}
        >
          <Scissors class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span class="hidden md:inline">
            {canSplitAtPlayhead
              ? isEnglish
                ? 'Split here'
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
          class="h-7 px-2 rounded-md text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-1.5 transition-colors duration-150"
          title={isEnglish ? 'Merge with next cue' : 'دمج مع السطر التالي'}
        >
          <Link2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span class="hidden md:inline">{isEnglish ? 'Merge' : 'دمج'}</span>
        </button>

        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.addCueAfterByUid(cue.uid);
          }}
          class="h-7 px-2 rounded-md text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-1.5 transition-colors duration-150"
          title={isEnglish ? 'Insert cue after' : 'إدراج سطر بعده'}
        >
          <Plus class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span class="hidden md:inline">{isEnglish ? 'Insert' : 'إدراج'}</span>
        </button>

        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            studio.deleteCueByUid(cue.uid);
          }}
          class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
          title={isEnglish ? 'Delete cue' : 'حذف السطر'}
          aria-label="Delete cue"
        >
          <Trash2 class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>
    </div>
  </div>
</div>
