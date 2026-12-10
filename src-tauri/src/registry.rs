//! Single source of truth for entity metadata (SEP-016, FR-006).
//!
//! Rust has no runtime reflection, so the Python trick of walking SQLAlchemy
//! metadata has no equivalent. Declaring it here also collapses a mapping that
//! is currently duplicated in three places in the Python/JS codebase — the
//! `postgres_adapter` dict, `link_service.column_map` and `EntityForm.getRoute`
//! — which is how `groups` vs `research_groups` drifts.

use crate::error::AppError;

pub struct EntityDef {
    /// What the frontend calls it (`/api/v1/groups` today, `invoke` arg tomorrow).
    pub route: &'static str,
    /// What SQLite and the canonical parquet call it.
    pub table: &'static str,
    pub columns: &'static [&'static str],
    /// Column used by free-text search, mirroring the Python name/title/username probe.
    pub search_column: Option<&'static str>,
    /// False for internal tables that never reach the canonical archive.
    pub exported: bool,
}

/// Columns sorted by `length()` instead of by value.
///
/// These hold JSON arrays of relationships, so ordering by the serialized text
/// would be meaningless; ordering by length approximates "how many links".
/// Verbatim from `DatabasePostgresAdapter.get_all` — a global name list, not a
/// per-entity one, and kept global for parity.
pub const SORT_BY_LENGTH: &[&str] = &[
    "initiatives",
    "research_groups",
    "groups",
    "knowledge_areas",
    "students",
    "advisorships",
    "articles",
    "awards",
    "organizations",
    "proficiencies",
    "fellowships",
    "languages",
    "professional_activities",
    "research_productions",
    "enrichment",
    "members",
    "leaders",
    "academic_education",
];

const PERSON_COLUMNS: &[&str] = &[
    "id", "name", "identification_id", "birthday", "cnpq_url", "google_scholar_url",
    "resume", "citation_names", "linkedin_url", "initiatives", "research_groups",
    "knowledge_areas", "academic_education", "articles", "advisorships",
    "classification", "classification_confidence", "classification_note",
    "role_evidence", "was_student", "was_staff", "campus",
];

const HV2_PERSON_COLUMNS: &[&str] = &[
    "id", "name", "identification_id", "birthday", "cnpq_url", "google_scholar_url",
    "resume", "citation_names", "linkedin_url", "initiatives", "research_groups",
    "knowledge_areas", "academic_education", "articles", "advisorships",
    "classification", "classification_confidence", "classification_note",
    "role_evidence", "was_student", "was_staff", "campus", "horizon_id",
];

pub const ENTITIES: &[EntityDef] = &[
    EntityDef {
        route: "admins",
        table: "admins",
        columns: &["id", "username", "hashed_password"],
        search_column: Some("username"),
        exported: false,
    },
    EntityDef {
        route: "researchers",
        table: "researchers",
        columns: PERSON_COLUMNS,
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "students",
        table: "students",
        columns: PERSON_COLUMNS,
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "articles",
        table: "articles",
        columns: &[
            "id", "title", "doi", "year", "type", "journal_conference", "volume",
            "pages", "campus",
        ],
        search_column: Some("title"),
        exported: true,
    },
    // The one place where route and table diverge. Centralized here on purpose.
    EntityDef {
        route: "groups",
        table: "research_groups",
        columns: &[
            "id", "name", "description", "short_name", "organization_id", "campus_id",
            "cnpq_url", "site", "organization", "campus", "knowledge_areas", "members",
            "leaders",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "initiatives",
        table: "initiatives",
        columns: &[
            "id", "name", "status", "description", "start_date", "end_date",
            "initiative_type_id", "initiative_type", "organization_id", "organization",
            "parent_id", "team", "demandante", "campus", "research_group",
            "knowledge_areas", "enrichment", "external_partner",
            "external_research_group",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "advisorships",
        table: "advisorships",
        columns: &[
            "id", "name", "status", "description", "start_date", "end_date", "campus",
            "advisorships", "team",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "awards",
        table: "awards",
        columns: &["id", "researcher_id", "title", "year", "campus"],
        search_column: Some("title"),
        exported: true,
    },
    EntityDef {
        route: "campuses",
        table: "campuses",
        // SEP-032: no "campus" field — the nested copy of the row itself was
        // an upstream export bug and the new package no longer carries it.
        // The physical `campus TEXT` column stays dormant in 001_init.sql.
        columns: &[
            "id", "name", "description", "short_name", "organization_id", "parent_id",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "organizations",
        table: "organizations",
        columns: &["id", "name", "description", "short_name", "campus"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "fellowships",
        table: "fellowships",
        columns: &["id", "name", "description", "value", "campus"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "proficiencies",
        table: "proficiencies",
        columns: &[
            "id", "researcher_id", "language_id", "comprehension", "speaking",
            "reading", "writing", "campus",
        ],
        // No name/title/username column: search is a no-op here, as in Python.
        search_column: None,
        exported: true,
    },
    EntityDef {
        route: "professional_activities",
        table: "professional_activities",
        columns: &[
            "id", "researcher_id", "organization_id", "institution", "institution_name",
            "institution_acronym", "institution_country", "period", "start_year",
            "end_year", "bond", "classification", "work_regime", "role_function",
            "activity_type", "current", "campus",
        ],
        // The Python probe only looks for name/title/username, so this column
        // was never searchable and the search box sat dead on the page.
        search_column: Some("institution_name"),
        exported: true,
    },
    EntityDef {
        route: "knowledge_areas",
        table: "knowledge_areas",
        columns: &["id", "name", "campus"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "languages",
        table: "languages",
        columns: &["id", "name", "campus"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "research_productions",
        table: "research_productions",
        columns: &[
            "id", "title", "year", "production_type_id", "publisher", "isbn", "edition",
            "book_title", "pages", "version", "platform", "link", "campus",
        ],
        search_column: Some("title"),
        exported: true,
    },
];

/// Resolve a frontend route. Unknown routes fail here, typed, instead of
/// reaching SQL — closing the surface that today accepts any string (FR-007).
pub fn by_route(route: &str) -> Result<&'static EntityDef, AppError> {
    ENTITIES
        .iter()
        .find(|e| e.route == route)
        .ok_or_else(|| AppError::UnknownEntity(route.to_string()))
}

/// SEP-033: seção SRC do registry. Propositalmente separada de `ENTITIES`:
/// os comandos genéricos do Horizon (crud.rs) só enxergam `ENTITIES`, então
/// `by_route("src_acoes")` falha por construção (FR-004).
pub const SRC_ENTITIES: &[EntityDef] = &[EntityDef {
    route: "src_acoes",
    table: "src_acoes",
    // Projeções + raw_json (data-model.md). As chaves de rótulo vivem DENTRO
    // de raw_json; aqui ficam só as colunas físicas.
    columns: &[
        "id", "acao_id", "raw_json", "processo", "titulo", "natureza", "tipo",
        "coordenador", "acao_vinculante", "campus", "total_participacoes",
    ],
    search_column: Some("titulo"),
    exported: false,
}];

/// Resolve a route in the SRC section (SEP-033). The generic Horizon commands
/// never call this — the domains stay separated at the registry level (FR-004).
pub fn by_src_route(route: &str) -> Result<&'static EntityDef, AppError> {
    SRC_ENTITIES
        .iter()
        .find(|e| e.route == route)
        .ok_or_else(|| AppError::UnknownEntity(route.to_string()))
}

pub fn exported() -> impl Iterator<Item = &'static EntityDef> {
    ENTITIES.iter().filter(|e| e.exported)
}

/// SEP-043: dados sensíveis das listagens de matrícula. Seção própria —
/// nenhum `by_*_route` a resolve e nada aqui é exportado (FR-024, FR-027).
pub const LISTAGENS_COTA_ENTITIES: &[EntityDef] = &[
    EntityDef {
        route: "lc_arquivos",
        table: "lc_arquivos",
        columns: &[
            "id", "nome_arquivo", "ano", "semestre", "linhas_lidas", "linhas_validas",
            "linhas_rejeitadas", "avisos_json", "importado_em",
        ],
        search_column: None,
        exported: false,
    },
    EntityDef {
        route: "lc_pessoas",
        table: "lc_pessoas",
        columns: &["id", "chave", "nome_normalizado"],
        search_column: None,
        exported: false,
    },
    EntityDef {
        route: "lc_matriculas",
        table: "lc_matriculas",
        columns: &[
            "matricula", "pessoa_id", "curso", "situacao", "sexo", "forma_ingresso", "cota",
            "periodo_mais_recente",
        ],
        search_column: None,
        exported: false,
    },
    EntityDef {
        route: "lc_matricula_periodos",
        table: "lc_matricula_periodos",
        columns: &["matricula", "periodo"],
        search_column: None,
        exported: false,
    },
];

/// As 4 tabelas `lc_*` (a remoção em cascata cobre a ordem); usado por
/// `limpar` e pela higienização de cópias de snapshot.
pub fn listagens_cota_tables() -> impl Iterator<Item = &'static str> {
    LISTAGENS_COTA_ENTITIES.iter().map(|e| e.table)
}

/// SEP-039 / SEP-044: Isolated entity catalog (`hv2_*` SQLite tables) for the new Horizon tab.
pub const HORIZON_V2_ENTITIES: &[EntityDef] = &[
    EntityDef {
        route: "researchers",
        table: "hv2_researchers",
        columns: HV2_PERSON_COLUMNS,
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "students",
        table: "hv2_students",
        columns: HV2_PERSON_COLUMNS,
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "articles",
        table: "hv2_articles",
        columns: &[
            "id", "title", "doi", "year", "type", "journal_conference", "volume",
            "pages", "campus", "horizon_id",
        ],
        search_column: Some("title"),
        exported: true,
    },
    EntityDef {
        route: "groups",
        table: "hv2_research_groups",
        columns: &[
            "id", "name", "description", "short_name", "organization_id", "campus_id",
            "cnpq_url", "site", "organization", "campus", "knowledge_areas", "members",
            "leaders", "horizon_id",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "initiatives",
        table: "hv2_initiatives",
        columns: &[
            "id", "name", "status", "description", "start_date", "end_date",
            "initiative_type_id", "initiative_type", "organization_id", "organization",
            "parent_id", "team", "demandante", "campus", "research_group",
            "knowledge_areas", "enrichment", "external_partner",
            "external_research_group", "horizon_id",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "advisorships",
        table: "hv2_advisorships",
        columns: &[
            "id", "name", "status", "description", "start_date", "end_date", "campus",
            "advisorships", "team", "horizon_id",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "awards",
        table: "hv2_awards",
        columns: &["id", "researcher_id", "title", "year", "campus", "horizon_id"],
        search_column: Some("title"),
        exported: true,
    },
    EntityDef {
        route: "campuses",
        table: "hv2_campuses",
        columns: &[
            "id", "name", "description", "short_name", "organization_id", "parent_id",
            "horizon_id",
        ],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "organizations",
        table: "hv2_organizations",
        columns: &["id", "name", "description", "short_name", "campus", "horizon_id"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "fellowships",
        table: "hv2_fellowships",
        columns: &["id", "name", "description", "value", "campus", "horizon_id"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "proficiencies",
        table: "hv2_proficiencies",
        columns: &[
            "id", "researcher_id", "language_id", "comprehension", "speaking",
            "reading", "writing", "campus", "horizon_id",
        ],
        search_column: None,
        exported: true,
    },
    EntityDef {
        route: "professional_activities",
        table: "hv2_professional_activities",
        columns: &[
            "id", "researcher_id", "organization_id", "institution", "institution_name",
            "institution_acronym", "institution_country", "period", "start_year",
            "end_year", "bond", "classification", "work_regime", "role_function",
            "activity_type", "current", "campus", "horizon_id",
        ],
        search_column: Some("institution_name"),
        exported: true,
    },
    EntityDef {
        route: "knowledge_areas",
        table: "hv2_knowledge_areas",
        columns: &["id", "name", "campus", "horizon_id"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "languages",
        table: "hv2_languages",
        columns: &["id", "name", "campus", "horizon_id"],
        search_column: Some("name"),
        exported: true,
    },
    EntityDef {
        route: "research_productions",
        table: "hv2_research_productions",
        columns: &[
            "id", "title", "year", "production_type_id", "publisher", "isbn", "edition",
            "book_title", "pages", "version", "platform", "link", "campus", "horizon_id",
        ],
        search_column: Some("title"),
        exported: true,
    },
];

pub fn by_horizon_v2_route(route: &str) -> Result<&'static EntityDef, AppError> {
    HORIZON_V2_ENTITIES
        .iter()
        .find(|e| e.route == route)
        .ok_or_else(|| AppError::UnknownEntity(route.to_string()))
}

pub fn horizon_v2_exported() -> impl Iterator<Item = &'static EntityDef> {
    HORIZON_V2_ENTITIES.iter().filter(|e| e.exported)
}

/// Columns holding a JSON list of links (SEP-031 FR-004, B-04b).
///
/// On merge, the duplicates' lists are added to the primary's without repeating
/// a link. `academic_education` and `enrichment` are records, not links, so they
/// stay out: the primary's value prevails, like any common field.
pub const LINK_LIST_COLUMNS: &[&str] = &[
    "initiatives",
    "research_groups",
    "knowledge_areas",
    "articles",
    "advisorships",
    "members",
    "leaders",
    "team",
];

/// One column of `from` that points at records of `target` (SEP-031 FR-016).
///
/// The value's shape is read at runtime: a JSON list of objects, a single object
/// or a bare identifier. `key` is the object field holding the id; `label` is the
/// field that repeats the target's name/title and follows the merge's resolved
/// value. Bare identifiers ignore both.
pub struct Reference {
    pub target: &'static str,
    pub from: &'static str,
    pub column: &'static str,
    pub key: &'static str,
    pub label: Option<&'static str>,
}

const fn link(target: &'static str, from: &'static str, column: &'static str, label: &'static str) -> Reference {
    Reference { target, from, column, key: "id", label: Some(label) }
}

const fn id_column(target: &'static str, from: &'static str, column: &'static str) -> Reference {
    Reference { target, from, column, key: "id", label: None }
}

/// Every reference between canonical entities, checked against
/// `exports_canonical.zip` on 2026-12-01: each column below hits its target's ids
/// 100%. Same routes in Legacy and Horizon v2, so one list serves both.
///
/// Deliberately absent:
/// - `researchers/students.advisorships`: those ids are sub-advisorships nested
///   inside `advisorships.advisorships`, not rows of the `advisorships` table.
/// - person links when merging `students`: student ids are a subset of
///   researcher ids (one person space), so people are redirected only when the
///   `researchers` table is merged.
pub const REFERENCES: &[Reference] = &[
    // articles
    link("articles", "researchers", "articles", "title"),
    link("articles", "students", "articles", "title"),
    // initiatives
    link("initiatives", "researchers", "initiatives", "name"),
    link("initiatives", "students", "initiatives", "name"),
    id_column("initiatives", "initiatives", "parent_id"),
    // research groups
    link("groups", "researchers", "research_groups", "name"),
    link("groups", "students", "research_groups", "name"),
    link("groups", "initiatives", "research_group", "name"),
    // knowledge areas
    link("knowledge_areas", "researchers", "knowledge_areas", "name"),
    link("knowledge_areas", "students", "knowledge_areas", "name"),
    link("knowledge_areas", "groups", "knowledge_areas", "name"),
    link("knowledge_areas", "initiatives", "knowledge_areas", "name"),
    // campuses: every `campus` object, plus the bare ids
    link("campuses", "researchers", "campus", "name"),
    link("campuses", "students", "campus", "name"),
    link("campuses", "articles", "campus", "name"),
    link("campuses", "groups", "campus", "name"),
    link("campuses", "initiatives", "campus", "name"),
    link("campuses", "advisorships", "campus", "name"),
    link("campuses", "awards", "campus", "name"),
    link("campuses", "organizations", "campus", "name"),
    link("campuses", "fellowships", "campus", "name"),
    link("campuses", "proficiencies", "campus", "name"),
    link("campuses", "professional_activities", "campus", "name"),
    link("campuses", "knowledge_areas", "campus", "name"),
    link("campuses", "languages", "campus", "name"),
    link("campuses", "research_productions", "campus", "name"),
    id_column("campuses", "groups", "campus_id"),
    id_column("campuses", "campuses", "parent_id"),
    // organizations
    id_column("organizations", "groups", "organization_id"),
    link("organizations", "groups", "organization", "name"),
    id_column("organizations", "initiatives", "organization_id"),
    link("organizations", "initiatives", "organization", "name"),
    id_column("organizations", "campuses", "organization_id"),
    id_column("organizations", "professional_activities", "organization_id"),
    // languages
    id_column("languages", "proficiencies", "language_id"),
    // people
    id_column("researchers", "awards", "researcher_id"),
    id_column("researchers", "proficiencies", "researcher_id"),
    id_column("researchers", "professional_activities", "researcher_id"),
    link("researchers", "groups", "members", "name"),
    link("researchers", "groups", "leaders", "name"),
    Reference { target: "researchers", from: "initiatives", column: "team", key: "person_id", label: Some("person_name") },
];

/// References pointing at `route`, in declaration order.
pub fn references_to(route: &str) -> impl Iterator<Item = &'static Reference> + '_ {
    REFERENCES.iter().filter(move |r| r.target == route)
}

impl EntityDef {
    pub fn has_column(&self, name: &str) -> bool {
        self.columns.contains(&name)
    }

    /// True for Horizon v2 entities that persist the stable `horizon_id` column (SEP-044).
    pub fn has_horizon_id(&self) -> bool {
        self.has_column("horizon_id")
    }

    /// Canonical `entity_type` used in `horizon_ids_canonical.json` for this entity (SEP-044).
    pub fn horizon_entity_type(&self) -> Option<&'static str> {
        match self.table {
            "hv2_researchers" | "hv2_students" => Some("person"),
            "hv2_articles" => Some("article"),
            "hv2_research_groups" => Some("research_group"),
            "hv2_initiatives" => Some("initiative"),
            "hv2_advisorships" => Some("advisorship"),
            "hv2_awards" => Some("award"),
            "hv2_campuses" => Some("campus"),
            "hv2_organizations" => Some("organization"),
            "hv2_fellowships" => Some("fellowship"),
            "hv2_proficiencies" => Some("proficiency"),
            "hv2_professional_activities" => Some("professional_activity"),
            "hv2_knowledge_areas" => Some("knowledge_area"),
            "hv2_languages" => Some("language"),
            "hv2_research_productions" => Some("research_production"),
            _ => None,
        }
    }

    /// Ordered `entity_type` keys tried in `horizon_ids_canonical.json` for this table (SEP-051 / Issue #14).
    pub fn horizon_lookup_entity_types(&self) -> &'static [&'static str] {
        match self.table {
            "hv2_initiatives" => &["initiative", "advisorship"],
            "hv2_advisorships" => &["initiative"],
            "hv2_researchers" | "hv2_students" => &["person"],
            "hv2_articles" => &["article"],
            "hv2_research_groups" => &["research_group"],
            "hv2_awards" => &["award"],
            "hv2_campuses" => &["campus"],
            "hv2_organizations" => &["organization"],
            "hv2_fellowships" => &["fellowship"],
            "hv2_proficiencies" => &["proficiency"],
            "hv2_professional_activities" => &["professional_activity"],
            "hv2_knowledge_areas" => &["knowledge_area"],
            "hv2_languages" => &["language"],
            "hv2_research_productions" => &["research_production"],
            _ => &[],
        }
    }

    /// Field the merge dialog resolves (SEP-031 FR-003/FR-005): `name` when the
    /// entity has one, `title` otherwise, none when it has neither — and then
    /// merge is not offered.
    pub fn resolver_column(&self) -> Option<&'static str> {
        ["name", "title"].into_iter().find(|c| self.has_column(c))
    }

    /// Canonical table name inside `exports_canonical.zip` (`{canonical_table}_canonical.json`).
    pub fn canonical_table(&self) -> &'static str {
        self.table.strip_prefix("hv2_").unwrap_or(self.table)
    }

    /// SQL expression to order by, given a validated column name.
    pub fn sort_expr(column: &str) -> String {
        if SORT_BY_LENGTH.contains(&column) {
            format!("length({column})")
        } else {
            column.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SEP-043 T004 (R14, FR-027): as tabelas lc_* são dados sensíveis — nenhuma
    /// rota as resolve e nenhuma é exportada.
    #[test]
    fn listagens_cota_tables_are_never_routed_nor_exported() {
        let tabelas = ["lc_arquivos", "lc_pessoas", "lc_matriculas", "lc_matricula_periodos"];
        for t in tabelas {
            assert!(by_route(t).is_err(), "{t} resolvida por by_route");
            assert!(by_horizon_v2_route(t).is_err(), "{t} resolvida por by_horizon_v2_route");
            assert!(by_src_route(t).is_err(), "{t} resolvida por by_src_route");
            assert!(exported().all(|e| e.table != t));
            assert!(horizon_v2_exported().all(|e| e.table != t));
        }
        let declaradas: Vec<_> = listagens_cota_tables().collect();
        assert_eq!(declaradas, tabelas);
        assert!(LISTAGENS_COTA_ENTITIES.iter().all(|e| !e.exported));
    }

    /// SEP-031 FR-003/FR-005 (B-04): o campo resolvido da fusão é "name" quando a
    /// entidade o tem, "title" caso contrário, e nenhum quando não há nenhum dos dois.
    #[test]
    fn resolver_column_is_name_then_title_then_none() {
        let r = |route| by_route(route).unwrap().resolver_column();
        assert_eq!(r("researchers"), Some("name"));
        assert_eq!(r("groups"), Some("name"));
        assert_eq!(r("articles"), Some("title"));
        assert_eq!(r("awards"), Some("title"));
        assert_eq!(r("research_productions"), Some("title"));
        assert_eq!(r("proficiencies"), None);
        assert_eq!(r("professional_activities"), None);
    }

    /// SEP-031 FR-016: toda referência declarada aponta para rotas e colunas que
    /// existem nas DUAS famílias (Legacy e Horizon v2) — o registry é a fonte única.
    #[test]
    fn every_reference_names_real_routes_and_columns_in_both_families() {
        for lookup in [by_route as fn(&str) -> Result<&'static EntityDef, AppError>, by_horizon_v2_route] {
            for r in REFERENCES {
                lookup(r.target).unwrap_or_else(|_| panic!("alvo desconhecido: {}", r.target));
                let from = lookup(r.from).unwrap_or_else(|_| panic!("origem desconhecida: {}", r.from));
                assert!(
                    from.has_column(r.column),
                    "{}.{} declarado em REFERENCES, ausente no registry",
                    r.from,
                    r.column
                );
            }
        }
    }

    /// Toda tabela com coluna `campus` referencia o campus pelo objeto `{id, name}`;
    /// esquecer uma deixaria vínculos órfãos depois de fundir campi.
    #[test]
    fn every_campus_column_is_a_declared_reference_to_campuses() {
        for def in exported() {
            if def.has_column("campus") {
                assert!(
                    REFERENCES
                        .iter()
                        .any(|r| r.target == "campuses" && r.from == def.route && r.column == "campus"),
                    "{}.campus não está em REFERENCES",
                    def.route
                );
            }
        }
    }

    /// SEP-031 FR-004 (B-04b): as colunas de lista de vínculos existem em ao menos
    /// uma entidade — um nome errado aqui faria a união de vínculos sumir em silêncio.
    #[test]
    fn link_list_columns_exist_in_the_registry() {
        for col in LINK_LIST_COLUMNS {
            assert!(
                exported().any(|d| d.has_column(col)),
                "coluna de vínculo '{col}' não existe em nenhuma entidade"
            );
        }
    }

    /// SEP-033 T005 (FR-004/FR-005): rotas SRC NUNCA resolvem no caminho
    /// genérico do Horizon — a separação de projetos é estrutural.
    #[test]
    fn src_routes_never_resolve_on_the_generic_path() {
        assert!(matches!(
            by_route("src_acoes"),
            Err(AppError::UnknownEntity(_))
        ));
        assert!(matches!(
            by_route("src_meta"),
            Err(AppError::UnknownEntity(_))
        ));
    }

    /// A seção SRC resolve as próprias rotas, com a busca na projeção correta.
    #[test]
    fn src_registry_resolves_src_routes() {
        let def = by_src_route("src_acoes").unwrap();
        assert_eq!(def.table, "src_acoes");
        assert_eq!(def.search_column, Some("titulo"));
        assert!(!def.exported, "entidade SRC não entra no export canônico");
        assert!(matches!(by_src_route("groups"), Err(AppError::UnknownEntity(_))));
    }

    #[test]
    fn horizon_v2_routes_resolve_and_never_collide() {
        assert_eq!(HORIZON_V2_ENTITIES.len(), 15);
        assert_eq!(horizon_v2_exported().count(), 15);
        assert!(matches!(
            by_horizon_v2_route("admins"),
            Err(AppError::UnknownEntity(_))
        ));

        for v2 in HORIZON_V2_ENTITIES {
            let resolved = by_horizon_v2_route(v2.route).unwrap();
            assert_eq!(resolved.table, v2.table);
            assert!(v2.table.starts_with("hv2_"), "tabela deve ter prefixo hv2_: {}", v2.table);

            let legacy = by_route(v2.route).unwrap();
            assert_ne!(
                v2.table, legacy.table,
                "rota '{}' deve resolver para tabelas físicas distintas entre Horizon e Horizon Legacy",
                v2.route
            );
            assert_eq!(
                v2.canonical_table(),
                legacy.table,
                "canonical_table() deve remover hv2_ e coincidir com o nome canônico do ZIP"
            );
            assert_eq!(legacy.canonical_table(), legacy.table);
        }
    }

    /// Guards against the class of bug that made `proficiencies` and
    /// `professional_activities` show an always-empty "name" column: the Astro
    /// pages were generated from a template assuming every entity has `name`,
    /// and nothing connected those declarations to the real schema.
    #[test]
    fn dashboard_pages_only_declare_columns_that_exist() {
        let pages = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent().unwrap()
            .join("frontend/src/pages/dashboard");

        let mut problems = Vec::new();
        for file in std::fs::read_dir(&pages).expect("pasta de páginas").flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap_or_default();

            let Some(route) = between(&text, "entity=\"", "\"") else { continue };
            let Some(def) = ENTITIES.iter().find(|e| e.route == route) else {
                problems.push(format!("{route}: rota não existe no registry"));
                continue;
            };

            let Some(list) = between(&text, "columns={[", "]}") else { continue };
            for column in list.split('\'').skip(1).step_by(2) {
                if !def.has_column(column) {
                    problems.push(format!("{route}: declara '{column}', que não existe"));
                }
            }
        }
        assert!(problems.is_empty(), "páginas fora de sincronia:\n  {}", problems.join("\n  "));
    }

    /// SEP-039 T024: verifica que todas as 15 páginas em `frontend/src/pages/horizon/*.astro`
    /// existem, declaram apenas rotas e colunas válidas de `HORIZON_V2_ENTITIES` e expõem
    /// 100% das colunas canônicas de cada entidade em `fields`.
    #[test]
    fn horizon_v2_pages_only_declare_columns_that_exist() {
        let pages = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("frontend/src/pages/horizon");

        let mut problems = Vec::new();
        let mut seen_routes = std::collections::HashSet::new();

        for file in std::fs::read_dir(&pages).expect("pasta de páginas horizon").flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap_or_default();

            let Some(route) = between(&text, "entity=\"", "\"") else { continue };
            let Some(def) = HORIZON_V2_ENTITIES.iter().find(|e| e.route == route) else {
                problems.push(format!("{route}: rota não existe em HORIZON_V2_ENTITIES"));
                continue;
            };
            seen_routes.insert(route.to_string());

            if !text.contains("apiPrefix=\"/horizon-v2\"") {
                problems.push(format!("{route}: falta apiPrefix=\"/horizon-v2\""));
            }
            if !text.contains("basePath=\"/horizon\"") {
                problems.push(format!("{route}: falta basePath=\"/horizon\""));
            }

            if let Some(list) = between(&text, "columns={[", "]}") {
                for column in list.split('\'').skip(1).step_by(2) {
                    if !def.has_column(column) {
                        problems.push(format!("{route}: columns declara '{column}', que não existe"));
                    }
                }
            } else {
                problems.push(format!("{route}: sem bloco columns={{[...]}}"));
            }

            // Extract all `name: '<col>'` inside `fields={[...]}`
            let mut field_cols = std::collections::HashSet::new();
            for part in text.split("name: '").skip(1) {
                if let Some(col) = part.split('\'').next() {
                    field_cols.insert(col.to_string());
                    if !def.has_column(col) {
                        problems.push(format!("{route}: fields declara '{col}', que não existe"));
                    }
                }
            }
            for &expected_col in def.columns {
                if expected_col == "horizon_id" {
                    continue;
                }
                if !field_cols.contains(expected_col) {
                    problems.push(format!(
                        "{route}: coluna canônica '{expected_col}' ausente em fields"
                    ));
                }
            }
        }

        for def in HORIZON_V2_ENTITIES {
            if !seen_routes.contains(def.route) {
                problems.push(format!(
                    "{}: página frontend/src/pages/horizon/{}.astro não encontrada",
                    def.route, def.route
                ));
            }
        }

        assert!(
            problems.is_empty(),
            "páginas horizon fora de sincronia:\n  {}",
            problems.join("\n  ")
        );
    }

    fn between<'a>(haystack: &'a str, start: &str, end: &str) -> Option<&'a str> {
        let i = haystack.find(start)? + start.len();
        let rest = &haystack[i..];
        Some(&rest[..rest.find(end)?])
    }

    /// SEP-044 T003: todas as 15 entidades de `HORIZON_V2_ENTITIES` declaram
    /// `horizon_id` e mapeiam explicitamente para o `entity_type` de
    /// `horizon_ids_canonical.json` (incluindo researchers e students → person);
    /// `ENTITIES` legado não inclui `horizon_id`.
    #[test]
    fn horizon_v2_entities_declare_horizon_id_and_entity_type_mapping() {
        assert_eq!(HORIZON_V2_ENTITIES.len(), 15);
        for def in HORIZON_V2_ENTITIES {
            assert!(
                def.has_horizon_id(),
                "{}: deve declarar coluna horizon_id",
                def.table
            );
            assert!(
                def.horizon_entity_type().is_some(),
                "{}: deve mapear horizon_entity_type()",
                def.table
            );
        }
        assert_eq!(by_horizon_v2_route("researchers").unwrap().horizon_entity_type(), Some("person"));
        assert_eq!(by_horizon_v2_route("students").unwrap().horizon_entity_type(), Some("person"));
        assert_eq!(by_horizon_v2_route("campuses").unwrap().horizon_entity_type(), Some("campus"));
        assert_eq!(by_horizon_v2_route("groups").unwrap().horizon_entity_type(), Some("research_group"));
        assert_eq!(by_horizon_v2_route("initiatives").unwrap().horizon_entity_type(), Some("initiative"));
        assert_eq!(by_horizon_v2_route("research_productions").unwrap().horizon_entity_type(), Some("research_production"));

        for legacy in ENTITIES {
            assert!(
                !legacy.has_horizon_id(),
                "entidade legada {} não deve declarar horizon_id",
                legacy.table
            );
        }
    }
}
