import React, { useState } from 'react';
import { api } from '../api/client';
import {
  GamePreset,
  GlobalLeaderboardEntry,
  LobbyStateResponse,
  PlayerProfile,
  UpsertPresetRequest,
} from '../types/game';
import { errorMessage } from '../ui/labels';

const COLOR_SWATCHES = ['#38bdf8', '#f43f5e', '#f59e0b', '#10b981', '#a855f7', '#ec4899'];
const MAX_PLAYERS = 4;

const DEFAULT_PRESET: UpsertPresetRequest = {
  name: 'Novi preset',
  shield_city_sec: 30,
  shield_field_sec: 8,
  supply_tick_sec: 15,
  match_duration_sec: 600,
  starting_troops: 12,
};

interface LobbyViewProps {
  lobby: LobbyStateResponse | null;
  me: PlayerProfile | null;
  globalLb: GlobalLeaderboardEntry[];
  onSessionChanged: (
    token: string | null,
    playerId: string | null,
    joinedPlayer?: PlayerProfile
  ) => void;
  onRefresh: () => Promise<void> | void;
  onToast: (kind: 'error' | 'info', msg: string) => void;
}

const ColorPicker: React.FC<{ value: string; onChange: (c: string) => void }> = ({
  value,
  onChange,
}) => (
  <div className="swatch-row">
    {COLOR_SWATCHES.map((c) => (
      <button
        type="button"
        key={c}
        className={`swatch ${value === c ? 'active' : ''}`}
        style={{ backgroundColor: c }}
        onClick={() => onChange(c)}
        aria-label={`Boja ${c}`}
      />
    ))}
  </div>
);

export const LobbyView: React.FC<LobbyViewProps> = ({
  lobby,
  me,
  globalLb,
  onSessionChanged,
  onRefresh,
  onToast,
}) => {
  const [joinName, setJoinName] = useState('');
  const [joinColor, setJoinColor] = useState(COLOR_SWATCHES[0]);

  const [editingProfile, setEditingProfile] = useState(false);
  const [editName, setEditName] = useState('');
  const [editColor, setEditColor] = useState('');

  const [presetForm, setPresetForm] = useState<UpsertPresetRequest | null>(null);
  const [editingPresetId, setEditingPresetId] = useState<string | null>(null);

  const [busy, setBusy] = useState(false);

  const run = async (fn: () => Promise<unknown>, okMsg?: string) => {
    setBusy(true);
    try {
      await fn();
      if (okMsg) onToast('info', okMsg);
      await onRefresh();
    } catch (err) {
      onToast('error', errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const players = lobby?.players ?? [];
  const presets = lobby?.presets ?? [];
  const activePresetId = lobby?.match_state.active_preset_id;
  const activePreset = presets.find((p) => p.id === activePresetId) ?? null;
  const readyCount = players.filter((p) => p.ready).length;
  const canStart = players.length >= 2 && readyCount === players.length;
  const lobbyFull = players.length >= MAX_PLAYERS;

  const handleJoin = (e: React.FormEvent) => {
    e.preventDefault();
    const name = joinName.trim();
    if (!name) return;
    run(async () => {
      const res = await api.joinLobby(name, joinColor);
      onSessionChanged(res.session_token, res.player.id, res.player);
      setJoinName('');
    });
  };

  const handleSaveProfile = (e: React.FormEvent) => {
    e.preventDefault();
    if (!me) return;
    run(async () => {
      await api.updatePlayer(me.id, { username: editName.trim(), color: editColor });
      setEditingProfile(false);
    });
  };

  const handleLeave = () => {
    if (!me) return;
    run(async () => {
      await api.leaveLobby(me.id);
      onSessionChanged(null, null);
    });
  };

  const openPresetForm = (p: GamePreset | null) => {
    setEditingPresetId(p?.id ?? null);
    setPresetForm(
      p
        ? {
            name: p.name,
            shield_city_sec: p.shield_city_sec,
            shield_field_sec: p.shield_field_sec,
            supply_tick_sec: p.supply_tick_sec,
            match_duration_sec: p.match_duration_sec,
            starting_troops: p.starting_troops,
          }
        : { ...DEFAULT_PRESET }
    );
  };

  const handleSubmitPreset = (e: React.FormEvent) => {
    e.preventDefault();
    if (!presetForm) return;
    run(async () => {
      if (editingPresetId) {
        await api.updatePreset(editingPresetId, presetForm);
      } else {
        const created = await api.createPreset(presetForm);
        await api.setActivePreset(created.id);
      }
      setPresetForm(null);
    });
  };

  const numField = (
    label: string,
    key: keyof Omit<UpsertPresetRequest, 'name'>,
    min: number,
    max: number
  ) =>
    presetForm && (
      <label className="field-label">
        {label}
        <input
          type="number"
          min={min}
          max={max}
          value={presetForm[key]}
          onChange={(e) => setPresetForm({ ...presetForm, [key]: Number(e.target.value) })}
        />
      </label>
    );

  return (
    <div className="lobby">
      <header className="lobby-head">
        <h1>⚔️ Territory Conquest</h1>
        <p className="muted">Osvoji protivničke prestonice ili drži najviše teritorije do kraja.</p>
      </header>

      <div className="lobby-grid">
        {/* Players & joining */}
        <section className="panel">
          <div className="panel-head">
            <h2>Igrači</h2>
            <span className="muted small">
              {players.length}/{MAX_PLAYERS}
            </span>
          </div>

          {players.length > 0 && (
            <ul className="lobby-players">
              {players.map((p) => {
                const isMe = me?.id === p.id;
                return (
                  <li key={p.id} className={`lobby-player ${isMe ? 'is-me' : ''}`}>
                    <span className="color-dot lg" style={{ backgroundColor: p.color }} />
                    <span className="lobby-player-name">
                      {p.username}
                      {isMe && <span className="muted"> (ti)</span>}
                    </span>
                    <span className={`ready-pill ${p.ready ? 'is-ready' : ''}`}>
                      {p.ready ? 'Spreman' : 'Čeka'}
                    </span>
                  </li>
                );
              })}
            </ul>
          )}

          {!me ? (
            lobbyFull ? (
              <p className="muted small">Lobi je pun.</p>
            ) : (
              <form onSubmit={handleJoin} className="join-form">
                <input
                  type="text"
                  maxLength={24}
                  placeholder="Tvoje ime"
                  value={joinName}
                  onChange={(e) => setJoinName(e.target.value)}
                  autoFocus
                  required
                />
                <ColorPicker value={joinColor} onChange={setJoinColor} />
                <button className="btn btn-primary" disabled={busy || !joinName.trim()}>
                  Pridruži se
                </button>
              </form>
            )
          ) : editingProfile ? (
            <form onSubmit={handleSaveProfile} className="join-form">
              <input
                type="text"
                maxLength={24}
                value={editName}
                onChange={(e) => setEditName(e.target.value)}
                required
              />
              <ColorPicker value={editColor} onChange={setEditColor} />
              <div className="btn-row">
                <button type="submit" className="btn btn-primary" disabled={busy}>
                  Sačuvaj
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => setEditingProfile(false)}
                >
                  Otkaži
                </button>
              </div>
            </form>
          ) : (
            <div className="me-actions">
              <button
                className={`btn ${me.ready ? 'btn-ghost' : 'btn-success'}`}
                disabled={busy}
                onClick={() => run(() => api.updatePlayer(me.id, { ready: !me.ready }))}
              >
                {me.ready ? 'Nisam spreman' : 'Spreman sam'}
              </button>
              <button
                className="btn btn-ghost"
                disabled={busy}
                onClick={() => {
                  setEditName(me.username);
                  setEditColor(me.color);
                  setEditingProfile(true);
                }}
              >
                Izmeni
              </button>
              <button className="btn btn-ghost" disabled={busy} onClick={handleLeave}>
                Napusti
              </button>
            </div>
          )}

          <button
            className="btn btn-primary btn-lg start-btn"
            disabled={!canStart || busy}
            onClick={() => run(() => api.startMatch())}
          >
            Pokreni partiju
          </button>
          {!canStart && (
            <p className="muted small center">
              {players.length < 2
                ? 'Potrebna su bar 2 igrača.'
                : `Čeka se da svi budu spremni (${readyCount}/${players.length}).`}
            </p>
          )}

          {players.length > 0 && (
            <button
              className="btn btn-link small clear-lobby"
              disabled={busy}
              onClick={() => {
                if (window.confirm('Ukloniti sve igrače iz lobija?')) {
                  run(async () => {
                    await api.resetMatch();
                    onSessionChanged(null, null);
                  });
                }
              }}
            >
              Isprazni lobi
            </button>
          )}
        </section>

        {/* Match settings */}
        <section className="panel">
          <div className="panel-head">
            <h2>Pravila partije</h2>
            {!presetForm && (
              <button className="btn btn-sm btn-ghost" onClick={() => openPresetForm(null)}>
                + Novi
              </button>
            )}
          </div>

          {presetForm ? (
            <form onSubmit={handleSubmitPreset} className="preset-form">
              <label className="field-label">
                Naziv
                <input
                  type="text"
                  value={presetForm.name}
                  onChange={(e) => setPresetForm({ ...presetForm, name: e.target.value })}
                  required
                />
              </label>
              <div className="form-2col">
                {numField('Trajanje (s)', 'match_duration_sec', 60, 7200)}
                {numField('Početne trupe', 'starting_troops', 8, 50)}
                {numField('Pojačanje na (s)', 'supply_tick_sec', 5, 120)}
                {numField('Štit grada (s)', 'shield_city_sec', 3, 300)}
                {numField('Štit polja (s)', 'shield_field_sec', 2, 120)}
              </div>
              <div className="btn-row">
                <button type="submit" className="btn btn-primary" disabled={busy}>
                  Sačuvaj
                </button>
                <button type="button" className="btn btn-ghost" onClick={() => setPresetForm(null)}>
                  Otkaži
                </button>
              </div>
            </form>
          ) : (
            <ul className="preset-list">
              {presets.map((pr) => {
                const active = pr.id === activePresetId;
                return (
                  <li
                    key={pr.id}
                    className={`preset-item ${active ? 'active' : ''}`}
                    onClick={() => !active && run(() => api.setActivePreset(pr.id))}
                  >
                    <span className={`radio ${active ? 'on' : ''}`} />
                    <div className="preset-body">
                      <strong>{pr.name}</strong>
                      <span className="muted small">
                        {Math.round(pr.match_duration_sec / 60)} min · {pr.starting_troops} trupa ·
                        pojačanje {pr.supply_tick_sec}s
                      </span>
                    </div>
                    <div className="preset-tools" onClick={(e) => e.stopPropagation()}>
                      <button
                        className="icon-btn"
                        title="Izmeni"
                        onClick={() => openPresetForm(pr)}
                      >
                        ✎
                      </button>
                      {presets.length > 1 && (
                        <button
                          className="icon-btn"
                          title="Obriši"
                          onClick={() => run(() => api.deletePreset(pr.id))}
                        >
                          ✕
                        </button>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          )}

          {activePreset && !presetForm && (
            <p className="muted small preset-note">
              Štit posle osvajanja: grad {activePreset.shield_city_sec}s, polje{' '}
              {activePreset.shield_field_sec}s.
            </p>
          )}

          {globalLb.length > 0 && (
            <>
              <h3 className="panel-title spaced">🏆 Najviše osvojenih prestonica</h3>
              <ol className="lb-list">
                {globalLb.slice(0, 5).map((entry, idx) => (
                  <li key={entry.username} className="lb-row">
                    <span className="lb-rank">{idx + 1}.</span>
                    <span className="lb-name">{entry.username}</span>
                    <span className="lb-score">{entry.capitals_captured} 👑</span>
                  </li>
                ))}
              </ol>
            </>
          )}
        </section>
      </div>
    </div>
  );
};
