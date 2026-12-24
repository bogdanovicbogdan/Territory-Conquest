import React, { useState } from 'react';
import { MatchStateDto, PlayerProfile } from '../types/game';
import { formatClock } from '../ui/labels';

interface TopBarProps {
  me: PlayerProfile | null;
  matchState: MatchStateDto | null;
  connected: boolean;
  showRegions: boolean;
  onToggleRegions: () => void;
  onReset: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  me,
  matchState,
  connected,
  showRegions,
  onToggleRegions,
  onReset,
}) => {
  const [menuOpen, setMenuOpen] = useState(false);
  const clock = formatClock(matchState?.remaining_sec);
  const supply = matchState?.next_supply_in_sec;

  return (
    <header className="top-bar">
      <div className="top-left">
        {me ? (
          <span className="me-chip" style={{ borderColor: me.color }}>
            <span className="color-dot" style={{ backgroundColor: me.color }} />
            {me.username}
          </span>
        ) : (
          <span className="me-chip muted">Posmatrač</span>
        )}
        {!connected && (
          <span className="offline-chip" title="Veza sa serverom je prekinuta, pokušavam ponovo…">
            ● bez veze
          </span>
        )}
      </div>

      <div className="top-center">
        {clock && (
          <span className="top-stat" title="Preostalo vreme partije">
            ⏱ <strong>{clock}</strong>
          </span>
        )}
        {supply !== null && supply !== undefined && supply >= 0 && (
          <span className="top-stat" title="Sledeće pojačanje trupa">
            🌾 pojačanje za <strong>{supply}s</strong>
          </span>
        )}
      </div>

      <div className="top-right">
        <button
          className={`btn btn-sm ${showRegions ? 'btn-primary' : 'btn-ghost'}`}
          onClick={onToggleRegions}
          title="Prikaži boje regiona umesto vlasnika"
        >
          🗺 Regioni
        </button>
        <div className="menu-wrap">
          <button
            className="btn btn-sm btn-ghost"
            onClick={() => setMenuOpen((v) => !v)}
            aria-label="Meni"
          >
            ⋯
          </button>
          {menuOpen && (
            <div className="menu-pop" onMouseLeave={() => setMenuOpen(false)}>
              <button
                className="menu-item danger"
                onClick={() => {
                  setMenuOpen(false);
                  if (window.confirm('Prekinuti partiju i vratiti sve igrače u lobi?')) onReset();
                }}
              >
                Prekini partiju
              </button>
            </div>
          )}
        </div>
      </div>
    </header>
  );
};
