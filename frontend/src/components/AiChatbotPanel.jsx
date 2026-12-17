import React, { useState, useEffect, useRef } from 'react';
import { apiFetch } from '../services/api.js';
import GeminiTokenDialog from './GeminiTokenDialog.jsx';
import AiProvidersDialog from './AiProvidersDialog.jsx';

export function downloadChartAsPng(chart) {
  const safeName = (chart?.title || 'grafico-researchhub')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '') || 'grafico-researchhub';

  const triggerDownload = (href, ext = 'png') => {
    const a = document.createElement('a');
    a.href = href;
    a.download = `${safeName}.${ext}`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
  };

  if (chart?.image_data_url && chart.image_data_url.startsWith('data:image/svg+xml')) {
    try {
      const img = new Image();
      img.onload = () => {
        try {
          const canvas = document.createElement('canvas');
          canvas.width = (img.width || 880) * 2;
          canvas.height = (img.height || 460) * 2;
          const ctx = canvas.getContext('2d');
          if (ctx) {
            ctx.fillStyle = '#ffffff';
            ctx.fillRect(0, 0, canvas.width, canvas.height);
            ctx.scale(2, 2);
            ctx.drawImage(img, 0, 0);
            triggerDownload(canvas.toDataURL('image/png'), 'png');
            return;
          }
        } catch {}
        triggerDownload(chart.image_data_url, 'svg');
      };
      img.onerror = () => triggerDownload(chart.image_data_url, 'svg');
      img.src = chart.image_data_url;
      return;
    } catch {
      triggerDownload(chart.image_data_url, 'svg');
      return;
    }
  }
  if (chart?.image_data_url) {
    triggerDownload(chart.image_data_url, 'png');
  }
}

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

export function extractDisplayContent(rawText) {
  if (!rawText) return '';
  const trimmed = rawText.trim();
  if (trimmed.includes('"answer_markdown"') || trimmed.includes('"charts"')) {
    try {
      const start = trimmed.indexOf('{');
      const end = trimmed.lastIndexOf('}');
      if (start !== -1 && end !== -1 && start < end) {
        const parsed = JSON.parse(trimmed.slice(start, end + 1));
        if (parsed && parsed.answer_markdown) {
          return parsed.answer_markdown;
        }
      }
    } catch {
      // Fallback regex se o JSON estiver incompleto ou sem chaves externas
      const match = trimmed.match(/"answer_markdown"\s*:\s*"((?:\\.|[^"\\])*)"/);
      if (match && match[1]) {
        try {
          return JSON.parse(`"${match[1]}"`);
        } catch {
          return match[1].replace(/\\n/g, '\n').replace(/\\"/g, '"');
        }
      }
    }
  }
  return rawText;
}

export function parseMarkdownBlocks(text) {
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

export function parseLocalizedNumber(raw) {
  if (typeof raw === 'number') return raw;
  if (!raw) return 0;
  let str = String(raw).trim().replace(/[^\d.,-]/g, '');
  if (!str) return 0;
  if (str.includes('.') && str.includes(',')) {
    str = str.replace(/\./g, '').replace(',', '.');
  } else if (str.includes(',')) {
    str = str.replace(',', '.');
  } else {
    const parts = str.split('.');
    if (parts.length > 1 && parts.slice(1).every((p) => p.length === 3 && /^\d+$/.test(p))) {
      str = str.replace(/\./g, '');
    }
  }
  const val = parseFloat(str);
  return isNaN(val) ? 0 : val;
}

export function extractChartsIfMissing(msg) {
  let charts = Array.isArray(msg?.charts) ? [...msg.charts] : [];

  // 1. Se não há gráficos ou só há 'Não informado', tenta desserializar caso o content seja JSON puro
  if (
    charts.length === 0 ||
    charts.every(
      (c) =>
        !c.items ||
        c.items.length === 0 ||
        (c.items.length === 1 && c.items[0].label === 'Não informado')
    )
  ) {
    if (msg?.content && msg.content.includes('"charts"')) {
      try {
        const start = msg.content.indexOf('{');
        const end = msg.content.lastIndexOf('}');
        if (start !== -1 && end !== -1 && start < end) {
          const parsed = JSON.parse(msg.content.slice(start, end + 1));
          if (Array.isArray(parsed?.charts) && parsed.charts.length > 0) {
            const rawCharts = parsed.charts.map((c) => {
              const rawItems = (c.items || []).map((i) => {
                const count =
                  typeof i.count === 'number'
                    ? i.count
                    : parseLocalizedNumber(i.count || i.value || '0');
                return {
                  label: (i.label || i.name || 'Item').replace(/[*_]/g, '').trim(),
                  count: Math.round(count),
                  percentage: i.percentage || 0,
                  formatted_value: i.formatted_value || `${count}`,
                };
              });
              const total = rawItems.reduce((acc, it) => acc + (it.count || 0), 0);
              const items = rawItems.map((it) => ({
                ...it,
                percentage:
                  it.percentage > 0 && it.percentage <= 100
                    ? it.percentage
                    : total > 0
                    ? (it.count / total) * 100
                    : 0,
              }));
              return { ...c, items };
            });
            if (
              rawCharts.some(
                (c) => c.items.length > 0 && c.items[0].label !== 'Não informado'
              )
            ) {
              charts = rawCharts;
            }
          }
        }
      } catch {}
    }
  }

  // 2. Extrai tabelas do markdown da resposta
  const displayContent = extractDisplayContent(msg?.content || '');
  const tableBlocks = parseMarkdownBlocks(displayContent).filter((b) => b.type === 'table');

  const parsedTables = tableBlocks
    .map((tbl, tIdx) => {
      const headers = tbl.headers || [];
      let labelCol = 0;
      const h0 = (headers[0] || '').toLowerCase();
      if (headers.length > 1 && /^(posi[cç][aã]o|#|n[ºo]|ordem|id)$/i.test(h0.trim())) {
        labelCol = 1;
      }

      let countCol = labelCol + 1;
      for (let i = labelCol + 1; i < headers.length; i++) {
        const h = (headers[i] || '').toLowerCase();
        if (
          /total|quant|qtd|n[uú]mero|projetos|artigos|pesquisadores|valor|iniciativas/i.test(
            h
          ) &&
          !/%|percent|propor/i.test(h)
        ) {
          countCol = i;
          break;
        }
      }

      let pctCol = -1;
      for (let i = 0; i < headers.length; i++) {
        const h = (headers[i] || '').toLowerCase();
        if (/%|percent|propor|particip/i.test(h)) {
          pctCol = i;
          break;
        }
      }

      const validRows = tbl.rows.filter((r) => {
        const first = (r[labelCol] || '').toLowerCase();
        return !first.includes('total') && r.length > labelCol;
      });

      const items = validRows
        .map((r) => {
          const label = (r[labelCol] || 'Item').replace(/[*_]/g, '').trim();
          const rawVal = r[countCol] || '';
          const count = Math.round(parseLocalizedNumber(rawVal));
          const percentage =
            pctCol !== -1 ? parseLocalizedNumber(r[pctCol] || '') : 0;
          return {
            label,
            count,
            formatted_value: rawVal || `${count}`,
            percentage,
          };
        })
        .filter((it) => it.label.length > 0);

      const totalCount = items.reduce((acc, it) => acc + it.count, 0);
      const finalItems = items.map((it) => ({
        ...it,
        percentage:
          it.percentage > 0 && it.percentage <= 100
            ? it.percentage
            : totalCount > 0
            ? (it.count / totalCount) * 100
            : 0,
      }));

      const title = headers[labelCol]
        ? `Distribuição por ${headers[labelCol]}`
        : `Gráfico Analítico ${tIdx + 1}`;
      return {
        title,
        subtitle: 'Extraído dos Dados Analíticos',
        kind: 'bar',
        metric: 'count',
        items: finalItems,
      };
    })
    .filter((t) => t.items.some((it) => it.count > 0));

  // 3. Mescla e reconcilia: se não havia gráficos, adota as tabelas
  if (charts.length === 0) {
    charts = parsedTables;
  } else {
    // Se o modelo gerou menos gráficos do que tabelas, anexa os gráficos faltantes (ex: Gráfico 2 e 3)
    if (charts.length < parsedTables.length) {
      for (let i = charts.length; i < parsedTables.length; i++) {
        charts.push(parsedTables[i]);
      }
    }

    // Para cada gráfico, se os itens forem vazios ou apenas "Não informado", preenche com a tabela correspondente
    charts = charts.map((c, idx) => {
      const isUninformed =
        !c.items ||
        c.items.length === 0 ||
        (c.items.length === 1 && c.items[0].label === 'Não informado');
      if (
        isUninformed &&
        idx < parsedTables.length &&
        parsedTables[idx].items.length > 0
      ) {
        return {
          ...c,
          title:
            !c.title || c.title.includes('Não informado')
              ? parsedTables[idx].title
              : c.title,
          items: parsedTables[idx].items,
        };
      }
      return c;
    });
  }

  // 4. Higieniza itens de cada gráfico: remove "Não informado" se houver itens válidos
  return charts.map((c) => {
    const rawItems = (c.items || []).filter(
      (it) => it.label !== 'Não informado' || c.items.length === 1
    );
    const total = rawItems.reduce((acc, it) => acc + (it.count || 0), 0);
    const items = rawItems.map((it) => ({
      ...it,
      percentage:
        it.percentage > 0 && it.percentage <= 100
          ? it.percentage
          : total > 0
          ? (it.count / total) * 100
          : 0,
    }));
    return { ...c, items };
  });
}

export function isCircularChart(chart) {
  if (!chart) return false;
  const k = (chart.kind || '').toLowerCase();
  const t = (chart.title || '').toLowerCase();
  const s = (chart.subtitle || '').toLowerCase();
  return (
    k.includes('pie') ||
    k.includes('donut') ||
    k.includes('doughnut') ||
    k.includes('pizza') ||
    k.includes('rosca') ||
    k.includes('roda') ||
    k.includes('circular') ||
    t.includes('rosca') ||
    t.includes('doughnut') ||
    t.includes('donut') ||
    t.includes('pizza') ||
    t.includes('roda') ||
    s.includes('rosca') ||
    s.includes('doughnut') ||
    s.includes('donut')
  );
}

export function renderDonutOrPieSvg(chart) {
  const items = chart.items || [];
  const k = (chart.kind || '').toLowerCase();
  const t = (chart.title || '').toLowerCase();
  const isDonut = !k.includes('pie') && !t.includes('pie') && !k.includes('pizza');
  const total = items.reduce((acc, i) => acc + (i.count || 0), 0) || 1;
  const colors = [
    '#2563eb', '#3b82f6', '#60a5fa', '#0ea5e9', '#06b6d4', '#10b981', '#8b5cf6', '#f59e0b',
  ];

  const cx = 110;
  const cy = 110;
  const r = 90;
  const innerR = 48;

  let currentAngle = -Math.PI / 2;
  const slices = items.map((item, idx) => {
    const fraction = (item.count || 0) / total;
    const sliceAngle = fraction * 2 * Math.PI;
    const endAngle = currentAngle + sliceAngle;

    const x1 = cx + r * Math.cos(currentAngle);
    const y1 = cy + r * Math.sin(currentAngle);
    const x2 = cx + r * Math.cos(endAngle);
    const y2 = cy + r * Math.sin(endAngle);
    const largeArc = sliceAngle > Math.PI ? 1 : 0;
    const color = colors[idx % colors.length];

    const d = `M ${cx} ${cy} L ${x1.toFixed(2)} ${y1.toFixed(2)} A ${r} ${r} 0 ${largeArc} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} Z`;
    currentAngle = endAngle;

    return (
      <path
        key={idx}
        d={d}
        fill={color}
        stroke="#ffffff"
        strokeWidth="2"
      />
    );
  });

  return (
    <div className="flex flex-col sm:flex-row items-center gap-5 py-3 px-4 bg-slate-50/80 rounded-xl border border-slate-200">
      <div className="relative flex-shrink-0 w-[220px] h-[220px]">
        <svg viewBox="0 0 220 220" className="w-full h-full filter drop-shadow-xs">
          {slices}
          {isDonut && (
            <>
              <circle cx={cx} cy={cy} r={innerR} fill="#ffffff" />
              <text x={cx} y={cy - 2} textAnchor="middle" fill="#0f172a" style={{ fontSize: '15px', fontWeight: 'bold' }}>
                {total.toLocaleString('pt-BR')}
              </text>
              <text x={cx} y={cy + 14} textAnchor="middle" fill="#64748b" style={{ fontSize: '10px' }}>
                total
              </text>
            </>
          )}
        </svg>
      </div>

      <div className="flex-1 w-full space-y-2">
        {items.map((item, idx) => {
          const color = colors[idx % colors.length];
          return (
            <div key={idx} className="flex items-center justify-between text-xs gap-2">
              <div className="flex items-center gap-2 truncate">
                <span className="w-3 h-3 rounded-xs flex-shrink-0" style={{ backgroundColor: color }} />
                <span className="font-medium text-slate-700 truncate" title={item.label}>{item.label}</span>
              </div>
              <span className="font-semibold text-slate-900 flex-shrink-0">
                {item.formatted_value || item.count} ({item.percentage?.toFixed(1)}%)
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

export default function AiChatbotPanel({
  scope = 'horizon-v2',
  title = '🤖 Assistente IA Gemini',
  compact = false,
  onCustomChartAdded = () => {},
}) {
  const [messages, setMessages] = useState([]);
  const [inputMessage, setInputMessage] = useState('');
  const [tokenStatus, setTokenStatus] = useState({ has_token: false, token_hint: null, model: 'gemini-3.8-flash' });
  const [providersState, setProvidersState] = useState(null);
  const [isTokenDialogOpen, setIsTokenDialogOpen] = useState(false);
  const [isProvidersDialogOpen, setIsProvidersDialogOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(null);
  const [pinnedSuccess, setPinnedSuccess] = useState({});
  const [generatedImages, setGeneratedImages] = useState({});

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
      const prov = await apiFetch('/ai/providers');
      if (prov && Array.isArray(prov.providers)) {
        setProvidersState(prov);
        const active = prov.providers.find((p) => p.id === prov.active_provider);
        setTokenStatus({
          has_token: Boolean(prov.active_provider),
          token_hint: active?.token_hint ?? null,
          model: prov.active_model || active?.model || 'gemini-3.8-flash',
        });
        return;
      }
    } catch {
      // Fallback para ambientes de teste que mockam apenas /gemini/token
    }
    try {
      const res = await apiFetch('/gemini/token');
      if (res) setTokenStatus(res);
    } catch {
      // Ignora erro inicial
    }
  }

  async function handleQuickSwitchProvider(providerId) {
    if (!providerId) return;
    try {
      const updated = await apiFetch('/ai/providers/active', {
        method: 'POST',
        body: JSON.stringify({ provider_id: providerId }),
      });
      if (updated && Array.isArray(updated.providers)) {
        setProvidersState(updated);
        const active = updated.providers.find((p) => p.id === updated.active_provider);
        setTokenStatus({
          has_token: Boolean(updated.active_provider),
          token_hint: active?.token_hint ?? null,
          model: updated.active_model || active?.model || 'gemini-3.8-flash',
        });
      }
    } catch (err) {
      setError(err?.message || 'Falha ao trocar provedor de IA.');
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

    const wantsImage = /imagem|img|infogr[aá]fico|quadro|gr[aá]fico|visual/i.test(text);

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
        const lastMsg = res[res.length - 1];
        if (lastMsg && lastMsg.role === 'assistant' && wantsImage && !lastMsg.image_data_url) {
          setTimeout(() => {
            handleRenderMarkdownImageOnly(lastMsg, lastMsg.id || (res.length - 1));
          }, 60);
        }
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
    const isPie = /pie|donut|doughnut|pizza|circular/i.test(chart.kind || '');
    const isDonut = /donut|doughnut/i.test(chart.kind || '');
    const height = isPie ? Math.max(380 + items.length * 36, 480) : Math.max(340 + items.length * 40, 480);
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

    const colors = ['#2563eb', '#3b82f6', '#60a5fa', '#0ea5e9', '#06b6d4', '#10b981', '#8b5cf6'];

    if (isPie) {
      const total = items.reduce((acc, i) => acc + (i.count || 0), 0) || 1;
      let startAngle = -Math.PI / 2;
      const centerX = 160;
      const centerY = 240;
      const radius = 95;

      items.forEach((item, idx) => {
        const sliceAngle = ((item.count || 0) / total) * 2 * Math.PI;
        ctx.fillStyle = colors[idx % colors.length];
        ctx.beginPath();
        ctx.moveTo(centerX, centerY);
        ctx.arc(centerX, centerY, radius, startAngle, startAngle + sliceAngle);
        ctx.closePath();
        ctx.fill();
        startAngle += sliceAngle;
      });

      if (isDonut) {
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(centerX, centerY, 45, 0, 2 * Math.PI);
        ctx.fill();
      }

      // Legenda
      items.forEach((item, idx) => {
        const y = 140 + idx * 36;
        ctx.fillStyle = colors[idx % colors.length];
        ctx.fillRect(320, y + 2, 14, 14);

        ctx.fillStyle = '#334155';
        ctx.font = '500 13px sans-serif';
        const label = item.label.length > 28 ? item.label.slice(0, 26) + '…' : item.label;
        ctx.fillText(label, 345, y + 14);

        ctx.fillStyle = '#0f172a';
        ctx.font = 'bold 12px sans-serif';
        const valText = item.formatted_value || `${item.count} (${(item.percentage || 0).toFixed(1)}%)`;
        ctx.fillText(valText, 560, y + 14);
      });
    } else {
      const maxVal = Math.max(...items.map((i) => i.count || 0), 1);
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
    }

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

  function wrapText(ctx, text, maxWidth) {
    if (!text) return [];
    const words = text.split(' ');
    const lines = [];
    let currentLine = '';

    for (let i = 0; i < words.length; i++) {
      const word = words[i];
      const testLine = currentLine ? `${currentLine} ${word}` : word;
      const metrics = ctx && ctx.measureText ? ctx.measureText(testLine) : { width: testLine.length * 8 };
      if (metrics.width > maxWidth && currentLine) {
        lines.push(currentLine);
        currentLine = word;
      } else {
        currentLine = testLine;
      }
    }
    if (currentLine) {
      lines.push(currentLine);
    }
    return lines;
  }

  function renderMarkdownToCanvas(text, title = 'Resumo Analítico IFES') {
    const blocks = parseMarkdownBlocks(text);
    const width = 840;

    const dummyCanvas = document.createElement('canvas');
    const dCtx = dummyCanvas.getContext('2d') || {
      measureText: (t) => ({ width: (t || '').length * 8 }),
    };

    let estimatedY = 95;

    blocks.forEach((block) => {
      if (block.type === 'table') {
        const rowHeight = 32;
        estimatedY += 40 + ((block.rows || []).length + 1) * rowHeight + 16;
      } else {
        const line = block.text || '';
        if (line.startsWith('## ') || line.startsWith('### ')) {
          estimatedY += 36;
        } else if (line.startsWith('- ') || line.startsWith('* ')) {
          const wrapped = wrapText(dCtx, line.slice(2), width - 110);
          estimatedY += wrapped.length * 22 + 8;
        } else {
          const wrapped = wrapText(dCtx, line, width - 80);
          estimatedY += wrapped.length * 22 + 10;
        }
      }
    });

    const totalHeight = Math.max(estimatedY + 60, 360);

    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    if (!ctx) return canvas;

    canvas.width = width * 2;
    canvas.height = totalHeight * 2;
    ctx.scale(2, 2);

    // Fundo branco
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, width, totalHeight);

    // Top header estilizado
    ctx.fillStyle = '#f8fafc';
    ctx.fillRect(0, 0, width, 75);

    ctx.strokeStyle = '#e2e8f0';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, 75);
    ctx.lineTo(width, 75);
    ctx.stroke();

    ctx.fillStyle = '#0f172a';
    ctx.font = 'bold 18px sans-serif';
    ctx.fillText(title, 40, 36);

    ctx.fillStyle = '#64748b';
    ctx.font = '12px sans-serif';
    ctx.fillText('ResearchHub Analytics • Portal do Professor IFES Serra', 40, 56);

    let currentY = 105;

    blocks.forEach((block) => {
      if (block.type === 'table') {
        const headers = block.headers || [];
        const rows = block.rows || [];
        const colCount = Math.max(headers.length, 1);
        const colWidth = (width - 80) / colCount;
        const rowHeight = 30;

        // Header da tabela
        ctx.fillStyle = '#f1f5f9';
        ctx.fillRect(40, currentY, width - 80, 32);

        ctx.fillStyle = '#1e293b';
        ctx.font = 'bold 12px sans-serif';
        headers.forEach((h, hIdx) => {
          ctx.fillText(h, 48 + hIdx * colWidth, currentY + 20);
        });

        currentY += 32;

        // Linhas da tabela
        ctx.font = '12px sans-serif';
        rows.forEach((row, rIdx) => {
          ctx.fillStyle = rIdx % 2 === 0 ? '#ffffff' : '#f8fafc';
          ctx.fillRect(40, currentY, width - 80, rowHeight);

          ctx.strokeStyle = '#e2e8f0';
          ctx.strokeRect(40, currentY, width - 80, rowHeight);

          ctx.fillStyle = '#334155';
          row.forEach((cell, cIdx) => {
            const textVal = cell.length > 26 ? cell.slice(0, 24) + '…' : cell;
            ctx.fillText(textVal, 48 + cIdx * colWidth, currentY + 20);
          });

          currentY += rowHeight;
        });

        currentY += 16;
      } else {
        const line = block.text || '';
        if (line.startsWith('## ')) {
          ctx.fillStyle = '#0f172a';
          ctx.font = 'bold 16px sans-serif';
          ctx.fillText(line.slice(3), 40, currentY + 16);
          currentY += 32;
        } else if (line.startsWith('### ')) {
          ctx.fillStyle = '#1e293b';
          ctx.font = 'bold 14px sans-serif';
          ctx.fillText(line.slice(4), 40, currentY + 14);
          currentY += 28;
        } else if (line.startsWith('- ') || line.startsWith('* ')) {
          const wrapped = wrapText(ctx, line.slice(2), width - 110);
          ctx.fillStyle = '#2563eb';
          ctx.beginPath();
          ctx.arc(46, currentY + 9, 3, 0, Math.PI * 2);
          ctx.fill();

          ctx.fillStyle = '#334155';
          ctx.font = '13px sans-serif';
          wrapped.forEach((wLine, wIdx) => {
            ctx.fillText(wLine, 58, currentY + 13 + wIdx * 20);
          });
          currentY += wrapped.length * 20 + 8;
        } else {
          const cleanLine = line.replace(/\*\*/g, '');
          const wrapped = wrapText(ctx, cleanLine, width - 80);
          ctx.fillStyle = '#334155';
          ctx.font = '13px sans-serif';
          wrapped.forEach((wLine, wIdx) => {
            ctx.fillText(wLine, 40, currentY + 13 + wIdx * 20);
          });
          currentY += wrapped.length * 20 + 10;
        }
      }
    });

    // Rodapé
    ctx.strokeStyle = '#f1f5f9';
    ctx.beginPath();
    ctx.moveTo(40, totalHeight - 40);
    ctx.lineTo(width - 40, totalHeight - 40);
    ctx.stroke();

    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px sans-serif';
    ctx.fillText('Portal do Professor IFES Serra • Gerado por Gemini IA', 40, totalHeight - 20);

    return canvas;
  }

  function handleRenderMarkdownImageOnly(msg, key) {
    if (!msg?.content) return;
    const canvas = renderMarkdownToCanvas(msg.content, 'Resumo Analítico - IFES Serra');
    if (typeof canvas.toDataURL === 'function') {
      const dataUrl = canvas.toDataURL('image/png');
      setGeneratedImages((prev) => ({ ...prev, [key]: dataUrl }));
      return dataUrl;
    }
  }

  function handleGenerateMarkdownImage(msg, key) {
    if (!msg?.content) return;
    const canvas = renderMarkdownToCanvas(msg.content, 'Resumo Analítico - IFES Serra');
    if (typeof canvas.toDataURL === 'function') {
      const dataUrl = canvas.toDataURL('image/png');
      setGeneratedImages((prev) => ({ ...prev, [key]: dataUrl }));
    }
    downloadCanvasAsPng(canvas, `resumo_analitico_${Date.now()}.png`);
  }

  function handleDownloadImage(dataUrlOrChart, filename = 'imagem_gemini') {
    if (!dataUrlOrChart) return;
    if (typeof dataUrlOrChart === 'string') {
      if (dataUrlOrChart.startsWith('data:image/svg')) {
        const img = new Image();
        img.onload = () => {
          const canvas = document.createElement('canvas');
          canvas.width = (img.naturalWidth || 760) * 2;
          canvas.height = (img.naturalHeight || 440) * 2;
          const ctx = canvas.getContext('2d');
          if (ctx) {
            ctx.scale(2, 2);
            ctx.drawImage(img, 0, 0);
            downloadCanvasAsPng(canvas, `${filename}.png`);
          }
        };
        img.src = dataUrlOrChart;
        return;
      }
      if (dataUrlOrChart.startsWith('data:image/')) {
        fetch(dataUrlOrChart)
          .then((res) => res.blob())
          .then((blob) => triggerDownloadBlob(blob, `${filename}.png`))
          .catch(() => {
            const a = document.createElement('a');
            a.href = dataUrlOrChart;
            a.download = `${filename}.png`;
            document.body.appendChild(a);
            a.click();
            setTimeout(() => document.body.removeChild(a), 1000);
          });
        return;
      }
    }
    if (typeof dataUrlOrChart === 'object') {
      handleDownloadPng(dataUrlOrChart);
    }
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

  function renderInlineFormatted(text) {
    if (!text) return null;
    const imgMatch = text.match(/^!\[(.*?)\]\((.*?)\)$/);
    if (imgMatch) {
      return (
        <span className="my-2 p-1 bg-white border border-slate-200 rounded-lg shadow-xs inline-block">
          <img src={imgMatch[2]} alt={imgMatch[1]} className="max-w-full h-auto rounded" />
          {imgMatch[1] && <span className="text-[11px] text-slate-500 block mt-1">{imgMatch[1]}</span>}
        </span>
      );
    }

    const parts = text.split(/(\*\*.*?\*\*)/g);
    return parts.map((part, pIdx) => {
      if (part.startsWith('**') && part.endsWith('**')) {
        return <strong key={pIdx} className="font-semibold text-slate-900">{part.slice(2, -2)}</strong>;
      }
      return part;
    });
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
                {renderInlineFormatted(line.slice(4))}
              </h4>
            );
          }
          if (line.startsWith('## ')) {
            return (
              <h3 key={idx} className="font-bold text-slate-900 mt-3 text-base">
                {renderInlineFormatted(line.slice(3))}
              </h3>
            );
          }
          if (line.startsWith('- ') || line.startsWith('* ')) {
            return (
              <div key={idx} className="flex items-start gap-1.5 ml-2">
                <span className="text-blue-500 font-bold">•</span>
                <span>{renderInlineFormatted(line.slice(2))}</span>
              </div>
            );
          }
          return <p key={idx}>{renderInlineFormatted(line)}</p>;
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
          {providersState?.providers?.some((p) => p.configured) && (
            <select
              aria-label="Provedor de IA ativo"
              value={providersState.active_provider || ''}
              onChange={(e) => handleQuickSwitchProvider(e.target.value)}
              className="px-2 py-1 text-xs font-medium text-slate-700 bg-white border border-slate-300 rounded-lg"
            >
              {providersState.providers
                .filter((p) => p.configured)
                .map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.model})
                  </option>
                ))}
            </select>
          )}
          <button
            type="button"
            onClick={() =>
              providersState ? setIsProvidersDialogOpen(true) : setIsTokenDialogOpen(true)
            }
            className="px-2.5 py-1 text-xs font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-200/70 rounded-lg border border-slate-300 transition-colors flex items-center gap-1.5"
          >
            <span>🔑</span>
            <span>{providersState ? 'Provedores IA' : 'Chave Gemini'}</span>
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
            const displayContent = isUser ? msg.content : extractDisplayContent(msg.content);
            const displayCharts = isUser ? [] : extractChartsIfMissing(msg);
            const effectiveImage = msg.image_data_url || generatedImages[msg.id || index];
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
                    <p className="text-sm leading-relaxed">{displayContent}</p>
                  ) : (
                    <div className="space-y-3">
                      {/* Conteúdo Markdown com tabelas nativas */}
                      {renderMarkdownText(displayContent)}

                      {/* Ações da Resposta */}
                      <div className="flex flex-wrap items-center gap-2 pt-2 border-t border-slate-200/70">
                        <button
                          type="button"
                          onClick={() => handleGenerateMarkdownImage({ ...msg, content: displayContent }, msg.id || index)}
                          className="px-2.5 py-1 text-xs font-medium text-slate-700 bg-white hover:bg-slate-100 border border-slate-300 rounded-md transition-colors flex items-center gap-1.5 shadow-xs"
                          title="Gera e baixa uma imagem PNG de alta resolução a partir deste texto e tabelas em Markdown"
                        >
                          <span>🖼️</span>
                          <span>Gerar Imagem do Markdown (PNG)</span>
                        </button>
                      </div>

                      {/* Imagem / Infográfico Gerado (do backend ou gerada a partir do markdown) */}
                      {Boolean(effectiveImage) && (
                        <div className="my-3 rounded-xl overflow-hidden border border-slate-200 shadow-sm bg-white">
                          <div className="flex items-center justify-between px-3 py-2 bg-slate-50 border-b border-slate-200">
                            <span className="text-xs font-semibold text-slate-700 flex items-center gap-1.5">
                              <span>🖼️</span>
                              <span>Imagem / Infográfico Gerado</span>
                            </span>
                            <button
                              type="button"
                              onClick={() =>
                                handleDownloadImage(
                                  effectiveImage,
                                  'infografico_ifes'
                                )
                              }
                              className="px-2.5 py-1 text-xs font-medium text-slate-700 bg-white hover:bg-slate-100 border border-slate-300 rounded-md transition-colors flex items-center gap-1 shadow-xs"
                            >
                              <span>⬇️</span>
                              <span>Baixar Imagem (PNG)</span>
                            </button>
                          </div>
                          <div className="p-3 flex justify-center bg-slate-50/50">
                            <img
                              src={effectiveImage}
                              alt="Imagem ou infográfico gerado pelo Assistente"
                              className="max-w-full h-auto rounded-lg border border-slate-200/80 shadow-xs object-contain"
                            />
                          </div>
                        </div>
                      )}

                      {/* Gráficos gerados */}
                      {displayCharts && displayCharts.length > 0 && (
                        <div className="mt-3 pt-3 border-t border-slate-200 space-y-4">
                          {displayCharts.map((chart, cIdx) => (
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

                              {/* Infográfico Individual Gerado para este Gráfico */}
                              {chart.image_data_url && (
                                <div className="mt-2 rounded-lg overflow-hidden border border-slate-200 bg-slate-50/50 p-2 flex justify-center">
                                  <img
                                    src={chart.image_data_url}
                                    alt={chart.title || `Infográfico do Gráfico ${cIdx + 1}`}
                                    className="max-h-72 w-full object-contain rounded border border-slate-200/60 shadow-xs"
                                  />
                                </div>
                              )}

                              {/* Renderização visual dos itens do gráfico (Rosca / Donut / Pizza ou Barras) */}
                              {isCircularChart(chart) ? (
                                renderDonutOrPieSvg(chart)
                              ) : (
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
                              )}

                              {/* Ações do Gráfico */}
                              <div className="flex items-center justify-end gap-2 pt-2 border-t border-slate-100">
                                <button
                                  type="button"
                                  onClick={() =>
                                    handleDownloadImage(
                                      chart.image_data_url || chart,
                                      `${(chart.title || 'grafico').toLowerCase().replace(/[^a-z0-9]/g, '_')}_${cIdx + 1}`
                                    )
                                  }
                                  className="px-2.5 py-1.5 text-xs font-medium text-slate-700 bg-slate-100 hover:bg-slate-200 rounded-lg transition-colors flex items-center gap-1 shadow-xs"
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

      {/* Diálogo unificado Multi-Provedor de IA (SEP-043) */}
      <AiProvidersDialog
        isOpen={isProvidersDialogOpen}
        onClose={() => setIsProvidersDialogOpen(false)}
        onProvidersChanged={(updated) => {
          if (updated && Array.isArray(updated.providers)) {
            setProvidersState(updated);
            const active = updated.providers.find((p) => p.id === updated.active_provider);
            setTokenStatus({
              has_token: Boolean(updated.active_provider),
              token_hint: active?.token_hint ?? null,
              model: updated.active_model || active?.model || 'gemini-3.8-flash',
            });
          } else {
            loadTokenStatus();
          }
        }}
      />

      {/* Diálogo de configuração de Token Gemini (retrocompatibilidade) */}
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
