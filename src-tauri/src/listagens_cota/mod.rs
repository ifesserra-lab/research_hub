//! SEP-043: Bolsistas × Cota × Sexo a partir das listagens de matrícula.
//!
//! Toda a regra de negócio vive aqui (Princípio VI); o front-end só renderiza.
//! Os dados das listagens são pessoais e sensíveis: nada daqui sai da máquina.

pub mod agregacao;
pub mod bolsistas;
pub mod cruzamento;
#[doc(hidden)]
pub mod fixtures;
pub mod importacao;
pub mod normalizacao;
pub mod regras;
pub mod revisao;
pub mod supressao;
pub mod xlsx;

pub use importacao::{importar, ListagensImportSummary, Progresso};
pub use revisao::{listar_revisao, RevisaoItem};

/// Estado da importação para a tela (`listagens_cota_status`, data-model §3.1).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ListagensStatusView {
    pub carregado: bool,
    pub importado_em: Option<String>,
    pub arquivos: Vec<importacao::ArquivoResumo>,
    pub total_matriculas: usize,
    pub total_pessoas: usize,
    pub periodos: Vec<String>,
    pub pasta_sugerida: String,
    pub pasta_sugerida_existe: bool,
    pub horizon_v2_carregado: bool,
    pub limiar_padrao: u32,
}

/// `pasta_candidatas` é injetada para o teste; o comando passa
/// `<cwd>/dados-locais/listagens` e `<home>/dados-locais/listagens` (R15).
pub fn status(
    conn: &rusqlite::Connection,
    pasta_candidatas: &[std::path::PathBuf],
) -> Result<ListagensStatusView, crate::error::AppError> {
    let mut st = conn.prepare(
        "SELECT nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, linhas_rejeitadas, \
         avisos_json, importado_em FROM lc_arquivos ORDER BY ano, semestre",
    )?;
    let linhas = st.query_map([], |r| {
        let avisos_json: String = r.get(6)?;
        Ok((
            importacao::ArquivoResumo {
                nome_arquivo: r.get(0)?,
                periodo: format!("{}/{}", r.get::<_, i64>(1)?, r.get::<_, i64>(2)?),
                linhas_lidas: r.get::<_, i64>(3)? as usize,
                linhas_validas: r.get::<_, i64>(4)? as usize,
                linhas_rejeitadas: r.get::<_, i64>(5)? as usize,
                avisos: serde_json::from_str(&avisos_json).unwrap_or_default(),
            },
            r.get::<_, String>(7)?,
        ))
    })?;
    let mut arquivos = Vec::new();
    let mut importado_em: Option<String> = None;
    for l in linhas {
        let (a, quando) = l?;
        if importado_em.as_ref().map_or(true, |m| quando > *m) {
            importado_em = Some(quando);
        }
        arquivos.push(a);
    }
    let conta = |tabela: &str| -> Result<usize, crate::error::AppError> {
        Ok(
            conn.query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |r| {
                r.get::<_, i64>(0)
            })? as usize,
        )
    };
    let sugerida = pasta_candidatas.iter().find(|p| p.is_dir());
    Ok(ListagensStatusView {
        carregado: !arquivos.is_empty(),
        importado_em,
        periodos: arquivos.iter().map(|a| a.periodo.clone()).collect(),
        arquivos,
        total_matriculas: conta("lc_matriculas")?,
        total_pessoas: conta("lc_pessoas")?,
        pasta_sugerida: sugerida
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        pasta_sugerida_existe: sugerida.is_some(),
        horizon_v2_carregado: ha_bolsas_no_horizon_v2(conn)?,
        limiar_padrao: LIMIAR_PADRAO,
    })
}

/// Há alguma orientação com bolsa (`fellowship` objeto) em `hv2_advisorships`?
fn ha_bolsas_no_horizon_v2(conn: &rusqlite::Connection) -> Result<bool, crate::error::AppError> {
    let mut st =
        conn.prepare("SELECT advisorships FROM hv2_advisorships WHERE advisorships IS NOT NULL")?;
    let textos = st.query_map([], |r| r.get::<_, String>(0))?;
    for t in textos {
        let Ok(serde_json::Value::Array(itens)) = serde_json::from_str::<serde_json::Value>(&t?)
        else {
            continue;
        };
        if itens
            .iter()
            .any(|i| i.get("fellowship").is_some_and(|f| f.is_object()))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Instante atual em UTC no formato `AAAA-MM-DDThh:mm:ssZ`.
pub fn agora_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    iso_utc(secs)
}

fn iso_utc(secs: i64) -> String {
    let dias = secs.div_euclid(86_400);
    let resto = secs.rem_euclid(86_400);
    // civil_from_days (Howard Hinnant)
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        resto / 3600,
        resto % 3600 / 60,
        resto % 60
    )
}

/// Resultado de "Limpar dados importados" (`listagens_cota_clear`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ListagensClearSummary {
    pub arquivos_removidos: usize,
    pub matriculas_removidas: usize,
    pub pessoas_removidas: usize,
}

/// Apaga as 4 tabelas `lc_*` numa transação, com `secure_delete`, e compacta
/// o banco (`VACUUM` + checkpoint do WAL) para que nenhum byte antigo sobre
/// no arquivo (FR-025, R14). Idempotente.
pub fn limpar(
    conn: &rusqlite::Connection,
) -> Result<ListagensClearSummary, crate::error::AppError> {
    use crate::error::AppError;
    // Antes do DELETE: o apagamento seguro zera as páginas liberadas.
    conn.pragma_update(None, "secure_delete", "ON")?;
    let contar = |t: &str| -> Result<usize, AppError> {
        Ok(
            conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| {
                r.get::<_, i64>(0)
            })? as usize,
        )
    };
    let resumo = ListagensClearSummary {
        arquivos_removidos: contar("lc_arquivos")?,
        matriculas_removidas: contar("lc_matriculas")?,
        pessoas_removidas: contar("lc_pessoas")?,
    };
    let tx = conn.unchecked_transaction()?;
    for tabela in crate::registry::listagens_cota_tables() {
        tx.execute(&format!("DELETE FROM {tabela}"), [])?;
    }
    tx.commit()?;
    // Reescreve o arquivo sem as páginas antigas e esvazia o WAL.
    conn.execute_batch("VACUUM")?;
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(resumo)
}

/// Limiar mínimo de supressão de células pequenas (R11).
pub const LIMIAR_PADRAO: u32 = 5;

/// O limiar efetivo nunca fica abaixo de 5, mesmo que o pedido seja menor.
pub fn limiar_efetivo(pedido: Option<u32>) -> u32 {
    pedido.unwrap_or(LIMIAR_PADRAO).max(LIMIAR_PADRAO)
}

/// Data civil (sem horário); a ordem derivada é a cronológica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Data {
    pub ano: i32,
    pub mes: u8,
    pub dia: u8,
}

impl Data {
    /// Data civil válida (considera anos bissextos) ou `None`.
    pub fn novo(ano: i32, mes: u8, dia: u8) -> Option<Data> {
        let bissexto = (ano % 4 == 0 && ano % 100 != 0) || ano % 400 == 0;
        let max = match mes {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if bissexto => 29,
            2 => 28,
            _ => return None,
        };
        (dia >= 1 && dia <= max).then_some(Data { ano, mes, dia })
    }

    /// Data de hoje em UTC (sem crate de fuso; diferença de até 1 dia é
    /// irrelevante para a granularidade semestral).
    pub fn hoje() -> Data {
        Data::from_iso_prefix(&agora_iso()).expect("agora_iso sempre válido")
    }

    /// Lê o prefixo `AAAA-MM-DD` de textos como `2024-03-01 00:00:00.000000`.
    /// Texto inválido (incluindo datas impossíveis) vira `None`.
    pub fn from_iso_prefix(texto: &str) -> Option<Data> {
        let b = texto.as_bytes();
        if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let ano: i32 = texto.get(0..4)?.parse().ok()?;
        let mes: u8 = texto.get(5..7)?.parse().ok()?;
        let dia: u8 = texto.get(8..10)?.parse().ok()?;
        if !b[0..4].iter().all(u8::is_ascii_digit) {
            return None;
        }
        Data::novo(ano, mes, dia)
    }
}

/// Semestre letivo. `ordem()` = `ano*2 + (semestre-1)` (research R8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Periodo {
    pub ano: i32,
    pub semestre: u8,
}

impl Periodo {
    pub fn novo(ano: i32, semestre: u8) -> Result<Periodo, crate::error::AppError> {
        if !(1..=2).contains(&semestre) {
            return Err(crate::error::AppError::Validation(format!(
                "semestre inválido: {semestre} (esperado 1 ou 2)"
            )));
        }
        Ok(Periodo { ano, semestre })
    }

    pub fn ordem(self) -> i32 {
        self.ano * 2 + (self.semestre as i32 - 1)
    }

    pub fn from_ordem(ordem: i32) -> Periodo {
        Periodo {
            ano: ordem.div_euclid(2),
            semestre: ordem.rem_euclid(2) as u8 + 1,
        }
    }

    /// 01/01 (semestre 1) ou 01/08 (semestre 2).
    pub fn inicio(self) -> Data {
        if self.semestre == 1 {
            Data {
                ano: self.ano,
                mes: 1,
                dia: 1,
            }
        } else {
            Data {
                ano: self.ano,
                mes: 8,
                dia: 1,
            }
        }
    }

    /// 31/07 (semestre 1) ou 31/12 (semestre 2).
    pub fn fim(self) -> Data {
        if self.semestre == 1 {
            Data {
                ano: self.ano,
                mes: 7,
                dia: 31,
            }
        } else {
            Data {
                ano: self.ano,
                mes: 12,
                dia: 31,
            }
        }
    }

    /// `"2024/1"`.
    pub fn rotulo(self) -> String {
        format!("{}/{}", self.ano, self.semestre)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes-sentinela semeados em colunas sensíveis; nada pode sobrar em disco.
    const SENTINELA_NOME: &str = "SENTINELA_LC_NOME_9Q7Z";
    const SENTINELA_COTA: &str = "SENTINELA_LC_COTA_4K2X";

    fn bytes_em_disco(dir: &std::path::Path) -> Vec<u8> {
        let mut todos = Vec::new();
        for nome in ["hub.db", "hub.db-wal"] {
            if let Ok(b) = std::fs::read(dir.join(nome)) {
                todos.extend(b);
            }
        }
        todos
    }

    fn contem(bytes: &[u8], agulha: &str) -> bool {
        bytes
            .windows(agulha.len())
            .any(|janela| janela == agulha.as_bytes())
    }

    fn semear(conn: &rusqlite::Connection) {
        conn.execute(
            "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
             linhas_rejeitadas, avisos_json, importado_em) VALUES ('listagem_2024_1.xlsx', 2024, 1, 2, 2, 0, '[]', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        for i in 1..=2i64 {
            conn.execute(
                "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                rusqlite::params![i, format!("P{i:06}"), format!("{SENTINELA_NOME}_{i}")],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                 forma_ingresso, cota, periodo_mais_recente) VALUES (?1, ?2, 'C', 'S', 'F', 'F', ?3, 4048)",
                rusqlite::params![format!("M{i}"), i, format!("{SENTINELA_COTA}_{i}")],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, 4048)",
                [format!("M{i}")],
            )
            .unwrap();
        }
    }

    #[test]
    fn limpar_apaga_tudo_e_e_idempotente() {
        let conn = crate::db::open_in_memory().unwrap();
        semear(&conn);
        let r = limpar(&conn).unwrap();
        assert_eq!(
            r,
            ListagensClearSummary {
                arquivos_removidos: 1,
                matriculas_removidas: 2,
                pessoas_removidas: 2
            }
        );
        for t in crate::registry::listagens_cota_tables() {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{t}");
        }
        assert_eq!(
            limpar(&conn).unwrap(),
            ListagensClearSummary {
                arquivos_removidos: 0,
                matriculas_removidas: 0,
                pessoas_removidas: 0
            }
        );
    }

    #[test]
    fn limpar_nao_deixa_sentinelas_no_arquivo_do_banco() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::initialize(dir.path()).unwrap();
        semear(&conn);
        // sanidade: antes de limpar os bytes estão no disco (banco ou WAL)
        assert!(contem(&bytes_em_disco(dir.path()), SENTINELA_NOME));
        assert!(contem(&bytes_em_disco(dir.path()), SENTINELA_COTA));
        limpar(&conn).unwrap();
        let depois = bytes_em_disco(dir.path());
        assert!(!contem(&depois, SENTINELA_NOME), "nome sobrou no disco");
        assert!(!contem(&depois, SENTINELA_COTA), "cota sobrou no disco");
    }

    #[test]
    fn limpar_preserva_o_resto_do_banco() {
        let conn = crate::db::open_in_memory().unwrap();
        semear(&conn);
        conn.execute(
            "INSERT INTO hv2_advisorships (name, advisorships) VALUES ('i', '[]')",
            [],
        )
        .unwrap();
        limpar(&conn).unwrap();
        let depois: i64 = conn
            .query_row("SELECT COUNT(*) FROM hv2_advisorships", [], |r| r.get(0))
            .unwrap();
        assert_eq!(depois, 1);
    }

    mod status_tests {
        use super::super::*;
        use crate::db;
        use crate::listagens_cota::fixtures::{escrever_listagem_sintetica, LinhaSintetica};

        #[test]
        fn status_vazio_e_apos_importar() {
            let conn = db::open_in_memory().unwrap();
            let s = status(&conn, &[]).unwrap();
            assert!(!s.carregado);
            assert!(s.arquivos.is_empty());
            assert_eq!((s.total_matriculas, s.total_pessoas), (0, 0));
            assert_eq!(s.pasta_sugerida, "");
            assert!(!s.pasta_sugerida_existe);
            assert!(!s.horizon_v2_carregado);
            assert_eq!(s.limiar_padrao, 5);

            let dir = tempfile::tempdir().unwrap();
            let linha = |m, n| LinhaSintetica {
                matricula: m,
                nome: n,
                curso: "C",
                situacao: "S",
                sexo: "F",
                nascimento: "01/01/2000",
                forma: "F",
                cota: None,
            };
            escrever_listagem_sintetica(
                &dir.path().join("listagem_2024_2.xlsx"),
                None,
                &[linha("1", "Ana Teste Um")],
            )
            .unwrap();
            escrever_listagem_sintetica(
                &dir.path().join("listagem_2024_1.xlsx"),
                None,
                &[linha("1", "Ana Teste Um"), linha("2", "Beto Teste Dois")],
            )
            .unwrap();
            importar(&conn, &[dir.path().to_path_buf()], |_| {}).unwrap();

            let inexistente = dir.path().join("nao_existe");
            let s = status(&conn, &[inexistente, dir.path().to_path_buf()]).unwrap();
            assert!(s.carregado);
            assert!(s.importado_em.is_some());
            assert_eq!(s.periodos, vec!["2024/1", "2024/2"]);
            assert_eq!(s.arquivos.len(), 2);
            assert_eq!(s.arquivos[0].nome_arquivo, "listagem_2024_1.xlsx");
            assert_eq!(s.total_matriculas, 2);
            assert_eq!(s.total_pessoas, 2);
            assert_eq!(s.pasta_sugerida, dir.path().to_string_lossy());
            assert!(s.pasta_sugerida_existe);
        }

        #[test]
        fn horizon_v2_carregado_so_com_bolsa() {
            let conn = db::open_in_memory().unwrap();
            let ins = |json: &str| {
                conn.execute(
                    "INSERT INTO hv2_advisorships (name, advisorships) VALUES ('i', ?1)",
                    [json],
                )
                .unwrap();
            };
            ins(r#"[{"id":1,"person_id":1,"fellowship":null}]"#);
            ins("isto nao e json");
            assert!(!status(&conn, &[]).unwrap().horizon_v2_carregado);
            ins(r#"[{"id":2,"person_id":2,"fellowship":{"name":"Bolsa Teste"}}]"#);
            assert!(status(&conn, &[]).unwrap().horizon_v2_carregado);
        }
    }

    #[test]
    fn iso_utc_formata() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400 + 3661), "2000-02-29T01:01:01Z");
    }

    #[test]
    fn periodo_ordem_inicio_fim_rotulo() {
        let p = Periodo::novo(2024, 1).unwrap();
        assert_eq!(p.ordem(), 4048);
        assert_eq!(Periodo::novo(2024, 2).unwrap().ordem(), 4049);
        assert_eq!(
            Periodo::from_ordem(4049),
            Periodo {
                ano: 2024,
                semestre: 2
            }
        );
        assert_eq!(Periodo::from_ordem(p.ordem()), p);
        assert_eq!(
            p.inicio(),
            Data {
                ano: 2024,
                mes: 1,
                dia: 1
            }
        );
        assert_eq!(
            p.fim(),
            Data {
                ano: 2024,
                mes: 7,
                dia: 31
            }
        );
        let q = Periodo::novo(2024, 2).unwrap();
        assert_eq!(
            q.inicio(),
            Data {
                ano: 2024,
                mes: 8,
                dia: 1
            }
        );
        assert_eq!(
            q.fim(),
            Data {
                ano: 2024,
                mes: 12,
                dia: 31
            }
        );
        assert_eq!(p.rotulo(), "2024/1");
        assert!(p < q);
    }

    #[test]
    fn periodo_semestre_invalido_e_erro() {
        assert!(Periodo::novo(2024, 0).is_err());
        assert!(Periodo::novo(2024, 3).is_err());
    }

    #[test]
    fn data_from_iso_prefix() {
        let d = Data::from_iso_prefix("2024-03-01 00:00:00.000000").unwrap();
        assert_eq!(
            d,
            Data {
                ano: 2024,
                mes: 3,
                dia: 1
            }
        );
        assert_eq!(
            Data::from_iso_prefix("2024-12-31"),
            Some(Data {
                ano: 2024,
                mes: 12,
                dia: 31
            })
        );
        assert!(Data::from_iso_prefix("2024-02-30").is_none());
        assert!(Data::from_iso_prefix("2024-13-01").is_none());
        assert!(Data::from_iso_prefix("lixo").is_none());
        assert!(Data::from_iso_prefix("").is_none());
        assert!(Data::from_iso_prefix("24-03-01").is_none());
        assert!(
            Data {
                ano: 2024,
                mes: 3,
                dia: 1
            } < Data {
                ano: 2024,
                mes: 3,
                dia: 2
            }
        );
        assert!(
            Data {
                ano: 2023,
                mes: 12,
                dia: 31
            } < Data {
                ano: 2024,
                mes: 1,
                dia: 1
            }
        );
    }

    #[test]
    fn limiar_nunca_abaixo_de_5() {
        assert_eq!(limiar_efetivo(None), 5);
        assert_eq!(limiar_efetivo(Some(0)), 5);
        assert_eq!(limiar_efetivo(Some(3)), 5);
        assert_eq!(limiar_efetivo(Some(5)), 5);
        assert_eq!(limiar_efetivo(Some(8)), 8);
    }
}
