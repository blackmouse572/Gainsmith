use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::http::UploadedFile;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::agent::{Failure, training_plan};
use crate::ai::{AiClient, Image};
use crate::models::{AiConnection, PlanSource, TrainingPlan, User};
use crate::onboarding::Step;

const NOTHING_FOUND: &str =
    "We couldn't find a Training Plan in that. Try a sharper photo, or type each day on its own line.";

/// The PT's plan as a photo of the sheet or as text. One of the two is needed.
#[laravel::input]
#[validate(authenticated)]
pub struct PlanToRead {
    #[validate(max_length(4000), label = "Training Plan")]
    pub text: Option<String>,
    #[validate(image, max_kilobytes(10240))]
    pub photo: Option<UploadedFile>,
}

/// Choose how to share the plan, or check a plan just read.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Response> {
    if AiConnection::of(member.id)
        .await?
        .filter(AiConnection::is_ready)
        .is_none()
    {
        return Ok(Redirect::to(Step::AiConnection.path()).into_response());
    }
    head::merge(Head::new().title("Your Training Plan"));

    let draft = match TrainingPlan::draft_of(member.id).await? {
        Some(draft) => Some(draft.outline().await?),
        None => None,
    };
    let current = match TrainingPlan::current(member.id).await? {
        Some(current) => Some(current.outline().await?),
        None => None,
    };

    Ok(inertia::render(
        "onboarding/TrainingPlan",
        props! { progress => Step::TrainingPlan.progress(), draft, current },
    )
    .into_response())
}

/// Has the main model read the plan into a draft for the Member to check. Nothing is saved as a plan yet.
pub async fn store(
    member: Authenticated<User>,
    ai: Inject<dyn AiClient>,
    Valid(form): Valid<PlanToRead>,
) -> laravel::Result<Redirect> {
    let Some(connection) = AiConnection::of(member.id).await?.filter(AiConnection::is_ready) else {
        return Ok(Redirect::to(Step::AiConnection.path()));
    };
    let text = form.text.as_deref().map(str::trim).unwrap_or_default().to_owned();
    if text.is_empty() && form.photo.is_none() {
        invalid!(text => "Paste your plan, or add a photo of it.");
    }
    let photo = match &form.photo {
        Some(file) => Some(image_of(file).await?),
        None => None,
    };

    let failure = match training_plan::read(&*ai, &connection, &text, photo, None).await {
        Ok(Some(draft)) => {
            let (source, photo_path) = match &form.photo {
                Some(file) => (PlanSource::Photo, Some(file.store("training-plans").await?)),
                None => (PlanSource::Text, None),
            };
            TrainingPlan::save_draft(member.id, &draft, source, photo_path).await?;

            return Ok(Redirect::to(Step::TrainingPlan.path()));
        }
        Ok(None) => NOTHING_FOUND.to_owned(),
        Err(Failure::Ai(error)) => error.to_string(),
        Err(Failure::App(error)) => return Err(error),
    };
    if form.photo.is_some() {
        invalid!(photo => failure);
    }
    invalid!(text => failure)
}

/// Throws the draft away, to retake the photo or type the plan again.
pub async fn destroy(member: Authenticated<User>) -> laravel::Result<Redirect> {
    TrainingPlan::query()
        .filter(TrainingPlan::user_id.eq(member.id))
        .filter(TrainingPlan::confirmed_at.is_null())
        .delete()
        .await?;

    Ok(Redirect::to(Step::TrainingPlan.path()))
}

async fn image_of(file: &UploadedFile) -> laravel::Result<Image> {
    let bytes = file.bytes().await?;

    Ok(Image {
        media_type: file.content_type().unwrap_or("image/jpeg").to_owned(),
        base64: STANDARD.encode(bytes),
    })
}
