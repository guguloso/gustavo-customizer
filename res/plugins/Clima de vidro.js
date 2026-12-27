// nome: Clima de vidro
// autor: Gustavo
// sobre: Temperatura e tempo da sua cidade num cartão de vidro

opcoes({ canto: { nome: 'Cantos', padrao: 22, de: 0, ate: 60 } });

widget({ largura: 180, altura: 164, quadros: 0.5 }, (c) => {
  c.vidro(0, 0, 180, 164, { canto: op.canto });
  c.texto(clima.cidade || 'Clima', 90, 30, { tamanho: 14, peso: 500, cor: 'texto', op: 0.8, lado: 'centro', largura: 156 });
  c.texto(clima.temp || '--', 94, 52, { tamanho: 42, peso: 600, cor: 'texto', lado: 'centro' });
  c.texto(clima.desc || 'Sem previsão agora', 90, 112, { tamanho: 13, peso: 500, cor: 'texto', op: 0.75, lado: 'centro', largura: 156 });
});
