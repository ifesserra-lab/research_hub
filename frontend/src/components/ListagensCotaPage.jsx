import React, { useState, useEffect, useCallback, useRef } from 'react';
import { apiFetch, onListagensCotaImportProgress } from '../services/api.js';

// SEP-043: apresentação pura. Nenhuma regra de cota, normalização, cruzamento ou
// supressão vive aqui: o núcleo Rust entrega CotaSexoView pronta e esta página só a desenha.

const FILTROS = [
  { value: 'todas', label: 'Todas' },
  { value: 'remunerada', label: 'Remunerada' },
  { value: 'voluntaria', label: 'Voluntária' },
];

const SITUACOES = [
  { value: '', label: 'Todas' },
  { value: 'ambiguo', label: 'Ambíguo' },
  { value: 'bolsa_anterior', label: 'Bolsa anterior' },
  { value: 'sem_correspondencia', label: 'Sem correspondência' },
];

const ROTULO_SITUACAO = Object.fromEntries(SITUACOES.filter((s) => s.value).map((s) => [s.value, s.label]));

const COR_SEGMENTO = ['bg-rose-400', 'bg-sky-500', 'bg-slate-400'];

function fmt(n) {
  return Number(n ?? 0).toLocaleString('pt-BR');
}

function BarraEmpilhada({ celulas }) {
  // Só desenha quando todas as células da linha são publicadas (valor presente).
  if (!celulas.length || celulas.some((c) => c.valor === null || c.valor === undefined)) return null;
  const soma = celulas.reduce((acc, c) => acc + c.valor, 0);
  if (soma <= 0) return null;
  return (
    <div data-testid="barra-empilhada" className="flex h-2.5 w-full min-w-[80px] rounded overflow-hidden bg-slate-100">
      {celulas.map((c, i) =>
        c.valor > 0 ? (
          <div
            key={i}
            data-segmento={i}
            className={COR_SEGMENTO[i % COR_SEGMENTO.length]}
            style={{ width: `${(c.valor / soma) * 100}%` }}
          />
        ) : null
      )}
    </div>
  );
}

function TabelaAgregada({ id, tabela, comBarras = false }) {
  const temCelulas = tabela.linhas.some((l) => l.celulas.length > 0);
  return (
    <section
      data-testid={`tabela-${id}`}
      className="bg-white border border-slate-200 rounded-xl shadow-sm p-5"
    >
      <h3 className="text-sm font-semibold text-slate-800 mb-3">{tabela.titulo}</h3>
      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="text-left text-xs text-slate-500 border-b border-slate-200">
              <th className="py-1.5 pr-3 font-medium">Categoria</th>
              {tabela.colunas.map((c) => (
                <th key={c} className="py-1.5 px-2 font-medium text-right">{c}</th>
              ))}
              {temCelulas && <th className="py-1.5 px-2 font-medium text-right">Total</th>}
              {comBarras && <th className="py-1.5 pl-3 font-medium">Distribuição</th>}
            </tr>
          </thead>
          <tbody>
            {tabela.linhas.map((l) => (
              <tr key={l.rotulo} className="border-b border-slate-100">
                <td className="py-1.5 pr-3 text-slate-700">{l.rotulo}</td>
                {l.celulas.map((c, i) => (
                  <td key={i} className="py-1.5 px-2 text-right font-mono tabular-nums">{c.exibicao}</td>
                ))}
                <td className="py-1.5 px-2 text-right font-mono tabular-nums font-semibold">
                  {l.total.exibicao}
                </td>
                {comBarras && (
                  <td className="py-1.5 pl-3">
                    <BarraEmpilhada celulas={l.celulas} />
                  </td>
                )}
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr className="text-slate-800 font-semibold">
              <td className="py-1.5 pr-3">Total</td>
              {tabela.total_colunas.map((c, i) => (
                <td key={i} className="py-1.5 px-2 text-right font-mono tabular-nums">{c.exibicao}</td>
              ))}
              <td className="py-1.5 px-2 text-right font-mono tabular-nums">{tabela.total_geral.exibicao}</td>
              {comBarras && <td />}
            </tr>
          </tfoot>
        </table>
      </div>
    </section>
  );
}

function Cartao({ rotulo, valor, destaque = false }) {
  return (
    <div className={`rounded-lg p-3 border ${destaque ? 'bg-emerald-50 border-emerald-200' : 'bg-slate-50 border-slate-100'}`}>
      <dt className="text-xs text-slate-500">{rotulo}</dt>
      <dd className="text-lg font-bold text-slate-800 tabular-nums">{valor}</dd>
    </div>
  );
}

function ResumoImportacao({ resumo }) {
  return (
    <div data-testid="listagens-resumo" className="p-4 rounded-lg border border-emerald-200 bg-emerald-50 text-sm text-slate-700 space-y-1.5">
      <p className="font-semibold text-emerald-800">Importação concluída</p>
      <p>
        {resumo.arquivos_lidos.length} arquivo(s) lido(s), {resumo.arquivos_rejeitados.length} rejeitado(s),{' '}
        {resumo.arquivos_ignorados.length} ignorado(s), {resumo.arquivos_com_aviso} com aviso.
      </p>
      <p>
        {fmt(resumo.linhas_lidas)} linhas lidas, {fmt(resumo.linhas_validas)} válidas, {fmt(resumo.linhas_rejeitadas)} rejeitadas
        {resumo.rejeicoes_por_motivo.length > 0 && (
          <>
            {' ('}
            {resumo.rejeicoes_por_motivo.map((m) => `${m.motivo}: ${m.quantidade}`).join('; ')}
            {')'}
          </>
        )}
        .
      </p>
      <p>
        {fmt(resumo.matriculas_unicas)} matrículas únicas, {fmt(resumo.pessoas_agrupadas)} pessoas agrupadas. Períodos:{' '}
        {resumo.periodos.join(', ') || '—'}.
      </p>
      {resumo.arquivos_rejeitados.length > 0 && (
        <ul className="list-disc list-inside text-xs">
          {resumo.arquivos_rejeitados.map((a) => (
            <li key={a.nome_arquivo}>Rejeitado {a.nome_arquivo}: {a.motivo}</li>
          ))}
        </ul>
      )}
      {resumo.arquivos_ignorados.length > 0 && (
        <ul className="list-disc list-inside text-xs">
          {resumo.arquivos_ignorados.map((a) => (
            <li key={a.nome_arquivo}>Ignorado {a.nome_arquivo}: {a.motivo}</li>
          ))}
        </ul>
      )}
      {resumo.formas_nao_catalogadas.length > 0 && (
        <p className="text-xs text-amber-800">
          Formas de ingresso não catalogadas: {resumo.formas_nao_catalogadas.join(', ')}.
        </p>
      )}
    </div>
  );
}

function TabelaRevisao({ itens }) {
  if (itens.length === 0) {
    return <p className="text-sm text-slate-500">Nenhum bolsista nesta situação.</p>;
  }
  return (
    <div className="overflow-x-auto">
      <table data-testid="tabela-revisao" className="w-full text-sm">
        <thead>
          <tr className="text-left text-xs text-slate-500 border-b border-slate-200">
            <th className="py-1.5 pr-3 font-medium">Bolsista</th>
            <th className="py-1.5 px-2 font-medium">Situação</th>
            <th className="py-1.5 px-2 font-medium">Bolsas</th>
            <th className="py-1.5 px-2 font-medium text-right">Candidatos</th>
            <th className="py-1.5 px-2 font-medium">Cursos</th>
            <th className="py-1.5 pl-2 font-medium" />
          </tr>
        </thead>
        <tbody>
          {itens.map((it) => (
            <tr key={it.person_id} className="border-b border-slate-100 align-top">
              <td className="py-1.5 pr-3 text-slate-800">{it.nome_bolsista}</td>
              <td className="py-1.5 px-2">{ROTULO_SITUACAO[it.situacao] || it.situacao}</td>
              <td className="py-1.5 px-2 text-xs">
                {it.bolsas.map((b, i) => (
                  <div key={i}>
                    {b.programa} ({b.patrocinador}) {b.inicio || '?'} – {b.fim || 'atual'}
                  </div>
                ))}
              </td>
              <td className="py-1.5 px-2 text-right tabular-nums">{it.candidatos || '—'}</td>
              <td className="py-1.5 px-2 text-xs">{it.cursos_candidatos.join('; ') || '—'}</td>
              <td className="py-1.5 pl-2">
                {it.possivel_variacao_nome && (
                  <span className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-amber-100 text-amber-800 border border-amber-200">
                    possível variação de nome
                  </span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function ListagensCotaPage({ onUnauthorized = null }) {
  const [status, setStatus] = useState(null);
  const [view, setView] = useState(null);
  const [filtro, setFiltro] = useState('todas');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState(null);
  const [resumo, setResumo] = useState(null);
  const [error, setError] = useState(null);
  const [revisaoAberta, setRevisaoAberta] = useState(false);
  const [situacao, setSituacao] = useState('');
  const [revisao, setRevisao] = useState(null);
  const [confirmandoLimpeza, setConfirmandoLimpeza] = useState(false);
  const [mensagem, setMensagem] = useState(null);
  const unauthRef = useRef(onUnauthorized);
  unauthRef.current = onUnauthorized;

  const tratarErro = useCallback((err) => {
    if (err?.kind === 'org_unauthorized' && unauthRef.current) {
      unauthRef.current(err);
      return;
    }
    setError(err?.message || 'Falha inesperada.');
  }, []);

  const carregarVisao = useCallback(
    async (f) => {
      try {
        const v = await apiFetch(f === 'todas' ? '/listagens-cota/view' : `/listagens-cota/view?filtro=${f}`);
        setView(v);
      } catch (err) {
        tratarErro(err);
      }
    },
    [tratarErro]
  );

  const carregarTudo = useCallback(
    async (f) => {
      try {
        const st = await apiFetch('/listagens-cota/status');
        setStatus(st);
        if (st?.carregado) {
          await carregarVisao(f);
        } else {
          setView(null);
        }
      } catch (err) {
        tratarErro(err);
      } finally {
        setLoading(false);
      }
    },
    [carregarVisao, tratarErro]
  );

  useEffect(() => {
    carregarTudo('todas');
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    let off = null;
    let cancelado = false;
    const p = onListagensCotaImportProgress((payload) => setProgress(payload));
    if (p && typeof p.then === 'function') {
      p.then((fn) => {
        if (cancelado && typeof fn === 'function') fn();
        else off = fn;
      });
    }
    return () => {
      cancelado = true;
      if (typeof off === 'function') off();
    };
  }, []);

  const carregarRevisao = useCallback(
    async (f, s) => {
      try {
        const qs = `filtro=${f}${s ? `&situacao=${s}` : ''}`;
        setRevisao(await apiFetch(`/listagens-cota/review?${qs}`));
      } catch (err) {
        tratarErro(err);
      }
    },
    [tratarErro]
  );

  async function importar(corpo) {
    setBusy(true);
    setError(null);
    setMensagem(null);
    setProgress(null);
    setResumo(null);
    try {
      const r = await apiFetch('/listagens-cota/import', {
        method: 'POST',
        body: JSON.stringify(corpo),
      });
      if (r) {
        setResumo(r);
        await carregarTudo(filtro);
        if (revisaoAberta) await carregarRevisao(filtro, situacao);
      }
    } catch (err) {
      tratarErro(err);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  function trocarFiltro(f) {
    setFiltro(f);
    carregarVisao(f);
    if (revisaoAberta) carregarRevisao(f, situacao);
  }

  function alternarRevisao() {
    const abrir = !revisaoAberta;
    setRevisaoAberta(abrir);
    if (abrir) carregarRevisao(filtro, situacao);
  }

  function trocarSituacao(s) {
    setSituacao(s);
    carregarRevisao(filtro, s);
  }

  async function limpar() {
    setBusy(true);
    setError(null);
    try {
      const r = await apiFetch('/listagens-cota/data', { method: 'DELETE' });
      setConfirmandoLimpeza(false);
      setResumo(null);
      setRevisao(null);
      setRevisaoAberta(false);
      setMensagem(
        `Dados removidos: ${fmt(r?.arquivos_removidos)} arquivo(s), ${fmt(r?.matriculas_removidas)} matrícula(s), ${fmt(r?.pessoas_removidas)} pessoa(s).`
      );
      await carregarTudo('todas');
      setFiltro('todas');
    } catch (err) {
      tratarErro(err);
    } finally {
      setBusy(false);
    }
  }

  if (loading) {
    return <p className="text-sm text-slate-500">Carregando listagens…</p>;
  }

  const pct =
    progress && progress.arquivos_total > 0
      ? Math.round((progress.arquivos_feitos / progress.arquivos_total) * 100)
      : 0;

  return (
    <div className="space-y-6">
      {error && (
        <div role="alert" className="p-3 rounded-lg bg-rose-50 border border-rose-200 text-xs text-rose-800">
          {error}
        </div>
      )}
      {mensagem && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-xs text-emerald-800">
          {mensagem}
        </div>
      )}

      <section className="bg-white border border-slate-200 rounded-xl shadow-sm p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold text-slate-800">Listagens de matrícula</h3>
          {status?.carregado && (
            <span className="text-xs text-slate-500">
              {fmt(status.total_matriculas)} matrículas · {fmt(status.total_pessoas)} pessoas · períodos:{' '}
              {status.periodos.join(', ')}
            </span>
          )}
        </div>
        {!status?.carregado && (
          <p className="text-sm text-slate-600">
            Nenhuma listagem importada. Escolha a pasta (ou os arquivos .xlsx) com as listagens de
            matrícula; os dados ficam apenas nesta máquina.
          </p>
        )}
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => importar({ selecao: 'pasta' })}
            className="px-3 py-1.5 bg-slate-900 hover:bg-slate-800 disabled:bg-slate-400 text-white text-xs font-semibold rounded-lg"
          >
            Escolher pasta
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => importar({ selecao: 'arquivos' })}
            className="px-3 py-1.5 bg-slate-100 hover:bg-slate-200 disabled:opacity-50 text-slate-800 border border-slate-200 text-xs font-semibold rounded-lg"
          >
            Escolher arquivos
          </button>
          {status?.pasta_sugerida_existe && (
            <button
              type="button"
              disabled={busy}
              title={status.pasta_sugerida}
              onClick={() => importar({ paths: [status.pasta_sugerida] })}
              className="px-3 py-1.5 bg-sky-50 hover:bg-sky-100 disabled:opacity-50 text-sky-800 border border-sky-200 text-xs font-semibold rounded-lg"
            >
              Usar pasta sugerida
            </button>
          )}
        </div>
        {busy && progress && (
          <div className="space-y-1">
            <div
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={pct}
              className="h-2 w-full bg-slate-100 rounded overflow-hidden"
            >
              <div className="h-full bg-sky-500" style={{ width: `${pct}%` }} />
            </div>
            <p className="text-xs text-slate-500">
              {progress.fase}
              {progress.arquivo ? ` — ${progress.arquivo}` : ''} ({progress.arquivos_feitos}/{progress.arquivos_total})
            </p>
          </div>
        )}
        {resumo && <ResumoImportacao resumo={resumo} />}
      </section>

      {status?.carregado && view && (
        <>
          <div className="flex items-center gap-2">
            <label htmlFor="listagens-filtro" className="text-sm font-medium text-slate-700">
              Tipo de bolsa
            </label>
            <select
              id="listagens-filtro"
              value={filtro}
              onChange={(e) => trocarFiltro(e.target.value)}
              className="px-2.5 py-1.5 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {FILTROS.map((f) => (
                <option key={f.value} value={f.value}>{f.label}</option>
              ))}
            </select>
          </div>

          {view.estado === 'sem_bolsistas' && (
            <div className="p-4 rounded-lg bg-amber-50 border border-amber-200 text-sm text-amber-900">
              Nenhum bolsista encontrado. Importe o pacote Horizon v2 (aba Horizon v2, controle de dados)
              para cruzar as bolsas com as listagens.
            </div>
          )}

          {view.estado === 'sem_listagens' && (
            <div className="p-4 rounded-lg bg-amber-50 border border-amber-200 text-sm text-amber-900">
              Nenhuma listagem importada. Importe as listagens de matrícula acima.
            </div>
          )}

          {view.estado === 'dados_insuficientes' && (
            <div className="p-4 rounded-lg bg-amber-50 border border-amber-200 text-sm text-amber-900">
              Dados insuficientes: o número de bolsistas vinculados é pequeno demais para publicar
              contagens sem expor pessoas. Nenhum número é exibido neste recorte.
            </div>
          )}

          {(view.estado === 'ok' || view.estado === 'dados_insuficientes') && (
            <>
              <dl data-testid="cobertura" className="grid grid-cols-2 md:grid-cols-5 gap-3">
                <Cartao rotulo="Total de bolsistas" valor={fmt(view.cobertura.total_bolsistas)} />
                <Cartao
                  rotulo="Vinculados"
                  valor={`${fmt(view.cobertura.vinculados)} (${view.cobertura.percentual_vinculado.toLocaleString('pt-BR', { maximumFractionDigits: 1 })}%)`}
                  destaque
                />
                <Cartao rotulo="Ambíguos" valor={fmt(view.cobertura.ambiguos)} />
                <Cartao rotulo="Bolsa anterior" valor={fmt(view.cobertura.bolsa_anterior)} />
                <Cartao rotulo="Sem correspondência" valor={fmt(view.cobertura.sem_correspondencia)} />
              </dl>
              {view.cobertura.orientacoes_sem_person_id > 0 && (
                <p className="text-xs text-amber-800">
                  {fmt(view.cobertura.orientacoes_sem_person_id)} orientações sem identificação de pessoa
                  ficaram fora do cruzamento.
                </p>
              )}
            </>
          )}

          {view.estado === 'ok' && (
            <>
              <TabelaAgregada id="resposta_principal" tabela={view.resposta_principal} comBarras />
              <TabelaAgregada id="macrocategorias" tabela={view.macrocategorias} />
              <TabelaAgregada id="formas_ingresso" tabela={view.formas_ingresso} />
              <p data-testid="divergencia" className="text-sm text-slate-700">
                Divergência Cota × Forma de ingresso:{' '}
                <span className="font-mono font-semibold">{view.divergencia.exibicao}</span>
              </p>
              <ul className="text-xs text-slate-500 list-disc list-inside">
                {view.legenda.map((l) => (
                  <li key={l}>{l}</li>
                ))}
              </ul>
            </>
          )}
        </>
      )}

      {status?.carregado && (
        <section className="bg-white border border-slate-200 rounded-xl shadow-sm p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              aria-expanded={revisaoAberta}
              onClick={alternarRevisao}
              className="text-sm font-semibold text-slate-800 hover:text-slate-950"
            >
              {revisaoAberta ? '▾' : '▸'} Revisão
            </button>
            {!confirmandoLimpeza && (
              <button
                type="button"
                disabled={busy}
                onClick={() => setConfirmandoLimpeza(true)}
                className="px-3 py-1.5 bg-rose-50 hover:bg-rose-100 text-rose-700 border border-rose-200 text-xs font-semibold rounded-lg disabled:opacity-50"
              >
                Limpar dados importados
              </button>
            )}
          </div>

          {confirmandoLimpeza && (
            <div role="alertdialog" className="p-3 rounded-lg bg-rose-50 border border-rose-200 text-sm text-rose-900 space-y-2">
              <p>
                Isto apaga todas as listagens importadas deste computador (arquivos, matrículas e pessoas).
                Os bolsistas do Horizon v2 não são afetados. Deseja continuar?
              </p>
              <div className="flex gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={limpar}
                  className="px-3 py-1.5 bg-rose-600 hover:bg-rose-700 text-white text-xs font-semibold rounded-lg disabled:opacity-50"
                >
                  Confirmar limpeza
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmandoLimpeza(false)}
                  className="px-3 py-1.5 bg-white border border-slate-300 text-slate-700 text-xs font-semibold rounded-lg"
                >
                  Cancelar
                </button>
              </div>
            </div>
          )}

          {revisaoAberta && (
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <label htmlFor="listagens-situacao" className="text-sm font-medium text-slate-700">
                  Situação
                </label>
                <select
                  id="listagens-situacao"
                  value={situacao}
                  onChange={(e) => trocarSituacao(e.target.value)}
                  className="px-2.5 py-1.5 border border-slate-300 rounded-lg text-sm bg-white"
                >
                  {SITUACOES.map((s) => (
                    <option key={s.value} value={s.value}>{s.label}</option>
                  ))}
                </select>
              </div>
              {revisao ? <TabelaRevisao itens={revisao} /> : <p className="text-sm text-slate-500">Carregando…</p>}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
