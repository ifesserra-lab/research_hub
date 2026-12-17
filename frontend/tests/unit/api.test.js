import { describe, it, expect, vi, beforeEach } from 'vitest';

// The bridge is a single mockable function, which makes this suite simpler
// than it was against fetch: no response objects, no status codes, no bodies.
const invoke = vi.fn();
const listen = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: (...args) => listen(...args) }));

const { apiFetch, onSyncProgress, onHorizonV2ImportProgress, onListagensCotaImportProgress } = await import('../../src/services/api.js');

beforeEach(() => {
  invoke.mockReset();
  listen.mockReset();
});

describe('apiFetch routing', () => {
  it('lists with pagination, search and sort', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch('/campuses?limit=50&offset=100&search=serra&sort=name&order=desc');

    expect(invoke).toHaveBeenCalledWith('list_entities', {
      entity: 'campuses', limit: 50, offset: 100,
      search: 'serra', sort: 'name', order: 'desc',
    });
  });

  it('omits absent query parameters instead of sending zero', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch('/campuses');
    const args = invoke.mock.calls[0][1];
    expect(args.limit).toBeNull();
    expect(args.offset).toBeNull();
  });

  it('reads one record by id', async () => {
    invoke.mockResolvedValue({ id: 7 });
    await apiFetch('/campuses/7');
    expect(invoke).toHaveBeenCalledWith('get_entity', { entity: 'campuses', id: 7 });
  });

  it('creates from a JSON body', async () => {
    invoke.mockResolvedValue({ id: 1 });
    await apiFetch('/campuses', { method: 'POST', body: JSON.stringify({ name: 'Serra' }) });
    expect(invoke).toHaveBeenCalledWith('create_entity', {
      entity: 'campuses', payload: { name: 'Serra' },
    });
  });

  it('updates by id', async () => {
    invoke.mockResolvedValue({ id: 3 });
    await apiFetch('/campuses/3', { method: 'PUT', body: JSON.stringify({ name: 'X' }) });
    expect(invoke).toHaveBeenCalledWith('update_entity', {
      entity: 'campuses', id: 3, payload: { name: 'X' },
    });
  });

  // Regression for the bug this migration fixed: the old apiFetch parsed the
  // 204 empty body before checking status, so every successful delete threw.
  it('resolves on delete instead of throwing', async () => {
    invoke.mockResolvedValue(null);
    await expect(apiFetch('/campuses/3', { method: 'DELETE' })).resolves.toBeNull();
    expect(invoke).toHaveBeenCalledWith('delete_entity', { entity: 'campuses', id: 3 });
  });

  it('routes login', async () => {
    invoke.mockResolvedValue({ access_token: 't' });
    await apiFetch('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ email: 'a@b.c', password: 'x' }),
    });
    expect(invoke).toHaveBeenCalledWith('login', { email: 'a@b.c', password: 'x' });
  });

  it('routes register', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/auth/register', {
      method: 'POST',
      body: JSON.stringify({ email: 'a@b.c', password: 'secretpassword', password_confirm: 'secretpassword' }),
    });
    expect(invoke).toHaveBeenCalledWith('register', {
      email: 'a@b.c',
      password: 'secretpassword',
      passwordConfirm: 'secretpassword',
    });
  });

  // `/link` is one segment, so it would match the generic create pattern if
  // the ordering were wrong.
  it('routes link before the generic create', async () => {
    invoke.mockResolvedValue({});
    await apiFetch('/link', {
      method: 'POST',
      body: JSON.stringify({ parent_type: 'researchers', parent_id: 1, child_type: 'groups', child_id: 2 }),
    });
    expect(invoke).toHaveBeenCalledWith('link_entities', {
      parentType: 'researchers', parentId: 1, childType: 'groups', childId: 2,
    });
  });

  it('routes merge with its entity', async () => {
    invoke.mockResolvedValue({});
    await apiFetch('/merge/groups', {
      method: 'POST',
      body: JSON.stringify({ source_ids: [1, 2], resolved_data: { name: 'U' } }),
    });
    expect(invoke).toHaveBeenCalledWith('merge_entities', {
      entity: 'groups', sourceIds: [1, 2], resolvedData: { name: 'U' },
    });
  });
});

// SEP-033: dedicated SRC commands — the generic Horizon routes never see them.
describe('apiFetch SRC routing', () => {
  it('routes the consolidated JSON import with the drag-drop path', async () => {
    invoke.mockResolvedValue({ total_acoes: 3 });
    await apiFetch('/src/import', { method: 'POST', body: JSON.stringify({ path: '/tmp/x.json' }) });
    expect(invoke).toHaveBeenCalledWith('import_src_json', { path: '/tmp/x.json' });
  });

  it('routes the import without a path when the dialog is opened in Rust', async () => {
    invoke.mockResolvedValue({ total_acoes: 0 });
    await apiFetch('/src/import', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('import_src_json', { path: null });
  });

  it('routes the consolidated JSON export', async () => {
    invoke.mockResolvedValue({ total_acoes: 3, path: '/tmp/out.json' });
    await apiFetch('/src/export', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('export_src_json');
  });

  it('reads and updates the SRC metadata', async () => {
    invoke.mockResolvedValue({ campus: 'Serra' });
    await apiFetch('/src/meta');
    expect(invoke).toHaveBeenCalledWith('src_get_meta');

    await apiFetch('/src/meta', { method: 'PUT', body: JSON.stringify({ campus: 'Serra' }) });
    expect(invoke).toHaveBeenCalledWith('src_update_meta', { campus: 'Serra' });
  });

  it('lists ações with pagination, search and sort on the SRC command', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch('/src/acoes?limit=50&offset=10&search=robotica&sort=titulo&order=desc');
    expect(invoke).toHaveBeenCalledWith('src_list_acoes', {
      limit: 50, offset: 10, search: 'robotica', sort: 'titulo', order: 'desc',
    });
  });

  it('creates and reads ações through the dedicated commands', async () => {
    invoke.mockResolvedValue({ id: 1 });
    await apiFetch('/src/acoes', {
      method: 'POST',
      body: JSON.stringify({ acao_id: '3001', titulo: 'Nova' }),
    });
    expect(invoke).toHaveBeenCalledWith('src_create_acao', {
      payload: { acao_id: '3001', titulo: 'Nova' },
    });

    await apiFetch('/src/acoes/7');
    expect(invoke).toHaveBeenCalledWith('src_get_acao', { id: 7 });

    await apiFetch('/src/acoes/7', {
      method: 'PUT',
      body: JSON.stringify({ titulo: 'Editada' }),
    });
    expect(invoke).toHaveBeenCalledWith('src_update_acao', { id: 7, payload: { titulo: 'Editada' }, reason: null });
  });

  it('routes the forced delete as an explicit flag', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/src/acoes/7', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('src_delete_acao', { id: 7, force: false });

    await apiFetch('/src/acoes/7?force=true', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('src_delete_acao', { id: 7, force: true });
  });

  it('routes participações under the ação, before the generic id pattern', async () => {
    invoke.mockResolvedValue([]);
    await apiFetch('/src/acoes/7/participacoes');
    expect(invoke).toHaveBeenCalledWith('src_list_participacoes', { acaoId: 7 });

    await apiFetch('/src/acoes/7/participacoes', {
      method: 'POST',
      body: JSON.stringify({ tipo: 'Público-alvo', Nome: 'X' }),
    });
    expect(invoke).toHaveBeenCalledWith('src_create_participacao', {
      acaoId: 7,
      payload: { tipo: 'Público-alvo', Nome: 'X' },
    });
  });

  it('updates and deletes participações by their own id', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/src/participacoes/9', {
      method: 'PUT',
      body: JSON.stringify({ Nome: 'Y' }),
    });
    expect(invoke).toHaveBeenCalledWith('src_update_participacao', { id: 9, payload: { Nome: 'Y' } });

    await apiFetch('/src/participacoes/9', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('src_delete_participacao', { id: 9 });
  });
});

// SEP-034: GitHub sync routing
describe('apiFetch GitHub routing', () => {
  it('reads config for a project', async () => {
    invoke.mockResolvedValue({ repo: 'owner/repo', branch: 'main', path: 'exp.zip', last_source_url: null, has_token: false, token_hint: null });
    await apiFetch('/github/config?project=horizon');
    expect(invoke).toHaveBeenCalledWith('github_get_config', { project: 'horizon' });
  });

  it('updates config for a project', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/github/config', {
      method: 'POST',
      body: JSON.stringify({ project: 'horizon', repo: 'o/r', branch: 'main', path: 'exp.zip' }),
    });
    expect(invoke).toHaveBeenCalledWith('github_set_config', {
      project: 'horizon', repo: 'o/r', branch: 'main', path: 'exp.zip',
    });
  });

  it('triggers download with project and url', async () => {
    invoke.mockResolvedValue({ total_rows: 10 });
    await apiFetch('/github/download', {
      method: 'POST',
      body: JSON.stringify({ project: 'horizon', url: 'https://raw.githubusercontent.com/o/r/main/exp.zip' }),
    });
    expect(invoke).toHaveBeenCalledWith('github_download', {
      project: 'horizon', url: 'https://raw.githubusercontent.com/o/r/main/exp.zip',
    });
  });

  it('registers sync progress listener via onSyncProgress', async () => {
    const handler = vi.fn();
    listen.mockImplementation((event, cb) => {
      cb({ payload: { phase: 'transferring', bytes_done: 50 } });
      return Promise.resolve(() => {});
    });

    await onSyncProgress(handler);
    expect(listen).toHaveBeenCalledWith('sync://progress', expect.any(Function));
    expect(handler).toHaveBeenCalledWith({ phase: 'transferring', bytes_done: 50 });
  });

  it('checks destination for a project', async () => {
    invoke.mockResolvedValue({
      repo: 'owner/repo',
      branch: 'main',
      path: 'exp.zip',
      branch_exists: true,
      file_exists: false,
      file_sha: null,
    });
    await apiFetch('/github/check?project=horizon');
    expect(invoke).toHaveBeenCalledWith('github_check_destination', { project: 'horizon' });
  });

  it('triggers upload with project, confirmOverwrite and branch options', async () => {
    invoke.mockResolvedValue({
      commit_sha: 'c1',
      html_url: 'https://github.com/o/r/commit/c1',
      replaced: false,
      branch: 'update/horizon-1',
      created_branch: true,
    });
    await apiFetch('/github/upload', {
      method: 'POST',
      body: JSON.stringify({
        project: 'horizon',
        confirmOverwrite: true,
        createNewBranch: true,
        baseBranch: 'main',
        newBranch: 'update/horizon-1',
        targetBranch: null,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('github_upload', {
      project: 'horizon',
      confirmOverwrite: true,
      createNewBranch: true,
      baseBranch: 'main',
      newBranch: 'update/horizon-1',
      targetBranch: null,
    });
  });

  it('lists branches for a project via /github/branches', async () => {
    invoke.mockResolvedValue([
      { name: 'main', commit_sha: '111' },
      { name: 'develop', commit_sha: '222' },
    ]);
    const res = await apiFetch('/github/branches?project=src&repo=rafaeldeps/src-sync');
    expect(invoke).toHaveBeenCalledWith('github_list_branches', {
      project: 'src',
      repo: 'rafaeldeps/src-sync',
    });
    expect(res).toHaveLength(2);
  });

  it('saves personal access token', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/github/token', {
      method: 'POST',
      body: JSON.stringify({ token: 'ghp_secret123' }),
    });
    expect(invoke).toHaveBeenCalledWith('github_save_token', {
      token: 'ghp_secret123',
    });
  });

  it('removes personal access token', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/github/token', {
      method: 'DELETE',
    });
    expect(invoke).toHaveBeenCalledWith('github_remove_token');
  });

  it('tests personal access token', async () => {
    invoke.mockResolvedValue({ login: 'octocat', scopes: 'repo', valid: true });
    const result = await apiFetch('/github/token/test', {
      method: 'POST',
    });
    expect(invoke).toHaveBeenCalledWith('github_test_token');
    expect(result).toEqual({ login: 'octocat', scopes: 'repo', valid: true });
  });
});

// SEP-043: Multi-provider AI and 6th tab IA Global routes (T011, T020, T028)
describe('apiFetch Multi-Provider AI & Global Cross-Tab routing', () => {
  it('routes /ai/providers GET, save, active, test and DELETE', async () => {
    invoke.mockResolvedValue({ active_provider: 'gemini', providers: [] });
    await apiFetch('/ai/providers');
    expect(invoke).toHaveBeenCalledWith('ai_providers_status');

    await apiFetch('/ai/providers/save', {
      method: 'POST',
      body: JSON.stringify({
        provider_id: 'openai',
        api_key: 'sk-1234',
        model: 'gpt-4o-mini',
        set_active: true,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_provider_save', {
      providerId: 'openai',
      apiKey: 'sk-1234',
      model: 'gpt-4o-mini',
      baseUrl: null,
      customLabel: null,
      setActive: true,
    });

    await apiFetch('/ai/providers/active', {
      method: 'POST',
      body: JSON.stringify({ provider_id: 'anthropic', model: 'claude-3-5-sonnet-latest' }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_provider_set_active', {
      providerId: 'anthropic',
      model: 'claude-3-5-sonnet-latest',
    });

    await apiFetch('/ai/providers/test', {
      method: 'POST',
      body: JSON.stringify({ provider_id: 'opencode', api_key: 'oc-123' }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_provider_test', {
      providerId: 'opencode',
      apiKey: 'oc-123',
      model: null,
      baseUrl: null,
    });

    await apiFetch('/ai/providers/openai', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('ai_provider_remove', { providerId: 'openai' });
  });

  it('routes /ai/global/overview, /ai/chat/global and /ai/global/charts', async () => {
    invoke.mockResolvedValue({ workspaces: [], active_count: 0, total_records: 0 });
    await apiFetch('/ai/global/overview');
    expect(invoke).toHaveBeenCalledWith('ai_global_overview');

    await apiFetch('/ai/chat/global');
    expect(invoke).toHaveBeenCalledWith('ai_list_messages', { scope: 'global' });

    await apiFetch('/ai/chat/global', {
      method: 'POST',
      body: JSON.stringify({
        message: 'Compare Horizon e SRC',
        selected_scopes: ['horizon-v2', 'src'],
        generate_image: true,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_send_global_message', {
      payload: {
        message: 'Compare Horizon e SRC',
        selected_scopes: ['horizon-v2', 'src'],
        generate_image: true,
      },
    });

    await apiFetch('/ai/chat/global', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('ai_clear_messages', { scope: 'global' });

    await apiFetch('/ai/global/charts');
    expect(invoke).toHaveBeenCalledWith('ai_list_global_pinned_charts');

    await apiFetch('/ai/global/charts', {
      method: 'POST',
      body: JSON.stringify({ title: 'Cross Chart' }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_pin_global_chart', {
      payload: { title: 'Cross Chart' },
    });

    await apiFetch('/ai/global/charts/42', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('ai_delete_global_pinned_chart', { id: 42 });
  });
});

// SEP-042: dedicated Gemini AI Token routes (T008)
describe('apiFetch Gemini Token routing', () => {
  it('gets gemini token status', async () => {
    invoke.mockResolvedValue({ has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' });
    const res = await apiFetch('/gemini/token');
    expect(invoke).toHaveBeenCalledWith('gemini_token_status');
    expect(res).toEqual({ has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' });
  });

  it('saves gemini token and model', async () => {
    invoke.mockResolvedValue({ has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' });
    await apiFetch('/gemini/token', {
      method: 'POST',
      body: JSON.stringify({ token: 'AIza_secret_abcd', model: 'gemini-3.8-flash' }),
    });
    expect(invoke).toHaveBeenCalledWith('gemini_save_token', {
      token: 'AIza_secret_abcd',
      model: 'gemini-3.8-flash',
    });
  });

  it('removes gemini token', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/gemini/token', {
      method: 'DELETE',
    });
    expect(invoke).toHaveBeenCalledWith('gemini_remove_token');
  });

  it('tests gemini token connectivity', async () => {
    invoke.mockResolvedValue({ valid: true, model: 'gemini-3.8-flash', message: 'Conectado' });
    const result = await apiFetch('/gemini/token/test', {
      method: 'POST',
    });
    expect(invoke).toHaveBeenCalledWith('gemini_test_token');
    expect(result).toEqual({ valid: true, model: 'gemini-3.8-flash', message: 'Conectado' });
  });
});

// SEP-042: dedicated AI Chatbot Assistant routes (T016)
describe('apiFetch AI Chatbot routing', () => {
  it('lists messages for a specific scope', async () => {
    invoke.mockResolvedValue([{ id: 1, scope: 'horizon-v2', role: 'user', content: 'Olá' }]);
    const res = await apiFetch('/ai/chat?scope=horizon-v2');
    expect(invoke).toHaveBeenCalledWith('ai_list_messages', { scope: 'horizon-v2' });
    expect(res).toEqual([{ id: 1, scope: 'horizon-v2', role: 'user', content: 'Olá' }]);
  });

  it('sends message to chatbot and returns updated history', async () => {
    invoke.mockResolvedValue([
      { id: 1, scope: 'horizon-v2', role: 'user', content: 'Quantos projetos?' },
      { id: 2, scope: 'horizon-v2', role: 'assistant', content: 'Existem 42 projetos.', charts: [] },
    ]);
    const res = await apiFetch('/ai/chat', {
      method: 'POST',
      body: JSON.stringify({
        scope: 'horizon-v2',
        message: 'Quantos projetos?',
        generate_image: true,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('ai_send_message', {
      payload: {
        scope: 'horizon-v2',
        message: 'Quantos projetos?',
        generate_image: true,
      },
    });
    expect(res.length).toBe(2);
  });

  it('clears messages for a specific scope', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/ai/chat?scope=horizon-v2', {
      method: 'DELETE',
    });
    expect(invoke).toHaveBeenCalledWith('ai_clear_messages', { scope: 'horizon-v2' });
  });
});

// SEP-035: dedicated Egressos commands (T014, T023)
describe('apiFetch Egressos routing', () => {
  it('routes folder import with explicit path or null for dialog', async () => {
    invoke.mockResolvedValue({ total_files: 21, total_rows: 1142 });
    await apiFetch('/egressos/import', {
      method: 'POST',
      body: JSON.stringify({ path: '/home/thiagodeps/egressos/dados' }),
    });
    expect(invoke).toHaveBeenCalledWith('import_egressos_dir', {
      path: '/home/thiagodeps/egressos/dados',
    });

    await apiFetch('/egressos/import', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('import_egressos_dir', { path: null });
  });

  it('routes folder export with explicit path or null for dialog', async () => {
    invoke.mockResolvedValue({ total_files: 21, total_rows: 1142 });
    await apiFetch('/egressos/export', {
      method: 'POST',
      body: JSON.stringify({ path: '/tmp/dados' }),
    });
    expect(invoke).toHaveBeenCalledWith('export_egressos_dir', { path: '/tmp/dados' });

    await apiFetch('/egressos/export', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('export_egressos_dir', { path: null });
  });

  it('routes catalog view', async () => {
    invoke.mockResolvedValue({ loaded: true, total_files: 21, files: [] });
    await apiFetch('/egressos/catalog');
    expect(invoke).toHaveBeenCalledWith('egressos_get_catalog');
  });

  it('routes file envelope get and update', async () => {
    invoke.mockResolvedValue({ titulo: 'Perfis' });
    await apiFetch('/egressos/files/egressos_perfil/envelope');
    expect(invoke).toHaveBeenCalledWith('egressos_get_envelope', {
      fileKey: 'egressos_perfil',
    });

    await apiFetch('/egressos/files/egressos_perfil/envelope', {
      method: 'PUT',
      body: JSON.stringify({ titulo: 'Novo Título' }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_update_envelope', {
      fileKey: 'egressos_perfil',
      payload: { titulo: 'Novo Título' },
    });
  });

  it('lists and creates rows for a specific file and section', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch(
      '/egressos/files/vitrine/rows?section=empresas&limit=25&offset=50&search=aevo&sort=nome&order=asc'
    );
    expect(invoke).toHaveBeenCalledWith('egressos_list_rows', {
      fileKey: 'vitrine',
      sectionKey: 'empresas',
      limit: 25,
      offset: 50,
      search: 'aevo',
      sort: 'nome',
      order: 'asc',
    });

    invoke.mockResolvedValue({ id: 101, nome: 'AEVO' });
    await apiFetch('/egressos/files/vitrine/rows', {
      method: 'POST',
      body: JSON.stringify({ section_key: 'empresas', payload: { nome: 'AEVO', n: 3 } }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_create_row', {
      fileKey: 'vitrine',
      sectionKey: 'empresas',
      payload: { nome: 'AEVO', n: 3 },
    });
  });

  it('gets, updates (with propagate flag) and deletes (with propagate flag) a row by id', async () => {
    invoke.mockResolvedValue({ id: 42, label: 'A' });
    await apiFetch('/egressos/rows/42');
    expect(invoke).toHaveBeenCalledWith('egressos_get_row', { id: 42 });

    invoke.mockResolvedValue({ record: { id: 42 }, propagated_count: 3 });
    await apiFetch('/egressos/rows/42', {
      method: 'PUT',
      body: JSON.stringify({
        payload: { cargo_atual: 'Staff Engineer' },
        propagate: true,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_update_row', {
      id: 42,
      payload: { cargo_atual: 'Staff Engineer' },
      propagate: true,
    });

    invoke.mockResolvedValue({ deleted: 1, propagated_deleted: 2 });
    await apiFetch('/egressos/rows/42?propagate=true', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('egressos_delete_row', {
      id: 42,
      propagate: true,
    });

    await apiFetch('/egressos/rows/42', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('egressos_delete_row', {
      id: 42,
      propagate: false,
    });
  });
});

// SEP-036: dedicated egressos-dados GitHub organization auth routing (T006)
describe('apiFetch egressos-dados org auth routing', () => {
  it('routes auth status check to egressos_dados_status', async () => {
    invoke.mockResolvedValue({
      authorized: false,
      login: null,
      organization: 'ifesserra-lab',
      token_hint: null,
    });
    const status = await apiFetch('/egressos-dados/auth/status');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_status');
    expect(status.organization).toBe('ifesserra-lab');
  });

  it('routes special login with GitHub token to egressos_dados_login', async () => {
    invoke.mockResolvedValue({
      authorized: true,
      login: 'thiagodeps',
      organization: 'ifesserra-lab',
      token_hint: '9f2a',
    });
    const res = await apiFetch('/egressos-dados/auth/login', {
      method: 'POST',
      body: JSON.stringify({ token: 'ghp_123456789f2a' }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_login', {
      token: 'ghp_123456789f2a',
    });
    expect(res.authorized).toBe(true);
  });

  it('routes special logout to egressos_dados_logout', async () => {
    invoke.mockResolvedValue({
      authorized: false,
      login: null,
      organization: 'ifesserra-lab',
      token_hint: null,
    });
    await apiFetch('/egressos-dados/auth/logout', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_logout');
  });

  it('routes workspace metadata check to egressos_dados_get_workspace', async () => {
    invoke.mockResolvedValue({
      organization: 'ifesserra-lab',
      login: 'thiagodeps',
      token_hint: '9f2a',
      tables_ready: true,
    });
    await apiFetch('/egressos-dados/workspace');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_workspace');
  });
});

// SEP-037: dedicated egressos-dados catalog, CRUD, import/export, snapshots & sync routing (T005)
describe('apiFetch egressos-dados tables and sync routing', () => {
  it('routes catalog view to egressos_dados_get_catalog', async () => {
    invoke.mockResolvedValue({ loaded: true, total_files: 39, files: [] });
    await apiFetch('/egressos-dados/catalog');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_catalog');
  });

  it('routes list rows and create row for a fileKey and section', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch(
      '/egressos-dados/files/alunos/rows?section=alunos&limit=50&offset=0&search=demo&sort=nome&order=asc'
    );
    expect(invoke).toHaveBeenCalledWith('egressos_dados_list_rows', {
      fileKey: 'alunos',
      sectionKey: 'alunos',
      limit: 50,
      offset: 0,
      search: 'demo',
      sort: 'nome',
      order: 'asc',
    });

    invoke.mockResolvedValue({ _row_id: 1, id: 'egresso_demo_1', nome: 'Egresso Demo 1' });
    await apiFetch('/egressos-dados/files/alunos/rows', {
      method: 'POST',
      body: JSON.stringify({
        section_key: 'alunos',
        payload: { id: 'egresso_demo_1', nome: 'Egresso Demo 1' },
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_create_row', {
      fileKey: 'alunos',
      sectionKey: 'alunos',
      payload: { id: 'egresso_demo_1', nome: 'Egresso Demo 1' },
    });
  });

  it('routes get, update and delete row by numeric _row_id', async () => {
    invoke.mockResolvedValue({ _row_id: 77, id: 'egresso_demo_1', nome: 'Egresso Demo 1' });
    await apiFetch('/egressos-dados/rows/77');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_row', { id: 77 });

    invoke.mockResolvedValue({ record: { _row_id: 77 }, propagated_count: 4 });
    await apiFetch('/egressos-dados/rows/77', {
      method: 'PUT',
      body: JSON.stringify({
        payload: { id: 'egresso_demo_1', cargo_atual: 'Tech Lead' },
        propagate: true,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_update_row', {
      id: 77,
      payload: { id: 'egresso_demo_1', cargo_atual: 'Tech Lead' },
      propagate: true,
      reason: null,
    });

    invoke.mockResolvedValue({ deleted: 1, propagated_deleted: 2 });
    await apiFetch('/egressos-dados/rows/77?propagate=true', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_delete_row', {
      id: 77,
      propagate: true,
    });
  });

  it('routes envelope get/update, local import/export, snapshots and GitHub sync', async () => {
    invoke.mockResolvedValue({ total: 103 });
    await apiFetch('/egressos-dados/files/alunos/envelope');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_envelope', {
      fileKey: 'alunos',
    });

    await apiFetch('/egressos-dados/files/alunos/envelope', {
      method: 'PUT',
      body: JSON.stringify({ total: 104 }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_update_envelope', {
      fileKey: 'alunos',
      payload: { total: 104 },
    });

    await apiFetch('/egressos-dados/import', {
      method: 'POST',
      body: JSON.stringify({ path: '/home/thiagodeps/egressos-dados' }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_import_dir', {
      path: '/home/thiagodeps/egressos-dados',
    });

    await apiFetch('/egressos-dados/export', {
      method: 'POST',
      body: JSON.stringify({ path: '/home/thiagodeps/egressos-dados' }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_export_dir', {
      path: '/home/thiagodeps/egressos-dados',
    });

    await apiFetch('/egressos-dados/snapshots');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_list_snapshots');

    await apiFetch('/egressos-dados/sync/config');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_sync_get_config');

    await apiFetch('/egressos-dados/sync/config', {
      method: 'POST',
      body: JSON.stringify({
        repo: 'ifesserra-lab/egressos-dados',
        branch: 'main',
        path: '.',
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_sync_set_config', {
      repo: 'ifesserra-lab/egressos-dados',
      branch: 'main',
      path: '.',
    });

    await apiFetch('/egressos-dados/sync/download', {
      method: 'POST',
      body: JSON.stringify({
        source_url: 'https://github.com/ifesserra-lab/egressos-dados/tree/main',
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_sync_download', {
      sourceUrl: 'https://github.com/ifesserra-lab/egressos-dados/tree/main',
      repo: null,
      branch: null,
      path: null,
    });

    await apiFetch('/egressos-dados/sync/branches?repo=ifesserra-lab/egressos-dados');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_sync_list_branches', {
      repo: 'ifesserra-lab/egressos-dados',
    });

    await apiFetch('/egressos-dados/sync/upload', {
      method: 'POST',
      body: JSON.stringify({
        confirmOverwrite: true,
        commitMessage: 'Atualiza 39 datasets',
        createNewBranch: true,
        baseBranch: 'main',
        newBranch: 'update/egressos_dados-123',
        targetBranch: null,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('egressos_dados_sync_upload', {
      confirmOverwrite: true,
      commitMessage: 'Atualiza 39 datasets',
      createNewBranch: true,
      baseBranch: 'main',
      newBranch: 'update/egressos_dados-123',
      targetBranch: null,
    });
  });
});

// SEP-039: dedicated Horizon v2 routes (/horizon-v2/*) and progress listener (T015)
describe('apiFetch Horizon v2 routing', () => {
  it('routes /horizon-v2/:entity list, get, create, update and delete to hv2_* commands', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    await apiFetch('/horizon-v2/initiatives?limit=50&offset=0&search=sigpesq&sort=enrichment&order=desc');
    expect(invoke).toHaveBeenCalledWith('hv2_list_entities', {
      entity: 'initiatives',
      limit: 50,
      offset: 0,
      search: 'sigpesq',
      sort: 'enrichment',
      order: 'desc',
    });

    invoke.mockResolvedValue({ id: 42, name: 'Projeto IA' });
    await apiFetch('/horizon-v2/initiatives/42');
    expect(invoke).toHaveBeenCalledWith('hv2_get_entity', { entity: 'initiatives', id: 42 });

    invoke.mockResolvedValue({ id: 43, name: 'Nova Iniciativa' });
    await apiFetch('/horizon-v2/initiatives', {
      method: 'POST',
      body: JSON.stringify({ name: 'Nova Iniciativa' }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_create_entity', {
      entity: 'initiatives',
      payload: { name: 'Nova Iniciativa' },
    });

    invoke.mockResolvedValue({ id: 42, name: 'Editada' });
    await apiFetch('/horizon-v2/initiatives/42', {
      method: 'PUT',
      body: JSON.stringify({ name: 'Editada' }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_update_entity', {
      entity: 'initiatives',
      id: 42,
      payload: { name: 'Editada' },
    });

    invoke.mockResolvedValue(null);
    await apiFetch('/horizon-v2/initiatives/42', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('hv2_delete_entity', { entity: 'initiatives', id: 42 });
  });

  it('routes /horizon-v2/merge/:entity, /horizon-v2/link, /horizon-v2/import and /horizon-v2/export', async () => {
    invoke.mockResolvedValue({ id: 1, name: 'Grupo Unificado' });
    await apiFetch('/horizon-v2/merge/groups', {
      method: 'POST',
      body: JSON.stringify({ source_ids: [1, 2], resolved_data: { name: 'Grupo Unificado' } }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_merge_entities', {
      entity: 'groups',
      sourceIds: [1, 2],
      resolvedData: { name: 'Grupo Unificado' },
    });

    invoke.mockResolvedValue({ id: 1 });
    await apiFetch('/horizon-v2/link', {
      method: 'POST',
      body: JSON.stringify({
        parent_type: 'researchers',
        parent_id: 1,
        child_type: 'groups',
        child_id: 7,
      }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_link_entities', {
      parentType: 'researchers',
      parentId: 1,
      childType: 'groups',
      childId: 7,
    });

    invoke.mockResolvedValue({ total_rows: 70615, tables: [] });
    await apiFetch('/horizon-v2/import', {
      method: 'POST',
      body: JSON.stringify({ path: '/tmp/exports_canonical.zip' }),
    });
    expect(invoke).toHaveBeenCalledWith('import_horizon_v2_zip', {
      path: '/tmp/exports_canonical.zip',
    });

    await apiFetch('/horizon-v2/import', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('import_horizon_v2_zip', { path: null });

    invoke.mockResolvedValue({ tables: [], preserved_entries: 683, path: '/tmp/out.zip' });
    await apiFetch('/horizon-v2/export', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('export_horizon_v2_zip');
  });

  it('registers import progress listener via onHorizonV2ImportProgress', async () => {
    const handler = vi.fn();
    listen.mockImplementation((event, cb) => {
      cb({ payload: { table: 'hv2_initiatives', rows: 15505 } });
      return Promise.resolve(() => {});
    });

    await onHorizonV2ImportProgress(handler);
    expect(listen).toHaveBeenCalledWith('horizon-v2-import://progress', expect.any(Function));
    expect(handler).toHaveBeenCalledWith({ table: 'hv2_initiatives', rows: 15505 });
  });
});

// SEP-040: projects status & multi-domain analytics routing (T013, T021)
describe('apiFetch SEP-040 analytics and projects status routing', () => {
  it('routes GET /projects/status to projects_status before generic entity routes', async () => {
    invoke.mockResolvedValue([{ id: 'horizon-v2', active: true, total_rows: 70545 }]);
    const res = await apiFetch('/projects/status');
    expect(invoke).toHaveBeenCalledWith('projects_status');
    expect(res[0].id).toBe('horizon-v2');
  });

  it('routes GET /horizon-v2/analytics and GET /analytics with optional entity query parameter', async () => {
    invoke.mockResolvedValue({ scope: 'horizon-v2', loaded: true });
    await apiFetch('/horizon-v2/analytics');
    expect(invoke).toHaveBeenCalledWith('hv2_get_analytics', { entity: null });

    await apiFetch('/horizon-v2/analytics?entity=initiatives');
    expect(invoke).toHaveBeenCalledWith('hv2_get_analytics', { entity: 'initiatives' });

    await apiFetch('/analytics');
    expect(invoke).toHaveBeenCalledWith('get_horizon_analytics', { entity: null });

    await apiFetch('/analytics?entity=researchers');
    expect(invoke).toHaveBeenCalledWith('get_horizon_analytics', { entity: 'researchers' });
  });

  it('routes GET /src/analytics, GET /egressos/analytics and GET /egressos-dados/analytics', async () => {
    invoke.mockResolvedValue({ scope: 'src', loaded: true });
    await apiFetch('/src/analytics');
    expect(invoke).toHaveBeenCalledWith('src_get_analytics');

    await apiFetch('/egressos/analytics');
    expect(invoke).toHaveBeenCalledWith('egressos_get_analytics', { fileKey: null });

    await apiFetch('/egressos/analytics?file=egressos_perfil');
    expect(invoke).toHaveBeenCalledWith('egressos_get_analytics', { fileKey: 'egressos_perfil' });

    await apiFetch('/egressos-dados/analytics');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_analytics', { fileKey: null });

    await apiFetch('/egressos-dados/analytics?file=alunos');
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_analytics', { fileKey: 'alunos' });
  });
});

// SEP-041: filters parameter forwarding on tables & dashboards + custom charts CRUD (T007, T016, T020)
describe('apiFetch SEP-041 filters and custom charts routing', () => {
  it('forwards serialized filters query parameter to table listing commands across all 5 workspaces', async () => {
    invoke.mockResolvedValue({ items: [], total: 0 });
    const spec = JSON.stringify({
      logic: 'and',
      rules: [{ field: 'status', operator: 'equals', value: 'Active' }],
    });
    const encoded = encodeURIComponent(spec);

    await apiFetch(`/horizon-v2/initiatives?limit=50&offset=0&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('hv2_list_entities', {
      entity: 'initiatives',
      limit: 50,
      offset: 0,
      search: null,
      sort: null,
      order: null,
      filters: spec,
    });

    await apiFetch(`/initiatives?limit=50&offset=0&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('list_entities', {
      entity: 'initiatives',
      limit: 50,
      offset: 0,
      search: null,
      sort: null,
      order: null,
      filters: spec,
    });

    await apiFetch(`/src/acoes?limit=50&offset=0&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('src_list_acoes', {
      limit: 50,
      offset: 0,
      search: null,
      sort: null,
      order: null,
      filters: spec,
    });

    await apiFetch(`/egressos/files/egressos_perfil/rows?section=perfis&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('egressos_list_rows', {
      fileKey: 'egressos_perfil',
      sectionKey: 'perfis',
      limit: null,
      offset: null,
      search: null,
      sort: null,
      order: null,
      filters: spec,
    });

    await apiFetch(`/egressos-dados/files/alunos/rows?section=alunos&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('egressos_dados_list_rows', {
      fileKey: 'alunos',
      sectionKey: 'alunos',
      limit: null,
      offset: null,
      search: null,
      sort: null,
      order: null,
      filters: spec,
    });
  });

  it('forwards serialized filters query parameter to all 5 analytics commands', async () => {
    invoke.mockResolvedValue({ scope: 'horizon-v2', loaded: true });
    const spec = JSON.stringify({
      logic: 'or',
      rules: [{ field: 'research_groups', operator: 'contains', value: 'Conexos' }],
    });
    const encoded = encodeURIComponent(spec);

    await apiFetch(`/horizon-v2/analytics?entity=initiatives&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('hv2_get_analytics', {
      entity: 'initiatives',
      filters: spec,
    });

    await apiFetch(`/analytics?filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('get_horizon_analytics', {
      entity: null,
      filters: spec,
    });

    await apiFetch(`/src/analytics?filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('src_get_analytics', {
      filters: spec,
    });

    await apiFetch(`/egressos/analytics?file=egressos_perfil&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('egressos_get_analytics', {
      fileKey: 'egressos_perfil',
      filters: spec,
    });

    await apiFetch(`/egressos-dados/analytics?file=alunos&filters=${encoded}`);
    expect(invoke).toHaveBeenCalledWith('egressos_dados_get_analytics', {
      fileKey: 'alunos',
      filters: spec,
    });
  });

  it('routes POST /custom-charts, GET /custom-charts and DELETE /custom-charts/:id before generic entity routes', async () => {
    const payload = {
      scope: 'horizon-v2',
      entity: 'initiatives',
      title: 'Iniciativas por Status',
      kind: 'bar',
      group_by: 'status',
      metric: 'count',
      metric_field: null,
      filter_spec: { logic: 'and', rules: [] },
    };
    invoke.mockResolvedValue({ id: 10, ...payload });
    await apiFetch('/custom-charts', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
    expect(invoke).toHaveBeenCalledWith('create_custom_chart', { payload });

    invoke.mockResolvedValue([{ id: 10, ...payload }]);
    await apiFetch('/custom-charts?scope=horizon-v2&entity=initiatives');
    expect(invoke).toHaveBeenCalledWith('list_custom_charts', {
      scope: 'horizon-v2',
      entity: 'initiatives',
    });

    invoke.mockResolvedValue(null);
    await apiFetch('/custom-charts/10', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('delete_custom_chart', { id: 10 });
  });
});




describe('SEP-043 listagens-cota routes', () => {
  it('maps status', async () => {
    invoke.mockResolvedValue({ carregado: false });
    await apiFetch('/listagens-cota/status');
    expect(invoke).toHaveBeenCalledWith('listagens_cota_status');
  });

  it('maps import with selecao and null defaults', async () => {
    invoke.mockResolvedValue(null);
    await apiFetch('/listagens-cota/import', {
      method: 'POST',
      body: JSON.stringify({ selecao: 'pasta' }),
    });
    expect(invoke).toHaveBeenCalledWith('listagens_cota_import', { paths: null, selecao: 'pasta' });
    invoke.mockClear();
    await apiFetch('/listagens-cota/import', {
      method: 'POST',
      body: JSON.stringify({ paths: ['/x'] }),
    });
    expect(invoke).toHaveBeenCalledWith('listagens_cota_import', { paths: ['/x'], selecao: null });
    invoke.mockClear();
    await apiFetch('/listagens-cota/import', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('listagens_cota_import', { paths: null, selecao: null });
  });

  it('maps view with filtro and limiar, nulls when absent', async () => {
    invoke.mockResolvedValue({ estado: 'ok' });
    await apiFetch('/listagens-cota/view?filtro=remunerada&limiar=7');
    expect(invoke).toHaveBeenCalledWith('listagens_cota_get_view', { filtro: 'remunerada', limiar: 7 });
    invoke.mockClear();
    await apiFetch('/listagens-cota/view');
    expect(invoke).toHaveBeenCalledWith('listagens_cota_get_view', { filtro: null, limiar: null });
  });

  it('maps review with filtro and situacao, nulls when absent', async () => {
    invoke.mockResolvedValue([]);
    await apiFetch('/listagens-cota/review?filtro=todas&situacao=ambiguo');
    expect(invoke).toHaveBeenCalledWith('listagens_cota_list_review', { filtro: 'todas', situacao: 'ambiguo' });
    invoke.mockClear();
    await apiFetch('/listagens-cota/review');
    expect(invoke).toHaveBeenCalledWith('listagens_cota_list_review', { filtro: null, situacao: null });
  });

  it('maps clear', async () => {
    invoke.mockResolvedValue({ arquivos_removidos: 1 });
    await apiFetch('/listagens-cota/data', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('listagens_cota_clear');
  });

  it('listens to the import progress event', async () => {
    const handler = vi.fn();
    listen.mockImplementation((_e, cb) => {
      cb({ payload: { fase: 'lendo', arquivos_feitos: 1, arquivos_total: 2 } });
      return Promise.resolve(() => {});
    });
    await onListagensCotaImportProgress(handler);
    expect(listen).toHaveBeenCalledWith('listagens-cota-import://progress', expect.any(Function));
    expect(handler).toHaveBeenCalledWith({ fase: 'lendo', arquivos_feitos: 1, arquivos_total: 2 });
  });
});

describe('SEP-044 Horizon v2 horizon_id routing', () => {
  it('routes GET /horizon-v2/:route/by-horizon-id?horizon_id=... to hv2_get_by_horizon_id', async () => {
    invoke.mockResolvedValue({ id: 10, horizon_id: 'person:lattes:0059221043399777' });
    const hid = 'person:lattes:0059221043399777';
    await apiFetch(`/horizon-v2/researchers/by-horizon-id?horizon_id=${encodeURIComponent(hid)}`);
    expect(invoke).toHaveBeenCalledWith('hv2_get_by_horizon_id', {
      entity: 'researchers',
      horizonId: hid,
    });
  });
});

describe('SEP-045 Horizon v2 curation operations routing', () => {
  it('extracts _curation_reason from PUT /horizon-v2/:entity/:id into reason arg', async () => {
    invoke.mockResolvedValue({ id: 10, name: 'Ada' });
    await apiFetch('/horizon-v2/researchers/10', {
      method: 'PUT',
      body: JSON.stringify({ name: 'Ada', _curation_reason: 'Correção Lattes' }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_update_entity', {
      entity: 'researchers',
      id: 10,
      payload: { name: 'Ada' },
      reason: 'Correção Lattes',
    });
  });

  it('routes curation list, undo and relational-options commands', async () => {
    invoke.mockResolvedValueOnce({ items: [], counts: { total: 0, pending: 0, sent: 0, applied: 0, conflict: 0 } });
    await apiFetch('/horizon-v2/curation/operations?status=pending');
    expect(invoke).toHaveBeenCalledWith('hv2_list_curation_operations', { status: 'pending' });

    invoke.mockResolvedValueOnce(null);
    await apiFetch('/horizon-v2/curation/operations/op-123', { method: 'DELETE' });
    expect(invoke).toHaveBeenCalledWith('hv2_undo_curation_operation', { opId: 'op-123' });

    invoke.mockResolvedValueOnce([]);
    await apiFetch('/horizon-v2/curation/relational-options?target=campuses');
    expect(invoke).toHaveBeenCalledWith('hv2_relational_options', { target: 'campuses' });
  });

  it('SEP-046: forwards reason in POST /horizon-v2/merge/:entity to hv2_merge_entities', async () => {
    invoke.mockResolvedValueOnce({ id: 10, name: 'Ada' });
    await apiFetch('/horizon-v2/merge/researchers', {
      method: 'POST',
      body: JSON.stringify({
        source_ids: [10, 20],
        resolved_data: { name: 'Ada' },
        reason: 'Duplicata SigPesq',
      }),
    });
    expect(invoke).toHaveBeenCalledWith('hv2_merge_entities', {
      entity: 'researchers',
      sourceIds: [10, 20],
      resolvedData: { name: 'Ada' },
      reason: 'Duplicata SigPesq',
    });
  });

  it('SEP-054: forwards _curation_reason on src_update_acao / egressos_dados_update_row and routes /curation/operations*', async () => {
    invoke.mockResolvedValueOnce(null);
    await apiFetch('/src/acoes/10', {
      method: 'PUT',
      body: JSON.stringify({ campus: 'Serra', _curation_reason: 'Campus correto' }),
    });
    expect(invoke).toHaveBeenCalledWith('src_update_acao', {
      id: 10,
      payload: { campus: 'Serra' },
      reason: 'Campus correto',
    });

    invoke.mockResolvedValueOnce({ items: [], counts: { total: 0 } });
    await apiFetch('/curation/operations?project=src&status=pending');
    expect(invoke).toHaveBeenCalledWith('project_curation_list_operations', {
      project: 'src',
      status: 'pending',
    });

    invoke.mockResolvedValueOnce(null);
    await apiFetch('/curation/operations/op-1/mark-removal?project=egressos_dados', {
      method: 'POST',
    });
    expect(invoke).toHaveBeenCalledWith('project_curation_mark_removal', {
      project: 'egressos_dados',
      opId: 'op-1',
    });

    invoke.mockResolvedValueOnce({ report_present: true });
    await apiFetch('/curation/operations/refresh-report?project=src', { method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('project_curation_refresh_report', {
      project: 'src',
    });
  });
});
