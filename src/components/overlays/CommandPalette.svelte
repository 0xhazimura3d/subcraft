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
        label: en ? 'Show projects' : 'عرض المشاريع',
        run: () => void studio.showProjectsPage(),
      },
      {
        id: 'open-media',
        label: en ? 'Open video or audio' : 'فتح ملف فيديو أو صوت',
        shortcut: 'Ctrl+O',
        run: () => void studio.pickAndOpenMedia(),
      },
      {
        id: 'import-srt',
        label: en ? 'Import SRT file' : 'استيراد ملف SRT',
        run: () => void studio.pickAndImportSrt(),
      },
      {
        id: 'transcribe',
        label: en ? 'Start local Whisper transcription' : 'بدء التفريغ المحلي (Whisper)',
        run: () => void studio.startTranscription(),
      },
      {
        id: 'quick-save',
        label: en ? 'Save SRT' : 'حفظ ملف SRT',
        shortcut: 'Ctrl+S',
        run: () => void studio.quickSaveSrt(),
      },
      {
        id: 'export-vtt',
        label: en ? 'Export as WebVTT' : 'تصدير بصيغة WebVTT',
        run: () => void studio.exportFileAs('vtt'),
      },
      {
        id: 'fix-overlaps',
        label: en ? 'Fix overlapping timestamps' : 'إصلاح التداخلات الزمنية',
        run: () => studio.autoFixOverlaps(),
      },
      {
        id: 'toggle-qc',
        label: en ? 'Toggle QC warnings filter' : 'تبديل تصفية ملاحظات الجودة',
        run: () => (studio.qcFilterOnly = !studio.qcFilterOnly),
      },
      {
        id: 'tts-studio',
        label: en ? 'Open Voiceover Studio' : 'فتح استوديو التعليق الصوتي',
        run: () => void studio.openTtsStudio(),
      },
      {
        id: 'tts-new-project',
        label: en ? 'New voiceover project' : 'مشروع تعليق صوتي جديد',
        run: () => void studio.createNewTtsProject(),
      },
      {
        id: 'audio-enhance',
        label: en ? 'Audio enhancement (DSP)' : 'تحسين الصوت (DSP)',
        hint: studio.enhanceBeforeTranscribe ? (en ? 'ON' : 'مفعّل') : undefined,
        run: () => (studio.showAudioEnhanceModal = true),
      },
      {
        id: 'export-enhanced-wav',
        label: en ? 'Export enhanced WAV' : 'تصدير ملف صوتي محسّن (WAV)',
        run: () => void studio.exportEnhancedAudioFile(),
      },
      {
        id: 'models',
        label: en ? 'Whisper GGML model manager' : 'مدير نماذج Whisper',
        run: () => (studio.showModelManager = true),
      },
      {
        id: 'unload-ram',
        label: en ? 'Unload Whisper model from RAM' : 'تفريغ نموذج Whisper من الذاكرة',
        run: () => void studio.unloadModelFromRam(),
      },
      {
        id: 'batch-add',
        label: en ? 'Add files to batch queue' : 'إضافة ملفات لقائمة الدفعة',
        run: () => void studio.pickAndEnqueueBatch(),
      },
      {
        id: 'toggle-video',
        label: en ? 'Toggle video preview' : 'إظهار أو إخفاء معاينة الفيديو',
        run: () => {
          studio.videoPreviewMode = studio.videoPreviewMode === 'hidden' ? 'docked' : 'hidden';
        },
      },
      {
        id: 'toggle-logs',
        label: en ? 'Toggle logs drawer' : 'إظهار أو إخفاء سجل المحرك',
        run: () => (studio.logsDrawerOpen = !studio.logsDrawerOpen),
      },
      {
        id: 'settings',
        label: en ? 'Studio settings' : 'إعدادات الاستوديو',
        run: () => (studio.showSettingsModal = true),
      },
      {
        id: 'check-updates',
        label: en ? 'Check for updates' : 'التحقق من التحديثات',
        hint: `v${studio.appVersion}`,
        run: () => void studio.checkForUpdates({ silent: false }),
      },
      {
        id: 'shortcuts',
        label: en ? 'Keyboard shortcuts' : 'اختصارات لوحة المفاتيح',
        shortcut: '?',
        run: () => (studio.showShortcutsModal = true),
      },
      {
        id: 'theme',
        label: en ? 'Toggle dark or light theme' : 'تبديل الوضع الداكن أو الفاتح',
        run: () => studio.toggleTheme(),
      },
      {
        id: 'lang',
        label: en ? 'Switch language (Arabic / English)' : 'تبديل اللغة (عربي / إنجليزي)',
        run: () => studio.toggleLanguage(),
      },
    ];

    for (const p of studio.projects.slice(0, 8)) {
      base.push({
        id: `prj_${p.id}`,
        label: `${en ? 'Open:' : 'فتح:'} ${p.title}`,
        hint: p.projectType === 'tts' ? 'TTS' : `${p.cueCount} cues`,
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
  <div class="fixed inset-0 z-50 flex items-start justify-center pt-[14vh] p-4 bg-black/60">
    <div
      use:clickOutside={() => (studio.showCommandPalette = false)}
      class="studio-modal w-full max-w-lg rounded-2xl overflow-hidden"
    >
      <div class="px-4 py-3 border-b border-studio-light-border dark:border-studio-border flex items-center gap-3">
        <Search class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={query}
          onkeydown={onKeydown}
          placeholder={studio.isEnglish ? 'Command or project' : 'أمر أو اسم مشروع'}
          class="flex-1 bg-transparent text-sm text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none select-text"
        />
        <kbd dir="ltr" class="studio-kbd">Esc</kbd>
      </div>

      <div class="max-h-80 overflow-y-auto py-2">
        {#if filtered.length === 0}
          <div class="py-8 text-center text-[13px] text-ink-light-muted dark:text-ink-muted">
            {studio.isEnglish ? 'No matching commands' : 'لا توجد أوامر مطابقة'}
          </div>
        {:else}
          {#each filtered as item, idx (item.id)}
            <button
              type="button"
              onclick={() => runCommand(item)}
              onmouseenter={() => (selectedIdx = idx)}
              class="w-full px-4 py-2 text-start text-[13px] flex items-center justify-between gap-2 transition-colors duration-150 {idx === selectedIdx
                ? 'bg-brand-500/12 text-ink-light dark:text-ink font-medium'
                : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
            >
              <span class="truncate"><bdi>{item.label}</bdi></span>
              <div class="flex items-center gap-2 shrink-0">
                {#if item.hint}
                  <bdi dir="ltr" class="font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted">
                    {item.hint}
                  </bdi>
                {/if}
                {#if item.shortcut}
                  <kbd dir="ltr" class="studio-kbd">{item.shortcut}</kbd>
                {/if}
              </div>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}
