<script lang="ts">
  import { Keyboard, X } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';

  const shortcuts = $derived([
    { key: 'Space', en: 'Play or pause media', ar: 'تشغيل أو إيقاف مؤقت' },
    { key: 'Enter', en: 'Play selected cue segment', ar: 'تشغيل مقطع السطر المحدد' },
    { key: 'Shift + Enter', en: 'Insert line break inside cue', ar: 'سطر جديد داخل الترجمة' },
    { key: 'Alt + Up / Down', en: 'Select previous or next cue', ar: 'الانتقال للسطر السابق أو التالي' },
    { key: 'Left / Right', en: 'Seek backward or forward 2s', ar: 'إرجاع أو تقديم ثانيتين' },
    { key: 'Ctrl + S', en: 'Save SRT to disk', ar: 'حفظ ملف SRT' },
    { key: 'Ctrl + O', en: 'Open video or audio file', ar: 'فتح ملف فيديو أو صوت' },
    { key: 'Ctrl + K', en: 'Open command palette', ar: 'فتح لوحة الأوامر' },
    { key: 'Ctrl + F', en: 'Find and replace across cues', ar: 'بحث واستبدال في الأسطر' },
    { key: 'Ctrl + Z / Y', en: 'Undo or redo edit', ar: 'تراجع أو إعادة' },
    { key: 'Ctrl + Wheel', en: 'Zoom waveform timeline', ar: 'تكبير أو تصغير الموجة الصوتية' },
    { key: 'Double-Click Wave', en: 'Insert cue in gap or play cue', ar: 'إدراج سطر جديد أو تشغيل السطر' },
    { key: 'Right-Click Wave', en: 'Cue actions (split, merge, delete)', ar: 'خيارات السطر (قص، دمج، حذف)' },
    { key: '?', en: 'Toggle keyboard shortcuts', ar: 'إظهار أو إخفاء الاختصارات' },
  ]);
</script>

{#if studio.showShortcutsModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60">
    <div
      use:clickOutside={() => (studio.showShortcutsModal = false)}
      class="studio-modal w-full max-w-lg rounded-2xl overflow-hidden"
    >
      <div class="px-5 py-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between">
        <div class="flex items-center gap-2">
          <Keyboard class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <h2 class="text-sm font-medium text-ink-light dark:text-ink">
            {studio.isEnglish ? 'Keyboard shortcuts' : 'اختصارات لوحة المفاتيح'}
          </h2>
        </div>
        <button
          type="button"
          onclick={() => (studio.showShortcutsModal = false)}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
          aria-label="Close shortcuts"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <div class="p-4 max-h-[70vh] overflow-y-auto divide-y divide-studio-light-border dark:divide-studio-border text-[13px]">
        {#each shortcuts as s (s.key)}
          <div class="py-2.5 flex items-center justify-between gap-4">
            <span class="text-ink-light-secondary dark:text-ink-secondary">{studio.isEnglish ? s.en : s.ar}</span>
            <kbd dir="ltr" class="studio-kbd shrink-0">{s.key}</kbd>
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}
