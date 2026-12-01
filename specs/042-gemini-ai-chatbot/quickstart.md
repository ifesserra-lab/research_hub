# Quickstart & Validation Guide: Agente de IA Chatbot (Gemini) nas 5 Abas (`042-gemini-ai-chatbot`)

## Pré-requisitos

- Rust stable (`cargo`) e Node.js 20+ (`npm`)
- Chave de API do Google Gemini (obtida em `https://aistudio.google.com/app/apikey`) para uso ao vivo na interface (os testes automatizados utilizam `wiremock` local sem exigir chave real nem rede).

## 1. Executar a Suíte Automatizada de Testes (TDD)

```bash
# 1. Testes unitários e de integração em Rust (incluindo cofre do token Gemini, sanitização de PII, geração de gráficos/imagens e mock da API Gemini)
cd src-tauri && cargo test

# 2. Testes unitários de componentes e rotas IPC no Frontend
cd frontend && npm test

# 3. Build estático do Astro (47 páginas compiladas, incluindo as 5 páginas /assistente)
cd frontend && npm run build
```

## 2. Validar na Aplicação Desktop (`make run`)

```bash
make run
```

1. Faça login e acesse qualquer uma das **5 abas** (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** ou **Egressos — Dados**).
2. Clique em **"🔑 Token Gemini"** no painel do Assistente IA (no Dashboard ou na página **"🤖 Assistente IA"** do menu lateral), cole sua chave `AIza...`, clique em **Salvar token** e em **Testar conexão**.
3. Digite uma pergunta ou pedido visual, por exemplo:
   - *"Quais são os 5 campi com mais iniciativas e gere um gráfico de barras e uma imagem com essas informações"*
   - *"Mostre um resumo das bolsas e crie um gráfico de rosca por programa"*
4. Verifique na resposta do chatbot:
   - A explicação detalhada com os números reais da aba ativa;
   - O gráfico interativo renderizado na conversa com o botão **"📌 Fixar no Dashboard"**;
   - A imagem/infográfico gerada com o botão **"🖼️ Baixar Imagem (PNG)"**.
