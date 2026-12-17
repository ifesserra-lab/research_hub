/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import GlobalPinnedChartsPage from '../../src/components/GlobalPinnedChartsPage.jsx';
import * as api from '../../src/services/api.js';

vi.mock('../../src/services/api.js', () => ({
  apiFetch: vi.fn(),
}));

describe('GlobalPinnedChartsPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(window, 'confirm').mockReturnValue(true);
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('renders pinned cross-tab charts and deletes a chart on confirmation', async () => {
    api.apiFetch.mockImplementation((path, opts) => {
      if (path === '/ai/global/charts' && (!opts || opts.method !== 'DELETE')) {
        return Promise.resolve([
          {
            id: 7,
            title: 'Campi: Horizon vs SRC',
            subtitle: 'Cruzamento local',
            kind: 'grouped_bar',
            source_scopes: ['horizon-v2', 'src'],
            cross_dimension: 'campus',
            created_at: '2026-11-23 15:00:00',
            chart: {
              title: 'Campi: Horizon vs SRC',
              categories: ['Serra'],
              series: [
                { scope: 'horizon-v2', label: 'Horizon', color: '#2563eb', values: [12] },
                { scope: 'src', label: 'SRC', color: '#059669', values: [5] },
              ],
              items: [],
            },
          },
        ]);
      }
      return Promise.resolve({});
    });

    render(<GlobalPinnedChartsPage />);

    expect(await screen.findByText('Campi: Horizon vs SRC')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Baixar Imagem \(PNG\)/i })).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Remover gráfico/i }));

    await waitFor(() => {
      expect(api.apiFetch).toHaveBeenCalledWith('/ai/global/charts/7', { method: 'DELETE' });
      expect(screen.queryByText('Campi: Horizon vs SRC')).toBeNull();
    });
  });
});
