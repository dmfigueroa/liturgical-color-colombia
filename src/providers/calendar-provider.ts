import type { StoredLiturgicalCalendar } from '../domain/calendar.ts';
export interface CalendarProvider {
  fetchCalendar(): Promise<StoredLiturgicalCalendar>;
}
