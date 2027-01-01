# Histórico de versões

## 0.7.0 — Resposta mais rápida dos controles no Nitro V 15

### Novidades

- No perfil V15 básico, a interface gráfica atualiza o limite de carga, o temporizador do teclado, a carga USB e os botões globais **Automático** e **Máximo** assim que o firmware confirma o ajuste.
- Duas verificações adicionais continuam em segundo plano. Se o ajuste não se mantiver, a interface relê o estado do hardware e informa o erro. Uma nova escolha substitui a verificação pendente do mesmo controle.
- O aplicativo reutiliza a identificação do hardware por até 30 segundos e antecipa sua renovação. As leituras de temperatura, rotação e alimentação continuam vindo do notebook.

No ANV15-51 com BIOS V1.62, a mediana do tempo até a resposta ficar disponível para a interface caiu de 13,24 s para 314 ms em oito ações. Os tempos variam conforme a máquina e a carga do sistema. Veja as [medições e condições do teste](https://github.com/enthonyaraujo/nitrosense/blob/v0.7.0/docs/gui.md).

### Downloads para Windows x64

- **NitroSense-Setup.exe** — instalador gráfico. Para atualizar uma instalação existente, selecione **Atualizar ou reinstalar**.
- **NitroSense-0.7.0-windows-x64.zip** — versão portátil. Extraia a pasta inteira e abra `NitroSense-GUI\bin\nitrosense-gui.exe`.
- **SHA256SUMS.txt** — compare o hash do download com o resultado de `Get-FileHash` no PowerShell.

Consulte a [tabela de compatibilidade](https://github.com/enthonyaraujo/nitrosense/blob/v0.7.0/README.md) para conferir os modelos e recursos disponíveis.

## 0.6.0 — Instalador gráfico e controle independente das ventoinhas

### Novidades

- Escolha Português (Brasil) ou English no novo assistente de instalação. A interface gráfica e o painel do terminal usam o mesmo idioma. Para mudar depois, abra o instalador e selecione **Atualizar ou reinstalar**.
- A restauração de preferências ao entrar no Windows vem marcada por padrão. Ela funciona em segundo plano, sem abrir a GUI, e pode exigir autorização de administrador.
- Controle as ventoinhas da CPU e da GPU separadamente. No modo Manual da GUI, desative **Auto** para aplicar as RPM do controle deslizante. A outra ventoinha pode continuar no automático.
- A GUI mostra os planos disponíveis para a fonte de alimentação selecionada. O painel do terminal ganhou um layout mais compacto e continua acessível com `nitrosense`.
- A desinstalação agora trata registros de tarefas da Acer que já foram removidas.

### Downloads para Windows x64

- **NitroSense-Setup.exe** — instalador gráfico recomendado.
- **NitroSense-0.6.0-windows-x64.zip** — extraia a pasta inteira e abra `NitroSense-GUI\bin\nitrosense-gui.exe`. Os executáveis do terminal e de login ficam na raiz.
- **SHA256SUMS.txt** — compare o hash do download com o resultado de `Get-FileHash` no PowerShell.

Os controles dependem do modelo, da BIOS e da GPU. Consulte a [tabela de compatibilidade](https://github.com/enthonyaraujo/nitrosense/blob/v0.6.0/README.md).

## 0.5.0 — Interface gráfica para Windows x64

O NitroSense CLI agora inclui uma interface gráfica em Rust e GTK4, com tema preto e branco inspirado no ícone do aplicativo. A GUI está em português do Brasil. O terminal continua disponível em português e inglês.

### O que mudou

- Acompanhe temperaturas, RPM e as últimas 120 leituras no painel.
- Selecione o modo de energia e controle as ventoinhas em automático, máximo ou por metas de RPM.
- Use a engrenagem para abrir e fechar os ajustes de bateria, temporizador do teclado e carga USB. O painel permanece aberto durante a confirmação.
- O atalho **NitroSense** abre a GUI. A atualização migra o antigo atalho da TUI quando ele existe. Use `nitrosense` ou `nitrosense tui` para abrir a interface de terminal.

### Instalação

Feche os painéis abertos e execute **NitroSense-Setup.exe**. Para atualizar, escolha a opção 1. O Windows pode solicitar autorização de administrador ao abrir a GUI. As bibliotecas GTK necessárias acompanham o instalador.

Para uso portátil, extraia **NitroSense-0.5.0-windows-x64.zip** inteiro e abra `NitroSense-GUI\bin\nitrosense-gui.exe`. Mantenha a estrutura de pastas. O CLI e o iniciador de login ficam na raiz. Compare o SHA-256 do download com **SHA256SUMS.txt**.

Os controles dependem do modelo, da BIOS e da GPU. O painel foi testado no ANV15-51. Consulte a [compatibilidade](https://github.com/enthonyaraujo/nitrosense/blob/v0.5.0/README.md) e o [guia da GUI](https://github.com/enthonyaraujo/nitrosense/blob/v0.5.0/docs/gui.md).

## 0.4.0 — Suporte multimodelo para Nitro V 15

O NitroSense CLI para **Windows x64** agora identifica 60 modelos Acer e oferece controles de hardware para quatro modelos Nitro V 15. O aplicativo oficial do NitroSense continua dispensável.

### Compatibilidade

| Modelo | Suporte |
|---|---|
| ANV15-51 com placa Sportage_RTH, BIOS V1.60 e RTX 3050 Laptop 6 GB (25AC/171E1025) | Testado em hardware |
| ANV15-41, ANV15-42, ANV15-52 e outras configurações elegíveis do ANV15-51 | Experimental, sujeito às verificações de hardware e firmware |
| Outros 56 modelos do catálogo | Somente diagnóstico |

### Novidades desde a 0.3.0

- Consulte o catálogo com `nitrosense models` e o perfil do notebook com `nitrosense detect --json`. Em um Nitro V 15 elegível, use `nitrosense v15-check --json` para conferir as leituras sem alterar o firmware.
- O modo Desempenho na tomada usa os perfis Acer de 12 combinações de GPU e subsistema PCI. O núcleo P0 recebe +100 MHz. A VRAM permanece intacta ou recebe +200 MHz conforme o perfil. As variantes de +200 MHz ainda precisam de testes físicos.
- Os modelos elegíveis ganham ajuste manual das ventoinhas por metas de RPM, limite de carga de 80%, temporizador de teclado de 30 segundos e carregamento USB com o notebook desligado. O CLI verifica a disponibilidade de cada ajuste.
- O perfil experimental guarda modo e ventilação por modelo, BIOS e fonte de energia. O monitor restaura as preferências na troca de fonte e na retomada. A restauração no login é opcional.
- O painel, o iniciador e o instalador usam o novo ícone do NitroSense CLI.
- O novo iniciador evita abrir o console no login. O Windows ainda pode pedir autorização de administrador.
- Correções na recuperação do overclock, no encerramento do monitor, nas traduções do painel e no instalador iniciado pelo PowerShell 7.

### Instalação e atualização

Feche o painel e execute **NitroSense-CLI-Setup.exe**. Para atualizar, escolha a opção 1. O instalador preserva as preferências e gerencia a parada e a reinicialização do monitor ativo.

Para uso portátil, extraia **NitroSense-CLI-0.4.0-windows-x64.zip** e mantenha os dois executáveis juntos. Use um terminal de administrador para os comandos de hardware. Compare o SHA-256 do arquivo baixado com `SHA256SUMS.txt` usando `Get-FileHash` no PowerShell.

[Testes físicos no ANV15-51](https://github.com/enthonyaraujo/nitrosense/blob/a9fffea5b5060eb7f81935bc5097e8dc3a1f2624/docs/testes-fisicos-0.4.0.md) · [Matriz de compatibilidade](https://github.com/enthonyaraujo/nitrosense/blob/a9fffea5b5060eb7f81935bc5097e8dc3a1f2624/docs/compatibilidade-nitrosense.md) · [Alterações desde a 0.3.0](https://github.com/enthonyaraujo/nitrosense/compare/V0.3.0...v0.4.0)
