/**
 * @vitest-environment jsdom
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, cleanup, within } from '@testing-library/react';
import EntityTable from '../../src/components/EntityTable';

afterEach(cleanup);

const RESEARCHER_COLS = [
  'id',
  'name',
  'classification',
  'linkedin_url',
  'initiatives',
  'research_groups',
  'knowledge_areas',
  'academic_education',
  'articles',
  'advisorships',
  'campus',
];

const RESEARCHERS = [
  {
    id: 1,
    name: 'Ana Silva',
    classification: 'Doutor',
    linkedin_url: 'https://linkedin.com/in/ana',
    campus: 'Serra',
  },
  {
    id: 2,
    name: '',
    classification: 'Mestre',
    campus: 'Vitória',
  },
];

describe('EntityTable — Listagem Compacta, Colunas e Clique Direto (SEP-056)', () => {
  it('exibe por padrão apenas as colunas essenciais de researchers (id, name, campus) ocultando as demais', () => {
    render(
      <EntityTable
        entityName="researchers"
        entities={RESEARCHERS}
        columns={RESEARCHER_COLS}
        onEdit={vi.fn()}
        onDelete={vi.fn()}
      />
    );

    const headers = screen.getAllByRole('columnheader').map((th) => th.textContent.trim());
    expect(headers).toContain('id');
    expect(headers).toContain('name');
    expect(headers).toContain('campus');
    expect(headers).not.toContain('classification');
    expect(headers).not.toContain('linkedin_url');
    expect(headers).not.toContain('articles');

    expect(screen.queryByText('Doutor')).toBeNull();
    expect(screen.queryByText('https://linkedin.com/in/ana')).toBeNull();
  });

  it('permite reexibir/ocultar colunas via botão Colunas, trava a coluna principal e restaura o padrão compacto', () => {
    render(
      <EntityTable
        entityName="researchers"
        entities={RESEARCHERS}
        columns={RESEARCHER_COLS}
        onEdit={vi.fn()}
        onDelete={vi.fn()}
      />
    );

    const toggleBtn = screen.getByRole('button', { name: /Colunas/i });
    fireEvent.click(toggleBtn);

    const nameCheckbox = screen.getByLabelText('name');
    expect(nameCheckbox.disabled).toBe(true);
    expect(nameCheckbox.checked).toBe(true);

    const classCheckbox = screen.getByLabelText('classification');
    expect(classCheckbox.checked).toBe(false);
    fireEvent.click(classCheckbox);

    expect(screen.getByText('Doutor')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Restaurar padrão compacto/i }));
    expect(screen.queryByText('Doutor')).toBeNull();
  });

  it('não renderiza botão Visualizar e abre o registro ao clicar diretamente no nome ou no fallback #id', () => {
    const onEdit = vi.fn();
    render(
      <EntityTable
        entityName="researchers"
        entities={RESEARCHERS}
        columns={RESEARCHER_COLS}
        onEdit={onEdit}
        onDelete={vi.fn()}
      />
    );

    expect(screen.queryByText('Visualizar')).toBeNull();

    const anaButton = screen.getByRole('button', { name: 'Ana Silva' });
    fireEvent.click(anaButton);
    expect(onEdit).toHaveBeenCalledWith(RESEARCHERS[0]);

    const fallbackButton = screen.getByRole('button', { name: '#2' });
    fireEvent.click(fallbackButton);
    expect(onEdit).toHaveBeenCalledWith(RESEARCHERS[1]);
  });

  it('mantém funcionando Deletar, Vincular e seleção múltipla para fusão', () => {
    const onDelete = vi.fn();
    const onMerge = vi.fn();
    render(
      <EntityTable
        entityName="researchers"
        entities={RESEARCHERS}
        columns={RESEARCHER_COLS}
        onEdit={vi.fn()}
        onDelete={onDelete}
        onMerge={onMerge}
      />
    );

    const rows = screen.getAllByRole('row').slice(1);
    fireEvent.click(within(rows[0]).getByText('Deletar'));
    expect(onDelete).toHaveBeenCalledWith(1);

    expect(within(rows[0]).getByText('Vincular')).toBeTruthy();

    fireEvent.click(within(rows[0]).getByRole('checkbox'));
    fireEvent.click(within(rows[1]).getByRole('checkbox'));
    expect(screen.getByRole('button', { name: 'Fundir Selecionados' }).disabled).toBe(false);
  });
});
