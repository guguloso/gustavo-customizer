// nome: Música de vidro
// autor: Gustavo
// sobre: O que está tocando, com botões, num cartão de vidro

opcoes({
  letra: { nome: 'Mostrar a letra', padrao: true },
  some: { nome: 'Sumir sem música', padrao: true },
  canto: { nome: 'Cantos', padrao: 22, de: 0, ate: 60 },
});

widget({ largura: 368, altura: 104, quadros: 4 }, (c) => {
  if (!musica.titulo) {
    if (op.some) return;
    c.vidro(0, 0, 368, 104, { canto: op.canto });
    c.texto('Sem música', 184, 42, { tamanho: 14, peso: 600, cor: 'texto', op: 0.7, lado: 'centro' });
    return;
  }
  c.vidro(0, 0, 368, 104, { canto: op.canto });
  c.capa(16, 16, 56, { canto: 12 });
  c.texto(musica.titulo, 86, 24, { tamanho: 14, peso: 700, cor: 'texto', largura: 160 });
  c.texto((op.letra && musica.linha) || musica.artista, 86, 45, { tamanho: 12, peso: 500, cor: 'texto', op: 0.7, largura: 160 });
  c.icone('anterior', 272, 44, { tamanho: 17, cor: 'texto' });
  c.bola(306, 44, 16, { cor: 'acento' });
  c.icone(musica.tocando ? 'pausar' : 'tocar', 306, 44, { tamanho: 16 });
  c.icone('proxima', 340, 44, { tamanho: 17, cor: 'texto' });
  c.ret(16, 86, 336, 3, { canto: 2, cor: 'texto', op: 0.18 });
  if (musica.dur > 1) c.ret(16, 86, max(3, 336 * musica.pos / musica.dur), 3, { canto: 2, cor: 'texto', op: 0.9 });
});
clique((x, y) => {
  if (y > 70 || !musica.titulo) return;
  if (x > 256 && x < 289) fazer('anterior'); else if (x >= 289 && x < 323) fazer('tocar'); else if (x >= 323) fazer('proxima');
});
