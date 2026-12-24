import {
  AttackAcceptedResponse,
  GameMapSnapshot,
  GamePreset,
  JoinLobbyResponse,
  LeaderboardResponse,
  LobbyStateResponse,
  MarchAcceptedResponse,
  MatchStateDto,
  PlayerProfile,
  RoutePreview,
  UpsertPresetRequest,
} from '../types/game';

const TOKEN_KEY = 'nbp_session_token';
const PLAYER_ID_KEY = 'nbp_player_id';

export class ApiError extends Error {
  code: string;
  status: number;
  retryAfterMs?: number;

  constructor(status: number, code: string, message: string, retryAfterMs?: number) {
    super(message);
    this.status = status;
    this.code = code;
    this.retryAfterMs = retryAfterMs;
  }
}

export function getStoredSession(): { token: string | null; playerId: string | null } {
  return {
    token: sessionStorage.getItem(TOKEN_KEY),
    playerId: sessionStorage.getItem(PLAYER_ID_KEY),
  };
}

export function saveStoredSession(token: string, playerId: string) {
  sessionStorage.setItem(TOKEN_KEY, token);
  sessionStorage.setItem(PLAYER_ID_KEY, playerId);
}

export function clearStoredSession() {
  sessionStorage.removeItem(TOKEN_KEY);
  sessionStorage.removeItem(PLAYER_ID_KEY);
}

async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const { token } = getStoredSession();
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type') && init.body) {
    headers.set('Content-Type', 'application/json');
  }
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  const res = await fetch(path, { ...init, headers });
  if (res.status === 204) {
    return undefined as unknown as T;
  }

  const text = await res.text();
  let json: Record<string, unknown> | null = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    json = null;
  }

  if (!res.ok) {
    const code = (json?.error as string) || `HTTP_${res.status}`;
    const msg = (json?.message as string) || text || res.statusText;
    const retry = typeof json?.retry_after_ms === 'number' ? json.retry_after_ms : undefined;
    throw new ApiError(res.status, code, msg, retry);
  }

  return json as T;
}

export const api = {
  getLobbyState: () => apiFetch<LobbyStateResponse>('/api/lobby/state'),
  joinLobby: (username: string, color: string) =>
    apiFetch<JoinLobbyResponse>('/api/lobby/players', {
      method: 'POST',
      body: JSON.stringify({ username, color }),
    }),
  updatePlayer: (
    id: string,
    payload: { username?: string; color?: string; ready?: boolean }
  ) =>
    apiFetch<PlayerProfile>(`/api/lobby/players/${id}`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  leaveLobby: (id: string) =>
    apiFetch<void>(`/api/lobby/players/${id}`, {
      method: 'DELETE',
    }),
  createPreset: (payload: UpsertPresetRequest) =>
    apiFetch<GamePreset>('/api/lobby/presets', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  updatePreset: (id: string, payload: UpsertPresetRequest) =>
    apiFetch<GamePreset>(`/api/lobby/presets/${id}`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  deletePreset: (id: string) =>
    apiFetch<void>(`/api/lobby/presets/${id}`, {
      method: 'DELETE',
    }),
  setActivePreset: (preset_id: string) =>
    apiFetch<MatchStateDto>('/api/lobby/active-preset', {
      method: 'POST',
      body: JSON.stringify({ preset_id }),
    }),
  startMatch: () =>
    apiFetch<MatchStateDto>('/api/lobby/start', {
      method: 'POST',
    }),
  resetMatch: () =>
    apiFetch<MatchStateDto>('/api/lobby/reset', {
      method: 'POST',
    }),
  getMap: async () => {
    const snap = await apiFetch<GameMapSnapshot>('/api/game/map');
    const fixCoord = (n: number) => (n >= 240 && n <= 255 ? n - 256 : n);
    return {
      ...snap,
      fields: snap.fields.map((f) => ({
        ...f,
        q: fixCoord(f.q),
        r: fixCoord(f.r),
      })),
    };
  },
  getLeaderboard: () => apiFetch<LeaderboardResponse>('/api/game/leaderboard'),
  build: (field_id: string, kind: 'factory' | 'fort') =>
    apiFetch('/api/game/build', {
      method: 'POST',
      body: JSON.stringify({ field_id, kind }),
    }),
  demolish: (field_id: string) =>
    apiFetch('/api/game/demolish', {
      method: 'POST',
      body: JSON.stringify({ field_id }),
    }),
  attack: (from_id: string, to_id: string, troops: number) =>
    apiFetch<AttackAcceptedResponse>('/api/game/attack', {
      method: 'POST',
      body: JSON.stringify({ from_id, to_id, troops }),
    }),
  march: (from_id: string, to_id: string, troops: number) =>
    apiFetch<MarchAcceptedResponse>('/api/game/march', {
      method: 'POST',
      body: JSON.stringify({ from_id, to_id, troops }),
    }),
  shortestPath: (from: string, to: string, mode: 'transport' | 'attack') =>
    apiFetch<RoutePreview>(
      `/api/game/shortest-path?from=${encodeURIComponent(from)}&to=${encodeURIComponent(
        to
      )}&mode=${mode}`
    ),
};
