# Research Hub 🧬

Ferramenta **desktop de alta performance** de curadoria, higienização e vinculação de dados acadêmicos e extensionistas.

O Research Hub foi concebido como um aplicativo de processo único e arquitetura **offline-first**: sem servidor em segundo plano, sem portas de rede abertas, sem dependência de runtime Python e com banco de dados SQLite embarcado em arquivo único. Só há tráfego de rede quando o curador aciona um recurso remoto: a sincronização com o GitHub ou o Assistente de IA (Google Gemini).

---

## 📸 Demonstração e Capturas de Tela

<div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(400px, 1fr)); gap: 12px; margin-bottom: 2rem;">
  <img width="100%" alt="Listagem e Gestão de Entidades" src="https://github.com/user-attachments/assets/cf25ce56-8ac7-44e6-b2c6-119faac088d9" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Painel Geral de Curadoria" src="https://github.com/user-attachments/assets/d3e824c3-5f48-4d73-baa4-1430ba497f1a" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Visualização e Edição de Registros" src="https://github.com/user-attachments/assets/cbc63fc3-f67c-4925-9f62-d1c3b825134c" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Vínculos e Relacionamentos entre Entidades" src="https://github.com/user-attachments/assets/3d0b22a5-f7f3-4a21-9140-8d9e58d856f2" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Importação e Exportação com Backup Automático" src="https://github.com/user-attachments/assets/df9658de-af86-43e6-9584-1ea0c01741c9" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
  <img width="100%" alt="Resolução de Conflitos e Fusão de Registros" src="https://github.com/user-attachments/assets/9a16f816-cf73-4cd1-8c13-8914197b665e" style="border-radius: 8px; border: 1px solid #e2e8f0;" />
</div>

---

## 🛠️ Tecnologias e Arquitetura

- **Núcleo do Aplicativo**: [Rust](https://www.rust-lang.org/) (edição 2021, rustc 1.77.2+)
- **Shell Desktop e IPC**: [Tauri 2.0](https://v2.tauri.app/)
- **Banco de Dados**: [SQLite](https://www.sqlite.org/) embarcado via crate `rusqlite` (bundled, arquivo único local)
- **Frontend**: [Astro 4](https://astro.build/) + [React 18](https://react.dev/) + [Tailwind CSS 3](https://tailwindcss.com/) (compilado estaticamente e embutido no executável)
- **Manipulação de Formatos**: `serde_json`, `zip-rs`, `arrow-rs` / `parquet-rs`
- **Sincronização Remota**: `reqwest` com `rustls-tls` puro e integração com a Git Data API do GitHub
- **Segurança e Criptografia**: `bcrypt` para autenticação local; tokens em `sync_config.json` com permissão `0600` no Linux

---

## 📂 Domínios de Dados Suportados

O Research Hub oferece um **seletor multi-projeto** (`/projects`) para alternar entre diferentes fluxos de curadoria com separação estrita:

### 1. Projeto Horizon (Curadoria Acadêmica)
Gerencia as 15 tabelas canônicas relacionais do DataLake, em duas abas isoladas: **Horizon** (nova versão canônica) e **Horizon Legacy** (base anterior, preservada):
*Pesquisadores, Alunos, Grupos de Pesquisa, Iniciativas, Premiações, Produções Científicas, Áreas de Conhecimento, Orientações, Organizações, Atividades Profissionais, Campi, Proficiências, Bolsas, Idiomas e Artigos*.

As colunas relacionais guardam arrays JSON serializados, mantendo leitura direta nos pipelines analíticos sem exigir tabelas associativas intermediárias.

**Fusão de duplicatas**: o registro mantido recebe o nome (ou o título, em artigos, produções e premiações) informado e as listas de vínculos dos duplicados, sem repetição; os duplicados são removidos e toda referência a eles em outras tabelas passa a apontar para o registro mantido, numa única transação. Fusões com menos de dois registros, com registros repetidos ou em entidades sem nome nem título são recusadas sem alterar nada. A fusão não cria snapshot e não pode ser desfeita pela interface.

### 2. Projeto SRC (Extensão e Ensino)
Gerencia o arquivo consolidado de Extensão e Ensino (`src_consolidado.json`):
- **Ações**: Processo, título, natureza, tipo, coordenador, fomento e área temática.
- **Participações Aninhadas**: Editor exclusivo para público-alvo e equipe de execução.
- **Dados Pessoais**: os dados de participantes (CPF, e-mail, nomes) ficam na máquina do curador, **exceto quando ele envia o arquivo ao GitHub**: desde a v1.6.0 (SEP-038) o upload do SRC está liberado e envia o JSON completo, com esses dados. Envie apenas para repositórios privados e com autorização para tratar esses dados (LGPD).

### 3. Projeto Egressos (Carreira e Renda)
Os 21 arquivos JSON da pasta `dados/`, com uma aba por arquivo, CRUD e propagação opcional de alterações entre tabelas para egressos e empresas. A propagação encontra os registros relacionados pelo nome ou rótulo: com homônimos, pode atingir o registro errado.

### 4. Projeto Egressos — Dados (Acesso Restrito)
Os 39 datasets do repositório `egressos-dados` (`alunos.json` e `data/*.json`). Além do login local, exige um token do GitHub de membro da organização `ifesserra-lab`, mantido só na memória. Inclui a página **Bolsistas × Cota** (SEP-043), que cruza listagens de matrícula importadas localmente com os bolsistas do Horizon v2 e exibe apenas contagens agregadas, com supressão de células pequenas; os dados nunca saem da máquina.

### 5. Sincronização com GitHub
- **Download Remoto**: Importe pacotes canônicos diretamente via URLs do GitHub (links raw ou releases), em repositórios públicos ou privados com token.
- **Upload Atômico**: Envio dos pacotes do Horizon, do SRC e do Egressos via Git Data API, em um único commit. Por padrão o upload cria uma **nova branch** para revisão; também é possível enviar para uma branch existente.
- **Token Local**: o token de acesso pessoal fica em `sync_config.json`, em texto puro, com permissão `0600` no Linux.

### 6. Dashboards, Filtros e Assistente de IA
- Dashboards analíticos, filtros avançados e gráficos personalizados (locais, fora dos pacotes exportados) em todas as abas.
- **Assistente de IA (Google Gemini)**: envia ao Gemini a pergunta e contagens agregadas da base, não registros individuais. Os números dos gráficos gerados vêm da resposta do modelo e podem não corresponder à base.

---

## 📋 Requisitos para o Código e Execução

### Sistemas Operacionais Suportados
- **Linux**: Ubuntu 22.04+, Debian 12+, Fedora 39+, Arch Linux (x86_64 e aarch64).
- **Windows**: Windows 10 (1809+) ou Windows 11 com WebView2 Runtime.
- **macOS**: **não suportado** (sem testes automatizados; a Constituição do projeto o exclui). O CI gera um `.dmg` experimental.

### Dependências Nativas no Linux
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

### Requisitos de Ferramentas
- **Rust**: 1.77.2+ com `cargo` e `rustc` (`rustup`).
- **Node.js**: 22.x LTS e `npm` 10+ (Node 25+ também funciona nos testes).
- **Tauri CLI** (obrigatório para `make dev`): `cargo install tauri-cli --version "^2.0.0"`.
- **Python (Documentação)**: Python 3.10+ com `mkdocs`, `mkdocs-material`, `mkdocs-static-i18n`.

### Armazenamento Local e Permissões
- Banco SQLite: `~/.local/share/br.edu.ifes.researchhub/hub.db` (Linux) ou `%APPDATA%\br.edu.ifes.researchhub\hub.db` (Windows).
- Tokens do GitHub e do Gemini: `sync_config.json` no mesmo diretório, em texto puro (permissão POSIX `0600` no Linux).
- Snapshots: `snapshots/` no mesmo diretório, uma cópia do banco antes de cada importação; não são apagados automaticamente.
- Sem dependência de rede para curadoria local. Há conexão apenas com `api.github.com` e `raw.githubusercontent.com` (sincronização) e `generativelanguage.googleapis.com` (Assistente de IA), quando acionados.

---

## 🚀 Como Instalar e Rodar

Baixe o instalador compilado na [página de releases](https://github.com/thiagodeps/research_hub/releases):
- `.deb`, `.rpm` ou `.AppImage` no Linux.
- `.exe` (NSIS) ou `.msi` no Windows.
- macOS: não suportado.

### Credenciais Padrão
- **Usuário**: `admin@admin.com`
- **Senha**: `admin123`
*(Novas contas de usuário podem ser criadas localmente em `/register`. A senha padrão não é trocada automaticamente e o cadastro fica aberto a quem tiver acesso à máquina.)*

---

## 💻 Guia do Desenvolvedor

```bash
make build         # Instala dependências do frontend (npm install)
make dev           # Executa com hot reload (exige o Tauri CLI; usa o banco real)
make test          # Suíte completa: vitest, build do frontend e cargo test
make bundle        # Gera os instaladores nativos para o sistema atual
make docker-bundle # Gera instaladores Linux em contêiner Ubuntu 24.04 (em dist/)
```

---

## 📜 Histórico e Notas de Versão

Consulte a página completa de notas de versão e changelog:
- 👉 [Notas de Versão (Patch Notes)](patch-notes.md)
