import React, { useMemo } from 'react';
import { FieldDto, PlayerProfile, RegionDto } from '../types/game';

interface ScoreboardProps {
  players: PlayerProfile[];
  fields: FieldDto[];
  regions: RegionDto[];
  myPlayerId: string | null;
}

export const Scoreboard: React.FC<ScoreboardProps> = ({ players, fields, regions, myPlayerId }) => {
  const rows = useMemo(() => {
    const stats = new Map<string, { fields: number; troops: number }>();
    for (const f of fields) {
      if (!f.owner_id) continue;
      const s = stats.get(f.owner_id) ?? { fields: 0, troops: 0 };
      s.fields += 1;
      s.troops += f.troops;
      stats.set(f.owner_id, s);
    }
    return players
      .map((p) => ({
        ...p,
        fields: stats.get(p.id)?.fields ?? 0,
        troops: stats.get(p.id)?.troops ?? 0,
        regions: regions.filter((r) => r.is_fully_controlled && r.owner_id === p.id),
      }))
      .sort((a, b) => b.fields - a.fields || b.troops - a.troops);
  }, [players, fields, regions]);

  return (
    <section className="panel">
      <h3 className="panel-title">Igrači</h3>
      <ul className="score-list">
        {rows.map((p) => (
          <li
            key={p.id}
            className={`score-row ${p.id === myPlayerId ? 'is-me' : ''} ${
              p.fields === 0 ? 'is-out' : ''
            }`}
          >
            <span className="color-dot" style={{ backgroundColor: p.color }} />
            <span className="score-name">
              {p.username}
              {p.id === myPlayerId && <span className="muted"> (ti)</span>}
              {p.regions.length > 0 && (
                <span className="score-regions" title={p.regions.map((r) => r.name).join(', ')}>
                  {p.regions.map((r) => (
                    <span
                      key={r.id}
                      className="region-dot"
                      style={{ backgroundColor: r.color }}
                      title={`${r.name} (+${r.bonus_supply})`}
                    />
                  ))}
                </span>
              )}
            </span>
            <span className="score-num" title="Polja">
              {p.fields} ⬢
            </span>
            <span className="score-num" title="Ukupno trupa">
              {p.troops} 🪖
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
};
