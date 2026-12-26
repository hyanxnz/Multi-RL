'use strict';
const MAX = 32767;
// Valores que a Steam usa quando nada foi escolhido. O motor próprio usa os mesmos.
const PADRAO = { interna: 0, externa: 28000, anti: 0, inicio: 1000, fim: 32000 };
// A Steam mostra 32000 como 100%.
const CEM = 32000, emPorcento = v => Math.min(100, v / CEM * 100).toLocaleString(local(), { maximumFractionDigits: 1 }) + '%';
const FORMAS_COM_AJUSTE = ['cross', 'circle', 'square'];
// Sem interna e com a externa em 32000 ou mais, a Steam desliga a deadzone inteira.
const desligada = a => !(a.interna ?? 0) && (a.externa ?? PADRAO.externa) >= CEM;
const semEfeito = a => FORMAS_COM_AJUSTE.includes(a.forma) && desligada(a) && !a.anti;

// A mesma conta de motor/motor/src/conta.rs, em escala de -1 a 1.
function simular(a, x, y) {
  if (!FORMAS_COM_AJUSTE.includes(a.forma) || semEfeito(a)) return [x, y];
  const i = (a.interna ?? 0) / MAX, an = (a.anti || 0) / MAX;
  let e = Math.max((a.externa ?? PADRAO.externa) / MAX, i + .0001);
  if (desligada(a)) e = 1;
  const curso = v => v <= 0 ? 0 : Math.max(0, Math.min(1, ((v - i) + an * (1 - v)) / (e - i)));
  if (a.forma === 'circle') {
    const r = Math.hypot(x, y), f = r ? curso(r) / r : 0;
    return [x * f, y * f];
  }
  const cx = Math.sign(x) * curso(Math.abs(x)), cy = Math.sign(y) * curso(Math.abs(y));
  if (a.forma === 'cross' || desligada(a)) return [cx, cy];
  const ax = Math.abs(cx), ay = Math.abs(cy), r = Math.hypot(cx, cy), maior = Math.max(ax, ay);
  const menor = maior ? r * Math.atan(Math.min(ax, ay) / maior) / (Math.PI / 4) : 0;
  const [sx, sy] = ax >= ay ? [r, menor] : [menor, r];
  return [Math.sign(cx) * Math.min(1, sx), Math.sign(cy) * Math.min(1, sy)];
}
function simularGatilho(g, v) {
  if (v >= 243 / 255) return 1;
  const i = (g.inicio ?? PADRAO.inicio) / MAX, f = Math.max((g.fim ?? PADRAO.fim) / MAX, i + .0001);
  return Math.max(0, Math.min(1, (v - i) / (f - i)));
}

function desenharForma(c, s, a) {
  const m = s / 2, R = m * .86, i = (a.interna ?? 0) / MAX * R, e = (a.externa ?? PADRAO.externa) / MAX * R;
  const cor = '#ff7a1a';
  c.lineWidth = Math.max(1.5, s / 170);
  c.strokeStyle = cor;
  if (!i) { /* sem parte morta para desenhar */ } else if (a.forma === 'cross' || a.forma === 'square') {
    c.fillStyle = '#ff7a1a40';
    c.fillRect(m - R, m - i, 2 * R, 2 * i); c.fillRect(m - i, m - R, 2 * i, 2 * R);
    c.strokeRect(m - i, m - i, 2 * i, 2 * i);
  } else if (a.forma === 'circle') {
    c.fillStyle = '#ff7a1a66'; c.beginPath(); c.arc(m, m, i, 0, 7); c.fill(); c.stroke();
  }
  if (['cross', 'circle', 'square'].includes(a.forma)) {
    c.strokeStyle = '#1f8bff';
    if (a.forma === 'circle') { c.beginPath(); c.arc(m, m, e, 0, 7); c.stroke(); } else c.strokeRect(m - e, m - e, 2 * e, 2 * e);
  }
}

// `rastro` guarda por onde o jogo viu o analógico passar. `pronto`: x e y já são o que o jogo recebe.
function desenharAnalogico(tela, a, x, y, rastro, pronto) {
  const s = Math.round(tela.clientWidth * devicePixelRatio);
  if (tela.width !== s) tela.width = tela.height = s;
  const c = tela.getContext('2d'), m = s / 2, R = m * .86;
  c.clearRect(0, 0, s, s);
  c.fillStyle = '#17224c'; c.beginPath(); c.arc(m, m, R, 0, 7); c.fill();
  c.strokeStyle = '#33447f'; c.lineWidth = 1.5;
  c.beginPath(); c.moveTo(m - R, m); c.lineTo(m + R, m); c.moveTo(m, m - R); c.lineTo(m, m + R); c.stroke();
  desenharForma(c, s, a);
  const saida = pronto ? [x, y] : simular(a, x, y), em = v => m + v * R;
  const ultimo = rastro[rastro.length - 1];
  if (!ultimo || Math.hypot(ultimo[0] - saida[0], ultimo[1] - saida[1]) > .004) rastro.push([...saida]); else rastro.shift();
  if (rastro.length > 45) rastro.shift();
  c.lineCap = 'round'; c.strokeStyle = '#fff';
  for (let k = 1; k < rastro.length; k++) {
    c.globalAlpha = k / rastro.length * .6; c.lineWidth = s / 90 * k / rastro.length + 1;
    c.beginPath(); c.moveTo(em(rastro[k - 1][0]), em(rastro[k - 1][1])); c.lineTo(em(rastro[k][0]), em(rastro[k][1])); c.stroke();
  }
  c.globalAlpha = 1;
  if (!pronto) {
    c.strokeStyle = '#ff7a1a'; c.lineWidth = s / 130;
    c.beginPath(); c.moveTo(em(x), em(y)); c.lineTo(em(saida[0]), em(saida[1])); c.stroke();
    c.beginPath(); c.arc(em(x), em(y), s / 24, 0, 7); c.lineWidth = s / 90; c.stroke();
  }
  c.beginPath(); c.arc(em(saida[0]), em(saida[1]), s / 38, 0, 7); c.fillStyle = '#fff'; c.fill();
  return saida;
}

function oQueAcontece(a, x, y, saida) {
  const parado = v => Math.abs(v) < .005;
  if (Math.hypot(x, y) < .01) return ['', T`Analógico solto`];
  if (parado(saida[0]) && parado(saida[1])) return ['morta', T`Na deadzone: o jogo não recebe nada`];
  if (parado(saida[0]) && !parado(x)) return ['morta', T`O desvio para o lado foi ignorado`];
  if (parado(saida[1]) && !parado(y)) return ['morta', T`O desvio para cima ou baixo foi ignorado`];
  if (Math.max(Math.abs(saida[0]), Math.abs(saida[1])) > .995 || Math.hypot(...saida) > .995) return ['cheio', T`No máximo: o jogo recebe 100%`];
  return ['vivo', T`O jogo está recebendo o movimento`];
}

// Controle desenhado, que repete o que a pessoa faz.
const PAD = (() => {
  const bola = (n, x, y, cor) => `<g data-p="${n}"><circle cx="${x}" cy="${y}" r="9.5"/><text x="${x}" y="${y + 4.2}" fill="${cor}">${n}</text></g>`;
  const eixo = (l, x, y) => `<g data-eixo="${l}"><circle class="base" cx="${x}" cy="${y}" r="21"/><circle class="topo" cx="${x}" cy="${y}" r="14"/></g>`;
  const cruz = (n, d) => `<path data-p="${n}" d="${d}"/>`;
  return `<svg class="pad" viewBox="0 0 300 200" aria-hidden="true">
<g class="gatilho"><rect x="58" y="4" width="46" height="20" rx="6"/><rect x="196" y="4" width="46" height="20" rx="6"/><rect data-g="0" x="58" y="4" width="0" height="20" rx="6"/><rect data-g="1" x="196" y="4" width="0" height="20" rx="6"/><text x="81" y="18">LT</text><text x="219" y="18">RT</text></g>
<path data-p="LB" d="M50 42q4-13 20-13h36v13z"/><path data-p="RB" d="M250 42q-4-13-20-13h-36v13z"/>
<path class="corpo" d="M78 36h144c28 0 42 14 50 46l18 72c6 26-20 40-38 20l-26-32H74l-26 32c-18 20-44 6-38-20l18-72c8-32 22-46 50-46z"/>
${eixo('esquerdo', 82, 80)}${eixo('direito', 187, 122)}
<g class="cruz">${cruz('CIMA', 'M106 104h13v13h-13z')}${cruz('BAIXO', 'M106 130h13v13h-13z')}${cruz('ESQUERDA', 'M93 117h13v13H93z')}${cruz('DIREITA', 'M119 117h13v13h-13z')}<path d="M106 117h13v13h-13z"/></g>
<rect data-p="SELECT" x="122" y="74" width="16" height="9" rx="4.5"/><rect data-p="START" x="162" y="74" width="16" height="9" rx="4.5"/>
${bola('Y', 222, 58, '#ffd23f')}${bola('X', 201, 79, '#5aa9ff')}${bola('B', 243, 79, '#ff6b6b')}${bola('A', 222, 100, '#5be08a')}</svg>`;
})();
function moverPad(pad, e, alvo) {
  [['esquerdo', 0, 'L3'], ['direito', 2, 'R3']].forEach(([l, k, clique]) => {
    const g = pad.querySelector(`[data-eixo=${l}]`);
    g.lastElementChild.setAttribute('transform', `translate(${e.eixos[k] * 11} ${e.eixos[k + 1] * 11})`);
    g.classList.toggle('alvo', alvo === l); g.classList.toggle('aceso', e.botoes.has(clique));
  });
  pad.querySelectorAll('[data-g]').forEach(r => r.setAttribute('width', 46 * e.gatilhos[+r.dataset.g]));
  pad.querySelectorAll('[data-p]').forEach(b => b.classList.toggle('aceso', e.botoes.has(b.dataset.p)));
}

// Sem controle ligado: empurra para cima com um leve desvio e depois dá duas voltas.
function demonstracao(parte, ms) {
  const u = ms % 9000 / 9000, e = { eixos: [0, 0, 0, 0], gatilhos: [0, 0], botoes: new Set() };
  if (parte === 'gatilhos') e.gatilhos = [Math.max(0, Math.sin(u * 4 * Math.PI)), Math.max(0, -Math.sin(u * 4 * Math.PI))];
  else if (parte === 'botoes') e.botoes.add(['A', 'B', 'X', 'Y', 'LB', 'RB', 'CIMA', 'DIREITA', 'BAIXO', 'ESQUERDA'][Math.floor(u * 10)]);
  else {
    const k = parte === 'direito' ? 2 : 0;
    if (u < .45) { const r = Math.sin(u / .45 * Math.PI); e.eixos[k] = .07 * r; e.eixos[k + 1] = -.97 * r; }
    else { const v = (u - .45) / .55, r = Math.min(1, 6 * v, 6 * (1 - v)), t = v * 4 * Math.PI; e.eixos[k] = r * Math.sin(t); e.eixos[k + 1] = -r * Math.cos(t); }
  }
  return e;
}
const doGamepad = g => ({ eixos: g.axes.slice(0, 4), gatilhos: [g.buttons[6].value, g.buttons[7].value], botoes: new Set(Object.keys(BOTAO_GAMEPAD).filter(b => g.buttons[BOTAO_GAMEPAD[b]]?.pressed)) });

function miniatura(forma) {
  const l = { steam: '<circle cx="27" cy="27" r="11" fill="none" stroke="#9fb0dc" stroke-width="3" stroke-dasharray="6 4"/>',
    nenhuma: '<circle cx="27" cy="27" r="3" fill="#fff"/>',
    cross: '<path d="M4 21h46v12H4zM21 4h12v46H21z" fill="#ff7a1a"/>',
    circle: '<circle cx="27" cy="27" r="11" fill="#ff7a1a"/>',
    square: '<path d="M4 23h46v8H4zM23 4h8v46h-8z" fill="#ff7a1a"/><path d="M12 12h30v30H12z" fill="none" stroke="#fff" stroke-width="2.500"/>' }[forma];
  return `<svg viewBox="0 0 54 54" aria-hidden="true"><defs><clipPath id="mini-${forma}"><circle cx="27" cy="27" r="24"/></clipPath></defs><circle cx="27" cy="27" r="24" fill="#24336b"/><g clip-path="url(#mini-${forma})">${l}</g><circle cx="27" cy="27" r="24" fill="none" stroke="#6379c4" stroke-width="2"/></svg>`;
}

const lerControle = () => [...navigator.getGamepads()].find(g => g && g.connected && g.mapping === 'standard') || null;
const BOTAO_GAMEPAD = { A: 0, B: 1, X: 2, Y: 3, LB: 4, RB: 5, SELECT: 8, START: 9, L3: 10, R3: 11, CIMA: 12, BAIXO: 13, ESQUERDA: 14, DIREITA: 15 };
const NOME_BOTAO = { CIMA: N`D-pad cima`, BAIXO: N`D-pad baixo`, ESQUERDA: N`D-pad esquerda`, DIREITA: N`D-pad direita`, START: 'Start / Menu', SELECT: 'Select / View', L3: N`L3 (clique esq.)`, R3: N`R3 (clique dir.)`, LT: N`LT (gatilho)`, RT: N`RT (gatilho)` };
