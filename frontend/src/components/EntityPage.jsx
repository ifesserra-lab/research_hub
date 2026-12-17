import React, { useState, useEffect } from 'react';
import { useLatestRequest, clampedOffset } from '../hooks/usePaging';
import { apiFetch } from '../services/api';
import EntityTable from './EntityTable';
import EntityForm from './EntityForm';
import TableAnalyticsPanel from './TableAnalyticsPanel';
import FilterBuilderBar, { serializeFilterSpec } from './FilterBuilderBar';
import CustomChartModal from './CustomChartModal';
import RecordTabsBar from './RecordTabsBar';
import useRecordTabs from '../hooks/useRecordTabs';
import { getPrimaryClickColumn } from '../utils/compactColumns';

export default function EntityPage({ entity, columns, fields, apiPrefix = '', basePath = '/dashboard' }) {
  const [data, setData] = useState([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(0);
  const [pageInput, setPageInput] = useState('1');
  const [search, setSearch] = useState("");
  const [sortCol, setSortCol] = useState(null);
  const [sortOrder, setSortOrder] = useState("asc");
  const [filterSpec, setFilterSpec] = useState({ logic: 'and', rules: [] });
  const [chartModalOpen, setChartModalOpen] = useState(false);
  const [forceOpenAnalytics, setForceOpenAnalytics] = useState(0);
  const primaryCol = getPrimaryClickColumn(columns, columns);
  const {
    tabs,
    activeTabKey,
    activeTab,
    openTab,
    openNewTab,
    activateTab,
    markDirty,
    updateTab,
    closeTab,
    closeByRecordId,
  } = useRecordTabs({ primaryCol });
  const limit = 50;
  
  const totalPages = Math.max(1, Math.ceil(total / limit));
  const serializedFilters = serializeFilterSpec(filterSpec);

  // B-05: só a resposta da consulta mais recente pode chegar à tela.
  const beginRequest = useLatestRequest();

  const loadData = async () => {
    const isCurrent = beginRequest();
    try {
      const offset = page * limit;
      let url = `${apiPrefix}/${entity}?limit=${limit}&offset=${offset}`;
      if (search) url += `&search=${encodeURIComponent(search)}`;
      if (sortCol) url += `&sort=${encodeURIComponent(sortCol)}&order=${sortOrder}`;
      if (serializedFilters) url += `&filters=${encodeURIComponent(serializedFilters)}`;
      
      const res = await apiFetch(url, { headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }});
      if (!isCurrent()) return;
      const items = res.items || [];
      const newTotal = res.total || 0;
      // B-02: uma página além do fim (ex.: depois de apagar o último registro
      // dela) recua para a última página válida, que dispara a nova consulta.
      const back = clampedOffset({ offset: page * limit, total: newTotal, limit, itemCount: items.length });
      if (back !== null) {
        setPage(back / limit);
        return;
      }
      setData(items);
      setTotal(newTotal);
    } catch (e) {
      console.error(e);
    }
  };

  useEffect(() => { loadData(); }, [entity, apiPrefix, page, search, sortCol, sortOrder, serializedFilters]);

  useEffect(() => {
    setPageInput((page + 1).toString());
  }, [page]);

  const handlePageSubmit = () => {
    let newPage = parseInt(pageInput, 10);
    if (isNaN(newPage)) {
      setPageInput((page + 1).toString());
      return;
    }
    if (newPage < 1) newPage = 1;
    if (newPage > totalPages) newPage = totalPages;
    setPageInput(newPage.toString());
    setPage(newPage - 1);
  };

  // Deep linking: Check URL for openId on mount
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const openId = params.get('openId');
    if (openId) {
      // Remove it from URL so refresh doesn't trigger it again
      window.history.replaceState({}, '', window.location.pathname);
      // Fetch and open item
      apiFetch(`${apiPrefix}/${entity}/${openId}`, { headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }})
        .then(res => {
          if (res && res.id) openTab(res);
        })
        .catch(err => console.error("Could not load deep link:", err));
    }
  }, [entity, apiPrefix, openTab]);

  const handleSave = async (tab, payload) => {
    try {
      const targetId = tab?.recordId ?? tab?.item?.id;
      const isEditing = targetId !== undefined && targetId !== null;
      if (isEditing) {
        await apiFetch(`${apiPrefix}/${entity}/${targetId}`, {
          method: 'PUT',
          body: JSON.stringify(payload),
          headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }
        });
        updateTab(tab.tabKey, { ...tab.item, ...payload, id: targetId });
      } else {
        const created = await apiFetch(`${apiPrefix}/${entity}`, {
          method: 'POST',
          body: JSON.stringify(payload),
          headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }
        });
        if (created && created.id !== undefined && created.id !== null) {
          updateTab(tab.tabKey, created);
        } else {
          closeTab(tab.tabKey, { force: true });
        }
      }
      loadData();
    } catch (e) {
      alert(e.message);
    }
  };

  const handleDelete = async (id) => {
    try {
      await apiFetch(`${apiPrefix}/${entity}/${id}`, {
        method: 'DELETE',
        headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }
      });
      closeByRecordId(id);
      loadData();
    } catch (e) {
      alert(e.message);
    }
  };

  const handleMerge = async (ids, resolvedData, reason) => {
    try {
      const payload = { source_ids: ids, resolved_data: resolvedData };
      if (apiPrefix === '/horizon-v2' && reason !== undefined) {
        payload.reason = reason;
      }
      await apiFetch(`${apiPrefix}/merge/${entity}`, {
        method: 'POST',
        body: JSON.stringify(payload),
        headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }
      });
      loadData();
    } catch (e) {
      alert(e.message);
    }
  };

  const handleLink = async (parentTable, parentId, childTable, childId) => {
    try {
      await apiFetch(`${apiPrefix}/link`, {
        method: 'POST',
        body: JSON.stringify({
          parent_type: parentTable,
          parent_id: parentId,
          child_type: childTable,
          child_id: childId
        }),
        headers: { Authorization: `Bearer ${localStorage.getItem('token')}` }
      });
      alert('Vínculo criado com sucesso!');
      loadData();
    } catch (e) {
      alert(e.message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center mb-6 gap-4">
        <h1 className="text-2xl font-bold text-slate-900 capitalize">{entity}</h1>
        
        <div className="flex w-full sm:w-auto items-center space-x-3">
          <input 
            type="text" 
            placeholder="Buscar registro..." 
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setPage(0); // Reset page on search
            }}
            className="w-full sm:w-64 px-4 py-2 text-sm border border-slate-300 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500"
          />
          <button 
            type="button"
            onClick={openNewTab}
            className="whitespace-nowrap px-4 py-2 text-sm font-medium text-white bg-indigo-600 rounded-md hover:bg-indigo-700 focus:outline-none focus:ring-2 focus:ring-indigo-500 transition-colors"
          >
            Novo Registro
          </button>
        </div>
      </div>

      <RecordTabsBar
        tabs={tabs}
        activeTabKey={activeTabKey}
        onSelectTab={activateTab}
        onCloseTab={closeTab}
      />

      {activeTab && (
        <div onChangeCapture={() => markDirty(activeTab.tabKey, true)}>
          <EntityForm 
            // B-01: outro registro (ou "Novo Registro") recria o formulário, que
            // senão manteria os valores do registro aberto antes.
            key={activeTab.tabKey}
            initialData={activeTab.item} 
            fields={fields} 
            basePath={basePath}
            showHorizonId={apiPrefix === '/horizon-v2'}
            onSubmit={(payload) => handleSave(activeTab, payload)} 
            onCancel={() => closeTab(activeTab.tabKey)} 
          />
        </div>
      )}

      <div className={activeTabKey === 'list' ? 'space-y-6' : 'hidden'}>

      <TableAnalyticsPanel
        endpoint={`${apiPrefix}/analytics?entity=${encodeURIComponent(entity)}`}
        label={entity}
        externalFilterSpec={filterSpec}
        fallbackColumns={fields?.length ? fields : columns}
        forceOpenSignal={forceOpenAnalytics}
      />

      <FilterBuilderBar
        columns={fields?.length ? fields : columns}
        filterSpec={filterSpec}
        onChange={(nextSpec) => {
          setFilterSpec(nextSpec);
          setPage(0);
        }}
        onCreateChart={() => setChartModalOpen(true)}
      />

      <CustomChartModal
        open={chartModalOpen}
        scope={apiPrefix === '/horizon-v2' ? 'horizon-v2' : 'horizon'}
        defaultEntity={entity}
        fallbackColumns={fields?.length ? fields : columns}
        initialFilterSpec={filterSpec}
        onClose={() => setChartModalOpen(false)}
        onCreated={() => setForceOpenAnalytics((v) => v + 1)}
      />

      <EntityTable 
        entityName={entity}
        entities={data} 
        columns={columns} 
        fields={fields}
        sortCol={sortCol}
        sortOrder={sortOrder}
        onSort={(col) => {
          if (sortCol === col) {
            setSortOrder(sortOrder === "asc" ? "desc" : "asc");
          } else {
            setSortCol(col);
            setSortOrder("asc");
          }
        }}
        onEdit={openTab} 
        onDelete={handleDelete} 
        onMerge={handleMerge}
        onLink={handleLink}
        requireMergeReason={apiPrefix === '/horizon-v2'}
      />

      <div className="flex justify-between items-center mt-4 text-sm text-slate-600">
        <div>
          Mostrando {total === 0 ? 0 : page * limit + 1} a {Math.min((page + 1) * limit, total)} de {total} registros
        </div>
        <div className="flex items-center space-x-2">
          <button 
            disabled={page === 0} 
            onClick={() => setPage(page - 1)}
            className="px-3 py-1 bg-white border border-slate-300 rounded disabled:opacity-50 hover:bg-slate-50 transition-colors"
          >
            Anterior
          </button>
          
          <div className="flex items-center space-x-1">
            <label htmlFor="pageInput" className="sr-only">Ir para página</label>
            <input
              id="pageInput"
              type="text"
              value={pageInput}
              onChange={(e) => setPageInput(e.target.value)}
              onBlur={handlePageSubmit}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  handlePageSubmit();
                }
              }}
              className="w-12 text-center px-2 py-1 bg-white border border-slate-300 rounded focus:outline-none focus:ring-2 focus:ring-indigo-500 transition-colors"
            />
            <span className="text-slate-500">de {totalPages}</span>
          </div>

          <button 
            disabled={(page + 1) * limit >= total} 
            onClick={() => setPage(page + 1)}
            className="px-3 py-1 bg-white border border-slate-300 rounded disabled:opacity-50 hover:bg-slate-50 transition-colors"
          >
            Próxima
          </button>
        </div>
      </div>
      </div>
    </div>
  );
}
