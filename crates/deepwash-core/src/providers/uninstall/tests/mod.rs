#[cfg(unix)]
mod agents;
mod applications_inside;
mod awaiting;
mod doubts;
mod findings;
mod fixtures;
mod font_caches;
mod gone;
#[cfg(unix)]
mod links;
mod names;
mod ordinary_paths;
mod other_applications;
mod own_places;
mod own_uninstallers;
mod places;
#[cfg(unix)]
mod protected_places;
mod protection;
#[cfg(target_os = "linux")]
mod removals;
mod several_copies;
mod system_data;
