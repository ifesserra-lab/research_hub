/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import DataControlCenter from '../../src/components/DataControlCenter.jsx';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: vi.fn(() => Promise.resolve(() => {})),
  }),
}));

const mockApiFetch = vi.fn();
vi.mock('../../src/services/api.js', () => ({
  apiFetch: (...args) => mockApiFetch(...args),
  onHorizonV2ImportProgress: vi.fn(() => Promise.resolve(() => {})),
}));

beforeEach(() => {
  mockApiFetch.mockReset();
});

afterEach(() => cleanup());

describe('DataControlCenter (Horizon v2 horizon_id_report — SEP-044)', () => {
  it('shows 100% confirmation when catalog_present is true and total_missing is 0', async () => {
    mockApiFetch.mockResolvedValueOnce({
      total_rows: 12,
      tables: [{ table: 'campuses', rows: 12 }],
      snapshot: null,
      horizon_id_report: {
        catalog_present: true,
        total_missing: 0,
        by_table: [],
        sample: [],
        omitted: 0,
      },
    });

    render(<DataControlCenter apiPrefix="/horizon-v2" />);
    fireEvent.click(screen.getByRole('button', { name: /escolher arquivo \.zip/i }));

    const banner = await screen.findByTestId('horizon-id-report');
    expect(banner.textContent).toMatch(/100% dos registros associados com horizon_id/i);
  });

  it('shows per-table totals, sample list, and omitted count when records lack horizon_id', async () => {
    mockApiFetch.mockResolvedValueOnce({
      total_rows: 200,
      tables: [{ table: 'researchers', rows: 200 }],
      snapshot: null,
      horizon_id_report: {
        catalog_present: true,
        total_missing: 102,
        by_table: [{ table: 'researchers', entity_type: 'person', missing: 102 }],
        sample: [{ table: 'researchers', entity_type: 'person', id: 99, label: 'Prof. Sem ID' }],
        omitted: 101,
      },
    });

    render(<DataControlCenter apiPrefix="/horizon-v2" />);
    fireEvent.click(screen.getByRole('button', { name: /escolher arquivo \.zip/i }));

    const banner = await screen.findByTestId('horizon-id-report');
    expect(banner.textContent).toMatch(/102 registros sem horizon_id/i);
    expect(banner.textContent).toMatch(/Prof\. Sem ID/i);
    expect(banner.textContent).toMatch(/\+ 101 registros adicionais omitidos/i);
  });

  it('SEP-049: displays sibling exports_parquet.zip path after local export', async () => {
    mockApiFetch.mockResolvedValueOnce({
      tables: [{ table: 'campuses', rows: 2 }],
      preserved_entries: 1,
      path: '/tmp/exports_canonical.zip',
      parquet_path: '/tmp/exports_parquet.zip',
    });

    render(<DataControlCenter apiPrefix="/horizon-v2" />);
    fireEvent.click(screen.getByRole('button', { name: /exportar \.zip/i }));

    expect(await screen.findByText(/Pacote Parquet: \/tmp\/exports_parquet\.zip/i)).toBeTruthy();
  });
});
