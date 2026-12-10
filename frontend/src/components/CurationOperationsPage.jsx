import React, { useState, useEffect, useCallback } from 'react';
import { apiFetch } from '../services/api.js';

const STATUS_FILTERS = [
  { key: 'all', label: 'Todas' },
  { key: 'pending', label: 'Pendentes' },
  { key: 'sent', label: 'Enviadas' },
  { key: 'applied', label: 'Aplicadas' },
  { key: 'already_matched', label: 'Já iguais' },
  { key: 'conflict', label: 'Conflitos' },
  { key: 'invalid', label: 'Inválidas' },
  { key: 'missing_record', label: 'Ausentes' },
  { key: 'superseded', label: 'Substituídas' },
];

const STATUS_BADGE_CLASSES = {
  pending: 'bg-amber-100 text-amber-900 border-amber-200',
  sent: 'bg-blue-100 text-blue-900 border-blue-200',
  applied: 'bg-emerald-100 text-emerald-900 border-emerald-200',
  already_matched: 'bg-emerald-50 text-emerald-800 border-emerald-200',
  conflict: 'bg-rose-100 text-rose-900 border-rose-200',
  invalid: 'bg-rose-100 text-rose-900 border-rose-200',
  missing_record: 'bg-slate-200 text-slate-800 border-slate-300',
  superseded: 'bg-slate-100 text-slate-600 border-slate-200',
};

export default function CurationOperationsPage() {
  const [statusFilter, setStatusFilter] = useState('all');
  const [items, setItems] = useState([]);
  const [counts, setCounts] = useState({
    total: 0,
    pending: 0,
    sent: 0,
    applied: 0,
    already_matched: 0,
    conflict: 0,
    invalid: 0,
    missing_record: 0,
    superseded: 0,
  });
  const [loading, setLoading] = useState(true);
  const [busyOpId, setBusyOpId] = useState(null);
  const [error, setError] = useState(null);

  const loadOperations = useCallback(async (filter) => {
    setLoading(true);
    setError(null);
    try {
      const qs = filter && filter !== 'all' ? `?status=${encodeURIComponent(filter)}` : '';
      const res = await apiFetch(`/horizon-v2/curation/operations${qs}`);
      setItems(res?.items || []);
      if (res?.counts) setCounts(res.counts);
    } catch (err) {
      setError(err?.message ?? 'Falha ao carregar operações de curadoria.');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadOperations(statusFilter);
  }, [statusFilter, loadOperations]);

  async function handleUndo(op) {
    const confirmText =
      op.status === 'invalid'
        ? `Descartar localmente a operação inválida (${op.horizon_id})? Ela será removida apenas da fila local.`
        : op.op === 'merge'
          ? `Cancelar a operação de fusão pendente (mantendo ${op.keep_horizon_id || op.horizon_id})? A fusão não será enviada ao ETL; os registros locais absorvidos só reaparecerão ao reimportar o ZIP.`
          : `Desfazer a operação pendente em "${op.field}" (${op.horizon_id}) e restaurar o valor anterior?`;
    const ok = window.confirm(confirmText);
    if (!ok) return;
    setBusyOpId(op.op_id);
    setError(null);
    try {
      await apiFetch(`/horizon-v2/curation/operations/${encodeURIComponent(op.op_id)}`, {
        method: 'DELETE',
      });
      await loadOperations(statusFilter);
    } catch (err) {
      setError(err?.message ?? 'Falha ao desfazer operação.');
    } finally {
      setBusyOpId(null);
    }
  }

  function countFor(key) {
    if (key === 'all') return counts.total ?? 0;
    return counts[key] ?? 0;
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Operações de Curadoria</h1>
          <p className="mt-1 text-sm text-slate-600">
            Histórico auditável de correções registradas na aba Horizon por <code className="font-mono">horizon_id</code>.
            Operações com status <code className="font-mono">pending</code> ainda podem ser desfeitas localmente.
          </p>
        </div>
        {counts.pending > 0 && (
          <a
            href="/horizon"
            className="inline-flex items-center px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-600 hover:bg-emerald-700 text-white shadow-sm transition-colors"
          >
            Enviar correções ao GitHub ({counts.pending})
          </a>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {STATUS_FILTERS.map((f) => {
          const active = statusFilter === f.key;
          return (
            <button
              key={f.key}
              type="button"
              onClick={() => setStatusFilter(f.key)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors ${
                active
                  ? 'bg-indigo-600 text-white border-indigo-600'
                  : 'bg-white text-slate-700 border-slate-300 hover:bg-slate-50'
              }`}
            >
              {f.label}{' '}
              <span
                className={`ml-1 inline-block rounded-full px-1.5 py-0.2 text-[11px] tabular-nums ${
                  active ? 'bg-indigo-500 text-white' : 'bg-slate-100 text-slate-700'
                }`}
              >
                {countFor(f.key)}
              </span>
            </button>
          );
        })}
      </div>

      {error && (
        <div className="p-3 rounded-lg border border-rose-200 bg-rose-50 text-sm text-rose-800">
          {error}
        </div>
      )}

      <div className="bg-white border border-slate-200 rounded-xl shadow-sm overflow-x-auto">
        {loading ? (
          <div className="p-6 text-sm text-slate-500">Carregando operações…</div>
        ) : items.length === 0 ? (
          <div className="p-6 text-sm text-slate-500">
            Nenhuma operação de curadoria encontrada para o filtro selecionado.
          </div>
        ) : (
          <table className="min-w-full divide-y divide-slate-200 text-xs">
            <thead className="bg-slate-50 text-left text-slate-600 uppercase tracking-wider">
              <tr>
                <th className="px-4 py-3">Entidade / Horizon ID</th>
                <th className="px-4 py-3">Operação / Campo</th>
                <th className="px-4 py-3">Anterior → Novo</th>
                <th className="px-4 py-3">Motivo</th>
                <th className="px-4 py-3">Autor / Data (UTC)</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3 text-right">Ações</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {items.map((op) => {
                const badgeClass =
                  STATUS_BADGE_CLASSES[op.status] || 'bg-slate-100 text-slate-700 border-slate-200';
                return (
                  <tr key={op.op_id} className="hover:bg-slate-50/70">
                    <td className="px-4 py-3 align-top">
                      <div className="font-semibold text-slate-800">{op.entity_type}</div>
                      <code className="font-mono text-[11px] text-slate-600 break-all">
                        {op.horizon_id}
                      </code>
                    </td>
                    <td className="px-4 py-3 align-top font-mono text-slate-800">
                      <span
                        className={`text-[10px] uppercase px-1.5 py-0.5 rounded mr-1 ${
                          op.op === 'merge'
                            ? 'bg-purple-100 text-purple-900 font-semibold'
                            : 'bg-slate-100 text-slate-800'
                        }`}
                      >
                        {op.op}
                      </span>
                      {op.op === 'merge' ? 'fusão de duplicatas' : op.field || '—'}
                    </td>
                    <td className="px-4 py-3 align-top">
                      {op.op === 'merge' ? (
                        <div className="space-y-1">
                          <div className="text-slate-800 font-medium break-all">
                            Mantido: <code className="font-mono text-[11px]">{op.keep_horizon_id || op.horizon_id}</code>
                          </div>
                          <div className="text-slate-600 break-all">
                            Absorvidos:{' '}
                            <code className="font-mono text-[11px]">
                              {(op.merged_horizon_ids || []).join(', ') || '—'}
                            </code>
                          </div>
                        </div>
                      ) : (
                        <>
                          <div className="text-slate-500 line-through break-all">
                            {op.old_value ?? '∅'}
                          </div>
                          <div className="font-medium text-slate-900 break-all">
                            {op.new_value ?? '∅'}
                          </div>
                        </>
                      )}
                    </td>
                    <td className="px-4 py-3 align-top text-slate-700 max-w-xs">
                      {op.reason}
                    </td>
                    <td className="px-4 py-3 align-top text-slate-600">
                      <div className="font-medium text-slate-800">{op.author}</div>
                      <div className="font-mono text-[11px]">{op.created_at}</div>
                    </td>
                    <td className="px-4 py-3 align-top">
                      <span
                        className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium border ${badgeClass}`}
                      >
                        {op.status}
                      </span>
                      {op.status === 'conflict' && op.report_source_value && (
                        <div className="mt-1.5 p-1.5 rounded bg-amber-50 border border-amber-200 text-[11px] text-amber-900">
                          <span className="font-semibold">Valor na fonte (ETL):</span>{' '}
                          <code className="font-mono break-all">{op.report_source_value}</code>
                        </div>
                      )}
                      {op.status === 'invalid' && op.report_reason && (
                        <div className="mt-1.5 p-1.5 rounded bg-rose-50 border border-rose-200 text-[11px] text-rose-900">
                          <span className="font-semibold">Motivo (ETL):</span> {op.report_reason}
                        </div>
                      )}
                    </td>
                    <td className="px-4 py-3 align-top text-right">
                      {op.status === 'pending' ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleUndo(op)}
                          className="px-2.5 py-1 rounded border border-rose-300 bg-white text-rose-700 hover:bg-rose-50 font-medium disabled:opacity-50"
                        >
                          {busyOpId === op.op_id ? 'Desfazendo…' : 'Desfazer'}
                        </button>
                      ) : op.status === 'invalid' ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleUndo(op)}
                          className="px-2.5 py-1 rounded border border-rose-300 bg-white text-rose-700 hover:bg-rose-50 font-medium disabled:opacity-50"
                        >
                          {busyOpId === op.op_id ? 'Descartando…' : 'Descartar'}
                        </button>
                      ) : (
                        <span className="text-slate-400">—</span>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
