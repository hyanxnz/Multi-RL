'use strict';
// Aba "Na tela": a sobreposição que aparece por cima do jogo.
const PARTES_NA_TELA = [['esquerdo', N`Analógico esquerdo`], ['direito', N`Analógico direito`], ['gatilhos', N`Gatilhos (LT e RT)`]];
let previaLigada = false, esperaTela = null;
function previa() {
  const quer = aba === 'natela' && !document.hidden && !!D && (D.ajustes.sobrepor.ligado || D.ajustes.sobrepor.controle.ligado);
  if (quer !== previaLigada) { previaLigada = quer; pedir('sobrepor_previa', quer); }
}
document.addEventListener('visibilitychange', previa);

// As mesmas medidas de desenho.rs e pad.rs, em motor/tela/src, em uma tela de 1080 linhas.
const medidaNaTela = s => [252 * s.tamanho, (36 + 122 * s.esquerdo + 122 * s.direito + 50 * s.gatilhos) * s.tamanho];
const EMBAIXO = 62;
const medidaDoControle = c => [216 * c.tamanho, (128 + EMBAIXO * (c.direcional || c.direito)) * c.tamanho];
let qualNaTela = 'deadzone';

const PARTES_DO_CONTROLE = [['direcional', N`Direcional`], ['direito', N`Analógico direito`], ['menu', N`Start e Select`]];
const CORES_DO_CONTROLE = { xbox: ['#30e054', '#ff3a3a', '#4678ff', '#ffe228'], playstation: ['#6ea0ff', '#ff5858', '#ff82cd', '#40e2a0'] };
// O mesmo desenho de pad.rs. Tudo aqui vem de listas fixas, nunca de texto digitado.
function desenhoDoControle(c, t) {
  const ps = c.botoes === 'playstation', cores = t.botoes || CORES_DO_CONTROLE[c.botoes];
  const forma = (tag, cor, forca = .28) => `<${tag} style="${t.cheio ? `fill:${cor};fill-opacity:${forca};stroke:none` : `fill:#0008;stroke:${cor}`}"`;
  const barra = (x, y, l, h, n) => `${forma('rect', t.traco)} x="${x}" y="${y}" width="${l}" height="${h}" rx="3"/>${n ? `<text style="fill:${t.claro}" x="${x + l / 2}" y="${y + 14}">${n}</text>` : ''}`;
  const bola = (x, y) => `${forma('circle', t.traco)} cx="${x}" cy="${y}" r="25"/><circle style="fill:${t.bola};stroke:none" cx="${x}" cy="${y}" r="15"/>`;
  const simbolos = ['M-4-4 4 4M-4 4 4-4', 'M4.800 0A4.800 4.800 0 1 1-4.800 0 4.800 4.800 0 1 1 4.800 0', 'M-4.200-4.200H4.200V4.200H-4.200Z', 'M0-5.400 5 3.400H-5Z'];
  const face = [[174, 109, 'A'], [195, 88, 'B'], [153, 88, 'X'], [174, 67, 'Y']].map(([x, y, n], i) => `${forma('circle', cores[i], .4)} cx="${x}" cy="${y}" r="11"/>` +
    (ps ? `<path transform="translate(${x} ${y})" d="${simbolos[i]}" style="fill:none;stroke:${cores[i]};stroke-width:2"/>` : `<text style="fill:${cores[i]}" x="${x}" y="${y + 5}">${n}</text>`)).join('');
  const n = ps ? ['L2', 'L1', 'R2', 'R1'] : ['LT', 'LB', 'RT', 'RB'];
  return svg(`<svg viewBox="0 0 216 ${128 + EMBAIXO * (c.direcional || c.direito)}" aria-hidden="true">${barra(16, 9, 52, 18, n[0])}${barra(16, 32, 52, 18, n[1])}${barra(148, 9, 52, 18, n[2])}${barra(148, 32, 52, 18, n[3])}${bola(42, 88)}${face}` +
    (c.menu ? barra(82, 83, 18, 10) + barra(112, 83, 18, 10) : '') + (c.direito ? bola(174, 152) : '') +
    (c.direcional ? [[0, -17], [0, 17], [-17, 0], [17, 0]].map(([x, y]) => barra(34.5 + x, 144.5 + y, 15, 15)).join('') : '') + '</svg>');
}

function natela() {
  const s = D.ajustes.sobrepor;
  const guardar = () => { clearTimeout(esperaTela); esperaTela = setTimeout(() => pedir('ajustar', { sobrepor: s }), 60); };
  // As duas sobreposições têm os mesmos campos: ligado, lugar, tamanho e fundo.
  const tipos = {
    deadzone: { nome: T`Deadzone`, dados: s, medida: medidaNaTela, dentro: [el('i'), el('i', { class: 'jogo' })] },
    controle: { nome: T`Controle`, dados: s.controle, medida: medidaDoControle, dentro: [] },
  };
  if (!tipos[qualNaTela].dados.ligado) qualNaTela = Object.keys(tipos).find(k => tipos[k].dados.ligado) || qualNaTela;
  const tela = el('div', { class: 'mini-tela' });
  const prender = v => Math.max(0, Math.min(1, v));
  for (const [k, t] of Object.entries(tipos)) {
    const c = t.dados;
    t.chave = el('input', { type: 'checkbox', class: 'chave', checked: c.ligado, 'aria-label': T`${t.nome} na tela`, onchange: async () => {
      c.ligado = t.chave.checked; clearTimeout(esperaTela);
      if (c.ligado) escolher(k); else { const outra = Object.keys(tipos).find(o => tipos[o].dados.ligado); if (outra) escolher(outra); }
      pintar();
      await pedir('ajustar', { sobrepor: s }); previa();
    } });
    const caixa = t.caixa = el('div', { class: 'mini-caixa ' + k, tabIndex: 0, role: 'group', 'aria-label': T`Lugar: ${t.nome}. Use as setas para mover.` }, t.dentro);
    let pego = null;
    caixa.onfocus = () => { if (qualNaTela !== k) escolher(k); };
    caixa.onpointerdown = e => { escolher(k); const r = caixa.getBoundingClientRect(); pego = [e.clientX - r.left, e.clientY - r.top]; caixa.setPointerCapture(e.pointerId); };
    caixa.onpointermove = e => {
      if (!pego) return;
      const a = tela.getBoundingClientRect(), r = caixa.getBoundingClientRect();
      c.x = prender((e.clientX - pego[0] - a.left) / (a.width - r.width)); c.y = prender((e.clientY - pego[1] - a.top) / (a.height - r.height));
      pintar(); guardar();
    };
    caixa.onpointerup = caixa.onpointercancel = () => { pego = null; };
    caixa.onkeydown = e => {
      const p = { ArrowLeft: [-.02, 0], ArrowRight: [.02, 0], ArrowUp: [0, -.02], ArrowDown: [0, .02] }[e.key];
      if (p) { e.preventDefault(); c.x = prender(c.x + p[0]); c.y = prender(c.y + p[1]); pintar(); guardar(); }
    };
    tela.append(caixa);
  }
  const cantos = [[T`Alto, à esquerda`, 0, 0], [T`Alto, no meio`, .5, 0], [T`Alto, à direita`, 1, 0], [T`Meio, à esquerda`, 0, .5], [T`Meio, à direita`, 1, .5], [T`Baixo, à esquerda`, 0, 1], [T`Baixo, no meio`, .5, 1], [T`Baixo, à direita`, 1, 1]];
  const botoes = cantos.map(([nome, x, y]) => el('button', { class: 'bt', textContent: nome, onclick: () => { Object.assign(tipos[qualNaTela].dados, { x, y }); pintar(); guardar(); } }));
  const temaAtual = () => D.temas.find(t => t.id === s.tema) || D.temas[0];
  const temas = D.temas.map(t => el('button', { class: 'tema', style: `background:${t.fundo};color:${t.claro}`, onclick: () => { s.tema = t.id; pintar(); guardar(); } },
    el('span', {}, [t.traco, t.aceso, t.jogo, t.limite].map(c => el('i', { style: `background:${c}` }))), T(t.nome)));
  const partes = el('div', {}, el('h2', { textContent: T`O que mostrar` }), PARTES_NA_TELA.map(([k, nome]) => {
    const c = el('input', { type: 'checkbox', class: 'chave', checked: s[k], 'aria-label': T(nome), onchange: () => {
      s[k] = c.checked;
      if (!PARTES_NA_TELA.some(([p]) => s[p])) { s[k] = c.checked = true; avisar(T`Deixe pelo menos um para mostrar.`, true); }
      pintar(); guardar();
    } });
    return el('div', { class: 'item' }, el('div', {}, el('b', { textContent: T(nome) })), c);
  }));
  const estilos = [['xbox', 'Xbox'], ['playstation', 'PlayStation']].map(([k, nome]) => el('button', { class: 'bt', textContent: nome, onclick: () => { s.controle.botoes = k; pintar(); guardar(); } }));
  const partesControle = el('div', {}, el('h2', { textContent: T`Botões` }), el('div', { class: 'cantos dois' }, estilos),
    PARTES_DO_CONTROLE.map(([k, nome]) => el('div', { class: 'item' }, el('div', {}, el('b', { textContent: T(nome) })),
      el('input', { type: 'checkbox', class: 'chave', checked: s.controle[k], 'aria-label': T`${T(nome)} no controle`, onchange: e => { s.controle[k] = e.target.checked; pintar(); guardar(); } }))));
  const barra = (campo, nome, min, max) => {
    const saida = el('output'), r = el('input', { type: 'range', id: 'nt-' + campo, min, max, step: 5, oninput: () => { tipos[qualNaTela].dados[campo] = r.value / 100; pintar(); guardar(); } });
    const mostrar = () => { r.value = Math.round(tipos[qualNaTela].dados[campo] * 100); saida.textContent = r.value + '%'; r.style.setProperty('--p', (r.value - min) / (max - min) * 100 + '%'); };
    return [mostrar, el('div', { class: 'regua' }, el('div', { class: 'linha' }, el('label', { htmlFor: r.id, textContent: nome }), saida), r)];
  };
  const barras = [barra('tamanho', T`Tamanho`, 60, 200), barra('opacidade', T`Opacidade do fundo`, 0, 100)];
  const abas = Object.entries(tipos).map(([k, t]) => el('button', { role: 'tab', textContent: t.nome, onclick: () => escolher(k) }));
  const lado = el('div', {}, el('div', { class: 'partes', role: 'tablist', 'aria-label': T`Qual ajustar` }, abas), barras.map(b => b[1]), partes, partesControle);
  const corpo = el('div', { class: 'bancada natela' }, el('div', {}, el('h2', { textContent: T`Tema` }), el('div', { class: 'temas', role: 'group', 'aria-label': T`Tema` }, temas), tela, el('p', { class: 'sub', textContent: T`Arraste para o lugar que quiser, ou escolha um canto.` }), el('div', { class: 'cantos' }, botoes)), lado);
  function escolher(k) { qualNaTela = k; pintar(); }

  function pintar() {
    const L = 1920, H = 1080, M = 14, tema = temaAtual();
    tela.style.setProperty('--tema', tema.fundo); tela.style.setProperty('--claro', tema.claro); tela.style.setProperty('--jogo', tema.jogo);
    tipos.controle.caixa.replaceChildren(desenhoDoControle(s.controle, tema));
    temas.forEach((b, i) => b.setAttribute('aria-pressed', String(D.temas[i] === tema)));
    estilos.forEach((b, i) => b.setAttribute('aria-pressed', String((i === 1) === (s.controle.botoes === 'playstation'))));
    Object.entries(tipos).forEach(([k, { dados: c, medida, caixa }], i) => {
      const [l, h] = medida(c);
      caixa.style.width = l / L * 100 + '%'; caixa.style.height = h / H * 100 + '%';
      caixa.style.left = (M + (L - l - 2 * M) * c.x) / L * 100 + '%'; caixa.style.top = (M + (H - h - 2 * M) * c.y) / H * 100 + '%';
      caixa.style.setProperty('--fundo', c.opacidade * 100 + '%');
      caixa.hidden = !c.ligado;
      caixa.classList.toggle('escolhida', k === qualNaTela);
      abas[i].setAttribute('aria-selected', String(k === qualNaTela));
    });
    const c = tipos[qualNaTela].dados;
    corpo.classList.toggle('apagado', !c.ligado);
    partes.hidden = qualNaTela !== 'deadzone';
    partesControle.hidden = !partes.hidden;
    barras.forEach(([mostrar]) => mostrar());
    aviso.hidden = !D.tela_cheia || D.ajustes.esticar.ligado;
    botoes.forEach((b, i) => b.setAttribute('aria-pressed', String(cantos[i][1] === c.x && cantos[i][2] === c.y)));
  }
  const t = D.ajustes.esticar, lista = D.resolucoes, chave = r => r.largura + 'x' + r.altura;
  const aviso = el('div', { class: 'aviso' }, el('p', { textContent: T`Seu Rocket League está em Tela cheia, e assim o Windows não deixa nada aparecer por cima. Se você joga com a tela esticada, ligue a Tela esticada aqui embaixo. Se não, escolha Sem borda no jogo, em Configurações > Vídeo.` }));
  const resolucao = el('select', { class: 'campo', 'aria-label': T`Resolução da tela esticada`, onchange: () => esticar() },
    [[T`Esticam a imagem`, true], [T`Outras`, false]].map(([nome, estica]) => {
      const destas = lista.filter(r => r.estica === estica);
      return destas.length > 0 && el('optgroup', { label: nome }, destas.map(r => el('option', { value: chave(r), textContent: `${r.largura} x ${r.altura} (${r.hz} Hz)` })));
    }));
  const certa = [t, D.sugestao, { largura: 1440, altura: 1080 }].find(r => r && lista.some(x => chave(x) === chave(r))) || lista.find(r => r.estica) || lista[0];
  if (certa) resolucao.value = chave(certa);
  const ligarEsticada = el('input', { type: 'checkbox', class: 'chave', checked: t.ligado, disabled: !lista.length, 'aria-label': T`Tela esticada`, onchange: () => esticar() });
  async function esticar() {
    const [largura, altura] = resolucao.value.split('x').map(Number), ligado = ligarEsticada.checked;
    const r = await pedir('ajustar', { esticar: { ligado, largura, altura } });
    if (!r.ok) { ligarEsticada.checked = t.ligado; return; }
    Object.assign(t, { ligado, largura, altura });
    pintar();
    if (E.jogo) avisar(T`Vale na próxima vez que você abrir o jogo pelo painel.`);
  }
  pintar();
  const ligar = (titulo, texto, chave) => el('div', { class: 'item ligar' }, el('div', {}, el('b', { textContent: titulo }), el('p', { textContent: texto })), chave);
  return el('div', { class: 'pagina' },
    el('div', { class: 'cab' }, el('h1', { textContent: T`Na tela` }), el('p', { class: 'sub', textContent: T`Aparece por cima do jogo. Dentro dele, Ctrl+F8 esconde e mostra.` })),
    el('div', { class: 'ligar-dois' },
      ligar(T`Deadzone`, T`De um lado, o que sai do seu controle. Do outro, o que o jogo recebe.`, tipos.deadzone.chave),
      ligar(T`Controle`, T`Um controle desenhado, com os botões acendendo quando você aperta.`, tipos.controle.chave)),
    aviso,
    el('div', { class: 'item ligar' }, el('div', {}, el('b', { textContent: T`Tela esticada` }), el('p', { textContent: lista.length ? T`Escolha a resolução em que você joga. Ao abrir o jogo por aqui, ele entra em Sem borda com a tela nessa resolução. No Alt+Tab e ao fechar o jogo, a tela volta ao normal.` : T`Seu monitor não informou outras resoluções.` })), lista.length > 0 && resolucao, ligarEsticada),
    corpo);
}
