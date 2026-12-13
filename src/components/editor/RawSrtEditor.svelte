<script lang="ts">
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

<div class="flex-1 overflow-y-auto p-3 sm:p-5">
  <div class="max-w-4xl mx-auto h-full flex flex-col space-y-2 pb-4">
    <div class="flex items-center justify-between text-xs text-slate-400">
      <span>
        {studio.isEnglish
          ? 'Direct Raw SRT Editor — changes sync when switching tabs, exporting, or clicking Sync:'
          : 'محرر كود SRT المباشر — تتزامن التعديلات عند التبديل أو التصدير أو الضغط على مزامنة:'}
      </span>
      <button
        type="button"
        onclick={() => studio.syncCuesFromRaw(true)}
        class="text-brand-500 font-bold hover:underline"
      >
        {studio.isEnglish ? 'Parse & Sync Now ↺' : 'تحديث ومزامنة الآن ↺'}
      </button>
    </div>
    <textarea
      bind:this={textareaEl}
      oninput={() => studio.onRawSrtInput()}
      dir="ltr"
      wrap="off"
      spellcheck="false"
      class="flex-1 w-full min-h-[420px] bg-dark-900 text-emerald-400 font-mono text-xs sm:text-sm p-4 rounded-xl border border-slate-800 focus:outline-none focus:border-brand-500 leading-relaxed select-text [contain:strict]"
    ></textarea>
  </div>
</div>
