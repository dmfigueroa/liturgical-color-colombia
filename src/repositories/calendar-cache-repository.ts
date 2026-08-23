import type { StoredLiturgicalCalendar } from '../domain/calendar.ts';

export interface CalendarCacheRepository {
  load(): Promise<StoredLiturgicalCalendar | null>;
  save(calendar: StoredLiturgicalCalendar): Promise<void>;
}
