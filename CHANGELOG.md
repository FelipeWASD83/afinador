# Changelog

## 1.1.0 (29/12/2026)

**Novo**
- O Leme, a central de controle, mostra quantos recomendados já estão feitos e quantos faltam, com o que o Afinador viu
  na última verificação. Ele só lê esse resumo e abre o Afinador: aplicar continua sendo só daqui.

## 1.0.1 (11/12/2026)

**Corrigido**
- Teste de desempenho em processador com núcleos de desempenho e de eficiência (Core Ultra, Core de 12ª geração em
  diante): sem janela, o Windows tratava o teste como trabalho de fundo e ia empurrando ele para os núcleos lentos, e a
  parte do processador caía a cada rodada (200, 177, 128 fps). Agora ele roda na velocidade de um jogo na frente.
- A comparação antes e depois nunca usa margem menor que 7%, a variação medida entre execuções sem nada mudar. Antes,
  duas medições iguais podiam aparecer como "melhor 4,6%".

## 1.0.0 (11/12/2026)

**Novo**
- Primeira versão. Otimizar em cinco categorias (Jogos, Windows em segundo plano, Apps que vêm com o Windows,
  Privacidade e Limpeza), cada item com o que faz, por que ajuda, o risco, o estado neste PC e Aplicar e Desfazer
  separados. O valor original é guardado antes de mexer, e um ponto de restauração é criado antes de aplicar.
- "Otimizar tudo" com os recomendados marcados, item por item e categoria por categoria.
- Segundo plano: tudo o que abre com o Windows ou está rodando, por programa, com RAM e CPU de agora, e as ações de
  não abrir com o Windows, abrir alguns minutos depois, fechar agora e bloquear em segundo plano, todas reversíveis.
- Diagnóstico só de leitura do PC (placa de vídeo, memória, monitores, disco, antivírus).
- Desempenho: teste próprio em Vulkan, com parte presa na placa de vídeo e parte no processador, três rodadas,
  margem de ruído medida, histórico e comparação antes e depois. Medição de RAM no próximo início.
- Página "O que não fazemos e por quê".
- Desfazer tudo nos Ajustes, idioma (igual ao Windows, português ou inglês) e atualização pelas releases do GitHub.
- Linha de comando para conferir, aplicar os recomendados e desfazer tudo.
