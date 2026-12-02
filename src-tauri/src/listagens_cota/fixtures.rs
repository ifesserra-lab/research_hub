//! SEP-043: gerador de planilhas `.xlsx` sintéticas para os testes (R12).
//!
//! Nunca use dados reais aqui: só nomes obviamente fictícios. `pub` +
//! `#[doc(hidden)]` para que os testes de integração (`tests/`) o reutilizem,
//! seguindo o precedente `write_synthetic_egressos_dados_repo`.

use std::io::{self, Write};
use std::path::Path;

/// Cabeçalhos reais do leiaute, na ordem original.
pub const CABECALHOS: [&str; 8] = [
    "Matrícula",
    "Nome",
    "Curso",
    "Situação Matrícula",
    "Sexo",
    "Nascimento",
    "Desc_Forma_Ingresso_Matricula",
    "Desc_Cota",
];

#[derive(Debug, Clone, Default)]
pub struct LinhaSintetica<'a> {
    pub matricula: &'a str,
    pub nome: &'a str,
    pub curso: &'a str,
    pub situacao: &'a str,
    pub sexo: &'a str,
    /// Texto `dd/mm/aaaa`.
    pub nascimento: &'a str,
    pub forma: &'a str,
    pub cota: Option<&'a str>,
}

/// Variações do leiaute para os testes do leitor.
#[derive(Debug, Clone)]
pub struct OpcoesSinteticas {
    /// Linha (base 1) do cabeçalho; o padrão é 3 (título na 1, vazia na 2).
    pub linha_cabecalho: u32,
    /// Colunas escritas, na ordem de escrita (omitir = remover da lista).
    pub colunas: Vec<&'static str>,
    /// Grava a matrícula como célula numérica em vez de texto.
    pub matricula_numerica: bool,
}

impl Default for OpcoesSinteticas {
    fn default() -> Self {
        OpcoesSinteticas {
            linha_cabecalho: 3,
            colunas: CABECALHOS.to_vec(),
            matricula_numerica: false,
        }
    }
}

pub fn escrever_listagem_sintetica(
    caminho: &Path,
    titulo: Option<&str>,
    linhas: &[LinhaSintetica],
) -> io::Result<()> {
    escrever_listagem_sintetica_com(caminho, titulo, linhas, &OpcoesSinteticas::default())
}

pub fn escrever_listagem_sintetica_com(
    caminho: &Path,
    titulo: Option<&str>,
    linhas: &[LinhaSintetica],
    opcoes: &OpcoesSinteticas,
) -> io::Result<()> {
    let arquivo = std::fs::File::create(caminho)?;
    let mut zip = zip::ZipWriter::new(arquivo);
    let o: zip::write::FileOptions<()> =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut parte = |nome: &str, conteudo: &str| -> io::Result<()> {
        zip.start_file(nome, o).map_err(io::Error::other)?;
        zip.write_all(conteudo.as_bytes())
    };
    parte(
        "[Content_Types].xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
    )?;
    parte(
        "_rels/.rels",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
    )?;
    parte(
        "xl/workbook.xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Listagem" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
    )?;
    parte(
        "xl/_rels/workbook.xml.rels",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
    )?;

    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    if let Some(t) = titulo {
        xml.push_str(&format!(r#"<row r="1">{}</row>"#, celula_texto(0, 1, t)));
    }
    let cab = opcoes.linha_cabecalho.max(1);
    xml.push_str(&format!(r#"<row r="{cab}">"#));
    for (i, nome) in opcoes.colunas.iter().enumerate() {
        xml.push_str(&celula_texto(i, cab, nome));
    }
    xml.push_str("</row>");
    for (n, l) in linhas.iter().enumerate() {
        let r = cab + 1 + n as u32;
        xml.push_str(&format!(r#"<row r="{r}">"#));
        for (i, nome) in opcoes.colunas.iter().enumerate() {
            let valor: Option<&str> = match *nome {
                "Matrícula" => Some(l.matricula),
                "Nome" => Some(l.nome),
                "Curso" => Some(l.curso),
                "Situação Matrícula" => Some(l.situacao),
                "Sexo" => Some(l.sexo),
                "Nascimento" => Some(l.nascimento),
                "Desc_Forma_Ingresso_Matricula" => Some(l.forma),
                "Desc_Cota" => l.cota,
                _ => None,
            };
            let Some(v) = valor else { continue };
            if *nome == "Matrícula" && opcoes.matricula_numerica {
                xml.push_str(&format!(r#"<c r="{}{r}"><v>{v}</v></c>"#, coluna_letra(i)));
            } else {
                xml.push_str(&celula_texto(i, r, v));
            }
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData>");
    if titulo.is_some() {
        xml.push_str(&format!(
            r#"<mergeCells count="1"><mergeCell ref="A1:{}1"/></mergeCells>"#,
            coluna_letra(opcoes.colunas.len().saturating_sub(1))
        ));
    }
    xml.push_str("</worksheet>");
    parte("xl/worksheets/sheet1.xml", &xml)?;
    zip.finish().map_err(io::Error::other)?;
    Ok(())
}

fn coluna_letra(i: usize) -> char {
    (b'A' + i as u8) as char
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn celula_texto(coluna: usize, linha: u32, texto: &str) -> String {
    format!(
        r#"<c r="{}{linha}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
        coluna_letra(coluna),
        escapar(texto)
    )
}

/// Bytes-sentinela das tabelas `lc_*` usados pelos testes de exclusão (R14).
pub const SENTINELA_LC_NOME: &str = "SENTINELA_LC_NOME";
pub const SENTINELA_LC_COTA: &str = "SENTINELA_LC_COTA";

/// Popula as 4 tabelas `lc_*` com valores-sentinela.
pub fn semear_sentinelas_lc(conn: &rusqlite::Connection) {
    conn.execute(
        "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
         linhas_rejeitadas, avisos_json, importado_em) VALUES ('listagem_2024_1.xlsx', 2024, 1, 1, 1, 0, '[]', '2026-01-01T00:00:00Z')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (1, 'P000001', ?1)",
        [SENTINELA_LC_NOME],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, forma_ingresso, \
         cota, periodo_mais_recente) VALUES ('MATSENTINELA', 1, 'C', 'S', 'F', 'F', ?1, 4048)",
        [SENTINELA_LC_COTA],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES ('MATSENTINELA', 4048)",
        [],
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{open_workbook, Data, Reader, Xlsx};

    fn linha(m: &'static str, nome: &'static str) -> LinhaSintetica<'static> {
        LinhaSintetica {
            matricula: m,
            nome,
            curso: "Curso Teste",
            situacao: "Matriculado",
            sexo: "F",
            nascimento: "01/02/2000",
            forma: "Ampla Concorrência",
            cota: None,
        }
    }

    #[test]
    fn gera_xlsx_legivel_pelo_calamine() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("listagem_2024_1.xlsx");
        let linhas = [
            linha("1001", "Ana Teste Um"),
            linha("1002", "Beto Teste Dois"),
        ];
        escrever_listagem_sintetica(&p, Some("Semestre letivo: 2024/1"), &linhas).unwrap();

        let mut wb: Xlsx<_> = open_workbook(&p).unwrap();
        let nome = wb.sheet_names()[0].clone();
        let range = wb.worksheet_range(&nome).unwrap();
        let rows: Vec<_> = range.rows().collect();
        assert_eq!(rows.len(), 5, "título + vazia + cabeçalho + 2 linhas");
        assert_eq!(rows[0][0], Data::String("Semestre letivo: 2024/1".into()));
        assert_eq!(rows[2][0], Data::String("Matrícula".into()));
        assert_eq!(rows[2][7], Data::String("Desc_Cota".into()));
        assert_eq!(rows[3][1], Data::String("Ana Teste Um".into()));
        assert_eq!(rows[4][1], Data::String("Beto Teste Dois".into()));
    }

    #[test]
    fn opcoes_variam_cabecalho_e_colunas() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.xlsx");
        let opc = OpcoesSinteticas {
            linha_cabecalho: 5,
            colunas: vec!["Nome", "Matrícula"],
            matricula_numerica: true,
        };
        escrever_listagem_sintetica_com(&p, None, &[linha("1001", "Ana Teste Um")], &opc).unwrap();
        let mut wb: Xlsx<_> = open_workbook(&p).unwrap();
        let nome = wb.sheet_names()[0].clone();
        let range = wb.worksheet_range(&nome).unwrap();
        let rows: Vec<_> = range.rows().collect();
        let achada = rows
            .iter()
            .position(|r| r.first() == Some(&Data::String("Nome".into())))
            .unwrap();
        assert!(matches!(rows[achada + 1][1], Data::Float(_) | Data::Int(_)));
    }
}
