import { useState, useCallback, useRef, useMemo } from 'react';
import { getRecordTabLabel } from '../utils/compactColumns';

const DEFAULT_CONFIRM = () =>
  window.confirm('Existem alterações não salvas nesta aba. Deseja fechar mesmo assim?');

export default function useRecordTabs({ primaryCol = null, confirmDiscard = DEFAULT_CONFIRM } = {}) {
  const [tabs, setTabs] = useState([]);
  const [activeTabKey, setActiveTabKey] = useState('list');
  const seqRef = useRef(1);

  const openTab = useCallback(
    (item, meta) => {
      if (!item || typeof item !== 'object') return;
      const hasId = item.id !== undefined && item.id !== null && item.id !== '';
      const tabKey = hasId ? `record-${item.id}` : `new-${seqRef.current++}`;
      const label = getRecordTabLabel(item, primaryCol);

      setTabs((prev) => {
        if (hasId) {
          const existing = prev.find((t) => t.recordId === item.id);
          if (existing) {
            return prev.map((t) =>
              t.tabKey === existing.tabKey
                ? { ...t, item, label, meta: meta !== undefined ? meta : t.meta }
                : t
            );
          }
        }
        return [
          ...prev,
          {
            tabKey,
            recordId: hasId ? item.id : null,
            label,
            item,
            isNew: !hasId,
            dirty: false,
            meta,
          },
        ];
      });
      setActiveTabKey(tabKey);
    },
    [primaryCol]
  );

  const openNewTab = useCallback(() => {
    const tabKey = `new-${seqRef.current++}`;
    setTabs((prev) => [
      ...prev,
      {
        tabKey,
        recordId: null,
        label: 'Novo Registro',
        item: {},
        isNew: true,
        dirty: false,
        meta: undefined,
      },
    ]);
    setActiveTabKey(tabKey);
  }, []);

  const activateTab = useCallback((tabKey) => {
    setActiveTabKey(tabKey);
  }, []);

  const markDirty = useCallback((tabKey, isDirty = true) => {
    setTabs((prev) =>
      prev.map((t) => (t.tabKey === tabKey ? { ...t, dirty: Boolean(isDirty) } : t))
    );
  }, []);

  const updateTab = useCallback(
    (tabKey, nextItem, meta) => {
      const nextId =
        nextItem?.id !== undefined && nextItem?.id !== null && nextItem?.id !== ''
          ? nextItem.id
          : null;
      const nextLabel = getRecordTabLabel(nextItem, primaryCol);

      setTabs((prev) =>
        prev.map((t) => {
          if (t.tabKey !== tabKey) return t;
          return {
            ...t,
            recordId: nextId ?? t.recordId,
            item: nextItem,
            label: nextLabel,
            isNew: nextId === null ? t.isNew : false,
            dirty: false,
            meta: meta !== undefined ? meta : t.meta,
          };
        })
      );
    },
    [primaryCol]
  );

  const closeTab = useCallback(
    (tabKey, { force = false } = {}) => {
      const target = tabs.find((t) => t.tabKey === tabKey);
      if (!target) return true;

      if (!force && target.dirty && !confirmDiscard(target)) {
        return false;
      }

      const idx = tabs.findIndex((t) => t.tabKey === tabKey);
      const remaining = tabs.filter((t) => t.tabKey !== tabKey);
      setTabs(remaining);

      if (activeTabKey === tabKey) {
        if (remaining.length === 0) {
          setActiveTabKey('list');
        } else {
          const fallback = remaining[Math.max(0, idx - 1)];
          setActiveTabKey(fallback.tabKey);
        }
      }
      return true;
    },
    [tabs, activeTabKey, confirmDiscard]
  );

  const closeByRecordId = useCallback(
    (recordId) => {
      setTabs((prev) => {
        const target = prev.find((t) => t.recordId === recordId);
        if (!target) return prev;
        const idx = prev.findIndex((t) => t.tabKey === target.tabKey);
        const remaining = prev.filter((t) => t.tabKey !== target.tabKey);
        setActiveTabKey((curr) => {
          if (curr !== target.tabKey) return curr;
          if (remaining.length === 0) return 'list';
          return remaining[Math.max(0, idx - 1)].tabKey;
        });
        return remaining;
      });
    },
    []
  );

  const activeTab = useMemo(
    () => tabs.find((t) => t.tabKey === activeTabKey) || null,
    [tabs, activeTabKey]
  );

  return {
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
  };
}
