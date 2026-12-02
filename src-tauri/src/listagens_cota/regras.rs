//! SEP-043: regras de classificação de cota e forma de ingresso (research R5-R7).
//! Os rótulos brutos nunca saem do núcleo (FR-018).

use super::normalizacao::{rotulo_normalizado, rotulo_tokenizado};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClasseCota {
    Cotista,
    NaoCotista,
    NaoInformado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClasseForma {
    Ampla,
    AcaoAfirmativa,
    Neutra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Macrocategoria {
    PcD,
    Ppi,
    EscolaPublicaRenda,
    EscolaPublica,
    Outras,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FormaCanonica {
    pub chave: String,
    pub rotulo_exibicao: String,
}

fn colapsar(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `nao possui` ou `ampla concorrencia` (cota sem reserva de vagas).
fn cota_sem_reserva(norm: &str) -> bool {
    norm == "nao possui" || norm == "ampla concorrencia"
}

pub fn classificar_forma(forma: &str) -> ClasseForma {
    let norm = rotulo_normalizado(forma);
    if norm.contains("ampla concorrencia") || norm == "nao possui" {
        return ClasseForma::Ampla;
    }
    let tok = rotulo_tokenizado(forma);
    let marcadores = [
        "acao afirma",
        "escola publica",
        "esc publ",
        "renda",
        "deficiencia",
        "quilombola",
    ];
    let afirmativa = marcadores.iter().any(|m| tok.contains(m))
        || tok.contains("ppi")
        || tok.split(' ').any(|t| t == "cd" || t == "pcd");
    if afirmativa {
        ClasseForma::AcaoAfirmativa
    } else {
        ClasseForma::Neutra
    }
}

pub fn classificar_cota(cota: Option<&str>, forma: &str) -> ClasseCota {
    let norm = rotulo_normalizado(cota.unwrap_or(""));
    if norm.is_empty() {
        ClasseCota::NaoInformado
    } else if cota_sem_reserva(&norm) || classificar_forma(forma) == ClasseForma::Ampla {
        ClasseCota::NaoCotista
    } else {
        ClasseCota::Cotista
    }
}

/// Cota de reserva com forma ampla, ou cota sem reserva com forma de ação
/// afirmativa. Cota em branco nunca diverge.
pub fn divergencia(cota: Option<&str>, forma: &str) -> bool {
    let norm = rotulo_normalizado(cota.unwrap_or(""));
    if norm.is_empty() {
        return false;
    }
    let classe = classificar_forma(forma);
    if cota_sem_reserva(&norm) {
        classe == ClasseForma::AcaoAfirmativa
    } else {
        classe == ClasseForma::Ampla
    }
}

/// Só faz sentido para cotas de reserva; precedência PcD, PPI, EP+renda, EP.
pub fn macrocategoria(cota: &str) -> Macrocategoria {
    let norm = rotulo_normalizado(cota);
    let tok = rotulo_tokenizado(cota);
    let escola = tok.contains("escola publica") || tok.contains("esc publ");
    if norm.contains("deficiencia") {
        Macrocategoria::PcD
    } else if ["preto", "pardo", "indigena", "ppiieo", "quilombola"]
        .iter()
        .any(|m| norm.contains(m))
    {
        Macrocategoria::Ppi
    } else if escola && norm.contains("renda") && (norm.contains("<=") || norm.contains('≤')) {
        Macrocategoria::EscolaPublicaRenda
    } else if escola {
        Macrocategoria::EscolaPublica
    } else {
        Macrocategoria::Outras
    }
}

const CORRECOES: [(&str, &str); 3] = [
    ("afirmariva", "afirmativa"),
    ("Afirmariva", "Afirmativa"),
    ("AFIRMARIVA", "AFIRMATIVA"),
];

fn corrigir(s: &str) -> String {
    CORRECOES
        .iter()
        .fold(s.to_string(), |acc, (de, para)| acc.replace(de, para))
}

/// Chave: normalizada, grafia corrigida e espaçamento uniforme em torno de `-`.
pub fn chave_forma(forma: &str) -> String {
    corrigir(&rotulo_normalizado(forma))
        .split('-')
        .map(colapsar)
        .collect::<Vec<_>>()
        .join(" - ")
}

/// Une variantes de grafia/espaçamento; exibe a de menor ordem lexicográfica.
/// Saída ordenada por chave.
pub fn forma_canonica(formas: &[&str]) -> Vec<FormaCanonica> {
    let mut por_chave: std::collections::BTreeMap<String, String> = Default::default();
    for f in formas {
        let corrigida = corrigir(f);
        let chave = chave_forma(f);
        por_chave
            .entry(chave)
            .and_modify(|atual| {
                if corrigida < *atual {
                    *atual = corrigida.clone();
                }
            })
            .or_insert(corrigida);
    }
    por_chave
        .into_iter()
        .map(|(chave, bruto)| FormaCanonica {
            chave,
            rotulo_exibicao: colapsar(&bruto),
        })
        .collect()
}

/// Formas neutras que as regras já conhecem (R6).
const NEUTRAS_CONHECIDAS: [&str; 8] = [
    "Transferência Interna",
    "Transferência Externa",
    "Transferência Externa Ex-Ofício",
    "Portador de Diploma (Novo Curso)",
    "Análise de Currículo",
    "Graduação - Intercampi",
    "Professores da Rede Pública",
    "Aluno Intercambista",
];

/// Rótulos que caem em Neutra sem estar na lista conhecida (para revisão).
pub fn formas_nao_catalogadas(formas: &[&str]) -> Vec<String> {
    let conhecidas: std::collections::BTreeSet<String> =
        NEUTRAS_CONHECIDAS.iter().map(|f| chave_forma(f)).collect();
    forma_canonica(formas)
        .into_iter()
        .filter(|f| classificar_forma(&f.rotulo_exibicao) == ClasseForma::Neutra)
        .filter(|f| !conhecidas.contains(&f.chave))
        .map(|f| f.rotulo_exibicao)
        .collect()
}

#[cfg(test)]
mod apoio {

    pub const AMPLA: [&str; 3] = [
        "Ampla Concorrência",
        "M9 - Enem - Ampla Concorrência",
        "Pós-Graduação - Ampla Concorrência",
    ];

    pub const AFIRMATIVA: [&str; 33] = [
        "M1 - Enem - Esc. Públ./Renda/PPI",
        "M2 - Enem - Esc. Públ./Renda",
        "M3 - Enem - Esc. Públ./PPI",
        "M4 - Enem - Esc. Públ.",
        "M5 - Enem - Esc. Públ./Renda/CD",
        "M6 - Enem - Esc. Públ./CD",
        "M7 - Enem - Esc. Públ./Renda/PPI/CD",
        "M8 - Enem - Esc. Públ./PPI/CD",
        "PS - Ação Afirmativa 1 - PPI",
        "PS - Ação Afirmativa 1 - OE",
        "PS - Ação Afirmativa 1 - EP",
        "PS - Ação Afirmativa 1 - PCD",
        "PS - Ação Afirmativa 2 - PPI",
        "PS - Ação Afirmativa 2 - OE",
        "PS - Ação Afirmativa 2 - EP",
        "PS - Ação Afirmativa 2 - PCD",
        "PS - Ação Afirmativa 2  - PPI",
        "PS - Ação Afirmativa 1  - EP",
        "PS -Ação Afirmariva 1 - PCD",
        "PS -Ação Afirmariva 1 - Q",
        "PS -Ação Afirmariva 2 - PCD",
        "PS -Ação Afirmariva 2 - Q",
        "PS -Ação Afirmariva 1  - PCD",
        "PS -Ação Afirmariva 2  - Q",
        "Pós-Graduação - PPI",
        "Pós-Graduação - CD",
        "SISU - PPI e escola pública",
        "SISU - PPI, renda e escola pública",
        "SISU - Escola  pública",
        "SISU - Renda e escola pública",
        "SISU - Deficiência e escola pública",
        "SISU - Deficiência, renda e escola pública",
        "SISU - Quilombola, renda e escola pública",
    ];

    pub const NEUTRAS: [&str; 8] = [
        "Transferência Interna",
        "Transferência Externa",
        "Transferência Externa Ex-Ofício",
        "Portador de Diploma (Novo Curso)",
        "Análise de Currículo",
        "Graduação - Intercampi",
        "Professores da Rede Pública",
        "Aluno Intercambista",
    ];
}

#[cfg(test)]
mod cota {
    use super::*;
    use ClasseCota::*;

    const AMP: &str = "Ampla Concorrência";
    const AA: &str = "SISU - PPI e escola pública";
    const RESERVA: &str = "Candidato com deficiência";

    #[test]
    fn tabela_de_casos() {
        // (cota, forma, classe, divergente)
        let casos: Vec<(Option<&str>, &str, ClasseCota, bool)> = vec![
            (None, AMP, NaoInformado, false),
            (None, AA, NaoInformado, false),
            (Some(""), AA, NaoInformado, false),
            (Some("   "), AMP, NaoInformado, false),
            (Some("Não possui"), AMP, NaoCotista, false),
            (Some("Ampla Concorrência"), AMP, NaoCotista, false),
            (
                Some("NAO POSSUI"),
                "Transferência Interna",
                NaoCotista,
                false,
            ),
            (Some(RESERVA), AMP, NaoCotista, true),
            (Some(RESERVA), "Não possui", NaoCotista, true),
            (Some(RESERVA), AA, Cotista, false),
            (Some(RESERVA), "Transferência Externa", Cotista, false),
            (Some("Não possui"), AA, NaoCotista, true),
            (Some("Ampla Concorrência"), AA, NaoCotista, true),
        ];
        for (cota, forma, classe, div) in casos {
            assert_eq!(classificar_cota(cota, forma), classe, "{cota:?} × {forma}");
            assert_eq!(divergencia(cota, forma), div, "div {cota:?} × {forma}");
        }
    }
}

#[cfg(test)]
mod forma {
    use super::apoio::*;
    use super::*;

    #[test]
    fn quarenta_e_quatro_rotulos_reais() {
        assert_eq!(AMPLA.len() + AFIRMATIVA.len() + NEUTRAS.len(), 44);
        for f in AMPLA {
            assert_eq!(classificar_forma(f), ClasseForma::Ampla, "{f}");
        }
        for f in AFIRMATIVA {
            assert_eq!(classificar_forma(f), ClasseForma::AcaoAfirmativa, "{f}");
        }
        for f in NEUTRAS {
            assert_eq!(classificar_forma(f), ClasseForma::Neutra, "{f}");
        }
        assert_eq!(classificar_forma("Não possui"), ClasseForma::Ampla);
    }

    #[test]
    fn canonica_unifica_espacos_e_grafia() {
        let r = forma_canonica(&[
            "PS - Ação Afirmativa 2  - PPI",
            "PS - Ação Afirmativa 2 - PPI",
            "PS -Ação Afirmariva 2 - PPI",
            "Transferência Interna",
        ]);
        assert_eq!(r.len(), 2);
        let aa = r.iter().find(|f| f.chave.contains("afirmativa")).unwrap();
        assert_eq!(aa.rotulo_exibicao, "PS - Ação Afirmativa 2 - PPI");
        assert!(r
            .iter()
            .any(|f| f.rotulo_exibicao == "Transferência Interna"));
        // todas as 44 formas continuam distinguíveis exceto as variantes
        let todas: Vec<&str> = AMPLA
            .iter()
            .chain(AFIRMATIVA.iter())
            .chain(NEUTRAS.iter())
            .copied()
            .collect();
        let c = forma_canonica(&todas);
        assert!(c.len() < 44 && c.len() > 30, "{}", c.len());
        assert!(forma_canonica(&[]).is_empty());
    }

    #[test]
    fn nao_catalogadas_so_neutras_desconhecidas() {
        assert!(formas_nao_catalogadas(&NEUTRAS).is_empty());
        let todas: Vec<&str> = AMPLA.iter().chain(AFIRMATIVA.iter()).copied().collect();
        assert!(formas_nao_catalogadas(&todas).is_empty());
        let r = formas_nao_catalogadas(&[
            "Transferência Interna",
            "Forma  Inventada",
            "forma inventada",
        ]);
        assert_eq!(r, vec!["Forma Inventada".to_string()]);
    }
}

#[cfg(test)]
mod macro_cat {
    use super::*;
    use Macrocategoria::*;

    #[test]
    fn vinte_e_tres_rotulos_reais() {
        let tabela: Vec<(&str, Macrocategoria)> = vec![
            ("Candidato com deficiência", PcD),
            ("Candidatos com deficiência", PcD),
            ("Pessoa com deficiência", PcD),
            ("Candidato com Deficiência (Reserva de vagas)", PcD),
            (
                "Candidato com deficiência que tenha cursado o ensino médio em escola pública",
                PcD,
            ),
            (
                "Candidato com deficiência, renda <= 1,5 SM, ensino médio em escola pública",
                PcD,
            ),
            (
                "P2027/2023 - 2 - Candidatos autodeclarados pessoas com deficiência",
                PcD,
            ),
            (
                "P2027/2023 - 2 - Candidatos com deficiência, escola pública",
                PcD,
            ),
            ("Candidato autodeclarado preto, pardo ou indígena", Ppi),
            (
                "Autodeclarado preto, pardo ou indígena, ensino médio em escola pública",
                Ppi,
            ),
            (
                "Autodeclarado preto, pardo ou indígena, renda <= 1,5 SM, escola pública",
                Ppi,
            ),
            (
                "Autodeclarado preto, pardo ou indígena com renda > 1,5 SM",
                Ppi,
            ),
            ("PPIIEO", Ppi),
            ("Candidato quilombola", Ppi),
            (
                "P2027/2023 - 3 - Autodeclarados pretos, pardos ou indígenas",
                Ppi,
            ),
            (
                "P2027/2023 - 4 - Autodeclarados pretos, pardos ou indígenas, escola pública",
                Ppi,
            ),
            (
                "P2027/2023 - 7 - Autodeclarados pretos, pardos ou indígenas, renda ≤ 1,5 SM",
                Ppi,
            ),
            (
                "Ensino médio em escola pública, renda familiar per capita <= 1,5 SM",
                EscolaPublicaRenda,
            ),
            (
                "P2027/2023 - 5 - Escola pública, renda ≤ 1 salário-mínimo",
                EscolaPublicaRenda,
            ),
            (
                "Ensino médio em escola pública, renda > 1,5 SM",
                EscolaPublica,
            ),
            (
                "Ensino médio em escola pública, sem comprovação renda",
                EscolaPublica,
            ),
            (
                "P2027/2023 - 1 - Escola pública, independentemente de renda",
                EscolaPublica,
            ),
            ("Servidor da Rede Federal de Educação", Outras),
        ];
        assert_eq!(tabela.len(), 23);
        for (rotulo, esperado) in tabela {
            assert_eq!(macrocategoria(rotulo), esperado, "{rotulo}");
        }
    }
}
