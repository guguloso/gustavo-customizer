// nome: Monitor do PC
// autor: Gustavo
// sobre: Processador, memória e internet com histórico

opcoes({ cor: { nome: 'Cor da linha', padrao: '#30d158' } });
const cpu = [], N = 60;
const rede = (k) => k >= 1024 ? (k / 1024).toFixed(1).replace('.', ',') + ' MB/s' : k + ' KB/s';

widget({ largura: 300, altura: 190, quadros: 1 }, (c) => {
  cpu.push(pc.cpu); if (cpu.length > N) cpu.shift();
  c.fundo();
  c.anel(56, 56, 30, pc.cpu / 100, { grossura: 7, cor: pc.cpu > 85 ? '#ff453a' : op.cor });
  c.texto(pc.cpu + '%', 56, 46, { tamanho: 14, peso: 700, lado: 'centro' });
  c.texto('CPU', 56, 94, { tamanho: 11, op: 0.55, lado: 'centro' });
  c.anel(140, 56, 30, pc.memoria / 100, { grossura: 7, cor: pc.memoria > 90 ? '#ff453a' : '#0a84ff' });
  c.texto(pc.memoria + '%', 140, 46, { tamanho: 14, peso: 700, lado: 'centro' });
  c.texto('Memória', 140, 94, { tamanho: 11, op: 0.55, lado: 'centro' });
  c.texto('Baixando', 194, 30, { tamanho: 11, op: 0.55 });
  c.texto(rede(pc.baixando), 194, 44, { tamanho: 14, peso: 700 });
  c.texto('Enviando', 194, 68, { tamanho: 11, op: 0.55 });
  c.texto(rede(pc.enviando), 194, 82, { tamanho: 14, peso: 700 });
  if (cpu.length > 1) c.trilha(cpu.map((v, i) => [18 + (i + N - cpu.length) * 264 / (N - 1), 172 - v * 0.5]), { cor: op.cor, grossura: 2.5 });
});
clique(() => fazer('tarefas'));
