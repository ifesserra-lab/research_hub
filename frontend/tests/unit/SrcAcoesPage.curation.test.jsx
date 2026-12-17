/**
 * @vitest-environment jsdom
 *
 * SEP-031 aplicada à tela de Ações do SRC: B-01 (formulário e editor de
 * participações obsoletos ao trocar de ação), B-02 (página além do fim) e B-05
 * (resposta de busca fora de ordem).
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, waitFor, cleanup, within } from '@testing-library/react';

const mockApiFetch = vi.fn();
vi.mock('../../src/services/api', () => ({ apiFetch: (...args) => mockApiFetch(...args) }));
vi.mock('../../src/services/api.js', () => ({ apiFetch: (...args) => mockApiFetch(...args) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({ onDragDropEvent: vi.fn().mockResolvedValue(() => {}) }),
}));

import SrcAcoesPage from '../../src/components/SrcAcoesPage.jsx';

const ACOES = {
  1: { id: 1, acao_id: '1001', processo: 'P-1', titulo: 'Ação Um', acao_vinculante: '' },
  3: { id: 3, acao_id: '1003', processo: 'P-3', titulo: 'Ação Três', acao_vinculante: '' },
};
const PARTICIPACOES = {
  1: [{ id: 11, ord: 0, tipo: 'Público-alvo', Nome: 'Ana da Ação Um' }],
  3: [{ id: 33, ord: 0, tipo: 'Público-alvo', Nome: 'Bia da Ação Três' }],
};
const param = (url, k) => new URL(url, 'http://x').searchParams.get(k);
const rowOf = (text) => screen.getAllByRole('row').find((r) => within(r).queryByText(text));

function routes({ list } = {}) {
  return async (url, opts = {}) => {
    if (opts.method) return {};
    let m;
    if ((m = url.match(/^\/src\/acoes\/(\d+)\/participacoes$/))) return PARTICIPACOES[m[1]];
    if ((m = url.match(/^\/src\/acoes\/(\d+)$/))) return ACOES[m[1]];
    if (url.startsWith('/src/acoes?')) return list ? list(url) : { items: Object.values(ACOES), total: 2 };
    return { items: [], total: 0, sections: [] };
  };
}

beforeEach(() => {
  mockApiFetch.mockReset();
  vi.spyOn(window, 'confirm').mockReturnValue(true);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe('B-01 — trocar de ação recria o formulário e o editor de participações', () => {
  it('uma participação em edição na ação anterior não é gravada na nova ação aberta', async () => {
    mockApiFetch.mockImplementation(routes());
    render(<SrcAcoesPage />);
    await waitFor(() => expect(rowOf('Ação Um')).toBeTruthy());

    fireEvent.click(within(rowOf('Ação Um')).getByRole('button', { name: 'Ação Um' }));
    await screen.findByText('Ana da Ação Um');
    fireEvent.click(screen.getByRole('button', { name: 'Editar' }));
    expect(screen.getByText('Editar participação')).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: 'Listagem' }));
    fireEvent.click(within(rowOf('Ação Três')).getByRole('button', { name: 'Ação Três' }));
    await screen.findByText('Bia da Ação Três');

    expect(screen.getByRole('tab', { name: 'Ação Um' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Ação Três' })).toBeTruthy();
    expect(screen.queryByText('Editar participação')).toBeNull();
    expect(screen.getByLabelText('Nome').value).toBe('');
    expect(screen.getByDisplayValue('Ação Três')).toBeTruthy();
    expect(screen.queryByDisplayValue('Ação Um')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Adicionar' }));
    await waitFor(() =>
      expect(mockApiFetch).toHaveBeenCalledWith('/src/acoes/3/participacoes', expect.objectContaining({ method: 'POST' }))
    );
    expect(mockApiFetch).not.toHaveBeenCalledWith('/src/participacoes/11', expect.anything());
  });
});

describe('B-02 — a listagem nunca fica numa página que não existe', () => {
  it('apagar a única ação da última página volta para a última página válida', async () => {
    let total = 51;
    const list = (url) => {
      const offset = Number(param(url, 'offset'));
      const n = Math.max(0, Math.min(50, total - offset));
      return {
        items: Array.from({ length: n }, (_, i) => ({ id: offset + i + 1, acao_id: String(offset + i + 1), titulo: `A${offset + i + 1}` })),
        total,
      };
    };
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (opts.method === 'DELETE') { total = 50; return {}; }
      return routes({ list })(url, opts);
    });
    render(<SrcAcoesPage />);
    await waitFor(() => screen.getByText(/Mostrando 1 a/));

    fireEvent.click(screen.getByText('Próxima'));
    await waitFor(() => expect(rowOf('A51')).toBeTruthy());
    fireEvent.click(within(rowOf('A51')).getByText('Deletar'));

    await waitFor(() => expect(rowOf('A1')).toBeTruthy());
    expect(mockApiFetch).toHaveBeenLastCalledWith(expect.stringContaining('offset=0'));
  });
});

describe('B-05 — a busca exibe o resultado da última consulta', () => {
  it('uma resposta antiga que chega depois não sobrescreve a mais recente', async () => {
    const pending = {};
    const list = (url) => {
      const term = param(url, 'search') || '';
      if (!term) return { items: [ACOES[1], ACOES[3]], total: 2 };
      return new Promise((resolve) => { pending[term] = resolve; });
    };
    mockApiFetch.mockImplementation(routes({ list }));
    render(<SrcAcoesPage />);
    await waitFor(() => expect(rowOf('Ação Um')).toBeTruthy());

    const box = screen.getByPlaceholderText('Buscar por título...');
    fireEvent.change(box, { target: { value: 'A' } });
    fireEvent.change(box, { target: { value: 'Ação T' } });
    await waitFor(() => expect(pending.A && pending['Ação T']).toBeTruthy());

    pending['Ação T']({ items: [ACOES[3]], total: 1 });
    await waitFor(() => expect(rowOf('Ação Um')).toBeUndefined());
    pending.A({ items: [ACOES[1], ACOES[3]], total: 2 });

    await new Promise((r) => setTimeout(r, 20));
    expect(rowOf('Ação Um')).toBeUndefined();
    expect(rowOf('Ação Três')).toBeTruthy();
  });
});
