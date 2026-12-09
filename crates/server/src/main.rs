//! hexascope の server を起こす binary（hexascope-server）。
//! - 設定は環境変数（[`hexascope::config`]）。形が違う・待ち受けられないなら、訳を出して起きない。
//! - 記録は stdout だけ（hexascope は data も volume も持たない）。
//! - 止める合図（SIGTERM・SIGINT）で新しい問い合わせを断り、走っている物を終えてから閉じる。
use std::process::ExitCode;

use hexascope::config::Settings;
use tokio::signal::unix::{SignalKind, signal};

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args().len() > 1 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    tracing_subscriber::fmt().with_ansi(false).init();
    match serve().await {
        Ok(()) => {
            tracing::info!("hexascope stopped");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("hexascope: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "使い方: hexascope-server（環境変数 HEXASCOPE_LISTEN・HEXASCOPE_CASTLIST_URL・HEXASCOPE_AGENT_DOCS_URL・HEXASCOPE_CASTLIST_GLOSSARY_URL・HEXASCOPE_SOURCES で起きる）";

/// 起きて、止める合図まで受け続ける。
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    // container の中では PID 1 になる。PID 1 は、受け口を作らないと止める合図を無視する。
    // 合図が来たら新しい問い合わせを断り、走っている物を終えてから閉じる。
    // 受け口は、待ち受ける前に作る。起きた行を見てすぐ合図を送る物（試験など）の合図も、受けてから閉じる（受け口の無い
    // 間に来ると、合図の既定のとおり殺される。pagetray の t-x36a・t-q4kd）。待ち受ける間に来た合図は、待ち受けた後に受けて、すぐ閉じる。
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let listener = tokio::net::TcpListener::bind(&settings.listen)
        .await
        .map_err(|e| {
            format!(
                "HEXASCOPE_LISTEN（{}）で待ち受けられない: {e}",
                settings.listen
            )
        })?;
    // 待ち受けた所を出す（port を 0 にして空いた port を取らせた時も、取れた port が読める）。
    // 外のデータソースは、名だけを書いた順に出す（無ければ -）。
    // 外のデータソースは名だけを出す（聞く先は出さない）。送る Host を替えた物だけ、`名(host=<字>)` と添える。
    let sources: Vec<String> = settings
        .sources
        .iter()
        .map(|s| {
            if s.host == s.authority {
                s.name.clone()
            } else {
                format!("{}(host={})", s.name, s.host)
            }
        })
        .collect();
    // 値からの link は、列の id だけを出す（型の URL は出さない。無ければ -）。
    let links: Vec<&str> = settings
        .castlist_links
        .iter()
        .map(|(c, _)| c.as_str())
        .collect();
    tracing::info!(
        "hexascope {} listen={} castlist={} agent_docs={} castlist_glossary={} castlist_links={} sources={}",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?,
        settings.castlist,
        settings.agent_docs.as_deref().unwrap_or("-"),
        settings.castlist_glossary.as_deref().unwrap_or("-"),
        if links.is_empty() {
            "-".to_owned()
        } else {
            links.join(",")
        },
        if sources.is_empty() {
            "-".to_owned()
        } else {
            sources.join(",")
        },
    );
    axum::serve(listener, hexascope::app(&settings))
        .with_graceful_shutdown(async move {
            let name = tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = int.recv() => "SIGINT",
            };
            tracing::info!("signal {name}");
        })
        .await?;
    Ok(())
}
