import React from 'react';
import { FieldDto, RegionDto } from '../types/game';
import { TERRAIN_LABEL, structureIcon, structureLabel } from '../ui/labels';

interface FieldPanelProps {
  field: FieldDto | null;
  region: RegionDto | null;
  myPlayerId: string | null;
  canManage: boolean;
  busy: boolean;
  onBuild: (kind: 'factory' | 'fort') => void;
  onDemolish: () => void;
}

const BUILD_COST = 8;

export const FieldPanel: React.FC<FieldPanelProps> = ({
  field,
  region,
  myPlayerId,
  canManage,
  busy,
  onBuild,
  onDemolish,
}) => {
  if (!field) {
    return (
      <section className="panel field-panel field-panel-empty">
        <p className="muted small">
          Klikni na svoje polje da izdaš naredbu. Pređi mišem preko polja za detalje.
        </p>
      </section>
    );
  }

  const isMine = myPlayerId !== null && field.owner_id === myPlayerId;
  const struct = structureLabel(field);
  const canBuildHere = !field.is_city && !field.building;
  const enoughTroops = field.troops >= BUILD_COST;

  const statuses: { text: string; tone: string }[] = [];
  if (field.lock_ttl_ms) statuses.push({ text: '⚔ Bitka u toku', tone: 'danger' });
  if (field.shield_ttl_ms)
    statuses.push({ text: `🛡 Štit ${Math.ceil(field.shield_ttl_ms / 1000)}s`, tone: 'info' });
  if (field.owner_id && field.is_isolated)
    statuses.push({
      text: field.grace_ttl_ms
        ? `⏳ Odsečeno od prestonice (${Math.ceil(field.grace_ttl_ms / 1000)}s)`
        : '⚠ Odsečeno od prestonice',
      tone: 'warn',
    });

  return (
    <section className="panel field-panel">
      <div className="field-head">
        <span className="field-swatch" style={{ backgroundColor: field.owner_color ?? '#334155' }} />
        <div className="field-head-text">
          <div className="field-name">
            {structureIcon(field)} {field.name}
          </div>
          <div className="muted small">
            {field.owner_name ? (isMine ? 'Tvoje polje' : field.owner_name) : 'Neutralno'}
            {region ? ` · ${region.name}` : ''}
          </div>
        </div>
        <div className="field-troops">
          {field.troops}
          <span>trupa</span>
        </div>
      </div>

      <dl className="field-stats">
        <div>
          <dt>Teren</dt>
          <dd>{TERRAIN_LABEL[field.terrain]}</dd>
        </div>
        <div>
          <dt>Odbrana</dt>
          <dd>×{field.defense_multiplier.toFixed(2)}</dd>
        </div>
        {struct && (
          <div>
            <dt>Objekat</dt>
            <dd>{struct}</dd>
          </div>
        )}
      </dl>

      {statuses.length > 0 && (
        <div className="status-row">
          {statuses.map((s) => (
            <span key={s.text} className={`status-chip tone-${s.tone}`}>
              {s.text}
            </span>
          ))}
        </div>
      )}

      {canManage && isMine && (canBuildHere || field.building) && (
        <div className="build-row">
          {canBuildHere ? (
            <>
              <button
                className="btn btn-sm btn-ghost"
                disabled={!enoughTroops || busy}
                onClick={() => onBuild('factory')}
                title="+2 trupe pri svakom pojačanju"
              >
                ⚙️ Fabrika <span className="cost">−{BUILD_COST}</span>
              </button>
              <button
                className="btn btn-sm btn-ghost"
                disabled={!enoughTroops || busy}
                onClick={() => onBuild('fort')}
                title="Povećava odbranu polja"
              >
                🏯 Utvrđenje <span className="cost">−{BUILD_COST}</span>
              </button>
              {!enoughTroops && (
                <span className="muted small">Za gradnju je potrebno {BUILD_COST} trupa.</span>
              )}
            </>
          ) : (
            <button className="btn btn-sm btn-ghost" disabled={busy} onClick={onDemolish}>
              💥 Sruši objekat <span className="cost plus">+3</span>
            </button>
          )}
        </div>
      )}
    </section>
  );
};
