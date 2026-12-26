# Testes físicos da 0.4.0

O teste usou o executável da revisão `b46a6ca` no Nitro ANV15-51, BIOS V1.60, RTX 3050 Laptop 6 GB, PCI 25AC/171E1025. O Windows não listou o aplicativo NitroSense nos pacotes instalados nem os serviços NitroSense, AcerAgentService ou AcerHardwareService. Isso não exclui componentes residuais de driver.

## Instalação

O instalador original, iniciado pelo PowerShell 7 deste ambiente, não encontrou `Get-FileHash` no processo filho do Windows PowerShell. A falha ocorreu antes da troca do executável. Com o caminho dos módulos nativos definido apenas para o processo de teste, a atualização de 0.3.0 para 0.4.0 parou e reiniciou o monitor. O hash do executável instalado coincidiu com o da distribuição. O idioma, as preferências e o atalho de login foram preservados.

A falha foi reproduzida com `--verify` em perfil temporário. A correção em `Setup.cs` limita a busca de módulos do processo filho à pasta do Windows PowerShell. No mesmo terminal, o novo instalador passou pela verificação em perfil temporário e pela reinstalação real da 0.4.0 com o monitor ativo. O executável Rust permaneceu idêntico.

## Leituras e alterações

| Ensaio | Resultado |
|---|---|
| Desempenho na tomada | O comando temporário `mode performance --wmi` passou de Equilibrado para Desempenho com +100 MHz no núcleo P0 e +0 MHz na VRAM. Repetir o comando retornou `changed=false` e os mesmos valores. |
| Retirada da fonte | Com preferência temporária de Eco, a leitura na bateria confirmou Eco e ambos os ajustes em zero. O monitor registrou a troca. |
| Reconexão | Equilibrado, ventoinhas automáticas e ambos os ajustes em zero. A preferência de bateria voltou a Equilibrado. |
| Parada controlada | Uma segunda ativação de Desempenho confirmou +100/+0 MHz. Depois de `power stop`, o diagnóstico confirmou Equilibrado, +0/+0 MHz e monitor inativo. Após `power start`, havia um único monitor ativo. Este ensaio foi sequencial. A corrida entre escrita e parada foi coberta por simulação na auditoria. |
| Ventoinhas | Automático a 4.409/4.000 RPM e máximo a 7.461/7.092 RPM, na ordem CPU/GPU. Com metas de 5.000 RPM, o ajuste manual confirmou 65%/68% e 5.233 RPM em ambas. O teste usou preferências isoladas e terminou em automático. |
| Restauração | A execução direta do destino do atalho com `--login` restaurou Equilibrado e Automático a partir de Silencioso. Essa execução em terminal elevado não exercitou a entrada real no Windows nem a autorização interativa. |
| Teclado | Temporizador desligado e religado, leitura APGeAction `0x1E0000080000 → 0x80000 → 0x1E0000080000`. O usuário observou a iluminação apagar em cerca de 30 segundos. |
| USB | Ativação e desativação confirmadas em APGeAction `0x1E1F00 → 0x1E0F00 → 0x1E1F00`, mantendo o corte de 30%. A saída elétrica com o notebook desligado exige verificação separada. |
| Bateria | O firmware confirmou 80% → 100% → 80%. Após reativar o limite, a capacidade permaneceu em 35.897 de 45.107 mWh (79,58%) nas quatro amostras de dez em dez segundos. A taxa informada baixou de 22.578 para 163 mW. O Windows ainda indicava carga ativa. O comportamento é compatível com o limite, mas o corte sustentado exige observação mais longa. |

## Estado final e limites do teste

A 0.4.0 permaneceu instalada. Os hashes das preferências de modo, ventoinhas, idioma, perfis importados e atalho de login coincidiram com o backup da 0.3.0. Os registros do último evento de energia e da última restauração foram atualizados normalmente.

### Suspensão S3 na tomada

O Windows registrou dois pares de eventos Kernel-Power 42 e 107, com estado efetivo e de retorno 4 (S3). O monitor manteve o mesmo PID e horário de início. Após a última retomada, o registro de energia foi atualizado com a confirmação de Equilibrado e ventoinhas automáticas. A consulta independente pelo comando `v15-check` confirmou esses valores, CPU a 4.170 RPM, GPU a 3.809 RPM e ajustes de núcleo e VRAM em zero. O perfil inicial já era Equilibrado, portanto o teste confirma a retomada e a verificação das preferências, sem demonstrar a remoção de um overclock ativo durante a suspensão.

Em um novo ciclo na tomada, o comando `mode performance --wmi` ativou Desempenho temporariamente, preservando Equilibrado como preferência. Antes da suspensão, `v15-check` confirmou +100 MHz no núcleo P0 e +0 MHz na VRAM. Os eventos 42 e 107 confirmaram S3. O mesmo processo do monitor registrou a restauração de Equilibrado e Automático. Após a retomada, `v15-check` confirmou o modo salvo, ambos os ajustes em zero e 2.913/2.629 RPM na CPU/GPU. Não houve intervenção manual na recuperação. O teste confirma o estado final, sem distinguir se o driver já havia zerado o ajuste antes da ação do monitor.

No ciclo com Desempenho salvo para a tomada, o CLI confirmou +100 MHz no núcleo P0 e +0 MHz na VRAM antes da suspensão S3. Após os eventos 42 e 107, o mesmo monitor registrou `Verified ac: mode performance, fan auto.`. Duas leituras de `v15-check` separadas por pelo menos três segundos confirmaram +100/+0 MHz sem intervenção manual ou acúmulo observado. Ao encerrar o teste, o CLI salvou Equilibrado novamente na tomada e confirmou +0/+0 MHz. A preferência da bateria permaneceu em Equilibrado.

### Reinicialização e login na tomada

Antes de reiniciar, o CLI salvou Silencioso na tomada e aplicou Equilibrado apenas na sessão. O Windows iniciou às 14h36min35s. Um único monitor iniciou às 14h37min00s e o registro de restauração confirmou Silencioso e Automático às 14h37min03s. A leitura do firmware confirmou esses valores e ajustes de GPU e VRAM zerados. O usuário viu uma janela breve do CLI. O atalho executa `--login` minimizado e o monitor continua em segundo plano. Após a verificação, o CLI restaurou e salvou Equilibrado na tomada.

A hibernação estava desativada e permaneceu assim. Ainda falta verificar a alimentação física da porta USB com o notebook desligado. Os resultados valem para a configuração acima. As variantes de +200 MHz na VRAM e os demais modelos da família permanecem sem confirmação física.
