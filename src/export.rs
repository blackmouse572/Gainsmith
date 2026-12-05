//! "Export my data": the Member's Meals, Workouts, Weigh-ins and Memories as CSV files, plus their meal photos,
//! in one zip.

use std::collections::HashMap;
use std::io::{Cursor, Write};

use laravel::storage;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::models::{Exercise, FoodItem, Meal, Memory, User, WeighIn, Workout, WorkoutSet};
use crate::photos;

pub async fn zip_for(member: &User) -> laravel::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let meals = Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .order_by(Meal::eaten_at.asc())
        .get()
        .await?;

    let files = [
        ("meals.csv", meals_csv(member, &meals).await?),
        ("workouts.csv", workouts_csv(member).await?),
        ("weigh-ins.csv", weigh_ins_csv(member).await?),
        ("memories.csv", memories_csv(member).await?),
    ];
    for (name, csv) in files {
        zip.start_file(name, options).map_err(laravel::Error::from)?;
        zip.write_all(csv.as_bytes()).map_err(laravel::Error::from)?;
    }

    for meal in &meals {
        let Some(path) = &meal.photo_path else { continue };
        let Ok(bytes) = storage::get_with_limit(path, photos::LARGEST_KB * 1024).await else {
            continue;
        };
        let name = path.rsplit('/').next().unwrap_or(path);
        zip.start_file(format!("photos/{}-{name}", meal.day), options)
            .map_err(laravel::Error::from)?;
        zip.write_all(&bytes).map_err(laravel::Error::from)?;
    }

    Ok(zip.finish().map_err(laravel::Error::from)?.into_inner())
}

async fn meals_csv(member: &User, meals: &[Meal]) -> laravel::Result<String> {
    let ids: Vec<i64> = meals.iter().map(|meal| meal.id).collect();
    let items = FoodItem::query()
        .filter(FoodItem::meal_id.is_in(ids))
        .order_by(FoodItem::id.asc())
        .get()
        .await?;
    let mut csv = Csv::new(&[
        "day",
        "time",
        "meal",
        "food",
        "amount",
        "calories",
        "protein_g",
        "photo",
    ]);
    for meal in meals {
        let time = meal.eaten_at.in_tz(&member.time_zone)?.strftime("%H:%M").to_string();
        for item in items.iter().filter(|item| item.meal_id == meal.id) {
            csv.row(&[
                meal.day.to_string(),
                time.clone(),
                format!("{:?}", meal.slot),
                item.name.clone(),
                item.amount.clone(),
                item.calories.to_string(),
                item.protein_g.to_string(),
                if meal.photo_path.is_some() { "yes" } else { "" }.to_owned(),
            ]);
        }
    }

    Ok(csv.finish())
}

async fn workouts_csv(member: &User) -> laravel::Result<String> {
    let workouts = Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .order_by(Workout::performed_at.asc())
        .get()
        .await?;
    let exercises: HashMap<i64, String> = Exercise::query()
        .filter(Exercise::user_id.eq(member.id))
        .get()
        .await?
        .into_iter()
        .map(|exercise| (exercise.id, exercise.name))
        .collect();
    let sets = WorkoutSet::query()
        .filter(WorkoutSet::workout_id.is_in(workouts.iter().map(|workout| workout.id).collect::<Vec<_>>()))
        .order_by(WorkoutSet::position.asc())
        .get()
        .await?;

    let mut csv = Csv::new(&["day", "time", "exercise", "set", "weight_kg", "reps", "note"]);
    for workout in &workouts {
        let at = workout.performed_at.in_tz(&member.time_zone)?;
        for (number, set) in sets.iter().filter(|set| set.workout_id == workout.id).enumerate() {
            csv.row(&[
                at.date().to_string(),
                at.strftime("%H:%M").to_string(),
                exercises.get(&set.exercise_id).cloned().unwrap_or_default(),
                (number + 1).to_string(),
                set.weight_kg.map(|kg| kg.to_string()).unwrap_or_default(),
                set.reps.map(|reps| reps.to_string()).unwrap_or_default(),
                workout.note.clone().unwrap_or_default(),
            ]);
        }
    }

    Ok(csv.finish())
}

async fn weigh_ins_csv(member: &User) -> laravel::Result<String> {
    let weigh_ins = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::weighed_at.asc())
        .get()
        .await?;
    let mut csv = Csv::new(&["day", "time", "weight_kg"]);
    for weigh_in in weigh_ins {
        let at = weigh_in.weighed_at.in_tz(&member.time_zone)?;
        csv.row(&[
            at.date().to_string(),
            at.strftime("%H:%M").to_string(),
            weigh_in.weight_kg.to_string(),
        ]);
    }

    Ok(csv.finish())
}

async fn memories_csv(member: &User) -> laravel::Result<String> {
    let mut csv = Csv::new(&["saved", "memory"]);
    for memory in Memory::of(member.id).await?.into_iter().rev() {
        csv.row(&[
            memory.created_at.in_tz(&member.time_zone)?.date().to_string(),
            memory.text,
        ]);
    }

    Ok(csv.finish())
}

/// RFC 4180: fields with a comma, quote or line break are quoted, quotes doubled.
struct Csv(String);

impl Csv {
    fn new(headers: &[&str]) -> Self {
        let mut csv = Self(String::new());
        csv.row(&headers.iter().map(|header| (*header).to_owned()).collect::<Vec<_>>());
        csv
    }

    fn row(&mut self, fields: &[String]) {
        let line: Vec<String> = fields
            .iter()
            .map(|field| {
                if field.contains([',', '"', '\n', '\r']) {
                    format!("\"{}\"", field.replace('"', "\"\""))
                } else {
                    field.clone()
                }
            })
            .collect();
        self.0.push_str(&line.join(","));
        self.0.push_str("\r\n");
    }

    fn finish(self) -> String {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_with_commas_and_quotes_are_quoted() {
        let mut csv = Csv::new(&["food", "amount"]);
        csv.row(&["Cơm tấm, sườn".into(), "1 \"big\" plate".into()]);

        assert_eq!(
            csv.finish(),
            "food,amount\r\n\"Cơm tấm, sườn\",\"1 \"\"big\"\" plate\"\r\n"
        );
    }
}
