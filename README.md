<div align="center">

# Gustavo Customizer

O Windows com cara de Mac: barra no topo, dock, Dynamic Island e papel de parede animado.

<a href="https://github.com/guguloso/gustavo-customizer/raw/main/baixar/GustavoCustomizer-Setup.exe"><img src="imagens/baixar.svg" alt="Baixar para Windows" height="56"></a>

Windows 10 ou 11, 64 bits. Grátis e de código aberto.

<img src="imagens/tela.jpg" alt="A barra, a ilha tocando música, o dock e o app" width="860">

</div>

## Instalar

1. Baixe no botão acima e abra o arquivo.
2. Se aparecer "O Windows protegeu o computador", clique em **Mais informações > Executar assim mesmo**. Isso acontece porque o programa não tem assinatura paga.
3. Escolha o que quer e clique em **Instalar**. Não precisa de administrador.

O app avisa quando sai versão nova e pergunta antes de trocar.

## O que ele faz

- **Barra, dock e ilha** no lugar da barra de tarefas, com música, letra, clima e avisos
- **Papel de parede animado** com motor próprio: vídeos, fotos e cenas do Wallpaper Engine
- **Alt+Tab** com prévia de cada janela
- **Print e gravador de tela**, conta-gotas e terminal suspenso
- **Otimização**: privacidade, energia, memória e apps que vêm com o Windows, tudo com desfazer

| Atalho | |
| --- | --- |
| `Ctrl` `Alt` `V` | Configurações |
| `Ctrl` `Alt` `W` | Trocar o papel de parede |
| `Print Screen` | Print de uma área |
| `Ctrl` `Alt` `G` | Gravar a tela |

## Remover

**Configurações do Windows > Aplicativos > Gustavo Customizer > Desinstalar.** A barra de tarefas, o tema e o papel de parede voltam ao que eram.

<details>
<summary><b>O que vai para a internet</b></summary>

- Letra da música: nome e artista, para lrclib.net
- Clima: a cidade, para open-meteo.com
- Descobrir: a sua busca, para os sites escolhidos
- Atualização: consulta este repositório. Desliga em **Geral > Avisar de versão nova**

</details>

<details>
<summary><b>Compilar o código</b></summary>

Feito em Rust, sem framework de interface: Direct2D, Direct3D 11 e a API do Windows.

No Linux (Debian ou Ubuntu):

```sh
sudo apt install mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release
```

O programa sai em `target/x86_64-pc-windows-gnu/release/GustavoCustomizer.exe`. Se o nome do arquivo tiver "Setup", ele abre como instalador.

| Pasta | |
| --- | --- |
| `src/casca.rs`, `topo.rs`, `dock.rs`, `ilha.rs` | Barra, dock e ilha |
| `src/cena.rs`, `shader.rs`, `script.rs`, `particulas.rs`, `we.rs` | Motor das cenas |
| `src/papel.rs`, `palco.rs`, `hub.rs`, `oficina.rs` | Papéis de parede e download |
| `src/paginas.rs`, `ui.rs` | O app de configurações |
| `src/instala.rs`, `janelinha.rs`, `atualiza.rs` | Instalador e atualização |

</details>

## Feito por

[guguloso](https://github.com/guguloso) e [Claude](https://claude.com), da Anthropic.

## Licença

[MIT](LICENSE). Ícones [Phosphor](https://phosphoricons.com) (MIT), logotipos Font Awesome Free (CC BY 4.0), fonte [Inter](https://rsms.me/inter) (OFL 1.1) e temas de ícones adaptados do [SQL OS](https://github.com/trippinginmylaces/SQL-OS) (MIT). A ideia da ilha veio de [dynamic-island-for-windows](https://github.com/rajsriv/dynamic-island-for-windows).

Sem ligação com Apple, Microsoft, Valve ou Wallpaper Engine.
