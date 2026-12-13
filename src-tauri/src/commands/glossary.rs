use tauri::State;

use crate::commands::auth::{fresh_access_token, get_api_base, SessionCache};
use crate::network::glossary as net_glossary;

/// The org glossary for the Wörterbuch page. `None` when the server does not
/// offer it (an older server answers 404); an error on any other failure.
#[tauri::command]
pub async fn get_org_glossary(
    app: tauri::AppHandle,
    session: State<'_, SessionCache>,
) -> Result<Option<net_glossary::OrgGlossary>, String> {
    let api_base = get_api_base(&app);
    let access_token = fresh_access_token(api_base, &session).await?;
    net_glossary::fetch_glossary(&access_token, Some(api_base)).await
}
