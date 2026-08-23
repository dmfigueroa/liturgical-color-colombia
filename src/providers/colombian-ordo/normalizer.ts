import type { LiturgicalColor, LiturgicalDay } from '../../domain/calendar.ts';
import {
  liturgicalCalendarSchema,
  type StoredLiturgicalCalendar,
} from '../../domain/calendar.ts';
import type { CecDayDto, CecResponseDto } from './schema.ts';
import { detectEveningTransition, stripHtml } from './first-vespers.ts';

const colors: Record<string, LiturgicalColor> = {
  verde: 'green',
  blanco: 'white',
  rojo: 'red',
  morado: 'violet',
  violeta: 'violet',
  rosa: 'rose',
  negro: 'black',
};

function fold(value: string): string {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .trim()
    .toLocaleLowerCase('es');
}

export function normalizeColors(sourceLabel: string): LiturgicalDay['colors'] {
  const normalized = sourceLabel
    .split(/\s+(?:o|u|y|\/)\s+/i)
    .map((part) => colors[fold(part)] ?? 'unknown');
  const primary = normalized[0] ?? 'unknown';
  return {
    primary,
    alternatives: [
      ...new Set(normalized.slice(1).filter((c) => c !== primary)),
    ],
    sourceLabel,
  };
}

function cleanText(value: unknown): string | null {
  if (typeof value === 'number') return String(value);
  if (typeof value !== 'string') return null;
  const cleaned = stripHtml(value).trim();
  return cleaned === '' || cleaned.toLocaleLowerCase('es') === 'null'
    ? null
    : cleaned;
}

function saintNames(value: unknown): string[] {
  let decoded: unknown = value;
  if (typeof value === 'string') {
    try {
      decoded = JSON.parse(value) as unknown;
    } catch {
      return [];
    }
  }
  if (!Array.isArray(decoded)) return [];
  return decoded.flatMap((entry) => {
    if (typeof entry !== 'object' || entry === null) return [];
    const name = cleanText((entry as Record<string, unknown>).nombresanto);
    return name ? [name] : [];
  });
}

function normalizeDay(day: CecDayDto): LiturgicalDay {
  const sourceLabel =
    cleanText(day.colores_dia) ?? cleanText(day.color_1) ?? 'Desconocido';
  const saintList = saintNames(day.celebracion_santo);
  const namedCelebration = cleanText(day.nombre_celebracion);
  return {
    date: day.fecha,
    season: cleanText(day.tiempo_liturgico),
    celebration: {
      rank: cleanText(day.celebracion),
      names: [
        ...new Set([
          ...saintList,
          ...(namedCelebration ? [namedCelebration] : []),
        ]),
      ],
    },
    colors: normalizeColors(sourceLabel),
    evening: detectEveningTransition(cleanText(day.oficio) ?? ''),
  };
}

export function normalizeCecCalendar(
  response: CecResponseDto,
  fetchedAt: string,
): StoredLiturgicalCalendar {
  const days = response.data
    .map(normalizeDay)
    .sort((a, b) => a.date.localeCompare(b.date));
  const first = days[0];
  const last = days.at(-1);
  if (!first || !last) throw new Error('CEC calendar contained no usable days');
  return liturgicalCalendarSchema.parse({
    calendar: 'colombia-cec',
    timezone: 'America/Bogota',
    fetchedAt,
    validFrom: first.date,
    validThrough: last.date,
    days,
  });
}
