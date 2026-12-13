use tauri::State;

use crate::commands::auth::{fresh_access_token, get_api_base, SessionCache};
use crate::network::quota as net_quota;

/// Fetch the authenticated user's generation quota from the server.
#[tauri::command]
pub async fn get_quota(
    app: tauri::AppHandle,
    session: State<'_, SessionCache>,
) -> Result<net_quota::Quota, String> {
    let api_base = get_api_base(&app);
    let access_token = fresh_access_token(api_base, &session).await?;
    net_quota::fetch_quota(&access_token, Some(api_base)).await
}
