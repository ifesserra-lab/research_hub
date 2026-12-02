//! SEP-043: bolsistas lidos do Horizon v2 (research R9). Nada é persistido.

use super::normalizacao::nome_normalizado;
use super::Data;
use crate::error::AppError;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Bolsa {
    pub advisorship_id: i64,
    pub programa: String,
    pub patrocinador: String,
    pub valor: f64,
    pub inicio: Option<Data>,
    pub fim: Option<Data>,
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoBolsa {
    Remunerada,
    Voluntaria,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bolsista {
    pub person_id: i64,
    pub nome_exibicao: String,
    pub nomes_normalizados: BTreeSet<String>,
    pub bolsas: Vec<Bolsa>,
    pub tipo: TipoBolsa,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtracaoBolsistas {
    pub bolsistas: Vec<Bolsista>,
    pub orientacoes_sem_person_id: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FiltroTipoBolsa {
    #[default]
    Todas,
    Remunerada,
    Voluntaria,
}

impl FiltroTipoBolsa {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Result<FiltroTipoBolsa, AppError> {
        match s {
            "todas" => Ok(FiltroTipoBolsa::Todas),
            "remunerada" => Ok(FiltroTipoBolsa::Remunerada),
            "voluntaria" => Ok(FiltroTipoBolsa::Voluntaria),
            outro => Err(AppError::Validation(format!(
                "filtro de tipo de bolsa inválido: {outro:?} (esperado todas, remunerada ou voluntaria)"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FiltroTipoBolsa::Todas => "todas",
            FiltroTipoBolsa::Remunerada => "remunerada",
            FiltroTipoBolsa::Voluntaria => "voluntaria",
        }
    }

    pub fn admite(self, tipo: TipoBolsa) -> bool {
        match self {
            FiltroTipoBolsa::Todas => true,
            FiltroTipoBolsa::Remunerada => tipo == TipoBolsa::Remunerada,
            FiltroTipoBolsa::Voluntaria => tipo == TipoBolsa::Voluntaria,
        }
    }
}

fn numero(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

fn inteiro(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn texto(v: &Value, chave: &str) -> String {
    v.get(chave)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn data(v: &Value, chave: &str) -> Option<Data> {
    v.get(chave)
        .and_then(Value::as_str)
        .and_then(Data::from_iso_prefix)
}

/// Itens de `advisorships`: array JSON ou texto JSON.
fn itens_da_iniciativa(iniciativa: &Value) -> Vec<Value> {
    match iniciativa.get("advisorships") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::String(t)) => match serde_json::from_str::<Value>(t) {
            Ok(Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

pub fn extrair_bolsistas(iniciativas: impl Iterator<Item = Value>) -> ExtracaoBolsistas {
    // dedup por id, em ordem de id
    let mut itens: BTreeMap<i64, Value> = BTreeMap::new();
    for ini in iniciativas {
        for item in itens_da_iniciativa(&ini) {
            let Some(id) = item.get("id").and_then(inteiro) else {
                continue;
            };
            if item.get("fellowship").is_some_and(Value::is_object) {
                itens.entry(id).or_insert(item);
            }
        }
    }
    struct Acum {
        nome_exibicao: String,
        nomes: BTreeSet<String>,
        bolsas: Vec<Bolsa>,
    }
    let mut por_pessoa: BTreeMap<i64, Acum> = BTreeMap::new();
    let mut sem_person_id = 0usize;
    for (id, item) in itens {
        let Some(pid) = item.get("person_id").and_then(inteiro) else {
            sem_person_id += 1;
            continue;
        };
        let f = &item["fellowship"];
        let bolsa = Bolsa {
            advisorship_id: id,
            programa: texto(f, "name"),
            patrocinador: texto(f, "sponsor_name"),
            valor: f.get("value").and_then(numero).unwrap_or(0.0),
            inicio: data(&item, "start_date"),
            fim: data(&item, "end_date"),
            status: texto(&item, "status"),
        };
        let nome = texto(&item, "person_name");
        let acum = por_pessoa.entry(pid).or_insert_with(|| Acum {
            nome_exibicao: nome.trim().to_string(),
            nomes: BTreeSet::new(),
            bolsas: Vec::new(),
        });
        let norm = nome_normalizado(&nome);
        if !norm.is_empty() {
            acum.nomes.insert(norm);
        }
        acum.bolsas.push(bolsa);
    }
    let bolsistas = por_pessoa
        .into_iter()
        .map(|(person_id, a)| {
            let remunerada = a
                .bolsas
                .iter()
                .any(|b| b.valor > 0.0 && nome_normalizado(&b.patrocinador) != "voluntario");
            Bolsista {
                person_id,
                nome_exibicao: a.nome_exibicao,
                nomes_normalizados: a.nomes,
                bolsas: a.bolsas,
                tipo: if remunerada {
                    TipoBolsa::Remunerada
                } else {
                    TipoBolsa::Voluntaria
                },
            }
        })
        .collect();
    ExtracaoBolsistas {
        bolsistas,
        orientacoes_sem_person_id: sem_person_id,
    }
}

/// Lê `hv2_advisorships.advisorships` (aplicação).
pub fn bolsistas_do_banco(conn: &rusqlite::Connection) -> Result<ExtracaoBolsistas, AppError> {
    let mut st = conn.prepare(
        "SELECT advisorships FROM hv2_advisorships WHERE advisorships IS NOT NULL ORDER BY id",
    )?;
    let textos = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(extrair_bolsistas(
        textos
            .into_iter()
            .map(|t| serde_json::json!({ "advisorships": t })),
    ))
}

/// Lê um array de iniciativas (ex.: `advisorships_canonical.json`).
pub fn bolsistas_de_json(bytes: &[u8]) -> Result<ExtracaoBolsistas, AppError> {
    let v: Value = serde_json::from_slice(bytes)
        .map_err(|e| AppError::Validation(format!("JSON de iniciativas inválido: {e}")))?;
    let Value::Array(iniciativas) = v else {
        return Err(AppError::Validation(
            "JSON de iniciativas inválido: esperado um array".into(),
        ));
    };
    Ok(extrair_bolsistas(iniciativas.into_iter()))
}

#[cfg(test)]
mod apoio {
    use super::*;
    use serde_json::json;
    pub fn item(
        id: i64,
        pid: Value,
        nome: &str,
        valor: f64,
        sponsor: &str,
        ini: &str,
        fim: Value,
    ) -> Value {
        json!({"id": id, "person_id": pid, "person_name": nome, "status": "Ativa",
               "start_date": ini, "end_date": fim,
               "fellowship": {"name": "Bolsa Teste", "value": valor, "sponsor_name": sponsor}})
    }

    pub fn iniciativa(itens: Vec<Value>) -> Value {
        json!({"advisorships": itens})
    }
}

#[cfg(test)]
mod extracao {
    use super::apoio::*;
    use super::*;
    use serde_json::json;

    #[test]
    fn so_itens_com_bolsa_objeto_e_dedup_por_id() {
        let a = item(
            1,
            json!(10),
            "Ana Teste",
            400.0,
            "Fapes",
            "2024-03-01 00:00:00.000000",
            Value::Null,
        );
        let sem_bolsa =
            json!({"id": 2, "person_id": 11, "person_name": "Beto", "fellowship": null});
        let r = extrair_bolsistas(
            vec![iniciativa(vec![a.clone(), sem_bolsa]), iniciativa(vec![a])].into_iter(),
        );
        assert_eq!(r.bolsistas.len(), 1);
        assert_eq!(r.bolsistas[0].bolsas.len(), 1);
        assert_eq!(r.orientacoes_sem_person_id, 0);
        assert_eq!(
            r.bolsistas[0].bolsas[0].inicio,
            Some(Data {
                ano: 2024,
                mes: 3,
                dia: 1
            })
        );
        assert_eq!(r.bolsistas[0].bolsas[0].fim, None);
    }

    #[test]
    fn person_id_nulo_fica_fora_e_e_contado() {
        let r = extrair_bolsistas(
            vec![iniciativa(vec![
                item(1, Value::Null, "Sem Id", 400.0, "Fapes", "", Value::Null),
                item(2, json!(5), "Com Id", 400.0, "Fapes", "", Value::Null),
            ])]
            .into_iter(),
        );
        assert_eq!(r.bolsistas.len(), 1);
        assert_eq!(r.bolsistas[0].person_id, 5);
        assert_eq!(r.orientacoes_sem_person_id, 1);
    }

    #[test]
    fn varias_bolsas_um_bolsista_e_canceladas_contam() {
        let mut cancelada = item(3, json!(7), "Ana Teste", 0.0, "Voluntário", "", Value::Null);
        cancelada["status"] = json!("Cancelada");
        let r = extrair_bolsistas(
            vec![iniciativa(vec![
                item(
                    5,
                    json!(7),
                    "ANA  TESTE",
                    400.0,
                    "Fapes",
                    "2024-01-01",
                    json!("2024-06-30"),
                ),
                cancelada,
            ])]
            .into_iter(),
        );
        assert_eq!(r.bolsistas.len(), 1);
        let b = &r.bolsistas[0];
        assert_eq!(b.bolsas.len(), 2);
        assert_eq!(b.bolsas[0].advisorship_id, 3, "ordem por id");
        assert_eq!(
            b.nome_exibicao, "Ana Teste",
            "primeiro nome por ordem de id"
        );
        assert_eq!(b.nomes_normalizados.len(), 1);
        assert_eq!(b.tipo, TipoBolsa::Remunerada);
    }

    #[test]
    fn tipo_remunerada_exige_valor_e_patrocinador() {
        let tipo = |valor: f64, sp: &str| {
            extrair_bolsistas(
                vec![iniciativa(vec![item(
                    1,
                    json!(1),
                    "X Teste",
                    valor,
                    sp,
                    "",
                    Value::Null,
                )])]
                .into_iter(),
            )
            .bolsistas[0]
                .tipo
        };
        assert_eq!(tipo(400.0, "Fapes"), TipoBolsa::Remunerada);
        assert_eq!(tipo(0.0, "Fapes"), TipoBolsa::Voluntaria);
        assert_eq!(tipo(400.0, "Voluntário"), TipoBolsa::Voluntaria);
        assert_eq!(tipo(400.0, " VOLUNTARIO "), TipoBolsa::Voluntaria);
    }

    #[test]
    fn dois_nomes_para_o_mesmo_person_id_viram_uniao() {
        let r = extrair_bolsistas(
            vec![iniciativa(vec![
                item(1, json!(9), "Ana Teste", 400.0, "Fapes", "", Value::Null),
                item(
                    2,
                    json!(9),
                    "Ana Maria Teste",
                    400.0,
                    "Fapes",
                    "",
                    Value::Null,
                ),
            ])]
            .into_iter(),
        );
        let n: Vec<&str> = r.bolsistas[0]
            .nomes_normalizados
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(n, vec!["ana maria teste", "ana teste"]);
        assert_eq!(r.bolsistas[0].nome_exibicao, "Ana Teste");
    }

    #[test]
    fn advisorships_como_texto_json_e_valor_textual() {
        let texto = json!([item(
            1,
            json!(4),
            "Ana Teste",
            100.0,
            "Fapes",
            "",
            Value::Null
        )])
        .to_string();
        let r = extrair_bolsistas(vec![json!({"advisorships": texto})].into_iter());
        assert_eq!(r.bolsistas.len(), 1);
        let r = extrair_bolsistas(vec![json!({"advisorships": "isto nao e json"})].into_iter());
        assert!(r.bolsistas.is_empty());
        let r = extrair_bolsistas(vec![json!({"advisorships": null})].into_iter());
        assert!(r.bolsistas.is_empty());
    }

    #[test]
    fn filtro_from_str() {
        assert_eq!(
            FiltroTipoBolsa::from_str("todas").unwrap(),
            FiltroTipoBolsa::Todas
        );
        assert_eq!(
            FiltroTipoBolsa::from_str("remunerada").unwrap(),
            FiltroTipoBolsa::Remunerada
        );
        assert_eq!(
            FiltroTipoBolsa::from_str("voluntaria").unwrap(),
            FiltroTipoBolsa::Voluntaria
        );
        assert!(matches!(
            FiltroTipoBolsa::from_str("outro"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            FiltroTipoBolsa::from_str(""),
            Err(AppError::Validation(_))
        ));
    }
}

#[cfg(test)]
mod fontes {
    use super::apoio::*;
    use super::*;
    use serde_json::json;

    #[test]
    fn banco_e_json_produzem_o_mesmo_resultado() {
        let ini = vec![
            iniciativa(vec![
                item(
                    1,
                    json!(1),
                    "Ana Teste",
                    400.0,
                    "Fapes",
                    "2024-01-01",
                    Value::Null,
                ),
                item(
                    2,
                    json!(2),
                    "Beto Teste",
                    0.0,
                    "Voluntário",
                    "",
                    Value::Null,
                ),
            ]),
            iniciativa(vec![item(
                3,
                json!(1),
                "Ana Teste",
                400.0,
                "Fapes",
                "2025-01-01",
                Value::Null,
            )]),
        ];
        let conn = crate::db::open_in_memory().unwrap();
        assert!(bolsistas_do_banco(&conn).unwrap().bolsistas.is_empty());
        for (i, x) in ini.iter().enumerate() {
            conn.execute(
                "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (?1, 'i', ?2)",
                rusqlite::params![i as i64 + 1, x["advisorships"].to_string()],
            )
            .unwrap();
        }
        let do_banco = bolsistas_do_banco(&conn).unwrap();
        let bytes = serde_json::to_vec(&ini).unwrap();
        let do_json = bolsistas_de_json(&bytes).unwrap();
        assert_eq!(do_banco, do_json);
        assert_eq!(do_banco.bolsistas.len(), 2);
        assert!(bolsistas_de_json(b"nao json").is_err());
    }
}
