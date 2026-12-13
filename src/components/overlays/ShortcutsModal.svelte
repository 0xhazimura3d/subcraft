<script lang="ts">
  import { Keyboard, X } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';

  const shortcuts = $derived([
    { key: 'Space', en: 'Play / Pause media', ar: 'تشغيل / إيقاف مؤقت' },
    { key: 'Enter', en: 'Play selected cue segment', ar: 'تشغيل مقطع السطر المحدد' },
    { key: 'Shift + Enter', en: 'Insert line break inside cue', ar: 'سطر جديد داخل الترجمة' },
    { key: 'Alt + ↑ / ↓', en: 'Select previous / next cue', ar: 'الانتقال للسطر السابق / التالي' },
    { key: '← / →', en: 'Seek backward / forward 2s', ar: 'إرجاع / تقديم 2 ثانية' },
    { key: 'Ctrl + S', en: 'Quick-save .SRT to disk', ar: 'حفظ سريع لملف .SRT' },
    { key: 'Ctrl + O', en: 'Open video or audio file', ar: 'فتح ملف فيديو أو صوت' },
    { key: 'Ctrl + K', en: 'Open Command Palette', ar: 'فتح لوحة الأوامر السريعة' },
    { key: 'Ctrl + F', en: 'Find & Replace across cues', ar: 'بحث واستبدال في الأسطر' },
    { key: 'Ctrl + Z / Y', en: 'Undo / Redo edit', ar: 'تراجع / إعادة' },
    { key: 'Ctrl + Wheel', en: 'Zoom waveform timeline', ar: 'تكبير / تصغير الموجة الصوتية' },
    { key: 'Double-Click Wave', en: 'Insert cue in gap / play cue', ar: 'إدراج سطر جديد في الفراغ' },
    { key: 'Right-Click Wave', en: 'Cue context menu (Split/Merge/Delete)', ar: 'قائمة خيارات السطر (قص/دمج/حذف)' },
    { key: '?', en: 'Toggle this shortcuts sheet', ar: 'إظهار/إخفاء دليل الاختصارات' },
  ]);
</script>

{#if studio.showShortcutsModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-xs">
    <div
      use:clickOutside={() => (studio.showShortcutsModal = false)}
      class="w-full max-w-lg rounded-2xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl overflow-hidden"
    >
      <div class="px-5 py-3.5 border-b border-slate-200 dark:border-studio-border flex items-center justify-between">
        <div class="flex items-center gap-2">
          <Keyboard class="w-4 h-4 text-brand-500" />
          <h2 class="text-sm font-bold text-slate-900 dark:text-white">
            {studio.isEnglish ? 'Keyboard Shortcuts' : 'اختصارات لوحة المفاتيح'}
          </h2>
        </div>
        <button
          type="button"
          onclick={() => (studio.showShortcutsModal = false)}
          class="p-1 rounded-lg text-slate-400 hover:text-white"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="p-4 max-h-[70vh] overflow-y-auto divide-y divide-slate-100 dark:divide-studio-border/60 text-xs">
        {#each shortcuts as s (s.key)}
          <div class="py-2 flex items-center justify-between gap-3">
            <span class="text-slate-700 dark:text-slate-200">{studio.isEnglish ? s.en : s.ar}</span>
            <kbd dir="ltr" class="px-2 py-0.5 rounded-md bg-slate-100 dark:bg-studio-elevated border border-slate-200 dark:border-studio-border-strong font-mono text-[11px] font-bold text-brand-600 dark:text-brand-400 shrink-0">
              {s.key}
            </kbd>
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}
