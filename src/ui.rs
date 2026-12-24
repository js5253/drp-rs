use gpui_kit::{App, AppContext, Bounds, Context, IntoElement, Pixels, Render, Window, WindowOptions, actions, application, assets, bounds, component::{
    button::{Button, ButtonVariants}, label::Label, setting::{SettingField, SettingGroup, SettingItem, SettingPage, Settings},
}, init, open_window, point, px, size};

use image::{DynamicImage, EncodableLayout};
use tracing::instrument;

use crate::restart_service;

use gpui_tray::{Icon, Tray};

pub struct ConfigPanel;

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
actions!(tray_example, [Open, Quit, Pause]);

#[instrument(skip(cx))]
pub fn build_tray(cx: &mut gpui_kit::App) -> anyhow::Result<()> {
    let image = image::open("assets/icon.png")?;
    let ic = Icon::from_rgba(image.to_rgba8().as_bytes(), image.width(), image.height()).build()?;
    Tray::builder()
        .icon(ic)
        .title("My App")
        .tooltip("My App")
        .build(cx)
        ;
    Ok(())
}
pub async fn ui() -> anyhow::Result<()> {
    println!("UI Thread");
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);
        let _ = build_tray(cx);
        let window_bounds: Bounds<Pixels> =
            bounds(point(px(20.), px(40.)), size(px(400.), px(800.)));
        let _ = open_window(
            WindowOptions {
                is_resizable: false,
                window_bounds: Some(gpui_kit::WindowBounds::Windowed(window_bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| ConfigPanel),
        );
    });
    Ok(())
}

