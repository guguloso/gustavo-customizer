// nome: Calendário de vidro
// autor: Gustavo
// sobre: O mês inteiro num cartão de vidro

opcoes({ canto: { nome: 'Cantos', padrao: 22, de: 0, ate: 60 } });
const MESES = ['Janeiro', 'Fevereiro', 'Março', 'Abril', 'Maio', 'Junho', 'Julho', 'Agosto', 'Setembro', 'Outubro', 'Novembro', 'Dezembro'];

widget({ largura: 180, altura: 164, quadros: 0.2 }, (c) => {
  c.vidro(0, 0, 180, 164, { canto: op.canto });
  c.texto(MESES[hora.mes - 1] + ' ' + hora.ano, 90, 10, { tamanho: 12, peso: 700, cor: 'texto', lado: 'centro' });
  const ini = new Date(hora.ano, hora.mes - 1, 1).getDay(), fim = new Date(hora.ano, hora.mes, 0).getDate();
  const X = (d) => 18 + d * 24;
  'DSTQQSS'.split('').forEach((s, i) => c.texto(s, X(i), 31, { tamanho: 9, peso: 600, cor: 'texto', op: 0.5, lado: 'centro' }));
  for (let d = 1; d <= fim; d++) {
    const k = ini + d - 1, x = X(k % 7), y = 46 + floor(k / 7) * 18.5;
    if (d === hora.dia) c.bola(x, y + 7, 9, { cor: 'acento' });
    c.texto(d, x, y, { tamanho: 10.5, peso: d === hora.dia ? 700 : 500, cor: 'texto', op: d === hora.dia ? 1 : 0.85, lado: 'centro' });
  }
});
