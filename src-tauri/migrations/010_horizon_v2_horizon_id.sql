-- SEP-044 (Issue #4 — Curadoria como fonte de verdade 1/5):
-- Adiciona a coluna `horizon_id TEXT` e índice de busca em todas as 15 tabelas
-- isoladas da aba Horizon v2 (`hv2_*`), preservando tabelas legadas intactas.

ALTER TABLE hv2_researchers ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_researchers_horizon_id ON hv2_researchers (horizon_id);

ALTER TABLE hv2_students ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_students_horizon_id ON hv2_students (horizon_id);

ALTER TABLE hv2_articles ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_articles_horizon_id ON hv2_articles (horizon_id);

ALTER TABLE hv2_research_groups ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_research_groups_horizon_id ON hv2_research_groups (horizon_id);

ALTER TABLE hv2_initiatives ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_initiatives_horizon_id ON hv2_initiatives (horizon_id);

ALTER TABLE hv2_advisorships ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_advisorships_horizon_id ON hv2_advisorships (horizon_id);

ALTER TABLE hv2_awards ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_awards_horizon_id ON hv2_awards (horizon_id);

ALTER TABLE hv2_campuses ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_campuses_horizon_id ON hv2_campuses (horizon_id);

ALTER TABLE hv2_organizations ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_organizations_horizon_id ON hv2_organizations (horizon_id);

ALTER TABLE hv2_fellowships ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_fellowships_horizon_id ON hv2_fellowships (horizon_id);

ALTER TABLE hv2_proficiencies ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_proficiencies_horizon_id ON hv2_proficiencies (horizon_id);

ALTER TABLE hv2_professional_activities ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_professional_activities_horizon_id ON hv2_professional_activities (horizon_id);

ALTER TABLE hv2_knowledge_areas ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_knowledge_areas_horizon_id ON hv2_knowledge_areas (horizon_id);

ALTER TABLE hv2_languages ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_languages_horizon_id ON hv2_languages (horizon_id);

ALTER TABLE hv2_research_productions ADD COLUMN horizon_id TEXT;
CREATE INDEX IF NOT EXISTS idx_hv2_research_productions_horizon_id ON hv2_research_productions (horizon_id);
