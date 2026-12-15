import React, { useState, useEffect } from 'react';
import ProjectStatusBadge from './ProjectStatusBadge';
import { apiFetch } from '../services/api';

const RELATIONAL_FIELD_TARGETS = {
  campus: { target: 'campuses', label: 'Campus' },
  research_group: { target: 'groups', label: 'Grupo de Pesquisa' },
  organization: { target: 'organizations', label: 'Organização' },
};

const ETL_ACCEPTED_FIELDS = {
  person: ['campus', 'name'],
  research_group: ['campus'],
  initiative: ['campus', 'status'],
  organization: ['name'],
};

const VALID_ENTITY_ROUTES = new Set([
  'researchers',
  'articles',
  'groups',
  'initiatives',
  'advisorships',
  'awards',
  'students',
  'campuses',
  'organizations',
  'fellowships',
  'proficiencies',
  'professional_activities',
  'knowledge_areas',
  'languages',
  'research_productions',
]);

function formatStructuredValue(val) {
  if (val === null || val === undefined) return '-';
  if (Array.isArray(val)) {
    if (val.length === 0) return '-';
    if (val.every((item) => typeof item !== 'object' || item === null)) {
      return val.join(', ');
    }
    return (
      <ul className="list-disc pl-4 mt-1 space-y-1">
        {val.map((subItem, i) => (
          <li key={i}>{formatStructuredValue(subItem)}</li>
        ))}
      </ul>
    );
  }
  if (typeof val === 'object') {
    return (
      <div className="pl-3 mt-1 border-l-2 border-slate-200 space-y-1">
        {Object.entries(val).map(([subK, subV]) => (
          <div key={subK}>
            <span className="font-medium text-slate-700 capitalize">{subK.replace(/_/g, ' ')}:</span>{' '}
            {formatStructuredValue(subV)}
          </div>
        ))}
      </div>
    );
  }
  return String(val);
}

export default function EntityForm({
  initialData = {},
  fields,
  onSubmit,
  onCancel,
  basePath = '/dashboard',
  showHorizonId = false,
  curationSyncFields = null,
}) {
  const [data, setData] = useState(initialData);
  const [copiedHid, setCopiedHid] = useState(false);
  const [reason, setReason] = useState('');
  const [reasonError, setReasonError] = useState('');
  const [relationalOptions, setRelationalOptions] = useState({});
  const isEditing = initialData.id !== undefined && initialData.id !== null;
  const horizonId = typeof initialData.horizon_id === 'string' ? initialData.horizon_id.trim() : '';
  const isAdvisorshipRecord = horizonId.startsWith('advisorship:');
  const horizonEntityType = horizonId.includes(':') ? horizonId.split(':')[0] : '';
  const hasCustomCuration = Array.isArray(curationSyncFields) && curationSyncFields.length > 0;
  const etlAcceptedFields = hasCustomCuration
    ? curationSyncFields
    : ETL_ACCEPTED_FIELDS[horizonEntityType] || [];

  useEffect(() => {
    if (!showHorizonId || !isEditing) return;
    const needed = new Set();
    for (const f of fields || []) {
      const rel = RELATIONAL_FIELD_TARGETS[f.name];
      if (rel) needed.add(rel.target);
    }
    if (needed.size === 0) return;
    let active = true;
    for (const target of needed) {
      Promise.resolve(apiFetch(`/horizon-v2/curation/relational-options?target=${encodeURIComponent(target)}`))
        .then((opts) => {
          if (active && Array.isArray(opts)) {
            setRelationalOptions((prev) => ({ ...prev, [target]: opts }));
          }
        })
        .catch(() => {
          // ignore if unavailable in mock/offline tests
        });
    }
    return () => {
      active = false;
    };
  }, [showHorizonId, isEditing, fields]);

  const handleCopyHorizonId = async () => {
    if (!horizonId) return;
    try {
      await navigator.clipboard?.writeText(horizonId);
      setCopiedHid(true);
      setTimeout(() => setCopiedHid(false), 1800);
    } catch {
      // ignore clipboard errors in restricted environments
    }
  };

  const handleChange = (name, value, type) => {
    let parsedValue = value;
    if (type === 'number' && value !== '') {
      parsedValue = Number(value);
    }
    setData((prev) => ({ ...prev, [name]: parsedValue }));
  };

  const handleSubmit = (e) => {
    e.preventDefault();
    if ((showHorizonId || hasCustomCuration) && isEditing) {
      if (showHorizonId && isAdvisorshipRecord) {
        setReasonError('');
        onSubmit(data);
        return;
      }
      const changedEtl = Object.keys(data).some(
        (k) => etlAcceptedFields.includes(k) && data[k] !== initialData[k],
      );
      if (changedEtl && !reason.trim()) {
        setReasonError('O motivo da correção é obrigatório.');
        return;
      }
      setReasonError('');
      onSubmit(changedEtl ? { ...data, _curation_reason: reason.trim() } : data);
      return;
    }
    onSubmit(data);
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="p-6 mb-6 bg-white border border-slate-200 rounded-lg shadow-sm"
    >
      <h3 className="mb-4 text-lg font-semibold text-slate-900">
        {initialData.id ? 'Editar' : 'Criar'}
      </h3>
      {showHorizonId && isEditing && !isAdvisorshipRecord && (
        <div
          data-testid="horizon-id-banner"
          className="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-md border border-indigo-200 bg-indigo-50/70 px-3 py-2 text-sm"
        >
          <div className="min-w-0">
            <span className="text-xs font-semibold uppercase tracking-wide text-indigo-700 mr-2">
              Horizon ID
            </span>
            {horizonId ? (
              <code className="font-mono text-xs text-slate-800 break-all">{horizonId}</code>
            ) : (
              <span className="text-xs italic text-slate-500">Sem horizon_id associado</span>
            )}
          </div>
          {horizonId && (
            <button
              type="button"
              onClick={handleCopyHorizonId}
              className="shrink-0 rounded border border-indigo-300 bg-white px-2.5 py-1 text-xs font-medium text-indigo-700 hover:bg-indigo-100 transition-colors"
            >
              {copiedHid ? 'Copiado!' : 'Copiar'}
            </button>
          )}
        </div>
      )}
      {showHorizonId && isEditing && !isAdvisorshipRecord && (
        <div
          data-testid="horizon-etl-fields-notice"
          className="mb-4 rounded-md border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-700"
        >
          {etlAcceptedFields.length > 0 ? (
            <>
              Campos sincronizáveis com o <code>horizon_etl</code>:{' '}
              <span className="font-mono font-semibold">{etlAcceptedFields.join(', ')}</span>.
              Edições em outros campos atualizam apenas a base local (sem exigir motivo).
            </>
          ) : (
            <>
              Edições nesta entidade atualizam apenas a base local e não geram operações de curadoria para o <code>horizon_etl</code>.
            </>
          )}
        </div>
      )}
      {showHorizonId && isEditing && isAdvisorshipRecord && (
        <div
          data-testid="advisorship-local-only-notice"
          className="mb-4 rounded-md border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900"
        >
          Orientações (<code>advisorship</code>) ainda não são sincronizadas com o Horizon ETL — as alterações serão salvas apenas na base local.
        </div>
      )}
      <div className="space-y-4">
        {fields.map((f) => {
          if (f.type === 'json_readonly') {
            let items = [];
            let parseError = null;
            try {
              const parsed = data[f.name] ? JSON.parse(data[f.name]) : [];
              items = Array.isArray(parsed) ? parsed : parsed ? [parsed] : [];
            } catch (e) {
              parseError = e.message;
            }

            // Map column names (including singular/alias columns) to entity routes
            const getRoute = (colName) => {
              if (
                colName === 'research_groups' ||
                colName === 'research_group' ||
                colName === 'external_research_group'
              ) {
                return 'groups';
              }
              if (colName === 'campus') return 'campuses';
              if (
                colName === 'organizations' ||
                colName === 'organization' ||
                colName === 'demandante' ||
                colName === 'external_partner'
              ) {
                return 'organizations';
              }
              if (
                colName === 'researchers' ||
                colName === 'team' ||
                colName === 'members' ||
                colName === 'leaders'
              ) {
                return 'researchers';
              }
              return colName;
            };
            const route = getRoute(f.name);
            const isRoutableEntity = VALID_ENTITY_ROUTES.has(route);

            return (
              <div key={f.name}>
                <label className="block mb-1 text-sm font-medium text-slate-700">{f.label}</label>
                <div className="p-3 bg-slate-50 border border-slate-200 rounded max-h-48 overflow-y-auto text-sm">
                  {parseError ? (
                    <span className="text-red-600 font-medium">
                      Erro ao ler vínculos: {parseError}
                    </span>
                  ) : items.length > 0 ? (
                    <ul className="list-disc pl-5 space-y-2">
                      {items.map((item, idx) => {
                        if (item.id && isRoutableEntity) {
                          return (
                            <li key={idx}>
                              <a
                                href={`${basePath}/${route}?openId=${item.id}`}
                                className="text-indigo-600 hover:text-indigo-800 hover:underline cursor-pointer font-medium"
                              >
                                ID: {item.id} - {item.name || item.title || 'Sem nome'}
                              </a>
                            </li>
                          );
                        } else {
                          return (
                            <li
                              key={idx}
                              className="text-slate-600 text-xs border border-slate-200 rounded p-2 bg-white"
                            >
                              {Object.entries(item).map(([k, v]) => (
                                <div key={k} className="mb-1 last:mb-0">
                                  <span className="font-semibold text-slate-800 capitalize">
                                    {k.replace(/_/g, ' ')}:
                                  </span>{' '}
                                  {formatStructuredValue(v)}
                                </div>
                              ))}
                            </li>
                          );
                        }
                      })}
                    </ul>
                  ) : (
                    <span className="text-slate-400">Nenhum vínculo.</span>
                  )}
                </div>
                {showHorizonId && isEditing && RELATIONAL_FIELD_TARGETS[f.name] && (() => {
                  const relMeta = RELATIONAL_FIELD_TARGETS[f.name];
                  const opts = relationalOptions[relMeta.target] || [];
                  const currentVal = typeof data[f.name] === 'string' && !data[f.name].trim().startsWith('{') && !data[f.name].trim().startsWith('[')
                    ? data[f.name]
                    : (items[0]?.horizon_id || (opts.find((o) => o.id === items[0]?.id)?.horizon_id ?? ''));
                  return (
                    <div className="mt-2">
                      <label
                        htmlFor={`rel-select-${f.name}`}
                        className="block text-xs font-medium text-indigo-700 mb-1"
                      >
                        Alterar {relMeta.label} (grava horizon_id na curadoria)
                      </label>
                      <select
                        id={`rel-select-${f.name}`}
                        aria-label={`Alterar ${relMeta.label}`}
                        value={currentVal}
                        onChange={(e) => handleChange(f.name, e.target.value, 'text')}
                        className="w-full px-3 py-1.5 text-xs bg-white border border-indigo-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500"
                      >
                        <option value="">— Selecione ({relMeta.label}) —</option>
                        {opts.map((opt) => (
                          <option
                            key={opt.id}
                            value={opt.horizon_id || ''}
                            disabled={!opt.horizon_id}
                          >
                            {opt.name} {opt.horizon_id ? `(${opt.horizon_id})` : '(sem horizon_id)'}
                          </option>
                        ))}
                      </select>
                    </div>
                  );
                })()}
              </div>
            );
          }

          // The id is always backend-assigned, continuing the ZIP import's own
          // numbering — it is only ever shown, never hand-entered, on create.
          const idLocked = f.name === 'id' && !isEditing;

          return (
            <div key={f.name}>
              <div className="flex items-center justify-between mb-1">
                <label className="block text-sm font-medium text-slate-700">{f.label}</label>
                {f.name === 'status' && (
                  <ProjectStatusBadge status={data[f.name]} showRaw />
                )}
              </div>
              <input
                type={f.type || 'text'}
                value={idLocked ? '' : data[f.name] || ''}
                placeholder={idLocked ? 'Automático' : undefined}
                onChange={(e) => handleChange(f.name, e.target.value, f.type)}
                required={f.required && !idLocked}
                readOnly={idLocked}
                disabled={idLocked}
                className="w-full px-3 py-2 border border-slate-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-indigo-500 disabled:bg-slate-100 disabled:text-slate-400"
              />
            </div>
          );
        })}
      </div>
      {((showHorizonId && !isAdvisorshipRecord) || hasCustomCuration) && isEditing && (
        <div className="mt-5 pt-4 border-t border-slate-200">
          <label
            htmlFor="curation-reason"
            className="block text-sm font-medium text-slate-800 mb-1"
          >
            Motivo da correção <span className="text-rose-600">*</span>
          </label>
          <textarea
            id="curation-reason"
            rows={2}
            value={reason}
            onChange={(e) => {
              setReason(e.target.value);
              if (reasonError) setReasonError('');
            }}
            placeholder="Ex.: Lotado no campus Vitória desde 2024 (portaria nº …)"
            className="w-full px-3 py-2 text-sm border border-slate-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500"
          />
          {reasonError && (
            <p className="mt-1 text-xs font-medium text-rose-600">{reasonError}</p>
          )}
        </div>
      )}
      <div className="flex justify-end mt-6 space-x-3">
        <button
          type="button"
          onClick={onCancel}
          className="px-4 py-2 text-sm font-medium text-slate-700 bg-white border border-slate-300 rounded-md hover:bg-slate-50 focus:outline-none focus:ring-2 focus:ring-indigo-500"
        >
          Cancelar
        </button>
        <button
          type="submit"
          className="px-4 py-2 text-sm font-medium text-white bg-indigo-600 border border-transparent rounded-md hover:bg-indigo-700 focus:outline-none focus:ring-2 focus:ring-indigo-500"
        >
          Salvar
        </button>
      </div>
    </form>
  );
}
