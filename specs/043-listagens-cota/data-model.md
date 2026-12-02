# Data Model: Bolsistas × Cota × Sexo (`043-listagens-cota`)

**Feature**: `043-listagens-cota`  
**Date**: 2026-12-02  
**Related Spec**: [spec.md](./spec.md) · **Decisões**: [research.md](./research.md)

## 1. Esquema SQLite (`src-tauri/migrations/009_listagens_cota.sql`)

4 tabelas novas, isoladas, prefixo `lc_` ("listagens × cota"), totalizando **44 tabelas** no banco. Nenhuma coluna guarda data de nascimento (nem hash), nome bruto da listagem ou resultado do cruzamento.

```sql
-- SEP-043: listagens de matrícula (dados pessoais sensíveis — LGPD).
-- Nunca exportadas (registry: exported = false), nunca no contexto de IA,
-- removidas das cópias de snapshot. Sem data de nascimento.

CREATE TABLE IF NOT EXISTS lc_arquivos (
    id                INTEGER PRIMARY KEY,
    nome_arquivo      TEXT    NOT NULL UNIQUE,          -- ex.: listagem_2024_1.xlsx (sem caminho)
    ano               INTEGER NOT NULL,
    semestre          INTEGER NOT NULL CHECK (semestre IN (1, 2)),
    linhas_lidas      INTEGER NOT NULL,
    linhas_validas    INTEGER NOT NULL,
    linhas_rejeitadas INTEGER NOT NULL,
    avisos_json       TEXT    NOT NULL DEFAULT '[]',    -- mensagens sem valores pessoais
    importado_em      TEXT    NOT NULL,
    UNIQUE (ano, semestre)
);

CREATE TABLE IF NOT EXISTS lc_pessoas (
    id               INTEGER PRIMARY KEY,
    chave            TEXT    NOT NULL UNIQUE,           -- 'P000001'…, estável para a mesma entrada
    nome_normalizado TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_lc_pessoas_nome ON lc_pessoas (nome_normalizado);

CREATE TABLE IF NOT EXISTS lc_matriculas (
    matricula            TEXT    PRIMARY KEY,
    pessoa_id            INTEGER NOT NULL REFERENCES lc_pessoas (id) ON DELETE CASCADE,
    curso                TEXT    NOT NULL,
    situacao             TEXT    NOT NULL,
    sexo                 TEXT    NOT NULL CHECK (sexo IN ('F', 'M', 'N')),
    forma_ingresso       TEXT    NOT NULL,              -- rótulo bruto (nunca exibido como tal)
    cota                 TEXT,                          -- rótulo bruto; NULL = em branco
    periodo_mais_recente INTEGER NOT NULL               -- ano*2 + (semestre-1)
);
CREATE INDEX IF NOT EXISTS idx_lc_matriculas_pessoa ON lc_matriculas (pessoa_id);

CREATE TABLE IF NOT EXISTS lc_matricula_periodos (
    matricula TEXT    NOT NULL REFERENCES lc_matriculas (matricula) ON DELETE CASCADE,
    periodo   INTEGER NOT NULL,                         -- ano*2 + (semestre-1)
    PRIMARY KEY (matricula, periodo)
) WITHOUT ROWID;
```

- Registro em `db.rs::MIGRATIONS` como 9ª entrada (`009_listagens_cota.sql`, `user_version` 9); teste de schema passa de 40 para 44 tabelas e verifica que nenhuma coluna `lc_*` se chama `nascimento`/`birth*`/`data_nasc*`.
- Metadados em `registry.rs`:

```rust
/// SEP-043: dados sensíveis das listagens de matrícula. Seção própria —
/// nenhum `by_*_route` a resolve e nada aqui é exportado.
pub const LISTAGENS_COTA_ENTITIES: &[EntityDef] = &[ /* lc_arquivos, lc_pessoas,
    lc_matriculas, lc_matricula_periodos — todos com exported: false */ ];
pub fn listagens_cota_tables() -> impl Iterator<Item = &'static str>; // usado por limpar e pela higienização de snapshots
```

## 2. Estruturas de domínio (`src-tauri/src/listagens_cota/`)

### 2.1 Somente em memória (importação)

| Estrutura | Campos | Observação |
|-----------|--------|------------|
| `LinhaBruta` | `arquivo`, `linha`, `periodo`, `matricula`, `nome`, `curso`, `situacao`, `sexo`, `nascimento: (u16,u8,u8)`, `forma`, `cota: Option<String>` | Descartada ao fim do parse; **nascimento nunca sai daqui** |
| `MatriculaConsolidada` | campos da linha do período mais recente + `periodos: BTreeSet<i32>` | FR-005 |
| `GrupoPessoa` | `nome_normalizado`, `nascimento`, `matriculas` | Chave de agrupamento descartada após atribuir `chave` |

### 2.2 Período

`Periodo { ano: i32, semestre: u8 }`, `ordem() = ano*2 + (semestre-1)`, `inicio()` = 01/01 ou 01/08, `fim()` = 31/07 ou 31/12 (research R8).

### 2.3 Bolsista (lido de `hv2_advisorships`, não persistido)

| Estrutura | Campos |
|-----------|--------|
| `Bolsa` | `advisorship_id: i64`, `programa: String` (`fellowship.name`), `patrocinador: String` (`sponsor_name`), `valor: f64`, `inicio: Option<Data>`, `fim: Option<Data>`, `status: String` |
| `Bolsista` | `person_id: i64`, `nome_exibicao: String` (primeiro `person_name` em ordem de id), `nomes_normalizados: BTreeSet<String>`, `bolsas: Vec<Bolsa>`, `tipo: TipoBolsa` |
| `TipoBolsa` | `Remunerada` ⇔ ∃ bolsa `valor > 0` ∧ patrocinador ≠ `voluntario`; senão `Voluntaria` |
| `FiltroTipoBolsa` | `Todas` (padrão) · `Remunerada` · `Voluntaria` — valores IPC `"todas"`, `"remunerada"`, `"voluntaria"` |

### 2.4 Regras (`regras.rs`)

| Tipo | Variantes | Regra |
|------|-----------|-------|
| `ClasseCota` | `Cotista`, `NaoCotista`, `NaoInformado` | research R5 |
| `ClasseForma` | `Ampla`, `AcaoAfirmativa`, `Neutra` | research R6 |
| `Macrocategoria` | `PcD`, `Ppi`, `EscolaPublicaRenda`, `EscolaPublica`, `Outras` | research R7 (só para `Cotista`) |
| `Sexo` | `F`, `M`, `N` | research R2 |
| `FormaCanonica` | `chave`, `rotulo_exibicao` | research R6 |
| `divergencia(cota, forma) -> bool` | — | research R5 |

### 2.5 Cruzamento (`cruzamento.rs`, recalculado por consulta)

```text
SituacaoVinculo
├── Vinculado { pessoa_id, matricula_considerada, criterio: Contemporanea | MaisRecente }
├── Ambiguo { candidatos: Vec<pessoa_id> }            -- 2+ pessoas
├── BolsaAnterior                                      -- 0 candidatas e todas as bolsas terminaram antes do 1º período
└── SemCorrespondencia { possivel_variacao: usize }   -- 0 candidatas nos demais casos; nº de pessoas com mesmo 1º e último token
```

Transições: não há estado persistido; a situação é função pura de (`bolsistas`, `pessoas lc_*`, `primeiro_periodo`, `hoje`). Toda pessoa do recorte cai em exatamente uma situação (FR-011), logo `vinculados + ambíguos + bolsa anterior + sem correspondência = total do recorte` (SC-005).

### 2.6 Bolsista vinculado classificado

`Classificado { person_id, tipo, classe: ClasseCota, macro: Option<Macrocategoria>, forma: FormaCanonica, sexo: Sexo, divergente: bool }` — entrada única da agregação. Não sai do núcleo.

### 2.7 Agregação e supressão (`agregacao.rs`, `supressao.rs`)

| Estrutura | Campos | Observação |
|-----------|--------|------------|
| `CelulaId` | `recorte`, `tabela` (`T1`/`T2`/`T3`/`D`), `linha`, `coluna` | Ordem canônica = ordem de derivação dos campos |
| `EstadoCelula` | `Publicada`, `Primaria`, `Complementar`, `Fixa` | `Fixa` = total geral de T1 (vinculados) |
| `Equacao` | `total: CelulaId`, `partes: Vec<CelulaId>` | Linhas, colunas, T2→T1, T3→T1 e `todas = remunerada + voluntária` |
| `ResultadoSupressao` | `estado por célula`, `insuficiente por (recorte, tabela)` | Só é devolvido se a auditoria (posto + limites) passar |

Validações: `limiar ≥ 5`; células `Primaria`/`Complementar` **nunca** carregam valor na saída IPC; zeros publicados.

## 3. Estruturas expostas por IPC (serializadas, `serde`, campos em snake_case)

### 3.1 `ListagensStatusView` (`listagens_cota_status`)

```text
carregado: bool
importado_em: Option<String>
arquivos: Vec<ArquivoResumo { nome_arquivo, periodo: "2024/1", linhas_lidas, linhas_validas, linhas_rejeitadas, avisos: Vec<String> }>
total_matriculas: usize
total_pessoas: usize
periodos: Vec<String>                 -- ordenados
pasta_sugerida: String                -- "" se nenhuma existe
pasta_sugerida_existe: bool
horizon_v2_carregado: bool            -- há orientações com bolsa em hv2_advisorships
limiar_padrao: u32                    -- 5
```

### 3.2 `ListagensImportSummary` (`listagens_cota_import`)

```text
arquivos_lidos: Vec<ArquivoResumo>
arquivos_rejeitados: Vec<{ nome_arquivo, motivo }>
arquivos_ignorados: Vec<{ nome_arquivo, motivo }>    -- fora do padrão listagem_AAAA_S.xlsx
arquivos_com_aviso: usize
linhas_lidas, linhas_validas, linhas_rejeitadas: usize
rejeicoes_por_motivo: Vec<{ motivo, quantidade, linhas_exemplo: Vec<{ arquivo, linha }> }>  -- só números de linha
matriculas_unicas: usize
pessoas_agrupadas: usize
periodos: Vec<String>
formas_nao_catalogadas: Vec<String>                  -- rótulos categóricos (research R6)
substituiu_anterior: bool
importado_em: String
```

### 3.3 `CotaSexoView` (`listagens_cota_get_view`)

```text
filtro: "todas" | "remunerada" | "voluntaria"
limiar: u32
estado: "ok" | "sem_listagens" | "sem_bolsistas" | "dados_insuficientes"
cobertura: Cobertura {
    total_bolsistas, vinculados, ambiguos, bolsa_anterior, sem_correspondencia: usize,
    percentual_vinculado: f64,                     -- 1 casa decimal
    orientacoes_sem_person_id: usize               -- aviso (research R9)
}
divergencia: Celula
resposta_principal: TabelaAgregada               -- T1: cotista/não cotista/não informado × F/M/não informado
macrocategorias: TabelaAgregada                  -- T2: PcD/PPI/EP+renda/EP/Outras × sexo
formas_ingresso: TabelaAgregada                  -- T3: forma canônica × total
legenda: Vec<String>                             -- ex.: "< 5: menos de 5 pessoas", "x: suprimido para impedir dedução"

TabelaAgregada { titulo, colunas: Vec<String>, linhas: Vec<LinhaAgregada>, total_colunas: Vec<Celula>, total_geral: Celula, insuficiente: bool }
LinhaAgregada  { rotulo, celulas: Vec<Celula>, total: Celula }
Celula         { valor: Option<u32>, exibicao: String, estado: "publicada" | "primaria" | "complementar" | "fixa" }
               -- valor = None sempre que estado ∈ {primaria, complementar}; exibicao = "< 5" | "x" | número formatado
```

O gráfico do front-end é desenhado só a partir de `Celula.valor` publicado; células suprimidas aparecem como marcador sem barra. Nenhum campo contém matrícula, nascimento, rótulo bruto de cota ou nome.

### 3.4 `RevisaoItem` (`listagens_cota_list_review`) — somente área autenticada

```text
person_id: i64
nome_bolsista: String                         -- do Horizon v2, não da listagem
situacao: "ambiguo" | "bolsa_anterior" | "sem_correspondencia"
bolsas: Vec<{ programa, patrocinador, inicio: Option<String>, fim: Option<String>, remunerada: bool, status }>
candidatos: usize                             -- ambíguos: nº de pessoas da listagem
cursos_candidatos: Vec<String>                -- ambíguos: cursos distintos das matrículas candidatas (sem matrícula)
possivel_variacao_nome: bool                  -- sem correspondência/anterior com mesmo 1º e último token
```

### 3.5 `ListagensClearSummary` (`listagens_cota_clear`)

`{ arquivos_removidos, matriculas_removidas, pessoas_removidas: usize }`

## 4. Regras de validação (resumo rastreável)

| Regra | Origem | Onde |
|-------|--------|------|
| Nome de arquivo `listagem_AAAA_S.xlsx`; período do nome manda; título divergente rejeita | FR-002 | `importacao.rs` |
| Cabeçalho com 8 colunas localizado por varredura | FR-003 | `xlsx.rs` |
| Nascimento só em memória, sem hash | FR-004 | `importacao.rs` + teste de schema |
| Período mais recente prevalece por matrícula | FR-005 | `importacao.rs` |
| Reimportar substitui tudo; mesmas chaves para a mesma entrada | FR-006 | `importacao.rs` |
| Transação única; falha preserva base | FR-007 | `importacao.rs` |
| Agrupamento (nome normalizado, nascimento) | FR-010 | `importacao.rs` |
| Situação única por bolsista; sem palpite | FR-011/012 | `cruzamento.rs` |
| Matrícula contemporânea / mais recente | FR-013 | `cruzamento.rs` |
| Cotista / divergência / macrocategoria | FR-015/016/017 | `regras.rs` |
| Filtro remunerada/voluntária | FR-019 | `bolsistas.rs` |
| Supressão `L ≥ 5` + complementar auditada, conjunta nos 3 recortes | FR-021 | `supressao.rs` |
| Gate `egressos-dados` em todo comando | FR-022 | `commands.rs` |
| Exclusão de IA/ZIP/GitHub/snapshot | FR-024 | `registry.rs`, `import.rs` + testes |
