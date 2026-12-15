# Data Model: Curadoria para Extensões (SRC) e Egressos-Dados

**Feature**: `054-src-egressos-curation`  
**Date**: 2026-12-15

## SQLite Table (`migrations/012_project_curation_operations.sql`)

```sql
CREATE TABLE IF NOT EXISTS project_curation_operations (
  op_id               TEXT PRIMARY KEY,
  project             TEXT NOT NULL,          -- 'src' | 'egressos_dados'
  op                  TEXT NOT NULL,          -- 'set_field'
  record_id           TEXT NOT NULL,          -- acao_id (src) | slug (egressos_dados)
  processo            TEXT,                   -- Processo nº (obrigatório em src)
  file_key            TEXT,                   -- contexto local opcional (egressos_dados)
  section_key         TEXT,                   -- contexto local opcional (egressos_dados)
  field               TEXT NOT NULL,
  old_value           TEXT,
  new_value           TEXT NOT NULL,
  old_raw_value       TEXT,                   -- valor bruto local para desfazer pending
  reason              TEXT NOT NULL,
  author              TEXT NOT NULL,
  created_at          TEXT NOT NULL,          -- UTC ISO 8601 (Z)
  status              TEXT NOT NULL DEFAULT 'pending',
  report_outcome      TEXT,
  report_reason       TEXT,
  report_source_value TEXT,
  updated_at          TEXT NOT NULL
);
```

## JSON Formats Sent to GitHub

### `src` → `estado/curadoria.json` (10 chaves exatas por operação, sem chaves extras)
```json
{
  "format_version": 1,
  "operations": [
    {
      "op_id": "6f1c2b9e-0d3a-4c55-9a51-2f3c8e7d1a10",
      "op": "set_field",
      "acao_id": "108",
      "processo": "23158.000916/2013-02",
      "field": "Campus",
      "old_value": "Vitória",
      "new_value": "Serra",
      "reason": "texto livre",
      "author": "login",
      "created_at": "2026-12-10T12:00:00Z"
    }
  ]
}
```

### `egressos_dados` → `data/curadoria.json` (9 chaves por operação; lista vazia = `[]`)
```json
{
  "format_version": 1,
  "operations": [
    {
      "op_id": "3f2b8c1e-5d0a-4e7b-9c46-1a2b3c4d5e6f",
      "op": "set_field",
      "slug": "pessoa-inventada-exemplo",
      "field": "cargo_atual",
      "old_value": "Desenvolvedora",
      "new_value": "Desenvolvedora Sênior",
      "reason": "promoção confirmada",
      "author": "login",
      "created_at": "2026-12-10T12:00:00Z"
    }
  ]
}
```

## State Machine (`status`)
- `pending` → editado localmente, ainda não enviado. Pode ser desfeito (`DELETE` restaura `old_raw_value` na tabela local e remove a operação).
- `sent` → enviado no PR ao GitHub.
- `applied` / `already_matched` / `conflict` / `superseded` / `invalid` / `missing_record` → atualizados pelo `curadoria_relatorio.json`.
- `invalid` → pode ser descartado localmente sem tocar os dados locais.
- `pending_removal` (exclusivo de `egressos_dados`) → operação `sent`/`applied`/`conflict` marcada para exclusão de `data/curadoria.json` no próximo envio; após commit confirmado no GitHub, o registro é removido localmente (e a lista publicada nunca apaga o arquivo, enviando `[]` se vazia).
