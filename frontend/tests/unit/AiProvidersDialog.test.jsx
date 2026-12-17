/**
 * @vitest-environment jsdom
 */
import React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import AiProvidersDialog from '../../src/components/AiProvidersDialog.jsx';
import * as api from '../../src/services/api.js';

vi.mock('../../src/services/api.js', () => ({
  apiFetch: vi.fn(),
}));

const MOCK_STATE = {
  active_provider: 'gemini',
  active_model: 'gemini-3.8-flash',
  providers: [
    {
      id: 'gemini',
      name: 'Google Gemini',
      protocol: 'gemini',
      requires_api_key: true,
      supports_native_image: true,
      is_local: false,
      configured: true,
      token_hint: '1234',
      model: 'gemini-3.8-flash',
      default_models: ['gemini-3.8-flash', 'gemini-3.5-flash-lite'],
      base_url: 'https://generativelanguage.googleapis.com/v1beta',
      custom_label: null,
      docs_url: 'https://aistudio.google.com/app/apikey',
    },
    {
      id: 'openai',
      name: 'OpenAI (ChatGPT)',
      protocol: 'openai_compat',
      requires_api_key: true,
      supports_native_image: true,
      is_local: false,
      configured: false,
      token_hint: null,
      model: 'gpt-4o-mini',
      default_models: ['gpt-4o-mini', 'gpt-4o'],
      base_url: 'https://api.openai.com/v1',
      custom_label: null,
      docs_url: 'https://platform.openai.com/api-keys',
    },
    {
      id: 'opencode',
      name: 'OpenCode Zen',
      protocol: 'openai_compat',
      requires_api_key: true,
      supports_native_image: false,
      is_local: false,
      configured: false,
      token_hint: null,
      model: 'gpt-5-nano',
      default_models: ['gpt-5-nano'],
      base_url: 'https://opencode.ai/zen/v1',
      custom_label: null,
      docs_url: 'https://opencode.ai/zen',
    },
    {
      id: 'custom',
      name: 'Provedor Personalizado',
      protocol: 'openai_compat',
      requires_api_key: false,
      supports_native_image: false,
      is_local: false,
      configured: false,
      token_hint: null,
      model: '',
      default_models: [],
      base_url: '',
      custom_label: null,
      docs_url: '',
    },
  ],
};

describe('AiProvidersDialog', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.apiFetch.mockResolvedValue(MOCK_STATE);
  });

  afterEach(() => {
    cleanup();
  });

  it('lists providers, shows masked hint for configured Gemini, and saves OpenAI', async () => {
    const onChanged = vi.fn();
    render(<AiProvidersDialog isOpen={true} onClose={vi.fn()} onProvidersChanged={onChanged} />);

    expect(await screen.findByText(/Terminação: ••••1234/)).toBeTruthy();
    expect(screen.getByTestId('provider-item-openai')).toBeTruthy();
    expect(screen.getByTestId('provider-item-opencode')).toBeTruthy();
    expect(screen.getByTestId('provider-item-custom')).toBeTruthy();

    fireEvent.click(screen.getByTestId('provider-item-openai'));
    fireEvent.change(screen.getByLabelText(/Chave de API/i), {
      target: { value: 'sk-test-openai-9999' },
    });

    api.apiFetch.mockResolvedValueOnce({
      ...MOCK_STATE,
      active_provider: 'openai',
      active_model: 'gpt-4o-mini',
    });

    fireEvent.click(screen.getByRole('button', { name: /Salvar Provedor/i }));

    await waitFor(() => {
      expect(api.apiFetch).toHaveBeenCalledWith(
        '/ai/providers/save',
        expect.objectContaining({
          method: 'POST',
        })
      );
      expect(onChanged).toHaveBeenCalled();
    });
  });

  it('allows testing connection and shows base_url input for custom provider', async () => {
    render(<AiProvidersDialog isOpen={true} onClose={vi.fn()} />);

    await screen.findByTestId('provider-item-custom');
    fireEvent.click(screen.getByTestId('provider-item-custom'));

    expect(screen.getByLabelText(/URL Base do Serviço/i)).toBeTruthy();
    expect(screen.getByLabelText(/Nome de exibição/i)).toBeTruthy();

    fireEvent.click(screen.getByTestId('provider-item-gemini'));
    api.apiFetch.mockResolvedValueOnce({
      ok: true,
      provider_id: 'gemini',
      model: 'gemini-3.8-flash',
      message: 'Conexão com Google Gemini verificada com sucesso!',
    });

    fireEvent.click(screen.getByRole('button', { name: /Testar Conexão/i }));
    expect(await screen.findByText(/Conexão com Google Gemini verificada com sucesso/i)).toBeTruthy();
  });
});
