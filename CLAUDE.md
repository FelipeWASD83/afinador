# CLAUDE.md: afinador

Otimizador do Windows 11 para jogar ("Tuner" em inglês), com benchmark próprio em Vulkan para medir antes e depois.
App em Rust, janela nativa em egui 0.38 (renderizador glow, sem WebView), pt e en. Criado em 11/12/2026.
Pesquisa que decidiu cada item e cada exclusão: `docs/pesquisa-otimizacoes.md` (ler antes de pôr ou tirar item).

## Regras deste projeto (do dono, não se flexibilizam)

- **Nunca aplicar nada no PC do dono sem o OK dele, item por item.** Conferir (só leitura: `--check`, `--background`,
  `--diag`, a janela aberta) pode à vontade. `--apply-recommended`, `--undo-all`, os botões de aplicar/desfazer e as
  ações da lista de segundo plano só com o OK.
- **Benchmark no PC do dono só quando ele disser que não está jogando**, e sempre escondido (o `afinador-bench` já
  desenha fora da tela, sem janela). `--list` (só enumera as placas) não conta.
- **Windows Sandbox** para testar aplicar e desfazer num Windows limpo: ligar é recurso do Windows e liga o
  hipervisor (custa FPS). Pedir o OK antes e desligar depois.
- **Fora, nem como opção** (estão na página "O que não fazemos e por quê", `catalog.rs`, `excluded()`): kernel e
  drivers, `bcdedit` (timer, HPET, dynamic tick), desligar Integridade de Memória/VBS, desligar Windows Update,
  Defender ou firewall, `hosts`, tweak de TCP/Nagle, resolução de timer, MSI mode, arquivo de paginação fora do
  automático, apagar cache de shader, remover Edge/WebView2/Loja/Xbox. Também nada de política de navegador nem DNS
  (briga com proteções e controles que usam esses lugares). Placebo não entra.
- **Chamar as APIs do Windows direto**, sem script PowerShell por baixo (o `install.ps1` é instalador, não conta).
- "Otimizar tudo" nunca mexe na lista de segundo plano. O que é do Windows não se desliga; antivírus só ganha aviso.
- Desktop Glow: o app entra lá desde a 1.7.0 dele (11/12/2026): zip de release pelo `tools/publicar-versao.ps1
  -SoGerar`, instalado em `Programs\Afinador\<versão>` como o `install.ps1`. Mudar a pasta, o nome do atalho ou o
  nome da tarefa de medir a RAM no logon quebra o instalador de lá.
- **Repositório público** (MIT, `FelipeWASD83/afinador`, desde 11/12/2026): nada pessoal entra (hardware, monitores,
  caminhos com usuário, antivírus, outros projetos). O que foi lido no PC do dono durante a pesquisa fica em
  `docs/pesquisa-completa.local.md`, fora do git (`*.local.md`); a versão pública é `docs/pesquisa-otimizacoes.md`.

## Estrutura

- `crates/core` (`afinador_core`), sem interface:
  - `catalog.rs`: os itens (texto pt/en, risco, benefícios, recomendado, precisa de admin, sem desfazer) e as
    exclusões. `engine.rs`: conferir/aplicar/desfazer cada tipo de item (`reg.rs` registro, `svc.rs` serviços,
    `pkg.rs` apps da Loja por `PackageManager`, `custom.rs` os especiais: plano de energia, OneDrive, limpezas).
  - `backup.rs`: o valor original exato de tudo o que foi mudado (`store.json`), gravado antes de mexer. Desfazer lê
    daqui. `restore.rs`: ponto de restauração e Proteção do Sistema (WMI).
  - `startup.rs`: inventário de segundo plano (Run, pasta Inicializar, tarefas, serviços, apps da Loja com
    StartupTask, processos), agrupado por programa, com RAM/CPU (`procs.rs`), ícone e editor (`fileinfo.rs`,
    assinatura), e as ações (desligar, adiar por tarefa agendada, fechar, bloquear em segundo plano, restaurar).
    `tasks.rs`: Agendador de Tarefas por COM. Sem administrador a pasta `\Afinador` não pode ser criada: a tarefa vai
    para a raiz com o prefixo `Afinador - ` (`tasks::is_ours` reconhece as duas formas).
  - `job.rs`: o pedido (lista de ops) que a janela roda no próprio processo quando nada precisa de admin, ou grava num
    json e passa a `afinador.exe --worker <job.json>` aberto com "runas"; o resultado volta em `<job>.result.json`.
  - `diag.rs`: diagnóstico só leitura. `measure.rs`: histórico do benchmark (`bench.json`), comparação com margem de
    ruído e a medição de RAM no próximo início (`bootram.json`, tarefa `Measure boot RAM` de uma vez).
  - `summary.rs`: `summary.json` com quantos recomendados estão feitos e quantos faltam, gravado depois de cada
    verificação. Quem lê é o Leme; o formato está em `leme/docs/contrato-dos-apps.md`, e muda dos dois lados junto.
  - `paths.rs`: dados em `%USERPROFILE%\.afinador`; `AFINADOR_HOME` muda, para teste.
- `crates/app` (`afinador.exe`): `main.rs` roda a linha de comando (`cli.rs`) ou a janela (`ui/`). `ui/mod.rs` (App,
  diálogos, fila de mensagens das threads), uma página por arquivo (`items`, `background`, `diagnostics`,
  `performance`, `excluded`, `settings_page`), `shots.rs` (fotos de teste). `theme.rs` (cores, Quicksand nos títulos,
  ícones da Segoe Fluent Icons, barra de título escura), `widgets.rs`, `settings.rs`, `update.rs`.
  `afinador.manifest`: asInvoker, PerMonitorV2, UTF-8. `build.rs` põe ícone, manifesto e versão no exe.
- `crates/bench` (`afinador-bench.exe`): wgpu 30, só Vulkan, cena em `scene.wgsl`, sem janela. Parte da placa:
  2560 × 1440, ray march de 96 passos, 4 camadas por quadro. Parte do processador: 12 000 chamadas de desenho por
  quadro, cada uma com o próprio bloco de uniform e uma simulação. Dois quadros em voo. Pontos = 10 × média
  geométrica dos FPS das duas partes. A janela roda ele como processo filho (`CREATE_NO_WINDOW`) e lê `progress`,
  `result` e `error` da saída. Ele pede ao Windows para não ser desacelerado (`ProcessPowerThrottling` e
  `ThreadPowerThrottling`): sem janela e fora da frente, num Core Ultra ele ia para os núcleos E e a parte do
  processador caía a cada rodada. Margem da comparação: nunca menos de 7% (`measure::RUN_TO_RUN_FLOOR`), porque três
  execuções sem nada mudar deram 1732, 1812 e 1842 pontos. Medido em 11/12/2026 num PC de teste: a parte da placa
  fica em 99% de uso o tempo todo.
- `icon/icon.svg` → `tools/make_icon.py` (pelo Edge) → `icon.ico` e `icon.png`.
- `tools/build.ps1` (pacote da release + SHA-256), `tools/install.ps1` (instala, atalho), `tools/publicar-versao.ps1`
  (release no GitHub: **decisão do dono**, agente não roda; `-SoGerar <pasta>` só gera o zip do último commit, para
  o Desktop Glow).

## Atualizador: assistido

Igual ao do `acervo` (motivo lá, testado com o antivírus): Ajustes procura a release de `FelipeWASD83/afinador`, baixa
`Afinador-<versão>-win-x64.zip`, confere o SHA-256 e que traz `afinador.exe`, `afinador-bench.exe` e `install.ps1`,
grava em Downloads e mostra no Explorador. Quem instala é a pessoa, rodando o `install.ps1`. O app nunca descompacta
nem abre exe sozinho. Build de desenvolvimento (dentro de `target`) não baixa. Teste: `AFINADOR_UPDATE_FEED` (json
local) e `AFINADOR_DOWNLOAD_DIR`.

## Como testar sem mudar nada no PC

- `cargo test` (núcleo e app). `cargo build -p afinador -p afinador-bench`.
- `afinador.exe --check`, `--background`, `--diag` (com `--json` e `--lang`): só leitura.
- `afinador.exe --shots <pasta>`: janela fora de todos os monitores, 3440 × 1440 físicos, sem botão na barra de
  tarefas; fotografa cada página em pt e en (`pt-optimize.png`...) e fecha. Só leitura.
- `afinador.exe --worker <job.json>` com `"ops": []` e `data_dir` numa pasta de teste: o caminho do processo elevado
  sem elevar e sem mudar nada.
- `afinador.exe --measure-boot-ram` com `AFINADOR_HOME` numa pasta de teste: grava `bootram.json` lá (e tenta apagar
  a tarefa, que não existe).
- `afinador-bench.exe --list`: placas Vulkan. Rodar o teste em si é carga pesada: só com o OK (regra acima).
- Argumento desconhecido sai com código 2 e não abre a janela (a janela só abre sem argumento ou com `--shots`).

## Versão

`1.0.1`. Mora no `Cargo.toml` da raiz (`[workspace.package]`, que vai para os metadados dos dois exes pelo `build.rs`)
e no topo do `CHANGELOG.md`.
