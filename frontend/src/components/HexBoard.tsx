import React, { useEffect, useMemo, useState } from 'react';
import {
  ActiveBattleOverlay,
  ActiveMarchOverlay,
  FieldDto,
  HexCoord,
  RegionDto,
  RoutePreview,
} from '../types/game';
import { TERRAIN_ICON, structureIcon } from '../ui/labels';

const HEX_SIZE = 44;
const SQRT3 = Math.sqrt(3);
const NEIGHBOR_DIST = HEX_SIZE * SQRT3;

function hexToPixel(q: number, r: number): { x: number; y: number } {
  return {
    x: HEX_SIZE * SQRT3 * (q + r / 2),
    y: HEX_SIZE * 1.5 * r,
  };
}

function hexPoints(cx: number, cy: number, radius: number): string {
  const pts: string[] = [];
  for (let i = 0; i < 6; i++) {
    const angle = ((60 * i - 30) * Math.PI) / 180;
    pts.push(
      `${(cx + radius * Math.cos(angle)).toFixed(1)},${(cy + radius * Math.sin(angle)).toFixed(1)}`
    );
  }
  return pts.join(' ');
}

export type TargetKind = 'attack' | 'transport' | 'route';

interface HexBoardProps {
  fields: FieldDto[];
  regions: RegionDto[];
  lakes: HexCoord[];
  myPlayerId: string | null;
  showRegions: boolean;
  sourceId: string | null;
  targetId: string | null;
  targetKind: TargetKind | null;
  attackTargets: Set<string>;
  transportTargets: Set<string>;
  routePreview: RoutePreview | null;
  activeBattles: ActiveBattleOverlay[];
  activeMarches: ActiveMarchOverlay[];
  onFieldClick: (field: FieldDto) => void;
  onFieldHover: (fieldId: string | null) => void;
  onBackgroundClick: () => void;
}

export const HexBoard: React.FC<HexBoardProps> = ({
  fields,
  regions,
  lakes,
  myPlayerId,
  showRegions,
  sourceId,
  targetId,
  targetKind,
  attackTargets,
  transportTargets,
  routePreview,
  activeBattles,
  activeMarches,
  onFieldClick,
  onFieldHover,
  onBackgroundClick,
}) => {
  const [now, setNow] = useState(() => Date.now());
  const [snapshotTime, setSnapshotTime] = useState(() => Date.now());

  useEffect(() => {
    setSnapshotTime(Date.now());
  }, [fields]);

  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(id);
  }, []);

  const fieldById = useMemo(() => {
    const map = new Map<string, FieldDto>();
    fields.forEach((f) => map.set(f.id, f));
    return map;
  }, [fields]);

  const regionById = useMemo(() => {
    const map = new Map<string, RegionDto>();
    regions.forEach((r) => map.set(r.id, r));
    return map;
  }, [regions]);

  const battleByTarget = useMemo(() => {
    const map = new Map<string, ActiveBattleOverlay>();
    activeBattles.forEach((b) => map.set(b.to_id, b));
    return map;
  }, [activeBattles]);

  // Only "long" links (bridges / mountain passes over water) are drawn – regular
  // neighbours are obvious from the hex grid itself.
  const bridgeLines = useMemo(() => {
    const lines: { key: string; x1: number; y1: number; x2: number; y2: number }[] = [];
    const seen = new Set<string>();
    for (const f of fields) {
      const p1 = hexToPixel(f.q, f.r);
      for (const nid of f.neighbors) {
        const pairKey = f.id < nid ? `${f.id}|${nid}` : `${nid}|${f.id}`;
        if (seen.has(pairKey)) continue;
        seen.add(pairKey);
        const nbr = fieldById.get(nid);
        if (!nbr) continue;
        const p2 = hexToPixel(nbr.q, nbr.r);
        if (Math.hypot(p2.x - p1.x, p2.y - p1.y) <= NEIGHBOR_DIST * 1.1) continue;
        lines.push({ key: pairKey, x1: p1.x, y1: p1.y, x2: p2.x, y2: p2.y });
      }
    }
    return lines;
  }, [fields, fieldById]);

  const routePoints = useMemo(() => {
    if (!routePreview?.reachable || routePreview.field_ids.length < 2) return '';
    return routePreview.field_ids
      .map((fid) => {
        const f = fieldById.get(fid);
        if (!f) return null;
        const { x, y } = hexToPixel(f.q, f.r);
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .filter(Boolean)
      .join(' ');
  }, [routePreview, fieldById]);

  const elapsedSinceSnap = Math.max(0, now - snapshotTime);
  const selecting = sourceId !== null;
  const source = sourceId ? fieldById.get(sourceId) ?? null : null;
  const target = targetId ? fieldById.get(targetId) ?? null : null;

  return (
    <svg
      viewBox="-330 -260 660 520"
      className="hex-svg"
      role="img"
      aria-label="Mapa"
      onClick={onBackgroundClick}
      onContextMenu={(e) => {
        e.preventDefault();
        onBackgroundClick();
      }}
      onMouseLeave={() => onFieldHover(null)}
    >
      <defs>
        <pattern
          id="isolated-hatch"
          width="8"
          height="8"
          patternTransform="rotate(45 0 0)"
          patternUnits="userSpaceOnUse"
        >
          <line x1="0" y1="0" x2="0" y2="8" stroke="#f59e0b" strokeWidth="2.5" strokeOpacity="0.4" />
        </pattern>
        <marker
          id="arrow-attack"
          viewBox="0 0 10 10"
          refX="7"
          refY="5"
          markerWidth="5"
          markerHeight="5"
          orient="auto-start-reverse"
        >
          <path d="M 0 0 L 10 5 L 0 10 z" fill="#f87171" />
        </marker>
        <marker
          id="arrow-move"
          viewBox="0 0 10 10"
          refX="7"
          refY="5"
          markerWidth="5"
          markerHeight="5"
          orient="auto-start-reverse"
        >
          <path d="M 0 0 L 10 5 L 0 10 z" fill="#34d399" />
        </marker>
      </defs>

      {lakes.map((lk) => {
        const { x, y } = hexToPixel(lk.q, lk.r);
        return (
          <polygon
            key={`lake-${lk.q}-${lk.r}`}
            points={hexPoints(x, y, HEX_SIZE - 2)}
            fill="#0c2340"
            stroke="#173a63"
            strokeWidth="1"
            pointerEvents="none"
          />
        );
      })}

      <g pointerEvents="none">
        {bridgeLines.map((ln) => (
          <line
            key={ln.key}
            x1={ln.x1}
            y1={ln.y1}
            x2={ln.x2}
            y2={ln.y2}
            stroke="#94a3b8"
            strokeWidth={3}
            strokeOpacity={0.55}
            strokeDasharray="2 5"
            strokeLinecap="round"
          />
        ))}
      </g>

      {fields.map((f) => {
        const { x, y } = hexToPixel(f.q, f.r);
        const reg = regionById.get(f.region_id);
        const isSource = f.id === sourceId;
        const isTarget = f.id === targetId;
        const isAttackable = attackTargets.has(f.id);
        const isMovable = transportTargets.has(f.id);
        const isMine = myPlayerId !== null && f.owner_id === myPlayerId;
        const dimmed = selecting && !isSource && !isTarget && !isAttackable && !isMovable;

        const battle = battleByTarget.get(f.id);
        const lockMs = battle
          ? Math.max(0, battle.started_at + battle.duration_ms - now)
          : f.lock_ttl_ms
          ? Math.max(0, f.lock_ttl_ms - elapsedSinceSnap)
          : 0;
        const shieldMs = f.shield_ttl_ms ? Math.max(0, f.shield_ttl_ms - elapsedSinceSnap) : 0;
        const graceMs = f.grace_ttl_ms ? Math.max(0, f.grace_ttl_ms - elapsedSinceSnap) : 0;

        const fill = showRegions ? reg?.color ?? '#334155' : f.owner_color ?? '#1e293b';
        const fillOpacity = showRegions ? 0.45 : f.owner_color ? 0.6 : 0.9;

        let stroke = showRegions ? reg?.color ?? '#475569' : f.owner_color ?? '#334155';
        let strokeWidth = f.owner_color && !showRegions ? 2 : 1.2;
        if (isSource) {
          stroke = '#fde047';
          strokeWidth = 4;
        } else if (isTarget) {
          stroke = targetKind === 'transport' ? '#34d399' : '#f87171';
          strokeWidth = 4;
        }

        const tIcon = TERRAIN_ICON[f.terrain];
        const sIcon = structureIcon(f);

        let badge: { text: string; color: string } | null = null;
        if (lockMs > 0) badge = { text: `⚔ ${(lockMs / 1000).toFixed(1)}`, color: '#dc2626' };
        else if (shieldMs > 0) badge = { text: `🛡 ${Math.ceil(shieldMs / 1000)}`, color: '#0891b2' };
        else if (f.is_isolated)
          badge = {
            text: graceMs > 0 ? `⏳ ${Math.ceil(graceMs / 1000)}` : '⚠',
            color: graceMs > 0 ? '#b45309' : '#7f1d1d',
          };

        const classes = ['hex-tile'];
        if (dimmed) classes.push('is-dimmed');
        if (isSource) classes.push('is-source');
        if (isMine && !selecting && f.troops > 0) classes.push('is-selectable');

        return (
          <g
            key={f.id}
            className={classes.join(' ')}
            onClick={(e) => {
              e.stopPropagation();
              onFieldClick(f);
            }}
            onMouseEnter={() => onFieldHover(f.id)}
          >
            <polygon
              points={hexPoints(x, y, HEX_SIZE - 2)}
              fill={fill}
              fillOpacity={fillOpacity}
              stroke={stroke}
              strokeWidth={strokeWidth}
            />

            {f.is_isolated && (
              <polygon points={hexPoints(x, y, HEX_SIZE - 3)} fill="url(#isolated-hatch)" />
            )}

            {/* Valid-target rings shown while a source field is selected */}
            {!isTarget && (isAttackable || isMovable) && (
              <polygon
                className="target-ring"
                points={hexPoints(x, y, HEX_SIZE - 6)}
                fill="none"
                stroke={isAttackable ? '#f87171' : '#34d399'}
                strokeWidth={2}
                strokeDasharray="5 4"
              />
            )}

            {shieldMs > 0 && lockMs <= 0 && (
              <polygon
                points={hexPoints(x, y, HEX_SIZE - 4)}
                fill="none"
                stroke="#22d3ee"
                strokeWidth={1.5}
                strokeOpacity={0.8}
              />
            )}

            {(tIcon || sIcon) && (
              <text x={x} y={y - 15} textAnchor="middle" fontSize="12" pointerEvents="none">
                {sIcon || tIcon}
              </text>
            )}

            <text
              x={x}
              y={y + 8}
              textAnchor="middle"
              fontSize="17"
              fontWeight="800"
              fill="#f8fafc"
              stroke="#0f172a"
              strokeWidth={3}
              paintOrder="stroke"
              pointerEvents="none"
            >
              {f.troops}
            </text>

            {badge && (
              <g pointerEvents="none">
                <rect x={x - 18} y={y + 15} width={36} height={14} rx={4} fill={badge.color} />
                <text
                  x={x}
                  y={y + 25.5}
                  textAnchor="middle"
                  fontSize="9"
                  fontWeight="700"
                  fill="#fff"
                >
                  {badge.text}
                </text>
              </g>
            )}
          </g>
        );
      })}

      {/* Live battles */}
      {activeBattles.map((b) => {
        const from = fieldById.get(b.from_id);
        const to = fieldById.get(b.to_id);
        if (!from || !to) return null;
        const p1 = hexToPixel(from.q, from.r);
        const p2 = hexToPixel(to.q, to.r);
        return (
          <line
            key={b.battle_id}
            x1={p1.x}
            y1={p1.y}
            x2={p2.x}
            y2={p2.y}
            stroke={b.attacker_color || '#ef4444'}
            strokeWidth={4}
            strokeDasharray="6 4"
            className="anim-dash"
            pointerEvents="none"
          />
        );
      })}

      {/* Live marches */}
      {activeMarches.map((m) => {
        const pts = m.path
          .map((fid) => {
            const f = fieldById.get(fid);
            if (!f) return null;
            const p = hexToPixel(f.q, f.r);
            return `${p.x},${p.y}`;
          })
          .filter(Boolean)
          .join(' ');
        if (!pts) return null;
        return (
          <polyline
            key={m.march_id}
            points={pts}
            fill="none"
            stroke="#fbbf24"
            strokeWidth={3}
            strokeDasharray="7 5"
            className="anim-dash"
            pointerEvents="none"
          />
        );
      })}

      {/* Planned order: route preview or direct arrow */}
      {routePoints ? (
        <polyline
          points={routePoints}
          fill="none"
          stroke={routePreview?.mode === 'attack' ? '#fb923c' : '#34d399'}
          strokeWidth={4}
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeOpacity={0.9}
          markerEnd={routePreview?.mode === 'attack' ? 'url(#arrow-attack)' : 'url(#arrow-move)'}
          pointerEvents="none"
        />
      ) : (
        source &&
        target &&
        targetKind !== 'route' &&
        (() => {
          const p1 = hexToPixel(source.q, source.r);
          const p2 = hexToPixel(target.q, target.r);
          const dx = p2.x - p1.x;
          const dy = p2.y - p1.y;
          const len = Math.hypot(dx, dy) || 1;
          const shrink = 16;
          return (
            <line
              x1={p1.x + (dx / len) * shrink}
              y1={p1.y + (dy / len) * shrink}
              x2={p2.x - (dx / len) * shrink}
              y2={p2.y - (dy / len) * shrink}
              stroke={targetKind === 'attack' ? '#f87171' : '#34d399'}
              strokeWidth={4}
              strokeLinecap="round"
              markerEnd={targetKind === 'attack' ? 'url(#arrow-attack)' : 'url(#arrow-move)'}
              pointerEvents="none"
            />
          );
        })()
      )}
    </svg>
  );
};
