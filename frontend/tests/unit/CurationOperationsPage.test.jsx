/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import CurationOperationsPage from '../../src/components/CurationOperationsPage.jsx';

const mockApiFetch = vi.fn();
vi.mock('../../src/services/api.js', () => ({
  apiFetch: (...args) => mockApiFetch(...args),
}));

beforeEach(() => {
  mockApiFetch.mockReset();
  window.confirm = vi.fn().mockReturnValue(true);
});

afterEach(() => cleanup());

const SAMPLE_LIST = {
  items: [
    {
      op_id: 'op-pending-1',
      op: 'set_field',
      entity_type: 'person',
      horizon_id: 'person:lattes:10',
      target_route: 'researchers',
      field: 'campus',
      old_value: 'campus:serra',
      new_value: 'campus:vitoria',
      reason: 'Lotado em Vitória desde 2024',
      author: 'admin@admin.com',
      created_at: '2026-12-09T14:00:00Z',
      status: 'pending',
    },
    {
      op_id: 'op-sent-1',
      op: 'set_field',
      entity_type: 'person',
      horizon_id: 'person:lattes:20',
      target_route: 'researchers',
      field: 'name',
      old_value: 'Maria',
      new_value: 'Maria Silva',
      reason: 'Nome completo',
      author: 'admin@admin.com',
      created_at: '2026-12-08T10:00:00Z',
      status: 'sent',
    },
  ],
  counts: { total: 2, pending: 1, sent: 1, applied: 0, conflict: 0 },
};

describe('CurationOperationsPage (SEP-045 / Issue #5)', () => {
  it('lists operations with status counts, filters by status, and shows Undo only for pending', async () => {
    mockApiFetch
      .mockResolvedValueOnce(SAMPLE_LIST)
      .mockResolvedValueOnce({
        items: [SAMPLE_LIST.items[1]],
        counts: SAMPLE_LIST.counts,
      });

    render(<CurationOperationsPage />);

    expect(await screen.findByText('person:lattes:10')).toBeTruthy();
    expect(screen.getByText('campus:vitoria')).toBeTruthy();
    expect(screen.getByText('Lotado em Vitória desde 2024')).toBeTruthy();

    // Apenas 1 botão Desfazer (para a operação pending; não para sent)
    const undoButtons = screen.getAllByRole('button', { name: /desfazer/i });
    expect(undoButtons.length).toBe(1);

    // Filtrar por status "Enviadas"
    fireEvent.click(screen.getByRole('button', { name: /enviadas/i }));
    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/horizon-v2/curation/operations?status=sent');
    });
  });

  it('calls DELETE /horizon-v2/curation/operations/:opId when undoing a pending operation', async () => {
    mockApiFetch
      .mockResolvedValueOnce(SAMPLE_LIST)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({
        items: [SAMPLE_LIST.items[1]],
        counts: { total: 1, pending: 0, sent: 1, applied: 0, conflict: 0 },
      });

    render(<CurationOperationsPage />);

    const undoBtn = await screen.findByRole('button', { name: /desfazer/i });
    fireEvent.click(undoBtn);

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/horizon-v2/curation/operations/op-pending-1', {
        method: 'DELETE',
      });
    });
  });

  it('SEP-046: renders merge operations with keep/merged horizon_ids and warns about ZIP reimport on cancel', async () => {
    mockApiFetch
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-merge-1',
            op: 'merge',
            entity_type: 'person',
            horizon_id: 'person:lattes:A',
            keep_horizon_id: 'person:lattes:A',
            merged_horizon_ids: ['person:lattes:B', 'person:lattes:C'],
            target_route: 'researchers',
            field: null,
            old_value: null,
            new_value: null,
            reason: 'Duplicatas no SigPesq',
            author: 'admin@admin.com',
            created_at: '2026-12-09T15:00:00Z',
            status: 'pending',
          },
        ],
        counts: { total: 1, pending: 1, sent: 0, applied: 0, conflict: 0 },
      })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({
        items: [],
        counts: { total: 0, pending: 0, sent: 0, applied: 0, conflict: 0 },
      });

    render(<CurationOperationsPage />);

    expect(await screen.findByText(/person:lattes:B, person:lattes:C/)).toBeTruthy();
    expect(screen.getByText('Duplicatas no SigPesq')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /desfazer/i }));
    expect(window.confirm).toHaveBeenCalledWith(expect.stringMatching(/reimportar o ZIP/i));

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/horizon-v2/curation/operations/op-merge-1', {
        method: 'DELETE',
      });
    });
  });

  it('SEP-047: shows "Enviar correções ao GitHub" shortcut when pending operations exist', async () => {
    mockApiFetch.mockResolvedValueOnce(SAMPLE_LIST);
    render(<CurationOperationsPage />);

    const sendLink = await screen.findByRole('link', { name: /enviar correções ao github/i });
    expect(sendLink.getAttribute('href')).toBe('/horizon');
  });

  it('SEP-048: renders conflict source_value, invalid reason, and filters by report outcomes', async () => {
    mockApiFetch
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-conf-1',
            op: 'set_field',
            entity_type: 'person',
            horizon_id: 'person:lattes:10',
            target_route: 'researchers',
            field: 'campus',
            old_value: 'campus:serra',
            new_value: 'campus:vitoria',
            reason: 'Mudança de lotação',
            author: 'admin',
            created_at: '2026-12-09T14:00:00Z',
            status: 'conflict',
            report_outcome: 'conflict',
            report_source_value: 'campus:colatina',
          },
          {
            op_id: 'op-inv-1',
            op: 'set_field',
            entity_type: 'initiative',
            horizon_id: 'initiative:1',
            target_route: 'initiatives',
            field: 'status',
            old_value: 'Unknown',
            new_value: 'InvalidStatus',
            reason: 'Teste',
            author: 'admin',
            created_at: '2026-12-09T13:00:00Z',
            status: 'invalid',
            report_outcome: 'invalid',
            report_reason: 'Status fora da lista canônica',
          },
        ],
        counts: {
          total: 2,
          pending: 0,
          sent: 0,
          applied: 0,
          already_matched: 0,
          conflict: 1,
          invalid: 1,
          missing_record: 0,
          superseded: 0,
        },
      })
      .mockResolvedValueOnce({
        items: [],
        counts: {
          total: 2,
          pending: 0,
          sent: 0,
          applied: 0,
          already_matched: 0,
          conflict: 1,
          invalid: 1,
          missing_record: 0,
          superseded: 0,
        },
      });

    render(<CurationOperationsPage />);

    expect(await screen.findByText(/campus:colatina/)).toBeTruthy();
    expect(screen.getByText(/Status fora da lista canônica/)).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /inválidas/i }));
    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/horizon-v2/curation/operations?status=invalid');
    });
  });

  it('SEP-052: renders "Descartar" button only for invalid operations and deletes locally on confirm', async () => {
    mockApiFetch
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-inv-1',
            op: 'set_field',
            entity_type: 'person',
            horizon_id: 'person:lattes:10',
            target_route: 'researchers',
            field: 'resume',
            old_value: 'A',
            new_value: 'B',
            reason: 'Teste legado',
            author: 'admin',
            created_at: '2026-12-10T10:00:00Z',
            status: 'invalid',
            report_reason: 'Campo não aceito',
          },
          SAMPLE_LIST.items[1], // sent
        ],
        counts: { total: 2, pending: 0, sent: 1, invalid: 1 },
      })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({
        items: [SAMPLE_LIST.items[1]],
        counts: { total: 1, pending: 0, sent: 1, invalid: 0 },
      });

    render(<CurationOperationsPage />);

    const discardButtons = await screen.findAllByRole('button', { name: /descartar/i });
    expect(discardButtons.length).toBe(1);

    fireEvent.click(discardButtons[0]);

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/horizon-v2/curation/operations/op-inv-1', {
        method: 'DELETE',
      });
    });
  });
});
