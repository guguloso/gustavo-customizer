// nome: Hora de vidro
// autor: Gustavo
// sobre: Hora e data num cartão de vidro que distorce o papel de parede

opcoes({
  doze: { nome: 'Relógio de 12 horas', padrao: false },
  data: { nome: 'Mostrar a data', padrao: true },
  canto: { nome: 'Cantos', padrao: 22, de: 0, ate: 60 },
});
const DIAS = ['domingo', 'segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado'];
const MES = ['jan', 'fev', 'mar', 'abr', 'mai', 'jun', 'jul', 'ago', 'set', 'out', 'nov', 'dez'];
const d2 = (n) => String(n).padStart(2, '0');

widget({ largura: 180, altura: 164, quadros: 1 }, (c) => {
  c.vidro(0, 0, 180, 164, { canto: op.canto });
  const h = op.doze ? (hora.h % 12 || 12) : d2(hora.h);
  c.texto(h + ':' + d2(hora.m), 90, op.data ? 46 : 56, { tamanho: 44, peso: 600, cor: 'texto', lado: 'centro' });
  if (op.data) c.texto(DIAS[hora.semana] + ', ' + hora.dia + ' ' + MES[hora.mes - 1], 90, 102, { tamanho: 13, peso: 500, cor: 'texto', op: 0.7, lado: 'centro' });
});
