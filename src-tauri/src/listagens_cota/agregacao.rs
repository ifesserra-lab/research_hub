//! SEP-043: classificação dos bolsistas vinculados e agregação em T1/T2/T3/D
//! (data-model §2.6, §3.3). Nenhum dado pessoal sai daqui: só contagens.

use super::bolsistas::{
    bolsistas_do_banco, Bolsista, ExtracaoBolsistas, FiltroTipoBolsa, TipoBolsa,
};
use super::cruzamento::{
    calcular_cobertura, carregar_indice, cruzar, Cobertura, IndicePessoas, SituacaoVinculo,
};
use super::normalizacao::Sexo;
use super::regras::{
    chave_forma, classificar_cota, divergencia, forma_canonica, macrocategoria, ClasseCota,
    FormaCanonica, Macrocategoria,
};
use super::supressao::{
    aplicar_supressao, construir_sistema, CelulaId, DadosRecorte, EstadoCelula, ResultadoSupressao,
    Tabela, Valores, LINHA_COTISTA, TOTAL,
};
use super::{limiar_efetivo, Data, Periodo};
use crate::error::AppError;
use serde::Serialize;
use std::collections::BTreeMap;

/// Entrada única da agregação. Não sai do núcleo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classificado {
    pub person_id: i64,
    pub tipo: TipoBolsa,
    pub classe: ClasseCota,
    pub macro_cat: Option<Macrocategoria>,
    pub forma: FormaCanonica,
    pub sexo: Sexo,
    pub divergente: bool,
}

pub const SEXOS: [Sexo; 3] = [Sexo::F, Sexo::M, Sexo::N];
pub const CLASSES: [ClasseCota; 3] = [
    ClasseCota::Cotista,
    ClasseCota::NaoCotista,
    ClasseCota::NaoInformado,
];
pub const MACROS: [Macrocategoria; 5] = [
    Macrocategoria::PcD,
    Macrocategoria::Ppi,
    Macrocategoria::EscolaPublicaRenda,
    Macrocategoria::EscolaPublica,
    Macrocategoria::Outras,
];

/// Contagens de um recorte, sem supressão.
#[derive(Debug, Clone, PartialEq)]
pub struct AgregadosBrutos {
    pub filtro: FiltroTipoBolsa,
    pub cobertura: Cobertura,
    /// `[classe em CLASSES][sexo em SEXOS]`.
    pub t1: [[u32; 3]; 3],
    /// `[macro em MACROS][sexo em SEXOS]`.
    pub t2: [[u32; 3]; 5],
    /// Formas presentes em "todas" (ordenadas por chave), contagem no recorte.
    pub t3: Vec<(FormaCanonica, u32)>,
    pub divergentes: u32,
}

impl AgregadosBrutos {
    pub fn t1_total_linha(&self, i: usize) -> u32 {
        self.t1[i].iter().sum()
    }
    pub fn t1_total_coluna(&self, j: usize) -> u32 {
        self.t1.iter().map(|l| l[j]).sum()
    }
    pub fn t1_total_geral(&self) -> u32 {
        self.t1.iter().flatten().sum()
    }
    pub fn t2_total_linha(&self, i: usize) -> u32 {
        self.t2[i].iter().sum()
    }
    /// Igual à linha "Cotista" de T1.
    pub fn t2_total_coluna(&self, j: usize) -> u32 {
        self.t2.iter().map(|l| l[j]).sum()
    }
    pub fn t2_total_geral(&self) -> u32 {
        self.t2.iter().flatten().sum()
    }
    pub fn t3_total(&self) -> u32 {
        self.t3.iter().map(|(_, n)| n).sum()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Celula {
    pub valor: Option<u32>,
    pub exibicao: String,
    pub estado: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinhaAgregada {
    pub rotulo: String,
    pub celulas: Vec<Celula>,
    pub total: Celula,
}

/// T3 não tem colunas internas: `celulas` fica vazio e `total` leva a contagem.
#[derive(Debug, Clone, Serialize)]
pub struct TabelaAgregada {
    pub titulo: String,
    pub colunas: Vec<String>,
    pub linhas: Vec<LinhaAgregada>,
    pub total_colunas: Vec<Celula>,
    pub total_geral: Celula,
    pub insuficiente: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CotaSexoView {
    pub filtro: String,
    pub limiar: u32,
    pub estado: String,
    pub cobertura: Cobertura,
    pub divergencia: Celula,
    pub resposta_principal: TabelaAgregada,
    pub macrocategorias: TabelaAgregada,
    pub formas_ingresso: TabelaAgregada,
    pub legenda: Vec<String>,
}

fn classificar_com_indice(
    indice: &IndicePessoas,
    bolsistas: &[Bolsista],
    resultados: &[(i64, SituacaoVinculo)],
) -> Vec<Classificado> {
    // Rótulo de exibição único por forma, calculado sobre todos os vinculados.
    let mut brutas: Vec<&str> = Vec::new();
    for (_, s) in resultados {
        if let SituacaoVinculo::Vinculado {
            pessoa_id,
            matricula_considerada,
            ..
        } = s
        {
            if let Some(m) = indice.pessoas.get(pessoa_id).and_then(|p| {
                p.matriculas
                    .iter()
                    .find(|m| &m.matricula == matricula_considerada)
            }) {
                brutas.push(&m.forma);
            }
        }
    }
    let canonicas: BTreeMap<String, FormaCanonica> = forma_canonica(&brutas)
        .into_iter()
        .map(|f| (f.chave.clone(), f))
        .collect();
    let tipos: BTreeMap<i64, TipoBolsa> = bolsistas.iter().map(|b| (b.person_id, b.tipo)).collect();

    let mut saida = Vec::new();
    for (person_id, s) in resultados {
        let SituacaoVinculo::Vinculado {
            pessoa_id,
            matricula_considerada,
            ..
        } = s
        else {
            continue;
        };
        let Some(m) = indice.pessoas.get(pessoa_id).and_then(|p| {
            p.matriculas
                .iter()
                .find(|m| &m.matricula == matricula_considerada)
        }) else {
            continue;
        };
        let classe = classificar_cota(m.cota.as_deref(), &m.forma);
        saida.push(Classificado {
            person_id: *person_id,
            tipo: tipos
                .get(person_id)
                .copied()
                .unwrap_or(TipoBolsa::Voluntaria),
            classe,
            macro_cat: (classe == ClasseCota::Cotista)
                .then(|| macrocategoria(m.cota.as_deref().unwrap_or(""))),
            forma: canonicas[&chave_forma(&m.forma)].clone(),
            sexo: m.sexo,
            divergente: divergencia(m.cota.as_deref(), &m.forma),
        });
    }
    saida
}

/// Classifica os bolsistas vinculados (todos os tipos; o recorte é aplicado
/// depois). Recebe também `bolsistas` para conhecer o tipo de bolsa.
pub fn classificar_vinculados(
    conn: &rusqlite::Connection,
    bolsistas: &[Bolsista],
    resultados: &[(i64, SituacaoVinculo)],
) -> Result<Vec<Classificado>, AppError> {
    Ok(classificar_com_indice(
        &carregar_indice(conn)?,
        bolsistas,
        resultados,
    ))
}

fn idx<T: PartialEq + Copy>(lista: &[T], x: T) -> usize {
    lista.iter().position(|y| *y == x).unwrap_or(0)
}

pub fn agregados_brutos(
    classificados: &[Classificado],
    cobertura: &Cobertura,
    filtro: FiltroTipoBolsa,
) -> AgregadosBrutos {
    let mut a = AgregadosBrutos {
        filtro,
        cobertura: cobertura.clone(),
        t1: [[0; 3]; 3],
        t2: [[0; 3]; 5],
        t3: Vec::new(),
        divergentes: 0,
    };
    let mut formas: BTreeMap<String, (FormaCanonica, u32)> = BTreeMap::new();
    for c in classificados {
        let entrada = formas
            .entry(c.forma.chave.clone())
            .or_insert_with(|| (c.forma.clone(), 0));
        if !filtro.admite(c.tipo) {
            continue;
        }
        entrada.1 += 1;
        let j = idx(&SEXOS, c.sexo);
        a.t1[idx(&CLASSES, c.classe)][j] += 1;
        if let Some(m) = c.macro_cat {
            a.t2[idx(&MACROS, m)][j] += 1;
        }
        if c.divergente {
            a.divergentes += 1;
        }
    }
    a.t3 = formas.into_values().collect();
    a
}

/// Milhar com ponto (pt-BR).
pub fn formatar_numero(n: u32) -> String {
    let digitos = n.to_string();
    let mut saida = String::new();
    for (i, ch) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i) % 3 == 0 {
            saida.push('.');
        }
        saida.push(ch);
    }
    saida
}

fn rotulo_sexo(s: Sexo) -> &'static str {
    match s {
        Sexo::F => "Feminino",
        Sexo::M => "Masculino",
        Sexo::N => "Não informado",
    }
}

fn rotulo_classe(c: ClasseCota) -> &'static str {
    match c {
        ClasseCota::Cotista => "Cotista",
        ClasseCota::NaoCotista => "Não cotista",
        ClasseCota::NaoInformado => "Não informado",
    }
}

fn rotulo_macro(m: Macrocategoria) -> &'static str {
    match m {
        Macrocategoria::PcD => "Pessoa com deficiência (PcD)",
        Macrocategoria::Ppi => "Preto, pardo ou indígena (PPI)",
        Macrocategoria::EscolaPublicaRenda => "Escola pública, renda até o limite",
        Macrocategoria::EscolaPublica => "Escola pública, demais rendas",
        Macrocategoria::Outras => "Outras cotas",
    }
}

/// Os três recortes, na ordem usada pela supressão (índice = `recorte`).
const RECORTES: [FiltroTipoBolsa; 3] = [
    FiltroTipoBolsa::Todas,
    FiltroTipoBolsa::Remunerada,
    FiltroTipoBolsa::Voluntaria,
];

fn dados_do_recorte(a: &AgregadosBrutos) -> DadosRecorte {
    DadosRecorte {
        t1: a.t1.iter().map(|l| l.to_vec()).collect(),
        t2: a.t2.iter().map(|l| l.to_vec()).collect(),
        t3: a.t3.iter().map(|(_, n)| *n).collect(),
        divergentes: a.divergentes,
    }
}

/// Converte a célula `id` conforme o resultado da supressão.
struct Publicador<'a> {
    valores: &'a Valores,
    resultado: &'a ResultadoSupressao,
    recorte: u8,
    limiar: u32,
    /// Todas as células internas de T1 suprimidas: nada é mostrado.
    sem_numeros: bool,
}

impl Publicador<'_> {
    fn celula(&self, tabela: Tabela, linha: u8, coluna: u8) -> Celula {
        let id = CelulaId::new(self.recorte, tabela, linha, coluna);
        let estado = if self.sem_numeros {
            EstadoCelula::Complementar
        } else {
            self.resultado.estado[&id]
        };
        match estado {
            EstadoCelula::Publicada | EstadoCelula::Fixa => {
                let n = self.valores[&id];
                Celula {
                    valor: Some(n),
                    exibicao: formatar_numero(n),
                    estado: estado.as_str().to_string(),
                }
            }
            EstadoCelula::Primaria => Celula {
                valor: None,
                exibicao: format!("< {}", self.limiar),
                estado: estado.as_str().to_string(),
            },
            EstadoCelula::Complementar => Celula {
                valor: None,
                exibicao: "x".to_string(),
                estado: estado.as_str().to_string(),
            },
        }
    }

    fn insuficiente(&self, t: Tabela) -> bool {
        self.sem_numeros || self.resultado.insuficiente.contains(&(self.recorte, t))
    }
}

fn tabelas(
    a: &AgregadosBrutos,
    p: &Publicador,
) -> (TabelaAgregada, TabelaAgregada, TabelaAgregada) {
    let colunas: Vec<String> = SEXOS.iter().map(|s| rotulo_sexo(*s).to_string()).collect();
    let linhas_de = |rotulos: Vec<&str>, t: Tabela| -> Vec<LinhaAgregada> {
        rotulos
            .into_iter()
            .enumerate()
            .map(|(i, r)| LinhaAgregada {
                rotulo: r.to_string(),
                celulas: (0..SEXOS.len() as u8)
                    .map(|j| p.celula(t, i as u8, j))
                    .collect(),
                total: p.celula(t, i as u8, TOTAL),
            })
            .collect()
    };
    let t1 = TabelaAgregada {
        titulo: "Bolsistas por condição de cota e sexo".into(),
        colunas: colunas.clone(),
        linhas: linhas_de(
            CLASSES.iter().map(|c| rotulo_classe(*c)).collect(),
            Tabela::T1,
        ),
        total_colunas: (0..3).map(|j| p.celula(Tabela::T1, TOTAL, j)).collect(),
        total_geral: p.celula(Tabela::T1, TOTAL, TOTAL),
        insuficiente: p.insuficiente(Tabela::T1),
    };
    // Totais de coluna e geral de T2 são as células da linha "cotista" de T1.
    let t2 = TabelaAgregada {
        titulo: "Bolsistas cotistas por macrocategoria e sexo".into(),
        colunas,
        linhas: linhas_de(
            MACROS.iter().map(|m| rotulo_macro(*m)).collect(),
            Tabela::T2,
        ),
        total_colunas: (0..3)
            .map(|j| p.celula(Tabela::T1, LINHA_COTISTA, j))
            .collect(),
        total_geral: p.celula(Tabela::T1, LINHA_COTISTA, TOTAL),
        insuficiente: p.insuficiente(Tabela::T2),
    };
    let t3 = TabelaAgregada {
        titulo: "Bolsistas por forma de ingresso".into(),
        colunas: vec!["Total".into()],
        linhas: a
            .t3
            .iter()
            .enumerate()
            .map(|(i, (f, _))| LinhaAgregada {
                rotulo: f.rotulo_exibicao.clone(),
                celulas: Vec::new(),
                total: p.celula(Tabela::T3, i as u8, 0),
            })
            .collect(),
        total_colunas: Vec::new(),
        total_geral: p.celula(Tabela::T1, TOTAL, TOTAL),
        insuficiente: p.insuficiente(Tabela::T3),
    };
    (t1, t2, t3)
}

/// Aplica a supressão conjuntamente aos 3 recortes e monta a visão do
/// recorte `indice` (0 = todas, 1 = remunerada, 2 = voluntária).
pub fn view_de_brutos(
    brutos: &[AgregadosBrutos; 3],
    indice: usize,
    limiar: u32,
    estado_base: &str,
) -> CotaSexoView {
    let dados: Vec<DadosRecorte> = brutos.iter().map(dados_do_recorte).collect();
    let (valores, equacoes) = construir_sistema(&dados);
    let resultado = aplicar_supressao(&valores, &equacoes, limiar);
    let recorte = indice as u8;
    let interior_suprimido = (0..CLASSES.len() as u8).all(|i| {
        (0..SEXOS.len() as u8)
            .all(|j| resultado.estado[&CelulaId::new(recorte, Tabela::T1, i, j)].suprimida())
    });
    let publicador = Publicador {
        valores: &valores,
        resultado: &resultado,
        recorte,
        limiar,
        sem_numeros: interior_suprimido,
    };
    let a = &brutos[indice];
    let (t1, t2, t3) = tabelas(a, &publicador);
    let estado = if estado_base == "ok" && interior_suprimido {
        "dados_insuficientes"
    } else {
        estado_base
    };
    CotaSexoView {
        filtro: a.filtro.as_str().to_string(),
        limiar,
        estado: estado.to_string(),
        cobertura: a.cobertura.clone(),
        divergencia: publicador.celula(Tabela::D, 0, 0),
        resposta_principal: t1,
        macrocategorias: t2,
        formas_ingresso: t3,
        legenda: vec![
            format!("< {limiar}: menos de {limiar} pessoas"),
            "x: suprimido para impedir dedução".to_string(),
        ],
    }
}

/// Agregados dos 3 recortes (todas, remunerada, voluntária) ANTES da
/// supressão, e o estado base da visão. Uso interno do núcleo e da
/// verificação opt-in com dados reais (R13); nunca devolver à interface.
pub fn agregados_do_banco(
    conn: &rusqlite::Connection,
    hoje: Data,
) -> Result<([AgregadosBrutos; 3], &'static str), AppError> {
    let extracao = bolsistas_do_banco(conn)?;
    agregados_de_bolsistas(conn, &extracao, hoje)
}

/// Como `agregados_do_banco`, mas com os bolsistas já extraídos (por exemplo
/// de um JSON de iniciativas). Uso interno e da verificação opt-in (T090).
pub fn agregados_de_bolsistas(
    conn: &rusqlite::Connection,
    extracao: &ExtracaoBolsistas,
    hoje: Data,
) -> Result<([AgregadosBrutos; 3], &'static str), AppError> {
    let indice = carregar_indice(conn)?;
    let primeiro = Periodo::from_ordem(indice.primeiro_periodo.unwrap_or(0));
    let resultados = cruzar(&extracao.bolsistas, &indice, primeiro, hoje);
    let classificados = classificar_com_indice(&indice, &extracao.bolsistas, &resultados);

    let brutos: Vec<AgregadosBrutos> = RECORTES
        .iter()
        .map(|f| {
            let do_recorte: Vec<(i64, SituacaoVinculo)> = resultados
                .iter()
                .filter(|(pid, _)| {
                    extracao
                        .bolsistas
                        .iter()
                        .any(|b| b.person_id == *pid && f.admite(b.tipo))
                })
                .cloned()
                .collect();
            let cobertura = calcular_cobertura(&do_recorte, extracao.orientacoes_sem_person_id);
            agregados_brutos(&classificados, &cobertura, *f)
        })
        .collect();
    let brutos: [AgregadosBrutos; 3] = brutos.try_into().expect("três recortes");
    let estado = if indice.pessoas.is_empty() {
        "sem_listagens"
    } else if extracao.bolsistas.is_empty() {
        "sem_bolsistas"
    } else {
        "ok"
    };
    Ok((brutos, estado))
}

pub fn montar_view(
    conn: &rusqlite::Connection,
    filtro: &str,
    limiar: u32,
    hoje: Data,
) -> Result<CotaSexoView, AppError> {
    let filtro = FiltroTipoBolsa::from_str(filtro)?;
    let limiar = limiar_efetivo(Some(limiar));
    let (brutos, estado) = agregados_do_banco(conn, hoje)?;
    let posicao = RECORTES.iter().position(|f| *f == filtro).unwrap_or(0);
    Ok(view_de_brutos(&brutos, posicao, limiar, estado))
}

#[cfg(test)]
mod apoio {
    use super::*;
    use crate::listagens_cota::normalizacao::nome_normalizado;
    use rusqlite::Connection;

    pub const HOJE: Data = Data {
        ano: 2026,
        mes: 6,
        dia: 1,
    };

    /// (nome, sexo, forma, cota, matrícula, tipo remunerada?)
    type Linha = (
        &'static str,
        &'static str,
        &'static str,
        Option<&'static str>,
        &'static str,
        bool,
    );

    pub const PESSOAS: [Linha; 8] = [
        (
            "Ana Teste",
            "F",
            "SISU - Deficiência e escola pública",
            Some("Candidato com deficiência"),
            "MATSENTINELA1",
            true,
        ),
        (
            "Beto Teste",
            "M",
            "SISU - PPI e escola pública",
            Some("Candidato autodeclarado preto, pardo ou indígena"),
            "MATSENTINELA2",
            false,
        ),
        (
            "Carla Teste",
            "F",
            "Ampla Concorrência",
            Some("Não possui"),
            "MATSENTINELA3",
            true,
        ),
        (
            "Davi Teste",
            "M",
            "Transferência Interna",
            None,
            "MATSENTINELA4",
            false,
        ),
        (
            "Eva Teste",
            "X",
            "Ampla Concorrência",
            Some("Ensino médio em escola pública, renda > 1,5 SM"),
            "MATSENTINELA5",
            true,
        ),
        (
            "Fabi Teste",
            "F",
            "PS - Ação Afirmativa 1 - PPI",
            Some("Reserva SENTINELACOTA9 especial"),
            "MATSENTINELA6",
            false,
        ),
        (
            "Gil Teste",
            "M",
            "SISU - Deficiência e escola pública",
            Some("Candidato com deficiência"),
            "MATSENTINELA7",
            true,
        ),
        (
            "Hugo Teste",
            "F",
            "SISU - PPI e escola pública",
            Some("Não possui"),
            "MATSENTINELA8",
            true,
        ),
    ];

    /// Cenário com 9 bolsistas: as 8 pessoas acima (vinculadas) + "Zed Teste"
    /// voluntário sem correspondência.
    pub fn cenario(com_listagens: bool, com_bolsas: bool) -> Connection {
        let conn = crate::db::open_in_memory().unwrap();
        if com_listagens {
            for (i, (nome, sexo, forma, cota, mat, _)) in PESSOAS.iter().enumerate() {
                let id = i as i64 + 1;
                conn.execute(
                    "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                    rusqlite::params![id, format!("P{id:06}"), nome_normalizado(nome)],
                )
                .unwrap();
                conn.execute(
                    "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                     forma_ingresso, cota, periodo_mais_recente) VALUES (?1, ?2, 'Curso Teste', 'Matriculado', ?3, ?4, ?5, 4048)",
                    rusqlite::params![mat, id, if *sexo == "X" { "N" } else { sexo }, forma, cota],
                )
                .unwrap();
                conn.execute(
                    "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, 4048)",
                    [mat],
                )
                .unwrap();
            }
        }
        if com_bolsas {
            let mut itens: Vec<serde_json::Value> = PESSOAS
                .iter()
                .enumerate()
                .map(|(i, p)| bolsa_json(i as i64 + 1, p.0, p.5))
                .collect();
            itens.push(bolsa_json(9, "Zed Teste", false));
            conn.execute(
                "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
                [serde_json::Value::Array(itens).to_string()],
            )
            .unwrap();
        }
        conn
    }

    pub fn bolsa_json(id: i64, nome: &str, remunerada: bool) -> serde_json::Value {
        serde_json::json!({
            "id": id, "person_id": id, "person_name": nome, "status": "Ativa",
            "start_date": "2024-03-01 00:00:00.000000", "end_date": null,
            "fellowship": {"name": "Bolsa Teste",
                "value": if remunerada { 400.0 } else { 0.0 },
                "sponsor_name": if remunerada { "Fapes" } else { "Voluntário" }}
        })
    }

    pub fn classificados(
        conn: &Connection,
    ) -> (Vec<Classificado>, Cobertura, Cobertura, Cobertura) {
        let ext = bolsistas_do_banco(conn).unwrap();
        let ix = carregar_indice(conn).unwrap();
        let res = cruzar(&ext.bolsistas, &ix, Periodo::from_ordem(4048), HOJE);
        let cob = |f: FiltroTipoBolsa| {
            let r: Vec<_> = res
                .iter()
                .filter(|(pid, _)| {
                    ext.bolsistas
                        .iter()
                        .any(|b| b.person_id == *pid && f.admite(b.tipo))
                })
                .cloned()
                .collect();
            calcular_cobertura(&r, ext.orientacoes_sem_person_id)
        };
        (
            classificar_vinculados(conn, &ext.bolsistas, &res).unwrap(),
            cob(FiltroTipoBolsa::Todas),
            cob(FiltroTipoBolsa::Remunerada),
            cob(FiltroTipoBolsa::Voluntaria),
        )
    }
}

#[cfg(test)]
mod brutos {
    use super::apoio::*;
    use super::*;

    #[test]
    fn classificacao_individual() {
        let conn = cenario(true, true);
        let (c, ..) = classificados(&conn);
        assert_eq!(c.len(), 8, "o sem correspondência não é classificado");
        let por = |pid: i64| c.iter().find(|x| x.person_id == pid).unwrap();
        assert_eq!(por(1).classe, ClasseCota::Cotista);
        assert_eq!(por(1).macro_cat, Some(Macrocategoria::PcD));
        assert_eq!(por(3).macro_cat, None);
        assert_eq!(por(4).classe, ClasseCota::NaoInformado);
        assert_eq!(por(5).sexo, Sexo::N);
        assert!(por(5).divergente && por(8).divergente && !por(1).divergente);
        assert_eq!(por(1).tipo, TipoBolsa::Remunerada);
        assert_eq!(por(2).tipo, TipoBolsa::Voluntaria);
    }

    #[test]
    fn contagens_escritas_a_mao() {
        let conn = cenario(true, true);
        let (c, ct, cr, cv) = classificados(&conn);
        use FiltroTipoBolsa::*;

        let t = agregados_brutos(&c, &ct, Todas);
        // linhas Cotista, Não cotista, Não informado × F, M, N
        assert_eq!(t.t1, [[2, 2, 0], [2, 0, 1], [0, 1, 0]]);
        assert_eq!(
            (
                t.t1_total_linha(0),
                t.t1_total_linha(1),
                t.t1_total_linha(2)
            ),
            (4, 3, 1)
        );
        assert_eq!(
            (
                t.t1_total_coluna(0),
                t.t1_total_coluna(1),
                t.t1_total_coluna(2)
            ),
            (4, 3, 1)
        );
        assert_eq!(t.t1_total_geral(), 8);
        // PcD, PPI, EP+renda, EP, Outras
        assert_eq!(t.t2, [[1, 1, 0], [0, 1, 0], [0; 3], [0; 3], [1, 0, 0]]);
        assert_eq!(t.t2_total_geral(), t.t1_total_linha(0));
        for j in 0..3 {
            assert_eq!(t.t2_total_coluna(j), t.t1[0][j]);
        }
        assert_eq!(t.t3.len(), 5);
        assert_eq!(t.t3_total(), 8);
        let n = |t: &AgregadosBrutos, rot: &str| {
            t.t3.iter()
                .find(|(f, _)| f.rotulo_exibicao == rot)
                .unwrap()
                .1
        };
        assert_eq!(n(&t, "SISU - Deficiência e escola pública"), 2);
        assert_eq!(n(&t, "SISU - PPI e escola pública"), 2);
        assert_eq!(n(&t, "Ampla Concorrência"), 2);
        assert_eq!(n(&t, "Transferência Interna"), 1);
        assert_eq!(t.divergentes, 2);
        assert_eq!(t.cobertura.total_bolsistas, 9);

        let r = agregados_brutos(&c, &cr, Remunerada);
        assert_eq!(r.t1, [[1, 1, 0], [2, 0, 1], [0; 3]]);
        assert_eq!(r.t3.len(), 5, "linhas = formas de 'todas'");
        assert_eq!(n(&r, "SISU - Deficiência e escola pública"), 2);
        assert_eq!(n(&r, "Transferência Interna"), 0);
        assert_eq!(r.divergentes, 2);

        let v = agregados_brutos(&c, &cv, Voluntaria);
        assert_eq!(v.t1, [[1, 1, 0], [0; 3], [0, 1, 0]]);
        assert_eq!(v.divergentes, 0);
        assert_eq!(v.cobertura.total_bolsistas, 4);

        // Remunerada ∪ Voluntária = Todas, célula a célula
        for i in 0..3 {
            for j in 0..3 {
                assert_eq!(r.t1[i][j] + v.t1[i][j], t.t1[i][j]);
            }
        }
        for i in 0..5 {
            for j in 0..3 {
                assert_eq!(r.t2[i][j] + v.t2[i][j], t.t2[i][j]);
            }
        }
        for k in 0..t.t3.len() {
            assert_eq!(r.t3[k].1 + v.t3[k].1, t.t3[k].1);
        }
        assert_eq!(r.divergentes + v.divergentes, t.divergentes);
        // cobertura soma o total nos 3 recortes (SC-005)
        for cob in [&t.cobertura, &r.cobertura, &v.cobertura] {
            assert_eq!(
                cob.vinculados + cob.ambiguos + cob.bolsa_anterior + cob.sem_correspondencia,
                cob.total_bolsistas
            );
        }
    }
}

#[cfg(test)]
mod view {
    use super::apoio::*;
    use super::*;

    #[test]
    fn estados_vazios() {
        let v = montar_view(&cenario(false, true), "todas", 5, HOJE).unwrap();
        assert_eq!(v.estado, "sem_listagens");
        let v = montar_view(&cenario(true, false), "todas", 5, HOJE).unwrap();
        assert_eq!(v.estado, "sem_bolsistas");
        // 8 pessoas: tudo abaixo do limiar, então a visão é suprimida por inteiro
        let v = montar_view(&cenario(true, true), "todas", 5, HOJE).unwrap();
        assert_eq!(v.estado, "dados_insuficientes");
    }

    #[test]
    fn filtro_invalido_e_padrao_do_limiar() {
        let conn = cenario(true, true);
        assert!(matches!(
            montar_view(&conn, "qualquer", 5, HOJE),
            Err(AppError::Validation(_))
        ));
        assert_eq!(montar_view(&conn, "todas", 1, HOJE).unwrap().limiar, 5);
        assert_eq!(montar_view(&conn, "todas", 8, HOJE).unwrap().limiar, 8);
    }

    #[test]
    fn estrutura_e_valores() {
        let conn = cenario(true, true);
        let v = montar_view(&conn, "todas", 5, HOJE).unwrap();
        assert_eq!(v.filtro, "todas");
        assert_eq!(v.cobertura.total_bolsistas, 9);
        assert_eq!(v.cobertura.vinculados, 8);
        assert_eq!(v.cobertura.percentual_vinculado, 88.9);
        let t1 = &v.resposta_principal;
        assert_eq!(t1.colunas.len(), 3);
        assert_eq!(t1.linhas.len(), 3);
        assert_eq!(t1.total_colunas.len(), 3);
        assert_eq!(
            t1.total_geral.valor, None,
            "dados insuficientes: sem números"
        );
        let t2 = &v.macrocategorias;
        assert_eq!(t2.linhas.len(), 5);
        assert_eq!(v.formas_ingresso.linhas.len(), 5);
        assert!(!v.legenda.is_empty());

        let r = montar_view(&conn, "remunerada", 5, HOJE).unwrap();
        assert_eq!(r.filtro, "remunerada");
        assert_eq!(r.cobertura.total_bolsistas, 5);
    }

    #[test]
    fn nenhum_dado_pessoal_na_resposta_serializada() {
        let conn = cenario(true, true);
        for f in ["todas", "remunerada", "voluntaria"] {
            let json = serde_json::to_string(&montar_view(&conn, f, 5, HOJE).unwrap())
                .unwrap()
                .to_lowercase();
            assert!(json.contains("\"filtro\":"));
            assert!(json.contains("\"percentual_vinculado\""));
            for proibido in [
                "matsentinela",
                "sentinelacota9",
                "candidato com deficiência",
                "ana teste",
                "beto teste",
                "zed teste",
                "nascimento",
                "não possui",
            ] {
                assert!(!json.contains(proibido), "vazou {proibido:?} em {f}");
            }
        }
    }
}

#[cfg(test)]
mod supressao_na_view {
    use super::apoio::*;
    use super::*;
    use crate::listagens_cota::normalizacao::nome_normalizado;

    /// 60 pessoas sintéticas vinculadas + 2 sem correspondência. Duas pessoas
    /// com deficiência (célula pequena) e o restante em grupos grandes.
    fn cenario_grande() -> rusqlite::Connection {
        let conn = crate::db::open_in_memory().unwrap();
        let mut itens = Vec::new();
        for i in 0..60i64 {
            let id = i + 1;
            let nome = format!("Pessoa Sintetica {id:03}");
            let (forma, cota) = match i {
                0..=29 => ("Ampla Concorrência", Some("Não possui")),
                30..=51 => (
                    "SISU - PPI e escola pública",
                    Some("Candidato autodeclarado preto, pardo ou indígena"),
                ),
                52..=53 => (
                    "SISU - Deficiência e escola pública",
                    Some("Candidato com deficiência"),
                ),
                _ => (
                    "Ampla Concorrência",
                    Some("Ensino médio em escola pública, renda > 1,5 SM"),
                ),
            };
            let sexo = if i % 2 == 0 { "F" } else { "M" };
            conn.execute(
                "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, format!("P{id:06}"), nome_normalizado(&nome)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                 forma_ingresso, cota, periodo_mais_recente) VALUES (?1, ?2, 'Curso Teste', 'Matriculado', ?3, ?4, ?5, 4048)",
                rusqlite::params![format!("MATSINT{id:03}"), id, sexo, forma, cota],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, 4048)",
                [format!("MATSINT{id:03}")],
            )
            .unwrap();
            itens.push(bolsa_json(id, &nome, i % 3 != 0));
        }
        itens.push(bolsa_json(61, "Fulano Ausente Um", false));
        itens.push(bolsa_json(62, "Fulano Ausente Dois", true));
        conn.execute(
            "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
            [serde_json::Value::Array(itens).to_string()],
        )
        .unwrap();
        conn
    }

    fn todas_as_celulas(v: &CotaSexoView) -> Vec<(String, &Celula)> {
        let mut saida = Vec::new();
        for (nome, t) in [
            ("t1", &v.resposta_principal),
            ("t2", &v.macrocategorias),
            ("t3", &v.formas_ingresso),
        ] {
            for (i, l) in t.linhas.iter().enumerate() {
                for (j, c) in l.celulas.iter().enumerate() {
                    saida.push((format!("{nome}:{i}:{j}"), c));
                }
                saida.push((format!("{nome}:{i}:total"), &l.total));
            }
            for (j, c) in t.total_colunas.iter().enumerate() {
                saida.push((format!("{nome}:col:{j}"), c));
            }
            saida.push((format!("{nome}:geral"), &t.total_geral));
        }
        saida.push(("d".to_string(), &v.divergencia));
        saida
    }

    #[test]
    fn marcadores_valor_none_e_zeros_publicados() {
        let conn = cenario_grande();
        let v = montar_view(&conn, "todas", 5, HOJE).unwrap();
        assert_eq!(v.estado, "ok");
        let mut primarias = 0;
        let mut zeros = 0;
        for (nome, c) in todas_as_celulas(&v) {
            match c.estado.as_str() {
                "primaria" => {
                    primarias += 1;
                    assert_eq!((c.valor, c.exibicao.as_str()), (None, "< 5"), "{nome}");
                }
                "complementar" => {
                    assert_eq!((c.valor, c.exibicao.as_str()), (None, "x"), "{nome}")
                }
                "publicada" | "fixa" => {
                    let n = c.valor.expect(&nome);
                    assert_eq!(c.exibicao, formatar_numero(n), "{nome}");
                    if n == 0 {
                        zeros += 1;
                        assert_eq!(c.exibicao, "0");
                    }
                }
                outro => panic!("estado inesperado {outro}"),
            }
        }
        assert!(primarias >= 1, "PcD pequena deveria ser primária");
        assert!(zeros >= 1, "zeros são publicados");
        assert_eq!(v.resposta_principal.total_geral.estado, "fixa");
        assert_eq!(v.resposta_principal.total_geral.valor, Some(60));
        assert!(v.legenda.iter().any(|l| l.contains("< 5")));
    }

    #[test]
    fn cobertura_nunca_e_suprimida() {
        let conn = cenario_grande();
        for (f, total, vinc, sem) in [
            ("todas", 62, 60, 2),
            ("remunerada", 41, 40, 1),
            ("voluntaria", 21, 20, 1),
        ] {
            let v = montar_view(&conn, f, 5, HOJE).unwrap();
            assert_eq!(v.cobertura.total_bolsistas, total, "{f}");
            assert_eq!(v.cobertura.vinculados, vinc, "{f}");
            assert_eq!(v.cobertura.sem_correspondencia, sem, "{f}");
        }
    }

    #[test]
    fn trocar_o_filtro_nao_permite_deduzir_celula_suprimida() {
        let conn = cenario_grande();
        let vs: Vec<CotaSexoView> = ["todas", "remunerada", "voluntaria"]
            .iter()
            .map(|f| montar_view(&conn, f, 5, HOJE).unwrap())
            .collect();
        let celulas: Vec<_> = vs.iter().map(todas_as_celulas).collect();
        let mut algum = false;
        for k in 0..celulas[0].len() {
            let suprimidas = (0..3)
                .filter(|i| {
                    matches!(
                        celulas[*i][k].1.estado.as_str(),
                        "primaria" | "complementar"
                    )
                })
                .count();
            algum |= suprimidas > 0;
            assert_ne!(
                suprimidas, 1,
                "célula {} dedutível entre filtros",
                celulas[0][k].0
            );
        }
        assert!(algum);
    }

    #[test]
    fn tudo_pequeno_e_dados_insuficientes_sem_numeros() {
        let v = montar_view(&cenario(true, true), "todas", 5, HOJE).unwrap();
        assert_eq!(v.estado, "dados_insuficientes");
        assert!(v.resposta_principal.insuficiente);
        for (nome, c) in todas_as_celulas(&v) {
            assert!(c.valor.is_none(), "{nome} mostra número");
            assert!(
                c.estado == "primaria" || c.estado == "complementar",
                "{nome}"
            );
        }
        // cobertura continua exata
        assert_eq!(v.cobertura.vinculados, 8);
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("\"valor\":8"));
    }

    #[test]
    fn limiar_efetivo_e_legenda() {
        let conn = cenario_grande();
        let v3 = montar_view(&conn, "todas", 3, HOJE).unwrap();
        assert_eq!(v3.limiar, 5);
        let v8 = montar_view(&conn, "todas", 8, HOJE).unwrap();
        assert_eq!(v8.limiar, 8);
        assert!(v8.legenda.iter().any(|l| l.contains("< 8")));
        // limiar acima de 5 suprime também as células de 5 a limiar−1
        let v6 = montar_view(&conn, "todas", 6, HOJE).unwrap();
        assert_eq!(v6.estado, "ok");
        assert!(todas_as_celulas(&v6)
            .iter()
            .any(|(_, c)| c.exibicao == "< 6"));
    }
}
