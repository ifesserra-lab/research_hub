import React, { useState } from 'react';

// SEP-031 FR-003: o campo resolvido segue a entidade ("name" ou "title"); o
// núcleo Rust confere contra o registry e recusa um payload sem ele.
const LABELS = { name: 'Nome', title: 'Título' };

export default function MergeModal({
  entityName,
  resolverField = 'name',
  selectedIds,
  requireReason = false,
  onMerge,
  onCancel,
}) {
  const [resolvedName, setResolvedName] = useState('');
  const [reason, setReason] = useState('');
  const label = LABELS[resolverField] || resolverField;

  const canConfirm = resolvedName.trim().length > 0 && (!requireReason || reason.trim().length > 0);

  const handleMerge = () => {
    if (!canConfirm) return;
    if (requireReason) {
      onMerge(selectedIds, { [resolverField]: resolvedName }, reason.trim());
    } else {
      onMerge(selectedIds, { [resolverField]: resolvedName });
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-900/50 backdrop-blur-sm">
      <div className="w-full max-w-md p-6 bg-white rounded-lg shadow-xl ring-1 ring-slate-900/5">
        <h3 className="mb-2 text-lg font-semibold text-slate-900">Fusão de {entityName}</h3>
        <p className="mb-4 text-sm text-slate-500">IDs selecionados: {selectedIds.join(', ')}</p>
        
        <div className="mb-4">
          <label className="block mb-2 text-sm font-medium text-slate-700">{label} final da entidade resultante:</label>
          <input 
            type="text" 
            value={resolvedName} 
            onChange={e => setResolvedName(e.target.value)} 
            className="w-full px-3 py-2 border border-slate-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-indigo-500"
            placeholder={`Digite o ${label.toLowerCase()} final...`}
          />
        </div>

        {requireReason && (
          <div className="mb-6">
            <label
              htmlFor="merge-curation-reason"
              className="block mb-2 text-sm font-medium text-slate-700"
            >
              Motivo da fusão <span className="text-rose-600">*</span>
            </label>
            <textarea
              id="merge-curation-reason"
              rows={2}
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              className="w-full px-3 py-2 text-sm border border-slate-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-indigo-500"
              placeholder="Ex.: Mesmo pesquisador com cadastro duplicado no SigPesq"
            />
          </div>
        )}
        
        <div className="flex justify-end space-x-3">
          <button 
            onClick={onCancel}
            className="px-4 py-2 text-sm font-medium text-slate-700 bg-white border border-slate-300 rounded-md hover:bg-slate-50 focus:outline-none focus:ring-2 focus:ring-indigo-500"
          >
            Cancelar
          </button>
          <button 
            onClick={handleMerge}
            disabled={!canConfirm}
            className="px-4 py-2 text-sm font-medium text-white bg-indigo-600 border border-transparent rounded-md hover:bg-indigo-700 focus:outline-none focus:ring-2 focus:ring-indigo-500 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            Confirmar Fusão
          </button>
        </div>
      </div>
    </div>
  );
}
