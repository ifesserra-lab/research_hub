import React from 'react';

export default function RecordTabsBar({
  tabs = [],
  activeTabKey = 'list',
  listLabel = 'Listagem',
  onSelectTab,
  onCloseTab,
}) {
  return (
    <div
      role="tablist"
      aria-label="Abas de registros"
      className="flex items-center gap-1 border-b border-slate-200 overflow-x-auto pb-px"
    >
      <button
        type="button"
        role="tab"
        aria-selected={activeTabKey === 'list'}
        onClick={() => onSelectTab && onSelectTab('list')}
        className={`whitespace-nowrap px-4 py-2 text-sm font-medium rounded-t-md border border-b-0 transition-colors ${
          activeTabKey === 'list'
            ? 'bg-white text-indigo-700 border-slate-200 shadow-sm'
            : 'bg-slate-100 text-slate-600 border-transparent hover:bg-slate-200/70 hover:text-slate-900'
        }`}
      >
        {listLabel}
      </button>

      {tabs.map((tab) => {
        const isActive = activeTabKey === tab.tabKey;
        return (
          <div
            key={tab.tabKey}
            className={`inline-flex items-center rounded-t-md border border-b-0 transition-colors ${
              isActive
                ? 'bg-white text-indigo-700 border-slate-200 shadow-sm'
                : 'bg-slate-100 text-slate-600 border-transparent hover:bg-slate-200/70 hover:text-slate-900'
            }`}
          >
            <button
              type="button"
              role="tab"
              aria-selected={isActive}
              title={tab.label}
              onClick={() => onSelectTab && onSelectTab(tab.tabKey)}
              className="flex items-center gap-1.5 pl-3 pr-1.5 py-2 text-sm font-medium max-w-[180px]"
            >
              <span className="truncate">{tab.label}</span>
              {tab.dirty && (
                <span aria-label="Alterações não salvas" className="text-amber-600">
                  •
                </span>
              )}
            </button>
            <button
              type="button"
              aria-label={`Fechar aba ${tab.label}`}
              onClick={(e) => {
                e.stopPropagation();
                onCloseTab && onCloseTab(tab.tabKey);
              }}
              className="mr-1.5 px-1.5 py-0.5 text-xs rounded hover:bg-slate-200 text-slate-500 hover:text-slate-900"
            >
              ×
            </button>
          </div>
        );
      })}
    </div>
  );
}
