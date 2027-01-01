use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

static WATCHED: Mutex<Vec<Watch>> = Mutex::new(Vec::new());

struct Watch {
    place: PathBuf,
    questions: Vec<PathBuf>,
}

pub struct WatchedPlace(PathBuf);

impl WatchedPlace {
    pub fn start(place: &Path) -> Self {
        lock_watched().push(Watch {
            place: place.to_path_buf(),
            questions: Vec::new(),
        });
        Self(place.to_path_buf())
    }

    #[track_caller]
    pub fn assert_never_asked(&self) {
        let watched = lock_watched();
        let mut own = watched.iter().filter(|watch| watch.place == self.0);
        let questions = own.next().map(|watch| watch.questions.clone());
        drop(watched);
        assert_eq!(questions, Some(Vec::new()), "{:?} was asked", self.0);
    }
}

impl Drop for WatchedPlace {
    fn drop(&mut self) {
        lock_watched().retain(|watch| watch.place != self.0);
    }
}

pub fn note_question(path: &Path) {
    let mut watched = lock_watched();
    let concerned = watched
        .iter_mut()
        .filter(|watch| path.starts_with(&watch.place));
    for watch in concerned {
        watch.questions.push(path.to_path_buf());
    }
}

fn lock_watched() -> MutexGuard<'static, Vec<Watch>> {
    WATCHED.lock().unwrap_or_else(PoisonError::into_inner)
}
