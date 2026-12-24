import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  api,
  clearStoredSession,
  getStoredSession,
  saveStoredSession,
} from './api/client';
import { useGameSocket } from './api/useGameSocket';
import { EventFeed } from './components/EventFeed';
import { FieldPanel } from './components/FieldPanel';
import { HexBoard, TargetKind } from './components/HexBoard';
import { LobbyView } from './components/LobbyView';
import { OrderBar } from './components/OrderBar';
import { Scoreboard } from './components/Scoreboard';
import { TopBar } from './components/TopBar';
import {
  FieldDto,
  GameMapSnapshot,
  LeaderboardResponse,
  LobbyStateResponse,
  PlayerProfile,
  RoutePreview,
} from './types/game';
import { errorMessage } from './ui/labels';

type Toast = { kind: 'error' | 'info'; msg: string };

export function App() {
  const [session, setSession] = useState(() => getStoredSession());
  const [lobby, setLobby] = useState<LobbyStateResponse | null>(null);
  const [mapSnap, setMapSnap] = useState<GameMapSnapshot | null>(null);
  const [leaderboard, setLeaderboard] = useState<LeaderboardResponse | null>(null);

  // --- selection state ---------------------------------------------------
  const [sourceId, setSourceId] = useState<string | null>(null);
  const [target, setTarget] = useState<{ id: string; kind: TargetKind } | null>(null);
  const [inspectId, setInspectId] = useState<string | null>(null);
  const [hoverId, setHoverId] = useState<string | null>(null);
  const [routePreview, setRoutePreview] = useState<RoutePreview | null>(null);
  const routeReq = useRef(0);

  const [showRegions, setShowRegions] = useState(false);
  const [showLegend, setShowLegend] = useState(false);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);

  const showToast = useCallback((kind: Toast['kind'], msg: string) => setToast({ kind, msg }), []);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), toast.kind === 'error' ? 5000 : 3000);
    return () => window.clearTimeout(t);
  }, [toast]);

  const clearSelection = useCallback(() => {
    routeReq.current += 1;
    setSourceId(null);
    setTarget(null);
    setRoutePreview(null);
    setInspectId(null);
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const prevPlayerId = getStoredSession().playerId;
      const [lobbyData, lbData] = await Promise.all([api.getLobbyState(), api.getLeaderboard()]);
      setLobby(lobbyData);
      setLeaderboard(lbData);

      const currentPlayerId = getStoredSession().playerId;
      if (
        prevPlayerId &&
        currentPlayerId === prevPlayerId &&
        lobbyData.match_state.status === 'lobby' &&
        !lobbyData.players.some((p) => p.id === currentPlayerId)
      ) {
        clearStoredSession();
        setSession({ token: null, playerId: null });
      }

      if (lobbyData.match_state.status !== 'lobby') {
        setMapSnap(await api.getMap());
      } else {
        setMapSnap(null);
        clearSelection();
      }
    } catch {
      // transient network errors during polling are ignored
    }
  }, [clearSelection]);

  useEffect(() => {
    refreshAll();
    const timer = window.setInterval(refreshAll, 2000);
    return () => window.clearInterval(timer);
  }, [refreshAll]);

  const { connected, events, activeBattles, activeMarches } = useGameSocket({
    onRefreshNeeded: () => {
      refreshAll();
    },
  });

  const handleSessionChanged = useCallback(
    (token: string | null, playerId: string | null, joinedPlayer?: PlayerProfile) => {
      if (token && playerId) {
        saveStoredSession(token, playerId);
        setSession({ token, playerId });
        if (joinedPlayer) {
          setLobby((prev) =>
            prev
              ? {
                  ...prev,
                  players: [...prev.players.filter((p) => p.id !== joinedPlayer.id), joinedPlayer],
                }
              : prev
          );
        }
      } else {
        clearStoredSession();
        setSession({ token: null, playerId: null });
      }
    },
    []
  );

  const me = useMemo(() => {
    if (!session.playerId || !lobby) return null;
    return lobby.players.find((p) => p.id === session.playerId) ?? null;
  }, [session.playerId, lobby]);
  const myId = me?.id ?? null;

  const matchStatus = lobby?.match_state.status ?? 'lobby';

  // --- derived board data -------------------------------------------------
  const fields = mapSnap?.fields ?? [];
  const fieldById = useMemo(() => {
    const m = new Map<string, FieldDto>();
    fields.forEach((f) => m.set(f.id, f));
    return m;
  }, [fields]);

  const source = sourceId ? fieldById.get(sourceId) ?? null : null;
  const targetField = target ? fieldById.get(target.id) ?? null : null;

  const attackTargets = useMemo(() => {
    const set = new Set<string>();
    if (!source || !myId) return set;
    for (const nid of source.neighbors) {
      const n = fieldById.get(nid);
      if (n && n.owner_id !== myId) set.add(nid);
    }
    return set;
  }, [source, fieldById, myId]);

  // Own fields reachable through a chain of own fields (same rule the server uses for marches).
  const transportTargets = useMemo(() => {
    const set = new Set<string>();
    if (!source || !myId) return set;
    const queue = [source.id];
    const seen = new Set<string>([source.id]);
    while (queue.length) {
      const cur = fieldById.get(queue.shift()!);
      if (!cur) continue;
      for (const nid of cur.neighbors) {
        if (seen.has(nid)) continue;
        seen.add(nid);
        const n = fieldById.get(nid);
        if (n && n.owner_id === myId) {
          set.add(nid);
          queue.push(nid);
        }
      }
    }
    return set;
  }, [source, fieldById, myId]);

  // Drop a selection that is no longer valid after the map changed.
  useEffect(() => {
    if (!sourceId) return;
    if (!source || source.owner_id !== myId || source.troops < 1) {
      clearSelection();
      return;
    }
    if (target && targetField) {
      const nowMine = targetField.owner_id === myId;
      if ((target.kind === 'attack' && nowMine) || (target.kind === 'transport' && !nowMine)) {
        routeReq.current += 1;
        setTarget(null);
        setRoutePreview(null);
      }
    }
  }, [sourceId, source, target, targetField, myId, clearSelection]);

  const fetchRoute = useCallback(
    async (fromId: string, toId: string, mode: 'transport' | 'attack') => {
      const req = ++routeReq.current;
      try {
        const res = await api.shortestPath(fromId, toId, mode);
        if (req === routeReq.current) setRoutePreview(res.reachable ? res : null);
      } catch {
        if (req === routeReq.current) setRoutePreview(null);
      }
    },
    []
  );

  const handleFieldClick = (f: FieldDto) => {
    const mine = myId !== null && f.owner_id === myId;

    if (!source) {
      if (mine && f.troops >= 1 && matchStatus === 'running') {
        setSourceId(f.id);
        setTarget(null);
        setRoutePreview(null);
        setInspectId(null);
      } else {
        setInspectId((prev) => (prev === f.id ? null : f.id));
      }
      return;
    }

    if (f.id === source.id) {
      clearSelection();
      return;
    }

    routeReq.current += 1;
    setRoutePreview(null);

    if (attackTargets.has(f.id)) {
      setTarget({ id: f.id, kind: 'attack' });
    } else if (transportTargets.has(f.id)) {
      setTarget({ id: f.id, kind: 'transport' });
      fetchRoute(source.id, f.id, 'transport');
    } else if (mine) {
      if (f.troops >= 1) {
        setSourceId(f.id);
        setTarget(null);
      } else {
        clearSelection();
        setInspectId(f.id);
      }
    } else {
      setTarget({ id: f.id, kind: 'route' });
      fetchRoute(source.id, f.id, 'attack');
    }
  };

  const stepBack = useCallback(() => {
    if (target) {
      routeReq.current += 1;
      setTarget(null);
      setRoutePreview(null);
    } else {
      clearSelection();
    }
  }, [target, clearSelection]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') stepBack();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [stepBack]);

  // --- actions ------------------------------------------------------------
  const runAction = async (fn: () => Promise<string>) => {
    setBusy(true);
    try {
      const msg = await fn();
      showToast('info', msg);
      clearSelection();
      refreshAll();
    } catch (err) {
      showToast('error', errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmOrder = (troops: number) => {
    if (!source || !target || !targetField) return;
    const from = source;
    const to = targetField;
    if (target.kind === 'attack') {
      runAction(async () => {
        await api.attack(from.id, to.id, troops);
        return `Napad na ${to.name} je krenuo (${troops} 🪖).`;
      });
    } else if (target.kind === 'transport') {
      runAction(async () => {
        await api.march(from.id, to.id, troops);
        return `${troops} 🪖 kreće ka ${to.name}.`;
      });
    }
  };

  const handleBuild = (kind: 'factory' | 'fort') => {
    if (!source) return;
    const f = source;
    runAction(async () => {
      await api.build(f.id, kind);
      return `${kind === 'factory' ? 'Fabrika' : 'Utvrđenje'} izgrađeno na ${f.name}.`;
    });
  };

  const handleDemolish = () => {
    if (!source) return;
    const f = source;
    runAction(async () => {
      await api.demolish(f.id);
      return `Objekat na ${f.name} je srušen (+3 🪖).`;
    });
  };

  const handleResetMatch = async () => {
    try {
      await api.resetMatch();
      handleSessionChanged(null, null);
      refreshAll();
    } catch (err) {
      showToast('error', errorMessage(err));
    }
  };

  // --- side panel field ---------------------------------------------------
  const hovered = hoverId ? fieldById.get(hoverId) ?? null : null;
  const inspected = inspectId ? fieldById.get(inspectId) ?? null : null;
  const panelField = targetField ?? hovered ?? source ?? inspected;
  const panelRegion = panelField
    ? mapSnap?.regions.find((r) => r.id === panelField.region_id) ?? null
    : null;
  const canManage = Boolean(source && panelField?.id === source.id && !target);

  return (
    <div className="app-shell">
      {toast && (
        <div className={`toast toast-${toast.kind}`} onClick={() => setToast(null)}>
          {toast.msg}
        </div>
      )}

      {matchStatus === 'lobby' ? (
        <LobbyView
          lobby={lobby}
          me={me}
          globalLb={leaderboard?.global_capitals ?? []}
          onSessionChanged={handleSessionChanged}
          onRefresh={refreshAll}
          onToast={showToast}
        />
      ) : (
        <div className="game-layout">
          <TopBar
            me={me}
            matchState={lobby?.match_state ?? null}
            connected={connected}
            showRegions={showRegions}
            onToggleRegions={() => setShowRegions((v) => !v)}
            onReset={handleResetMatch}
          />

          <main className="game-main">
            <div className="board-area">
              {mapSnap && (
                <HexBoard
                  fields={mapSnap.fields}
                  regions={mapSnap.regions}
                  lakes={mapSnap.lakes}
                  myPlayerId={myId}
                  showRegions={showRegions}
                  sourceId={sourceId}
                  targetId={target?.id ?? null}
                  targetKind={target?.kind ?? null}
                  attackTargets={attackTargets}
                  transportTargets={transportTargets}
                  routePreview={routePreview}
                  activeBattles={activeBattles}
                  activeMarches={activeMarches}
                  onFieldClick={handleFieldClick}
                  onFieldHover={setHoverId}
                  onBackgroundClick={clearSelection}
                />
              )}

              {showRegions && mapSnap && (
                <div className="region-legend">
                  {mapSnap.regions.map((r) => (
                    <span key={r.id} className="region-item">
                      <span className="color-dot" style={{ backgroundColor: r.color }} />
                      {r.name} <span className="muted">+{r.bonus_supply}</span>
                      {r.is_fully_controlled && r.owner_slot && (
                        <span className="region-owner">✓ {r.owner_slot}</span>
                      )}
                    </span>
                  ))}
                </div>
              )}

              <button
                className="legend-toggle"
                onClick={() => setShowLegend((v) => !v)}
                title="Legenda"
              >
                ?
              </button>
              {showLegend && (
                <div className="legend-pop" onClick={() => setShowLegend(false)}>
                  <span>👑 Prestonica</span>
                  <span>🏰 Grad</span>
                  <span>⚙️ Fabrika</span>
                  <span>🏯 Utvrđenje</span>
                  <span>🌲 Šuma · ⛰️ Planina (jača odbrana)</span>
                  <span>🛡 Štit posle osvajanja</span>
                  <span>⚔ Bitka u toku</span>
                  <span>⏳ Odsečeno od prestonice</span>
                  <span className="legend-bridge">┅ Most / prolaz</span>
                </div>
              )}

              {source && (
                <OrderBar
                  source={source}
                  target={targetField}
                  kind={target?.kind ?? null}
                  routePreview={routePreview}
                  busy={busy}
                  onConfirm={handleConfirmOrder}
                  onCancel={stepBack}
                  onMakeSource={(f) => {
                    routeReq.current += 1;
                    setSourceId(f.id);
                    setTarget(null);
                    setRoutePreview(null);
                  }}
                />
              )}
            </div>

            <aside className="sidebar">
              <FieldPanel
                field={panelField}
                region={panelRegion}
                myPlayerId={myId}
                canManage={canManage}
                busy={busy}
                onBuild={handleBuild}
                onDemolish={handleDemolish}
              />
              <Scoreboard
                players={mapSnap?.players ?? lobby?.players ?? []}
                fields={fields}
                regions={mapSnap?.regions ?? []}
                myPlayerId={myId}
              />
              <EventFeed events={events} fieldById={fieldById} myPlayerId={myId} />
            </aside>
          </main>

          {matchStatus === 'finished' && (
            <div className="modal-backdrop">
              <div className="modal-card">
                <h2>🏆 Kraj partije</h2>
                <p className="winner-name">
                  {lobby?.match_state.winner_name
                    ? (
                      <>
                        Pobednik: <strong>{lobby.match_state.winner_name}</strong>
                      </>
                    )
                    : 'Nerešeno'}
                </p>
                {lobby?.match_state.win_reason && (
                  <p className="muted">{lobby.match_state.win_reason}</p>
                )}
                <button className="btn btn-primary btn-lg" onClick={handleResetMatch}>
                  Povratak u lobi
                </button>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default App;
