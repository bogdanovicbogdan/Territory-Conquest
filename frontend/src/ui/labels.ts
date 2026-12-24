import { FieldDto } from '../types/game';
import { ApiError } from '../api/client';

export const TERRAIN_LABEL: Record<FieldDto['terrain'], string> = {
  plain: 'Ravnica',
  forest: 'Šuma',
  mountain: 'Planina',
};

export const TERRAIN_ICON: Record<FieldDto['terrain'], string> = {
  plain: '',
  forest: '🌲',
  mountain: '⛰️',
};

export function structureIcon(f: FieldDto): string {
  if (f.is_capital) return '👑';
  if (f.is_city) return '🏰';
  if (f.building?.kind === 'factory') return '⚙️';
  if (f.building?.kind === 'fort') return '🏯';
  return '';
}

export function structureLabel(f: FieldDto): string | null {
  if (f.is_capital) return 'Prestonica';
  if (f.is_city) return 'Grad';
  if (f.building?.kind === 'factory') return 'Fabrika';
  if (f.building?.kind === 'fort') return 'Utvrđenje';
  return null;
}

export function formatClock(sec: number | null | undefined): string | null {
  if (sec === null || sec === undefined || sec < 0) return null;
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function errorMessage(err: unknown): string {
  if (err instanceof ApiError) {
    const wait =
      err.retryAfterMs && err.retryAfterMs > 0
        ? ` Pokušaj ponovo za ${Math.ceil(err.retryAfterMs / 1000)}s.`
        : '';
    return `${err.message}${wait}`;
  }
  return String(err);
}
