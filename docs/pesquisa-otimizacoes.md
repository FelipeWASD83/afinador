# Pesquisa: otimizações do Afinador

Data: 2026-12-11 · Projeto: afinador

## Pergunta

Quais ajustes de Windows 11 entram no Afinador (app em Rust, sem scripts PowerShell), com que
mecanismo exato, como conferir o estado de cada um, e quais ficam de fora por serem placebo,
arriscados ou proibidos pelas regras do projeto. Regra de entrada: só entra o que tem medição ou
fonte confiável (Microsoft, Intel, NVIDIA, AMD, veículos com medição real). Conferido num PC com
Windows 11 Pro 26H2 (build 26300).

Resumo honesto antes de tudo: num PC desses, quase nada do que os "otimizadores" vendem muda FPS.
O que tem fonte para jogo é pouco (HAGS, otimizações para jogos em janela, Modo de Jogo, gravação
em segundo plano desligada) e num Windows atualizado costuma **já estar no estado bom**. O valor real do Afinador
está em: tirar lixo pré-instalado, cortar propaganda e telemetria opcional, limpar temporários,
mostrar o que roda na inicialização e diagnosticar coisas que o usuário não vê (XMP, ReBAR, PCIe,
taxa de atualização, antivírus ativo). E numa tela honesta de "o que a gente não faz".

## Recomendação

Três classes:

- **Recomendado**: entra no botão "Otimizar tudo".
- **Opcional**: aparece com interruptor próprio, desligado por padrão, com o aviso do risco.
- **Diagnóstico**: só mostra o estado e, quando der, abre a tela certa do Windows. Não muda nada.

### Jogos

| id | Classe | Observação |
|---|---|---|
| `game_mode_on` | Recomendado | Garante o padrão do Windows (ligado). |
| `hags_on` | Recomendado | Só age se a placa suporta e está desligado. Exigido pelo DLSS Frame Generation. |
| `windowed_games_optimizations_on` | Recomendado | Flip model para DX10/DX11 em janela e sem borda. |
| `background_recording_off` | Recomendado | Desliga só o "Gravar o que aconteceu"; a Xbox Game Bar fica. |
| `power_plan_status` | Diagnóstico | Mostra o plano. Não troca: a Intel diz que Equilibrado e Alto desempenho rendem igual no Arrow Lake atualizado. |
| `game_dnd_status` | Diagnóstico | "Não perturbe ao jogar" mora num blob binário sem documentação; só abre a tela. |
| `vrr_windowed` | Fora por enquanto (incerto) | Grafia do valor diverge entre fontes; ver "Confirmado / inferência / incerto". |

### Windows em segundo plano

| id | Classe | Observação |
|---|---|---|
| `widgets_off_policy` | Recomendado | Política `AllowNewsAndInterests = 0` (vale no Pro). |
| `recall_off` | Recomendado quando existir | Não se aplica num PC de teste (o recurso Recall não existe aqui). |
| `onedrive_uninstall` | Opcional | Só libera o botão depois de checar pastas redirecionadas e arquivos só na nuvem. |
| `startup_inventory` | Ferramenta (por item) | Lista e desliga entradas de inicialização do jeito do Gerenciador de Tarefas (reversível). |
| `startup_store_apps` | Diagnóstico | Mostra o estado das tarefas de inicialização de apps da Store; mudar fica com Configurações. |
| `tray_inventory` | Diagnóstico | Lista os ícones da bandeja conhecidos e quais estão rodando. |
| `antivirus_status` | Diagnóstico | Diz qual antivírus está de fato ativo e por que o MsMpEng ocupa memória. |
| Serviços | Nenhum | Nenhum serviço passou na regra de evidência (ver Excluídos). |

### Apps pré-instalados (remover do usuário e desprovisionar)

| Grupo | Classe |
|---|---|
| Clipchamp, Notícias, Obter Ajuda, Hub de Comentários, Power Automate, To Do, Microsoft 365 Copilot (OfficeHub), Outlook novo, Dev Home, Dicas, Paciência, Pessoas, Cortana, Mapas, Teams pessoal, LinkedIn | Recomendado (os que estiverem instalados) |
| Clima, Microsoft Bing (BingSearch), Assistência Rápida, Copilot, Vincular ao Celular e Dispositivos conectados, Web Experience Pack | Opcional |
| Store, Xbox e Gaming Services, Game Bar, Calculadora, Fotos, Bloco de Notas, Paint, Ferramenta de Captura, Terminal, Câmera, Edge, WebView2, Media Player, Relógio, Gravador de Som, Notas Autoadesivas, codecs e extensões de mídia, App Installer | Nunca remover |
| `stop_app_reinstall` (impedir volta dos apps promocionais) | Recomendado |

### Privacidade (sem quebrar o Windows Update)

| id | Classe |
|---|---|
| `telemetry_required_only` | Recomendado |
| `advertising_id_off` | Recomendado |
| `tailored_experiences_off` | Recomendado |
| `third_party_suggestions_off` | Recomendado |
| `settings_suggestions_off` | Recomendado |
| `tips_notifications_off` | Recomendado |
| `lockscreen_tips_off` | Recomendado |
| `activity_history_off` | Recomendado |
| `feedback_prompts_off` | Recomendado |
| `start_recommendations_off` | Opcional |
| `bing_in_start_search_off` | Opcional (efeito no 26H2 não confirmado) |
| `inking_typing_personalization_off` | Opcional (pode afetar ditado online) |

### Limpeza

| id | Classe |
|---|---|
| `clean_user_temp` | Recomendado (só arquivos com mais de 7 dias) |
| `clean_windows_temp` | Recomendado (idem) |
| `clean_delivery_optimization` | Recomendado |
| `component_store_cleanup` | Opcional (pode levar até 1 hora) |
| `empty_recycle_bin` | Opcional, sempre com confirmação |
| `clean_windows_update_download` | Opcional avançado, com pré-condições |
| Caches de shader | Nunca apagar (lista em Itens) |

### Diagnóstico de hardware

`ram_xmp_status`, `ram_channels`, `resizable_bar_status`, `pcie_link_status`, `gpu_driver_age`,
`display_refresh_status`, `hags_status`, `vbs_status`: todos Diagnóstico.

### Limites do projeto (valem acima de qualquer item)

- **Nunca escrever nem apagar nada nas políticas dos navegadores** (`HKLM\SOFTWARE\Policies\BraveSoftware`,
  `...\Google\Chrome`, `...\Microsoft\Edge` e os equivalentes em HKCU), **nem no DNS das placas de rede ou no
  arquivo hosts.** Ferramentas de proteção, controle parental e de empresa usam exatamente esses lugares, e toda
  política faz o navegador mostrar "Gerenciado pela organização". Por isso os itens "Edge Startup Boost por
  política" e "Edge/Chrome/Brave BackgroundModeEnabled" ficaram **fora**. O Startup Boost do Edge ainda pode ser
  cortado pela entrada `MicrosoftEdgeAutoLaunch_*` no inventário de inicialização (não é política).
- **Nada de kernel**: nenhum driver, `bcdedit`, modo de teste, filtro.
- **Nenhum PowerShell**: tudo por registro (API `RegSetValueExW` e afins), SCM, PackageManager
  (WinRT), Task Scheduler (COM), Shell API e WMI/CIM.

## Itens

Convenções: "padrão" é o que o Windows faz sem o valor; "ausente" é o valor não existir. Toda
escrita guarda o valor anterior (ou o fato de estar ausente) num arquivo de desfazer do app.
Valores HKCU são do usuário logado: se o app eleva para outra conta (usuário padrão digitando
senha de administrador), o HKCU do processo elevado é o da outra conta. O app deve gravar HKCU
pelo processo sem elevação e só o HKLM pelo elevado (ou carregar o hive do usuário certo).
`HKCU\Software\Policies` só é gravável por administrador (inferência: a ACL padrão dá só leitura
ao usuário; conferir no código e cair para o processo elevado do mesmo usuário).

### Jogos

#### `game_mode_on`
- **Nome:** Modo de Jogo ligado / Game Mode on
- **O que faz:** o Windows prioriza o jogo em foco e, segundo a Microsoft (via guias que citam a
  página dela), não instala driver pelo Windows Update nem mostra aviso de reinício durante o jogo.
- **Categoria:** fps (estabilidade, não média)
- **Evidência:** é o padrão do Windows 11. Medições independentes são fracas e se contradizem: em
  jogos limitados pela GPU não muda nada; houve casos de perda pequena em jogo limitado pela CPU
  (MakeUseOf, Maximum PC Guides). Por isso o app só **garante o padrão**, não vende ganho.
- **Risco:** baixo, é o padrão.
- **Mecanismo:** `HKCU\Software\Microsoft\GameBar`, valor `AutoGameModeEnabled`, REG_DWORD.
  Aplicado = `1` ou ausente. Padrão do Windows = ausente (equivale a ligado). Para aplicar, gravar
  `1` só se estiver `0`. Desfazer: voltar ao valor anterior.
- **Checar:** ausente ou `1` = aplicado; `0` = não aplicado. Não existe "não se aplica".
- **Admin:** não. **Reinício:** não (vale no próximo jogo).

#### `hags_on`
- **Nome:** Agendamento de GPU acelerado por hardware / Hardware-accelerated GPU scheduling
- **O que faz:** a GPU passa a agendar o próprio trabalho em vez do Windows.
- **Categoria:** fps (pré-requisito)
- **Evidência:** a Nixxes e a CD Projekt RED documentam que o DLSS Frame Generation **exige**
  HAGS ligado; a Nixxes diz que no Windows 11 ele já vem ligado. Em FPS puro, sem FG, não achei
  medição recente confiável de ganho: o motivo de entrar é não deixar FG/MFG indisponível.
- **Risco:** baixo.
- **Mecanismo:** `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers`, valor `HwSchMode`,
  REG_DWORD. `2` = ligado, `1` = desligado. Padrão = ausente (o driver decide). Só gravar `2` se a
  checagem disser que a placa suporta e está desligado. Desfazer: voltar ao anterior (normalmente
  apagar o valor).
- **Checar:** **não confiar no registro**. O valor pode estar ausente com o HAGS ligado. Usar `D3DKMTQueryAdapterInfo` com
  `KMTQAITYPE_WDDM_2_7_CAPS`, que devolve `D3DKMT_WDDM_2_7_CAPS` com `HwSchSupported`,
  `HwSchEnabled` e `HwSchEnabledByDefault` (abrir o adaptador com
  `D3DKMTOpenAdapterFromLuid`, LUID vindo do DXGI). Aplicado = `HwSchEnabled` na GPU dedicada.
  Não se aplica = `HwSchSupported = 0` (ex.: um iGPU Intel aparece como `AlwaysOff`).
- **Admin:** sim. **Reinício:** sim.

#### `windowed_games_optimizations_on`
- **Nome:** Otimizações para jogos em janela / Optimizations for windowed games
- **O que faz:** jogos DX10/DX11 em janela ou sem borda passam do modelo "blt" para o "flip",
  o que, segundo a Microsoft, reduz a latência de quadro e habilita Auto HDR e VRR.
- **Categoria:** fps (latência e ritmo de quadro)
- **Evidência:** página de suporte da Microsoft. Não diz se é padrão no 24H2+; ligar o Auto HDR
  liga isto junto.
- **Risco:** baixo (raro jogo antigo incompatível; o Windows só aplica "se compatível").
- **Mecanismo:** `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`, valor
  `DirectXUserGlobalSettings`, REG_SZ no formato `Chave=Valor;Chave=Valor;`. Aplicado =
  par `SwapEffectUpgradeEnable=1`. O app tem que **ler a string, trocar ou acrescentar só esse
  par e preservar os outros** (num PC de teste há `AutoHDREnable=1;`). Desfazer: restaurar a string
  anterior inteira.
- **Checar:** par `=1` = aplicado; `=0` = não aplicado; par ausente = "padrão do Windows,
  desconhecido" (tratar como não aplicado e oferecer). Não se aplica: Windows 10.
- **Admin:** não. **Reinício:** reabrir o jogo.

#### `background_recording_off`
- **Nome:** Gravação em segundo plano desligada / Background recording ("Record what happened") off
- **O que faz:** desliga o buffer contínuo de vídeo da Game Bar. A Game Bar, o atalho Win+Alt+R e
  as capturas manuais continuam.
- **Categoria:** fps
- **Evidência:** a própria Microsoft (blog do Xbox) diz que a gravação em segundo plano
  "provavelmente afeta o desempenho, exceto nas GPUs mais fortes", e por isso vem desligada. O LTT
  Labs (ago/2026) mediu a gravação ativa da Game Bar custando ~1 fps de média numa RTX 5060. O
  custo é pequeno, mas é contínuo e não serve para nada se o usuário não usa.
- **Risco:** baixo.
- **Mecanismo:** `HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR`, valor
  `HistoricalCaptureEnabled`, REG_DWORD. Aplicado = `0`. Padrão = `0`/ausente. **Não** mexer em
  `AppCaptureEnabled` nem em `HKCU\System\GameConfigStore\GameDVR_Enabled` (desligariam a captura
  toda, o que o pedido não quer).
- **Checar:** `0` ou ausente = aplicado; `1` = não aplicado. Não se aplica: pacote
  `Microsoft.XboxGamingOverlay` ausente ou política `HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR\AllowGameDVR = 0`
  (captura já bloqueada).
- **Admin:** não. **Reinício:** não.

#### `power_plan_status` (diagnóstico)
- **Nome:** Plano de energia / Power plan
- **O que mostra:** plano ativo e, se for Equilibrado, o modo de energia (sobreposição).
- **Evidência:** a Intel atribuiu parte do desempenho ruim do Arrow Lake no lançamento à falta do
  pacote PPM no Windows, pior no plano Equilibrado; com o Windows 26100.2314+ e BIOS novo, a
  KitGuru (jan/2025) registrou que "o plano Equilibrado agora se comporta igual ao Alto
  desempenho". Antes do conserto, a Puget mediu até 20% de diferença em carga leve e recomendou
  Alto desempenho, com +5 W em repouso. A Microsoft documenta que o controle "Modo de energia" só
  existe com Equilibrado. Conclusão: **trocar de plano não dá FPS no Arrow Lake atualizado**; o
  Afinador não troca. "Desempenho máximo" (Ultimate) está nos excluídos.
- **Mecanismo de leitura:** `PowerGetActiveScheme` (powrprof). Sobreposição: `HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes`,
  valores `ActiveOverlayAcPowerScheme` (GUIDs da Microsoft: `961cc777-2547-4f9d-8174-7d86181b8a7a`
  melhor bateria, `ded574b5-45a0-4f42-8737-46345c09c238` melhor desempenho; vazio = padrão).
  Mostrar também se o build é ≥ 26100.2314 (`CurrentBuild`/`UBR`), que é o requisito da Intel.

#### `game_dnd_status` (diagnóstico)
- **Nome:** Não perturbe ao jogar / Do Not Disturb when playing a game
- **O que mostra:** nada automático. A regra "Ativar o não perturbe automaticamente ao jogar"
  existe em Configurações > Sistema > Notificações (página da Microsoft), mas o estado mora em
  `HKCU\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.donotdisturb.quietmoment$quietmomentlist`
  (blob binário, conferido num PC de teste), sem formato documentado. Escrever ali é chute.
- **Mecanismo:** botão que abre `ms-settings:notifications`.

### Windows em segundo plano

#### `widgets_off_policy`
- **Nome:** Desligar Widgets (política) / Turn off Widgets (policy)
- **O que faz:** desliga o painel de Widgets inteiro, incluindo o botão da barra de tarefas.
- **Categoria:** ram / background
- **Evidência:** política documentada pela Microsoft (NewsAndInterests CSP), vale no **Pro**. A
  própria Microsoft diz (out/2026) que carregar os Widgets só sob demanda libera **mais de 200 MB**
  em PCs de 8 GB; em PC de 32 GB o pré-carregamento continua (inferência a partir disso). Medido
  aqui: com a política em `0`, não há nenhum processo `Widgets.exe`/`WidgetService.exe`.
  O atalho `TaskbarDa` (HKCU) só esconde o botão e, no 24H2+, a escrita é barrada pelo driver UCPD
  (relatos da ElevenForum e da NTLite); por isso o app usa a política, não o `TaskbarDa`.
- **Risco:** baixo (some o painel; o app Clima continua existindo).
- **Mecanismo:** `HKLM\SOFTWARE\Policies\Microsoft\Dsh`, valor `AllowNewsAndInterests`,
  REG_DWORD. Aplicado = `0`. Padrão = ausente (permitido). Desfazer: apagar o valor.
- **Checar:** `0` = aplicado; ausente ou `1` = não aplicado. Não se aplica = pacote
  `MicrosoftWindows.Client.WebExperience` ausente (não há Widgets) ou Windows 10.
- **Admin:** sim. **Reinício:** sair e entrar (inferência; o efeito no painel costuma ser
  imediato após reiniciar o Explorer).

#### `recall_off`
- **Nome:** Remover o Recall / Remove Recall
- **O que faz:** tira o componente Recall e apaga as capturas salvas.
- **Categoria:** privacy / disk
- **Evidência:** WindowsAI CSP da Microsoft. `AllowRecallEnablement = 0`: "o componente fica
  desabilitado e os bits do Recall são removidos; capturas salvas são apagadas; exige reinício".
  Vale no Pro, Windows 11 24H2 26100.3915+.
- **Risco:** baixo (irreversível para as capturas já salvas; o app avisa).
- **Mecanismo:** `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI`, valor
  `AllowRecallEnablement`, REG_DWORD `0`. Complemento: `DisableAIDataAnalysis` REG_DWORD `1` no
  mesmo caminho (não salvar capturas). Padrão: ausentes.
- **Checar:** só oferecer se existir o recurso opcional `Recall` (`Win32_OptionalFeature` com
  `Name='Recall'`, ou `DismGetFeatureInfo`). Sem o recurso = **não se aplica** (é recurso de PC
  Copilot+). Com o recurso: política `0` = aplicado.
- **Admin:** sim. **Reinício:** sim.

#### Copilot (sem item próprio)
- A política `TurnOffWindowsCopilot` está **marcada como obsoleta** pela Microsoft e a própria
  página diz que ela **não vale para a nova experiência do Copilot** (o app da Store). A
  `RemoveMicrosoftCopilotApp` **não vale no Pro**. Então o Copilot entra só como app removível
  (`Microsoft.Copilot`, opcional). O pacote
  `Microsoft.MicrosoftOfficeHub` hoje se chama "Microsoft 365 Copilot" na Store e está na lista de
  remoção recomendada.

#### `onedrive_uninstall`
- **Nome:** Desinstalar o OneDrive / Uninstall OneDrive
- **O que faz:** roda o desinstalador oficial do OneDrive.
- **Categoria:** background / ram
- **Evidência:** é o desinstalador da própria Microsoft; o ganho é um processo a menos na
  inicialização. Sem medição de FPS (não é item de jogo).
- **Risco:** **médio**. Se as pastas Área de Trabalho/Documentos/Imagens estiverem redirecionadas
  para o OneDrive (Known Folder Move) ou houver arquivos só na nuvem, o usuário "perde" acesso
  local a eles.
- **Mecanismo:** ler `UninstallString` em
  `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe` (instalação por
  máquina) ou em `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe` (por
  usuário) e executar esse exe com os argumentos que estão lá (`CreateProcessW`, não shell). Neste
  PC: `"C:\Program Files\Microsoft OneDrive\26.183.0920.0005\OneDriveSetup.exe" /uninstall /allusers`.
  **Não montar o caminho na mão**: a pasta muda com a versão e o OneDrive do 24H2+ vem por
  máquina em `Program Files`, não em `%LOCALAPPDATA%`.
- **Travas antes de liberar o botão:**
  1. Known Folder Move: ler `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders`
     (`Desktop`, `Personal`, `My Pictures`, `My Music`, `My Video`,
     `{374DE290-123F-4565-9164-39C4925E467B}` = Downloads), expandir variáveis e ver se algum
     começa pela raiz do OneDrive (`HKCU\Software\Microsoft\OneDrive\Accounts\<conta>\UserFolder`
     ou a variável `OneDrive`). Se sim: bloquear e explicar.
  2. Arquivos só na nuvem: percorrer a pasta do OneDrive com `FindFirstFileExW` (lê atributos sem
     baixar o arquivo) e procurar `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (0x00400000),
     `FILE_ATTRIBUTE_RECALL_ON_OPEN` (0x00040000) ou `FILE_ATTRIBUTE_OFFLINE` (0x00001000). Se
     houver: avisar quantos e quanto ocupam na nuvem.
- **Checar:** chave `Uninstall\OneDriveSetup.exe` ausente nos dois lugares = aplicado; presente =
  não aplicado. Não se aplica: nunca (sempre dá para checar).
- **Admin:** sim para `/allusers`. **Reinício:** não. Desfazer: reinstalar pela Store
  (`winget install Microsoft.OneDrive` ou o instalador da Microsoft).

#### `startup_inventory`
- **Nome:** Inicialização / Startup apps
- **O que faz:** lista tudo que abre com o Windows e desliga do mesmo jeito que o Gerenciador de
  Tarefas (reversível, não apaga a entrada original).
- **Categoria:** background / ram
- **Evidência:** é o mecanismo do próprio Gerenciador de Tarefas. O formato binário não tem
  documentação oficial; as fontes forenses (Windows IR, Hexacorn) concordam e eu conferi num PC de teste.
- **Risco:** baixo (por item, com desfazer).
- **Mecanismo:** para cada valor de
  `HKCU|HKLM\Software\Microsoft\Windows\CurrentVersion\Run` e
  `HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run` e para cada atalho das pastas
  Inicializar (`FOLDERID_Startup`, `FOLDERID_CommonStartup`), o estado fica em
  `...\Explorer\StartupApproved\Run`, `...\Run32` (entradas 32 bits do HKLM) e
  `...\StartupFolder`, um valor REG_BINARY de **12 bytes** com o mesmo nome da entrada:
  - bytes 0 a 3: DWORD de estado. `02 00 00 00` = ligado; `03 00 00 00` = desligado.
  - bytes 4 a 11: FILETIME de quando foi desligado (zeros quando ligado).
  - Para desligar: gravar `03 00 00 00` + `GetSystemTimeAsFileTime`. Para ligar: `02` + 8 zeros.
  - Valor ausente = ligado.
  - Visto num PC de teste: `SecurityHealth` com `06 00 00 00` (e está ativo). Inferência: o bit 0 é o
    "desligado" (`02`/`06` ligados, `03`/`07` desligados). Tratar qualquer valor com bit 0 = 1 como
    desligado e **nunca** mexer em `SecurityHealth`.
  - HKLM exige admin; HKCU não.
- **Proteções:** nunca listar como "desligável" o `SecurityHealth`, o antivírus, drivers de áudio
  (`RtkAudUService`) nem o que o usuário marcar como "manter". Startup Boost do Edge aparece como
  `MicrosoftEdgeAutoLaunch_<hash>` (inferência: é a entrada que abre o Edge escondido no login).
- **Checar:** cada entrada mostra ligado/desligado lendo o binário.
- **Reinício:** vale no próximo login.

#### `startup_store_apps` (diagnóstico)
- **Nome:** Inicialização de apps da Store / Packaged app startup tasks
- **O que mostra:** as tarefas `StartupTask` dos apps empacotados.
- **Evidência:** a enumeração `StartupTaskState` é documentada (0 Disabled, 1 DisabledByUser,
  2 Enabled, 3 DisabledByPolicy, 4 EnabledByPolicy). A API `StartupTask` só trabalha com o pacote
  do próprio app (`GetForCurrentPackageAsync`/`GetAsync` com ID do manifesto); não há API pública
  para mexer na tarefa de outro pacote.
- **Mecanismo de leitura:** `HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\<PackageFamilyName>\<TaskId>`,
  valor `State` (REG_DWORD, mesmos números da enumeração; inferência conferida num PC de teste: um app
  com `State=1` e outro com `State=2`). **Não escrever** (formato não documentado; o Windows pode
  sobrescrever). Para mudar: abrir `ms-settings:startupapps`.

#### `tray_inventory` (diagnóstico)
- **Nome:** Ícones da bandeja / Tray icons
- **O que mostra:** programas que já puseram ícone na bandeja e quais estão rodando agora.
- **Evidência:** não existe API pública para listar ícones de outros processos. No Windows 11
  22H2+ cada ícone conhecido tem uma subchave em `HKCU\Control Panel\NotifyIconSettings\<id>` com
  `ExecutablePath` (com prefixo de KNOWNFOLDERID, ex.: `{6D809377-6AF0-444B-8957-A3773F02200E}` =
  Program Files), `InitialTooltip` e `IsPromoted`. É histórico, não "rodando agora": cruzar o
  caminho resolvido (`SHGetKnownFolderPath`) com a lista de processos (`EnumProcesses` +
  `QueryFullProcessImageNameW`). Formato observado num PC de teste (76 entradas), não documentado.
- **Admin:** não.

#### `antivirus_status` (diagnóstico)
- **Nome:** Antivírus ativo / Active antivirus
- **O que mostra:** qual antivírus o Windows considera ligado, o modo do Defender e por que o
  `MsMpEng.exe` está usando memória.
- **Evidência (Microsoft):** num Windows cliente **sem** Defender for Endpoint, quando um
  antivírus de terceiros está ativo o Defender vai para **modo desabilitado automaticamente**;
  modo passivo só existe com Defender for Endpoint (ou com o Smart App Control ligado). E ele
  **volta sozinho** se o outro antivírus vencer, for removido ou "parar de dar proteção em tempo
  real". `AMRunningMode` pode ser `Normal`, `Passive` ou `EDR Block Mode`; o "SxS Passive Mode"
  é o da "verificação periódica limitada" (inferência: não achei a página da Microsoft que lista
  esse texto exato).
- **Mecanismo:**
  - Antivírus registrados: API documentada do Security Center (`IWSCProductList` com
    `WSC_SECURITY_PROVIDER_ANTIVIRUS`, `get_ProductName`, `get_ProductState` que devolve
    ON/OFF/SNOOZED/EXPIRED). Evitar decodificar o `productState` do WMI `root\SecurityCenter2`
    (bits sem documentação).
  - Defender: WMI `root\Microsoft\Windows\Defender`, classe `MSFT_MpComputerStatus`, campos
    `AMRunningMode`, `RealTimeProtectionEnabled`, `IsTamperProtected`.
  - Memória: `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage` do `MsMpEng.exe` (precisa de
    `PROCESS_QUERY_LIMITED_INFORMATION`; processo protegido pode negar, aí mostrar "sem acesso").
- **Nunca** oferecer desligar o Defender, o Security Center ou trocar o modo.

### Apps pré-instalados

Mecanismo comum (sem PowerShell): WinRT `Windows.Management.Deployment.PackageManager`.
- Remover do usuário atual: `FindPackagesForUser("", packageFamilyName)` e
  `RemovePackageAsync(fullName)`. Não precisa de admin.
- Desprovisionar (não volta para usuários novos): `DeprovisionPackageForAllUsersAsync(packageFamilyName)`
  (Windows 10 1809+, **exige admin**, doc da Microsoft). O registro do desprovisionamento fica em
  `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Appx\AppxAllUserStore\Deprovisioned\<PFN>`
  (conferido num PC de teste: Paciência e Teams já estão lá).
- Remover de todos os usuários: `RemovePackageAsync(fullName, RemovalOptions.RemoveForAllUsers)`
  (admin). PC de um usuário só: o do usuário atual + desprovisionar basta.
- Não aplicável: `Package.IsNonRemovable` ou `SignatureKind == System` (ver lista abaixo).
- Desfazer: reinstalar pela Store com o ID do produto: abrir
  `ms-windows-store://pdp/?ProductId=<ID>` ou rodar `winget install --id <ID> -s msstore` (exe,
  não PowerShell). Desprovisionar não impede o usuário de reinstalar.
- Checar: aplicado = pacote ausente para o usuário **e** PFN presente em `Deprovisioned`;
  parcial = só uma das duas; não aplicado = pacote instalado; não se aplica = nunca existiu.
- Reinício: não. Atualização grande do Windows pode reinstalar app de caixa (inferência; o app
  deve rechecar depois de cada feature update).

#### `bloat_recommended` (lista recomendada)

IDs conferidos com `winget show --id <ID> -s msstore` num PC de teste em 11/12/2026, salvo onde marcado.

| Pacote (Name) | PFN | App | ID na Store |
|---|---|---|---|
| `Clipchamp.Clipchamp` | `Clipchamp.Clipchamp_yxz26nhyzhsrt` | Clipchamp | 9P1J8S7CCWWT |
| `Microsoft.BingNews` | `Microsoft.BingNews_8wekyb3d8bbwe` | Microsoft News | 9WZDNCRFHVFW |
| `Microsoft.GetHelp` | `Microsoft.GetHelp_8wekyb3d8bbwe` | Obter Ajuda | 9PKDZBMV1H3T |
| `Microsoft.WindowsFeedbackHub` | `Microsoft.WindowsFeedbackHub_8wekyb3d8bbwe` | Hub de Comentários | 9NBLGGH4R32N |
| `Microsoft.PowerAutomateDesktop` | `Microsoft.PowerAutomateDesktop_8wekyb3d8bbwe` | Power Automate | 9NFTCH6J7FHV |
| `Microsoft.Todos` | `Microsoft.Todos_8wekyb3d8bbwe` | Microsoft To Do | 9NBLGGH5R558 |
| `Microsoft.MicrosoftOfficeHub` | `Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe` | Microsoft 365 Copilot | 9WZDNCRD29V9 |
| `Microsoft.OutlookForWindows` | `Microsoft.OutlookForWindows_8wekyb3d8bbwe` | Outlook (novo) | 9NRX63209R7B |
| `Microsoft.Windows.DevHome` | `Microsoft.Windows.DevHome_8wekyb3d8bbwe` | Dev Home (descontinuado) | 9N8MHTPHNGVV hoje aponta para "Windows Advanced Settings" |
| `Microsoft.Getstarted` | `Microsoft.Getstarted_8wekyb3d8bbwe` | Dicas | não achei |
| `Microsoft.MicrosoftSolitaireCollection` | `..._8wekyb3d8bbwe` | Paciência | 9WZDNCRFHWD2 (não confirmado aqui) |
| `Microsoft.People` | `..._8wekyb3d8bbwe` | Pessoas | (descontinuado) |
| `Microsoft.549981C3F5F10` | `..._8wekyb3d8bbwe` | Cortana | (descontinuada) |
| `Microsoft.WindowsMaps` | `..._8wekyb3d8bbwe` | Mapas | 9WZDNCRDTBVB (não confirmado aqui) |
| `MSTeams` | `MSTeams_8wekyb3d8bbwe` | Teams | XP8BT8DW290MPQ |
| `7EE7776C.LinkedInforWindows` | `7EE7776C.LinkedInforWindows_w1wdnht996qgy` (PFN não conferido) | LinkedIn | sem ID conferido |

#### `bloat_optional` (opcional)

| Pacote | App | ID | Por que opcional |
|---|---|---|---|
| `Microsoft.BingWeather` | Clima | 9WZDNCRFJ3Q2 | Útil para alguns; a TechSpot mediu até 1,2 GB de RAM com ele aberto (só quando aberto). |
| `Microsoft.BingSearch` | Microsoft Bing | 9NZBF4GT040C | Função exata no sistema não confirmada; pode estar ligado à busca. |
| `MicrosoftCorporationII.QuickAssist` | Assistência Rápida | 9P7BP5VNWKX5 | Usado para suporte remoto. |
| `Microsoft.Copilot` | Copilot | 9NHT9RB2F4HD | Ausente aqui. |
| `Microsoft.YourPhone` + `MicrosoftWindows.CrossDevice` | Vincular ao Celular | 9NMPJ99VJBWV | Quem usa celular no PC perde. |
| `MicrosoftWindows.Client.WebExperience` | Web Experience Pack (Widgets) | sem ID conferido | Removível aqui, mas a política já desliga; remover é mais difícil de desfazer. |

#### Nunca remover (o app nem lista como removível)

Store (`Microsoft.WindowsStore`, 9WZDNCRFJBMP), `Microsoft.StorePurchaseApp`,
`Microsoft.DesktopAppInstaller` (winget), Xbox e jogos (`Microsoft.GamingApp`,
`Microsoft.GamingServices`, `Microsoft.XboxIdentityProvider`, `Microsoft.Xbox.TCUI`,
`Microsoft.XboxGamingOverlay`, `Microsoft.XboxSpeechToTextOverlay`, `Microsoft.XboxGameCallableUI`),
`Microsoft.WindowsCalculator`, `Microsoft.Windows.Photos`, `Microsoft.WindowsNotepad`,
`Microsoft.Paint`, `Microsoft.ScreenSketch`, `Microsoft.WindowsTerminal`,
`Microsoft.WindowsCamera`, `Microsoft.MicrosoftEdge.Stable`, WebView2, `Microsoft.ZuneMusic`
(Media Player, player padrão), `Microsoft.WindowsAlarms`, `Microsoft.WindowsSoundRecorder`,
`Microsoft.MicrosoftStickyNotes`, extensões de codec (`*VideoExtension`, `*ImageExtension`,
`Microsoft.WebMediaExtensions`), `Microsoft.SecHealthUI`, runtimes (`Microsoft.UI.Xaml.*`,
`*WinAppRuntime*`, `Microsoft.VCLibs*`, `Microsoft.NET.Native*`), e **qualquer pacote de terceiros**
(streaming, mensagens e afins: instalados pelo usuário, não são lixo). Motivo concreto para Xbox: jogos do
Game Pass e da Loja dependem do Gaming Services.

Não removíveis de fato (`NonRemovable = True` num PC de teste): `Microsoft.AAD.BrokerPlugin`,
`Microsoft.AccountsControl`, `Microsoft.DesktopAppInstaller`, `Microsoft.ECApp`,
`Microsoft.LockApp`, `Microsoft.SecHealthUI`, `Microsoft.Win32WebViewHost`,
`Microsoft.Windows.ContentDeliveryManager`, `Microsoft.Windows.ShellExperienceHost`,
`Microsoft.Windows.StartMenuExperienceHost`, `Microsoft.Windows.CloudExperienceHost`,
`Microsoft.XboxGameCallableUI`, `MicrosoftWindows.Client.CBS`, `MicrosoftWindows.Client.Core`,
`MicrosoftWindows.Client.CoreAI`, `MicrosoftWindows.Client.FileExp`, `windows.immersivecontrolpanel`,
`Windows.PrintDialog`, entre outros (46 no total).

#### `stop_app_reinstall`
- **Nome:** Impedir que apps promocionais voltem / Stop suggested app installs
- **O que faz:** impede o Windows de instalar sozinho apps "sugeridos" (os atalhos de Spotify,
  Disney+, TikTok etc. que aparecem no Iniciar).
- **Categoria:** disk / background
- **Evidência:** a política oficial para isso, `DisableWindowsConsumerFeatures`
  (`HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent`), **não vale no Pro** segundo a página
  do Experience CSP da Microsoft (só Enterprise/Education). Gravada em `1`, ela é
  ignorada. Sobram os valores do usuário do ContentDeliveryManager, que são o que a tela de
  Configurações grava (fontes de comunidade, nomes conferidos num PC de teste).
- **Risco:** baixo.
- **Mecanismo:** `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager`, REG_DWORD:
  `SilentInstalledAppsEnabled = 0`, `PreInstalledAppsEnabled = 0`, `OemPreInstalledAppsEnabled = 0`.
  Padrão: `1`. Não mexer em `ContentDeliveryAllowed` (desliga o Spotlight da tela de bloqueio,
  que é escolha estética).
- **Checar:** os três em `0` = aplicado; parte = parcial; todos `1`/ausentes = não aplicado. Se
  `DisableWindowsConsumerFeatures = 1` e a edição for Enterprise/Education, mostrar "já coberto
  pela política"; no Pro, mostrar que a política existe mas **não tem efeito**.
- **Admin:** não. **Reinício:** não.

### Privacidade

#### `telemetry_required_only`
- **Nome:** Diagnóstico só o obrigatório / Required diagnostic data only
- **O que faz:** trava os dados de diagnóstico no nível "Obrigatório" (desliga o "Opcional").
- **Categoria:** privacy
- **Evidência:** Microsoft: "Dados de diagnóstico desligados" (`0`) **só existe em Server,
  Enterprise e Education**; no Pro o mínimo é `1`. A Microsoft também recomenda o nível
  Obrigatório para quem depende do Windows Update.
- **Risco:** baixo (o Windows Update continua normal).
- **Mecanismo:** `HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection`, valor `AllowTelemetry`,
  REG_DWORD **`1`** (nunca `0` no Pro: não ganha nada e confunde a checagem). Padrão: ausente (o
  usuário escolhe em Configurações; a escolha fica em
  `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection\AllowTelemetry`).
- **Checar:** política `1` = aplicado; política ausente mas escolha do usuário `1` = parcial
  (vale, mas não está travado); `3` em qualquer um = não aplicado; política `0` no Pro = tratar
  como aplicado (vira `1`).
- **Admin:** sim. **Reinício:** não.
- **Não** desligar o serviço `DiagTrack` (ver Excluídos).

#### `advertising_id_off`
- **Nome:** ID de publicidade desligado / Advertising ID off
- **Evidência:** Privacy CSP da Microsoft (`DisableAdvertisingId`, vale no Pro).
- **Risco:** baixo.
- **Mecanismo:** usuário: `HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo`,
  `Enabled` REG_DWORD `0` (padrão `1`). Política (opcional, trava): `HKLM\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo`,
  `DisabledByGroupPolicy` REG_DWORD `1`.
- **Checar:** `Enabled = 0` ou política `1` = aplicado.
- **Admin:** não para o HKCU; sim para a política. **Reinício:** não.

#### `tailored_experiences_off`
- **Nome:** Experiências personalizadas desligadas / Tailored experiences off
- **Evidência:** Experience CSP: `AllowTailoredExperiencesWithDiagnosticData`, escopo de usuário,
  **vale no Pro**.
- **Mecanismo:** `HKCU\Software\Policies\Microsoft\Windows\CloudContent`,
  `DisableTailoredExperiencesWithDiagnosticData` REG_DWORD `1`. Padrão ausente. (A tela de
  Configurações grava `HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy\TailoredExperiencesWithDiagnosticDataEnabled`;
  num PC de teste está `2`, valor que não achei documentado.)
- **Checar:** política `1` = aplicado. **Admin:** sim (HKCU\Software\Policies). **Reinício:** não.

#### `third_party_suggestions_off`
- **Nome:** Sem sugestões de terceiros no Spotlight / No third-party suggestions
- **Evidência:** Experience CSP: `AllowThirdPartySuggestionsInWindowsSpotlight`, usuário, **vale no
  Pro** (as outras políticas de Spotlight não valem no Pro).
- **Mecanismo:** `HKCU\Software\Policies\Microsoft\Windows\CloudContent`,
  `DisableThirdPartySuggestions` REG_DWORD `1`.
- **Checar:** `1` = aplicado. **Admin:** sim. **Reinício:** não.

#### `settings_suggestions_off`
- **Nome:** Sem conteúdo sugerido em Configurações / No suggested content in Settings
- **Evidência:** é o interruptor "Mostrar conteúdo sugerido no app Configurações" (Privacidade >
  Geral). Os nomes dos valores vêm de comparação de registro feita pela comunidade (ElevenForum,
  GeekRewind), não de documentação Microsoft. Fontes divergem se são 1 ou 3 valores; gravar os três.
- **Mecanismo:** `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager`, REG_DWORD
  `SubscribedContent-338393Enabled = 0`, `SubscribedContent-353694Enabled = 0`,
  `SubscribedContent-353696Enabled = 0`. Padrão: ausentes ou `1`.
- **Checar:** os três `0` = aplicado; algum = parcial. **Admin:** não. **Reinício:** reabrir
  Configurações.

#### `tips_notifications_off`
- **Nome:** Sem dicas e sugestões / No tips and suggestions
- **Evidência:** "Receber dicas e sugestões ao usar o Windows" (Sistema > Notificações); valor
  documentado pela ElevenForum. A política equivalente (`DisableSoftLanding`) **não vale no Pro**.
- **Mecanismo:** mesmo caminho, `SubscribedContent-338389Enabled` REG_DWORD `0`. Também
  existe `SoftLandingEnabled` no mesmo lugar; gravar `0` junto (inferência: mesmo recurso).
- **Checar:** `0` = aplicado. **Admin:** não.

#### `lockscreen_tips_off`
- **Nome:** Sem fatos e dicas na tela de bloqueio / No lock screen fun facts and tips
- **Evidência:** comunidade; nome conferido num PC de teste (`RotatingLockScreenOverlayEnabled = 1`).
- **Mecanismo:** mesmo caminho, `RotatingLockScreenOverlayEnabled` REG_DWORD `0` e
  `SubscribedContent-338387Enabled` REG_DWORD `0`. Não mexer em `RotatingLockScreenEnabled`
  (é a imagem do Spotlight, escolha estética).
- **Checar:** os dois `0` = aplicado.

#### `activity_history_off`
- **Nome:** Histórico de atividades desligado / Activity history off
- **Evidência:** Privacy CSP: `PublishUserActivities` e `UploadUserActivities`, **valem no Pro**,
  efeito imediato.
- **Mecanismo:** `HKLM\SOFTWARE\Policies\Microsoft\Windows\System`, `PublishUserActivities`
  REG_DWORD `0` e `UploadUserActivities` REG_DWORD `0`. Padrão ausente (permitido).
- **Checar:** os dois `0` = aplicado; um = parcial. **Admin:** sim. **Reinício:** não.

#### `feedback_prompts_off`
- **Nome:** Sem pedidos de comentários / No feedback requests
- **Evidência:** é o "Frequência de comentários: Nunca" de Configurações; nome de valor de
  comunidade. A política `DoNotShowFeedbackNotifications` existe, mas não confirmei se vale no Pro.
- **Mecanismo:** `HKCU\Software\Microsoft\Siuf\Rules`, `NumberOfSIUFInPeriod` REG_DWORD `0`, e
  apagar `PeriodInNanoSeconds` se existir. Padrão: chave ausente (Windows decide).
- **Checar:** `NumberOfSIUFInPeriod = 0` = aplicado. **Admin:** não.

#### `start_recommendations_off` (opcional)
- **Nome:** Sem recomendações no Iniciar / No Start recommendations
- **O que faz:** desliga "Mostrar recomendações de dicas, atalhos, novos apps e mais".
- **Evidência:** valor de comunidade, não confirmado em documentação; por isso opcional.
- **Mecanismo:** `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced`,
  `Start_IrisRecommendations` REG_DWORD `0`. Padrão ausente (ligado).
- **Reinício:** reiniciar o Explorer.

#### `bing_in_start_search_off` (opcional)
- **Nome:** Sem Bing na pesquisa do Iniciar / No web results in Start search
- **Evidência:** resposta no Microsoft Q&A indica `DisableSearchBoxSuggestions = 1` + reinício para
  cortar a busca online. A política oficial de busca (`DoNotUseWebResults`) é só
  Enterprise/Education. Há relato (ElevenForum, HelpDeskGeek) de um interruptor novo em
  Configurações a partir de 26100.9278 / 26H2. **Efeito no 26300 não confirmado**: opcional, e o
  app deve conferir depois aplicando e buscando algo.
- **Mecanismo:** `HKCU\Software\Policies\Microsoft\Windows\Explorer`, `DisableSearchBoxSuggestions`
  REG_DWORD `1`. Efeito colateral: some o histórico de buscas da caixa do Explorador.
- **Admin:** sim. **Reinício:** sair e entrar.

#### `inking_typing_personalization_off` (opcional)
- **Nome:** Sem personalização de escrita e digitação / Inking & typing personalization off
- **Evidência:** Privacy CSP `AllowInputPersonalization`, vale no Pro. A política também envolve
  reconhecimento de fala na nuvem, por isso opcional (pode desligar ditado online).
- **Mecanismo:** `HKLM\SOFTWARE\Policies\Microsoft\InputPersonalization`,
  `AllowInputPersonalization` REG_DWORD `0`. Usuário: `HKCU\Software\Microsoft\InputPersonalization`,
  `RestrictImplicitTextCollection = 1`, `RestrictImplicitInkCollection = 1`.

### Limpeza

Regra geral: nada vai para fora da lixeira sem o usuário ver o tamanho antes; arquivos em uso
são pulados em silêncio; o relatório diz quanto liberou de verdade (medido antes e depois).

#### `clean_user_temp` e `clean_windows_temp`
- **Nome:** Limpar temporários / Clean temporary files
- **Evidência:** a Microsoft (doc do `cleanmgr`) diz que é seguro apagar temporários **não
  modificados há mais de uma semana**. É a regra do app.
- **Mecanismo:** percorrer `GetTempPath2W` do usuário e `%SystemRoot%\Temp` (admin), apagar
  arquivos com `LastWriteTime` e `LastAccessTime` mais velhos que 7 dias, `DeleteFileW`; pular
  erro de compartilhamento; pastas vazias depois. Não seguir junções (reparse points).
- **Checar:** mostrar tamanho elegível; "aplicado" = elegível < 50 MB (limiar do app).

#### `clean_delivery_optimization`
- **Nome:** Limpar cache da Otimização de Entrega / Delivery Optimization cache
- **Evidência:** é um manipulador oficial do Limpeza de Disco ("Delivery Optimization Files"),
  existe num PC de teste.
- **Mecanismo:** `cleanmgr.exe /sagerun:N` (exe, não PowerShell) com **só** este manipulador
  marcado: gravar `StateFlagsNNNN` REG_DWORD `2` em
  `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches\Delivery Optimization Files`,
  com NNNN = número próprio do app (ex.: `0173`), garantir que nenhum outro manipulador tenha
  `StateFlags0173`, rodar, e apagar os `StateFlags0173` depois. A pasta de cache é do serviço
  (`NetworkService`) e o usuário comum nem lê (conferido: acesso negado).
- **Admin:** sim.

#### `component_store_cleanup` (opcional)
- **Nome:** Limpar componentes do Windows Update / Component store cleanup
- **Evidência:** Microsoft: a tarefa `\Microsoft\Windows\Servicing\StartComponentCleanup` limpa e
  comprime o WinSxS, respeita 30 dias de carência e tem limite de 1 hora. A Microsoft avisa que
  apagar arquivos do WinSxS na mão pode deixar o PC sem boot. `/ResetBase` impede desinstalar
  updates: **não usar**.
- **Mecanismo:** Task Scheduler COM: `ITaskService::Connect`, `GetFolder("\\Microsoft\\Windows\\Servicing")`,
  `GetTask("StartComponentCleanup")`, `IRegisteredTask::Run`. Acompanhar `State` até sair de
  `TASK_STATE_RUNNING`.
- **Admin:** sim. **Reinício:** não.

#### `empty_recycle_bin` (opcional)
- **Mecanismo:** `SHQueryRecycleBinW(NULL, ...)` para tamanho e quantidade, confirmação explícita
  ("X itens, Y GB, não dá para desfazer"), `SHEmptyRecycleBinW(hwnd, NULL, SHERB_NOCONFIRMATION)`
  só depois do "sim" na tela do app. Nunca no "Otimizar tudo" sem a confirmação.

#### `clean_windows_update_download` (opcional avançado)
- **O que é:** `%SystemRoot%\SoftwareDistribution\Download`.
- **Risco:** médio: apagar no meio de uma atualização pendente pode corromper a instalação.
- **Pré-condições obrigatórias:** não existir `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired`
  nem `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending`;
  serviço `wuauserv` parado ou parável. Fluxo: SCM `ControlService(SERVICE_CONTROL_STOP)` em
  `wuauserv` (e `bits`), apagar o conteúdo da pasta, `StartService` de volta.

#### Disk Cleanup: manipuladores que o app **nunca** marca

`D3D Shader Cache` (cache de shader), `DownloadsFolder` (apaga a pasta Downloads),
`Windows ESD installation files` (necessário para "Restaurar o PC"), `Previous Installations`
(Windows.old, rollback; só opcional explícito), `User file versions`, `Windows Defender`.

#### Caches de shader: nunca apagar

Apagar força recompilar e o jogo engasga até reconstruir (o próprio recompilar é o "travamento de
compilação de shader"); há relatos de cache limpo pelo driver levando a recompilação longa. Pastas
que o app protege (e não conta como "lixo"):

| Pasta | Dono |
|---|---|
| `%LOCALAPPDATA%\D3DSCache` | DirectX (Windows) |
| `%LOCALAPPDATA%\NVIDIA\DXCache` | NVIDIA DirectX |
| `%LOCALAPPDATA%\NVIDIA\GLCache` | NVIDIA OpenGL/Vulkan |
| `%PROGRAMDATA%\NVIDIA Corporation\NV_Cache` | NVIDIA (antigo) |
| `%LOCALAPPDATA%\AMD\DxCache`, `%LOCALAPPDATA%\AMD\VkCache`, `%LOCALAPPDATA%\AMD\GLCache` | AMD |
| `%LOCALAPPDATA%\Intel\ShaderCache` | Intel |
| `<biblioteca Steam>\steamapps\shadercache` (todas as bibliotecas do `libraryfolders.vdf`) | Steam |
| Caches dos próprios jogos (ex.: `%LOCALAPPDATA%\<jogo>\Saved\...\PipelineCaches`) | jogos |

### Diagnóstico de hardware

#### `ram_xmp_status`
- **Mecanismo:** WMI `Win32_PhysicalMemory`: `Speed` e `ConfiguredClockSpeed` (doc Microsoft:
  `ConfiguredClockSpeed` é a velocidade configurada; ambos em MT/s na prática).
- **Achado importante (medido aqui):** `Speed = 4800` e `ConfiguredClockSpeed = 6000` com XMP
  ligado. Ou seja, num PC de teste o `Speed` é o **JEDEC base do pente**, não o XMP. Muita gente (e um
  resumo de busca que li) diz "se forem iguais o XMP está ligado": **está errado aqui**. Regra do
  app: `ConfiguredClockSpeed > Speed` = perfil acima do JEDEC ligado. Se forem iguais, o app só
  sabe que o perfil está desligado se descobrir a velocidade nominal do kit: extrair do
  `PartNumber` quando o padrão do fabricante permitir (Corsair `CMH32GX5M2B6000C38` = 6000,
  CL38) e, se não der, mostrar "rodando em X, confira no BIOS se o kit é mais rápido".

#### `ram_channels`
- **Mecanismo:** `Win32_PhysicalMemory.DeviceLocator`/`BankLabel`. Exemplo:
  `Controller0-ChannelA-DIMM1` e `Controller0-ChannelB-DIMM1`: dois canais. Regra: contar canais
  distintos; 2 pentes no mesmo canal = alerta. O formato do texto varia por placa-mãe
  (inferência): tratar "não reconheci" como desconhecido, não como erro.

#### `resizable_bar_status`
- **Mecanismo, em ordem:**
  1. D3D12: `CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS16)` e ler `GPUUploadHeapSupported`.
     A Microsoft diz que em GPU dedicada isso exige Resizable BAR ligado no BIOS; a NVIDIA diz que
     exige a VRAM inteira visível à CPU. `TRUE` = ReBAR ligado. `FALSE` = desligado **ou** driver/SO
     sem suporte (mostrar "não confirmado", não "desligado").
  2. NVIDIA: `nvidia-smi -q -d MEMORY` (exe do driver), "BAR1 Memory Usage Total". Com ReBAR
     aparece a VRAM inteira (ou mais: 16384 MiB numa placa de 12 GB). Sem ReBAR seria 256 MiB.
  3. Genérico (inferência): recursos de memória do dispositivo PCI via `CM_Get_First_Log_Conf` +
     `CM_Get_Next_Res_Des` (`ResType_Mem`/`ResType_MemLarge`); uma janela ≥ tamanho da VRAM indica
     ReBAR.

#### `pcie_link_status`
- **Mecanismo:** SetupAPI/CfgMgr `CM_Get_DevNode_PropertyW` com `DEVPKEY_PciDevice_CurrentLinkSpeed`,
  `DEVPKEY_PciDevice_CurrentLinkWidth`, `DEVPKEY_PciDevice_MaxLinkSpeed`,
  `DEVPKEY_PciDevice_MaxLinkWidth`. Velocidade em geração (1 = 2,5 GT/s ... 5 = 32 GT/s; conferido:
  o `nvidia-smi` diz gen 5 e a propriedade diz 5).
- **Cuidado:** a GPU baixa o link em repouso. Comparar **largura** máxima × atual (x8 num slot x16
  é o defeito real) e a velocidade só sob carga ou pela máxima.

#### `gpu_driver_age`
- **Mecanismo:** `DEVPKEY_Device_DriverDate` e `DEVPKEY_Device_DriverVersion`. A data vem em UTC:
  um driver de 07/11 pode aparecer como 06/11 21:00 (fuso). Mostrar idade em dias.

#### `display_refresh_status`
- **Mecanismo:** `EnumDisplayDevicesW` + `EnumDisplaySettingsExW(ENUM_CURRENT_SETTINGS)` para a
  taxa atual e varrer todos os modos (`iModeNum` de 0 em diante) na resolução atual para achar a
  máxima. Alerta se atual < máxima.

#### `hags_status`
- Mesmo mecanismo do `hags_on`, só leitura, por adaptador.

#### `vbs_status`
- **Mecanismo:** WMI `root\Microsoft\Windows\DeviceGuard`, classe `Win32_DeviceGuard`:
  `VirtualizationBasedSecurityStatus` e `SecurityServicesRunning` (2 = HVCI). Só mostra; ver
  Excluídos para o porquê de não mexer.

## Excluídos (placebo ou proibidos)

O app tem a tela "O que a gente não faz e por quê" com esta lista.

### Proibidos ou fora da regra

| Item | Motivo |
|---|---|
| Qualquer coisa de kernel ou driver | Regra da pasta (03/11/2026): nada em ring 0, driver sem assinatura, modo de teste. |
| `bcdedit` (`useplatformclock`, `disabledynamictick`, HPET) | Mexe no boot. Não achei benchmark controlado mostrando ganho; há relatos de travadas e de efeito colateral no mouse com `disabledynamictick` (Blur Busters, Tom's Hardware fórum). |
| Desligar Integridade de memória / VBS | Custa FPS de verdade: o Tom's Hardware mediu ~5% em média e até 10% (13900K + RTX 4090), e a própria Microsoft lista como opção para jogo. Mesmo assim fica de fora: é a proteção que impede driver malicioso no kernel; o app não troca segurança por 5%. Fica no diagnóstico. |
| Desligar Windows Update, Defender, Firewall, Security Center | Segurança. A Microsoft pede para não parar `wscsvc`, `SecurityHealthService`, `WinDefend` nem `MsMpEng` ("instabilidade severa"). |
| Arquivo hosts, DNS das placas de rede | Ganho de jogo nenhum; é o lugar de filtros de proteção, controle parental e malware. Mexer ali quebra proteções sem avisar. |
| Políticas do Brave, do Edge e do Chrome (Startup Boost, BackgroundMode e qualquer outra) | Briga com proteções e controles que usam essa mesma política, e toda política mostra "Gerenciado pela organização" no navegador. |
| Remover Edge, WebView2, Store, Xbox, Gaming Services | Edge/WebView2: o `SearchHost` (Iniciar/pesquisa) e muitos apps usam WebView2. Store/Xbox: jogos do Game Pass instalados dependem deles. |
| Apagar cache de shader | Recompilação e engasgo; ver Limpeza. |
| Pagefile manual | Com 32 GB não há ganho medido; tamanho fixo pequeno pode estourar o limite de commit e fechar jogo. O padrão (gerenciado pelo sistema) já cresce sob demanda. |
| `/ResetBase` do DISM | Impede desinstalar atualizações (Microsoft). |

### Placebo ou sem evidência

| Ajuste popular | Evidência contra |
|---|---|
| `SystemResponsiveness = 0` (MMCSS) | Doc da Microsoft: valores **abaixo de 10 são forçados para 20**. Gravar 0 não faz nada. |
| `GPU Priority`, `SFIO Priority`, `Priority` na tarefa `Games` do MMCSS | Doc da Microsoft: `GPU Priority` "ainda não é usado"; `SFIO Priority` "não é usado"; a tarefa só vale para threads que se registram no MMCSS (jogo não costuma). |
| `NetworkThrottlingIndex = ffffffff` | Só afeta o estrangulamento de rede do MMCSS durante reprodução multimídia; nenhuma medição de jogo. Num PC de teste **já estava** `0xFFFFFFFF` (alguém mexeu ou é padrão do build; não sei). |
| `Win32PrioritySeparation` (0x26, 0x28 etc.) | Nenhuma medição confiável achada. O controle suportado é "Ajustar para melhor desempenho de: Programas", que é o padrão (`2`, como num PC de teste). |
| Resolução de timer (TimerResolution, `timeBeginPeriod` global) | Microsoft: desde o Windows 10 2004 a resolução **não é mais global**, e no Windows 11 janela minimizada/oculta não ganha resolução alta. A própria doc diz que resolução alta "pode reduzir o desempenho geral". |
| Desativar otimizações de tela cheia | Blog DirectX da Microsoft (2019): com FSO, "quase todos têm desempenho igual" ao exclusivo, em média "tão bom ou melhor". As chaves `GameDVR_FSEBehaviorMode` & cia. não são documentadas. |
| Plano "Desempenho máximo" (Ultimate) em desktop | Nenhum benchmark independente sério; a Intel diz que Equilibrado e Alto desempenho já entregam o máximo no Arrow Lake atualizado. |
| Desligar estacionamento de núcleos (core parking) pelo registro | No Arrow Lake isso é parte do pacote PPM da Intel, que foi justamente o conserto de desempenho; sobrescrever desfaz o ajuste da Intel (inferência). Nenhuma medição de ganho achada. |
| Modo MSI de interrupção | Mexe em configuração de driver (adjacente ao kernel), sem medição confiável de ganho em GPU moderna. |
| Nagle/TCP (`TcpAckFrequency`, `TCPNoDelay`) | Jogo online usa UDP ou já liga `TCP_NODELAY` no próprio socket. Nenhuma medição confiável. |
| Efeitos visuais (`VisualFXSetting`), transparência | Nenhuma medição de FPS em GPU moderna; o custo do DWM é ínfimo numa placa de vídeo atual. É gosto, não desempenho. |
| "Aprimorar precisão do ponteiro" | Não é desempenho, é preferência de mira. Fora do escopo. |
| Desligar SysMain (Superfetch) | Nenhuma medição de ganho em SSD (PC Gamer: ajuda sobretudo HDD). A Microsoft acabou de reforçar o uso de RAM para dados ativos (out/2026). |
| Desligar Windows Search (WSearch) | Quebra a pesquisa de arquivos no Iniciar e em apps; nenhuma medição de FPS. |
| Desligar DiagTrack, dmwappushservice | Sem ganho medido; não é o jeito suportado (a política `AllowTelemetry = 1` é). O `dmwappushservice` já fica Manual e parado. |
| Desligar MapsBroker, RetailDemo, Fax | Já ficam parados (MapsBroker é Automático atrasado e estava parado; RetailDemo Manual parado; Fax nem existe aqui). Desligar economiza zero. |
| "Deixar apps em segundo plano" global (`LetAppsRunInBackground = 2`) | A Microsoft diz que apps de desktop (Win32) **não são afetados** por essa configuração, e avisa que bloquear quebra notificação de apps de comunicação (WhatsApp, Vincular ao Celular são da Store). Ganho não medido. |
| `TaskbarDa` para Widgets | Só esconde o botão e é barrado pelo UCPD no 24H2+. A política resolve. |
| Política `DisableWindowsConsumerFeatures` no Pro | Microsoft: não vale no Pro. |
| `TurnOffWindowsCopilot` | Obsoleta e não vale para o app Copilot atual (Microsoft). |
| `AllowTelemetry = 0` no Pro | Microsoft: "desligado" só existe em Server/Enterprise/Education. |

## O que eu testei

Cada item foi conferido só lendo (registro, WMI, PackageManager, Agendador de Tarefas, `nvidia-smi`) num PC com
Windows 11 Pro 26H2, antes de virar código; os números de lá ficam fora do repositório. Aplicar e desfazer de verdade
não foram rodados nesse PC: ficam para um Windows limpo (Windows Sandbox) ou para quem usa, item por item.

## Riscos

- **HKCU do usuário errado** ao elevar com outra conta: gravações de privacidade e de jogo iriam
  para a conta do administrador. O app grava HKCU pelo processo não elevado.
- **Valores de comunidade** (ContentDeliveryManager, `Start_IrisRecommendations`, `Siuf`) podem
  mudar de nome numa atualização. O app relê depois de aplicar e, se o Windows sobrescrever,
  mostra "o Windows desfez" em vez de insistir.
- **Remover app** que outro app usa (ex.: Web Experience Pack, BingSearch): por isso ficam
  opcionais. Feature update pode reinstalar apps de caixa.
- **OneDrive com KFM ou arquivos só na nuvem**: bloqueado pela checagem; sem ela, o usuário acha
  que perdeu arquivos.
- **Limpeza de Windows Update** no meio de instalação: bloqueada pelas pré-condições.
- **`cleanmgr /sagerun`** marca manipuladores pelo número: se o app não limpar o `StateFlagsNNNN`
  de outros manipuladores antes, pode apagar Downloads ou cache de shader. Por isso: número
  próprio, varrer e zerar antes, apagar depois.
- **Políticas** aparecem como "Algumas configurações são gerenciadas pela organização" em
  Configurações. O app explica isso na tela.
- **Conflito com proteções e controles de navegador e de rede**: evitado por regra dura (lista negra de chaves no código:
  `Policies\BraveSoftware`, `Policies\Microsoft\Edge`, `Policies\Google\Chrome`, hosts, DNS).

## Confirmado / inferência / incerto

**Confirmado (fonte primária ou medido aqui):**
- `AllowNewsAndInterests` (vale no Pro), `AllowRecallEnablement` e `DisableAIDataAnalysis` (Pro,
  24H2 26100.3915+), `TurnOffWindowsCopilot` obsoleta, `RemoveMicrosoftCopilotApp` não vale no
  Pro, `DisableWindowsConsumerFeatures` não vale no Pro, `DisableTailoredExperiencesWithDiagnosticData`
  e `DisableThirdPartySuggestions` valem no Pro, `PublishUserActivities`/`UploadUserActivities`/
  `LetAppsRunInBackground`/`AllowInputPersonalization`/`DisableAdvertisingId` valem no Pro.
- `AllowTelemetry = 0` só tem efeito em Enterprise/Education/Server.
- Defender em cliente sem MDE: desabilitado automaticamente com outro AV ativo; volta sozinho se o
  outro parar.
- Otimizações para jogos em janela: DX10/DX11, flip model, amarrado ao Auto HDR.
- Gravação em segundo plano vem desligada por custo de desempenho (Microsoft).
- MMCSS: `SystemResponsiveness` < 10 vira 20; `GPU Priority` e `SFIO Priority` não são usados.
- Timer: resolução não é mais global desde o 2004.
- WinSxS: tarefa `StartComponentCleanup`, 30 dias, 1 hora; `/ResetBase` impede desinstalar.
- `DeprovisionPackageForAllUsersAsync` exige admin (1809+).
- `StartupTaskState`: valores 0 a 4.

**Inferência (lógica forte, sem documento que diga exatamente):**
- Formato `StartupApproved`: bit 0 do primeiro byte = desligado (`06` visto em entrada ativa).
- `State` em `SystemAppData` usa os números do `StartupTaskState`.
- `MicrosoftEdgeAutoLaunch_*` é a entrada do Startup Boost.
- Widgets desligado economiza na faixa de 200 MB num PC de 32 GB (a Microsoft só deu o número
  para 8 GB).
- `HKCU\Software\Policies` exige admin para escrever.
- Mexer em core parking desfaz parte do ajuste PPM da Intel.

**Incerto (fica fora ou opcional até verificar):**
- `VRROptimizeEnable` × `VRROptimzeEnable`: as fontes de comunidade divergem na grafia. Antes de
  entrar, ligar "Taxa de atualização variável" em Configurações num PC de teste e ler o que o
  Windows grava. Também não sei se o interruptor ainda existe no 26H2.
- `DisableSearchBoxSuggestions` no 26300: efeito não confirmado; existe relato de interruptor
  novo nas Configurações.
- Se `SwapEffectUpgradeEnable` é ligado por padrão no 24H2+.
- Os três valores de "conteúdo sugerido em Configurações" (fontes divergem entre 1 e 3).
- Se `DoNotShowFeedbackNotifications` vale no Pro.
- Função exata do pacote `Microsoft.BingSearch`.
- Se `NetworkThrottlingIndex = 0xFFFFFFFF` é padrão do 26H2 ou foi alterado por alguém.
- IDs da Store de Paciência, Mapas, Dicas e LinkedIn (não confirmados pelo winget aqui).
- A recomendação exata de plano de energia do PDF "Field Update 2" da Intel (não consegui abrir o
  PDF; a informação veio da KitGuru, Puget e cobertura do Tom's Hardware/PC Gamer).
- Medições de Modo de Jogo: só testes pequenos de sites menores, com resultado contraditório.

## Fontes

- Intel, Core Ultra 200S Field Update overview (17/01/2025, cita "impacto de vários planos de energia"; PDF não lido): https://www.intel.com/content/www/us/en/content-details/845102/intel-core-ultra-200s-series-field-update-overview.html
- KitGuru, Core Ultra 200S revisit (27/01/2025): "Balanced agora se comporta igual ao High Performance": https://www.kitguru.net/components/cpu/leo-waldock/intel-core-ultra-200s-revisit-3-months-of-updates/2
- Puget Systems, Power Draw, Cooling, and Efficiency: Intel Core Ultra 200S (nov/2024): até 20% entre planos antes do conserto, +5 W em repouso no Alto desempenho: https://pugetsystems.com/?p=31522
- Tom's Hardware, conserto do Arrow Lake (PPM, build 26100.2314): https://www.tomshardware.com/pc-components/cpus/intels-arrow-lake-performance-fix-is-now-available-another-update-coming-next-month
- Microsoft, Customize the Windows performance power slider (GUIDs de sobreposição, só com Equilibrado): https://learn.microsoft.com/en-us/windows-hardware/customize/desktop/customize-power-slider
- Microsoft, Optimizations for windowed games in Windows 11: https://support.microsoft.com/en-us/topic/3f006843-2c7e-4ed0-9a5e-f9389e535952
- Microsoft DirectX, Demystifying Full Screen Optimizations (2019): https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations/
- Microsoft DirectX, OS variable refresh rate (2019): https://devblogs.microsoft.com/directx/os-variable-refresh-rate/
- ElevenForum, VRR em jogos (grafia `VRROptimizeEnable`): https://www.elevenforum.com/t/enable-or-disable-variable-refresh-rate-for-games-in-windows-11.12052
- Xbox Wire, Tips on Windows 10 and Game DVR optimization (gravação em segundo plano e desempenho): http://news.xbox.com/en-us/2016/10/14/tips-on-windows-10-and-game-dvr-optimization/
- GIGAZINE sobre teste do LTT Labs (ago/2026), custo de gravadores: https://gigazine.net/gsc_news/en/20260826-pc-screen-recorder/
- Nixxes, How to use DLSS Frame Generation (HAGS obrigatório, ligado por padrão no Windows 11): https://support.nixxes.com/hc/en-us/articles/48432027293971-How-to-use-DLSS-Frame-Generation
- CD Projekt RED, DLSS Frame Generation (exige HAGS): https://support.cdprojektred.com/en/cyberpunk/pc/saves/issue/2369/how-to-enable-dlss-frame-generation
- Testes de Modo de Jogo (fracos, contraditórios): https://windowsforum.com/windows-news.4/windows-11-game-mode-can-hurt-cpu-bound-fps-in-some-games.441277/ e https://www.maximumpcguides.com/windows-11-game-mode-on-or-off/
- Microsoft, NewsAndInterests Policy CSP (`AllowNewsAndInterests`, Pro): https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-newsandinterests
- Microsoft, WindowsAI Policy CSP (Recall, Copilot): https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-windowsai
- Microsoft, Experience Policy CSP (consumer features, tailored experiences, Spotlight, edições): https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-experience
- Microsoft, Privacy Policy CSP (`LetAppsRunInBackground`, atividades, ID de publicidade, input personalization): https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-privacy
- Microsoft, Configure Windows diagnostic data (0 só em Enterprise/Education/Server): https://learn.microsoft.com/en-us/windows/privacy/configure-windows-diagnostic-data-in-your-organization
- Microsoft, Manage background activity for apps (Win32 não afetado): https://support.microsoft.com/en-us/topic/4f32dffe-b97c-40e8-a790-3ca10373a1ef
- Microsoft Edge, StartupBoostEnabled e BackgroundModeEnabled (lidas para registrar por que ficam fora): https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/startupboostenabled e https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/backgroundmodeenabled
- Brave, Group Policy (caminho `Software\Policies\BraveSoftware\Brave`): https://support.brave.app/hc/en-us/articles/360039248271
- BetaNews / HelpDeskGeek sobre o anúncio da Microsoft de out/2026 (Widgets sob demanda liberam 200+ MB em PCs de 8 GB; build 26300.9550): https://betanews.com/article/windows-11-ram-8gb-performance/ e https://helpdeskgeek.com/windows-11-ram-efficiency-on-demand-widgets-8gb/
- oofhours, What is Windows 11's new UCPD feature: https://oofhours.com/2025/05/02/what-is-windows-11s-new-ucpd-feature/
- ElevenForum, conteúdo sugerido em Configurações (338393/353694/353696): https://www.elevenforum.com/t/enable-or-disable-suggested-content-in-settings-in-windows-11.3791
- ElevenForum, dicas e sugestões (338389; política só Enterprise/Education): https://www.elevenforum.com/t/enable-or-disable-tips-and-suggestions-notifications-in-windows-11.5206/
- Microsoft Q&A, desligar web no Iniciar (`DisableSearchBoxSuggestions`): https://learn.microsoft.com/en-us/answers/questions/792218/windows-11-disable-web-search-results-from-start-m
- Microsoft, Defender Antivirus compatibility (modos com AV de terceiros, AMRunningMode, não mexer nos serviços): https://learn.microsoft.com/en-us/defender-endpoint/microsoft-defender-antivirus-compatibility
- Microsoft, WSC_SECURITY_PRODUCT_STATE: https://learn.microsoft.com/en-us/windows/win32/api/iwscapi/ne-iwscapi-wsc_security_product_state
- Tom's Hardware, VBS desacelera jogos até 10%: https://www.tomshardware.com/news/windows-vbs-harms-performance-rtx-4090
- Microsoft, Options to optimize gaming performance in Windows 11 (HVCI e VMP): https://support.microsoft.com/en-us/topic/a255f612-2949-4373-a566-ff6f3f474613
- Microsoft, Multimedia Class Scheduler Service (SystemResponsiveness, GPU/SFIO Priority): https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service
- Microsoft, timeBeginPeriod (resolução não global desde 2004; Windows 11): https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- Blur Busters fórum, useplatformclock e travadas (relatos, fonte fraca): https://forums.blurbusters.com/viewtopic.php?p=110446
- PC Gamer, Service Host SuperFetch (ajuda sobretudo HDD): https://www.pcgamer.com/what-is-windows-service-host-superfetch-and-how-do-you-fix-it
- Microsoft, Clean up the WinSxS folder: https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/clean-up-the-winsxs-folder
- Microsoft, cleanmgr (sageset/sagerun, temporários com mais de uma semana): https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cleanmgr
- Windows Incident Response, StartupApproved (formato 12 bytes, 02/03 + FILETIME): https://windowsir.blogspot.com/2022/07/does-autostart-really-mean-autostart.html
- Microsoft, StartupTaskState: https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptaskstate e StartupTask.RequestEnableAsync: https://learn.microsoft.com/en-us/uwp/api/Windows.ApplicationModel.StartupTask.RequestEnableAsync
- Microsoft, PackageManager.DeprovisionPackageForAllUsersAsync (admin, 1809+): https://learn.microsoft.com/en-us/uwp/api/windows.management.deployment.packagemanager.deprovisionpackageforallusersasync
- Microsoft DirectX, Agility SDK 1.710 preview (GPU upload heaps exigem ReBAR em GPU dedicada): https://devblogs.microsoft.com/directx/preview-agility-sdk-1-710-0/
- NVIDIA Developer, CPU-visible VRAM / ReBAR: https://developer.nvidia.com/blog/optimizing-dx12-resource-uploads-to-the-gpu-using-cpu-visible-vram
- Microsoft, Win32_PhysicalMemory: https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-physicalmemory
- TechSpot, app Clima usando até 1,2 GB: https://www.techspot.com/news/113424-microsoft-weather-app-can-eat-up-to-1-2gb-of-ram.html
- NVIDIA Developer fórum, cache de shader limpo e recompilação (relato): https://forums.developer.nvidia.com/t/pre-compiled-shader-cache-cleaned-by-nvidia-driver-causing-stutter-when-launching-vulkan-apps/336196
