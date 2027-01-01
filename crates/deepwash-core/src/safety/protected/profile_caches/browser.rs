pub(in crate::safety) const ANY_PROFILE: &str = "*";

const NAMED_CHROMIUM_PROFILES: [&str; 3] = ["Default", "Guest Profile", "System Profile"];
const NUMBERED_CHROMIUM_PROFILE: &str = "Profile ";
const FIREFOX_SALT_LENGTH: usize = 8;

const CHROMIUM_CACHES: &[&str] = &[
    "*/Cache",
    "*/Code Cache",
    "*/DawnGraphiteCache",
    "*/DawnWebGPUCache",
    "*/GPUCache",
    "GPUPersistentCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "ShaderCache",
    "component_crx_cache",
    "download_cache",
    "extensions_crx_cache",
];

const CHROMIUM_PAGE_CACHES: &[&str] = &["*/Cache", "*/Code Cache"];

const FIREFOX_CACHES: &[&str] = &["*/cache2", "*/startupCache", "*/thumbnails"];

const SAFARI_CACHES: &[&str] = &[
    "WebKit/NetworkCache",
    "com.apple.Safari/WebKit/NetworkCache",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Chromium,
    Firefox,
    WebKit,
}

#[derive(Debug)]
pub(crate) struct ProfileCaches {
    pub profiles: &'static str,
    pub folder: &'static str,
    pub caches: &'static [&'static str],
    family: Family,
}

pub(super) const fn chromium(profiles: &'static str, folder: &'static str) -> ProfileCaches {
    ProfileCaches {
        profiles,
        folder,
        caches: CHROMIUM_CACHES,
        family: Family::Chromium,
    }
}

pub(super) const fn chromium_pages(profiles: &'static str, folder: &'static str) -> ProfileCaches {
    ProfileCaches {
        caches: CHROMIUM_PAGE_CACHES,
        ..chromium(profiles, folder)
    }
}

pub(super) const fn firefox(profiles: &'static str, folder: &'static str) -> ProfileCaches {
    ProfileCaches {
        profiles,
        folder,
        caches: FIREFOX_CACHES,
        family: Family::Firefox,
    }
}

pub(super) const fn safari(profiles: &'static str, folder: &'static str) -> ProfileCaches {
    ProfileCaches {
        profiles,
        folder,
        caches: SAFARI_CACHES,
        family: Family::WebKit,
    }
}

impl ProfileCaches {
    #[cfg(test)]
    pub fn write_folder(&self) -> String {
        match self.folder {
            "" => self.profiles.to_string(),
            folder => format!("{}/{folder}", self.profiles),
        }
    }

    #[cfg(test)]
    pub fn write_openings(&self) -> impl Iterator<Item = String> {
        let folder = self.write_folder();
        let caches = self.caches.iter();
        caches.map(move |cache| format!("{folder}/{cache}"))
    }

    pub fn covers(&self, names_below_profiles: &[String]) -> bool {
        self.caches
            .iter()
            .any(|cache| self.is_same_or_above(cache, names_below_profiles))
    }

    fn is_same_or_above(&self, cache: &str, names: &[String]) -> bool {
        let mut names = names.iter();
        self.folder
            .split('/')
            .filter(|part| !part.is_empty())
            .chain(cache.split('/'))
            .all(|part| names.next().is_some_and(|name| self.accepts(part, name)))
    }

    fn accepts(&self, part: &str, name: &str) -> bool {
        if part == ANY_PROFILE {
            self.family.names_a_profile(name)
        } else {
            part == name
        }
    }
}

impl Family {
    fn names_a_profile(self, name: &str) -> bool {
        match self {
            Self::Chromium => is_chromium_profile(name),
            Self::Firefox => is_firefox_profile(name),
            Self::WebKit => false,
        }
    }
}

fn is_chromium_profile(name: &str) -> bool {
    NAMED_CHROMIUM_PROFILES.contains(&name)
        || name
            .strip_prefix(NUMBERED_CHROMIUM_PROFILE)
            .is_some_and(is_plain_number)
}

fn is_plain_number(text: &str) -> bool {
    !text.is_empty() && !text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_firefox_profile(name: &str) -> bool {
    name.split_once('.').is_some_and(|(salt, chosen_name)| {
        salt.len() == FIREFOX_SALT_LENGTH
            && salt
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            && !chosen_name.is_empty()
    })
}
