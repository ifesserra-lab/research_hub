/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import EntityForm from '../../src/components/EntityForm.jsx';
import EntityPage from '../../src/components/EntityPage.jsx';

vi.mock('../../src/services/api', () => ({
  apiFetch: vi.fn(),
}));

import { apiFetch } from '../../src/services/api';

afterEach(() => cleanup());

describe('EntityForm (Horizon v2 & Legacy compatibility)', () => {
  it('renders nested objects and arrays in json_readonly fields (such as initiatives.enrichment) in a readable format', () => {
    const enrichmentObj = {
      source: 'sigpesq_project_files',
      project_code: '6903',
      needs_review: false,
      palavras_chave: ['IA', 'Processamento de Linguagem Natural'],
      objetivos: {
        geral: 'Desenvolver modelos de linguagem aplicados',
        especificos: ['Mapear corpus institucional', 'Avaliar acurácia'],
      },
    };

    const fields = [
      { name: 'id', label: 'ID', type: 'number' },
      { name: 'name', label: 'Nome', type: 'text' },
      { name: 'enrichment', label: 'Enriquecimento SIGPesq ( Vínculo )', type: 'json_readonly' },
    ];

    render(
      <EntityForm
        initialData={{
          id: 42,
          name: 'Projeto Horizon IA',
          enrichment: JSON.stringify(enrichmentObj),
        }}
        fields={fields}
        basePath="/horizon"
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );

    expect(screen.getByText(/sigpesq_project_files/i)).toBeTruthy();
    expect(screen.getByText(/6903/)).toBeTruthy();
    expect(screen.getByText(/IA, Processamento de Linguagem Natural/)).toBeTruthy();
    expect(screen.getByText(/Desenvolver modelos de linguagem aplicados/)).toBeTruthy();
    expect(screen.getByText(/Mapear corpus institucional/)).toBeTruthy();
    expect(screen.queryByText(/\[object Object\]/)).toBeNull();
  });

  it('scopes relationship links to basePath (/horizon vs /dashboard), maps singular/alias columns to valid routes, and renders non-routable objects as plain text', () => {
    const fields = [
      { name: 'organization', label: 'Organização ( Vínculo )', type: 'json_readonly' },
      { name: 'research_group', label: 'Grupo de Pesquisa ( Vínculo )', type: 'json_readonly' },
      { name: 'team', label: 'Equipe ( Vínculos )', type: 'json_readonly' },
      { name: 'initiative_type', label: 'Tipo de Iniciativa ( Vínculo )', type: 'json_readonly' },
    ];

    render(
      <EntityForm
        initialData={{
          id: 10,
          organization: JSON.stringify({ id: 1, name: 'IFES' }),
          research_group: JSON.stringify({ id: 7, name: 'LEDS' }),
          team: JSON.stringify([{ id: 99, name: 'Maria Pesquisadora' }]),
          initiative_type: JSON.stringify({ id: 2, name: 'Pesquisa Aplicada' }),
        }}
        fields={fields}
        basePath="/horizon"
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );

    const orgLink = screen.getByRole('link', { name: /ID: 1 - IFES/i });
    expect(orgLink.getAttribute('href')).toBe('/horizon/organizations?openId=1');

    const groupLink = screen.getByRole('link', { name: /ID: 7 - LEDS/i });
    expect(groupLink.getAttribute('href')).toBe('/horizon/groups?openId=7');

    const teamLink = screen.getByRole('link', { name: /ID: 99 - Maria Pesquisadora/i });
    expect(teamLink.getAttribute('href')).toBe('/horizon/researchers?openId=99');

    // initiative_type has no dedicated entity page route, so it must NOT render a broken link
    expect(screen.queryByRole('link', { name: /ID: 2 - Pesquisa Aplicada/i })).toBeNull();
    expect(screen.getByText(/Pesquisa Aplicada/)).toBeTruthy();
  });

  it('SEP-044: displays read-only horizon_id banner with copy button when showHorizonId is enabled in edit mode', () => {
    const fields = [{ name: 'name', label: 'Nome', type: 'text' }];

    render(
      <EntityForm
        initialData={{
          id: 10,
          name: 'Prof. Ada',
          horizon_id: 'person:lattes:0059221043399777',
        }}
        fields={fields}
        basePath="/horizon"
        showHorizonId={true}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );

    expect(screen.getByText(/Horizon ID/i)).toBeTruthy();
    expect(screen.getByText('person:lattes:0059221043399777')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Copiar/i })).toBeTruthy();
  });

  it('SEP-044: shows clear fallback when showHorizonId is enabled and horizon_id is missing, and hides banner when disabled or creating', () => {
    const fields = [{ name: 'name', label: 'Nome', type: 'text' }];

    const { rerender } = render(
      <EntityForm
        initialData={{ id: 10, name: 'Sem ID', horizon_id: null }}
        fields={fields}
        basePath="/horizon"
        showHorizonId={true}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.getByText(/Sem horizon_id associado/i)).toBeTruthy();

    // Horizon legado (showHorizonId=false) não exibe o bloco
    rerender(
      <EntityForm
        initialData={{ id: 10, name: 'Legado', horizon_id: 'campus:serra' }}
        fields={fields}
        basePath="/dashboard"
        showHorizonId={false}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.queryByText(/Horizon ID/i)).toBeNull();

    // Modo criação (sem id) não exibe o bloco
    rerender(
      <EntityForm
        initialData={{}}
        fields={fields}
        basePath="/horizon"
        showHorizonId={true}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.queryByText(/Horizon ID/i)).toBeNull();
  });

  it('SEP-045: requires reason when editing in Horizon v2 and sends _curation_reason on submit', async () => {
    const onSubmit = vi.fn();
    const { fireEvent } = await import('@testing-library/react');
    const fields = [{ name: 'name', label: 'Nome', type: 'text' }];

    render(
      <EntityForm
        initialData={{
          id: 10,
          name: 'João Silva',
          horizon_id: 'person:lattes:10',
        }}
        fields={fields}
        basePath="/horizon"
        showHorizonId={true}
        onSubmit={onSubmit}
        onCancel={vi.fn()}
      />,
    );

    const nameInput = screen.getByDisplayValue('João Silva');
    fireEvent.change(nameInput, { target: { value: 'João da Silva' } });

    // Tentar salvar sem preencher o motivo deve bloquear
    fireEvent.click(screen.getByRole('button', { name: /salvar/i }));
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getByText(/motivo da correção é obrigatório/i)).toBeTruthy();

    // Preencher motivo e salvar
    const reasonInput = screen.getByLabelText(/motivo da correção/i);
    fireEvent.change(reasonInput, { target: { value: 'Nome conforme Lattes' } });
    fireEvent.click(screen.getByRole('button', { name: /salvar/i }));

    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        name: 'João da Silva',
        _curation_reason: 'Nome conforme Lattes',
      }),
    );
  });

  it('SEP-045: loads relational dropdown options for campus in Horizon v2 and submits selected horizon_id', async () => {
    apiFetch.mockResolvedValueOnce([
      { id: 1, name: 'Campus Serra', horizon_id: 'campus:serra' },
      { id: 2, name: 'Campus Vitória', horizon_id: 'campus:vitoria' },
    ]);
    const onSubmit = vi.fn();
    const { fireEvent } = await import('@testing-library/react');
    const fields = [
      { name: 'name', label: 'Nome', type: 'text' },
      { name: 'campus', label: 'Campus ( Vínculo )', type: 'json_readonly' },
    ];

    render(
      <EntityForm
        initialData={{
          id: 10,
          name: 'João Silva',
          campus: JSON.stringify({ id: 1, name: 'Campus Serra' }),
          horizon_id: 'person:lattes:10',
        }}
        fields={fields}
        basePath="/horizon"
        showHorizonId={true}
        onSubmit={onSubmit}
        onCancel={vi.fn()}
      />,
    );

    const select = await screen.findByLabelText(/alterar campus/i);
    await waitFor(() => {
      expect(select.querySelectorAll('option').length).toBeGreaterThanOrEqual(3);
    });

    fireEvent.change(select, { target: { value: 'campus:vitoria' } });
    fireEvent.change(screen.getByLabelText(/motivo da correção/i), {
      target: { value: 'Transferido para Vitória' },
    });
    fireEvent.click(screen.getByRole('button', { name: /salvar/i }));

    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        campus: 'campus:vitoria',
        _curation_reason: 'Transferido para Vitória',
      }),
    );
  });

  it('SEP-051: shows local-only notice and does not require reason for advisorship:* records', async () => {
    const onSubmit = vi.fn();
    render(
      <EntityForm
        fields={[{ name: 'status', label: 'Status', type: 'text' }]}
        initialData={{
          id: 5016,
          horizon_id: 'advisorship:sigpesq-pt:5016-2210',
          status: 'Active',
        }}
        showHorizonId={true}
        onSubmit={onSubmit}
        onCancel={() => {}}
      />,
    );

    expect(screen.getByTestId('advisorship-local-only-notice')).toBeTruthy();
    expect(screen.queryByLabelText(/motivo da correção/i)).toBeNull();

    fireEvent.change(screen.getByDisplayValue('Active'), { target: { value: 'Concluded' } });
    fireEvent.click(screen.getByRole('button', { name: /salvar/i }));

    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 5016,
        status: 'Concluded',
      }),
    );
  });

  it('SEP-052: shows ETL syncable fields notice and skips mandatory reason when only non-ETL fields change', () => {
    const onSubmit = vi.fn();
    render(
      <EntityForm
        fields={[
          { name: 'name', label: 'Nome', type: 'text' },
          { name: 'resume', label: 'Resumo', type: 'text' },
        ]}
        initialData={{
          id: 10,
          horizon_id: 'person:lattes:10',
          name: 'João Silva',
          resume: 'Resumo antigo',
        }}
        showHorizonId={true}
        onSubmit={onSubmit}
        onCancel={() => {}}
      />,
    );

    const notice = screen.getByTestId('horizon-etl-fields-notice');
    expect(notice.textContent).toMatch(/campus.*name|name.*campus/i);

    // Editar apenas `resume` (não aceito pelo ETL) NÃO exige motivo
    fireEvent.change(screen.getByDisplayValue('Resumo antigo'), {
      target: { value: 'Resumo atualizado localmente' },
    });
    fireEvent.click(screen.getByRole('button', { name: /salvar/i }));

    expect(screen.queryByText(/motivo da correção é obrigatório/i)).toBeNull();
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        resume: 'Resumo atualizado localmente',
      }),
    );
  });
});

describe('EntityPage (apiPrefix and basePath support)', () => {
  beforeEach(() => {
    apiFetch.mockReset();
  });

  it('prefixes API requests with apiPrefix="/horizon-v2" when configured', async () => {
    apiFetch.mockResolvedValueOnce({
      items: [{ id: 1, name: 'Iniciativa V2' }],
      total: 1,
    });

    render(
      <EntityPage
        entity="initiatives"
        apiPrefix="/horizon-v2"
        basePath="/horizon"
        columns={['id', 'name']}
        fields={[
          { name: 'id', label: 'ID', type: 'number' },
          { name: 'name', label: 'Nome', type: 'text' },
        ]}
      />,
    );

    await waitFor(() => {
      expect(apiFetch).toHaveBeenCalledWith(
        '/horizon-v2/initiatives?limit=50&offset=0',
        expect.any(Object),
      );
    });
  });
});
