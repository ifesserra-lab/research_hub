/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import GlobalAiChatPage from '../../src/components/GlobalAiChatPage.jsx';
import * as api from '../../src/services/api.js';

vi.mock('../../src/services/api.js', () => ({
  apiFetch: vi.fn(),
}));

const MOCK_OVERVIEW = {
  workspaces: [
    { scope: 'horizon-v2', label: 'Horizon', active: true, total_records: 120, tables_with_data: 4, total_tables: 15 },
    { scope: 'horizon', label: 'Horizon Legacy', active: false, total_records: 0, tables_with_data: 0, total_tables: 15 },
    { scope: 'src', label: 'SRC', active: true, total_records: 45, tables_with_data: 2, total_tables: 2 },
    { scope: 'egressos', label: 'Egressos', active: false, total_records: 0, tables_with_data: 0, total_tables: 2 },
    { scope: 'egressos-dados', label: 'Egressos — Dados', active: false, total_records: 0, tables_with_data: 0, total_tables: 2 },
  ],
  active_count: 2,
  total_records: 165,
};

const MOCK_PROVIDERS = {
  active_provider: 'anthropic',
  active_model: 'claude-3-5-sonnet-latest',
  providers: [
    { id: 'anthropic', name: 'Anthropic (Claude)', configured: true, model: 'claude-3-5-sonnet-latest', default_models: [] },
    { id: 'openai', name: 'OpenAI (ChatGPT)', configured: true, model: 'gpt-4o-mini', default_models: [] },
  ],
};

describe('GlobalAiChatPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    cleanup();
  });

  it('displays 5 workspace badges, sends cross-tab question, and allows pinning chart', async () => {
    api.apiFetch.mockImplementation((path, opts) => {
      if (path === '/ai/global/overview') return Promise.resolve(MOCK_OVERVIEW);
      if (path === '/ai/providers') return Promise.resolve(MOCK_PROVIDERS);
      if (path === '/ai/chat/global' && (!opts || opts.method !== 'POST')) return Promise.resolve([]);
      if (path === '/ai/chat/global' && opts?.method === 'POST') {
        return Promise.resolve([
          { id: 1, scope: 'global', role: 'user', content: 'Compare Horizon e SRC', charts: [] },
          {
            id: 2,
            scope: 'global',
            role: 'assistant',
            content: 'Comparativo entre **Horizon** (120) e **SRC** (45).',
            charts: [
              {
                title: 'Horizon vs SRC por Campus',
                subtitle: 'Cruzamento local',
                kind: 'grouped_bar',
                source_scopes: ['horizon-v2', 'src'],
                cross_dimension: 'campus',
                categories: ['Serra', 'Vitória'],
                series: [
                  { scope: 'horizon-v2', label: 'Horizon', color: '#2563eb', values: [80, 40] },
                  { scope: 'src', label: 'SRC', color: '#059669', values: [30, 15] },
                ],
                items: [],
              },
            ],
          },
        ]);
      }
      if (path === '/ai/global/charts' && opts?.method === 'POST') {
        return Promise.resolve({ id: 99 });
      }
      return Promise.resolve({});
    });

    render(<GlobalAiChatPage />);

    expect((await screen.findByTestId('scope-pill-horizon-v2')).textContent).toContain('120');
    expect(screen.getByTestId('scope-pill-src').textContent).toContain('45');
    expect(screen.getByTestId('scope-pill-egressos').textContent).toContain('Vazia');

    const input = screen.getByLabelText(/Pergunta para o Assistente Global/i);
    fireEvent.change(input, { target: { value: 'Compare Horizon e SRC' } });
    fireEvent.click(screen.getByRole('button', { name: /^Enviar$/i }));

    expect(await screen.findByText('Horizon vs SRC por Campus')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Fixar Gráfico/i }));

    await waitFor(() => {
      expect(api.apiFetch).toHaveBeenCalledWith(
        '/ai/global/charts',
        expect.objectContaining({ method: 'POST' })
      );
    });
  });

  it('preserves typed input when no AI provider is configured and warns when all 5 tabs are empty', async () => {
    api.apiFetch.mockImplementation((path) => {
      if (path === '/ai/global/overview') {
        return Promise.resolve({ workspaces: [], active_count: 0, total_records: 0 });
      }
      if (path === '/ai/providers') {
        return Promise.resolve({ active_provider: null, active_model: null, providers: [] });
      }
      return Promise.resolve([]);
    });

    render(<GlobalAiChatPage />);

    expect(await screen.findByText(/Nenhuma das 5 bases locais possui dados importados/i)).toBeTruthy();

    const input = screen.getByLabelText(/Pergunta para o Assistente Global/i);
    fireEvent.change(input, { target: { value: 'Minha pergunta preservada' } });
    fireEvent.click(screen.getByRole('button', { name: /^Enviar$/i }));

    expect(await screen.findByText(/Nenhum provedor de IA configurado/i)).toBeTruthy();
    expect(input.value).toBe('Minha pergunta preservada');
  });
});
