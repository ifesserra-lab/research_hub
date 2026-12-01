import { useCallback, useRef } from 'react';

// SEP-031 — regras de listagem compartilhadas pelas telas de tabela
// (EntityPage, SrcAcoesPage, EgressosTablesPage, EgressosDadosTablesPage).
// São regras de exibição, não de negócio: o núcleo Rust continua dono dos dados.

/**
 * B-05: devolve `begin()`, que marca o início de uma consulta e retorna
 * `isCurrent()`. Só a consulta mais recente deve chegar à tela; uma resposta
 * antiga que chega depois (outra busca, aba, página ou ordenação) é descartada.
 */
export function useLatestRequest() {
  const latest = useRef(0);
  return useCallback(() => {
    const id = ++latest.current;
    return () => id === latest.current;
  }, []);
}

/**
 * B-02: deslocamento da última página válida para `total` registros, ou `null`
 * quando `offset` já é válido. Uma página vazia além do fim (ex.: depois de
 * excluir o último registro dela) deve recuar para esse deslocamento.
 */
export function clampedOffset({ offset, total, limit, itemCount }) {
  const last = Math.max(0, Math.ceil(total / limit) - 1) * limit;
  return itemCount === 0 && offset > last ? last : null;
}
