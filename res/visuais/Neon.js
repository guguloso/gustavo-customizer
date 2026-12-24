// nome: Neon
// autor: Gustavo
// sobre: Dock escuro com uma luz que percorre as cores e brilho no programa em uso.

tema.modo = 'escuro';
tema.acento = '#bf5af2';
dock.opacidade = 0.82;
dock.cantos = 70;

dock.fundo = () => ({
  cor: '#0b0b14',
  cor2: '#141026',
  borda: cor(t * 40, 100, 62),
});
dock.icone = (i) => ({
  brilho: i.frente ? cor(t * 40, 100, 62) : '',
});
