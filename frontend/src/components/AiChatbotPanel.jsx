import React, { useState, useEffect, useRef } from 'react';
import { apiFetch } from '../services/api.js';
import GeminiTokenDialog from './GeminiTokenDialog.jsx';

const SCOPE_SUGGESTIONS = {
  'horizon-v2': [
    'Quais são os 5 campi com mais projetos ativos?',
    'Qual é a distribuição de bolsas por modalidade?',
    'Quais são os grupos de pesquisa com mais produções cadastradas?',
  ],
  'horizon': [
    'Quais são os campi com mais iniciativas e gere um gráfico?',
    'Qual o total de artigos e produções registradas?',
    'Quais são as principais áreas de conhecimento?',
  ],
  'src': [
    'Quais são os principais tipos e naturezas das ações de extensão?',
    'Mostre o ranking de ações cadastradas por campus.',
    'Qual o total consolidado de ações e participações?',
  ],
  'egressos': [
    'Quantos arquivos e registros de egressos foram importados?',
    'Qual é a distribuição de egressos por arquivo ou curso?',
  ],
  'egressos-dados': [
    'Quais tabelas de egressos estão disponíveis no catálogo?',
    'Mostre um resumo das tabelas públicas e contagem de linhas.',
  ],
};

export default function AiChatbotPanel({
  scope = 'horizon-v2',
  title = '🤖 Assistente IA Gemini',
  compact = false,
  onCustomChartAdded = () => {},
}) {
  const [messages, setMessages] = useState([]);
  const [inputMessage, setInputMessage] = useState('');
  const [tokenStatus, setTokenStatus] = useState({ has_token: false, token_hint: null, model: 'gemini-3.8-flash' });
  const [isTokenDialogOpen, setIsTokenDialogOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(null);
  const [pinnedSuccess, setPinnedSuccess] = useState({});

  const messagesEndRef = useRef(null);

  useEffect(() => {
    loadTokenStatus();
    loadMessages();
  }, [scope]);

  useEffect(() => {
    if (typeof messagesEndRef.current?.scrollIntoView === 'function') {
      messagesEndRef.current.scrollIntoView({ behavior: 'smooth' });
    }
  }, [messages, loading]);

  async function loadTokenStatus() {
    try {
      const res = await apiFetch('/gemini/token');
      if (res) setTokenStatus(res);
    } catch {
      // Ignora erro inicial
    }
  }

  async function loadMessages() {
    try {
      const res = await apiFetch(`/ai/chat?scope=${scope}`);
      if (Array.isArray(res)) {
        setMessages(res);
      }
    } catch (err) {
      console.error('Erro ao carregar mensagens:', err);
    }
  }

  async function handleSendMessage(textToSend) {
    const text = (textToSend || inputMessage).trim();
    if (!text || loading) return;

    if (!tokenStatus.has_token) {
      setIsTokenDialogOpen(true);
      return;
    }

    setLoading(true);
    setError(null);
    setInputMessage('');

    try {
      const res = await apiFetch('/ai/chat', {
        method: 'POST',
        body: JSON.stringify({
          scope,
          message: text,
          generate_image: true,
        }),
      });

      if (Array.isArray(res)) {
        setMessages(res);
      }
    } catch (err) {
      setError(err?.message || 'Falha ao consultar o Gemini.');
    } finally {
      setLoading(false);
    }
  }

  async function handleClearChat() {
    const confirmed = window.confirm('Deseja realmente limpar toda a conversa desta aba?');
    if (!confirmed) return;

    try {
      await apiFetch(`/ai/chat?scope=${scope}`, { method: 'DELETE' });
      setMessages([]);
    } catch (err) {
      setError(err?.message || 'Falha ao limpar histórico.');
    }
  }

  async function handlePinChart(chart, chartIndex) {
    try {
      await apiFetch('/custom-charts', {
        method: 'POST',
        body: JSON.stringify({
          scope,
          entity: chart.entity,
          title: chart.title,
          group_by: chart.group_by,
          metric: chart.metric || 'count',
          metric_field: chart.metric_field || null,
          kind: chart.kind || 'bar',
          filter_logic: chart.filter_spec?.logic || 'and',
          filters: chart.filter_spec?.rules || [],
        }),
      });

      setPinnedSuccess((prev) => ({ ...prev, [chartIndex]: true }));
      if (typeof onCustomChartAdded === 'function') {
        onCustomChartAdded();
      }
      setTimeout(() => {
        setPinnedSuccess((prev) => ({ ...prev, [chartIndex]: false }));
      }, 4000);
    } catch (err) {
      alert('Falha ao fixar gráfico no Dashboard: ' + (err?.message || err));
    }
  }

  function triggerDownloadBlob(blob, filename) {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    setTimeout(() => {
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
    }, 1000);
  }

  function downloadCanvasAsPng(canvas, filename) {
    if (typeof canvas.toBlob === 'function') {
      canvas.toBlob((blob) => {
        if (blob) {
          triggerDownloadBlob(blob, filename);
        }
      }, 'image/png');
    } else {
      const dataUrl = canvas.toDataURL('image/png');
      const a = document.createElement('a');
      a.href = dataUrl;
      a.download = filename;
      document.body.appendChild(a);
      a.click();
      setTimeout(() => document.body.removeChild(a), 1000);
    }
  }

  function handleDownloadPng(chart) {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    const width = 800;
    const items = chart.items || [];
    const height = Math.max(340 + items.length * 40, 480);
    canvas.width = width * 2;
    canvas.height = height * 2;
    ctx.scale(2, 2);

    // Fundo
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, width, height);

    // Header card
    ctx.fillStyle = '#f8fafc';
    ctx.fillRect(0, 0, width, 80);

    ctx.fillStyle = '#0f172a';
    ctx.font = 'bold 20px sans-serif';
    ctx.fillText(chart.title || 'Gráfico Analítico', 40, 42);

    ctx.fillStyle = '#64748b';
    ctx.font = '13px sans-serif';
    ctx.fillText(chart.subtitle || 'ResearchHub Analytics - IFES Serra', 40, 64);

    // Barras
    const maxVal = Math.max(...items.map((i) => i.count || 0), 1);
    const colors = ['#2563eb', '#3b82f6', '#60a5fa', '#0ea5e9', '#06b6d4', '#10b981', '#8b5cf6'];

    items.slice(0, 10).forEach((item, idx) => {
      const y = 110 + idx * 42;
      ctx.fillStyle = '#334155';
      ctx.font = '500 13px sans-serif';
      const label = item.label.length > 26 ? item.label.slice(0, 24) + '…' : item.label;
      ctx.fillText(label, 40, y + 16);

      const barWidth = Math.max(((item.count || 0) / maxVal) * 360, 12);
      ctx.fillStyle = colors[idx % colors.length];
      ctx.beginPath();
      if (typeof ctx.roundRect === 'function') {
        ctx.roundRect(240, y, barWidth, 22, 4);
      } else {
        ctx.rect(240, y, barWidth, 22);
      }
      ctx.fill();

      ctx.fillStyle = '#0f172a';
      ctx.font = 'bold 12px sans-serif';
      const valText = item.formatted_value || `${item.count} (${(item.percentage || 0).toFixed(1)}%)`;
      ctx.fillText(valText, 250 + barWidth, y + 16);
    });

    // Rodapé
    ctx.strokeStyle = '#f1f5f9';
    ctx.beginPath();
    ctx.moveTo(40, height - 50);
    ctx.lineTo(width - 40, height - 50);
    ctx.stroke();

    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px sans-serif';
    ctx.fillText('Portal do Professor IFES Serra • Gerado por Gemini IA', 40, height - 26);

    const filename = `${(chart.title || 'grafico').toLowerCase().replace(/[^a-z0-9]/g, '_')}.png`;
    downloadCanvasAsPng(canvas, filename);
  }

  function handleDownloadTablePng(headers, rows, title = 'Tabela de Dados') {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    const width = 840;
    const rowHeight = 36;
    const headerHeight = 90;
    const height = Math.max(headerHeight + (rows.length + 1) * rowHeight + 60, 320);

    canvas.width = width * 2;
    canvas.height = height * 2;
    ctx.scale(2, 2);

    // Fundo
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, width, height);

    // Header do card
    ctx.fillStyle = '#f8fafc';
    ctx.fillRect(0, 0, width, 70);

    ctx.fillStyle = '#0f172a';
    ctx.font = 'bold 18px sans-serif';
    ctx.fillText(title, 36, 38);

    ctx.fillStyle = '#64748b';
    ctx.font = '12px sans-serif';
    ctx.fillText('ResearchHub Analytics - Tabela de Dados', 36, 56);

    // Cabeçalho da tabela
    const startY = 85;
    const colCount = Math.max(headers.length, 1);
    const colWidth = (width - 72) / colCount;

    ctx.fillStyle = '#f1f5f9';
    ctx.fillRect(36, startY, width - 72, 34);

    ctx.fillStyle = '#1e293b';
    ctx.font = 'bold 12px sans-serif';
    headers.forEach((h, i) => {
      ctx.fillText(h, 46 + i * colWidth, startY + 22);
    });

    // Linhas de dados
    ctx.font = '12px sans-serif';
    rows.forEach((row, rIdx) => {
      const y = startY + 34 + rIdx * rowHeight;
      ctx.fillStyle = rIdx % 2 === 0 ? '#ffffff' : '#f8fafc';
      ctx.fillRect(36, y, width - 72, rowHeight);

      ctx.strokeStyle = '#e2e8f0';
      ctx.strokeRect(36, y, width - 72, rowHeight);

      ctx.fillStyle = '#334155';
      row.forEach((cell, cIdx) => {
        const text = cell.length > 28 ? cell.slice(0, 26) + '…' : cell;
        ctx.fillText(text, 46 + cIdx * colWidth, y + 22);
      });
    });

    // Rodapé
    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px sans-serif';
    ctx.fillText('Portal do Professor IFES Serra • Gerado por Gemini IA', 36, height - 20);

    const filename = `${title.toLowerCase().replace(/[^a-z0-9]/g, '_')}.png`;
    downloadCanvasAsPng(canvas, filename);
  }

  function parseMarkdownBlocks(text) {
    if (!text) return [];
    const lines = text.split('\n');
    const blocks = [];
    let currentTable = null;

    for (let i = 0; i < lines.length; i++) {
      const rawLine = lines[i];
      const trimmed = rawLine.trim();

      if (trimmed.startsWith('|') && trimmed.endsWith('|') && trimmed.split('|').length > 2) {
        const cells = trimmed
          .split('|')
          .slice(1, -1)
          .map((c) => c.trim());

        const isSeparator = cells.every((c) => /^[-:\s]+$/.test(c));
        if (isSeparator) {
          continue;
        }

        if (!currentTable) {
          currentTable = { type: 'table', headers: cells, rows: [] };
        } else {
          currentTable.rows.push(cells);
        }
      } else {
        if (currentTable) {
          blocks.push(currentTable);
          currentTable = null;
        }
        if (trimmed) {
          blocks.push({ type: 'line', text: trimmed });
        }
      }
    }

    if (currentTable) {
      blocks.push(currentTable);
    }

    return blocks;
  }

  function renderMarkdownText(text) {
    if (!text) return null;
    const blocks = parseMarkdownBlocks(text);

    return (
      <div className="space-y-2 text-sm text-slate-800 leading-relaxed break-words">
        {blocks.map((block, idx) => {
          if (block.type === 'table') {
            return (
              <div key={idx} className="my-3 overflow-x-auto rounded-lg border border-slate-200 shadow-sm bg-white">
                <div className="flex items-center justify-between px-3 py-2 bg-slate-50 border-b border-slate-200">
                  <span className="text-xs font-semibold text-slate-700 flex items-center gap-1.5">
                    <span>📊</span>
                    <span>Tabela de Informações</span>
                  </span>
                  <button
                    type="button"
                    onClick={() => handleDownloadTablePng(block.headers, block.rows, 'Tabela_Analitica')}
                    className="px-2.5 py-1 text-xs font-medium text-slate-700 bg-white hover:bg-slate-100 border border-slate-300 rounded-md transition-colors flex items-center gap-1 shadow-xs"
                  >
                    <span>🖼️</span>
                    <span>Baixar Tabela (PNG)</span>
                  </button>
                </div>
                <table className="w-full text-xs text-left">
                  <thead className="bg-slate-100/75 text-slate-800 font-semibold border-b border-slate-200">
                    <tr>
                      {block.headers.map((h, hIdx) => (
                        <th key={hIdx} className="px-3 py-2">{h}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {block.rows.map((row, rIdx) => (
                      <tr key={rIdx} className={rIdx % 2 === 0 ? 'bg-white' : 'bg-slate-50/60'}>
                        {row.map((cell, cIdx) => (
                          <td key={cIdx} className="px-3 py-2 text-slate-700 font-medium">
                            {cell}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          }

          const line = block.text;
          if (line.startsWith('### ')) {
            return (
              <h4 key={idx} className="font-bold text-slate-900 mt-2 text-sm">
                {line.slice(4)}
              </h4>
            );
          }
          if (line.startsWith('## ')) {
            return (
              <h3 key={idx} className="font-bold text-slate-900 mt-3 text-base">
                {line.slice(3)}
              </h3>
            );
          }
          if (line.startsWith('- ') || line.startsWith('* ')) {
            return (
              <div key={idx} className="flex items-start gap-1.5 ml-2">
                <span className="text-blue-500 font-bold">•</span>
                <span>{line.slice(2)}</span>
              </div>
            );
          }
          return <p key={idx}>{line}</p>;
        })}
      </div>
    );
  }

  const suggestions = SCOPE_SUGGESTIONS[scope] || [];

  return (
    <div className={`bg-white rounded-xl shadow-sm border border-slate-200 flex flex-col ${compact ? 'h-[540px]' : 'h-[720px]'}`}>
      {/* Top Header */}
      <div className="flex items-center justify-between px-5 py-3.5 border-b border-slate-200 bg-slate-50/75 rounded-t-xl">
        <div className="flex items-center gap-2.5">
          <span className="text-xl">🤖</span>
          <div>
            <h3 className="text-sm font-semibold text-slate-800 flex items-center gap-2">
              {title}
              <span className="text-[10px] px-2 py-0.5 rounded-full bg-blue-100 text-blue-700 font-mono font-medium">
                {scope}
              </span>
            </h3>
            {tokenStatus.has_token ? (
              <p className="text-[11px] text-slate-500 font-mono">
                Gemini ativo: …{tokenStatus.token_hint || '****'} ({tokenStatus.model})
              </p>
            ) : (
              <p className="text-[11px] text-amber-600 font-medium">
                Chave Gemini não configurada
              </p>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setIsTokenDialogOpen(true)}
            className="px-2.5 py-1 text-xs font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-200/70 rounded-lg border border-slate-300 transition-colors flex items-center gap-1.5"
          >
            <span>🔑</span>
            <span>Chave Gemini</span>
          </button>
          {messages.length > 0 && (
            <button
              type="button"
              onClick={handleClearChat}
              className="px-2.5 py-1 text-xs font-medium text-rose-600 hover:text-rose-800 hover:bg-rose-50 rounded-lg border border-rose-200 transition-colors"
            >
              🗑️ Limpar Conversa
            </button>
          )}
        </div>
      </div>

      {/* Banner se o token estiver ausente */}
      {!tokenStatus.has_token && (
        <div className="p-3 bg-amber-50 border-b border-amber-200 flex items-center justify-between text-xs text-amber-800">
          <div className="flex items-center gap-2">
            <span>⚠️</span>
            <span>Configure sua chave gratuita do Google Gemini para habilitar respostas inteligentes.</span>
          </div>
          <button
            type="button"
            onClick={() => setIsTokenDialogOpen(true)}
            className="px-2.5 py-1 bg-amber-600 text-white rounded font-medium hover:bg-amber-700"
          >
            Configurar agora
          </button>
        </div>
      )}

      {/* Messages Scroll Area */}
      <div className="flex-1 p-5 overflow-y-auto space-y-4">
        {messages.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-center p-6 text-slate-500 space-y-3">
            <span className="text-4xl">✨</span>
            <p className="text-sm font-medium text-slate-700">
              Pergunte ao Assistente de IA sobre qualquer indicador ou entidade desta aba.
            </p>
            <p className="text-xs max-w-md text-slate-400">
              O modelo analisa os dados locais carregados e responde com números fiéis, gráficos sob demanda e exportação de imagens em PNG.
            </p>

            {suggestions.length > 0 && (
              <div className="pt-3 w-full max-w-lg space-y-2 text-left">
                <span className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider block">
                  Sugestões rápidas:
                </span>
                <div className="flex flex-col gap-1.5">
                  {suggestions.map((sug, i) => (
                    <button
                      key={i}
                      type="button"
                      onClick={() => handleSendMessage(sug)}
                      className="text-xs text-left px-3 py-2 bg-slate-50 hover:bg-blue-50 hover:text-blue-700 hover:border-blue-300 border border-slate-200 rounded-lg transition-colors"
                    >
                      💡 {sug}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : (
          messages.map((msg, index) => {
            const isUser = msg.role === 'user';
            return (
              <div
                key={msg.id || index}
                className={`flex gap-3 ${isUser ? 'justify-end' : 'justify-start'}`}
              >
                {!isUser && (
                  <div className="w-8 h-8 rounded-full bg-gradient-to-tr from-blue-600 to-indigo-600 text-white flex items-center justify-center flex-shrink-0 text-sm shadow-sm">
                    ✨
                  </div>
                )}

                <div
                  className={`max-w-[85%] rounded-2xl px-4 py-3 shadow-sm ${
                    isUser
                      ? 'bg-blue-600 text-white rounded-br-none'
                      : 'bg-slate-50 border border-slate-200 rounded-bl-none text-slate-800'
                  }`}
                >
                  {isUser ? (
                    <p className="text-sm leading-relaxed">{msg.content}</p>
                  ) : (
                    <div className="space-y-3">
                      {renderMarkdownText(msg.content)}

                      {/* Gráficos gerados */}
                      {msg.charts && msg.charts.length > 0 && (
                        <div className="mt-3 pt-3 border-t border-slate-200 space-y-4">
                          {msg.charts.map((chart, cIdx) => (
                            <div
                              key={cIdx}
                              className="bg-white border border-slate-200 rounded-xl p-4 shadow-sm space-y-3"
                            >
                              <div className="flex items-start justify-between">
                                <div>
                                  <h4 className="text-sm font-bold text-slate-900">{chart.title}</h4>
                                  {chart.subtitle && (
                                    <p className="text-xs text-slate-500">{chart.subtitle}</p>
                                  )}
                                </div>
                                <span className="text-[10px] font-mono uppercase bg-slate-100 text-slate-600 px-2 py-0.5 rounded">
                                  {chart.kind} • {chart.metric}
                                </span>
                              </div>

                              {/* Renderização visual dos itens do gráfico */}
                              <div className="space-y-2 pt-1">
                                {chart.items && chart.items.map((item, iIdx) => (
                                  <div key={iIdx} className="space-y-1">
                                    <div className="flex justify-between text-xs">
                                      <span className="font-medium text-slate-700">{item.label}</span>
                                      <span className="font-semibold text-slate-900">
                                        {item.formatted_value || item.count} ({item.percentage?.toFixed(1)}%)
                                      </span>
                                    </div>
                                    <div className="w-full bg-slate-100 rounded-full h-2 overflow-hidden">
                                      <div
                                        className="bg-blue-600 h-2 rounded-full transition-all duration-500"
                                        style={{ width: `${Math.min(item.percentage || 0, 100)}%` }}
                                      />
                                    </div>
                                  </div>
                                ))}
                              </div>

                              {/* Ações do Gráfico */}
                              <div className="flex items-center justify-end gap-2 pt-2 border-t border-slate-100">
                                <button
                                  type="button"
                                  onClick={() => handleDownloadPng(chart, msg.image_data_url)}
                                  className="px-2.5 py-1.5 text-xs font-medium text-slate-700 bg-slate-100 hover:bg-slate-200 rounded-lg transition-colors flex items-center gap-1"
                                >
                                  <span>🖼️</span>
                                  <span>Baixar Imagem (PNG)</span>
                                </button>
                                <button
                                  type="button"
                                  onClick={() => handlePinChart(chart, `${index}-${cIdx}`)}
                                  className="px-2.5 py-1.5 text-xs font-medium text-blue-700 bg-blue-50 hover:bg-blue-100 border border-blue-200 rounded-lg transition-colors flex items-center gap-1"
                                >
                                  <span>📌</span>
                                  <span>
                                    {pinnedSuccess[`${index}-${cIdx}`]
                                      ? 'Fixado no Dashboard!'
                                      : 'Fixar no Dashboard'}
                                  </span>
                                </button>
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                  <span
                    className={`text-[10px] mt-1.5 block ${
                      isUser ? 'text-blue-100 text-right' : 'text-slate-400'
                    }`}
                  >
                    {msg.created_at || 'Agora'}
                  </span>
                </div>

                {isUser && (
                  <div className="w-8 h-8 rounded-full bg-slate-300 text-slate-700 flex items-center justify-center flex-shrink-0 text-xs font-semibold shadow-sm">
                    👤
                  </div>
                )}
              </div>
            );
          })
        )}

        {loading && (
          <div className="flex items-center gap-2 text-slate-500 text-xs p-3 bg-slate-50 rounded-xl border border-slate-200 max-w-sm">
            <span className="animate-spin text-blue-600 text-sm">⏳</span>
            <span>Consultando dados e gerando resposta no Gemini…</span>
          </div>
        )}

        {error && (
          <div className="p-3 bg-rose-50 border border-rose-200 text-rose-800 text-xs rounded-xl flex items-center justify-between">
            <span>{error}</span>
            <button
              type="button"
              onClick={() => setError(null)}
              className="text-rose-500 hover:text-rose-700 font-bold"
            >
              ✕
            </button>
          </div>
        )}

        <div ref={messagesEndRef} />
      </div>

      {/* Form Input */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          handleSendMessage();
        }}
        className="p-3 border-t border-slate-200 bg-white rounded-b-xl flex gap-2 items-center"
      >
        <input
          type="text"
          value={inputMessage}
          onChange={(e) => setInputMessage(e.target.value)}
          disabled={loading}
          placeholder="Faça uma pergunta sobre os dados desta aba ou peça um gráfico..."
          className="flex-1 px-4 py-2 text-sm border border-slate-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500 disabled:bg-slate-50"
        />
        <button
          type="submit"
          disabled={loading || !inputMessage.trim()}
          className="px-4 py-2 bg-blue-600 hover:bg-blue-700 disabled:bg-slate-300 text-white font-medium text-sm rounded-lg transition-colors shadow-sm flex items-center gap-1.5"
        >
          <span>Enviar</span>
          <span>🚀</span>
        </button>
      </form>

      {/* Diálogo de configuração de Token Gemini */}
      <GeminiTokenDialog
        isOpen={isTokenDialogOpen}
        onClose={() => setIsTokenDialogOpen(false)}
        hasToken={tokenStatus.has_token}
        tokenHint={tokenStatus.token_hint}
        model={tokenStatus.model}
        onTokenChanged={() => {
          loadTokenStatus();
        }}
      />
    </div>
  );
}
