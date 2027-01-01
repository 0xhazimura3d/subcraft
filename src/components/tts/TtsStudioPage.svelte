<script lang="ts">
  import {
    AudioWaveform,
    Check,
    CheckCircle2,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Copy,
    Cpu,
    Download,
    ExternalLink,
    FileAudio,
    FileCheck2,
    FilePlus2,
    FolderOpen,
    Globe,
    History,
    Loader2,
    Pencil,
    Play,
    RotateCcw,
    Save,
    Sliders,
    Smile,
    Star,
    Trash2,
    Undo2,
    Volume2,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatBytes, formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import { formatDateShort } from '../../lib/ui';
  import RangeSlider from '../ui/RangeSlider.svelte';

  let railTab = $state<'controls' | 'engines'>('controls');
  let takesDockOpen = $state(true);
  let pinnedOnly = $state(false);
  let editingVersionId = $state<string | null>(null);
  let versionLabelDraft = $state('');
  let engineMenuOpen = $state(false);
  let voiceMenuOpen = $state(false);
  let langMenuOpen = $state(false);
  let emotionMenuOpen = $state(false);
  let piperLangFilter = $state<'all' | 'ar' | 'en' | 'fr'>('all');
  let audioEl: HTMLAudioElement | null = $state(null);
  let scriptTextareaEl: HTMLTextAreaElement | null = $state(null);
  let editingTitle = $state(false);
  let titleDraft = $state('');

  const SCRIPT_EMOTION_GROUPS: Array<{
    groupEn: string;
    groupAr: string;
    items: Array<{ tag: string; en: string; ar: string }>;
  }> = [
    {
      groupEn: 'Emotions & Delivery',
      groupAr: 'المشاعر والأداء',
      items: [
        { tag: '[Whispering]', en: 'Whispering', ar: 'همس' },
        { tag: '[Scared]', en: 'Scared', ar: 'خائف' },
        { tag: '[Happy]', en: 'Happy', ar: 'سعيد' },
        { tag: '[Sad]', en: 'Sad', ar: 'حزين' },
        { tag: '[Angry]', en: 'Angry', ar: 'غاضب' },
        { tag: '[Excited]', en: 'Excited', ar: 'متحمس' },
        { tag: '[Calm]', en: 'Calm', ar: 'هادئ' },
        { tag: '[Surprised]', en: 'Surprised', ar: 'متفاجئ' },
        { tag: '[Disgusted]', en: 'Disgusted', ar: 'مشمئز' },
        { tag: '[Sarcastic]', en: 'Sarcastic', ar: 'ساخر' },
        { tag: '[Shouting]', en: 'Shouting', ar: 'صراخ' },
      ],
    },
    {
      groupEn: 'Vocal Cues',
      groupAr: 'التعبيرات الصوتية',
      items: [
        { tag: '[Laughter]', en: 'Laughter', ar: 'ضحك' },
        { tag: '[Chuckle]', en: 'Chuckle', ar: 'ضحكة خفيفة' },
        { tag: '[Sigh]', en: 'Sigh', ar: 'تنهد' },
        { tag: '[Gasp]', en: 'Gasp', ar: 'شهقة' },
        { tag: '[Breath]', en: 'Breath', ar: 'تنفس' },
        { tag: '[Cough]', en: 'Cough', ar: 'سعال' },
        { tag: '[Yawn]', en: 'Yawn', ar: 'تثاؤب' },
      ],
    },
  ];

  const MULTILINGUAL_LANGS: Array<{ code: string; en: string; ar: string }> = [
    { code: 'ar', en: 'Arabic', ar: 'العربية' },
    { code: 'en', en: 'English', ar: 'الإنجليزية' },
    { code: 'fr', en: 'French', ar: 'الفرنسية' },
    { code: 'es', en: 'Spanish', ar: 'الإسبانية' },
    { code: 'de', en: 'German', ar: 'الألمانية' },
    { code: 'tr', en: 'Turkish', ar: 'التركية' },
    { code: 'it', en: 'Italian', ar: 'الإيطالية' },
    { code: 'pt', en: 'Portuguese', ar: 'البرتغالية' },
    { code: 'ru', en: 'Russian', ar: 'الروسية' },
    { code: 'ja', en: 'Japanese', ar: 'اليابانية' },
    { code: 'ko', en: 'Korean', ar: 'الكورية' },
    { code: 'zh', en: 'Chinese', ar: 'الصينية' },
    { code: 'hi', en: 'Hindi', ar: 'الهندية' },
    { code: 'nl', en: 'Dutch', ar: 'الهولندية' },
    { code: 'pl', en: 'Polish', ar: 'البولندية' },
    { code: 'sv', en: 'Swedish', ar: 'السويدية' },
    { code: 'id', en: 'Indonesian', ar: 'الإندونيسية' },
  ];

  const NEUTTS_EMOTION_OPTIONS: Array<{ id: string; en: string; ar: string }> = [
    { id: 'neutral', en: 'Neutral', ar: 'محايد' },
    { id: 'happy', en: 'Happy', ar: 'سعيد' },
    { id: 'sad', en: 'Sad', ar: 'حزين' },
    { id: 'angry', en: 'Angry', ar: 'غاضب' },
    { id: 'surprised', en: 'Surprised', ar: 'متفاجئ' },
    { id: 'fearful', en: 'Fearful', ar: 'خائف' },
    { id: 'disgusted', en: 'Disgusted', ar: 'مشمئز' },
  ];

  const BERRAH_TONE_OPTIONS: Array<{ id: string; en: string; ar: string }> = [
    { id: 'neutral', en: 'Default', ar: 'طبيعي' },
    { id: 'quiet', en: 'Quiet', ar: 'هادئ' },
    { id: 'loud', en: 'Loud', ar: 'مرتفع' },
    { id: 'high-pitched', en: 'High-pitched', ar: 'نبرة حادة' },
    { id: 'low-pitched', en: 'Low-pitched', ar: 'نبرة غليظة' },
  ];

  $effect(() => {
    if (studio.currentView === 'tts' && !studio.ttsCatalog) {
      void studio.refreshTtsCatalog();
    }
  });

  $effect(() => {
    const url = studio.ttsPreviewResult?.mediaUrl;
    if (url && audioEl) {
      audioEl.load();
    }
  });

  const activeEngine = $derived.by(() => {
    return (
      studio.ttsCatalog?.engines.find((e) => e.id === studio.ttsSettings.engineId) ??
      studio.ttsCatalog?.engines[0] ??
      null
    );
  });

  const isSupertonic = $derived(studio.ttsSettings.engineId === 'supertonic');
  const isBerrah = $derived(studio.ttsSettings.engineId === 'berrah');
  const isChatterbox = $derived(studio.ttsSettings.engineId === 'chatterbox');
  const isKokoro = $derived(studio.ttsSettings.engineId === 'kokoro');
  const isPocket = $derived(studio.ttsSettings.engineId === 'pocket');
  const isQwen3 = $derived(studio.ttsSettings.engineId === 'qwen3');
  const isOrpheus = $derived(studio.ttsSettings.engineId === 'orpheus');
  const isNeuTts = $derived(studio.ttsSettings.engineId === 'neutts');
  const isPackEngine = $derived(
    isSupertonic ||
      isBerrah ||
      isChatterbox ||
      isKokoro ||
      isPocket ||
      isQwen3 ||
      isOrpheus ||
      isNeuTts
  );
  const isVoiceCloneEngine = $derived(isBerrah || isChatterbox || isPocket);
  const isMultilingualEngine = $derived(isSupertonic || isChatterbox || isQwen3);

  const availableLangs = $derived.by(() => {
    const supported = activeEngine?.languages;
    if (!supported || supported.length === 0) return MULTILINGUAL_LANGS;
    const set = new Set(supported);
    const filtered = MULTILINGUAL_LANGS.filter((l) => set.has(l.code));
    return filtered.length > 0 ? filtered : MULTILINGUAL_LANGS;
  });

  const engineVoices = $derived.by(() => {
    const all = studio.ttsCatalog?.voices ?? [];
    return all.filter((v) => v.engineId === studio.ttsSettings.engineId);
  });

  const selectedVoice = $derived.by(() => {
    return (
      engineVoices.find((v) => v.id === studio.ttsSettings.voiceId) ??
      engineVoices[0] ??
      null
    );
  });

  const engineInstalled = $derived(activeEngine?.installed ?? false);
  const voiceReady = $derived(selectedVoice?.downloaded ?? false);
  const canGenerate = $derived(
    Boolean(activeEngine?.available) &&
      engineInstalled &&
      voiceReady &&
      studio.ttsText.trim().length > 0 &&
      !studio.ttsSynthesizing &&
      !studio.ttsExporting
  );

  const filteredPiperVoices = $derived.by(() => {
    const list = (studio.ttsCatalog?.voices ?? []).filter((v) => v.engineId === 'piper');
    if (piperLangFilter === 'all') return list;
    return list.filter((v) => v.languageCode === piperLangFilter);
  });

  const activeEngineProgress = $derived.by(() => {
    const key =
      studio.ttsSettings.engineId === 'piper' ? 'piper-runtime' : studio.ttsSettings.engineId;
    return studio.ttsDownloadProgress[key] ?? null;
  });

  const selectedVoiceProgress = $derived(
    selectedVoice ? studio.ttsDownloadProgress[selectedVoice.id] ?? null : null
  );

  const activeLangObj = $derived.by(() => {
    return (
      availableLangs.find((l) => l.code === studio.ttsSettings.language) ?? availableLangs[0]
    );
  });

  const wordCount = $derived.by(() => {
    const trimmed = studio.ttsText.trim();
    if (!trimmed) return 0;
    return trimmed.split(/\s+/).length;
  });

  const estimatedSecs = $derived.by(() => {
    if (wordCount === 0) return 0;
    const wpm = 145 * Math.max(0.5, studio.ttsSettings.speed);
    return Math.max(1, Math.round((wordCount / wpm) * 60));
  });

  const filteredVersions = $derived.by(() => {
    const list = studio.ttsVersions;
    if (!pinnedOnly) return list;
    return list.filter((v) => v.pinned);
  });

  const activeVersionIdx = $derived.by(() => {
    if (!studio.activeTtsVersionId) return -1;
    return studio.ttsVersions.findIndex((v) => v.id === studio.activeTtsVersionId);
  });

  function insertSampleText() {
    if (isBerrah) {
      studio.setTtsText(
        'البارح كان عندي un rendez-vous مع le médecin، ووصلت معطلة حيت الطريق كانت عامرة. إيوا صافي، غدا نتلاقاو ف القهوة ونهضرو على هادشي.'
      );
      return;
    }
    const lang = isMultilingualEngine
      ? studio.ttsSettings.language
      : (selectedVoice?.languageCode ?? (studio.isEnglish ? 'en' : 'ar'));
    if (lang === 'ar') {
      studio.setTtsText(
        'مرحباً بكم في ساب كرافت، يمكنك الآن توليد تعليق صوتي عربي بجودة استوديو محلياً على جهازك دون اتصال بالإنترنت.'
      );
    } else if (lang === 'fr') {
      studio.setTtsText(
        'Bienvenue dans SubCraft. Vous pouvez générer une voix off hors ligne en qualité studio directement sur votre ordinateur.'
      );
    } else {
      studio.setTtsText(
        'Welcome to SubCraft. Generate studio voiceovers offline directly on your machine with full control over pacing, pitch, and versioned audio takes.'
      );
    }
  }

  const NATIVE_TAG_SUPPORT: Record<string, Set<string>> = {
    neutts: new Set([
      '[Happy]',
      '[Excited]',
      '[Sad]',
      '[Angry]',
      '[Shouting]',
      '[Scared]',
      '[Surprised]',
      '[Disgusted]',
      '[Calm]',
    ]),
    orpheus: new Set(['[Laughter]', '[Chuckle]', '[Sigh]', '[Gasp]', '[Cough]', '[Yawn]']),
    chatterbox: new Set(['[Whispering]', '[Laughter]', '[Chuckle]', '[Sigh]', '[Gasp]', '[Cough]']),
    berrah: new Set(['[Whispering]', '[Calm]', '[Shouting]', '[Angry]', '[Excited]']),
  };

  function isTagNativeForActiveEngine(tag: string): boolean {
    return NATIVE_TAG_SUPPORT[studio.ttsSettings.engineId]?.has(tag) ?? false;
  }

  function insertTag(tag: string) {
    const cur = studio.ttsText;
    const el = scriptTextareaEl;
    if (el && typeof el.selectionStart === 'number' && typeof el.selectionEnd === 'number') {
      const start = el.selectionStart;
      const end = el.selectionEnd;
      const before = cur.slice(0, start);
      const after = cur.slice(end);
      const lead = before.length > 0 && !/\s$/.test(before) ? ' ' : '';
      const trail = after.length === 0 || !/^\s/.test(after) ? ' ' : '';
      const insertion = `${lead}${tag}${trail}`;
      studio.setTtsText(`${before}${insertion}${after}`);
      const nextPos = before.length + insertion.length;
      requestAnimationFrame(() => {
        el.focus();
        el.setSelectionRange(nextPos, nextPos);
      });
    } else {
      const sep = cur.length > 0 && !cur.endsWith(' ') ? ' ' : '';
      studio.setTtsText(`${cur}${sep}${tag} `);
    }
    emotionMenuOpen = false;
  }

  function formatSpeed(bps: number): string {
    if (bps <= 0) return '';
    if (bps >= 1024 * 1024) return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
    return `${Math.round(bps / 1024)} KB/s`;
  }

  function basenameOf(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function beginTitleEdit() {
    if (!studio.activeTtsProject) return;
    titleDraft = studio.activeTtsProject.title;
    editingTitle = true;
  }

  async function commitTitleEdit() {
    editingTitle = false;
    const trimmed = titleDraft.trim();
    if (trimmed) {
      await studio.renameActiveTtsProject(trimmed);
    }
  }

  function stepAudioVersion(delta: number) {
    const list = studio.ttsVersions;
    if (list.length <= 1 || activeVersionIdx === -1) return;
    const nextIdx = activeVersionIdx + delta;
    if (nextIdx >= 0 && nextIdx < list.length) {
      void studio.selectTtsVersion(list[nextIdx].id);
    }
  }

  function beginVersionRename(verId: string, currentLabel: string) {
    editingVersionId = verId;
    versionLabelDraft = currentLabel;
  }

  async function commitVersionRename(verId: string) {
    editingVersionId = null;
    const trimmed = versionLabelDraft.trim();
    if (trimmed) {
      await studio.renameTtsVersion(verId, trimmed);
    }
  }

  function engineShortName(id?: string | null): string {
    switch (id) {
      case 'supertonic':
        return 'Supertonic 3';
      case 'berrah':
        return 'Berrah';
      case 'chatterbox':
        return 'Chatterbox';
      case 'qwen3':
        return 'Qwen3-TTS';
      case 'kokoro':
        return 'Kokoro-82M';
      case 'pocket':
        return 'Pocket TTS';
      case 'orpheus':
        return 'Orpheus 3B';
      case 'neutts':
        return 'NeuTTS-2E';
      case 'piper':
        return 'Piper';
      default:
        return id || 'TTS';
    }
  }
</script>

<!-- Full-Viewport 3-Zone Voiceover Studio (No Subtitling Rail) -->
<div class="flex-1 flex overflow-hidden min-h-0 bg-studio-light-bg dark:bg-studio-bg">
  <!-- ZONE 1: Start Rail — Voice & Engine Console (Right in RTL / Left in LTR) -->
  {#if studio.ttsSidebarOpen}
    <aside class="w-80 shrink-0 border-e border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome flex flex-col overflow-hidden">
      <!-- Roomy 2-Tab Rail Switcher -->
      <div class="shrink-0 p-2 border-b border-studio-light-border dark:border-studio-border grid grid-cols-2 gap-1 bg-studio-light-bg dark:bg-studio-bg text-[13px]">
        <button
          type="button"
          onclick={() => (railTab = 'controls')}
          class="h-8 px-2 rounded-lg font-medium flex items-center justify-center gap-2 transition-colors duration-150 {railTab === 'controls'
            ? 'studio-active-surface text-ink-light dark:text-ink'
            : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
        >
          <Sliders class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Voice' : 'الصوت'}</span>
        </button>

        <button
          type="button"
          onclick={() => (railTab = 'engines')}
          class="h-8 px-2 rounded-lg font-medium flex items-center justify-center gap-2 transition-colors duration-150 {railTab === 'engines'
            ? 'studio-active-surface text-ink-light dark:text-ink'
            : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
        >
          <Cpu class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Engines' : 'المحركات'}</span>
        </button>
      </div>

      <!-- Rail Content -->
      <div class="flex-1 overflow-y-auto p-4 space-y-5 text-[13px]">
        {#if railTab === 'controls'}
          <!-- Multi-Engine Selector -->
          <div class="space-y-2" use:clickOutside={() => (engineMenuOpen = false)}>
            <div class="flex items-center justify-between">
              <span class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                {studio.isEnglish ? 'Engine' : 'المحرك الصوتي'}
              </span>
              <button
                type="button"
                onclick={() => (railTab = 'engines')}
                class="text-xs font-medium text-brand-700 dark:text-brand-400 hover:underline transition-colors duration-150"
              >
                {studio.isEnglish ? 'Manage all' : 'إدارة الكل'}
              </button>
            </div>

            <div class="relative">
              <button
                type="button"
                onclick={() => {
                  langMenuOpen = false;
                  voiceMenuOpen = false;
                  engineMenuOpen = !engineMenuOpen;
                }}
                aria-expanded={engineMenuOpen}
                class="w-full px-3 py-2.5 rounded-xl border flex items-center justify-between gap-2.5 text-start transition-colors duration-150 {engineMenuOpen
                  ? 'border-brand-500/70 bg-studio-light-panel dark:bg-studio-elevated'
                  : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel hover:border-brand-500/45'}"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <span class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {engineInstalled
                    ? 'bg-brand-500/12 border-brand-500/25 text-brand-600 dark:text-brand-400'
                    : 'bg-warn/12 dark:bg-warn-dark/12 border-warn/30 dark:border-warn-dark/30 text-warn dark:text-warn-dark'}">
                    <Cpu class="w-4 h-4" strokeWidth={1.5} />
                  </span>
                  <div class="min-w-0">
                    <div class="font-medium text-ink-light dark:text-ink truncate">
                      {activeEngine ? (studio.isEnglish ? activeEngine.nameEn : activeEngine.nameAr) : 'Supertonic 3'}
                    </div>
                    <div class="text-xs flex items-center gap-1.5 mt-0.5">
                      {#if engineInstalled}
                        <span class="inline-flex items-center gap-1.5 text-brand-700 dark:text-brand-400 font-medium">
                          <span class="w-1.5 h-1.5 rounded-full bg-brand-500"></span>
                          {studio.isEnglish ? 'Installed' : 'مثبّت'}
                        </span>
                      {:else}
                        <span class="text-warn dark:text-warn-dark font-medium">
                          {studio.isEnglish ? 'Download needed' : 'يحتاج تحميل'}
                        </span>
                      {/if}
                      {#if activeEngine}
                        <bdi dir="ltr" class="font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                          · {(activeEngine.sampleRate / 1000).toFixed(1)} kHz
                        </bdi>
                      {/if}
                    </div>
                  </div>
                </div>
                <ChevronDown
                  class="w-4 h-4 shrink-0 transition-transform duration-150 {engineMenuOpen
                    ? 'rotate-180 text-brand-600 dark:text-brand-400'
                    : 'text-ink-light-muted dark:text-ink-muted'}"
                  strokeWidth={1.5}
                />
              </button>

              {#if engineMenuOpen && studio.ttsCatalog}
                <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl overflow-hidden z-40">
                  <div class="px-3 py-2 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg/70 dark:bg-studio-chrome/60 flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                    <span>{studio.isEnglish ? 'Select TTS engine' : 'اختر المحرك الصوتي'}</span>
                    <bdi dir="ltr" class="font-mono tabular-nums">{studio.ttsCatalog.engines.length}</bdi>
                  </div>
                  <div class="max-h-72 overflow-y-auto p-1.5 space-y-0.5">
                    {#each studio.ttsCatalog.engines as eng (eng.id)}
                      {@const isSel = studio.ttsSettings.engineId === eng.id}
                      <button
                        type="button"
                        disabled={!eng.available}
                        onclick={() => {
                          studio.selectTtsEngine(eng.id);
                          engineMenuOpen = false;
                        }}
                        class="w-full px-2.5 py-2 rounded-lg text-start flex items-start justify-between gap-2 text-[13px] transition-colors duration-150 disabled:opacity-45 disabled:cursor-not-allowed {isSel
                          ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                          : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink'}"
                      >
                        <div class="min-w-0">
                          <div class="truncate font-medium flex items-center gap-1.5">
                            <span class="truncate">{studio.isEnglish ? eng.nameEn : eng.nameAr}</span>
                            {#if isSel}
                              <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                            {/if}
                          </div>
                          <div class="text-xs text-ink-light-muted dark:text-ink-muted truncate mt-0.5">
                            {studio.isEnglish ? eng.taglineEn : eng.taglineAr}
                          </div>
                        </div>
                        <div class="shrink-0 font-mono text-xs tabular-nums">
                          {#if eng.installed}
                            <span class="studio-badge-brand">
                              {studio.isEnglish ? 'Ready' : 'جاهز'}
                            </span>
                          {:else}
                            <bdi dir="ltr" class="text-warn dark:text-warn-dark">
                              {eng.estimatedMb} MB
                            </bdi>
                          {/if}
                        </div>
                      </button>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          </div>

          <!-- Language Picker (Multilingual Engines) -->
          {#if isMultilingualEngine}
            <div class="space-y-2" use:clickOutside={() => (langMenuOpen = false)}>
              <span class="block font-medium text-ink-light-secondary dark:text-ink-secondary">
                {studio.isEnglish ? 'Spoken language' : 'لغة النطق'}
              </span>
              <div class="relative">
                <button
                  type="button"
                  onclick={() => {
                    engineMenuOpen = false;
                    voiceMenuOpen = false;
                    langMenuOpen = !langMenuOpen;
                  }}
                  aria-expanded={langMenuOpen}
                  class="w-full h-10 px-3 rounded-xl border flex items-center justify-between gap-2 text-start transition-colors duration-150 {langMenuOpen
                    ? 'border-brand-500/70 bg-studio-light-panel dark:bg-studio-elevated'
                    : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel hover:border-brand-500/45'}"
                >
                  <div class="flex items-center gap-2 min-w-0">
                    <Globe class="w-4 h-4 text-support dark:text-support-dark shrink-0" strokeWidth={1.5} />
                    <span class="font-medium text-ink-light dark:text-ink truncate">
                      {studio.isEnglish ? activeLangObj.en : activeLangObj.ar}
                    </span>
                    <bdi dir="ltr" class="studio-badge-support uppercase">
                      {activeLangObj.code}
                    </bdi>
                  </div>
                  <ChevronDown
                    class="w-4 h-4 shrink-0 transition-transform duration-150 {langMenuOpen
                      ? 'rotate-180 text-brand-600 dark:text-brand-400'
                      : 'text-ink-light-muted dark:text-ink-muted'}"
                    strokeWidth={1.5}
                  />
                </button>

                {#if langMenuOpen}
                  <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl overflow-hidden z-40">
                    <div class="max-h-56 overflow-y-auto p-1.5 space-y-0.5">
                      {#each availableLangs as l (l.code)}
                        {@const isSel = studio.ttsSettings.language === l.code}
                        <button
                          type="button"
                          onclick={() => {
                            studio.updateTtsSettings({ language: l.code });
                            langMenuOpen = false;
                          }}
                          class="w-full px-2.5 py-2 rounded-lg text-start flex items-center justify-between text-[13px] transition-colors duration-150 {isSel
                            ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                            : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink'}"
                        >
                          <div class="flex items-center gap-2">
                            <bdi dir="ltr" class="font-mono text-xs uppercase text-ink-light-muted dark:text-ink-muted w-6">{l.code}</bdi>
                            <span>{studio.isEnglish ? l.en : l.ar}</span>
                          </div>
                          {#if isSel}
                            <Check class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.75} />
                          {/if}
                        </button>
                      {/each}
                    </div>
                  </div>
                {/if}
              </div>
            </div>
          {/if}

          <!-- Voice Style OR Zero-Shot Voice Cloning Reference Picker -->
          {#if isVoiceCloneEngine}
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                  {isBerrah || isChatterbox
                    ? studio.isEnglish
                      ? 'Voice clone sample'
                      : 'عينة استنساخ الصوت واللهجة'
                    : studio.isEnglish
                      ? 'Voice clone sample'
                      : 'عينة استنساخ الصوت'}
                </span>
                {#if studio.ttsSettings.referenceAudioPath}
                  <button
                    type="button"
                    onclick={() => studio.updateTtsSettings({ referenceAudioPath: null })}
                    class="text-xs font-medium text-err dark:text-err-dark hover:underline"
                  >
                    {studio.isEnglish ? 'Use default' : 'الصوت الافتراضي'}
                  </button>
                {/if}
              </div>

              <div class="rounded-xl border p-3 space-y-2.5 {studio.ttsSettings.referenceAudioPath
                ? 'border-support/45 dark:border-support-dark/45 bg-support/10 dark:bg-support-dark/10'
                : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel'}">
                <div class="flex items-center gap-2.5 min-w-0">
                  <span class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {studio.ttsSettings.referenceAudioPath
                    ? 'bg-support/15 dark:bg-support-dark/15 border-support/30 dark:border-support-dark/30 text-support dark:text-support-dark'
                    : 'bg-studio-light-panel dark:bg-studio-elevated border-studio-light-border dark:border-studio-border text-ink-light-muted dark:text-ink-muted'}">
                    <FileAudio class="w-4 h-4" strokeWidth={1.5} />
                  </span>
                  <div class="min-w-0 flex-1">
                    <div class="font-medium text-ink-light dark:text-ink truncate">
                      {#if studio.ttsSettings.referenceAudioPath}
                        <bdi>{basenameOf(studio.ttsSettings.referenceAudioPath)}</bdi>
                      {:else if isBerrah}
                        {studio.isEnglish ? 'Auto-generated Darija voice' : 'صوت دارجة تلقائي'}
                      {:else}
                        {studio.isEnglish ? 'Built-in default voice' : 'الصوت الافتراضي المدمج'}
                      {/if}
                    </div>
                    <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                      {isBerrah
                        ? studio.isEnglish
                          ? 'Optional: pick a 5–15s clip to keep a consistent speaker voice'
                          : 'اختياري: اختر مقطعاً (5–15 ثانية) لتثبيت أو استنساخ صوت متحدث محدد'
                        : isChatterbox
                          ? studio.isEnglish
                            ? 'Pick a 5–15s clip to clone any speaker or Arabic dialect'
                            : 'اختر مقطعاً (5–15 ثانية) لاستنساخ نبرة أو لهجة أي متحدث'
                          : studio.isEnglish
                            ? 'Pick a 5–15s clean clip to clone any English voice'
                            : 'اختر مقطعاً واضحاً (5–15 ثانية) لاستنساخ أي صوت إنجليزي'}
                    </div>
                  </div>
                </div>

                <button
                  type="button"
                  onclick={() => void studio.pickTtsReferenceAudio()}
                  class="btn-support w-full h-8 px-3 rounded-lg text-xs font-medium flex items-center justify-center gap-2"
                >
                  <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
                  <span>
                    {studio.ttsSettings.referenceAudioPath
                      ? studio.isEnglish
                        ? 'Change reference clip'
                        : 'تغيير العينة الصوتية'
                      : studio.isEnglish
                        ? 'Choose reference audio'
                        : 'اختيار عينة صوتية للاستنساخ'}
                  </span>
                </button>
              </div>
            </div>
          {:else}
            <div class="space-y-2" use:clickOutside={() => (voiceMenuOpen = false)}>
              <span class="block font-medium text-ink-light-secondary dark:text-ink-secondary">
                {studio.isEnglish ? 'Voice style' : 'الصوت'}
              </span>

              <div class="relative">
                <button
                  type="button"
                  onclick={() => {
                    engineMenuOpen = false;
                    langMenuOpen = false;
                    voiceMenuOpen = !voiceMenuOpen;
                  }}
                  aria-expanded={voiceMenuOpen}
                  class="w-full px-3 py-2.5 rounded-xl border flex items-center justify-between gap-2.5 text-start transition-colors duration-150 {voiceMenuOpen
                    ? 'border-brand-500/70 bg-studio-light-panel dark:bg-studio-elevated'
                    : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel hover:border-brand-500/45'}"
                >
                  <div class="flex items-center gap-2.5 min-w-0">
                    <bdi dir="ltr" class="studio-badge-support shrink-0 w-7 text-center font-medium">
                      {selectedVoice?.gender === 'female' ? 'F' : 'M'}
                    </bdi>
                    <div class="min-w-0">
                      <div class="font-medium text-ink-light dark:text-ink truncate">
                        {selectedVoice
                          ? studio.isEnglish
                            ? selectedVoice.nameEn
                            : selectedVoice.nameAr
                          : studio.ttsSettings.voiceId}
                      </div>
                      <div class="text-xs flex items-center gap-1.5 mt-0.5">
                        {#if voiceReady}
                          <span class="inline-flex items-center gap-1.5 text-brand-700 dark:text-brand-400 font-medium">
                            <span class="w-1.5 h-1.5 rounded-full bg-brand-500"></span>
                            {studio.isEnglish ? 'Ready offline' : 'جاهز محلياً'}
                          </span>
                        {:else}
                          <span class="text-warn dark:text-warn-dark font-medium">
                            {studio.isEnglish ? 'Not downloaded' : 'غير محمّل'}
                          </span>
                        {/if}
                      </div>
                    </div>
                  </div>
                  <ChevronDown
                    class="w-4 h-4 shrink-0 transition-transform duration-150 {voiceMenuOpen
                      ? 'rotate-180 text-brand-600 dark:text-brand-400'
                      : 'text-ink-light-muted dark:text-ink-muted'}"
                    strokeWidth={1.5}
                  />
                </button>

                {#if voiceMenuOpen && engineVoices.length > 0}
                  <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl overflow-hidden z-40">
                    <div class="px-3 py-2 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg/70 dark:bg-studio-chrome/60 flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                      <span>{studio.isEnglish ? 'Select voice' : 'اختر الصوت'}</span>
                      <bdi dir="ltr" class="font-mono tabular-nums">{engineVoices.length}</bdi>
                    </div>
                    <div class="max-h-64 overflow-y-auto p-1.5 space-y-0.5">
                      {#each engineVoices as v (v.id)}
                        {@const isSel = studio.ttsSettings.voiceId === v.id}
                        <button
                          type="button"
                          onclick={() => {
                            studio.updateTtsSettings({ voiceId: v.id });
                            voiceMenuOpen = false;
                          }}
                          class="w-full px-2.5 py-2 rounded-lg text-start flex items-center justify-between gap-2 text-[13px] transition-colors duration-150 {isSel
                            ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                            : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink'}"
                        >
                          <div class="flex items-center gap-2 min-w-0">
                            <bdi dir="ltr" class="font-mono text-xs w-6 text-center rounded py-0.5 shrink-0 {isSel
                              ? 'bg-support/20 dark:bg-support-dark/20 text-support dark:text-support-dark'
                              : 'bg-studio-light-panel dark:bg-studio-bg text-ink-light-muted dark:text-ink-muted'}">
                              {v.gender === 'female' ? 'F' : 'M'}
                            </bdi>
                            <span class="truncate">{studio.isEnglish ? v.nameEn : v.nameAr}</span>
                          </div>
                          {#if isSel}
                            <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                          {:else if v.downloaded}
                            <span class="text-xs font-mono text-brand-700 dark:text-brand-400 shrink-0">
                              {studio.isEnglish ? 'Ready' : 'جاهز'}
                            </span>
                          {:else}
                            <bdi dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted shrink-0">
                              {v.engineId === 'piper' ? `${v.estimatedMb} MB` : 'Pack'}
                            </bdi>
                          {/if}
                        </button>
                      {/each}
                    </div>
                  </div>
                {/if}
              </div>
            </div>
          {/if}

          <!-- Berrah Tone Control Selector -->
          {#if isBerrah}
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                  {studio.isEnglish ? 'Delivery tone' : 'نبرة الأداء'}
                </span>
                <bdi dir="ltr" class="font-mono text-xs uppercase text-brand-700 dark:text-brand-400">
                  {studio.ttsSettings.emotion ?? 'neutral'}
                </bdi>
              </div>
              <div class="flex flex-wrap gap-1.5">
                {#each BERRAH_TONE_OPTIONS as toneOpt (toneOpt.id)}
                  {@const isSel = (studio.ttsSettings.emotion ?? 'neutral') === toneOpt.id}
                  <button
                    type="button"
                    onclick={() => studio.updateTtsSettings({ emotion: toneOpt.id })}
                    class="h-7 px-2.5 rounded-lg text-xs font-medium border transition-colors duration-150 {isSel
                      ? 'border-brand-600/50 dark:border-brand-500/50 bg-brand-500/14 text-brand-700 dark:text-brand-400'
                      : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel text-ink-light-secondary dark:text-ink-secondary hover:border-brand-500/40 hover:text-ink-light dark:hover:text-ink'}"
                  >
                    {studio.isEnglish ? toneOpt.en : toneOpt.ar}
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <!-- NeuTTS-2E 7-Emotion Selector -->
          {#if isNeuTts}
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                  {studio.isEnglish ? 'Emotion' : 'النبرة العاطفية'}
                </span>
                <bdi dir="ltr" class="font-mono text-xs uppercase text-brand-700 dark:text-brand-400">
                  {studio.ttsSettings.emotion ?? 'neutral'}
                </bdi>
              </div>
              <div class="flex flex-wrap gap-1.5">
                {#each NEUTTS_EMOTION_OPTIONS as emo (emo.id)}
                  {@const isSel = (studio.ttsSettings.emotion ?? 'neutral') === emo.id}
                  <button
                    type="button"
                    onclick={() => studio.updateTtsSettings({ emotion: emo.id })}
                    class="h-7 px-2.5 rounded-lg text-xs font-medium border transition-colors duration-150 {isSel
                      ? 'border-brand-600/50 dark:border-brand-500/50 bg-brand-500/14 text-brand-700 dark:text-brand-400'
                      : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel text-ink-light-secondary dark:text-ink-secondary hover:border-brand-500/40 hover:text-ink-light dark:hover:text-ink'}"
                  >
                    {studio.isEnglish ? emo.en : emo.ar}
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <!-- Voice Sliders -->
          <div class="rounded-xl bg-studio-light-bg dark:bg-studio-panel border border-studio-light-border dark:border-studio-border p-4 space-y-4">
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <label for="tts-p-speed" class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Speaking rate' : 'سرعة النطق'}
                </label>
                <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                  {studio.ttsSettings.speed.toFixed(2)}x
                </bdi>
              </div>
              <RangeSlider
                id="tts-p-speed"
                min={0.5}
                max={2.0}
                step={0.05}
                value={studio.ttsSettings.speed}
                oninput={(v) => studio.updateTtsSettings({ speed: v })}
              />
            </div>

            <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
              <div class="flex items-center justify-between">
                <label for="tts-p-pitch" class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Pitch shift' : 'طبقة الصوت'}
                </label>
                <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                  {studio.ttsSettings.pitchSemitones > 0 ? '+' : ''}{studio.ttsSettings.pitchSemitones.toFixed(1)} st
                </bdi>
              </div>
              <RangeSlider
                id="tts-p-pitch"
                min={-6}
                max={6}
                step={0.5}
                value={studio.ttsSettings.pitchSemitones}
                oninput={(v) => studio.updateTtsSettings({ pitchSemitones: v })}
              />
            </div>

            {#if isSupertonic || isBerrah}
              <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
                <div class="flex items-center justify-between">
                  <label for="tts-p-steps" class="font-medium text-ink-light dark:text-ink">
                    {isBerrah
                      ? studio.isEnglish
                        ? 'Diffusion steps'
                        : 'خطوات التوليد'
                      : studio.isEnglish
                        ? 'Quality steps'
                        : 'خطوات النقاء'}
                  </label>
                  <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                    {studio.ttsSettings.qualitySteps}
                  </bdi>
                </div>
                <RangeSlider
                  id="tts-p-steps"
                  min={isBerrah ? 4 : 3}
                  max={isBerrah ? 20 : 15}
                  step={1}
                  value={studio.ttsSettings.qualitySteps}
                  oninput={(v) => studio.updateTtsSettings({ qualitySteps: v })}
                />
                <p class="text-xs text-ink-light-muted dark:text-ink-muted">
                  {isBerrah
                    ? studio.isEnglish
                      ? '6 faster · 10 recommended · 15–20 highest detail'
                      : '6 أسرع · 10 موصى به · 15–20 أعلى تفاصيل'
                    : studio.isEnglish
                      ? '5 fastest · 8 balanced · 12–15 highest clarity'
                      : '5 أسرع · 8 متوازن · 12–15 أعلى نقاء'}
                </p>
              </div>
            {/if}

            {#if !isSupertonic && !isKokoro}
              <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
                <div class="flex items-center justify-between">
                  <label for="tts-p-noise" class="font-medium text-ink-light dark:text-ink">
                    {isBerrah
                      ? studio.isEnglish
                        ? 'CFG guidance'
                        : 'قوة التوجيه (CFG)'
                      : isChatterbox
                        ? studio.isEnglish
                          ? 'Emotion exaggeration'
                          : 'شدة التعبير العاطفي'
                        : isPocket || isQwen3 || isOrpheus || isNeuTts
                          ? studio.isEnglish
                            ? 'Sampling temperature'
                            : 'درجة التنوع الصوتي'
                          : studio.isEnglish
                            ? 'Expressiveness'
                            : 'الحيوية والتعبير'}
                  </label>
                  <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                    {isBerrah
                      ? (1.0 + studio.ttsSettings.noiseScale * 2.0).toFixed(2)
                      : isChatterbox || isPocket || isQwen3 || isOrpheus || isNeuTts
                        ? studio.ttsSettings.noiseScale.toFixed(2)
                        : `${Math.round(studio.ttsSettings.noiseScale * 100)}%`}
                  </bdi>
                </div>
                <RangeSlider
                  id="tts-p-noise"
                  min={0.2}
                  max={1.0}
                  step={0.05}
                  value={studio.ttsSettings.noiseScale}
                  oninput={(v) => studio.updateTtsSettings({ noiseScale: v })}
                />
                {#if isBerrah}
                  <p class="text-xs text-ink-light-muted dark:text-ink-muted">
                    {studio.isEnglish
                      ? '1.50 diverse · 2.00 recommended · 2.50+ stricter prompt match'
                      : '1.50 تنوع أكبر · 2.00 موصى به · 2.50+ التزام أدق بالنص'}
                  </p>
                {:else if isChatterbox}
                  <p class="text-xs text-ink-light-muted dark:text-ink-muted">
                    {studio.isEnglish
                      ? '0.30 calm · 0.50 natural · 0.75+ expressive'
                      : '0.30 هادئ · 0.50 طبيعي · 0.75+ تعبيري ودرامي'}
                  </p>
                {/if}
              </div>
            {/if}

            <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-2">
              <div class="flex items-center justify-between">
                <label for="tts-p-pause" class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Sentence pause' : 'وقفة بين الجمل'}
                </label>
                <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                  {studio.ttsSettings.sentenceSilence.toFixed(2)}s
                </bdi>
              </div>
              <RangeSlider
                id="tts-p-pause"
                min={0}
                max={1.5}
                step={0.05}
                value={studio.ttsSettings.sentenceSilence}
                oninput={(v) => studio.updateTtsSettings({ sentenceSilence: v })}
              />
            </div>
          </div>

          <!-- Studio DSP Mastering Card -->
          <div class="rounded-xl bg-studio-light-bg dark:bg-studio-panel border border-studio-light-border dark:border-studio-border p-4 space-y-3">
            <label class="flex items-start gap-2.5 cursor-pointer">
              <input
                type="checkbox"
                checked={studio.ttsSettings.applyEnhance}
                onchange={(e) =>
                  studio.updateTtsSettings({ applyEnhance: e.currentTarget.checked })}
                class="mt-1 rounded"
              />
              <div class="space-y-0.5">
                <div class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Master with studio DSP' : 'تحسين الناتج بمعالج الاستوديو'}
                </div>
                <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                  {studio.isEnglish ? 'Normalizes to' : 'موازنة الصوت إلى'}
                  <bdi dir="ltr" class="font-mono tabular-nums">{studio.enhanceParams.targetLufs.toFixed(0)} LUFS</bdi>
                  {studio.isEnglish ? 'with compressor and limiter' : 'مع ضاغط ومحدّد قمم'}
                </div>
              </div>
            </label>

            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="btn-secondary w-full h-8 px-3 rounded-lg text-xs font-medium flex items-center justify-center gap-2"
            >
              <AudioWaveform class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'DSP settings' : 'إعدادات التحسين'}</span>
            </button>
          </div>

          <button
            type="button"
            onclick={() => studio.resetTtsSettings()}
            class="w-full h-8 px-3 rounded-lg text-xs font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center justify-center gap-2 transition-colors duration-150"
          >
            <RotateCcw class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
            <span>{studio.isEnglish ? 'Reset voice sliders' : 'إعادة ضبط الإعدادات'}</span>
          </button>
        {:else}
          <!-- Rail Tab 2: Multi-Engine Manager & Piper Voices -->
          <div class="space-y-4">
            <div class="font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Offline neural TTS engines' : 'محركات الصوت المحلية'}
            </div>

            {#if studio.ttsCatalog}
              <div class="space-y-2">
                {#each studio.ttsCatalog.engines as eng (eng.id)}
                  {@const progKey = eng.id === 'piper' ? 'piper-runtime' : eng.id}
                  {@const prog = studio.ttsDownloadProgress[progKey] ?? studio.ttsDownloadProgress[eng.id]}
                  <div class="rounded-xl border p-3 space-y-2 transition-colors duration-150 {studio.ttsSettings.engineId === eng.id
                    ? 'border-brand-600/50 dark:border-brand-500/50 bg-brand-500/8'
                    : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel'}">
                    <div class="flex items-start justify-between gap-2">
                      <div class="min-w-0 flex-1">
                        <div class="font-medium text-ink-light dark:text-ink flex items-center gap-2 flex-wrap">
                          <span>{studio.isEnglish ? eng.nameEn : eng.nameAr}</span>
                          {#if eng.supportsArabic}
                            <bdi dir="ltr" class="font-mono text-xs text-ok dark:text-ok-dark">AR</bdi>
                          {/if}
                          {#if eng.supportsVoiceCloning}
                            <span class="text-xs text-ink-light-muted dark:text-ink-muted">
                              {studio.isEnglish ? 'Clone' : 'استنساخ'}
                            </span>
                          {/if}
                        </div>
                        <div class="text-xs text-ink-light-muted dark:text-ink-muted mt-0.5 leading-[1.55]">
                          {studio.isEnglish ? eng.taglineEn : eng.taglineAr}
                        </div>
                        <div dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted mt-1">
                          {eng.estimatedMb} MB · {(eng.sampleRate / 1000).toFixed(1)} kHz
                        </div>
                      </div>

                      <div class="flex items-center gap-1 shrink-0">
                        {#if eng.installed}
                          <button
                            type="button"
                            onclick={() => {
                              studio.selectTtsEngine(eng.id);
                              railTab = 'controls';
                            }}
                            class="h-8 px-2.5 rounded-lg text-xs font-medium {studio.ttsSettings.engineId === eng.id
                              ? 'btn-primary'
                              : 'btn-secondary'}"
                          >
                            {studio.ttsSettings.engineId === eng.id
                              ? studio.isEnglish
                                ? 'Active'
                                : 'نشط'
                              : studio.isEnglish
                                ? 'Use'
                                : 'استخدام'}
                          </button>
                          <button
                            type="button"
                            onclick={() => void studio.deleteTtsEngine(eng.id)}
                            class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
                            title={studio.isEnglish ? 'Remove engine files' : 'حذف ملفات المحرك'}
                            aria-label="Delete engine"
                          >
                            <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                          </button>
                        {:else if prog}
                          <button
                            type="button"
                            disabled={studio.ttsCancelling[progKey]}
                            onclick={() => void studio.cancelTtsDownload(progKey)}
                            class="h-8 px-2.5 rounded-lg text-xs font-medium bg-err/10 dark:bg-err-dark/15 hover:bg-err dark:hover:bg-err-dark text-err dark:text-err-dark hover:text-white transition-colors duration-150"
                          >
                            {studio.isEnglish ? 'Cancel' : 'إلغاء'}
                          </button>
                        {:else}
                          <button
                            type="button"
                            onclick={() => void studio.installTtsEngine(eng.id)}
                            class="btn-primary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5"
                          >
                            <Download class="w-4 h-4" strokeWidth={1.5} />
                            <span>{studio.isEnglish ? 'Install' : 'تحميل'}</span>
                          </button>
                        {/if}
                      </div>
                    </div>

                    {#if prog}
                      <div class="space-y-1">
                        <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-bg">
                          <div
                            class="studio-progress-fill bg-brand-500"
                            style="transform: scaleX({Math.max(0.04, Math.min(1, prog.percent / 100))})"
                          ></div>
                        </div>
                        <div dir="ltr" class="flex items-center justify-between text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                          <span>{formatBytes(prog.downloadedBytes)} / {formatBytes(prog.totalBytes)}</span>
                          <span>{Math.round(prog.percent)}% {formatSpeed(prog.speedBps)}</span>
                        </div>
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}

            <!-- Piper Individual Voice Manager -->
            {#if studio.ttsSettings.engineId === 'piper'}
              <div class="pt-3 border-t border-studio-light-border dark:border-studio-border space-y-3">
                <div class="flex items-center justify-between">
                  <span class="font-medium text-ink-light-secondary dark:text-ink-secondary">
                    {studio.isEnglish ? 'Piper voices' : 'أصوات Piper'}
                  </span>
                  <div class="flex items-center gap-1">
                    {#each [
                      { id: 'all', label: 'All' },
                      { id: 'ar', label: 'AR' },
                      { id: 'en', label: 'EN' },
                      { id: 'fr', label: 'FR' },
                    ] as tab (tab.id)}
                      <button
                        type="button"
                        onclick={() => (piperLangFilter = tab.id as 'all' | 'ar' | 'en' | 'fr')}
                        class="h-7 px-2 rounded-md font-mono text-xs font-medium transition-colors duration-150 {piperLangFilter === tab.id
                          ? 'studio-active-surface text-ink-light dark:text-ink'
                          : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink'}"
                      >
                        {tab.label}
                      </button>
                    {/each}
                  </div>
                </div>

                {#each filteredPiperVoices as v (v.id)}
                  {@const prog = studio.ttsDownloadProgress[v.id]}
                  <div class="rounded-xl border p-3 border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel">
                    <div class="flex items-center justify-between gap-2">
                      <div class="min-w-0">
                        <div class="font-medium text-ink-light dark:text-ink truncate">
                          {studio.isEnglish ? v.nameEn : v.nameAr}
                        </div>
                        <div dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                          {v.downloaded ? formatBytes(v.sizeBytes) : `${v.estimatedMb} MB`}
                        </div>
                      </div>
                      {#if v.downloaded}
                        <div class="flex items-center gap-1 shrink-0">
                          <button
                            type="button"
                            onclick={() => {
                              studio.updateTtsSettings({ voiceId: v.id });
                              railTab = 'controls';
                            }}
                            class="btn-secondary h-7 px-2.5 rounded-md text-xs font-medium"
                          >
                            {studio.isEnglish ? 'Use' : 'اختيار'}
                          </button>
                          <button
                            type="button"
                            onclick={() => void studio.deleteTtsVoice(v.id)}
                            class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark"
                            aria-label="Delete voice"
                          >
                            <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                          </button>
                        </div>
                      {:else if prog}
                        <button
                          type="button"
                          onclick={() => void studio.cancelTtsDownload(v.id)}
                          class="h-7 px-2 rounded-md text-xs font-mono tabular-nums bg-err/10 text-err dark:text-err-dark"
                        >
                          {Math.round(prog.percent)}%
                        </button>
                      {:else}
                        <button
                          type="button"
                          onclick={() => void studio.downloadTtsVoice(v.id)}
                          class="btn-primary h-7 px-2.5 rounded-md text-xs font-medium"
                        >
                          {studio.isEnglish ? 'Get' : 'تحميل'}
                        </button>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </aside>
  {/if}

  <!-- ZONE 2: Center Writing & Audition Stage -->
  <div class="flex-1 flex flex-col overflow-hidden min-w-0">
    <!-- Quiet Context Bar (No Redundant Projects Back Button) -->
    <div class="h-12 shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome px-5 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3 min-w-0 flex-1">
        <span class="w-7 h-7 rounded-lg bg-support/12 dark:bg-support-dark/12 border border-support/25 dark:border-support-dark/25 text-support dark:text-support-dark flex items-center justify-center shrink-0">
          <Volume2 class="w-4 h-4" strokeWidth={1.5} />
        </span>

        {#if editingTitle && studio.activeTtsProject}
          <div class="flex items-center gap-2 max-w-xs flex-1">
            <input
              type="text"
              bind:value={titleDraft}
              dir="auto"
              onkeydown={(e) => {
                if (e.key === 'Enter') void commitTitleEdit();
                else if (e.key === 'Escape') editingTitle = false;
              }}
              class="flex-1 min-w-0 h-8 px-2 rounded-md bg-studio-light-bg dark:bg-studio-bg border border-brand-500 text-[13px] font-medium text-ink-light dark:text-ink focus:outline-none select-text"
            />
            <button
              type="button"
              onclick={() => void commitTitleEdit()}
              class="btn-primary h-8 w-8 rounded-md flex items-center justify-center"
              aria-label="Save title"
            >
              <Check class="w-4 h-4" strokeWidth={1.5} />
            </button>
            <button
              type="button"
              onclick={() => (editingTitle = false)}
              class="btn-secondary h-8 w-8 rounded-md flex items-center justify-center"
              aria-label="Cancel title edit"
            >
              <X class="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        {:else}
          <div class="flex items-center gap-2 min-w-0">
            <h1 class="text-[15px] font-medium text-ink-light dark:text-ink truncate">
              <bdi>
                {studio.activeTtsProject
                  ? studio.activeTtsProject.title
                  : studio.isEnglish
                    ? 'Voiceover studio'
                    : 'استوديو التعليق الصوتي'}
              </bdi>
            </h1>
            {#if studio.activeTtsProject}
              <button
                type="button"
                onclick={beginTitleEdit}
                class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated shrink-0 transition-colors duration-150"
                title={studio.isEnglish ? 'Rename project' : 'إعادة التسمية'}
                aria-label="Rename project"
              >
                <Pencil class="w-4 h-4" strokeWidth={1.5} />
              </button>
            {/if}
          </div>
        {/if}

        <div class="hidden sm:flex items-center gap-1.5 text-xs shrink-0 text-ink-light-muted dark:text-ink-muted">
          {#if studio.ttsAutoSaveFlash}
            <Save class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
            <span class="text-brand-700 dark:text-brand-400">{studio.isEnglish ? 'Saved' : 'تم الحفظ'}</span>
          {:else if studio.activeTtsProject}
            <span class="w-1.5 h-1.5 rounded-full bg-ok dark:bg-ok-dark"></span>
            <span>{studio.isEnglish ? 'Saved' : 'محفوظ'}</span>
          {/if}
        </div>
      </div>

      <div class="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onclick={() => void studio.createNewTtsProject()}
          class="btn-secondary h-8 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2"
        >
          <FilePlus2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span class="hidden sm:inline">{studio.isEnglish ? 'New voiceover' : 'تعليق جديد'}</span>
        </button>

        <button
          type="button"
          onclick={() => (takesDockOpen = !takesDockOpen)}
          class="h-8 px-3 rounded-lg text-[13px] font-medium border flex items-center gap-2 transition-colors duration-150 {takesDockOpen
            ? 'border-brand-600/35 dark:border-brand-500/35 bg-brand-500/10 text-brand-700 dark:text-brand-400'
            : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
          title={studio.isEnglish ? 'Toggle audio takes history' : 'إظهار أو إخفاء سجل النسخ الصوتية'}
        >
          <History class="w-4 h-4" strokeWidth={1.5} />
          <span class="hidden md:inline">{studio.isEnglish ? 'Takes' : 'النسخ'}</span>
          <bdi dir="ltr" class="font-mono text-xs tabular-nums">
            {studio.ttsVersions.length}
          </bdi>
        </button>
      </div>
    </div>

    <!-- Main Scrollable Stage Body -->
    <div class="flex-1 overflow-y-auto p-6">
      <div class="max-w-4xl w-full h-full mx-auto flex flex-col gap-4 animate-studio-enter">
        <!-- Engine Setup Banner (Shown Only When Active Engine/Voice Isn't Installed) -->
        {#if !engineInstalled || !voiceReady}
          <div class="rounded-xl border border-brand-600/35 dark:border-brand-500/35 bg-brand-500/8 p-4 space-y-3 text-[13px] shrink-0">
            {#if isPackEngine}
              <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                <div class="space-y-1">
                  <div class="font-medium text-ink-light dark:text-ink">
                    {#if isBerrah}
                      {studio.isEnglish
                        ? 'Download Berrah — Moroccan Darija (VoxCPM2 2B · 48 kHz · Voice Cloning)'
                        : 'تحميل نموذج برّاح للدارجة المغربية (VoxCPM2 2B · 48 kHz · استنساخ صوتي)'}
                    {:else if isChatterbox}
                      {studio.isEnglish
                        ? 'Download Chatterbox Multilingual (0.5B Q4 ONNX · 24 kHz · Arabic & Voice Cloning)'
                        : 'تحميل Chatterbox Multilingual المحلي (24 kHz · عربي واستنساخ الأصوات واللهجات)'}
                    {:else if isQwen3}
                      {studio.isEnglish
                        ? 'Download Qwen3-TTS 0.6B (Q4 ONNX · 24 kHz · 7 Voices · 10 Languages)'
                        : 'تحميل Qwen3-TTS 0.6B المحلي (24 kHz · 7 أصوات استوديو · 10 لغات)'}
                    {:else if isKokoro}
                      {studio.isEnglish
                        ? 'Download Kokoro-82M (Q8 ONNX · 24 kHz · 12 Voices)'
                        : 'تحميل Kokoro-82M المحلي (24 kHz · 12 صوتاً طبيعياً)'}
                    {:else if isPocket}
                      {studio.isEnglish
                        ? 'Download Kyutai Pocket TTS (100M INT8 ONNX · 24 kHz · CPU Voice Cloning)'
                        : 'تحميل Kyutai Pocket TTS المحلي (24 kHz · استنساخ صوتي خفيف على CPU)'}
                    {:else if isOrpheus}
                      {studio.isEnglish
                        ? 'Download Orpheus 3B (Q4 ONNX · 24 kHz · 8 Expressive Voices)'
                        : 'تحميل Orpheus 3B المحلي (24 kHz · 8 أصوات إنجليزية تعبيرية)'}
                    {:else if isNeuTts}
                      {studio.isEnglish
                        ? 'Download NeuTTS-2E (INT8 ONNX · 24 kHz · 4 Voices · 7 Emotions)'
                        : 'تحميل NeuTTS-2E المحلي (24 kHz · 4 أصوات إنجليزية مع 7 مشاعر)'}
                    {:else}
                      {studio.isEnglish
                        ? 'Download Supertonic 3 (44.1 kHz · Arabic and 30 languages)'
                        : 'تحميل نموذج Supertonic 3 المحلي (44.1 kHz · العربية و30 لغة)'}
                    {/if}
                  </div>
                  <p class="text-xs text-ink-light-secondary dark:text-ink-secondary leading-[1.6]">
                    {#if isBerrah}
                      {studio.isEnglish
                        ? 'One-time 9.10 GB VoxCPM2 checkpoint (kuln4/berrah) fine-tuned for conversational Moroccan Darija with French code-switching, 48 kHz audio, tone control, and zero-shot voice cloning'
                        : 'تحميل لمرة واحدة بحجم 9.10 GB لنموذج kuln4/berrah (VoxCPM2 2B) المدرّب على الدارجة المغربية مع الفرنسية بجودة 48 kHz مع التحكم بالنبرة واستنساخ الصوت'}
                    {:else if isChatterbox}
                      {studio.isEnglish
                        ? 'One-time 1.56 GB Q4 ONNX download supporting 23 languages, emotion exaggeration, and zero-shot voice cloning from any audio clip'
                        : 'تحميل لمرة واحدة بحجم 1.56 GB يشمل نماذج ONNX Q4 لدعم العربية و22 لغة مع استنساخ أي صوت أو لهجة من عينة صوتية'}
                    {:else if isQwen3}
                      {studio.isEnglish
                        ? 'One-time 856 MB CPU-native Q8/Q4 ONNX download with Qwen3 28-layer Talker, Code Predictor, 12 Hz speech codec decoder, and 7 built-in studio voices'
                        : 'تحميل لمرة واحدة بحجم 856 MB يشمل نماذج Qwen3-TTS 0.6B CPU Q8 ومرمّز الصوت 12 Hz مع 7 أصوات استوديو و10 لغات عالمية'}
                    {:else if isKokoro}
                      {studio.isEnglish
                        ? 'One-time 99 MB Q8 ONNX download with 12 studio voices across English (US/UK), French, Spanish, Italian, and Portuguese'
                        : 'تحميل لمرة واحدة بحجم 99 MB يشمل نموذج Kokoro-82M Q8 و12 صوتاً استوديو للإنجليزية والفرنسية والإسبانية والإيطالية والبرتغالية'}
                    {:else if isPocket}
                      {studio.isEnglish
                        ? 'One-time 147 MB INT8 ONNX download with 5 flow-matching & Mimi codec models for fast CPU English zero-shot voice cloning'
                        : 'تحميل لمرة واحدة بحجم 147 MB يشمل نماذج Pocket TTS INT8 مع استنساخ صوتي فوري للإنجليزية من أي عينة صوتية'}
                    {:else if isOrpheus}
                      {studio.isEnglish
                        ? 'One-time 3.08 GB Q4 ONNX download (Llama 3.2 3B + SNAC 24 kHz decoder) with 8 expressive English voices and inline tags like <laugh> and <sigh>'
                        : 'تحميل لمرة واحدة بحجم 3.08 GB يشمل Llama 3.2 3B Q4 ومرمّز SNAC 24 kHz مع 8 أصوات إنجليزية تعبيرية ووسوم ضحك وتنهد'}
                    {:else if isNeuTts}
                      {studio.isEnglish
                        ? 'One-time 508 MB INT8 ONNX download (236M Qwen3 backbone + NeuCodec 24 kHz decoder) with 4 English speakers and 7 controllable emotions'
                        : 'تحميل لمرة واحدة بحجم 508 MB يشمل نموذج NeuTTS-2E INT8 ومرمّز NeuCodec 24 kHz مع 4 أصوات إنجليزية و7 مشاعر تفاعلية'}
                    {:else}
                      {studio.isEnglish
                        ? 'One-time 401 MB download with 4 ONNX models and 10 studio voice styles (M1–M5, F1–F5)'
                        : 'تحميل لمرة واحدة بحجم 401 MB يشمل نماذج ONNX و10 أصوات استوديو (M1–M5 و F1–F5)'}
                    {/if}
                  </p>
                </div>

                {#if !activeEngineProgress}
                  <button
                    type="button"
                    onclick={() => void studio.installTtsEngine(studio.ttsSettings.engineId)}
                    class="btn-primary h-9 px-4 rounded-lg text-[13px] font-medium flex items-center justify-center gap-2 shrink-0"
                  >
                    <Download class="w-4 h-4" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Download engine' : 'تحميل المحرك'}</span>
                  </button>
                {/if}
              </div>

              {#if activeEngineProgress}
                <div class="space-y-2 pt-1">
                  <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-panel">
                    <div
                      class="studio-progress-fill bg-brand-500"
                      style="transform: scaleX({Math.max(0.03, Math.min(1, activeEngineProgress.percent / 100))})"
                    ></div>
                  </div>
                  <div class="flex items-center justify-between text-xs text-ink-light-secondary dark:text-ink-secondary">
                    <bdi dir="ltr" class="font-mono tabular-nums">
                      {formatBytes(activeEngineProgress.downloadedBytes)} / {formatBytes(activeEngineProgress.totalBytes)} · {Math.round(activeEngineProgress.percent)}% {formatSpeed(activeEngineProgress.speedBps)}
                    </bdi>
                    <button
                      type="button"
                      disabled={studio.ttsCancelling[studio.ttsSettings.engineId]}
                      onclick={() => void studio.cancelTtsDownload(studio.ttsSettings.engineId)}
                      class="text-err dark:text-err-dark font-medium hover:underline"
                    >
                      {studio.isEnglish ? 'Cancel' : 'إلغاء'}
                    </button>
                  </div>
                </div>
              {/if}
            {:else}
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Piper offline setup required' : 'تجهيز محرك Piper المحلي'}
              </div>
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div class="rounded-lg bg-studio-light-chrome dark:bg-studio-panel border border-studio-light-border dark:border-studio-border p-3 space-y-2">
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-medium text-ink-light dark:text-ink">
                      1. {studio.isEnglish ? 'Piper engine' : 'محرك Piper'}
                    </span>
                    {#if engineInstalled}
                      <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark shrink-0" strokeWidth={1.5} />
                    {:else}
                      <bdi dir="ltr" class="font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted">24 MB</bdi>
                    {/if}
                  </div>
                  {#if !engineInstalled}
                    {#if activeEngineProgress}
                      <div class="space-y-1">
                        <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-bg">
                          <div
                            class="studio-progress-fill bg-brand-500"
                            style="transform: scaleX({Math.max(0.04, Math.min(1, activeEngineProgress.percent / 100))})"
                          ></div>
                        </div>
                        <div class="flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                          <bdi dir="ltr" class="font-mono tabular-nums">{Math.round(activeEngineProgress.percent)}%</bdi>
                          <button type="button" onclick={() => void studio.cancelTtsDownload('piper-runtime')} class="text-err dark:text-err-dark font-medium hover:underline">
                            {studio.isEnglish ? 'Cancel' : 'إلغاء'}
                          </button>
                        </div>
                      </div>
                    {:else}
                      <button
                        type="button"
                        onclick={() => void studio.installTtsEngine('piper')}
                        class="btn-primary w-full h-8 px-3 rounded-lg text-xs font-medium flex items-center justify-center gap-2"
                      >
                        <Download class="w-4 h-4" strokeWidth={1.5} />
                        <span>{studio.isEnglish ? 'Install Piper' : 'تثبيت Piper'}</span>
                      </button>
                    {/if}
                  {/if}
                </div>

                <div class="rounded-lg bg-studio-light-chrome dark:bg-studio-panel border border-studio-light-border dark:border-studio-border p-3 space-y-2">
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-medium text-ink-light dark:text-ink truncate">
                      2. {selectedVoice ? (studio.isEnglish ? selectedVoice.nameEn : selectedVoice.nameAr) : 'Voice'}
                    </span>
                    {#if voiceReady}
                      <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark shrink-0" strokeWidth={1.5} />
                    {:else if selectedVoice}
                      <bdi dir="ltr" class="font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted shrink-0">
                        {selectedVoice.estimatedMb} MB
                      </bdi>
                    {/if}
                  </div>
                  {#if !voiceReady && selectedVoice}
                    {#if selectedVoiceProgress}
                      <div class="space-y-1">
                        <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-bg">
                          <div
                            class="studio-progress-fill bg-brand-500"
                            style="transform: scaleX({Math.max(0.04, Math.min(1, selectedVoiceProgress.percent / 100))})"
                          ></div>
                        </div>
                        <div class="flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                          <bdi dir="ltr" class="font-mono tabular-nums">{Math.round(selectedVoiceProgress.percent)}%</bdi>
                          <button type="button" onclick={() => void studio.cancelTtsDownload(selectedVoice.id)} class="text-err dark:text-err-dark font-medium hover:underline">
                            {studio.isEnglish ? 'Cancel' : 'إلغاء'}
                          </button>
                        </div>
                      </div>
                    {:else}
                      <button
                        type="button"
                        onclick={() => void studio.downloadTtsVoice(selectedVoice.id)}
                        class="btn-primary w-full h-8 px-3 rounded-lg text-xs font-medium flex items-center justify-center gap-2"
                      >
                        <Download class="w-4 h-4" strokeWidth={1.5} />
                        <span>{studio.isEnglish ? 'Download voice' : 'تحميل الصوت'}</span>
                      </button>
                    {/if}
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        {/if}

        <!-- Primary Amiri Script Writing Canvas -->
        <div class="flex-1 flex flex-col rounded-2xl border border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-panel min-h-[280px]">
          <div class="px-5 py-3 border-b border-studio-light-border dark:border-studio-border flex flex-wrap items-center justify-between gap-2 text-[13px] relative z-20">
            <div class="flex items-center gap-2 flex-wrap">
              <span class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Script' : 'نص التعليق الصوتي'}
              </span>
              {#if activeEngine}
                <span class="studio-badge-brand">
                  {engineShortName(activeEngine.id)}
                </span>
              {/if}
              {#if selectedVoice && !isVoiceCloneEngine}
                <span class="studio-badge-support">
                  {studio.isEnglish ? selectedVoice.nameEn : selectedVoice.nameAr}
                </span>
              {/if}

              <!-- Emotions & Vocal Cues Insertion Dropdown -->
              <div class="relative" use:clickOutside={() => (emotionMenuOpen = false)}>
                <button
                  type="button"
                  onclick={() => (emotionMenuOpen = !emotionMenuOpen)}
                  aria-expanded={emotionMenuOpen}
                  class="h-7 px-2.5 rounded-lg border text-xs font-medium flex items-center gap-1.5 transition-colors duration-150 {emotionMenuOpen
                    ? 'border-brand-500/70 bg-brand-500/12 text-brand-700 dark:text-brand-400'
                    : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg text-ink-light-secondary dark:text-ink-secondary hover:border-brand-500/45 hover:text-ink-light dark:hover:text-ink'}"
                >
                  <Smile class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Insert emotion' : 'إدراج مشاعر'}</span>
                  <ChevronDown
                    class="w-4 h-4 shrink-0 transition-transform duration-150 {emotionMenuOpen
                      ? 'rotate-180 text-brand-600 dark:text-brand-400'
                      : 'text-ink-light-muted dark:text-ink-muted'}"
                    strokeWidth={1.5}
                  />
                </button>

                {#if emotionMenuOpen}
                  <div class="studio-popover absolute start-0 mt-2 w-72 rounded-xl overflow-hidden z-40">
                    <div class="px-3 py-2 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg/70 dark:bg-studio-chrome/60 flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                      <span>{studio.isEnglish ? 'Click to insert at cursor' : 'اضغط للإدراج عند المؤشر'}</span>
                      <bdi dir="ltr" class="font-mono">[Tag]</bdi>
                    </div>
                    <div class="max-h-72 overflow-y-auto p-2 space-y-3">
                      {#each SCRIPT_EMOTION_GROUPS as grp (grp.groupEn)}
                        <div class="space-y-1">
                          <div class="px-2 text-xs font-medium text-ink-light-muted dark:text-ink-muted">
                            {studio.isEnglish ? grp.groupEn : grp.groupAr}
                          </div>
                          <div class="grid grid-cols-1 gap-0.5">
                            {#each grp.items as item (item.tag)}
                              {@const isNative = isTagNativeForActiveEngine(item.tag)}
                              <button
                                type="button"
                                onclick={() => insertTag(item.tag)}
                                class="w-full px-2.5 py-1.5 rounded-lg text-start flex items-center justify-between gap-2 text-[13px] transition-colors duration-150 {isNative
                                  ? 'text-ink-light dark:text-ink hover:bg-brand-500/12'
                                  : 'text-ink-light-muted dark:text-ink-muted hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light-secondary dark:hover:text-ink-secondary'}"
                              >
                                <span class="flex items-center gap-1.5 min-w-0">
                                  <span class="w-1.5 h-1.5 rounded-full shrink-0 {isNative ? 'bg-brand-500' : 'bg-transparent'}"></span>
                                  <span class="truncate">{studio.isEnglish ? item.en : item.ar}</span>
                                </span>
                                <bdi dir="ltr" class="font-mono text-xs {isNative ? 'text-brand-700 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}">
                                  {item.tag}
                                </bdi>
                              </button>
                            {/each}
                          </div>
                        </div>
                      {/each}
                    </div>
                  </div>
                {/if}
              </div>
            </div>

            <div class="flex items-center gap-3 text-xs">
              <button
                type="button"
                onclick={insertSampleText}
                class="font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
              >
                {studio.isEnglish ? 'Insert sample' : 'نص تجريبي'}
              </button>
              {#if studio.ttsText}
                <button
                  type="button"
                  onclick={() => studio.setTtsText('')}
                  class="font-medium text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark transition-colors duration-150"
                >
                  {studio.isEnglish ? 'Clear' : 'مسح'}
                </button>
              {/if}
            </div>
          </div>

          <textarea
            bind:this={scriptTextareaEl}
            id="tts-page-script"
            value={studio.ttsText}
            oninput={(e) => studio.setTtsText(e.currentTarget.value)}
            dir={studio.ttsText.trim() ? 'auto' : studio.isEnglish ? 'ltr' : 'rtl'}
            placeholder={studio.isEnglish
              ? 'Write or paste your narration script here'
              : 'اكتب أو الصق نص التعليق الصوتي هنا'}
            class="flex-1 w-full bg-transparent p-5 text-[17px] leading-[1.9] text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none select-text resize-none"
          ></textarea>

          <div class="px-5 py-3 border-t border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg rounded-b-2xl flex flex-wrap items-center justify-between gap-3 text-xs text-ink-light-muted dark:text-ink-muted">
            <div dir="ltr" class="font-mono tabular-nums flex items-center gap-3">
              <span>{wordCount} {studio.isEnglish ? 'words' : 'كلمة'}</span>
              <span>· {studio.ttsText.trim().length} {studio.isEnglish ? 'chars' : 'حرف'}</span>
              {#if estimatedSecs > 0}
                <span class="text-brand-700 dark:text-brand-400 font-medium">· ~{formatPlayerTime(estimatedSecs)}</span>
              {/if}
            </div>
            <div class="flex items-center gap-2">
              <button
                type="button"
                disabled={!canGenerate}
                onclick={() => void studio.generateTtsPreview()}
                class="btn-primary h-9 px-4 rounded-lg font-medium text-[13px] disabled:opacity-40 flex items-center gap-2"
              >
                {#if studio.ttsSynthesizing}
                  <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Synthesizing' : 'جاري التوليد'}</span>
                {:else}
                  <Play class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Generate take' : 'توليد نسخة صوتية'}</span>
                {/if}
              </button>

              <button
                type="button"
                disabled={!canGenerate}
                onclick={() => void studio.exportTtsAudio()}
                class="btn-secondary h-9 px-4 rounded-lg font-medium text-[13px] disabled:opacity-40 flex items-center gap-2"
              >
                {#if studio.ttsExporting}
                  <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Exporting' : 'جاري التصدير'}</span>
                {:else}
                  <Download class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Export WAV' : 'تصدير WAV'}</span>
                {/if}
              </button>
            </div>
          </div>
        </div>

        {#if studio.ttsError}
          <div class="rounded-xl bg-err/10 dark:bg-err-dark/12 border border-err/30 dark:border-err-dark/30 px-4 py-3 text-[13px] text-err dark:text-err-dark break-words shrink-0">
            {studio.ttsError}
          </div>
        {/if}

        <!-- Bright Moment: Active Audio Take Console Deck -->
        {#if studio.ttsPreviewResult && studio.ttsPreviewResult.mediaUrl}
          {@const p = studio.ttsPreviewResult}
          {@const activeVer = studio.activeTtsVersionObj}
          <div class="rounded-2xl bg-studio-light-chrome dark:bg-studio-panel border border-studio-light-border-strong dark:border-studio-border-strong p-4 space-y-3 text-[13px] shrink-0">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex items-center gap-2 font-medium text-ink-light dark:text-ink min-w-0">
                <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark shrink-0" strokeWidth={1.5} />
                {#if activeVer}
                  <bdi dir="ltr" class="studio-badge-brand font-mono">v{activeVer.versionNumber}</bdi>
                  <span class="truncate"><bdi>{activeVer.label}</bdi></span>
                {:else}
                  <span>{studio.isEnglish ? 'Voiceover preview' : 'معاينة التعليق الصوتي'}</span>
                {/if}
                {#if p.enhanced}
                  <bdi dir="ltr" class="studio-kbd">DSP</bdi>
                {/if}
              </div>

              <div class="flex items-center gap-2 shrink-0">
                {#if studio.ttsVersions.length > 1 && activeVersionIdx !== -1}
                  <div class="inline-flex items-center gap-0.5 rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-0.5">
                    <button
                      type="button"
                      disabled={activeVersionIdx >= studio.ttsVersions.length - 1}
                      onclick={() => stepAudioVersion(1)}
                      class="h-6 w-6 rounded flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated disabled:opacity-35 transition-colors duration-150"
                      title={studio.isEnglish ? 'Older take' : 'النسخة السابقة'}
                      aria-label="Older audio take"
                    >
                      <ChevronLeft class="w-4 h-4 icon-directional" strokeWidth={1.5} />
                    </button>
                    <button
                      type="button"
                      onclick={() => (takesDockOpen = true)}
                      class="h-6 px-1.5 font-mono text-xs tabular-nums text-ink-light-secondary dark:text-ink-secondary hover:text-brand-700 dark:hover:text-brand-400"
                      title={studio.isEnglish ? 'Show takes history' : 'إظهار سجل النسخ'}
                    >
                      <bdi dir="ltr">{studio.ttsVersions.length - activeVersionIdx}/{studio.ttsVersions.length}</bdi>
                    </button>
                    <button
                      type="button"
                      disabled={activeVersionIdx <= 0}
                      onclick={() => stepAudioVersion(-1)}
                      class="h-6 w-6 rounded flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated disabled:opacity-35 transition-colors duration-150"
                      title={studio.isEnglish ? 'Newer take' : 'النسخة الأحدث'}
                      aria-label="Newer audio take"
                    >
                      <ChevronRight class="w-4 h-4 icon-directional" strokeWidth={1.5} />
                    </button>
                  </div>
                {/if}
                <bdi dir="ltr" class="font-mono text-xs tabular-nums text-brand-700 dark:text-brand-400">
                  {formatPlayerTime(p.durationSecs)} · {(p.sampleRate / 1000).toFixed(1)} kHz{p.elapsedMs > 0 ? ` · ${p.elapsedMs} ms` : ''}
                </bdi>
              </div>
            </div>

            <audio
              bind:this={audioEl}
              src={p.mediaUrl}
              controls
              class="w-full h-10"
            ></audio>

            <div class="flex flex-wrap items-center gap-2">
              {#if activeVer && activeVer.existsOnDisk}
                <button
                  type="button"
                  onclick={() => void studio.exportTtsVersion(activeVer.id)}
                  class="btn-support h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2"
                >
                  <Download class="w-4 h-4" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? `Save v${activeVer.versionNumber} WAV` : `حفظ النسخة v${activeVer.versionNumber}`}</span>
                </button>
              {/if}
              <button
                type="button"
                onclick={() => void studio.openMediaPath(p.outputPath)}
                class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2"
              >
                <FileAudio class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Open in subtitle editor' : 'فتح في محرر الترجمة'}</span>
              </button>
              <button
                type="button"
                onclick={() => void revealInFileManager(p.outputPath)}
                class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2"
              >
                <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Reveal file' : 'فتح المجلد'}</span>
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>

  <!-- ZONE 3: End Dock — Dedicated Audio Takes & Exports History (Left in RTL / Right in LTR) -->
  {#if takesDockOpen}
    <aside class="w-[304px] shrink-0 border-s border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome flex flex-col overflow-hidden">
      <!-- Dock Header -->
      <div class="h-12 shrink-0 px-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between gap-2 text-[13px]">
        <div class="flex items-center gap-2 font-medium text-ink-light dark:text-ink min-w-0">
          <History class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.5} />
          <span class="truncate">{studio.isEnglish ? 'Audio takes' : 'سجل النسخ'}</span>
          {#if studio.ttsVersions.length > 0}
            <bdi dir="ltr" class="font-mono text-xs tabular-nums text-ink-light-muted dark:text-ink-muted">
              {studio.ttsVersions.length}
            </bdi>
          {/if}
        </div>

        <div class="flex items-center gap-1 shrink-0">
          {#if studio.ttsVersions.length > 0}
            <button
              type="button"
              onclick={() => (pinnedOnly = !pinnedOnly)}
              class="h-7 px-2 rounded-lg text-xs font-medium border flex items-center gap-1.5 transition-colors duration-150 {pinnedOnly
                ? 'border-warn/50 dark:border-warn-dark/50 bg-warn/12 dark:bg-warn-dark/12 text-warn dark:text-warn-dark'
                : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink'}"
              title={studio.isEnglish ? 'Show pinned takes only' : 'عرض النسخ المثبتة فقط'}
            >
              <Star class="w-4 h-4" fill={pinnedOnly ? 'currentColor' : 'none'} strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Pinned' : 'المفضلة'}</span>
            </button>
          {/if}
          <button
            type="button"
            onclick={() => (takesDockOpen = false)}
            class="h-7 w-7 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
            title={studio.isEnglish ? 'Hide takes panel' : 'إخفاء سجل النسخ'}
            aria-label="Hide takes panel"
          >
            <X class="w-4 h-4" strokeWidth={1.5} />
          </button>
        </div>
      </div>

      <!-- Dock Body: Takes List + Saved Exports -->
      <div class="flex-1 overflow-y-auto p-4 space-y-5 text-[13px]">
        {#if studio.ttsVersions.length === 0}
          <div class="rounded-xl border border-dashed border-studio-light-border-strong dark:border-studio-border-strong bg-studio-light-bg dark:bg-studio-panel p-5 text-center space-y-2">
            <div class="w-9 h-9 rounded-lg bg-brand-500/12 border border-brand-500/25 text-brand-600 dark:text-brand-400 mx-auto flex items-center justify-center">
              <History class="w-4 h-4" strokeWidth={1.5} />
            </div>
            <div class="font-medium text-ink-light dark:text-ink">
              {studio.isEnglish ? 'No audio takes yet' : 'لا توجد نسخ صوتية بعد'}
            </div>
            <p class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
              {studio.isEnglish
                ? 'Every generated preview is automatically saved here with its exact script, voice, and DSP snapshot'
                : 'تُحفظ كل نسخة صوتية تولّدها تلقائياً هنا مع النص وإعدادات الصوت لتسهيل المقارنة والاستعادة'}
            </p>
          </div>
        {:else if filteredVersions.length === 0}
          <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel p-4 text-center text-xs text-ink-light-muted dark:text-ink-muted">
            {studio.isEnglish ? 'No pinned takes yet' : 'لا توجد نسخ مفضلة بعد'}
          </div>
        {:else}
          <div class="space-y-2.5">
            {#each filteredVersions as ver (ver.id)}
              {@const isActive = studio.activeTtsVersionId === ver.id}
              <div class="rounded-xl border p-3 space-y-2.5 transition-colors duration-150 {isActive
                ? 'border-brand-600/50 dark:border-brand-500/50 bg-brand-500/8'
                : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel'}">
                <!-- Row 1: Version chip, label, star/edit/delete -->
                <div class="flex items-start justify-between gap-2">
                  <div class="flex items-center gap-2 min-w-0 flex-1">
                    <bdi dir="ltr" class="font-mono text-xs px-1.5 py-0.5 rounded shrink-0 {isActive
                      ? 'bg-brand-500/20 text-brand-700 dark:text-brand-400 font-medium'
                      : 'bg-studio-light-panel dark:bg-studio-bg text-ink-light-muted dark:text-ink-muted'}">
                      v{ver.versionNumber}
                    </bdi>

                    {#if editingVersionId === ver.id}
                      <div class="flex items-center gap-1 flex-1 min-w-0">
                        <input
                          type="text"
                          bind:value={versionLabelDraft}
                          dir="auto"
                          onkeydown={(e) => {
                            if (e.key === 'Enter') void commitVersionRename(ver.id);
                            else if (e.key === 'Escape') editingVersionId = null;
                          }}
                          class="flex-1 min-w-0 h-7 px-2 rounded bg-studio-light-chrome dark:bg-studio-bg border border-brand-500 text-xs text-ink-light dark:text-ink focus:outline-none select-text"
                        />
                        <button
                          type="button"
                          onclick={() => void commitVersionRename(ver.id)}
                          class="h-7 w-7 rounded btn-primary flex items-center justify-center shrink-0"
                          aria-label="Save version label"
                        >
                          <Check class="w-4 h-4" strokeWidth={1.5} />
                        </button>
                      </div>
                    {:else}
                      <button
                        type="button"
                        onclick={() => void studio.selectTtsVersion(ver.id)}
                        class="font-medium text-ink-light dark:text-ink truncate text-start hover:text-brand-700 dark:hover:text-brand-400 transition-colors duration-150"
                        title={ver.label}
                      >
                        <bdi>{ver.label}</bdi>
                      </button>
                    {/if}
                  </div>

                  <div class="flex items-center gap-0.5 shrink-0">
                    <button
                      type="button"
                      onclick={() => void studio.togglePinTtsVersion(ver.id)}
                      class="h-7 w-7 rounded-md flex items-center justify-center transition-colors duration-150 {ver.pinned
                        ? 'text-warn dark:text-warn-dark bg-warn/12 dark:bg-warn-dark/12'
                        : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
                      title={ver.pinned
                        ? studio.isEnglish
                          ? 'Unpin take'
                          : 'إلغاء التثبيت'
                        : studio.isEnglish
                          ? 'Pin take'
                          : 'تثبيت في المفضلة'}
                      aria-label="Pin audio version"
                    >
                      <Star class="w-4 h-4" fill={ver.pinned ? 'currentColor' : 'none'} strokeWidth={1.5} />
                    </button>
                    <button
                      type="button"
                      onclick={() => beginVersionRename(ver.id, ver.label)}
                      class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
                      title={studio.isEnglish ? 'Rename take' : 'تسمية الإصدار'}
                      aria-label="Rename audio version"
                    >
                      <Pencil class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                    <button
                      type="button"
                      onclick={() => void studio.deleteTtsVersion(ver.id)}
                      class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
                      title={studio.isEnglish ? 'Delete take' : 'حذف الإصدار'}
                      aria-label="Delete audio version"
                    >
                      <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                  </div>
                </div>

                <!-- Row 2: Engine, emotion, DSP & audio specs -->
                <div class="flex flex-wrap items-center gap-1.5 text-xs">
                  <span class="studio-badge-support">{engineShortName(ver.payload.engineId)}</span>
                  {#if ver.payload.emotion && ver.payload.emotion !== 'neutral'}
                    <span class="studio-badge-brand">{ver.payload.emotion}</span>
                  {/if}
                  {#if ver.enhanced}
                    <bdi dir="ltr" class="studio-kbd">DSP</bdi>
                  {/if}
                </div>

                <div class="flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                  <bdi dir="ltr" class="font-mono tabular-nums">
                    {formatPlayerTime(ver.durationSecs)} · {ver.payload.speed.toFixed(2)}x{ver.payload.pitchSemitones !== 0 ? ` · ${ver.payload.pitchSemitones > 0 ? '+' : ''}${ver.payload.pitchSemitones}st` : ''}
                  </bdi>
                  <span>{formatDateShort(ver.createdAt, studio.isEnglish)}</span>
                </div>

                {#if ver.payload.text}
                  <p dir="auto" class="text-xs text-ink-light-secondary dark:text-ink-secondary line-clamp-2 leading-[1.6] bg-studio-light-chrome/70 dark:bg-studio-bg/60 rounded-lg px-2.5 py-1.5 border border-studio-light-border/60 dark:border-studio-border/60">
                    {ver.payload.text}
                  </p>
                {/if}

                {#if !ver.existsOnDisk}
                  <div class="text-xs text-err dark:text-err-dark">
                    {studio.isEnglish ? 'Audio file missing from disk' : 'ملف الصوت مفقود من القرص'}
                  </div>
                {/if}

                <!-- Row 3: Audition, Restore, Export -->
                <div class="flex items-center gap-1.5 pt-0.5">
                  <button
                    type="button"
                    disabled={!ver.existsOnDisk}
                    onclick={() => void studio.selectTtsVersion(ver.id)}
                    class="flex-1 h-8 px-2.5 rounded-lg text-xs font-medium flex items-center justify-center gap-1.5 disabled:opacity-40 {isActive
                      ? 'btn-primary'
                      : 'btn-secondary'}"
                  >
                    <Play class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                    <span>{isActive ? (studio.isEnglish ? 'Active' : 'نشط') : studio.isEnglish ? 'Audition' : 'استماع'}</span>
                  </button>

                  <button
                    type="button"
                    onclick={() => void studio.restoreTtsVersionSnapshot(ver.id)}
                    class="h-8 px-2.5 rounded-lg text-xs font-medium btn-secondary flex items-center gap-1.5"
                    title={studio.isEnglish
                      ? 'Restore script, voice, and sliders from this take'
                      : 'استعادة النص والصوت وكافة الإعدادات من هذه النسخة'}
                  >
                    <Undo2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Restore' : 'استعادة'}</span>
                  </button>

                  <button
                    type="button"
                    disabled={!ver.existsOnDisk}
                    onclick={() => void studio.exportTtsVersion(ver.id)}
                    class="h-8 w-8 rounded-lg btn-secondary flex items-center justify-center shrink-0 disabled:opacity-40"
                    title={studio.isEnglish ? 'Export this take as WAV' : 'تصدير هذه النسخة كملف WAV'}
                    aria-label="Export audio take"
                  >
                    <Download class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}

        <!-- Saved Exported Files Section -->
        {#if studio.activeTtsProject && studio.activeTtsProject.exports.length > 0}
          <div class="pt-4 border-t border-studio-light-border dark:border-studio-border space-y-2.5">
            <div class="flex items-center justify-between text-xs font-medium text-ink-light-secondary dark:text-ink-secondary">
              <span class="flex items-center gap-2">
                <FileCheck2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Exported files' : 'الملفات المصدّرة'}</span>
              </span>
              <bdi dir="ltr" class="font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                {studio.activeTtsProject.exports.length}
              </bdi>
            </div>

            <div class="space-y-1.5">
              {#each studio.activeTtsProject.exports.slice(0, 6) as exp (exp.id)}
                <div class="flex items-center justify-between gap-2 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border px-2.5 py-2 text-xs">
                  <div class="flex items-center gap-2 min-w-0 flex-1" dir="ltr" title={exp.filePath}>
                    <span class="studio-kbd uppercase shrink-0">{exp.format}</span>
                    <span class="font-mono truncate text-ink-light dark:text-ink">
                      {basenameOf(exp.filePath)}
                    </span>
                  </div>
                  <div class="flex items-center gap-0.5 shrink-0">
                    {#if exp.existsOnDisk}
                      <button
                        type="button"
                        onclick={() => void revealInFileManager(exp.filePath)}
                        class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
                        title={studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}
                        aria-label="Reveal export"
                      >
                        <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
                      </button>
                    {/if}
                    <button
                      type="button"
                      onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                      class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
                      title={studio.isEnglish ? 'Copy path' : 'نسخ المسار'}
                      aria-label="Copy path"
                    >
                      <Copy class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </aside>
  {/if}
</div>
