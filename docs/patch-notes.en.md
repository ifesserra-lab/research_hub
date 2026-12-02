# Release Notes (Patch Notes) 📜

Complete history of versions, enhancements, bug fixes, and new features in **Research Hub**.

---

## Unreleased (branch `043-listagens-cota`)

### Scholarship holders × Quota × Sex (SEP-043)
- New page `/egressos-dados/listagens`, behind the `egressos-dados` session: imports the enrollment listings (`.xlsx`) from a local folder and crosses them with the Horizon v2 scholarship holders.
- Shows aggregate counts only: quota status by sex, quota holders by macro-category and admission route, with matching coverage and a scholarship-type filter.
- Cells with few people are suppressed (`< 5` or `x`), including those that would let the value be deduced from the totals.
- Review screen for unmatched holders (no enrollment numbers shown) and a "Clear imported data" option.

---

## Unreleased (branch `fix/031-merge-integrity`)

### Record Merge (SEP-031: B-04, B-04b, B-09)
- The resolved field follows the entity (name or title); previously, merging articles, productions and awards deleted the duplicates without applying the given title.
- The duplicates' link lists are joined into the kept record's, without repetition.
- References to the duplicates in other tables are redirected to the kept record; previously they were left orphaned in the exported package.
- Merges with fewer than two records, repeated records or no resolved field are refused without changing anything.

### Curation Workflow (SEP-031: B-01 to B-07)
- The edit form shows and saves the open record; previously, opening another record with the form open saved the previous record's data into it.
- The merge selection is cleared on every new listing; search always shows the latest query's result; pagination moves back to the last valid page after deletions.
- The session stores the canonical username and is checked before opening file dialogs.
- The same fixes apply to the SRC (including the participations editor), Egressos and Egressos — Data screens.

### Build
- `make` uses the `cargo` on PATH; `make test` builds the frontend before `cargo test`; Vitest tests work on Node 25+.

---

## v1.6.0 (Features 036–042)
- **Egressos — Data (SEP-036, SEP-037)**: tab with the 39 datasets of the `egressos-dados` repository, restricted to members of the `ifesserra-lab` GitHub organization.
- **Upload branches and SRC upload (SEP-038)**: uploads create a new branch by default or target a chosen branch; SRC upload, previously blocked, is now enabled and sends the full JSON, including personal data.
- **Horizon and Horizon Legacy (SEP-039)**: both bases coexist in isolated tabs and tables.
- **Analytics dashboards and project status indicator (SEP-040)**, with the `linkedin_url` column for people.
- **Advanced filters and custom charts (SEP-041)** in all 5 tabs.
- **AI Assistant with Google Gemini (SEP-042)** in all 5 tabs.

---

## v1.5.0 (Egressos Data Workspace, 21-Table CRUD & Directory GitHub Sync)
*Source Branch: `035-egressos-data-workspace`*

### Egressos Project (SEP-035)
- **Third Project in Selector (`/projects`)**: Added the **Egressos** project card alongside **Horizon** and **SRC**, with dedicated routes `/egressos` (Data Control & GitHub Sync) and `/egressos/tabelas` (21-Table Curation).
- **Isolated Relational Schema**: Migration `003_egressos_tables.sql` (`egressos_files`, `egressos_rows`, `egressos_meta`) strictly isolated from Horizon and SRC tables.
- **Lossless Import & Export of 21 JSON Files (`dados/*.json`)**:
  - Atomic pre-import validation requiring the presence and syntactic validity of all 21 Egressos `.json` files.
  - Automatic safety snapshot (`egressos-pre-import-*.db`) created prior to replacing local data.
  - Lossless export back to a local folder keeping all 21 separate `.json` files, preserving numeric types, booleans, nulls, scalar objects (`overview`), and file-level header metadata (*envelope*).
- **21 Dedicated Tabs + Sub-Tabs & Full CRUD**:
  - 21 primary tabs mapped 1:1 to each `.json` file and automatic sub-tabs for files containing multiple internal arrays.
  - Instant text search, column sorting, direct page jump pagination, row creation/editing/deletion, and a dedicated editor for each file's header metadata (*envelope*).
  - **Optional Cross-Table Propagation (`propagate`)**: Explicit UI checkbox allowing the curator to choose between applying an edit/delete only to the current table or automatically propagating shared **Alumni** or **Company** fields across related tables.
- **Directory-Level GitHub Synchronization (`dados/`)**:
  - Remote download of all 21 `.json` files directly from the `dados/` directory of the configured GitHub repository and branch.
  - Atomic upload of all 21 `.json` files in a **single Git commit** via the Git Data API (creating 21 blobs + tree + commit + ref update).
- **Linux / Snap Environment Compatibility**:
  - Automatic sanitization of Snap-contaminated GSettings/GTK environment variables (`sanitize_snap_gtk_env`) in the Rust core and `Makefile`.

---

## v1.4.0 – v1.4.1 (GitHub Sync & Nested Archives)
*Source Branch: `034-github-sync`*

### GitHub Synchronization (SEP-034)
- **Remote Export Download**: Direct import of canonical packages from GitHub URLs (public or private repositories with a configured Personal Access Token). Supports direct raw file URLs (`raw.githubusercontent.com`) and GitHub release assets.
- **Atomic Export Upload**: Send the Horizon canonical package directly to GitHub branches via the Git Data API (creates atomic commits directly without needing to clone the repository).
- **Secure Token Management**: Local storage of GitHub Personal Access Token (PAT) in a dedicated file with strict POSIX `0600` permissions. Interactive modal with token validation, scope checking, token masking, and zero-trace removal.
- **Privacy Protection Policy (PII)**: Block on sending SRC project data to remote repositories. *Revoked in v1.6.0 (SEP-038), which enabled SRC upload.*
- **Operational Limits and Safety**: Supports package transfers of up to 100 MB with pre-validation of file size and automated safety snapshots prior to any database replacement.
- **Leak Audit**: 100% of error flows audited — tokens and personal data never leak into logs, error messages, or telemetry.

### Nested Canonical Archives
- Seamless ingestion of nested ZIP files and directory structures inside the root canonical package.

---

## v1.3.3 (SRC Curation & Multi-Project Selector)
*Source Branch: `033-src-data-tab`*

### Multi-Project Selector
- New post-login home page at `/projects` allowing seamless switching between **Horizon** (15 canonical tables) and **SRC** (Extension & Teaching).
- Strict isolation of database schemas, tables, forms, and safety snapshots between both projects.

### Extension and Teaching Domain (SRC)
- Dedicated `src_acoes` database table and relational migration `002_src_tables.sql`.
- Import and export of the consolidated SRC JSON file (`src_consolidado.json`), preserving object key order and structure.
- Specialized visual editor for nested **Participations** within actions (Target Audience and Execution Team).
- Textual linking to umbrella programs and deletion protection against removing programs with dependent child actions.

---

## v1.3.0 (New JSON-Only Canonical Export & Campus Tab Fix)
*Source Branch: `032-canonical-export-json`*

### JSON-Only Package Ingestion (SEP-032)
- Comprehensive adaptation of import and export workflows to the new DataLake standard (`{table}_canonical.json` files at the root of the ZIP, discarding Parquet files).
- Backward compatibility preserved for legacy archives containing Parquet files.
- JSON type inference and fidelity module for flawless round-trip conversion (preserving original booleans, integers, floats, nulls, and relation lists).

### Campus Tab Fix
- Elimination of the duplicate phantom nested "Campus (Links)" field inherited from upstream DataLake bug.

---

## v1.2.0 (Curation Workflow Stability & Deduplication)
*Source Branches: `030-search-by-id` and `031-bugfixes-curation-workflow`*

### Search by Identifier (SEP-030)
- Search input with direct numeric ID search support across all Horizon entities.

### Critical Curation Workflow Fixes (SEP-031)
> **Note:** these fixes were specified in this version but never reached the code. They were implemented only in branch `fix/031-merge-integrity` (see "Unreleased"). B-08 was resolved by SEP-032.

- **B-01**: Fixed stale state in edit form when switching between different records.
- **B-02**: Automatic pagination repositioning to the last valid page upon deleting the last record on a page.
- **B-03**: Automatic clearing of merge selections after deletions, searches, or page changes.
- **B-04**: Enhanced merge with support for resolving by "title" (articles, productions, awards) in addition to "name".
- **B-04b**: Transactional union of relationship lists during record merges, preventing relationship loss.
- **B-05**: Elimination of race conditions on debounced asynchronous search queries.
- **B-06**: Canonical lowercase username normalization for active sessions.
- **B-07**: Session authentication verification prior to opening system file dialogs.
- **B-08**: Atomic ZIP package validation upon import, rejecting packages without canonical tables without clearing existing data.

---

## v1.1.0 – v1.1.3 (Authentication, User Registration & Accessibility)
*Source Branch: `029-user-registration`*

### User Registration (SEP-029)
- New `/register` page for creating administrator accounts.
- Secure password hashing using `bcrypt` within the Rust core.

### Accessibility and Quality
- Form accessibility fixes (`htmlFor` association of labels with input elements).
- Comprehensive unit test suite with JSDOM environment and form cleanup.

---

## v1.0.9 (Direct Page Navigation)
*Source Branch: `028-table-page-nav`*

### Page Navigation
- Interactive numeric page input in the `EntityPage` component for direct jumping to any table page with automatic limit clamping.

---

## v1.0.0 – v1.0.7 (Rust + Tauri 2.0 Desktop Migration & Python Decommission)
*Source Branches: `rust-tauri-migration` (SEP-015 to SEP-026)*

### Complete Architectural Rewrite
- Complete decommission of legacy Python FastAPI backend and PostgreSQL database.
- Modern desktop architecture with Rust + Tauri 2.0 and embedded single-file SQLite database.
- Eliminated background servers, open network ports, and multi-process overhead.
- Astro + React + Tailwind frontend statically compiled and embedded into the final binary.
- Multiplatform automated CI/CD release pipelines on GitHub Actions (Linux `.deb`, `.rpm`, `.AppImage`; Windows `.exe`, `.msi`; macOS `.dmg`, `.app`).
- Containerized build support via Docker with Ubuntu 24.04 glibc base.
