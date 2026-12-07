#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]

mod metadata_providers;
mod settings;
mod util;
use anyhow::anyhow;
use discord_rich_presence::{
    activity::{Activity, ActivityType, Assets},
    DiscordIpc, DiscordIpcClient,
};
use futures::executor::block_on;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    label::Label,
};
use gpui_kit::*;
use gpui_kit::{
    base::h_flex,
    component::{
        setting::{SettingField, SettingGroup, SettingItem, SettingPage, Settings},
        Sizable,
    },
};
use gpui_tray::{Icon, Tray};
use image::{DynamicImage, EncodableLayout};
use settings::AppSettings;
use tracing::instrument;
use std::sync::Arc;
use std::{
    env,
    process::{self, Command},
    time::{Duration, Instant},
};
use tokio::{
    signal,
    sync::{mpsc, RwLock},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing_subscriber::EnvFilter;

use util::pretty_time;

use metadata_providers::{mpris_parser::MprisParser, windows::WindowsParser, MetadataProvider};

use crate::{
    metadata_providers::{extension::ExtensionProvider, MediaType, Metadata},
    util::get_action_string,
};
const DELAY_TO_RECHECK: u64 = 3;
const IPC_WAITING_TIMEOUT: Duration = Duration::from_secs(60);

const LISTENING_ICON_URL: &str = "https://raw.githubusercontent.com/js5253/drp-rs/refs/heads/main/assets/CD.svg?token=GHSAT0AAAAAAEE36YXNCUT4XT5CS7BPZVE62UB6J5Q";
const WATCHING_ICON_URL: &str = "https://raw.githubusercontent.com/js5253/drp-rs/refs/heads/main/assets/TV.svg?token=GHSAT0AAAAAAEE36YXNTSBLSWHMRP2GYJC42UB6KSQ";
const PLAYING_ICON_URL: &str = "https://raw.githubusercontent.com/js5253/drp-rs/refs/heads/main/assets/Media.svg?token=GHSAT0AAAAAAEE36YXNRCMTOTAZ2P3V46TQ2UB6MGQ";

const DISCORD_ID: &str = env!("DISCORD_ID");

const NOW_PLAYING_STRING: &str = "native_now_playing";
const WEB_EXTENSION_STRING: &str = "extension";

#[instrument(skip())]
fn restart_service() -> anyhow::Result<()> {
    let exec = env::current_exe()?;
        let args: Vec<String> = env::args().skip(1).collect();

        Command::new(exec).args(args).spawn()?;
        process::exit(0);
}
#[instrument(skip())]
fn get_os_specific_provider() -> Option<Box<dyn MetadataProvider + Send>> {
    // in the meantime, use only the first metadata provider.
    if cfg!(target_os = "linux") {
        Some(Box::new(MprisParser::new()))
    } else if cfg!(target_os = "windows") {
        Some(Box::new(WindowsParser::default()))
    } else {
        None
    }
}
#[instrument(skip())]
async fn init_providers(
    tx: mpsc::Sender<Metadata>,
    settings: Arc<RwLock<AppSettings>>,
    token: CancellationToken,
    mut extension_cancellation_token: Option<CancellationToken>,
) {
    let settings = settings.read().await;
    if settings
        .metadata_sources
        .contains(&NOW_PLAYING_STRING.to_string())
    {
        if let Some(provider) = get_os_specific_provider() {
            provider.register_thread(tx.clone(), token.clone());
        }
    }
    if settings
        .metadata_sources
        .contains(&WEB_EXTENSION_STRING.to_string())
    {
        ExtensionProvider.register_thread(tx.clone(), token);

        extension_cancellation_token = Some(CancellationToken::new())
    }
}
#[instrument(skip())]
async fn service(
    _settings: Arc<RwLock<AppSettings>>,
    token: CancellationToken,
    mut rx: mpsc::Receiver<Metadata>,
) -> anyhow::Result<()> {
    let timer = Instant::now();
    let mut ipc_client = DiscordIpcClient::new(DISCORD_ID);
    while !ipc_client.connect().is_ok() {
        if timer.elapsed() > IPC_WAITING_TIMEOUT {
            return Err(anyhow!("Failed to find Discord IPC"));
        }
    }
    let mut time_elapsed: u64 = 0;
    let mut prev_playing: Option<Metadata> = None;
    while let Some(playing_metadata) = rx.recv().await {
        if token.is_cancelled() {
            return ipc_client
                .close()
                .map_err(|_| anyhow!("could not close discord ipc?"));
        }

        if prev_playing
            .as_ref()
            .is_some_and(|metadata| *metadata == playing_metadata)
        {
            continue;
        }

        let (activity_type, default_image) = match playing_metadata.media_type {
            MediaType::Audio => (ActivityType::Listening, String::from(LISTENING_ICON_URL)), // replace these with GitHub hosted images maybe?
            MediaType::Video => (ActivityType::Watching, String::from(WATCHING_ICON_URL)),
            MediaType::Mixed => (ActivityType::Playing, String::from(PLAYING_ICON_URL)),
        };

        let _activity = ipc_client.set_activity(
            Activity::new()
                .activity_type(activity_type)
                .name(get_action_string(
                    &playing_metadata.media_type,
                    &playing_metadata.title.to_string(),
                ))
                .assets(
                    Assets::new()
                        .large_image(
                            playing_metadata
                                .metadata_media
                                .clone()
                                .unwrap_or(default_image.clone()),
                        )
                        .large_image(
                            playing_metadata
                                .metadata_media
                                .clone()
                                .unwrap_or(default_image),
                        ),
                )
                .details(format!(
                    "{} - {}",
                    playing_metadata.title,
                    playing_metadata.aux_title.clone().unwrap_or_default()
                ))
                .state(
                    format!(
                        "{} played",
                        pretty_time(
                            playing_metadata
                                .progress
                                .unwrap_or(Duration::from_secs(time_elapsed))
                        )
                    )
                    .as_str(),
                ),
        );
        prev_playing = Some(playing_metadata.clone());
        time_elapsed += DELAY_TO_RECHECK;
        tokio::time::sleep(Duration::from_secs(DELAY_TO_RECHECK)).await;
    }
    Ok(())
}
actions!(tray_example, [Open, Quit, Pause]);
fn main() {
    #[allow(clippy::expect_used)]
    let _unused = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .name("my-runtime")
        .build()
        .expect("Could not launch tokio runtime")
        .block_on(async { app().await });
}
#[instrument(skip(cx))]
fn build_tray(cx: &mut App) -> anyhow::Result<()> {
    let image = image::open("assets/icon.png")?;
    let ic = Icon::from_rgba(image.to_rgba8().as_bytes(), image.width(), image.height()).build()?;
    // Tray::builder()
    //     .icon(ic)
    //     .title("My App")
    //     .tooltip("My App")
    //     .menu(|_cx| {
    //         vec![
    //             MenuItem::action("Open", Open),
    //             MenuItem::action("Pause", Pause),
    //             MenuItem::separator(),
    //             MenuItem::action("Quit", Quit),
    //         ]
    //     })
    //     .build(cx);
    Ok(())
}
async fn app() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv()?;
    tracing_subscriber::fmt()
        // This allows you to use, e.g., `RUST_LOG=info` or `RUST_LOG=debug`
        // when running the app to set log levels.
        .with_env_filter(EnvFilter::try_from_default_env().or_else(|_| EnvFilter::try_new(""))?)
        .init();
    let tracker = TaskTracker::new();
    let extension_enabled_token: Option<CancellationToken> = None;
    let ext: Option<CancellationToken> = extension_enabled_token.clone();
    let token = CancellationToken::new();
    let settings = Arc::new(RwLock::new(AppSettings::load_or_default()));

    let ui_lock = Arc::clone(&settings);
    let extension_lock = Arc::clone(&settings);
    let service_lock = Arc::clone(&settings);

    let service_token = token.clone();
    let extension_token = token.clone();
    let _ui_token = token.clone();

    let (tx, rx) = mpsc::channel(20);

    let _settings_reader = block_on(async { ui_lock.read().await });

    tracker.spawn(init_providers(tx, service_lock, service_token, ext));

    // ui can't be moved outside the main thread; there's probably a way to solve this.
    let local_set = tokio::task::LocalSet::new();
    local_set
        .run_until(async {
            tokio::task::spawn_local(async { ui().await });
        })
        .await;

    // tracker.spawn_local(async { ui().await });
    // tracker.spawn(async || init_providers(tx, service_lock, service_token).await);
    tracker.spawn(async { service(extension_lock, extension_token, rx).await });

    tracker.close();
    tracker.wait().await;
    match signal::ctrl_c().await {
        Ok(()) => {
            token.cancel();
        }
        Err(_err) => {}
    }
    Ok(())
}
async fn ui() -> anyhow::Result<()> {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);
        let _ = build_tray(cx);

        let _ = open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| ConfigPanel)
        })
        .map_err(|_| anyhow!("Error"));
    });
    Ok(())
}

struct ConfigPanel;

impl Render for ConfigPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Settings::new("my-settings").pages(vec![SettingPage::new("General").group(
            SettingGroup::new().title("Basic Options").items(vec![
                SettingItem::new(
                    "Pause",
                    SettingField::switch(
                        |cx: &App| true,
                        |val: bool, cx: &mut App| {
                            let _unused = restart_service();
                        },
                    ),
                ),
                SettingItem::new(
                    "Enable Extension",
                    SettingField::switch(
                        |cx: &App| true,
                        |val: bool, cx: &mut App| {
                            let _unused = restart_service();
                        },
                    ),
                ),
            ]),
        )])
    }
}
