//! Account funding is read from existing authenticated user endpoints, never a launch URL.
use crate::{error::AppError, relay::creds, store::AppState};
use serde::Serialize;
use serde_json::Value;
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WalletStatus {
    id: i64,
    label: String,
    balance_usd: Option<f64>,
    frozen_usd: Option<f64>,
    active_subscriptions: Option<usize>,
    state: String,
    error: Option<String>,
    checked_at: i64,
}

fn state(enabled: bool, balance: Option<f64>, subscriptions: Option<usize>) -> &'static str {
    if !enabled {
        "disabled"
    } else if balance.is_some_and(|b| b > 0.0) {
        "funded"
    } else if subscriptions.is_some_and(|n| n > 0) {
        "subscription"
    } else if balance.is_some() && subscriptions == Some(0) {
        "empty"
    } else {
        "unknown"
    }
}

fn project(
    id: i64,
    label: String,
    owner: Option<i64>,
    profile: Value,
    subscriptions: Option<usize>,
) -> Result<WalletStatus, AppError> {
    if profile["id"].as_i64() != owner || owner.is_none() {
        return Err(AppError::Config("账号身份不一致，请重新登录".into()));
    }
    let balance = profile["balance"].as_f64().filter(|v| v.is_finite());
    let frozen = profile["frozen_balance"].as_f64().filter(|v| v.is_finite());
    Ok(WalletStatus {
        id,
        label,
        balance_usd: balance,
        frozen_usd: frozen,
        active_subscriptions: subscriptions,
        state: state(profile["status"] == "active", balance, subscriptions).into(),
        error: subscriptions
            .is_none()
            .then(|| "套餐状态暂时无法读取，可刷新重试".into()),
        checked_at: chrono::Utc::now().timestamp(),
    })
}

#[tauri::command]
pub async fn soloapi_account_status(
    app_handle: tauri::AppHandle,
) -> Result<Vec<WalletStatus>, String> {
    let accounts = {
        let s = app_handle.state::<AppState>();
        let vault = s.db.secrets.read().map_err(|e| e.to_string())?;
        let conn = s.db.conn.lock().map_err(|_| "账户状态不可用")?;
        creds::soloapi_account(&conn, &vault).map_err(|e| e.to_string())?
    };
    let mut rows = Vec::new();
    for a in super::catalog::official_accounts(accounts) {
        let result =
            crate::commands::relay_read_with_refresh_retry(&app_handle, a.id, |a| async move {
                let client = super::catalog::client(&a)?;
                let profile = client.profile_raw().await?;
                let subscriptions = client
                    .list_active_subscriptions()
                    .await
                    .ok()
                    .map(|v| v.len());
                project(a.id, a.account_label, a.account_id, profile, subscriptions)
            })
            .await;
        rows.push(result.unwrap_or_else(|e| WalletStatus {
            id: a.id,
            label: a.account_label,
            balance_usd: None,
            frozen_usd: None,
            active_subscriptions: None,
            state: "unknown".into(),
            error: Some(e.to_string()),
            checked_at: chrono::Utc::now().timestamp(),
        }));
    }
    Ok(rows)
}

#[tauri::command]
pub fn soloapi_logout(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.conn.lock().map_err(|_| "账户状态不可用")?;
    creds::logout_soloapi(&conn).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soloapi_wallet_does_not_demand_recharge_for_active_subscription_or_unknown_balance() {
        assert_eq!(state(true, Some(0.0), Some(1)), "subscription");
        assert_eq!(state(true, Some(0.0), Some(0)), "empty");
        assert_eq!(state(true, Some(0.0), None), "unknown");
        assert_eq!(state(false, Some(50.0), Some(1)), "disabled");
        assert_eq!(state(true, Some(20.0), Some(0)), "funded");
    }
    #[test]
    fn soloapi_wallet_requires_current_account_and_returns_no_credentials() {
        let p = serde_json::json!({"id":7,"status":"active","balance":12.5,"frozen_balance":1,"token":"must-not-leak"});
        assert!(project(1, "Account".into(), Some(8), p.clone(), Some(0)).is_err());
        let out =
            serde_json::to_string(&project(1, "Account".into(), Some(7), p, Some(0)).unwrap())
                .unwrap();
        assert!(!out.contains("must-not-leak"));
        assert!(!out.contains("token"));
    }
}
