/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import ProjectCurationOperationsPage from '../../src/components/ProjectCurationOperationsPage.jsx';

const mockApiFetch = vi.fn();
vi.mock('../../src/services/api.js', () => ({
  apiFetch: (...args) => mockApiFetch(...args),
}));

beforeEach(() => {
  mockApiFetch.mockReset();
  window.confirm = vi.fn().mockReturnValue(true);
});

afterEach(() => cleanup());

describe('ProjectCurationOperationsPage (SEP-054 / Issue #17)', () => {
  it('renders src operations with conflict source_value, invalid reason, undo/discard, and refresh report', async () => {
    mockApiFetch
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-src-pending',
            project: 'src',
            op: 'set_field',
            record_id: '108',
            processo: '23158.000916/2013-02',
            field: 'Campus',
            old_value: 'Vitória',
            new_value: 'Serra',
            reason: 'Campus correto',
            author: 'admin',
            created_at: '2026-12-15T10:00:00Z',
            status: 'pending',
          },
          {
            op_id: 'op-src-conflict',
            project: 'src',
            op: 'set_field',
            record_id: '109',
            processo: '23158.000917/2013-02',
            field: 'Natureza',
            old_value: 'Pesquisa',
            new_value: 'Extensão',
            reason: 'Ajuste',
            author: 'admin',
            created_at: '2026-12-15T09:00:00Z',
            status: 'conflict',
            report_source_value: 'Ensino',
          },
          {
            op_id: 'op-src-invalid',
            project: 'src',
            op: 'set_field',
            record_id: '110',
            processo: '23158.000918/2013-02',
            field: 'Campus',
            old_value: 'Serra',
            new_value: 'Inexistente',
            reason: 'Teste',
            author: 'admin',
            created_at: '2026-12-15T08:00:00Z',
            status: 'invalid',
            report_reason: 'Valor inexistente no SRC',
          },
        ],
        counts: { total: 3, pending: 1, conflict: 1, invalid: 1 },
      })
      .mockResolvedValueOnce({ report_present: true, updated: 2, reapplied: 1 })
      .mockResolvedValueOnce({ items: [], counts: { total: 0, pending: 0 } })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ items: [], counts: { total: 0, pending: 0 } });

    render(<ProjectCurationOperationsPage project="src" title="Operações SRC" backHref="/src" />);

    expect(await screen.findByText('23158.000916/2013-02')).toBeTruthy();
    expect(screen.getByText('Ensino')).toBeTruthy();
    expect(screen.getByText(/Valor inexistente no SRC/)).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /atualizar relatório/i }));
    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith(
        '/curation/operations/refresh-report?project=src',
        { method: 'POST' }
      );
    });
    expect(await screen.findByTestId('report-refresh-notice')).toBeTruthy();
  });

  it('supports mark-removal ("Remover no próximo envio") for sent operations in egressos_dados', async () => {
    mockApiFetch
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-eg-sent',
            project: 'egressos_dados',
            op: 'set_field',
            record_id: 'pessoa-inventada-exemplo',
            field: 'empresa_atual',
            old_value: 'Acme',
            new_value: 'TechCorp',
            reason: 'Atualização',
            author: 'curador',
            created_at: '2026-12-15T10:00:00Z',
            status: 'sent',
          },
        ],
        counts: { total: 1, pending: 0, sent: 1, pending_removal: 0 },
      })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({
        items: [
          {
            op_id: 'op-eg-sent',
            project: 'egressos_dados',
            op: 'set_field',
            record_id: 'pessoa-inventada-exemplo',
            field: 'empresa_atual',
            old_value: 'Acme',
            new_value: 'TechCorp',
            reason: 'Atualização',
            author: 'curador',
            created_at: '2026-12-15T10:00:00Z',
            status: 'pending_removal',
          },
        ],
        counts: { total: 1, pending: 0, sent: 0, pending_removal: 1 },
      });

    render(
      <ProjectCurationOperationsPage
        project="egressos_dados"
        title="Operações Egressos-Dados"
        backHref="/egressos-dados"
      />
    );

    const removeBtn = await screen.findByRole('button', { name: /remover no próximo envio/i });
    fireEvent.click(removeBtn);

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith(
        '/curation/operations/op-eg-sent/mark-removal?project=egressos_dados',
        { method: 'POST' }
      );
    });
    expect(await screen.findByRole('button', { name: /cancelar remoção/i })).toBeTruthy();
  });
});
