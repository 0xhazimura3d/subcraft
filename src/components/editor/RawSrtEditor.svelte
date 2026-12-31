<script lang="ts">
  import { RefreshCw } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';

  let textareaEl: HTMLTextAreaElement | null = $state(null);

  $effect(() => {
    studio.rawTextareaRef = textareaEl;
    return () => {
      if (studio.rawTextareaRef === textareaEl) {
        studio.rawTextareaRef = null;
      }
    };
  });

  $effect(() => {
    const _rev = studio.rawSrtRev;
    void _rev;
    if (textareaEl && textareaEl.value !== studio.rawSrtText) {
      textareaEl.value = studio.rawSrtText;
    }
  });
</script>

<div class="flex-1 overflow-y-auto p-4 sm:p-6">
  <div class="max-w-4xl mx-auto h-full flex flex-col gap-3 pb-4">
    <div class="flex items-center justify-between gap-2 text-[13px] text-ink-light-secondary dark:text-ink-secondary">
      <span>
        {studio.isEnglish
          ? 'Raw SRT editor — edits sync on tab switch, export, or manual sync'
          : 'محرر SRT المباشر — تتزامن التعديلات عند التبديل أو التصدير أو المزامنة اليدوية'}
      </span>
      <button
        type="button"
        onclick={() => studio.syncCuesFromRaw(true)}
        class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium inline-flex items-center gap-2 shrink-0"
      >
        <RefreshCw class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <span>{studio.isEnglish ? 'Sync now' : 'مزامنة الآن'}</span>
      </button>
    </div>
    <textarea
      bind:this={textareaEl}
      oninput={() => studio.onRawSrtInput()}
      dir="ltr"
      wrap="off"
      spellcheck="false"
      class="flex-1 w-full min-h-[420px] bg-studio-light-chrome dark:bg-studio-chrome text-ink-light dark:text-ink font-mono text-[13px] tabular-nums p-4 rounded-xl border border-studio-light-border dark:border-studio-border focus:outline-none focus:border-brand-500 leading-[1.7] select-text [contain:strict]"
    ></textarea>
  </div>
</div>
