import React, { useEffect, useState } from 'react';
import { FieldDto, RoutePreview } from '../types/game';
import { TargetKind } from './HexBoard';

interface OrderBarProps {
  source: FieldDto;
  target: FieldDto | null;
  kind: TargetKind | null;
  routePreview: RoutePreview | null;
  busy: boolean;
  onConfirm: (troops: number) => void;
  onCancel: () => void;
  onMakeSource: (field: FieldDto) => void;
}

const QUICK = [
  { label: '25%', frac: 0.25 },
  { label: '50%', frac: 0.5 },
  { label: '75%', frac: 0.75 },
  { label: 'Sve', frac: 1 },
];

export const OrderBar: React.FC<OrderBarProps> = ({
  source,
  target,
  kind,
  routePreview,
  busy,
  onConfirm,
  onCancel,
  onMakeSource,
}) => {
  const max = Math.max(1, source.troops);
  const [troops, setTroops] = useState(() => Math.max(1, Math.floor(max / 2)));

  // Reset the amount whenever a new order is started.
  useEffect(() => {
    setTroops(Math.max(1, Math.floor(max / 2)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [source.id, target?.id]);

  const amount = Math.min(troops, max);
  const canSend = (kind === 'attack' || kind === 'transport') && source.troops >= 1;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' && (e.target as HTMLInputElement).type !== 'range') return;
      if (e.key === 'Enter' && canSend && !busy) {
        e.preventDefault();
        onConfirm(amount);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [canSend, busy, amount, onConfirm]);

  // Step 1: only the source is chosen.
  if (!target || !kind) {
    return (
      <div className="order-bar order-hint">
        <span>
          <strong>{source.name}</strong> ({source.troops} 🪖) — izaberi cilj:{' '}
          <span className="hint-attack">crveno</span> = napad,{' '}
          <span className="hint-move">zeleno</span> = premeštanje
        </span>
        <button className="btn btn-sm btn-ghost" onClick={onCancel}>
          Otkaži <kbd>Esc</kbd>
        </button>
      </div>
    );
  }

  // Distant enemy field: show a Dijkstra planning route only.
  if (kind === 'route') {
    return (
      <div className="order-bar order-route">
        <span>
          🧭 <strong>{target.name}</strong> nije susedno polje.{' '}
          {routePreview?.reachable
            ? `Najkraća taktička ruta: ${routePreview.field_ids.length - 1} koraka.`
            : 'Ne postoji ruta do tog polja.'}
        </span>
        <button className="btn btn-sm btn-ghost" onClick={onCancel}>
          Zatvori <kbd>Esc</kbd>
        </button>
      </div>
    );
  }

  const isAttack = kind === 'attack';
  const eta =
    !isAttack && routePreview?.reachable && routePreview.estimated_duration_ms > 0
      ? `~${(routePreview.estimated_duration_ms / 1000).toFixed(1)}s`
      : null;

  return (
    <div className={`order-bar ${isAttack ? 'order-attack' : 'order-move'}`}>
      <div className="order-title">
        <span className="order-kind">{isAttack ? '⚔️ Napad' : '🪖 Premeštanje'}</span>
        <span>
          {source.name} → <strong>{target.name}</strong>
        </span>
        {isAttack && (
          <span className="muted small">
            branilac: {target.troops} 🪖
            {target.defense_multiplier > 1 ? `, odbrana ×${target.defense_multiplier.toFixed(2)}` : ''}
          </span>
        )}
        {eta && <span className="muted small">stiže za {eta}</span>}
        {isAttack && target.shield_ttl_ms ? (
          <span className="warn-text small">🛡 cilj je pod štitom</span>
        ) : null}
      </div>

      <div className="order-controls">
        <input
          type="range"
          min={1}
          max={max}
          value={amount}
          onChange={(e) => setTroops(Number(e.target.value))}
          aria-label="Broj trupa"
        />
        <span className="troop-count">
          {amount}
          <span className="muted">/{source.troops}</span>
        </span>
        <div className="quick-row">
          {QUICK.map((q) => (
            <button
              key={q.label}
              type="button"
              className="btn btn-xs btn-ghost"
              onClick={() => setTroops(Math.max(1, Math.floor(max * q.frac)))}
            >
              {q.label}
            </button>
          ))}
        </div>
      </div>

      <div className="order-actions">
        {!isAttack && (
          <button
            className="btn btn-sm btn-link"
            onClick={() => onMakeSource(target)}
            title="Umesto premeštanja, izaberi ovo polje kao polazno"
          >
            Postavi kao polazno
          </button>
        )}
        <button className="btn btn-sm btn-ghost" onClick={onCancel}>
          Otkaži <kbd>Esc</kbd>
        </button>
        <button
          className={`btn ${isAttack ? 'btn-danger' : 'btn-success'}`}
          disabled={!canSend || busy}
          onClick={() => onConfirm(amount)}
        >
          {isAttack ? 'Napadni' : 'Pošalji'} <kbd>Enter</kbd>
        </button>
      </div>
    </div>
  );
};
