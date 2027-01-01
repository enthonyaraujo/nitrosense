# Interface GTK4 para Windows x64

O instalador 0.7.0 inclui as bibliotecas GTK. Abra a GUI pelo atalho **NitroSense** ou pelo executável `%APPDATA%\npm\NitroSense-GUI\bin\nitrosense-gui.exe`. Na versão portátil, abra `NitroSense-GUI\bin\nitrosense-gui.exe` na pasta extraída. A GUI solicita elevação para acessar o hardware. No terminal, execute `nitrosense` ou `nitrosense tui` para abrir a TUI.

A compilação padrão do CLI continua sem GTK. A feature `gui` habilita o comando de desenvolvimento e `desktop` gera a versão gráfica sem console. Para montar o instalador completo, use `.\install.ps1 -BuildSetup -GtkRoot C:\msys64\ucrt64` após preparar o ambiente abaixo.

## Preparação

Use o Rust para o alvo `x86_64-pc-windows-gnu` e um ambiente MSYS2 UCRT64. No terminal do MSYS2 atualizado, instale as dependências.

```sh
pacman -S --needed mingw-w64-ucrt-x86_64-gtk4 mingw-w64-ucrt-x86_64-pkgconf mingw-w64-ucrt-x86_64-binutils
```

Na raiz do repositório, abra a prévia pelo PowerShell.

```powershell
.\gui.ps1 -Preview -GtkRoot C:\msys64\ucrt64
```

Sem `-GtkRoot`, o script usa `.tools\msys64\ucrt64` no projeto. A prévia usa dados simulados, não acessa o hardware e descarta as escolhas ao fechar.

## Painel real

Em um terminal de administrador, execute `.\gui.ps1` com o mesmo caminho do GTK. Use apenas uma instalação de GTK e um checkout de confiança. Os cliques em modos, ventilação automática ou máxima e ajustes do dispositivo aplicam as mudanças imediatamente.

Em **Manual**, cada botão **Auto** controla apenas a ventoinha ao lado. Desative-o para aplicar a meta de RPM exibida. Solte a barra para enviar uma nova meta ou use o teclado e faça uma pausa. Reative **Auto** para devolver esse canal ao firmware. A outra ventoinha mantém o controle automático ou seu percentual manual confirmado. Ao passar de **Máximo** para **Manual**, as duas começam em **Auto**.

O plano de energia mostra apenas os perfis disponíveis para a fonte atual e o modelo. Os modos e ajustes passam pelas verificações do mesmo backend da CLI.

Os indicadores Tomada e Bateria mostram a fonte atual. Os gráficos preservam as últimas 120 leituras de temperatura da sessão. Uma lacuna indica ausência de leitura. A engrenagem abre os três ajustes de dispositivo. Controles indisponíveis aparecem desativados.

## Confirmação dos ajustes no perfil V15 básico

Para o limite de carga, temporizador do teclado, USB e botões globais **Automático** e **Máximo**, o painel atualiza o controle assim que o firmware confirma a mudança. A primeira consulta ocorre após 100 ms. Se o valor ainda não mudou, há novas tentativas após mais 150 e 250 ms, sem repetir a escrita. O teclado mantém a conferência adicional de brilho. A CLI, o controle manual de RPM e os modos de energia mantêm o fluxo anterior.

Após a confirmação inicial, o painel confere o ajuste novamente depois de 500 ms e, em seguida, após mais 2,5 s. Um novo ajuste do mesmo controle substitui a verificação pendente. A preferência das ventoinhas só é salva após validar a fonte de energia, o modo e, em **Máximo**, a rotação de ambas. Em caso de divergência, o painel consulta o estado real e exibe o erro. Se o usuário pedir para fechar durante a verificação, a janela aguarda sua conclusão.

O inventário do Windows vale por até 30 s, com renovação em segundo plano a partir de 20 s. A identidade do notebook é conferida a cada sessão. Sensores, alimentação e valores dos ajustes são lidos do hardware. A consulta inicial, a expiração do inventário ou uma falha de leitura podem aumentar o tempo de resposta.

### Medição física em 01/01/2027

Nitro ANV15-51, BIOS V1.62, na tomada e em Equilibrado. Comparação da revisão `895227c` com a versão otimizada, em compilações de teste com GTK. Uma medição por ação após a leitura inicial do painel. O intervalo começa no processamento do comando e termina quando a resposta está disponível para o GTK. Não inclui fila de cliques, desenho da janela ou tempo mecânico até as ventoinhas atingirem a rotação desejada.

| Ação | Resposta anterior | Nova resposta | Última verificação na versão nova |
| --- | ---: | ---: | ---: |
| Desativar limite de carga | 15.562 ms | 263 ms | 3.313 ms |
| Ativar limite de carga | 12.494 ms | 282 ms | 3.319 ms |
| Desativar temporizador do teclado | 13.984 ms | 345 ms | 3.385 ms |
| Ativar temporizador do teclado | 11.101 ms | 362 ms | 3.409 ms |
| Ativar carga USB | 15.463 ms | 251 ms | 3.301 ms |
| Desativar carga USB | 15.130 ms | 222 ms | 3.284 ms |
| Ventoinhas em Máximo | 10.053 ms | 542 ms | 3.898 ms |
| Ventoinhas em Automático | 8.189 ms | 503 ms | 3.897 ms |

As preferências de teste ficaram isoladas. A leitura final confirmou o limite de 80%, o temporizador de 30 s, a carga USB desativada com corte em 30% e ambas as ventoinhas em Automático.

## Origem

A interface em `src/gui/` adapta o desenho das ventoinhas, a paleta e a disposição dos componentes do [PNSense 0.3.0](https://github.com/enthonyaraujo/pnsense/tree/51e6ae0d6cfef7688310a6ed5deaf588ac93b30d), sob GPL-3.0-or-later. Consulte a [licença](../src/gui/COPYING). Os drivers e serviços Linux do PNSense não fazem parte do painel.
