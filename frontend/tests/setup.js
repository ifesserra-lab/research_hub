// Node 25+ expõe um `localStorage` global próprio (Web Storage do Node), que só
// funciona com --localstorage-file; sem ele o getter devolve undefined e esconde o
// localStorage do jsdom. Aqui o armazenamento volta a ser o da janela jsdom.
// Em Node 22 (CI) e em arquivos com ambiente node, nada muda.
const dom = globalThis.jsdom;
if (dom) {
  for (const name of ['localStorage', 'sessionStorage']) {
    if (globalThis[name] !== dom.window[name]) {
      Object.defineProperty(globalThis, name, {
        configurable: true,
        enumerable: true,
        get: () => dom.window[name],
      });
    }
  }
}
