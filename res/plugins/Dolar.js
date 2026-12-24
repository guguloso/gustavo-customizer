// nome: Dólar
// autor: Gustavo
// sobre: Cotação na barra, atualizada a cada 10 minutos
// internet: economia.awesomeapi.com.br

opcoes({ moeda: { nome: 'Moeda', padrao: 'Dólar', lista: ['Dólar', 'Euro', 'Bitcoin'] } });
const COD = { 'Dólar': 'USD', 'Euro': 'EUR', 'Bitcoin': 'BTC' };

barra(() => {
  const m = COD[op.moeda], r = pedir('https://economia.awesomeapi.com.br/json/last/' + m + '-BRL', 10);
  const v = r && r[m + 'BRL'];
  if (!v) return '';
  const n = +v.bid, sobe = +v.pctChange >= 0;
  return { texto: (m === 'BTC' ? 'BTC ' + round(n / 1000) + ' mil' : m + ' ' + n.toFixed(2).replace('.', ',')), cor: sobe ? '#30d158' : '#ff6961' };
});
cliqueBarra(() => abrir('https://www.google.com/search?q=cotacao+' + COD[op.moeda] + '+hoje'));
