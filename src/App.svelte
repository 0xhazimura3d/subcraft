<script lang="ts">
  import { Plus, Upload } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import AudioEnhanceModal from './components/overlays/AudioEnhanceModal.svelte';
  import CommandPalette from './components/overlays/CommandPalette.svelte';
  import CueVirtualList from './components/editor/CueVirtualList.svelte';
  import EditorToolbar from './components/editor/EditorToolbar.svelte';
  import LeftRail from './components/layout/LeftRail.svelte';
  import LogsDrawer from './components/overlays/LogsDrawer.svelte';
  import ModelManagerModal from './components/overlays/ModelManagerModal.svelte';
  import RawSrtEditor from './components/editor/RawSrtEditor.svelte';
  import SettingsModal from './components/overlays/SettingsModal.svelte';
  import ShortcutsModal from './components/overlays/ShortcutsModal.svelte';
  import Titlebar from './components/layout/Titlebar.svelte';
  import ToastStack from './components/overlays/ToastStack.svelte';
  import TtsStudioPage from './components/tts/TtsStudioPage.svelte';
  import UpdateModal from './components/overlays/UpdateModal.svelte';
  import VideoPreview from './components/media/VideoPreview.svelte';
  import WaveformTimeline from './components/media/WaveformTimeline.svelte';
  import WelcomeDashboard from './components/layout/WelcomeDashboard.svelte';
  import { studio } from './lib/studio.svelte';

  let resizingRail = $state(false);
  let resizingWave = $state(false);

  function startRailResize(e: PointerEvent) {
    resizingRail = true;
    const startX = e.clientX;
    const startW = studio.leftRailWidth;
    const sign = studio.isEnglish ? 1 : -1;
    let raf = 0;
    let latestX = startX;

    const onMove = (ev: PointerEvent) => {
      latestX = ev.clientX;
      if (raf === 0) {
        raf = requestAnimationFrame(() => {
          raf = 0;
          const next = startW + (latestX - startX) * sign;
          studio.leftRailWidth = Math.max(240, Math.min(360, Math.round(next / 4) * 4));
        });
      }
    };
    const onUp = () => {
      resizingRail = false;
      if (raf !== 0) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function startWaveResize(e: PointerEvent) {
    resizingWave = true;
    const startY = e.clientY;
    const startH = studio.waveformHeight;
    let raf = 0;
    let latestY = startY;

    const onMove = (ev: PointerEvent) => {
      latestY = ev.clientY;
      if (raf === 0) {
        raf = requestAnimationFrame(() => {
          raf = 0;
          const next = startH - (latestY - startY);
          studio.waveformHeight = Math.max(128, Math.min(304, Math.round(next / 4) * 4));
        });
      }
    };
    const onUp = () => {
      resizingWave = false;
      if (raf !== 0) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  onMount(() => {
    void studio.init();

    const onKeydown = (e: KeyboardEvent) => studio.handleGlobalShortcuts(e);
    window.addEventListener('keydown', onKeydown);

    return () => {
      window.removeEventListener('keydown', onKeydown);
      studio.destroy();
    };
  });
</script>

<!-- Frameless Custom Desktop Titlebar -->
<Titlebar />

<!-- Main Desktop Workspace Shell -->
<div class="flex-1 flex overflow-hidden relative bg-studio-light-bg dark:bg-studio-bg">
  <!-- Collapsible & Resizable Subtitling Rail (hidden during Voiceover Studio) -->
  {#if studio.currentView !== 'tts'}
    <LeftRail />
    {#if studio.leftRailOpen}
      <div
        role="separator"
        aria-orientation="vertical"
        data-resizing={resizingRail}
        onpointerdown={startRailResize}
        class="resize-handle-x w-1 shrink-0 bg-transparent"
      ></div>
    {/if}
  {/if}

  <!-- Center Stage + Bottom Waveform Dock + Logs Drawer -->
  <main class="flex-1 flex flex-col overflow-hidden min-w-0">
    {#if studio.currentView === 'tts'}
      <TtsStudioPage />
    {:else if studio.currentView === 'projects' || !studio.isWorkspaceOpen}
      <WelcomeDashboard />
    {:else}
      <!-- Editor & Video Split -->
      <div class="flex-1 flex overflow-hidden min-h-0">
        <div class="flex-1 flex flex-col overflow-hidden min-w-0">
          <EditorToolbar />

          {#if studio.cues.length === 0}
            <div class="flex-1 flex items-center justify-center p-8">
              <div class="max-w-md text-center space-y-4">
                <h2 class="text-base font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish
                    ? 'Media loaded and ready to transcribe'
                    : 'تم تحميل الملف وجاهز للتفريغ'}
                </h2>
                <p class="text-[13px] text-ink-light-secondary dark:text-ink-secondary leading-[1.7]">
                  {studio.isEnglish
                    ? 'Choose a dialect and Whisper model in the sidebar, then start local transcription or import an existing SRT file'
                    : 'اختر اللهجة ونموذج Whisper من اللوحة الجانبية، ثم ابدأ التفريغ المحلي أو استورد ملف SRT جاهزاً'}
                </p>
                <div class="flex items-center justify-center gap-2 pt-2">
                  <button
                    type="button"
                    onclick={() => void studio.startTranscription()}
                    disabled={!studio.canTranscribe}
                    class="btn-primary h-9 px-4 rounded-lg text-sm font-medium disabled:opacity-40 disabled:cursor-not-allowed"
                  >
                    {studio.isEnglish ? 'Start transcription' : 'بدء التفريغ المحلي'}
                  </button>
                  <button
                    type="button"
                    onclick={() => studio.addNewCueAtEnd()}
                    class="btn-secondary h-9 px-4 rounded-lg text-sm font-medium inline-flex items-center gap-2"
                  >
                    <Plus class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Add first cue' : 'إضافة أول سطر'}</span>
                  </button>
                </div>
              </div>
            </div>
          {:else if studio.activeTab === 'visual'}
            <CueVirtualList />
          {:else}
            <RawSrtEditor />
          {/if}
        </div>

        <!-- Unified Media Engine & Dockable/PiP Video Preview -->
        <VideoPreview />
      </div>

      <!-- Resizable Waveform Timeline Dock -->
      <div
        role="separator"
        aria-orientation="horizontal"
        data-resizing={resizingWave}
        onpointerdown={startWaveResize}
        class="resize-handle-y h-1 shrink-0 bg-transparent"
      ></div>
      <WaveformTimeline />
    {/if}

    <!-- Collapsible Rust Logs & Telemetry Drawer -->
    <LogsDrawer />
  </main>

  <!-- Full-Window Native Drag & Drop Overlay -->
  {#if studio.dragOver}
    <div class="pointer-events-none fixed inset-0 z-50 bg-studio-bg/60 border-2 border-dashed border-brand-500 flex items-center justify-center">
      <div class="studio-modal px-6 py-4 rounded-xl flex items-center gap-3">
        <Upload class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
        <div class="text-sm font-medium text-ink-light dark:text-ink">
          {studio.isEnglish
            ? 'Drop a file to open, multiple files for batch queue, or SRT to import'
            : 'أفلت ملفاً للفتح، أو عدة ملفات لقائمة الدفعة، أو ملف SRT للاستيراد'}
        </div>
      </div>
    </div>
  {/if}
</div>

<!-- Modals & Floating Toast Notifications -->
<AudioEnhanceModal />
<ModelManagerModal />
<SettingsModal />
<CommandPalette />
<ShortcutsModal />
<UpdateModal />
<ToastStack />
