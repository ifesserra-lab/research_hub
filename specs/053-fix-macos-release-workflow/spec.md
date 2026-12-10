# Feature Specification: Correção da Geração de Instalador macOS no Workflow de Release

**Feature Branch**: `053-fix-macos-release-workflow`  
**Created**: 2026-12-10  
**Status**: Draft  
**Input**: Corrigir geração de instalador macOS no workflow de Release (`.github/workflows/release.yml`) [Issue #15]: Investigar o cancelamento na fila do job build (`macos-latest`, `universal-apple-darwin`) na release `v1.6.0`, ajustar o workflow `.github/workflows/release.yml` (ex.: runner `macos-14`, `timeout-minutes` adequado e suporte a execução manual via `workflow_dispatch` para um tag específico e plataforma selecionável como macOS) para permitir gerar e anexar o `.dmg`/`.app` universal à release `v1.6.0` sem quebrar Windows/Linux.

## Clarifications

### Session 2026-12-10

- Q: Quando o workflow de Release for disparado manualmente (`workflow_dispatch`) para gerar um instalador ausente de uma tag já existente (ex.: `v1.6.0`), como o job `test` deve se comportar? → A: Executar sempre o job `test` sobre a tag informada (com `timeout-minutes` explícito) antes de iniciar o `build` da(s) plataforma(s) selecionada(s).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Garantir runner estável e limite de tempo adequado para o build macOS universal (Priority: P1)

Ao disparar uma release ou compilação desktop no GitHub Actions, o job de macOS (`universal-apple-darwin` gerando `.app` e `.dmg`) deve executar em um runner macOS explícito e estável (`macos-14`) com limite explícito de tempo (`timeout-minutes`) suficiente para compilar os dois alvos (`aarch64-apple-darwin` e `x86_64-apple-darwin`), evitando cancelamentos na fila ou expiração prematura, sem alterar o comportamento dos builds de Windows e Linux.

**Why this priority**: Na release `v1.6.0`, apenas o job de macOS foi cancelado na fila enquanto Windows e Linux publicaram normalmente, deixando a release sem instalador para macOS.

**Independent Test**: Inspecionar e validar estruturalmente o workflow de release confirmando que o job macOS utiliza `macos-14` com `timeout-minutes` adequado, mantém o alvo `universal-apple-darwin` e os bundles `app,dmg`, e preserva exatamente as entradas de matriz de Windows e Linux.

**Acceptance Scenarios**:

1. **Given** uma nova tag `v*.*.*` publicada no repositório, **When** o workflow de release executa após os testes, **Then** os três jobs de build (macOS em `macos-14`, Windows em `windows-latest` e Linux em `ubuntu-latest`) são disparados em paralelo com `timeout-minutes` definido e `fail-fast: false`.
2. **Given** a compilação universal para macOS demora mais do que o padrão curto de jobs simples, **When** o job inicia em `macos-14`, **Then** possui janela de tempo explícita suficiente (`timeout-minutes >= 60`) para concluir ambos os targets e gerar `.dmg` e `.app`.

---

### User Story 2 - Permitir reexecução manual direcionada para tag existente e plataforma específica (Priority: P1)

Quando uma plataforma específica falhar ou for cancelada em uma release já publicada (como ocorreu com o macOS na `v1.6.0`), o mantenedor pode acionar o workflow manualmente (`workflow_dispatch`) escolhendo: (1) uma **tag opcional** (ex.: `v1.6.0`) para fazer checkout e anexar os instaladores diretamente à release correspondente; e (2) a **plataforma desejada** (`all`, `macos`, `windows`, `linux`), evitando desperdiçar minutos de CI recompilando plataformas que já foram publicadas.

**Why this priority**: Permite recuperar imediatamente o instalador macOS ausente da `v1.6.0` sem precisar criar uma tag artificial `v1.6.1` nem recompilar Windows/Linux.

**Independent Test**: Validar os metadados de `workflow_dispatch` e as expressões condicionais da matriz e do passo de publicação/artifact: ao informar `tag = "v1.6.0"` e `platform = "macos"`, apenas o job `macos-14` é executado, o checkout usa `refs/tags/v1.6.0` e o instalador gerado é anexado à release `v1.6.0`.

**Acceptance Scenarios**:

1. **Given** o mantenedor executa manualmente o workflow informando `tag = "v1.6.0"` e `platform = "macos"`, **When** o workflow conclui, **Then** apenas o build macOS roda sobre o código da tag `v1.6.0` e anexa os bundles `.dmg`/`.app` à release `v1.6.0` existente, sem remover ou sobrescrever os instaladores Windows/Linux já anexados.
2. **Given** o mantenedor executa manualmente o workflow sem informar tag (campo vazio) e selecionando `platform = "macos"` (ou `all`), **When** o build conclui, **Then** os instaladores são enviados apenas como artifacts da execução do Actions, sem criar ou alterar releases no GitHub.
3. **Given** uma tag é enviada via `git push origin v1.7.0`, **When** o workflow dispara por evento `push`, **Then** todas as plataformas (`macos`, `windows`, `linux`) são compiladas e publicadas na release `v1.7.0` como já ocorria anteriormente.

---

### User Story 3 - Validação automatizada da estrutura do workflow de Release (Priority: P2)

Uma verificação automatizada na suíte de testes valida que o arquivo de workflow de release permanece sintaticamente válido e respeita os invariantes críticos (runner macOS explícito `macos-14`, `timeout-minutes` definido, inputs de `workflow_dispatch`, preservação das 3 plataformas e ausência de `fail-fast: true`), prevenindo regressões futuras.

**Why this priority**: Workflows YAML não são compilados pelo compilador da aplicação; uma checagem automatizada na suíte garante conformidade contínua.

**Independent Test**: Executar a suíte de testes automatizados e confirmar que o teste de validação do workflow passa e falha caso o runner macOS, `timeout-minutes` ou os inputs de `workflow_dispatch` sejam removidos.

**Acceptance Scenarios**:

1. **Given** o arquivo `.github/workflows/release.yml` atualizado, **When** a suíte de testes é executada, **Then** a validação confirma sintaxe YAML válida e presença obrigatória do runner `macos-14`, `timeout-minutes`, matriz para macOS/Windows/Linux e parâmetros de `workflow_dispatch`.

---

### Edge Cases

- **`workflow_dispatch` com tag inexistente ou vazia:** Se `inputs.tag` estiver vazio, o checkout usa o ref padrão da execução e apenas os artifacts de workflow são enviados; se `inputs.tag` for preenchido (ex.: `v1.6.0`), o checkout resolve `refs/tags/${{ inputs.tag }}` e o envio de release usa essa tag.
- **Execução manual direcionada para release já publicada (`v1.6.0`):** Anexar os novos assets `.dmg`/`.app` à release existente não deve apagar nem sobrescrever os assets `.exe`/`.msi`/`.deb`/`.rpm`/`.AppImage` já publicados naquela release.
- **Falha em uma plataforma durante release por `push` de tag:** `fail-fast: false` garante que Windows e Linux continuem concluindo mesmo se macOS falhar (e vice-versa).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O workflow de release MUST utilizar o runner `macos-14` (em vez do label genérico `macos-latest`) para o job de build macOS universal (`universal-apple-darwin`, bundles `app,dmg`).
- **FR-002**: Os jobs do workflow de release MUST definir `timeout-minutes` explícito e adequado (no mínimo `60` minutos no job `build` para suportar compilação universal macOS) e manter `fail-fast: false`.
- **FR-003**: O gatilho `workflow_dispatch` MUST aceitar ao menos dois inputs: `tag` (string opcional, padrão vazio, para direcionar uma tag existente como `v1.6.0`) e `platform` (choice opcional com opções `all`, `macos`, `windows`, `linux`, padrão `all`).
- **FR-004**: Quando `platform` for especificado no `workflow_dispatch`, apenas o(s) job(s) da(s) plataforma(s) selecionada(s) MUST executar na matriz; quando o disparo for por `push` de tag ou `platform == 'all'`, todas as 3 plataformas MUST executar.
- **FR-005**: Quando disparado por `push` de tag `v*.*.*` OU por `workflow_dispatch` com `inputs.tag` preenchido, o workflow MUST fazer checkout da tag alvo tanto no job `test` quanto no job `build`, executar o gate obrigatório de testes antes do build, compilar os instaladores da(s) plataforma(s) selecionada(s) e anexá-los à release correspondente à tag (criando-a se ainda não existir ou adicionando os assets à release existente). Quando `workflow_dispatch` não tiver `tag` preenchida, MUST enviar apenas artifacts de execução.
- **FR-006**: Os builds de Windows (`windows-latest`, `msi,nsis`) e Linux (`ubuntu-latest`, `deb,rpm,appimage`) MUST permanecer intactos e funcionais.

### Key Entities *(include if feature involves data)*

- **Parâmetros de Execução Manual (`workflow_dispatch.inputs`)**: `tag` (identificador opcional da tag alvo, ex.: `v1.6.0`) e `platform` (seletor de plataforma alvo: `all`, `macos`, `windows`, `linux`).

## Assumptions

- O repositório utiliza `GITHUB_TOKEN` com `permissions.contents: write`, suficiente para anexar novos assets a uma release já existente (como `v1.6.0`) via `tauri-action`.
- O cancelamento na fila observado na `v1.6.0` decorreu de contenção/timeout na fila do label `macos-latest` ao compilar `universal-apple-darwin` sem `timeout-minutes` explícito nem opção de reexecução isolada.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: O workflow `.github/workflows/release.yml` utiliza `macos-14` com `timeout-minutes` explícito (`>= 60`) mantendo 100% da configuração de Windows e Linux preservada.
- **SC-002**: O mantenedor consegue disparar manualmente o workflow escolhendo `platform = macos` e `tag = v1.6.0` executando apenas 1 job de build (em vez de 3) para anexar o instalador `.dmg`/`.app` à release `v1.6.0`.
- **SC-003**: 100% das verificações automatizadas de estrutura do workflow e da suíte existente passam sem regressões.
