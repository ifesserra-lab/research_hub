# Feature Specification: Correção de Falha na Importação com Tabelas de Listagens Ausentes (`no such table: lc_arquivos`)

**Feature Branch**: `050-fix-missing-lc-tables`  
**Created**: 2026-12-10  
**Status**: Draft  
**Input**: Corrigir falha de importação `"no such table: lc_arquivos"` quando o banco local não possui tabelas de listagens [Issue #13]: Em `snapshot_with_prefix` (`src-tauri/src/import.rs`), limpar apenas as tabelas `lc_*` que efetivamente existirem na cópia do banco consultando `sqlite_master`, para que a ausência de tabelas de listagens nunca impeça a importação do `exports_canonical.zip`. Na abertura do banco (`db::initialize`), verificar se as tabelas das migrações já aplicadas existem (ex.: `lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos` quando `user_version >= 9`) e, caso alguma falte, reaplicar os comandos idempotentes `IF NOT EXISTS` registrando aviso em log para que a tela de listagens funcione automaticamente. Cobrir com testes de banco sem tabelas `lc_*` importando `exports_canonical.zip` e reabrindo o banco com recriação automática das tabelas.

## Clarifications

### Session 2026-12-10

- Q: Na autoverificação de integridade ao abrir o banco (`db::initialize`), quais tabelas ausentes devem ser verificadas e reparadas automaticamente? → A: Verificar todas as migrações de criação de tabelas idempotentes (`IF NOT EXISTS`) já aplicadas segundo `user_version`, reaplicando somente as que tiverem tabela faltante e registrando aviso em log.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Importar `exports_canonical.zip` mesmo quando tabelas de listagens faltam no banco local (Priority: P1)

Quando um usuário tenta importar o pacote `exports_canonical.zip` (na aba Horizon ou Horizon v2) e o banco de dados local não possui uma ou mais tabelas das listagens de matrícula (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`), a preparação da cópia de segurança pré-importação ignora com segurança as tabelas inexistentes em vez de interromper a operação, permitindo que a importação dos dados canônicos seja concluída normalmente.

**Why this priority**: Hoje o erro acontece na geração da cópia de segurança antes mesmo de o pacote ZIP ser lido, bloqueando 100% das importações em bancos locais afetados.

**Independent Test**: Preparar um banco local em versão de esquema atual sem as tabelas `lc_*` (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`), executar a importação de um `exports_canonical.zip` válido e confirmar que a cópia de segurança e a importação concluem sem erro, carregando todos os registros esperados.

**Acceptance Scenarios**:

1. **Given** um banco local sem nenhuma das tabelas `lc_*` (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`), **When** o usuário importa um `exports_canonical.zip` na aba Horizon ou Horizon v2, **Then** a cópia de segurança pré-importação é gerada sem erro e todos os registros do pacote são importados normalmente.
2. **Given** um banco local onde apenas parte das tabelas `lc_*` está ausente, **When** o usuário importa um `exports_canonical.zip`, **Then** apenas as tabelas `lc_*` existentes são limpas na cópia de segurança e a importação é concluída com sucesso.

---

### User Story 2 - Autoverificação e reparo idempotente de tabelas ausentes na abertura do banco (Priority: P1)

Ao abrir o aplicativo, durante a inicialização do banco de dados local, o sistema verifica se todas as tabelas esperadas pelas migrações já aplicadas existem de fato no arquivo. Caso alguma tabela esperada esteja ausente (por exemplo, tabelas de listagens em um banco já marcado em versão `>= 9`), o sistema reaplica de forma idempotente a definição das tabelas ausentes e registra um aviso em log, restaurando imediatamente o funcionamento da tela de listagens sem exigir scripts externos.

**Why this priority**: Elimina a causa raiz na experiência do usuário final, garantindo que bancos restaurados ou copiados de versões/máquinas diferentes voltem a funcionar integralmente ao abrir o app.

**Independent Test**: Abrir com o inicializador do banco um arquivo SQLite que esteja marcado com versão de esquema `>= 9` (ou atual) mas sem as tabelas `lc_*`, e confirmar que todas as tabelas ausentes são recriadas automaticamente, os dados já existentes nas demais tabelas são preservados e a tela de listagens passa a operar sem erros.

**Acceptance Scenarios**:

1. **Given** um banco local marcado como já migrado (`user_version >= 9`), porém sem uma ou mais tabelas `lc_*`, **When** o aplicativo inicializa o banco de dados, **Then** as tabelas ausentes são recriadas automaticamente de forma idempotente e um aviso é registrado em log.
2. **Given** um banco local íntegro com todas as tabelas presentes, **When** o aplicativo inicializa o banco de dados, **Then** nenhum dado existente é alterado ou perdido.

---

### User Story 3 - Preservar proteção de dados pessoais (LGPD) nas cópias de segurança (Priority: P2)

Quando as tabelas de listagens (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`) existem no banco local no momento da importação, a cópia de segurança pré-importação continua removendo integralmente os registros dessas tabelas antes de salvar o arquivo de snapshot no disco.

**Why this priority**: Garante que a tolerância a tabelas ausentes não enfraqueça a regra de privacidade que impede persistência de dados pessoais de listagens em snapshots.

**Independent Test**: Importar um `exports_canonical.zip` a partir de um banco que contém registros nas tabelas `lc_*` e confirmar que, no arquivo de snapshot gerado, todas as tabelas `lc_*` existentes ficaram vazias enquanto o banco principal permaneceu com os dados intactos (exceto pelas tabelas substituídas pela importação).

**Acceptance Scenarios**:

1. **Given** um banco local contendo registros nas tabelas `lc_*`, **When** ocorre uma importação de `exports_canonical.zip`, **Then** o snapshot salvo contém as tabelas `lc_*` completamente vazias (zero registros pessoais no snapshot).

---

### Edge Cases

- **Banco totalmente sem tabelas `lc_*`:** A geração de snapshot conclui sem tentar limpar tabelas inexistentes, e a abertura do banco recria todas as quatro tabelas `lc_*`.
- **Banco com apenas 1 ou 2 tabelas `lc_*` ausentes:** Apenas as tabelas presentes são limpas no snapshot; na inicialização do banco, apenas as tabelas faltantes são recriadas sem afetar os dados das demais.
- **Banco vazio (recém-criado, `user_version = 0`):** Segue o fluxo normal de aplicação sequencial das migrações sem gerar avisos falsos de reparo.
- **Reabertura repetida após o reparo:** Como a verificação é idempotente, reabrir o aplicativo em seguida encontra todas as tabelas presentes e não altera dados nem registra avisos desnecessários.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Durante a criação da cópia de segurança pré-importação (`snapshot`), o sistema MUST verificar quais tabelas de listagens (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`) realmente existem na cópia antes de executar a limpeza dos registros.
- **FR-002**: A ausência de qualquer tabela de listagens no banco local MUST NOT abortar ou impedir a criação do snapshot nem a importação de pacotes `exports_canonical.zip` (Horizon e Horizon v2).
- **FR-003**: Quando uma ou mais tabelas de listagens existirem no banco local, a criação do snapshot MUST continuar removendo todos os registros dessas tabelas na cópia de segurança, preservando a conformidade de privacidade.
- **FR-004**: Na inicialização do banco local, após garantir a versão de esquema esperada, o sistema MUST verificar a existência das tabelas de todas as migrações idempotentes de criação de tabelas (`IF NOT EXISTS`) já cobertas pelo `user_version` atual e, caso alguma esteja faltando, reaplicar apenas as migrações cuja(s) tabela(s) estejam ausentes (sem reexecutar instruções não-idempotentes de `ALTER TABLE` cujas colunas já existam).
- **FR-005**: Sempre que a inicialização detectar e reparar tabelas ausentes em um banco já migrado, o sistema MUST registrar um aviso em log indicando a condição detectada e o reparo realizado.
- **FR-006**: O reparo automático na inicialização MUST preservar integralmente todos os registros já existentes nas demais tabelas do banco local.

### Key Entities *(include if feature involves data)*

- **Banco Local (`hub.db`)**: Repositório único local em SQLite com controle de versão de esquema (`user_version`) e conjunto de tabelas gerenciadas por migrações.
- **Tabelas de Listagens (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`)**: Tabelas locais de apoio às listagens de matrícula sujeitas à limpeza de dados pessoais ao gerar snapshots de segurança pré-importação.
- **Snapshot Pré-Importação**: Cópia de segurança automática gerada antes de substituir tabelas canônicas na importação de pacotes ZIP.

## Assumptions

- Todas as definições DDL das migrações relevantes usam instruções idempotentes (`CREATE TABLE IF NOT EXISTS` / `CREATE INDEX IF NOT EXISTS`), permitindo reaplicação segura quando alguma tabela estiver ausente.
- A investigação da causa raiz aponta cenários como restauração de snapshot antigo, cópia parcial de `hub.db` entre máquinas/builds de branches distintos ou bancos onde `user_version` avançou sem executar todas as tabelas `lc_*`; a autoverificação na abertura torna o sistema resiliente a todos esses cenários.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das importações de `exports_canonical.zip` (Horizon e Horizon v2) em bancos locais sem tabelas `lc_*` concluem sem erro `"no such table"` e carregam todos os registros do pacote.
- **SC-002**: 100% dos bancos locais com versão de esquema `>= 9` e tabelas `lc_*` ausentes têm todas as tabelas faltantes recriadas automaticamente na próxima abertura, preservando 100% dos dados existentes nas demais tabelas.
- **SC-003**: 100% dos snapshots gerados a partir de bancos com tabelas `lc_*` populadas continuam com zero registros pessoais nessas tabelas após a limpeza.
- **SC-004**: A suíte automatizada cobre ambos os cenários (importação sem `lc_*` e reabertura com reparo automático) com 100% de aprovação.
