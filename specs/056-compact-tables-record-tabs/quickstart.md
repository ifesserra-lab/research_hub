# Quickstart Validation Guide: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Feature**: `056-compact-tables-record-tabs` | **Date**: 2026-12-17

## Pré-requisitos

- Dependências do frontend instaladas (`cd frontend && npm install`).
- Ambiente Rust/Tauri funcional para validação completa (`cargo test` e `make run`).

## 1. Validação Automatizada

```bash
# 1. Testes unitários do frontend (Vitest)
cd frontend && npm test

# 2. Build estático do frontend (necessário antes do cargo test)
cd frontend && npm run build

# 3. Suite Rust completa (valida rotas embarcadas e zero regressão)
cd ../src-tauri && cargo test
```

**Critérios esperados**:
- Todos os testes unitários passam, incluindo os novos testes de `compactColumns`, `useRecordTabs`, `RecordTabsBar`, `EntityTable`, `EntityPage` e `SrcAcoesPage`.
- `npm run build` gera todas as páginas sem erros.
- `cargo test` passa 100% sem falhas.

## 2. Validação Interativa no Aplicativo (`make run`)

1. Iniciar o app desktop com `make run`.
2. Abrir **Horizon** → **Researchers** (e também testar **Initiatives**, **Articles** e **Ações do SRC**):
   - **SC-001 / SC-002**: Confirmar que a tabela mostra apenas as colunas essenciais (ex.: `id`, `name`, `campus` em Pesquisadores) e cabe na tela sem rolagem horizontal.
   - **FR-001**: Clicar no botão **"Colunas"**, marcar uma coluna oculta (ex.: `classification`), confirmar que ela aparece e clicar em **"Restaurar padrão compacto"**.
   - **SC-003**: Confirmar que o botão **"Visualizar"** não existe mais na coluna de ações.
   - **SC-004 / SC-005**: Clicar no nome de 2 pesquisadores diferentes na tabela:
     - Verificar que cada clique abre uma nova aba dedicada no topo da tela ao lado da aba **"Listagem"**.
     - Clicar novamente no mesmo pesquisador na aba **"Listagem"** e confirmar que a aba existente é focada sem duplicar.
     - Alternar entre as abas e confirmar que a busca, filtros, ordenação e página da **"Listagem"** permaneceram intactos.
     - Alterar um campo em uma aba sem salvar e clicar em `×` para confirmar o aviso de descarte de alterações não salvas.
     - Salvar uma edição e confirmar que a listagem atualiza o nome/campo editado.
