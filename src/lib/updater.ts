import { getVersion } from '@tauri-apps/api/app';
import { openUrl } from '@tauri-apps/plugin-opener';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';

export const GITHUB_RELEASES_BASE_URL = 'https://github.com/0xhazimura3d/subcraft/releases';

export function normalizeVersionTag(version: string): string {
  const trimmed = version.trim();
  if (!trimmed) return 'v0.0.0';
  return trimmed.startsWith('v') || trimmed.startsWith('V')
    ? `v${trimmed.slice(1)}`
    : `v${trimmed}`;
}

export function releaseUrlForVersion(version: string): string {
  const cleaned = version.trim();
  if (!cleaned) return GITHUB_RELEASES_BASE_URL;
  return `${GITHUB_RELEASES_BASE_URL}/tag/${normalizeVersionTag(cleaned)}`;
}

export function computeDownloadPercent(
  downloadedBytes: number,
  totalBytes: number | null
): number | null {
  if (!totalBytes || totalBytes <= 0) return null;
  const pct = (downloadedBytes / totalBytes) * 100;
  return Math.max(0, Math.min(100, Math.round(pct)));
}

export function formatUpdateBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatReleaseDate(isoDate: string | null, isEnglish: boolean): string | null {
  if (!isoDate) return null;
  const d = new Date(isoDate);
  if (Number.isNaN(d.getTime())) return null;
  return d.toLocaleDateString(isEnglish ? 'en-US' : 'ar-EG', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

export function formatUpdateError(err: unknown, isEnglish: boolean): string {
  const raw = err instanceof Error ? err.message : String(err ?? '');
  const lower = raw.toLowerCase();

  if (
    lower.includes('error sending request') ||
    lower.includes('dns error') ||
    lower.includes('network') ||
    lower.includes('timed out') ||
    lower.includes('connection')
  ) {
    return isEnglish
      ? 'Could not reach the update server. Check your internet connection and try again.'
      : 'تعذر الاتصال بخادم التحديثات. تحقق من اتصالك بالإنترنت وحاول مجدداً.';
  }

  if (lower.includes('404') || lower.includes('valid release json') || lower.includes('status 404')) {
    return isEnglish
      ? 'No published update manifest is available yet on GitHub Releases.'
      : 'لا يوجد ملف تحديث منشور حالياً على صفحة الإصدارات.';
  }

  if (lower.includes('signature') || lower.includes('minisign') || lower.includes('verify')) {
    return isEnglish
      ? 'Update signature verification failed. Installation was aborted for your security.'
      : 'فشل التحقق من التوقيع الرقمي للتحديث. تم إلغاء التثبيت لحمايتك.';
  }

  if (lower.includes('target') && lower.includes('not found')) {
    return isEnglish
      ? 'No automatic update package was found for this system architecture/format. You can download it manually from GitHub.'
      : 'لم يتم العثور على حزمة تحديث تلقائي متوافقة مع هذا النظام. يمكنك تنزيلها يدوياً من GitHub.';
  }

  if (lower.includes('permission') || lower.includes('pkexec') || lower.includes('cancelled') || lower.includes('canceled')) {
    return isEnglish
      ? 'Administrator permission was cancelled or denied while installing the update.'
      : 'تم إلغاء أو رفض صلاحيات المسؤول أثناء تثبيت التحديث.';
  }

  return raw || (isEnglish ? 'Unexpected update error.' : 'حدث خطأ غير متوقع أثناء التحديث.');
}

export async function getAppVersion(): Promise<string> {
  try {
    return await getVersion();
  } catch {
    return '1.0.0';
  }
}

export async function checkForAppUpdate(): Promise<Update | null> {
  return check({ timeout: 15_000 });
}

export async function relaunchApp(): Promise<void> {
  await relaunch();
}

export async function openExternalUrl(url: string): Promise<void> {
  await openUrl(url);
}

export type { Update };
