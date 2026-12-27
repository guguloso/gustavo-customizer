// nome: Ponteiros de vidro
// autor: Gustavo
// sobre: Relógio de ponteiro num cartão de vidro

opcoes({
  segundos: { nome: 'Ponteiro dos segundos', padrao: true },
  canto: { nome: 'Cantos', padrao: 22, de: 0, ate: 60 },
});

widget({ largura: 180, altura: 164, quadros: 1 }, (c) => {
  c.vidro(0, 0, 180, 164, { canto: op.canto });
  const X = 90, Y = 82, R = 62;
  c.bola(X, Y, R, { cor: tema.claro ? '#ffffff' : '#000000', op: 0.22 });
  for (let k = 0; k < 60; k++) {
    const a = k * PI / 30, f = k % 5 === 0, i = f ? R - 10 : R - 6;
    c.linha(X + sin(a) * i, Y - cos(a) * i, X + sin(a) * (R - 3), Y - cos(a) * (R - 3), { cor: 'texto', grossura: f ? 2 : 1, op: f ? 0.9 : 0.35 });
  }
  const p = (a, l, g, cor) => c.linha(X, Y, X + sin(a) * l, Y - cos(a) * l, { grossura: g, cor });
  p((hora.h % 12 + hora.m / 60) * PI / 6, 32, 4.5, 'texto');
  p((hora.m + hora.s / 60) * PI / 30, 47, 3, 'texto');
  if (op.segundos) p(hora.s * PI / 30, 50, 1.4, 'acento');
  c.bola(X, Y, 3.6, { cor: 'acento' });
});
