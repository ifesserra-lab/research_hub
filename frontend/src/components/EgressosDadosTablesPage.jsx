import React, { useState, useEffect, useCallback } from 'react';
import { useLatestRequest, clampedOffset } from '../hooks/usePaging';
import { apiFetch } from '../services/api.js';
import TableAnalyticsPanel from './TableAnalyticsPanel.jsx';
import FilterBuilderBar, { serializeFilterSpec } from './FilterBuilderBar.jsx';
import CustomChartModal from './CustomChartModal.jsx';

function formatCellValue(val) {
  if (val === null || val === undefined) return '—';
  if (typeof val === 'boolean') return val ? 'Sim' : 'Não';
  if (typeof val === 'number') return String(val);
  if (typeof val === 'string') return val || '—';
  if (Array.isArray(val)) {
    if (val.length === 0) return '[]';
    if (val.every((v) => typeof v === 'string' || typeof v === 'number')) {
      return val.slice(0, 4).join(', ') + (val.length > 4 ? ` (+${val.length - 4})` : '');
    }
    return `[${val.length} itens]`;
  }
  if (typeof val === 'object') {
    return JSON.stringify(val);
  }
  return String(val);
}

function setDirty(flag) {
  window.dispatchEvent(new CustomEvent('egressos-dados:dirty', { detail: Boolean(flag) }));
  document.dispatchEvent(new CustomEvent('egressos-dados:dirty', { detail: Boolean(flag) }));
}

function getRowNumericId(row) {
  return row?._row_id ?? row?.id;
}

const PUBLICATION_LABELS = {
  pii: {
    label: 'PII (Sensível)',
    badgeClass: 'bg-rose-100 text-rose-800 border-rose-200',
  },
  interno: {
    label: 'Interno',
    badgeClass: 'bg-amber-100 text-amber-800 border-amber-200',
  },
  publicavel: {
    label: 'Publicável',
    badgeClass: 'bg-emerald-100 text-emerald-800 border-emerald-200',
  },
};

const ROLE_LABELS = {
  entrada: {
    label: 'Entrada (Fonte)',
    badgeClass: 'bg-sky-100 text-sky-800 border-sky-200',
  },
  saida: {
    label: 'Saída (Derivado)',
    badgeClass: 'bg-indigo-100 text-indigo-800 border-indigo-200',
  },
};

export default function EgressosDadosTablesPage() {
  const [catalog, setCatalog] = useState(null);
  const [activeFileKey, setActiveFileKey] = useState('alunos');
  const [activeSection, setActiveSection] = useState('');
  const [categoryFilter, setCategoryFilter] = useState('all');
  const [fileFilter, setFileFilter] = useState('');
  const [page, setPage] = useState({
    items: [],
    total: 0,
    limit: 50,
    offset: 0,
    columns: [],
    entity_group: 'none',
    is_map_section: false,
  });
  const [searchInput, setSearchInput] = useState('');
  const [appliedSearch, setAppliedSearch] = useState('');
  const [sortCol, setSortCol] = useState('');
  const [sortOrder, setSortOrder] = useState('asc');
  const [filterSpec, setFilterSpec] = useState({ logic: 'and', rules: [] });
  const [chartModalOpen, setChartModalOpen] = useState(false);
  const [forceOpenAnalytics, setForceOpenAnalytics] = useState(0);
  const [offset, setOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [importingDefault, setImportingDefault] = useState(false);
  const [feedback, setFeedback] = useState(null);
  const [propagateDelete, setPropagateDelete] = useState(false);

  // Modal de criação/edição de registro
  const [modalOpen, setModalOpen] = useState(false);
  const [editingRowId, setEditingRowId] = useState(null);
  const [formValues, setFormValues] = useState({});
  const [originalFormValues, setOriginalFormValues] = useState({});
  const [curationReason, setCurationReason] = useState('');
  const [rawJsonDraft, setRawJsonDraft] = useState('');
  const [useRawJsonMode, setUseRawJsonMode] = useState(false);
  const [propagateEdit, setPropagateEdit] = useState(false);
  const [modalError, setModalError] = useState(null);

  // Modal de metadados de nível de arquivo (envelope FR-007)
  const [envelopeOpen, setEnvelopeOpen] = useState(false);
  const [envelopeText, setEnvelopeText] = useState('{}');
  const [envelopeError, setEnvelopeError] = useState(null);

  const loadCatalog = useCallback(async () => {
    try {
      const data = await apiFetch('/egressos-dados/catalog');
      if (data && Array.isArray(data.files)) {
        setCatalog(data);
        const params = new URLSearchParams(window.location.search || '');
        const tabParam = params.get('tab');
        const found = data.files.find((f) => f.file_key === tabParam);
        setActiveFileKey((prev) => {
          if (found) return found.file_key;
          if (prev && data.files.some((f) => f.file_key === prev)) return prev;
          return data.files[0]?.file_key || 'alunos';
        });
        setActiveSection((prev) => {
          if (found) return found.primary_section;
          if (prev) return prev;
          return data.files[0]?.primary_section || '';
        });
      }
    } catch (err) {
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    }
  }, []);

  useEffect(() => {
    loadCatalog();
    const onImported = () => loadCatalog();
    window.addEventListener('egressos-dados:imported', onImported);
    document.addEventListener('egressos-dados:imported', onImported);
    return () => {
      window.removeEventListener('egressos-dados:imported', onImported);
      document.removeEventListener('egressos-dados:imported', onImported);
    };
  }, [loadCatalog]);

  const currentFileDef =
    catalog?.files?.find((f) => f.file_key === activeFileKey) || null;

  const effectiveSection =
    activeSection || currentFileDef?.primary_section || '';

  const serializedFilters = serializeFilterSpec(filterSpec);

  // SEP-031 B-05: só a consulta mais recente (aba, seção, busca, página ou
  // ordenação) chega à tela.
  const beginRequest = useLatestRequest();

  const loadRows = useCallback(async () => {
    if (!activeFileKey || !effectiveSection) return;
    const isCurrent = beginRequest();
    setLoading(true);
    try {
      const qs = new URLSearchParams();
      qs.set('section', effectiveSection);
      qs.set('limit', '50');
      qs.set('offset', String(offset));
      if (appliedSearch) qs.set('search', appliedSearch);
      if (sortCol) {
        qs.set('sort', sortCol);
        qs.set('order', sortOrder);
      }
      if (serializedFilters) {
        qs.set('filters', serializedFilters);
      }
      const res = await apiFetch(
        `/egressos-dados/files/${activeFileKey}/rows?${qs.toString()}`
      );
      if (!isCurrent()) return;
      // SEP-031 B-02: página vazia além do fim recua para a última válida.
      const back = res
        ? clampedOffset({ offset, total: res.total ?? 0, limit: 50, itemCount: (res.items || []).length })
        : null;
      if (back !== null) {
        setOffset(back);
        return;
      }
      if (res) {
        setPage({
          items: res.items || [],
          total: res.total ?? 0,
          limit: res.limit ?? 50,
          offset: res.offset ?? 0,
          columns: res.columns || currentFileDef?.columns || [],
          entity_group: res.entity_group || currentFileDef?.entity_group || 'none',
          is_map_section: Boolean(res.is_map_section),
        });
      }
    } catch (err) {
      if (!isCurrent()) return;
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    } finally {
      if (isCurrent()) setLoading(false);
    }
  }, [beginRequest, 
    activeFileKey,
    effectiveSection,
    offset,
    appliedSearch,
    sortCol,
    sortOrder,
    serializedFilters,
    currentFileDef,
  ]);

  useEffect(() => {
    if (catalog && activeFileKey && effectiveSection) {
      loadRows();
    }
  }, [catalog, activeFileKey, effectiveSection, loadRows]);

  async function handleQuickImportDefaultDir() {
    const targetPath =
      catalog?.default_local_dir || '/home/thiagodeps/egressos-dados';
    setImportingDefault(true);
    setFeedback(null);
    try {
      const summary = await apiFetch('/egressos-dados/import', {
        method: 'POST',
        body: JSON.stringify({ path: targetPath }),
      });
      if (summary) {
        setFeedback({
          type: 'success',
          text: `Repositório local importado com sucesso: ${summary.total_files} arquivos JSON (${summary.total_rows.toLocaleString('pt-BR')} registros).`,
        });
        await loadCatalog();
        await loadRows();
      }
    } catch (err) {
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    } finally {
      setImportingDefault(false);
    }
  }

  function handleSelectFileTab(fileDef) {
    setActiveFileKey(fileDef.file_key);
    setActiveSection(fileDef.primary_section);
    setOffset(0);
    setSearchInput('');
    setAppliedSearch('');
    setSortCol('');
    setFeedback(null);
  }

  function handleSelectSection(secKey) {
    setActiveSection(secKey);
    setOffset(0);
    setSearchInput('');
    setAppliedSearch('');
    setSortCol('');
    setFeedback(null);
  }

  function handleSearchSubmit(e) {
    e.preventDefault();
    setOffset(0);
    setAppliedSearch(searchInput.trim());
  }

  function handleSort(col) {
    if (sortCol === col) {
      setSortOrder((prev) => (prev === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortCol(col);
      setSortOrder('asc');
    }
    setOffset(0);
  }

  function openCreateModal() {
    const cols = page.columns?.length
      ? page.columns
      : currentFileDef?.columns || ['value'];
    const initial = {};
    for (const c of cols) {
      initial[c] = '';
    }
    setEditingRowId(null);
    setFormValues(initial);
    setRawJsonDraft(JSON.stringify(initial, null, 2));
    setUseRawJsonMode(false);
    setPropagateEdit(false);
    setModalError(null);
    setModalOpen(true);
    setDirty(true);
  }

  async function openEditModal(row) {
    setModalError(null);
    const rowId = getRowNumericId(row);
    try {
      const full = await apiFetch(`/egressos-dados/rows/${rowId}`);
      const clean = { ...(full || row) };
      delete clean._row_id;
      delete clean._record_key;
      if (row?._row_id === undefined && typeof clean.id === 'number') {
        delete clean.id;
      }
      setEditingRowId(rowId);
      setFormValues(clean);
      setOriginalFormValues(clean);
      setCurationReason('');
      setRawJsonDraft(JSON.stringify(clean, null, 2));
      setUseRawJsonMode(false);
      setPropagateEdit(false);
      setModalOpen(true);
      setDirty(true);
    } catch (err) {
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    }
  }

  function closeRecordModal() {
    setModalOpen(false);
    setEditingRowId(null);
    setCurationReason('');
    setModalError(null);
    setDirty(false);
  }

  function handleFieldChange(field, rawValue) {
    setFormValues((prev) => {
      const currentVal = prev[field];
      let parsed = rawValue;
      if (typeof currentVal === 'number') {
        const num = Number(rawValue);
        parsed = Number.isNaN(num) ? rawValue : num;
      } else if (typeof currentVal === 'boolean') {
        parsed = rawValue === 'true' || rawValue === true;
      }
      const next = { ...prev, [field]: parsed };
      setRawJsonDraft(JSON.stringify(next, null, 2));
      return next;
    });
  }

  async function handleSaveRecord(e) {
    e.preventDefault();
    setModalError(null);
    let payloadToSave = { ...formValues };
    if (useRawJsonMode) {
      try {
        payloadToSave = JSON.parse(rawJsonDraft);
      } catch {
        setModalError('JSON inválido no modo avançado.');
        return;
      }
    }

    try {
      if (editingRowId === null) {
        await apiFetch(`/egressos-dados/files/${activeFileKey}/rows`, {
          method: 'POST',
          body: JSON.stringify({
            section_key: effectiveSection,
            payload: payloadToSave,
          }),
        });
        setFeedback({ type: 'success', text: 'Novo registro criado com sucesso.' });
      } else {
        const EGRESSOS_CURATION_FIELDS = ['cargo_atual', 'empresa_atual', 'local_atual'];
        const hasSlug = Boolean(
          originalFormValues.slug ||
            originalFormValues.perfil ||
            originalFormValues.linkedin ||
            originalFormValues.linkedin_url ||
            originalFormValues.url
        );
        const changedCurationField =
          hasSlug &&
          EGRESSOS_CURATION_FIELDS.some(
            (f) => (payloadToSave[f] ?? null) !== (originalFormValues[f] ?? null)
          );
        if (changedCurationField && !curationReason.trim()) {
          setModalError('O motivo da correção é obrigatório para cargo_atual, empresa_atual ou local_atual.');
          return;
        }
        const res = await apiFetch(`/egressos-dados/rows/${editingRowId}`, {
          method: 'PUT',
          body: JSON.stringify({
            payload: payloadToSave,
            propagate: propagateEdit,
            _curation_reason: changedCurationField ? curationReason.trim() : null,
          }),
        });
        const propMsg =
          res?.propagated_count > 0
            ? ` (${res.propagated_count} registros sincronizados nas tabelas irmãs)`
            : '';
        setFeedback({
          type: 'success',
          text: `Registro #${editingRowId} atualizado com sucesso${propMsg}.`,
        });
      }
      closeRecordModal();
      await loadRows();
      await loadCatalog();
    } catch (err) {
      setModalError(err?.message ?? String(err));
    }
  }

  async function handleDeleteRow(row) {
    const rowId = getRowNumericId(row);
    const canPropagate =
      page.entity_group === 'alumni' || page.entity_group === 'company';
    const useProp = canPropagate && propagateDelete;
    const confirmMsg = useProp
      ? `Excluir o registro #${rowId} E remover também os registros equivalentes nas demais tabelas relacionadas?`
      : `Excluir o registro #${rowId} apenas desta tabela?`;
    if (typeof window.confirm === 'function' && !window.confirm(confirmMsg)) {
      return;
    }

    try {
      const res = await apiFetch(
        `/egressos-dados/rows/${rowId}?propagate=${useProp ? 'true' : 'false'}`,
        { method: 'DELETE' }
      );
      const extra =
        res?.propagated_deleted > 0
          ? ` (+ ${res.propagated_deleted} registros removidos nas tabelas irmãs)`
          : '';
      setFeedback({
        type: 'success',
        text: `Registro #${rowId} excluído${extra}.`,
      });
      await loadRows();
      await loadCatalog();
    } catch (err) {
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    }
  }

  async function openEnvelopeEditor() {
    setEnvelopeError(null);
    try {
      const env = await apiFetch(`/egressos-dados/files/${activeFileKey}/envelope`);
      setEnvelopeText(JSON.stringify(env || {}, null, 2));
      setEnvelopeOpen(true);
      setDirty(true);
    } catch (err) {
      setFeedback({ type: 'error', text: err?.message ?? String(err) });
    }
  }

  async function handleSaveEnvelope(e) {
    e.preventDefault();
    setEnvelopeError(null);
    let parsed;
    try {
      parsed = JSON.parse(envelopeText);
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        setEnvelopeError('Os metadados devem ser um objeto JSON.');
        return;
      }
    } catch {
      setEnvelopeError('JSON de metadados inválido.');
      return;
    }

    try {
      await apiFetch(`/egressos-dados/files/${activeFileKey}/envelope`, {
        method: 'PUT',
        body: JSON.stringify(parsed),
      });
      setEnvelopeOpen(false);
      setDirty(false);
      setFeedback({
        type: 'success',
        text: `Metadados do arquivo ${currentFileDef?.relative_path || activeFileKey} salvos com sucesso.`,
      });
    } catch (err) {
      setEnvelopeError(err?.message ?? String(err));
    }
  }

  const files = catalog?.files || [];
  const countsByPub = {
    all: files.length,
    pii: files.filter((f) => f.publication === 'pii').length,
    interno: files.filter((f) => f.publication === 'interno').length,
    publicavel: files.filter((f) => f.publication === 'publicavel').length,
  };

  const filteredFiles = files.filter((f) => {
    if (categoryFilter !== 'all' && f.publication !== categoryFilter) {
      return false;
    }
    if (fileFilter.trim()) {
      const q = fileFilter.trim().toLowerCase();
      return (
        f.title.toLowerCase().includes(q) ||
        f.file_key.toLowerCase().includes(q) ||
        (f.relative_path || '').toLowerCase().includes(q)
      );
    }
    return true;
  });

  const columns =
    page.columns?.length > 0
      ? page.columns
      : currentFileDef?.columns || ['_key', 'value'];
  const supportsPropagation =
    page.entity_group === 'alumni' || page.entity_group === 'company';

  const pubMeta = currentFileDef
    ? PUBLICATION_LABELS[currentFileDef.publication] || PUBLICATION_LABELS.publicavel
    : null;
  const roleMeta = currentFileDef
    ? ROLE_LABELS[currentFileDef.role] || ROLE_LABELS.saida
    : null;

  return (
    <div className="space-y-6">
      {/* Banner de importação rápida quando a base ainda está vazia */}
      {catalog && !catalog.loaded && (
        <div className="bg-amber-50 border border-amber-200 rounded-xl p-4 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h3 className="text-sm font-bold text-amber-900">
              Nenhum dataset carregado na base local de egressos-dados
            </h3>
            <p className="text-xs text-amber-800 mt-0.5">
              Carregue os 39 arquivos JSON do repositório local{' '}
              <code>/home/thiagodeps/egressos-dados</code> (<code>alunos.json</code> + 38 em{' '}
              <code>data/*.json</code>) ou use a página de Controle de Dados / GitHub Sync.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={importingDefault}
              onClick={handleQuickImportDefaultDir}
              className="bg-emerald-600 text-white px-3.5 py-2 rounded-lg text-xs font-semibold hover:bg-emerald-700 disabled:opacity-50"
            >
              {importingDefault
                ? 'Importando 39 JSONs...'
                : 'Importar /home/thiagodeps/egressos-dados'}
            </button>
            <a
              href="/egressos-dados/controle"
              className="px-3 py-2 rounded-lg border border-amber-300 bg-white text-xs font-medium text-amber-900 hover:bg-amber-100"
            >
              Abrir Controle de Dados →
            </a>
          </div>
        </div>
      )}

      {/* Barra das 39 abas primárias com filtros de categoria (PII / Interno / Publicável) */}
      <TableAnalyticsPanel
        endpoint={`/egressos-dados/analytics?file=${encodeURIComponent(activeFileKey)}`}
        label={currentFileDef?.title || activeFileKey}
        externalFilterSpec={filterSpec}
        fallbackColumns={columns}
        forceOpenSignal={forceOpenAnalytics}
      />

      <FilterBuilderBar
        columns={columns}
        filterSpec={filterSpec}
        onChange={(nextSpec) => {
          setFilterSpec(nextSpec);
          setOffset(0);
        }}
        onCreateChart={() => setChartModalOpen(true)}
      />

      <CustomChartModal
        open={chartModalOpen}
        scope="egressos-dados"
        defaultEntity={activeFileKey}
        fallbackColumns={columns}
        initialFilterSpec={filterSpec}
        onClose={() => setChartModalOpen(false)}
        onCreated={() => setForceOpenAnalytics((v) => v + 1)}
      />

      <div className="bg-white border border-slate-200 rounded-xl shadow-sm p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filtro por categoria de publicação">
            {[
              { id: 'all', label: `Todos (${countsByPub.all || 39})` },
              { id: 'pii', label: `PII / Coorte & Coleta (${countsByPub.pii || 12})` },
              { id: 'interno', label: `Internos (${countsByPub.interno || 6})` },
              { id: 'publicavel', label: `Publicáveis (${countsByPub.publicavel || 21})` },
            ].map((cat) => (
              <button
                key={cat.id}
                type="button"
                onClick={() => setCategoryFilter(cat.id)}
                className={`px-2.5 py-1 rounded-md text-xs font-semibold transition-colors ${
                  categoryFilter === cat.id
                    ? 'bg-slate-900 text-white'
                    : 'bg-slate-100 text-slate-700 hover:bg-slate-200'
                }`}
              >
                {cat.label}
              </button>
            ))}
          </div>

          <input
            type="text"
            value={fileFilter}
            onChange={(e) => setFileFilter(e.target.value)}
            placeholder="Filtrar entre os 39 arquivos JSON..."
            aria-label="Filtrar arquivos JSON"
            className="border border-slate-300 rounded-lg px-3 py-1 text-xs w-64 focus:outline-none focus:ring-2 focus:ring-emerald-500"
          />
        </div>

        {currentFileDef && (
          <div className="flex flex-wrap items-center justify-between gap-2 bg-slate-50 border border-slate-200 rounded-lg px-3 py-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs font-semibold text-slate-800">
                {currentFileDef.title}
              </span>
              <code className="text-xs font-mono bg-white px-2 py-0.5 rounded border border-slate-200 text-slate-700">
                {currentFileDef.relative_path || currentFileDef.file_name}
              </code>
              {pubMeta && (
                <span
                  data-testid="badge-publication"
                  className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-semibold border ${pubMeta.badgeClass}`}
                >
                  {pubMeta.label}
                </span>
              )}
              {roleMeta && (
                <span
                  data-testid="badge-role"
                  className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-semibold border ${roleMeta.badgeClass}`}
                >
                  {roleMeta.label}
                </span>
              )}
            </div>
            <span className="text-xs font-mono text-slate-600">
              <strong>{currentFileDef.total_rows}</strong> registros no arquivo
            </span>
          </div>
        )}

        <div
          role="tablist"
          aria-label="Arquivos JSON do Egressos-Dados"
          className="flex flex-wrap gap-1.5 max-h-48 overflow-y-auto pr-1"
        >
          {filteredFiles.map((f) => {
            const isActive = f.file_key === activeFileKey;
            return (
              <button
                key={f.file_key}
                type="button"
                role="tab"
                aria-selected={isActive}
                onClick={() => handleSelectFileTab(f)}
                className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                  isActive
                    ? 'bg-emerald-600 text-white shadow-sm'
                    : 'bg-slate-100 text-slate-700 hover:bg-slate-200'
                }`}
              >
                {f.title} ({f.total_rows})
              </button>
            );
          })}
        </div>

        {/* Sub-abas para arquivos com múltiplas seções */}
        {currentFileDef && currentFileDef.sections?.length > 1 && (
          <div className="pt-3 border-t border-slate-100 flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium text-slate-500 mr-1">
              Seções do arquivo:
            </span>
            {currentFileDef.sections.map((sec) => {
              const secActive = sec.section_key === effectiveSection;
              return (
                <button
                  key={sec.section_key}
                  type="button"
                  onClick={() => handleSelectSection(sec.section_key)}
                  className={`px-2.5 py-1 rounded text-xs font-medium transition-colors ${
                    secActive
                      ? 'bg-slate-800 text-white'
                      : 'bg-slate-100 text-slate-600 hover:bg-slate-200'
                  }`}
                >
                  Seção: {sec.section_key} ({sec.count})
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* Barra de ferramentas: busca, propagação na exclusão, metadados e novo registro */}
      <div className="bg-white border border-slate-200 rounded-xl shadow-sm p-4 flex flex-wrap items-center justify-between gap-4">
        <form
          onSubmit={handleSearchSubmit}
          className="flex items-center gap-2 flex-1 min-w-[240px]"
        >
          <input
            type="text"
            value={searchInput}
            onChange={(e) => setSearchInput(e.target.value)}
            placeholder="Buscar nesta seção..."
            className="border border-slate-300 rounded-lg px-3 py-1.5 text-sm flex-1 focus:outline-none focus:ring-2 focus:ring-emerald-500"
          />
          <button
            type="submit"
            className="bg-slate-800 text-white px-3 py-1.5 rounded-lg text-sm font-medium hover:bg-slate-900"
          >
            Buscar
          </button>
          {appliedSearch && (
            <button
              type="button"
              onClick={() => {
                setSearchInput('');
                setAppliedSearch('');
                setOffset(0);
              }}
              className="text-xs text-slate-500 hover:text-slate-800"
            >
              Limpar
            </button>
          )}
        </form>

        <div className="flex flex-wrap items-center gap-3">
          {supportsPropagation && (
            <label className="flex items-center gap-1.5 text-xs text-slate-700 bg-emerald-50 border border-emerald-200 px-2.5 py-1.5 rounded-lg">
              <input
                type="checkbox"
                checked={propagateDelete}
                onChange={(e) => setPropagateDelete(e.target.checked)}
              />
              Propagar exclusão entre tabelas (
              {page.entity_group === 'alumni' ? 'Egresso' : 'Empresa'})
            </label>
          )}

          {currentFileDef &&
            currentFileDef.kind !== 'root_map' &&
            currentFileDef.kind !== 'root_array' && (
              <button
                type="button"
                onClick={openEnvelopeEditor}
                className="border border-slate-300 text-slate-700 px-3 py-1.5 rounded-lg text-sm font-medium hover:bg-slate-50"
              >
                Metadados do arquivo
              </button>
            )}

          <button
            type="button"
            onClick={openCreateModal}
            className="bg-emerald-600 text-white px-4 py-1.5 rounded-lg text-sm font-medium hover:bg-emerald-700"
          >
            + Novo registro
          </button>
        </div>
      </div>

      {feedback && (
        <div
          className={`p-3 rounded-lg text-sm border ${
            feedback.type === 'error'
              ? 'bg-red-50 text-red-700 border-red-200'
              : 'bg-emerald-50 text-emerald-800 border-emerald-200'
          }`}
        >
          {feedback.text}
        </div>
      )}

      {/* Tabela CRUD */}
      <div className="bg-white border border-slate-200 rounded-xl shadow-sm overflow-hidden">
        <div className="overflow-x-auto">
          <table className="min-w-full divide-y divide-slate-200 text-sm">
            <thead className="bg-slate-50">
              <tr>
                <th className="px-3 py-2.5 text-left text-xs font-semibold text-slate-500 uppercase">
                  #ID
                </th>
                {columns.map((col) => (
                  <th
                    key={col}
                    className="px-3 py-2.5 text-left text-xs font-semibold text-slate-600 uppercase"
                  >
                    <button
                      type="button"
                      aria-label={`Ordenar por ${col}`}
                      onClick={() => handleSort(col)}
                      className="flex items-center gap-1 hover:text-emerald-700"
                    >
                      <span>{col}</span>
                      {sortCol === col && (
                        <span>{sortOrder === 'asc' ? '▲' : '▼'}</span>
                      )}
                    </button>
                  </th>
                ))}
                <th className="px-3 py-2.5 text-right text-xs font-semibold text-slate-500 uppercase">
                  Ações
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200 bg-white">
              {loading ? (
                <tr>
                  <td
                    colSpan={columns.length + 2}
                    className="px-4 py-8 text-center text-slate-500"
                  >
                    Carregando registros...
                  </td>
                </tr>
              ) : page.items.length === 0 ? (
                <tr>
                  <td
                    colSpan={columns.length + 2}
                    className="px-4 py-8 text-center text-slate-500"
                  >
                    Nenhum registro encontrado nesta seção.
                  </td>
                </tr>
              ) : (
                page.items.map((row) => {
                  const rowId = getRowNumericId(row);
                  return (
                    <tr key={rowId} className="hover:bg-slate-50">
                      <td className="px-3 py-2 font-mono text-xs text-slate-500">
                        {rowId}
                      </td>
                      {columns.map((col) => (
                        <td
                          key={col}
                          className="px-3 py-2 text-slate-800 max-w-xs truncate"
                          title={formatCellValue(row[col])}
                        >
                          {formatCellValue(row[col])}
                        </td>
                      ))}
                      <td className="px-3 py-2 text-right whitespace-nowrap space-x-2">
                        <button
                          type="button"
                          onClick={() => openEditModal(row)}
                          className="text-emerald-700 hover:text-emerald-900 font-medium text-xs"
                        >
                          Editar #{rowId}
                        </button>
                        <button
                          type="button"
                          onClick={() => handleDeleteRow(row)}
                          className="text-red-600 hover:text-red-800 font-medium text-xs"
                        >
                          Excluir #{rowId}
                        </button>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>

        {/* Paginação */}
        <div className="px-4 py-3 bg-slate-50 border-t border-slate-200 flex items-center justify-between text-xs text-slate-600">
          <span>
            Exibindo {page.items.length} de {page.total} registros na seção{' '}
            <code>{effectiveSection}</code>
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={offset === 0}
              onClick={() => setOffset(Math.max(0, offset - 50))}
              className="px-2.5 py-1 rounded border border-slate-300 bg-white disabled:opacity-40"
            >
              Anterior
            </button>
            <button
              type="button"
              disabled={offset + 50 >= page.total}
              onClick={() => setOffset(offset + 50)}
              className="px-2.5 py-1 rounded border border-slate-300 bg-white disabled:opacity-40"
            >
              Próxima
            </button>
          </div>
        </div>
      </div>

      {/* Modal de Criar / Editar Registro */}
      {modalOpen && (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4">
          <div className="bg-white rounded-xl shadow-xl max-w-2xl w-full max-h-[90vh] overflow-y-auto p-6">
            <div className="flex items-center justify-between mb-4">
              <h2 className="text-lg font-bold text-slate-900">
                {editingRowId === null
                  ? `Novo registro em ${currentFileDef?.title || activeFileKey} (${effectiveSection})`
                  : `Editar registro #${editingRowId}`}
              </h2>
              <button
                type="button"
                onClick={() => setUseRawJsonMode((v) => !v)}
                className="text-xs text-emerald-700 hover:underline font-medium"
              >
                {useRawJsonMode ? 'Modo formulário por campos' : 'Modo JSON completo'}
              </button>
            </div>

            <form onSubmit={handleSaveRecord} className="space-y-4">
              {editingRowId !== null && (
                <div
                  data-testid="egressos-dados-curation-fields-notice"
                  className="rounded-md border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-700"
                >
                  Campos sincronizáveis em <code>data/curadoria.json</code>:{' '}
                  <span className="font-mono font-semibold">
                    cargo_atual, empresa_atual, local_atual
                  </span>
                  . Outros campos atualizam apenas a base local (sem exigir motivo).
                </div>
              )}
              {!useRawJsonMode ? (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {Array.from(
                    new Set([...columns, ...Object.keys(formValues)])
                  ).map((field) => {
                    const val = formValues[field];
                    const isComplex = val !== null && typeof val === 'object';
                    if (isComplex) {
                      return (
                        <div key={field} className="md:col-span-2">
                          <label className="block text-xs font-semibold text-slate-600 mb-1">
                            Campo {field} (JSON estruturado)
                          </label>
                          <textarea
                            aria-label={`Campo ${field}`}
                            rows={3}
                            value={JSON.stringify(val)}
                            onChange={(e) => {
                              try {
                                handleFieldChange(field, JSON.parse(e.target.value));
                              } catch {
                                // aguarda JSON válido
                              }
                            }}
                            className="w-full border border-slate-300 rounded px-2.5 py-1.5 text-xs font-mono"
                          />
                        </div>
                      );
                    }
                    return (
                      <div key={field}>
                        <label
                          htmlFor={`field-${field}`}
                          className="block text-xs font-semibold text-slate-600 mb-1"
                        >
                          Campo {field}
                        </label>
                        <input
                          id={`field-${field}`}
                          aria-label={`Campo ${field}`}
                          type="text"
                          value={val === null || val === undefined ? '' : String(val)}
                          onChange={(e) => handleFieldChange(field, e.target.value)}
                          className="w-full border border-slate-300 rounded px-2.5 py-1.5 text-sm"
                        />
                      </div>
                    );
                  })}
                </div>
              ) : (
                <div>
                  <label className="block text-xs font-semibold text-slate-600 mb-1">
                    Objeto JSON completo do registro
                  </label>
                  <textarea
                    rows={12}
                    value={rawJsonDraft}
                    onChange={(e) => setRawJsonDraft(e.target.value)}
                    className="w-full border border-slate-300 rounded p-2.5 text-xs font-mono"
                  />
                </div>
              )}

              {/* Motivo de curadoria (egressos_dados) */}
              {editingRowId !== null && (
                <div>
                  <label
                    htmlFor="egressos-curation-reason"
                    className="block text-xs font-semibold text-slate-700 mb-1"
                  >
                    Motivo da correção (obrigatório ao alterar cargo_atual, empresa_atual ou local_atual)
                  </label>
                  <input
                    id="egressos-curation-reason"
                    type="text"
                    value={curationReason}
                    onChange={(e) => setCurationReason(e.target.value)}
                    placeholder="Ex.: Promoção confirmada com a egressa"
                    className="w-full border border-slate-300 rounded px-2.5 py-1.5 text-sm"
                  />
                </div>
              )}

              {/* Opção de propagação entre tabelas relacionadas */}
              {editingRowId !== null && supportsPropagation && (
                <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200">
                  <label className="flex items-start gap-2 text-xs text-emerald-900 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={propagateEdit}
                      onChange={(e) => setPropagateEdit(e.target.checked)}
                      className="mt-0.5"
                    />
                    <span>
                      <strong>Propagar alterações para tabelas relacionadas</strong> — atualiza
                      automaticamente os campos compartilhados deste{' '}
                      {page.entity_group === 'alumni'
                        ? 'egresso (nome, curso, cargo, empresa, local)'
                        : 'registro de empresa (nome, porte, setor, origem, URL)'}{' '}
                      nas demais abas de <code>egressos-dados</code>. Desmarque para editar apenas
                      nesta tabela.
                    </span>
                  </label>
                </div>
              )}

              {modalError && (
                <div className="p-2.5 rounded bg-red-50 text-red-700 text-xs border border-red-200">
                  {modalError}
                </div>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={closeRecordModal}
                  className="px-4 py-1.5 rounded border border-slate-300 text-sm text-slate-700 hover:bg-slate-50"
                >
                  Cancelar
                </button>
                <button
                  type="submit"
                  className="px-4 py-1.5 rounded bg-emerald-600 text-white text-sm font-medium hover:bg-emerald-700"
                >
                  Salvar registro
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Modal de Metadados do Arquivo (envelope FR-007) */}
      {envelopeOpen && (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4">
          <div className="bg-white rounded-xl shadow-xl max-w-2xl w-full p-6">
            <h2 className="text-lg font-bold text-slate-900 mb-2">
              Metadados do arquivo {currentFileDef?.relative_path || currentFileDef?.file_name}
            </h2>
            <p className="text-xs text-slate-500 mb-4">
              Edite os metadados de nível de arquivo (ex.: <code>titulo</code>,{' '}
              <code>subtitulo</code>, <code>gerado_em</code>, <code>nota_metodologica</code>). As
              seções de registros são preservadas automaticamente na exportação.
            </p>
            <form onSubmit={handleSaveEnvelope} className="space-y-4">
              <textarea
                aria-label="JSON de metadados do arquivo"
                rows={12}
                value={envelopeText}
                onChange={(e) => setEnvelopeText(e.target.value)}
                className="w-full border border-slate-300 rounded p-3 text-xs font-mono"
              />
              {envelopeError && (
                <div className="p-2.5 rounded bg-red-50 text-red-700 text-xs border border-red-200">
                  {envelopeError}
                </div>
              )}
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => {
                    setEnvelopeOpen(false);
                    setDirty(false);
                  }}
                  className="px-4 py-1.5 rounded border border-slate-300 text-sm text-slate-700"
                >
                  Cancelar
                </button>
                <button
                  type="submit"
                  className="px-4 py-1.5 rounded bg-emerald-600 text-white text-sm font-medium hover:bg-emerald-700"
                >
                  Salvar metadados
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
