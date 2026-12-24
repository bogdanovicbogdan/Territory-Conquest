import { useEffect, useRef, useState } from 'react';
import {
  ActiveBattleOverlay,
  ActiveMarchOverlay,
  GameEventEnvelope,
} from '../types/game';

interface UseGameSocketOptions {
  onRefreshNeeded: (eventType: GameEventEnvelope['type']) => void;
}

export function useGameSocket({ onRefreshNeeded }: UseGameSocketOptions) {
  const [connected, setConnected] = useState(false);
  const [events, setEvents] = useState<GameEventEnvelope[]>([]);
  const [activeBattles, setActiveBattles] = useState<ActiveBattleOverlay[]>([]);
  const [activeMarches, setActiveMarches] = useState<ActiveMarchOverlay[]>([]);
  const onRefreshRef = useRef(onRefreshNeeded);
  onRefreshRef.current = onRefreshNeeded;

  useEffect(() => {
    let ws: WebSocket | null = null;
    let cancelled = false;
    let reconnectTimer: number | null = null;

    const connect = () => {
      if (cancelled) return;
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
      const wsUrl = `${protocol}//${window.location.host}/ws`;
      ws = new WebSocket(wsUrl);

      ws.onopen = () => {
        setConnected(true);
      };

      ws.onmessage = (msg) => {
        try {
          const parsed = JSON.parse(msg.data) as GameEventEnvelope;
          setEvents((prev) => [parsed, ...prev].slice(0, 60));

          if (parsed.type === 'BattleStarted') {
            setActiveBattles((prev) => [
              ...prev.filter((b) => b.battle_id !== parsed.data.battle_id),
              {
                battle_id: parsed.data.battle_id,
                from_id: parsed.data.from_id,
                to_id: parsed.data.to_id,
                attacker_name: parsed.data.attacker_name,
                attacker_color: parsed.data.attacker_color,
                sent_troops: parsed.data.sent_troops,
                started_at: Date.now(),
                duration_ms: parsed.data.duration_ms,
              },
            ]);
          } else if (parsed.type === 'BattleResolved') {
            setActiveBattles((prev) =>
              prev.filter((b) => b.battle_id !== parsed.data.battle_id)
            );
          } else if (parsed.type === 'TroopsMarching') {
            setActiveMarches((prev) => [
              ...prev.filter((m) => m.march_id !== parsed.data.march_id),
              {
                march_id: parsed.data.march_id,
                player_name: parsed.data.player_name,
                path: parsed.data.path,
                troops: parsed.data.troops,
                started_at: Date.now(),
                duration_ms: parsed.data.duration_ms,
              },
            ]);
          } else if (parsed.type === 'TroopsArrived') {
            setActiveMarches((prev) =>
              prev.filter((m) => m.march_id !== parsed.data.march_id)
            );
          } else if (parsed.type === 'MatchReset' || parsed.type === 'MatchEnded') {
            setActiveBattles([]);
            setActiveMarches([]);
          }

          onRefreshRef.current(parsed.type);
        } catch {
          // ignore malformed messages
        }
      };

      ws.onclose = () => {
        setConnected(false);
        if (!cancelled) {
          reconnectTimer = window.setTimeout(connect, 1500);
        }
      };

      ws.onerror = () => {
        ws?.close();
      };
    };

    connect();

    return () => {
      cancelled = true;
      if (reconnectTimer !== null) {
        window.clearTimeout(reconnectTimer);
      }
      ws?.close();
    };
  }, []);

  return { connected, events, activeBattles, activeMarches };
}
