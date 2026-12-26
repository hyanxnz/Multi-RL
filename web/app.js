'use strict';
const $ = s => document.querySelector(s);
let versaoNova = '';
let D = null, E = { jogo: false, trabalho: '', conta: null };
let aba = 'garagem', escolhida = null, pararBoost = null, perfilAberto = null, parte = 'esquerdo';

// el('div', {class:'x', onclick:f}, filhos...) — texto sempre entra como texto, nunca como HTML.
function el(nome, props = {}, ...filhos) {
  const n = document.createElement(nome);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'svg') n.innerHTML = v;
    else if (k.startsWith('on')) n[k] = v;
    else if (k in n && k !== 'list' && k !== 'form') n[k] = v;
    else if (v !== false && v != null) n.setAttribute(k, v);
    if (k === 'class') n.className = v;
  }
  n.append(...filhos.flat().filter(f => f != null && f !== false));
  return n;
}
const svg = html => { const t = document.createElement('template'); t.innerHTML = html; return t.content.firstElementChild; };

function avisar(texto, ruim) {
  const a = el('div', { class: ruim ? 'ruim' : '', textContent: texto, onclick: () => a.remove() });
  $('#avisos').append(a);
  setTimeout(() => a.remove(), ruim ? 11000 : 4500);
}
async function pedir(metodo, ...dados) {
  let r;
  try { r = await pywebview.api[metodo](...dados); } catch { r = { ok: false, erro: T`O painel não respondeu. Feche e abra de novo.` }; }
  if (!r.ok && !r.login) avisar(r.erro, true);
  return r;
}
async function recarregar() {
  const r = await pedir('inicial');
  if (r.ok) D = r.valor;
  if (D && !D.contas.some(c => c.id === escolhida)) {
    const recente = [...D.contas].sort((a, b) => b.favorita - a.favorita || (b.ultima > a.ultima ? 1 : -1))[0];
    escolhida = recente ? recente.id : null;
  }
  return r.ok;
}
const conta = id => D.contas.find(c => c.id === id);
const perfil = id => D.perfis.find(p => p.id === id);
const perfilDe = c => perfil(c.perfil) || perfil(D.ajustes.perfil);

function quando(iso) {
  if (!iso) return T`nunca`;
  const d = new Date(iso), dias = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(iso).setHours(0, 0, 0, 0)) / 864e5);
  const hora = d.toLocaleTimeString(local(), { hour: '2-digit', minute: '2-digit' });
  return dias === 0 ? T`hoje, ${hora}` : dias === 1 ? T`ontem, ${hora}` : d.toLocaleDateString(local());
}
const tempo = m => m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;

// --- janelas ---
function janela(conteudo, aoFechar) {
  const j = $('#janela');
  if (j.open) j.close();
  j.replaceChildren(conteudo);
  j.onclose = () => { if (!j.open) { j.replaceChildren(); aoFechar && aoFechar(); } };
  j.showModal();
  return () => j.close();
}
function confirmar(titulo, texto, botao, perigo) {
  return new Promise(ok => {
    let sim = false;
    const fechar = janela(el('div', { class: 'dentro' }, el('h2', { textContent: titulo }), el('p', { class: 'sub', textContent: texto }),
      el('div', { class: 'pe' }, el('button', { class: 'bt', textContent: T`Cancelar`, onclick: () => fechar() }),
        el('button', { class: 'bt ' + (perigo ? 'perigo' : 'forte'), textContent: botao, onclick: () => { sim = true; fechar(); } }))), () => ok(sim));
  });
}
function pedirTexto(titulo, rotulo, inicial, botao) {
  return new Promise(ok => {
    let valor = null;
    const campo = el('input', { class: 'campo', id: 'texto', maxLength: 32, value: inicial });
    const enviar = e => { e.preventDefault(); if (campo.value.trim()) { valor = campo.value.trim(); fechar(); } };
    const fechar = janela(el('form', { class: 'dentro', onsubmit: enviar }, el('h2', { textContent: titulo }),
      el('label', { class: 'rotulo', htmlFor: 'texto', textContent: rotulo }), campo,
      el('div', { class: 'pe' }, el('button', { type: 'button', class: 'bt', textContent: T`Cancelar`, onclick: () => fechar() }),
        el('button', { class: 'bt forte', textContent: botao }))), () => ok(valor));
    campo.select();
  });
}

// --- garagem ---
function situacao(c) {
  if (!c.pronta) return [T`Falta entrar na Epic`, true];
  if (E.conta === c.id && E.jogo) return [T`Jogando agora`, false];
  if (c.vence && new Date(c.vence) < new Date()) return [T`Login venceu`, true];
  return [c.ultima ? T`Aberta ${quando(c.ultima)}` : T`Pronta para jogar`, false];
}
function banner(c, i) {
  const [texto, falta] = situacao(c);
  const b = el('div', { class: 'banner' + (c.id === escolhida ? ' sel' : ''), draggable: true, style: `--c:${c.cor}` });
  b.append(svg(estampa(c.estampa, c.cor)),
    el('button', { class: 'escolher', 'aria-label': T`Escolher ${c.nome}`, 'aria-pressed': String(c.id === escolhida),
      onclick: () => { if (escolhida !== c.id) { escolhida = c.id; desenhar(); document.querySelectorAll('.escolher')[i]?.focus({ preventScroll: true }); } },
      ondblclick: () => jogar(c.id) }),
    svg(emblema(c.icone, c.cor, c.nome)),
    el('div', { class: 'quem' }, el('h3', { textContent: c.nome }), el('p', { class: falta ? 'falta' : '', textContent: texto })));
  if (c.favorita) b.append(svg('<svg class="fav" viewBox="0 0 20 30" role="img" aria-label="Favorita"><path d="M0 0h20v30l-10-8-10 8z" fill="#ffc21a"/></svg>'));
  b.append(el('button', { class: 'mais', textContent: '⋯', 'aria-label': T`Opções de ${c.nome}`, onclick: e => menu(e, c) }));
  b.oncontextmenu = e => { e.preventDefault(); menu(e, c); };
  b.ondragstart = e => { e.dataTransfer.setData('text/plain', c.id); e.dataTransfer.effectAllowed = 'move'; b.classList.add('arrastando'); };
  b.ondragend = () => document.querySelectorAll('.banner').forEach(x => x.classList.remove('arrastando', 'alvo'));
  b.ondragover = e => { e.preventDefault(); b.classList.add('alvo'); };
  b.ondragleave = () => b.classList.remove('alvo');
  b.ondrop = async e => {
    e.preventDefault();
    const id = e.dataTransfer.getData('text/plain'), ids = D.contas.map(x => x.id);
    if (!ids.includes(id) || id === c.id) return;
    const de = ids.indexOf(id), para = ids.indexOf(c.id);
    ids.splice(de, 1); ids.splice(para, 0, id);
    await pedir('ordenar', ids); await recarregar(); desenhar();
  };
  return b;
}
function menu(e, c) {
  e.stopPropagation();
  fecharMenu();
  const i = D.contas.indexOf(c);
  const mover = async p => { const ids = D.contas.map(x => x.id); ids.splice(i, 1); ids.splice(i + p, 0, c.id); await pedir('ordenar', ids); await recarregar(); desenhar(); };
  const op = (t, f, cl) => el('button', { textContent: t, class: cl || '', role: 'menuitem', onclick: () => { fecharMenu(); f(); } });
  const m = el('div', { class: 'menu', role: 'menu' },
    op(T`Editar nome e visual`, () => editar(c)),
    op(c.favorita ? T`Tirar dos favoritos` : T`Favoritar`, async () => { await pedir('editar', c.id, { favorita: !c.favorita }); await recarregar(); desenhar(); }),
    op(c.pronta ? T`Refazer login` : T`Entrar na Epic`, () => entrar(c.id)),
    i > 0 && op(T`Mover para trás`, () => mover(-1)), i < D.contas.length - 1 && op(T`Mover para frente`, () => mover(1)),
    op(T`Remover do painel`, () => remover(c), 'sair'));
  document.body.append(m);
  const r = e.currentTarget.getBoundingClientRect(), x = e.type === 'contextmenu' ? e.clientX : r.right - m.offsetWidth, y = e.type === 'contextmenu' ? e.clientY : r.bottom + 6;
  m.style.left = Math.max(8, Math.min(x, innerWidth - m.offsetWidth - 8)) + 'px';
  m.style.top = (y + m.offsetHeight > innerHeight - 8 ? Math.max(8, y - m.offsetHeight - 50) : y) + 'px';
  m.querySelector('button').focus();
}
const fecharMenu = () => document.querySelector('.menu')?.remove();
document.addEventListener('click', fecharMenu);

function garagem() {
  const c = conta(escolhida), cor = c ? c.cor : '#1f8bff';
  const palco = el('section', { class: 'arena' });
  palco.append(svg(arena(cor)));
  if (c) {
    const tela = el('canvas', { 'aria-hidden': 'true' });
    palco.append(tela);
    const brasao = svg(emblema(c.icone, c.cor, c.nome)); brasao.setAttribute('class', 'emblema');
    const jogando = E.jogo && E.conta === c.id;
    palco.append(brasao, el('div', { class: 'placar' },
      el('p', { class: 'epic', textContent: c.epic_nome ? `Epic: ${c.epic_nome}` : '' }),
      el('h1', { textContent: c.nome }),
      el('div', { class: 'fichas' },
        ficha(T`Última vez`, quando(c.ultima)), ficha(T`Aberta pelo painel`, c.aberturas === 1 ? T`1 vez` : T`${c.aberturas} vezes`),
        ficha(T`Tempo de jogo`, tempo(c.minutos)), D.ajustes.modo !== 'normal' && ficha(T`Controle`, perfilDe(c).nome)),
      c.pronta && seletorDeModo(),
      el('div', { class: 'acoes' },
        el('button', { class: 'jogar' + (c.pronta ? '' : ' entrar'), id: 'jogar', disabled: !!E.trabalho || E.jogo,
          textContent: jogando ? T`Em jogo` : E.jogo ? T`Jogo aberto` : c.pronta ? T`Jogar` : T`Entrar`, onclick: () => c.pronta ? jogar(c.id) : entrar(c.id) }),
        el('button', { class: 'bt', textContent: T`Personalizar`, onclick: () => editar(c) }))));
    pararBoost = boost(tela, c.cor, () => D.ajustes.animacoes && !E.jogo && !matchMedia('(prefers-reduced-motion:reduce)').matches);
  } else {
    palco.append(el('div', { class: 'placar vazia' }, el('h1', { textContent: T`Garagem vazia` }),
      el('p', { class: 'sub', style: 'margin:14px 0 24px', textContent: T`Adicione sua primeira conta da Epic para abrir o Rocket League direto nela.` }),
      el('div', { class: 'acoes' }, el('button', { class: 'jogar', textContent: T`Adicionar`, onclick: () => editar() }))));
  }
  return el('div', { class: 'garagem', style: `--cor:${cor}` }, palco,
    el('section', { class: 'fila', 'aria-label': T`Contas` }, el('div', { class: 'banners' }, D.contas.map(banner),
      el('button', { class: 'nova', textContent: T`+ Adicionar conta`, onclick: () => editar() }))),
    D.contas.length > 0 && tempoDeJogo());
}
// Minutos por dia, uma cor por conta: a mesma que ela já tem no painel.
let porSemana = false;
function tempoDeJogo() {
  const dias = D.dias.map(d => ({ data: new Date(d.data + 'T12:00'), contas: d.contas }));
  const dia = (d, o) => d.toLocaleDateString(local(), o).replace('.', ''), curto = d => dia(d, { day: '2-digit', month: '2-digit' });
  const grupos = porSemana
    ? [0, 7, 14, 21].map(i => ({ dias: dias.slice(i, i + 7), nome: i === 21 ? T`Últimos 7` : T`${curto(dias[i].data)} a ${curto(dias[i + 6].data)}` }))
    : dias.slice(-7).map((d, i) => ({ dias: [d], nome: i === 6 ? T`Hoje` : dia(d.data, { weekday: 'short' }), inteiro: dia(d.data, { weekday: 'long', day: 'numeric', month: 'long' }) }));
  const series = [...D.contas.map(c => ({ id: c.id, nome: c.nome, cor: c.cor })), { nome: T`Removidas`, cor: '#7d89b0' }];
  const soma = (ds, s) => ds.reduce((t, d) => t + Object.entries(d.contas).reduce((u, [id, m]) => u + ((s.id ? id === s.id : !conta(id)) ? m : 0), 0), 0);
  for (const g of grupos) { g.partes = series.map(s => [s, soma(g.dias, s)]).filter(p => p[1]); g.total = g.partes.reduce((t, p) => t + p[1], 0); }
  const maior = Math.max(...grupos.map(g => g.total)), geral = ds => series.reduce((t, s) => t + soma(ds, s), 0);
  const mostrados = grupos.flatMap(g => g.dias), legenda = series.map(s => [s, soma(mostrados, s)]).filter(p => p[1]).sort((a, b) => b[1] - a[1]);
  const dica = el('div', { class: 'dica-barra', hidden: true });
  const linha = ([s, m]) => el('li', {}, el('i', { style: `background:${s.cor}` }), el('span', { textContent: s.nome }), el('b', { textContent: tempo(m) }));
  const mostrar = (g, b) => {
    dica.replaceChildren(el('strong', { textContent: `${g.inteiro || g.nome}: ${tempo(g.total)}` }), el('ul', {}, g.partes.map(linha)));
    dica.hidden = false;
    const r = b.getBoundingClientRect(), p = b.offsetParent.getBoundingClientRect();
    dica.style.left = Math.max(0, Math.min(p.width - dica.offsetWidth, r.left - p.left + r.width / 2 - dica.offsetWidth / 2)) + 'px';
    dica.style.bottom = p.bottom - r.top + 6 + 'px';
  };
  const barras = grupos.map(g => {
    const esconder = () => { dica.hidden = true; };
    const b = el('div', { class: 'coluna', tabIndex: 0, role: 'img', 'aria-label': `${g.inteiro || g.nome}: ${tempo(g.total)}. ${g.partes.map(([s, m]) => `${s.nome}, ${tempo(m)}`).join('; ')}`, onmouseenter: () => mostrar(g, b), onmouseleave: esconder, onfocus: () => mostrar(g, b), onblur: esconder },
      el('div', { class: 'pilha' }, g.total === maior && maior > 0 && el('em', { textContent: tempo(g.total) }), g.partes.map(([s, m]) => el('i', { style: `height:${m / maior * 100}%;background:${s.cor}` })).reverse()), el('small', { textContent: g.nome }));
    return b;
  });
  const faixa = (nome, semana) => el('button', { class: 'bt', textContent: nome, 'aria-pressed': String(porSemana === semana), onclick: () => { porSemana = semana; desenhar(); } });
  return el('section', { class: 'tempo', 'aria-label': T`Tempo de jogo` },
    el('div', {}, el('h2', { textContent: T`Tempo de jogo` }), el('div', { class: 'fichas' }, ficha(T`Hoje`, tempo(geral(dias.slice(-1)))), ficha(T`Últimos 7 dias`, tempo(geral(dias.slice(-7))))),
      el('div', { class: 'cantos dois' }, faixa(T`Por dia`, false), faixa(T`Por semana`, true))),
    maior ? el('div', { class: 'grafico' }, barras, dica) : el('p', { class: 'sub', textContent: T`O tempo começa a contar no próximo jogo que você abrir pelo painel, separado por conta.` }),
    maior > 0 && el('ul', { class: 'legenda' }, legenda.map(linha)));
}
const MODOS = {
  motor: [N`Deadzone ligada`, N`O jogo abre com o seu perfil de controle.`],
  normal: [N`Deadzone desligada`, N`O jogo abre direto, sem mexer no controle.`] };
function configurarDeadzone() {
  perfilAberto = perfilDe(conta(escolhida)).id;
  aba = 'controle'; $('#palco').scrollTop = 0;
  desenhar();
  document.querySelector('[data-aba=controle]').focus();
}
function seletorDeModo() {
  const falta = D.ajustes.modo === 'motor' && D.motor_falta;
  return el('div', { class: 'modo' },
    el('div', { class: 'modos', role: 'radiogroup', 'aria-label': T`Como abrir o jogo` }, Object.entries(MODOS).map(([k, [nome]]) =>
      el('button', { role: 'radio', 'aria-checked': String(D.ajustes.modo === k), 'data-modo': k, disabled: !!E.trabalho || E.jogo, textContent: T(nome),
        onclick: async () => { if (D.ajustes.modo === k) return; await pedir('ajustar', { modo: k }); await recarregar(); desenhar(); document.querySelector(`[data-modo=${k}]`)?.focus(); } }))),
    D.ajustes.modo === 'motor' && el('button', { class: 'bt', id: 'configurar', textContent: T`Configurar`, 'aria-label': T`Configurar a deadzone`, onclick: configurarDeadzone }),
    el('p', { class: falta ? 'falta' : '', textContent: falta || T(MODOS[D.ajustes.modo][1]) }), falta && botaoMotor());
}
const ficha = (nome, valor) => el('div', {}, el('small', { textContent: nome }), valor);

function editar(c) {
  const v = c ? { nome: c.nome, cor: c.cor, estampa: c.estampa, icone: c.icone, perfil: c.perfil }
    : { nome: '', cor: D.cores[D.contas.length % D.cores.length], estampa: D.estampas[D.contas.length % D.estampas.length], icone: D.icones[D.contas.length % D.icones.length], perfil: '' };
  const previa = el('div', { class: 'banner previa' }), erro = el('p', { class: 'erro' });
  const cores = el('div', { class: 'opcoes' }), estampas = el('div', { class: 'opcoes' }), icones = el('div', { class: 'opcoes' });
  const nome = el('input', { class: 'campo', id: 'nome', maxLength: 24, value: v.nome, placeholder: T`Ex.: Principal`, oninput: () => { v.nome = nome.value; pintar(); } });
  const livre = el('input', { type: 'color', value: v.cor, 'aria-label': T`Outra cor`, title: T`Outra cor`, oninput: () => { v.cor = livre.value; pintar(); } });
  const op = (campo, valor, cl, desenho, estilo) => el('button', { type: 'button', class: cl, svg: desenho, style: estilo, 'aria-label': T(valor), title: T(valor), 'aria-pressed': String(v[campo] === valor), 'data-op': campo + valor, onclick: () => { v[campo] = valor; pintar(); dentro.querySelector(`[data-op="${campo + valor}"]`)?.focus(); } });
  function pintar() {
    previa.style.setProperty('--c', v.cor);
    previa.replaceChildren(svg(estampa(v.estampa, v.cor)), svg(emblema(v.icone, v.cor, v.nome)), el('div', { class: 'quem' }, el('h3', { textContent: v.nome || T`Nova conta` }), el('p', { textContent: T`Prévia do banner` })));
    cores.replaceChildren(...D.cores.map(x => op('cor', x, '', '', `background:${x}`)), livre);
    livre.value = v.cor;
    estampas.replaceChildren(...D.estampas.map(x => op('estampa', x, 'estampa', estampa(x, v.cor))));
    icones.replaceChildren(...D.icones.map(x => op('icone', x, '', emblema(x, v.cor, v.nome))));
  }
  const escolha = el('select', { class: 'campo', id: 'perfil', onchange: () => { v.perfil = escolha.value; } },
    el('option', { value: '', textContent: T`Padrão (${perfil(D.ajustes.perfil).nome})` }), D.perfis.map(p => el('option', { value: p.id, textContent: p.nome, selected: p.id === v.perfil })));
  const enviar = async e => {
    e.preventDefault();
    if (!v.nome.trim()) { erro.textContent = T`Digite um nome para a conta.`; nome.focus(); return; }
    const r = c ? await pedir('editar', c.id, v) : await pedir('adicionar', v);
    if (!r.ok) return;
    if (!c) escolhida = r.valor;
    await recarregar(); fechar(); desenhar();
    if (!c) entrar(r.valor);
  };
  const dentro = el('form', { onsubmit: enviar }, previa, el('div', { class: 'dentro' },
    el('h2', { textContent: c ? T`Personalizar conta` : T`Adicionar conta` }),
    el('label', { class: 'rotulo', htmlFor: 'nome', textContent: T`Nome no painel` }), nome, erro,
    el('span', { class: 'rotulo', style: 'margin-top:4px', textContent: T`Cor` }), cores, el('span', { class: 'rotulo', textContent: T`Estampa` }), estampas, el('span', { class: 'rotulo', textContent: T`Emblema` }), icones,
    el('label', { class: 'rotulo', htmlFor: 'perfil', textContent: T`Perfil de controle` }), escolha,
    el('div', { class: 'pe' }, el('button', { type: 'button', class: 'bt', textContent: T`Cancelar`, onclick: () => fechar() }), el('button', { class: 'bt forte', textContent: c ? T`Salvar` : T`Adicionar e entrar` }))));
  pintar();
  const fechar = janela(dentro);
  nome.focus();
}
async function remover(c) {
  if (!await confirmar(T`Remover ${c.nome}?`, T`O login salvo aqui será apagado. A conta na Epic continua igual.`, T`Remover`, true)) return;
  if ((await pedir('remover', c.id)).ok) { await recarregar(); desenhar(); avisar(T`${c.nome} saiu do painel.`); }
}

// --- entrar e jogar ---
function entrar(id) {
  const c = conta(id), erro = el('p', { class: 'erro' });
  const campo = el('input', { class: 'campo', id: 'codigo', placeholder: T`Cole aqui o código ou a página inteira`, autocomplete: 'off' });
  const botoes = [];
  const fim = async (r, b) => {
    botoes.forEach(x => { x.disabled = false; });
    if (r.ok && r.valor) { await recarregar(); fechar(); desenhar(); avisar(T`${conta(id).nome} está pronta. ${D.jogo_ok ? T`Já achei o seu Rocket League.` : T`Falta achar o Rocket League: clique em Jogar para escolher a pasta.`}`); }
    else if (!r.ok && r.login) erro.textContent = r.erro;
  };
  const rodar = async (...args) => { erro.textContent = ''; botoes.forEach(x => { x.disabled = true; }); await fim(await pedir(...args)); };
  const b1 = el('button', { type: 'button', class: 'bt forte', textContent: T`Entrar na Epic`, onclick: () => rodar('login_janela', id) });
  const b2 = el('button', { class: 'bt', textContent: T`Usar código` });
  botoes.push(b1, b2);
  const fechar = janela(el('form', { class: 'dentro', onsubmit: e => { e.preventDefault(); rodar('login_codigo', id, campo.value); } },
    el('h2', { textContent: T`Entrar em ${c.nome}` }),
    el('p', { class: 'sub', textContent: T`Abre a página oficial da Epic. Sua senha vai direto para ela e não fica no painel.` }),
    el('div', { style: 'margin-top:18px' }, b1),
    el('details', { style: 'margin-top:24px' }, el('summary', { style: 'cursor:pointer', textContent: T`Não funcionou? Entre pelo navegador` }),
      el('p', { class: 'sub', style: 'margin:12px 0' }, el('button', { type: 'button', class: 'link', textContent: T`Abra a Epic no navegador`, onclick: () => pedir('login_navegador') }), T`, entre na conta certa e copie o authorizationCode que aparece.`),
      el('div', { style: 'display:flex;gap:10px' }, campo, b2)), erro,
    el('div', { class: 'pe' }, el('button', { type: 'button', class: 'bt', textContent: T`Fechar`, onclick: () => fechar() }))));
}
async function jogar(id) {
  if (E.trabalho || E.jogo) return;
  const c = conta(id);
  if (!c.pronta) return entrar(id);
  if (!D.jogo_ok && !await acharJogo()) return;
  if (D.ajustes.modo === 'motor' && D.motor_falta && !await prepararMotor()) return;
  E.trabalho = T`Preparando...`; mostrarEstado();
  const r = await pedir('jogar', id);
  E.trabalho = ''; mostrarEstado();
  await recarregar(); desenhar();
  if (!r.ok && r.login && await confirmar(T`Entrar de novo`, T`${r.erro} Quer entrar em ${c.nome} agora?`, T`Entrar`)) entrar(id);
}
async function escolherJogo() {
  const r = await pedir('escolher_jogo');
  if (!r.ok || !r.valor) return false;
  await recarregar(); desenhar(); avisar(T`Pasta do jogo salva.`);
  return true;
}
async function acharJogo() {
  await recarregar();
  if (D.jogo_ok) return true;
  return await confirmar(T`Onde está o Rocket League?`, T`Não achei o jogo na pasta padrão da Epic. Se ele ainda não está instalado, instale pela Epic Games. Se está em outra pasta, escolha o RocketLeague.exe, que fica em rocketleague\\Binaries\\Win64.`, T`Escolher`) && escolherJogo();
}
async function prepararMotor() {
  if (E.trabalho || E.jogo) return false;
  const texto = T`Só na primeira vez. O Multi-RL baixa o ViGEmBus e o HidHide das páginas oficiais, se ainda não estiverem no PC, e instala um ajudante que esconde o controle físico durante o jogo. O Windows vai pedir permissão uma vez. Para jogar sem isso, escolha Deadzone desligada.`;
  if (!await confirmar(T`Preparar a deadzone`, texto, T`Preparar`)) return false;
  const r = await pedir('preparar_motor');
  await recarregar(); desenhar();
  if (!r.ok) return false;
  avisar(r.valor ? T`Tudo instalado. Reinicie o Windows antes de jogar com a deadzone ligada.` : T`Tudo pronto. A deadzone já funciona.`);
  return !r.valor && !D.motor_falta;
}
const botaoMotor = () => el('button', { class: 'bt', textContent: T`Preparar`, onclick: prepararMotor });
async function removerMotor() {
  if (!await confirmar(T`Remover o ajudante?`, T`A deadzone para de funcionar até você preparar de novo. O ViGEmBus e o HidHide ficam, porque outros programas podem usar. Para tirar, use Aplicativos instalados, no Windows.`, T`Remover`, true)) return;
  const r = await pedir('remover_motor');
  await recarregar(); desenhar();
  if (r.ok) avisar(T`Ajudante removido.`);
}
// --- controle ---
let espera = null;
function guardarPerfil(p) {
  clearTimeout(espera);
  $('.salvo')?.classList.remove('on');
  espera = setTimeout(async () => { if ((await pedir('perfil_salvar', p.id, p)).ok) $('.salvo')?.classList.add('on'); }, 350);
}
function regua(p, alvo, campo, nome, ajuda, min, max) {
  const partida = PADRAO[campo];
  const saida = el('output'), id = 'r-' + campo;
  const barra = el('input', { type: 'range', id, min, max, step: 1, oninput: () => { alvo[campo] = Math.round(barra.value); pintar(); guardarPerfil(p); } });
  const voltar = el('button', { class: 'link', textContent: T`usar padrão`, onclick: () => { alvo[campo] = null; pintar(); guardarPerfil(p); } });
  function pintar() {
    const v = alvo[campo], nulo = v == null;
    barra.value = nulo ? partida : v;
    barra.style.setProperty('--p', (barra.value - min) / (max - min) * 100 + '%');
    barra.className = saida.className = nulo ? 'padrao' : '';
    saida.textContent = nulo ? T`${emPorcento(partida)} (padrão)` : emPorcento(v);
    voltar.hidden = nulo;
  }
  pintar();
  return el('div', { class: 'regua' }, el('div', { class: 'linha' }, el('label', { htmlFor: id, textContent: nome }), voltar, saida), el('p', { textContent: ajuda }), barra);
}
const FORMAS = [['steam', N`Padrão`], ['nenhuma', N`Sem deadzone`], ['cross', 'Cross'], ['circle', 'Circle'], ['square', 'Square']];
const EXPLICA = {
  steam: N`Nada escolhido: o movimento passa inteiro, como em Sem deadzone.`, nenhuma: N`O movimento passa inteiro. Se o analógico tem folga, o carro pode puxar sozinho.`,
  calibrada: N`Usa os valores de um controle Xbox que nunca foi calibrado.`, cross: N`Cada eixo tem a própria deadzone: fica fácil andar reto e virar sem desvio.`,
  circle: N`A deadzone é igual em todas as direções.`, square: N`Como o Cross, mas as diagonais são esticadas até o canto e chegam antes ao máximo.` };

function controle() {
  const p = perfil(perfilAberto) || perfil(conta(escolhida) ? perfilDe(conta(escolhida)).id : D.ajustes.perfil);
  perfilAberto = p.id;
  const usos = D.contas.filter(c => perfilDe(c) === p).map(c => c.nome);
  const trocar = async f => { await f(); await recarregar(); desenhar(); };
  const salvarJa = async () => { clearTimeout(espera); await pedir('perfil_salvar', p.id, p); };
  const novo = () => {
    const nomes = { cross: 'Cross', cross_leve: T`Cross leve`, circle: 'Circle', square: 'Square', limpo: T`Sem deadzone` };
    const fechar = janela(el('div', { class: 'dentro' }, el('h2', { textContent: T`Novo perfil` }), el('p', { class: 'sub', textContent: T`Escolha um ponto de partida. Dá para mudar tudo depois.` }),
      el('div', { style: 'display:grid;gap:8px;margin-top:18px' }, [[T`Cópia de ${p.nome}`, p], ...Object.entries(D.modelos).map(([k, m]) => [nomes[k] || m.nome, m])].map(([n, m]) =>
        el('button', { class: 'bt', textContent: n, onclick: async () => { fechar(); await salvarJa(); const r = await pedir('perfil_novo', { ...m, nome: n }); if (r.ok) trocar(async () => { perfilAberto = r.valor; }); } }))),
      el('div', { class: 'pe' }, el('button', { class: 'bt', textContent: T`Cancelar`, onclick: () => fechar() }))));
  };
  const compartilhar = async () => {
    await salvarJa();
    const r = await pedir('perfil_codigo', p.id);
    if (!r.ok) return;
    const meu = el('textarea', { class: 'campo codigo', id: 'meu-codigo', readOnly: true, value: r.valor, rows: 3, onfocus: () => meu.select() });
    const dele = el('textarea', { class: 'campo codigo', id: 'codigo-dele', rows: 3, placeholder: T`Cole aqui o código que você recebeu` });
    const copiar = el('button', { type: 'button', class: 'bt forte', textContent: T`Copiar`, onclick: () => { meu.focus(); meu.select(); copiar.textContent = document.execCommand('copy') ? T`Copiado` : T`Use Ctrl+C`; } });
    const receber = async e => {
      e.preventDefault();
      if (!dele.value.trim()) return dele.focus();
      const n = await pedir('perfil_colar', dele.value);
      if (!n.ok) return;
      fechar(); perfilAberto = n.valor; await recarregar(); desenhar();
      const novo = perfil(n.valor), c = conta(escolhida);
      if (c && await confirmar(T`${novo.nome} foi adicionado`, T`Quer usar esta deadzone em ${c.nome} agora?`, T`Usar`)) { await pedir('editar', c.id, { perfil: novo.id }); await recarregar(); desenhar(); avisar(T`${c.nome} agora usa ${novo.nome}.`); }
    };
    const fechar = janela(el('form', { class: 'dentro', onsubmit: receber }, el('h2', { textContent: T`Compartilhar deadzone` }),
      el('label', { class: 'rotulo', htmlFor: 'meu-codigo', textContent: T`Código de ${p.nome}` }), meu, el('div', { style: 'margin:10px 0 6px' }, copiar),
      el('p', { class: 'sub', textContent: T`Leva só o nome e os ajustes deste perfil. Nada da sua conta vai junto.` }),
      el('label', { class: 'rotulo', style: 'margin-top:22px', htmlFor: 'codigo-dele', textContent: T`Recebeu um código?` }), dele,
      el('div', { class: 'pe' }, el('button', { type: 'button', class: 'bt', textContent: T`Fechar`, onclick: () => fechar() }), el('button', { class: 'bt', textContent: T`Adicionar perfil` }))));
  };
  const mudaParte = x => { parte = x; desenhar(); };
  const ANALOGICO = parte === 'esquerdo' || parte === 'direito';
  const visor = el('div', { class: 'osciloscopio' }), ajustes = el('div');
  ajustes.append(el('div', { class: 'partes', role: 'tablist' }, [['esquerdo', T`Analógico esquerdo`], ['direito', T`Analógico direito`], ['gatilhos', T`Gatilhos`], ['botoes', T`Botões`]].map(([k, n]) =>
    el('button', { role: 'tab', 'aria-selected': String(parte === k), textContent: n, onclick: () => mudaParte(k) }))));

  const tela = el('canvas', { 'aria-hidden': 'true' }), cru = el('b', { textContent: '0 / 0' }), final = el('b', { textContent: '0 / 0' });
  const dica = el('p', { class: 'sub', style: 'font-size:14px;margin-top:12px' });
  const pad = svg(PAD), selo = el('span', { class: 'selo' }), situacao = el('p', { class: 'situacao' });
  const lt = [el('i'), el('i')], marcas = [el('u'), el('u')];
  if (parte === 'gatilhos') {
    visor.append(el('div', { class: 'gat' }, el('div', {}, lt[0], marcas[0], el('b', { textContent: 'LT' })), el('div', {}, lt[1], marcas[1], el('b', { textContent: 'RT' }))));
    ['esquerdo', 'direito'].forEach((l, i) => {
      const sub = {}; const g = p.gatilhos[l], n = i ? T`direito (RT)` : T`esquerdo (LT)`;
      const r1 = regua(p, g, 'inicio', T`Início do gatilho ${n}`, T`Quanto apertar até começar a valer.`, 0, 16000);
      const r2 = regua(p, g, 'fim', T`Fim do gatilho ${n}`, T`Em que ponto já conta como apertado até o fundo.`, 17000, CEM);
      [r1, r2].forEach((r, k) => { r.querySelector('input').id = r.querySelector('label').htmlFor = `g${i}${k}`; });
      ajustes.append(r1, r2);
    });
  } else if (ANALOGICO) {
    visor.append(tela, situacao, el('div', { class: 'leitura' }, el('div', { class: 'cru' }, cru, T`Seu dedo`), el('div', { style: 'text-align:right' }, final, T`O que o jogo recebe`)));
  }
  visor.prepend(selo);
  visor.append(pad, dica);
  if (ANALOGICO) {
    const a = p[parte];
    ajustes.append(el('div', { class: 'formas' }, FORMAS.map(([k, n]) => el('button', { 'aria-pressed': String(a.forma === k), onclick: () => { a.forma = k; guardarPerfil(p); desenhar(); } }, svg(miniatura(k)), T(n)))),
      el('p', { class: 'sub', style: 'margin-bottom:18px', textContent: T(EXPLICA[a.forma]) }));
    const fraco = el('p', { class: 'aviso', id: 'sem-efeito', textContent: a.forma === 'square' ? T`Com a Deadzone em 0% e o Limite externo em 100%, o Square não age: o movimento passa inteiro. Com 1% de Deadzone ele já estica as diagonais.` : T`Com a Deadzone em 0% e o Limite externo em 100%, não sobra deadzone: o movimento passa inteiro. Aumente a Deadzone para ela valer.` });
    if (FORMAS_COM_AJUSTE.includes(a.forma)) ajustes.append(fraco,
      regua(p, a, 'interna', T`Deadzone`, T`Área do centro que é ignorada. Menor responde mais rápido.`, 0, 16000),
      regua(p, a, 'externa', T`Limite externo`, T`Em que ponto o analógico já conta como 100%.`, 17000, CEM),
      regua(p, a, 'anti', T`Anti-deadzone`, T`Pula a deadzone do próprio jogo. Deixe no padrão se não souber.`, 0, 12000));
  }
  if (parte === 'botoes') {
    ajustes.append(el('p', { class: 'sub', style: 'margin-bottom:16px', textContent: T`Aperte um botão do controle para ver qual é. À direita, escolha o que o jogo deve receber.` }),
      el('div', { class: 'troca' }, D.entradas.map(b => {
        const s = el('select', { class: 'campo', onchange: () => { if (s.value === b) delete p.botoes[b]; else p.botoes[b] = s.value; l.classList.toggle('mudou', s.value !== b); guardarPerfil(p); } }, D.saidas.map(x => el('option', { value: x, textContent: T(NOME_BOTAO[x] || x), selected: (p.botoes[b] || b) === x })));
        const l = el('label', { class: p.botoes[b] ? 'mudou' : '', 'data-botao': b }, el('span', { textContent: T(NOME_BOTAO[b] || b) }), s);
        return l;
      })), el('button', { class: 'link', style: 'margin-top:14px', textContent: T`Voltar todos ao normal`, onclick: () => { p.botoes = {}; guardarPerfil(p); desenhar(); } }));
  }

  // Sem controle, o mouse também mexe o analógico.
  let mouse = null, soltou = -1e9;
  const levar = e => {
    const q = tela.getBoundingClientRect(), x = ((e.clientX - q.left) / q.width * 2 - 1) / .86, y = ((e.clientY - q.top) / q.height * 2 - 1) / .86, r = Math.max(1, Math.hypot(x, y));
    mouse = [x / r, y / r];
  };
  tela.onpointerdown = e => { tela.setPointerCapture(e.pointerId); levar(e); };
  tela.onpointermove = e => { if (mouse) levar(e); };
  tela.onpointerup = tela.onpointercancel = () => { mouse = null; soltou = performance.now(); };
  const rastro = [], comeco = performance.now();
  (function quadro(agora = comeco) {
    if (!visor.isConnected && visor.dataset.vivo) return;
    visor.dataset.vivo = '1';
    requestAnimationFrame(quadro);
    if (document.hidden || !visor.isConnected) return;
    // Com o motor ligado o físico fica escondido: o que se lê aqui já passou pela conta.
    const g = lerControle(), pronto = !!g && !!E.motor?.ligado, d = parte === 'direito' ? 2 : 0;
    let e, estado, t;
    if (mouse) {
      e = demonstracao('', 0); [e.eixos[d], e.eixos[d + 1]] = mouse;
      [estado, t] = ['Mouse', T`Solte para o analógico voltar ao centro.`];
    } else if (g) {
      e = doGamepad(g);
      [estado, t] = pronto ? [T`Jogo`, T`O motor está ligado: aqui aparece só o que o jogo recebe.`] : [T`Ao vivo`, T`Seu controle está ligado. Mexa para testar.`];
    } else {
      e = demonstracao(parte, D.ajustes.animacoes && agora - soltou > 1500 ? agora - Math.max(comeco, soltou + 1500) : 0);
      if (parte === 'botoes' && !D.ajustes.animacoes) e.botoes.clear();
      [estado, t] = [T`Demonstração`, T`Ligue o controle e aperte um botão para ver o seu.` + (ANALOGICO ? T` Ou arraste a bolinha com o mouse.` : '')];
    }
    if (dica.textContent !== t) dica.textContent = t;
    if (selo.textContent !== estado) { selo.textContent = estado; selo.className = 'selo' + (g && !mouse ? ' on' : ''); }
    moverPad(pad, e, parte);
    if (parte === 'gatilhos') {
      ['esquerdo', 'direito'].forEach((l, i) => { lt[i].style.height = (pronto ? e.gatilhos[i] : simularGatilho(p.gatilhos[l], e.gatilhos[i])) * 100 + '%'; marcas[i].style.bottom = (p.gatilhos[l].inicio ?? PADRAO.inicio) / MAX * 100 + '%'; });
      return;
    }
    if (parte === 'botoes') { document.querySelectorAll('[data-botao]').forEach(l => l.classList.toggle('aceso', !!g && !pronto && e.botoes.has(l.dataset.botao))); return; }
    const aviso = $('#sem-efeito'); if (aviso) aviso.hidden = !semEfeito(p[parte]);
    const x = e.eixos[d], y = e.eixos[d + 1], n = v => Math.round(v * 100) || 0;
    const s = desenharAnalogico(tela, p[parte], x, y, rastro, pronto);
    cru.textContent = pronto ? 'escondido' : `${n(x)} / ${n(-y)}`; final.textContent = `${n(s[0])} / ${n(-s[1])}`;
    const [tipo, frase] = oQueAcontece(p[parte], x, y, s);
    if (situacao.textContent !== frase) { situacao.textContent = frase; situacao.className = 'situacao ' + tipo; }
  })();

  const escolha = el('select', { class: 'campo', 'aria-label': T`Perfil`, onchange: async () => { await salvarJa(); perfilAberto = escolha.value; desenhar(); } }, D.perfis.map(x => el('option', { value: x.id, textContent: x.id === D.ajustes.perfil ? T`${x.nome} (padrão)` : x.nome, selected: x === p })));
  return el('div', { class: 'pagina' },
    el('div', { class: 'cab' }, el('h1', { textContent: T`Controle` }), el('span', { class: 'salvo', role: 'status', textContent: T`Salvo` }), escolha,
      el('button', { class: 'bt', textContent: T`Compartilhar`, onclick: compartilhar }),
      el('button', { class: 'bt', textContent: T`Novo`, onclick: novo }),
      el('button', { class: 'bt', textContent: T`Renomear`, onclick: async () => { const n = await pedirTexto(T`Renomear perfil`, T`Nome do perfil`, p.nome, T`Salvar`); if (n) { p.nome = n; trocar(salvarJa); } } }),
      p.id !== D.ajustes.perfil && el('button', { class: 'bt', textContent: T`Tornar padrão`, onclick: () => trocar(async () => { await salvarJa(); await pedir('ajustar', { perfil: p.id }); }) }),
      D.perfis.length > 1 && el('button', { class: 'bt perigo', textContent: T`Excluir`, onclick: async () => { if (await confirmar(T`Excluir ${p.nome}?`, usos.length ? T`${usos.join(', ')} vai passar a usar o perfil padrão.` : T`Nenhuma conta usa este perfil.`, T`Excluir`, true)) { clearTimeout(espera); trocar(async () => { if ((await pedir('perfil_remover', p.id)).ok) perfilAberto = null; }); } } })),
    D.ajustes.modo === 'normal' ? el('div', { class: 'aviso' }, el('p', { textContent: T`A deadzone está desligada, então o jogo não usa estes perfis. Ligue ela na Garagem.` }))
      : D.motor_falta && el('div', { class: 'aviso' }, el('p', { textContent: D.motor_falta }), botaoMotor()),
    el('p', { class: 'sub', style: 'margin-bottom:22px', textContent: usos.length ? T`Usado por ${usos.join(', ')}. ${D.ajustes.modo === 'motor' ? T`As mudanças valem na hora, até com o jogo aberto.` : T`As mudanças valem na próxima vez que abrir o jogo.`}` : T`Nenhuma conta usa este perfil. Escolha ele em Personalizar, na Garagem.` }),
    el('div', { class: 'bancada' }, visor, ajustes));
}

// --- ajustes ---
function ajustes() {
  const a = D.ajustes;
  const mudar = async campos => { await pedir('ajustar', campos); await recarregar(); desenhar(); };
  const item = (titulo, ajuda, ...controles) => el('div', { class: 'item' }, el('div', {}, el('b', { textContent: titulo }), ajuda && el('p', { class: 'caminho', textContent: ajuda })), ...controles);
  const chave = (campo, nome) => el('input', { type: 'checkbox', class: 'chave', checked: a[campo], 'aria-label': nome, onchange: e => mudar({ [campo]: e.target.checked }) });
  const grupo = (nome, ...itens) => el('section', { class: 'grupo' }, el('h2', { textContent: nome }), el('div', {}, itens));
  const copia = el('select', { class: 'campo', 'aria-label': T`Cópia de segurança` }, D.copias.map(c => el('option', { value: c.arquivo, textContent: c.data.split('-').reverse().join('/') })));
  return el('div', { class: 'pagina' }, el('h1', { textContent: T`Ajustes` }),
    grupo(T`Jogo`,
      item('Rocket League', D.jogo_ok ? a.jogo : T`Não encontrei o jogo.`, el('button', { class: 'bt', textContent: T`Escolher`, onclick: escolherJogo })),
      item(T`Ao abrir o jogo`, T`O que acontece com o painel. Se ele fechar, o tempo de jogo não é contado.`, el('select', { class: 'campo', 'aria-label': T`Ao abrir o jogo`, onchange: e => mudar({ ao_jogar: e.target.value }) }, [['minimizar', T`Minimizar`], ['fechar', T`Fechar`], ['nada', T`Continuar aberto`]].map(([v, t]) => el('option', { value: v, textContent: t, selected: a.ao_jogar === v }))))),
    grupo(T`Deadzone`,
      item(T`Ao jogar`, T(MODOS[a.modo][1]), el('select', { class: 'campo', 'aria-label': T`Modo`, onchange: e => mudar({ modo: e.target.value }) }, Object.entries(MODOS).map(([v, [t]]) => el('option', { value: v, textContent: T(t), selected: a.modo === v })))),
      item(T`Motor do controle`, D.motor_falta || T`Pronto. Um controle por vez, de preferência no cabo USB.`, D.motor_falta && botaoMotor(), D.motor_instalado && el('button', { class: 'bt', textContent: T`Remover`, onclick: removerMotor }))),
    grupo(T`Painel`,
      item(T`Iniciar com o Windows`, '', chave('iniciar', T`Iniciar com o Windows`)),
      item(T`Avisar quando sair versão nova`, T`Você tem a ${D.versao}. O painel só pergunta ao GitHub qual é a última; nada é baixado sozinho.`, chave('avisar_versao', T`Avisar quando sair versão nova`)),
      item(T`Idioma`, T`No automático, segue o idioma do Windows.`, el('select', { class: 'campo', 'aria-label': 'Idioma / Language', onchange: async e => { await mudar({ idioma: e.target.value }); mostrarEstado(); } }, [['auto', T`Automático`], ['pt', 'Português'], ['en', 'English']].map(([v, t]) => el('option', { value: v, textContent: t, selected: a.idioma === v })))),
      item(T`Animações`, T`O boost e o emblema da Garagem.`, chave('animacoes', T`Animações`))),
    grupo(T`Segurança`,
      item(T`Logins salvos`, T`Protegidos pelo Windows. Só abrem no seu usuário deste PC.`, el('button', { class: 'bt', textContent: T`Abrir pasta`, onclick: () => pedir('abrir_dados') })),
      D.copias.length > 0 && item(T`Cópias de segurança`, T`Uma por dia, das últimas 10. Restaurar mantém os logins atuais.`, copia, el('button', { class: 'bt', textContent: T`Restaurar`, onclick: async () => { if (await confirmar(T`Restaurar cópia?`, T`Nomes, visual, perfis e ajustes voltam para como estavam nesse dia.`, T`Restaurar`) && (await pedir('restaurar', copia.value)).ok) { perfilAberto = null; await recarregar(); desenhar(); avisar(T`Cópia restaurada.`); } } }))));
}

// --- geral ---
// O que já vem escrito em index.html.
function pagina() {
  const abas = { garagem: T`Garagem`, controle: T`Controle`, natela: T`Na tela`, ajustes: T`Ajustes` };
  document.documentElement.lang = local();
  document.querySelector('.abas').setAttribute('aria-label', T`Áreas do painel`);
  document.querySelectorAll('[data-aba]').forEach(b => { b.textContent = abas[b.dataset.aba]; });
}
function desenhar() {
  if (!D) return;
  const rolagem = $('#palco').scrollTop;
  pararBoost && pararBoost(); pararBoost = null;
  document.body.classList.toggle('parado', !D.ajustes.animacoes);
  pagina();
  document.querySelectorAll('[data-aba]').forEach(b => b.setAttribute('aria-selected', String(b.dataset.aba === aba)));
  $('#palco').replaceChildren({ garagem, controle, natela, ajustes }[aba]());
  $('#palco').scrollTop = rolagem;
  previa();
}
function mostrarEstado() {
  $('#trabalho').hidden = !E.trabalho;
  $('#trabalho-texto').textContent = E.trabalho;
  $('#luzes').replaceChildren(...(versaoNova ? [el('button', { class: 'bt forte', textContent: T`Baixar versão ${versaoNova}`, onclick: () => pedir('abrir_download') })] : []), ...(E.motor?.ligado ? [el('span', { class: 'on', textContent: T`Motor ligado` })] : []), el('span', { class: E.jogo ? 'on' : '', textContent: E.jogo ? T`Jogo aberto` : T`Jogo fechado` }));
  document.querySelectorAll('#jogar, .modos button').forEach(b => { b.disabled = !!E.trabalho || E.jogo; });
}
document.querySelectorAll('[data-aba]').forEach(b => { b.onclick = () => { if (aba !== b.dataset.aba) { aba = b.dataset.aba; $('#palco').scrollTop = 0; desenhar(); } }; });
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') return fecharMenu();
  if (aba !== 'garagem' || !D || $('#janela').open || document.querySelector('.menu')) return;
  const i = D.contas.findIndex(c => c.id === escolhida), n = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (n && D.contas[i + n]) { escolhida = D.contas[i + n].id; desenhar(); $('#jogar')?.focus(); }
});
async function vigiar() {
  let r = null;
  try { r = await pywebview.api.estado(); } catch { /* painel fechando */ }
  if (r && r.ok) {
    const mudou = r.valor.jogo !== E.jogo || r.valor.conta !== E.conta;
    if (r.valor.motor.falha && !E.trabalho && E.motor && r.valor.motor.falha !== E.motor.falha) avisar(T`O motor do controle parou. ${r.valor.motor.falha}`, true);
    E = r.valor;
    mostrarEstado();
    if (mudou && !E.trabalho) { await recarregar(); if (aba === 'garagem' && !$('#janela').open) desenhar(); }
  }
  setTimeout(vigiar, E.trabalho ? 400 : 1500);
}
async function comecar() {
  if (!await recarregar()) return;
  desenhar(); mostrarEstado(); vigiar();
  const r = await pedir('novidade');
  if (r.ok && r.valor) { versaoNova = r.valor; mostrarEstado(); }
}
if (window.pywebview?.api?.inicial) comecar(); else window.addEventListener('pywebviewready', comecar, { once: true });
