// nome: Painel do PC
// autor: Gustavo
// sobre: A barra mostra o uso do PC ou a música, e o dock esquenta junto com o processador.

barra.segundos = true;
dock.opacidade = 0.8;

const n1 = (v) => String(round(v));

barra.texto = () =>
  musica.tocando
    ? musica.titulo + ' · ' + musica.artista
    : 'CPU ' + n1(pc.cpu) + '%  RAM ' + n1(pc.memoria) + '%';

// azul quando está tranquilo, vermelho quando o processador trabalha
dock.fundo = () => ({
  cor: mistura('#12233f', '#5a1420', pc.cpu / 100),
  borda: mistura('#3d8bff', '#ff4d4d', pc.cpu / 100),
});
