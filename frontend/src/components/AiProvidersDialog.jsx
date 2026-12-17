import React, { useState, useEffect } from 'react';
import { apiFetch } from '../services/api.js';

export default function AiProvidersDialog({
  isOpen = false,
  onClose,
  onProvidersChanged,
  initialProviderId = null,
}) {
  const [state, setState] = useState(null);
  const [selectedId, setSelectedId] = useState(initialProviderId || 'gemini');
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [modelInput, setModelInput] = useState('');
  const [baseUrlInput, setBaseUrlInput] = useState('');
  const [customLabelInput, setCustomLabelInput] = useState('');
  const [setActiveOnSave, setSetActiveOnSave] = useState(true);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState(null);
  const [testResult, setTestResult] = useState(null);

  async function loadProviders(preferredId = null) {
    try {
      const data = await apiFetch('/ai/providers');
      setState(data);
      const targetId =
        preferredId ||
        initialProviderId ||
        data?.active_provider ||
        'gemini';
      selectProviderFromState(data, targetId);
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao carregar provedores de IA.',
      });
    }
  }

  function selectProviderFromState(data, providerId) {
    setSelectedId(providerId);
    const p = data?.providers?.find((item) => item.id === providerId);
    setApiKeyInput('');
    setModelInput(p?.model ?? '');
    setBaseUrlInput(p?.base_url ?? '');
    setCustomLabelInput(p?.custom_label ?? '');
    setMessage(null);
    setTestResult(null);
  }

  useEffect(() => {
    if (isOpen) {
      loadProviders(initialProviderId);
    }
  }, [isOpen, initialProviderId]);

  if (!isOpen) return null;

  const providers = state?.providers ?? [];
  const current = providers.find((p) => p.id === selectedId) || providers[0] || null;

  async function handleSave(e) {
    if (e) e.preventDefault();
    if (!current) return;

    const key = apiKeyInput.trim();
    if (current.requires_api_key && !key && !current.configured) {
      setMessage({
        type: 'error',
        text: `Informe a chave de API para ${current.name}.`,
      });
      return;
    }

    setBusy(true);
    setMessage(null);
    setTestResult(null);
    try {
      const updated = await apiFetch('/ai/providers/save', {
        method: 'POST',
        body: JSON.stringify({
          provider_id: current.id,
          api_key: key || undefined,
          model: modelInput.trim() || undefined,
          base_url: baseUrlInput.trim() || undefined,
          custom_label: customLabelInput.trim() || undefined,
          set_active: setActiveOnSave,
        }),
      });
      setState(updated);
      setApiKeyInput('');
      setMessage({
        type: 'success',
        text: `${current.name} salvo com sucesso.`,
      });
      if (typeof onProvidersChanged === 'function') {
        onProvidersChanged(updated);
      }
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao salvar provedor de IA.',
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleSetActive() {
    if (!current) return;
    setBusy(true);
    setMessage(null);
    try {
      const updated = await apiFetch('/ai/providers/active', {
        method: 'POST',
        body: JSON.stringify({
          provider_id: current.id,
          model: modelInput.trim() || undefined,
        }),
      });
      setState(updated);
      setMessage({
        type: 'success',
        text: `${current.name} definido como provedor ativo global.`,
      });
      if (typeof onProvidersChanged === 'function') {
        onProvidersChanged(updated);
      }
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao ativar provedor.',
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleTest() {
    if (!current) return;
    setBusy(true);
    setMessage(null);
    setTestResult(null);
    try {
      const res = await apiFetch('/ai/providers/test', {
        method: 'POST',
        body: JSON.stringify({
          provider_id: current.id,
          api_key: apiKeyInput.trim() || undefined,
          model: modelInput.trim() || undefined,
          base_url: baseUrlInput.trim() || undefined,
        }),
      });
      setTestResult(res);
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao testar conexão com o provedor.',
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleRemove() {
    if (!current) return;
    if (!window.confirm(`Deseja remover a configuração de ${current.name}?`)) return;
    setBusy(true);
    setMessage(null);
    setTestResult(null);
    try {
      const updated = await apiFetch(`/ai/providers/${current.id}`, {
        method: 'DELETE',
      });
      setState(updated);
      setApiKeyInput('');
      setMessage({
        type: 'success',
        text: `Configuração de ${current.name} removida.`,
      });
      if (typeof onProvidersChanged === 'function') {
        onProvidersChanged(updated);
      }
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao remover provedor.',
      });
    } finally {
      setBusy(false);
    }
  }

  const isActive = state?.active_provider === current?.id;
  const showBaseUrl = current && (current.is_local || current.id === 'custom');

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Configurar Provedores de IA"
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 backdrop-blur-sm p-4"
    >
      <div className="bg-white rounded-xl shadow-xl border border-slate-200 w-full max-w-4xl max-h-[90vh] flex flex-col overflow-hidden">
        <div className="flex items-center justify-between px-6 py-4 border-b border-slate-200">
          <div className="flex items-center gap-2">
            <span className="text-xl">🤖</span>
            <div>
              <h2 className="text-lg font-semibold text-slate-800">
                Configurar Provedores de IA
              </h2>
              <p className="text-xs text-slate-500">
                Seleção global aplicada às 5 abas de dados e à 6ª aba IA Global
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 rounded-lg p-1"
            aria-label="Fechar"
          >
            ✕
          </button>
        </div>

        <div className="flex-1 overflow-hidden grid grid-cols-1 md:grid-cols-12">
          <aside className="md:col-span-4 border-r border-slate-200 bg-slate-50 overflow-y-auto p-3 space-y-1">
            {providers.map((p) => {
              const selected = current?.id === p.id;
              const active = state?.active_provider === p.id;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => selectProviderFromState(state, p.id)}
                  data-testid={`provider-item-${p.id}`}
                  className={`w-full text-left px-3 py-2 rounded-lg text-xs transition-colors flex items-center justify-between gap-2 ${
                    selected
                      ? 'bg-blue-600 text-white font-semibold shadow-sm'
                      : 'text-slate-700 hover:bg-slate-200/70'
                  }`}
                >
                  <span className="truncate">{p.name}</span>
                  <span className="flex items-center gap-1 shrink-0">
                    {active && (
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                          selected
                            ? 'bg-white/20 text-white'
                            : 'bg-emerald-100 text-emerald-800'
                        }`}
                      >
                        Ativo
                      </span>
                    )}
                    {!active && p.configured && (
                      <span
                        className={`w-2 h-2 rounded-full ${
                          selected ? 'bg-emerald-300' : 'bg-emerald-500'
                        }`}
                        title="Configurado"
                      />
                    )}
                  </span>
                </button>
              );
            })}
          </aside>

          <div className="md:col-span-8 p-6 overflow-y-auto space-y-4">
            {current && (
              <>
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <h3 className="text-base font-bold text-slate-900">
                      {current.name}
                    </h3>
                    <p className="text-xs text-slate-500 mt-0.5">
                      {current.is_local
                        ? 'Provedor local (funciona offline na sua máquina, chave opcional).'
                        : current.id === 'custom'
                        ? 'Conecte qualquer serviço compatível com o padrão OpenAI (/chat/completions).'
                        : 'Credencial salva localmente com permissão restrita (0600).'}
                      {current.docs_url && (
                        <>
                          {' '}
                          <a
                            href={current.docs_url}
                            target="_blank"
                            rel="noreferrer"
                            className="text-blue-600 underline"
                          >
                            Obter chave / docs
                          </a>
                        </>
                      )}
                    </p>
                  </div>
                  {current.configured && !isActive && (
                    <button
                      type="button"
                      onClick={handleSetActive}
                      disabled={busy}
                      className="px-3 py-1.5 bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-medium rounded-lg shrink-0"
                    >
                      Definir como Ativo
                    </button>
                  )}
                </div>

                {current.configured && (
                  <div className="p-3 bg-slate-50 border border-slate-200 rounded-lg flex items-center justify-between gap-3">
                    <div className="text-xs">
                      <span className="font-semibold text-slate-700 block">
                        {isActive ? 'Provedor Ativo Global' : 'Provedor Configurado'}
                      </span>
                      {current.token_hint && (
                        <span className="font-mono text-slate-500 block">
                          Terminação: ••••{current.token_hint}
                        </span>
                      )}
                      <span className="text-[11px] text-slate-500">
                        Modelo: <span className="font-mono">{current.model}</span>
                      </span>
                    </div>
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={handleTest}
                        disabled={busy}
                        className="px-3 py-1.5 bg-blue-50 hover:bg-blue-100 text-blue-700 border border-blue-200 rounded-lg text-xs font-medium"
                      >
                        {busy ? 'Testando…' : 'Testar Conexão'}
                      </button>
                      <button
                        type="button"
                        onClick={handleRemove}
                        disabled={busy}
                        className="px-3 py-1.5 bg-rose-50 hover:bg-rose-100 text-rose-700 border border-rose-200 rounded-lg text-xs font-medium"
                      >
                        Remover
                      </button>
                    </div>
                  </div>
                )}

                {testResult && (
                  <div className="p-3 bg-emerald-50 border border-emerald-200 rounded-lg text-xs text-emerald-800">
                    <p className="font-semibold">{testResult.message}</p>
                    <p className="font-mono mt-0.5">Modelo: {testResult.model}</p>
                  </div>
                )}

                {message && (
                  <div
                    className={`p-3 rounded-lg text-xs border ${
                      message.type === 'success'
                        ? 'bg-emerald-50 text-emerald-800 border-emerald-200'
                        : 'bg-rose-50 text-rose-800 border-rose-200'
                    }`}
                  >
                    {message.text}
                  </div>
                )}

                <form onSubmit={handleSave} className="space-y-3">
                  {current.id === 'custom' && (
                    <div>
                      <label
                        htmlFor="ai-custom-label"
                        className="block text-xs font-medium text-slate-700 mb-1"
                      >
                        Nome de exibição (opcional)
                      </label>
                      <input
                        id="ai-custom-label"
                        type="text"
                        placeholder="Ex.: Servidor IA Local / Together / Fireworks"
                        value={customLabelInput}
                        onChange={(e) => setCustomLabelInput(e.target.value)}
                        disabled={busy}
                        className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
                      />
                    </div>
                  )}

                  {showBaseUrl && (
                    <div>
                      <label
                        htmlFor="ai-base-url"
                        className="block text-xs font-medium text-slate-700 mb-1"
                      >
                        URL Base do Serviço
                      </label>
                      <input
                        id="ai-base-url"
                        type="text"
                        placeholder="http://localhost:11434/v1"
                        value={baseUrlInput}
                        onChange={(e) => setBaseUrlInput(e.target.value)}
                        disabled={busy}
                        className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                      />
                    </div>
                  )}

                  <div>
                    <label
                      htmlFor="ai-api-key"
                      className="block text-xs font-medium text-slate-700 mb-1"
                    >
                      {current.requires_api_key
                        ? current.configured
                          ? 'Substituir chave de API'
                          : 'Chave de API'
                        : 'Chave de API (opcional)'}
                    </label>
                    <input
                      id="ai-api-key"
                      type="password"
                      placeholder={current.requires_api_key ? 'Cole sua chave de API...' : 'Opcional para servidores locais'}
                      value={apiKeyInput}
                      onChange={(e) => setApiKeyInput(e.target.value)}
                      disabled={busy}
                      autoComplete="off"
                      className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                    />
                  </div>

                  <div>
                    <label
                      htmlFor="ai-model-input"
                      className="block text-xs font-medium text-slate-700 mb-1"
                    >
                      Modelo
                    </label>
                    <input
                      id="ai-model-input"
                      type="text"
                      list={`models-${current.id}`}
                      placeholder="Ex.: gpt-4o-mini, claude-3-5-sonnet-latest, llama3.2"
                      value={modelInput}
                      onChange={(e) => setModelInput(e.target.value)}
                      disabled={busy}
                      className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                    />
                    {current.default_models?.length > 0 && (
                      <datalist id={`models-${current.id}`}>
                        {current.default_models.map((m) => (
                          <option key={m} value={m} />
                        ))}
                      </datalist>
                    )}
                    {current.default_models?.length > 0 && (
                      <div className="flex flex-wrap gap-1.5 mt-2">
                        {current.default_models.map((m) => (
                          <button
                            key={m}
                            type="button"
                            onClick={() => setModelInput(m)}
                            className={`px-2 py-0.5 rounded text-[11px] font-mono border ${
                              modelInput === m
                                ? 'bg-blue-50 border-blue-400 text-blue-700 font-semibold'
                                : 'bg-slate-50 border-slate-200 text-slate-600 hover:bg-slate-100'
                            }`}
                          >
                            {m}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>

                  <label className="flex items-center gap-2 text-xs text-slate-700 pt-1">
                    <input
                      type="checkbox"
                      checked={setActiveOnSave}
                      onChange={(e) => setSetActiveOnSave(e.target.checked)}
                    />
                    Definir como provedor ativo global ao salvar
                  </label>

                  <div className="flex items-center justify-end gap-2 pt-3 border-t border-slate-100">
                    {!current.configured && (
                      <button
                        type="button"
                        onClick={handleTest}
                        disabled={busy}
                        className="px-3 py-2 bg-slate-100 hover:bg-slate-200 text-slate-700 text-xs font-medium rounded-lg"
                      >
                        Testar Conexão
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={onClose}
                      disabled={busy}
                      className="px-4 py-2 text-sm text-slate-600 hover:text-slate-800 font-medium rounded-lg"
                    >
                      Fechar
                    </button>
                    <button
                      type="submit"
                      disabled={busy}
                      className="px-4 py-2 bg-blue-600 hover:bg-blue-700 disabled:bg-slate-300 text-white text-sm font-medium rounded-lg shadow-sm"
                    >
                      {busy ? 'Salvando…' : 'Salvar Provedor'}
                    </button>
                  </div>
                </form>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
