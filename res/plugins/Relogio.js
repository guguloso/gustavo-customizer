// nome: Relógio
// autor: Gustavo
// sobre: Hora grande na área de trabalho, com data e clima

opcoes({
  cor: { nome: 'Cor da hora', padrao: '#ffffff' },
  fundo: { nome: 'Fundo', padrao: false },
  segundos: { nome: 'Barra dos segundos', padrao: true },
});
const DIAS = ['Domingo', 'Segunda', 'Terça', 'Quarta', 'Quinta', 'Sexta', 'Sábado'];
const MESES = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
const d2 = (n) => String(n).padStart(2, '0');

widget({ largura: 340, altura: 180, quadros: 1 }, (c) => {
  if (op.fundo) c.fundo();
  c.texto(d2(hora.h) + ':' + d2(hora.m), 170, 10, { tamanho: 92, peso: 700, cor: op.cor, lado: 'centro' });
  c.texto(DIAS[hora.semana] + ', ' + hora.dia + ' de ' + MESES[hora.mes - 1], 170, 120, { tamanho: 17, peso: 600, cor: op.cor, op: 0.85, lado: 'centro' });
  if (clima.temp) c.texto(clima.temp + '  ' + clima.desc, 170, 143, { tamanho: 13, cor: op.cor, op: 0.6, lado: 'centro' });
  if (op.segundos) { c.ret(70, 170, 200, 3, { canto: 2, op: 0.18 }); c.ret(70, 170, 200 * hora.s / 59, 3, { canto: 2, cor: 'acento' }); }
});
