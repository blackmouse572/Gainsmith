use std::hash::{DefaultHasher, Hash, Hasher};

use laravel::auth::{Auth, Authenticated};
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SignOutEverywhere {
    #[validate(required, current_password)]
    password: Password,
}

/// Signs out one other device the Member doesn't recognise.
pub async fn destroy(
    member: Authenticated<User>,
    session: Session,
    Params(device): Params<String>,
) -> laravel::Result<Redirect> {
    let current = session.id();
    let rows = Device::rows(member.id).await?;
    let Some(row) = rows.iter().find(|row| key_of(&row.id) == device && row.id != current) else {
        laravel::abort!(404);
    };
    db::table("sessions")
        .filter(col("id").eq(row.id.clone()))
        .delete()
        .await?;

    Ok(Redirect::back())
}

/// "Sign out everywhere": every other session and remember-me cookie stops working; this device stays in.
pub async fn destroy_others(
    member: Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<SignOutEverywhere>,
) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    db::table("sessions")
        .filter(col("user_id").eq(member.id))
        .filter(col("id").ne(session.id()))
        .delete()
        .await?;

    Ok(Redirect::back().with("status", "You're signed out everywhere else."))
}

/// A device the Member is signed in on, as Settings lists it. `key` stands in for the session id, which never
/// leaves the server.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub key: String,
    /// "MacBook · Safari".
    pub name: String,
    pub current: bool,
    pub last_active: Timestamp,
}

struct SessionRow {
    id: String,
    user_agent: Option<String>,
    last_activity: Timestamp,
}

impl Device {
    pub async fn of(member_id: i64, current: &str) -> laravel::Result<Vec<Self>> {
        let mut devices: Vec<Self> = Self::rows(member_id)
            .await?
            .into_iter()
            .map(|row| Self {
                key: key_of(&row.id),
                name: name_of(row.user_agent.as_deref().unwrap_or_default()),
                current: row.id == current,
                last_active: row.last_activity,
            })
            .collect();
        devices.sort_by_key(|device| (!device.current, std::cmp::Reverse(device.last_active)));

        Ok(devices)
    }

    async fn rows(member_id: i64) -> laravel::Result<Vec<SessionRow>> {
        db::table("sessions")
            .select(["id", "user_agent", "last_activity"])
            .filter(col("user_id").eq(member_id))
            .get::<(String, Option<String>, Timestamp)>()
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(|(id, user_agent, last_activity)| SessionRow {
                        id,
                        user_agent,
                        last_activity,
                    })
                    .collect()
            })
    }
}

fn key_of(session_id: &str) -> String {
    let mut hasher = DefaultHasher::new();
    session_id.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// "iPhone · Safari" from a user agent; "Unknown device" when it says nothing useful.
pub fn name_of(user_agent: &str) -> String {
    let device = [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Macintosh", "Mac"),
        ("Windows", "Windows PC"),
        ("CrOS", "Chromebook"),
        ("Linux", "Linux"),
    ]
    .into_iter()
    .find(|(marker, _)| user_agent.contains(marker))
    .map(|(_, name)| name);
    let browser = [
        ("Edg/", "Edge"),
        ("Firefox/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]
    .into_iter()
    .find(|(marker, _)| user_agent.contains(marker))
    .map(|(_, name)| name);

    match (device, browser) {
        (Some(device), Some(browser)) => format!("{device} · {browser}"),
        (Some(device), None) => device.to_owned(),
        (None, Some(browser)) => browser.to_owned(),
        (None, None) => "Unknown device".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agents_read_as_device_and_browser() {
        assert_eq!(
            name_of(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15"
            ),
            "Mac · Safari"
        );
        assert_eq!(
            name_of(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/126.0 Mobile/15E148 Safari/604.1"
            ),
            "iPhone · Chrome"
        );
        assert_eq!(name_of(""), "Unknown device");
    }
}
