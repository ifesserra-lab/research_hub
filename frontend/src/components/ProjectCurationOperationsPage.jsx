import React, { useState, useEffect, useCallback } from 'react';
import { apiFetch } from '../services/api.js';

const BASE_FILTERS = [
  { key: 'all', label: 'Todas' },
  { key: 'pending', label: 'Pendentes' },
  { key: 'sent', label: 'Enviadas' },
  { key: 'applied', label: 'Aplicadas' },
  { key: 'already_matched', label: 'Já iguais' },
  { key: 'conflict', label: 'Conflitos' },
  { key: 'invalid', label: 'Inválidas' },
  { key: 'missing_record', label: 'Ausentes' },
];

const STATUS_BADGE_CLASSES = {
  pending: 'bg-amber-100 text-amber-900 border-amber-200',
  sent: 'bg-blue-100 text-blue-900 border-blue-200',
  pending_removal: 'bg-orange-100 text-orange-900 border-orange-200',
  applied: 'bg-emerald-100 text-emerald-900 border-emerald-200',
  already_matched: 'bg-emerald-50 text-emerald-800 border-emerald-200',
  conflict: 'bg-rose-100 text-rose-900 border-rose-200',
  superseded: 'bg-slate-100 text-slate-600 border-slate-200',
  invalid: 'bg-rose-100 text-rose-900 border-rose-200',
  missing_record: 'bg-slate-200 text-slate-800 border-slate-300',
};

export default function ProjectCurationOperationsPage({
  project = 'src',
  title = 'Operações de Curadoria',
  backHref = '/src',
}) {
  const [statusFilter, setStatusFilter] = useState('all');
  const [items, setItems] = useState([]);
  const [counts, setCounts] = useState({
    total: 0,
    pending: 0,
    sent: 0,
    pending_removal: 0,
    applied: 0,
    already_matched: 0,
    conflict: 0,
    superseded: 0,
    invalid: 0,
    missing_record: 0,
  });
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [busyOpId, setBusyOpId] = useState(null);
  const [error, setError] = useState(null);
  const [reportNotice, setReportNotice] = useState(null);

  const filters =
    project === 'src'
      ? [...BASE_FILTERS, { key: 'superseded', label: 'Substituídas' }]
      : [...BASE_FILTERS, { key: 'pending_removal', label: 'A remover' }];

  const loadOperations = useCallback(
    async (filter) => {
      setLoading(true);
      setError(null);
      try {
        const qs = new URLSearchParams({ project });
        if (filter && filter !== 'all') qs.set('status', filter);
        const res = await apiFetch(`/curation/operations?${qs.toString()}`);
        setItems(res?.items || []);
        if (res?.counts) setCounts(res.counts);
      } catch (err) {
        setError(err?.message ?? 'Falha ao carregar operações de curadoria.');
      } finally {
        setLoading(false);
      }
    },
    [project]
  );

  useEffect(() => {
    loadOperations(statusFilter);
  }, [statusFilter, loadOperations]);

  async function handleRefreshReport() {
    setRefreshing(true);
    setError(null);
    setReportNotice(null);
    try {
      const res = await apiFetch(
        `/curation/operations/refresh-report?project=${encodeURIComponent(project)}`,
        { method: 'POST' }
      );
      if (res?.report_present) {
        setReportNotice(
          `Relatório reconciliado: ${res.updated ?? 0} operação(ões) atualizada(s), ${res.reapplied ?? 0} reaplicada(s) localmente.`
        );
      } else {
        setReportNotice('Nenhum relatório de curadoria encontrado ainda no repositório.');
      }
      await loadOperations(statusFilter);
    } catch (err) {
      setError(err?.message ?? 'Falha ao atualizar relatório de curadoria.');
    } finally {
      setRefreshing(false);
    }
  }

  async function handleUndoOrDiscard(op) {
    const confirmText =
      op.status === 'invalid'
        ? `Descartar localmente a operação inválida (${op.record_id})? Ela será removida apenas da fila local.`
        : op.status === 'pending_removal'
          ? `Cancelar a remoção agendada para "${op.field}" (${op.record_id})?`
          : `Desfazer a operação pendente em "${op.field}" (${op.record_id}) e restaurar o valor anterior?`;
    if (!window.confirm(confirmText)) return;
    setBusyOpId(op.op_id);
    setError(null);
    try {
      await apiFetch(
        `/curation/operations/${encodeURIComponent(op.op_id)}?project=${encodeURIComponent(project)}`,
        { method: 'DELETE' }
      );
      await loadOperations(statusFilter);
    } catch (err) {
      setError(err?.message ?? 'Falha ao remover operação.');
    } finally {
      setBusyOpId(null);
    }
  }

  async function handleMarkRemoval(op) {
    const ok = window.confirm(
      `Marcar "${op.field}" (${op.record_id}) para remoção no próximo envio ao GitHub? A operação será retirada de data/curadoria.json.`
    );
    if (!ok) return;
    setBusyOpId(op.op_id);
    setError(null);
    try {
      await apiFetch(
        `/curation/operations/${encodeURIComponent(op.op_id)}/mark-removal?project=${encodeURIComponent(project)}`,
        { method: 'POST' }
      );
      await loadOperations(statusFilter);
    } catch (err) {
      setError(err?.message ?? 'Falha ao marcar operação para remoção.');
    } finally {
      setBusyOpId(null);
    }
  }

  const pendingUploadCount =
    (counts.pending ?? 0) + (project === 'egressos_dados' ? counts.pending_removal ?? 0 : 0);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">{title}</h1>
          <p className="mt-1 text-sm text-slate-600">
            Histórico auditável de correções registradas para{' '}
            <code className="font-mono">{project === 'src' ? 'estado/curadoria.json' : 'data/curadoria.json'}</code>.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={refreshing}
            onClick={handleRefreshReport}
            className="px-3.5 py-2 rounded-lg text-xs font-semibold border border-slate-300 bg-white hover:bg-slate-50 text-slate-700 shadow-sm disabled:opacity-50"
          >
            {refreshing ? 'Atualizando…' : 'Atualizar relatório'}
          </button>
          {pendingUploadCount > 0 && (
            <a
              href={backHref}
              className="inline-flex items-center px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-600 hover:bg-emerald-700 text-white shadow-sm transition-colors"
            >
              Enviar correções ao GitHub ({pendingUploadCount})
            </a>
          )}
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {filters.map((f) => {
          const active = statusFilter === f.key;
          const cnt = f.key === 'all' ? counts.total ?? 0 : counts[f.key] ?? 0;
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
                {cnt}
              </span>
            </button>
          );
        })}
      </div>

      {reportNotice && (
        <div
          data-testid="report-refresh-notice"
          className="p-3 rounded-lg border border-emerald-200 bg-emerald-50 text-sm text-emerald-800"
        >
          {reportNotice}
        </div>
      )}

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
                <th className="px-4 py-3">{project === 'src' ? 'Ação / Processo' : 'Slug'}</th>
                <th className="px-4 py-3">Campo</th>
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
                const canMarkRemoval =
                  project === 'egressos_dados' &&
                  ['sent', 'applied', 'conflict'].includes(op.status);
                return (
                  <tr key={op.op_id} className="hover:bg-slate-50/70">
                    <td className="px-4 py-3 align-top">
                      <code className="font-mono text-[11px] font-semibold text-slate-800 break-all">
                        {op.record_id}
                      </code>
                      {op.processo && (
                        <div className="text-[11px] text-slate-500 font-mono">{op.processo}</div>
                      )}
                    </td>
                    <td className="px-4 py-3 align-top font-mono text-slate-800">{op.field}</td>
                    <td className="px-4 py-3 align-top">
                      <div className="text-slate-500 line-through break-all">
                        {op.old_value ?? '∅'}
                      </div>
                      <div className="font-medium text-slate-900 break-all">{op.new_value}</div>
                    </td>
                    <td className="px-4 py-3 align-top text-slate-700 max-w-xs">{op.reason}</td>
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
                          <span className="font-semibold">Valor na fonte:</span>{' '}
                          <code className="font-mono break-all">{op.report_source_value}</code>
                        </div>
                      )}
                      {op.status === 'invalid' && op.report_reason && (
                        <div className="mt-1.5 p-1.5 rounded bg-rose-50 border border-rose-200 text-[11px] text-rose-900">
                          <span className="font-semibold">Motivo:</span> {op.report_reason}
                        </div>
                      )}
                    </td>
                    <td className="px-4 py-3 align-top text-right">
                      {op.status === 'pending' ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleUndoOrDiscard(op)}
                          className="px-2.5 py-1 rounded border border-rose-300 bg-white text-rose-700 hover:bg-rose-50 font-medium disabled:opacity-50"
                        >
                          Desfazer
                        </button>
                      ) : op.status === 'invalid' ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleUndoOrDiscard(op)}
                          className="px-2.5 py-1 rounded border border-rose-300 bg-white text-rose-700 hover:bg-rose-50 font-medium disabled:opacity-50"
                        >
                          Descartar
                        </button>
                      ) : op.status === 'pending_removal' ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleUndoOrDiscard(op)}
                          className="px-2.5 py-1 rounded border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 font-medium disabled:opacity-50"
                        >
                          Cancelar remoção
                        </button>
                      ) : canMarkRemoval ? (
                        <button
                          type="button"
                          disabled={busyOpId === op.op_id}
                          onClick={() => handleMarkRemoval(op)}
                          className="px-2.5 py-1 rounded border border-orange-300 bg-white text-orange-800 hover:bg-orange-50 font-medium disabled:opacity-50"
                        >
                          Remover no próximo envio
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
