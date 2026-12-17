/**
 * @vitest-environment jsdom
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import { renderHook, act, cleanup } from '@testing-library/react';
import useRecordTabs from '../../src/hooks/useRecordTabs';

afterEach(cleanup);

describe('useRecordTabs (SEP-056)', () => {
  it('abre nova aba, foca e deduplica quando o mesmo registro é clicado novamente', () => {
    const { result } = renderHook(() => useRecordTabs({ primaryCol: 'name' }));

    expect(result.current.activeTabKey).toBe('list');
    expect(result.current.tabs).toHaveLength(0);

    act(() => {
      result.current.openTab({ id: 1, name: 'Ana' });
    });
    expect(result.current.tabs).toHaveLength(1);
    expect(result.current.activeTabKey).toBe('record-1');
    expect(result.current.activeTab.label).toBe('Ana');

    act(() => {
      result.current.openTab({ id: 2, name: 'Bia' });
    });
    expect(result.current.tabs).toHaveLength(2);
    expect(result.current.activeTabKey).toBe('record-2');

    // Clicar em Ana novamente foca a aba existente sem duplicar
    act(() => {
      result.current.openTab({ id: 1, name: 'Ana' });
    });
    expect(result.current.tabs).toHaveLength(2);
    expect(result.current.activeTabKey).toBe('record-1');
  });

  it('abre aba de Novo Registro e permite atualizar após salvar', () => {
    const { result } = renderHook(() => useRecordTabs({ primaryCol: 'name' }));

    act(() => {
      result.current.openNewTab();
    });
    expect(result.current.tabs).toHaveLength(1);
    expect(result.current.activeTab.isNew).toBe(true);
    expect(result.current.activeTab.label).toBe('Novo Registro');

    const newKey = result.current.activeTabKey;
    act(() => {
      result.current.markDirty(newKey, true);
    });
    expect(result.current.activeTab.dirty).toBe(true);

    act(() => {
      result.current.updateTab(newKey, { id: 99, name: 'Caio' });
    });
    expect(result.current.activeTab.recordId).toBe(99);
    expect(result.current.activeTab.isNew).toBe(false);
    expect(result.current.activeTab.dirty).toBe(false);
    expect(result.current.activeTab.label).toBe('Caio');
  });

  it('solicita confirmação ao fechar aba suja, respeita cancelamento e retorna foco ao fechar', () => {
    const confirmDiscard = vi.fn().mockReturnValueOnce(false).mockReturnValueOnce(true);
    const { result } = renderHook(() =>
      useRecordTabs({ primaryCol: 'name', confirmDiscard })
    );

    act(() => {
      result.current.openTab({ id: 1, name: 'Ana' });
      result.current.openTab({ id: 2, name: 'Bia' });
      result.current.markDirty('record-2', true);
    });

    let closed;
    act(() => {
      closed = result.current.closeTab('record-2');
    });
    expect(closed).toBe(false);
    expect(confirmDiscard).toHaveBeenCalledTimes(1);
    expect(result.current.tabs).toHaveLength(2);

    act(() => {
      closed = result.current.closeTab('record-2');
    });
    expect(closed).toBe(true);
    expect(result.current.tabs).toHaveLength(1);
    expect(result.current.activeTabKey).toBe('record-1');

    act(() => {
      result.current.closeByRecordId(1);
    });
    expect(result.current.tabs).toHaveLength(0);
    expect(result.current.activeTabKey).toBe('list');
  });
});
