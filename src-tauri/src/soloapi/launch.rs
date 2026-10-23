//! Website links only wake the app. They never import credentials or apply configuration.
use std::sync::Mutex;
use tauri::Emitter;

pub(super) const OPEN_EVENT: &str = "soloapi-open-requested";
static PENDING: Mutex<Option<String>> = Mutex::new(None);

fn parse_open(url: &str) -> Result<Option<String>, &'static str> {
    let parsed = url::Url::parse(url).map_err(|_| "打开链接无效")?;
    if parsed.scheme() != "soloapi" || parsed.host_str() != Some("open") {
        return Ok(None);
    }
    if url.len() > 256
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || !matches!(parsed.path(), "" | "/")
        || parsed.fragment().is_some()
    {
        return Err("打开链接含不支持的内容");
    }
    let mut source = "website".to_string();
    let params: Vec<_> = parsed.query_pairs().collect();
    if params.len() > 1 {
        return Err("打开链接不接受凭据或配置参数");
    }
    for (key, value) in params {
        if key != "source"
            || !matches!(
                value.as_ref(),
                "website" | "portal" | "dashboard" | "connect" | "keys" | "payment"
            )
        {
            return Err("打开链接不接受凭据或配置参数");
        }
        source = value.into_owned();
    }
    Ok(Some(source))
}

pub(crate) fn handle_website_open(
    app: &tauri::AppHandle,
    url: &str,
) -> Option<Result<(), &'static str>> {
    match parse_open(url) {
        Ok(None) => None,
        Err(error) => Some(Err(error)),
        Ok(Some(source)) => {
            let Ok(mut pending) = PENDING.lock() else {
                return Some(Err("暂时无法打开助手"));
            };
            *pending = Some(source);
            drop(pending);
            let _ = app.emit(OPEN_EVENT, ());
            Some(Ok(()))
        }
    }
}

#[tauri::command]
pub fn soloapi_take_open_intent() -> Option<String> {
    PENDING.lock().ok().and_then(|mut pending| pending.take())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soloapi_open_accepts_only_navigation_without_credentials_or_mutations() {
        assert_eq!(parse_open("soloapi://open"), Ok(Some("website".into())));
        assert_eq!(
            parse_open("soloapi://open?source=payment"),
            Ok(Some("payment".into()))
        );
        for link in [
            "soloapi://open?apiKey=secret",
            "soloapi://open?token=secret",
            "soloapi://open?group=33",
            "soloapi://open?source=payment&paid=1",
            "soloapi://open?source=dashboard&source=keys",
            "soloapi://open/import",
            "soloapi://user@open",
            "soloapi://open#key",
        ] {
            assert!(parse_open(link).is_err(), "{link}");
        }
        assert_eq!(
            parse_open("soloapi://v1/import?resource=provider"),
            Ok(None)
        );
    }
}
