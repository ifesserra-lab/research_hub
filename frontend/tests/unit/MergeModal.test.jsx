/**
 * @vitest-environment jsdom
 *
 * SEP-031 FR-003 / FR-005 (B-04): o diálogo de fusão coleta o campo próprio da
 * entidade — "name" quando existe, "title" caso contrário — e a fusão não é
 * oferecida quando a entidade não tem nenhum dos dois. O núcleo Rust continua
 * sendo a autoridade: recusa um payload sem o campo resolvido.
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen, fireEvent, cleanup } from '@testing-library/react';
import React from 'react';
import MergeModal from '../../src/components/MergeModal';
import EntityTable from '../../src/components/EntityTable';

afterEach(cleanup);

describe('MergeModal', () => {
  it('envia o valor no campo "title" quando é o campo resolvido', () => {
    const onMerge = vi.fn();
    render(
      <MergeModal entityName="articles" resolverField="title" selectedIds={[1, 2]}
                  onMerge={onMerge} onCancel={() => {}} />
    );
    expect(screen.getByText(/título final/i)).toBeTruthy();
    fireEvent.change(screen.getByRole('textbox'), { target: { value: 'Artigo Final' } });
    fireEvent.click(screen.getByText('Confirmar Fusão'));
    expect(onMerge).toHaveBeenCalledWith([1, 2], { title: 'Artigo Final' });
  });

  it('envia o valor no campo "name" quando é o campo resolvido', () => {
    const onMerge = vi.fn();
    render(
      <MergeModal entityName="groups" resolverField="name" selectedIds={[7, 8]}
                  onMerge={onMerge} onCancel={() => {}} />
    );
    expect(screen.getByText(/nome final/i)).toBeTruthy();
    fireEvent.change(screen.getByRole('textbox'), { target: { value: 'Grupo' } });
    fireEvent.click(screen.getByText('Confirmar Fusão'));
    expect(onMerge).toHaveBeenCalledWith([7, 8], { name: 'Grupo' });
  });
});

describe('EntityTable — oferta de fusão', () => {
  const base = { entities: [{ id: 1 }, { id: 2 }], onEdit() {}, onDelete() {}, onMerge() {}, onLink() {} };

  it('mostra a fusão em entidade com título', () => {
    render(<EntityTable {...base} entityName="articles" columns={['id', 'title']} />);
    expect(screen.queryByText('Fundir Selecionados')).toBeTruthy();
  });

  it('não oferece fusão em entidade sem nome nem título', () => {
    render(<EntityTable {...base} entityName="proficiencies" columns={['id', 'reading']} />);
    expect(screen.queryByText('Fundir Selecionados')).toBeNull();
  });
});
