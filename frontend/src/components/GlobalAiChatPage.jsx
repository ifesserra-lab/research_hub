import React, { useState, useEffect, useRef } from 'react';
import { apiFetch } from '../services/api.js';
import AiProvidersDialog from './AiProvidersDialog.jsx';
import {
  extractDisplayContent,
  parseMarkdownBlocks,
  downloadChartAsPng,
} from './AiChatbotPanel.jsx';

const GLOBAL_SUGGESTIONS = [
  'Faça um resumo geral comparando quantos registros existem em cada uma das 5 bases.',
  'Gere um gráfico comparando a distribuição por campus entre Horizon e SRC.',
  'Compare a evolução anual combinada entre Horizon, Horizon Legacy e SRC em um gráfico.',
  'Mostre um gráfico consolidado do total de registros de todas as abas carregadas.',
];

const ALL_DATA_SCOPES = [
  { id: 'horizon-v2', label: 'Horizon' },
  { id: 'horizon', label: 'Horizon Legacy' },
  { id: 'src', label: 'SRC' },
  { id: 'egressos', label: 'Egressos' },
  { id: 'egressos-dados', label: 'Egressos — Dados' },
];

export function CrossTabChartCard({ chart, onPin, pinning = false, pinned = false }) {
  const hasMultiSeries =
    Array.isArray(chart?.series) &&
    chart.series.length > 0 &&
    Array.isArray(chart?.categories) &&
    chart.categories.length > 0;
  const maxMulti = hasMultiSeries
    ? Math.max(
        1,
        ...chart.series.flatMap((s) => (Array.isArray(s.values) ? s.values : [0]))
      )
    : 1;
  const items = Array.isArray(chart?.items) ? chart.items : [];
  const maxSingle = items.length > 0 ? Math.max(1, ...items.map((i) => i.count || 0)) : 1;

  return (
    <div className="bg-white border border-slate-200 rounded-xl p-4 shadow-sm space-y-3">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h4 className="text-sm font-bold text-slate-900">{chart.title}</h4>
          {chart.subtitle && (
            <p className="text-xs text-slate-500">{chart.subtitle}</p>
          )}
          {Array.isArray(chart.source_scopes) && chart.source_scopes.length > 0 && (
            <div className="flex flex-wrap gap-1 mt-1.5">
              {chart.source_scopes.map((sc) => (
                <span
                  key={sc}
                  className="px-2 py-0.5 bg-slate-100 text-slate-700 rounded-full text-[10px] font-semibold"
                >
                  {ALL_DATA_SCOPES.find((x) => x.id === sc)?.label || sc}
                </span>
              ))}
            </div>
          )}
        </div>
        <div className="flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            onClick={() => downloadChartAsPng(chart)}
            className="px-2.5 py-1.5 bg-slate-100 hover:bg-slate-200 text-slate-700 text-xs font-medium rounded-lg transition-colors"
          >
            🖼️ Baixar Imagem (PNG)
          </button>
          {typeof onPin === 'function' && (
            <button
              type="button"
              onClick={() => onPin(chart)}
              disabled={pinning || pinned}
              className={`px-2.5 py-1.5 text-xs font-medium rounded-lg transition-colors ${
                pinned
                  ? 'bg-emerald-100 text-emerald-800 border border-emerald-200'
                  : 'bg-sky-600 hover:bg-sky-700 text-white'
              }`}
            >
              {pinned ? '✓ Fixado' : pinning ? 'Fixando…' : '📌 Fixar Gráfico'}
            </button>
          )}
        </div>
      </div>

      {hasMultiSeries ? (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-3 text-xs">
            {chart.series.map((s) => (
              <span key={s.scope || s.label} className="inline-flex items-center gap-1.5 font-medium text-slate-700">
                <span
                  className="w-2.5 h-2.5 rounded-sm inline-block"
                  style={{ backgroundColor: s.color || '#2563eb' }}
                />
                {s.label}
              </span>
            ))}
          </div>
          <div className="space-y-2.5">
            {chart.categories.map((cat, cIdx) => (
              <div key={`${cat}-${cIdx}`} className="space-y-1">
                <div className="text-xs font-semibold text-slate-800">{cat}</div>
                <div className="space-y-1 pl-2">
                  {chart.series.map((s) => {
                    const val = s.values?.[cIdx] ?? 0;
                    const pct = Math.max(val > 0 ? 3 : 0, Math.round((val / maxMulti) * 100));
                    return (
                      <div key={`${cat}-${s.scope}`} className="flex items-center gap-2 text-xs">
                        <span className="w-28 truncate text-slate-500 text-[11px]">{s.label}</span>
                        <div className="flex-1 bg-slate-100 rounded-full h-3 overflow-hidden">
                          <div
                            className="h-full rounded-full transition-all"
                            style={{
                              width: `${pct}%`,
                              backgroundColor: s.color || '#2563eb',
                            }}
                          />
                        </div>
                        <span className="w-12 text-right font-mono font-semibold text-slate-700">
                          {val}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        </div>
      ) : items.length > 0 ? (
        <div className="space-y-2">
          {items.map((it, idx) => {
            const pct = Math.max(it.count > 0 ? 3 : 0, Math.round(((it.count || 0) / maxSingle) * 100));
            return (
              <div key={`${it.label}-${idx}`} className="space-y-0.5">
                <div className="flex justify-between text-xs">
                  <span className="font-medium text-slate-700 truncate">{it.label}</span>
                  <span className="font-mono text-slate-600">
                    {it.formatted_value || it.count}
                    {it.percentage ? ` (${it.percentage}%)` : ''}
                  </span>
                </div>
                <div className="w-full bg-slate-100 rounded-full h-2.5 overflow-hidden">
                  <div
                    className="h-full bg-sky-600 rounded-full"
                    style={{ width: `${pct}%` }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <p className="text-xs text-slate-500 italic">
          Nenhum dado numérico disponível para este cruzamento nas abas selecionadas.
        </p>
      )}
    </div>
  );
}

export default function GlobalAiChatPage() {
  const [overview, setOverview] = useState(null);
  const [selectedScopes, setSelectedScopes] = useState(ALL_DATA_SCOPES.map((s) => s.id));
  const [providersState, setProvidersState] = useState(null);
  const [messages, setMessages] = useState([]);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [error, setError] = useState(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [pinnedKeys, setPinnedKeys] = useState({});
  const [pinningKey, setPinningKey] = useState(null);
  const endRef = useRef(null);

  async function refreshAll() {
    try {
      const [ov, prov, msgs] = await Promise.all([
        apiFetch('/ai/global/overview'),
        apiFetch('/ai/providers'),
        apiFetch('/ai/chat/global'),
      ]);
      setOverview(ov);
      setProvidersState(prov);
      setMessages(Array.isArray(msgs) ? msgs : []);
    } catch (err) {
      setError(err?.message ?? 'Falha ao carregar dados da 6ª aba IA Global.');
    }
  }

  useEffect(() => {
    refreshAll();
  }, []);

  useEffect(() => {
    if (endRef.current && typeof endRef.current.scrollIntoView === 'function') {
      endRef.current.scrollIntoView({ behavior: 'smooth' });
    }
  }, [messages.length]);

  const configuredProviders = (providersState?.providers ?? []).filter((p) => p.configured);
  const activeProvider = providersState?.active_provider || null;

  function toggleScope(scopeId) {
    setSelectedScopes((prev) => {
      if (prev.includes(scopeId)) {
        if (prev.length === 1) return prev; // mantém ao menos 1 aba marcada
        return prev.filter((s) => s !== scopeId);
      }
      return [...prev, scopeId];
    });
  }

  async function handleQuickSwitchProvider(providerId) {
    if (!providerId) return;
    try {
      const updated = await apiFetch('/ai/providers/active', {
        method: 'POST',
        body: JSON.stringify({ provider_id: providerId }),
      });
      setProvidersState(updated);
      setError(null);
    } catch (err) {
      setError(err?.message ?? 'Falha ao trocar provedor ativo.');
    }
  }

  async function handleSend(e, overrideText = null) {
    if (e) e.preventDefault();
    const text = (overrideText ?? input).trim();
    if (!text || sending) return;

    if (!activeProvider) {
      setError(
        'Nenhum provedor de IA configurado. Clique em "Configurar Provedores de IA" para continuar — sua mensagem foi preservada.'
      );
      return;
    }

    setSending(true);
    setError(null);
    try {
      const history = await apiFetch('/ai/chat/global', {
        method: 'POST',
        body: JSON.stringify({
          message: text,
          selected_scopes: selectedScopes,
          generate_image: /imagem|img|infogr|gráfico|grafico/i.test(text),
        }),
      });
      setMessages(Array.isArray(history) ? history : []);
      if (!overrideText) setInput('');
    } catch (err) {
      setError(err?.message ?? 'Falha ao consultar o Assistente Global.');
    } finally {
      setSending(false);
    }
  }

  async function handleClear() {
    if (!window.confirm('Limpar todo o histórico do Chat Global? (Seus gráficos fixados serão mantidos.)')) {
      return;
    }
    try {
      await apiFetch('/ai/chat/global', { method: 'DELETE' });
      setMessages([]);
    } catch (err) {
      setError(err?.message ?? 'Falha ao limpar conversa.');
    }
  }

  async function handlePinChart(chart, key) {
    setPinningKey(key);
    try {
      await apiFetch('/ai/global/charts', {
        method: 'POST',
        body: JSON.stringify({
          title: chart.title || 'Gráfico Multi-Aba',
          subtitle: chart.subtitle ?? null,
          kind: chart.kind || 'grouped_bar',
          source_scopes: chart.source_scopes?.length ? chart.source_scopes : selectedScopes,
          cross_dimension: chart.cross_dimension ?? null,
          chart,
          image_data_url: chart.image_data_url ?? null,
        }),
      });
      setPinnedKeys((prev) => ({ ...prev, [key]: true }));
    } catch (err) {
      setError(err?.message ?? 'Falha ao fixar gráfico.');
    } finally {
      setPinningKey(null);
    }
  }

  const allEmpty = overview && overview.active_count === 0;

  return (
    <div className="space-y-5">
      {/* Cabeçalho + Seletor Rápido Global de Provedor */}
      <div className="bg-white border border-slate-200 rounded-xl p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-bold text-slate-900">
              💬 Chat Global — Assistente Multi-Aba
            </h1>
            <p className="text-sm text-slate-500 mt-0.5">
              Tire dúvidas, cruze dados e gere gráficos unificados entre todas as 5 bases locais com proteção de PII.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {configuredProviders.length > 0 && (
              <select
                aria-label="Provedor de IA ativo"
                value={activeProvider || ''}
                onChange={(e) => handleQuickSwitchProvider(e.target.value)}
                className="px-3 py-2 border border-slate-300 rounded-lg text-xs font-medium bg-white text-slate-700"
              >
                {configuredProviders.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.model})
                  </option>
                ))}
              </select>
            )}
            <button
              type="button"
              onClick={() => setDialogOpen(true)}
              className="px-3 py-2 bg-slate-900 hover:bg-slate-800 text-white text-xs font-semibold rounded-lg transition-colors"
            >
              ⚙️ Configurar Provedores de IA
            </button>
            {messages.length > 0 && (
              <button
                type="button"
                onClick={handleClear}
                className="px-3 py-2 bg-rose-50 hover:bg-rose-100 text-rose-700 border border-rose-200 text-xs font-medium rounded-lg"
              >
                🗑️ Limpar Conversa
              </button>
            )}
          </div>
        </div>

        {/* Painel de Status & Seletor de Escopo das 5 Bases */}
        <div className="pt-3 border-t border-slate-100">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold text-slate-600 uppercase tracking-wider">
              Escopo de Consulta ({selectedScopes.length} de 5 abas selecionadas)
            </span>
            <button
              type="button"
              onClick={() => setSelectedScopes(ALL_DATA_SCOPES.map((s) => s.id))}
              className="text-xs text-sky-600 hover:underline font-medium"
            >
              Selecionar todas
            </button>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-2">
            {ALL_DATA_SCOPES.map((sc) => {
              const ws = overview?.workspaces?.find((w) => w.scope === sc.id);
              const checked = selectedScopes.includes(sc.id);
              const active = Boolean(ws?.active);
              return (
                <label
                  key={sc.id}
                  data-testid={`scope-pill-${sc.id}`}
                  className={`flex items-center justify-between gap-2 px-3 py-2 rounded-lg border text-xs cursor-pointer transition-colors ${
                    checked
                      ? 'bg-sky-50 border-sky-300 text-slate-900'
                      : 'bg-slate-50 border-slate-200 text-slate-500'
                  }`}
                >
                  <span className="flex items-center gap-2 truncate">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggleScope(sc.id)}
                    />
                    <span className="font-semibold truncate">{sc.label}</span>
                  </span>
                  <span
                    className={`px-1.5 py-0.5 rounded-full text-[10px] font-bold shrink-0 ${
                      active
                        ? 'bg-emerald-100 text-emerald-800'
                        : 'bg-slate-200 text-slate-600'
                    }`}
                  >
                    {ws ? (active ? `${ws.total_records}` : 'Vazia') : '…'}
                  </span>
                </label>
              );
            })}
          </div>
        </div>
      </div>

      {allEmpty && (
        <div className="p-4 bg-amber-50 border border-amber-200 rounded-xl text-xs text-amber-900">
          <strong>Nenhuma das 5 bases locais possui dados importados ainda.</strong> Importe ou sincronize ao menos uma aba para realizar cruzamentos numéricos; você ainda pode tirar dúvidas gerais sobre a estrutura do sistema.
        </div>
      )}

      {error && (
        <div className="p-3 bg-rose-50 border border-rose-200 rounded-xl text-xs text-rose-800 flex items-center justify-between gap-3">
          <span>{error}</span>
          {!activeProvider && (
            <button
              type="button"
              onClick={() => setDialogOpen(true)}
              className="px-3 py-1 bg-rose-700 text-white rounded-lg font-semibold shrink-0"
            >
              Configurar Provedores de IA
            </button>
          )}
        </div>
      )}

      {/* Área de Mensagens */}
      <div className="bg-white border border-slate-200 rounded-xl shadow-sm flex flex-col min-h-[460px]">
        <div className="flex-1 p-5 space-y-4 overflow-y-auto max-h-[60vh]">
          {messages.length === 0 ? (
            <div className="text-center py-8 space-y-4">
              <p className="text-sm text-slate-600 font-medium">
                Faça uma pergunta abrangendo qualquer combinação das 5 abas ou peça um gráfico comparativo:
              </p>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-2 max-w-3xl mx-auto">
                {GLOBAL_SUGGESTIONS.map((s) => (
                  <button
                    key={s}
                    type="button"
                    onClick={() => handleSend(null, s)}
                    className="text-left p-3 rounded-lg border border-slate-200 hover:border-sky-400 hover:bg-sky-50/40 text-xs text-slate-700 transition-colors"
                  >
                    ✨ {s}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            messages.map((msg) => {
              const isUser = msg.role === 'user';
              const display = isUser ? msg.content : extractDisplayContent(msg.content);
              const blocks = isUser ? [] : parseMarkdownBlocks(display);
              return (
                <div
                  key={msg.id}
                  className={`flex flex-col ${isUser ? 'items-end' : 'items-start'} space-y-2`}
                >
                  <div
                    className={`max-w-[90%] rounded-xl px-4 py-3 text-sm ${
                      isUser
                        ? 'bg-sky-600 text-white'
                        : 'bg-slate-50 border border-slate-200 text-slate-800 space-y-2'
                    }`}
                  >
                    {isUser ? (
                      <p className="whitespace-pre-wrap">{display}</p>
                    ) : (
                      blocks.map((blk, i) =>
                        blk.type === 'table' ? (
                          <div key={i} className="overflow-x-auto my-2">
                            <table className="min-w-full text-xs border border-slate-200 bg-white rounded">
                              <thead className="bg-slate-100">
                                <tr>
                                  {blk.headers.map((h, hi) => (
                                    <th key={hi} className="px-2.5 py-1.5 text-left font-semibold border-b">
                                      {h}
                                    </th>
                                  ))}
                                </tr>
                              </thead>
                              <tbody>
                                {blk.rows.map((r, ri) => (
                                  <tr key={ri} className="border-b last:border-b-0">
                                    {r.map((cell, ci) => (
                                      <td key={ci} className="px-2.5 py-1.5">
                                        {cell}
                                      </td>
                                    ))}
                                  </tr>
                                ))}
                              </tbody>
                            </table>
                          </div>
                        ) : (
                          <p key={i} className="whitespace-pre-wrap leading-relaxed">
                            {blk.text}
                          </p>
                        )
                      )
                    )}
                  </div>

                  {!isUser && Array.isArray(msg.charts) && msg.charts.length > 0 && (
                    <div className="w-full max-w-[92%] space-y-3">
                      {msg.charts.map((chart, cIdx) => {
                        const key = `${msg.id}-${cIdx}`;
                        return (
                          <CrossTabChartCard
                            key={key}
                            chart={chart}
                            onPin={(c) => handlePinChart(c, key)}
                            pinning={pinningKey === key}
                            pinned={Boolean(pinnedKeys[key])}
                          />
                        );
                      })}
                    </div>
                  )}
                </div>
              );
            })
          )}
          <div ref={endRef} />
        </div>

        <form onSubmit={handleSend} className="p-4 border-t border-slate-200 flex gap-2">
          <input
            type="text"
            aria-label="Pergunta para o Assistente Global"
            placeholder="Pergunte sobre qualquer aba ou peça um cruzamento (ex.: Compare Horizon e SRC por campus)..."
            value={input}
            onChange={(e) => setInput(e.target.value)}
            disabled={sending}
            className="flex-1 px-4 py-2.5 border border-slate-300 rounded-lg text-sm focus:outline-none focus:ring-2 focus:ring-sky-500"
          />
          <button
            type="submit"
            disabled={sending || !input.trim()}
            className="px-5 py-2.5 bg-sky-600 hover:bg-sky-700 disabled:bg-slate-300 text-white text-sm font-semibold rounded-lg transition-colors"
          >
            {sending ? 'Analisando…' : 'Enviar'}
          </button>
        </form>
      </div>

      <AiProvidersDialog
        isOpen={dialogOpen}
        onClose={() => setDialogOpen(false)}
        onProvidersChanged={(updated) => {
          setProvidersState(updated);
          setError(null);
        }}
      />
    </div>
  );
}
