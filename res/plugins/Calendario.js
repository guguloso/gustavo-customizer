// nome: Calendário
// autor: Gustavo
// sobre: O mês de hoje. Clique nas setas para ver outros

const MESES = ['Janeiro', 'Fevereiro', 'Março', 'Abril', 'Maio', 'Junho', 'Julho', 'Agosto', 'Setembro', 'Outubro', 'Novembro', 'Dezembro'];
let salto = 0;

widget({ largura: 280, altura: 270, quadros: 1 }, (c) => {
  const p = new Date(hora.ano, hora.mes - 1 + salto, 1);
  const ini = p.getDay(), n = new Date(p.getFullYear(), p.getMonth() + 1, 0).getDate();
  c.fundo();
  c.texto(MESES[p.getMonth()] + ' ' + p.getFullYear(), 20, 16, { tamanho: 16, peso: 700 });
  c.trilha([[229, 21], [223, 27], [229, 33]], { cor: '#ffffff', grossura: 2.2, op: 0.8 });
  c.trilha([[251, 21], [257, 27], [251, 33]], { cor: '#ffffff', grossura: 2.2, op: 0.8 });
  'DSTQQSS'.split('').forEach((d, i) => c.texto(d, 32 + i * 36, 50, { tamanho: 11, peso: 600, op: 0.45, lado: 'centro' }));
  for (let d = 1; d <= n; d++) {
    const k = ini + d - 1, x = 32 + (k % 7) * 36, y = 86 + floor(k / 7) * 32, hoje = salto === 0 && d === hora.dia;
    if (hoje) c.bola(x, y, 14, { cor: 'acento' });
    c.texto(d, x, y - 9, { tamanho: 13, peso: hoje ? 700 : 500, op: hoje ? 1 : 0.85, lado: 'centro' });
  }
});
clique((x, y) => {
  if (y > 42) { salto = 0; return; }
  if (abs(x - 226) < 14) salto--;
  if (abs(x - 254) < 16) salto++;
});
