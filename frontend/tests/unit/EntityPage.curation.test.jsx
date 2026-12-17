/**
 * @vitest-environment jsdom
 *
 * SEP-031 — defeitos declarados do fluxo de curadoria na tela genérica de
 * entidades: B-01 (formulário obsoleto), B-02 (página além do fim), B-03
 * (seleção obsoleta para fusão) e B-05 (resposta de busca fora de ordem).
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup, within } from '@testing-library/react';
import React from 'react';
import EntityPage from '../../src/components/EntityPage';
import { apiFetch } from '../../src/services/api';

vi.mock('../../src/services/api', () => ({ apiFetch: vi.fn() }));

const FIELDS = [
  { name: 'id', label: 'ID', type: 'number' },
  { name: 'name', label: 'Nome' },
];

const page = (items, total = items.length) => ({ items, total });
const rows = () => screen.getAllByRole('row').slice(1); // sem o cabeçalho
const rowOf = (text) => rows().find((r) => within(r).queryByText(text));

beforeEach(() => {
  vi.clearAllMocks();
});
afterEach(cleanup);

describe('B-01 — o formulário mostra e grava o registro aberto', () => {
  it('trocar de registro com o formulário aberto exibe e salva os dados do novo', async () => {
    apiFetch.mockImplementation(async (url, opts = {}) => {
      if (opts.method === 'PUT') return {};
      return page([{ id: 1, name: 'Ana' }, { id: 2, name: 'Bia' }]);
    });
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());

    fireEvent.click(within(rowOf('Ana')).getByRole('button', { name: 'Ana' }));
    expect(screen.getByDisplayValue('Ana')).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: 'Listagem' }));
    fireEvent.click(within(rowOf('Bia')).getByRole('button', { name: 'Bia' }));
    expect(screen.queryByDisplayValue('Ana')).toBeNull();
    expect(screen.getByDisplayValue('Bia')).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Ana' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Bia' })).toBeTruthy();

    fireEvent.click(screen.getByText('Salvar'));
    await waitFor(() =>
      expect(apiFetch).toHaveBeenCalledWith('/researchers/2', expect.objectContaining({ method: 'PUT' }))
    );
    const put = apiFetch.mock.calls.find(([, o]) => o?.method === 'PUT');
    expect(JSON.parse(put[1].body)).toMatchObject({ id: 2, name: 'Bia' });
  });

  it('"Novo Registro" depois de abrir um registro começa vazio em sua própria aba', async () => {
    apiFetch.mockResolvedValue(page([{ id: 1, name: 'Ana' }]));
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());

    fireEvent.click(within(rowOf('Ana')).getByRole('button', { name: 'Ana' }));
    fireEvent.click(screen.getByText('Novo Registro'));
    expect(screen.queryByDisplayValue('Ana')).toBeNull();
    expect(screen.getByText('Criar')).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Novo Registro' })).toBeTruthy();
  });

  it('deduplica aba ao clicar no mesmo registro, preserva busca na Listagem, confirma fechamento sujo e fecha aba ao deletar', async () => {
    let items = [{ id: 1, name: 'Ana' }, { id: 2, name: 'Bia' }];
    apiFetch.mockImplementation(async (url, opts = {}) => {
      if (opts.method === 'DELETE') {
        items = items.filter((i) => i.id !== 1);
        return {};
      }
      return page(items);
    });
    const confirmSpy = vi.spyOn(window, 'confirm').mockReturnValue(false);

    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());

    const searchInput = screen.getByPlaceholderText('Buscar registro...');
    fireEvent.change(searchInput, { target: { value: 'An' } });

    fireEvent.click(within(rowOf('Ana')).getByRole('button', { name: 'Ana' }));
    expect(screen.getAllByRole('tab', { name: 'Ana' })).toHaveLength(1);

    // Alteração não salva bloqueia fechamento quando confirm retorna false
    fireEvent.change(screen.getByDisplayValue('Ana'), { target: { value: 'Ana Editada' } });
    fireEvent.click(screen.getByRole('button', { name: 'Fechar aba Ana' }));
    expect(confirmSpy).toHaveBeenCalledTimes(1);
    expect(screen.getByRole('tab', { name: /Ana/ })).toBeTruthy();

    // Voltar para Listagem preserva o termo de busca e clicar em Ana novamente não duplica a aba
    fireEvent.click(screen.getByRole('tab', { name: 'Listagem' }));
    expect(screen.getByPlaceholderText('Buscar registro...').value).toBe('An');
    fireEvent.click(within(rowOf('Ana')).getByRole('button', { name: 'Ana' }));
    expect(screen.getAllByRole('tab', { name: /Ana/ })).toHaveLength(1);

    // Deletar na Listagem fecha automaticamente a aba aberta de Ana
    fireEvent.click(screen.getByRole('tab', { name: 'Listagem' }));
    fireEvent.click(within(rowOf('Ana')).getByText('Deletar'));
    await waitFor(() => expect(screen.queryByRole('tab', { name: /Ana/ })).toBeNull());
    confirmSpy.mockRestore();
  });
});

describe('B-02 — a listagem nunca fica numa página que não existe', () => {
  it('apagar o único registro da última página volta para a última página válida', async () => {
    let total = 51;
    apiFetch.mockImplementation(async (url, opts = {}) => {
      if (opts.method === 'DELETE') { total = 50; return {}; }
      const offset = Number(new URL(url, 'http://x').searchParams.get('offset'));
      const count = Math.max(0, Math.min(50, total - offset));
      return page(Array.from({ length: count }, (_, i) => ({ id: offset + i + 1, name: `P${offset + i + 1}` })), total);
    });
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => screen.getByText(/Mostrando 1 a 50 de 51/));

    fireEvent.click(screen.getByText('Próxima'));
    await waitFor(() => screen.getByText(/Mostrando 51 a 51 de 51/));

    fireEvent.click(within(rowOf('P51')).getByText('Deletar'));
    await waitFor(() => screen.getByText(/Mostrando 1 a 50 de 50/));
    expect(screen.getByLabelText('Ir para página').value).toBe('1');
  });
});

describe('B-03 — a seleção para fusão reflete o que está na tela', () => {
  it('buscar limpa a seleção', async () => {
    // Como pela IPC: cada resposta é um array novo.
    apiFetch.mockImplementation(async () => page([{ id: 1, name: 'Ana' }, { id: 2, name: 'Bia' }]));
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());

    for (const r of rows()) fireEvent.click(within(r).getByRole('checkbox'));
    expect(screen.getByText('Fundir Selecionados').disabled).toBe(false);

    fireEvent.change(screen.getByPlaceholderText('Buscar registro...'), { target: { value: 'a' } });
    await waitFor(() => expect(apiFetch).toHaveBeenCalledWith(expect.stringContaining('search=a'), expect.anything()));
    await waitFor(() => expect(screen.getByText('Fundir Selecionados').disabled).toBe(true));
    for (const r of rows()) expect(within(r).getByRole('checkbox').checked).toBe(false);
  });

  it('apagar um registro limpa a seleção', async () => {
    let items = [{ id: 1, name: 'Ana' }, { id: 2, name: 'Bia' }, { id: 3, name: 'Caio' }];
    apiFetch.mockImplementation(async (url, opts = {}) => {
      if (opts.method === 'DELETE') { items = items.filter((i) => i.id !== 3); return {}; }
      return page(items);
    });
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());

    fireEvent.click(within(rowOf('Ana')).getByRole('checkbox'));
    fireEvent.click(within(rowOf('Caio')).getByRole('checkbox'));
    fireEvent.click(within(rowOf('Caio')).getByText('Deletar'));

    await waitFor(() => expect(rowOf('Caio')).toBeUndefined());
    for (const r of rows()) expect(within(r).getByRole('checkbox').checked).toBe(false);
  });
});

describe('B-05 — a busca exibe o resultado da última consulta', () => {
  it('uma resposta antiga que chega depois não sobrescreve a mais recente', async () => {
    const pending = {};
    apiFetch.mockImplementation((url) => {
      const term = new URL(url, 'http://x').searchParams.get('search') || '';
      if (!term) return Promise.resolve(page([{ id: 9, name: 'Inicial' }]));
      return new Promise((resolve) => { pending[term] = resolve; });
    });
    render(<EntityPage entity="researchers" columns={['id', 'name']} fields={FIELDS} />);
    await waitFor(() => expect(rowOf('Inicial')).toBeTruthy());

    const box = screen.getByPlaceholderText('Buscar registro...');
    fireEvent.change(box, { target: { value: 'a' } });
    fireEvent.change(box, { target: { value: 'an' } });
    await waitFor(() => expect(pending.a && pending.an).toBeTruthy());

    pending.an(page([{ id: 1, name: 'Ana' }]));
    await waitFor(() => expect(rowOf('Ana')).toBeTruthy());
    pending.a(page([{ id: 2, name: 'Bia' }, { id: 1, name: 'Ana' }]));

    await new Promise((r) => setTimeout(r, 20));
    expect(rowOf('Bia')).toBeUndefined();
    expect(screen.getByText(/de 1 registros/)).toBeTruthy();
  });
});
