import React, { useState, useEffect } from 'react';
import { apiFetch } from '../services/api.js';
import { CrossTabChartCard } from './GlobalAiChatPage.jsx';

export default function GlobalPinnedChartsPage() {
  const [charts, setCharts] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);

  async function loadCharts() {
    setLoading(true);
    setError(null);
    try {
      const list = await apiFetch('/ai/global/charts');
      setCharts(Array.isArray(list) ? list : []);
    } catch (err) {
      setError(err?.message ?? 'Falha ao carregar gráficos fixados.');
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    loadCharts();
  }, []);

  async function handleDelete(id) {
    if (!window.confirm('Deseja remover este gráfico fixado da galeria?')) return;
    try {
      await apiFetch(`/ai/global/charts/${id}`, { method: 'DELETE' });
      setCharts((prev) => prev.filter((c) => c.id !== id));
    } catch (err) {
      setError(err?.message ?? 'Falha ao remover gráfico fixado.');
    }
  }

  return (
    <div className="space-y-5">
      <div className="bg-white border border-slate-200 rounded-xl p-5 shadow-sm flex items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">
            📊 Gráficos Fixados — IA Global
          </h1>
          <p className="text-sm text-slate-500 mt-0.5">
            Galeria persistente dos gráficos cruzados e individuais salvos a partir do Chat Global.
          </p>
        </div>
        <a
          href="/ia-global"
          className="px-4 py-2 bg-sky-600 hover:bg-sky-700 text-white text-xs font-semibold rounded-lg transition-colors"
        >
          💬 Voltar ao Chat Global
        </a>
      </div>

      {error && (
        <div className="p-3 bg-rose-50 border border-rose-200 rounded-xl text-xs text-rose-800">
          {error}
        </div>
      )}

      {loading ? (
        <p className="text-sm text-slate-500">Carregando gráficos fixados…</p>
      ) : charts.length === 0 ? (
        <div className="bg-white border border-dashed border-slate-300 rounded-xl p-10 text-center space-y-2">
          <p className="text-sm font-semibold text-slate-700">
            Nenhum gráfico fixado ainda.
          </p>
          <p className="text-xs text-slate-500">
            Peça um gráfico comparativo no Chat Global e clique em &quot;📌 Fixar Gráfico&quot; para salvá-lo aqui.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {charts.map((record) => (
            <div key={record.id} className="space-y-1.5">
              <CrossTabChartCard
                chart={{
                  ...record.chart,
                  title: record.title,
                  subtitle: record.subtitle,
                  source_scopes: record.source_scopes,
                  image_data_url: record.image_data_url || record.chart?.image_data_url,
                }}
              />
              <div className="flex items-center justify-between px-1 text-[11px] text-slate-400">
                <span>Salvo em {record.created_at || 'agora'}</span>
                <button
                  type="button"
                  onClick={() => handleDelete(record.id)}
                  className="text-rose-600 hover:underline font-medium"
                >
                  Remover gráfico
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
