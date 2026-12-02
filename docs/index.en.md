# Research Hub 🧬

**High-performance desktop** tool for academic and extensionist data curation, sanitization, and linking.

Research Hub was engineered as a single-process, **offline-first** desktop application: no background servers, no open network ports, no Python runtime dependency, and an embedded single-file SQLite database. Network traffic happens only when the curator triggers a remote feature: GitHub synchronization or the AI Assistant (Google Gemini).

---

## 📸 Screenshots & Showcase

<div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(400px, 1fr)); gap: 12px; margin-bottom: 2rem;">
  <img width="100%" alt="Entity Listing and Management" src="https://github.com/user-attachments/assets/cf25ce56-8ac7-44e6-b2c6-119faac088d9" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="General Curation Dashboard" src="https://github.com/user-attachments/assets/d3e824c3-5f48-4d73-baa4-1430ba497f1a" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Record Viewing and Editing" src="https://github.com/user-attachments/assets/cbc63fc3-f67c-4925-9f62-d1c3b825134c" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Relationships and Links between Entities" src="https://github.com/user-attachments/assets/3d0b22a5-f7f3-4a21-9140-8d9e58d856f2" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Import and Export with Automatic Backup" src="https://github.com/user-attachments/assets/df9658de-af86-43e6-9584-1ea0c01741c9" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Conflict Resolution and Record Merging" src="https://github.com/user-attachments/assets/9a16f816-cf73-4cd1-8c13-8914197b665e" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
</div>

---

## 🛠️ Technologies & Architecture

- **Core Application**: [Rust](https://www.rust-lang.org/) (2021 edition, rustc 1.77.2+)
- **Desktop Shell & IPC**: [Tauri 2.0](https://v2.tauri.app/)
- **Database**: Embedded [SQLite](https://www.sqlite.org/) via crate `rusqlite` (bundled, single local file)
- **Frontend**: [Astro 4](https://astro.build/) + [React 18](https://react.dev/) + [Tailwind CSS 3](https://tailwindcss.com/) (statically compiled and embedded into the binary)
- **Format Handling**: `serde_json`, `zip-rs`, `arrow-rs` / `parquet-rs`
- **Remote Synchronization**: `reqwest` with pure `rustls-tls` and GitHub Git Data API integration
- **Security & Cryptography**: `bcrypt` for local authentication; tokens in `sync_config.json` with `0600` permissions on Linux

---

## 📂 Supported Data Domains

Research Hub features a **multi-project selector** (`/projects`) to switch between distinct curation workflows with complete isolation:

### 1. Horizon Project (Academic Curation)
Manages the 15 canonical relational tables from the DataLake, in two isolated tabs: **Horizon** (new canonical version) and **Horizon Legacy** (previous base, preserved):
*Researchers, Students, Research Groups, Initiatives, Awards, Scientific Productions, Knowledge Areas, Advisees, Organizations, Professional Activities, Campuses, Proficiencies, Scholarships, Languages, and Articles*.

Relational columns store serialized JSON arrays, enabling direct read access in big data pipelines without requiring intermediary bridge tables.

**Duplicate merge**: the kept record receives the given name (or title, for articles, productions and awards) and the duplicates' link lists without repetition; the duplicates are removed and every reference to them in other tables is redirected to the kept record, in a single transaction. Merges with fewer than two records, repeated records, or on entities without a name or title are refused without changing anything. Merging creates no snapshot and cannot be undone from the interface.

### 2. SRC Project (Extension & Teaching)
Manages the consolidated Extension & Teaching file (`src_consolidado.json`):
- **Actions**: Process number, title, nature, type, coordinator, funding, and thematic area.
- **Nested Participations**: Dedicated editor for target audiences and execution teams.
- **Personal Data**: participant data (CPF, email, names) stays on the curator's machine, **except when the curator uploads the file to GitHub**: since v1.6.0 (SEP-038) SRC upload is enabled and sends the full JSON, including this data. Upload only to private repositories authorized to handle it (LGPD).

### 3. Egressos Project (Careers & Income)
The 21 JSON files of the `dados/` folder, one tab per file, with CRUD and optional propagation of changes across tables for alumni and companies. Propagation finds related records by name or label: with homonyms, it may hit the wrong record.

### 4. Egressos — Data Project (Restricted Access)
The 39 datasets of the `egressos-dados` repository (`alunos.json` and `data/*.json`). Besides the local login, it requires a GitHub token of a member of the `ifesserra-lab` organization, kept in memory only. It includes the **Scholarship holders × Quota** page (SEP-043), which crosses locally imported enrollment listings with the Horizon v2 scholarship holders and shows aggregate counts only, with small-cell suppression; the data never leaves the machine.

### 5. GitHub Synchronization
- **Remote Download**: Import canonical packages directly via GitHub URLs (raw links or release assets), in public or private repositories with a token.
- **Atomic Upload**: Send Horizon, SRC and Egressos packages via the Git Data API in a single commit. By default the upload creates a **new branch** for review; uploading to an existing branch is also possible.
- **Local Token**: the Personal Access Token is stored in `sync_config.json`, in plain text, with `0600` permissions on Linux.

### 6. Dashboards, Filters & AI Assistant
- Analytics dashboards, advanced filters and custom charts (local, never in exported packages) in every tab.
- **AI Assistant (Google Gemini)**: sends Gemini the question and aggregated counts from the base, not individual records. The numbers in generated charts come from the model's answer and may not match the base.

---

## 📋 Code and Runtime Requirements

### Supported Operating Systems
- **Linux**: Ubuntu 22.04+, Debian 12+, Fedora 39+, Arch Linux (x86_64 and aarch64).
- **Windows**: Windows 10 (1809+) or Windows 11 with WebView2 Runtime.
- **macOS**: **not supported** (no automated tests; the project Constitution excludes it). CI builds an experimental `.dmg`.

### Linux Native Dependencies
```bash
# Ubuntu / Debian / Mint
sudo apt update && sudo apt install -y build-essential curl wget pkg-config \
  libwebkit2gtk-4.1-dev libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev

# Fedora / RHEL
sudo dnf groupinstall "Development Tools" && sudo dnf install -y \
  webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel \
  gcc-c++ pkgconf-pkg-config curl wget

# Arch Linux / Manjaro
sudo pacman -Syu --needed base-devel curl wget webkit2gtk-4.1 libappindicator-gtk3 openssl librsvg
```

### Toolchain Requirements
- **Rust**: 1.77.2+ with `cargo` and `rustc` (`rustup`).
- **Node.js**: 22.x LTS and `npm` 10+ (Node 25+ also works for tests).
- **Tauri CLI** (required for `make dev`): `cargo install tauri-cli --version "^2.0.0"`.
- **Python (Documentation)**: Python 3.10+ with `mkdocs`, `mkdocs-material`, `mkdocs-static-i18n`.

### Local Storage and Permissions
- SQLite Database: `~/.local/share/br.edu.ifes.researchhub/hub.db` (Linux) or `%APPDATA%\br.edu.ifes.researchhub\hub.db` (Windows).
- GitHub and Gemini tokens: `sync_config.json` in the same directory, in plain text (POSIX `0600` permissions on Linux).
- Snapshots: `snapshots/` in the same directory, a database copy before each import; not deleted automatically.
- No internet access required for local curation. The app connects only to `api.github.com` and `raw.githubusercontent.com` (sync) and `generativelanguage.googleapis.com` (AI Assistant), when triggered.

---

## 🚀 Installation & Getting Started

Download compiled installers from the [official releases page](https://github.com/thiagodeps/research_hub/releases):
- `.deb`, `.rpm`, or `.AppImage` on Linux.
- `.exe` (NSIS) or `.msi` on Windows.
- macOS: not supported.

### Default Credentials
- **Username**: `admin@admin.com`
- **Password**: `admin123`
*(New accounts can be registered locally at `/register`. The default password is not changed automatically and registration is open to anyone with access to the machine.)*

---

## 💻 Developer Guide

```bash
make build         # Install frontend dependencies (npm install)
make dev           # Run with hot reload (requires the Tauri CLI; uses the real database)
make test          # Full suite: vitest, frontend build and cargo test
make bundle        # Generate native desktop installers
make docker-bundle # Build Linux installers in an Ubuntu 24.04 container (output in dist/)
```

---

## 📜 Version History & Release Notes

Check out the complete changelog and version notes:
- 👉 [Release Notes (Patch Notes)](patch-notes.md)
