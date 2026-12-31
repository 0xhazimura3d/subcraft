<script lang="ts">
  import { Search } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';

  interface CmdItem {
    id: string;
    label: string;
    hint?: string;
    shortcut?: string;
    run: () => void;
  }

  let query = $state('');
  let selectedIdx = $state(0);
  let inputEl: HTMLInputElement | null = $state(null);

  $effect(() => {
    if (studio.showCommandPalette) {
      query = '';
      selectedIdx = 0;
      setTimeout(() => inputEl?.focus(), 20);
    }
  });

  const allCommands = $derived.by<CmdItem[]>(() => {
    const en = studio.isEnglish;
    const base: CmdItem[] = [
      {
        id: 'recent-projects',
        label: en ? 'Show Recent Projects Page' : 'عرض صفحة المشاريع الأخيرة',
        run: () => void studio.showProjectsPage(),
      },
      {
        id: 'open-media',
        label: en ? 'Open Video / Audio File...' : 'فتح ملف فيديو أو صوت...',
        shortcut: 'Ctrl+O',
        run: () => void studio.pickAndOpenMedia(),
      },
      {
        id: 'import-srt',
        label: en ? 'Import Existing .SRT File...' : 'استيراد ملف .SRT...',
        run: () => void studio.pickAndImportSrt(),
      },
      {
        id: 'transcribe',
        label: en ? 'Start Local Whisper Transcription' : 'بدء التفريغ المحلي (Whisper)',
        run: () => void studio.startTranscription(),
      },
      {
        id: 'quick-save',
        label: en ? 'Quick Save .SRT' : 'حفظ سريع لملف .SRT',
        shortcut: 'Ctrl+S',
        run: () => void studio.quickSaveSrt(),
      },
      {
        id: 'export-vtt',
        label: en ? 'Export as WebVTT (.vtt)...' : 'تصدير بصيغة WebVTT...',
        run: () => void studio.exportFileAs('vtt'),
      },
      {
        id: 'fix-overlaps',
        label: en ? 'Auto-Fix All Overlapping Timestamps' : 'إصلاح جميع التداخلات الزمنية تلقائياً',
        run: () => studio.autoFixOverlaps(),
      },
      {
        id: 'toggle-qc',
        label: en ? 'Toggle Filter: QC Issues Only' : 'تبديل تصفية ملاحظات الجودة فقط',
        run: () => (studio.qcFilterOnly = !studio.qcFilterOnly),
      },
      {
        id: 'audio-enhance',
        label: en ? 'Open Audio Enhancement (DSP)...' : 'فتح نافذة تحسين الصوت (DSP)...',
        hint: studio.enhanceBeforeTranscribe ? (en ? 'ON' : 'مفعّل') : undefined,
        run: () => (studio.showAudioEnhanceModal = true),
      },
      {
        id: 'export-enhanced-wav',
        label: en ? 'Export Enhanced Audio (.WAV)...' : 'تصدير ملف صوتي محسّن (.WAV)...',
        run: () => void studio.exportEnhancedAudioFile(),
      },
      {
        id: 'models',
        label: en ? 'Open Whisper GGML Model Manager' : 'فتح مدير نماذج Whisper (GGML)',
        run: () => (studio.showModelManager = true),
      },
      {
        id: 'unload-ram',
        label: en ? 'Unload Whisper Model from RAM' : 'تفريغ نموذج Whisper من الذاكرة (RAM)',
        run: () => void studio.unloadModelFromRam(),
      },
      {
        id: 'batch-add',
        label: en ? 'Add Files to Batch Queue...' : 'إضافة ملفات لقائمة الدفعة...',
        run: () => void studio.pickAndEnqueueBatch(),
      },
      {
        id: 'toggle-video',
        label: en ? 'Toggle Video Preview Pane' : 'إظهار/إخفاء معاينة الفيديو',
        run: () => {
          studio.videoPreviewMode = studio.videoPreviewMode === 'hidden' ? 'docked' : 'hidden';
        },
      },
      {
        id: 'toggle-logs',
        label: en ? 'Toggle Engine Logs & Telemetry Drawer' : 'إظهار/إخفاء سجل المحرك والأداء',
        run: () => (studio.logsDrawerOpen = !studio.logsDrawerOpen),
      },
      {
        id: 'settings',
        label: en ? 'Open Studio Settings' : 'فتح إعدادات الاستوديو',
        run: () => (studio.showSettingsModal = true),
      },
      {
        id: 'check-updates',
        label: en ? 'Check for App Updates' : 'التحقق من تحديثات التطبيق',
        hint: `v${studio.appVersion}`,
        run: () => void studio.checkForUpdates({ silent: false }),
      },
      {
        id: 'shortcuts',
        label: en ? 'Keyboard Shortcuts Reference' : 'دليل اختصارات لوحة المفاتيح',
        shortcut: '?',
        run: () => (studio.showShortcutsModal = true),
      },
      {
        id: 'theme',
        label: en ? 'Toggle Dark / Light Theme' : 'تبديل الوضع الداكن / الفاتح',
        run: () => studio.toggleTheme(),
      },
      {
        id: 'lang',
        label: en ? 'Switch Language (Arabic / English)' : 'تبديل اللغة (عربي / إنجليزي)',
        run: () => studio.toggleLanguage(),
      },
    ];

    // Add recent projects to quick-jump
    for (const p of studio.projects.slice(0, 8)) {
      base.push({
        id: `prj_${p.id}`,
        label: `${en ? 'Open Project:' : 'فتح مشروع:'} ${p.title}`,
        hint: `${p.cueCount} cues`,
        run: () => void studio.openProject(p.id),
      });
    }

    return base;
  });

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return allCommands;
    return allCommands.filter(
      (c) =>
        c.label.toLowerCase().includes(q) ||
        (c.hint && c.hint.toLowerCase().includes(q))
    );
  });

  function runCommand(item: CmdItem) {
    studio.showCommandPalette = false;
    item.run();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectedIdx = Math.min(filtered.length - 1, selectedIdx + 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectedIdx = Math.max(0, selectedIdx - 1);
    } else if (e.key === 'Enter' && filtered[selectedIdx]) {
      e.preventDefault();
      runCommand(filtered[selectedIdx]);
    }
  }
</script>

{#if studio.showCommandPalette}
  <div class="fixed inset-0 z-50 flex items-start justify-center pt-[14vh] p-4 bg-black/60 backdrop-blur-xs">
    <div
      use:clickOutside={() => (studio.showCommandPalette = false)}
      class="w-full max-w-lg rounded-2xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl overflow-hidden"
    >
      <div class="px-3.5 py-2.5 border-b border-slate-200 dark:border-studio-border flex items-center gap-2.5">
        <Search class="w-4 h-4 text-slate-400 shrink-0" />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={query}
          onkeydown={onKeydown}
          placeholder={studio.isEnglish ? 'Type a command or project name...' : 'اكتب أمراً أو اسم مشروع...'}
          class="flex-1 bg-transparent text-sm text-slate-900 dark:text-white focus:outline-none select-text"
        />
        <kbd dir="ltr" class="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-studio-elevated font-mono text-[10px] text-slate-400">
          Esc
        </kbd>
      </div>

      <div class="max-h-80 overflow-y-auto py-1.5">
        {#if filtered.length === 0}
          <div class="py-8 text-center text-xs text-slate-400">
            {studio.isEnglish ? 'No matching commands.' : 'لا توجد أوامر مطابقة.'}
          </div>
        {:else}
          {#each filtered as item, idx (item.id)}
            <button
              type="button"
              onclick={() => runCommand(item)}
              onmouseenter={() => (selectedIdx = idx)}
              class="w-full px-3.5 py-2 text-start text-xs flex items-center justify-between gap-2 transition {idx === selectedIdx
                ? 'bg-brand-600 text-white font-bold'
                : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
            >
              <span class="truncate">{item.label}</span>
              <div class="flex items-center gap-2 shrink-0">
                {#if item.hint}
                  <span class="text-[11px] opacity-75">{item.hint}</span>
                {/if}
                {#if item.shortcut}
                  <kbd
                    dir="ltr"
                    class="px-1.5 py-0.5 rounded font-mono text-[10px] {idx === selectedIdx
                      ? 'bg-white/20 text-white'
                      : 'bg-slate-100 dark:bg-studio-elevated text-slate-400'}"
                  >
                    {item.shortcut}
                  </kbd>
                {/if}
              </div>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}
