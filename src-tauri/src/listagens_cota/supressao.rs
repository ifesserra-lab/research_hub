//! SEP-043: supressão de células pequenas com supressão complementar e
//! auditoria (research R10, R17). Funções puras sobre contagens: nada aqui
//! conhece pessoas.
//!
//! Convenção de índices: totais usam o índice [`TOTAL`] (linha e/ou coluna),
//! de modo que o total geral de T1 é `(T1, TOTAL, TOTAL)` em qualquer
//! dimensão. Os totais de coluna e geral de T2 e o total de T3 são as MESMAS
//! células de T1 (linha "cotista" e total geral), não cópias.

use super::limiar_efetivo;
use std::collections::{BTreeMap, BTreeSet};

pub const TOTAL: u8 = u8::MAX;
/// Linha de T1 que corresponde aos cotistas (totais de T2 apontam para ela).
pub const LINHA_COTISTA: u8 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tabela {
    T1,
    T2,
    T3,
    D,
}

/// Ordem canônica: recorte → tabela → linha → coluna (campos nessa ordem).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CelulaId {
    pub recorte: u8,
    pub tabela: Tabela,
    pub linha: u8,
    pub coluna: u8,
}

impl CelulaId {
    pub fn new(recorte: u8, tabela: Tabela, linha: u8, coluna: u8) -> Self {
        CelulaId {
            recorte,
            tabela,
            linha,
            coluna,
        }
    }

    /// Total geral de T1 do recorte (= "vinculados"): sempre publicado.
    pub fn e_fixa(&self) -> bool {
        self.tabela == Tabela::T1 && self.linha == TOTAL && self.coluna == TOTAL
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoCelula {
    Publicada,
    Primaria,
    Complementar,
    Fixa,
}

impl EstadoCelula {
    pub fn as_str(self) -> &'static str {
        match self {
            EstadoCelula::Publicada => "publicada",
            EstadoCelula::Primaria => "primaria",
            EstadoCelula::Complementar => "complementar",
            EstadoCelula::Fixa => "fixa",
        }
    }

    pub fn suprimida(self) -> bool {
        matches!(self, EstadoCelula::Primaria | EstadoCelula::Complementar)
    }
}

/// `total = soma(partes)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Equacao {
    pub total: CelulaId,
    pub partes: Vec<CelulaId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoSupressao {
    pub estado: BTreeMap<CelulaId, EstadoCelula>,
    /// `(recorte, tabela)` cujas células internas foram todas retidas.
    pub insuficiente: BTreeSet<(u8, Tabela)>,
}

pub type Valores = BTreeMap<CelulaId, u32>;
pub type Estados = BTreeMap<CelulaId, EstadoCelula>;

/// Contagens brutas de um recorte, com as dimensões que o chamador escolher
/// (a visão real usa 3×3, 5×3 e N formas; os testes usam tabelas pequenas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosRecorte {
    /// `[linha][coluna]`; a linha [`LINHA_COTISTA`] é a de cotistas.
    pub t1: Vec<Vec<u32>>,
    /// `[macrocategoria][coluna]`; soma por coluna = linha cotista de T1.
    pub t2: Vec<Vec<u32>>,
    /// Contagem por forma; soma = total geral de T1.
    pub t3: Vec<u32>,
    pub divergentes: u32,
}

fn soma(v: &[u32]) -> u32 {
    v.iter().sum()
}

/// Insere as células de um recorte em `valores` (células compartilhadas
/// entre tabelas aparecem uma única vez, sob o id de T1).
pub fn valores_do_recorte(r: u8, d: &DadosRecorte, valores: &mut Valores) {
    let id = |t, l, c| CelulaId::new(r, t, l, c);
    let colunas = d.t1.first().map_or(0, Vec::len);
    for (i, linha) in d.t1.iter().enumerate() {
        for (j, v) in linha.iter().enumerate() {
            valores.insert(id(Tabela::T1, i as u8, j as u8), *v);
        }
        valores.insert(id(Tabela::T1, i as u8, TOTAL), soma(linha));
    }
    for j in 0..colunas {
        let col: u32 = d.t1.iter().map(|l| l[j]).sum();
        valores.insert(id(Tabela::T1, TOTAL, j as u8), col);
    }
    let geral: u32 = d.t1.iter().map(|l| soma(l)).sum();
    valores.insert(id(Tabela::T1, TOTAL, TOTAL), geral);
    for (i, linha) in d.t2.iter().enumerate() {
        for (j, v) in linha.iter().enumerate() {
            valores.insert(id(Tabela::T2, i as u8, j as u8), *v);
        }
        valores.insert(id(Tabela::T2, i as u8, TOTAL), soma(linha));
    }
    for (i, v) in d.t3.iter().enumerate() {
        valores.insert(id(Tabela::T3, i as u8, 0), *v);
    }
    valores.insert(id(Tabela::D, 0, 0), d.divergentes);
}

fn equacoes_do_recorte(r: u8, d: &DadosRecorte, eqs: &mut Vec<Equacao>) {
    let id = |t, l, c| CelulaId::new(r, t, l, c);
    let colunas = d.t1.first().map_or(0, Vec::len) as u8;
    for i in 0..d.t1.len() as u8 {
        eqs.push(Equacao {
            total: id(Tabela::T1, i, TOTAL),
            partes: (0..colunas).map(|j| id(Tabela::T1, i, j)).collect(),
        });
    }
    for j in 0..colunas {
        eqs.push(Equacao {
            total: id(Tabela::T1, TOTAL, j),
            partes: (0..d.t1.len() as u8)
                .map(|i| id(Tabela::T1, i, j))
                .collect(),
        });
    }
    eqs.push(Equacao {
        total: id(Tabela::T1, TOTAL, TOTAL),
        partes: (0..colunas).map(|j| id(Tabela::T1, TOTAL, j)).collect(),
    });
    for i in 0..d.t2.len() as u8 {
        eqs.push(Equacao {
            total: id(Tabela::T2, i, TOTAL),
            partes: (0..colunas).map(|j| id(Tabela::T2, i, j)).collect(),
        });
    }
    for j in 0..colunas {
        eqs.push(Equacao {
            total: id(Tabela::T1, LINHA_COTISTA, j),
            partes: (0..d.t2.len() as u8)
                .map(|i| id(Tabela::T2, i, j))
                .collect(),
        });
    }
    eqs.push(Equacao {
        total: id(Tabela::T1, LINHA_COTISTA, TOTAL),
        partes: (0..d.t2.len() as u8)
            .map(|i| id(Tabela::T2, i, TOTAL))
            .collect(),
    });
    eqs.push(Equacao {
        total: id(Tabela::T1, TOTAL, TOTAL),
        partes: (0..d.t3.len() as u8)
            .map(|i| id(Tabela::T3, i, 0))
            .collect(),
    });
}

/// Sistema completo: valores e equações públicas. Recorte 0 = todas,
/// 1 = remunerada, 2 = voluntária; com 3 recortes acrescenta
/// `todas = remunerada + voluntária` para toda célula.
pub fn construir_sistema(recortes: &[DadosRecorte]) -> (Valores, Vec<Equacao>) {
    let mut valores = Valores::new();
    let mut eqs = Vec::new();
    for (r, d) in recortes.iter().enumerate() {
        valores_do_recorte(r as u8, d, &mut valores);
        equacoes_do_recorte(r as u8, d, &mut eqs);
    }
    if recortes.len() == 3 {
        let ids: Vec<CelulaId> = valores.keys().filter(|c| c.recorte == 0).copied().collect();
        for c in ids {
            eqs.push(Equacao {
                total: c,
                partes: vec![CelulaId { recorte: 1, ..c }, CelulaId { recorte: 2, ..c }],
            });
        }
    }
    (valores, eqs)
}

/// `1 ≤ v < L` vira primária (L ≥ 5 imposto); zeros ficam publicados; o total
/// geral de T1 de cada recorte é fixo.
pub fn suprimir_primarias(valores: &Valores, limiar: u32) -> Estados {
    let l = limiar_efetivo(Some(limiar));
    valores
        .iter()
        .map(|(id, v)| {
            let e = if id.e_fixa() {
                EstadoCelula::Fixa
            } else if (1..l).contains(v) {
                EstadoCelula::Primaria
            } else {
                EstadoCelula::Publicada
            };
            (*id, e)
        })
        .collect()
}

fn celulas_da(e: &Equacao) -> Vec<CelulaId> {
    let mut v = Vec::with_capacity(e.partes.len() + 1);
    v.push(e.total);
    v.extend(e.partes.iter().copied());
    v
}

fn suprimida(estado: &Estados, c: &CelulaId) -> bool {
    estado.get(c).is_some_and(|s| s.suprimida())
}

/// Célula publicada, não fixa e não nula de menor valor (empate: ordem canônica).
fn candidata(estado: &Estados, valores: &Valores, celulas: &[CelulaId]) -> Option<CelulaId> {
    celulas
        .iter()
        .filter(|c| estado.get(c) == Some(&EstadoCelula::Publicada) && valores[c] > 0)
        .min_by_key(|c| (valores[c], **c))
        .copied()
}

/// Retém todas as células da tabela (exceto o total fixo) em todos os
/// recortes. Devolve `true` se algo mudou.
fn reter_tabela(estado: &mut Estados, tabela: Tabela, insuf: &mut BTreeSet<(u8, Tabela)>) -> bool {
    let recortes: BTreeSet<u8> = estado.keys().map(|c| c.recorte).collect();
    let mut mudou = false;
    for r in recortes {
        mudou |= insuf.insert((r, tabela));
    }
    for (c, s) in estado.iter_mut() {
        if c.tabela == tabela && *s == EstadoCelula::Publicada {
            *s = EstadoCelula::Complementar;
            mudou = true;
        }
    }
    mudou
}

/// Enquanto houver equação com exatamente uma célula suprimida, suprime a
/// célula publicada, não fixa e não nula de menor valor. Sem candidato:
/// retém a tabela inteira em todos os recortes e a devolve em `insuficiente`.
pub fn suprimir_complementares(
    estado: &mut Estados,
    valores: &Valores,
    equacoes: &[Equacao],
) -> BTreeSet<(u8, Tabela)> {
    let mut insuf = BTreeSet::new();
    loop {
        let mut mudou = false;
        for e in equacoes {
            let celulas = celulas_da(e);
            let sup: Vec<&CelulaId> = celulas.iter().filter(|c| suprimida(estado, c)).collect();
            if sup.len() != 1 {
                continue;
            }
            let tabela = sup[0].tabela;
            match candidata(estado, valores, &celulas) {
                Some(c) => {
                    estado.insert(c, EstadoCelula::Complementar);
                    mudou = true;
                }
                None => mudou |= reter_tabela(estado, tabela, &mut insuf),
            }
        }
        if !mudou {
            return insuf;
        }
    }
}

/// Fração exata em `i128`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Frac(i128, i128);

fn mdc(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Frac {
    const ZERO: Frac = Frac(0, 1);
    fn nova(n: i128, d: i128) -> Frac {
        let g = mdc(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Frac(s * n / g, s * d / g)
    }
    fn nulo(self) -> bool {
        self.0 == 0
    }
    fn sub(self, o: Frac) -> Frac {
        Frac::nova(self.0 * o.1 - o.0 * self.1, self.1 * o.1)
    }
    fn mul(self, o: Frac) -> Frac {
        Frac::nova(self.0 * o.0, self.1 * o.1)
    }
    fn div(self, o: Frac) -> Frac {
        Frac::nova(self.0 * o.1, self.1 * o.0)
    }
}

/// Posto: células suprimidas que são combinação linear das equações públicas
/// (o vetor unitário da célula está no espaço-linha da matriz). Para cada uma
/// devolve também os índices das equações que a determinam.
fn expostas_por_posto(estado: &Estados, equacoes: &[Equacao]) -> BTreeMap<CelulaId, Vec<usize>> {
    let incognitas: Vec<CelulaId> = estado
        .iter()
        .filter(|(_, s)| s.suprimida())
        .map(|(c, _)| *c)
        .collect();
    if incognitas.is_empty() {
        return BTreeMap::new();
    }
    let indice: BTreeMap<CelulaId, usize> = incognitas
        .iter()
        .enumerate()
        .map(|(i, c)| (*c, i))
        .collect();
    let n = incognitas.len();
    // Linhas: n colunas de incógnitas + uma coluna por equação (rastreio).
    let mut origem: Vec<usize> = Vec::new();
    let mut linhas: Vec<Vec<Frac>> = Vec::new();
    for (k, e) in equacoes.iter().enumerate() {
        let mut coef = vec![Frac::ZERO; n];
        if let Some(&i) = indice.get(&e.total) {
            coef[i] = coef[i].sub(Frac(-1, 1));
        }
        for p in &e.partes {
            if let Some(&i) = indice.get(p) {
                coef[i] = coef[i].sub(Frac(1, 1));
            }
        }
        if coef.iter().any(|f| !f.nulo()) {
            origem.push(k);
            linhas.push(coef);
        }
    }
    let m = linhas.len();
    for (i, linha) in linhas.iter_mut().enumerate() {
        linha.extend((0..m).map(|j| if i == j { Frac(1, 1) } else { Frac::ZERO }));
    }
    // Eliminação de Gauss-Jordan exata.
    let mut pivos: Vec<(usize, usize)> = Vec::new(); // (linha, coluna)
    let mut r = 0;
    for col in 0..n {
        let Some(sel) = (r..m).find(|&i| !linhas[i][col].nulo()) else {
            continue;
        };
        linhas.swap(r, sel);
        let p = linhas[r][col];
        for f in linhas[r].iter_mut() {
            *f = f.div(p);
        }
        let linha_r = linhas[r].clone();
        for (i, outra) in linhas.iter_mut().enumerate() {
            if i != r && !outra[col].nulo() {
                let k = outra[col];
                for (f, g) in outra.iter_mut().zip(&linha_r) {
                    *f = f.sub(k.mul(*g));
                }
            }
        }
        pivos.push((r, col));
        r += 1;
    }
    pivos
        .into_iter()
        .filter(|&(l, c)| {
            linhas[l][..n]
                .iter()
                .enumerate()
                .all(|(j, f)| j == c || f.nulo())
        })
        .map(|(l, c)| {
            let suporte = (0..m)
                .filter(|&j| !linhas[l][n + j].nulo())
                .map(|j| origem[j])
                .collect();
            (incognitas[c], suporte)
        })
        .collect()
}

/// Limites: propagação de intervalos até o ponto fixo com o que o público
/// sabe (primária ∈ [1, L−1], complementar ∈ [L, total geral], publicada
/// exata). Célula suprimida com `min = max` está exposta.
fn expostas_por_limites(
    estado: &Estados,
    valores: &Valores,
    equacoes: &[Equacao],
    limiar: u32,
) -> Vec<CelulaId> {
    let geral = |r: u8| -> i64 {
        valores
            .get(&CelulaId::new(r, Tabela::T1, TOTAL, TOTAL))
            .map_or(i64::MAX / 8, |v| *v as i64)
    };
    let mut lim: BTreeMap<CelulaId, (i64, i64)> = estado
        .iter()
        .map(|(c, s)| {
            let v = valores[c] as i64;
            let faixa = match s {
                EstadoCelula::Publicada | EstadoCelula::Fixa => (v, v),
                EstadoCelula::Primaria => (1, limiar as i64 - 1),
                // Células retidas por insuficiência podem ser nulas.
                EstadoCelula::Complementar => {
                    (if v == 0 { 0 } else { limiar as i64 }, geral(c.recorte))
                }
            };
            (*c, faixa)
        })
        .collect();
    for _ in 0..10_000 {
        let mut mudou = false;
        for e in equacoes {
            if !lim.contains_key(&e.total) || e.partes.iter().any(|p| !lim.contains_key(p)) {
                continue;
            }
            let (s_lo, s_hi) = e
                .partes
                .iter()
                .fold((0i64, 0i64), |(a, b), p| (a + lim[p].0, b + lim[p].1));
            let mut aperta =
                |lim: &mut BTreeMap<CelulaId, (i64, i64)>, c: &CelulaId, lo: i64, hi: i64| {
                    let atual = lim[c];
                    let novo = (atual.0.max(lo), atual.1.min(hi));
                    if novo != atual {
                        lim.insert(*c, novo);
                        mudou = true;
                    }
                };
            aperta(&mut lim, &e.total, s_lo, s_hi);
            let (t_lo, t_hi) = lim[&e.total];
            for p in &e.partes {
                let (p_lo, p_hi) = lim[p];
                aperta(&mut lim, p, t_lo - (s_hi - p_hi), t_hi - (s_lo - p_lo));
            }
        }
        if !mudou {
            break;
        }
    }
    estado
        .iter()
        .filter(|(c, s)| s.suprimida() && lim[*c].0 == lim[*c].1)
        .map(|(c, _)| *c)
        .collect()
}

/// Expostas e as equações que as expõem (posto) ou que as contêm (limites).
fn auditar_detalhado(
    estado: &Estados,
    valores: &Valores,
    equacoes: &[Equacao],
    limiar: u32,
) -> BTreeMap<CelulaId, Vec<usize>> {
    let mut expostas = expostas_por_posto(estado, equacoes);
    for c in expostas_por_limites(estado, valores, equacoes, limiar) {
        expostas.entry(c).or_insert_with(|| {
            equacoes
                .iter()
                .enumerate()
                .filter(|(_, e)| e.total == c || e.partes.contains(&c))
                .map(|(k, _)| k)
                .collect()
        });
    }
    expostas
}

/// Células suprimidas que ainda podem ser deduzidas (posto e limites).
pub fn auditar(
    estado: &Estados,
    valores: &Valores,
    equacoes: &[Equacao],
    limiar: u32,
) -> Vec<CelulaId> {
    let l = limiar_efetivo(Some(limiar));
    auditar_detalhado(estado, valores, equacoes, l)
        .into_keys()
        .collect()
}

/// Suprime primárias e complementares até a auditoria aprovar. Células que
/// nem a retenção da tabela protege (ex.: forma única que iguala o total
/// fixo) são ignoradas pela auditoria final.
pub fn aplicar_supressao(
    valores: &Valores,
    equacoes: &[Equacao],
    limiar: u32,
) -> ResultadoSupressao {
    let l = limiar_efetivo(Some(limiar));
    let mut estado = suprimir_primarias(valores, l);
    let mut insuficiente = suprimir_complementares(&mut estado, valores, equacoes);
    let mut inevitaveis: BTreeSet<CelulaId> = BTreeSet::new();
    // Cada rodada acrescenta uma célula suprimida ou uma tabela retida.
    loop {
        let expostas = auditar_detalhado(&estado, valores, equacoes, l);
        let Some((c, suporte)) = expostas.iter().find(|(c, _)| !inevitaveis.contains(c)) else {
            break;
        };
        let c = *c;
        // 1º as equações que determinam c; 2º as que apenas o contêm.
        let das_equacoes = |idx: &[usize]| -> Vec<CelulaId> {
            idx.iter().flat_map(|k| celulas_da(&equacoes[*k])).collect()
        };
        let contendo: Vec<usize> = equacoes
            .iter()
            .enumerate()
            .filter(|(_, e)| e.total == c || e.partes.contains(&c))
            .map(|(k, _)| k)
            .collect();
        let escolhida = candidata(&estado, valores, &das_equacoes(suporte))
            .or_else(|| candidata(&estado, valores, &das_equacoes(&contendo)));
        if let Some(x) = escolhida {
            estado.insert(x, EstadoCelula::Complementar);
        } else if !reter_tabela(&mut estado, c.tabela, &mut insuficiente) {
            inevitaveis.insert(c);
            continue;
        }
        insuficiente.extend(suprimir_complementares(&mut estado, valores, equacoes));
    }
    ResultadoSupressao {
        estado,
        insuficiente,
    }
}

#[cfg(test)]
mod apoio {
    use super::*;

    pub fn id(r: u8, t: Tabela, l: u8, c: u8) -> CelulaId {
        CelulaId::new(r, t, l, c)
    }

    pub fn t1(l: u8, c: u8) -> CelulaId {
        id(0, Tabela::T1, l, c)
    }

    pub fn eq(total: CelulaId, partes: &[CelulaId]) -> Equacao {
        Equacao {
            total,
            partes: partes.to_vec(),
        }
    }

    pub fn vals(itens: &[(CelulaId, u32)]) -> Valores {
        itens.iter().copied().collect()
    }

    /// PRNG xorshift64 determinístico (sem crate).
    pub struct Prng(pub u64);
    impl Prng {
        pub fn proximo(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        pub fn ate(&mut self, max: u32) -> u32 {
            (self.proximo() % (max as u64 + 1)) as u32
        }
    }
}

#[cfg(test)]
mod primaria {
    use super::apoio::*;
    use super::*;

    #[test]
    fn ordem_canonica_recorte_tabela_linha_coluna() {
        let mut ids = vec![
            id(1, Tabela::T1, 0, 0),
            id(0, Tabela::D, 0, 0),
            id(0, Tabela::T3, 0, 0),
            id(0, Tabela::T2, 0, 1),
            id(0, Tabela::T2, 0, 0),
            id(0, Tabela::T1, 1, 0),
            id(0, Tabela::T1, 0, 2),
        ];
        ids.sort();
        let esperado = vec![
            id(0, Tabela::T1, 0, 2),
            id(0, Tabela::T1, 1, 0),
            id(0, Tabela::T2, 0, 0),
            id(0, Tabela::T2, 0, 1),
            id(0, Tabela::T3, 0, 0),
            id(0, Tabela::D, 0, 0),
            id(1, Tabela::T1, 0, 0),
        ];
        assert_eq!(ids, esperado);
    }

    #[test]
    fn faixa_primaria_zero_publicado_e_total_geral_fixo() {
        let v = vals(&[
            (t1(0, 0), 0),
            (t1(0, 1), 1),
            (t1(0, 2), 4),
            (t1(1, 0), 5),
            (t1(1, 1), 120),
            (t1(TOTAL, TOTAL), 2),
        ]);
        let e = suprimir_primarias(&v, 5);
        assert_eq!(e[&t1(0, 0)], EstadoCelula::Publicada);
        assert_eq!(e[&t1(0, 1)], EstadoCelula::Primaria);
        assert_eq!(e[&t1(0, 2)], EstadoCelula::Primaria);
        assert_eq!(e[&t1(1, 0)], EstadoCelula::Publicada);
        assert_eq!(e[&t1(1, 1)], EstadoCelula::Publicada);
        assert_eq!(e[&t1(TOTAL, TOTAL)], EstadoCelula::Fixa);
        assert_eq!(e.len(), v.len());
    }

    #[test]
    fn limiar_menor_que_5_vira_5_e_maior_e_respeitado() {
        let v = vals(&[(t1(0, 0), 4), (t1(0, 1), 5), (t1(0, 2), 7)]);
        let e3 = suprimir_primarias(&v, 3);
        assert_eq!(e3[&t1(0, 0)], EstadoCelula::Primaria);
        assert_eq!(e3[&t1(0, 1)], EstadoCelula::Publicada);
        let e8 = suprimir_primarias(&v, 8);
        assert_eq!(e8[&t1(0, 1)], EstadoCelula::Primaria);
        assert_eq!(e8[&t1(0, 2)], EstadoCelula::Primaria);
    }

    #[test]
    fn estado_as_str() {
        assert_eq!(EstadoCelula::Publicada.as_str(), "publicada");
        assert_eq!(EstadoCelula::Primaria.as_str(), "primaria");
        assert_eq!(EstadoCelula::Complementar.as_str(), "complementar");
        assert_eq!(EstadoCelula::Fixa.as_str(), "fixa");
    }
}

#[cfg(test)]
mod complementar {
    use super::apoio::*;
    use super::*;

    #[test]
    fn uma_primaria_por_linha_fecha_o_ciclo() {
        let v = vals(&[
            (t1(0, 0), 2),
            (t1(0, 1), 10),
            (t1(0, TOTAL), 12),
            (t1(1, 0), 8),
            (t1(1, 1), 7),
            (t1(1, TOTAL), 15),
            (t1(TOTAL, 0), 10),
            (t1(TOTAL, 1), 17),
            (t1(TOTAL, TOTAL), 27),
        ]);
        let eqs = vec![
            eq(t1(0, TOTAL), &[t1(0, 0), t1(0, 1)]),
            eq(t1(1, TOTAL), &[t1(1, 0), t1(1, 1)]),
            eq(t1(TOTAL, 0), &[t1(0, 0), t1(1, 0)]),
            eq(t1(TOTAL, 1), &[t1(0, 1), t1(1, 1)]),
            eq(t1(TOTAL, TOTAL), &[t1(TOTAL, 0), t1(TOTAL, 1)]),
        ];
        let mut e = suprimir_primarias(&v, 5);
        let insuf = suprimir_complementares(&mut e, &v, &eqs);
        assert!(insuf.is_empty());
        assert_eq!(e[&t1(0, 0)], EstadoCelula::Primaria);
        for c in [t1(0, 1), t1(1, 0), t1(1, 1)] {
            assert_eq!(e[&c], EstadoCelula::Complementar, "{c:?}");
        }
        for c in [t1(0, TOTAL), t1(1, TOTAL), t1(TOTAL, 0), t1(TOTAL, 1)] {
            assert_eq!(e[&c], EstadoCelula::Publicada, "{c:?}");
        }
        assert_eq!(e[&t1(TOTAL, TOTAL)], EstadoCelula::Fixa);
    }

    #[test]
    fn diferenciacao_entre_recortes() {
        let a = |r| id(r, Tabela::T3, 0, 0);
        let b = |r| id(r, Tabela::T3, 1, 0);
        let g = |r| id(r, Tabela::T1, TOTAL, TOTAL);
        let v = vals(&[
            (a(1), 2),
            (b(1), 20),
            (g(1), 22),
            (a(2), 30),
            (b(2), 30),
            (g(2), 60),
            (a(0), 32),
            (b(0), 50),
            (g(0), 82),
        ]);
        let mut eqs = Vec::new();
        for r in 0..3 {
            eqs.push(eq(g(r), &[a(r), b(r)]));
        }
        eqs.push(eq(a(0), &[a(1), a(2)]));
        eqs.push(eq(b(0), &[b(1), b(2)]));
        let mut e = suprimir_primarias(&v, 5);
        let insuf = suprimir_complementares(&mut e, &v, &eqs);
        assert!(insuf.is_empty());
        assert_eq!(e[&a(1)], EstadoCelula::Primaria);
        assert_eq!(e[&b(1)], EstadoCelula::Complementar);
        // trocar para "todas − voluntária" não pode revelar a(1)
        assert_eq!(e[&a(2)], EstadoCelula::Complementar);
        assert_eq!(e[&b(2)], EstadoCelula::Complementar);
        assert_eq!(e[&a(0)], EstadoCelula::Publicada);
        assert_eq!(e[&b(0)], EstadoCelula::Publicada);
    }

    #[test]
    fn empate_segue_a_ordem_canonica() {
        // linha com primária e duas candidatas de mesmo valor: a primeira na ordem
        let v = vals(&[
            (t1(0, 0), 1),
            (t1(0, 1), 9),
            (t1(0, 2), 9),
            (t1(0, TOTAL), 19),
            (t1(TOTAL, TOTAL), 100),
        ]);
        let eqs = vec![eq(t1(0, TOTAL), &[t1(0, 0), t1(0, 1), t1(0, 2)])];
        let mut e = suprimir_primarias(&v, 5);
        suprimir_complementares(&mut e, &v, &eqs);
        assert_eq!(e[&t1(0, 1)], EstadoCelula::Complementar);
        assert_eq!(e[&t1(0, 2)], EstadoCelula::Publicada);
    }

    #[test]
    fn sem_candidato_marca_insuficiente_e_retem_a_tabela_inclusive_zeros() {
        let v = vals(&[
            (t1(0, 0), 3),
            (t1(0, 1), 0),
            (t1(0, TOTAL), 3),
            (t1(TOTAL, TOTAL), 3),
            (id(0, Tabela::T2, 0, 0), 20),
        ]);
        let eqs = vec![eq(t1(TOTAL, TOTAL), &[t1(0, 0), t1(0, 1)])];
        let mut e = suprimir_primarias(&v, 5);
        let insuf = suprimir_complementares(&mut e, &v, &eqs);
        assert_eq!(insuf, BTreeSet::from([(0, Tabela::T1)]));
        assert!(e[&t1(0, 0)].suprimida());
        assert_eq!(e[&t1(0, 1)], EstadoCelula::Complementar);
        assert!(e[&t1(0, TOTAL)].suprimida());
        assert_eq!(e[&t1(TOTAL, TOTAL)], EstadoCelula::Fixa);
        assert_eq!(
            e[&id(0, Tabela::T2, 0, 0)],
            EstadoCelula::Publicada,
            "outras tabelas não são tocadas"
        );
    }

    #[test]
    fn insuficiente_vale_para_todos_os_recortes() {
        let g = |r| id(r, Tabela::T1, TOTAL, TOTAL);
        let a = |r| id(r, Tabela::T1, 0, 0);
        let v = vals(&[
            (a(0), 40),
            (g(0), 40),
            (a(1), 3),
            (g(1), 3),
            (a(2), 37),
            (g(2), 37),
        ]);
        let eqs = vec![
            eq(g(0), &[a(0)]),
            eq(g(1), &[a(1)]),
            eq(g(2), &[a(2)]),
            eq(a(0), &[a(1), a(2)]),
        ];
        let mut e = suprimir_primarias(&v, 5);
        let insuf = suprimir_complementares(&mut e, &v, &eqs);
        assert_eq!(
            insuf,
            BTreeSet::from([(0, Tabela::T1), (1, Tabela::T1), (2, Tabela::T1)])
        );
        for r in 0..3 {
            assert!(e[&a(r)].suprimida(), "recorte {r}");
        }
    }
}

#[cfg(test)]
mod auditoria {
    use super::apoio::*;
    use super::*;

    /// x+y=A, y+z=B, x+z=C com totais publicados: sistema de posto cheio.
    fn ponte() -> (Valores, Vec<Equacao>, Estados) {
        let (x, y, z) = (t1(0, 0), t1(0, 1), t1(0, 2));
        let (a, b, c) = (t1(1, 0), t1(1, 1), t1(1, 2));
        let v = vals(&[(x, 3), (y, 3), (z, 2), (a, 6), (b, 5), (c, 5)]);
        let eqs = vec![eq(a, &[x, y]), eq(b, &[y, z]), eq(c, &[x, z])];
        let e = suprimir_primarias(&v, 5);
        (v, eqs, e)
    }

    #[test]
    fn ponte_entre_ciclos_e_exposta_pelo_posto() {
        let (v, eqs, e) = ponte();
        assert_eq!(e[&t1(0, 0)], EstadoCelula::Primaria);
        let expostas = auditar(&e, &v, &eqs, 5);
        assert_eq!(expostas, vec![t1(0, 0), t1(0, 1), t1(0, 2)]);
    }

    #[test]
    fn duas_primarias_numa_equacao_nao_se_expoem() {
        let (x, y, g) = (t1(0, 0), t1(0, 1), t1(TOTAL, TOTAL));
        let v = vals(&[(x, 3), (y, 3), (g, 6)]);
        let eqs = vec![eq(g, &[x, y])];
        let e = suprimir_primarias(&v, 5);
        assert!(auditar(&e, &v, &eqs, 5).is_empty());
    }

    #[test]
    fn limites_expoem_duas_primarias_somando_2() {
        let (x, y, g) = (t1(0, 0), t1(0, 1), t1(TOTAL, TOTAL));
        let v = vals(&[(x, 1), (y, 1), (g, 2)]);
        let eqs = vec![eq(g, &[x, y])];
        let e = suprimir_primarias(&v, 5);
        assert_eq!(auditar(&e, &v, &eqs, 5), vec![x, y]);
    }

    #[test]
    fn limites_usam_o_intervalo_da_complementar() {
        // c complementar ∈ [5, 5]: total geral 5 e a outra parte 0 publicada
        let (c, z, g) = (t1(0, 0), t1(0, 1), t1(TOTAL, TOTAL));
        let v = vals(&[(c, 5), (z, 0), (g, 5)]);
        let eqs = vec![eq(g, &[c, z])];
        let mut e = suprimir_primarias(&v, 5);
        e.insert(c, EstadoCelula::Complementar);
        assert_eq!(auditar(&e, &v, &eqs, 5), vec![c]);
    }

    #[test]
    fn aplicar_fecha_a_ponte_e_o_resultado_passa_na_auditoria() {
        let (v, eqs, _) = ponte();
        let r = aplicar_supressao(&v, &eqs, 5);
        assert!(r.insuficiente.is_empty());
        assert!(auditar(&r.estado, &v, &eqs, 5).is_empty());
        let suprimidas = r.estado.values().filter(|s| s.suprimida()).count();
        assert!(suprimidas >= 4, "ponte exige complementar: {suprimidas}");
        // valores publicados continuam exatos
        assert_eq!(r.estado.len(), v.len());
    }

    #[test]
    fn aplicar_sem_primarias_nao_suprime_nada() {
        let (x, y, g) = (t1(0, 0), t1(0, 1), t1(TOTAL, TOTAL));
        let v = vals(&[(x, 30), (y, 12), (g, 42)]);
        let eqs = vec![eq(g, &[x, y])];
        let r = aplicar_supressao(&v, &eqs, 5);
        assert!(r.estado.values().all(|s| !s.suprimida()));
        assert!(r.insuficiente.is_empty());
    }
}

#[cfg(test)]
mod forca_bruta {
    use super::apoio::*;
    use super::*;
    use std::collections::HashMap;

    /// Folhas de um recorte pequeno: T2 2×2, linha 1 de T1 (2 células) e a
    /// primeira forma de T3. Dimensões: T1 2×2, T2 2×2, T3 2 formas.
    #[derive(Clone)]
    struct Folhas {
        t2: [[u32; 2]; 2],
        t1b: [u32; 2],
        t3a: u32,
    }

    impl Folhas {
        fn dados(&self) -> DadosRecorte {
            let c0 = self.t2[0][0] + self.t2[1][0];
            let c1 = self.t2[0][1] + self.t2[1][1];
            let g = c0 + c1 + self.t1b[0] + self.t1b[1];
            DadosRecorte {
                t1: vec![vec![c0, c1], self.t1b.to_vec()],
                t2: self.t2.iter().map(|l| l.to_vec()).collect(),
                t3: vec![self.t3a, g - self.t3a],
                divergentes: 0,
            }
        }
    }

    fn enumerar(g: u32) -> Vec<Folhas> {
        let mut saida = Vec::new();
        for a in 0..=g {
            for b in 0..=g - a {
                for c in 0..=g - a - b {
                    for d in 0..=g - a - b - c {
                        for e in 0..=g - a - b - c - d {
                            let f = g - a - b - c - d - e;
                            for t3a in 0..=g {
                                saida.push(Folhas {
                                    t2: [[a, b], [c, d]],
                                    t1b: [e, f],
                                    t3a,
                                });
                            }
                        }
                    }
                }
            }
        }
        saida
    }

    fn vetor(r: u8, f: &Folhas, chaves: &[CelulaId]) -> Vec<u32> {
        let mut m = Valores::new();
        valores_do_recorte(r, &f.dados(), &mut m);
        chaves.iter().map(|c| m[c]).collect()
    }

    fn caso(semente: u64, teto: u32) -> [Folhas; 2] {
        let mut p = Prng(semente);
        let uma = |p: &mut Prng| {
            let cap = 1 + p.ate(teto);
            Folhas {
                t2: [[p.ate(cap), p.ate(cap)], [p.ate(cap), p.ate(cap)]],
                t1b: [p.ate(cap), p.ate(cap)],
                t3a: p.ate(3),
            }
        };
        let mut f = [uma(&mut p), uma(&mut p)];
        // limita o custo da enumeração: totais grandes são sorteados de novo
        while f
            .iter()
            .any(|x| x.dados().t1.iter().flatten().sum::<u32>() > 12)
        {
            f = [uma(&mut p), uma(&mut p)];
        }
        for x in f.iter_mut() {
            let g = x.dados().t1.iter().flatten().sum::<u32>();
            x.t3a = x.t3a.min(g);
        }
        f
    }

    /// (chaves, valores possíveis por (recorte, chave), nº de soluções).
    type Possiveis = (Vec<CelulaId>, HashMap<(u8, usize), BTreeSet<u32>>, usize);

    /// Todas as soluções inteiras compatíveis com o que foi publicado.
    /// Devolve, por (recorte, índice de chave), o conjunto de valores possíveis.
    fn possiveis(folhas: &[Folhas; 2], r: &ResultadoSupressao, limiar: u32) -> Possiveis {
        let dados: Vec<DadosRecorte> = std::iter::once(&folhas[0])
            .chain(std::iter::once(&folhas[1]))
            .map(Folhas::dados)
            .collect();
        // chaves do recorte 0 (iguais às dos demais, mudando o recorte)
        let mut m = Valores::new();
        valores_do_recorte(0, &dados[0], &mut m);
        let chaves0: Vec<CelulaId> = m.keys().copied().collect();
        let com = |c: &CelulaId, rr: u8| CelulaId { recorte: rr, ..*c };

        let grande = |rr: u8| -> u32 {
            let d = if rr == 1 { &dados[0] } else { &dados[1] };
            d.t1.iter().flatten().sum()
        };
        // limites de uma célula conforme o estado publicado
        let admite = |rr: u8, k: &CelulaId, v: u32, g: u32| -> bool {
            let c = com(k, rr);
            match r.estado[&c] {
                EstadoCelula::Publicada | EstadoCelula::Fixa => true, // conferido à parte
                EstadoCelula::Primaria => (1..limiar).contains(&v),
                EstadoCelula::Complementar => {
                    let lo = if r.insuficiente.contains(&(rr, k.tabela)) {
                        0
                    } else {
                        limiar
                    };
                    v >= lo && v <= g
                }
            }
        };
        let publicado = |rr: u8, k: &CelulaId| -> Option<u32> {
            // valor publicado = valor real da recorte (conhecido pelo teste)
            let d = match rr {
                1 => &dados[0],
                _ => &dados[1],
            };
            let mut mm = Valores::new();
            valores_do_recorte(rr, d, &mut mm);
            matches!(
                r.estado[&com(k, rr)],
                EstadoCelula::Publicada | EstadoCelula::Fixa
            )
            .then(|| mm[&com(k, rr)])
        };
        let _ = publicado;

        // dados reais por recorte
        let reais: Vec<Vec<u32>> = (0..2)
            .map(|i| {
                vetor(
                    i as u8 + 1,
                    &folhas[i],
                    &chaves0
                        .iter()
                        .map(|c| com(c, i as u8 + 1))
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        let todas_reais: Vec<u32> = (0..chaves0.len())
            .map(|k| reais[0][k] + reais[1][k])
            .collect();

        let candidatos = |rr: u8| -> Vec<Vec<u32>> {
            let g = grande(rr);
            enumerar(g)
                .iter()
                .map(|f| {
                    vetor(
                        rr,
                        f,
                        &chaves0.iter().map(|c| com(c, rr)).collect::<Vec<_>>(),
                    )
                })
                .filter(|v| {
                    chaves0.iter().enumerate().all(|(k, c)| {
                        let id = com(c, rr);
                        match r.estado[&id] {
                            EstadoCelula::Publicada | EstadoCelula::Fixa => {
                                v[k] == reais[(rr - 1) as usize][k]
                            }
                            _ => admite(rr, c, v[k], g),
                        }
                    })
                })
                .collect()
        };
        let a_cands = candidatos(1);
        let b_cands = candidatos(2);

        let pub0: Vec<usize> = (0..chaves0.len())
            .filter(|k| {
                matches!(
                    r.estado[&com(&chaves0[*k], 0)],
                    EstadoCelula::Publicada | EstadoCelula::Fixa
                )
            })
            .collect();
        let mut indice: HashMap<Vec<u32>, Vec<usize>> = HashMap::new();
        for (i, b) in b_cands.iter().enumerate() {
            indice
                .entry(pub0.iter().map(|k| b[*k]).collect())
                .or_default()
                .push(i);
        }
        let g0 = grande(1) + grande(2);
        let mut possiveis: HashMap<(u8, usize), BTreeSet<u32>> = HashMap::new();
        let mut solucoes = 0usize;
        for a in &a_cands {
            let chave: Option<Vec<u32>> = pub0
                .iter()
                .map(|k| todas_reais[*k].checked_sub(a[*k]))
                .collect();
            let Some(chave) = chave else { continue };
            for &bi in indice.get(&chave).into_iter().flatten() {
                let b = &b_cands[bi];
                let ok = chaves0
                    .iter()
                    .enumerate()
                    .all(|(k, c)| admite(0, c, a[k] + b[k], g0));
                if !ok {
                    continue;
                }
                solucoes += 1;
                for k in 0..chaves0.len() {
                    possiveis.entry((1, k)).or_default().insert(a[k]);
                    possiveis.entry((2, k)).or_default().insert(b[k]);
                    possiveis.entry((0, k)).or_default().insert(a[k] + b[k]);
                }
            }
        }
        (chaves0, possiveis, solucoes)
    }

    #[test]
    fn toda_celula_suprimida_admite_pelo_menos_dois_valores() {
        let mut casos_com_supressao = 0;
        for semente in 1..=8u64 {
            let folhas = caso(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15), 5);
            let dados: Vec<DadosRecorte> = {
                let a = folhas[0].dados();
                let b = folhas[1].dados();
                let todas = DadosRecorte {
                    t1: a
                        .t1
                        .iter()
                        .zip(&b.t1)
                        .map(|(x, y)| x.iter().zip(y).map(|(p, q)| p + q).collect())
                        .collect(),
                    t2: a
                        .t2
                        .iter()
                        .zip(&b.t2)
                        .map(|(x, y)| x.iter().zip(y).map(|(p, q)| p + q).collect())
                        .collect(),
                    t3: a.t3.iter().zip(&b.t3).map(|(p, q)| p + q).collect(),
                    divergentes: 0,
                };
                vec![todas, a, b]
            };
            let (v, eqs) = construir_sistema(&dados);
            let r = aplicar_supressao(&v, &eqs, 5);
            assert!(
                auditar(&r.estado, &v, &eqs, 5)
                    .iter()
                    .all(|c| r.insuficiente.contains(&(c.recorte, c.tabela))),
                "semente {semente}: resultado com célula exposta"
            );
            let (chaves, possiveis, solucoes) = possiveis(&folhas, &r, 5);
            assert!(
                solucoes >= 1,
                "semente {semente}: o próprio dado deve ser solução"
            );
            for (k, chave) in chaves.iter().enumerate() {
                for rr in 0..3u8 {
                    let c = CelulaId {
                        recorte: rr,
                        ..*chave
                    };
                    if r.estado[&c].suprimida() && !r.insuficiente.contains(&(rr, c.tabela)) {
                        casos_com_supressao += 1;
                        let n = possiveis[&(rr, k)].len();
                        assert!(n >= 2, "semente {semente}: {c:?} admite só {n} valor(es)");
                    }
                }
            }
        }
        eprintln!("células suprimidas verificadas: {casos_com_supressao}");
        assert!(casos_com_supressao > 0, "a semente não exercitou supressão");
    }

    #[test]
    fn tudo_pequeno_e_insuficiente() {
        let pequeno = |n: u32| DadosRecorte {
            t1: vec![vec![n, 0, 0], vec![0, n, 0], vec![0, 0, 0]],
            t2: vec![vec![n, 0, 0], vec![0, 0, 0]],
            t3: vec![n, n],
            divergentes: 0,
        };
        let (v, eqs) = construir_sistema(&[pequeno(2), pequeno(1), pequeno(1)]);
        let r = aplicar_supressao(&v, &eqs, 5);
        assert!(r.insuficiente.contains(&(0, Tabela::T1)));
        for (c, s) in &r.estado {
            if c.tabela == Tabela::T1 && !c.e_fixa() {
                assert!(s.suprimida(), "{c:?} deveria estar retida");
            }
        }
    }

    #[test]
    fn sistema_e_consistente_com_o_dado() {
        let f = &caso(7, 3)[0];
        let d = f.dados();
        let (v, eqs) = construir_sistema(&[d]);
        assert!(!eqs.is_empty());
        for e in &eqs {
            let soma: u32 = e.partes.iter().map(|p| v[p]).sum();
            assert_eq!(v[&e.total], soma, "{e:?}");
        }
    }
}
