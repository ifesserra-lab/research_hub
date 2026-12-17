/**
 * @vitest-environment jsdom
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, cleanup } from '@testing-library/react';
import RecordTabsBar from '../../src/components/RecordTabsBar';

afterEach(cleanup);

describe('RecordTabsBar (SEP-056)', () => {
  const TABS = [
    { tabKey: 'record-1', recordId: 1, label: 'Ana Silva', dirty: false },
    { tabKey: 'record-2', recordId: 2, label: 'Nome Muito Longo Para Testar Truncamento', dirty: true },
  ];

  it('renderiza aba fixa Listagem e abas dinâmicas com aria-selected e indicador de alteração', () => {
    render(
      <RecordTabsBar
        tabs={TABS}
        activeTabKey="record-2"
        onSelectTab={vi.fn()}
        onCloseTab={vi.fn()}
      />
    );

    expect(screen.getByRole('tablist')).toBeTruthy();
    const listTab = screen.getByRole('tab', { name: 'Listagem' });
    expect(listTab.getAttribute('aria-selected')).toBe('false');
    expect(screen.queryByRole('button', { name: 'Fechar aba Listagem' })).toBeNull();

    const tab1 = screen.getByRole('tab', { name: /Ana Silva/ });
    const tab2 = screen.getByRole('tab', { name: /Nome Muito Longo/ });
    expect(tab1.getAttribute('aria-selected')).toBe('false');
    expect(tab2.getAttribute('aria-selected')).toBe('true');
    expect(tab2.getAttribute('title')).toBe('Nome Muito Longo Para Testar Truncamento');
    expect(tab2.textContent).toContain('•');
  });

  it('dispara onSelectTab ao clicar na aba e onCloseTab ao clicar no botão de fechar', () => {
    const onSelectTab = vi.fn();
    const onCloseTab = vi.fn();
    render(
      <RecordTabsBar
        tabs={TABS}
        activeTabKey="record-1"
        onSelectTab={onSelectTab}
        onCloseTab={onCloseTab}
      />
    );

    fireEvent.click(screen.getByRole('tab', { name: 'Listagem' }));
    expect(onSelectTab).toHaveBeenCalledWith('list');

    fireEvent.click(screen.getByRole('button', { name: 'Fechar aba Ana Silva' }));
    expect(onCloseTab).toHaveBeenCalledWith('record-1');
    expect(onSelectTab).toHaveBeenCalledTimes(1);
  });
});
