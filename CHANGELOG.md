# Novidades do Telinha

<!--
Formato lido pelo app (web/src/lib/changelog.svelte.ts) e pelo scripts/publish-release.ps1:

## <versão> · <data>
> Frase de destaque (vira a nota da atualização)
### Novidades | Melhorias | Correções
- **Título** — descrição   (em Novidades vira um cartão; nas outras seções, um item)

A versão mais nova fica no topo.
-->

## 1.2.2 · 29/12/2026
> A transmissão não é mais encerrada quando a conexão cai: ela se reconecta sozinha.
### Correções
- **Transmissão encerrada por queda de conexão** — Se a internet oscilar, trocar de rede ou o servidor de vídeo cair, o Telinha se reconecta sozinho por até 5 minutos, em vez de encerrar com o aviso de que a conexão com o Cloudflare Realtime caiu. Quem assiste volta sem precisar clicar em nada, desde que a queda dure menos de 1 minuto.
- **Tela parada que sumia** — Uma tela sem movimento por mais de 30 segundos podia deixar de aparecer para quem assiste.
- **Assistir com internet instável** — Quem assiste tenta voltar por mais tempo antes de desistir.
### Melhorias
- **Início mais teimoso** — Se a primeira conexão falhar, o Telinha tenta de novo antes de mostrar um erro.

## 1.2.1 · 29/12/2026
> Transmissões em 60 FPS sem câmera lenta, com imagem bem mais nítida, e o fim do erro de H.264 que impedia algumas pessoas de transmitir.
### Melhorias
- **Imagem mais nítida** — A transmissão usa mais da internet disponível: em 1080p a 60 FPS, o padrão passou de cerca de 3 para 7,8 Mbps nas cenas com movimento. Tela parada continua gastando quase nada. Dá para mudar em Configurações → Transmissão → Uso de internet.
- **Ajuste à internet de quem transmite** — Se a sua internet não der conta, o Telinha baixa a qualidade sozinho e volta a subir depois, em vez de travar para todos.
- **Assistir mais suave** — Em conexões que perdem dados, como Wi-Fi fraco, o vídeo espera um instante para receber o que faltou e continua fluido. O ajuste é automático.
- **Transmitir jogando** — A captura e o envio têm prioridade quando um jogo ocupa a placa de vídeo, e a versão leve não atrasa mais a principal.
### Correções
- **Câmera lenta em 60 FPS** — Quando o computador de quem transmite não alcançava 60 quadros por segundo, o vídeo tocava devagar e depois corria para alcançar. Agora ele segue o tempo real.
- **Erro de H.264 ao transmitir** — Se a placa de vídeo recusa o codificador, o Telinha tenta outros jeitos de transmitir em vez de desistir.
- **Quadros trocados com a placa cheia** — Com a placa de vídeo no limite, um quadro podia ser desenhado por cima de outro que ainda estava sendo enviado.

## 1.2.0 · 24/12/2026
> O Telinha ficou bem mais leve: gasta menos processador, memória e placa de vídeo para transmitir, assistir e ficar aberto.
### Melhorias
- **Transmitir pesa menos** — Compartilhar a tela gasta cerca de metade do processador de antes, com a mesma qualidade, e a memória volta ao normal quando a transmissão acaba.
- **App mais leve o tempo todo** — Os temas, as luzes, os fundos e os avatares animados foram redesenhados para gastar menos processador, memória e placa de vídeo, com o mesmo visual.
- **Descanso ao minimizar** — Minimizado ou na bandeja, o Telinha quase não usa o computador. Se você estiver assistindo, o som continua e o vídeo volta em cerca de 1 segundo quando você reabre a janela.
- **Efeito de perfil no palco** — O efeito de abertura agora toca só quando você começa a assistir e cobre o carregamento da tela.
- **GIFs pausam onde estão** — Ao sair da janela, os GIFs param no quadro que estavam mostrando, em vez de voltar ao começo.
- **Atualização do servidor** — Prévias de GIF mais leves e a correção de quem é removido do grupo dependem do servidor da comunidade. Quem criou a comunidade atualiza em Configurações → Minha conta → Servidor da comunidade.
### Correções
- **Vídeo que sumia com o som tocando** — Depois de fechar a janela e reabrir pela bandeja, a transmissão podia ficar só com o som até reiniciar o app.
- **Transmissão que caía ao trocar a qualidade** — Trocar a qualidade várias vezes na mesma transmissão podia encerrá-la.
- **Tela parada sem imagem** — Quem começava a assistir a uma tela sem movimento podia ficar sem imagem. Agora ela aparece em cerca de 1 segundo.
- **Placa de vídeo que para de responder** — Se a placa de vídeo parar de entregar a imagem durante a transmissão, o Telinha continua pelo processador.
- **Removido durante a transmissão** — Quando alguém é removido do grupo enquanto transmite, a transmissão termina para todos.
- **Avisos** — Clicar em uma notificação ou em voltar na janelinha abre o Telinha na frente das outras janelas.

## 1.1.1 · 22/12/2026
> Transmissões de jogos em HDR chegam com as cores certas, sem a imagem estourada.
### Correções
- **Jogos em HDR sem estourar** — Quando o HDR do Windows está ligado, o Telinha agora converte as cores na hora de capturar a tela. Quem assiste vê o jogo como ele é, sem precisar de filtro. A correção vale quando quem transmite está nesta versão.
- **HDR ligado ou desligado durante a transmissão** — A transmissão acompanha a mudança sozinha, com uma pausa de cerca de meio segundo.
### Melhorias
- **Filtro Anti-HDR** — Ele continua no menu de imagem, para amigos que ainda estão em uma versão antiga. Se você deixou o Anti-HDR ligado para alguém e a imagem ficou escura, escolha "Original".

## 1.1.0 · 13/12/2026
> Compartilhe a tela pelo celular, receba avisos com o app fechado e assista em uma qualidade que se ajusta à sua internet.
### Novidades
- **Tela pelo celular** — No Android, o botão de compartilhar no topo do grupo transmite a tela do aparelho. A transmissão continua com o Telinha em segundo plano. Por enquanto ela vai sem o som do aparelho.
- **Avisos com o app fechado** — No Android, ligue "Avisar com o app fechado" em Configurações → Notificações para receber as mensagens mesmo com o Telinha fechado. O Android mostra um aviso fixo e discreto enquanto isso.
- **Qualidade que se ajusta** — Quem compartilha a tela pelo computador envia também uma versão mais leve. Quem assiste passa para ela sozinho quando a internet piora e volta quando melhora. No menu da transmissão, em Qualidade, dá para escolher Automática, Original ou Econômica.
- **Efeitos de abertura novos** — Cada um dos 21 temas de perfil ganhou uma cena própria ao abrir o cartão, o perfil completo e o quadro de quem transmite.
### Melhorias
- **Atualização do servidor** — Os avisos com o app fechado e a qualidade que se ajusta dependem do servidor da comunidade. Quem criou a comunidade atualiza em Configurações → Minha conta → Servidor da comunidade.

## 1.0.10 · 12/12/2026
> Correções da câmera no celular: o botão agora aparece na conversa privada.
### Correções
- **Câmera na conversa privada** — No celular, o botão de câmera não aparecia no topo da conversa privada. Agora aparece, como nos grupos.
- **Telinha no Android** — O primeiro arquivo da 1.0.9 para Android fechava ao abrir. Se o seu ficou assim, baixe o APK desta versão e instale por cima; a conta continua conectada.

## 1.0.9 · 12/12/2026
> Câmera no computador e no celular: sozinha no palco ou numa bolha sobre a tela compartilhada.
### Novidades
- **Câmera** — Ligue a webcam pelo botão de câmera no topo do grupo ou da conversa. Sem tela compartilhada, a câmera aparece no palco como uma transmissão.
- **Bolha sobre a tela** — Quem compartilha a tela e liga a câmera aparece numa bolha por cima da transmissão. Cada pessoa arrasta, redimensiona ou recolhe a bolha, e isso vale só para o app dela.
- **Câmera no celular** — No Android dá para ligar a câmera, virar entre a frontal e a traseira e assistir às câmeras dos outros. Se você sair do app, a câmera volta sozinha quando retornar em até um minuto.
### Melhorias
- **Atualização do servidor** — A câmera depende do servidor da comunidade. Quem criou a comunidade atualiza em Configurações → Minha conta → Servidor da comunidade, e o botão de câmera aparece para todos depois disso.

## 1.0.8 · 12/12/2026
> O servidor da comunidade responde mais rápido e o app ficou mais protegido. Nada muda no que você vê ou em como o app funciona.
### Melhorias
- **Chat mais rápido** — Enviar, responder, reagir, editar e abrir um grupo fazem menos da metade das consultas ao banco de dados do servidor da comunidade.
- **Servidor mais econômico** — A sala de cada grupo guarda o que precisa na memória e mantém as conexões sem acordar o servidor a cada aviso, o que gasta menos do plano gratuito da Cloudflare.
- **Prévias de link mais seguras** — O app só busca prévias de link e mídias em endereços públicos da internet. Links para o próprio computador ou para a rede local não são mais abertos.
- **Proteção extra na janela** — A janela do app só carrega conteúdo das origens que o Telinha usa.
- **Atualização do servidor** — O ganho de velocidade do chat fica no servidor da comunidade. Quem criou a comunidade atualiza em Configurações → Minha conta → Servidor da comunidade.

## 1.0.7 · 11/12/2026
> Temas de perfil repintados, três temas novos e mais jeitos de deixar o perfil com a sua cara: estilo do nome, matiz ajustável e efeito de abertura.
### Novidades
- **Temas repintados** — Todos os temas de perfil foram redesenhados na placa do nome, na borda do avatar e no fundo do cartão, agora com luz, degradês e pintura suave. O cartão também ganhou uma moldura do tema.
- **Três temas novos** — Prisma, Outono e Rosas.
- **Estilo do nome** — Além da fonte, o nome pode ter um degradê ou um brilho: Aurora, Ouro, Fogo, Neon, Oceano, Sakura, Arco-íris e outros. Fica no editor de perfil, em Estilo do nome.
- **Matiz ajustável** — Um controle gira a cor do tema, da placa do nome e da borda do avatar. O mesmo tema pode ficar roxo, verde ou vermelho.
- **Efeito de abertura** — Cada tema toca um efeito curto quando o cartão ou o perfil completo abre.
- **Tema no palco** — O quadro de quem transmite usa o tema da pessoa: o fundo antes de o vídeo aparecer, a moldura em volta do vídeo e o efeito de abertura ao entrar.
### Melhorias
- **Arte mais leve** — Os temas são desenhados uma vez e reaproveitados, então pesam menos na lista de membros e no chat.
- **Sem atualização do servidor** — Estilo do nome e matiz usam o que o servidor da comunidade já aceita. Quem estiver em uma versão anterior vê esses perfis sem o tema ou com a fonte padrão até atualizar.
### Correções
- **Notas pessoais** — Abrir o cartão de alguém não causa mais um erro interno ao carregar a nota que você escreveu sobre a pessoa.

## 1.0.6 · 11/12/2026
> A transmissão não cai mais para 1 quadro por segundo enquanto alguém assiste.
### Melhorias
- **Atualização do servidor** — As correções da contagem, do reinício e do vídeo congelado ficam no servidor da comunidade. Quem criou a comunidade atualiza em Configurações → Minha conta → Servidor da comunidade.
### Correções
- **Transmissão travada em 1 quadro por segundo** — A imagem de quem você assistia podia cair de repente para cerca de 1 quadro por segundo, com o som normal, e só voltava por alguns segundos ao parar e assistir de novo. O app de quem transmite achava que ninguém estava assistindo e reduzia o envio. Agora a transmissão mantém sempre a qualidade escolhida. Quem transmite precisa estar nesta versão.
- **Contagem de quem assiste** — Quem assistia a duas transmissões, usava a mesma conta em dois aparelhos ou voltava de uma reconexão podia sumir da lista de espectadores mesmo assistindo. A lista agora mostra todo mundo.
- **Transmissão encerrada quando o servidor reiniciava** — Depois de um reinício do servidor, a transmissão podia ser encerrada se um espectador reconectasse antes de quem transmitia. Agora todos têm um minuto para voltar.
- **Vídeo congelado logo ao começar a assistir** — Em um momento raro, o servidor fechava a transmissão que você tinha acabado de abrir.

## 1.0.5 · 11/12/2026
> Celular com zoom por pinça, desenho que funciona e abertura rápida; no PC, uma interface mais limpa e efeitos de fundo refeitos.
### Novidades
- **Zoom por pinça no celular** — Use dois dedos para aproximar e mover a transmissão. Com zoom, um dedo arrasta a imagem e o vídeo passa a usar toda a área do palco.
- **Efeitos de fundo refeitos** — Chuva, neve, sakura, vagalumes, estrelas e brasas foram redesenhados: cada um tem a sua forma, e as partículas entram e saem pela borda em vez de sumir no meio da tela.
- **Fixar ao lado da tela cheia** — O botão de fixar uma transmissão saiu do menu e fica junto dos outros controles da tela.
### Melhorias
- **Interface mais limpa** — Menos enfeites, brilhos e rótulos em maiúsculas. Informação repetida saiu de cena: os contadores no cabeçalho do canal, a placa AO VIVO, as marcas nos cantos do palco e os botões duplicados de buscar e assistir.
- **Animações mais calmas** — Painéis, menus e controles deslizam sem o quique de antes.
- **Áudio por aplicativo** — Ao compartilhar a tela, os aplicativos aparecem em uma lista com caixas de marcar, com os que estão tocando no topo.
- **Toques no celular** — Tocar na transmissão mostra os controles, segurar aponta o laser e soltar manda um ping. Tocar em uma mensagem mostra as ações, e segurar abre o menu.
- **Imagens do chat no celular** — Dá para aproximar com dois dedos, arrastar e deslizar para a próxima imagem.
- **Barra de desenho no celular** — Cores e ferramentas ficaram do tamanho de um dedo, e dá para dar zoom sem sair do modo desenho.
- **Menos barulho na tela** — A barra de status agora vem desligada, e o contador de mensagens só aparece perto do limite.
### Correções
- **Abertura lenta no celular** — Em redes com IPv6 que não funciona, o app levava mais de 20 segundos para abrir ou entrar. Agora conecta em poucos segundos.
- **Desenho cortado no celular** — O traço parava sozinho ao mover o dedo na vertical.
- **Botão voltar do Android** — Voltar com um menu aberto fechava o menu e, no mesmo toque, saía do app.
- **Luz da transmissão sem emendas** — A luz ambiente agora é uma só atrás de todos os painéis, sem diferença nos cantos.
- **Controles que travavam no celular** — Barras deslizantes, a roda de cores e o recorte da foto de perfil não ficam mais presos no meio do arrasto.

## 1.0.4 · 09/12/2026
> Visual novo: painéis retos, cantos discretos e um chat mais compacto.
### Novidades
- **Visual novo** — A interface foi redesenhada: painéis colados com linhas finas, cantos discretos no lugar das pílulas e círculo só para pessoas. Seus temas, fundos e cores continuam funcionando.
- **Busca na barra de título** — A barra do topo mostra o grupo e o canal em que você está e ganhou um campo de busca rápida no centro.
### Melhorias
- **Canal aberto em destaque** — O canal em que você está aparece em um bloco na cor de destaque, e quem está transmitindo ganha uma placa vermelha AO VIVO.
- **Chat mais compacto** — Avatares menores e a hora alinhada à direita deixam mais mensagens na tela.
- **Grupos na lateral** — Os ícones de grupo viraram blocos menores: o grupo aberto fica em cores e marcado por uma barra, os outros ficam mais discretos.
- **Botões e seleção mais sóbrios** — Botões sem brilho e um realce neutro ao passar o mouse, no lugar da cor de destaque em tudo.
- **Palco com marcas de visor** — A área da transmissão ganhou marcas nos cantos no lugar da moldura arredondada.

## 1.0.3 · 09/12/2026
> Telinha muito mais leve, rápido e econômico — especialmente em celulares mais fracos, tanto navegando quanto assistindo transmissões.
### Melhorias
- **Transmissões mais leves e lisas** — Assistir a uma tela agora usa o decodificador de vídeo nativo do aparelho direto na tela, reduzindo bastante o uso de processador, memória e bateria. Ao minimizar o app, o vídeo pausa sozinho e o áudio continua tocando.
- **Interface mais fluida no celular e no PC** — Luzes de fundo, Ambilight, bordas animadas e painéis foram redesenhados para consumir uma fração da placa de vídeo e pausar completamente quando nada está em movimento ou quando o app vai para segundo plano.
- **Abertura bem mais rápida** — O app agora abre sem travas na tela inicial, carrega dados da conta em paralelo e só baixa temas, emojis e telas pesadas quando você abre cada uma delas.
- **Menos bateria e internet em segundo plano** — Todas as salas passaram a compartilhar uma única conexão assíncrona, as respostas vêm comprimidas e avatares, banners e fotos ficam em cache controlado em memória e no disco.
- **Chat e seletores mais ágeis** — Rolar conversas longas, abrir emojis, favoritos de GIFs e trocar de sala ficou bem mais leve. Enviar fotos pelo celular agora reduz imagens enormes antes de subir.
- **Transmitir no PC gasta menos recurso** — Assistir à própria transmissão reaproveita o vídeo já codificado sem capturar a tela duas vezes, e o envio de vídeo e áudio ficou mais estável.
### Correções
- **Travamentos progressivos no Android** — Eliminados vazamentos de memória ao assistir transmissões, exibir GIFs na tela e enviar imagens pelo chat.
- **Gesto de deslizar no celular** — Rolar o chat para cima e para baixo não trava mais esperando a detecção de gestos laterais, e os painéis fechados não continuam desenhando atrás da conversa.

## 1.0.2 · 09/12/2026
> Entre com a sua conta em outro aparelho sem convite, e veja pedidos de amizade e novos integrantes na hora.
### Novidades
- **Já tenho uma conta** — A primeira tela agora tem dois caminhos: Tenho um convite e Já tenho uma conta. No segundo, digite o endereço da comunidade e entre com usuário e senha, sem precisar de convite.
- **Copiar endereço da comunidade** — Em Configurações → Minha conta → Comunidade, o botão Copiar endereço pega o endereço para você usar em outro aparelho.
### Melhorias
- **Pedidos de amizade na hora** — Um pedido de amizade chega no mesmo instante para quem está com o app aberto, com som e, se o Telinha estiver em segundo plano, uma notificação que abre os pedidos pendentes.
- **Pedido enviado aparece na hora** — O pedido que você manda já entra em Pendentes e no cartão da pessoa assim que é enviado.
### Correções
- **Novos integrantes** — Quem entra num grupo aparece na lista de integrantes de quem já está com o app aberto, sem precisar reiniciar.
- **Pedidos que sumiam** — Uma atualização da lista de amigos que chegava atrasada podia esconder um pedido recém-enviado ou recém-aceito.

## 1.0.1 · 07/12/2026
> GIF na tela sem fundo, com a duração e a velocidade que você escolher.
### Novidades
- **GIF sem fundo** — Ligue Tirar fundo sólido ao escolher o GIF: se o fundo for de uma cor só (preto, branco, verde...), ele aparece recortado na tela.
- **Duração e velocidade do GIF** — Escolha por quanto tempo o GIF fica na tela, de 0,5 a 5 segundos, e a velocidade em que ele toca, de 0,25× a 3×.
### Melhorias
- **Prévia ao posicionar** — O GIF que você arrasta para escolher o lugar já toca como vai aparecer: recortado, na velocidade e na duração escolhidas.

## 1.0.0 · 06/12/2026
> O Telinha agora é aberto: crie a sua própria comunidade na sua conta da Cloudflare ou entre em outras por link de convite.
### Novidades
- **Crie a sua comunidade** — Em Criar minha comunidade, um passo a passo com imagens ensina a abrir uma conta gratuita na Cloudflare e a criar um token. Você cola o token e o Telinha instala o servidor sozinho, na sua conta.
- **Convites por link** — O convite agora é um link que já leva o endereço da comunidade. Quem recebe só cola o link no Telinha e cria a conta.
- **Várias comunidades** — Entre em mais de uma comunidade e troque entre elas em Configurações → Minha conta → Comunidade. Cada uma guarda a sua própria conta.
- **Painel do dono** — Quem criou a comunidade atualiza o servidor, liga ou desliga as imagens do chat e configura os GIFs em Configurações → Minha conta → Servidor da comunidade.
### Melhorias
- **Imagens no chat são opcionais** — Uma comunidade sem o armazenamento R2 funciona normalmente, só sem envio de imagens. Fotos de perfil, banners e ícones de grupo continuam funcionando.
- **Atualizações assinadas** — O app passa a se atualizar pelos Releases do projeto no GitHub e só instala versões com a assinatura do projeto.
- **Atualização no celular** — O app para Android avisa quando sai uma versão nova, baixa a atualização e abre o instalador do Android para você confirmar.

## 0.9.17 · 06/12/2026
> O GIF na tela volta a aparecer para quem assiste, e agora dura no máximo 5 segundos.
### Melhorias
- **GIF de até 5 segundos** — GIFs longos são cortados em 5 segundos, na tela de quem transmite e no vídeo de quem assiste. Os mais curtos tocam até o fim e somem.
### Correções
- **GIF sumido para quem assiste** — O GIF mandado para a tela de alguém voltou a tocar no vídeo de todo mundo, e não só na tela de quem transmite.

## 0.9.16 · 06/12/2026
> Escolha onde o seu GIF cai na tela dos outros, e limpe ou desligue tudo o que aparece na sua tela com um atalho, de qualquer programa.
### Novidades
- **Escolha onde o GIF cai** — Depois de escolher o GIF, clique no ponto do vídeo onde ele deve aparecer. Esc ou clique direito cancela; em Tela inteira ele vai direto.
- **Atalhos para a sua tela** — Ctrl+Shift+F9 limpa desenhos e GIFs da sua tela, e Ctrl+Shift+F10 liga ou desliga tudo o que os espectadores colocam nela. Enquanto você transmite, funcionam em qualquer programa. Troque as teclas em Configurações → Atalhos.
### Melhorias
- **GIF toca uma vez e some** — O GIF na tela não fica mais repetindo por 6 segundos: toca até o fim e desaparece.

## 0.9.15 · 05/12/2026
> Mande um GIF para a tela de quem está transmitindo, do tamanho que quiser, até a tela inteira.
### Novidades
- **GIF na tela de quem transmite** — Assistindo a uma transmissão, aperte G (ou abra Reagir → GIF, ou o menu Mais) e escolha um GIF do Klipy: ele aparece na tela de verdade de quem está transmitindo e no vídeo de todo mundo por 6 segundos. O controle Tamanho na tela vai de 10% até Tela inteira. Quem transmite decide quem pode mandar no mesmo lugar dos desenhos.

## 0.9.14 · 05/12/2026
> Modo Cinema de verdade, tela cheia que ocupa o monitor inteiro, tela destacada que volta sozinha, barra do vídeo mais limpa e desenhos e reações funcionando para todo mundo.
### Novidades
- **Quem pode desenhar na sua tela** — No menu Mais (⋯) da sua transmissão, escolha entre Todos, Escolher pessoas ou Ninguém. Cada desenho some sozinho depois de 20 segundos, então a tela de quem transmite nunca fica coberta.
- **Tela destacada que vai e volta** — Ao voltar para o Telinha, a tela destacada volta para o palco. Ao minimizar de novo, ela se destaca sozinha no mesmo lugar e com o mesmo tamanho.
- **Uso de internet da transmissão** — Em Configurações → Transmissão, escolha Econômico, Equilibrado ou Máxima. Sem ninguém assistindo, o envio cai sozinho para quase zero.
### Melhorias
- **Modo Cinema** — Fundo preto de verdade, sem vidro nem bordas: o vídeo ocupa toda a área do app, com as barras e o cabeçalho recolhidos.
- **Barra do vídeo mais limpa** — Ficam à vista só Reagir, Desenhar, Volume, Destacar, Tela cheia e Fechar. Laser, Imagem, Modo Cinema, Print, Estatísticas e Fixar estão no menu Mais (⋯), com os atalhos ao lado.
- **Ambilight nas laterais** — O brilho do vídeo agora também ilumina a barra de canais e o painel da direita.
- **Controles somem sozinhos** — Com o mouse parado, os botões sobre o vídeo desaparecem; em tela cheia e no Modo Cinema o cursor também some.
### Correções
- **Desenhos e reações não apareciam para os outros** — Traços e emojis enviados por quem assistia não chegavam às outras telas.
- **Tela cheia** — O vídeo agora ocupa o monitor inteiro, sem bordas, sem as barras laterais e sem sobrar espaço embaixo.
- **Perfil durante uma transmissão** — Clicar na sua foto com uma tela aberta só escurecia o app, sem mostrar o editor de perfil.
- **Menu de volume** — Clicar fora do menu de volume de uma tela agora fecha o menu.

## 0.9.13 · 23/11/2026
> Corrige o consumo enorme de internet ao transmitir em algumas placas de vídeo.
### Correções
- **Consumo de internet ao transmitir** — Em algumas placas de vídeo, a transmissão podia passar de 100 Mbps mesmo com a tela parada, e quem assistia recebia tudo isso. Agora o Telinha confere quanto está enviando de verdade e, se a placa ignorar o limite, troca sozinho para o codificador próprio, sem derrubar a transmissão.
- **Transmitir sem codificador de vídeo na placa** — Computadores sem codificador H.264 na placa de vídeo davam erro ao começar a transmitir.

## 0.9.12 · 23/11/2026
> Transmissões gastam muito menos internet, para quem transmite e para quem assiste.
### Melhorias
- **Transmissões gastam muito menos internet** — Telas com pouco movimento (sites, documentos, chat, jogo parado) usam até 4× menos dados, tanto para quem transmite quanto para quem assiste. Alguém entrando para assistir ou uma conexão instável não fazem mais todo mundo receber rajadas de quadros completos.

## 0.9.11 · 18/11/2026
> Desenhe na tela dos amigos ao vivo (com limpeza e trava), filtro Anti-HDR e imagem por amigo, reações flutuantes com combo, Ambilight dinâmico, Modo Cinema, clima atrás do vidro e animações em 144 Hz.
### Novidades
- **Desenhar na tela ao vivo + Trava de desenhos** — Ative o lápis na transmissão (ou a tecla D) para desenhar traços permanentes na tela de quem está transmitindo, com escolha de cor, espessura e desfazer (Ctrl+Z). Os desenhos aparecem no palco para todos e diretamente sobre o monitor físico de quem transmite (sem bloquear cliques e invisíveis na captura). Quem transmite pode limpar tudo ou trancar novos desenhos a qualquer momento.
- **Filtros de imagem ao vivo e Anti-HDR** — Clique no botão de imagem no topo da transmissão (ou tecla H) para corrigir transmissões estouradas de quem joga com HDR do Windows ligado (Anti-HDR e Anti-HDR Forte), clarear cavernas em jogos escuros (Sombras+), ativar Cinema Vivo ou Luz Noturna, ou ajustar os 5 controles finos ao vivo. O Telinha lembra o filtro escolhido para cada amigo.
- **Reações flutuantes com Combo** — Reaja ao vivo na transmissão (botão de reação ou tecla R): os emojis sobem flutuando no palco para todo mundo, acumulam um contador de Combo quando a sala reage junta e também flutuam discretamente no canto do monitor de quem está transmitindo.
- **Ambilight flutuante configurável** — O palco agora lê as cores reais das bordas do vídeo e projeta um brilho Ambilight dinâmico de 4 zonas em volta da transmissão e atrás do vidro do app (configurável em Configurações → Fundo e Transmissão).
- **Modo Cinema (apagar as luzes)** — O botão de claquete no vídeo (ou tecla T) recolhe as colunas laterais, escurece o ambiente e destaca o vídeo com o Ambilight.
- **Clima e partículas atrás do vidro** — Em Configurações → Fundo, escolha entre Chuva, Neve, Pétalas de Sakura, Vagalumes, Poeira Estelar ou Brasas com controle de quantidade e velocidade. Tudo roda a 30 FPS sem alocações e pausa sozinho quando a janela fica em segundo plano.
### Melhorias
- **Animações mais lisas em 144 Hz** — Transições de janelas, configurações, menus, switches, seletores, cartões e barras laterais agora rodam 100% em subpixel na GPU (`translate3d` e `scale`) com vidro fosco cacheado, eliminando micro-degraus e recálculos de layout.

## 0.9.10 · 18/11/2026
> Ajustes ao vivo na transmissão sem cair, novo estúdio compacto de Fundo com busca de GIFs no Klipy e o novo tema completo de perfil Astrolábio.
### Novidades
- **Ajustes ao vivo da transmissão** — Mude a resolução, o FPS, a fonte de áudio, silencie o som, oculte pings da tela física ou troque de monitor no meio da transmissão sem desconectar quem está assistindo, direto pela barra inferior ou em Ajustar transmissão ao vivo.
- **Novo fundo compacto + GIFs do Klipy** — A página Configurações → Fundo foi redesenhada em três cartões enxutos com controle de vidro na prévia, estilos rápidos, pílulas de efeitos sob demanda e busca integrada do Klipy (GIF e WebP animados).
- **Novo tema de perfil: Astrolábio** — Tema completo com placa de nome, borda de avatar com órbitas armilares 3D e ambiência estelar em safira, ouro e ciano-astral.
### Correções
- **Miniatura da imagem de fundo** — Evita que a miniatura em Configurações → Fundo fique em branco após ajustar vários efeitos seguidos.

## 0.9.9 · 08/11/2026
> Chat ao lado do palco, print da transmissão, busca rápida no Ctrl+K, caixa de entrada, bandeja do Windows, busca no histórico, formatação com spoilers e blocos de código, silenciar conversas e nada se perde quando o app fecha ou a internet cai.
### Novidades
- **Chat ao lado do palco** — Num grupo, o botão de balão no topo do palco abre o chat de texto ao lado da transmissão, no lugar da lista de pessoas. Dá para assistir e conversar ao mesmo tempo, e sua escolha fica salva.
- **Print da transmissão** — O botão da câmera (ou a tecla S) tira um print do que está na tela: ele vai para a área de transferência e, com o chat aberto, já entra na mensagem para enviar.
- **Aviso de quem entrou ao vivo** — Quando alguém começa a transmitir, um aviso conta quem e onde, inclusive com o app na bandeja. No chat do grupo, uma faixa com o botão Assistir leva direto à transmissão.
- **Privacidade ao transmitir** — Com sua tela ao vivo, os avisos só dizem que chegou mensagem, sem nome nem texto, para ninguém ler suas conversas na transmissão. Dá para mudar em Configurações → Transmissão.
- **Estatísticas do vídeo** — A tecla I (ou o botão no vídeo) mostra resolução, quadros por segundo e dados recebidos de cada transmissão.
- **Lembretes** — No menu do botão direito numa mensagem, peça para ser lembrado em 20 minutos, 1 hora, 3 horas ou amanhã de manhã. Os lembretes ficam na caixa de entrada e funcionam com o app na bandeja.
- **Notas sobre as pessoas** — O cartão de perfil de alguém ganhou um campo de nota que só você vê.
- **O Telinha na bandeja** — O X agora esconde o app perto do relógio em vez de fechar, então as mensagens continuam avisando. O ícone ganha um ponto vermelho quando há algo sem ler, e o botão direito nele traz Não perturbe e Sair. Dá para desligar em Configurações → Interface.
- **Iniciar com o Windows** — Uma opção em Configurações → Interface abre o Telinha escondido na bandeja quando você liga o computador.
- **Caixa de entrada (Ctrl+Shift+M)** — O ícone no topo reúne as menções e respostas a você de todos os grupos e conversas, e um clique leva até a mensagem.
- **Mensagens salvas** — Clique com o botão direito numa mensagem e salve para ver depois, na aba Salvas da caixa de entrada. Elas ficam neste aparelho.
- **Marcar como não lida** — No mesmo menu, para voltar àquela mensagem depois, com contador e tudo.
- **Galeria e zoom nas imagens** — No visualizador, a roda do mouse dá zoom onde o cursor está, arrastar move a imagem, dois cliques aproximam, e as setas passam pelas imagens da conversa.
- **Comandos no chat** — Digite / para ver a lista: /gif, /spoiler, /shrug, /flip, /unflip, /nperturbe e /silenciar.
- **Fixar conversas** — Clique com o botão direito num amigo e fixe a conversa no topo da lista.
- **Organizar os grupos** — Arraste os grupos na barra da esquerda para colocar na ordem que quiser. O Ctrl+1–9 segue essa ordem.
- **Busca rápida (Ctrl+K)** — Vá para qualquer conversa, canal, grupo ou transmissão ao vivo escrevendo só parte do nome, sem tirar a mão do teclado. Ela já abre com o que está sem ler e as conversas recentes, e também faz ações e abre qualquer página das Configurações: digite "fonte", "laser" ou "wallpaper" e vá direto. Comece com # para ver só canais, @ para pessoas e > para ações.
- **Buscar na conversa (Ctrl+F)** — Procure em todo o histórico da conversa, sem ligar para acentos. Filtre por imagens, links ou menções a você, use de:nome para ver as mensagens de alguém e clique num resultado para ir até a mensagem.
- **Formatação nas mensagens** — **negrito**, *itálico*, __sublinhado__, ~~riscado~~ e `código`, além de citações (>), títulos (#) e listas (-). Ctrl+B, Ctrl+I e Ctrl+E aplicam no texto selecionado.
- **Blocos de código** — Três crases criam um bloco com a linguagem no topo e um botão de copiar.
- **Spoilers** — Escreva ||entre duas barras duplas|| para esconder um texto até alguém clicar. Spoilers nunca aparecem em avisos, nas respostas nem nas prévias da lista.
- **Silenciar grupos, canais e conversas** — Clique com o botão direito num grupo, canal ou amigo, ou no sininho do cabeçalho, e silencie por 1, 8 ou 24 horas ou até reativar. Menções e respostas a você continuam avisando. A lista dos silenciados fica em Configurações → Notificações.
- **Não perturbe** — A lua ao lado do seu nome desliga sons, avisos e o piscar da barra de tarefas pelo tempo que você escolher, para jogar, trabalhar ou dormir em paz.
- **Reações em um clique** — Passe o mouse numa mensagem e reaja com um dos seus emojis mais usados.
- **Prévia das conversas** — A lista de mensagens diretas agora fica em ordem de atividade e mostra a última mensagem e quem está digitando.
### Melhorias
- **Volume de cada pessoa** — O volume e o silêncio que você escolhe para alguém ficam guardados para as próximas transmissões.
- **Quem está assistindo** — Passe o mouse no número de espectadores para ver os nomes.
- **Compartilhar mais rápido** — A janela de compartilhar já vem com a última tela usada, e Enter começa a transmissão.
- **Tamanho do texto no teclado** — Ctrl + = aumenta, Ctrl + - diminui e Ctrl + 0 volta ao normal.
- **Data ao rolar** — Rolando o histórico, um selo no topo mostra o dia das mensagens que estão passando.
- **A janela lembra de você** — O Telinha abre no mesmo lugar e no mesmo tamanho em que você deixou, e maximizado se estava assim.
- **Abrir de novo traz a janela** — Abrir o Telinha quando ele já está rodando traz a janela de volta, em vez de abrir outra cópia.
- **Atualiza sozinho na bandeja** — Com a janela escondida, ele procura versões novas de tempos em tempos e se atualiza sem interromper uma transmissão.
- **Primeiros passos** — Quem está começando vê uma lista curta: adicionar um amigo, entrar num grupo e colocar uma foto.
- **Atalhos no palco** — F para tela cheia, M para silenciar a transmissão e P para destacar.
- **Menu do botão direito** — Ganhou uma fileira de reações rápidas.
- **Mensagens chegando** — Agora elas entram na tela com uma animação curta, seguindo a velocidade de Configurações → Interface.
- **Data completa** — Passe o mouse no horário de uma mensagem para ver o dia da semana e a data inteira.
- **O que chegou com o app fechado** — Ao abrir o Telinha, os contadores mostram o que você perdeu enquanto ele estava fechado, e as conversas abrem na hora.
- **Divisor de mensagens novas** — Uma linha NOVAS marca onde você parou, e o chat abre nela quando há bastante coisa para ler.
- **Rascunhos salvos** — O que você estava escrevendo continua lá mesmo depois de fechar o app, com um lápis na lista para lembrar onde.
- **Mensagens antigas sem botão** — Elas carregam sozinhas enquanto você rola para cima, sem pular de lugar.
- **Aviso de mensagens novas** — Rolando o histórico, um aviso mostra quantas mensagens chegaram, e um clique leva até elas.
- **Comece a escrever de qualquer lugar** — Digitar com o chat aberto já vai para a caixa de mensagem.
- **Navegar pelo teclado** — Alt+↑/↓ troca de canal ou conversa, Alt+Shift+↑/↓ pula para a próxima não lida, e Esc volta ao fim do chat.
- **Carregamento mais bonito** — Conversas que ainda não abriram mostram o formato das mensagens enquanto chegam, em vez de três pontinhos.
### Correções
- **Responder pelo botão direito** — A opção Responder do menu de uma mensagem não fazia nada. Agora funciona, assim como as outras opções do menu.
- **Mensagens perdidas depois de cair a internet** — Quando a conexão caía ou o computador voltava da suspensão, as mensagens enviadas nesse meio-tempo só apareciam depois de reabrir o app. Agora elas chegam assim que a conexão volta, e um aviso mostra quando você está sem conexão.
- **Tentar de novo** — Uma mensagem que não saiu agora pode ser reenviada com um clique, em vez de precisar ser escrita outra vez, e o erro de rede ficou legível.

## 0.9.8 · 24/10/2026
> Apontador laser com precisão e estilos idênticos para todos, rastro fiel na tela de quem transmite e ajuste do tamanho máximo da trilha.
### Melhorias
- **Precisão e estilos do laser para quem assiste e quem transmite** — Os pontos do movimento do laser agora são transmitidos em sub-trajetórias completas e em tempo real, fazendo com que os estilos Neon, Tracejado e Cometa apareçam com a mesma fidelidade e nitidez para quem aponta, para quem assiste e no monitor de quem transmite.
- **Tamanho máximo do rastro do laser** — O rastro no monitor compartilhado agora acompanha o comprimento real do movimento com um limite máximo configurável em Configurações → Transmissão (Curto, Médio ou Longo) para destacar sem poluir a tela.

## 0.9.7 · 24/10/2026
> Múltiplos lasers e pings simultâneos, foto de perfil e nome direto na tela de quem transmite e personalização completa de estilo, cor, tamanho e duração.
### Novidades
- **Múltiplos lasers e pings ao mesmo tempo** — Várias pessoas podem apontar com o laser e dar ping simultaneamente na mesma transmissão, tanto no palco quanto no monitor de quem está transmitindo.
- **Foto de perfil e nome na tela** — Quem está transmitindo agora vê a foto de perfil circular e o nome de quem deu ping ou está apontando com o laser diretamente sobre o próprio monitor.
- **Personalização de laser e ping** — Em Configurações → Transmissão, escolha sua cor (automática ou personalizada), o estilo do ping (Sonar, Alvo, Pulso ou Estrela), o estilo do laser (Cometa, Neon, Tracejado ou Ponto), o tamanho, a duração e se quer ouvir o som do ping ou mostrar nomes e fotos.

## 0.9.6 · 18/10/2026
> Compartilhar a tela volta a funcionar no Windows 10.
### Correções
- **Transmissão no Windows 10** — Ao começar a compartilhar a tela no Windows 10, o Telinha mostrava "falha ao iniciar captura do monitor" e não transmitia. Agora a transmissão funciona normalmente; nessas versões do Windows o sistema mostra uma borda amarela em volta da tela compartilhada.

## 0.9.5 · 17/10/2026
> Zoom local suave com o scroll nas transmissões, cursor visível, apontador laser ao vivo e pings no palco e na tela.
### Novidades
- **Zoom nas transmissões com o scroll** — Role a roda do mouse sobre qualquer transmissão para dar zoom suave até 8× exatamente na direção onde o cursor está (e arraste para navegar pela imagem ampliada).
- **Cursor visível nas transmissões** — Ao compartilhar sua tela, quem está assistindo agora vê o cursor do seu mouse em tempo real, facilitando mostrar detalhes, código e menus.
- **Apontador laser ao vivo** — Segure e arraste sobre a transmissão (ou ative o botão de laser no canto superior direito do vídeo) para apontar com um rastro luminoso na sua cor. Todos no palco e quem está transmitindo veem exatamente onde você está apontando.
- **Ping na transmissão e na tela** — Clique uma vez em qualquer ponto da transmissão para criar um alerta visual e sonoro que destaca aquele lugar para todo mundo no palco e desenha um ping diretamente no monitor de quem está transmitindo (com no máximo 1 ping ativo por vez para não poluir a tela).
- **Controle nas configurações** — Em Configurações → Transmissão, você pode escolher se quer ver lasers e pings no palco e se quer que eles apareçam na sua tela enquanto transmite.

## 0.9.3 · 05/10/2026
> O Telinha foi reconstruído por dentro: o mesmo visual de sempre, agora numa base que também vai levar o app para o celular.
### Novidades
- **Telinha novo por dentro** — O app foi refeito sobre uma base nova, a mesma do Telinha para celular que está a caminho. A aparência, os temas, as artes de perfil e as animações continuam iguais, e sua conta, suas configurações e seu fundo vieram junto sozinhos.
### Melhorias
- **GIFs em pausa** — Com o Telinha atrás de outra janela, os GIFs do chat, as fotos de perfil e banners animados, o fundo animado e o visualizador de imagens param no quadro em que estão e voltam a se mexer quando você volta, como as artes de perfil. Assim o app não gasta nada desenhando o que você não está olhando.

## 0.9.2.1 · 04/10/2026
> O Telinha ficou bem mais leve: muito menos memória, placa de vídeo e processador, com o mesmo visual e as mesmas animações.
### Melhorias
- **Memória** — GIFs e imagens não são mais abertos inteiros em tamanho original: cada quadro é lido e reduzido na hora, só os GIFs perto do que está na tela ficam carregados, e as prévias do seletor de GIFs, os banners e a foto de fundo deixam de ocupar memória quando não estão à vista. Fotos de perfil, banners e ícones são abertos fora da tela principal, sem travadinhas.
- **Placa de vídeo** — A tela parada não é mais redesenhada à toa: mexer o mouse sobre o app não redesenha mais tudo 240 vezes por segundo, e as artes de perfil são desenhadas em bem menos etapas, com o mesmo resultado.
- **Processador** — As artes de perfil reaproveitam as formas que não mudam, as mensagens do chat não são recalculadas a cada quadro, e o app só acorda quando algo na tela mudou de verdade, em vez de checar tudo quatro vezes por segundo.
- **Artes de perfil em pausa** — Com o Telinha atrás de outra janela, as artes de perfil param onde estão e voltam a se mexer de onde pararam quando você volta para ele, então o app não gasta nada animando o que você não está olhando.
- **Chat longo leve** — O chat só monta as mensagens que estão na tela e perto dela, então conversas com muito histórico carregado não deixam o app mais pesado.
- **Rede** — As chamadas ao servidor reaproveitam a mesma conexão em vez de abrir uma nova a cada pedido, e os vídeos do chat param de gastar processador quando estão pausados.
### Correções
- **Grupo ou amizade de volta** — Sair de um grupo (ou desfazer uma amizade) e voltar na mesma sessão fazia as mensagens e avisos ao vivo daquela conversa deixarem de chegar.
- **Aviso de foto quebrada** — Uma foto de perfil que não abria mostrava um aviso de erro a cada 15 segundos; agora aparece uma vez só.
- **"Hoje" depois da meia-noite** — Com o app aberto na virada do dia, as mensagens continuavam marcadas como "Hoje".
- **Selecionar mensagens antigas** — Em conversas com mais de 400 mensagens carregadas, não dava para selecionar o texto das mais antigas.

## 0.9.2 · 04/10/2026
> O Telinha volta a pesar quase nada na placa de vídeo, mesmo com as artes novas e o vidro fosco.
### Correções
- **Uso de GPU** — O Telinha estava usando muito mais a placa de vídeo do que antes: cerca de 9% parado e de 20% a 40% com as Configurações, o Perfil ou a janela de compartilhar abertos. Cada forma das artes de perfil (que ficaram bem mais detalhadas) fazia a placa limpar e copiar uma imagem do tamanho da janela inteira, dezenas de vezes por quadro; agora só a área que a forma ocupa é tocada. O vidro fosco das janelas ficou umas dez vezes mais leve, desfocando uma cópia menor da tela em vez de ler dezenas de pontos por pixel, com o mesmo visual. E a luz ambiente não pede mais quadros só para ela: ela se move junto com o que já está se mexendo na tela.

## 0.9.1 · 04/10/2026
> Todos os temas de perfil redesenhados, configurações de vidro, novos efeitos e estilos salvos para o fundo, estilos de chat, fonte e atalhos do seu jeito.
### Novidades
- **Estilo do chat** — Em Configurações → Interface, escolha como as mensagens aparecem: Agrupado (foto e nome em cima, como no Discord), Compacto (hora, nome e mensagem numa linha só) ou Balões (as suas à direita na cor de destaque, as dos outros à esquerda, como num celular).
- **Fonte do app** — Em Configurações → Interface dá para trocar a fonte de todos os textos do Telinha por uma das fontes que vêm com o Windows, como Segoe UI Variable, Bahnschrift, Verdana, Georgia ou Comic Sans.
- **Tema automático** — Em Configurações → Tema, o modo Automático segue o Windows: quando o Windows passa para claro ou escuro, o Telinha troca junto, com a animação do círculo.
- **Atalhos editáveis** — Em Configurações → Atalhos, clique num atalho com lápis e aperte as teclas novas (Esc cancela). Se as teclas já eram de outro atalho, ele fica sem atalho e um aviso conta qual era. Cada atalho volta ao padrão sozinho, e "Restaurar atalhos padrão" volta todos. As dicas dos botões mostram os atalhos que você escolheu.
- **Botão do meio do mouse** — Apertar a rodinha numa lista ou no chat solta uma âncora e a tela rola sozinha para onde o mouse for, mais rápido quanto mais longe, como no navegador. Qualquer clique para; segurar a rodinha e soltar longe da âncora também.
- **Barra de rolagem no chat** — O chat ganhou uma barra de rolagem à direita: arraste para ir longe e clique acima ou abaixo dela para andar uma tela.
- **Emojis em qualquer texto** — Nome de exibição, bio, nome do grupo, nome de tema e nome de cargo ganharam o botão de emojis, e digitar :nome: (como :joy: ou :fogo:) vira o emoji em qualquer um deles, não só no chat.
- **Novos efeitos no fundo** — Além de pixel, pontilhado, granulado, vinheta e duotone, a imagem de fundo ganhou nove efeitos novos que se combinam como você quiser: Retícula (os pontinhos de impressão dos quadrinhos), Contorno (linhas de tinta nas bordas, como um desenho), Posterizar (poucas cores, chapadas), Brilho estourado (as partes claras brilham além das bordas), Linhas de TV, Cores separadas (o vermelho e o azul se afastam, como numa lente barata), Glitch (faixas deslizadas e com as cores trocadas), Matiz (gira todas as cores) e Negativo.
- **Esmaecer em qualquer ângulo** — "Dissolver numa cor" agora vai em qualquer direção, de 0° a 360°, com um controle de ângulo em vez das quatro bordas.
- **Quanto o fundo mexe** — Com "Mover com o mouse" ligado, um controle novo escolhe quanto a imagem desliza.
- **Seus estilos de fundo** — Em Configurações → Fundo, "Salvar como estilo" guarda todos os ajustes de agora (efeitos, cores, desfoque, intensidade, esmaecer, vinheta e movimento) com um nome, neste computador. Os estilos salvos aparecem ao lado do Original para trocar com um clique, valem para qualquer imagem (o enquadramento de cada uma continua o dela) e saem pelo x. Salvar com o mesmo nome atualiza o estilo. Os estilos prontos de antes saíram: fica só o Original, a imagem sem nenhum efeito.
- **Animações discretas** — Para quem acha as animações chamativas demais sem querer desligar tudo: em Configurações → Interface, "Animações discretas" tira os pulos, as piscadas e os brilhos fortes, e as artes de perfil se movem mais devagar.
- **Perfil completo** — No cartão de perfil de alguém, clicar na foto abre o perfil inteiro, como no Discord: banner grande, foto com a borda, nome na fonte e cor da pessoa, cargos, a bio, desde quando vocês são amigos e os grupos em comum (um clique abre o grupo). Dá para mandar mensagem, assistir se a pessoa estiver ao vivo, aceitar ou pedir amizade dali mesmo. O tema de perfil da pessoa vale nele também.
### Melhorias
- **Configurações de vidro** — As Configurações, o Perfil, as Configurações do grupo e a janela de compartilhar tela agora são de vidro fosco de verdade: o app continua aparecendo por trás, desfocado, e o resto da janela fica levemente escurecido e embaçado em vez de quase preto.
- **Convite novo** — Convidar virou uma janela própria, como no Discord: a foto e o nome do grupo em cima, o código grande com um botão Copiar que vira "Copiado!", quanto tempo ele ainda vale e quantos usos tem, e o máximo de usos com - e +. Um código novo já é copiado sozinho, e mudar o limite depois avisa para gerar outro.
- **Temas de perfil redesenhados** — Todos os 17 temas foram refeitos do zero, com a placa, a borda do avatar e o cartão combinando e cheios de detalhe e luz: Galáxia (planeta com anéis e lua em órbita sobre uma galáxia em espiral), Aurora (cortinas de luz sobre montanhas nevadas), Pôr do sol (sol se pondo atrás de colinas, com pássaros voltando), Brasas (fogueira viva com faíscas), Sakura (galho em flor diante da lua, com pagode e pétalas ao vento), Vagalumes (pote de vagalumes num campo à noite), Corações (coração que bate, atravessado pela flecha do cupido), Neve (cabana com a janela acesa entre pinheiros), Tempestade (farol no mar com raios que iluminam o céu), Arcade (invasor de pixel que leva tiro e conta pontos), Arco-íris (arco-íris brilhante sobre nuvens, com uma estrela que passa), Eclipse (coroa solar com proeminências e o anel de diamante), Gatinho (gatinho preto que pisca e mexe o rabo, com orelhas e patinhas na borda) e Hacker (cadeado no meio de chuva de código e de um anel de mira).
- **Tema Oceano completo** — A placa ganhou luz ondulando sob a superfície, uma água-viva, um cardume de peixinhos entre as ondas, brilhos nas cristas e algas balançando. A borda tem espuma, brilhos na água e um peixe que dá a volta no avatar, passando por trás e pela frente. O cartão ganhou raios de luz, peixes ao longe e algas nos cantos.
- **Coroa do tema Ouro** — A coroa foi redesenhada com cinco pontas, pérolas, uma faixa com pedras e brilho, e os feixes de luz agora saem dela girando devagar, com um brilho que corre em volta. A coroa da borda também solta feixes.
- **Tema Neon completo** — A placa ganhou montanhas de neon dos dois lados do sol, estrelas, uma palmeira contra o céu e o piscar de letreiro de verdade. A borda virou dois tubos de neon com halo, com uma faísca correndo em volta e soltando fagulhas, e o cartão ganhou sol no horizonte, estrelas e a borda de neon.
- **Dropdowns animados** — Opções com três ou mais escolhas (cantos, densidade, animações, fonte, estilo do chat, nitidez, quadros por segundo e áudio) viraram listas que abrem com animação, mais compactas e iguais em todo o app.
- **Luz ambiente** — A luz ambiente agora vale para o app todo: luzes suaves na cor de destaque e em dois tons vizinhos passeiam devagar atrás do vidro e ficam mais fortes quando tem alguém ao vivo. Em Configurações → Interface ela pode ser Suave, Média, Forte ou desligada.
- **Botões com hover animado** — Os botões acendem e apagam suavemente com o mouse em vez de trocar de cor de uma vez, os principais sobem um pouco e brilham mais, com um reflexo que passa por eles ao chegar o mouse.
- **Rolagem suave** — A roda do mouse não teleporta mais a tela: cada passo desliza em alguns quadros e desacelera no fim, como no Spotifast. Vale para o chat, as listas, as configurações e a aba de emojis. No touchpad a rolagem continua imediata, sem atraso.
- **Vidro até 30%** — O controle de opacidade do vidro vai até 30%, não só até 50%.
- **Compartilhar tela na hora** — A janela de compartilhar mostra as telas assim que abre: a lista de apps com som não segura mais as telas (ela levava segundos para ler todos os processos), e as telas e prévias da última vez aparecem na hora enquanto são atualizadas.
### Correções
- **Selecionar o que você está escrevendo** — Em qualquer caixa de texto dá para selecionar com o mouse enquanto escreve: arrastar seleciona, dois cliques pegam uma palavra, três pegam tudo e Shift+clique estende a seleção. Clicar no meio do texto põe o cursor ali.
- **GIFs do Klipy no perfil** — A foto e o banner de perfil aceitam GIFs do Klipy, além do Tenor: o botão "Buscar no Klipy" abre a busca de GIFs, e links de imagem do Klipy também funcionam.
- **Texto do canal saindo da tela** — Nas configurações de um canal, o texto ao lado dos botões não quebrava a linha e saía da janela.
- **Estilo do fundo marcado** — O estilo escolhido em Configurações → Fundo deixava de aparecer selecionado depois de mexer em outro ajuste. Agora ele continua marcado, e um "· ajustado" avisa quando você mudou algo dele.
- **Cantos do convite** — A luz no topo da janela de convite vazava para fora dos cantos arredondados, e a coluna da esquerda das Configurações, do Perfil e das Configurações do grupo também passava um pouco dos cantos.
- **Configurações só do app** — A aba Perfil saiu das Configurações, que são para ajustar o app. O perfil continua no seu cartão (canto de baixo à esquerda), em Minha conta → Editar perfil e no Ctrl+P.
- **Colunas com o mesmo tom** — A coluna da esquerda (canais, conversas e amigos) ficava mais escura que a de Pessoas, à direita, porque tinha duas camadas de vidro: a da barra de grupos passava por baixo dela. Agora cada coluna é uma camada só e as duas têm o mesmo tom, com o canto arredondado no topo como antes.
- **Barra do topo fecha janelas** — Com Configurações, Perfil, Configurações do grupo, o editor de canal ou a janela de transmitir abertos, clicar na barra do topo (escurecida junto) agora fecha a janela, como clicar em qualquer outro lugar fora dela. A janela do app continua podendo ser arrastada por ali, e os botões de minimizar, maximizar e fechar seguem funcionando.
- **Tela de carregamento com o seu fundo** — A tela de carregamento era desenhada por cima do app, com uma cor sólida que escondia o fundo. Agora ela vem antes do app: é vidro sobre a sua foto, GIF ou gradiente, como os painéis, e se dissolve no app quando ele fica pronto.

## 0.9.0 · 03/10/2026
> Imagens no chat, menções, respostas e notificações do Windows, links de verdade, e o seu fundo com foto, GIF, gradiente e efeitos.
### Novidades
- **Menções** — Digite @ e o nome de alguém para mencionar: aparece a lista de quem está no grupo (ou na conversa), e Tab ou Enter escolhe. A menção vira um destaque clicável que abre o perfil da pessoa e continua certa mesmo se ela trocar de nome. Quem é mencionado é avisado mesmo com a conversa fechada e vê a mensagem destacada em dourado, como no Discord. Os grupos mostram na barra lateral quantas menções esperam por você.
- **Responder mensagens** — Passe o mouse numa mensagem e clique em Responder (ou use o botão direito). A resposta mostra em cima quem e o que foi respondido, e um clique ali leva até a mensagem original, carregando as mais antigas se precisar. Por padrão quem escreveu é mencionado; o botão "@ ATIVADO" na barra de resposta desliga isso. Esc cancela.
- **Imagens no chat** — Mande fotos e prints pelo + ao lado da mensagem, colando (Ctrl+V) ou arrastando para o chat, até 4 de uma vez, com ou sem texto. Antes de sair, o Telinha comprime cada imagem (até 1920 pixels, em geral algumas centenas de KB) e faz uma versão pequena para o chat; a original abre no visualizador, que também baixa. Fotos de celular aparecem na posição certa, PNGs mantêm a transparência e GIFs animados vão como estão (até 4 MB). As imagens só são baixadas quando aparecem na tela e ficam guardadas no computador, sem baixar de novo. As 50 mais recentes de cada grupo (10 em cada conversa privada) aparecem sozinhas; as mais antigas continuam guardadas e carregam com um clique. As imagens de todo mundo juntas ocupam no máximo 3 GB: passando disso, as mais antigas são apagadas e a mensagem fica, avisando que a imagem foi apagada. Em Minha conta dá para ver quanto as imagens ocupam.
- **Notificações do Windows** — Com o Telinha em segundo plano, mensagens novas aparecem num aviso do Windows com a foto de quem escreveu, o grupo e o canal. Clicar no aviso abre a conversa. Quando você lê a conversa, os avisos dela saem da central de notificações.
- **Barra de tarefas** — O botão do Telinha pisca em laranja quando chega mensagem com o app em segundo plano, e ganha um selo vermelho com o número de mensagens não lidas, como no Discord. A contagem também aparece no título da janela, como "(3) Telinha".
- **Página Notificações** — Em Configurações → Notificações dá para ligar e desligar os avisos do Windows, o piscar e o contador, escolher se grupos avisam todas as mensagens ou só menções e respostas, e mostrar um aviso de exemplo.
- **Prévias de links** — Links enviados no chat ganham uma prévia como no Discord: o site, o autor, o título, a descrição e a imagem. Links de imagem mostram a imagem, e vídeos do X e links de vídeo (mp4) tocam ali mesmo, com pausa, barra de progresso e mudo. Vídeos do YouTube mostram a miniatura e abrem no YouTube. Para mandar um link sem prévia, coloque entre < e >.
- **Links clicáveis** — Links nas mensagens ficam azuis e abrem no navegador com um clique.
- **Visualizador de imagens** — Clicar numa imagem de prévia ou num GIF do chat abre a imagem grande sobre o app escurecido, como no Discord, com botões para baixar, copiar o link, abrir no navegador e ir para a publicação. Esc ou um clique fora fecha.
- **Selecionar e copiar** — Arraste sobre o texto de uma mensagem para selecionar e copie com Ctrl+C. Dois cliques selecionam uma palavra e três, a mensagem inteira.
- **Menu do botão direito** — Clicar com o botão direito numa mensagem abre um menu com Abrir link, Copiar link, Copiar texto (ou a seleção), Editar e Excluir mensagem.
- **Gradientes nos temas** — Todo tema pode ter um gradiente atrás do vidro. Em Configurações → Fundo, ligue o Gradiente e escolha as duas cores, o ângulo, onde ele começa e termina e a intensidade. Claro e Escuro têm cores próprias, e no OLED elas ficam mais escuras. Ametista, Oceano, Aurora e Crepúsculo já vêm com um. O gradiente vai junto quando você salva, exporta ou sincroniza o tema com a conta.
- **Foto ou GIF de fundo** — Em Configurações → Fundo, escolha uma foto ou um GIF do computador para ficar atrás do app. GIFs ficam animados. A imagem continua sob o vidro: o modo (Claro, Escuro, OLED), as cores do tema e a opacidade do vidro valem por cima dela, então o app segue transparente. Dá para ajustar a intensidade, o desfoque, o zoom e o enquadramento, e ela entra com um fade.
- **Efeitos no fundo** — Em Configurações → Fundo, a imagem ganha estilos prontos (Sonho, Pixel art, Retrô e Cinema) e ajustes próprios: pixels maiores, pontilhado como em pixel art, granulado de filme, vinheta, saturação e brilho. Ela também pode se dissolver numa cor a partir de uma borda da janela (a cor da própria imagem, a do tema ou qualquer outra), e com "Mover com o mouse" desliza de leve no sentido contrário ao mouse, como se estivesse lá no fundo. Trocar de imagem mantém o estilo escolhido. No topo da página, uma prévia mostra o fundo numa miniatura do app, com o vidro e os efeitos, e muda enquanto você arrasta os ajustes; segurar "Segure para ver no app" esconde as configurações para ver o resultado de verdade.
- **Tema e Fundo separados** — A antiga página Aparência virou duas: Tema (modo, temas, cor de destaque e sincronização) e Fundo (imagem, gradiente e vidro).
### Correções
- **Emojis sem travar** — Rolar rápido pela aba de emojis não engasga mais. Cada emoji colorido levava alguns milissegundos para ser desenhado na primeira vez que aparecia, e uma rolagem rápida mostrava dezenas de uma vez. Agora o Telinha desenha todos eles em segundo plano logo depois de abrir, e a grade ficou mais leve.
- **Barra do topo** — A barra com o nome do app agora se emenda na barra lateral dos grupos, sem a linha que separava as duas. As linhas finas que apareciam em volta da janela também sumiram: em cima, na cor de destaque do Windows, e nos lados e embaixo, o vidro do fundo aparecendo por um pixel mesmo com o vidro desligado. Agora o app vai até a borda da janela, que continua redimensionável pelas beiradas. E ao abrir as Configurações, o Perfil, as Configurações do grupo, o editor de canal ou a janela de transmitir, a barra escurece junto com o resto, mas continua dando para arrastar a janela e usar os botões dela.

## 0.8.0 · 02/10/2026
> O Telinha agora se mexe: tema, grupos, chat, palco e menus com animações novas.
### Novidades
- **Troca de tema animada** — Ao escolher Claro, Escuro ou OLED, um tema, uma cor de destaque ou importar um tema, as cores novas se abrem num círculo que nasce de onde você clicou e cresce até tomar a janela inteira. O app continua funcionando normalmente durante a animação.
- **Troca de página** — Ir dos Amigos para um grupo, de um grupo para outro ou abrir uma conversa agora é uma transição de verdade: a página antiga recua, desfoca e some, enquanto a nova sobe pelo lado da barra lateral de onde veio, em ondas (os canais primeiro, depois o conteúdo, depois o painel da direita). Entre conversas privadas, a lista da esquerda fica parada e só a conversa troca.
- **Chat e palco deslizando** — Num grupo, trocar entre um canal de texto e um canal de transmissão faz o conteúdo antigo recuar, desfocar e sair de lado enquanto o novo entra pelo outro.
- **Tela fixada com zoom** — Ao fixar uma transmissão no palco, ela cresce do lugar dela na grade até ocupar o palco inteiro, brilhando, enquanto as outras são jogadas para fora. Ao desafixar, ela volta encolhendo para o lugar dela e as outras voltam.
### Melhorias
- **Pílula da barra lateral** — A marquinha branca do grupo aberto agora vai como uma mola até o próximo grupo, esticando no caminho e balançando ao chegar, e o ícone escolhido dá um pulinho.
- **Menus das configurações** — O destaque da página escolhida vai como uma mola até ela nas Configurações, no Perfil e nas Configurações do grupo.
- **Abas dos Amigos** — Trocar entre Online, Todos, Pendentes e Adicionar amigo faz o destaque da aba ir como uma mola até ela, e a lista sai de lado enquanto a nova entra pelo lado da aba escolhida.
- **Animações desligadas** — Todas as animações novas seguem Configurações → Interface → Animações. Desligadas, tudo troca na hora, como antes.

## 0.7.4 · 01/10/2026
> GIFs favoritos, como no Discord, e emojis desenhados direito.
### Novidades
- **GIFs favoritos** — Passe o mouse num GIF, no seletor ou numa mensagem do chat, e clique na estrela para guardá-lo. Os favoritos ficam numa aba própria do seletor de GIFs, do mais novo para o mais antigo, e o seletor já abre nela. Clique na estrela de novo para tirar.
### Correções
- **Emojis embaralhados** — Vários emojis apareciam com pedaços sobrepostos ou retângulos estranhos no seletor, no chat e na caixa de mensagem (mãos, selfie, braço mecânico, pessoas e muitos outros). Agora todos são desenhados como no resto do Windows 11, com as cores e degradês certos.
- **Tela destacada** — Depois de arrastar ou redimensionar a tela destacada, a barra do topo e os botões sumiam e só voltavam com um clique no vídeo. Agora eles aparecem sempre que o mouse está em cima da janela. Clicar duas vezes na barra do topo volta a tela para o app, em vez de esticar a janelinha para a tela inteira, e arrastar ela até o topo do monitor também não a maximiza mais.

## 0.7.3 · 30/09/2026
> Numa conversa privada, a tela pode ocupar o lugar do chat.
### Novidades
- **Tela sobre o chat** — Numa conversa privada com alguém ao vivo, o botão de chat nos controles da transmissão faz a tela crescer por cima do chat e escondê-lo, sem sair da janela como na tela cheia. A escolha é só de quem está assistindo e continua valendo nas próximas transmissões. Mensagens que chegarem nesse meio-tempo avisam e ficam contadas no botão Mostrar chat, no topo da conversa.

## 0.7.2 · 30/09/2026
> Muito mais leve parado na tela, e GIFs na velocidade certa.
### Novidades
- **Bordas e placas só no hover** — Uma opção nova em Configurações → Interface deixa as bordas de avatar e as placas de nome paradas nas listas e no chat, animando só com o mouse em cima, como no Discord. Deixa o Telinha ainda mais leve. Cartões de perfil continuam sempre animados.
### Melhorias
- **Mais leve** — O Telinha só redesenha a janela quando algo muda. Antes ele redesenhava a tela inteira sem parar, na taxa do monitor (até 240 vezes por segundo), mesmo parado; agora cada GIF pede só os quadros dele, bordas e placas animadas ficam em 30 quadros por segundo, e nada é desenhado quando nada se mexe. Animações fora da tela (numa conversa rolada para cima, por exemplo) também param de gastar.
### Correções
- **GIFs acelerando** — Quanto mais tempo um GIF ficava tocando, mais rápido ele ficava. Agora cada GIF segue o relógio e toca sempre na velocidade dele, inclusive depois de minimizar o app. GIFs feitos para tocar devagar (quadros de 10 ms ou menos) tocam como no navegador, em vez de disparar.

## 0.7.1 · 29/09/2026
> Corrige o fechamento do app na página de temas de perfil.
### Correções
- **Temas de perfil** — Abrir a página Tema do perfil com a janela maximizada fechava o Telinha na hora. Agora ela abre normalmente, e as miniaturas dos temas mostram o banner inteiro em qualquer tamanho de janela.

## 0.7.0 · 29/09/2026
> Temas de perfil, e placas de nome e bordas totalmente redesenhadas.
### Novidades
- **Temas de perfil** — Uma página nova em Editar perfil pinta o seu cartão inteiro: cores, uma animação suave por trás do conteúdo e uma cena no banner. São 17 temas, e escolher um já coloca a placa de nome e a borda que combinam.
- **Placas de nome redesenhadas** — Cada placa virou uma cena desenhada de verdade: planeta com anéis, aurora sobre as montanhas, pôr do sol no mar, fogueira, sol neon, coroa dourada e mais. Chegam três novas: Eclipse, Gatinho e Hacker.
- **Bordas novas e redesenhadas** — As bordas do avatar foram refeitas do zero e ganharam nove estilos novos, como Galáxia com planetinha, Ouro com coroa e louros, Gatinho com orelhas e bigodes, e Neve com neve acumulada no topo.
### Melhorias
- A prévia do cartão no editor de perfil rola quando a janela é baixa, em vez de ficar por baixo dos botões.

## 0.6.6 · 29/09/2026
> Caps Lock volta a funcionar ao digitar.
### Correções
- **Caps Lock** — Com o Caps Lock ligado, as letras agora saem maiúsculas em todas as caixas de texto (e Shift + Caps Lock dá minúsculas, como no resto do Windows).
- **Tela destacada** — Destacar uma transmissão (picture-in-picture) fechava o Telinha na hora. Agora a janelinha abre normalmente, tanto para a sua tela quanto para a de outras pessoas.

## 0.6.5 · 29/09/2026
> Placas de nome animadas, configurações maiores e temas novos.
### Novidades
- **Placas de nome** — Um fundo animado atrás do seu nome na lista de pessoas, nas conversas e no seu cartão, como no Discord. São 14 estilos, de Galáxia a Tempestade, em Editar perfil → Placa de nome.
- **Temas novos** — Meia-noite, Ametista, Oceano, Aurora, Musgo, Brasa e Crepúsculo chegam junto do Grafite. Escolher um tema já ativa a cor de destaque que combina com ele.
### Melhorias
- **Configurações maiores** — A janela ocupa bem mais da tela e as páginas ficam separadas por categoria, com a sua conta no topo.
- **Editar perfil em páginas** — Identidade, foto e borda, banner e senha ficam cada um na sua página, com a prévia do cartão sempre ao lado.
- **Configurações do grupo** — Mesmo visual das outras configurações, com mais espaço para os cargos.
- Os modos Claro, Escuro e OLED e os temas mostram uma miniatura do app com as cores de verdade.
- A lista de canais vai até o fim da janela, passando por trás do seu cartão de perfil.

## 0.6.3 · 29/09/2026
> Canais e cargos nos grupos, tela destacada e muito menos dados gastos.
### Novidades
- **Vários canais de texto** — Cada grupo pode ter quantos canais de texto quiser (até 20), cada um com o seu chat. Dono e admins criam no + ao lado de "Canais de texto" e renomeiam na engrenagem do canal.
- **Vários canais de transmissão** — Além do palco, crie outras salas de transmissão (até 10) e renomeie como quiser. Cada uma tem o seu palco, e a lista mostra quem está ao vivo em cada sala.
- **Cargos** — Além de Admin, que continua sendo o cargo base, crie cargos com nome e cor em Configurações do grupo → Cargos. Para dar um cargo, clique com o botão direito na pessoa em Pessoas.
- **Quem pode falar** — Na engrenagem de um canal, escolha se todos podem falar ou só alguns cargos: num canal de texto, quem manda mensagens; numa sala de transmissão, quem compartilha a tela. Todo mundo continua lendo e assistindo; dono e admins sempre podem falar.
- **Tela destacada (picture-in-picture)** — Pelo botão ao lado do volume, a transmissão abre numa janelinha que fica por cima de tudo, mesmo com o Telinha minimizado. O mesmo botão traz a tela de volta para o app.
- **Som de mensagem** — Toca quando chega mensagem num grupo ou conversa que não está aberta. Em Configurações → Sons ele tem volume próprio, separado dos outros efeitos, e dá para desligar.
### Correções
- Ir para outra conversa ou grupo parava a transmissão que você estava assistindo. Agora ela continua: o som segue, e seu cartão de perfil mostra o que você está assistindo, com atalhos para voltar, destacar ou parar.
### Melhorias
- **Vídeo pausa quando ninguém está vendo** — Se você abre o chat, fixa outra tela ou minimiza o Telinha, o vídeo da transmissão pausa depois de alguns segundos e o som continua. Volta sozinho quando o palco aparece de novo.
- **Transmissões mais econômicas** — Telas paradas ou com pouco movimento (área de trabalho, sites, documentos) usam muito menos dados, sem perder qualidade quando há movimento.
- Menos botões repetidos no topo das salas e no seu cartão de perfil.

## 0.6.2 · 29/09/2026
> O Telinha agora se ajusta a telas menores.
### Correções
- Em janelas pequenas ou resoluções mais baixas, botões do topo (Convidar, Compartilhar tela, Adicionar amigo) eram cortados. Agora eles viram só ícones e as etiquetas extras somem antes de faltar espaço.
- A lateral direita (pessoas, perfil do amigo, Ativo agora) vira uma barra fina, ou some, quando não cabe.
- Textos saíam das bordas na aba Adicionar amigo; o campo e o botão agora se reorganizam.
- A janela abre num tamanho que cabe na sua tela, sem esconder a parte de baixo.

## 0.6.1 · 29/09/2026
> Perfil no rodapé no estilo do Discord e chats mais leves.
### Melhorias
- **Seu perfil embaixo** — O cartão com sua foto, nome e botões fica no rodapé, cobrindo a barra de grupos e a lista, como no Discord. Quando você transmite, ele mostra onde está a sua tela.
- A lista de amigos, conversas e canais fica sempre aberta (dá para ajustar a largura arrastando a borda).
- Cada chat guarda as últimas 1000 mensagens: depois disso, as mais antigas se apagam sozinhas. Embaixo da barra de mensagem aparece quantas já foram enviadas, com um aviso quando estiver perto do limite.

## 0.6.0 · 29/09/2026
> Chat com emojis e GIFs, igual ao Discord.
### Novidades
- **Chat nos grupos** — Cada grupo tem um canal #chat ao lado do palco. Mensagens aparecem na hora para todo mundo.
- **Chat nas conversas privadas** — Converse com seu amigo; quando alguém transmite, a tela aparece em cima e o chat continua embaixo.
- **Emojis** — Seletor com busca em português, categorias e usados recentemente. Digite :nome (como :joy:) para completar.
- **GIFs do Klipy** — Busque e envie GIFs animados direto do chat.
- **Reações** — Reaja a qualquer mensagem com um emoji e veja quem reagiu.
- **Editar e apagar** — Edite suas mensagens (ou aperte ↑ no chat vazio) e apague as suas. Donos e admins podem apagar mensagens no grupo.
- **Digitando…** — Veja quem está escrevendo.
### Melhorias
- Mensagens não lidas aparecem na barra de grupos, na lista de conversas e como aviso.
- Mensagens só com emojis ficam grandes.

## 0.5.0 · 29/09/2026
> Amigos e conversas privadas, num visual inspirado no Discord.
### Novidades
- **Amigos** — Adicione pessoas pelo @ delas na aba Adicionar amigo, ou pelo cartão de perfil de alguém do grupo. Pedidos recebidos e enviados ficam em Pendentes.
- **Conversas privadas** — Cada amigo tem uma conversa só de vocês dois. A tela que você compartilha nela só esse amigo pode assistir.
- **Início** — O botão do Telinha no topo da barra de grupos abre seus amigos e conversas. Na conversa, a lateral mostra o perfil completo do amigo, com os grupos em comum.
- **Ativo agora** — Veja quais amigos estão transmitindo e comece a assistir com um clique.
### Melhorias
- Grupos agora ficam numa barra de ícones à esquerda, e o "+" cria um grupo ou entra com um código de convite.
- Cores em camadas, cabeçalhos e painel do usuário no estilo do Discord, com novos ícones.
- Ao transmitir, um aviso no canto mostra onde sua tela está sendo compartilhada.
- O app reabre no grupo ou conversa em que você estava.
- O dono do grupo aparece com uma coroa na lista de pessoas.
### Correções
- Entrar em um grupo ou conversa nova durante uma transmissão não derruba mais a transmissão em andamento.
- Excluir um grupo encerra na hora as transmissões que estavam acontecendo nele.

## 0.4.1 · 28/09/2026
> Som das transmissões sem estouros.
### Correções
- Ao assistir vídeos ou músicas, o som às vezes tinha estouros de ruído muito mais altos, de um lado só ou dos dois. O áudio agora usa o codificador Opus oficial.
- Se quem transmite ainda estiver numa versão antiga, os estouros mais fortes são silenciados para quem assiste.

## 0.4.0 · 27/09/2026
> Banners no perfil e correções importantes.
### Novidades
- **Banner de perfil** — Coloque uma imagem ou GIF (do computador ou do Tenor) no topo do seu cartão, ou escolha uma cor. Sem banner, o cartão usa um fundo neutro em vez da cor do nome.
### Correções
- A letra "s" sumia do nome dos grupos ao renomear ou criar (virava espaço).
- O app fechava sozinho ao trocar a foto por alguns GIFs.
- O GIF volta a animar na prévia depois de arrastar o enquadramento.

## 0.3.0 · 27/09/2026
> Perfis do seu jeito: bordas animadas, GIFs, fontes e uma descrição sua.
### Novidades
- **Bordas animadas** — 12 bordas para o seu avatar, como Aurora, Neon, Fogo, Sakura e Arcade.
- **Avatar animado** — Use um GIF do computador ou cole um link do Tenor.
- **Fontes no nome** — Escolha entre 11 estilos de letra para o seu nome.
- **Sobre mim** — Escreva uma descrição de até 190 caracteres.
- **Cartão de perfil** — Clique em qualquer pessoa para ver foto, borda, nome e descrição.
- **Ícone do grupo** — Donos e admins podem colocar uma imagem no grupo.
- **Configurações do grupo** — Renomeie o grupo e, se for o dono, exclua-o.
- **Expulsar integrantes** — Clique direito em alguém da lista de pessoas.
### Melhorias
- Todas as cores agora são escolhidas pela roda de cores, sem digitar códigos.
- A barra do topo usa a mesma cor do resto do app.
- O tráfego mostrado é o do app inteiro, não da sua conta.
### Correções
- A borda da foto no editor de perfil não vaza mais sobre a imagem.
- Espaços funcionam no nome dos grupos.

## 0.2.2 · 27/09/2026
> Agora você vê o que mudou a cada atualização.
### Novidades
- **Tela de novidades** — Depois de cada atualização, o Telinha mostra o que há de novo. Dá para rever em Configurações → Conta.
### Correções
- Som duplicado ao assistir transmissões com áudio de todos os apps: jogos abertos pela Steam, abas de navegador e outros apps com processos aninhados eram capturados duas vezes.
- O áudio de apps do sistema (como o Explorador de Arquivos) não arrasta mais o som de outros apps nem do próprio Telinha para a transmissão.

## 0.2.1 · 26/09/2026
> Transmissões conectam bem mais rápido e o áudio ficou limpo.
### Melhorias
- **Conexão até 10 s mais rápida** — Começar a assistir e começar a transmitir não esperam mais servidores de rede lentos.
- **Imagem primeiro** — Ao assistir, o vídeo aparece sem esperar o áudio terminar de conectar.
- **Transmissão pronta mais cedo** — A captura de tela e o encoder se preparam enquanto a conexão é feita.
### Correções
- Estalos e ruídos altos no áudio das transmissões.
- Cortes no som quando o computador de quem transmite está ocupado.
- Distorção ao aumentar o volume de uma transmissão acima de 100%.

## 0.2.0 · 26/09/2026
> Um Telinha novinho: visual, configurações e atualização automática.
### Novidades
- **Visual novo** — Ícones nítidos, animações suaves, notificações e tela de carregamento.
- **Configurações completas** — Aparência, interface, transmissão, sons, atalhos e conta, tudo em um só lugar.
- **Seletor de cores** — Escolha qualquer cor para o destaque, o seu nome e os seus temas.
- **Tema Grafite** — Cinza e preto com destaque branco.
- **Prévia da própria tela** — Veja o que o grupo está vendo, sem atraso.
- **Atualização automática** — O Telinha se atualiza sozinho ao abrir.
### Melhorias
- Painéis laterais redimensionáveis dos dois lados.
- O aviso de "começou a assistir" só toca quando a imagem realmente aparece.
- Modo OLED com painéis mais escuros.
