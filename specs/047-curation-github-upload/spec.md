# Feature Specification: Envio de Operações de Curadoria ao `horizon_etl` (`horizon_curations.json`)

**Feature Branch**: `047-curation-github-upload`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: User description: "Curadoria como fonte de verdade (4/5) [Issue #7]: Na aba Horizon, o envio ao GitHub deve enviar apenas o arquivo de curadoria data/curation/horizon_curations.json (formato {"format_version": 1, "operations": [...]}) contendo todas as operações enviadas até hoje em ordem de created_at, em vez do zip editado, usando nova branch para revisão via PR (SEP-038). Após envio, operações pending passam para sent. Validar antes do envio que toda operação possui horizon_id, reason, não contém dados sensíveis (LGPD como CPF/telefone) e respeita a lista aceita pelo ETL (spec 046): set_field em person.campus, research_group.campus, initiative.campus (horizon_id do campus), person.name, organization.name, initiative.status (Active, Concluded, In Progress, Cancelled, Unknown); e merge apenas em person, organization e research_group."

## Clarifications

### Session 2026-12-09

- Q: Quando o repositório remoto (`horizon_etl`) já possuir um arquivo `data/curation/horizon_curations.json` na branch base (por exemplo, com correções enviadas anteriormente por outro curador), como o envio deve montar a lista final de operações? (FR-002) → A: Ler o `horizon_curations.json` existente na branch base (se houver), fazer a união sem duplicatas por `op_id` com as operações locais e ordenar tudo por `created_at`.
- Q: Quando um curador já tinha salvo anteriormente um caminho `.zip` (ex.: `data/exports/exports_canonical.zip`) nas configurações de envio do Horizon v2, como o sistema deve tratar esse caminho ao atualizar para esta versão? (FR-001) → A: Assumir automaticamente `data/curation/horizon_curations.json` quando o caminho salvo do `horizon_v2` estiver vazio ou terminar em `.zip` (e exigir `.json` em edições manuais).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Publicar `data/curation/horizon_curations.json` no GitHub em vez do ZIP editado (Priority: P1)

Um curador autenticado concluiu suas correções (`set_field` e/ou `merge`) na aba Horizon e aciona o envio para o repositório GitHub configurado (por padrão `ifesserra-lab/horizon_etl`, destino padrão `data/curation/horizon_curations.json`). Em vez de gerar e enviar o arquivo `exports_canonical.zip` editado (que seria sobrescrito pela próxima execução semanal do ETL), o sistema monta o documento JSON legível `{"format_version": 1, "operations": [...]}` contendo todas as operações de curadoria acumuladas até o momento (tanto as já enviadas quanto as `pending` atuais) em ordem cronológica crescente de `created_at`, envia exclusivamente esse arquivo para o GitHub (por padrão criando uma nova branch para revisão via Pull Request) e, somente após o envio remoto ser confirmado com sucesso, promove o status das operações `pending` incluídas para `sent`.

**Why this priority**: Esta é a entrega que efetivamente conecta o ResearchHub ao `horizon_etl`. O arquivo JSON pequeno e revisável em Pull Request substitui o envio destrutivo de ZIPs editados e permite que cada correção continue valendo após todas as rodadas semanais do ETL.

**Independent Test**: Registrar uma operação `set_field` (`pending`) e uma operação `merge` (`pending`) junto a uma operação anterior já `sent`, acionar o upload do Horizon v2 para o GitHub e confirmar que: (a) o arquivo enviado é `data/curation/horizon_curations.json` no formato `{"format_version": 1, "operations": [...]}` com as 3 operações em ordem crescente de `created_at`; (b) nenhum ZIP foi enviado; e (c) após o sucesso, as operações `pending` passaram para `sent`.

**Acceptance Scenarios**:

1. **Given** operações de curadoria gravadas na base local (incluindo operações `pending` e operações anteriores já `sent`/`applied`), **When** o curador executa o envio para o GitHub na aba Horizon, **Then** o sistema envia apenas `data/curation/horizon_curations.json` (caminho padrão configurável com extensão `.json`) em uma nova branch (ou branch selecionada) contendo `{"format_version": 1, "operations": [...]}` ordenado por `created_at` crescente, e após o sucesso altera todas as operações `pending` enviadas para `sent`.
2. **Given** que o envio remoto falha (erro de rede, token inválido ou conflito de branch), **When** o upload é abortado, **Then** nenhuma operação `pending` muda para `sent`, preservando o estado local para nova tentativa.
3. **Given** que não há nenhuma operação `pending` para enviar (ou nenhuma operação registrada), **When** o curador tenta acionar o envio para o GitHub, **Then** o sistema informa claramente que não há novas operações pendentes para publicar (evitando commits vazios ou desnecessários).

---

### User Story 2 - Validar operações contra a lista aceita pelo `horizon_etl` antes do envio (Priority: P2)

Antes de realizar qualquer requisição de envio ao GitHub, o sistema valida rigorosamente cada operação que compõe `horizon_curations.json` contra o contrato da spec 046 do `horizon_etl`. Qualquer operação com campo, entidade ou valor fora da lista permitida (ou sem `horizon_id` / `reason`) bloqueia o envio antes de tocar no repositório remoto e apresenta uma mensagem clara indicando qual operação precisa ser corrigida ou cancelada.

**Why this priority**: Evita abrir Pull Requests que seriam rejeitados pelo pipeline do `horizon_etl` e dá feedback imediato ao curador ainda no aplicativo.

**Independent Test**: Inserir operações inválidas (ex.: `set_field` em campo não aceito como `person.birthday`, `initiative.campus` com texto livre em vez de `campus:*`, `initiative.status` com valor `"Ativo"` fora da lista canônica, ou `merge` em `campus`) e confirmar que o envio é bloqueado localmente com erro descritivo antes de qualquer chamada ao GitHub.

**Acceptance Scenarios**:

1. **Given** uma operação `set_field` em `person.campus`, `research_group.campus` ou `initiative.campus`, **When** a validação pré-envio é executada, **Then** ela só é aceita se `new_value` for um `horizon_id` de campus válido (prefixo `campus:` não vazio); caso contrário, o envio é bloqueado.
2. **Given** uma operação `set_field` em `initiative.status`, **When** a validação pré-envio é executada, **Then** ela só é aceita se `new_value` for exatamente um dos valores canônicos (`Active`, `Concluded`, `In Progress`, `Cancelled`, `Unknown`); qualquer outro valor bloqueia o envio.
3. **Given** uma operação `set_field` em `person.name` ou `organization.name`, **When** a validação pré-envio é executada, **Then** ela é aceita desde que `new_value` seja texto não vazio.
4. **Given** uma operação `set_field` em qualquer outro par `(entity_type, field)` fora da lista da spec 046 (ou `merge` em entidade fora de `person`, `organization`, `research_group`), **When** o curador tenta enviar, **Then** o envio é recusado com mensagem clara identificando a operação rejeitada.

---

### User Story 3 - Proteção LGPD contra vazamento de dados pessoais sensíveis no repositório público (Priority: P2)

Como o arquivo `data/curation/horizon_curations.json` é publicado em um repositório público no GitHub (`ifesserra-lab/horizon_etl`), o sistema deve inspecionar os campos textuais de todas as operações antes do envio (`new_value`, `old_value`, `reason`) e bloquear imediatamente o envio caso detecte padrões de dados pessoais sensíveis como CPF, telefone ou e-mail pessoal, evitando exposição indevida sob a LGPD.

**Why this priority**: Requisito legal e de segurança explícito da Issue #7 ("O arquivo vai para um repositório público. Ele não pode ter CPF, telefone nem outro dado pessoal sensível, nem em `new_value`, nem em `reason`").

**Independent Test**: Criar uma operação cujo `reason` ou `new_value` contenha um CPF (formatado ou 11 dígitos), um telefone brasileiro ou um endereço de e-mail; acionar o envio para o GitHub e confirmar que o envio é bloqueado antes de qualquer requisição de rede, exibindo aviso claro de LGPD apontando a operação e o campo bloqueado.

**Acceptance Scenarios**:

1. **Given** uma operação contendo um CPF (ex.: `123.456.789-01` ou sequência equivalente) em `reason` ou `new_value`, **When** o curador tenta enviar para o GitHub, **Then** o envio é bloqueado localmente com alerta de LGPD indicando o motivo do bloqueio e nenhuma requisição é enviada ao GitHub.
2. **Given** uma operação contendo um número de telefone (ex.: `(27) 99999-8888`, `27 99999-8888`) ou endereço de e-mail pessoal em `reason` ou `new_value`, **When** o curador tenta enviar para o GitHub, **Then** o envio é bloqueado localmente com alerta de LGPD.
3. **Given** que o campo `author` local do ResearchHub é um e-mail de login (como `admin@admin.com`), **When** o arquivo público `horizon_curations.json` é serializado, **Then** o sistema evita expor e-mail pessoal completo no arquivo público (ou usa um identificador seguro sem domínio de e-mail) sem acionar falso positivo nem vazar dado pessoal.

---

### Edge Cases

- **Caminho padrão e validação de extensão no Horizon v2**: Na configuração de sincronização do Horizon v2, o envio passa a apontar por padrão para `data/curation/horizon_curations.json` (exigindo extensão `.json`, em vez de `.zip`), enquanto o **download** continua aceitando URLs `.zip` (`exports_canonical.zip`).
- **Configuração legada salva anteriormente com `.zip` no Horizon v2**: Caso o curador já tivesse salvo um caminho `.zip` (ex.: `data/exports/exports_canonical.zip`) para o Horizon v2 antes desta versão, a interface e o backend devem orientar/ajustar para o caminho padrão `data/curation/horizon_curations.json` em vez de tentar enviar JSON em um caminho `.zip`.
- **Números legítimos em `reason` (evitar falsos positivos de CPF/telefone)**: Referências institucionais legítimas como anos (`2024`), números de portaria curtos (`portaria nº 123/2024`) ou IDs Lattes de 16 dígitos (`0059221043399777` em `horizon_id`) NÃO devem ser bloqueados como CPF (11 dígitos) ou telefone.
- **Formato de cada operação no JSON exportado**: Operações `set_field` emitem `op_id`, `op`, `entity_type`, `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at`; operações `merge` emitem `op_id`, `op`, `entity_type`, `keep_horizon_id`, `merged_horizon_ids`, `reason`, `author`, `created_at` (sem campos internos de controle local como `status` ou `old_raw_value`).
- **Isolamento das demais abas**: O envio do Horizon legado (`.zip`), SRC (`.json`), Egressos e Egressos — Dados permanece 100% inalterado.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Na aba Horizon v2, o envio para o GitHub DEVE publicar exclusivamente o arquivo JSON de curadoria (caminho padrão `data/curation/horizon_curations.json`, exigindo extensão `.json` em configurações salvas; caso uma configuração legada de `horizon_v2` esteja vazia ou termine em `.zip`, o sistema DEVE assumir automaticamente `data/curation/horizon_curations.json`) em vez do arquivo `.zip` editado, mantendo o fluxo de criação de nova branch (padrão recomendado para Pull Request) ou envio em branch selecionada (SEP-038).
- **FR-002**: O conteúdo gerado para `horizon_curations.json` DEVE seguir o formato `{"format_version": 1, "operations": [...]}` contendo todas as operações acumuladas até o momento (operações `pending` e operações já enviadas anteriormente). Caso já exista um arquivo `horizon_curations.json` no caminho de destino na branch base remota, o sistema DEVE lê-lo e fazer a união sem duplicatas por `op_id` preservando operações remotas anteriores e acrescentando as operações locais, tudo ordenado em ordem crescente de `created_at` (com desempate determinístico por `op_id`).
- **FR-003**: Cada item em `operations` DEVE conter apenas os campos do contrato público do `horizon_etl`:
  - Para `set_field`: `op_id`, `op`, `entity_type`, `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at`.
  - Para `merge`: `op_id`, `op`, `entity_type`, `keep_horizon_id`, `merged_horizon_ids`, `reason`, `author`, `created_at`.
- **FR-004**: Antes de qualquer requisição de rede ao GitHub, o sistema DEVE validar todas as operações do pacote contra o contrato da spec 046 do `horizon_etl`:
  - Toda operação possui `op_id`, `reason` não vazio e `horizon_id` (ou `keep_horizon_id` + `merged_horizon_ids` não vazia e distinta em `merge`).
  - Operações `set_field` só são aceitas nos pares permitidos:
    - `person.campus`, `research_group.campus`, `initiative.campus` (com `new_value` iniciando em `campus:` e não vazio);
    - `person.name`, `organization.name` (texto não vazio);
    - `initiative.status` (`new_value` ∈ `{"Active", "Concluded", "In Progress", "Cancelled", "Unknown"}`).
  - Operações `merge` só são aceitas para `entity_type` ∈ `{"person", "organization", "research_group"}`.
- **FR-005**: Antes de qualquer requisição de rede ao GitHub, o sistema DEVE executar verificação LGPD bloqueando o envio caso detecte padrão de CPF, telefone ou e-mail em `new_value`, `old_value` ou `reason` de qualquer operação, indicando claramente a operação e o tipo de dado sensível detectado.
- **FR-006**: Ao serializar o campo `author` no arquivo público `horizon_curations.json`, caso o username local contenha `@` (formato de e-mail), o sistema DEVE sanitizá-lo para o identificador antes do `@` (evitando publicar e-mail pessoal no repositório público).
- **FR-007**: Somente após a confirmação de sucesso do commit no GitHub, o sistema DEVE atualizar no banco local o status de todas as operações que estavam `pending` e foram incluídas no envio para `sent` (mantendo inalteradas as que já tinham status `sent`, `applied` ou `conflict`). Se o envio falhar, nenhuma operação muda de status.
- **FR-008**: O sistema DEVE impedir envio vazio (quando não houver nenhuma operação `pending` para enviar) com mensagem clara ao curador.
- **FR-009**: A interface de envio do Horizon v2 (tanto no painel de sincronização quanto com acesso rápido na tela de Operações de Curadoria) DEVE refletir que o destino do upload é `data/curation/horizon_curations.json` (extensão `.json`), manter o download de `exports_canonical.zip` intacto e informar quantas operações foram enviadas no commit.
- **FR-010**: O envio dos demais programas (`horizon` legado, `src`, `egressos`, `egressos_dados`) NÃO DEVE ser alterado.

### Key Entities *(include if feature involves data)*

- **Arquivo de Curadoria (`horizon_curations.json`)**: Documento JSON versionado (`format_version: 1`) publicado em `data/curation/horizon_curations.json` no repositório `ifesserra-lab/horizon_etl`, contendo a lista cronológica completa de operações de curadoria (`set_field` e `merge`) aceitas pelo ETL.
- **Resultado de Validação Pré-Envio**: Checagem local executada antes da rede que verifica contrato da spec 046 (`entity_type`, `field`, valores permitidos) e conformidade LGPD (bloqueio de CPF, telefone e e-mail).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% dos envios bem-sucedidos da aba Horizon v2 para o GitHub publicam apenas o arquivo JSON de curadoria (`{"format_version": 1, "operations": [...]}` ordenado por `created_at`) em nova branch (ou branch escolhida) e promovem 100% das operações `pending` incluídas para `sent`.
- **SC-002**: 100% das operações fora da lista da spec 046 ou contendo CPF, telefone ou e-mail em `new_value`/`old_value`/`reason` são bloqueadas localmente antes de qualquer chamada HTTP ao GitHub (0 vazamentos de PII e 0 operações inválidas publicadas).
- **SC-003**: 100% das falhas de rede/API durante o upload mantêm intacto o status `pending` das operações locais (0 promoções indevidas em caso de erro).
- **SC-004**: O download de `exports_canonical.zip` na aba Horizon v2 e o upload de todos os demais programas (`horizon` legado, `src`, `egressos`, `egressos_dados`) permanecem 100% funcionais sem regressões.

## Assumptions

- O caminho padrão sugerido de upload para o projeto `horizon_v2` passa a ser `data/curation/horizon_curations.json` (alinhado à spec 046 do `horizon_etl`), podendo ser ajustado pelo curador para outro caminho `.json` se desejar.
- Operações com status `invalid` ou `superseded` (que serão introduzidas pelo relatório na Issue #8) ou futuras exclusões não devem travar novos envios; nesta entrega, todas as operações gravadas (`pending`, `sent`, `applied`, `conflict`) compõem o histórico cronológico exportado.
- A abertura do Pull Request no GitHub continua usando o link da nova branch/commit retornado após o envio (mesmo fluxo SEP-038 já consolidado no ResearchHub).
