//! SEP-043: testes de integração do núcleo das listagens de matrícula.
//! Só planilhas sintéticas geradas em tempo de teste, com nomes fictícios.

use research_hub_lib::db;
use research_hub_lib::error::AppError;
use research_hub_lib::listagens_cota::fixtures::{
    escrever_listagem_sintetica, escrever_listagem_sintetica_com, LinhaSintetica, OpcoesSinteticas,
};
use research_hub_lib::listagens_cota::{importar, Progresso};
use rusqlite::Connection;
use std::path::Path;

fn l<'a>(
    m: &'a str,
    nome: &'a str,
    sexo: &'a str,
    nasc: &'a str,
    cota: Option<&'a str>,
) -> LinhaSintetica<'a> {
    LinhaSintetica {
        matricula: m,
        nome,
        curso: "Curso Teste",
        situacao: "Matriculado",
        sexo,
        nascimento: nasc,
        forma: "Ampla Concorrência",
        cota,
    }
}

/// Pasta com 3 listagens válidas e 3 problemáticas + 1 fora do padrão.
fn montar_pasta(dir: &Path) {
    escrever_listagem_sintetica(
        &dir.join("listagem_2024_1.xlsx"),
        Some("Semestre letivo: 2024/1"),
        &[
            l("1001", "Ana Teste Um", "F", "01/01/2000", None),
            l(
                "1002",
                "Beto Teste Dois",
                "M",
                "02/02/1999",
                Some("Cota Teste"),
            ),
            l("1003", "", "F", "03/03/2001", None), // sem nome: rejeitada
            LinhaSintetica {
                forma: "Forma Inventada Teste",
                ..l("1004", "Fabi Teste Seis", "F", "07/07/2004", None)
            },
        ],
    )
    .unwrap();
    escrever_listagem_sintetica(
        &dir.join("listagem_2024_2.xlsx"),
        Some("Semestre letivo - 2024/2"),
        &[
            l("1001", "Ana Teste Um", "F", "01/01/2000", None),
            l("2001", "ANA TESTE UM", "F", "01/01/2000", None),
            l("3001", "Carla Teste Tres", "F", "03/03/1998", None),
            l("3002", "Carla Teste Tres", "F", "04/04/1997", None),
        ],
    )
    .unwrap();
    escrever_listagem_sintetica(
        &dir.join("listagem_2026_1.xlsx"),
        None,
        &[l("4001", "Dani Teste Quatro", "M", "05/05/2002", None)],
    )
    .unwrap();
    // fora do padrão de nome
    escrever_listagem_sintetica(&dir.join("dados.xlsx"), None, &[]).unwrap();
    // cabeçalho incompleto
    let opc = OpcoesSinteticas {
        colunas: vec!["Matrícula", "Nome", "Curso"],
        ..OpcoesSinteticas::default()
    };
    escrever_listagem_sintetica_com(
        &dir.join("listagem_2025_1.xlsx"),
        None,
        &[l("5001", "Eva Teste Cinco", "F", "06/06/2003", None)],
        &opc,
    )
    .unwrap();
    // título de período divergente do nome
    escrever_listagem_sintetica(
        &dir.join("listagem_2025_2.xlsx"),
        Some("Semestre letivo: 2024/2"),
        &[l("6001", "Fabio Teste Seis", "M", "07/07/2004", None)],
    )
    .unwrap();
}

/// Todas as colunas de todas as `lc_*`, exceto `importado_em`, ordenadas.
fn dump_lc(conn: &Connection) -> Vec<String> {
    let mut saida = Vec::new();
    for t in research_hub_lib::registry::listagens_cota_tables() {
        let mut st = conn.prepare(&format!("SELECT * FROM {t}")).unwrap();
        let nomes: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
        let linhas = st
            .query_map([], |r| {
                let mut partes = Vec::new();
                for (i, n) in nomes.iter().enumerate() {
                    if n == "importado_em" {
                        continue;
                    }
                    let v: rusqlite::types::Value = r.get(i)?;
                    partes.push(format!("{n}={v:?}"));
                }
                Ok(format!("{t}|{}", partes.join("|")))
            })
            .unwrap();
        for x in linhas {
            saida.push(x.unwrap());
        }
    }
    saida.sort();
    saida
}

#[test]
fn importacao_resume_e_e_idempotente() {
    let dir = tempfile::tempdir().unwrap();
    montar_pasta(dir.path());
    let conn = db::open_in_memory().unwrap();

    let mut eventos: Vec<Progresso> = Vec::new();
    let r = importar(&conn, &[dir.path().to_path_buf()], |p| eventos.push(p)).unwrap();

    assert_eq!(r.arquivos_lidos.len(), 3);
    assert_eq!(r.arquivos_rejeitados.len(), 2);
    let motivos: Vec<&str> = r
        .arquivos_rejeitados
        .iter()
        .map(|a| a.motivo.as_str())
        .collect();
    assert!(motivos
        .iter()
        .any(|m| m.contains("colunas") && m.contains("Nascimento")));
    assert!(motivos.iter().any(|m| m.contains("diverge")));
    assert_eq!(r.arquivos_ignorados.len(), 1);
    assert_eq!(r.arquivos_ignorados[0].nome_arquivo, "dados.xlsx");
    assert_eq!(r.arquivos_com_aviso, 1, "só a listagem sem título");
    assert_eq!(
        (r.linhas_lidas, r.linhas_validas, r.linhas_rejeitadas),
        (9, 8, 1)
    );
    assert_eq!(r.rejeicoes_por_motivo.len(), 1);
    assert_eq!(r.rejeicoes_por_motivo[0].quantidade, 1);
    assert_eq!(r.rejeicoes_por_motivo[0].linhas_exemplo[0].linha, 6);
    assert_eq!(r.matriculas_unicas, 7);
    assert_eq!(r.pessoas_agrupadas, 6);
    assert_eq!(r.periodos, vec!["2024/1", "2024/2", "2026/1"]);
    assert_eq!(
        r.formas_nao_catalogadas,
        vec!["Forma Inventada Teste".to_string()]
    );
    assert!(!r.substituiu_anterior);
    assert!(!r.importado_em.is_empty());

    // fases do progresso, em ordem
    let fases: Vec<&str> = eventos.iter().map(|e| e.fase.as_str()).collect();
    let mut sem_repetir = fases.clone();
    sem_repetir.dedup();
    assert_eq!(
        sem_repetir,
        vec!["lendo", "consolidando", "gravando", "concluido"]
    );
    assert!(eventos
        .iter()
        .all(|e| e.arquivo.as_deref().map_or(true, |n| !n.contains('/'))));

    // nenhum valor de nascimento em nenhuma coluna de lc_*
    let primeiro = dump_lc(&conn);
    for linha in &primeiro {
        for nasc in ["01/01/2000", "2000-01-01", "1999", "1998", "1997", "2002"] {
            assert!(
                !linha.contains(nasc),
                "vazou nascimento ({nasc}) em {linha}"
            );
        }
        assert!(!linha.contains("Ana Teste"), "nome bruto persistido");
    }

    // reimportar: mesmo conteúdo, mesmas chaves, mesmas contagens (SC-003)
    let r2 = importar(&conn, &[dir.path().to_path_buf()], |_| {}).unwrap();
    assert!(r2.substituiu_anterior);
    assert_eq!(r2.matriculas_unicas, r.matriculas_unicas);
    assert_eq!(r2.pessoas_agrupadas, r.pessoas_agrupadas);
    assert_eq!(dump_lc(&conn), primeiro);
    let chaves: Vec<String> = conn
        .prepare("SELECT chave FROM lc_pessoas ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|x| x.unwrap())
        .collect();
    assert_eq!(
        chaves,
        vec!["P000001", "P000002", "P000003", "P000004", "P000005", "P000006"]
    );
}

#[test]
fn falhas_de_entrada_preservam_a_base_anterior() {
    let bom = tempfile::tempdir().unwrap();
    montar_pasta(bom.path());
    let conn = db::open_in_memory().unwrap();
    importar(&conn, &[bom.path().to_path_buf()], |_| {}).unwrap();
    let antes = dump_lc(&conn);

    // pasta inexistente
    let r = importar(&conn, &[bom.path().join("nao_existe")], |_| {});
    assert!(matches!(r, Err(AppError::Validation(_))));
    // pasta vazia
    let vazia = tempfile::tempdir().unwrap();
    let r = importar(&conn, &[vazia.path().to_path_buf()], |_| {});
    assert!(matches!(r, Err(AppError::Validation(_))));
    // sem caminhos
    assert!(matches!(
        importar(&conn, &[], |_| {}),
        Err(AppError::Validation(_))
    ));
    // todos rejeitados
    let ruim = tempfile::tempdir().unwrap();
    escrever_listagem_sintetica(
        &ruim.path().join("listagem_2025_2.xlsx"),
        Some("Semestre letivo: 2024/2"),
        &[l("6001", "Fabio Teste Seis", "M", "07/07/2004", None)],
    )
    .unwrap();
    let r = importar(&conn, &[ruim.path().to_path_buf()], |_| {});
    assert!(matches!(r, Err(AppError::Validation(_))));

    assert_eq!(dump_lc(&conn), antes, "base anterior intacta");
}

#[test]
fn arquivos_explicitos_sao_aceitos() {
    let dir = tempfile::tempdir().unwrap();
    montar_pasta(dir.path());
    let conn = db::open_in_memory().unwrap();
    let r = importar(&conn, &[dir.path().join("listagem_2024_1.xlsx")], |_| {}).unwrap();
    assert_eq!(r.periodos, vec!["2024/1"]);
    assert_eq!(r.pessoas_agrupadas, 3);
}

// ---------------------------------------------------------------- visão (US3)

fn lf<'a>(
    m: &'a str,
    nome: &'a str,
    sexo: &'a str,
    forma: &'a str,
    cota: Option<&'a str>,
) -> LinhaSintetica<'a> {
    LinhaSintetica {
        forma,
        ..l(m, nome, sexo, "01/01/2000", cota)
    }
}

fn bolsa_json(id: i64, nome: &str, remunerada: bool) -> serde_json::Value {
    serde_json::json!({
        "id": id, "person_id": id, "person_name": nome, "status": "Ativa",
        "start_date": "2024-03-01 00:00:00.000000", "end_date": null,
        "fellowship": {"name": "Bolsa Teste",
            "value": if remunerada { 400.0 } else { 0.0 },
            "sponsor_name": if remunerada { "Fapes" } else { "Voluntário" }}
    })
}

#[test]
fn visao_de_ponta_a_ponta() {
    use research_hub_lib::listagens_cota::agregacao::{agregados_do_banco, montar_view};
    use research_hub_lib::listagens_cota::Data;

    let dir = tempfile::tempdir().unwrap();
    escrever_listagem_sintetica(
        &dir.path().join("listagem_2024_1.xlsx"),
        None,
        &[
            lf(
                "1001",
                "Ana Teste Um",
                "F",
                "SISU - Deficiência e escola pública",
                Some("Candidato com deficiência"),
            ),
            lf(
                "1002",
                "Beto Teste Dois",
                "M",
                "Ampla Concorrência",
                Some("Não possui"),
            ),
            lf(
                "1003",
                "Carla Teste Tres",
                "F",
                "Transferência Interna",
                None,
            ),
        ],
    )
    .unwrap();
    escrever_listagem_sintetica(
        &dir.path().join("listagem_2024_2.xlsx"),
        None,
        &[
            lf(
                "1002",
                "Beto Teste Dois",
                "M",
                "Ampla Concorrência",
                Some("Não possui"),
            ),
            lf(
                "1004",
                "Dani Teste Quatro",
                "M",
                "SISU - PPI e escola pública",
                Some("Não possui"),
            ),
        ],
    )
    .unwrap();
    let conn = db::open_in_memory().unwrap();
    importar(&conn, &[dir.path().to_path_buf()], |_| {}).unwrap();
    let itens = vec![
        bolsa_json(1, "Ana Teste Um", true),
        bolsa_json(2, "Beto Teste Dois", false),
        bolsa_json(3, "Carla Teste Tres", true),
        bolsa_json(4, "Dani Teste Quatro", true),
        bolsa_json(5, "Eva Sem Listagem", false),
    ];
    conn.execute(
        "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
        [serde_json::Value::Array(itens).to_string()],
    )
    .unwrap();
    let hoje = Data::novo(2026, 6, 1).unwrap();
    let (brutos, estado) = agregados_do_banco(&conn, hoje).unwrap();
    assert_eq!(estado, "ok");
    let [todas, rem, vol] = &brutos;

    // Contagens ANTES da supressão (a visão pública esconde tudo aqui: 4 pessoas).
    assert_eq!(todas.t1, [[1, 0, 0], [0, 2, 0], [1, 0, 0]]);
    assert_eq!(todas.t1_total_geral(), 4);
    // T2: só a cotista (PcD, feminina)
    assert_eq!(todas.t2[0], [1, 0, 0]);
    assert_eq!(todas.t2_total_geral(), 1);
    // T3: 4 formas distintas, soma = vinculados
    assert_eq!(todas.t3.len(), 4);
    assert_eq!(todas.t3_total(), 4);
    // divergência (US3-2): Dani (cota sem reserva + forma de ação afirmativa)
    assert_eq!(todas.divergentes, 1);
    // cobertura soma o total nos 3 recortes (SC-005)
    for (a, total, vinc) in [(todas, 5, 4), (rem, 3, 3), (vol, 2, 1)] {
        let c = &a.cobertura;
        assert_eq!((c.total_bolsistas, c.vinculados), (total, vinc));
        assert_eq!(
            c.vinculados + c.ambiguos + c.bolsa_anterior + c.sem_correspondencia,
            c.total_bolsistas
        );
    }
    assert_eq!(todas.cobertura.percentual_vinculado, 80.0);
    // trocar o filtro altera os totais
    assert_eq!(rem.t1, [[1, 0, 0], [0, 1, 0], [1, 0, 0]]);
    assert_eq!(vol.t1_total_geral(), 1);
    assert_eq!(vol.divergentes, 0);
    // linhas de T3 são as mesmas nos 3 recortes
    assert_eq!(rem.t3.len(), 4);
    assert_eq!(vol.t3.len(), 4);

    // Visão pública: com 4 pessoas tudo fica abaixo do limiar.
    let v = |f: &str| montar_view(&conn, f, 5, hoje).unwrap();
    let publica = v("todas");
    assert_eq!(publica.estado, "dados_insuficientes");
    assert!(publica.resposta_principal.total_geral.valor.is_none());
    assert_eq!(publica.cobertura.vinculados, 4);
    assert!(matches!(
        montar_view(&conn, "x", 5, hoje),
        Err(AppError::Validation(_))
    ));
}

#[test]
fn revisao_complementa_os_vinculados_e_nao_entra_nas_contagens() {
    use research_hub_lib::listagens_cota::agregacao::agregados_do_banco;
    use research_hub_lib::listagens_cota::{listar_revisao, Data};

    let dir = tempfile::tempdir().unwrap();
    escrever_listagem_sintetica(
        &dir.path().join("listagem_2024_1.xlsx"),
        None,
        &[
            // homônimos com nascimentos diferentes = duas pessoas
            l("1001", "Ana Teste Um", "F", "01/01/2000", None),
            l("1002", "Ana Teste Um", "F", "05/05/1999", None),
            l("1003", "Beto Teste Dois", "M", "02/02/1999", None),
            l("1004", "Carla Silva Souza", "F", "03/03/2001", None),
        ],
    )
    .unwrap();
    let conn = db::open_in_memory().unwrap();
    importar(&conn, &[dir.path().to_path_buf()], |_| {}).unwrap();
    let bolsa = |id: i64, nome: &str, remunerada: bool, ini: &str, fim: Option<&str>| {
        serde_json::json!({
            "id": id, "person_id": id, "person_name": nome, "status": "Ativa",
            "start_date": format!("{ini} 00:00:00.000000"),
            "end_date": fim.map(|f| format!("{f} 00:00:00.000000")),
            "fellowship": {"name": "Bolsa Teste",
                "value": if remunerada { 400.0 } else { 0.0 },
                "sponsor_name": if remunerada { "Fapes" } else { "Voluntário" }}
        })
    };
    let itens = vec![
        bolsa(1, "Ana Teste Um", true, "2024-03-01", None), // ambígua
        bolsa(2, "Beto Teste Dois", false, "2024-03-01", None), // vinculado
        bolsa(3, "Carla Souza", true, "2024-03-01", None),  // variação de nome
        bolsa(4, "Davi Anterior", true, "2018-03-01", Some("2019-12-31")), // bolsa anterior
        bolsa(5, "Eva Ausente", false, "2024-03-01", None), // sem correspondência
    ];
    conn.execute(
        "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
        [serde_json::Value::Array(itens).to_string()],
    )
    .unwrap();
    let hoje = Data::novo(2026, 6, 1).unwrap();

    let revisao = listar_revisao(&conn, "todas", None, hoje).unwrap();
    let situacoes: Vec<(&str, i64)> = revisao
        .iter()
        .map(|i| (i.situacao.as_str(), i.person_id))
        .collect();
    assert_eq!(
        situacoes,
        vec![
            ("ambiguo", 1),
            ("bolsa_anterior", 4),
            ("sem_correspondencia", 3),
            ("sem_correspondencia", 5)
        ]
    );
    assert_eq!(revisao[0].candidatos, 2);
    assert!(
        revisao
            .iter()
            .find(|i| i.person_id == 3)
            .unwrap()
            .possivel_variacao_nome
    );

    let (brutos, _) = agregados_do_banco(&conn, hoje).unwrap();
    let todas = &brutos[0];
    // união da revisão com os vinculados = total de bolsistas
    assert_eq!(todas.cobertura.total_bolsistas, 5);
    assert_eq!(todas.cobertura.vinculados + revisao.len(), 5);
    // ninguém da revisão entra nas contagens de T1
    assert_eq!(todas.t1_total_geral() as usize, todas.cobertura.vinculados);
    assert_eq!(todas.t1_total_geral(), 1);
    // nos recortes também
    for (i, f) in ["remunerada", "voluntaria"].iter().enumerate() {
        let rev = listar_revisao(&conn, f, None, hoje).unwrap();
        let a = &brutos[i + 1];
        assert_eq!(
            a.cobertura.vinculados + rev.len(),
            a.cobertura.total_bolsistas,
            "{f}"
        );
    }
}

#[test]
fn gitignore_protege_listagens_e_importar_nao_cria_xlsx_no_repositorio() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let gitignore = std::fs::read_to_string(raiz.join(".gitignore")).unwrap();
    let linhas: Vec<&str> = gitignore.lines().map(str::trim).collect();
    assert!(
        linhas.contains(&"dados-locais/"),
        ".gitignore sem dados-locais/"
    );
    assert!(
        linhas.contains(&"listagem_*.xlsx"),
        ".gitignore sem listagem_*.xlsx"
    );

    fn xlsx_em(dir: &Path, achados: &mut Vec<std::path::PathBuf>) {
        let Ok(entradas) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entradas.flatten() {
            let p = e.path();
            let nome = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !matches!(
                    nome.as_str(),
                    "target" | "node_modules" | ".git" | "dados-locais"
                ) {
                    xlsx_em(&p, achados);
                }
            } else if nome.ends_with(".xlsx") {
                achados.push(p);
            }
        }
    }
    let mut antes = Vec::new();
    xlsx_em(&raiz, &mut antes);

    // importa de uma pasta temporária (fora do repositório)
    let dir = tempfile::tempdir().unwrap();
    escrever_listagem_sintetica(
        &dir.path().join("listagem_2024_1.xlsx"),
        None,
        &[l("1001", "Ana Teste Um", "F", "01/01/2000", None)],
    )
    .unwrap();
    let conn = db::open_in_memory().unwrap();
    importar(&conn, &[dir.path().to_path_buf()], |_| {}).unwrap();

    let mut depois = Vec::new();
    xlsx_em(&raiz, &mut depois);
    assert_eq!(
        antes, depois,
        "a importação criou .xlsx dentro do repositório"
    );
}
