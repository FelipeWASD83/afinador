# Afinador

Otimizador do Windows 11 para jogar: tira o que pesa no fundo, desliga o que não serve e mede antes e depois com um
teste próprio, para mostrar se mudou alguma coisa de verdade. Em inglês ele se chama **Tuner**.

App nativo em Rust (janela em egui, sem WebView), em português e inglês. Abre sem administrador; o Windows só pergunta
(UAC) na hora de aplicar ou desfazer algo que precisa.

## O que ele faz

**Otimizar.** Cada item mostra o que faz, por que ajuda (FPS, fundo, RAM, privacidade, disco), o risco e o estado
dele neste PC: aplicado, não aplicado, em parte ou não se aplica. Cada um tem Aplicar e Desfazer separados: antes de
mexer, o valor original exato é guardado, então dá para desfazer um item sem encostar nos outros. "Otimizar tudo"
aplica só os recomendados que ainda faltam, e cada item e cada categoria pode ser marcado ou desmarcado antes. Antes de
aplicar ele cria um ponto de restauração (se a Proteção do Sistema estiver desligada, oferece ligar).

Categorias: Jogos, Windows em segundo plano, Apps que vêm com o Windows, Privacidade e Limpeza. Limpeza e remoção de
app avisam que não têm desfazer de verdade (app removido se instala de novo pela Loja, e o botão faz isso).

**Segundo plano.** Tudo o que abre com o Windows ou está rodando agora, agrupado por programa: nome, ícone, editor, de
onde ele abre, RAM e CPU medidos na hora e se abriu com o Windows, em ordem de RAM. Para cada um: não abrir com o
Windows, abrir alguns minutos depois do login, fechar agora e bloquear em segundo plano (apps da Loja). Tudo volta
atrás. O que é do próprio Windows não dá para desligar, e o antivírus só ganha aviso. "Otimizar tudo" nunca mexe
nessa lista.

**Diagnóstico.** Só leitura: driver da placa de vídeo, PCIe, Resizable BAR, XMP/EXPO, canais de memória, monitores e
taxa de atualização, disco quase cheio, antivírus, cache de shader e afins, com o botão que abre a configuração certa.

**Desempenho.** Um teste próprio em Vulkan (`afinador-bench.exe`), desenhado fora da tela: uma parte presa na placa
de vídeo (2560 × 1440, cena pesada) e outra presa no processador (milhares de chamadas de desenho com simulação).
Três rodadas, vale a mediana, e a diferença entre as rodadas vira a margem de ruído: ganho menor que ela aparece como
"sem diferença mensurável". Mostra FPS médio, 1% low e frametime, e guarda o histórico para comparar antes e depois.
"RAM no próximo início" marca uma tarefa que roda uma vez só, alguns minutos depois do próximo login, anota a memória
em uso e os programas mais pesados e se apaga.

**O que não fazemos e por quê.** Uma página com o que ficou de fora de propósito: o que é perigoso (kernel, drivers,
`bcdedit`, desligar VBS, Windows Update, Defender ou firewall, `hosts`, tweak de TCP, resolução de timer, MSI mode,
arquivo de paginação fixo, apagar cache de shader, remover Edge, WebView2, Loja ou Xbox) e o que é placebo.

## Instalar

Do zip da release: descompacte e rode, dentro da pasta descompactada,

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

Ele instala em `%LOCALAPPDATA%\Programs\Afinador\<versão>` e cria o atalho **Afinador** no Menu Iniciar. Da pasta do
código, `tools\install.ps1` compila e instala. Remover: `install.ps1 -Remove` (o que foi aplicado continua aplicado;
use "Desfazer tudo" nos Ajustes antes, se quiser voltar tudo).

Os valores originais, o histórico de medições e os ajustes ficam em `%USERPROFILE%\.afinador` e nunca são apagados
pela instalação nem pela atualização.

## Atualizar

Ajustes → Atualização procura a versão nova nas releases do GitHub, baixa o zip para Downloads, confere o SHA-256 e
mostra o arquivo no Explorador. Aí é descompactar e rodar o `install.ps1` de dentro. O app nunca troca o próprio exe
sozinho (antivírus acusa isso; detalhe no `CLAUDE.md`).

## Linha de comando

```
afinador --check [--json]            estado de cada item
afinador --background [--json]       o que abre com o Windows e o que está rodando
afinador --diag [--json]             diagnóstico
afinador --apply-recommended [--no-restore-point] [--enable-protection]
afinador --undo-all                  desfaz tudo o que o Afinador mudou
afinador --lang pt|en
afinador-bench [--rounds 3] [--seconds 6] [--quick] [--save] [--out <arquivo.json>] [--list]
```

Saída: 0 deu certo, 1 falhou, 2 argumento errado, 5 o UAC foi cancelado.
