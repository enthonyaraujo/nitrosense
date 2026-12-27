# NitroSense

**Português do Brasil** · [English](README.en.md)

O NitroSense é um projeto independente para notebooks Acer Nitro com Windows x64. Monitore temperaturas, ajuste as ventoinhas e selecione o modo de desempenho pela interface gráfica (GUI), pelo painel interativo no terminal (TUI) ou pela linha de comando (CLI).

Os controles disponíveis dependem do modelo e da BIOS. O projeto usa Rust e WMI/ACPI e funciona sem o aplicativo ou os serviços oficiais da Acer.

![Interface gráfica do NitroSense com tema grafite e laranja e dados simulados](docs/screenshots/gui.png)

[Baixe a versão 0.5.0](https://github.com/enthonyaraujo/nitrosense/releases/tag/v0.5.0). Na versão de desenvolvimento, escolha Português (Brasil) ou English no instalador gráfico. A GUI e a TUI usam a mesma escolha. Para mudar, execute o instalador novamente e selecione **Atualizar ou reinstalar**.

O atalho **NitroSense** abre a interface gráfica. Se você já usa o atalho antigo, a atualização faz a troca automaticamente. Para o terminal, execute `nitrosense` ou `nitrosense tui`.

Na versão portátil, extraia o ZIP inteiro e abra `NitroSense-GUI\bin\nitrosense-gui.exe`. Veja o [guia da interface gráfica](docs/gui.md).

## Interface de terminal

![Painel do ANV15-51 no Windows Terminal com temperaturas, rotações das ventoinhas e modo Equilibrado ativo](docs/screenshots/painel.png)

<details>
<summary>Ver ajustes de bateria, iluminação do teclado e carregamento USB</summary>

Pressione <kbd>Tab</kbd> para alternar entre o painel de desempenho e os ajustes do dispositivo.

![Tela Dispositivo com limite de carga de 80%, temporizador de 30 segundos e carga USB com o PC desligado desativada](docs/screenshots/dispositivos.png)

</details>

## Compatibilidade e instalação

### Modelos suportados e testes físicos

A versão 0.5.0 para Windows x64 oferece controles de hardware em quatro modelos Nitro V 15. A disponibilidade de cada recurso depende das verificações de hardware e firmware.

| Modelo | Placa e BIOS | Suporte | Teste físico |
|---|---|---|---|
| **ANV15-51** | Sportage_RTH, V1.60 | Completo | ✅ [RTX 3050 Laptop 6 GB](docs/testes-fisicos-0.4.0.md) |
| ANV15-51 | Sportage_RTH, demais V1.xx e V2.xx | Experimental | Pendente |
| ANV15-41 | V1.xx ou V2.xx | Experimental | Pendente |
| ANV15-42 | V1.xx ou V2.xx | Experimental | Pendente |
| ANV15-52 | V1.xx ou V2.xx | Experimental | Pendente |
| Outros 56 modelos do [catálogo](docs/nitrosense-models.csv) | — | Somente diagnóstico | — |

### Como verificar e instalar

- Execute `nitrosense detect --json` para conferir identidade, IDs PCI, instâncias e assinaturas WMI. Em `interfaceEvidence`, `match` indica que os métodos esperados foram encontrados. Isso não comprova os códigos de firmware. Se `issues` indicar acesso limitado, repita em terminal elevado. Veja a [investigação dos modelos](docs/compatibilidade-nitrosense.md).
- Desempenho exige tomada, driver NVIDIA com NVML e uma das 12 combinações PCI documentadas. A RTX 3050 Laptop 6 GB (25AC/171E1025) foi testada fisicamente. As demais combinações são experimentais.
- Execute `dist\NitroSense-Setup.exe` ou use `dist\nitrosense.exe` diretamente. Para os comandos de hardware, abra um terminal como administrador. O painel e o atalho de login podem solicitar autorização pelo Windows.
- A instalação por usuário mantém o caminho `%APPDATA%\npm\nitrosense.exe` para compatibilidade. Feche o painel antes de atualizar ou remover. O instalador para o monitor de energia automaticamente e o reinicia após a atualização se ele estava ativo. A remoção preserva as preferências.
- A importação inicial copia o resumo dos cenários oficiais para `%LOCALAPPDATA%\NitroSense-CLI\preferences\profiles.json`, se disponível. Execute `nitrosense profiles` antes de remover o aplicativo da Acer se estiver usando o executável portátil. O comando exibe o cenário ativo no arquivo importado. Para consultar o estado real, use `status`.

## Controles básicos experimentais do Nitro V 15

Em um terminal de administrador, use `nitrosense detect --json` para inspecionar a identificação e `nitrosense v15-check --json` para testar as leituras sem alterar o firmware. O segundo comando informa o perfil, a máscara, temperaturas, RPM e opções básicas para a alimentação atual. Confira [os critérios e os testes](docs/compatibilidade-nitrosense.md#controles-experimentais-do-nitro-v-15).

Com `v15-basic`, use `status`, `rpm`, `hardware`, `mode quiet` ou `mode performance` (tomada), `mode balanced`, `mode eco` (bateria), `fan auto`, `fan max` ou `fan custom`. Cada operação repete as verificações. Evite controladores simultâneos.

Em **Manual** na interface gráfica, os botões **Auto** da CPU e da GPU são independentes. Desativar um deles aplica a meta exibida naquela barra. Na CLI, `nitrosense fan custom 4000 auto` ajusta apenas a CPU e `nitrosense fan custom auto 5000` ajusta apenas a GPU. O firmware controla o canal automático. Os modos mistos foram testados no ANV15-51 com BIOS V1.60.

Quando as duas ventoinhas indicam RPM positivo, `basicFans` inclui `custom` e o painel habilita **7** (CPU) e **8** (GPU). Pressione **A** para alternar o Auto da ventoinha selecionada. Em Manual, **←/→** aplicam a nova meta. Use `nitrosense fan custom 4000 5000` para pedir 4.000 RPM na CPU e 5.000 na GPU ou `nitrosense fan custom 4000` para ambas. As metas são aproximadas, de 1.000 a 8.000 em passos de 1.000. Confira `rpm`, `percent` e `withinTolerance` na resposta com `--json`. Não há regulação contínua. Volte ao automático com `nitrosense fan auto`.

O V15 salva modo e ventoinhas separadamente para **tomada e bateria**, por modelo e versão da BIOS. Ao trocar de fonte ou retomar da suspensão, o monitor confere o hardware e restaura as preferências da fonte atual. As ventoinhas manuais recuperam os percentuais confirmados. Depois de atualizar a BIOS, configure as duas fontes novamente.

Por exemplo, execute `nitrosense mode performance` na tomada e `nitrosense mode eco` na bateria. Confira os dois perfis com `nitrosense persist status`. Ao desconectar, o monitor remove os ajustes gerenciados da GPU. Ao reconectar, Desempenho só volta se estiver salvo para a tomada e as verificações da GPU passarem.

Pressione **Tab** no painel ou execute `nitrosense settings --json` para consultar cada ajuste. Use `battery-limit` para limitar a carga a 80%, `backlight-timeout` para apagar a iluminação após 30 segundos e `usb-charging` para alimentar a porta USB com o notebook desligado. Acrescente `on` ou `off` para alterar um ajuste. Por exemplo, `nitrosense battery-limit on`.

Cada opção depende das interfaces e leituras do firmware. O temporizador exige um teclado reconhecido de uma zona. O CLI preserva o brilho e o percentual de corte USB. Em `v15-check --json`, consulte `deviceSettings`. Um ajuste com `error` está indisponível e `writable: false` indica somente leitura. As outras opções continuam independentes. As demais variantes ainda precisam de validação física.

Em `v15-check --json`, compare `performanceTarget` (meta da Acer) com `gpuOffsetMHz` e `gpuMemoryOffsetMHz` (leituras P0). Se aparecer `gpuError`, confira o driver e os limites antes de usar Desempenho. Atualize pelo instalador se ainda estiver usando o monitor de uma versão anterior.

## Uso com perfil completo

~~~powershell
nitrosense models
nitrosense detect
nitrosense detect --json
nitrosense
nitrosense status --json
nitrosense hardware
nitrosense rpm
nitrosense profiles
nitrosense settings
nitrosense mode quiet|balanced|performance|eco
nitrosense fan auto|max
nitrosense fan custom 4000 5000
nitrosense battery-limit [on|off]
nitrosense backlight-timeout [on|off]
nitrosense usb-charging [on|off]
nitrosense power status|start|stop
nitrosense persist status|enable|disable|save|apply
nitrosense startup status|disable|restore
nitrosense --help
~~~

Escolha uma opção onde houver `|`. Omita `on` ou `off` para consultar a configuração. Todos os comandos de hardware usam a interface nativa. A forma `mode performance --wmi` continua disponível para aplicar uma vez sem salvar a preferência.

No painel, **Tab** troca de página, **↑/↓** ou **J/K** selecionam e **Enter** aplica. **R** atualiza, **W** consulta o firmware e **Q** ou **Esc** sai. Use um terminal de pelo menos 60 × 20.

Para rotação personalizada, escolha **7** (CPU) ou **8** (GPU) e pressione **A** para alternar entre Auto e Manual. Ao entrar em Manual, a meta exibida é aplicada. **←/→** ajustam em passos de 1.000 RPM sem mudar a outra ventoinha. Pela linha de comando, um valor controla ambas as ventoinhas. As metas entre 1.000 e 8.000 RPM são aproximadas. O firmware recebe percentuais, com piso de 30% no CLI. O ajuste exige duas rotações positivas e usa até três tentativas. Se o erro ultrapassar 250 RPM, os percentuais confirmados continuam ativos. Não há regulação contínua.

## Alimentação e desempenho

Na tomada, escolha silencioso, equilibrado ou desempenho. Na bateria, escolha equilibrado ou Eco. **Desempenho aplica +100 MHz no núcleo gráfico P0**. A VRAM fica sem escrita nos perfis de 0 MHz ou recebe +200 MHz conforme o modelo e o subsistema PCI. A saída do perfil restaura os ajustes gerenciados a zero. Evite usar outro controlador de overclock ou de ventoinhas em paralelo.

Ao aplicar modos, ventoinhas ou preferências salvas, o CLI inicia uma instância de `nitrosense.exe` em segundo plano na sessão do usuário. Ela aguarda eventos de energia e retomada do Windows. O monitor restaura preferências separadas por alimentação e remove o ajuste da GPU ao sair da tomada. Se o perfil ativo for incompatível e não houver outro salvo, usa o equilibrado. O comando `power status` mostra o último resultado. `power stop` encerra o monitor e desfaz o ajuste de GPU gerenciado pelo CLI. Não finalize o processo à força.

Use `persist save` para salvar o modo e as ventoinhas atuais e `persist apply` para restaurar a fonte atual. Nas novas instalações, a restauração ao entrar no Windows vem marcada por padrão. Atualizações preservam a escolha anterior. Para ativá-la depois, use `persist enable`. O Windows pode pedir permissão de administrador. `persist disable` remove o atalho e mantém as preferências. `startup` gerencia apenas tarefas antigas da interface gráfica da Acer.

Na instalação pelo Setup, o atalho usa `nitrosense-login.exe` para restaurar as preferências sem abrir o console. O iniciador encerra após a chamada. O processo `nitrosense.exe --power-worker` permanece em segundo plano aguardando os eventos do Windows. Na versão portátil, mantenha os dois executáveis juntos e execute `nitrosense persist enable` para atualizar o atalho. Sem o iniciador, o atalho tradicional pode exibir uma janela breve.

## Compilação e validação

Ao compilar do zero com Rust para `x86_64-pc-windows-gnu`, confira se as ferramentas do MinGW-w64, incluindo `dlltool.exe` e o montador `as.exe`, estão no `PATH`. O instalador pré-compilado dispensa essas ferramentas. Veja os [resultados da auditoria da 0.4.0](docs/auditoria-0.4.0.md).

Para gerar o instalador, prepare o [ambiente GTK4 UCRT64](docs/gui.md).

~~~powershell
cargo test --locked
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\install.ps1 -BuildSetup -GtkRoot C:\msys64\ucrt64
~~~

O instalador é verificado em um perfil temporário. Consulte os [testes físicos da 0.4.0](docs/testes-fisicos-0.4.0.md) e a [investigação inicial do ANV15-51](docs/investigacao-anv15-51.md).
