//! The list of optimizations. Every item here passed the research in `docs/pesquisa-otimizacoes.md`: a source
//! that says it does something, a mechanism Windows documents (or that the Task Manager / Settings itself uses),
//! and a way back. What did not pass is in `excluded()` and on the "What we don't do" screen.

use crate::custom as c;
use crate::model::*;
use crate::reg::Hive::{Cu, Lm};
use std::borrow::Cow;

const fn rs(hive: crate::reg::Hive, path: &'static str, name: &'static str, want: Want, default: Want) -> RegSet {
    RegSet { hive, path, name, want, default }
}

fn t(v: [&'static str; 4]) -> Text {
    Text { name: Cow::Borrowed(v[0]), what: Cow::Borrowed(v[1]), why: Cow::Borrowed(v[2]), risk: Cow::Borrowed(v[3]) }
}

struct B(Item);

impl B {
    #[allow(clippy::too_many_arguments)]
    fn new(id: &'static str, category: Category, benefits: &'static [Benefit], risk: Risk, recommended: bool, admin: bool, restart: Restart, pt: [&'static str; 4], en: [&'static str; 4], kind: Kind) -> B {
        B(Item {
            id: Cow::Borrowed(id),
            category,
            benefits,
            risk,
            recommended,
            admin,
            restart,
            pt: t(pt),
            en: t(en),
            kind,
            applies: None,
            check: None,
            source: "",
            one_way: false,
            detail: None,
        })
    }
    fn applies(mut self, f: fn() -> Option<Txt>) -> B {
        self.0.applies = Some(f);
        self
    }
    fn check(mut self, f: CheckFn) -> B {
        self.0.check = Some(f);
        self
    }
    fn detail(mut self, f: fn() -> Option<Txt>) -> B {
        self.0.detail = Some(f);
        self
    }
    fn one_way(mut self) -> B {
        self.0.one_way = true;
        self
    }
    fn source(mut self, s: &'static str) -> B {
        self.0.source = s;
        self
    }
}

const fn custom(check: CheckFn, apply: ApplyFn, undo: Option<UndoFn>) -> Kind {
    Kind::Custom(Custom { check, apply, undo })
}

// ---------------------------------------------------------------- registry sets

const GAMEBAR: &str = "Software\\Microsoft\\GameBar";
const GAMEDVR: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR";
const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const CLOUD_POL: &str = "Software\\Policies\\Microsoft\\Windows\\CloudContent";

static GAME_MODE: [RegSet; 1] = [rs(Cu, GAMEBAR, "AutoGameModeEnabled", Want::DwordOrAbsent(1), Want::Absent)];
static BG_RECORDING: [RegSet; 1] = [rs(Cu, GAMEDVR, "HistoricalCaptureEnabled", Want::DwordOrAbsent(0), Want::Dword(1))];
static WIDGETS: [RegSet; 1] =
    [rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Dsh", "AllowNewsAndInterests", Want::Dword(0), Want::Absent)];
static RECALL: [RegSet; 2] = [
    rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI", "AllowRecallEnablement", Want::Dword(0), Want::Absent),
    rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI", "DisableAIDataAnalysis", Want::Dword(1), Want::Absent),
];
static REINSTALL: [RegSet; 3] = [
    rs(Cu, CDM, "SilentInstalledAppsEnabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "PreInstalledAppsEnabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "OemPreInstalledAppsEnabled", Want::Dword(0), Want::Dword(1)),
];
static TELEMETRY: [RegSet; 1] =
    [rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", "AllowTelemetry", Want::Dword(1), Want::Absent)];
static ADVERTISING: [RegSet; 1] =
    [rs(Cu, "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", Want::Dword(0), Want::Dword(1))];
static TAILORED: [RegSet; 1] = [rs(Cu, CLOUD_POL, "DisableTailoredExperiencesWithDiagnosticData", Want::Dword(1), Want::Absent)];
static THIRD_PARTY: [RegSet; 1] = [rs(Cu, CLOUD_POL, "DisableThirdPartySuggestions", Want::Dword(1), Want::Absent)];
static SETTINGS_SUGG: [RegSet; 3] = [
    rs(Cu, CDM, "SubscribedContent-338393Enabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "SubscribedContent-353694Enabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "SubscribedContent-353696Enabled", Want::Dword(0), Want::Dword(1)),
];
static TIPS: [RegSet; 2] = [
    rs(Cu, CDM, "SubscribedContent-338389Enabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "SoftLandingEnabled", Want::Dword(0), Want::Dword(1)),
];
static LOCK_TIPS: [RegSet; 2] = [
    rs(Cu, CDM, "RotatingLockScreenOverlayEnabled", Want::Dword(0), Want::Dword(1)),
    rs(Cu, CDM, "SubscribedContent-338387Enabled", Want::Dword(0), Want::Dword(1)),
];
static ACTIVITY: [RegSet; 2] = [
    rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "PublishUserActivities", Want::Dword(0), Want::Absent),
    rs(Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "UploadUserActivities", Want::Dword(0), Want::Absent),
];
static FEEDBACK: [RegSet; 2] = [
    rs(Cu, "Software\\Microsoft\\Siuf\\Rules", "NumberOfSIUFInPeriod", Want::Dword(0), Want::Absent),
    rs(Cu, "Software\\Microsoft\\Siuf\\Rules", "PeriodInNanoSeconds", Want::Absent, Want::Absent),
];
static START_RECS: [RegSet; 1] = [rs(
    Cu,
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
    "Start_IrisRecommendations",
    Want::Dword(0),
    Want::Absent,
)];
static BING_START: [RegSet; 1] =
    [rs(Cu, "Software\\Policies\\Microsoft\\Windows\\Explorer", "DisableSearchBoxSuggestions", Want::Dword(1), Want::Absent)];
static INKING: [RegSet; 3] = [
    rs(Lm, "SOFTWARE\\Policies\\Microsoft\\InputPersonalization", "AllowInputPersonalization", Want::Dword(0), Want::Absent),
    rs(Cu, "Software\\Microsoft\\InputPersonalization", "RestrictImplicitTextCollection", Want::Dword(1), Want::Dword(0)),
    rs(Cu, "Software\\Microsoft\\InputPersonalization", "RestrictImplicitInkCollection", Want::Dword(1), Want::Dword(0)),
];

// ---------------------------------------------------------------- apps

/// Store apps that can be removed. `default_on`: in the recommended list. Everything else installed is never
/// offered (see `NEVER_REMOVE` in pkg.rs).
pub static APPS: &[AppSpec] = &[
    AppSpec { package: "Clipchamp.Clipchamp", store_id: "9P1J8S7CCWWT", pt: "Clipchamp (editor de vídeo)", en: "Clipchamp (video editor)", default_on: true },
    AppSpec { package: "Microsoft.BingNews", store_id: "9WZDNCRFHVFW", pt: "Microsoft Notícias", en: "Microsoft News", default_on: true },
    AppSpec { package: "Microsoft.GetHelp", store_id: "9PKDZBMV1H3T", pt: "Obter Ajuda", en: "Get Help", default_on: true },
    AppSpec { package: "Microsoft.WindowsFeedbackHub", store_id: "9NBLGGH4R32N", pt: "Hub de Comentários", en: "Feedback Hub", default_on: true },
    AppSpec { package: "Microsoft.PowerAutomateDesktop", store_id: "9NFTCH6J7FHV", pt: "Power Automate", en: "Power Automate", default_on: true },
    AppSpec { package: "Microsoft.Todos", store_id: "9NBLGGH5R558", pt: "Microsoft To Do", en: "Microsoft To Do", default_on: true },
    AppSpec { package: "Microsoft.MicrosoftOfficeHub", store_id: "9WZDNCRD29V9", pt: "Microsoft 365 Copilot (Office Hub)", en: "Microsoft 365 Copilot (Office Hub)", default_on: true },
    AppSpec { package: "Microsoft.OutlookForWindows", store_id: "9NRX63209R7B", pt: "Outlook (novo)", en: "Outlook (new)", default_on: true },
    AppSpec { package: "Microsoft.Windows.DevHome", store_id: "", pt: "Dev Home (descontinuado)", en: "Dev Home (discontinued)", default_on: true },
    AppSpec { package: "Microsoft.Getstarted", store_id: "", pt: "Dicas", en: "Tips", default_on: true },
    AppSpec { package: "Microsoft.MicrosoftSolitaireCollection", store_id: "9WZDNCRFHWD2", pt: "Microsoft Solitaire Collection", en: "Microsoft Solitaire Collection", default_on: true },
    AppSpec { package: "Microsoft.People", store_id: "", pt: "Pessoas (descontinuado)", en: "People (discontinued)", default_on: true },
    AppSpec { package: "Microsoft.549981C3F5F10", store_id: "", pt: "Cortana (descontinuada)", en: "Cortana (discontinued)", default_on: true },
    AppSpec { package: "Microsoft.WindowsMaps", store_id: "9WZDNCRDTBVB", pt: "Mapas", en: "Maps", default_on: true },
    AppSpec { package: "MSTeams", store_id: "XP8BT8DW290MPQ", pt: "Microsoft Teams", en: "Microsoft Teams", default_on: true },
    AppSpec { package: "7EE7776C.LinkedInforWindows", store_id: "", pt: "LinkedIn", en: "LinkedIn", default_on: true },
    AppSpec { package: "Microsoft.BingWeather", store_id: "9WZDNCRFJ3Q2", pt: "Clima", en: "Weather", default_on: false },
    AppSpec { package: "Microsoft.BingSearch", store_id: "9NZBF4GT040C", pt: "Microsoft Bing", en: "Microsoft Bing", default_on: false },
    AppSpec { package: "MicrosoftCorporationII.QuickAssist", store_id: "9P7BP5VNWKX5", pt: "Assistência Rápida", en: "Quick Assist", default_on: false },
    AppSpec { package: "Microsoft.Copilot", store_id: "9NHT9RB2F4HD", pt: "Copilot", en: "Copilot", default_on: false },
    AppSpec { package: "Microsoft.YourPhone", store_id: "9NMPJ99VJBWV", pt: "Vincular ao Celular", en: "Phone Link", default_on: false },
];

fn app_item(a: &'static AppSpec) -> Item {
    let id: &'static str = Box::leak(format!("app:{}", a.package).into_boxed_str());
    let (why_pt, why_en) = if a.default_on {
        (
            "Vem com o Windows e quase ninguém usa. Ocupa espaço, aparece no Iniciar e alguns rodam tarefa em segundo plano.",
            "Ships with Windows and few people use it. Takes space, shows in Start and some run background tasks.",
        )
    } else {
        (
            "Opcional: tem quem use. Só marque se você não usa.",
            "Optional: some people use it. Tick it only if you don't.",
        )
    };
    let mut b = B::new(
        id,
        Category::Apps,
        &[Benefit::Background, Benefit::Disk],
        Risk::Low,
        a.default_on,
        true,
        Restart::None,
        [a.pt, "Remove o app desta conta e da instalação do Windows, para não voltar em conta nova.", why_pt, "Baixo. Desfazer abre a página dele na Microsoft Store para instalar de novo."],
        [a.en, "Removes the app from this account and from the Windows image, so new accounts don't get it.", why_en, "Low. Undo opens its Microsoft Store page to install it again."],
        Kind::App(a),
    );
    if a.package == "Microsoft.BingWeather" {
        b = b.source("https://www.techspot.com/news/113424-microsoft-weather-app-can-eat-up-to-1-2gb-of-ram.html");
    }
    b.0
}

// ---------------------------------------------------------------- the list

pub fn all() -> Vec<Item> {
    let mut v = vec![
        // ---------------- games
        B::new(
            "game_mode_on", Category::Games, &[Benefit::Fps], Risk::Low, true, false, Restart::None,
            ["Modo de Jogo ligado",
             "Garante que o Modo de Jogo do Windows está ligado (é o padrão).",
             "Com ele, o Windows prioriza o jogo em foco e não instala driver nem mostra aviso de reinício durante o jogo. Não aumenta a média de FPS: segura a estabilidade.",
             "Baixo, é o padrão do Windows."],
            ["Game Mode on",
             "Makes sure Windows Game Mode is on (the default).",
             "Windows prioritizes the game in focus and holds driver installs and restart prompts while you play. It does not raise average FPS: it keeps things steady.",
             "Low, it is the Windows default."],
            Kind::Reg(&GAME_MODE),
        ).source("https://support.microsoft.com/en-us/topic/a255f612-2949-4373-a566-ff6f3f474613").0,
        B::new(
            "hags_on", Category::Games, &[Benefit::Fps], Risk::Low, true, true, Restart::Reboot,
            ["Agendamento de GPU acelerado por hardware",
             "Liga o agendamento feito pela própria placa de vídeo, se ela suportar.",
             "O DLSS Frame Generation exige isso ligado. Sem ele, a opção some dos jogos.",
             "Baixo. Precisa reiniciar o PC."],
            ["Hardware-accelerated GPU scheduling",
             "Turns on scheduling by the graphics card itself, when it supports it.",
             "DLSS Frame Generation requires it. Without it, the option is missing in games.",
             "Low. Needs a restart."],
            custom(c::hags_check, c::hags_apply, Some(c::hags_undo)),
        ).source("https://support.nixxes.com/hc/en-us/articles/48432027293971-How-to-use-DLSS-Frame-Generation").0,
        B::new(
            "windowed_games_optimizations_on", Category::Games, &[Benefit::Fps], Risk::Low, true, false, Restart::None,
            ["Otimizações para jogos em janela",
             "Jogos DirectX 10 e 11 em janela ou sem borda passam a apresentar quadros do jeito moderno (flip).",
             "A Microsoft diz que isso reduz a latência e habilita Auto HDR e taxa variável (G-Sync/FreeSync) em janela.",
             "Baixo. O Windows só usa em jogo compatível. Vale na próxima vez que o jogo abrir."],
            ["Optimizations for windowed games",
             "DirectX 10 and 11 games in a window or borderless present frames the modern way (flip).",
             "Microsoft says it lowers latency and enables Auto HDR and variable refresh (G-Sync/FreeSync) in windowed mode.",
             "Low. Windows uses it only where compatible. Takes effect the next time the game opens."],
            custom(c::windowed_check, c::windowed_apply, Some(c::windowed_undo)),
        ).source("https://support.microsoft.com/en-us/topic/3f006843-2c7e-4ed0-9a5e-f9389e535952").0,
        B::new(
            "background_recording_off", Category::Games, &[Benefit::Fps], Risk::Low, true, false, Restart::None,
            ["Gravação em segundo plano desligada",
             "Desliga o \"Gravar o que aconteceu\" da Game Bar, que grava vídeo o tempo todo. A Game Bar, o Win+Alt+R e as capturas continuam.",
             "A própria Microsoft diz que isso pesa no desempenho, menos nas placas mais fortes. Custa pouco, mas custa o tempo todo.",
             "Baixo. Você perde só o \"gravar os últimos 30 segundos\"."],
            ["Background recording off",
             "Turns off Game Bar's \"Record what happened\", which records video all the time. Game Bar, Win+Alt+R and captures stay.",
             "Microsoft itself says it affects performance, except on the strongest cards. Small cost, but all the time.",
             "Low. You only lose \"record the last 30 seconds\"."],
            Kind::Reg(&BG_RECORDING),
        ).applies(c::game_bar_present).source("http://news.xbox.com/en-us/2016/10/14/tips-on-windows-10-and-game-dvr-optimization/").0,
        B::new(
            "power_plan_balanced", Category::Games, &[Benefit::Fps], Risk::Low, false, false, Restart::None,
            ["Plano de energia Equilibrado (recomendação da Intel)",
             "Troca o plano de energia para Equilibrado.",
             "Nos Core Ultra 200S com Windows atualizado, a Intel recomenda o Equilibrado e testes mostram o mesmo desempenho do Alto desempenho, gastando menos parado. Use o teste de desempenho antes e depois para ver no seu PC.",
             "Baixo. Desfazer volta o plano que estava."],
            ["Balanced power plan (Intel's recommendation)",
             "Switches the power plan to Balanced.",
             "On Core Ultra 200S with an updated Windows, Intel recommends Balanced and tests show the same performance as High performance, with less power at idle. Run the benchmark before and after to see it on your PC.",
             "Low. Undo goes back to the plan you had."],
            custom(c::balanced_check, c::balanced_apply, Some(c::balanced_undo)),
        ).source("https://www.kitguru.net/components/cpu/leo-waldock/intel-core-ultra-200s-revisit-3-months-of-updates/2").0,
        // ---------------- windows in the background
        B::new(
            "widgets_off", Category::Background, &[Benefit::Ram, Benefit::Background], Risk::Low, true, true, Restart::SignOut,
            ["Widgets desligados",
             "Desliga o painel de Widgets inteiro (e o botão dele na barra de tarefas) pela política oficial.",
             "O painel fica carregado em segundo plano. A Microsoft diz que carregar só quando abre libera mais de 200 MB.",
             "Baixo. Some o painel; o app Clima continua."],
            ["Widgets off",
             "Turns off the whole Widgets board (and its taskbar button) through the official policy.",
             "The board stays loaded in the background. Microsoft says loading it only on demand frees over 200 MB.",
             "Low. The board goes away; the Weather app stays."],
            Kind::Reg(&WIDGETS),
        ).applies(c::widgets_present).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-newsandinterests").0,
        B::new(
            "recall_off", Category::Background, &[Benefit::Privacy, Benefit::Disk], Risk::Low, true, true, Restart::Reboot,
            ["Recall removido",
             "Tira o Recall (capturas de tela automáticas) pela política oficial e apaga as capturas salvas.",
             "O Recall tira foto da tela o tempo todo e guarda no disco.",
             "Baixo, mas as capturas já salvas somem de vez. Precisa reiniciar."],
            ["Recall removed",
             "Removes Recall (automatic screenshots) through the official policy and deletes saved snapshots.",
             "Recall keeps taking screenshots and storing them on disk.",
             "Low, but saved snapshots are gone for good. Needs a restart."],
            Kind::Reg(&RECALL),
        ).applies(c::recall_present).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-windowsai").0,
        B::new(
            "onedrive_uninstall", Category::Background, &[Benefit::Background, Benefit::Ram], Risk::Medium, false, true, Restart::None,
            ["Desinstalar o OneDrive",
             "Roda o desinstalador oficial do OneDrive.",
             "Um programa a menos abrindo com o Windows. Antes, o Afinador confere se Área de Trabalho, Documentos ou Imagens estão dentro do OneDrive e se há arquivo só na nuvem; se houver, não remove.",
             "Médio. Desfazer abre a página de download do OneDrive."],
            ["Uninstall OneDrive",
             "Runs OneDrive's official uninstaller.",
             "One less program opening with Windows. First the Afinador checks whether Desktop, Documents or Pictures live inside OneDrive and whether any file is cloud-only; if so, it does not remove it.",
             "Medium. Undo opens the OneDrive download page."],
            custom(c::onedrive_check, c::onedrive_apply, Some(c::onedrive_undo)),
        ).0,
        // ---------------- apps
        B::new(
            "stop_app_reinstall", Category::Apps, &[Benefit::Disk, Benefit::Background], Risk::Low, true, false, Restart::None,
            ["Impedir que apps sugeridos se instalem sozinhos",
             "Desliga a instalação automática dos apps \"sugeridos\" (atalhos de jogos e serviços que aparecem no Iniciar).",
             "A política oficial para isso não vale no Windows Pro; estes são os interruptores que valem.",
             "Baixo."],
            ["Stop suggested apps from installing themselves",
             "Turns off the automatic install of \"suggested\" apps (game and service shortcuts that show up in Start).",
             "The official policy for this does not work on Windows Pro; these are the switches that do.",
             "Low."],
            Kind::Reg(&REINSTALL),
        ).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-experience").0,
        // ---------------- privacy
        B::new(
            "telemetry_required_only", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, true, Restart::None,
            ["Diagnóstico só o obrigatório",
             "Trava os dados de diagnóstico no nível Obrigatório, o mínimo do Windows Pro.",
             "Não manda os dados opcionais (uso de apps, navegação no Edge, escrita). O Windows Update continua normal.",
             "Baixo."],
            ["Required diagnostic data only",
             "Locks diagnostic data at Required, the minimum on Windows Pro.",
             "Optional data (app usage, Edge browsing, typing) is not sent. Windows Update keeps working.",
             "Low."],
            Kind::Reg(&TELEMETRY),
        ).check(c::telemetry_check).source("https://learn.microsoft.com/en-us/windows/privacy/configure-windows-diagnostic-data-in-your-organization").0,
        B::new(
            "advertising_id_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, false, Restart::None,
            ["ID de publicidade desligado",
             "Desliga o identificador que os apps usam para anúncio personalizado.",
             "Os anúncios continuam, mas sem seguir você de um app para outro.",
             "Baixo."],
            ["Advertising ID off",
             "Turns off the identifier apps use for personalized ads.",
             "Ads stay, but they stop following you across apps.",
             "Low."],
            Kind::Reg(&ADVERTISING),
        ).check(c::advertising_check).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-privacy").0,
        B::new(
            "tailored_experiences_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, true, Restart::None,
            ["Experiências personalizadas desligadas",
             "A Microsoft deixa de usar seus dados de diagnóstico para mostrar dicas, anúncios e recomendações.",
             "Política oficial que vale no Windows Pro.",
             "Baixo."],
            ["Tailored experiences off",
             "Microsoft stops using your diagnostic data for tips, ads and recommendations.",
             "Official policy that works on Windows Pro.",
             "Low."],
            Kind::Reg(&TAILORED),
        ).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-experience").0,
        B::new(
            "third_party_suggestions_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, true, Restart::None,
            ["Sem sugestões de terceiros",
             "Tira sugestões de apps e conteúdo de outras empresas do Windows Spotlight.",
             "Política oficial que vale no Windows Pro.",
             "Baixo."],
            ["No third-party suggestions",
             "Removes suggestions of other companies' apps and content from Windows Spotlight.",
             "Official policy that works on Windows Pro.",
             "Low."],
            Kind::Reg(&THIRD_PARTY),
        ).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-experience").0,
        B::new(
            "settings_suggestions_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, false, Restart::None,
            ["Sem conteúdo sugerido em Configurações",
             "Desliga \"Mostrar conteúdo sugerido no app Configurações\".",
             "Menos propaganda de serviço da Microsoft dentro das Configurações.",
             "Baixo. Vale ao reabrir as Configurações."],
            ["No suggested content in Settings",
             "Turns off \"Show me suggested content in the Settings app\".",
             "Less Microsoft service promotion inside Settings.",
             "Low. Takes effect when Settings reopens."],
            Kind::Reg(&SETTINGS_SUGG),
        ).source("https://www.elevenforum.com/t/enable-or-disable-suggested-content-in-settings-in-windows-11.3791").0,
        B::new(
            "tips_notifications_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, false, Restart::None,
            ["Sem dicas e sugestões",
             "Desliga \"Receber dicas e sugestões ao usar o Windows\".",
             "Menos notificação de dica e de propaganda.",
             "Baixo."],
            ["No tips and suggestions",
             "Turns off \"Get tips and suggestions when using Windows\".",
             "Fewer tip and promotion notifications.",
             "Low."],
            Kind::Reg(&TIPS),
        ).source("https://www.elevenforum.com/t/enable-or-disable-tips-and-suggestions-notifications-in-windows-11.5206/").0,
        B::new(
            "lockscreen_tips_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, false, Restart::None,
            ["Sem curiosidades na tela de bloqueio",
             "Tira os \"fatos, dicas e truques\" da tela de bloqueio. A imagem do Spotlight continua.",
             "Menos propaganda na tela de bloqueio.",
             "Baixo."],
            ["No fun facts on the lock screen",
             "Removes \"fun facts, tips and tricks\" from the lock screen. The Spotlight picture stays.",
             "Less promotion on the lock screen.",
             "Low."],
            Kind::Reg(&LOCK_TIPS),
        ).0,
        B::new(
            "activity_history_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, true, Restart::None,
            ["Histórico de atividades desligado",
             "O Windows para de registrar e enviar o que você abriu e fez.",
             "Política oficial que vale no Windows Pro, com efeito imediato.",
             "Baixo."],
            ["Activity history off",
             "Windows stops recording and uploading what you opened and did.",
             "Official policy that works on Windows Pro, immediate.",
             "Low."],
            Kind::Reg(&ACTIVITY),
        ).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-privacy").0,
        B::new(
            "feedback_prompts_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, true, false, Restart::None,
            ["Sem pedidos de opinião",
             "Põe a \"Frequência de comentários\" em Nunca.",
             "O Windows para de abrir pesquisa perguntando o que você achou.",
             "Baixo."],
            ["No feedback requests",
             "Sets \"Feedback frequency\" to Never.",
             "Windows stops popping up surveys about what you think.",
             "Low."],
            Kind::Reg(&FEEDBACK),
        ).0,
        B::new(
            "start_recommendations_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, false, false, Restart::SignOut,
            ["Sem recomendações no Iniciar",
             "Desliga \"Mostrar recomendações de dicas, atalhos, novos apps e mais\" no Iniciar.",
             "Opcional: o valor vem de teste da comunidade, não de documentação da Microsoft.",
             "Baixo. Vale ao sair e entrar."],
            ["No Start recommendations",
             "Turns off \"Show recommendations for tips, shortcuts, new apps and more\" in Start.",
             "Optional: the value comes from community testing, not Microsoft documentation.",
             "Low. Takes effect after signing out and in."],
            Kind::Reg(&START_RECS),
        ).0,
        B::new(
            "bing_in_start_search_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, false, true, Restart::SignOut,
            ["Sem Bing na pesquisa do Iniciar",
             "A pesquisa do Iniciar deixa de mandar o que você digita para o Bing.",
             "Opcional: o efeito nesta versão do Windows não está confirmado. Também some o histórico da caixa de busca do Explorador.",
             "Baixo. Vale ao sair e entrar."],
            ["No Bing in Start search",
             "Start search stops sending what you type to Bing.",
             "Optional: the effect on this Windows version is not confirmed. File Explorer's search box history also goes away.",
             "Low. Takes effect after signing out and in."],
            Kind::Reg(&BING_START),
        ).source("https://learn.microsoft.com/en-us/answers/questions/792218/windows-11-disable-web-search-results-from-start-m").0,
        B::new(
            "inking_typing_personalization_off", Category::Privacy, &[Benefit::Privacy], Risk::Low, false, true, Restart::None,
            ["Sem personalização de escrita e digitação",
             "O Windows para de coletar o que você escreve e digita para melhorar o reconhecimento.",
             "Opcional: pode desligar também o reconhecimento de voz online (ditado).",
             "Baixo."],
            ["Inking & typing personalization off",
             "Windows stops collecting what you write and type to improve recognition.",
             "Optional: it may also turn off online speech recognition (dictation).",
             "Low."],
            Kind::Reg(&INKING),
        ).source("https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-privacy").0,
        // ---------------- cleanup
        B::new(
            "clean_user_temp", Category::Cleanup, &[Benefit::Disk], Risk::Low, true, false, Restart::None,
            ["Limpar temporários do usuário",
             "Apaga arquivos temporários com mais de 7 dias. Arquivo em uso fica.",
             "É a regra da própria Microsoft para o que é seguro apagar.",
             "Baixo. Não dá para desfazer (o que foi apagado não volta)."],
            ["Clean user temporary files",
             "Deletes temporary files older than 7 days. Files in use stay.",
             "It is Microsoft's own rule for what is safe to delete.",
             "Low. Cannot be undone (deleted files don't come back)."],
            custom(c::user_temp_check, c::user_temp_apply, None),
        ).detail(c::user_temp_detail).one_way().source("https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cleanmgr").0,
        B::new(
            "clean_windows_temp", Category::Cleanup, &[Benefit::Disk], Risk::Low, true, true, Restart::None,
            ["Limpar temporários do Windows",
             "Mesma regra na pasta Temp do Windows: só o que tem mais de 7 dias.",
             "Programas e instaladores deixam lixo ali.",
             "Baixo. Não dá para desfazer."],
            ["Clean Windows temporary files",
             "Same rule in Windows' Temp folder: only what is older than 7 days.",
             "Programs and installers leave leftovers there.",
             "Low. Cannot be undone."],
            custom(c::windows_temp_check, c::windows_temp_apply, None),
        ).detail(c::windows_temp_detail).one_way().0,
        B::new(
            "clean_delivery_optimization", Category::Cleanup, &[Benefit::Disk], Risk::Low, true, true, Restart::None,
            ["Limpar cache da Otimização de Entrega",
             "Apaga as cópias de atualização que o Windows guarda para compartilhar com outros PCs, pela Limpeza de Disco do próprio Windows.",
             "Ocupa disco e não serve para você.",
             "Baixo. Não dá para desfazer."],
            ["Clean Delivery Optimization cache",
             "Deletes the update copies Windows keeps to share with other PCs, through Windows' own Disk Cleanup.",
             "Takes disk space and is of no use to you.",
             "Low. Cannot be undone."],
            custom(c::delivery_check, c::delivery_apply, None),
        ).detail(c::delivery_detail).one_way().0,
        B::new(
            "component_store_cleanup", Category::Cleanup, &[Benefit::Disk], Risk::Low, false, true, Restart::None,
            ["Limpar componentes antigos do Windows Update",
             "Roda a tarefa de limpeza do próprio Windows, que compacta e apaga versões antigas de componentes (respeita 30 dias).",
             "Opcional: demora (até uma hora) e o ganho varia.",
             "Baixo. Atualizações já instaladas continuam podendo ser desinstaladas."],
            ["Clean old Windows Update components",
             "Runs Windows' own cleanup task, which compresses and removes old component versions (keeps 30 days).",
             "Optional: slow (up to an hour) and the gain varies.",
             "Low. Installed updates can still be uninstalled."],
            custom(c::component_check, c::component_apply, None),
        ).detail(c::component_detail).one_way().source("https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/clean-up-the-winsxs-folder").0,
        B::new(
            "empty_recycle_bin", Category::Cleanup, &[Benefit::Disk], Risk::Low, false, false, Restart::None,
            ["Esvaziar a Lixeira",
             "Apaga de vez o que está na Lixeira.",
             "Opcional: tem quem use a Lixeira como rede de segurança.",
             "Não dá para desfazer."],
            ["Empty the Recycle Bin",
             "Deletes for good what is in the Recycle Bin.",
             "Optional: some people use it as a safety net.",
             "Cannot be undone."],
            custom(c::recycle_check, c::recycle_apply, None),
        ).detail(c::recycle_detail).one_way().0,
        B::new(
            "clean_windows_update_download", Category::Cleanup, &[Benefit::Disk], Risk::Medium, false, true, Restart::None,
            ["Limpar downloads do Windows Update",
             "Para o Windows Update, apaga os arquivos já baixados e liga de novo.",
             "Opcional: o Windows já limpa sozinho. Só roda quando não há atualização esperando reinício.",
             "Médio. Se o Windows precisar, baixa de novo."],
            ["Clean Windows Update downloads",
             "Stops Windows Update, deletes the files it already downloaded and starts it again.",
             "Optional: Windows cleans this on its own. Runs only when no update waits for a restart.",
             "Medium. If Windows needs them, it downloads again."],
            custom(c::wu_check, c::wu_apply, None),
        ).detail(c::wu_detail).one_way().0,
    ];
    // apps go right after "stop_app_reinstall"
    let at = v.iter().position(|i| i.id == "stop_app_reinstall").map(|p| p + 1).unwrap_or(v.len());
    for (k, a) in APPS.iter().enumerate() {
        v.insert(at + k, app_item(a));
    }
    v
}

pub fn find<'a>(items: &'a [Item], id: &str) -> Option<&'a Item> {
    items.iter().find(|i| i.id == id)
}

/// What the Afinador does not do, and why. Shown on its own screen.
pub struct Excluded {
    pub pt: (&'static str, &'static str),
    pub en: (&'static str, &'static str),
    /// true: forbidden (safety or a rule of this PC); false: placebo / no evidence
    pub forbidden: bool,
}

pub fn excluded() -> Vec<Excluded> {
    let f = |pt: (&'static str, &'static str), en: (&'static str, &'static str), forbidden| Excluded { pt, en, forbidden };
    vec![
        f(("Kernel e drivers", "Nada que rode no núcleo do Windows, driver sem assinatura ou modo de teste. Um erro ali derruba o sistema e abre porta para ataque."),
          ("Kernel and drivers", "Nothing that runs in the Windows kernel, unsigned drivers or test mode. A mistake there crashes the system and opens it to attacks."), true),
        f(("bcdedit (timer, HPET, dynamic tick)", "Mexe na configuração de boot. Não há teste controlado mostrando ganho, e há relatos de travadas e mouse estranho."),
          ("bcdedit (timer, HPET, dynamic tick)", "Changes boot settings. No controlled test shows a gain, and there are reports of stutter and odd mouse behavior."), true),
        f(("Desligar Integridade de Memória / VBS", "Custa uns 5% de FPS de verdade, mas é a proteção que impede driver malicioso no núcleo. Não trocamos segurança por 5%. Aparece só no diagnóstico."),
          ("Turning off Memory Integrity / VBS", "It does cost around 5% FPS, but it is what stops malicious drivers in the kernel. We don't trade security for 5%. Shown in diagnostics only."), true),
        f(("Desligar Windows Update, Defender ou firewall", "Segurança. A própria Microsoft avisa que parar esses serviços deixa o sistema instável."),
          ("Turning off Windows Update, Defender or firewall", "Security. Microsoft itself warns that stopping these services makes the system unstable."), true),
        f(("Arquivo hosts e DNS", "Não deixa jogo mais rápido, quebra sites e atualizações quando dá errado, e é o que malware costuma fazer: antivírus acusa. Proteções que já usam esses arquivos também quebrariam."),
          ("Hosts file and DNS", "It does not make games faster, breaks sites and updates when it goes wrong, and is what malware usually does: antivirus flags it. Protections that already use these files would break too."), true),
        f(("Políticas do Edge, Chrome e Brave", "Política de navegador faz ele mostrar \"gerenciado pela sua organização\" e briga com proteções e controles que usam essa mesma política. Para o navegador parar de rodar em segundo plano, o Afinador abre a configuração do próprio navegador."),
          ("Edge, Chrome and Brave policies", "Browser policies make it show \"managed by your organization\" and clash with protections and controls that use those same policies. To stop a browser running in the background, the Afinador opens the browser's own settings."), true),
        f(("Tweak de TCP / Nagle", "Jogo online usa UDP ou já desliga o Nagle no próprio código. Nenhuma medição confiável de ganho."),
          ("TCP / Nagle tweaks", "Online games use UDP or already turn Nagle off in their own code. No reliable measured gain."), false),
        f(("Resolução de timer", "Desde o Windows 10 2004 ela não é mais global, e a própria Microsoft diz que resolução alta pode piorar o desempenho geral."),
          ("Timer resolution", "Since Windows 10 2004 it is no longer global, and Microsoft says a high resolution can hurt overall performance."), false),
        f(("Modo MSI de interrupção", "Mexe em configuração de driver, sem medição confiável de ganho em placa moderna."),
          ("MSI interrupt mode", "Changes driver settings, with no reliable measured gain on modern cards."), true),
        f(("Arquivo de paginação manual", "Com 32 GB não há ganho medido, e tamanho fixo pequeno pode fechar jogo por falta de memória. O automático já cresce quando precisa."),
          ("Manual page file", "With 32 GB there is no measured gain, and a small fixed size can close games for lack of memory. Automatic already grows when needed."), true),
        f(("Apagar cache de shader", "O jogo tem que recompilar tudo e engasga até terminar. A limpeza do Afinador nunca toca nessas pastas."),
          ("Deleting shader caches", "The game has to recompile everything and stutters until it is done. The Afinador's cleanup never touches these folders."), true),
        f(("Remover Edge, WebView2, Loja ou Xbox", "O Iniciar e vários apps usam o WebView2; jogos do Game Pass dependem da Loja e dos serviços do Xbox."),
          ("Removing Edge, WebView2, Store or Xbox", "Start and many apps use WebView2; Game Pass games depend on the Store and Xbox services."), true),
        f(("SystemResponsiveness = 0, GPU Priority e afins", "A documentação da Microsoft diz que valores abaixo de 10 viram 20 e que GPU Priority nem é usado."),
          ("SystemResponsiveness = 0, GPU Priority and the like", "Microsoft's documentation says values below 10 become 20 and that GPU Priority isn't even used."), false),
        f(("NetworkThrottlingIndex e Win32PrioritySeparation", "Nenhuma medição de jogo mostrando ganho."),
          ("NetworkThrottlingIndex and Win32PrioritySeparation", "No game measurement showing a gain."), false),
        f(("Desligar otimizações de tela cheia", "A Microsoft mediu: com elas, quase todo jogo roda igual ou melhor que em tela cheia exclusiva."),
          ("Disabling fullscreen optimizations", "Microsoft measured it: with them, almost every game runs the same or better than exclusive fullscreen."), false),
        f(("Plano \"Desempenho máximo\" e desligar estacionamento de núcleos", "Nenhum teste sério mostra ganho em desktop, e no Core Ultra isso desfaz o ajuste de energia da Intel."),
          ("\"Ultimate Performance\" plan and disabling core parking", "No serious test shows a gain on desktops, and on Core Ultra it undoes Intel's power tuning."), false),
        f(("Efeitos visuais e transparência", "Nenhuma medição de FPS em placa moderna: o custo é ínfimo. É gosto, não desempenho."),
          ("Visual effects and transparency", "No FPS measurement on modern cards: the cost is tiny. It is taste, not performance."), false),
        f(("Desligar SysMain, Windows Search, DiagTrack e outros serviços", "Nenhuma medição de ganho em SSD; desligar a pesquisa quebra a busca do Iniciar. Os outros já ficam parados."),
          ("Disabling SysMain, Windows Search, DiagTrack and other services", "No measured gain on SSDs; disabling search breaks Start search. The others already sit idle."), false),
        f(("Bloquear todos os apps em segundo plano", "A Microsoft diz que programas comuns (Win32) nem são afetados, e bloquear quebra notificação do WhatsApp e afins. O Afinador faz isso app por app na lista de segundo plano."),
          ("Blocking all background apps", "Microsoft says regular (Win32) programs aren't affected, and blocking breaks WhatsApp-like notifications. The Afinador does it per app in the background list."), false),
        f(("Políticas que não valem no Windows Pro", "DisableWindowsConsumerFeatures, TurnOffWindowsCopilot e telemetria 0 só funcionam no Enterprise/Education. Gravar no Pro não faz nada."),
          ("Policies that don't work on Windows Pro", "DisableWindowsConsumerFeatures, TurnOffWindowsCopilot and telemetry 0 only work on Enterprise/Education. Writing them on Pro does nothing."), false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_texts_filled() {
        let v = all();
        let mut ids: Vec<_> = v.iter().map(|i| i.id.to_string()).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
        for i in &v {
            for t in [&i.pt, &i.en] {
                assert!(!t.name.is_empty() && !t.what.is_empty() && !t.why.is_empty() && !t.risk.is_empty(), "{}", i.id);
                for s in [&t.name, &t.what, &t.why, &t.risk] {
                    assert!(!s.contains('\u{2014}'), "em dash in {}", i.id);
                }
            }
        }
    }

    #[test]
    fn never_writes_protected_places() {
        for i in all() {
            if let Kind::Reg(sets) = i.kind {
                for s in sets {
                    assert!(!crate::reg::is_protected(s.path), "{}", i.id);
                }
            }
        }
    }

    #[test]
    fn check_everything_read_only() {
        for i in all() {
            let st = crate::engine::check(&i);
            eprintln!("{:40} {:?}", i.id, st);
        }
    }
}
