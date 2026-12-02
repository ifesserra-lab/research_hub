//! SEP-043: leitura das listagens `.xlsx` com `calamine` (research R1, R3).
//!
//! Este módulo só extrai texto bruto; a validação por linha fica em
//! `importacao.rs`. Mensagens de erro nunca carregam valores de células.

use super::normalizacao::{rotulo_normalizado, rotulo_tokenizado};
use super::Periodo;
use calamine::{open_workbook, Data, Reader, Xlsx};
use std::path::Path;

/// Quantas linhas iniciais são varridas à procura do cabeçalho.
const LINHAS_DE_VARREDURA: usize = 10;

/// Cabeçalhos obrigatórios (comparados por nome tokenizado).
const COLUNAS: [(&str, &str); 8] = [
    ("Matrícula", "matricula"),
    ("Nome", "nome"),
    ("Curso", "curso"),
    ("Situação Matrícula", "situacao matricula"),
    ("Sexo", "sexo"),
    ("Nascimento", "nascimento"),
    (
        "Desc_Forma_Ingresso_Matricula",
        "desc forma ingresso matricula",
    ),
    ("Desc_Cota", "desc cota"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaCrua {
    /// Número da linha na planilha (base 1).
    pub linha: usize,
    pub matricula: String,
    pub nome: String,
    pub curso: String,
    pub situacao: String,
    pub sexo: String,
    pub nascimento: String,
    pub forma: String,
    pub cota: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoLido {
    pub titulo: Option<String>,
    pub periodo_do_titulo: Option<Periodo>,
    pub linhas: Vec<LinhaCrua>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroLeitura {
    /// Não é um `.xlsx` legível (ausente, corrompido ou outro formato).
    Arquivo(String),
    SemPlanilha,
    /// Nomes das colunas obrigatórias que não foram encontradas.
    ColunasAusentes(Vec<String>),
}

impl std::fmt::Display for ErroLeitura {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroLeitura::Arquivo(m) => write!(f, "{m}"),
            ErroLeitura::SemPlanilha => write!(f, "arquivo sem planilha"),
            ErroLeitura::ColunasAusentes(c) => {
                write!(f, "colunas obrigatórias ausentes: {}", c.join(", "))
            }
        }
    }
}

pub fn ler_listagem(caminho: &Path) -> Result<ArquivoLido, ErroLeitura> {
    let mut wb: Xlsx<_> = open_workbook(caminho)
        .map_err(|_| ErroLeitura::Arquivo("arquivo não é um .xlsx válido".to_string()))?;
    let nome = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or(ErroLeitura::SemPlanilha)?;
    let range = wb
        .worksheet_range(&nome)
        .map_err(|_| ErroLeitura::Arquivo("planilha ilegível".to_string()))?;
    let linha_inicial = range.start().map(|(r, _)| r as usize).unwrap_or(0);
    let tabela: Vec<Vec<String>> = range
        .rows()
        .map(|r| r.iter().map(celula_para_texto).collect())
        .collect();

    // Cabeçalho: primeira linha, entre as 10 primeiras, com as 8 colunas.
    let mut melhor: Option<(usize, Vec<Option<usize>>)> = None;
    for (i, linha) in tabela.iter().take(LINHAS_DE_VARREDURA).enumerate() {
        let tokens: Vec<String> = linha.iter().map(|c| rotulo_tokenizado(c)).collect();
        let mapa: Vec<Option<usize>> = COLUNAS
            .iter()
            .map(|(_, alvo)| tokens.iter().position(|t| t == alvo))
            .collect();
        let achadas = mapa.iter().flatten().count();
        if achadas == COLUNAS.len() {
            melhor = Some((i, mapa));
            break;
        }
        if achadas
            > melhor
                .as_ref()
                .map_or(0, |(_, m)| m.iter().flatten().count())
        {
            melhor = Some((i, mapa));
        }
    }
    let (i_cab, mapa) = match melhor {
        Some(x) => x,
        None => {
            return Err(ErroLeitura::ColunasAusentes(
                COLUNAS.iter().map(|(n, _)| n.to_string()).collect(),
            ))
        }
    };
    let faltantes: Vec<String> = COLUNAS
        .iter()
        .zip(&mapa)
        .filter(|(_, m)| m.is_none())
        .map(|((n, _), _)| n.to_string())
        .collect();
    if !faltantes.is_empty() {
        return Err(ErroLeitura::ColunasAusentes(faltantes));
    }
    let col: Vec<usize> = mapa.iter().map(|m| m.unwrap()).collect();

    // Título: primeira célula acima do cabeçalho que contém "letivo".
    let mut titulo = None;
    'busca: for linha in tabela.iter().take(i_cab) {
        for c in linha {
            if rotulo_normalizado(c).contains("letivo") {
                titulo = Some(c.trim().to_string());
                break 'busca;
            }
        }
    }
    let periodo_do_titulo = titulo.as_deref().and_then(periodo_no_texto);

    let pega = |linha: &Vec<String>, k: usize| linha.get(col[k]).cloned().unwrap_or_default();
    let linhas = tabela
        .iter()
        .enumerate()
        .skip(i_cab + 1)
        .map(|(i, l)| {
            let cota = pega(l, 7);
            LinhaCrua {
                linha: linha_inicial + i + 1,
                matricula: pega(l, 0),
                nome: pega(l, 1),
                curso: pega(l, 2),
                situacao: pega(l, 3),
                sexo: pega(l, 4),
                nascimento: pega(l, 5),
                forma: pega(l, 6),
                cota: (!cota.trim().is_empty()).then_some(cota),
            }
        })
        .collect();
    Ok(ArquivoLido {
        titulo,
        periodo_do_titulo,
        linhas,
    })
}

/// Procura `AAAA/S` (com espaços opcionais ao redor da barra), S em {1,2}.
fn periodo_no_texto(texto: &str) -> Option<Periodo> {
    let b: Vec<char> = texto.chars().collect();
    let mut i = 0;
    while i + 4 <= b.len() {
        if b[i..i + 4].iter().all(|c| c.is_ascii_digit()) && (i == 0 || !b[i - 1].is_ascii_digit())
        {
            let mut j = i + 4;
            while j < b.len() && b[j].is_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j] == '/' {
                j += 1;
                while j < b.len() && b[j].is_whitespace() {
                    j += 1;
                }
                if j < b.len()
                    && (b[j] == '1' || b[j] == '2')
                    && (j + 1 >= b.len() || !b[j + 1].is_ascii_digit())
                {
                    let ano: i32 = b[i..i + 4].iter().collect::<String>().parse().ok()?;
                    return Periodo::novo(ano, b[j].to_digit(10)? as u8).ok();
                }
            }
        }
        i += 1;
    }
    None
}

fn celula_para_texto(d: &Data) -> String {
    match d {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => float_para_texto(*f),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => serial_para_data(dt.as_f64()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
    }
}

fn float_para_texto(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        f.to_string()
    }
}

/// Serial do Excel (sistema 1900) para `dd/mm/aaaa`; 25569 = 01/01/1970.
fn serial_para_data(serial: f64) -> String {
    let dias = serial.floor() as i64 - 25569;
    // Algoritmo de Howard Hinnant (civil_from_days).
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{d:02}/{m:02}/{y:04}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listagens_cota::fixtures::{
        escrever_listagem_sintetica, escrever_listagem_sintetica_com, LinhaSintetica,
        OpcoesSinteticas,
    };

    fn l(
        m: &'static str,
        nome: &'static str,
        cota: Option<&'static str>,
    ) -> LinhaSintetica<'static> {
        LinhaSintetica {
            matricula: m,
            nome,
            curso: "Curso Teste",
            situacao: "Matriculado",
            sexo: "F",
            nascimento: "01/02/2000",
            forma: "Ampla Concorrência",
            cota,
        }
    }

    fn tmp() -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.xlsx");
        (d, p)
    }

    #[test]
    fn cabecalho_na_linha_3_e_titulo() {
        let (_d, p) = tmp();
        let linhas = [
            l("1", "Ana Teste Um", None),
            l("2", "Beto Teste Dois", Some("Cota Teste")),
        ];
        escrever_listagem_sintetica(&p, Some("Semestre letivo: 2024/1"), &linhas).unwrap();
        let a = ler_listagem(&p).unwrap();
        assert_eq!(a.titulo.as_deref(), Some("Semestre letivo: 2024/1"));
        assert_eq!(
            a.periodo_do_titulo,
            Some(Periodo {
                ano: 2024,
                semestre: 1
            })
        );
        assert_eq!(a.linhas.len(), 2);
        assert_eq!(a.linhas[0].linha, 4);
        assert_eq!(a.linhas[0].nome, "Ana Teste Um");
        assert_eq!(a.linhas[0].cota, None, "Desc_Cota em branco vira None");
        assert_eq!(a.linhas[1].cota.as_deref(), Some("Cota Teste"));
        assert_eq!(a.linhas[1].nascimento, "01/02/2000");
        assert_eq!(a.linhas[1].forma, "Ampla Concorrência");
    }

    #[test]
    fn cabecalho_em_outra_linha_e_colunas_em_outra_ordem() {
        let (_d, p) = tmp();
        let opc = OpcoesSinteticas {
            linha_cabecalho: 7,
            colunas: vec![
                "Nome",
                "Desc_Cota",
                "Matrícula",
                "Curso",
                "Situação Matrícula",
                "Sexo",
                "Nascimento",
                "Desc_Forma_Ingresso_Matricula",
            ],
            matricula_numerica: false,
        };
        escrever_listagem_sintetica_com(
            &p,
            Some("Semestres letivo – 2023 / 2"),
            &[l("9", "Ana Teste Um", Some("C"))],
            &opc,
        )
        .unwrap();
        let a = ler_listagem(&p).unwrap();
        assert_eq!(
            a.periodo_do_titulo,
            Some(Periodo {
                ano: 2023,
                semestre: 2
            })
        );
        assert_eq!(a.linhas.len(), 1);
        assert_eq!(a.linhas[0].matricula, "9");
        assert_eq!(a.linhas[0].nome, "Ana Teste Um");
        assert_eq!(a.linhas[0].cota.as_deref(), Some("C"));
        assert_eq!(a.linhas[0].linha, 8);
    }

    #[test]
    fn titulo_com_travessoes_e_ausente() {
        for (t, esperado) in [
            ("Semestre letivo - 2022/2", Some((2022, 2))),
            ("Semestre letivo — 2021/1", Some((2021, 1))),
            ("Semestre letivo: 2021/3", None),
        ] {
            let (_d, p) = tmp();
            escrever_listagem_sintetica(&p, Some(t), &[l("1", "Ana Teste Um", None)]).unwrap();
            let a = ler_listagem(&p).unwrap();
            assert_eq!(
                a.periodo_do_titulo,
                esperado.map(|(y, s)| Periodo {
                    ano: y,
                    semestre: s
                }),
                "{t}"
            );
        }
        let (_d, p) = tmp();
        escrever_listagem_sintetica(&p, None, &[l("1", "Ana Teste Um", None)]).unwrap();
        let a = ler_listagem(&p).unwrap();
        assert_eq!(a.titulo, None);
        assert_eq!(a.periodo_do_titulo, None);
        assert_eq!(a.linhas.len(), 1);
    }

    #[test]
    fn coluna_obrigatoria_faltando_lista_as_ausentes() {
        let (_d, p) = tmp();
        let opc = OpcoesSinteticas {
            colunas: vec![
                "Matrícula",
                "Nome",
                "Curso",
                "Situação Matrícula",
                "Sexo",
                "Desc_Forma_Ingresso_Matricula",
            ],
            ..OpcoesSinteticas::default()
        };
        escrever_listagem_sintetica_com(&p, None, &[l("1", "Ana Teste Um", None)], &opc).unwrap();
        match ler_listagem(&p) {
            Err(ErroLeitura::ColunasAusentes(c)) => {
                assert_eq!(c, vec!["Nascimento".to_string(), "Desc_Cota".to_string()])
            }
            outro => panic!("esperava ColunasAusentes, veio {outro:?}"),
        }
    }

    #[test]
    fn arquivo_corrompido_ou_inexistente_e_erro() {
        let (_d, p) = tmp();
        std::fs::write(&p, b"isto nao e um xlsx").unwrap();
        assert!(matches!(ler_listagem(&p), Err(ErroLeitura::Arquivo(_))));
        assert!(matches!(
            ler_listagem(&p.with_file_name("nao_existe.xlsx")),
            Err(ErroLeitura::Arquivo(_))
        ));
    }

    #[test]
    fn numeros_viram_texto() {
        let (_d, p) = tmp();
        let opc = OpcoesSinteticas {
            matricula_numerica: true,
            ..OpcoesSinteticas::default()
        };
        escrever_listagem_sintetica_com(&p, None, &[l("20240001", "Ana Teste Um", None)], &opc)
            .unwrap();
        let a = ler_listagem(&p).unwrap();
        assert_eq!(a.linhas[0].matricula, "20240001");
    }

    #[test]
    fn serial_excel_vira_data() {
        assert_eq!(serial_para_data(25569.0), "01/01/1970");
        assert_eq!(serial_para_data(36526.0), "01/01/2000");
        assert_eq!(serial_para_data(45000.5), "15/03/2023");
    }
}
