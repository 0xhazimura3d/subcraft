const DIALECT_CODES: Record<string, string> = {
  moroccan: 'MA',
  egyptian: 'EG',
  levantine: 'LEV',
  gulf: 'GLF',
  algerian: 'DZ',
  tunisian: 'TN',
  msa: 'MSA',
  custom: 'CUS',
};

/** Quiet monochrome ISO/region code for dialect metadata (no flag emoji). */
export function dialectCode(id: string | null | undefined): string {
  if (!id) return 'AR';
  return DIALECT_CODES[id] ?? id.slice(0, 3).toUpperCase();
}

/** Shared Western-digit formatter for consistent tabular counts across AR & EN. */
const intFormatterEn = new Intl.NumberFormat('en-US');
const intFormatterAr = new Intl.NumberFormat('ar', { numberingSystem: 'latn' });

export function formatCount(value: number, isEnglish: boolean): string {
  return (isEnglish ? intFormatterEn : intFormatterAr).format(value);
}

/** Consistent date/time formatter using Western digits across AR & EN. */
export function formatDateShort(ms: number, isEnglish: boolean): string {
  const d = new Date(ms);
  return new Intl.DateTimeFormat(isEnglish ? 'en-US' : 'ar', {
    numberingSystem: 'latn',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(d);
}

export function formatTimeShort(ms: number, isEnglish: boolean): string {
  const d = new Date(ms);
  return new Intl.DateTimeFormat(isEnglish ? 'en-US' : 'ar', {
    numberingSystem: 'latn',
    hour: '2-digit',
    minute: '2-digit',
  }).format(d);
}
