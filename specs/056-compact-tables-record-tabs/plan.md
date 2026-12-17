# Implementation Plan: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Branch**: `056-compact-tables-record-tabs` | **Date**: 2026-12-17 | **Spec**: [spec.md](file:///home/thiagodeps/researchhub_leds/research_hub/specs/056-compact-tables-record-tabs/spec.md)

**Input**: Feature specification from `/specs/056-compact-tables-record-tabs/spec.md`

## Summary

Compactar visualmente as listagens tabulares de entidades em **Horizon**, **Horizon Legacy** e **Ações SRC** exibindo por padrão apenas 3 a 4 colunas essenciais (com controle discreto **"Colunas"** para reexibição temporária), remover o botão **"Visualizar"** tornando o nome/identificador principal da linha clicável, e abrir a visualização/edição completa de cada registro em uma **barra de abas interna dedicada** (`Listagem` + abas individuais por registro) preservando integralmente busca, filtros, ordenação, paginação e dados armazenados.

## Technical Context

**Language/Version**: JavaScript (ES2022+) / React 18 + Astro 4 (`frontend/`), Rust 2021 (`src-tauri/` sem alterações nesta feature)

**Primary Dependencies**: React 18, Tailwind CSS, Astro 4, Vitest + Testing Library

**Storage**: SQLite embarcado via Rust/Tauri (`src-tauri/`) — **sem alterações de schema, migrações ou persistência**

**Testing**: `npm test` (Vitest + `@testing-library/react`), `npm run build` (Astro static build), `cargo test` (suite Rust completa)

**Target Platform**: Linux e Windows (aplicação desktop Tauri 2.0)

**Project Type**: desktop-app (Tauri 2.0 + frontend Astro/React embarcado)

**Performance Goals**: Alternância instantânea entre abas (<16ms, sem refetch ao voltar à listagem) e zero rolagem horizontal em telas >= 1280px

**Constraints**: Mudança restrita ao frontend (Horizon, Horizon Legacy e Ações SRC; Egressos e Egressos — Dados fora do escopo); zero perda de dados, zero alteração em exportações canônicas e zero duplicação de lógica de negócio no JS

**Scale/Scope**: 15 entidades em Horizon (`/horizon/*`), 15 entidades em Horizon Legacy (`/dashboard/*`) e Ações do SRC (`/src/acoes`) — todas atendidas centralmente por `EntityTable.jsx`, `EntityPage.jsx` e `SrcAcoesPage.jsx`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: **PASS** — Testes unitários em Vitest serão escritos/atualizados antes da implementação para `compactColumns.js`, `useRecordTabs.js`, `RecordTabsBar.jsx`, `EntityTable.jsx`, `EntityPage.curation.test.jsx` e `SrcAcoesPage.curation.test.jsx`.
- **II. Paridade Funcional Antes de Melhoria**: **PASS** — Nenhum campo, vínculo ou regra de exportação canônica é removido; as colunas secundárias apenas ficam ocultas por padrão na grade e permanecem íntegras no `EntityForm`, nos filtros e nas exportações.
- **III. Testes Rigorosos (Rust e Front-end)**: **PASS** — Cobertura completa via `npm test`, `npm run build` e `cargo test`.
- **IV. CRUD Completo e Operações Diretas**: **PASS** — Criar, ver (via clique direto no nome em nova aba), editar, deletar, vincular e fundir permanecem 100% operacionais.
- **V. Aplicação Desktop Local e Autocontida**: **PASS** — 100% offline/local, sem novas janelas externas ou camadas HTTP.
- **VI. Lógica de Negócio em Rust**: **PASS** — Nenhuma lógica SQL, leitura de arquivo ou regra de domínio é adicionada ao frontend; apenas apresentação tabular e estado efêmero de abas de UI.

*Post-Design Re-check*: Todos os 6 princípios continuam atendidos após o desenho de `research.md`, `data-model.md` e `contracts/ui-contracts.md`.

## Project Structure

### Documentation (this feature)

```text
specs/056-compact-tables-record-tabs/
├── plan.md              # Este arquivo
├── research.md          # Decisões arquiteturais (Phase 0)
├── data-model.md        # Modelos de estado de UI (Phase 1)
├── quickstart.md        # Guia de validação (Phase 1)
├── contracts/
│   └── ui-contracts.md  # Contratos de utilitários, hooks e componentes (Phase 1)
└── tasks.md             # Lista de tarefas TDD (/speckit-tasks)
```

### Source Code (repository root)

```text
frontend/
├── src/
│   ├── utils/
│   │   └── compactColumns.js          # [NEW] Resolução de colunas compactas e coluna clicável
│   ├── hooks/
│   │   └── useRecordTabs.js           # [NEW] Gerenciamento de abas dinâmicas de registros
│   ├── components/
│   │   ├── RecordTabsBar.jsx          # [NEW] Barra de abas acessível (Listagem + registros)
│   │   ├── EntityTable.jsx            # [MOD] Sem botão Visualizar, clique no nome, popover Colunas
│   │   ├── EntityPage.jsx             # [MOD] Integra RecordTabsBar + useRecordTabs
│   │   └── SrcAcoesPage.jsx           # [MOD] Integra RecordTabsBar + useRecordTabs
└── tests/
    └── unit/
        ├── compactColumns.test.js     # [NEW] Testes unitários de colunas compactas
        ├── useRecordTabs.test.js      # [NEW] Testes unitários do hook de abas
        ├── RecordTabsBar.test.jsx     # [NEW] Testes de componente da barra de abas
        ├── EntityTable.test.jsx       # [NEW] Testes de clique no nome, sem Visualizar, Colunas
        ├── EntityPage.curation.test.jsx  # [MOD] Adaptado para clique no nome e múltiplas abas
        └── SrcAcoesPage.curation.test.jsx # [MOD] Adaptado para clique no título e múltiplas abas
```

**Structure Decision**: Toda a feature é encapsulada na camada de apresentação React em `frontend/src/` com testes unitários em `frontend/tests/unit/`, aproveitando a arquitetura centralizada de `EntityTable.jsx`, `EntityPage.jsx` e `SrcAcoesPage.jsx` para cobrir automaticamente todas as 31 telas tabulares (Horizon, Horizon Legacy e Ações SRC) sem duplicação de código nem alterações nas 30 páginas `.astro`.

## Complexity Tracking

> Nenhuma violação à Constituição; tabela não aplicável.
