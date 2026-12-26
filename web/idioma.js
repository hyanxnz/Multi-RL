'use strict';
// T`Remover ${nome}?` procura "Remover {0}?" no inglês que o painel mandou. Sem tradução, fica o português.
function T(texto, ...valores) {
  const chave = texto.raw ? texto.reduce((s, p, i) => `${s}{${i - 1}}${p}`) : texto;
  return (D?.textos?.[chave] ?? chave).replace(/\{(\d)\}/g, (_, i) => valores[i]);
}
// Marca um texto que só será traduzido na hora de mostrar, com T(texto).
const N = texto => texto[0];
// Datas e números no jeito de cada idioma.
const local = () => D?.idioma !== 'en' ? 'pt-BR' : navigator.language.startsWith('en') ? navigator.language : 'en-GB';
