// nome: Onda
// autor: Gustavo
// sobre: Os ícones balançam como uma onda e param quando o mouse chega perto.

dock.tamanho = 48;
dock.espaco = 8;
dock.cantos = 100;
dock.zoom = 60;

// i.n = posição do ícone, i.mouse = de 0 (longe) a 1 (em cima)
dock.icone = (i) => ({
  y: sin(t * 2.4 - i.n * 0.55) * 4 * (1 - i.mouse),
  giro: sin(t * 2.4 - i.n * 0.55 + 1) * 3 * (1 - i.mouse),
});
