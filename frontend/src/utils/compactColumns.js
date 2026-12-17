const COMPACT_ENTITY_COLUMNS = {
  researchers: ['id', 'name', 'campus'],
  students: ['id', 'name', 'campus'],
  articles: ['id', 'title', 'year', 'campus'],
  research_productions: ['id', 'title', 'year', 'campus'],
  awards: ['id', 'title', 'year', 'campus'],
  initiatives: ['id', 'name', 'status', 'campus'],
  advisorships: ['id', 'name', 'status', 'campus'],
  groups: ['id', 'name', 'short_name', 'campus'],
  organizations: ['id', 'name', 'short_name', 'campus'],
  campuses: ['id', 'name', 'short_name'],
  fellowships: ['id', 'name', 'value', 'campus'],
  knowledge_areas: ['id', 'name', 'campus'],
  languages: ['id', 'name', 'campus'],
  professional_activities: ['id', 'institution_name', 'role_function', 'campus'],
  proficiencies: ['id', 'researcher_id', 'language_id', 'campus'],
  'ações do src': ['titulo', 'processo', 'coordenador'],
  acoes: ['titulo', 'processo', 'coordenador'],
};

const PRIMARY_COLUMN_PRIORITY = [
  'name',
  'title',
  'titulo',
  'institution_name',
  'role_function',
  'id',
];

export function getDefaultVisibleColumns(allColumns = [], entityName = '') {
  if (!Array.isArray(allColumns) || allColumns.length === 0) {
    return [];
  }

  const key = String(entityName || '').trim().toLowerCase();
  const preset = COMPACT_ENTITY_COLUMNS[key];

  if (preset) {
    const matched = preset.filter((col) => allColumns.includes(col));
    if (matched.length > 0) {
      return matched.slice(0, 4);
    }
  }

  if (allColumns.length <= 4) {
    return [...allColumns];
  }

  const primary = getPrimaryClickColumn(allColumns, allColumns);
  const picked = [];
  if (allColumns.includes('id')) picked.push('id');
  for (const col of allColumns) {
    if (picked.length >= 3) break;
    if (!picked.includes(col) && col !== primary) {
      picked.push(col);
    }
  }
  if (primary && !picked.includes(primary)) {
    picked.push(primary);
  }
  return picked.slice(0, 4);
}

export function getPrimaryClickColumn(visibleColumns = [], allColumns = []) {
  const pool =
    Array.isArray(visibleColumns) && visibleColumns.length > 0
      ? visibleColumns
      : Array.isArray(allColumns)
        ? allColumns
        : [];

  if (pool.length === 0) return null;

  for (const candidate of PRIMARY_COLUMN_PRIORITY) {
    if (pool.includes(candidate)) {
      return candidate;
    }
  }
  return pool[0];
}

export function getRecordTabLabel(entity, primaryCol = null) {
  if (!entity || typeof entity !== 'object') {
    return 'Novo Registro';
  }

  const candidates = [primaryCol, 'name', 'title', 'titulo', 'institution_name', 'role_function'].filter(Boolean);
  for (const col of candidates) {
    if (col === 'id') continue;
    const val = entity[col];
    if (typeof val === 'string' && val.trim().length > 0) {
      return val.trim();
    }
  }

  if (entity.id !== undefined && entity.id !== null && String(entity.id).trim() !== '') {
    return `#${entity.id}`;
  }

  return 'Novo Registro';
}
