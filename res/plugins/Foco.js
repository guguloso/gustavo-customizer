// nome: Foco
// autor: Gustavo
// sobre: Timer de foco e pausa na barra. Clique para começar ou parar

opcoes({
  foco: { nome: 'Minutos de foco', padrao: 25, de: 5, ate: 90 },
  pausa: { nome: 'Minutos de pausa', padrao: 5, de: 1, ate: 30 },
});
const agora = () => Date.now() / 1000;

barra(() => {
  const fim = lembrar('fim', 0), modo = lembrar('modo', 'foco');
  if (!fim) return { texto: 'Foco', icone: 'cadeado' };
  let r = fim - agora();
  if (r <= 0) {
    const novo = modo === 'foco' ? 'pausa' : 'foco';
    guardar('modo', novo);
    guardar('fim', agora() + op[novo] * 60);
    r = op[novo] * 60;
  }
  return { texto: (modo === 'foco' ? 'Foco ' : 'Pausa ') + floor(r / 60) + ':' + String(floor(r % 60)).padStart(2, '0'), cor: modo === 'foco' ? '#ff9f0a' : '#30d158' };
});
cliqueBarra(() => {
  if (lembrar('fim', 0)) { guardar('fim', 0); return; }
  guardar('modo', 'foco');
  guardar('fim', agora() + op.foco * 60);
});
