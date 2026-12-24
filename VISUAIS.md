# Como fazer um visual

Um visual é um script pequeno, em JavaScript, que muda o dock, a barra de cima e a ilha. Ele fica por cima das suas opções: ao desligar, tudo volta ao que era.

No app, abra **Visuais** e clique em **Novo script**. Mude, salve no Bloco de Notas e veja na hora.

```js
// nome: Neon calmo
// autor: seu nome
// sobre: Dock escuro com borda que muda de cor

dock.tamanho = 48;
dock.cantos = 80;
tema.acento = '#bf5af2';

dock.fundo = () => ({ cor: '#0b0b14', borda: cor(t * 40) });
```

Se tiver um erro, o app mostra a linha e continua com a última versão que funcionava.

## Movimento

Três funções são chamadas o tempo todo:

| Função | Devolve |
| --- | --- |
| `dock.icone = (i) => ({ ... })` | `x`, `y` (posição), `tamanho` (1 é o normal), `giro` (graus), `opacidade` (0 a 1), `brilho` (cor) |
| `dock.fundo = () => ({ ... })` | `cor`, `cor2`, `borda` |
| `barra.texto = () => '...'` | Um texto para a barra, uma vez por segundo |

Em `dock.icone`, `i` traz `n` (posição), `total`, `nome`, `aberto`, `frente` e `mouse` (0 longe, 1 em cima).

## O que dá para ler

| Nome | Conteúdo |
| --- | --- |
| `t` | Segundos desde que o visual começou |
| `pc` | `cpu`, `memoria` (em %), `baixando`, `enviando` (em KB/s) |
| `musica` | `titulo`, `artista`, `tocando` |
| `hora` | `h`, `m`, `s`, `dia`, `mes`, `ano`, `semana` (0 é domingo) |

Atalhos: `cor(matiz, saturação, luz)`, `mistura(cor1, cor2, quanto)` e as contas `sin`, `cos`, `abs`, `min`, `max`, `floor`, `round`, `sqrt`, `pow`, `random`, `PI`.

## Opções do dock

| Opção | Aceita | O que faz |
| --- | --- | --- |
| `dock.mostrar` | `true` ou `false` | Mostra o dock |
| `dock.tamanho` | 30 a 72 | Tamanho dos ícones |
| `dock.zoom` | 0 a 100 | Aumento ao passar o mouse |
| `dock.espaco` | 0 a 24 | Espaço entre os ícones |
| `dock.cantos` | 0 a 100 | 0 reto, 100 redondo |
| `dock.distancia` | 0 a 40 | Distância da borda da tela |
| `dock.esconder` | `'nunca'`, `'inteligente'`, `'sempre'` | Quando ele se esconde |
| `dock.nomes` | `true` ou `false` | Nome ao passar o mouse |
| `dock.programas` | `true` ou `false` | Botão Programas |
| `dock.lixeira` | `true` ou `false` | Lixeira |
| `dock.musica` | `true` ou `false` | Música dentro do dock |
| `dock.cor` | `'#ff4f8b'` | Cor do fundo |
| `dock.cor2` | `'#ff4f8b'` | Segunda cor, em degradê para a direita |
| `dock.borda` | `'#ff4f8b'` | Cor da borda, com brilho |
| `dock.opacidade` | 0 a 1 | Opacidade do fundo |
| `dock.ponto` | `'#ff4f8b'` | Cor da marca dos programas abertos |
| `dock.lado` | `'baixo'`, `'esquerda'`, `'direita'` | Lado da tela |
| `dock.mouse` | `'lupa'`, `'subir'`, `'luz'`, `'girar'`, `'nada'` | O que o ícone faz com o mouse em cima |
| `dock.abrindo` | `'pular'`, `'crescer'`, `'girar'`, `'piscar'`, `'tremer'`, `'nada'` | O que ele faz enquanto o programa abre |

## Opções da barra

| Opção | Aceita | O que faz |
| --- | --- | --- |
| `barra.mostrar` | `true` ou `false` | Mostra a barra |
| `barra.relogio` | `true` ou `false` | Relógio na barra |
| `barra.data` | `true` ou `false` | Data |
| `barra.segundos` | `true` ou `false` | Segundos |
| `barra.uso` | `true` ou `false` | Processador e memória |
| `barra.rede` | `true` ou `false` | Velocidade da internet |
| `barra.titulo` | `true` ou `false` | Título da janela |
| `barra.som` | `true` ou `false` | Botão de som |
| `barra.busca` | `true` ou `false` | Botão de busca |
| `barra.central` | `true` ou `false` | Central de controle |
| `barra.wifi` | `true` ou `false` | Botão de rede |
| `barra.setinha` | `true` ou `false` | Setinha dos apps abertos |
| `barra.cor` | `'#ff4f8b'` | Cor da barra |
| `barra.cor2` | `'#ff4f8b'` | Segunda cor, em degradê |
| `barra.opacidade` | 0 a 1 | Opacidade da barra |
| `barra.texto_cor` | `'#ff4f8b'` | Cor dos textos |
| `barra.borda` | `'#ff4f8b'` | Cor da borda |
| `barra.altura` | 24 a 52 | Altura |
| `barra.forma` | `'inteira'`, `'flutuante'` | Formato |
| `barra.folga` | 2 a 24 | Distância da borda, na flutuante |
| `barra.cantos` | 0 a 100 | Cantos, na flutuante |

## Opções da ilha

| Opção | Aceita | O que faz |
| --- | --- | --- |
| `ilha.mostrar` | `true` ou `false` | Mostra a ilha |
| `ilha.formato` | `'pilula'`, `'notch'` | Formato |
| `ilha.fundo` | `'musica'`, `'vidro'`, `'preta'`, `'propria'` | Fundo |
| `ilha.cor`, `ilha.cor2` | `'#ff4f8b'` | Cores do fundo próprio |
| `ilha.borda`, `ilha.texto_cor` | `'#ff4f8b'` | Borda e textos |
| `ilha.opacidade` | 20 a 100 | Opacidade |
| `ilha.largura` | 260 a 600 | Largura |
| `ilha.letra` | `true` ou `false` | Letra da música |
| `ilha.clima` | `true` ou `false` | Clima |

## Opções do tema e das janelas

| Opção | Aceita | O que faz |
| --- | --- | --- |
| `tema.acento` | `'#ff4f8b'` | Cor de destaque |
| `tema.modo` | `'escuro'`, `'claro'` | Claro ou escuro |
| `tema.icones` | iOS, Escuro, Vidro, Mangá, Rosa, Azul, Lilás, Menta, Pêssego, Pink, Fogo, Preto e branco | Estilo dos ícones |
| `tema.vidro` | `true` ou `false` | Efeito de vidro |
| `tema.forca` | 0 a 100 | Força do vidro |
| `tema.ritmo` | 40 a 250 | Velocidade das animações |
| `tema.balanco` | 0 a 100 | Quanto elas balançam |
| `tema.fonte_tamanho` | 80 a 125 | Tamanho das letras |
| `paineis.cor`, `paineis.borda` | `'#ff4f8b'` | Cor dos menus e painéis |
| `paineis.opacidade` | 0 a 1 | Opacidade deles |
| `paineis.cantos` | 0 a 180 | Cantos deles |
| `janelas.animacao` | `true` ou `false` | Animação ao minimizar |
| `janelas.estilo` | `'genio'`, `'escala'`, `'surgir'`, `'zoom'`, `'subir'`, `'cair'`, `'elastico'`, `'gelatina'`, `'onda'`, `'fita'`, `'porta'`, `'deslizar'`, `'voar'`, `'dissolver'`, `'nenhuma'` | Animação ao minimizar |
| `janelas.abrir`, `janelas.fechar` | Os mesmos nomes | Animação ao abrir e ao fechar |
| `janelas.transparente` | `true` ou `false` | Janelas transparentes |
| `janelas.transparencia` | 40 a 100 | Quanto |

## Opções da tela Programas

| Opção | Aceita | O que faz |
| --- | --- | --- |
| `programas.formato` | `'tela'`, `'esquerda'`, `'direita'`, `'menu'`, `'janela'`, `'lista'` | Formato |
| `programas.passar` | `'lado'`, `'baixo'` | Páginas ou rolagem |
| `programas.grade` | `'auto'`, `'3x3'`, `'4x3'`, `'4x4'`, `'5x4'`, `'6x4'`, `'7x5'`, `'8x5'` | Quantos por página |
| `programas.icone` | 32 a 96 | Tamanho dos ícones |
| `programas.colunas` | 0 a 14 | Colunas, 0 é automático |
| `programas.largura` | 300 a 700 | Largura da lateral e do menu |
| `programas.lista` | `true` ou `false` | Lateral em lista |
| `programas.cor` | `'#ff4f8b'` | Cor do fundo |
| `programas.opacidade` | 0 a 1 | Opacidade do fundo |

## Compartilhar

Em **Visuais**, clique no botão de compartilhar. O GitHub abre com tudo preenchido e você clica em **Create**. Para tirar do ar, feche a issue.

## Limites

O script roda isolado: sem arquivos, sem internet e sem abrir programas. Cada chamada tem 50 ms e o script inteiro, 16 MB de memória.
