//! SEP-043: importação das listagens (R3, R4, R16, FR-001–FR-010).
//!
//! Fluxo: classificar arquivos → ler (calamine) → validar linhas →
//! consolidar por matrícula → agrupar por pessoa (em memória) → gravar numa
//! transação única. O nascimento só existe em memória durante o agrupamento.

use super::normalizacao::{nome_normalizado, normalizar_sexo, Sexo};
use super::xlsx::{ArquivoLido, LinhaCrua};
use super::{Data, Periodo};
use crate::error::AppError;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Quantos números de linha de exemplo acompanham cada motivo de rejeição.
const MAX_LINHAS_EXEMPLO: usize = 5;

// ---------------------------------------------------------------- tipos

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArquivoResumo {
    pub nome_arquivo: String,
    pub periodo: String,
    pub linhas_lidas: usize,
    pub linhas_validas: usize,
    pub linhas_rejeitadas: usize,
    pub avisos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArquivoRejeitado {
    pub nome_arquivo: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArquivoIgnorado {
    pub nome_arquivo: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LinhaExemplo {
    pub arquivo: String,
    pub linha: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RejeicaoPorMotivo {
    pub motivo: String,
    pub quantidade: usize,
    pub linhas_exemplo: Vec<LinhaExemplo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListagensImportSummary {
    pub arquivos_lidos: Vec<ArquivoResumo>,
    pub arquivos_rejeitados: Vec<ArquivoRejeitado>,
    pub arquivos_ignorados: Vec<ArquivoIgnorado>,
    pub arquivos_com_aviso: usize,
    pub linhas_lidas: usize,
    pub linhas_validas: usize,
    pub linhas_rejeitadas: usize,
    pub rejeicoes_por_motivo: Vec<RejeicaoPorMotivo>,
    pub matriculas_unicas: usize,
    pub pessoas_agrupadas: usize,
    pub periodos: Vec<String>,
    pub formas_nao_catalogadas: Vec<String>,
    pub substituiu_anterior: bool,
    pub importado_em: String,
}

/// Evento de progresso (só nome de arquivo, nunca caminho nem valores).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Progresso {
    pub fase: String,
    pub arquivo: Option<String>,
    pub arquivos_feitos: usize,
    pub arquivos_total: usize,
}

#[derive(Debug, Default)]
pub struct Classificacao {
    /// Arquivos no padrão, em ordem lexicográfica do caminho, sem períodos repetidos.
    pub candidatos: Vec<(PathBuf, Periodo)>,
    pub ignorados: Vec<ArquivoIgnorado>,
    pub rejeitados: Vec<ArquivoRejeitado>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotivoRejeicao {
    Vazia,
    SemMatricula,
    SemNome,
    SemNascimento,
    NascimentoInvalido,
}

impl MotivoRejeicao {
    pub fn rotulo(self) -> &'static str {
        match self {
            MotivoRejeicao::Vazia => "linha vazia",
            MotivoRejeicao::SemMatricula => "sem matrícula",
            MotivoRejeicao::SemNome => "sem nome",
            MotivoRejeicao::SemNascimento => "sem data de nascimento",
            MotivoRejeicao::NascimentoInvalido => "data de nascimento fora de dd/mm/aaaa válido",
        }
    }
}

/// Linha validada. O nascimento vive só aqui, em memória.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaBruta {
    pub arquivo: String,
    pub linha: usize,
    pub periodo: Periodo,
    pub matricula: String,
    pub nome: String,
    pub curso: String,
    pub situacao: String,
    pub sexo: Sexo,
    pub nascimento: (u16, u8, u8),
    pub forma: String,
    pub cota: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatriculaConsolidada {
    pub matricula: String,
    pub nome: String,
    pub nascimento: (u16, u8, u8),
    pub curso: String,
    pub situacao: String,
    pub sexo: Sexo,
    pub forma: String,
    pub cota: Option<String>,
    pub periodos: BTreeSet<i32>,
    pub periodo_mais_recente: i32,
}

/// Matrícula já desvinculada de nome bruto e nascimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatriculaPlano {
    pub matricula: String,
    pub curso: String,
    pub situacao: String,
    pub sexo: Sexo,
    pub forma: String,
    pub cota: Option<String>,
    pub periodos: BTreeSet<i32>,
    pub periodo_mais_recente: i32,
}

/// Pessoa agrupada: sem nascimento e sem nome bruto (FR-004, R4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PessoaAgrupada {
    pub chave: String,
    pub nome_normalizado: String,
    pub matriculas: Vec<MatriculaPlano>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoGravar {
    pub nome_arquivo: String,
    pub periodo: Periodo,
    pub linhas_lidas: usize,
    pub linhas_validas: usize,
    pub linhas_rejeitadas: usize,
    pub avisos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanoImportacao {
    pub arquivos: Vec<ArquivoGravar>,
    pub pessoas: Vec<PessoaAgrupada>,
    pub importado_em: String,
}

// ------------------------------------------------------------ funções

fn nome_do_arquivo(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `dd/mm/aaaa` estrito (dois dígitos, dois dígitos, quatro dígitos) e válido.
fn parse_nascimento(texto: &str) -> Option<(u16, u8, u8)> {
    let partes: Vec<&str> = texto.split('/').collect();
    if partes.len() != 3 || partes[0].len() != 2 || partes[1].len() != 2 || partes[2].len() != 4 {
        return None;
    }
    if !partes.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (dia, mes, ano): (u8, u8, u16) = (
        partes[0].parse().ok()?,
        partes[1].parse().ok()?,
        partes[2].parse().ok()?,
    );
    Data::novo(ano as i32, mes, dia).map(|d| (d.ano as u16, d.mes, d.dia))
}

/// Pastas são lidas sem recursão; arquivos entram como estão. Ocultos e
/// temporários do Office são descartados em silêncio.
fn expandir_caminhos(caminhos: &[PathBuf]) -> Result<Vec<PathBuf>, AppError> {
    let mut saida = Vec::new();
    for c in caminhos {
        if c.is_dir() {
            let entradas = std::fs::read_dir(c)
                .map_err(|_| AppError::Validation("pasta ilegível".to_string()))?;
            for e in entradas.flatten() {
                let p = e.path();
                let nome = nome_do_arquivo(&p);
                if p.is_file() && !nome.starts_with('.') && !nome.starts_with("~$") {
                    saida.push(p);
                }
            }
        } else if c.is_file() {
            saida.push(c.clone());
        } else {
            return Err(AppError::Validation(
                "pasta ou arquivo inexistente".to_string(),
            ));
        }
    }
    Ok(saida)
}

pub fn periodo_do_nome(nome: &str) -> Option<Periodo> {
    let (base, ext) = nome.rsplit_once('.')?;
    if !ext.eq_ignore_ascii_case("xlsx") {
        return None;
    }
    let resto = base.strip_prefix("listagem_")?;
    let (ano, sem) = resto.split_once('_')?;
    if ano.len() != 4 || !ano.bytes().all(|b| b.is_ascii_digit()) || sem.len() != 1 {
        return None;
    }
    let semestre = sem.parse::<u8>().ok()?;
    Periodo::novo(ano.parse().ok()?, semestre).ok()
}

pub fn classificar_arquivos(caminhos: &[PathBuf]) -> Classificacao {
    let mut ordenados: Vec<&PathBuf> = caminhos.iter().collect();
    ordenados.sort();
    let mut c = Classificacao::default();
    let mut vistos: Vec<Periodo> = Vec::new();
    for caminho in ordenados {
        let nome = nome_do_arquivo(caminho);
        match periodo_do_nome(&nome) {
            None => c.ignorados.push(ArquivoIgnorado {
                nome_arquivo: nome,
                motivo: "nome fora do padrão listagem_AAAA_S.xlsx".to_string(),
            }),
            Some(per) if vistos.contains(&per) => c.rejeitados.push(ArquivoRejeitado {
                nome_arquivo: nome,
                motivo: format!("período duplicado ({})", per.rotulo()),
            }),
            Some(per) => {
                vistos.push(per);
                c.candidatos.push((caminho.clone(), per));
            }
        }
    }
    c
}

/// `Ok(None)` = título coerente; `Ok(Some(aviso))` = aviso; `Err(motivo)` = rejeitar.
pub fn validar_titulo(periodo_nome: Periodo, lido: &ArquivoLido) -> Result<Option<String>, String> {
    match (&lido.titulo, lido.periodo_do_titulo) {
        (None, _) => Ok(Some(
            "título do semestre letivo ausente; valeu o período do nome do arquivo".to_string(),
        )),
        (Some(_), None) => Ok(Some(
            "título sem período reconhecível; valeu o período do nome do arquivo".to_string(),
        )),
        (Some(_), Some(t)) if t == periodo_nome => Ok(None),
        (Some(_), Some(t)) => Err(format!(
            "período do título ({}) diverge do período do nome do arquivo ({})",
            t.rotulo(),
            periodo_nome.rotulo()
        )),
    }
}

pub fn validar_linha(
    linha: &LinhaCrua,
    arquivo: &str,
    periodo: Periodo,
) -> Result<LinhaBruta, MotivoRejeicao> {
    let matricula = linha.matricula.trim();
    let nome = linha.nome.trim();
    let nasc = linha.nascimento.trim();
    let tudo_vazio = matricula.is_empty()
        && nome.is_empty()
        && nasc.is_empty()
        && linha.curso.trim().is_empty()
        && linha.situacao.trim().is_empty()
        && linha.sexo.trim().is_empty()
        && linha.forma.trim().is_empty()
        && linha.cota.as_deref().map_or(true, |c| c.trim().is_empty());
    if tudo_vazio {
        return Err(MotivoRejeicao::Vazia);
    }
    if matricula.is_empty() {
        return Err(MotivoRejeicao::SemMatricula);
    }
    if nome.is_empty() {
        return Err(MotivoRejeicao::SemNome);
    }
    if nasc.is_empty() {
        return Err(MotivoRejeicao::SemNascimento);
    }
    let nascimento = parse_nascimento(nasc).ok_or(MotivoRejeicao::NascimentoInvalido)?;
    Ok(LinhaBruta {
        arquivo: arquivo.to_string(),
        linha: linha.linha,
        periodo,
        matricula: matricula.to_string(),
        nome: nome.to_string(),
        curso: linha.curso.trim().to_string(),
        situacao: linha.situacao.trim().to_string(),
        sexo: normalizar_sexo(&linha.sexo),
        nascimento,
        forma: linha.forma.trim().to_string(),
        cota: linha
            .cota
            .as_ref()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty()),
    })
}

pub fn agregar_rejeicoes(rejeitadas: &[(String, usize, MotivoRejeicao)]) -> Vec<RejeicaoPorMotivo> {
    let mut motivos: Vec<MotivoRejeicao> = rejeitadas.iter().map(|r| r.2).collect();
    motivos.sort();
    motivos.dedup();
    motivos
        .into_iter()
        .map(|m| {
            let do_motivo: Vec<_> = rejeitadas.iter().filter(|r| r.2 == m).collect();
            RejeicaoPorMotivo {
                motivo: m.rotulo().to_string(),
                quantidade: do_motivo.len(),
                linhas_exemplo: do_motivo
                    .iter()
                    .take(MAX_LINHAS_EXEMPLO)
                    .map(|r| LinhaExemplo {
                        arquivo: r.0.clone(),
                        linha: r.1,
                    })
                    .collect(),
            }
        })
        .collect()
}

pub fn consolidar_por_matricula(linhas: Vec<LinhaBruta>) -> Vec<MatriculaConsolidada> {
    use std::collections::BTreeMap;
    let mut mapa: BTreeMap<String, MatriculaConsolidada> = BTreeMap::new();
    // Ordem de processamento determinística: período asc, depois arquivo/linha.
    let mut linhas = linhas;
    linhas.sort_by(|a, b| (a.periodo, &a.arquivo, a.linha).cmp(&(b.periodo, &b.arquivo, b.linha)));
    for l in linhas {
        let ordem = l.periodo.ordem();
        match mapa.get_mut(&l.matricula) {
            Some(m) => {
                m.periodos.insert(ordem);
                if ordem >= m.periodo_mais_recente {
                    m.periodo_mais_recente = ordem;
                    m.nome = l.nome;
                    m.nascimento = l.nascimento;
                    m.curso = l.curso;
                    m.situacao = l.situacao;
                    m.sexo = l.sexo;
                    m.forma = l.forma;
                    m.cota = l.cota;
                }
            }
            None => {
                mapa.insert(
                    l.matricula.clone(),
                    MatriculaConsolidada {
                        matricula: l.matricula,
                        nome: l.nome,
                        nascimento: l.nascimento,
                        curso: l.curso,
                        situacao: l.situacao,
                        sexo: l.sexo,
                        forma: l.forma,
                        cota: l.cota,
                        periodos: [ordem].into_iter().collect(),
                        periodo_mais_recente: ordem,
                    },
                );
            }
        }
    }
    mapa.into_values().collect()
}

pub fn agrupar_pessoas(matriculas: Vec<MatriculaConsolidada>) -> Vec<PessoaAgrupada> {
    use std::collections::BTreeMap;
    // Chave de agrupamento (nome normalizado, nascimento) — descartada ao fim.
    type Grupos = BTreeMap<(String, (u16, u8, u8)), Vec<MatriculaPlano>>;
    let mut grupos: Grupos = BTreeMap::new();
    for m in matriculas {
        let chave = (nome_normalizado(&m.nome), m.nascimento);
        grupos.entry(chave).or_default().push(MatriculaPlano {
            matricula: m.matricula,
            curso: m.curso,
            situacao: m.situacao,
            sexo: m.sexo,
            forma: m.forma,
            cota: m.cota,
            periodos: m.periodos,
            periodo_mais_recente: m.periodo_mais_recente,
        });
    }
    let mut pessoas: Vec<(String, Vec<MatriculaPlano>)> = grupos
        .into_iter()
        .map(|((nome, _), mut ms)| {
            ms.sort_by(|a, b| a.matricula.cmp(&b.matricula));
            (nome, ms)
        })
        .collect();
    pessoas.sort_by(|a, b| (&a.0, &a.1[0].matricula).cmp(&(&b.0, &b.1[0].matricula)));
    pessoas
        .into_iter()
        .enumerate()
        .map(|(i, (nome, matriculas))| PessoaAgrupada {
            chave: format!("P{:06}", i + 1),
            nome_normalizado: nome,
            matriculas,
        })
        .collect()
}

pub fn gravar(conn: &Connection, plano: &PlanoImportacao) -> Result<(), AppError> {
    // Apagamento seguro: os bytes antigos não podem sobrar no arquivo (R16).
    conn.pragma_update(None, "secure_delete", "ON")?;
    let tx = conn.unchecked_transaction()?;
    for tabela in crate::registry::listagens_cota_tables() {
        tx.execute(&format!("DELETE FROM {tabela}"), [])?;
    }
    for a in &plano.arquivos {
        tx.execute(
            "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
             linhas_rejeitadas, avisos_json, importado_em) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            rusqlite::params![
                a.nome_arquivo,
                a.periodo.ano,
                a.periodo.semestre,
                a.linhas_lidas as i64,
                a.linhas_validas as i64,
                a.linhas_rejeitadas as i64,
                serde_json::to_string(&a.avisos).unwrap_or_else(|_| "[]".to_string()),
                plano.importado_em,
            ],
        )?;
    }
    for (i, pessoa) in plano.pessoas.iter().enumerate() {
        let id = i as i64 + 1;
        tx.execute(
            "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1,?2,?3)",
            rusqlite::params![id, pessoa.chave, pessoa.nome_normalizado],
        )?;
        for m in &pessoa.matriculas {
            tx.execute(
                "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                 forma_ingresso, cota, periodo_mais_recente) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                rusqlite::params![
                    m.matricula,
                    id,
                    m.curso,
                    m.situacao,
                    m.sexo.as_str(),
                    m.forma,
                    m.cota,
                    m.periodo_mais_recente,
                ],
            )?;
            for per in &m.periodos {
                tx.execute(
                    "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1,?2)",
                    rusqlite::params![m.matricula, per],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn importar(
    conn: &Connection,
    caminhos: &[PathBuf],
    progresso: impl FnMut(Progresso),
) -> Result<ListagensImportSummary, AppError> {
    let mut progresso = progresso;
    if caminhos.is_empty() {
        return Err(AppError::Validation(
            "nenhuma pasta ou arquivo informado".to_string(),
        ));
    }
    let arquivos = expandir_caminhos(caminhos)?;
    let classe = classificar_arquivos(&arquivos);
    let total = classe.candidatos.len();
    let mut ignorados = classe.ignorados;
    let mut rejeitados = classe.rejeitados;

    let mut lidos: Vec<ArquivoResumo> = Vec::new();
    let mut gravar_arquivos: Vec<ArquivoGravar> = Vec::new();
    let mut brutas: Vec<LinhaBruta> = Vec::new();
    let mut rejeicoes: Vec<(String, usize, MotivoRejeicao)> = Vec::new();

    for (i, (caminho, periodo)) in classe.candidatos.iter().enumerate() {
        let nome = nome_do_arquivo(caminho);
        progresso(Progresso {
            fase: "lendo".into(),
            arquivo: Some(nome.clone()),
            arquivos_feitos: i,
            arquivos_total: total,
        });
        let lido = match super::xlsx::ler_listagem(caminho) {
            Ok(l) => l,
            Err(e) => {
                rejeitados.push(ArquivoRejeitado {
                    nome_arquivo: nome,
                    motivo: e.to_string(),
                });
                continue;
            }
        };
        let mut avisos = Vec::new();
        match validar_titulo(*periodo, &lido) {
            Ok(Some(aviso)) => avisos.push(aviso),
            Ok(None) => {}
            Err(motivo) => {
                rejeitados.push(ArquivoRejeitado {
                    nome_arquivo: nome,
                    motivo,
                });
                continue;
            }
        }
        let (mut validas, mut rej) = (0usize, 0usize);
        for crua in &lido.linhas {
            match validar_linha(crua, &nome, *periodo) {
                Ok(b) => {
                    validas += 1;
                    brutas.push(b);
                }
                Err(m) => {
                    rej += 1;
                    rejeicoes.push((nome.clone(), crua.linha, m));
                }
            }
        }
        if validas == 0 {
            avisos.push("nenhuma linha válida no arquivo".to_string());
        }
        gravar_arquivos.push(ArquivoGravar {
            nome_arquivo: nome.clone(),
            periodo: *periodo,
            linhas_lidas: lido.linhas.len(),
            linhas_validas: validas,
            linhas_rejeitadas: rej,
            avisos: avisos.clone(),
        });
        lidos.push(ArquivoResumo {
            nome_arquivo: nome,
            periodo: periodo.rotulo(),
            linhas_lidas: lido.linhas.len(),
            linhas_validas: validas,
            linhas_rejeitadas: rej,
            avisos,
        });
    }
    if gravar_arquivos.is_empty() {
        return Err(AppError::Validation(
            "nenhum arquivo de listagem válido foi encontrado; a base anterior foi mantida"
                .to_string(),
        ));
    }

    progresso(Progresso {
        fase: "consolidando".into(),
        arquivo: None,
        arquivos_feitos: total,
        arquivos_total: total,
    });
    let consolidadas = consolidar_por_matricula(brutas);
    let formas_nao_catalogadas = {
        let formas: Vec<&str> = consolidadas.iter().map(|m| m.forma.as_str()).collect();
        super::regras::formas_nao_catalogadas(&formas)
    };
    let matriculas_unicas = consolidadas.len();
    let pessoas = agrupar_pessoas(consolidadas);
    let pessoas_agrupadas = pessoas.len();
    let importado_em = super::agora_iso();
    let substituiu_anterior: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM lc_arquivos)", [], |r| r.get(0))?;
    let mut periodos: Vec<Periodo> = gravar_arquivos.iter().map(|a| a.periodo).collect();
    periodos.sort();

    progresso(Progresso {
        fase: "gravando".into(),
        arquivo: None,
        arquivos_feitos: total,
        arquivos_total: total,
    });
    gravar(
        conn,
        &PlanoImportacao {
            arquivos: gravar_arquivos,
            pessoas,
            importado_em: importado_em.clone(),
        },
    )?;
    progresso(Progresso {
        fase: "concluido".into(),
        arquivo: None,
        arquivos_feitos: total,
        arquivos_total: total,
    });

    ignorados.sort_by(|a, b| a.nome_arquivo.cmp(&b.nome_arquivo));
    Ok(ListagensImportSummary {
        arquivos_com_aviso: lidos.iter().filter(|a| !a.avisos.is_empty()).count(),
        linhas_lidas: lidos.iter().map(|a| a.linhas_lidas).sum(),
        linhas_validas: lidos.iter().map(|a| a.linhas_validas).sum(),
        linhas_rejeitadas: lidos.iter().map(|a| a.linhas_rejeitadas).sum(),
        arquivos_lidos: lidos,
        arquivos_rejeitados: rejeitados,
        arquivos_ignorados: ignorados,
        rejeicoes_por_motivo: agregar_rejeicoes(&rejeicoes),
        matriculas_unicas,
        pessoas_agrupadas,
        periodos: periodos.into_iter().map(Periodo::rotulo).collect(),
        formas_nao_catalogadas,
        substituiu_anterior,
        importado_em,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn p(a: i32, s: u8) -> Periodo {
        Periodo {
            ano: a,
            semestre: s,
        }
    }

    mod nomes {
        use super::*;
        use crate::listagens_cota::xlsx::ArquivoLido;

        #[test]
        fn periodo_do_nome_segue_o_padrao() {
            assert_eq!(periodo_do_nome("listagem_2024_1.xlsx"), Some(p(2024, 1)));
            assert_eq!(periodo_do_nome("listagem_2023_2.XLSX"), Some(p(2023, 2)));
            assert_eq!(periodo_do_nome("listagem_2024_3.xlsx"), None);
            assert_eq!(periodo_do_nome("listagem_2024_0.xlsx"), None);
            assert_eq!(periodo_do_nome("listagem_24_1.xlsx"), None);
            assert_eq!(periodo_do_nome("dados.xlsx"), None);
            assert_eq!(periodo_do_nome("listagem_2024_1.csv"), None);
            assert_eq!(periodo_do_nome("x_listagem_2024_1.xlsx"), None);
            assert_eq!(periodo_do_nome("listagem_2024_1.xlsx.bak"), None);
        }

        #[test]
        fn classificar_separa_ignorados_e_duplicados() {
            let caminhos: Vec<PathBuf> = [
                "/x/b/listagem_2024_1.xlsx",
                "/x/a/listagem_2024_1.xlsx",
                "/x/listagem_2024_2.xlsx",
                "/x/dados.xlsx",
                "/x/listagem_2024_3.xlsx",
                "/x/leia.csv",
            ]
            .iter()
            .map(PathBuf::from)
            .collect();
            let c = classificar_arquivos(&caminhos);
            let cand: Vec<_> = c
                .candidatos
                .iter()
                .map(|(p, _)| p.to_str().unwrap())
                .collect();
            assert_eq!(
                cand,
                vec!["/x/a/listagem_2024_1.xlsx", "/x/listagem_2024_2.xlsx"]
            );
            assert_eq!(
                c.rejeitados.len(),
                1,
                "segundo 2024/1 em ordem lexicográfica"
            );
            assert!(c.rejeitados[0].motivo.contains("duplicado"));
            let ign: Vec<_> = c
                .ignorados
                .iter()
                .map(|i| i.nome_arquivo.as_str())
                .collect();
            assert_eq!(ign, vec!["dados.xlsx", "leia.csv", "listagem_2024_3.xlsx"]);
            assert!(c.ignorados.iter().all(|i| !i.motivo.is_empty()));
        }

        fn lido(titulo: Option<&str>, per: Option<Periodo>) -> ArquivoLido {
            ArquivoLido {
                titulo: titulo.map(String::from),
                periodo_do_titulo: per,
                linhas: vec![],
            }
        }

        #[test]
        fn titulo_ausente_avisa_divergente_rejeita_o_nome_manda() {
            assert_eq!(
                validar_titulo(
                    p(2024, 1),
                    &lido(Some("Semestre letivo 2024/1"), Some(p(2024, 1)))
                ),
                Ok(None)
            );
            assert!(matches!(
                validar_titulo(p(2024, 1), &lido(None, None)),
                Ok(Some(_))
            ));
            let r = validar_titulo(
                p(2024, 1),
                &lido(Some("Semestre letivo 2023/2"), Some(p(2023, 2))),
            );
            assert!(r.is_err());
            // título sem período reconhecível: aviso, não rejeição
            assert!(matches!(
                validar_titulo(p(2024, 1), &lido(Some("Semestre letivo"), None)),
                Ok(Some(_))
            ));
        }
    }

    mod linhas {
        use super::*;

        fn crua() -> LinhaCrua {
            LinhaCrua {
                linha: 4,
                matricula: "1001".into(),
                nome: "Ana Teste Um".into(),
                curso: "Curso Teste".into(),
                situacao: "Matriculado".into(),
                sexo: "feminino".into(),
                nascimento: "29/02/2000".into(),
                forma: "Ampla Concorrência".into(),
                cota: Some("Cota Teste".into()),
            }
        }

        #[test]
        fn linha_valida_vira_bruta() {
            let b = validar_linha(&crua(), "listagem_2024_1.xlsx", p(2024, 1)).unwrap();
            assert_eq!(b.matricula, "1001");
            assert_eq!(b.sexo, Sexo::F);
            assert_eq!(b.nascimento, (2000, 2, 29));
            assert_eq!(b.cota.as_deref(), Some("Cota Teste"));
            assert_eq!(b.linha, 4);
            assert_eq!(b.periodo, p(2024, 1));
            let mut c = crua();
            c.cota = None;
            assert_eq!(validar_linha(&c, "a", p(2024, 1)).unwrap().cota, None);
        }

        #[test]
        fn rejeita_com_motivo() {
            let r = |f: &dyn Fn(&mut LinhaCrua)| {
                let mut c = crua();
                f(&mut c);
                validar_linha(&c, "a", p(2024, 1)).unwrap_err()
            };
            assert_eq!(
                r(&|c| {
                    *c = LinhaCrua {
                        linha: 9,
                        matricula: "".into(),
                        nome: " ".into(),
                        curso: "".into(),
                        situacao: "".into(),
                        sexo: "".into(),
                        nascimento: "".into(),
                        forma: "".into(),
                        cota: None,
                    }
                }),
                MotivoRejeicao::Vazia
            );
            assert_eq!(
                r(&|c| c.matricula = "".into()),
                MotivoRejeicao::SemMatricula
            );
            assert_eq!(r(&|c| c.nome = "  ".into()), MotivoRejeicao::SemNome);
            assert_eq!(
                r(&|c| c.nascimento = "".into()),
                MotivoRejeicao::SemNascimento
            );
            assert_eq!(
                r(&|c| c.nascimento = "31/02/2000".into()),
                MotivoRejeicao::NascimentoInvalido
            );
            assert_eq!(
                r(&|c| c.nascimento = "2000-01-01".into()),
                MotivoRejeicao::NascimentoInvalido
            );
            assert_eq!(
                r(&|c| c.nascimento = "1/1/2000".into()),
                MotivoRejeicao::NascimentoInvalido
            );
            assert_eq!(
                r(&|c| c.nascimento = "29/02/2001".into()),
                MotivoRejeicao::NascimentoInvalido
            );
            // sexo desconhecido não rejeita: vira N
            let mut c = crua();
            c.sexo = "?".into();
            assert_eq!(validar_linha(&c, "a", p(2024, 1)).unwrap().sexo, Sexo::N);
        }

        #[test]
        fn agrega_rejeicoes_so_com_numeros_de_linha() {
            let rej = vec![
                ("a.xlsx".to_string(), 5, MotivoRejeicao::SemNome),
                ("a.xlsx".to_string(), 7, MotivoRejeicao::SemNome),
                ("b.xlsx".to_string(), 4, MotivoRejeicao::Vazia),
                ("b.xlsx".to_string(), 11, MotivoRejeicao::SemNome),
                ("b.xlsx".to_string(), 12, MotivoRejeicao::SemNome),
                ("b.xlsx".to_string(), 13, MotivoRejeicao::SemNome),
                ("b.xlsx".to_string(), 14, MotivoRejeicao::SemNome),
                ("b.xlsx".to_string(), 15, MotivoRejeicao::SemNome),
            ];
            let ag = agregar_rejeicoes(&rej);
            assert_eq!(ag.len(), 2);
            let nome = ag
                .iter()
                .find(|a| a.motivo == MotivoRejeicao::SemNome.rotulo())
                .unwrap();
            assert_eq!(nome.quantidade, 7);
            assert_eq!(nome.linhas_exemplo.len(), MAX_LINHAS_EXEMPLO);
            assert_eq!(
                nome.linhas_exemplo[0],
                LinhaExemplo {
                    arquivo: "a.xlsx".into(),
                    linha: 5
                }
            );
            let vazia = ag
                .iter()
                .find(|a| a.motivo == MotivoRejeicao::Vazia.rotulo())
                .unwrap();
            assert_eq!(vazia.quantidade, 1);
            assert!(agregar_rejeicoes(&[]).is_empty());
        }
    }

    fn bruta(
        m: &str,
        nome: &str,
        nasc: (u16, u8, u8),
        per: Periodo,
        curso: &str,
        cota: Option<&str>,
    ) -> LinhaBruta {
        LinhaBruta {
            arquivo: format!("listagem_{}_{}.xlsx", per.ano, per.semestre),
            linha: 4,
            periodo: per,
            matricula: m.into(),
            nome: nome.into(),
            curso: curso.into(),
            situacao: "Matriculado".into(),
            sexo: Sexo::F,
            nascimento: nasc,
            forma: "Ampla Concorrência".into(),
            cota: cota.map(String::from),
        }
    }

    mod consolidacao {
        use super::*;

        #[test]
        fn mesma_matricula_em_tres_periodos_vira_um_registro() {
            let ls = vec![
                bruta(
                    "1",
                    "Ana Teste Um",
                    (2000, 1, 1),
                    p(2024, 1),
                    "Curso A",
                    Some("Cota X"),
                ),
                bruta(
                    "1",
                    "Ana Teste Um",
                    (2000, 1, 1),
                    p(2024, 2),
                    "Curso A",
                    Some("Cota X"),
                ),
                bruta(
                    "1",
                    "Ana Teste Um",
                    (2000, 1, 1),
                    p(2025, 1),
                    "Curso B",
                    None,
                ),
            ];
            let c = consolidar_por_matricula(ls);
            assert_eq!(c.len(), 1);
            assert_eq!(
                c[0].periodos.iter().copied().collect::<Vec<_>>(),
                vec![4048, 4049, 4050]
            );
            assert_eq!(c[0].periodo_mais_recente, 4050);
            assert_eq!(c[0].curso, "Curso B", "prevalece o período mais recente");
            assert_eq!(c[0].cota, None, "inclusive a cota passar a None");
        }

        #[test]
        fn ordem_de_entrada_nao_importa() {
            let a = bruta(
                "1",
                "Ana Teste Um",
                (2000, 1, 1),
                p(2024, 1),
                "Curso A",
                Some("X"),
            );
            let b = bruta(
                "1",
                "Ana Teste Um",
                (2000, 1, 2),
                p(2025, 1),
                "Curso B",
                None,
            );
            let c = bruta(
                "2",
                "Beto Teste Dois",
                (1999, 5, 5),
                p(2024, 2),
                "Curso C",
                None,
            );
            let r1 = consolidar_por_matricula(vec![a.clone(), b.clone(), c.clone()]);
            let r2 = consolidar_por_matricula(vec![c, b, a]);
            assert_eq!(r1, r2);
            assert_eq!(r1.len(), 2);
            assert_eq!(
                r1[0].nascimento,
                (2000, 1, 2),
                "nascimento do período mais recente"
            );
        }
    }

    mod agrupamento {
        use super::*;

        fn cons(m: &str, nome: &str, nasc: (u16, u8, u8)) -> MatriculaConsolidada {
            consolidar_por_matricula(vec![bruta(m, nome, nasc, p(2024, 1), "Curso A", None)])
                .remove(0)
        }

        #[test]
        fn duas_matriculas_mesma_pessoa() {
            let g = agrupar_pessoas(vec![
                cons("1", "José da Conceição", (2000, 1, 1)),
                cons("2", "JOSE DA CONCEICAO ", (2000, 1, 1)),
            ]);
            assert_eq!(g.len(), 1);
            assert_eq!(g[0].matriculas.len(), 2);
            assert_eq!(g[0].nome_normalizado, "jose conceicao");
        }

        #[test]
        fn homonimos_com_nascimentos_diferentes_sao_duas_pessoas() {
            let g = agrupar_pessoas(vec![
                cons("1", "Ana Teste Um", (2000, 1, 1)),
                cons("2", "Ana Teste Um", (2001, 1, 1)),
            ]);
            assert_eq!(g.len(), 2);
        }

        #[test]
        fn chaves_sequenciais_e_estaveis() {
            let entrada = vec![
                cons("30", "Carla Teste Tres", (1990, 3, 3)),
                cons("10", "Ana Teste Um", (2000, 1, 1)),
                cons("20", "Ana Teste Um", (2001, 1, 1)),
                cons("11", "Ana Teste Um", (2000, 1, 1)),
            ];
            let a = agrupar_pessoas(entrada.clone());
            let mut embaralhada = entrada;
            embaralhada.reverse();
            let b = agrupar_pessoas(embaralhada);
            assert_eq!(a, b);
            let chaves: Vec<_> = a.iter().map(|x| x.chave.as_str()).collect();
            assert_eq!(chaves, vec!["P000001", "P000002", "P000003"]);
            // ordenado por (nome_normalizado, menor matrícula)
            assert_eq!(
                a[0].matriculas
                    .iter()
                    .map(|m| m.matricula.as_str())
                    .collect::<Vec<_>>(),
                vec!["10", "11"]
            );
            assert_eq!(a[1].matriculas[0].matricula, "20");
            assert_eq!(a[2].nome_normalizado, "carla teste tres");
        }
    }

    mod gravacao {
        use super::*;

        fn plano(pessoas: Vec<PessoaAgrupada>) -> PlanoImportacao {
            PlanoImportacao {
                arquivos: vec![ArquivoGravar {
                    nome_arquivo: "listagem_2024_1.xlsx".into(),
                    periodo: p(2024, 1),
                    linhas_lidas: 3,
                    linhas_validas: 2,
                    linhas_rejeitadas: 1,
                    avisos: vec!["aviso sem valores".into()],
                }],
                pessoas,
                importado_em: "2026-01-01T00:00:00Z".into(),
            }
        }

        fn pessoa(chave: &str, nome: &str, matriculas: &[&str]) -> PessoaAgrupada {
            PessoaAgrupada {
                chave: chave.into(),
                nome_normalizado: nome.into(),
                matriculas: matriculas
                    .iter()
                    .map(|m| MatriculaPlano {
                        matricula: m.to_string(),
                        curso: "Curso A".into(),
                        situacao: "Matriculado".into(),
                        sexo: Sexo::M,
                        forma: "Ampla Concorrência".into(),
                        cota: Some("Cota Teste".into()),
                        periodos: [4048, 4049].into_iter().collect(),
                        periodo_mais_recente: 4049,
                    })
                    .collect(),
            }
        }

        fn conta(conn: &Connection, t: &str) -> i64 {
            conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap()
        }

        #[test]
        fn grava_e_reimportar_substitui_sem_duplicar() {
            let conn = db::open_in_memory().unwrap();
            let pl = plano(vec![
                pessoa("P000001", "ana teste um", &["1", "2"]),
                pessoa("P000002", "beto teste dois", &["3"]),
            ]);
            gravar(&conn, &pl).unwrap();
            gravar(&conn, &pl).unwrap();
            assert_eq!(conta(&conn, "lc_arquivos"), 1);
            assert_eq!(conta(&conn, "lc_pessoas"), 2);
            assert_eq!(conta(&conn, "lc_matriculas"), 3);
            assert_eq!(conta(&conn, "lc_matricula_periodos"), 6);
            let (per, sexo, cota): (i64, String, Option<String>) = conn
                .query_row("SELECT periodo_mais_recente, sexo, cota FROM lc_matriculas WHERE matricula='1'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            assert_eq!(
                (per, sexo.as_str(), cota.as_deref()),
                (4049, "M", Some("Cota Teste"))
            );
            let nomes: Vec<String> = conn
                .prepare("SELECT nome_normalizado FROM lc_pessoas ORDER BY id")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            assert_eq!(nomes, vec!["ana teste um", "beto teste dois"]);
        }

        #[test]
        fn erro_no_meio_preserva_a_base_anterior() {
            let conn = db::open_in_memory().unwrap();
            gravar(
                &conn,
                &plano(vec![pessoa("P000001", "ana teste um", &["1"])]),
            )
            .unwrap();
            // matrícula "9" repetida em duas pessoas viola a PK no meio da gravação
            let ruim = plano(vec![
                pessoa("P000001", "x", &["9"]),
                pessoa("P000002", "y", &["9"]),
            ]);
            assert!(gravar(&conn, &ruim).is_err());
            assert_eq!(conta(&conn, "lc_pessoas"), 1);
            let nome: String = conn
                .query_row("SELECT nome_normalizado FROM lc_pessoas", [], |r| r.get(0))
                .unwrap();
            assert_eq!(nome, "ana teste um");
            assert_eq!(conta(&conn, "lc_matriculas"), 1);
            assert_eq!(conta(&conn, "lc_arquivos"), 1);
        }
    }
}
