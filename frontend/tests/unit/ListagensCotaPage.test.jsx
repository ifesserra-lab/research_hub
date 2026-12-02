/**
 * @vitest-environment jsdom
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, waitFor, cleanup, within } from '@testing-library/react';

const apiFetchMock = vi.fn();
let progressCb = null;
vi.mock('../../src/services/api.js', () => ({
  apiFetch: (...args) => apiFetchMock(...args),
  onListagensCotaImportProgress: (cb) => {
    progressCb = cb;
    return Promise.resolve(() => {});
  },
}));

import ListagensCotaPage from '../../src/components/ListagensCotaPage.jsx';

const cel = (valor, estado = 'publicada') => ({
  valor,
  exibicao: valor === null ? (estado === 'primaria' ? '< 5' : 'x') : String(valor),
  estado,
});

const STATUS_VAZIO = {
  carregado: false,
  importado_em: null,
  arquivos: [],
  total_matriculas: 0,
  total_pessoas: 0,
  periodos: [],
  pasta_sugerida: '',
  pasta_sugerida_existe: false,
  horizon_v2_carregado: true,
  limiar_padrao: 5,
};

const STATUS_CARREGADO = {
  ...STATUS_VAZIO,
  carregado: true,
  importado_em: '2026-12-02T10:00:00Z',
  arquivos: [{ nome_arquivo: 'listagem_2025_1.xlsx', periodo: '2025/1', linhas_lidas: 10, linhas_validas: 10, linhas_rejeitadas: 0, avisos: [] }],
  total_matriculas: 10,
  total_pessoas: 9,
  periodos: ['2025/1'],
};

function view(over = {}) {
  return {
    filtro: 'todas',
    limiar: 5,
    estado: 'ok',
    cobertura: {
      total_bolsistas: 30,
      vinculados: 20,
      ambiguos: 2,
      bolsa_anterior: 5,
      sem_correspondencia: 3,
      percentual_vinculado: 66.7,
      orientacoes_sem_person_id: 4,
    },
    divergencia: cel(7),
    resposta_principal: {
      titulo: 'Bolsistas por condição de cota e sexo',
      colunas: ['Feminino', 'Masculino', 'Não informado'],
      linhas: [
        { rotulo: 'Cotista', celulas: [cel(6), cel(4), cel(0)], total: cel(10) },
        { rotulo: 'Não cotista', celulas: [cel(3), cel(null, 'primaria'), cel(null, 'complementar')], total: cel(8) },
        { rotulo: 'Não informado', celulas: [cel(1), cel(1), cel(0)], total: cel(2) },
      ],
      total_colunas: [cel(10), cel(6), cel(4)],
      total_geral: cel(20),
      insuficiente: false,
    },
    macrocategorias: {
      titulo: 'Bolsistas cotistas por macrocategoria e sexo',
      colunas: ['Feminino', 'Masculino', 'Não informado'],
      linhas: [{ rotulo: 'PPI', celulas: [cel(6), cel(4), cel(0)], total: cel(10) }],
      total_colunas: [cel(6), cel(4), cel(0)],
      total_geral: cel(10),
      insuficiente: false,
    },
    formas_ingresso: {
      titulo: 'Bolsistas por forma de ingresso',
      colunas: ['Total'],
      linhas: [{ rotulo: 'Ampla concorrência', celulas: [], total: cel(12) }],
      total_colunas: [],
      total_geral: cel(20),
      insuficiente: false,
    },
    legenda: ['< 5: menos de 5 pessoas', 'x: suprimido para impedir dedução'],
    ...over,
  };
}

const REVISAO = [
  {
    person_id: 1,
    nome_bolsista: 'Pessoa Fictícia Um',
    situacao: 'ambiguo',
    bolsas: [{ programa: 'PIBIC', patrocinador: 'CNPq', inicio: '2025-03-01', fim: null, remunerada: true, status: 'ativa' }],
    candidatos: 2,
    cursos_candidatos: ['Curso A', 'Curso B'],
    possivel_variacao_nome: true,
  },
];

function rotear({ status = STATUS_CARREGADO, v = view(), revisao = REVISAO, extra = {} } = {}) {
  apiFetchMock.mockImplementation(async (endpoint, options) => {
    if (extra[endpoint]) return extra[endpoint](options);
    if (endpoint === '/listagens-cota/status') return status;
    if (endpoint.startsWith('/listagens-cota/view')) return v;
    if (endpoint.startsWith('/listagens-cota/review')) return revisao;
    throw new Error(`Unexpected endpoint: ${endpoint}`);
  });
}

describe('ListagensCotaPage', () => {
  beforeEach(() => {
    apiFetchMock.mockReset();
    progressCb = null;
  });
  afterEach(() => cleanup());

  describe('importação (US1)', () => {
    it('sem listagens orienta importar e não pede a visão', async () => {
      rotear({ status: STATUS_VAZIO });
      render(<ListagensCotaPage />);
      await waitFor(() => expect(screen.getByText(/Nenhuma listagem importada/i)).toBeDefined());
      expect(apiFetchMock.mock.calls.some(([e]) => e.startsWith('/listagens-cota/view'))).toBe(false);
    });

    it('Escolher pasta e Escolher arquivos chamam o import com selecao', async () => {
      rotear({ status: STATUS_VAZIO, extra: { '/listagens-cota/import': async () => null } });
      render(<ListagensCotaPage />);
      await waitFor(() => screen.getByRole('button', { name: /Escolher pasta/i }));
      fireEvent.click(screen.getByRole('button', { name: /Escolher pasta/i }));
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/import', {
          method: 'POST',
          body: JSON.stringify({ selecao: 'pasta' }),
        })
      );
      fireEvent.click(screen.getByRole('button', { name: /Escolher arquivos/i }));
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/import', {
          method: 'POST',
          body: JSON.stringify({ selecao: 'arquivos' }),
        })
      );
    });

    it('atalho para a pasta sugerida só aparece quando ela existe', async () => {
      rotear({ status: STATUS_VAZIO });
      const { unmount } = render(<ListagensCotaPage />);
      await waitFor(() => screen.getByRole('button', { name: /Escolher pasta/i }));
      expect(screen.queryByRole('button', { name: /Usar pasta sugerida/i })).toBeNull();
      unmount();

      rotear({
        status: { ...STATUS_VAZIO, pasta_sugerida: '/dados-locais/listagens', pasta_sugerida_existe: true },
        extra: { '/listagens-cota/import': async () => null },
      });
      render(<ListagensCotaPage />);
      await waitFor(() => screen.getByRole('button', { name: /Usar pasta sugerida/i }));
      fireEvent.click(screen.getByRole('button', { name: /Usar pasta sugerida/i }));
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/import', {
          method: 'POST',
          body: JSON.stringify({ paths: ['/dados-locais/listagens'] }),
        })
      );
    });

    it('barra de progresso reage ao evento e o resumo aparece ao concluir', async () => {
      let resolver;
      rotear({
        status: STATUS_VAZIO,
        extra: { '/listagens-cota/import': () => new Promise((r) => { resolver = r; }) },
      });
      render(<ListagensCotaPage />);
      await waitFor(() => screen.getByRole('button', { name: /Escolher pasta/i }));
      fireEvent.click(screen.getByRole('button', { name: /Escolher pasta/i }));
      await waitFor(() => expect(progressCb).toBeTypeOf('function'));
      progressCb({ fase: 'lendo', arquivo: 'listagem_2025_1.xlsx', arquivos_feitos: 1, arquivos_total: 4 });
      await waitFor(() => {
        const bar = screen.getByRole('progressbar');
        expect(bar.getAttribute('aria-valuenow')).toBe('25');
      });
      resolver({
        arquivos_lidos: [{ nome_arquivo: 'a.xlsx', periodo: '2025/1', linhas_lidas: 5, linhas_validas: 4, linhas_rejeitadas: 1, avisos: [] }],
        arquivos_rejeitados: [{ nome_arquivo: 'b.xlsx', motivo: 'cabeçalho ausente' }],
        arquivos_ignorados: [{ nome_arquivo: 'c.xlsx', motivo: 'fora do padrão' }],
        arquivos_com_aviso: 2,
        linhas_lidas: 5,
        linhas_validas: 4,
        linhas_rejeitadas: 1,
        rejeicoes_por_motivo: [{ motivo: 'sem nome', quantidade: 1, linhas_exemplo: [{ arquivo: 'a.xlsx', linha: 3 }] }],
        matriculas_unicas: 4,
        pessoas_agrupadas: 3,
        periodos: ['2025/1'],
        formas_nao_catalogadas: ['Forma Nova'],
        substituiu_anterior: false,
        importado_em: '2026-12-02T10:00:00Z',
      });
      const resumo = await screen.findByTestId('listagens-resumo');
      const txt = resumo.textContent;
      expect(txt).toMatch(/1 arquivo\(s\) lido\(s\)/);
      expect(txt).toMatch(/1 rejeitado\(s\)/);
      expect(txt).toMatch(/1 ignorado\(s\)/);
      expect(txt).toMatch(/2 com aviso/);
      expect(txt).toMatch(/sem nome: 1/);
      expect(txt).toMatch(/4 matrículas/);
      expect(txt).toMatch(/3 pessoas/);
      expect(txt).toMatch(/2025\/1/);
      expect(txt).toMatch(/Forma Nova/);
    });

    it('org_unauthorized volta ao gate', async () => {
      const onUnauthorized = vi.fn();
      apiFetchMock.mockImplementation(async () => {
        const e = new Error('Acesso negado');
        e.kind = 'org_unauthorized';
        throw e;
      });
      render(<ListagensCotaPage onUnauthorized={onUnauthorized} />);
      await waitFor(() => expect(onUnauthorized).toHaveBeenCalled());
      expect(onUnauthorized.mock.calls[0][0].kind).toBe('org_unauthorized');
    });
  });

  describe('visão (US3)', () => {
    it('renderiza T1, T2 e T3 com o mesmo renderizador e suprimidas sem barra', async () => {
      rotear();
      render(<ListagensCotaPage />);
      const t1 = await screen.findByTestId('tabela-resposta_principal');
      expect(screen.getByTestId('tabela-macrocategorias')).toBeDefined();
      expect(screen.getByTestId('tabela-formas_ingresso')).toBeDefined();
      expect(within(t1).getByText('Cotista')).toBeDefined();
      // linha com células suprimidas mostra o texto do núcleo e nenhuma barra
      const linhaSup = within(t1).getByText('Não cotista').closest('tr');
      expect(linhaSup.textContent).toContain('< 5');
      expect(linhaSup.textContent).toContain('x');
      expect(within(linhaSup).queryByTestId('barra-empilhada')).toBeNull();
      // linha totalmente publicada tem barra com segmentos só de valores publicados
      const linhaOk = within(t1).getByText('Cotista').closest('tr');
      const barra = within(linhaOk).getByTestId('barra-empilhada');
      expect(barra.querySelectorAll('[data-segmento]').length).toBeGreaterThan(0);
    });

    it('mostra divergência, legenda e cobertura recebidas do núcleo', async () => {
      rotear();
      render(<ListagensCotaPage />);
      const cobertura = await screen.findByTestId('cobertura');
      const t = cobertura.textContent;
      expect(t).toMatch(/20/);
      expect(t).toMatch(/66,7|66\.7/);
      expect(t).toMatch(/Ambíguos/i);
      expect(t).toMatch(/Bolsa anterior/i);
      expect(t).toMatch(/Sem correspondência/i);
      expect(screen.getByTestId('divergencia').textContent).toContain('7');
      expect(screen.getByText('x: suprimido para impedir dedução')).toBeDefined();
      expect(screen.getByText(/4 orientações sem identificação/i)).toBeDefined();
    });

    it('sem_bolsistas orienta importar o pacote Horizon v2', async () => {
      rotear({ v: view({ estado: 'sem_bolsistas' }) });
      render(<ListagensCotaPage />);
      await waitFor(() => expect(screen.getByText(/pacote Horizon v2/i)).toBeDefined());
      expect(screen.queryByTestId('tabela-resposta_principal')).toBeNull();
    });

    it('dados_insuficientes mostra mensagem sem números', async () => {
      const v = view({ estado: 'dados_insuficientes' });
      v.resposta_principal.insuficiente = true;
      for (const l of v.resposta_principal.linhas) {
        l.celulas = l.celulas.map(() => ({ valor: null, exibicao: 'x', estado: 'complementar' }));
        l.total = { valor: null, exibicao: 'x', estado: 'complementar' };
      }
      rotear({ v });
      render(<ListagensCotaPage />);
      await waitFor(() => expect(screen.getByText(/dados insuficientes/i)).toBeDefined());
      expect(screen.queryByTestId('barra-empilhada')).toBeNull();
    });

    it('trocar o filtro Tipo de bolsa refaz a consulta da visão', async () => {
      rotear();
      render(<ListagensCotaPage />);
      await screen.findByTestId('tabela-resposta_principal');
      fireEvent.change(screen.getByLabelText(/Tipo de bolsa/i), { target: { value: 'remunerada' } });
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/view?filtro=remunerada')
      );
    });
  });

  describe('revisão e limpeza (US5)', () => {
    it('seção Revisão consulta com filtro de situação e não mostra matrícula/cota', async () => {
      rotear();
      render(<ListagensCotaPage />);
      await screen.findByTestId('tabela-resposta_principal');
      fireEvent.click(screen.getByRole('button', { name: /Revisão/i }));
      const tabela = await screen.findByTestId('tabela-revisao');
      const t = tabela.textContent;
      expect(t).toContain('Pessoa Fictícia Um');
      expect(t).toMatch(/Ambíguo/i);
      expect(t).toContain('PIBIC');
      expect(t).toContain('Curso A');
      expect(t).toMatch(/possível variação de nome/i);
      expect(tabela.textContent).not.toMatch(/matr[íi]cula|nascimento|cota/i);
      fireEvent.change(screen.getByLabelText(/Situação/i), { target: { value: 'ambiguo' } });
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/review?filtro=todas&situacao=ambiguo')
      );
    });

    it('Limpar dados exige confirmação antes do DELETE e recarrega o status', async () => {
      let limpo = false;
      apiFetchMock.mockImplementation(async (endpoint, options) => {
        if (endpoint === '/listagens-cota/status') return limpo ? STATUS_VAZIO : STATUS_CARREGADO;
        if (endpoint.startsWith('/listagens-cota/view')) return view();
        if (endpoint === '/listagens-cota/data' && options?.method === 'DELETE') {
          limpo = true;
          return { arquivos_removidos: 1, matriculas_removidas: 10, pessoas_removidas: 9 };
        }
        throw new Error(`Unexpected endpoint: ${endpoint}`);
      });
      render(<ListagensCotaPage />);
      await screen.findByTestId('tabela-resposta_principal');
      fireEvent.click(screen.getByRole('button', { name: /Limpar dados importados/i }));
      expect(apiFetchMock.mock.calls.some(([, o]) => o?.method === 'DELETE')).toBe(false);
      fireEvent.click(screen.getByRole('button', { name: /Cancelar/i }));
      expect(apiFetchMock.mock.calls.some(([, o]) => o?.method === 'DELETE')).toBe(false);
      fireEvent.click(screen.getByRole('button', { name: /Limpar dados importados/i }));
      fireEvent.click(screen.getByRole('button', { name: /Confirmar limpeza/i }));
      await waitFor(() =>
        expect(apiFetchMock).toHaveBeenCalledWith('/listagens-cota/data', { method: 'DELETE' })
      );
      await waitFor(() => expect(screen.getByText(/Nenhuma listagem importada/i)).toBeDefined());
    });
  });
});
