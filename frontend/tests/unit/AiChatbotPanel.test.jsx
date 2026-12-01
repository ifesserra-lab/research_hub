/**
 * @vitest-environment jsdom
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';

const mockApiFetch = vi.fn();

vi.mock('../../src/services/api', () => ({
  apiFetch: (...args) => mockApiFetch(...args),
}));

import AiChatbotPanel, { extractDisplayContent, extractChartsIfMissing } from '../../src/components/AiChatbotPanel.jsx';

describe('AiChatbotPanel (US2 & US3)', () => {
  beforeEach(() => {
    mockApiFetch.mockReset();
    // Default mock responses
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === '/gemini/token' && opts.method === undefined) {
        return { has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat') && opts.method === undefined) {
        return [];
      }
      return null;
    });
  });

  afterEach(() => {
    cleanup();
  });

  it('renders chat interface with token info and scope suggestions', async () => {
    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByText(/assistente ia/i)).toBeDefined();
      expect(screen.getByText(/abcd/i)).toBeDefined();
    });

    expect(screen.getByPlaceholderText(/faça uma pergunta sobre os dados desta aba/i)).toBeDefined();
    expect(screen.getByRole('button', { name: /enviar/i })).toBeDefined();
  });

  it('displays token missing warning when no gemini token is configured', async () => {
    mockApiFetch.mockImplementation(async (url) => {
      if (url === '/gemini/token') {
        return { has_token: false, token_hint: null, model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat')) return [];
      return null;
    });

    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByText(/configure sua chave gratuita do google gemini/i)).toBeDefined();
    });
  });

  it('sends message to chatbot and renders response with charts and download/pin buttons', async () => {
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === '/gemini/token') {
        return { has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat') && opts.method === undefined) {
        return [];
      }
      if (url === '/ai/chat' && opts.method === 'POST') {
        return [
          { id: 1, scope: 'horizon-v2', role: 'user', content: 'Quais os projetos por campus?' },
          {
            id: 2,
            scope: 'horizon-v2',
            role: 'assistant',
            content: 'Aqui estão os projetos por campus:',
            charts: [
              {
                title: 'Projetos por Campus',
                subtitle: 'Top Campi',
                kind: 'bar',
                entity: 'initiatives',
                group_by: 'campus',
                metric: 'count',
                metric_field: null,
                filter_spec: { logic: 'and', rules: [] },
                items: [
                  { label: 'Serra', count: 42, percentage: 70.0, formatted_value: '42' },
                  { label: 'Vitória', count: 18, percentage: 30.0, formatted_value: '18' },
                ],
              },
            ],
            image_data_url: 'data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=',
          },
        ];
      }
      return null;
    });

    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByPlaceholderText(/faça uma pergunta/i)).toBeDefined();
    });

    const input = screen.getByPlaceholderText(/faça uma pergunta/i);
    fireEvent.change(input, { target: { value: 'Quais os projetos por campus?' } });

    fireEvent.click(screen.getByRole('button', { name: /enviar/i }));

    await waitFor(() => {
      expect(screen.getByText(/aqui estão os projetos por campus/i)).toBeDefined();
      expect(screen.getByText('Projetos por Campus')).toBeDefined();
      expect(screen.getByText('Serra')).toBeDefined();
      expect(screen.getByText(/42 \(70\.0%\)/i)).toBeDefined();
      expect(screen.getByRole('button', { name: /fixar no dashboard/i })).toBeDefined();
      expect(screen.getAllByRole('button', { name: /baixar imagem/i })[0]).toBeDefined();
      expect(screen.getByRole('button', { name: /gerar imagem do markdown/i })).toBeDefined();
      expect(screen.getByAltText(/imagem ou infográfico gerado/i)).toBeDefined();
    });
  });

  it('pins chart to dashboard when clicking "Fixar no Dashboard"', async () => {
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === '/gemini/token') {
        return { has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat') && opts.method === undefined) {
        return [
          {
            id: 2,
            scope: 'horizon-v2',
            role: 'assistant',
            content: 'Gráfico gerado:',
            charts: [
              {
                title: 'Projetos por Campus',
                subtitle: null,
                kind: 'bar',
                entity: 'initiatives',
                group_by: 'campus',
                metric: 'count',
                metric_field: null,
                filter_spec: { logic: 'and', rules: [] },
                items: [{ label: 'Serra', count: 10, percentage: 100.0, formatted_value: '10' }],
              },
            ],
          },
        ];
      }
      if (url === '/custom-charts' && opts.method === 'POST') {
        return { id: 99, title: 'Projetos por Campus' };
      }
      return null;
    });

    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /fixar no dashboard/i })).toBeDefined();
    });

    fireEvent.click(screen.getByRole('button', { name: /fixar no dashboard/i }));

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/custom-charts', {
        method: 'POST',
        body: JSON.stringify({
          scope: 'horizon-v2',
          entity: 'initiatives',
          title: 'Projetos por Campus',
          group_by: 'campus',
          metric: 'count',
          metric_field: null,
          kind: 'bar',
          filter_logic: 'and',
          filters: [],
        }),
      });
      expect(screen.getByText(/fixado no dashboard/i)).toBeDefined();
    });
  });

  it('clears chat history when clicking "Limpar Conversa"', async () => {
    window.confirm = vi.fn().mockReturnValue(true);
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === '/gemini/token') {
        return { has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat') && opts.method === undefined) {
        return [{ id: 1, scope: 'horizon-v2', role: 'user', content: 'Mensagem antiga' }];
      }
      if (url.startsWith('/ai/chat') && opts.method === 'DELETE') {
        return null;
      }
      return null;
    });

    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByText(/mensagem antiga/i)).toBeDefined();
    });

    fireEvent.click(screen.getByRole('button', { name: /limpar conversa/i }));

    expect(window.confirm).toHaveBeenCalled();

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/ai/chat?scope=horizon-v2', {
        method: 'DELETE',
      });
    });
  });

  it('extracts displayContent and charts when message content contains raw JSON string', () => {
    const raw = `{\n"answer_markdown": "Com base nos dados da base Horizon (v2), levantamos os 5 campi do IFES...",\n"charts": [\n{\n"title": "Top 5 Campi com Mais Projetos",\n"subtitle": "Iniciativas / Projetos por Campus",\n"kind": "bar",\n"entity": "initiatives",\n"group_by": "campus",\n"metric": "count",\n"items": [\n{ "label": "Serra", "count": 1850 },\n{ "label": "Vitória", "count": 1620 }\n]\n}\n]\n}`;
    const cleanContent = extractDisplayContent(raw);
    expect(cleanContent).toContain('Com base nos dados');
    expect(cleanContent).not.toContain('"answer_markdown"');

    const charts = extractChartsIfMissing({ content: raw, charts: [] });
    expect(charts.length).toBe(1);
    expect(charts[0].title).toBe('Top 5 Campi com Mais Projetos');
    expect(charts[0].items[0].label).toBe('Serra');
    expect(charts[0].items[0].count).toBe(1850);
  });

  it('renders multiple charts (Graph 1, 2 and 3) with individual infographics and download buttons', async () => {
    mockApiFetch.mockImplementation(async (url, opts = {}) => {
      if (url === '/gemini/token') {
        return { has_token: true, token_hint: 'abcd', model: 'gemini-3.8-flash' };
      }
      if (url.startsWith('/ai/chat') && opts.method === undefined) {
        return [
          {
            id: 10,
            scope: 'horizon-v2',
            role: 'assistant',
            content: 'Aqui estão os 3 gráficos analíticos solicitados.',
            image_data_url: 'data:image/svg+xml;base64,PHN2ZyBpZD0ibXVsdGkiPjwvc3ZnPg==',
            charts: [
              {
                title: 'Gráfico 1 - Campi',
                subtitle: 'Distribuição por campus',
                kind: 'bar',
                entity: 'initiatives',
                items: [{ label: 'Serra', count: 1850, percentage: 50.0 }],
                image_data_url: 'data:image/svg+xml;base64,PHN2ZyBpZD0iY2hhcnQxIj48L3N2Zz4=',
              },
              {
                title: 'Gráfico 2 - Áreas de Conhecimento',
                subtitle: 'Distribuição temática',
                kind: 'donut',
                entity: 'initiatives',
                items: [{ label: 'Engenharias', count: 900, percentage: 30.0 }],
                image_data_url: 'data:image/svg+xml;base64,PHN2ZyBpZD0iY2hhcnQyIj48L3N2Zz4=',
              },
              {
                title: 'Gráfico 3 - Pesquisadores',
                subtitle: 'Distribuição por bolsa',
                kind: 'bar',
                entity: 'researchers',
                items: [{ label: 'Produtividade PQ', count: 320, percentage: 20.0 }],
                image_data_url: 'data:image/svg+xml;base64,PHN2ZyBpZD0iY2hhcnQzIj48L3N2Zz4=',
              },
            ],
          },
        ];
      }
      return null;
    });

    render(<AiChatbotPanel scope="horizon-v2" />);

    await waitFor(() => {
      expect(screen.getByText('Gráfico 1 - Campi')).toBeDefined();
      expect(screen.getByText('Gráfico 2 - Áreas de Conhecimento')).toBeDefined();
      expect(screen.getByText('Gráfico 3 - Pesquisadores')).toBeDefined();
      expect(screen.getByAltText('Gráfico 1 - Campi')).toBeDefined();
      expect(screen.getByAltText('Gráfico 2 - Áreas de Conhecimento')).toBeDefined();
      expect(screen.getByAltText('Gráfico 3 - Pesquisadores')).toBeDefined();
    });

    const downloadButtons = screen.getAllByRole('button', { name: /baixar imagem/i });
    // Deve haver o botão do infográfico geral consolidado e 1 botão para cada um dos 3 gráficos
    expect(downloadButtons.length).toBeGreaterThanOrEqual(4);
  });

  it('recupera e corrige o Gráfico 2 a partir da Tabela 2 do Markdown quando o Gráfico 2 veio com "Não informado" ou ausente', () => {
    const md = `
### Análise Geral
Tabela 1:
| Campus | Total de Projetos | Percentual |
| :--- | :--- | :--- |
| Serra | 1.850 | 55,0% |
| Vitória | 1.510 | 45,0% |

Tabela 2:
| Tipo de Produção | Quantidade | Percentual |
| :--- | :--- | :--- |
| Artigos em Periódicos | 420 | 70,0% |
| Trabalhos em Eventos | 180 | 30,0% |
`;

    // Gráfico 1 veio com dados reais, mas Gráfico 2 veio com "Não informado"
    const inputMsg = {
      content: md,
      charts: [
        {
          title: 'Gráfico 1 - Projetos',
          items: [{ label: 'Serra', count: 1850, percentage: 55.0 }],
        },
        {
          title: 'Gráfico 2 - Produção Científica',
          items: [{ label: 'Não informado', count: 18429, percentage: 100.0 }],
        },
      ],
    };

    const charts = extractChartsIfMissing(inputMsg);

    expect(charts.length).toBe(2);
    // Gráfico 1 preservado
    expect(charts[0].items[0].label).toBe('Serra');
    expect(charts[0].items[0].count).toBe(1850);

    // Gráfico 2 corrigido com os dados reais da Tabela 2 (e NÃO mais "Não informado")
    expect(charts[1].items.length).toBe(2);
    expect(charts[1].items[0].label).toBe('Artigos em Periódicos');
    expect(charts[1].items[0].count).toBe(420);
    expect(charts[1].items[1].label).toBe('Trabalhos em Eventos');
    expect(charts[1].items[1].count).toBe(180);
    expect(charts[1].items.some((i) => i.label === 'Não informado')).toBe(false);
  });
});
