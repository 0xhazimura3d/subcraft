<script lang="ts">
  import { Upload } from 'lucide-svelte';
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
          studio.leftRailWidth = Math.max(250, Math.min(440, Math.round(next)));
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
          studio.waveformHeight = Math.max(120, Math.min(300, Math.round(next)));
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
  <!-- Collapsible & Resizable Left Rail -->
  <LeftRail />
  {#if studio.leftRailOpen}
    <div
      role="separator"
      aria-orientation="vertical"
      data-resizing={resizingRail}
      onpointerdown={startRailResize}
      class="resize-handle-x w-1 shrink-0 bg-transparent hover:bg-brand-500/40"
    ></div>
  {/if}

  <!-- Center Stage + Bottom Waveform Dock + Logs Drawer -->
  <main class="flex-1 flex flex-col overflow-hidden min-w-0">
    {#if studio.currentView === 'projects' || !studio.isWorkspaceOpen}
      <WelcomeDashboard />
    {:else}
      <!-- Editor & Video Split -->
      <div class="flex-1 flex overflow-hidden min-h-0">
        <div class="flex-1 flex flex-col overflow-hidden min-w-0">
          <EditorToolbar />

          {#if studio.cues.length === 0}
            <div class="flex-1 flex items-center justify-center p-6">
              <div class="max-w-md text-center space-y-3">
                <h3 class="text-base font-bold text-slate-800 dark:text-slate-100">
                  {studio.isEnglish
                    ? 'Media loaded — ready to transcribe'
                    : 'تم تحميل الملف — جاهز للتفريغ'}
                </h3>
                <p class="text-xs text-slate-500 dark:text-slate-400 leading-[1.7]">
                  {studio.isEnglish
                    ? 'Choose your Arabic dialect & Whisper GGML model in the left rail, then press Start Local Transcription — or import an existing .SRT file.'
                    : 'اختر اللهجة العربية ونموذج Whisper من اللوحة الجانبية ثم اضغط بدء التفريغ المحلي، أو استورد ملف .SRT جاهز.'}
                </p>
                <div class="flex items-center justify-center gap-2 pt-1">
                  <button
                    type="button"
                    onclick={() => void studio.startTranscription()}
                    disabled={!studio.canTranscribe}
                    class="px-4 py-2 rounded-xl bg-brand-600 hover:bg-brand-500 disabled:opacity-40 text-white text-xs font-bold transition"
                  >
                    {studio.isEnglish ? 'Start Local Transcription' : 'بدء التفريغ المحلي'}
                  </button>
                  <button
                    type="button"
                    onclick={() => studio.addNewCueAtEnd()}
                    class="px-3.5 py-2 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border text-xs font-bold text-slate-700 dark:text-slate-200 transition"
                  >
                    {studio.isEnglish ? '+ Add First Cue' : '+ إضافة أول سطر'}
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
        class="resize-handle-y h-1 shrink-0 bg-transparent hover:bg-brand-500/40"
      ></div>
      <WaveformTimeline />
    {/if}

    <!-- Collapsible Rust Logs & Telemetry Drawer -->
    <LogsDrawer />
  </main>

  <!-- Full-Window Native Drag & Drop Overlay -->
  {#if studio.dragOver}
    <div class="pointer-events-none fixed inset-0 z-50 bg-brand-600/15 backdrop-blur-[2px] border-2 border-dashed border-brand-500 flex items-center justify-center">
      <div class="px-6 py-4 rounded-2xl bg-white/95 dark:bg-studio-panel/95 border border-brand-500/50 shadow-2xl flex items-center gap-3">
        <Upload class="w-6 h-6 text-brand-500" />
        <div class="text-sm font-bold text-slate-900 dark:text-white">
          {studio.isEnglish
            ? 'Drop 1 file to open · Multiple files to Batch Queue · .SRT to import'
            : 'أفلت ملفاً للفتح · عدة ملفات لقائمة الدفعة · أو .SRT للاستيراد'}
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
