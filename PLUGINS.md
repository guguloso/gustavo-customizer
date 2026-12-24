# Como fazer um plugin

Um plugin põe um widget na área de trabalho ou um item na barra. É um arquivo `.plugin`, em JavaScript, e você faz tudo pelo app: abra **Plugins** e clique em **Novo plugin**.

```js
// nome: Relógio simples
// autor: seu nome
// sobre: As horas em letras grandes

widget({ largura: 220, altura: 96, quadros: 1 }, (c) => {
  c.fundo({ cor: '#101014', op: 0.6, canto: 24 });
  const h = String(hora.h).padStart(2, '0') + ':' + String(hora.m).padStart(2, '0');
  c.texto(h, 110, 48, { tamanho: 44, peso: 700, lado: 'centro' });
});
```

Os exemplos prontos ficam em [res/plugins](res/plugins).

## Tudo que existe

```
Um plugin é um arquivo de texto com final .plugin, em JavaScript, nesta pasta.
Salvou, ele muda na hora. Se tiver erro, a página Plugins mostra a linha.

CABEÇALHO (comentários no alto)
  // nome: Meu plugin
  // autor: seu nome
  // sobre: o que ele faz
  // internet: api.exemplo.com, outro.com     (só se precisar; a pessoa vê antes de ligar)

WIDGET NA ÁREA DE TRABALHO
  widget({ largura: 260, altura: 110, quadros: 1 }, (c) => { ... })
  quadros: quantas vezes por segundo ele se desenha (até 30). Use o menor que servir.

  c.fundo({ cor, op, canto, borda })
  c.texto(texto, x, y, { tamanho, peso, cor, op, lado: 'esquerda' | 'centro' | 'direita', largura })
  c.ret(x, y, largura, altura, { canto, cor, cor2, borda, op })
  c.bola(x, y, raio, { cor, op })
  c.linha(x1, y1, x2, y2, { cor, grossura, op })
  c.trilha([[x, y], [x, y]], { cor, grossura, op })
  c.anel(x, y, raio, valor de 0 a 1, { cor, grossura, op })
  c.icone(nome, x, y, { tamanho, cor, op })
  c.capa(x, y, lado, { canto, op })            capa da música
  Cores: '#ff4f8b', 'acento' ou 'texto'.
  Ícones: tocar pausar proxima anterior som mudo nota sol lua cpu memoria rede bluetooth energia
          cadeado calculadora baixar ajustes paleta tela sino lupa globo coracao imagem lixeira varinha

ITEM NA BARRA
  barra(() => 'texto')   ou   barra(() => ({ texto, cor, icone }))

CLIQUES
  clique((x, y) => { ... })       no widget
  cliqueBarra(() => { ... })      no item da barra
  Só dentro de um clique funcionam:
    abrir('https://...')
    fazer('tocar' | 'proxima' | 'anterior' | 'mudo' | 'programas' | 'central' | 'som' | 'tarefas' | 'papel' | 'ajustes')

OPÇÕES QUE A PESSOA MUDA
  opcoes({
    cor:    { nome: 'Cor', padrao: '#ffffff' },
    tempo:  { nome: 'Minutos', padrao: 25, de: 5, ate: 90 },
    letra:  { nome: 'Mostrar letra', padrao: true },
    moeda:  { nome: 'Moeda', padrao: 'Dólar', lista: ['Dólar', 'Euro'] },
  });
  Depois use op.cor, op.tempo...

O QUE DÁ PARA LER
  t (segundos), pc.cpu, pc.memoria, pc.baixando, pc.enviando (KB/s)
  musica.titulo, artista, tocando, pos, dur, linha, proxima
  hora.h, m, s, dia, mes, ano, semana (0 é domingo)
  clima.temp, desc, cidade       tema.acento, tema.claro       mouse.x, y, dentro
  Contas: sin cos abs min max floor round sqrt pow PI random, cor(matiz), mistura(cor1, cor2, quanto)

GUARDAR E BUSCAR
  guardar('nome', valor)   lembrar('nome', padrão)
  pedir('https://api.exemplo.com/dados', minutos)   devolve a última resposta, ou null enquanto espera

LIMITES
  O plugin roda isolado: não lê seus arquivos, não abre programas e só fala com os sites do cabeçalho.
  Cada chamada tem 50 ms e 24 MB de memória. Depois de cinco erros seguidos ele para.
```

## Compartilhar

Em **Plugins**, clique no botão de compartilhar. O GitHub abre com tudo preenchido e você clica em **Create**. Para tirar do ar, feche a issue.
