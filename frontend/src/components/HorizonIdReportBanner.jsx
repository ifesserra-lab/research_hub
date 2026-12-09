import React from 'react';

/**
 * SEP-044 (Issue #4): Exibe o diagnóstico de associação de `horizon_id`
 * retornado no resumo da importação do Horizon v2 (local ou via GitHub).
 */
export default function HorizonIdReportBanner({ report }) {
  if (!report) return null;

  const {
    catalog_present: catalogPresent = false,
    total_missing: totalMissing = 0,
    by_table: byTable = [],
    sample = [],
    omitted = 0,
  } = report;

  if (catalogPresent && totalMissing === 0) {
    return (
      <div
        data-testid="horizon-id-report"
        className="mt-2 rounded border border-emerald-200 bg-emerald-50/70 px-3 py-2 text-xs text-emerald-800"
      >
        100% dos registros associados com <code className="font-mono">horizon_id</code>.
      </div>
    );
  }

  return (
    <div
      data-testid="horizon-id-report"
      className="mt-2 rounded border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900 space-y-2"
    >
      {!catalogPresent && (
        <p className="font-semibold">
          Aviso: arquivo <code className="font-mono">horizon_ids_canonical.json</code> não encontrado no pacote importado.
        </p>
      )}
      {totalMissing > 0 && (
        <p className="font-medium">
          {totalMissing.toLocaleString('pt-BR')} registros sem{' '}
          <code className="font-mono">horizon_id</code>:
        </p>
      )}
      {byTable.length > 0 && (
        <ul className="flex flex-wrap gap-1.5">
          {byTable.map((entry) => (
            <li
              key={entry.table}
              className="rounded bg-amber-100 px-2 py-0.5 font-mono text-[11px] text-amber-950"
            >
              {entry.table} ({entry.entity_type}): {entry.missing.toLocaleString('pt-BR')}
            </li>
          ))}
        </ul>
      )}
      {sample.length > 0 && (
        <div className="max-h-40 overflow-y-auto rounded border border-amber-200 bg-white/80 p-2">
          <ul className="space-y-1">
            {sample.map((item, idx) => (
              <li
                key={`${item.table}-${item.id}-${idx}`}
                className="flex items-center justify-between gap-2 border-b border-amber-100 pb-0.5 last:border-b-0"
              >
                <span className="font-mono text-[11px] text-slate-700">
                  {item.table} #{item.id}
                </span>
                <span className="truncate text-slate-800">
                  {item.label || '—'}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {omitted > 0 && (
        <p className="text-[11px] italic text-amber-800">
          + {omitted.toLocaleString('pt-BR')} registros adicionais omitidos da amostra.
        </p>
      )}
    </div>
  );
}
