import React from 'react';
import { FieldDto, GameEventEnvelope } from '../types/game';

interface EventFeedProps {
  events: GameEventEnvelope[];
  fieldById: Map<string, FieldDto>;
  myPlayerId: string | null;
}

interface Line {
  text: string;
  tone: 'danger' | 'success' | 'warn' | 'info';
  mine: boolean;
}

function describe(
  ev: GameEventEnvelope,
  name: (id: string) => string,
  me: string | null
): Line | null {
  switch (ev.type) {
    case 'BattleStarted':
      return {
        text: `${ev.data.attacker_name} napada ${name(ev.data.to_id)} (${ev.data.sent_troops} 🪖)`,
        tone: 'danger',
        mine: ev.data.attacker_id === me,
      };
    case 'BattleResolved':
      return ev.data.conquered
        ? {
            text: `${ev.data.new_owner_name ?? ev.data.attacker_name} osvaja ${ev.data.to_name}${
              ev.data.is_capital ? ' 👑' : ''
            }`,
            tone: 'success',
            mine: ev.data.attacker_id === me,
          }
        : {
            text: `${ev.data.to_name} odbranjeno`,
            tone: 'info',
            mine: ev.data.attacker_id === me,
          };
    case 'ShieldBroken':
      return {
        text: `Štit na ${name(ev.data.field_id)} je pukao`,
        tone: 'warn',
        mine: ev.data.player_id === me,
      };
    case 'TroopsMarching':
      return ev.data.player_id === me
        ? {
            text: `Šalješ ${ev.data.troops} 🪖 na ${name(ev.data.to_id)}`,
            tone: 'info',
            mine: true,
          }
        : null;
    case 'TroopsArrived':
      return ev.data.player_id === me
        ? {
            text: !ev.data.landed_id
              ? `${ev.data.troops} 🪖 izgubljeno usput (polja zauzeta)`
              : ev.data.landed_id === ev.data.to_id
                ? `${ev.data.troops} 🪖 stiglo na ${name(ev.data.to_id)}`
                : `${ev.data.troops} 🪖 zaustavljeno na ${name(ev.data.landed_id)}`,
            tone: ev.data.landed_id ? 'success' : 'warn',
            mine: true,
          }
        : null;
    case 'BuildingConstructed':
      return {
        text: `${ev.data.player_name} gradi ${
          ev.data.kind === 'factory' ? 'fabriku' : 'utvrđenje'
        } (${name(ev.data.field_id)})`,
        tone: 'info',
        mine: ev.data.player_id === me,
      };
    case 'BuildingDemolished':
      return {
        text: `${ev.data.player_name} ruši objekat (${name(ev.data.field_id)})`,
        tone: 'warn',
        mine: ev.data.player_id === me,
      };
    case 'MatchStarted':
      return { text: 'Partija je počela', tone: 'success', mine: false };
    case 'MatchEnded':
      return {
        text: `Kraj partije — pobednik: ${ev.data.winner_name ?? 'niko'}`,
        tone: 'success',
        mine: false,
      };
    default:
      return null;
  }
}

export const EventFeed: React.FC<EventFeedProps> = ({ events, fieldById, myPlayerId }) => {
  const name = (id: string) => fieldById.get(id)?.name ?? id;
  const lines = events
    .map((ev, i) => ({ ev, i, line: describe(ev, name, myPlayerId) }))
    .filter((x): x is { ev: GameEventEnvelope; i: number; line: Line } => x.line !== null)
    .slice(0, 25);

  if (lines.length === 0) return null;

  return (
    <section className="panel feed-panel">
      <h3 className="panel-title">Dešavanja</h3>
      <ul className="feed-list">
        {lines.map(({ ev, i, line }) => (
          <li
            key={`${ev.timestamp_ms}-${i}`}
            className={`feed-item tone-${line.tone} ${line.mine ? 'is-mine' : ''}`}
          >
            <span className="feed-time">
              {new Date(ev.timestamp_ms).toLocaleTimeString('sr-RS', {
                hour12: false,
                minute: '2-digit',
                second: '2-digit',
              })}
            </span>
            <span>{line.text}</span>
          </li>
        ))}
      </ul>
    </section>
  );
};
