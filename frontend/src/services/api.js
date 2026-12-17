import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

// IPC bridge (SEP-017). Every React component calls apiFetch, so translating
// here — and only here — keeps all of them unchanged. The observable contract is
// preserved on purpose: same arguments, parsed result, Error on failure.
//
// Matched in order; the first entry whose pattern and method both match wins.
// `/link` must precede the generic `/{entity}` POST, or it would be read as a
// request to create an entity named "link".
const ROUTES = [
  // SEP-040 / SEP-041: status dos 5 ambientes, rotas analíticas multidomínio e gráficos personalizados
  [/^\/projects\/status$/, 'GET', () =>
    invoke('projects_status')],

  [/^\/custom-charts$/, 'POST', (_m, b) =>
    invoke('create_custom_chart', { payload: b ?? {} })],

  [/^\/custom-charts$/, 'GET', (_m, _b, q) =>
    invoke('list_custom_charts', {
      scope: q.get('scope') ?? '',
      entity: q.get('entity') ?? null,
    })],

  [/^\/custom-charts\/(\d+)$/, 'DELETE', (m) =>
    invoke('delete_custom_chart', { id: Number(m[1]) })],

  [/^\/horizon-v2\/analytics$/, 'GET', (_m, _b, q) =>
    invoke('hv2_get_analytics', {
      entity: q.get('entity') ?? null,
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/analytics$/, 'GET', (_m, _b, q) =>
    invoke('get_horizon_analytics', {
      entity: q.get('entity') ?? null,
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/src\/analytics$/, 'GET', (_m, _b, q) =>
    q.has('filters')
      ? invoke('src_get_analytics', { filters: q.get('filters') })
      : invoke('src_get_analytics')],

  [/^\/egressos\/analytics$/, 'GET', (_m, _b, q) =>
    invoke('egressos_get_analytics', {
      fileKey: q.get('file') ?? null,
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/egressos-dados\/analytics$/, 'GET', (_m, _b, q) =>
    invoke('egressos_dados_get_analytics', {
      fileKey: q.get('file') ?? null,
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  // SEP-033: dedicated SRC routes must precede the generic /{entity} patterns,
  // or "/src/acoes" would be read as a request to list an entity named "src".
  [/^\/src\/import$/, 'POST', (_m, b) =>
    invoke('import_src_json', { path: b?.path ?? null })],

  [/^\/src\/export$/, 'POST', () =>
    invoke('export_src_json')],

  [/^\/src\/meta$/, 'PUT', (_m, b) =>
    invoke('src_update_meta', { campus: b.campus ?? null })],

  [/^\/src\/meta$/, 'GET', () =>
    invoke('src_get_meta')],

  // SEP-033 / US3: curadoria das ações — mesmos parâmetros do genérico,
  // porém nos comandos dedicados (R6: o caminho do Horizon fica invariante).
  [/^\/src\/acoes$/, 'GET', (m, _b, q) =>
    invoke('src_list_acoes', {
      limit: q.has('limit') ? Number(q.get('limit')) : null,
      offset: q.has('offset') ? Number(q.get('offset')) : null,
      search: q.get('search'),
      sort: q.get('sort'),
      order: q.get('order'),
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/src\/acoes$/, 'POST', (_m, b) =>
    invoke('src_create_acao', { payload: b ?? {} })],

  // participações moram sob a ação; precisa vir antes de /src/acoes/:id.
  [/^\/src\/acoes\/(\d+)\/participacoes$/, 'GET', (m) =>
    invoke('src_list_participacoes', { acaoId: Number(m[1]) })],

  [/^\/src\/acoes\/(\d+)\/participacoes$/, 'POST', (m, b) =>
    invoke('src_create_participacao', { acaoId: Number(m[1]), payload: b ?? {} })],

  [/^\/src\/acoes\/(\d+)$/, 'GET', (m) =>
    invoke('src_get_acao', { id: Number(m[1]) })],

  [/^\/src\/acoes\/(\d+)$/, 'PUT', (m, b) => {
    const body = b ?? {};
    const { _curation_reason, ...rest } = body;
    return invoke('src_update_acao', {
      id: Number(m[1]),
      payload: rest,
      reason: _curation_reason ?? null,
    });
  }],

  [/^\/src\/acoes\/(\d+)$/, 'DELETE', (m, _b, q) =>
    invoke('src_delete_acao', { id: Number(m[1]), force: q.get('force') === 'true' })],

  [/^\/src\/participacoes\/(\d+)$/, 'PUT', (m, b) =>
    invoke('src_update_participacao', { id: Number(m[1]), payload: b ?? {} })],

  [/^\/src\/participacoes\/(\d+)$/, 'DELETE', (m) =>
    invoke('src_delete_participacao', { id: Number(m[1]) })],

  // SEP-035: dedicated Egressos routes (must precede generic /{entity})
  [/^\/egressos\/import$/, 'POST', (_m, b) =>
    invoke('import_egressos_dir', { path: b?.path ?? null })],

  [/^\/egressos\/export$/, 'POST', (_m, b) =>
    invoke('export_egressos_dir', { path: b?.path ?? null })],

  [/^\/egressos\/catalog$/, 'GET', () =>
    invoke('egressos_get_catalog')],

  [/^\/egressos\/files\/([^/?]+)\/envelope$/, 'GET', (m) =>
    invoke('egressos_get_envelope', { fileKey: m[1] })],

  [/^\/egressos\/files\/([^/?]+)\/envelope$/, 'PUT', (m, b) =>
    invoke('egressos_update_envelope', { fileKey: m[1], payload: b ?? {} })],

  [/^\/egressos\/files\/([^/?]+)\/rows$/, 'GET', (m, _b, q) =>
    invoke('egressos_list_rows', {
      fileKey: m[1],
      sectionKey: q.get('section'),
      limit: q.has('limit') ? Number(q.get('limit')) : null,
      offset: q.has('offset') ? Number(q.get('offset')) : null,
      search: q.get('search'),
      sort: q.get('sort'),
      order: q.get('order'),
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/egressos\/files\/([^/?]+)\/rows$/, 'POST', (m, b, q) =>
    invoke('egressos_create_row', {
      fileKey: m[1],
      sectionKey: b?.section_key ?? q.get('section'),
      payload: b?.payload ?? b ?? {},
    })],

  [/^\/egressos\/rows\/(\d+)$/, 'GET', (m) =>
    invoke('egressos_get_row', { id: Number(m[1]) })],

  [/^\/egressos\/rows\/(\d+)$/, 'PUT', (m, b) =>
    invoke('egressos_update_row', {
      id: Number(m[1]),
      payload: b?.payload ?? b ?? {},
      propagate: Boolean(b?.propagate),
    })],

  [/^\/egressos\/rows\/(\d+)$/, 'DELETE', (m, _b, q) =>
    invoke('egressos_delete_row', {
      id: Number(m[1]),
      propagate: q.get('propagate') === 'true',
    })],

  // SEP-036: dedicated egressos-dados GitHub organization (`ifesserra-lab`) auth routes
  [/^\/egressos-dados\/auth\/status$/, 'GET', () =>
    invoke('egressos_dados_status')],

  [/^\/egressos-dados\/auth\/login$/, 'POST', (_m, b) =>
    invoke('egressos_dados_login', { token: b?.token ?? '' })],

  [/^\/egressos-dados\/auth\/logout$/, 'DELETE', () =>
    invoke('egressos_dados_logout')],

  [/^\/egressos-dados\/workspace$/, 'GET', () =>
    invoke('egressos_dados_get_workspace')],

  // SEP-037: dedicated egressos-dados catalog, CRUD, local import/export, snapshots & GitHub sync
  [/^\/egressos-dados\/catalog$/, 'GET', () =>
    invoke('egressos_dados_get_catalog')],

  [/^\/egressos-dados\/files\/([^/?]+)\/rows$/, 'GET', (m, _b, q) =>
    invoke('egressos_dados_list_rows', {
      fileKey: m[1],
      sectionKey: q.get('section') ?? null,
      limit: q.has('limit') ? Number(q.get('limit')) : null,
      offset: q.has('offset') ? Number(q.get('offset')) : null,
      search: q.get('search'),
      sort: q.get('sort'),
      order: q.get('order'),
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/egressos-dados\/files\/([^/?]+)\/rows$/, 'POST', (m, b) =>
    invoke('egressos_dados_create_row', {
      fileKey: m[1],
      sectionKey: b?.section_key ?? b?.sectionKey ?? null,
      payload: b?.payload ?? b ?? {},
    })],

  [/^\/egressos-dados\/files\/([^/?]+)\/envelope$/, 'GET', (m) =>
    invoke('egressos_dados_get_envelope', { fileKey: m[1] })],

  [/^\/egressos-dados\/files\/([^/?]+)\/envelope$/, 'PUT', (m, b) =>
    invoke('egressos_dados_update_envelope', { fileKey: m[1], payload: b ?? {} })],

  [/^\/egressos-dados\/rows\/(\d+)$/, 'GET', (m) =>
    invoke('egressos_dados_get_row', { id: Number(m[1]) })],

  [/^\/egressos-dados\/rows\/(\d+)$/, 'PUT', (m, b) => {
    const rawPayload = b?.payload ?? b ?? {};
    const { _curation_reason, ...rest } = rawPayload;
    return invoke('egressos_dados_update_row', {
      id: Number(m[1]),
      payload: rest,
      propagate: b?.propagate ?? false,
      reason: b?._curation_reason ?? _curation_reason ?? null,
    });
  }],

  [/^\/egressos-dados\/rows\/(\d+)$/, 'DELETE', (m, _b, q) =>
    invoke('egressos_dados_delete_row', {
      id: Number(m[1]),
      propagate: q.get('propagate') === 'true',
    })],

  [/^\/egressos-dados\/import$/, 'POST', (_m, b) =>
    invoke('egressos_dados_import_dir', { path: b?.path ?? null })],

  [/^\/egressos-dados\/export$/, 'POST', (_m, b) =>
    invoke('egressos_dados_export_dir', { path: b?.path ?? null })],

  [/^\/egressos-dados\/snapshots$/, 'GET', () =>
    invoke('egressos_dados_list_snapshots')],

  [/^\/egressos-dados\/sync\/config$/, 'GET', () =>
    invoke('egressos_dados_sync_get_config')],

  [/^\/egressos-dados\/sync\/config$/, 'POST', (_m, b) =>
    invoke('egressos_dados_sync_set_config', {
      repo: b?.repo ?? '',
      branch: b?.branch ?? '',
      path: b?.path ?? '',
    })],

  [/^\/egressos-dados\/sync\/branches$/, 'GET', (_m, _b, q) =>
    invoke('egressos_dados_sync_list_branches', {
      repo: q.get('repo') ?? null,
    })],

  [/^\/egressos-dados\/sync\/download$/, 'POST', (_m, b) =>
    invoke('egressos_dados_sync_download', {
      sourceUrl: b?.source_url ?? b?.sourceUrl ?? b?.url ?? null,
      repo: b?.repo ?? null,
      branch: b?.branch ?? null,
      path: b?.path ?? null,
    })],

  [/^\/egressos-dados\/sync\/upload$/, 'POST', (_m, b) =>
    invoke('egressos_dados_sync_upload', {
      confirmOverwrite: b?.confirmOverwrite ?? b?.confirm_overwrite ?? true,
      commitMessage: b?.commitMessage ?? b?.commit_message ?? null,
      createNewBranch: b?.createNewBranch ?? b?.create_new_branch ?? false,
      baseBranch: b?.baseBranch ?? b?.base_branch ?? null,
      newBranch: b?.newBranch ?? b?.new_branch ?? null,
      targetBranch: b?.targetBranch ?? b?.target_branch ?? null,
    })],

  // SEP-043: Bolsistas x Cota x Sexo (listagens de matricula), gated pela sessao egressos-dados
  [/^\/listagens-cota\/status$/, 'GET', () =>
    invoke('listagens_cota_status')],

  [/^\/listagens-cota\/import$/, 'POST', (_m, b) =>
    invoke('listagens_cota_import', {
      paths: b?.paths ?? null,
      selecao: b?.selecao ?? null,
    })],

  [/^\/listagens-cota\/view$/, 'GET', (_m, _b, q) =>
    invoke('listagens_cota_get_view', {
      filtro: q.get('filtro') ?? null,
      limiar: q.has('limiar') ? Number(q.get('limiar')) : null,
    })],

  [/^\/listagens-cota\/review$/, 'GET', (_m, _b, q) =>
    invoke('listagens_cota_list_review', {
      filtro: q.get('filtro') ?? null,
      situacao: q.get('situacao') ?? null,
    })],

  [/^\/listagens-cota\/data$/, 'DELETE', () =>
    invoke('listagens_cota_clear')],

  [/^\/auth\/login$/, 'POST', (_m, b) =>
    invoke('login', { email: b.email, password: b.password })],

  [/^\/auth\/register$/, 'POST', (_m, b) =>
    invoke('register', {
      email: b.email,
      password: b.password,
      passwordConfirm: b.password_confirm,
    })],

  [/^\/merge\/([^/?]+)$/, 'POST', (m, b) =>
    invoke('merge_entities', {
      entity: m[1], sourceIds: b.source_ids, resolvedData: b.resolved_data,
    })],

  [/^\/link$/, 'POST', (_m, b) =>
    invoke('link_entities', {
      parentType: b.parent_type, parentId: b.parent_id,
      childType: b.child_type, childId: b.child_id,
    })],

  // SEP-034: sincronização com o GitHub — precisa preceder o genérico
  // /{entity}, senão "/github/config" viraria uma entidade chamada "github".
  [/^\/github\/config$/, 'GET', (_m, _b, q) =>
    invoke('github_get_config', { project: q.get('project') })],

  [/^\/github\/config$/, 'POST', (_m, b) =>
    invoke('github_set_config', {
      project: b.project, repo: b.repo, branch: b.branch, path: b.path,
    })],

  [/^\/github\/download$/, 'POST', (_m, b) =>
    invoke('github_download', { project: b.project, url: b.url })],

  [/^\/github\/check$/, 'GET', (_m, _b, q) =>
    invoke('github_check_destination', { project: q.get('project') })],

  [/^\/github\/branches$/, 'GET', (_m, _b, q) =>
    invoke('github_list_branches', {
      project: q.get('project'),
      repo: q.get('repo') ?? null,
    })],

  [/^\/github\/upload$/, 'POST', (_m, b) =>
    invoke('github_upload', {
      project: b.project,
      confirmOverwrite: b?.confirmOverwrite ?? false,
      createNewBranch: b?.createNewBranch ?? b?.create_new_branch ?? false,
      baseBranch: b?.baseBranch ?? b?.base_branch ?? null,
      newBranch: b?.newBranch ?? b?.new_branch ?? null,
      targetBranch: b?.targetBranch ?? b?.target_branch ?? null,
    })],

  [/^\/github\/token$/, 'POST', (_m, b) =>
    invoke('github_save_token', { token: b.token })],

  [/^\/github\/token$/, 'DELETE', () =>
    invoke('github_remove_token')],

  [/^\/github\/token\/test$/, 'POST', () =>
    invoke('github_test_token')],

  // SEP-042: Gemini AI Token (FR-001, FR-002)
  [/^\/gemini\/token$/, 'GET', () =>
    invoke('gemini_token_status')],

  [/^\/gemini\/token$/, 'POST', (_m, b) =>
    invoke('gemini_save_token', { token: b?.token ?? '', model: b?.model ?? null })],

  [/^\/gemini\/token$/, 'DELETE', () =>
    invoke('gemini_remove_token')],

  [/^\/gemini\/token\/test$/, 'POST', () =>
    invoke('gemini_test_token')],

  // SEP-043: Multi-Provider AI Configuration (FR-001..FR-005)
  [/^\/ai\/providers$/, 'GET', () =>
    invoke('ai_providers_status')],

  [/^\/ai\/providers\/save$/, 'POST', (_m, b) =>
    invoke('ai_provider_save', {
      providerId: b?.provider_id ?? b?.providerId ?? '',
      apiKey: b?.api_key ?? b?.apiKey ?? null,
      model: b?.model ?? null,
      baseUrl: b?.base_url ?? b?.baseUrl ?? null,
      customLabel: b?.custom_label ?? b?.customLabel ?? null,
      setActive: b?.set_active ?? b?.setActive ?? false,
    })],

  [/^\/ai\/providers\/active$/, 'POST', (_m, b) =>
    invoke('ai_provider_set_active', {
      providerId: b?.provider_id ?? b?.providerId ?? '',
      model: b?.model ?? null,
    })],

  [/^\/ai\/providers\/test$/, 'POST', (_m, b) =>
    invoke('ai_provider_test', {
      providerId: b?.provider_id ?? b?.providerId ?? '',
      apiKey: b?.api_key ?? b?.apiKey ?? null,
      model: b?.model ?? null,
      baseUrl: b?.base_url ?? b?.baseUrl ?? null,
    })],

  [/^\/ai\/providers\/([^/?]+)$/, 'DELETE', (m) =>
    invoke('ai_provider_remove', { providerId: m[1] })],

  // SEP-043: 6ª Aba — IA Global & Cross-Tab Analytics (FR-006..FR-013)
  [/^\/ai\/global\/overview$/, 'GET', () =>
    invoke('ai_global_overview')],

  [/^\/ai\/global\/charts$/, 'GET', () =>
    invoke('ai_list_global_pinned_charts')],

  [/^\/ai\/global\/charts$/, 'POST', (_m, b) =>
    invoke('ai_pin_global_chart', { payload: b ?? {} })],

  [/^\/ai\/global\/charts\/(\d+)$/, 'DELETE', (m) =>
    invoke('ai_delete_global_pinned_chart', { id: Number(m[1]) })],

  [/^\/ai\/chat\/global$/, 'GET', () =>
    invoke('ai_list_messages', { scope: 'global' })],

  [/^\/ai\/chat\/global$/, 'POST', (_m, b) =>
    invoke('ai_send_global_message', {
      payload: {
        message: b?.message ?? '',
        selected_scopes: Array.isArray(b?.selected_scopes) ? b.selected_scopes : [],
        generate_image: Boolean(b?.generate_image),
      },
    })],

  [/^\/ai\/chat\/global$/, 'DELETE', () =>
    invoke('ai_clear_messages', { scope: 'global' })],

  // SEP-042: AI Chatbot Assistant (FR-003..FR-009)
  [/^\/ai\/chat(?:\?.*)?$/, 'GET', (_m, _b, q) =>
    invoke('ai_list_messages', { scope: q.get('scope') || '' })],

  [/^\/ai\/chat$/, 'POST', (_m, b) =>
    invoke('ai_send_message', {
      payload: {
        scope: b.scope,
        message: b.message,
        generate_image: Boolean(b.generate_image),
      },
    })],

  [/^\/ai\/chat(?:\?.*)?$/, 'DELETE', (_m, _b, q) =>
    invoke('ai_clear_messages', { scope: q.get('scope') || '' })],

  // SEP-039: dedicated Horizon v2 routes (must precede generic /{entity} routes)
  [/^\/horizon-v2\/import$/, 'POST', (_m, b) =>
    invoke('import_horizon_v2_zip', { path: b?.path ?? null })],

  [/^\/horizon-v2\/export$/, 'POST', () =>
    invoke('export_horizon_v2_zip')],

  [/^\/horizon-v2\/merge\/([^/?]+)$/, 'POST', (m, b) => {
    const args = {
      entity: m[1],
      sourceIds: b.source_ids,
      resolvedData: b.resolved_data,
    };
    if (b && Object.prototype.hasOwnProperty.call(b, 'reason')) {
      args.reason = b.reason;
    }
    return invoke('hv2_merge_entities', args);
  }],

  [/^\/horizon-v2\/link$/, 'POST', (_m, b) =>
    invoke('hv2_link_entities', {
      parentType: b.parent_type, parentId: b.parent_id,
      childType: b.child_type, childId: b.child_id,
    })],

  [/^\/curation\/operations$/, 'GET', (_m, _b, q) =>
    invoke('project_curation_list_operations', {
      project: q.get('project') ?? '',
      status: q.get('status'),
    })],

  [/^\/curation\/operations\/refresh-report$/, 'POST', (_m, _b, q) =>
    invoke('project_curation_refresh_report', { project: q.get('project') ?? '' })],

  [/^\/curation\/operations\/([^/?]+)\/mark-removal$/, 'POST', (m, _b, q) =>
    invoke('project_curation_mark_removal', {
      project: q.get('project') ?? '',
      opId: decodeURIComponent(m[1]),
    })],

  [/^\/curation\/operations\/([^/?]+)$/, 'DELETE', (m, _b, q) =>
    invoke('project_curation_undo_operation', {
      project: q.get('project') ?? '',
      opId: decodeURIComponent(m[1]),
    })],

  [/^\/horizon-v2\/curation\/operations$/, 'GET', (_m, _b, q) =>
    invoke('hv2_list_curation_operations', { status: q.get('status') })],

  [/^\/horizon-v2\/curation\/operations\/([^/?]+)$/, 'DELETE', (m) =>
    invoke('hv2_undo_curation_operation', { opId: decodeURIComponent(m[1]) })],

  [/^\/horizon-v2\/curation\/relational-options$/, 'GET', (_m, _b, q) =>
    invoke('hv2_relational_options', { target: q.get('target') ?? '' })],

  [/^\/horizon-v2\/([^/?]+)\/by-horizon-id$/, 'GET', (m, _b, q) =>
    invoke('hv2_get_by_horizon_id', { entity: m[1], horizonId: q.get('horizon_id') ?? '' })],

  [/^\/horizon-v2\/([^/?]+)\/(\d+)$/, 'GET', (m) =>
    invoke('hv2_get_entity', { entity: m[1], id: Number(m[2]) })],

  [/^\/horizon-v2\/([^/?]+)\/(\d+)$/, 'PUT', (m, b) => {
    if (b && Object.prototype.hasOwnProperty.call(b, '_curation_reason')) {
      const { _curation_reason: reason, ...payload } = b;
      return invoke('hv2_update_entity', {
        entity: m[1],
        id: Number(m[2]),
        payload,
        reason,
      });
    }
    return invoke('hv2_update_entity', { entity: m[1], id: Number(m[2]), payload: b });
  }],

  [/^\/horizon-v2\/([^/?]+)\/(\d+)$/, 'DELETE', (m) =>
    invoke('hv2_delete_entity', { entity: m[1], id: Number(m[2]) })],

  [/^\/horizon-v2\/([^/?]+)$/, 'POST', (m, b) =>
    invoke('hv2_create_entity', { entity: m[1], payload: b ?? {} })],

  [/^\/horizon-v2\/([^/?]+)$/, 'GET', (m, _b, q) =>
    invoke('hv2_list_entities', {
      entity: m[1],
      limit: q.has('limit') ? Number(q.get('limit')) : null,
      offset: q.has('offset') ? Number(q.get('offset')) : null,
      search: q.get('search'),
      sort: q.get('sort'),
      order: q.get('order'),
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],

  [/^\/([^/?]+)\/(\d+)$/, 'GET', (m) =>
    invoke('get_entity', { entity: m[1], id: Number(m[2]) })],

  [/^\/([^/?]+)\/(\d+)$/, 'PUT', (m, b) =>
    invoke('update_entity', { entity: m[1], id: Number(m[2]), payload: b })],

  [/^\/([^/?]+)\/(\d+)$/, 'DELETE', (m) =>
    invoke('delete_entity', { entity: m[1], id: Number(m[2]) })],

  [/^\/([^/?]+)$/, 'POST', (m, b) =>
    invoke('create_entity', { entity: m[1], payload: b ?? {} })],

  [/^\/([^/?]+)$/, 'GET', (m, _b, q) =>
    invoke('list_entities', {
      entity: m[1],
      limit: q.has('limit') ? Number(q.get('limit')) : null,
      offset: q.has('offset') ? Number(q.get('offset')) : null,
      search: q.get('search'),
      sort: q.get('sort'),
      order: q.get('order'),
      ...(q.has('filters') ? { filters: q.get('filters') } : {}),
    })],
];

// Rust sends { kind, message }; components expect an Error they can show.
function toError(err) {
  if (err && typeof err === 'object' && 'message' in err) {
    const e = new Error(err.message);
    // SEP-034: o kind tipado (not_found, too_large, sync_policy, conflict...)
    // permite a UI decidir a próxima ação sem interpretar a mensagem.
    e.kind = err.kind;
    return e;
  }
  return new Error(typeof err === 'string' ? err : 'Erro inesperado');
}

export async function apiFetch(endpoint, options = {}) {
  const [path, qs = ''] = endpoint.split('?');
  const query = new URLSearchParams(qs);
  const method = (options.method || 'GET').toUpperCase();

  let body;
  if (options.body) {
    try {
      body = JSON.parse(options.body);
    } catch {
      throw new Error('Corpo de requisição inválido');
    }
  }

  for (const [pattern, verb, handler] of ROUTES) {
    const match = path.match(pattern);
    if (match && verb === method) {
      try {
        // A command returning unit arrives as null. DELETE relies on this:
        // the old code parsed the 204 empty body and threw on every success.
        return await handler(match, body, query);
      } catch (err) {
        throw toError(err);
      }
    }
  }

  throw new Error(`Rota não mapeada: ${method} ${path}`);
}

// SEP-034: encapsula o listener de sync://progress mantendo a fronteira única.
export function onSyncProgress(callback) {
  return listen('sync://progress', (event) => {
    callback(event.payload);
  });
}

// SEP-035: encapsula o listener de egressos-import://progress mantendo a fronteira única.
export function onEgressosImportProgress(callback) {
  return listen('egressos-import://progress', (event) => {
    callback(event.payload);
  });
}

// SEP-037: encapsula o listener de egressos-dados-import://progress mantendo a fronteira única.
export function onEgressosDadosImportProgress(callback) {
  return listen('egressos-dados-import://progress', (event) => {
    callback(event.payload);
  });
}

// SEP-039: encapsula o listener de horizon-v2-import://progress mantendo a fronteira única.
export function onHorizonV2ImportProgress(callback) {
  return listen('horizon-v2-import://progress', (event) => {
    callback(event.payload);
  });
}

// SEP-043: encapsula o listener de listagens-cota-import://progress mantendo a fronteira única.
export function onListagensCotaImportProgress(callback) {
  return listen('listagens-cota-import://progress', (event) => {
    callback(event.payload);
  });
}
