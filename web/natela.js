'use strict';
// Aba "Na tela": a sobreposição que aparece por cima do jogo.
const PARTES_NA_TELA = [['esquerdo', 'Analógico esquerdo'], ['direito', 'Analógico direito'], ['gatilhos', 'Gatilhos (LT e RT)']];
let previaLigada = false, esperaTela = null;
function previa() {
  const quer = aba === 'natela' && !document.hidden && !!D?.ajustes.sobrepor.ligado;
  if (quer !== previaLigada) { previaLigada = quer; pedir('sobrepor_previa', quer); }
}
document.addEventListener('visibilitychange', previa);

// As mesmas medidas de motor/tela/src/desenho.rs, em uma tela de 1080 linhas.
const medidaNaTela = s => [252 * s.tamanho, (36 + 122 * s.esquerdo + 122 * s.direito + 50 * s.gatilhos) * s.tamanho];

function natela() {
  const s = D.ajustes.sobrepor;
  const guardar = () => { clearTimeout(esperaTela); esperaTela = setTimeout(() => pedir('ajustar', { sobrepor: s }), 60); };
  const ligar = el('input', { type: 'checkbox', class: 'chave', checked: s.ligado, 'aria-label': 'Mostrar na tela do jogo', onchange: async () => { s.ligado = ligar.checked; clearTimeout(esperaTela); await pedir('ajustar', { sobrepor: s }); previa(); pintar(); } });
  const caixa = el('div', { class: 'mini-caixa', tabIndex: 0, role: 'group', 'aria-label': 'Lugar na tela. Use as setas para mover.' }, el('i'), el('i', { class: 'jogo' }));
  const tela = el('div', { class: 'mini-tela' }, caixa);
  const cantos = [['Alto, à esquerda', 0, 0], ['Alto, no meio', .5, 0], ['Alto, à direita', 1, 0], ['Meio, à esquerda', 0, .5], ['Meio, à direita', 1, .5], ['Baixo, à esquerda', 0, 1], ['Baixo, no meio', .5, 1], ['Baixo, à direita', 1, 1]];
  const botoes = cantos.map(([nome, x, y]) => el('button', { class: 'bt', textContent: nome, onclick: () => { [s.x, s.y] = [x, y]; pintar(); guardar(); } }));
  const partes = PARTES_NA_TELA.map(([k, nome]) => {
    const c = el('input', { type: 'checkbox', class: 'chave', checked: s[k], 'aria-label': nome, onchange: () => {
      s[k] = c.checked;
      if (!PARTES_NA_TELA.some(([p]) => s[p])) { s[k] = c.checked = true; avisar('Deixe pelo menos um para mostrar.', true); }
      pintar(); guardar();
    } });
    return el('div', { class: 'item' }, el('div', {}, el('b', { textContent: nome })), c);
  });
  const barra = (campo, nome, min, max) => {
    const saida = el('output'), r = el('input', { type: 'range', id: 'nt-' + campo, min, max, step: 5, value: Math.round(s[campo] * 100), oninput: () => { s[campo] = r.value / 100; mostrar(); pintar(); guardar(); } });
    const mostrar = () => { saida.textContent = r.value + '%'; r.style.setProperty('--p', (r.value - min) / (max - min) * 100 + '%'); };
    mostrar();
    return el('div', { class: 'regua' }, el('div', { class: 'linha' }, el('label', { htmlFor: r.id, textContent: nome }), saida), r);
  };
  const corpo = el('div', { class: 'bancada natela' }, el('div', {}, tela, el('p', { class: 'sub', textContent: 'Arraste o quadradinho para o lugar que quiser, ou escolha um canto.' }), el('div', { class: 'cantos' }, botoes)),
    el('div', {}, el('h2', { textContent: 'O que mostrar' }), partes, barra('tamanho', 'Tamanho', 60, 200), barra('opacidade', 'Fundo', 20, 100)));

  function pintar() {
    const [l, h] = medidaNaTela(s), L = 1920, H = 1080, M = 14;
    caixa.style.width = l / L * 100 + '%'; caixa.style.height = h / H * 100 + '%';
    caixa.style.left = (M + (L - l - 2 * M) * s.x) / L * 100 + '%'; caixa.style.top = (M + (H - h - 2 * M) * s.y) / H * 100 + '%';
    corpo.classList.toggle('apagado', !s.ligado);
    botoes.forEach((b, i) => b.setAttribute('aria-pressed', String(cantos[i][1] === s.x && cantos[i][2] === s.y)));
  }
  const prender = v => Math.max(0, Math.min(1, v));
  let pego = null;
  caixa.onpointerdown = e => { const c = caixa.getBoundingClientRect(); pego = [e.clientX - c.left, e.clientY - c.top]; caixa.setPointerCapture(e.pointerId); };
  caixa.onpointermove = e => {
    if (!pego) return;
    const t = tela.getBoundingClientRect(), c = caixa.getBoundingClientRect();
    s.x = prender((e.clientX - pego[0] - t.left) / (t.width - c.width)); s.y = prender((e.clientY - pego[1] - t.top) / (t.height - c.height));
    pintar(); guardar();
  };
  caixa.onpointerup = caixa.onpointercancel = () => { pego = null; };
  caixa.onkeydown = e => {
    const p = { ArrowLeft: [-.02, 0], ArrowRight: [.02, 0], ArrowUp: [0, -.02], ArrowDown: [0, .02] }[e.key];
    if (p) { e.preventDefault(); s.x = prender(s.x + p[0]); s.y = prender(s.y + p[1]); pintar(); guardar(); }
  };
  pintar();
  return el('div', { class: 'pagina' },
    el('div', { class: 'cab' }, el('h1', { textContent: 'Na tela' })),
    el('div', { class: 'item ligar' }, el('div', {}, el('b', { textContent: 'Mostrar por cima do jogo' }), el('p', { textContent: 'De um lado, o que sai do seu controle. Do outro, o que o jogo recebe. Dentro do jogo, Ctrl+F8 esconde e mostra.' })), ligar),
    D.tela_cheia && el('div', { class: 'aviso' }, el('p', { textContent: 'Seu Rocket League está em Tela cheia, e assim o Windows não deixa nada aparecer por cima. No jogo, vá em Configurações > Vídeo e escolha Sem borda. A imagem continua ocupando a tela toda.' })),
    corpo);
}
