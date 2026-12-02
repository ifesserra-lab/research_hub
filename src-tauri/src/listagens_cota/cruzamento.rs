//! SEP-043: cruzamento bolsistas × pessoas das listagens (research R8).
//! Função pura de (bolsistas, índice `lc_*`, primeiro período, hoje); nada é
//! persistido, então reimportar qualquer fonte nunca deixa vínculos obsoletos.

use super::bolsistas::{Bolsa, Bolsista};
use super::normalizacao::Sexo;
use super::{Data, Periodo};
use crate::error::AppError;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatriculaIdx {
    pub matricula: String,
    pub curso: String,
    pub sexo: Sexo,
    pub forma: String,
    pub cota: Option<String>,
    pub periodos: BTreeSet<i32>,
    pub periodo_mais_recente: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PessoaIdx {
    pub id: i64,
    pub chave: String,
    pub nome_normalizado: String,
    pub matriculas: Vec<MatriculaIdx>,
}

#[derive(Debug, Clone, Default)]
pub struct IndicePessoas {
    pub pessoas: BTreeMap<i64, PessoaIdx>,
    pub por_nome: BTreeMap<String, Vec<i64>>,
    /// Menor ordem de período importado (`None` sem listagens).
    pub primeiro_periodo: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriterioVinculo {
    Contemporanea,
    MaisRecente,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SituacaoVinculo {
    Vinculado {
        pessoa_id: i64,
        matricula_considerada: String,
        criterio: CriterioVinculo,
    },
    Ambiguo {
        candidatos: Vec<i64>,
    },
    BolsaAnterior,
    SemCorrespondencia {
        possivel_variacao: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cobertura {
    pub total_bolsistas: usize,
    pub vinculados: usize,
    pub ambiguos: usize,
    pub bolsa_anterior: usize,
    pub sem_correspondencia: usize,
    pub percentual_vinculado: f64,
    pub orientacoes_sem_person_id: usize,
}

pub fn carregar_indice(conn: &rusqlite::Connection) -> Result<IndicePessoas, AppError> {
    let mut ix = IndicePessoas::default();
    let mut st = conn.prepare("SELECT id, chave, nome_normalizado FROM lc_pessoas ORDER BY id")?;
    let pessoas = st
        .query_map([], |r| {
            Ok(PessoaIdx {
                id: r.get(0)?,
                chave: r.get(1)?,
                nome_normalizado: r.get(2)?,
                matriculas: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for p in pessoas {
        ix.por_nome
            .entry(p.nome_normalizado.clone())
            .or_default()
            .push(p.id);
        ix.pessoas.insert(p.id, p);
    }

    let mut periodos: BTreeMap<String, BTreeSet<i32>> = BTreeMap::new();
    let mut st = conn.prepare("SELECT matricula, periodo FROM lc_matricula_periodos")?;
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))? {
        let (m, per) = r?;
        ix.primeiro_periodo = Some(ix.primeiro_periodo.map_or(per, |x| x.min(per)));
        periodos.entry(m).or_default().insert(per);
    }

    let mut st = conn.prepare(
        "SELECT matricula, pessoa_id, curso, sexo, forma_ingresso, cota, periodo_mais_recente \
         FROM lc_matriculas ORDER BY matricula",
    )?;
    let linhas = st
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(1)?,
                MatriculaIdx {
                    matricula: r.get(0)?,
                    curso: r.get(2)?,
                    sexo: Sexo::from_str(&r.get::<_, String>(3)?).unwrap_or(Sexo::N),
                    forma: r.get(4)?,
                    cota: r.get(5)?,
                    periodos: BTreeSet::new(),
                    periodo_mais_recente: r.get(6)?,
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (pessoa_id, mut m) in linhas {
        m.periodos = periodos.remove(&m.matricula).unwrap_or_default();
        if let Some(p) = ix.pessoas.get_mut(&pessoa_id) {
            p.matriculas.push(m);
        }
    }
    Ok(ix)
}

fn primeiro_e_ultimo(nome: &str) -> Option<(&str, &str)> {
    let mut tokens = nome.split(' ').filter(|t| !t.is_empty());
    let primeiro = tokens.next()?;
    let ultimo = tokens.next_back()?;
    Some((primeiro, ultimo))
}

/// Pessoas da listagem com o mesmo primeiro e último token de algum nome do
/// bolsista (só informativo; nunca vincula).
pub fn possivel_variacao(bolsista: &Bolsista, indice: &IndicePessoas) -> usize {
    let alvos: BTreeSet<(&str, &str)> = bolsista
        .nomes_normalizados
        .iter()
        .filter_map(|n| primeiro_e_ultimo(n))
        .collect();
    indice
        .pessoas
        .values()
        .filter(|p| {
            primeiro_e_ultimo(&p.nome_normalizado).is_some_and(|k| alvos.contains(&k))
                && !bolsista.nomes_normalizados.contains(&p.nome_normalizado)
        })
        .count()
}

fn sobrepoe(bolsa: &Bolsa, per: Periodo, hoje: Data) -> bool {
    let fim_bolsa = bolsa.fim.unwrap_or(hoje);
    bolsa.inicio.map_or(true, |i| i <= per.fim()) && fim_bolsa >= per.inicio()
}

/// Matrícula considerada (FR-013, R8).
pub fn escolher_matricula(
    bolsas: &[Bolsa],
    pessoa: &PessoaIdx,
    hoje: Data,
) -> (String, CriterioVinculo) {
    let mut ordenadas: Vec<&Bolsa> = bolsas.iter().collect();
    // início desc (sem início = mais antiga), término desc (sem término = hoje), id desc
    ordenadas.sort_by(|a, b| {
        b.inicio
            .cmp(&a.inicio)
            .then(b.fim.unwrap_or(hoje).cmp(&a.fim.unwrap_or(hoje)))
            .then(b.advisorship_id.cmp(&a.advisorship_id))
    });
    for bolsa in ordenadas {
        // (maior período sobreposto, nº de períodos sobrepostos) por matrícula
        let melhor = pessoa
            .matriculas
            .iter()
            .filter_map(|m| {
                let sob: Vec<i32> = m
                    .periodos
                    .iter()
                    .copied()
                    .filter(|&o| sobrepoe(bolsa, Periodo::from_ordem(o), hoje))
                    .collect();
                let maior = *sob.iter().max()?;
                Some((maior, sob.len(), &m.matricula))
            })
            .min_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(b.2)));
        if let Some((_, _, m)) = melhor {
            return (m.clone(), CriterioVinculo::Contemporanea);
        }
    }
    let m = pessoa
        .matriculas
        .iter()
        .min_by(|a, b| {
            b.periodo_mais_recente
                .cmp(&a.periodo_mais_recente)
                .then(a.matricula.cmp(&b.matricula))
        })
        .map(|m| m.matricula.clone())
        .unwrap_or_default();
    (m, CriterioVinculo::MaisRecente)
}

pub fn cruzar(
    bolsistas: &[Bolsista],
    indice: &IndicePessoas,
    primeiro_periodo: Periodo,
    hoje: Data,
) -> Vec<(i64, SituacaoVinculo)> {
    bolsistas
        .iter()
        .map(|b| {
            let candidatos: BTreeSet<i64> = b
                .nomes_normalizados
                .iter()
                .filter_map(|n| indice.por_nome.get(n))
                .flatten()
                .copied()
                .collect();
            let situacao = match candidatos.len() {
                0 => {
                    let inicio = primeiro_periodo.inicio();
                    if !b.bolsas.is_empty()
                        && b.bolsas.iter().all(|x| x.fim.is_some_and(|f| f < inicio))
                    {
                        SituacaoVinculo::BolsaAnterior
                    } else {
                        SituacaoVinculo::SemCorrespondencia {
                            possivel_variacao: possivel_variacao(b, indice),
                        }
                    }
                }
                1 => {
                    let id = *candidatos.iter().next().unwrap();
                    let (matricula, criterio) =
                        escolher_matricula(&b.bolsas, &indice.pessoas[&id], hoje);
                    SituacaoVinculo::Vinculado {
                        pessoa_id: id,
                        matricula_considerada: matricula,
                        criterio,
                    }
                }
                _ => SituacaoVinculo::Ambiguo {
                    candidatos: candidatos.into_iter().collect(),
                },
            };
            (b.person_id, situacao)
        })
        .collect()
}

pub fn calcular_cobertura(
    resultados: &[(i64, SituacaoVinculo)],
    orientacoes_sem_person_id: usize,
) -> Cobertura {
    let mut c = Cobertura {
        total_bolsistas: resultados.len(),
        vinculados: 0,
        ambiguos: 0,
        bolsa_anterior: 0,
        sem_correspondencia: 0,
        percentual_vinculado: 0.0,
        orientacoes_sem_person_id,
    };
    for (_, s) in resultados {
        match s {
            SituacaoVinculo::Vinculado { .. } => c.vinculados += 1,
            SituacaoVinculo::Ambiguo { .. } => c.ambiguos += 1,
            SituacaoVinculo::BolsaAnterior => c.bolsa_anterior += 1,
            SituacaoVinculo::SemCorrespondencia { .. } => c.sem_correspondencia += 1,
        }
    }
    if c.total_bolsistas > 0 {
        c.percentual_vinculado =
            (c.vinculados as f64 * 1000.0 / c.total_bolsistas as f64).round() / 10.0;
    }
    c
}

#[cfg(test)]
mod apoio {
    use super::super::bolsistas::TipoBolsa;
    use super::super::normalizacao::nome_normalizado;
    use super::*;

    pub fn d(ano: i32, mes: u8, dia: u8) -> Data {
        Data::novo(ano, mes, dia).unwrap()
    }

    /// `(nome, [(matrícula, [períodos])])`.
    pub type PessoaFixture<'a> = (&'a str, &'a [(&'a str, &'a [i32])]);

    pub fn p(ano: i32, sem: u8) -> i32 {
        Periodo::novo(ano, sem).unwrap().ordem()
    }

    /// `(nome, [(matrícula, [períodos])])` → banco `lc_*` → índice.
    pub fn indice(pessoas: &[PessoaFixture]) -> IndicePessoas {
        let conn = crate::db::open_in_memory().unwrap();
        for (i, (nome, matriculas)) in pessoas.iter().enumerate() {
            conn.execute(
                "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                rusqlite::params![
                    i as i64 + 1,
                    format!("P{:06}", i + 1),
                    nome_normalizado(nome)
                ],
            )
            .unwrap();
            for (m, periodos) in matriculas.iter() {
                let recente = *periodos.iter().max().unwrap();
                conn.execute(
                    "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                     forma_ingresso, cota, periodo_mais_recente) \
                     VALUES (?1, ?2, 'Curso Teste', 'Matriculado', 'F', 'Ampla Concorrência', NULL, ?3)",
                    rusqlite::params![m, i as i64 + 1, recente],
                )
                .unwrap();
                for per in periodos.iter() {
                    conn.execute(
                        "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, ?2)",
                        rusqlite::params![m, per],
                    )
                    .unwrap();
                }
            }
        }
        carregar_indice(&conn).unwrap()
    }

    pub fn bolsa(id: i64, ini: Option<Data>, fim: Option<Data>) -> Bolsa {
        Bolsa {
            advisorship_id: id,
            programa: "Bolsa Teste".into(),
            patrocinador: "Fapes".into(),
            valor: 400.0,
            inicio: ini,
            fim,
            status: "Ativa".into(),
        }
    }

    pub fn bolsista(pid: i64, nomes: &[&str], bolsas: Vec<Bolsa>) -> Bolsista {
        Bolsista {
            person_id: pid,
            nome_exibicao: nomes[0].to_string(),
            nomes_normalizados: nomes.iter().map(|n| nome_normalizado(n)).collect(),
            bolsas,
            tipo: TipoBolsa::Remunerada,
        }
    }
}

#[cfg(test)]
mod situacao {
    use super::apoio::*;
    use super::*;

    const HOJE: fn() -> Data = || d(2026, 6, 1);

    fn uma(r: Vec<(i64, SituacaoVinculo)>) -> SituacaoVinculo {
        assert_eq!(r.len(), 1);
        r.into_iter().next().unwrap().1
    }

    #[test]
    fn indice_carrega_pessoas_matriculas_e_periodos() {
        let ix = indice(&[("Ana Teste", &[("M1", &[p(2024, 1), p(2024, 2)])])]);
        assert_eq!(ix.pessoas.len(), 1);
        let pes = &ix.pessoas[&1];
        assert_eq!(pes.matriculas[0].periodos.len(), 2);
        assert_eq!(pes.matriculas[0].periodo_mais_recente, p(2024, 2));
        assert_eq!(ix.por_nome["ana teste"], vec![1]);
        assert_eq!(ix.primeiro_periodo, Some(p(2024, 1)));
    }

    #[test]
    fn vinculo_tolera_acento_caixa_espaco_e_pontuacao() {
        let ix = indice(&[("MARIA CONCEICAO D'AVILA", &[("M1", &[p(2024, 1)])])]);
        let b = bolsista(
            1,
            &["Maria  Conceição D'Ávila"],
            vec![bolsa(1, Some(d(2024, 3, 1)), None)],
        );
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert!(matches!(
            r,
            SituacaoVinculo::Vinculado { pessoa_id: 1, ref matricula_considerada, .. } if matricula_considerada == "M1"
        ));
    }

    #[test]
    fn sem_candidata_e_bolsa_no_periodo_coberto_e_sem_correspondencia() {
        let ix = indice(&[("Beto Teste", &[("M1", &[p(2024, 1)])])]);
        let b = bolsista(
            1,
            &["Carla Teste"],
            vec![bolsa(1, Some(d(2023, 1, 1)), Some(d(2024, 12, 31)))],
        );
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert_eq!(
            r,
            SituacaoVinculo::SemCorrespondencia {
                possivel_variacao: 0
            }
        );
    }

    #[test]
    fn bolsa_anterior_so_com_todas_as_bolsas_terminadas_antes() {
        let ix = indice(&[("Beto Teste", &[("M1", &[p(2024, 1)])])]);
        let prim = Periodo::from_ordem(p(2024, 1));
        let antes = || bolsa(1, Some(d(2020, 1, 1)), Some(d(2023, 12, 31)));
        let r = uma(cruzar(
            &[bolsista(1, &["Carla Teste"], vec![antes()])],
            &ix,
            prim,
            HOJE(),
        ));
        assert_eq!(r, SituacaoVinculo::BolsaAnterior);
        // em curso nunca é anterior
        let em_curso = bolsa(2, Some(d(2020, 1, 1)), None);
        let r = uma(cruzar(
            &[bolsista(1, &["Carla Teste"], vec![em_curso])],
            &ix,
            prim,
            HOJE(),
        ));
        assert!(matches!(r, SituacaoVinculo::SemCorrespondencia { .. }));
        // uma anterior + uma que alcança o período coberto
        let r = uma(cruzar(
            &[bolsista(
                1,
                &["Carla Teste"],
                vec![antes(), bolsa(3, Some(d(2023, 6, 1)), Some(d(2024, 1, 1)))],
            )],
            &ix,
            prim,
            HOJE(),
        ));
        assert!(matches!(r, SituacaoVinculo::SemCorrespondencia { .. }));
        // término em 31/12 anterior ao início do período 2024/1 é anterior; sem término não
        let r = uma(cruzar(
            &[bolsista(
                1,
                &["Carla Teste"],
                vec![bolsa(4, None, Some(d(2023, 12, 31)))],
            )],
            &ix,
            prim,
            HOJE(),
        ));
        assert_eq!(r, SituacaoVinculo::BolsaAnterior);
    }

    #[test]
    fn duas_pessoas_com_o_mesmo_nome_sao_ambiguas() {
        let ix = indice(&[
            ("Ana Teste", &[("M1", &[p(2024, 1)])]),
            ("Ana Teste", &[("M2", &[p(2024, 1)])]),
        ]);
        let b = bolsista(1, &["ana teste"], vec![bolsa(1, None, None)]);
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert_eq!(
            r,
            SituacaoVinculo::Ambiguo {
                candidatos: vec![1, 2]
            }
        );
    }

    #[test]
    fn bolsista_com_dois_nomes_une_os_candidatos() {
        let ix = indice(&[
            ("Ana Teste", &[("M1", &[p(2024, 1)])]),
            ("Ana Maria Teste", &[("M2", &[p(2024, 1)])]),
        ]);
        let b = bolsista(
            1,
            &["Ana Teste", "Ana Maria Teste"],
            vec![bolsa(1, None, None)],
        );
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert_eq!(
            r,
            SituacaoVinculo::Ambiguo {
                candidatos: vec![1, 2]
            }
        );
        // dois nomes, mesma pessoa: não duplica
        let ix = indice(&[("Ana Teste", &[("M1", &[p(2024, 1)])])]);
        let b = bolsista(1, &["Ana Teste", "ANA  TESTE"], vec![bolsa(1, None, None)]);
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert!(matches!(r, SituacaoVinculo::Vinculado { .. }));
    }

    #[test]
    fn mesma_matricula_em_varios_periodos_nao_e_ambiguidade() {
        let ix = indice(&[(
            "Ana Teste",
            &[("M1", &[p(2024, 1), p(2024, 2), p(2025, 1)])],
        )]);
        let b = bolsista(1, &["Ana Teste"], vec![bolsa(1, None, None)]);
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert!(matches!(r, SituacaoVinculo::Vinculado { .. }));
    }

    #[test]
    fn nomes_parecidos_nao_vinculam_so_contam_variacao() {
        let ix = indice(&[
            ("Ana Maria Teste", &[("M1", &[p(2024, 1)])]),
            ("Ana Paula Teste", &[("M2", &[p(2024, 1)])]),
            ("Ana Souza", &[("M3", &[p(2024, 1)])]),
        ]);
        let b = bolsista(1, &["Ana Beatriz Teste"], vec![bolsa(1, None, None)]);
        assert_eq!(possivel_variacao(&b, &ix), 2);
        let r = uma(cruzar(&[b], &ix, Periodo::from_ordem(p(2024, 1)), HOJE()));
        assert_eq!(
            r,
            SituacaoVinculo::SemCorrespondencia {
                possivel_variacao: 2
            }
        );
        // nome de um token só não gera variação
        let b = bolsista(2, &["Ana"], vec![bolsa(2, None, None)]);
        assert_eq!(possivel_variacao(&b, &ix), 0);
    }
}

#[cfg(test)]
mod matricula {
    use super::apoio::*;
    use super::*;

    fn escolhe(
        pessoas: &[(&str, &[i32])],
        bolsas: Vec<Bolsa>,
        hoje: Data,
    ) -> (String, CriterioVinculo) {
        let ms: Vec<(&str, &[i32])> = pessoas.to_vec();
        let ix = indice(&[("Ana Teste", &ms)]);
        escolher_matricula(&bolsas, &ix.pessoas[&1], hoje)
    }

    const H: fn() -> Data = || d(2026, 6, 1);

    #[test]
    fn contemporanea_tecnico_2024_graduacao_2026() {
        let m: &[(&str, &[i32])] = &[("T2024", &[p(2024, 1)]), ("G2026", &[p(2026, 1)])];
        let r = escolhe(
            m,
            vec![bolsa(1, Some(d(2024, 3, 1)), Some(d(2024, 11, 30)))],
            H(),
        );
        assert_eq!(r, ("T2024".to_string(), CriterioVinculo::Contemporanea));
    }

    #[test]
    fn bolsa_mais_recente_avaliada_primeiro() {
        let m: &[(&str, &[i32])] = &[("T2024", &[p(2024, 1)]), ("G2026", &[p(2026, 1)])];
        let r = escolhe(
            m,
            vec![
                bolsa(1, Some(d(2024, 3, 1)), Some(d(2024, 11, 30))),
                bolsa(2, Some(d(2026, 2, 1)), None),
            ],
            H(),
        );
        assert_eq!(r.0, "G2026");
    }

    #[test]
    fn desempate_de_bolsas_por_termino_e_depois_id() {
        let m: &[(&str, &[i32])] = &[("A", &[p(2024, 1)]), ("B", &[p(2024, 2)])];
        // mesmo início: a de término maior (que alcança 2024/2) vem primeiro
        let r = escolhe(
            m,
            vec![
                bolsa(1, Some(d(2024, 1, 1)), Some(d(2024, 2, 1))),
                bolsa(2, Some(d(2024, 1, 1)), Some(d(2024, 9, 1))),
            ],
            H(),
        );
        assert_eq!(r.0, "B");
        // sem início = mais antiga: a que tem início vem primeiro
        let m2: &[(&str, &[i32])] = &[("A", &[p(2024, 1)]), ("B", &[p(2025, 1)])];
        let r = escolhe(
            m2,
            vec![
                bolsa(1, None, Some(d(2025, 12, 31))),
                bolsa(2, Some(d(2024, 2, 1)), Some(d(2024, 3, 1))),
            ],
            H(),
        );
        assert_eq!(r.0, "A");
    }

    #[test]
    fn limites_do_semestre() {
        let m: &[(&str, &[i32])] = &[("S1", &[p(2024, 1)]), ("S2", &[p(2024, 2)])];
        let r = escolhe(
            m,
            vec![bolsa(1, Some(d(2024, 7, 31)), Some(d(2024, 7, 31)))],
            H(),
        );
        assert_eq!(r, ("S1".to_string(), CriterioVinculo::Contemporanea));
        let r = escolhe(
            m,
            vec![bolsa(1, Some(d(2024, 8, 1)), Some(d(2024, 8, 1)))],
            H(),
        );
        assert_eq!(r, ("S2".to_string(), CriterioVinculo::Contemporanea));
    }

    #[test]
    fn sem_inicio_e_aberto_a_esquerda_e_sem_termino_vai_ate_hoje() {
        let m: &[(&str, &[i32])] = &[("A", &[p(2024, 1)])];
        let r = escolhe(m, vec![bolsa(1, None, Some(d(2024, 2, 1)))], H());
        assert_eq!(r.1, CriterioVinculo::Contemporanea);
        let m: &[(&str, &[i32])] = &[("A", &[p(2026, 1)])];
        let r = escolhe(m, vec![bolsa(1, Some(d(2025, 1, 1)), None)], d(2026, 3, 1));
        assert_eq!(r.1, CriterioVinculo::Contemporanea);
        let r = escolhe(m, vec![bolsa(1, Some(d(2025, 1, 1)), None)], d(2025, 12, 1));
        assert_eq!(r.1, CriterioVinculo::MaisRecente);
    }

    #[test]
    fn entre_matriculas_sobrepostas() {
        let b = || vec![bolsa(1, Some(d(2024, 1, 1)), Some(d(2024, 12, 31)))];
        // maior período sobreposto
        let m: &[(&str, &[i32])] = &[("A", &[p(2024, 1)]), ("B", &[p(2024, 1), p(2024, 2)])];
        assert_eq!(escolhe(m, b(), H()).0, "B");
        // empate no maior: mais períodos sobrepostos
        let m: &[(&str, &[i32])] = &[("A", &[p(2024, 1), p(2024, 2)]), ("B", &[p(2024, 2)])];
        assert_eq!(escolhe(m, b(), H()).0, "A");
        // empate total: menor código
        let m: &[(&str, &[i32])] = &[("B", &[p(2024, 1)]), ("A", &[p(2024, 1)])];
        assert_eq!(escolhe(m, b(), H()).0, "A");
    }

    #[test]
    fn sem_sobreposicao_vale_a_mais_recente_e_empate_menor_codigo() {
        let b = || vec![bolsa(1, Some(d(2019, 1, 1)), Some(d(2019, 12, 31)))];
        let m: &[(&str, &[i32])] = &[("M5", &[p(2024, 1)]), ("M3", &[p(2025, 1)])];
        assert_eq!(
            escolhe(m, b(), H()),
            ("M3".to_string(), CriterioVinculo::MaisRecente)
        );
        let m: &[(&str, &[i32])] = &[("M7", &[p(2025, 1)]), ("M3", &[p(2025, 1)])];
        assert_eq!(escolhe(m, b(), H()).0, "M3");
    }
}

#[cfg(test)]
mod cobertura {
    use super::*;

    fn v() -> SituacaoVinculo {
        SituacaoVinculo::Vinculado {
            pessoa_id: 1,
            matricula_considerada: "M".into(),
            criterio: CriterioVinculo::MaisRecente,
        }
    }

    #[test]
    fn soma_invariante_e_percentual() {
        let r = vec![
            (1, v()),
            (2, v()),
            (
                3,
                SituacaoVinculo::Ambiguo {
                    candidatos: vec![1, 2],
                },
            ),
            (4, SituacaoVinculo::BolsaAnterior),
            (
                5,
                SituacaoVinculo::SemCorrespondencia {
                    possivel_variacao: 0,
                },
            ),
            (
                6,
                SituacaoVinculo::SemCorrespondencia {
                    possivel_variacao: 2,
                },
            ),
            (7, v()),
        ];
        let c = calcular_cobertura(&r, 3);
        assert_eq!(c.total_bolsistas, 7);
        assert_eq!(
            (
                c.vinculados,
                c.ambiguos,
                c.bolsa_anterior,
                c.sem_correspondencia
            ),
            (3, 1, 1, 2)
        );
        assert_eq!(
            c.vinculados + c.ambiguos + c.bolsa_anterior + c.sem_correspondencia,
            c.total_bolsistas
        );
        assert_eq!(c.percentual_vinculado, 42.9);
        assert_eq!(c.orientacoes_sem_person_id, 3);
    }

    #[test]
    fn total_zero_nao_divide() {
        let c = calcular_cobertura(&[], 0);
        assert_eq!(c.total_bolsistas, 0);
        assert_eq!(c.percentual_vinculado, 0.0);
    }
}
