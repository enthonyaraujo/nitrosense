# Interface GTK4 para Windows x64

O instalador 0.5.0 inclui as bibliotecas GTK. Abra a GUI pelo atalho **NitroSense** ou pelo executável `%APPDATA%\npm\NitroSense-GUI\bin\nitrosense-gui.exe`. Na versão portátil, abra `NitroSense-GUI\bin\nitrosense-gui.exe` na pasta extraída. A GUI solicita elevação para acessar o hardware. No terminal, execute `nitrosense` ou `nitrosense tui` para abrir a TUI.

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

Em um terminal de administrador, execute `.\gui.ps1` com o mesmo caminho do GTK. Use apenas uma instalação de GTK e um checkout de confiança. Os cliques em modos, ventilação automática ou máxima e ajustes do dispositivo aplicam as mudanças imediatamente. Para o controle manual, escolha as duas metas de RPM e clique em **Aplicar**. Os modos e ajustes passam pelas verificações do mesmo backend da CLI.

Os indicadores Tomada e Bateria mostram a fonte atual. Os gráficos preservam as últimas 120 leituras de temperatura da sessão. Uma lacuna indica ausência de leitura. A engrenagem abre os três ajustes de dispositivo. Controles indisponíveis aparecem desativados.

## Origem

A interface em `src/gui/` adapta o desenho das ventoinhas, a paleta e a disposição dos componentes do [PNSense 0.3.0](https://github.com/enthonyaraujo/pnsense/tree/51e6ae0d6cfef7688310a6ed5deaf588ac93b30d), sob GPL-3.0-or-later. Consulte a [licença](../src/gui/COPYING). Os drivers e serviços Linux do PNSense não fazem parte do painel.
