'use strict';
// Todo desenho recebe só cores validadas (#rrggbb) e nomes de listas fixas.
const mistura = (cor, alvo, q) => '#' + [1, 3, 5].map(i => {
  const a = parseInt(cor.slice(i, i + 2), 16), b = parseInt(alvo.slice(i, i + 2), 16);
  return Math.round(a + (b - a) * q).toString(16).padStart(2, '0');
}).join('');

const ESTAMPAS = {
  hexagonos: c => `<pattern id="ID" width="42" height="72" patternUnits="userSpaceOnUse" patternTransform="scale(.8)"><path d="M21 0v12L0 24v24l21 12v12M21 12l21 12v24L21 60" fill="none" stroke="${c}" stroke-width="4"/></pattern>`,
  faixas: c => `<pattern id="ID" width="46" height="46" patternUnits="userSpaceOnUse" patternTransform="skewX(-24)"><path d="M0 0h22v46H0z" fill="${c}"/></pattern>`,
  setas: c => `<pattern id="ID" width="38" height="46" patternUnits="userSpaceOnUse"><path d="M0 0h17l21 23-21 23H0l21-23z" fill="${c}"/></pattern>`,
  ondas: c => `<pattern id="ID" width="60" height="24" patternUnits="userSpaceOnUse"><path d="M0 12q15-16 30 0t30 0" fill="none" stroke="${c}" stroke-width="7"/></pattern>`,
  raios: c => `<pattern id="ID" width="54" height="64" patternUnits="userSpaceOnUse"><path d="M31 2 10 35h14l-6 27 25-36H29z" fill="${c}"/></pattern>`,
  grade: c => `<pattern id="ID" width="26" height="26" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0h13v13H0zM13 13h13v13H13z" fill="${c}"/></pattern>`,
  pontos: c => `<pattern id="ID" width="24" height="24" patternUnits="userSpaceOnUse"><circle cx="6" cy="6" r="5" fill="${c}"/><circle cx="18" cy="18" r="3" fill="${c}"/></pattern>`,
  cometa: c => `<pattern id="ID" width="76" height="34" patternUnits="userSpaceOnUse" patternTransform="rotate(-14)"><path d="M2 8 48 3a5 5 0 0 1 0 10zM26 25l38-4a4 4 0 0 1 0 8z" fill="${c}"/></pattern>`,
};
let serie = 0;
function estampa(nome, cor) {
  const id = 'e' + (++serie), fundo = mistura(cor, '#000000', .16), traco = mistura(cor, '#ffffff', .3);
  return `<svg class="fundo" aria-hidden="true"><defs>${(ESTAMPAS[nome] || ESTAMPAS.faixas)(traco).replace('ID', id)}</defs><rect width="100%" height="100%" fill="${fundo}"/><rect width="100%" height="100%" fill="url(#${id})"/></svg>`;
}

const ICONES = {
  bola: '<circle cx="12" cy="12" r="9"/><path class="v" d="m12 8 3.800 2.800-1.500 4.400H9.700l-1.500-4.400zM12 3v5m8.500 1.200-4.700 1.600m1.700 8.500-3.200-4.100m-7.800 4.100 3.200-4.100M3.500 9.200l4.700 1.600"/>',
  foguete: '<path d="M12 2c4 3 5 7 5 11l-2 4H9l-2-4c0-4 1-8 5-11zM6 13l-3 5 5-1zM18 13l3 5-5-1zM10 18h4l-2 5z"/><circle class="v" cx="12" cy="9.500" r="1.800"/>',
  coroa: '<path d="m2 7 5 4 5-8 5 8 5-4-2 11H4zM4 20h16v2H4z"/>',
  raio: '<path d="M14 1 4 14h6l-2 9L20 9h-7z"/>',
  chama: '<path d="M13 1c1 5 7 7 7 14a8 8 0 0 1-16 0c0-4 2-6 4-8 0 3 1 4 2 4 2-2 1-6 3-10z"/><path class="v" d="M12 13c2 2 3 3 3 5a3 3 0 0 1-6 0c0-2 2-3 3-5z"/>',
  estrela: '<path d="m12 1 3.200 7.200 7.800.8-5.900 5.200 1.800 7.700L12 18l-6.900 3.900 1.800-7.700L1 9l7.800-.8z"/>',
  escudo: '<path d="M12 1 21 4v7c0 6-4 10-9 12-5-2-9-6-9-12V4z"/><path class="v" d="m8 11 3 3 5-6"/>',
  trofeu: '<path d="M7 2h10v2h4v4c0 3-2 4-4.500 4-.800 1.600-2 2.600-3.500 3v3h4v3H7v-3h4v-3c-1.500-.400-2.700-1.400-3.500-3C5 12 3 11 3 8V4h4z"/>',
  fantasma: '<path d="M4 22V11a8 8 0 0 1 16 0v11l-3-2-2.500 2L12 20l-2.500 2L7 20z"/><circle class="v" cx="9" cy="11" r="1.300"/><circle class="v" cx="15" cy="11" r="1.300"/>',
  caveira: '<path d="M12 2c6 0 9 4 9 8 0 3-1 5-4 6v5H7v-5c-3-1-4-3-4-6 0-4 3-8 9-8z"/><circle class="v" cx="8.500" cy="10.500" r="1.800"/><circle class="v" cx="15.500" cy="10.500" r="1.800"/><path class="v" d="M10.500 21v-3m3 3v-3"/>',
  alvo: '<circle cx="12" cy="12" r="10"/><circle class="v" cx="12" cy="12" r="6"/><circle class="v" cx="12" cy="12" r="2"/>',
};
function emblema(icone, cor, nome) {
  const claro = mistura(cor, '#ffffff', .25), escuro = mistura(cor, '#050a1c', .55);
  const letra = [...(nome || '?')][0].toUpperCase().replace(/[<&]/g, '?');
  const miolo = icone === 'letra' || !ICONES[icone]
    ? `<text x="32" y="44" text-anchor="middle" font-family="Bahnschrift,Arial" font-weight="700" font-size="35" fill="#fff">${letra}</text>`
    : `<g transform="translate(16 16) scale(1.333)" fill="#fff" stroke-linejoin="round"><style>.v{fill:none;stroke:${escuro};stroke-width:1.700}</style>${ICONES[icone].replaceAll('class="v"', `fill="none" stroke="${escuro}" stroke-width="1.700"`)}</g>`;
  return `<svg class="icone" viewBox="0 0 64 64" aria-hidden="true"><path d="M32 1 59 16.500v31L32 63 5 47.500v-31z" fill="${claro}"/><path d="M32 5 55.500 18.500v27L32 59 8.500 45.500v-27z" fill="${escuro}"/><path d="M32 9 52 20.500v23L32 55 12 43.500v-23z" fill="${cor}"/>${miolo.replace(/<style>.*?<\/style>/, '')}</svg>`;
}

function arena(cor) {
  // Campo visto de trás do gol: céu, arquibancada, refletores, gramado em perspectiva.
  const torcida = Array.from({ length: 190 }, (_, i) => {
    const l = i % 5, x = (i * 53.7) % 1200, tons = ['#26376f', '#324686', '#1f8bff', '#ff7a1a', '#3d529a'];
    return `<rect x="${x.toFixed(0)}" y="${170 + l * 17}" width="9" height="8" fill="${tons[(i * 7) % 5]}" opacity="${.35 + (i % 3) * .2}"/>`;
  }).join('');
  const raias = Array.from({ length: 10 }, (_, i) =>
    `<path d="M${600 + (i - 5) * 95} 288 ${600 + (i - 5) * 340} 520h170L${600 + (i - 4.5) * 95} 288z" fill="#fff" opacity=".045"/>`).join('');
  const luz = x => `<path d="M${x} 46 ${x - 210} 520h420z" fill="url(#feixe)"/><rect x="${x - 44}" y="28" width="88" height="24" rx="4" fill="#dcebff"/><rect x="${x - 3}" y="52" width="6" height="110" fill="#22315f"/>`;
  return `<svg class="cena" viewBox="0 0 1200 520" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
  <defs><linearGradient id="ceu" x2="0" y2="1"><stop stop-color="#0a112a"/><stop offset="1" stop-color="${mistura(cor, '#0a112a', .62)}"/></linearGradient>
  <linearGradient id="campo" x2="1"><stop stop-color="#123a86"/><stop offset=".5" stop-color="#17305f"/><stop offset="1" stop-color="#7c3a1c"/></linearGradient>
  <linearGradient id="feixe" x2="0" y2="1"><stop stop-color="#dcebff" stop-opacity=".22"/><stop offset="1" stop-color="#dcebff" stop-opacity="0"/></linearGradient>
  <linearGradient id="sombra" x2="1"><stop stop-color="#070d22" stop-opacity=".88"/><stop offset=".62" stop-color="#070d22" stop-opacity="0"/></linearGradient>
  <pattern id="rede" width="18" height="31" patternUnits="userSpaceOnUse"><path d="M9 0v5l-9 5v11l9 5v5M9 5l9 5v11l-9 5" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="1.500"/></pattern></defs>
  <path fill="url(#ceu)" d="M0 0h1200v520H0z"/>
  <path fill="#131e45" d="M0 150q600-52 1200 0v140H0z"/>${torcida}
  <path fill="#0e1737" d="M0 262h1200v30H0z"/><path fill="${cor}" d="M0 262h1200v5H0z"/>
  <path fill="url(#campo)" d="M0 288h1200v232H0z"/>${raias}
  <path d="M0 288h1200M600 288v232" stroke="#fff" stroke-opacity=".55" stroke-width="4"/>
  <ellipse cx="600" cy="400" rx="250" ry="54" fill="none" stroke="#fff" stroke-opacity=".5" stroke-width="5"/>
  <path d="M770 288V168h290v120" fill="url(#rede)" stroke="${mistura(cor, '#ffffff', .35)}" stroke-width="9" stroke-linejoin="round"/>
  ${luz(150)}${luz(1090)}<path fill="url(#sombra)" d="M0 0h1200v520H0z"/></svg>`;
}

// Rastro de boost atrás do emblema. Para sozinho quando a janela não está à vista.
function boost(tela, cor, ativo) {
  const c = tela.getContext('2d'), p = [];
  let vivo = true, antes = 0;
  function quadro(t) {
    if (!vivo || !tela.isConnected) return;
    requestAnimationFrame(quadro);
    if (document.hidden || !ativo() || t - antes < 30) return;
    antes = t;
    const L = tela.clientWidth, A = tela.clientHeight;
    if (tela.width !== L || tela.height !== A) { tela.width = L; tela.height = A; }
    c.clearRect(0, 0, L, A);
    const x = L * .91 - Math.min(innerWidth * .31, 350) / 2, y = A * .5;
    for (let i = 0; i < 3; i++) p.push({ x: x + 40, y: y + (Math.random() - .5) * 120, v: 5 + Math.random() * 7, r: 5 + Math.random() * 13, v2: (Math.random() - .5) * 1.4, a: 1 });
    for (let i = p.length - 1; i >= 0; i--) {
      const q = p[i];
      q.x += q.v; q.y += q.v2; q.a -= .022; q.r *= .975;
      if (q.a <= 0) { p.splice(i, 1); continue; }
      c.globalAlpha = q.a * .75;
      c.fillStyle = q.a > .72 ? '#fff3d6' : q.a > .4 ? cor : mistura(cor, '#0a112a', .35);
      c.beginPath();
      for (let k = 0; k < 6; k++) c.lineTo(q.x + q.r * Math.cos(k * 1.047 + q.a * 4), q.y + q.r * Math.sin(k * 1.047 + q.a * 4));
      c.fill();
    }
    c.globalAlpha = 1;
  }
  requestAnimationFrame(quadro);
  return () => { vivo = false; };
}
