mod support;

use app::check_ins::post_due;
use app::models::{
    Activity, Author, Card, CheckIn, CheckInKind, DailyTarget, FoodItem, Meal, Message, Proposal, Repeats,
    ReviewStatus, Slot, Subject, TargetSource, User, WeeklyReview, WeeklyReviewCard, WeighIn, Workout,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};

use support::onboarded_member;

/// Local time in Ho Chi Minh City in January 2027. Sunday 17 Jan reviews Mon 11 – Sun 17 against Mon 4 – Sun 10.
fn local(day: i8, hour: i8, minute: i8) -> Timestamp {
    civil::date(2027, 1, day)
        .at(hour, minute, 0, 0)
        .in_tz("Asia/Ho_Chi_Minh")
        .unwrap()
        .timestamp()
}

async fn at(app: &Application, time: Timestamp) -> laravel::Result<()> {
    app.travel_to(time);
    post_due().await
}

/// An onboarded Member with their built-in Check-ins scheduled from Monday 11 Jan.
async fn member(app: &Application) -> laravel::Result<User> {
    let member = onboarded_member().await?;
    at(app, local(11, 5, 0)).await?;

    Ok(member)
}

/// One Weigh-in each morning of the week starting `monday`.
async fn weigh_week(member: &User, monday: i8, kg: f64) -> laravel::Result<()> {
    for day in monday..monday + 7 {
        create!(WeighIn {
            user_id: member.id,
            weight_kg: kg,
            weighed_at: local(day, 7, 0),
        })
        .await?;
    }

    Ok(())
}

async fn meal(member: &User, day: i8, calories: i64, protein_g: f64) -> laravel::Result<()> {
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: local(day, 12, 0),
        day: civil::date(2027, 1, day),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm tấm",
        amount: "1 plate",
        calories,
        protein_g,
    })
    .await?;

    Ok(())
}

async fn reviews(member: &User) -> laravel::Result<Vec<WeeklyReview>> {
    WeeklyReview::of(member.id).await
}

async fn only_review(member: &User) -> laravel::Result<WeeklyReview> {
    let mut reviews = reviews(member).await?;
    assert_eq!(reviews.len(), 1, "one Weekly Review");

    Ok(reviews.remove(0))
}

async fn current_calories(member: &User) -> laravel::Result<i64> {
    Ok(DailyTarget::current(member.id).await?.expect("Daily Target").calories)
}

fn review_card(message: &Message) -> &WeeklyReviewCard {
    match &message.cards[0] {
        Card::WeeklyReview(card) => card,
        other => panic!("expected a Weekly Review Card, got {other:?}"),
    }
}

#[laravel::test]
async fn the_review_posts_on_sunday_at_20_00_in_the_members_time_zone(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    let check_in = CheckIn::query()
        .filter(CheckIn::user_id.eq(member.id))
        .filter(CheckIn::kind.eq(CheckInKind::WeeklyReview))
        .first()
        .await?
        .expect("the Weekly Review is a built-in Check-in");
    assert_eq!(check_in.repeats, Repeats::Weekly);
    assert_eq!(check_in.due_at, local(17, 20, 0));

    at(&app, local(16, 20, 0)).await?;
    at(&app, local(17, 19, 59)).await?;
    assert!(reviews(&member).await?.is_empty());

    at(&app, local(17, 20, 0)).await?;
    let review = only_review(&member).await?;
    assert_eq!(review.starts_on, civil::date(2027, 1, 11));
    assert_eq!(review.ends_on, civil::date(2027, 1, 17));
    assert_eq!(review.week, 1);

    let message = Message::find_or_fail(review.message_id.expect("posted")).await?;
    assert_eq!(message.author, Author::Agent);
    assert_eq!(message.reply_to_id, None);
    assert!(
        message.text.starts_with("Your Weekly Review is ready."),
        "{}",
        message.text
    );
    assert_eq!(review_card(&message).kicker, "Weekly Review · Week 1");

    // Next Sunday brings Week 2...
    assert_eq!(CheckIn::find_or_fail(check_in.id).await?.due_at, local(24, 20, 0));
    at(&app, local(24, 20, 0)).await?;
    assert_eq!(reviews(&member).await?[0].week, 2);

    Ok(())
}

#[laravel::test]
async fn the_review_counts_toward_the_check_in_cap(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    for (text, hour) in [("Creatine", 12), ("Stretch", 13)] {
        let time = civil::time(hour, 0, 0, 0);
        create!(CheckIn {
            user_id: member.id,
            kind: CheckInKind::Reminder,
            text: Some(text.to_owned()),
            time,
            repeats: Repeats::Once,
            weekday: None::<i64>,
            enabled: true,
            confirmed: true,
            due_at: local(17, hour, 0),
            message_id: None::<i64>,
        })
        .await?;
    }
    let mut weigh_in = CheckIn::query()
        .filter(CheckIn::user_id.eq(member.id))
        .filter(CheckIn::kind.eq(CheckInKind::WeighIn))
        .first()
        .await?
        .expect("built-in");
    update!(weigh_in { enabled: false }).await?;

    at(&app, local(17, 12, 0)).await?;
    at(&app, local(17, 13, 0)).await?;
    at(&app, local(17, 20, 0)).await?;
    at(&app, local(17, 21, 30)).await?;

    assert_eq!(reviews(&member).await?.len(), 1);
    let evening = CheckIn::query()
        .filter(CheckIn::user_id.eq(member.id))
        .filter(CheckIn::kind.eq(CheckInKind::Evening))
        .first()
        .await?
        .expect("built-in");
    assert_eq!(
        evening.due_at,
        local(18, 21, 30),
        "the review was the third Check-in, so the evening one waits"
    );

    Ok(())
}

#[laravel::test]
async fn gaining_a_quarter_to_half_a_kilo_a_week_is_on_track(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.3).await?;

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.status, ReviewStatus::OnTrack);
    assert_eq!(review.change_kg, Some(0.3));
    assert_eq!(review.average_kg, Some(60.3));
    assert_eq!(review.proposed_calories, None);
    assert_eq!(review.proposal, None);
    assert_eq!(review.title(), "Up 0.3 kg this week, aiming for 0.25–0.5");

    Ok(())
}

#[laravel::test]
async fn flat_weight_proposes_200_more_calories(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.1).await?;

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.status, ReviewStatus::OffTrack);
    assert_eq!(review.proposed_calories, Some(3000));
    assert_eq!(review.proposal, Some(Proposal::Pending));
    let message = Message::find_or_fail(review.message_id.unwrap()).await?;
    assert!(message.text.contains("raise your Daily Target"), "{}", message.text);

    Ok(())
}

#[laravel::test]
async fn falling_weight_proposes_200_more_calories(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 59.6).await?;

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.status, ReviewStatus::OffTrack);
    assert_eq!(review.proposed_calories, Some(3000));

    Ok(())
}

#[laravel::test]
async fn gaining_too_fast_proposes_150_fewer_calories(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.8).await?;

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.status, ReviewStatus::OffTrack);
    assert_eq!(review.proposed_calories, Some(2650));
    let message = Message::find_or_fail(review.message_id.unwrap()).await?;
    assert!(message.text.contains("trim your Daily Target"), "{}", message.text);

    Ok(())
}

#[laravel::test]
async fn no_target_change_is_proposed_before_two_weeks_of_weigh_ins(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 11, 60.0).await?;

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.status, ReviewStatus::TooEarly);
    assert_eq!(review.change_kg, None);
    assert_eq!(review.proposed_calories, None);
    let message = Message::find_or_fail(review.message_id.unwrap()).await?;
    assert!(message.text.contains("two weeks of Weigh-ins"), "{}", message.text);

    Ok(())
}

#[laravel::test]
async fn a_pt_target_or_suggestions_turned_off_get_no_proposal(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.0).await?;

    app.put("/settings/target-suggestions")
        .acting_as(&member)
        .from("/settings/targets")
        .form([("enabled", "false")])
        .await
        .assert_redirect_to("/settings/targets");
    at(&app, local(17, 20, 0)).await?;
    assert_eq!(reviews(&member).await?[0].proposed_calories, None);

    let mut member = User::find_or_fail(member.id).await?;
    update!(member { suggests_targets: true }).await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 2900,
        protein_g: 120,
        source: TargetSource::Pt,
    })
    .await?;
    weigh_week(&member, 18, 60.0).await?;
    at(&app, local(24, 20, 0)).await?;

    let review = &reviews(&member).await?[0];
    assert_eq!(review.status, ReviewStatus::OffTrack);
    assert_eq!(review.proposed_calories, None);
    let message = Message::find_or_fail(review.message_id.unwrap()).await?;
    assert!(
        message.text.contains("Your PT set your Daily Target"),
        "{}",
        message.text
    );

    Ok(())
}

#[laravel::test]
async fn apply_updates_the_daily_target_and_records_an_activity_item(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.0).await?;
    at(&app, local(17, 20, 0)).await?;
    let review = only_review(&member).await?;

    app.put(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(current_calories(&member).await?, 3000);
    let target = DailyTarget::current(member.id).await?.unwrap();
    assert_eq!(target.protein_g, 110);
    assert_eq!(target.source, TargetSource::Adjusted);

    let review = only_review(&member).await?;
    assert_eq!(review.proposal, Some(Proposal::Applied));
    let activity = Activity::find_or_fail(review.activity_id.expect("Activity item")).await?;
    assert_eq!(activity.subject_type, Subject::DailyTarget);
    assert_eq!(activity.subject_id, target.id);
    assert_eq!(activity.message_id, review.message_id);
    assert_eq!(
        activity.summary,
        "Daily Target 2,800 → 3,000 kcal from the Weekly Review"
    );

    app.get("/")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("messages.0.cards.0.state", "applied");

    // Applying twice changes nothing more...
    app.put(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&member)
        .await;
    assert_eq!(current_calories(&member).await?, 3000);
    assert_eq!(
        Activity::query()
            .filter(Activity::user_id.eq(member.id))
            .count()
            .await?,
        1
    );

    // Undo from Activity brings the old target back...
    app.post(format!("/activity/{}/undo", activity.id))
        .acting_as(&member)
        .await;
    assert_eq!(current_calories(&member).await?, 2800);
    app.get("/progress")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("weekly_reviews.0.state", "undone");

    Ok(())
}

#[laravel::test]
async fn keep_as_is_changes_nothing(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.0).await?;
    at(&app, local(17, 20, 0)).await?;
    let review = only_review(&member).await?;

    app.delete(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(current_calories(&member).await?, 2800);
    assert_eq!(only_review(&member).await?.proposal, Some(Proposal::Kept));
    assert_eq!(
        Activity::query()
            .filter(Activity::user_id.eq(member.id))
            .count()
            .await?,
        0
    );

    // Kept stays kept...
    app.put(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&member)
        .await;
    assert_eq!(current_calories(&member).await?, 2800);

    Ok(())
}

#[laravel::test]
async fn a_proposal_from_an_older_target_no_longer_applies(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.0).await?;
    at(&app, local(17, 20, 0)).await?;
    let review = only_review(&member).await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 2700,
        protein_g: 110,
        source: TargetSource::Adjusted,
    })
    .await?;

    app.put(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&member)
        .await;

    assert_eq!(current_calories(&member).await?, 2700);
    app.get("/progress")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("weekly_reviews.0.state", "outdated");

    Ok(())
}

#[laravel::test]
async fn another_members_review_cannot_be_applied(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.0).await?;
    at(&app, local(17, 20, 0)).await?;
    let review = only_review(&member).await?;
    let other = onboarded_member().await?;

    app.put(format!("/weekly-reviews/{}/proposal", review.id))
        .acting_as(&other)
        .await
        .assert_not_found();
    assert_eq!(current_calories(&member).await?, 2800);

    Ok(())
}

#[laravel::test]
async fn the_review_averages_eating_over_logged_days_and_counts_workouts(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    meal(&member, 12, 2600, 100.0).await?;
    meal(&member, 13, 2000, 90.0).await?;
    meal(&member, 13, 800, 30.0).await?;
    meal(&member, 10, 5000, 300.0).await?; // last week
    for day in [12, 14] {
        create!(Workout {
            user_id: member.id,
            message_id: None::<i64>,
            note: None::<String>,
            planned_day_id: None::<i64>,
            performed_at: local(day, 18, 0),
        })
        .await?;
    }

    at(&app, local(17, 20, 0)).await?;

    let review = only_review(&member).await?;
    assert_eq!(review.logged_days, 2);
    assert_eq!(review.average_calories, 2700);
    assert_eq!(review.average_protein_g, 110);
    assert_eq!((review.target_calories, review.target_protein_g), (2800, 110));
    assert_eq!(review.workouts, 2);
    assert_eq!(review.planned_workouts, None);

    Ok(())
}

#[laravel::test]
async fn past_reviews_appear_on_the_progress_page(app: Application) -> laravel::Result<()> {
    let member = member(&app).await?;
    weigh_week(&member, 4, 60.0).await?;
    weigh_week(&member, 11, 60.3).await?;
    at(&app, local(17, 20, 0)).await?;
    at(&app, local(24, 20, 0)).await?;

    app.get("/progress")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Progress")
        .has_count("weekly_reviews", 2)
        .equals("weekly_reviews.0.kicker", "Weekly Review · Week 2")
        .equals("weekly_reviews.0.ends_on", "2027-01-24")
        .equals("weekly_reviews.1.kicker", "Weekly Review · Week 1")
        .equals("weekly_reviews.1.status", "on_track")
        .equals("weekly_reviews.1.title", "Up 0.3 kg this week, aiming for 0.25–0.5");

    Ok(())
}

#[laravel::test]
async fn settings_list_the_weekly_review_and_target_suggestions(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.get("/settings/targets")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("check_ins.1.kind", "weekly_review")
        .equals("check_ins.1.title", "Weekly Review")
        .equals("check_ins.1.time", "20:00")
        .equals("target.calories", 2800)
        .equals("target.suggests_targets", true);

    Ok(())
}
