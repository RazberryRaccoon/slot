//! Gamebit's RetroAchievements sign-in. The password goes straight to RetroAchievements and is
//! never kept; only the token it hands back lands on the card (`Saves/RetroAchievements/`).
use std::path::Path;
use std::time::Duration;

use super::http::{Reply, Request};

const MAX_JSON: usize = 4096;
const LOGIN: &str = "https://retroachievements.org/dorequest.php";

pub fn achievements(root: &Path, req: Request) -> Reply {
    let store = slot_ra::Store::on_card(root);
    match req.method.as_str() {
        "GET" => status(&store),
        "POST" => sign_in(&store, req),
        "DELETE" => {
            store.forget_account();
            crate::achievements::account_changed();
            status(&store)
        }
        _ => Reply::error(405, "method not allowed"),
    }
}

fn status(store: &slot_ra::Store) -> Reply {
    let user = store.account().map(|(u, _)| u);
    Reply::json(serde_json::json!({
        "user": user,
        "waiting": store.local_unlocks().iter().filter(|u| !u.synced).count(),
    }))
}

fn sign_in(store: &slot_ra::Store, req: Request) -> Reply {
    let Some(body) = req
        .body
        .read_all(MAX_JSON)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return Reply::error(400, "bad request");
    };
    let field = |k: &str| body.get(k).and_then(|v| v.as_str()).unwrap_or("").trim();
    let (user, password) = (field("user"), field("password"));
    if user.is_empty() || password.is_empty() {
        return Reply::error(400, "username and password, please");
    }
    let agent = crate::update::agent(Duration::from_secs(20));
    let answer = agent
        .post(LOGIN)
        .send_form([("r", "login2"), ("u", user), ("p", password)]);
    let body: serde_json::Value = match answer {
        Ok(mut res) => match res
            .body_mut()
            .read_to_vec()
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            Some(v) => v,
            None => return Reply::error(502, "RetroAchievements gave an odd answer"),
        },
        Err(ureq::Error::StatusCode(401 | 403)) => {
            return Reply::error(403, "That username and password didn't work")
        }
        Err(_) => return Reply::error(502, "Couldn't reach RetroAchievements"),
    };
    let token = body.get("Token").and_then(|v| v.as_str()).unwrap_or("");
    if body.get("Success").and_then(|v| v.as_bool()) != Some(true) || token.is_empty() {
        let why = body
            .get("Error")
            .and_then(|v| v.as_str())
            .unwrap_or("That username and password didn't work");
        return Reply::error(403, why);
    }
    let name = body.get("User").and_then(|v| v.as_str()).unwrap_or(user);
    if store.set_account(name, token).is_err() {
        return Reply::error(500, "Couldn't write to the card");
    }
    crate::achievements::account_changed();
    status(store)
}
