use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Where browsers open the websocket. Unset host/port/scheme mean "the page's own origin", which is
/// right behind a reverse proxy that forwards `/app/*` to Reverb.
#[derive(Debug, Clone, Section, serde::Serialize)]
pub struct ReverbClient {
    #[env("REVERB_APP_KEY")]
    pub key: Option<String>,
    #[env("REVERB_PUBLIC_HOST")]
    pub host: Option<String>,
    #[env("REVERB_PUBLIC_PORT")]
    pub port: Option<u16>,
    #[env("REVERB_PUBLIC_SCHEME")]
    pub scheme: Option<String>,
}
