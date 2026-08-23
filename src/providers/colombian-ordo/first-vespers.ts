import type { LiturgicalDay } from '../../domain/calendar.ts';

export function stripHtml(value: string): string {
  return value
    .replace(/<[^>]*>/g, ' ')
    .replace(/&nbsp;/gi, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function fold(value: string): string {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLocaleLowerCase('es');
}

export function detectEveningTransition(
  office: string,
): LiturgicalDay['evening'] {
  const hasFirstVespers = /\bprimeras\s+visperas\b/.test(
    fold(stripHtml(office)),
  );
  return hasFirstVespers
    ? { transitionsToNextDay: true, reason: 'first-vespers' }
    : { transitionsToNextDay: false, reason: null };
}
