//! SQLite bootstrap: file location, pragmas, migrations, admin seed (SEP-016).

use crate::error::AppError;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Ordered migrations. Index + 1 is the `user_version` reached by applying it.
/// Append only — never edit a shipped entry.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_init.sql"),
    include_str!("../migrations/002_src_tables.sql"),
    include_str!("../migrations/003_egressos_tables.sql"),
    include_str!("../migrations/004_egressos_dados_tables.sql"),
    include_str!("../migrations/005_horizon_v2_tables.sql"),
    include_str!("../migrations/006_person_linkedin_url.sql"),
    include_str!("../migrations/007_custom_dashboard_charts.sql"),
    include_str!("../migrations/008_ai_chat_messages.sql"),
    include_str!("../migrations/009_listagens_cota.sql"),
    include_str!("../migrations/010_horizon_v2_horizon_id.sql"),
    include_str!("../migrations/011_horizon_curation_operations.sql"),
    include_str!("../migrations/012_project_curation_operations.sql"),
    include_str!("../migrations/013_global_pinned_charts.sql"),
];

pub const DEFAULT_ADMIN_USERNAME: &str = "admin@admin.com";
const DEFAULT_ADMIN_PASSWORD: &str = "admin123";

/// `hub.db` inside the OS app-data directory, creating it if absent (FR-001).
pub fn database_path(app_data_dir: &Path) -> Result<PathBuf, AppError> {
    std::fs::create_dir_all(app_data_dir)?;
    Ok(app_data_dir.join("hub.db"))
}

/// Open a connection with the pragmas every connection needs.
///
/// The ETL path (SEP-018/019) opens its own connection through this same
/// function, so long imports never hold the interactive lock (FR-012).
pub fn open(path: &Path) -> Result<Connection, AppError> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection, AppError> {
    let conn = Connection::open_in_memory()?;
    // WAL is meaningless in memory; the rest still applies.
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<(), AppError> {
    // WAL lets the interactive reader and the ETL writer proceed together (AD-08).
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// Migrations composed solely of idempotent `CREATE TABLE/INDEX IF NOT EXISTS`
/// statements: `(user_version, expected_tables)`.
const IDEMPOTENT_TABLE_MIGRATIONS: &[(usize, &[&str])] = &[
    (3, &["egressos_files", "egressos_rows"]),
    (4, &["egressos_dados_files", "egressos_dados_rows"]),
    (7, &["custom_dashboard_charts"]),
    (8, &["ai_chat_messages"]),
    (9, &["lc_arquivos", "lc_pessoas", "lc_matriculas", "lc_matricula_periodos"]),
    (11, &["hv2_curation_operations"]),
    (12, &["project_curation_operations"]),
    (13, &["global_pinned_charts"]),
];

fn verify_and_repair_schema(conn: &Connection, current: usize) -> Result<(), AppError> {
    for &(version, expected_tables) in IDEMPOTENT_TABLE_MIGRATIONS {
        if current < version {
            continue;
        }
        let mut missing = Vec::new();
        for &table in expected_tables {
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [table],
                |r| r.get(0),
            )?;
            if !exists {
                missing.push(table);
            }
        }
        if !missing.is_empty() {
            log::warn!(
                "db::migrate: banco na versão {current} sem tabela(s) {:?} da migração {:03}; reaplicando DDL idempotente.",
                missing,
                version
            );
            conn.execute_batch(MIGRATIONS[version - 1])?;
        }
    }
    Ok(())
}

/// Apply pending migrations, tracked by `PRAGMA user_version` (FR-003).
/// Idempotent: re-running on an up-to-date database is a no-op, and any missing
/// idempotent tables for already-applied migrations are repaired automatically.
pub fn migrate(conn: &Connection) -> Result<(), AppError> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let current = usize::try_from(current)
        .map_err(|_| AppError::Migration(format!("user_version inválido: {current}")))?;

    if current > MIGRATIONS.len() {
        return Err(AppError::Migration(format!(
            "banco na versão {current}, mais nova que as {} migrações conhecidas — \
             provavelmente gravado por uma versão posterior do aplicativo",
            MIGRATIONS.len()
        )));
    }

    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        conn.execute_batch(sql)?;
        conn.pragma_update(None, "user_version", i as i64 + 1)?;
    }

    verify_and_repair_schema(conn, MIGRATIONS.len())?;
    Ok(())
}

/// Create the default admin only when none exists (FR-009).
///
/// Unified on `username` + `hashed_password`: today `orm.py` and
/// `scripts/seed.py` disagree on both column names, and the seed script cannot
/// run at all as a result (bug 10.3.4).
pub fn seed_admin(conn: &Connection) -> Result<(), AppError> {
    let existing: i64 = conn.query_row("SELECT COUNT(*) FROM admins", [], |r| r.get(0))?;
    if existing > 0 {
        return Ok(());
    }
    let hash = bcrypt::hash(DEFAULT_ADMIN_PASSWORD, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(format!("falha ao gerar hash: {e}")))?;
    conn.execute(
        "INSERT INTO admins (username, hashed_password) VALUES (?1, ?2)",
        (DEFAULT_ADMIN_USERNAME, hash),
    )?;
    Ok(())
}

/// Open, migrate and seed in one step. Called from Tauri's `setup`.
pub fn initialize(app_data_dir: &Path) -> Result<Connection, AppError> {
    let conn = open(&database_path(app_data_dir)?)?;
    migrate(&conn)?;
    seed_admin(&conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    fn table_columns(conn: &Connection, table: &str) -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .expect("table_info");
        let cols = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .expect("query")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        cols
    }

    /// SC-001: the schema is verified by querying it, not by reading the file.
    /// SEP-033: +3 tabelas do domínio SRC (src_meta, src_acoes, src_participacoes).
    /// SEP-035: +2 tabelas do domínio Egressos (egressos_files, egressos_rows).
    /// SEP-037: +2 tabelas do domínio Egressos-Dados (egressos_dados_files, egressos_dados_rows).
    /// SEP-042: +1 tabela ai_chat_messages.
    /// SEP-043: +4 tabelas lc_* das listagens de matrícula (44 tabelas no total).
    #[test]
    fn migration_creates_nineteen_tables() {
        let conn = open_in_memory().unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' \
                 AND name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            count, 47,
            "esperado 47 tabelas (15 exportadas Legacy + admins + 3 SRC + 2 Egressos + 2 Egressos-Dados + 15 Horizon v2 + 1 custom_dashboard_charts + 1 ai_chat_messages + 4 listagens-cota + 1 hv2_curation_operations + 1 project_curation_operations + 1 global_pinned_charts)"
        );
    }

    /// SEP-043 T002: esquema das listagens; nenhuma coluna de nascimento (FR-004).
    #[test]
    fn listagens_cota_schema_has_no_birth_columns() {
        let conn = open_in_memory().unwrap();
        let uv: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(uv >= 9);
        for t in ["lc_arquivos", "lc_pessoas", "lc_matriculas", "lc_matricula_periodos"] {
            let cols = table_columns(&conn, t);
            assert!(!cols.is_empty(), "tabela ausente: {t}");
            for c in &cols {
                let c = c.to_lowercase();
                assert!(
                    !c.contains("nascimento") && !c.contains("birth") && !c.contains("data_nasc"),
                    "{t}.{c} guarda nascimento"
                );
            }
        }
        let ddl: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name='lc_arquivos'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(ddl.contains("UNIQUE (ano, semestre)"));
        assert!(ddl.contains("CHECK (semestre IN (1, 2))"));
        conn.execute(
            "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (1,'P000001','ana teste')",
            [],
        )
        .unwrap();
        let ins = |sexo: &str, m: &str| {
            conn.execute(
                "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                 forma_ingresso, cota, periodo_mais_recente) VALUES (?1,1,'c','s',?2,'f',NULL,1)",
                rusqlite::params![m, sexo],
            )
        };
        assert!(ins("F", "m1").is_ok());
        assert!(ins("M", "m2").is_ok());
        assert!(ins("N", "m3").is_ok());
        assert!(ins("X", "m4").is_err());
    }

    #[test]
    fn migration_creates_custom_dashboard_charts_table() {
        let conn = open_in_memory().unwrap();
        let cols = table_columns(&conn, "custom_dashboard_charts");
        for col in [
            "id",
            "scope",
            "entity",
            "title",
            "group_by",
            "metric",
            "metric_field",
            "kind",
            "filter_logic",
            "filters_json",
            "created_at",
        ] {
            assert!(
                cols.iter().any(|c| c == col),
                "custom_dashboard_charts: coluna '{col}' ausente"
            );
        }
    }

    #[test]
    fn horizon_v2_registry_and_schema_agree() {
        let conn = open_in_memory().unwrap();
        for def in registry::HORIZON_V2_ENTITIES {
            let actual = table_columns(&conn, def.table);
            assert!(!actual.is_empty(), "tabela ausente: {}", def.table);

            for declared in def.columns {
                assert!(
                    actual.iter().any(|c| c == declared),
                    "{}: registry declara '{}', ausente no schema",
                    def.table,
                    declared
                );
            }
            for existing in &actual {
                assert!(
                    def.has_column(existing),
                    "{}: schema tem '{}', ausente no registry",
                    def.table,
                    existing
                );
            }
        }
        assert_eq!(table_columns(&conn, "hv2_researchers").len(), 23);
        assert!(table_columns(&conn, "hv2_researchers").iter().any(|c| c == "linkedin_url"));
        assert!(table_columns(&conn, "hv2_researchers").iter().any(|c| c == "horizon_id"));
        assert_eq!(table_columns(&conn, "hv2_students").len(), 23);
        assert!(table_columns(&conn, "hv2_students").iter().any(|c| c == "linkedin_url"));
        assert!(table_columns(&conn, "hv2_students").iter().any(|c| c == "horizon_id"));
    }

    /// SEP-037 T002: o domínio Egressos-Dados tem tabelas próprias (`egressos_dados_files` e
    /// `egressos_dados_rows`) com FK ON DELETE CASCADE, isoladas de Horizon, SRC e Egressos.
    #[test]
    fn migration_creates_egressos_dados_domain_tables() {
        let conn = open_in_memory().unwrap();

        let files = table_columns(&conn, "egressos_dados_files");
        for col in [
            "file_key",
            "kind",
            "primary_section",
            "envelope_json",
            "imported_at",
        ] {
            assert!(
                files.iter().any(|c| c == col),
                "egressos_dados_files: coluna '{col}' ausente"
            );
        }

        let rows = table_columns(&conn, "egressos_dados_rows");
        for col in [
            "id",
            "file_key",
            "section_key",
            "ord",
            "record_key",
            "search_text",
            "raw_json",
        ] {
            assert!(
                rows.iter().any(|c| c == col),
                "egressos_dados_rows: coluna '{col}' ausente"
            );
        }

        conn.execute(
            "INSERT INTO egressos_dados_files (file_key, kind, primary_section, envelope_json) \
             VALUES ('alunos', 'object_sections', 'alunos', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO egressos_dados_rows (file_key, section_key, ord, record_key, search_text, raw_json) \
             VALUES ('alunos', 'alunos', 0, 'barbosa', 'barbosa matheus', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "DELETE FROM egressos_dados_files WHERE file_key = 'alunos'",
            [],
        )
        .unwrap();
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM egressos_dados_rows", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            remaining, 0,
            "egressos_dados_rows deve sofrer cascade ao remover egressos_dados_files"
        );
    }

    /// SEP-035 T003: o domínio Egressos tem tabelas próprias (`egressos_files` e
    /// `egressos_rows`) com FK ON DELETE CASCADE, sem tocar Horizon nem SRC.
    #[test]
    fn migration_creates_egressos_domain_tables() {
        let conn = open_in_memory().unwrap();

        let files = table_columns(&conn, "egressos_files");
        for col in [
            "file_key",
            "kind",
            "primary_section",
            "envelope_json",
            "imported_at",
        ] {
            assert!(
                files.iter().any(|c| c == col),
                "egressos_files: coluna '{col}' ausente"
            );
        }

        let rows = table_columns(&conn, "egressos_rows");
        for col in [
            "id",
            "file_key",
            "section_key",
            "ord",
            "record_key",
            "search_text",
            "raw_json",
        ] {
            assert!(
                rows.iter().any(|c| c == col),
                "egressos_rows: coluna '{col}' ausente"
            );
        }

        conn.execute(
            "INSERT INTO egressos_files (file_key, kind, primary_section, envelope_json) \
             VALUES ('egressos_perfil', 'object_sections', 'egressos', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO egressos_rows (file_key, section_key, ord, record_key, search_text, raw_json) \
             VALUES ('egressos_perfil', 'egressos', 0, 'A', 'a fulano', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "DELETE FROM egressos_files WHERE file_key = 'egressos_perfil'",
            [],
        )
        .unwrap();
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM egressos_rows", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0, "egressos_rows deve sofrer cascade ao remover egressos_files");
    }

    /// SEP-033 T004: o domínio SRC tem tabelas próprias no mesmo arquivo
    /// (data-model.md), sem tocar nenhuma tabela do Horizon.
    #[test]
    fn migration_creates_src_domain_tables() {
        let conn = open_in_memory().unwrap();

        let acoes = table_columns(&conn, "src_acoes");
        for col in [
            "id", "acao_id", "raw_json", "processo", "titulo", "natureza", "tipo",
            "coordenador", "acao_vinculante", "campus", "total_participacoes",
        ] {
            assert!(acoes.iter().any(|c| c == col), "src_acoes: coluna '{col}' ausente");
        }

        let part = table_columns(&conn, "src_participacoes");
        for col in [
            "id", "acao_row_id", "ord", "tipo", "atividade_num", "atividade_id",
            "atividade", "nome", "raw_json",
        ] {
            assert!(
                part.iter().any(|c| c == col),
                "src_participacoes: coluna '{col}' ausente"
            );
        }

        let meta = table_columns(&conn, "src_meta");
        for col in ["campus", "imported_at"] {
            assert!(meta.iter().any(|c| c == col), "src_meta: coluna '{col}' ausente");
        }

        // Um único registro, campus NULL antes do primeiro import.
        let (count, campus): (i64, Option<String>) = conn
            .query_row(
                "SELECT COUNT(*), MAX(campus) FROM src_meta",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(count, 1, "src_meta deve nascer com exatamente um registro");
        assert!(campus.is_none());
    }

    /// A exclusão de ação leva as participações (FK ON DELETE CASCADE).
    #[test]
    fn src_participacoes_cascade_on_acao_delete() {
        let conn = open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO src_acoes (id, acao_id, raw_json) VALUES (1, '1001', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO src_participacoes (acao_row_id, ord, tipo, raw_json) \
             VALUES (1, 1, 'Público-alvo', '{}')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM src_acoes WHERE id = 1", []).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM src_participacoes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "participações devem sumir com a ação (cascade)");
    }

    /// FR-005 / Q5: the orphan entity must not come along.
    #[test]
    fn universities_table_was_dropped() {
        let conn = open_in_memory().unwrap();
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='universities'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(found, 0);
    }

    /// SC-002: registry and schema must agree in BOTH directions. A column added
    /// to one and forgotten in the other fails here rather than at runtime.
    #[test]
    fn registry_and_schema_agree() {
        // SEP-032: the campuses `campus` column was an upstream export bug; the
        // registry dropped it while the physical column stays dormant until the
        // next import rewrites the base. Documented exception, not drift.
        const DORMANT: &[(&str, &str)] = &[("campuses", "campus")];

        let conn = open_in_memory().unwrap();
        for def in registry::ENTITIES {
            let actual = table_columns(&conn, def.table);
            assert!(!actual.is_empty(), "tabela ausente: {}", def.table);

            for declared in def.columns {
                assert!(
                    actual.iter().any(|c| c == declared),
                    "{}: registry declara '{}', ausente no schema",
                    def.table,
                    declared
                );
            }
            for existing in &actual {
                assert!(
                    def.has_column(existing)
                        || DORMANT.contains(&(&def.table, existing.as_str())),
                    "{}: schema tem '{}', ausente no registry",
                    def.table,
                    existing
                );
            }
        }
    }

    #[test]
    fn search_column_exists_when_declared() {
        let conn = open_in_memory().unwrap();
        for def in registry::ENTITIES {
            if let Some(col) = def.search_column {
                assert!(
                    def.has_column(col),
                    "{}: coluna de busca '{}' não existe",
                    def.table,
                    col
                );
                assert!(table_columns(&conn, def.table).iter().any(|c| c == col));
            }
        }
    }

    /// FR-003: re-running migrations must be a no-op, not an error.
    #[test]
    fn migrations_are_idempotent() {
        let conn = open_in_memory().unwrap();
        let before: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        migrate(&conn).expect("segunda migração deve ser no-op");
        let after: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(before, after);
        assert_eq!(after, MIGRATIONS.len() as i64);
    }

    #[test]
    fn migration_008_creates_ai_chat_messages_table() {
        let conn = open_in_memory().unwrap();
        let cols = table_columns(&conn, "ai_chat_messages");
        assert!(cols.contains(&"id".to_string()));
        assert!(cols.contains(&"scope".to_string()));
        assert!(cols.contains(&"role".to_string()));
        assert!(cols.contains(&"content".to_string()));
        assert!(cols.contains(&"charts_json".to_string()));
        assert!(cols.contains(&"image_data_url".to_string()));
        assert!(cols.contains(&"created_at".to_string()));
    }

    /// SC-003: seeding twice leaves one admin, with the original hash.
    #[test]
    fn admin_seed_is_idempotent_and_never_overwrites() {
        let conn = open_in_memory().unwrap();
        seed_admin(&conn).unwrap();
        let first: String = conn
            .query_row("SELECT hashed_password FROM admins", [], |r| r.get(0))
            .unwrap();

        seed_admin(&conn).unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM admins", [], |r| r.get(0)).unwrap();
        let second: String = conn
            .query_row("SELECT hashed_password FROM admins", [], |r| r.get(0))
            .unwrap();

        assert_eq!(count, 1);
        assert_eq!(first, second, "o hash existente não pode ser regravado");
    }

    #[test]
    fn seeded_admin_password_verifies() {
        let conn = open_in_memory().unwrap();
        seed_admin(&conn).unwrap();
        let hash: String = conn
            .query_row("SELECT hashed_password FROM admins", [], |r| r.get(0))
            .unwrap();
        assert!(bcrypt::verify(DEFAULT_ADMIN_PASSWORD, &hash).unwrap());
        assert!(!bcrypt::verify("senha errada", &hash).unwrap());
    }

    /// FR-004: explicit ids from the parquet import must be honored (risk 10.4).
    #[test]
    fn explicit_id_is_preserved_on_insert() {
        let conn = open_in_memory().unwrap();
        conn.execute("INSERT INTO campuses (id, name) VALUES (4242, 'Serra')", [])
            .unwrap();
        let name: String = conn
            .query_row("SELECT name FROM campuses WHERE id = 4242", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Serra");
    }

    /// FR-007 / SC-004.
    #[test]
    fn routes_resolve_and_unknown_route_is_typed() {
        assert_eq!(registry::by_route("groups").unwrap().table, "research_groups");
        for def in registry::ENTITIES {
            assert_eq!(registry::by_route(def.route).unwrap().table, def.table);
        }
        assert!(matches!(
            registry::by_route("../../etc/passwd"),
            Err(AppError::UnknownEntity(_))
        ));
    }

    /// FR-008: JSON relationship columns order by link count, not by text.
    #[test]
    fn json_columns_sort_by_length() {
        use registry::EntityDef;
        assert_eq!(EntityDef::sort_expr("research_groups"), "length(research_groups)");
        assert_eq!(EntityDef::sort_expr("name"), "name");
    }

    #[test]
    fn exported_entities_exclude_admins() {
        let exported: Vec<&str> = registry::exported().map(|e| e.route).collect();
        assert_eq!(exported.len(), 15);
        assert!(!exported.contains(&"admins"));
    }

    /// SEP-044 T002: migração 010 adiciona `horizon_id TEXT` e índice em todas
    /// as 15 tabelas `hv2_*`, mantendo tabelas legadas sem `horizon_id`.
    #[test]
    fn migration_010_adds_horizon_id_column_and_index_to_all_hv2_tables() {
        let conn = open_in_memory().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(version >= 10, "user_version esperado >= 10, obtido {version}");

        for def in registry::HORIZON_V2_ENTITIES {
            let cols = table_columns(&conn, def.table);
            assert!(
                cols.iter().any(|c| c == "horizon_id"),
                "{}: coluna horizon_id ausente",
                def.table
            );
            let idx_name = format!("idx_{}_horizon_id", def.table);
            let idx_exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    [&idx_name],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(idx_exists, 1, "{}: índice {idx_name} ausente", def.table);
        }

        // Tabelas legadas não devem ser alteradas pela migração 010.
        for legacy in registry::ENTITIES {
            let cols = table_columns(&conn, legacy.table);
            assert!(
                !cols.iter().any(|c| c == "horizon_id"),
                "tabela legada {} não deveria receber horizon_id",
                legacy.table
            );
        }
    }

    /// SEP-044 T002: migração 010 atualiza automaticamente bancos existentes na versão 9
    /// sem perder os registros já carregados.
    #[test]
    fn migration_010_upgrades_existing_v9_database_without_data_loss() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        for (i, sql) in MIGRATIONS.iter().take(9).enumerate() {
            conn.execute_batch(sql).unwrap();
            conn.pragma_update(None, "user_version", i as i64 + 1).unwrap();
        }
        conn.execute(
            "INSERT INTO hv2_campuses (id, name) VALUES (7, 'Campus Serra')",
            [],
        )
        .unwrap();

        migrate(&conn).unwrap();

        let (name, hid): (String, Option<String>) = conn
            .query_row(
                "SELECT name, horizon_id FROM hv2_campuses WHERE id = 7",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(name, "Campus Serra");
        assert_eq!(hid, None);
    }

    /// SEP-045 T002: migração 011 cria `hv2_curation_operations`, índices e constraints CHECK
    /// em `op` e `status`, atualizando bancos da versão 10 sem perda de dados.
    #[test]
    fn migration_011_creates_hv2_curation_operations_with_constraints_and_indexes() {
        let conn = open_in_memory().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(version >= 11, "user_version esperado >= 11, obtido {version}");

        let cols = table_columns(&conn, "hv2_curation_operations");
        for expected in [
            "op_id",
            "op",
            "entity_type",
            "horizon_id",
            "target_route",
            "field",
            "old_value",
            "new_value",
            "old_raw_value",
            "merged_horizon_ids_json",
            "reason",
            "author",
            "created_at",
            "status",
            "updated_at",
        ] {
            assert!(
                cols.iter().any(|c| c == expected),
                "hv2_curation_operations: coluna '{expected}' ausente"
            );
        }

        for idx in [
            "idx_hv2_curation_ops_status",
            "idx_hv2_curation_ops_entity_hid",
            "idx_hv2_curation_ops_created_at",
        ] {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    [idx],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exists, 1, "índice {idx} ausente");
        }

        // CHECK constraints em `op` e `status`
        assert!(conn
            .execute(
                "INSERT INTO hv2_curation_operations \
                 (op_id, op, entity_type, horizon_id, target_route, field, reason, author, created_at, status, updated_at) \
                 VALUES ('op-bad', 'delete_all', 'person', 'person:1', 'researchers', 'name', 'motivo', 'admin', '2026-12-09T00:00:00Z', 'pending', '2026-12-09T00:00:00Z')",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "INSERT INTO hv2_curation_operations \
                 (op_id, op, entity_type, horizon_id, target_route, field, reason, author, created_at, status, updated_at) \
                 VALUES ('op-bad-status', 'set_field', 'person', 'person:1', 'researchers', 'name', 'motivo', 'admin', '2026-12-09T00:00:00Z', 'unknown', '2026-12-09T00:00:00Z')",
                [],
            )
            .is_err());
    }

    #[test]
    fn initialize_repairs_missing_idempotent_tables_while_preserving_existing_data() {
        let dir = tempfile::tempdir().unwrap();
        let conn = initialize(dir.path()).unwrap();
        conn.execute("INSERT INTO campuses (id, name) VALUES (1, 'Serra')", [])
            .unwrap();
        conn.execute_batch(
            "DROP TABLE lc_matricula_periodos;
             DROP TABLE lc_matriculas;
             DROP TABLE lc_pessoas;
             DROP TABLE lc_arquivos;
             DROP TABLE hv2_curation_operations;",
        )
        .unwrap();
        drop(conn);

        // Reabrir o banco em user_version=11 sem tabelas lc_* / curadoria deve recriá-las
        let repaired = initialize(dir.path()).unwrap();
        for table in [
            "lc_arquivos",
            "lc_pessoas",
            "lc_matriculas",
            "lc_matricula_periodos",
            "hv2_curation_operations",
        ] {
            let exists: bool = repaired
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(exists, "tabela '{table}' deveria ter sido recriada em initialize()");
        }
        let campus_name: String = repaired
            .query_row("SELECT name FROM campuses WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(campus_name, "Serra");
        let admins: i64 = repaired
            .query_row("SELECT COUNT(*) FROM admins", [], |r| r.get(0))
            .unwrap();
        assert_eq!(admins, 1);
        drop(repaired);

        // Terceira abertura é idempotente e preserva tudo
        let third = initialize(dir.path()).unwrap();
        let campus_name_after: String = third
            .query_row("SELECT name FROM campuses WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(campus_name_after, "Serra");
    }

    #[test]
    fn migration_013_creates_global_pinned_charts_table() {
        let conn = open_in_memory().unwrap();
        let user_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(user_version, 13);
        let cols = table_columns(&conn, "global_pinned_charts");
        for expected in [
            "id",
            "title",
            "subtitle",
            "kind",
            "source_scopes",
            "cross_dimension",
            "chart_json",
            "image_data_url",
            "created_at",
        ] {
            assert!(
                cols.contains(&expected.to_string()),
                "coluna '{expected}' ausente em global_pinned_charts"
            );
        }
        let idx_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_global_pinned_charts_created'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(idx_count, 1);
    }
}
