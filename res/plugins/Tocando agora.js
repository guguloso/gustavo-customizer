// nome: Tocando agora
// autor: Gustavo
// sobre: Capa, verso atual e controles da música

opcoes({
  letra: { nome: 'Mostrar a letra', padrao: true },
  fundo: { nome: 'Opacidade do fundo', padrao: 72, de: 0, ate: 100 },
});
const tempo = (s) => floor(s / 60) + ':' + String(floor(s % 60)).padStart(2, '0');

widget({ largura: 380, altura: 150, quadros: 4 }, (c) => {
  c.fundo({ op: op.fundo / 100 });
  c.capa(16, 16, 84, { canto: 16 });
  c.texto(musica.titulo || 'Nada tocando', 116, 18, { tamanho: 17, peso: 700, largura: 248 });
  c.texto(op.letra && musica.linha ? musica.linha : musica.artista, 116, 42, { tamanho: 13, op: 0.7, largura: 248 });
  const y = 84, itens = [['anterior', 200], [musica.tocando ? 'pausar' : 'tocar', 240], ['proxima', 280]];
  for (const [n, x] of itens) {
    const perto = abs(mouse.x - x) < 18 && abs(mouse.y - y) < 18;
    if (perto) c.bola(x, y, 17, { op: 0.14 });
    c.icone(n, x, y, { tamanho: n === 'pausar' || n === 'tocar' ? 22 : 17 });
  }
  const v = musica.dur ? min(1, musica.pos / musica.dur) : 0;
  c.ret(16, 118, 348, 4, { canto: 2, op: 0.18 });
  c.ret(16, 118, 348 * v, 4, { canto: 2, cor: 'acento' });
  c.texto(tempo(musica.pos), 16, 126, { tamanho: 11, op: 0.5 });
  c.texto(tempo(musica.dur), 364, 126, { tamanho: 11, op: 0.5, lado: 'direita' });
});
clique((x, y) => {
  if (abs(y - 84) > 20) return;
  if (abs(x - 200) < 20) fazer('anterior');
  if (abs(x - 240) < 20) fazer('tocar');
  if (abs(x - 280) < 20) fazer('proxima');
});
