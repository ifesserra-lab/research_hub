//! SEP-043 / T090 (SC-010): verificação opt-in com dados reais locais.
//!
//! `#[ignore]`: só roda com `--ignored`. Imprime e compara APENAS contagens
//! agregadas antes da supressão; nunca nomes, matrículas ou datas.
//!
//! Variáveis: `RH_LISTAGENS_DIR` (padrão `../dados-locais/listagens`) e UMA
//! fonte de bolsistas: `RH_ADVISORSHIPS_JSON` (padrão
//! `../exports/advisorships_canonical.json`) ou `RH_HORIZON_V2_PACKAGE`.

use research_hub_lib::db;
use research_hub_lib::listagens_cota::agregacao::{agregados_de_bolsistas, view_de_brutos};
use research_hub_lib::listagens_cota::bolsistas::{
    bolsistas_de_json, bolsistas_do_banco, ExtracaoBolsistas,
};
use research_hub_lib::listagens_cota::{importar, Data, LIMIAR_PADRAO};
use std::path::PathBuf;

fn caminho_padrao(var: &str, padrao: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(padrao),
    }
}

fn definida(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[test]
#[ignore = "opt-in: requer dados reais locais (RH_LISTAGENS_DIR e uma fonte de bolsistas)"]
fn verifica_sc010_com_dados_reais() {
    let pasta = caminho_padrao("RH_LISTAGENS_DIR", "../dados-locais/listagens");
    assert!(
        pasta.is_dir(),
        "Pasta de listagens ausente: defina RH_LISTAGENS_DIR (padrao ../dados-locais/listagens)."
    );
    let pacote = definida("RH_HORIZON_V2_PACKAGE");
    let json_definido = definida("RH_ADVISORSHIPS_JSON");
    assert!(
        !(pacote.is_some() && json_definido.is_some()),
        "Defina apenas UMA fonte de bolsistas: RH_ADVISORSHIPS_JSON ou RH_HORIZON_V2_PACKAGE."
    );
    let usa_json = pacote.is_none();

    let mut conn = db::open_in_memory().expect("banco temporario");
    let resumo = importar(&conn, &[pasta], |_| {}).expect("importar listagens");
    println!(
        "listagens: {} arquivos, {} matriculas, {} pessoas",
        resumo.arquivos_lidos.len(),
        resumo.matriculas_unicas,
        resumo.pessoas_agrupadas
    );

    let extracao: ExtracaoBolsistas = if let Some(pacote) = pacote {
        let bytes = std::fs::read(&pacote)
            .expect("Pacote Horizon v2 ilegivel: confira RH_HORIZON_V2_PACKAGE.");
        let dados = std::env::temp_dir().join(format!("rh-lc-real-{}", std::process::id()));
        std::fs::create_dir_all(&dados).unwrap();
        let r =
            research_hub_lib::import::import_horizon_v2_archive(&mut conn, &bytes, &dados, |_| {});
        let _ = std::fs::remove_dir_all(&dados);
        r.expect("importar pacote Horizon v2");
        bolsistas_do_banco(&conn).expect("bolsistas do banco")
    } else {
        let json = json_definido.unwrap_or_else(|| {
            caminho_padrao(
                "RH_ADVISORSHIPS_JSON",
                "../exports/advisorships_canonical.json",
            )
        });
        let bytes = std::fs::read(&json)
            .expect("JSON de bolsistas ausente: defina RH_ADVISORSHIPS_JSON ou use o padrao ../exports/advisorships_canonical.json.");
        bolsistas_de_json(&bytes).expect("bolsistas do JSON")
    };

    let hoje = Data::hoje();
    let (brutos, estado) = agregados_de_bolsistas(&conn, &extracao, hoje).expect("agregados");
    let a = &brutos[0]; // recorte "todas", antes da supressao
    let c = &a.cobertura;
    let t1 = |i: usize| (a.t1_total_linha(i), a.t1[i][0], a.t1[i][1]);
    let t2 = |i: usize| a.t2_total_linha(i);
    println!("estado={estado} total={}", c.total_bolsistas);
    println!(
        "cobertura: vinculados={} ambiguos={} bolsa_anterior={} sem_correspondencia={}",
        c.vinculados, c.ambiguos, c.bolsa_anterior, c.sem_correspondencia
    );
    println!(
        "cotistas={:?} nao_cotistas={:?} nao_informado={:?}",
        t1(0),
        t1(1),
        t1(2)
    );
    println!(
        "macro: PcD={} PPI={} EP+renda={} EP={} Outras={}",
        t2(0),
        t2(1),
        t2(2),
        t2(3),
        t2(4)
    );

    // Invariantes validos para qualquer fonte.
    assert_eq!(
        c.vinculados + c.ambiguos + c.bolsa_anterior + c.sem_correspondencia,
        c.total_bolsistas,
        "soma da cobertura difere do total"
    );
    assert_eq!(
        a.t1_total_linha(0),
        (0..5).map(t2).sum::<u32>(),
        "cotistas difere da soma das macrocategorias"
    );
    assert_eq!(
        a.t1_total_geral() as usize,
        c.vinculados,
        "T1 difere dos vinculados"
    );

    // Suprimida, recorte "todas": so contagens de situacao das celulas.
    let v = view_de_brutos(&brutos, 0, LIMIAR_PADRAO, estado);
    let (mut pub_, mut menor, mut x) = (0, 0, 0);
    for t in [
        &v.resposta_principal,
        &v.macrocategorias,
        &v.formas_ingresso,
    ] {
        let mut celulas: Vec<&_> = t
            .linhas
            .iter()
            .flat_map(|l| l.celulas.iter().chain([&l.total]))
            .collect();
        celulas.extend(t.total_colunas.iter().chain([&t.total_geral]));
        for ce in celulas {
            match ce.exibicao.as_str() {
                "x" => x += 1,
                s if s.starts_with('<') => menor += 1,
                _ => pub_ += 1,
            }
        }
    }
    println!("view(todas, limiar {LIMIAR_PADRAO}): estado={} publicadas={pub_} menor_que_L={menor} x={x}", v.estado);

    if usa_json {
        assert_eq!(c.total_bolsistas, 365, "total de bolsistas");
        assert_eq!(
            (
                c.vinculados,
                c.ambiguos,
                c.bolsa_anterior,
                c.sem_correspondencia
            ),
            (268, 0, 90, 7),
            "cobertura"
        );
        assert_eq!(t1(0), (99, 46, 53), "cotistas (total, F, M)");
        assert_eq!(t1(1), (158, 42, 116), "nao cotistas (total, F, M)");
        assert_eq!(t1(2), (11, 3, 8), "nao informados (total, F, M)");
        assert_eq!(
            (t2(1), t2(2), t2(3), t2(0), t2(4)),
            (57, 19, 17, 6, 0),
            "macro PPI, EP+renda, EP, PcD, Outras"
        );
    } else {
        assert_eq!(c.ambiguos, 0, "ambiguos entre vinculados");
    }
}
