use laravel::model::{create, model};
use laravel::time::Timestamp;

/// A named movement, per Member. Every way the Member has written it is an [`ExerciseAlias`], so "bench",
/// "BB bench" and "đẩy ngực" can all be the same Exercise.
#[model]
pub struct Exercise {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ExerciseAlias {
    pub id: i64,
    pub user_id: i64,
    pub exercise_id: i64,
    /// Always stored [`normalize`]d.
    pub alias: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Exercise {
    /// Plain matching: the Member's Exercise whose name or any alias reads the same as `name`.
    pub async fn find_by_name(member_id: i64, name: &str) -> laravel::Result<Option<Self>> {
        let alias = ExerciseAlias::query()
            .filter(ExerciseAlias::user_id.eq(member_id))
            .filter(ExerciseAlias::alias.eq(normalize(name)))
            .first()
            .await?;
        let Some(alias) = alias else {
            return Ok(None);
        };

        Self::find(alias.exercise_id).await
    }

    /// Creates the Exercise with its own name as its first alias.
    pub async fn create_named(member_id: i64, name: &str) -> laravel::Result<Self> {
        let exercise = create!(Exercise {
            user_id: member_id,
            name: display_name(name),
        })
        .await?;
        exercise.add_alias(name).await?;

        Ok(exercise)
    }

    pub async fn of(member_id: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::name.asc())
            .get()
            .await
    }

    /// Remembers another way the Member writes this Exercise. Does nothing when it is already known.
    pub async fn add_alias(&self, name: &str) -> laravel::Result<()> {
        let alias = normalize(name);
        if alias.is_empty() {
            return Ok(());
        }
        let known = ExerciseAlias::query()
            .filter(ExerciseAlias::user_id.eq(self.user_id))
            .filter(ExerciseAlias::alias.eq(&alias))
            .exists()
            .await?;
        if !known {
            create!(ExerciseAlias {
                user_id: self.user_id,
                exercise_id: self.id,
                alias,
            })
            .await?;
        }

        Ok(())
    }

    pub async fn aliases(&self) -> laravel::Result<Vec<String>> {
        ExerciseAlias::query()
            .filter(ExerciseAlias::exercise_id.eq(self.id))
            .order_by(ExerciseAlias::id.asc())
            .pluck(ExerciseAlias::alias)
            .await
    }
}

/// How names compare: lowercase, single spaces, no surrounding punctuation.
pub fn normalize(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// "bench press" becomes "Bench press" for Cards and lists.
fn display_name(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_compare_without_case_or_extra_spaces() {
        assert_eq!(normalize("  BB   Bench. "), "bb bench");
        assert_eq!(normalize("Đẩy Ngực"), "đẩy ngực");
        assert_eq!(display_name("đẩy  ngực"), "Đẩy ngực");
    }
}
