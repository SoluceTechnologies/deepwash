use super::draft::Draft;
use super::names::{list_some_names, write_date};
use super::reason::Reason;
use super::users::Users;
use crate::model::{DockerKind, Risk, Size};
use crate::providers::docker::{ImageInfo, Snapshot};
use crate::units::format_size;

const SECTION: &str = "Images";
const SHOWN_DIGITS: usize = 12;

pub fn draft_images(snapshot: &Snapshot) -> Vec<Draft> {
    let users = Users::of_images(snapshot);
    let images = snapshot.images.iter();
    images.map(|image| draft_image(image, &users)).collect()
}

fn draft_image(image: &ImageInfo, users: &Users) -> Draft {
    let mut draft = Draft::new(DockerKind::Image, &image.id, SECTION, write_label(image));
    draft.references = image.tags.iter().cloned().collect();
    draft.digests = image.digests.iter().cloned().collect();
    draft.size = estimate_own_bytes(image);
    draft.details = vec![
        ("Created", write_date(image.created)),
        ("Whole size", format_size(image.size)),
    ];
    if image.tags.is_empty() && !image.digests.is_empty() {
        let digests: Vec<&str> = image.digests.iter().map(String::as_str).collect();
        let digests = list_some_names(&digests);
        draft.details.push(("Repository and digest", digests));
    }
    if image.shared != Size::Exact(0) {
        let shared = format_size(image.shared);
        draft.details.push(("Shared with other images", shared));
    }
    users.judge(
        &mut draft,
        (image.in_use, image.used_elsewhere),
        &[&image.id],
    );
    if !image.tags.is_empty() {
        draft.doubts.push(Reason::Named);
    } else if !image.dangling {
        draft.doubts.push(Reason::NotDangling);
    }
    if draft.may_be_ticked() {
        draft.risk = Risk::Safe;
    }
    draft
}

fn write_label(image: &ImageInfo) -> String {
    if !image.tags.is_empty() {
        return image.tags.join(", ");
    }
    let (_, digits) = image.id.split_once(':').unwrap_or(("", &image.id));
    let digits: String = digits.chars().take(SHOWN_DIGITS).collect();
    let repositories = list_repositories(image);
    if repositories.is_empty() {
        return format!("image without a name, {digits}");
    }
    let repositories = list_some_names(&repositories);
    format!("image without a tag, from {repositories}, {digits}")
}

fn list_repositories(image: &ImageInfo) -> Vec<&str> {
    let mut repositories = Vec::new();
    for digest in &image.digests {
        let (repository, _) = digest.split_once('@').unwrap_or((digest, ""));
        if !repositories.contains(&repository) {
            repositories.push(repository);
        }
    }
    repositories
}

fn estimate_own_bytes(image: &ImageInfo) -> Size {
    let (Size::Exact(whole), Size::Exact(shared)) = (image.size, image.shared) else {
        return Size::Unknown;
    };
    let own = whole.checked_sub(shared);
    own.map_or(Size::Unknown, Size::Estimated)
}
