/**
 * @vitest-environment jsdom
 *
 * SEP-031 aplicada às telas de tabelas do Egressos e do Egressos-Dados, que têm
 * a mesma lógica de listagem: B-02 (deslocamento além do fim depois de excluir) e
 * B-05 (resposta antiga de outra aba sobrescrevendo a mais recente).
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';

const mockApiFetch = vi.fn();
vi.mock('../../src/services/api.js', () => ({ apiFetch: (...args) => mockApiFetch(...args) }));

import EgressosTablesPage from '../../src/components/EgressosTablesPage.jsx';
import EgressosDadosTablesPage from '../../src/components/EgressosDadosTablesPage.jsx';

const file = (file_key, title, primary_section) => ({
  file_key,
  file_name: `${file_key}.json`,
  relative_path: `${file_key}.json`,
  title,
  kind: 'object_sections',
  primary_section,
  sections: [{ section_key: primary_section, count: 1, entity_group: 'none' }],
  columns: ['nome'],
  entity_group: 'none',
  total_rows: 1,
});

const SCREENS = [
  { name: 'Egressos', Component: EgressosTablesPage, prefix: '/egressos' },
  { name: 'Egressos-Dados', Component: EgressosDadosTablesPage, prefix: '/egressos-dados' },
];
const FILES = [file('alunos', 'Tabela Inicial', 'rows'), file('aba_b', 'Aba B', 'rows'), file('aba_c', 'Aba C', 'rows')];
const param = (url, k) => new URL(url, 'http://x').searchParams.get(k);
const rowsPage = (items, total, offset = 0) => ({ items, total, limit: 50, offset, columns: ['nome'] });

beforeEach(() => {
  mockApiFetch.mockReset();
  window.confirm = vi.fn(() => true);
});
afterEach(cleanup);

describe.each(SCREENS)('$name', ({ Component, prefix }) => {
  const catalog = { loaded: true, total_files: FILES.length, total_rows: 3, files: FILES };

  it('B-05: trocar de aba rápido não deixa as linhas de outra aba na tela', async () => {
    const pending = {};
    mockApiFetch.mockImplementation((url) => {
      if (url === `${prefix}/catalog`) return Promise.resolve(catalog);
      const m = url.match(/\/files\/([^/]+)\/rows/);
      if (!m) return Promise.resolve({});
      if (m[1] === 'alunos') return Promise.resolve(rowsPage([{ id: 1, _row_id: 1, nome: 'Linha Inicial' }], 1));
      return new Promise((resolve) => { pending[m[1]] = resolve; });
    });
    render(<Component />);
    await screen.findByText('Linha Inicial');

    fireEvent.click(screen.getByRole('tab', { name: /Aba B/ }));
    fireEvent.click(screen.getByRole('tab', { name: /Aba C/ }));
    await waitFor(() => expect(pending.aba_b && pending.aba_c).toBeTruthy());

    pending.aba_c(rowsPage([{ id: 3, _row_id: 3, nome: 'Linha da Aba C' }], 1));
    await screen.findByText('Linha da Aba C');
    pending.aba_b(rowsPage([{ id: 2, _row_id: 2, nome: 'Linha da Aba B' }], 1));

    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByText('Linha da Aba B')).toBeNull();
    expect(screen.getByText('Linha da Aba C')).toBeTruthy();
  });

  it('B-02: excluir a única linha da última página volta para a última página válida', async () => {
    let total = 51;
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === `${prefix}/catalog`) return catalog;
      if (opts.method === 'DELETE') { total = 50; return { deleted: 1, propagated_deleted: 0 }; }
      const offset = Number(param(url, 'offset') || 0);
      const n = Math.max(0, Math.min(50, total - offset));
      const items = Array.from({ length: n }, (_, i) => {
        const id = offset + i + 1;
        return { id, _row_id: id, nome: `N${id}` };
      });
      return rowsPage(items, total, offset);
    });
    render(<Component />);
    await screen.findByText('N1');

    fireEvent.click(screen.getByText('Próxima'));
    await screen.findByText('N51');
    fireEvent.click(screen.getByRole('button', { name: 'Excluir #51' }));

    await screen.findByText('N1');
    expect(screen.getByText(/Exibindo 50 de 50 registros/)).toBeTruthy();
  });
});
