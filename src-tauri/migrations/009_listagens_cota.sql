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
