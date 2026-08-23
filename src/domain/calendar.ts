import { z } from 'zod';

export const liturgicalColorSchema = z.enum([
  'green',
  'white',
  'red',
  'violet',
  'rose',
  'black',
  'unknown',
]);
export type LiturgicalColor = z.infer<typeof liturgicalColorSchema>;

export const liturgicalDaySchema = z.object({
  date: z.iso.date(),
  season: z.string().nullable(),
  celebration: z.object({
    rank: z.string().nullable(),
    names: z.array(z.string()),
  }),
  colors: z.object({
    primary: liturgicalColorSchema,
    alternatives: z.array(liturgicalColorSchema),
    sourceLabel: z.string(),
  }),
  evening: z.object({
    transitionsToNextDay: z.boolean(),
    reason: z.literal('first-vespers').nullable(),
  }),
});
export type LiturgicalDay = z.infer<typeof liturgicalDaySchema>;

export const liturgicalCalendarSchema = z.object({
  calendar: z.literal('colombia-cec'),
  timezone: z.literal('America/Bogota'),
  fetchedAt: z.iso.datetime({ offset: true }),
  validFrom: z.iso.date(),
  validThrough: z.iso.date(),
  days: z.array(liturgicalDaySchema).min(1),
});
export type StoredLiturgicalCalendar = z.infer<typeof liturgicalCalendarSchema>;
export type LiturgicalCalendar = StoredLiturgicalCalendar & { stale: boolean };
