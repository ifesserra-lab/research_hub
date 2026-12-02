//! SEP-043: normalização de nomes, rótulos e sexo (research R2). Sem crate novo.

fn colapsar(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Sexo conforme a listagem; qualquer outro valor é "não informado".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sexo {
    F,
    M,
    N,
}

impl Sexo {
    pub fn as_str(self) -> &'static str {
        match self {
            Sexo::F => "F",
            Sexo::M => "M",
            Sexo::N => "N",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Sexo> {
        match s {
            "F" => Some(Sexo::F),
            "M" => Some(Sexo::M),
            "N" => Some(Sexo::N),
            _ => None,
        }
    }
}

/// Dobra letras acentuadas para ASCII (e minúsculas): `Á → a`, `ç → c`, `ß → ss`.
pub fn dobrar_acentos(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => {
                out.push('a')
            }
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => {
                out.push('o')
            }
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => out.push('u'),
            'ç' | 'Ç' => out.push('c'),
            'ñ' | 'Ñ' => out.push('n'),
            'ý' | 'ÿ' | 'Ý' => out.push('y'),
            'ß' => out.push_str("ss"),
            'æ' | 'Æ' => out.push_str("ae"),
            'œ' | 'Œ' => out.push_str("oe"),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Partículas de ligação ignoradas na comparação de nomes ("Ana do
/// Teste Silva" = "Ana Teste Silva").
const PARTICULAS: &[&str] = &["de", "da", "do", "dos", "das", "e"];

/// Nome comparável: acentos dobrados, minúsculas, apóstrofos removidos sem
/// espaço, demais pontuações viram espaço, espaços colapsados e partículas
/// (`PARTICULAS`) removidas — exceto se o nome só tiver partículas.
pub fn nome_normalizado(s: &str) -> String {
    let dobrado = dobrar_acentos(s);
    let mut tmp = String::with_capacity(dobrado.len());
    for c in dobrado.chars() {
        match c {
            '\'' | '’' | '`' | '´' => {}
            c if c.is_alphanumeric() => tmp.push(c),
            _ => tmp.push(' '),
        }
    }
    let colapsado = colapsar(&tmp);
    let sem_particulas: Vec<&str> = colapsado
        .split(' ')
        .filter(|w| !PARTICULAS.contains(w))
        .collect();
    if sem_particulas.is_empty() {
        colapsado
    } else {
        sem_particulas.join(" ")
    }
}

/// Rótulo comparável: acentos dobrados, minúsculas, espaços colapsados;
/// preserva pontuação e símbolos (`<`, `>`, `=`, `≤`).
pub fn rotulo_normalizado(s: &str) -> String {
    colapsar(&dobrar_acentos(s))
}

/// Como `rotulo_normalizado`, mas com toda pontuação/símbolo virando espaço.
pub fn rotulo_tokenizado(s: &str) -> String {
    let dobrado = dobrar_acentos(s);
    let tmp: String = dobrado
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    colapsar(&tmp)
}

/// `M`/`masculino` → `M`; `F`/`feminino` → `F`; outro ou vazio → `N`.
pub fn normalizar_sexo(s: &str) -> Sexo {
    match dobrar_acentos(s.trim()).as_str() {
        "m" | "masculino" => Sexo::M,
        "f" | "feminino" => Sexo::F,
        _ => Sexo::N,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dobra_acentos() {
        let casos = [
            ("áàâãä", "aaaaa"),
            ("ÁÀÂÃÄ", "aaaaa"),
            ("éèêë", "eeee"),
            ("íìîï", "iiii"),
            ("óòôõö", "ooooo"),
            ("úùûü", "uuuu"),
            ("çÇ", "cc"),
            ("ñÑ", "nn"),
            ("ß", "ss"),
            ("æÆ", "aeae"),
            ("øØ", "oo"),
            ("œŒ", "oeoe"),
            ("Abc 12", "abc 12"),
        ];
        for (entrada, esperado) in casos {
            assert_eq!(dobrar_acentos(entrada), esperado, "entrada {entrada:?}");
        }
    }

    #[test]
    fn nome_normalizado_casos() {
        let casos = [
            ("JOSE DA CONCEICAO ", "jose conceicao"),
            ("José da Conceição", "jose conceicao"),
            // Partículas de/da/do/dos/das/e são ignoradas (caso real: Horizon
            // omite o "do" que o registro acadêmico grafa).
            ("Ana do Teste Silva", "ana teste silva"),
            ("Ana Teste Silva", "ana teste silva"),
            ("Ana Dos Santos e Souza", "ana santos souza"),
            ("ANA DAS DORES DE DEUS", "ana dores deus"),
            ("Edna Dourado", "edna dourado"),
            ("Da", "da"),
            ("D'Ávila", "davila"),
            ("D’Ávila", "davila"),
            ("Davila", "davila"),
            ("Maria`Souza", "mariasouza"),
            ("Ana-Maria  Teste.", "ana maria teste"),
            ("  Ana   Teste  Um ", "ana teste um"),
            ("", ""),
        ];
        for (entrada, esperado) in casos {
            assert_eq!(nome_normalizado(entrada), esperado, "entrada {entrada:?}");
        }
    }

    #[test]
    fn rotulo_normalizado_preserva_simbolos() {
        let casos = [
            ("  Renda  <= 1,5 SM ", "renda <= 1,5 sm"),
            ("Renda ≤ 1,5", "renda ≤ 1,5"),
            ("Renda > 1,5", "renda > 1,5"),
            ("Ação  Afirmativa", "acao afirmativa"),
            ("a = b", "a = b"),
        ];
        for (entrada, esperado) in casos {
            assert_eq!(rotulo_normalizado(entrada), esperado, "entrada {entrada:?}");
        }
    }

    #[test]
    fn rotulo_tokenizado_troca_pontuacao_por_espaco() {
        assert_eq!(
            rotulo_tokenizado("PS - Ação Afirmativa 2 - PPI"),
            "ps acao afirmativa 2 ppi"
        );
        assert_eq!(rotulo_tokenizado("Renda <= 1,5 SM"), "renda 1 5 sm");
        assert_eq!(rotulo_tokenizado("P.C.D."), "p c d");
    }

    #[test]
    fn sexo_normalizado() {
        assert_eq!(normalizar_sexo("M"), Sexo::M);
        assert_eq!(normalizar_sexo(" masculino "), Sexo::M);
        assert_eq!(normalizar_sexo("MASCULINO"), Sexo::M);
        assert_eq!(normalizar_sexo("F"), Sexo::F);
        assert_eq!(normalizar_sexo("Feminino"), Sexo::F);
        assert_eq!(normalizar_sexo("outro"), Sexo::N);
        assert_eq!(normalizar_sexo(""), Sexo::N);
        assert_eq!(Sexo::F.as_str(), "F");
        assert_eq!(Sexo::M.as_str(), "M");
        assert_eq!(Sexo::N.as_str(), "N");
        assert_eq!(Sexo::from_str("N"), Some(Sexo::N));
        assert_eq!(Sexo::from_str("x"), None);
    }
}
