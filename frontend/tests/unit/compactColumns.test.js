import { describe, it, expect } from 'vitest';
import {
  getDefaultVisibleColumns,
  getPrimaryClickColumn,
  getRecordTabLabel,
} from '../../src/utils/compactColumns';

describe('compactColumns (SEP-056)', () => {
  describe('getDefaultVisibleColumns', () => {
    it('retorna apenas id, name e campus para researchers e students', () => {
      const all = [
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
      expect(getDefaultVisibleColumns(all, 'researchers')).toEqual(['id', 'name', 'campus']);
      expect(getDefaultVisibleColumns(all, 'students')).toEqual(['id', 'name', 'campus']);
    });

    it('retorna colunas compactas corretas para initiatives, advisorships, articles, research_productions e awards', () => {
      expect(
        getDefaultVisibleColumns(
          ['id', 'name', 'status', 'start_date', 'end_date', 'organization', 'team', 'campus'],
          'initiatives'
        )
      ).toEqual(['id', 'name', 'status', 'campus']);

      expect(
        getDefaultVisibleColumns(
          ['id', 'name', 'status', 'start_date', 'end_date', 'campus', 'advisorships', 'team'],
          'advisorships'
        )
      ).toEqual(['id', 'name', 'status', 'campus']);

      expect(
        getDefaultVisibleColumns(
          ['id', 'title', 'year', 'type', 'journal_conference', 'doi', 'campus'],
          'articles'
        )
      ).toEqual(['id', 'title', 'year', 'campus']);

      expect(
        getDefaultVisibleColumns(
          ['id', 'title', 'year', 'publisher', 'isbn', 'platform', 'campus'],
          'research_productions'
        )
      ).toEqual(['id', 'title', 'year', 'campus']);

      expect(
        getDefaultVisibleColumns(['id', 'researcher_id', 'title', 'year', 'campus'], 'awards')
      ).toEqual(['id', 'title', 'year', 'campus']);
    });

    it('retorna colunas compactas corretas para groups, organizations, campuses, fellowships, knowledge_areas, languages, professional_activities, proficiencies e Ações do SRC', () => {
      expect(
        getDefaultVisibleColumns(['id', 'name', 'short_name', 'organization', 'campus', 'leaders'], 'groups')
      ).toEqual(['id', 'name', 'short_name', 'campus']);
      expect(
        getDefaultVisibleColumns(['id', 'name', 'short_name', 'campus'], 'organizations')
      ).toEqual(['id', 'name', 'short_name', 'campus']);
      expect(
        getDefaultVisibleColumns(['id', 'name', 'short_name', 'organization_id'], 'campuses')
      ).toEqual(['id', 'name', 'short_name']);
      expect(
        getDefaultVisibleColumns(['id', 'name', 'value', 'campus'], 'fellowships')
      ).toEqual(['id', 'name', 'value', 'campus']);
      expect(
        getDefaultVisibleColumns(['id', 'name', 'campus'], 'knowledge_areas')
      ).toEqual(['id', 'name', 'campus']);
      expect(
        getDefaultVisibleColumns(['id', 'name', 'campus'], 'languages')
      ).toEqual(['id', 'name', 'campus']);
      expect(
        getDefaultVisibleColumns(
          ['id', 'researcher_id', 'institution_name', 'role_function', 'bond', 'period', 'campus'],
          'professional_activities'
        )
      ).toEqual(['id', 'institution_name', 'role_function', 'campus']);
      expect(
        getDefaultVisibleColumns(
          ['id', 'researcher_id', 'language_id', 'comprehension', 'speaking', 'reading', 'writing', 'campus'],
          'proficiencies'
        )
      ).toEqual(['id', 'researcher_id', 'language_id', 'campus']);
      expect(
        getDefaultVisibleColumns(['titulo', 'processo', 'natureza', 'tipo', 'coordenador'], 'Ações do SRC')
      ).toEqual(['titulo', 'processo', 'coordenador']);
    });

    it('faz interseção preservando ordem de allColumns e usa fallback de no máximo 4 colunas', () => {
      expect(getDefaultVisibleColumns(['id', 'name'], 'researchers')).toEqual(['id', 'name']);
      expect(
        getDefaultVisibleColumns(['id', 'col_a', 'col_b', 'name', 'col_c', 'col_d'], 'custom_entity')
      ).toEqual(['id', 'col_a', 'col_b', 'name']);
      expect(getDefaultVisibleColumns([], 'researchers')).toEqual([]);
    });
  });

  describe('getPrimaryClickColumn', () => {
    it('prioriza name > title > titulo > institution_name > role_function > id > primeira coluna', () => {
      expect(getPrimaryClickColumn(['id', 'name', 'campus'])).toBe('name');
      expect(getPrimaryClickColumn(['id', 'title', 'year'])).toBe('title');
      expect(getPrimaryClickColumn(['titulo', 'processo'])).toBe('titulo');
      expect(getPrimaryClickColumn(['id', 'institution_name', 'role_function'])).toBe('institution_name');
      expect(getPrimaryClickColumn(['id', 'role_function'])).toBe('role_function');
      expect(getPrimaryClickColumn(['id', 'researcher_id', 'language_id'])).toBe('id');
      expect(getPrimaryClickColumn(['codigo', 'descricao'])).toBe('codigo');
      expect(getPrimaryClickColumn([], ['id', 'name'])).toBe('name');
      expect(getPrimaryClickColumn([], [])).toBeNull();
    });
  });

  describe('getRecordTabLabel', () => {
    it('usa o valor da coluna principal, ou fallback #id, ou Novo Registro', () => {
      expect(getRecordTabLabel({ id: 10, name: 'Ana Silva' }, 'name')).toBe('Ana Silva');
      expect(getRecordTabLabel({ id: 10, titulo: 'Extensão X' }, 'titulo')).toBe('Extensão X');
      expect(getRecordTabLabel({ id: 10, name: '   ' }, 'name')).toBe('#10');
      expect(getRecordTabLabel({ id: 42 }, 'id')).toBe('#42');
      expect(getRecordTabLabel({}, 'name')).toBe('Novo Registro');
      expect(getRecordTabLabel(null, 'name')).toBe('Novo Registro');
    });
  });
});
