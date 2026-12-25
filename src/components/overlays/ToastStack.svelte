<script lang="ts">
  import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';
</script>

{#if studio.toasts.length > 0}
  <div class="fixed bottom-4 end-4 z-50 flex flex-col gap-2 w-80 max-w-[calc(100vw-2rem)] pointer-events-none">
    {#each studio.toasts as toast (toast.id)}
      <div
        class="pointer-events-auto rounded-xl border p-3 shadow-2xl backdrop-blur-md flex items-start gap-2.5 text-xs transition-all {toast.kind === 'error'
          ? 'bg-white/95 dark:bg-studio-panel/95 border-red-500/40'
          : toast.kind === 'warn'
            ? 'bg-white/95 dark:bg-studio-panel/95 border-amber-500/40'
            : toast.kind === 'success'
              ? 'bg-white/95 dark:bg-studio-panel/95 border-emerald-500/40'
              : 'bg-white/95 dark:bg-studio-panel/95 border-brand-500/35'}"
      >
        <div class="shrink-0 mt-0.5">
          {#if toast.kind === 'error'}
            <XCircle class="w-4 h-4 text-red-500" />
          {:else if toast.kind === 'warn'}
            <AlertTriangle class="w-4 h-4 text-amber-500" />
          {:else if toast.kind === 'success'}
            <CheckCircle2 class="w-4 h-4 text-emerald-500" />
          {:else}
            <Info class="w-4 h-4 text-brand-500" />
          {/if}
        </div>

        <div class="flex-1 min-w-0 space-y-1">
          <div class="font-bold text-slate-900 dark:text-slate-100 leading-[1.7]">{toast.title}</div>
          {#if toast.detail}
            <div class="text-[11px] text-slate-500 dark:text-slate-400 break-words leading-[1.7]">
              {toast.detail}
            </div>
          {/if}
          {#if toast.actionLabel && toast.onAction}
            <button
              type="button"
              onclick={() => {
                toast.onAction?.();
                studio.dismissToast(toast.id);
              }}
              class="mt-1 px-2.5 py-1 rounded-md bg-brand-600 hover:bg-brand-500 text-white font-bold text-[11px] transition"
            >
              {toast.actionLabel}
            </button>
          {/if}
        </div>

        <button
          type="button"
          onclick={() => studio.dismissToast(toast.id)}
          class="p-0.5 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white shrink-0"
          aria-label="Dismiss notification"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    {/each}
  </div>
{/if}
