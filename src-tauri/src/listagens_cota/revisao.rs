//! SEP-043: revisão nominal de bolsistas sem vínculo (US5, data-model §3.4).
//!
//! Só devolve nomes de bolsistas (vindos do Horizon v2), nunca matrícula,
//! nascimento, cota nem nome de pessoa da listagem. Uso restrito à área
//! autenticada (FR-023).

use super::bolsistas::{bolsistas_do_banco, Bolsa, FiltroTipoBolsa};
use super::cruzamento::{carregar_indice, cruzar, possivel_variacao, SituacaoVinculo};
use super::normalizacao::nome_normalizado;
use super::{Data, Periodo};
use crate::error::AppError;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BolsaRevisao {
    pub programa: String,
    pub patrocinador: String,
    pub inicio: Option<String>,
    pub fim: Option<String>,
    pub remunerada: bool,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RevisaoItem {
    pub person_id: i64,
    pub nome_bolsista: String,
    /// `"ambiguo"` | `"bolsa_anterior"` | `"sem_correspondencia"`.
    pub situacao: String,
    pub bolsas: Vec<BolsaRevisao>,
    /// Ambíguos: número de pessoas da listagem com o mesmo nome.
    pub candidatos: usize,
    /// Ambíguos: cursos distintos das matrículas candidatas (sem matrícula).
    pub cursos_candidatos: Vec<String>,
    pub possivel_variacao_nome: bool,
}

pub const SITUACOES: [&str; 3] = ["ambiguo", "bolsa_anterior", "sem_correspondencia"];

pub fn listar_revisao(
    conn: &rusqlite::Connection,
    filtro: &str,
    situacao: Option<&str>,
    hoje: Data,
) -> Result<Vec<RevisaoItem>, AppError> {
    let filtro = FiltroTipoBolsa::from_str(filtro)?;
    if let Some(s) = situacao {
        if !SITUACOES.contains(&s) {
            return Err(AppError::Validation(format!(
                "situação inválida: {s:?} (esperado ambiguo, bolsa_anterior ou sem_correspondencia)"
            )));
        }
    }
    let indice = carregar_indice(conn)?;
    let extracao = bolsistas_do_banco(conn)?;
    let primeiro = Periodo::from_ordem(indice.primeiro_periodo.unwrap_or(0));
    let resultados = cruzar(&extracao.bolsistas, &indice, primeiro, hoje);

    let mut itens: Vec<(String, RevisaoItem)> = Vec::new();
    for (b, (_, sit)) in extracao.bolsistas.iter().zip(&resultados) {
        if !filtro.admite(b.tipo) {
            continue;
        }
        let (rotulo, candidatos, cursos, variacao) = match sit {
            SituacaoVinculo::Vinculado { .. } => continue,
            SituacaoVinculo::Ambiguo { candidatos } => {
                let cursos: BTreeSet<String> = candidatos
                    .iter()
                    .filter_map(|id| indice.pessoas.get(id))
                    .flat_map(|p| p.matriculas.iter().map(|m| m.curso.clone()))
                    .collect();
                ("ambiguo", candidatos.len(), cursos, false)
            }
            SituacaoVinculo::BolsaAnterior => (
                "bolsa_anterior",
                0,
                BTreeSet::new(),
                possivel_variacao(b, &indice) > 0,
            ),
            SituacaoVinculo::SemCorrespondencia { possivel_variacao } => (
                "sem_correspondencia",
                0,
                BTreeSet::new(),
                *possivel_variacao > 0,
            ),
        };
        if situacao.is_some_and(|s| s != rotulo) {
            continue;
        }
        itens.push((
            nome_normalizado(&b.nome_exibicao),
            RevisaoItem {
                person_id: b.person_id,
                nome_bolsista: b.nome_exibicao.clone(),
                situacao: rotulo.to_string(),
                bolsas: b.bolsas.iter().map(bolsa_revisao).collect(),
                candidatos,
                cursos_candidatos: cursos.into_iter().collect(),
                possivel_variacao_nome: variacao,
            },
        ));
    }
    itens.sort_by(|a, b| {
        a.1.situacao
            .cmp(&b.1.situacao)
            .then(a.0.cmp(&b.0))
            .then(a.1.person_id.cmp(&b.1.person_id))
    });
    Ok(itens.into_iter().map(|(_, i)| i).collect())
}

fn data_iso(d: Data) -> String {
    format!("{:04}-{:02}-{:02}", d.ano, d.mes, d.dia)
}

fn bolsa_revisao(b: &Bolsa) -> BolsaRevisao {
    BolsaRevisao {
        programa: b.programa.clone(),
        patrocinador: b.patrocinador.clone(),
        inicio: b.inicio.map(data_iso),
        fim: b.fim.map(data_iso),
        remunerada: b.valor > 0.0 && nome_normalizado(&b.patrocinador) != "voluntario",
        status: b.status.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listagens_cota::normalizacao::nome_normalizado;

    const HOJE: Data = Data {
        ano: 2026,
        mes: 6,
        dia: 1,
    };

    fn bolsa_json(
        id: i64,
        nome: &str,
        valor: f64,
        patroc: &str,
        ini: &str,
        fim: Option<&str>,
    ) -> serde_json::Value {
        serde_json::json!({
            "id": id * 10, "person_id": id, "person_name": nome, "status": "Ativa",
            "start_date": format!("{ini} 00:00:00.000000"),
            "end_date": fim.map(|f| format!("{f} 00:00:00.000000")),
            "fellowship": {"name": "Programa Teste", "value": valor, "sponsor_name": patroc}
        })
    }

    /// Listagem (2024/1): duas "Ana Teste" (cursos distintos), "Beto Silva Souza"
    /// e "Davi Unico". Bolsistas: 1 ambígua, 2 variação de nome, 3 bolsa
    /// anterior, 4 sem correspondência, 5 vinculado, 6 outro ambíguo (voluntário).
    fn cenario() -> rusqlite::Connection {
        let conn = crate::db::open_in_memory().unwrap();
        let pessoas = [
            (1, "Ana Teste", "MATSENTINELA1", "Curso Alfa"),
            (2, "Ana Teste", "MATSENTINELA2", "Curso Beta"),
            (3, "Beto Silva Souza", "MATSENTINELA3", "Curso Alfa"),
            (4, "Davi Unico", "MATSENTINELA4", "Curso Gama"),
            (5, "Eva Dupla", "MATSENTINELA5", "Curso Alfa"),
            (6, "Eva Dupla", "MATSENTINELA6", "Curso Alfa"),
        ];
        for (id, nome, mat, curso) in pessoas {
            conn.execute(
                "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, format!("P{id:06}"), nome_normalizado(nome)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                 forma_ingresso, cota, periodo_mais_recente) VALUES (?1, ?2, ?3, 'Matriculado', 'F', 'Ampla Concorrência', 'SENTINELACOTA', 4048)",
                rusqlite::params![mat, id, curso],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, 4048)",
                [mat],
            )
            .unwrap();
        }
        let itens = vec![
            bolsa_json(1, "Ana Téste", 400.0, "Fapes", "2024-03-01", None),
            bolsa_json(2, "Beto Souza", 0.0, "Voluntário", "2024-03-01", None),
            bolsa_json(
                3,
                "Carla Antiga",
                400.0,
                "Fapes",
                "2018-03-01",
                Some("2019-12-31"),
            ),
            bolsa_json(4, "Fulano Ausente", 0.0, "Voluntário", "2024-03-01", None),
            bolsa_json(5, "Davi Unico", 400.0, "Fapes", "2024-03-01", None),
            bolsa_json(6, "Eva Dupla", 0.0, "Voluntário", "2024-03-01", None),
        ];
        conn.execute(
            "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
            [serde_json::Value::Array(itens).to_string()],
        )
        .unwrap();
        conn
    }

    #[test]
    fn ambiguos_trazem_quantidade_e_cursos_sem_matricula() {
        let itens = listar_revisao(&cenario(), "todas", Some("ambiguo"), HOJE).unwrap();
        assert_eq!(itens.len(), 2);
        let ana = &itens[0];
        assert_eq!(ana.person_id, 1);
        assert_eq!(ana.nome_bolsista, "Ana Téste");
        assert_eq!(ana.situacao, "ambiguo");
        assert_eq!(ana.candidatos, 2);
        assert_eq!(ana.cursos_candidatos, vec!["Curso Alfa", "Curso Beta"]);
        assert!(!ana.possivel_variacao_nome);
        let eva = &itens[1];
        assert_eq!(eva.candidatos, 2);
        assert_eq!(
            eva.cursos_candidatos,
            vec!["Curso Alfa"],
            "cursos distintos"
        );
    }

    #[test]
    fn sem_correspondencia_e_bolsa_anterior_trazem_bolsas_e_variacao() {
        let itens = listar_revisao(&cenario(), "todas", None, HOJE).unwrap();
        let por_id = |id: i64| itens.iter().find(|i| i.person_id == id).unwrap();
        let beto = por_id(2);
        assert_eq!(beto.situacao, "sem_correspondencia");
        assert_eq!(beto.nome_bolsista, "Beto Souza");
        assert!(beto.possivel_variacao_nome, "1º e último token coincidem");
        assert_eq!(beto.candidatos, 0);
        assert!(beto.cursos_candidatos.is_empty());
        assert_eq!(beto.bolsas.len(), 1);
        let b = &beto.bolsas[0];
        assert_eq!(b.programa, "Programa Teste");
        assert_eq!(b.patrocinador, "Voluntário");
        assert_eq!(b.inicio.as_deref(), Some("2024-03-01"));
        assert_eq!(b.fim, None);
        assert!(!b.remunerada);
        assert_eq!(b.status, "Ativa");

        let carla = por_id(3);
        assert_eq!(carla.situacao, "bolsa_anterior");
        assert!(carla.bolsas[0].remunerada);
        assert_eq!(carla.bolsas[0].fim.as_deref(), Some("2019-12-31"));
        assert!(!carla.possivel_variacao_nome);

        let fulano = por_id(4);
        assert_eq!(fulano.situacao, "sem_correspondencia");
        assert!(!fulano.possivel_variacao_nome);
        assert!(
            itens.iter().all(|i| i.person_id != 5),
            "vinculado fora da revisão"
        );
    }

    #[test]
    fn ordenacao_por_situacao_nome_normalizado_e_person_id() {
        let itens = listar_revisao(&cenario(), "todas", None, HOJE).unwrap();
        let ordem: Vec<(String, i64)> = itens
            .iter()
            .map(|i| (i.situacao.clone(), i.person_id))
            .collect();
        assert_eq!(
            ordem,
            vec![
                ("ambiguo".to_string(), 1), // "ana teste"
                ("ambiguo".to_string(), 6), // "eva dupla"
                ("bolsa_anterior".to_string(), 3),
                ("sem_correspondencia".to_string(), 2), // "beto souza"
                ("sem_correspondencia".to_string(), 4), // "fulano ausente"
            ]
        );
    }

    #[test]
    fn filtro_de_tipo_e_validacoes() {
        let conn = cenario();
        let rem = listar_revisao(&conn, "remunerada", None, HOJE).unwrap();
        assert_eq!(
            rem.iter().map(|i| i.person_id).collect::<Vec<_>>(),
            vec![1, 3]
        );
        let vol = listar_revisao(&conn, "voluntaria", None, HOJE).unwrap();
        assert_eq!(
            vol.iter().map(|i| i.person_id).collect::<Vec<_>>(),
            vec![6, 2, 4]
        );
        assert!(matches!(
            listar_revisao(&conn, "todas", Some("vinculado"), HOJE),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            listar_revisao(&conn, "xyz", None, HOJE),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn serializacao_sem_matricula_nascimento_cota_nem_nome_da_listagem() {
        let itens = listar_revisao(&cenario(), "todas", None, HOJE).unwrap();
        let json = serde_json::to_string(&itens).unwrap().to_lowercase();
        for proibido in [
            "matsentinela",
            "sentinelacota",
            "nascimento",
            "cota",
            "matricula",
            "beto silva souza",
            "davi unico",
            "curso gama",
        ] {
            assert!(!json.contains(proibido), "vazou {proibido:?}");
        }
    }

    #[test]
    fn sem_listagens_ou_sem_bolsistas_devolve_vazio() {
        let conn = crate::db::open_in_memory().unwrap();
        assert!(listar_revisao(&conn, "todas", None, HOJE)
            .unwrap()
            .is_empty());
    }
}
