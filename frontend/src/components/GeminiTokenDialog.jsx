import React, { useState } from 'react';
import { apiFetch } from '../services/api.js';

export const GEMINI_AVAILABLE_MODELS = [
  { id: 'gemini-3.5-flash-lite', label: 'Gemini 3.5 Flash Lite (Ultra-rápido, baixíssima latência e sem fila)' },
  { id: 'gemini-3.1-flash-lite', label: 'Gemini 3.1 Flash Lite (Ultra-rápido, alta disponibilidade)' },
  { id: 'gemini-flash-lite-latest', label: 'Gemini Flash Lite Latest (Versão contínua mais recente)' },
  { id: 'gemini-3.8-flash', label: 'Gemini 3.8 Flash (Recomendado - Mais recente e inteligente)' },
  { id: 'gemini-3.7-flash', label: 'Gemini 3.7 Flash (Equilíbrio de raciocínio e velocidade)' },
  { id: 'gemini-3.1-pro-preview', label: 'Gemini 3.1 Pro Preview (Raciocínio profundo analítico)' },
];

export default function GeminiTokenDialog({
  isOpen = false,
  onClose,
  hasToken = false,
  tokenHint = null,
  model = 'gemini-3.8-flash',
  onTokenChanged,
}) {
  const [tokenInput, setTokenInput] = useState('');
  const [selectedModel, setSelectedModel] = useState(
    model && model !== 'gemini-2.5-flash'
      ? model
      : 'gemini-3.8-flash'
  );
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState(null);
  const [testResult, setTestResult] = useState(null);

  if (!isOpen) return null;

  async function handleSaveToken(e) {
    if (e) e.preventDefault();
    const token = tokenInput.trim();
    if (!token && !hasToken) {
      setMessage({
        type: 'error',
        text: 'Informe a chave de API do Gemini.',
      });
      return;
    }

    setBusy(true);
    setMessage(null);
    setTestResult(null);

    try {
      await apiFetch('/gemini/token', {
        method: 'POST',
        body: JSON.stringify({ token: token || undefined, model: selectedModel }),
      });
      setTokenInput('');
      setMessage({
        type: 'success',
        text: token ? 'Chave do Gemini salva com sucesso.' : 'Modelo preferencial salvo com sucesso.',
      });
      if (typeof onTokenChanged === 'function') {
        onTokenChanged();
      }
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao salvar chave do Gemini.',
        kind: err?.kind,
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleTestToken() {
    setBusy(true);
    setMessage(null);
    setTestResult(null);

    try {
      const res = await apiFetch('/gemini/token/test', {
        method: 'POST',
      });
      setTestResult(res);
      setMessage({
        type: 'success',
        text: 'Conexão testada com sucesso.',
      });
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao testar chave do Gemini.',
        kind: err?.kind,
      });
    } finally {
      setBusy(false);
    }
  }

  async function handleRemoveToken() {
    const confirmed = window.confirm('Deseja realmente remover a chave salva do Google Gemini?');
    if (!confirmed) return;

    setBusy(true);
    setMessage(null);
    setTestResult(null);

    try {
      await apiFetch('/gemini/token', {
        method: 'DELETE',
      });
      setMessage({
        type: 'success',
        text: 'Chave removida com sucesso.',
      });
      if (typeof onTokenChanged === 'function') {
        onTokenChanged();
      }
    } catch (err) {
      setMessage({
        type: 'error',
        text: err?.message ?? 'Falha ao remover chave.',
        kind: err?.kind,
      });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Configuração de chave Google Gemini"
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 backdrop-blur-sm p-4"
    >
      <div className="bg-white rounded-xl shadow-xl border border-slate-200 w-full max-w-lg overflow-hidden">
        <div className="flex items-center justify-between px-6 py-4 border-b border-slate-200">
          <div className="flex items-center gap-2">
            <span className="text-xl">✨</span>
            <h2 className="text-lg font-semibold text-slate-800">
              Chave de API Google Gemini
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 rounded-lg p-1 transition-colors"
            aria-label="Fechar"
          >
            ✕
          </button>
        </div>

        <div className="p-6 space-y-4">
          <p className="text-xs text-slate-500">
            Necessário para que o Assistente de IA responda perguntas analíticas e gere gráficos nas 5 abas.
            Obtenha sua chave gratuita em{' '}
            <a
              href="https://aistudio.google.com/app/apikey"
              target="_blank"
              rel="noreferrer"
              className="text-blue-600 underline font-medium"
            >
              Google AI Studio
            </a>
            . A chave é salva localmente com permissão restrita (0600) e nunca é enviada a terceiros.
          </p>

          {hasToken && (
            <div className="p-3 bg-slate-50 border border-slate-200 rounded-lg flex items-center justify-between">
              <div>
                <span className="text-xs font-medium text-slate-700 block">
                  Chave configurada
                </span>
                <span className="text-xs font-mono text-slate-500">
                  Terminação: …{tokenHint ?? '****'}
                </span>
                <span className="text-[11px] text-slate-400 block mt-0.5">
                  Modelo ativo: <span className="font-mono text-slate-600">{model || selectedModel}</span>
                </span>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={handleTestToken}
                  disabled={busy}
                  className="px-3 py-1.5 bg-blue-50 hover:bg-blue-100 text-blue-700 text-xs font-medium rounded-lg transition-colors border border-blue-200 disabled:opacity-50"
                >
                  {busy ? 'Testando…' : 'Testar conexão'}
                </button>
                <button
                  type="button"
                  onClick={handleRemoveToken}
                  disabled={busy}
                  className="px-3 py-1.5 bg-rose-50 hover:bg-rose-100 text-rose-700 text-xs font-medium rounded-lg transition-colors border border-rose-200 disabled:opacity-50"
                >
                  Remover chave
                </button>
              </div>
            </div>
          )}

          {testResult && (
            <div className="p-3 bg-emerald-50 border border-emerald-200 rounded-lg text-xs text-emerald-800 space-y-1">
              <p className="font-semibold">{testResult.message}</p>
              <p>
                Modelo verificado: <span className="font-mono font-medium">{testResult.model}</span>
              </p>
            </div>
          )}

          {message && (
            <div
              className={`p-3 rounded-lg text-xs flex items-start justify-between ${
                message.type === 'success'
                  ? 'bg-emerald-50 text-emerald-800 border border-emerald-200'
                  : 'bg-rose-50 text-rose-800 border border-rose-200'
              }`}
            >
              <span>{message.text}</span>
              {message.kind && (
                <span className="ml-2 px-1.5 py-0.5 bg-rose-200 text-rose-900 rounded font-mono text-[10px]">
                  {message.kind}
                </span>
              )}
            </div>
          )}

          <form onSubmit={handleSaveToken} className="space-y-3 pt-2">
            <div>
              <label
                htmlFor="gemini-token-input"
                className="block text-xs font-medium text-slate-700 mb-1"
              >
                {hasToken ? 'Substituir chave de API' : 'Nova chave de API do Gemini'}
              </label>
              <input
                id="gemini-token-input"
                name="token"
                type="password"
                aria-label="Chave de API do Gemini"
                placeholder="AIzaSy..."
                value={tokenInput}
                onChange={(e) => setTokenInput(e.target.value)}
                disabled={busy}
                autoComplete="off"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono focus:outline-none focus:ring-2 focus:ring-blue-500 disabled:bg-slate-50"
              />
            </div>

            <div>
              <label
                htmlFor="gemini-model-select"
                className="block text-xs font-medium text-slate-700 mb-1"
              >
                Modelo de IA preferencial
              </label>
              <select
                id="gemini-model-select"
                value={selectedModel}
                onChange={(e) => setSelectedModel(e.target.value)}
                disabled={busy}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-xs bg-white text-slate-700 focus:outline-none focus:ring-2 focus:ring-blue-500 disabled:bg-slate-50"
              >
                {GEMINI_AVAILABLE_MODELS.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex justify-end gap-2 pt-2">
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
                disabled={busy || (!tokenInput.trim() && !hasToken)}
                className="px-4 py-2 bg-blue-600 hover:bg-blue-700 disabled:bg-slate-300 text-white font-medium text-sm rounded-lg transition-colors shadow-sm"
              >
                {busy ? 'Salvando…' : hasToken && !tokenInput.trim() ? 'Salvar modelo' : 'Salvar chave'}
              </button>
            </div>
          </form>
        </div>
      </div>
    </div>
  );
}
