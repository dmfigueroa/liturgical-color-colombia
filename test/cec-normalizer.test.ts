import { readFile } from 'node:fs/promises';
import { describe, expect, it } from 'vitest';
import { cecResponseSchema } from '../src/providers/colombian-ordo/schema.ts';
import { normalizeCecCalendar } from '../src/providers/colombian-ordo/normalizer.ts';

describe('CEC response normalization', () => {
  it('produces a sorted, bounded public calendar without malformed CEC values', async () => {
    const raw: unknown = JSON.parse(
      await readFile(
        new URL('./fixtures/cec-response.json', import.meta.url),
        'utf8',
      ),
    );
    const calendar = normalizeCecCalendar(
      cecResponseSchema.parse(raw),
      '2026-08-22T13:00:00.000Z',
    );
    expect(calendar.validFrom).toBe('2026-08-19');
    expect(calendar.validThrough).toBe('2026-08-29');
    expect(calendar.days.map((day) => day.date)).toEqual([
      '2026-08-19',
      '2026-08-22',
      '2026-08-29',
    ]);
    expect(calendar.days[0]?.celebration.names).toEqual([
      'San Juan Eudes',
      'San Ezequiel Moreno Díaz',
    ]);
    expect(calendar.days[0]?.celebration.names).not.toContain('null');
    expect(calendar.days[1]?.evening.transitionsToNextDay).toBe(true);
    expect(calendar.days[2]?.colors.primary).toBe('red');
  });

  it('ignores malformed serialized saint JSON without crashing', () => {
    const response = cecResponseSchema.parse({
      success: true,
      data: [
        {
          fecha: '2026-08-20',
          colores_dia: 'Verde',
          celebracion_santo: '[broken',
        },
      ],
    });
    expect(
      normalizeCecCalendar(response, '2026-08-22T13:00:00.000Z').days[0]
        ?.celebration.names,
    ).toEqual([]);
  });
});
