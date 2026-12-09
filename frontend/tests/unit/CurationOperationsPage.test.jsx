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
});
