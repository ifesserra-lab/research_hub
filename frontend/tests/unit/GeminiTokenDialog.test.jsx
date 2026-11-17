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

import GeminiTokenDialog from '../../src/components/GeminiTokenDialog.jsx';

describe('GeminiTokenDialog (US1)', () => {
  beforeEach(() => {
    mockApiFetch.mockReset();
  });

  afterEach(() => {
    cleanup();
  });

  it('does not render when isOpen is false', () => {
    render(<GeminiTokenDialog isOpen={false} onClose={vi.fn()} />);
    expect(screen.queryByRole('heading', { name: /chave de api google gemini/i })).toBeNull();
  });

  it('renders password input, model selector and save button when open', () => {
    render(<GeminiTokenDialog isOpen={true} onClose={vi.fn()} hasToken={false} />);
    expect(screen.getByRole('heading', { name: /chave de api google gemini/i })).toBeDefined();

    const input = screen.getByLabelText(/chave de api do gemini/i);
    expect(input.getAttribute('type')).toBe('password');
    expect(screen.getByRole('button', { name: /salvar chave/i })).toBeDefined();
  });

  it('saves token and model without displaying raw token anywhere in UI', async () => {
    mockApiFetch.mockResolvedValueOnce({
      has_token: true,
      token_hint: 'abcd',
      model: 'gemini-3.8-flash',
    });
    const onTokenChanged = vi.fn();

    render(
      <GeminiTokenDialog
        isOpen={true}
        onClose={vi.fn()}
        hasToken={false}
        onTokenChanged={onTokenChanged}
      />
    );

    const input = screen.getByLabelText(/chave de api do gemini/i);
    fireEvent.change(input, { target: { value: 'AIzaSy_supersecret12345abcd' } });

    fireEvent.click(screen.getByRole('button', { name: /salvar chave/i }));

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/gemini/token', {
        method: 'POST',
        body: JSON.stringify({
          token: 'AIzaSy_supersecret12345abcd',
          model: 'gemini-3.8-flash',
        }),
      });
    });

    await waitFor(() => {
      expect(screen.getByText(/chave do gemini salva com sucesso/i)).toBeDefined();
    });

    expect(screen.queryByText('AIzaSy_supersecret12345abcd')).toBeNull();
    expect(input.value).toBe('');
    expect(onTokenChanged).toHaveBeenCalled();
  });

  it('updates preferred model without retyping token when hasToken is true', async () => {
    mockApiFetch.mockResolvedValueOnce({
      has_token: true,
      token_hint: 'abcd',
      model: 'gemini-3.5-flash-lite',
    });
    const onTokenChanged = vi.fn();

    render(
      <GeminiTokenDialog
        isOpen={true}
        onClose={vi.fn()}
        hasToken={true}
        tokenHint="abcd"
        model="gemini-3.8-flash"
        onTokenChanged={onTokenChanged}
      />
    );

    const select = screen.getByLabelText(/modelo de ia preferencial/i);
    fireEvent.change(select, { target: { value: 'gemini-3.5-flash-lite' } });

    const saveButton = screen.getByRole('button', { name: /salvar modelo/i });
    expect(saveButton.disabled).toBe(false);
    fireEvent.click(saveButton);

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/gemini/token', {
        method: 'POST',
        body: JSON.stringify({
          token: undefined,
          model: 'gemini-3.5-flash-lite',
        }),
      });
    });

    await waitFor(() => {
      expect(screen.getByText(/modelo preferencial salvo com sucesso/i)).toBeDefined();
    });
    expect(onTokenChanged).toHaveBeenCalled();
  });

  it('tests active token and displays model and status message', async () => {
    mockApiFetch.mockResolvedValueOnce({
      valid: true,
      model: 'gemini-3.8-flash',
      message: 'Chave de API do Gemini válida e conectada com sucesso.',
    });

    render(
      <GeminiTokenDialog
        isOpen={true}
        onClose={vi.fn()}
        hasToken={true}
        tokenHint="abcd"
        model="gemini-3.8-flash"
      />
    );

    expect(screen.getByText(/abcd/)).toBeDefined();

    fireEvent.click(screen.getByRole('button', { name: /testar conexão/i }));

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/gemini/token/test', {
        method: 'POST',
      });
    });

    await waitFor(() => {
      expect(screen.getByText(/chave de api do gemini válida e conectada/i)).toBeDefined();
      expect(screen.getByText(/modelo verificado/i)).toBeDefined();
      expect(screen.getAllByText(/gemini-3.8-flash/i).length).toBeGreaterThan(0);
    });
  });

  it('removes token with confirmation', async () => {
    window.confirm = vi.fn().mockReturnValue(true);
    mockApiFetch.mockResolvedValueOnce(null);
    const onTokenChanged = vi.fn();

    render(
      <GeminiTokenDialog
        isOpen={true}
        onClose={vi.fn()}
        hasToken={true}
        tokenHint="abcd"
        onTokenChanged={onTokenChanged}
      />
    );

    fireEvent.click(screen.getByRole('button', { name: /remover chave/i }));

    expect(window.confirm).toHaveBeenCalled();

    await waitFor(() => {
      expect(mockApiFetch).toHaveBeenCalledWith('/gemini/token', {
        method: 'DELETE',
      });
    });

    await waitFor(() => {
      expect(screen.getByText(/chave removida com sucesso/i)).toBeDefined();
    });

    expect(onTokenChanged).toHaveBeenCalled();
  });

  it('displays typed error on test failure', async () => {
    const error = new Error('Chave de API do Gemini inválida (HTTP 400)');
    error.kind = 'ai_chatbot';

    mockApiFetch.mockRejectedValueOnce(error);

    render(
      <GeminiTokenDialog
        isOpen={true}
        onClose={vi.fn()}
        hasToken={true}
        tokenHint="abcd"
      />
    );

    fireEvent.click(screen.getByRole('button', { name: /testar conexão/i }));

    await waitFor(() => {
      expect(screen.getByText(/chave de api do gemini inválida/i)).toBeDefined();
    });
    expect(screen.getByText(/ai_chatbot/i)).toBeDefined();
  });
});
